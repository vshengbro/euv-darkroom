use super::*;

/// Lens distortion, chromatic aberration, vignetting, horizon straighten, and perspective correction controls.
#[derive(Clone, Copy, Data, Debug, Deserialize, PartialEq, Serialize)]
pub struct LensCorrection {
    /// Primary radial distortion coefficient (`-0.5..=0.5`, negative fixes barrel, positive fixes pincushion).
    #[get(type(copy))]
    pub(crate) k1: f32,
    /// Secondary radial distortion coefficient (`-0.5..=0.5`).
    #[get(type(copy))]
    pub(crate) k2: f32,
    /// Lateral red-channel scale shift for chromatic aberration defringe (`-0.02..=0.02`).
    #[get(type(copy))]
    pub(crate) ca_red: f32,
    /// Lateral blue-channel scale shift for chromatic aberration defringe (`-0.02..=0.02`).
    #[get(type(copy))]
    pub(crate) ca_blue: f32,
    /// Radial lens vignette correction in stops (`-4..=4`, positive brightens corners, negative darkens).
    #[get(type(copy))]
    pub(crate) vignette_ev: f32,
    /// Radial midpoint in `0.1..=1.0` controlling vignette falloff onset.
    #[get(type(copy))]
    pub(crate) vignette_midpoint: f32,
    /// Horizon straighten clockwise angle in degrees (`-45..=45`).
    #[get(type(copy))]
    pub(crate) angle_deg: f32,
    /// Vertical keystone / upright tilt correction (`-0.5..=0.5`).
    #[get(type(copy))]
    pub(crate) perspective_v: f32,
    /// Horizontal keystone tilt correction (`-0.5..=0.5`).
    #[get(type(copy))]
    pub(crate) perspective_h: f32,
}
