use crate::{
    Call, Cancel, Emit,
    ffmpeg::{
        AV_CODEC_ID_PCM_F32LE, AV_CODEC_ID_PCM_F64LE, AV_CODEC_ID_PCM_S8, AV_CODEC_ID_PCM_S16LE,
        AV_CODEC_ID_PCM_S24LE, AV_CODEC_ID_PCM_S32LE, AV_CODEC_ID_PCM_U8,
        AV_DISPOSITION_ATTACHED_PIC, EINVAL, EIO, ENOMEM, EOF, EXIT, Format, INVALID, Interrupt,
        Rational, VaList, av_channel_layout_default, av_channel_layout_from_mask, av_dict_free,
        av_dict_iterate, av_dict_set, av_find_input_format, av_get_bits_per_sample,
        av_get_media_type_string, av_log_default_callback, av_log_format_line2,
        av_log_set_callback, av_packet_alloc, av_packet_free, av_packet_unref, av_read_frame,
        av_rescale, av_strerror, avcodec_get_name, avformat_alloc_context, avformat_close_input,
        avformat_find_stream_info, avformat_new_stream, avformat_open_input, done, streams, text,
    },
};
use std::{
    cell::Cell,
    ffi::{CStr, CString, c_char, c_void},
    io::Write,
    ptr,
    sync::Once,
};
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Request {
    pub size: u32,
    pub abi: u32,
    pub operation: u32,
    pub rate: u32,
    pub bits: u32,
    pub output_format: u32,
    pub soxr: u32,
    pub dither: u32,
    pub compression: u32,
    pub cover: u32,
    pub tag_count: u32,
    pub input: *const c_char,
    pub output: *const c_char,
    pub tags: *const *const c_char,
}
const AV_LOG_ERROR: i32 = 16;
static INSTALL_LOGGER: Once = Once::new();

#[derive(Clone, Copy)]
pub(crate) enum LogTarget {
    Media(Call),
    Menu,
}

thread_local! {
    static ACTIVE: Cell<Option<LogTarget>> = const { Cell::new(None) };
}
unsafe extern "C" fn logger(
    context: *mut c_void,
    level: i32,
    format: *const c_char,
    arguments: VaList,
) {
    let call = match ACTIVE.try_with(Cell::get).ok().flatten() {
        Some(LogTarget::Media(call)) if level <= AV_LOG_ERROR => call,
        Some(_) if level > AV_LOG_ERROR => return,
        Some(LogTarget::Menu) | None => {
            // SAFETY: FFmpeg supplied these arguments to its log callback.
            unsafe { av_log_default_callback(context, level, format, arguments) };
            return;
        }
        Some(LogTarget::Media(_)) => return,
    };
    let mut buffer = [0i8; 2048];
    let mut print_prefix = 0;
    // SAFETY: FFmpeg supplies its logging arguments; the local buffer is writable.
    unsafe {
        av_log_format_line2(
            context,
            level,
            format,
            arguments,
            buffer.as_mut_ptr().cast(),
            i32::try_from(buffer.len()).expect("FFmpeg log buffer fits in i32"),
            &raw mut print_prefix,
        );
    }
    buffer[2047] = 0;
    if let Some(emit) = call.emit {
        // SAFETY: the active call's scoped guard keeps its callback context live.
        unsafe { emit(call.state, 2, buffer.as_ptr().cast()) };
    }
}
pub(crate) struct LogGuard(Option<LogTarget>);

impl LogGuard {
    pub(crate) fn new(target: LogTarget) -> Self {
        // SAFETY: Once serializes installation of the process-wide callback.
        INSTALL_LOGGER.call_once(|| unsafe { av_log_set_callback(Some(logger)) });
        Self(ACTIVE.with(|active| active.replace(Some(target))))
    }
}

impl Drop for LogGuard {
    fn drop(&mut self) {
        ACTIVE.with(|active| active.set(self.0));
    }
}

struct InputFormat(*mut Format);

impl Drop for InputFormat {
    fn drop(&mut self) {
        // SAFETY: the guard owns the context, and FFmpeg accepts a null context.
        unsafe { avformat_close_input(&raw mut self.0) };
    }
}
pub(crate) unsafe extern "C" fn interrupted(state: *mut c_void) -> i32 {
    unsafe { i32::from((*(state.cast::<Call>())).cancelled()) }
}
fn quoted(value: &str) -> String {
    let mut out = String::from("\"");
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            ch if ch < ' ' => {
                let _ = std::fmt::Write::write_fmt(&mut out, format_args!("\\u{:04x}", ch as u32));
            }
            ch => out.push(ch),
        }
    }
    out.push('"');
    out
}
/// # Safety
/// `metadata` must be NULL or a valid `AVDictionary` that stays alive and unmodified for the
/// call. Entries are copied into the returned string.
unsafe fn dictionary(metadata: *const c_void) -> String {
    unsafe {
        let mut entries = Vec::new();
        let mut entry = ptr::null();
        loop {
            entry = av_dict_iterate(metadata, entry);
            if entry.is_null() {
                break;
            }
            entries.push(format!(
                "{}:{}",
                quoted(&text((*entry).key)),
                quoted(&text((*entry).value))
            ));
        }
        format!("{{{}}}", entries.join(","))
    }
}
/// # Safety
/// `format` must be an open `AVFormatContext` whose stream information has been read, owned
/// by the caller and alive for the call. `call` must be the active request.
unsafe fn probe(call: &Call, format: *mut Format) {
    unsafe {
        let mut records = Vec::new();
        for (index, stream) in streams(format).into_iter().enumerate() {
            let stream = &*stream;
            let p = &*stream.codecpar();
            let base = stream.time_base();
            let bits = if p.bits_per_raw_sample() != 0 {
                p.bits_per_raw_sample()
            } else {
                av_get_bits_per_sample(p.codec_id())
            };
            let duration = if stream.duration() == i64::MIN {
                String::from("null")
            } else {
                stream.duration().to_string()
            };
            records.push(format!("{{\"index\":{index},\"codec_type\":{},\"codec_name\":{},\"sample_rate\":{},\"channels\":{},\"bits_per_raw_sample\":{bits},\"width\":{},\"height\":{},\"duration_ts\":{duration},\"time_base\":\"{}/{}\",\"tags\":{}}}",quoted(&text(av_get_media_type_string(p.codec_type()))),quoted(&text(avcodec_get_name(p.codec_id()))),p.sample_rate(),p.ch_layout().nb_channels(),p.width(),p.height(),base.num,base.den,dictionary(stream.metadata())));
        }
        let duration = if (*format).duration() == i64::MIN {
            String::from("null")
        } else {
            #[expect(
                clippy::cast_precision_loss,
                reason = "The diagnostic protocol formats FFmpeg's i64 microseconds as decimal seconds"
            )]
            let seconds = (*format).duration() as f64 / 1_000_000.0;
            format!("{seconds:.9}")
        };
        call.message(
            1,
            &format!(
                "{{\"streams\":[{}],\"format\":{{\"duration\":{duration},\"tags\":{}}}}}",
                records.join(","),
                dictionary((*format).metadata())
            ),
        );
    }
}
/// # Safety
/// `format` must be an open `AVFormatContext` whose stream information has been read, owned
/// by the caller and alive for the call. The packet allocated here is freed before return.
unsafe fn packets(call: &Call, format: *mut Format) -> Result<(), i32> {
    unsafe {
        let streams = streams(format);
        let index = streams
            .iter()
            .position(|s| (*(**s).codecpar()).codec_type() == 1)
            .ok_or(-1_381_258_232)?;
        let stream_index = i32::try_from(index).map_err(|_| INVALID)?;
        let base = (*streams[index]).time_base();
        let time = f64::from(base.num) / f64::from(base.den);
        let mut packet = av_packet_alloc();
        if packet.is_null() {
            return Err(ENOMEM);
        }
        let result = (|| {
            loop {
                if call.cancelled() {
                    return Err(EXIT);
                }
                let status = av_read_frame(format, packet);
                if status == EOF {
                    return Ok(());
                }
                done(status)?;
                if (*packet).stream_index() == stream_index {
                    let pts = if (*packet).pts() == i64::MIN {
                        0.0
                    } else {
                        #[expect(
                            clippy::cast_precision_loss,
                            reason = "Packet diagnostics intentionally convert FFmpeg timestamps to floating-point seconds"
                        )]
                        let seconds = (*packet).pts() as f64 * time;
                        seconds
                    };
                    #[expect(
                        clippy::cast_precision_loss,
                        reason = "Packet diagnostics intentionally convert FFmpeg durations to floating-point seconds"
                    )]
                    let duration = (*packet).duration() as f64 * time;
                    call.message(
                        1,
                        &format!(
                            "{pts:.9},{:.9},{},{}",
                            duration,
                            (*packet).size(),
                            (*packet).pos()
                        ),
                    );
                }
                av_packet_unref(packet);
            }
        })();
        av_packet_free(&raw mut packet);
        result
    }
}
/// # Safety
/// `format` must be an open `AVFormatContext` whose stream information has been read, owned
/// by the caller and alive for the call. `request.output` must be a valid NUL-terminated path.
/// The attached picture bytes are only read during the call.
unsafe fn cover(request: &Request, format: *mut Format) -> Result<(), i32> {
    unsafe {
        if request.output.is_null() {
            return Err(EINVAL);
        }
        for stream in streams(format) {
            if (*stream).disposition() & AV_DISPOSITION_ATTACHED_PIC == 0 {
                continue;
            }
            let packet = (*stream).attached_pic();
            if packet.size() < 0 || packet.data().is_null() {
                return Err(INVALID);
            }
            let mut file = std::fs::File::create(text(request.output))
                .map_err(|error| crate::media_convert::open_error(&error))?;
            file.write_all(std::slice::from_raw_parts(
                packet.data(),
                usize::try_from(packet.size()).map_err(|_| INVALID)?,
            ))
            .map_err(|_| EIO)?;
            file.flush().map_err(|_| EIO)?;
            return Ok(());
        }
        Err(-1_381_258_232)
    }
}
#[cfg(target_os = "android")]
fn input_url(path: &str) -> String {
    path.strip_prefix("/proc/self/fd/")
        .filter(|fd| fd.parse::<i32>().is_ok())
        .map_or_else(|| path.to_owned(), |_| "fd:".into())
}

#[cfg(not(target_os = "android"))]
fn input_url(path: &str) -> String {
    path.to_owned()
}

#[cfg(target_os = "android")]
fn describe_fd_failure(call: &Call, stage: &str, fd: i32, code: i32) {
    let mut stat = std::mem::MaybeUninit::<libc::stat>::zeroed();
    let stat_rc = unsafe { libc::fstat(fd, stat.as_mut_ptr()) };
    let stat_info = if stat_rc == 0 {
        let stat = unsafe { stat.assume_init() };
        format!("size={} mode={:#o}", stat.st_size, stat.st_mode)
    } else {
        format!(
            "fstat_err={}",
            std::io::Error::last_os_error().raw_os_error().unwrap_or(-1)
        )
    };
    let pos = unsafe { libc::lseek(fd, 0, libc::SEEK_CUR) };
    let pos_info = if pos >= 0 {
        pos.to_string()
    } else {
        format!(
            "err({})",
            std::io::Error::last_os_error().raw_os_error().unwrap_or(-1)
        )
    };
    let mut head = [0u8; 16];
    let pread_rc = unsafe { libc::pread(fd, head.as_mut_ptr().cast(), head.len(), 0) };
    let head_info = match usize::try_from(pread_rc) {
        Ok(count) => {
            use std::fmt::Write as _;

            let mut hex = String::with_capacity(count * 2);
            for byte in &head[..count] {
                let _ = write!(hex, "{byte:02x}");
            }
            format!("pread={count} head={hex}")
        }
        Err(_) => format!(
            "pread_err={}",
            std::io::Error::last_os_error().raw_os_error().unwrap_or(-1)
        ),
    };
    call.message(
        2,
        &format!(
            "[saf-fd] stage={stage} fd={fd} code={code} {stat_info} pos={pos_info} {head_info}"
        ),
    );
}

/// # Safety
/// `request.input` must not be NULL and must be a valid NUL-terminated string for the call.
/// `request` must be readable for the call. `call` is registered as the interrupt callback's
/// opaque state, so it must stay alive and must not move until `run` returns.
#[expect(
    clippy::too_many_lines,
    reason = "The function retains one scoped FFmpeg open/run/cleanup transaction"
)]
unsafe fn run(
    request: &Request,
    call: &mut Call,
    pcm_sink: Option<&mut dyn crate::media_convert::PcmSink>,
) -> Result<(), i32> {
    unsafe {
        if call.cancelled() {
            return Err(EXIT);
        }
        if !matches!(request.operation, 1..=5) || (pcm_sink.is_some() && request.operation != 3) {
            return Err(EINVAL);
        }
        let path = text(request.input);
        let input_url = CString::new(input_url(&path)).map_err(|_| EINVAL)?;
        #[cfg(target_os = "android")]
        let descriptor_number = path
            .strip_prefix("/proc/self/fd/")
            .filter(|value| value.parse::<i32>().is_ok())
            .map(str::to_owned);
        #[cfg(target_os = "android")]
        let descriptor_fd = if let Some(number) = descriptor_number.as_deref() {
            let fd = number.parse::<i32>().map_err(|_| EINVAL)?;
            if libc::lseek(fd, 0, libc::SEEK_SET) < 0 {
                let errno = std::io::Error::last_os_error()
                    .raw_os_error()
                    .filter(|value| *value > 0)
                    .map_or(EIO, |value| -value);
                describe_fd_failure(call, "lseek", fd, errno);
                return Err(errno);
            }
            Some(fd)
        } else {
            None
        };
        #[cfg(target_os = "android")]
        let probe_wave_file = descriptor_fd.is_none();
        #[cfg(not(target_os = "android"))]
        let probe_wave_file = true;
        let wave_reader = if probe_wave_file && let Ok(mut source) = std::fs::File::open(&path) {
            use std::io::{Read, Seek, SeekFrom};
            let mut signature = [0; 12];
            if source.read_exact(&mut signature).is_ok()
                && matches!(&signature[..4], b"RIFF" | b"RF64")
                && &signature[8..] == b"WAVE"
            {
                source
                    .seek(SeekFrom::Start(0))
                    .map_err(|error| crate::media_convert::open_error(&error))?;
                Some(
                    dvda_audio::wav::Reader::new(source)
                        .map_err(|error| crate::media_convert::open_error(&error))?,
                )
            } else {
                None
            }
        } else {
            None
        };
        let mut input = InputFormat(avformat_alloc_context());
        let format = input.0;
        if format.is_null() {
            return Err(ENOMEM);
        }
        *(*format).interrupt_callback_ptr() = Interrupt {
            callback: Some(interrupted),
            opaque: std::ptr::from_mut::<Call>(call).cast(),
        };
        let forced = if CStr::from_ptr(request.input).to_bytes().ends_with(b".mlp")
            || text(request.input).to_ascii_lowercase().ends_with(".mlp")
        {
            av_find_input_format(c"mlp".as_ptr())
        } else {
            ptr::null()
        };
        (|| {
            if let Some(reader) = wave_reader {
                use dvda_audio::pcm::Encoding;
                let spec = reader.format;
                let stream = avformat_new_stream(format, ptr::null());
                if stream.is_null() {
                    return Err(ENOMEM);
                }
                let p = (*stream).codecpar();
                *(*p).codec_type_ptr() = 1;
                *(*p).codec_id_ptr() = match spec.encoding {
                    Encoding::Signed8 => AV_CODEC_ID_PCM_S8,
                    Encoding::Unsigned8 => AV_CODEC_ID_PCM_U8,
                    Encoding::Signed16 => AV_CODEC_ID_PCM_S16LE,
                    Encoding::Signed24 => AV_CODEC_ID_PCM_S24LE,
                    Encoding::Signed32 => AV_CODEC_ID_PCM_S32LE,
                    Encoding::Float32 => AV_CODEC_ID_PCM_F32LE,
                    Encoding::Float64 => AV_CODEC_ID_PCM_F64LE,
                };
                // Preserve the legacy wrapping conversion; sample rates above i32::MAX are a known defect.
                *(*p).sample_rate_ptr() = spec.sample_rate.cast_signed();
                // Match ffprobe's historical storage-width reporting: 20 valid
                // bits in a 24-bit extensible WAV container are reported as 24.
                *(*p).bits_per_raw_sample_ptr() =
                    i32::try_from(spec.encoding.bytes() * 8).map_err(|_| INVALID)?;
                if spec.channel_mask != 0 {
                    done(av_channel_layout_from_mask(
                        (*p).ch_layout_ptr(),
                        spec.channel_mask.into(),
                    ))?;
                } else {
                    av_channel_layout_default((*p).ch_layout_ptr(), spec.channels.into());
                }
                *(*stream).time_base_ptr() = Rational {
                    num: 1,
                    den: spec.sample_rate.cast_signed(),
                };
                *(*stream).duration_ptr() = i64::try_from(reader.frames()).map_err(|_| INVALID)?;
                *(*format).duration_ptr() =
                    av_rescale((*stream).duration(), 1_000_000, spec.sample_rate.into());
                for (key, value) in &reader.tags {
                    let key = std::ffi::CString::new(key.as_str()).map_err(|_| INVALID)?;
                    let value = std::ffi::CString::new(value.as_str()).map_err(|_| INVALID)?;
                    done(av_dict_set(
                        (*format).metadata_ptr(),
                        key.as_ptr(),
                        value.as_ptr(),
                        0,
                    ))?;
                }
                return match request.operation {
                    1 => {
                        probe(call, format);
                        Ok(())
                    }
                    2 => {
                        let align = spec.block_align() as u64;
                        let chunk = (4096 / align).max(1) * align;
                        let mut offset = 0;
                        while offset < reader.data_bytes {
                            if call.cancelled() {
                                return Err(EXIT);
                            }
                            let size = chunk.min(reader.data_bytes - offset);
                            #[expect(
                                clippy::cast_precision_loss,
                                reason = "WAV packet diagnostics intentionally present frame offsets as floating-point seconds"
                            )]
                            let position = (offset / align) as f64 / f64::from(spec.sample_rate);
                            #[expect(
                                clippy::cast_precision_loss,
                                reason = "WAV packet diagnostics intentionally present frame counts as floating-point seconds"
                            )]
                            let duration = (size / align) as f64 / f64::from(spec.sample_rate);
                            call.message(
                                1,
                                &format!(
                                    "{position:.9},{duration:.9},{},{}",
                                    size,
                                    reader.data_offset + offset
                                ),
                            );
                            offset += size;
                        }
                        Ok(())
                    }
                    3 => crate::media_convert::audio_input(
                        request,
                        call,
                        format,
                        Some(reader),
                        pcm_sink,
                    ),
                    _ => Err(-1_381_258_232),
                };
            }
            let mut input_options: *mut c_void = ptr::null_mut();
            #[cfg(target_os = "android")]
            if let Some(number) = descriptor_number.as_deref() {
                let number = CString::new(number).map_err(|_| EINVAL)?;
                done(av_dict_set(
                    &raw mut input_options,
                    c"fd".as_ptr(),
                    number.as_ptr(),
                    0,
                ))?;
            }
            let opened = avformat_open_input(
                &raw mut input.0,
                input_url.as_ptr(),
                forced,
                &raw mut input_options,
            );
            av_dict_free(&raw mut input_options);
            #[cfg(target_os = "android")]
            if opened < 0
                && let Some(fd) = descriptor_fd
            {
                describe_fd_failure(call, "avformat_open_input", fd, opened);
            }
            done(opened)?;
            let format = input.0;
            let info = avformat_find_stream_info(format, ptr::null_mut());
            #[cfg(target_os = "android")]
            if info < 0
                && let Some(fd) = descriptor_fd
            {
                describe_fd_failure(call, "avformat_find_stream_info", fd, info);
            }
            done(info)?;
            match request.operation {
                1 => {
                    probe(call, format);
                    Ok(())
                }
                2 => packets(call, format),
                3 => crate::media_convert::audio_input(request, call, format, None, pcm_sink),
                4 => crate::media_convert::video(request, call, format),
                5 => cover(request, format),
                _ => Err(EINVAL),
            }
        })()
    }
}
/// # Safety
/// Every non-null pointer stored inside `request` (such as `input`, `output`, and `tags`) must
/// remain valid for its documented ABI and unmodified throughout this synchronous call.
/// `state` must remain valid for any access performed by `emit` and `cancel` during the call,
/// and callbacks must not unwind.
pub(crate) unsafe fn dvdamedia_run(
    request: &Request,
    emit: Emit,
    cancel: Cancel,
    state: *mut c_void,
) -> i32 {
    unsafe {
        if request.size as usize != std::mem::size_of::<Request>()
            || request.abi != 2
            || request.input.is_null()
            || emit.is_none()
        {
            return EINVAL;
        }
        let mut call = Call {
            emit,
            cancel,
            state,
        };
        let _media_job = crate::win::media_job();
        let _log = LogGuard::new(LogTarget::Media(call));
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            run(request, &mut call, None)
        }))
        .unwrap_or(Err(EIO));
        match result {
            Ok(()) => 0,
            Err(error) => {
                if error != EXIT {
                    let mut message = [0i8; 128];
                    av_strerror(error, message.as_mut_ptr().cast(), message.len());
                    call.message(
                        2,
                        &format!(
                            "Error while decoding or processing media: {}",
                            text(message.as_ptr().cast())
                        ),
                    );
                }
                error
            }
        }
    }
}

/// # Safety
/// `request`, `call` and `sink` must remain live and exclusively accessible for this synchronous call.
pub unsafe fn audio_sink(
    request: &Request,
    call: &mut Call,
    sink: &mut dyn crate::media_convert::PcmSink,
) -> i32 {
    unsafe {
        if request.size as usize != std::mem::size_of::<Request>()
            || request.abi != 2
            || request.input.is_null()
        {
            return EINVAL;
        }
        let _media_job = crate::win::media_job();
        let _log = LogGuard::new(LogTarget::Media(*call));
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            run(request, call, Some(sink))
        }))
        .unwrap_or(Err(EIO));
        match result {
            Ok(()) => 0,
            Err(error) => {
                if error != EXIT {
                    let mut message = [0i8; 128];
                    av_strerror(error, message.as_mut_ptr().cast(), message.len());
                    call.message(
                        2,
                        &format!(
                            "Error while decoding or processing media: {}",
                            text(message.as_ptr().cast())
                        ),
                    );
                }
                error
            }
        }
    }
}
