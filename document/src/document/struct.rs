use super::*;

/// A cloned image layer with compositing attributes and shared pixel storage.
#[derive(Clone, Data, Debug)]
pub struct Layer {
    /// Human-readable layer name.
    #[get(skip)]
    #[get_mut(pub(crate))]
    #[set(pub(crate))]
    pub(crate) name: String,
    /// Whether the layer participates in rendering.
    #[get(type(copy))]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) visible: bool,
    /// Layer opacity in the inclusive range `0..=1`.
    #[get(type(copy))]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) opacity: f32,
    /// Blend mode used when compositing the layer.
    #[get(type(copy))]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) blend: Blend,
    /// Whether rendering is limited to the immediate lower layer's effective alpha.
    #[get(type(copy))]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) clipped: bool,
    /// Shared straight-alpha linear HDR pixels.
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    #[set(pub(crate))]
    pub(crate) image: Arc<Rgba32FImage>,
    /// Optional linear coverage independent of source transparency.
    #[get(skip)]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) mask: Option<Arc<[f32]>>,
    /// Bypass flag, keeping the stored mask intact.
    #[get(type(copy))]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) mask_enabled: bool,
    /// Master, red, green and blue curves on equidistant linear input knots.
    #[get(pub(crate), type(copy))]
    #[get_mut(skip)]
    #[set(skip)]
    pub(crate) curves: [[f32; 5]; 4],
}

/// An immutable document snapshot containing layers and selection coverage.
#[derive(Clone, Data, Debug)]
pub(crate) struct State {
    /// Layers ordered from bottom to top.
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    #[set(pub(crate))]
    pub(crate) layers: Vec<Layer>,
    /// Zero-based index of the active layer.
    #[get(pub(crate), type(copy))]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) active: usize,
    /// Optional row-major selection coverage.
    #[get(skip)]
    #[get_mut(pub(crate))]
    #[set(pub(crate))]
    pub(crate) selection: Option<Arc<[f32]>>,
}

/// Bounded undo and redo state snapshots.
#[derive(Clone, Data, Debug, Default)]
pub(crate) struct History {
    /// Snapshots ordered from oldest to newest.
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    #[set(skip)]
    pub(crate) states: Vec<Arc<State>>,
    /// Index of the currently selected snapshot.
    #[get(pub(crate), type(copy))]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) cursor: usize,
}

/// A copy-on-write document with bounded undo and redo history.
#[derive(Clone, Data, Debug)]
pub struct Document {
    /// Current immutable document snapshot.
    #[get(pub(crate))]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) state: Arc<State>,
    /// Shared undo and redo snapshots.
    #[get(pub(crate))]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) history: Arc<History>,
}

/// Precomputed Hermite tangents in units of one control point interval.
#[derive(Clone, Copy, Getter)]
pub(crate) struct Tone {
    /// Knot output values.
    #[get(pub(crate))]
    pub(crate) y: [f32; 5],
    /// Slopes chosen to keep each segment within its endpoints.
    #[get(pub(crate))]
    pub(crate) slopes: [f32; 5],
    /// Exact passthrough for an unmodified channel.
    #[get(pub(crate), type(copy))]
    pub(crate) identity: bool,
}
