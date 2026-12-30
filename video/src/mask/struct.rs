use super::*;

/// Animated transform and opacity state for a [`VideoMask`] at one timeline timestamp.
#[derive(Clone, Copy, Data, Debug, Deserialize, PartialEq, Serialize)]
pub struct MaskKeyframe {
    /// Timeline timestamp in seconds.
    #[get(type(copy))]
    pub(crate) time_sec: f64,
    /// Horizontal offset in normalized canvas coordinates.
    #[get(type(copy))]
    pub(crate) tx: f32,
    /// Vertical offset in normalized canvas coordinates.
    #[get(type(copy))]
    pub(crate) ty: f32,
    /// Horizontal scale multiplier around mask center.
    #[get(type(copy))]
    pub(crate) scale_x: f32,
    /// Vertical scale multiplier around mask center.
    #[get(type(copy))]
    pub(crate) scale_y: f32,
    /// Clockwise rotation in degrees around mask center.
    #[get(type(copy))]
    pub(crate) rotation_deg: f32,
    /// Opacity multiplier in `0..=1`.
    #[get(type(copy))]
    pub(crate) opacity: f32,
    /// Interpolation curve to the next keyframe.
    #[get(type(copy))]
    pub(crate) interp: KeyframeInterp,
}

/// Animated mask layer attached to a [`VideoClip`] for compositing or scoped Video PS FX.
#[derive(Clone, Data, Debug, Deserialize, PartialEq, Serialize)]
pub struct VideoMask {
    /// Unique mask identifier within the clip.
    #[get(type(copy))]
    pub(crate) id: u64,
    /// Display name.
    pub(crate) name: String,
    /// Geometric or pixel-keying mask shape.
    pub(crate) shape: MaskShape,
    /// Invert coverage (`1.0 - mask`) when true.
    #[get(type(copy))]
    pub(crate) invert: bool,
    /// Soft edge feather radius in output pixels.
    #[get(type(copy))]
    pub(crate) feather_px: f32,
    /// Overall mask strength in `0..=1`.
    #[get(type(copy))]
    pub(crate) opacity: f32,
    /// When true, multiplies clip alpha (compositing/ChromaKey); when false, scopes `VideoPsGrade` FX.
    #[get(type(copy))]
    pub(crate) affect_alpha: bool,
    /// Time-sorted animated keyframes.
    pub(crate) keyframes: Vec<MaskKeyframe>,
}
