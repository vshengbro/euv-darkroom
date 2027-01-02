use super::*;

/// Geometric or pixel-keying shape defining a video mask.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub enum MaskShape {
    /// Axis-aligned rounded rectangle in normalized `0..=1` canvas coordinates.
    Rectangle {
        /// Left origin in `0..=1`.
        x: f32,
        /// Top origin in `0..=1`.
        y: f32,
        /// Width in `0..=1`.
        width: f32,
        /// Height in `0..=1`.
        height: f32,
        /// Corner radius in normalized units.
        corner_radius: f32,
    },
    /// Ellipse in normalized `0..=1` canvas coordinates.
    Ellipse {
        /// Center X in `0..=1`.
        cx: f32,
        /// Center Y in `0..=1`.
        cy: f32,
        /// Horizontal radius in `0..=1`.
        rx: f32,
        /// Vertical radius in `0..=1`.
        ry: f32,
    },
    /// Arbitrary closed polygon with normalized `[x, y]` vertices.
    Polygon {
        /// Ordered polygon vertices in normalized `0..=1` coordinates.
        points: Vec<[f32; 2]>,
    },
    /// Luminance range keyer selecting pixels within `[min_luma, max_luma]`.
    LuminosityKey {
        /// Minimum linear luminance threshold.
        min_luma: f32,
        /// Maximum linear luminance threshold.
        max_luma: f32,
        /// Transition softness margin.
        softness: f32,
    },
    /// Green/blue-screen chroma keyer with tolerance, softness and spill suppression.
    ChromaKey {
        /// Linear RGB screen key color (e.g. `[0.0, 0.8, 0.0]` for green screen).
        key_rgb: [f32; 3],
        /// Chroma distance cutoff for full transparency.
        tolerance: f32,
        /// Soft feather ramp above tolerance.
        softness: f32,
        /// Spill suppression blend in `0..=1`.
        spill_suppress: f32,
    },
}

/// Interpolation curve between adjacent keyframes.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
pub enum KeyframeInterp {
    /// Linear interpolation between keyframes.
    #[default]
    Linear,
    /// Hermite smoothstep ease-in/ease-out interpolation.
    Smooth,
    /// Step hold until the next keyframe timestamp.
    Hold,
    /// Cubic Bezier easing curve with normalized handle coordinates `(out_x, out_y)` and `(in_x, in_y)`.
    Bezier {
        /// Outgoing tangent handle X in `0..=1`.
        out_x: f32,
        /// Outgoing tangent handle Y (may exceed `0..=1` for overshoot).
        out_y: f32,
        /// Incoming tangent handle X in `0..=1`.
        in_x: f32,
        /// Incoming tangent handle Y (may exceed `0..=1` for overshoot).
        in_y: f32,
    },
}
