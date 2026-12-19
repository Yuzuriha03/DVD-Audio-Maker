use crate::{build::Job, diagnostic, disc::Disc};
use dvda_native::media::Callbacks;
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
    sync::Arc,
};

use serde_json::{Value, json};

mod text;
pub use text::{font_size, font_width, normalize_path, pages, sanitize, short_album, truncate};
use text::{from_units, text, units};

/// # Errors
/// Rejects a non-object request, unsupported language, or missing disc/groups.
/// Propagates errors from menu pagination and text-layout helpers.
#[allow(
    clippy::needless_pass_by_value,
    reason = "Public JSON dispatcher accepts an owned request without changing its shared operation signature"
)]
pub fn plan(request: Value) -> Result<Value, String> {
    let object = request.as_object().ok_or("Expected menu plan request")?;
    let language = crate::config_files::normalize_language(
        object.get("Language").and_then(Value::as_str),
        "zh-CN",
    )
    .map_err(|error| {
        error
            .message
            .unwrap_or_else(|| "Invalid menu language".into())
    })?;
    let (select_album, continued) = match language.as_str() {
        "zh-TW" => ("選擇專輯", "（續）"),
        "ko" => ("앨범 선택", " (계속)"),
        "ja" => ("アルバム選択", "（続き）"),
        "en" => ("Select album", " (cont.)"),
        _ => ("选择专辑", "（续）"),
    };
    let disc = object
        .get("Disc")
        .and_then(Value::as_object)
        .ok_or("Missing disc")?;
    let groups = disc
        .get("Groups")
        .and_then(Value::as_array)
        .ok_or("Missing disc groups")?;
    let tracks: Vec<Value> = groups
        .iter()
        .flat_map(|group| {
            group
                .get("Tracks")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .cloned()
        })
        .collect();
    let albums: Vec<String> = tracks.iter().map(album_of).collect();
    let row_cap = object
        .get("MenuTracksPerPage")
        .and_then(Value::as_i64)
        .unwrap_or(1)
        .clamp(1, 24);
    let row_cap = usize::try_from(row_cap).unwrap_or(24);
    let pages = menu_pages(&tracks, &albums, row_cap)?;
    let maximum_rows = pages.iter().map(page_rows).max().unwrap_or(1).max(1);
    let font_size = font_size(json!(maximum_rows))?.as_i64().unwrap_or(7);
    let mut index_pages = if pages.is_empty() {
        0
    } else {
        pages.len().div_ceil(12)
    };
    let minimum_albums = object
        .get("MenuIndexMinimumAlbums")
        .and_then(Value::as_i64)
        .unwrap_or(0);
    if index_pages > 0 && pages.len() < usize::try_from(minimum_albums.max(0)).unwrap_or(usize::MAX)
    {
        index_pages = 0;
    }
    let index_albums: Vec<Value> = (0..index_pages)
        .map(|page| {
            Value::Array(
                pages[page * 12..(page * 12 + 12).min(pages.len())]
                    .iter()
                    .map(|item| item["Album"].clone())
                    .collect(),
            )
        })
        .collect();
    let (screen_text, font_width, sanitized) = screen_text(
        &pages,
        &index_albums,
        font_size,
        select_album,
        continued,
        object
            .get("Title")
            .and_then(Value::as_str)
            .unwrap_or_default(),
    )?;
    let track_count: i64 = pages.iter().map(page_rows).sum();
    Ok(json!({
        "TotalPages": index_pages + pages.len(),
        "IndexPages": index_pages,
        "MaximumRows": maximum_rows,
        "FontSize": font_size,
        "FontWidth": font_width,
        "ScreenText": screen_text,
        "AlbumPages": pages,
        "IndexAlbums": index_albums,
        "SanitizedValues": unique(sanitized),
        "AlbumPageCount": pages.len(),
        "TrackCount": track_count,
    }))
}

fn page_rows(page: &Value) -> i64 {
    page.get("EndTrackIndex")
        .and_then(Value::as_i64)
        .unwrap_or(0)
        - page
            .get("StartTrackIndex")
            .and_then(Value::as_i64)
            .unwrap_or(0)
}

fn screen_text(
    pages: &[Value],
    index_albums: &[Value],
    font_size: i64,
    select_album: &str,
    continued: &str,
    title: &str,
) -> Result<(String, i64, Vec<String>), String> {
    let page_albums: Vec<String> = pages
        .iter()
        .map(|page| page["Album"].as_str().unwrap_or_default().to_owned())
        .collect();
    let labels = album_labels(&page_albums);
    let mut sanitized = Vec::new();
    let mut chunks = Vec::new();
    let mut displayed = Vec::new();
    for page in index_albums {
        let names: Vec<String> = page
            .as_array()
            .into_iter()
            .flatten()
            .map(|album| {
                labels
                    .get(album.as_str().unwrap_or_default())
                    .cloned()
                    .unwrap_or_default()
            })
            .map(|label| sanitize_record(&label, &mut sanitized))
            .map(|label| truncate_value(&label, font_size, 660))
            .collect();
        chunks.push(format!("{select_album}={}", names.join(",")));
    }
    for page in pages {
        let raw_album = page["Album"].as_str().unwrap_or_default();
        let continuation = page["Continuation"].as_bool().unwrap_or(false);
        let album = sanitize_record(
            &format!(
                "{}{}",
                labels.get(raw_album).cloned().unwrap_or_default(),
                if continuation { continued } else { "" }
            ),
            &mut sanitized,
        );
        let titles: Vec<String> = page["Tracks"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|track| {
                let title = track["Title"].as_str().unwrap_or_default();
                if title.trim().is_empty() {
                    basename(menu_source_path(track))
                } else {
                    title.to_owned()
                }
            })
            .map(|title| sanitize_record(&title, &mut sanitized))
            .map(|title| truncate_value(&title, font_size, 660))
            .collect();
        chunks.push(format!("{}={}", album, titles.join(",")));
        displayed.push(album);
        displayed.extend(titles);
    }
    let title = sanitize(Value::String(title.to_owned()))?["Value"]
        .as_str()
        .unwrap_or_default()
        .to_owned();
    displayed.push(title.clone());
    let font_width = font_width(json!(displayed))?.as_i64().unwrap_or(5);
    Ok((
        format!("{}={}", title, chunks.join(":")),
        font_width,
        sanitized,
    ))
}

/// Asset source selected for the author menu build on the current platform.
#[derive(Debug, PartialEq, Eq)]
enum MenuAssetSource {
    /// The release layout keeps the menu assets on disk and they are present.
    OnDisk,
    /// The application embeds the menu assets; no on-disk directory is part of
    /// the contract (the Android release links them into the application).
    Embedded,
    /// The release layout requires an on-disk menu directory that is absent.
    Missing(PathBuf),
}

/// Shared contract for every menu asset layout.
///
/// A layout either embeds the menu assets or requires them on disk. Both use the
/// same rule: an existing `menu` directory is always accepted, and only layouts
/// that require an on-disk directory report `MENU_DATA_MISSING` when it is
/// absent. This keeps the Windows diagnostic, code, severity and path identical
/// while Android never treats the `author_source` fallback resolved by `app.rs`
/// (`runtime/data` or `exe/data`) as a missing on-disk contract.
fn menu_asset_source(author_source: &Path, require_on_disk: bool) -> MenuAssetSource {
    let data_menu = author_source.join("menu");
    if data_menu.is_dir() {
        MenuAssetSource::OnDisk
    } else if require_on_disk {
        MenuAssetSource::Missing(data_menu)
    } else {
        MenuAssetSource::Embedded
    }
}

pub fn preflight(job: &Job, diagnostics: &mut Vec<Value>) {
    check_menu_assets(
        menu_asset_source(&job.author_source, menu_assets_are_on_disk()),
        diagnostics,
    );
}

fn check_menu_assets(source: MenuAssetSource, diagnostics: &mut Vec<Value>) {
    match source {
        MenuAssetSource::OnDisk | MenuAssetSource::Embedded => {}
        MenuAssetSource::Missing(data_menu) => diagnostics.push(json!({"Severity":2,"Code":"MENU_DATA_MISSING","Message":format!("找不到 dvda-author 菜单素材目录: {}",data_menu.display())})),
    }
}

#[cfg(windows)]
fn menu_assets_are_on_disk() -> bool {
    true
}

#[cfg(not(windows))]
fn menu_assets_are_on_disk() -> bool {
    false
}

/// Build the on-disk menu assets consumed by the project-built author.
/// Image decoding, layout and font probing use the Rust image implementation.
///
/// # Errors
/// Returns an error for invalid menu configuration, missing runtime resources, image/font failures, or output I/O failures.
#[allow(
    clippy::too_many_lines,
    reason = "Asset creation keeps font preflight, transparent frame, cover/still generation with cancellation cleanup, author arguments and ordered completeness diagnostics in one orchestration flow"
)]
pub fn build_assets(
    job: &Job,
    disc: &Disc,
    callbacks: &mut dyn Callbacks,
    diagnostics: &mut Vec<Value>,
) -> Result<Vec<String>, String> {
    preflight(job, diagnostics);
    if diagnostics.iter().any(diagnostic::is_error) {
        return Ok(Vec::new());
    }
    let request = json!({
        "Disc": disc,
        "Title": job.title,
        "Language": job.menu_language,
        "MenuTracksPerPage": job.menu_tracks_per_page,
        "MenuIndexMinimumAlbums": job.menu_index_minimum_albums,
    });
    let plan = plan(request)?;
    let directory = job.menu_directory.join(format!("disc{}", disc.number));
    if directory.is_dir() {
        fs::remove_dir_all(&directory).map_err(|error| error.to_string())?;
    }
    fs::create_dir_all(&directory).map_err(|error| error.to_string())?;
    let configured = [
        resolve_font(&job.menu_font, &job.menu_binary_directory),
        resolve_font(&job.menu_font_japanese, &job.menu_binary_directory),
        resolve_font(&job.menu_font_korean, &job.menu_binary_directory),
    ];
    let fonts = crate::menu_fonts::resolve(
        &job.menu_binary_directory,
        [&configured[0], &configured[1], &configured[2]],
        plan["ScreenText"].as_str().unwrap_or_default(),
        callbacks,
    )?;
    diagnostics.extend(fonts.diagnostics);
    if diagnostics.iter().any(diagnostic::is_error) {
        return Ok(Vec::new());
    }
    let blank = directory.join("blankscreen.png");
    write_blank(&blank, callbacks)?;
    require_frame(&blank, callbacks)?;

    let pages = plan
        .get("AlbumPages")
        .and_then(Value::as_array)
        .ok_or("Menu plan did not contain album pages")?;
    let mut covers = HashMap::<String, Option<PathBuf>>::new();
    for page in pages {
        let album = page
            .get("Album")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if !covers.contains_key(album) {
            covers.insert(album.to_owned(), page_cover(page, &job.source_documents));
        }
    }
    let mut missing_covers = covers
        .iter()
        .filter(|(_, cover)| cover.is_none())
        .map(|(album, _)| album.clone())
        .collect::<Vec<_>>();
    missing_covers.sort();
    if !missing_covers.is_empty() {
        diagnostics.push(json!({"Severity":1,"Code":"MENU_COVER_MISSING","Message":format!("{} 张专辑没有 cover.jpg/jpeg/png/webp，页面将使用黑色背景: {}{}",missing_covers.len(),missing_covers.iter().take(3).cloned().collect::<Vec<_>>().join("、"),if missing_covers.len()>3 {"…"}else{""})}));
    }
    let images = DecodedImages(Arc::clone(&job.image_cache));
    let progress_total = (pages.len()
        + if job.menu_still_pictures {
            covers.len()
        } else {
            0
        }) as u64;
    let mut completed = 0u64;
    callbacks.progress(completed, progress_total);
    let backgrounds = prepare_backgrounds(
        pages,
        &covers,
        &directory,
        u8::try_from(job.menu_cover_dim.clamp(0, 100)).unwrap_or(100),
        &images,
        callbacks,
        &mut completed,
        progress_total,
    )?;

    let index_pages = plan.get("IndexPages").and_then(Value::as_i64).unwrap_or(0);
    let index_covers = if index_pages > 0 {
        let path = directory.join("index_covers.txt");
        let albums = plan
            .get("IndexAlbums")
            .and_then(Value::as_array)
            .ok_or("Menu plan did not contain index albums")?;
        let mut lines = Vec::new();
        for page in albums {
            for album in page
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
            {
                if let Some(cover) = covers.get(album).and_then(Option::as_deref) {
                    lines.push(cover.to_string_lossy().into_owned());
                }
            }
        }
        let expected = albums
            .iter()
            .filter_map(Value::as_array)
            .map(Vec::len)
            .sum::<usize>();
        if lines.len() != expected {
            diagnostics.push(json!({"Severity":2,"Code":"MENU_INDEX_COVER_MISSING","Message":format!("一级菜单按位置解释封面清单，不能压缩缺项；缺少封面的专辑: {}{}",missing_covers.iter().take(5).cloned().collect::<Vec<_>>().join("、"),if missing_covers.len()>5 {"…"}else{""})}));
            diagnostics.push(json!({"Severity":2,"Code":"MENU_INDEX_COVER_COUNT_MISMATCH","Message":format!("索引封面清单 {} 项 != 索引格子 {expected} 项。",lines.len())}));
        }
        fs::write(&path, format!("{}\n", lines.join("\n"))).map_err(|error| error.to_string())?;
        Some(path)
    } else {
        None
    };

    let still_pictures = if job.menu_still_pictures {
        prepare_stills(
            pages,
            &covers,
            &directory,
            &images,
            callbacks,
            diagnostics,
            &mut completed,
            progress_total,
        )?
    } else {
        Vec::new()
    };

    let mut arguments = vec![
        "--topmenu".into(),
        format!("--nmenus={}", plan["TotalPages"].as_i64().unwrap_or(0)),
        "--blankscreen".into(),
        blank.to_string_lossy().into_owned(),
        "--background".into(),
        backgrounds
            .iter()
            .map(|path| path.to_string_lossy().into_owned())
            .collect::<Vec<_>>()
            .join(","),
        "--screentext".into(),
        plan["ScreenText"].as_str().unwrap_or_default().into(),
        "--bindir".into(),
        job.menu_binary_directory.to_string_lossy().into_owned(),
        "--datadir".into(),
        job.author_source.to_string_lossy().into_owned(),
        "--norm".into(),
        job.menu_norm.clone(),
    ];
    if index_pages > 0 {
        arguments.extend(["--index-pages".into(), index_pages.to_string()]);
        if let Some(path) = index_covers {
            arguments.extend(["--index-covers".into(), path.to_string_lossy().into_owned()]);
        }
    }
    for (flag, configured) in [
        ("--fontname", &fonts.font),
        ("--fontname-jp", &fonts.japanese),
        ("--fontname-kr", &fonts.korean),
    ] {
        let font = resolve_font(configured, &job.menu_binary_directory);
        if !font.is_empty() {
            arguments.extend([flag.into(), font]);
        }
    }
    arguments.extend([
        "--fontsize".into(),
        plan["FontSize"].as_i64().unwrap_or(7).to_string(),
        "--fontwidth".into(),
        plan["FontWidth"].as_i64().unwrap_or(5).to_string(),
    ]);
    if still_pictures.iter().any(|path| !path.is_empty()) {
        arguments.extend(["--stillpics".into(), still_pictures.join(";")]);
    }
    let expected_pages =
        usize::try_from(plan["TotalPages"].as_u64().unwrap_or(0)).unwrap_or(usize::MAX);
    if !blank.is_file() {
        diagnostics.push(json!({"Severity":2,"Code":"MENU_BLANKSCREEN_MISSING","Message":"未生成菜单透明底图。"}));
    }
    if backgrounds.len() != pages.len() || backgrounds.iter().any(|path| !path.is_file()) {
        diagnostics.push(json!({"Severity":2,"Code":"MENU_BACKGROUND_MISMATCH","Message":format!("菜单背景图数量或文件不完整: {}/{}。",backgrounds.len(),pages.len())}));
    }
    let tracks = usize::try_from(plan["TrackCount"].as_u64().unwrap_or(0)).unwrap_or(usize::MAX);
    if !still_pictures.is_empty() && still_pictures.len() != tracks {
        diagnostics.push(json!({"Severity":2,"Code":"MENU_STILL_MISMATCH","Message":format!("播放静图列表 {} 项 != 曲目数 {tracks}。",still_pictures.len())}));
    }
    if expected_pages != usize::try_from(index_pages).unwrap_or_default() + pages.len() {
        diagnostics.push(json!({"Severity":2,"Code":"MENU_PAGE_MISMATCH","Message":"总菜单页数与索引页、专辑页之和不一致。"}));
    }
    let segments = plan["ScreenText"]
        .as_str()
        .unwrap_or_default()
        .split_once('=')
        .map_or(0, |(_, text)| text.split(':').count());
    if segments != expected_pages {
        diagnostics.push(json!({"Severity":2,"Code":"MENU_TEXT_PAGE_MISMATCH","Message":format!("screentext 段数 {segments} != 菜单页数 {expected_pages}。")}));
    }
    Ok(arguments)
}

#[derive(Clone, Default)]
struct DecodedImages(Arc<dvda_image::cache::ImageCache>);

impl DecodedImages {
    fn decode(
        &self,
        path: &Path,
        callbacks: &mut dyn Callbacks,
    ) -> Result<Arc<dvda_image::raster::Raster>, String> {
        let image = self.0.decode(path).map_err(|error| error.to_string())?;
        if callbacks.cancelled() {
            return Err("Build cancelled".into());
        }
        Ok(image)
    }

    fn resized_chain(
        &self,
        path: &Path,
        steps: &[(
            dvda_image::geometry::Dimensions,
            dvda_image::geometry::ResizeMode,
        )],
        extent: Option<dvda_image::geometry::Dimensions>,
        callbacks: &mut dyn Callbacks,
    ) -> Result<Arc<dvda_image::raster::Raster>, String> {
        let image = self
            .0
            .resized_chain(path, steps, extent)
            .map_err(|error| error.to_string())?;
        if callbacks.cancelled() {
            return Err("Build cancelled".into());
        }
        Ok(image)
    }
}

#[cfg(test)]
fn cover_frame(
    image: &dvda_image::raster::Raster,
    callbacks: &mut dyn Callbacks,
) -> std::io::Result<dvda_image::raster::Raster> {
    use dvda_image::geometry::{Dimensions, ResizeMode};
    let cancelled = || std::io::Error::new(std::io::ErrorKind::Interrupted, "Build cancelled");
    let size = image.dimensions();
    let compressed = Dimensions::new(((size.width() * 15 + 8) / 16).max(1), size.height())
        .map_err(std::io::Error::other)?;
    let frame = Dimensions::new(720, 576).map_err(std::io::Error::other)?;
    let image = image.resized(compressed, ResizeMode::Exact)?;
    if callbacks.cancelled() {
        return Err(cancelled());
    }
    let image = image.resized(frame, ResizeMode::Fit)?;
    if callbacks.cancelled() {
        return Err(cancelled());
    }
    image.centered_extent(frame, [0, 0, 0, 255])
}

#[cfg(test)]
fn write_background(
    input: Option<&Path>,
    output: &Path,
    dim: u8,
    callbacks: &mut dyn Callbacks,
) -> Result<(), String> {
    write_background_cached(input, output, dim, callbacks, &DecodedImages::default())
}

fn write_background_cached(
    input: Option<&Path>,
    output: &Path,
    dim: u8,
    callbacks: &mut dyn Callbacks,
    images: &DecodedImages,
) -> Result<(), String> {
    use dvda_image::{
        geometry::{Dimensions, ResizeMode},
        raster::Raster,
    };
    use std::io::{BufWriter, Write};
    let mut created = false;
    let result = (|| -> std::io::Result<()> {
        let cancelled = || std::io::Error::new(std::io::ErrorKind::Interrupted, "Build cancelled");
        if callbacks.cancelled() {
            return Err(cancelled());
        }
        let frame = Dimensions::new(720, 576).map_err(std::io::Error::other)?;
        let mut image = if let Some(input) = input {
            let image = images
                .resized_chain(input, &[(frame, ResizeMode::Fill)], Some(frame), callbacks)
                .map_err(std::io::Error::other)?;
            if callbacks.cancelled() {
                return Err(cancelled());
            }
            image.as_ref().clone()
        } else {
            Raster::solid(frame, [0, 0, 0, 255])?
        };
        image.dim(dim);
        if callbacks.cancelled() {
            return Err(cancelled());
        }
        let mut file = BufWriter::new(fs::File::create(output)?);
        created = true;
        dvda_image::codec::write_jpeg(&image, &mut file, 88, [0; 3])?;
        file.flush()?;
        if callbacks.cancelled() {
            return Err(cancelled());
        }
        Ok(())
    })();
    if result.is_err() && created {
        let _ = fs::remove_file(output);
    }
    result.map_err(|error| error.to_string())
}

#[cfg(test)]
fn write_still(input: &Path, output: &Path, callbacks: &mut dyn Callbacks) -> Result<(), String> {
    write_still_cached(input, output, callbacks, &DecodedImages::default())
}

fn write_still_cached(
    input: &Path,
    output: &Path,
    callbacks: &mut dyn Callbacks,
    images: &DecodedImages,
) -> Result<(), String> {
    use dvda_image::geometry::{Dimensions, ResizeMode};
    use std::io::{BufWriter, Write};
    let mut created = false;
    let result = (|| -> std::io::Result<()> {
        let cancelled = || std::io::Error::new(std::io::ErrorKind::Interrupted, "Build cancelled");
        if callbacks.cancelled() {
            return Err(cancelled());
        }
        let source = images
            .decode(input, callbacks)
            .map_err(std::io::Error::other)?;
        let size = source.dimensions();
        let compressed = Dimensions::new(((size.width() * 15 + 8) / 16).max(1), size.height())
            .map_err(std::io::Error::other)?;
        let frame = Dimensions::new(720, 576).map_err(std::io::Error::other)?;
        let image = images
            .resized_chain(
                input,
                &[(compressed, ResizeMode::Exact), (frame, ResizeMode::Fit)],
                Some(frame),
                callbacks,
            )
            .map_err(std::io::Error::other)?;
        if callbacks.cancelled() {
            return Err(cancelled());
        }
        let mut file = BufWriter::new(fs::File::create(output)?);
        created = true;
        dvda_image::codec::write_jpeg(&image, &mut file, 92, [0; 3])?;
        file.flush()?;
        if callbacks.cancelled() {
            return Err(cancelled());
        }
        Ok(())
    })();
    if result.is_err() && created {
        let _ = fs::remove_file(output);
    }
    result.map_err(|error| error.to_string())
}

fn write_blank(path: &Path, callbacks: &mut dyn Callbacks) -> Result<(), String> {
    if callbacks.cancelled() {
        return Err("Build cancelled".into());
    }
    let result = (|| -> std::io::Result<()> {
        use std::io::Write;
        let size =
            dvda_image::geometry::Dimensions::new(720, 576).map_err(std::io::Error::other)?;
        let image = dvda_image::raster::Raster::solid(size, [0; 4])?;
        let file = fs::File::create(path)?;
        let mut output = std::io::BufWriter::new(file);
        dvda_image::codec::write_png(&image, &mut output)?;
        output.flush()?;
        if callbacks.cancelled() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::Interrupted,
                "Build cancelled",
            ));
        }
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(path);
    }
    result.map_err(|error| error.to_string())
}

fn require_frame(path: &Path, callbacks: &mut dyn Callbacks) -> Result<(), String> {
    if callbacks.cancelled() {
        return Err("Build cancelled".into());
    }
    let file = fs::File::open(path).map_err(|error| error.to_string())?;
    let (dimensions, _) = dvda_image::codec::metadata(std::io::BufReader::new(file))
        .map_err(|error| format!("Could not decode menu image {}: {error}", path.display()))?;
    if callbacks.cancelled() {
        return Err("Build cancelled".into());
    }
    if dimensions.width() != 720 || dimensions.height() != 576 {
        return Err(format!(
            "Menu image has invalid dimensions: {}",
            path.display()
        ));
    }
    Ok(())
}

struct AbortableCallbacks<'a> {
    inner: &'a mut dyn Callbacks,
    abort: &'a std::sync::atomic::AtomicBool,
}

impl Callbacks for AbortableCallbacks<'_> {
    fn emit(&mut self, stream: i32, text: &str) {
        self.inner.emit(stream, text);
    }

    fn cancelled(&mut self) -> bool {
        self.abort.load(std::sync::atomic::Ordering::Acquire) || self.inner.cancelled()
    }
}

struct BackgroundTask {
    key: Option<PathBuf>,
    output: PathBuf,
}

enum BackgroundOutcome {
    Ready,
    Failed(String),
    Cancelled,
}

fn page_album(page: &Value) -> &str {
    page.get("Album")
        .and_then(Value::as_str)
        .unwrap_or_default()
}

fn run_unique_backgrounds(
    tasks: &[BackgroundTask],
    dim: u8,
    images: &DecodedImages,
    callbacks: &mut dyn Callbacks,
) -> Result<(), String> {
    use std::sync::atomic::{AtomicBool, Ordering};

    let abort = AtomicBool::new(false);
    let workers = crate::options::worker_count(tasks.len()).min(4);
    let outcomes = crate::parallel::map_with_workers(
        tasks,
        workers,
        callbacks,
        "Build cancelled",
        |_, task, worker_callbacks| -> BackgroundOutcome {
            if abort.load(Ordering::Acquire) || worker_callbacks.cancelled() {
                return BackgroundOutcome::Cancelled;
            }
            let mut guarded = AbortableCallbacks {
                inner: worker_callbacks,
                abort: &abort,
            };
            match write_background_cached(
                task.key.as_deref(),
                &task.output,
                dim,
                &mut guarded,
                images,
            )
            .and_then(|()| require_frame(&task.output, &mut guarded))
            {
                Ok(()) => BackgroundOutcome::Ready,
                Err(_) if worker_callbacks.cancelled() || abort.load(Ordering::Acquire) => {
                    BackgroundOutcome::Cancelled
                }
                Err(error) => {
                    abort.store(true, Ordering::Release);
                    BackgroundOutcome::Failed(error)
                }
            }
        },
        |_, _, _| {},
    )?;
    for outcome in &outcomes {
        if let BackgroundOutcome::Failed(error) = outcome {
            return Err(error.clone());
        }
    }
    if outcomes
        .iter()
        .any(|outcome| matches!(outcome, BackgroundOutcome::Cancelled))
    {
        return Err("Build cancelled".into());
    }
    Ok(())
}

#[expect(
    clippy::too_many_arguments,
    reason = "Keep background preparation parameters explicit"
)]
fn prepare_backgrounds(
    pages: &[Value],
    covers: &HashMap<String, Option<PathBuf>>,
    directory: &Path,
    dim: u8,
    images: &DecodedImages,
    callbacks: &mut dyn Callbacks,
    completed: &mut u64,
    progress_total: u64,
) -> Result<Vec<PathBuf>, String> {
    if callbacks.cancelled() {
        return Err("Build cancelled".into());
    }
    let mut unique_index = HashMap::<Option<PathBuf>, usize>::new();
    let mut unique_tasks = Vec::<BackgroundTask>::new();
    let mut page_entries = Vec::with_capacity(pages.len());
    for (index, page) in pages.iter().enumerate() {
        let album = page_album(page);
        let output = directory.join(format!("bg{index}.jpg"));
        let key = covers
            .get(album)
            .and_then(Option::as_deref)
            .map(Path::to_path_buf);
        let slot = *unique_index.entry(key.clone()).or_insert_with(|| {
            unique_tasks.push(BackgroundTask {
                key,
                output: output.clone(),
            });
            unique_tasks.len() - 1
        });
        page_entries.push((album, output, slot));
    }

    run_unique_backgrounds(&unique_tasks, dim, images, callbacks)?;

    let mut copied_first = vec![false; unique_tasks.len()];
    let mut backgrounds = Vec::with_capacity(page_entries.len());
    for (index, (album, output, slot)) in page_entries.into_iter().enumerate() {
        if callbacks.cancelled() {
            return Err("Build cancelled".into());
        }
        if copied_first[slot] {
            fs::copy(&unique_tasks[slot].output, &output).map_err(|error| error.to_string())?;
            require_frame(&output, callbacks)?;
        } else {
            copied_first[slot] = true;
        }
        callbacks.emit(
            1,
            &format!(
                "[menu-cover] background {}/{} {album}",
                index + 1,
                pages.len()
            ),
        );
        backgrounds.push(output);
        *completed += 1;
        callbacks.progress(*completed, progress_total);
    }
    Ok(backgrounds)
}

struct StillTask {
    cover: PathBuf,
    output: PathBuf,
}

enum StillEntry<'a> {
    Missing(&'a str),
    Cover { album: &'a str, slot: usize },
}

enum StillOutcome {
    Ready(String),
    Failed(String),
    Cancelled,
}

fn run_unique_stills(
    tasks: &[StillTask],
    images: &DecodedImages,
    callbacks: &mut dyn Callbacks,
) -> Result<Vec<StillOutcome>, String> {
    let workers = crate::options::worker_count(tasks.len()).min(4);
    let outcomes = crate::parallel::map_with_workers(
        tasks,
        workers,
        callbacks,
        "Build cancelled",
        |_, task, worker_callbacks| -> StillOutcome {
            match write_still_cached(&task.cover, &task.output, worker_callbacks, images)
                .and_then(|()| require_frame(&task.output, worker_callbacks))
            {
                Ok(()) => StillOutcome::Ready(task.output.to_string_lossy().into_owned()),
                Err(reason) => {
                    let _ = fs::remove_file(&task.output);
                    if worker_callbacks.cancelled() {
                        StillOutcome::Cancelled
                    } else {
                        StillOutcome::Failed(reason)
                    }
                }
            }
        },
        |_, _, _| {},
    )?;
    if callbacks.cancelled()
        || outcomes
            .iter()
            .any(|outcome| matches!(outcome, StillOutcome::Cancelled))
    {
        return Err("Build cancelled".into());
    }
    Ok(outcomes)
}

#[expect(
    clippy::too_many_arguments,
    reason = "Keep still-picture preparation parameters explicit"
)]
fn prepare_stills(
    pages: &[Value],
    covers: &HashMap<String, Option<PathBuf>>,
    directory: &Path,
    images: &DecodedImages,
    callbacks: &mut dyn Callbacks,
    diagnostics: &mut Vec<Value>,
    completed: &mut u64,
    progress_total: u64,
) -> Result<Vec<String>, String> {
    use std::collections::HashSet;

    if callbacks.cancelled() {
        return Err("Build cancelled".into());
    }
    let still_total = covers.values().filter(|cover| cover.is_some()).count();
    let mut seen = HashSet::<&str>::new();
    let mut album_order = Vec::new();
    let mut tasks = Vec::<StillTask>::new();
    for (index, page) in pages.iter().enumerate() {
        let album = page_album(page);
        if !seen.insert(album) {
            continue;
        }
        if let Some(cover) = covers.get(album).and_then(Option::as_deref) {
            tasks.push(StillTask {
                cover: cover.to_path_buf(),
                output: directory.join(format!("still{index}.jpg")),
            });
            album_order.push(StillEntry::Cover {
                album,
                slot: tasks.len() - 1,
            });
        } else {
            album_order.push(StillEntry::Missing(album));
        }
    }

    let outcomes = run_unique_stills(&tasks, images, callbacks)?;

    let mut still_by_album = HashMap::<String, String>::with_capacity(album_order.len());
    let mut still_completed = 0usize;
    for entry in album_order {
        match entry {
            StillEntry::Missing(album) => {
                still_by_album.insert(album.to_owned(), String::new());
            }
            StillEntry::Cover { album, slot } => match &outcomes[slot] {
                StillOutcome::Ready(output) => {
                    still_by_album.insert(album.to_owned(), output.clone());
                    still_completed += 1;
                    callbacks.emit(
                        1,
                        &format!("[menu-cover] still {still_completed}/{still_total} {album}"),
                    );
                }
                StillOutcome::Failed(reason) => {
                    diagnostics.push(json!({"Severity":1,"Code":"MENU_STILL_FAILED","Message":format!("生成专辑 {album} 的播放静图失败: {reason}")}));
                    still_by_album.insert(album.to_owned(), String::new());
                }
                StillOutcome::Cancelled => return Err("Build cancelled".into()),
            },
        }
        *completed += 1;
        callbacks.progress(*completed, progress_total);
    }

    let mut still_pictures = Vec::new();
    for page in pages {
        let count = page
            .get("Tracks")
            .and_then(Value::as_array)
            .map_or(0, Vec::len);
        still_pictures.extend(std::iter::repeat_n(
            still_by_album
                .get(page_album(page))
                .cloned()
                .unwrap_or_default(),
            count,
        ));
    }
    Ok(still_pictures)
}

fn page_cover(
    page: &Value,
    source_documents: &std::collections::BTreeMap<String, String>,
) -> Option<PathBuf> {
    let source = page
        .get("Tracks")
        .and_then(Value::as_array)
        .and_then(|tracks| tracks.first())
        .map(menu_source_path)?;
    let parent = Path::new(source).parent()?;
    if source_documents.is_empty() {
        return find_cover(parent);
    }
    cover_candidates(parent).find_map(|path| {
        source_documents
            .get(path.to_string_lossy().as_ref())
            .map(PathBuf::from)
    })
}

fn find_cover(directory: &Path) -> Option<PathBuf> {
    cover_candidates(directory).find(|path| path.is_file())
}

pub(crate) fn cover_candidates(directory: &Path) -> impl Iterator<Item = PathBuf> + '_ {
    ["jpg", "jpeg", "png", "webp"]
        .into_iter()
        .map(|extension| directory.join(format!("cover.{extension}")))
}

fn resolve_font(configured: &str, binary_directory: &Path) -> String {
    let configured = configured.trim();
    if configured.is_empty() {
        return String::new();
    }
    let candidate = PathBuf::from(configured);
    if candidate.is_file() {
        return author_font_path(&candidate);
    }
    // Preserve the regional alias so Rust can select the correct TTC face.
    if configured.starts_with("DVDA-") {
        return configured.to_owned();
    }
    let fonts = binary_directory.join("fonts");
    if let Ok(entries) = fs::read_dir(&fonts) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_file()
                && path.extension().is_some_and(|extension| {
                    matches!(
                        extension.to_string_lossy().to_ascii_lowercase().as_str(),
                        "ttc" | "otf" | "ttf"
                    )
                })
                && (path
                    .file_stem()
                    .is_some_and(|stem| stem.to_string_lossy().eq_ignore_ascii_case(configured))
                    || configured.starts_with("DVDA-"))
            {
                return author_font_path(&path);
            }
        }
    }
    configured.to_owned()
}

#[cfg(windows)]
fn author_font_path(path: &Path) -> String {
    use std::{
        ffi::{OsStr, OsString},
        os::windows::ffi::{OsStrExt, OsStringExt},
    };

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetShortPathNameW(long_path: *const u16, short_path: *mut u16, capacity: u32) -> u32;
    }

    let wide: Vec<u16> = OsStr::new(path)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let mut capacity = 260u32;
    loop {
        let mut buffer = vec![0u16; capacity as usize];
        // The author passes this value into an unquoted image command. A short
        // path keeps the existing author ABI usable for repositories in paths
        // such as "Visual Studio Code" without adding shell quoting rules.
        // SAFETY: `wide` is a NUL-terminated UTF-16 path and `buffer` provides
        // `capacity` writable UTF-16 units.
        let length = unsafe { GetShortPathNameW(wide.as_ptr(), buffer.as_mut_ptr(), capacity) };
        if length == 0 {
            return path.to_string_lossy().into_owned();
        }
        if length < capacity {
            return OsString::from_wide(&buffer[..length as usize])
                .to_string_lossy()
                .into_owned();
        }
        capacity = length.saturating_add(1);
        if capacity > 32 * 1024 {
            return path.to_string_lossy().into_owned();
        }
    }
}

#[cfg(not(windows))]
fn author_font_path(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn menu_pages(tracks: &[Value], albums: &[String], row_cap: usize) -> Result<Vec<Value>, String> {
    if tracks.len() != albums.len() {
        return Err("Track and album lists must have equal lengths".into());
    }
    let mut result = Vec::new();
    let mut block_start = 0;
    while block_start < tracks.len() {
        let album = &albums[block_start];
        let mut block_end = block_start + 1;
        while block_end < albums.len() && albums[block_end] == *album {
            block_end += 1;
        }
        let mut page_start = block_start;
        let mut continuation = false;
        while page_start < block_end {
            let page_end = (page_start + row_cap).min(block_end);
            result.push(json!({
                "Album":album,
                "StartTrackIndex":page_start,
                "EndTrackIndex":page_end,
                "Continuation":continuation,
                "Tracks":tracks[page_start..page_end].to_vec()
            }));
            continuation = true;
            page_start = page_end;
        }
        block_start = block_end;
    }
    Ok(result)
}

/// Source path that identifies the album for menu grouping and covers.
///
/// An ALAC repair writes an internal `build/alacfix/...` copy into `src`; the
/// manifest's `orig_src` keeps the user's album folder. Audio reads keep using
/// `SourcePath`, while menus use this identity path. Old manifests without
/// `orig_src` keep the original `SourcePath` behavior.
fn menu_source_path(track: &Value) -> &str {
    track
        .get("OriginalSourcePath")
        .and_then(Value::as_str)
        .filter(|value| !value.trim().is_empty())
        .or_else(|| track.get("SourcePath").and_then(Value::as_str))
        .unwrap_or_default()
}

fn album_of(track: &Value) -> String {
    let source = menu_source_path(track)
        .replace('\\', "/")
        .trim_end_matches('/')
        .to_owned();
    let Some(slash) = source.rfind('/') else {
        return track["Album"].as_str().unwrap_or_default().to_owned();
    };
    if slash == 0 {
        return track["Album"].as_str().unwrap_or_default().to_owned();
    }
    let parent = source[..slash].trim_end_matches('/');
    let Some(parent_slash) = parent.rfind('/') else {
        return track["Album"].as_str().unwrap_or_default().to_owned();
    };
    let name = &parent[parent_slash + 1..];
    if name.is_empty() {
        track["Album"].as_str().unwrap_or_default().to_owned()
    } else {
        name.to_owned()
    }
}

fn basename(value: &str) -> String {
    value
        .replace('\\', "/")
        .trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or_default()
        .to_owned()
}

fn album_labels(albums: &[String]) -> HashMap<String, String> {
    let distinct: Vec<String> = unique(albums.to_vec());
    let mut short_groups: HashMap<String, Vec<String>> = HashMap::new();
    for album in &distinct {
        short_groups
            .entry(short_album_text(album, 24))
            .or_default()
            .push(album.clone());
    }
    distinct
        .into_iter()
        .map(|album| {
            let short = short_album_text(&album, 24);
            if short_groups.get(&short).map_or(0, Vec::len) == 1 {
                return (album, short);
            }
            let qualifier = bracket_contents(&album)
                .into_iter()
                .find(|value| !is_generic_qualifier(value));
            (
                album,
                qualifier.map_or(short.clone(), |value| format!("{short} [{value}]")),
            )
        })
        .collect()
}

fn short_album_text(value: &str, maximum: usize) -> String {
    let index = value
        .char_indices()
        .find(|(_, character)| matches!(character, '(' | '[' | '（' | '【'))
        .map_or(value.len(), |(index, _)| index);
    let mut output = value[..index]
        .trim()
        .trim_end_matches(['-', '–', '—'])
        .trim()
        .to_owned();
    if output.is_empty() {
        value.clone_into(&mut output);
    }
    from_units(&units(&output).into_iter().take(maximum).collect::<Vec<_>>())
}

fn bracket_contents(value: &str) -> Vec<String> {
    let opening = ['(', '[', '（', '【'];
    let closing = [')', ']', '）', '】'];
    let mut output = Vec::new();
    let mut chars = value.char_indices();
    while let Some((start, character)) = chars.next() {
        let Some(index) = opening.iter().position(|candidate| *candidate == character) else {
            continue;
        };
        let end_character = closing[index];
        if let Some((end, _)) = chars.find(|(_, candidate)| *candidate == end_character) {
            let value = value[start + character.len_utf8()..end].trim();
            output.push(value.to_owned());
        }
    }
    output
}

fn is_generic_qualifier(value: &str) -> bool {
    let trimmed = value.trim_start();
    trimmed.starts_with("游戏《") || trimmed.starts_with("游戏<")
}

fn sanitize_record(value: &str, changed: &mut Vec<String>) -> String {
    let result = sanitize(Value::String(value.to_owned())).unwrap_or(Value::Null);
    let changed_value = result["Changed"].as_bool().unwrap_or(false);
    if changed_value {
        changed.push(value.to_owned());
    }
    result["Value"].as_str().unwrap_or_default().to_owned()
}

fn truncate_value(value: &str, font_size: i64, budget: i64) -> String {
    truncate(json!({"Value":value,"FontSize":font_size,"Budget":budget}))
        .unwrap_or(Value::Null)
        .as_str()
        .unwrap_or_default()
        .to_owned()
}

fn unique(values: Vec<String>) -> Vec<String> {
    let mut output = Vec::new();
    for value in values {
        if !output.contains(&value) {
            output.push(value);
        }
    }
    output
}

/// # Errors
/// Requires numeric `StandardDeviation` and `Colors` fields.
#[allow(
    clippy::needless_pass_by_value,
    reason = "Public JSON dispatcher accepts an owned request without changing its shared operation signature"
)]
pub fn visual_near_solid(request: Value) -> Result<Value, String> {
    let standard_deviation = request["StandardDeviation"]
        .as_f64()
        .ok_or("Missing StandardDeviation")?;
    let colors = request["Colors"].as_f64().ok_or("Missing Colors")?;
    Ok(json!(colors <= 50.0 || standard_deviation <= 1.0))
}

/// # Errors
/// Returns an error unless the request is a numeric background mean.
#[allow(
    clippy::needless_pass_by_value,
    reason = "Public JSON dispatcher accepts an owned request without changing its shared operation signature"
)]
pub fn visual_background_invalid(request: Value) -> Result<Value, String> {
    let mean = request.as_f64().ok_or("Expected background mean")?;
    Ok(json!(mean > 160.0))
}

/// # Errors
/// Returns an error unless the request is a numeric thumbnail mean.
#[allow(
    clippy::needless_pass_by_value,
    reason = "Public JSON dispatcher accepts an owned request without changing its shared operation signature"
)]
pub fn visual_thumbnail_missing(request: Value) -> Result<Value, String> {
    let mean = request.as_f64().ok_or("Expected thumbnail mean")?;
    Ok(json!(mean <= 3.0))
}

/// # Errors
/// Requires numeric `Maximum` and `Mean` fields.
#[allow(
    clippy::needless_pass_by_value,
    reason = "Public JSON dispatcher accepts an owned request without changing its shared operation signature"
)]
pub fn visual_label_missing(request: Value) -> Result<Value, String> {
    let maximum = request["Maximum"].as_f64().ok_or("Missing label maximum")?;
    let mean = request["Mean"].as_f64().ok_or("Missing label mean")?;
    Ok(json!(maximum <= 200.0 || mean > 200.0))
}

/// # Errors
/// Requires `i64` album count, page index, and per-page count fields, and rejects
/// a non-positive per-page count.
#[allow(
    clippy::needless_pass_by_value,
    reason = "Public JSON dispatcher accepts an owned request without changing its shared operation signature"
)]
pub fn visual_expected_index_cells(request: Value) -> Result<Value, String> {
    let album_count = request["AlbumCount"]
        .as_i64()
        .ok_or("Missing album count")?;
    let page_index = request["PageIndex"].as_i64().ok_or("Missing page index")?;
    let per_page = request["PerPage"]
        .as_i64()
        .ok_or("Missing per-page count")?;
    if per_page < 1 {
        return Err("Per-page count must be positive".into());
    }
    Ok(json!(
        (album_count - page_index * per_page).clamp(0, per_page)
    ))
}

fn finite_number(value: &str) -> Option<f64> {
    // Invariant NumberStyles.Float accepts ASCII numeric whitespace and trailing NULs.
    let parsed = value
        .trim_end_matches('\0')
        .trim_matches(|c: char| c == ' ' || ('\t'..='\r').contains(&c))
        .parse::<f64>()
        .ok()?;
    parsed.is_finite().then_some(parsed)
}

/// # Errors
/// Rejects a non-string request. Missing, duplicate, or malformed frame records
/// return JSON null instead of an error.
#[allow(
    clippy::needless_pass_by_value,
    reason = "Public JSON dispatcher accepts an owned request without changing its shared operation signature"
)]
pub fn parse_batch_frame_stats(request: Value) -> Result<Value, String> {
    let output = request.as_str().ok_or("Expected ImageMagick output")?;
    let lines: Vec<&str> = output
        .split('\n')
        .filter(|line| !line.is_empty())
        .map(|line| line.trim_end_matches('\r'))
        .filter(|line| line.starts_with("F|"))
        .collect();
    if lines.len() != 1 {
        return Ok(Value::Null);
    }
    let fields: Vec<&str> = lines[0].split('|').collect();
    if fields.len() != 4 {
        return Ok(Value::Null);
    }
    let Some(mean) = finite_number(fields[1]) else {
        return Ok(Value::Null);
    };
    let Some(deviation) = finite_number(fields[2]) else {
        return Ok(Value::Null);
    };
    let Some(colors) = finite_number(fields[3]) else {
        return Ok(Value::Null);
    };
    Ok(json!([mean, deviation, colors]))
}

/// # Errors
/// Requires an `i64` `Expected` count and a boolean `Succeeded` flag. Missing or
/// invalid image-statistics records are reported in the returned issue lists.
#[allow(
    clippy::needless_pass_by_value,
    reason = "Public JSON dispatcher accepts an owned request without changing its shared operation signature"
)]
pub fn parse_index_batch(request: Value) -> Result<Value, String> {
    fn valid(
        records: &HashMap<(String, i64), Vec<String>>,
        duplicates: &HashSet<(String, i64)>,
        succeeded: bool,
        kind: &str,
        index: i64,
        count: usize,
    ) -> Option<(f64, f64)> {
        if !succeeded || duplicates.contains(&(kind.to_owned(), index)) {
            return None;
        }
        let fields = records.get(&(kind.to_owned(), index))?;
        if fields.len() != count {
            return None;
        }
        let first = finite_number(&fields[2])?;
        let second = if count == 3 {
            0.0
        } else {
            finite_number(&fields[3])?
        };
        Some((first, second))
    }

    let output = text(&request, "Output");
    let expected = request["Expected"]
        .as_i64()
        .ok_or("Missing expected cell count")?;
    let succeeded = request["Succeeded"]
        .as_bool()
        .ok_or("Missing success flag")?;
    let mut records = HashMap::<(String, i64), Vec<String>>::new();
    let mut duplicates = HashSet::<(String, i64)>::new();
    for line in output
        .split('\n')
        .filter(|line| !line.is_empty())
        .map(|line| line.trim_end_matches('\r'))
    {
        let mut fields: Vec<String> = line.split('|').map(str::to_owned).collect();
        if fields.len() > 1 {
            let trimmed_len = fields[1].trim_end_matches('\0').len();
            fields[1].truncate(trimmed_len);
        }
        if fields.len() < 3
            || !matches!(fields[0].as_str(), "B" | "T" | "L")
            || fields[1].is_empty()
            || !fields[1]
                .chars()
                .all(|character| character.is_ascii_digit())
        {
            continue;
        }
        let Ok(index) = fields[1].parse::<i32>().map(i64::from) else {
            continue;
        };
        if !(1..=expected).contains(&index) {
            continue;
        }
        let key = (fields[0].clone(), index);
        if records.insert(key.clone(), fields).is_some() {
            duplicates.insert(key);
        }
    }

    let mut background = Vec::new();
    let mut thumbnail = Vec::new();
    let mut label = Vec::new();
    if expected > 0 {
        for index in 1..=expected {
            match valid(&records, &duplicates, succeeded, "B", index, 3) {
                Some((value, _)) if value <= 160.0 => {}
                _ => background.push(index),
            }
            match valid(&records, &duplicates, succeeded, "T", index, 3) {
                Some((value, _)) if value > 3.0 => {}
                _ => thumbnail.push(index),
            }
            match valid(&records, &duplicates, succeeded, "L", index, 4) {
                Some((maximum, mean)) if maximum > 200.0 && mean <= 200.0 => {}
                _ => label.push(index),
            }
        }
    }
    Ok(json!({
        "Background": background,
        "Thumbnail": thumbnail,
        "Label": label,
    }))
}

/// # Errors
/// Requires string `Output` and boolean `Succeeded`/`NeedsArrow` fields.
/// Malformed or missing statistics are represented by the returned checks.
#[allow(
    clippy::needless_pass_by_value,
    reason = "Public JSON dispatcher accepts an owned request without changing its shared operation signature"
)]
pub fn parse_overlay_batch(request: Value) -> Result<Value, String> {
    let output = request["Output"].as_str().ok_or("Missing overlay output")?;
    let succeeded = request["Succeeded"]
        .as_bool()
        .ok_or("Missing success flag")?;
    let needs_arrow = request["NeedsArrow"]
        .as_bool()
        .ok_or("Missing arrow flag")?;
    let mut values = HashMap::new();
    let mut invalid = HashSet::new();
    if succeeded {
        for line in output.split('\n').filter(|line| !line.is_empty()) {
            let parts: Vec<_> = line.trim_end_matches('\r').split('|').collect();
            let kind = parts[0];
            if !matches!(kind, "N" | "H" | "A") {
                continue;
            }
            let value = (parts.len() == 2)
                .then(|| finite_number(parts[1]))
                .flatten();
            match value {
                Some(value) if !values.contains_key(kind) => {
                    values.insert(kind, value);
                }
                _ => {
                    invalid.insert(kind);
                }
            }
        }
    }
    let get = |kind| {
        if invalid.contains(kind) {
            None
        } else {
            values.get(kind).copied()
        }
    };
    Ok(json!({
        "Normal": get("N"),
        "Highlighted": get("H"),
        "Arrow": if needs_arrow { get("A") } else { None },
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unique_temp_directory(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "dvda-menu-{name}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ))
    }

    #[test]
    fn repaired_alac_track_keeps_the_original_album_and_cover() {
        let root = unique_temp_directory("orig-source");
        let album = root.join("Music/EP");
        fs::create_dir_all(&album).unwrap();
        let cover = album.join("cover.jpg");
        fs::write(&cover, b"cover").unwrap();
        let repaired = root.join("build/alacfix/02.m4a");
        let repaired_track = json!({
            "Title": "02",
            "SourcePath": repaired,
            "OriginalSourcePath": album.join("02.m4a"),
            "Album": "EP"
        });
        let normal_track = json!({
            "Title": "01",
            "SourcePath": album.join("01.m4a"),
            "Album": "EP"
        });
        let planned = plan(json!({
            "Disc": {"Groups": [{"Tracks": [repaired_track, normal_track]}]},
            "MenuTracksPerPage": 12,
            "MenuIndexMinimumAlbums": 0,
            "Title": "Test"
        }))
        .unwrap();
        assert_eq!(planned["AlbumPageCount"], 1, "{planned}");
        assert_eq!(planned["TrackCount"], 2, "{planned}");
        let page = &planned["AlbumPages"][0];
        assert_eq!(page["Album"], "EP", "{planned}");
        assert_eq!(
            page_cover(page, &std::collections::BTreeMap::new()),
            Some(cover.clone())
        );
        let documents = [(
            album.join("cover.jpg").to_string_lossy().into_owned(),
            cover.to_string_lossy().into_owned(),
        )]
        .into_iter()
        .collect();
        assert_eq!(page_cover(page, &documents), Some(cover));
        // Old manifests have no orig_src; the legacy SourcePath behavior stays.
        assert_eq!(
            album_of(&json!({"SourcePath": repaired, "Album": "EP"})),
            "alacfix"
        );
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn menu_asset_source_accepts_existing_assets_for_both_layouts() {
        let directory = unique_temp_directory("on-disk");
        fs::create_dir_all(directory.join("menu")).unwrap();
        assert_eq!(menu_asset_source(&directory, true), MenuAssetSource::OnDisk);
        assert_eq!(
            menu_asset_source(&directory, false),
            MenuAssetSource::OnDisk
        );
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn menu_asset_source_reports_missing_only_when_on_disk_is_required() {
        // An existing author_source directory without a menu child models the
        // Android runtime/data fallback resolved by app.rs: it must not become
        // MENU_DATA_MISSING for layouts that embed the assets.
        let directory = unique_temp_directory("missing");
        fs::create_dir_all(&directory).unwrap();
        let expected = directory.join("menu");
        assert_eq!(
            menu_asset_source(&directory, true),
            MenuAssetSource::Missing(expected.clone())
        );
        assert_eq!(
            menu_asset_source(&directory, false),
            MenuAssetSource::Embedded
        );
        let mut diagnostics = Vec::new();
        check_menu_assets(menu_asset_source(&directory, false), &mut diagnostics);
        assert_eq!(diagnostics, [] as [Value; 0]);
        check_menu_assets(menu_asset_source(&directory, true), &mut diagnostics);
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0]["Severity"], 2);
        assert_eq!(diagnostics[0]["Code"], "MENU_DATA_MISSING");
        assert_eq!(
            diagnostics[0]["Message"].as_str().unwrap(),
            format!("找不到 dvda-author 菜单素材目录: {}", expected.display())
        );
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn menu_asset_layout_is_explicit_per_platform() {
        #[cfg(windows)]
        assert!(menu_assets_are_on_disk());
        #[cfg(not(windows))]
        assert!(!menu_assets_are_on_disk());
    }

    #[test]
    #[ignore = "requires DVDA_TEST_COVER_ROOT with external album cover.jpg files"]
    fn external_large_cover_stills() {
        struct Quiet;
        impl Callbacks for Quiet {
            fn emit(&mut self, _: i32, _: &str) {}
            fn cancelled(&mut self) -> bool {
                false
            }
        }
        let root = std::env::var_os("DVDA_TEST_COVER_ROOT").expect("DVDA_TEST_COVER_ROOT");
        let output =
            std::env::temp_dir().join(format!("dvda-cover-still-{}.jpg", std::process::id()));
        let mut count = 0;
        for entry in fs::read_dir(root).unwrap() {
            let cover = entry.unwrap().path().join("cover.jpg");
            if !cover.is_file() {
                continue;
            }
            write_still(&cover, &output, &mut Quiet)
                .unwrap_or_else(|error| panic!("{}: {error}", cover.display()));
            require_frame(&output, &mut Quiet).unwrap();
            fs::remove_file(&output).unwrap();
            count += 1;
        }
        assert!(count > 0);
        eprintln!("Validated {count} complete playback stills");
    }

    #[test]
    fn blank_is_transparent_and_cancelled_write_leaves_no_file() {
        struct Cancellation {
            checks: usize,
            cancel_at: usize,
        }
        impl Callbacks for Cancellation {
            fn emit(&mut self, _: i32, _: &str) {}
            fn cancelled(&mut self) -> bool {
                self.checks += 1;
                self.checks >= self.cancel_at
            }
        }
        let path = std::env::temp_dir().join(format!("dvda-rust-blank-{}.png", std::process::id()));
        let mut callbacks = Cancellation {
            checks: 0,
            cancel_at: usize::MAX,
        };
        write_blank(&path, &mut callbacks).unwrap();
        require_frame(&path, &mut callbacks).unwrap();
        let still = path.with_extension("jpg");
        write_still(&path, &still, &mut callbacks).unwrap();
        require_frame(&still, &mut callbacks).unwrap();
        fs::remove_file(&still).unwrap();
        let mut cancel_still = Cancellation {
            checks: 0,
            cancel_at: 5,
        };
        assert!(write_still(&path, &still, &mut cancel_still).is_err());
        assert!(!still.exists());
        write_background(None, &still, 20, &mut callbacks).unwrap();
        require_frame(&still, &mut callbacks).unwrap();
        let background =
            dvda_image::codec::decode(std::io::BufReader::new(fs::File::open(&still).unwrap()))
                .unwrap();
        assert!(
            background
                .rgba()
                .as_chunks::<4>()
                .0
                .iter()
                .all(|pixel| *pixel == [0, 0, 0, 255])
        );
        let existing = fs::read(&still).unwrap();
        let missing = path.with_extension("missing");
        assert!(write_background(Some(&missing), &still, 20, &mut callbacks).is_err());
        assert_eq!(fs::read(&still).unwrap(), existing);
        fs::remove_file(&still).unwrap();
        let mut cancel_background = Cancellation {
            checks: 0,
            cancel_at: 5,
        };
        assert!(write_background(Some(&path), &still, 20, &mut cancel_background).is_err());
        assert!(!still.exists());
        let image =
            dvda_image::codec::decode(std::io::BufReader::new(fs::File::open(&path).unwrap()))
                .unwrap();
        assert_eq!(
            image.dimensions(),
            dvda_image::geometry::Dimensions::new(720, 576).unwrap()
        );
        assert!(
            image
                .rgba()
                .as_chunks::<4>()
                .0
                .iter()
                .all(|pixel| pixel[3] == 0)
        );
        fs::remove_file(&path).unwrap();
        let small = dvda_image::raster::Raster::solid(
            dvda_image::geometry::Dimensions::new(1, 1).unwrap(),
            [0; 4],
        )
        .unwrap();
        dvda_image::codec::write_png(&small, fs::File::create(&path).unwrap()).unwrap();
        assert!(require_frame(&path, &mut callbacks).is_err());
        fs::write(&path, b"invalid PNG").unwrap();
        assert!(require_frame(&path, &mut callbacks).is_err());
        fs::remove_file(&path).unwrap();
        let mut callbacks = Cancellation {
            checks: 0,
            cancel_at: 2,
        };
        assert!(write_blank(&path, &mut callbacks).is_err());
        assert!(!path.exists());
    }

    #[test]
    fn cover_geometry_preserves_aspect_and_centers_padding() {
        let source = dvda_image::raster::Raster::solid(
            dvda_image::geometry::Dimensions::new(400, 200).unwrap(),
            [40, 120, 200, 255],
        )
        .unwrap();
        let mut callbacks = crate::pcm::NoEvents;
        let framed = cover_frame(&source, &mut callbacks).unwrap();
        assert_eq!(
            framed.dimensions(),
            dvda_image::geometry::Dimensions::new(720, 576).unwrap()
        );
        let pixels: Vec<_> = framed
            .rgba()
            .as_chunks::<4>()
            .0
            .as_chunks::<720>()
            .0
            .iter()
            .collect();
        assert!(pixels[0].iter().all(|pixel| *pixel == [0, 0, 0, 255]));
        assert!(pixels[575].iter().all(|pixel| *pixel == [0, 0, 0, 255]));
        assert!(
            pixels[288]
                .iter()
                .all(|pixel| *pixel == [40, 120, 200, 255])
        );
        assert_eq!(pixels[0].len(), pixels[575].len());
    }

    #[test]
    fn menu_background_fills_the_frame_without_letterboxing() {
        let root = std::env::temp_dir().join(format!(
            "dvda-menu-fill-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&root).unwrap();
        let input = root.join("input.png");
        let output = root.join("background.jpg");
        let source = dvda_image::raster::Raster::solid(
            dvda_image::geometry::Dimensions::new(400, 200).unwrap(),
            [40, 120, 200, 255],
        )
        .unwrap();
        dvda_image::codec::write_png(&source, fs::File::create(&input).unwrap()).unwrap();
        write_background(Some(&input), &output, 0, &mut crate::pcm::NoEvents).unwrap();
        let image =
            dvda_image::codec::decode(std::io::BufReader::new(fs::File::open(&output).unwrap()))
                .unwrap();
        assert_eq!(
            image.dimensions(),
            dvda_image::geometry::Dimensions::new(720, 576).unwrap()
        );
        assert!(image.rgba().as_chunks::<4>().0.iter().all(|pixel| {
            pixel
                .iter()
                .zip([40, 120, 200, 255])
                .all(|(actual, expected)| actual.abs_diff(expected) <= 2)
        }));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn cached_menu_images_match_direct_pixel_pipelines() {
        use dvda_image::{
            geometry::{Dimensions, ResizeMode},
            raster::Raster,
        };
        let root = std::env::temp_dir().join(format!(
            "dvda-menu-cache-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&root).unwrap();
        let input = root.join("input.png");
        let size = Dimensions::new(73, 129).unwrap();
        let pixels = (0i32..73 * 129).flat_map(i32::to_le_bytes).collect();
        let source = Raster::from_rgba(size, pixels).unwrap();
        dvda_image::codec::write_png(&source, fs::File::create(&input).unwrap()).unwrap();
        let frame = Dimensions::new(720, 576).unwrap();
        let images = DecodedImages::default();

        let mut expected = source
            .resized(frame, ResizeMode::Fill)
            .unwrap()
            .centered_extent(frame, [0, 0, 0, 255])
            .unwrap();
        expected.dim(20);
        let mut encoded = Vec::new();
        dvda_image::codec::write_jpeg(&expected, &mut encoded, 88, [0; 3]).unwrap();
        let expected = dvda_image::codec::decode(std::io::Cursor::new(encoded)).unwrap();
        let background = root.join("background.jpg");
        write_background_cached(
            Some(&input),
            &background,
            20,
            &mut crate::pcm::NoEvents,
            &images,
        )
        .unwrap();
        let actual = dvda_image::codec::decode(std::io::BufReader::new(
            fs::File::open(&background).unwrap(),
        ))
        .unwrap();
        assert_eq!(actual.rgba(), expected.rgba());

        let expected = cover_frame(&source, &mut crate::pcm::NoEvents).unwrap();
        let mut encoded = Vec::new();
        dvda_image::codec::write_jpeg(&expected, &mut encoded, 92, [0; 3]).unwrap();
        let expected = dvda_image::codec::decode(std::io::Cursor::new(encoded)).unwrap();
        let still = root.join("still.jpg");
        write_still_cached(&input, &still, &mut crate::pcm::NoEvents, &images).unwrap();
        let actual =
            dvda_image::codec::decode(std::io::BufReader::new(fs::File::open(&still).unwrap()))
                .unwrap();
        assert_eq!(actual.rgba(), expected.rgba());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn parses_single_frame_statistics_and_rejects_non_finite_values() {
        assert_eq!(
            parse_batch_frame_stats(Value::String("F|1.5|2.5|3\r\n".into())).unwrap(),
            json!([1.5, 2.5, 3.0])
        );
        assert_eq!(
            parse_batch_frame_stats(Value::String("F|0.5|NaN|1234\n".into())).unwrap(),
            Value::Null
        );
    }

    #[test]
    fn classifies_index_batch_records_and_duplicates() {
        let result = parse_index_batch(json!({
            "Output": "B|1|120\nT|1|4\nL|1|240|80\nB|2|120\nT|2|3\nL|2|240|80\nB|2|120\n",
            "Expected": 2,
            "Succeeded": true,
        }))
        .unwrap();
        assert_eq!(
            result,
            json!({
                "Background": [2],
                "Thumbnail": [2],
                "Label": [],
            })
        );
    }
}
