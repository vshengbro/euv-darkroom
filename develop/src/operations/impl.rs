use super::*;

/// Provides a public development operation.
impl Develop {
    /// Reduces star-like luminance peaks while retaining extended nebulosity.
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - Linear sRGB RGBA image.
    /// - `f32` - Reduction strength in `0..1`; zero is identity.
    /// - `f32` - Relative high-pass threshold in `0..1`.
    ///
    /// # Returns
    ///
    /// - `Rgba32FImage` - A star-reduced image with unchanged alpha and no upper HDR clip.
    pub fn reduce_stars(image: &Rgba32FImage, amount: f32, threshold: f32) -> Rgba32FImage {
        let strength: f32 = bounded(amount, 0.0, UNIT_MAX);
        if strength == 0.0 || image.width() == 0 || image.height() == 0 {
            return image.clone();
        }
        let cutoff: f32 = bounded(threshold, 0.0, UNIT_MAX);
        let plane: Vec<f32> = luma_plane(image);
        let blurred: Vec<f32> = box_blur_plane(&plane, image.width(), image.height(), 1);
        let mut output: Rgba32FImage = image.clone();
        output
            .as_mut()
            .par_chunks_exact_mut(4)
            .enumerate()
            .for_each(|(index, pixel): (usize, &mut [f32])| {
                let luma: f32 = plane[index];
                let highpass: f32 = (luma - blurred[index]).max(0.0);
                let relative: f32 = highpass / (luma + EPSILON);
                let mask: f32 = smoothstep(cutoff, (cutoff * 4.0).max(cutoff + EPSILON), relative);
                let target: f32 = (luma - strength * mask * highpass).max(0.0);
                if luma > EPSILON {
                    scale_rgb(pixel, target / luma);
                } else {
                    scale_rgb(pixel, 0.0);
                }
            });
        output
    }
}

/// Provides a public development operation.
impl Develop {
    /// Fuses aligned linear exposures using well-exposedness, contrast, and color weights.
    ///
    /// # Arguments
    ///
    /// - `&[&Rgba32FImage]` - Non-empty, same-sized linear sRGB RGBA exposures.
    ///
    /// # Returns
    ///
    /// - `Result<Rgba32FImage, String>` - A fused HDR image. Alpha is copied from the first exposure.
    ///
    /// # Errors
    /// Returns an error for an empty list, empty/mismatched frames, or non-finite RGB data.
    pub fn exposure_fusion(images: &[&Rgba32FImage]) -> Result<Rgba32FImage, String> {
        if images.is_empty() {
            return Err(String::from(ERROR_EMPTY_EXPOSURES));
        }
        let first: &Rgba32FImage = images[0];
        if first.width() == 0 || first.height() == 0 {
            return Err(String::from(ERROR_EMPTY_IMAGE));
        }
        for image in images {
            if image.dimensions() != first.dimensions() {
                return Err(String::from(ERROR_DIMENSIONS));
            }
            if image
                .as_raw()
                .as_chunks::<4>()
                .0
                .iter()
                .any(|pixel: &[f32; 4]| pixel[..3].iter().any(|value: &f32| !value.is_finite()))
            {
                return Err(String::from(ERROR_NONFINITE));
            }
        }
        if images.len() == 1 {
            return Ok((*first).clone());
        }
        let weights: Vec<Vec<f32>> = images
            .iter()
            .map(|image: &&Rgba32FImage| fusion_weights(image))
            .collect();
        let mut output: Rgba32FImage = (*first).clone();
        output
            .as_mut()
            .par_chunks_exact_mut(4)
            .enumerate()
            .for_each(|(index, pixel): (usize, &mut [f32])| {
                let mut sums: [f32; 3] = [0.0; 3];
                let mut total: f32 = 0.0;
                for (image_index, image) in images.iter().enumerate() {
                    let weight: f32 = weights[image_index][index];
                    total += weight;
                    for (channel, sum) in sums.iter_mut().enumerate() {
                        *sum += image.as_raw()[index * 4 + channel] * weight;
                    }
                }
                for (channel, value) in pixel.iter_mut().take(3).enumerate() {
                    *value = if total > EPSILON {
                        finite_nonnegative(sums[channel] / total)
                    } else {
                        0.0
                    };
                }
            });
        Ok(output)
    }
}
