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

/// Evaluate the pointwise color matrix and characteristic curve for one analog [`FilmStock`] preset.
///
/// # Arguments
///
/// - `[f32; 3]` - Finite non-negative linear RGB pixel.
/// - `FilmStock` - Target analog film stock profile.
///
/// # Returns
///
/// - `([f32; 3], f32, f32, f32, bool)` - Pointwise graded RGB plus `(grain_amount, grain_size, grain_roughness, is_monochrome)`.
pub(crate) fn film_stock_pointwise_core(
    orig: [f32; 3],
    stock: FilmStock,
) -> ([f32; 3], f32, f32, f32, bool) {
    match stock {
        FilmStock::Portra400 => {
            let m: [f32; 3] = film_mat3(MAT_PORTRA_400, orig);
            let c: [f32; 3] = [
                film_channel_curve(m[0], 0.008, 0.94, 0.45),
                film_channel_curve(m[1], 0.006, 0.96, 0.45),
                film_channel_curve(m[2], 0.004, 0.98, 0.42),
            ];
            (c, 0.06, 1.6, 0.25, false)
        }
        FilmStock::Velvia50 => {
            let m: [f32; 3] = film_mat3(MAT_VELVIA_50, orig);
            let lum: f32 = luminance(m);
            let sat: [f32; 3] = [
                finite_nonnegative(lum + (m[0] - lum) * 1.24),
                finite_nonnegative(lum + (m[1] - lum) * 1.24),
                finite_nonnegative(lum + (m[2] - lum) * 1.24),
            ];
            let c: [f32; 3] = [
                film_channel_curve(sat[0], 0.0, 1.12, 0.28),
                film_channel_curve(sat[1], 0.0, 1.12, 0.28),
                film_channel_curve(sat[2], 0.0, 1.14, 0.28),
            ];
            (c, 0.03, 1.2, 0.15, false)
        }
        FilmStock::Kodachrome64 => {
            let m: [f32; 3] = film_mat3(MAT_KODACHROME_64, orig);
            let c: [f32; 3] = [
                film_channel_curve(m[0], 0.002, 1.08, 0.36),
                film_channel_curve(m[1], 0.002, 1.09, 0.38),
                film_channel_curve(m[2], 0.005, 1.06, 0.40),
            ];
            (c, 0.05, 1.4, 0.20, false)
        }
        FilmStock::Cinestill800T => {
            let m: [f32; 3] = film_mat3(MAT_CINESTILL_800T, orig);
            let c: [f32; 3] = [
                film_channel_curve(m[0], 0.004, 1.02, 0.38),
                film_channel_curve(m[1], 0.007, 1.02, 0.38),
                film_channel_curve(m[2], 0.011, 1.00, 0.38),
            ];
            (c, 0.11, 2.1, 0.45, false)
        }
        FilmStock::TriX400 => {
            let mono: f32 = 0.32 * orig[0] + 0.56 * orig[1] + 0.12 * orig[2];
            let v: f32 = film_channel_curve(mono, 0.0, 1.24, 0.32);
            ([v, v, v], 0.16, 2.4, 0.60, true)
        }
        FilmStock::IlfordHp5 => {
            let mono: f32 = 0.24 * orig[0] + 0.62 * orig[1] + 0.14 * orig[2];
            let v: f32 = film_channel_curve(mono, 0.012, 0.94, 0.42);
            ([v, v, v], 0.12, 1.9, 0.40, true)
        }
    }
}

/// Apply the pointwise color matrix and curve of a [`FilmStock`] preset without spatial grain or halation.
///
/// # Arguments
///
/// - `[f32; 3]` - Linear RGB pixel.
/// - `FilmStock` - Target analog film stock profile.
/// - `f32` - Blend strength in `0..=1`.
///
/// # Returns
///
/// - `[f32; 3]` - Blended non-negative linear RGB output suitable for 3D LUT baking.
pub(crate) fn apply_film_stock_pointwise(
    orig: [f32; 3],
    stock: FilmStock,
    amount: f32,
) -> [f32; 3] {
    let clean: [f32; 3] = [
        if orig[0].is_finite() {
            orig[0].clamp(0.0, 1.0e6)
        } else {
            0.0
        },
        if orig[1].is_finite() {
            orig[1].clamp(0.0, 1.0e6)
        } else {
            0.0
        },
        if orig[2].is_finite() {
            orig[2].clamp(0.0, 1.0e6)
        } else {
            0.0
        },
    ];
    let (graded, _, _, _, _): ([f32; 3], f32, f32, f32, bool) =
        film_stock_pointwise_core(clean, stock);
    [
        finite_nonnegative(clean[0] + (graded[0] - clean[0]) * amount),
        finite_nonnegative(clean[1] + (graded[1] - clean[1]) * amount),
        finite_nonnegative(clean[2] + (graded[2] - clean[2]) * amount),
    ]
}

/// Build an anti-aliased regular polygonal aperture PSF kernel with circumradius `radius` and vertex along `+x`.
///
/// # Arguments
///
/// - `u32` - Circumradius in pixels (`>= 1`).
/// - `u32` - Aperture blade count (`5..=12`).
///
/// # Returns
///
/// - `Vec<(i32, i32, f32)>` - Sparse `(dx, dy, weight)` taps inside the polygonal aperture.
pub(crate) fn build_polygonal_bokeh_kernel(radius: u32, blades: u32) -> Vec<(i32, i32, f32)> {
    let ri: i32 = radius.max(1) as i32;
    let r_f: f32 = ri as f32;
    let n_f: f32 = blades.clamp(MIN_BOKEH_BLADES, MAX_BOKEH_BLADES) as f32;
    let sector: f32 = (2.0 * PI) / n_f;
    let half: f32 = PI / n_f;
    let cos_half: f32 = half.cos();
    let side: usize = (2 * ri + 1) as usize;
    let mut taps: Vec<(i32, i32, f32)> = Vec::with_capacity(side * side);
    for dy in -ri..=ri {
        let fy: f32 = dy as f32;
        for dx in -ri..=ri {
            let fx: f32 = dx as f32;
            let dist: f32 = (fx * fx + fy * fy).sqrt();
            let weight: f32 = if dist <= 1.0e-4 {
                1.0
            } else {
                let theta: f32 = fy.atan2(fx).rem_euclid(sector) - half;
                let r_edge: f32 = r_f * cos_half / theta.cos().max(1.0e-4);
                (r_edge + 0.5 - dist).clamp(0.0, 1.0)
            };
            if weight > 1.0e-3 {
                taps.push((dx, dy, weight));
            }
        }
    }
    taps
}

/// Compute a smooth perceptual human skin-tone probability weight in `[0, 1]` from linear RGB.
///
/// # Arguments
///
/// - `[f32; 3]` - Sanitized non-negative linear RGB triplet.
/// - `&[f32]` - Pre-fetched 4097-entry linear-to-sRGB LUT slice.
///
/// # Returns
///
/// - `f32` - Smooth skin weight in `[0, 1]` (`1.0` on warm skin tones, `0.0` on cool/neutral regions).
pub(crate) fn skin_tone_weight(rgb: [f32; 3], l2s: &[f32]) -> f32 {
    let srgb: [f32; 3] = [
        fast_lin_to_srgb(rgb[0], l2s),
        fast_lin_to_srgb(rgb[1], l2s),
        fast_lin_to_srgb(rgb[2], l2s),
    ];
    let [h, s, l]: [f32; 3] = ColorMath::rgb_to_hsl(srgb);
    let mut dh: f32 = (h - 22.0).rem_euclid(360.0);
    if dh > 180.0 {
        dh = 360.0 - dh;
    }
    let hue_w: f32 = 1.0 - smoothstep(22.0, 48.0, dh);
    let sat_w: f32 = smoothstep(0.06, 0.16, s) * (1.0 - smoothstep(0.75, 0.95, s));
    let lum_w: f32 = smoothstep(0.08, 0.18, l) * (1.0 - smoothstep(0.92, 0.99, l));
    (hue_w * sat_w * lum_w).clamp(0.0, 1.0)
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
