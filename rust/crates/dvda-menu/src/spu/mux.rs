//! MPEG program-stream copy and subpicture insertion (port of `menu_spu_core`).
//!
//! Reproduces the historical multiplexer byte for byte: PACK/PES headers, the
//! private dvdauthor-data sector and the subpicture packets are written in the
//! same order with the same timing state machine.

use super::encode::dvd_encode;
use super::format::VideoFormat;
use super::image::{RgbaReader, SubPicture};
use super::xml::Document;
use std::io::{Read, Write};
use std::path::Path;

const DVD_RATE: u64 = 43886;
const SECTOR_SIZE: usize = 2048;
const SUB_STREAM: u8 = 0x20;
const MPID_PACK: u32 = 0xba;
const MPID_SYSTEM: u32 = 0xbb;
const MPID_PROGRAM_END: u32 = 0xb9;
const MPID_PRIVATE1: u32 = 0xbd;
const MPID_PAD: u32 = 0xbe;
const MPID_VIDEO_FIRST: u32 = 0xe0;
const MPID_VIDEO_LAST: u32 = 0xef;
const TBS: i32 = 90;

fn low_byte(value: u64) -> u8 {
    value.to_le_bytes()[0]
}

fn pack_header(header: &mut [u8; 32], time: u64, muxrate: u32, stuffing: u8) {
    let th = time / 300;
    let tl = time % 300;
    header[0] = 0x44 | low_byte((th >> 27) & 0x38) | low_byte((th >> 28) & 3);
    header[1] = low_byte(th >> 20);
    header[2] = 4 | low_byte((th >> 12) & 0xf8) | low_byte((th >> 13) & 3);
    header[3] = low_byte(th >> 5);
    header[4] = 4 | low_byte((th & 31) << 3) | low_byte((tl >> 7) & 3);
    header[5] = 1 | low_byte(tl << 1);
    header[6] = low_byte(u64::from(muxrate >> 14));
    header[7] = low_byte(u64::from(muxrate >> 6));
    header[8] = 3 | low_byte(u64::from(muxrate << 2));
    header[9] = 0xF8 | stuffing;
}

fn pes_header0(header: &mut [u8; 32], pts: u32) {
    let pts = u64::from(pts);
    header[0] = 0x81;
    header[1] = 0x80;
    header[2] = 5;
    header[3] = 0x21 | low_byte((pts >> 29) & 6);
    header[4] = low_byte(pts >> 22);
    header[5] = 1 | low_byte(pts >> 14);
    header[6] = low_byte(pts >> 7);
    header[7] = 1 | low_byte(pts << 1);
}

fn pes_header1(header: &mut [u8; 32], pts: u32) {
    pes_header0(header, pts);
    header[1] = 0x81;
    header[2] = 8;
    header[8] = 0x1e;
    header[9] = 0x60;
    header[10] = 0x3a;
}

fn pes_header2(header: &mut [u8; 32]) {
    header[0] = 0x81;
    header[1] = 0;
    header[2] = 0;
}

fn get_muxrate(buffer: &[u8]) -> u32 {
    u32::from(buffer[8] >> 2) | (u32::from(buffer[7]) * 64) | (u32::from(buffer[6]) * 16384)
}

fn get_gts(buffer: &[u8]) -> Option<u64> {
    if (buffer[8] & 3) != 3
        || (buffer[5] & 1) != 1
        || (buffer[4] & 4) != 4
        || (buffer[2] & 4) != 4
        || (buffer[0] & 0xc4) != 0x44
    {
        return None;
    }
    let th = u64::from(buffer[4] >> 3)
        + u64::from(buffer[3]) * 32
        + u64::from(buffer[2] & 3) * 32 * 256
        + u64::from(buffer[2] & 0xf8) * 32 * 128
        + u64::from(buffer[1]) * 1024 * 1024
        + u64::from(buffer[0] & 3) * 1024 * 1024 * 256
        + u64::from(buffer[0] & 0x38) * 1024 * 1024 * 128;
    let tl = u64::from((buffer[4] & 3) << 7) | u64::from(buffer[5] >> 1);
    Some(th * 300 + tl)
}

fn fix_gts(gts: &mut u64, nextgts: &mut u64) {
    if *gts < *nextgts {
        *gts = *nextgts;
    }
    *nextgts = *gts + DVD_RATE;
}

fn get_pts(buffer: &[u8]) -> Option<u32> {
    let buffer = buffer.get(..8)?;
    if (buffer[1] & 0xc0) == 0
        || buffer[2] < 4
        || (buffer[3] & 0xe1) != 0x21
        || (buffer[5] & 1) != 1
        || (buffer[7] & 1) != 1
    {
        return None;
    }
    Some(
        u32::from(buffer[7] >> 1)
            + u32::from(buffer[6]) * 0x80
            + u32::from(buffer[5] & 0xfe) * 16384
            + u32::from(buffer[4]) * 16384 * 256
            + u32::from(buffer[3] & 0x0e) * 16384 * 256 * 128,
    )
}

fn private_substream(payload: &[u8]) -> Result<Option<u8>, String> {
    let offset = usize::from(*payload.get(2).ok_or("truncated private PES header")?) + 3;
    let substream = *payload.get(offset).ok_or("truncated private PES payload")?;
    Ok(((substream & 0xE0) != 0x80).then_some(substream))
}

fn be32(value: u32) -> [u8; 4] {
    value.to_be_bytes()
}

fn be16(value: u16) -> [u8; 2] {
    value.to_be_bytes()
}

fn write_byte(data: &mut [u8], at: &mut usize, value: u8) -> Result<(), String> {
    let slot = data
        .get_mut(*at)
        .ok_or_else(|| "dvdauthor-data exceeds sector payload".to_owned())?;
    *slot = value;
    *at += 1;
    Ok(())
}

fn write_string(data: &mut [u8], at: &mut usize, text: &str) -> Result<(), String> {
    let bytes = text.as_bytes();
    let end = (*at)
        .checked_add(bytes.len() + 1)
        .filter(|&end| end <= data.len())
        .ok_or_else(|| "dvdauthor-data exceeds sector payload".to_owned())?;
    data[*at..end - 1].copy_from_slice(bytes);
    data[end - 1] = 0;
    *at = end;
    Ok(())
}

fn write_short(data: &mut [u8], at: &mut usize, value: u16) -> Result<(), String> {
    let end = (*at)
        .checked_add(2)
        .filter(|&end| end <= data.len())
        .ok_or_else(|| "dvdauthor-data exceeds sector payload".to_owned())?;
    data[*at..end].copy_from_slice(&value.to_be_bytes());
    *at = end;
    Ok(())
}

fn write_long(data: &mut [u8], at: &mut usize, value: u32) -> Result<(), String> {
    let end = (*at)
        .checked_add(4)
        .filter(|&end| end <= data.len())
        .ok_or_else(|| "dvdauthor-data exceeds sector payload".to_owned())?;
    data[*at..end].copy_from_slice(&value.to_be_bytes());
    *at = end;
    Ok(())
}

struct Mux {
    spus: Vec<SubPicture>,
    index: usize,
    next: Option<SubPicture>,
    tofs: i32,
    lastgts: u64,
    nextgts: u64,
    muxrate: u32,
    header_size: usize,
    subno: i32,
    skipped: i32,
    lps: u64,
    sector: [u8; SECTOR_SIZE],
    output: Vec<u8>,
    input: std::io::BufReader<std::fs::File>,
}

impl Mux {
    fn new(input: std::fs::File, document: Document) -> Self {
        let capacity = input
            .metadata()
            .ok()
            .and_then(|meta| usize::try_from(meta.len()).ok())
            .unwrap_or(0)
            .saturating_add(64 * 1024);
        Self {
            spus: document.spus,
            index: 0,
            next: None,
            tofs: -1,
            lastgts: 0,
            nextgts: 0,
            muxrate: 10080 * 10 / 4,
            header_size: 12,
            subno: -1,
            skipped: 0,
            lps: 0,
            sector: [0; SECTOR_SIZE],
            output: Vec::with_capacity(capacity),
            input: std::io::BufReader::with_capacity(256 * 1024, input),
        }
    }

    fn write(&mut self, bytes: &[u8]) {
        self.lps += bytes.len() as u64;
        self.output.extend_from_slice(bytes);
    }

    fn write_start(&mut self, code: u32) {
        self.write(&be32(0x100 + code));
    }

    fn get_next_sub(&mut self, rgba: &mut RgbaReader<'_>) -> Option<SubPicture> {
        while self.index < self.spus.len() {
            let mut spu = std::mem::take(&mut self.spus[self.index]);
            self.index += 1;
            if self.tofs > 0 {
                spu.spts += self.tofs;
            }
            match spu.process(rgba) {
                Ok(()) => return Some(spu),
                Err(_error) => self.skipped += 1,
            }
        }
        None
    }

    #[expect(
        clippy::cast_possible_truncation,
        reason = "The scheduling deadline intentionally truncates a nonnegative floating-point timestamp"
    )]
    fn due_gts(spu: &SubPicture) -> i64 {
        let due = (f64::from(spu.spts) - 0.15 * 90000.0) * 300.0;
        if due < 0.0 { 0 } else { due as i64 }
    }

    fn mux_next(&mut self, eoinput: bool, rgba: &mut RgbaReader<'_>) -> Result<(), String> {
        if self.lastgts == 0
            || self.tofs == -1
            || (!self.lps.is_multiple_of(SECTOR_SIZE as u64) && !eoinput)
        {
            return Ok(());
        }
        while let Some(mut current) = self.next.take() {
            let duegt = Self::due_gts(&current);
            if duegt > self.lastgts.cast_signed() && !eoinput {
                self.next = Some(current);
                break;
            }
            self.next = self.get_next_sub(rgba);
            if let Some(next) = &self.next
                && i64::from(current.spts) + i64::from(current.sd) + i64::from(TBS)
                    > i64::from(next.spts)
            {
                current.sd = -1;
            }
            if current.sd == -1
                && let Some(next) = &self.next
            {
                if next.spts > current.spts + TBS {
                    current.sd = next.spts - current.spts - TBS;
                } else {
                    self.skipped += 1;
                    continue;
                }
            }
            let sub_size = match dvd_encode(&mut current) {
                Ok(size) => size,
                Err(error) if error.contains("too large") => {
                    self.skipped += 1;
                    continue;
                }
                Err(error) => return Err(error),
            };
            self.subno += 1;
            self.lastgts = duegt.cast_unsigned();
            self.write_dvdauthor_data(&mut current)?;
            self.write_subpicture(&current, &sub_size);
        }
        Ok(())
    }

    #[expect(
        clippy::too_many_lines,
        reason = "The private metadata sector is serialized in protocol order in one pass"
    )]
    fn write_dvdauthor_data(&mut self, spu: &mut SubPicture) -> Result<(), String> {
        let pdl = SECTOR_SIZE - 6 - 10 - 4;
        self.write_start(MPID_PACK);
        let mut header = [0u8; 32];
        pack_header(&mut header, self.lastgts, self.muxrate, 0);
        fix_gts(&mut self.lastgts, &mut self.nextgts);
        self.write(&header[..10]);
        self.write(&[0, 0, 1, MPID_PAD.to_le_bytes()[0]]);
        self.write(&[(pdl >> 8).to_le_bytes()[0], pdl.to_le_bytes()[0]]);
        let sector = &mut self.sector[..pdl];
        sector.fill(0xff);
        let mut at = 0usize;
        write_string(sector, &mut at, "dvdauthor-data")?;
        write_byte(sector, &mut at, 2)?;
        write_byte(sector, &mut at, 1)?;
        write_byte(sector, &mut at, SUB_STREAM)?;
        write_long(sector, &mut at, spu.spts.cast_unsigned())?;
        write_long(
            sector,
            &mut at,
            if spu.sd == -1 {
                u32::MAX
            } else {
                (spu.sd + spu.spts).cast_unsigned()
            },
        )?;
        write_byte(sector, &mut at, 1)?;
        write_byte(
            sector,
            &mut at,
            u8::try_from(spu.numpal).map_err(|_| "master palette overflow".to_owned())?,
        )?;
        for color in spu.masterpal.iter().take(spu.numpal) {
            let color = *color;
            write_byte(sector, &mut at, u8::try_from(color.y()).unwrap())?;
            write_byte(sector, &mut at, u8::try_from(color.cr()).unwrap())?;
            write_byte(sector, &mut at, u8::try_from(color.cb()).unwrap())?;
        }
        if spu.numgroups != 0 {
            if spu.numgroups > 3 {
                return Err(format!("too many button groups: {}", spu.numgroups));
            }
            write_byte(sector, &mut at, 2)?;
            write_byte(
                sector,
                &mut at,
                u8::try_from(spu.numgroups).map_err(|_| "button group overflow".to_owned())?,
            )?;
            for group in 0..spu.numgroups {
                let mut words = [0u16; 4];
                for slot in (0..4).rev() {
                    let entry = spu.groupmap[group][slot];
                    if entry == -1 {
                        for word in &mut words {
                            *word <<= 4;
                        }
                    } else {
                        let highlight = usize::try_from((entry >> 8) & 0xFF)
                            .ok()
                            .and_then(|idx| spu.hlt.pal.get(idx))
                            .copied()
                            .ok_or_else(|| {
                                "button highlight palette index out of range".to_owned()
                            })?;
                        let select = usize::try_from(entry & 0xFF)
                            .ok()
                            .and_then(|idx| spu.sel.pal.get(idx))
                            .copied()
                            .ok_or_else(|| "button select palette index out of range".to_owned())?;
                        let highlight_index = u16::try_from(spu.find_master_pal(highlight)?)
                            .map_err(|_| "master palette index out of range".to_owned())?;
                        let select_index = u16::try_from(spu.find_master_pal(select)?)
                            .map_err(|_| "master palette index out of range".to_owned())?;
                        words[0] = (words[0] << 4) | highlight_index;
                        words[1] = (words[1] << 4) | u16::from(highlight.a >> 4);
                        words[2] = (words[2] << 4) | select_index;
                        words[3] = (words[3] << 4) | u16::from(select.a >> 4);
                    }
                }
                for word in words {
                    write_short(sector, &mut at, word)?;
                }
            }
        }
        if !spu.buttons.is_empty() {
            if spu.buttons.len() > 36 {
                return Err(format!("too many buttons: {} (max 36)", spu.buttons.len()));
            }
            write_byte(sector, &mut at, 3)?;
            write_byte(
                sector,
                &mut at,
                u8::try_from(spu.buttons.len()).map_err(|_| "too many buttons".to_owned())?,
            )?;
            for (index, button) in spu.buttons.iter().enumerate() {
                if button.r.x1 < button.r.x0 || button.r.y1 < button.r.y0 {
                    return Err("invalid button rectangle".into());
                }
                write_string(sector, &mut at, button.name.as_deref().unwrap_or(""))?;
                write_short(sector, &mut at, 0)?;
                write_byte(sector, &mut at, u8::from(button.autoaction))?;
                write_byte(
                    sector,
                    &mut at,
                    u8::try_from(button.group)
                        .map_err(|_| format!("invalid button group: {}", button.group))?,
                )?;
                write_short(
                    sector,
                    &mut at,
                    u16::try_from(button.r.x0)
                        .map_err(|_| format!("invalid button x0: {}", button.r.x0))?,
                )?;
                write_short(
                    sector,
                    &mut at,
                    u16::try_from(button.r.y0)
                        .map_err(|_| format!("invalid button y0: {}", button.r.y0))?,
                )?;
                write_short(
                    sector,
                    &mut at,
                    u16::try_from(button.r.x1)
                        .map_err(|_| format!("invalid button x1: {}", button.r.x1))?,
                )?;
                write_short(
                    sector,
                    &mut at,
                    u16::try_from(button.r.y1)
                        .map_err(|_| format!("invalid button y1: {}", button.r.y1))?,
                )?;
                let first = if index == 0 { spu.buttons.len() } else { index };
                let second = if index + 1 == spu.buttons.len() {
                    1
                } else {
                    index + 2
                };
                let up = button.up.clone().unwrap_or_else(|| first.to_string());
                let down = button.down.clone().unwrap_or_else(|| second.to_string());
                let left = button.left.clone().unwrap_or_else(|| first.to_string());
                let right = button.right.clone().unwrap_or_else(|| second.to_string());
                write_string(sector, &mut at, &up)?;
                write_string(sector, &mut at, &down)?;
                write_string(sector, &mut at, &left)?;
                write_string(sector, &mut at, &right)?;
            }
        }
        let data = self.sector[..pdl].to_vec();
        self.write(&data);
        Ok(())
    }

    fn write_subpicture(&mut self, spu: &SubPicture, sub: &[u8]) {
        let sub_size = sub.len();
        let mut sent = 0usize;
        let mut seq: u8 = 0;
        while sent != sub_size {
            if sent != 0 {
                self.header_size = 4;
            } else if self.header_size != 12 {
                self.header_size = 9;
            }
            let mut bytes_this_packet = SECTOR_SIZE - 20 - self.header_size;
            let mut stuffing =
                i32::try_from(bytes_this_packet).unwrap() - i32::try_from(sub_size - sent).unwrap();
            let stuffing = if stuffing < 0 {
                0
            } else {
                bytes_this_packet -= usize::try_from(stuffing).unwrap();
                if stuffing > 7 {
                    stuffing = 0;
                }
                usize::try_from(stuffing).unwrap()
            };
            self.write_start(MPID_PACK);
            let mut header = [0u8; 32];
            pack_header(&mut header, self.lastgts, self.muxrate, 0);
            fix_gts(&mut self.lastgts, &mut self.nextgts);
            self.write(&header[..10]);
            self.write_start(MPID_PRIVATE1);
            let length = u16::try_from(bytes_this_packet + self.header_size + stuffing).unwrap();
            self.write(&be16(length));
            if self.header_size == 9 {
                pes_header0(&mut header, spu.spts.cast_unsigned());
            } else if self.header_size == 12 {
                pes_header1(&mut header, spu.spts.cast_unsigned());
            } else {
                pes_header2(&mut header);
            }
            header[2] += u8::try_from(stuffing).unwrap();
            for byte in header.iter_mut().skip(self.header_size - 1).take(stuffing) {
                *byte = 0xff;
            }
            header[self.header_size + stuffing - 1] = SUB_STREAM;
            self.write(&header[..self.header_size + stuffing]);
            seq = seq.wrapping_add(1);
            self.write(&sub[sent..sent + bytes_this_packet]);
            sent += bytes_this_packet;
            bytes_this_packet += 20 + self.header_size + stuffing;
            if bytes_this_packet != SECTOR_SIZE {
                const FILL: [u8; SECTOR_SIZE] = [0xff; SECTOR_SIZE];
                self.write_start(MPID_PAD);
                let padding = u16::try_from(SECTOR_SIZE - bytes_this_packet - 6).unwrap();
                self.write(&be16(padding));
                self.write(&FILL[..padding as usize]);
            }
            let _ = seq;
        }
    }

    fn run(&mut self, rgba: &mut RgbaReader<'_>) -> Result<(), String> {
        self.next = self.get_next_sub(rgba);
        let mut pending_pack = false;
        let mut payload = Vec::new();
        loop {
            if !pending_pack {
                self.mux_next(false, rgba)?;
                let mut code = [0u8; 4];
                if self.input.read_exact(&mut code).is_err() {
                    break;
                }
                let start = u32::from_be_bytes(code);
                if start == 0x100 + MPID_PACK {
                    pending_pack = true;
                } else if (0x100 + MPID_SYSTEM..=0x100 + MPID_VIDEO_LAST).contains(&start) {
                    self.write(&code);
                    let mut length = [0u8; 2];
                    if self.input.read_exact(&mut length).is_err() {
                        break;
                    }
                    self.write(&length);
                    let length = u16::from_be_bytes(length) as usize;
                    payload.resize(length, 0);
                    if self.input.read_exact(&mut payload).is_err() {
                        break;
                    }
                    if start == 0x100 + MPID_PRIVATE1
                        && private_substream(&payload)? == Some(SUB_STREAM)
                    {
                        return Err(format!("duplicate substream ID {SUB_STREAM:02x}"));
                    }
                    self.write(&payload);
                    if start == 0x100 + MPID_VIDEO_FIRST
                        && self.tofs == -1
                        && let Some(pts) = get_pts(&payload)
                    {
                        if let Some(next) = self.next.as_mut() {
                            next.spts += pts.cast_signed();
                        }
                        self.tofs = pts.cast_signed();
                    }
                } else if start == 0x100 + MPID_PROGRAM_END {
                    self.write(&code);
                } else {
                    self.write(&code);
                    let mut window = start;
                    loop {
                        let mut byte = [0u8; 1];
                        if self.input.read_exact(&mut byte).is_err() {
                            pending_pack = false;
                            break;
                        }
                        self.write(&byte);
                        window = (window << 8) | u32::from(byte[0]);
                        if window == 0x100 + MPID_PACK {
                            pending_pack = true;
                            break;
                        }
                    }
                    if !pending_pack {
                        break;
                    }
                }
            }
            if pending_pack {
                pending_pack = false;
                let mut psbuffer = [0u8; 10];
                if self.input.read_exact(&mut psbuffer).is_err() {
                    break;
                }
                if let Some(gts) = get_gts(&psbuffer) {
                    self.lastgts = gts;
                    self.mux_next(false, rgba)?;
                    fix_gts(&mut self.lastgts, &mut self.nextgts);
                    self.muxrate = get_muxrate(&psbuffer);
                } else {
                    self.lastgts = self.nextgts;
                }
                let mut header = [0u8; 32];
                pack_header(&mut header, self.lastgts, self.muxrate, 0);
                self.write_start(MPID_PACK);
                self.write(&header[..10]);
            }
        }
        self.mux_next(true, rgba)?;
        if self.skipped != 0 || self.subno + 1 != i32::try_from(self.spus.len()).unwrap() {
            return Err("subpicture scheduling incomplete".into());
        }
        Ok(())
    }
}

pub(crate) fn run(
    document: Document,
    input: &Path,
    output: &Path,
    rgba: &mut RgbaReader<'_>,
) -> Result<(), String> {
    if document.spus.is_empty() {
        return Err("no subpictures".into());
    }
    if document.format != VideoFormat::Pal {
        // The historical menu path always programs PAL; keep the check explicit.
    }
    let input_file =
        std::fs::File::open(input).map_err(|error| format!("{}: {error}", input.display()))?;
    let mut mux = Mux::new(input_file, document);
    mux.run(rgba)?;
    let mut file =
        std::fs::File::create(output).map_err(|error| format!("{}: {error}", output.display()))?;
    file.write_all(&mux.output)
        .map_err(|error| format!("{}: {error}", output.display()))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn complete_pipeline_writes_subpicture_and_authoring_metadata() {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let directory =
            std::env::temp_dir().join(format!("dvda-spu-pipeline-{}-{unique}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        let xml = directory.join("menu.xml");
        let input = directory.join("input.mpg");
        let output = directory.join("output.mpg");
        let image = directory.join("image.png");
        std::fs::write(
            &xml,
            format!(
                "<subpictures format=\"PAL\"><stream><spu force=\"yes\" start=\"00:00:00.00\" end=\"00:00:01.00\" image=\"{}\"/></stream></subpictures>",
                image.display()
            ),
        )
        .unwrap();

        let mut source = vec![0u8; SECTOR_SIZE];
        source[..4].copy_from_slice(&[0, 0, 1, MPID_PACK.to_le_bytes()[0]]);
        let mut header = [0u8; 32];
        pack_header(&mut header, 90_000 * 300, 25_200, 0);
        source[4..14].copy_from_slice(&header[..10]);
        source[14..18].copy_from_slice(&[0, 0, 1, MPID_VIDEO_FIRST.to_le_bytes()[0]]);
        source[18..20].copy_from_slice(&8u16.to_be_bytes());
        pes_header0(&mut header, 90_000);
        source[20..28].copy_from_slice(&header[..8]);
        source[28..32].copy_from_slice(&[0, 0, 1, MPID_PROGRAM_END.to_le_bytes()[0]]);
        std::fs::write(&input, source).unwrap();

        let mut reads = 0;
        let mut rgba = |path: &Path, buffer: &mut [u8]| {
            assert_eq!(path, image);
            buffer[..16].copy_from_slice(&[255, 255, 255, 255].repeat(4));
            reads += 1;
            Ok((2, 2))
        };
        super::super::run(&xml, &input, &output, &mut rgba).unwrap();
        assert_eq!(reads, 1);

        let bytes = std::fs::read(&output).unwrap();
        assert_eq!(bytes.len(), 3 * SECTOR_SIZE);
        let data = crate::nav::dvdata::parse_sector(&bytes[SECTOR_SIZE..2 * SECTOR_SIZE])
            .expect("private metadata sector")
            .unwrap();
        assert_eq!(data.start_pts, 90_000);
        assert_eq!(data.end_pts, 180_000);
        assert_eq!(
            &bytes[2 * SECTOR_SIZE + 14..2 * SECTOR_SIZE + 18],
            &[0, 0, 1, MPID_PRIVATE1.to_le_bytes()[0]]
        );
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn truncated_pes_headers_are_rejected_without_panicking() {
        for payload in [
            &[][..],
            &[0][..],
            &[0, 0][..],
            &[0, 0, 0][..],
            &[0, 0, 4, 0][..],
        ] {
            assert!(private_substream(payload).is_err(), "payload {payload:?}");
        }
        assert_eq!(
            private_substream(&[0, 0, 0, SUB_STREAM]),
            Ok(Some(SUB_STREAM))
        );
        assert_eq!(private_substream(&[0, 0, 0, 0x80]), Ok(None));
        for length in 0..8 {
            assert_eq!(get_pts(&vec![0; length]), None);
        }
    }
}
