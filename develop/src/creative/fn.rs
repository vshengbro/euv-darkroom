use super::*;

/// Apply a smooth filmic toe lift, midtone contrast power, and shoulder compression curve to one linear channel.
///
/// # Arguments
///
/// - `f32` - Non-negative linear channel value.
/// - `f32` - Shadow toe lift offset.
/// - `f32` - Midtone contrast exponent around `SCENE_GRAY`.
/// - `f32` - Highlight shoulder softness (`0.0` disables compression).
///
/// # Returns
///
/// - `f32` - Film-curved non-negative linear channel value.
pub(crate) fn film_channel_curve(v: f32, toe: f32, gamma: f32, shoulder: f32) -> f32 {
    let clamped: f32 = finite_nonnegative(v).min(1.0e6);
    let pivoted: f32 = if clamped > 1.0e-7 {
        SCENE_GRAY * (clamped / SCENE_GRAY).powf(gamma)
    } else {
        0.0
    };
    let lifted: f32 = pivoted + toe * (1.0 - smoothstep(0.0, 0.25, pivoted));
    if shoulder > 0.0 && lifted > 0.5 {
        let excess: f32 = lifted - 0.5;
        0.5 + excess / (1.0 + excess * shoulder)
    } else {
        lifted
    }
}

/// Apply a 3x3 calibrated film color matrix to a finite linear RGB pixel.
///
/// # Arguments
///
/// - `[[f32; 3]; 3]` - Row-major 3x3 color matrix.
/// - `[f32; 3]` - Finite linear RGB input.
///
/// # Returns
///
/// - `[f32; 3]` - Matrix-graded non-negative linear RGB.
pub(crate) fn film_mat3(m: [[f32; 3]; 3], rgb: [f32; 3]) -> [f32; 3] {
    [
        finite_nonnegative(m[0][0] * rgb[0] + m[0][1] * rgb[1] + m[0][2] * rgb[2]),
        finite_nonnegative(m[1][0] * rgb[0] + m[1][1] * rgb[1] + m[1][2] * rgb[2]),
        finite_nonnegative(m[2][0] * rgb[0] + m[2][1] * rgb[1] + m[2][2] * rgb[2]),
    ]
}

/// Apply two sequential separable box blurs approximating a smooth Gaussian kernel on a plane.
///
/// # Arguments
///
/// - `&[f32]` - Input row-major scalar plane.
/// - `u32` - Width.
/// - `u32` - Height.
/// - `u32` - Per-pass radius in pixels.
///
/// # Returns
///
/// - `Vec<f32>` - Smoothly blurred plane.
pub(crate) fn quasi_gaussian_plane(plane: &[f32], w: u32, h: u32, radius: u32) -> Vec<f32> {
    let pass1: Vec<f32> = box_blur_plane(plane, w, h, radius);
    box_blur_plane(&pass1, w, h, radius)
}

/// Apply quasi-Gaussian blur across separate `[R, G, B]` planes in parallel.
///
/// # Arguments
///
/// - `&[f32]` - Red channel plane.
/// - `&[f32]` - Green channel plane.
/// - `&[f32]` - Blue channel plane.
/// - `u32` - Plane width.
/// - `u32` - Plane height.
/// - `u32` - Blur radius in pixels.
///
/// # Returns
///
/// - `[Vec<f32>; 3]` - Blurred `[R, G, B]` planes.
pub(crate) fn blur_rgb_planes(
    r: &[f32],
    g: &[f32],
    b: &[f32],
    w: u32,
    h: u32,
    radius: u32,
) -> [Vec<f32>; 3] {
    let (br, (bg, bb)): (Vec<f32>, (Vec<f32>, Vec<f32>)) = join(
        || quasi_gaussian_plane(r, w, h, radius),
        || {
            join(
                || quasi_gaussian_plane(g, w, h, radius),
                || quasi_gaussian_plane(b, w, h, radius),
            )
        },
    );
    [br, bg, bb]
}

/// Extract three sanitized non-negative RGB channel planes capped at `1e6` from an RGBA32F image.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Linear RGBA32F image.
///
/// # Returns
///
/// - `(Vec<f32>, Vec<f32>, Vec<f32>)` - Sanitized `(R, G, B)` planes.
pub(crate) fn sanitized_rgb_planes(image: &Rgba32FImage) -> (Vec<f32>, Vec<f32>, Vec<f32>) {
    let n: usize = image.width() as usize * image.height() as usize;
    let pixels: &[[f32; 4]] = &image.as_raw().as_chunks::<4>().0[..n];
    let mut r_plane: Vec<f32> = vec![0.0; n];
    let mut g_plane: Vec<f32> = vec![0.0; n];
    let mut b_plane: Vec<f32> = vec![0.0; n];
    r_plane
        .par_iter_mut()
        .zip(g_plane.par_iter_mut())
        .zip(b_plane.par_iter_mut())
        .zip(pixels.par_iter())
        .for_each(
            |(((r, g), b), px): (((&mut f32, &mut f32), &mut f32), &[f32; 4])| {
                *r = if px[0].is_finite() {
                    px[0].clamp(0.0, 1.0e6)
                } else {
                    0.0
                };
                *g = if px[1].is_finite() {
                    px[1].clamp(0.0, 1.0e6)
                } else {
                    0.0
                };
                *b = if px[2].is_finite() {
                    px[2].clamp(0.0, 1.0e6)
                } else {
                    0.0
                };
            },
        );
    (r_plane, g_plane, b_plane)
}
