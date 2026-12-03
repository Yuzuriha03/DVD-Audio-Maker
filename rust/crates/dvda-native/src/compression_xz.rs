//! Shared XZ decoder and optional encoder for packaged resources.
use lzma_rust2::XzReader;
use std::io::{self, Read};

#[cfg(feature = "runtime-xz")]
use {
    lzma_rust2::{XzOptions, XzWriter},
    std::io::Write,
};

/// Runtime archive format using one XZ stream per entry.
pub const ARCHIVE_MAGIC: &[u8; 8] = b"DVDRUN02";

#[cfg(feature = "runtime-xz")]
const PRESET: u32 = 6;
const DECODE_MEMORY_KIB: u32 = 16 * 1024;

/// Compress one runtime entry with preset 6 and the default XZ CRC64 check.
///
/// # Errors
/// Propagates encoder initialization, writing, and finalization failures.
#[cfg(feature = "runtime-xz")]
pub fn compress(input: &[u8]) -> io::Result<Vec<u8>> {
    let mut writer = XzWriter::new(Vec::new(), XzOptions::with_preset(PRESET))?;
    writer.write_all(input)?;
    writer.finish()
}

/// Decode exactly one XZ stream into the validated output size.
///
/// # Errors
/// Rejects malformed or truncated input, oversized dictionaries, a size mismatch,
/// or trailing data (including another stream).
pub fn decompress(input: &[u8], size: usize) -> io::Result<Vec<u8>> {
    let mut reader = XzReader::new_mem_limit(input, false, DECODE_MEMORY_KIB);
    let mut output = vec![0; size];
    reader.read_exact(&mut output)?;
    if reader.read(&mut [0; 1])? != 0 || !reader.into_inner().is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "XZ runtime entry has extra output or trailing data",
        ));
    }
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(feature = "runtime-xz")]
    #[test]
    fn runtime_entries_use_xz_and_round_trip() {
        let input = b"DVD-Audio Maker XZ fixture";
        let packed = compress(input).unwrap();
        assert!(packed.starts_with(b"\xFD7zXZ\0"));
        assert_eq!(decompress(&packed, input.len()).unwrap(), input);
    }

    #[test]
    fn rejects_wrong_lengths_truncation_and_extra_streams() {
        let input = b"DVDA";
        // Produced independently with liblzma preset 6.
        let packed = [
            0xfd, 0x37, 0x7a, 0x58, 0x5a, 0x00, 0x00, 0x04, 0xe6, 0xd6, 0xb4, 0x46, 0x02, 0x00,
            0x21, 0x01, 0x16, 0x00, 0x00, 0x00, 0x74, 0x2f, 0xe5, 0xa3, 0x01, 0x00, 0x03, 0x44,
            0x56, 0x44, 0x41, 0x00, 0x0f, 0x60, 0x03, 0xd5, 0xc9, 0x92, 0x48, 0x90, 0x00, 0x01,
            0x1c, 0x04, 0x6f, 0x2c, 0x9c, 0xc1, 0x1f, 0xb6, 0xf3, 0x7d, 0x01, 0x00, 0x00, 0x00,
            0x00, 0x04, 0x59, 0x5a,
        ];
        assert_eq!(decompress(&packed, input.len()).unwrap(), input);
        assert!(decompress(&packed, input.len() + 1).is_err());
        assert!(decompress(&packed, input.len() - 1).is_err());
        assert!(decompress(&packed[..packed.len() - 1], input.len()).is_err());
        assert!(decompress(&[&packed[..], &[0; 4]].concat(), input.len()).is_err());
        assert!(decompress(&[&packed[..], &packed[..]].concat(), input.len()).is_err());
    }

    #[test]
    fn rejects_dictionary_above_decoder_memory_budget() {
        // Independently encoded using liblzma preset 7 (16 MiB dictionary plus overhead).
        let oversized_dictionary = [
            0xfd, 0x37, 0x7a, 0x58, 0x5a, 0x00, 0x00, 0x04, 0xe6, 0xd6, 0xb4, 0x46, 0x02, 0x00,
            0x21, 0x01, 0x18, 0x00, 0x00, 0x00, 0x47, 0x58, 0x3a, 0x43, 0x01, 0x00, 0x03, 0x44,
            0x56, 0x44, 0x41, 0x00, 0x0f, 0x60, 0x03, 0xd5, 0xc9, 0x92, 0x48, 0x90, 0x00, 0x01,
            0x1c, 0x04, 0x6f, 0x2c, 0x9c, 0xc1, 0x1f, 0xb6, 0xf3, 0x7d, 0x01, 0x00, 0x00, 0x00,
            0x00, 0x04, 0x59, 0x5a,
        ];
        assert_eq!(
            decompress(&oversized_dictionary, 4).unwrap_err().kind(),
            io::ErrorKind::OutOfMemory,
        );
    }
}
