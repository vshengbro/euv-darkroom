use super::*;

/// Default commercial brush preset (round, 12px radius, 80% hardness, 25% spacing).
impl Default for BrushPreset {
    /// Returns a round 12px brush preset with 80% hardness, 25% spacing, and Normal blending.
    ///
    /// # Returns
    ///
    /// - `Self` - Default brush preset.
    fn default() -> Self {
        Self {
            radius: 12.0,
            hardness: 0.8,
            roundness: 1.0,
            angle_deg: 0.0,
            spacing: 0.25,
            scatter: 0.0,
            size_jitter: 0.0,
            opacity_jitter: 0.0,
            flow_jitter: 0.0,
            opacity: 1.0,
            flow: 1.0,
            blend: Blend::Normal,
            tonal_range: TonalRange::Midtones,
            seed: 1,
        }
    }
}

/// Inherent validation for [`BrushPreset`].
impl BrushPreset {
    /// Validates every tip geometry, spacing, jitter, opacity, flow, and blend parameter.
    ///
    /// # Returns
    ///
    /// - `Result<(), String>` - `Ok(())` when valid or a validation error.
    pub fn validate(&self) -> Result<(), String> {
        let r: f32 = self.get_radius();
        let h: f32 = self.get_hardness();
        let rnd: f32 = self.get_roundness();
        let ang: f32 = self.get_angle_deg();
        let sp: f32 = self.get_spacing();
        let sc: f32 = self.get_scatter();
        let sj: f32 = self.get_size_jitter();
        let oj: f32 = self.get_opacity_jitter();
        let fj: f32 = self.get_flow_jitter();
        let op: f32 = self.get_opacity();
        let fl: f32 = self.get_flow();
        if !r.is_finite()
            || !(0.5..=MAX_RETOUCH_RADIUS).contains(&r)
            || !h.is_finite()
            || !(0.0..=1.0).contains(&h)
            || !rnd.is_finite()
            || !(MIN_BRUSH_ROUNDNESS..=1.0).contains(&rnd)
            || !ang.is_finite()
            || !(-360.0..=360.0).contains(&ang)
            || !sp.is_finite()
            || !(MIN_BRUSH_SPACING..=MAX_BRUSH_SPACING).contains(&sp)
            || !sc.is_finite()
            || !(0.0..=MAX_BRUSH_SCATTER).contains(&sc)
            || !sj.is_finite()
            || !(0.0..=1.0).contains(&sj)
            || !oj.is_finite()
            || !(0.0..=1.0).contains(&oj)
            || !fj.is_finite()
            || !(0.0..=1.0).contains(&fj)
            || !op.is_finite()
            || !(0.0..=1.0).contains(&op)
            || !fl.is_finite()
            || !(0.0..=1.0).contains(&fl)
            || self.get_blend() == Blend::PassThrough
        {
            return Err(ERROR_BRUSH_PRESET_INVALID.to_owned());
        }
        Ok(())
    }
}

/// Default configuration for [`MixerBrushConfig`].
impl Default for MixerBrushConfig {
    /// Returns a balanced wet mixer brush with neutral white pickup pigment.
    ///
    /// # Returns
    ///
    /// - `Self` - Default mixer brush configuration.
    fn default() -> Self {
        Self::new(BrushPreset::default(), 0.5, 0.5, 0.5, [1.0, 1.0, 1.0, 1.0])
    }
}

/// Inherent validation for [`MixerBrushConfig`].
impl MixerBrushConfig {
    /// Validates the embedded brush preset, wetness/load/mix parameters, and pickup color.
    ///
    /// # Returns
    ///
    /// - `Result<(), String>` - `Ok(())` when valid or a validation error.
    pub fn validate(&self) -> Result<(), String> {
        self.get_preset().validate()?;
        let wet: f32 = self.get_wetness();
        let load: f32 = self.get_load();
        let mix: f32 = self.get_mix();
        if !wet.is_finite()
            || !(0.0..=1.0).contains(&wet)
            || !load.is_finite()
            || !(0.0..=1.0).contains(&load)
            || !mix.is_finite()
            || !(0.0..=1.0).contains(&mix)
        {
            return Err(ERROR_MIXER_BRUSH_INVALID.to_owned());
        }
        validate_color(self.get_pickup_color())?;
        Ok(())
    }
}
