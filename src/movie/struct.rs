use super::*;

/// Integer pixel rectangle used for crop and post-crop effect masks.
#[derive(Clone, Copy, Data, Debug, Eq, PartialEq)]
pub(crate) struct PixelRect {
    /// Horizontal origin from the left edge.
    #[get(type(copy))]
    pub(crate) x: u32,
    /// Vertical origin from the top edge.
    #[get(type(copy))]
    pub(crate) y: u32,
    /// Positive rectangle width.
    #[get(type(copy))]
    pub(crate) width: u32,
    /// Positive rectangle height.
    #[get(type(copy))]
    pub(crate) height: u32,
}
/// A post-crop rectangle and its time-ordered path, shared by the clip editor and renderer.
#[derive(Clone, Data)]
pub(crate) struct EffectMask {
    /// Static rectangle defining the origin and fixed dimensions.
    pub(crate) area: PixelRect,
    /// Preserve the masked subject and apply the effect to the surrounding image.
    #[get(type(copy))]
    pub(crate) outside: bool,
    /// Inward transition in post-crop pixels; zero keeps the original hard edge.
    #[get(type(copy))]
    pub(crate) feather: u32,
    /// Empty for a static effect, one point while recording, two or more for playback.
    pub(crate) points: Vec<MaskPoint>,
    /// Interpolation for all segments of this path.
    pub(crate) curve: MotionCurve,
}

/// Position of a mask's top-left corner at an absolute source time.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct MaskPoint {
    /// Seconds from the start of the source.
    pub(crate) time: f64,
    /// Horizontal pixel coordinate after cropping.
    pub(crate) x: u32,
    /// Vertical pixel coordinate after cropping.
    pub(crate) y: u32,
}

/// A trusted operation. User input can select a preset, never supply a filter.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct MovieEffect {
    /// Stable identifier shared by projects and the command line.
    pub(crate) token: &'static str,
    /// Short title used for the matching control and the active effect readout.
    pub(crate) label: &'static str,
    /// Trusted pixel operation, empty for the original image.
    pub(super) filter: &'static str,
}

/// One absolute source time and the effect percentage reached on that frame.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct StrengthKey {
    /// Nonnegative seconds on the source clock.
    pub(crate) time: f64,
    /// Contribution of the fully masked effect, from zero through one hundred.
    pub(crate) percent: u8,
}

/// A selected effect and its contribution to the final image, independent of mask geometry.
#[derive(Clone, Data)]
pub(crate) struct EffectMix {
    /// Trusted operation, retained even when the contribution is zero.
    #[get(type(copy))]
    pub(crate) preset: MovieEffect,
    /// Independent of mask placement and of the selected in point.
    pub(crate) intensity: Intensity,
}

/// First audio stream; the mute switch bypasses the saved gain and fades.
#[derive(Clone, Copy, Data, Debug, Eq, PartialEq)]
pub(crate) struct ClipAudio {
    /// Omit the stream entirely when exporting.
    #[get(type(copy))]
    pub(crate) muted: bool,
    /// Linear amplitude in percent, including zero with the stream retained.
    #[get(type(copy))]
    pub(crate) volume: u32,
    /// Linear attack length in milliseconds after the in point.
    #[get(type(copy))]
    pub(crate) fade_in: u32,
    /// Linear release length in milliseconds before the out point.
    #[get(type(copy))]
    pub(crate) fade_out: u32,
}

/// Validated desktop video job ready for ffmpeg execution.
pub(crate) struct MovieJob {
    /// Absolute local input path.
    pub(crate) input: PathBuf,
    /// Absolute non-existing output path.
    pub(crate) output: PathBuf,
    /// Selected output format.
    pub(crate) kind: OutputKind,
    /// Inclusive start time in seconds.
    pub(crate) start: f64,
    /// Earliest allowed neighbor, equal to start except inside a temporal still.
    pub(super) context: f64,
    /// Exclusive end time in seconds, or `None` to read through EOF.
    pub(crate) end: Option<f64>,
    /// Selected pixel effect.
    pub(crate) effect: EffectMix,
    /// Optional pre-effect crop.
    pub(crate) crop: Option<PixelRect>,
    /// Optional post-crop effect mask.
    pub(super) mask: Option<EffectMask>,
    /// Validated sound settings independent of frame effects.
    pub(crate) audio: ClipAudio,
}
/// Metadata recovered from ffmpeg input diagnostics without ffprobe.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Probe {
    /// Reported average frame rate; absent when unavailable.
    pub(crate) fps: Option<f64>,
    /// Display width after autorotation.
    pub(crate) width: u32,
    /// Display height after autorotation.
    pub(crate) height: u32,
    /// Container duration when reported.
    pub(crate) duration: Option<f64>,
    /// Whether an audio stream was reported.
    pub(crate) has_audio: bool,
}
