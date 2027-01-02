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

    /// Estimate absolute temperature and tint for a neutral scene reference.
    ///
    /// A majority of the clipped 5 × 5 footprint must agree in both controls.
    /// The sample must be visible and above the black floor. Values over one
    /// remain valid; no assumption is made about the camera's clipping point.
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - Linear source before development and display mapping.
    /// - `u32` - Reference column in the original image.
    /// - `u32` - Reference row in the original image.
    ///
    /// # Returns
    ///
    /// - `Option<[f32; 2]>` - Temperature and tint in slider units or no usable correction.
    pub fn gray_card(image: &Rgba32FImage, x: u32, y: u32) -> Option<[f32; 2]> {
        neutral_gains(image.get_pixel_checked(x, y)?.0)?;
        let mut samples: [[f64; 2]; CARD_SIDE * CARD_SIDE] = [[0.0; 2]; CARD_SIDE * CARD_SIDE];
        let mut valid: usize = 0;
        let mut area: usize = 0;
        for row in
            y.saturating_sub(CARD_RADIUS)..=y.saturating_add(CARD_RADIUS).min(image.height() - 1)
        {
            for col in
                x.saturating_sub(CARD_RADIUS)..=x.saturating_add(CARD_RADIUS).min(image.width() - 1)
            {
                area += 1;
                if let Some(pair) = neutral_gains(image.get_pixel(col, row).0) {
                    samples[valid] = pair;
                    valid += 1;
                }
            }
        }
        if valid <= area / 2 {
            return None;
        }
        let reference: &mut [[f64; 2]] = &mut samples[..valid];
        let gains: [f64; 2] = [0, 1].map(|axis: usize| {
            reference.sort_unstable_by(|a: &[f64; 2], b: &[f64; 2]| a[axis].total_cmp(&b[axis]));
            (reference[(valid - 1) / 2][axis] + reference[valid / 2][axis]) * 0.5
        });
        let consistent: usize = reference
            .iter()
            .filter(|pair: &&[f64; 2]| {
                (pair[0] - gains[0]).abs() <= CARD_TOLERANCE
                    && (pair[1] - gains[1]).abs() <= CARD_TOLERANCE
            })
            .count();
        if consistent <= area / 2 {
            return None;
        }
        if gains
            .iter()
            .any(|v: &f64| v.abs() > f64::from(MAX_SIGNED + EPSILON))
        {
            return None;
        }
        Some(gains.map(|value: f64| (value as f32).clamp(MIN_SIGNED, MAX_SIGNED)))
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
        let repair: f32 = bounded(settings.get_hot_pixel(), 0.0, UNIT_MAX);
        if grade_is_neutral(settings) {
            let mut output: Rgba32FImage = image.clone();
            if repair > 0.0 {
                repair_hot_pixels(image, &mut output, repair);
            }
            return output;
        }
        let (w, h): (u32, u32) = image.dimensions();
        if w == 0 || h == 0 {
            return image.clone();
        }
        let params: GlobalDevelopParams = build_global_params(settings);
        let mut output: Rgba32FImage = if repair > 0.0 {
            let mut repaired: Rgba32FImage = image.clone();
            repair_hot_pixels(image, &mut repaired, repair);
            repaired
                .as_mut()
                .par_chunks_mut(4096 * 4)
                .for_each(|chunk: &mut [f32]| {
                    for pixel in chunk.as_chunks_mut::<4>().0 {
                        let copy: [f32; 4] = *pixel;
                        develop_global_pixel_into(&copy, pixel, &params);
                    }
                });
            repaired
        } else {
            let src_raw: &[f32] = image.as_raw();
            let mut dst_raw: Vec<f32> = vec![0.0; src_raw.len()];
            dst_raw
                .par_chunks_mut(4096 * 4)
                .zip(src_raw.par_chunks(4096 * 4))
                .for_each(|(dst_chunk, src_chunk): (&mut [f32], &[f32])| {
                    let dst_px: &mut [[f32; 4]] = dst_chunk.as_chunks_mut::<4>().0;
                    let src_px: &[[f32; 4]] = src_chunk.as_chunks::<4>().0;
                    for (dst, src) in dst_px.iter_mut().zip(src_px.iter()) {
                        develop_global_pixel_into(src, dst, &params);
                    }
                });
            Rgba32FImage::from_raw(w, h, dst_raw).unwrap_or_else(|| image.clone())
        };
        if settings.get_texture() != 0.0 {
            output = apply_texture(
                &output,
                bounded(settings.get_texture(), MIN_SIGNED, MAX_SIGNED),
            );
        }
        if settings.get_clarity() != 0.0 {
            output = apply_clarity(
                &output,
                bounded(settings.get_clarity(), MIN_SIGNED, MAX_SIGNED),
            );
        }
        if settings.get_dehaze() != 0.0 {
            output = apply_dehaze(
                &output,
                bounded(settings.get_dehaze(), MIN_SIGNED, MAX_SIGNED),
            );
        }
        if settings.get_denoise() != 0.0 {
            output = apply_denoise(&output, bounded(settings.get_denoise(), 0.0, UNIT_MAX));
        }
        if settings.get_chroma_noise() != 0.0 {
            output =
                apply_chroma_noise(&output, bounded(settings.get_chroma_noise(), 0.0, UNIT_MAX));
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
