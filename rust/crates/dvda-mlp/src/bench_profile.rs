//! Opt-in Release throughput and kernel-share benchmarks for the MLP pipeline.
use crate::analysis::decorrelation::{
    MatrixSelection, MlpMatrixAnalysis, mlp_matrix_analysis_add, mlp_matrix_analysis_init,
    mlp_matrix_analysis_reset, mlp_matrix_select,
};
use crate::analysis::matrix::MlpMatrixPrimitive;
use crate::analysis::prediction::{
    MlpPredictFilter, MlpPredictState, PredictionOutcome, mlp_predict_block,
};
use crate::analysis::search::{
    MlpSearchPlan, MlpSearchPool, MlpWireFilter, SearchOptions, mlp_search_correlation_extended,
    mlp_search_interval, mlp_search_pool_init, mlp_search_pool_select,
};
use crate::bitstream::Bits;
use crate::entropy::Coding;
use crate::syntax::parameters::MlpCodingParams;
use crate::syntax::residual::PreparedCoding;
use crate::{Config, direct::StreamIo, direct::encode_stream, format::Profile, metadata::Metadata};
use std::f64::consts::TAU;
use std::hint::black_box;
use std::time::{Duration, Instant};

const SAMPLE_RATE: u32 = 96_000;
const AU_SAMPLES: usize = 80;
const RESTART_AUS: usize = 8;
const INTERVAL_SAMPLES: usize = AU_SAMPLES * RESTART_AUS;
const STEREO_FRAMES: usize = 1_920_000;
const SIX_FRAMES: usize = 960_000;
const KERNEL_INTERVALS: usize = 500;
const KERNEL_CHANNELS: usize = 2;
const KERNEL_FRAMES: usize = KERNEL_INTERVALS * INTERVAL_SAMPLES;
const SEARCH_OPTIONS: SearchOptions = SearchOptions {
    lag: 32,
    maximum_b: 4,
    maximum_a: 8,
    perturbations: 16,
};

struct TrackIo<'a> {
    pcm: &'a [i32],
    channels: usize,
    position: usize,
    output_bytes: u64,
}

impl StreamIo for TrackIo<'_> {
    fn read(&mut self, group: usize, pcm: &mut [i32]) -> Result<usize, i32> {
        if group != 0 || !pcm.len().is_multiple_of(self.channels) {
            return Err(-3);
        }
        let remaining = self.pcm.len() / self.channels - self.position;
        let count = remaining.min(pcm.len() / self.channels);
        let start = self.position * self.channels;
        pcm[..count * self.channels]
            .copy_from_slice(&self.pcm[start..start + count * self.channels]);
        self.position += count;
        Ok(count)
    }

    fn write(&mut self, access_unit: &[u8]) -> Result<(), i32> {
        self.output_bytes += u64::try_from(access_unit.len()).map_err(|_| -4)?;
        Ok(())
    }
}

#[derive(Clone, Copy)]
struct TrackStats {
    wall: Duration,
    input_bytes: u64,
    output_bytes: u64,
    frames: usize,
    channels: usize,
}

fn harmonic_voices(t: f64) -> (f64, f64, f64) {
    let beat_slow = 0.72 + 0.22 * (TAU * 0.31 * t).sin();
    let beat_fast = 0.68 + 0.26 * (TAU * 0.47 * t).sin();
    let decay = (-0.025 * t).exp();
    let base = 0.42 * (TAU * 110.0 * t).sin()
        + 0.21 * beat_slow * (TAU * 220.0 * t + 0.35).sin()
        + 0.11 * decay * (TAU * 330.0 * t + 0.7).sin()
        + 0.06 * decay * beat_fast * (TAU * 440.0 * t + 1.1).sin();
    let aux = 0.36 * (TAU * 110.0 * t + 0.55).sin()
        + 0.18 * beat_slow * (TAU * 220.0 * t + 0.95).sin()
        + 0.08 * decay * (TAU * 495.0 * t + 0.25).sin();
    let low = 0.30 * (TAU * 55.0 * t).sin() + 0.12 * beat_fast * (TAU * 110.0 * t + 0.15).sin();
    (base, aux, low)
}

#[allow(
    clippy::cast_possible_truncation,
    reason = "Synthesized audio is clamped to the 24-bit signed range before integer conversion"
)]
fn quantize_sample(value: f64) -> i32 {
    (value.clamp(-0.95, 0.95) * 8_000_000.0).round() as i32
}

fn synthesize_pcm(frames: usize, channels: usize) -> Vec<i32> {
    let mut pcm = Vec::with_capacity(frames * channels);
    let rate = f64::from(SAMPLE_RATE);
    for position in 0..frames {
        let t = f64::from(u32::try_from(position).expect("frame index fits u32")) / rate;
        let (base, aux, low) = harmonic_voices(t);
        let voices = match channels {
            2 => [base, 0.82 * base + 0.18 * aux, 0.0, 0.0, 0.0, 0.0],
            6 => [
                base,
                0.82 * base + 0.18 * aux,
                0.58 * base + 0.22 * aux,
                0.32 * low,
                0.42 * base - 0.18 * aux + 0.08 * low,
                0.36 * base + 0.26 * aux + 0.06 * low,
            ],
            _ => unreachable!("benchmark tracks are stereo or 5.1"),
        };
        for &voice in &voices[..channels] {
            pcm.push(quantize_sample(voice));
        }
    }
    pcm
}

fn measure_track(pcm: &[i32], channels: u8, frames: usize) -> TrackStats {
    let config = Config {
        sample_rate: SAMPLE_RATE,
        bits: 24,
        channels,
        restart_interval: RESTART_AUS,
        metadata: vec![0, 0, 0x40, 0],
    };
    let profile = Profile::standard(&config);
    let metadata = [Metadata {
        start: 0,
        packet: config.metadata.clone(),
        valid_bits: 0,
    }];
    let frame_count = u64::try_from(frames).expect("frame count fits u64");
    let mut io = TrackIo {
        pcm,
        channels: usize::from(channels),
        position: 0,
        output_bytes: 0,
    };
    let begin = Instant::now();
    let result = encode_stream(&config, &profile, frame_count, None, &metadata, &mut io);
    let wall = begin.elapsed();
    assert_eq!(
        result.status, 0,
        "MLP benchmark encode failed for {channels} channels"
    );
    assert_eq!(result.input_frames, frame_count);
    let input_bytes = frame_count
        .checked_mul(u64::from(channels))
        .and_then(|samples| samples.checked_mul(3))
        .expect("input byte count fits u64");
    TrackStats {
        wall,
        input_bytes,
        output_bytes: io.output_bytes,
        frames,
        channels: usize::from(channels),
    }
}

fn print_track(label: &str, stats: TrackStats) {
    let elapsed = stats.wall.as_secs_f64().max(1e-9);
    let channels = stats.channels;
    let frames = stats.frames;
    let aus = frames / AU_SAMPLES;
    let wall_ms = elapsed * 1000.0;
    let input_bytes = stats.input_bytes;
    let output_bytes = stats.output_bytes;
    let input_u32 = u32::try_from(stats.input_bytes).expect("benchmark input fits u32");
    let output_u32 = u32::try_from(stats.output_bytes).expect("benchmark output fits u32");
    let audio_seconds = f64::from(u32::try_from(frames).expect("benchmark frames fit u32"))
        / f64::from(SAMPLE_RATE);
    let input_mib = f64::from(input_u32) / (1024.0 * 1024.0);
    let mib_s = input_mib / elapsed;
    let realtime = audio_seconds / elapsed;
    let compression = f64::from(output_u32) / f64::from(input_u32);
    println!(
        "[bench:mlp] track={label} channels={channels} frames={frames} aus={aus} wall_ms={wall_ms:.1} input_mib={input_mib:.2} mib_s={mib_s:.2} realtime={realtime:.2}x RT compression={compression:.3} output_bytes={output_bytes} input_bytes={input_bytes}"
    );
}

fn millis(duration: Duration) -> f64 {
    duration.as_secs_f64() * 1000.0
}

fn interval_slice(channel: &[i32], interval: usize) -> &[i32] {
    let start = interval * INTERVAL_SAMPLES;
    &channel[start..start + INTERVAL_SAMPLES]
}

fn split_channels(stereo: &[i32], frames: usize) -> [Vec<i32>; KERNEL_CHANNELS] {
    let mut left = Vec::with_capacity(frames);
    let mut right = Vec::with_capacity(frames);
    for pair in stereo[..frames * KERNEL_CHANNELS]
        .as_chunks::<KERNEL_CHANNELS>()
        .0
    {
        left.push(pair[0]);
        right.push(pair[1]);
    }
    [left, right]
}

fn bench_correlation(channels: &[Vec<i32>; KERNEL_CHANNELS]) -> f64 {
    let lengths = [AU_SAMPLES; RESTART_AUS];
    let mut correlation = [0.0f64; 50];
    let begin = Instant::now();
    for mono in channels {
        for interval in 0..KERNEL_INTERVALS {
            let slice = interval_slice(mono, interval);
            let status = mlp_search_correlation_extended(
                black_box(slice),
                &lengths,
                SEARCH_OPTIONS.lag,
                &mut correlation,
            );
            assert_eq!(status, 0);
            black_box(correlation[0]);
        }
    }
    millis(begin.elapsed())
}

fn bench_iir_pool(channels: &[Vec<i32>; KERNEL_CHANNELS]) -> f64 {
    let lengths = [AU_SAMPLES; RESTART_AUS];
    let mut correlations: [Vec<[f64; 50]>; KERNEL_CHANNELS] = [
        Vec::with_capacity(KERNEL_INTERVALS),
        Vec::with_capacity(KERNEL_INTERVALS),
    ];
    for (mono, prepared) in channels.iter().zip(correlations.iter_mut()) {
        for interval in 0..KERNEL_INTERVALS {
            let mut spectrum = [0.0f64; 50];
            let status = mlp_search_correlation_extended(
                interval_slice(mono, interval),
                &lengths,
                SEARCH_OPTIONS.lag,
                &mut spectrum,
            );
            assert_eq!(status, 0);
            prepared.push(spectrum);
        }
    }
    let mut search_pools = [MlpSearchPool::default(), MlpSearchPool::default()];
    for (entry, seed) in search_pools.iter_mut().zip([1u32, 2]) {
        assert_eq!(mlp_search_pool_init(entry, seed), 0);
    }
    let mut filter = MlpWireFilter::default();
    let mut reflection = [0.0f64; 8];
    let mut relative = 0.0f64;
    let begin = Instant::now();
    for (pool, prepared) in search_pools.iter_mut().zip(&correlations) {
        for spectrum in prepared {
            let status = mlp_search_pool_select(
                pool,
                black_box(spectrum),
                SEARCH_OPTIONS,
                &mut filter,
                &mut reflection,
                &mut relative,
            );
            assert_eq!(status, 0);
            black_box((filter.order, relative));
        }
    }
    millis(begin.elapsed())
}

fn bench_matrix(interleaved: &mut [i32]) -> f64 {
    let mut analysis = MlpMatrixAnalysis::default();
    assert!(mlp_matrix_analysis_init(&mut analysis, 2).is_ok());
    let qss = [0u32; 6];
    let scale_count = [1u32; 6];
    let mut matrix = [MlpMatrixPrimitive::default(); 6];
    let mut primitives = 0usize;
    let mut bypass_bits = 0u32;
    let begin = Instant::now();
    for interval in 0..KERNEL_INTERVALS {
        assert!(mlp_matrix_analysis_reset(&mut analysis).is_ok());
        let base = interval * INTERVAL_SAMPLES;
        for au in 0..RESTART_AUS {
            let start = (base + au * AU_SAMPLES) * 2;
            let status = mlp_matrix_analysis_add(
                &mut analysis,
                &mut interleaved[start..start + AU_SAMPLES * 2],
                AU_SAMPLES,
                2,
                None,
            );
            assert!(status.is_ok());
        }
        let ratio = [
            analysis.covariance[0] / analysis.energy[0],
            analysis.covariance[7] / analysis.energy[1],
            0.0,
            0.0,
            0.0,
            0.0,
        ];
        primitives = 0;
        bypass_bits = 0;
        let status = mlp_matrix_select(MatrixSelection {
            covariance: &analysis.covariance,
            ratio: &ratio,
            channels: 2,
            fixed: 0,
            samples: analysis.samples,
            qss: &qss,
            scale_count: &scale_count,
            allow_bypass: false,
            matrix: &mut matrix,
            primitives: &mut primitives,
            bypass_bits: &mut bypass_bits,
        });
        assert!(status.is_ok());
        black_box((primitives, bypass_bits));
    }
    millis(begin.elapsed())
}

fn predict_filter(wire: &MlpWireFilter) -> MlpPredictFilter {
    MlpPredictFilter {
        changed: 0,
        order: wire.order,
        coefficient: wire.coefficient,
    }
}

fn build_plan(slice: &[i32]) -> MlpSearchPlan {
    let mut pool = MlpSearchPool::default();
    assert_eq!(mlp_search_pool_init(&mut pool, 1), 0);
    let mut plan = MlpSearchPlan::default();
    let status = mlp_search_interval(
        Some(&mut pool),
        slice,
        &[AU_SAMPLES; RESTART_AUS],
        SEARCH_OPTIONS,
        0,
        &mut plan,
    );
    assert_eq!(status, 0);
    plan
}

fn bench_predict(channels: &[Vec<i32>; KERNEL_CHANNELS]) -> (f64, usize) {
    let resolved = [
        build_plan(&channels[0][..INTERVAL_SAMPLES]),
        build_plan(&channels[1][..INTERVAL_SAMPLES]),
    ];
    let mut output = [0i32; AU_SAMPLES];
    let mut fallback_blocks = 0usize;
    let begin = Instant::now();
    for (mono, plan) in channels.iter().zip(&resolved) {
        for interval in 0..KERNEL_INTERVALS {
            let slice = interval_slice(mono, interval);
            let mut state = MlpPredictState::default();
            for au in 0..RESTART_AUS {
                let block = &slice[au * AU_SAMPLES..au * AU_SAMPLES + AU_SAMPLES];
                let mut direct = predict_filter(&plan.a);
                let mut feedback = (plan.b.order != 0).then(|| predict_filter(&plan.b));
                let outcome = mlp_predict_block(
                    &mut direct,
                    feedback.as_mut(),
                    &mut state,
                    0,
                    black_box(block),
                    &mut output,
                    u32::from(au == 0),
                )
                .expect("valid benchmark prediction block");
                fallback_blocks += usize::from(outcome == PredictionOutcome::Fallback);
                black_box(&output);
            }
        }
    }
    (millis(begin.elapsed()), fallback_blocks)
}

fn bench_entropy(channels: &[Vec<i32>; KERNEL_CHANNELS]) -> f64 {
    let begin = Instant::now();
    for mono in channels {
        let mut coding = Coding::default();
        for interval in 0..KERNEL_INTERVALS {
            let slice = interval_slice(mono, interval);
            for au in 0..RESTART_AUS {
                let block = &slice[au * AU_SAMPLES..au * AU_SAMPLES + AU_SAMPLES];
                coding = crate::entropy::select(black_box(block), 0, coding);
                black_box((coding.mode, coding.width, coding.offset));
            }
        }
    }
    millis(begin.elapsed())
}

fn bench_bitstream(channels: &[Vec<i32>; KERNEL_CHANNELS]) -> f64 {
    let mut prepared_codings = Vec::with_capacity(KERNEL_CHANNELS * KERNEL_INTERVALS * RESTART_AUS);
    for mono in channels {
        let mut previous = MlpCodingParams::default();
        for interval in 0..KERNEL_INTERVALS {
            let slice = interval_slice(mono, interval);
            for au in 0..RESTART_AUS {
                let block = &slice[au * AU_SAMPLES..au * AU_SAMPLES + AU_SAMPLES];
                previous = crate::pipeline::channels::select(block, 0, previous, false, 32);
                prepared_codings.push(
                    PreparedCoding::prepare(&previous, 0).expect("prepared benchmark coding"),
                );
            }
        }
    }
    let begin = Instant::now();
    let mut index = 0usize;
    for mono in channels {
        for interval in 0..KERNEL_INTERVALS {
            let slice = interval_slice(mono, interval);
            let mut writer = Bits::with_capacity(512);
            for au in 0..RESTART_AUS {
                let block = &slice[au * AU_SAMPLES..au * AU_SAMPLES + AU_SAMPLES];
                let coding = prepared_codings[index];
                index += 1;
                for &sample in block {
                    coding
                        .put(&mut writer, sample)
                        .expect("selected benchmark entropy code");
                }
                writer.put(1, 1);
            }
            black_box(writer.seal(false));
        }
    }
    millis(begin.elapsed())
}

fn profile_kernels(stereo: &[i32]) {
    let channels = split_channels(stereo, KERNEL_FRAMES);
    let mut interleaved = stereo[..KERNEL_FRAMES * KERNEL_CHANNELS].to_vec();
    let correlation_ms = bench_correlation(&channels);
    let iir_ms = bench_iir_pool(&channels);
    let matrix_ms = bench_matrix(&mut interleaved);
    let (predict_ms, fallback_blocks) = bench_predict(&channels);
    let entropy_ms = bench_entropy(&channels);
    let bitstream_ms = bench_bitstream(&channels);
    let total = correlation_ms + iir_ms + matrix_ms + predict_ms + entropy_ms + bitstream_ms;
    let denominator = total.max(1e-9);
    let kernels = [
        ("correlation", correlation_ms),
        ("iir_pool", iir_ms),
        ("matrix_select", matrix_ms),
        ("predict", predict_ms),
        ("entropy_select", entropy_ms),
        ("bitstream", bitstream_ms),
    ];
    for (name, duration_ms) in kernels {
        let share = duration_ms / denominator * 100.0;
        println!(
            "[bench:mlp] kernel={name} intervals={KERNEL_INTERVALS} channels={KERNEL_CHANNELS} ms={duration_ms:.3} share={share:.1}%"
        );
    }
    println!(
        "[bench:mlp] kernels_total intervals={KERNEL_INTERVALS} channels={KERNEL_CHANNELS} ms={total:.3} predict_fallback_blocks={fallback_blocks}"
    );
}

#[test]
#[ignore = "opt-in release benchmark; run with --release -- --ignored --nocapture"]
fn bench_mlp_long_track_profile() {
    let stereo_pcm = synthesize_pcm(STEREO_FRAMES, 2);
    let stereo = measure_track(&stereo_pcm, 2, STEREO_FRAMES);
    print_track("stereo-96k-24bit-20s", stereo);
    let six_pcm = synthesize_pcm(SIX_FRAMES, 6);
    let six = measure_track(&six_pcm, 6, SIX_FRAMES);
    print_track("5.1-96k-24bit-10s", six);
    drop(six_pcm);
    profile_kernels(&stereo_pcm);
}
