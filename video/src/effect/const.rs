/// Cache-friendly square tile edge length used during parallel image transposition.
pub(crate) const TRANSPOSE_TILE: usize = 32;
/// Maximum Gaussian blur radius in pixels to preserve interactive memory and numeric bounds.
pub(crate) const MAX_BLUR_RADIUS: f32 = 128.0;
/// Maximum finite channel clamp applied while sanitizing non-finite pixel samples.
pub(crate) const MAX_FINITE_CHANNEL: f32 = 1.0e4;
/// Minimum sample count for directional and radial blur kernels.
pub(crate) const MIN_BLUR_SAMPLES: u32 = 2;
/// Maximum sample count for directional and radial blur kernels.
pub(crate) const MAX_BLUR_SAMPLES: u32 = 64;
/// Reciprocal square root of two mapping unit-square corners to unit diagonal distance.
pub(crate) const INV_SQRT_2: f32 = 0.707_106_77;
/// Pivot stability floor for projective corner-pin 8x8 linear solver.
pub(crate) const HOMOGRAPHY_EPS: f64 = 1.0e-10;
/// Default normalized motion rejection threshold for [`VideoEffect::TemporalDenoise`].
pub(crate) const DEFAULT_TEMPORAL_MOTION_THRESHOLD: f32 = 0.12;
/// Minimum normalized motion rejection threshold for [`VideoEffect::TemporalDenoise`].
pub(crate) const MIN_TEMPORAL_MOTION_THRESHOLD: f32 = 0.002;
/// Fallback frame rate for [`VideoEffect::TimecodeBurnIn`] when input fps is non-finite or below 1.
pub(crate) const TIMECODE_DEFAULT_FPS: f64 = 30.0;
/// Semi-transparent dark dailies pill background RGBA for [`VideoEffect::TimecodeBurnIn`].
pub(crate) const TIMECODE_BG_RGBA: [f32; 4] = [0.03, 0.03, 0.04, 0.82];
/// Crisp white dailies glyph foreground RGBA for [`VideoEffect::TimecodeBurnIn`].
pub(crate) const TIMECODE_FG_RGBA: [f32; 4] = [0.98, 0.98, 0.98, 1.0];
/// High-contrast outline stroke RGBA for [`VideoEffect::TimecodeBurnIn`].
pub(crate) const TIMECODE_STROKE_RGBA: [f32; 4] = [0.0, 0.0, 0.0, 0.9];
/// Default cinema cyan-blue optical streak tint for [`VideoEffect::AnamorphicStreak`].
pub(crate) const DEFAULT_ANAMORPHIC_TINT: [f32; 3] = [0.25, 0.55, 1.0];
/// Maximum horizontal streak decay length in pixels for [`VideoEffect::AnamorphicStreak`].
pub(crate) const MAX_ANAMORPHIC_LENGTH_PX: f32 = 512.0;
/// Maximum matte edge choke or expand radius in pixels for [`VideoEffect::ChromaKey`].
pub(crate) const MAX_CHROMA_CHOKE_PX: f32 = 8.0;
/// Maximum matte edge feather radius in pixels for [`VideoEffect::ChromaKey`].
pub(crate) const MAX_CHROMA_FEATHER_PX: f32 = 16.0;
/// Minimum frame dimension required before connected-components matte despeckling activates.
pub(crate) const CHROMA_DESPECKLE_MIN_DIM: usize = 32;
/// Maximum connected-component area in pixels eligible for green-screen marker/pinhole despeckling.
pub(crate) const CHROMA_DESPECKLE_MAX_AREA: u64 = 128;
/// Frame-area divisor scaling connected-components despeckle threshold across resolutions.
pub(crate) const CHROMA_DESPECKLE_AREA_DIVISOR: usize = 600;
/// Minimum spatial sigma in pixels for [`VideoEffect::SkinBeautyDenoise`].
pub(crate) const MIN_SKIN_BEAUTY_SPATIAL_SIGMA: f32 = 1.0;
/// Maximum spatial sigma in pixels for [`VideoEffect::SkinBeautyDenoise`].
pub(crate) const MAX_SKIN_BEAUTY_SPATIAL_SIGMA: f32 = 32.0;
/// Default spatial sigma in pixels for [`VideoEffect::SkinBeautyDenoise`].
pub(crate) const DEFAULT_SKIN_BEAUTY_SPATIAL_SIGMA: f32 = 6.0;
/// Minimum range sigma for [`VideoEffect::SkinBeautyDenoise`].
pub(crate) const MIN_SKIN_BEAUTY_RANGE_SIGMA: f32 = 0.01;
/// Maximum range sigma for [`VideoEffect::SkinBeautyDenoise`].
pub(crate) const MAX_SKIN_BEAUTY_RANGE_SIGMA: f32 = 0.5;
/// Default range sigma for [`VideoEffect::SkinBeautyDenoise`].
pub(crate) const DEFAULT_SKIN_BEAUTY_RANGE_SIGMA: f32 = 0.12;
