use super::*;

/// Precomputed per-image invariants for single-pass fused interactive 4K development and grading.
#[derive(Clone, Debug)]
pub(crate) struct FusedPipelinePlan {
    /// Whether global develop stage is active inside the fused pass.
    pub(crate) global_active: bool,
    /// Hoisted global develop constants.
    pub(crate) global: GlobalDevelopParams,
    /// Whether camera calibration matrix or shadow tint is active.
    pub(crate) cal_active: bool,
    /// Precomputed white-point-preserving 3x3 calibration matrix.
    pub(crate) cal_mat: [[f32; 3]; 3],
    /// Clamped shadow tint strength.
    pub(crate) cal_sh_tint: f32,
    /// Whether parametric/point tone curves are active.
    pub(crate) curve_active: bool,
    /// Whether R, G, and B channels share one identical curve lookup table.
    pub(crate) curve_uniform: bool,
    /// Pre-baked 4096-entry linear tone curve tables `[R, G, B]`.
    pub(crate) curve_luts: [Vec<f32>; 3],
    /// Linear curve output at `1.0` per channel.
    pub(crate) curve_tops: [f32; 3],
    /// Linear HDR shoulder slope above `1.0` per channel.
    pub(crate) curve_slopes: [f32; 3],
    /// Whether channel mixer is active.
    pub(crate) mixer_active: bool,
    /// Whether channel mixer outputs monochrome using red weights.
    pub(crate) mixer_mono: bool,
    /// Red mixer weights.
    pub(crate) mixer_r: [f32; 3],
    /// Green mixer weights.
    pub(crate) mixer_g: [f32; 3],
    /// Blue mixer weights.
    pub(crate) mixer_b: [f32; 3],
    /// Whether 8-band HSL mixer has any non-zero control.
    pub(crate) hsl_active: bool,
    /// Clamped HSL hue shifts.
    pub(crate) hsl_hues: [f32; 8],
    /// Clamped HSL saturation shifts.
    pub(crate) hsl_sats: [f32; 8],
    /// Clamped HSL luminance shifts.
    pub(crate) hsl_lums: [f32; 8],
    /// Whether 3-way color wheels have any non-zero control.
    pub(crate) wheels_active: bool,
    /// Precomputed shadow/highlight pivot.
    pub(crate) wheel_pivot: f32,
    /// Precomputed wheel blending exponent.
    pub(crate) wheel_exp: f32,
    /// Precomputed `[shadows, midtones, highlights]` wheel sRGB tint offsets `(tint_rgb - 0.5) * sat * 0.45`.
    pub(crate) wheel_tint_scale: [[f32; 3]; 3],
    /// Precomputed `[shadows, midtones, highlights]` wheel luminance gains `lum * 0.6`.
    pub(crate) wheel_lum_scale: [f32; 3],
    /// Active film/HDR tone mapping operator.
    pub(crate) tone_map: ToneMapOperator,
    /// Active film grain amount (`0.0` disables grain).
    pub(crate) grain_amt: f32,
    /// Clamped film grain particle scale.
    pub(crate) grain_size: f32,
    /// Clamped film grain roughness.
    pub(crate) grain_rough: f32,
    /// Deterministic film grain seed.
    pub(crate) grain_seed: u64,
}

/// Pre-extracted borrowed LUT table slices and domain invariants for fused pipeline evaluation.
#[derive(Clone, Copy)]
pub(crate) struct FusedLutCtx<'a> {
    /// Whether an active LUT with positive blend strength is bound.
    pub(crate) active: bool,
    /// Whether the LUT operates directly in linear HDR domain.
    pub(crate) is_hdr: bool,
    /// Whether the LUT is a unit-domain `[0, 1]^3` 3D cube without a 1D shaper.
    pub(crate) is_unit_3d: bool,
    /// Whether the LUT is a 1D curve table rather than a 3D lattice.
    pub(crate) is_1d: bool,
    /// Whether blend strength equals `1.0` within epsilon.
    pub(crate) full_strength: bool,
    /// Clamped blend strength in `0..=1`.
    pub(crate) amount: f32,
    /// Domain minimum per channel.
    pub(crate) dmin: [f32; 3],
    /// Precomputed reciprocal domain span per channel.
    pub(crate) inv_span: [f32; 3],
    /// Lattice edge dimension `N` or 1D table length.
    pub(crate) size: usize,
    /// Borrowed LUT entries slice.
    pub(crate) table: &'a [[f32; 3]],
    /// Borrowed optional 1D shaper slice.
    pub(crate) shaper: &'a [[f32; 3]],
}
