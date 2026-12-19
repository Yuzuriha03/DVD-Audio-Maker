//! Streaming integer WAVE and MLP input parsing; no media decoder is required.
use crate::{Callbacks, Silent};
use std::{
    fs::File,
    io::{self, BufRead, BufReader, Read, Seek, SeekFrom},
    path::Path,
};

pub const CHANNELS: [u8; 21] = [
    1, 2, 3, 4, 3, 4, 5, 3, 4, 5, 4, 5, 6, 4, 5, 4, 5, 6, 5, 5, 6,
];
const MASKS: [u32; 21] = [
    4, 3, 0x103, 0x33, 0xb, 0x10b, 0x3b, 7, 0x107, 0x37, 0xf, 0x10f, 0x3f, 0x107, 0x37, 0xf, 0x10f,
    0x3f, 0x3b, 0x37, 0x3b,
];
const DEFAULT_CGA: [u8; 6] = [0, 1, 7, 3, 9, 12];

#[derive(Clone, Copy, Debug)]
pub struct MlpSector {
    pub offset: u64,
    pub samples: u64,
}
#[derive(Clone, Debug)]
pub struct AudioInfo {
    pub mlp: bool,
    pub bits: u8,
    pub container_bits: u8,
    pub rate: u32,
    pub channels: u8,
    pub channel_assignment: u8,
    pub samples: u64,
    pub data_offset: u64,
    pub data_bytes: u64,
    pub mlp_layout: Vec<MlpSector>,
}
impl AudioInfo {
    #[must_use]
    pub fn frame_samples(&self) -> u32 {
        40 * (self.rate
            / if self.rate.is_multiple_of(44100) {
                44100
            } else {
                48000
            })
    }
    #[must_use]
    pub fn frame_bytes(&self) -> u64 {
        u64::from(self.frame_samples()) * u64::from(self.channels) * u64::from(self.bits) / 8
    }
    /// Compute the track duration in MPEG PTS units.
    ///
    /// # Errors
    /// Returns an error when the sample count, rate, or duration overflows the protocol field.
    pub fn pts_length(&self) -> Result<u32, String> {
        let ticks =
            (u128::from(self.samples) * 90000 + u128::from(self.rate) / 2) / u128::from(self.rate);
        ticks
            .try_into()
            .map_err(|_| "Audio duration exceeds the 32-bit DVD PTS domain".into())
    }
    #[must_use]
    pub fn same_format(&self, other: &Self) -> bool {
        (
            self.mlp,
            self.bits,
            self.rate,
            self.channels,
            self.channel_assignment,
        ) == (
            other.mlp,
            other.bits,
            other.rate,
            other.channels,
            other.channel_assignment,
        )
    }
}
fn le16(b: &[u8], p: usize) -> u16 {
    u16::from_le_bytes(b[p..p + 2].try_into().unwrap())
}
fn le32(b: &[u8], p: usize) -> u32 {
    u32::from_le_bytes(b[p..p + 4].try_into().unwrap())
}
fn validate(info: &AudioInfo) -> Result<(), String> {
    if !(1..=6).contains(&info.channels)
        || ![16, 20, 24].contains(&info.bits)
        || ![44100, 48000, 88200, 96000, 176_400, 192_000].contains(&info.rate)
    {
        return Err(
            "DVD audio requires 1..6 channels, 16/20/24 bits and a supported sample rate".into(),
        );
    }
    if !info.mlp
        && u64::from(info.rate) * u64::from(info.bits) * u64::from(info.channels) > 9_600_000
    {
        return Err(
            "LPCM exceeds the DVD-Audio 9.6 Mbit/s bandwidth; encode it as MLP first".into(),
        );
    }
    info.pts_length()?;
    Ok(())
}
/// Parse an audio input and return its DVD-relevant stream properties.
///
/// # Errors
/// Rejects unsupported or malformed WAVE/MLP inputs and propagates file failures.
pub fn probe(path: &Path) -> Result<AudioInfo, String> {
    probe_with_callbacks(path, &mut Silent)
}
/// Parse audio properties while forwarding cancellation callbacks.
///
/// # Errors
/// Rejects unsupported inputs and propagates cancellation or file parsing failures.
pub fn probe_with_callbacks(
    path: &Path,
    callbacks: &mut dyn Callbacks,
) -> Result<AudioInfo, String> {
    let mut input = BufReader::with_capacity(
        256 * 1024,
        File::open(path).map_err(|e| format!("{}: {e}", path.display()))?,
    );
    let size = input.get_ref().metadata().map_err(|e| e.to_string())?.len();
    let mut head = [0; 12];
    input
        .read_exact(&mut head)
        .map_err(|e| format!("Audio header: {e}"))?;
    input.rewind().map_err(|e| e.to_string())?;
    let info = if &head[..4] == b"RIFF" || &head[..4] == b"RF64" {
        wave(&mut input, size)?
    } else if head[4..8] == [0xf8, 0x72, 0x6f, 0xbb] {
        mlp(&mut input, size, callbacks)?
    } else {
        return Err("Input must be integer WAVE or DVD MLP".into());
    };
    validate(&info)?;
    Ok(info)
}
#[expect(
    clippy::too_many_lines,
    reason = "Keep RF64/WAVE chunk validation and error precedence in streaming parse order"
)]
fn wave(input: &mut (impl Read + Seek), size: u64) -> Result<AudioInfo, String> {
    let mut head = [0; 12];
    input.read_exact(&mut head).map_err(|e| e.to_string())?;
    if &head[8..12] != b"WAVE" {
        return Err("Invalid WAVE signature".into());
    }
    let rf64 = &head[..4] == b"RF64";
    let mut end = if rf64 {
        size
    } else {
        u64::from(le32(&head, 4)) + 8
    };
    if end != size {
        return Err("RIFF size does not match the input file".into());
    }
    let mut format = None;
    let mut data = None;
    let mut rf_data = None;
    let mut position = 12;
    while position + 8 <= end {
        input
            .seek(SeekFrom::Start(position))
            .map_err(|e| e.to_string())?;
        let mut chunk = [0; 8];
        input.read_exact(&mut chunk).map_err(|e| e.to_string())?;
        let mut length = u64::from(le32(&chunk, 4));
        let payload = position + 8;
        if &chunk[..4] == b"data" && rf64 && length == u64::from(u32::MAX) {
            length = rf_data.ok_or("RF64 data requires a preceding ds64 chunk")?;
        }
        let next = payload
            .checked_add(length)
            .and_then(|n| n.checked_add(length & 1))
            .ok_or("WAVE chunk size overflow")?;
        if next > end {
            return Err("Truncated WAVE chunk".into());
        }
        if &chunk[..4] == b"ds64" && rf64 {
            if length < 28 {
                return Err("Short RF64 ds64 chunk".into());
            }
            let mut value = [0; 28];
            input.read_exact(&mut value).map_err(|e| e.to_string())?;
            end = u64::from_le_bytes(value[..8].try_into().unwrap())
                .checked_add(8)
                .ok_or("RF64 size overflow")?;
            if end != size {
                return Err("RF64 size does not match input file".into());
            }
            rf_data = Some(u64::from_le_bytes(value[8..16].try_into().unwrap()));
        } else if &chunk[..4] == b"fmt " {
            if format.is_some() || length < 16 {
                return Err("Invalid/duplicate WAVE format chunk".into());
            }
            let mut fmt = vec![
                0;
                usize::try_from(length.min(40))
                    .expect("WAVE fmt prefix is at most 40 bytes")
            ];
            input.read_exact(&mut fmt).map_err(|e| e.to_string())?;
            let tag = le16(&fmt, 0);
            let channels = le16(&fmt, 2);
            let rate = le32(&fmt, 4);
            let align = le16(&fmt, 12);
            let container = le16(&fmt, 14);
            let mut bits = container;
            let mut mask = 0;
            if tag == 0xfffe {
                if length < 40
                    || le16(&fmt, 16) < 22
                    || fmt[24..40] != [1, 0, 0, 0, 0, 0, 16, 0, 128, 0, 0, 170, 0, 56, 155, 113]
                {
                    return Err("Unsupported WAVE extensible subtype".into());
                }
                bits = le16(&fmt, 18);
                mask = le32(&fmt, 20);
            } else if tag != 1 {
                return Err("WAVE input must use integer PCM".into());
            }
            if !(1..=6).contains(&channels)
                || ![16, 24, 32].contains(&container)
                || ![16, 20, 24].contains(&bits)
                || bits > container
                || align != channels * (container / 8)
            {
                return Err("Invalid PCM sample format/block alignment".into());
            }
            let channels = u8::try_from(channels).expect("validated 1..=6 channels");
            let bits = u8::try_from(bits).expect("validated 16/20/24 bits");
            let container = u8::try_from(container).expect("validated 16/24/32 container bits");
            let cga = MASKS
                .iter()
                .position(|&m| m == mask)
                .map_or(DEFAULT_CGA[channels as usize - 1], |i| {
                    u8::try_from(i).expect("21 speaker masks")
                });
            if CHANNELS[cga as usize] != channels {
                return Err("WAVE speaker mask does not match its channel count".into());
            }
            format = Some((bits, container, rate, channels, cga, align));
        } else if &chunk[..4] == b"data" {
            if data.is_some() {
                return Err("Multiple WAVE data chunks are unsupported".into());
            }
            data = Some((payload, length));
        }
        position = next;
    }
    if position != end {
        return Err("Trailing partial WAVE chunk".into());
    }
    let (bits, container_bits, rate, channels, channel_assignment, align) =
        format.ok_or("Missing WAVE fmt chunk")?;
    let (data_offset, data_bytes) = data.ok_or("Missing WAVE data chunk")?;
    if data_bytes == 0 || !data_bytes.is_multiple_of(u64::from(align)) {
        return Err("WAVE data must contain complete PCM sample frames".into());
    }
    Ok(AudioInfo {
        mlp: false,
        bits,
        container_bits,
        rate,
        channels,
        channel_assignment,
        samples: data_bytes / u64::from(align),
        data_offset,
        data_bytes,
        mlp_layout: vec![],
    })
}
const MLP_CRC16_TABLE: [u16; 256] = {
    let mut table = [0u16; 256];
    let mut byte = 0u16;
    while byte < 256 {
        let mut crc = byte << 8;
        let mut bit = 0;
        while bit < 8 {
            crc = if crc & 0x8000 != 0 {
                crc.wrapping_shl(1) ^ 0x2d
            } else {
                crc.wrapping_shl(1)
            };
            bit += 1;
        }
        table[byte as usize] = crc;
        byte += 1;
    }
    table
};

fn mlp_sync_crc(data: &[u8]) -> u16 {
    let mut crc = 0u16;
    for &byte in data {
        let index = usize::from(crc >> 8) ^ usize::from(byte);
        crc = crc.wrapping_shl(8) ^ MLP_CRC16_TABLE[index];
    }
    crc
}

fn skip_exact(input: &mut impl BufRead, mut count: usize) -> io::Result<()> {
    while count > 0 {
        let available = input.fill_buf()?;
        if available.is_empty() {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "failed to fill whole buffer",
            ));
        }
        let step = available.len().min(count);
        input.consume(step);
        count -= step;
    }
    Ok(())
}

#[expect(
    clippy::too_many_lines,
    reason = "Keep MLP frame/CRC validation and access-unit scheduling in input order"
)]
fn mlp(
    input: &mut impl BufRead,
    size: u64,
    callbacks: &mut dyn Callbacks,
) -> Result<AudioInfo, String> {
    let mut packet = [0u8; 40];
    let mut position = 0;
    let mut count = 0u64;
    let mut samples = 0u64;
    let mut format = None;
    let mut layout = Vec::with_capacity(usize::try_from(size / 2048 + 2).unwrap_or(0));
    let mut header_offset = 64u64;
    let mut last_rank = 0u64;
    let mut last_position = 0;
    let mut substreams = 0usize;
    while position < size {
        if count.is_multiple_of(1024) && callbacks.cancelled() {
            return Err("Authoring cancelled".into());
        }
        input
            .read_exact(&mut packet[..4])
            .map_err(|e| format!("Truncated MLP AU header: {e}"))?;
        let length = usize::from(u16::from_be_bytes(packet[..2].try_into().unwrap()) & 0xfff) * 2;
        if length < 6 || position + length as u64 > size {
            return Err("Invalid/truncated MLP access unit".into());
        }
        let head = length.min(packet.len());
        input
            .read_exact(&mut packet[4..head])
            .map_err(|e| e.to_string())?;
        let skip = length - head;
        if skip > 0 {
            skip_exact(input, skip).map_err(|e| e.to_string())?;
        }
        let major = length >= 32 && packet[4..8] == [0xf8, 0x72, 0x6f, 0xbb];
        if major {
            let crc = mlp_sync_crc(&packet[4..28])
                ^ u16::from_be_bytes(packet[28..30].try_into().unwrap());
            if crc != u16::from_be_bytes(packet[30..32].try_into().unwrap()) {
                return Err("MLP major-sync checksum mismatch".into());
            }
            substreams = usize::from(packet[20] >> 4);
            if !(1..=4).contains(&substreams) {
                return Err("Invalid MLP substream count".into());
            }
            let bits = match packet[8] >> 4 {
                0 => 16,
                1 => 20,
                2 => 24,
                _ => return Err("Invalid MLP quantization".into()),
            };
            let rate = match packet[9] >> 4 {
                0 => 48000,
                1 => 96000,
                2 => 192_000,
                8 => 44100,
                9 => 88200,
                10 => 176_400,
                _ => return Err("Invalid MLP sample rate".into()),
            };
            let cga = packet[11] & 31;
            let channels = *CHANNELS
                .get(cga as usize)
                .ok_or("Invalid MLP channel assignment")?;
            let current = (bits, rate, channels, cga);
            if format.is_some_and(|old| old != current) {
                return Err("MLP format changes within one file".into());
            }
            format = Some(current);
        }
        let (_, rate, _, _) = format.ok_or("MLP file must begin with a major sync access unit")?;
        let header = if major { 32 } else { 4 };
        let end = header + substreams * 2;
        if end > length {
            return Err("Truncated MLP substream header".into());
        }
        let mut parity = packet[..4].iter().fold(0u8, |a, &b| a ^ b);
        for bytes in packet[header..end].as_chunks::<2>().0 {
            if bytes[0] & 0x80 != 0 {
                return Err("MLP extra-word substream headers are invalid".into());
            }
            parity ^= bytes[0] ^ bytes[1];
            let length_end = usize::from(u16::from_be_bytes(*bytes) & 0xfff) * 2;
            if end + length_end > length {
                return Err("MLP substream extends beyond its access unit".into());
            }
        }
        if ((parity >> 4) ^ parity) & 15 != 15 {
            return Err("MLP access-unit header parity mismatch".into());
        }
        // Bytes 2..4 are arrival time, adjusted for coded size and decoder buffering.
        // They need not advance by the AU's decoded sample count (including at wraparound).
        let frame = 40 * (rate / if rate % 44100 == 0 { 44100 } else { 48000 });
        let rank = (position + header_offset - 1) / 2048;
        if count == 0 || rank != last_rank {
            if rank != last_rank {
                header_offset += 43;
            }
            layout.push(MlpSector {
                offset: position,
                samples,
            });
        }
        last_rank = rank;
        last_position = position;
        samples += u64::from(frame);
        position += length as u64;
        count += 1;
    }
    layout.push(MlpSector {
        offset: last_position,
        samples,
    });
    let (bits, rate, channels, channel_assignment) = format.ok_or("Empty MLP input")?;
    Ok(AudioInfo {
        mlp: true,
        bits,
        container_bits: bits,
        rate,
        channels,
        channel_assignment,
        samples,
        data_offset: 0,
        data_bytes: size,
        mlp_layout: layout,
    })
}

const PERM16: [&[usize]; 6] = [
    &[1, 0, 3, 2],
    &[1, 0, 3, 2, 5, 4, 7, 6],
    &[5, 4, 11, 10, 1, 0, 3, 2, 7, 6, 9, 8],
    &[5, 4, 7, 6, 13, 12, 15, 14, 1, 0, 3, 2, 9, 8, 11, 10],
    &[
        7, 6, 9, 8, 17, 16, 19, 18, 1, 0, 3, 2, 5, 4, 11, 10, 13, 12, 15, 14,
    ],
    &[
        7, 6, 9, 8, 11, 10, 19, 18, 21, 20, 23, 22, 1, 0, 3, 2, 5, 4, 13, 12, 15, 14, 17, 16,
    ],
];
const PERM24: [&[usize]; 6] = [
    &[2, 1, 5, 4, 0, 3],
    &[2, 1, 5, 4, 8, 7, 11, 10, 0, 3, 6, 9],
    &[8, 7, 17, 16, 6, 15, 2, 1, 5, 4, 11, 10, 14, 13, 0, 3, 9, 12],
    &[
        8, 7, 11, 10, 20, 19, 23, 22, 6, 9, 18, 21, 2, 1, 5, 4, 14, 13, 17, 16, 0, 3, 12, 15,
    ],
    &[
        11, 10, 14, 13, 26, 25, 29, 28, 9, 12, 24, 27, 2, 1, 5, 4, 8, 7, 17, 16, 20, 19, 23, 22, 0,
        3, 6, 15, 18, 21,
    ],
    &[
        8, 7, 11, 10, 26, 25, 29, 28, 6, 9, 24, 27, 2, 1, 5, 4, 14, 13, 17, 16, 20, 19, 23, 22, 32,
        31, 35, 34, 0, 3, 12, 15, 18, 21, 30, 33,
    ],
];
/// Convert two interleaved little-endian sample frames into DVD-Audio byte order.
/// Twenty valid bits occupy the most significant bits of each input 24-bit word.
/// Pack an integer PCM pair into the author's big-endian channel order.
///
/// # Errors
/// Rejects unsupported geometry, incomplete frames, and overflowing packet sizes.
pub fn pack_pcm_pair(input: &[u8], bits: u8, channels: u8) -> Result<Vec<u8>, String> {
    if !(1..=6).contains(&channels) || ![16, 20, 24].contains(&bits) {
        return Err("Invalid LPCM packing format".into());
    }
    let width = if bits == 16 { 2 } else { 3 };
    let expected = 2 * usize::from(channels) * width;
    if input.len() != expected {
        return Err("LPCM packing requires two complete sample frames".into());
    }
    let mut output = Vec::with_capacity(expected);
    append_pcm_pair(input, bits, channels, &mut output);
    Ok(output)
}
pub(crate) fn append_pcm_pair(input: &[u8], bits: u8, channels: u8, output: &mut Vec<u8>) {
    let permutation = if bits == 16 {
        PERM16[channels as usize - 1]
    } else {
        PERM24[channels as usize - 1]
    };
    let mut packed = [0u8; 36];
    let mut len = 0usize;
    if bits == 20 {
        let group2 = [0, 0, 1, 2, 2, 2][channels as usize - 1];
        let mut position = 0;
        for group in [group2, usize::from(channels) - group2] {
            let high = group * 4;
            let indices = &permutation[position..position + group * 6];
            for &index in &indices[..high] {
                packed[len] = input[index];
                len += 1;
            }
            for pair in indices[high..].as_chunks::<2>().0 {
                packed[len] = (input[pair[0]] & 0xf0) | (input[pair[1]] >> 4);
                len += 1;
            }
            position += group * 6;
        }
    } else {
        for &index in permutation {
            packed[len] = input[index];
            len += 1;
        }
    }
    output.extend_from_slice(&packed[..len]);
}

fn pack_permuted<const IN: usize>(input: &[u8], output: &mut Vec<u8>, permutation: &[usize]) {
    let start = output.len();
    output.resize(start + input.len(), 0);
    let tail = &mut output[start..];
    for (source, target) in input
        .as_chunks::<IN>()
        .0
        .iter()
        .zip(tail.as_chunks_mut::<IN>().0.iter_mut())
    {
        for (slot, &index) in permutation.iter().enumerate() {
            target[slot] = source[index];
        }
    }
}

fn pack20<const CHANNELS: usize, const IN: usize, const OUT: usize>(
    input: &[u8],
    output: &mut Vec<u8>,
) {
    let permutation = PERM24[CHANNELS - 1];
    let group2 = [0, 0, 1, 2, 2, 2][CHANNELS - 1];
    let start = output.len();
    output.resize(start + input.len() / IN * OUT, 0);
    let tail = &mut output[start..];
    for (source, target) in input
        .as_chunks::<IN>()
        .0
        .iter()
        .zip(tail.as_chunks_mut::<OUT>().0.iter_mut())
    {
        let mut len = 0;
        let mut position = 0;
        for group in [group2, CHANNELS - group2] {
            let high = group * 4;
            let indices = &permutation[position..position + group * 6];
            for &index in &indices[..high] {
                target[len] = source[index];
                len += 1;
            }
            for pair in indices[high..].as_chunks::<2>().0 {
                target[len] = (source[pair[0]] & 0xf0) | (source[pair[1]] >> 4);
                len += 1;
            }
            position += group * 6;
        }
    }
}

/// Append zero or more complete PCM sample pairs into the author's big-endian
/// channel order.
///
/// # Panics
/// Panics if `input` does not contain a whole number of sample pairs.
pub(crate) fn append_pcm_pairs(input: &[u8], bits: u8, channels: u8, output: &mut Vec<u8>) {
    assert!(
        (1..=6).contains(&channels) && matches!(bits, 16 | 20 | 24),
        "Invalid LPCM packing format"
    );
    let width = if bits == 16 { 2 } else { 3 };
    let pair_in_bytes = 2 * usize::from(channels) * width;
    assert!(
        input.len().is_multiple_of(pair_in_bytes),
        "LPCM batch requires whole sample pairs"
    );
    match (bits, channels) {
        (16, 1 | 2) => {
            let start = output.len();
            output.resize(start + input.len(), 0);
            let tail = &mut output[start..];
            for (source, target) in input
                .as_chunks::<2>()
                .0
                .iter()
                .zip(tail.as_chunks_mut::<2>().0.iter_mut())
            {
                *target = [source[1], source[0]];
            }
        }
        (16, 3) => pack_permuted::<12>(input, output, PERM16[2]),
        (16, 4) => pack_permuted::<16>(input, output, PERM16[3]),
        (16, 5) => pack_permuted::<20>(input, output, PERM16[4]),
        (16, 6) => pack_permuted::<24>(input, output, PERM16[5]),
        (20, 1) => pack20::<1, 6, 5>(input, output),
        (20, 2) => pack20::<2, 12, 10>(input, output),
        (20, 3) => pack20::<3, 18, 15>(input, output),
        (20, 4) => pack20::<4, 24, 20>(input, output),
        (20, 5) => pack20::<5, 30, 25>(input, output),
        (20, 6) => pack20::<6, 36, 30>(input, output),
        (24, 1) => pack_permuted::<6>(input, output, PERM24[0]),
        (24, 2) => {
            let start = output.len();
            output.resize(start + input.len(), 0);
            let tail = &mut output[start..];
            for (source, target) in input
                .as_chunks::<12>()
                .0
                .iter()
                .zip(tail.as_chunks_mut::<12>().0.iter_mut())
            {
                let [b0, b1, b2, b3, b4, b5, b6, b7, b8, b9, b10, b11] = *source;
                *target = [b2, b1, b5, b4, b8, b7, b11, b10, b0, b3, b6, b9];
            }
        }
        (24, 3) => pack_permuted::<18>(input, output, PERM24[2]),
        (24, 4) => pack_permuted::<24>(input, output, PERM24[3]),
        (24, 5) => pack_permuted::<30>(input, output, PERM24[4]),
        (24, 6) => pack_permuted::<36>(input, output, PERM24[5]),
        _ => unreachable!("validated LPCM packing format"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    // Synthetic parser-only headers, not decodable audio payloads.
    fn stream(rate_code: u8, arrivals: &[u16]) -> Vec<u8> {
        let mut result = Vec::new();
        for (index, arrival) in arrivals.iter().enumerate() {
            let major = index == 0;
            let mut packet = vec![0u8; if major { 34 } else { 6 }];
            packet[1] = u8::try_from(packet.len() / 2).unwrap();
            packet[2..4].copy_from_slice(&arrival.to_be_bytes());
            let header = if major {
                packet[4..8].copy_from_slice(&[0xf8, 0x72, 0x6f, 0xbb]);
                packet[9] = rate_code << 4;
                packet[11] = 12;
                packet[20] = 0x10;
                let mut crc = 0u16;
                for byte in &packet[4..28] {
                    crc ^= u16::from(*byte) << 8;
                    for _ in 0..8 {
                        crc = if crc & 0x8000 != 0 {
                            crc.wrapping_shl(1) ^ 0x2d
                        } else {
                            crc.wrapping_shl(1)
                        };
                    }
                }
                packet[30..32].copy_from_slice(&crc.to_be_bytes());
                32
            } else {
                4
            };
            let parity = packet[..4]
                .iter()
                .chain(&packet[header..])
                .fold(0u8, |a, b| a ^ b);
            packet[0] |= (((parity >> 4) ^ parity) ^ 15) << 4;
            result.extend(packet);
        }
        result
    }

    fn stream_with_lengths(rate_code: u8, arrivals: &[u16], lengths: &[usize]) -> Vec<u8> {
        let mut result = Vec::new();
        for (index, (arrival, &length)) in arrivals.iter().zip(lengths).enumerate() {
            let major = index == 0;
            let mut packet = vec![0u8; length];
            let half = u16::try_from(length / 2).unwrap();
            packet[..2].copy_from_slice(&half.to_be_bytes());
            packet[2..4].copy_from_slice(&arrival.to_be_bytes());
            let header = if major {
                packet[4..8].copy_from_slice(&[0xf8, 0x72, 0x6f, 0xbb]);
                packet[9] = rate_code << 4;
                packet[11] = 12;
                packet[20] = 0x10;
                let crc = mlp_sync_crc(&packet[4..28]);
                packet[30..32].copy_from_slice(&crc.to_be_bytes());
                32
            } else {
                4
            };
            let parity = packet[..4]
                .iter()
                .chain(&packet[header..header + 2])
                .fold(0u8, |a, b| a ^ b);
            packet[0] |= (((parity >> 4) ^ parity) ^ 15) << 4;
            result.extend(packet);
        }
        result
    }

    #[test]
    fn mlp_arrival_jitter_and_wrap_do_not_change_sample_timeline() {
        for (rate, arrivals, frame) in [
            (0, vec![65496, 0, 40, 80], 40),
            (1, vec![65454, 0, 80, 158, 240], 80),
            (1, vec![4000, 4042, 4160], 80),
            (9, vec![65454, 0, 78, 160], 80),
        ] {
            let bytes = stream(rate, &arrivals);
            let info = mlp(&mut Cursor::new(&bytes), bytes.len() as u64, &mut Silent).unwrap();
            assert_eq!(info.samples, arrivals.len() as u64 * frame);
            assert_eq!(info.mlp_layout.last().unwrap().samples, info.samples);
            assert_eq!(info.frame_samples(), u32::try_from(frame).unwrap());
            assert_eq!(
                info.pts_length().unwrap(),
                u32::try_from(
                    (info.samples * 90000 + u64::from(info.rate) / 2) / u64::from(info.rate)
                )
                .unwrap()
            );
        }
    }

    #[test]
    fn mlp_bad_major_checksum_and_truncation_are_rejected() {
        let bytes = stream(1, &[65454, 0, 80]);
        let mut bad_crc = bytes.clone();
        bad_crc[30] ^= 1;
        assert!(
            mlp(
                &mut Cursor::new(&bad_crc),
                bad_crc.len() as u64,
                &mut Silent
            )
            .is_err()
        );
        let truncated = &bytes[..bytes.len() - 1];
        assert!(
            mlp(
                &mut Cursor::new(truncated),
                truncated.len() as u64,
                &mut Silent
            )
            .is_err()
        );
    }

    #[test]
    fn mlp_large_au_bodies_are_skipped_and_truncation_still_fails() {
        let bytes = stream_with_lengths(1, &[0, 40, 80, 120], &[150, 100, 102, 6]);
        let info = mlp(&mut Cursor::new(&bytes), bytes.len() as u64, &mut Silent).unwrap();
        assert_eq!(info.samples, 4 * 80);

        let large_final = stream_with_lengths(1, &[0, 40], &[150, 200]);
        let info = mlp(
            &mut Cursor::new(&large_final),
            large_final.len() as u64,
            &mut Silent,
        )
        .unwrap();
        assert_eq!(info.samples, 2 * 80);

        let truncated = &large_final[..large_final.len() - 1];
        assert!(
            mlp(
                &mut Cursor::new(truncated),
                large_final.len() as u64,
                &mut Silent
            )
            .is_err()
        );
        assert!(
            mlp(
                &mut Cursor::new(truncated),
                truncated.len() as u64,
                &mut Silent
            )
            .is_err()
        );
    }

    #[test]
    fn mlp_arrival_corruption_still_fails_header_parity() {
        let mut bytes = stream(1, &[65454, 0, 80]);
        bytes[36] ^= 1;
        let error = mlp(&mut Cursor::new(&bytes), bytes.len() as u64, &mut Silent).unwrap_err();
        assert_eq!(error, "MLP access-unit header parity mismatch");
    }

    #[test]
    fn mlp_sync_crc_table_matches_bit_reference() {
        fn bit_crc(data: &[u8]) -> u16 {
            let mut crc = 0u16;
            for byte in data {
                crc ^= u16::from(*byte) << 8;
                for _ in 0..8 {
                    crc = if crc & 0x8000 != 0 {
                        crc.wrapping_shl(1) ^ 0x2d
                    } else {
                        crc.wrapping_shl(1)
                    };
                }
            }
            crc
        }

        let pattern: Vec<u8> = (0u8..24)
            .map(|index| index.wrapping_mul(37).wrapping_add(11))
            .collect();
        assert_eq!(mlp_sync_crc(&pattern), bit_crc(&pattern));
        let single: Vec<u8> = (0..=u8::MAX).collect();
        assert_eq!(mlp_sync_crc(&single), bit_crc(&single));
    }

    #[test]
    fn batched_pcm_packing_matches_pair_reference_for_all_geometries() {
        for bits in [16u8, 20, 24] {
            for channels in 1u8..=6 {
                let width = if bits == 16 { 2 } else { 3 };
                let pair_in_bytes = 2 * usize::from(channels) * width;
                let pairs = 9usize;
                let input: Vec<u8> = (0..pairs * pair_in_bytes)
                    .map(|index| u8::try_from((index * 73 + index / 97 + 19) % 256).unwrap())
                    .collect();
                let mut expected = Vec::new();
                for pair in input.chunks_exact(pair_in_bytes) {
                    append_pcm_pair(pair, bits, channels, &mut expected);
                }
                let mut actual = vec![0x7cu8; 5];
                let mut reference = actual.clone();
                append_pcm_pairs(&input, bits, channels, &mut actual);
                reference.extend_from_slice(&expected);
                assert_eq!(actual, reference, "{bits}b/{channels}ch");
            }
        }
    }

    #[test]
    fn batched_pcm_packing_matches_single_pair_packing() {
        for bits in [16u8, 20, 24] {
            for channels in 1u8..=6 {
                let width = if bits == 16 { 2 } else { 3 };
                let pair_in_bytes = 2 * usize::from(channels) * width;
                for pairs in [0usize, 1, 2, 7, 16, 65] {
                    let input: Vec<u8> = (0..pairs * pair_in_bytes)
                        .map(|index| u8::try_from((index * 37 + 11) % 251).unwrap())
                        .collect();
                    let mut expected = Vec::new();
                    for pair in input.chunks_exact(pair_in_bytes) {
                        expected.extend_from_slice(&pack_pcm_pair(pair, bits, channels).unwrap());
                    }
                    let mut actual = Vec::new();
                    append_pcm_pairs(&input, bits, channels, &mut actual);
                    assert_eq!(actual, expected, "{bits}b/{channels}ch/{pairs}");

                    let prefix = [0xa5u8, 0x5a, 0x13];
                    let mut appended = prefix.to_vec();
                    let mut reference = prefix.to_vec();
                    reference.extend_from_slice(&expected);
                    append_pcm_pairs(&input, bits, channels, &mut appended);
                    assert_eq!(appended, reference, "p:{bits}b/{channels}ch/{pairs}");
                }
            }
        }
    }

    fn deterministic_bytes(length: usize) -> Vec<u8> {
        let mut state = 0x1234_5678u32;
        let mut bytes = Vec::with_capacity(length);
        while bytes.len() < length {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            bytes.extend_from_slice(&state.to_le_bytes());
        }
        bytes.truncate(length);
        bytes
    }

    fn pack_reference(input: &[u8], bits: u8, channels: u8, pair_bytes: usize) -> Vec<u8> {
        let mut output = Vec::with_capacity(input.len());
        for pair in input.chunks_exact(pair_bytes) {
            append_pcm_pair(pair, bits, channels, &mut output);
        }
        output
    }

    #[test]
    #[ignore = "opt-in release benchmark; run with --release -- --ignored --nocapture"]
    fn bench_lpcm_packing_throughput() {
        use std::hint::black_box;
        use std::time::Instant;

        const TARGET_BYTES: usize = 32 * 1024 * 1024;
        for (bits, channels) in [(24u8, 2u8), (24, 6), (20, 6)] {
            let width = if bits == 16 { 2 } else { 3 };
            let pair_bytes = 2 * usize::from(channels) * width;
            let bytes = TARGET_BYTES / pair_bytes * pair_bytes;
            let input = deterministic_bytes(bytes);
            let expected = pack_reference(&input, bits, channels, pair_bytes);
            let mut actual = Vec::with_capacity(expected.len());
            append_pcm_pairs(black_box(&input), bits, channels, black_box(&mut actual));
            assert_eq!(actual, expected, "{bits}b/{channels}ch");

            let mut scalar_output = Vec::with_capacity(expected.len());
            let scalar_start = Instant::now();
            for pair in black_box(input.as_slice()).chunks_exact(pair_bytes) {
                append_pcm_pair(pair, bits, channels, &mut scalar_output);
            }
            let scalar_secs = scalar_start.elapsed().as_secs_f64();
            black_box(&scalar_output);

            let mut batched_output = Vec::with_capacity(expected.len());
            let batched_start = Instant::now();
            append_pcm_pairs(
                black_box(input.as_slice()),
                bits,
                channels,
                &mut batched_output,
            );
            let batched_secs = batched_start.elapsed().as_secs_f64();
            black_box(&batched_output);
            assert_eq!(batched_output.len(), scalar_output.len());

            let scalar_ms = scalar_secs * 1000.0;
            let batched_ms = batched_secs * 1000.0;
            let speedup = scalar_secs / batched_secs.max(1e-9);
            let gib = f64::from(u32::try_from(bytes).expect("32 MiB fits in u32"))
                / (1024.0 * 1024.0 * 1024.0);
            let throughput = gib / batched_secs.max(1e-9);
            println!(
                "[bench:author-lpcm] format={bits}bit/{channels}ch bytes={bytes} scalar_ms={scalar_ms:.2} batched_ms={batched_ms:.2} speedup={speedup:.2}x throughput_gib_s={throughput:.2}"
            );
        }
    }
}
