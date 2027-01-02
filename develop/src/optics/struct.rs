use super::*;

/// Lens distortion, lateral and axial chromatic aberration defringing, vignetting, horizon straighten, and perspective correction controls.
#[derive(Clone, Copy, Data, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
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
    /// Axial purple/magenta fringe removal strength (`0..=1`) on high-contrast edges.
    #[get(type(copy))]
    pub(crate) defringe_purple_amount: f32,
    /// Hue angle bounds `[min_deg, max_deg]` targeted by axial purple defringing.
    #[get(type(copy))]
    pub(crate) defringe_purple_hue: [f32; 2],
    /// Axial green/cyan fringe removal strength (`0..=1`) on high-contrast edges.
    #[get(type(copy))]
    pub(crate) defringe_green_amount: f32,
    /// Hue angle bounds `[min_deg, max_deg]` targeted by axial green defringing.
    #[get(type(copy))]
    pub(crate) defringe_green_hue: [f32; 2],
}

/// Creative Lightroom-style post-crop vignette supporting dark/bright corners, roundness, feather, and highlight protection.
#[derive(Clone, Copy, Data, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct PostCropVignette {
    /// Vignette intensity (`-1..=1`, negative darkens edges, positive brightens edges).
    #[get(type(copy))]
    pub(crate) amount: f32,
    /// Radial onset midpoint (`0..=1`, smaller reaches closer to frame center).
    #[get(type(copy))]
    pub(crate) midpoint: f32,
    /// Shape roundness (`-1..=1`, negative rectangular, zero aspect ellipse, positive pure circle).
    #[get(type(copy))]
    pub(crate) roundness: f32,
    /// Edge transition feather softness (`0..=1`, zero crisp edge, one gradual falloff).
    #[get(type(copy))]
    pub(crate) feather: f32,
    /// Highlight recovery protection (`0..=1`) shielding bright specular highlights from dark vignetting.
    #[get(type(copy))]
    pub(crate) highlights: f32,
}
