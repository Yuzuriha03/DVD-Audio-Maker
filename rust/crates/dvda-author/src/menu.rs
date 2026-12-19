//! DVD-Audio menu and still-picture authoring orchestration.
//!
//! Layout, text, image arguments, SPU/navigation XML, still-stream repair and
//! sector accounting live here. The caller supplies the existing image,
//! MPEG-2 and menu implementations through `Backend`; no C author is invoked.

use crate::{Callbacks, atsi};
use std::{
    collections::HashMap,
    fmt::Write as _,
    fs::{self, File, OpenOptions},
    io::{Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    sync::Arc,
};

const SECTOR: u64 = 2048;
const WIDTH: u16 = 720;
const INDEX_CELLS: usize = 12;
const MAX_ROWS: usize = 30;

/// Inputs for one MPEG menu or still stream; still encoding ignores `wav`.
pub struct MpegRequest<'a> {
    pub y4m: &'a Path,
    pub wav: &'a Path,
    pub output: &'a Path,
    pub norm: &'a str,
    pub aspect: &'a str,
    pub still: bool,
}

/// All calls are synchronous and operate on paths and typed requests.
/// `write_y4m` receives `pal`/`secam`/`ntsc` and a display aspect string;
/// the backend maps the norm to its frame rate. `create_mpg`
/// receives the MPEG aspect code (`1`..`4`).
pub trait Backend {
    /// Write one Y4M frame using the selected norm and aspect.
    ///
    /// # Errors
    /// Propagates image conversion, cancellation, and output failures.
    fn write_y4m(
        &mut self,
        input: &Path,
        output: &Path,
        norm: &str,
        aspect: &str,
        callbacks: &mut dyn Callbacks,
    ) -> Result<(), String>;
    /// Create an MPEG menu video from a typed request.
    ///
    /// # Errors
    /// Propagates media encoding, cancellation, and output failures.
    fn create_mpg(
        &mut self,
        request: MpegRequest<'_>,
        callbacks: &mut dyn Callbacks,
    ) -> Result<(), String>;
    /// Multiplex subpictures into the menu video.
    ///
    /// # Errors
    /// Propagates XML, image, MPEG, cancellation, and output failures.
    fn subpictures(
        &mut self,
        xml: &Path,
        input: &Path,
        output: &Path,
        callbacks: &mut dyn Callbacks,
    ) -> Result<(), String>;
    /// `output` is the disc root; write `output/AUDIO_TS/AUDIO_TS.VOB`.
    ///
    /// # Errors
    /// Propagates navigation generation, cancellation, and output failures.
    fn navigation(
        &mut self,
        xml: &Path,
        output: &Path,
        callbacks: &mut dyn Callbacks,
    ) -> Result<(), String>;
}

#[derive(Clone, Debug, Default)]
pub struct Track {
    pub name: String,
}

#[derive(Clone, Debug)]
pub struct Options {
    pub enabled: bool,
    pub nmenus: usize,
    pub index_pages: usize,
    pub backgrounds: Vec<PathBuf>,
    pub blankscreen: Option<PathBuf>,
    pub screen_text: Option<String>,
    pub index_covers: Option<PathBuf>,
    pub font_name: String,
    pub font_name_jp: Option<String>,
    pub font_name_kr: Option<String>,
    pub font_size: u16,
    pub font_width: u16,
    pub norm: String,
    pub aspect: u8,
    pub duration: [u8; 3],
    pub looped: bool,
    /// SPU color indices in AMG order (Y/Cr/Cb). Generated masks allocate
    /// white text, black shadow, then red cursor; transparency is in SPU alpha.
    pub palette: [u32; 4],
    pub still_pics: Option<String>,
    pub top_menus: Vec<PathBuf>,
    pub top_vob: Option<PathBuf>,
    pub still_vob: Option<PathBuf>,
    pub background_mpgs: Vec<PathBuf>,
    pub soundtrack: Option<PathBuf>,
    pub navigation_xml: Option<PathBuf>,
    pub spu_xmls: Vec<PathBuf>,
    pub images: Vec<PathBuf>,
    pub highlights: Vec<PathBuf>,
    pub selects: Vec<PathBuf>,
    pub data_directory: Option<PathBuf>,
    pub binary_directory: Option<PathBuf>,
    pub image_cache: Option<Arc<dvda_image::cache::ImageCache>>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            enabled: false,
            nmenus: 0,
            index_pages: 0,
            backgrounds: Vec::new(),
            blankscreen: None,
            screen_text: None,
            index_covers: None,
            font_name: if cfg!(windows) {
                let font = PathBuf::from(
                    std::env::var_os("WINDIR").unwrap_or_else(|| "C:/Windows".into()),
                )
                .join("Fonts/arial.ttf");
                if font.is_file() {
                    font.to_string_lossy().replace('\\', "/")
                } else {
                    "Arial".into()
                }
            } else {
                // Android/Linux port: no GDI font-name resolution here, use a real font file.
                const CANDIDATES: [&str; 3] = [
                    "/system/fonts/NotoSansCJK-Regular.ttc",
                    "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
                    "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
                ];
                CANDIDATES
                    .iter()
                    .map(std::path::Path::new)
                    .find(|path| path.is_file())
                    .map_or_else(
                        || "Courier-Bold".into(),
                        |path| path.to_string_lossy().into_owned(),
                    )
            },
            font_name_jp: None,
            font_name_kr: None,
            font_size: 25,
            font_width: 6,
            norm: "pal".into(),
            aspect: 2,
            duration: [0; 3],
            looped: false,
            palette: [0x00eb_8080, 0x0010_8080, 0x0052_f05a, 0x0010_8080],
            still_pics: None,
            top_menus: Vec::new(),
            top_vob: None,
            still_vob: None,
            background_mpgs: Vec::new(),
            soundtrack: None,
            navigation_xml: None,
            spu_xmls: Vec::new(),
            images: Vec::new(),
            highlights: Vec::new(),
            selects: Vec::new(),
            data_directory: None,
            binary_directory: None,
            image_cache: None,
        }
    }
}

fn number(value: &str, name: &str, minimum: usize, maximum: usize) -> Result<usize, String> {
    let value = value
        .parse::<usize>()
        .map_err(|_| format!("Invalid --{name}"))?;
    if !(minimum..=maximum).contains(&value) {
        return Err(format!("--{name} must be in {minimum}..={maximum}"));
    }
    Ok(value)
}
fn paths(value: &str) -> Vec<PathBuf> {
    value
        .split(',')
        .filter(|part| !part.is_empty())
        .map(PathBuf::from)
        .collect()
}

impl Options {
    /// Parse a long option without consuming audio/ISO author options.
    /// Parse one supported menu option.
    ///
    /// # Errors
    /// Rejects invalid values, missing required values, and unsupported option syntax.
    #[expect(
        clippy::too_many_lines,
        reason = "Keep menu option validation and assignments together"
    )]
    pub fn parse_option(&mut self, name: &str, value: Option<&str>) -> Result<bool, String> {
        let name = name.trim_start_matches('-');
        let required = || value.ok_or_else(|| format!("--{name} requires a value"));
        match name {
            "topmenu" => {
                self.enabled = true;
                if let Some(value) = value {
                    self.top_menus = paths(value);
                }
            }
            "nmenus" => self.nmenus = number(required()?, name, 1, 255)?,
            "index-pages" => self.index_pages = number(required()?, name, 0, 254)?,
            "background" => {
                self.backgrounds = paths(required()?);
                self.enabled = true;
            }
            "background-mpg" => {
                self.background_mpgs = paths(required()?);
                self.enabled = true;
            }
            "blankscreen" => {
                self.blankscreen = Some(required()?.into());
                self.enabled = true;
            }
            "screentext" => {
                self.screen_text = Some(required()?.into());
                self.enabled = true;
            }
            "index-covers" => self.index_covers = Some(required()?.into()),
            "fontname" => {
                self.font_name = required()?.into();
                self.enabled = true;
            }
            "fontname-jp" => {
                self.font_name_jp = Some(required()?.into());
                self.enabled = true;
            }
            "fontname-kr" => {
                self.font_name_kr = Some(required()?.into());
                self.enabled = true;
            }
            "fontsize" => {
                self.font_size = u16::try_from(number(required()?, name, 7, 30)?)
                    .map_err(|_| "Validated menu option exceeds field width")?;
                self.enabled = true;
            }
            "fontwidth" => {
                self.font_width = u16::try_from(number(required()?, name, 1, 10)?)
                    .map_err(|_| "Validated menu option exceeds field width")?;
                self.enabled = true;
            }
            "font" => {
                let values: Vec<_> = required()?.split(',').collect();
                if values.len() != 3 {
                    return Err("--font requires name,size,width".into());
                }
                self.font_name = values[0].into();
                self.font_size = u16::try_from(number(values[1], "fontsize", 7, 30)?)
                    .map_err(|_| "Validated menu option exceeds field width")?;
                self.font_width = u16::try_from(number(values[2], "fontwidth", 1, 10)?)
                    .map_err(|_| "Validated menu option exceeds field width")?;
                self.enabled = true;
            }
            "norm" => {
                let norm = required()?.to_ascii_lowercase();
                if !matches!(norm.as_str(), "pal" | "secam" | "ntsc") {
                    return Err("--norm requires pal, secam or ntsc".into());
                }
                self.norm = norm;
            }
            "aspect" => {
                self.aspect = u8::try_from(number(required()?, name, 1, 4)?)
                    .map_err(|_| "Validated menu option exceeds field width")?;
            }
            "stillpics" => self.still_pics = Some(required()?.into()),
            "topvob" => {
                self.top_vob = Some(required()?.into());
                self.enabled = true;
            }
            "stillvob" => self.still_vob = Some(required()?.into()),
            "duration" => {
                let fields: Vec<_> = required()?.split(':').collect();
                if fields.len() != 3 {
                    return Err("--duration requires hh:mm:ss".into());
                }
                self.duration = [
                    u8::try_from(number(fields[0], name, 0, 99)?)
                        .map_err(|_| "Validated menu option exceeds field width")?,
                    u8::try_from(number(fields[1], name, 0, 59)?)
                        .map_err(|_| "Validated menu option exceeds field width")?,
                    u8::try_from(number(fields[2], name, 0, 59)?)
                        .map_err(|_| "Validated menu option exceeds field width")?,
                ];
            }
            "loop" => {
                self.looped = match value {
                    None | Some("1" | "yes" | "true") => true,
                    Some("0" | "no" | "false") => false,
                    _ => return Err("--loop requires 0 or 1".into()),
                }
            }
            "xml" => {
                self.navigation_xml = Some(required()?.into());
                self.enabled = true;
            }
            "spuxml" => {
                self.spu_xmls.push(required()?.into());
                self.enabled = true;
            }
            "image" => {
                self.images = paths(required()?);
                self.enabled = true;
            }
            "highlight" => {
                self.highlights = paths(required()?);
                self.enabled = true;
            }
            "select" => {
                self.selects = paths(required()?);
                self.enabled = true;
            }
            "soundtracks" => {
                let value = required()?;
                // The in-process media backend encodes one soundtrack for each
                // menu page; a single WAV is reused when fewer are specified.
                if value.contains(':') && !Path::new(value).is_file() {
                    return Err("--soundtracks requires a WAV path".into());
                }
                self.soundtrack = Some(value.into());
            }
            "topmenu-palette" => {
                let values = required()?
                    .split(':')
                    .map(|value| u32::from_str_radix(value.trim_start_matches("0x"), 16))
                    .collect::<Result<Vec<_>, _>>()
                    .map_err(|_| "Invalid --topmenu-palette")?;
                if !(3..=4).contains(&values.len())
                    || values.iter().any(|value| *value > 0x00ff_ffff)
                {
                    return Err("--topmenu-palette requires text:highlight:select[:background] YCrCb values".into());
                }
                self.palette[..values.len()].copy_from_slice(&values);
            }
            "datadir" => self.data_directory = Some(required()?.into()),
            "bindir" => self.binary_directory = Some(required()?.into()),
            _ => return Ok(false),
        }
        Ok(true)
    }

    #[must_use]
    pub fn height(&self) -> u16 {
        if self.norm == "ntsc" { 480 } else { 576 }
    }
    fn aspect_name(&self) -> &'static str {
        ["1:1", "4:3", "16:9", "2.21:1"][usize::from(self.aspect - 1)]
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    /// Both numbers are one-based, independent of menu page boundaries.
    Track {
        group: usize,
        track: usize,
    },
    Menu(usize),
}
#[derive(Clone, Debug)]
pub struct Button {
    pub label: String,
    pub target: Target,
    pub rectangle: [u16; 4],
    pub baseline: [u16; 2],
    pub thumbnail: bool,
}
#[derive(Clone, Debug)]
pub struct Page {
    pub title: String,
    pub subtitle: String,
    pub index: bool,
    pub height: u16,
    pub buttons: Vec<Button>,
}
#[derive(Clone, Debug)]
pub struct TopMenu {
    pub pages: Vec<Page>,
    pub page_sectors: Vec<u32>,
    pub top_vob_sectors: u32,
    pub video_attribute: u8,
    pub duration: [u8; 3],
    pub looped: bool,
    pub palette: [u32; 4],
}
#[derive(Clone, Debug)]
pub struct Still {
    pub picture_sectors: Vec<u32>,
    pub still_vob_sectors: u32,
    pub video_attribute: u8,
    /// Background, text, highlight, select (ASVS order).
    pub palette: [u32; 4],
}
#[derive(Clone, Debug, Default)]
pub struct Output {
    pub top_menu: Option<TopMenu>,
    pub still: Option<Still>,
    /// Group -> track -> pictures. Empty tracks keep the previous picture.
    pub track_pictures: Vec<Vec<Vec<atsi::StillPicture>>>,
}

fn even(value: u16) -> u16 {
    value & !1
}
fn y(row: usize, rows: usize, height: u16) -> u16 {
    let label_height =
        (i32::from(height) - 56 - 40 - i32::try_from(rows).expect("at most 30 menu rows") * 12)
            / i32::try_from(rows).expect("at most 30 menu rows");
    u16::try_from(
        (56 + i32::try_from(row).expect("at most 30 menu rows") * (label_height + 12)
            + label_height / 2)
            .max(0),
    )
    .expect("row center fits DVD height")
}
fn row_button(label: String, target: Target, row: usize, count: usize, height: u16) -> Button {
    let rows = count + 4;
    let delta = even((height - 60) / (u16::try_from(rows).expect("at most 30 menu rows") * 2));
    Button {
        label,
        target,
        rectangle: [
            33,
            even(y(row + 1, rows, height).saturating_sub(delta)),
            708,
            even(y(row + 2, rows, height).saturating_sub(delta)),
        ],
        baseline: [44, even(y(row + 1, rows, height))],
        thumbnail: false,
    }
}
fn scaled_y(value: u16, height: u16) -> u16 {
    even(
        u16::try_from(u32::from(value) * u32::from(height) / 576)
            .expect("scaled PAL coordinates fit DVD height"),
    )
}
fn index_rectangle(cell: usize, height: u16) -> [u16; 4] {
    let x0 = u16::try_from(cell % 4).expect("four index columns") * 180 + 5;
    let y0 = scaled_y(60, height)
        + u16::try_from(cell / 4).expect("12 index cells") * scaled_y(140, height)
        + 5;
    [x0, y0, x0 + 170, y0 + scaled_y(140, height) - 10]
}
fn index_arrow(label: &str, target: usize, next: bool, options: &Options) -> Button {
    let x0 = if next { 520 } else { 40 };
    let y0 = scaled_y(496, options.height());
    let y1 = scaled_y(552, options.height());
    let text_width = options.font_width
        * options.font_size
        * u16::try_from(label.len()).expect("fixed index-arrow labels fit u16")
        / 10;
    Button {
        label: label.into(),
        target: Target::Menu(target),
        rectangle: [x0, y0, x0 + 160, y1],
        baseline: [
            x0 + 160u16.saturating_sub(text_width) / 2,
            even((y0 + y1 + options.font_size) / 2),
        ],
        thumbnail: false,
    }
}
fn valid_xml(value: &str) -> Result<(), String> {
    if value.chars().all(
        |c| matches!(c as u32, 9 | 10 | 13 | 0x20..=0xd7ff | 0xe000..=0xfffd | 0x10000..=0x0010_ffff),
    ) {
        Ok(())
    } else {
        Err("Menu text or path contains an invalid XML character".into())
    }
}
fn xml(value: &str) -> Result<String, String> {
    valid_xml(value)?;
    Ok(value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;"))
}
fn path_text(path: &Path) -> Result<String, String> {
    let value = path.to_str().ok_or("Menu path is not Unicode")?;
    valid_xml(value)?;
    // MinGW's vendor filesystem helpers mix '/' with their root argument and
    // cannot use std::fs::canonicalize's extended Windows path syntax. Magick
    // also treats backslashes as escapes in font and annotation options.
    let value = if let Some(unc) = value.strip_prefix("\\\\?\\UNC\\") {
        format!("//{unc}")
    } else {
        value.strip_prefix("\\\\?\\").unwrap_or(value).to_owned()
    };
    Ok(value.replace('\\', "/"))
}
fn check(callbacks: &mut dyn Callbacks) -> Result<(), String> {
    if callbacks.cancelled() {
        Err("Authoring cancelled".into())
    } else {
        Ok(())
    }
}

/// Build all page targets and coordinates together so rendered masks and both
/// XML documents use precisely the same button ordering and rectangles.
///
/// # Errors
/// Rejects invalid group counts, menu geometry, page capacity, fonts, and inconsistent picture assignments.
#[expect(
    clippy::too_many_lines,
    reason = "Keep sequential menu pagination and layout rules together"
)]
pub fn plan(groups: &[Vec<Track>], options: &Options) -> Result<Vec<Page>, String> {
    if groups.is_empty() || groups.len() > 9 || groups.iter().any(Vec::is_empty) {
        return Err("Menus require 1..=9 nonempty audio groups".into());
    }
    if options.aspect == 0
        || options.aspect > 4
        || options.font_size < 7
        || options.font_size > 30
        || options.font_width == 0
        || options.font_width > 10
    {
        return Err("Invalid menu font or aspect settings".into());
    }
    let all_tracks: Vec<_> = groups
        .iter()
        .enumerate()
        .flat_map(|(group, tracks)| {
            tracks.iter().enumerate().map(move |(track, value)| {
                (
                    value,
                    Target::Track {
                        group: group + 1,
                        track: track + 1,
                    },
                )
            })
        })
        .collect();
    let mut title = String::from("Album");
    let mut segments = Vec::<(String, Vec<String>)>::new();
    if let Some(text) = &options.screen_text {
        valid_xml(text)?;
        if let Some((header, body)) = text.split_once('=') {
            if !header.is_empty() {
                title = header.into();
            }
            for segment in body.split(':') {
                let (subtitle, tracks) = segment.split_once('=').unwrap_or((segment, ""));
                segments.push((
                    subtitle.into(),
                    if tracks.is_empty() {
                        Vec::new()
                    } else {
                        tracks.split(',').map(str::to_owned).collect()
                    },
                ));
            }
        } else if !text.is_empty() {
            title.clone_from(text);
        }
    }
    if segments.is_empty()
        || segments
            .iter()
            .skip(options.index_pages)
            .map(|(_, tracks)| tracks.len())
            .sum::<usize>()
            != all_tracks.len()
    {
        if options.index_pages > 0 {
            return Err(
                "Index menu screen text must describe every album page and audio track".into(),
            );
        }
        segments.clear();
        let pages = if options.nmenus > 0 {
            options.nmenus
        } else {
            groups
                .iter()
                .map(|tracks| tracks.len().div_ceil(MAX_ROWS))
                .sum()
        };
        if pages == 0 || pages > all_tracks.len() || pages > 255 {
            return Err("Menu page count cannot represent the audio tracks".into());
        }
        if options.nmenus == 0 {
            for (group, tracks) in groups.iter().enumerate() {
                for chunk in tracks.chunks(MAX_ROWS) {
                    segments.push((
                        format!("GROUP {}", group + 1),
                        chunk
                            .iter()
                            .enumerate()
                            .map(|(index, track)| {
                                if track.name.is_empty() {
                                    format!("Track {}", index + 1)
                                } else {
                                    track.name.clone()
                                }
                            })
                            .collect(),
                    ));
                }
            }
        } else {
            let per_page = all_tracks.len().div_ceil(pages);
            for (page, chunk) in all_tracks.chunks(per_page).enumerate() {
                segments.push((
                    format!("Page {}", page + 1),
                    chunk.iter().map(|(track, _)| track.name.clone()).collect(),
                ));
            }
            // Balanced partitioning always gives exactly the requested pages.
            if segments.len() != pages {
                segments.clear();
                let mut at = 0;
                for page in 0..pages {
                    let count =
                        all_tracks.len() / pages + usize::from(page < all_tracks.len() % pages);
                    segments.push((
                        format!("Page {}", page + 1),
                        all_tracks[at..at + count]
                            .iter()
                            .map(|(track, _)| track.name.clone())
                            .collect(),
                    ));
                    at += count;
                }
            }
        }
    }
    let count = segments.len();
    if count == 0
        || count > 255
        || options.index_pages >= count
        || (options.nmenus > 0 && options.nmenus != count)
    {
        return Err("Screen text page count does not match --nmenus/--index-pages".into());
    }
    if options.index_pages > 0
        && options.index_pages != (count - options.index_pages).div_ceil(INDEX_CELLS)
    {
        return Err("Index page count must fit all album pages in 12-cell grids".into());
    }
    let mut pages = Vec::with_capacity(count);
    let mut audio_track = 0;
    for (page, (subtitle, labels)) in segments.into_iter().enumerate() {
        let index = page < options.index_pages;
        let max_rows = if index {
            INDEX_CELLS
        } else {
            MAX_ROWS - usize::from(options.index_pages > 0)
        };
        if labels.is_empty() || labels.len() > max_rows {
            return Err(format!(
                "Menu page {} requires 1..={max_rows} entries",
                page + 1
            ));
        }
        let rows = labels.len();
        let mut buttons = Vec::new();
        for (row, label) in labels.into_iter().enumerate() {
            valid_xml(&label)?;
            if index {
                let target = options.index_pages + page * INDEX_CELLS + row + 1;
                if target > count {
                    return Err("Index cell has no corresponding album page".into());
                }
                let rectangle = index_rectangle(row, options.height());
                buttons.push(Button {
                    label,
                    target: Target::Menu(target),
                    rectangle,
                    baseline: [0; 2],
                    thumbnail: true,
                });
            } else {
                let (track, target) = &all_tracks[audio_track];
                let label = if label.is_empty() {
                    track.name.clone()
                } else {
                    label
                };
                buttons.push(row_button(
                    label,
                    target.clone(),
                    row,
                    rows,
                    options.height(),
                ));
                audio_track += 1;
            }
        }
        let next = if index {
            page + 1 < options.index_pages
        } else {
            page + 1 < count
        };
        let previous = if index {
            page > 0
        } else {
            page > options.index_pages
        };
        if next || previous {
            let label = if next { "Next" } else { "Previous" };
            let target = if next { page + 2 } else { page };
            buttons.push(if index {
                index_arrow(label, target, next, options)
            } else {
                row_button(
                    label.into(),
                    Target::Menu(target),
                    rows,
                    rows,
                    options.height(),
                )
            });
        }
        if next && previous {
            buttons.push(if index {
                index_arrow("Previous", page, false, options)
            } else {
                row_button(
                    "Previous".into(),
                    Target::Menu(page),
                    rows + 1,
                    rows,
                    options.height(),
                )
            });
        }
        if !index && options.index_pages > 0 {
            buttons.push(row_button(
                "Menu".into(),
                Target::Menu(1),
                rows + 2,
                rows,
                options.height(),
            ));
        }
        if buttons.len() > 36
            || buttons.iter().any(|button| {
                let [x0, y0, x1, y1] = button.rectangle;
                x0 >= x1 || y0 >= y1 || x1 >= WIDTH || y1 >= options.height()
            })
        {
            return Err(format!(
                "Menu page {} has invalid button coordinates",
                page + 1
            ));
        }
        pages.push(Page {
            title: title.clone(),
            subtitle,
            index,
            height: options.height(),
            buttons,
        });
    }
    if audio_track != all_tracks.len() {
        return Err("Not all audio tracks have menu buttons".into());
    }
    Ok(pages)
}

/// Generate subpicture XML from the planned menu buttons.
///
/// # Errors
/// Rejects invalid XML characters, unsupported paths, and inconsistent button data.
pub fn subpicture_xml(
    page: &Page,
    image: &Path,
    highlight: &Path,
    select: &Path,
) -> Result<String, String> {
    let mut document = format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<subpictures format=\"{}\">\n  <stream>\n    <spu highlight=\"{}\" force=\"yes\" start=\"00:00:00.00\" select=\"{}\" image=\"{}\">\n",
        if page.height == 480 { "NTSC" } else { "PAL" },
        xml(&path_text(highlight)?)?,
        xml(&path_text(select)?)?,
        xml(&path_text(image)?)?
    );
    for (index, button) in page.buttons.iter().enumerate() {
        let [x0, y0, x1, y1] = button.rectangle;
        writeln!(
            document,
            "      <button x0=\"{x0}\" y0=\"{y0}\" x1=\"{x1}\" name=\"button{:02}\" y1=\"{y1}\"/>",
            index + 1
        )
        .unwrap();
    }
    document.push_str("    </spu>\n  </stream>\n</subpictures>\n");
    Ok(document)
}
/// Generate navigation XML from the planned menu pages.
///
/// # Errors
/// Rejects invalid XML characters, unsupported paths, and inconsistent page links.
pub fn navigation_xml(
    pages: &[Page],
    menus: &[PathBuf],
    options: &Options,
) -> Result<String, String> {
    if pages.len() != menus.len() {
        return Err("Menu XML pages and streams differ in length".into());
    }
    let mut document = format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<dvdauthor jumppad=\"1\">\n <amgm>\n  <menus>\n   <video format=\"{}\" />\n   <audio format=\"mp2\" lang=\"en\" />\n",
        if options.norm == "ntsc" {
            "ntsc"
        } else {
            "pal"
        }
    );
    for (page, menu) in pages.iter().zip(menus) {
        document.push_str("   <pgc>\n");
        for (index, button) in page.buttons.iter().enumerate() {
            let command = match button.target {
                Target::Track { group, track } => format!("jump group {group} track {track};"),
                Target::Menu(menu) => format!("jump menu {menu};"),
            };
            writeln!(
                document,
                "    <button name=\"button{:02}\">{command}</button>",
                index + 1
            )
            .unwrap();
        }
        writeln!(
            document,
            "    <vob pause=\"inf\" file=\"{}\"/>\n   </pgc>",
            xml(&path_text(menu)?)?
        )
        .unwrap();
    }
    document.push_str("  </menus>\n </amgm>\n</dvdauthor>\n");
    Ok(document)
}

fn font_for<'a>(text: &str, options: &'a Options) -> &'a str {
    if text
        .chars()
        .any(|c| matches!(c as u32, 0xac00..=0xd7a3 | 0x1100..=0x11ff))
        && let Some(font) = &options.font_name_kr
    {
        return font;
    }
    if text.chars().any(|c| matches!(c as u32, 0x3040..=0x30ff))
        && let Some(font) = &options.font_name_jp
    {
        return font;
    }
    &options.font_name
}
fn shape_label(
    text: &str,
    size: u16,
    options: &Options,
    fonts: &mut dvda_image::fonts::FontCache,
) -> Result<Option<dvda_image::text::TextMask>, String> {
    if text.is_empty() {
        return Ok(None);
    }
    let runtime = options
        .binary_directory
        .as_deref()
        .or(options.data_directory.as_deref())
        .unwrap_or_else(|| Path::new("."));
    let location =
        dvda_image::fonts::resolve(font_for(text, options), runtime).map_err(|e| e.to_string())?;
    let data = fonts.load(&location).map_err(|e| e.to_string())?;
    let mask =
        dvda_image::text::shape_masks(&data, location.face_index, text, f32::from(size), false)
            .map_err(|e| e.to_string())?;
    Ok(Some(mask))
}
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "Caption sizing intentionally truncates fractional font size before clamping to the historical 9..maximum range"
)]
fn caption_size(label: &str, options: &Options) -> u16 {
    let units: f32 = label
        .chars()
        .map(|c| if (c as u32) >= 0x2e80 { 1.0 } else { 0.55 })
        .sum();
    let maximum = (17 * options.height() / 576).max(9);
    (if units > 0.0 {
        (170.0 / units) as u16
    } else {
        maximum
    })
    .clamp(9, maximum)
}

#[expect(
    clippy::too_many_arguments,
    clippy::too_many_lines,
    reason = "Keep ordered index background drawing arguments together"
)]
#[expect(
    clippy::cast_possible_truncation,
    reason = "Centered text mask coordinates intentionally round to signed pixel positions, including negative overhang"
)]
fn make_index_background(
    page: &Page,
    rank: usize,
    covers: &[PathBuf],
    output: &Path,
    options: &Options,
    callbacks: &mut dyn Callbacks,
    cache: &dvda_image::cache::ImageCache,
    fonts: &mut dvda_image::fonts::FontCache,
) -> Result<(), String> {
    use dvda_image::{
        codec,
        geometry::{Dimensions, ResizeMode},
        raster::Raster,
    };
    let height = options.height();
    check(callbacks)?;
    let mut image = Raster::diagonal_gradient(
        Dimensions::new(720, u32::from(height)).map_err(|e| e.to_string())?,
        [62, 107, 138],
        [34, 22, 48],
    )
    .map_err(|e| e.to_string())?;
    for col in 1..4 {
        image.fill_rectangle(
            [col * 180, 0, col * 180, i32::from(height) - 1],
            [255, 255, 255, 36],
        );
    }
    for row in 0..=3 {
        let at = i32::from(scaled_y(60, height) + row * scaled_y(140, height));
        image.fill_rectangle([0, at, 719, at], [255, 255, 255, 36]);
    }
    image.multiply_radial([255; 3], [128, 144, 160]);
    let thumb = scaled_y(100, height).max(50);
    let label_height = scaled_y(28, height).max(20);
    for (cell, button) in page
        .buttons
        .iter()
        .filter(|button| button.thumbnail)
        .enumerate()
    {
        check(callbacks)?;
        let [x0, y0, _, _] = button.rectangle;
        let tx = x0 + (170 - thumb) / 2;
        if let Some(cover) = covers.get(rank * INDEX_CELLS + cell) {
            let size =
                Dimensions::new(u32::from(thumb), u32::from(thumb)).map_err(|e| e.to_string())?;
            let cover = cache
                .resized(cover, size, ResizeMode::Fill, true)
                .map_err(|e| e.to_string())?;
            image.composite(&cover, i32::from(tx), i32::from(y0));
        }
        if !button.label.is_empty() {
            let runtime = options
                .binary_directory
                .as_deref()
                .or(options.data_directory.as_deref())
                .unwrap_or_else(|| Path::new("."));
            let location = dvda_image::fonts::resolve(font_for(&button.label, options), runtime)
                .map_err(|e| e.to_string())?;
            let data = fonts.load(&location).map_err(|e| e.to_string())?;
            let size = caption_size(&button.label, options);
            let lines = dvda_image::text::wrap_lines(
                &data,
                location.face_index,
                &button.label,
                f32::from(size),
                170.0,
            )
            .map_err(|e| e.to_string())?;
            let line_height = size + 2;
            let visible_lines = usize::from(label_height).div_ceil(usize::from(line_height));
            let line_height = i32::from(line_height);
            let masks = lines
                .iter()
                .take(visible_lines)
                .map(|line| {
                    dvda_image::text::shape_masks(
                        &data,
                        location.face_index,
                        line,
                        f32::from(size),
                        false,
                    )
                })
                .collect::<Result<Vec<_>, _>>()
                .map_err(|e| e.to_string())?;
            let mut caption = Raster::solid(
                Dimensions::new(170, u32::from(label_height)).map_err(|e| e.to_string())?,
                [0; 4],
            )
            .map_err(|e| e.to_string())?;
            let baseline = (i32::from(label_height)
                - i32::try_from(masks.len()).expect("caption masks limited by DVD label height")
                    * line_height)
                / 2
                + i32::from(size);
            for (color, dx, dy) in [([0, 0, 0, 255], 2, 4), ([255; 4], 0, 2)] {
                for (line, mask) in masks.iter().enumerate() {
                    caption
                        .draw_text_mask(
                            mask,
                            ((170.0 - mask.advance) / 2.0).round() as i32,
                            baseline
                                + i32::try_from(line)
                                    .expect("caption masks limited by DVD label height")
                                    * line_height,
                            color,
                        )
                        .map_err(|e| e.to_string())?;
                }
                image.composite(&caption, i32::from(x0) + dx, i32::from(y0 + thumb) + dy);
            }
        }
        let [x, y, end_x, end_y] = [
            i32::from(tx),
            i32::from(y0),
            i32::from(tx + thumb - 1),
            i32::from(y0 + thumb - 1),
        ];
        for bounds in [
            [x - 1, y - 1, end_x, y],
            [x - 1, end_y - 1, end_x, end_y],
            [x - 1, y, x, end_y],
            [end_x - 1, y, end_x, end_y],
        ] {
            image.fill_rectangle(bounds, [42, 42, 42, 255]);
        }
    }
    check(callbacks)?;
    let mut writer = std::io::BufWriter::new(File::create(output).map_err(|e| e.to_string())?);
    let result = (|| -> Result<(), String> {
        codec::write_jpeg(&image, &mut writer, 92, [0; 3]).map_err(|e| e.to_string())?;
        writer.flush().map_err(|e| e.to_string())?;
        check(callbacks)
    })();
    drop(writer);
    if result.is_err() {
        let _ = fs::remove_file(output);
    }
    result
}

/// Draw the image and highlight layers from one decoded blank frame.
///
/// The source raster is consumed so callers that own a fresh decode avoid a
/// copy, while callers reusing a cached frame pass a clone.
///
/// # Errors
/// Propagates font resolution, text shaping, drawing, and cancellation failures.
fn draw_masks(
    source: dvda_image::raster::Raster,
    page: &Page,
    options: &Options,
    callbacks: &mut dyn Callbacks,
    fonts: &mut dvda_image::fonts::FontCache,
) -> Result<(dvda_image::raster::Raster, dvda_image::raster::Raster), String> {
    let mut base = source;
    let mut label = |raster: &mut dvda_image::raster::Raster,
                     text: &str,
                     position: [u16; 2],
                     size|
     -> Result<(), String> {
        check(callbacks)?;
        if let Some(mask) = shape_label(text, size, options, fonts)? {
            raster
                .draw_text_mask(
                    &mask,
                    i32::from(position[0] + 2),
                    i32::from(position[1] + 2),
                    [0, 0, 0, 255],
                )
                .map_err(|e| e.to_string())?;
            raster
                .draw_text_mask(
                    &mask,
                    i32::from(position[0]),
                    i32::from(position[1]),
                    [255; 4],
                )
                .map_err(|e| e.to_string())?;
        }
        Ok(())
    };
    label(&mut base, &page.title, [44, 48], 25)?;
    if !page.index {
        let rows = page
            .buttons
            .iter()
            .filter(|button| matches!(button.target, Target::Track { .. }))
            .count();
        label(
            &mut base,
            &page.subtitle,
            [44, even(y(0, rows + 4, options.height()))],
            options.font_size * 4 / 5,
        )?;
    }
    for button in &page.buttons {
        if !button.thumbnail {
            let size = options.font_size.min(
                button.rectangle[3]
                    .saturating_sub(button.rectangle[1])
                    .saturating_sub(3)
                    .max(7),
            );
            label(&mut base, &button.label, button.baseline, size)?;
        }
    }
    let mut highlighted = base.clone();
    for button in &page.buttons {
        check(callbacks)?;
        if button.thumbnail {
            let [x0, y0, x1, y1] = button.rectangle.map(i32::from);
            for bounds in [
                [x0 - 3, y0 - 3, x1 + 3, y0 + 2],
                [x0 - 3, y1 - 2, x1 + 3, y1 + 3],
                [x0 - 3, y0 + 3, x0 + 2, y1 - 3],
                [x1 - 2, y0 + 3, x1 + 3, y1 - 3],
            ] {
                highlighted.fill_rectangle(bounds, [255, 0, 0, 255]);
            }
        } else {
            let [x, baseline] = button.baseline;
            let size = options.font_size.min(
                button.rectangle[3]
                    .saturating_sub(button.rectangle[1])
                    .saturating_sub(3)
                    .max(7),
            );
            let ax = i32::from(x.saturating_sub(11));
            let ay = i32::from(baseline.saturating_sub(size / 2));
            highlighted.fill_triangle(
                [[ax + 7, ay], [ax, (ay - 6).max(0)], [ax, ay + 6]],
                [255, 0, 0, 255],
            );
        }
    }
    Ok((base, highlighted))
}

/// Render the image, highlight and select masks for one menu page.
///
/// The blank frame is decoded through the caller's shared cache; only a private
/// raster clone is drawn into. Image and select content are identical, so the
/// select layer is produced by copying the encoded image instead of encoding the
/// same raster again.
///
/// # Errors
/// Propagates blank decoding, cache, mask drawing, encoding, copying, and
/// cancellation failures.
fn make_masks(
    page: &Page,
    blank: &Path,
    layers: [&Path; 3],
    options: &Options,
    callbacks: &mut dyn Callbacks,
    cache: &dvda_image::cache::ImageCache,
    fonts: &mut dvda_image::fonts::FontCache,
) -> Result<(), String> {
    let [image, highlight, select] = layers;
    check(callbacks)?;
    let source = cache.decode(blank).map_err(|e| e.to_string())?;
    let (base, highlighted) = draw_masks(source.as_ref().clone(), page, options, callbacks, fonts)?;
    for (raster, path) in [(&base, image), (&highlighted, highlight)] {
        check(callbacks)?;
        let mut created = false;
        let result = (|| -> Result<(), String> {
            let mut writer =
                std::io::BufWriter::new(File::create(path).map_err(|e| e.to_string())?);
            created = true;
            dvda_image::codec::write_png(raster, &mut writer).map_err(|e| e.to_string())?;
            writer.flush().map_err(|e| e.to_string())?;
            check(callbacks)
        })();
        if result.is_err() && created {
            let _ = fs::remove_file(path);
        }
        result?;
    }
    check(callbacks)?;
    let result = (|| -> Result<(), String> {
        fs::copy(image, select).map_err(|e| e.to_string())?;
        check(callbacks)
    })();
    if result.is_err() {
        let _ = fs::remove_file(select);
    }
    result
}

fn prepare_picture_cached(
    input: Option<&Path>,
    output: &Path,
    height: u16,
    transparent: bool,
    callbacks: &mut dyn Callbacks,
    cache: &dvda_image::cache::ImageCache,
) -> Result<(), String> {
    use dvda_image::{
        codec,
        geometry::{Dimensions, ResizeMode},
        raster::Raster,
    };
    use std::io::BufWriter;
    let mut created = false;
    let result = (|| -> Result<(), String> {
        check(callbacks)?;
        let size = Dimensions::new(720, u32::from(height)).map_err(|e| e.to_string())?;
        let image = if let Some(input) = input {
            let image = cache
                .resized(input, size, ResizeMode::Exact, false)
                .map_err(|e| e.to_string())?;
            check(callbacks)?;
            image
        } else {
            Arc::new(
                Raster::solid(size, [0, 0, 0, if transparent { 0 } else { 255 }])
                    .map_err(|e| e.to_string())?,
            )
        };
        check(callbacks)?;
        let mut writer = BufWriter::new(File::create(output).map_err(|e| e.to_string())?);
        created = true;
        if transparent {
            codec::write_png(&image, &mut writer)
        } else {
            codec::write_jpeg(&image, &mut writer, 92, [0; 3])
        }
        .map_err(|e| e.to_string())?;
        writer.flush().map_err(|e| e.to_string())?;
        check(callbacks)
    })();
    if result.is_err() && created {
        let _ = fs::remove_file(output);
    }
    result
}

fn choose(paths: &[PathBuf], rank: usize) -> Option<&Path> {
    paths
        .get(rank)
        .or_else(|| paths.last())
        .map(PathBuf::as_path)
}
struct PicturePaths<'a> {
    input: &'a Path,
    y4m: &'a Path,
    output: &'a Path,
    wav: &'a Path,
}

fn encode_picture(
    paths: &PicturePaths<'_>,
    still: bool,
    options: &Options,
    backend: &mut dyn Backend,
    callbacks: &mut dyn Callbacks,
) -> Result<(), String> {
    let PicturePaths {
        input,
        y4m,
        output,
        wav,
    } = paths;
    check(callbacks)?;
    backend.write_y4m(input, y4m, &options.norm, options.aspect_name(), callbacks)?;
    check(callbacks)?;
    let result = backend.create_mpg(
        MpegRequest {
            y4m,
            wav,
            output,
            norm: &options.norm,
            aspect: &options.aspect.to_string(),
            still,
        },
        callbacks,
    );
    let _ = fs::remove_file(y4m);
    result?;
    check(callbacks)
}
fn sector_count(path: &Path) -> Result<u32, String> {
    let bytes = fs::metadata(path)
        .map_err(|error| format!("{}: {error}", path.display()))?
        .len();
    if bytes == 0 || !bytes.is_multiple_of(SECTOR) {
        return Err(format!(
            "{} is not a complete 2048-byte-sector VOB",
            path.display()
        ));
    }
    u32::try_from(bytes / SECTOR).map_err(|_| "VOB sector count overflow".into())
}
fn silence(output: &Path, duration: [u8; 3], callbacks: &mut dyn Callbacks) -> Result<(), String> {
    let seconds =
        (u64::from(duration[0]) * 3600 + u64::from(duration[1]) * 60 + u64::from(duration[2]))
            .max(1);
    let bytes = seconds
        .checked_mul(48_000 * 4)
        .filter(|bytes| *bytes <= u64::from(u32::MAX) - 36)
        .and_then(|bytes| u32::try_from(bytes).ok())
        .ok_or("Menu soundtrack duration exceeds WAV capacity")?;
    let mut file = File::create(output).map_err(|error| error.to_string())?;
    file.write_all(b"RIFF")
        .and_then(|()| file.write_all(&(36 + bytes).to_le_bytes()))
        .and_then(|()| file.write_all(b"WAVEfmt \x10\0\0\0\x01\0\x02\0"))
        .and_then(|()| file.write_all(&48_000u32.to_le_bytes()))
        .and_then(|()| file.write_all(&192_000u32.to_le_bytes()))
        .and_then(|()| file.write_all(b"\x04\0\x10\0data"))
        .and_then(|()| file.write_all(&bytes.to_le_bytes()))
        .map_err(|error| error.to_string())?;
    let zeroes = vec![0; 64 * 1024];
    let mut remaining = bytes as usize;
    while remaining > 0 {
        check(callbacks)?;
        let count = remaining.min(zeroes.len());
        file.write_all(&zeroes[..count])
            .map_err(|error| error.to_string())?;
        remaining -= count;
    }
    Ok(())
}

/// Inspects the generated stream for its video attribute, falling back to `norm`
/// when no sequence header is found in the first 64 KiB.
///
/// # Errors
/// Returns an error if opening or reading the stream fails.
pub fn video_attribute(path: &Path, norm: &str) -> Result<u8, String> {
    let mut bytes = Vec::new();
    File::open(path)
        .map_err(|error| error.to_string())?
        .take(65_536)
        .read_to_end(&mut bytes)
        .map_err(|error| error.to_string())?;
    for position in 0..bytes.len().saturating_sub(11) {
        if bytes[position..position + 4] != [0, 0, 1, 0xb3] {
            continue;
        }
        let data = &bytes[position + 4..];
        let height = (u16::from(data[1] & 15) << 8) | u16::from(data[2]);
        let ntsc = match height {
            480 | 240 => true,
            576 | 288 => false,
            _ => !matches!(data[3] & 15, 3 | 6),
        };
        return Ok(if ntsc { 0x43 } else { 0x53 });
    }
    Ok(if norm == "ntsc" { 0x43 } else { 0x53 })
}

/// Match the C author's three still-stream repairs, before measuring sectors.
/// All edits preserve byte count except moving a trailing program-end code
/// into its own sector. Backends already producing that form remain unchanged.
///
/// # Errors
/// Rejects unaligned or malformed still streams and propagates file read/write failures.
pub fn repair_still(path: &Path) -> Result<(), String> {
    let mut file = OpenOptions::new()
        .read(true)
        .write(true)
        .open(path)
        .map_err(|error| error.to_string())?;
    let size = file.metadata().map_err(|error| error.to_string())?.len();
    if size < SECTOR || !size.is_multiple_of(SECTOR) {
        return Err("Still VOB is not sector aligned".into());
    }
    file.seek(SeekFrom::End(-4))
        .map_err(|error| error.to_string())?;
    let mut tail = [0; 4];
    file.read_exact(&mut tail)
        .map_err(|error| error.to_string())?;
    if tail == [0, 0, 1, 0xb9] {
        file.seek(SeekFrom::End(-4))
            .and_then(|_| file.write_all(&[255; 4]))
            .map_err(|error| error.to_string())?;
        let mut sector = [255; 2048];
        sector[..4].copy_from_slice(&tail);
        file.seek(SeekFrom::End(0))
            .and_then(|_| file.write_all(&sector))
            .map_err(|error| error.to_string())?;
    }
    file.seek(SeekFrom::Start(0))
        .map_err(|error| error.to_string())?;
    let mut nav = [0; 2048];
    file.read_exact(&mut nav)
        .map_err(|error| error.to_string())?;
    if nav[0x400..0x404] == [0, 0, 1, 0xbf] {
        nav[14..20].copy_from_slice(&[0, 0, 1, 0xbb, 0, 15]);
        nav[20..35].copy_from_slice(&[
            0x80, 0xc4, 0xe1, 0, 0x61, 0x7f, 0xb9, 0xe0, 0xe8, 0xbd, 0xe0, 0x34, 0xbf, 0xe0, 1,
        ]);
        nav[35..41].copy_from_slice(&[0, 0, 1, 0xbf, 2, 0xe9]);
        nav[41..786].fill(0);
        nav[41] = 2;
        nav[46] = 0x8c;
        nav[47] = 0xa0;
        nav[48..56].fill(255);
        nav[786..792].copy_from_slice(&[0, 0, 1, 0xbe, 4, 0xe8]);
        nav[792..].fill(255);
        file.seek(SeekFrom::Start(0))
            .and_then(|_| file.write_all(&nav))
            .map_err(|error| error.to_string())?;
    }
    file.seek(SeekFrom::Start(0))
        .map_err(|error| error.to_string())?;
    let mut bytes = Vec::new();
    (&mut file)
        .take(65_536)
        .read_to_end(&mut bytes)
        .map_err(|error| error.to_string())?;
    let mut sequence = None;
    let mut picture = None;
    for at in 0..bytes.len().saturating_sub(10) {
        if bytes[at..at + 4] != [0, 0, 1, 0xb5] {
            continue;
        }
        match bytes[at + 4] >> 4 {
            1 if sequence.is_none() => sequence = Some(at),
            8 if picture.is_none() => picture = Some(at),
            _ => (),
        }
        if sequence.is_some() && picture.is_some() {
            break;
        }
    }
    if let (Some(sequence), Some(picture)) = (sequence, picture)
        && (bytes[picture + 6] >> 6) & 3 == 3
        && bytes[picture + 7] & 0x40 != 0
        && bytes[picture + 8] & 0x80 != 0
        && bytes[sequence + 5] & 8 == 0
    {
        file.seek(SeekFrom::Start((sequence + 5) as u64))
            .and_then(|_| file.write_all(&[bytes[sequence + 5] | 8]))
            .map_err(|error| error.to_string())?;
    }
    Ok(())
}

fn picture_paths(
    groups: &[Vec<Track>],
    options: &Options,
) -> Result<Vec<Vec<Vec<PathBuf>>>, String> {
    let count: usize = groups.iter().map(Vec::len).sum();
    let mut flat = vec![Vec::new(); count];
    if let Some(value) = &options.still_pics {
        if Path::new(value).is_dir() {
            let mut names = fs::read_dir(value)
                .map_err(|error| error.to_string())?
                .map(|entry| {
                    let entry = entry.map_err(|error| error.to_string())?;
                    let kind = entry.file_type().map_err(|error| error.to_string())?;
                    if !kind.is_file() {
                        return Err(
                            "Still-picture directory must contain regular image files only".into(),
                        );
                    }
                    Ok(entry.path())
                })
                .collect::<Result<Vec<_>, String>>()?;
            names.sort();
            if names.len() != count {
                return Err(
                    "Still-picture directory must contain one image per audio track".into(),
                );
            }
            for (track, path) in flat.iter_mut().zip(names) {
                track.push(path);
            }
        } else {
            let entries: Vec<_> = value.split(';').collect();
            if entries.len() != count {
                return Err(format!(
                    "--stillpics describes {} tracks; audio has {count}",
                    entries.len()
                ));
            }
            for (pictures, entry) in flat.iter_mut().zip(entries) {
                *pictures = entry
                    .split(',')
                    .filter(|value| !value.is_empty())
                    .map(PathBuf::from)
                    .collect();
                if pictures.len() > 99 {
                    return Err("A track supports at most 99 still pictures".into());
                }
            }
        }
    }
    let mut flat = flat.into_iter();
    Ok(groups
        .iter()
        .map(|tracks| tracks.iter().map(|_| flat.next().unwrap()).collect())
        .collect())
}
fn concatenate(
    paths: &[PathBuf],
    output: &Path,
    callbacks: &mut dyn Callbacks,
) -> Result<(), String> {
    let mut file = File::create(output).map_err(|error| error.to_string())?;
    let mut buffer = vec![0; 64 * 1024];
    for path in paths {
        let mut input = File::open(path).map_err(|error| error.to_string())?;
        loop {
            check(callbacks)?;
            let count = input.read(&mut buffer).map_err(|error| error.to_string())?;
            if count == 0 {
                break;
            }
            file.write_all(&buffer[..count])
                .map_err(|error| error.to_string())?;
        }
    }
    file.flush().map_err(|error| error.to_string())
}

/// Produce `AUDIO_TS.VOB` / `AUDIO_SV.VOB` plus metadata for AMG, ASVS and ATSI.
///
/// # Errors
/// Propagates menu planning, image/media backend, cancellation, and output transaction failures.
#[expect(
    clippy::too_many_lines,
    reason = "Keep sequential menu backend authoring and sector accounting together"
)]
pub fn author(
    audio_ts: &Path,
    temporary: &Path,
    groups: &[Vec<Track>],
    options: &Options,
    backend: &mut dyn Backend,
    callbacks: &mut dyn Callbacks,
) -> Result<Output, String> {
    check(callbacks)?;
    let image_cache = options.image_cache.clone().unwrap_or_default();
    let pictures = picture_paths(groups, options)?;
    let picture_count = pictures.iter().flatten().map(Vec::len).sum::<usize>();
    let mut menu_count = 0usize;
    let mut result = Output {
        track_pictures: pictures
            .iter()
            .map(|group| {
                group
                    .iter()
                    .map(|pictures| {
                        pictures
                            .iter()
                            .map(|_| atsi::StillPicture::default())
                            .collect()
                    })
                    .collect()
            })
            .collect(),
        ..Output::default()
    };
    if !options.enabled
        && pictures.iter().flatten().all(Vec::is_empty)
        && options.still_vob.is_none()
    {
        return Ok(result);
    }
    fs::create_dir_all(audio_ts).map_err(|error| error.to_string())?;
    fs::create_dir_all(temporary).map_err(|error| error.to_string())?;
    let temporary = PathBuf::from(path_text(
        &temporary
            .canonicalize()
            .map_err(|error| error.to_string())?,
    )?);
    let audio_ts = PathBuf::from(path_text(
        &audio_ts.canonicalize().map_err(|error| error.to_string())?,
    )?);
    let wav = if let Some(path) = &options.soundtrack {
        path.clone()
    } else {
        let path = temporary.join("menu-silence.wav");
        silence(&path, options.duration, callbacks)?;
        path
    };
    if options.enabled {
        let pages = plan(groups, options)?;
        callbacks.emit(
            1,
            &format!("[menu] Authoring {} menu page(s)\n", pages.len()),
        );
        let blank = temporary.join("menu-blank.png");
        prepare_picture_cached(
            options.blankscreen.as_deref(),
            &blank,
            options.height(),
            true,
            callbacks,
            &image_cache,
        )?;
        let covers = if let Some(path) = &options.index_covers {
            fs::read_to_string(path)
                .map_err(|error| format!("Index cover list {}: {error}", path.display()))?
                .lines()
                .filter(|line| !line.is_empty())
                .map(PathBuf::from)
                .collect::<Vec<_>>()
        } else {
            Vec::new()
        };
        menu_count = pages.len();
        let mut menus = Vec::new();
        let mut page_sectors = Vec::new();
        let mut background_mpgs = HashMap::<Vec<u8>, PathBuf>::new();
        let mut fonts = dvda_image::fonts::FontCache::default();
        for (rank, page) in pages.iter().enumerate() {
            check(callbacks)?;
            let menu = if let Some(path) = choose(&options.top_menus, rank) {
                path.to_path_buf()
            } else {
                let background = if let Some(path) = choose(&options.background_mpgs, rank) {
                    path.to_path_buf()
                } else {
                    let picture = temporary.join(format!("menu-background-{rank}.jpg"));
                    if page.index {
                        make_index_background(
                            page,
                            rank,
                            &covers,
                            &picture,
                            options,
                            callbacks,
                            &image_cache,
                            &mut fonts,
                        )?;
                    } else {
                        let content_rank =
                            if options.backgrounds.len() == pages.len() - options.index_pages {
                                rank - options.index_pages
                            } else {
                                rank
                            };
                        prepare_picture_cached(
                            choose(&options.backgrounds, content_rank),
                            &picture,
                            options.height(),
                            false,
                            callbacks,
                            &image_cache,
                        )?;
                    }
                    let picture_bytes = fs::read(&picture).map_err(|error| error.to_string())?;
                    if let Some(cached) = background_mpgs.get(&picture_bytes) {
                        let _ = fs::remove_file(&picture);
                        cached.clone()
                    } else {
                        let path = temporary.join(format!("menu-background-{rank}.mpg"));
                        encode_picture(
                            &PicturePaths {
                                input: &picture,
                                y4m: &temporary.join(format!("menu-{rank}.y4m")),
                                output: &path,
                                wav: &wav,
                            },
                            false,
                            options,
                            backend,
                            callbacks,
                        )?;
                        background_mpgs.insert(picture_bytes, path.clone());
                        path
                    }
                };
                let image = temporary.join(format!("impic{rank}.png"));
                let highlight = temporary.join(format!("hlpic{rank}.png"));
                let select = temporary.join(format!("selpic{rank}.png"));
                make_masks(
                    page,
                    &blank,
                    [&image, &highlight, &select],
                    options,
                    callbacks,
                    &image_cache,
                    &mut fonts,
                )?;
                for (paths, target) in [
                    (&options.images, &image),
                    (&options.highlights, &highlight),
                    (&options.selects, &select),
                ] {
                    if let Some(input) = choose(paths, rank) {
                        fs::copy(input, target).map_err(|error| error.to_string())?;
                    }
                }
                let spu = if let Some(path) = choose(&options.spu_xmls, rank) {
                    path.to_path_buf()
                } else {
                    let path = temporary.join(format!("spu_xmltemp_{rank}.xml"));
                    fs::write(&path, subpicture_xml(page, &image, &highlight, &select)?)
                        .map_err(|error| error.to_string())?;
                    path
                };
                let path = temporary.join(format!("menu-top-{rank}.vob"));
                backend.subpictures(&spu, &background, &path, callbacks)?;
                check(callbacks)?;
                path
            };
            page_sectors.push(sector_count(&menu)?);
            menus.push(menu);
            callbacks.progress((rank + 1) as u64, (menu_count + picture_count) as u64);
        }
        let output = audio_ts.join("AUDIO_TS.VOB");
        if let Some(input) = &options.top_vob {
            fs::copy(input, &output).map_err(|error| error.to_string())?;
        } else {
            let navigation = if let Some(path) = &options.navigation_xml {
                path.clone()
            } else {
                let path = temporary.join("xmltemp");
                // Navigation rewrites SPU indices in order of first use (the
                // highlight can allocate red before white). Pin its palette
                // to the indices written into the final AMG, for every page.
                let palette = temporary.join("menu-palette.yuv");
                let colors = [0x00eb_8080, 0x0010_8080, 0x0052_f05a];
                let palette_text = (0..16).fold(String::new(), |mut text, index| {
                    let _ = writeln!(
                        text,
                        "{:06x}",
                        colors.get(index).copied().unwrap_or(0x0010_8080)
                    );
                    text
                });
                fs::write(&palette, palette_text).map_err(|error| error.to_string())?;
                let document = navigation_xml(&pages, &menus, options)?.replace(
                    "<pgc>",
                    &format!("<pgc palette=\"{}\">", xml(&path_text(&palette)?)?),
                );
                fs::write(&path, document).map_err(|error| error.to_string())?;
                path
            };
            backend.navigation(
                &navigation,
                audio_ts.parent().ok_or("AUDIO_TS requires a disc root")?,
                callbacks,
            )?;
        }
        check(callbacks)?;
        result.top_menu = Some(TopMenu {
            top_vob_sectors: sector_count(&output)?,
            video_attribute: video_attribute(&output, &options.norm)?,
            pages,
            page_sectors,
            duration: options.duration,
            looped: options.looped,
            palette: options.palette,
        });
    }
    let flat: Vec<_> = pictures.iter().flatten().flatten().collect();
    if !flat.is_empty() || options.still_vob.is_some() {
        callbacks.emit(
            1,
            &format!("[menu] Authoring {} still picture(s)\n", flat.len()),
        );
        let output = audio_ts.join("AUDIO_SV.VOB");
        let mut sizes = Vec::new();
        if let Some(input) = &options.still_vob {
            if flat.is_empty() {
                return Err(
                    "--stillvob requires --stillpics to describe per-track picture counts".into(),
                );
            }
            let total = sector_count(input)?;
            if !(total as usize).is_multiple_of(flat.len()) {
                return Err(
                    "Imported still VOB cannot be split into equal-sized picture extents".into(),
                );
            }
            sizes.resize(
                flat.len(),
                total
                    / u32::try_from(flat.len())
                        .map_err(|_| "Still picture count exceeds VOB sector count")?,
            );
            fs::copy(input, &output).map_err(|error| error.to_string())?;
        } else {
            let mut streams = Vec::new();
            let mut still_paths = HashMap::<PathBuf, (PathBuf, u32)>::new();
            let mut still_contents = HashMap::<Vec<u8>, (PathBuf, u32)>::new();
            for (rank, input) in flat.iter().enumerate() {
                check(callbacks)?;
                let input_path = input.to_path_buf();
                let (stream, size) = if let Some(cached) = still_paths.get(&input_path) {
                    cached.clone()
                } else {
                    let picture = temporary.join(format!("still-picture-{rank}.jpg"));
                    prepare_picture_cached(
                        Some(input),
                        &picture,
                        options.height(),
                        false,
                        callbacks,
                        &image_cache,
                    )?;
                    let picture_bytes = fs::read(&picture).map_err(|error| error.to_string())?;
                    let encoded = if let Some(cached) = still_contents.get(&picture_bytes) {
                        let _ = fs::remove_file(&picture);
                        cached.clone()
                    } else {
                        let stream = temporary.join(format!("still-picture-{rank}.mpg"));
                        encode_picture(
                            &PicturePaths {
                                input: &picture,
                                y4m: &temporary.join(format!("still-{rank}.y4m")),
                                output: &stream,
                                wav: &wav,
                            },
                            true,
                            options,
                            backend,
                            callbacks,
                        )?;
                        repair_still(&stream)?;
                        let size = sector_count(&stream)?;
                        still_contents.insert(picture_bytes, (stream.clone(), size));
                        (stream, size)
                    };
                    still_paths.insert(input_path, encoded.clone());
                    encoded
                };
                if size > 1024 {
                    callbacks.emit(2, "[menu] Still image exceeds the 2 MiB picture limit\n");
                }
                sizes.push(size);
                streams.push(stream);
                callbacks.progress(
                    (menu_count + rank + 1) as u64,
                    (menu_count + picture_count) as u64,
                );
            }
            concatenate(&streams, &output, callbacks)?;
        }
        check(callbacks)?;
        result.still = Some(Still {
            still_vob_sectors: sector_count(&output)?,
            picture_sectors: sizes,
            video_attribute: video_attribute(&output, &options.norm)?,
            palette: [
                options.palette[3],
                options.palette[0],
                options.palette[1],
                options.palette[2],
            ],
        });
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Silent;
    use dvda_image::{codec, geometry::Dimensions, raster::Raster};
    use std::sync::atomic::{AtomicU64, Ordering};

    struct Scratch(PathBuf);
    impl Scratch {
        fn new() -> Self {
            static NEXT: AtomicU64 = AtomicU64::new(0);
            let path = std::env::temp_dir().join(format!(
                "dvda-menu-masks-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }
        /// Write an opaque/transparent patterned PAL-sized blank frame.
        fn blank(&self) -> (PathBuf, Raster) {
            let path = self.0.join("blank.png");
            let pixels = (0..720 * 576)
                .flat_map(|index| {
                    [
                        u8::try_from(index % 251).unwrap(),
                        u8::try_from((index / 7) % 241).unwrap(),
                        u8::try_from((index / 13) % 239).unwrap(),
                        if index % 3 == 0 { 0 } else { 255 },
                    ]
                })
                .collect();
            let raster = Raster::from_rgba(Dimensions::new(720, 576).unwrap(), pixels).unwrap();
            codec::write_png(&raster, File::create(&path).unwrap()).unwrap();
            (path, raster)
        }
    }
    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn page() -> Page {
        Page {
            title: "Album".into(),
            subtitle: "Solo".into(),
            index: false,
            height: 576,
            buttons: vec![
                Button {
                    label: "Track 1".into(),
                    target: Target::Track { group: 1, track: 1 },
                    rectangle: [33, 128, 708, 208],
                    baseline: [44, 170],
                    thumbnail: false,
                },
                Button {
                    label: "Next".into(),
                    target: Target::Menu(2),
                    rectangle: [33, 224, 708, 304],
                    baseline: [44, 266],
                    thumbnail: false,
                },
            ],
        }
    }

    fn layers(scratch: &Scratch) -> [PathBuf; 3] {
        [
            scratch.0.join("image.png"),
            scratch.0.join("highlight.png"),
            scratch.0.join("select.png"),
        ]
    }

    fn read(path: &Path) -> Raster {
        codec::decode(std::io::BufReader::new(File::open(path).unwrap())).unwrap()
    }

    #[test]
    fn masks_match_the_direct_pipeline_and_select_copies_image() {
        let scratch = Scratch::new();
        let (blank, direct) = scratch.blank();
        let page = page();
        let options = Options::default();
        let cache = dvda_image::cache::ImageCache::default();
        let mut fonts = dvda_image::fonts::FontCache::default();
        let cached = cache.decode(&blank).unwrap();
        assert_eq!(cached.rgba(), direct.rgba());

        let [image, highlight, select] = layers(&scratch);
        make_masks(
            &page,
            &blank,
            [&image, &highlight, &select],
            &options,
            &mut Silent,
            &cache,
            &mut fonts,
        )
        .unwrap();

        // The same drawing on a direct decode must equal the cached-image output.
        let (expected_image, expected_highlight) =
            draw_masks(direct.clone(), &page, &options, &mut Silent, &mut fonts).unwrap();
        assert_eq!(read(&image).rgba(), expected_image.rgba());
        assert_eq!(read(&highlight).rgba(), expected_highlight.rgba());
        assert_ne!(fs::read(&image).unwrap(), fs::read(&highlight).unwrap());
        // Image and select are byte-identical because select is copied, not encoded.
        assert_eq!(fs::read(&image).unwrap(), fs::read(&select).unwrap());

        // Drawing cloned the cached raster instead of mutating it.
        let reused = cache.decode(&blank).unwrap();
        assert!(Arc::ptr_eq(&cached, &reused));
        assert_eq!(reused.rgba(), direct.rgba());
    }

    struct CancelWhen(PathBuf);
    impl Callbacks for CancelWhen {
        fn emit(&mut self, _: i32, _: &str) {}
        fn cancelled(&mut self) -> bool {
            self.0.exists()
        }
    }

    #[test]
    fn cancellation_removes_partial_masks_and_copied_select() {
        let scratch = Scratch::new();
        let (blank, _) = scratch.blank();
        let page = page();
        let options = Options::default();
        let cache = dvda_image::cache::ImageCache::default();
        let mut fonts = dvda_image::fonts::FontCache::default();
        let [image, highlight, select] = layers(&scratch);

        // Cancel once the image layer lands: its cleanup removes the partial file.
        let error = make_masks(
            &page,
            &blank,
            [&image, &highlight, &select],
            &options,
            &mut CancelWhen(image.clone()),
            &cache,
            &mut fonts,
        )
        .unwrap_err();
        assert_eq!(error, "Authoring cancelled");
        assert!(!image.exists());
        assert!(!highlight.exists() && !select.exists());

        // Cancel once the copied select lands: only select is removed.
        let error = make_masks(
            &page,
            &blank,
            [&image, &highlight, &select],
            &options,
            &mut CancelWhen(select.clone()),
            &cache,
            &mut fonts,
        )
        .unwrap_err();
        assert_eq!(error, "Authoring cancelled");
        assert!(image.exists() && highlight.exists());
        assert!(!select.exists());
    }

    #[derive(Default)]
    struct CountingBackend {
        y4m_count: usize,
        mpg_count: usize,
        still_mpg_count: usize,
        spu_layers: Vec<[Vec<u8>; 3]>,
        pages: Vec<PathBuf>,
    }

    fn mock_program(norm: &str, still: bool) -> Vec<u8> {
        let mut data = vec![255; 4096];
        data[..4].copy_from_slice(&[0, 0, 1, 0xba]);
        if still {
            data[0x400..0x404].copy_from_slice(&[0, 0, 1, 0xbf]);
        }
        let height = if norm == "ntsc" { 480u16 } else { 576u16 };
        data[2100..2104].copy_from_slice(&[0, 0, 1, 0xb3]);
        data[2104..2112].copy_from_slice(&[
            0x2d,
            height.to_be_bytes()[0],
            height.to_be_bytes()[1],
            if norm == "ntsc" { 0x24 } else { 0x23 },
            0,
            0,
            0,
            0,
        ]);
        data[2112..2122].copy_from_slice(&[0, 0, 1, 0xb5, 0x10, 0, 0, 0, 0, 0]);
        data[2122..2132].copy_from_slice(&[0, 0, 1, 0xb5, 0x80, 0, 0xc0, 0x40, 0x80, 0]);
        data[4092..].copy_from_slice(&[0, 0, 1, 0xb9]);
        data
    }

    impl Backend for CountingBackend {
        fn write_y4m(
            &mut self,
            input: &Path,
            output: &Path,
            _: &str,
            _: &str,
            _: &mut dyn Callbacks,
        ) -> Result<(), String> {
            if !input.is_file() {
                return Err("missing write_y4m input".into());
            }
            self.y4m_count += 1;
            fs::write(output, b"y4m").map_err(|error| error.to_string())
        }

        fn create_mpg(
            &mut self,
            request: MpegRequest<'_>,
            _: &mut dyn Callbacks,
        ) -> Result<(), String> {
            self.mpg_count += 1;
            if request.still {
                self.still_mpg_count += 1;
            }
            fs::write(request.output, mock_program(request.norm, request.still))
                .map_err(|error| error.to_string())
        }

        fn subpictures(
            &mut self,
            xml: &Path,
            input: &Path,
            output: &Path,
            _: &mut dyn Callbacks,
        ) -> Result<(), String> {
            let document = fs::read_to_string(xml).map_err(|error| error.to_string())?;
            let layer = |attribute: &str| -> Result<Vec<u8>, String> {
                let marker = format!("{attribute}=\"");
                let path = document
                    .split_once(&marker)
                    .ok_or_else(|| format!("missing {attribute}"))?
                    .1
                    .split('"')
                    .next()
                    .ok_or_else(|| format!("malformed {attribute}"))?;
                fs::read(path).map_err(|error| error.to_string())
            };
            let image = layer("image")?;
            let highlight = layer("highlight")?;
            let select = layer("select")?;
            self.spu_layers.push([image, highlight, select]);
            let mut data = fs::read(input).map_err(|error| error.to_string())?;
            data.resize(data.len() + 2048, 0);
            fs::write(output, data).map_err(|error| error.to_string())?;
            self.pages.push(output.to_path_buf());
            Ok(())
        }

        fn navigation(
            &mut self,
            _: &Path,
            output: &Path,
            _: &mut dyn Callbacks,
        ) -> Result<(), String> {
            let mut joined = Vec::new();
            for page in &self.pages {
                joined.extend(fs::read(page).map_err(|error| error.to_string())?);
            }
            fs::write(output.join("AUDIO_TS/AUDIO_TS.VOB"), joined)
                .map_err(|error| error.to_string())
        }
    }

    fn tracks(count: usize) -> Vec<Track> {
        (0..count)
            .map(|index| Track {
                name: format!("Track {}", index + 1),
            })
            .collect()
    }

    fn solid_png(path: &Path, color: [u8; 4]) {
        let image = Raster::solid(Dimensions::new(32, 24).unwrap(), color).unwrap();
        codec::write_png(&image, File::create(path).unwrap()).unwrap();
    }

    #[test]
    fn duplicate_stills_encode_once_and_keep_every_picture_extent() {
        let scratch = Scratch::new();
        let cover = scratch.0.join("cover.png");
        solid_png(&cover, [200, 80, 40, 255]);
        let entry = cover.display().to_string();
        let options = Options {
            still_pics: Some(format!("{entry};{entry};{entry}")),
            ..Options::default()
        };
        let mut backend = CountingBackend::default();
        let output = author(
            &scratch.0.join("disc/AUDIO_TS"),
            &scratch.0.join("temporary"),
            &[tracks(3)],
            &options,
            &mut backend,
            &mut Silent,
        )
        .unwrap();
        assert_eq!(backend.y4m_count, 1);
        assert_eq!(backend.mpg_count, 1);
        assert_eq!(backend.still_mpg_count, 1);
        let still = output.still.unwrap();
        assert_eq!(still.picture_sectors, [3, 3, 3]);
        assert_eq!(still.still_vob_sectors, 9);
        assert_eq!(still.video_attribute, 0x53);
        let data = fs::read(scratch.0.join("disc/AUDIO_TS/AUDIO_SV.VOB")).unwrap();
        assert_eq!(data.len(), 9 * 2048);
        let first = &data[..3 * 2048];
        for extent in data.chunks(3 * 2048) {
            assert_eq!(extent, first);
        }
    }

    #[test]
    fn identical_top_menu_backgrounds_encode_once_with_distinct_overlays() {
        let scratch = Scratch::new();
        let (first, _) = scratch.blank();
        let second = scratch.0.join("second-background.png");
        fs::copy(&first, &second).unwrap();
        let mut options = Options::default();
        options.parse_option("topmenu", None).unwrap();
        options.parse_option("nmenus", Some("2")).unwrap();
        options.backgrounds = vec![first, second];
        let mut backend = CountingBackend::default();
        let output = author(
            &scratch.0.join("disc/AUDIO_TS"),
            &scratch.0.join("temporary"),
            &[tracks(2)],
            &options,
            &mut backend,
            &mut Silent,
        )
        .unwrap();
        assert_eq!(backend.y4m_count, 1);
        assert_eq!(backend.mpg_count, 1);
        assert_eq!(backend.still_mpg_count, 0);
        assert_eq!(backend.spu_layers.len(), 2);
        for layer in 0..3 {
            assert_ne!(backend.spu_layers[0][layer], backend.spu_layers[1][layer]);
        }
        let menu = output.top_menu.unwrap();
        assert_eq!(menu.pages.len(), 2);
        assert_eq!(menu.page_sectors, [3, 3]);
        assert_eq!(menu.top_vob_sectors, 6);
        assert!(scratch.0.join("disc/AUDIO_TS/AUDIO_TS.VOB").is_file());
    }

    /// One full old-path mask render: direct decode plus three PNG encodes.
    fn legacy_make_masks(
        page: &Page,
        blank: &Path,
        layers: [&Path; 3],
        options: &Options,
        callbacks: &mut dyn Callbacks,
    ) -> Result<(), String> {
        let [image, highlight, select] = layers;
        check(callbacks)?;
        let decoded = codec::decode(std::io::BufReader::new(
            File::open(blank).map_err(|e| e.to_string())?,
        ))
        .map_err(|e| e.to_string())?;
        let mut fonts = dvda_image::fonts::FontCache::default();
        let (base, highlighted) = draw_masks(decoded, page, options, callbacks, &mut fonts)?;
        for (raster, path) in [(&base, image), (&highlighted, highlight), (&base, select)] {
            check(callbacks)?;
            let mut writer =
                std::io::BufWriter::new(File::create(path).map_err(|e| e.to_string())?);
            codec::write_png(raster, &mut writer).map_err(|e| e.to_string())?;
            writer.flush().map_err(|e| e.to_string())?;
        }
        check(callbacks)
    }

    fn bench_page(rank: usize) -> Page {
        const HEIGHT: u16 = 576;
        const ROWS: usize = 8;
        let buttons = (0..ROWS)
            .map(|row| {
                let track = rank * ROWS + row + 1;
                row_button(
                    format!("Chapter {track:02}"),
                    Target::Track { group: 1, track },
                    row,
                    ROWS,
                    HEIGHT,
                )
            })
            .collect();
        Page {
            title: format!("Album menu {rank:02}"),
            subtitle: "A representative subtitle".into(),
            index: false,
            height: HEIGHT,
            buttons,
        }
    }

    fn bench_layers(scratch: &Scratch, side: &str, rank: usize) -> [PathBuf; 3] {
        ["image", "highlight", "select"]
            .map(|kind| scratch.0.join(format!("{side}-{rank:02}-{kind}.png")))
    }

    fn mask_refs(layers: &[PathBuf; 3]) -> [&Path; 3] {
        [&layers[0], &layers[1], &layers[2]]
    }

    fn time_old(
        pages: &[Page],
        blank: &Path,
        layers: &[[PathBuf; 3]],
        options: &Options,
    ) -> std::time::Duration {
        let start = std::time::Instant::now();
        for (page, paths) in pages.iter().zip(layers) {
            legacy_make_masks(page, blank, mask_refs(paths), options, &mut Silent).unwrap();
        }
        start.elapsed()
    }

    fn time_new(
        pages: &[Page],
        blank: &Path,
        layers: &[[PathBuf; 3]],
        options: &Options,
    ) -> std::time::Duration {
        let cache = dvda_image::cache::ImageCache::default();
        let mut fonts = dvda_image::fonts::FontCache::default();
        let start = std::time::Instant::now();
        for (page, paths) in pages.iter().zip(layers) {
            make_masks(
                page,
                blank,
                mask_refs(paths),
                options,
                &mut Silent,
                &cache,
                &mut fonts,
            )
            .unwrap();
        }
        start.elapsed()
    }

    fn verify_masks(old: &[[PathBuf; 3]], new: &[[PathBuf; 3]]) {
        for (rank, (old, new)) in old.iter().zip(new).enumerate() {
            for (kind, name) in ["image", "highlight", "select"].iter().enumerate() {
                let old_bytes = fs::read(&old[kind]).unwrap();
                let new_bytes = fs::read(&new[kind]).unwrap();
                assert!(old_bytes == new_bytes, "page {rank} {name} differs");
            }
        }
    }

    fn median_ms(times: &[std::time::Duration]) -> f64 {
        let mut sorted = times.to_vec();
        sorted.sort_unstable();
        sorted[sorted.len() / 2].as_secs_f64() * 1000.0
    }

    /// Release-only, same-process old-vs-new timing of the complete mask path.
    #[test]
    #[ignore = "release-only microbenchmark; run with --release --ignored --nocapture"]
    fn bench_make_masks_old_vs_new() {
        const PAGES: usize = 32;
        if cfg!(debug_assertions) {
            eprintln!("bench_make_masks_old_vs_new requires --release; skipping");
            return;
        }
        let scratch = Scratch::new();
        let (blank, _) = scratch.blank();
        let options = Options::default();
        let pages: Vec<Page> = (0..PAGES).map(bench_page).collect();
        let old_layers: Vec<[PathBuf; 3]> = (0..PAGES)
            .map(|rank| bench_layers(&scratch, "old", rank))
            .collect();
        let new_layers: Vec<[PathBuf; 3]> = (0..PAGES)
            .map(|rank| bench_layers(&scratch, "new", rank))
            .collect();

        // Warm font, file, and allocator caches without timing either side.
        legacy_make_masks(
            &pages[0],
            &blank,
            mask_refs(&old_layers[0]),
            &options,
            &mut Silent,
        )
        .unwrap();
        let warm_cache = dvda_image::cache::ImageCache::default();
        let mut warm_fonts = dvda_image::fonts::FontCache::default();
        make_masks(
            &pages[0],
            &blank,
            mask_refs(&new_layers[0]),
            &options,
            &mut Silent,
            &warm_cache,
            &mut warm_fonts,
        )
        .unwrap();

        let mut old_times = Vec::new();
        let mut new_times = Vec::new();
        for round in 0..3 {
            let (old_time, new_time) = if round % 2 == 0 {
                let old_time = time_old(&pages, &blank, &old_layers, &options);
                let new_time = time_new(&pages, &blank, &new_layers, &options);
                (old_time, new_time)
            } else {
                let new_time = time_new(&pages, &blank, &new_layers, &options);
                let old_time = time_old(&pages, &blank, &old_layers, &options);
                (old_time, new_time)
            };
            verify_masks(&old_layers, &new_layers);
            println!(
                "round {}: old={:.3} ms new={:.3} ms",
                round + 1,
                old_time.as_secs_f64() * 1000.0,
                new_time.as_secs_f64() * 1000.0
            );
            old_times.push(old_time);
            new_times.push(new_time);
        }
        let old_median = median_ms(&old_times);
        let new_median = median_ms(&new_times);
        println!(
            "pages={PAGES} old_median={old_median:.3} ms new_median={new_median:.3} ms speedup={:.3}x outputs=identical",
            old_median / new_median
        );
    }
}
