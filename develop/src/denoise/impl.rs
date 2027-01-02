use super::*;

/// Inherent helpers for [`DenoiseMethod`].
impl DenoiseMethod {
    /// Return the stable snake_case key for this denoising method.
    ///
    /// # Returns
    ///
    /// - `&'static str` - Machine-readable key.
    pub fn key(self) -> &'static str {
        match self {
            Self::NonLocalMeans => KEY_NLM,
            Self::WaveletBayes => KEY_WAVELET,
            Self::GuidedFilter => KEY_GUIDED,
            Self::GaussianBilateral => KEY_BILATERAL,
        }
    }

    /// Parse a denoising method from its key name.
    ///
    /// # Arguments
    ///
    /// - `&str` - Method key.
    ///
    /// # Returns
    ///
    /// - `Option<DenoiseMethod>` - Parsed method when recognized.
    pub fn from_key(name: &str) -> Option<DenoiseMethod> {
        match name.trim().to_ascii_lowercase().as_str() {
            KEY_NLM => Some(Self::NonLocalMeans),
            KEY_WAVELET => Some(Self::WaveletBayes),
            KEY_GUIDED => Some(Self::GuidedFilter),
            KEY_BILATERAL => Some(Self::GaussianBilateral),
            _ => None,
        }
    }
}

/// Default balanced high-ISO denoising profile.
impl Default for DenoiseProfile {
    /// Construct a neutral zero-strength denoising profile.
    ///
    /// # Returns
    ///
    /// - `Self` - Neutral profile.
    fn default() -> Self {
        Self {
            method: DenoiseMethod::NonLocalMeans,
            luma_strength: 0.0,
            chroma_strength: 0.0,
            detail_preserve: 0.35,
            radius: 3,
        }
    }
}

/// Default neutral Unsharp Mask settings.
impl Default for UnsharpMask {
    /// Construct a neutral unsharp mask.
    ///
    /// # Returns
    ///
    /// - `Self` - Neutral sharpening configuration.
    fn default() -> Self {
        Self {
            amount: 0.0,
            radius: 2,
            threshold: 0.01,
        }
    }
}

/// Commercial denoising and sharpening extensions on [`Develop`].
impl Develop {
    /// Apply selectable multi-algorithm luminance and chrominance denoising in perceptual OKLab space.
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - Linear RGBA32F input image.
    /// - `&DenoiseProfile` - Algorithm, luma/chroma strengths, detail preservation, and radius.
    ///
    /// # Returns
    ///
    /// - `Rgba32FImage` - Denoised image preserving alpha.
    pub fn denoise_advanced(image: &Rgba32FImage, profile: &DenoiseProfile) -> Rgba32FImage {
        let raw_luma: f32 = profile.get_luma_strength();
        let raw_chroma: f32 = profile.get_chroma_strength();
        let luma_s: f32 = if raw_luma.is_finite() {
            raw_luma.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let chroma_s: f32 = if raw_chroma.is_finite() {
            raw_chroma.clamp(0.0, 1.0)
        } else {
            0.0
        };
        if image.width() == 0 || image.height() == 0 {
            return image.clone();
        }
        if luma_s <= 1.0e-5 && chroma_s <= 1.0e-5 {
            let mut clean: Rgba32FImage = image.clone();
            sanitize_image_rgb_nonfinite(&mut clean);
            return clean;
        }
        let dims: (u32, u32) = image.dimensions();
        let (orig_l, orig_a, orig_b): (Vec<f32>, Vec<f32>, Vec<f32>) = image_to_oklab_planes(image);
        let radius: u32 = profile.get_radius().clamp(1, MAX_DENOISE_RADIUS);
        let raw_detail: f32 = profile.get_detail_preserve();
        let detail: f32 = if raw_detail.is_finite() {
            raw_detail.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let method: DenoiseMethod = profile.get_method();
        let (mut new_l, (new_a, new_b)): (Vec<f32>, (Vec<f32>, Vec<f32>)) =
            if luma_s > 1.0e-5 && chroma_s <= 1.0e-5 {
                (
                    denoise_plane(&orig_l, dims, radius, method, luma_s, 0.14),
                    (Vec::new(), Vec::new()),
                )
            } else if chroma_s > 1.0e-5 && luma_s <= 1.0e-5 {
                (
                    Vec::new(),
                    join(
                        || denoise_plane(&orig_a, dims, radius, method, chroma_s, 0.10),
                        || denoise_plane(&orig_b, dims, radius, method, chroma_s, 0.10),
                    ),
                )
            } else {
                join(
                    || denoise_plane(&orig_l, dims, radius, method, luma_s, 0.14),
                    || {
                        join(
                            || denoise_plane(&orig_a, dims, radius, method, chroma_s, 0.10),
                            || denoise_plane(&orig_b, dims, radius, method, chroma_s, 0.10),
                        )
                    },
                )
            };
        let l_slice: &[f32] = if luma_s > 1.0e-5 {
            if detail > 0.0 {
                let keep: f32 = detail * 0.45;
                if new_l.len() < 262_144 {
                    for (dst, &src) in new_l.iter_mut().zip(orig_l.iter()) {
                        *dst = *dst + (src - *dst) * keep;
                    }
                } else {
                    new_l.par_iter_mut().zip(orig_l.par_iter()).for_each(
                        |(dst, &src): (&mut f32, &f32)| {
                            *dst = *dst + (src - *dst) * keep;
                        },
                    );
                }
            }
            &new_l
        } else {
            &orig_l
        };
        let a_slice: &[f32] = if chroma_s > 1.0e-5 { &new_a } else { &orig_a };
        let b_slice: &[f32] = if chroma_s > 1.0e-5 { &new_b } else { &orig_b };
        oklab_planes_to_image(image, l_slice, a_slice, b_slice)
    }

    /// Apply luminance-preserving Unsharp Mask with configurable amount, radius, and contrast threshold.
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - Linear RGBA32F input image.
    /// - `&UnsharpMask` - Sharpening amount, blur radius, and threshold.
    ///
    /// # Returns
    ///
    /// - `Rgba32FImage` - Sharpened image preserving alpha and hue.
    pub fn unsharp_mask(image: &Rgba32FImage, settings: &UnsharpMask) -> Rgba32FImage {
        let amount: f32 = settings.get_amount().clamp(0.0, 5.0);
        if image.width() == 0 || image.height() == 0 {
            return image.clone();
        }
        if amount <= 1.0e-5 {
            let mut clean: Rgba32FImage = image.clone();
            sanitize_image_rgb_nonfinite(&mut clean);
            return clean;
        }
        let (w, h): (u32, u32) = image.dimensions();
        let radius: u32 = settings.get_radius().clamp(1, 32);
        let threshold: f32 = settings.get_threshold().clamp(0.0, 1.0);
        let luma: Vec<f32> = luma_plane(image);
        let blurred: Vec<f32> = box_blur_plane(&luma, w, h, radius);
        let mut out: Rgba32FImage = image.clone();
        out.as_mut().par_chunks_exact_mut(4).enumerate().for_each(
            |(i, px): (usize, &mut [f32])| {
                let diff: f32 = luma[i] - blurred[i];
                if diff.abs() > threshold && luma[i] > EPSILON {
                    let excess: f32 = diff.signum() * (diff.abs() - threshold);
                    let target: f32 = (luma[i] + excess * amount).max(0.0);
                    let scale: f32 = (target / luma[i]).clamp(0.0, 4.0);
                    px[0] = sanitize_finite(sanitize_finite(px[0]).clamp(-1.0e12, 1.0e12) * scale);
                    px[1] = sanitize_finite(sanitize_finite(px[1]).clamp(-1.0e12, 1.0e12) * scale);
                    px[2] = sanitize_finite(sanitize_finite(px[2]).clamp(-1.0e12, 1.0e12) * scale);
                } else {
                    sanitize_rgb_nonfinite(px);
                }
            },
        );
        out
    }

    /// Apply a High-Pass detail sharpening pass blended in linear light.
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - Linear RGBA32F input image.
    /// - `u32` - High-pass radius in pixels (`1..=32`).
    /// - `f32` - Blending strength in `0..=2`.
    ///
    /// # Returns
    ///
    /// - `Rgba32FImage` - Detail-enhanced image preserving alpha.
    pub fn high_pass_sharpen(image: &Rgba32FImage, radius: u32, strength: f32) -> Rgba32FImage {
        let amt: f32 = strength.clamp(0.0, 2.0);
        if image.width() == 0 || image.height() == 0 {
            return image.clone();
        }
        if amt <= 1.0e-5 {
            let mut clean: Rgba32FImage = image.clone();
            sanitize_image_rgb_nonfinite(&mut clean);
            return clean;
        }
        let (w, h): (u32, u32) = image.dimensions();
        let r: u32 = radius.clamp(1, 32);
        let luma: Vec<f32> = luma_plane(image);
        let low: Vec<f32> = box_blur_plane(&luma, w, h, r);
        let mut out: Rgba32FImage = image.clone();
        out.as_mut().par_chunks_exact_mut(4).enumerate().for_each(
            |(i, px): (usize, &mut [f32])| {
                let hp: f32 = (luma[i] - low[i]) * amt;
                px[0] = sanitize_finite((sanitize_finite(px[0]) + hp).max(0.0));
                px[1] = sanitize_finite((sanitize_finite(px[1]) + hp).max(0.0));
                px[2] = sanitize_finite((sanitize_finite(px[2]) + hp).max(0.0));
            },
        );
        out
    }
}
