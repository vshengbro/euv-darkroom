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
}
