use crate::ffmpeg::{
    AV_CODEC_FLAG_CLOSED_GOP, AV_CODEC_ID_MP2, AV_CODEC_ID_MPEG2VIDEO, AV_PIX_FMT_YUV420P,
    AV_SAMPLE_FMT_S16, Context, Dictionary, EAGAIN, EINVAL, EIO, ENOMEM, EOF, Format, Frame,
    INVALID, Packet, Rational, av_audio_fifo_alloc, av_audio_fifo_free, av_audio_fifo_read,
    av_audio_fifo_size, av_audio_fifo_write, av_channel_layout_copy, av_channel_layout_from_mask,
    av_dict_count, av_dict_set, av_frame_alloc, av_frame_free, av_frame_get_buffer, av_frame_unref,
    av_grow_packet, av_interleaved_write_frame, av_opt_set_int, av_packet_alloc, av_packet_free,
    av_packet_rescale_ts, av_packet_unref, av_write_trailer, avcodec_alloc_context3,
    avcodec_find_encoder, avcodec_free_context, avcodec_open2, avcodec_parameters_from_context,
    avcodec_receive_packet, avcodec_send_frame, avformat_alloc_output_context2,
    avformat_free_context, avformat_new_stream, avformat_write_header, avio_closep, avio_flush,
    avio_open2, avio_seek, avio_write, done, streams,
};
use std::{
    ffi::{CStr, CString, c_char, c_void},
    io::{BufRead, BufReader, Read},
    ptr,
};
struct State {
    frame: *mut Frame,
    packet: *mut Packet,
    video: *mut Context,
    audio: *mut Context,
    output: *mut Format,
}
impl Drop for State {
    fn drop(&mut self) {
        unsafe {
            if !self.output.is_null() {
                avio_closep((*self.output).pb_ptr());
                avformat_free_context(self.output);
            }
            avcodec_free_context(&raw mut self.video);
            avcodec_free_context(&raw mut self.audio);
            av_packet_free(&raw mut self.packet);
            av_frame_free(&raw mut self.frame);
        }
    }
}
/// # Safety
/// `codec` must be an open encoder and `output` an open output format context, both owned by
/// the caller and alive for the call. `index` must be a stream of `output`. `frame` is sent to
/// `codec`: NULL flushes it, otherwise it must be a valid frame for that encoder. `packet` must be
/// a valid allocated `AVPacket`. When `end` is set, the packet gets an MPEG sequence-end code if
/// it does not already end with one.
unsafe fn packets(
    codec: *mut Context,
    output: *mut Format,
    index: usize,
    frame: *mut Frame,
    end: bool,
    packet: *mut Packet,
) -> Result<(), i32> {
    unsafe {
        done(avcodec_send_frame(codec, frame))?;
        let stream_index = i32::try_from(index).map_err(|_| INVALID)?;
        loop {
            let status = avcodec_receive_packet(codec, packet);
            if status == EOF || status == EAGAIN {
                return Ok(());
            }
            done(status)?;
            if end {
                let packet_size = usize::try_from((*packet).size()).map_err(|_| INVALID)?;
                let data = (*packet).data();
                if packet_size > 0 && data.is_null() {
                    return Err(INVALID);
                }
                let bytes = if packet_size == 0 {
                    &[][..]
                } else {
                    std::slice::from_raw_parts(data, packet_size)
                };
                if !bytes.ends_with(&[0, 0, 1, 0xb7]) {
                    done(av_grow_packet(packet, 4))?;
                    let grown = (*packet).data();
                    if grown.is_null() {
                        return Err(INVALID);
                    }
                    ptr::copy_nonoverlapping([0, 0, 1, 0xb7].as_ptr(), grown.add(packet_size), 4);
                }
            }
            *(*packet).stream_index_ptr() = stream_index;
            av_packet_rescale_ts(
                packet,
                (*codec).time_base(),
                (*streams(output)[index]).time_base(),
            );
            done(av_interleaved_write_frame(output, packet))?;
            av_packet_unref(packet);
        }
    }
}
/// # Safety
/// `path` must be a valid NUL-terminated string that stays live for the call, and must not be
/// NULL: it is opened as the input. `codec` and `output` must be an open audio encoder and an
/// open output format context, owned by the caller and alive for the call.
unsafe fn audio(path: *const c_char, codec: *mut Context, output: *mut Format) -> Result<(), i32> {
    unsafe {
        struct Decode {
            fifo: *mut c_void,
            frame: *mut Frame,
            packet: *mut Packet,
        }
        impl Drop for Decode {
            fn drop(&mut self) {
                unsafe {
                    av_frame_free(&raw mut self.frame);
                    av_packet_free(&raw mut self.packet);
                    av_audio_fifo_free(self.fifo);
                }
            }
        }
        let file = std::fs::File::open(CStr::from_ptr(path).to_str().map_err(|_| EINVAL)?)
            .map_err(|_| EIO)?;
        let mut reader = dvda_audio::wav::Reader::new(BufReader::new(file)).map_err(|_| INVALID)?;
        if reader.format.encoding != dvda_audio::pcm::Encoding::Signed16
            || reader.format.sample_rate != 48000
            || reader.format.channels != 2
        {
            return Err(-1);
        }
        let d = Decode {
            fifo: av_audio_fifo_alloc(AV_SAMPLE_FMT_S16, 2, 4096),
            frame: av_frame_alloc(),
            packet: av_packet_alloc(),
        };
        if d.fifo.is_null() || d.frame.is_null() || d.packet.is_null() {
            return Err(ENOMEM);
        }
        let mut samples = 0i64;
        let mut pcm = vec![0u8; 4096 * 4];
        loop {
            let bytes = reader.read_frames(&mut pcm).map_err(|_| INVALID)?;
            if bytes == 0 {
                break;
            }
            let count = i32::try_from(bytes / 4).map_err(|_| INVALID)?;
            let mut plane = pcm.as_mut_ptr();
            if av_audio_fifo_write(d.fifo, (&raw mut plane).cast(), count) != count {
                return Err(EIO);
            }
            while av_audio_fifo_size(d.fifo) >= audio_frame_size(codec) {
                encode_audio(d.fifo, codec, output, &mut samples, d.frame, d.packet)?;
            }
        }
        let remaining = av_audio_fifo_size(d.fifo);
        if remaining > 0 {
            let missing = audio_frame_size(codec) - remaining;
            let silence_len = usize::try_from(missing).map_err(|_| INVALID)? * 4;
            let mut silence = vec![0u8; silence_len];
            let mut plane = silence.as_mut_ptr();
            if av_audio_fifo_write(d.fifo, (&raw mut plane).cast(), missing) != missing {
                return Err(EIO);
            }
            encode_audio(d.fifo, codec, output, &mut samples, d.frame, d.packet)?;
        }
        if samples == 0 {
            return Err(EOF);
        }
        packets(codec, output, 1, ptr::null_mut(), false, d.packet)
    }
}
/// # Safety
/// `codec` must be a valid encoder context.
unsafe fn audio_frame_size(codec: *mut Context) -> i32 {
    unsafe {
        let n = (*codec).frame_size();
        if n > 0 { n } else { 1152 }
    }
}
/// # Safety
/// `fifo` must be a live audio FIFO with at least `audio_frame_size(codec)` samples queued,
/// or the call fails with EIO. `codec` and `output` are as in `packets`. `samples` is the
/// running sample count used as the frame timestamp. `frame` and `packet` must be valid
/// allocated `FFmpeg` objects owned by the caller.
unsafe fn encode_audio(
    fifo: *mut c_void,
    codec: *mut Context,
    output: *mut Format,
    samples: &mut i64,
    frame: *mut Frame,
    packet: *mut Packet,
) -> Result<(), i32> {
    unsafe {
        av_frame_unref(frame);
        let count = audio_frame_size(codec);
        *(*frame).nb_samples_ptr() = count;
        *(*frame).format_ptr() = AV_SAMPLE_FMT_S16;
        *(*frame).sample_rate_ptr() = 48000;
        *(*frame).pts_ptr() = *samples;
        *samples += i64::from(count);
        done(av_channel_layout_copy(
            (*frame).ch_layout_ptr(),
            (*codec).ch_layout_ptr(),
        ))?;
        done(av_frame_get_buffer(frame, 0))?;
        if av_audio_fifo_read(fifo, (*frame).data().as_mut_ptr().cast(), count) != count {
            return Err(EIO);
        }
        packets(codec, output, 1, frame, false, packet)?;
        av_frame_unref(frame);
        Ok(())
    }
}
/// # Safety
/// `y4m`, `path` and `norm` must be non-NULL, valid NUL-terminated strings that stay live for
/// the call. `wav` may be NULL or empty when there is no audio, and `aspect` may be NULL to use
/// the default.
#[expect(
    clippy::too_many_lines,
    reason = "The menu transaction keeps FFmpeg setup, encoding, and cleanup together"
)]
unsafe fn create(
    y4m: *const c_char,
    wav: *const c_char,
    path: *const c_char,
    norm: *const c_char,
    aspect: *const c_char,
    still: i32,
) -> Result<(), i32> {
    unsafe {
        if y4m.is_null() || path.is_null() || norm.is_null() {
            return Err(EINVAL);
        }
        let norm = CStr::from_ptr(norm).to_str().map_err(|_| EINVAL)?;
        // This FFI accepts DVD scan-system names, not analogue television output names.
        // The caller maps SECAM to the shared PAL/SECAM 625/50 DVD representation;
        // SECAM analogue colour encoding remains a player output concern.
        let ntsc = match norm {
            "ntsc" => true,
            "pal" => false,
            _ => return Err(EINVAL),
        };
        let input = CStr::from_ptr(y4m).to_str().map_err(|_| EINVAL)?;
        let mut reader = BufReader::new(std::fs::File::open(input).map_err(|_| -1)?);
        let mut header = String::new();
        reader
            .by_ref()
            .take(4095)
            .read_line(&mut header)
            .map_err(|_| EIO)?;
        if !header.starts_with("YUV4MPEG2 ") || !header.ends_with('\n') {
            return Err(INVALID);
        }
        let token = |key: char| {
            header
                .split_ascii_whitespace()
                .find_map(|word| word.strip_prefix(key))
        };
        let width = token('W')
            .and_then(|v| v.parse::<i32>().ok())
            .ok_or(INVALID)?;
        let height = token('H')
            .and_then(|v| v.parse::<i32>().ok())
            .ok_or(INVALID)?;
        let fraction = token('F').ok_or(INVALID)?;
        let mut fraction = fraction.split(':');
        let num = fraction
            .next()
            .and_then(|v| v.parse::<i32>().ok())
            .ok_or(INVALID)?;
        let den = fraction
            .next()
            .unwrap_or("1")
            .parse::<i32>()
            .map_err(|_| INVALID)?;
        if width != 720
            || height != if ntsc { 480 } else { 576 }
            || num <= 0
            || den <= 0
            || i64::from(num) * if ntsc { 1001 } else { 1 }
                != i64::from(den) * if ntsc { 30000 } else { 25 }
            || !token('C').is_some_and(|v| v.starts_with("420"))
        {
            return Err(INVALID);
        }
        let mut line = String::new();
        reader
            .by_ref()
            .take(4095)
            .read_line(&mut line)
            .map_err(|_| EIO)?;
        if !line.starts_with("FRAME") || !line.ends_with('\n') {
            return Err(INVALID);
        }
        let mut s = State {
            frame: av_frame_alloc(),
            packet: av_packet_alloc(),
            video: ptr::null_mut(),
            audio: ptr::null_mut(),
            output: ptr::null_mut(),
        };
        if s.frame.is_null() || s.packet.is_null() {
            return Err(ENOMEM);
        }
        *(*s.frame).format_ptr() = AV_PIX_FMT_YUV420P;
        *(*s.frame).width_ptr() = width;
        *(*s.frame).height_ptr() = height;
        done(av_frame_get_buffer(s.frame, 32))?;
        for plane in 0..3 {
            let w = if plane == 0 { width } else { width / 2 };
            let h = if plane == 0 { height } else { height / 2 };
            let plane_width = usize::try_from(w).map_err(|_| INVALID)?;
            let mut row_buf = vec![0u8; plane_width];
            for row in 0..h {
                let offset =
                    usize::try_from(row * (*s.frame).linesize()[plane]).map_err(|_| INVALID)?;
                reader.read_exact(&mut row_buf).map_err(|_| EIO)?;
                ptr::copy_nonoverlapping(
                    row_buf.as_ptr(),
                    (*s.frame).data()[plane].add(offset),
                    plane_width,
                );
            }
        }
        *(*s.frame).pts_ptr() = 0;
        *(*s.frame).pict_type_ptr() = 1;
        *(*s.frame).flags_ptr() |= 1;
        let video = avcodec_find_encoder(AV_CODEC_ID_MPEG2VIDEO);
        if video.is_null() {
            return Err(INVALID);
        }
        s.video = avcodec_alloc_context3(video);
        if s.video.is_null() {
            return Err(ENOMEM);
        }
        *(*s.video).width_ptr() = width;
        *(*s.video).height_ptr() = height;
        *(*s.video).pix_fmt_ptr() = AV_PIX_FMT_YUV420P;
        *(*s.video).time_base_ptr() = Rational { num: den, den: num };
        *(*s.video).framerate_ptr() = Rational { num, den };
        let aspect = if aspect.is_null() {
            "1"
        } else {
            CStr::from_ptr(aspect).to_str().unwrap_or("1")
        };
        let sar = match aspect {
            "2" | "4:3" => {
                if ntsc {
                    (8, 9)
                } else {
                    (16, 15)
                }
            }
            "3" | "16:9" => {
                if ntsc {
                    (32, 27)
                } else {
                    (64, 45)
                }
            }
            "4" | "2.21:1" => {
                if ntsc {
                    (40, 27)
                } else {
                    (88, 45)
                }
            }
            _ => (1, 1),
        };
        *(*s.video).sample_aspect_ratio_ptr() = Rational {
            num: sar.0,
            den: sar.1,
        };
        *(*s.video).bit_rate_ptr() = 9_800_000;
        *(*s.video).rc_min_rate_ptr() = 9_800_000;
        *(*s.video).rc_max_rate_ptr() = 9_800_000;
        *(*s.video).rc_buffer_size_ptr() = 1_835_008;
        *(*s.video).qmax_ptr() = 28;
        *(*s.video).gop_size_ptr() = 0;
        *(*s.video).max_b_frames_ptr() = 0;
        *(*s.video).flags_ptr() |= AV_CODEC_FLAG_CLOSED_GOP;
        *(*s.video).profile_ptr() = 4;
        let mut options = Dictionary(ptr::null_mut());
        for (key, value) in [
            (c"video_format", if ntsc { c"ntsc" } else { c"pal" }),
            (c"seq_disp_ext", c"always"),
            (c"intra_vlc", c"1"),
            (c"non_linear_quant", c"1"),
            (c"sc_threshold", c"1000000000"),
        ] {
            done(av_dict_set(
                &raw mut options.0,
                key.as_ptr(),
                value.as_ptr(),
                0,
            ))?;
        }
        done(avcodec_open2(s.video, video, &raw mut options.0))?;
        let unused = av_dict_count(options.0);
        drop(options);
        if unused != 0 {
            return Err(INVALID);
        }
        if !wav.is_null() && *wav != 0 {
            let codec = avcodec_find_encoder(AV_CODEC_ID_MP2);
            if codec.is_null() {
                return Err(INVALID);
            }
            s.audio = avcodec_alloc_context3(codec);
            if s.audio.is_null() {
                return Err(ENOMEM);
            }
            *(*s.audio).sample_fmt_ptr() = AV_SAMPLE_FMT_S16;
            *(*s.audio).sample_rate_ptr() = 48000;
            *(*s.audio).bit_rate_ptr() = 224_000;
            *(*s.audio).time_base_ptr() = Rational { num: 1, den: 48000 };
            done(av_channel_layout_from_mask((*s.audio).ch_layout_ptr(), 3))?;
            done(avcodec_open2(s.audio, codec, ptr::null_mut()))?;
        }
        done(avformat_alloc_output_context2(
            &raw mut s.output,
            ptr::null(),
            c"dvd".as_ptr(),
            path,
        ))?;
        *(*s.output).packet_size_ptr() = 2048;
        done(av_opt_set_int(
            (*s.output).priv_data(),
            c"preload".as_ptr(),
            120_000,
            0,
        ))?;
        for codec in [s.video, s.audio] {
            if codec.is_null() {
                continue;
            }
            let stream = avformat_new_stream(s.output, ptr::null());
            if stream.is_null() {
                return Err(ENOMEM);
            }
            done(avcodec_parameters_from_context((*stream).codecpar(), codec))?;
            *(*stream).time_base_ptr() = (*codec).time_base();
        }
        done(avio_open2(
            (*s.output).pb_ptr(),
            path,
            2,
            ptr::null(),
            ptr::null_mut(),
        ))?;
        let result = (|| {
            done(avformat_write_header(s.output, ptr::null_mut()))?;
            packets(s.video, s.output, 0, s.frame, true, s.packet)?;
            packets(s.video, s.output, 0, ptr::null_mut(), true, s.packet)?;
            if !s.audio.is_null() {
                audio(wav, s.audio, s.output)?;
            }
            done(av_write_trailer(s.output))?;
            if still != 0 {
                let io = (*s.output).pb();
                avio_flush(io);
                done((*io).error())?;
                let position = avio_seek(io, 0, 1);
                if position < 0 || position % 2048 != 0 {
                    return Err(INVALID);
                }
                let mut sector = [255u8; 2048];
                sector[..4].copy_from_slice(&[0, 0, 1, 0xb9]);
                avio_write(io, sector.as_ptr(), 2048);
                avio_flush(io);
                done((*io).error())?;
            }
            done(avio_closep((*s.output).pb_ptr()))
        })();
        if result.is_err() {
            avio_closep((*s.output).pb_ptr());
            if let Ok(path) = CStr::from_ptr(path).to_str() {
                let _ = std::fs::remove_file(path);
            }
        }
        result
    }
}
/// Create a DVD-Video menu MPEG from a `Y4M` video and an optional `WAV` audio track.
///
/// # Errors
/// Returns an error when a path is not valid Unicode, an argument contains a NUL
/// byte, or the menu encoder reports a failure.
pub fn create_mpg(
    y4m: &std::path::Path,
    wav: &std::path::Path,
    output: &std::path::Path,
    norm: &str,
    aspect: &str,
    still: bool,
) -> Result<std::ffi::c_int, String> {
    let path = |value: &std::path::Path| {
        let text = value
            .to_str()
            .ok_or_else(|| format!("Menu path is not valid Unicode: {}", value.display()))?;
        CString::new(text).map_err(|_| "Menu path contains NUL".to_owned())
    };
    let y4m = path(y4m)?;
    let wav = path(wav)?;
    let output = path(output)?;
    let norm = CString::new(norm).map_err(|_| "Menu norm contains NUL".to_owned())?;
    let aspect = CString::new(aspect).map_err(|_| "Menu aspect contains NUL".to_owned())?;
    // SAFETY: Every pointer comes from a live CString that stays on this stack
    // frame for the whole synchronous call.
    let code = unsafe {
        dvda_menu_create_mpg(
            y4m.as_ptr(),
            wav.as_ptr(),
            output.as_ptr(),
            norm.as_ptr(),
            aspect.as_ptr(),
            i32::from(still),
        )
    };
    Ok(code)
}
#[unsafe(no_mangle)]
/// # Safety
/// Pointer arguments must be valid for their documented ABI and remain live throughout the call.
pub unsafe extern "C" fn dvda_menu_create_mpg(
    y4m: *const c_char,
    wav: *const c_char,
    path: *const c_char,
    norm: *const c_char,
    aspect: *const c_char,
    still: i32,
) -> i32 {
    unsafe {
        let _log = crate::media::LogGuard::new(crate::media::LogTarget::Menu);
        let result = std::panic::catch_unwind(|| create(y4m, wav, path, norm, aspect, still));
        match result {
            Ok(Ok(())) => 0,
            // The legacy menu bridge exposes one generic failure status for all
            // rejected inputs and output paths.
            Ok(Err(_)) | Err(_) => -1,
        }
    }
}
