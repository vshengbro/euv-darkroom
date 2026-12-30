use super::*;

/// Either a constant contribution or a source-time strength track.
#[derive(Clone, PartialEq)]
pub(crate) enum Intensity {
    /// Original preset format, with an optional static percentage.
    Fixed(u8),
    /// Sorted keys, including a single editable anchor.
    Track(Vec<StrengthKey>),
}

/// Timing shared by all legs of a fixed-size mask path.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum MotionCurve {
    /// Constant speed along each segment.
    Linear,
    /// Cosine ease-in and ease-out at each key.
    Smooth,
    /// Switch to the next position on its frame.
    Hold,
}

/// Supported single-output media formats.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum OutputKind {
    /// MPEG-4 video with optional audio.
    Mp4,
    /// One lossless PNG preview frame.
    Png,
}
