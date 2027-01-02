use super::*;

/// Compute Fritsch-Carlson monotonic cubic Hermite tangents for sorted knots in `f64`.
///
/// # Arguments
///
/// - `&[[f32; 2]]` - Sorted knots with strictly increasing X coordinates (length >= 2).
///
/// # Returns
///
/// - `Vec<f64>` - Per-knot monotonic Hermite derivatives `m_k`.
pub(crate) fn fritsch_carlson_tangents(knots: &[[f32; 2]]) -> Vec<f64> {
    let n: usize = knots.len();
    if n < 2 {
        return vec![0.0; n];
    }
    let segs: usize = n - 1;
    let mut h: Vec<f64> = Vec::with_capacity(segs);
    let mut delta: Vec<f64> = Vec::with_capacity(segs);
    for k in 0..segs {
        let hk: f64 = f64::from(knots[k + 1][0]) - f64::from(knots[k][0]);
        let dk: f64 = if hk > 1.0e-12 {
            (f64::from(knots[k + 1][1]) - f64::from(knots[k][1])) / hk
        } else {
            0.0
        };
        h.push(hk);
        delta.push(dk);
    }
    let mut m: Vec<f64> = vec![0.0; n];
    m[0] = delta[0];
    m[n - 1] = delta[segs - 1];
    for k in 1..segs {
        let d_prev: f64 = delta[k - 1];
        let d_next: f64 = delta[k];
        if d_prev * d_next <= 0.0 {
            m[k] = 0.0;
        } else {
            let w1: f64 = 2.0 * h[k] + h[k - 1];
            let w2: f64 = h[k] + 2.0 * h[k - 1];
            m[k] = (w1 + w2) / (w1 / d_prev + w2 / d_next);
        }
    }
    for k in 0..segs {
        let dk: f64 = delta[k];
        if dk.abs() <= 1.0e-12 {
            m[k] = 0.0;
            m[k + 1] = 0.0;
        } else {
            let mut alpha: f64 = m[k] / dk;
            let mut beta: f64 = m[k + 1] / dk;
            if alpha < 0.0 {
                m[k] = 0.0;
                alpha = 0.0;
            }
            if beta < 0.0 {
                m[k + 1] = 0.0;
                beta = 0.0;
            }
            let norm2: f64 = alpha * alpha + beta * beta;
            if norm2 > 9.0 {
                let tau: f64 = 3.0 / norm2.sqrt();
                m[k] = tau * alpha * dk;
                m[k + 1] = tau * beta * dk;
            }
        }
    }
    m
}

/// Evaluate a Fritsch-Carlson cubic Hermite spline with exact stored knot bit preservation.
///
/// # Arguments
///
/// - `&[[f32; 2]]` - Sorted knots.
/// - `&[f64]` - Precomputed monotonic tangents.
/// - `f32` - Input sample `x`.
///
/// # Returns
///
/// - `f32` - Monotonically interpolated output `y`.
pub(crate) fn evaluate_hermite(knots: &[[f32; 2]], tangents: &[f64], x: f32) -> f32 {
    let n: usize = knots.len();
    if n == 0 {
        return clamp01(x);
    }
    if n == 1 || x <= knots[0][0] {
        return knots[0][1];
    }
    if x >= knots[n - 1][0] {
        return knots[n - 1][1];
    }
    let idx: usize = knots.partition_point(|pt: &[f32; 2]| pt[0] < x);
    if idx < n && knots[idx][0] == x {
        return knots[idx][1];
    }
    let k: usize = idx.saturating_sub(1);
    let x0: f64 = f64::from(knots[k][0]);
    let x1: f64 = f64::from(knots[k + 1][0]);
    let y0: f64 = f64::from(knots[k][1]);
    let y1: f64 = f64::from(knots[k + 1][1]);
    let h: f64 = x1 - x0;
    if h <= 1.0e-12 {
        return knots[k][1];
    }
    let t: f64 = (f64::from(x) - x0) / h;
    let t2: f64 = t * t;
    let t3: f64 = t2 * t;
    let h00: f64 = 2.0 * t3 - 3.0 * t2 + 1.0;
    let h10: f64 = t3 - 2.0 * t2 + t;
    let h01: f64 = -2.0 * t3 + 3.0 * t2;
    let h11: f64 = t3 - t2;
    let y: f64 = h00 * y0 + h10 * h * tangents[k] + h01 * y1 + h11 * h * tangents[k + 1];
    let lo: f64 = y0.min(y1);
    let hi: f64 = y0.max(y1);
    y.clamp(lo, hi) as f32
}

/// Build the monotonic 6-knot Fritsch-Carlson control curve representing the 4 parametric tone bands.
///
/// # Arguments
///
/// - `&ParametricCurve` - Parametric curve controls and split points.
///
/// # Returns
///
/// - `[[f32; 2]; 6]` - Strictly monotonic `[x, y]` knots spanning `[0, 1]`.
pub(crate) fn parametric_knots(curve: &ParametricCurve) -> [[f32; 2]; 6] {
    let s1: f32 = curve.get_shadow_split().clamp(0.05, 0.45);
    let s2: f32 = curve.get_midtone_split().clamp(s1 + 0.08, 0.75);
    let s3: f32 = curve.get_highlight_split().clamp(s2 + 0.08, 0.95);
    let c_sh: f32 = 0.5 * s1;
    let c_dk: f32 = 0.5 * (s1 + s2);
    let c_lt: f32 = 0.5 * (s2 + s3);
    let c_hi: f32 = 0.5 * (s3 + 1.0);
    let a_sh: f32 = PARAMETRIC_MAX_AMP.min(0.45 * c_sh.min(c_dk - c_sh));
    let a_dk: f32 = PARAMETRIC_MAX_AMP.min(0.45 * (c_dk - c_sh).min(c_lt - c_dk));
    let a_lt: f32 = PARAMETRIC_MAX_AMP.min(0.45 * (c_lt - c_dk).min(c_hi - c_lt));
    let a_hi: f32 = PARAMETRIC_MAX_AMP.min(0.45 * (c_hi - c_lt).min(1.0 - c_hi));
    let y_sh: f32 =
        (c_sh + bounded(curve.get_shadows(), MIN_SIGNED, MAX_SIGNED) * a_sh).clamp(0.0, 1.0);
    let y_dk: f32 =
        (c_dk + bounded(curve.get_darks(), MIN_SIGNED, MAX_SIGNED) * a_dk).clamp(y_sh, 1.0);
    let y_lt: f32 =
        (c_lt + bounded(curve.get_lights(), MIN_SIGNED, MAX_SIGNED) * a_lt).clamp(y_dk, 1.0);
    let y_hi: f32 =
        (c_hi + bounded(curve.get_highlights(), MIN_SIGNED, MAX_SIGNED) * a_hi).clamp(y_lt, 1.0);
    [
        [0.0, 0.0],
        [c_sh, y_sh],
        [c_dk, y_dk],
        [c_lt, y_lt],
        [c_hi, y_hi],
        [1.0, 1.0],
    ]
}

/// Pre-bake 4096-entry linear-light tone curve LUTs and HDR linear extrapolation parameters for `[R, G, B]`.
///
/// # Arguments
///
/// - `&ParametricCurve` - Parametric and per-channel tone curve specification.
///
/// # Returns
///
/// - `([Vec<f32>; 3], [f32; 3], [f32; 3])` - Per-channel LUTs, `[1.0]` top values, and HDR extension slopes.
pub(crate) fn build_curve_tables(curve: &ParametricCurve) -> ([Vec<f32>; 3], [f32; 3], [f32; 3]) {
    let p_knots: [[f32; 2]; 6] = parametric_knots(curve);
    let p_tan: Vec<f64> = fritsch_carlson_tangents(&p_knots);
    let rgb_pts: &Vec<[f32; 2]> = curve.get_rgb_curve().get_points();
    let rgb_tan: Vec<f64> = fritsch_carlson_tangents(rgb_pts);
    let ch_curves: [&PointCurve; 3] = [
        curve.get_red_curve(),
        curve.get_green_curve(),
        curve.get_blue_curve(),
    ];
    let mut luts: [Vec<f32>; 3] = [
        vec![0.0; CURVE_LUT_LEN],
        vec![0.0; CURVE_LUT_LEN],
        vec![0.0; CURVE_LUT_LEN],
    ];
    let mut hdr_slopes: [f32; 3] = [1.0; 3];
    let mut hdr_tops: [f32; 3] = [1.0; 3];
    let max_idx: f32 = (CURVE_LUT_LEN - 1) as f32;
    for c in 0..3 {
        let c_pts: &Vec<[f32; 2]> = ch_curves[c].get_points();
        let c_tan: Vec<f64> = fritsch_carlson_tangents(c_pts);
        for (i, slot) in luts[c].iter_mut().enumerate() {
            let lin_in: f32 = i as f32 / max_idx;
            let s_in: f32 = ColorMath::linear_to_srgb(lin_in);
            let s_param: f32 = evaluate_hermite(&p_knots, &p_tan, s_in);
            let s_rgb: f32 = evaluate_hermite(rgb_pts, &rgb_tan, s_param);
            let s_ch: f32 = evaluate_hermite(c_pts, &c_tan, s_rgb);
            *slot = ColorMath::srgb_to_linear(clamp01(s_ch));
        }
        let top: f32 = luts[c][CURVE_LUT_LEN - 1];
        let near: f32 = luts[c][CURVE_LUT_LEN - 41];
        let dx: f32 = 40.0 / max_idx;
        hdr_tops[c] = top;
        hdr_slopes[c] = ((top - near) / dx).clamp(0.15, 4.0);
    }
    (luts, hdr_tops, hdr_slopes)
}
