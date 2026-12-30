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
        if image.width() == 0 || image.height() == 0 {
            return Err(ERROR_EMPTY_IMAGE.to_owned());
        }
        let raw: &[f32] = image.as_raw();
        let valid: bool = raw.as_chunks::<4>().0.iter().all(|px: &[f32; 4]| {
            px[0].is_finite()
                && px[1].is_finite()
                && px[2].is_finite()
                && px[3].is_finite()
                && (0.0..=1.0).contains(&px[3])
        });
        if !valid {
            let has_non_finite: bool = raw.iter().any(|v: &f32| !v.is_finite());
            return Err(if has_non_finite {
                ERROR_NON_FINITE_PIXEL.to_owned()
            } else {
                ERROR_ALPHA_RANGE.to_owned()
            });
        }
        Ok(())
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
}
