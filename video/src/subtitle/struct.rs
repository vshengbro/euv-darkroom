use super::*;

/// Stateless subtitle parser, format detector and serializer for SRT, WebVTT and ASS.
pub struct SubtitleIo;

/// One timed subtitle cue on a [`SubtitleTrack`].
#[derive(Clone, Data, Debug, Deserialize, PartialEq, Serialize)]
pub struct SubtitleCue {
    /// Stable cue identifier.
    #[get(type(copy))]
    pub(crate) id: u64,
    /// Inclusive cue start timestamp on the timeline in seconds.
    #[get(type(copy))]
    pub(crate) start_sec: f64,
    /// Exclusive cue end timestamp on the timeline in seconds.
    #[get(type(copy))]
    pub(crate) end_sec: f64,
    /// UTF-8 multi-line subtitle text payload.
    pub(crate) text: String,
    /// Style name (used when round-tripping ASS dialogue styles).
    #[serde(default)]
    pub(crate) style_name: String,
    /// Optional per-cue styling override replacing track defaults during burn-in.
    #[get(skip)]
    #[serde(default)]
    pub(crate) style_override: Option<TextStyle>,
}

/// Dedicated subtitle track rendered over composited timeline frames.
#[derive(Clone, Data, Debug, Deserialize, PartialEq, Serialize)]
pub struct SubtitleTrack {
    /// Stable subtitle track identifier.
    #[get(type(copy))]
    pub(crate) id: u64,
    /// User-visible track label.
    pub(crate) name: String,
    /// Whether cues on this track are burned into rendered frames.
    #[get(type(copy))]
    pub(crate) visible: bool,
    /// Default visual styling for cues without per-cue overrides.
    pub(crate) style: TextStyle,
    /// Time-sorted subtitle cues belonging to this track.
    pub(crate) cues: Vec<SubtitleCue>,
}
