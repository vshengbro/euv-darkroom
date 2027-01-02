use super::*;

/// Inherent validation for [`SmartFilterKind`].
impl SmartFilterKind {
    /// Validates all parameters of this Smart Filter variant.
    ///
    /// # Returns
    ///
    /// - `Result<(), String>` - `Ok(())` when valid or a validation error.
    pub fn validate(&self) -> Result<(), String> {
        let valid: bool = match self {
            Self::GaussianBlur { radius } => {
                radius.is_finite() && (0.0..=MAX_SMART_BLUR_RADIUS).contains(radius)
            }
            Self::UnsharpMask {
                amount,
                radius,
                threshold,
            } => {
                amount.is_finite()
                    && (0.0..=MAX_SMART_USM_AMOUNT).contains(amount)
                    && radius.is_finite()
                    && (0.1..=MAX_SMART_BLUR_RADIUS).contains(radius)
                    && threshold.is_finite()
                    && (0.0..=1.0).contains(threshold)
            }
            Self::HighPass { radius } => {
                radius.is_finite() && (0.1..=MAX_SMART_BLUR_RADIUS).contains(radius)
            }
            Self::MotionBlur {
                angle_deg,
                distance,
            } => {
                angle_deg.is_finite()
                    && (-360.0..=360.0).contains(angle_deg)
                    && distance.is_finite()
                    && (0.0..=MAX_SMART_MOTION_DIST).contains(distance)
            }
            Self::RadialBlur {
                center,
                amount,
                zoom: _,
            } => {
                center.0.is_finite()
                    && center.1.is_finite()
                    && (-1.0..=2.0).contains(&center.0)
                    && (-1.0..=2.0).contains(&center.1)
                    && amount.is_finite()
                    && (0.0..=MAX_SMART_RADIAL_AMOUNT).contains(amount)
            }
            Self::AddNoise { amount, .. } => {
                amount.is_finite() && (0.0..=MAX_SMART_NOISE_AMOUNT).contains(amount)
            }
            Self::Median { radius } => (1..=MAX_SMART_MEDIAN_RADIUS).contains(radius),
            Self::Emboss {
                angle_deg,
                height,
                amount,
            } => {
                angle_deg.is_finite()
                    && (-360.0..=360.0).contains(angle_deg)
                    && (1..=MAX_SMART_EMBOSS_HEIGHT).contains(height)
                    && amount.is_finite()
                    && (0.0..=10.0).contains(amount)
            }
            Self::DisplacementMap {
                scale_x,
                scale_y,
                wrap: _,
                map_width,
                map_height,
                map_rg,
            } => {
                let pixels: u64 = u64::from(*map_width).saturating_mul(u64::from(*map_height));
                let scales_ok: bool = scale_x.is_finite()
                    && (-MAX_DISPLACEMENT_SCALE..=MAX_DISPLACEMENT_SCALE).contains(scale_x)
                    && scale_y.is_finite()
                    && (-MAX_DISPLACEMENT_SCALE..=MAX_DISPLACEMENT_SCALE).contains(scale_y);
                let dims_ok: bool = *map_width > 0
                    && *map_height > 0
                    && pixels <= MAX_DISPLACEMENT_PIXELS
                    && map_rg.len() as u64 == pixels;
                let samples_ok: bool = dims_ok
                    && map_rg.iter().all(|v: &[f32; 2]| {
                        v[0].is_finite()
                            && v[1].is_finite()
                            && (0.0..=1.0).contains(&v[0])
                            && (0.0..=1.0).contains(&v[1])
                    });
                scales_ok && samples_ok
            }
            Self::LensBlur {
                radius,
                blades,
                rotation_deg,
                specular_brightness,
                specular_threshold,
            } => {
                let rad_ok: bool =
                    radius.is_finite() && (0.0..=MAX_SMART_LENS_BLUR_RADIUS).contains(radius);
                let blades_ok: bool =
                    *blades == 0 || (3..=MAX_SMART_LENS_BLUR_BLADES).contains(blades);
                let rot_ok: bool =
                    rotation_deg.is_finite() && (-360.0..=360.0).contains(rotation_deg);
                let spec_b_ok: bool =
                    specular_brightness.is_finite() && (0.0..=1.0).contains(specular_brightness);
                let spec_t_ok: bool = specular_threshold.is_finite()
                    && (0.0..=MAX_SMART_SPECULAR_THRESHOLD).contains(specular_threshold);
                rad_ok && blades_ok && rot_ok && spec_b_ok && spec_t_ok
            }
            Self::Minimum { radius } | Self::Maximum { radius } => {
                *radius <= MAX_SMART_MORPH_RADIUS
            }
        };
        if !valid {
            return Err(ERROR_SMART_FILTER_INVALID.to_owned());
        }
        Ok(())
    }
}

/// Inherent constructors and validation for [`SmartFilter`].
impl SmartFilter {
    /// Creates an enabled normal-blend full-opacity Smart Filter from a filter kind.
    ///
    /// # Arguments
    ///
    /// - `SmartFilterKind` - Filter operation and parameters.
    ///
    /// # Returns
    ///
    /// - `Self` - Enabled Smart Filter entry.
    pub fn enabled(kind: SmartFilterKind) -> Self {
        Self::new(kind, Blend::Normal, 1.0, true)
    }

    /// Validates filter kind, blend mode, and opacity range.
    ///
    /// # Returns
    ///
    /// - `Result<(), String>` - `Ok(())` when valid or a validation error.
    pub fn validate(&self) -> Result<(), String> {
        self.get_kind().validate()?;
        let opacity: f32 = self.get_opacity();
        if self.get_blend() == Blend::PassThrough
            || !opacity.is_finite()
            || !(0.0..=1.0).contains(&opacity)
        {
            return Err(ERROR_SMART_FILTER_INVALID.to_owned());
        }
        Ok(())
    }
}

/// Inherent accessors, validation, and rendering for [`SmartObject`].
impl SmartObject {
    /// Creates an identity-transform Smart Object backed by immutable source pixels.
    ///
    /// # Arguments
    ///
    /// - `Arc<Rgba32FImage>` - Immutable source image.
    ///
    /// # Returns
    ///
    /// - `Self` - Smart Object with identity transform and empty filter stack.
    pub fn new_identity(source: Arc<Rgba32FImage>) -> Self {
        Self {
            source,
            transform: SMART_IDENTITY_MATRIX,
            resample_filter: ResampleFilter::Bicubic,
            filters: Vec::new(),
        }
    }

    /// Returns a reference to the immutable original source image.
    ///
    /// # Returns
    ///
    /// - `&Rgba32FImage` - Embedded source pixels.
    pub fn source_image(&self) -> &Rgba32FImage {
        self.get_source().as_ref()
    }

    /// Returns the shared `Arc` backing the immutable source image.
    ///
    /// # Returns
    ///
    /// - `&Arc<Rgba32FImage>` - Reference-counted source image handle.
    pub(crate) fn source_arc(&self) -> &Arc<Rgba32FImage> {
        self.get_source()
    }

    /// Returns the ordered slice of Smart Filters attached to this Smart Object.
    ///
    /// # Returns
    ///
    /// - `&[SmartFilter]` - Re-editable Smart Filter stack.
    pub fn get_filters(&self) -> &[SmartFilter] {
        &self.filters
    }

    /// Validates transform matrix finiteness and every Smart Filter entry.
    ///
    /// # Returns
    ///
    /// - `Result<(), String>` - `Ok(())` when valid or a validation error.
    pub fn validate(&self) -> Result<(), String> {
        let mat: [[f64; 3]; 3] = self.get_transform();
        if !mat
            .iter()
            .all(|row: &[f64; 3]| row.iter().all(|v: &f64| v.is_finite()))
        {
            return Err(ERROR_SMART_TRANSFORM_INVALID.to_owned());
        }
        let filters: &[SmartFilter] = self.get_filters();
        if filters.len() > MAX_SMART_FILTERS {
            return Err(ERROR_SMART_FILTER_LIMIT.to_owned());
        }
        for filter in filters {
            filter.validate()?;
        }
        Ok(())
    }

    /// Evaluates the Smart Object from its immutable source through `transform` and all enabled filters.
    ///
    /// # Arguments
    ///
    /// - `(u32, u32)` - Target canvas `(width, height)`.
    ///
    /// # Returns
    ///
    /// - `Result<Rgba32FImage, String>` - Rendered canvas-sized image or transform error.
    pub fn render_to_canvas(&self, dims: (u32, u32)) -> Result<Rgba32FImage, String> {
        self.render_to_canvas_for_doc(SHARED_ANON_DOC_ID, dims)
    }

    /// Evaluates the Smart Object using the sharded render cache partition for `doc_id`.
    ///
    /// # Arguments
    ///
    /// - `u64` - Owning document identifier.
    /// - `(u32, u32)` - Target canvas `(width, height)`.
    ///
    /// # Returns
    ///
    /// - `Result<Rgba32FImage, String>` - Rendered canvas-sized image or transform error.
    pub(crate) fn render_to_canvas_for_doc(
        &self,
        doc_id: u64,
        dims: (u32, u32),
    ) -> Result<Rgba32FImage, String> {
        cached_smart_raster(doc_id, self, dims)
    }
}
