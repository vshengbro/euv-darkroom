use super::*;

/// Monotonic Fritsch-Carlson cubic Hermite spline tone curve defined by ordered `[x, y]` knots.
#[derive(Clone, Data, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct PointCurve {
    /// Sorted `[x, y]` control knots in `[0, 1]`.
    pub(crate) points: Vec<[f32; 2]>,
}

/// Lightroom-style 4-region parametric tone curve combined with master RGB and per-channel point curves.
#[derive(Clone, Data, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct ParametricCurve {
    /// Highlights band adjustment (`-1..=1`).
    #[get(type(copy))]
    pub(crate) highlights: f32,
    /// Lights band adjustment (`-1..=1`).
    #[get(type(copy))]
    pub(crate) lights: f32,
    /// Darks band adjustment (`-1..=1`).
    #[get(type(copy))]
    pub(crate) darks: f32,
    /// Shadows band adjustment (`-1..=1`).
    #[get(type(copy))]
    pub(crate) shadows: f32,
    /// Split position separating shadows and darks (`0.05..=0.45`, default `0.25`).
    #[get(type(copy))]
    pub(crate) shadow_split: f32,
    /// Split position separating darks and lights (`0.25..=0.75`, default `0.50`).
    #[get(type(copy))]
    pub(crate) midtone_split: f32,
    /// Split position separating lights and highlights (`0.55..=0.95`, default `0.75`).
    #[get(type(copy))]
    pub(crate) highlight_split: f32,
    /// Master RGB Fritsch-Carlson cubic point curve.
    pub(crate) rgb_curve: PointCurve,
    /// Red channel Fritsch-Carlson cubic point curve.
    pub(crate) red_curve: PointCurve,
    /// Green channel Fritsch-Carlson cubic point curve.
    pub(crate) green_curve: PointCurve,
    /// Blue channel Fritsch-Carlson cubic point curve.
    pub(crate) blue_curve: PointCurve,
}
