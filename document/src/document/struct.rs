use super::*;

/// Active working rectangle in global document coordinates for tiled region compositing.
#[derive(Clone, Copy, Data, Debug)]
pub(crate) struct RenderRect {
    /// Global left column.
    #[get(pub(crate), type(copy))]
    pub(crate) x: u32,
    /// Global top row.
    #[get(pub(crate), type(copy))]
    pub(crate) y: u32,
    /// Region width in pixels.
    #[get(pub(crate), type(copy))]
    pub(crate) w: u32,
    /// Region height in pixels.
    #[get(pub(crate), type(copy))]
    pub(crate) h: u32,
}

/// Hoisted per-layer render caches shared across all parallel tiles of one render pass.
pub(crate) struct PreparedLayer {
    /// Precomputed tone curves (`None` when identity).
    pub(crate) curves: Option<[Tone; 4]>,
    /// Cached full-frame feathered mask plane indexed by global `doc_idx`.
    pub(crate) feathered_mask_full: Option<Arc<[f32]>>,
    /// Region-cropped feathered mask plane indexed by local tile index when no full-frame cache exists.
    pub(crate) feathered_mask_local: Option<Vec<f32>>,
    /// Cached full-frame rasterized vector mask plane indexed by global `doc_idx`.
    pub(crate) vector_mask_full: Option<Arc<[f32]>>,
    /// Region-cropped rasterized vector mask plane indexed by local tile index when no full-frame cache exists.
    pub(crate) vector_mask_local: Option<Vec<f32>>,
    /// Resolved Blend-If configuration (`None` when identity/absent).
    pub(crate) blend_if: Option<BlendIfConfig>,
    /// Precomputed whether this layer's style is active and visible.
    pub(crate) has_style: bool,
}

/// Shared immutable context passed through recursive hierarchical render passes.
#[derive(Clone, Copy)]
pub(crate) struct RenderContext<'a> {
    /// Owning document identifier for sharded cache lookups.
    pub(crate) doc_id: u64,
    /// Document snapshot being composited.
    pub(crate) state: &'a State,
    /// Precomputed per-layer caches.
    pub(crate) prepared: &'a [PreparedLayer],
    /// Working rectangle in global document coordinates.
    pub(crate) work: RenderRect,
    /// Full document dimensions `(width, height)`.
    pub(crate) doc_dims: (u32, u32),
}

/// Shared immutable scan parameters for tight non-transparent layer bounding-box queries.
#[derive(Clone, Copy)]
pub(crate) struct LayerAlphaScan<'a> {
    /// Full document dimensions `(width, height)`.
    pub(crate) dims: (u32, u32),
    /// Source RGBA pixel slice.
    pub(crate) px_all: &'a [[f32; 4]],
    /// Fast path when no mask or fill adjustment applies.
    pub(crate) simple_raster: bool,
    /// Optional fill adjustment descriptor.
    pub(crate) fill_adj: Option<&'a LayerAdjustment>,
    /// Optional raster mask plane (feathered or raw).
    pub(crate) raster_mask: Option<&'a [f32]>,
    /// Raster mask density in `0..=1`.
    pub(crate) mask_density: f32,
    /// Optional rasterized vector mask plane.
    pub(crate) vector_mask: Option<&'a [f32]>,
}

/// Shared immutable context for single-pixel cached tree evaluation.
#[derive(Clone, Copy)]
pub(crate) struct PixelContext<'a> {
    /// Document snapshot being sampled.
    pub(crate) state: &'a State,
    /// Precomputed per-layer tone tables.
    pub(crate) tables: &'a [Option<[Tone; 4]>],
    /// Row-major pixel index in the full document.
    pub(crate) index: usize,
    /// Pixel column.
    pub(crate) x: u32,
    /// Pixel row.
    pub(crate) y: u32,
    /// Full document dimensions.
    pub(crate) doc_dims: (u32, u32),
}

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

/// Source and underlying ramp stops `[black_lo, black_hi, white_lo, white_hi]` for one Blend-If channel.
#[derive(Clone, Copy, Data, Debug, Deserialize, New, PartialEq, Serialize)]
pub struct BlendIfChannel {
    /// Active-layer knockout ramp `[black_lo, black_hi, white_lo, white_hi]` in `0..=1`.
    #[get(type(copy))]
    pub(crate) this_layer: [f32; 4],
    /// Underlying composite knockout ramp `[black_lo, black_hi, white_lo, white_hi]` in `0..=1`.
    #[get(type(copy))]
    pub(crate) underlying_layer: [f32; 4],
}

/// Complete Photoshop Blend-If configuration across Gray, Red, Green, and Blue channels.
#[derive(Clone, Copy, Data, Debug, Default, Deserialize, New, PartialEq, Serialize)]
pub struct BlendIfConfig {
    /// Luminance (Gray) channel Blend-If ramps.
    #[get(type(copy))]
    #[serde(default)]
    pub(crate) gray: BlendIfChannel,
    /// Red channel Blend-If ramps.
    #[get(type(copy))]
    #[serde(default)]
    pub(crate) red: BlendIfChannel,
    /// Green channel Blend-If ramps.
    #[get(type(copy))]
    #[serde(default)]
    pub(crate) green: BlendIfChannel,
    /// Blue channel Blend-If ramps.
    #[get(type(copy))]
    #[serde(default)]
    pub(crate) blue: BlendIfChannel,
}

/// Hierarchical folder grouping layers with optional isolation, opacity, clipping, and mask.
#[derive(Clone, Data, Debug)]
pub struct LayerGroup {
    /// Unique positive group identifier.
    #[get(type(copy))]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) id: u32,
    /// Human-readable group name.
    #[get(skip)]
    #[get_mut(pub(crate))]
    #[set(pub(crate))]
    pub(crate) name: String,
    /// Optional parent group identifier for nested hierarchies.
    #[get(type(copy))]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) parent_group_id: Option<u32>,
    /// Whether the group and its descendants participate in rendering.
    #[get(type(copy))]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) visible: bool,
    /// UI disclosure state for layer tree panels.
    #[get(type(copy))]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) expanded: bool,
    /// Group opacity in the inclusive range `0..=1`.
    #[get(type(copy))]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) opacity: f32,
    /// Group compositing blend mode (`Blend::PassThrough` or any isolated blend mode).
    #[get(type(copy))]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) blend: Blend,
    /// Whether the group output is clipped to the immediate lower sibling's effective alpha.
    #[get(type(copy))]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) clipped: bool,
    /// Optional linear coverage mask applied to the group output.
    #[get(skip)]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) mask: Option<Arc<[f32]>>,
    /// Bypass flag keeping the stored group mask intact.
    #[get(type(copy))]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) mask_enabled: bool,
}

/// Partial property update applied atomically by [`Edit::SetGroupProps`].
#[derive(Clone, Data, Debug, Default, PartialEq)]
pub struct GroupProps {
    /// Optional new group name.
    #[get(skip)]
    pub(crate) name: Option<String>,
    /// Optional new parent group identifier (`Some(None)` moves to top level).
    #[get(type(copy))]
    pub(crate) parent_group_id: Option<Option<u32>>,
    /// Optional new visibility flag.
    #[get(type(copy))]
    pub(crate) visible: Option<bool>,
    /// Optional new opacity in `0..=1`.
    #[get(type(copy))]
    pub(crate) opacity: Option<f32>,
    /// Optional new blend mode (`Blend::PassThrough` or isolated mode).
    #[get(type(copy))]
    pub(crate) blend: Option<Blend>,
    /// Optional new clipping flag.
    #[get(type(copy))]
    pub(crate) clipped: Option<bool>,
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
    /// Non-destructive mask density in `0..=1` (`0` = transparent mask, `1` = full strength).
    #[get(type(copy))]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) mask_density: f32,
    /// Non-destructive mask feather radius in `0..=512` evaluated dynamically during rendering.
    #[get(type(copy))]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) mask_feather: f32,
    /// Whether layer-only transforms move the mask together with layer pixels.
    #[get(type(copy))]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) mask_linked: bool,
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
    /// Optional full Source + Underlying Gray/R/G/B Blend-If configuration.
    #[get(type(copy))]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) blend_if_config: Option<BlendIfConfig>,
    /// Optional logical layer group identifier.
    #[get(type(copy))]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) group_id: Option<u32>,
    /// Optional non-destructive adjustment applied dynamically to the underlying composite.
    #[get(skip)]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) adjustment: Option<LayerAdjustment>,
    /// Optional non-destructive layer style stack (drop shadow, glow, stroke, bevel, overlays).
    #[get(skip)]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) style: Option<LayerStyle>,
    /// Whether attached layer styles are rendered (non-destructive visibility toggle for Layer Comps).
    #[get(type(copy))]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) style_visible: bool,
    /// Cumulative layer translation offset `(x, y)` in pixels tracked for Layer Comps.
    #[get(type(copy))]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) position: (i32, i32),
    /// Optional non-destructive vector shape metadata.
    #[get(skip)]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) shape: Option<ShapeLayer>,
    /// Optional non-destructive resolution-independent vector mask.
    #[get(skip)]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) vector_mask: Option<VectorMask>,
    /// Optional editable typography specification.
    #[get(skip)]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) text_layer: Option<TextLayerData>,
    /// Optional non-destructive Smart Object source, cumulative transform, and filter stack.
    #[get(skip)]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) smart_object: Option<SmartObject>,
}

/// Horizontal or vertical document alignment guide line.
#[derive(Clone, Copy, Data, Debug, Deserialize, New, PartialEq, Serialize)]
pub struct Guide {
    /// Horizontal or vertical orientation.
    #[get(type(copy))]
    pub(crate) orientation: GuideOrientation,
    /// Guide coordinate in document pixels.
    #[get(type(copy))]
    pub(crate) position: f32,
    /// Display linear RGBA color.
    #[get(type(copy))]
    pub(crate) color: [f32; 4],
}

/// Non-printing document grid overlay specification.
#[derive(Clone, Copy, Data, Debug, Deserialize, New, PartialEq, Serialize)]
pub struct GridConfig {
    /// Whether the grid overlay is visible.
    #[get(type(copy))]
    pub(crate) enabled: bool,
    /// Major gridline spacing in document pixels (`1..=4096`).
    #[get(type(copy))]
    pub(crate) spacing: f32,
    /// Number of subdivisions per major grid cell (`1..=64`).
    #[get(type(copy))]
    pub(crate) subdivisions: u32,
    /// Gridline display linear RGBA color.
    #[get(type(copy))]
    pub(crate) color: [f32; 4],
}

/// Named artboard frame inside a multi-artboard document canvas.
#[derive(Clone, Data, Debug, Deserialize, New, PartialEq, Serialize)]
pub struct Artboard {
    /// Unique positive artboard identifier.
    #[get(type(copy))]
    pub(crate) id: u32,
    /// Human-readable artboard name.
    #[get(skip)]
    pub(crate) name: String,
    /// Left origin coordinate in document pixels.
    #[get(type(copy))]
    pub(crate) x: i32,
    /// Top origin coordinate in document pixels.
    #[get(type(copy))]
    pub(crate) y: i32,
    /// Positive artboard width in pixels.
    #[get(type(copy))]
    pub(crate) width: u32,
    /// Positive artboard height in pixels.
    #[get(type(copy))]
    pub(crate) height: u32,
    /// Optional linear RGBA artboard matte color.
    #[get(type(copy))]
    pub(crate) background: Option<[f32; 4]>,
}

/// Rectangular web/asset export slice region attached to a document.
#[derive(Clone, Data, Debug, Deserialize, New, PartialEq, Serialize)]
pub struct Slice {
    /// Unique positive slice identifier.
    #[get(type(copy))]
    pub(crate) id: u32,
    /// Human-readable slice label.
    #[get(skip)]
    pub(crate) name: String,
    /// Left origin coordinate in pixels.
    #[get(type(copy))]
    pub(crate) x: u32,
    /// Top origin coordinate in pixels.
    #[get(type(copy))]
    pub(crate) y: u32,
    /// Positive slice width in pixels.
    #[get(type(copy))]
    pub(crate) width: u32,
    /// Positive slice height in pixels.
    #[get(type(copy))]
    pub(crate) height: u32,
    /// Optional destination URL metadata for web export.
    #[get(skip)]
    pub(crate) url: String,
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
    /// Hierarchical layer groups referenced by layer `group_id` and nested `parent_group_id`.
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    #[set(pub(crate))]
    pub(crate) groups: Vec<LayerGroup>,
    /// Document layout alignment guides.
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    #[set(pub(crate))]
    pub(crate) guides: Vec<Guide>,
    /// Document grid overlay configuration.
    #[get(pub(crate), type(copy))]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) grid: GridConfig,
    /// Multi-artboard frame definitions.
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    #[set(pub(crate))]
    pub(crate) artboards: Vec<Artboard>,
    /// Rectangular asset export slices.
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    #[set(pub(crate))]
    pub(crate) slices: Vec<Slice>,
    /// Named Photoshop Layer Comps capturing visibility, position, and appearance snapshots.
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    #[set(pub(crate))]
    pub(crate) layer_comps: Vec<LayerComp>,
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
    /// RAII cache-partition ownership token isolating sharded entries and auto-evicting on final drop.
    #[get(pub(crate))]
    #[get_mut(skip)]
    #[set(skip)]
    pub(crate) cache_owner: Arc<DocCacheGuard>,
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
