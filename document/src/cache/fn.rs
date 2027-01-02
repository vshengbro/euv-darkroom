use super::*;

/// Returns a reference to the process-wide render cache mutex.
///
/// # Returns
///
/// - `&'static Mutex<RenderCache>` - Initialized render cache mutex.
fn render_cache_lock() -> &'static Mutex<RenderCache> {
    RENDER_CACHE.get_or_init(|| Mutex::new(RenderCache::default()))
}

/// Clears all cached raster, mask, style-halo, and composite entries immediately.
pub(crate) fn clear_global_render_cache() {
    if let Ok(mut guard) = render_cache_lock().lock() {
        guard.vector_masks.clear();
        guard.feathered_masks.clear();
        guard.shapes.clear();
        guard.texts.clear();
        guard.smarts.clear();
        guard.style_halos.clear();
        guard.composites.clear();
        guard.total_bytes = 0;
    }
}

/// Evicts oldest entries across all cache tables until total footprint stays within budget.
///
/// # Arguments
///
/// - `&mut RenderCache` - Mutable cache store.
fn evict_cache_to_budget(cache: &mut RenderCache) {
    while cache.total_bytes > MAX_CACHE_TOTAL_BYTES {
        let mut evicted: bool = false;
        if let Some(old) = cache.composites.pop_front() {
            cache.total_bytes = cache.total_bytes.saturating_sub(old.bytes);
            evicted = true;
        } else if let Some(old) = cache.style_halos.pop_front() {
            cache.total_bytes = cache.total_bytes.saturating_sub(old.halos.bytes);
            evicted = true;
        } else if let Some(old) = cache.smarts.pop_front() {
            cache.total_bytes = cache.total_bytes.saturating_sub(old.bytes);
            evicted = true;
        } else if let Some(old) = cache.shapes.pop_front() {
            cache.total_bytes = cache.total_bytes.saturating_sub(old.bytes);
            evicted = true;
        } else if let Some(old) = cache.texts.pop_front() {
            cache.total_bytes = cache.total_bytes.saturating_sub(old.bytes);
            evicted = true;
        } else if let Some(old) = cache.vector_masks.pop_front() {
            cache.total_bytes = cache.total_bytes.saturating_sub(old.bytes);
            evicted = true;
        } else if let Some(old) = cache.feathered_masks.pop_front() {
            cache.total_bytes = cache.total_bytes.saturating_sub(old.bytes);
            evicted = true;
        }
        if !evicted {
            break;
        }
    }
}

/// Compares two optional mask `Arc` handles by pointer identity.
///
/// # Arguments
///
/// - `&Option<Arc<[f32]>>` - First mask handle.
/// - `&Option<Arc<[f32]>>` - Second mask handle.
///
/// # Returns
///
/// - `bool` - `true` when both are `None` or point to the identical allocation.
fn opt_mask_arc_eq(a: &Option<Arc<[f32]>>, b: &Option<Arc<[f32]>>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(x), Some(y)) => Arc::ptr_eq(x, y),
        _ => false,
    }
}

/// Compares two [`LayerFingerprint`] snapshots for exact render equality.
///
/// # Arguments
///
/// - `&LayerFingerprint` - First fingerprint.
/// - `&LayerFingerprint` - Second fingerprint.
///
/// # Returns
///
/// - `bool` - `true` when every render-affecting property matches bit-for-bit.
fn layer_fp_eq(a: &LayerFingerprint, b: &LayerFingerprint) -> bool {
    Arc::ptr_eq(&a.image_arc, &b.image_arc)
        && opt_mask_arc_eq(&a.mask_arc, &b.mask_arc)
        && a.visible == b.visible
        && a.opacity_bits == b.opacity_bits
        && a.blend == b.blend
        && a.clipped == b.clipped
        && a.mask_enabled == b.mask_enabled
        && a.mask_density_bits == b.mask_density_bits
        && a.mask_feather_bits == b.mask_feather_bits
        && a.curves_bits == b.curves_bits
        && a.fill_opacity_bits == b.fill_opacity_bits
        && a.blend_if_bits == b.blend_if_bits
        && a.blend_if_config == b.blend_if_config
        && a.group_id == b.group_id
        && a.adjustment == b.adjustment
        && a.style == b.style
        && a.style_visible == b.style_visible
        && a.vector_mask == b.vector_mask
}

/// Compares two [`GroupFingerprint`] snapshots for exact render equality.
///
/// # Arguments
///
/// - `&GroupFingerprint` - First fingerprint.
/// - `&GroupFingerprint` - Second fingerprint.
///
/// # Returns
///
/// - `bool` - `true` when every group render property matches.
fn group_fp_eq(a: &GroupFingerprint, b: &GroupFingerprint) -> bool {
    a.id == b.id
        && a.parent_group_id == b.parent_group_id
        && a.visible == b.visible
        && a.opacity_bits == b.opacity_bits
        && a.blend == b.blend
        && a.clipped == b.clipped
        && opt_mask_arc_eq(&a.mask_arc, &b.mask_arc)
        && a.mask_enabled == b.mask_enabled
}

/// Compares two [`CompositeCacheKey`] snapshots for exact equality.
///
/// # Arguments
///
/// - `&CompositeCacheKey` - First key.
/// - `&CompositeCacheKey` - Second key.
///
/// # Returns
///
/// - `bool` - `true` when dimensions, groups, and all layers match.
fn composite_key_eq(a: &CompositeCacheKey, b: &CompositeCacheKey) -> bool {
    a.doc_dims == b.doc_dims
        && a.layers.len() == b.layers.len()
        && a.groups.len() == b.groups.len()
        && a.layers
            .iter()
            .zip(b.layers.iter())
            .all(|(x, y): (&LayerFingerprint, &LayerFingerprint)| layer_fp_eq(x, y))
        && a.groups
            .iter()
            .zip(b.groups.iter())
            .all(|(x, y): (&GroupFingerprint, &GroupFingerprint)| group_fp_eq(x, y))
}

/// Compares two [`StyleHalosKey`] snapshots for exact silhouette and style equality.
///
/// # Arguments
///
/// - `&StyleHalosKey` - First key.
/// - `&StyleHalosKey` - Second key.
///
/// # Returns
///
/// - `bool` - `true` when silhouette inputs and style parameters match identically.
fn style_halos_key_eq(a: &StyleHalosKey, b: &StyleHalosKey) -> bool {
    a.doc_dims == b.doc_dims
        && Arc::ptr_eq(&a.image_arc, &b.image_arc)
        && opt_mask_arc_eq(&a.mask_arc, &b.mask_arc)
        && a.mask_enabled == b.mask_enabled
        && a.mask_density_bits == b.mask_density_bits
        && a.mask_feather_bits == b.mask_feather_bits
        && a.opacity_bits == b.opacity_bits
        && a.adjustment == b.adjustment
        && a.vector_mask == b.vector_mask
        && a.style == b.style
}

/// Builds a [`CompositeCacheKey`] for the full document snapshot.
///
/// # Arguments
///
/// - `&State` - Document snapshot.
/// - `(u32, u32)` - Document dimensions `(width, height)`.
///
/// # Returns
///
/// - `CompositeCacheKey` - Full-stack fingerprint key.
pub(crate) fn build_composite_key(state: &State, doc_dims: (u32, u32)) -> CompositeCacheKey {
    CompositeCacheKey {
        layers: state
            .get_layers()
            .iter()
            .map(LayerFingerprint::from_layer)
            .collect(),
        groups: state
            .get_groups()
            .iter()
            .map(GroupFingerprint::from_group)
            .collect(),
        doc_dims,
    }
}

/// Builds a [`StyleHalosKey`] for one unclipped layer with an active style.
///
/// # Arguments
///
/// - `&Layer` - Source layer.
/// - `&LayerStyle` - Active layer style.
/// - `(u32, u32)` - Full document dimensions `(width, height)`.
///
/// # Returns
///
/// - `StyleHalosKey` - Content-addressed style halo cache key.
pub(crate) fn build_style_halos_key(
    layer: &Layer,
    style: &LayerStyle,
    doc_dims: (u32, u32),
) -> StyleHalosKey {
    StyleHalosKey {
        image_arc: Arc::clone(layer.get_image()),
        adjustment: layer
            .get_adjustment()
            .filter(|adj: &&LayerAdjustment| adj.is_fill_layer())
            .cloned(),
        mask_arc: layer.mask.as_ref().map(Arc::clone),
        mask_enabled: layer.get_mask_enabled(),
        mask_density_bits: layer.get_mask_density().to_bits(),
        mask_feather_bits: layer.get_mask_feather().to_bits(),
        vector_mask: layer
            .get_vector_mask()
            .filter(|vm: &&VectorMask| vm.get_enabled())
            .cloned(),
        opacity_bits: layer.get_opacity().to_bits(),
        doc_dims,
        style: style.clone(),
    }
}

/// Looks up an already-cached full-frame [`VectorMask`] coverage plane without computing on miss.
///
/// # Arguments
///
/// - `&VectorMask` - Vector mask definition.
/// - `(u32, u32)` - Full document `(width, height)`.
///
/// # Returns
///
/// - `Option<Arc<[f32]>>` - Cached full-frame plane when present.
pub(crate) fn lookup_vector_mask_cached(mask: &VectorMask, dims: (u32, u32)) -> Option<Arc<[f32]>> {
    let mut guard: MutexGuard<'_, RenderCache> = render_cache_lock().lock().ok()?;
    let pos: usize = guard
        .vector_masks
        .iter()
        .position(|e: &VectorMaskCacheEntry| e.dims == dims && e.mask == *mask)?;
    let entry: VectorMaskCacheEntry = guard.vector_masks.remove(pos)?;
    let plane: Arc<[f32]> = Arc::clone(&entry.plane);
    guard.vector_masks.push_back(entry);
    Some(plane)
}

/// Looks up or computes and caches a full-frame [`VectorMask`] coverage plane.
///
/// # Arguments
///
/// - `&VectorMask` - Vector mask definition.
/// - `(u32, u32)` - Full document `(width, height)`.
///
/// # Returns
///
/// - `Arc<[f32]>` - Full-frame linear coverage plane.
pub(crate) fn cached_vector_mask(mask: &VectorMask, dims: (u32, u32)) -> Arc<[f32]> {
    if let Some(hit) = lookup_vector_mask_cached(mask, dims) {
        return hit;
    }
    let computed: Arc<[f32]> = Arc::from(rasterize_vector_mask(mask, dims));
    let bytes: usize = computed.len() * 4;
    if bytes <= MAX_CACHE_TOTAL_BYTES / 2
        && let Ok(mut guard) = render_cache_lock().lock()
        && !guard
            .vector_masks
            .iter()
            .any(|e: &VectorMaskCacheEntry| e.dims == dims && e.mask == *mask)
    {
        while guard.vector_masks.len() >= MAX_VECTOR_MASK_CACHE {
            if let Some(old) = guard.vector_masks.pop_front() {
                guard.total_bytes = guard.total_bytes.saturating_sub(old.bytes);
            }
        }
        guard.total_bytes = guard.total_bytes.saturating_add(bytes);
        guard.vector_masks.push_back(VectorMaskCacheEntry {
            dims,
            mask: mask.clone(),
            plane: Arc::clone(&computed),
            bytes,
        });
        evict_cache_to_budget(&mut guard);
    }
    computed
}

/// Looks up an already-cached full-frame feathered raster mask without computing on miss.
///
/// # Arguments
///
/// - `&Arc<[f32]>` - Raw raster mask allocation.
/// - `(u32, u32)` - Full document `(width, height)`.
/// - `f32` - Feather radius in pixels.
///
/// # Returns
///
/// - `Option<Arc<[f32]>>` - Cached feathered mask plane when present.
pub(crate) fn lookup_feathered_mask_cached(
    src_arc: &Arc<[f32]>,
    dims: (u32, u32),
    feather: f32,
) -> Option<Arc<[f32]>> {
    let fbits: u32 = feather.to_bits();
    let mut guard: MutexGuard<'_, RenderCache> = render_cache_lock().lock().ok()?;
    let pos: usize = guard
        .feathered_masks
        .iter()
        .position(|e: &FeatheredMaskCacheEntry| {
            e.dims == dims && e.feather_bits == fbits && Arc::ptr_eq(&e.src_arc, src_arc)
        })?;
    let entry: FeatheredMaskCacheEntry = guard.feathered_masks.remove(pos)?;
    let plane: Arc<[f32]> = Arc::clone(&entry.plane);
    guard.feathered_masks.push_back(entry);
    Some(plane)
}

/// Looks up or computes and caches a full-frame feathered raster mask plane.
///
/// # Arguments
///
/// - `&Arc<[f32]>` - Raw raster mask allocation.
/// - `(u32, u32)` - Full document `(width, height)`.
/// - `f32` - Feather radius in pixels.
///
/// # Returns
///
/// - `Arc<[f32]>` - Full-frame blurred mask plane.
pub(crate) fn cached_feathered_mask(
    src_arc: &Arc<[f32]>,
    dims: (u32, u32),
    feather: f32,
) -> Arc<[f32]> {
    if let Some(hit) = lookup_feathered_mask_cached(src_arc, dims, feather) {
        return hit;
    }
    let fbits: u32 = feather.to_bits();
    let computed: Arc<[f32]> = Arc::from(fast_blur_plane(src_arc, dims, feather));
    let bytes: usize = computed.len() * 4;
    if bytes <= MAX_CACHE_TOTAL_BYTES / 2
        && let Ok(mut guard) = render_cache_lock().lock()
        && !guard
            .feathered_masks
            .iter()
            .any(|e: &FeatheredMaskCacheEntry| {
                e.dims == dims && e.feather_bits == fbits && Arc::ptr_eq(&e.src_arc, src_arc)
            })
    {
        while guard.feathered_masks.len() >= MAX_FEATHERED_MASK_CACHE {
            if let Some(old) = guard.feathered_masks.pop_front() {
                guard.total_bytes = guard.total_bytes.saturating_sub(old.bytes);
            }
        }
        guard.total_bytes = guard.total_bytes.saturating_add(bytes);
        guard.feathered_masks.push_back(FeatheredMaskCacheEntry {
            src_arc: Arc::clone(src_arc),
            dims,
            feather_bits: fbits,
            plane: Arc::clone(&computed),
            bytes,
        });
        evict_cache_to_budget(&mut guard);
    }
    computed
}

/// Looks up or computes and caches a rasterized [`ShapeLayer`] image.
///
/// # Arguments
///
/// - `&ShapeLayer` - Shape specification.
/// - `(u32, u32)` - Target canvas `(width, height)`.
///
/// # Returns
///
/// - `Rgba32FImage` - Rasterized shape image.
pub(crate) fn cached_shape_raster(shape: &ShapeLayer, dims: (u32, u32)) -> Rgba32FImage {
    if let Ok(mut guard) = render_cache_lock().lock()
        && let Some(pos) = guard
            .shapes
            .iter()
            .position(|e: &ShapeCacheEntry| e.dims == dims && e.shape == *shape)
        && let Some(entry) = guard.shapes.remove(pos)
    {
        let hit: Arc<Rgba32FImage> = Arc::clone(&entry.image);
        guard.shapes.push_back(entry);
        return hit.as_ref().clone();
    }
    let rendered: Rgba32FImage = rasterize_shape_layer(shape, dims);
    let bytes: usize = rendered.as_raw().len() * 4;
    if bytes <= MAX_CACHE_TOTAL_BYTES / 2
        && let Ok(mut guard) = render_cache_lock().lock()
    {
        while guard.shapes.len() >= MAX_SHAPE_CACHE {
            if let Some(old) = guard.shapes.pop_front() {
                guard.total_bytes = guard.total_bytes.saturating_sub(old.bytes);
            }
        }
        guard.total_bytes = guard.total_bytes.saturating_add(bytes);
        guard.shapes.push_back(ShapeCacheEntry {
            dims,
            shape: shape.clone(),
            image: Arc::new(rendered.clone()),
            bytes,
        });
        evict_cache_to_budget(&mut guard);
    }
    rendered
}

/// Looks up or computes and caches a rasterized [`TextLayerData`] image.
///
/// # Arguments
///
/// - `&TextLayerData` - Typography specification.
/// - `(u32, u32)` - Target canvas `(width, height)`.
///
/// # Returns
///
/// - `Rgba32FImage` - Rasterized text image.
pub(crate) fn cached_text_raster(data: &TextLayerData, dims: (u32, u32)) -> Rgba32FImage {
    if let Ok(mut guard) = render_cache_lock().lock()
        && let Some(pos) = guard
            .texts
            .iter()
            .position(|e: &TextCacheEntry| e.dims == dims && e.text == *data)
        && let Some(entry) = guard.texts.remove(pos)
    {
        let hit: Arc<Rgba32FImage> = Arc::clone(&entry.image);
        guard.texts.push_back(entry);
        return hit.as_ref().clone();
    }
    let rendered: Rgba32FImage = rasterize_text_layer(data, dims);
    let bytes: usize = rendered.as_raw().len() * 4;
    if bytes <= MAX_CACHE_TOTAL_BYTES / 2
        && let Ok(mut guard) = render_cache_lock().lock()
    {
        while guard.texts.len() >= MAX_TEXT_CACHE {
            if let Some(old) = guard.texts.pop_front() {
                guard.total_bytes = guard.total_bytes.saturating_sub(old.bytes);
            }
        }
        guard.total_bytes = guard.total_bytes.saturating_add(bytes);
        guard.texts.push_back(TextCacheEntry {
            dims,
            text: data.clone(),
            image: Arc::new(rendered.clone()),
            bytes,
        });
        evict_cache_to_budget(&mut guard);
    }
    rendered
}

/// Looks up or evaluates and caches a rendered [`SmartObject`] canvas image.
///
/// # Arguments
///
/// - `&SmartObject` - Smart Object descriptor.
/// - `(u32, u32)` - Target canvas `(width, height)`.
///
/// # Returns
///
/// - `Result<Rgba32FImage, String>` - Rendered canvas image or error.
pub(crate) fn cached_smart_raster(
    smart: &SmartObject,
    dims: (u32, u32),
) -> Result<Rgba32FImage, String> {
    let source_arc: &Arc<Rgba32FImage> = smart.source_arc();
    let mat: [[f64; 3]; 3] = smart.get_transform();
    let transform_bits: [[u64; 3]; 3] = [
        [
            mat[0][0].to_bits(),
            mat[0][1].to_bits(),
            mat[0][2].to_bits(),
        ],
        [
            mat[1][0].to_bits(),
            mat[1][1].to_bits(),
            mat[1][2].to_bits(),
        ],
        [
            mat[2][0].to_bits(),
            mat[2][1].to_bits(),
            mat[2][2].to_bits(),
        ],
    ];
    let filter_kind: ResampleFilter = smart.get_resample_filter();
    let filters: &[SmartFilter] = smart.get_filters();
    if let Ok(mut guard) = render_cache_lock().lock()
        && let Some(pos) = guard.smarts.iter().position(|e: &SmartCacheEntry| {
            e.dims == dims
                && e.transform_bits == transform_bits
                && e.resample_filter == filter_kind
                && Arc::ptr_eq(&e.source_arc, source_arc)
                && e.filters.as_slice() == filters
        })
        && let Some(entry) = guard.smarts.remove(pos)
    {
        let hit: Arc<Rgba32FImage> = Arc::clone(&entry.image);
        guard.smarts.push_back(entry);
        return Ok(hit.as_ref().clone());
    }
    let rendered: Rgba32FImage = render_smart_object(smart, dims)?;
    let bytes: usize = rendered.as_raw().len() * 4;
    if bytes <= MAX_CACHE_TOTAL_BYTES / 2
        && let Ok(mut guard) = render_cache_lock().lock()
    {
        while guard.smarts.len() >= MAX_SMART_CACHE {
            if let Some(old) = guard.smarts.pop_front() {
                guard.total_bytes = guard.total_bytes.saturating_sub(old.bytes);
            }
        }
        guard.total_bytes = guard.total_bytes.saturating_add(bytes);
        guard.smarts.push_back(SmartCacheEntry {
            source_arc: Arc::clone(source_arc),
            dims,
            transform_bits,
            resample_filter: filter_kind,
            filters: filters.to_vec(),
            image: Arc::new(rendered.clone()),
            bytes,
        });
        evict_cache_to_budget(&mut guard);
    }
    Ok(rendered)
}

/// Looks up precomputed full-frame [`CachedStyleHalos`] for an unclipped styled layer without computing on miss.
///
/// # Arguments
///
/// - `&StyleHalosKey` - Content-addressed silhouette and style key.
///
/// # Returns
///
/// - `Option<Arc<CachedStyleHalos>>` - Cached full-frame halos when present.
pub(crate) fn lookup_style_halos_full(key: &StyleHalosKey) -> Option<Arc<CachedStyleHalos>> {
    let mut guard: MutexGuard<'_, RenderCache> = render_cache_lock().lock().ok()?;
    let pos: usize = guard
        .style_halos
        .iter()
        .position(|e: &StyleHalosCacheEntry| style_halos_key_eq(&e.key, key))?;
    let entry: StyleHalosCacheEntry = guard.style_halos.remove(pos)?;
    let halos: Arc<CachedStyleHalos> = Arc::clone(&entry.halos);
    guard.style_halos.push_back(entry);
    Some(halos)
}

/// Stores full-frame [`CachedStyleHalos`] into the bounded LRU cache.
///
/// # Arguments
///
/// - `StyleHalosKey` - Silhouette and style key.
/// - `Arc<CachedStyleHalos>` - Computed full-frame halos.
pub(crate) fn store_style_halos_full(key: StyleHalosKey, halos: Arc<CachedStyleHalos>) {
    let bytes: usize = halos.bytes;
    if bytes > MAX_CACHE_TOTAL_BYTES / 2 {
        return;
    }
    if let Ok(mut guard) = render_cache_lock().lock() {
        if guard
            .style_halos
            .iter()
            .any(|e: &StyleHalosCacheEntry| style_halos_key_eq(&e.key, &key))
        {
            return;
        }
        while guard.style_halos.len() >= MAX_STYLE_HALO_CACHE {
            if let Some(old) = guard.style_halos.pop_front() {
                guard.total_bytes = guard.total_bytes.saturating_sub(old.halos.bytes);
            }
        }
        guard.total_bytes = guard.total_bytes.saturating_add(bytes);
        guard
            .style_halos
            .push_back(StyleHalosCacheEntry { key, halos });
        evict_cache_to_budget(&mut guard);
    }
}

/// Looks up an exact cached full-frame or prefix composite image.
///
/// # Arguments
///
/// - `&CompositeCacheKey` - Stack fingerprint key.
///
/// # Returns
///
/// - `Option<Arc<Rgba32FImage>>` - Cached composite when present.
pub(crate) fn lookup_composite_cache(key: &CompositeCacheKey) -> Option<Arc<Rgba32FImage>> {
    let mut guard: MutexGuard<'_, RenderCache> = render_cache_lock().lock().ok()?;
    let pos: usize = guard
        .composites
        .iter()
        .position(|e: &CompositeCacheEntry| composite_key_eq(&e.key, key))?;
    let entry: CompositeCacheEntry = guard.composites.remove(pos)?;
    let img: Arc<Rgba32FImage> = Arc::clone(&entry.image);
    guard.composites.push_back(entry);
    Some(img)
}

/// Looks up the longest cached bottom-prefix composite matching the leading layers of an ungrouped document.
///
/// # Arguments
///
/// - `&CompositeCacheKey` - Target full-document fingerprint key.
///
/// # Returns
///
/// - `Option<(usize, Arc<Rgba32FImage>)>` - `(prefix_layer_count, cached_canvas)` when a valid prefix matches.
pub(crate) fn lookup_prefix_composite(
    key: &CompositeCacheKey,
) -> Option<(usize, Arc<Rgba32FImage>)> {
    if !key.groups.is_empty() || key.layers.len() < 2 {
        return None;
    }
    let mut guard: MutexGuard<'_, RenderCache> = render_cache_lock().lock().ok()?;
    let mut best_idx: Option<usize> = None;
    let mut best_len: usize = 0;
    for (idx, entry) in guard.composites.iter().enumerate() {
        let k: usize = entry.key.layers.len();
        if !entry.key.groups.is_empty()
            || entry.key.doc_dims != key.doc_dims
            || k == 0
            || k >= key.layers.len()
            || k <= best_len
        {
            continue;
        }
        if key.layers[k].clipped {
            continue;
        }
        let matches: bool = entry
            .key
            .layers
            .iter()
            .zip(key.layers[..k].iter())
            .all(|(a, b): (&LayerFingerprint, &LayerFingerprint)| layer_fp_eq(a, b));
        if matches {
            best_len = k;
            best_idx = Some(idx);
        }
    }
    let idx: usize = best_idx?;
    let entry: CompositeCacheEntry = guard.composites.remove(idx)?;
    let img: Arc<Rgba32FImage> = Arc::clone(&entry.image);
    guard.composites.push_back(entry);
    Some((best_len, img))
}

/// Stores a rendered composite (full-document or bottom prefix) into the bounded LRU cache.
///
/// # Arguments
///
/// - `CompositeCacheKey` - Stack fingerprint key.
/// - `Arc<Rgba32FImage>` - Rendered linear RGBA32F image.
pub(crate) fn store_composite_cache(key: CompositeCacheKey, image: Arc<Rgba32FImage>) {
    let bytes: usize = image.as_raw().len() * 4;
    if bytes > MAX_CACHE_TOTAL_BYTES / 2 {
        return;
    }
    if let Ok(mut guard) = render_cache_lock().lock() {
        if guard
            .composites
            .iter()
            .any(|e: &CompositeCacheEntry| composite_key_eq(&e.key, &key))
        {
            return;
        }
        while guard.composites.len() >= MAX_COMPOSITE_CACHE {
            if let Some(old) = guard.composites.pop_front() {
                guard.total_bytes = guard.total_bytes.saturating_sub(old.bytes);
            }
        }
        guard.total_bytes = guard.total_bytes.saturating_add(bytes);
        guard
            .composites
            .push_back(CompositeCacheEntry { key, image, bytes });
        evict_cache_to_budget(&mut guard);
    }
}
