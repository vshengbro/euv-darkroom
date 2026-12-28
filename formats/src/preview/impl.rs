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
        let longest: u32 = width.max(height);
        if max_side == 0 || longest <= max_side {
            return RgbaImage::from_fn(width, height, |x: u32, y: u32| {
                let pixel: &Rgba<f32> = image.get_pixel(x, y);
                Rgba([
                    linear_to_srgb_u8(pixel[0]),
                    linear_to_srgb_u8(pixel[1]),
                    linear_to_srgb_u8(pixel[2]),
                    (pixel[3].clamp(0.0, 1.0) * 255.0).round() as u8,
                ])
            });
        }
        let scale: f64 = f64::from(max_side) / f64::from(longest);
        let target_width: u32 = ((f64::from(width) * scale).round() as u32).max(1);
        let target_height: u32 = ((f64::from(height) * scale).round() as u32).max(1);
        let resized: Rgba32FImage = imageops::resize(
            image,
            target_width,
            target_height,
            imageops::FilterType::Triangle,
        );
        RgbaImage::from_fn(target_width, target_height, |x: u32, y: u32| {
            let pixel: &Rgba<f32> = resized.get_pixel(x, y);
            Rgba([
                linear_to_srgb_u8(pixel[0]),
                linear_to_srgb_u8(pixel[1]),
                linear_to_srgb_u8(pixel[2]),
                (pixel[3].clamp(0.0, 1.0) * 255.0).round() as u8,
            ])
        })
    }
}
