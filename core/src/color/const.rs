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
