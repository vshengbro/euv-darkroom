use super::*;

/// Selectable parametric, brush, and pixel-range non-destructive local adjustment masks.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LocalMask {
    /// Elliptical radial gradient mask in normalized `[0, 1]` frame coordinates.
    RadialGradient {
        /// Horizontal ellipse center in `[0, 1]`.
        center_x: f32,
        /// Vertical ellipse center in `[0, 1]`.
        center_y: f32,
        /// Horizontal semi-axis radius (`> 0`).
        radius_x: f32,
        /// Vertical semi-axis radius (`> 0`).
        radius_y: f32,
        /// Clockwise ellipse rotation in degrees.
        rotation_deg: f32,
        /// Edge softness in `0..=1`.
        feather: f32,
        /// Invert mask selection when `true`.
        invert: bool,
        /// Global mask opacity multiplier in `0..=1`.
        opacity: f32,
    },
    /// Oriented linear gradient mask transitioning from `(start_x, start_y)` to `(end_x, end_y)`.
    LinearGradient {
        /// Full-strength start X in `[0, 1]`.
        start_x: f32,
        /// Full-strength start Y in `[0, 1]`.
        start_y: f32,
        /// Zero-strength end X in `[0, 1]`.
        end_x: f32,
        /// Zero-strength end Y in `[0, 1]`.
        end_y: f32,
        /// Transition smoothness in `0..=1`.
        feather: f32,
        /// Invert mask selection when `true`.
        invert: bool,
        /// Global mask opacity multiplier in `0..=1`.
        opacity: f32,
    },
    /// Non-destructive painted brush dab mask accumulated in aspect-preserving coordinates.
    BrushMask {
        /// Ordered brush dabs painted onto the mask.
        dabs: Vec<BrushDab>,
        /// Additional global edge feather softness in `0..=1`.
        feather: f32,
        /// Invert mask selection when `true`.
        invert: bool,
        /// Global mask opacity multiplier in `0..=1`.
        opacity: f32,
    },
    /// Perceptual display-luminance range mask selecting a tonal band.
    LuminanceRange {
        /// Lower display sRGB luminance bound in `0..=1`.
        min_luma: f32,
        /// Upper display sRGB luminance bound in `0..=1`.
        max_luma: f32,
        /// Smooth boundary rolloff in `0..=1`.
        feather: f32,
        /// Invert mask selection when `true`.
        invert: bool,
        /// Global mask opacity multiplier in `0..=1`.
        opacity: f32,
    },
    /// Perceptual OKLab color-similarity range mask targeting a linear RGB swatch.
    ColorRange {
        /// Target linear RGB sample color.
        target_rgb: [f32; 3],
        /// Perceptual OKLab distance tolerance in `0..=1`.
        tolerance: f32,
        /// Smooth boundary rolloff in `0..=1`.
        feather: f32,
        /// Invert mask selection when `true`.
        invert: bool,
        /// Global mask opacity multiplier in `0..=1`.
        opacity: f32,
    },
}
