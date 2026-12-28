use super::*;

/// Provides a public development operation.
impl Develop {
    /// Stretches each RGB channel between robust 0.1% and 99.9% sample endpoints.
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - Linear sRGB RGBA image.
    ///
    /// # Returns
    ///
    /// - `Rgba32FImage` - A levels-normalized image with unchanged alpha. Constant channels are unchanged.
    pub fn auto_levels(image: &Rgba32FImage) -> Rgba32FImage {
        if image.width() == 0 || image.height() == 0 {
            return image.clone();
        }
        let ranges: [(f32, f32); 3] = level_ranges(image, false);
        let mut output: Rgba32FImage = image.clone();
        map_levels(&mut output, ranges, false);
        output
    }
}

/// Provides a public development operation.
impl Develop {
    /// Removes a smooth sky background using separable robust median models.
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - Linear sRGB RGBA astrophotography image.
    ///
    /// # Returns
    ///
    /// - `Rgba32FImage` - A background-subtracted image with unchanged alpha and no upper HDR clip.
    pub fn remove_gradient(image: &Rgba32FImage) -> Rgba32FImage {
        if image.width() == 0 || image.height() == 0 {
            return image.clone();
        }
        let width: usize = image.width() as usize;
        let height: usize = image.height() as usize;
        let radius: u32 = (height as f32 / GRADIENT_MODEL_DIVISOR).ceil() as u32;
        let horizontal_radius: u32 = (width as f32 / GRADIENT_MODEL_DIVISOR).ceil() as u32;
        let mut row_medians: [Vec<f32>; 3] = [Vec::new(), Vec::new(), Vec::new()];
        let mut column_medians: [Vec<f32>; 3] = [Vec::new(), Vec::new(), Vec::new()];
        let mut global_medians: [f32; 3] = [0.0; 3];
        for channel in 0..3 {
            for row in 0..height {
                let samples: Vec<f32> = (0..width)
                    .map(|column: usize| {
                        finite_nonnegative(image.as_raw()[(row * width + column) * 4 + channel])
                    })
                    .collect();
                row_medians[channel].push(median(&samples));
            }
            for column in 0..width {
                let samples: Vec<f32> = (0..height)
                    .map(|row: usize| {
                        finite_nonnegative(image.as_raw()[(row * width + column) * 4 + channel])
                    })
                    .collect();
                column_medians[channel].push(median(&samples));
            }
            global_medians[channel] = median(&row_medians[channel]);
        }
        let mut row_models: [Vec<f32>; 3] = [Vec::new(), Vec::new(), Vec::new()];
        let mut column_models: [Vec<f32>; 3] = [Vec::new(), Vec::new(), Vec::new()];
        for channel in 0..3 {
            row_models[channel] = if height <= radius.saturating_mul(4).saturating_add(1) as usize {
                row_medians[channel].clone()
            } else {
                box_blur_plane(
                    &row_medians[channel],
                    1,
                    image.height(),
                    radius.clamp(1, MAX_LOCAL_RADIUS),
                )
            };
            column_models[channel] =
                if width <= horizontal_radius.saturating_mul(4).saturating_add(1) as usize {
                    column_medians[channel].clone()
                } else {
                    box_blur_plane(
                        &column_medians[channel],
                        image.width(),
                        1,
                        horizontal_radius.clamp(1, MAX_LOCAL_RADIUS),
                    )
                };
        }
        let mut output: Rgba32FImage = image.clone();
        output
            .as_mut()
            .par_chunks_exact_mut(4)
            .enumerate()
            .for_each(|(index, pixel): (usize, &mut [f32])| {
                let row: usize = index / width;
                let column: usize = index % width;
                for channel in 0..3 {
                    let background: f32 = row_models[channel][row] + column_models[channel][column]
                        - global_medians[channel];
                    pixel[channel] = finite_nonnegative(pixel[channel] - background);
                }
            });
        output
    }
}
