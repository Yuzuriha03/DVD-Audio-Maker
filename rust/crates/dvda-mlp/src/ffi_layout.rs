use super::{
    AssertUnwindSafe, Config, EncoderConfig, EncoderResult, Metadata, Profile, Read, Write, c_void,
    callback_reader, callback_writer, callbacks, catch_unwind, fail, metadata_records, reset_result,
    stream, validate_config, validate_metadata,
};
use crate::format::{FIRST, SPEAKERS};

#[repr(C)]
pub struct GroupsConfig {
    pub struct_size: u32,
    pub primary: EncoderConfig,
    pub assignment: u32,
    pub group2_sample_rate: u32,
    pub group2_bits: u32,
    pub group2_frames: u64,
}

pub(crate) fn entry(
    config: &EncoderConfig,
    metadata: &[Metadata],
    profile: Profile,
    read: callbacks::Reader<'_>,
    write: callbacks::Writer<'_>,
    result: &mut EncoderResult,
) -> i32 {
    stream(config, Some(profile), metadata, read, write, None, result)
}

/// # Safety
/// Pointers and callbacks must satisfy [`mlp_encode_stream`]'s contract.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mlp_encode_stream_layout(
    config: *const EncoderConfig,
    assignment: u32,
    read: Option<Read>,
    input: *mut c_void,
    write: Option<Write>,
    output: *mut c_void,
    result: *mut EncoderResult,
) -> i32 {
    // SAFETY: The C ABI contract guarantees `result` is null or valid, aligned,
    // writable storage exclusively accessible to this call.
    let Some(result) = (unsafe { reset_result(result) }) else {
        return -1;
    };
    let outcome = catch_unwind(AssertUnwindSafe(|| {
        if config.is_null() {
            return fail(result, -1, "Missing configuration");
        }
        // SAFETY: The null check above and the C ABI contract guarantee `config`
        // points to a readable, aligned EncoderConfig for this synchronous call.
        let config = unsafe { &*config };
        let profile = Profile {
            assignment: assignment as usize,
            group2_bits: u8::try_from(config.bits).unwrap_or(0),
            group2_rate: config.sample_rate,
        };
        let (Some(read), Some(write)) = (read, write) else {
            return fail(result, -1, "Missing callback");
        };
        if let Err(message) = validate_config(config, Some(profile.clone()), false) {
            return fail(result, -1, message);
        }
        // SAFETY: The C ABI contract guarantees config.metadata and each packet
        // pointer are readable for their declared lengths throughout this call.
        let metadata = match unsafe { metadata_records(config) } {
            Ok(metadata) => metadata,
            Err(message) => return fail(result, -1, message),
        };
        // SAFETY: The callback/context pair satisfies [`Read`] and config.channels
        // was validated above.
        let reader = unsafe { callback_reader(read, input, config.channels as usize) };
        // SAFETY: The callback/context pair satisfies [`Write`] for this call.
        let writer = unsafe { callback_writer(write, output) };
        entry(config, &metadata, profile, reader, writer, result)
    }));
    match outcome {
        Ok(status) => status,
        Err(_) => fail(result, -5, "Rust encoder panic"),
    }
}

/// # Safety
/// Pointers and callbacks must satisfy [`mlp_encode_stream`]'s contract.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mlp_encode_stream_depths(
    config: *const EncoderConfig,
    assignment: u32,
    group2_bits: u32,
    read: Option<Read>,
    input: *mut c_void,
    write: Option<Write>,
    output: *mut c_void,
    result: *mut EncoderResult,
) -> i32 {
    // SAFETY: The C ABI contract guarantees `result` is null or valid, aligned,
    // writable storage exclusively accessible to this call.
    let Some(result) = (unsafe { reset_result(result) }) else {
        return -1;
    };
    let outcome = catch_unwind(AssertUnwindSafe(|| {
        if assignment < 21 && FIRST[assignment as usize] == SPEAKERS[assignment as usize].len()
            || ![16, 20, 24].contains(&group2_bits)
        {
            return fail(result, -1, "Missing configuration");
        }
        if config.is_null() {
            return fail(result, -1, "Missing configuration");
        }
        // SAFETY: The null check above and the C ABI contract guarantee `config`
        // points to a readable, aligned EncoderConfig for this synchronous call.
        let config = unsafe { &*config };
        let profile = Profile {
            assignment: assignment as usize,
            group2_bits: u8::try_from(group2_bits).unwrap_or(0),
            group2_rate: config.sample_rate,
        };
        let (Some(read), Some(write)) = (read, write) else {
            return fail(result, -1, "Missing callback");
        };
        if let Err(message) = validate_config(config, Some(profile.clone()), false) {
            return fail(result, -1, message);
        }
        // SAFETY: The C ABI contract guarantees config.metadata and each packet
        // pointer are readable for their declared lengths throughout this call.
        let metadata = match unsafe { metadata_records(config) } {
            Ok(metadata) => metadata,
            Err(message) => return fail(result, -1, message),
        };
        // SAFETY: The callback/context pair satisfies [`Read`] and config.channels
        // was validated above.
        let reader = unsafe { callback_reader(read, input, config.channels as usize) };
        // SAFETY: The callback/context pair satisfies [`Write`] for this call.
        let writer = unsafe { callback_writer(write, output) };
        entry(config, &metadata, profile, reader, writer, result)
    }));
    match outcome {
        Ok(status) => status,
        Err(_) => fail(result, -5, "Rust encoder panic"),
    }
}

struct GroupSource<'a> {
    primary: callbacks::Reader<'a>,
    secondary: callbacks::Reader<'a>,
    frames: usize,
    position: usize,
    loaded: usize,
    ratio: usize,
    first: usize,
    second: usize,
    bits: u32,
    order: Vec<usize>,
    ring: Vec<i32>,
    rng: Vec<u32>,
    panicked: bool,
}
impl GroupSource<'_> {
    fn load(&mut self, need: usize) -> Result<(), ()> {
        let end = need.min(self.frames / self.ratio);
        let mut buffer = vec![0; 160 * self.second];
        while self.loaded < end {
            let capacity = (end - self.loaded).min(160);
            let got = self.secondary.read(&mut buffer, capacity)?;
            if got == 0 {
                return Err(());
            }
            for (n, frame) in buffer[..got * self.second]
                .chunks_exact(self.second)
                .enumerate()
            {
                for (ch, &x) in frame.iter().enumerate() {
                    if !(-8_388_608..=8_388_607).contains(&x)
                        || x & ((1 << (24 - self.bits)) - 1) != 0
                    {
                        return Err(());
                    }
                    self.ring[((self.loaded + n) % 512) * self.second + ch] = x;
                }
            }
            self.loaded += got;
        }
        Ok(())
    }
    #[allow(
        clippy::cast_possible_wrap,
        clippy::cast_sign_loss,
        reason = "Layout fixtures reconstruct signed PCM from C-compatible group and channel bit patterns"
    )]
    fn sample(&self, n: isize, ch: usize) -> i32 {
        if n < 0 || n >= (self.frames / self.ratio) as isize {
            0
        } else {
            self.ring[(n as usize % 512) * self.second + ch]
        }
    }
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_possible_wrap,
        clippy::cast_sign_loss,
        reason = "Midpoint fixtures preserve signed 24-bit reconstruction and protocol-width channel arithmetic"
    )]
    fn midpoint(&mut self, low: usize, ch: usize) -> i32 {
        let mut value = 0.0;
        for (i, &coefficient) in crate::coefficients::COEFFICIENTS.iter().enumerate() {
            let sample = f64::from(
                self.sample(low as isize - i as isize, ch)
                    + self.sample(low as isize + i as isize + 1, ch),
            );
            value += sample * coefficient;
        }
        let u = ((self.rng[ch] as i32) >> 7) as u32;
        self.rng[ch] = ((((self.rng[ch] & 127) << 11) ^ u) << 5) ^ u;
        let dither = f64::from(i32::from((u >> 8) as i8) + i32::from(u as i8))
            * 2f64.powi(16 - self.bits as i32);
        let step = 1i64 << (24 - self.bits);
        let rounded = (value + dither) * 2f64.powi(self.bits as i32 - 24) + 0.5;
        (rounded.floor() as i64 * step).clamp(-8_388_608, 8_388_608 - step) as i32
    }
}
#[allow(
    clippy::cast_possible_wrap,
    reason = "Grouped layout tests preserve the C callback's signed sample reconstruction"
)]
fn group_read_inner(
    s: &mut GroupSource<'_>,
    pcm: &mut [i32],
    capacity: usize,
    frames: &mut usize,
) -> i32 {
    if capacity == 0 || capacity > 160 {
        return -1;
    }
    let count = capacity.min(s.frames - s.position);
    if count == 0 {
        *frames = 0;
        return 0;
    }
    let mut primary = vec![0; count * s.first];
    let mut done = 0;
    while done < count {
        let Ok(got) = s.primary.read(&mut primary[done * s.first..], count - done) else {
            return -1;
        };
        if got == 0 {
            return -1;
        }
        done += got;
    }
    let last = (s.position + count - 1) / s.ratio;
    if s.load(last + 1 + if s.ratio == 2 { 103 } else { 0 })
        .is_err()
    {
        return -1;
    }
    let channels = s.first + s.second;
    let pcm = &mut pcm[..count * channels];
    for n in 0..count {
        let at = s.position + n;
        let low = at / s.ratio;
        for ch in 0..s.first {
            pcm[n * channels + s.order[ch]] = primary[n * s.first + ch];
        }
        for ch in 0..s.second {
            let x = if s.ratio == 2 && at % 2 == 1 {
                s.midpoint(low, ch)
            } else {
                s.sample(low as isize, ch)
            };
            pcm[n * channels + s.order[s.first + ch]] = x;
        }
    }
    s.position += count;
    *frames = count;
    0
}
/// # Safety
/// Config may be null (rejected), otherwise it must point to a readable, aligned
/// `GroupsConfig`. Its primary metadata, both read callbacks, write callback,
/// opaque contexts and result must satisfy [`mlp_encode_stream`]'s contract.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mlp_encode_stream_groups(
    config: *const GroupsConfig,
    read1: Option<Read>,
    input1: *mut c_void,
    read2: Option<Read>,
    input2: *mut c_void,
    write: Option<Write>,
    output: *mut c_void,
    result: *mut EncoderResult,
) -> i32 {
    // SAFETY: The C ABI contract guarantees `result` is null or valid, aligned,
    // writable storage exclusively accessible to this call.
    let Some(result) = (unsafe { reset_result(result) }) else {
        return -1;
    };
    let outcome = catch_unwind(AssertUnwindSafe(|| {
        if config.is_null() {
            return fail(result, -1, "Missing group configuration");
        }
        // SAFETY: The null check above and the C ABI contract guarantee `config`
        // points to a readable, aligned GroupsConfig for this synchronous call.
        let config = unsafe { &*config };
        let (Some(read1), Some(read2), Some(write)) = (read1, read2, write) else {
            return fail(result, -1, "Missing group callback");
        };
        if let Err(message) = validate_groups(config) {
            return fail(result, -1, message);
        }
        // SAFETY: The C ABI contract guarantees primary metadata and each packet
        // pointer are readable for their declared lengths throughout this call.
        let metadata = match unsafe { metadata_records(&config.primary) } {
            Ok(metadata) => metadata,
            Err(message) => return fail(result, -1, message),
        };
        let first = FIRST[config.assignment as usize];
        let second = config.primary.channels as usize - first;
        // SAFETY: The callback/context pair satisfies [`Read`] and the group
        // widths were validated above.
        let primary = unsafe { callback_reader(read1, input1, first) };
        // SAFETY: The callback/context pair satisfies [`Read`] and the group
        // widths were validated above.
        let secondary = unsafe { callback_reader(read2, input2, second) };
        // SAFETY: The callback/context pair satisfies [`Write`] for this call.
        let writer = unsafe { callback_writer(write, output) };
        groups(config, &metadata, primary, secondary, writer, result)
    }));
    match outcome {
        Ok(status) => status,
        Err(_) => fail(result, -5, "Rust encoder panic"),
    }
}

#[allow(
    clippy::cast_possible_truncation,
    reason = "Grouped C ABI fields are narrowed to protocol-width format values after range validation"
)]
fn validate_groups(g: &GroupsConfig) -> Result<Profile, &'static str> {
    let c = &g.primary;
    let (Ok(group2_bits), Ok(bits), Ok(channels)) = (
        u8::try_from(g.group2_bits),
        u8::try_from(c.bits),
        u8::try_from(c.channels),
    ) else {
        return Err("Invalid group format");
    };
    let profile = Profile {
        assignment: g.assignment as usize,
        group2_bits,
        group2_rate: g.group2_sample_rate,
    };
    let core = Config {
        sample_rate: c.sample_rate,
        bits,
        channels,
        restart_interval: 8,
        metadata: Vec::new(),
    };
    if g.struct_size != size_of::<GroupsConfig>() as u32
        || c.struct_size != size_of::<EncoderConfig>() as u32
        || c.abi_version != 1
        || ![16, 20, 24].contains(&c.bits)
        || ![16, 20, 24].contains(&g.group2_bits)
        || !(1..=6).contains(&c.channels)
        || !profile.valid(&core)
        || g.assignment >= 21
        || FIRST[g.assignment as usize] >= c.channels as usize
        || c.frames == 0
        || ![44100, 48000, 88200, 96000].contains(&c.sample_rate)
        || c.restart_interval > 32
    {
        return Err("Invalid group format");
    }
    Ok(profile)
}

/// # Safety
/// `config` must be null or point to a readable `GroupsConfig`. Both group read callbacks and the
/// optional write callback must follow their contracts with their opaque inputs and `output` for the
/// whole call. `r` must be exclusive and valid for writes.
#[allow(
    clippy::cast_possible_truncation,
    reason = "Grouped FFI fixture counts are bounded by their C ABI configuration fields"
)]
pub(crate) fn groups(
    config: &GroupsConfig,
    metadata: &[Metadata],
    primary: callbacks::Reader<'_>,
    secondary: callbacks::Reader<'_>,
    write: callbacks::Writer<'_>,
    result: &mut EncoderResult,
) -> i32 {
    let profile = match validate_groups(config) {
        Ok(profile) => profile,
        Err(message) => return fail(result, -1, message),
    };
    let c = &config.primary;
    if let Err(message) = validate_metadata(c, metadata) {
        return fail(result, -1, message);
    }
    let ratio = c.sample_rate / config.group2_sample_rate;
    if c.frames % u64::from(ratio) != 0 || config.group2_frames != c.frames / u64::from(ratio) {
        return fail(result, -1, "Unequal group durations");
    }
    let Ok(frames) = usize::try_from(c.frames) else {
        return fail(result, -2, "Frame overflow");
    };
    let first = FIRST[profile.assignment];
    let second = c.channels as usize - first;
    let mut source = GroupSource {
        primary,
        secondary,
        frames,
        position: 0,
        loaded: 0,
        ratio: ratio as usize,
        first,
        second,
        bits: config.group2_bits,
        order: profile.order(),
        ring: vec![0; 512 * second],
        rng: (first..first + second)
            .map(|ch| ((ch as u32 * 214_013 + 2_531_011) >> 16) & 32767)
            .collect(),
        panicked: false,
    };
    let channels = first + second;
    let status = {
        let read = callbacks::Reader::from_closure(channels, |pcm, capacity| {
            let outcome = catch_unwind(AssertUnwindSafe(|| {
                let mut frames = 0;
                let status = group_read_inner(&mut source, pcm, capacity, &mut frames);
                (status, frames)
            }));
            match outcome {
                Ok((0, frames)) => Ok(frames),
                Ok(_) => Err(()),
                Err(_) => {
                    source.panicked = true;
                    Err(())
                }
            }
        });
        stream(
            c,
            Some(profile),
            metadata,
            read,
            write,
            None,
            result,
        )
    };
    if source.panicked {
        fail(result, -5, "Rust group source panic")
    } else {
        status
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct State {
        calls: usize,
        fill: i32,
    }

    fn make_reader(state: &mut State) -> callbacks::Reader<'_> {
        callbacks::Reader::from_closure(1, move |pcm, _| {
            state.calls += 1;
            if state.calls == 1 && state.fill != 0 {
                pcm[0] = state.fill;
                Ok(1)
            } else {
                Ok(0)
            }
        })
    }

    fn make_source<'a>(primary: &'a mut State, secondary: &'a mut State) -> GroupSource<'a> {
        GroupSource {
            primary: make_reader(primary),
            secondary: make_reader(secondary),
            frames: 2,
            position: 0,
            loaded: 0,
            ratio: 1,
            first: 1,
            second: 1,
            bits: 24,
            order: vec![0],
            ring: vec![0; 512],
            rng: vec![0],
            panicked: false,
        }
    }

    #[test]
    fn grouped_inputs_reject_early_zero_frames_without_advancing() {
        let mut primary = State {
            calls: 0,
            fill: 256,
        };
        let mut secondary = State { calls: 0, fill: 0 };
        let mut source = make_source(&mut primary, &mut secondary);
        let mut pcm = [0; 2];
        let mut frames = 0;
        assert_eq!(group_read_inner(&mut source, &mut pcm, 2, &mut frames), -1);
        assert_eq!(source.position, 0);
        assert_eq!(frames, 0);

        let mut primary = State { calls: 0, fill: 0 };
        let mut secondary = State { calls: 0, fill: 0 };
        let mut source = make_source(&mut primary, &mut secondary);
        assert_eq!(source.load(1), Err(()));
        assert_eq!(source.loaded, 0);
    }
}
