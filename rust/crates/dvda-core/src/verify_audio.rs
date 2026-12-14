//! Reconstruct the encoding input and compare full decoded PCM without changing
//! either the source or the encoded file, using bounded linked streams.
#[cfg(test)]
use crate::media;
use dvda_native::media::Callbacks;
#[cfg(test)]
use dvda_native::media::{Operation, OutputFormat, Request};
use serde_json::Value;
use std::path::{Path, PathBuf};
/// # Errors
/// Returns an error on cancellation, missing source/encoded files, invalid
/// sample rate, bit depth or channel count, or an unknown legacy external MLP
/// conversion policy. Decode/comparison errors, including unequal PCM, are
/// propagated from the streaming verifier.
pub fn track(
    library: &Path,
    _root: &Path,
    track: &Value,
    caller: &mut dyn Callbacks,
) -> Result<(), String> {
    if caller.cancelled() {
        return Err("成品验证已取消。".into());
    }
    let path = |key| {
        track
            .get(key)
            .and_then(Value::as_str)
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .ok_or_else(|| format!("Missing track {key}"))
    };
    let source = path("src")?;
    let encoded = path("mlp")?;
    if !source.is_file() || !encoded.is_file() {
        return Err("缺少源音频或编码文件，无法完成逐轨校验。".into());
    }
    let mode = track["mlp_source"].as_str().unwrap_or_default();
    let builtin = mode == "mlp-batch";
    let lpcm = mode == "lpcm";
    let rate = track["sr"]
        .as_i64()
        .and_then(|v| u32::try_from(v).ok())
        .filter(|v| *v > 1000)
        .ok_or("Invalid verification sample rate")?;
    let bits = track["bits"]
        .as_i64()
        .and_then(|v| u32::try_from(v).ok())
        .filter(|v| matches!(v, 16 | 20 | 24))
        .ok_or("Invalid verification bit depth")?;
    let channels = track["ch"]
        .as_i64()
        .and_then(|v| u32::try_from(v).ok())
        .filter(|v| (1..=6).contains(v))
        .ok_or("Invalid verification channel count")?;
    if !builtin
        && !lpcm
        && (track["ext_resampled"].as_bool() == Some(true) || !track["resample_to"].is_null())
    {
        return Err("旧外部 MLP 的转换策略未知，不能代替 PCM 一致性校验。".into());
    }
    let dither = should_dither_source(track, builtin, lpcm, bits);
    crate::verify_audio_stream::compare(
        &crate::verify_audio_stream::CompareJob {
            library,
            source: &source,
            decoded: &encoded,
            rate,
            bits,
            channels,
            builtin,
            dither,
        },
        caller,
    )
}

fn should_dither_source(track: &Value, builtin: bool, lpcm: bool, bits: u32) -> bool {
    (builtin || lpcm) && bits == 16 && track["dither"].as_bool() == Some(true)
}

#[cfg(test)]
pub(crate) fn convert(
    library: &Path,
    input: &Path,
    output: &Path,
    rate: u32,
    bits: u32,
    output_format: OutputFormat,
    caller: &mut dyn Callbacks,
) -> Result<(), String> {
    let outcome = media::execute(
        media::Job {
            library: library.to_owned(),
            replace: false,
            timeout_millis: None,
            request: Request {
                operation: Operation::Audio,
                input: input.to_string_lossy().into_owned(),
                output: Some(output.to_string_lossy().into_owned()),
                rate,
                bits,
                output_format,
                soxr: false,
                dither: false,
                compression: 8,
                cover: false,
                tags: Vec::new(),
            },
        },
        caller,
    );
    if let Some(failure) = outcome.failure {
        return Err(failure.message);
    }
    if outcome.exit_code != Some(0) {
        return Err(format!("无法解码音频进行 PCM 校验：{}", input.display()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::{
        fs,
        time::{SystemTime, UNIX_EPOCH},
    };

    struct SilentCallbacks;
    impl Callbacks for SilentCallbacks {
        fn emit(&mut self, _: i32, _: &str) {}
        fn cancelled(&mut self) -> bool {
            false
        }
    }

    fn write_test_24bit_wav(path: &Path, rate: u32, channels: u16, frames: usize) {
        let block_align = channels * 3;
        let byte_rate = rate * u32::from(block_align);
        let data_size = u32::try_from(frames * usize::from(block_align)).unwrap();
        let riff_size = 36 + data_size;
        let mut bytes = Vec::with_capacity(usize::try_from(riff_size + 8).unwrap());
        bytes.extend_from_slice(b"RIFF");
        bytes.extend_from_slice(&riff_size.to_le_bytes());
        bytes.extend_from_slice(b"WAVEfmt ");
        bytes.extend_from_slice(&16u32.to_le_bytes());
        bytes.extend_from_slice(&1u16.to_le_bytes());
        bytes.extend_from_slice(&channels.to_le_bytes());
        bytes.extend_from_slice(&rate.to_le_bytes());
        bytes.extend_from_slice(&byte_rate.to_le_bytes());
        bytes.extend_from_slice(&block_align.to_le_bytes());
        bytes.extend_from_slice(&24u16.to_le_bytes());
        bytes.extend_from_slice(b"data");
        bytes.extend_from_slice(&data_size.to_le_bytes());
        for frame in 0..frames {
            for channel in 0..usize::from(channels) {
                let raw = i32::try_from((frame * 97 + channel * 37) % 16_000).unwrap();
                let sample = (raw - 8_000) * 129;
                let le = sample.to_le_bytes();
                bytes.extend_from_slice(&le[..3]);
            }
        }
        fs::write(path, bytes).unwrap();
    }

    #[test]
    fn dither_policy_applies_only_to_managed_16bit_tracks() {
        let on = json!({"dither": true});
        let off = json!({"dither": false});
        let missing = json!({});
        assert!(should_dither_source(&on, true, false, 16));
        assert!(should_dither_source(&on, false, true, 16));
        assert!(!should_dither_source(&on, false, false, 16));
        assert!(!should_dither_source(&on, true, false, 24));
        assert!(!should_dither_source(&on, false, true, 20));
        assert!(!should_dither_source(&off, true, false, 16));
        assert!(!should_dither_source(&missing, true, false, 16));
    }

    #[test]
    fn dithered_16bit_mlp_and_lpcm_pass_bit_exact_verification() {
        let root = std::env::temp_dir().join(format!(
            "dvda-verify-dither-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&root).unwrap();
        let source = root.join("source_24bit.wav");
        let mlp = root.join("encoded_16bit.mlp");
        let lpcm = root.join("encoded_16bit.wav");
        let library = Path::new("in-process");
        write_test_24bit_wav(&source, 48_000, 2, 4_800);

        let mlp_outcome = crate::mlp_stream::execute(
            library,
            &source.to_string_lossy(),
            &mlp,
            48_000,
            16,
            true,
            &mut SilentCallbacks,
        );
        assert_eq!(mlp_outcome.exit_code, Some(0), "{:?}", mlp_outcome.failure);

        let lpcm_outcome = media::execute(
            media::Job {
                library: library.to_owned(),
                replace: false,
                timeout_millis: None,
                request: Request {
                    operation: Operation::Audio,
                    input: source.to_string_lossy().into_owned(),
                    output: Some(lpcm.to_string_lossy().into_owned()),
                    rate: 48_000,
                    bits: 16,
                    output_format: OutputFormat::Wave,
                    soxr: false,
                    dither: true,
                    compression: 8,
                    cover: false,
                    tags: Vec::new(),
                },
            },
            &mut SilentCallbacks,
        );
        assert_eq!(
            lpcm_outcome.exit_code,
            Some(0),
            "{:?}",
            lpcm_outcome.failure
        );

        for (mode, encoded) in [("mlp-batch", &mlp), ("lpcm", &lpcm)] {
            let with_dither = json!({
                "src": source.to_string_lossy(),
                "mlp": encoded.to_string_lossy(),
                "mlp_source": mode,
                "sr": 48_000,
                "bits": 16,
                "ch": 2,
                "dither": true,
            });
            track(library, &root, &with_dither, &mut SilentCallbacks)
                .unwrap_or_else(|error| panic!("{mode} dithered 16-bit verify failed: {error}"));

            let without_dither = json!({
                "src": source.to_string_lossy(),
                "mlp": encoded.to_string_lossy(),
                "mlp_source": mode,
                "sr": 48_000,
                "bits": 16,
                "ch": 2,
                "dither": false,
            });
            assert!(
                track(library, &root, &without_dither, &mut SilentCallbacks).is_err(),
                "{mode} dithered 16-bit output must not match undithered 16-bit source"
            );
        }

        let _ = fs::remove_dir_all(&root);
    }
}
