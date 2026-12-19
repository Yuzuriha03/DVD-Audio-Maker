//! Deterministic per-disc resume signatures.
use crate::{hash, identity};
use serde::Deserialize;
use serde_json::Value;
use std::{
    cell::RefCell,
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
};

#[derive(Default)]
struct TaskIdentityState {
    depth: usize,
    files: HashMap<PathBuf, (Value, String)>,
}

thread_local! {
    static TASK_IDENTITIES: RefCell<TaskIdentityState> = RefCell::new(TaskIdentityState::default());
}

pub struct TaskIdentityScope;
impl TaskIdentityScope {
    #[must_use]
    pub fn new() -> Self {
        TASK_IDENTITIES.with(|state| state.borrow_mut().depth += 1);
        Self
    }
}
impl Default for TaskIdentityScope {
    fn default() -> Self {
        Self::new()
    }
}
impl Drop for TaskIdentityScope {
    fn drop(&mut self) {
        TASK_IDENTITIES.with(|state| {
            let mut state = state.borrow_mut();
            state.depth -= 1;
            if state.depth == 0 {
                state.files.clear();
            }
        });
    }
}

fn task_file_hash(path: &Path) -> Result<String, String> {
    let read = || {
        identity::open_read(&path.to_string_lossy())
            .and_then(hash::reader_digest)
            .map_err(|error| format!("{}: {error}", path.display()))
    };
    let active = TASK_IDENTITIES.with(|state| state.borrow().depth > 0);
    if !active {
        return read();
    }
    let key = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    let current = identity::compute(&path.to_string_lossy())
        .map_err(|error| format!("{}: {error}", path.display()))?;
    if let Some(hash) = TASK_IDENTITIES.with(|state| {
        let state = state.borrow();
        state.files.get(&key).and_then(|(identity, hash)| {
            identity::equivalent(identity, &current).then(|| hash.clone())
        })
    }) {
        return Ok(hash);
    }
    let hash = read()?;
    TASK_IDENTITIES.with(|state| {
        let mut state = state.borrow_mut();
        if state.depth > 0 {
            state.files.insert(key, (current, hash.clone()));
        }
    });
    Ok(hash)
}

pub(crate) fn cached_file_hash(path: &Path) -> Result<String, String> {
    task_file_hash(path)
}

/// Cache identity includes the code that converts PCM, its native dependencies,
/// the codec, and the exact optional metadata context. Full hashes also detect
/// replacements that preserve file size and timestamps.
///
/// # Errors
/// Returns an error if the executable path or loaded media dependencies cannot
/// be obtained, dependency directories cannot be enumerated, a required file
/// cannot be identified or read, or the canonical identity cannot be serialized.
/// A nonempty metadata context is a file path and must also be readable.
pub fn encoding_identity(
    policy: &str,
    media: &Path,
    encoder: Option<&Path>,
    metadata_context: &str,
) -> Result<String, String> {
    let file_hash = task_file_hash;
    let mut components = std::collections::BTreeMap::new();
    let media_image = native_media_image(media);
    let media_hash = file_hash(&media_image)?;
    components.insert("media".to_owned(), media_hash.clone());
    components.insert("linked-media-executable".to_owned(), media_hash.clone());
    let mut dependencies = Vec::new();
    for directory in dependency_directories(media) {
        for entry in fs::read_dir(&directory).map_err(|error| {
            format!(
                "Cannot enumerate native dependency directory {}: {error}",
                directory.display()
            )
        })? {
            let path = entry
                .map_err(|error| {
                    format!(
                        "Cannot read an entry in native dependency directory {}: {error}",
                        directory.display()
                    )
                })?
                .path();
            if path.is_file()
                && path
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("dll"))
            {
                dependencies.push(path);
            }
        }
    }
    {
        dependencies.extend(media_loaded_dependencies(
            &dependencies,
            dvda_native::media::loaded_dependencies().map_err(|error| error.to_string())?,
        ));
    }
    add_dependency_hashes(&mut components, dependencies, &file_hash)?;
    components.insert("linked-encoder-executable".to_owned(), media_hash);
    let _ = encoder;
    let context = if metadata_context.is_empty() {
        "generated-project-live-local-stamp-v5".into()
    } else {
        file_hash(Path::new(metadata_context))?
    };
    let canonical = serde_json::to_vec(&("rust-pcm-policy-v1", policy, components, context))
        .map_err(|error| error.to_string())?;
    Ok(hash::hex_digest(&canonical))
}

/// The file whose bytes identify the linked media code.
///
/// On Android the FFmpeg image is linked into the bridge library, while
/// `current_exe()` is the zygote `app_process` binary. That binary is readable,
/// but `/system/bin` is mode 0751, so listing it is denied to apps; the bridge
/// library is used instead so dependency probing never touches system paths.
#[cfg(target_os = "android")]
fn native_media_image(media: &Path) -> PathBuf {
    fn loaded_bridge_library() -> Option<PathBuf> {
        let maps = fs::read_to_string("/proc/self/maps").ok()?;
        maps.lines().find_map(|line| {
            let index = line.find("libdvda_android.so")?;
            let path = line[..index + "libdvda_android.so".len()]
                .split_whitespace()
                .next_back()?
                .replace("\\040", " ");
            let path = PathBuf::from(path);
            path.is_file().then_some(path)
        })
    }
    loaded_bridge_library().unwrap_or_else(|| media.to_path_buf())
}

#[cfg(not(target_os = "android"))]
fn native_media_image(media: &Path) -> PathBuf {
    media.to_path_buf()
}

/// Directories that may contain link-time media dependencies.
///
/// Android links the media image statically, and the process executable lives in
/// the non-listable `/system/bin`, so there is nothing to probe there.
#[cfg(target_os = "android")]
fn dependency_directories(_media: &Path) -> Vec<PathBuf> {
    Vec::new()
}

#[cfg(not(target_os = "android"))]
fn dependency_directories(media: &Path) -> Vec<PathBuf> {
    let mut directories: Vec<PathBuf> = media.parent().map(Path::to_owned).into_iter().collect();
    if let Some(directory) = crate::runtime::directory()
        && !directories.iter().any(|path| path == directory)
    {
        directories.push(directory.to_owned());
    }
    directories
}

fn media_loaded_dependencies(known: &[PathBuf], loaded: Vec<PathBuf>) -> Vec<PathBuf> {
    let names: std::collections::BTreeSet<_> = known
        .iter()
        .filter_map(|path| path.file_name())
        .map(|name| name.to_string_lossy().to_ascii_lowercase())
        .collect();
    loaded
        .into_iter()
        .filter(|path| {
            path.file_name()
                .is_some_and(|name| names.contains(&name.to_string_lossy().to_ascii_lowercase()))
        })
        .collect()
}

fn add_dependency_hashes(
    components: &mut std::collections::BTreeMap<String, String>,
    mut paths: Vec<PathBuf>,
    file_hash: &impl Fn(&Path) -> Result<String, String>,
) -> Result<(), String> {
    paths.sort();
    paths.dedup();
    for (index, path) in paths.iter().enumerate() {
        components.insert(
            format!(
                "media-dependency:{index}:{}",
                path.file_name().unwrap().to_string_lossy().to_lowercase()
            ),
            file_hash(path)?,
        );
    }
    Ok(())
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Request {
    disc_number: i32,
    volume_id: String,
    iso_name: String,
    title: String,
    title_mode: String,
    group_limit: i32,
    author_library_directory: Option<String>,
    menu_enabled: bool,
    menu_tracks_per_page: i32,
    menu_index_minimum_albums: i32,
    menu_still_pictures: bool,
    menu_cover_dim: i32,
    #[serde(default = "default_menu_norm")]
    menu_norm: String,
    #[serde(default)]
    menu_language: String,
    menu_font: String,
    menu_font_japanese: String,
    menu_font_korean: String,
    image_library_directory: Option<String>,
    tracks: Vec<Track>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Track {
    title: String,
    manifest_name: String,
    sample_rate: i32,
    bits: i32,
    mlp_source: String,
    channels: Option<i32>,
    channel_mask: Option<u32>,
    mlp_path: String,
    mlp_size: i64,
}

fn default_menu_norm() -> String {
    "pal".into()
}

/// Computes the requested disc resume signature.
///
/// # Errors
/// Returns an error for an unsupported operation or malformed request, an
/// unreadable executable or included library, directory enumeration failures
/// other than a missing optional directory, an invalid enabled-menu language,
/// or incomplete fields in a successfully obtained track identity.
/// Unavailable track identities are recorded as missing instead.
pub fn dispatch(operation: &str, request: Value) -> Result<Value, String> {
    if operation != "build.disc_signature" {
        return Err(format!("Unsupported signature operation: {operation}"));
    }
    let request = parse_request(request)?;
    Ok(Value::String(build(request)?))
}

pub(crate) fn build_disc_signature_with_author(
    request: Value,
    author_identity: &str,
) -> Result<String, String> {
    let request = parse_request(request)?;
    build_with_author(request, author_identity)
}

fn parse_request(request: Value) -> Result<Request, String> {
    serde_json::from_value(request)
        .map_err(|error| format!("Invalid disc signature request: {error}"))
}

fn build(request: Request) -> Result<String, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let author_identity = task_file_hash(&exe)?;
    build_with_author(request, &author_identity)
}

fn build_with_author(request: Request, author_identity: &str) -> Result<String, String> {
    let mut canonical = String::new();
    line(&mut canonical, "disc", &request.disc_number);
    line(&mut canonical, "volid", &request.volume_id);
    line(&mut canonical, "iso", &request.iso_name);
    line(&mut canonical, "title", &request.title);
    line(&mut canonical, "title_mode", &request.title_mode);
    line(&mut canonical, "group_limit", &request.group_limit);
    line(
        &mut canonical,
        "author",
        &format!("rust-author|{author_identity}"),
    );
    canonical.push_str("iso_writer=rust-iso9660-udf102-v1\n");
    append_library_hashes(
        &mut canonical,
        "author_library",
        request.author_library_directory.as_deref(),
        "dll",
    )?;
    line(
        &mut canonical,
        "menu",
        &format!(
            "{}|{}|{}|{}|{}|{}|{}|{}|{}",
            format_bool(request.menu_enabled),
            request.menu_tracks_per_page,
            request.menu_index_minimum_albums,
            format_bool(request.menu_still_pictures),
            request.menu_cover_dim,
            request.menu_norm,
            request.menu_font,
            request.menu_font_japanese,
            request.menu_font_korean
        ),
    );
    if request.menu_enabled {
        let language =
            crate::config_files::normalize_language(Some(&request.menu_language), "zh-CN")
                .map_err(|error| {
                    error
                        .message
                        .unwrap_or_else(|| "Invalid menu language".into())
                })?;
        line(&mut canonical, "menu_language", &language);
        append_library_hashes(
            &mut canonical,
            "image",
            request.image_library_directory.as_deref(),
            "dll_or_xml",
        )?;
    }
    for track in request.tracks {
        let identity = identity::compute(&track.mlp_path).ok();
        canonical.push_str("track=");
        canonical.push_str(&track.title);
        canonical.push('|');
        canonical.push_str(&track.manifest_name);
        canonical.push('|');
        canonical.push_str(&track.sample_rate.to_string());
        canonical.push('|');
        canonical.push_str(&track.bits.to_string());
        canonical.push('|');
        canonical.push_str(&track.mlp_source);
        canonical.push('|');
        append_optional(&mut canonical, track.channels);
        canonical.push('|');
        append_optional(&mut canonical, track.channel_mask);
        canonical.push('|');
        canonical.push_str(&track.mlp_path);
        canonical.push('|');
        canonical.push_str(&track.mlp_size.to_string());
        canonical.push('|');
        if let Some(identity) = identity {
            append_identity(&mut canonical, &identity)?;
        } else {
            canonical.push_str("missing");
        }
        canonical.push('\n');
    }
    Ok(hash::hex_digest(canonical.as_bytes()))
}

fn line<T: ToString>(output: &mut String, key: &str, value: &T) {
    output.push_str(key);
    output.push('=');
    output.push_str(&value.to_string());
    output.push('\n');
}

fn format_bool(value: bool) -> &'static str {
    if value { "True" } else { "False" }
}

fn append_optional<T: ToString>(output: &mut String, value: Option<T>) {
    if let Some(value) = value {
        output.push_str(&value.to_string());
    }
}

fn append_identity(output: &mut String, value: &Value) -> Result<(), String> {
    let size = value
        .get("Size")
        .and_then(Value::as_u64)
        .ok_or("Missing MLP identity size")?;
    let ticks = value
        .get("LastWriteUtcTicks")
        .and_then(Value::as_i64)
        .ok_or("Missing MLP identity timestamp")?;
    let head = value
        .get("HeadHash")
        .and_then(Value::as_str)
        .ok_or("Missing MLP identity head hash")?;
    let tail = value
        .get("TailHash")
        .and_then(Value::as_str)
        .ok_or("Missing MLP identity tail hash")?;
    output.push_str(&size.to_string());
    output.push('|');
    output.push_str(&ticks.to_string());
    output.push('|');
    output.push_str(head);
    output.push('|');
    output.push_str(tail);
    Ok(())
}

fn append_library_hashes(
    output: &mut String,
    label: &str,
    directory: Option<&str>,
    kind: &str,
) -> Result<(), String> {
    let Some(directory) = directory.filter(|value| !value.is_empty()) else {
        return Ok(());
    };
    let mut paths = Vec::<PathBuf>::new();
    let entries = match fs::read_dir(directory) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(format!("Read signature library directory: {error}")),
    };
    for entry in entries {
        let path = entry.map_err(|error| error.to_string())?.path();
        if !path.is_file() {
            continue;
        }
        let extension = path
            .extension()
            .and_then(|value| value.to_str())
            .unwrap_or_default();
        let include = match kind {
            "dll" => extension.eq_ignore_ascii_case("dll"),
            "dll_or_xml" => {
                extension.eq_ignore_ascii_case("dll") || extension.eq_ignore_ascii_case("xml")
            }
            _ => false,
        };
        if include {
            paths.push(path);
        }
    }
    paths.sort_by(|left, right| {
        left.file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .cmp(&right.file_name().unwrap_or_default().to_string_lossy())
    });
    for path in paths {
        let digest = task_file_hash(&path)?;
        line(
            output,
            label,
            &format!(
                "{}|{}",
                path.file_name().unwrap_or_default().to_string_lossy(),
                digest
            ),
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn loaded_dependencies_are_limited_to_known_media_files() {
        let known = vec![PathBuf::from(r"C:\media\avcodec.dll")];
        let loaded = vec![
            PathBuf::from(r"C:\media\avcodec.dll"),
            PathBuf::from(r"C:\Windows\System32\user32.dll"),
        ];
        assert_eq!(
            media_loaded_dependencies(&known, loaded),
            vec![PathBuf::from(r"C:\media\avcodec.dll")]
        );
    }

    #[test]
    fn same_named_dependencies_are_not_overwritten() {
        let first = PathBuf::from(r"C:\runtime-one\codec.dll");
        let second = PathBuf::from(r"C:\runtime-two\codec.dll");
        let digest = |path: &Path| Ok(path.to_string_lossy().into_owned());
        let mut components = std::collections::BTreeMap::new();
        add_dependency_hashes(
            &mut components,
            vec![second.clone(), first.clone(), first.clone()],
            &digest,
        )
        .unwrap();
        assert_eq!(components.len(), 2);
        assert!(
            components
                .values()
                .any(|value| value == &first.to_string_lossy())
        );
        assert!(
            components
                .values()
                .any(|value| value == &second.to_string_lossy())
        );
        let mut reordered = std::collections::BTreeMap::new();
        add_dependency_hashes(&mut reordered, vec![first, second], &digest).unwrap();
        assert_eq!(components, reordered);
    }

    #[test]
    fn encoding_cache_identity_detects_equal_size_equal_timestamp_replacements() {
        let root = std::env::temp_dir().join(format!(
            "dvda-codec-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&root).unwrap();
        let _scope = TaskIdentityScope::new();
        let media = root.join("media.dll");
        let encoder = root.join("encoder.bin");
        let context = root.join("context.bin");
        let dependency = root.join("codec.dll");
        for path in [&media, &encoder, &context, &dependency] {
            fs::write(path, b"ABCD").unwrap();
        }
        let compute = || {
            encoding_identity("policy", &media, Some(&encoder), context.to_str().unwrap()).unwrap()
        };
        let mut before = compute();
        // Android links media statically and intentionally reports no dependency
        // directories, so codec files are only part of the identity where the
        // platform enumerates them; media/context stay shared on every platform.
        let mut paths = vec![&media, &context];
        if cfg!(not(target_os = "android")) {
            paths.push(&dependency);
        }
        for path in paths {
            let modified = fs::metadata(path).unwrap().modified().unwrap();
            fs::write(path, b"ABCE").unwrap();
            fs::OpenOptions::new()
                .write(true)
                .open(path)
                .unwrap()
                .set_modified(modified)
                .unwrap();
            let after = compute();
            assert_ne!(before, after, "{}", path.display());
            before = after;
        }
        assert_ne!(
            before,
            encoding_identity(
                "new policy",
                &media,
                Some(&encoder),
                context.to_str().unwrap()
            )
            .unwrap()
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn missing_and_same_length_library_changes_affect_signature() {
        let root = std::env::temp_dir().join(format!(
            "dvda-signature-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("clock")
                .as_nanos()
        ));
        fs::create_dir_all(&root).expect("directory");
        let author = root.join("author.exe");
        let mlp = root.join("track.mlp");
        let menu = root.join("menu");
        fs::create_dir_all(&menu).expect("menu");
        fs::write(&author, [1, 2, 3]).expect("author");
        fs::write(&mlp, [4, 5, 6]).expect("mlp");
        fs::write(menu.join("dvda-menu.dll"), [7, 8, 9]).expect("library");
        let request = json!({
            "DiscNumber":1,"VolumeId":"Title 1","IsoName":"Title_1.iso",
            "Title":"Title","TitleMode":"album","GroupLimit":99,
            "AuthorPath":author,"AuthorLibraryDirectory":menu,
            "MenuEnabled":true,"MenuTracksPerPage":12,"MenuIndexMinimumAlbums":4,
            "MenuStillPictures":true,"MenuCoverDim":35,"MenuFont":"font",
            "MenuFontJapanese":"","MenuFontKorean":"","ImageLibraryDirectory":menu,
            "Tracks":[{
                "Title":"Track","ManifestName":"01","SampleRate":48000,"Bits":24,
                "MlpSource":"external","Channels":2,"ChannelMask":3,
                "MlpPath":mlp,"MlpSize":3
            }]
        });
        let first = build(serde_json::from_value(request.clone()).unwrap()).expect("signature");
        fs::write(menu.join("dvda-menu.dll"), [7, 8, 0]).expect("library");
        let second = build(serde_json::from_value(request.clone()).unwrap()).expect("signature");
        assert_ne!(first, second);
        // The menu video standard is part of the signature; omitted means PAL.
        let with_norm = |norm: &str| {
            let mut request = request.clone();
            request["MenuNorm"] = json!(norm);
            build(serde_json::from_value(request).unwrap()).expect("signature")
        };
        assert_eq!(second, with_norm("pal"));
        assert_ne!(second, with_norm("ntsc"));
        assert_ne!(with_norm("ntsc"), with_norm("secam"));
        let with_language = |language: &str, enabled: bool| {
            let mut request = request.clone();
            request["MenuLanguage"] = json!(language);
            request["MenuEnabled"] = json!(enabled);
            build(serde_json::from_value(request).unwrap()).expect("signature")
        };
        assert_eq!(second, with_language("zh-CN", true));
        assert_eq!(with_language("zh-TW", true), with_language("zh-Hant", true));
        for language in ["zh-TW", "ja", "en"] {
            assert_ne!(second, with_language(language, true));
            assert_eq!(
                with_language("zh-CN", false),
                with_language(language, false)
            );
        }
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn absent_author_library_directory_is_skipped_but_bad_directories_are_errors() {
        // Android links the author statically, so the platform provider returns
        // None and the shared canonical logic simply omits library rows.
        let request = json!({
            "DiscNumber":1,"VolumeId":"Title 1","IsoName":"Title_1.iso",
            "Title":"Title","TitleMode":"album","GroupLimit":99,
            "AuthorPath":"rust-author","AuthorLibraryDirectory":null,
            "MenuEnabled":false,"MenuTracksPerPage":12,"MenuIndexMinimumAlbums":4,
            "MenuStillPictures":true,"MenuCoverDim":35,"MenuFont":"font",
            "MenuFontJapanese":"","MenuFontKorean":"","ImageLibraryDirectory":null,
            "Tracks":[]
        });
        let statically_linked = build(serde_json::from_value(request.clone()).unwrap())
            .expect("statically linked layout has no library directory to hash");
        assert_eq!(statically_linked.len(), 64, "sha256 hex digest");

        // A directory that is provided but unreadable must still fail: the fix
        // must not suppress every permission error.
        let root = std::env::temp_dir().join(format!(
            "dvda-signature-lib-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("clock")
                .as_nanos()
        ));
        fs::create_dir_all(&root).expect("directory");
        let not_a_directory = root.join("library.dll");
        fs::write(&not_a_directory, [1, 2, 3]).expect("file");
        let mut broken = request;
        broken["AuthorLibraryDirectory"] = json!(not_a_directory);
        let error = build(serde_json::from_value(broken).unwrap()).unwrap_err();
        assert!(
            error.contains("Read signature library directory"),
            "{error}"
        );
        let _ = fs::remove_dir_all(root);
    }
}
