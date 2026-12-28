use super::*;

/// Implements the `median` operation on [`Develop`].
///
/// # Arguments
///
/// - `&[f32]` - Shared reference to a `[f32]`.
///
/// # Returns
///
/// - `f32` - A 32-bit float.
pub(crate) fn median(samples: &[f32]) -> f32 {
    let mut sorted: Vec<f32> = samples.to_vec();
    sorted.sort_unstable_by(|left: &f32, right: &f32| left.total_cmp(right));
    let middle: usize = sorted.len() / 2;
    if sorted.len().is_multiple_of(2) {
        (sorted[middle - 1] + sorted[middle]) * 0.5
    } else {
        sorted[middle]
    }
}

/// Size of one sampling block in pixels. A partial last block also contributes once.
///
/// # Arguments
///
/// - `usize` - Pixel count.
///
/// # Returns
///
/// - `usize` - Minimum block length that bounds the total sample count.
pub(crate) fn level_block_size(pixel_count: usize) -> usize {
    pixel_count.div_ceil(MAX_LEVEL_SAMPLES).max(1)
}

/// Pick one pixel per block, varying the phase to avoid locking onto one
/// column or one phase of a repeating sensor pattern. The integer mapping is
/// identical on native and WebAssembly, including the final short block.
///
/// # Arguments
///
/// - `usize` - Zero-based block ordinal.
/// - `&[f32]` - Nonempty block of interleaved RGBA pixels.
///
/// # Returns
///
/// - `&[f32]` - The same RGBA sample for detection and all channel quantiles.
pub(crate) fn level_pixel(ordinal: usize, block: &[f32]) -> &[f32] {
    if block.len() == 4 {
        return block;
    }
    let phase: u32 = (ordinal as u32).wrapping_mul(0x9e37_79b9);
    let jitter: u32 = (phase ^ (phase >> 16)).wrapping_mul(0x85eb_ca6b);
    let offset: usize = ((u128::from(jitter) * (block.len() / 4) as u128) >> 32) as usize;
    &block[offset * 4..offset * 4 + 4]
}

/// Measure robust RGB endpoints, reusing one sample buffer. Identical sampled
/// channels need only one selection pass, even for a very large mono exposure.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Linear image to measure.
/// - `bool` - Ignore nonpositive or undefined alpha for display mapping.
///
/// # Returns
///
/// - `[(f32, f32); 3]` - Black and white points per channel; zero spans if empty.
pub(crate) fn level_ranges(image: &Rgba32FImage, visible_only: bool) -> [(f32, f32); 3] {
    let pixel_count: usize = image.width() as usize * image.height() as usize;
    let size: usize = level_block_size(pixel_count);
    let pixels: &[f32] = &image.as_raw()[..pixel_count * 4];
    let mut samples: Vec<f32> = Vec::with_capacity(pixel_count.div_ceil(size));
    let mut ranges: [(f32, f32); 3] = [(0.0, 0.0); 3];
    let mut mono: bool = true;
    for channel in 0..3 {
        samples.clear();
        for (ordinal, block) in pixels.chunks(size * 4).enumerate() {
            let pixel: &[f32] = level_pixel(ordinal, block);
            if visible_only && (pixel[3] <= 0.0 || pixel[3].is_nan()) {
                continue;
            }
            mono = mono && pixel[0] == pixel[1] && pixel[0] == pixel[2];
            samples.push(finite_nonnegative(pixel[channel]));
        }
        if samples.is_empty() {
            return ranges;
        }
        ranges[channel] = level_endpoints(&mut samples);
        if mono {
            return [ranges[channel]; 3];
        }
    }
    ranges
}

/// Map the requested channel spans without touching alpha or clipping HDR peaks.
///
/// # Arguments
///
/// - `&mut Rgba32FImage` - Destination linear pixels.
/// - `[(f32, f32); 3]` - Independent channel black and white points.
/// - `bool` - Leave hidden RGB unchanged for display-only processing.
pub(crate) fn map_levels(image: &mut Rgba32FImage, ranges: [(f32, f32); 3], visible_only: bool) {
    image
        .as_mut()
        .par_chunks_exact_mut(4)
        .for_each(|pixel: &mut [f32]| {
            if visible_only && (pixel[3] <= 0.0 || pixel[3].is_nan()) {
                return;
            }
            for channel in 0..3 {
                let (black, white): (f32, f32) = ranges[channel];
                let span: f32 = white - black;
                if span > EPSILON {
                    let value: f32 = (finite_nonnegative(pixel[channel]) - black) / span;
                    pixel[channel] = finite_nonnegative(value);
                }
            }
        });
}

/// Implements the `level_endpoints` operation on [`Develop`].
///
/// # Arguments
///
/// - `&mut [f32]` - Mutable channel samples reordered during selection.
///
/// # Returns
///
/// - `(f32, f32)` - Robust 0.1% and 99.9% endpoints.
fn level_endpoints(samples: &mut [f32]) -> (f32, f32) {
    let low_index: usize =
        ((samples.len() as f32 * LEVEL_LOW_CLIP).floor() as usize).min(samples.len() - 1);
    let high_index: usize = ((samples.len() as f32 * LEVEL_HIGH_CLIP).ceil() as usize)
        .min(samples.len())
        .saturating_sub(1);
    samples.select_nth_unstable_by(low_index, |left: &f32, right: &f32| left.total_cmp(right));
    let black: f32 = samples[low_index];
    samples.select_nth_unstable_by(high_index, |left: &f32, right: &f32| left.total_cmp(right));
    (black, samples[high_index])
}
