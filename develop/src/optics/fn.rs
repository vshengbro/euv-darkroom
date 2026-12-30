use super::*;

/// Evaluate 2D polynomial basis monomials for degree `1..=3` at normalized coordinates `(x, y)` in `[-1, 1]`.
///
/// # Arguments
///
/// - `f64` - Normalized X coordinate.
/// - `f64` - Normalized Y coordinate.
/// - `u8` - Polynomial degree (`1..=3`).
///
/// # Returns
///
/// - `Vec<f64>` - Basis vector of length 3, 6, or 10.
pub(crate) fn poly_basis(x: f64, y: f64, degree: u8) -> Vec<f64> {
    let mut terms: Vec<f64> = Vec::with_capacity(10);
    terms.push(1.0);
    terms.push(x);
    terms.push(y);
    if degree >= 2 {
        terms.push(x * x);
        terms.push(x * y);
        terms.push(y * y);
    }
    if degree >= 3 {
        terms.push(x * x * x);
        terms.push(x * x * y);
        terms.push(x * y * y);
        terms.push(y * y * y);
    }
    terms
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
