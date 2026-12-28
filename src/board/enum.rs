/// Only an explicit confirmation for this exact request can discard the document.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Pending {
    Open,
    Ser(u32, u32, bool),
    Create(u32, u32),
    Close,
}
/// A session-only choice. Loading another document always resets detection.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ScreenMapping {
    Detect,
    Linear,
    Stretch,
}
/// How the current document should use a newly measured point-source plane.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum StarScope {
    Select,
    Protect,
    Intersect,
    Exclude,
}
/// Immutable settings passed from the inspector to a media worker.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum WaveProfile {
    Luminance([f32; 6], [f32; 6], f32),
    Channels([f32; 6], f32),
}
