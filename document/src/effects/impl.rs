use super::*;

/// Inherent validation implementation of [`LayerAdjustment`].
impl LayerAdjustment {
    /// Validate that every numeric parameter in this adjustment is finite and within bounds.
    ///
    /// # Returns
    ///
    /// - `Result<(), String>` - `Ok(())` when valid or a validation error.
    pub fn validate(&self) -> Result<(), String> {
        let valid: bool = match *self {
            Self::Exposure {
                exposure,
                offset,
                gamma,
            } => {
                exposure.is_finite()
                    && (-10.0..=10.0).contains(&exposure)
                    && offset.is_finite()
                    && (-1.0..=1.0).contains(&offset)
                    && gamma.is_finite()
                    && (0.1..=10.0).contains(&gamma)
            }
            Self::BrightnessContrast {
                brightness,
                contrast,
            } => {
                brightness.is_finite()
                    && (-1.0..=1.0).contains(&brightness)
                    && contrast.is_finite()
                    && (-1.0..=1.0).contains(&contrast)
            }
            Self::Levels {
                black,
                gamma,
                white,
                out_black,
                out_white,
            } => {
                black.is_finite()
                    && white.is_finite()
                    && gamma.is_finite()
                    && out_black.is_finite()
                    && out_white.is_finite()
                    && (0.0..1.0).contains(&black)
                    && (black..=1.0).contains(&white)
                    && white > black
                    && (0.1..=10.0).contains(&gamma)
                    && (0.0..=1.0).contains(&out_black)
                    && (0.0..=1.0).contains(&out_white)
            }
            Self::Hsl {
                hue,
                saturation,
                lightness,
            } => {
                hue.is_finite()
                    && (-180.0..=180.0).contains(&hue)
                    && saturation.is_finite()
                    && (-1.0..=1.0).contains(&saturation)
                    && lightness.is_finite()
                    && (-1.0..=1.0).contains(&lightness)
            }
            Self::ColorBalance {
                shadows,
                midtones,
                highlights,
            } => [shadows, midtones, highlights]
                .iter()
                .all(|zone: &[f32; 3]| {
                    zone.iter()
                        .all(|v: &f32| v.is_finite() && (-1.0..=1.0).contains(v))
                }),
            Self::BlackAndWhite { weights } => weights
                .iter()
                .all(|w: &f32| w.is_finite() && (-2.0..=3.0).contains(w)),
            Self::GradientMap { low, mid, high } => [low, mid, high]
                .iter()
                .all(|rgb: &[f32; 3]| rgb.iter().all(|v: &f32| v.is_finite())),
            Self::Invert => true,
            Self::Threshold { level } => level.is_finite() && (0.0..=1.0).contains(&level),
            Self::Posterize { levels } => levels >= 2,
            Self::Vibrance {
                vibrance,
                saturation,
            } => {
                vibrance.is_finite()
                    && (-1.0..=1.0).contains(&vibrance)
                    && saturation.is_finite()
                    && (-1.0..=1.0).contains(&saturation)
            }
        };
        if !valid {
            return Err(ERROR_ADJUSTMENT_INVALID.to_owned());
        }
        Ok(())
    }
}

/// Inherent validation implementation of [`LayerStyle`].
impl LayerStyle {
    /// Builds a [`LayerStyle`] configured with a drop shadow effect.
    ///
    /// # Arguments
    /// - `i32` - Horizontal shadow offset in pixels.
    /// - `i32` - Vertical shadow offset in pixels.
    /// - `u32` - Blur radius in pixels (`0..=128`).
    /// - `[f32; 4]` - Linear RGBA shadow color.
    ///
    /// # Returns
    /// `Self` - Layer style containing the drop shadow.
    pub fn with_drop_shadow(
        offset_x: i32,
        offset_y: i32,
        blur_radius: u32,
        color: [f32; 4],
    ) -> Self {
        Self {
            drop_shadow: Some(DropShadowStyle {
                offset_x,
                offset_y,
                blur_radius,
                color,
            }),
            outer_glow: None,
            stroke: None,
        }
    }

    /// Builds a [`LayerStyle`] configured with an outer glow effect.
    ///
    /// # Arguments
    /// - `u32` - Blur radius in pixels (`1..=128`).
    /// - `f32` - Spread intensity (`0..=4`).
    /// - `[f32; 4]` - Linear RGBA glow color.
    ///
    /// # Returns
    /// `Self` - Layer style containing the outer glow.
    pub fn with_outer_glow(blur_radius: u32, spread: f32, color: [f32; 4]) -> Self {
        Self {
            drop_shadow: None,
            outer_glow: Some(GlowStyle {
                blur_radius,
                spread,
                color,
            }),
            stroke: None,
        }
    }

    /// Builds a [`LayerStyle`] configured with an outer silhouette stroke.
    ///
    /// # Arguments
    /// - `u32` - Stroke radius in pixels (`1..=64`).
    /// - `[f32; 4]` - Linear RGBA stroke color.
    ///
    /// # Returns
    /// `Self` - Layer style containing the stroke.
    pub fn with_stroke(width: u32, color: [f32; 4]) -> Self {
        Self {
            drop_shadow: None,
            outer_glow: None,
            stroke: Some(StrokeStyle { width, color }),
        }
    }

    /// Validate that every optional effect in this layer style has valid bounds and finite colors.
    ///
    /// # Returns
    ///
    /// - `Result<(), String>` - `Ok(())` when valid or a validation error.
    pub fn validate(&self) -> Result<(), String> {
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
        Ok(())
    }

    /// Check whether this style enables at least one visual effect.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when drop shadow, outer glow, or stroke is active.
    pub fn is_active(&self) -> bool {
        self.get_drop_shadow().is_some()
            || self.get_outer_glow().is_some()
            || self.get_stroke().is_some()
    }
}
