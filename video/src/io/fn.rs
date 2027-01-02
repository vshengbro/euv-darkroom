use super::*;

/// Returns the cached 256-entry exact sRGB `u8` to linear `f32` lookup table.
///
/// # Returns
/// - `&'static [f32; 256]` - Precomputed sRGB-to-linear table.
pub(crate) fn srgb_u8_to_linear_lut() -> &'static [f32; 256] {
    SRGB_U8_TO_LINEAR_LUT.get_or_init(|| {
        let mut table: [f32; 256] = [0.0; 256];
        for (idx, slot) in table.iter_mut().enumerate() {
            *slot = ColorMath::srgb_to_linear(idx as f32 / 255.0);
        }
        table
    })
}

/// Returns the cached 65536-entry linear `[0, 1]` to sRGB `u8` lookup table.
///
/// # Returns
/// - `&'static [u8]` - Precomputed linear-to-sRGB 8-bit table.
pub(crate) fn linear_to_srgb_u8_lut() -> &'static [u8] {
    LINEAR_TO_SRGB_U8_LUT
        .get_or_init(|| {
            let mut table: Vec<u8> = Vec::with_capacity(LINEAR_U8_LUT_MAX + 1);
            for idx in 0..=LINEAR_U8_LUT_MAX {
                let lin: f32 = idx as f32 / LINEAR_U8_LUT_MAX as f32;
                table.push(ColorMath::linear_to_srgb_u8(lin));
            }
            table
        })
        .as_slice()
}

/// Returns the cached 4097-entry linear `[0, 1]` to sRGB `f32` interpolation table.
///
/// # Returns
/// - `&'static [f32]` - Precomputed sRGB float lookup table.
fn linear_to_srgb_f32_lut() -> &'static [f32] {
    LINEAR_TO_SRGB_F32_LUT
        .get_or_init(|| {
            let mut table: Vec<f32> = Vec::with_capacity(LINEAR_F32_LUT_STEPS + 1);
            for idx in 0..=LINEAR_F32_LUT_STEPS {
                let lin: f32 = idx as f32 / LINEAR_F32_LUT_STEPS as f32;
                table.push(ColorMath::linear_to_srgb(lin));
            }
            table
        })
        .as_slice()
}

/// Converts a linear light sample to 16-bit sRGB using exact linear toe + interpolated `OnceLock` LUT.
///
/// # Arguments
/// - `f32` - Linear channel value.
///
/// # Returns
/// - `u16` - Quantized 16-bit sRGB sample.
pub(crate) fn linear_to_srgb_u16_fast_impl(value: f32) -> u16 {
    let clamped: f32 = value.clamp(0.0, 1.0);
    if clamped <= 0.003_130_8 {
        return (clamped * 12.92 * 65_535.0).round().clamp(0.0, 65_535.0) as u16;
    }
    let table: &[f32] = linear_to_srgb_f32_lut();
    let scaled: f32 = clamped * LINEAR_F32_LUT_STEPS as f32;
    let idx: usize = (scaled.floor() as usize).min(LINEAR_F32_LUT_STEPS - 1);
    let frac: f32 = scaled - idx as f32;
    let srgb: f32 = table[idx] + (table[idx + 1] - table[idx]) * frac;
    (srgb * 65_535.0).round().clamp(0.0, 65_535.0) as u16
}

/// Converts packed 8-bit sRGB RGBA bytes into a linear [`Rgba32FImage`] in parallel via `OnceLock` LUT.
///
/// # Arguments
/// - `&[u8]` - Packed RGBA byte slice of length `width * height * 4`.
/// - `u32` - Frame width in pixels.
/// - `u32` - Frame height in pixels.
///
/// # Returns
/// - `Result<Rgba32FImage, String>` - Linear RGBA32F image or length mismatch error.
pub(crate) fn rgba_u8_to_linear_image_impl(
    raw: &[u8],
    width: u32,
    height: u32,
) -> Result<Rgba32FImage, String> {
    let expected: usize = width as usize * height as usize * 4;
    if raw.len() != expected {
        return Err(ERR_FFMPEG_DECODE.to_string());
    }
    let lut: &[f32; 256] = srgb_u8_to_linear_lut();
    let row_len: usize = (width as usize * 4).max(4);
    let mut linear: Vec<f32> = vec![0.0; expected];
    linear
        .par_chunks_exact_mut(row_len)
        .zip(raw.par_chunks_exact(row_len))
        .for_each(|(dst_row, src_row): (&mut [f32], &[u8])| {
            let inv255: f32 = 1.0 / 255.0;
            for (d, s) in dst_row
                .as_chunks_mut::<4>()
                .0
                .iter_mut()
                .zip(src_row.as_chunks::<4>().0.iter())
            {
                d[0] = lut[usize::from(s[0])];
                d[1] = lut[usize::from(s[1])];
                d[2] = lut[usize::from(s[2])];
                d[3] = f32::from(s[3]) * inv255;
            }
        });
    Rgba32FImage::from_raw(width, height, linear).ok_or_else(|| ERR_FFMPEG_DECODE.to_string())
}

/// Converts a linear [`Rgba32FImage`] into packed 8-bit RGBA bytes in parallel via `OnceLock` LUT.
///
/// # Arguments
/// - `&Rgba32FImage` - Linear RGBA32F source frame.
///
/// # Returns
/// - `Vec<u8>` - Packed 8-bit sRGB RGBA bytes.
pub(crate) fn linear_image_to_rgba_u8_impl(image: &Rgba32FImage) -> Vec<u8> {
    let raw: &[f32] = image.as_raw();
    let lut: &[u8] = linear_to_srgb_u8_lut();
    let scale: f32 = LINEAR_U8_LUT_MAX as f32;
    let row_len: usize = (image.width() as usize * 4).max(4);
    let mut out: Vec<u8> = vec![0u8; raw.len()];
    out.par_chunks_exact_mut(row_len)
        .zip(raw.par_chunks_exact(row_len))
        .for_each(|(dst_row, src_row): (&mut [u8], &[f32])| {
            for (dst, src) in dst_row
                .as_chunks_mut::<4>()
                .0
                .iter_mut()
                .zip(src_row.as_chunks::<4>().0.iter())
            {
                let r_idx: usize =
                    ((src[0].clamp(0.0, 1.0) * scale + 0.5) as usize).min(LINEAR_U8_LUT_MAX);
                let g_idx: usize =
                    ((src[1].clamp(0.0, 1.0) * scale + 0.5) as usize).min(LINEAR_U8_LUT_MAX);
                let b_idx: usize =
                    ((src[2].clamp(0.0, 1.0) * scale + 0.5) as usize).min(LINEAR_U8_LUT_MAX);
                dst[0] = lut[r_idx];
                dst[1] = lut[g_idx];
                dst[2] = lut[b_idx];
                dst[3] = (src[3].clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
            }
        });
    out
}

/// Converts a linear light sample into a 16-bit SMPTE ST.2084 PQ HDR code value.
///
/// # Arguments
/// - `f32` - Linear RGB channel value.
///
/// # Returns
/// - `u16` - 16-bit PQ code value.
fn linear_to_pq_u16(value: f32) -> u16 {
    let norm: f32 = (value.max(0.0) * 0.02).clamp(0.0, 1.0);
    let enc: f32 = TransferFunction::PqSt2084.from_linear(norm);
    (enc.clamp(0.0, 1.0) * 65_535.0).round() as u16
}

/// Converts a linear [`Rgba32FImage`] into packed 16-bit RGB (`rgb48le`) bytes in parallel.
///
/// # Arguments
/// - `&Rgba32FImage` - Linear RGBA32F source frame.
/// - `bool` - True for PQ ST.2084 HDR encoding, false for 16-bit sRGB encoding.
///
/// # Returns
/// - `Vec<u8>` - Packed little-endian `rgb48le` bytes.
pub(crate) fn linear_image_to_rgb48le_impl(image: &Rgba32FImage, hdr_pq: bool) -> Vec<u8> {
    let raw: &[f32] = image.as_raw();
    let px_count: usize = raw.len() / 4;
    let mut out: Vec<u8> = vec![0u8; px_count * 6];
    let _lut_init: &[f32] = linear_to_srgb_f32_lut();
    out.par_chunks_exact_mut(6)
        .zip(raw.par_chunks_exact(4))
        .for_each(|(dst, src): (&mut [u8], &[f32])| {
            let (r16, g16, b16): (u16, u16, u16) = if hdr_pq {
                (
                    linear_to_pq_u16(src[0]),
                    linear_to_pq_u16(src[1]),
                    linear_to_pq_u16(src[2]),
                )
            } else {
                (
                    linear_to_srgb_u16_fast_impl(src[0]),
                    linear_to_srgb_u16_fast_impl(src[1]),
                    linear_to_srgb_u16_fast_impl(src[2]),
                )
            };
            let rb: [u8; 2] = r16.to_le_bytes();
            let gb: [u8; 2] = g16.to_le_bytes();
            let bb: [u8; 2] = b16.to_le_bytes();
            dst[0] = rb[0];
            dst[1] = rb[1];
            dst[2] = gb[0];
            dst[3] = gb[1];
            dst[4] = bb[0];
            dst[5] = bb[1];
        });
    out
}

/// Renders the requested timeline window into encoded PNG frames across all platforms.
///
/// # Arguments
/// - `&mut VideoSession` - Timeline session.
/// - `&VideoExportOptions` - Export settings.
///
/// # Returns
/// - `Result<Vec<Vec<u8>>, String>` - Encoded PNG buffers.
pub(crate) fn render_png_sequence_impl(
    session: &mut VideoSession,
    options: &VideoExportOptions,
) -> Result<Vec<Vec<u8>>, String> {
    let (start, end, fps, out_w, out_h): (f64, f64, f64, u32, u32) =
        resolve_export_params(session, options)?;
    let frame_count: usize = (((end - start) * fps).round().max(1.0)) as usize;
    let mut frames: Vec<Vec<u8>> = Vec::with_capacity(frame_count);
    for idx in 0..frame_count {
        let t: f64 = start + idx as f64 / fps;
        let rendered: Rgba32FImage = session.render_frame_at(t)?;
        let sized: Rgba32FImage = if rendered.dimensions() == (out_w, out_h) {
            rendered
        } else {
            Resampler::resize(&rendered, out_w, out_h, ResampleFilter::Bilinear)?
        };
        frames.push(Formats::encode(&sized, EXT_PNG)?);
    }
    Ok(frames)
}

/// Computes concrete export start, end, fps and even-aligned dimensions.
///
/// # Arguments
/// - `&VideoSession` - Timeline session.
/// - `&VideoExportOptions` - Requested overrides.
///
/// # Returns
/// - `Result<(f64, f64, f64, u32, u32), String>` - `(start, end, fps, width, height)`.
fn resolve_export_params(
    session: &VideoSession,
    options: &VideoExportOptions,
) -> Result<(f64, f64, f64, u32, u32), String> {
    let proj: &TimelineProject = session.get_project();
    let total: f64 = proj.duration_sec();
    let start: f64 = options.start_sec().unwrap_or(0.0).max(0.0);
    let end: f64 = options.end_sec().unwrap_or(total);
    if !start.is_finite() || !end.is_finite() || end <= start {
        return Err(ERR_EXPORT_EMPTY.to_string());
    }
    let fps: f64 = if options.get_fps().is_finite() && options.get_fps() > 0.0 {
        options.get_fps()
    } else {
        proj.get_fps().max(1.0)
    };
    let raw_w: u32 = if options.get_width() > 0 {
        options.get_width()
    } else {
        proj.get_width()
    };
    let raw_h: u32 = if options.get_height() > 0 {
        options.get_height()
    } else {
        proj.get_height()
    };
    let (min_w, min_h): (u32, u32) = if options.get_codec() == VideoCodec::DnxHr {
        (256, 120)
    } else {
        (16, 16)
    };
    let out_w: u32 = raw_w.max(min_w) & !1;
    let out_h: u32 = raw_h.max(min_h) & !1;
    Ok((start, end, fps, out_w, out_h))
}

/// Resolves the FFmpeg executable path honoring `DARKROOM_FFMPEG_DIR` when set to an absolute path.
///
/// # Returns
/// - `PathBuf` - Resolved FFmpeg command path.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) fn resolve_ffmpeg_bin() -> PathBuf {
    if let Some(dir) = env::var_os(ENV_FFMPEG_DIR) {
        let dir_path: PathBuf = PathBuf::from(dir);
        if dir_path.is_absolute() {
            return dir_path.join(FFMPEG_EXE);
        }
    }
    PathBuf::from(FFMPEG_BIN)
}

/// Queries and caches available encoder names from the host FFmpeg executable.
///
/// # Returns
/// - `&'static [String]` - Cached list of supported FFmpeg encoder names.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
fn available_ffmpeg_encoders() -> &'static [String] {
    FFMPEG_ENCODERS_CACHE
        .get_or_init(|| {
            let Ok(out) = Command::new(resolve_ffmpeg_bin())
                .args([
                    FFMPEG_ARG_HIDE_BANNER,
                    FFMPEG_ARG_LOGLEVEL,
                    FFMPEG_VAL_ERROR,
                    FFMPEG_ARG_ENCODERS,
                ])
                .output()
            else {
                return Vec::new();
            };
            let text: String = String::from_utf8_lossy(&out.stdout).into_owned();
            let mut names: Vec<String> = Vec::new();
            for line in text.lines() {
                let trimmed: &str = line.trim();
                let mut parts: SplitWhitespace<'_> = trimmed.split_whitespace();
                let Some(flags) = parts.next() else {
                    continue;
                };
                if flags.len() == 6
                    && (flags.starts_with('V') || flags.starts_with('A'))
                    && let Some(name) = parts.next()
                {
                    names.push(name.to_string());
                }
            }
            names
        })
        .as_slice()
}

/// Reports whether the host FFmpeg installation provides `encoder_name`.
///
/// # Arguments
/// - `&str` - FFmpeg encoder identifier.
///
/// # Returns
/// - `bool` - True when the encoder is available on this host.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
fn has_ffmpeg_encoder(encoder_name: &str) -> bool {
    available_ffmpeg_encoders()
        .iter()
        .any(|e: &String| e == encoder_name)
}

/// Non-desktop stub reporting no native FFmpeg encoders.
///
/// # Arguments
/// - `&str` - FFmpeg encoder identifier.
///
/// # Returns
/// - `bool` - Always false on non-desktop targets.
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
#[cfg(any(not(target_os = "linux"), target_env = "ohos"))]
fn has_ffmpeg_encoder(_encoder_name: &str) -> bool {
    false
}

/// Probes and caches whether a hardware FFmpeg encoder can actually encode a frame on this host GPU.
///
/// # Arguments
/// - `&str` - Hardware FFmpeg encoder identifier (e.g. `h264_nvenc`, `h264_vaapi`, `h264_videotoolbox`).
///
/// # Returns
/// - `bool` - True only when both compiled into FFmpeg and usable on the active host runtime.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
fn has_usable_hw_encoder(encoder_name: &str) -> bool {
    if !has_ffmpeg_encoder(encoder_name) {
        return false;
    }
    let cache: &Mutex<BTreeMap<String, bool>> =
        FFMPEG_USABLE_HW_CACHE.get_or_init(|| Mutex::new(BTreeMap::new()));
    {
        let guard: MutexGuard<'_, BTreeMap<String, bool>> = cache.lock().unwrap_or_else(
            |e: PoisonError<MutexGuard<'_, BTreeMap<String, bool>>>| e.into_inner(),
        );
        if let Some(&cached) = guard.get(encoder_name) {
            return cached;
        }
    }
    let usable: bool = Command::new(resolve_ffmpeg_bin())
        .args([
            FFMPEG_ARG_NOSTDIN,
            FFMPEG_ARG_HIDE_BANNER,
            FFMPEG_ARG_LOGLEVEL,
            FFMPEG_VAL_ERROR,
            FFMPEG_ARG_FMT,
            FFMPEG_VAL_LAVFI,
            FFMPEG_ARG_INPUT,
            FFMPEG_VAL_HW_PROBE_SRC,
            FFMPEG_ARG_VFRAMES,
            FFMPEG_VAL_ONE,
            FFMPEG_ARG_VCODEC,
            encoder_name,
            FFMPEG_ARG_FMT,
            FFMPEG_VAL_NULL,
            FFMPEG_VAL_DASH,
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s: ExitStatus| s.success())
        .unwrap_or(false);
    let mut guard: MutexGuard<'_, BTreeMap<String, bool>> = cache
        .lock()
        .unwrap_or_else(|e: PoisonError<MutexGuard<'_, BTreeMap<String, bool>>>| e.into_inner());
    guard.insert(encoder_name.to_string(), usable);
    usable
}

/// Non-desktop stub reporting no usable hardware FFmpeg encoders.
///
/// # Arguments
/// - `&str` - Hardware FFmpeg encoder identifier.
///
/// # Returns
/// - `bool` - Always false on non-desktop targets.
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
#[cfg(any(not(target_os = "linux"), target_env = "ohos"))]
fn has_usable_hw_encoder(_encoder_name: &str) -> bool {
    false
}

/// Resolves the concrete FFmpeg encoder name for `(codec, hw_accel, bit_depth)` with software fallback.
///
/// # Arguments
/// - `VideoCodec` - Target codec.
/// - `HwAccel` - Hardware acceleration preference.
/// - `ExportBitDepth` - Target bit depth.
///
/// # Returns
/// - `&'static str` - Resolved FFmpeg encoder identifier.
pub(crate) fn resolve_video_encoder_impl(
    codec: VideoCodec,
    hw_accel: HwAccel,
    bit_depth: ExportBitDepth,
) -> &'static str {
    let is_10bit: bool = bit_depth != ExportBitDepth::Bit8;
    let try_vt: bool = matches!(hw_accel, HwAccel::VideoToolbox)
        || (matches!(hw_accel, HwAccel::Auto) && cfg!(target_os = "macos"));
    let try_nvenc: bool = matches!(hw_accel, HwAccel::Nvenc | HwAccel::Auto);
    let try_vaapi: bool = matches!(hw_accel, HwAccel::Vaapi)
        || (matches!(hw_accel, HwAccel::Auto) && cfg!(target_os = "linux"));
    match codec {
        VideoCodec::H264 => {
            if !is_10bit && try_vt && has_usable_hw_encoder(FFMPEG_CODEC_H264_VT) {
                return FFMPEG_CODEC_H264_VT;
            }
            if !is_10bit && try_nvenc && has_usable_hw_encoder(FFMPEG_CODEC_H264_NVENC) {
                return FFMPEG_CODEC_H264_NVENC;
            }
            if !is_10bit && try_vaapi && has_usable_hw_encoder(FFMPEG_CODEC_H264_VAAPI) {
                return FFMPEG_CODEC_H264_VAAPI;
            }
            FFMPEG_CODEC_H264
        }
        VideoCodec::H265 => {
            if !is_10bit && try_vt && has_usable_hw_encoder(FFMPEG_CODEC_HEVC_VT) {
                return FFMPEG_CODEC_HEVC_VT;
            }
            if try_nvenc && has_usable_hw_encoder(FFMPEG_CODEC_HEVC_NVENC) {
                return FFMPEG_CODEC_HEVC_NVENC;
            }
            if try_vaapi && has_usable_hw_encoder(FFMPEG_CODEC_HEVC_VAAPI) {
                return FFMPEG_CODEC_HEVC_VAAPI;
            }
            FFMPEG_CODEC_H265
        }
        VideoCodec::ProRes => {
            if try_vt && has_usable_hw_encoder(FFMPEG_CODEC_PRORES_VT) {
                return FFMPEG_CODEC_PRORES_VT;
            }
            FFMPEG_CODEC_PRORES
        }
        VideoCodec::Av1 => {
            if try_nvenc && has_usable_hw_encoder(FFMPEG_CODEC_AV1_NVENC) {
                return FFMPEG_CODEC_AV1_NVENC;
            }
            if try_vaapi && has_usable_hw_encoder(FFMPEG_CODEC_AV1_VAAPI) {
                return FFMPEG_CODEC_AV1_VAAPI;
            }
            if has_ffmpeg_encoder(FFMPEG_CODEC_SVTAV1) {
                FFMPEG_CODEC_SVTAV1
            } else {
                FFMPEG_CODEC_AOMAV1
            }
        }
        VideoCodec::DnxHr => FFMPEG_CODEC_DNXHD,
        VideoCodec::Vp9 => FFMPEG_CODEC_VP9,
        VideoCodec::Gif => FFMPEG_CODEC_GIF,
        VideoCodec::PngSequence => EXT_PNG,
        VideoCodec::AudioWav => FFMPEG_ACODEC_PCM_S16LE,
        VideoCodec::AudioAac => FFMPEG_ACODEC_AAC,
        VideoCodec::AudioFlac => FFMPEG_ACODEC_FLAC,
    }
}

/// Opens a persistent desktop FFmpeg rawvideo pipe decoder.
///
/// # Arguments
/// - `&str` - Local video container path.
/// - `f64` - Initial seek position in seconds.
/// - `f64` - Target stream frame rate in fps.
/// - `Option<(u32, u32)>` - Optional `(width, height)` scaling dimensions.
///
/// # Returns
/// - `Result<StreamingDecoder, String>` - Ready persistent streaming decoder.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) fn streaming_decoder_open_impl(
    path: &str,
    start_sec: f64,
    fps: f64,
    target_dims: Option<(u32, u32)>,
) -> Result<StreamingDecoder, String> {
    if !Path::new(path).is_file() {
        return Err(ERR_FFMPEG_PROBE.to_string());
    }
    let (w, h): (u32, u32) = match target_dims {
        Some((tw, th)) if tw > 0 && th > 0 => (tw, th),
        _ => {
            let p: MediaProbe = probe_file_impl(path)?;
            (p.get_width(), p.get_height())
        }
    };
    let safe_fps: f64 = if fps.is_finite() && fps > 0.0 {
        fps
    } else {
        30.0
    };
    let safe_start: f64 = start_sec.max(0.0);
    let mut decoder: StreamingDecoder = StreamingDecoder {
        path: path.to_string(),
        width: w,
        height: h,
        fps: safe_fps,
        start_sec: safe_start,
        next_frame_idx: (safe_start * safe_fps).round() as i64,
        eof: false,
        spawn_count: 0,
        accounted_spawns: 0,
        pool_lease: None,
        raw_buf: vec![0u8; w as usize * h as usize * 4],
        last_frame: None,
        child: None,
        stdout: None,
    };
    streaming_decoder_reset_impl(&mut decoder, safe_start)?;
    Ok(decoder)
}

/// Non-desktop stub for opening a [`StreamingDecoder`].
///
/// # Arguments
/// - `&str` - Local path.
/// - `f64` - Start timestamp.
/// - `f64` - Frame rate.
/// - `Option<(u32, u32)>` - Target dimensions.
///
/// # Returns
/// - `Result<StreamingDecoder, String>` - Platform unsupported error.
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
#[cfg(any(not(target_os = "linux"), target_env = "ohos"))]
pub(crate) fn streaming_decoder_open_impl(
    _path: &str,
    _start_sec: f64,
    _fps: f64,
    _target_dims: Option<(u32, u32)>,
) -> Result<StreamingDecoder, String> {
    Err(ERR_VIDEO_PLATFORM.to_string())
}

/// Closes any open FFmpeg child process on desktop [`StreamingDecoder`].
///
/// # Arguments
/// - `&mut StreamingDecoder` - Decoder whose child process should be reaped.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) fn streaming_decoder_close_impl(decoder: &mut StreamingDecoder) {
    decoder.get_mut_stdout().take();
    if let Some(mut child) = decoder.get_mut_child().take() {
        let _: Result<(), Error> = child.kill();
        let _: Result<ExitStatus, Error> = child.wait();
    }
}

/// Non-desktop no-op close stub for [`StreamingDecoder`].
///
/// # Arguments
/// - `&mut StreamingDecoder` - Decoder instance.
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
#[cfg(any(not(target_os = "linux"), target_env = "ohos"))]
pub(crate) fn streaming_decoder_close_impl(_decoder: &mut StreamingDecoder) {}

/// Spawns or restarts the persistent FFmpeg rawvideo pipe at `start_sec`.
///
/// # Arguments
/// - `&mut StreamingDecoder` - Decoder instance to reset.
/// - `f64` - New stream start timestamp in seconds.
///
/// # Returns
/// - `Result<(), String>` - Success or spawn failure.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) fn streaming_decoder_reset_impl(
    decoder: &mut StreamingDecoder,
    start_sec: f64,
) -> Result<(), String> {
    streaming_decoder_close_impl(decoder);
    let safe_start: f64 = start_sec.max(0.0);
    let w: u32 = decoder.get_width();
    let h: u32 = decoder.get_height();
    let fps: f64 = decoder.get_fps();
    let path: String = decoder.get_path().clone();
    let mut args: Vec<String> = vec![
        FFMPEG_ARG_NOSTDIN.to_string(),
        FFMPEG_ARG_LOGLEVEL.to_string(),
        FFMPEG_VAL_ERROR.to_string(),
    ];
    if safe_start > 1.0e-6 {
        args.push(FFMPEG_ARG_SEEK.to_string());
        args.push(format!("{safe_start:.6}"));
    }
    let vf_arg: String = format!("fps={fps:.6},scale={w}:{h}:flags=fast_bilinear");
    args.extend([
        FFMPEG_ARG_INPUT.to_string(),
        path,
        FFMPEG_ARG_VF.to_string(),
        vf_arg,
        FFMPEG_ARG_FMT.to_string(),
        FFMPEG_VAL_RAWVIDEO.to_string(),
        FFMPEG_ARG_PIXFMT.to_string(),
        FFMPEG_VAL_RGBA.to_string(),
        FFMPEG_VAL_PIPE_OUT.to_string(),
    ]);
    let mut child: Child = Command::new(resolve_ffmpeg_bin())
        .args(&args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| ERR_FFMPEG_EXEC.to_string())?;
    let stdout: ChildStdout = child
        .stdout
        .take()
        .ok_or_else(|| ERR_FFMPEG_EXEC.to_string())?;
    let next_spawns: u64 = decoder.get_spawn_count() + 1;
    decoder
        .set_start_sec(safe_start)
        .set_next_frame_idx((safe_start * fps).round() as i64)
        .set_eof(false)
        .set_spawn_count(next_spawns)
        .set_stdout(Some(stdout))
        .set_child(Some(child));
    Ok(())
}

/// Non-desktop stub for resetting [`StreamingDecoder`].
///
/// # Arguments
/// - `&mut StreamingDecoder` - Decoder instance.
/// - `f64` - Start timestamp.
///
/// # Returns
/// - `Result<(), String>` - Platform unsupported error.
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
#[cfg(any(not(target_os = "linux"), target_env = "ohos"))]
pub(crate) fn streaming_decoder_reset_impl(
    _decoder: &mut StreamingDecoder,
    _start_sec: f64,
) -> Result<(), String> {
    Err(ERR_VIDEO_PLATFORM.to_string())
}

/// Reads exactly `buf.len()` bytes from the pipe handle, returning `Ok(false)` on clean EOF.
///
/// # Arguments
/// - `&mut ChildStdout` - FFmpeg stdout pipe handle.
/// - `&mut [u8]` - Reusable destination frame buffer.
///
/// # Returns
/// - `Result<bool, String>` - `Ok(true)` if a full frame was read, `Ok(false)` on EOF.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
fn read_exact_frame(reader: &mut ChildStdout, buf: &mut [u8]) -> Result<bool, String> {
    let mut filled: usize = 0;
    while filled < buf.len() {
        let n: usize = reader
            .read(&mut buf[filled..])
            .map_err(|_| ERR_FFMPEG_DECODE.to_string())?;
        if n == 0 {
            if filled == 0 {
                return Ok(false);
            }
            return Ok(false);
        }
        filled += n;
    }
    Ok(true)
}

/// Reads and converts the next sequential frame from an open desktop [`StreamingDecoder`].
///
/// # Arguments
/// - `&mut StreamingDecoder` - Open streaming decoder.
///
/// # Returns
/// - `Result<Option<Rgba32FImage>, String>` - Linear RGBA32F frame or `None` on EOF.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) fn streaming_decoder_next_impl(
    decoder: &mut StreamingDecoder,
) -> Result<Option<Rgba32FImage>, String> {
    if decoder.get_eof() {
        return Ok(None);
    }
    let w: u32 = decoder.get_width();
    let h: u32 = decoder.get_height();
    let frame_idx: i64 = decoder.get_next_frame_idx();
    let expected: usize = w as usize * h as usize * 4;
    if decoder.get_raw_buf().len() != expected {
        decoder.set_raw_buf(vec![0u8; expected]);
    }
    let mut reader_opt: Option<ChildStdout> = decoder.get_mut_stdout().take();
    let read_res: Result<bool, String> = match reader_opt.as_mut() {
        Some(reader) => read_exact_frame(reader, decoder.get_mut_raw_buf()),
        None => Ok(false),
    };
    decoder.set_stdout(reader_opt);
    match read_res? {
        false => {
            decoder.set_eof(true);
            Ok(None)
        }
        true => {
            let img: Rgba32FImage = rgba_u8_to_linear_image_impl(decoder.get_raw_buf(), w, h)?;
            decoder.set_next_frame_idx(frame_idx + 1);
            Ok(Some(img))
        }
    }
}

/// Non-desktop stub for reading next frame from [`StreamingDecoder`].
///
/// # Arguments
/// - `&mut StreamingDecoder` - Decoder instance.
///
/// # Returns
/// - `Result<Option<Rgba32FImage>, String>` - Platform unsupported error.
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
#[cfg(any(not(target_os = "linux"), target_env = "ohos"))]
pub(crate) fn streaming_decoder_next_impl(
    _decoder: &mut StreamingDecoder,
) -> Result<Option<Rgba32FImage>, String> {
    Err(ERR_VIDEO_PLATFORM.to_string())
}

/// Decodes the frame at `time_sec` from a persistent desktop pipe, skipping small forward gaps without spawning.
///
/// # Arguments
/// - `&mut StreamingDecoder` - Open streaming decoder.
/// - `f64` - Source timestamp in seconds.
///
/// # Returns
/// - `Result<Arc<Rgba32FImage>, String>` - Shared decoded linear RGBA32F frame.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) fn streaming_decoder_decode_at_impl(
    decoder: &mut StreamingDecoder,
    time_sec: f64,
) -> Result<Arc<Rgba32FImage>, String> {
    let fps: f64 = decoder.get_fps().max(1.0);
    let safe_t: f64 = time_sec.max(0.0);
    let target_idx: i64 = (safe_t * fps).round() as i64;
    if let Some((cached_idx, cached_img)) = decoder.get_mut_last_frame().as_ref()
        && *cached_idx == target_idx
    {
        return Ok(Arc::clone(cached_img));
    }
    let next_idx: i64 = decoder.get_next_frame_idx();
    let delta: i64 = target_idx - next_idx;
    if !decoder.get_eof() && (0..=STREAM_SKIP_THRESHOLD).contains(&delta) {
        if delta > 0 {
            let mut reader_opt: Option<ChildStdout> = decoder.get_mut_stdout().take();
            let mut skipped: i64 = 0;
            let mut hit_eof: bool = false;
            if let Some(reader) = reader_opt.as_mut() {
                let buf: &mut Vec<u8> = decoder.get_mut_raw_buf();
                for _ in 0..delta {
                    if read_exact_frame(reader, buf)? {
                        skipped += 1;
                    } else {
                        hit_eof = true;
                        break;
                    }
                }
            }
            decoder.set_stdout(reader_opt);
            decoder.set_next_frame_idx(next_idx + skipped);
            if hit_eof {
                decoder.set_eof(true);
            }
        }
        if let Some(frame) = streaming_decoder_next_impl(decoder)? {
            let arc: Arc<Rgba32FImage> = Arc::new(frame);
            decoder.set_last_frame(Some((target_idx, Arc::clone(&arc))));
            return Ok(arc);
        }
        if let Some((_, last)) = decoder.get_mut_last_frame().as_ref() {
            return Ok(Arc::clone(last));
        }
    }
    streaming_decoder_reset_impl(decoder, safe_t)?;
    if let Some(frame) = streaming_decoder_next_impl(decoder)? {
        let arc: Arc<Rgba32FImage> = Arc::new(frame);
        decoder.set_last_frame(Some((target_idx, Arc::clone(&arc))));
        return Ok(arc);
    }
    let fallback: Arc<Rgba32FImage> = Arc::new(decode_frame_impl(
        decoder.get_path(),
        safe_t,
        Some((decoder.get_width(), decoder.get_height())),
    )?);
    decoder.set_last_frame(Some((target_idx, Arc::clone(&fallback))));
    Ok(fallback)
}

/// Non-desktop stub for timestamped decode on [`StreamingDecoder`].
///
/// # Arguments
/// - `&mut StreamingDecoder` - Decoder instance.
/// - `f64` - Source timestamp.
///
/// # Returns
/// - `Result<Arc<Rgba32FImage>, String>` - Platform unsupported error.
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
#[cfg(any(not(target_os = "linux"), target_env = "ohos"))]
pub(crate) fn streaming_decoder_decode_at_impl(
    _decoder: &mut StreamingDecoder,
    _time_sec: f64,
) -> Result<Arc<Rgba32FImage>, String> {
    Err(ERR_VIDEO_PLATFORM.to_string())
}

/// Resolves `path` to a canonical filesystem key when available so path aliases share pooled decoders.
///
/// # Arguments
/// - `&str` - Source media path.
///
/// # Returns
/// - `String` - Canonicalized path string or original path fallback.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
fn canonicalize_media_path(path: &str) -> String {
    fs::canonicalize(path)
        .map(|p: PathBuf| p.to_string_lossy().into_owned())
        .unwrap_or_else(|_| path.to_string())
}

/// Locks [`DecoderPoolState`] recovering cleanly if poisoned.
///
/// # Arguments
/// - `&Mutex<DecoderPoolState>` - Pool synchronization mutex.
///
/// # Returns
/// - `MutexGuard<'_, DecoderPoolState>` - Active pool state guard.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
fn lock_decoder_pool(state: &Mutex<DecoderPoolState>) -> MutexGuard<'_, DecoderPoolState> {
    state
        .lock()
        .unwrap_or_else(|e: PoisonError<MutexGuard<'_, DecoderPoolState>>| e.into_inner())
}

/// Atomically updates `peak` to `max(peak, candidate)`.
///
/// # Arguments
/// - `&AtomicUsize` - Peak high-water atomic counter.
/// - `usize` - Observed concurrent count.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
fn update_peak_atomic(peak: &AtomicUsize, candidate: usize) {
    let mut cur: usize = peak.load(Ordering::Relaxed);
    while candidate > cur {
        match peak.compare_exchange_weak(cur, candidate, Ordering::Relaxed, Ordering::Relaxed) {
            Ok(_) => break,
            Err(actual) => cur = actual,
        }
    }
}

/// Credits any newly incurred FFmpeg spawns on `decoder` to `inner`.
///
/// # Arguments
/// - `&DecoderPoolInner` - Owning pool core.
/// - `&mut StreamingDecoder` - Decoder whose spawn counter should be synced.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
fn sync_decoder_spawns(inner: &DecoderPoolInner, decoder: &mut StreamingDecoder) {
    let sc: u64 = decoder.get_spawn_count();
    let acc: u64 = decoder.get_accounted_spawns();
    if sc > acc {
        let _: u64 = inner.spawns.fetch_add(sc - acc, Ordering::Relaxed);
        decoder.set_accounted_spawns(sc);
    }
}

/// Releases one active lease permit owned by `owner` and wakes one blocked thread if present.
///
/// # Arguments
/// - `&DecoderPoolInner` - Owning pool core.
/// - `ThreadId` - Thread identifier that acquired the lease.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
fn release_pool_permit(inner: &DecoderPoolInner, owner: ThreadId) {
    let mut guard: MutexGuard<'_, DecoderPoolState> = lock_decoder_pool(&inner.state);
    let _: usize = inner.active_leases.fetch_sub(1, Ordering::AcqRel);
    if let Some(cnt) = guard.owner_counts.get_mut(&owner) {
        if *cnt <= 1 {
            guard.owner_counts.remove(&owner);
        } else {
            *cnt -= 1;
        }
    }
    inner.available.notify_one();
}

/// Pops the globally oldest idle decoder (lowest `idle_seq`) from `state`.
///
/// # Arguments
/// - `&mut DecoderPoolState` - Locked pool state.
///
/// # Returns
/// - `Option<StreamingDecoder>` - Oldest evicted decoder to drop outside the mutex.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
fn pop_oldest_idle_decoder(state: &mut DecoderPoolState) -> Option<StreamingDecoder> {
    let mut oldest: Option<((String, u32, u32), usize, u64)> = None;
    for (key, bucket) in &state.idle {
        for (idx, entry) in bucket.iter().enumerate() {
            let better: bool = match &oldest {
                Some((_, _, best_seq)) => entry.idle_seq < *best_seq,
                None => true,
            };
            if better {
                oldest = Some((key.clone(), idx, entry.idle_seq));
            }
        }
    }
    let (victim_key, victim_idx, _): ((String, u32, u32), usize, u64) = oldest?;
    let mut remove_bucket: bool = false;
    let decoder: Option<StreamingDecoder> = if let Some(bucket) = state.idle.get_mut(&victim_key) {
        let entry: IdleDecoderEntry = bucket.swap_remove(victim_idx);
        remove_bucket = bucket.is_empty();
        Some(entry.decoder)
    } else {
        None
    };
    if remove_bucket {
        state.idle.remove(&victim_key);
    }
    decoder
}

/// Selects the best reusable idle decoder inside `bucket` for `(safe_fps, target_idx)`.
///
/// # Arguments
/// - `&mut [IdleDecoderEntry]` - Idle decoders sharing the same `(canonical_path, width, height)`.
/// - `f64` - Requested stream frame rate.
/// - `i64` - Target discrete frame index.
///
/// # Returns
/// - `Option<usize>` - Index into `bucket` of the best warm decoder to reuse.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
fn select_best_idle_index(
    bucket: &mut [IdleDecoderEntry],
    safe_fps: f64,
    target_idx: i64,
) -> Option<usize> {
    let mut best_pos: Option<usize> = None;
    let mut best_rank: (u8, i64, u64) = (u8::MAX, i64::MAX, u64::MAX);
    for (idx, entry) in bucket.iter_mut().enumerate() {
        if (entry.decoder.get_fps() - safe_fps).abs() > 1.0e-3 {
            continue;
        }
        let rank: (u8, i64, u64) = if let Some((last_idx, _)) =
            entry.decoder.get_mut_last_frame().as_ref()
            && *last_idx == target_idx
        {
            (0, 0, u64::MAX - entry.idle_seq)
        } else {
            let delta: i64 = target_idx - entry.decoder.get_next_frame_idx();
            if !entry.decoder.get_eof() && (0..=STREAM_SKIP_THRESHOLD).contains(&delta) {
                (1, delta, u64::MAX - entry.idle_seq)
            } else {
                (2, delta.abs(), u64::MAX - entry.idle_seq)
            }
        };
        if rank < best_rank {
            best_rank = rank;
            best_pos = Some(idx);
        }
    }
    best_pos
}

/// Releases any pool lease permit held by `decoder` during [`Drop`] so abandoned decoders never leak permits or block waiters.
///
/// # Arguments
/// - `&mut StreamingDecoder` - Decoder being dropped.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) fn streaming_decoder_release_lease_on_drop(decoder: &mut StreamingDecoder) {
    if let Some(token) = decoder.get_mut_pool_lease().take() {
        sync_decoder_spawns(&token.inner, decoder);
        release_pool_permit(&token.inner, token.owner);
    }
}

/// Non-desktop no-op lease cleanup stub during [`StreamingDecoder`] drop.
///
/// # Arguments
/// - `&mut StreamingDecoder` - Decoder being dropped.
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
#[cfg(any(not(target_os = "linux"), target_env = "ohos"))]
pub(crate) fn streaming_decoder_release_lease_on_drop(_decoder: &mut StreamingDecoder) {}

/// Constructs a new thread-safe [`StreamingDecoderPool`] bounded to `max_decoders` (`>= 1`).
///
/// # Arguments
/// - `usize` - Maximum warm/concurrent pooled decoders (`>= 1`).
///
/// # Returns
/// - `StreamingDecoderPool` - Empty thread-safe decoder pool.
pub(crate) fn streaming_pool_new_impl(max_decoders: usize) -> StreamingDecoderPool {
    let cap: usize = max_decoders.max(1);
    #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
    #[cfg(not(target_env = "ohos"))]
    let inner: DecoderPoolInner = DecoderPoolInner {
        max_decoders: cap,
        spawns: AtomicU64::new(0),
        reuses: AtomicU64::new(0),
        evictions: AtomicU64::new(0),
        active_leases: AtomicUsize::new(0),
        peak_active_leases: AtomicUsize::new(0),
        idle_count: AtomicUsize::new(0),
        state: Mutex::new(DecoderPoolState::default()),
        available: Condvar::new(),
    };
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    #[cfg(any(not(target_os = "linux"), target_env = "ohos"))]
    let inner: DecoderPoolInner = DecoderPoolInner {
        max_decoders: cap,
        spawns: AtomicU64::new(0),
        reuses: AtomicU64::new(0),
        evictions: AtomicU64::new(0),
        active_leases: AtomicUsize::new(0),
        peak_active_leases: AtomicUsize::new(0),
        idle_count: AtomicUsize::new(0),
    };
    StreamingDecoderPool {
        inner: Arc::new(inner),
    }
}

/// Leases a warm reusable [`StreamingDecoder`] or opens a new pipe outside the pool lock on desktop targets.
///
/// # Arguments
/// - `&StreamingDecoderPool` - Target thread-safe pool.
/// - `&str` - Source media file path.
/// - `u32` - Target width in pixels.
/// - `u32` - Target height in pixels.
/// - `f64` - Target stream frame rate in fps.
/// - `f64` - Target decode timestamp in seconds.
///
/// # Returns
/// - `Result<StreamingDecoder, String>` - Checked-out decoder ready for lock-free reads.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) fn streaming_pool_lease_impl(
    pool: &StreamingDecoderPool,
    path: &str,
    width: u32,
    height: u32,
    fps: f64,
    start_sec: f64,
) -> Result<StreamingDecoder, String> {
    let inner: &Arc<DecoderPoolInner> = &pool.inner;
    let canon: String = canonicalize_media_path(path);
    let (resolved_w, resolved_h): (u32, u32) = if width > 0 && height > 0 {
        (width, height)
    } else {
        let cached_dims: Option<(u32, u32)> = {
            let guard: MutexGuard<'_, DecoderPoolState> = lock_decoder_pool(&inner.state);
            guard.native_dims.get(&canon).copied()
        };
        if let Some(dims) = cached_dims {
            dims
        } else {
            if !Path::new(&canon).is_file() {
                return Err(ERR_FFMPEG_PROBE.to_string());
            }
            let probe: MediaProbe = probe_file_impl(&canon)?;
            let dims: (u32, u32) = (probe.get_width(), probe.get_height());
            if dims.0 == 0 || dims.1 == 0 {
                return Err(ERR_FFMPEG_PROBE.to_string());
            }
            let mut guard: MutexGuard<'_, DecoderPoolState> = lock_decoder_pool(&inner.state);
            guard.native_dims.insert(canon.clone(), dims);
            dims
        }
    };
    let safe_fps: f64 = if fps.is_finite() && fps > 0.0 {
        fps
    } else {
        30.0
    };
    let safe_start: f64 = if start_sec.is_finite() {
        start_sec.max(0.0)
    } else {
        0.0
    };
    let target_idx: i64 = (safe_start * safe_fps).round() as i64;
    let key: (String, u32, u32) = (canon.clone(), resolved_w, resolved_h);
    let caller: ThreadId = thread::current().id();
    let mut evicted_outside: Vec<StreamingDecoder> = Vec::new();
    let (reused_opt, generation): (Option<StreamingDecoder>, u64) = {
        let mut guard: MutexGuard<'_, DecoderPoolState> = lock_decoder_pool(&inner.state);
        while inner.active_leases.load(Ordering::Acquire) >= inner.max_decoders
            && guard.owner_counts.get(&caller).copied().unwrap_or(0) == 0
        {
            guard = inner
                .available
                .wait(guard)
                .unwrap_or_else(|e: PoisonError<MutexGuard<'_, DecoderPoolState>>| e.into_inner());
        }
        let prev_active: usize = inner.active_leases.fetch_add(1, Ordering::AcqRel);
        update_peak_atomic(&inner.peak_active_leases, prev_active + 1);
        *guard.owner_counts.entry(caller).or_insert(0) += 1;
        let pool_gen: u64 = guard.generation;
        let mut reused: Option<StreamingDecoder> = None;
        let mut remove_empty_bucket: bool = false;
        if let Some(bucket) = guard.idle.get_mut(&key)
            && let Some(best_idx) = select_best_idle_index(bucket, safe_fps, target_idx)
        {
            let entry: IdleDecoderEntry = bucket.swap_remove(best_idx);
            remove_empty_bucket = bucket.is_empty();
            reused = Some(entry.decoder);
        }
        if remove_empty_bucket {
            guard.idle.remove(&key);
        }
        if reused.is_some() {
            let _: usize = inner.idle_count.fetch_sub(1, Ordering::AcqRel);
            let _: u64 = inner.reuses.fetch_add(1, Ordering::Relaxed);
        } else {
            while inner.idle_count.load(Ordering::Acquire) > 0
                && inner.active_leases.load(Ordering::Acquire)
                    + inner.idle_count.load(Ordering::Acquire)
                    > inner.max_decoders
            {
                if let Some(old) = pop_oldest_idle_decoder(&mut guard) {
                    let _: usize = inner.idle_count.fetch_sub(1, Ordering::AcqRel);
                    let _: u64 = inner.evictions.fetch_add(1, Ordering::Relaxed);
                    evicted_outside.push(old);
                } else {
                    break;
                }
            }
        }
        (reused, pool_gen)
    };
    drop(evicted_outside);
    if let Some(mut decoder) = reused_opt {
        decoder.set_pool_lease(Some(DecoderLeaseToken {
            inner: Arc::clone(inner),
            owner: caller,
            generation,
        }));
        return Ok(decoder);
    }
    match StreamingDecoder::open(&canon, safe_start, safe_fps, Some((resolved_w, resolved_h))) {
        Ok(mut decoder) => {
            sync_decoder_spawns(inner, &mut decoder);
            decoder.set_pool_lease(Some(DecoderLeaseToken {
                inner: Arc::clone(inner),
                owner: caller,
                generation,
            }));
            Ok(decoder)
        }
        Err(err) => {
            release_pool_permit(inner, caller);
            Err(err)
        }
    }
}

/// Non-desktop stub for leasing from [`StreamingDecoderPool`].
///
/// # Arguments
/// - `&StreamingDecoderPool` - Target pool.
/// - `&str` - Source path.
/// - `u32` - Width.
/// - `u32` - Height.
/// - `f64` - Frame rate.
/// - `f64` - Timestamp.
///
/// # Returns
/// - `Result<StreamingDecoder, String>` - Platform unsupported error.
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
#[cfg(any(not(target_os = "linux"), target_env = "ohos"))]
pub(crate) fn streaming_pool_lease_impl(
    _pool: &StreamingDecoderPool,
    _path: &str,
    _width: u32,
    _height: u32,
    _fps: f64,
    _start_sec: f64,
) -> Result<StreamingDecoder, String> {
    Err(ERR_VIDEO_PLATFORM.to_string())
}

/// Returns a [`StreamingDecoder`] to the desktop pool, enforcing `max_decoders` and closing evicted children outside the lock.
///
/// # Arguments
/// - `&StreamingDecoderPool` - Target pool.
/// - `StreamingDecoder` - Warm decoder to return.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) fn streaming_pool_release_impl(
    pool: &StreamingDecoderPool,
    mut decoder: StreamingDecoder,
) {
    let inner: &Arc<DecoderPoolInner> = &pool.inner;
    let lease_opt: Option<DecoderLeaseToken> = decoder.get_mut_pool_lease().take();
    let same_pool_token: Option<DecoderLeaseToken> = match lease_opt {
        Some(token) if Arc::ptr_eq(&token.inner, inner) => {
            sync_decoder_spawns(inner, &mut decoder);
            Some(token)
        }
        Some(foreign_token) => {
            sync_decoder_spawns(&foreign_token.inner, &mut decoder);
            release_pool_permit(&foreign_token.inner, foreign_token.owner);
            None
        }
        None => None,
    };
    let key: (String, u32, u32) = (
        canonicalize_media_path(decoder.get_path()),
        decoder.get_width(),
        decoder.get_height(),
    );
    let mut dropped_outside: Vec<StreamingDecoder> = Vec::new();
    {
        let mut guard: MutexGuard<'_, DecoderPoolState> = lock_decoder_pool(&inner.state);
        let mut stale_gen: bool = false;
        if let Some(token) = same_pool_token {
            let _: usize = inner.active_leases.fetch_sub(1, Ordering::AcqRel);
            if let Some(cnt) = guard.owner_counts.get_mut(&token.owner) {
                if *cnt <= 1 {
                    guard.owner_counts.remove(&token.owner);
                } else {
                    *cnt -= 1;
                }
            }
            stale_gen = token.generation != guard.generation;
        }
        let current_active: usize = inner.active_leases.load(Ordering::Acquire);
        if stale_gen || decoder.get_eof() || current_active >= inner.max_decoders {
            dropped_outside.push(decoder);
            while inner.idle_count.load(Ordering::Acquire) > 0
                && current_active + inner.idle_count.load(Ordering::Acquire) > inner.max_decoders
            {
                if let Some(old) = pop_oldest_idle_decoder(&mut guard) {
                    let _: usize = inner.idle_count.fetch_sub(1, Ordering::AcqRel);
                    let _: u64 = inner.evictions.fetch_add(1, Ordering::Relaxed);
                    dropped_outside.push(old);
                } else {
                    break;
                }
            }
        } else {
            let max_idle_before_push: usize = inner.max_decoders.saturating_sub(current_active + 1);
            while inner.idle_count.load(Ordering::Acquire) > max_idle_before_push {
                if let Some(old) = pop_oldest_idle_decoder(&mut guard) {
                    let _: usize = inner.idle_count.fetch_sub(1, Ordering::AcqRel);
                    let _: u64 = inner.evictions.fetch_add(1, Ordering::Relaxed);
                    dropped_outside.push(old);
                } else {
                    break;
                }
            }
            guard.next_idle_seq = guard.next_idle_seq.wrapping_add(1);
            let seq: u64 = guard.next_idle_seq;
            guard.idle.entry(key).or_default().push(IdleDecoderEntry {
                decoder,
                idle_seq: seq,
                returned_at: Instant::now(),
            });
            let _: usize = inner.idle_count.fetch_add(1, Ordering::AcqRel);
        }
        inner.available.notify_one();
    }
    drop(dropped_outside);
}

/// Non-desktop stub for returning a [`StreamingDecoder`] to the pool.
///
/// # Arguments
/// - `&StreamingDecoderPool` - Target pool.
/// - `StreamingDecoder` - Decoder to drop.
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
#[cfg(any(not(target_os = "linux"), target_env = "ohos"))]
pub(crate) fn streaming_pool_release_impl(
    _pool: &StreamingDecoderPool,
    _decoder: StreamingDecoder,
) {
}

/// Decodes one frame lock-free through [`StreamingDecoderPool`] using lease -> decode -> return.
///
/// # Arguments
/// - `&StreamingDecoderPool` - Shared thread-safe decoder pool.
/// - `&str` - Source media file path.
/// - `f64` - Source timestamp in seconds.
/// - `f64` - Target stream frame rate in fps.
/// - `u32` - Target width in pixels.
/// - `u32` - Target height in pixels.
///
/// # Returns
/// - `Result<Arc<Rgba32FImage>, String>` - Shared decoded linear RGBA32F frame.
pub(crate) fn streaming_pool_decode_frame_impl(
    pool: &StreamingDecoderPool,
    path: &str,
    time_sec: f64,
    fps: f64,
    width: u32,
    height: u32,
) -> Result<Arc<Rgba32FImage>, String> {
    let mut decoder: StreamingDecoder =
        streaming_pool_lease_impl(pool, path, width, height, fps, time_sec)?;
    let frame_res: Result<Arc<Rgba32FImage>, String> = decoder.decode_at_arc(time_sec);
    if frame_res.is_ok() {
        streaming_pool_release_impl(pool, decoder);
    }
    frame_res
}

/// Evicts oldest idle decoders until at most `max_idle_keep` remain in the desktop pool.
///
/// # Arguments
/// - `&StreamingDecoderPool` - Target pool.
/// - `usize` - Maximum idle decoders to retain.
///
/// # Returns
/// - `usize` - Number of idle decoders evicted and closed.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) fn streaming_pool_evict_idle_impl(
    pool: &StreamingDecoderPool,
    max_idle_keep: usize,
) -> usize {
    let inner: &Arc<DecoderPoolInner> = &pool.inner;
    let mut evicted: Vec<StreamingDecoder> = Vec::new();
    {
        let mut guard: MutexGuard<'_, DecoderPoolState> = lock_decoder_pool(&inner.state);
        while inner.idle_count.load(Ordering::Acquire) > max_idle_keep {
            if let Some(old) = pop_oldest_idle_decoder(&mut guard) {
                let _: usize = inner.idle_count.fetch_sub(1, Ordering::AcqRel);
                let _: u64 = inner.evictions.fetch_add(1, Ordering::Relaxed);
                evicted.push(old);
            } else {
                break;
            }
        }
    }
    let count: usize = evicted.len();
    drop(evicted);
    count
}

/// Non-desktop stub for evicting idle decoders.
///
/// # Arguments
/// - `&StreamingDecoderPool` - Target pool.
/// - `usize` - Maximum idle decoders to keep.
///
/// # Returns
/// - `usize` - Always zero on non-desktop targets.
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
#[cfg(any(not(target_os = "linux"), target_env = "ohos"))]
pub(crate) fn streaming_pool_evict_idle_impl(
    _pool: &StreamingDecoderPool,
    _max_idle_keep: usize,
) -> usize {
    0
}

/// Evicts desktop idle decoders that have remained unused for at least `max_age_ms` milliseconds.
///
/// # Arguments
/// - `&StreamingDecoderPool` - Target pool.
/// - `u64` - Minimum idle age in milliseconds for eviction.
///
/// # Returns
/// - `usize` - Number of idle decoders evicted and closed.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) fn streaming_pool_evict_older_than_impl(
    pool: &StreamingDecoderPool,
    max_age_ms: u64,
) -> usize {
    let inner: &Arc<DecoderPoolInner> = &pool.inner;
    let threshold: u128 = u128::from(max_age_ms);
    let mut evicted: Vec<StreamingDecoder> = Vec::new();
    {
        let mut guard: MutexGuard<'_, DecoderPoolState> = lock_decoder_pool(&inner.state);
        let keys: Vec<(String, u32, u32)> = guard.idle.keys().cloned().collect();
        for key in keys {
            let mut empty_after: bool = false;
            if let Some(bucket) = guard.idle.get_mut(&key) {
                let mut i: usize = 0;
                while i < bucket.len() {
                    if bucket[i].returned_at.elapsed().as_millis() >= threshold {
                        let entry: IdleDecoderEntry = bucket.swap_remove(i);
                        evicted.push(entry.decoder);
                    } else {
                        i += 1;
                    }
                }
                empty_after = bucket.is_empty();
            }
            if empty_after {
                guard.idle.remove(&key);
            }
        }
        let count: usize = evicted.len();
        if count > 0 {
            let _: usize = inner.idle_count.fetch_sub(count, Ordering::AcqRel);
            let _: u64 = inner.evictions.fetch_add(count as u64, Ordering::Relaxed);
        }
    }
    let count: usize = evicted.len();
    drop(evicted);
    count
}

/// Non-desktop stub for age-based idle decoder eviction.
///
/// # Arguments
/// - `&StreamingDecoderPool` - Target pool.
/// - `u64` - Idle age threshold in milliseconds.
///
/// # Returns
/// - `usize` - Always zero on non-desktop targets.
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
#[cfg(any(not(target_os = "linux"), target_env = "ohos"))]
pub(crate) fn streaming_pool_evict_older_than_impl(
    _pool: &StreamingDecoderPool,
    _max_age_ms: u64,
) -> usize {
    0
}

/// Closes and drops every idle decoder in the desktop pool outside the lock and advances the retirement generation.
///
/// # Arguments
/// - `&StreamingDecoderPool` - Target pool.
///
/// # Returns
/// - `usize` - Number of idle decoders closed.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) fn streaming_pool_close_all_impl(pool: &StreamingDecoderPool) -> usize {
    let inner: &Arc<DecoderPoolInner> = &pool.inner;
    let mut closed: Vec<StreamingDecoder> = Vec::new();
    {
        let mut guard: MutexGuard<'_, DecoderPoolState> = lock_decoder_pool(&inner.state);
        guard.generation = guard.generation.wrapping_add(1);
        guard.native_dims.clear();
        for (_, mut bucket) in guard.idle.drain() {
            for entry in bucket.drain(..) {
                closed.push(entry.decoder);
            }
        }
        let count: usize = closed.len();
        if count > 0 {
            let _: usize = inner.idle_count.fetch_sub(count, Ordering::AcqRel);
        }
    }
    let count: usize = closed.len();
    drop(closed);
    count
}

/// Non-desktop stub for closing all idle decoders.
///
/// # Arguments
/// - `&StreamingDecoderPool` - Target pool.
///
/// # Returns
/// - `usize` - Always zero on non-desktop targets.
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
#[cfg(any(not(target_os = "linux"), target_env = "ohos"))]
pub(crate) fn streaming_pool_close_all_impl(_pool: &StreamingDecoderPool) -> usize {
    0
}

/// Builds the FFmpeg audio filter graph string for a timeline window without executing FFmpeg.
///
/// # Arguments
/// - `&TimelineProject` - Timeline project containing video and audio tracks.
/// - `f64` - Export start timestamp in seconds.
/// - `f64` - Export end timestamp in seconds.
///
/// # Returns
/// - `String` - Complete `-filter_complex` string, or empty string if no audible clips overlap.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) fn audio_filter_graph_impl(project: &TimelineProject, start: f64, end: f64) -> String {
    let items: Vec<AudioMixItem> = collect_audio_mix_items(project, start, end);
    if items.is_empty() {
        return String::new();
    }
    build_audio_filter_complex(&items, (end - start).max(0.01), 1)
}

/// Probes a video container via desktop `ffmpeg -i` diagnostics.
///
/// # Arguments
/// - `&str` - Local file path.
///
/// # Returns
/// - `Result<MediaProbe, String>` - Probed video metadata.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) fn probe_file_impl(path: &str) -> Result<MediaProbe, String> {
    let out: Output = Command::new(resolve_ffmpeg_bin())
        .args([FFMPEG_ARG_NOSTDIN, FFMPEG_ARG_INPUT, path])
        .output()
        .map_err(|_| ERR_FFMPEG_EXEC.to_string())?;
    let stderr: String = String::from_utf8_lossy(&out.stderr).into_owned();
    let mut probe: MediaProbe = MediaProbe::default();
    for line in stderr.lines() {
        let trimmed: &str = line.trim();
        if let Some(pos) = trimmed.find(FFMPEG_TOKEN_DURATION) {
            let after: &str = trimmed[pos + FFMPEG_TOKEN_DURATION.len()..].trim();
            let token: &str = after.split(',').next().unwrap_or("").trim();
            if token != FFMPEG_TOKEN_NA {
                probe.duration_sec = parse_hms(token);
            }
        }
        if trimmed.contains(FFMPEG_TOKEN_VIDEO) {
            if let Some((w, h)) = parse_dimensions(trimmed) {
                probe.set_width(w).set_height(h);
            }
            if let Some(fps) = parse_fps(trimmed) {
                probe.fps = Some(fps);
            }
        }
        if trimmed.contains(FFMPEG_TOKEN_AUDIO) {
            probe.set_has_audio(true);
        }
    }
    if !probe.get_has_audio() && (probe.get_width() == 0 || probe.get_height() == 0) {
        return Err(ERR_FFMPEG_PROBE.to_string());
    }
    Ok(probe)
}

/// Fallback probe stub on non-desktop targets.
///
/// # Arguments
/// - `&str` - Local file path.
///
/// # Returns
/// - `Result<MediaProbe, String>` - Platform unsupported error.
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
#[cfg(any(not(target_os = "linux"), target_env = "ohos"))]
pub(crate) fn probe_file_impl(_path: &str) -> Result<MediaProbe, String> {
    Err(ERR_VIDEO_PLATFORM.to_string())
}

/// Decodes a single linear RGBA32F frame via desktop FFmpeg raw RGBA pipe + `OnceLock` LUT conversion.
///
/// # Arguments
/// - `&str` - Local video file path.
/// - `f64` - Source timestamp in seconds.
/// - `Option<(u32, u32)>` - Optional target dimensions.
///
/// # Returns
/// - `Result<Rgba32FImage, String>` - Decoded linear RGBA32F frame.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) fn decode_frame_impl(
    path: &str,
    time_sec: f64,
    target_dims: Option<(u32, u32)>,
) -> Result<Rgba32FImage, String> {
    let (w, h): (u32, u32) = match target_dims {
        Some((tw, th)) if tw > 0 && th > 0 => (tw, th),
        _ => {
            let p: MediaProbe = probe_file_impl(path)?;
            (p.get_width(), p.get_height())
        }
    };
    let seek: String = format!("{:.6}", time_sec.max(0.0));
    let scale_filter: String = format!("scale={w}:{h}");
    let out: Output = Command::new(resolve_ffmpeg_bin())
        .args([
            FFMPEG_ARG_NOSTDIN,
            FFMPEG_ARG_LOGLEVEL,
            FFMPEG_VAL_ERROR,
            FFMPEG_ARG_SEEK,
            &seek,
            FFMPEG_ARG_INPUT,
            path,
            FFMPEG_ARG_VFRAMES,
            "1",
            FFMPEG_ARG_VF,
            &scale_filter,
            FFMPEG_ARG_FMT,
            FFMPEG_VAL_RAWVIDEO,
            FFMPEG_ARG_PIXFMT,
            FFMPEG_VAL_RGBA,
            FFMPEG_VAL_PIPE_OUT,
        ])
        .output()
        .map_err(|_| ERR_FFMPEG_EXEC.to_string())?;
    let expected: usize = w as usize * h as usize * 4;
    if !out.status.success() || out.stdout.len() != expected {
        return Err(ERR_FFMPEG_DECODE.to_string());
    }
    rgba_u8_to_linear_image_impl(&out.stdout, w, h)
}

/// Fallback frame decode stub on non-desktop targets.
///
/// # Arguments
/// - `&str` - Local path.
/// - `f64` - Source time.
/// - `Option<(u32, u32)>` - Target dimensions.
///
/// # Returns
/// - `Result<Rgba32FImage, String>` - Platform unsupported error.
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
#[cfg(any(not(target_os = "linux"), target_env = "ohos"))]
pub(crate) fn decode_frame_impl(
    _path: &str,
    _time_sec: f64,
    _target_dims: Option<(u32, u32)>,
) -> Result<Rgba32FImage, String> {
    Err(ERR_VIDEO_PLATFORM.to_string())
}

/// Collects all audible clip segments from video and audio tracks overlapping `[start, end)`.
///
/// # Arguments
/// - `&TimelineProject` - Timeline project containing video and audio tracks.
/// - `f64` - Export window start in seconds.
/// - `f64` - Export window end in seconds.
///
/// # Returns
/// - `Vec<AudioMixItem>` - Resolved audible segments ready for FFmpeg mixing.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
fn collect_audio_mix_items(proj: &TimelineProject, start: f64, end: f64) -> Vec<AudioMixItem> {
    let mut probed: BTreeMap<String, bool> = BTreeMap::new();
    let mut items: Vec<AudioMixItem> = Vec::new();
    for track in proj.get_video_tracks() {
        if !track.get_visible() || track.get_adjustment_track() {
            continue;
        }
        for clip in track.get_clips() {
            let vol_track: Option<KeyframeTrack> = clip
                .get_keyframes()
                .get(&AnimParam::Volume)
                .filter(|k: &&KeyframeTrack| !k.is_empty())
                .cloned();
            if clip.get_muted()
                || (clip.get_volume() <= 0.0 && vol_track.is_none())
                || clip.freeze_frame_sec().is_some()
            {
                continue;
            }
            let ClipKind::VideoFile { path } = clip.get_kind() else {
                continue;
            };
            let ov_start: f64 = clip.get_timeline_start_sec().max(start);
            let ov_end: f64 = clip.timeline_end_sec().min(end);
            if ov_end - ov_start < 0.01 {
                continue;
            }
            let has_audio: bool = *probed.entry(path.clone()).or_insert_with(|| {
                probe_file_impl(path).is_ok_and(|p: MediaProbe| p.get_has_audio())
            });
            if !has_audio {
                continue;
            }
            let spd: f64 = clip.get_speed().clamp(0.1, 16.0);
            let (src_in, src_out): (f64, f64) = if clip.get_reversed() {
                let hi: f64 = (clip.get_source_out_sec()
                    - (ov_start - clip.get_timeline_start_sec()) * spd)
                    .clamp(clip.get_source_in_sec(), clip.get_source_out_sec());
                let lo: f64 = (clip.get_source_out_sec()
                    - (ov_end - clip.get_timeline_start_sec()) * spd)
                    .clamp(clip.get_source_in_sec(), clip.get_source_out_sec());
                (lo, hi)
            } else {
                let lo: f64 =
                    clip.get_source_in_sec() + (ov_start - clip.get_timeline_start_sec()) * spd;
                let hi: f64 =
                    clip.get_source_in_sec() + (ov_end - clip.get_timeline_start_sec()) * spd;
                (lo, hi)
            };
            if src_out - src_in < 0.01 {
                continue;
            }
            items.push(AudioMixItem {
                path: path.clone(),
                track_id: None,
                source_in_sec: src_in.max(0.0),
                source_out_sec: src_out.max(src_in + 0.01),
                delay_ms: ((ov_start - start).max(0.0) * 1000.0).round() as u64,
                speed: spd,
                gain: clip.get_volume(),
                pan: 0.0,
                reversed: clip.get_reversed(),
                fade_in_sec: clip.get_fade_in_sec().max(0.0),
                fade_out_sec: clip.get_fade_out_sec().max(0.0),
                clip_effects: AudioEffects::default(),
                track_effects: AudioEffects::default(),
                volume_track: vol_track,
                track_gain: 1.0,
                overlap_start_sec: ov_start,
            });
        }
    }
    let any_solo: bool = proj
        .get_audio_tracks()
        .iter()
        .any(|t: &AudioTrack| t.get_solo());
    for atrack in proj.get_audio_tracks() {
        if atrack.get_muted() || (any_solo && !atrack.get_solo()) || atrack.get_gain() <= 0.0 {
            continue;
        }
        for aclip in atrack.get_clips() {
            let vol_track: Option<KeyframeTrack> = aclip
                .get_keyframes()
                .get(&AnimParam::Volume)
                .filter(|k: &&KeyframeTrack| !k.is_empty())
                .cloned();
            let eff_gain: f32 = aclip.get_gain() * atrack.get_gain();
            if aclip.get_muted() || (eff_gain <= 0.0 && vol_track.is_none()) {
                continue;
            }
            let a_start: f64 = aclip.get_timeline_start_sec();
            let a_dur: f64 = aclip.timeline_duration_sec();
            let ov_start: f64 = a_start.max(start);
            let ov_end: f64 = (a_start + a_dur).min(end);
            if ov_end - ov_start < 0.01 {
                continue;
            }
            let path: &String = aclip.get_source_path();
            let has_audio: bool = *probed.entry(path.clone()).or_insert_with(|| {
                probe_file_impl(path).is_ok_and(|p: MediaProbe| p.get_has_audio())
            });
            if !has_audio {
                continue;
            }
            let src_in: f64 = aclip.get_source_in_sec() + (ov_start - a_start);
            let src_out: f64 = aclip.get_source_in_sec() + (ov_end - a_start);
            let eff_pan: f32 =
                (atrack.get_pan() + aclip.effective_pan_at(ov_start)).clamp(-1.0, 1.0);
            items.push(AudioMixItem {
                path: path.clone(),
                track_id: Some(atrack.get_id()),
                source_in_sec: src_in.max(0.0),
                source_out_sec: src_out.max(src_in + 0.01),
                delay_ms: ((ov_start - start).max(0.0) * 1000.0).round() as u64,
                speed: 1.0,
                gain: eff_gain,
                pan: eff_pan,
                reversed: false,
                fade_in_sec: aclip.get_fade_in_sec().max(0.0),
                fade_out_sec: aclip.get_fade_out_sec().max(0.0),
                clip_effects: aclip.get_effects(),
                track_effects: atrack.get_effects(),
                volume_track: vol_track,
                track_gain: atrack.get_gain(),
                overlap_start_sec: ov_start,
            });
        }
    }
    items
}

/// Builds a piecewise-linear FFmpeg `volume` filter clause for a keyframed volume track.
///
/// # Arguments
/// - `&KeyframeTrack` - Volume keyframe track on timeline coordinates.
/// - `f64` - Clip overlap start timestamp in seconds.
/// - `f64` - Segment duration in seconds.
/// - `f32` - Track fader gain multiplier.
///
/// # Returns
/// - `String` - FFmpeg `volume` filter string.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
fn build_keyframed_volume_filter(
    track: &KeyframeTrack,
    overlap_start: f64,
    seg_dur: f64,
    track_gain: f32,
) -> String {
    let steps: usize = 8;
    let mut expr: String = format!(
        "{:.4}",
        (track.evaluate(overlap_start + seg_dur, 1.0) * track_gain).max(0.0)
    );
    for i in (0..steps).rev() {
        let t0: f64 = seg_dur * (i as f64 / steps as f64);
        let t1: f64 = seg_dur * ((i + 1) as f64 / steps as f64);
        let v0: f32 = (track.evaluate(overlap_start + t0, 1.0) * track_gain).max(0.0);
        let v1: f32 = (track.evaluate(overlap_start + t1, 1.0) * track_gain).max(0.0);
        let dt: f64 = (t1 - t0).max(1.0e-5);
        expr = format!("if(lt(t,{t1:.4}),{v0:.4}+({v1:.4}-{v0:.4})*(t-{t0:.4})/{dt:.4},{expr})");
    }
    format!("volume='{expr}':eval=frame")
}

/// Formats an FFmpeg `-filter_complex` audio mixing graph with DSP racks and sidechain ducking producing `[aout]`.
///
/// # Arguments
/// - `&[AudioMixItem]` - Resolved audio segments matching inputs `input_offset..input_offset + N`.
/// - `f64` - Total output duration in seconds.
/// - `usize` - First FFmpeg audio input stream index (`1` when video is on `0`, `0` for audio-only export).
///
/// # Returns
/// - `String` - Complete FFmpeg filter graph string.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
fn build_audio_filter_complex(
    items: &[AudioMixItem],
    total_dur: f64,
    input_offset: usize,
) -> String {
    let mut chains: Vec<String> = Vec::with_capacity(items.len() + 4);
    let mut item_labels: Vec<String> = Vec::with_capacity(items.len());
    for (idx, item) in items.iter().enumerate() {
        let input_idx: usize = idx + input_offset;
        let label: String = format!("[a{idx}]");
        let mut filters: Vec<String> = vec![
            format!(
                "atrim=start={:.6}:end={:.6}",
                item.get_source_in_sec(),
                item.get_source_out_sec()
            ),
            FFMPEG_FILTER_ASETPTS.to_string(),
        ];
        if item.get_reversed() {
            filters.push(FFMPEG_FILTER_AREVERSE.to_string());
        }
        let mut rem_speed: f64 = item.get_speed().clamp(0.1, 16.0);
        while rem_speed > 2.0 {
            filters.push(FFMPEG_FILTER_ATEMPO_UP.to_string());
            rem_speed *= 0.5;
        }
        while rem_speed < 0.5 {
            filters.push(FFMPEG_FILTER_ATEMPO_DN.to_string());
            rem_speed *= 2.0;
        }
        if (rem_speed - 1.0).abs() > 1.0e-3 {
            filters.push(format!("atempo={rem_speed:.6}"));
        }
        let seg_dur: f64 = ((item.get_source_out_sec() - item.get_source_in_sec())
            / item.get_speed().max(0.1))
        .max(0.01);
        filters.extend(item.get_clip_effects().to_ffmpeg_filters());
        filters.extend(item.get_track_effects().to_ffmpeg_filters());
        if let Some(vtrack) = item.volume_track() {
            filters.push(build_keyframed_volume_filter(
                vtrack,
                item.get_overlap_start_sec(),
                seg_dur,
                item.get_track_gain(),
            ));
        } else if (item.get_gain() - 1.0).abs() > 1.0e-3 {
            filters.push(format!("volume={:.4}", item.get_gain()));
        }
        let pan: f32 = item.get_pan().clamp(-1.0, 1.0);
        if pan.abs() > 1.0e-3 {
            let (left, right): (f32, f32) = constant_power_pan_gains_impl(pan);
            filters.push(FFMPEG_FILTER_STEREO.to_string());
            filters.push(format!("pan=stereo|c0={left:.4}*c0|c1={right:.4}*c1"));
        }
        if item.get_fade_in_sec() > 1.0e-3 {
            let fi: f64 = item.get_fade_in_sec().min(seg_dur);
            filters.push(format!("afade=t=in:st=0:d={fi:.4}"));
        }
        if item.get_fade_out_sec() > 1.0e-3 {
            let fo: f64 = item.get_fade_out_sec().min(seg_dur);
            let st: f64 = (seg_dur - fo).max(0.0);
            filters.push(format!("afade=t=out:st={st:.4}:d={fo:.4}"));
        }
        if item.get_delay_ms() > 0 {
            let dms: u64 = item.get_delay_ms();
            filters.push(format!("adelay={dms}|{dms}"));
        }
        chains.push(format!("[{input_idx}:a]{}{label}", filters.join(",")));
        item_labels.push(label);
    }
    let mut track_items: BTreeMap<u64, Vec<usize>> = BTreeMap::new();
    for (idx, item) in items.iter().enumerate() {
        if let Some(tid) = item.track_id() {
            track_items.entry(tid).or_default().push(idx);
        }
    }
    let mut key_usage: BTreeMap<u64, usize> = BTreeMap::new();
    for item in items {
        let sc: SidechainDucking = item.get_track_effects().get_sidechain();
        if sc.get_enabled()
            && sc.get_key_track_id() != 0
            && item.track_id() != Some(sc.get_key_track_id())
            && track_items.contains_key(&sc.get_key_track_id())
        {
            let count: &mut usize = key_usage.entry(sc.get_key_track_id()).or_insert(0);
            *count += 1;
        }
    }
    let mut final_labels: Vec<String> = Vec::with_capacity(items.len());
    let mut key_sc_pads: BTreeMap<u64, VecDeque<String>> = BTreeMap::new();
    for (&key_tid, &ducker_count) in &key_usage {
        let indices: &[usize] = &track_items[&key_tid];
        let src_label: String = if indices.len() == 1 {
            item_labels[indices[0]].clone()
        } else {
            let merged: String = format!("[key_{key_tid}]");
            let joined: String = indices
                .iter()
                .map(|&i: &usize| item_labels[i].clone())
                .collect::<Vec<String>>()
                .join("");
            chains.push(format!(
                "{joined}amix=inputs={}:duration=longest:normalize=0{merged}",
                indices.len()
            ));
            merged
        };
        let total_outs: usize = 1 + ducker_count;
        let mix_pad: String = format!("[kout_{key_tid}]");
        let mut split_outs: String = mix_pad.clone();
        let mut sc_queue: VecDeque<String> = VecDeque::with_capacity(ducker_count);
        for k in 0..ducker_count {
            let pad: String = format!("[ksc_{key_tid}_{k}]");
            split_outs.push_str(&pad);
            sc_queue.push_back(pad);
        }
        chains.push(format!("{src_label}asplit={total_outs}{split_outs}"));
        key_sc_pads.insert(key_tid, sc_queue);
        final_labels.push(mix_pad);
    }
    for (idx, item) in items.iter().enumerate() {
        if let Some(tid) = item.track_id()
            && key_usage.contains_key(&tid)
        {
            continue;
        }
        let sc: SidechainDucking = item.get_track_effects().get_sidechain();
        if sc.get_enabled()
            && let Some(queue) = key_sc_pads.get_mut(&sc.get_key_track_id())
            && let Some(sc_pad) = queue.pop_front()
        {
            let thr: f64 =
                db_to_linear(f64::from(sc.get_threshold_db().clamp(-60.0, 0.0))).clamp(0.001, 1.0);
            let ratio: f32 = sc.get_ratio().clamp(1.0, 20.0);
            let atk: f32 = sc.get_attack_ms().clamp(0.01, 2000.0);
            let rel: f32 = sc.get_release_ms().clamp(0.01, 9000.0);
            let duck_label: String = format!("[aduck_{idx}]");
            chains.push(format!(
                "{}{sc_pad}sidechaincompress=threshold={thr:.6}:ratio={ratio:.3}:attack={atk:.2}:release={rel:.2}{duck_label}",
                item_labels[idx]
            ));
            final_labels.push(duck_label);
        } else {
            final_labels.push(item_labels[idx].clone());
        }
    }
    if final_labels.len() == 1 {
        chains.push(format!(
            "{}atrim=0:{total_dur:.6},asetpts=PTS-STARTPTS{FFMPEG_VAL_MAP_AOUT}",
            final_labels[0]
        ));
    } else {
        chains.push(format!(
            "{}amix=inputs={}:duration=longest:normalize=0,atrim=0:{total_dur:.6},asetpts=PTS-STARTPTS{FFMPEG_VAL_MAP_AOUT}",
            final_labels.join(""),
            final_labels.len()
        ));
    }
    chains.join(";")
}

/// Appends codec, pixel format, HDR signaling, bitrate and preset arguments for one export pass.
///
/// # Arguments
/// - `&mut Vec<String>` - FFmpeg CLI argument list.
/// - `&VideoExportOptions` - Export configuration.
/// - `&str` - Concrete FFmpeg video encoder name.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
fn append_video_encoder_args(args: &mut Vec<String>, options: &VideoExportOptions, encoder: &str) {
    let is_10bit: bool = options.get_bit_depth() != ExportBitDepth::Bit8;
    let is_hdr: bool = options.get_bit_depth() == ExportBitDepth::Bit10Hdr;
    let is_vt: bool = encoder == FFMPEG_CODEC_H264_VT
        || encoder == FFMPEG_CODEC_HEVC_VT
        || encoder == FFMPEG_CODEC_PRORES_VT;
    let crf_arg: String = options.get_crf().min(51).to_string();
    match options.get_codec() {
        VideoCodec::H264 => {
            let pix_fmt: &str = if is_10bit && !is_vt {
                FFMPEG_VAL_YUV420P10LE
            } else {
                FFMPEG_VAL_YUV420P
            };
            args.extend([
                FFMPEG_ARG_VCODEC.to_string(),
                encoder.to_string(),
                FFMPEG_ARG_PIXFMT.to_string(),
                pix_fmt.to_string(),
            ]);
            if let Some(kbps) = options.video_bitrate_kbps() {
                args.extend([
                    FFMPEG_ARG_VBITRATE.to_string(),
                    format!("{}k", kbps.max(100)),
                ]);
            } else if is_vt {
                args.extend([FFMPEG_ARG_QV.to_string(), FFMPEG_VAL_VT_QUALITY.to_string()]);
            } else {
                args.extend([FFMPEG_ARG_CRF.to_string(), crf_arg]);
            }
            if encoder == FFMPEG_CODEC_H264
                && let Some(p) = options.get_preset().as_ffmpeg_str()
            {
                args.extend([FFMPEG_ARG_PRESET.to_string(), p.to_string()]);
            }
            args.extend([
                FFMPEG_ARG_MOVFLAGS.to_string(),
                FFMPEG_VAL_FASTSTART.to_string(),
            ]);
        }
        VideoCodec::H265 => {
            let pix_fmt: &str = if is_10bit {
                FFMPEG_VAL_YUV420P10LE
            } else {
                FFMPEG_VAL_YUV420P
            };
            args.extend([
                FFMPEG_ARG_VCODEC.to_string(),
                encoder.to_string(),
                FFMPEG_ARG_PIXFMT.to_string(),
                pix_fmt.to_string(),
            ]);
            if let Some(kbps) = options.video_bitrate_kbps() {
                args.extend([
                    FFMPEG_ARG_VBITRATE.to_string(),
                    format!("{}k", kbps.max(100)),
                ]);
            } else if is_vt {
                args.extend([FFMPEG_ARG_QV.to_string(), FFMPEG_VAL_VT_QUALITY.to_string()]);
            } else {
                args.extend([FFMPEG_ARG_CRF.to_string(), crf_arg]);
            }
            if encoder == FFMPEG_CODEC_H265
                && let Some(p) = options.get_preset().as_ffmpeg_str()
            {
                args.extend([FFMPEG_ARG_PRESET.to_string(), p.to_string()]);
            }
        }
        VideoCodec::Av1 => {
            let pix_fmt: &str = if is_10bit {
                FFMPEG_VAL_YUV420P10LE
            } else {
                FFMPEG_VAL_YUV420P
            };
            args.extend([
                FFMPEG_ARG_VCODEC.to_string(),
                encoder.to_string(),
                FFMPEG_ARG_PIXFMT.to_string(),
                pix_fmt.to_string(),
            ]);
            if let Some(kbps) = options.video_bitrate_kbps() {
                args.extend([
                    FFMPEG_ARG_VBITRATE.to_string(),
                    format!("{}k", kbps.max(100)),
                ]);
            } else {
                args.extend([FFMPEG_ARG_CRF.to_string(), crf_arg]);
            }
            if encoder == FFMPEG_CODEC_SVTAV1 {
                args.extend([
                    FFMPEG_ARG_PRESET.to_string(),
                    options.get_preset().as_svtav1_level().to_string(),
                ]);
            }
        }
        VideoCodec::Vp9 => {
            let pix_fmt: &str = if is_10bit {
                FFMPEG_VAL_YUV420P10LE
            } else {
                FFMPEG_VAL_YUV420P
            };
            args.extend([
                FFMPEG_ARG_VCODEC.to_string(),
                encoder.to_string(),
                FFMPEG_ARG_PIXFMT.to_string(),
                pix_fmt.to_string(),
            ]);
            if let Some(kbps) = options.video_bitrate_kbps() {
                args.extend([
                    FFMPEG_ARG_VBITRATE.to_string(),
                    format!("{}k", kbps.max(100)),
                ]);
            } else {
                args.extend([FFMPEG_ARG_CRF.to_string(), crf_arg]);
            }
        }
        VideoCodec::ProRes => {
            args.extend([
                FFMPEG_ARG_VCODEC.to_string(),
                encoder.to_string(),
                FFMPEG_ARG_PIXFMT.to_string(),
                FFMPEG_VAL_YUVA444P.to_string(),
            ]);
        }
        VideoCodec::DnxHr => {
            let (profile, pix_fmt): (&str, &str) = if is_10bit {
                (FFMPEG_PROFILE_DNXHR_HQX, FFMPEG_VAL_YUVA444P)
            } else {
                (FFMPEG_PROFILE_DNXHR_HQ, FFMPEG_VAL_YUV422P)
            };
            args.extend([
                FFMPEG_ARG_VCODEC.to_string(),
                encoder.to_string(),
                FFMPEG_ARG_VPROFILE.to_string(),
                profile.to_string(),
                FFMPEG_ARG_PIXFMT.to_string(),
                pix_fmt.to_string(),
            ]);
        }
        VideoCodec::Gif => {
            args.extend([FFMPEG_ARG_VCODEC.to_string(), FFMPEG_CODEC_GIF.to_string()]);
        }
        VideoCodec::PngSequence
        | VideoCodec::AudioWav
        | VideoCodec::AudioAac
        | VideoCodec::AudioFlac => {}
    }
    if is_hdr {
        args.extend([
            FFMPEG_ARG_COLOR_PRIMARIES.to_string(),
            FFMPEG_VAL_BT2020.to_string(),
            FFMPEG_ARG_COLOR_TRC.to_string(),
            FFMPEG_VAL_SMPTE2084.to_string(),
            FFMPEG_ARG_COLORSPACE.to_string(),
            FFMPEG_VAL_BT2020NC.to_string(),
        ]);
    }
}

/// Exports an audio-only master (`WAV`, `AAC`, or `FLAC`) from the active timeline window.
///
/// # Arguments
/// - `&VideoSession` - Active timeline session.
/// - `&str` - Destination audio file path.
/// - `&VideoExportOptions` - Export codec, bitrate and time window.
/// - `f64` - Window start timestamp in seconds.
/// - `f64` - Window end timestamp in seconds.
/// - `&mut F` - Progress/cancel callback.
///
/// # Returns
/// - `Result<usize, String>` - `Ok(1)` on completion or error.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
fn export_audio_only_impl<F>(
    session: &VideoSession,
    output_path: &str,
    options: &VideoExportOptions,
    start: f64,
    end: f64,
    on_progress: &mut F,
) -> Result<usize, String>
where
    F: FnMut(VideoExportProgress) -> bool,
{
    let t0: Instant = Instant::now();
    let dur: f64 = (end - start).max(0.01);
    let audio_items: Vec<AudioMixItem> = collect_audio_mix_items(session.get_project(), start, end);
    let mut args: Vec<String> = vec![
        FFMPEG_ARG_OVERWRITE.to_string(),
        FFMPEG_ARG_NOSTDIN.to_string(),
        FFMPEG_ARG_LOGLEVEL.to_string(),
        FFMPEG_VAL_ERROR.to_string(),
    ];
    if audio_items.is_empty() {
        args.extend([
            FFMPEG_ARG_FMT.to_string(),
            FFMPEG_VAL_LAVFI.to_string(),
            FFMPEG_ARG_INPUT.to_string(),
            FFMPEG_VAL_ANULLSRC.to_string(),
            FFMPEG_ARG_DURATION.to_string(),
            format!("{dur:.6}"),
        ]);
    } else {
        for item in &audio_items {
            args.push(FFMPEG_ARG_INPUT.to_string());
            args.push(item.get_path().clone());
        }
        let graph: String = build_audio_filter_complex(&audio_items, dur, 0);
        args.extend([
            FFMPEG_ARG_FILTER_COMPLEX.to_string(),
            graph,
            FFMPEG_ARG_MAP.to_string(),
            FFMPEG_VAL_MAP_AOUT.to_string(),
        ]);
    }
    let acodec: &str = match options.get_codec() {
        VideoCodec::AudioWav => FFMPEG_ACODEC_PCM_S16LE,
        VideoCodec::AudioAac => FFMPEG_ACODEC_AAC,
        VideoCodec::AudioFlac => FFMPEG_ACODEC_FLAC,
        _ => FFMPEG_ACODEC_PCM_S16LE,
    };
    args.extend([FFMPEG_ARG_ACODEC.to_string(), acodec.to_string()]);
    if options.get_codec() == VideoCodec::AudioAac {
        let kbps: u32 = options.get_audio_bitrate_kbps().clamp(32, 512);
        args.extend([FFMPEG_ARG_ABITRATE.to_string(), format!("{kbps}k")]);
    }
    args.push(output_path.to_string());
    let out: Output = Command::new(resolve_ffmpeg_bin())
        .args(&args)
        .output()
        .map_err(|_| ERR_FFMPEG_EXEC.to_string())?;
    if !out.status.success() {
        return Err(ERR_FFMPEG_ENCODE.to_string());
    }
    let keep_going: bool = on_progress(VideoExportProgress {
        frames_done: 1,
        total_frames: 1,
        progress: 1.0,
        elapsed_sec: t0.elapsed().as_secs_f64(),
    });
    if !keep_going {
        let _: Result<(), Error> = fs::remove_file(output_path);
        return Err(ERR_EXPORT_CANCELLED.to_string());
    }
    Ok(1)
}

/// Terminates an in-flight FFmpeg export process, reaps it and removes partial output files.
///
/// # Arguments
/// - `ChildStdin` - Open stdin pipe to close before terminating the child.
/// - `&mut Child` - Spawned FFmpeg child process handle.
/// - `&str` - Destination file path to clean up.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
fn abort_export_child(stdin: ChildStdin, child: &mut Child, output_path: &str) {
    drop(stdin);
    let _: Result<(), Error> = child.kill();
    let _: Result<ExitStatus, Error> = child.wait();
    let _: Result<(), Error> = fs::remove_file(output_path);
}

/// Runs one desktop FFmpeg video export pass using the specified concrete video encoder.
///
/// # Arguments
/// - `&mut VideoSession` - Active timeline session.
/// - `&str` - Destination file path.
/// - `&VideoExportOptions` - Export configuration.
/// - `&str` - Concrete FFmpeg video encoder identifier.
/// - `(f64, f64, f64, u32, u32)` - Resolved `(start, end, fps, out_w, out_h)`.
/// - `&mut F` - Progress and cancellation callback.
///
/// # Returns
/// - `Result<usize, String>` - Exported frame count or cancellation/encode error.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
fn run_video_export_pass<F>(
    session: &mut VideoSession,
    output_path: &str,
    options: &VideoExportOptions,
    encoder: &str,
    params: (f64, f64, f64, u32, u32),
    on_progress: &mut F,
) -> Result<usize, String>
where
    F: FnMut(VideoExportProgress) -> bool,
{
    let (start, end, fps, out_w, out_h): (f64, f64, f64, u32, u32) = params;
    let t0: Instant = Instant::now();
    let frame_count: usize = (((end - start) * fps).round().max(1.0)) as usize;
    let use_16bit_pipe: bool =
        options.get_bit_depth() != ExportBitDepth::Bit8 && options.get_codec() != VideoCodec::Gif;
    let hdr_pq: bool = options.get_bit_depth() == ExportBitDepth::Bit10Hdr;
    let in_pix_fmt: &str = if use_16bit_pipe {
        FFMPEG_VAL_RGB48LE
    } else {
        FFMPEG_VAL_RGBA
    };
    let size_arg: String = format!("{out_w}x{out_h}");
    let rate_arg: String = format!("{fps:.6}");
    let mut args: Vec<String> = vec![
        FFMPEG_ARG_OVERWRITE.to_string(),
        FFMPEG_ARG_LOGLEVEL.to_string(),
        FFMPEG_VAL_ERROR.to_string(),
        FFMPEG_ARG_FMT.to_string(),
        FFMPEG_VAL_RAWVIDEO.to_string(),
        FFMPEG_ARG_PIXFMT.to_string(),
        in_pix_fmt.to_string(),
        FFMPEG_ARG_SIZE.to_string(),
        size_arg,
        FFMPEG_ARG_RATE.to_string(),
        rate_arg,
        FFMPEG_ARG_INPUT.to_string(),
        FFMPEG_VAL_PIPE_IN.to_string(),
    ];
    let audio_items: Vec<AudioMixItem> =
        if options.get_include_audio() && options.get_codec() != VideoCodec::Gif {
            collect_audio_mix_items(session.get_project(), start, end)
        } else {
            Vec::new()
        };
    for item in &audio_items {
        args.push(FFMPEG_ARG_INPUT.to_string());
        args.push(item.get_path().clone());
    }
    if !audio_items.is_empty() {
        let graph: String = build_audio_filter_complex(&audio_items, (end - start).max(0.01), 1);
        args.extend([
            FFMPEG_ARG_FILTER_COMPLEX.to_string(),
            graph,
            FFMPEG_ARG_MAP.to_string(),
            FFMPEG_VAL_MAP_V0.to_string(),
            FFMPEG_ARG_MAP.to_string(),
            FFMPEG_VAL_MAP_AOUT.to_string(),
        ]);
    }
    append_video_encoder_args(&mut args, options, encoder);
    if !audio_items.is_empty() {
        let acodec: &str = if options.get_codec() == VideoCodec::Vp9 {
            FFMPEG_ACODEC_OPUS
        } else {
            FFMPEG_ACODEC_AAC
        };
        let kbps: u32 = options.get_audio_bitrate_kbps().clamp(32, 512);
        args.extend([
            FFMPEG_ARG_ACODEC.to_string(),
            acodec.to_string(),
            FFMPEG_ARG_ABITRATE.to_string(),
            format!("{kbps}k"),
            FFMPEG_ARG_SHORTEST.to_string(),
        ]);
    }
    args.push(output_path.to_string());
    let mut child: Child = Command::new(resolve_ffmpeg_bin())
        .args(&args)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| ERR_FFMPEG_EXEC.to_string())?;
    let mut stdin: ChildStdin = match child.stdin.take() {
        Some(pipe) => pipe,
        None => {
            let _: Result<(), Error> = child.kill();
            let _: Result<ExitStatus, Error> = child.wait();
            let _: Result<(), Error> = fs::remove_file(output_path);
            return Err(ERR_FFMPEG_EXEC.to_string());
        }
    };
    for idx in 0..frame_count {
        let t: f64 = start + idx as f64 / fps;
        let rendered: Rgba32FImage = match session.render_frame_at(t) {
            Ok(img) => img,
            Err(err) => {
                abort_export_child(stdin, &mut child, output_path);
                return Err(err);
            }
        };
        let sized: Rgba32FImage = if rendered.dimensions() == (out_w, out_h) {
            rendered
        } else {
            match Resampler::resize(&rendered, out_w, out_h, ResampleFilter::Bilinear) {
                Ok(img) => img,
                Err(err) => {
                    abort_export_child(stdin, &mut child, output_path);
                    return Err(err);
                }
            }
        };
        let bytes: Vec<u8> = if use_16bit_pipe {
            linear_image_to_rgb48le_impl(&sized, hdr_pq)
        } else {
            linear_image_to_rgba_u8_impl(&sized)
        };
        if stdin.write_all(&bytes).is_err() {
            abort_export_child(stdin, &mut child, output_path);
            return Err(ERR_FFMPEG_ENCODE.to_string());
        }
        let done: usize = idx + 1;
        let keep_going: bool = on_progress(VideoExportProgress {
            frames_done: done,
            total_frames: frame_count,
            progress: done as f32 / frame_count as f32,
            elapsed_sec: t0.elapsed().as_secs_f64(),
        });
        if !keep_going {
            abort_export_child(stdin, &mut child, output_path);
            return Err(ERR_EXPORT_CANCELLED.to_string());
        }
    }
    drop(stdin);
    let status: ExitStatus = child.wait().map_err(|_| ERR_FFMPEG_ENCODE.to_string())?;
    if !status.success() {
        let _: Result<(), Error> = fs::remove_file(output_path);
        return Err(ERR_FFMPEG_ENCODE.to_string());
    }
    Ok(frame_count)
}

/// Exports a rendered multi-track timeline to video, audio-only master or PNG sequence with progress/cancel.
///
/// # Arguments
/// - `&mut VideoSession` - Timeline session.
/// - `&str` - Output file path (or directory for `PngSequence`).
/// - `&VideoExportOptions` - Codec, HDR bit depth, hardware accel, resolution, fps and quality settings.
/// - `F` - Progress callback returning `false` to cancel.
///
/// # Returns
/// - `Result<usize, String>` - Number of frames exported (or `1` for audio-only export).
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) fn export_to_file_with_progress_impl<F>(
    session: &mut VideoSession,
    output_path: &str,
    options: &VideoExportOptions,
    mut on_progress: F,
) -> Result<usize, String>
where
    F: FnMut(VideoExportProgress) -> bool,
{
    let params: (f64, f64, f64, u32, u32) = resolve_export_params(session, options)?;
    let (start, end, fps, out_w, out_h): (f64, f64, f64, u32, u32) = params;
    match options.get_codec() {
        VideoCodec::AudioWav | VideoCodec::AudioAac | VideoCodec::AudioFlac => {
            return export_audio_only_impl(
                session,
                output_path,
                options,
                start,
                end,
                &mut on_progress,
            );
        }
        VideoCodec::PngSequence => {
            let t0: Instant = Instant::now();
            let dir: &Path = Path::new(output_path);
            fs::create_dir_all(dir).map_err(|_| ERR_FFMPEG_ENCODE.to_string())?;
            let frame_count: usize = (((end - start) * fps).round().max(1.0)) as usize;
            for idx in 0..frame_count {
                let t: f64 = start + idx as f64 / fps;
                let rendered: Rgba32FImage = session.render_frame_at(t)?;
                let sized: Rgba32FImage = if rendered.dimensions() == (out_w, out_h) {
                    rendered
                } else {
                    Resampler::resize(&rendered, out_w, out_h, ResampleFilter::Bilinear)?
                };
                let bytes: Vec<u8> = Formats::encode(&sized, EXT_PNG)?;
                let file: String = format!("frame_{idx:06}.png");
                fs::write(dir.join(file), bytes).map_err(|_| ERR_FFMPEG_ENCODE.to_string())?;
                let done: usize = idx + 1;
                if !on_progress(VideoExportProgress {
                    frames_done: done,
                    total_frames: frame_count,
                    progress: done as f32 / frame_count as f32,
                    elapsed_sec: t0.elapsed().as_secs_f64(),
                }) {
                    return Err(ERR_EXPORT_CANCELLED.to_string());
                }
            }
            return Ok(frame_count);
        }
        _ => {}
    }
    let encoder: &'static str = resolve_video_encoder_impl(
        options.get_codec(),
        options.get_hw_accel(),
        options.get_bit_depth(),
    );
    let sw_encoder: &'static str = resolve_video_encoder_impl(
        options.get_codec(),
        HwAccel::Software,
        options.get_bit_depth(),
    );
    match run_video_export_pass(
        session,
        output_path,
        options,
        encoder,
        params,
        &mut on_progress,
    ) {
        Ok(n) => Ok(n),
        Err(err) if err != ERR_EXPORT_CANCELLED && encoder != sw_encoder => run_video_export_pass(
            session,
            output_path,
            options,
            sw_encoder,
            params,
            &mut on_progress,
        ),
        Err(err) => Err(err),
    }
}

/// Fallback export stub on non-desktop targets.
///
/// # Arguments
/// - `&mut VideoSession` - Timeline session.
/// - `&str` - Destination path.
/// - `&VideoExportOptions` - Export options.
/// - `F` - Progress callback.
///
/// # Returns
/// - `Result<usize, String>` - Platform unsupported error.
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
#[cfg(any(not(target_os = "linux"), target_env = "ohos"))]
pub(crate) fn export_to_file_with_progress_impl<F>(
    _session: &mut VideoSession,
    _output_path: &str,
    _options: &VideoExportOptions,
    _on_progress: F,
) -> Result<usize, String>
where
    F: FnMut(VideoExportProgress) -> bool,
{
    Err(ERR_VIDEO_PLATFORM.to_string())
}

/// Parses `HH:MM:SS.ff` into seconds.
///
/// # Arguments
/// - `&str` - Duration token.
///
/// # Returns
/// - `Option<f64>` - Duration in seconds.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
fn parse_hms(token: &str) -> Option<f64> {
    let mut parts: Split<'_, char> = token.split(':');
    let h: f64 = parts.next()?.trim().parse().ok()?;
    let m: f64 = parts.next()?.trim().parse().ok()?;
    let s: f64 = parts.next()?.trim().parse().ok()?;
    Some(h * 3600.0 + m * 60.0 + s)
}

/// Extracts `WxH` dimensions from an FFmpeg `Video:` stream description line.
///
/// # Arguments
/// - `&str` - FFmpeg stream line.
///
/// # Returns
/// - `Option<(u32, u32)>` - Width and height.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
fn parse_dimensions(line: &str) -> Option<(u32, u32)> {
    for part in line.split(',') {
        let token: &str = part.split_whitespace().next().unwrap_or("");
        if let Some((w_s, h_s)) = token.split_once('x')
            && let (Ok(w), Ok(h)) = (w_s.parse::<u32>(), h_s.parse::<u32>())
            && w >= 16
            && h >= 16
        {
            return Some((w, h));
        }
    }
    None
}

/// Extracts floating-point `fps` from an FFmpeg `Video:` stream description line.
///
/// # Arguments
/// - `&str` - FFmpeg stream line.
///
/// # Returns
/// - `Option<f64>` - Frame rate in fps.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
fn parse_fps(line: &str) -> Option<f64> {
    for part in line.split(',') {
        let trimmed: &str = part.trim();
        if let Some(num) = trimmed.strip_suffix(FFMPEG_TOKEN_FPS)
            && let Ok(val) = num.trim().parse::<f64>()
            && val.is_finite()
            && val > 0.0
        {
            return Some(val);
        }
    }
    None
}

/// Converts a contiguous raw RGBA u8 byte stream of `tw x th` frames into linear RGBA32F thumbnails.
///
/// # Arguments
/// - `&[u8]` - Concatenated raw RGBA u8 frame bytes.
/// - `u32` - Thumbnail width in pixels.
/// - `u32` - Thumbnail height in pixels.
///
/// # Returns
/// - `Vec<Rgba32FImage>` - Decoded linear thumbnails.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
fn decode_raw_rgba_stream(bytes: &[u8], tw: u32, th: u32) -> Vec<Rgba32FImage> {
    let frame_bytes: usize = tw as usize * th as usize * 4;
    if frame_bytes == 0 || bytes.len() < frame_bytes {
        return Vec::new();
    }
    let frame_count: usize = bytes.len() / frame_bytes;
    let lut: &[f32; 256] = srgb_u8_to_linear_lut();
    (0..frame_count)
        .into_par_iter()
        .map(|i: usize| {
            let slice: &[u8] = &bytes[i * frame_bytes..(i + 1) * frame_bytes];
            let mut linear: Vec<f32> = vec![0.0; frame_bytes];
            for (dst, src) in linear
                .as_chunks_mut::<4>()
                .0
                .iter_mut()
                .zip(slice.as_chunks::<4>().0.iter())
            {
                dst[0] = lut[usize::from(src[0])];
                dst[1] = lut[usize::from(src[1])];
                dst[2] = lut[usize::from(src[2])];
                dst[3] = f32::from(src[3]) / 255.0;
            }
            Rgba32FImage::from_raw(tw, th, linear).unwrap_or_else(|| Rgba32FImage::new(tw, th))
        })
        .collect()
}

/// Resamples a non-empty thumbnail slice evenly to exact `target_count` entries.
///
/// # Arguments
/// - `&[Rgba32FImage]` - Decoded candidate frames.
/// - `usize` - Desired output count (`>= 1`).
///
/// # Returns
/// - `Vec<Rgba32FImage>` - Evenly sampled thumbnail sequence of length `target_count`.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
fn sample_filmstrip_count(frames: &[Rgba32FImage], target_count: usize) -> Vec<Rgba32FImage> {
    if frames.len() == target_count {
        return frames.to_vec();
    }
    if target_count <= 1 {
        return vec![frames[0].clone()];
    }
    let max_idx: usize = frames.len() - 1;
    let denom: usize = target_count - 1;
    (0..target_count)
        .map(|i: usize| {
            let idx: usize = ((i * max_idx * 2 + denom) / (denom * 2)).min(max_idx);
            frames[idx].clone()
        })
        .collect()
}

/// Extracts `count` evenly spaced linear filmstrip thumbnails via a single fast FFmpeg pipe pass on desktop.
///
/// # Arguments
/// - `&str` - Local video file path.
/// - `usize` - Requested thumbnail count (`1..=256`).
/// - `u32` - Thumbnail width in pixels.
/// - `u32` - Thumbnail height in pixels.
///
/// # Returns
/// - `Result<Vec<Rgba32FImage>, String>` - Decoded linear RGBA32F thumbnails or FFmpeg error.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) fn extract_filmstrip_impl(
    path: &str,
    count: usize,
    thumb_width: u32,
    thumb_height: u32,
) -> Result<Vec<Rgba32FImage>, String> {
    if path.trim().is_empty() || count == 0 {
        return Err(ERR_FFMPEG_DECODE.to_string());
    }
    let n: usize = count.clamp(1, MAX_FILMSTRIP_FRAMES);
    let tw: u32 = thumb_width.clamp(8, 1920);
    let th: u32 = thumb_height.clamp(8, 1080);
    let scale_expr: String = format!("scale={tw}:{th}:flags=fast_bilinear");
    let kf_out: Output = Command::new(resolve_ffmpeg_bin())
        .args([
            FFMPEG_ARG_NOSTDIN,
            FFMPEG_ARG_HIDE_BANNER,
            FFMPEG_ARG_LOGLEVEL,
            FFMPEG_VAL_ERROR,
            FFMPEG_ARG_FLAGS2,
            PRESET_FAST,
            FFMPEG_ARG_SKIP_LOOP,
            FFMPEG_VAL_ALL,
            FFMPEG_ARG_SKIP_FRAME,
            FFMPEG_VAL_NOKEY,
            FFMPEG_ARG_INPUT,
            path,
            FFMPEG_ARG_AN,
            FFMPEG_ARG_SN,
            FFMPEG_ARG_DN,
            FFMPEG_ARG_VF,
            &scale_expr,
            FFMPEG_ARG_FPS_MODE,
            FFMPEG_VAL_VFR,
            FFMPEG_ARG_FMT,
            FFMPEG_VAL_RAWVIDEO,
            FFMPEG_ARG_PIXFMT,
            FFMPEG_VAL_RGBA,
            FFMPEG_VAL_PIPE_OUT,
        ])
        .stdin(Stdio::null())
        .output()
        .map_err(|_| ERR_FFMPEG_EXEC.to_string())?;
    if kf_out.status.success() {
        let kf_frames: Vec<Rgba32FImage> = decode_raw_rgba_stream(&kf_out.stdout, tw, th);
        if kf_frames.len() >= n {
            return Ok(sample_filmstrip_count(&kf_frames, n));
        }
    }
    let probe: MediaProbe = probe_file_impl(path)?;
    let dur: f64 = probe.duration_sec().unwrap_or(1.0).max(0.1);
    let sample_fps: f64 = ((n as f64 + 0.5) / dur).clamp(0.05, 60.0);
    let vf: String = format!("fps={sample_fps:.4},{scale_expr}");
    let n_str: String = n.to_string();
    let out: Output = Command::new(resolve_ffmpeg_bin())
        .args([
            FFMPEG_ARG_NOSTDIN,
            FFMPEG_ARG_HIDE_BANNER,
            FFMPEG_ARG_LOGLEVEL,
            FFMPEG_VAL_ERROR,
            FFMPEG_ARG_FLAGS2,
            PRESET_FAST,
            FFMPEG_ARG_SKIP_LOOP,
            FFMPEG_VAL_ALL,
            FFMPEG_ARG_INPUT,
            path,
            FFMPEG_ARG_AN,
            FFMPEG_ARG_SN,
            FFMPEG_ARG_DN,
            FFMPEG_ARG_VF,
            &vf,
            FFMPEG_ARG_VFRAMES,
            &n_str,
            FFMPEG_ARG_FMT,
            FFMPEG_VAL_RAWVIDEO,
            FFMPEG_ARG_PIXFMT,
            FFMPEG_VAL_RGBA,
            FFMPEG_VAL_PIPE_OUT,
        ])
        .stdin(Stdio::null())
        .output()
        .map_err(|_| ERR_FFMPEG_EXEC.to_string())?;
    if !out.status.success() {
        return Err(ERR_FFMPEG_DECODE.to_string());
    }
    let frames: Vec<Rgba32FImage> = decode_raw_rgba_stream(&out.stdout, tw, th);
    if frames.is_empty() {
        return Err(ERR_FFMPEG_DECODE.to_string());
    }
    Ok(sample_filmstrip_count(&frames, n))
}

/// Non-desktop stub for [`VideoIo::extract_filmstrip`].
///
/// # Arguments
/// - `&str` - Video file path.
/// - `usize` - Thumbnail count.
/// - `u32` - Thumbnail width.
/// - `u32` - Thumbnail height.
///
/// # Returns
/// - `Result<Vec<Rgba32FImage>, String>` - Platform unsupported error.
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
#[cfg(any(not(target_os = "linux"), target_env = "ohos"))]
pub(crate) fn extract_filmstrip_impl(
    _path: &str,
    _count: usize,
    _thumb_width: u32,
    _thumb_height: u32,
) -> Result<Vec<Rgba32FImage>, String> {
    Err(ERR_VIDEO_PLATFORM.to_string())
}

/// Generates an ultrafast low-resolution H.264 editing proxy file via FFmpeg on desktop targets.
///
/// # Arguments
/// - `&str` - Source master media path.
/// - `&str` - Destination proxy `.mp4` path.
/// - `u32` - Maximum proxy width in pixels (`64..=1920`).
///
/// # Returns
/// - `Result<MediaProbe, String>` - Probed stream metadata for the written proxy file.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) fn generate_proxy_impl(
    input_path: &str,
    output_path: &str,
    max_width: u32,
) -> Result<MediaProbe, String> {
    if input_path.trim().is_empty() || output_path.trim().is_empty() {
        return Err(ERR_FFMPEG_ENCODE.to_string());
    }
    let mw: u32 = (max_width.clamp(64, 1920) / 2) * 2;
    let vf: String = format!("scale='min({mw},iw)':-2:flags=fast_bilinear");
    let status: ExitStatus = Command::new(resolve_ffmpeg_bin())
        .args([
            FFMPEG_ARG_OVERWRITE,
            FFMPEG_ARG_NOSTDIN,
            FFMPEG_ARG_HIDE_BANNER,
            FFMPEG_ARG_LOGLEVEL,
            FFMPEG_VAL_ERROR,
            FFMPEG_ARG_INPUT,
            input_path,
            FFMPEG_ARG_VF,
            &vf,
            FFMPEG_ARG_VCODEC,
            FFMPEG_CODEC_H264,
            FFMPEG_ARG_PRESET,
            PRESET_ULTRAFAST,
            FFMPEG_ARG_CRF,
            PROXY_CRF_STR,
            FFMPEG_ARG_PIXFMT,
            FFMPEG_VAL_YUV420P,
            FFMPEG_ARG_ACODEC,
            FFMPEG_ACODEC_AAC,
            FFMPEG_ARG_ABITRATE,
            PROXY_AUDIO_BITRATE,
            FFMPEG_ARG_MOVFLAGS,
            FFMPEG_VAL_FASTSTART,
            output_path,
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|_| ERR_FFMPEG_EXEC.to_string())?;
    if !status.success() {
        let _: Result<(), Error> = fs::remove_file(output_path);
        return Err(ERR_FFMPEG_ENCODE.to_string());
    }
    probe_file_impl(output_path)
}

/// Non-desktop stub for [`VideoIo::generate_proxy`].
///
/// # Arguments
/// - `&str` - Source media path.
/// - `&str` - Destination proxy path.
/// - `u32` - Maximum proxy width.
///
/// # Returns
/// - `Result<MediaProbe, String>` - Platform unsupported error.
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
#[cfg(any(not(target_os = "linux"), target_env = "ohos"))]
pub(crate) fn generate_proxy_impl(
    _input_path: &str,
    _output_path: &str,
    _max_width: u32,
) -> Result<MediaProbe, String> {
    Err(ERR_VIDEO_PLATFORM.to_string())
}

/// Computes `(mean_lab, std_lab, valid_count)` in `f64` over visible pixels of a linear RGBA32F image.
///
/// # Arguments
/// - `&Rgba32FImage` - Input linear RGBA32F frame.
///
/// # Returns
/// - `([f64; 3], [f64; 3], usize)` - Per-channel OKLab mean, standard deviation and visible pixel count.
fn oklab_mean_std(img: &Rgba32FImage) -> ([f64; 3], [f64; 3], usize) {
    let (w, h): (u32, u32) = img.dimensions();
    if w == 0 || h == 0 {
        return ([0.0; 3], [0.0; 3], 0);
    }
    let row_len: usize = w as usize;
    let px: &[[f32; 4]] = &img.as_raw().as_chunks::<4>().0[..row_len * h as usize];
    let (sum, sum_sq, count): ([f64; 3], [f64; 3], usize) = px
        .par_chunks(row_len)
        .fold(
            || ([0.0; 3], [0.0; 3], 0_usize),
            |mut acc: ([f64; 3], [f64; 3], usize), row: &[[f32; 4]]| {
                let mut r_sum: [f64; 3] = [0.0; 3];
                let mut r_sq: [f64; 3] = [0.0; 3];
                let mut r_cnt: usize = 0;
                for &raw in row {
                    let p: [f32; 4] = sanitize_pixel(raw);
                    if p[3] > 1.0e-4 {
                        let lab: [f32; 3] = ColorMath::linear_to_oklab([
                            p[0].max(0.0),
                            p[1].max(0.0),
                            p[2].max(0.0),
                        ]);
                        let l0: f64 = f64::from(lab[0]);
                        let l1: f64 = f64::from(lab[1]);
                        let l2: f64 = f64::from(lab[2]);
                        r_sum[0] += l0;
                        r_sum[1] += l1;
                        r_sum[2] += l2;
                        r_sq[0] += l0 * l0;
                        r_sq[1] += l1 * l1;
                        r_sq[2] += l2 * l2;
                        r_cnt += 1;
                    }
                }
                acc.0[0] += r_sum[0];
                acc.0[1] += r_sum[1];
                acc.0[2] += r_sum[2];
                acc.1[0] += r_sq[0];
                acc.1[1] += r_sq[1];
                acc.1[2] += r_sq[2];
                acc.2 += r_cnt;
                acc
            },
        )
        .reduce(
            || ([0.0; 3], [0.0; 3], 0_usize),
            |a: ([f64; 3], [f64; 3], usize), b: ([f64; 3], [f64; 3], usize)| {
                (
                    [a.0[0] + b.0[0], a.0[1] + b.0[1], a.0[2] + b.0[2]],
                    [a.1[0] + b.1[0], a.1[1] + b.1[1], a.1[2] + b.1[2]],
                    a.2 + b.2,
                )
            },
        );
    if count == 0 {
        return ([0.0; 3], [0.0; 3], 0);
    }
    let inv_n: f64 = 1.0 / count as f64;
    let mut mean: [f64; 3] = [0.0; 3];
    let mut std_dev: [f64; 3] = [0.0; 3];
    for c in 0..3 {
        let m: f64 = sum[c] * inv_n;
        let var: f64 = (sum_sq[c] * inv_n - m * m).max(0.0);
        mean[c] = m;
        std_dev[c] = var.sqrt();
    }
    (mean, std_dev, count)
}

/// Transfers OKLab color statistics (mean and standard deviation) from `reference` onto `target` with blend `strength`.
///
/// # Arguments
/// - `&Rgba32FImage` - Target linear RGBA32F frame.
/// - `&Rgba32FImage` - Reference linear RGBA32F frame.
/// - `f32` - Blend strength in `0.0..=1.0`.
///
/// # Returns
/// - `Rgba32FImage` - Color-matched linear RGBA32F frame preserving target alpha.
pub(crate) fn match_clip_color_impl(
    target: &Rgba32FImage,
    reference: &Rgba32FImage,
    strength: f32,
) -> Rgba32FImage {
    let (w_u32, h_u32): (u32, u32) = target.dimensions();
    if w_u32 == 0 || h_u32 == 0 {
        return Rgba32FImage::new(w_u32, h_u32);
    }
    let s: f32 = if strength.is_finite() {
        strength.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let row_len: usize = w_u32 as usize;
    let count: usize = row_len * h_u32 as usize;
    let src_px: &[[f32; 4]] = &target.as_raw().as_chunks::<4>().0[..count];
    if s <= 0.0 {
        let mut clean: Rgba32FImage = Rgba32FImage::new(w_u32, h_u32);
        let dst: &mut [[f32; 4]] = &mut clean.as_mut().as_chunks_mut::<4>().0[..count];
        dst.par_chunks_mut(row_len)
            .zip(src_px.par_chunks(row_len))
            .for_each(|(d_row, s_row): (&mut [[f32; 4]], &[[f32; 4]])| {
                for (d, &raw) in d_row.iter_mut().zip(s_row.iter()) {
                    *d = sanitize_pixel(raw);
                }
            });
        return clean;
    }
    let (mu_r, std_r, cnt_r): ([f64; 3], [f64; 3], usize) = oklab_mean_std(reference);
    if cnt_r == 0 {
        let mut clean: Rgba32FImage = Rgba32FImage::new(w_u32, h_u32);
        let dst: &mut [[f32; 4]] = &mut clean.as_mut().as_chunks_mut::<4>().0[..count];
        dst.par_chunks_mut(row_len)
            .zip(src_px.par_chunks(row_len))
            .for_each(|(d_row, s_row): (&mut [[f32; 4]], &[[f32; 4]])| {
                for (d, &raw) in d_row.iter_mut().zip(s_row.iter()) {
                    *d = sanitize_pixel(raw);
                }
            });
        return clean;
    }
    let mut out: Rgba32FImage = Rgba32FImage::new(w_u32, h_u32);
    let dst: &mut [[f32; 4]] = &mut out.as_mut().as_chunks_mut::<4>().0[..count];
    let (sum_t, sum_sq_t, cnt_t): ([f64; 3], [f64; 3], usize) = dst
        .par_chunks_mut(row_len)
        .zip(src_px.par_chunks(row_len))
        .fold(
            || ([0.0; 3], [0.0; 3], 0_usize),
            |mut acc: ([f64; 3], [f64; 3], usize),
             (d_row, s_row): (&mut [[f32; 4]], &[[f32; 4]])| {
                let mut r_sum: [f64; 3] = [0.0; 3];
                let mut r_sq: [f64; 3] = [0.0; 3];
                let mut r_cnt: usize = 0;
                for (d, &raw) in d_row.iter_mut().zip(s_row.iter()) {
                    let p: [f32; 4] = sanitize_pixel(raw);
                    if p[3] > 1.0e-4 {
                        let lab: [f32; 3] = ColorMath::linear_to_oklab([
                            p[0].max(0.0),
                            p[1].max(0.0),
                            p[2].max(0.0),
                        ]);
                        *d = [lab[0], lab[1], lab[2], p[3]];
                        let l0: f64 = f64::from(lab[0]);
                        let l1: f64 = f64::from(lab[1]);
                        let l2: f64 = f64::from(lab[2]);
                        r_sum[0] += l0;
                        r_sum[1] += l1;
                        r_sum[2] += l2;
                        r_sq[0] += l0 * l0;
                        r_sq[1] += l1 * l1;
                        r_sq[2] += l2 * l2;
                        r_cnt += 1;
                    } else {
                        *d = p;
                    }
                }
                acc.0[0] += r_sum[0];
                acc.0[1] += r_sum[1];
                acc.0[2] += r_sum[2];
                acc.1[0] += r_sq[0];
                acc.1[1] += r_sq[1];
                acc.1[2] += r_sq[2];
                acc.2 += r_cnt;
                acc
            },
        )
        .reduce(
            || ([0.0; 3], [0.0; 3], 0_usize),
            |a: ([f64; 3], [f64; 3], usize), b: ([f64; 3], [f64; 3], usize)| {
                (
                    [a.0[0] + b.0[0], a.0[1] + b.0[1], a.0[2] + b.0[2]],
                    [a.1[0] + b.1[0], a.1[1] + b.1[1], a.1[2] + b.1[2]],
                    a.2 + b.2,
                )
            },
        );
    if cnt_t == 0 {
        return out;
    }
    let inv_nt: f64 = 1.0 / cnt_t as f64;
    let mut mu_t: [f64; 3] = [0.0; 3];
    let mut std_t: [f64; 3] = [0.0; 3];
    for c in 0..3 {
        let m: f64 = sum_t[c] * inv_nt;
        let var: f64 = (sum_sq_t[c] * inv_nt - m * m).max(0.0);
        mu_t[c] = m;
        std_t[c] = var.sqrt();
    }
    let scale: [f64; 3] = [0, 1, 2].map(|c: usize| {
        if std_t[c] > 1.0e-4 {
            (std_r[c] / std_t[c]).clamp(0.25, 4.0)
        } else {
            1.0
        }
    });
    if s >= 1.0 {
        dst.par_chunks_mut(row_len)
            .for_each(|d_row: &mut [[f32; 4]]| {
                for d in d_row.iter_mut() {
                    if d[3] <= 1.0e-4 {
                        continue;
                    }
                    let mapped_lab: [f32; 3] = [
                        (mu_r[0] + (f64::from(d[0]) - mu_t[0]) * scale[0]).clamp(0.0, 1.0e4) as f32,
                        (mu_r[1] + (f64::from(d[1]) - mu_t[1]) * scale[1]).clamp(-1.0e4, 1.0e4)
                            as f32,
                        (mu_r[2] + (f64::from(d[2]) - mu_t[2]) * scale[2]).clamp(-1.0e4, 1.0e4)
                            as f32,
                    ];
                    let rgb: [f32; 3] = ColorMath::oklab_to_linear(mapped_lab);
                    *d = [
                        if rgb[0].is_finite() {
                            rgb[0].clamp(0.0, MAX_FINITE_CHANNEL)
                        } else {
                            0.0
                        },
                        if rgb[1].is_finite() {
                            rgb[1].clamp(0.0, MAX_FINITE_CHANNEL)
                        } else {
                            0.0
                        },
                        if rgb[2].is_finite() {
                            rgb[2].clamp(0.0, MAX_FINITE_CHANNEL)
                        } else {
                            0.0
                        },
                        d[3],
                    ];
                }
            });
    } else {
        let inv_s: f32 = 1.0 - s;
        dst.par_chunks_mut(row_len)
            .zip(src_px.par_chunks(row_len))
            .for_each(|(d_row, s_row): (&mut [[f32; 4]], &[[f32; 4]])| {
                for (d, &raw) in d_row.iter_mut().zip(s_row.iter()) {
                    if d[3] <= 1.0e-4 {
                        continue;
                    }
                    let p: [f32; 4] = sanitize_pixel(raw);
                    let mapped_lab: [f32; 3] = [
                        (mu_r[0] + (f64::from(d[0]) - mu_t[0]) * scale[0]).clamp(0.0, 1.0e4) as f32,
                        (mu_r[1] + (f64::from(d[1]) - mu_t[1]) * scale[1]).clamp(-1.0e4, 1.0e4)
                            as f32,
                        (mu_r[2] + (f64::from(d[2]) - mu_t[2]) * scale[2]).clamp(-1.0e4, 1.0e4)
                            as f32,
                    ];
                    let rgb: [f32; 3] = ColorMath::oklab_to_linear(mapped_lab);
                    let mr: f32 = if rgb[0].is_finite() {
                        rgb[0].clamp(0.0, MAX_FINITE_CHANNEL)
                    } else {
                        p[0]
                    };
                    let mg: f32 = if rgb[1].is_finite() {
                        rgb[1].clamp(0.0, MAX_FINITE_CHANNEL)
                    } else {
                        p[1]
                    };
                    let mb: f32 = if rgb[2].is_finite() {
                        rgb[2].clamp(0.0, MAX_FINITE_CHANNEL)
                    } else {
                        p[2]
                    };
                    *d = [
                        p[0] * inv_s + mr * s,
                        p[1] * inv_s + mg * s,
                        p[2] * inv_s + mb * s,
                        p[3],
                    ];
                }
            });
    }
    out
}
