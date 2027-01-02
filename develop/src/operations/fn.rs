use super::*;

/// Compute per-pixel Mertens quality weights (well-exposedness, local Laplacian contrast, and RGB saturation).
///
/// # Arguments
///
/// - `&Rgba32FImage` - Linear sRGB RGBA32F exposure frame.
///
/// # Returns
///
/// - `Vec<f32>` - Strictly positive per-pixel Mertens quality weights.
pub(crate) fn fusion_weights(image: &Rgba32FImage) -> Vec<f32> {
    let (w, h): (u32, u32) = image.dimensions();
    let wu: usize = w as usize;
    let hi: i32 = h as i32;
    let wi: i32 = w as i32;
    let raw_luma: Vec<f32> = luma_plane(image);
    let plane: Vec<f32> = raw_luma
        .par_iter()
        .map(|&v: &f32| ColorMath::linear_to_srgb(v.clamp(0.0, 1.0)))
        .collect();
    let raw: &[[f32; 4]] = &image.as_raw().as_chunks::<4>().0[..wu * h as usize];
    let mut weights: Vec<f32> = vec![0.0; wu * h as usize];
    weights
        .par_chunks_exact_mut(wu)
        .enumerate()
        .for_each(|(y_u, row): (usize, &mut [f32])| {
            let y: i32 = y_u as i32;
            let up: usize = (y - 1).max(0) as usize * wu;
            let dn: usize = (y + 1).min(hi - 1) as usize * wu;
            let mid: usize = y_u * wu;
            for (x_u, slot) in row.iter_mut().enumerate() {
                let x: i32 = x_u as i32;
                let lt: usize = (x - 1).max(0) as usize;
                let rt: usize = (x + 1).min(wi - 1) as usize;
                let idx: usize = mid + x_u;
                let center: f32 = plane[idx];
                let contrast: f32 = (4.0 * center
                    - plane[up + x_u]
                    - plane[dn + x_u]
                    - plane[mid + lt]
                    - plane[mid + rt])
                    .abs();
                let pixel: &[f32; 4] = &raw[idx];
                let r: f32 = finite_nonnegative(pixel[0]);
                let g: f32 = finite_nonnegative(pixel[1]);
                let b: f32 = finite_nonnegative(pixel[2]);
                let sr: f32 = ColorMath::linear_to_srgb(r.min(1.0));
                let sg: f32 = ColorMath::linear_to_srgb(g.min(1.0));
                let sb: f32 = ColorMath::linear_to_srgb(b.min(1.0));
                let er: f32 = if r > 1.0 {
                    (-0.5 * ((r - 0.5) / 0.35).powi(2)).exp()
                } else {
                    (-0.5 * ((sr - 0.5) / 0.2).powi(2)).exp()
                };
                let eg: f32 = if g > 1.0 {
                    (-0.5 * ((g - 0.5) / 0.35).powi(2)).exp()
                } else {
                    (-0.5 * ((sg - 0.5) / 0.2).powi(2)).exp()
                };
                let eb: f32 = if b > 1.0 {
                    (-0.5 * ((b - 0.5) / 0.35).powi(2)).exp()
                } else {
                    (-0.5 * ((sb - 0.5) / 0.2).powi(2)).exp()
                };
                let well_exposed: f32 = (er * eg * eb).cbrt().max(1.0e-4);
                let mean: f32 = (r + g + b) * (1.0 / 3.0);
                let sat: f32 = (((r - mean).powi(2) + (g - mean).powi(2) + (b - mean).powi(2))
                    * (1.0 / 3.0))
                    .sqrt();
                *slot = (well_exposed * (contrast + 0.05) * (sat + 0.05)).max(1.0e-6);
            }
        });
    weights
}
