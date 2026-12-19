use crate::ffi::{
    EncoderConfig, EncoderResult,
    callbacks::{Reader, Writer},
};
use crate::{Config, format::Profile, metadata::Metadata};
use std::{cell::Cell, rc::Rc};

pub(crate) struct HostIo<'read, 'write, 'io_read, 'io_write, 'refresh> {
    pub read: &'read mut Reader<'io_read>,
    pub write: &'write mut Writer<'io_write>,
    pub stamp_refresh: Option<&'refresh mut dyn FnMut() -> Result<Option<Metadata>, i32>>,
}

#[allow(
    clippy::cast_possible_truncation,
    clippy::too_many_lines,
    reason = "Host configuration is admitted before protocol-width conversion, and callback failure/cancellation priorities remain in one orchestration function"
)]
pub(crate) fn encode_stream(
    config: &EncoderConfig,
    c: &Config,
    profile: &Profile,
    records: &[Metadata],
    io: HostIo<'_, '_, '_, '_, '_>,
    result: &mut EncoderResult,
) -> i32 {
    use crate::pipeline::encode::{IntervalOutput, OutputFormat, encode};
    use crate::pipeline::input::CallbackInput;
    use crate::pipeline::prepare::MatrixInterval;
    let channels = c.channels as usize;
    let shift = u32::from(c.sample_rate > 48000) + u32::from(c.sample_rate > 96000);
    let samples = 40usize << shift;
    let unknown = config.frames == u64::MAX;
    let source_frames = if unknown {
        usize::MAX
    } else {
        let Ok(frames) = usize::try_from(config.frames) else {
            return -1;
        };
        frames
    };
    let frames = if unknown {
        usize::MAX
    } else {
        let Some(frames) = source_frames
            .checked_add(samples - 1)
            .map(|n| n / samples * samples)
        else {
            return -1;
        };
        frames
    };
    if !unknown && frames / samples > u32::MAX as usize {
        return -1;
    }
    let rate_code = (u32::from([44100, 88200, 176_400].contains(&c.sample_rate)) * 8) | shift;
    let rate_field = 0x8000 | ((if rate_code & 8 != 0 { 3482 } else { 3200 }) >> shift);
    let format = OutputFormat {
        channels,
        sample_rate: c.sample_rate,
        rate_field,
        major: crate::header::major(c, profile, rate_code, rate_field, samples as u32),
    };
    let mut order = [0; 6];
    order[..channels].copy_from_slice(&profile.order());
    let mut depths = [0; 6];
    for (ch, depth) in depths.iter_mut().enumerate().take(channels) {
        *depth = u32::from(profile.depth(c, ch));
    }
    let status = Cell::new(0);
    let input_frames = Cell::new(0u64);
    let read = io.read;
    let mut refresh = io.stamp_refresh;
    let Some(initial_stamp) = crate::pipeline::stamp::mlp_stamp_init(
        records,
        if unknown {
            1
        } else {
            (frames / samples) as u64
        },
    ) else {
        return -1;
    };
    let stamp_limit = Rc::new(Cell::new(if unknown {
        1
    } else {
        (frames / samples) as u64
    }));
    let mut stamp = initial_stamp;
    if unknown {
        crate::pipeline::stamp::mlp_stamp_share_limit(&mut stamp, &stamp_limit);
    }
    let callback_limit = Rc::clone(&stamp_limit);
    let mut pcm = CallbackInput {
        channels,
        bits: u32::from(c.bits),
        depths,
        order,
        au_samples: samples,
        frames,
        source_frames,
        position: 0,
        failed: false,
        pcm: Vec::new(),
        callback: |buffer: &mut [i32], capacity: usize| {
            let received = read.read(buffer, capacity).map_err(|()| {
                status.set(-3);
            })?;
            input_frames.set(input_frames.get() + received as u64);
            if unknown {
                callback_limit.set(input_frames.get().div_ceil(samples as u64).max(1));
            }
            Ok(received)
        },
        stamp_refresh: || match refresh.as_mut() {
            Some(source) => source(),
            None => Ok(None),
        },
    };
    let mut matrix = MatrixInterval {
        original_scale: true,
        enable_matrix: true,
        joint_search: true,
        ..Default::default()
    };
    let mut pending = IntervalOutput {
        au: Vec::new(),
        maximum_lsbs: 0,
        restart: crate::syntax::restart::MlpRestart::default(),
        failure: None,
    };
    let mut queue = crate::output::queue::MlpOutputQueue::mlp_output_queue_init();
    let mut au_bytes = Vec::with_capacity(8192);
    let ok = encode(
        &mut pcm,
        &crate::pipeline::encode::EncodeOptions {
            format: &format,
            restart_interval: c.restart_interval as u32,
            cycle: c.sample_rate / samples as u32,
            predict: true,
            allow_bypass: false,
        },
        Some(&mut matrix),
        &mut pending,
        &mut queue,
        Some(&mut stamp),
        &mut |words| {
            if words.len() > 4095 {
                return false;
            }
            au_bytes.clear();
            au_bytes.reserve(words.len() * 2);
            for &word in words {
                au_bytes.extend_from_slice(&(word as u16).to_be_bytes());
            }
            if io.write.write(&au_bytes).is_err() {
                status.set(-4);
                return false;
            }
            result.access_units += 1;
            result.output_bytes += au_bytes.len() as u64;
            true
        },
    );
    queue.mlp_output_queue_dispose();
    result.input_frames = input_frames.get();
    if unknown && result.input_frames == 0 {
        return -3;
    }
    if ok.is_ok() {
        result.encoded_frames = pcm.frames as u64;
        0
    } else if status.get() != 0 {
        status.get()
    } else if pcm.failed {
        -3
    } else if let Some(failure) = pending.failure {
        crate::ffi::fail(result, -5, failure.message())
    } else {
        -5
    }
}
