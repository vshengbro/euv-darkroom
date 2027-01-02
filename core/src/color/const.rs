/// Rec. 709 red luminance coefficient.
pub(crate) const LUMA_R: f32 = 0.2126;
/// Rec. 709 green luminance coefficient.
pub(crate) const LUMA_G: f32 = 0.7152;
/// Rec. 709 blue luminance coefficient.
pub(crate) const LUMA_B: f32 = 0.0722;
/// Scene-referred middle gray (18%) luminance anchor for EV calculations.
pub(crate) const MIDDLE_GRAY: f32 = 0.18;
/// Linear sRGB to CIE XYZ (D65) 3x3 conversion matrix.
pub(crate) const SRGB_TO_XYZ: [[f32; 3]; 3] = [
    [0.412_456_4, 0.357_576_1, 0.180_437_5],
    [0.212_672_9, 0.715_152_2, 0.072_175],
    [0.019_333_9, 0.119_192, 0.950_304_1],
];
/// CIE XYZ (D65) to linear sRGB 3x3 conversion matrix.
pub(crate) const XYZ_TO_SRGB: [[f32; 3]; 3] = [
    [3.240_454_2, -1.537_138_5, -0.498_531_4],
    [-0.969_266, 1.876_010_8, 0.041_556],
    [0.055_643_4, -0.204_025_9, 1.057_225_2],
];
/// Display P3 (linear, D65) to linear sRGB 3x3 matrix.
pub(crate) const DISPLAY_P3_TO_SRGB: [[f32; 3]; 3] = [
    [1.224_940_1, -0.224_940_2, 0.0],
    [-0.042_056_9, 1.042_057_1, 0.0],
    [-0.019_637_6, -0.078_636_1, 1.098_273_6],
];
/// Linear sRGB to Display P3 (linear, D65) 3x3 matrix.
pub(crate) const SRGB_TO_DISPLAY_P3: [[f32; 3]; 3] = [
    [0.822_462_1, 0.177_538, 0.0],
    [0.033_194_2, 0.966_805_8, 0.0],
    [0.017_082_6, 0.072_397_4, 0.910_519_9],
];
/// Adobe RGB 1998 (linear, D65) to linear sRGB 3x3 matrix.
pub(crate) const ADOBE_RGB_TO_SRGB: [[f32; 3]; 3] = [
    [1.398_355_3, -0.398_355_3, 0.0],
    [0.0, 1.0, 0.0],
    [0.0, -0.042_938_3, 1.042_938_3],
];
/// Linear sRGB to Adobe RGB 1998 (linear, D65) 3x3 matrix.
pub(crate) const SRGB_TO_ADOBE_RGB: [[f32; 3]; 3] = [
    [0.715_129, 0.284_871, 0.0],
    [0.0, 1.0, 0.0],
    [0.0, 0.041_170_3, 0.958_829_7],
];
/// ACEScg (AP1, Bradford-adapted to D65) to linear sRGB 3x3 matrix.
pub(crate) const ACESCG_TO_SRGB: [[f32; 3]; 3] = [
    [1.705_051, -0.621_792_1, -0.083_258_8],
    [-0.130_256_4, 1.140_804_8, -0.010_548_4],
    [-0.024_003_3, -0.128_969, 1.152_972_3],
];
/// Linear sRGB to ACEScg (AP1, Bradford-adapted) 3x3 matrix.
pub(crate) const SRGB_TO_ACESCG: [[f32; 3]; 3] = [
    [0.613_132_4, 0.339_538, 0.047_416_7],
    [0.070_124_4, 0.916_394, 0.013_451_5],
    [0.020_587_7, 0.109_574_6, 0.869_785_4],
];
/// Rec. 2020 (linear, D65) to linear sRGB 3x3 matrix.
pub(crate) const REC2020_TO_SRGB: [[f32; 3]; 3] = [
    [1.660_491, -0.587_641_1, -0.072_849_9],
    [-0.124_550_5, 1.132_899_9, -0.008_349_4],
    [-0.018_150_8, -0.100_578_9, 1.118_729_7],
];
/// Linear sRGB to Rec. 2020 (linear, D65) 3x3 matrix.
pub(crate) const SRGB_TO_REC2020: [[f32; 3]; 3] = [
    [0.627_403_9, 0.329_283, 0.043_313_1],
    [0.069_097_3, 0.919_540_4, 0.011_362_3],
    [0.016_391_4, 0.088_013_3, 0.895_595_3],
];
/// D65 CIE XYZ reference white X.
pub(crate) const D65_X: f32 = 0.95047;
/// D65 CIE XYZ reference white Y.
pub(crate) const D65_Y: f32 = 1.00000;
/// D65 CIE XYZ reference white Z.
pub(crate) const D65_Z: f32 = 1.08883;
/// Key for linear sRGB color space.
pub(crate) const SPACE_SRGB: &str = "linear_srgb";
/// Key for Display P3 color space.
pub(crate) const SPACE_DISPLAY_P3: &str = "display_p3";
/// Key for Adobe RGB color space.
pub(crate) const SPACE_ADOBE_RGB: &str = "adobe_rgb";
/// Key for ACEScg color space.
pub(crate) const SPACE_ACESCG: &str = "acescg";
/// Key for Rec. 2020 color space.
pub(crate) const SPACE_REC2020: &str = "rec2020";
/// Luminance weights for linear sRGB / Rec. 709 primaries.
pub(crate) const LUMA_WEIGHTS_SRGB: [f32; 3] = [0.212_672_9, 0.715_152_2, 0.072_175];
/// Luminance weights for Display P3 primaries (D65).
pub(crate) const LUMA_WEIGHTS_P3: [f32; 3] = [0.228_974_6, 0.691_738_5, 0.079_286_9];
/// Luminance weights for Adobe RGB (1998) primaries (D65).
pub(crate) const LUMA_WEIGHTS_ADOBE: [f32; 3] = [0.297_376_9, 0.627_349_1, 0.075_274_1];
/// Luminance weights for ACEScg (AP1) primaries.
pub(crate) const LUMA_WEIGHTS_ACESCG: [f32; 3] = [0.272_228_7, 0.674_081_8, 0.053_689_5];
/// Luminance weights for ITU-R BT.2020 primaries (D65).
pub(crate) const LUMA_WEIGHTS_REC2020: [f32; 3] = [0.262_700_2, 0.677_998_1, 0.059_301_7];
/// Bradford cone response matrix (CIE XYZ to Bradford LMS).
pub(crate) const BRADFORD_FWD: [[f32; 3]; 3] = [
    [0.8951, 0.2664, -0.1614],
    [-0.7502, 1.7135, 0.0367],
    [0.0389, -0.0685, 1.0296],
];
/// Inverse Bradford cone response matrix (Bradford LMS to CIE XYZ).
pub(crate) const BRADFORD_INV: [[f32; 3]; 3] = [
    [0.986_992_9, -0.147_054_3, 0.159_962_7],
    [0.432_305_3, 0.518_360_3, 0.049_291_2],
    [-0.008_528_7, 0.040_042_8, 0.968_486_7],
];
/// Key for clamped sRGB transfer function.
pub(crate) const TF_SRGB: &str = "srgb";
/// Key for extended scRGB transfer function.
pub(crate) const TF_SRGB_EXT: &str = "srgb_extended";
/// Key for SMPTE ST 2084 PQ transfer function.
pub(crate) const TF_PQ: &str = "pq_st2084";
/// Key for ITU-R BT.2100 HLG transfer function.
pub(crate) const TF_HLG: &str = "hlg";
/// Key for Adobe RGB 2.2 gamma transfer function.
pub(crate) const TF_ADOBE_RGB_22: &str = "adobe_rgb_22";
/// Key for ITU-R BT.709 transfer function.
pub(crate) const TF_REC709: &str = "rec709";
/// Key for ACEScct log transfer function.
pub(crate) const TF_ACESCCT: &str = "aces_cct";
/// Key for Sony S-Log3 transfer function.
pub(crate) const TF_SLOG3: &str = "sony_slog3";
/// Key for ARRI LogC3 transfer function.
pub(crate) const TF_LOGC3: &str = "arri_logc3";
/// Key for ARRI LogC4 transfer function.
pub(crate) const TF_LOGC4: &str = "arri_logc4";
/// ST 2084 PQ exponent m1.
pub(crate) const PQ_M1: f64 = 2610.0 / 16384.0;
/// ST 2084 PQ exponent m2.
pub(crate) const PQ_M2: f64 = 2523.0 / 4096.0 * 128.0;
/// ST 2084 PQ constant c1.
pub(crate) const PQ_C1: f64 = 3424.0 / 4096.0;
/// ST 2084 PQ constant c2.
pub(crate) const PQ_C2: f64 = 2413.0 / 4096.0 * 32.0;
/// ST 2084 PQ constant c3.
pub(crate) const PQ_C3: f64 = 2392.0 / 4096.0 * 32.0;
/// HLG constant a.
pub(crate) const HLG_A: f64 = 0.178_832_77;
/// HLG constant b.
pub(crate) const HLG_B: f64 = 0.284_668_92;
/// HLG constant c.
pub(crate) const HLG_C: f64 = 0.559_910_73;
/// Adobe RGB 1998 exact gamma exponent (`563 / 256`).
pub(crate) const ADOBE_GAMMA: f64 = 563.0 / 256.0;
/// ITU-R BT.709 linear segment threshold beta.
pub(crate) const REC709_BETA: f64 = 0.018_053_968_510_807;
/// ITU-R BT.709 power segment scale alpha.
pub(crate) const REC709_ALPHA: f64 = 1.099_296_826_809_44;
/// ACEScct linear cut threshold.
pub(crate) const ACESCCT_CUT_LIN: f64 = 0.007_812_5;
/// ACEScct log cut threshold.
pub(crate) const ACESCCT_CUT_LOG: f64 = 0.155_251_141_552_511;
/// ACEScct linear slope.
pub(crate) const ACESCCT_SLOPE: f64 = 10.540_237_741_654_5;
/// ACEScct linear intercept.
pub(crate) const ACESCCT_OFFSET: f64 = 0.072_905_534_195_835_5;
/// ARRI LogC3 EI 800 linear cut.
pub(crate) const LOGC3_CUT: f64 = 0.010_591;
/// ARRI LogC3 EI 800 parameter a.
pub(crate) const LOGC3_A: f64 = 5.555_556;
/// ARRI LogC3 EI 800 parameter b.
pub(crate) const LOGC3_B: f64 = 0.052_272;
/// ARRI LogC3 EI 800 parameter c.
pub(crate) const LOGC3_C: f64 = 0.247_190;
/// ARRI LogC3 EI 800 parameter d.
pub(crate) const LOGC3_D: f64 = 0.385_537;
/// ARRI LogC3 EI 800 parameter e.
pub(crate) const LOGC3_E: f64 = 5.367_655;
/// ARRI LogC3 EI 800 parameter f.
pub(crate) const LOGC3_F: f64 = 0.092_809;
/// ARRI LogC4 parameter a.
pub(crate) const LOGC4_A: f64 = 2_231.826_309_067_688_3;
/// ARRI LogC4 parameter b.
pub(crate) const LOGC4_B: f64 = 0.907_135_874_877_810_4;
/// ARRI LogC4 parameter c.
pub(crate) const LOGC4_C: f64 = 0.092_864_125_122_189_64;
/// ARRI LogC4 parameter s.
pub(crate) const LOGC4_S: f64 = 0.113_597_208_610_589_1;
/// ARRI LogC4 parameter t.
pub(crate) const LOGC4_T: f64 = -0.018_056_996_119_911_31;
/// Minimum element count before switching slice operations to Rayon parallelism.
pub(crate) const COLOR_PAR_THRESHOLD: usize = 16_384;
/// Number of pixels processed per Rayon parallel chunk.
pub(crate) const COLOR_PAR_CHUNK: usize = 16_384;
/// Number of uniform buckets for the exact 0-ULP linear-to-sRGB8 LUT.
pub(crate) const SRGB_U8_LUT_BUCKETS: usize = 4096;
/// Total entry count (including `1.0`) for the exact 0-ULP linear-to-sRGB8 LUT.
pub(crate) const SRGB_U8_LUT_LEN: usize = 4097;
/// IEEE-754 bit pattern of `2^-9` (`0.001953125`), lower anchor of the sRGB encode LUT.
pub(crate) const SRGB_F32_LUT_MIN_BITS: u32 = 0x3b00_0000;
/// Bit shift extracting top 9 mantissa bits per exponent for the sRGB encode LUT.
pub(crate) const SRGB_F32_LUT_SHIFT: u32 = 14;
/// Bit mask extracting the 14-bit linear interpolation fraction for the sRGB encode LUT.
pub(crate) const SRGB_F32_LUT_MASK: u32 = 0x3fff;
/// Reciprocal of `2^14` scaling the sRGB encode LUT fraction into `[0, 1)`.
pub(crate) const SRGB_F32_LUT_FRAC_SCALE: f32 = 1.0 / 16_384.0;
/// Entry count (`9 * 512 + 1`) for the IEEE-754 float-bit linear-to-sRGB LUT.
pub(crate) const SRGB_F32_LUT_LEN: usize = 4609;
/// Number of uniform intervals for the sRGB-to-linear decode LUT.
pub(crate) const SRGB_DEC_LUT_BUCKETS: usize = 4096;
/// Entry count (`4096 + 1`) for the sRGB-to-linear decode LUT.
pub(crate) const SRGB_DEC_LUT_LEN: usize = 4097;
/// D65 CIE 1931 chromaticity coordinates `(x, y)`.
pub(crate) const D65_XY: [f32; 2] = [0.312_726_6, 0.329_023_1];
/// Identity 3x3 row-major matrix.
pub(crate) const IDENTITY_MAT3: [[f32; 3]; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
/// Stephen Hill ACES RRT+ODT AP1 input matrix (linear sRGB D65 to AP1 working space).
pub(crate) const ACES_INPUT_MAT: [[f32; 3]; 3] = [
    [0.597_19, 0.354_58, 0.048_23],
    [0.076_00, 0.908_34, 0.015_66],
    [0.028_40, 0.133_83, 0.837_77],
];
/// Stephen Hill ACES RRT+ODT AP1 output matrix (AP1 display space to linear sRGB D65).
pub(crate) const ACES_OUTPUT_MAT: [[f32; 3]; 3] = [
    [1.604_75, -0.531_08, -0.073_67],
    [-0.102_08, 1.108_13, -0.006_05],
    [-0.003_27, -0.072_76, 1.076_02],
];
/// Troy Sobotka AgX inset primary rotation matrix (linear sRGB to AgX working primaries).
pub(crate) const AGX_INSET_MAT: [[f32; 3]; 3] = [
    [0.842_479_06, 0.078_433_6, 0.079_223_75],
    [0.042_328_24, 0.878_468_64, 0.079_166_13],
    [0.042_375_65, 0.078_433_6, 0.879_143],
];
/// Troy Sobotka AgX outset inverse matrix (AgX display primaries back to sRGB primaries).
pub(crate) const AGX_OUTSET_MAT: [[f32; 3]; 3] = [
    [1.196_879, -0.098_020_88, -0.099_029_74],
    [-0.052_896_85, 1.151_903_1, -0.098_961_18],
    [-0.052_971_635, -0.098_043_45, 1.151_073_7],
];
/// Lower log2 exposure anchor for AgX dynamic range encoding.
pub(crate) const AGX_MIN_EV: f32 = -12.473_93;
/// Upper log2 exposure anchor for AgX dynamic range encoding.
pub(crate) const AGX_MAX_EV: f32 = 4.026_069;
/// Reciprocal of the AgX log2 exposure span.
pub(crate) const AGX_INV_EV_SPAN: f32 = 1.0 / (AGX_MAX_EV - AGX_MIN_EV);
/// Precomputed `25^7` constant used in CIEDE2000 weighting.
pub(crate) const CIEDE2000_POW25_7: f64 = 6_103_515_625.0;
/// Bit shift extracting top 8 mantissa bits per octave for IEEE-754 float-bit transfer LUTs.
pub(crate) const FLOAT_LUT_SHIFT: u32 = 15;
/// Bit mask extracting the 15-bit linear interpolation fraction for float-bit transfer LUTs.
pub(crate) const FLOAT_LUT_MASK: u32 = 0x7fff;
/// Reciprocal of `2^15` scaling float-bit LUT interpolation fractions into `[0, 1)`.
pub(crate) const FLOAT_LUT_INV_FRAC: f32 = 1.0 / 32_768.0;
/// Number of uniform intervals in the CIEDE2000 hue-dependent `(T, rot_sin)` LUT.
pub(crate) const CIEDE2000_HUE_BUCKETS: usize = 8192;
/// Entry count (`8192 + 1`) for the CIEDE2000 hue LUT.
pub(crate) const CIEDE2000_HUE_LEN: usize = 8193;
/// Scale converting hue angle `[0, 360]` to CIEDE2000 LUT bucket index.
pub(crate) const CIEDE2000_HUE_SCALE: f32 = CIEDE2000_HUE_BUCKETS as f32 / 360.0;
/// Number of uniform intervals in the PQ ST 2084 decode LUT.
pub(crate) const PQ_DEC_BUCKETS: usize = 8192;
/// Number of uniform intervals in cinema/broadcast decode LUTs.
pub(crate) const TRANSFER_UNIFORM_BUCKETS: usize = 4096;
/// Lower IEEE-754 bit bound (`2^-9`) for extended sRGB encode LUT.
pub(crate) const SRGB_EXT_ENC_MIN_BITS: u32 = 0x3b00_0000;
/// Upper IEEE-754 bit bound (`2^8 = 256.0`) for extended sRGB encode LUT.
pub(crate) const SRGB_EXT_ENC_MAX_BITS: u32 = 0x4380_0000;
/// Lower IEEE-754 bit bound (`2^-6`) for extended sRGB decode LUT.
pub(crate) const SRGB_EXT_DEC_MIN_BITS: u32 = 0x3c80_0000;
/// Upper IEEE-754 bit bound (`2^5 = 32.0`) for extended sRGB decode LUT.
pub(crate) const SRGB_EXT_DEC_MAX_BITS: u32 = 0x4200_0000;
/// Lower IEEE-754 bit bound (`2^-24`) for PQ ST 2084 encode LUT.
pub(crate) const PQ_ENC_MIN_BITS: u32 = 0x3380_0000;
/// Upper IEEE-754 bit bound (`1.0`) for PQ ST 2084 encode LUT.
pub(crate) const PQ_ENC_MAX_BITS: u32 = 0x3f80_0000;
/// Lower IEEE-754 bit bound (`2^-20`) for Adobe RGB 2.2 encode LUT.
pub(crate) const ADOBE_ENC_MIN_BITS: u32 = 0x3580_0000;
/// Upper IEEE-754 bit bound (`2^12 = 4096.0`) for Adobe RGB 2.2 encode LUT.
pub(crate) const ADOBE_ENC_MAX_BITS: u32 = 0x4580_0000;
/// Lower IEEE-754 bit bound (`2^-14`) for Adobe RGB 2.2 decode LUT.
pub(crate) const ADOBE_DEC_MIN_BITS: u32 = 0x3880_0000;
/// Upper IEEE-754 bit bound (`2^6 = 64.0`) for Adobe RGB 2.2 decode LUT.
pub(crate) const ADOBE_DEC_MAX_BITS: u32 = 0x4280_0000;
/// Lower IEEE-754 bit bound (`2^-6`) for Rec. 709 encode LUT.
pub(crate) const REC709_ENC_MIN_BITS: u32 = 0x3c80_0000;
/// Upper IEEE-754 bit bound (`2^12 = 4096.0`) for Rec. 709 encode LUT.
pub(crate) const REC709_ENC_MAX_BITS: u32 = 0x4580_0000;
/// Lower IEEE-754 bit bound (`2^-4`) for Rec. 709 decode LUT.
pub(crate) const REC709_DEC_MIN_BITS: u32 = 0x3d80_0000;
/// Upper IEEE-754 bit bound (`2^6 = 64.0`) for Rec. 709 decode LUT.
pub(crate) const REC709_DEC_MAX_BITS: u32 = 0x4280_0000;
/// Lower IEEE-754 bit bound (`2^-7`) for ACEScct encode LUT.
pub(crate) const ACESCCT_ENC_MIN_BITS: u32 = 0x3c00_0000;
/// Upper IEEE-754 bit bound (`2^17`) for ACEScct encode LUT.
pub(crate) const ACESCCT_ENC_MAX_BITS: u32 = 0x4800_0000;
/// Lower IEEE-754 bit bound (`2^-7`) for Sony S-Log3 encode LUT.
pub(crate) const SLOG3_ENC_MIN_BITS: u32 = 0x3c00_0000;
/// Upper IEEE-754 bit bound (`2^12 = 4096.0`) for Sony S-Log3 encode LUT.
pub(crate) const SLOG3_ENC_MAX_BITS: u32 = 0x4580_0000;
/// Lower IEEE-754 bit bound (`2^-7`) for ARRI LogC3 encode LUT.
pub(crate) const LOGC3_ENC_MIN_BITS: u32 = 0x3c00_0000;
/// Upper IEEE-754 bit bound (`2^12 = 4096.0`) for ARRI LogC3 encode LUT.
pub(crate) const LOGC3_ENC_MAX_BITS: u32 = 0x4580_0000;
/// Lower IEEE-754 bit bound (`2^4 = 16.0`) for ARRI LogC4 shifted argument LUT.
pub(crate) const LOGC4_U_MIN_BITS: u32 = 0x4180_0000;
/// Upper IEEE-754 bit bound (`2^28`) for ARRI LogC4 shifted argument LUT.
pub(crate) const LOGC4_U_MAX_BITS: u32 = 0x4d80_0000;
/// HLG logarithmic-segment linear threshold (`1 / 12`).
pub(crate) const HLG_ENC_CUT: f32 = 1.0 / 12.0;
/// Sony S-Log3 logarithmic-segment encoded threshold.
pub(crate) const SLOG3_CUT_LOG: f32 = 171.210_3 / 1023.0;
/// ARRI LogC3 logarithmic-segment encoded threshold.
pub(crate) const LOGC3_CUT_LOG: f32 = (LOGC3_E * LOGC3_CUT + LOGC3_F) as f32;
/// Upper encoded bound for ACEScct decode LUT.
pub(crate) const ACESCCT_DEC_MAX: f32 = 1.5;
/// Upper encoded bound for Sony S-Log3 decode LUT.
pub(crate) const SLOG3_DEC_MAX: f32 = 1.25;
/// Upper encoded bound for ARRI LogC3 decode LUT.
pub(crate) const LOGC3_DEC_MAX: f32 = 1.25;
/// Upper encoded bound for ARRI LogC4 decode LUT.
pub(crate) const LOGC4_DEC_MAX: f32 = 1.3;
/// Number of uniform intervals in the OKLCh `(cos, sin)` lookup table over `[0, 360]`.
pub(crate) const OKLCH_TRIG_BUCKETS: usize = 4096;
/// Entry count (`4096 + 1`) for the OKLCh `(cos, sin)` lookup table.
pub(crate) const OKLCH_TRIG_LEN: usize = 4097;
/// Scale converting hue degrees `[0, 360]` to OKLCh trig LUT bucket index.
pub(crate) const OKLCH_TRIG_SCALE: f32 = OKLCH_TRIG_BUCKETS as f32 / 360.0;
