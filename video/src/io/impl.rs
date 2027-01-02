use super::*;

/// Inherent implementation of [`MediaProbe`].
impl MediaProbe {
    /// Returns the reported frame rate if known.
    ///
    /// # Returns
    /// `Option<f64>` - Frame rate in fps.
    pub fn fps(&self) -> Option<f64> {
        let Self { fps, .. } = self;
        *fps
    }

    /// Returns the reported media duration in seconds if known.
    ///
    /// # Returns
    /// `Option<f64>` - Duration in seconds.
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
    /// `&mut Self` - Mutable reference for chaining.
    pub fn set_range(&mut self, start_sec: Option<f64>, end_sec: Option<f64>) -> &mut Self {
        self.start_sec = start_sec;
        self.end_sec = end_sec;
        self
    }

    /// Returns the optional export start timestamp.
    ///
    /// # Returns
    /// `Option<f64>` - Start time in seconds.
    pub fn start_sec(&self) -> Option<f64> {
        let Self { start_sec, .. } = self;
        *start_sec
    }

    /// Returns the optional export end timestamp.
    ///
    /// # Returns
    /// `Option<f64>` - End time in seconds.
    pub fn end_sec(&self) -> Option<f64> {
        let Self { end_sec, .. } = self;
        *end_sec
    }
}

/// Inherent implementation of [`VideoIo`].
impl VideoIo {
    /// Probes dimensions, frame rate, duration and audio stream presence of a local video file.
    ///
    /// # Arguments
    /// - `&str` - Local file path.
    ///
    /// # Returns
    /// `Result<MediaProbe, String>` - Technical stream metadata or error.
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
    /// `Result<Rgba32FImage, String>` - Linear straight-alpha frame.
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
    /// `Result<Vec<Vec<u8>>, String>` - Encoded PNG bytes per frame.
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
    /// `String` - Complete audio filter graph string, or empty if no audible clips overlap.
    #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
    #[cfg(not(target_env = "ohos"))]
    pub fn audio_filter_graph(project: &TimelineProject, start_sec: f64, end_sec: f64) -> String {
        audio_filter_graph_impl(project, start_sec, end_sec)
    }

    /// Exports the full rendered timeline (including all Video PS, multi-track, masks & transitions) to disk.
    ///
    /// # Arguments
    /// - `&mut VideoSession` - Active timeline session.
    /// - `&str` - Destination video file path (or directory for `VideoCodec::PngSequence`).
    /// - `&VideoExportOptions` - Codec, quality, resolution and time range.
    ///
    /// # Returns
    /// `Result<usize, String>` - Total number of exported video frames.
    pub fn export_to_file(
        session: &mut VideoSession,
        output_path: &str,
        options: &VideoExportOptions,
    ) -> Result<usize, String> {
        export_to_file_impl(session, output_path, options)
    }
}
