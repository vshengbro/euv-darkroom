use super::*;

/// Provides a public development operation.
impl Develop {
    /// Stretches a disposable linear display image in place between robust channel endpoints.
    ///
    /// # Arguments
    ///
    /// - `&mut Rgba32FImage` - Disposable linear RGBA display image; never original pixels.
    /// - `bool` - Whether automatic HDR detection gates the stretch.
    ///
    /// # Returns
    ///
    /// - `bool` - Whether the display stretch control is active.
    pub fn stretch_display(image: &mut Rgba32FImage, automatic: bool) -> bool {
        if image.width() == 0 || image.height() == 0 {
            return !automatic;
        }
        if automatic && !detect_display_counts(image) {
            return false;
        }
        let ranges: [(f32, f32); 3] = level_ranges(image, true);
        if !ranges
            .iter()
            .any(|&(low, high): &(f32, f32)| high - low > EPSILON)
        {
            return !automatic;
        }
        map_levels(image, ranges, true);
        true
    }

    /// Develops a scene-referred linear sRGB image without clipping HDR values.
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - Linear RGBA image; channel order is R, G, B, A.
    /// - `&Adjustments` - Signed creative controls; zero values are neutral.
    ///
    /// # Returns
    ///
    /// - `Rgba32FImage` - A newly allocated image with its original alpha channel.
    pub fn develop(image: &Rgba32FImage, settings: &Adjustments) -> Rgba32FImage {
        if is_neutral(settings) {
            return image.clone();
        }
        let exposure_gain: f32 =
            bounded(settings.get_exposure(), MIN_EXPOSURE_EV, MAX_EXPOSURE_EV).exp2();
        let mut output: Rgba32FImage = image.clone();
        output
            .as_mut()
            .par_chunks_exact_mut(4)
            .for_each(|pixel: &mut [f32]| develop_global_pixel(pixel, settings, exposure_gain));
        if image.width() == 0 || image.height() == 0 {
            return output;
        }
        if settings.get_clarity() != 0.0 {
            output = apply_clarity(
                &output,
                bounded(settings.get_clarity(), MIN_SIGNED, MAX_SIGNED),
            );
        }
        if settings.get_dehaze() != 0.0 {
            output = apply_dehaze(&output, bounded(settings.get_dehaze(), 0.0, UNIT_MAX));
        }
        if settings.get_denoise() != 0.0 {
            output = apply_denoise(&output, bounded(settings.get_denoise(), 0.0, UNIT_MAX));
        }
        if settings.get_sharpen() != 0.0 {
            output = apply_sharpen(&output, bounded(settings.get_sharpen(), 0.0, UNIT_MAX));
        }
        if settings.get_vignette() != 0.0 || settings.get_gradient() != 0.0 {
            output = apply_optics(
                &output,
                bounded(settings.get_vignette(), 0.0, UNIT_MAX),
                bounded(settings.get_gradient(), 0.0, UNIT_MAX),
            );
        }
        output
    }
}
