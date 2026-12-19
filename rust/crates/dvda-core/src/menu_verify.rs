//! Validate the menu actually stored in an ISO, including decoded page images.
use crate::formats::IsoEntryInfo;
use crate::{
    formats,
    gui::display_product_path,
    media,
    verification::issue,
    verify::{Job, read_iso_file},
};
use dvda_native::media::{Callbacks, Operation, OutputFormat, Request};
use serde_json::Value;
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};
fn read16(data: &[u8], offset: usize) -> Result<u16, String> {
    Ok(u16::from_be_bytes(
        data.get(offset..offset + 2)
            .ok_or("Menu table is truncated")?
            .try_into()
            .unwrap(),
    ))
}
fn read32(data: &[u8], offset: usize) -> Result<u32, String> {
    Ok(u32::from_be_bytes(
        data.get(offset..offset + 4)
            .ok_or("Menu table is truncated")?
            .try_into()
            .unwrap(),
    ))
}
fn cancel(caller: &mut dyn Callbacks) -> Result<(), String> {
    if caller.cancelled() {
        Err("成品验证已取消。".into())
    } else {
        Ok(())
    }
}
/// # Errors
/// Returns an error for truncated AMG tables, zero pages, inconsistent PGC
/// strides, cell chains or navigation links, or an end sector inconsistent with
/// the VOB length.
///
/// # Panics
/// Offset arithmetic can overflow on narrow targets with malformed pointers
/// when overflow checks are enabled. The final range lookup requires a nonempty
/// page list, ensured by rejecting zero pages above.
pub fn ranges(amg: &[u8], vob_bytes: u64) -> Result<Vec<(u32, u32)>, String> {
    let pointer = read32(amg, 0xcc)? as usize;
    let directory = if pointer == 0 { 0x1800 } else { pointer * 2048 };
    let pages = read16(amg, directory + 0x10)? as usize;
    if pages == 0 {
        return Err("AMG declares no menu pages".into());
    }
    // Each page contributes an eight-byte directory entry and a 306-byte PGC.
    // The 314-byte stride already includes the directory entry.
    let required = directory + 24 + pages * 314;
    if amg.len() < required {
        return Err("AMG_TABLE_OUT_OF_RANGE".into());
    }
    let mut bases = vec![directory + 0x10 + read32(amg, directory + 0x1c)? as usize];
    for i in 0..pages - 1 {
        bases.push(directory + 0x10 + read32(amg, directory + 0x24 + i * 8)? as usize);
    }
    if bases
        .windows(2)
        .any(|p| p[1].checked_sub(p[0]) != Some(0x132))
    {
        return Err("AMG_PGC_STRIDE_MISMATCH".into());
    }
    let mut ranges: Vec<(u32, u32)> = Vec::new();
    for (i, base) in bases.into_iter().enumerate() {
        let start = if i == 0 {
            0
        } else {
            read32(amg, base + 0x11e)?
        };
        let copy = if i == 0 {
            0
        } else {
            read32(amg, base + 0x126)?
        };
        let end = read32(amg, base + 0x12a)?;
        if copy != start {
            return Err("AMG_CELL_START_COPY_MISMATCH".into());
        }
        if end < start
            || ranges
                .last()
                .is_some_and(|p| p.1.checked_add(1) != Some(start))
        {
            return Err("AMG_CELL_CHAIN_BROKEN".into());
        }
        if pages > 1 {
            let next = read16(amg, base + 0x9c)? as usize;
            let previous = read16(amg, base + 0x9e)? as usize;
            if next != if i + 1 == pages { 0 } else { i + 2 } {
                return Err("AMG_NEXT_MENU_INVALID".into());
            }
            if i > 0 && previous != i {
                return Err("AMG_PREVIOUS_MENU_INVALID".into());
            }
        }
        ranges.push((start, end));
    }
    if u64::from(ranges.last().unwrap().1) + 1 != vob_bytes.div_ceil(2048) {
        return Err("AMG_LAST_CELL_END_MISMATCH".into());
    }
    Ok(ranges)
}
fn stills(data: &[u8], vob_bytes: u64) -> Result<u32, String> {
    if data.len() < 0x60 {
        return Err("ASVS_TOO_SHORT".into());
    }
    let records = read16(data, 12)? as usize;
    let sectors = vob_bytes.div_ceil(2048);
    if u64::from(read32(data, 20)?) + 1 != sectors {
        return Err("ASVS_SECTOR_COUNT_MISMATCH".into());
    }
    let mut pictures = 0;
    for i in 0..records {
        let offset = 0x60 + i * 8;
        let count = u32::from(*data.get(offset).ok_or("ASVS_TABLE_TRUNCATED")?);
        if count == 0 {
            return Err("ASVS_EMPTY_RECORD".into());
        }
        if u32::from(read16(data, offset + 2)?) != pictures + 1 {
            return Err("ASVS_PICTURE_SEQUENCE_BROKEN".into());
        }
        if u64::from(read32(data, offset + 4)?) * 2048 >= vob_bytes {
            return Err("ASVS_SECTOR_OUT_OF_RANGE".into());
        }
        pictures += count;
    }
    Ok(pictures)
}

fn extent_lba(entry: &IsoEntryInfo, iso_sectors: u64) -> Result<u64, String> {
    if entry.is_directory || entry.is_multi_extent {
        return Err(format!("AMG_ISO_EXTENT_INVALID: {}", entry.name));
    }
    let lba = u64::from(entry.logical_block_address)
        .checked_add(u64::from(entry.extended_attribute_blocks))
        .ok_or("AMG_ISO_EXTENT_OUT_OF_RANGE")?;
    let sectors = u64::from(entry.size).div_ceil(2048);
    if lba >= iso_sectors || lba.checked_add(sectors).is_none_or(|end| end > iso_sectors) {
        return Err(format!("AMG_ISO_EXTENT_OUT_OF_RANGE: {}", entry.name));
    }
    Ok(lba)
}

fn entry<'a>(files: &'a [IsoEntryInfo], name: &str) -> Option<&'a IsoEntryInfo> {
    files
        .iter()
        .find(|file| file.name.eq_ignore_ascii_case(name))
}

fn verify_navigation_pointers(
    amg: &[u8],
    audio_files: &[IsoEntryInfo],
    video_files: &[IsoEntryInfo],
    iso_sectors: u64,
) -> Result<(), String> {
    let amg_file = entry(audio_files, "AUDIO_TS.IFO").ok_or("MENU_FILE_MISSING: AUDIO_TS.IFO")?;
    let amg_lba = extent_lba(amg_file, iso_sectors)?;

    let amgm_declared = amg_lba
        .checked_add(u64::from(read32(amg, 0xc0)?))
        .ok_or("AMG_AMGM_POINTER_OUT_OF_RANGE")?;
    if amgm_declared >= iso_sectors {
        return Err(format!(
            "AMG_AMGM_POINTER_OUT_OF_RANGE: declared LBA {amgm_declared}, ISO has {iso_sectors} sectors"
        ));
    }
    let amgm = entry(audio_files, "AUDIO_TS.VOB").ok_or("AMG_AMGM_TARGET_MISSING")?;
    let menu_vob_lba = extent_lba(amgm, iso_sectors)?;
    if amgm_declared != menu_vob_lba {
        return Err(format!(
            "AMG_AMGM_POINTER_MISMATCH: AUDIO_TS.VOB is at LBA {menu_vob_lba}, pointer resolves to {amgm_declared}"
        ));
    }

    if !amg.len().is_multiple_of(2048) {
        return Err("AMG_BACKUP_POINTER_INVALID: AUDIO_TS.IFO is not sector aligned".into());
    }
    let backup_end = u64::from(read32(amg, 12)?).saturating_add(1);
    let amg_sectors = u64::try_from(amg.len() / 2048).map_err(|_| "AMG_BACKUP_POINTER_INVALID")?;
    let backup_pointer = backup_end
        .checked_sub(amg_sectors)
        .ok_or("AMG_BACKUP_POINTER_INVALID: backup address precedes AUDIO_TS.IFO")?;
    let backup_declared = amg_lba
        .checked_add(backup_pointer)
        .ok_or("AMG_BACKUP_POINTER_OUT_OF_RANGE")?;
    if backup_declared >= iso_sectors {
        return Err(format!(
            "AMG_BACKUP_POINTER_OUT_OF_RANGE: declared LBA {backup_declared}, ISO has {iso_sectors} sectors"
        ));
    }
    let backup = entry(audio_files, "AUDIO_TS.BUP").ok_or("AMG_BACKUP_TARGET_MISSING")?;
    let backup_lba = extent_lba(backup, iso_sectors)?;
    if backup_declared != backup_lba {
        return Err(format!(
            "AMG_BACKUP_POINTER_MISMATCH: AUDIO_TS.BUP is at LBA {backup_lba}, pointer resolves to {backup_declared}"
        ));
    }

    let asvs_pointer = u64::from(read32(amg, 0x30)?);
    match entry(audio_files, "AUDIO_SV.IFO") {
        Some(asvs) => {
            let expected = extent_lba(asvs, iso_sectors)?;
            let declared = amg_lba
                .checked_add(asvs_pointer)
                .ok_or("AMG_ASVS_POINTER_OUT_OF_RANGE")?;
            if declared >= iso_sectors {
                return Err(format!(
                    "AMG_ASVS_POINTER_OUT_OF_RANGE: declared LBA {declared}, ISO has {iso_sectors} sectors"
                ));
            }
            if declared != expected {
                return Err(format!(
                    "AMG_ASVS_POINTER_MISMATCH: AUDIO_SV.IFO is at LBA {expected}, pointer resolves to {declared}"
                ));
            }
        }
        None if asvs_pointer != 0 => {
            let declared = amg_lba
                .checked_add(asvs_pointer)
                .ok_or("AMG_ASVS_POINTER_OUT_OF_RANGE")?;
            if declared >= iso_sectors {
                return Err(format!(
                    "AMG_ASVS_POINTER_OUT_OF_RANGE: declared LBA {declared}, ISO has {iso_sectors} sectors"
                ));
            }
            return Err(format!(
                "AMG_ASVS_TARGET_MISSING: pointer resolves to LBA {declared}, AUDIO_SV.IFO is absent"
            ));
        }
        None => {}
    }

    verify_title_pointers(amg, amg_lba, audio_files, video_files, iso_sectors)
}

fn verify_title_pointers(
    amg: &[u8],
    amg_lba: u64,
    audio_files: &[IsoEntryInfo],
    video_files: &[IsoEntryInfo],
    iso_sectors: u64,
) -> Result<(), String> {
    // The two title tables are copies in separate sectors. Validate every
    // declared record in both so neither stale copy can hide a bad pointer.
    let mut declared_count = None;
    let pointers = [read32(amg, 0xc4)? as usize, read32(amg, 0xc8)? as usize];
    let legacy = pointers == [0, 0];
    let starts = if legacy {
        [0x800, 0x1000]
    } else {
        [pointers[0] * 2048, pointers[1] * 2048]
    };
    if !legacy && (starts[0] < 2048 || starts[1] <= starts[0]) {
        return Err("AMG_TITLE_TABLE_OUT_OF_RANGE".into());
    }
    for table_start in starts {
        let count = read16(amg, table_start)? as usize;
        let last_byte = read16(amg, table_start + 2)? as usize;
        let table_bytes = 4usize
            .checked_add(
                count
                    .checked_mul(14)
                    .ok_or("AMG_TITLE_TABLE_OUT_OF_RANGE")?,
            )
            .ok_or("AMG_TITLE_TABLE_OUT_OF_RANGE")?;
        let available = if legacy { 2048 } else { starts[1] - starts[0] };
        if table_bytes > available || last_byte.checked_add(1) != Some(table_bytes) {
            return Err("AMG_TITLE_TABLE_OUT_OF_RANGE".into());
        }
        if declared_count
            .replace(count)
            .is_some_and(|previous| previous != count)
        {
            return Err("AMG_TITLE_TABLE_COUNT_MISMATCH".into());
        }
        if table_start
            .checked_add(table_bytes)
            .is_none_or(|end| end > amg.len())
        {
            return Err("AMG_TITLE_TABLE_OUT_OF_RANGE".into());
        }
        for index in 0..count {
            let record = table_start + 4 + index * 14;
            let flags = amg[record];
            let titleset = amg[record + 8];
            let pointer = u64::from(read32(amg, record + 10)?);
            let declared = amg_lba
                .checked_add(pointer)
                .ok_or("AMG_ATSI_POINTER_OUT_OF_RANGE")?;
            if declared >= iso_sectors {
                return Err(format!(
                    "AMG_ATSI_POINTER_OUT_OF_RANGE: title {} resolves to LBA {declared}, ISO has {iso_sectors} sectors",
                    index + 1
                ));
            }

            if !(1..=99).contains(&titleset) {
                return Err(format!(
                    "AMG_ATSI_TITLESET_INVALID: title {} has titleset {titleset}",
                    index + 1
                ));
            }
            let video_link = flags & 0xc0 == 0x40;
            let name = if video_link {
                format!("VTS_{titleset:02}_0.IFO")
            } else {
                format!("ATS_{titleset:02}_0.IFO")
            };
            let directory = if video_link { video_files } else { audio_files };
            let prefix = if video_link { "AMG_VTSI" } else { "AMG_ATSI" };
            let atsi = entry(directory, &name).ok_or_else(|| {
                format!(
                    "{prefix}_TARGET_MISSING: title {} expects {name}",
                    index + 1
                )
            })?;
            let expected = extent_lba(atsi, iso_sectors)?;
            if declared != expected {
                return Err(format!(
                    "{prefix}_POINTER_MISMATCH: title {} expects {name} at LBA {expected}, pointer resolves to {declared}",
                    index + 1
                ));
            }
        }
    }
    Ok(())
}
struct Workspace(PathBuf);
impl Drop for Workspace {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
const MAX_NEAR_SOLID_COLORS: usize = 50;
const TRACKED_COLOR_LIMIT: usize = MAX_NEAR_SOLID_COLORS + 1;

#[allow(
    clippy::cast_precision_loss,
    reason = "RGB sums and squares stay below 2^53 and convert exactly to f64"
)]
fn integer_f64(value: u64) -> f64 {
    value as f64
}

fn validated_crop(
    image: &dvda_image::raster::Raster,
    crop: Option<(usize, usize, usize, usize)>,
) -> Result<(usize, usize, usize, usize, usize), String> {
    let size = image.dimensions();
    let width = size.width() as usize;
    let height = size.height() as usize;
    let (x, y, w, h) = crop.unwrap_or((0, 0, width, height));
    if w == 0
        || h == 0
        || x.checked_add(w).is_none_or(|end| end > width)
        || y.checked_add(h).is_none_or(|end| end > height)
    {
        return Err("Invalid menu statistics crop".into());
    }
    Ok((width, x, y, w, h))
}

struct FrameStatistics {
    deviation: f64,
    distinct_colors: usize,
}

impl FrameStatistics {
    const fn is_near_solid(&self) -> bool {
        self.deviation <= 1.0 || self.distinct_colors <= MAX_NEAR_SOLID_COLORS
    }
}

fn frame_statistics(
    image: &dvda_image::raster::Raster,
    caller: &mut dyn Callbacks,
) -> Result<FrameStatistics, String> {
    let (width, x, y, w, h) = validated_crop(image, None)?;
    let mut sum = [0u64; 3];
    let mut squares = [0u64; 3];
    let mut colors = [0u32; TRACKED_COLOR_LIMIT];
    let mut distinct = 0usize;
    for row in y..y + h {
        cancel(caller)?;
        for pixel in image.rgba()[(row * width + x) * 4..(row * width + x + w) * 4]
            .as_chunks::<4>()
            .0
        {
            for channel in 0..3 {
                let value = u64::from(pixel[channel]);
                sum[channel] += value;
                squares[channel] += value * value;
            }
            if distinct < TRACKED_COLOR_LIMIT {
                let packed =
                    (u32::from(pixel[0]) << 16) | (u32::from(pixel[1]) << 8) | u32::from(pixel[2]);
                if !colors[..distinct].contains(&packed) {
                    colors[distinct] = packed;
                    distinct += 1;
                }
            }
        }
    }
    let count =
        f64::from(u32::try_from(w * h).expect("crop is bounded by 16384-square raster dimensions"));
    let deviation = (0..3)
        .map(|channel| {
            let total = integer_f64(sum[channel]);
            let square_total = integer_f64(squares[channel]);
            ((square_total - total * total / count) / (count - 1.0).max(1.0))
                .max(0.0)
                .sqrt()
        })
        .sum::<f64>()
        / 3.0;
    Ok(FrameStatistics {
        deviation,
        distinct_colors: distinct,
    })
}

fn crop_mean_max(
    image: &dvda_image::raster::Raster,
    crop: (usize, usize, usize, usize),
    caller: &mut dyn Callbacks,
) -> Result<(f64, f64), String> {
    let (width, x, y, w, h) = validated_crop(image, Some(crop))?;
    let mut sum = 0u64;
    let mut maximum = 0u8;
    for row in y..y + h {
        cancel(caller)?;
        for pixel in image.rgba()[(row * width + x) * 4..(row * width + x + w) * 4]
            .as_chunks::<4>()
            .0
        {
            for &value in &pixel[..3] {
                sum += u64::from(value);
                maximum = maximum.max(value);
            }
        }
    }
    let count =
        f64::from(u32::try_from(w * h).expect("crop is bounded by 16384-square raster dimensions"));
    Ok((integer_f64(sum) / (3.0 * count), f64::from(maximum)))
}

#[cfg(test)]
fn stats(
    image: &dvda_image::raster::Raster,
    crop: Option<(usize, usize, usize, usize)>,
    caller: &mut dyn Callbacks,
) -> Result<[f64; 4], String> {
    let (width, x, y, w, h) = validated_crop(image, crop)?;
    let mut sum = [0u64; 3];
    let mut squares = [0u64; 3];
    let mut maximum = 0u8;
    let mut colors = Vec::new();
    for row in y..y + h {
        cancel(caller)?;
        for pixel in image.rgba()[(row * width + x) * 4..(row * width + x + w) * 4]
            .as_chunks::<4>()
            .0
        {
            let packed =
                (u32::from(pixel[0]) << 16) | (u32::from(pixel[1]) << 8) | u32::from(pixel[2]);
            if !colors.contains(&packed) {
                colors.push(packed);
            }
            for channel in 0..3 {
                let value = u64::from(pixel[channel]);
                sum[channel] += value;
                squares[channel] += value * value;
                maximum = maximum.max(pixel[channel]);
            }
        }
    }
    let count =
        f64::from(u32::try_from(w * h).expect("crop is bounded by 16384-square raster dimensions"));
    let mean = (0..3).map(|channel| integer_f64(sum[channel])).sum::<f64>() / (3.0 * count);
    let deviation = (0..3)
        .map(|channel| {
            let total = integer_f64(sum[channel]);
            let square_total = integer_f64(squares[channel]);
            ((square_total - total * total / count) / (count - 1.0).max(1.0))
                .max(0.0)
                .sqrt()
        })
        .sum::<f64>()
        / 3.0;
    Ok([
        mean,
        f64::from(maximum),
        deviation,
        f64::from(
            u32::try_from(colors.len())
                .expect("unique colors cannot exceed the bounded crop pixel count"),
        ),
    ])
}

/// # Errors
/// Returns an error if the audio directory, ISO metadata, or AMG cannot be read,
/// or navigation pointers fail validation. An unreadable video directory is
/// treated as empty.
pub fn verify_iso_navigation(iso: &Path) -> Result<(), String> {
    verify_iso_navigation_with_cache(iso, &formats::IsoMetadataCache::default())
}

/// # Errors
/// Returns the same directory, metadata, AMG-read, and navigation-validation
/// errors as [`verify_iso_navigation`], using the supplied directory cache.
pub fn verify_iso_navigation_with_cache(
    iso: &Path,
    cache: &formats::IsoMetadataCache,
) -> Result<(), String> {
    let audio_files = cache.list_directory(iso, "AUDIO_TS")?;
    let video_files = cache.list_directory(iso, "VIDEO_TS").unwrap_or_default();
    let iso_sectors = fs::metadata(iso).map_err(|error| error.to_string())?.len() / 2048;
    let amg = read_iso_file(iso, "AUDIO_TS/AUDIO_TS.IFO")?;
    verify_navigation_pointers(&amg, &audio_files, &video_files, iso_sectors)
}

/// # Errors
/// Returns the same cancellation, filesystem, navigation, extraction, decoding,
/// and image-statistics errors as [`verify_with_cache`].
pub fn verify(
    iso: &Path,
    expected: Option<&Value>,
    job: &Job,
    caller: &mut dyn Callbacks,
) -> Result<Vec<Value>, String> {
    verify_with_cache(
        iso,
        expected,
        job,
        &formats::IsoMetadataCache::default(),
        caller,
    )
}

/// # Errors
/// Returns an error on cancellation, invalid DVD-Audio filesystem/navigation or
/// still-picture tables, missing required menu files, ISO/workspace I/O failure,
/// page/frame decoding failure, or invalid image dimensions/crops. Plan count
/// mismatches and visual quality defects are returned as issues instead.
pub fn verify_with_cache(
    iso: &Path,
    expected: Option<&Value>,
    job: &Job,
    cache: &formats::IsoMetadataCache,
    caller: &mut dyn Callbacks,
) -> Result<Vec<Value>, String> {
    cancel(caller)?;
    formats::verify_dvd_audio_filesystem(iso)?;
    verify_iso_navigation_with_cache(iso, cache)?;
    let files = cache.list_directory(iso, "AUDIO_TS")?;
    let vob = files
        .iter()
        .find(|f| f.name.eq_ignore_ascii_case("AUDIO_TS.VOB"))
        .ok_or("MENU_FILE_MISSING: AUDIO_TS.VOB")?;
    let amg = read_iso_file(iso, "AUDIO_TS/AUDIO_TS.IFO")?;
    let ranges = ranges(&amg, u64::from(vob.size))?;
    let mut issues = Vec::new();
    if expected
        .and_then(|v| v["pages"].as_u64())
        .is_some_and(|pages| pages != ranges.len() as u64)
    {
        issues.push(issue(
            "MENU_PAGE_COUNT_MISMATCH",
            "AMG page count differs from the disc plan",
        ));
    }
    let still_vob = files
        .iter()
        .find(|f| f.name.eq_ignore_ascii_case("AUDIO_SV.VOB"));
    let still_ifo = files
        .iter()
        .any(|file| file.name.eq_ignore_ascii_case("AUDIO_SV.IFO"));
    let required = expected.is_none_or(|value| value["stills"].as_u64().unwrap_or(0) > 0);
    if required && (!still_ifo || still_vob.is_none()) {
        return Err(if still_ifo {
            "MENU_FILE_MISSING: AUDIO_SV.VOB"
        } else {
            "MENU_FILE_MISSING: AUDIO_SV.IFO"
        }
        .into());
    }
    let still_count = if let Some(vob) = still_vob {
        stills(
            &read_iso_file(iso, "AUDIO_TS/AUDIO_SV.IFO")?,
            u64::from(vob.size),
        )?
    } else {
        0
    };
    if expected
        .and_then(|v| v["stills"].as_u64())
        .is_some_and(|count| count != u64::from(still_count))
    {
        issues.push(issue(
            "ASVS_PICTURE_COUNT_MISMATCH",
            "Still-picture count differs from the disc plan",
        ));
    }
    fs::create_dir_all(&job.work_directory).map_err(|e| e.to_string())?;
    let work = Workspace(media::temporary_path(&job.work_directory.join("menu")));
    fs::create_dir(&work.0).map_err(|e| e.to_string())?;
    let vob_ranges = formats::iso_file_ranges(iso, "AUDIO_TS/AUDIO_TS.VOB", 128 * 1024)?;
    let index_pages = usize::try_from(
        expected
            .and_then(|v| v["index_pages"].as_u64())
            .unwrap_or(0),
    )
    .unwrap_or(usize::MAX);
    let albums = usize::try_from(expected.and_then(|v| v["albums"].as_u64()).unwrap_or(0))
        .unwrap_or(usize::MAX);
    let page_total = ranges.len();
    for (page, (start, end)) in ranges.into_iter().enumerate() {
        cancel(caller)?;
        caller.progress(page as u64, page_total as u64);
        crate::task_log::emit(
            caller,
            "verify_menu_page",
            (page + 1) as u64,
            page_total as u64,
            iso.file_name()
                .unwrap_or_default()
                .to_str()
                .unwrap_or_default(),
            &display_product_path(
                &job.final_directory,
                job.final_directory_display.as_deref(),
                iso,
            )
            .to_string_lossy(),
        );
        let image = decode_page(&vob_ranges, &work.0, (start, end), job, caller)?;
        issues.extend(page_issues(&image, page, index_pages, albums, caller)?);
    }
    caller.progress(page_total as u64, page_total as u64);
    Ok(issues)
}

fn decode_page(
    source: &formats::IsoFileRanges,
    work: &Path,
    (start, end): (u32, u32),
    job: &Job,
    caller: &mut dyn Callbacks,
) -> Result<dvda_image::raster::Raster, String> {
    let input = work.join("page.vob");
    let output = work.join("frame.png");
    let mut file = fs::File::create(&input).map_err(|e| e.to_string())?;
    let first_sector = u64::from(start);
    let sector_count = u64::from(end)
        .checked_sub(first_sector)
        .and_then(|count| count.checked_add(1))
        .ok_or("ISO range overflow")?;
    let range_start = first_sector.checked_mul(2048).ok_or("ISO range overflow")?;
    let range_length = sector_count.checked_mul(2048).ok_or("ISO range overflow")?;
    let mut range = source.range(range_start, range_length)?;
    while !range.is_empty() {
        cancel(caller)?;
        let Some(data) = range.next_chunk()? else {
            break;
        };
        file.write_all(&data).map_err(|e| e.to_string())?;
    }
    drop(file);
    let result = media::execute(
        media::Job {
            library: job.media_library.clone(),
            replace: true,
            timeout_millis: None,
            request: Request {
                operation: Operation::VideoFrame,
                input: input.to_string_lossy().into_owned(),
                output: Some(output.to_string_lossy().into_owned()),
                rate: 0,
                bits: 0,
                output_format: OutputFormat::None,
                soxr: false,
                dither: false,
                compression: 0,
                cover: false,
                tags: Vec::new(),
            },
        },
        caller,
    );
    if result.exit_code != Some(0) || result.failure.is_some() {
        return Err("Cannot decode menu page".into());
    }
    fs::File::open(&output)
        .and_then(|file| dvda_image::codec::decode(std::io::BufReader::new(file)))
        .map_err(|error| error.to_string())
}

fn page_issues(
    image: &dvda_image::raster::Raster,
    page: usize,
    index_pages: usize,
    albums: usize,
    caller: &mut dyn Callbacks,
) -> Result<Vec<Value>, String> {
    let mut issues = Vec::new();
    let frame = frame_statistics(image, caller)?;
    let height = image.dimensions().height() as usize;
    if !matches!(height, 480 | 576) {
        return Err("Invalid menu frame statistics".into());
    }
    if frame.is_near_solid() {
        issues.push(issue(
            "MENU_FRAME_NEAR_SOLID",
            format!("Menu page {} is nearly solid", page + 1),
        ));
    }
    if page < index_pages {
        let scaled = |value: usize| (value * height / 576) & !1;
        let thumb = scaled(100).max(50);
        for cell in 0..albums.saturating_sub(page * 12).min(12) {
            let x = (cell % 4) * 180;
            let y = scaled(60) + (cell / 4) * scaled(140);
            for (code, crop, kind) in [
                ("MENU_INDEX_BACKGROUND_INVALID", (x + 1, y + 1, 3, 3), 0),
                (
                    "MENU_INDEX_THUMBNAIL_MISSING",
                    (x + (180 - thumb) / 2, y + 5, thumb, thumb),
                    1,
                ),
                (
                    "MENU_INDEX_LABEL_MISSING",
                    (x + 5, y + 5 + thumb + 2, 170, scaled(28).max(20)),
                    2,
                ),
            ] {
                let (mean, maximum) = crop_mean_max(image, crop, caller)?;
                let bad = match kind {
                    0 => mean > 160.0,
                    1 => mean <= 3.0,
                    _ => maximum <= 200.0 || mean > 200.0,
                };
                if bad {
                    issues.push(issue(
                        code,
                        format!("Menu page {}, cell {}", page + 1, cell + 1),
                    ));
                }
            }
        }
    }
    Ok(issues)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TestCallbacks(bool);
    impl Callbacks for TestCallbacks {
        fn emit(&mut self, _: i32, _: &str) {}
        fn cancelled(&mut self) -> bool {
            self.0
        }
    }

    fn color_raster(columns: usize, height: usize) -> dvda_image::raster::Raster {
        let mut rgba = Vec::with_capacity(columns * height * 4);
        for _ in 0..height {
            for index in 0..columns {
                let color = [
                    u8::try_from(index * 5).unwrap(),
                    u8::try_from(columns - index).unwrap(),
                    u8::try_from(index * 3 % 256).unwrap(),
                ];
                rgba.extend_from_slice(&[color[0], color[1], color[2], 255]);
            }
        }
        dvda_image::raster::Raster::from_rgba(
            dvda_image::geometry::Dimensions::new(
                u32::try_from(columns).unwrap(),
                u32::try_from(height).unwrap(),
            )
            .unwrap(),
            rgba,
        )
        .unwrap()
    }

    #[test]
    fn rust_statistics_preserve_channel_mean_sample_deviation_and_crop() {
        struct Caller(bool);
        impl Callbacks for Caller {
            fn emit(&mut self, _: i32, _: &str) {}
            fn cancelled(&mut self) -> bool {
                self.0
            }
        }
        let image = dvda_image::raster::Raster::from_rgba(
            dvda_image::geometry::Dimensions::new(2, 1).unwrap(),
            vec![0, 10, 20, 255, 100, 110, 120, 255],
        )
        .unwrap();
        let mut caller = Caller(false);
        let values = stats(&image, None, &mut caller).unwrap();
        assert_eq!(values[0], 60.0);
        assert_eq!(values[1], 120.0);
        assert!((values[2] - 5000_f64.sqrt()).abs() < 1e-10);
        assert_eq!(values[3], 2.0);
        assert_eq!(
            stats(&image, Some((1, 0, 1, 1)), &mut caller).unwrap(),
            [110.0, 120.0, 0.0, 1.0]
        );
        assert!(stats(&image, Some((usize::MAX, 0, 1, 1)), &mut caller).is_err());
        caller.0 = true;
        assert!(stats(&image, None, &mut caller).is_err());
    }

    fn file(name: &str, lba: u32, size: u32, extended_attribute_blocks: u8) -> IsoEntryInfo {
        IsoEntryInfo {
            name: name.into(),
            is_directory: false,
            logical_block_address: lba,
            size,
            extended_attribute_blocks,
            is_multi_extent: false,
        }
    }

    fn navigation_fixture() -> (Vec<u8>, Vec<IsoEntryInfo>) {
        let mut amg = vec![0u8; 3 * 2048];
        amg[12..16].copy_from_slice(&37u32.to_be_bytes());
        amg[0x30..0x34].copy_from_slice(&42u32.to_be_bytes());
        amg[0xc0..0xc4].copy_from_slice(&30u32.to_be_bytes());
        let records = [(1u8, 80u32), (1, 80), (2, 140)];
        for table_start in [0x800usize, 0x1000] {
            amg[table_start..table_start + 2]
                .copy_from_slice(&(u16::try_from(records.len()).unwrap()).to_be_bytes());
            let last_byte = 4 + 14 * records.len() - 1;
            amg[table_start + 2..table_start + 4]
                .copy_from_slice(&(u16::try_from(last_byte).unwrap()).to_be_bytes());
            for (index, (titleset, pointer)) in records.iter().copied().enumerate() {
                let record = table_start + 4 + index * 14;
                amg[record] = 0x81;
                amg[record + 8] = titleset;
                amg[record + 10..record + 14].copy_from_slice(&pointer.to_be_bytes());
            }
        }
        let files = vec![
            file("AUDIO_TS.IFO", 19, 3 * 2048, 1),
            file("AUDIO_TS.VOB", 50, 2 * 2048, 0),
            file("AUDIO_TS.BUP", 55, 3 * 2048, 0),
            file("AUDIO_SV.IFO", 61, 2 * 2048, 1),
            file("ATS_01_0.IFO", 99, 2 * 2048, 1),
            file("ATS_02_0.IFO", 159, 2 * 2048, 1),
        ];
        (amg, files)
    }

    #[test]
    fn navigation_pointers_resolve_through_iso_extents_for_both_title_tables() {
        let (amg, files) = navigation_fixture();
        verify_navigation_pointers(&amg, &files, &[], 300).unwrap();
    }

    fn authored_manager(title_counts: &[usize], pages: usize) -> Vec<u8> {
        use dvda_author::{amg, atsi, samg};
        let groups = title_counts
            .iter()
            .map(|&count| amg::Group {
                titles: (0..count)
                    .map(|track| atsi::Title {
                        tracks: vec![
                            samg::Track {
                                mlp: false,
                                channels: 2,
                                bits: 16,
                                rate: 48000,
                                channel_assignment: 1,
                                first_pts: 0,
                                pts_length: 9000,
                                first_sector: u32::try_from(track).unwrap(),
                                last_sector: u32::try_from(track).unwrap(),
                            }
                            .into(),
                        ],
                    })
                    .collect(),
                atsi_sectors: 2,
            })
            .collect::<Vec<_>>();
        amg::encode(
            &groups,
            &amg::Layout {
                top_vob_sectors: u32::try_from(pages).unwrap() * 2,
                ..Default::default()
            },
            &amg::Options {
                menu: Some(amg::Menu {
                    page_sectors: vec![3; pages],
                    ..Default::default()
                }),
                ..Default::default()
            },
        )
        .unwrap()
        .bytes
    }

    #[test]
    fn authored_pgci_accepts_sector_boundary_and_maximum_page_tables() {
        for pages in [1, 26, 255] {
            let amg = authored_manager(&[1], pages);
            let actual = ranges(&amg, pages as u64 * 2 * 2048).unwrap();
            assert_eq!(
                actual,
                (0..pages)
                    .map(|page| (
                        u32::try_from(page).unwrap() * 2,
                        u32::try_from(page).unwrap() * 2 + 1
                    ))
                    .collect::<Vec<_>>()
            );
        }
    }

    #[test]
    fn authored_multi_sector_title_tables_resolve_every_title() {
        for counts in [vec![99, 48], vec![99; 9]] {
            let amg = authored_manager(&counts, 26);
            let amg_lba = 20;
            let mut files = vec![
                file(
                    "AUDIO_TS.IFO",
                    amg_lba,
                    u32::try_from(amg.len()).unwrap(),
                    0,
                ),
                file(
                    "AUDIO_TS.VOB",
                    amg_lba + read32(&amg, 0xc0).unwrap(),
                    52 * 2048,
                    0,
                ),
                file(
                    "AUDIO_TS.BUP",
                    amg_lba + read32(&amg, 12).unwrap() + 1
                        - u32::try_from(amg.len()).unwrap() / 2048,
                    u32::try_from(amg.len()).unwrap(),
                    0,
                ),
            ];
            let first_table = read32(&amg, 0xc4).unwrap() as usize * 2048;
            let mut title = 0;
            for (group, count) in counts.iter().enumerate() {
                files.push(file(
                    &format!("ATS_{:02}_0.IFO", group + 1),
                    amg_lba + read32(&amg, first_table + 4 + 14 * title + 10).unwrap(),
                    2 * 2048,
                    0,
                ));
                title += count;
            }
            verify_navigation_pointers(&amg, &files, &[], 10000).unwrap();
        }
    }

    #[test]
    fn video_link_titles_resolve_vtsi_extents_relative_to_the_amg() {
        let (mut amg, audio_files) = navigation_fixture();
        let title_count = 4u16;
        let last_byte = 4 + 14 * usize::from(title_count) - 1;
        for table_start in [0x800usize, 0x1000] {
            amg[table_start..table_start + 2].copy_from_slice(&title_count.to_be_bytes());
            amg[table_start + 2..table_start + 4]
                .copy_from_slice(&(u16::try_from(last_byte).unwrap()).to_be_bytes());
            let record = table_start + 4 + 3 * 14;
            amg[record] = 0x41;
            amg[record + 8] = 1;
            amg[record + 10..record + 14].copy_from_slice(&200u32.to_be_bytes());
        }
        let video_files = [file("VTS_01_0.IFO", 219, 2 * 2048, 1)];
        verify_navigation_pointers(&amg, &audio_files, &video_files, 300).unwrap();
    }

    #[test]
    fn navigation_rejects_a_bad_pointer_in_either_declared_title_table() {
        let (mut amg, files) = navigation_fixture();
        let record = 0x1000 + 4 + 2 * 14;
        amg[record + 10..record + 14].copy_from_slice(&141u32.to_be_bytes());
        assert!(
            verify_navigation_pointers(&amg, &files, &[], 300)
                .unwrap_err()
                .starts_with("AMG_ATSI_POINTER_MISMATCH")
        );
    }

    #[test]
    fn navigation_rejects_wrong_menu_video_and_backup_extents() {
        let (mut amg, files) = navigation_fixture();
        amg[0xc0..0xc4].copy_from_slice(&31u32.to_be_bytes());
        assert!(
            verify_navigation_pointers(&amg, &files, &[], 300)
                .unwrap_err()
                .starts_with("AMG_AMGM_POINTER_MISMATCH")
        );

        let (mut amg, files) = navigation_fixture();
        amg[12..16].copy_from_slice(&38u32.to_be_bytes());
        assert!(
            verify_navigation_pointers(&amg, &files, &[], 300)
                .unwrap_err()
                .starts_with("AMG_BACKUP_POINTER_MISMATCH")
        );
    }

    #[test]
    fn navigation_rejects_out_of_range_pointers_and_table_lengths() {
        let (mut amg, files) = navigation_fixture();
        amg[0x30..0x34].copy_from_slice(&u32::MAX.to_be_bytes());
        assert!(
            verify_navigation_pointers(&amg, &files, &[], 300)
                .unwrap_err()
                .starts_with("AMG_ASVS_POINTER_OUT_OF_RANGE")
        );

        let (mut amg, files) = navigation_fixture();
        amg[0x800..0x802].copy_from_slice(&200u16.to_be_bytes());
        assert_eq!(
            verify_navigation_pointers(&amg, &files, &[], 300).unwrap_err(),
            "AMG_TITLE_TABLE_OUT_OF_RANGE"
        );
    }

    #[test]
    fn still_header_rejects_every_short_self_consistent_zero_record() {
        for length in 24..0x60 {
            assert_eq!(
                stills(&vec![0; length], 2048).unwrap_err(),
                "ASVS_TOO_SHORT",
                "length {length}"
            );
        }
        assert_eq!(stills(&[0; 0x60], 2048).unwrap(), 0);
    }

    #[test]
    fn still_header_accepts_large_vobs_with_valid_sector_metadata() {
        let mut ifo = vec![0u8; 0x60];
        ifo[20..24].copy_from_slice(&4096u32.to_be_bytes());
        assert_eq!(stills(&ifo, 4097 * 2048), Ok(0));
    }
    #[test]
    fn navigation_rejects_wrong_links_and_truncated_tables() {
        let mut amg = vec![0u8; 8192];
        amg[0x1810..0x1812].copy_from_slice(&2u16.to_be_bytes());
        amg[0x181c..0x1820].copy_from_slice(&0x18u32.to_be_bytes());
        amg[0x1824..0x1828].copy_from_slice(&0x14au32.to_be_bytes());
        let a = 0x1828;
        let b = a + 0x132;
        amg[a + 0x9c..a + 0x9e].copy_from_slice(&2u16.to_be_bytes());
        amg[b + 0x9e..b + 0xa0].copy_from_slice(&1u16.to_be_bytes());
        amg[a + 0x12a..a + 0x12e].copy_from_slice(&9u32.to_be_bytes());
        amg[b + 0x11e..b + 0x122].copy_from_slice(&10u32.to_be_bytes());
        amg[b + 0x126..b + 0x12a].copy_from_slice(&10u32.to_be_bytes());
        amg[b + 0x12a..b + 0x12e].copy_from_slice(&19u32.to_be_bytes());
        assert_eq!(ranges(&amg, 40960).unwrap(), vec![(0, 9), (10, 19)]);
        assert!(ranges(&amg[..6500], 40960).is_err());
        amg[a + 0x9d] = 3;
        assert_eq!(ranges(&amg, 40960).unwrap_err(), "AMG_NEXT_MENU_INVALID");
    }

    #[test]
    fn bounded_distinct_color_count_flags_fifty_but_not_fifty_one_colors() {
        let mut caller = TestCallbacks(false);
        let fifty = color_raster(50, 480);
        let statistics = frame_statistics(&fifty, &mut caller).unwrap();
        assert_eq!(statistics.distinct_colors, 50);
        assert!(statistics.is_near_solid());
        let issues = page_issues(&fifty, 0, 0, 0, &mut caller).unwrap();
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0]["Code"], "MENU_FRAME_NEAR_SOLID");

        let fifty_one = color_raster(51, 480);
        let statistics = frame_statistics(&fifty_one, &mut caller).unwrap();
        assert_eq!(statistics.distinct_colors, 51);
        assert!(statistics.deviation > 1.0);
        assert!(!statistics.is_near_solid());
        let issues = page_issues(&fifty_one, 0, 0, 0, &mut caller).unwrap();
        assert_eq!(issues.len(), 0);
    }

    #[test]
    fn crop_mean_max_matches_stats_and_rejects_the_same_invalid_crops() {
        let image = color_raster(3, 2);
        let mut caller = TestCallbacks(false);
        for crop in [(0, 0, 3, 2), (1, 0, 2, 1), (2, 1, 1, 1), (0, 0, 1, 2)] {
            let expected = stats(&image, Some(crop), &mut caller).unwrap();
            let (mean, maximum) = crop_mean_max(&image, crop, &mut caller).unwrap();
            assert_eq!(mean.to_bits(), expected[0].to_bits());
            assert_eq!(maximum.to_bits(), expected[1].to_bits());
        }
        for crop in [
            (usize::MAX, 0, 1, 1),
            (0, 0, 0, 1),
            (0, 0, 1, 0),
            (2, 0, 2, 1),
            (0, 1, 1, 2),
        ] {
            let expected = stats(&image, Some(crop), &mut caller).unwrap_err();
            assert_eq!(
                crop_mean_max(&image, crop, &mut caller).unwrap_err(),
                expected
            );
        }
    }

    struct Scratch(PathBuf);
    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn iso_record(name: &[u8], lba: u32, size: u32, directory: bool) -> Vec<u8> {
        let mut data = vec![0; 33 + name.len() + usize::from(name.len().is_multiple_of(2))];
        data[0] = u8::try_from(data.len()).unwrap();
        data[2..6].copy_from_slice(&lba.to_le_bytes());
        data[6..10].copy_from_slice(&lba.to_be_bytes());
        data[10..14].copy_from_slice(&size.to_le_bytes());
        data[14..18].copy_from_slice(&size.to_be_bytes());
        data[25] = if directory { 2 } else { 0 };
        data[32] = u8::try_from(name.len()).unwrap();
        data[33..33 + name.len()].copy_from_slice(name);
        data
    }

    fn write_range_iso(path: &Path) {
        let mut bytes = vec![0u8; 30 * 2048];
        let pvd = &mut bytes[16 * 2048..17 * 2048];
        pvd[0] = 1;
        pvd[1..6].copy_from_slice(b"CD001");
        pvd[6] = 1;
        pvd[128..130].copy_from_slice(&2048u16.to_le_bytes());
        pvd[130..132].copy_from_slice(&2048u16.to_be_bytes());
        pvd[156..190].copy_from_slice(&iso_record(&[0], 20, 2048, true));
        let root = [
            iso_record(&[0], 20, 2048, true),
            iso_record(&[1], 20, 2048, true),
            iso_record(b"AUDIO_TS", 21, 2048, true),
        ]
        .concat();
        bytes[20 * 2048..20 * 2048 + root.len()].copy_from_slice(&root);
        let audio = [
            iso_record(&[0], 21, 2048, true),
            iso_record(&[1], 20, 2048, true),
            iso_record(b"AUDIO_TS.VOB;1", 22, 6 * 2048, false),
        ]
        .concat();
        bytes[21 * 2048..21 * 2048 + audio.len()].copy_from_slice(&audio);
        for (offset, byte) in bytes[22 * 2048..28 * 2048].iter_mut().enumerate() {
            *byte = u8::try_from((offset * 31 + 7) % 256).unwrap();
        }
        fs::write(path, &bytes).unwrap();
    }

    #[test]
    fn direct_iso_ranges_match_full_file_chunks_and_reject_out_of_bounds() {
        let scratch =
            Scratch(std::env::temp_dir().join(format!("dvda-menu-range-{}", std::process::id())));
        fs::create_dir_all(&scratch.0).unwrap();
        let path = scratch.0.join("menu.iso");
        write_range_iso(&path);
        let mut full = Vec::new();
        let mut chunks = formats::iso_file_chunks(&path, "AUDIO_TS/AUDIO_TS.VOB", 2048).unwrap();
        while let Some(chunk) = chunks.next_chunk().unwrap() {
            full.extend(chunk);
        }
        assert_eq!(full.len(), 6 * 2048);
        let ranges = formats::iso_file_ranges(&path, "AUDIO_TS/AUDIO_TS.VOB", 2048).unwrap();
        assert_eq!(ranges.len(), u64::try_from(full.len()).unwrap());
        for (start_sector, sector_count) in [(0usize, 1usize), (1, 2), (3, 2), (5, 1), (0, 6)] {
            let start = u64::try_from(start_sector * 2048).unwrap();
            let length = u64::try_from(sector_count * 2048).unwrap();
            let mut range = ranges.range(start, length).unwrap();
            let mut actual = Vec::new();
            while let Some(chunk) = range.next_chunk().unwrap() {
                actual.extend(chunk);
            }
            let begin = start_sector * 2048;
            assert_eq!(actual, full[begin..begin + sector_count * 2048]);
        }
        let Err(error) = ranges.range(5 * 2048, 2 * 2048) else {
            panic!("expected out-of-range ISO extent error");
        };
        assert_eq!(error, "failed to fill whole buffer");
        assert!(ranges.range(7 * 2048, 2048).is_err());
        assert!(ranges.range(u64::MAX, 1).is_err());
    }

    fn photo_like_raster() -> dvda_image::raster::Raster {
        const WIDTH: usize = 720;
        const HEIGHT: usize = 576;
        let mut rgba = Vec::with_capacity(WIDTH * HEIGHT * 4);
        for y in 0..HEIGHT {
            for x in 0..WIDTH {
                let red = u8::try_from((x / 90) * 32 + 16).expect("red gradient fits u8");
                let green = u8::try_from((y / 72) * 32 + 16).expect("green gradient fits u8");
                let blue = u8::try_from((x * 3 + y * 5) / 360 % 8 * 32 + 16)
                    .expect("blue gradient fits u8");
                rgba.extend_from_slice(&[red, green, blue, 255]);
            }
        }
        dvda_image::raster::Raster::from_rgba(
            dvda_image::geometry::Dimensions::new(
                u32::try_from(WIDTH).unwrap(),
                u32::try_from(HEIGHT).unwrap(),
            )
            .unwrap(),
            rgba,
        )
        .unwrap()
    }

    fn crop_grid() -> [(usize, usize, usize, usize); 36] {
        std::array::from_fn(|index| {
            let column = index % 6;
            let row = index / 6;
            (column * 120, row * 96, 120, 96)
        })
    }

    fn crop_decision(mean: f64, maximum: f64) -> u8 {
        let mut flags = 0u8;
        if mean > 160.0 {
            flags |= 1;
        }
        if mean <= 3.0 {
            flags |= 2;
        }
        if maximum <= 200.0 || mean > 200.0 {
            flags |= 4;
        }
        flags
    }

    fn legacy_decisions(
        image: &dvda_image::raster::Raster,
        crops: &[(usize, usize, usize, usize); 36],
        caller: &mut dyn Callbacks,
    ) -> (bool, [u8; 36]) {
        let frame = stats(image, None, caller).unwrap();
        let near_solid =
            frame[2] <= 1.0 || frame[3] <= f64::from(u32::try_from(MAX_NEAR_SOLID_COLORS).unwrap());
        let mut decisions = [0u8; 36];
        for (region, slot) in crops.iter().zip(decisions.iter_mut()) {
            let values = stats(image, Some(*region), caller).unwrap();
            *slot = crop_decision(values[0], values[1]);
        }
        (near_solid, decisions)
    }

    fn fast_decisions(
        image: &dvda_image::raster::Raster,
        crops: &[(usize, usize, usize, usize); 36],
        caller: &mut dyn Callbacks,
    ) -> (bool, [u8; 36]) {
        let frame = frame_statistics(image, caller).unwrap();
        let near_solid = frame.is_near_solid();
        let mut decisions = [0u8; 36];
        for (region, slot) in crops.iter().zip(decisions.iter_mut()) {
            let (mean, maximum) = crop_mean_max(image, *region, caller).unwrap();
            *slot = crop_decision(mean, maximum);
        }
        (near_solid, decisions)
    }

    #[test]
    #[ignore = "opt-in release benchmark; run with --release -- --ignored --nocapture"]
    fn bench_menu_frame_stats_throughput() {
        use std::hint::black_box;
        use std::time::Instant;

        const FRAMES: usize = 100;
        let image = photo_like_raster();
        let crops = crop_grid();
        let mut caller = TestCallbacks(false);
        let legacy_result = black_box(legacy_decisions(&image, &crops, &mut caller));
        let fast_result = black_box(fast_decisions(&image, &crops, &mut caller));
        assert_eq!(fast_result, legacy_result);
        assert!(!fast_result.0, "benchmark fixture must not look near solid");

        let legacy_start = Instant::now();
        for _ in 0..FRAMES {
            black_box(legacy_decisions(&image, &crops, &mut caller));
        }
        let legacy_secs = legacy_start.elapsed().as_secs_f64();

        let fast_start = Instant::now();
        for _ in 0..FRAMES {
            black_box(fast_decisions(&image, &crops, &mut caller));
        }
        let fast_secs = fast_start.elapsed().as_secs_f64();

        let legacy_ms = legacy_secs * 1000.0;
        let fast_ms = fast_secs * 1000.0;
        let speedup = legacy_secs / fast_secs.max(1e-9);
        println!(
            "[bench:menu-stats] frames={FRAMES} legacy_ms={legacy_ms:.2} fast_ms={fast_ms:.2} speedup={speedup:.2}x"
        );
    }
}
