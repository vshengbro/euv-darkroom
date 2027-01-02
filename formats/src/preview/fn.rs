use super::*;

/// Compute 1D triangle resampling filter spans and normalized weights for parallel downscaling.
///
/// # Arguments
/// - `usize` - Source length along the axis.
/// - `usize` - Destination length along the axis.
///
/// # Returns
/// `Vec<(usize, Vec<f32>)>` - Starting source index and normalized weights per output coordinate.
fn triangle_taps(src_len: usize, dst_len: usize) -> Vec<(usize, Vec<f32>)> {
    let ratio: f32 = src_len as f32 / dst_len as f32;
    let support: f32 = ratio.max(1.0);
    let inv_support: f32 = 1.0 / support;
    let mut taps: Vec<(usize, Vec<f32>)> = Vec::with_capacity(dst_len);
    for dst in 0..dst_len {
        let center: f32 = (dst as f32 + 0.5) * ratio - 0.5;
        let left: usize = (center - support).ceil().max(0.0) as usize;
        let right: usize =
            ((center + support).floor() as isize).clamp(0, (src_len - 1) as isize) as usize;
        let start: usize = left.min(right);
        let mut weights: Vec<f32> = Vec::with_capacity(right - start + 1);
        let mut sum: f32 = 0.0;
        for src in start..=right {
            let dist: f32 = (src as f32 - center).abs() * inv_support;
            let weight: f32 = (1.0 - dist).max(0.0);
            weights.push(weight);
            sum += weight;
        }
        if sum > 0.0 {
            let inv_sum: f32 = 1.0 / sum;
            for weight in &mut weights {
                *weight *= inv_sum;
            }
        } else if let Some(first) = weights.first_mut() {
            *first = 1.0;
        }
        taps.push((start, weights));
    }
    taps
}

/// Downscale a linear RGBA32F image in parallel using a separable triangle filter directly to sRGB8.
///
/// # Arguments
/// - `&Rgba32FImage` - Source linear RGBA32F image.
/// - `u32` - Destination width.
/// - `u32` - Destination height.
///
/// # Returns
/// `RgbaImage` - Downscaled 8-bit sRGB RGBA preview.
pub(crate) fn parallel_triangle_preview(
    image: &Rgba32FImage,
    target_width: u32,
    target_height: u32,
) -> RgbaImage {
    let src_w: usize = image.width() as usize;
    let src_h: usize = image.height() as usize;
    let dst_w: usize = target_width as usize;
    let dst_h: usize = target_height as usize;
    let x_taps: Vec<(usize, Vec<f32>)> = triangle_taps(src_w, dst_w);
    let y_taps: Vec<(usize, Vec<f32>)> = triangle_taps(src_h, dst_h);
    let src_pixels: &[[f32; 4]] = image.as_raw().as_chunks::<4>().0;
    let mut temp: Vec<[f32; 4]> = vec![[0.0; 4]; src_h * dst_w];
    temp.par_chunks_exact_mut(dst_w).enumerate().for_each(
        |(y, dst_row): (usize, &mut [[f32; 4]])| {
            let src_row: &[[f32; 4]] = &src_pixels[y * src_w..(y + 1) * src_w];
            for (x, dst_px) in dst_row.iter_mut().enumerate() {
                let (start, weights): &(usize, Vec<f32>) = &x_taps[x];
                let mut acc: [f32; 4] = [0.0; 4];
                for (offset, &weight) in weights.iter().enumerate() {
                    let px: [f32; 4] = src_row[*start + offset];
                    acc[0] += px[0] * weight;
                    acc[1] += px[1] * weight;
                    acc[2] += px[2] * weight;
                    acc[3] += px[3] * weight;
                }
                *dst_px = acc;
            }
        },
    );
    let lut: &[u8] = linear_to_srgb_u8_lut();
    let lut_max: usize = SRGB_U16_LUT_LEN - 1;
    let mut out: Vec<u8> = vec![0; dst_w * dst_h * 4];
    out.par_chunks_exact_mut(dst_w * 4)
        .enumerate()
        .for_each(|(y, out_row): (usize, &mut [u8])| {
            let (start, weights): &(usize, Vec<f32>) = &y_taps[y];
            for x in 0..dst_w {
                let mut acc: [f32; 4] = [0.0; 4];
                for (offset, &weight) in weights.iter().enumerate() {
                    let px: [f32; 4] = temp[(*start + offset) * dst_w + x];
                    acc[0] += px[0] * weight;
                    acc[1] += px[1] * weight;
                    acc[2] += px[2] * weight;
                    acc[3] += px[3] * weight;
                }
                let base: usize = x * 4;
                out_row[base] = lut_srgb_u8(acc[0], lut, lut_max);
                out_row[base + 1] = lut_srgb_u8(acc[1], lut, lut_max);
                out_row[base + 2] = lut_srgb_u8(acc[2], lut, lut_max);
                out_row[base + 3] = (acc[3].clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
            }
        });
    RgbaImage::from_raw(target_width, target_height, out)
        .unwrap_or_else(|| RgbaImage::new(target_width, target_height))
}

/// Lookup one linear channel into a pre-fetched 65536-entry sRGB8 LUT.
///
/// # Arguments
/// - `f32` - Linear-light sample.
/// - `&[u8]` - 65536-entry linear-to-sRGB8 LUT.
/// - `usize` - Maximum valid LUT index.
///
/// # Returns
/// `u8` - Encoded sRGB8 byte.
fn lut_srgb_u8(value: f32, lut: &[u8], lut_max: usize) -> u8 {
    if value <= 0.0 || value.is_nan() {
        return 0;
    }
    if value >= 1.0 {
        return 255;
    }
    lut[((value * 65_535.0 + 0.5) as usize).min(lut_max)]
}
