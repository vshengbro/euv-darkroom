use super::*;

/// Builders and validation helpers for [`GradientFillOptions`].
impl GradientFillOptions {
    /// Sets the stop color interpolation space (`Linear` or `Oklab`).
    ///
    /// # Arguments
    ///
    /// - `GradientInterpolation` - Target interpolation color space.
    ///
    /// # Returns
    ///
    /// - `Self` - Updated gradient options.
    pub fn with_interpolation(mut self, interpolation: GradientInterpolation) -> Self {
        self.set_interpolation(interpolation);
        self
    }

    /// Enables or disables triangular-PDF dithering on gradient samples.
    ///
    /// # Arguments
    ///
    /// - `bool` - Whether dithering is enabled.
    ///
    /// # Returns
    ///
    /// - `Self` - Updated gradient options.
    pub fn with_dither(mut self, dither: bool) -> Self {
        self.set_dither(dither);
        self
    }

    /// Validates gradient endpoints, opacity, and color stops.
    ///
    /// # Returns
    ///
    /// - `Result<(), String>` - `Ok(())` when all options are valid.
    pub fn validate(&self) -> Result<(), String> {
        let start: (f32, f32) = self.get_start();
        let end: (f32, f32) = self.get_end();
        let dx: f64 = f64::from(end.0) - f64::from(start.0);
        let dy: f64 = f64::from(end.1) - f64::from(start.1);
        let len_sq: f64 = dx * dx + dy * dy;
        let opacity: f32 = self.get_opacity();
        let stops: &Vec<(f32, [f32; 4])> = self.get_stops();
        if !start.0.is_finite()
            || !start.1.is_finite()
            || !end.0.is_finite()
            || !end.1.is_finite()
            || !len_sq.is_finite()
            || len_sq <= 1.0e-6
            || !opacity.is_finite()
            || !(0.0..=1.0).contains(&opacity)
            || stops.len() < 2
        {
            return Err(ERROR_GRADIENT_FILL.to_owned());
        }
        for &(pos, color) in stops {
            if !pos.is_finite() || !(0.0..=1.0).contains(&pos) {
                return Err(ERROR_GRADIENT_FILL.to_owned());
            }
            validate_color(color)?;
        }
        Ok(())
    }
}
