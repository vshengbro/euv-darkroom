use super::*;

/// An open end selects the rest of a file without guessing its duration.
#[derive(Clone, Copy)]
pub(super) struct Timing {
    pub(super) start: f64,
    pub(super) end: Option<f64>,
    pub(super) head: f64,
}

/// Publish the requested timestamp and slider position only after decoding succeeds.
#[derive(Clone, Copy)]
pub(super) struct FrameSeek {
    pub(super) time: f64,
    pub(super) position: Option<f32>,
}

/// Only a multi-frame filter depends on the trim as well as the playhead.
#[derive(PartialEq)]
pub(super) struct FrameKey {
    pub(super) source: String,
    pub(super) time: Option<f64>,
    pub(super) window: Option<(f64, Option<f64>)>,
    pub(super) effect: movie::MovieEffect,
    pub(super) strength: String,
    pub(super) crop: String,
    pub(super) mask: String,
    pub(super) feather: String,
    pub(super) outside: bool,
}

/// Local clip controls, isolated from document transactions and photo previews.
#[derive(Clone, Copy)]
pub(crate) struct Cut {
    pub(super) source: Signal<String>,
    pub(super) project: Signal<String>,
    pub(super) start: Signal<String>,
    pub(super) end: Signal<String>,
    pub(super) effect: Signal<movie::MovieEffect>,
    pub(super) strength: Signal<String>,
    /// Strength keys are independent of the spatial mask and crop.
    pub(super) levels: Signal<Vec<movie::StrengthKey>>,
    pub(super) crop: Signal<String>,
    pub(super) mask: Signal<String>,
    pub(super) feather: Signal<String>,
    pub(super) outside: Signal<bool>,
    pub(super) motion: Signal<Option<movie::EffectMask>>,
    pub(super) mute: Signal<bool>,
    /// Independent sound fields so editing a mix never invalidates the current frame.
    pub(super) volume: Signal<String>,
    pub(super) fade_in: Signal<String>,
    pub(super) fade_out: Signal<String>,
    pub(super) position: Signal<f32>,
    /// Last successfully decoded step when a normalized position has no denominator.
    pub(super) open_head: Signal<Option<f64>>,
    pub(super) source_info: Signal<Option<(String, movie::Probe)>>,
    pub(crate) preview: Signal<Option<ImageBuffer>>,
    pub(super) region: Signal<Option<(View, u32, u32)>>,
    pub(crate) drag: Signal<Option<(Point, Point)>>,
}
