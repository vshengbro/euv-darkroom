use super::*;

/// Inherent implementation of [`ImageMath`].
impl ImageMath {
    /// Validate that an RGBA32F image is non-empty, completely finite across all 4 channels, and has alpha in `[0, 1]`.
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - Linear straight-alpha image to validate.
    ///
    /// # Returns
    ///
    /// - `Result<(), String>` - `Ok(())` when valid or a descriptive validation error.
    pub fn validate_rgba(image: &Rgba32FImage) -> Result<(), String> {
        let _: bool = Self::validate_rgba_opaque(image)?;
        Ok(())
    }

    /// Validate an RGBA32F image in parallel and report whether every pixel has alpha equal to `1.0`.
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - Linear straight-alpha image to validate.
    ///
    /// # Returns
    ///
    /// - `Result<bool, String>` - `Ok(all_opaque)` when valid or a descriptive validation error.
    pub(crate) fn validate_rgba_opaque(image: &Rgba32FImage) -> Result<bool, String> {
        if image.width() == 0 || image.height() == 0 {
            return Err(ERROR_EMPTY_IMAGE.to_owned());
        }
        let raw: &[f32] = image.as_raw();
        let pixels: usize = raw.len() / 4;
        let (valid, all_opaque): (bool, bool) = if pixels >= VALIDATE_PAR_THRESHOLD {
            let chunk_floats: usize = VALIDATE_PAR_CHUNK * 4;
            raw.par_chunks(chunk_floats)
                .map(|chunk: &[f32]| {
                    let mut ok: bool = true;
                    let mut opaque: bool = true;
                    for px in chunk.as_chunks::<4>().0 {
                        let a: f32 = px[3];
                        let px_ok: bool = px[0].is_finite()
                            && px[1].is_finite()
                            && px[2].is_finite()
                            && a.is_finite()
                            && (0.0..=1.0).contains(&a);
                        ok &= px_ok;
                        opaque &= a == 1.0;
                    }
                    (ok, opaque)
                })
                .reduce(
                    || (true, true),
                    |lhs: (bool, bool), rhs: (bool, bool)| (lhs.0 && rhs.0, lhs.1 && rhs.1),
                )
        } else {
            let mut ok: bool = true;
            let mut opaque: bool = true;
            for px in raw.as_chunks::<4>().0 {
                let a: f32 = px[3];
                let px_ok: bool = px[0].is_finite()
                    && px[1].is_finite()
                    && px[2].is_finite()
                    && a.is_finite()
                    && (0.0..=1.0).contains(&a);
                ok &= px_ok;
                opaque &= a == 1.0;
            }
            (ok, opaque)
        };
        if !valid {
            let has_non_finite: bool = raw.iter().any(|v: &f32| !v.is_finite());
            return Err(if has_non_finite {
                ERROR_NON_FINITE_PIXEL.to_owned()
            } else {
                ERROR_ALPHA_RANGE.to_owned()
            });
        }
        Ok(all_opaque)
    }

    /// Compute the exact median of a non-empty finite slice in linear average time.
    ///
    /// # Arguments
    ///
    /// - `&mut [f32]` - Mutable buffer of finite samples (reordered in place).
    ///
    /// # Returns
    ///
    /// - `f32` - Median value, or `0.0` when empty.
    pub fn median_f32(values: &mut [f32]) -> f32 {
        let len: usize = values.len();
        if len == 0 {
            return 0.0;
        }
        let mid: usize = len / 2;
        let cmp: fn(&f32, &f32) -> Ordering = |a: &f32, b: &f32| a.total_cmp(b);
        let (_, upper_mid, _): (&mut [f32], &mut f32, &mut [f32]) =
            values.select_nth_unstable_by(mid, cmp);
        let upper: f32 = *upper_mid;
        if len % 2 == 1 {
            return upper;
        }
        let lower: f32 = values[..mid]
            .iter()
            .copied()
            .fold(f32::NEG_INFINITY, f32::max);
        0.5 * (lower + upper)
    }

    /// Evaluate the SplitMix64 mixing function for deterministic spatial noise and sampling.
    ///
    /// # Arguments
    ///
    /// - `u64` - Input seed value.
    ///
    /// # Returns
    ///
    /// - `u64` - Mixed 64-bit value.
    pub fn mix64(value: u64) -> u64 {
        let mut z: u64 = value.wrapping_add(SPLITMIX_GAMMA);
        z = (z ^ (z >> 30)).wrapping_mul(SPLITMIX_M1);
        z = (z ^ (z >> 27)).wrapping_mul(SPLITMIX_M2);
        z ^ (z >> 31)
    }

    /// Evaluate cubic Hermite smoothstep between `edge0` and `edge1`.
    ///
    /// # Arguments
    ///
    /// - `f32` - Lower transition edge.
    /// - `f32` - Upper transition edge.
    /// - `f32` - Sample position.
    ///
    /// # Returns
    ///
    /// - `f32` - Smoothly interpolated weight in `[0, 1]`.
    pub fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
        let span: f32 = edge1 - edge0;
        if span.abs() <= 1.0e-12 {
            return if x >= edge1 { 1.0 } else { 0.0 };
        }
        let t: f32 = ((x - edge0) / span).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    }

    /// Compute the exact squared 2D Euclidean distance transform in `O(width * height)` time via Felzenszwalb-Huttenlocher lower envelopes.
    ///
    /// # Arguments
    ///
    /// - `&[bool]` - Row-major foreground feature mask (`len == width * height`).
    /// - `usize` - Plane width in pixels.
    /// - `usize` - Plane height in pixels.
    ///
    /// # Returns
    ///
    /// - `Result<Vec<f32>, String>` - Row-major squared Euclidean distances (`f32::INFINITY` if mask has no `true` entries) or error.
    pub fn distance_transform_2d(
        mask: &[bool],
        width: usize,
        height: usize,
    ) -> Result<Vec<f32>, String> {
        distance_transform_2d_inner(mask, width, height)
    }

    /// Compute the padded `(width + 1) x (height + 1)` 2D summed-area table (integral image) in `f64` precision.
    ///
    /// # Arguments
    ///
    /// - `&[f32]` - Row-major input scalar plane (`len == width * height`).
    /// - `usize` - Plane width in pixels.
    /// - `usize` - Plane height in pixels.
    ///
    /// # Returns
    ///
    /// - `Result<Vec<f64>, String>` - Row-major padded summed-area table of length `(width + 1) * (height + 1)` or error.
    pub fn integral_image_f64(
        plane: &[f32],
        width: usize,
        height: usize,
    ) -> Result<Vec<f64>, String> {
        integral_image_inner(plane, width, height)
    }

    /// Blur a scalar plane using a 3-pass O(1) sliding-window box approximation with L1-tiled transpose and exact small-Gaussian handling for `radius <= 2.0`.
    ///
    /// # Arguments
    ///
    /// - `&[f32]` - Row-major input scalar plane (`len == width * height`).
    /// - `usize` - Plane width in pixels.
    /// - `usize` - Plane height in pixels.
    /// - `f32` - Blur radius in pixels (`sigma = radius * 0.5`; non-positive or non-finite values return an unmodified clone).
    ///
    /// # Returns
    ///
    /// - `Result<Vec<f32>, String>` - Blurred row-major scalar plane or dimension mismatch error.
    pub fn box_blur_3pass_plane(
        plane: &[f32],
        width: usize,
        height: usize,
        radius: f32,
    ) -> Result<Vec<f32>, String> {
        box_blur_3pass_inner(plane, width, height, radius)
    }

    /// Convolve a scalar plane separably with horizontal `kernel_x` and vertical `kernel_y` using cache-tiled 8-wide SIMD kernels.
    ///
    /// # Arguments
    ///
    /// - `&[f32]` - Row-major input scalar plane (`len == width * height`).
    /// - `usize` - Plane width in pixels.
    /// - `usize` - Plane height in pixels.
    /// - `&[f32]` - Horizontal 1D convolution kernel (empty returns unmodified clone).
    /// - `&[f32]` - Vertical 1D convolution kernel (empty returns unmodified clone).
    ///
    /// # Returns
    ///
    /// - `Result<Vec<f32>, String>` - Convolved row-major scalar plane or dimension mismatch error.
    pub fn convolve_separable_plane(
        plane: &[f32],
        width: usize,
        height: usize,
        kernel_x: &[f32],
        kernel_y: &[f32],
    ) -> Result<Vec<f32>, String> {
        convolve_separable_inner(plane, width, height, kernel_x, kernel_y)
    }

    /// Compute the forward 2D radix-2 FFT of a real scalar plane (zero-padded to next powers of two).
    ///
    /// # Arguments
    ///
    /// - `&[f32]` - Row-major input real plane (`len == width * height`).
    /// - `usize` - Input plane width in pixels.
    /// - `usize` - Input plane height in pixels.
    ///
    /// # Returns
    ///
    /// - `Result<(Vec<[f32; 2]>, usize, usize), String>` - Complex spectrum `(spectrum, fft_w, fft_h)` or error.
    pub fn fft_2d_real(
        plane: &[f32],
        width: usize,
        height: usize,
    ) -> Result<(Vec<[f32; 2]>, usize, usize), String> {
        fft_2d_real_inner(plane, width, height)
    }

    /// Compute the inverse 2D radix-2 FFT returning the real spatial plane cropped to `out_w x out_h`.
    ///
    /// # Arguments
    ///
    /// - `&[[f32; 2]]` - Row-major complex spectrum (`len == fft_w * fft_h`).
    /// - `usize` - Power-of-two spectrum width.
    /// - `usize` - Power-of-two spectrum height.
    /// - `usize` - Cropped output width (`<= fft_w`).
    /// - `usize` - Cropped output height (`<= fft_h`).
    ///
    /// # Returns
    ///
    /// - `Result<Vec<f32>, String>` - Reconstructed real plane of length `out_w * out_h` or error.
    pub fn ifft_2d_real(
        spectrum: &[[f32; 2]],
        fft_w: usize,
        fft_h: usize,
        out_w: usize,
        out_h: usize,
    ) -> Result<Vec<f32>, String> {
        ifft_2d_real_inner(spectrum, fft_w, fft_h, out_w, out_h)
    }

    /// Estimate the subpixel translation `(dx, dy, peak_response)` of `target` relative to `reference` via FFT phase correlation.
    ///
    /// # Arguments
    ///
    /// - `&[f32]` - Row-major reference plane (`len == width * height`).
    /// - `&[f32]` - Row-major target plane (`len == width * height`).
    /// - `usize` - Plane width in pixels.
    /// - `usize` - Plane height in pixels.
    ///
    /// # Returns
    ///
    /// - `Result<(f32, f32, f32), String>` - Estimated subpixel shift `(dx, dy)` and correlation peak, or error.
    pub fn phase_correlate_subpixel(
        reference: &[f32],
        target: &[f32],
        width: usize,
        height: usize,
    ) -> Result<(f32, f32, f32), String> {
        phase_correlate_subpixel_inner(reference, target, width, height)
    }

    /// Apply exact O(1)-per-pixel rectangular morphological erosion (`(2 * radius + 1)^2`) via Van Herk / Gil-Werman sliding minima.
    ///
    /// # Arguments
    ///
    /// - `&[f32]` - Row-major input scalar plane (`len == width * height`).
    /// - `usize` - Plane width in pixels.
    /// - `usize` - Plane height in pixels.
    /// - `usize` - Non-negative structuring-element half-width in pixels.
    ///
    /// # Returns
    ///
    /// - `Result<Vec<f32>, String>` - Eroded scalar plane or dimension mismatch error.
    pub fn erode_rect_plane(
        plane: &[f32],
        width: usize,
        height: usize,
        radius: usize,
    ) -> Result<Vec<f32>, String> {
        morph_rect_inner(plane, width, height, radius, false)
    }

    /// Apply exact O(1)-per-pixel rectangular morphological dilation (`(2 * radius + 1)^2`) via Van Herk / Gil-Werman sliding maxima.
    ///
    /// # Arguments
    ///
    /// - `&[f32]` - Row-major input scalar plane (`len == width * height`).
    /// - `usize` - Plane width in pixels.
    /// - `usize` - Plane height in pixels.
    /// - `usize` - Non-negative structuring-element half-width in pixels.
    ///
    /// # Returns
    ///
    /// - `Result<Vec<f32>, String>` - Dilated scalar plane or dimension mismatch error.
    pub fn dilate_rect_plane(
        plane: &[f32],
        width: usize,
        height: usize,
        radius: usize,
    ) -> Result<Vec<f32>, String> {
        morph_rect_inner(plane, width, height, radius, true)
    }

    /// Dilate a binary mask by an exact Euclidean disk of radius `radius` in `O(width * height)` time via 2D EDT.
    ///
    /// # Arguments
    ///
    /// - `&[bool]` - Row-major input mask (`len == width * height`).
    /// - `usize` - Mask width in pixels.
    /// - `usize` - Mask height in pixels.
    /// - `f32` - Disk radius in pixels (non-positive or non-finite returns an unmodified clone).
    ///
    /// # Returns
    ///
    /// - `Result<Vec<bool>, String>` - Disk-dilated binary mask or dimension mismatch error.
    pub fn dilate_disk_mask(
        mask: &[bool],
        width: usize,
        height: usize,
        radius: f32,
    ) -> Result<Vec<bool>, String> {
        dilate_disk_mask_inner(mask, width, height, radius)
    }

    /// Erode a binary mask by an exact Euclidean disk of radius `radius` in `O(width * height)` time via 2D EDT.
    ///
    /// # Arguments
    ///
    /// - `&[bool]` - Row-major input mask (`len == width * height`).
    /// - `usize` - Mask width in pixels.
    /// - `usize` - Mask height in pixels.
    /// - `f32` - Disk radius in pixels (non-positive or non-finite returns an unmodified clone).
    ///
    /// # Returns
    ///
    /// - `Result<Vec<bool>, String>` - Disk-eroded binary mask or dimension mismatch error.
    pub fn erode_disk_mask(
        mask: &[bool],
        width: usize,
        height: usize,
        radius: f32,
    ) -> Result<Vec<bool>, String> {
        erode_disk_mask_inner(mask, width, height, radius)
    }

    /// Compute O(1)-per-pixel local mean and non-negative variance planes over a `(2 * radius + 1)^2` box window in `f64` precision.
    ///
    /// # Arguments
    ///
    /// - `&[f32]` - Row-major input scalar plane (`len == width * height`).
    /// - `usize` - Plane width in pixels.
    /// - `usize` - Plane height in pixels.
    /// - `usize` - Non-negative box half-width in pixels.
    ///
    /// # Returns
    ///
    /// - `Result<(Vec<f32>, Vec<f32>), String>` - Pair of `(mean, variance)` planes or dimension mismatch error.
    pub fn box_mean_var_plane(
        plane: &[f32],
        width: usize,
        height: usize,
        radius: usize,
    ) -> Result<(Vec<f32>, Vec<f32>), String> {
        box_mean_var_inner(plane, width, height, radius)
    }

    /// Apply exact O(N) edge-preserving guided image filtering (He et al. 2010) over a scalar plane in `f64` precision.
    ///
    /// # Arguments
    ///
    /// - `&[f32]` - Row-major guidance plane (`len == width * height`).
    /// - `&[f32]` - Row-major input filtering plane (`len == width * height`).
    /// - `usize` - Plane width in pixels.
    /// - `usize` - Plane height in pixels.
    /// - `usize` - Non-negative local box half-width in pixels.
    /// - `f32` - Regularization strength `eps` controlling edge preservation vs smoothing.
    ///
    /// # Returns
    ///
    /// - `Result<Vec<f32>, String>` - Edge-preserving guided-filtered plane or dimension mismatch error.
    pub fn guided_filter_plane(
        guide: &[f32],
        src: &[f32],
        width: usize,
        height: usize,
        radius: usize,
        eps: f32,
    ) -> Result<Vec<f32>, String> {
        guided_filter_inner(guide, src, width, height, radius, eps)
    }

    /// Apply O(N) edge-aware bilateral filtering via a parallel 3D bilateral grid (Paris & Durand 2007).
    ///
    /// # Arguments
    ///
    /// - `&[f32]` - Row-major input scalar plane (`len == width * height`).
    /// - `usize` - Plane width in pixels.
    /// - `usize` - Plane height in pixels.
    /// - `f32` - Spatial Gaussian standard deviation in pixels (non-positive returns sanitized clone).
    /// - `f32` - Intensity range Gaussian standard deviation (non-positive returns sanitized clone).
    ///
    /// # Returns
    ///
    /// - `Result<Vec<f32>, String>` - Bilateral-filtered plane or dimension mismatch error.
    pub fn bilateral_grid_plane(
        plane: &[f32],
        width: usize,
        height: usize,
        sigma_spatial: f32,
        sigma_range: f32,
    ) -> Result<Vec<f32>, String> {
        bilateral_grid_inner(plane, width, height, sigma_spatial, sigma_range)
    }

    /// Convolve a scalar plane with an arbitrary 2D kernel in `O(N log N)` time via clamp-to-edge radix-2 2D FFT.
    ///
    /// # Arguments
    ///
    /// - `&[f32]` - Row-major input scalar plane (`len == width * height`).
    /// - `usize` - Plane width in pixels.
    /// - `usize` - Plane height in pixels.
    /// - `&[f32]` - Row-major 2D convolution kernel (`len == k_w * k_h`, centered at `(k_w / 2, k_h / 2)`).
    /// - `usize` - Kernel width in pixels.
    /// - `usize` - Kernel height in pixels.
    ///
    /// # Returns
    ///
    /// - `Result<Vec<f32>, String>` - Linearly convolved scalar plane or dimension mismatch error.
    pub fn fft_convolve_2d(
        plane: &[f32],
        width: usize,
        height: usize,
        kernel: &[f32],
        k_w: usize,
        k_h: usize,
    ) -> Result<Vec<f32>, String> {
        fft_convolve_2d_inner(plane, width, height, kernel, k_w, k_h)
    }

    /// Deconvolve a blurred scalar plane in `O(N log N)` time using regularized frequency-domain Wiener filtering.
    ///
    /// # Arguments
    ///
    /// - `&[f32]` - Row-major observed blurred plane (`len == width * height`).
    /// - `usize` - Plane width in pixels.
    /// - `usize` - Plane height in pixels.
    /// - `&[f32]` - Row-major 2D point-spread function (`len == psf_w * psf_h`).
    /// - `usize` - PSF width in pixels.
    /// - `usize` - PSF height in pixels.
    /// - `f32` - Non-negative noise-to-signal regularization ratio.
    ///
    /// # Returns
    ///
    /// - `Result<Vec<f32>, String>` - Deconvolved scalar plane (all zeros for zero-energy PSF) or dimension error.
    pub fn fft_wiener_deconvolve_2d(
        observed: &[f32],
        width: usize,
        height: usize,
        psf: &[f32],
        psf_w: usize,
        psf_h: usize,
        noise_to_signal: f32,
    ) -> Result<Vec<f32>, String> {
        fft_wiener_deconvolve_2d_inner(observed, width, height, psf, psf_w, psf_h, noise_to_signal)
    }

    /// Label foreground connected components using two-pass union-find and compute per-component areas, bounding boxes, and centroids.
    ///
    /// # Arguments
    ///
    /// - `&[bool]` - Row-major binary foreground mask (`len == width * height`).
    /// - `usize` - Mask width in pixels.
    /// - `usize` - Mask height in pixels.
    /// - `bool` - Use 8-connectivity when `true`, 4-connectivity when `false`.
    ///
    /// # Returns
    ///
    /// - `Result<ConnectedComponentsResult, String>` - Per-pixel labels (`0` background, `1..=N` foreground) and component statistics.
    pub fn connected_components_mask(
        mask: &[bool],
        width: usize,
        height: usize,
        eight_connected: bool,
    ) -> Result<ConnectedComponentsResult, String> {
        connected_components_inner(mask, width, height, eight_connected)
    }

    /// Flood-fill the contiguous foreground (`true`) region reachable from `(seed_x, seed_y)` using a non-recursive scanline span stack.
    ///
    /// # Arguments
    ///
    /// - `&[bool]` - Row-major binary foreground mask (`len == width * height`).
    /// - `usize` - Mask width in pixels.
    /// - `usize` - Mask height in pixels.
    /// - `usize` - Seed X pixel coordinate (out-of-bounds or background returns an all-`false` mask).
    /// - `usize` - Seed Y pixel coordinate.
    /// - `bool` - Use 8-connectivity when `true`, 4-connectivity when `false`.
    ///
    /// # Returns
    ///
    /// - `Result<Vec<bool>, String>` - Filled foreground component mask or dimension mismatch error.
    pub fn flood_fill_mask(
        mask: &[bool],
        width: usize,
        height: usize,
        seed_x: usize,
        seed_y: usize,
        eight_connected: bool,
    ) -> Result<Vec<bool>, String> {
        flood_fill_mask_inner(mask, width, height, seed_x, seed_y, eight_connected)
    }

    /// Compute a thread-local parallel histogram of finite scalar samples over `[min_val, max_val]`.
    ///
    /// # Arguments
    ///
    /// - `&[f32]` - Input scalar samples (non-finite values are skipped; finite values clamp to end bins).
    /// - `usize` - Number of histogram bins (`> 0`).
    /// - `f32` - Inclusive lower range bound.
    /// - `f32` - Inclusive upper range bound (`max_val > min_val`).
    ///
    /// # Returns
    ///
    /// - `Result<Vec<u64>, String>` - Bin counts summing to the number of finite samples, or parameter error.
    pub fn histogram_luma(
        plane: &[f32],
        bins: usize,
        min_val: f32,
        max_val: f32,
    ) -> Result<Vec<u64>, String> {
        histogram_luma_inner(plane, bins, min_val, max_val)
    }

    /// Compute fast parallel quantiles over arbitrary finite `f32` dynamic ranges via two-pass IEEE-754 radix histograms.
    ///
    /// # Arguments
    ///
    /// - `&[f32]` - Input scalar plane (non-finite samples ignored).
    /// - `&[f32]` - Requested quantile fractions in `[0, 1]`.
    ///
    /// # Returns
    ///
    /// - `Vec<f32>` - Estimated quantiles in input order (`0.0` when no finite samples exist).
    pub fn quantile_plane_fast(plane: &[f32], quantiles: &[f32]) -> Vec<f32> {
        quantile_plane_fast_inner(plane, quantiles)
    }

    /// Build a multi-scale Gaussian image pyramid using fused L2-strip 5-tap Burt-Adelson decimation.
    ///
    /// # Arguments
    ///
    /// - `&[f32]` - Row-major input scalar plane (`len == width * height`).
    /// - `usize` - Plane width in pixels.
    /// - `usize` - Plane height in pixels.
    /// - `usize` - Maximum number of pyramid levels to build (`0` returns empty).
    ///
    /// # Returns
    ///
    /// - `Result<Vec<(Vec<f32>, usize, usize)>, String>` - Pyramid levels `(plane, w, h)` ordered fine-to-coarse or error.
    pub fn build_gaussian_pyramid(
        plane: &[f32],
        width: usize,
        height: usize,
        levels: usize,
    ) -> Result<Vec<(Vec<f32>, usize, usize)>, String> {
        build_gaussian_pyramid_inner(plane, width, height, levels)
    }

    /// Build an exact-reconstruction multi-scale Laplacian image pyramid (`L_k = G_k - up(G_{k+1})`).
    ///
    /// # Arguments
    ///
    /// - `&[f32]` - Row-major input scalar plane (`len == width * height`).
    /// - `usize` - Plane width in pixels.
    /// - `usize` - Plane height in pixels.
    /// - `usize` - Maximum number of pyramid levels to build (`0` returns empty).
    ///
    /// # Returns
    ///
    /// - `Result<Vec<(Vec<f32>, usize, usize)>, String>` - Laplacian band planes `(plane, w, h)` ordered fine-to-coarse or error.
    pub fn build_laplacian_pyramid(
        plane: &[f32],
        width: usize,
        height: usize,
        levels: usize,
    ) -> Result<Vec<(Vec<f32>, usize, usize)>, String> {
        build_laplacian_pyramid_inner(plane, width, height, levels)
    }

    /// Reconstruct a fine scalar plane from a Laplacian pyramid bottom-up (`max_err < 1e-5`).
    ///
    /// # Arguments
    ///
    /// - `&[(Vec<f32>, usize, usize)]` - Laplacian pyramid levels ordered fine-to-coarse.
    ///
    /// # Returns
    ///
    /// - `Result<(Vec<f32>, usize, usize), String>` - Reconstructed `(plane, width, height)` or validation error.
    pub fn reconstruct_laplacian_pyramid(
        pyramid: &[(Vec<f32>, usize, usize)],
    ) -> Result<(Vec<f32>, usize, usize), String> {
        reconstruct_laplacian_pyramid_inner(pyramid)
    }

    /// Seamlessly blend two matching RGBA32F images across `levels` Laplacian pyramid bands with HDR overshoot clamping.
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - Base image selected where `mask == 0.0`.
    /// - `&Rgba32FImage` - Blend image selected where `mask == 1.0`.
    /// - `&[f32]` - Row-major blend weight mask in `[0, 1]` (`0.0` selects `img_a`, `1.0` selects `img_b`).
    /// - `usize` - Number of pyramid bands (`>= 1`).
    ///
    /// # Returns
    ///
    /// - `Result<Rgba32FImage, String>` - Seamlessly blended RGBA32F image or dimension error.
    pub fn multiband_blend_rgba(
        img_a: &Rgba32FImage,
        img_b: &Rgba32FImage,
        mask: &[f32],
        levels: usize,
    ) -> Result<Rgba32FImage, String> {
        multiband_blend_rgba_inner(img_a, img_b, mask, levels)
    }

    /// Estimate dense coarse-to-fine pyramidal Lucas-Kanade optical flow from `reference` to `target`.
    ///
    /// # Arguments
    ///
    /// - `&[f32]` - Row-major reference scalar plane (`len == width * height`).
    /// - `&[f32]` - Row-major target scalar plane (`len == width * height`).
    /// - `usize` - Plane width in pixels.
    /// - `usize` - Plane height in pixels.
    /// - `usize` - Number of Gaussian pyramid levels (`>= 1`).
    /// - `usize` - Local structure-tensor window half-width (`1..=32`).
    ///
    /// # Returns
    ///
    /// - `Result<FlowField, String>` - Dense flow field `(dx, dy)` satisfying `target(x + dx, y + dy) ~= reference(x, y)`.
    pub fn optical_flow_pyramidal(
        reference: &[f32],
        target: &[f32],
        width: usize,
        height: usize,
        levels: usize,
        window_radius: usize,
    ) -> Result<FlowField, String> {
        optical_flow_pyramidal_inner(reference, target, width, height, levels, window_radius)
    }

    /// Backward-warp an RGBA32F image by a dense [`FlowField`] using premultiplied Catmull-Rom bicubic sampling.
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - Source image to sample at `(x + dx, y + dy)`.
    /// - `&FlowField` - Matching dense optical flow field.
    ///
    /// # Returns
    ///
    /// - `Result<Rgba32FImage, String>` - Warped RGBA32F image or dimension error.
    pub fn warp_rgba_by_flow(
        image: &Rgba32FImage,
        flow: &FlowField,
    ) -> Result<Rgba32FImage, String> {
        warp_rgba_by_flow_inner(image, flow)
    }

    /// Compute fast O(N) sliding 9x9 luminance SSIM between two matching RGBA32F images (`1.0` when identical).
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - First linear RGBA32F image.
    /// - `&Rgba32FImage` - Second linear RGBA32F image of identical dimensions.
    ///
    /// # Returns
    ///
    /// - `Result<f32, String>` - Mean SSIM score in `[-1, 1]` or dimension error.
    pub fn ssim_rgba(img_a: &Rgba32FImage, img_b: &Rgba32FImage) -> Result<f32, String> {
        ssim_rgba_inner(img_a, img_b)
    }

    /// Compute single-pass parallel RGB PSNR in dB (`999.0` dB for identical images) with NaN/Inf sanitization.
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - First linear RGBA32F image.
    /// - `&Rgba32FImage` - Second linear RGBA32F image of identical dimensions.
    ///
    /// # Returns
    ///
    /// - `Result<f32, String>` - Finite PSNR in dB or dimension error.
    pub fn psnr_rgba(img_a: &Rgba32FImage, img_b: &Rgba32FImage) -> Result<f32, String> {
        psnr_rgba_inner(img_a, img_b)
    }

    /// Compute fast parallel `(mean, p95, max)` CIEDE2000 perceptual color difference statistics between two RGBA32F images.
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - First linear RGBA32F image.
    /// - `&Rgba32FImage` - Second linear RGBA32F image of identical dimensions.
    ///
    /// # Returns
    ///
    /// - `Result<(f32, f32, f32), String>` - Tuple `(mean_de, p95_de, max_de)` or dimension error.
    pub fn delta_e_2000_stats(
        img_a: &Rgba32FImage,
        img_b: &Rgba32FImage,
    ) -> Result<(f32, f32, f32), String> {
        delta_e_2000_stats_inner(img_a, img_b)
    }

    /// De-interleave RGBA pixels into planar R, G, B slices in parallel using 4-wide unrolled quads.
    ///
    /// # Arguments
    ///
    /// - `&[[f32; 4]]` - Source interleaved RGBA pixel slice.
    /// - `&mut [f32]` - Output planar red slice.
    /// - `&mut [f32]` - Output planar green slice.
    /// - `&mut [f32]` - Output planar blue slice.
    pub fn rgba_to_planar_rgb(rgba: &[[f32; 4]], r: &mut [f32], g: &mut [f32], b: &mut [f32]) {
        rgba_to_planar_rgb_inner(rgba, r, g, b);
    }

    /// Interleave planar R, G, B (and optional alpha) slices into RGBA pixels in parallel using 4-wide unrolled quads.
    ///
    /// # Arguments
    ///
    /// - `&[f32]` - Input planar red slice.
    /// - `&[f32]` - Input planar green slice.
    /// - `&[f32]` - Input planar blue slice.
    /// - `Option<&[f32]>` - Optional planar alpha slice (`1.0` when `None`).
    /// - `&mut [[f32; 4]]` - Output interleaved RGBA pixel slice.
    pub fn planar_rgb_to_rgba(
        r: &[f32],
        g: &[f32],
        b: &[f32],
        alpha: Option<&[f32]>,
        out: &mut [[f32; 4]],
    ) {
        planar_rgb_to_rgba_inner(r, g, b, alpha, out);
    }

    /// Premultiply RGBA pixels in place in parallel with branchless NaN/Inf/alpha-range clamping.
    ///
    /// # Arguments
    ///
    /// - `&mut [[f32; 4]]` - Mutable straight-alpha RGBA pixel slice converted to premultiplied alpha.
    pub fn premultiply_rgba_in_place(pixels: &mut [[f32; 4]]) {
        premultiply_rgba_in_place_inner(pixels);
    }

    /// Unpremultiply RGBA pixels in place in parallel with branchless zero-alpha and HDR saturation safety.
    ///
    /// # Arguments
    ///
    /// - `&mut [[f32; 4]]` - Mutable premultiplied RGBA pixel slice converted back to straight alpha.
    pub fn unpremultiply_rgba_in_place(pixels: &mut [[f32; 4]]) {
        unpremultiply_rgba_in_place_inner(pixels);
    }

    /// Filter a scalar plane with a branchless 19-comparison 3x3 sorting-network median (clamp-to-edge).
    ///
    /// # Arguments
    ///
    /// - `&[f32]` - Row-major input scalar plane (`width * height`).
    /// - `usize` - Plane width.
    /// - `usize` - Plane height.
    ///
    /// # Returns
    ///
    /// - `Result<Vec<f32>, String>` - Filtered scalar plane or dimension mismatch error.
    pub fn median_3x3_plane(
        plane: &[f32],
        width: usize,
        height: usize,
    ) -> Result<Vec<f32>, String> {
        median_3x3_plane_inner(plane, width, height)
    }

    /// Filter a scalar plane with a branchless column-merged exact 5x5 median network (clamp-to-edge).
    ///
    /// # Arguments
    ///
    /// - `&[f32]` - Row-major input scalar plane (`width * height`).
    /// - `usize` - Plane width.
    /// - `usize` - Plane height.
    ///
    /// # Returns
    ///
    /// - `Result<Vec<f32>, String>` - Filtered scalar plane or dimension mismatch error.
    pub fn median_5x5_plane(
        plane: &[f32],
        width: usize,
        height: usize,
    ) -> Result<Vec<f32>, String> {
        median_5x5_plane_inner(plane, width, height)
    }

    /// Enhance local contrast with parallel tiled Contrast Limited Adaptive Histogram Equalization (CLAHE).
    ///
    /// # Arguments
    ///
    /// - `&[f32]` - Row-major input scalar plane (`width * height`).
    /// - `usize` - Plane width.
    /// - `usize` - Plane height.
    /// - `(usize, usize)` - Tile grid `(tiles_x, tiles_y)` clamped to `1..=min(dim, 64)`.
    /// - `f32` - Relative histogram clip limit (`<= 1.0` yields identity, typical `2.0..=4.0`).
    ///
    /// # Returns
    ///
    /// - `Result<Vec<f32>, String>` - Contrast-enhanced scalar plane within input finite bounds or error.
    pub fn clahe_plane(
        plane: &[f32],
        width: usize,
        height: usize,
        tile_grid: (usize, usize),
        clip_limit: f32,
    ) -> Result<Vec<f32>, String> {
        clahe_plane_inner(plane, width, height, tile_grid, clip_limit)
    }

    /// Warp an RGBA32F image through a forward 3x3 projective homography (`dst = H * src`) with premultiplied Bilinear or Catmull-Rom filtering.
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - Source straight-alpha RGBA32F image.
    /// - `[[f64; 3]; 3]` - Forward 3x3 projective homography mapping source to destination pixels.
    /// - `u32` - Output width in pixels.
    /// - `u32` - Output height in pixels.
    /// - `bool` - When `true`, use Catmull-Rom bicubic filtering; otherwise use bilinear filtering.
    ///
    /// # Returns
    ///
    /// - `Result<Rgba32FImage, String>` - Warped RGBA32F image or validation/singularity error.
    pub fn warp_perspective_rgba(
        image: &Rgba32FImage,
        homography: [[f64; 3]; 3],
        out_width: u32,
        out_height: u32,
        bicubic: bool,
    ) -> Result<Rgba32FImage, String> {
        warp_perspective_rgba_inner(image, homography, out_width, out_height, bicubic)
    }

    /// Apply a Brown-Conrady radial and tangential lens-distortion warp with premultiplied Bilinear or Catmull-Rom filtering.
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - Source straight-alpha RGBA32F image.
    /// - `f64` - First radial distortion coefficient `k1`.
    /// - `f64` - Second radial distortion coefficient `k2`.
    /// - `f64` - Third radial distortion coefficient `k3`.
    /// - `f64` - First tangential (decentering) coefficient `p1`.
    /// - `f64` - Second tangential (decentering) coefficient `p2`.
    /// - `bool` - When `true`, use Catmull-Rom bicubic filtering; otherwise use bilinear filtering.
    ///
    /// # Returns
    ///
    /// - `Result<Rgba32FImage, String>` - Distorted/undistorted RGBA32F image or validation error.
    pub fn warp_lens_distortion_rgba(
        image: &Rgba32FImage,
        k1: f64,
        k2: f64,
        k3: f64,
        p1: f64,
        p2: f64,
        bicubic: bool,
    ) -> Result<Rgba32FImage, String> {
        warp_lens_distortion_rgba_inner(image, (k1, k2, k3, p1, p2), bicubic)
    }

    /// Seamlessly blend `source` into `target` inside `mask` via a V-cycle multi-grid Red-Black SOR Poisson solver.
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - Destination target image providing Dirichlet boundary values outside `mask`.
    /// - `&Rgba32FImage` - Source image providing the guidance gradient field inside `mask`.
    /// - `&[bool]` - Row-major edit domain mask (`len == width * height`).
    /// - `bool` - When `true`, select the larger-magnitude gradient between `target` and `source` per edge.
    ///
    /// # Returns
    ///
    /// - `Result<Rgba32FImage, String>` - Seamlessly blended RGBA32F image or dimension mismatch error.
    pub fn solve_poisson_blend_rgba(
        target: &Rgba32FImage,
        source: &Rgba32FImage,
        mask: &[bool],
        mixed_gradients: bool,
    ) -> Result<Rgba32FImage, String> {
        solve_poisson_blend_rgba_inner(target, source, mask, mixed_gradients)
    }
}
