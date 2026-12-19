//! Streaming, read-only DVD-Audio PES payload verification.
use std::{
    collections::VecDeque,
    fs::File,
    io::{BufReader, ErrorKind, Read, Seek, SeekFrom},
    path::PathBuf,
};

#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
pub struct ResultInfo {
    pub code: i32,
    pub track: i32,
    pub offset: u64,
    pub sectors: u64,
    pub bytes: u64,
}

pub struct NativeDiscVerifier;

// ResultInfo exposes the historical C ABI i32 track field. Preserve the same
// low 32 bits as the original usize-to-i32 cast on the Windows targets.
fn result_track(index: usize) -> i32 {
    i32::from_le_bytes(
        index.to_le_bytes()[..size_of::<i32>()]
            .try_into()
            .expect("track index has four low bytes"),
    )
}

impl NativeDiscVerifier {
    /// Construct the project-owned streaming verifier.
    ///
    /// # Errors
    /// The current native verifier has no fallible initialization; the result is retained for API compatibility.
    pub fn load() -> Result<Self, String> {
        Ok(Self)
    }

    /// Verify streaming MLP payloads against their source files.
    ///
    /// # Errors
    /// Propagates source, chunk, malformed-packet, and comparison failures.
    pub fn verify_mlp<I>(&self, sources: &[PathBuf], chunks: I) -> Result<ResultInfo, String>
    where
        I: Iterator<Item = Result<Vec<u8>, String>>,
    {
        Self::verify(sources, None, chunks, false)
    }

    /// Verify MLP payloads while retaining coded metadata differences for validation.
    ///
    /// # Errors
    /// Propagates source, chunk, malformed-packet, and coded-comparison failures.
    pub fn verify_mlp_coded<I>(&self, sources: &[PathBuf], chunks: I) -> Result<ResultInfo, String>
    where
        I: Iterator<Item = Result<Vec<u8>, String>>,
    {
        Self::verify(sources, None, chunks, true)
    }

    /// Verify LPCM payloads with explicit title boundaries.
    ///
    /// # Errors
    /// Rejects mismatched title boundaries and propagates source, chunk, or comparison failures.
    pub fn verify_lpcm<I>(
        &self,
        sources: &[PathBuf],
        title_ends: &[u8],
        chunks: I,
    ) -> Result<ResultInfo, String>
    where
        I: Iterator<Item = Result<Vec<u8>, String>>,
    {
        if title_ends.len() != sources.len() {
            return Err("LPCM title boundary count does not match source count".into());
        }
        Self::verify(sources, Some(title_ends), chunks, false)
    }

    fn verify<I>(
        sources: &[PathBuf],
        ends: Option<&[u8]>,
        mut chunks: I,
        coded: bool,
    ) -> Result<ResultInfo, String>
    where
        I: Iterator<Item = Result<Vec<u8>, String>>,
    {
        if sources.is_empty() {
            return Err("At least one source track is required".into());
        }
        for path in sources {
            if path.to_string_lossy().contains('\0') {
                return Err(format!("Source path contains NUL: {}", path.display()));
            }
        }
        let mut compare = Compare::new(sources);
        compare.coded = coded;
        let mut pcm = ends.map(Pcm::new);
        let mut status = if let Some(p) = &mut pcm {
            if p.ends.last().is_some_and(|end| *end != 0) {
                p.open(&mut compare).err().unwrap_or(0)
            } else {
                -9
            }
        } else {
            0
        };
        while status == 0 {
            let next = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| chunks.next()))
                .map_err(|_| "ISO reader callback panicked".to_owned())?;
            let chunk = match next {
                None => break,
                Some(Err(error)) => return Err(error),
                Some(Ok(chunk)) => chunk,
            };
            if chunk.is_empty() {
                continue;
            }
            if chunk.len() % 2048 != 0 {
                return Err("ISO verifier chunk is not sector aligned".into());
            }
            for block in chunk.chunks(128 * 1024) {
                for sector in block.as_chunks::<2048>().0 {
                    let checked = if let Some(p) = &mut pcm {
                        p.sector(&mut compare, sector)
                    } else {
                        compare.sector(sector)
                    };
                    if let Err(code) = checked {
                        status = code;
                        break;
                    }
                }
                if status != 0 {
                    break;
                }
            }
        }
        if status == 0 {
            if let Some(p) = &pcm {
                if compare.file.is_some() || compare.index != sources.len() || p.at != p.length {
                    status = -7;
                }
            } else if compare.file.is_some() || compare.index != sources.len() {
                status = -7;
                compare.result.track = result_track(compare.index);
                compare.result.offset = compare.offset;
            }
        }
        if status == 0 && compare.coded && compare.coded_buffers.iter().any(|b| !b.is_empty()) {
            status = -8;
        }
        compare.result.code = status;
        if status != 0 {
            return Err(format!(
                "DVD audio payload verification failed: status {}, track {}, offset {}, sectors {}",
                status,
                compare.result.track + 1,
                compare.result.offset,
                compare.result.sectors
            ));
        }
        Ok(compare.result)
    }
}

struct Compare<'a> {
    sources: &'a [PathBuf],
    index: usize,
    file: Option<BufReader<File>>,
    left: u64,
    offset: u64,
    result: ResultInfo,
    coded: bool,
    scratch: Vec<u8>,
    coded_buffers: [VecDeque<u8>; 2],
    coded_units: [Vec<u8>; 2],
    substreams: [Option<usize>; 2],
}
impl<'a> Compare<'a> {
    fn new(sources: &'a [PathBuf]) -> Self {
        Self {
            sources,
            index: 0,
            file: None,
            left: 0,
            offset: 0,
            result: ResultInfo::default(),
            coded: false,
            scratch: Vec::new(),
            coded_buffers: [VecDeque::new(), VecDeque::new()],
            coded_units: [Vec::new(), Vec::new()],
            substreams: [None, None],
        }
    }
    fn consume(&mut self, mut data: &[u8]) -> Result<(), i32> {
        while !data.is_empty() {
            self.result.track = result_track(self.index);
            self.result.offset = self.offset;
            if self.file.is_none() {
                if self.index == self.sources.len() {
                    return Err(-6);
                }
                let file = File::open(&self.sources[self.index]).map_err(|_| -4)?;
                let size = file.metadata().map_err(|_| -4)?.len();
                if size == 0 {
                    return Err(-4);
                }
                self.file = Some(BufReader::with_capacity(256 * 1024, file));
                self.left = size;
                self.offset = 0;
            }
            let n = usize::try_from((data.len() as u64).min(self.left)).map_err(|_| -4)?;
            self.scratch.resize(n, 0);
            self.file
                .as_mut()
                .unwrap()
                .read_exact(&mut self.scratch[..n])
                .map_err(|_| -4)?;
            if self.coded {
                Self::consume_coded(
                    &mut self.coded_buffers,
                    &mut self.coded_units,
                    &mut self.substreams,
                    &data[..n],
                    &self.scratch[..n],
                )?;
            } else if let Some(i) = data[..n]
                .iter()
                .zip(&self.scratch[..n])
                .position(|(a, b)| a != b)
            {
                self.result.offset = self.offset + i as u64;
                return Err(-5);
            }
            self.offset += n as u64;
            self.left -= n as u64;
            self.result.bytes += n as u64;
            data = &data[n..];
            if self.left == 0 {
                if self.coded {
                    if self.coded_buffers.iter().any(|buffer| !buffer.is_empty()) {
                        return Err(-8);
                    }
                    self.substreams = [None, None];
                }
                self.file = None;
                self.index += 1;
                self.offset = 0;
            }
        }
        Ok(())
    }
    fn consume_coded(
        coded_buffers: &mut [VecDeque<u8>; 2],
        coded_units: &mut [Vec<u8>; 2],
        substreams: &mut [Option<usize>; 2],
        actual: &[u8],
        expected: &[u8],
    ) -> Result<(), i32> {
        coded_buffers[0].extend(actual);
        coded_buffers[1].extend(expected);
        loop {
            if coded_buffers.iter().any(|b| b.len() < 4) {
                return Ok(());
            }
            let lengths = coded_buffers
                .each_ref()
                .map(|b| ((usize::from(b[0]) << 8 | usize::from(b[1])) & 0xfff) * 2);
            if lengths[0] != lengths[1] || lengths[0] < 8 {
                return Err(-5);
            }
            let length = lengths[0];
            if coded_buffers.iter().any(|b| b.len() < length) {
                return Ok(());
            }
            for (i, unit) in coded_units.iter_mut().enumerate() {
                unit.clear();
                unit.extend(coded_buffers[i].drain(..length));
                normalize_mlp_unit(unit, &mut substreams[i])?;
            }
            if coded_units[0] != coded_units[1] {
                return Err(-5);
            }
        }
    }
    fn sector(&mut self, s: &[u8]) -> Result<(), i32> {
        packets(s, |id, _, end, audio| {
            if id == 0xbd {
                let q = audio.ok_or(-2)?;
                if q + 4 > end {
                    return Err(-2);
                }
                if s[q] != 0xa1 {
                    return Err(-3);
                }
                if s[q + 3] < 6 {
                    return Err(-2);
                }
                let start = q + 4 + s[q + 3] as usize;
                if start > end {
                    return Err(-2);
                }
                self.consume(&s[start..end])
            } else {
                Ok(())
            }
        })?;
        self.result.sectors += 1;
        Ok(())
    }
}

// mlp-coded-v1-no-auxiliary-stamp: validate original parity before normalizing
// only the first directory stamp and its dependent header parity bit in memory.
fn normalize_mlp_unit(unit: &mut [u8], substreams: &mut Option<usize>) -> Result<(), i32> {
    let directory = if unit[4..8] == [0xf8, 0x72, 0x6f, 0xbb] {
        if unit.len() < 34 {
            return Err(-8);
        }
        *substreams = Some((unit[20] >> 4) as usize);
        32
    } else {
        4
    };
    let count = substreams.filter(|n| matches!(n, 1 | 2)).ok_or(-8)?;
    if directory + count * 2 > unit.len() {
        return Err(-8);
    }
    let word = be16(unit);
    let mut value = (word & 0xfff) ^ be16(&unit[2..]);
    for i in 0..count {
        let entry = be16(&unit[directory + i * 2..]);
        if entry & 0x8000 != 0 {
            return Err(-8);
        }
        value ^= entry;
    }
    let mut parity = 15;
    while value != 0 {
        parity ^= value & 15;
        value >>= 4;
    }
    if word >> 12 != parity {
        return Err(-8);
    }
    let stamp = unit[directory] & 0x10;
    unit[directory] &= 0xef;
    unit[0] ^= stamp;
    Ok(())
}

fn be16(s: &[u8]) -> usize {
    u16::from_be_bytes([s[0], s[1]]) as usize
}
fn le16(s: &[u8]) -> usize {
    u16::from_le_bytes([s[0], s[1]]) as usize
}
fn le32(s: &[u8]) -> usize {
    u32::from_le_bytes([s[0], s[1], s[2], s[3]]) as usize
}

// The callback receives the private-stream header offset and packet end.
fn packets(
    s: &[u8],
    mut packet: impl FnMut(u8, usize, usize, Option<usize>) -> Result<(), i32>,
) -> Result<(), i32> {
    if s.len() != 2048 || s[..4] != [0, 0, 1, 0xba] || s[4] & 0xc0 != 0x40 {
        return Err(-1);
    }
    let mut at = 14 + (s[13] & 7) as usize;
    while at < 2048 {
        if s[at..].starts_with(&[0, 0, 1, 0xb9]) {
            if s[at + 4..].iter().any(|b| *b != 0xff) {
                return Err(-2);
            }
            break;
        }
        if s[at..].iter().all(|b| *b == 0) {
            break;
        }
        if at + 6 > 2048 || s[at..at + 3] != [0, 0, 1] {
            return Err(-2);
        }
        let end = at + 6 + be16(&s[at + 4..]);
        let id = s[at + 3];
        if end > 2048 || (end == at + 6 && id != 0xbe) {
            return Err(-2);
        }
        let q = if id == 0xbd {
            if at + 9 > end || s[at + 6] & 0xc0 != 0x80 {
                return Err(-2);
            }
            let q = at + 9 + s[at + 8] as usize;
            Some(q)
        } else if id == 0xbb || id == 0xbe {
            None
        } else {
            return Err(-3);
        };
        packet(id, at, end, q)?;
        at = end;
    }
    Ok(())
}

// PCM two-frame interleave order follows the GPL DVD-Audio author implementation
// in historical dvda-author audio.c (interleave_*_sample_extended).
// Source hashes and Git revision: dvda-author/tests/fixtures/legacy-source-provenance.json.
const ORDER: [[&[usize]; 6]; 2] = [
    [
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
    ],
    [
        &[2, 1, 5, 4, 0, 3],
        &[2, 1, 5, 4, 8, 7, 11, 10, 0, 3, 6, 9],
        &[8, 7, 17, 16, 6, 15, 2, 1, 5, 4, 11, 10, 14, 13, 0, 3, 9, 12],
        &[
            8, 7, 11, 10, 20, 19, 23, 22, 6, 9, 18, 21, 2, 1, 5, 4, 14, 13, 17, 16, 0, 3, 12, 15,
        ],
        &[
            11, 10, 14, 13, 26, 25, 29, 28, 9, 12, 24, 27, 2, 1, 5, 4, 8, 7, 17, 16, 20, 19, 23,
            22, 0, 3, 6, 15, 18, 21,
        ],
        &[
            8, 7, 11, 10, 26, 25, 29, 28, 6, 9, 24, 27, 2, 1, 5, 4, 14, 13, 17, 16, 20, 19, 23, 22,
            32, 31, 35, 34, 0, 3, 12, 15, 18, 21, 30, 33,
        ],
    ],
];
const MASKS: [usize; 13] = [
    4, 3, 0x103, 0x33, 0xb, 0x10b, 0x3b, 7, 0x107, 0x37, 0xf, 0x10f, 0x3f,
];
const DEFAULT_MASKS: [usize; 6] = [4, 3, 7, 0x33, 0x37, 0x3f];
const BATCH_BYTES: usize = 2048;

struct Pcm<'a> {
    ends: &'a [u8],
    channels: usize,
    bits: usize,
    rate: usize,
    cga: usize,
    packed: [u8; 36],
    raw_batch: [u8; BATCH_BYTES],
    packed_batch: [u8; BATCH_BYTES],
    at: usize,
    length: usize,
}
impl<'a> Pcm<'a> {
    fn new(ends: &'a [u8]) -> Self {
        Self {
            ends,
            channels: 0,
            bits: 0,
            rate: 0,
            cga: 0,
            packed: [0; 36],
            raw_batch: [0; BATCH_BYTES],
            packed_batch: [0; BATCH_BYTES],
            at: 0,
            length: 0,
        }
    }
    fn open(&mut self, c: &mut Compare<'_>) -> Result<(), i32> {
        let mut f = File::open(&c.sources[c.index]).map_err(|_| -4)?;
        let mut h = [0u8; 40];
        f.read_exact(&mut h[..12]).map_err(|_| -4)?;
        if &h[..4] != b"RIFF" || &h[8..12] != b"WAVE" {
            return Err(-4);
        }
        let end = le32(&h[4..8]) as u64 + 8;
        if f.metadata().map_err(|_| -4)?.len() != end {
            return Err(-4);
        }
        let (mut channels, mut bits, mut rate, mut align, mut mask) = (0, 0, 0, 0, 0);
        let (mut data, mut size) = (0, 0);
        while f.stream_position().map_err(|_| -4)? + 8 <= end {
            f.read_exact(&mut h[..8]).map_err(|_| -4)?;
            let n = le32(&h[4..8]) as u64;
            let pos = f.stream_position().map_err(|_| -4)?;
            let next = pos + n + (n & 1);
            if next > end {
                return Err(-4);
            }
            if &h[..4] == b"fmt " {
                if bits != 0 || n < 16 {
                    return Err(-4);
                }
                f.read_exact(&mut h[..usize::try_from(n).unwrap_or(usize::MAX).min(40)])
                    .map_err(|_| -4)?;
                let tag = le16(&h[..2]);
                channels = le16(&h[2..4]);
                rate = le32(&h[4..8]);
                align = le16(&h[12..14]);
                bits = le16(&h[14..16]);
                if tag == 0xfffe {
                    const GUID: [u8; 16] =
                        [1, 0, 0, 0, 0, 0, 16, 0, 128, 0, 0, 170, 0, 56, 155, 113];
                    if n < 40
                        || le16(&h[16..18]) < 22
                        || le16(&h[18..20]) != bits
                        || h[24..40] != GUID
                    {
                        return Err(-4);
                    }
                    mask = le32(&h[20..24]);
                } else if tag != 1 {
                    return Err(-4);
                }
            } else if &h[..4] == b"data" {
                if data != 0 {
                    return Err(-4);
                }
                data = pos;
                size = n;
            }
            f.seek(SeekFrom::Start(next)).map_err(|_| -4)?;
        }
        if !(1..=6).contains(&channels)
            || (bits != 16 && bits != 24)
            || align != channels * (bits / 8)
            || data == 0
            || size == 0
            || size % align as u64 != 0
            || rate * channels * bits > 9_600_000
            || ![44100, 48000, 88200, 96000, 176_400, 192_000].contains(&rate)
            || rate > 96000 && channels > 2
        {
            return Err(-4);
        }
        if mask == 0 {
            mask = DEFAULT_MASKS[channels - 1];
        }
        let cga = MASKS.iter().position(|m| *m == mask).ok_or(-4)?;
        if self.channels != 0
            && (channels != self.channels
                || bits != self.bits
                || rate != self.rate
                || cga != self.cga)
        {
            return Err(-8);
        }
        self.channels = channels;
        self.bits = bits;
        self.rate = rate;
        self.cga = cga;
        c.left = size;
        c.offset = 0;
        f.seek(SeekFrom::Start(data)).map_err(|_| -4)?;
        c.file = Some(BufReader::with_capacity(256 * 1024, f));
        Ok(())
    }
    fn pair(&mut self, c: &mut Compare<'_>) -> Result<(), i32> {
        let mut raw = [0u8; 36];
        let mut used = 0;
        let unit = self.channels * (self.bits / 8) * 2;
        while used < unit {
            if c.file.is_none() {
                if c.index == c.sources.len() {
                    return Err(-6);
                }
                self.open(c)?;
            }
            let n = usize::try_from(((unit - used) as u64).min(c.left)).map_err(|_| -4)?;
            c.file
                .as_mut()
                .unwrap()
                .read_exact(&mut raw[used..used + n])
                .map_err(|_| -4)?;
            c.result.track = result_track(c.index);
            c.result.offset = c.offset;
            c.left -= n as u64;
            c.offset += n as u64;
            used += n;
            if c.left == 0 {
                let ended = c.index;
                c.file = None;
                c.index += 1;
                c.offset = 0;
                if self.ends[ended] != 0 {
                    break;
                }
            }
        }
        if used != unit && used != unit / 2 {
            return Err(-8);
        }
        for (i, from) in ORDER[usize::from(self.bits == 24)][self.channels - 1]
            .iter()
            .enumerate()
        {
            self.packed[i] = raw[*from];
        }
        self.at = 0;
        self.length = unit;
        Ok(())
    }
    fn verify_bytes(&mut self, c: &mut Compare<'_>, data: &[u8]) -> Result<(), i32> {
        for &byte in data {
            if self.at == self.length {
                self.pair(c)?;
            }
            if byte != self.packed[self.at] {
                return Err(-5);
            }
            self.at += 1;
            c.result.bytes += 1;
        }
        Ok(())
    }
    fn pack_batch(&mut self, len: usize) {
        let channels = self.channels;
        let bits = self.bits;
        let raw = &self.raw_batch[..len];
        let packed = &mut self.packed_batch[..len];
        match (bits, channels) {
            (16, 2) => Self::pack_16_2(raw, packed),
            (24, 2) => Self::pack_24_2(raw, packed),
            (24, 6) => Self::pack_24_6(raw, packed),
            _ => {
                let order = ORDER[usize::from(bits == 24)][channels - 1];
                let unit = channels * (bits / 8) * 2;
                for (dst, src) in packed.chunks_exact_mut(unit).zip(raw.chunks_exact(unit)) {
                    for (index, from) in order.iter().enumerate() {
                        dst[index] = src[*from];
                    }
                }
            }
        }
    }
    fn pack_16_2(raw: &[u8], packed: &mut [u8]) {
        for (dst, src) in packed
            .as_chunks_mut::<8>()
            .0
            .iter_mut()
            .zip(raw.as_chunks::<8>().0.iter())
        {
            dst[0] = src[1];
            dst[1] = src[0];
            dst[2] = src[3];
            dst[3] = src[2];
            dst[4] = src[5];
            dst[5] = src[4];
            dst[6] = src[7];
            dst[7] = src[6];
        }
    }
    fn pack_24_2(raw: &[u8], packed: &mut [u8]) {
        for (dst, src) in packed
            .as_chunks_mut::<12>()
            .0
            .iter_mut()
            .zip(raw.as_chunks::<12>().0.iter())
        {
            dst[0] = src[2];
            dst[1] = src[1];
            dst[2] = src[5];
            dst[3] = src[4];
            dst[4] = src[8];
            dst[5] = src[7];
            dst[6] = src[11];
            dst[7] = src[10];
            dst[8] = src[0];
            dst[9] = src[3];
            dst[10] = src[6];
            dst[11] = src[9];
        }
    }
    fn pack_24_6(raw: &[u8], packed: &mut [u8]) {
        for (dst, src) in packed
            .as_chunks_mut::<36>()
            .0
            .iter_mut()
            .zip(raw.as_chunks::<36>().0.iter())
        {
            dst[0] = src[8];
            dst[1] = src[7];
            dst[2] = src[11];
            dst[3] = src[10];
            dst[4] = src[26];
            dst[5] = src[25];
            dst[6] = src[29];
            dst[7] = src[28];
            dst[8] = src[6];
            dst[9] = src[9];
            dst[10] = src[24];
            dst[11] = src[27];
            dst[12] = src[2];
            dst[13] = src[1];
            dst[14] = src[5];
            dst[15] = src[4];
            dst[16] = src[14];
            dst[17] = src[13];
            dst[18] = src[17];
            dst[19] = src[16];
            dst[20] = src[20];
            dst[21] = src[19];
            dst[22] = src[23];
            dst[23] = src[22];
            dst[24] = src[32];
            dst[25] = src[31];
            dst[26] = src[35];
            dst[27] = src[34];
            dst[28] = src[0];
            dst[29] = src[3];
            dst[30] = src[12];
            dst[31] = src[15];
            dst[32] = src[18];
            dst[33] = src[21];
            dst[34] = src[30];
            dst[35] = src[33];
        }
    }
    fn verify_batch(&mut self, c: &mut Compare<'_>, payload: &[u8]) -> Result<usize, i32> {
        let unit = self.channels * (self.bits / 8) * 2;
        let available = usize::try_from(c.left / unit as u64).map_err(|_| -4)?;
        let count = available.min(payload.len() / unit).min(BATCH_BYTES / unit);
        if count == 0 {
            return Ok(0);
        }
        let batch_bytes = count * unit;
        let mut bytes_read = 0;
        while bytes_read < batch_bytes {
            match c
                .file
                .as_mut()
                .unwrap()
                .read(&mut self.raw_batch[bytes_read..batch_bytes])
            {
                Ok(0) => break,
                Ok(n) => bytes_read += n,
                Err(error) if error.kind() == ErrorKind::Interrupted => {}
                Err(_) => break,
            }
        }
        let complete_pairs = bytes_read / unit;
        if complete_pairs > 0 {
            let complete_bytes = complete_pairs * unit;
            self.pack_batch(complete_bytes);
            let expected = &payload[..complete_bytes];
            let actual = &self.packed_batch[..complete_bytes];
            let offset = c.offset;
            if actual == expected {
                c.result.track = result_track(c.index);
                c.result.offset = offset + ((complete_pairs - 1) as u64) * (unit as u64);
                c.result.bytes += complete_bytes as u64;
                c.left -= complete_bytes as u64;
                c.offset = offset + complete_bytes as u64;
                if c.left == 0 {
                    c.file = None;
                    c.index += 1;
                    c.offset = 0;
                }
                if bytes_read == batch_bytes {
                    return Ok(batch_bytes);
                }
            } else {
                let mismatch = actual
                    .iter()
                    .zip(expected)
                    .position(|(a, b)| a != b)
                    .expect("packed batch differs from payload");
                c.result.track = result_track(c.index);
                c.result.offset = offset + ((mismatch / unit) as u64) * (unit as u64);
                c.result.bytes += mismatch as u64;
                return Err(-5);
            }
        }
        if bytes_read < batch_bytes {
            return Err(-4);
        }
        Ok(batch_bytes)
    }
    fn sector(&mut self, c: &mut Compare<'_>, s: &[u8]) -> Result<(), i32> {
        packets(s, |id, _, end, q| {
            if id == 0xbd {
                let q = q.ok_or(-2)?;
                if q + 12 > end || s[q] != 0xa0 || s[q + 3] < 8 {
                    return Err(-3);
                }
                let start = q + 4 + s[q + 3] as usize;
                if start > end {
                    return Err(-2);
                }
                let rate = match self.rate {
                    48000 => 0,
                    96000 => 1,
                    192_000 => 2,
                    44100 => 8,
                    88200 => 9,
                    _ => 10,
                };
                let bit = if self.bits == 24 { 2 } else { 0 };
                if s[q + 7] != ((bit << 4) | if self.channels <= 2 { 15 } else { bit })
                    || s[q + 8] != ((rate << 4) | if self.channels <= 2 { 15 } else { rate })
                    || s[q + 10] as usize != self.cga
                {
                    return Err(-8);
                }
                let payload = &s[start..end];
                let unit = self.channels * (self.bits / 8) * 2;
                let mut pos = 0;
                while pos < payload.len() {
                    if self.at < self.length {
                        if payload[pos] != self.packed[self.at] {
                            return Err(-5);
                        }
                        self.at += 1;
                        c.result.bytes += 1;
                        pos += 1;
                        continue;
                    }
                    if payload.len() - pos < unit {
                        self.verify_bytes(c, &payload[pos..])?;
                        break;
                    }
                    if c.file.is_none() {
                        if c.index == c.sources.len() {
                            return Err(-6);
                        }
                        self.open(c)?;
                    }
                    let consumed = self.verify_batch(c, &payload[pos..])?;
                    if consumed == 0 {
                        self.verify_bytes(c, &payload[pos..])?;
                        break;
                    }
                    pos += consumed;
                }
            }
            Ok(())
        })?;
        c.result.sectors += 1;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        sync::atomic::{AtomicUsize, Ordering},
    };
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    pub(super) struct Fixture(pub(super) PathBuf);
    impl Fixture {
        pub(super) fn new(data: &[u8]) -> Self {
            let path = std::env::current_dir().unwrap().join(format!(
                ".disc-verify-test-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            fs::write(&path, data).unwrap();
            Self(path)
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            fs::remove_file(&self.0).unwrap();
        }
    }
    pub(super) fn mlp(payload: &[u8]) -> Vec<u8> {
        let mut s = vec![0; 2048];
        s[..4].copy_from_slice(&[0, 0, 1, 0xba]);
        s[4] = 0x40;
        s[14..18].copy_from_slice(&[0, 0, 1, 0xbd]);
        s[18..20].copy_from_slice(&u16::try_from(payload.len() + 13).unwrap().to_be_bytes());
        s[20] = 0x80;
        s[22] = 0;
        s[23] = 0xa1;
        s[26] = 6;
        s[33..33 + payload.len()].copy_from_slice(payload);
        s
    }
    pub(super) fn wave(data: &[u8]) -> Vec<u8> {
        wave_format(2, 16, data)
    }
    fn wave_format(channels: usize, bits: usize, data: &[u8]) -> Vec<u8> {
        let channels = u16::try_from(channels).unwrap();
        let bits = u16::try_from(bits).unwrap();
        let align = channels * (bits / 8);
        let mut wav = Vec::from(&b"RIFF"[..]);
        wav.extend_from_slice(&u32::try_from(36 + data.len()).unwrap().to_le_bytes());
        wav.extend_from_slice(b"WAVEfmt ");
        wav.extend_from_slice(&16u32.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes());
        wav.extend_from_slice(&channels.to_le_bytes());
        wav.extend_from_slice(&48_000u32.to_le_bytes());
        wav.extend_from_slice(&(48_000u32 * u32::from(align)).to_le_bytes());
        wav.extend_from_slice(&align.to_le_bytes());
        wav.extend_from_slice(&bits.to_le_bytes());
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&u32::try_from(data.len()).unwrap().to_le_bytes());
        wav.extend_from_slice(data);
        wav
    }
    pub(super) fn lpcm(payload: &[u8]) -> Vec<u8> {
        lpcm_format(payload, 2, 16)
    }
    fn lpcm_format(payload: &[u8], channels: usize, bits: usize) -> Vec<u8> {
        let mut s = mlp(payload);
        s[23] = 0xa0;
        s[26] = 8;
        s[18..20].copy_from_slice(&u16::try_from(payload.len() + 15).unwrap().to_be_bytes());
        let quant = if bits == 24 { 2u8 } else { 0u8 };
        s[30] = if channels <= 2 {
            (quant << 4) | 15
        } else {
            (quant << 4) | quant
        };
        s[31] = if channels <= 2 { 15 } else { 0 };
        let mask = DEFAULT_MASKS[channels - 1];
        let cga = MASKS.iter().position(|m| *m == mask).unwrap();
        s[33] = u8::try_from(cga).unwrap();
        s[35..35 + payload.len()].copy_from_slice(payload);
        s
    }
    fn encode_pcm(raw: &[u8], channels: usize, bits: usize) -> Vec<u8> {
        let unit = channels * (bits / 8) * 2;
        let order = ORDER[usize::from(bits == 24)][channels - 1];
        let mut encoded = Vec::with_capacity(raw.len());
        for chunk in raw.chunks_exact(unit) {
            encoded.extend(order.iter().map(|index| chunk[*index]));
        }
        encoded
    }
    fn verify_lpcm_raw(
        sources: &[PathBuf],
        ends: &[u8],
        channels: usize,
        bits: usize,
        payloads: &[Vec<u8>],
    ) -> (i32, ResultInfo) {
        let mut compare = Compare::new(sources);
        let mut pcm = Pcm::new(ends);
        let mut status = if ends.last().is_some_and(|end| *end != 0) {
            pcm.open(&mut compare).err().unwrap_or(0)
        } else {
            -9
        };
        for payload in payloads {
            if status != 0 {
                break;
            }
            let sector = lpcm_format(payload, channels, bits);
            if let Err(code) = pcm.sector(&mut compare, &sector) {
                status = code;
            }
        }
        compare.result.code = status;
        (status, compare.result)
    }
    #[test]
    fn coded_comparison_excludes_only_validated_stamp() {
        let mut original = vec![0; 36];
        original[..2].copy_from_slice(&18u16.to_be_bytes());
        original[4..8].copy_from_slice(&[0xf8, 0x72, 0x6f, 0xbb]);
        original[20] = 0x10;
        original[0] |= 0xc0; // parity: 15 ^ 1 ^ 2 = 12
        let source = Fixture::new(&original);
        let sources = [source.0.clone()];
        let verifier = NativeDiscVerifier;
        let mut stamp = original.clone();
        stamp[32] ^= 0x10;
        stamp[0] ^= 0x10;
        assert!(
            verifier
                .verify_mlp(&sources, [Ok(mlp(&stamp))].into_iter())
                .is_err()
        );
        assert!(
            verifier
                .verify_mlp_coded(
                    &sources,
                    [Ok(mlp(&stamp[..9])), Ok(mlp(&stamp[9..]))].into_iter()
                )
                .is_ok()
        );
        let mut broken = stamp.clone();
        broken[0] ^= 0x10;
        assert!(
            verifier
                .verify_mlp_coded(&sources, [Ok(mlp(&broken))].into_iter())
                .is_err()
        );
        stamp[35] ^= 1;
        assert!(
            verifier
                .verify_mlp_coded(&sources, [Ok(mlp(&stamp))].into_iter())
                .is_err()
        );
        assert!(
            verifier
                .verify_mlp_coded(&sources, [Ok(mlp(&original[..35]))].into_iter())
                .is_err()
        );
    }

    #[test]
    fn layout_and_mlp_streaming() {
        assert_eq!(std::mem::size_of::<ResultInfo>(), 32);
        assert_eq!(std::mem::offset_of!(ResultInfo, offset), 8);
        let first = Fixture::new(b"ABC");
        let second = Fixture::new(b"DEF");
        let sources = [first.0.clone(), second.0.clone()];
        let verifier = NativeDiscVerifier::load().unwrap();
        let result = verifier
            .verify_mlp(
                &sources,
                vec![Ok(Vec::new()), Ok(mlp(b"ABCDEF"))].into_iter(),
            )
            .unwrap();
        assert_eq!((result.bytes, result.sectors, result.track), (6, 1, 1));
        assert!(
            verifier
                .verify_mlp(&sources, [Ok(mlp(b"ABCDEX"))].into_iter())
                .unwrap_err()
                .contains("status -5, track 2, offset 2")
        );
        assert!(
            verifier
                .verify_mlp(&sources, [Ok(mlp(b"ABC"))].into_iter())
                .unwrap_err()
                .contains("status -7, track 2")
        );
        assert!(
            verifier
                .verify_mlp(&sources, [Ok(mlp(b"ABCDEFG"))].into_iter())
                .unwrap_err()
                .contains("status -6, track 3")
        );
    }
    #[test]
    fn lpcm_pairs_and_final_odd_frame() {
        let first = Fixture::new(&wave(&[1, 2, 3, 4, 5, 6, 7, 8]));
        let result = NativeDiscVerifier::load().unwrap().verify_lpcm(
            std::slice::from_ref(&first.0),
            &[1],
            [Ok(lpcm(&[2, 1, 4, 3, 6, 5, 8, 7]))].into_iter(),
        );
        assert_eq!(result.unwrap().bytes, 8);
        let odd = Fixture::new(&wave(&[1, 2, 3, 4]));
        assert_eq!(
            NativeDiscVerifier::load()
                .unwrap()
                .verify_lpcm(
                    std::slice::from_ref(&odd.0),
                    &[1],
                    [Ok(lpcm(&[2, 1, 4, 3, 0, 0, 0, 0]))].into_iter()
                )
                .unwrap()
                .bytes,
            8
        );
    }
    #[test]
    fn lpcm_cross_track_pairs_and_titles() {
        let first = Fixture::new(&wave(&[1, 2, 3, 4]));
        let second = Fixture::new(&wave(&[5, 6, 7, 8]));
        let verifier = NativeDiscVerifier::load().unwrap();
        let paths = [first.0.clone(), second.0.clone()];
        let joined = lpcm(&[2, 1, 4, 3, 6, 5, 8, 7]);
        assert_eq!(
            verifier
                .verify_lpcm(&paths, &[0, 1], [Ok(joined)].into_iter())
                .unwrap()
                .bytes,
            8
        );
        let separated = lpcm(&[2, 1, 4, 3, 0, 0, 0, 0, 6, 5, 8, 7, 0, 0, 0, 0]);
        assert_eq!(
            verifier
                .verify_lpcm(&paths, &[1, 1], [Ok(separated)].into_iter())
                .unwrap()
                .bytes,
            16
        );
        assert!(
            verifier
                .verify_lpcm(&paths, &[1, 0], std::iter::empty())
                .unwrap_err()
                .contains("status -9")
        );
        assert_eq!(
            verifier
                .verify_lpcm(&paths, &[1], std::iter::empty())
                .unwrap_err(),
            "LPCM title boundary count does not match source count"
        );
    }
    #[test]
    fn sector_padding_and_packet_bounds() {
        let source = Fixture::new(b"X");
        let paths = [source.0.clone()];
        let verifier = NativeDiscVerifier::load().unwrap();
        let mut valid = mlp(b"X");
        valid[34..].fill(0xff);
        valid[34..38].copy_from_slice(&[0, 0, 1, 0xb9]);
        assert_eq!(
            verifier
                .verify_mlp(&paths, [Ok(valid.clone())].into_iter())
                .unwrap()
                .sectors,
            1
        );
        valid[2047] = 0;
        assert!(
            verifier
                .verify_mlp(&paths, [Ok(valid)].into_iter())
                .unwrap_err()
                .contains("status -2")
        );
        let mut truncated = mlp(b"X");
        truncated[18..20].copy_from_slice(&u16::MAX.to_be_bytes());
        assert!(
            verifier
                .verify_mlp(&paths, [Ok(truncated)].into_iter())
                .unwrap_err()
                .contains("status -2")
        );
        let mut wrong = mlp(b"X");
        wrong[23] = 0xa0;
        assert!(
            verifier
                .verify_mlp(&paths, [Ok(wrong)].into_iter())
                .unwrap_err()
                .contains("status -3")
        );
    }
    #[test]
    fn reader_errors_and_malformed_sectors() {
        let source = Fixture::new(b"A");
        let paths = [source.0.clone()];
        let verifier = NativeDiscVerifier::load().unwrap();
        assert_eq!(
            verifier
                .verify_mlp(&paths, [Err("cancelled".into())].into_iter())
                .unwrap_err(),
            "cancelled"
        );
        assert_eq!(
            verifier
                .verify_mlp(&paths, [Ok(vec![0; 1])].into_iter())
                .unwrap_err(),
            "ISO verifier chunk is not sector aligned"
        );
        assert_eq!(
            verifier
                .verify_mlp(&paths, [Ok(vec![0; 2048])].into_iter())
                .unwrap_err(),
            "DVD audio payload verification failed: status -1, track 1, offset 0, sectors 0"
        );
        assert_eq!(
            verifier
                .verify_mlp(
                    &paths,
                    std::iter::once_with(|| -> Result<Vec<u8>, String> { panic!("reader") })
                )
                .unwrap_err(),
            "ISO reader callback panicked"
        );
    }
    #[test]
    fn lpcm_batched_formats_multi_sector() {
        let verifier = NativeDiscVerifier::load().unwrap();
        for (channels, bits) in [(2usize, 16usize), (2, 24), (6, 24)] {
            let unit = channels * (bits / 8) * 2;
            let first_len = (2000 / unit) * unit;
            let total = first_len + 10 * unit;
            let raw: Vec<u8> = (0..total).map(|i| u8::try_from(i % 251).unwrap()).collect();
            let encoded = encode_pcm(&raw, channels, bits);
            let source = Fixture::new(&wave_format(channels, bits, &raw));
            let paths = [source.0.clone()];
            let result = verifier
                .verify_lpcm(
                    &paths,
                    &[1],
                    [
                        Ok(lpcm_format(&encoded[..first_len], channels, bits)),
                        Ok(lpcm_format(&encoded[first_len..], channels, bits)),
                    ]
                    .into_iter(),
                )
                .unwrap();
            assert_eq!(result.bytes, total as u64);
            assert_eq!(result.sectors, 2);
            assert_eq!(result.track, 0);
            assert_eq!(result.offset, (total - unit) as u64);
        }
    }
    #[test]
    fn lpcm_batched_format_mismatches_preserve_result() {
        for (channels, bits) in [(2usize, 16usize), (2, 24), (6, 24)] {
            let unit = channels * (bits / 8) * 2;
            let raw: Vec<u8> = (0..16 * unit)
                .map(|i| u8::try_from((i * 7 + 1) % 251).unwrap())
                .collect();
            let encoded = encode_pcm(&raw, channels, bits);
            let source = Fixture::new(&wave_format(channels, bits, &raw));
            let paths = [source.0.clone()];
            for mismatch in [0, 5 * unit + 1, encoded.len() - 1] {
                let mut corrupted = encoded.clone();
                corrupted[mismatch] ^= 0x80;
                let (status, result) = verify_lpcm_raw(&paths, &[1], channels, bits, &[corrupted]);
                assert_eq!(status, -5);
                assert_eq!(result.code, -5);
                assert_eq!(result.track, 0);
                assert_eq!(result.offset, ((mismatch / unit) * unit) as u64);
                assert_eq!(result.bytes, mismatch as u64);
                assert_eq!(result.sectors, 0);
            }
        }
    }
    #[test]
    fn lpcm_cross_sector_pair_carryover() {
        let raw: Vec<u8> = (1u8..=16).collect();
        let encoded = encode_pcm(&raw, 2, 16);
        let source = Fixture::new(&wave_format(2, 16, &raw));
        let paths = [source.0.clone()];
        let result = NativeDiscVerifier::load()
            .unwrap()
            .verify_lpcm(
                &paths,
                &[1],
                [
                    Ok(lpcm_format(&encoded[..5], 2, 16)),
                    Ok(lpcm_format(&encoded[5..], 2, 16)),
                ]
                .into_iter(),
            )
            .unwrap();
        assert_eq!(
            (result.bytes, result.sectors, result.track, result.offset),
            (16, 2, 0, 8)
        );
        let mut corrupted = encoded.clone();
        corrupted[5] ^= 0xff;
        let (status, result) = verify_lpcm_raw(
            &paths,
            &[1],
            2,
            16,
            &[encoded[..5].to_vec(), corrupted[5..].to_vec()],
        );
        assert_eq!(status, -5);
        assert_eq!(
            (result.track, result.offset, result.bytes, result.sectors),
            (0, 0, 5, 1)
        );
    }
    #[test]
    fn lpcm_batched_then_cross_track_pair() {
        let first_data: Vec<u8> = (1u8..=12).collect();
        let second_data: Vec<u8> = (13u8..=16).collect();
        let first = Fixture::new(&wave_format(2, 16, &first_data));
        let second = Fixture::new(&wave_format(2, 16, &second_data));
        let paths = [first.0.clone(), second.0.clone()];
        let raw: Vec<u8> = (1u8..=16).collect();
        let encoded = encode_pcm(&raw, 2, 16);
        let result = NativeDiscVerifier::load()
            .unwrap()
            .verify_lpcm(
                &paths,
                &[0, 1],
                [Ok(lpcm_format(&encoded, 2, 16))].into_iter(),
            )
            .unwrap();
        assert_eq!(
            (result.bytes, result.sectors, result.track, result.offset),
            (16, 1, 1, 0)
        );
        let mut corrupted = encoded.clone();
        corrupted[15] ^= 0x01;
        let (status, result) =
            verify_lpcm_raw(&paths, &[0, 1], 2, 16, std::slice::from_ref(&corrupted));
        assert_eq!(status, -5);
        assert_eq!(
            (result.track, result.offset, result.bytes, result.sectors),
            (1, 0, 15, 0)
        );
    }
    #[test]
    fn lpcm_batched_then_odd_title_tail_zero_padding() {
        let raw: Vec<u8> = (1u8..=12).collect();
        let mut padded = raw.clone();
        padded.resize(16, 0);
        let encoded = encode_pcm(&padded, 2, 16);
        let source = Fixture::new(&wave_format(2, 16, &raw));
        let paths = [source.0.clone()];
        let result = NativeDiscVerifier::load()
            .unwrap()
            .verify_lpcm(&paths, &[1], [Ok(lpcm_format(&encoded, 2, 16))].into_iter())
            .unwrap();
        assert_eq!(
            (result.bytes, result.sectors, result.track, result.offset),
            (16, 1, 0, 8)
        );
        let mut corrupted = encoded.clone();
        corrupted[15] ^= 0x01;
        let (status, result) =
            verify_lpcm_raw(&paths, &[1], 2, 16, std::slice::from_ref(&corrupted));
        assert_eq!(status, -5);
        assert_eq!(
            (result.track, result.offset, result.bytes, result.sectors),
            (0, 8, 15, 0)
        );
    }
    #[test]
    fn lpcm_batch_short_read_checks_complete_pairs_first() {
        let raw: Vec<u8> = (1u8..=32).collect();
        let encoded = encode_pcm(&raw, 2, 16);
        let header_len = wave_format(2, 16, &[]).len();
        let truncated_len = (header_len + 2 * 8 + 3) as u64;
        let source = Fixture::new(&wave_format(2, 16, &raw));
        let paths = [source.0.clone()];
        let mut compare = Compare::new(&paths);
        let mut pcm = Pcm::new(&[1]);
        pcm.open(&mut compare).unwrap();
        fs::OpenOptions::new()
            .write(true)
            .open(&source.0)
            .unwrap()
            .set_len(truncated_len)
            .unwrap();
        let mut corrupted = encoded.clone();
        corrupted[11] ^= 0x80;
        assert_eq!(
            pcm.sector(&mut compare, &lpcm_format(&corrupted, 2, 16)),
            Err(-5)
        );
        assert_eq!(
            (
                compare.result.track,
                compare.result.offset,
                compare.result.bytes
            ),
            (0, 8, 11)
        );

        let matching = Fixture::new(&wave_format(2, 16, &raw));
        let paths = [matching.0.clone()];
        let mut compare = Compare::new(&paths);
        let mut pcm = Pcm::new(&[1]);
        pcm.open(&mut compare).unwrap();
        fs::OpenOptions::new()
            .write(true)
            .open(&matching.0)
            .unwrap()
            .set_len(truncated_len)
            .unwrap();
        assert_eq!(
            pcm.sector(&mut compare, &lpcm_format(&encoded, 2, 16)),
            Err(-4)
        );
        assert_eq!(
            (
                compare.result.track,
                compare.result.offset,
                compare.result.bytes
            ),
            (0, 8, 16)
        );
    }
    #[test]
    fn lpcm_batch_source_boundary_errors_preserve_result() {
        let raw: Vec<u8> = (1u8..=8).collect();
        let encoded = encode_pcm(&raw, 2, 16);
        let source = Fixture::new(&wave_format(2, 16, &raw));
        let paths = [source.0.clone()];
        let mut extra = encoded.clone();
        extra.extend_from_slice(&encoded);
        let (status, result) = verify_lpcm_raw(&paths, &[1], 2, 16, std::slice::from_ref(&extra));
        assert_eq!(status, -6);
        assert_eq!(
            (result.track, result.offset, result.bytes, result.sectors),
            (0, 0, 8, 0)
        );
        let missing = std::env::current_dir().unwrap().join(format!(
            ".disc-verify-missing-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let absent = [source.0.clone(), missing];
        let (status, result) =
            verify_lpcm_raw(&absent, &[0, 1], 2, 16, std::slice::from_ref(&extra));
        assert_eq!(status, -4);
        assert_eq!(
            (result.track, result.offset, result.bytes, result.sectors),
            (0, 0, 8, 0)
        );
        let other = Fixture::new(&wave_format(2, 24, &[0; 12]));
        let mismatched = [source.0.clone(), other.0.clone()];
        let (status, result) =
            verify_lpcm_raw(&mismatched, &[0, 1], 2, 16, std::slice::from_ref(&extra));
        assert_eq!(status, -8);
        assert_eq!(
            (result.track, result.offset, result.bytes, result.sectors),
            (0, 0, 8, 0)
        );
    }
}
