use super::*;

/// Precomputed scalar silhouette, blur, and morphology planes for one active [`LayerStyle`].
#[derive(Clone, Debug)]
pub(crate) struct CachedStyleHalos {
    /// Effective layer silhouette alpha plane over the halo dimensions.
    pub(crate) eff_alpha: Arc<[f32]>,
    /// Pre-blurred drop shadow alpha plane.
    pub(crate) drop_shadow: Option<Arc<[f32]>>,
    /// Pre-blurred outer glow alpha plane.
    pub(crate) outer_glow: Option<Arc<[f32]>>,
    /// Pre-dilated outside stroke silhouette plane.
    pub(crate) stroke_outside_dilated: Option<Arc<[f32]>>,
    /// Pre-computed inside or center stroke ring plane.
    pub(crate) stroke_interior_ring: Option<Arc<[f32]>>,
    /// Pre-blurred satin alpha plane.
    pub(crate) satin: Option<Arc<[f32]>>,
    /// Pre-blurred inverted alpha plane for inner shadow.
    pub(crate) inner_shadow: Option<Arc<[f32]>>,
    /// Pre-blurred inner glow plane.
    pub(crate) inner_glow: Option<Arc<[f32]>>,
    /// Pre-blurred bevel height-map plane.
    pub(crate) bevel_height: Option<Arc<[f32]>>,
    /// Approximate memory footprint of all cached planes in bytes.
    pub(crate) bytes: usize,
}

/// Resolved style halo buffer together with its full dimensions and tile offset.
pub(crate) struct ResolvedStyleHalos {
    /// Precomputed style halo planes.
    pub(crate) halos: Arc<CachedStyleHalos>,
    /// Dimensions `(width, height)` covered by `halos`.
    pub(crate) halo_dims: (u32, u32),
    /// Offset `(x, y)` inside `halos` corresponding to the working tile origin.
    pub(crate) halo_off: (u32, u32),
}

/// Content-addressed key for full-frame [`CachedStyleHalos`] lookup without ABA collisions.
#[derive(Clone)]
pub(crate) struct StyleHalosKey {
    /// Backing layer pixel buffer identity.
    pub(crate) image_arc: Arc<Rgba32FImage>,
    /// Optional fill-layer adjustment generating alpha.
    pub(crate) adjustment: Option<LayerAdjustment>,
    /// Optional backing raster mask buffer identity.
    pub(crate) mask_arc: Option<Arc<[f32]>>,
    /// Whether raster mask is enabled.
    pub(crate) mask_enabled: bool,
    /// Bit pattern of non-destructive mask density.
    pub(crate) mask_density_bits: u32,
    /// Bit pattern of non-destructive mask feather radius.
    pub(crate) mask_feather_bits: u32,
    /// Optional enabled vector mask geometry and feathering.
    pub(crate) vector_mask: Option<VectorMask>,
    /// Bit pattern of layer opacity.
    pub(crate) opacity_bits: u32,
    /// Full document dimensions `(width, height)`.
    pub(crate) doc_dims: (u32, u32),
    /// Active layer style parameters.
    pub(crate) style: LayerStyle,
}

/// Exact render-affecting fingerprint for one [`Layer`] holding strong `Arc` handles to prevent ABA reuse.
#[derive(Clone)]
pub(crate) struct LayerFingerprint {
    /// Backing layer pixel buffer identity.
    pub(crate) image_arc: Arc<Rgba32FImage>,
    /// Optional backing raster mask buffer identity.
    pub(crate) mask_arc: Option<Arc<[f32]>>,
    /// Visibility flag.
    pub(crate) visible: bool,
    /// Layer opacity float bits.
    pub(crate) opacity_bits: u32,
    /// Compositing blend mode.
    pub(crate) blend: Blend,
    /// Clipping flag.
    pub(crate) clipped: bool,
    /// Mask enabled flag.
    pub(crate) mask_enabled: bool,
    /// Mask density float bits.
    pub(crate) mask_density_bits: u32,
    /// Mask feather float bits.
    pub(crate) mask_feather_bits: u32,
    /// Tone curve float bits.
    pub(crate) curves_bits: [[u32; 5]; 4],
    /// Fill opacity float bits.
    pub(crate) fill_opacity_bits: u32,
    /// Legacy Blend-If float bits.
    pub(crate) blend_if_bits: Option<[u32; 4]>,
    /// Extended Blend-If configuration.
    pub(crate) blend_if_config: Option<BlendIfConfig>,
    /// Logical parent group id.
    pub(crate) group_id: Option<u32>,
    /// Non-destructive adjustment payload.
    pub(crate) adjustment: Option<LayerAdjustment>,
    /// Non-destructive layer style payload.
    pub(crate) style: Option<LayerStyle>,
    /// Whether layer style is visible.
    pub(crate) style_visible: bool,
    /// Optional non-destructive vector mask.
    pub(crate) vector_mask: Option<VectorMask>,
}

/// Exact render-affecting fingerprint for one [`LayerGroup`].
#[derive(Clone)]
pub(crate) struct GroupFingerprint {
    /// Group identifier.
    pub(crate) id: u32,
    /// Parent group identifier.
    pub(crate) parent_group_id: Option<u32>,
    /// Group visibility flag.
    pub(crate) visible: bool,
    /// Group opacity float bits.
    pub(crate) opacity_bits: u32,
    /// Group blend mode.
    pub(crate) blend: Blend,
    /// Group clipping flag.
    pub(crate) clipped: bool,
    /// Optional group mask buffer identity.
    pub(crate) mask_arc: Option<Arc<[f32]>>,
    /// Group mask enabled flag.
    pub(crate) mask_enabled: bool,
}

/// Exact key identifying a full or prefix rendered composite buffer.
#[derive(Clone)]
pub(crate) struct CompositeCacheKey {
    /// Ordered layer fingerprints bottom-to-top.
    pub(crate) layers: Vec<LayerFingerprint>,
    /// Ordered group fingerprints.
    pub(crate) groups: Vec<GroupFingerprint>,
    /// Canvas dimensions `(width, height)`.
    pub(crate) doc_dims: (u32, u32),
}

/// Cached full-frame rasterized [`VectorMask`] plane.
pub(crate) struct VectorMaskCacheEntry {
    /// Owning document identifier.
    pub(crate) doc_id: u64,
    /// Target document dimensions.
    pub(crate) dims: (u32, u32),
    /// Exact vector mask definition.
    pub(crate) mask: VectorMask,
    /// Cached row-major coverage plane.
    pub(crate) plane: Arc<[f32]>,
    /// Byte size of the cached plane.
    pub(crate) bytes: usize,
}

/// Cached full-frame feathered raster mask plane.
pub(crate) struct FeatheredMaskCacheEntry {
    /// Owning document identifier.
    pub(crate) doc_id: u64,
    /// Backing raw mask allocation identity.
    pub(crate) src_arc: Arc<[f32]>,
    /// Document dimensions.
    pub(crate) dims: (u32, u32),
    /// Feather radius float bits.
    pub(crate) feather_bits: u32,
    /// Cached blurred mask plane.
    pub(crate) plane: Arc<[f32]>,
    /// Byte size of the cached plane.
    pub(crate) bytes: usize,
}

/// Cached rasterized [`ShapeLayer`] image.
pub(crate) struct ShapeCacheEntry {
    /// Owning document identifier.
    pub(crate) doc_id: u64,
    /// Target dimensions.
    pub(crate) dims: (u32, u32),
    /// Exact shape definition.
    pub(crate) shape: ShapeLayer,
    /// Rasterized RGBA32F image.
    pub(crate) image: Arc<Rgba32FImage>,
    /// Byte size of the cached image.
    pub(crate) bytes: usize,
}

/// Cached rasterized [`TextLayerData`] image.
pub(crate) struct TextCacheEntry {
    /// Owning document identifier.
    pub(crate) doc_id: u64,
    /// Target dimensions.
    pub(crate) dims: (u32, u32),
    /// Exact typography definition.
    pub(crate) text: TextLayerData,
    /// Rasterized RGBA32F image.
    pub(crate) image: Arc<Rgba32FImage>,
    /// Byte size of the cached image.
    pub(crate) bytes: usize,
}

/// Cached rendered [`SmartObject`] canvas image.
pub(crate) struct SmartCacheEntry {
    /// Owning document identifier.
    pub(crate) doc_id: u64,
    /// Immutable source image allocation identity.
    pub(crate) source_arc: Arc<Rgba32FImage>,
    /// Target canvas dimensions.
    pub(crate) dims: (u32, u32),
    /// Transform matrix float bits.
    pub(crate) transform_bits: [[u64; 3]; 3],
    /// Resampling kernel.
    pub(crate) resample_filter: ResampleFilter,
    /// Exact Smart Filter stack.
    pub(crate) filters: Vec<SmartFilter>,
    /// Cached rendered canvas image.
    pub(crate) image: Arc<Rgba32FImage>,
    /// Byte size of the cached image.
    pub(crate) bytes: usize,
}

/// Cached full-frame [`CachedStyleHalos`] entry.
pub(crate) struct StyleHalosCacheEntry {
    /// Owning document identifier.
    pub(crate) doc_id: u64,
    /// Exact silhouette and style key.
    pub(crate) key: StyleHalosKey,
    /// Cached halo planes.
    pub(crate) halos: Arc<CachedStyleHalos>,
}

/// Cached rendered full-document or bottom-prefix composite image.
pub(crate) struct CompositeCacheEntry {
    /// Owning document identifier.
    pub(crate) doc_id: u64,
    /// Exact stack fingerprint key.
    pub(crate) key: CompositeCacheKey,
    /// Rendered linear RGBA32F composite.
    pub(crate) image: Arc<Rgba32FImage>,
    /// Byte size of the rendered composite.
    pub(crate) bytes: usize,
}

/// Per-document byte footprint and hit/miss counters stored inside one cache shard.
#[derive(Clone, Copy, Default)]
pub(crate) struct DocCacheStats {
    /// Live cached bytes owned by this document.
    pub(crate) bytes: usize,
    /// Live cached entries owned by this document.
    pub(crate) entries: usize,
    /// Cumulative cache hits for this document.
    pub(crate) hits: u64,
    /// Cumulative cache misses for this document.
    pub(crate) misses: u64,
}

/// RAII ownership handle isolating a document's sharded cache partition and reclaiming it on final drop.
#[derive(Debug, Getter)]
pub(crate) struct DocCacheGuard {
    /// Unique monotonic document identifier.
    #[get(pub(crate), type(copy))]
    pub(crate) doc_id: u64,
}

/// One independent shard of the 16-way sharded bounded LRU render cache.
#[derive(Default)]
pub(crate) struct CacheShard {
    /// Cached vector mask planes.
    pub(crate) vector_masks: VecDeque<VectorMaskCacheEntry>,
    /// Cached feathered raster mask planes.
    pub(crate) feathered_masks: VecDeque<FeatheredMaskCacheEntry>,
    /// Cached shape layer rasters.
    pub(crate) shapes: VecDeque<ShapeCacheEntry>,
    /// Cached text layer rasters.
    pub(crate) texts: VecDeque<TextCacheEntry>,
    /// Cached Smart Object rasters.
    pub(crate) smarts: VecDeque<SmartCacheEntry>,
    /// Cached full-frame layer style halos.
    pub(crate) style_halos: VecDeque<StyleHalosCacheEntry>,
    /// Cached full-frame and prefix layer-stack composites.
    pub(crate) composites: VecDeque<CompositeCacheEntry>,
    /// Per-document byte accounting and telemetry inside this shard.
    pub(crate) doc_stats: BTreeMap<u64, DocCacheStats>,
    /// Running approximate memory footprint across all entries in this shard.
    pub(crate) shard_bytes: usize,
    /// Total live entry count across all tables in this shard.
    pub(crate) shard_entries: usize,
}

/// Process-wide 16-way sharded render cache with per-document fairness quotas and atomic telemetry.
pub(crate) struct ShardedRenderCache {
    /// Independent cache shards indexed by `doc_id & 15`.
    pub(crate) shards: [Mutex<CacheShard>; RENDER_CACHE_SHARDS],
    /// Configurable global memory budget in bytes.
    pub(crate) budget_bytes: AtomicUsize,
    /// Exact total cached bytes across all shards.
    pub(crate) global_bytes: AtomicUsize,
    /// Exact total cached entries across all shards.
    pub(crate) global_entries: AtomicUsize,
    /// Number of documents currently holding nonzero cached bytes.
    pub(crate) active_docs: AtomicUsize,
    /// Cumulative cache hits across all shards.
    pub(crate) global_hits: AtomicU64,
    /// Cumulative cache misses across all shards.
    pub(crate) global_misses: AtomicU64,
    /// Cumulative cache evictions across all shards.
    pub(crate) global_evictions: AtomicU64,
}

/// Snapshot of global and per-document sharded render cache memory usage and telemetry.
#[derive(Clone, Copy, Debug, Default, Eq, Getter, PartialEq)]
pub struct RenderCacheStats {
    /// Total cached bytes across all 16 render cache shards.
    #[get(type(copy))]
    pub(crate) global_bytes: usize,
    /// Cumulative cache hits across all shards.
    #[get(type(copy))]
    pub(crate) global_hits: u64,
    /// Cumulative cache misses across all shards.
    #[get(type(copy))]
    pub(crate) global_misses: u64,
    /// Cumulative entry evictions across all shards.
    #[get(type(copy))]
    pub(crate) global_evictions: u64,
    /// Total live cached entries across all shards.
    #[get(type(copy))]
    pub(crate) global_entries: usize,
    /// Number of documents currently holding nonzero cached bytes.
    #[get(type(copy))]
    pub(crate) active_documents: usize,
    /// Unique identifier of the queried document.
    #[get(type(copy))]
    pub(crate) doc_id: u64,
    /// Cached bytes currently attributed to `doc_id`.
    #[get(type(copy))]
    pub(crate) doc_bytes: usize,
    /// Cumulative cache hits recorded for `doc_id`.
    #[get(type(copy))]
    pub(crate) doc_hits: u64,
    /// Cumulative cache misses recorded for `doc_id`.
    #[get(type(copy))]
    pub(crate) doc_misses: u64,
    /// Live cached entries currently attributed to `doc_id`.
    #[get(type(copy))]
    pub(crate) doc_entries: usize,
}
