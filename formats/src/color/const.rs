/// Four-byte ICC profile header magic signature.
pub(crate) const ICC_MAGIC: &[u8; 4] = b"acsp";
/// Four-byte ICC RGB color space signature.
pub(crate) const ICC_SPACE_RGB: &[u8; 4] = b"RGB ";
/// Four-byte ICC XYZ PCS signature.
pub(crate) const ICC_PCS_XYZ: &[u8; 4] = b"XYZ ";
/// Four-byte ICC display device class signature.
pub(crate) const ICC_CLASS_MNTR: &[u8; 4] = b"mntr";
/// Four-byte ICC CMM signature for Darkroom.
pub(crate) const ICC_CMM_DARKROOM: &[u8; 4] = b"DRKM";
/// Four-byte ICC tag signature for profile description.
pub(crate) const ICC_TAG_DESC: &[u8; 4] = b"desc";
/// Four-byte ICC tag signature for copyright.
pub(crate) const ICC_TAG_CPRT: &[u8; 4] = b"cprt";
/// Four-byte ICC tag signature for media white point.
pub(crate) const ICC_TAG_WTPT: &[u8; 4] = b"wtpt";
/// Four-byte ICC tag signature for red matrix column.
pub(crate) const ICC_TAG_RXYZ: &[u8; 4] = b"rXYZ";
/// Four-byte ICC tag signature for green matrix column.
pub(crate) const ICC_TAG_GXYZ: &[u8; 4] = b"gXYZ";
/// Four-byte ICC tag signature for blue matrix column.
pub(crate) const ICC_TAG_BXYZ: &[u8; 4] = b"bXYZ";
/// Four-byte ICC tag signature for red TRC.
pub(crate) const ICC_TAG_RTRC: &[u8; 4] = b"rTRC";
/// Four-byte ICC tag signature for green TRC.
pub(crate) const ICC_TAG_GTRC: &[u8; 4] = b"gTRC";
/// Four-byte ICC tag signature for blue TRC.
pub(crate) const ICC_TAG_BTRC: &[u8; 4] = b"bTRC";
/// Four-byte ICC type signature for ASCII text.
pub(crate) const ICC_TYPE_TEXT: &[u8; 4] = b"text";
/// Four-byte ICC type signature for curve LUT.
pub(crate) const ICC_TYPE_CURV: &[u8; 4] = b"curv";
/// Four-byte ICC type signature for parametric curve.
pub(crate) const ICC_TYPE_PARA: &[u8; 4] = b"para";
/// Four-byte ICC type signature for multi-localized Unicode description (`mluc`, ICC v4).
pub(crate) const ICC_TYPE_MLUC: &[u8; 4] = b"mluc";
/// Error message returned when inspecting malformed or truncated ICC profiles.
pub(crate) const ICC_ERROR_INVALID: &str = "invalid or truncated ICC profile";
/// Profile copyright string embedded in generated ICC profiles.
pub(crate) const ICC_COPYRIGHT: &str = "Darkroom ICC v2.4";
/// Profile description for sRGB.
pub(crate) const ICC_DESC_SRGB: &str = "Darkroom sRGB";
/// Profile description for Display P3.
pub(crate) const ICC_DESC_P3: &str = "Darkroom Display P3";
/// Profile description for Adobe RGB.
pub(crate) const ICC_DESC_ADOBE: &str = "Darkroom Adobe RGB";
/// Profile description for ACEScg.
pub(crate) const ICC_DESC_ACESCG: &str = "Darkroom ACEScg";
/// Profile description for Rec. 2020.
pub(crate) const ICC_DESC_REC2020: &str = "Darkroom Rec.2020";
/// CIE D65 reference white point in XYZ.
pub(crate) const ICC_D65_XYZ: [f32; 3] = [0.950_47, 1.0, 1.088_83];
/// CIE D50 PCS illuminant white point in XYZ.
pub(crate) const ICC_D50_XYZ: [f32; 3] = [0.964_22, 1.0, 0.825_21];
/// Linear sRGB to CIE XYZ (D65) matrix.
pub(crate) const ICC_SRGB_TO_XYZ: [[f32; 3]; 3] = [
    [0.412_456_4, 0.357_576_1, 0.180_437_5],
    [0.212_672_9, 0.715_152_2, 0.072_175],
    [0.019_333_9, 0.119_192, 0.950_304_1],
];
/// CIE XYZ (D65) to linear sRGB matrix.
pub(crate) const ICC_XYZ_TO_SRGB: [[f32; 3]; 3] = [
    [3.240_454_2, -1.537_138_5, -0.498_531_4],
    [-0.969_266, 1.876_010_8, 0.041_556],
    [0.055_643_4, -0.204_025_9, 1.057_225_2],
];
/// Number of entries in generated sRGB TRC curve tags.
pub(crate) const ICC_CURV_ENTRIES: usize = 256;
/// Number of entries in decoded ICC TRC lookup tables.
pub(crate) const ICC_DECODE_LUT_LEN: usize = 1024;
/// TIFF tag identifier for embedded ICC color profiles (`0x8773`).
pub(crate) const TIFF_TAG_ICC_PROFILE: u16 = 34_675;
/// Number of entries in the 8-bit sRGB-to-linear lookup table.
pub(crate) const SRGB_U8_LUT_LEN: usize = 256;
/// Number of entries in the 16-bit sRGB-to-linear and linear-to-sRGB8 lookup tables.
pub(crate) const SRGB_U16_LUT_LEN: usize = 65_536;
/// CIE Lab inverse transfer threshold constant `6 / 29`.
pub(crate) const LAB_DELTA: f32 = 6.0 / 29.0;
/// CIE Lab linear slope constant `3 * (6 / 29)^2`.
pub(crate) const LAB_DELTA_SQ_3: f32 = 3.0 * LAB_DELTA * LAB_DELTA;
/// CIE Lab linear offset constant `4 / 29`.
pub(crate) const LAB_OFFSET: f32 = 4.0 / 29.0;
