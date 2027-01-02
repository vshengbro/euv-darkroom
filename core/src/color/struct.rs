use super::*;

/// Stateless namespace for linear-light color math and multi-space conversions.
pub struct ColorMath;

/// Complete multi-space pixel readout for data inspection and agent telemetry.
#[derive(Clone, Debug, Deserialize, Getter, PartialEq, Serialize)]
pub struct ColorSample {
    /// Scene-referred linear RGBA32F values (unclamped HDR).
    #[get(type(copy))]
    pub(crate) linear_rgba: [f32; 4],
    /// Display-encoded 8-bit sRGB channels `[R, G, B, A]`.
    #[get(type(copy))]
    pub(crate) srgb8: [u8; 4],
    /// Display-encoded 16-bit sRGB channels `[R, G, B, A]`.
    #[get(type(copy))]
    pub(crate) srgb16: [u16; 4],
    /// Hexadecimal `#RRGGBB` sRGB string.
    pub(crate) hex: String,
    /// Display sRGB converted to `[H_deg(0..360), S(0..1), L(0..1)]`.
    #[get(type(copy))]
    pub(crate) hsl: [f32; 3],
    /// Display sRGB converted to `[H_deg(0..360), S(0..1), V(0..1)]`.
    #[get(type(copy))]
    pub(crate) hsv: [f32; 3],
    /// Perceptual CIE 1976 `[L*(0..100+), a*, b*]` (D65).
    #[get(type(copy))]
    pub(crate) lab: [f32; 3],
    /// Perceptual OKLab `[L, a, b]`.
    #[get(type(copy))]
    pub(crate) oklab: [f32; 3],
    /// Process ink approximation `[C, M, Y, K]` in `0..=1`.
    #[get(type(copy))]
    pub(crate) cmyk: [f32; 4],
    /// Rec. 709 linear luminance `Y`.
    #[get(type(copy))]
    pub(crate) luminance: f32,
    /// Exposure stops relative to 18% middle gray when luminance is positive.
    #[get(type(copy))]
    pub(crate) ev_vs_gray: Option<f32>,
}

/// Exact 0-ULP bucket-and-threshold table for linear-to-sRGB8 quantization.
pub(crate) struct SrgbU8Lut {
    /// Interleaved `(threshold, base_code)` entries keeping both fields in one cache line.
    pub(crate) entries: Box<[(f32, u8); SRGB_U8_LUT_LEN]>,
}

/// IEEE-754 float-bit log-spaced 1D lookup table for steep HDR power and log transfer curves.
pub(crate) struct FloatBitLut {
    /// Minimum positive IEEE-754 bit pattern covered by the table.
    pub(crate) min_bits: u32,
    /// Maximum positive IEEE-754 bit pattern covered by the table.
    pub(crate) max_bits: u32,
    /// Tabulated output values spaced linearly within each power-of-two octave.
    pub(crate) table: Box<[f32]>,
}

/// Uniformly spaced 1D lookup table over a closed `[min, max]` interval.
pub(crate) struct UniformLut {
    /// Lower interval endpoint.
    pub(crate) min: f32,
    /// Reciprocal step width mapping `[min, max]` to `[0, max_idx + 1]`.
    pub(crate) scale: f32,
    /// Maximum valid base index (`table.len() - 2`).
    pub(crate) max_idx: usize,
    /// Tabulated output samples.
    pub(crate) table: Box<[f32]>,
}
