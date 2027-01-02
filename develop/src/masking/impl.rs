use super::*;

/// Default brush dab centered in the frame.
impl Default for BrushDab {
    /// Construct a centered soft brush dab.
    ///
    /// # Returns
    ///
    /// - `Self` - Default brush dab.
    fn default() -> Self {
        Self {
            x: 0.5,
            y: 0.5,
            radius: 0.1,
            hardness: 0.5,
            flow: 1.0,
        }
    }
}

/// Default centered radial gradient mask.
impl Default for LocalMask {
    /// Construct a centered feathered radial gradient mask.
    ///
    /// # Returns
    ///
    /// - `Self` - Default radial mask.
    fn default() -> Self {
        Self::RadialGradient {
            center_x: 0.5,
            center_y: 0.5,
            radius_x: 0.35,
            radius_y: 0.35,
            rotation_deg: 0.0,
            feather: 0.5,
            invert: false,
            opacity: 1.0,
        }
    }
}

/// Default active neutral local adjustment layer.
impl Default for LocalAdjustment {
    /// Construct an enabled local adjustment with neutral deltas.
    ///
    /// # Returns
    ///
    /// - `Self` - Neutral enabled local adjustment.
    fn default() -> Self {
        Self {
            mask: LocalMask::default(),
            adjustments: Adjustments::default(),
            color_grade: ColorGrade::default(),
            enabled: true,
        }
    }
}

/// Helper and evaluation methods on [`LocalMask`].
impl LocalMask {
    /// Evaluate this mask into a full-resolution row-major `[0, 1]` weight buffer.
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - Reference linear RGBA32F image.
    ///
    /// # Returns
    ///
    /// - `Vec<f32>` - Full-resolution weights in `[0, 1]`.
    pub fn evaluate(&self, image: &Rgba32FImage) -> Vec<f32> {
        evaluate_mask(image, self)
    }

    /// Return a copy of this mask with updated inversion flag.
    ///
    /// # Arguments
    ///
    /// - `bool` - Target inversion flag.
    ///
    /// # Returns
    ///
    /// - `Self` - Updated mask copy.
    pub fn with_invert(&self, value: bool) -> Self {
        let mut next: Self = self.clone();
        match &mut next {
            Self::RadialGradient { invert, .. }
            | Self::LinearGradient { invert, .. }
            | Self::BrushMask { invert, .. }
            | Self::LuminanceRange { invert, .. }
            | Self::ColorRange { invert, .. } => {
                *invert = value;
            }
        }
        next
    }

    /// Return a copy of this mask with updated feather softness in `0..=1`.
    ///
    /// # Arguments
    ///
    /// - `f32` - Feather softness in `0..=1`.
    ///
    /// # Returns
    ///
    /// - `Self` - Updated mask copy.
    pub fn with_feather(&self, value: f32) -> Self {
        let mut next: Self = self.clone();
        let clamped: f32 = clamp01(value);
        match &mut next {
            Self::RadialGradient { feather, .. }
            | Self::LinearGradient { feather, .. }
            | Self::BrushMask { feather, .. }
            | Self::LuminanceRange { feather, .. }
            | Self::ColorRange { feather, .. } => {
                *feather = clamped;
            }
        }
        next
    }

    /// Return a copy of this mask with updated opacity in `0..=1`.
    ///
    /// # Arguments
    ///
    /// - `f32` - Opacity multiplier in `0..=1`.
    ///
    /// # Returns
    ///
    /// - `Self` - Updated mask copy.
    pub fn with_opacity(&self, value: f32) -> Self {
        let mut next: Self = self.clone();
        let clamped: f32 = clamp01(value);
        match &mut next {
            Self::RadialGradient { opacity, .. }
            | Self::LinearGradient { opacity, .. }
            | Self::BrushMask { opacity, .. }
            | Self::LuminanceRange { opacity, .. }
            | Self::ColorRange { opacity, .. } => {
                *opacity = clamped;
            }
        }
        next
    }
}

/// Non-destructive local masking stack extensions on [`Develop`].
impl Develop {
    /// Apply an ordered stack of non-destructive local adjustment layers in parallel.
    ///
    /// Zero-weight pixels and transparent pixels remain strictly bit-identical to the source.
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - Linear RGBA32F source image.
    /// - `&[LocalAdjustment]` - Ordered slice of local masked adjustment layers.
    ///
    /// # Returns
    ///
    /// - `Rgba32FImage` - Composite linear RGBA32F image preserving alpha.
    pub fn apply_local_adjustments(
        image: &Rgba32FImage,
        layers: &[LocalAdjustment],
    ) -> Rgba32FImage {
        let mut current: Rgba32FImage = image.clone();
        if current.width() == 0 || current.height() == 0 {
            return current;
        }
        sanitize_image_rgb_nonfinite(&mut current);
        if layers.is_empty() {
            return current;
        }
        let default_adj: Adjustments = Adjustments::default();
        let default_grade: ColorGrade = ColorGrade::default();
        for layer in layers {
            if !layer.get_enabled() {
                continue;
            }
            let adj: Adjustments = layer.get_adjustments();
            let grade: ColorGrade = layer.get_color_grade();
            let has_adj: bool = adj != default_adj;
            let has_grade: bool = grade != default_grade;
            if !has_adj && !has_grade {
                continue;
            }
            let weights: Vec<f32> = evaluate_mask(&current, layer.get_mask());
            if !weights.par_iter().any(|&w: &f32| w > 0.0) {
                continue;
            }
            let mut edited: Rgba32FImage = if has_adj {
                Self::develop(&current, &adj)
            } else {
                current.clone()
            };
            if has_grade {
                edited = Self::color_grade(&edited, &grade);
            }
            let edited_raw: &[f32] = edited.as_raw();
            current
                .as_mut()
                .par_chunks_exact_mut(4)
                .enumerate()
                .for_each(|(i, dst): (usize, &mut [f32])| {
                    let w: f32 = weights[i];
                    if w <= 0.0 || dst[3] <= 0.0 {
                        return;
                    }
                    let base: usize = i * 4;
                    let e0: f32 = sanitize_finite(edited_raw[base]);
                    let e1: f32 = sanitize_finite(edited_raw[base + 1]);
                    let e2: f32 = sanitize_finite(edited_raw[base + 2]);
                    if w >= 1.0 {
                        dst[0] = e0;
                        dst[1] = e1;
                        dst[2] = e2;
                    } else {
                        let inv_w: f32 = 1.0 - w;
                        dst[0] = sanitize_finite(dst[0] * inv_w + e0 * w);
                        dst[1] = sanitize_finite(dst[1] * inv_w + e1 * w);
                        dst[2] = sanitize_finite(dst[2] * inv_w + e2 * w);
                    }
                });
        }
        current
    }
}
