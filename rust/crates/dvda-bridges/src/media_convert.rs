use crate::{
    Call,
    ffmpeg::{
        AV_CODEC_FLAG_GLOBAL_HEADER, AV_CODEC_ID_FLAC, AV_CODEC_ID_PCM_F32LE,
        AV_CODEC_ID_PCM_F64LE, AV_CODEC_ID_PCM_S8, AV_CODEC_ID_PCM_S16LE, AV_CODEC_ID_PCM_S24LE,
        AV_CODEC_ID_PCM_S32LE, AV_CODEC_ID_PCM_U8, AV_DISPOSITION_ATTACHED_PIC, AV_EF_CRCCHECK,
        AV_EF_EXPLODE, AV_PIX_FMT_RGB24, AV_SAMPLE_FMT_DBL, AV_SAMPLE_FMT_DBLP, AV_SAMPLE_FMT_FLT,
        AV_SAMPLE_FMT_FLTP, AV_SAMPLE_FMT_S16, AV_SAMPLE_FMT_S32, AVFMT_GLOBALHEADER, Context,
        EAGAIN, EINVAL, EIO, ENOMEM, EOF, EXIT, Format, Frame, INVALID, Interrupt, Packet,
        Rational, av_audio_fifo_alloc, av_audio_fifo_free, av_audio_fifo_read, av_audio_fifo_size,
        av_audio_fifo_write, av_channel_layout_channel_from_index, av_channel_layout_copy,
        av_dict_set, av_dict_set_int, av_find_best_stream, av_frame_alloc, av_frame_free,
        av_frame_get_buffer, av_frame_unref, av_free, av_freep, av_interleaved_write_frame,
        av_md5_alloc, av_md5_final, av_md5_init, av_md5_update, av_opt_set, av_packet_alloc,
        av_packet_clone, av_packet_free, av_packet_rescale_ts, av_packet_unref, av_read_frame,
        av_rescale, av_samples_alloc_array_and_samples, av_write_trailer, avcodec_alloc_context3,
        avcodec_find_decoder, avcodec_find_encoder, avcodec_free_context, avcodec_open2,
        avcodec_parameters_copy, avcodec_parameters_from_context, avcodec_parameters_to_context,
        avcodec_receive_frame, avcodec_receive_packet, avcodec_send_frame, avcodec_send_packet,
        avformat_alloc_output_context2, avformat_free_context, avformat_new_stream,
        avformat_write_header, avio_closep, avio_open2, done, streams, swr_alloc_set_opts2,
        swr_convert, swr_free, swr_get_out_samples, swr_init, sws_freeContext, sws_getContext,
        sws_scale, text,
    },
    media::Request,
    win,
};
use std::{
    ffi::c_void,
    fs::File,
    io::{BufWriter, Write},
    ptr,
};
const STREAM_BUF_CAPACITY: usize = 256 * 1024;
pub(crate) fn open_error(error: &std::io::Error) -> i32 {
    match error.kind() {
        std::io::ErrorKind::NotFound => -2,
        std::io::ErrorKind::PermissionDenied | std::io::ErrorKind::IsADirectory => -13,
        std::io::ErrorKind::AlreadyExists => -17,
        std::io::ErrorKind::InvalidInput => EINVAL,
        _ => EIO,
    }
}

/// Read one scalar from a byte-addressed media buffer without imposing typed alignment.
///
/// # Safety
/// `base` must be readable for `index + 1` values of `T`; no alignment beyond `u8` is required.
// FFmpeg planes and packed conversion buffers may be byte-aligned; this helper only reads unaligned.
unsafe fn read_unaligned_sample<T>(base: *const u8, index: usize) -> T {
    unsafe { ptr::read_unaligned(base.cast::<T>().add(index)) }
}

/// Pack 24-bit little-endian samples from aligned/unaligned 32-bit left-aligned words.
///
/// # Safety
/// `src` must be readable for `values` 32-bit words.
unsafe fn pack_u24_le(dst: &mut Vec<u8>, src: *const u8, values: usize) {
    dst.clear();
    dst.reserve(values * 3);
    for index in 0..values {
        let value = unsafe { read_unaligned_sample::<u32>(src, index) >> 8 };
        dst.extend_from_slice(&value.to_le_bytes()[..3]);
    }
}
#[derive(Clone, Copy)]
pub struct PcmFormat {
    pub sample_rate: u32,
    pub bits: u32,
    pub channels: u32,
    pub channel_mask: u32,
}

pub trait PcmSink {
    /// Start a PCM stream with its final output geometry.
    ///
    /// # Errors
    /// Returns a backend error code when the geometry is unsupported or initialization fails.
    fn start(&mut self, format: PcmFormat) -> Result<(), i32>;
    /// Write left-aligned interleaved samples.
    ///
    /// # Errors
    /// Returns a backend error code when the buffer is invalid or writing fails.
    fn write(&mut self, pcm: &[i32]) -> Result<(), i32>;
    /// Finish the PCM stream.
    ///
    /// # Errors
    /// Returns a backend error code when finalization or flushing fails.
    fn finish(&mut self) -> Result<(), i32>;
}

#[derive(Clone, Copy)]
enum PackedSource {
    Quantized,
    Converted,
    Resampled,
}

struct Audio<'a> {
    decoder: *mut Context,
    frame: *mut Frame,
    packet: *mut Packet,
    encode_frame: *mut Frame,
    encode_packet: *mut Packet,
    swr: *mut c_void,
    swr_data: *mut *mut u8,
    swr_capacity: i32,
    md5: *mut c_void,
    file: Option<BufWriter<File>>,
    wave: Option<dvda_audio::writer::Writer<BufWriter<File>>>,
    wave_tags: Vec<(String, String)>,
    scratch_converted: Vec<i32>,
    scratch_quantized: Vec<i16>,
    scratch_bytes: Vec<u8>,
    scratch_pcm: Vec<i32>,
    pcm_samples: Vec<f64>,
    rate: i32,
    bits: i32,
    channels: i32,
    format: i32,
    /// Sample format and rate of the first frame, which the resampler was set up for.
    input_format: i32,
    input_rate: i32,
    initialized: bool,
    source_pcm: bool,
    source_bits: u16,
    source_float: bool,
    dither: Option<dvda_audio::dither::Tpdf>,
    samples: i64,
    progress: i64,
    encoder: *mut Context,
    output: *mut Format,
    fifo: *mut c_void,
    input: *mut Format,
    pcm_sink: Option<&'a mut dyn PcmSink>,
}
impl Drop for Audio<'_> {
    fn drop(&mut self) {
        unsafe {
            if !self.output.is_null() {
                avio_closep((*self.output).pb_ptr());
                avformat_free_context(self.output);
            }
            av_audio_fifo_free(self.fifo);
            avcodec_free_context(&raw mut self.encoder);
            avcodec_free_context(&raw mut self.decoder);
            self.free_swr_buffer();
            av_frame_free(&raw mut self.encode_frame);
            av_packet_free(&raw mut self.encode_packet);
            av_frame_free(&raw mut self.frame);
            av_packet_free(&raw mut self.packet);
            swr_free(&raw mut self.swr);
            av_free(self.md5);
        }
    }
}
impl Audio<'_> {
    /// Free any cached resampler output buffer array.
    ///
    /// # Safety
    /// `self.swr_data` must be either null or allocated via `av_samples_alloc_array_and_samples`.
    unsafe fn free_swr_buffer(&mut self) {
        unsafe {
            if !self.swr_data.is_null() {
                av_freep(self.swr_data.cast());
                av_freep((&raw mut self.swr_data).cast());
            }
            self.swr_capacity = 0;
        }
    }
    /// Return the raw byte pointer for the selected converted sample buffer.
    ///
    /// # Safety
    /// When `source` is `PackedSource::Resampled`, `self.swr_data` must be non-null and hold a valid
    /// plane pointer at index 0.
    unsafe fn packed_ptr(&self, source: PackedSource) -> *const u8 {
        match source {
            PackedSource::Quantized => self.scratch_quantized.as_ptr().cast::<u8>(),
            PackedSource::Converted => self.scratch_converted.as_ptr().cast::<u8>(),
            PackedSource::Resampled => unsafe { *self.swr_data },
        }
    }
    /// # Safety
    /// `self.encoder` must be an open encoder owned by `self`. `frame` is sent to it as-is: it
    /// must be a valid frame for that encoder, or NULL to flush. The caller keeps ownership of
    /// `frame`.
    unsafe fn encode(&mut self, frame: *mut Frame) -> Result<(), i32> {
        unsafe {
            done(avcodec_send_frame(self.encoder, frame))?;
            if self.encode_packet.is_null() {
                self.encode_packet = av_packet_alloc();
                if self.encode_packet.is_null() {
                    return Err(ENOMEM);
                }
            }
            let packet = self.encode_packet;
            loop {
                let status = avcodec_receive_packet(self.encoder, packet);
                if status == EOF || status == EAGAIN {
                    return Ok(());
                }
                done(status)?;
                av_packet_rescale_ts(
                    packet,
                    (*self.encoder).time_base(),
                    (*streams(self.output)[0]).time_base(),
                );
                *(*packet).stream_index_ptr() = 0;
                done(av_interleaved_write_frame(self.output, packet))?;
                av_packet_unref(packet);
            }
        }
    }
    /// # Safety
    /// `self.encoder` and `self.fifo` must be the live objects set up by this converter's
    /// initialization. Reusable encoder frames are freed on drop.
    unsafe fn encode_fifo(&mut self, call: &Call, flush: bool) -> Result<(), i32> {
        unsafe {
            let size = if (*self.encoder).frame_size() == 0 {
                4096
            } else {
                (*self.encoder).frame_size()
            };
            if self.encode_frame.is_null() {
                self.encode_frame = av_frame_alloc();
                if self.encode_frame.is_null() {
                    return Err(ENOMEM);
                }
            }
            loop {
                let remaining = av_audio_fifo_size(self.fifo);
                if remaining < size && (!flush || remaining == 0) {
                    return Ok(());
                }
                if call.cancelled() {
                    return Err(EXIT);
                }
                let count = size.min(remaining);
                let frame = self.encode_frame;
                av_frame_unref(frame);
                *(*frame).nb_samples_ptr() = count;
                *(*frame).format_ptr() = if self.bits == 16 {
                    AV_SAMPLE_FMT_S16
                } else {
                    AV_SAMPLE_FMT_S32
                };
                *(*frame).sample_rate_ptr() = self.rate;
                *(*frame).pts_ptr() = if (*self.encoder).frame_num() != 0 {
                    self.samples - i64::from(remaining)
                } else {
                    0
                };
                done(av_channel_layout_copy(
                    (*frame).ch_layout_ptr(),
                    (*self.encoder).ch_layout_ptr(),
                ))?;
                done(av_frame_get_buffer(frame, 0))?;
                if av_audio_fifo_read(self.fifo, (*frame).data().as_mut_ptr().cast(), count)
                    != count
                {
                    return Err(EIO);
                }
                self.encode(frame)?;
                av_frame_unref(frame);
            }
        }
    }
    /// # Safety
    /// `input` must be an open `AVFormatContext` whose stream information has been read. `frame`
    /// must be a valid frame for `self`'s encoder. Both are owned by the caller and live for the call.
    /// `request.output` must not be NULL. `request.tags` must point to readable entries for
    /// `request.tag_count` items when that count is non-zero.
    /// # Safety
    /// `frame` must be a live input frame and `request` must contain valid output and tag pointers.
    unsafe fn wave_container(&mut self, request: &Request, frame: *mut Frame) -> Result<(), i32> {
        unsafe {
            let mut mask = 0u32;
            for index in 0..u32::try_from(self.channels).map_err(|_| EINVAL)? {
                let channel = av_channel_layout_channel_from_index((*frame).ch_layout_ptr(), index);
                if !(0..32).contains(&channel) {
                    mask = 0;
                    break;
                }
                mask |= 1 << channel;
            }
            if request.output.is_null() {
                return Err(EINVAL);
            }
            let tag_count = usize::try_from(request.tag_count).map_err(|_| EINVAL)?;
            if tag_count > 0 && request.tags.is_null() {
                return Err(EINVAL);
            }
            for index in 0..tag_count {
                let key = *request.tags.add(index * 2);
                if key.is_null() {
                    return Err(EINVAL);
                }
                self.wave_tags
                    .push((text(key), text(*request.tags.add(index * 2 + 1))));
            }
            let file = BufWriter::with_capacity(
                STREAM_BUF_CAPACITY,
                File::create(text(request.output)).map_err(|error| open_error(&error))?,
            );
            self.wave = Some(
                dvda_audio::writer::Writer::new(
                    file,
                    dvda_audio::wav::Format {
                        encoding: if self.bits == 16 {
                            dvda_audio::pcm::Encoding::Signed16
                        } else {
                            dvda_audio::pcm::Encoding::Signed24
                        },
                        channels: self.channels.try_into().map_err(|_| EINVAL)?,
                        sample_rate: u32::try_from(self.rate).map_err(|_| EINVAL)?,
                        valid_bits: if self.bits == 16 { 16 } else { 24 },
                        channel_mask: mask,
                    },
                )
                .map_err(|error| open_error(&error))?,
            );
            Ok(())
        }
    }
    /// # Safety
    /// `input` must be an open `AVFormatContext` whose stream information has been read. `frame`
    /// must be a valid frame for `self`'s encoder. Both are owned by the caller and live for the call.
    /// `request.output` must not be NULL. `request.tags` must point to readable entries for
    /// `request.tag_count` items when that count is non-zero.
    #[expect(
        clippy::too_many_lines,
        reason = "FLAC container setup keeps codec, metadata, cover, I/O, and FIFO initialization together"
    )]
    unsafe fn container(
        &mut self,
        request: &Request,
        call: &Call,
        input: *mut Format,
        frame: *mut Frame,
    ) -> Result<(), i32> {
        unsafe {
            if request.output.is_null() || (request.tag_count > 0 && request.tags.is_null()) {
                return Err(EINVAL);
            }
            if request.output_format != 6 {
                return self.wave_container(request, frame);
            }
            let codec = avcodec_find_encoder(AV_CODEC_ID_FLAC);
            if codec.is_null() {
                return Err(-1_129_203_192);
            }
            self.encoder = avcodec_alloc_context3(codec);
            if self.encoder.is_null() {
                return Err(ENOMEM);
            }
            *(*self.encoder).sample_fmt_ptr() = if self.bits == 16 {
                AV_SAMPLE_FMT_S16
            } else {
                AV_SAMPLE_FMT_S32
            };
            *(*self.encoder).sample_rate_ptr() = self.rate;
            *(*self.encoder).bits_per_raw_sample_ptr() = self.bits;
            *(*self.encoder).time_base_ptr() = Rational {
                num: 1,
                den: self.rate,
            };
            *(*self.encoder).thread_count_ptr() = win::workers();
            done(av_channel_layout_copy(
                (*self.encoder).ch_layout_ptr(),
                (*frame).ch_layout_ptr(),
            ))?;
            done(avformat_alloc_output_context2(
                &raw mut self.output,
                ptr::null(),
                c"flac".as_ptr(),
                request.output,
            ))?;
            *(*self.output).interrupt_callback_ptr() = Interrupt {
                callback: Some(crate::media::interrupted),
                opaque: std::ptr::from_ref(call).cast_mut().cast(),
            };
            if (*(*self.output).oformat()).flags() & AVFMT_GLOBALHEADER != 0 {
                *(*self.encoder).flags_ptr() |= AV_CODEC_FLAG_GLOBAL_HEADER;
            }
            let mut options = crate::ffmpeg::Dictionary(ptr::null_mut());
            done(av_dict_set_int(
                &raw mut options.0,
                c"compression_level".as_ptr(),
                i64::from(request.compression),
                0,
            ))?;
            done(avcodec_open2(self.encoder, codec, &raw mut options.0))?;
            drop(options);
            let stream = avformat_new_stream(self.output, ptr::null());
            if stream.is_null() {
                return Err(ENOMEM);
            }
            *(*stream).time_base_ptr() = (*self.encoder).time_base();
            done(avcodec_parameters_from_context(
                (*stream).codecpar(),
                self.encoder,
            ))?;
            let tag_count = usize::try_from(request.tag_count).map_err(|_| EINVAL)?;
            for i in 0..tag_count {
                let key = *request.tags.add(i * 2);
                if key.is_null() {
                    return Err(EINVAL);
                }
                done(av_dict_set(
                    (*self.output).metadata_ptr(),
                    key,
                    *request.tags.add(i * 2 + 1),
                    0,
                ))?;
            }
            let mut cover = ptr::null_mut();
            if request.cover != 0 {
                for source in streams(input) {
                    if (*source).disposition() & AV_DISPOSITION_ATTACHED_PIC == 0 {
                        continue;
                    }
                    let picture = avformat_new_stream(self.output, ptr::null());
                    if picture.is_null() {
                        return Err(ENOMEM);
                    }
                    done(avcodec_parameters_copy(
                        (*picture).codecpar(),
                        (*source).codecpar(),
                    ))?;
                    // The minimal audio build has no image decoders, so FFmpeg may
                    // leave attached-picture dimensions unset. Keep the packet intact.
                    let parameters = (*picture).codecpar();
                    if (*parameters).width() <= 0 || (*parameters).height() <= 0 {
                        let packet = (*source).attached_pic();
                        if packet.size() <= 0 || packet.data().is_null() {
                            return Err(EINVAL);
                        }
                        let packet_size = usize::try_from(packet.size()).map_err(|_| EINVAL)?;
                        let bytes = std::slice::from_raw_parts(packet.data(), packet_size);
                        let (dimensions, _) =
                            dvda_image::codec::metadata(std::io::Cursor::new(bytes))
                                .map_err(|_| EINVAL)?;
                        *(*parameters).width_ptr() =
                            i32::try_from(dimensions.width()).map_err(|_| EINVAL)?;
                        *(*parameters).height_ptr() =
                            i32::try_from(dimensions.height()).map_err(|_| EINVAL)?;
                    }
                    *(*picture).disposition_ptr() = AV_DISPOSITION_ATTACHED_PIC;
                    *(*picture).time_base_ptr() = Rational { num: 1, den: 90000 };
                    cover = source;
                    break;
                }
            }
            done(avio_open2(
                (*self.output).pb_ptr(),
                request.output,
                2,
                (*self.output).interrupt_callback_ptr(),
                ptr::null_mut(),
            ))?;
            let mut header_options = crate::ffmpeg::Dictionary(ptr::null_mut());
            done(avformat_write_header(
                self.output,
                &raw mut header_options.0,
            ))?;
            if !cover.is_null() {
                let mut picture = av_packet_clone((*cover).attached_pic_ptr());
                if picture.is_null() {
                    return Err(ENOMEM);
                }
                *(*picture).stream_index_ptr() = 1;
                *(*picture).pts_ptr() = 0;
                *(*picture).dts_ptr() = 0;
                let status = av_interleaved_write_frame(self.output, picture);
                av_packet_free(&raw mut picture);
                done(status)?;
            }
            self.fifo = av_audio_fifo_alloc(
                if self.bits == 16 {
                    AV_SAMPLE_FMT_S16
                } else {
                    AV_SAMPLE_FMT_S32
                },
                self.channels,
                4096,
            );
            if self.fifo.is_null() {
                return Err(ENOMEM);
            }
            Ok(())
        }
    }
    /// # Safety
    /// `frame` must be a live frame produced by `self.decoder`, and `call` must be valid for the call.
    unsafe fn initialize_resampler(
        &mut self,
        request: &Request,
        call: &Call,
        frame: *mut Frame,
    ) -> Result<(), i32> {
        unsafe {
            self.channels = (*frame).ch_layout().nb_channels();
            self.rate = if request.rate == 0 {
                (*frame).sample_rate()
            } else {
                i32::try_from(request.rate).map_err(|_| EINVAL)?
            };
            if self.source_bits == 0 {
                self.source_bits = u16::try_from((*self.decoder).bits_per_raw_sample().max(0))
                    .map_err(|_| EINVAL)?;
            }
            self.bits = if request.bits == 0 {
                if self.source_bits > 16 || self.source_float {
                    24
                } else {
                    16
                }
            } else {
                i32::try_from(request.bits).map_err(|_| EINVAL)?
            };
            if self.channels <= 0 || self.rate <= 0 || !matches!(self.bits, 16 | 20 | 24) {
                return Err(EINVAL);
            }
            // Raw 24-bit and 32-bit outputs read the packed buffer as 32-bit samples,
            // while raw 16-bit output reads it as 16-bit samples.
            if (self.bits == 16 && matches!(request.output_format, 2 | 4))
                || (self.bits != 16 && request.output_format == 3)
            {
                return Err(EINVAL);
            }
            self.input_format = (*frame).format();
            self.input_rate = (*frame).sample_rate();
            let source_float = self.source_float
                || (!self.source_pcm
                    && self.source_bits == 0
                    && matches!(
                        (*frame).format(),
                        AV_SAMPLE_FMT_FLT
                            | AV_SAMPLE_FMT_FLTP
                            | AV_SAMPLE_FMT_DBL
                            | AV_SAMPLE_FMT_DBLP
                    ));
            if dvda_audio::dither::enabled(
                request.dither != 0 && request.output_format != 5,
                self.source_bits,
                source_float,
                u16::try_from(self.bits).map_err(|_| EINVAL)?,
            ) {
                let seed = dvda_audio::dither::deterministic_seed(
                    u32::try_from(self.input_rate.max(0)).map_err(|_| EINVAL)?,
                    u32::try_from(self.rate).map_err(|_| EINVAL)?,
                    u32::try_from(self.channels).map_err(|_| EINVAL)?,
                    self.source_bits,
                    source_float,
                );
                self.dither = Some(dvda_audio::dither::Tpdf::new(seed));
                call.message(2, "16-bit output: applying Rust TPDF dither");
            }
            self.format = if self.dither.is_some() {
                AV_SAMPLE_FMT_DBL
            } else if self.bits == 20 {
                AV_SAMPLE_FMT_DBLP
            } else if self.bits == 16 {
                AV_SAMPLE_FMT_S16
            } else {
                AV_SAMPLE_FMT_S32
            };
            done(swr_alloc_set_opts2(
                &raw mut self.swr,
                (*frame).ch_layout_ptr(),
                self.format,
                self.rate,
                (*frame).ch_layout_ptr(),
                (*frame).format(),
                (*frame).sample_rate(),
                0,
                ptr::null_mut(),
            ))?;
            done(av_opt_set(
                self.swr,
                c"dither_method".as_ptr(),
                c"none".as_ptr(),
                0,
            ))?;
            if request.soxr != 0 {
                done(av_opt_set(
                    self.swr,
                    c"resampler".as_ptr(),
                    c"soxr".as_ptr(),
                    0,
                ))?;
            }
            done(swr_init(self.swr))
        }
    }
    /// # Safety
    /// `frame` must be a frame produced by `self.decoder`. It may be NULL only while the converter
    /// is still uninitialized, before the first frame arrives. The caller keeps ownership of `frame`.
    #[expect(
        clippy::too_many_lines,
        reason = "Conversion keeps resampler output ownership, quantization, sinks, and cleanup in one transaction"
    )]
    unsafe fn convert(
        &mut self,
        request: &Request,
        call: &Call,
        frame: *mut Frame,
    ) -> Result<(), i32> {
        unsafe {
            if !self.initialized {
                if frame.is_null() {
                    return Ok(());
                }
                self.initialize_resampler(request, call, frame)?;
                if let Some(sink) = self.pcm_sink.as_deref_mut() {
                    let mut mask = 0u32;
                    for index in 0..u32::try_from(self.channels).map_err(|_| EINVAL)? {
                        let channel =
                            av_channel_layout_channel_from_index((*frame).ch_layout_ptr(), index);
                        if !(0..32).contains(&channel) {
                            mask = 0;
                            break;
                        }
                        mask |= 1 << channel;
                    }
                    sink.start(PcmFormat {
                        sample_rate: u32::try_from(self.rate).map_err(|_| EINVAL)?,
                        bits: u32::try_from(self.bits).map_err(|_| EINVAL)?,
                        channels: u32::try_from(self.channels).map_err(|_| EINVAL)?,
                        channel_mask: mask,
                    })?;
                } else if matches!(request.output_format, 1 | 6) {
                    self.container(request, call, self.input, frame)?;
                } else if request.output_format == 5 {
                    self.md5 = av_md5_alloc();
                    if self.md5.is_null() {
                        return Err(ENOMEM);
                    }
                    av_md5_init(self.md5);
                } else if request.output_format != 0 {
                    if request.output.is_null() {
                        return Err(EINVAL);
                    }
                    self.file = Some(BufWriter::with_capacity(
                        STREAM_BUF_CAPACITY,
                        File::create(text(request.output)).map_err(|error| open_error(&error))?,
                    ));
                }
                self.initialized = true;
            }
            if !frame.is_null()
                && ((*frame).sample_rate() != self.input_rate
                    || (*frame).ch_layout().nb_channels() != self.channels
                    || (*frame).format() != self.input_format)
            {
                return Err(-1_668_179_713);
            }
            let input_count = if frame.is_null() {
                0
            } else {
                (*frame).nb_samples()
            };
            let capacity = swr_get_out_samples(self.swr, input_count);
            done(capacity)?;
            let needed = capacity.max(1);
            if needed > self.swr_capacity || self.swr_data.is_null() {
                self.free_swr_buffer();
                done(av_samples_alloc_array_and_samples(
                    &raw mut self.swr_data,
                    ptr::null_mut(),
                    self.channels,
                    needed,
                    self.format,
                    0,
                ))?;
                self.swr_capacity = needed;
            }
            let data = self.swr_data;
            let count = swr_convert(
                self.swr,
                data,
                needed,
                if frame.is_null() {
                    ptr::null()
                } else {
                    (*frame).extended_data().cast()
                },
                input_count,
            );
            done(count)?;
            if count == 0 {
                return Ok(());
            }
            let sample_count = usize::try_from(count).map_err(|_| EINVAL)?;
            let channels = usize::try_from(self.channels).map_err(|_| EINVAL)?;
            let values = sample_count.checked_mul(channels).ok_or(ENOMEM)?;
            let max_values = usize::try_from(isize::MAX).map_err(|_| ENOMEM)? / 4;
            if values > max_values {
                return Err(ENOMEM);
            }
            let source = if let Some(dither) = &mut self.dither {
                let plane = *data;
                if plane.is_null() {
                    return Err(INVALID);
                }
                self.scratch_quantized.clear();
                self.scratch_quantized.reserve(values);
                for index in 0..values {
                    self.scratch_quantized
                        .push(dither.quantize(read_unaligned_sample::<f64>(plane, index)));
                }
                PackedSource::Quantized
            } else if self.bits == 20 {
                self.scratch_converted.clear();
                self.scratch_converted.reserve(values);
                for sample in 0..sample_count {
                    for channel in 0..channels {
                        let plane = *data.add(channel);
                        if plane.is_null() {
                            return Err(INVALID);
                        }
                        let value = read_unaligned_sample::<f64>(plane, sample);
                        // The clamp guarantees the destination i32 range before quantization.
                        #[expect(
                            clippy::cast_possible_truncation,
                            reason = "floor and clamp produce integral values in the 20-bit signed range before this cast"
                        )]
                        let quantized = (value * 524_288.0 + 0.5)
                            .floor()
                            .clamp(-524_288.0, 524_287.0)
                            as i32;
                        self.scratch_converted.push(quantized * 4096);
                    }
                }
                PackedSource::Converted
            } else {
                PackedSource::Resampled
            };
            let packed = self.packed_ptr(source);
            if packed.is_null() {
                return Err(INVALID);
            }
            self.samples += i64::from(count);
            if let Some(wave) = &mut self.wave {
                if self.bits == 16 {
                    wave.write_frames(std::slice::from_raw_parts(packed, values * 2))
                        .map_err(|error| open_error(&error))?;
                } else {
                    pack_u24_le(&mut self.scratch_bytes, packed, values);
                    wave.write_frames(&self.scratch_bytes)
                        .map_err(|error| open_error(&error))?;
                }
            }
            if !self.fifo.is_null() {
                let mut plane = packed.cast_mut();
                if av_audio_fifo_write(self.fifo, (&raw mut plane).cast(), count) != count {
                    return Err(ENOMEM);
                }
                self.encode_fifo(call, false)?;
            }
            let packed = self.packed_ptr(source);
            if !self.md5.is_null() {
                if self.bits == 16 {
                    av_md5_update(self.md5, packed, values * 2);
                } else {
                    pack_u24_le(&mut self.scratch_bytes, packed, values);
                    av_md5_update(
                        self.md5,
                        self.scratch_bytes.as_ptr(),
                        self.scratch_bytes.len(),
                    );
                }
            }
            if let Some(file) = &mut self.file {
                if request.output_format == 2 {
                    pack_u24_le(&mut self.scratch_bytes, packed, values);
                    file.write_all(&self.scratch_bytes).map_err(|_| EIO)?;
                } else {
                    file.write_all(std::slice::from_raw_parts(
                        packed,
                        values * if request.output_format == 3 { 2 } else { 4 },
                    ))
                    .map_err(|_| EIO)?;
                }
            }
            if let Some(sink) = self.pcm_sink.as_deref_mut() {
                if self.bits == 16 {
                    self.scratch_pcm.clear();
                    self.scratch_pcm.reserve(values);
                    for index in 0..values {
                        self.scratch_pcm
                            .push(i32::from(read_unaligned_sample::<i16>(packed, index)) << 8);
                    }
                    sink.write(&self.scratch_pcm)?;
                } else {
                    #[expect(
                        clippy::cast_ptr_alignment,
                        reason = "This branch receives only FFmpeg-aligned S32 planes or Vec<i32>; i16 and f64 planes use other branches"
                    )]
                    sink.write(std::slice::from_raw_parts(packed.cast::<i32>(), values))?;
                }
            }
            if self.samples - self.progress >= i64::from((self.rate / 4).max(1)) {
                self.progress = self.samples;
                call.message(
                    3,
                    &format!(
                        "out_time_us={}",
                        av_rescale(self.samples, 1_000_000, i64::from(self.rate))
                    ),
                );
            }
            Ok(())
        }
    }
    /// # Safety
    /// `self.decoder` and `self.frame` must be the live objects of this converter. `request` and
    /// `call` must be valid for the call.
    unsafe fn pcm_packet(&mut self, request: &Request, call: &Call, codec: i32) -> Result<(), i32> {
        use dvda_audio::pcm::Encoding;
        unsafe {
            let encoding = match codec {
                AV_CODEC_ID_PCM_S8 => Encoding::Signed8,
                AV_CODEC_ID_PCM_U8 => Encoding::Unsigned8,
                AV_CODEC_ID_PCM_S16LE => Encoding::Signed16,
                AV_CODEC_ID_PCM_S24LE => Encoding::Signed24,
                AV_CODEC_ID_PCM_S32LE => Encoding::Signed32,
                AV_CODEC_ID_PCM_F32LE => Encoding::Float32,
                AV_CODEC_ID_PCM_F64LE => Encoding::Float64,
                _ => return Err(EINVAL),
            };
            let channels = (*self.decoder).ch_layout().nb_channels();
            let size = (*self.packet).size();
            if channels <= 0 || size < 0 {
                return Err(INVALID);
            }
            let channels = usize::try_from(channels).map_err(|_| EINVAL)?;
            let size = usize::try_from(size).map_err(|_| EINVAL)?;
            let frame_bytes = channels.checked_mul(encoding.bytes()).ok_or(ENOMEM)?;
            if !size.is_multiple_of(frame_bytes) {
                return Err(INVALID);
            }
            if size == 0 {
                return Ok(());
            }
            if (*self.packet).data().is_null() {
                return Err(INVALID);
            }
            self.pcm_bytes(
                request,
                call,
                encoding,
                std::slice::from_raw_parts((*self.packet).data(), size),
            )
        }
    }
    unsafe fn pcm_bytes(
        &mut self,
        request: &Request,
        call: &Call,
        encoding: dvda_audio::pcm::Encoding,
        bytes: &[u8],
    ) -> Result<(), i32> {
        unsafe {
            let channels = (*self.decoder).ch_layout().nb_channels();
            if channels <= 0 {
                return Err(INVALID);
            }
            let channels = usize::try_from(channels).map_err(|_| EINVAL)?;
            let frame_bytes = channels.checked_mul(encoding.bytes()).ok_or(ENOMEM)?;
            if !bytes.len().is_multiple_of(frame_bytes) {
                return Err(INVALID);
            }
            encoding
                .decode(bytes, &mut self.pcm_samples)
                .map_err(|_| INVALID)?;
            let frames = i32::try_from(self.pcm_samples.len() / channels).map_err(|_| EINVAL)?;
            let sample_bytes = self
                .pcm_samples
                .len()
                .checked_mul(size_of::<f64>())
                .ok_or(ENOMEM)?;
            av_frame_unref(self.frame);
            *(*self.frame).format_ptr() = AV_SAMPLE_FMT_DBL;
            *(*self.frame).sample_rate_ptr() = (*self.decoder).sample_rate();
            *(*self.frame).nb_samples_ptr() = frames;
            done(av_channel_layout_copy(
                (*self.frame).ch_layout_ptr(),
                (*self.decoder).ch_layout_ptr(),
            ))?;
            done(av_frame_get_buffer(self.frame, 0))?;
            std::ptr::copy_nonoverlapping(
                self.pcm_samples.as_ptr().cast::<u8>(),
                (*self.frame).data()[0],
                sample_bytes,
            );
            self.convert(request, call, self.frame)?;
            av_frame_unref(self.frame);
            Ok(())
        }
    }
    unsafe fn receive(&mut self, request: &Request, call: &Call) -> Result<(), i32> {
        unsafe {
            loop {
                let result = avcodec_receive_frame(self.decoder, self.frame);
                if result == EAGAIN || result == EOF {
                    return Ok(());
                }
                done(result)?;
                if call.cancelled() {
                    return Err(EXIT);
                }
                let result = self.convert(request, call, self.frame);
                av_frame_unref(self.frame);
                result?;
            }
        }
    }
}
/// # Safety
/// `input` must be an open `AVFormatContext` whose stream information has been read, owned by
/// the caller and alive for the call. `request` and `call` must be valid for the call.
#[expect(
    clippy::too_many_lines,
    reason = "Audio input retains decode, FIFO, flush, and cancellation cleanup in one transaction"
)]
pub(crate) unsafe fn audio_input(
    request: &Request,
    call: &Call,
    input: *mut Format,
    mut wave: Option<dvda_audio::wav::Reader<std::fs::File>>,
    pcm_sink: Option<&mut dyn PcmSink>,
) -> Result<(), i32> {
    unsafe {
        if request.output_format > 6 || (pcm_sink.is_some() && request.output_format != 0) {
            return Err(EINVAL);
        }
        let streams = streams(input);
        let stream = streams
            .iter()
            .position(|s| (*(**s).codecpar()).codec_type() == 1)
            .ok_or(-1_381_258_232)?;
        let stream_index = i32::try_from(stream).map_err(|_| EINVAL)?;
        let parameters = (*streams[stream]).codecpar();
        let pcm = matches!(
            (*parameters).codec_id(),
            AV_CODEC_ID_PCM_S8
                | AV_CODEC_ID_PCM_U8
                | AV_CODEC_ID_PCM_S16LE
                | AV_CODEC_ID_PCM_S24LE
                | AV_CODEC_ID_PCM_S32LE
                | AV_CODEC_ID_PCM_F32LE
                | AV_CODEC_ID_PCM_F64LE
        );
        let codec = avcodec_find_decoder((*parameters).codec_id());
        if codec.is_null() && !pcm {
            return Err(-1_128_613_112);
        }
        let source_bits = match (*parameters).bits_per_raw_sample() {
            bits if bits > 0 => u16::try_from(bits).map_err(|_| EINVAL)?,
            _ => match (*parameters).codec_id() {
                AV_CODEC_ID_PCM_S8 | AV_CODEC_ID_PCM_U8 => 8,
                AV_CODEC_ID_PCM_S16LE => 16,
                AV_CODEC_ID_PCM_S24LE => 24,
                AV_CODEC_ID_PCM_S32LE | AV_CODEC_ID_PCM_F32LE => 32,
                AV_CODEC_ID_PCM_F64LE => 64,
                _ => 0,
            },
        };
        let mut a = Audio {
            decoder: avcodec_alloc_context3(codec),
            frame: av_frame_alloc(),
            packet: av_packet_alloc(),
            encode_frame: ptr::null_mut(),
            encode_packet: ptr::null_mut(),
            swr: ptr::null_mut(),
            swr_data: ptr::null_mut(),
            swr_capacity: 0,
            md5: ptr::null_mut(),
            file: None,
            wave: None,
            wave_tags: Vec::new(),
            scratch_converted: Vec::new(),
            scratch_quantized: Vec::new(),
            scratch_bytes: Vec::new(),
            scratch_pcm: Vec::new(),
            pcm_samples: Vec::new(),
            rate: 0,
            bits: 0,
            channels: 0,
            format: 0,
            input_format: 0,
            input_rate: 0,
            initialized: false,
            source_pcm: pcm,
            source_bits,
            source_float: matches!(
                (*parameters).codec_id(),
                AV_CODEC_ID_PCM_F32LE | AV_CODEC_ID_PCM_F64LE
            ),
            dither: None,
            samples: 0,
            progress: 0,
            encoder: ptr::null_mut(),
            output: ptr::null_mut(),
            fifo: ptr::null_mut(),
            input,
            pcm_sink,
        };
        if a.decoder.is_null() || a.frame.is_null() || a.packet.is_null() {
            return Err(ENOMEM);
        }
        done(avcodec_parameters_to_context(
            a.decoder,
            (*streams[stream]).codecpar(),
        ))?;
        *(*a.decoder).thread_count_ptr() = win::workers();
        *(*a.decoder).err_recognition_ptr() = AV_EF_CRCCHECK | AV_EF_EXPLODE;
        if !pcm {
            done(avcodec_open2(a.decoder, codec, ptr::null_mut()))?;
        }
        if let Some(reader) = &mut wave {
            let mut bytes = vec![0; reader.format.block_align() * 16384];
            loop {
                if call.cancelled() {
                    return Err(EXIT);
                }
                let count = reader
                    .read_frames(&mut bytes)
                    .map_err(|error| open_error(&error))?;
                if count == 0 {
                    break;
                }
                a.pcm_bytes(request, call, reader.format.encoding, &bytes[..count])?;
            }
        } else {
            loop {
                if call.cancelled() {
                    return Err(EXIT);
                }
                let status = av_read_frame(input, a.packet);
                if status == EOF {
                    break;
                }
                done(status)?;
                if (*a.packet).stream_index() == stream_index {
                    if pcm {
                        a.pcm_packet(request, call, (*parameters).codec_id())?;
                    } else {
                        done(avcodec_send_packet(a.decoder, a.packet))?;
                        a.receive(request, call)?;
                    }
                }
                av_packet_unref(a.packet);
            }
        }
        if !pcm {
            done(avcodec_send_packet(a.decoder, ptr::null()))?;
            a.receive(request, call)?;
        }
        a.convert(request, call, ptr::null_mut())?;
        if !a.initialized {
            return Err(INVALID);
        }
        if !a.encoder.is_null() {
            a.encode_fifo(call, true)?;
            a.encode(ptr::null_mut())?;
            done(av_write_trailer(a.output))?;
            done(avio_closep((*a.output).pb_ptr()))?;
        }
        if let Some(wave) = a.wave.take() {
            wave.finish_with_tags(&a.wave_tags)
                .map_err(|error| open_error(&error))?;
        }
        if let Some(file) = &mut a.file {
            file.flush().map_err(|_| EIO)?;
        }
        if let Some(sink) = a.pcm_sink.as_deref_mut() {
            sink.finish()?;
        }
        call.message(
            3,
            &format!(
                "out_time_us={}",
                av_rescale(a.samples, 1_000_000, i64::from(a.rate))
            ),
        );
        if !a.md5.is_null() {
            let mut digest = [0u8; 16];
            av_md5_final(a.md5, digest.as_mut_ptr());
            let text = digest.iter().fold(String::new(), |mut text, byte| {
                let _ = std::fmt::Write::write_fmt(&mut text, format_args!("{byte:02x}"));
                text
            });
            call.message(1, &format!("MD5={text}"));
        }
        call.message(2, &format!("Number of samples: {}", a.samples));
        Ok(())
    }
}
fn rgb24_raster(
    size: dvda_image::geometry::Dimensions,
    stride: usize,
    data: &[u8],
) -> Result<dvda_image::raster::Raster, i32> {
    let row_bytes = (size.width() as usize).checked_mul(3).ok_or(INVALID)?;
    let required = (size.height() as usize - 1)
        .checked_mul(stride)
        .and_then(|offset| offset.checked_add(row_bytes))
        .ok_or(INVALID)?;
    if stride < row_bytes || data.len() < required {
        return Err(INVALID);
    }
    let mut image = dvda_image::raster::Raster::solid(size, [0, 0, 0, 255]).map_err(|_| ENOMEM)?;
    for y in 0..size.height() {
        let start = y as usize * stride;
        let y = i32::try_from(y).map_err(|_| INVALID)?;
        for (x, pixel) in data[start..start + row_bytes]
            .as_chunks::<3>()
            .0
            .iter()
            .enumerate()
        {
            let x = i32::try_from(x).map_err(|_| INVALID)?;
            image.blend_pixel(x, y, [pixel[0], pixel[1], pixel[2], 255]);
        }
    }
    Ok(image)
}

/// # Safety
/// `input` must be an open `AVFormatContext` whose stream information has been read, owned by
/// the caller and alive for the call. `request` and `call` must be valid for the call.
#[expect(
    clippy::too_many_lines,
    reason = "Video setup retains codec, scaler, frame ownership, and cleanup in one transaction"
)]
pub unsafe fn video(request: &Request, call: &Call, input: *mut Format) -> Result<(), i32> {
    let (image, output) = unsafe {
        if request.output.is_null() {
            return Err(EINVAL);
        }
        let mut codec = ptr::null();
        let stream = av_find_best_stream(input, 0, -1, -1, &raw mut codec, 0);
        done(stream)?;
        let mut decoder = avcodec_alloc_context3(codec);
        let mut frame = av_frame_alloc();
        let mut rgb = av_frame_alloc();
        let mut packet = av_packet_alloc();
        let mut scale = ptr::null_mut();
        let result = (|| {
            if decoder.is_null() || frame.is_null() || rgb.is_null() || packet.is_null() {
                return Err(ENOMEM);
            }
            let stream_offset = usize::try_from(stream).map_err(|_| EINVAL)?;
            done(avcodec_parameters_to_context(
                decoder,
                (*streams(input)[stream_offset]).codecpar(),
            ))?;
            *(*decoder).thread_count_ptr() = win::workers();
            done(avcodec_open2(decoder, codec, ptr::null_mut()))?;
            loop {
                if call.cancelled() {
                    return Err(EXIT);
                }
                let status = av_read_frame(input, packet);
                if status != EOF {
                    done(status)?;
                }
                if status == EOF || (*packet).stream_index() == stream {
                    done(avcodec_send_packet(
                        decoder,
                        if status == EOF { ptr::null() } else { packet },
                    ))?;
                    let receive = avcodec_receive_frame(decoder, frame);
                    if receive >= 0 {
                        break;
                    }
                    if receive != EAGAIN {
                        return Err(receive);
                    }
                    if status == EOF {
                        return Err(INVALID);
                    }
                }
                av_packet_unref(packet);
            }
            *(*rgb).format_ptr() = AV_PIX_FMT_RGB24;
            *(*rgb).width_ptr() = (*frame).width();
            *(*rgb).height_ptr() = (*frame).height();
            done(av_frame_get_buffer(rgb, 0))?;
            scale = sws_getContext(
                (*frame).width(),
                (*frame).height(),
                (*frame).format(),
                (*frame).width(),
                (*frame).height(),
                AV_PIX_FMT_RGB24,
                4,
                ptr::null(),
                ptr::null(),
                ptr::null(),
            );
            if scale.is_null() {
                return Err(ENOMEM);
            }
            if sws_scale(
                scale,
                (*frame).data().as_ptr().cast(),
                (*frame).linesize().as_ptr(),
                0,
                (*frame).height(),
                (*rgb).data().as_ptr(),
                (*rgb).linesize().as_ptr(),
            ) != (*frame).height()
            {
                return Err(EIO);
            }
            let size = dvda_image::geometry::Dimensions::new(
                u32::try_from((*rgb).width()).map_err(|_| INVALID)?,
                u32::try_from((*rgb).height()).map_err(|_| INVALID)?,
            )
            .map_err(|_| INVALID)?;
            let row_bytes = (size.width() as usize).checked_mul(3).ok_or(ENOMEM)?;
            let stride = (*rgb).linesize()[0];
            if stride < 0 || (*rgb).data()[0].is_null() {
                return Err(INVALID);
            }
            let stride = usize::try_from(stride).map_err(|_| INVALID)?;
            if stride < row_bytes {
                return Err(INVALID);
            }
            let image = rgb24_raster(
                size,
                stride,
                std::slice::from_raw_parts(
                    (*rgb).data()[0],
                    (size.height() as usize - 1)
                        .checked_mul(stride)
                        .and_then(|offset| offset.checked_add(row_bytes))
                        .ok_or(INVALID)?,
                ),
            )?;
            Ok((image, text(request.output)))
        })();
        sws_freeContext(scale);
        avcodec_free_context(&raw mut decoder);
        av_frame_free(&raw mut frame);
        av_frame_free(&raw mut rgb);
        av_packet_free(&raw mut packet);
        result
    }?;
    let mut file = File::create(output).map_err(|error| open_error(&error))?;
    dvda_image::codec::write_png(&image, &mut file).map_err(|_| EIO)?;
    file.flush().map_err(|_| EIO)?;
    Ok(())
}

#[cfg(test)]
mod video_png_tests {
    use super::*;
    use dvda_image::{codec, geometry::Dimensions};

    #[test]
    fn rgb24_padding_and_png_pixels() {
        let size = Dimensions::new(2, 2).unwrap();
        let data = [255, 0, 1, 2, 128, 254, 99, 99, 0, 3, 255, 127, 64, 32];
        let image = rgb24_raster(size, 8, &data).unwrap();
        let expected = [
            255, 0, 1, 255, 2, 128, 254, 255, 0, 3, 255, 255, 127, 64, 32, 255,
        ];
        assert_eq!(image.rgba(), expected);
        let mut png = Vec::new();
        codec::write_png(&image, &mut png).unwrap();
        let decoded = codec::decode(std::io::Cursor::new(png)).unwrap();
        assert_eq!(decoded.dimensions(), size);
        assert_eq!(decoded.rgba(), expected);
    }

    #[test]
    fn rgb24_rejects_invalid_layout() {
        let size = Dimensions::new(2, 2).unwrap();
        for (stride, data) in [(5, &[0; 14][..]), (8, &[0; 13][..]), (usize::MAX, &[][..])] {
            assert_eq!(rgb24_raster(size, stride, data).unwrap_err(), INVALID);
        }
    }
}
