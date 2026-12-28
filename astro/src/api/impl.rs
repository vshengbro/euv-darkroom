use super::*;

/// Inherent implementation of [`Astro`].
impl Astro {
    /// Measure corrective red and blue translations relative to the green channel.
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - Unmodified linear RGB layer with a common subject.
    ///
    /// # Returns
    ///
    /// - `Result<[f32; 4], String>` - Red X/Y then blue X/Y in source pixels, or an unreliable-match error.
    pub fn measure_rgb(image: &Rgba32FImage) -> Result<[f32; 4], String> {
        dispersion::measure_rgb(image)
    }

    /// Translate red and blue while preserving green and the destination alpha plane.
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - Linear straight-alpha source layer.
    /// - `[f32; 4]` - Red X/Y then blue X/Y, positive towards the right and bottom, within ±16 pixels.
    ///
    /// # Returns
    ///
    /// - `Result<Rgba32FImage, String>` - Registered pixels or an invalid-input error.
    pub fn shift_rgb(image: &Rgba32FImage, offsets: [f32; 4]) -> Result<Rgba32FImage, String> {
        channel_shift::shift_rgb(image, offsets)
    }

    /// Registers frames to the first frame while preserving input order.
    ///
    /// # Arguments
    ///
    /// - `&[&Rgba32FImage]` - Nonempty, equally sized linear straight-alpha frames.
    /// - `Registration` - Registration model; `None` returns pixel-preserving clones.
    ///
    /// # Returns
    ///
    /// - `Result<Vec<Rgba32FImage>, String>` - Aligned images with reference dimensions.
    pub fn align(
        frames: &[&Rgba32FImage],
        mode: Registration,
    ) -> Result<Vec<Rgba32FImage>, String> {
        registration::align_frames(frames, mode)
    }

    /// Registers, quality-selects, robustly rejects and combines linear frames.
    ///
    /// # Arguments
    ///
    /// - `&[&Rgba32FImage]` - Nonempty, equally sized linear straight-alpha frames.
    /// - `&StackOptions` - Registration, retention and per-pixel combination settings.
    ///
    /// # Returns
    ///
    /// - `Result<StackResult, String>` - Combined image and per-frame diagnostics.
    pub fn stack(frames: &[&Rgba32FImage], options: &StackOptions) -> Result<StackResult, String> {
        registration::stack_frames(frames, options)
    }

    /// Selects compact stellar point sources and rasterizes their protection masks.
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - Linear straight-alpha source image.
    /// - `f32` - Detection threshold in robust noise standard deviations, in `2..=12`.
    /// - `f32` - Full-coverage radius in `1..=12` pixels.
    /// - `f32` - Outer smoothstep feather in `0..=12` pixels.
    ///
    /// # Returns
    ///
    /// - `Result<(Vec<f32>, usize), String>` - Row-major max-combined weights and source count.
    pub fn star_mask(
        image: &Rgba32FImage,
        sigma: f32,
        radius: f32,
        feather: f32,
    ) -> Result<(Vec<f32>, usize), String> {
        selection::star_mask(image, sigma, radius, feather)
    }

    /// Filters luminance detail across six coverage-aware B3 scales.
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - Linear straight-alpha source image.
    /// - `[f32; 6]` - Additive luminance detail gains per scale.
    /// - `[f32; 6]` - Robust noise multipliers per scale.
    /// - `f32` - Local-range guard blend in `0..=1`.
    ///
    /// # Returns
    ///
    /// - `Result<Rgba32FImage, String>` - Filtered image or a validation/allocation error.
    pub fn luma_wavelets(
        image: &Rgba32FImage,
        gains: [f32; 6],
        noise: [f32; 6],
        guard: f32,
    ) -> Result<Rgba32FImage, String> {
        luma_wavelets::apply_luma_wavelets(image, gains, noise, guard)
    }

    /// Applies six-scale B3 à-trous wavelet filtering without tone mapping.
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - Linear straight-alpha source image.
    /// - `[f32; 6]` - Additive detail gains per scale; zero is neutral.
    /// - `f32` - Nonnegative detail threshold multiplier.
    ///
    /// # Returns
    ///
    /// - `Rgba32FImage` - Filtered image with unchanged alpha and linear RGB.
    pub fn wavelets(image: &Rgba32FImage, gains: [f32; 6], denoise: f32) -> Rgba32FImage {
        wavelets::apply_wavelets(image, gains, denoise)
    }
}

/// Inherent implementation of [`StackResult`].
impl StackResult {
    /// Moves the combined image out of the result without cloning it.
    ///
    /// # Returns
    ///
    /// - `Rgba32FImage` - Owned combined linear straight-alpha image.
    pub fn into_image(self) -> Rgba32FImage {
        let Self { image, .. } = self;
        image
    }
}

/// Default construction for [`StackOptions`].
impl Default for StackOptions {
    /// Creates identity registration with arithmetic mean combination.
    ///
    /// # Returns
    ///
    /// - `Self` - Default registration, retention and combination settings.
    fn default() -> Self {
        Self {
            registration: Registration::None,
            combine: Combine::Mean,
            keep: 0.8,
            local: true,
            search_radius: 8,
            grid_size: 4,
        }
    }
}
