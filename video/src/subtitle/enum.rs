use super::*;

/// Supported subtitle container formats for import, export and timeline burn-in.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub enum SubtitleFormat {
    /// SubRip `.srt` format.
    #[default]
    Srt,
    /// W3C WebVTT `.vtt` format.
    Vtt,
    /// Advanced SubStation Alpha `.ass` / `.ssa` format.
    Ass,
}
