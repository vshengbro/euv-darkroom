use super::*;

/// Default identity two-point tone curve.
impl Default for PointCurve {
    /// Construct the linear identity curve `[(0, 0), (1, 1)]`.
    ///
    /// # Returns
    ///
    /// - `Self` - Identity point curve.
    fn default() -> Self {
        Self {
            points: vec![[0.0, 0.0], [1.0, 1.0]],
        }
    }
}

/// Default neutral parametric and per-channel tone curve.
impl Default for ParametricCurve {
    /// Construct a neutral identity parametric and point tone curve.
    ///
    /// # Returns
    ///
    /// - `Self` - Identity parametric tone curve.
    fn default() -> Self {
        Self {
            highlights: 0.0,
            lights: 0.0,
            darks: 0.0,
            shadows: 0.0,
            shadow_split: 0.25,
            midtone_split: 0.50,
            highlight_split: 0.75,
            rgb_curve: PointCurve::default(),
            red_curve: PointCurve::default(),
            green_curve: PointCurve::default(),
            blue_curve: PointCurve::default(),
        }
    }
}

/// Monotonic Fritsch-Carlson cubic spline implementation on [`PointCurve`].
impl PointCurve {
    /// Construct the linear identity point curve.
    ///
    /// # Returns
    ///
    /// - `Self` - Identity point curve.
    pub fn identity() -> Self {
        Self::default()
    }

    /// Construct a validated monotonic cubic spline curve from control knots.
    ///
    /// # Arguments
    ///
    /// - `Vec<[f32; 2]>` - Control knots `[x, y]` (at least two finite points with distinct X).
    ///
    /// # Returns
    ///
    /// - `Result<Self, String>` - Validated sorted curve or validation error.
    pub fn from_points(mut points: Vec<[f32; 2]>) -> Result<Self, String> {
        if points.len() < 2 {
            return Err(ERROR_CURVE_MIN_POINTS.to_owned());
        }
        for pt in &points {
            if !pt[0].is_finite() || !pt[1].is_finite() {
                return Err(ERROR_CURVE_NONFINITE.to_owned());
            }
        }
        points.sort_by(|a: &[f32; 2], b: &[f32; 2]| a[0].total_cmp(&b[0]));
        for pair in points.windows(2) {
            if pair[1][0] - pair[0][0] <= MIN_KNOT_DX {
                return Err(ERROR_CURVE_DUPLICATE_X.to_owned());
            }
        }
        Ok(Self { points })
    }

    /// Return whether this curve represents the identity mapping `y = x`.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when every knot lies on `y == x` spanning `[0, 1]`.
    pub fn is_identity(&self) -> bool {
        let pts: &Vec<[f32; 2]> = self.get_points();
        pts.len() >= 2
            && pts
                .first()
                .is_some_and(|p: &[f32; 2]| p[0] <= 0.0 && p[1] == 0.0)
            && pts
                .last()
                .is_some_and(|p: &[f32; 2]| p[0] >= 1.0 && p[1] == 1.0)
            && pts.iter().all(|p: &[f32; 2]| (p[0] - p[1]).abs() <= 1.0e-6)
    }

    /// Evaluate the monotonic Fritsch-Carlson cubic spline at `x`, preserving exact stored knot bits.
    ///
    /// # Arguments
    ///
    /// - `f32` - Normalized input sample.
    ///
    /// # Returns
    ///
    /// - `f32` - Monotonically interpolated curve output.
    pub fn evaluate(&self, x: f32) -> f32 {
        let pts: &Vec<[f32; 2]> = self.get_points();
        if pts.len() < 2 {
            return clamp01(x);
        }
        let tangents: Vec<f64> = fritsch_carlson_tangents(pts);
        evaluate_hermite(pts, &tangents, x)
    }

    /// Sample the spline into a uniform `[0, 1]` lookup table of `size` entries.
    ///
    /// # Arguments
    ///
    /// - `usize` - Number of samples (`>= 2`).
    ///
    /// # Returns
    ///
    /// - `Vec<f32>` - Uniformly sampled curve lookup table.
    pub fn sample_lut(&self, size: usize) -> Vec<f32> {
        let len: usize = size.max(2);
        let pts: &Vec<[f32; 2]> = self.get_points();
        let tangents: Vec<f64> = fritsch_carlson_tangents(pts);
        let denom: f32 = (len - 1) as f32;
        (0..len)
            .map(|i: usize| evaluate_hermite(pts, &tangents, i as f32 / denom))
            .collect()
    }
}

/// Parametric and composed tone-curve methods on [`ParametricCurve`].
impl ParametricCurve {
    /// Return whether all parametric controls and per-channel curves are identity.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when applying this curve is a no-op.
    pub fn is_identity(&self) -> bool {
        self.get_highlights() == 0.0
            && self.get_lights() == 0.0
            && self.get_darks() == 0.0
            && self.get_shadows() == 0.0
            && self.get_rgb_curve().is_identity()
            && self.get_red_curve().is_identity()
            && self.get_green_curve().is_identity()
            && self.get_blue_curve().is_identity()
    }

    /// Evaluate the 4-band parametric tone curve alone at normalized display value `x`.
    ///
    /// # Arguments
    ///
    /// - `f32` - Normalized display sRGB input in `[0, 1]`.
    ///
    /// # Returns
    ///
    /// - `f32` - Monotonically shaped display output in `[0, 1]`.
    pub fn evaluate_parametric(&self, x: f32) -> f32 {
        let knots: [[f32; 2]; 6] = parametric_knots(self);
        let tangents: Vec<f64> = fritsch_carlson_tangents(&knots);
        evaluate_hermite(&knots, &tangents, clamp01(x))
    }
}

/// Tone curve application extension on [`Develop`].
impl Develop {
    /// Apply a combined parametric + master RGB + per-channel Fritsch-Carlson tone curve in parallel while preserving HDR highlights and alpha.
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - Linear RGBA32F input image.
    /// - `&ParametricCurve` - Parametric and point tone curve specification.
    ///
    /// # Returns
    ///
    /// - `Rgba32FImage` - Tone-curved linear RGBA32F image.
    pub fn apply_tone_curve(image: &Rgba32FImage, curve: &ParametricCurve) -> Rgba32FImage {
        if image.width() == 0 || image.height() == 0 {
            return image.clone();
        }
        if curve.is_identity() {
            let mut clean: Rgba32FImage = image.clone();
            sanitize_image_rgb_nonfinite(&mut clean);
            return clean;
        }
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
        let mut out: Rgba32FImage = image.clone();
        out.as_mut()
            .par_chunks_exact_mut(4)
            .for_each(|px: &mut [f32]| {
                if px[3] <= 0.0 {
                    sanitize_rgb_nonfinite(px);
                    return;
                }
                for c in 0..3 {
                    let v: f32 = finite_nonnegative(px[c]).min(1.0e12);
                    if v <= 1.0 {
                        let f_idx: f32 = v * max_idx;
                        let i0: usize = (f_idx as usize).min(CURVE_LUT_LEN - 2);
                        let frac: f32 = f_idx - i0 as f32;
                        let y0: f32 = luts[c][i0];
                        let y1: f32 = luts[c][i0 + 1];
                        px[c] = y0 + (y1 - y0) * frac;
                    } else {
                        px[c] = finite_nonnegative(hdr_tops[c] + (v - 1.0) * hdr_slopes[c]);
                    }
                }
            });
        out
    }
}
