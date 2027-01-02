use super::*;

/// Inherent implementation of [`KeyframeInterp`].
impl KeyframeInterp {
    /// Evaluates this interpolation curve at normalized segment progress `raw_t` in `0..=1`.
    ///
    /// # Arguments
    /// - `f32` - Normalized segment progress in `0..=1`.
    ///
    /// # Returns
    /// - `f32` - Eased interpolation weight.
    pub fn evaluate(self, raw_t: f32) -> f32 {
        eval_keyframe_easing(self, raw_t)
    }
}

/// Default identity keyframe at time zero.
impl Default for MaskKeyframe {
    /// Creates an identity keyframe at `t = 0`.
    ///
    /// # Returns
    /// - `Self` - Identity keyframe.
    fn default() -> Self {
        Self {
            time_sec: 0.0,
            tx: 0.0,
            ty: 0.0,
            scale_x: 1.0,
            scale_y: 1.0,
            rotation_deg: 0.0,
            opacity: 1.0,
            interp: KeyframeInterp::Linear,
        }
    }
}

/// Inherent implementation of [`VideoMask`].
impl VideoMask {
    /// Creates a new mask with default feathering and full opacity.
    ///
    /// # Arguments
    /// - `u64` - Mask ID.
    /// - `MaskShape` - Geometric or pixel-keying shape.
    /// - `bool` - True to cut clip alpha, false to scope `VideoPsGrade` effects.
    ///
    /// # Returns
    /// `Self` - Initialized video mask.
    pub fn new(id: u64, shape: MaskShape, affect_alpha: bool) -> Self {
        Self {
            id,
            name: DEFAULT_MASK_NAME.to_string(),
            shape,
            invert: false,
            feather_px: 0.0,
            opacity: 1.0,
            affect_alpha,
            keyframes: Vec::new(),
        }
    }

    /// Inserts or replaces a keyframe at its timestamp, keeping keyframes time-sorted.
    ///
    /// # Arguments
    /// - `MaskKeyframe` - Keyframe to record.
    pub fn set_keyframe(&mut self, key: MaskKeyframe) {
        let keys: &mut Vec<MaskKeyframe> = self.get_mut_keyframes();
        if let Some(existing) = keys
            .iter_mut()
            .find(|k: &&mut MaskKeyframe| (k.get_time_sec() - key.get_time_sec()).abs() < 1.0e-5)
        {
            *existing = key;
        } else {
            keys.push(key);
            keys.sort_by(|a: &MaskKeyframe, b: &MaskKeyframe| {
                a.get_time_sec().total_cmp(&b.get_time_sec())
            });
        }
    }

    /// Evaluates the interpolated keyframe state at the given timeline timestamp.
    ///
    /// # Arguments
    /// - `f64` - Timeline timestamp in seconds.
    ///
    /// # Returns
    /// `MaskKeyframe` - Interpolated transform and opacity state.
    pub fn sample_keyframe(&self, time_sec: f64) -> MaskKeyframe {
        sample_mask_keyframe(self.get_keyframes(), time_sec)
    }

    /// Rasterizes this mask at full frame resolution and applies chroma spill suppression if active.
    ///
    /// # Arguments
    /// - `&mut Rgba32FImage` - Clip frame (modified in place only for chroma spill suppression).
    /// - `f64` - Timeline timestamp in seconds.
    ///
    /// # Returns
    /// `Vec<f32>` - Row-major mask weights in `0..=1`.
    pub fn rasterize(&self, frame: &mut Rgba32FImage, time_sec: f64) -> Vec<f32> {
        rasterize_video_mask(self, frame, time_sec)
    }
}
