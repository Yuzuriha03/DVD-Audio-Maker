//! Safe, synchronous direct-link streaming API. No DLL loading is involved.
use crate::{Config, ffi, format::Profile, metadata::Metadata};
use std::ffi::c_void;
use std::panic::{AssertUnwindSafe, catch_unwind};

/// PCM is signed 24-bit, left-aligned for 16/20-bit precision. Reads return frames,
/// not samples, and may fragment a request. Zero means EOF for unknown-length
/// input; a known-length input treats premature zero and `Err` as failures.
/// Grouped reads use DVD assignment order within each group; uniform reads use
/// canonical speaker order. Output is one access unit per call.
pub trait StreamIo {
    /// # Errors
    /// Implementations return an error if PCM input cannot be read. The encoder
    /// maps callback errors to input failure rather than preserving their code.
    fn read(&mut self, group: usize, pcm: &mut [i32]) -> Result<usize, i32>;
    /// # Errors
    /// Implementations return an error if the access unit cannot be written.
    /// The encoder maps callback errors to output failure.
    fn write(&mut self, access_unit: &[u8]) -> Result<(), i32>;
    /// Called only by `encode_stream_with_stamp_refresh`, after a complete
    /// packet separator. Return None to repeat it, or a replacement with the
    /// same outer header/length, start = 0 and `valid_bits` = 0. Errors abort.
    ///
    /// # Errors
    /// Overrides may fail when replacement metadata cannot be obtained. The
    /// default implementation always succeeds without replacing the stamp.
    fn refresh_stamp(&mut self) -> Result<Option<Metadata>, i32> {
        Ok(None)
    }
    fn cancelled(&mut self) -> bool {
        false
    }
}

/// Counts and statuses follow the differential ABI: 0 success, -1 invalid
/// configuration, -2 allocation/size failure, -3 input/cancellation, -4 output,
/// -5 encoding failure/panic. `error` contains the diagnostic when available,
/// including FIFO delivery-rate and access-unit size limits.
/// Discard all output on any nonzero final status.
/// Allocation exhaustion in internal infallible allocations can still abort.
pub type StreamResult = ffi::EncoderResult;

struct Context<'a, I> {
    io: &'a mut I,
    channels: [usize; 2],
    panicked: bool,
}
unsafe extern "C" fn read<I: StreamIo>(
    p: *mut c_void,
    pcm: *mut i32,
    capacity: usize,
    frames: *mut usize,
) -> i32 {
    unsafe { read_group::<I>(p, pcm, capacity, frames, 0) }
}
unsafe extern "C" fn read_second<I: StreamIo>(
    p: *mut c_void,
    pcm: *mut i32,
    capacity: usize,
    frames: *mut usize,
) -> i32 {
    unsafe { read_group::<I>(p, pcm, capacity, frames, 1) }
}
/// # Safety
/// `p` must point to a live `Context<I>` for this `I`, and no other reference to it may be in use.
/// `pcm` must be valid for `capacity * channels[group]` writes, `frames` must be valid for a write,
/// and `group` must be 0 or 1.
unsafe fn read_group<I: StreamIo>(
    p: *mut c_void,
    pcm: *mut i32,
    capacity: usize,
    frames: *mut usize,
    group: usize,
) -> i32 {
    let context = unsafe { &mut *p.cast::<Context<'_, I>>() };
    match catch_unwind(AssertUnwindSafe(|| {
        if context.io.cancelled() {
            return Err(-3);
        }
        let buffer =
            unsafe { std::slice::from_raw_parts_mut(pcm, capacity * context.channels[group]) };
        context.io.read(group, buffer)
    })) {
        Ok(Ok(count)) if count <= capacity => {
            unsafe {
                *frames = count;
            }
            0
        }
        Ok(_) => -3,
        Err(_) => {
            context.panicked = true;
            -3
        }
    }
}
unsafe extern "C" fn write<I: StreamIo>(p: *mut c_void, bytes: *const u8, size: usize) -> i32 {
    let context = unsafe { &mut *p.cast::<Context<'_, I>>() };
    match catch_unwind(AssertUnwindSafe(|| {
        if context.io.cancelled() {
            return Err(-4);
        }
        // A null pointer is only valid for an empty block.
        let data = if size == 0 {
            &[]
        } else {
            unsafe { std::slice::from_raw_parts(bytes, size) }
        };
        context.io.write(data)
    })) {
        Ok(Ok(())) => 0,
        Ok(Err(_)) => -4,
        Err(_) => {
            context.panicked = true;
            -4
        }
    }
}

/// The safe direct API owns all raw context/result pointers at this boundary.
/// The exported C functions retain their signatures for external callers.
#[derive(Clone, Copy)]
enum FfiCall<'a> {
    Layout {
        config: &'a ffi::EncoderConfig,
        assignment: usize,
    },
    Depths {
        config: &'a ffi::EncoderConfig,
        assignment: usize,
        group2_bits: u8,
    },
    Groups(&'a ffi::GroupsConfig),
    Refresh {
        config: &'a ffi::EncoderConfig,
        profile: &'a Profile,
    },
}

#[allow(
    clippy::cast_possible_truncation,
    reason = "Direct adapter lengths are bounded by callback buffers and C ABI field widths before conversion"
)]
fn invoke_ffi<I: StreamIo>(call: FfiCall<'_>, context: &mut Context<'_, I>) -> StreamResult {
    let p = (&raw mut *context).cast::<c_void>();
    let mut result = StreamResult::default();
    match call {
        FfiCall::Layout { config, assignment } => {
            // SAFETY: config and its metadata are borrowed for the synchronous call;
            // context/result are live, exclusive stack objects and callbacks are serial.
            unsafe {
                ffi::mlp_encode_stream_layout(
                    config,
                    assignment as u32,
                    Some(read::<I>),
                    p,
                    Some(write::<I>),
                    p,
                    &raw mut result,
                );
            }
        }
        FfiCall::Depths {
            config,
            assignment,
            group2_bits,
        } => {
            // SAFETY: same owned synchronous borrows as the layout branch.
            unsafe {
                ffi::mlp_encode_stream_depths(
                    config,
                    assignment as u32,
                    group2_bits.into(),
                    Some(read::<I>),
                    p,
                    Some(write::<I>),
                    p,
                    &raw mut result,
                );
            }
        }
        FfiCall::Groups(config) => {
            // SAFETY: both callbacks borrow the same context sequentially, as
            // required by the grouped ABI; no pointer escapes this invocation.
            unsafe {
                ffi::mlp_encode_stream_groups(
                    config,
                    Some(read::<I>),
                    p,
                    Some(read_second::<I>),
                    p,
                    Some(write::<I>),
                    p,
                    &raw mut result,
                );
            }
        }
        FfiCall::Refresh { config, profile } => {
            // The synchronous callbacks borrow the context sequentially, never
            // retaining a reference across a read, write, or refresh invocation.
            let mut refresh = || unsafe { (&mut *p.cast::<Context<'_, I>>()).io.refresh_stamp() };
            // SAFETY: the refresh closure and all ABI borrows end with this call.
            result = unsafe {
                ffi::encode_stream_with_stamp_refresh(
                    config,
                    profile.clone(),
                    read::<I>,
                    p,
                    write::<I>,
                    p,
                    &mut refresh,
                )
            };
        }
    }
    result
}

/// Encode with bounded restart/FIFO buffering and shared ABI validation/timing.
/// `secondary_frames = Some(n)` selects independent native-rate group input;
/// `None` selects interleaved uniform-rate input, including mixed-depth layouts.
/// With `panic = "unwind"`, callback panics are caught before crossing an extern
/// boundary and return -5. With `panic = "abort"` (the workspace release profile),
/// a panic terminates the process; callbacks should return errors instead.
/// Calls are independent and may run concurrently or reentrantly.
pub fn encode_stream<I: StreamIo>(
    config: &Config,
    profile: &Profile,
    frames: u64,
    secondary_frames: Option<u64>,
    metadata: &[Metadata],
    io: &mut I,
) -> StreamResult {
    encode_stream_inner(
        config,
        profile,
        frames,
        secondary_frames,
        metadata,
        io,
        false,
    )
}

/// Like `encode_stream` for interleaved input, with per-call metadata refresh
/// at complete packet boundaries. A clock/provider error aborts encoding.
/// Requires exactly one complete initial packet. Explicit timelines should use
/// `encode_stream`; refresh callbacks are never called on that path.
pub fn encode_stream_with_stamp_refresh<I: StreamIo>(
    config: &Config,
    profile: &Profile,
    frames: u64,
    metadata: &[Metadata],
    io: &mut I,
) -> StreamResult {
    encode_stream_inner(config, profile, frames, None, metadata, io, true)
}

/// Encode an interleaved stream whose length is discovered at EOF. Live stamp
/// refresh is required because the metadata timeline is extended while reading.
pub fn encode_stream_with_stamp_refresh_unknown<I: StreamIo>(
    config: &Config,
    profile: &Profile,
    metadata: &[Metadata],
    io: &mut I,
) -> StreamResult {
    encode_stream_inner(config, profile, u64::MAX, None, metadata, io, true)
}

#[allow(
    clippy::cast_possible_truncation,
    reason = "Validated PCM geometry and stream counters use the C adapter's protocol-width fields"
)]
fn encode_stream_inner<I: StreamIo>(
    config: &Config,
    profile: &Profile,
    frames: u64,
    secondary_frames: Option<u64>,
    metadata: &[Metadata],
    io: &mut I,
    refresh_stamps: bool,
) -> StreamResult {
    let mut result = StreamResult::default();
    if !(1..=6).contains(&config.channels)
        || !profile.valid(config)
        || config.restart_interval > 32
        || metadata.len() > 4096
        || (refresh_stamps
            && (profile.group2_rate != config.sample_rate
                || metadata.len() != 1
                || metadata[0].valid_bits != 0))
    {
        result.status = -1;
        return result;
    }
    let mut records = Vec::new();
    if records.try_reserve_exact(metadata.len()).is_err() {
        result.status = -2;
        return result;
    }
    for record in metadata {
        let Ok(size) = u32::try_from(record.packet.len()) else {
            result.status = -1;
            return result;
        };
        records.push(ffi::StampRecord {
            start: record.start,
            size,
            packet: record.packet.as_ptr(),
            valid_bits: record.valid_bits,
        });
    }
    let primary = ffi::EncoderConfig {
        struct_size: size_of::<ffi::EncoderConfig>() as u32,
        abi_version: 1,
        sample_rate: config.sample_rate,
        bits: config.bits.into(),
        channels: config.channels.into(),
        restart_interval: config.restart_interval as u32,
        frames,
        metadata: records.as_ptr(),
        metadata_count: records.len(),
    };
    let first = crate::format::FIRST[profile.assignment];
    let mut context = Context {
        io,
        channels: if secondary_frames.is_some() {
            [first, config.channels as usize - first]
        } else {
            [config.channels as usize, 0]
        },
        panicked: false,
    };
    if refresh_stamps {
        result = invoke_ffi(
            FfiCall::Refresh {
                config: &primary,
                profile,
            },
            &mut context,
        );
    } else if let Some(group2_frames) = secondary_frames {
        let groups = ffi::GroupsConfig {
            struct_size: size_of::<ffi::GroupsConfig>() as u32,
            primary,
            assignment: profile.assignment as u32,
            group2_sample_rate: profile.group2_rate,
            group2_bits: profile.group2_bits.into(),
            group2_frames,
        };
        result = invoke_ffi(FfiCall::Groups(&groups), &mut context);
    } else if profile.group2_rate != config.sample_rate {
        result.status = -1;
    } else if first < config.channels as usize {
        result = invoke_ffi(
            FfiCall::Depths {
                config: &primary,
                assignment: profile.assignment,
                group2_bits: profile.group2_bits,
            },
            &mut context,
        );
    } else {
        result = invoke_ffi(
            FfiCall::Layout {
                config: &primary,
                assignment: profile.assignment,
            },
            &mut context,
        );
    }
    if context.panicked {
        ffi::fail(&mut result, -5, "Rust stream callback panic");
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn live_stamp_matches_explicit_timeline_and_contains_callback_failures() {
        struct LiveIo {
            io: Io,
            calls: usize,
            mode: u8,
        }
        impl StreamIo for LiveIo {
            fn read(&mut self, group: usize, pcm: &mut [i32]) -> Result<usize, i32> {
                self.io.read(group, pcm)
            }
            fn write(&mut self, bytes: &[u8]) -> Result<(), i32> {
                self.io.write(bytes)
            }
            fn refresh_stamp(&mut self) -> Result<Option<Metadata>, i32> {
                self.calls += 1;
                match self.mode {
                    1 => Err(-5),
                    2 => panic!("stamp source panic"),
                    3 => Ok(Some(Metadata {
                        start: 0,
                        packet: vec![0, 0, 64, 0],
                        valid_bits: 0,
                    })),
                    _ if self.calls == 1 => Ok(Some(Metadata {
                        start: 0,
                        packet: vec![0, 1, 64, 0, 255],
                        valid_bits: 0,
                    })),
                    _ => Ok(None),
                }
            }
        }
        let config = Config {
            sample_rate: 48000,
            bits: 24,
            channels: 2,
            restart_interval: 8,
            metadata: Vec::new(),
        };
        let profile = Profile::standard(&config);
        let original = Metadata {
            start: 0,
            packet: vec![0, 1, 64, 0, 0],
            valid_bits: 0,
        };
        let timeline = [
            original.clone(),
            Metadata {
                start: 50,
                packet: vec![0, 1, 64, 0, 255],
                valid_bits: 0,
            },
        ];
        let mut expected = LiveIo {
            io: Io {
                mode: 0,
                output: Vec::new(),
            },
            calls: 0,
            mode: 2,
        };
        assert_eq!(
            encode_stream(&config, &profile, 6200, None, &timeline, &mut expected).status,
            0
        );
        assert_eq!(expected.calls, 0);
        for mode in 0..4 {
            let mut actual = LiveIo {
                io: Io {
                    mode: 0,
                    output: Vec::new(),
                },
                calls: 0,
                mode,
            };
            let result = encode_stream_with_stamp_refresh(
                &config,
                &profile,
                6200,
                std::slice::from_ref(&original),
                &mut actual,
            );
            assert_eq!(result.status, if mode == 0 { 0 } else { -5 });
            if mode == 0 {
                assert_eq!(actual.calls, 3);
                assert_eq!(actual.io.output, expected.io.output);
            }
        }
    }

    struct FiniteIo {
        pcm: Vec<i32>,
        position: usize,
        output: Vec<u8>,
    }
    impl StreamIo for FiniteIo {
        fn read(&mut self, _: usize, pcm: &mut [i32]) -> Result<usize, i32> {
            let channels = 2;
            let remaining = self.pcm.len() / channels - self.position;
            let count = remaining.min(pcm.len() / channels);
            let start = self.position * channels;
            pcm[..count * channels].copy_from_slice(&self.pcm[start..start + count * channels]);
            self.position += count;
            Ok(count)
        }
        fn write(&mut self, bytes: &[u8]) -> Result<(), i32> {
            self.output.extend_from_slice(bytes);
            Ok(())
        }
    }

    #[test]
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "This fixture uses bounded stream lengths and deliberately reinterprets signed C error bytes as UTF-8 bytes"
    )]
    fn unknown_length_matches_known_output_and_pads_the_final_access_unit() {
        let config = Config {
            sample_rate: 48000,
            bits: 24,
            channels: 2,
            restart_interval: 8,
            metadata: Vec::new(),
        };
        let profile = Profile::standard(&config);
        let metadata = [Metadata {
            start: 0,
            packet: vec![0, 1, 64, 0, 0],
            valid_bits: 0,
        }];
        for frames in [1, 39, 40, 41, 123, 319, 320, 321, 800, 801, 817, 1280, 5000] {
            let pcm: Vec<_> = (0..frames * 2)
                .map(|index| ((index as i32 * 17) % 1000 - 500) << 8)
                .collect();
            let mut known = FiniteIo {
                pcm: pcm.clone(),
                position: 0,
                output: Vec::new(),
            };
            let known_result =
                encode_stream(&config, &profile, frames, None, &metadata, &mut known);
            let mut unknown = FiniteIo {
                pcm,
                position: 0,
                output: Vec::new(),
            };
            let unknown_result = encode_stream_with_stamp_refresh_unknown(
                &config,
                &profile,
                &metadata,
                &mut unknown,
            );
            assert_eq!(known_result.status, 0, "known input length {frames}");
            let error: Vec<_> = unknown_result
                .error
                .iter()
                .take_while(|&&byte| byte != 0)
                .map(|&byte| byte.to_ne_bytes()[0])
                .collect();
            assert_eq!(
                unknown_result.status,
                0,
                "unknown input length {frames}: {}",
                String::from_utf8_lossy(&error)
            );
            assert_eq!(known_result.input_frames, frames);
            assert_eq!(unknown_result.input_frames, frames);
            assert_eq!(known_result.encoded_frames, frames.div_ceil(40) * 40);
            assert_eq!(unknown_result.encoded_frames, known_result.encoded_frames);
            assert_eq!(unknown.output, known.output, "output length {frames}");
        }
        let mut empty = FiniteIo {
            pcm: Vec::new(),
            position: 0,
            output: Vec::new(),
        };
        let result =
            encode_stream_with_stamp_refresh_unknown(&config, &profile, &metadata, &mut empty);
        assert_eq!(result.status, -3);
        assert_eq!(empty.output, [] as [u8; 0]);
    }

    struct Io {
        mode: u8,
        output: Vec<u8>,
    }
    impl StreamIo for Io {
        fn read(&mut self, _: usize, pcm: &mut [i32]) -> Result<usize, i32> {
            assert!(self.mode != 1, "input panic");
            pcm.fill(0);
            Ok(if self.mode == 2 {
                usize::MAX
            } else {
                pcm.len() / 2
            })
        }
        fn write(&mut self, bytes: &[u8]) -> Result<(), i32> {
            assert!(self.mode != 3, "output panic");
            if self.mode == 4 {
                return Err(1);
            }
            self.output.extend_from_slice(bytes);
            Ok(())
        }
        fn cancelled(&mut self) -> bool {
            self.mode == 5
        }
    }
    #[test]
    fn mixed_depth_direct_stream_preserves_counts_and_output_accounting() {
        struct FourChannels {
            output: Vec<u8>,
        }
        impl StreamIo for FourChannels {
            fn read(&mut self, group: usize, pcm: &mut [i32]) -> Result<usize, i32> {
                assert_eq!(group, 0);
                assert_eq!(pcm.len() % 4, 0);
                pcm.fill(0);
                Ok(pcm.len() / 4)
            }
            fn write(&mut self, bytes: &[u8]) -> Result<(), i32> {
                self.output.extend_from_slice(bytes);
                Ok(())
            }
        }

        let config = Config {
            sample_rate: 48000,
            bits: 24,
            channels: 4,
            restart_interval: 8,
            metadata: Vec::new(),
        };
        let profile = Profile {
            assignment: 3,
            group2_bits: 16,
            group2_rate: 48000,
        };
        let metadata = [Metadata {
            start: 0,
            packet: vec![0, 0, 64, 0],
            valid_bits: 0,
        }];
        let mut io = FourChannels { output: Vec::new() };
        let result = encode_stream(&config, &profile, 41, None, &metadata, &mut io);
        assert_eq!(result.status, 0);
        assert_eq!(result.input_frames, 41);
        assert_eq!(result.encoded_frames, 80);
        assert_eq!(result.output_bytes, io.output.len() as u64);
    }

    #[test]
    #[allow(
        clippy::cast_possible_truncation,
        reason = "The grouped fixture derives bounded secondary frame counts before usize indexing"
    )]
    fn grouped_direct_streams_are_bounded_and_independent() {
        struct Groups {
            channels: [usize; 2],
            reads: [usize; 2],
            panic_group: Option<usize>,
            output: Vec<u8>,
        }
        impl StreamIo for Groups {
            fn read(&mut self, group: usize, pcm: &mut [i32]) -> Result<usize, i32> {
                assert_ne!(self.panic_group, Some(group), "group callback panic");
                assert_eq!(pcm.len() % self.channels[group], 0);
                let frames = (pcm.len() / self.channels[group]).min(7);
                pcm[..frames * self.channels[group]].fill(0);
                self.reads[group] += frames;
                Ok(frames)
            }
            fn write(&mut self, bytes: &[u8]) -> Result<(), i32> {
                self.output.extend_from_slice(bytes);
                Ok(())
            }
        }
        let run = |rate, panic_group| {
            let config = Config {
                sample_rate: 96000,
                bits: 24,
                channels: 6,
                restart_interval: 8,
                metadata: Vec::new(),
            };
            let profile = Profile {
                assignment: 20,
                group2_bits: 20,
                group2_rate: rate,
            };
            let first = crate::format::FIRST[profile.assignment];
            let mut io = Groups {
                channels: [first, 6 - first],
                reads: [0; 2],
                panic_group,
                output: Vec::new(),
            };
            let secondary = 802 / u64::from(96000 / rate);
            let records = [Metadata {
                start: 0,
                packet: vec![0, 0, 64, 0],
                valid_bits: 0,
            }];
            let result = encode_stream(&config, &profile, 802, Some(secondary), &records, &mut io);
            if panic_group.is_some() {
                assert_eq!(result.status, -5);
            } else {
                assert_eq!(result.status, 0);
                assert_eq!(result.input_frames, 802);
                assert_eq!(io.reads, [802, secondary as usize]);
                assert_eq!(result.output_bytes, io.output.len() as u64);
            }
            let invalid = encode_stream(
                &config,
                &profile,
                802,
                Some(secondary + 1),
                &records,
                &mut io,
            );
            assert_eq!(invalid.status, -1);
            io.output
        };
        for rate in [48000, 96000] {
            let expected = run(rate, None);
            std::thread::scope(|scope| {
                let calls: Vec<_> = (0..8).map(|_| scope.spawn(|| run(rate, None))).collect();
                for call in calls {
                    assert_eq!(call.join().unwrap(), expected);
                }
            });
            run(rate, Some(0));
            run(rate, Some(1));
        }
    }

    #[test]
    fn bounds_panics_cancellation_and_success() {
        let config = Config {
            sample_rate: 48000,
            bits: 24,
            channels: 2,
            restart_interval: 8,
            metadata: Vec::new(),
        };
        let profile = Profile::standard(&config);
        let records = [Metadata {
            start: 0,
            packet: vec![0, 0, 64, 0],
            valid_bits: 0,
        }];
        for (mode, status) in [(0, 0), (1, -5), (2, -3), (3, -5), (4, -4), (5, -3)] {
            let mut io = Io {
                mode,
                output: Vec::new(),
            };
            let r = encode_stream(&config, &profile, 41, None, &records, &mut io);
            assert_eq!(r.status, status);
            if status == 0 {
                assert_eq!(r.input_frames, 41);
                assert_eq!(r.encoded_frames, 80);
                assert_eq!(r.output_bytes, io.output.len() as u64);
            }
        }
    }
}
