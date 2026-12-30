/// Multiply a 3x3 color matrix by a 3-component vector.
///
/// # Arguments
///
/// - `[[f32; 3]; 3]` - Row-major 3x3 transformation matrix.
/// - `[f32; 3]` - Input 3-channel color.
///
/// # Returns
///
/// - `[f32; 3]` - Transformed 3-channel color.
pub(crate) fn mat3_mul(matrix: [[f32; 3]; 3], rgb: [f32; 3]) -> [f32; 3] {
    [
        matrix[0][0] * rgb[0] + matrix[0][1] * rgb[1] + matrix[0][2] * rgb[2],
        matrix[1][0] * rgb[0] + matrix[1][1] * rgb[1] + matrix[1][2] * rgb[2],
        matrix[2][0] * rgb[0] + matrix[2][1] * rgb[1] + matrix[2][2] * rgb[2],
    ]
}

/// Evaluate the CIE Lab nonlinear cube-root transfer function.
///
/// # Arguments
///
/// - `f32` - Normalized tristimulus ratio.
///
/// # Returns
///
/// - `f32` - Nonlinear Lab transfer output.
pub(crate) fn lab_f(value: f32) -> f32 {
    if value > 0.008_856 {
        value.cbrt()
    } else {
        7.787 * value + 16.0 / 116.0
    }
}

/// Evaluate the inverse CIE Lab transfer function.
///
/// # Arguments
///
/// - `f32` - Nonlinear Lab intermediate value.
///
/// # Returns
///
/// - `f32` - Linear tristimulus ratio.
pub(crate) fn lab_f_inv(value: f32) -> f32 {
    let cube: f32 = value * value * value;
    if cube > 0.008_856 {
        cube
    } else {
        (value - 16.0 / 116.0) / 7.787
    }
}
