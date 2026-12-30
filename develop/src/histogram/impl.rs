use super::*;

/// Provides a public development operation.
impl Develop {
    /// Quantize one linear sample using the histogram transfer and endpoint rules.
    ///
    /// # Arguments
    ///
    /// - `[f32; 3]` - Unmapped linear RGB components.
    ///
    /// # Returns
    ///
    /// - `[u8; 3]` - Clipped sRGB display codes.
    pub fn display_rgb(rgb: [f32; 3]) -> [u8; 3] {
        rgb.map(|v: f32| display_bin(v) as u8)
    }

    /// Counts display-referred sRGB values in 256 bins per RGB channel.
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - Linear sRGB RGBA image; alpha is ignored.
    ///
    /// # Returns
    ///
    /// - `[[u32; 256]; 3]` - Display-bin counts. Values below zero count as black and HDR values count at 255.
    pub fn histogram(image: &Rgba32FImage) -> [[u32; 256]; 3] {
        Self::count_bins::<false>(image, false, None).0
    }

    /// Build the editor histogram without giving transparent margins a black peak.
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - Linear composite; every positive alpha contributes once.
    ///
    /// # Returns
    ///
    /// - `[[u32; 256]; 3]` - Display bins for covered pixels only.
    pub fn visible_histogram(image: &Rgba32FImage) -> [[u32; 256]; 3] {
        Self::count_bins::<false>(image, true, None).0
    }

    /// Measure the original RGB range alongside the whole-image display histogram.
    /// Display bins retain the semantics of [`Self::visible_histogram`]. The range
    /// ignores non-finite pixels and counts each covered sample exactly once.
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - Straight-alpha linear composite before display mapping.
    /// - `Option<&[f32]>` - Optional row-major selection, used only for the linear range.
    ///
    /// # Returns
    ///
    /// - `Result<([[u32; 256]; 3], LinearRange), String>` - Display bins and range, or invalid coverage.
    pub fn visible_levels(
        image: &Rgba32FImage,
        selection: Option<&[f32]>,
    ) -> Result<([[u32; 256]; 3], LinearRange), String> {
        if let Some(weights) = selection {
            let invalid: bool = weights.len() != image.width() as usize * image.height() as usize;
            if invalid {
                return Err(ERROR_LEVEL_WEIGHTS.into());
            }
            if weights
                .par_chunks(16384)
                .any(|part: &[f32]| part.iter().any(|v: &f32| !(0.0..=1.0).contains(v)))
            {
                return Err(ERROR_LEVEL_WEIGHTS.into());
            }
        }
        Ok(Self::count_bins::<true>(image, true, selection))
    }

    /// Select visible linear excursions without thresholding the quantized display.
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - Unmapped composite at its original resolution.
    /// - `RangeSide` - Strict lower or upper bound for any channel.
    ///
    /// # Returns
    ///
    /// - `Vec<f32>` - Row-major binary coverage, ready for intersection with a soft selection.
    pub fn range_mask(image: &Rgba32FImage, side: RangeSide) -> Vec<f32> {
        let size: usize = image.width() as usize * image.height() as usize;
        image.as_raw()[..size * 4]
            .as_chunks::<4>()
            .0
            .par_iter()
            .map(|pixel: &[f32; 4]| {
                let [below, above]: [bool; 2] = LinearRange::excursions(*pixel);
                f32::from(match side {
                    RangeSide::Below => below,
                    RangeSide::Above => above,
                })
            })
            .collect()
    }

    /// Collect independent block totals before the deterministic reduction.
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - Straight-alpha linear pixels.
    /// - `bool` - Exclude uncovered pixels from the display buckets.
    /// - `Option<&[f32]>` - Optional coverage for linear measurements.
    ///
    /// # Returns
    ///
    /// - `([[u32; 256]; 3], LinearRange)` - Display histogram and optional range counts.
    fn count_bins<const MEASURE: bool>(
        image: &Rgba32FImage,
        covered: bool,
        selection: Option<&[f32]>,
    ) -> ([[u32; 256]; 3], LinearRange) {
        let size: usize = image.width() as usize * image.height() as usize;
        let chunk: usize = size.div_ceil(rayon::current_num_threads() * 4).max(16384);
        let local: Vec<(Box<[[u32; 256]; 3]>, LinearRange)> = image.as_raw()[..size * 4]
            .as_chunks::<4>()
            .0
            .par_chunks(chunk)
            .enumerate()
            .map(|(block, pixels): (usize, &[[f32; 4]])| {
                let mut bins: Box<[[u32; 256]; 3]> = Box::new([[0; 256]; 3]);
                let mut range: LinearRange = LinearRange::default();
                for (i, pixel) in pixels.iter().enumerate() {
                    if covered && pixel[3] <= 0.0 {
                        continue;
                    }
                    for channel in 0..3 {
                        bins[channel][display_bin(pixel[channel])] += 1;
                    }
                    if MEASURE
                        && selection.is_none_or(|weights: &[f32]| weights[block * chunk + i] > 0.0)
                        && let Some((below, above)) = LinearRange::crossings(*pixel)
                    {
                        range.visible += 1;
                        for c in 0..3 {
                            range.below[c] += u64::from(below[c]);
                            range.above[c] += u64::from(above[c]);
                        }
                        range.shadows += u64::from(below.contains(&true));
                        range.highlights += u64::from(above.contains(&true));
                    }
                }
                (bins, range)
            })
            .collect();
        let mut counts: [[u32; 256]; 3] = [[0; 256]; 3];
        let mut total: LinearRange = LinearRange::default();
        for (partial, range) in local {
            for (bins, block) in counts.iter_mut().zip(partial.iter()) {
                for (value, increment) in bins.iter_mut().zip(block) {
                    *value += *increment;
                }
            }
            if MEASURE {
                total.visible += range.visible;
                total.shadows += range.shadows;
                total.highlights += range.highlights;
                for channel in 0..3 {
                    total.below[channel] += range.below[channel];
                    total.above[channel] += range.above[channel];
                }
            }
        }
        (counts, total)
    }
}

/// Linear range statistics for a single block.
impl LinearRange {
    /// Flag both sides of the linear display range before any preview transform.
    ///
    /// # Arguments
    ///
    /// - `[f32; 4]` - Straight-alpha linear RGBA sample from the composite.
    ///
    /// # Returns
    ///
    /// - `[bool; 2]` - Any RGB below zero, any above one. Uncovered or non-finite pixels flag neither.
    pub fn excursions(pixel: [f32; 4]) -> [bool; 2] {
        let Some((below, above)) = Self::crossings(pixel) else {
            return [false; 2];
        };
        [below.contains(&true), above.contains(&true)]
    }

    /// Classify the same unquantized samples for both readout and selection.
    ///
    /// # Arguments
    ///
    /// - `[f32; 4]` - Straight-alpha linear pixel.
    ///
    /// # Returns
    ///
    /// - `Option<([bool; 3], [bool; 3])>` - Lower and upper RGB flags for finite visible pixels.
    fn crossings(pixel: [f32; 4]) -> Option<([bool; 3], [bool; 3])> {
        if pixel[3] <= 0.0 || !pixel.into_iter().all(f32::is_finite) {
            return None;
        }
        let [r, g, b, _]: [f32; 4] = pixel;
        Some(([r < 0.0, g < 0.0, b < 0.0], [r > 1.0, g > 1.0, b > 1.0]))
    }
}
