use super::*;

/// Editable single-source cut. A pending first key is separate from the rendered path.
pub(crate) struct Plan {
    pub(crate) source: String,
    pub(crate) start: f64,
    pub(crate) end: Option<f64>,
    pub(crate) head: f64,
    pub(crate) effect: movie::EffectMix,
    pub(crate) crop: String,
    pub(crate) mask: Option<movie::EffectMask>,
    pub(crate) audio: movie::ClipAudio,
}
