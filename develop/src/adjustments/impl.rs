use super::*;

/// Converts an ordered control array into adjustments.
impl From<[f32; 17]> for Adjustments {
    /// Builds controls from their canonical ordered representation.
    ///
    /// # Arguments
    ///
    /// - `[f32; 17]` - Exposure, contrast, highlights, shadows, whites, blacks, temperature, tint, saturation, vibrance, clarity, dehaze, vignette, sharpen, denoise, stretch, and gradient.
    ///
    /// # Returns
    ///
    /// - `Self` - Controls initialized with the supplied values.
    fn from(values: [f32; 17]) -> Self {
        Self {
            exposure: values[0],
            contrast: values[1],
            highlights: values[2],
            shadows: values[3],
            whites: values[4],
            blacks: values[5],
            temperature: values[6],
            tint: values[7],
            saturation: values[8],
            vibrance: values[9],
            clarity: values[10],
            dehaze: values[11],
            vignette: values[12],
            sharpen: values[13],
            denoise: values[14],
            stretch: values[15],
            gradient: values[16],
        }
    }
}
