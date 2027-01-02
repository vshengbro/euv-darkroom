use super::*;

/// Inherent helpers for [`Blend`], bridging all 27 Photoshop modes to `darkroom-core`.
impl Blend {
    /// Return all 27 Photoshop layer blend modes in canonical UI order.
    ///
    /// # Returns
    ///
    /// - `&'static [Blend]` - Complete ordered slice of blend modes.
    pub fn all() -> &'static [Blend] {
        &ALL_BLENDS
    }

    /// Return all 28 group blend modes including `PassThrough`.
    ///
    /// # Returns
    ///
    /// - `&'static [Blend]` - Complete ordered slice of group blend modes.
    pub fn all_group_modes() -> &'static [Blend] {
        &ALL_GROUP_BLENDS
    }

    /// Convert this document blend mode to its `darkroom-core` equivalent.
    ///
    /// # Returns
    ///
    /// - `BlendMode` - Core HDR-safe blend mode.
    pub fn to_core_mode(self) -> BlendMode {
        match self {
            Self::Normal => BlendMode::Normal,
            Self::Multiply => BlendMode::Multiply,
            Self::Screen => BlendMode::Screen,
            Self::Overlay => BlendMode::Overlay,
            Self::Lighten => BlendMode::Lighten,
            Self::Darken => BlendMode::Darken,
            Self::Difference => BlendMode::Difference,
            Self::ColorDodge => BlendMode::ColorDodge,
            Self::ColorBurn => BlendMode::ColorBurn,
            Self::SoftLight => BlendMode::SoftLight,
            Self::HardLight => BlendMode::HardLight,
            Self::Exclusion => BlendMode::Exclusion,
            Self::Dissolve => BlendMode::Dissolve,
            Self::LinearBurn => BlendMode::LinearBurn,
            Self::DarkerColor => BlendMode::DarkerColor,
            Self::LinearDodge => BlendMode::LinearDodge,
            Self::LighterColor => BlendMode::LighterColor,
            Self::VividLight => BlendMode::VividLight,
            Self::LinearLight => BlendMode::LinearLight,
            Self::PinLight => BlendMode::PinLight,
            Self::HardMix => BlendMode::HardMix,
            Self::Subtract => BlendMode::Subtract,
            Self::Divide => BlendMode::Divide,
            Self::Hue => BlendMode::Hue,
            Self::Saturation => BlendMode::Saturation,
            Self::Color => BlendMode::Color,
            Self::Luminosity => BlendMode::Luminosity,
            Self::PassThrough => BlendMode::PassThrough,
        }
    }

    /// Convert a `darkroom-core` blend mode to its document equivalent.
    ///
    /// # Arguments
    ///
    /// - `BlendMode` - Core HDR-safe blend mode.
    ///
    /// # Returns
    ///
    /// - `Blend` - Document blend mode.
    pub fn from_core_mode(mode: BlendMode) -> Blend {
        match mode {
            BlendMode::Normal => Self::Normal,
            BlendMode::Multiply => Self::Multiply,
            BlendMode::Screen => Self::Screen,
            BlendMode::Overlay => Self::Overlay,
            BlendMode::Lighten => Self::Lighten,
            BlendMode::Darken => Self::Darken,
            BlendMode::Difference => Self::Difference,
            BlendMode::ColorDodge => Self::ColorDodge,
            BlendMode::ColorBurn => Self::ColorBurn,
            BlendMode::SoftLight => Self::SoftLight,
            BlendMode::HardLight => Self::HardLight,
            BlendMode::Exclusion => Self::Exclusion,
            BlendMode::Dissolve => Self::Dissolve,
            BlendMode::LinearBurn => Self::LinearBurn,
            BlendMode::DarkerColor => Self::DarkerColor,
            BlendMode::LinearDodge => Self::LinearDodge,
            BlendMode::LighterColor => Self::LighterColor,
            BlendMode::VividLight => Self::VividLight,
            BlendMode::LinearLight => Self::LinearLight,
            BlendMode::PinLight => Self::PinLight,
            BlendMode::HardMix => Self::HardMix,
            BlendMode::Subtract => Self::Subtract,
            BlendMode::Divide => Self::Divide,
            BlendMode::Hue => Self::Hue,
            BlendMode::Saturation => Self::Saturation,
            BlendMode::Color => Self::Color,
            BlendMode::Luminosity => Self::Luminosity,
            BlendMode::PassThrough => Self::PassThrough,
        }
    }

    /// Return the stable snake_case machine key for this blend mode.
    ///
    /// # Returns
    ///
    /// - `&'static str` - Machine-readable key.
    pub fn key(self) -> &'static str {
        self.to_core_mode().key()
    }

    /// Parse a blend mode from its case-insensitive machine key.
    ///
    /// # Arguments
    ///
    /// - `&str` - Blend key name.
    ///
    /// # Returns
    ///
    /// - `Option<Blend>` - Parsed blend mode when recognized.
    pub fn from_key(name: &str) -> Option<Blend> {
        BlendMode::from_key(name).map(Self::from_core_mode)
    }
}

/// Default identity ramp (`[0, 0, 1, 1]`) for a single Blend-If channel.
impl Default for BlendIfChannel {
    /// Returns an identity Blend-If channel whose ramps evaluate to `1.0` everywhere.
    ///
    /// # Returns
    ///
    /// - `Self` - Identity source and underlying ramps.
    fn default() -> Self {
        Self {
            this_layer: [0.0, 0.0, 1.0, 1.0],
            underlying_layer: [0.0, 0.0, 1.0, 1.0],
        }
    }
}

/// Inherent helpers and validation for [`BlendIfConfig`].
impl BlendIfConfig {
    /// Construct a Blend-If configuration with only the Gray this-layer ramp configured.
    ///
    /// # Arguments
    ///
    /// - `[f32; 4]` - Ordered luminance stops `[black_lo, black_hi, white_lo, white_hi]`.
    ///
    /// # Returns
    ///
    /// - `Self` - Configuration matching legacy luminance Blend-If.
    pub fn from_gray_this_layer(stops: [f32; 4]) -> Self {
        let mut cfg: Self = Self::default();
        cfg.set_gray(BlendIfChannel {
            this_layer: stops,
            underlying_layer: [0.0, 0.0, 1.0, 1.0],
        });
        cfg
    }

    /// Check whether every source and underlying ramp across Gray/R/G/B is identity.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when this configuration has no knockout effect.
    pub fn is_identity(&self) -> bool {
        *self == Self::default()
    }

    /// Validate that every ramp in Gray, Red, Green, and Blue is finite, ordered, and in `0..=1`.
    ///
    /// # Returns
    ///
    /// - `Result<(), String>` - `Ok(())` when valid or a Blend-If validation error.
    pub fn validate(&self) -> Result<(), String> {
        let channels: [BlendIfChannel; 4] = [
            self.get_gray(),
            self.get_red(),
            self.get_green(),
            self.get_blue(),
        ];
        let ok: bool = channels.iter().all(|ch: &BlendIfChannel| {
            validate_blend_if_ramp(ch.get_this_layer())
                && validate_blend_if_ramp(ch.get_underlying_layer())
        });
        if !ok {
            return Err(ERROR_BLEND_IF.into());
        }
        Ok(())
    }
}

/// Inherent accessors for [`GroupProps`].
impl GroupProps {
    /// Returns the optional group rename target by reference.
    ///
    /// # Returns
    ///
    /// - `Option<&String>` - Borrowed replacement name if specified.
    pub fn get_name(&self) -> Option<&String> {
        self.name.as_ref()
    }
}

/// Inherent accessors and geometry transforms for [`LayerGroup`].
impl LayerGroup {
    /// Returns the group name without cloning it.
    ///
    /// # Returns
    ///
    /// - `&String` - Stored UTF-8 group name.
    pub fn get_name_ref(&self) -> &String {
        &self.name
    }

    /// Returns the group's independent coverage mask even when bypassed.
    ///
    /// # Returns
    ///
    /// - `Option<&[f32]>` - Row-major group coverage weights.
    pub fn mask(&self) -> Option<&[f32]> {
        let Self { mask, .. } = self;
        mask.as_deref()
    }

    /// Resample the optional group mask using a document-wide geometry mapping function.
    ///
    /// # Arguments
    ///
    /// - `(u32, u32)` - Prior document dimensions `(width, height)`.
    /// - `F` - Geometry transform operating on the borrowed mask plane.
    ///
    /// # Returns
    ///
    /// - `Result<(), String>` - Success or mask dimension validation error.
    pub(crate) fn map_mask<F>(&mut self, dims: (u32, u32), op: F) -> Result<(), String>
    where
        F: FnOnce(&ImageBuffer<Luma<f32>, &[f32]>) -> ImageBuffer<Luma<f32>, Vec<f32>>,
    {
        if let Some(values) = self.mask() {
            let plane: ImageBuffer<Luma<f32>, &[f32]> =
                ImageBuffer::from_raw(dims.0, dims.1, values).ok_or(MASK_INVALID)?;
            self.set_mask(Some(op(&plane).into_raw().into()));
        }
        Ok(())
    }
}

/// Weighted measurements of a finite, straight-alpha composite.
impl LightStats {
    /// Population standard deviations for R, G, B and linear luminance.
    ///
    /// # Returns
    ///
    /// - `[f64; 4]` - Spread in linear units, zero for a single contributing sample.
    pub fn get_stddev(&self) -> [f64; 4] {
        if self.get_weight() == 0.0 {
            return [0.0; 4];
        }
        self.get_scatter()
            .map(|sum: f64| (sum / self.get_weight()).sqrt())
    }

    /// Incorporate one finite sample with positive weight using centered differences.
    ///
    /// # Arguments
    ///
    /// - `[f64; 4]` - Linear RGB and luminance.
    /// - `f64` - Effective coverage.
    fn add(&mut self, values: [f64; 4], weight: f64) {
        let prior: f64 = self.get_weight();
        let combined: f64 = prior + weight;
        let ratio: f64 = weight / combined;
        let cross: f64 = prior * ratio;
        for (i, x) in values.into_iter().enumerate() {
            let delta: f64 = x - self.get_mean()[i];
            self.get_mut_mean()[i] = if weight <= prior {
                self.get_mean()[i] + delta * ratio
            } else {
                x - delta * (prior / combined)
            };
            self.get_mut_scatter()[i] += delta * delta * cross;
            if self.get_count() == 0 {
                self.get_mut_minimum()[i] = x;
                self.get_mut_maximum()[i] = x;
            } else {
                self.get_mut_minimum()[i] = self.get_minimum()[i].min(x);
                self.get_mut_maximum()[i] = self.get_maximum()[i].max(x);
            }
        }
        self.set_count(self.get_count() + 1);
        self.set_weight(combined);
    }

    /// Merge a nonempty block, including both between-block and internal variance.
    ///
    /// # Arguments
    ///
    /// - `Self` - Completed measurements from the next block in image order.
    fn merge(&mut self, block: Self) {
        if block.get_count() == 0 {
            return;
        }
        if self.get_count() == 0 {
            *self = block;
            return;
        }
        self.add(block.get_mean(), block.get_weight());
        self.set_count(self.get_count() + block.get_count() - 1);
        for i in 0..4 {
            self.get_mut_scatter()[i] += block.get_scatter()[i];
            self.get_mut_minimum()[i] = self.get_minimum()[i].min(block.get_minimum()[i]);
            self.get_mut_maximum()[i] = self.get_maximum()[i].max(block.get_maximum()[i]);
        }
    }
}

/// Constructs documents and exposes their rendered and editable state.
impl Document {
    /// Creates a one-layer document from a validated image.
    ///
    /// # Arguments
    ///
    /// - `Rgba32FImage` - The initial straight-alpha linear HDR image.
    ///
    /// # Returns
    ///
    /// - `Result<Self, String>` - The new document or a validation error.
    pub fn new(image: Rgba32FImage) -> Result<Self, String> {
        validate_image(&image)?;
        let state: Arc<State> = Arc::new(State {
            layers: vec![Layer {
                name: LAYER_DEFAULT_NAME.into(),
                visible: true,
                opacity: 1.0,
                blend: Blend::Normal,
                clipped: false,
                mask: None,
                mask_enabled: true,
                mask_density: 1.0,
                mask_feather: 0.0,
                mask_linked: true,
                curves: IDENTITY_CURVES,
                image: Arc::new(image),
                fill_opacity: 1.0,
                lock_alpha: false,
                lock_pixels: false,
                blend_if: None,
                blend_if_config: None,
                group_id: None,
                adjustment: None,
                style: None,
                style_visible: true,
                position: (0, 0),
                shape: None,
                vector_mask: None,
                text_layer: None,
                smart_object: None,
            }],
            active: 0,
            selection: None,
            channels: BTreeMap::new(),
            groups: Vec::new(),
            guides: Vec::new(),
            grid: GridConfig::default(),
            artboards: Vec::new(),
            slices: Vec::new(),
            layer_comps: Vec::new(),
        });
        let history: History = History {
            states: vec![Arc::clone(&state)],
            labels: vec![HISTORY_INITIAL.to_owned()],
            cursor: 0,
        };
        Ok(Self {
            cache_owner: allocate_doc_cache_owner(),
            state,
            history: Arc::new(history),
        })
    }

    /// Creates a document from validated layers in bottom-to-top order.
    ///
    /// # Arguments
    ///
    /// - `Vec<Layer>` - Layers sharing one canvas dimensions.
    ///
    /// # Returns
    ///
    /// - `Result<Self, String>`: The new document or a validation error.
    pub fn from_layers(layers: Vec<Layer>) -> Result<Self, String> {
        if layers.is_empty() || layers.len() > MAX_LAYERS {
            return Err("invalid layer count".into());
        }
        let active: usize = layers.len() - 1;
        let state: Arc<State> = Arc::new(State {
            layers,
            active,
            selection: None,
            channels: BTreeMap::new(),
            groups: Vec::new(),
            guides: Vec::new(),
            grid: GridConfig::default(),
            artboards: Vec::new(),
            slices: Vec::new(),
            layer_comps: Vec::new(),
        });
        let previous: State = State {
            layers: Vec::new(),
            active: 0,
            selection: None,
            channels: BTreeMap::new(),
            groups: Vec::new(),
            guides: Vec::new(),
            grid: GridConfig::default(),
            artboards: Vec::new(),
            slices: Vec::new(),
            layer_comps: Vec::new(),
        };
        for layer in state.get_layers() {
            validate_name(layer.get_name_ref())?;
        }
        state.validate(&previous)?;
        let history: History = History {
            states: vec![Arc::clone(&state)],
            labels: vec![HISTORY_INITIAL.to_owned()],
            cursor: 0,
        };
        Ok(Self {
            cache_owner: allocate_doc_cache_owner(),
            state,
            history: Arc::new(history),
        })
    }

    /// Composites visible layers from bottom to top.
    ///
    /// Clipped layers multiply their effective alpha by the immediate lower layer's
    /// effective alpha. A clipped lower layer contributes its own clipping coverage
    /// recursively. A first layer or a hidden immediate base renders unclipped, while
    /// a visible base with zero opacity or transparency produces zero clip coverage.
    /// Non-destructive adjustment layers and layer styles are evaluated dynamically.
    ///
    /// # Returns
    ///
    /// - `Rgba32FImage` - The rendered straight-alpha linear HDR image.
    pub fn render(&self) -> Rgba32FImage {
        self.get_state().render_all_for_doc(self.doc_id())
    }

    /// Composites only the requested dirty rectangle `(x, y, width, height)` in global coordinates.
    ///
    /// Evaluates feathered masks and layer styles strictly over the minimally padded working region
    /// and composites plain stacks in an L1-cached single pass, avoiding full-frame work during
    /// interactive brushing and slider drags.
    ///
    /// # Arguments
    ///
    /// - `u32` - Dirty rectangle left column.
    /// - `u32` - Dirty rectangle top row.
    /// - `u32` - Dirty rectangle width in pixels.
    /// - `u32` - Dirty rectangle height in pixels.
    ///
    /// # Returns
    ///
    /// - `Result<Rgba32FImage, String>` - Rendered straight-alpha linear HDR tile or bounds error.
    pub fn render_region(
        &self,
        x: u32,
        y: u32,
        width: u32,
        height: u32,
    ) -> Result<Rgba32FImage, String> {
        let dims: (u32, u32) = self.get_state().dimensions();
        let _: (u32, u32) = rect_bounds(x, y, width, height, dims)?;
        Ok(self
            .get_state()
            .render_region_for_doc(self.doc_id(), x, y, width, height))
    }

    /// Returns all hierarchical layer groups defined in this document.
    ///
    /// # Returns
    ///
    /// - `&[LayerGroup]` - Slice of all layer groups.
    pub fn groups(&self) -> &[LayerGroup] {
        self.get_state().get_groups()
    }

    /// Looks up a hierarchical layer group by its unique identifier.
    ///
    /// # Arguments
    ///
    /// - `u32` - Group identifier.
    ///
    /// # Returns
    ///
    /// - `Option<&LayerGroup>` - Matching group when present.
    pub fn group(&self, id: u32) -> Option<&LayerGroup> {
        self.get_state()
            .get_groups()
            .iter()
            .find(|group: &&LayerGroup| group.get_id() == id)
    }

    /// Returns all layout alignment guides attached to this document.
    ///
    /// # Returns
    ///
    /// - `&[Guide]` - Slice of document guides.
    pub fn guides(&self) -> &[Guide] {
        self.get_state().get_guides()
    }

    /// Returns the document grid overlay configuration.
    ///
    /// # Returns
    ///
    /// - `GridConfig` - Active grid settings.
    pub fn grid(&self) -> GridConfig {
        self.get_state().get_grid()
    }

    /// Returns all artboard frames defined on this document.
    ///
    /// # Returns
    ///
    /// - `&[Artboard]` - Slice of artboards.
    pub fn artboards(&self) -> &[Artboard] {
        self.get_state().get_artboards()
    }

    /// Returns all export slice regions defined on this document.
    ///
    /// # Returns
    ///
    /// - `&[Slice]` - Slice of export slices.
    pub fn slices(&self) -> &[Slice] {
        self.get_state().get_slices()
    }

    /// Renders every artboard region using [`Document::render_region`], applying optional artboard matte backgrounds.
    ///
    /// # Returns
    ///
    /// - `Vec<(String, Rgba32FImage)>` - Ordered `(name, rendered_image)` pairs for all document artboards.
    pub fn export_artboards(&self) -> Vec<(String, Rgba32FImage)> {
        let (doc_w, doc_h): (u32, u32) = self.get_state().dimensions();
        let dw_i64: i64 = i64::from(doc_w);
        let dh_i64: i64 = i64::from(doc_h);
        self.artboards()
            .iter()
            .map(|ab: &Artboard| {
                let ab_w: u32 = ab.get_width();
                let ab_h: u32 = ab.get_height();
                let ax: i64 = i64::from(ab.get_x());
                let ay: i64 = i64::from(ab.get_y());
                let matte: Option<[f32; 4]> = ab.get_background();
                let in_bounds: bool = ax >= 0
                    && ay >= 0
                    && ax + i64::from(ab_w) <= dw_i64
                    && ay + i64::from(ab_h) <= dh_i64;
                if in_bounds
                    && matte.is_none()
                    && let Ok(img) = self.render_region(ax as u32, ay as u32, ab_w, ab_h)
                {
                    return (ab.get_name().to_owned(), img);
                }
                let fill_px: [f32; 4] = matte.unwrap_or([0.0; 4]);
                let mut out: Rgba32FImage = Rgba32FImage::from_pixel(ab_w, ab_h, Rgba(fill_px));
                let ix0: i64 = ax.max(0);
                let iy0: i64 = ay.max(0);
                let ix1: i64 = (ax + i64::from(ab_w)).min(dw_i64);
                let iy1: i64 = (ay + i64::from(ab_h)).min(dh_i64);
                if ix0 < ix1
                    && iy0 < iy1
                    && let Ok(region) = self.render_region(
                        ix0 as u32,
                        iy0 as u32,
                        (ix1 - ix0) as u32,
                        (iy1 - iy0) as u32,
                    )
                {
                    let dst_x0: u32 = (ix0 - ax) as u32;
                    let dst_y0: u32 = (iy0 - ay) as u32;
                    let rw: u32 = region.width();
                    let rh: u32 = region.height();
                    for ry in 0..rh {
                        for rx in 0..rw {
                            let src_px: [f32; 4] = region.get_pixel(rx, ry).0;
                            let ox: u32 = dst_x0 + rx;
                            let oy: u32 = dst_y0 + ry;
                            let final_px: [f32; 4] = if matte.is_some() {
                                BlendMode::Normal.composite_pixel(fill_px, src_px, ox, oy)
                            } else {
                                src_px
                            };
                            out.put_pixel(ox, oy, Rgba(final_px));
                        }
                    }
                }
                (ab.get_name().to_owned(), out)
            })
            .collect()
    }

    /// Renders every export slice region using [`Document::render_region`].
    ///
    /// # Returns
    ///
    /// - `Vec<(String, Rgba32FImage)>` - Ordered `(name, rendered_image)` pairs for all document slices.
    pub fn export_slices(&self) -> Vec<(String, Rgba32FImage)> {
        let (doc_w, doc_h): (u32, u32) = self.get_state().dimensions();
        self.slices()
            .iter()
            .map(|sl: &Slice| {
                let sx: u32 = sl.get_x();
                let sy: u32 = sl.get_y();
                let sw: u32 = sl.get_width();
                let sh: u32 = sl.get_height();
                if sx.saturating_add(sw) <= doc_w
                    && sy.saturating_add(sh) <= doc_h
                    && let Ok(img) = self.render_region(sx, sy, sw, sh)
                {
                    return (sl.get_name().to_owned(), img);
                }
                let mut out: Rgba32FImage = Rgba32FImage::from_pixel(sw, sh, Rgba([0.0; 4]));
                if sx < doc_w && sy < doc_h {
                    let rw: u32 = sw.min(doc_w - sx);
                    let rh: u32 = sh.min(doc_h - sy);
                    if let Ok(region) = self.render_region(sx, sy, rw, rh) {
                        for ry in 0..rh {
                            for rx in 0..rw {
                                out.put_pixel(rx, ry, *region.get_pixel(rx, ry));
                            }
                        }
                    }
                }
                (sl.get_name().to_owned(), out)
            })
            .collect()
    }

    /// Returns all named Photoshop Layer Comps stored in this document.
    ///
    /// # Returns
    ///
    /// - `&[LayerComp]` - Slice of saved Layer Comps.
    pub fn layer_comps(&self) -> &[LayerComp] {
        self.get_state().get_layer_comps()
    }

    /// Looks up a saved Layer Comp by its unique name.
    ///
    /// # Arguments
    ///
    /// - `&str` - Layer Comp name.
    ///
    /// # Returns
    ///
    /// - `Option<&LayerComp>` - Matching Layer Comp when present.
    pub fn layer_comp(&self, name: &str) -> Option<&LayerComp> {
        self.get_state()
            .get_layer_comps()
            .iter()
            .find(|comp: &&LayerComp| comp.get_name() == name)
    }

    /// Clears all process-wide cached vector, mask, style-halo, and composite render buffers.
    pub fn clear_render_cache() {
        clear_global_render_cache();
    }

    /// Returns this document's unique monotonic identifier used for sharded cache isolation.
    ///
    /// # Returns
    ///
    /// - `u64` - Unique document identifier.
    pub fn doc_id(&self) -> u64 {
        self.get_cache_owner().get_doc_id()
    }

    /// Evicts all render cache entries belonging exclusively to this document.
    pub fn evict_render_cache(&self) {
        evict_doc_render_cache(self.doc_id());
    }

    /// Returns global and per-document sharded render cache telemetry for this document.
    ///
    /// # Returns
    ///
    /// - `RenderCacheStats` - Current cache bytes, entries, hits, misses, and evictions.
    pub fn render_cache_stats(&self) -> RenderCacheStats {
        query_render_cache_stats(self.doc_id())
    }

    /// Configures the global single-process render cache byte budget and trims over-quota owners.
    ///
    /// # Arguments
    ///
    /// - `usize` - Maximum global render cache footprint in bytes.
    pub fn set_render_cache_budget_bytes(max_bytes: usize) {
        set_global_render_cache_budget(max_bytes);
    }

    /// Returns the active global single-process render cache byte budget.
    ///
    /// # Returns
    ///
    /// - `usize` - Global render cache byte limit.
    pub fn render_cache_budget_bytes() -> usize {
        get_global_render_cache_budget()
    }

    /// Creates an O(1) copy-on-write fork sharing immutable pixel buffers under a distinct [`Document::doc_id`].
    ///
    /// # Returns
    ///
    /// - `Self` - Independent CoW forked document.
    pub fn fork_cow(&self) -> Self {
        Self {
            cache_owner: allocate_doc_cache_owner(),
            state: Arc::clone(self.get_state()),
            history: Arc::clone(self.get_history()),
        }
    }

    /// Computes deduplicated live RAM footprint in bytes across the active state and retained history snapshots.
    ///
    /// # Returns
    ///
    /// - `usize` - Approximate deduplicated memory footprint in bytes.
    pub fn memory_footprint_bytes(&self) -> usize {
        document_memory_footprint_bytes(self.get_state(), self.get_history())
    }

    /// Compacts redo and oldest undo snapshots until deduplicated memory stays within `max_bytes`.
    ///
    /// # Arguments
    ///
    /// - `usize` - Target maximum footprint in bytes while always preserving the live state.
    ///
    /// # Returns
    ///
    /// - `usize` - Number of history snapshots pruned.
    pub fn compact_history_to_budget(&mut self, max_bytes: usize) -> usize {
        if document_memory_footprint_bytes(self.get_state(), self.get_history()) <= max_bytes {
            return 0;
        }
        let state_ref: Arc<State> = Arc::clone(self.get_state());
        let history: &mut History = Arc::make_mut(self.get_mut_history());
        let mut pruned: usize = 0;
        while history.get_states().len() > history.get_cursor() + 1
            && document_memory_footprint_bytes(&state_ref, history) > max_bytes
        {
            history.get_mut_states().pop();
            history.get_mut_labels().pop();
            pruned += 1;
        }
        while history.get_cursor() > 0
            && document_memory_footprint_bytes(&state_ref, history) > max_bytes
        {
            history.get_mut_states().remove(0);
            history.get_mut_labels().remove(0);
            let next_cursor: usize = history.get_cursor() - 1;
            history.set_cursor(next_cursor);
            pruned += 1;
        }
        pruned
    }

    /// Renders multiple documents in parallel across their isolated sharded caches in input order.
    ///
    /// # Arguments
    ///
    /// - `&[&Document]` - Slice of documents to render concurrently.
    ///
    /// # Returns
    ///
    /// - `Vec<Rgba32FImage>` - Rendered linear HDR images matching input order.
    pub fn render_batch_parallel(docs: &[&Document]) -> Vec<Rgba32FImage> {
        docs.par_iter()
            .map(|doc: &&Document| doc.render())
            .collect()
    }

    /// Renders multiple `(document, x, y, width, height)` dirty regions in parallel in input order.
    ///
    /// # Arguments
    ///
    /// - `&[(&Document, u32, u32, u32, u32)]` - Ordered batch of region render requests.
    ///
    /// # Returns
    ///
    /// - `Vec<Result<Rgba32FImage, String>>` - Per-request rendered tile or bounds error in input order.
    pub fn render_region_batch_parallel(
        requests: &[(&Document, u32, u32, u32, u32)],
    ) -> Vec<Result<Rgba32FImage, String>> {
        requests
            .par_iter()
            .map(
                |&(doc, x, y, width, height): &(&Document, u32, u32, u32, u32)| {
                    doc.render_region(x, y, width, height)
                },
            )
            .collect()
    }

    /// Computes the tight axis-aligned bounding box `(x, y, width, height)` of all non-transparent pixels on a layer.
    ///
    /// # Arguments
    ///
    /// - `usize` - Zero-based layer index.
    ///
    /// # Returns
    ///
    /// - `Result<Option<(u32, u32, u32, u32)>, String>` - Tight non-transparent bounds, `None` when fully transparent, or out-of-bounds error.
    pub fn layer_opaque_bounds(
        &self,
        layer_index: usize,
    ) -> Result<Option<(u32, u32, u32, u32)>, String> {
        let layers: &[Layer] = self.get_state().get_layers();
        let Some(layer) = layers.get(layer_index) else {
            return Err(ERROR_LAYER_INDEX.to_owned());
        };
        Ok(layer_nontransparent_bounds(layer, self.doc_id()))
    }

    /// Sample the visible composite without allocating a canvas or changing history.
    ///
    /// This uses the same straight-alpha blending and layer curves as `render`.
    /// It excludes selection overlays, preview resampling and screen mapping.
    ///
    /// # Arguments
    ///
    /// - `u32` - Column from the left edge.
    /// - `u32` - Row from the top edge.
    ///
    /// # Returns
    ///
    /// - `Option<[f32; 4]>` - Linear HDR RGBA, or `None` outside the document.
    pub fn sample_composite(&self, x: u32, y: u32) -> Option<[f32; 4]> {
        let (width, height): (u32, u32) = self.active_image().dimensions();
        if x >= width || y >= height {
            return None;
        }
        Some(
            self.get_state()
                .composite_at(y as usize * width as usize + x as usize, self.doc_id()),
        )
    }

    /// Read raw coverage at full resolution without rendering or copying image planes.
    /// Visibility, mask state, layer opacity and clipping do not change these weights.
    ///
    /// # Returns
    ///
    /// - `[Option<CoverageStats>; 3]` - Current selection, active alpha, stored mask.
    ///   Missing channels are `None`, distinct from a present all-zero plane.
    pub fn coverage_stats(&self) -> [Option<CoverageStats>; 3] {
        let layer: &Layer = &self.layers()[self.active()];
        let image: &Rgba32FImage = layer.source_image();
        let width: u32 = image.width();
        let count: usize = width as usize * image.height() as usize;
        let [selection, mask]: [Option<CoverageStats>; 2] =
            [self.selection(), layer.mask()].map(|plane: Option<&[f32]>| {
                plane.map(|values: &[f32]| coverage_plane(width, count, |i: usize| values[i]))
            });
        [
            selection,
            Some(coverage_plane(width, count, |i: usize| {
                image.as_raw()[4 * i + 3]
            })),
            mask,
        ]
    }

    /// Measure the canvas and soft selection without allocating a rendered image.
    /// Both use the same straight-alpha composite. Alpha weights the global reading;
    /// the regional reading additionally applies the selection's fractional coverage.
    ///
    /// # Returns
    ///
    /// - `LightMeter` - Linear RGB and luminance statistics, excluding nonfinite and
    ///   fully transparent pixels. Missing or empty regions have no reading.
    pub fn meter(&self) -> LightMeter {
        let mask: Option<&[f32]> = self.selection();
        let (width, _): (u32, u32) = self.active_image().dimensions();
        let size: usize = self.active_image().as_raw().len() / 4;
        let state: &State = self.get_state();
        let tables: Vec<Option<[Tone; 4]>> =
            state.get_layers().iter().map(Layer::tone_table).collect();
        let tree: Vec<RenderNode> = build_render_tree(state.get_layers(), state.get_groups());
        let blocks: Vec<[LightStats; 2]> = (0..size.div_ceil(METER_BLOCK))
            .into_par_iter()
            .map(|n: usize| {
                let start: usize = n * METER_BLOCK;
                let mut full: LightStats = LightStats::default();
                let mut selected: LightStats = LightStats::default();
                for i in start..size.min(start + METER_BLOCK) {
                    let pixel: [f32; 4] = state.composite_at_cached(i, width, &tables, &tree);
                    let Some(y) = linear_luminance(&pixel) else {
                        continue;
                    };
                    let [r, g, b, alpha]: [f64; 4] = pixel.map(f64::from);
                    let values: [f64; 4] = [r, g, b, y];
                    full.add(values, alpha);
                    if let Some(coverage) = mask
                        && coverage[i] > 0.0
                    {
                        selected.add(values, alpha * f64::from(coverage[i]));
                    }
                }
                [full, selected]
            })
            .collect();
        let mut total: LightStats = LightStats::default();
        let mut region: LightStats = LightStats::default();
        for [full, selected] in blocks {
            total.merge(full);
            region.merge(selected);
        }
        LightMeter {
            canvas: (total.get_count() > 0).then_some(total),
            selection: (region.get_count() > 0).then_some(region),
        }
    }

    /// Returns the active layer image regardless of visibility.
    ///
    /// # Returns
    ///
    /// - `&Rgba32FImage` - The active layer image.
    pub fn active_image(&self) -> &Rgba32FImage {
        let state: &State = self.get_state();
        state.get_layers()[state.get_active()].source_image()
    }

    /// Returns visible layer images from bottom to top.
    ///
    /// # Returns
    ///
    /// - `Vec<&Rgba32FImage>` - References to visible layer images.
    pub fn images(&self) -> Vec<&Rgba32FImage> {
        self.get_state()
            .get_layers()
            .iter()
            .filter(|layer: &&Layer| layer.get_visible())
            .map(Layer::source_image)
            .collect()
    }

    /// Returns every layer from bottom to top.
    ///
    /// # Returns
    ///
    /// - `&[Layer]` - All layers, including hidden layers.
    pub fn layers(&self) -> &[Layer] {
        self.get_state().get_layers()
    }

    /// Returns the zero-based active layer index.
    ///
    /// # Returns
    ///
    /// - `usize` - The active layer index.
    pub fn active(&self) -> usize {
        self.get_state().get_active()
    }

    /// Returns the current row-major selection coverage.
    ///
    /// # Returns
    ///
    /// - `Option<&[f32]>` - Selection coverage, or `None` when no selection exists.
    pub fn selection(&self) -> Option<&[f32]> {
        self.get_state().get_selection_ref()
    }

    /// Applies one transactional edit and records it when state changes.
    ///
    /// # Arguments
    ///
    /// - `Edit` - The edit to validate and apply.
    ///
    /// # Returns
    ///
    /// - `Result<(), String>` - Success or a validation error.
    pub fn edit(&mut self, edit: Edit) -> Result<(), String> {
        let label: String = describe_edit(&edit);
        let mut next: State = self.get_state().as_ref().clone();
        next.apply(edit, self.doc_id())?;
        let previous: &State = self.get_state();
        let channels_eq: bool = next.channels.len() == previous.channels.len()
            && next.channels.iter().all(|(k, v): (&String, &Arc<[f32]>)| {
                previous
                    .channels
                    .get(k)
                    .is_some_and(|old: &Arc<[f32]>| Arc::ptr_eq(v, old) || v == old)
            });
        let groups_eq: bool = next.groups.len() == previous.groups.len()
            && next.groups.iter().zip(&previous.groups).all(
                |(a, b): (&LayerGroup, &LayerGroup)| {
                    a.id == b.id
                        && a.name == b.name
                        && a.parent_group_id == b.parent_group_id
                        && a.visible == b.visible
                        && a.expanded == b.expanded
                        && a.opacity.to_bits() == b.opacity.to_bits()
                        && a.blend == b.blend
                        && a.clipped == b.clipped
                        && a.mask_enabled == b.mask_enabled
                        && coverage_eq(&a.mask, &b.mask)
                },
            );
        let layout_eq: bool = next.guides == previous.guides
            && next.grid == previous.grid
            && next.artboards == previous.artboards
            && next.slices == previous.slices
            && next.layer_comps == previous.layer_comps;
        if next.get_active() == previous.get_active()
            && coverage_eq(&next.selection, &previous.selection)
            && channels_eq
            && groups_eq
            && layout_eq
            && next.layers.len() == previous.layers.len()
            && next
                .layers
                .iter()
                .zip(&previous.layers)
                .all(|(a, b): (&Layer, &Layer)| {
                    let smart_eq: bool = match (&a.smart_object, &b.smart_object) {
                        (None, None) => true,
                        (Some(sa), Some(sb)) => {
                            sa.get_transform() == sb.get_transform()
                                && sa.get_resample_filter() == sb.get_resample_filter()
                                && sa.get_filters() == sb.get_filters()
                                && (Arc::ptr_eq(sa.source_arc(), sb.source_arc())
                                    || sa.source_image() == sb.source_image())
                        }
                        _ => false,
                    };
                    a.name == b.name
                        && a.visible == b.visible
                        && a.opacity.to_bits() == b.opacity.to_bits()
                        && a.fill_opacity.to_bits() == b.fill_opacity.to_bits()
                        && a.blend == b.blend
                        && a.clipped == b.clipped
                        && a.mask_enabled == b.mask_enabled
                        && a.mask_density.to_bits() == b.mask_density.to_bits()
                        && a.mask_feather.to_bits() == b.mask_feather.to_bits()
                        && a.mask_linked == b.mask_linked
                        && a.lock_alpha == b.lock_alpha
                        && a.lock_pixels == b.lock_pixels
                        && a.blend_if == b.blend_if
                        && a.blend_if_config == b.blend_if_config
                        && a.group_id == b.group_id
                        && a.adjustment == b.adjustment
                        && a.style == b.style
                        && a.style_visible == b.style_visible
                        && a.position == b.position
                        && a.shape == b.shape
                        && a.vector_mask == b.vector_mask
                        && a.text_layer == b.text_layer
                        && smart_eq
                        && a.curves == b.curves
                        && coverage_eq(&a.mask, &b.mask)
                        && images_equal(&a.image, &b.image)
                })
        {
            return Ok(());
        }
        next.validate(previous)?;
        let mut history: History = self.get_history().as_ref().clone();
        let cursor: usize = history.get_cursor();
        history.get_mut_states().truncate(cursor + 1);
        history.get_mut_labels().truncate(cursor + 1);
        history.get_mut_states().push(Arc::new(next));
        history.get_mut_labels().push(label);
        let state_count: usize = history.get_states().len();
        if state_count > HISTORY_LIMIT {
            history.get_mut_states().remove(0);
            history.get_mut_labels().remove(0);
        }
        let cursor: usize = history.get_states().len() - 1;
        history.set_cursor(cursor);
        let state: Arc<State> = history
            .get_states()
            .last()
            .cloned()
            .unwrap_or_else(|| Arc::clone(self.get_state()));
        self.set_state(state);
        self.set_history(Arc::new(history));
        Ok(())
    }

    /// Return ordered human-readable labels for every retained history snapshot.
    ///
    /// # Returns
    ///
    /// - `&[String]` - History snapshot descriptions from oldest to newest.
    pub fn history_entries(&self) -> &[String] {
        self.get_history().get_labels()
    }

    /// Return sorted names of all saved alpha channels in this document.
    ///
    /// # Returns
    ///
    /// - `Vec<String>` - Saved channel names.
    pub fn saved_channels(&self) -> Vec<String> {
        self.get_state().get_channels().keys().cloned().collect()
    }

    /// Locate the current snapshot in the retained undo window.
    ///
    /// # Returns
    ///
    /// - `(usize, usize)` - Zero-based cursor and number of retained states, including redo.
    pub fn history_position(&self) -> (usize, usize) {
        (
            self.get_history().get_cursor(),
            self.get_history().get_states().len(),
        )
    }

    /// Restore a retained snapshot without appending a new edit or discarding redo.
    ///
    /// # Arguments
    ///
    /// - `usize` - Zero-based position relative to the oldest retained state.
    ///
    /// # Returns
    ///
    /// - `bool` - False if already selected or outside the retained window.
    pub fn seek_history(&mut self, index: usize) -> bool {
        let (cursor, count): (usize, usize) = self.history_position();
        if index == cursor || index >= count {
            return false;
        }
        self.set_state(Arc::clone(&self.get_history().get_states()[index]));
        Arc::make_mut(self.get_mut_history()).set_cursor(index);
        true
    }

    /// Restores the preceding history snapshot.
    ///
    /// # Returns
    ///
    /// - `bool` - Whether an undo transition occurred.
    pub fn undo(&mut self) -> bool {
        self.seek_history(self.get_history().get_cursor().saturating_sub(1))
    }

    /// Restores the following history snapshot.
    ///
    /// # Returns
    ///
    /// - `bool` - Whether a redo transition occurred.
    pub fn redo(&mut self) -> bool {
        self.seek_history(self.get_history().get_cursor() + 1)
    }
}

/// Provides the layer name reference required by document consumers.
impl Layer {
    /// Creates a validated layer without a mask or tone-curve adjustment.
    ///
    /// # Arguments
    ///
    /// - `String` - Human-readable layer name.
    /// - `bool` - Whether the layer participates in rendering.
    /// - `f32` - Layer opacity in the inclusive range `0..=1`.
    /// - `Blend` - Compositing mode.
    /// - `Rgba32FImage` - Straight-alpha linear HDR pixels.
    ///
    /// # Returns
    ///
    /// - `Result<Self, String>`: The new layer or a validation error.
    pub fn new(
        name: String,
        visible: bool,
        opacity: f32,
        blend: Blend,
        image: Rgba32FImage,
    ) -> Result<Self, String> {
        validate_name(&name)?;
        validate_image(&image)?;
        if !opacity.is_finite() || !(0.0..=1.0).contains(&opacity) {
            return Err(ERROR_OPACITY_RANGE.into());
        }
        Ok(Self {
            name,
            visible,
            opacity,
            blend,
            clipped: false,
            image: Arc::new(image),
            mask: None,
            mask_enabled: true,
            mask_density: 1.0,
            mask_feather: 0.0,
            mask_linked: true,
            curves: IDENTITY_CURVES,
            fill_opacity: 1.0,
            lock_alpha: false,
            lock_pixels: false,
            blend_if: None,
            blend_if_config: None,
            group_id: None,
            adjustment: None,
            style: None,
            style_visible: true,
            position: (0, 0),
            shape: None,
            vector_mask: None,
            text_layer: None,
            smart_object: None,
        })
    }

    /// Sets whether this layer is clipped to its immediate lower layer.
    ///
    /// # Arguments
    ///
    /// - `bool` - Whether clipping is enabled.
    ///
    /// # Returns
    ///
    /// - `Self` - The updated layer.
    pub fn with_clipped(mut self, clipped: bool) -> Self {
        self.set_clipped(clipped);
        self
    }

    /// Installs an independently stored layer mask.
    ///
    /// # Arguments
    ///
    /// - `Vec<f32>` - Row-major coverage with one value per pixel.
    /// - `bool` - Whether the mask affects rendering immediately.
    ///
    /// # Returns
    ///
    /// - `Result<Self, String>` - The layer with its mask or a validation error.
    pub fn with_mask(mut self, mask: Vec<f32>, enabled: bool) -> Result<Self, String> {
        let (width, height): (u32, u32) = self.get_image().dimensions();
        let pixels: usize = width as usize * height as usize;
        if mask.len() != pixels
            || mask
                .iter()
                .any(|value: &f32| !value.is_finite() || !(0.0..=1.0).contains(value))
        {
            return Err(MASK_INVALID.into());
        }
        self.set_mask(Some(Arc::from(mask)));
        self.set_mask_enabled(enabled);
        Ok(self)
    }

    /// Returns independent coverage even if the mask is bypassed.
    ///
    /// # Returns
    ///
    /// - `Option<&[f32]>` - Row-major visibility, zero for hidden pixels.
    pub fn mask(&self) -> Option<&[f32]> {
        let Self { mask, .. } = self;
        mask.as_deref()
    }

    /// Reads the editable layer curves.
    ///
    /// # Returns
    ///
    /// - `[[f32; 5]; 4]` - Master and channel output values at quarter intervals.
    pub fn curves(&self) -> [[f32; 5]; 4] {
        self.get_curves()
    }

    /// Borrow original pixels regardless of visibility, curves, mask or opacity.
    ///
    /// # Returns
    ///
    /// - `&Rgba32FImage` - Stored straight-alpha linear pixels, without copying.
    pub fn source_image(&self) -> &Rgba32FImage {
        self.get_image()
    }

    /// Returns the layer pixels with curves applied and alpha left independent.
    ///
    /// # Returns
    ///
    /// - `Rgba32FImage` - Graded straight-alpha linear HDR pixels without mask coverage.
    pub fn graded_image(&self) -> Rgba32FImage {
        let source: &Rgba32FImage = self.get_image();
        let mut output: Rgba32FImage = Rgba32FImage::new(source.width(), source.height());
        let curves: Option<[Tone; 4]> = self.tone_table();
        output
            .as_mut()
            .par_chunks_exact_mut(4)
            .zip(source.as_raw().par_chunks_exact(4))
            .enumerate()
            .with_min_len(4096)
            .for_each(|(_, (out, pixel)): (usize, (&mut [f32], &[f32]))| {
                let [red, green, blue]: [f32; 3] = Tone::rgb(curves.as_ref(), pixel);
                out.copy_from_slice(&[red, green, blue, pixel[3]]);
            });
        output
    }

    /// Returns the layer pixels with curves and enabled coverage baked in.
    ///
    /// # Returns
    ///
    /// - `Rgba32FImage` - Independent straight-alpha linear HDR pixels.
    pub fn baked_image(&self) -> Rgba32FImage {
        let source: &Rgba32FImage = self.get_image();
        let dims: (u32, u32) = source.dimensions();
        let mut output: Rgba32FImage = Rgba32FImage::new(dims.0, dims.1);
        let curves: Option<[Tone; 4]> = self.tone_table();
        let eff_mask: Option<Vec<f32>> = self.effective_mask_plane(dims);
        output
            .as_mut()
            .par_chunks_exact_mut(4)
            .zip(source.as_raw().par_chunks_exact(4))
            .enumerate()
            .with_min_len(4096)
            .for_each(|(index, (out, pixel)): (usize, (&mut [f32], &[f32]))| {
                let [red, green, blue]: [f32; 3] = Tone::rgb(curves.as_ref(), pixel);
                let alpha: f32 = pixel[3]
                    * eff_mask
                        .as_ref()
                        .map_or(1.0, |values: &Vec<f32>| values[index]);
                out.copy_from_slice(&[red, green, blue, alpha]);
            });
        output
    }

    /// Resolve the active Blend-If configuration, upgrading legacy luminance ramps when present.
    ///
    /// # Returns
    ///
    /// - `Option<BlendIfConfig>` - Resolved full Blend-If config or `None`.
    pub(crate) fn resolved_blend_if(&self) -> Option<BlendIfConfig> {
        if let Some(cfg) = self.get_blend_if_config() {
            return Some(cfg);
        }
        self.get_blend_if().map(BlendIfConfig::from_gray_this_layer)
    }

    /// Compute the effective full-canvas mask plane including non-destructive feather and density.
    ///
    /// # Arguments
    ///
    /// - `(u32, u32)` - Layer dimensions `(width, height)`.
    ///
    /// # Returns
    ///
    /// - `Option<Vec<f32>>` - Effective mask weights when an enabled mask exists.
    pub(crate) fn effective_mask_plane(&self, dims: (u32, u32)) -> Option<Vec<f32>> {
        let raster_plane: Option<Vec<f32>> = self
            .mask()
            .filter(|_: &&[f32]| self.get_mask_enabled())
            .map(|raw: &[f32]| {
                let feather: f32 = self.get_mask_feather();
                let density: f32 = self.get_mask_density();
                let mut plane: Vec<f32> = if feather > 0.0 {
                    fast_blur_plane(raw, dims, feather)
                } else {
                    raw.to_vec()
                };
                if density != 1.0 {
                    plane
                        .par_iter_mut()
                        .for_each(|v: &mut f32| *v = apply_mask_density(*v, density));
                }
                plane
            });
        let vec_plane: Option<Vec<f32>> = self
            .get_vector_mask()
            .filter(|vm: &&VectorMask| vm.get_enabled())
            .map(|vm: &VectorMask| vm.rasterize(dims));
        match (raster_plane, vec_plane) {
            (None, None) => None,
            (Some(r), None) => Some(r),
            (None, Some(v)) => Some(v),
            (Some(mut r), Some(v)) => {
                r.par_iter_mut()
                    .zip(v.par_iter())
                    .for_each(|(dst, &vm): (&mut f32, &f32)| {
                        *dst *= vm;
                    });
                Some(r)
            }
        }
    }

    /// Compute the effective full-canvas mask plane using the sharded render cache partition for `doc_id`.
    ///
    /// # Arguments
    ///
    /// - `u64` - Owning document identifier.
    /// - `(u32, u32)` - Layer dimensions `(width, height)`.
    ///
    /// # Returns
    ///
    /// - `Option<Vec<f32>>` - Effective mask weights when an enabled mask exists.
    pub(crate) fn effective_mask_plane_for_doc(
        &self,
        doc_id: u64,
        dims: (u32, u32),
    ) -> Option<Vec<f32>> {
        let raster_plane: Option<Vec<f32>> = self
            .mask
            .as_ref()
            .filter(|_: &&Arc<[f32]>| self.get_mask_enabled())
            .map(|raw_arc: &Arc<[f32]>| {
                let feather: f32 = self.get_mask_feather();
                let density: f32 = self.get_mask_density();
                let mut plane: Vec<f32> = if feather > 0.0 {
                    cached_feathered_mask(doc_id, raw_arc, dims, feather).to_vec()
                } else {
                    raw_arc.to_vec()
                };
                if density != 1.0 {
                    plane
                        .par_iter_mut()
                        .for_each(|v: &mut f32| *v = apply_mask_density(*v, density));
                }
                plane
            });
        let vec_plane: Option<Vec<f32>> = self
            .get_vector_mask()
            .filter(|vm: &&VectorMask| vm.get_enabled())
            .map(|vm: &VectorMask| cached_vector_mask(doc_id, vm, dims).to_vec());
        match (raster_plane, vec_plane) {
            (None, None) => None,
            (Some(r), None) => Some(r),
            (None, Some(v)) => Some(v),
            (Some(mut r), Some(v)) => {
                r.par_iter_mut()
                    .zip(v.par_iter())
                    .for_each(|(dst, &vm): (&mut f32, &f32)| {
                        *dst *= vm;
                    });
                Some(r)
            }
        }
    }

    /// Returns the layer name without cloning it.
    ///
    /// # Returns
    ///
    /// - `&String` - The stored layer name.
    pub fn get_name_ref(&self) -> &String {
        &self.name
    }

    /// Returns the optional non-destructive adjustment layer descriptor by reference.
    ///
    /// # Returns
    ///
    /// - `Option<&LayerAdjustment>` - Borrowed adjustment descriptor.
    pub fn get_adjustment(&self) -> Option<&LayerAdjustment> {
        self.adjustment.as_ref()
    }

    /// Returns the optional non-destructive layer style stack by reference.
    ///
    /// # Returns
    ///
    /// - `Option<&LayerStyle>` - Borrowed layer style stack.
    pub fn get_style(&self) -> Option<&LayerStyle> {
        self.style.as_ref()
    }

    /// Returns the optional non-destructive vector shape descriptor by reference.
    ///
    /// # Returns
    ///
    /// - `Option<&ShapeLayer>` - Borrowed shape descriptor.
    pub fn get_shape(&self) -> Option<&ShapeLayer> {
        self.shape.as_ref()
    }

    /// Returns the optional non-destructive vector mask by reference.
    ///
    /// # Returns
    ///
    /// - `Option<&VectorMask>` - Borrowed vector mask.
    pub fn get_vector_mask(&self) -> Option<&VectorMask> {
        self.vector_mask.as_ref()
    }

    /// Returns the optional editable typography metadata by reference.
    ///
    /// # Returns
    ///
    /// - `Option<&TextLayerData>` - Borrowed text layer specification.
    pub fn get_text_layer(&self) -> Option<&TextLayerData> {
        self.text_layer.as_ref()
    }

    /// Returns the optional non-destructive Smart Object descriptor by reference.
    ///
    /// # Returns
    ///
    /// - `Option<&SmartObject>` - Borrowed Smart Object.
    pub fn get_smart_object(&self) -> Option<&SmartObject> {
        self.smart_object.as_ref()
    }
}

/// Default non-printing grid configuration.
impl Default for GridConfig {
    /// Returns a hidden 64px grid with 4 subdivisions and neutral semi-transparent overlay color.
    ///
    /// # Returns
    ///
    /// - `Self` - Default grid configuration.
    fn default() -> Self {
        Self::new(false, 64.0, 4, [0.5, 0.5, 0.5, 0.35])
    }
}

/// Inherent validation for [`Guide`].
impl Guide {
    /// Validates finite guide position and linear RGBA color.
    ///
    /// # Returns
    ///
    /// - `Result<(), String>` - `Ok(())` when valid or a validation error.
    pub fn validate(&self) -> Result<(), String> {
        if !self.get_position().is_finite() {
            return Err(ERROR_GUIDE_INVALID.to_owned());
        }
        validate_color(self.get_color())
    }
}

/// Inherent validation for [`GridConfig`].
impl GridConfig {
    /// Validates grid spacing, subdivisions, and display color.
    ///
    /// # Returns
    ///
    /// - `Result<(), String>` - `Ok(())` when valid or a validation error.
    pub fn validate(&self) -> Result<(), String> {
        let sp: f32 = self.get_spacing();
        let sub: u32 = self.get_subdivisions();
        if !sp.is_finite() || !(1.0..=4096.0).contains(&sp) || !(1..=64).contains(&sub) {
            return Err(ERROR_GRID_INVALID.to_owned());
        }
        validate_color(self.get_color())
    }
}

/// Inherent accessors and validation for [`Artboard`].
impl Artboard {
    /// Returns the borrowed artboard name.
    ///
    /// # Returns
    ///
    /// - `&str` - Human-readable artboard name.
    pub fn get_name(&self) -> &str {
        &self.name
    }

    /// Validates identifier, name, positive dimensions, and optional background color.
    ///
    /// # Returns
    ///
    /// - `Result<(), String>` - `Ok(())` when valid or a validation error.
    pub fn validate(&self) -> Result<(), String> {
        validate_name(self.get_name())?;
        if self.get_id() == 0 || self.get_width() == 0 || self.get_height() == 0 {
            return Err(ERROR_ARTBOARD_INVALID.to_owned());
        }
        if let Some(bg) = self.get_background() {
            validate_color(bg)?;
        }
        Ok(())
    }
}

/// Inherent accessors and validation for [`Slice`].
impl Slice {
    /// Returns the borrowed slice label.
    ///
    /// # Returns
    ///
    /// - `&str` - Human-readable slice name.
    pub fn get_name(&self) -> &str {
        &self.name
    }

    /// Returns the borrowed optional export URL metadata.
    ///
    /// # Returns
    ///
    /// - `&str` - Export URL string.
    pub fn get_url(&self) -> &str {
        &self.url
    }

    /// Validates slice identifier, label, URL length, and positive dimensions.
    ///
    /// # Returns
    ///
    /// - `Result<(), String>` - `Ok(())` when valid or a validation error.
    pub fn validate(&self) -> Result<(), String> {
        validate_name(self.get_name())?;
        if self.get_id() == 0
            || self.get_width() == 0
            || self.get_height() == 0
            || self.get_url().len() > MAX_NAME_BYTES
        {
            return Err(ERROR_SLICE_INVALID.to_owned());
        }
        Ok(())
    }
}

/// Validates and mutates individual document snapshots.
impl State {
    /// Render all visible layers using the sharded render cache partition owned by `doc_id`.
    ///
    /// # Arguments
    ///
    /// - `u64` - Owning document identifier.
    ///
    /// # Returns
    ///
    /// - `Rgba32FImage` - Rendered straight-alpha linear HDR image.
    pub(crate) fn render_all_for_doc(&self, doc_id: u64) -> Rgba32FImage {
        let (width, height): (u32, u32) = self.dimensions();
        self.render_region_for_doc(doc_id, 0, 0, width, height)
    }

    /// Render a validated dirty rectangle `(rx, ry, rw, rh)` using the sharded render cache partition owned by `doc_id`.
    ///
    /// # Arguments
    ///
    /// - `u64` - Owning document identifier.
    /// - `u32` - Region left column.
    /// - `u32` - Region top row.
    /// - `u32` - Region width.
    /// - `u32` - Region height.
    ///
    /// # Returns
    ///
    /// - `Rgba32FImage` - Rendered straight-alpha linear HDR tile.
    pub(crate) fn render_region_for_doc(
        &self,
        doc_id: u64,
        rx: u32,
        ry: u32,
        rw: u32,
        rh: u32,
    ) -> Rgba32FImage {
        let dims: (u32, u32) = self.dimensions();
        let full_frame: bool = rx == 0 && ry == 0 && rw == dims.0 && rh == dims.1;
        let full_key: CompositeCacheKey = build_composite_key(self, dims);
        if let Some(hit) = lookup_composite_cache(doc_id, &full_key) {
            if full_frame {
                return hit.as_ref().clone();
            }
            return crop_imm(hit.as_ref(), rx, ry, rw, rh).to_image();
        }
        let tree: Vec<RenderNode> = build_render_tree(self.get_layers(), self.get_groups());
        if let Some((prefix_len, prefix_img)) = lookup_prefix_composite(doc_id, &full_key) {
            let suffix: &[RenderNode] = &tree[prefix_len..];
            let pad: u32 = if full_frame {
                0
            } else {
                max_render_halo(suffix, self)
            };
            let wx: u32 = rx.saturating_sub(pad);
            let wy: u32 = ry.saturating_sub(pad);
            let wx2: u32 = rx.saturating_add(rw).saturating_add(pad).min(dims.0);
            let wy2: u32 = ry.saturating_add(rh).saturating_add(pad).min(dims.1);
            let work: RenderRect = RenderRect {
                x: wx,
                y: wy,
                w: wx2 - wx,
                h: wy2 - wy,
            };
            let prepared: Vec<PreparedLayer> =
                prepare_layers_for_rect_from(doc_id, self, work, dims, prefix_len);
            let rendered: Rgba32FImage = render_tree_from_prefix(
                doc_id,
                suffix,
                self,
                &prepared,
                work,
                dims,
                prefix_img.as_ref(),
            );
            if full_frame {
                store_composite_cache(doc_id, full_key, Arc::new(rendered.clone()));
                return rendered;
            }
            if wx == rx && wy == ry && work.get_w() == rw && work.get_h() == rh {
                return rendered;
            }
            return crop_imm(&rendered, rx - wx, ry - wy, rw, rh).to_image();
        }
        if full_frame {
            let work: RenderRect = RenderRect {
                x: 0,
                y: 0,
                w: dims.0,
                h: dims.1,
            };
            let prepared: Vec<PreparedLayer> =
                prepare_layers_for_rect_from(doc_id, self, work, dims, 0);
            let can_checkpoint: bool = self.get_groups().is_empty()
                && tree.len() >= 2
                && !self.get_layers()[self.get_layers().len() - 1].get_clipped();
            if can_checkpoint {
                let split: usize = tree.len() - 1;
                let mut canvas: Rgba32FImage =
                    render_tree_for_rect(doc_id, &tree[..split], self, &prepared, work, dims);
                let prefix_key: CompositeCacheKey = CompositeCacheKey {
                    layers: full_key.layers[..split].to_vec(),
                    groups: Vec::new(),
                    doc_dims: dims,
                };
                store_composite_cache(doc_id, prefix_key, Arc::new(canvas.clone()));
                render_tree_onto_canvas(
                    doc_id,
                    &tree[split..],
                    self,
                    &prepared,
                    work,
                    dims,
                    &mut canvas,
                );
                store_composite_cache(doc_id, full_key, Arc::new(canvas.clone()));
                return canvas;
            }
            let rendered: Rgba32FImage =
                render_tree_for_rect(doc_id, &tree, self, &prepared, work, dims);
            store_composite_cache(doc_id, full_key, Arc::new(rendered.clone()));
            return rendered;
        }
        let pad: u32 = max_render_halo(&tree, self);
        let wx: u32 = rx.saturating_sub(pad);
        let wy: u32 = ry.saturating_sub(pad);
        let wx2: u32 = rx.saturating_add(rw).saturating_add(pad).min(dims.0);
        let wy2: u32 = ry.saturating_add(rh).saturating_add(pad).min(dims.1);
        let work: RenderRect = RenderRect {
            x: wx,
            y: wy,
            w: wx2 - wx,
            h: wy2 - wy,
        };
        let prepared: Vec<PreparedLayer> =
            prepare_layers_for_rect_from(doc_id, self, work, dims, 0);
        let rendered: Rgba32FImage =
            render_tree_for_rect(doc_id, &tree, self, &prepared, work, dims);
        if wx == rx && wy == ry && work.get_w() == rw && work.get_h() == rh {
            return rendered;
        }
        crop_imm(&rendered, rx - wx, ry - wy, rw, rh).to_image()
    }

    /// Composite one validated pixel index without rendering the full document.
    ///
    /// # Arguments
    ///
    /// - `usize` - Row-major offset in the shared layer dimensions.
    /// - `u64` - Owning document identifier for sharded cache lookups.
    ///
    /// # Returns
    ///
    /// - `[f32; 4]` - Linear, straight-alpha pixel.
    fn composite_at(&self, index: usize, doc_id: u64) -> [f32; 4] {
        let dims: (u32, u32) = self.dimensions();
        let tree: Vec<RenderNode> = build_render_tree(self.get_layers(), self.get_groups());
        if tree_has_active_styles(&tree, self) || tree_has_feathered_masks(&tree, self) {
            let x: u32 = (index % dims.0 as usize) as u32;
            let y: u32 = (index / dims.0 as usize) as u32;
            let tile: Rgba32FImage = self.render_region_for_doc(doc_id, x, y, 1, 1);
            return tile.get_pixel(0, 0).0;
        }
        let tables: Vec<Option<[Tone; 4]>> =
            self.get_layers().iter().map(Layer::tone_table).collect();
        self.composite_at_cached(index, dims.0, &tables, &tree)
    }

    /// Composite one validated pixel index using precomputed tone tables and render tree.
    ///
    /// # Arguments
    ///
    /// - `usize` - Row-major pixel offset.
    /// - `u32` - Document width for spatial blend modes.
    /// - `&[Option<[Tone; 4]>]` - Precomputed per-layer tone tables.
    /// - `&[RenderNode]` - Precomputed hierarchical render tree.
    ///
    /// # Returns
    ///
    /// - `[f32; 4]` - Linear, straight-alpha pixel.
    fn composite_at_cached(
        &self,
        index: usize,
        width: u32,
        tables: &[Option<[Tone; 4]>],
        tree: &[RenderNode],
    ) -> [f32; 4] {
        let mut result: [f32; 4] = [0.0; 4];
        let mut previous: f32 = 1.0;
        let mut prev_valid: bool = false;
        let x: u32 = (index % width as usize) as u32;
        let y: u32 = (index / width as usize) as u32;
        let ctx: PixelContext<'_> = PixelContext {
            state: self,
            tables,
            index,
            x,
            y,
            doc_dims: self.dimensions(),
        };
        composite_nodes_at_pixel(tree, &ctx, &mut result, &mut previous, &mut prev_valid);
        result
    }

    /// Returns the shared document dimensions.
    ///
    /// # Returns
    ///
    /// - `(u32, u32)` - Image width and height.
    pub(crate) fn dimensions(&self) -> (u32, u32) {
        self.get_layers()[0].get_image().dimensions()
    }

    /// Returns the optional selection as a borrowed slice.
    ///
    /// # Returns
    ///
    /// - `Option<&[f32]>` - Selection coverage, or `None` when absent.
    pub(crate) fn get_selection_ref(&self) -> Option<&[f32]> {
        self.selection.as_deref()
    }

    /// Returns a shared copy of the optional selection storage.
    ///
    /// # Returns
    ///
    /// - `Option<Arc<[f32]>>` - Selection storage, or `None` when absent.
    pub(crate) fn get_selection_arc(&self) -> Option<Arc<[f32]>> {
        self.selection.clone()
    }

    /// Validates layer counts, dimensions, samples, opacity, and selection.
    ///
    /// # Arguments
    ///
    /// - `&State` - Trusted snapshot used to skip immutable image planes.
    ///
    /// # Returns
    ///
    /// - `Result<(), String>` - Success or a validation error.
    fn validate(&self, previous: &State) -> Result<(), String> {
        let layers: &[Layer] = self.get_layers();
        let active: usize = self.get_active();
        if layers.is_empty() || layers.len() > MAX_LAYERS || active >= layers.len() {
            return Err("invalid layer count or active index".into());
        }
        let dimensions: (u32, u32) = self.dimensions();
        for layer in layers {
            if layer.get_image().dimensions() != dimensions {
                return Err("all layers must share document dimensions".into());
            }
            if !previous
                .layers
                .iter()
                .any(|old: &Layer| Arc::ptr_eq(&old.image, &layer.image))
            {
                validate_image(layer.get_image())?;
            }
            if let Some(mask) = &layer.mask {
                let shared: bool = previous.layers.iter().any(|old: &Layer| {
                    old.mask
                        .as_ref()
                        .is_some_and(|m: &Arc<[f32]>| Arc::ptr_eq(m, mask))
                });
                if mask.len() != dimensions.0 as usize * dimensions.1 as usize {
                    return Err(MASK_INVALID.into());
                }
                if !shared && mask.iter().any(|value: &f32| !(0.0..=1.0).contains(value)) {
                    return Err(MASK_INVALID.into());
                }
            }
            let opacity: f32 = layer.get_opacity();
            if !opacity.is_finite() || !(0.0..=1.0).contains(&opacity) {
                return Err(ERROR_OPACITY_RANGE.into());
            }
        }
        if let Some(selection) = self.get_selection_ref()
            && !coverage_eq(&self.get_selection_arc(), &previous.selection)
        {
            let valid: bool = selection.len() == dimensions.0 as usize * dimensions.1 as usize
                && selection.par_chunks(16_384).all(|chunk: &[f32]| {
                    chunk.iter().all(|value: &f32| (0.0..=1.0).contains(value))
                });
            if !valid {
                return Err("invalid selection".into());
            }
        }
        validate_group_hierarchy(self.get_groups())?;
        for group in self.get_groups() {
            if let Some(mask) = group.mask() {
                if mask.len() != dimensions.0 as usize * dimensions.1 as usize {
                    return Err(MASK_INVALID.into());
                }
                if mask.iter().any(|value: &f32| !(0.0..=1.0).contains(value)) {
                    return Err(MASK_INVALID.into());
                }
            }
        }
        Ok(())
    }

    /// Dispatches an edit to the corresponding snapshot operation.
    ///
    /// # Arguments
    ///
    /// - `Edit` - The edit to apply.
    /// - `u64` - Owning document identifier for sharded cache lookups.
    ///
    /// # Returns
    ///
    /// - `Result<(), String>` - Result of the operation; an `Err` variant on failure.
    fn apply(&mut self, edit: Edit, doc_id: u64) -> Result<(), String> {
        match edit {
            Edit::Add(name, image) => self.add(&name, image)?,
            Edit::Stack(name, image) => {
                self.add(&name, image)?;
                self.isolate(true)?;
            }
            Edit::AddMany(layers) => {
                for (name, image) in layers {
                    self.add(&name, image)?;
                }
            }
            Edit::Align(images) => self.align(images)?,
            Edit::Replace(image) => self.replace(&image)?,
            Edit::Filter(image) => self.filter(image)?,
            Edit::Select(index) => self.select(index)?,
            Edit::Duplicate => self.duplicate()?,
            Edit::Delete => self.delete()?,
            Edit::Up => self.move_active(1)?,
            Edit::Down => self.move_active(-1)?,
            Edit::Solo => self.isolate(true)?,
            Edit::Others => self.isolate(false)?,
            Edit::Toggle => {
                let active: usize = self.get_active();
                let layer: &mut Layer = &mut self.get_mut_layers()[active];
                let visible: bool = layer.get_visible();
                layer.set_visible(!visible);
            }
            Edit::ToggleClipping => {
                let active: usize = self.get_active();
                let layer: &mut Layer = &mut self.get_mut_layers()[active];
                let clipped: bool = layer.get_clipped();
                layer.set_clipped(!clipped);
            }
            Edit::Opacity(opacity) => {
                if !opacity.is_finite() || !(0.0..=1.0).contains(&opacity) {
                    return Err(ERROR_OPACITY_RANGE.into());
                }
                let active: usize = self.get_active();
                self.get_mut_layers()[active].set_opacity(opacity);
            }
            Edit::Blend(blend) => {
                let active: usize = self.get_active();
                self.get_mut_layers()[active].set_blend(blend);
            }
            Edit::Rename(name) => {
                validate_name(&name)?;
                let active: usize = self.get_active();
                self.get_mut_layers()[active]
                    .get_mut_name()
                    .clone_from(&name);
            }
            Edit::Flatten => self.flatten(doc_id),
            Edit::MergeDown => self.merge_down(doc_id)?,
            Edit::Rotate => self.rotate(doc_id)?,
            Edit::FlipX => self.flip(true, doc_id)?,
            Edit::FlipY => self.flip(false, doc_id)?,
            Edit::Resize(width, height) => self.resize(width, height, doc_id)?,
            Edit::Crop(x, y, width, height) => self.crop(x, y, width, height, doc_id)?,
            Edit::TrimOpaque => {
                let layer: &Layer = &self.get_layers()[self.get_active()];
                let (x, y, width, height): (u32, u32, u32, u32) = opaque_bounds(layer)?;
                if (width, height) != self.dimensions() {
                    self.crop(x, y, width, height, doc_id)?;
                }
            }
            Edit::Rect(x, y, width, height) => self.rect(x, y, width, height)?,
            Edit::Ellipse(x, y, width, height) => self.ellipse(x, y, width, height)?,
            Edit::GradientSelection(start, end, shape, operation) => {
                self.gradient_selection(start, end, shape, operation)?
            }
            Edit::ColorRange(point, tolerance, edge, scope, operation) => {
                self.color_range(point, tolerance, edge, scope, operation)?;
            }
            Edit::Deselect => {
                self.set_selection(None);
            }
            Edit::InvertSelection => self.invert_selection(),
            Edit::ExpandSelection(radius) => {
                self.selection_morphology(radius, SelectionMorphology::Expand)?
            }
            Edit::ContractSelection(radius) => {
                self.selection_morphology(radius, SelectionMorphology::Contract)?
            }
            Edit::SelectionRim(radius) => {
                self.selection_morphology(radius, SelectionMorphology::Rim)?
            }
            Edit::Coverage(coverage, intersect) => self.coverage(coverage, intersect)?,
            Edit::Luminosity(low, high, transition, intersect) => {
                self.luminosity(low, high, transition, intersect)?
            }
            Edit::RevealSelection => self.reveal_selection()?,
            Edit::LoadMask => self.layer_selection(SelectionSource::Mask, SelectionOp::Replace)?,
            Edit::LayerSelection(source, op) => self.layer_selection(source, op)?,
            Edit::Mask | Edit::ClearMask | Edit::InvertMask => self.mask(edit)?,
            Edit::LayerMask
            | Edit::ReverseMask
            | Edit::RemoveMask
            | Edit::ToggleMask
            | Edit::ApplyMask => self.layer_mask(edit)?,
            Edit::Curves(curves) => {
                if !curves
                    .iter()
                    .flatten()
                    .all(|value: &f32| (0.0..=1.0).contains(value))
                {
                    return Err(CURVE_INVALID.into());
                }
                let active: usize = self.get_active();
                self.get_mut_layers()[active].curves = curves;
            }
            Edit::Move(dx, dy) => self.translate(dx, dy, doc_id)?,
            Edit::Stroke(points, radius, color, tool) => {
                if !matches!(tool, PaintTool::Mask | PaintTool::Reveal) {
                    self.ensure_pixels_unlocked()?;
                }
                stroke(self, &points, radius, color, tool)?
            }
            Edit::CloneStamp(source, path, radius, hardness, opacity) => {
                self.ensure_pixels_unlocked()?;
                apply_clone_stamp(self, source, &path, radius, hardness, opacity)?
            }
            Edit::Fill(color) => {
                self.ensure_pixels_unlocked()?;
                fill(self, color)?
            }
            Edit::Feather(radius) => self.feather(radius)?,
            Edit::Wand(tolerance, contiguous) => self.wand(tolerance, contiguous)?,
            Edit::LinearGradient(start, end) => {
                self.ensure_pixels_unlocked()?;
                gradient(self, start, end, false)?
            }
            Edit::RadialGradient(inner, outer) => {
                self.ensure_pixels_unlocked()?;
                gradient(self, inner, outer, true)?
            }
            Edit::AddAdjustment(name, adjustment) => {
                validate_name(&name)?;
                adjustment.validate()?;
                if self.get_layers().len() >= MAX_LAYERS {
                    return Err(ERROR_LAYER_LIMIT.into());
                }
                let (w, h): (u32, u32) = self.dimensions();
                let blank: Rgba32FImage = Rgba32FImage::new(w, h);
                self.get_mut_layers().push(Layer {
                    name,
                    visible: true,
                    opacity: 1.0,
                    blend: Blend::Normal,
                    clipped: false,
                    image: Arc::new(blank),
                    mask: None,
                    mask_enabled: true,
                    mask_density: 1.0,
                    mask_feather: 0.0,
                    mask_linked: true,
                    curves: IDENTITY_CURVES,
                    fill_opacity: 1.0,
                    lock_alpha: false,
                    lock_pixels: false,
                    blend_if: None,
                    blend_if_config: None,
                    group_id: None,
                    adjustment: Some(adjustment),
                    style: None,
                    style_visible: true,
                    position: (0, 0),
                    shape: None,
                    vector_mask: None,
                    text_layer: None,
                    smart_object: None,
                });
                let active: usize = self.get_layers().len() - 1;
                self.set_active(active);
            }
            Edit::SetAdjustment(adjustment) => {
                if let Some(adj) = adjustment.as_ref() {
                    adj.validate()?;
                }
                let active: usize = self.get_active();
                self.get_mut_layers()[active].set_adjustment(adjustment);
            }
            Edit::SetLayerStyle(style) => {
                if let Some(st) = style.as_ref() {
                    st.validate()?;
                }
                let active: usize = self.get_active();
                self.get_mut_layers()[active].set_style(style);
            }
            Edit::SetLockAlpha(locked) => {
                let active: usize = self.get_active();
                self.get_mut_layers()[active].set_lock_alpha(locked);
            }
            Edit::SetLockPixels(locked) => {
                let active: usize = self.get_active();
                self.get_mut_layers()[active].set_lock_pixels(locked);
            }
            Edit::SetFillOpacity(opacity) => {
                if !opacity.is_finite() || !(0.0..=1.0).contains(&opacity) {
                    return Err(ERROR_FILL_OPACITY.into());
                }
                let active: usize = self.get_active();
                self.get_mut_layers()[active].set_fill_opacity(opacity);
            }
            Edit::SetBlendIf(stops) => {
                if let Some(ramp) = stops
                    && !validate_blend_if_ramp(ramp)
                {
                    return Err(ERROR_BLEND_IF.into());
                }
                let active: usize = self.get_active();
                self.get_mut_layers()[active].set_blend_if(stops);
                self.get_mut_layers()[active]
                    .set_blend_if_config(stops.map(BlendIfConfig::from_gray_this_layer));
            }
            Edit::SetBlendIfConfig(config) => {
                if let Some(cfg) = config {
                    cfg.validate()?;
                }
                let active: usize = self.get_active();
                self.get_mut_layers()[active].set_blend_if_config(config);
                let gray_this: Option<[f32; 4]> = config.and_then(|cfg: BlendIfConfig| {
                    let r: [f32; 4] = cfg.get_gray().get_this_layer();
                    (r != [0.0, 0.0, 1.0, 1.0]).then_some(r)
                });
                self.get_mut_layers()[active].set_blend_if(gray_this);
            }
            Edit::SetMaskDensity(density) => {
                if !density.is_finite() || !(0.0..=1.0).contains(&density) {
                    return Err(ERROR_MASK_DENSITY.into());
                }
                let active: usize = self.get_active();
                self.get_mut_layers()[active].set_mask_density(density);
            }
            Edit::SetMaskFeather(radius) => {
                if !radius.is_finite() || !(0.0..=MAX_FEATHER_RADIUS).contains(&radius) {
                    return Err(ERROR_FEATHER_RADIUS.into());
                }
                let active: usize = self.get_active();
                self.get_mut_layers()[active].set_mask_feather(radius);
            }
            Edit::SetMaskLinked(linked) => {
                let active: usize = self.get_active();
                self.get_mut_layers()[active].set_mask_linked(linked);
            }
            Edit::CreateGroup(name, layer_indices, parent_group_id) => {
                self.create_group(name, &layer_indices, parent_group_id)?;
            }
            Edit::Ungroup(group_id) => self.ungroup(group_id)?,
            Edit::SetGroupProps(group_id, props) => self.set_group_props(group_id, props)?,
            Edit::ToggleGroupExpanded(group_id) => self.toggle_group_expanded(group_id)?,
            Edit::GroupMaskAction(group_id, op) => self.group_mask_action(group_id, op)?,
            Edit::SetGroup(group_id) => {
                let active: usize = self.get_active();
                self.get_mut_layers()[active].set_group_id(group_id);
            }
            Edit::SpotHeal(center, radius, hardness) => {
                apply_spot_heal(self, doc_id, center, radius, hardness)?
            }
            Edit::HealBrush(source, path, radius, hardness, strength, sample_all) => {
                apply_heal_brush(
                    self,
                    doc_id,
                    source,
                    &path,
                    (radius, hardness, strength),
                    sample_all,
                )?
            }
            Edit::RetouchStroke(points, radius, hardness, flow, color, brush) => {
                apply_retouch_stroke(self, &points, radius, hardness, flow, color, brush)?
            }
            Edit::CloneStampAll(source, path, radius, hardness, opacity) => {
                apply_clone_stamp_composite(self, source, &path, radius, hardness, opacity, doc_id)?
            }
            Edit::FreeTransform(translate, scale, rotate_deg, skew_deg, filter) => {
                apply_free_transform(self, translate, scale, rotate_deg, skew_deg, filter, doc_id)?
            }
            Edit::PerspectiveTransform(matrix, filter) => {
                apply_homography(self, matrix, filter, doc_id)?
            }
            Edit::Liquify(points, radius, strength, mode) => {
                apply_liquify(self, &points, radius, strength, mode)?
            }
            Edit::CanvasSize(w, h, anchor, fill_color) => {
                apply_canvas_size(self, w, h, anchor, fill_color, doc_id)?;
                self.get_mut_channels().clear();
            }
            Edit::ResizeFiltered(w, h, filter) => {
                apply_resize_filtered(self, w, h, filter, doc_id)?;
                self.get_mut_channels().clear();
            }
            Edit::Lasso(vertices, op) => apply_lasso(self, &vertices, op)?,
            Edit::MagicWand(seed, tolerance, contiguous, sample_all, op) => {
                apply_magic_wand(self, seed, tolerance, contiguous, sample_all, op, doc_id)?
            }
            Edit::SmoothSelection(radius) => {
                if radius > 0 {
                    self.selection_morphology(radius, SelectionMorphology::Expand)?;
                    self.selection_morphology(radius, SelectionMorphology::Contract)?;
                }
            }
            Edit::BorderSelection(radius) => {
                if radius > 0 {
                    self.selection_morphology(radius, SelectionMorphology::Rim)?;
                }
            }
            Edit::SaveChannel(name) => {
                validate_name(&name)?;
                let Some(sel) = self.get_selection_arc() else {
                    return Err(ERROR_REVEAL_SELECTION.into());
                };
                if !self.get_channels().contains_key(&name)
                    && self.get_channels().len() >= MAX_SAVED_CHANNELS
                {
                    return Err(ERROR_LAYER_LIMIT.into());
                }
                self.get_mut_channels().insert(name, sel);
            }
            Edit::LoadChannel(name, op) => {
                let Some(plane) = self.get_channels().get(&name).cloned() else {
                    return Err(ERROR_CHANNEL_MISSING.into());
                };
                let merged: Vec<f32> =
                    merge_selection_op(self.get_selection_ref(), plane.to_vec(), op)?;
                self.set_selection(Some(Arc::from(merged)));
            }
            Edit::DeleteChannel(name) => {
                if self.get_mut_channels().remove(&name).is_none() {
                    return Err(ERROR_CHANNEL_MISSING.into());
                }
            }
            Edit::GradientFill(start, end, shape, stops, opacity, blend) => {
                apply_gradient_fill(self, start, end, shape, &stops, opacity, blend)?
            }
            Edit::FrequencySeparation(radius) => apply_frequency_separation(self, radius)?,
            Edit::EdgeRefineSelection(radius, eps) => {
                apply_edge_refine_selection(self, radius, eps)?
            }
            Edit::ContentAwareFill => apply_content_aware_fill(self)?,
            Edit::AddShapeLayer(name, shape) => {
                validate_name(&name)?;
                shape.validate()?;
                if self.get_layers().len() >= MAX_LAYERS {
                    return Err(ERROR_LAYER_LIMIT.into());
                }
                let dims: (u32, u32) = self.dimensions();
                let img: Rgba32FImage = shape.rasterize_for_doc(doc_id, dims);
                self.add(&name, img)?;
                let active: usize = self.get_active();
                self.get_mut_layers()[active].set_shape(Some(shape));
            }
            Edit::SetVectorMask(mask) => {
                if let Some(vm) = mask.as_ref() {
                    vm.validate()?;
                }
                let active: usize = self.get_active();
                self.get_mut_layers()[active].set_vector_mask(mask);
            }
            Edit::StrokePath(path, width, color) => {
                apply_stroke_path(self, &path, width, color)?;
            }
            Edit::PathToSelection(path, op) => {
                apply_path_to_selection(self, &path, op)?;
            }
            Edit::AddTextLayer(name, text_data) => {
                validate_name(&name)?;
                text_data.validate()?;
                if self.get_layers().len() >= MAX_LAYERS {
                    return Err(ERROR_LAYER_LIMIT.into());
                }
                let dims: (u32, u32) = self.dimensions();
                let img: Rgba32FImage = text_data.rasterize_for_doc(doc_id, dims);
                self.add(&name, img)?;
                let active: usize = self.get_active();
                self.get_mut_layers()[active].set_text_layer(Some(text_data));
            }
            Edit::UpdateTextLayer(text_data) => {
                text_data.validate()?;
                let active: usize = self.get_active();
                if self.get_layers()[active].get_lock_pixels() {
                    return Err(ERROR_PIXELS_LOCKED.into());
                }
                if self.get_layers()[active].get_text_layer().is_none() {
                    return Err(ERROR_NOT_TEXT_LAYER.into());
                }
                let dims: (u32, u32) = self.dimensions();
                let img: Rgba32FImage = text_data.rasterize_for_doc(doc_id, dims);
                let layer: &mut Layer = &mut self.get_mut_layers()[active];
                layer.set_image(Arc::new(img));
                layer.set_text_layer(Some(text_data));
            }
            Edit::RasterizeTextLayer => {
                let active: usize = self.get_active();
                if self.get_layers()[active].get_text_layer().is_none() {
                    return Err(ERROR_NOT_TEXT_LAYER.into());
                }
                self.get_mut_layers()[active].set_text_layer(None);
            }
            Edit::ConvertToSmartObject => {
                let active: usize = self.get_active();
                if self.get_layers()[active].get_smart_object().is_some() {
                    return Err(ERROR_ALREADY_SMART_OBJECT.into());
                }
                let src: Arc<Rgba32FImage> = Arc::clone(self.get_layers()[active].get_image());
                let smart: SmartObject = SmartObject::new_identity(src);
                self.get_mut_layers()[active].set_smart_object(Some(smart));
            }
            Edit::AddSmartFilter(filter) => {
                filter.validate()?;
                let active: usize = self.get_active();
                let dims: (u32, u32) = self.dimensions();
                let Some(smart) = self.get_mut_layers()[active].smart_object.as_mut() else {
                    return Err(ERROR_NOT_SMART_OBJECT.into());
                };
                if smart.get_filters().len() >= MAX_SMART_FILTERS {
                    return Err(ERROR_SMART_FILTER_LIMIT.into());
                }
                smart.get_mut_filters().push(filter);
                let rendered: Rgba32FImage = smart.render_to_canvas_for_doc(doc_id, dims)?;
                self.get_mut_layers()[active].set_image(Arc::new(rendered));
            }
            Edit::UpdateSmartFilter(index, filter) => {
                filter.validate()?;
                let active: usize = self.get_active();
                let dims: (u32, u32) = self.dimensions();
                let Some(smart) = self.get_mut_layers()[active].smart_object.as_mut() else {
                    return Err(ERROR_NOT_SMART_OBJECT.into());
                };
                if index >= smart.get_filters().len() {
                    return Err(ERROR_SMART_FILTER_INDEX.into());
                }
                smart.get_mut_filters()[index] = filter;
                let rendered: Rgba32FImage = smart.render_to_canvas_for_doc(doc_id, dims)?;
                self.get_mut_layers()[active].set_image(Arc::new(rendered));
            }
            Edit::RemoveSmartFilter(index) => {
                let active: usize = self.get_active();
                let dims: (u32, u32) = self.dimensions();
                let Some(smart) = self.get_mut_layers()[active].smart_object.as_mut() else {
                    return Err(ERROR_NOT_SMART_OBJECT.into());
                };
                if index >= smart.get_filters().len() {
                    return Err(ERROR_SMART_FILTER_INDEX.into());
                }
                smart.get_mut_filters().remove(index);
                let rendered: Rgba32FImage = smart.render_to_canvas_for_doc(doc_id, dims)?;
                self.get_mut_layers()[active].set_image(Arc::new(rendered));
            }
            Edit::RasterizeSmartObject => {
                let active: usize = self.get_active();
                if self.get_layers()[active].get_smart_object().is_none() {
                    return Err(ERROR_NOT_SMART_OBJECT.into());
                }
                self.get_mut_layers()[active].set_smart_object(None);
            }
            Edit::BrushStroke(points, color, preset, tool) => {
                apply_preset_brush_stroke(self, &points, color, &preset, tool)?;
            }
            Edit::FloodFill(seed, color, tolerance, contiguous, opacity, blend) => {
                apply_flood_fill(self, seed, color, tolerance, contiguous, opacity, blend)?;
            }
            Edit::MixerBrush(points, cfg) => {
                apply_mixer_brush(self, &points, &cfg)?;
            }
            Edit::PatternStamp(points, preset, tw, th, pixels, scale, offset) => {
                apply_pattern_stamp(self, &points, &preset, (tw, th), &pixels, scale, offset)?;
            }
            Edit::EdgeDecontaminate(amount) => apply_edge_decontaminate(self, amount, doc_id)?,
            Edit::QuickSelect(points, radius, op) => {
                apply_quick_select(self, &points, radius, op, doc_id)?;
            }
            Edit::SelectSubject => apply_select_subject(self, doc_id)?,
            Edit::MeshWarp(cols, rows, control_points, filter) => {
                apply_mesh_warp(self, cols, rows, &control_points, filter)?;
            }
            Edit::PuppetWarp(pins, stiffness, filter) => {
                apply_puppet_warp(self, &pins, stiffness, filter)?;
            }
            Edit::AddGuide(guide) => {
                guide.validate()?;
                if self.get_guides().len() >= MAX_GUIDES {
                    return Err(ERROR_GUIDE_INVALID.into());
                }
                self.get_mut_guides().push(guide);
            }
            Edit::RemoveGuide(index) => {
                if index >= self.get_guides().len() {
                    return Err(ERROR_GUIDE_INDEX.into());
                }
                self.get_mut_guides().remove(index);
            }
            Edit::ClearGuides => self.get_mut_guides().clear(),
            Edit::SetGridConfig(grid) => {
                grid.validate()?;
                self.set_grid(grid);
            }
            Edit::AddArtboard(artboard) => {
                artboard.validate()?;
                if self.get_artboards().len() >= MAX_ARTBOARDS
                    || self
                        .get_artboards()
                        .iter()
                        .any(|ab: &Artboard| ab.get_id() == artboard.get_id())
                {
                    return Err(ERROR_ARTBOARD_INVALID.into());
                }
                self.get_mut_artboards().push(artboard);
            }
            Edit::RemoveArtboard(id) => {
                let Some(pos) = self
                    .get_artboards()
                    .iter()
                    .position(|ab: &Artboard| ab.get_id() == id)
                else {
                    return Err(ERROR_ARTBOARD_MISSING.into());
                };
                self.get_mut_artboards().remove(pos);
            }
            Edit::AddSlice(slice) => {
                slice.validate()?;
                if self.get_slices().len() >= MAX_SLICES
                    || self
                        .get_slices()
                        .iter()
                        .any(|sl: &Slice| sl.get_id() == slice.get_id())
                {
                    return Err(ERROR_SLICE_INVALID.into());
                }
                self.get_mut_slices().push(slice);
            }
            Edit::RemoveSlice(id) => {
                let Some(pos) = self
                    .get_slices()
                    .iter()
                    .position(|sl: &Slice| sl.get_id() == id)
                else {
                    return Err(ERROR_SLICE_MISSING.into());
                };
                self.get_mut_slices().remove(pos);
            }
            Edit::SetLayerStyleVisible(visible) => {
                let active: usize = self.get_active();
                self.get_mut_layers()[active].set_style_visible(visible);
            }
            Edit::SaveLayerComp(name, comment, vis, pos, app) => {
                apply_save_layer_comp(self, name, comment, vis, pos, app)?;
            }
            Edit::ApplyLayerComp(name) => {
                apply_restore_layer_comp(self, &name, doc_id)?;
            }
            Edit::RemoveLayerComp(name) => {
                apply_remove_layer_comp(self, &name)?;
            }
            Edit::SelectColorRange(target_rgb, fuzziness, op) => {
                apply_select_color_range(self, target_rgb, fuzziness, op, doc_id)?;
            }
            Edit::SelectLuminosityRange(low_in, low_out, high_in, high_out, op) => {
                apply_select_luminosity_range(
                    self, low_in, low_out, high_in, high_out, op, doc_id,
                )?;
            }
            Edit::SelectFocusArea(threshold, softness, op) => {
                apply_select_focus_area(self, threshold, softness, op, doc_id)?;
            }
            Edit::HighPass(radius) => {
                apply_commercial_filter(self, &SmartFilterKind::HighPass { radius })?;
            }
            Edit::MotionBlur(angle_deg, distance) => {
                apply_commercial_filter(
                    self,
                    &SmartFilterKind::MotionBlur {
                        angle_deg,
                        distance,
                    },
                )?;
            }
            Edit::RadialBlur(center, amount, zoom) => {
                apply_commercial_filter(
                    self,
                    &SmartFilterKind::RadialBlur {
                        center,
                        amount,
                        zoom,
                    },
                )?;
            }
            Edit::DisplacementMap(scale_x, scale_y, wrap, map_width, map_height, map_rg) => {
                let kind: SmartFilterKind = SmartFilterKind::DisplacementMap {
                    scale_x,
                    scale_y,
                    wrap,
                    map_width,
                    map_height,
                    map_rg,
                };
                apply_commercial_filter(self, &kind)?;
            }
            Edit::ApplyLiquify(strokes, filter) => {
                apply_liquify_strokes(self, &strokes, filter)?;
            }
            Edit::CloneStampStroke(strokes, cfg) => {
                apply_clone_stamp_stroke(self, &strokes, &cfg, doc_id)?;
            }
            Edit::HealingBrushStroke(strokes, cfg) => {
                apply_healing_brush_stroke(self, &strokes, &cfg, doc_id)?;
            }
            Edit::GradientFillPro(opts) => {
                apply_gradient_fill_pro(self, &opts)?;
            }
            Edit::LensBlur(
                radius,
                blades,
                rotation_deg,
                specular_brightness,
                specular_threshold,
            ) => {
                apply_commercial_filter(
                    self,
                    &SmartFilterKind::LensBlur {
                        radius,
                        blades,
                        rotation_deg,
                        specular_brightness,
                        specular_threshold,
                    },
                )?;
            }
            Edit::MinimumFilter(radius) => {
                apply_commercial_filter(self, &SmartFilterKind::Minimum { radius })?;
            }
            Edit::MaximumFilter(radius) => {
                apply_commercial_filter(self, &SmartFilterKind::Maximum { radius })?;
            }
            Edit::PerspectiveWarp { quad, filter } => {
                apply_perspective_warp(self, quad, filter)?;
            }
            Edit::MatchColor {
                reference_layer,
                luminance,
                color_intensity,
                fade,
            } => {
                apply_match_color(self, reference_layer, luminance, color_intensity, fade)?;
            }
        }
        Ok(())
    }

    /// Appends a validated layer and makes it active.
    ///
    /// # Arguments
    ///
    /// - `&str` - The new layer name.
    /// - `Rgba32FImage` - The new layer image.
    ///
    /// # Returns
    ///
    /// - `Result<(), String>` - Success or a validation error.
    fn add(&mut self, name: &str, image: Rgba32FImage) -> Result<(), String> {
        validate_name(name)?;
        validate_image(&image)?;
        if image.dimensions() != self.dimensions() {
            return Err("added image dimensions do not match the document".into());
        }
        if self.get_layers().len() >= MAX_LAYERS {
            return Err(ERROR_LAYER_LIMIT.into());
        }
        self.get_mut_layers().push(Layer {
            name: name.into(),
            visible: true,
            opacity: 1.0,
            blend: Blend::Normal,
            clipped: false,
            mask: None,
            mask_enabled: true,
            mask_density: 1.0,
            mask_feather: 0.0,
            mask_linked: true,
            curves: IDENTITY_CURVES,
            image: Arc::new(image),
            fill_opacity: 1.0,
            lock_alpha: false,
            lock_pixels: false,
            blend_if: None,
            blend_if_config: None,
            group_id: None,
            adjustment: None,
            style: None,
            style_visible: true,
            position: (0, 0),
            shape: None,
            vector_mask: None,
            text_layer: None,
            smart_object: None,
        });
        let active: usize = self.get_layers().len() - 1;
        self.set_active(active);
        Ok(())
    }

    /// Creates a new hierarchical layer group and assigns the requested layer indices to it.
    ///
    /// # Arguments
    ///
    /// - `String` - Human-readable group name.
    /// - `&[usize]` - Layer indices to place directly inside the new group.
    /// - `Option<u32>` - Optional parent group identifier.
    ///
    /// # Returns
    ///
    /// - `Result<(), String>` - Success or validation error.
    fn create_group(
        &mut self,
        name: String,
        layer_indices: &[usize],
        parent_group_id: Option<u32>,
    ) -> Result<(), String> {
        validate_name(&name)?;
        if self.get_groups().len() >= MAX_LAYERS {
            return Err(ERROR_LAYER_LIMIT.into());
        }
        if let Some(pid) = parent_group_id
            && !self
                .get_groups()
                .iter()
                .any(|g: &LayerGroup| g.get_id() == pid)
        {
            return Err(ERROR_GROUP_MISSING.into());
        }
        let layer_count: usize = self.get_layers().len();
        if layer_indices.iter().any(|idx: &usize| *idx >= layer_count) {
            return Err(ERROR_GROUP_LAYER_BOUNDS.into());
        }
        let next_id: u32 = self
            .get_groups()
            .iter()
            .map(LayerGroup::get_id)
            .max()
            .unwrap_or(0)
            .checked_add(1)
            .ok_or_else(|| ERROR_LAYER_LIMIT.to_owned())?;
        self.get_mut_groups().push(LayerGroup {
            id: next_id,
            name,
            parent_group_id,
            visible: true,
            expanded: true,
            opacity: 1.0,
            blend: Blend::PassThrough,
            clipped: false,
            mask: None,
            mask_enabled: true,
        });
        for &idx in layer_indices {
            self.get_mut_layers()[idx].set_group_id(Some(next_id));
        }
        Ok(())
    }

    /// Dissolves an existing group and reparents its direct child layers and child groups to its parent.
    ///
    /// # Arguments
    ///
    /// - `u32` - Identifier of the group to dissolve.
    ///
    /// # Returns
    ///
    /// - `Result<(), String>` - Success or missing-group error.
    fn ungroup(&mut self, group_id: u32) -> Result<(), String> {
        let Some(pos) = self
            .get_groups()
            .iter()
            .position(|g: &LayerGroup| g.get_id() == group_id)
        else {
            return Err(ERROR_GROUP_MISSING.into());
        };
        let parent_id: Option<u32> = self.get_groups()[pos].get_parent_group_id();
        for layer in self.get_mut_layers() {
            if layer.get_group_id() == Some(group_id) {
                layer.set_group_id(parent_id);
            }
        }
        for group in self.get_mut_groups() {
            if group.get_parent_group_id() == Some(group_id) {
                group.set_parent_group_id(parent_id);
            }
        }
        self.get_mut_groups().remove(pos);
        Ok(())
    }

    /// Applies an atomic partial property update to an existing layer group.
    ///
    /// # Arguments
    ///
    /// - `u32` - Target group identifier.
    /// - `GroupProps` - Properties to update.
    ///
    /// # Returns
    ///
    /// - `Result<(), String>` - Success or validation error.
    fn set_group_props(&mut self, group_id: u32, props: GroupProps) -> Result<(), String> {
        let Some(pos) = self
            .get_groups()
            .iter()
            .position(|g: &LayerGroup| g.get_id() == group_id)
        else {
            return Err(ERROR_GROUP_MISSING.into());
        };
        if let Some(name) = props.get_name() {
            validate_name(name)?;
            self.get_mut_groups()[pos].set_name(name.clone());
        }
        if let Some(visible) = props.get_visible() {
            self.get_mut_groups()[pos].set_visible(visible);
        }
        if let Some(opacity) = props.get_opacity() {
            if !opacity.is_finite() || !(0.0..=1.0).contains(&opacity) {
                return Err(ERROR_OPACITY_RANGE.into());
            }
            self.get_mut_groups()[pos].set_opacity(opacity);
        }
        if let Some(blend) = props.get_blend() {
            self.get_mut_groups()[pos].set_blend(blend);
        }
        if let Some(clipped) = props.get_clipped() {
            self.get_mut_groups()[pos].set_clipped(clipped);
        }
        if let Some(parent_opt) = props.get_parent_group_id() {
            self.get_mut_groups()[pos].set_parent_group_id(parent_opt);
            validate_group_hierarchy(self.get_groups())?;
        }
        Ok(())
    }

    /// Toggles the UI expanded disclosure state of an existing layer group.
    ///
    /// # Arguments
    ///
    /// - `u32` - Target group identifier.
    ///
    /// # Returns
    ///
    /// - `Result<(), String>` - Success or missing-group error.
    fn toggle_group_expanded(&mut self, group_id: u32) -> Result<(), String> {
        let Some(pos) = self
            .get_groups()
            .iter()
            .position(|g: &LayerGroup| g.get_id() == group_id)
        else {
            return Err(ERROR_GROUP_MISSING.into());
        };
        let expanded: bool = self.get_groups()[pos].get_expanded();
        self.get_mut_groups()[pos].set_expanded(!expanded);
        Ok(())
    }

    /// Creates, toggles, inverts, or removes a coverage mask on an existing layer group.
    ///
    /// # Arguments
    ///
    /// - `u32` - Target group identifier.
    /// - `GroupMaskOp` - Group mask operation.
    ///
    /// # Returns
    ///
    /// - `Result<(), String>` - Success or validation error.
    fn group_mask_action(&mut self, group_id: u32, op: GroupMaskOp) -> Result<(), String> {
        let Some(pos) = self
            .get_groups()
            .iter()
            .position(|g: &LayerGroup| g.get_id() == group_id)
        else {
            return Err(ERROR_GROUP_MISSING.into());
        };
        let dims: (u32, u32) = self.dimensions();
        let count: usize = dims.0 as usize * dims.1 as usize;
        match op {
            GroupMaskOp::RevealAll => {
                self.get_mut_groups()[pos].set_mask(Some(vec![1.0; count].into()));
                self.get_mut_groups()[pos].set_mask_enabled(true);
            }
            GroupMaskOp::HideAll => {
                self.get_mut_groups()[pos].set_mask(Some(vec![0.0; count].into()));
                self.get_mut_groups()[pos].set_mask_enabled(true);
            }
            GroupMaskOp::RevealSelection => {
                let Some(sel) = self.get_selection_arc() else {
                    return Err(ERROR_REVEAL_SELECTION.into());
                };
                self.get_mut_groups()[pos].set_mask(Some(sel));
                self.get_mut_groups()[pos].set_mask_enabled(true);
                self.set_selection(None);
            }
            GroupMaskOp::HideSelection => {
                let Some(sel) = self.get_selection_arc() else {
                    return Err(ERROR_REVEAL_SELECTION.into());
                };
                let inv: Arc<[f32]> = sel
                    .par_iter()
                    .map(|v: &f32| 1.0 - v)
                    .collect::<Vec<f32>>()
                    .into();
                self.get_mut_groups()[pos].set_mask(Some(inv));
                self.get_mut_groups()[pos].set_mask_enabled(true);
                self.set_selection(None);
            }
            GroupMaskOp::Toggle => {
                if self.get_groups()[pos].mask().is_none() {
                    return Err(MASK_MISSING.into());
                }
                let enabled: bool = self.get_groups()[pos].get_mask_enabled();
                self.get_mut_groups()[pos].set_mask_enabled(!enabled);
            }
            GroupMaskOp::Invert => {
                let Some(mask) = self.get_groups()[pos].mask() else {
                    return Err(MASK_MISSING.into());
                };
                let inv: Arc<[f32]> = mask
                    .par_iter()
                    .map(|v: &f32| 1.0 - v)
                    .collect::<Vec<f32>>()
                    .into();
                self.get_mut_groups()[pos].set_mask(Some(inv));
            }
            GroupMaskOp::Remove => {
                if self.get_groups()[pos].mask().is_none() {
                    return Err(MASK_MISSING.into());
                }
                self.get_mut_groups()[pos].set_mask(None);
                self.get_mut_groups()[pos].set_mask_enabled(true);
            }
        }
        Ok(())
    }

    /// Set visibility in one history operation, retaining the current selection.
    ///
    /// # Arguments
    ///
    /// - `bool` - Show only the active layer, or only the other layers.
    ///
    /// # Returns
    ///
    /// - `Result<(), String>` - An error if the document has no other layers.
    fn isolate(&mut self, solo: bool) -> Result<(), String> {
        if !solo && self.get_layers().len() < 2 {
            return Err(NO_OTHER_LAYERS.into());
        }
        let index: usize = self.get_active();
        for (i, layer) in self.get_mut_layers().iter_mut().enumerate() {
            layer.set_visible((i == index) == solo);
        }
        Ok(())
    }

    /// Replaces visible layer images in bottom-first order.
    ///
    /// # Arguments
    ///
    /// - `Vec<Rgba32FImage>` - One owned, full-frame buffer per visible layer.
    ///
    /// # Returns
    ///
    /// - `Result<(), String>` - Success or a validation error.
    fn align(&mut self, images: Vec<Rgba32FImage>) -> Result<(), String> {
        if self
            .get_layers()
            .iter()
            .any(|layer: &Layer| layer.get_visible() && layer.mask.is_some())
        {
            return Err(MASK_ALIGN.into());
        }
        let visible: usize = self
            .get_layers()
            .iter()
            .filter(|layer: &&Layer| layer.get_visible())
            .count();
        if images.len() != visible {
            return Err("alignment requires one image per visible layer".into());
        }
        for (layer, image) in self
            .get_mut_layers()
            .iter_mut()
            .filter(|layer: &&mut Layer| layer.get_visible())
            .zip(images)
        {
            validate_image(&image)?;
            if image.dimensions() != layer.get_image().dimensions() {
                return Err("alignment image dimensions do not match the document".into());
            }
            layer.set_image(Arc::new(image));
        }
        Ok(())
    }

    /// Replaces the active image directly or composites through a selection.
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - The replacement image.
    ///
    /// # Returns
    ///
    /// - `Result<(), String>` - Success or a validation error.
    fn replace(&mut self, image: &Rgba32FImage) -> Result<(), String> {
        self.ensure_pixels_unlocked()?;
        validate_image(image)?;
        if image.dimensions() != self.dimensions() {
            return Err("replacement dimensions do not match the document".into());
        }
        let active: usize = self.get_active();
        let lock_alpha: bool = self.get_layers()[active].get_lock_alpha();
        if let Some(selection) = self.get_selection_ref() {
            let mut blended: Rgba32FImage = self.get_layers()[active].get_image().as_ref().clone();
            for ((dst, src), mask) in blended
                .pixels_mut()
                .zip(image.pixels())
                .zip(selection.iter())
            {
                let alpha: f32 = src.0[3] * mask;
                let previous: [f32; 4] = dst.0;
                if lock_alpha {
                    if previous[3] <= 0.0 || alpha <= 0.0 {
                        continue;
                    }
                    for channel in 0..3 {
                        dst.0[channel] = src.0[channel] * alpha + previous[channel] * (1.0 - alpha);
                    }
                    dst.0[3] = previous[3];
                    continue;
                }
                let output_alpha: f32 = alpha + previous[3] * (1.0 - alpha);
                for channel in 0..3 {
                    dst.0[channel] = if output_alpha > f32::EPSILON {
                        (src.0[channel] * alpha + previous[channel] * previous[3] * (1.0 - alpha))
                            / output_alpha
                    } else {
                        0.0
                    };
                }
                dst.0[3] = output_alpha;
            }
            self.get_mut_layers()[active].set_image(Arc::new(blended));
        } else if lock_alpha {
            let mut blended: Rgba32FImage = self.get_layers()[active].get_image().as_ref().clone();
            for (dst, src) in blended.pixels_mut().zip(image.pixels()) {
                if dst.0[3] > 0.0 {
                    dst.0[0] = src.0[0];
                    dst.0[1] = src.0[1];
                    dst.0[2] = src.0[2];
                }
            }
            self.get_mut_layers()[active].set_image(Arc::new(blended));
        } else {
            self.get_mut_layers()[active].set_image(Arc::new(image.clone()));
        }
        Ok(())
    }

    /// Replaces the active image or interpolates filtered RGB through the selection.
    ///
    /// # Arguments
    ///
    /// - `Rgba32FImage` - Owned replacement or filtered pixels.
    ///
    /// # Returns
    ///
    /// - `Result<(), String>` - Success or an image validation error.
    pub(crate) fn filter(&mut self, mut image: Rgba32FImage) -> Result<(), String> {
        self.ensure_pixels_unlocked()?;
        validate_image(&image)?;
        if image.dimensions() != self.dimensions() {
            return Err(ERROR_FILTER_DIMENSIONS.into());
        }
        if let Some(selection) = self.get_selection_ref() {
            let active: usize = self.get_active();
            let original: &[f32] = self.get_layers()[active].get_image().as_raw();
            image
                .as_mut()
                .par_chunks_exact_mut(4)
                .zip(original.par_chunks_exact(4))
                .zip(selection.par_iter())
                .with_min_len(4096)
                .for_each(|((output, before), mask): ((&mut [f32], &[f32]), &f32)| {
                    let mask: f32 = *mask;
                    output[3] = before[3];
                    if before[3] == 0.0 || mask == 0.0 {
                        output[..3].copy_from_slice(&before[..3]);
                    } else if mask != 1.0 {
                        for channel in 0..3 {
                            output[channel] = (f64::from(before[channel])
                                + (f64::from(output[channel]) - f64::from(before[channel]))
                                    * f64::from(mask))
                                as f32;
                        }
                    }
                });
        }
        let active: usize = self.get_active();
        self.get_mut_layers()[active].set_image(Arc::new(image));
        Ok(())
    }

    /// Selects a layer by index.
    ///
    /// # Arguments
    ///
    /// - `usize` - The zero-based layer index.
    ///
    /// # Returns
    ///
    /// - `Result<(), String>` - Success or an out-of-bounds error.
    fn select(&mut self, index: usize) -> Result<(), String> {
        if index >= self.get_layers().len() {
            return Err("layer index out of bounds".into());
        }
        self.set_active(index);
        Ok(())
    }

    /// Duplicates the active layer immediately above it.
    ///
    /// # Returns
    ///
    /// - `Result<(), String>` - Success or a layer-limit error.
    fn duplicate(&mut self) -> Result<(), String> {
        if self.get_layers().len() >= MAX_LAYERS {
            return Err(ERROR_LAYER_LIMIT.into());
        }
        let active: usize = self.get_active();
        let mut layer: Layer = self.get_layers()[active].clone();
        let source: &str = layer.get_name_ref();
        let end: usize = source.floor_char_boundary(MAX_NAME_BYTES - COPY_SUFFIX.len());
        layer.set_name(format!("{}{COPY_SUFFIX}", &source[..end]));
        self.get_mut_layers().insert(active + 1, layer);
        self.set_active(active + 1);
        Ok(())
    }

    /// Deletes the active layer while retaining one layer.
    ///
    /// # Returns
    ///
    /// - `Result<(), String>` - Success or a last-layer error.
    fn delete(&mut self) -> Result<(), String> {
        if self.get_layers().len() == 1 {
            return Err("cannot delete the last layer".into());
        }
        let active: usize = self.get_active();
        self.get_mut_layers().remove(active);
        let active: usize = active.min(self.get_layers().len() - 1);
        self.set_active(active);
        Ok(())
    }

    /// Moves the active layer by a signed offset.
    ///
    /// # Arguments
    ///
    /// - `isize` - The requested layer displacement.
    ///
    /// # Returns
    ///
    /// - `Result<(), String>` - Success, including no-op boundary moves.
    fn move_active(&mut self, delta: isize) -> Result<(), String> {
        let active: usize = self.get_active();
        let target: isize = active as isize + delta;
        if target < 0 || target as usize >= self.get_layers().len() {
            return Ok(());
        }
        let target: usize = target as usize;
        let layer: Layer = self.get_mut_layers().remove(active);
        self.get_mut_layers().insert(target, layer);
        self.set_active(target);
        Ok(())
    }

    /// Replaces all layers with one rendered layer.
    ///
    /// # Arguments
    ///
    /// - `u64` - Owning document identifier for sharded cache lookups.
    fn flatten(&mut self, doc_id: u64) {
        let selection: Option<Arc<[f32]>> = self.get_mut_selection().take();
        self.set_selection(None);
        let dims: (u32, u32) = self.dimensions();
        let image: Rgba32FImage = self.render_all_for_doc(doc_id);
        self.set_layers(vec![Layer {
            name: LAYER_FLATTENED_NAME.into(),
            visible: true,
            opacity: 1.0,
            blend: Blend::Normal,
            clipped: false,
            mask: None,
            mask_enabled: true,
            mask_density: 1.0,
            mask_feather: 0.0,
            mask_linked: true,
            curves: IDENTITY_CURVES,
            image: Arc::new(image),
            fill_opacity: 1.0,
            lock_alpha: false,
            lock_pixels: false,
            blend_if: None,
            blend_if_config: None,
            group_id: None,
            adjustment: None,
            style: None,
            style_visible: true,
            position: (0, 0),
            shape: None,
            vector_mask: None,
            text_layer: None,
            smart_object: None,
        }]);
        self.set_groups(Vec::new());
        self.set_active(0);
        self.set_selection(
            selection.filter(|selection: &Arc<[f32]>| {
                selection.len() == dims.0 as usize * dims.1 as usize
            }),
        );
    }

    /// Composites the active layer onto the layer below it.
    ///
    /// # Arguments
    ///
    /// - `u64` - Owning document identifier for sharded cache lookups.
    ///
    /// # Returns
    ///
    /// - `Result<(), String>` - Success or a missing-below-layer error.
    fn merge_down(&mut self, doc_id: u64) -> Result<(), String> {
        let active: usize = self.get_active();
        if active == 0 {
            return Err("no layer below the active layer".into());
        }
        let below: Layer = self.get_layers()[active - 1].clone();
        let active_layer: Layer = self.get_layers()[active].clone();
        let merged: State = State {
            layers: vec![below, active_layer],
            active: 1,
            selection: None,
            channels: BTreeMap::new(),
            groups: Vec::new(),
            guides: Vec::new(),
            grid: GridConfig::default(),
            artboards: Vec::new(),
            slices: Vec::new(),
            layer_comps: Vec::new(),
        };
        let image: Rgba32FImage = merged.render_all_for_doc(doc_id);
        let below_index: usize = active - 1;
        let below: &mut Layer = &mut self.get_mut_layers()[below_index];
        below.set_image(Arc::new(image));
        below.set_visible(true);
        below.set_opacity(1.0);
        below.set_blend(Blend::Normal);
        below.set_fill_opacity(1.0);
        below.set_blend_if(None);
        below.set_blend_if_config(None);
        below.set_adjustment(None);
        below.set_style(None);
        below.set_style_visible(true);
        below.set_position((0, 0));
        below.set_shape(None);
        below.set_vector_mask(None);
        below.set_text_layer(None);
        below.set_smart_object(None);
        below.set_mask_density(1.0);
        below.set_mask_feather(0.0);
        below.set_mask_linked(true);
        below.mask = None;
        below.mask_enabled = true;
        below.curves = IDENTITY_CURVES;
        self.get_mut_layers().remove(active);
        self.set_active(below_index);
        Ok(())
    }

    /// Ensure the active layer's pixels are not locked before destructive raster edits.
    ///
    /// # Returns
    ///
    /// - `Result<(), String>` - `Ok(())` when unlocked or locked-pixels error.
    fn ensure_pixels_unlocked(&self) -> Result<(), String> {
        if self.get_layers()[self.get_active()].get_lock_pixels() {
            return Err(ERROR_PIXELS_LOCKED.into());
        }
        Ok(())
    }

    /// Transform every saved alpha channel plane using a geometry mapping function.
    ///
    /// # Arguments
    ///
    /// - `(u32, u32)` - Prior document dimensions `(width, height)`.
    /// - `F` - Mapping function transforming one borrowed grayscale channel plane.
    ///
    /// # Returns
    ///
    /// - `Result<(), String>` - Success or invalid channel dimensions error.
    fn map_channels<F>(&mut self, dims: (u32, u32), mut op: F) -> Result<(), String>
    where
        F: FnMut(&ImageBuffer<Luma<f32>, &[f32]>) -> ImageBuffer<Luma<f32>, Vec<f32>>,
    {
        for plane_arc in self.get_mut_channels().values_mut() {
            let plane: ImageBuffer<Luma<f32>, &[f32]> =
                ImageBuffer::from_raw(dims.0, dims.1, plane_arc.as_ref()).ok_or(MASK_INVALID)?;
            *plane_arc = Arc::from(op(&plane).into_raw());
        }
        Ok(())
    }

    /// Rotates every layer by ninety degrees and clears the selection.
    ///
    /// # Arguments
    ///
    /// - `u64` - Owning document identifier for sharded cache lookups.
    ///
    /// # Returns
    ///
    /// - `Result<(), String>` - Success.
    fn rotate(&mut self, doc_id: u64) -> Result<(), String> {
        let dims: (u32, u32) = self.dimensions();
        let new_dims: (u32, u32) = (dims.1, dims.0);
        let rot_mat: [[f64; 3]; 3] = [
            [0.0, -1.0, f64::from(dims.1 - 1)],
            [1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0],
        ];
        for layer in self.get_mut_layers() {
            let rotated: Rgba32FImage = if let Some(smart) = layer.smart_object.as_mut() {
                let combined: [[f64; 3]; 3] = mat3_mul(rot_mat, smart.get_transform());
                smart.set_transform(combined);
                smart.render_to_canvas_for_doc(doc_id, new_dims)?
            } else {
                rotate90(layer.get_image().as_ref())
            };
            layer.map_mask(|plane: &ImageBuffer<Luma<f32>, &[f32]>| rotate90(plane))?;
            layer.set_image(Arc::new(rotated));
        }
        self.map_channels(dims, |plane: &ImageBuffer<Luma<f32>, &[f32]>| {
            rotate90(plane)
        })?;
        for group in self.get_mut_groups() {
            group.map_mask(dims, |plane: &ImageBuffer<Luma<f32>, &[f32]>| {
                rotate90(plane)
            })?;
        }
        self.set_selection(None);
        Ok(())
    }

    /// Flips the active layer and clears the selection.
    ///
    /// # Arguments
    ///
    /// - `bool` - Whether to flip horizontally rather than vertically.
    /// - `u64` - Owning document identifier for sharded cache lookups.
    ///
    /// # Returns
    ///
    /// - `Result<(), String>` - Success.
    fn flip(&mut self, horizontal: bool, doc_id: u64) -> Result<(), String> {
        self.ensure_pixels_unlocked()?;
        let dims: (u32, u32) = self.dimensions();
        let active: usize = self.get_active();
        let flip_mat: [[f64; 3]; 3] = if horizontal {
            [
                [-1.0, 0.0, f64::from(dims.0 - 1)],
                [0.0, 1.0, 0.0],
                [0.0, 0.0, 1.0],
            ]
        } else {
            [
                [1.0, 0.0, 0.0],
                [0.0, -1.0, f64::from(dims.1 - 1)],
                [0.0, 0.0, 1.0],
            ]
        };
        let image: Rgba32FImage =
            if let Some(smart) = self.get_mut_layers()[active].smart_object.as_mut() {
                let combined: [[f64; 3]; 3] = mat3_mul(flip_mat, smart.get_transform());
                smart.set_transform(combined);
                smart.render_to_canvas_for_doc(doc_id, dims)?
            } else if horizontal {
                flip_horizontal(self.get_layers()[active].get_image().as_ref())
            } else {
                flip_vertical(self.get_layers()[active].get_image().as_ref())
            };
        if self.get_layers()[active].get_mask_linked() {
            self.get_mut_layers()[active].map_mask(|plane: &ImageBuffer<Luma<f32>, &[f32]>| {
                if horizontal {
                    flip_horizontal(plane)
                } else {
                    flip_vertical(plane)
                }
            })?;
        }
        self.get_mut_layers()[active].set_image(Arc::new(image));
        self.set_selection(None);
        Ok(())
    }

    /// Resizes every layer with premultiplied alpha and clears the selection.
    ///
    /// # Arguments
    ///
    /// - `u32` - The new width.
    /// - `u32` - The new height.
    /// - `u64` - Owning document identifier for sharded cache lookups.
    ///
    /// # Returns
    ///
    /// - `Result<(), String>` - Success or a dimension error.
    fn resize(&mut self, width: u32, height: u32, doc_id: u64) -> Result<(), String> {
        validate_dimensions(width, height)?;
        let dims: (u32, u32) = self.dimensions();
        let sx: f64 = f64::from(width) / f64::from(dims.0);
        let sy: f64 = f64::from(height) / f64::from(dims.1);
        let scale_mat: [[f64; 3]; 3] = [
            [sx, 0.0, 0.5 * (sx - 1.0)],
            [0.0, sy, 0.5 * (sy - 1.0)],
            [0.0, 0.0, 1.0],
        ];
        for layer in self.get_mut_layers() {
            let resized: Rgba32FImage = if let Some(smart) = layer.smart_object.as_mut() {
                let combined: [[f64; 3]; 3] = mat3_mul(scale_mat, smart.get_transform());
                smart.set_transform(combined);
                smart.render_to_canvas_for_doc(doc_id, (width, height))?
            } else {
                Resampler::resize(
                    layer.get_image().as_ref(),
                    width,
                    height,
                    ResampleFilter::Bilinear,
                )?
            };
            layer.map_mask(|plane: &ImageBuffer<Luma<f32>, &[f32]>| {
                resize(plane, width, height, FilterType::Triangle)
            })?;
            layer.set_image(Arc::new(resized));
        }
        self.map_channels(dims, |plane: &ImageBuffer<Luma<f32>, &[f32]>| {
            resize(plane, width, height, FilterType::Triangle)
        })?;
        for group in self.get_mut_groups() {
            group.map_mask(dims, |plane: &ImageBuffer<Luma<f32>, &[f32]>| {
                resize(plane, width, height, FilterType::Triangle)
            })?;
        }
        self.set_selection(None);
        Ok(())
    }

    /// Crops every layer to a validated rectangle and clears the selection.
    ///
    /// # Arguments
    ///
    /// - `u32` - The crop origin x coordinate.
    /// - `u32` - The crop origin y coordinate.
    /// - `u32` - The crop width.
    /// - `u32` - The crop height.
    /// - `u64` - Owning document identifier for sharded cache lookups.
    ///
    /// # Returns
    ///
    /// - `Result<(), String>` - Success or a dimension error.
    fn crop(&mut self, x: u32, y: u32, width: u32, height: u32, doc_id: u64) -> Result<(), String> {
        validate_dimensions(width, height)?;
        let dims: (u32, u32) = self.dimensions();
        if u64::from(x) + u64::from(width) > u64::from(dims.0)
            || u64::from(y) + u64::from(height) > u64::from(dims.1)
        {
            return Err("crop rectangle exceeds document bounds".into());
        }
        let crop_mat: [[f64; 3]; 3] = [
            [1.0, 0.0, -f64::from(x)],
            [0.0, 1.0, -f64::from(y)],
            [0.0, 0.0, 1.0],
        ];
        for layer in self.get_mut_layers() {
            let cropped: Rgba32FImage = if let Some(smart) = layer.smart_object.as_mut() {
                let combined: [[f64; 3]; 3] = mat3_mul(crop_mat, smart.get_transform());
                smart.set_transform(combined);
                smart.render_to_canvas_for_doc(doc_id, (width, height))?
            } else {
                crop_imm(layer.get_image().as_ref(), x, y, width, height).to_image()
            };
            layer.map_mask(|plane: &ImageBuffer<Luma<f32>, &[f32]>| {
                ImageBuffer::from_fn(width, height, |i: u32, j: u32| {
                    *plane.get_pixel(x + i, y + j)
                })
            })?;
            layer.set_image(Arc::new(cropped));
        }
        self.map_channels(dims, |plane: &ImageBuffer<Luma<f32>, &[f32]>| {
            ImageBuffer::from_fn(width, height, |i: u32, j: u32| {
                *plane.get_pixel(x + i, y + j)
            })
        })?;
        for group in self.get_mut_groups() {
            group.map_mask(dims, |plane: &ImageBuffer<Luma<f32>, &[f32]>| {
                ImageBuffer::from_fn(width, height, |i: u32, j: u32| {
                    *plane.get_pixel(x + i, y + j)
                })
            })?;
        }
        self.set_selection(None);
        Ok(())
    }

    /// Replaces the selection with a filled rectangle.
    ///
    /// # Arguments
    ///
    /// - `u32` - The rectangle origin x coordinate.
    /// - `u32` - The rectangle origin y coordinate.
    /// - `u32` - The rectangle width.
    /// - `u32` - The rectangle height.
    ///
    /// # Returns
    ///
    /// - `Result<(), String>` - Success or a rectangle error.
    fn rect(&mut self, x: u32, y: u32, width: u32, height: u32) -> Result<(), String> {
        let dims: (u32, u32) = self.dimensions();
        let (x2, y2): (u32, u32) = rect_bounds(x, y, width, height, dims)?;
        let mut selection: Vec<f32> = vec![0.0; dims.0 as usize * dims.1 as usize];
        for py in y..y2 {
            for px in x..x2 {
                selection[py as usize * dims.0 as usize + px as usize] = 1.0;
            }
        }
        self.set_selection(Some(Arc::from(selection)));
        Ok(())
    }

    /// Replaces the selection with a filled ellipse.
    ///
    /// # Arguments
    ///
    /// - `u32` - The ellipse origin x coordinate.
    /// - `u32` - The ellipse origin y coordinate.
    /// - `u32` - The ellipse width.
    /// - `u32` - The ellipse height.
    ///
    /// # Returns
    ///
    /// - `Result<(), String>` - Success or a rectangle error.
    fn ellipse(&mut self, x: u32, y: u32, width: u32, height: u32) -> Result<(), String> {
        let dims: (u32, u32) = self.dimensions();
        let (x2, y2): (u32, u32) = rect_bounds(x, y, width, height, dims)?;
        let mut selection: Vec<f32> = vec![0.0; dims.0 as usize * dims.1 as usize];
        let cx: f32 = (x as f32 + x2 as f32) * 0.5;
        let cy: f32 = (y as f32 + y2 as f32) * 0.5;
        let rx: f32 = ((x2 - x) as f32 * 0.5).max(f32::EPSILON);
        let ry: f32 = ((y2 - y) as f32 * 0.5).max(f32::EPSILON);
        let offsets: [f32; 4] = [0.125, 0.375, 0.625, 0.875];
        for py in y..y2 {
            for px in x..x2 {
                let mut hits: u32 = 0;
                for &oy in &offsets {
                    let dy: f32 = (py as f32 + oy - cy) / ry;
                    let dy2: f32 = dy * dy;
                    for &ox in &offsets {
                        let dx: f32 = (px as f32 + ox - cx) / rx;
                        if dx * dx + dy2 <= 1.0 {
                            hits += 1;
                        }
                    }
                }
                selection[py as usize * dims.0 as usize + px as usize] = hits as f32 / 16.0;
            }
        }
        self.set_selection(Some(Arc::from(selection)));
        Ok(())
    }

    /// Select by absolute color distance in the full-resolution visible composite.
    ///
    /// # Arguments
    ///
    /// - `(u32, u32)` - Zero-based sample coordinate.
    /// - `f32` - Largest linear channel difference fully selected.
    /// - `f32` - Outer falloff width, or zero for a hard edge.
    /// - `ColorScope` - Spatial extent of the sample.
    /// - `SelectionOp` - Combination with the prior selection.
    ///
    /// # Returns
    ///
    /// - `Result<(), String>` - Invalid sample or empty result leaves the document intact.
    fn color_range(
        &mut self,
        (x, y): (u32, u32),
        tolerance: f32,
        edge: f32,
        scope: ColorScope,
        operation: SelectionOp,
    ) -> Result<(), String> {
        let (width, height): (u32, u32) = self.dimensions();
        if x >= width || y >= height {
            return Err(COLOR_SAMPLE.into());
        }
        if !(0.0..=1.0).contains(&tolerance) || !(0.0..=1.0).contains(&edge) {
            return Err(COLOR_PARAMS.into());
        }
        let prior: Option<&[f32]> = self
            .get_selection_ref()
            .filter(|_: &&[f32]| operation != SelectionOp::Replace);
        if operation != SelectionOp::Replace && prior.is_none() {
            return Err(COLOR_PREVIOUS.into());
        }
        let tables: Vec<Option<[Tone; 4]>> =
            self.get_layers().iter().map(Layer::tone_table).collect();
        let tree: Vec<RenderNode> = build_render_tree(self.get_layers(), self.get_groups());
        let seed: usize = y as usize * width as usize + x as usize;
        let sample: [f32; 4] = self.composite_at_cached(seed, width, &tables, &tree);
        if !visible_color(&sample) {
            return Err(COLOR_SAMPLE.into());
        }
        let count: usize = width as usize * height as usize;
        let mut mask: Arc<[f32]> = (0..count).map(|_: usize| 0.0).collect();
        let values: &mut [f32] = Arc::make_mut(&mut mask);
        let [r, g, b, _]: [f64; 4] = sample.map(f64::from);
        values
            .par_iter_mut()
            .enumerate()
            .with_min_len(8192)
            .for_each(|(i, weight): (usize, &mut f32)| {
                let pixel: [f32; 4] = self.composite_at_cached(i, width, &tables, &tree);
                if visible_color(&pixel) {
                    let distance: f64 = (f64::from(pixel[0]) - r)
                        .abs()
                        .max((f64::from(pixel[1]) - g).abs())
                        .max((f64::from(pixel[2]) - b).abs());
                    let excess: f64 = distance - f64::from(tolerance);
                    if excess <= 0.0 {
                        *weight = 1.0;
                    } else if excess < f64::from(edge) {
                        *weight = gradient_weight(excess / f64::from(edge));
                    }
                }
            });
        if scope == ColorScope::Connected {
            retain_connected(values, width as usize, seed);
        }
        if let Some(previous) = prior {
            combine_weights(values, previous, operation);
            if !values.iter().any(|&v: &f32| v > 0.0) {
                return Err(COLOR_EMPTY.into());
            }
        }
        self.set_selection(Some(mask));
        Ok(())
    }

    /// Installs a soft gradient selection and optionally combines prior coverage.
    ///
    /// # Arguments
    ///
    /// - `(u32, u32)` - Inclusive start pixel.
    /// - `(u32, u32)` - Inclusive end pixel.
    /// - `GradientShape` - Linear or circular radial geometry.
    /// - `SelectionOp` - Coverage combination to apply.
    ///
    /// # Returns
    ///
    /// - `Result<(), String>` - Success or a gradient validation error.
    fn gradient_selection(
        &mut self,
        start: (u32, u32),
        end: (u32, u32),
        shape: GradientShape,
        operation: SelectionOp,
    ) -> Result<(), String> {
        let (width, height): (u32, u32) = self.dimensions();
        let previous: Option<Arc<[f32]>> = if operation == SelectionOp::Replace {
            None
        } else {
            self.get_selection_arc()
        };
        let selection: Arc<[f32]> = gradient_selection_coverage(
            width,
            height,
            start,
            end,
            shape,
            operation,
            previous.as_deref(),
        )?;
        self.set_selection(Some(selection));
        Ok(())
    }

    /// Inverts all selection coverage values in place.
    fn invert_selection(&mut self) {
        if let Some(selection) = self.get_mut_selection() {
            Arc::make_mut(selection)
                .iter_mut()
                .for_each(|value: &mut f32| *value = 1.0 - *value);
        }
    }

    /// Applies one exact circular operation to the current selection atomically.
    ///
    /// # Arguments
    ///
    /// - `u32` - Closed Euclidean radius in `1..=32`.
    /// - `SelectionMorphology` - The flat coverage operation to apply.
    ///
    /// # Returns
    ///
    /// - `Result<(), String>` - Success or a selection validation error.
    fn selection_morphology(
        &mut self,
        radius: u32,
        operation: SelectionMorphology,
    ) -> Result<(), String> {
        let (width, height): (u32, u32) = self.dimensions();
        let selection: Vec<f32> =
            morphology_selection(self.get_selection_ref(), width, height, radius, operation)?;
        self.set_selection(Some(Arc::from(selection)));
        Ok(())
    }

    /// Installs owned row-major selection coverage.
    ///
    /// # Arguments
    ///
    /// - `Vec<f32>` - Full-canvas selection coverage.
    /// - `bool` - Whether to multiply prior selection coverage.
    ///
    /// # Returns
    ///
    /// - `Result<(), String>` - Success or a selection error.
    fn coverage(&mut self, mut coverage: Vec<f32>, intersect: bool) -> Result<(), String> {
        let (width, height): (u32, u32) = self.dimensions();
        if coverage.len() != width as usize * height as usize {
            return Err(ERROR_COVERAGE_DIMENSIONS.into());
        }
        if coverage
            .iter()
            .any(|value: &f32| !value.is_finite() || !(0.0..=1.0).contains(value))
        {
            return Err(ERROR_COVERAGE_RANGE.into());
        }
        if intersect {
            let selection: &[f32] = match self.get_selection_ref() {
                Some(selection) => selection,
                None => return Err(ERROR_COVERAGE_SELECTION_MISSING.into()),
            };
            for (value, prior) in coverage.iter_mut().zip(selection) {
                *value *= *prior;
            }
        }
        self.set_selection(Some(Arc::from(coverage)));
        Ok(())
    }

    /// Replaces the selection from the active layer's raw linear luminance.
    ///
    /// # Arguments
    ///
    /// - `f32` - Inclusive lower normalized luminance.
    /// - `f32` - Inclusive upper normalized luminance.
    /// - `f32` - Soft transition width in normalized luminance.
    /// - `bool` - Whether to multiply prior selection coverage.
    ///
    /// # Returns
    ///
    /// - `Result<(), String>` - Success or a missing visible-sample error.
    fn luminosity(
        &mut self,
        low: f32,
        high: f32,
        transition: f32,
        intersect: bool,
    ) -> Result<(), String> {
        if !low.is_finite()
            || !high.is_finite()
            || !transition.is_finite()
            || !(0.0..=1.0).contains(&low)
            || !(0.0..=1.0).contains(&high)
            || low > high
            || !(0.0..=1.0).contains(&transition)
        {
            return Err(ERROR_LUMINOSITY_RANGE.into());
        }
        if intersect && self.get_selection_ref().is_none() {
            return Err(ERROR_SELECTION_MISSING.into());
        }
        let active: usize = self.get_active();
        let image: &Rgba32FImage = self.get_layers()[active].get_image();
        let previous: Option<Arc<[f32]>> = if intersect {
            self.get_selection_arc()
        } else {
            None
        };
        let selection: Vec<f32> =
            luminosity_selection(image, low, high, transition, previous.as_deref())?;
        self.set_selection(Some(Arc::from(selection)));
        Ok(())
    }

    /// Moves the exact selection into an enabled active-layer mask.
    ///
    /// # Returns
    ///
    /// - `Result<(), String>` - Success or a missing-selection error.
    fn reveal_selection(&mut self) -> Result<(), String> {
        let Some(selection) = self.get_selection_arc() else {
            return Err(ERROR_REVEAL_SELECTION.into());
        };
        let active: usize = self.get_active();
        let layer: &mut Layer = &mut self.get_mut_layers()[active];
        layer.mask = Some(selection);
        layer.mask_enabled = true;
        self.set_selection(None);
        Ok(())
    }

    /// Read one stored layer channel without rendering the document.
    ///
    /// # Arguments
    ///
    /// - `SelectionSource` - Original pixel alpha or the saved mask.
    /// - `SelectionOp` - Replace or combine with the prior coverage.
    ///
    /// # Returns
    ///
    /// - `Result<(), String>` - Missing inputs and empty combinations are rejected.
    fn layer_selection(&mut self, source: SelectionSource, op: SelectionOp) -> Result<(), String> {
        let prior: Option<&[f32]> = if op == SelectionOp::Replace {
            None
        } else {
            Some(self.get_selection_ref().ok_or(LAYER_PRIOR)?)
        };
        let layer: &Layer = &self.get_layers()[self.get_active()];
        let mut weights: Arc<[f32]> = match source {
            SelectionSource::Alpha => layer
                .source_image()
                .pixels()
                .map(|pixel: &Rgba<f32>| pixel[3])
                .collect(),
            SelectionSource::Mask => layer.mask.clone().ok_or(MASK_MISSING)?,
        };
        if let Some(previous) = prior {
            let values: &mut [f32] = Arc::make_mut(&mut weights);
            combine_weights(values, previous, op);
            if !values.iter().any(|&v: &f32| v > 0.0) {
                return Err(LAYER_EMPTY.into());
            }
        }
        self.set_selection(Some(weights));
        Ok(())
    }

    /// Applies a Gaussian feather to the current selection.
    ///
    /// # Arguments
    ///
    /// - `f32` - The nonnegative feather radius in pixels.
    ///
    /// # Returns
    ///
    /// - `Result<(), String>` - Success or a radius error.
    fn feather(&mut self, radius: f32) -> Result<(), String> {
        if !radius.is_finite() || !(0.0..=MAX_FEATHER_RADIUS).contains(&radius) {
            return Err(ERROR_FEATHER_RADIUS.into());
        }
        if radius == 0.0 {
            return Ok(());
        }
        let Some(selection) = self.get_selection_ref() else {
            return Ok(());
        };
        let dims: (u32, u32) = self.dimensions();
        let source: Vec<f32> = selection.to_vec();
        let mut output: Vec<f32> = vec![0.0; source.len()];
        let sigma: f32 = (radius * 0.5).max(f32::EPSILON);
        let extent: i32 = (sigma * 3.0).ceil() as i32;
        let mut weights: Vec<f32> = Vec::with_capacity(extent as usize * 2 + 1);
        for offset in -extent..=extent {
            let x: f32 = offset as f32;
            weights.push((-0.5 * x * x / (sigma * sigma)).exp());
        }
        let mut intermediate: Vec<f32> = vec![0.0; source.len()];
        blur_pass(&source, &mut intermediate, dims, &weights, extent, false);
        blur_pass(&intermediate, &mut output, dims, &weights, extent, true);
        self.set_selection(Some(Arc::from(output)));
        Ok(())
    }

    /// Selects pixels matching the active image's top-left sample.
    ///
    /// # Arguments
    ///
    /// - `f32` - The per-channel tolerance in `0..=1`.
    /// - `bool` - Whether to restrict selection to contiguous matches.
    ///
    /// # Returns
    ///
    /// - `Result<(), String>` - Success or a tolerance error.
    fn wand(&mut self, tolerance: f32, contiguous: bool) -> Result<(), String> {
        if !tolerance.is_finite() || !(0.0..=1.0).contains(&tolerance) {
            return Err("wand tolerance must be in 0..=1".into());
        }
        let dims: (u32, u32) = self.dimensions();
        let active: usize = self.get_active();
        let image: &Rgba32FImage = self.get_layers()[active].get_image();
        let target: [f32; 4] = image.get_pixel(0, 0).0;
        let matches: Vec<bool> = image
            .pixels()
            .map(|pixel: &Rgba<f32>| {
                pixel
                    .0
                    .iter()
                    .zip(target)
                    .all(|(a, b): (&f32, f32)| (a - b).abs() <= tolerance)
            })
            .collect();
        let mut selected: Vec<bool> = vec![false; matches.len()];
        if contiguous {
            let mut stack: Vec<usize> = vec![0];
            while let Some(index) = stack.pop() {
                if selected[index] || !matches[index] {
                    continue;
                }
                selected[index] = true;
                let x: usize = index % dims.0 as usize;
                let y: usize = index / dims.0 as usize;
                if x > 0 {
                    stack.push(index - 1);
                }
                if x + 1 < dims.0 as usize {
                    stack.push(index + 1);
                }
                if y > 0 {
                    stack.push(index - dims.0 as usize);
                }
                if y + 1 < dims.1 as usize {
                    stack.push(index + dims.0 as usize);
                }
            }
        } else {
            selected = matches;
        }
        self.set_selection(Some(Arc::from(
            selected
                .into_iter()
                .map(|value: bool| if value { 1.0 } else { 0.0 })
                .collect::<Vec<f32>>(),
        )));
        Ok(())
    }

    /// Applies an alpha mask edit to the active layer.
    ///
    /// # Arguments
    ///
    /// - `Edit` - The mask, clear-mask, or invert-mask edit.
    ///
    /// # Returns
    ///
    /// - `Result<(), String>` - Success or a missing-selection error.
    fn mask(&mut self, edit: Edit) -> Result<(), String> {
        self.ensure_pixels_unlocked()?;
        let active: usize = self.get_active();
        if self.get_layers()[active].get_lock_alpha() {
            return Err(ERROR_PIXELS_LOCKED.into());
        }
        let selection: Option<Arc<[f32]>> = self.get_selection_arc();
        let image: &mut Rgba32FImage = Arc::make_mut(self.get_mut_layers()[active].get_mut_image());
        match edit {
            Edit::Mask => {
                let Some(selection) = selection else {
                    return Err("mask requires a selection".into());
                };
                for (pixel, mask) in image.pixels_mut().zip(selection.iter()) {
                    pixel.0[3] *= 1.0 - mask;
                }
            }
            Edit::ClearMask => {
                for pixel in image.pixels_mut() {
                    pixel.0[3] = 1.0;
                }
            }
            Edit::InvertMask => {
                for pixel in image.pixels_mut() {
                    pixel.0[3] = 1.0 - pixel.0[3];
                }
            }
            _ => unreachable!(),
        }
        Ok(())
    }

    /// Translates the active layer without wrapping edge pixels.
    ///
    /// # Arguments
    ///
    /// - `i32` - The horizontal displacement.
    /// - `i32` - The vertical displacement.
    /// - `u64` - Owning document identifier for sharded cache lookups.
    ///
    /// # Returns
    ///
    /// - `Result<(), String>` - Success.
    fn translate(&mut self, dx: i32, dy: i32, doc_id: u64) -> Result<(), String> {
        self.ensure_pixels_unlocked()?;
        let dims: (u32, u32) = self.dimensions();
        let active: usize = self.get_active();
        let move_mat: [[f64; 3]; 3] = [
            [1.0, 0.0, f64::from(dx)],
            [0.0, 1.0, f64::from(dy)],
            [0.0, 0.0, 1.0],
        ];
        let output: Rgba32FImage =
            if let Some(smart) = self.get_mut_layers()[active].smart_object.as_mut() {
                let combined: [[f64; 3]; 3] = mat3_mul(move_mat, smart.get_transform());
                smart.set_transform(combined);
                smart.render_to_canvas_for_doc(doc_id, dims)?
            } else {
                let source: &Rgba32FImage = self.get_layers()[active].get_image();
                let mut shifted: Rgba32FImage = Rgba32FImage::new(dims.0, dims.1);
                for y in 0..dims.1 {
                    for x in 0..dims.0 {
                        let sx: i64 = i64::from(x) - i64::from(dx);
                        let sy: i64 = i64::from(y) - i64::from(dy);
                        if sx >= 0 && sy >= 0 && sx < i64::from(dims.0) && sy < i64::from(dims.1) {
                            shifted.put_pixel(x, y, *source.get_pixel(sx as u32, sy as u32));
                        }
                    }
                }
                shifted
            };
        if self.get_layers()[active].get_mask_linked() {
            self.get_mut_layers()[active].map_mask(|plane: &ImageBuffer<Luma<f32>, &[f32]>| {
                ImageBuffer::from_fn(dims.0, dims.1, |x: u32, y: u32| {
                    let sx: i64 = i64::from(x) - i64::from(dx);
                    let sy: i64 = i64::from(y) - i64::from(dy);
                    if (0..i64::from(dims.0)).contains(&sx) && (0..i64::from(dims.1)).contains(&sy)
                    {
                        *plane.get_pixel(sx as u32, sy as u32)
                    } else {
                        Luma([1.0])
                    }
                })
            })?;
        }
        self.get_mut_layers()[active].set_image(Arc::new(output));
        let pos: (i32, i32) = self.get_layers()[active].get_position();
        self.get_mut_layers()[active]
            .set_position((pos.0.saturating_add(dx), pos.1.saturating_add(dy)));
        Ok(())
    }
}

/// Keep visibility edits and source pixel edits in separate planes.
impl State {
    /// Creates or modifies the selected layer's visibility plane.
    ///
    /// # Arguments
    ///
    /// - `Edit` - Visibility operation.
    ///
    /// # Returns
    ///
    /// - `Result<(), String>` - Reject operations that require a missing mask.
    fn layer_mask(&mut self, edit: Edit) -> Result<(), String> {
        let active: usize = self.get_active();
        let selection: Option<Arc<[f32]>> = self.get_selection_arc();
        let layer: &mut Layer = &mut self.get_mut_layers()[active];
        if matches!(edit, Edit::LayerMask) {
            let count: usize = layer.image.as_raw().len() / 4;
            layer.mask = Some(match selection {
                Some(values) => values
                    .par_iter()
                    .map(|v: &f32| 1.0 - v)
                    .collect::<Vec<f32>>()
                    .into(),
                None => vec![1.0; count].into(),
            });
            layer.mask_enabled = true;
            return Ok(());
        }
        let dims: (u32, u32) = layer.get_image().dimensions();
        let feather: f32 = layer.get_mask_feather();
        let density: f32 = layer.get_mask_density();
        let Some(mask) = layer.mask.as_mut() else {
            return Err(MASK_MISSING.into());
        };
        match edit {
            Edit::ToggleMask => layer.mask_enabled = !layer.mask_enabled,
            Edit::ReverseMask => Arc::make_mut(mask)
                .par_iter_mut()
                .for_each(|value: &mut f32| *value = 1.0 - *value),
            Edit::ApplyMask | Edit::RemoveMask => {
                if matches!(edit, Edit::ApplyMask) {
                    let mut eff: Vec<f32> = if feather > 0.0 {
                        fast_blur_plane(mask, dims, feather)
                    } else {
                        mask.to_vec()
                    };
                    if density != 1.0 {
                        eff.par_iter_mut()
                            .for_each(|v: &mut f32| *v = apply_mask_density(*v, density));
                    }
                    let pixels: &mut [f32] = Arc::make_mut(&mut layer.image).as_mut();
                    pixels
                        .par_chunks_exact_mut(4)
                        .zip(eff.par_iter())
                        .for_each(|(p, m): (&mut [f32], &f32)| p[3] *= m);
                }
                layer.mask = None;
                layer.mask_enabled = true;
                layer.mask_density = 1.0;
                layer.mask_feather = 0.0;
                layer.mask_linked = true;
            }
            _ => unreachable!(),
        }
        Ok(())
    }
}

/// Spatial coupling of source and mask, including bypassed masks.
impl Layer {
    /// Resample coverage from a borrowed view using the image's transform.
    ///
    /// # Arguments
    ///
    /// - `F` - Function taking the old plane to its new geometry.
    ///
    /// # Returns
    ///
    /// - `Result<(), String>` - Whether the source plane has valid dimensions.
    pub(crate) fn map_mask<F>(&mut self, op: F) -> Result<(), String>
    where
        F: FnOnce(&ImageBuffer<Luma<f32>, &[f32]>) -> ImageBuffer<Luma<f32>, Vec<f32>>,
    {
        if let Some(values) = self.mask() {
            let (w, h): (u32, u32) = self.get_image().dimensions();
            let plane: ImageBuffer<Luma<f32>, &[f32]> =
                ImageBuffer::from_raw(w, h, values).ok_or(MASK_INVALID)?;
            self.set_mask(Some(op(&plane).into_raw().into()));
        }
        Ok(())
    }
}

/// Interpolate linear samples without clipping the sensor's extra headroom.
impl Tone {
    /// Apply the master and then the channel curves in linear light.
    ///
    /// # Arguments
    ///
    /// - `Option<&[Self; 4]>` - Prepared layer curves or identity.
    /// - `&[f32]` - One straight RGB or RGBA sample.
    ///
    /// # Returns
    ///
    /// - `[f32; 3]` - The graded RGB sample without clipping HDR values.
    pub(crate) fn rgb(curves: Option<&[Self; 4]>, pixel: &[f32]) -> [f32; 3] {
        let mut rgb: [f32; 3] = [pixel[0], pixel[1], pixel[2]];
        if let Some(tone) = curves {
            for channel in 0..3 {
                rgb[channel] = tone[channel + 1].map(tone[0].map(rgb[channel]));
            }
        }
        rgb
    }

    /// Prepare a five-point monotone piecewise cubic.
    ///
    /// # Arguments
    ///
    /// - `[f32; 5]` - Output controls.
    ///
    /// # Returns
    ///
    /// - `Self` - Coefficients shared by a whole layer.
    fn new(y: [f32; 5]) -> Self {
        let mut slopes: [f32; 5] = [0.0; 5];
        slopes[0] = y[1] - y[0];
        slopes[4] = y[4] - y[3];
        for i in 1..4 {
            let a: f32 = y[i] - y[i - 1];
            let b: f32 = y[i + 1] - y[i];
            if a * b > 0.0 {
                slopes[i] = 2.0 * a * b / (a + b);
            }
        }
        Self {
            y,
            slopes,
            identity: y == IDENTITY_CURVES[0],
        }
    }

    /// Map one linear sample with unit-slope tails beyond the control domain.
    ///
    /// # Arguments
    ///
    /// - `f32` - Linear input.
    ///
    /// # Returns
    ///
    /// - `f32` - Interpolated value.
    fn map(&self, input: f32) -> f32 {
        if self.get_identity() {
            return input;
        }
        if input <= 0.0 {
            return input + self.get_y()[0];
        }
        if input >= 1.0 {
            let white: f32 = self.get_y()[4];
            if input == 1.0 {
                return white;
            }
            return (f64::from(input) - 1.0 + f64::from(white)) as f32;
        }
        let u: f32 = input * 4.0;
        let i: usize = u as usize;
        let t: f32 = u - i as f32;
        let a: f32 = self.get_y()[i];
        let b: f32 = self.get_y()[i + 1];
        let delta: f32 = b - a;
        let left: f32 = self.get_slopes()[i];
        let right: f32 = self.get_slopes()[i + 1];
        let value: f32 = a + t
            * (left + t * (3.0 * delta - 2.0 * left - right + t * (left + right - 2.0 * delta)));
        value.clamp(a.min(b), a.max(b))
    }
}

/// Shared evaluation for the curve editor and the image compositor.
impl Layer {
    /// Prepare curves once per layer, skipping an identity mapping entirely.
    ///
    /// # Returns
    ///
    /// - `Option<[Tone; 4]>` - Master and RGB transfer functions for the compositor.
    pub(crate) fn tone_table(&self) -> Option<[Tone; 4]> {
        let curves: [[f32; 5]; 4] = self.get_curves();
        (curves != IDENTITY_CURVES).then(|| curves.map(Tone::new))
    }

    /// Samples the same smooth transfer function shown in the inspector.
    ///
    /// # Arguments
    ///
    /// - `[f32; 5]` - Control values at 0, 25, 50, 75 and 100 percent.
    /// - `f32` - Linear input level.
    ///
    /// # Returns
    ///
    /// - `f32` - Output level including unclamped linear tails.
    pub fn curve_value(points: [f32; 5], input: f32) -> f32 {
        Tone::new(points).map(input)
    }
}
