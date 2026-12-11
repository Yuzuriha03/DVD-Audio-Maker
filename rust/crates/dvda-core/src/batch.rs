//! Batch MLP encoding through typed native APIs, with bounded worker/event queues.
use crate::{
    encoder,
    media::{self, Failure, Outcome, temporary_path},
    pcm,
};
use dvda_native::media::{Callbacks, Operation, OutputFormat, Request};
use serde::Deserialize;
use serde_json::json;
use std::{
    cell::RefCell,
    collections::HashSet,
    fs,
    panic::{AssertUnwindSafe, catch_unwind},
    path::{Path, PathBuf},
    sync::{
        Mutex,
        atomic::{AtomicBool, AtomicUsize, Ordering},
        mpsc::{self, SyncSender},
    },
    time::Duration,
};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Track {
    pub source_path: String,
    pub work_name: String,
    pub display_name: String,
    pub duration_seconds: f64,
    #[serde(default)]
    pub source_identity: serde_json::Value,
    #[serde(default)]
    pub source_evidence: serde_json::Value,
}
#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Job {
    pub media_library: PathBuf,
    pub encoder_library: PathBuf,
    pub temporary_directory: PathBuf,
    pub output_directory: PathBuf,
    pub sample_rate: i32,
    pub bits: i32,
    #[serde(default = "dvda_native::media::default_dither")]
    pub dither: bool,
    pub metadata_context: String,
    pub tracks: Vec<Track>,
}
fn missing(message: &str) -> Failure {
    Failure {
        kind: "Io",
        code: Some(2),
        message: message.into(),
    }
}
fn validate(job: &Job) -> Result<(), Failure> {
    if !job.metadata_context.is_empty() && !Path::new(&job.metadata_context).is_file() {
        return Err(missing("找不到显式 MLP 元数据上下文。"));
    }
    if !matches!(
        job.sample_rate,
        44100 | 48000 | 88200 | 96000 | 176_400 | 192_000
    ) {
        return Err(Failure::new(
            "InvalidData",
            &format!("不支持的目标采样率: {}", job.sample_rate),
        ));
    }
    if !matches!(job.bits, 16 | 20 | 24) {
        return Err(Failure::new(
            "InvalidData",
            &format!("不支持的目标位深: {}", job.bits),
        ));
    }
    if job.tracks.is_empty() {
        return Err(Failure::new("InvalidData", "编码任务不包含任何音轨。"));
    }
    let mut names = HashSet::new();
    for track in &job.tracks {
        if !Path::new(&track.source_path).is_file() {
            return Err(missing("找不到待编码音源。"));
        }
        if track.work_name.is_empty()
            || !track
                .work_name
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
            || !names.insert(track.work_name.to_ascii_lowercase())
        {
            return Err(Failure::new(
                "InvalidData",
                &format!("工作文件名必须是唯一的安全 ASCII 名称: {}", track.work_name),
            ));
        }
        if !track.duration_seconds.is_finite() || track.duration_seconds < 0.0 {
            return Err(Failure::new("InvalidData", "无效的音轨时长。"));
        }
        if job
            .output_directory
            .join(format!("{}.mlp", track.work_name))
            .is_file()
        {
            return Err(Failure::new("Io", "拒绝覆盖已有的暂存 MLP 文件。"));
        }
    }
    Ok(())
}
struct Folder(PathBuf);
impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
struct Events<'a> {
    index: usize,
    track: &'a Track,
    send: SyncSender<String>,
    stop: &'a AtomicBool,
    media_phase: bool,
    previous: i32,
    errors: String,
}
impl Events<'_> {
    fn event(&self, kind: &str, value: &serde_json::Value) {
        let event =
            json!({"Kind":kind,"Track":self.index,"Name":self.track.display_name,"Value":value})
                .to_string();
        if self.send.send(event).is_err() {
            self.stop.store(true, Ordering::Release);
        }
    }
    fn check(&mut self) -> Result<(), Failure> {
        if self.cancelled() {
            Err(Failure::new("Cancelled", "Batch encoding cancelled"))
        } else {
            Ok(())
        }
    }
}
impl Callbacks for Events<'_> {
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_precision_loss,
        reason = "FFmpeg microsecond progress retains the established clamped integer percentage"
    )]
    fn emit(&mut self, stream: i32, text: &str) {
        if self.media_phase {
            let text = text.trim_end_matches(['\r', '\n']);
            if stream == 2 {
                if text.starts_with("Number of samples:") {
                    return;
                }
                self.errors.push_str(text);
                self.errors.push_str("\r\n");
                self.event("PcmError", &json!(text));
            } else if self.track.duration_seconds > 0.0
                && let Some(value) = text.strip_prefix("out_time_us=")
                && let Ok(microseconds) = value.trim().parse::<i64>()
            {
                let percent = (microseconds as f64 / (self.track.duration_seconds * 10000.0))
                    .clamp(0.0, 99.0) as i32;
                if percent != self.previous {
                    self.previous = percent;
                    self.event("PcmProgress", &json!(percent));
                }
            }
        } else if stream == 4 {
            match serde_json::from_str(text) {
                Ok(value) => self.event("Encoded", &value),
                Err(_) => self.event("Detail", &json!(text)),
            }
        } else {
            self.event("Detail", &json!(text));
        }
    }
    fn cancelled(&mut self) -> bool {
        self.stop.load(Ordering::Acquire)
    }
}
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "The validated finite timer is nonnegative, below u32::MAX, and intentionally truncated"
)]
fn timeout(seconds: f64, factor: f64) -> Result<u64, Failure> {
    let millis = (seconds * factor + 120.0).max(300.0) * 1000.0;
    // Preserve the timer range accepted by the previous CancellationTokenSource.
    if !millis.is_finite() || millis > f64::from(u32::MAX - 1) {
        return Err(Failure::new(
            "ArgumentOutOfRange",
            "Timeout exceeds the supported timer range",
        ));
    }
    Ok(millis.trunc() as u64)
}
#[allow(
    clippy::too_many_lines,
    reason = "One worker keeps PCM reuse, decoding, encoding, cancellation, and cleanup ordered"
)]
fn track(
    job: &Job,
    index: usize,
    send: SyncSender<String>,
    stop: &AtomicBool,
    pcm_signature: &str,
) -> Result<(), Failure> {
    let track = &job.tracks[index];
    let mut events = Events {
        index,
        track,
        send,
        stop,
        media_phase: true,
        previous: -1,
        errors: String::new(),
    };
    events.check()?;
    let path = temporary_path(&job.temporary_directory.join("track"));
    fs::create_dir(&path)?;
    let folder = Folder(path);
    let result = (|| -> Result<(), Failure> {
        events.event("Started", &json!(null));
        events.event("PcmStarted", &json!(null));
        if let Some(prepared) = track
            .source_evidence
            .get("PreparedMlpPath")
            .and_then(serde_json::Value::as_str)
            .map(Path::new)
        {
            let valid = track
                .source_evidence
                .get("PreparedMlpIdentity")
                .is_some_and(|expected| {
                    crate::identity::equivalent(
                        expected,
                        &crate::identity::compute(&prepared.to_string_lossy())
                            .unwrap_or(serde_json::Value::Null),
                    )
                })
                && track
                    .source_evidence
                    .get("PreparedMlpSignature")
                    .and_then(serde_json::Value::as_str)
                    == Some(pcm_signature)
                && track
                    .source_evidence
                    .get("SourceIdentity")
                    .is_some_and(|source| {
                        crate::identity::equivalent(source, &track.source_identity)
                    });
            if valid {
                events.check()?;
                let destination = job
                    .output_directory
                    .join(format!("{}.mlp", track.work_name));
                let bytes = fs::metadata(prepared)?.len();
                dvda_native::files::move_file(prepared, &destination, false)?;
                events.event("PcmFinished", &json!(null));
                events.media_phase = false;
                events.emit(4, &json!({"Bytes":bytes}).to_string());
                return Ok(());
            }
        }
        let mut decoded = folder.0.join("decoded.wav");
        let prepared = folder.0.join("input.wav");
        let reused = crate::audio::reusable_production_pcm(
            &track.source_evidence,
            &track.source_identity,
            pcm_signature,
            job.sample_rate,
            job.bits,
            &mut events,
        )?;
        if reused.is_none() {
            let result = media::execute(
                media::Job {
                    library: job.media_library.clone(),
                    replace: false,
                    timeout_millis: Some(timeout(track.duration_seconds, 2.0)?),
                    request: Request {
                        operation: Operation::Audio,
                        rate: u32::try_from(job.sample_rate)
                            .expect("sample rate is validated before workers start"),
                        bits: u32::try_from(job.bits)
                            .expect("bit depth is validated as 16, 20, or 24"),
                        output_format: OutputFormat::Wave,
                        soxr: false,
                        dither: job.dither,
                        compression: 8,
                        cover: false,
                        input: track.source_path.clone(),
                        output: Some(decoded.to_string_lossy().into_owned()),
                        tags: vec![],
                    },
                },
                &mut events,
            );
            if let Some(error) = result.failure {
                return Err(error);
            }
            if result.exit_code != Some(0) {
                return Err(Failure::new(
                    "InvalidOperation",
                    &format!(
                        "音源转换失败：{}（FFmpeg 退出码 {}）。{}",
                        track.display_name,
                        result.exit_code.unwrap_or(-1),
                        events.errors.trim()
                    ),
                ));
            }
        }
        events.event("PcmFinished", &json!(null));
        let prepared = if let Some(path) = reused {
            path
        } else {
            decoded =
                pcm::prepare_wave(&decoded, &prepared, job.sample_rate, job.bits, &mut events)?;
            decoded
        };
        events.media_phase = false;
        let result = encoder::execute(
            encoder::Job {
                library: job.encoder_library.clone(),
                wave: prepared.to_string_lossy().into_owned(),
                destination: job
                    .output_directory
                    .join(format!("{}.mlp", track.work_name)),
                metadata_context: job.metadata_context.clone(),
                timeout_millis: Some(timeout(track.duration_seconds, 3.0)?),
            },
            &mut events,
        );
        if let Some(error) = result.failure {
            return Err(error);
        }
        Ok(())
    })();
    fs::remove_dir_all(&folder.0)
        .map_err(Failure::from)
        .and(result)
}

fn worker_count(tracks: usize) -> usize {
    crate::options::WorkBudget::audio().workers(crate::options::worker_count(tracks), tracks)
}

pub fn execute(job: Job, caller: &mut dyn Callbacks) -> Outcome {
    execute_with(job, caller, |_, _, _| Ok(())).0
}

#[allow(
    clippy::needless_pass_by_value,
    reason = "The public typed batch adapter retains its owned-job API while its measured helper borrows"
)]
pub fn execute_with<R, F>(job: Job, caller: &mut dyn Callbacks, finalize: F) -> (Outcome, Vec<R>)
where
    R: Send,
    F: Fn(usize, &Track, &mut dyn Callbacks) -> Result<R, Failure> + Sync,
{
    crate::metrics::measure(
        "mlp_batch",
        vec![job.temporary_directory.clone()],
        worker_count(job.tracks.len()),
        caller,
        |work, caller| execute_measured_with(&job, caller, work, &finalize),
        |(outcome, _)| outcome.failure.is_none() && outcome.exit_code == Some(0),
    )
}

struct BatchState<R> {
    log_send: RefCell<Option<SyncSender<String>>>,
    log_receive: mpsc::Receiver<String>,
    complete_send: RefCell<Option<SyncSender<(usize, R)>>>,
    complete_receive: mpsc::Receiver<(usize, R)>,
    results: RefCell<Vec<Option<R>>>,
    stop: AtomicBool,
    external: AtomicBool,
    first_error: Mutex<Option<Failure>>,
}

impl<R> BatchState<R> {
    fn new(workers: usize, tracks: usize) -> Self {
        let (log_send, log_receive) = mpsc::sync_channel(64);
        let (complete_send, complete_receive) = mpsc::sync_channel(workers * 2);
        Self {
            log_send: RefCell::new(Some(log_send)),
            log_receive,
            complete_send: RefCell::new(Some(complete_send)),
            complete_receive,
            results: RefCell::new((0..tracks).map(|_| None).collect()),
            stop: AtomicBool::new(false),
            external: AtomicBool::new(false),
            first_error: Mutex::new(None),
        }
    }

    fn drain(&self, caller: &mut dyn Callbacks) {
        let callbacks = catch_unwind(AssertUnwindSafe(|| {
            loop {
                while let Ok((index, result)) = self.complete_receive.try_recv() {
                    self.results.borrow_mut()[index] = Some(result);
                }
                if caller.cancelled() {
                    self.external.store(true, Ordering::Release);
                    self.stop.store(true, Ordering::Release);
                }
                match self.log_receive.recv_timeout(Duration::from_millis(20)) {
                    Ok(event) => caller.emit(5, &event),
                    Err(mpsc::RecvTimeoutError::Timeout) => (),
                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                }
            }
        }));
        if callbacks.is_err() {
            self.stop.store(true, Ordering::Release);
            let mut log_open = true;
            let mut complete_open = true;
            while log_open || complete_open {
                let mut progressed = false;
                if complete_open {
                    match self.complete_receive.try_recv() {
                        Ok((index, result)) => {
                            self.results.borrow_mut()[index] = Some(result);
                            progressed = true;
                        }
                        Err(mpsc::TryRecvError::Empty) => {}
                        Err(mpsc::TryRecvError::Disconnected) => complete_open = false,
                    }
                }
                if log_open {
                    match self.log_receive.try_recv() {
                        Ok(_) => progressed = true,
                        Err(mpsc::TryRecvError::Empty) => {}
                        Err(mpsc::TryRecvError::Disconnected) => log_open = false,
                    }
                }
                if !progressed && (log_open || complete_open) {
                    std::thread::sleep(Duration::from_millis(2));
                }
            }
            let mut first = self.first_error.lock().unwrap();
            *first = Some(Failure::new(
                "InvalidOperation",
                "Panic caught in batch callback",
            ));
        }
        while let Ok((index, result)) = self.complete_receive.try_recv() {
            self.results.borrow_mut()[index] = Some(result);
        }
    }

    fn finish(self) -> Result<Vec<R>, Failure> {
        if self.external.load(Ordering::Acquire) {
            return Err(Failure::new("Cancelled", "Batch encoding cancelled"));
        }
        if let Some(error) = self.first_error.into_inner().unwrap() {
            return Err(error);
        }
        Ok(self.results.into_inner().into_iter().flatten().collect())
    }
}

struct BatchWorker<'a, R, F> {
    job: &'a Job,
    work: &'a crate::metrics::Work,
    finalize: &'a F,
    next: &'a AtomicUsize,
    stop: &'a AtomicBool,
    first_error: &'a Mutex<Option<Failure>>,
    pcm_signature: &'a str,
    result: std::marker::PhantomData<R>,
}

fn run_worker<R, F>(
    context: &BatchWorker<'_, R, F>,
    send: &SyncSender<String>,
    complete_send: &SyncSender<(usize, R)>,
) where
    R: Send,
    F: Fn(usize, &Track, &mut dyn Callbacks) -> Result<R, Failure> + Sync,
{
    let BatchWorker {
        job,
        work,
        finalize,
        next,
        stop,
        first_error,
        pcm_signature,
        result: _,
    } = context;
    let result = catch_unwind(AssertUnwindSafe(|| -> Result<(), Failure> {
        while !stop.load(Ordering::Acquire) {
            let index = next.fetch_add(1, Ordering::Relaxed);
            if index >= job.tracks.len() {
                break;
            }
            let _active = work.enter();
            let bytes = crate::metrics::file_bytes(&job.tracks[index].source_path);
            track(job, index, send.clone(), stop, pcm_signature)?;
            let info = &job.tracks[index];
            let mut events = Events {
                index,
                track: info,
                send: send.clone(),
                stop,
                media_phase: false,
                previous: -1,
                errors: String::new(),
            };
            let finalized = finalize(index, info, &mut events)?;
            if complete_send.send((index, finalized)).is_err() {
                return Err(Failure::new(
                    "InvalidOperation",
                    "Batch result receiver stopped unexpectedly",
                ));
            }
            work.complete(bytes);
        }
        Ok(())
    }))
    .unwrap_or_else(|_| {
        Err(Failure::new(
            "InvalidOperation",
            "Panic caught in encoding worker",
        ))
    });
    if let Err(error) = result {
        let mut first = first_error.lock().unwrap();
        if first.is_none() {
            *first = Some(error);
        }
        stop.store(true, Ordering::Release);
    }
}

fn execute_measured_with<R, F>(
    job: &Job,
    caller: &mut dyn Callbacks,
    work: &crate::metrics::Work,
    finalize: &F,
) -> (Outcome, Vec<R>)
where
    R: Send,
    F: Fn(usize, &Track, &mut dyn Callbacks) -> Result<R, Failure> + Sync,
{
    let result = (|| -> Result<Vec<R>, Failure> {
        validate(job)?;
        let pcm_signature = crate::audio::production_pcm_signature(
            &job.media_library,
            job.sample_rate,
            job.bits,
            job.dither,
        )
        .map_err(|error| Failure::new("InvalidData", &error))?;
        fs::create_dir_all(&job.temporary_directory)?;
        fs::create_dir_all(&job.output_directory)?;
        if caller.cancelled() {
            return Err(Failure::new("Cancelled", "Batch encoding cancelled"));
        }
        let count = worker_count(job.tracks.len());
        let next = AtomicUsize::new(0);
        let state = BatchState::new(count, job.tracks.len());
        std::thread::scope(|scope| {
            for _ in 0..count {
                let send = state.log_send.borrow().as_ref().unwrap().clone();
                let complete_send = state.complete_send.borrow().as_ref().unwrap().clone();
                let context = BatchWorker {
                    job,
                    work,
                    finalize,
                    next: &next,
                    stop: &state.stop,
                    first_error: &state.first_error,
                    pcm_signature: &pcm_signature,
                    result: std::marker::PhantomData,
                };
                scope.spawn(move || run_worker(&context, &send, &complete_send));
            }
            state.log_send.borrow_mut().take();
            state.complete_send.borrow_mut().take();
            state.drain(caller);
        });
        state.finish()
    })();
    match result {
        Ok(results) => (
            Outcome {
                exit_code: Some(0),
                failure: None,
            },
            results,
        ),
        Err(error) => (
            Outcome {
                exit_code: None,
                failure: Some(error),
            },
            Vec::new(),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::{Folder, worker_count};
    use crate::{
        formats,
        media::temporary_path,
        pcm::{self, prepare_wave, reusable_wave},
    };
    use dvda_native::media::Callbacks;
    use std::{fs, io::Cursor};

    fn wave(bits: u16, valid: u16, channels: u16, mask: u32, sample: i32) -> Vec<u8> {
        let width = bits / 8;
        let size = u32::from(width * channels);
        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"RIFF");
        bytes.extend_from_slice(&(60 + size + (size & 1)).to_le_bytes());
        bytes.extend_from_slice(b"WAVEfmt ");
        bytes.extend_from_slice(&40u32.to_le_bytes());
        bytes.extend_from_slice(&0xfffeu16.to_le_bytes());
        bytes.extend_from_slice(&channels.to_le_bytes());
        bytes.extend_from_slice(&48000u32.to_le_bytes());
        bytes.extend_from_slice(&(48000 * size).to_le_bytes());
        bytes.extend_from_slice(&(width * channels).to_le_bytes());
        bytes.extend_from_slice(&bits.to_le_bytes());
        bytes.extend_from_slice(&22u16.to_le_bytes());
        bytes.extend_from_slice(&valid.to_le_bytes());
        bytes.extend_from_slice(&mask.to_le_bytes());
        bytes.extend_from_slice(&[1, 0, 0, 0, 0, 0, 16, 0, 128, 0, 0, 170, 0, 56, 155, 113]);
        bytes.extend_from_slice(b"data");
        bytes.extend_from_slice(&size.to_le_bytes());
        for _ in 0..channels {
            bytes.extend_from_slice(&sample.to_le_bytes()[..width as usize]);
        }
        if size & 1 != 0 {
            bytes.push(0);
        }
        bytes
    }

    struct Cancel {
        polls: usize,
        at: usize,
    }

    impl Callbacks for Cancel {
        fn emit(&mut self, _: i32, _: &str) {}
        fn cancelled(&mut self) -> bool {
            self.polls += 1;
            self.polls >= self.at
        }
    }

    #[test]
    fn reuse_requires_matching_storage_precision_and_unmapped_layout() {
        for (stored, valid, target, channels, mask, expected) in [
            (16, 16, 16, 2, 3, true),
            (24, 24, 24, 1, 4, true),
            (24, 20, 20, 6, 0x3f, true),
            (16, 16, 16, 2, 0, true),
            (24, 24, 20, 2, 3, false), // Native media currently labels 20-bit WAV as 24-bit.
            (32, 24, 24, 2, 3, false),
            (16, 16, 24, 2, 3, false),
            (24, 20, 24, 2, 3, false),
            (24, 24, 24, 6, 0x60f, false),
            (24, 24, 24, 6, 0x633, false), // Conflicting surround mask: normalizer rejects it.
        ] {
            assert_eq!(
                reusable_wave(
                    &mut Cursor::new(wave(stored, valid, channels, mask, -16)),
                    48000,
                    target,
                    &mut pcm::NoEvents,
                )
                .unwrap(),
                expected,
                "stored={stored}, valid={valid}, target={target}, mask={mask:X}",
            );
        }
    }

    #[test]
    fn reuse_checks_precision_rate_structure_and_cancellation() {
        for sample in [1, -1, 15, -15] {
            let error = reusable_wave(
                &mut Cursor::new(wave(24, 20, 1, 4, sample)),
                48000,
                20,
                &mut pcm::NoEvents,
            )
            .unwrap_err();
            assert_eq!(error.kind, "InvalidData");
            assert!(error.message.contains("精度"));
        }
        for sample in [0, 16, -16, 0x007f_fff0, -0x0080_0000] {
            assert!(
                reusable_wave(
                    &mut Cursor::new(wave(24, 20, 1, 4, sample)),
                    48000,
                    20,
                    &mut pcm::NoEvents,
                )
                .unwrap()
            );
        }
        let good = wave(16, 16, 2, 3, 0);
        assert!(reusable_wave(&mut Cursor::new(&good), 44100, 16, &mut pcm::NoEvents).is_err());
        assert!(reusable_wave(&mut Cursor::new(&good), 48000, 18, &mut pcm::NoEvents).is_err());
        assert!(
            reusable_wave(
                &mut Cursor::new(&good[..good.len() - 1]),
                48000,
                16,
                &mut pcm::NoEvents
            )
            .is_err()
        );
        assert!(
            reusable_wave(
                &mut Cursor::new(wave(16, 16, 2, 4, 0)),
                48000,
                16,
                &mut pcm::NoEvents
            )
            .is_err()
        );

        for (bits, stored, at) in [(16, 16, 1), (16, 16, 2), (20, 24, 2), (20, 24, 3)] {
            let error = reusable_wave(
                &mut Cursor::new(wave(stored, bits, 1, 4, 0)),
                48000,
                i32::from(bits),
                &mut Cancel { polls: 0, at },
            )
            .unwrap_err();
            assert_eq!(error.kind, "Cancelled");
        }
    }

    #[test]
    fn preparation_reuses_owned_file_or_falls_back_to_normalization() {
        let folder = Folder(temporary_path(
            &std::env::current_dir().unwrap().join("batch-test"),
        ));
        fs::create_dir(&folder.0).unwrap();
        let decoded = folder.0.join("decoded.wav");
        let prepared = folder.0.join("input.wav");
        let bytes = wave(24, 24, 1, 4, -16);
        fs::write(&decoded, &bytes).unwrap();
        assert_eq!(
            prepare_wave(&decoded, &prepared, 48000, 24, &mut pcm::NoEvents).unwrap(),
            decoded
        );
        assert_eq!(fs::read(&decoded).unwrap(), bytes);
        assert!(!prepared.exists());
        assert_eq!(
            prepare_wave(&decoded, &prepared, 48000, 20, &mut pcm::NoEvents).unwrap(),
            prepared
        );
        assert!(!decoded.exists());
        let layout = formats::read_wav_layout(prepared.to_str().unwrap()).unwrap();
        assert_eq!(layout.valid_bits, 20);
        assert_eq!(&fs::read(&prepared).unwrap()[68..71], &bytes[68..71]);
    }

    #[test]
    fn automatic_workers_follow_detected_parallelism_budget_and_caps() {
        let detected = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
        let budget = crate::options::WorkBudget::audio();
        for tracks in [usize::MAX, 2, 0, 99] {
            assert_eq!(worker_count(tracks), budget.workers(detected, tracks));
        }
    }
}
