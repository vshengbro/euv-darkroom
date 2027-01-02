use super::*;

/// Inherent helpers for [`CameraCalibration`].
impl CameraCalibration {
    /// Return whether all calibration controls are neutral (`0.0`).
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when calibration is an exact identity transform.
    pub fn is_neutral(&self) -> bool {
        self.get_shadow_tint() == 0.0
            && self.get_red_hue() == 0.0
            && self.get_red_saturation() == 0.0
            && self.get_green_hue() == 0.0
            && self.get_green_saturation() == 0.0
            && self.get_blue_hue() == 0.0
            && self.get_blue_saturation() == 0.0
    }

    /// Compute the white-point-preserving 3x3 row-major primary calibration matrix.
    ///
    /// # Returns
    ///
    /// - `[[f32; 3]; 3]` - Row-major 3x3 matrix preserving neutral grays (`R == G == B`).
    pub fn primary_matrix(&self) -> [[f32; 3]; 3] {
        build_calibration_matrix(self)
    }
}

/// Camera calibration extension methods on [`Develop`].
impl Develop {
    /// Apply shadow tint and white-point-preserving RGB primary hue/saturation calibration in parallel.
    ///
    /// # Arguments
    ///
    /// - `&Rgba32FImage` - Linear RGBA32F input image.
    /// - `&CameraCalibration` - Shadow tint and primary hue/saturation settings.
    ///
    /// # Returns
    ///
    /// - `Rgba32FImage` - Calibrated linear RGBA32F image preserving alpha and neutral grays.
    pub fn apply_camera_calibration(image: &Rgba32FImage, cal: &CameraCalibration) -> Rgba32FImage {
        if image.width() == 0 || image.height() == 0 {
            return image.clone();
        }
        if cal.is_neutral() {
            let mut out: Rgba32FImage = image.clone();
            sanitize_image_rgb_nonfinite(&mut out);
            return out;
        }
        let mat: [[f32; 3]; 3] = build_calibration_matrix(cal);
        let sh_tint: f32 = bounded(cal.get_shadow_tint(), MIN_SIGNED, MAX_SIGNED);
        let mut out: Rgba32FImage = image.clone();
        out.as_mut()
            .par_chunks_exact_mut(4)
            .for_each(|px: &mut [f32]| {
                if px[3] <= 0.0 {
                    sanitize_rgb_nonfinite(px);
                    return;
                }
                let r0: f32 = finite_nonnegative(px[0]).min(1.0e12);
                let g0: f32 = finite_nonnegative(px[1]).min(1.0e12);
                let b0: f32 = finite_nonnegative(px[2]).min(1.0e12);
                let mut rgb: [f32; 3] = [
                    finite_nonnegative(mat[0][0] * r0 + mat[0][1] * g0 + mat[0][2] * b0),
                    finite_nonnegative(mat[1][0] * r0 + mat[1][1] * g0 + mat[1][2] * b0),
                    finite_nonnegative(mat[2][0] * r0 + mat[2][1] * g0 + mat[2][2] * b0),
                ];
                if sh_tint.abs() > 1.0e-6 {
                    let luma: f32 = luminance(rgb);
                    let w: f32 = 1.0 - smoothstep(0.0, SHADOW_TINT_CUTOFF, luma);
                    let sh_w: f32 = w * w;
                    if sh_w > 1.0e-6 {
                        let mag: f32 = (sh_tint * sh_w * SHADOW_TINT_GAIN).exp2();
                        rgb[0] = finite_nonnegative(rgb[0] * mag);
                        rgb[1] = finite_nonnegative(rgb[1] / mag);
                        rgb[2] = finite_nonnegative(rgb[2] * mag);
                    }
                }
                px[0] = sanitize_finite(rgb[0]);
                px[1] = sanitize_finite(rgb[1]);
                px[2] = sanitize_finite(rgb[2]);
            });
        out
    }
}
