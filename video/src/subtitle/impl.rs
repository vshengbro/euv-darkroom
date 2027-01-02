use super::*;

/// Inherent implementation of [`SubtitleCue`].
impl SubtitleCue {
    /// Creates a new timed subtitle cue with default style name and no override.
    ///
    /// # Arguments
    /// - `u64` - Unique cue identifier.
    /// - `f64` - Inclusive start time in seconds.
    /// - `f64` - Exclusive end time in seconds.
    /// - `String` - UTF-8 subtitle text.
    ///
    /// # Returns
    /// - `Self` - Initialized subtitle cue.
    pub fn new(id: u64, start_sec: f64, end_sec: f64, text: String) -> Self {
        Self {
            id,
            start_sec: start_sec.max(0.0),
            end_sec: end_sec.max(start_sec.max(0.0)),
            text,
            style_name: DEFAULT_SUBTITLE_STYLE.to_string(),
            style_override: None,
        }
    }

    /// Borrows the optional per-cue text styling override.
    ///
    /// # Returns
    /// - `Option<&TextStyle>` - Per-cue style override if present.
    pub fn style_override(&self) -> Option<&TextStyle> {
        let Self { style_override, .. } = self;
        style_override.as_ref()
    }
}

/// Inherent implementation of [`SubtitleTrack`].
impl SubtitleTrack {
    /// Creates an empty visible subtitle track with readable bottom-center defaults.
    ///
    /// # Arguments
    /// - `u64` - Unique track identifier.
    /// - `String` - Track display label.
    ///
    /// # Returns
    /// - `Self` - Initialized subtitle track.
    pub fn new(id: u64, name: String) -> Self {
        let mut style: TextStyle = TextStyle::default();
        style
            .set_font_size(32)
            .set_pos_x(0.5)
            .set_pos_y(0.86)
            .set_stroke_px(2)
            .set_bg_color([0.0, 0.0, 0.0, 0.55]);
        Self {
            id,
            name,
            visible: true,
            style,
            cues: Vec::new(),
        }
    }

    /// Returns all cues active at timeline timestamp `time_sec`.
    ///
    /// # Arguments
    /// - `f64` - Timeline timestamp in seconds.
    ///
    /// # Returns
    /// - `Vec<&SubtitleCue>` - Active subtitle cues covering `time_sec`.
    pub fn active_cues_at(&self, time_sec: f64) -> Vec<&SubtitleCue> {
        self.get_cues()
            .iter()
            .filter(|c: &&SubtitleCue| time_sec >= c.get_start_sec() && time_sec < c.get_end_sec())
            .collect()
    }
}

/// Inherent implementation of [`SubtitleIo`].
impl SubtitleIo {
    /// Detects the likely [`SubtitleFormat`] from subtitle document headers and syntax.
    ///
    /// # Arguments
    /// - `&str` - Raw UTF-8 subtitle file contents.
    ///
    /// # Returns
    /// - `SubtitleFormat` - Detected format (`Vtt`, `Ass`, or `Srt`).
    pub fn detect_format(content: &str) -> SubtitleFormat {
        detect_subtitle_format_impl(content)
    }

    /// Parses subtitle cues from SRT, WebVTT or ASS text.
    ///
    /// # Arguments
    /// - `&str` - Raw UTF-8 subtitle text.
    /// - `SubtitleFormat` - Subtitle format to parse.
    ///
    /// # Returns
    /// - `Result<Vec<SubtitleCue>, String>` - Time-sorted parsed subtitle cues.
    pub fn parse(content: &str, format: SubtitleFormat) -> Result<Vec<SubtitleCue>, String> {
        parse_subtitles_impl(content, format)
    }

    /// Serializes subtitle cues into SRT, WebVTT or ASS text.
    ///
    /// # Arguments
    /// - `&[SubtitleCue]` - Subtitle cues to serialize.
    /// - `SubtitleFormat` - Target output format.
    ///
    /// # Returns
    /// - `String` - Formatted UTF-8 subtitle file content.
    pub fn serialize(cues: &[SubtitleCue], format: SubtitleFormat) -> String {
        serialize_subtitles_impl(cues, format)
    }
}
