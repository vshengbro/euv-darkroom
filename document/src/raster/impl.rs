use super::*;

/// Temporary working copies for interactive previews.
impl Document {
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
                    reduce_filtered_layer(source, raw, &result, self.selection())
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
        for (index, layer) in self.layers().iter().enumerate() {
            if index == self.active() {
                active = layers.len();
            } else if !layer.get_visible() || layer.get_opacity() == 0.0 {
                continue;
            }
            layers.push(layer.clone());
        }
        let source: (u32, u32) = self.active_image().dimensions();
        let side: u32 = source.0.max(source.1);
        let budget: u32 = (PROXY_PIXELS / layers.len() as u32).isqrt();
        let edge: u32 = max_side.min(budget);
        let mut selection: Option<Arc<[f32]>> = self.get_state().get_selection_arc();
        if edge < side {
            let [width, height]: [u32; 2] = [source.0, source.1].map(|size: u32| -> u32 {
                ((u64::from(size) * u64::from(edge) + u64::from(side / 2)) / u64::from(side)).max(1)
                    as u32
            });
            let target: (u32, u32) = (width, height);
            for (index, layer) in layers.iter_mut().enumerate() {
                let curves: Option<[Tone; 4]> = if raw_active && index == active {
                    None
                } else {
                    layer.tone_table()
                };
                let image: Rgba32FImage =
                    reduce_layer(layer, target, |_: usize, _: usize, raw: &[f32]| {
                        Tone::rgb(curves.as_ref(), raw)
                    });
                *layer = Layer {
                    image: Arc::new(image),
                    mask: None,
                    mask_enabled: true,
                    curves: IDENTITY_CURVES,
                    ..layer.clone()
                };
            }
            if let Some(values) = selection.as_ref() {
                let mut reduced: Vec<f32> = vec![0.0; target.0 as usize * target.1 as usize];
                reduced
                    .par_iter_mut()
                    .enumerate()
                    .with_min_len(4096)
                    .for_each(|(index, value): (usize, &mut f32)| {
                        let mut sum: f64 = 0.0;
                        visit_footprint(index, source, target, |i: usize, area: f64| {
                            sum += f64::from(values[i]) * area;
                        });
                        *value = (sum / (f64::from(source.0) * f64::from(source.1))) as f32;
                    });
                selection = Some(reduced.into());
            }
        }
        Ok(State {
            layers,
            active,
            selection,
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
            cursor: 0,
        };
        Self {
            state,
            history: Arc::new(history),
        }
    }
}
