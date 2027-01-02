use super::*;

/// Evaluate 2D polynomial basis monomials for degree `1..=3` at normalized coordinates `(x, y)` on the stack.
///
/// # Arguments
///
/// - `f64` - Normalized X coordinate.
/// - `f64` - Normalized Y coordinate.
/// - `u8` - Polynomial degree (`1..=3`).
///
/// # Returns
///
/// - `([f64; 10], usize)` - Stack-allocated basis vector and active term count (`3`, `6`, or `10`).
pub(crate) fn poly_basis_stack(x: f64, y: f64, degree: u8) -> ([f64; 10], usize) {
    let mut terms: [f64; 10] = [0.0; 10];
    terms[0] = 1.0;
    terms[1] = x;
    terms[2] = y;
    let mut count: usize = 3;
    if degree >= 2 {
        terms[3] = x * x;
        terms[4] = x * y;
        terms[5] = y * y;
        count = 6;
    }
    if degree >= 3 {
        terms[6] = x * x * x;
        terms[7] = x * x * y;
        terms[8] = x * y * y;
        terms[9] = y * y * y;
        count = 10;
    }
    (terms, count)
}

/// Solve a small symmetric positive-definite linear system `A x = b` via Gaussian elimination with partial pivoting.
///
/// # Arguments
///
/// - `Vec<Vec<f64>>` - Square coefficient matrix `A`.
/// - `Vec<f64>` - Right-hand side vector `b`.
///
/// # Returns
///
/// - `Option<Vec<f64>>` - Solution vector `x` when nonsingular.
pub(crate) fn solve_linear(mut a: Vec<Vec<f64>>, mut b: Vec<f64>) -> Option<Vec<f64>> {
    let n: usize = b.len();
    for col in 0..n {
        let mut pivot_row: usize = col;
        let mut max_val: f64 = a[col][col].abs();
        for (row, r_vals) in a.iter().enumerate().skip(col + 1) {
            let v: f64 = r_vals[col].abs();
            if v > max_val {
                max_val = v;
                pivot_row = row;
            }
        }
        if max_val <= 1.0e-12 || !max_val.is_finite() {
            return None;
        }
        a.swap(col, pivot_row);
        b.swap(col, pivot_row);
        let pivot: f64 = a[col][col];
        for row in col + 1..n {
            let factor: f64 = a[row][col] / pivot;
            b[row] -= factor * b[col];
            for k in col..n {
                let sub: f64 = factor * a[col][k];
                a[row][k] -= sub;
            }
        }
    }
    let mut x: Vec<f64> = vec![0.0; n];
    for i in (0..n).rev() {
        let mut sum: f64 = b[i];
        for k in i + 1..n {
            sum -= a[i][k] * x[k];
        }
        x[i] = sum / a[i][i];
        if !x[i].is_finite() {
            return None;
        }
    }
    Some(x)
}

/// Compute local Laplacian focus sharpness map for one linear frame.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Linear RGBA32F focal-plane frame.
/// - `u32` - Smoothing radius for focus-map regularization.
///
/// # Returns
///
/// - `Vec<f32>` - Smoothed per-pixel sharpness score.
pub(crate) fn focus_sharpness_map(image: &Rgba32FImage, smooth_radius: u32) -> Vec<f32> {
    let (w, h): (u32, u32) = image.dimensions();
    let luma: Vec<f32> = luma_plane(image);
    let wu: usize = w as usize;
    let hi: i32 = h as i32;
    let wi: i32 = w as i32;
    let mut lap: Vec<f32> = vec![0.0; luma.len()];
    lap.par_chunks_exact_mut(wu)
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
                let center: f32 = luma[mid + x_u];
                let d2x: f32 = (2.0 * center - luma[mid + lt] - luma[mid + rt]).abs();
                let d2y: f32 = (2.0 * center - luma[up + x_u] - luma[dn + x_u]).abs();
                *slot = d2x + d2y;
            }
        });
    box_blur_plane(&lap, w, h, smooth_radius.clamp(1, 16))
}

/// Evaluate circular angular distance weight for hue angle `h` against `[lo, hi]` with smooth feathering.
///
/// # Arguments
///
/// - `f32` - Pixel hue in degrees `[0, 360)`.
/// - `f32` - Lower bound hue in degrees.
/// - `f32` - Upper bound hue in degrees.
/// - `f32` - Smooth angular feather margin in degrees.
///
/// # Returns
///
/// - `f32` - Smooth membership weight in `[0, 1]`.
fn hue_range_weight(h: f32, lo: f32, hi: f32, feather: f32) -> f32 {
    let h_n: f32 = h.rem_euclid(360.0);
    let lo_n: f32 = lo.rem_euclid(360.0);
    let hi_n: f32 = hi.rem_euclid(360.0);
    let span: f32 = (hi_n - lo_n).rem_euclid(360.0);
    let rel: f32 = (h_n - lo_n).rem_euclid(360.0);
    if rel <= span {
        return 1.0;
    }
    let dist_hi: f32 = rel - span;
    let dist_lo: f32 = 360.0 - rel;
    let dist: f32 = dist_hi.min(dist_lo);
    1.0 - smoothstep(0.0, feather.max(1.0e-3), dist)
}

/// Apply edge-masked axial purple and green chromatic aberration defringing while preserving luminance and solid colored subjects.
///
/// # Arguments
///
/// - `&mut Rgba32FImage` - Linear RGBA32F image to defringe in place.
/// - `&LensCorrection` - Defringing strengths and hue ranges.
pub(crate) fn apply_axial_defringe(image: &mut Rgba32FImage, lens: &LensCorrection) {
    let purple_amt: f32 = clamp01(lens.get_defringe_purple_amount());
    let green_amt: f32 = clamp01(lens.get_defringe_green_amount());
    if purple_amt <= 1.0e-5 && green_amt <= 1.0e-5 {
        return;
    }
    let (w, h): (u32, u32) = image.dimensions();
    if w == 0 || h == 0 {
        return;
    }
    let luma: Vec<f32> = luma_plane(image);
    let local_min: Vec<f32> = extreme_filter_plane(&luma, w, h, 2, false);
    let local_max: Vec<f32> = extreme_filter_plane(&luma, w, h, 2, true);
    let [p_lo, p_hi]: [f32; 2] = lens.get_defringe_purple_hue();
    let [g_lo, g_hi]: [f32; 2] = lens.get_defringe_green_hue();
    image
        .as_mut()
        .par_chunks_exact_mut(4)
        .enumerate()
        .for_each(|(i, px): (usize, &mut [f32])| {
            if px[3] <= 0.0 {
                sanitize_rgb_nonfinite(px);
                return;
            }
            let contrast: f32 = local_max[i] - local_min[i];
            let edge_w: f32 = smoothstep(DEFRINGE_EDGE_LOW, DEFRINGE_EDGE_HIGH, contrast);
            if edge_w <= 1.0e-4 {
                sanitize_rgb_nonfinite(px);
                return;
            }
            let r: f32 = finite_nonnegative(px[0]).min(1.0e12);
            let g: f32 = finite_nonnegative(px[1]).min(1.0e12);
            let b: f32 = finite_nonnegative(px[2]).min(1.0e12);
            let scale: f32 = r.max(g).max(b).max(1.0);
            let srgb: [f32; 3] = [
                ColorMath::linear_to_srgb(r / scale),
                ColorMath::linear_to_srgb(g / scale),
                ColorMath::linear_to_srgb(b / scale),
            ];
            let [hue, sat, _]: [f32; 3] = ColorMath::rgb_to_hsl(srgb);
            if sat <= 0.08 {
                sanitize_rgb_nonfinite(px);
                return;
            }
            let w_p: f32 = if purple_amt > 1.0e-5 {
                hue_range_weight(hue, p_lo, p_hi, DEFRINGE_HUE_FEATHER_DEG) * purple_amt
            } else {
                0.0
            };
            let w_g: f32 = if green_amt > 1.0e-5 {
                hue_range_weight(hue, g_lo, g_hi, DEFRINGE_HUE_FEATHER_DEG) * green_amt
            } else {
                0.0
            };
            let strength: f32 = clamp01(w_p.max(w_g) * edge_w);
            if strength <= 1.0e-5 {
                sanitize_rgb_nonfinite(px);
                return;
            }
            let lum: f32 = luma[i].max(0.0);
            let keep: f32 = 1.0 - strength;
            px[0] = sanitize_finite(r * keep + lum * strength);
            px[1] = sanitize_finite(g * keep + lum * strength);
            px[2] = sanitize_finite(b * keep + lum * strength);
        });
}
