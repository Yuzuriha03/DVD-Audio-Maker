//! Complete Rust-owned preparation, encoding, authoring and publication flow.
//!
//! Authoring runs through the Rust library in process, including audio
//! packetization, management tables, menus and ISO generation.
use crate::{
    author, author_runtime, disc, index, lpcm, manifest, menu, mlp_import, mlp_workflow,
    publication,
};
use dvda_native::media::Callbacks;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc,
    },
    time::{SystemTime, UNIX_EPOCH},
};

mod menu_events;
use menu_events::{
    AuthorCallbacks, MenuAssets, MenuChannel, MenuEvent, MenuWorkerCallbacks, StopMenus,
    receive_menu,
};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
#[allow(
    clippy::struct_excessive_bools,
    reason = "The JSON build request exposes independent resume, dither, and menu feature flags"
)]
pub struct Job {
    #[serde(default)]
    pub resume_enabled: bool,
    #[serde(default)]
    pub diagnostic_album_limit: Option<i32>,
    pub media_library: PathBuf,
    pub encoder_library: Option<PathBuf>,
    pub manifest_path: PathBuf,
    pub source_root: String,
    #[serde(default)]
    pub source_documents: std::collections::BTreeMap<String, String>,
    pub mlp_source: String,
    pub mlp_external_directory: String,
    pub build_directory: PathBuf,
    pub output_root: PathBuf,
    pub temporary_root: PathBuf,
    pub iso_directory: PathBuf,
    pub final_directory: PathBuf,
    /// User-visible final location (SAF path on Android). Logs use it when set;
    /// Windows leaves it empty, so its output stays byte-identical.
    #[serde(default)]
    pub final_directory_display: Option<PathBuf>,
    pub mlp_index_path: PathBuf,
    pub build_log_path: PathBuf,
    pub title: String,
    pub iso_prefix: String,
    pub diagnostic_title_mode: String,
    pub disc_bytes: i64,
    pub group_track_limit: i32,
    pub mlp_sample_rate: i32,
    pub mlp_bits: i32,
    #[serde(default = "dvda_native::media::default_dither")]
    pub dither: bool,
    pub mlp_metadata_context: String,
    #[serde(default)]
    pub mlp_batch_temp_directory: PathBuf,
    #[serde(default)]
    pub mlp_batch_output_directory: PathBuf,
    pub encoder_identity: String,
    #[serde(default)]
    pub menu_enabled: bool,
    #[serde(default)]
    pub menu_still_pictures: bool,
    #[serde(default)]
    pub menu_tracks_per_page: i32,
    #[serde(default)]
    pub menu_index_minimum_albums: i32,
    #[serde(default)]
    pub menu_cover_dim: i32,
    /// Menu video standard for the author's `--norm`: `pal`, `secam` or `ntsc`.
    #[serde(default = "default_menu_norm")]
    pub menu_norm: String,
    #[serde(default)]
    pub menu_language: String,
    #[serde(default)]
    pub menu_font: String,
    #[serde(default)]
    pub menu_font_japanese: String,
    #[serde(default)]
    pub menu_font_korean: String,
    #[serde(default)]
    pub menu_directory: PathBuf,
    #[serde(default)]
    pub author_source: PathBuf,
    #[serde(default)]
    pub menu_binary_directory: PathBuf,
    #[serde(default)]
    pub image_library: Option<PathBuf>,
    #[serde(default)]
    pub menu_arguments: Vec<String>,
    #[serde(default)]
    pub dry_run: bool,
    #[serde(default)]
    pub keep_temporary: bool,
    #[serde(default)]
    pub keep_intermediate: bool,
    #[serde(skip)]
    pub image_cache: Arc<dvda_image::cache::ImageCache>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "PascalCase")]
pub struct Outcome {
    pub succeeded: bool,
    pub plan: Option<Value>,
    pub tracks: Vec<Value>,
    pub cache_hits: i32,
    pub cache_rebuilt: i32,
    pub published: Vec<String>,
    pub diagnostics: Vec<Value>,
    pub index_path: Option<String>,
}

#[allow(
    clippy::needless_pass_by_value,
    reason = "The public typed build adapter retains its owned-job API while measured execution borrows"
)]
pub fn execute(job: Job, caller: &mut dyn Callbacks) -> Outcome {
    crate::metrics::measure(
        "build",
        vec![
            job.temporary_root.clone(),
            job.output_root.clone(),
            job.iso_directory.clone(),
            job.mlp_batch_temp_directory.clone(),
            job.mlp_batch_output_directory.clone(),
            job.build_directory.join("publish-staging"),
        ],
        0,
        caller,
        |_, caller| execute_measured(&job, caller),
        |result| result.succeeded,
    )
}

fn execute_measured(job: &Job, caller: &mut dyn Callbacks) -> Outcome {
    match run(job, caller) {
        Ok(result) => result,
        Err(message) => Outcome {
            succeeded: false,
            plan: None,
            tracks: Vec::new(),
            cache_hits: 0,
            cache_rebuilt: 0,
            published: Vec::new(),
            diagnostics: vec![error("BUILD_FAILED", message)],
            index_path: None,
        },
    }
}

#[allow(
    clippy::too_many_lines,
    reason = "The build transaction keeps validation, authoring, commit, rollback, and publication in one ordered sequence"
)]
fn run(job: &Job, caller: &mut dyn Callbacks) -> Result<Outcome, String> {
    validate(job)?;
    for directory in [
        &job.build_directory,
        &job.output_root,
        &job.temporary_root,
        &job.iso_directory,
        &job.final_directory,
    ] {
        fs::create_dir_all(directory).map_err(|error| error.to_string())?;
    }
    let initial = manifest::read(
        &job.manifest_path.to_string_lossy(),
        &job.mlp_external_directory,
    )?;
    let initial: Vec<disc::Track> = serde_json::from_value(disc::limit_albums(json!({
        "Tracks":initial,"AlbumLimit":job.diagnostic_album_limit
    }))?)
    .map_err(|e| e.to_string())?;
    if initial.is_empty() {
        return Err("manifest.json contains no tracks".into());
    }
    caller.emit(1, &format!("[build] {} tracks loaded", initial.len()));
    let tracks_value = serde_json::to_value(&initial).map_err(|error| error.to_string())?;
    let mut diagnostics = Vec::new();
    if job.menu_enabled {
        menu::preflight(job, &mut diagnostics);
        if diagnostics.iter().any(is_error) {
            return Ok(Outcome {
                succeeded: false,
                plan: None,
                tracks: tracks_value.as_array().cloned().unwrap_or_default(),
                cache_hits: 0,
                cache_rebuilt: 0,
                published: Vec::new(),
                diagnostics,
                index_path: None,
            });
        }
    }
    diagnostics.extend(crate::disk_space::check(job, &initial, None, caller)?);
    let source_root = if job.source_root.is_empty() {
        job.manifest_path
            .parent()
            .unwrap_or(Path::new("."))
            .to_string_lossy()
            .into_owned()
    } else {
        job.source_root.clone()
    };
    caller.progress(0, 100);
    let acquisition = crate::metrics::measure(
        "acquire",
        vec![],
        0,
        caller,
        |_, caller| {
            let mut progress = dvda_native::media::ProgressScope::new(caller, 0, 50);
            acquire(job, &source_root, &tracks_value, &mut progress)
        },
        Result::is_ok,
    )?;
    let tracks: Vec<disc::Track> = serde_json::from_value(Value::Array(acquisition.tracks.clone()))
        .map_err(|error| format!("Invalid acquired tracks: {error}"))?;
    diagnostics.extend(acquisition.diagnostics);
    let plan = disc::plan(tracks.clone(), job.disc_bytes, job.group_track_limit)?;
    diagnostics.extend(serde_json::to_value(&plan.diagnostics).unwrap_or_default_array());
    let plan_value = serde_json::to_value(&plan).map_err(|error| error.to_string())?;
    crate::task_log::emit(
        caller,
        "disc_plan",
        plan.discs.len() as u64,
        tracks.len() as u64,
        "",
        "",
    );
    diagnostics.extend(crate::disk_space::check(
        job,
        &tracks,
        Some(&plan.discs),
        caller,
    )?);
    let index_target = if job.dry_run {
        dry_run_path(&job.mlp_index_path)
    } else {
        pending_path(&job.mlp_index_path)
    };
    // Every early error/cancellation after creating the pending index must
    // remove it. A successfully published index has already been moved away.
    let _pending_cleanup = (!job.dry_run).then(|| PendingIndexCleanup(index_target.clone()));
    write_index(job, &index_target, &plan_value, job.dry_run)?;
    if plan.has_errors || diagnostics.iter().any(is_error) {
        remove_if_file(&index_target);
        return Ok(Outcome {
            succeeded: false,
            plan: Some(plan_value),
            tracks: acquisition.tracks,
            cache_hits: acquisition.cache_hits,
            cache_rebuilt: acquisition.cache_rebuilt,
            published: Vec::new(),
            diagnostics,
            index_path: None,
        });
    }
    if job.dry_run {
        return Ok(Outcome {
            succeeded: true,
            plan: Some(plan_value),
            tracks: acquisition.tracks,
            cache_hits: acquisition.cache_hits,
            cache_rebuilt: acquisition.cache_rebuilt,
            published: Vec::new(),
            diagnostics,
            index_path: Some(index_target.to_string_lossy().into_owned()),
        });
    }
    let pending_index = index_target;
    let staging_root = job.build_directory.join("publish-staging");
    // Retained discs stay at the author's original path. Keep their evidence
    // separate from movable staged discs when the user changes retention mode.
    let staging = if job.resume_enabled {
        let directory = if job.keep_intermediate {
            staging_root.join("retained")
        } else {
            staging_root
        };
        fs::create_dir_all(&directory).map_err(|e| e.to_string())?;
        directory
    } else {
        independent_staging(&staging_root)?
    };
    let mut resume = job
        .resume_enabled
        .then(|| crate::resume::Store::load(&staging, caller));
    let mut staged = Vec::new();
    let disc_ranges = disc_progress_ranges(&plan.discs, 50_000, 97_000);
    caller.progress(50_000, 100_000);
    let menu_stop = AtomicBool::new(false);
    let author_loop = std::thread::scope(|scope| -> Result<(), String> {
        let _stop_menus = StopMenus(&menu_stop);
        let job = &job;
        let disc_ranges = &disc_ranges;
        let schedule_menu = |index: usize| {
            let disc = &plan.discs[index];
            let (disc_start, disc_end) = disc_ranges[index];
            let menu_end = disc_menu_end(disc_start, disc_end, job.menu_enabled);
            let (send, receive) = mpsc::sync_channel(64);
            let stop = &menu_stop;
            let _worker = scope.spawn(move || {
                let mut callbacks = MenuWorkerCallbacks { stop, send: &send };
                let mut diagnostics = Vec::new();
                let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    menu::build_assets(job, disc, &mut callbacks, &mut diagnostics)
                }))
                .unwrap_or_else(|_| Err("Menu asset worker panicked".into()));
                let _ = send.send(MenuEvent::Finished(MenuAssets {
                    result,
                    diagnostics,
                }));
            });
            MenuChannel::new(receive, disc_start, menu_end)
        };
        let mut next_menu = if job.menu_enabled && !plan.discs.is_empty() {
            Some(schedule_menu(0))
        } else {
            None
        };
        for (disc_index, disc) in plan.discs.iter().enumerate() {
            let current_menu = next_menu.take();
            if job.menu_enabled && disc_index + 1 < plan.discs.len() {
                next_menu = Some(schedule_menu(disc_index + 1));
            }
            if caller.cancelled() {
                remove_if_file(&pending_index);
                return Err("Build cancelled".into());
            }
            let tag = format!("disc{}", disc.number);
            let output = job.output_root.join(&tag);
            let temporary = job.temporary_root.join(&tag);
            let iso = job.iso_directory.join(format!("{tag}.iso"));
            let staged_iso = if job.keep_intermediate {
                iso.clone()
            } else {
                staging.join(job.iso_name(disc.number))
            };
            let signature = resume
                .as_ref()
                .map(|_| crate::resume::disc_signature(job, disc))
                .transpose()?;
            if let Some(store) = resume.as_ref()
                && let Some(signature) = signature.as_deref()
                && store.matches(disc.number, signature, &staged_iso)
            {
                caller.emit(
                    1,
                    &format!("[续跑] 复用第 {} 张已完成的光盘。", disc.number),
                );
                // Re-emit the exact original author evidence into this formal build
                // section. Never manufacture track rows from the index or ISO.
                let audit_log = store.audit_log(disc.number).unwrap();
                if job.menu_enabled {
                    update_still_expectation(
                        &pending_index,
                        disc.number,
                        crate::verification::still_picture_count(audit_log),
                    )?;
                }
                let (disc_start, disc_end) = disc_ranges[disc_index];
                let mut callbacks = AuthorCallbacks {
                    parent: caller,
                    disc: disc.number as u64,
                    total: plan.discs.len() as u64,
                    progress_start: disc_start,
                    progress_end: disc_end,
                    oversized: 0,
                    coordinate_warnings: 0,
                    phase: "",
                    menu_stop: None,
                    menu_events: next_menu.as_ref(),
                };
                for line in audit_log.lines() {
                    callbacks.emit(1, line);
                }
                callbacks.finish();
                staged.push((staged_iso, job.iso_name(disc.number)));
                caller.progress(disc_end, 100_000);
                continue;
            }
            if let Some(store) = resume.as_mut() {
                store.discard(disc.number);
            }
            if !job.keep_intermediate {
                remove_file(&staged_iso).map_err(|e| e.to_string())?;
            }
            let menu_arguments = if let Some(receiver) = current_menu {
                let assets = receive_menu(&receiver, caller, &menu_stop)?;
                diagnostics.extend(assets.diagnostics);
                match assets.result {
                    Ok(arguments) => arguments,
                    Err(reason) => {
                        diagnostics.push(error("MENU_ASSET_FAILED", reason));
                        break;
                    }
                }
            } else {
                Vec::new()
            };
            if diagnostics.iter().any(is_error) {
                break;
            }
            reset_directory(&output)?;
            reset_directory(&temporary)?;
            remove_file(&iso).map_err(|e| {
                format!(
                    "清理文件失败 {}: {e}",
                    iso_display_path(&iso, job.final_directory_display.as_deref()).display()
                )
            })?;
            let args = author::dispatch(
                "author.build_args",
                json!({
                    "Disc":disc,
                    "OutputDirectory":output,
                    "TemporaryDirectory":temporary,
                    "TitleMode":job.diagnostic_title_mode,
                    "MenuArguments":if menu_arguments.is_empty() { job.menu_arguments.clone() } else { menu_arguments },
                    "IsoPath":iso,
                    "IsoVolume":format!("{} {}",job.title,disc.number)
                }),
            )?;
            let arguments: Vec<String> =
                serde_json::from_value(args).map_err(|error| error.to_string())?;
            caller.emit(1, &format!("[author] disc {}", disc.number));
            crate::task_log::emit(
                caller,
                "author_disc",
                disc.number as u64,
                plan.discs.len() as u64,
                "",
                "",
            );
            let author_command = format!(
                "+ \"{}\" {}",
                "Rust author",
                arguments
                    .iter()
                    .map(|arg| if arg.contains(char::is_whitespace) {
                        format!("\"{arg}\"")
                    } else {
                        arg.clone()
                    })
                    .collect::<Vec<_>>()
                    .join(" ")
            );
            if job.menu_enabled {
                update_still_expectation(
                    &pending_index,
                    disc.number,
                    crate::verification::still_picture_count(&author_command),
                )?;
            }
            caller.emit(1, &author_command);
            let arguments_for_menu = arguments.clone();
            let result = {
                let (disc_start, disc_end) = disc_ranges[disc_index];
                let author_start = disc_menu_end(disc_start, disc_end, job.menu_enabled);
                let author_end = disc_author_end(disc_start, disc_end);
                let mut author_callbacks = AuthorCallbacks {
                    parent: caller,
                    disc: disc.number as u64,
                    total: plan.discs.len() as u64,
                    progress_start: author_start,
                    progress_end: author_end,
                    oversized: 0,
                    coordinate_warnings: 0,
                    phase: "",
                    menu_stop: Some(&menu_stop),
                    menu_events: next_menu.as_ref(),
                };
                let result = crate::metrics::measure(
                    "author_iso",
                    vec![],
                    1,
                    &mut author_callbacks,
                    |work, caller| {
                        let _active = work.enter();
                        author_runtime::execute_with_image_cache(
                            &arguments,
                            caller,
                            Arc::clone(&job.image_cache),
                        )
                    },
                    |result| result.failure.is_none() && result.exit_code == Some(0),
                );
                author_callbacks.finish();
                result
            };
            if result.failure.is_some() || result.exit_code != Some(0) {
                let detail = result
                    .failure
                    .as_ref()
                    .map(|failure| format!("{}: {}", failure.kind, failure.message))
                    .or_else(|| result.exit_code.map(|code| format!("exit code {code}")))
                    .unwrap_or_else(|| "unknown process failure".into());
                caller.emit(
                    2,
                    &format!(
                        "[author] disc {} failed ({detail}){}",
                        disc.number,
                        result
                            .standard_error
                            .lines()
                            .rev()
                            .take(4)
                            .collect::<Vec<_>>()
                            .into_iter()
                            .rev()
                            .fold(String::new(), |mut text, line| {
                                text.push('\n');
                                text.push_str(line);
                                text
                            })
                    ),
                );
                diagnostics.push(error(
                    "DVDA_AUTHOR_FAILED",
                    format!("author failed for disc {} ({detail})", disc.number),
                ));
                break;
            }
            if !output.join("AUDIO_TS").is_dir() {
                diagnostics.push(error(
                    "AUDIO_TS_MISSING",
                    format!("author did not create AUDIO_TS for disc {}", disc.number),
                ));
                break;
            }
            if !iso.is_file() || fs::metadata(&iso).map_or(0, |m| m.len()) == 0 {
                diagnostics.push(error(
                    "ISO_WRITER_FAILED",
                    format!("author did not create ISO for disc {}", disc.number),
                ));
                break;
            }
            if let Err(message) =
                validate_iso(&iso, job.disc_bytes, job.final_directory_display.as_deref())
            {
                diagnostics.push(error("ISO_VALIDATION_FAILED", message));
                break;
            }
            if job.menu_enabled {
                crate::task_log::emit(
                    caller,
                    "author_check_menu",
                    disc.number as u64,
                    plan.discs.len() as u64,
                    "",
                    "",
                );
                if let Err(message) = crate::menu_verify::verify_iso_navigation(&iso) {
                    diagnostics.push(error("ISO_NAVIGATION_INVALID", message));
                    break;
                }
                diagnostics.extend(crate::menu_check::verify(
                    job,
                    disc,
                    &output,
                    &temporary,
                    &arguments_for_menu,
                    caller,
                )?);
                if diagnostics.iter().any(is_error) {
                    break;
                }
            }
            if caller.cancelled() {
                return Err("Build cancelled".into());
            }
            if !job.keep_intermediate {
                let staged_result = publication::dispatch(
                    "publish.stage",
                    json!({"Source":iso,"Directory":staging,"Name":job.iso_name(disc.number)}),
                )?;
                if !staged_result["Failure"].is_null() {
                    return Err(staged_result["Failure"].to_string());
                }
            }
            let audit_log = format!(
                "{author_command}\n{}\n{}",
                result.standard_output, result.standard_error
            );
            if let Some(store) = resume.as_mut()
                && let Some(signature) = signature.as_deref()
                && let Err(reason) = store.record(disc.number, signature, &staged_iso, &audit_log)
            {
                let message = format!("[警告] 续跑记录写入失败: {reason}");
                caller.emit(2, &message);
                diagnostics.push(warning("RESUME_WRITE_FAILED", message));
            }
            staged.push((staged_iso, job.iso_name(disc.number)));
            caller.progress(disc_ranges[disc_index].1, 100_000);
            caller.emit(1, &format!("[build] staged disc {}", disc.number));
            if !job.keep_temporary {
                cleanup_directory(&temporary, &mut diagnostics, "TEMP_CLEANUP_FAILED");
            }
            if !job.keep_intermediate {
                cleanup_file_display(
                    &iso,
                    &mut diagnostics,
                    "ISO_CLEANUP_FAILED",
                    job.final_directory_display.as_deref(),
                );
                cleanup_directory(&output, &mut diagnostics, "OUTPUT_CLEANUP_FAILED");
            }
        }
        Ok(())
    });
    author_loop?;
    if diagnostics.iter().any(is_error) || staged.len() != plan.discs.len() {
        remove_if_file(&pending_index);
        return Ok(Outcome {
            succeeded: false,
            plan: Some(plan_value),
            tracks: acquisition.tracks,
            cache_hits: acquisition.cache_hits,
            cache_rebuilt: acquisition.cache_rebuilt,
            published: Vec::new(),
            diagnostics,
            index_path: None,
        });
    }
    let files: Vec<Value> = staged
        .iter()
        .map(|(source, name)| json!({"SourcePath":source,"FileName":name}))
        .collect();
    if caller.cancelled() {
        return Err("Build cancelled".into());
    }
    let final_display = job
        .final_directory_display
        .as_deref()
        .unwrap_or(&job.final_directory);
    crate::task_log::emit(
        caller,
        "publish_start",
        0,
        files.len() as u64,
        "",
        &final_display.to_string_lossy(),
    );
    let publication = crate::metrics::measure(
        "publish",
        vec![],
        1,
        caller,
        |work, _| {
            let _active = work.enter();
            let sizes: Vec<_> = staged
                .iter()
                .map(|(path, _)| crate::metrics::file_bytes(path))
                .collect();
            let result = publication::dispatch(
                "publish.set",
                json!({
                    "IsoFiles":files,
                    "FinalDirectory":job.final_directory,
                    "PendingIndexPath":pending_index,
                    "FormalIndexPath":job.mlp_index_path,
                    "MoveStagedIsos":!job.keep_intermediate
                }),
            );
            if result
                .as_ref()
                .is_ok_and(|value| value.get("Failure").is_none_or(Value::is_null))
            {
                for bytes in sizes {
                    work.complete(bytes);
                }
            }
            result
        },
        |result| {
            result
                .as_ref()
                .is_ok_and(|value| value.get("Failure").is_none_or(Value::is_null))
        },
    )?;
    let failure = publication
        .get("Failure")
        .filter(|value| !value.is_null())
        .map(std::string::ToString::to_string)
        .map(|failure| {
            crate::gui::display_product_message(
                &staging,
                job.final_directory_display.as_deref(),
                &failure,
            )
        });
    if let Some(failure) = failure {
        diagnostics.push(error("FINAL_PUBLICATION_FAILED", failure));
    }
    let published: Vec<String> = publication
        .get("Value")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|value| value.as_str().map(str::to_owned))
        .collect();
    let succeeded = !diagnostics.iter().any(is_error) && published.len() == staged.len();
    if succeeded {
        for (index, path) in published.iter().enumerate() {
            let display_path = crate::gui::display_product_path(
                &job.final_directory,
                job.final_directory_display.as_deref(),
                Path::new(path),
            );
            crate::task_log::emit(
                caller,
                "published_iso",
                (index + 1) as u64,
                published.len() as u64,
                Path::new(path)
                    .file_name()
                    .unwrap_or_default()
                    .to_str()
                    .unwrap_or_default(),
                &display_path.to_string_lossy(),
            );
        }
        crate::task_log::emit(
            caller,
            "published_directory",
            published.len() as u64,
            published.len() as u64,
            "",
            &final_display.to_string_lossy(),
        );
    }
    if succeeded && !job.keep_intermediate {
        for (path, _) in &staged {
            cleanup_file_display(
                path,
                &mut diagnostics,
                "ISO_CLEANUP_FAILED",
                job.final_directory_display.as_deref(),
            );
        }
    }
    if succeeded && !job.resume_enabled {
        cleanup_directory(&staging, &mut diagnostics, "TEMP_CLEANUP_FAILED");
    }
    if succeeded {
        caller.progress(100, 100);
    }
    Ok(Outcome {
        succeeded,
        plan: Some(plan_value),
        tracks: acquisition.tracks,
        cache_hits: acquisition.cache_hits,
        cache_rebuilt: acquisition.cache_rebuilt,
        published,
        diagnostics,
        index_path: succeeded.then(|| job.mlp_index_path.to_string_lossy().into_owned()),
    })
}

fn iso_display_path(iso: &Path, display: Option<&Path>) -> PathBuf {
    display
        .and_then(|directory| iso.file_name().map(|name| directory.join(name)))
        .unwrap_or_else(|| iso.to_path_buf())
}

fn validate_iso(iso: &Path, disc_bytes: i64, display: Option<&Path>) -> Result<(), String> {
    let size = fs::metadata(iso).map_err(|e| e.to_string())?.len();
    if disc_bytes <= 0 || size > u64::try_from(disc_bytes).expect("positive disc capacity fits u64")
    {
        return Err(format!(
            "{} is {size} bytes, above the configured disc capacity",
            iso_display_path(iso, display).display()
        ));
    }
    crate::formats::verify_dvd_audio_filesystem(iso)?;
    let files = crate::formats::iso_list_directory(iso, "AUDIO_TS")?;
    if !files
        .iter()
        .any(|entry| entry.name.eq_ignore_ascii_case("AUDIO_TS.IFO"))
        || !files
            .iter()
            .any(|entry| entry.name.to_ascii_uppercase().ends_with(".AOB"))
    {
        return Err(format!(
            "ISO 缺少必要的 AUDIO_TS 文件：{}",
            iso_display_path(iso, display).display()
        ));
    }
    Ok(())
}

struct Acquisition {
    tracks: Vec<Value>,
    cache_hits: i32,
    cache_rebuilt: i32,
    diagnostics: Vec<Value>,
}

fn acquire(
    job: &Job,
    source_root: &str,
    tracks: &Value,
    caller: &mut dyn Callbacks,
) -> Result<Acquisition, String> {
    match job.mlp_source.as_str() {
        "mlp-batch" => {
            let encoder = job
                .encoder_library
                .clone()
                .ok_or("MLP encoder library is required")?;
            let result = mlp_workflow::execute(
                mlp_workflow::Job {
                    media_library: job.media_library.clone(),
                    encoder_library: encoder,
                    source_root: source_root.into(),
                    output_root: PathBuf::from(&job.mlp_external_directory),
                    cache_path: PathBuf::from(&job.mlp_external_directory).join("mlp-cache.json"),
                    temporary_directory: if job.mlp_batch_temp_directory.as_os_str().is_empty() {
                        job.build_directory.join("mlp-batch/temp")
                    } else {
                        job.mlp_batch_temp_directory.clone()
                    },
                    stage_directory: if job.mlp_batch_output_directory.as_os_str().is_empty() {
                        job.build_directory.join("mlp-batch/output")
                    } else {
                        job.mlp_batch_output_directory.clone()
                    },
                    sample_rate: job.mlp_sample_rate,
                    bits: job.mlp_bits,
                    dither: job.dither,
                    metadata_context: job.mlp_metadata_context.clone(),
                    encoder_identity: job.encoder_identity.clone(),
                    tracks: tracks.as_array().cloned().unwrap_or_default(),
                },
                caller,
            )?;
            Ok(Acquisition {
                tracks: result.tracks,
                cache_hits: result.cache_hits,
                cache_rebuilt: result.cache_rebuilt,
                diagnostics: result.diagnostics,
            })
        }
        "external" => {
            let result = mlp_import::execute(
                mlp_import::Job {
                    media_library: job.media_library.clone(),
                    external_root: job.mlp_external_directory.clone(),
                    source_root: source_root.into(),
                    tracks: tracks.as_array().cloned().unwrap_or_default(),
                },
                caller,
            )?;
            Ok(Acquisition {
                tracks: result.tracks,
                cache_hits: result.cache_hits,
                cache_rebuilt: result.cache_rebuilt,
                diagnostics: result.diagnostics,
            })
        }
        "lpcm" => {
            let result = lpcm::execute(
                lpcm::PrepareJob {
                    media_library: job.media_library.clone(),
                    build_directory: job.build_directory.clone(),
                    cache_path: job.build_directory.join("lpcm/lpcm-cache.json"),
                    rate: job.mlp_sample_rate,
                    bits: job.mlp_bits,
                    dither: job.dither,
                    identity: job.encoder_identity.clone(),
                    tracks: tracks.as_array().cloned().unwrap_or_default(),
                },
                caller,
            )?;
            let value = serde_json::to_value(result).map_err(|error| error.to_string())?;
            Ok(Acquisition {
                tracks: value["Tracks"].as_array().cloned().unwrap_or_default(),
                cache_hits: i32::try_from(value["CacheHits"].as_i64().unwrap_or(0))
                    .expect("LPCM cache hit counter is serialized from i32"),
                cache_rebuilt: i32::try_from(value["CacheRebuilt"].as_i64().unwrap_or(0))
                    .expect("LPCM cache rebuild counter is serialized from i32"),
                diagnostics: value["Diagnostics"].as_array().cloned().unwrap_or_default(),
            })
        }
        value => Err(format!("Unsupported MLP source: {value}")),
    }
}

fn validate(job: &Job) -> Result<(), String> {
    if job.mlp_source == "mlp-batch"
        && !job
            .encoder_library
            .as_ref()
            .is_some_and(|path| path.is_file())
    {
        return Err("MLP encoder library is missing".into());
    }
    Ok(())
}

fn write_index(job: &Job, path: &Path, plan: &Value, dry_run: bool) -> Result<(), String> {
    index::dispatch(
        "build.write_index",
        json!({
            "Path":path,
            "Plan":plan,
            "BuildDirectory":job.build_directory,
            "BuildLogPath":job.build_log_path,
            "DryRun":dry_run,
            "MlpSource":job.mlp_source,
            "MlpExternalDirectory":job.mlp_external_directory,
            "Dither":job.dither,
            "DiagnosticTitleMode":job.diagnostic_title_mode,
            "Title":job.title,
            "IsoPrefix":job.iso_prefix,
            "MenuEnabled":job.menu_enabled,
            "MenuTracksPerPage":job.menu_tracks_per_page,
            "MenuIndexMinimumAlbums":job.menu_index_minimum_albums,
            "MenuStillPictures":job.menu_still_pictures,
            "Generated":generated()
        }),
    )?;
    Ok(())
}

fn default_menu_norm() -> String {
    "pal".into()
}

fn pending_path(path: &Path) -> PathBuf {
    let mut value = path.as_os_str().to_owned();
    value.push(".pending");
    value.into()
}
fn dry_run_path(path: &Path) -> PathBuf {
    let extension = path
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or("");
    let stem = path
        .file_stem()
        .and_then(|value| value.to_str())
        .unwrap_or("");
    let name = if extension.is_empty() {
        format!("{stem}-dryrun")
    } else {
        format!("{stem}-dryrun.{extension}")
    };
    path.with_file_name(name)
}
fn reset_directory(path: &Path) -> Result<(), String> {
    remove_directory(path).map_err(|error| format!("清理目录失败 {}: {error}", path.display()))?;
    fs::create_dir_all(path).map_err(|error| error.to_string())
}
fn remove_directory(path: &Path) -> std::io::Result<()> {
    match fs::remove_dir_all(path) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        result => result,
    }
}
fn remove_file(path: &Path) -> std::io::Result<()> {
    match fs::remove_file(path) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        result => result,
    }
}
/// Existing task-end directory cleanup, reused by host staging adapters.
pub fn cleanup_directory(path: &Path, diagnostics: &mut Vec<Value>, code: &str) {
    if let Err(error) = remove_directory(path) {
        diagnostics.push(warning(
            code,
            format!("清理目录失败 {}: {error}", path.display()),
        ));
    }
}
fn cleanup_file_display(
    path: &Path,
    diagnostics: &mut Vec<Value>,
    code: &str,
    display: Option<&Path>,
) {
    if let Err(error) = remove_file(path) {
        diagnostics.push(warning(
            code,
            format!(
                "清理文件失败 {}: {error}",
                iso_display_path(path, display).display()
            ),
        ));
    }
}
fn remove_if_file(path: &Path) {
    if path.is_file() {
        let _ = fs::remove_file(path);
    }
}
struct PendingIndexCleanup(PathBuf);
impl Drop for PendingIndexCleanup {
    fn drop(&mut self) {
        remove_if_file(&self.0);
    }
}
fn independent_staging(root: &Path) -> Result<PathBuf, String> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    fs::create_dir_all(root).map_err(|error| error.to_string())?;
    loop {
        let path = root.join(format!(
            "run-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        match fs::create_dir(&path) {
            Ok(()) => return Ok(path),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error.to_string()),
        }
    }
}
fn generated() -> String {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or_default(|value| value.as_secs().to_string())
}
fn error(code: &str, message: impl Into<String>) -> Value {
    json!({"Severity":2,"Code":code,"Message":message.into()})
}
fn warning(code: &str, message: impl Into<String>) -> Value {
    json!({"Severity":1,"Code":code,"Message":message.into()})
}
fn is_error(value: &Value) -> bool {
    value.get("Severity").and_then(Value::as_i64) == Some(2)
}

trait DefaultArray {
    fn unwrap_or_default_array(self) -> Vec<Value>;
}
impl DefaultArray for Result<Value, serde_json::Error> {
    fn unwrap_or_default_array(self) -> Vec<Value> {
        self.ok()
            .and_then(|value| value.as_array().cloned())
            .unwrap_or_default()
    }
}

impl Job {
    pub(crate) fn iso_name(&self, index: usize) -> String {
        format!("{}_{}.iso", self.iso_prefix, index)
    }
}

fn update_still_expectation(index: &Path, disc: usize, count: usize) -> Result<(), String> {
    let mut value = crate::preparation::state::read_json(index).map_err(|e| e.message)?;
    if let Some(entry) = value["__discs__"].as_array_mut().and_then(|entries| {
        entries
            .iter_mut()
            .find(|entry| entry["disc"].as_u64() == Some(disc as u64))
    }) && !entry["menu"].is_null()
    {
        entry["menu"]["stills"] = json!(count);
    }
    crate::preparation::state::write_json(index, &value).map_err(|e| e.message)
}

fn disc_progress_ranges(discs: &[disc::Disc], start: u64, end: u64) -> Vec<(u64, u64)> {
    if discs.is_empty() {
        return Vec::new();
    }
    let weights: Vec<u64> = discs
        .iter()
        .map(|disc| {
            u64::try_from(disc.estimated_aob_bytes.max(disc.mlp_bytes))
                .ok()
                .filter(|&bytes| bytes > 0)
                .unwrap_or(1)
        })
        .collect();
    let total_weight = weights
        .iter()
        .copied()
        .fold(0_u128, |acc, weight| acc + u128::from(weight))
        .max(1);
    let span = end.saturating_sub(start);
    let mut cumulative = 0_u128;
    let mut cursor = start;
    let mut ranges = Vec::with_capacity(discs.len());
    for (index, weight) in weights.into_iter().enumerate() {
        cumulative += u128::from(weight);
        let next = if index + 1 == discs.len() {
            end
        } else {
            let scaled = u128::from(span) * cumulative / total_weight;
            start
                .saturating_add(u64::try_from(scaled).unwrap_or(span))
                .clamp(cursor, end)
        };
        ranges.push((cursor, next));
        cursor = next;
    }
    ranges
}

fn disc_menu_end(disc_start: u64, disc_end: u64, menu_enabled: bool) -> u64 {
    if !menu_enabled {
        return disc_start;
    }
    let span = disc_end.saturating_sub(disc_start);
    disc_start.saturating_add(span * 12 / 100).min(disc_end)
}

fn disc_author_end(disc_start: u64, disc_end: u64) -> u64 {
    let span = disc_end.saturating_sub(disc_start);
    disc_start.saturating_add(span * 98 / 100).min(disc_end)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    #[cfg(windows)]
    use std::os::windows::fs::OpenOptionsExt;

    struct RecordedCallbacks(RefCell<Vec<(i32, String)>>);

    impl Callbacks for RecordedCallbacks {
        fn emit(&mut self, stream: i32, text: &str) {
            self.0.borrow_mut().push((stream, text.to_owned()));
        }

        fn cancelled(&mut self) -> bool {
            false
        }

        fn progress(&mut self, _: u64, _: u64) {}
    }

    #[test]
    fn only_the_known_oversized_still_warning_becomes_informational() {
        let mut recorded = RecordedCallbacks(RefCell::new(Vec::new()));
        {
            let mut callbacks = AuthorCallbacks {
                parent: &mut recorded,
                disc: 1,
                total: 1,
                progress_start: 50_000,
                progress_end: 97_000,
                oversized: 0,
                coordinate_warnings: 0,
                phase: "",
                menu_stop: None,
                menu_events: None,
            };
            callbacks.emit(
                2,
                "[ERR]  Exceeding stillpic buffer limit (2 MB) at pict #17.",
            );
            callbacks.emit(2, "[ERR]  Image encoder failed");
        }
        assert_eq!(
            *recorded.0.borrow(),
            [
                (1, "[menu-cover] oversized 17".into()),
                (2, "[ERR]  Image encoder failed".into())
            ]
        );
    }

    #[test]
    fn menu_logs_and_progress_are_forwarded_before_prefetch_completion() {
        #[derive(Default)]
        struct Events {
            logs: Vec<String>,
            progress: Vec<(u64, u64)>,
        }
        impl Callbacks for Events {
            fn emit(&mut self, _: i32, text: &str) {
                self.logs.push(text.into());
            }
            fn cancelled(&mut self) -> bool {
                false
            }
            fn progress(&mut self, completed: u64, total: u64) {
                self.progress.push((completed, total));
            }
        }
        let (send, receive) = mpsc::sync_channel(64);
        let channel = MenuChannel::new(receive, 70_000, 72_400);
        let stop = AtomicBool::new(false);
        {
            let mut worker = MenuWorkerCallbacks {
                stop: &stop,
                send: &send,
            };
            worker.emit(1, "[menu-cover] background 1/4 Album");
            worker.progress(1, 4);
        }
        channel.drain_prefetch();
        let mut events = Events::default();
        assert_eq!(events.logs, [] as [String; 0]);
        assert_eq!(events.progress, [] as [(u64, u64); 0]);
        assert!(channel.assets.borrow().is_none());
        send.send(MenuEvent::Finished(MenuAssets {
            result: Ok(vec!["ready".into()]),
            diagnostics: Vec::new(),
        }))
        .unwrap();
        let assets = receive_menu(&channel, &mut events, &stop).unwrap();
        assert_eq!(assets.result.unwrap(), ["ready"]);
        assert_eq!(events.logs, ["[menu-cover] background 1/4 Album"]);
        assert_eq!(events.progress, [(72_400, 100_000)]);
    }

    #[test]
    fn disc_progress_ranges_weight_discs_and_separate_menu_and_author() {
        let make_disc = |number: usize, aob_bytes: i64| disc::Disc {
            number,
            albums: Vec::new(),
            groups: Vec::new(),
            tracks: Vec::new(),
            mlp_bytes: aob_bytes,
            estimated_aob_bytes: aob_bytes,
        };
        let discs = [make_disc(1, 6_000), make_disc(2, 4_000)];
        let ranges = disc_progress_ranges(&discs, 50_000, 97_000);
        assert_eq!(ranges, [(50_000, 78_200), (78_200, 97_000)]);
        let (s1, e1) = ranges[0];
        let menu_end = disc_menu_end(s1, e1, true);
        let author_end = disc_author_end(s1, e1);
        assert!(s1 < menu_end && menu_end < author_end && author_end < e1);
        assert_eq!(disc_menu_end(s1, e1, false), s1);
    }

    #[cfg(windows)]
    #[test]
    fn locked_iso_cleanup_warns_and_preserves_file_until_unlocked() {
        let directory = std::env::temp_dir().join(format!(
            "dvda-cleanup-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&directory).unwrap();
        let file = directory.join("中文.iso");
        fs::write(&file, b"verified ISO artifact").unwrap();
        let locked = fs::OpenOptions::new()
            .read(true)
            .share_mode(1)
            .open(&file)
            .unwrap();
        let mut diagnostics = Vec::new();
        cleanup_file_display(&file, &mut diagnostics, "ISO_CLEANUP_FAILED", None);
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0]["Code"], "ISO_CLEANUP_FAILED");
        assert_eq!(diagnostics[0]["Severity"], 1);
        assert_eq!(fs::read(&file).unwrap(), b"verified ISO artifact");
        for (language, prefix) in [
            ("zh", "清理文件失败"),
            ("en", "Could not remove file"),
            ("ja", "ファイルを削除できません"),
        ] {
            let translated = crate::localization::translate(
                language,
                diagnostics[0]["Message"].as_str().unwrap(),
            );
            assert!(translated.starts_with(prefix), "{language}: {translated}");
            assert!(translated.contains(&*file.to_string_lossy()));
        }
        drop(locked);
        diagnostics.clear();
        cleanup_file_display(&file, &mut diagnostics, "ISO_CLEANUP_FAILED", None);
        cleanup_file_display(&file, &mut diagnostics, "ISO_CLEANUP_FAILED", None);
        assert_eq!(diagnostics, [] as [serde_json::Value; 0]);
        assert!(!file.exists());
        fs::remove_dir(directory).unwrap();
    }
}
