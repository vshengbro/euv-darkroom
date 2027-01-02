use super::*;

/// Snapshot of one layer's visibility, position, and appearance saved inside a [`LayerComp`].
#[derive(Clone, Data, Debug, Deserialize, New, PartialEq, Serialize)]
pub struct LayerCompEntry {
    /// Layer name at capture time for deterministic matching across edits.
    #[get(skip)]
    pub(crate) layer_name: String,
    /// Captured layer visibility flag.
    #[get(type(copy))]
    pub(crate) visible: bool,
    /// Captured cumulative layer pixel position `(x, y)`.
    #[get(type(copy))]
    pub(crate) position: (i32, i32),
    /// Captured layer opacity in `0..=1`.
    #[get(type(copy))]
    pub(crate) opacity: f32,
    /// Captured layer blend mode.
    #[get(type(copy))]
    pub(crate) blend: Blend,
    /// Captured layer-style visibility flag.
    #[get(type(copy))]
    pub(crate) style_visible: bool,
}

/// Named Photoshop Layer Comp capturing layer visibility, position, and appearance states.
#[derive(Clone, Data, Debug, Deserialize, New, PartialEq, Serialize)]
pub struct LayerComp {
    /// Unique human-readable Layer Comp name.
    #[get(skip)]
    pub(crate) name: String,
    /// Optional descriptive note attached to the Layer Comp.
    #[get(skip)]
    pub(crate) comment: String,
    /// Whether applying this comp restores layer visibility.
    #[get(type(copy))]
    pub(crate) capture_visibility: bool,
    /// Whether applying this comp restores layer position offsets.
    #[get(type(copy))]
    pub(crate) capture_position: bool,
    /// Whether applying this comp restores opacity, blend mode, and layer-style visibility.
    #[get(type(copy))]
    pub(crate) capture_appearance: bool,
    /// Ordered per-layer captured state entries matching document layers bottom-to-top.
    #[get(skip)]
    pub(crate) entries: Vec<LayerCompEntry>,
}
