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
