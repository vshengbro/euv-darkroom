use super::*;

/// Drop shadow parameters attached to a layer's non-destructive style.
#[derive(Clone, Copy, Data, Debug, Deserialize, PartialEq, Serialize)]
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
#[derive(Clone, Copy, Data, Debug, Deserialize, PartialEq, Serialize)]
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

/// Outer silhouette stroke parameters attached to a layer's non-destructive style.
#[derive(Clone, Copy, Data, Debug, Deserialize, PartialEq, Serialize)]
pub struct StrokeStyle {
    /// Stroke radius in pixels (`1..=64`).
    #[get(type(copy))]
    pub(crate) width: u32,
    /// Straight-alpha linear RGBA stroke color.
    #[get(type(copy))]
    pub(crate) color: [f32; 4],
}

/// Non-destructive layer style stack evaluated dynamically during rendering.
#[derive(Clone, Copy, Data, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct LayerStyle {
    /// Optional drop shadow rendered behind the layer.
    #[get(type(copy))]
    pub(crate) drop_shadow: Option<DropShadowStyle>,
    /// Optional outer glow rendered behind the layer.
    #[get(type(copy))]
    pub(crate) outer_glow: Option<GlowStyle>,
    /// Optional outer outline stroke rendered around opaque alpha contours.
    #[get(type(copy))]
    pub(crate) stroke: Option<StrokeStyle>,
}
