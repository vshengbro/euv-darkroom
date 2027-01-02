use super::*;

/// Inherent implementation of [`EncodePreset`].
impl EncodePreset {
    /// Returns the FFmpeg software encoder preset name (`libx264` / `libx265`), or `None` for default.
    ///
    /// # Returns
    /// - `Option<&'static str>` - Preset CLI value when explicitly specified.
    pub fn as_ffmpeg_str(self) -> Option<&'static str> {
        match self {
            Self::Default => None,
            Self::Ultrafast => Some(PRESET_ULTRAFAST),
            Self::Superfast => Some(PRESET_SUPERFAST),
            Self::Veryfast => Some(PRESET_VERYFAST),
            Self::Faster => Some(PRESET_FASTER),
            Self::Fast => Some(PRESET_FAST),
            Self::Medium => Some(PRESET_MEDIUM),
            Self::Slow => Some(PRESET_SLOW),
            Self::Slower => Some(PRESET_SLOWER),
            Self::Veryslow => Some(PRESET_VERYSLOW),
        }
    }

    /// Maps this preset to a numeric SVT-AV1 preset level (`0..=13`, higher is faster).
    ///
    /// # Returns
    /// - `u8` - Numeric SVT-AV1 speed preset.
    pub fn as_svtav1_level(self) -> u8 {
        match self {
            Self::Ultrafast => 12,
            Self::Superfast => 11,
            Self::Veryfast => 10,
            Self::Faster => 9,
            Self::Fast | Self::Default => 8,
            Self::Medium => 6,
            Self::Slow => 4,
            Self::Slower => 3,
            Self::Veryslow => 2,
        }
    }
}

/// Inherent implementation of [`MediaProbe`].
impl MediaProbe {
    /// Returns the reported frame rate if known.
    ///
    /// # Returns
    /// - `Option<f64>` - Frame rate in fps.
    pub fn fps(&self) -> Option<f64> {
        let Self { fps, .. } = self;
        *fps
    }

    /// Returns the reported media duration in seconds if known.
    ///
    /// # Returns
    /// - `Option<f64>` - Duration in seconds.
    pub fn duration_sec(&self) -> Option<f64> {
        let Self { duration_sec, .. } = self;
        *duration_sec
    }
}

/// Default high-quality H.264 export options inheriting project dimensions and fps.
impl Default for VideoExportOptions {
    /// Creates default CRF-18 H.264 export configuration.
    ///
    /// # Returns
    /// - `Self` - Default export options.
    fn default() -> Self {
        Self {
            codec: VideoCodec::H264,
            width: 0,
            height: 0,
            fps: 0.0,
            crf: DEFAULT_EXPORT_CRF,
            audio_bitrate_kbps: DEFAULT_AUDIO_KBPS,
            include_audio: true,
            start_sec: None,
            end_sec: None,
            bit_depth: ExportBitDepth::Bit8,
            hw_accel: HwAccel::Software,
            video_bitrate_kbps: None,
            preset: EncodePreset::Default,
        }
    }
}

/// Inherent implementation of [`VideoExportOptions`].
impl VideoExportOptions {
    /// Sets an explicit inclusive/exclusive time window for export.
    ///
    /// # Arguments
    /// - `Option<f64>` - Start time in seconds.
    /// - `Option<f64>` - End time in seconds.
    ///
    /// # Returns
    /// - `&mut Self` - Mutable reference for chaining.
    pub fn set_range(&mut self, start_sec: Option<f64>, end_sec: Option<f64>) -> &mut Self {
        self.set_start_sec(start_sec);
        self.set_end_sec(end_sec);
        self
    }

    /// Returns the optional export start timestamp.
    ///
    /// # Returns
    /// - `Option<f64>` - Start time in seconds.
    pub fn start_sec(&self) -> Option<f64> {
        let Self { start_sec, .. } = self;
        *start_sec
    }

    /// Returns the optional export end timestamp.
    ///
    /// # Returns
    /// - `Option<f64>` - End time in seconds.
    pub fn end_sec(&self) -> Option<f64> {
        let Self { end_sec, .. } = self;
        *end_sec
    }

    /// Returns the optional explicit video bitrate target in kbps.
    ///
    /// # Returns
    /// - `Option<u32>` - Target video bitrate in kbps when configured.
    pub fn video_bitrate_kbps(&self) -> Option<u32> {
        let Self {
            video_bitrate_kbps, ..
        } = self;
        *video_bitrate_kbps
    }

    /// Builds a [`VideoExportOptions`] configuration from a one-click commercial [`DeliveryPreset`].
    ///
    /// # Arguments
    /// - `DeliveryPreset` - Broadcast, cinema or social delivery preset.
    ///
    /// # Returns
    /// - `Self` - Pre-configured export options matching the delivery specification.
    pub fn from_preset(preset: DeliveryPreset) -> Self {
        preset.to_export_options()
    }
}

/// Inherent implementation of [`DeliveryPreset`].
impl DeliveryPreset {
    /// Converts this delivery preset into a complete [`VideoExportOptions`] specification.
    ///
    /// # Returns
    /// - `VideoExportOptions` - Configured codec, resolution, fps, bit depth, bitrate and preset.
    pub fn to_export_options(self) -> VideoExportOptions {
        let mut opts: VideoExportOptions = VideoExportOptions::default();
        match self {
            Self::YouTube4K => {
                opts.set_codec(VideoCodec::H265)
                    .set_width(3840)
                    .set_height(2160)
                    .set_fps(60.0)
                    .set_crf(18)
                    .set_bit_depth(ExportBitDepth::Bit10)
                    .set_audio_bitrate_kbps(320)
                    .set_video_bitrate_kbps(Some(45_000))
                    .set_preset(EncodePreset::Medium)
                    .set_hw_accel(HwAccel::Auto)
                    .set_include_audio(true);
            }
            Self::VerticalReel9x16 => {
                opts.set_codec(VideoCodec::H264)
                    .set_width(1080)
                    .set_height(1920)
                    .set_fps(30.0)
                    .set_crf(19)
                    .set_bit_depth(ExportBitDepth::Bit8)
                    .set_audio_bitrate_kbps(192)
                    .set_video_bitrate_kbps(Some(12_000))
                    .set_preset(EncodePreset::Fast)
                    .set_hw_accel(HwAccel::Auto)
                    .set_include_audio(true);
            }
            Self::CinemaProRes => {
                opts.set_codec(VideoCodec::ProRes)
                    .set_width(1920)
                    .set_height(1080)
                    .set_fps(24.0)
                    .set_crf(0)
                    .set_bit_depth(ExportBitDepth::Bit10)
                    .set_audio_bitrate_kbps(384)
                    .set_video_bitrate_kbps(None)
                    .set_preset(EncodePreset::Default)
                    .set_hw_accel(HwAccel::Software)
                    .set_include_audio(true);
            }
            Self::WebFast1080p => {
                opts.set_codec(VideoCodec::H264)
                    .set_width(1920)
                    .set_height(1080)
                    .set_fps(30.0)
                    .set_crf(21)
                    .set_bit_depth(ExportBitDepth::Bit8)
                    .set_audio_bitrate_kbps(192)
                    .set_video_bitrate_kbps(Some(8_000))
                    .set_preset(EncodePreset::Veryfast)
                    .set_hw_accel(HwAccel::Auto)
                    .set_include_audio(true);
            }
        }
        opts
    }
}

/// Inherent implementation of [`StreamingDecoder`].
impl StreamingDecoder {
    /// Opens a persistent FFmpeg rawvideo pipe starting at `start_sec` and decoding at `fps`.
    ///
    /// # Arguments
    /// - `&str` - Local video container path.
    /// - `f64` - Initial seek timestamp in seconds.
    /// - `f64` - Output stream frame rate in fps.
    /// - `Option<(u32, u32)>` - Optional target `(width, height)` scaling dimensions.
    ///
    /// # Returns
    /// - `Result<Self, String>` - Open persistent streaming decoder or error.
    pub fn open(
        path: &str,
        start_sec: f64,
        fps: f64,
        target_dims: Option<(u32, u32)>,
    ) -> Result<Self, String> {
        streaming_decoder_open_impl(path, start_sec, fps, target_dims)
    }

    /// Reads and decodes the next sequential frame from the open FFmpeg pipe.
    ///
    /// # Returns
    /// - `Result<Option<Rgba32FImage>, String>` - Next linear frame or `None` on end-of-stream.
    pub fn next_frame(&mut self) -> Result<Option<Rgba32FImage>, String> {
        streaming_decoder_next_impl(self)
    }

    /// Decodes the frame at `time_sec`, advancing sequentially without spawning when forward and near.
    ///
    /// # Arguments
    /// - `f64` - Target source timestamp in seconds.
    ///
    /// # Returns
    /// - `Result<Rgba32FImage, String>` - Decoded linear RGBA32F frame.
    pub fn decode_at(&mut self, time_sec: f64) -> Result<Rgba32FImage, String> {
        let arc: Arc<Rgba32FImage> = streaming_decoder_decode_at_impl(self, time_sec)?;
        Ok(Arc::as_ref(&arc).clone())
    }

    /// Decodes the frame at `time_sec` returning a shared zero-copy [`Arc<Rgba32FImage>`].
    ///
    /// # Arguments
    /// - `f64` - Target source timestamp in seconds.
    ///
    /// # Returns
    /// - `Result<Arc<Rgba32FImage>, String>` - Shared decoded linear RGBA32F frame.
    pub fn decode_at_arc(&mut self, time_sec: f64) -> Result<Arc<Rgba32FImage>, String> {
        streaming_decoder_decode_at_impl(self, time_sec)
    }

    /// Re-opens the underlying persistent FFmpeg pipe at a new `start_sec` timestamp.
    ///
    /// # Arguments
    /// - `f64` - New seek position in seconds.
    ///
    /// # Returns
    /// - `Result<(), String>` - Success or spawn error.
    pub fn reset_to(&mut self, start_sec: f64) -> Result<(), String> {
        streaming_decoder_reset_impl(self, start_sec)
    }

    /// Closes any active FFmpeg child process associated with this decoder.
    pub fn close(&mut self) {
        streaming_decoder_close_impl(self);
    }
}

/// Ensures open FFmpeg streaming decoder child processes and pool permits are cleanly released on drop.
impl Drop for StreamingDecoder {
    /// Releases any active pool lease permit and reaps the persistent FFmpeg child process.
    fn drop(&mut self) {
        streaming_decoder_release_lease_on_drop(self);
        self.close();
    }
}

/// Default bounded thread-safe [`StreamingDecoderPool`] holding up to 8 decoders.
impl Default for StreamingDecoderPool {
    /// Creates an empty pool bounded to the default maximum of 8 decoders.
    ///
    /// # Returns
    /// - `Self` - Default thread-safe streaming decoder pool.
    fn default() -> Self {
        Self::new(MAX_ACTIVE_STREAMS)
    }
}

/// Inherent implementation of [`StreamingDecoderPool`].
impl StreamingDecoderPool {
    /// Creates an empty thread-safe [`StreamingDecoderPool`] bounded to `max_decoders` (`>= 1`).
    ///
    /// # Arguments
    /// - `usize` - Maximum concurrent/idle pooled FFmpeg decoders (`>= 1`).
    ///
    /// # Returns
    /// - `Self` - Thread-safe bounded streaming decoder pool.
    pub fn new(max_decoders: usize) -> Self {
        streaming_pool_new_impl(max_decoders)
    }

    /// Returns the configured maximum pooled decoder bound.
    ///
    /// # Returns
    /// - `usize` - Maximum pooled decoders (`>= 1`).
    pub fn get_max_decoders(&self) -> usize {
        let Self { inner } = self;
        inner.max_decoders
    }

    /// Returns the number of warm decoders currently parked in the idle pool.
    ///
    /// # Returns
    /// - `usize` - Idle pooled decoder count.
    pub fn idle_count(&self) -> usize {
        let Self { inner } = self;
        inner.idle_count.load(Ordering::Acquire)
    }

    /// Returns the number of decoders currently leased out to active callers.
    ///
    /// # Returns
    /// - `usize` - Active checked-out lease count.
    pub fn active_leases(&self) -> usize {
        let Self { inner } = self;
        inner.active_leases.load(Ordering::Acquire)
    }

    /// Returns the peak simultaneous checked-out lease count observed on this pool.
    ///
    /// # Returns
    /// - `usize` - Peak concurrent lease high-water mark.
    pub fn peak_active_leases(&self) -> usize {
        let Self { inner } = self;
        inner.peak_active_leases.load(Ordering::Relaxed)
    }

    /// Returns cumulative FFmpeg stream process spawns performed through this pool.
    ///
    /// # Returns
    /// - `u64` - Total spawns.
    pub fn total_spawns(&self) -> u64 {
        let Self { inner } = self;
        inner.spawns.load(Ordering::Relaxed)
    }

    /// Returns cumulative warm decoder checkouts served without spawning a new FFmpeg child.
    ///
    /// # Returns
    /// - `u64` - Total warm reuses.
    pub fn total_reuses(&self) -> u64 {
        let Self { inner } = self;
        inner.reuses.load(Ordering::Relaxed)
    }

    /// Returns cumulative idle decoder evictions executed to honor bounds or idle-age limits.
    ///
    /// # Returns
    /// - `u64` - Total evictions.
    pub fn total_evictions(&self) -> u64 {
        let Self { inner } = self;
        inner.evictions.load(Ordering::Relaxed)
    }

    /// Leases a warm reusable [`StreamingDecoder`] keyed by `(canonical_path, width, height)` or opens a new pipe outside the pool lock.
    ///
    /// # Arguments
    /// - `&str` - Source media file path.
    /// - `u32` - Target width in pixels.
    /// - `u32` - Target height in pixels.
    /// - `f64` - Target stream frame rate in fps.
    /// - `f64` - Target seek timestamp in seconds.
    ///
    /// # Returns
    /// - `Result<StreamingDecoder, String>` - Checked-out streaming decoder or error.
    pub fn lease(
        &self,
        path: &str,
        width: u32,
        height: u32,
        fps: f64,
        start_sec: f64,
    ) -> Result<StreamingDecoder, String> {
        streaming_pool_lease_impl(self, path, width, height, fps, start_sec)
    }

    /// Returns a previously leased [`StreamingDecoder`] back to the idle pool for reuse.
    ///
    /// # Arguments
    /// - `StreamingDecoder` - Warm streaming decoder to return.
    pub fn release(&self, decoder: StreamingDecoder) {
        streaming_pool_release_impl(self, decoder);
    }

    /// Decodes a frame lock-free from a pooled persistent decoder for `(canonical_path, width, height)`.
    ///
    /// # Arguments
    /// - `&str` - Source video file path.
    /// - `f64` - Source timestamp in seconds.
    /// - `f64` - Playback frame rate in fps.
    /// - `u32` - Target width in pixels.
    /// - `u32` - Target height in pixels.
    ///
    /// # Returns
    /// - `Result<Arc<Rgba32FImage>, String>` - Shared decoded linear RGBA32F frame.
    pub fn decode_frame(
        &self,
        path: &str,
        time_sec: f64,
        fps: f64,
        width: u32,
        height: u32,
    ) -> Result<Arc<Rgba32FImage>, String> {
        streaming_pool_decode_frame_impl(self, path, time_sec, fps, width, height)
    }

    /// Evicts oldest idle decoders until at most `max_idle_keep` remain resident.
    ///
    /// # Arguments
    /// - `usize` - Maximum idle decoders to retain.
    ///
    /// # Returns
    /// - `usize` - Number of idle decoders evicted and closed.
    pub fn evict_idle(&self, max_idle_keep: usize) -> usize {
        streaming_pool_evict_idle_impl(self, max_idle_keep)
    }

    /// Evicts idle decoders that have remained unused for at least `max_age_ms` milliseconds.
    ///
    /// # Arguments
    /// - `u64` - Idle age threshold in milliseconds.
    ///
    /// # Returns
    /// - `usize` - Number of idle decoders evicted and closed.
    pub fn evict_idle_older_than(&self, max_age_ms: u64) -> usize {
        streaming_pool_evict_older_than_impl(self, max_age_ms)
    }

    /// Closes and drops every idle pooled decoder cleanly outside the pool lock.
    ///
    /// # Returns
    /// - `usize` - Number of idle decoders closed.
    pub fn close_all(&self) -> usize {
        streaming_pool_close_all_impl(self)
    }
}

/// Inherent implementation of [`AudioMixItem`].
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
impl AudioMixItem {
    /// Returns the optional owning audio track ID for sidechain routing.
    ///
    /// # Returns
    /// - `Option<u64>` - Audio track ID if sourced from an audio track.
    pub(crate) fn track_id(&self) -> Option<u64> {
        let Self { track_id, .. } = self;
        *track_id
    }

    /// Borrows the optional animated volume keyframe track.
    ///
    /// # Returns
    /// - `Option<&KeyframeTrack>` - Animated volume keyframes when present.
    pub(crate) fn volume_track(&self) -> Option<&KeyframeTrack> {
        let Self { volume_track, .. } = self;
        volume_track.as_ref()
    }
}

/// Inherent implementation of [`VideoIo`].
impl VideoIo {
    /// Converts an 8-bit sRGB channel value to linear `f32` using a cached `OnceLock` lookup table.
    ///
    /// # Arguments
    /// - `u8` - Display sRGB byte (`0..=255`).
    ///
    /// # Returns
    /// - `f32` - Exact linear light sample in `0.0..=1.0`.
    pub fn srgb_u8_to_linear_fast(value: u8) -> f32 {
        srgb_u8_to_linear_lut()[usize::from(value)]
    }

    /// Converts a linear light sample in `[0, 1]` to 8-bit sRGB via a cached `OnceLock` lookup table.
    ///
    /// # Arguments
    /// - `f32` - Linear RGB channel value.
    ///
    /// # Returns
    /// - `u8` - Quantized 8-bit sRGB byte.
    pub fn linear_to_srgb_u8_fast(value: f32) -> u8 {
        let clamped: f32 = value.clamp(0.0, 1.0);
        let idx: usize = (clamped * LINEAR_U8_LUT_MAX as f32 + 0.5) as usize;
        linear_to_srgb_u8_lut()[idx.min(LINEAR_U8_LUT_MAX)]
    }

    /// Converts a linear light sample in `[0, 1]` to 16-bit sRGB via fast branch + `OnceLock` interpolated LUT.
    ///
    /// # Arguments
    /// - `f32` - Linear RGB channel value.
    ///
    /// # Returns
    /// - `u16` - Quantized 16-bit sRGB sample (`0..=65535`).
    pub fn linear_to_srgb_u16_fast(value: f32) -> u16 {
        linear_to_srgb_u16_fast_impl(value)
    }

    /// Converts packed 8-bit RGBA raw bytes into a linear [`Rgba32FImage`] in parallel using `OnceLock` LUTs.
    ///
    /// # Arguments
    /// - `&[u8]` - Tightly packed 8-bit RGBA byte slice of length `width * height * 4`.
    /// - `u32` - Frame width in pixels.
    /// - `u32` - Frame height in pixels.
    ///
    /// # Returns
    /// - `Result<Rgba32FImage, String>` - Decoded linear RGBA32F image or length mismatch error.
    pub fn rgba_u8_to_linear_image(
        raw: &[u8],
        width: u32,
        height: u32,
    ) -> Result<Rgba32FImage, String> {
        rgba_u8_to_linear_image_impl(raw, width, height)
    }

    /// Converts a linear [`Rgba32FImage`] into packed 8-bit sRGB RGBA bytes in parallel using `OnceLock` LUTs.
    ///
    /// # Arguments
    /// - `&Rgba32FImage` - Linear RGBA32F frame.
    ///
    /// # Returns
    /// - `Vec<u8>` - Packed 8-bit RGBA bytes ready for FFmpeg rawvideo pipe input.
    pub fn linear_image_to_rgba_u8(image: &Rgba32FImage) -> Vec<u8> {
        linear_image_to_rgba_u8_impl(image)
    }

    /// Converts a linear [`Rgba32FImage`] into packed 16-bit RGB (`rgb48le`) bytes for 10-bit/HDR export pipes.
    ///
    /// # Arguments
    /// - `&Rgba32FImage` - Linear RGBA32F frame.
    /// - `bool` - True to encode PQ ST.2084 HDR transfer, false for 16-bit sRGB transfer.
    ///
    /// # Returns
    /// - `Vec<u8>` - Packed little-endian `rgb48le` bytes (`width * height * 6`).
    pub fn linear_image_to_rgb48le(image: &Rgba32FImage, hdr_pq: bool) -> Vec<u8> {
        linear_image_to_rgb48le_impl(image, hdr_pq)
    }

    /// Resolves the concrete FFmpeg video encoder name for `(codec, hw_accel, bit_depth)` with software fallback.
    ///
    /// # Arguments
    /// - `VideoCodec` - Target delivery codec.
    /// - `HwAccel` - Preferred hardware acceleration backend.
    /// - `ExportBitDepth` - Target bit depth and HDR mode.
    ///
    /// # Returns
    /// - `&'static str` - Selected FFmpeg encoder name.
    pub fn resolve_video_encoder(
        codec: VideoCodec,
        hw_accel: HwAccel,
        bit_depth: ExportBitDepth,
    ) -> &'static str {
        resolve_video_encoder_impl(codec, hw_accel, bit_depth)
    }

    /// Probes dimensions, frame rate, duration and audio stream presence of a local video file.
    ///
    /// # Arguments
    /// - `&str` - Local file path.
    ///
    /// # Returns
    /// - `Result<MediaProbe, String>` - Technical stream metadata or error.
    pub fn probe_file(path: &str) -> Result<MediaProbe, String> {
        probe_file_impl(path)
    }

    /// Decodes a single linear RGBA32F frame from a local video file at `time_sec`.
    ///
    /// # Arguments
    /// - `&str` - Local video path.
    /// - `f64` - Source timestamp in seconds.
    /// - `Option<(u32, u32)>` - Optional target `(width, height)` scaling.
    ///
    /// # Returns
    /// - `Result<Rgba32FImage, String>` - Linear straight-alpha frame.
    pub fn decode_frame_from_file(
        path: &str,
        time_sec: f64,
        target_dims: Option<(u32, u32)>,
    ) -> Result<Rgba32FImage, String> {
        decode_frame_impl(path, time_sec, target_dims)
    }

    /// Renders every frame in the export range as encoded PNG byte buffers (cross-platform).
    ///
    /// # Arguments
    /// - `&mut VideoSession` - Session containing the timeline to render.
    /// - `&VideoExportOptions` - Export range, fps and dimensions.
    ///
    /// # Returns
    /// - `Result<Vec<Vec<u8>>, String>` - Encoded PNG bytes per frame.
    pub fn render_png_sequence(
        session: &mut VideoSession,
        options: &VideoExportOptions,
    ) -> Result<Vec<Vec<u8>>, String> {
        render_png_sequence_impl(session, options)
    }

    /// Builds the FFmpeg `-filter_complex` audio mixing graph string for a timeline window.
    ///
    /// # Arguments
    /// - `&TimelineProject` - Timeline project containing video and audio tracks.
    /// - `f64` - Export window start in seconds.
    /// - `f64` - Export window end in seconds.
    ///
    /// # Returns
    /// - `String` - Complete audio filter graph string, or empty if no audible clips overlap.
    #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
    #[cfg(not(target_env = "ohos"))]
    pub fn audio_filter_graph(project: &TimelineProject, start_sec: f64, end_sec: f64) -> String {
        audio_filter_graph_impl(project, start_sec, end_sec)
    }

    /// Exports the full rendered timeline (including all Video PS, multi-track, masks, subtitles & audio DSP) to disk.
    ///
    /// # Arguments
    /// - `&mut VideoSession` - Active timeline session.
    /// - `&str` - Destination file path (or directory for `VideoCodec::PngSequence`).
    /// - `&VideoExportOptions` - Codec, quality, HDR bit depth, hardware accel, resolution and time range.
    ///
    /// # Returns
    /// - `Result<usize, String>` - Total number of exported video frames (or `1` for audio-only exports).
    pub fn export_to_file(
        session: &mut VideoSession,
        output_path: &str,
        options: &VideoExportOptions,
    ) -> Result<usize, String> {
        export_to_file_with_progress_impl(
            session,
            output_path,
            options,
            |_: VideoExportProgress| true,
        )
    }

    /// Exports the rendered timeline while invoking `on_progress` after every frame with cancellation support.
    ///
    /// # Arguments
    /// - `&mut VideoSession` - Active timeline session.
    /// - `&str` - Destination file path (or directory for `VideoCodec::PngSequence`).
    /// - `&VideoExportOptions` - Export configuration.
    /// - `F` - Callback receiving [`VideoExportProgress`]; return `false` to cancel and clean up partial output.
    ///
    /// # Returns
    /// - `Result<usize, String>` - Exported frame count, cancellation error or encode error.
    pub fn export_to_file_with_progress<F>(
        session: &mut VideoSession,
        output_path: &str,
        options: &VideoExportOptions,
        on_progress: F,
    ) -> Result<usize, String>
    where
        F: FnMut(VideoExportProgress) -> bool,
    {
        export_to_file_with_progress_impl(session, output_path, options, on_progress)
    }

    /// Extracts `count` evenly distributed timeline filmstrip thumbnails in a single fast FFmpeg pipe pass.
    ///
    /// # Arguments
    /// - `&str` - Local video file path.
    /// - `usize` - Number of thumbnails to extract (`1..=256`).
    /// - `u32` - Output thumbnail width in pixels.
    /// - `u32` - Output thumbnail height in pixels.
    ///
    /// # Returns
    /// - `Result<Vec<Rgba32FImage>, String>` - Linear RGBA32F thumbnails ready for visual timeline scrubbing.
    pub fn extract_filmstrip(
        path: &str,
        count: usize,
        thumb_width: u32,
        thumb_height: u32,
    ) -> Result<Vec<Rgba32FImage>, String> {
        extract_filmstrip_impl(path, count, thumb_width, thumb_height)
    }

    /// Generates an ultrafast downscaled H.264 editing proxy video file preserving source aspect ratio.
    ///
    /// # Arguments
    /// - `&str` - Source master video path.
    /// - `&str` - Destination proxy `.mp4` path.
    /// - `u32` - Maximum proxy output width in pixels (`64..=1920`).
    ///
    /// # Returns
    /// - `Result<MediaProbe, String>` - Probed metadata of the newly generated proxy file.
    pub fn generate_proxy(
        input_path: &str,
        output_path: &str,
        max_width: u32,
    ) -> Result<MediaProbe, String> {
        generate_proxy_impl(input_path, output_path, max_width)
    }

    /// Transfers the perceptual OKLab color palette (mean and standard deviation) from `reference` onto `target` with adjustable `strength`.
    ///
    /// # Arguments
    /// - `&Rgba32FImage` - Target clip frame to color-match.
    /// - `&Rgba32FImage` - Reference shot frame supplying the target color palette.
    /// - `f32` - Color match blend strength in `0.0..=1.0`.
    ///
    /// # Returns
    /// - `Rgba32FImage` - Shot-matched linear RGBA32F frame preserving target alpha.
    pub fn match_clip_color(
        target: &Rgba32FImage,
        reference: &Rgba32FImage,
        strength: f32,
    ) -> Rgba32FImage {
        match_clip_color_impl(target, reference, strength)
    }
}
