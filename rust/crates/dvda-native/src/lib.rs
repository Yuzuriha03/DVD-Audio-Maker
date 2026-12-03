//! Native Rust DVD-Audio format inspection, alignment, PTS, and PCM comparison.
#[cfg(all(windows, not(feature = "runtime-xz")))]
pub mod compression;
#[cfg(feature = "xz-decoder")]
pub mod compression_xz;
#[cfg(all(windows, feature = "runtime-xz"))]
pub use compression_xz as compression;

#[cfg(not(windows))]
pub mod compression {
    //! Android/Linux stub: the Win32 Cabinet compression API is unavailable.
    use std::io;

    /// # Errors
    /// Always returns Unsupported on this platform.
    pub fn compress(_input: &[u8]) -> io::Result<Vec<u8>> {
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "cabinet compression unavailable",
        ))
    }

    /// # Errors
    /// Always returns Unsupported on this platform.
    pub fn decompress(_input: &[u8], _size: usize) -> io::Result<Vec<u8>> {
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "cabinet compression unavailable",
        ))
    }
}
pub mod disc_verify;
pub mod encoder;
pub mod files;
pub mod media;
mod mlp_formats;
mod pcm_formats;
#[cfg(windows)]
pub mod process;

#[cfg(test)]
mod format_parity;

use std::path::Path;

#[derive(Debug, Clone, serde::Serialize)]
pub struct MlpInspection {
    pub size: u64,
    pub access_unit_count: u32,
    pub major_sync_count: u32,
    pub major_sync_interval: f64,
    pub major_sync_error_count: i32,
    pub access_unit_parity_error_count: i32,
    pub substream_error_count: i32,
    pub has_end_of_stream: bool,
    pub peak_bitrate_raw: i32,
    pub extended_substream_info: i32,
    pub sample_rate: i32,
    pub is_valid: bool,
    pub error_code: i32,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct PcmComparison {
    pub matches: bool,
    pub reason_code: i32,
    pub source_bytes: u64,
    pub decoded_bytes: u64,
    pub trailing_zero_bytes: u64,
    pub first_mismatch_offset: u64,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct MlpAlignment {
    pub data: Vec<u8>,
    pub peak_changes: i32,
    pub extended_changes: i32,
    pub checksum_changes: i32,
    pub inserted_end_of_stream: bool,
    pub old_header: i32,
    pub new_header: i32,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct NativeFormats;

#[must_use]
pub fn sample_pts() -> [i64; 4] {
    [0, 1, 90_000, 0x1_FFFF_FFFFi64]
}

impl NativeFormats {
    /// Construct the project-owned native format implementation.
    ///
    /// # Errors
    /// The current implementation has no fallible initialization; the result is retained for API compatibility.
    pub fn load() -> Result<Self, String> {
        Ok(Self)
    }

    /// Inspect MLP packet boundaries and timing in a file.
    ///
    /// # Errors
    /// Propagates file I/O, malformed packet, and inspection failures.
    pub fn inspect_file(&self, path: &Path) -> Result<MlpInspection, String> {
        mlp_formats::inspect_file(path)
    }

    /// Compare source and decoded PCM, allowing only validated zero padding.
    ///
    /// # Errors
    /// Propagates file access and comparison setup failures.
    pub fn compare_pcm(
        &self,
        source: &Path,
        decoded: &Path,
        bytes_per_frame: u32,
        max_zero_frames: u32,
    ) -> Result<PcmComparison, String> {
        pcm_formats::compare(source, decoded, bytes_per_frame, max_zero_frames)
    }

    /// Parse the five-byte MPEG presentation timestamp.
    ///
    /// # Errors
    /// Returns an error when fewer than five bytes are available.
    pub fn parse_pts(&self, data: &[u8]) -> Result<i64, String> {
        if data.len() < 5 {
            return Err("PTS parsing failed: -4".into());
        }
        Ok((i64::from((data[0] >> 1) & 7) << 30)
            | (i64::from(u16::from_be_bytes([data[1], data[2]]) >> 1) << 15)
            | i64::from(u16::from_be_bytes([data[3], data[4]]) >> 1))
    }

    /// Inspect MLP access-unit alignment in a byte buffer.
    ///
    /// # Errors
    /// Returns an error for truncated or malformed MLP access units.
    pub fn align(&self, data: &[u8]) -> Result<MlpAlignment, String> {
        mlp_formats::align(data)
    }
}
