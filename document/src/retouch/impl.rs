use super::*;

/// Validation helpers for [`StampStrokeConfig`].
impl StampStrokeConfig {
    /// Validates source bounds, radius, hardness, opacity, and dab spacing against canvas `dims`.
    ///
    /// # Arguments
    ///
    /// - `(u32, u32)` - Document `(width, height)`.
    ///
    /// # Returns
    ///
    /// - `Result<(), String>` - `Ok(())` when configuration is valid.
    pub fn validate(&self, dims: (u32, u32)) -> Result<(), String> {
        let src: (f32, f32) = self.get_source();
        let radius: f32 = self.get_radius();
        let hardness: f32 = self.get_hardness();
        let opacity: f32 = self.get_opacity();
        let spacing: f32 = self.get_spacing();
        if !src.0.is_finite()
            || !src.1.is_finite()
            || src.0 < 0.0
            || src.1 < 0.0
            || src.0 >= dims.0 as f32
            || src.1 >= dims.1 as f32
        {
            return Err(ERROR_HEAL_BOUNDS.to_owned());
        }
        if !radius.is_finite() || radius <= 0.0 || radius > MAX_RETOUCH_RADIUS {
            return Err(ERROR_RETOUCH_RADIUS.to_owned());
        }
        if !hardness.is_finite()
            || !(0.0..=1.0).contains(&hardness)
            || !opacity.is_finite()
            || opacity <= 0.0
            || opacity > 1.0
            || !spacing.is_finite()
            || !(MIN_STAMP_SPACING..=MAX_STAMP_SPACING).contains(&spacing)
        {
            return Err(ERROR_RETOUCH_UNIT.to_owned());
        }
        Ok(())
    }
}
