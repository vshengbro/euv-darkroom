use super::*;

/// Adobe-style Camera Calibration controlling shadow tint and RGB primary hue/saturation matrices.
#[derive(Clone, Copy, Data, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct CameraCalibration {
    /// Shadow green (`-1`) to magenta (`+1`) tint shift.
    #[get(type(copy))]
    pub(crate) shadow_tint: f32,
    /// Red primary hue rotation (`-1..=1`, mapping to `-45..=+45` degrees).
    #[get(type(copy))]
    pub(crate) red_hue: f32,
    /// Red primary saturation multiplier delta (`-1..=1`).
    #[get(type(copy))]
    pub(crate) red_saturation: f32,
    /// Green primary hue rotation (`-1..=1`, mapping to `-45..=+45` degrees).
    #[get(type(copy))]
    pub(crate) green_hue: f32,
    /// Green primary saturation multiplier delta (`-1..=1`).
    #[get(type(copy))]
    pub(crate) green_saturation: f32,
    /// Blue primary hue rotation (`-1..=1`, mapping to `-45..=+45` degrees).
    #[get(type(copy))]
    pub(crate) blue_hue: f32,
    /// Blue primary saturation multiplier delta (`-1..=1`).
    #[get(type(copy))]
    pub(crate) blue_saturation: f32,
}
