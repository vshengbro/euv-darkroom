use super::*;

/// Shared lighting direction applied to global-light-linked layer styles.
#[derive(Clone, Copy, Data, Debug, Deserialize, New, PartialEq, Serialize)]
pub struct GlobalLight {
    /// Azimuth angle in degrees (`-360..=360`).
    #[get(type(copy))]
    pub(crate) angle_deg: f32,
    /// Elevation altitude above the canvas in degrees (`0..=90`).
    #[get(type(copy))]
    pub(crate) altitude_deg: f32,
}

/// Drop shadow parameters attached to a layer's non-destructive style.
#[derive(Clone, Copy, Data, Debug, Deserialize, New, PartialEq, Serialize)]
pub struct DropShadowStyle {
    /// Horizontal offset in pixels.
    #[get(type(copy))]
    pub(crate) offset_x: i32,
    /// Vertical offset in pixels.
    #[get(type(copy))]
    pub(crate) offset_y: i32,
    /// Blur radius in pixels (`0..=128`).
    #[get(type(copy))]
    pub(crate) blur_radius: u32,
    /// Straight-alpha linear RGBA shadow color.
    #[get(type(copy))]
    pub(crate) color: [f32; 4],
}

/// Outer glow parameters attached to a layer's non-destructive style.
#[derive(Clone, Copy, Data, Debug, Deserialize, New, PartialEq, Serialize)]
pub struct GlowStyle {
    /// Blur radius in pixels (`1..=128`).
    #[get(type(copy))]
    pub(crate) blur_radius: u32,
    /// Spread intensity multiplier (`0..=4`).
    #[get(type(copy))]
    pub(crate) spread: f32,
    /// Straight-alpha linear RGBA glow color.
    #[get(type(copy))]
    pub(crate) color: [f32; 4],
}

/// Silhouette stroke parameters attached to a layer's non-destructive style.
#[derive(Clone, Copy, Data, Debug, Deserialize, New, PartialEq, Serialize)]
pub struct StrokeStyle {
    /// Stroke thickness in pixels (`1..=64`).
    #[get(type(copy))]
    pub(crate) width: u32,
    /// Straight-alpha linear RGBA stroke color.
    #[get(type(copy))]
    pub(crate) color: [f32; 4],
    /// Contour placement (`Inside`, `Center`, or `Outside`).
    #[get(type(copy))]
    #[serde(default)]
    pub(crate) position: StrokePosition,
}

/// Inner shadow parameters cast inward from the layer's alpha boundary.
#[derive(Clone, Copy, Data, Debug, Deserialize, PartialEq, Serialize)]
pub struct InnerShadowStyle {
    /// Local horizontal offset in pixels (used when `use_global_light` is false).
    #[get(type(copy))]
    pub(crate) offset_x: i32,
    /// Local vertical offset in pixels (used when `use_global_light` is false).
    #[get(type(copy))]
    pub(crate) offset_y: i32,
    /// Blur radius in pixels (`0..=128`).
    #[get(type(copy))]
    pub(crate) blur_radius: u32,
    /// Choke tightening factor in `0..=1`.
    #[get(type(copy))]
    pub(crate) choke: f32,
    /// Straight-alpha linear RGBA inner shadow color.
    #[get(type(copy))]
    pub(crate) color: [f32; 4],
    /// Blend mode used to composite the inner shadow.
    #[get(type(copy))]
    pub(crate) blend: Blend,
    /// Whether shadow offset follows the style's `GlobalLight` angle and `distance`.
    #[get(type(copy))]
    pub(crate) use_global_light: bool,
    /// Distance in pixels used with `GlobalLight` when `use_global_light` is true.
    #[get(type(copy))]
    pub(crate) distance: f32,
}

/// Inner glow parameters radiating inward from the alpha edge or outward from the center.
#[derive(Clone, Copy, Data, Debug, Deserialize, New, PartialEq, Serialize)]
pub struct InnerGlowStyle {
    /// Blur radius in pixels (`1..=128`).
    #[get(type(copy))]
    pub(crate) blur_radius: u32,
    /// Choke tightening factor in `0..=1`.
    #[get(type(copy))]
    pub(crate) choke: f32,
    /// Straight-alpha linear RGBA glow color.
    #[get(type(copy))]
    pub(crate) color: [f32; 4],
    /// Blend mode used to composite the inner glow.
    #[get(type(copy))]
    pub(crate) blend: Blend,
    /// `true` to radiate from interior center, `false` to radiate from the alpha edge.
    #[get(type(copy))]
    pub(crate) source_center: bool,
}

/// Bevel and emboss shading parameters derived from the layer's alpha heightfield.
#[derive(Clone, Copy, Data, Debug, Deserialize, PartialEq, Serialize)]
pub struct BevelEmbossStyle {
    /// Relief depth multiplier (`0..=10`).
    #[get(type(copy))]
    pub(crate) depth: f32,
    /// Bevel width radius in pixels (`1..=128`).
    #[get(type(copy))]
    pub(crate) size: u32,
    /// Secondary smoothing radius in pixels (`0..=64`).
    #[get(type(copy))]
    pub(crate) soften: u32,
    /// Local lighting azimuth in degrees (`-360..=360`).
    #[get(type(copy))]
    pub(crate) angle_deg: f32,
    /// Local lighting altitude in degrees (`0..=90`).
    #[get(type(copy))]
    pub(crate) altitude_deg: f32,
    /// Whether lighting direction follows the style's `GlobalLight`.
    #[get(type(copy))]
    pub(crate) use_global_light: bool,
    /// Highlight straight-alpha linear RGBA color.
    #[get(type(copy))]
    pub(crate) highlight_color: [f32; 4],
    /// Shadow straight-alpha linear RGBA color.
    #[get(type(copy))]
    pub(crate) shadow_color: [f32; 4],
    /// Blend mode for illuminated bevel slopes.
    #[get(type(copy))]
    pub(crate) highlight_blend: Blend,
    /// Blend mode for shadowed bevel slopes.
    #[get(type(copy))]
    pub(crate) shadow_blend: Blend,
    /// `true` for inner bevel clipped to layer alpha, `false` for outer emboss.
    #[get(type(copy))]
    pub(crate) inner: bool,
}

/// Interior satin contour shading parameters.
#[derive(Clone, Copy, Data, Debug, Deserialize, New, PartialEq, Serialize)]
pub struct SatinStyle {
    /// Horizontal offset in pixels for the opposing contour pair.
    #[get(type(copy))]
    pub(crate) offset_x: i32,
    /// Vertical offset in pixels for the opposing contour pair.
    #[get(type(copy))]
    pub(crate) offset_y: i32,
    /// Blur radius in pixels (`0..=128`).
    #[get(type(copy))]
    pub(crate) blur_radius: u32,
    /// Straight-alpha linear RGBA satin color.
    #[get(type(copy))]
    pub(crate) color: [f32; 4],
    /// Blend mode used to composite satin shading.
    #[get(type(copy))]
    pub(crate) blend: Blend,
    /// Invert the satin contour intensity (`1 - val`).
    #[get(type(copy))]
    pub(crate) invert: bool,
}

/// Uniform non-destructive color overlay clipped to the layer silhouette.
#[derive(Clone, Copy, Data, Debug, Deserialize, New, PartialEq, Serialize)]
pub struct ColorOverlayStyle {
    /// Straight-alpha linear RGBA overlay color.
    #[get(type(copy))]
    pub(crate) color: [f32; 4],
    /// Blend mode used to composite the overlay.
    #[get(type(copy))]
    pub(crate) blend: Blend,
}

/// Non-destructive gradient overlay clipped to the layer silhouette.
#[derive(Clone, Data, Debug, Deserialize, New, PartialEq, Serialize)]
pub struct GradientOverlayStyle {
    /// Normalized start coordinate `(u0, v0)`.
    #[get(type(copy))]
    pub(crate) start: (f32, f32),
    /// Normalized end coordinate `(u1, v1)`.
    #[get(type(copy))]
    pub(crate) end: (f32, f32),
    /// Gradient geometry shape.
    #[get(type(copy))]
    pub(crate) shape: GradientFillShape,
    /// Gradient stops `(position in 0..=1, linear RGBA)`.
    pub(crate) stops: Vec<(f32, [f32; 4])>,
    /// Overall overlay opacity in `0..=1`.
    #[get(type(copy))]
    pub(crate) opacity: f32,
    /// Blend mode used to composite the gradient overlay.
    #[get(type(copy))]
    pub(crate) blend: Blend,
}

/// Non-destructive tiled pattern overlay clipped to the layer silhouette.
#[derive(Clone, Data, Debug, Deserialize, New, PartialEq, Serialize)]
pub struct PatternOverlayStyle {
    /// Tile width in pixels (`1..=2048`).
    #[get(type(copy))]
    pub(crate) width: u32,
    /// Tile height in pixels (`1..=2048`).
    #[get(type(copy))]
    pub(crate) height: u32,
    /// Row-major tile pixels in straight-alpha linear RGBA.
    pub(crate) pixels: Vec<[f32; 4]>,
    /// Pattern scale factor (`0.05..=64.0`).
    #[get(type(copy))]
    pub(crate) scale: f32,
    /// Pattern origin offset `(ox, oy)` in pixels.
    #[get(type(copy))]
    pub(crate) offset: (f32, f32),
    /// Overall overlay opacity in `0..=1`.
    #[get(type(copy))]
    pub(crate) opacity: f32,
    /// Blend mode used to composite the pattern overlay.
    #[get(type(copy))]
    pub(crate) blend: Blend,
}

/// Non-destructive layer style stack evaluated dynamically during rendering.
#[derive(Clone, Data, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct LayerStyle {
    /// Shared global lighting direction for linked style effects.
    #[get(type(copy))]
    #[serde(default)]
    pub(crate) global_light: GlobalLight,
    /// Optional drop shadow rendered behind the layer.
    #[get(type(copy))]
    #[serde(default)]
    pub(crate) drop_shadow: Option<DropShadowStyle>,
    /// Optional outer glow rendered behind the layer.
    #[get(type(copy))]
    #[serde(default)]
    pub(crate) outer_glow: Option<GlowStyle>,
    /// Optional outline stroke rendered outside, centered on, or inside the contour.
    #[get(type(copy))]
    #[serde(default)]
    pub(crate) stroke: Option<StrokeStyle>,
    /// Optional inner shadow rendered inside the layer silhouette.
    #[get(type(copy))]
    #[serde(default)]
    pub(crate) inner_shadow: Option<InnerShadowStyle>,
    /// Optional inner glow rendered inside the layer silhouette.
    #[get(type(copy))]
    #[serde(default)]
    pub(crate) inner_glow: Option<InnerGlowStyle>,
    /// Optional bevel and emboss shading.
    #[get(type(copy))]
    #[serde(default)]
    pub(crate) bevel_emboss: Option<BevelEmbossStyle>,
    /// Optional satin shading inside the layer silhouette.
    #[get(type(copy))]
    #[serde(default)]
    pub(crate) satin: Option<SatinStyle>,
    /// Optional uniform color overlay clipped to the layer silhouette.
    #[get(type(copy))]
    #[serde(default)]
    pub(crate) color_overlay: Option<ColorOverlayStyle>,
    /// Optional gradient overlay clipped to the layer silhouette.
    #[get(skip)]
    #[serde(default)]
    pub(crate) gradient_overlay: Option<GradientOverlayStyle>,
    /// Optional pattern overlay clipped to the layer silhouette.
    #[get(skip)]
    #[serde(default)]
    pub(crate) pattern_overlay: Option<PatternOverlayStyle>,
}
