/// Center hue angles (degrees) for the 8 Lightroom/Camera Raw HSL bands.
pub(crate) const HSL_BAND_CENTERS: [f32; 8] = [0.0, 30.0, 60.0, 120.0, 180.0, 240.0, 275.0, 315.0];
/// Key name for no tone mapping.
pub(crate) const TM_NONE: &str = "none";
/// Key name for ACES filmic tone mapping.
pub(crate) const TM_ACES: &str = "aces";
/// Key name for AgX filmic tone mapping.
pub(crate) const TM_AGX: &str = "agx";
/// Key name for Hable Filmic tone mapping.
pub(crate) const TM_FILMIC: &str = "filmic";
/// Key name for Reinhard tone mapping.
pub(crate) const TM_REINHARD: &str = "reinhard";
/// Troy Sobotka AgX linear sRGB inset matrix (row-major).
pub(crate) const AGX_INSET_MATRIX: [[f32; 3]; 3] = [
    [0.842_479_05, 0.078_433_6, 0.079_223_75],
    [0.042_328_24, 0.878_468_63, 0.079_166_13],
    [0.042_375_65, 0.078_433_6, 0.879_143],
];
/// Troy Sobotka AgX outset inverse matrix (row-major).
pub(crate) const AGX_OUTSET_MATRIX: [[f32; 3]; 3] = [
    [1.196_879, -0.098_020_88, -0.099_029_74],
    [-0.052_896_85, 1.151_903_2, -0.098_961_18],
    [-0.052_971_635, -0.098_043_45, 1.151_073_7],
];
/// AgX log2 lower exposure bound in stops.
pub(crate) const AGX_MIN_EV: f32 = -12.473_93;
/// AgX log2 upper exposure bound in stops.
pub(crate) const AGX_MAX_EV: f32 = 4.026_069;
/// AgX display-to-linear EOTF gamma exponent.
pub(crate) const AGX_EOTF_GAMMA: f32 = 2.2;
/// Stephen Hill / BakingLab sRGB-to-AP1 ACES RRT input matrix (row-major).
pub(crate) const ACES_INPUT_MATRIX: [[f32; 3]; 3] = [
    [0.597_19, 0.354_58, 0.048_23],
    [0.076_00, 0.908_34, 0.015_66],
    [0.028_40, 0.133_83, 0.837_77],
];
/// Stephen Hill / BakingLab AP1-to-sRGB ACES ODT output matrix (row-major).
pub(crate) const ACES_OUTPUT_MATRIX: [[f32; 3]; 3] = [
    [1.604_75, -0.531_08, -0.073_67],
    [-0.102_08, 1.108_13, -0.006_05],
    [-0.003_27, -0.072_76, 1.076_02],
];
