use super::*;

/// Geometry of one stored weight plane, independent of display processing.
#[derive(Clone, Copy, Debug, Default, Getter, PartialEq)]
pub struct CoverageStats {
    /// Number of weights strictly greater than zero.
    #[get(type(copy))]
    pub(crate) positive: u64,
    /// Number of weights exactly equal to one.
    #[get(type(copy))]
    pub(crate) full: u64,
    /// Sum of weights in equivalent fully covered pixels.
    #[get(type(copy))]
    pub(crate) area: f64,
    /// Nonzero rectangle as zero-based x, y, width, height; absent when empty.
    #[get(type(copy))]
    pub(crate) bounds: Option<[u32; 4]>,
    /// Weighted mean of zero-based column and row indices; absent when empty.
    #[get(type(copy))]
    pub(crate) center: Option<[f64; 2]>,
}

/// Measurements from a single pass over a committed composite.
#[derive(Clone, Copy, Debug, Getter, PartialEq)]
pub struct LightMeter {
    /// Entire canvas, absent when no pixel contributes.
    #[get(type(copy))]
    pub(crate) canvas: Option<LightStats>,
    /// Current soft selection, absent for no selection or zero effective area.
    #[get(type(copy))]
    pub(crate) selection: Option<LightStats>,
}

/// Full-resolution statistics in linear red, green, blue and luminance order.
#[derive(Clone, Copy, Data, Debug, Default, PartialEq)]
pub struct LightStats {
    /// Number of finite pixels with nonzero effective coverage.
    #[get(type(copy))]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) count: u64,
    /// Total effective area in opaque pixels.
    #[get(type(copy))]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) weight: f64,
    /// Coverage-weighted mean without display clipping or stretching.
    #[get(type(copy))]
    #[get_mut(pub(crate))]
    #[set(skip)]
    pub(crate) mean: [f64; 4],
    /// Minimum over contributing pixels, independent of their relative weights.
    #[get(type(copy))]
    #[get_mut(pub(crate))]
    #[set(skip)]
    pub(crate) minimum: [f64; 4],
    /// Maximum over contributing pixels, independent of their relative weights.
    #[get(type(copy))]
    #[get_mut(pub(crate))]
    #[set(skip)]
    pub(crate) maximum: [f64; 4],
    /// Weighted sum of squared deviations, before normalization.
    #[get(pub(crate), type(copy))]
    #[get_mut(pub(crate))]
    #[set(skip)]
    pub(crate) scatter: [f64; 4],
}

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
    /// Independent fill opacity in `0..=1` (layer styles remain at full opacity).
    #[get(type(copy))]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) fill_opacity: f32,
    /// When enabled, brush and fill edits preserve existing pixel alpha.
    #[get(type(copy))]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) lock_alpha: bool,
    /// When enabled, pixel-mutating edits on this layer are rejected.
    #[get(type(copy))]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) lock_pixels: bool,
    /// Optional Blend-If luminance knockout ramp `[black_lo, black_hi, white_lo, white_hi]`.
    #[get(type(copy))]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) blend_if: Option<[f32; 4]>,
    /// Optional logical layer group identifier.
    #[get(type(copy))]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) group_id: Option<u32>,
    /// Optional non-destructive adjustment applied dynamically to the underlying composite.
    #[get(type(copy))]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) adjustment: Option<LayerAdjustment>,
    /// Optional non-destructive layer style stack (drop shadow, outer glow, stroke).
    #[get(type(copy))]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) style: Option<LayerStyle>,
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
    /// Saved named alpha channels matching document dimensions.
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    #[set(pub(crate))]
    pub(crate) channels: BTreeMap<String, Arc<[f32]>>,
}

/// Bounded undo and redo state snapshots.
#[derive(Clone, Data, Debug, Default)]
pub(crate) struct History {
    /// Snapshots ordered from oldest to newest.
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    #[set(skip)]
    pub(crate) states: Vec<Arc<State>>,
    /// Human-readable description of each history entry.
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    #[set(skip)]
    pub(crate) labels: Vec<String>,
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
    #[get_mut(pub(crate))]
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
