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

/// Build a normalized, axis-flipped dense `(2 * radius + 1)^2` polygonal PSF kernel matching spatial gather under `ImageMath::fft_convolve_2d`.
///
/// # Arguments
///
/// - `u32` - Circumradius in pixels (`>= 1`).
/// - `u32` - Aperture blade count (`5..=12`).
///
/// # Returns
///
/// - `(Vec<f32>, usize)` - Normalized dense convolution kernel and its side length.
pub(crate) fn build_polygonal_bokeh_fft_kernel(radius: u32, blades: u32) -> (Vec<f32>, usize) {
    let r: i32 = radius.max(1) as i32;
    let side: usize = (2 * r + 1) as usize;
    let taps: Vec<(i32, i32, f32)> = build_polygonal_bokeh_kernel(radius, blades);
    let mut dense: Vec<f32> = vec![0.0; side * side];
    let mut w_sum: f64 = 0.0;
    for &(dx, dy, kw) in &taps {
        let kx: usize = (r - dx) as usize;
        let ky: usize = (r - dy) as usize;
        dense[ky * side + kx] = kw;
        w_sum += f64::from(kw);
    }
    if w_sum > 1.0e-12 {
        let inv: f32 = (1.0 / w_sum) as f32;
        for v in dense.iter_mut() {
            *v *= inv;
        }
    }
    (dense, side)
}

/// Decide whether the `O(N log N)` 2D FFT convolution fast path beats parallel spatial gather after accounting for power-of-two FFT padding and plane count.
///
/// # Arguments
///
/// - `usize` - Image width in pixels.
/// - `usize` - Image height in pixels.
/// - `u32` - Uniform polygonal bokeh radius in pixels.
/// - `bool` - Whether a 4th weight plane convolution is required (`specular_boost > 0` or transparent pixels).
///
/// # Returns
///
/// - `bool` - `true` when FFT convolution is strictly favored over parallel spatial gather.
pub(crate) fn bokeh_should_use_fft(w: usize, h: usize, radius: u32, has_non_unit_w: bool) -> bool {
    if radius < BOKEH_FFT_MIN_RADIUS || w.min(h) < 16 {
        return false;
    }
    let k_span: usize = (2 * radius) as usize;
    let Some(fft_w) = w
        .checked_add(k_span)
        .and_then(usize::checked_next_power_of_two)
    else {
        return false;
    };
    let Some(fft_h) = h
        .checked_add(k_span)
        .and_then(usize::checked_next_power_of_two)
    else {
        return false;
    };
    let Some(fft_px) = fft_w.checked_mul(fft_h) else {
        return false;
    };
    let planes: f64 = if has_non_unit_w { 4.0 } else { 3.0 };
    let log2_n: f64 = (fft_px as f64).log2().max(1.0);
    let r_f: f64 = f64::from(radius);
    let spatial_work: f64 = (w as f64) * (h as f64) * r_f * r_f;
    let fft_work: f64 = planes * (fft_px as f64) * log2_n;
    spatial_work >= fft_work * BOKEH_FFT_COST_FACTOR
}

/// Execute the `O(N log N)` 2D FFT convolution fast path for uniform-depth large-radius polygonal lens bokeh.
///
/// # Arguments
///
/// - `&[[f32; 4]]` - Source RGBA32F pixel slice.
/// - `&[[f32; 3]]` - Pre-sanitized non-negative linear RGB slice.
/// - `&[f32]` - Per-pixel specular and visibility weight slice (`0.0` on transparent pixels).
/// - `(usize, usize)` - Image `(width, height)`.
/// - `(u32, u32)` - Bokeh `(radius, blade_count)`.
/// - `bool` - Whether any pixel has a non-unit weight (specular boost or transparency).
///
/// # Returns
///
/// - `Option<Vec<f32>>` - Flat RGBA32F output buffer on success, or `None` to fall back to spatial gather.
pub(crate) fn lens_blur_bokeh_fft(
    pixels: &[[f32; 4]],
    src_rgb: &[[f32; 3]],
    spec_w: &[f32],
    dims: (usize, usize),
    aperture: (u32, u32),
    has_non_unit_w: bool,
) -> Option<Vec<f32>> {
    let (w, h): (usize, usize) = dims;
    let (radius, blades): (u32, u32) = aperture;
    let n: usize = w * h;
    let (k_dense, k_side): (Vec<f32>, usize) = build_polygonal_bokeh_fft_kernel(radius, blades);
    let mut wr: Vec<f32> = vec![0.0; n];
    let mut wg: Vec<f32> = vec![0.0; n];
    let mut wb: Vec<f32> = vec![0.0; n];
    wr.par_chunks_mut(4096)
        .zip(wg.par_chunks_mut(4096))
        .zip(wb.par_chunks_mut(4096))
        .enumerate()
        .for_each(|(chunk_idx, ((rc, gc), bc)): WeightedPlaneChunk<'_>| {
            let base: usize = chunk_idx * 4096;
            for i in 0..rc.len() {
                let idx: usize = base + i;
                let sw: f32 = spec_w[idx];
                let c: [f32; 3] = src_rgb[idx];
                rc[i] = c[0] * sw;
                gc[i] = c[1] * sw;
                bc[i] = c[2] * sw;
            }
        });
    let plane_count: usize = if has_non_unit_w { 4 } else { 3 };
    let convolved: Vec<Result<Vec<f32>, String>> = (0..plane_count)
        .into_par_iter()
        .map(|plane_idx: usize| {
            let src_plane: &[f32] = match plane_idx {
                0 => &wr,
                1 => &wg,
                2 => &wb,
                _ => spec_w,
            };
            ImageMath::fft_convolve_2d(src_plane, w, h, &k_dense, k_side, k_side)
        })
        .collect();
    let cr: &[f32] = convolved.first()?.as_ref().ok()?;
    let cg: &[f32] = convolved.get(1)?.as_ref().ok()?;
    let cb: &[f32] = convolved.get(2)?.as_ref().ok()?;
    let cw: Option<&[f32]> = if has_non_unit_w {
        Some(convolved.get(3)?.as_ref().ok()?.as_slice())
    } else {
        None
    };
    let mut dst_raw: Vec<f32> = vec![0.0; n * 4];
    dst_raw.par_chunks_mut(4096 * 4).enumerate().for_each(
        |(chunk_idx, dst_chunk): (usize, &mut [f32])| {
            let base: usize = chunk_idx * 4096;
            let dst_px: &mut [[f32; 4]] = dst_chunk.as_chunks_mut::<4>().0;
            for (offset, dst) in dst_px.iter_mut().enumerate() {
                let idx: usize = base + offset;
                let alpha: f32 = sanitize_finite(pixels[idx][3]);
                dst[3] = alpha;
                if alpha <= 0.0 {
                    dst[0] = sanitize_finite(pixels[idx][0]);
                    dst[1] = sanitize_finite(pixels[idx][1]);
                    dst[2] = sanitize_finite(pixels[idx][2]);
                    continue;
                }
                if let Some(w_plane) = cw {
                    let inv: f32 = 1.0 / w_plane[idx].max(1.0e-12);
                    dst[0] = finite_nonnegative(cr[idx] * inv);
                    dst[1] = finite_nonnegative(cg[idx] * inv);
                    dst[2] = finite_nonnegative(cb[idx] * inv);
                } else {
                    dst[0] = finite_nonnegative(cr[idx]);
                    dst[1] = finite_nonnegative(cg[idx]);
                    dst[2] = finite_nonnegative(cb[idx]);
                }
            }
        },
    );
    Some(dst_raw)
}

/// Compute smooth OKLCh skin-tone selection weight and shortest signed hue delta toward `target_lch`.
///
/// # Arguments
///
/// - `[f32; 3]` - Pixel polar OKLCh `[L, C, H_deg]`.
/// - `[f32; 3]` - Reference skin swatch polar OKLCh `[L, C, H_deg]`.
/// - `f32` - Hue selectivity half-width in degrees (`5..=60`).
///
/// # Returns
///
/// - `(f32, f32)` - Smooth weight in `[0, 1]` and shortest signed hue delta `target_h - pixel_h` in `[-180, +180]`.
pub(crate) fn skin_uniform_weight(lch: [f32; 3], target_lch: [f32; 3], tol: f32) -> (f32, f32) {
    let l: f32 = lch[0];
    let c: f32 = lch[1];
    let h: f32 = lch[2];
    let dh: f32 = (target_lch[2] - h + 540.0).rem_euclid(360.0) - 180.0;
    let abs_dh: f32 = dh.abs();
    let outer_tol: f32 = tol * 1.45;
    if abs_dh >= outer_tol {
        return (0.0, dh);
    }
    let w_hue: f32 = 1.0 - smoothstep(tol * 0.65, outer_tol, abs_dh);
    let t_c: f32 = target_lch[1];
    let c_lo: f32 = (t_c * 0.25).clamp(0.01, 0.04);
    let w_chroma_lo: f32 = smoothstep(c_lo * 0.5, c_lo, c);
    let w_chroma_hi: f32 = 1.0 - smoothstep(t_c * 2.2 + 0.04, t_c * 3.2 + 0.10, c);
    let w_luma: f32 = smoothstep(0.10, 0.22, l) * (1.0 - smoothstep(0.92, 0.99, l));
    let w: f32 = (w_hue * w_chroma_lo * w_chroma_hi * w_luma).clamp(0.0, 1.0);
    (w, dh)
}
