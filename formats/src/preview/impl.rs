use super::*;

/// Inherent implementation of [`Formats`].
impl Formats {
    /// Create a proportional 8-bit sRGB preview without upscaling.
    ///
    /// # Arguments
    /// - `&Rgba32FImage` - Linear RGBA32F samples with straight alpha.
    /// - `u32` - Maximum output dimension; zero disables downscaling.
    ///
    /// # Returns
    /// `RgbaImage` - An unassociated 8-bit sRGB RGBA preview.
    pub fn preview(image: &Rgba32FImage, max_side: u32) -> RgbaImage {
        let (width, height): (u32, u32) = image.dimensions();
        if width == 0 || height == 0 {
            return RgbaImage::new(width, height);
        }
        let longest: u32 = width.max(height);
        if max_side == 0 || longest <= max_side {
            let bytes: Vec<u8> = to_srgb8(image);
            return RgbaImage::from_raw(width, height, bytes)
                .unwrap_or_else(|| RgbaImage::new(width, height));
        }
        let scale: f64 = f64::from(max_side) / f64::from(longest);
        let target_width: u32 = ((f64::from(width) * scale).round() as u32).max(1);
        let target_height: u32 = ((f64::from(height) * scale).round() as u32).max(1);
        parallel_triangle_preview(image, target_width, target_height)
    }
}
