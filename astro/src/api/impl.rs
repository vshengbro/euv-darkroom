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

    /// Extracts a starless background layer and a flux-conserving stars-only layer.
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - Linear straight-alpha source image.
    /// - `&StarlessOptions` - Star detection, wavelet scale, dilation and inpainting settings.
    ///
    /// # Returns
    ///
    /// - `Result<(Rgba32FImage, Rgba32FImage), String>` - `(starless, stars_only)` pair or validation error.
    pub fn extract_starless(
        image: &Rgba32FImage,
        options: &StarlessOptions,
    ) -> Result<(Rgba32FImage, Rgba32FImage), String> {
        starless::extract_starless(image, options)
    }

    /// Recomposes a starless image and a stars-only layer using an HDR-safe blend mode.
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - Starless background/nebula image.
    /// - `&Rgba32FImage` - Extracted stars-only image of identical dimensions.
    /// - `StarRecomposeMode` - Blending rule (`Screen`, `LinearAdd`, or `Unscreen`).
    /// - `f32` - Star intensity scale factor in `0.0..=5.0`.
    ///
    /// # Returns
    ///
    /// - `Result<Rgba32FImage, String>` - Recomposed linear image or validation error.
    pub fn recompose_stars(
        starless_img: &Rgba32FImage,
        stars: &Rgba32FImage,
        mode: StarRecomposeMode,
        strength: f32,
    ) -> Result<Rgba32FImage, String> {
        starless::recompose_stars(starless_img, stars, mode, strength)
    }

    /// Applies Subtractive Chromatic Noise Reduction (SCNR) to suppress a target color cast.
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - Linear straight-alpha source image.
    /// - `ScnrChannel` - Target color channel to suppress.
    /// - `ScnrMethod` - Neutral protection bound computed from the other two channels.
    /// - `f32` - Suppression strength in `0.0..=1.0`.
    ///
    /// # Returns
    ///
    /// - `Result<Rgba32FImage, String>` - Color-neutralized image or validation error.
    pub fn scnr(
        image: &Rgba32FImage,
        channel: ScnrChannel,
        method: ScnrMethod,
        amount: f32,
    ) -> Result<Rgba32FImage, String> {
        stretch::scnr(image, channel, method, amount)
    }

    /// Applies Generalized Hyperbolic Stretch (GHS) non-linear tone mapping.
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - Linear straight-alpha source image.
    /// - `&GhsOptions` - Stretch factor `D`, local intensity `b`, `SP`, `HP`, `LP` and color mode.
    ///
    /// # Returns
    ///
    /// - `Result<Rgba32FImage, String>` - Stretched image or validation error.
    pub fn stretch_ghs(image: &Rgba32FImage, options: &GhsOptions) -> Result<Rgba32FImage, String> {
        stretch::stretch_ghs(image, options)
    }

    /// Applies hue-preserving inverse hyperbolic sine (Arcsinh) astrophotography stretch.
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - Linear straight-alpha source image.
    /// - `f32` - Stretch factor `beta` in `0.0..=1000.0`, where `0.0` is linear.
    /// - `f32` - Black point pedestal in `0.0..1.0`.
    ///
    /// # Returns
    ///
    /// - `Result<Rgba32FImage, String>` - Hue-preserving stretched image or validation error.
    pub fn stretch_arcsinh(
        image: &Rgba32FImage,
        stretch_factor: f32,
        black_point: f32,
    ) -> Result<Rgba32FImage, String> {
        stretch::stretch_arcsinh(image, stretch_factor, black_point)
    }

    /// Applies the Midtones Transfer Function (MTF) with shadows and highlights clipping.
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - Linear straight-alpha source image.
    /// - `f32` - Shadows clip point in `0.0..1.0`.
    /// - `f32` - Midtones balance parameter in `(0.0, 1.0)`, where `0.5` is identity.
    /// - `f32` - Highlights clip point in `(shadows, 1.0]`.
    ///
    /// # Returns
    ///
    /// - `Result<Rgba32FImage, String>` - Stretched image or validation error.
    pub fn stretch_mtf(
        image: &Rgba32FImage,
        shadows: f32,
        midtones: f32,
        highlights: f32,
    ) -> Result<Rgba32FImage, String> {
        stretch::stretch_mtf(image, shadows, midtones, highlights)
    }

    /// Computes and applies an automatic MAD/median Screen Transfer Function (STF) stretch.
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - Linear straight-alpha source image.
    /// - `&AutoStfOptions` - Target background brightness, shadow clipping sigma and channel linking.
    ///
    /// # Returns
    ///
    /// - `Result<Rgba32FImage, String>` - Automatically stretched image or validation error.
    pub fn auto_stf(
        image: &Rgba32FImage,
        options: &AutoStfOptions,
    ) -> Result<Rgba32FImage, String> {
        stretch::auto_stf(image, options)
    }

    /// Neutralizes sky background color cast using pixels below an upper brightness limit.
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - Linear straight-alpha source image.
    /// - `f32` - Inclusive upper brightness ceiling selecting sky background pixels.
    ///
    /// # Returns
    ///
    /// - `Result<Rgba32FImage, String>` - Background-neutralized image or validation error.
    pub fn neutralize_background(
        image: &Rgba32FImage,
        upper_limit: f32,
    ) -> Result<Rgba32FImage, String> {
        color_cal::neutralize_background(image, upper_limit)
    }

    /// Performs Photometric Color Calibration (PCC) via unsaturated field star blackbody fitting.
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - Linear straight-alpha source image.
    /// - `&PccOptions` - Reference Kelvin temperature, star thresholds and outlier rejection settings.
    ///
    /// # Returns
    ///
    /// - `Result<Rgba32FImage, String>` - Color-calibrated linear image or validation error.
    pub fn photometric_color_calibrate(
        image: &Rgba32FImage,
        options: &PccOptions,
    ) -> Result<Rgba32FImage, String> {
        color_cal::photometric_color_calibrate(image, options)
    }

    /// Repairs hot/cold pixels, master defect maps, and defective sensor columns or rows.
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - Linear straight-alpha source image.
    /// - `&CosmeticOptions` - Sigma auto-detection, defect map and bad-line coordinates.
    ///
    /// # Returns
    ///
    /// - `Result<Rgba32FImage, String>` - Cosmetically repaired image or validation error.
    pub fn cosmetic_correct(
        image: &Rgba32FImage,
        options: &CosmeticOptions,
    ) -> Result<Rgba32FImage, String> {
        calibration::cosmetic_correct(image, options)
    }

    /// Calibrates a light frame with dark-current scale optimization, flat division and pedestal handling.
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - Raw linear light frame.
    /// - `Option<&Rgba32FImage>` - Optional Master Dark frame.
    /// - `Option<&Rgba32FImage>` - Optional Master Flat frame.
    /// - `Option<&Rgba32FImage>` - Optional Master Bias frame.
    /// - `&CalibrationOptions` - Dark scale optimization and read/output pedestal settings.
    ///
    /// # Returns
    ///
    /// - `Result<Rgba32FImage, String>` - Calibrated linear image or validation error.
    pub fn calibrate_optimized(
        light: &Rgba32FImage,
        dark: Option<&Rgba32FImage>,
        flat: Option<&Rgba32FImage>,
        bias: Option<&Rgba32FImage>,
        options: &CalibrationOptions,
    ) -> Result<Rgba32FImage, String> {
        calibration::calibrate_optimized(light, dark, flat, bias, options)
    }

    /// Normalizes a target frame's 2D local scale and sky gradient to match a reference frame.
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - Reference linear frame defining target sky and scale.
    /// - `&Rgba32FImage` - Target linear frame of identical dimensions to normalize.
    /// - `&LocalNormOptions` - Tile scale, outlier rejection and multiplicative clamp settings.
    ///
    /// # Returns
    ///
    /// - `Result<Rgba32FImage, String>` - Locally normalized frame or validation error.
    pub fn local_normalize(
        reference: &Rgba32FImage,
        target: &Rgba32FImage,
        options: &LocalNormOptions,
    ) -> Result<Rgba32FImage, String> {
        local_norm::local_normalize(reference, target, options)
    }

    /// Registers overlapping starfield panels and stitches them into a feathered mosaic.
    ///
    /// # Arguments
    ///
    /// - `&[&Rgba32FImage]` - Nonempty slice of overlapping linear starfield panels.
    /// - `&MosaicOptions` - Feather width, background matching, star match threshold and resampler.
    ///
    /// # Returns
    ///
    /// - `Result<Rgba32FImage, String>` - Stitched linear mosaic image or validation/registration error.
    pub fn stitch_mosaic(
        panels: &[&Rgba32FImage],
        options: &MosaicOptions,
    ) -> Result<Rgba32FImage, String> {
        mosaic::stitch_mosaic(panels, options)
    }

    /// Estimates an empirical elliptical Moffat PSF from isolated field stars.
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - Linear straight-alpha input starfield image.
    /// - `f32` - Star detection threshold in sky noise sigmas, in `2.0..=12.0`.
    ///
    /// # Returns
    ///
    /// - `Result<MoffatPsf, String>` - Fitted elliptical Moffat PSF parameters and unit-sum 2D kernel.
    pub fn estimate_moffat_psf(image: &Rgba32FImage, sigma: f32) -> Result<MoffatPsf, String> {
        psf_deconv::estimate_moffat_psf(image, sigma)
    }

    /// Sharpens optical blur via TV or wavelet-regularized Richardson-Lucy deconvolution with deringing.
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - Linear straight-alpha input image.
    /// - `&DeconvolveRegularizedOptions` - PSF, regularization penalty, iterations and deringing settings.
    ///
    /// # Returns
    ///
    /// - `Result<Rgba32FImage, String>` - Regularized deconvolved image or a validation error.
    pub fn deconvolve_rl_regularized(
        image: &Rgba32FImage,
        options: &DeconvolveRegularizedOptions,
    ) -> Result<Rgba32FImage, String> {
        psf_deconv::deconvolve_rl_regularized(image, options)
    }

    /// Reconstructs full RGB supersampled imagery directly from registered raw Bayer CFA frames.
    ///
    /// # Arguments
    ///
    /// - `&[&Rgba32FImage]` - Un-demosaiced raw Bayer CFA frames of identical dimensions.
    /// - `&BayerDrizzleOptions` - Scale factor, drop shrink, Bayer pattern, registration and sky settings.
    ///
    /// # Returns
    ///
    /// - `Result<Rgba32FImage, String>` - Full-color CFA-drizzled linear image or a validation error.
    pub fn drizzle_bayer(
        frames: &[&Rgba32FImage],
        options: &BayerDrizzleOptions,
    ) -> Result<Rgba32FImage, String> {
        lucky::drizzle_bayer(frames, options)
    }

    /// Places contrast-driven multi-scale Alignment Points on textured planetary or lunar regions.
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - Reference linear planetary or lunar frame.
    /// - `&AdaptiveApOptions` - Box size bounds, contrast threshold and maximum point limit.
    ///
    /// # Returns
    ///
    /// - `Result<Vec<AlignmentPoint>, String>` - Placed Alignment Points skipping empty black space.
    pub fn place_adaptive_aps(
        image: &Rgba32FImage,
        options: &AdaptiveApOptions,
    ) -> Result<Vec<AlignmentPoint>, String> {
        lucky::place_adaptive_aps(image, options)
    }

    /// Ranks, locally aligns via adaptive Alignment Points and stacks planetary or lunar frames.
    ///
    /// # Arguments
    ///
    /// - `&[&Rgba32FImage]` - Sequence of equally sized planetary or lunar frames.
    /// - `&AdaptiveApOptions` - Adaptive AP sizing, correlation radius, retention and combiner settings.
    ///
    /// # Returns
    ///
    /// - `Result<StackResult, String>` - Locally aligned stack and frame quality diagnostics.
    pub fn stack_adaptive_aps(
        frames: &[&Rgba32FImage],
        options: &AdaptiveApOptions,
    ) -> Result<StackResult, String> {
        lucky::stack_adaptive_aps(frames, options)
    }

    /// Computes a lucky-imaging seeing quality curve and adaptive frame retention recommendation.
    ///
    /// # Arguments
    ///
    /// - `&[&Rgba32FImage]` - Sequence of equally sized linear frames.
    ///
    /// # Returns
    ///
    /// - `Result<LuckyTelemetry, String>` - Sorted sharpness scores, percentiles and recommended keep fraction.
    pub fn analyze_lucky_telemetry(frames: &[&Rgba32FImage]) -> Result<LuckyTelemetry, String> {
        lucky::analyze_lucky_telemetry(frames)
    }

    /// Tracks subject drift and recenters every frame onto a stabilized ROI canvas.
    ///
    /// # Arguments
    ///
    /// - `&[&Rgba32FImage]` - Sequence of equally sized linear frames.
    /// - `&RoiStabilizeOptions` - Tracking model, target crop dimensions, padding and resampling filter.
    ///
    /// # Returns
    ///
    /// - `Result<(Vec<Rgba32FImage>, Vec<Offset>), String>` - Stabilized ROI frames and measured offsets.
    pub fn stabilize_roi(
        frames: &[&Rgba32FImage],
        options: &RoiStabilizeOptions,
    ) -> Result<(Vec<Rgba32FImage>, Vec<Offset>), String> {
        lucky::stabilize_roi(frames, options)
    }

    /// Stacks a moving comet using per-frame starless extraction and ephemeris timestamps for zero star trails.
    ///
    /// # Arguments
    ///
    /// - `&[&Rgba32FImage]` - Timestamped linear starfield and comet frames.
    /// - `&CometEphemerisOptions` - Timestamps, ephemeris rates, target epoch, starless and blend settings.
    ///
    /// # Returns
    ///
    /// - `Result<Rgba32FImage, String>` - Trail-free sharp comet and sharp stationary starfield stack.
    pub fn stack_comet_ephemeris(
        frames: &[&Rgba32FImage],
        options: &CometEphemerisOptions,
    ) -> Result<Rgba32FImage, String> {
        comet::stack_comet_ephemeris(frames, options)
    }

    /// Derotates timestamped planetary frames onto an oblate spheroid at a target mid-epoch.
    ///
    /// # Arguments
    ///
    /// - `&[&Rgba32FImage]` - Timestamped planetary frames.
    /// - `&OblateDerotationOptions` - Timestamps, epoch, period, tilt, sub-Earth latitude and flattening.
    ///
    /// # Returns
    ///
    /// - `Result<Rgba32FImage, String>` - Oblate mid-epoch derotated planetary stack.
    pub fn derotate_planet_oblate(
        frames: &[&Rgba32FImage],
        options: &OblateDerotationOptions,
    ) -> Result<Rgba32FImage, String> {
        derotation::derotate_planet_oblate(frames, options)
    }

    /// Inspects optical sensor tilt and field curvature across a 3x3 star-field grid.
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - Linear straight-alpha starfield image.
    /// - `f32` - Star detection threshold in sky noise sigmas, in `2.0..=12.0`.
    ///
    /// # Returns
    ///
    /// - `Result<StarTiltReport, String>` - Nine-zone FWHM/HFR/eccentricity metrics, tilt% and curvature%.
    pub fn analyze_star_tilt(image: &Rgba32FImage, sigma: f32) -> Result<StarTiltReport, String> {
        tilt::analyze_star_tilt(image, sigma)
    }

    /// Registers, quality-selects and combines frames while outputting low and high rejection maps.
    ///
    /// # Arguments
    ///
    /// - `&[&Rgba32FImage]` - Nonempty, equally sized linear straight-alpha frames.
    /// - `&StackOptions` - Registration, retention and per-pixel rejection combiner settings.
    ///
    /// # Returns
    ///
    /// - `Result<(StackResult, Rgba32FImage, Rgba32FImage), String>` - Combined stack plus per-pixel low and high rejection fraction maps.
    pub fn stack_with_rejection_maps(
        frames: &[&Rgba32FImage],
        options: &StackOptions,
    ) -> Result<(StackResult, Rgba32FImage, Rgba32FImage), String> {
        registration::stack_frames_with_rejection_maps(frames, options)
    }

    /// Combines narrowband Ha/OIII/SII channels or continuum-subtracted Ha into broadband RGB.
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - Linear Hydrogen-alpha channel image.
    /// - `Option<&Rgba32FImage>` - Optional OIII image (required for `ShoHubble`, `HooBicolor` and `Foraxx`).
    /// - `Option<&Rgba32FImage>` - Optional SII image (required for `ShoHubble` and `Foraxx`).
    /// - `Option<&Rgba32FImage>` - Optional broadband RGB image (required for `HaRgbContinuum`, optional for star-color preservation).
    /// - `&NarrowbandOptions` - Palette, channel weights, continuum scale, SCNR and star-color settings.
    ///
    /// # Returns
    ///
    /// - `Result<Rgba32FImage, String>` - Blended linear straight-alpha narrowband image or validation error.
    pub fn blend_narrowband(
        ha: &Rgba32FImage,
        oiii: Option<&Rgba32FImage>,
        sii: Option<&Rgba32FImage>,
        rgb: Option<&Rgba32FImage>,
        options: &NarrowbandOptions,
    ) -> Result<Rgba32FImage, String> {
        narrowband::blend_narrowband(ha, oiii, sii, rgb, options)
    }

    /// Fits a smooth 2D sky background model and removes light pollution or vignetting via DBE.
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - Linear straight-alpha input image.
    /// - `&DbeOptions` - Correction mode, sample grid, tolerance, smoothing and optional user samples.
    ///
    /// # Returns
    ///
    /// - `Result<(Rgba32FImage, Rgba32FImage), String>` - `(corrected_image, sky_model_image)` pair or validation error.
    pub fn extract_background_dbe(
        image: &Rgba32FImage,
        options: &DbeOptions,
    ) -> Result<(Rgba32FImage, Rgba32FImage), String> {
        dbe::extract_background_dbe(image, options)
    }

    /// Reduces star sizes morphologically while preserving underlying nebula emission.
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - Linear straight-alpha input image.
    /// - `&StarReduceOptions` - Reduction amount, morphological radius, star threshold and nebula protection.
    ///
    /// # Returns
    ///
    /// - `Result<Rgba32FImage, String>` - Star-reduced image or validation error.
    pub fn reduce_stars_morph(
        image: &Rgba32FImage,
        options: &StarReduceOptions,
    ) -> Result<Rgba32FImage, String> {
        star_ops::reduce_stars_morph(image, options)
    }

    /// Restores chromatic halo color inside saturated star cores and circularizes elongated stars.
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - Linear straight-alpha input image.
    /// - `&StarRepairOptions` - Clip threshold, chromatic strength, roundness strength and eccentricity floor.
    ///
    /// # Returns
    ///
    /// - `Result<Rgba32FImage, String>` - Core-repaired linear image or validation error.
    pub fn repair_star_cores(
        image: &Rgba32FImage,
        options: &StarRepairOptions,
    ) -> Result<Rgba32FImage, String> {
        star_ops::repair_star_cores(image, options)
    }

    /// Projects a pixel coordinate `(x, y)` to celestial `(ra_deg, dec_deg)` via FITS WCS TAN+SIP.
    ///
    /// # Arguments
    ///
    /// - `&WcsSolution` - Validated FITS WCS TAN+SIP plate solution.
    /// - `f64` - Horizontal pixel coordinate.
    /// - `f64` - Vertical pixel coordinate.
    ///
    /// # Returns
    ///
    /// - `Result<(f64, f64), String>` - Celestial `(ra_deg, dec_deg)` with RA in `[0, 360)` and Dec in `[-90, 90]`.
    pub fn wcs_pixel_to_sky(wcs: &WcsSolution, x: f64, y: f64) -> Result<(f64, f64), String> {
        wcs::wcs_pixel_to_sky(wcs, x, y)
    }

    /// Projects celestial `(ra_deg, dec_deg)` to pixel `(x, y)` via FITS WCS TAN+SIP.
    ///
    /// # Arguments
    ///
    /// - `&WcsSolution` - Validated FITS WCS TAN+SIP plate solution.
    /// - `f64` - Right Ascension in degrees.
    /// - `f64` - Declination in degrees, in `-90.0..=90.0`.
    ///
    /// # Returns
    ///
    /// - `Result<(f64, f64), String>` - Pixel `(x, y)` coordinate or projection error.
    pub fn wcs_sky_to_pixel(
        wcs: &WcsSolution,
        ra_deg: f64,
        dec_deg: f64,
    ) -> Result<(f64, f64), String> {
        wcs::wcs_sky_to_pixel(wcs, ra_deg, dec_deg)
    }

    /// Deconvolves optical blur in O(N log N) time using frequency-domain FFT Wiener filtering.
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - Linear straight-alpha input image.
    /// - `&WienerDeconvolveOptions` - PSF kernel, noise-to-signal regularization and chroma settings.
    ///
    /// # Returns
    ///
    /// - `Result<Rgba32FImage, String>` - Wiener-deconvolved image or validation error.
    pub fn deconvolve_wiener_psf(
        image: &Rgba32FImage,
        options: &WienerDeconvolveOptions,
    ) -> Result<Rgba32FImage, String> {
        psf_deconv::deconvolve_wiener_psf(image, options)
    }

    /// Registers and resamples a starless planetary, lunar, solar or nebula frame via FFT phase correlation.
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - Reference linear straight-alpha frame.
    /// - `&Rgba32FImage` - Target frame to measure and align onto `reference`.
    /// - `ResampleFilter` - Subpixel resampling kernel applied when shifting `target`.
    ///
    /// # Returns
    ///
    /// - `Result<(Rgba32FImage, f32, f32, f32), String>` - `(aligned_target, dx, dy, peak_response)` or error.
    pub fn align_surface_fft(
        reference: &Rgba32FImage,
        target: &Rgba32FImage,
        filter: ResampleFilter,
    ) -> Result<(Rgba32FImage, f32, f32, f32), String> {
        surface_align::align_surface_fft(reference, target, filter)
    }

    /// Compresses high-dynamic-range galaxy and nebula cores via à-trous B3 wavelet HDR Multiscale Transform.
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - Linear or stretched straight-alpha input image.
    /// - `&HdrMtOptions` - Wavelet layers, iterations, blend amount, gamma, hue and lightness-mask settings.
    ///
    /// # Returns
    ///
    /// - `Result<Rgba32FImage, String>` - Core-compressed HDRMT image or validation error.
    pub fn hdr_multiscale_transform(
        image: &Rgba32FImage,
        options: &HdrMtOptions,
    ) -> Result<Rgba32FImage, String> {
        hdrmt::hdr_multiscale_transform(image, options)
    }

    /// Reprojects overlapping WCS-solved FITS panels onto a shared tangent plane with feathered seam blending.
    ///
    /// # Arguments
    ///
    /// - `&[(&Rgba32FImage, &WcsSolution)]` - Non-empty slice of `(panel_image, panel_wcs)` pairs.
    /// - `&WcsMosaicOptions` - Optional target WCS, canvas dimensions, feathering, background matching and filter.
    ///
    /// # Returns
    ///
    /// - `Result<(Rgba32FImage, WcsSolution), String>` - `(mosaic_image, output_wcs)` pair or validation error.
    pub fn reproject_wcs_mosaic(
        panels: &[(&Rgba32FImage, &WcsSolution)],
        options: &WcsMosaicOptions,
    ) -> Result<(Rgba32FImage, WcsSolution), String> {
        wcs_mosaic::reproject_wcs_mosaic(panels, options)
    }

    /// Projects celestial catalog objects onto pixel coordinates with in-bounds visibility and local angular scale.
    ///
    /// # Arguments
    ///
    /// - `&WcsSolution` - Validated FITS WCS TAN+SIP plate solution.
    /// - `u32` - Image width in pixels (`> 0`).
    /// - `u32` - Image height in pixels (`> 0`).
    /// - `&[SkyCatalogEntry]` - Celestial catalog objects to project.
    ///
    /// # Returns
    ///
    /// - `Result<Vec<AnnotatedObject>, String>` - Projected same-hemisphere annotations or validation error.
    pub fn project_catalog_objects(
        wcs: &WcsSolution,
        width: u32,
        height: u32,
        entries: &[SkyCatalogEntry],
    ) -> Result<Vec<AnnotatedObject>, String> {
        wcs_mosaic::project_catalog_objects(wcs, width, height, entries)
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

/// Default construction for [`StarlessOptions`].
impl Default for StarlessOptions {
    /// Creates balanced four-scale starless extraction and inpainting defaults.
    ///
    /// # Returns
    ///
    /// - `Self` - Default starless extraction configuration.
    fn default() -> Self {
        Self {
            sigma: DEFAULT_STARLESS_SIGMA,
            scales: DEFAULT_STARLESS_SCALES,
            dilation: DEFAULT_STARLESS_DILATION,
            inpaint_iters: DEFAULT_STARLESS_INPAINT_ITERS,
        }
    }
}

/// Default construction for [`GhsOptions`].
impl Default for GhsOptions {
    /// Creates moderate Generalized Hyperbolic Stretch defaults centered at low midtones.
    ///
    /// # Returns
    ///
    /// - `Self` - Default GHS configuration.
    fn default() -> Self {
        Self {
            stretch_factor: DEFAULT_GHS_STRETCH,
            local_intensity: DEFAULT_GHS_LOCAL_INTENSITY,
            symmetry_point: DEFAULT_GHS_SYMMETRY,
            highlight_protect: 1.0,
            shadow_protect: 0.0,
            color_stretch: false,
        }
    }
}

/// Default construction for [`AutoStfOptions`].
impl Default for AutoStfOptions {
    /// Creates unlinked PixInsight-standard STF defaults targeting `0.25` background median.
    ///
    /// # Returns
    ///
    /// - `Self` - Default Auto STF configuration.
    fn default() -> Self {
        Self {
            target_background: DEFAULT_STF_TARGET_BG,
            shadows_clip: DEFAULT_STF_SHADOWS_CLIP,
            linked: false,
        }
    }
}

/// Default construction for [`PccOptions`].
impl Default for PccOptions {
    /// Creates G2V solar-reference Photometric Color Calibration defaults.
    ///
    /// # Returns
    ///
    /// - `Self` - Default PCC configuration.
    fn default() -> Self {
        Self {
            white_reference_kelvin: DEFAULT_PCC_KELVIN,
            star_sigma: DEFAULT_PCC_SIGMA,
            saturation_limit: DEFAULT_PCC_SATURATION,
            outlier_sigma: DEFAULT_PCC_OUTLIER_SIGMA,
            neutralize_background: true,
        }
    }
}

/// Default construction for [`CosmeticOptions`].
impl Default for CosmeticOptions {
    /// Creates 3-sigma hot and cold auto-detection defaults with no explicit defect map.
    ///
    /// # Returns
    ///
    /// - `Self` - Default cosmetic correction configuration.
    fn default() -> Self {
        Self {
            hot_sigma: DEFAULT_COSMETIC_SIGMA,
            cold_sigma: DEFAULT_COSMETIC_SIGMA,
            defect_map: None,
            bad_columns: Vec::new(),
            bad_rows: Vec::new(),
        }
    }
}

/// Default construction for [`CalibrationOptions`].
impl Default for CalibrationOptions {
    /// Creates automatic dark optimization defaults with zero pedestal offsets.
    ///
    /// # Returns
    ///
    /// - `Self` - Default calibration configuration.
    fn default() -> Self {
        Self {
            optimize_dark: true,
            dark_scale: 1.0,
            dark_scale_min: 0.0,
            dark_scale_max: DEFAULT_DARK_SCALE_MAX,
            read_pedestal: 0.0,
            output_pedestal: 0.0,
        }
    }
}

/// Default construction for [`LocalNormOptions`].
impl Default for LocalNormOptions {
    /// Creates 64-pixel tile local scale and gradient normalization defaults.
    ///
    /// # Returns
    ///
    /// - `Self` - Default local normalization configuration.
    fn default() -> Self {
        Self {
            scale_px: DEFAULT_LOCAL_NORM_SCALE,
            reject_sigma: DEFAULT_LOCAL_NORM_SIGMA,
            match_scale: true,
            min_scale: DEFAULT_LOCAL_NORM_MIN_SCALE,
            max_scale: DEFAULT_LOCAL_NORM_MAX_SCALE,
        }
    }
}

/// Default construction for [`MosaicOptions`].
impl Default for MosaicOptions {
    /// Creates 64-pixel distance-feathered mosaic stitching defaults with background matching.
    ///
    /// # Returns
    ///
    /// - `Self` - Default mosaic stitching configuration.
    fn default() -> Self {
        Self {
            feather_px: DEFAULT_MOSAIC_FEATHER,
            match_background: true,
            min_star_matches: DEFAULT_MOSAIC_MIN_MATCHES,
            resample: ResampleFilter::Bilinear,
        }
    }
}

/// Default construction for [`DeconvolveRegularizedOptions`].
impl Default for DeconvolveRegularizedOptions {
    /// Creates Total Variation regularized luminance deconvolution defaults with star-support deringing.
    ///
    /// # Returns
    ///
    /// - `Self` - Default regularized deconvolution configuration.
    fn default() -> Self {
        Self {
            psf: None,
            psf_sigma: DEFAULT_PSF_SIGMA,
            iterations: DEFAULT_DECONVOLVE_ITERS,
            regularization_weight: DEFAULT_REG_WEIGHT,
            regularization: RlRegularization::TotalVariation,
            deringing_dark: DEFAULT_DERINGING_DARK,
            deringing_bright: DEFAULT_DERINGING_BRIGHT,
            luma_only: true,
        }
    }
}

/// Default construction for [`BayerDrizzleOptions`].
impl Default for BayerDrizzleOptions {
    /// Creates 2x RGGB star-registered Bayer CFA drizzle defaults.
    ///
    /// # Returns
    ///
    /// - `Self` - Default Bayer CFA drizzle configuration.
    fn default() -> Self {
        Self {
            scale: DEFAULT_DRIZZLE_SCALE,
            drop_fraction: DEFAULT_DROP_FRACTION,
            pattern: BayerPattern::Rggb,
            registration: Registration::Stars,
            sky_norm: SkyNormalization::None,
        }
    }
}

/// Default construction for [`AdaptiveApOptions`].
impl Default for AdaptiveApOptions {
    /// Creates multi-scale planetary Alignment Point placement and stacking defaults.
    ///
    /// # Returns
    ///
    /// - `Self` - Default adaptive AP configuration.
    fn default() -> Self {
        Self {
            min_ap_size: DEFAULT_AP_MIN_SIZE,
            max_ap_size: DEFAULT_AP_MAX_SIZE,
            min_contrast: DEFAULT_AP_MIN_CONTRAST,
            max_points: DEFAULT_AP_MAX_POINTS,
            search_radius: DEFAULT_AP_SEARCH_RADIUS,
            keep: DEFAULT_AP_KEEP,
            combine: Combine::Mean,
        }
    }
}

/// Default construction for [`RoiStabilizeOptions`].
impl Default for RoiStabilizeOptions {
    /// Creates auto-sized planetary disc ROI stabilization defaults with bicubic resampling.
    ///
    /// # Returns
    ///
    /// - `Self` - Default ROI stabilization configuration.
    fn default() -> Self {
        Self {
            registration: Registration::Planet,
            crop_width: 0,
            crop_height: 0,
            padding: DEFAULT_ROI_PADDING,
            search_radius: DEFAULT_ROI_SEARCH_RADIUS,
            resample: ResampleFilter::Bicubic,
        }
    }
}

/// Default construction for [`CometEphemerisOptions`].
impl Default for CometEphemerisOptions {
    /// Creates mid-epoch starless-pass ephemeris comet stacking defaults.
    ///
    /// # Returns
    ///
    /// - `Self` - Default ephemeris comet stacking configuration.
    fn default() -> Self {
        Self {
            timestamps_sec: Vec::new(),
            rate_dx_per_sec: 0.0,
            rate_dy_per_sec: 0.0,
            epoch_sec: None,
            registration: Registration::Stars,
            combine: Combine::Winsorized,
            kappa: DEFAULT_KAPPA,
            starless: StarlessOptions::default(),
            recompose_mode: StarRecomposeMode::LinearAdd,
        }
    }
}

/// Default construction for [`OblateDerotationOptions`].
impl Default for OblateDerotationOptions {
    /// Creates Jupiter-flattening mid-epoch oblate planetary derotation defaults.
    ///
    /// # Returns
    ///
    /// - `Self` - Default oblate planetary derotation configuration.
    fn default() -> Self {
        Self {
            timestamps_sec: Vec::new(),
            target_epoch_sec: None,
            rotation_period_sec: DEFAULT_ROTATION_PERIOD_SEC,
            axial_tilt_rad: 0.0,
            sub_earth_lat_rad: 0.0,
            flattening: DEFAULT_OBLATE_FLATTENING,
            limb_softness: DEFAULT_LIMB_SOFTNESS,
            combine: Combine::Winsorized,
        }
    }
}

/// Default construction for [`NarrowbandOptions`].
impl Default for NarrowbandOptions {
    /// Creates unit-weight SHO Hubble palette defaults without SCNR or star replacement.
    ///
    /// # Returns
    ///
    /// - `Self` - Default narrowband blending configuration.
    fn default() -> Self {
        Self {
            palette: NarrowbandPalette::ShoHubble,
            ha_weight: 1.0,
            oiii_weight: 1.0,
            sii_weight: 1.0,
            continuum_scale: 1.0,
            scnr_amount: 0.0,
            preserve_star_color: false,
        }
    }
}

/// Default construction for [`DbeSamplePoint`].
impl Default for DbeSamplePoint {
    /// Creates a unit-weight sample point at the image origin.
    ///
    /// # Returns
    ///
    /// - `Self` - Default DBE sample point.
    fn default() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            weight: 1.0,
        }
    }
}

/// Default construction for [`DbeOptions`].
impl Default for DbeOptions {
    /// Creates automatic 8x8 normalized subtraction DBE defaults.
    ///
    /// # Returns
    ///
    /// - `Self` - Default Dynamic Background Extraction configuration.
    fn default() -> Self {
        Self {
            mode: DbeMode::Subtraction,
            grid_cols: DEFAULT_DBE_GRID_COLS,
            grid_rows: DEFAULT_DBE_GRID_ROWS,
            sample_radius: DEFAULT_DBE_SAMPLE_RADIUS,
            tolerance: DEFAULT_DBE_TOLERANCE,
            smoothing: DEFAULT_DBE_SMOOTHING,
            normalize: true,
            samples: Vec::new(),
        }
    }
}

/// Default construction for [`StarReduceOptions`].
impl Default for StarReduceOptions {
    /// Creates nebula-preserving morphological star reduction defaults.
    ///
    /// # Returns
    ///
    /// - `Self` - Default morphological star reduction configuration.
    fn default() -> Self {
        Self {
            amount: DEFAULT_STAR_REDUCE_AMOUNT,
            radius: DEFAULT_STAR_REDUCE_RADIUS,
            sigma: DEFAULT_STAR_REDUCE_SIGMA,
            preserve_nebula: true,
        }
    }
}

/// Default construction for [`StarRepairOptions`].
impl Default for StarRepairOptions {
    /// Creates balanced chromatic core restoration and elongation repair defaults.
    ///
    /// # Returns
    ///
    /// - `Self` - Default star core repair configuration.
    fn default() -> Self {
        Self {
            clip_threshold: DEFAULT_STAR_REPAIR_CLIP,
            chroma_strength: DEFAULT_STAR_REPAIR_CHROMA,
            roundness_strength: DEFAULT_STAR_REPAIR_ROUNDNESS,
            max_eccentricity: DEFAULT_STAR_REPAIR_MAX_ECC,
            sigma: DEFAULT_STAR_REDUCE_SIGMA,
        }
    }
}

/// Default construction for [`WcsSolution`].
impl Default for WcsSolution {
    /// Creates a 1 arcsec/pixel North-up East-left TAN plate solution at `(0, 0)`.
    ///
    /// # Returns
    ///
    /// - `Self` - Default linear TAN plate solution without SIP distortion.
    fn default() -> Self {
        Self {
            crval1: 0.0,
            crval2: 0.0,
            crpix1: 0.0,
            crpix2: 0.0,
            cd1_1: -DEFAULT_WCS_ARCSEC_SCALE_DEG,
            cd1_2: 0.0,
            cd2_1: 0.0,
            cd2_2: DEFAULT_WCS_ARCSEC_SCALE_DEG,
            a_order: 0,
            b_order: 0,
            a_coeffs: Vec::new(),
            b_coeffs: Vec::new(),
            ap_order: 0,
            bp_order: 0,
            ap_coeffs: Vec::new(),
            bp_coeffs: Vec::new(),
        }
    }
}

/// Default construction for [`MoffatPsf`].
impl Default for MoffatPsf {
    /// Creates a unit-energy 3x3 delta PSF placeholder ready for custom kernel assignment.
    ///
    /// # Returns
    ///
    /// - `Self` - Default Moffat PSF descriptor.
    fn default() -> Self {
        Self {
            alpha: 1.5,
            beta: 2.5,
            fwhm: 2.0,
            axis_ratio: 1.0,
            position_angle: 0.0,
            stars_used: 0,
            kernel_size: 3,
            kernel: vec![0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0],
        }
    }
}

/// Default construction for [`WienerDeconvolveOptions`].
impl Default for WienerDeconvolveOptions {
    /// Creates luminance-only regularized FFT Wiener deconvolution defaults.
    ///
    /// # Returns
    ///
    /// - `Self` - Default Wiener deconvolution configuration.
    fn default() -> Self {
        Self {
            psf: None,
            psf_sigma: DEFAULT_PSF_SIGMA,
            noise_to_signal: DEFAULT_WIENER_NSR,
            luma_only: true,
            clamp_non_negative: true,
        }
    }
}

/// Default construction for [`HdrMtOptions`].
impl Default for HdrMtOptions {
    /// Creates six-layer hue-preserving lightness-masked HDR Multiscale Transform defaults.
    ///
    /// # Returns
    ///
    /// - `Self` - Default HDRMT configuration.
    fn default() -> Self {
        Self {
            layers: DEFAULT_HDRMT_LAYERS,
            iterations: DEFAULT_HDRMT_ITERS,
            amount: 1.0,
            gamma: DEFAULT_HDRMT_GAMMA,
            preserve_hue: true,
            lightness_mask: true,
        }
    }
}

/// Default construction for [`WcsMosaicOptions`].
impl Default for WcsMosaicOptions {
    /// Creates auto-centered 48-pixel feathered bicubic WCS mosaic defaults with background matching.
    ///
    /// # Returns
    ///
    /// - `Self` - Default WCS mosaic configuration.
    fn default() -> Self {
        Self {
            output_wcs: None,
            output_width: 0,
            output_height: 0,
            feather_px: DEFAULT_WCS_MOSAIC_FEATHER,
            match_background: true,
            resample: ResampleFilter::Bicubic,
        }
    }
}

/// Default construction for [`SkyCatalogEntry`].
impl Default for SkyCatalogEntry {
    /// Creates an empty origin catalog entry.
    ///
    /// # Returns
    ///
    /// - `Self` - Default celestial catalog entry.
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            ra_deg: 0.0,
            dec_deg: 0.0,
            radius_arcmin: 0.0,
            magnitude: 0.0,
        }
    }
}

/// Default construction for [`AnnotatedObject`].
impl Default for AnnotatedObject {
    /// Creates an empty out-of-bounds projected object annotation.
    ///
    /// # Returns
    ///
    /// - `Self` - Default projected catalog annotation.
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            x: 0.0,
            y: 0.0,
            radius_px: 0.0,
            arcsec_per_px: 0.0,
            in_bounds: false,
            magnitude: 0.0,
        }
    }
}
