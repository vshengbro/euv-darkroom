use super::*;

/// Default global lighting angle and altitude matching Photoshop defaults.
impl Default for GlobalLight {
    /// Returns the default global light (`120` deg azimuth, `30` deg altitude).
    ///
    /// # Returns
    ///
    /// - `Self` - Default lighting direction.
    fn default() -> Self {
        Self {
            angle_deg: DEFAULT_LIGHT_ANGLE,
            altitude_deg: DEFAULT_LIGHT_ALTITUDE,
        }
    }
}

/// Default inner shadow parameters (`4px` offset, `4px` blur, black multiply).
impl Default for InnerShadowStyle {
    /// Returns sensible Photoshop-like inner shadow defaults.
    ///
    /// # Returns
    ///
    /// - `Self` - Default inner shadow configuration.
    fn default() -> Self {
        Self {
            offset_x: 4,
            offset_y: 4,
            blur_radius: 4,
            choke: 0.0,
            color: [0.0, 0.0, 0.0, 0.75],
            blend: Blend::Multiply,
            use_global_light: false,
            distance: 4.0,
        }
    }
}

/// Inherent constructors for [`InnerShadowStyle`].
impl InnerShadowStyle {
    /// Builds an inner shadow with explicit offset, blur radius, and RGBA color.
    ///
    /// # Arguments
    ///
    /// - `i32` - Horizontal offset in pixels.
    /// - `i32` - Vertical offset in pixels.
    /// - `u32` - Blur radius in pixels (`0..=128`).
    /// - `[f32; 4]` - Linear RGBA shadow color.
    ///
    /// # Returns
    ///
    /// - `Self` - Configured inner shadow using `Blend::Multiply`.
    pub fn with_offset(offset_x: i32, offset_y: i32, blur_radius: u32, color: [f32; 4]) -> Self {
        Self {
            offset_x,
            offset_y,
            blur_radius,
            color,
            ..Self::default()
        }
    }
}

/// Default bevel and emboss parameters (inner bevel linked to global light).
impl Default for BevelEmbossStyle {
    /// Returns sensible Photoshop-like inner bevel defaults.
    ///
    /// # Returns
    ///
    /// - `Self` - Default bevel and emboss configuration.
    fn default() -> Self {
        Self {
            depth: 2.0,
            size: 4,
            soften: 0,
            angle_deg: DEFAULT_LIGHT_ANGLE,
            altitude_deg: DEFAULT_LIGHT_ALTITUDE,
            use_global_light: true,
            highlight_color: [1.0, 1.0, 1.0, 0.75],
            shadow_color: [0.0, 0.0, 0.0, 0.75],
            highlight_blend: Blend::Screen,
            shadow_blend: Blend::Multiply,
            inner: true,
        }
    }
}

/// Inherent constructors for [`BevelEmbossStyle`].
impl BevelEmbossStyle {
    /// Builds a global-light-linked inner bevel with explicit depth, size, highlight, and shadow colors.
    ///
    /// # Arguments
    ///
    /// - `f32` - Relief depth (`0..=10`).
    /// - `u32` - Bevel width in pixels (`1..=128`).
    /// - `[f32; 4]` - Highlight linear RGBA color.
    /// - `[f32; 4]` - Shadow linear RGBA color.
    ///
    /// # Returns
    ///
    /// - `Self` - Configured inner bevel style.
    pub fn inner_bevel(
        depth: f32,
        size: u32,
        highlight_color: [f32; 4],
        shadow_color: [f32; 4],
    ) -> Self {
        Self {
            depth,
            size,
            highlight_color,
            shadow_color,
            ..Self::default()
        }
    }
}

/// Inherent validation, parsing, and classification implementation of [`LayerAdjustment`].
impl LayerAdjustment {
    /// Parse an Adobe `.cube` 1D or 3D LUT document into a [`LayerAdjustment::ColorLookup`].
    ///
    /// # Arguments
    ///
    /// - `&str` - Raw UTF-8 `.cube` file text.
    ///
    /// # Returns
    ///
    /// - `Result<Self, String>` - Validated color lookup adjustment or parse error.
    pub fn from_cube_str(text: &str) -> Result<Self, String> {
        parse_cube_lut(text)
    }

    /// Check whether this adjustment is a procedural fill layer that generates pixels over transparent canvas.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` for SolidColorFill, GradientFillLayer, and PatternFillLayer.
    pub fn is_fill_layer(&self) -> bool {
        matches!(
            self,
            Self::SolidColorFill { .. }
                | Self::GradientFillLayer { .. }
                | Self::PatternFillLayer { .. }
        )
    }

    /// Validate that every numeric parameter in this adjustment is finite and within bounds.
    ///
    /// # Returns
    ///
    /// - `Result<(), String>` - `Ok(())` when valid or a validation error.
    pub fn validate(&self) -> Result<(), String> {
        let valid: bool = match self {
            Self::Exposure {
                exposure,
                offset,
                gamma,
            } => {
                exposure.is_finite()
                    && (-10.0..=10.0).contains(exposure)
                    && offset.is_finite()
                    && (-1.0..=1.0).contains(offset)
                    && gamma.is_finite()
                    && (0.1..=10.0).contains(gamma)
            }
            Self::BrightnessContrast {
                brightness,
                contrast,
            } => {
                brightness.is_finite()
                    && (-1.0..=1.0).contains(brightness)
                    && contrast.is_finite()
                    && (-1.0..=1.0).contains(contrast)
            }
            Self::Levels {
                black,
                gamma,
                white,
                out_black,
                out_white,
            } => validate_levels_params([*black, *gamma, *white, *out_black, *out_white]),
            Self::LevelsChannels {
                master,
                red,
                green,
                blue,
            } => [*master, *red, *green, *blue]
                .iter()
                .all(|params: &[f32; 5]| validate_levels_params(*params)),
            Self::Hsl {
                hue,
                saturation,
                lightness,
            } => {
                hue.is_finite()
                    && (-180.0..=180.0).contains(hue)
                    && saturation.is_finite()
                    && (-1.0..=1.0).contains(saturation)
                    && lightness.is_finite()
                    && (-1.0..=1.0).contains(lightness)
            }
            Self::HslChannels {
                master,
                bands,
                colorize: _,
            } => {
                let valid_band: fn(&[f32; 3]) -> bool = |b: &[f32; 3]| {
                    b[0].is_finite()
                        && (-180.0..=180.0).contains(&b[0])
                        && b[1].is_finite()
                        && (-1.0..=1.0).contains(&b[1])
                        && b[2].is_finite()
                        && (-1.0..=1.0).contains(&b[2])
                };
                valid_band(master) && bands.iter().all(valid_band)
            }
            Self::ColorBalance {
                shadows,
                midtones,
                highlights,
            }
            | Self::ColorBalanceEx {
                shadows,
                midtones,
                highlights,
                preserve_luminosity: _,
            } => [*shadows, *midtones, *highlights]
                .iter()
                .all(|zone: &[f32; 3]| {
                    zone.iter()
                        .all(|v: &f32| v.is_finite() && (-1.0..=1.0).contains(v))
                }),
            Self::BlackAndWhite { weights } => weights
                .iter()
                .all(|w: &f32| w.is_finite() && (-2.0..=3.0).contains(w)),
            Self::GradientMap { low, mid, high } => [*low, *mid, *high]
                .iter()
                .all(|rgb: &[f32; 3]| rgb.iter().all(|v: &f32| v.is_finite())),
            Self::GradientMapStops { stops } => {
                stops.len() >= 2
                    && stops.iter().all(|(pos, rgb): &(f32, [f32; 3])| {
                        pos.is_finite()
                            && (0.0..=1.0).contains(pos)
                            && rgb.iter().all(|v: &f32| v.is_finite())
                    })
            }
            Self::Invert => true,
            Self::Threshold { level } => level.is_finite() && (0.0..=1.0).contains(level),
            Self::Posterize { levels } => *levels >= 2,
            Self::Vibrance {
                vibrance,
                saturation,
            } => {
                vibrance.is_finite()
                    && (-1.0..=1.0).contains(vibrance)
                    && saturation.is_finite()
                    && (-1.0..=1.0).contains(saturation)
            }
            Self::Curves {
                master,
                red,
                green,
                blue,
            } => [master, red, green, blue]
                .iter()
                .all(|knots: &&Vec<(f32, f32)>| validate_curve_knots(knots)),
            Self::ChannelMixer {
                red,
                green,
                blue,
                monochrome: _,
            } => [*red, *green, *blue].iter().all(|row: &[f32; 4]| {
                row.iter()
                    .all(|v: &f32| v.is_finite() && (-2.0..=2.0).contains(v))
            }),
            Self::SelectiveColor {
                method_absolute: _,
                adjustments,
            } => adjustments.iter().all(|band: &[f32; 4]| {
                band.iter()
                    .all(|v: &f32| v.is_finite() && (-1.0..=1.0).contains(v))
            }),
            Self::PhotoFilter {
                color,
                density,
                preserve_luminosity: _,
            } => {
                color
                    .iter()
                    .all(|v: &f32| v.is_finite() && (0.0..=1.0).contains(v))
                    && density.is_finite()
                    && (0.0..=1.0).contains(density)
            }
            Self::ColorLookup {
                title: _,
                size,
                is_3d,
                domain_min,
                domain_max,
                data,
            } => {
                let expected: Option<usize> = if *is_3d {
                    if *size < 2 || *size > MAX_LUT_3D_SIZE {
                        None
                    } else {
                        let s: usize = *size as usize;
                        s.checked_mul(s).and_then(|sq: usize| sq.checked_mul(s))
                    }
                } else if *size < 2 || *size > MAX_LUT_1D_SIZE {
                    None
                } else {
                    Some(*size as usize)
                };
                let domain_ok: bool = (0..3).all(|c: usize| {
                    domain_min[c].is_finite()
                        && domain_max[c].is_finite()
                        && domain_max[c] > domain_min[c]
                });
                domain_ok
                    && expected == Some(data.len())
                    && data
                        .iter()
                        .all(|rgb: &[f32; 3]| rgb.iter().all(|v: &f32| v.is_finite()))
            }
            Self::SolidColorFill { color } => validate_color(*color).is_ok(),
            Self::GradientFillLayer {
                start,
                end,
                shape: _,
                stops,
            } => validate_gradient_spec(*start, *end, stops),
            Self::PatternFillLayer {
                width,
                height,
                pixels,
                scale,
                offset,
            } => validate_pattern_spec(*width, *height, pixels, *scale, *offset),
        };
        if !valid {
            return Err(ERROR_ADJUSTMENT_INVALID.to_owned());
        }
        Ok(())
    }
}

/// Inherent builders and validation implementation of [`LayerStyle`].
impl LayerStyle {
    /// Builds a [`LayerStyle`] configured with a drop shadow effect.
    ///
    /// # Arguments
    ///
    /// - `i32` - Horizontal shadow offset in pixels.
    /// - `i32` - Vertical shadow offset in pixels.
    /// - `u32` - Blur radius in pixels (`0..=128`).
    /// - `[f32; 4]` - Linear RGBA shadow color.
    ///
    /// # Returns
    ///
    /// - `Self` - Layer style containing the drop shadow.
    pub fn with_drop_shadow(
        offset_x: i32,
        offset_y: i32,
        blur_radius: u32,
        color: [f32; 4],
    ) -> Self {
        let mut style: Self = Self::default();
        style.set_drop_shadow(Some(DropShadowStyle {
            offset_x,
            offset_y,
            blur_radius,
            color,
        }));
        style
    }

    /// Builds a [`LayerStyle`] configured with an outer glow effect.
    ///
    /// # Arguments
    ///
    /// - `u32` - Blur radius in pixels (`1..=128`).
    /// - `f32` - Spread intensity (`0..=4`).
    /// - `[f32; 4]` - Linear RGBA glow color.
    ///
    /// # Returns
    ///
    /// - `Self` - Layer style containing the outer glow.
    pub fn with_outer_glow(blur_radius: u32, spread: f32, color: [f32; 4]) -> Self {
        let mut style: Self = Self::default();
        style.set_outer_glow(Some(GlowStyle {
            blur_radius,
            spread,
            color,
        }));
        style
    }

    /// Builds a [`LayerStyle`] configured with an outer silhouette stroke.
    ///
    /// # Arguments
    ///
    /// - `u32` - Stroke radius in pixels (`1..=64`).
    /// - `[f32; 4]` - Linear RGBA stroke color.
    ///
    /// # Returns
    ///
    /// - `Self` - Layer style containing the stroke.
    pub fn with_stroke(width: u32, color: [f32; 4]) -> Self {
        Self::with_stroke_position(width, StrokePosition::Outside, color)
    }

    /// Builds a [`LayerStyle`] configured with a silhouette stroke at an explicit contour position.
    ///
    /// # Arguments
    ///
    /// - `u32` - Stroke thickness in pixels (`1..=64`).
    /// - `StrokePosition` - Contour placement (`Inside`, `Center`, or `Outside`).
    /// - `[f32; 4]` - Linear RGBA stroke color.
    ///
    /// # Returns
    ///
    /// - `Self` - Layer style containing the positioned stroke.
    pub fn with_stroke_position(width: u32, position: StrokePosition, color: [f32; 4]) -> Self {
        let mut style: Self = Self::default();
        style.set_stroke(Some(StrokeStyle {
            width,
            color,
            position,
        }));
        style
    }

    /// Returns the optional gradient overlay by reference.
    ///
    /// # Returns
    ///
    /// - `Option<&GradientOverlayStyle>` - Borrowed gradient overlay configuration.
    pub fn get_gradient_overlay(&self) -> Option<&GradientOverlayStyle> {
        self.gradient_overlay.as_ref()
    }

    /// Returns the optional pattern overlay by reference.
    ///
    /// # Returns
    ///
    /// - `Option<&PatternOverlayStyle>` - Borrowed pattern overlay configuration.
    pub fn get_pattern_overlay(&self) -> Option<&PatternOverlayStyle> {
        self.pattern_overlay.as_ref()
    }

    /// Validate that every optional effect in this layer style has valid bounds and finite colors.
    ///
    /// # Returns
    ///
    /// - `Result<(), String>` - `Ok(())` when valid or a validation error.
    pub fn validate(&self) -> Result<(), String> {
        let gl: GlobalLight = self.get_global_light();
        if !gl.get_angle_deg().is_finite()
            || !(-360.0..=360.0).contains(&gl.get_angle_deg())
            || !gl.get_altitude_deg().is_finite()
            || !(0.0..=90.0).contains(&gl.get_altitude_deg())
        {
            return Err(ERROR_STYLE_INVALID.to_owned());
        }
        if let Some(shadow) = self.get_drop_shadow() {
            if shadow.get_blur_radius() > MAX_STYLE_BLUR {
                return Err(ERROR_STYLE_INVALID.to_owned());
            }
            validate_color(shadow.get_color())?;
        }
        if let Some(glow) = self.get_outer_glow() {
            let spread: f32 = glow.get_spread();
            if glow.get_blur_radius() == 0
                || glow.get_blur_radius() > MAX_STYLE_BLUR
                || !spread.is_finite()
                || !(0.0..=4.0).contains(&spread)
            {
                return Err(ERROR_STYLE_INVALID.to_owned());
            }
            validate_color(glow.get_color())?;
        }
        if let Some(stroke) = self.get_stroke() {
            if stroke.get_width() == 0 || stroke.get_width() > MAX_STYLE_STROKE {
                return Err(ERROR_STYLE_INVALID.to_owned());
            }
            validate_color(stroke.get_color())?;
        }
        if let Some(inner) = self.get_inner_shadow() {
            if inner.get_blur_radius() > MAX_STYLE_BLUR
                || !inner.get_choke().is_finite()
                || !(0.0..=1.0).contains(&inner.get_choke())
                || !inner.get_distance().is_finite()
                || !(0.0..=512.0).contains(&inner.get_distance())
            {
                return Err(ERROR_STYLE_INVALID.to_owned());
            }
            validate_color(inner.get_color())?;
        }
        if let Some(glow) = self.get_inner_glow() {
            if glow.get_blur_radius() == 0
                || glow.get_blur_radius() > MAX_STYLE_BLUR
                || !glow.get_choke().is_finite()
                || !(0.0..=1.0).contains(&glow.get_choke())
            {
                return Err(ERROR_STYLE_INVALID.to_owned());
            }
            validate_color(glow.get_color())?;
        }
        if let Some(bevel) = self.get_bevel_emboss() {
            if !bevel.get_depth().is_finite()
                || !(0.0..=10.0).contains(&bevel.get_depth())
                || bevel.get_size() == 0
                || bevel.get_size() > MAX_STYLE_BLUR
                || bevel.get_soften() > MAX_STYLE_STROKE
                || !bevel.get_angle_deg().is_finite()
                || !(-360.0..=360.0).contains(&bevel.get_angle_deg())
                || !bevel.get_altitude_deg().is_finite()
                || !(0.0..=90.0).contains(&bevel.get_altitude_deg())
            {
                return Err(ERROR_STYLE_INVALID.to_owned());
            }
            validate_color(bevel.get_highlight_color())?;
            validate_color(bevel.get_shadow_color())?;
        }
        if let Some(satin) = self.get_satin() {
            if satin.get_blur_radius() > MAX_STYLE_BLUR {
                return Err(ERROR_STYLE_INVALID.to_owned());
            }
            validate_color(satin.get_color())?;
        }
        if let Some(color_ov) = self.get_color_overlay() {
            validate_color(color_ov.get_color())?;
        }
        if let Some(grad_ov) = self.get_gradient_overlay() {
            let op: f32 = grad_ov.get_opacity();
            if !op.is_finite()
                || !(0.0..=1.0).contains(&op)
                || !validate_gradient_spec(
                    grad_ov.get_start(),
                    grad_ov.get_end(),
                    grad_ov.get_stops(),
                )
            {
                return Err(ERROR_STYLE_INVALID.to_owned());
            }
        }
        if let Some(pat_ov) = self.get_pattern_overlay() {
            let op: f32 = pat_ov.get_opacity();
            if !op.is_finite()
                || !(0.0..=1.0).contains(&op)
                || !validate_pattern_spec(
                    pat_ov.get_width(),
                    pat_ov.get_height(),
                    pat_ov.get_pixels(),
                    pat_ov.get_scale(),
                    pat_ov.get_offset(),
                )
            {
                return Err(ERROR_STYLE_INVALID.to_owned());
            }
        }
        Ok(())
    }

    /// Check whether this style enables at least one visual effect.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when any behind or interior style effect is active.
    pub fn is_active(&self) -> bool {
        self.has_behind_effects() || self.has_interior_effects()
    }

    /// Check whether this style renders effects behind the layer pixels.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when drop shadow, outer glow, or outside stroke is active.
    pub(crate) fn has_behind_effects(&self) -> bool {
        self.get_drop_shadow().is_some()
            || self.get_outer_glow().is_some()
            || self
                .get_stroke()
                .is_some_and(|st: StrokeStyle| st.get_position() == StrokePosition::Outside)
    }

    /// Check whether this style renders effects inside or over the layer pixels.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when any overlay, inner shadow/glow, bevel, satin, or inside/center stroke is active.
    pub(crate) fn has_interior_effects(&self) -> bool {
        self.get_inner_shadow().is_some()
            || self.get_inner_glow().is_some()
            || self.get_bevel_emboss().is_some()
            || self.get_satin().is_some()
            || self.get_color_overlay().is_some()
            || self.get_gradient_overlay().is_some()
            || self.get_pattern_overlay().is_some()
            || self
                .get_stroke()
                .is_some_and(|st: StrokeStyle| st.get_position() != StrokePosition::Outside)
    }

    /// Compute the maximum spatial halo radius needed around a dirty rect for accurate tiled rendering.
    ///
    /// # Returns
    ///
    /// - `u32` - Padding in pixels required around a dirty region.
    pub(crate) fn max_halo_radius(&self) -> u32 {
        let mut pad: u32 = 0;
        if let Some(sh) = self.get_drop_shadow() {
            let off: u32 = sh
                .get_offset_x()
                .unsigned_abs()
                .max(sh.get_offset_y().unsigned_abs());
            pad = pad.max(sh.get_blur_radius().saturating_mul(2).saturating_add(off));
        }
        if let Some(gl) = self.get_outer_glow() {
            pad = pad.max(gl.get_blur_radius().saturating_mul(2));
        }
        if let Some(st) = self.get_stroke() {
            pad = pad.max(st.get_width().saturating_add(2));
        }
        if let Some(sh) = self.get_inner_shadow() {
            let off: u32 = if sh.get_use_global_light() {
                sh.get_distance().ceil() as u32
            } else {
                sh.get_offset_x()
                    .unsigned_abs()
                    .max(sh.get_offset_y().unsigned_abs())
            };
            pad = pad.max(sh.get_blur_radius().saturating_mul(2).saturating_add(off));
        }
        if let Some(gl) = self.get_inner_glow() {
            pad = pad.max(gl.get_blur_radius().saturating_mul(2));
        }
        if let Some(bv) = self.get_bevel_emboss() {
            let total: u32 = bv
                .get_size()
                .saturating_add(bv.get_soften())
                .saturating_mul(2)
                .saturating_add(2);
            pad = pad.max(total);
        }
        if let Some(sat) = self.get_satin() {
            let off: u32 = sat
                .get_offset_x()
                .unsigned_abs()
                .max(sat.get_offset_y().unsigned_abs());
            pad = pad.max(sat.get_blur_radius().saturating_mul(2).saturating_add(off));
        }
        pad
    }
}
