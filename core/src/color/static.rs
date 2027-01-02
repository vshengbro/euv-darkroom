use super::*;

/// Cached 256-entry lookup table mapping 8-bit sRGB codes to linear light.
pub(crate) static SRGB_U8_TO_LINEAR_LUT: OnceLock<[f32; 256]> = OnceLock::new();
/// Cached 65536-entry lookup table mapping 16-bit sRGB codes to linear light.
pub(crate) static SRGB_U16_TO_LINEAR_LUT: OnceLock<Box<[f32; 65536]>> = OnceLock::new();
/// Cached exact 0-ULP bucket-and-threshold table mapping linear light to 8-bit sRGB.
pub(crate) static LINEAR_TO_SRGB_U8_LUT: OnceLock<SrgbU8Lut> = OnceLock::new();
/// Cached IEEE-754 float-bit lookup table mapping linear light to display sRGB `[0, 1]`.
pub(crate) static LINEAR_TO_SRGB_F32_LUT: OnceLock<Box<[f32; SRGB_F32_LUT_LEN]>> = OnceLock::new();
/// Cached uniform lookup table mapping display sRGB power segment to linear light.
pub(crate) static SRGB_TO_LINEAR_F32_LUT: OnceLock<Box<[f32; SRGB_DEC_LUT_LEN]>> = OnceLock::new();
/// Cached hue-dependent `(T, -sin(2 * d_theta))` lookup table for fast batch CIEDE2000.
pub(crate) static CIEDE2000_HUE_LUT: OnceLock<Box<[(f32, f32); CIEDE2000_HUE_LEN]>> =
    OnceLock::new();
/// Cached float-bit encode LUT for extended sRGB power segment.
pub(crate) static SRGB_EXT_ENC_LUT: OnceLock<FloatBitLut> = OnceLock::new();
/// Cached float-bit decode LUT for extended sRGB power segment.
pub(crate) static SRGB_EXT_DEC_LUT: OnceLock<FloatBitLut> = OnceLock::new();
/// Cached float-bit encode LUT for SMPTE ST 2084 PQ.
pub(crate) static PQ_ENC_LUT: OnceLock<FloatBitLut> = OnceLock::new();
/// Cached uniform decode LUT for SMPTE ST 2084 PQ.
pub(crate) static PQ_DEC_LUT: OnceLock<UniformLut> = OnceLock::new();
/// Cached uniform encode LUT for ITU-R BT.2100 HLG log segment.
pub(crate) static HLG_ENC_LUT: OnceLock<UniformLut> = OnceLock::new();
/// Cached uniform decode LUT for ITU-R BT.2100 HLG exp segment.
pub(crate) static HLG_DEC_LUT: OnceLock<UniformLut> = OnceLock::new();
/// Cached float-bit encode LUT for Adobe RGB 2.2 gamma.
pub(crate) static ADOBE_ENC_LUT: OnceLock<FloatBitLut> = OnceLock::new();
/// Cached float-bit decode LUT for Adobe RGB 2.2 gamma.
pub(crate) static ADOBE_DEC_LUT: OnceLock<FloatBitLut> = OnceLock::new();
/// Cached float-bit encode LUT for ITU-R BT.709 power segment.
pub(crate) static REC709_ENC_LUT: OnceLock<FloatBitLut> = OnceLock::new();
/// Cached float-bit decode LUT for ITU-R BT.709 power segment.
pub(crate) static REC709_DEC_LUT: OnceLock<FloatBitLut> = OnceLock::new();
/// Cached float-bit encode LUT for ACEScct log segment.
pub(crate) static ACESCCT_ENC_LUT: OnceLock<FloatBitLut> = OnceLock::new();
/// Cached uniform decode LUT for ACEScct exp2 segment.
pub(crate) static ACESCCT_DEC_LUT: OnceLock<UniformLut> = OnceLock::new();
/// Cached float-bit encode LUT for Sony S-Log3 log segment.
pub(crate) static SLOG3_ENC_LUT: OnceLock<FloatBitLut> = OnceLock::new();
/// Cached uniform decode LUT for Sony S-Log3 exp10 segment.
pub(crate) static SLOG3_DEC_LUT: OnceLock<UniformLut> = OnceLock::new();
/// Cached float-bit encode LUT for ARRI LogC3 log segment.
pub(crate) static LOGC3_ENC_LUT: OnceLock<FloatBitLut> = OnceLock::new();
/// Cached uniform decode LUT for ARRI LogC3 exp10 segment.
pub(crate) static LOGC3_DEC_LUT: OnceLock<UniformLut> = OnceLock::new();
/// Cached float-bit encode LUT for ARRI LogC4 shifted log2 segment.
pub(crate) static LOGC4_ENC_LUT: OnceLock<FloatBitLut> = OnceLock::new();
/// Cached uniform decode LUT for ARRI LogC4 exp2 segment.
pub(crate) static LOGC4_DEC_LUT: OnceLock<UniformLut> = OnceLock::new();
/// Cached 4097-entry `(cos, sin)` lookup table over `[0, 360]` degrees for fast batch OKLCh decode.
pub(crate) static OKLCH_TRIG_LUT: OnceLock<Box<[(f32, f32); OKLCH_TRIG_LEN]>> = OnceLock::new();
