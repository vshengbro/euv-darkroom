use super::*;

/// Inherent implementation of [`VideoEffect`].
impl VideoEffect {
    /// Applies this single video effect to a linear RGBA32F frame.
    ///
    /// # Arguments
    /// - `&Rgba32FImage` - Input linear straight-alpha frame.
    ///
    /// # Returns
    /// - `Rgba32FImage` - Processed linear frame of matching dimensions.
    pub fn apply(&self, src: &Rgba32FImage) -> Rgba32FImage {
        apply_video_effect(src, self)
    }

    /// Applies an ordered stack of video effects sequentially onto a linear RGBA32F frame.
    ///
    /// # Arguments
    /// - `&Rgba32FImage` - Input linear straight-alpha frame.
    /// - `&[Self]` - Ordered slice of effects to evaluate.
    ///
    /// # Returns
    /// - `Rgba32FImage` - Processed linear frame after all effects.
    pub fn apply_stack(src: &Rgba32FImage, effects: &[Self]) -> Rgba32FImage {
        apply_video_effects(src, effects)
    }

    /// Applies this video effect at an explicit timeline timestamp `time_sec` (used by time-varying overlays such as [`VideoEffect::TimecodeBurnIn`]).
    ///
    /// # Arguments
    /// - `&Rgba32FImage` - Input linear straight-alpha frame.
    /// - `f64` - Timeline timestamp in seconds.
    ///
    /// # Returns
    /// - `Rgba32FImage` - Processed linear frame of matching dimensions.
    pub fn apply_at_time(&self, src: &Rgba32FImage, time_sec: f64) -> Rgba32FImage {
        apply_video_effect_at_time(src, self, time_sec)
    }

    /// Applies edge- and motion-aware temporal denoising across a sequence of neighbor frames centered at `center_idx`.
    ///
    /// # Arguments
    /// - `&[&Rgba32FImage]` - Ordered frame window containing `center_idx` and its temporal neighbors.
    /// - `usize` - Index of the target frame within `frames`.
    /// - `f32` - Temporal smoothing strength in `0.0..=1.0`.
    /// - `f32` - Per-pixel linear RGB delta above which moving neighbor pixels are strictly rejected.
    ///
    /// # Returns
    /// - `Rgba32FImage` - Temporally denoised frame preserving sharp moving edges without ghosting.
    pub fn apply_temporal_denoise(
        frames: &[&Rgba32FImage],
        center_idx: usize,
        strength: f32,
        motion_threshold: f32,
    ) -> Rgba32FImage {
        apply_temporal_denoise_frames(frames, center_idx, strength, motion_threshold)
    }
}
