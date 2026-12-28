use super::*;

/// Provides a public development operation.
impl Develop {
    /// Calibrates linear astrophotography frames with bias, dark, and flat frames.
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - Scene-referred linear light frame.
    /// - `Option<&Rgba32FImage>` - Optional dark frame exposed for the same integration time.
    /// - `Option<&Rgba32FImage>` - Optional flat frame; division is by `flat - bias`.
    /// - `Option<&Rgba32FImage>` - Optional bias/offset frame.
    ///
    /// # Returns
    ///
    /// - `Result<Rgba32FImage, String>` - A calibrated image with HDR values retained and negative results clamped to zero. The light frame's alpha channel is preserved.
    ///
    /// # Errors
    /// Returns an error for empty, mismatched, non-finite, or non-invertible flat frames.
    pub fn calibrate(
        light: &Rgba32FImage,
        dark: Option<&Rgba32FImage>,
        flat: Option<&Rgba32FImage>,
        bias: Option<&Rgba32FImage>,
    ) -> Result<Rgba32FImage, String> {
        validate_frame(light, None)?;
        let dimensions: (u32, u32) = light.dimensions();
        if let Some(frame) = dark {
            validate_frame(frame, Some(dimensions))?;
        }
        if let Some(frame) = flat {
            validate_frame(frame, Some(dimensions))?;
        }
        if let Some(frame) = bias {
            validate_frame(frame, Some(dimensions))?;
        }
        if dark.is_none() && flat.is_none() && bias.is_none() {
            return Ok(light.clone());
        }
        if let Some(frame) = flat {
            for (index, pixel) in frame.as_raw().as_chunks::<4>().0.iter().enumerate() {
                let column: u32 = (index as u32) % frame.width();
                let row: u32 = (index as u32) / frame.width();
                let bias_pixel: &[f32] = bias.map_or(&[0.0; 4], |frame: &Rgba32FImage| {
                    frame.get_pixel(column, row).0.as_slice()
                });
                for channel in 0..3 {
                    let denominator: f32 = pixel[channel] - bias_pixel[channel];
                    if !denominator.is_finite() || denominator <= EPSILON {
                        return Err(String::from(ERROR_FLAT));
                    }
                }
            }
        }
        let mut output: Rgba32FImage = light.clone();
        output
            .as_mut()
            .par_chunks_exact_mut(4)
            .enumerate()
            .for_each(|(index, pixel): (usize, &mut [f32])| {
                let column: u32 = (index as u32) % light.width();
                let row: u32 = (index as u32) / light.width();
                let bias_pixel: &[f32] = bias.map_or(&[0.0; 4], |frame: &Rgba32FImage| {
                    frame.get_pixel(column, row).0.as_slice()
                });
                let dark_pixel: &[f32] = dark.map_or(&[0.0; 4], |frame: &Rgba32FImage| {
                    frame.get_pixel(column, row).0.as_slice()
                });
                let flat_pixel: &[f32] = flat.map_or(&[0.0; 4], |frame: &Rgba32FImage| {
                    frame.get_pixel(column, row).0.as_slice()
                });
                for channel in 0..3 {
                    let mut value: f32 = pixel[channel] - bias_pixel[channel];
                    if dark.is_some() {
                        value -= dark_pixel[channel] - bias_pixel[channel];
                    }
                    if flat.is_some() {
                        value /= flat_pixel[channel] - bias_pixel[channel];
                    }
                    pixel[channel] = finite_nonnegative(value);
                }
            });
        Ok(output)
    }
}
