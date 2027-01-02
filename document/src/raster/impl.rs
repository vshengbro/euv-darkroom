use super::*;

/// Temporary working copies for interactive previews.
impl Document {
    /// Display stored weights as opaque grayscale without color transfer or compositing.
    ///
    /// # Arguments
    ///
    /// - `CoverageChannel` - Selected scalar field, independent of layer visibility.
    /// - `u32` - Maximum nonzero edge; small images are not enlarged.
    ///
    /// # Returns
    ///
    /// - `Result<Option<RgbaImage>, String>` - Display pixels, `None` for a missing
    ///   channel, or an error for an invalid size.
    pub fn coverage_preview(
        &self,
        channel: CoverageChannel,
        max_side: u32,
    ) -> Result<Option<RgbaImage>, String> {
        if max_side == 0 {
            return Err(PROXY_SIZE.into());
        }
        let image: &Rgba32FImage = self.active_image();
        let (weights, stride): (Option<&[f32]>, usize) = match channel {
            CoverageChannel::Selection => (self.selection(), 1),
            CoverageChannel::Mask => (self.layers()[self.active()].mask(), 1),
            CoverageChannel::Alpha => (Some(&image.as_raw()[3..]), 4),
        };
        let Some(values) = weights else {
            return Ok(None);
        };
        let source: (u32, u32) = image.dimensions();
        let target: (u32, u32) = proxy_dimensions(source, max_side);
        let mut proof: RgbaImage = RgbaImage::new(target.0, target.1);
        paint_coverage(
            &mut proof,
            source,
            values,
            stride,
            |rgba: &mut [u8], weight: f64| {
                let gray: u8 = (weight * 255.0).round() as u8;
                rgba.copy_from_slice(&[gray, gray, gray, 255]);
            },
        );
        Ok(Some(proof))
    }

    /// Dim the unselected part of a display preview using area-averaged weights.
    /// This leaves its alpha unchanged and does nothing without a selection.
    ///
    /// # Arguments
    ///
    /// - `&mut RgbaImage` - Disposable sRGB preview spanning the full image.
    pub fn shade_selection(&self, preview: &mut RgbaImage) {
        if preview.width() == 0 || preview.height() == 0 {
            return;
        }
        if let Some(values) = self.selection() {
            paint_coverage(
                preview,
                self.active_image().dimensions(),
                values,
                1,
                |rgba: &mut [u8], weight: f64| {
                    let fade: f32 = (0.52 + weight * 0.48) as f32;
                    for value in &mut rgba[..3] {
                        *value = (f32::from(*value) * fade) as u8;
                    }
                },
            );
        }
    }

    /// Build a history-free working copy for a display-only filter preview.
    ///
    /// Inactive hidden layers are omitted. The active layer is always retained.
    /// Reduction evaluates curves before area averaging, folds enabled masks
    /// into coverage and resets both on the reduced copy. Unreduced layers
    /// still share their unmodified pixels, curves and masks with the source. Never
    /// save this disposable copy in place of the full document.
    ///
    /// # Arguments
    ///
    /// - `u32` - Nonzero maximum side, further limited by the retained layer count.
    ///
    /// # Returns
    ///
    /// - `Result<Self, String>` - Proportional proxy with reduced selection, or invalid size.
    pub fn preview_proxy(&self, max_side: u32) -> Result<Self, String> {
        Ok(Self::preview_document(self.preview_state(max_side, false)?))
    }

    /// Run an alpha-preserving display filter on a bounded, ungraded active layer.
    /// Full-size previews use the ordinary edit. When a reduced layer has curves
    /// or a selection, its local filter response is projected onto source samples
    /// before the selection and curves. Spatial adjustments remain estimates.
    ///
    /// # Arguments
    ///
    /// - `u32` - Nonzero maximum edge for the filter buffer.
    /// - `F` - A linear-light filter preserving dimensions and coverage.
    ///
    /// # Returns
    ///
    /// - `Result<Self, String>` - Disposable display copy or a filter error.
    pub fn preview_filtered<F>(&self, max_side: u32, filter: F) -> Result<Self, String>
    where
        F: FnOnce(&Rgba32FImage) -> Result<Rgba32FImage, String>,
    {
        let mut state: State = self.preview_state(max_side, true)?;
        let index: usize = state.get_active();
        let raw: &Rgba32FImage = state.get_layers()[index].get_image();
        let result: Rgba32FImage = filter(raw)?;
        let source: &Layer = &self.layers()[self.active()];
        if self.active_image().dimensions() == raw.dimensions() {
            state.filter(result)?;
        } else {
            if result.dimensions() != raw.dimensions() {
                return Err(ERROR_FILTER_DIMENSIONS.into());
            }
            validate_image(&result)?;
            let adjusted: Rgba32FImage =
                if source.curves() == IDENTITY_CURVES && self.selection().is_none() {
                    result
                } else {
                    reduce_filtered_layer(source, raw, &result, self.selection(), self.doc_id())
                };
            state.get_mut_layers()[index].set_image(Arc::new(adjusted));
        }
        Ok(Self::preview_document(state))
    }

    /// Assemble only visible layers and the active layer within the preview budget.
    ///
    /// # Arguments
    ///
    /// - `u32` - Maximum side in pixels.
    /// - `bool` - Leave the active layer ungraded for a subsequent filter.
    ///
    /// # Returns
    ///
    /// - `Result<State, String>` - Temporary state or a size error.
    fn preview_state(&self, max_side: u32, raw_active: bool) -> Result<State, String> {
        if max_side == 0 {
            return Err(PROXY_SIZE.into());
        }
        let mut layers: Vec<Layer> = Vec::new();
        let mut active: usize = 0;
        let all_layers: &[Layer] = self.layers();
        for (index, layer) in all_layers.iter().enumerate() {
            let prev_hidden: bool = index > 0 && !all_layers[index - 1].get_visible();
            let next_clipped_visible: bool = index + 1 < all_layers.len()
                && all_layers[index + 1].get_clipped()
                && all_layers[index + 1].get_visible();
            if index == self.active() {
                active = layers.len();
            } else if !layer.get_visible() || (layer.get_opacity() == 0.0 && !next_clipped_visible)
            {
                continue;
            }
            let mut retained: Layer = layer.clone();
            if prev_hidden && retained.get_clipped() {
                retained.set_clipped(false);
            }
            layers.push(retained);
        }
        let source: (u32, u32) = self.active_image().dimensions();
        let side: u32 = source.0.max(source.1);
        let budget: u32 = (PROXY_PIXELS / layers.len() as u32).isqrt();
        let edge: u32 = max_side.min(budget);
        let mut selection: Option<Arc<[f32]>> = self.get_state().get_selection_arc();
        let mut groups: Vec<LayerGroup> = self.get_state().get_groups().clone();
        if edge < side {
            let target: (u32, u32) = proxy_dimensions(source, edge);
            for (index, layer) in layers.iter_mut().enumerate() {
                let curves: Option<[Tone; 4]> = if raw_active && index == active {
                    None
                } else {
                    layer.tone_table()
                };
                let image: Rgba32FImage = reduce_layer(
                    layer,
                    target,
                    self.doc_id(),
                    |_: usize, _: usize, raw: &[f32]| Tone::rgb(curves.as_ref(), raw),
                );
                *layer = Layer {
                    image: Arc::new(image),
                    mask: None,
                    mask_enabled: true,
                    mask_density: 1.0,
                    mask_feather: 0.0,
                    vector_mask: None,
                    curves: IDENTITY_CURVES,
                    ..layer.clone()
                };
            }
            for group in &mut groups {
                if let Some(values) = group.mask() {
                    let mut reduced: Vec<f32> = vec![0.0; target.0 as usize * target.1 as usize];
                    reduced
                        .par_iter_mut()
                        .enumerate()
                        .with_min_len(4096)
                        .for_each(|(index, value): (usize, &mut f32)| {
                            *value = coverage_mean(values, 1, index, source, target) as f32;
                        });
                    group.set_mask(Some(reduced.into()));
                }
            }
            if let Some(values) = selection.as_ref() {
                let mut reduced: Vec<f32> = vec![0.0; target.0 as usize * target.1 as usize];
                reduced
                    .par_iter_mut()
                    .enumerate()
                    .with_min_len(4096)
                    .for_each(|(index, value): (usize, &mut f32)| {
                        *value = coverage_mean(values, 1, index, source, target) as f32;
                    });
                selection = Some(reduced.into());
            }
        }
        Ok(State {
            layers,
            active,
            selection,
            channels: BTreeMap::new(),
            groups,
            guides: Vec::new(),
            grid: GridConfig::default(),
            artboards: Vec::new(),
            slices: Vec::new(),
            layer_comps: Vec::new(),
        })
    }

    /// Start a disposable history without retaining prior proxy buffers.
    ///
    /// # Arguments
    ///
    /// - `State` - Completed preview state.
    ///
    /// # Returns
    ///
    /// - `Self` - Standalone temporary document.
    fn preview_document(state: State) -> Self {
        let state: Arc<State> = Arc::new(state);
        let history: History = History {
            states: vec![Arc::clone(&state)],
            labels: vec![HISTORY_INITIAL.to_owned()],
            cursor: 0,
        };
        Self {
            cache_owner: allocate_doc_cache_owner(),
            state,
            history: Arc::new(history),
        }
    }
}
