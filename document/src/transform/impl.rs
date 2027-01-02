use super::*;

/// Validation helpers for [`LiquifyStroke`].
impl LiquifyStroke {
    /// Validates stroke vertices, radius, density, and pressure ranges.
    ///
    /// # Returns
    ///
    /// - `Result<(), String>` - `Ok(())` when all fields are finite and in bounds.
    pub fn validate(&self) -> Result<(), String> {
        let radius: f32 = self.get_radius();
        let density: f32 = self.get_density();
        let pressure: f32 = self.get_pressure();
        let points: &Vec<(f32, f32)> = self.get_points();
        let bad_radius: bool = !radius.is_finite() || radius <= 0.0 || radius > MAX_RETOUCH_RADIUS;
        let bad_density: bool = !density.is_finite() || !(0.0..=1.0).contains(&density);
        let bad_pressure: bool = !pressure.is_finite() || !(0.0..=1.0).contains(&pressure);
        let bad_points: bool = points.is_empty()
            || points.len() > MAX_STROKE_POINTS
            || points
                .iter()
                .any(|p: &(f32, f32)| !p.0.is_finite() || !p.1.is_finite());
        let bad_geom: bool = bad_radius || bad_density;
        let bad_input: bool = bad_pressure || bad_points;
        if bad_geom || bad_input {
            return Err(ERROR_LIQUIFY_PARAM.to_owned());
        }
        Ok(())
    }
}
