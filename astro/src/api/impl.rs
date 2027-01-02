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

    /// Compute automatic whole-frame decisions and global registration, without rendering.
    ///
    /// The same validation and measurements feed [`Self::stack`]. Local displacement
    /// grids and per-pixel rejection only affect rendered pixels, not membership.
    ///
    /// # Arguments
    ///
    /// - `&[&Rgba32FImage]` - Nonempty, equally sized frames in input order.
    /// - `&StackOptions` - Registration and retention settings for the intended stack.
    ///
    /// # Returns
    ///
    /// - `Result<StackResult<()>, String>` - Per-frame measurements without an image buffer.
    pub fn analyze_stack(
        frames: &[&Rgba32FImage],
        options: &StackOptions,
    ) -> Result<StackResult<()>, String> {
        registration::evaluate_stack(
            frames,
            options,
            None,
            None,
            |_: &[usize], _: &[Offset], _: &[f32]| (),
        )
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
        registration::stack_frames(frames, options, None, None)
    }

    /// Rank frames by detail in a fixed source selection, then stack at full extent.
    ///
    /// Only edges with both endpoints in the selection contribute, weighted by
    /// shared mask coverage and visibility. Registration still uses whole frames.
    /// For a moving subject, align first or select a region covering its motion.
    ///
    /// # Arguments
    ///
    /// - `&[&Rgba32FImage]` - Equally sized linear frames in input order.
    /// - `&StackOptions` - Registration, retention and per-pixel combination settings.
    /// - `&[f32]` - One finite weight in `0..=1` per source pixel, in row-major order.
    ///
    /// # Returns
    ///
    /// - `Result<StackResult, String>` - Full-size stack or an error for invalid inputs or no visible detail.
    pub fn stack_in_selection(
        frames: &[&Rgba32FImage],
        options: &StackOptions,
        weights: &[f32],
    ) -> Result<StackResult, String> {
        registration::stack_frames(frames, options, Some(weights), None)
    }

    /// Registers and combines only manually picked frames at full extent.
    ///
    /// The original first frame is always the registration reference, even when
    /// unchecked. Selection weights score the whole sequence; `keep` does not
    /// truncate manual picks. Diagnostics and offsets retain every input frame.
    ///
    /// # Arguments
    ///
    /// - `&[&Rgba32FImage]` - Nonempty, equally sized linear straight-alpha frames.
    /// - `&StackOptions` - Registration and per-pixel combination settings.
    /// - `Option<&[f32]>` - Optional row-major source weights in `0..=1` for whole-sequence scoring.
    /// - `&[bool]` - One pick flag per input frame, in original order.
    ///
    /// # Returns
    ///
    /// - `Result<StackResult, String>` - Combined image and full per-frame diagnostics.
    pub fn stack_picked(
        frames: &[&Rgba32FImage],
        options: &StackOptions,
        selection: Option<&[f32]>,
        picks: &[bool],
    ) -> Result<StackResult, String> {
        registration::stack_frames(frames, options, selection, Some(picks))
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

    /// Filters luminance detail across six B3 scales while preserving hue via OKLab.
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
    /// - `Result<Rgba32FImage, String>` - Hue-preserving filtered image or an error.
    pub fn luma_wavelets_oklab(
        image: &Rgba32FImage,
        gains: [f32; 6],
        noise: [f32; 6],
        guard: f32,
    ) -> Result<Rgba32FImage, String> {
        luma_wavelets::apply_luma_wavelets_oklab(image, gains, noise, guard)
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

    /// Performs subpixel Drizzle supersampling across registered linear frames.
    ///
    /// # Arguments
    ///
    /// - `&[&Rgba32FImage]` - Nonempty, equally sized linear straight-alpha frames.
    /// - `&DrizzleOptions` - Scale factor, drop fraction, registration and normalization settings.
    ///
    /// # Returns
    ///
    /// - `Result<Rgba32FImage, String>` - Supersampled linear image or a validation error.
    pub fn drizzle(
        frames: &[&Rgba32FImage],
        options: &DrizzleOptions,
    ) -> Result<Rgba32FImage, String> {
        drizzle::drizzle_frames(frames, options)
    }

    /// Sharpens optical blur via Richardson-Lucy PSF deconvolution with deringing.
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - Linear straight-alpha source image.
    /// - `&DeconvolveOptions` - PSF radius, iteration count, deringing and color mode.
    ///
    /// # Returns
    ///
    /// - `Result<Rgba32FImage, String>` - Deconvolved image or a validation error.
    pub fn deconvolve_rl(
        image: &Rgba32FImage,
        options: &DeconvolveOptions,
    ) -> Result<Rgba32FImage, String> {
        deconvolution::deconvolve_rl(image, options)
    }

    /// Stacks a moving comet and background starfield in dual star/comet passes.
    ///
    /// # Arguments
    ///
    /// - `&[&Rgba32FImage]` - Ordered linear straight-alpha sequence.
    /// - `&CometOptions` - Comet per-frame velocity and rejection settings.
    ///
    /// # Returns
    ///
    /// - `Result<Rgba32FImage, String>` - Combined sharp starfield and comet image.
    pub fn stack_comet(
        frames: &[&Rgba32FImage],
        options: &CometOptions,
    ) -> Result<Rgba32FImage, String> {
        comet::stack_comet(frames, options)
    }

    /// Derotates timestamped planetary frames onto a common sphere epoch before stacking.
    ///
    /// # Arguments
    ///
    /// - `&[&Rgba32FImage]` - Timestamped planetary frames.
    /// - `&DerotationOptions` - Timestamps, sidereal period, axial tilt and combiner.
    ///
    /// # Returns
    ///
    /// - `Result<Rgba32FImage, String>` - Derotated planetary stack or a validation error.
    pub fn derotate_planet(
        frames: &[&Rgba32FImage],
        options: &DerotationOptions,
    ) -> Result<Rgba32FImage, String> {
        derotation::derotate_planet(frames, options)
    }

    /// Builds a Master Bias, Master Dark or unit-normalized Master Flat frame.
    ///
    /// # Arguments
    ///
    /// - `&[&Rgba32FImage]` - Raw calibration frames of identical dimensions.
    /// - `MasterKind` - Calibration frame category.
    /// - `Combine` - Robust pixel combiner.
    ///
    /// # Returns
    ///
    /// - `Result<Rgba32FImage, String>` - Master calibration image or a validation error.
    pub fn build_master(
        frames: &[&Rgba32FImage],
        kind: MasterKind,
        combine: Combine,
    ) -> Result<Rgba32FImage, String> {
        masters::build_master(frames, kind, combine)
    }

    /// Builds a unit-normalized Master Flat after subtracting Master Bias or Master Flat-Dark.
    ///
    /// # Arguments
    ///
    /// - `&[&Rgba32FImage]` - Raw flat calibration frames of identical dimensions.
    /// - `Option<&Rgba32FImage>` - Optional Master Bias subtracted when no flat-dark is given.
    /// - `Option<&Rgba32FImage>` - Optional Master Flat-Dark subtracted prior to normalization.
    /// - `Combine` - Robust pixel combiner.
    ///
    /// # Returns
    ///
    /// - `Result<Rgba32FImage, String>` - Calibrated unit-normalized Master Flat or validation error.
    pub fn build_master_flat_calibrated(
        frames: &[&Rgba32FImage],
        master_bias: Option<&Rgba32FImage>,
        master_flat_dark: Option<&Rgba32FImage>,
        combine: Combine,
    ) -> Result<Rgba32FImage, String> {
        masters::build_master_flat_calibrated(frames, master_bias, master_flat_dark, combine)
    }

    /// Measures star centroids, FWHM, HFR, eccentricity, flux and sky noise.
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - Linear straight-alpha source image.
    /// - `f32` - Detection threshold in sky noise sigmas, in `2..=12`.
    ///
    /// # Returns
    ///
    /// - `Result<StarFieldReport, String>` - Photometric and optical quality diagnostics.
    pub fn measure_stars(image: &Rgba32FImage, sigma: f32) -> Result<StarFieldReport, String> {
        masters::measure_stars(image, sigma)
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
            kappa_low: DEFAULT_KAPPA,
            kappa_high: DEFAULT_KAPPA,
            sky_norm: SkyNormalization::None,
            resample: ResampleFilter::Bilinear,
        }
    }
}

/// Default construction for [`DrizzleOptions`].
impl Default for DrizzleOptions {
    /// Creates 2x star-registered drizzle with a 0.7 drop fraction.
    ///
    /// # Returns
    ///
    /// - `Self` - Default drizzle configuration.
    fn default() -> Self {
        Self {
            scale: DEFAULT_DRIZZLE_SCALE,
            drop_fraction: DEFAULT_DROP_FRACTION,
            registration: Registration::Stars,
            sky_norm: SkyNormalization::None,
        }
    }
}

/// Default construction for [`DeconvolveOptions`].
impl Default for DeconvolveOptions {
    /// Creates luminance-only Richardson-Lucy deconvolution with moderate deringing.
    ///
    /// # Returns
    ///
    /// - `Self` - Default deconvolution configuration.
    fn default() -> Self {
        Self {
            psf_sigma: DEFAULT_PSF_SIGMA,
            iterations: DEFAULT_DECONVOLVE_ITERS,
            deringing: DEFAULT_DERINGING,
            luma_only: true,
        }
    }
}

/// Default construction for [`CometOptions`].
impl Default for CometOptions {
    /// Creates zero-velocity star-registered Winsorized comet stacking defaults.
    ///
    /// # Returns
    ///
    /// - `Self` - Default comet stacking configuration.
    fn default() -> Self {
        Self {
            velocity_dx: 0.0,
            velocity_dy: 0.0,
            combine: Combine::Winsorized,
            registration: Registration::Stars,
            kappa: DEFAULT_KAPPA,
        }
    }
}

/// Default construction for [`DerotationOptions`].
impl Default for DerotationOptions {
    /// Creates Jupiter-period planetary derotation defaults with Winsorized stacking.
    ///
    /// # Returns
    ///
    /// - `Self` - Default planetary derotation configuration.
    fn default() -> Self {
        Self {
            timestamps_sec: Vec::new(),
            rotation_period_sec: DEFAULT_ROTATION_PERIOD_SEC,
            axial_tilt_rad: 0.0,
            limb_softness: DEFAULT_LIMB_SOFTNESS,
            combine: Combine::Winsorized,
        }
    }
}
