use super::*;

/// Rotate one unit RGB primary vector around the neutral gray axis `[1, 1, 1]` and adjust its saturation.
///
/// # Arguments
///
/// - `[f32; 3]` - Basis primary vector (`[1,0,0]`, `[0,1,0]`, or `[0,0,1]`).
/// - `f32` - Signed hue shift in `-1..=1`.
/// - `f32` - Signed saturation shift in `-1..=1`.
///
/// # Returns
///
/// - `[f32; 3]` - Transformed primary column vector.
fn transform_primary(basis: [f32; 3], hue: f32, saturation: f32) -> [f32; 3] {
    let angle: f32 = hue.clamp(-1.0, 1.0) * MAX_PRIMARY_HUE_RAD;
    let (sin_a, cos_a): (f32, f32) = angle.sin_cos();
    let ux: f32 = INV_SQRT_3;
    let dot: f32 = (basis[0] + basis[1] + basis[2]) * ux;
    let cross: [f32; 3] = [
        ux * (basis[2] - basis[1]),
        ux * (basis[0] - basis[2]),
        ux * (basis[1] - basis[0]),
    ];
    let one_m_cos: f32 = 1.0 - cos_a;
    let rot: [f32; 3] = [
        basis[0] * cos_a + cross[0] * sin_a + ux * dot * one_m_cos,
        basis[1] * cos_a + cross[1] * sin_a + ux * dot * one_m_cos,
        basis[2] * cos_a + cross[2] * sin_a + ux * dot * one_m_cos,
    ];
    let sat_scale: f32 = 1.0 + saturation.clamp(-1.0, 1.0);
    let luma: f32 = luminance(rot);
    [
        luma + (rot[0] - luma) * sat_scale,
        luma + (rot[1] - luma) * sat_scale,
        luma + (rot[2] - luma) * sat_scale,
    ]
}

/// Build the white-point-preserving 3x3 primary calibration matrix from [`CameraCalibration`].
///
/// # Arguments
///
/// - `&CameraCalibration` - Camera calibration parameters.
///
/// # Returns
///
/// - `[[f32; 3]; 3]` - Row-major 3x3 matrix whose rows each sum to `1.0`.
pub(crate) fn build_calibration_matrix(cal: &CameraCalibration) -> [[f32; 3]; 3] {
    let col_r: [f32; 3] =
        transform_primary([1.0, 0.0, 0.0], cal.get_red_hue(), cal.get_red_saturation());
    let col_g: [f32; 3] = transform_primary(
        [0.0, 1.0, 0.0],
        cal.get_green_hue(),
        cal.get_green_saturation(),
    );
    let col_b: [f32; 3] = transform_primary(
        [0.0, 0.0, 1.0],
        cal.get_blue_hue(),
        cal.get_blue_saturation(),
    );
    let mut rows: [[f32; 3]; 3] = [
        [col_r[0], col_g[0], col_b[0]],
        [col_r[1], col_g[1], col_b[1]],
        [col_r[2], col_g[2], col_b[2]],
    ];
    for row in &mut rows {
        let sum: f32 = row[0] + row[1] + row[2];
        if sum.abs() > 1.0e-5 {
            let inv: f32 = 1.0 / sum;
            row[0] *= inv;
            row[1] *= inv;
            row[2] *= inv;
        }
    }
    rows
}
