use super::*;

/// Multiplies two 3x3 projective homography matrices `a * b`.
///
/// # Arguments
///
/// - `[[f64; 3]; 3]` - Left matrix `a`.
/// - `[[f64; 3]; 3]` - Right matrix `b`.
///
/// # Returns
///
/// - `[[f64; 3]; 3]` - Matrix product `a * b`.
pub(crate) fn mat3_mul(a: [[f64; 3]; 3], b: [[f64; 3]; 3]) -> [[f64; 3]; 3] {
    let mut out: [[f64; 3]; 3] = [[0.0; 3]; 3];
    for r in 0..3 {
        for c in 0..3 {
            out[r][c] = a[r][0] * b[0][c] + a[r][1] * b[1][c] + a[r][2] * b[2][c];
        }
    }
    out
}

/// Checks whether a 3x3 matrix is effectively the identity transform within floating-point tolerance.
///
/// # Arguments
///
/// - `[[f64; 3]; 3]` - Matrix to test.
///
/// # Returns
///
/// - `bool` - `true` when within `1e-9` of identity.
fn is_identity_matrix(mat: [[f64; 3]; 3]) -> bool {
    for (r, row) in mat.iter().enumerate() {
        for (c, &val) in row.iter().enumerate() {
            let expected: f64 = if r == c { 1.0 } else { 0.0 };
            if (val - expected).abs() > 1.0e-9 {
                return false;
            }
        }
    }
    true
}

/// Clamps a double-precision sample to the finite `f32` range, mapping `NaN` to `0.0`.
///
/// # Arguments
///
/// - `f64` - Intermediate channel value.
///
/// # Returns
///
/// - `f32` - Saturated finite `f32` sample.
pub(crate) fn saturate_f64_to_f32(v: f64) -> f32 {
    if v.is_nan() {
        0.0
    } else {
        v.clamp(-f64::from(f32::MAX), f64::from(f32::MAX)) as f32
    }
}

/// Blurs a single unclamped HDR float plane using exact small Gaussian or O(1) 3-pass sliding box blur.
///
/// # Arguments
///
/// - `&[f32]` - Row-major input scalar plane.
/// - `(u32, u32)` - Plane `(width, height)`.
/// - `f32` - Blur radius in pixels.
///
/// # Returns
///
/// - `Vec<f32>` - Blurred scalar plane preserving HDR dynamic range.
fn blur_hdr_plane(src: &[f32], dims: (u32, u32), radius: f32) -> Vec<f32> {
    let w: usize = dims.0 as usize;
    let h: usize = dims.1 as usize;
    if radius <= 0.0 || w == 0 || h == 0 {
        return src.to_vec();
    }
    let sigma: f32 = radius * 0.5;
    if radius <= 2.8285 {
        let extent: usize = (sigma * 3.0).ceil().clamp(1.0, 5.0) as usize;
        let inv_2sig2: f32 = -0.5 / (sigma * sigma).max(1.0e-6);
        let mut weights: Vec<f32> = Vec::with_capacity(extent * 2 + 1);
        let mut sum: f32 = 0.0;
        for offset in -(extent as isize)..=(extent as isize) {
            let x: f32 = offset as f32;
            let wv: f32 = (x * x * inv_2sig2).exp();
            weights.push(wv);
            sum += wv;
        }
        let inv_sum: f32 = if sum > 0.0 { 1.0 / sum } else { 1.0 };
        for slot in &mut weights {
            *slot *= inv_sum;
        }
        let ext_i: isize = extent as isize;
        let max_x: isize = (w.saturating_sub(1)) as isize;
        let mut horiz: Vec<f32> = vec![0.0; w * h];
        horiz
            .par_chunks_exact_mut(w)
            .enumerate()
            .for_each(|(y, row): (usize, &mut [f32])| {
                let srow: &[f32] = &src[y * w..(y + 1) * w];
                for (x, slot) in row.iter_mut().enumerate() {
                    let xi: isize = x as isize;
                    let mut acc: f64 = 0.0;
                    for (ki, &wt) in weights.iter().enumerate() {
                        let sx: usize = (xi + ki as isize - ext_i).clamp(0, max_x) as usize;
                        acc += f64::from(srow[sx]) * f64::from(wt);
                    }
                    *slot = saturate_f64_to_f32(acc);
                }
            });
        let trans_in: Vec<f32> = transpose_plane(&horiz, w, h);
        let max_y: isize = (h.saturating_sub(1)) as isize;
        let mut trans_out: Vec<f32> = vec![0.0; w * h];
        trans_out
            .par_chunks_exact_mut(h)
            .enumerate()
            .for_each(|(x, col): (usize, &mut [f32])| {
                let scol: &[f32] = &trans_in[x * h..(x + 1) * h];
                for (y, slot) in col.iter_mut().enumerate() {
                    let yi: isize = y as isize;
                    let mut acc: f64 = 0.0;
                    for (ki, &wt) in weights.iter().enumerate() {
                        let sy: usize = (yi + ki as isize - ext_i).clamp(0, max_y) as usize;
                        acc += f64::from(scol[sy]) * f64::from(wt);
                    }
                    *slot = saturate_f64_to_f32(acc);
                }
            });
        return transpose_plane(&trans_out, h, w);
    }
    let var12: f32 = 12.0 * sigma * sigma;
    let w_ideal: f32 = (var12 / 3.0 + 1.0).sqrt();
    let mut wl: usize = (w_ideal.floor() as usize).max(1);
    if wl.is_multiple_of(2) {
        wl = wl.saturating_sub(1).max(1);
    }
    let wu: usize = wl + 2;
    let m_ideal: f32 =
        (var12 - 3.0 * (wl * wl) as f32 - 12.0 * wl as f32 - 9.0) / (-4.0 * wl as f32 - 4.0);
    let m: usize = m_ideal.round().clamp(0.0, 3.0) as usize;
    let radii: [usize; 3] = [
        (((if 0 < m { wl } else { wu }) - 1) / 2).max(1),
        ((if 1 < m { wl } else { wu }) - 1) / 2,
        ((if 2 < m { wl } else { wu }) - 1) / 2,
    ];
    let mut buf_a: Vec<f32> = src.to_vec();
    let mut buf_b: Vec<f32> = vec![0.0; w * h];
    for r in radii {
        if r > 0 {
            box_blur_rows_o1(&buf_a, &mut buf_b, w, h, r);
            swap(&mut buf_a, &mut buf_b);
        }
    }
    let mut trans_a: Vec<f32> = transpose_plane(&buf_a, w, h);
    let mut trans_b: Vec<f32> = vec![0.0; w * h];
    for r in radii {
        if r > 0 {
            box_blur_rows_o1(&trans_a, &mut trans_b, h, w, r);
            swap(&mut trans_a, &mut trans_b);
        }
    }
    transpose_plane(&trans_a, h, w)
}

/// Replaces non-finite RGBA channel values with `0.0` and clamps alpha to `0..=1`.
///
/// # Arguments
///
/// - `[f32; 4]` - Raw linear RGBA pixel.
///
/// # Returns
///
/// - `[f32; 4]` - Finite RGBA pixel with clamped alpha.
fn sanitize_smart_px(p: [f32; 4]) -> [f32; 4] {
    [
        if p[0].is_finite() { p[0] } else { 0.0 },
        if p[1].is_finite() { p[1] } else { 0.0 },
        if p[2].is_finite() { p[2] } else { 0.0 },
        if p[3].is_finite() {
            p[3].clamp(0.0, 1.0)
        } else {
            0.0
        },
    ]
}

/// Applies premultiplied-alpha HDR Gaussian blur across all four RGBA channels.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Input straight-alpha image.
/// - `f32` - Blur radius in pixels.
///
/// # Returns
///
/// - `Rgba32FImage` - Blurred straight-alpha image.
fn smart_gaussian_blur(img: &Rgba32FImage, radius: f32) -> Rgba32FImage {
    let dims: (u32, u32) = img.dimensions();
    if dims.0 == 0 || dims.1 == 0 {
        return img.clone();
    }
    let n: usize = dims.0 as usize * dims.1 as usize;
    let px: &[[f32; 4]] = img.as_raw().as_chunks::<4>().0;
    if radius <= 0.0 {
        let mut out: Rgba32FImage = Rgba32FImage::new(dims.0, dims.1);
        for (dst, &src_p) in out.as_mut().as_chunks_mut::<4>().0.iter_mut().zip(px) {
            *dst = sanitize_smart_px(src_p);
        }
        return out;
    }
    let mut pr: Vec<f32> = vec![0.0; n];
    let mut pg: Vec<f32> = vec![0.0; n];
    let mut pb: Vec<f32> = vec![0.0; n];
    let mut pa: Vec<f32> = vec![0.0; n];
    for i in 0..n {
        let sp: [f32; 4] = sanitize_smart_px(px[i]);
        let a: f32 = sp[3];
        pr[i] = sp[0] * a;
        pg[i] = sp[1] * a;
        pb[i] = sp[2] * a;
        pa[i] = a;
    }
    let br: Vec<f32> = blur_hdr_plane(&pr, dims, radius);
    let bg: Vec<f32> = blur_hdr_plane(&pg, dims, radius);
    let bb: Vec<f32> = blur_hdr_plane(&pb, dims, radius);
    let ba: Vec<f32> = blur_hdr_plane(&pa, dims, radius);
    let mut out: Rgba32FImage = Rgba32FImage::new(dims.0, dims.1);
    out.as_mut()
        .as_chunks_mut::<4>()
        .0
        .par_iter_mut()
        .enumerate()
        .for_each(|(i, dst): (usize, &mut [f32; 4])| {
            let a: f32 = ba[i].clamp(0.0, 1.0);
            if a > 1.0e-6 {
                let inv_a: f64 = 1.0 / f64::from(a);
                *dst = [
                    saturate_f64_to_f32(f64::from(br[i]) * inv_a),
                    saturate_f64_to_f32(f64::from(bg[i]) * inv_a),
                    saturate_f64_to_f32(f64::from(bb[i]) * inv_a),
                    a,
                ];
            } else {
                *dst = [0.0; 4];
            }
        });
    out
}

/// Bilinearly samples a clamped-edge straight-alpha RGBA pixel at continuous `(x, y)`.
///
/// # Arguments
///
/// - `&[[f32; 4]]` - Source row-major RGBA slice.
/// - `usize` - Image width.
/// - `usize` - Image height.
/// - `f32` - Continuous X coordinate.
/// - `f32` - Continuous Y coordinate.
///
/// # Returns
///
/// - `[f64; 4]` - Premultiplied bilinear RGBA sample `[r*a, g*a, b*a, a]` in double precision.
fn sample_bilinear_premul(src: &[[f32; 4]], w: usize, h: usize, x: f32, y: f32) -> [f64; 4] {
    if w == 0 || h == 0 {
        return [0.0; 4];
    }
    let cx: f32 = x.clamp(0.0, (w - 1) as f32);
    let cy: f32 = y.clamp(0.0, (h - 1) as f32);
    let x0: usize = cx.floor() as usize;
    let y0: usize = cy.floor() as usize;
    let x1: usize = (x0 + 1).min(w - 1);
    let y1: usize = (y0 + 1).min(h - 1);
    let tx: f64 = f64::from(cx - x0 as f32);
    let ty: f64 = f64::from(cy - y0 as f32);
    let w00: f64 = (1.0 - tx) * (1.0 - ty);
    let w10: f64 = tx * (1.0 - ty);
    let w01: f64 = (1.0 - tx) * ty;
    let w11: f64 = tx * ty;
    let p00: [f32; 4] = sanitize_smart_px(src[y0 * w + x0]);
    let p10: [f32; 4] = sanitize_smart_px(src[y0 * w + x1]);
    let p01: [f32; 4] = sanitize_smart_px(src[y1 * w + x0]);
    let p11: [f32; 4] = sanitize_smart_px(src[y1 * w + x1]);
    let a00: f64 = f64::from(p00[3]) * w00;
    let a10: f64 = f64::from(p10[3]) * w10;
    let a01: f64 = f64::from(p01[3]) * w01;
    let a11: f64 = f64::from(p11[3]) * w11;
    [
        f64::from(p00[0]) * a00
            + f64::from(p10[0]) * a10
            + f64::from(p01[0]) * a01
            + f64::from(p11[0]) * a11,
        f64::from(p00[1]) * a00
            + f64::from(p10[1]) * a10
            + f64::from(p01[1]) * a01
            + f64::from(p11[1]) * a11,
        f64::from(p00[2]) * a00
            + f64::from(p10[2]) * a10
            + f64::from(p01[2]) * a01
            + f64::from(p11[2]) * a11,
        a00 + a10 + a01 + a11,
    ]
}

/// Applies directional linear motion blur in parallel.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Source image.
/// - `f32` - Angle in degrees.
/// - `f32` - Total blur distance in pixels.
///
/// # Returns
///
/// - `Rgba32FImage` - Motion-blurred image.
fn smart_motion_blur(img: &Rgba32FImage, angle_deg: f32, distance: f32) -> Rgba32FImage {
    let (w_u32, h_u32): (u32, u32) = img.dimensions();
    let w: usize = w_u32 as usize;
    let h: usize = h_u32 as usize;
    if distance <= 0.25 || w == 0 || h == 0 {
        let mut out: Rgba32FImage = Rgba32FImage::new(w_u32, h_u32);
        for (dst, &src_p) in out
            .as_mut()
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(img.as_raw().as_chunks::<4>().0)
        {
            *dst = sanitize_smart_px(src_p);
        }
        return out;
    }
    let src: &[[f32; 4]] = img.as_raw().as_chunks::<4>().0;
    let rad: f32 = angle_deg.to_radians();
    let dx: f32 = rad.cos();
    let dy: f32 = rad.sin();
    let half_steps: i32 = (distance * 0.5).ceil().clamp(1.0, 64.0) as i32;
    let step_scale: f32 = (distance * 0.5) / half_steps as f32;
    let inv_cnt: f64 = 1.0 / (half_steps * 2 + 1) as f64;
    let mut out: Rgba32FImage = Rgba32FImage::new(w_u32, h_u32);
    out.as_mut()
        .as_chunks_mut::<4>()
        .0
        .par_chunks_mut(w)
        .enumerate()
        .for_each(|(y, row): (usize, &mut [[f32; 4]])| {
            let yf: f32 = y as f32;
            for (x, dst) in row.iter_mut().enumerate() {
                let xf: f32 = x as f32;
                let mut acc: [f64; 4] = [0.0; 4];
                for s in -half_steps..=half_steps {
                    let off: f32 = s as f32 * step_scale;
                    let sample: [f64; 4] =
                        sample_bilinear_premul(src, w, h, xf + dx * off, yf + dy * off);
                    for c in 0..4 {
                        acc[c] += sample[c];
                    }
                }
                let a: f64 = (acc[3] * inv_cnt).clamp(0.0, 1.0);
                if a > 1.0e-6 {
                    let inv_a: f64 = inv_cnt / a;
                    *dst = [
                        saturate_f64_to_f32(acc[0] * inv_a),
                        saturate_f64_to_f32(acc[1] * inv_a),
                        saturate_f64_to_f32(acc[2] * inv_a),
                        a as f32,
                    ];
                } else {
                    *dst = [0.0; 4];
                }
            }
        });
    out
}

/// Applies radial spin or zoom blur around normalized `center` in parallel.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Source image.
/// - `(f32, f32)` - Normalized center coordinates.
/// - `f32` - Strength in `0..=100`.
/// - `bool` - Zoom blur when `true`, spin blur when `false`.
///
/// # Returns
///
/// - `Rgba32FImage` - Radially blurred image.
fn smart_radial_blur(
    img: &Rgba32FImage,
    center: (f32, f32),
    amount: f32,
    zoom: bool,
) -> Rgba32FImage {
    let (w_u32, h_u32): (u32, u32) = img.dimensions();
    let w: usize = w_u32 as usize;
    let h: usize = h_u32 as usize;
    if amount <= 0.01 || w == 0 || h == 0 {
        let mut out: Rgba32FImage = Rgba32FImage::new(w_u32, h_u32);
        for (dst, &src_p) in out
            .as_mut()
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(img.as_raw().as_chunks::<4>().0)
        {
            *dst = sanitize_smart_px(src_p);
        }
        return out;
    }
    let src: &[[f32; 4]] = img.as_raw().as_chunks::<4>().0;
    let cx: f32 = center.0 * w as f32;
    let cy: f32 = center.1 * h as f32;
    let taps: i32 = 16;
    let inv_cnt: f64 = 1.0 / (taps * 2 + 1) as f64;
    let strength: f32 = amount * 0.01;
    let mut out: Rgba32FImage = Rgba32FImage::new(w_u32, h_u32);
    out.as_mut()
        .as_chunks_mut::<4>()
        .0
        .par_chunks_mut(w)
        .enumerate()
        .for_each(|(y, row): (usize, &mut [[f32; 4]])| {
            let dy: f32 = y as f32 - cy;
            for (x, dst) in row.iter_mut().enumerate() {
                let dx: f32 = x as f32 - cx;
                let mut acc: [f64; 4] = [0.0; 4];
                for s in -taps..=taps {
                    let frac: f32 = s as f32 / taps as f32;
                    let (sx, sy): (f32, f32) = if zoom {
                        let scale: f32 = (1.0 - frac * strength * 0.35).max(0.05);
                        (cx + dx * scale, cy + dy * scale)
                    } else {
                        let ang: f32 = frac * strength * 0.55;
                        let ca: f32 = ang.cos();
                        let sa: f32 = ang.sin();
                        (cx + dx * ca - dy * sa, cy + dx * sa + dy * ca)
                    };
                    let sample: [f64; 4] = sample_bilinear_premul(src, w, h, sx, sy);
                    for c in 0..4 {
                        acc[c] += sample[c];
                    }
                }
                let a: f64 = (acc[3] * inv_cnt).clamp(0.0, 1.0);
                if a > 1.0e-6 {
                    let inv_a: f64 = inv_cnt / a;
                    *dst = [
                        saturate_f64_to_f32(acc[0] * inv_a),
                        saturate_f64_to_f32(acc[1] * inv_a),
                        saturate_f64_to_f32(acc[2] * inv_a),
                        a as f32,
                    ];
                } else {
                    *dst = [0.0; 4];
                }
            }
        });
    out
}

/// Deterministic SplitMix64 mixing function for reproducible parallel noise synthesis.
///
/// # Arguments
///
/// - `u64` - Input coordinate/channel seed key.
///
/// # Returns
///
/// - `u64` - Mixed 64-bit hash.
fn noise_hash(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

/// Converts a 64-bit hash to an open-interval unit float in `(1e-7, 1.0)`.
///
/// # Arguments
///
/// - `u64` - Mixed hash value.
///
/// # Returns
///
/// - `f32` - Uniform sample in `(1e-7, 1.0)`.
fn hash_to_unit(h: u64) -> f32 {
    let v: f32 = ((h >> 40) as f32) * (1.0 / 16_777_216.0);
    v.clamp(1.0e-7, 1.0 - 1.0e-7)
}

/// Generates deterministic uniform or Gaussian film noise across an image in parallel.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Input image.
/// - `f32` - Noise amplitude.
/// - `bool` - Gaussian distribution when `true`, uniform when `false`.
/// - `bool` - Monochromatic when `true`, RGB-independent when `false`.
/// - `u64` - PRNG seed.
///
/// # Returns
///
/// - `Rgba32FImage` - Noisy output image.
fn smart_add_noise(
    img: &Rgba32FImage,
    amount: f32,
    gaussian: bool,
    monochromatic: bool,
    seed: u64,
) -> Rgba32FImage {
    let (w, h): (u32, u32) = img.dimensions();
    let src: &[[f32; 4]] = img.as_raw().as_chunks::<4>().0;
    let mut out: Rgba32FImage = Rgba32FImage::new(w, h);
    if amount <= 0.0 || w == 0 || h == 0 {
        for (dst, &src_p) in out.as_mut().as_chunks_mut::<4>().0.iter_mut().zip(src) {
            *dst = sanitize_smart_px(src_p);
        }
        return out;
    }
    let sample_one: &(dyn Fn(u64) -> f32 + Sync) = &|key: u64| -> f32 {
        let h1: u64 = noise_hash(key);
        if gaussian {
            let u1: f32 = hash_to_unit(h1);
            let u2: f32 = hash_to_unit(noise_hash(h1 ^ 0xa5a5_5a5a_f0f0_0f0f));
            (-2.0 * u1.ln()).sqrt() * (TAU * u2).cos() * amount
        } else {
            (hash_to_unit(h1) * 2.0 - 1.0) * amount
        }
    };
    out.as_mut()
        .as_chunks_mut::<4>()
        .0
        .par_iter_mut()
        .enumerate()
        .for_each(|(i, dst): (usize, &mut [f32; 4])| {
            let p: [f32; 4] = sanitize_smart_px(src[i]);
            let base_key: u64 = seed ^ ((i as u64).wrapping_mul(0x517c_c1b7_2722_0a95));
            if monochromatic {
                let d: f64 = f64::from(sample_one(base_key));
                *dst = [
                    saturate_f64_to_f32(f64::from(p[0]) + d),
                    saturate_f64_to_f32(f64::from(p[1]) + d),
                    saturate_f64_to_f32(f64::from(p[2]) + d),
                    p[3],
                ];
            } else {
                let dr: f64 = f64::from(sample_one(base_key));
                let dg: f64 = f64::from(sample_one(base_key ^ 1));
                let db: f64 = f64::from(sample_one(base_key ^ 2));
                *dst = [
                    saturate_f64_to_f32(f64::from(p[0]) + dr),
                    saturate_f64_to_f32(f64::from(p[1]) + dg),
                    saturate_f64_to_f32(f64::from(p[2]) + db),
                    p[3],
                ];
            }
        });
    out
}

/// Applies per-channel square-window median filtering in parallel.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Input image.
/// - `u32` - Half-window radius in `1..=16`.
///
/// # Returns
///
/// - `Rgba32FImage` - Median-filtered image.
fn smart_median(img: &Rgba32FImage, radius: u32) -> Rgba32FImage {
    let (w_u32, h_u32): (u32, u32) = img.dimensions();
    let w: usize = w_u32 as usize;
    let h: usize = h_u32 as usize;
    if w == 0 || h == 0 {
        return img.clone();
    }
    let r: isize = radius.clamp(1, MAX_SMART_MEDIAN_RADIUS) as isize;
    let src: &[[f32; 4]] = img.as_raw().as_chunks::<4>().0;
    let mut out: Rgba32FImage = Rgba32FImage::new(w_u32, h_u32);
    let win_cap: usize = ((2 * r + 1) * (2 * r + 1)) as usize;
    out.as_mut()
        .as_chunks_mut::<4>()
        .0
        .par_chunks_mut(w)
        .enumerate()
        .for_each(|(y, row): (usize, &mut [[f32; 4]])| {
            let mut vr: Vec<f32> = Vec::with_capacity(win_cap);
            let mut vg: Vec<f32> = Vec::with_capacity(win_cap);
            let mut vb: Vec<f32> = Vec::with_capacity(win_cap);
            let y0: usize = (y as isize - r).max(0) as usize;
            let y1: usize = (y as isize + r).min(h as isize - 1) as usize;
            for (x, dst) in row.iter_mut().enumerate() {
                vr.clear();
                vg.clear();
                vb.clear();
                let x0: usize = (x as isize - r).max(0) as usize;
                let x1: usize = (x as isize + r).min(w as isize - 1) as usize;
                for sy in y0..=y1 {
                    let srow: &[[f32; 4]] = &src[sy * w..(sy + 1) * w];
                    for p in &srow[x0..=x1] {
                        let sp: [f32; 4] = sanitize_smart_px(*p);
                        vr.push(sp[0]);
                        vg.push(sp[1]);
                        vb.push(sp[2]);
                    }
                }
                let mid: usize = vr.len() / 2;
                let (_, med_r, _): (&mut [f32], &mut f32, &mut [f32]) =
                    vr.select_nth_unstable_by(mid, |a: &f32, b: &f32| a.total_cmp(b));
                let (_, med_g, _): (&mut [f32], &mut f32, &mut [f32]) =
                    vg.select_nth_unstable_by(mid, |a: &f32, b: &f32| a.total_cmp(b));
                let (_, med_b, _): (&mut [f32], &mut f32, &mut [f32]) =
                    vb.select_nth_unstable_by(mid, |a: &f32, b: &f32| a.total_cmp(b));
                let orig_a: f32 = sanitize_smart_px(src[y * w + x])[3];
                *dst = [*med_r, *med_g, *med_b, orig_a];
            }
        });
    out
}

/// Applies directional relief emboss centered at neutral `0.5` in parallel.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Input image.
/// - `f32` - Illumination angle in degrees.
/// - `u32` - Offset step height in pixels.
/// - `f32` - Amplification factor.
///
/// # Returns
///
/// - `Rgba32FImage` - Embossed output image.
fn smart_emboss(img: &Rgba32FImage, angle_deg: f32, height: u32, amount: f32) -> Rgba32FImage {
    let (w_u32, h_u32): (u32, u32) = img.dimensions();
    let w: usize = w_u32 as usize;
    let h: usize = h_u32 as usize;
    if w == 0 || h == 0 {
        return img.clone();
    }
    let src: &[[f32; 4]] = img.as_raw().as_chunks::<4>().0;
    let rad: f32 = angle_deg.to_radians();
    let ox: f32 = rad.cos() * height as f32;
    let oy: f32 = rad.sin() * height as f32;
    let mut out: Rgba32FImage = Rgba32FImage::new(w_u32, h_u32);
    out.as_mut()
        .as_chunks_mut::<4>()
        .0
        .par_chunks_mut(w)
        .enumerate()
        .for_each(|(y, row): (usize, &mut [[f32; 4]])| {
            let yf: f32 = y as f32;
            for (x, dst) in row.iter_mut().enumerate() {
                let xf: f32 = x as f32;
                let p_plus: [f64; 4] = sample_bilinear_premul(src, w, h, xf + ox, yf + oy);
                let p_minus: [f64; 4] = sample_bilinear_premul(src, w, h, xf - ox, yf - oy);
                let r_p: f64 = if p_plus[3] > 1.0e-6 {
                    p_plus[0] / p_plus[3]
                } else {
                    0.0
                };
                let g_p: f64 = if p_plus[3] > 1.0e-6 {
                    p_plus[1] / p_plus[3]
                } else {
                    0.0
                };
                let b_p: f64 = if p_plus[3] > 1.0e-6 {
                    p_plus[2] / p_plus[3]
                } else {
                    0.0
                };
                let r_m: f64 = if p_minus[3] > 1.0e-6 {
                    p_minus[0] / p_minus[3]
                } else {
                    0.0
                };
                let g_m: f64 = if p_minus[3] > 1.0e-6 {
                    p_minus[1] / p_minus[3]
                } else {
                    0.0
                };
                let b_m: f64 = if p_minus[3] > 1.0e-6 {
                    p_minus[2] / p_minus[3]
                } else {
                    0.0
                };
                let amt: f64 = f64::from(amount);
                *dst = [
                    saturate_f64_to_f32(0.5 + (r_p - r_m) * amt),
                    saturate_f64_to_f32(0.5 + (g_p - g_m) * amt),
                    saturate_f64_to_f32(0.5 + (b_p - b_m) * amt),
                    sanitize_smart_px(src[y * w + x])[3],
                ];
            }
        });
    out
}

/// Bilinearly samples a wrapped-edge straight-alpha RGBA pixel at continuous `(x, y)`.
///
/// # Arguments
///
/// - `&[[f32; 4]]` - Source row-major RGBA slice.
/// - `usize` - Image width.
/// - `usize` - Image height.
/// - `f32` - Continuous X coordinate.
/// - `f32` - Continuous Y coordinate.
///
/// # Returns
///
/// - `[f64; 4]` - Premultiplied bilinear RGBA sample `[r*a, g*a, b*a, a]` in double precision.
fn sample_bilinear_premul_wrap(src: &[[f32; 4]], w: usize, h: usize, x: f32, y: f32) -> [f64; 4] {
    if w == 0 || h == 0 {
        return [0.0; 4];
    }
    let wx: f32 = x.rem_euclid(w as f32);
    let wy: f32 = y.rem_euclid(h as f32);
    let x0: usize = (wx.floor() as usize) % w;
    let y0: usize = (wy.floor() as usize) % h;
    let x1: usize = (x0 + 1) % w;
    let y1: usize = (y0 + 1) % h;
    let tx: f64 = f64::from(wx - wx.floor());
    let ty: f64 = f64::from(wy - wy.floor());
    let w00: f64 = (1.0 - tx) * (1.0 - ty);
    let w10: f64 = tx * (1.0 - ty);
    let w01: f64 = (1.0 - tx) * ty;
    let w11: f64 = tx * ty;
    let p00: [f32; 4] = sanitize_smart_px(src[y0 * w + x0]);
    let p10: [f32; 4] = sanitize_smart_px(src[y0 * w + x1]);
    let p01: [f32; 4] = sanitize_smart_px(src[y1 * w + x0]);
    let p11: [f32; 4] = sanitize_smart_px(src[y1 * w + x1]);
    let a00: f64 = f64::from(p00[3]) * w00;
    let a10: f64 = f64::from(p10[3]) * w10;
    let a01: f64 = f64::from(p01[3]) * w01;
    let a11: f64 = f64::from(p11[3]) * w11;
    [
        f64::from(p00[0]) * a00
            + f64::from(p10[0]) * a10
            + f64::from(p01[0]) * a01
            + f64::from(p11[0]) * a11,
        f64::from(p00[1]) * a00
            + f64::from(p10[1]) * a10
            + f64::from(p01[1]) * a01
            + f64::from(p11[1]) * a11,
        f64::from(p00[2]) * a00
            + f64::from(p10[2]) * a10
            + f64::from(p01[2]) * a01
            + f64::from(p11[2]) * a11,
        a00 + a10 + a01 + a11,
    ]
}

/// Bilinearly samples a normalized `[r, g]` displacement map at UV `(u, v)` in `[0, 1]`.
///
/// # Arguments
///
/// - `&[[f32; 2]]` - Row-major `[r, g]` displacement samples.
/// - `usize` - Map width.
/// - `usize` - Map height.
/// - `f32` - Normalized horizontal coordinate `u`.
/// - `f32` - Normalized vertical coordinate `v`.
///
/// # Returns
///
/// - `[f32; 2]` - Interpolated `[r, g]` channels in `0..=1`.
fn sample_displacement_rg(map: &[[f32; 2]], mw: usize, mh: usize, u: f32, v: f32) -> [f32; 2] {
    let fx: f32 = (u * mw as f32 - 0.5).clamp(0.0, (mw.saturating_sub(1)) as f32);
    let fy: f32 = (v * mh as f32 - 0.5).clamp(0.0, (mh.saturating_sub(1)) as f32);
    let x0: usize = fx.floor() as usize;
    let y0: usize = fy.floor() as usize;
    let x1: usize = (x0 + 1).min(mw - 1);
    let y1: usize = (y0 + 1).min(mh - 1);
    let tx: f32 = fx - x0 as f32;
    let ty: f32 = fy - y0 as f32;
    let w00: f32 = (1.0 - tx) * (1.0 - ty);
    let w10: f32 = tx * (1.0 - ty);
    let w01: f32 = (1.0 - tx) * ty;
    let w11: f32 = tx * ty;
    let m00: [f32; 2] = map[y0 * mw + x0];
    let m10: [f32; 2] = map[y0 * mw + x1];
    let m01: [f32; 2] = map[y1 * mw + x0];
    let m11: [f32; 2] = map[y1 * mw + x1];
    let r: f32 = m00[0] * w00 + m10[0] * w10 + m01[0] * w01 + m11[0] * w11;
    let g: f32 = m00[1] * w00 + m10[1] * w10 + m01[1] * w01 + m11[1] * w11;
    [
        if r.is_finite() {
            r.clamp(0.0, 1.0)
        } else {
            0.5
        },
        if g.is_finite() {
            g.clamp(0.0, 1.0)
        } else {
            0.5
        },
    ]
}

/// Applies a UV displacement warp driven by a 2-channel `[r, g]` displacement map in parallel.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Source image.
/// - `(f32, f32)` - `(scale_x, scale_y)` peak pixel displacement.
/// - `bool` - Toroidal UV wrap when `true`, edge clamp when `false`.
/// - `(u32, u32)` - Displacement map `(width, height)`.
/// - `&[[f32; 2]]` - Row-major `[r, g]` displacement samples centered at `0.5`.
///
/// # Returns
///
/// - `Rgba32FImage` - Displaced RGBA32F output image.
fn smart_displacement_map(
    img: &Rgba32FImage,
    scale: (f32, f32),
    wrap: bool,
    map_dims: (u32, u32),
    map_rg: &[[f32; 2]],
) -> Rgba32FImage {
    let (w_u32, h_u32): (u32, u32) = img.dimensions();
    let w: usize = w_u32 as usize;
    let h: usize = h_u32 as usize;
    let mw: usize = map_dims.0 as usize;
    let mh: usize = map_dims.1 as usize;
    let empty_img: bool = w == 0 || h == 0;
    let empty_map: bool = mw == 0 || mh == 0;
    let bad_dims: bool = empty_img || empty_map;
    if bad_dims || map_rg.len() != mw * mh {
        let mut out: Rgba32FImage = Rgba32FImage::new(w_u32, h_u32);
        for (dst, &src_p) in out
            .as_mut()
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(img.as_raw().as_chunks::<4>().0)
        {
            *dst = sanitize_smart_px(src_p);
        }
        return out;
    }
    let src: &[[f32; 4]] = img.as_raw().as_chunks::<4>().0;
    let inv_w: f32 = 1.0 / w as f32;
    let inv_h: f32 = 1.0 / h as f32;
    let mut out: Rgba32FImage = Rgba32FImage::new(w_u32, h_u32);
    out.as_mut()
        .as_chunks_mut::<4>()
        .0
        .par_chunks_mut(w)
        .enumerate()
        .for_each(|(y, row): (usize, &mut [[f32; 4]])| {
            let yf: f32 = y as f32;
            let v: f32 = (yf + 0.5) * inv_h;
            for (x, dst) in row.iter_mut().enumerate() {
                let xf: f32 = x as f32;
                let u: f32 = (xf + 0.5) * inv_w;
                let rg: [f32; 2] = sample_displacement_rg(map_rg, mw, mh, u, v);
                let sx: f32 = xf + (rg[0] - 0.5) * 2.0 * scale.0;
                let sy: f32 = yf + (rg[1] - 0.5) * 2.0 * scale.1;
                let premul: [f64; 4] = if wrap {
                    sample_bilinear_premul_wrap(src, w, h, sx, sy)
                } else {
                    sample_bilinear_premul(src, w, h, sx, sy)
                };
                let a: f64 = premul[3].clamp(0.0, 1.0);
                if a > 1.0e-6 {
                    let inv_a: f64 = 1.0 / a;
                    *dst = [
                        saturate_f64_to_f32(premul[0] * inv_a),
                        saturate_f64_to_f32(premul[1] * inv_a),
                        saturate_f64_to_f32(premul[2] * inv_a),
                        a as f32,
                    ];
                } else {
                    *dst = [0.0; 4];
                }
            }
        });
    out
}

/// Builds a normalized 4x4 supersampled circular or polygonal iris bokeh convolution kernel.
///
/// # Arguments
///
/// - `f32` - Aperture radius in pixels (`> 0`).
/// - `u32` - Blade count (`0` for circle, `3..=12` for regular N-gon).
/// - `f32` - Iris rotation angle in degrees.
///
/// # Returns
///
/// - `(Vec<f32>, usize)` - Row-major normalized kernel summing to `1.0` and its odd side length.
fn build_bokeh_kernel(radius: f32, blades: u32, rotation_deg: f32) -> (Vec<f32>, usize) {
    let r_int: usize = radius.ceil().max(1.0) as usize;
    let k: usize = 2 * r_int + 1;
    let r_f64: f64 = f64::from(radius);
    let r2: f64 = r_f64 * r_f64;
    let rot: f64 = f64::from(rotation_deg).to_radians();
    let cos_r: f64 = rot.cos();
    let sin_r: f64 = rot.sin();
    let pi_d: f64 = f64::from(PI);
    let sector: f64 = if blades >= 3 {
        (2.0 * pi_d) / f64::from(blades)
    } else {
        0.0
    };
    let inradius: f64 = if blades >= 3 {
        r_f64 * (pi_d / f64::from(blades)).cos()
    } else {
        r_f64
    };
    let mut raw: Vec<f64> = vec![0.0; k * k];
    let mut sum: f64 = 0.0;
    for ky in 0..k {
        let base_y: f64 = ky as f64 - r_int as f64;
        for kx in 0..k {
            let base_x: f64 = kx as f64 - r_int as f64;
            let mut hits: f64 = 0.0;
            for sy in 0..4 {
                let dy: f64 = base_y + ((sy as f64 + 0.5) * 0.25 - 0.5);
                for sx in 0..4 {
                    let dx: f64 = base_x + ((sx as f64 + 0.5) * 0.25 - 0.5);
                    let inside: bool = if blades == 0 {
                        dx * dx + dy * dy <= r2
                    } else {
                        let rx: f64 = dx * cos_r + dy * sin_r;
                        let ry: f64 = -dx * sin_r + dy * cos_r;
                        let dist: f64 = rx.hypot(ry);
                        if dist <= 1.0e-12 {
                            true
                        } else {
                            let ang: f64 = ry.atan2(rx);
                            let folded: f64 =
                                ((ang + 0.5 * sector).rem_euclid(sector)) - 0.5 * sector;
                            dist * folded.cos() <= inradius
                        }
                    };
                    if inside {
                        hits += 1.0;
                    }
                }
            }
            let w_val: f64 = hits * 0.0625;
            raw[ky * k + kx] = w_val;
            sum += w_val;
        }
    }
    let inv_sum: f64 = if sum > 0.0 { 1.0 / sum } else { 1.0 };
    let ker: Vec<f32> = raw.into_iter().map(|v: f64| (v * inv_sum) as f32).collect();
    (ker, k)
}

/// Applies polygonal bokeh Lens Blur using `ImageMath::fft_convolve_2d` with premultiplied alpha and HDR scaling.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Source straight-alpha image.
/// - `f32` - Bokeh aperture radius in `0..=32`.
/// - `u32` - Iris blade count (`0` or `3..=12`).
/// - `f32` - Iris rotation angle in degrees.
/// - `f32` - Specular highlight bloom strength in `0..=1`.
/// - `f32` - Specular luminance threshold in `0..=10`.
///
/// # Returns
///
/// - `Rgba32FImage` - Bokeh-blurred linear straight-alpha image.
fn smart_lens_blur(
    img: &Rgba32FImage,
    radius: f32,
    blades: u32,
    rotation_deg: f32,
    specular_brightness: f32,
    specular_threshold: f32,
) -> Rgba32FImage {
    let (w, h): (u32, u32) = img.dimensions();
    if w == 0 || h == 0 || radius <= 1.0e-4 {
        return img.clone();
    }
    let w_usize: usize = w as usize;
    let h_usize: usize = h as usize;
    let n: usize = w_usize * h_usize;
    let src: &[[f32; 4]] = img.as_raw().as_chunks::<4>().0;
    let mut all_opaque: bool = true;
    let mut max_abs: f64 = 0.0;
    for &p in src {
        let s: [f32; 4] = sanitize_smart_px(p);
        if s[3] < 1.0 {
            all_opaque = false;
        }
        let m: f64 = f64::from(s[0].abs().max(s[1].abs()).max(s[2].abs()));
        if m > max_abs {
            max_abs = m;
        }
    }
    let (scale, inv_scale): (f64, f64) = if max_abs > 1.0e15 {
        (1.0e6 / max_abs, max_abs / 1.0e6)
    } else {
        (1.0, 1.0)
    };
    let mut pr: Vec<f32> = vec![0.0; n];
    let mut pg: Vec<f32> = vec![0.0; n];
    let mut pb: Vec<f32> = vec![0.0; n];
    let mut pa: Vec<f32> = if all_opaque { Vec::new() } else { vec![0.0; n] };
    let spec_b: f64 = f64::from(specular_brightness);
    let spec_t: f64 = f64::from(specular_threshold);
    for (i, &p) in src.iter().enumerate() {
        let s: [f32; 4] = sanitize_smart_px(p);
        let a: f64 = f64::from(s[3]);
        let mut r: f64 = f64::from(s[0]);
        let mut g: f64 = f64::from(s[1]);
        let mut b: f64 = f64::from(s[2]);
        if spec_b > 0.0 {
            let lum: f64 = 0.2126 * r + 0.7152 * g + 0.0722 * b;
            if lum > spec_t {
                let excess: f64 = (lum - spec_t) * spec_b * 4.0;
                let gain: f64 = 1.0 + excess / lum.max(1.0e-6);
                r *= gain;
                g *= gain;
                b *= gain;
            }
        }
        pr[i] = saturate_f64_to_f32(r * a * scale);
        pg[i] = saturate_f64_to_f32(g * a * scale);
        pb[i] = saturate_f64_to_f32(b * a * scale);
        if !all_opaque {
            pa[i] = s[3];
        }
    }
    let (ker, k_size): (Vec<f32>, usize) = build_bokeh_kernel(radius, blades, rotation_deg);
    let mut convolved: Vec<Vec<f32>> = [pr, pg, pb, pa]
        .into_par_iter()
        .map(|plane: Vec<f32>| {
            if plane.is_empty() {
                plane
            } else {
                ImageMath::fft_convolve_2d(&plane, w_usize, h_usize, &ker, k_size, k_size)
                    .unwrap_or(plane)
            }
        })
        .collect();
    let ca: Vec<f32> = convolved.pop().unwrap_or_default();
    let cb: Vec<f32> = convolved.pop().unwrap_or_default();
    let cg: Vec<f32> = convolved.pop().unwrap_or_default();
    let cr: Vec<f32> = convolved.pop().unwrap_or_default();
    let mut out: Rgba32FImage = Rgba32FImage::new(w, h);
    out.as_mut()
        .as_chunks_mut::<4>()
        .0
        .par_iter_mut()
        .enumerate()
        .for_each(|(i, dst): (usize, &mut [f32; 4])| {
            if all_opaque {
                *dst = [
                    saturate_f64_to_f32(f64::from(cr[i]) * inv_scale),
                    saturate_f64_to_f32(f64::from(cg[i]) * inv_scale),
                    saturate_f64_to_f32(f64::from(cb[i]) * inv_scale),
                    1.0,
                ];
            } else {
                let raw_a: f64 = f64::from(ca[i]);
                if !raw_a.is_finite() || raw_a <= 1.0e-6 {
                    *dst = [0.0; 4];
                } else {
                    let inv_a: f64 = inv_scale / raw_a;
                    *dst = [
                        saturate_f64_to_f32(f64::from(cr[i]) * inv_a),
                        saturate_f64_to_f32(f64::from(cg[i]) * inv_a),
                        saturate_f64_to_f32(f64::from(cb[i]) * inv_a),
                        raw_a.clamp(0.0, 1.0) as f32,
                    ];
                }
            }
        });
    out
}

/// Applies O(1) Van Herk rectangular Minimum or Maximum morphological filtering via `darkroom-core`.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Source straight-alpha image.
/// - `u32` - Square window half-width in `0..=64`.
/// - `bool` - Maximum (dilation) when `true`, Minimum (erosion) when `false`.
///
/// # Returns
///
/// - `Rgba32FImage` - Morphologically filtered image.
fn smart_morph_rect(img: &Rgba32FImage, radius: u32, dilate: bool) -> Rgba32FImage {
    let (w, h): (u32, u32) = img.dimensions();
    if w == 0 || h == 0 || radius == 0 {
        return img.clone();
    }
    let w_usize: usize = w as usize;
    let h_usize: usize = h as usize;
    let n: usize = w_usize * h_usize;
    let src: &[[f32; 4]] = img.as_raw().as_chunks::<4>().0;
    let all_opaque: bool = src
        .iter()
        .all(|&p: &[f32; 4]| sanitize_smart_px(p)[3] == 1.0);
    let mut pr: Vec<f32> = vec![0.0; n];
    let mut pg: Vec<f32> = vec![0.0; n];
    let mut pb: Vec<f32> = vec![0.0; n];
    let mut pa: Vec<f32> = if all_opaque { Vec::new() } else { vec![0.0; n] };
    for (i, &p) in src.iter().enumerate() {
        let s: [f32; 4] = sanitize_smart_px(p);
        if all_opaque {
            pr[i] = s[0];
            pg[i] = s[1];
            pb[i] = s[2];
        } else {
            let a: f64 = f64::from(s[3]);
            pr[i] = saturate_f64_to_f32(f64::from(s[0]) * a);
            pg[i] = saturate_f64_to_f32(f64::from(s[1]) * a);
            pb[i] = saturate_f64_to_f32(f64::from(s[2]) * a);
            pa[i] = s[3];
        }
    }
    let r: usize = radius as usize;
    let mut morphed: Vec<Vec<f32>> = [pr, pg, pb, pa]
        .into_par_iter()
        .map(|plane: Vec<f32>| {
            if plane.is_empty() {
                plane
            } else if dilate {
                ImageMath::dilate_rect_plane(&plane, w_usize, h_usize, r).unwrap_or(plane)
            } else {
                ImageMath::erode_rect_plane(&plane, w_usize, h_usize, r).unwrap_or(plane)
            }
        })
        .collect();
    let ma: Vec<f32> = morphed.pop().unwrap_or_default();
    let mb: Vec<f32> = morphed.pop().unwrap_or_default();
    let mg: Vec<f32> = morphed.pop().unwrap_or_default();
    let mr: Vec<f32> = morphed.pop().unwrap_or_default();
    let mut out: Rgba32FImage = Rgba32FImage::new(w, h);
    out.as_mut()
        .as_chunks_mut::<4>()
        .0
        .par_iter_mut()
        .enumerate()
        .for_each(|(i, dst): (usize, &mut [f32; 4])| {
            if all_opaque {
                *dst = [mr[i], mg[i], mb[i], 1.0];
            } else {
                let raw_a: f64 = f64::from(ma[i]);
                if !raw_a.is_finite() || raw_a <= 1.0e-6 {
                    *dst = [0.0; 4];
                } else {
                    let inv_a: f64 = 1.0 / raw_a;
                    *dst = [
                        saturate_f64_to_f32(f64::from(mr[i]) * inv_a),
                        saturate_f64_to_f32(f64::from(mg[i]) * inv_a),
                        saturate_f64_to_f32(f64::from(mb[i]) * inv_a),
                        raw_a.clamp(0.0, 1.0) as f32,
                    ];
                }
            }
        });
    out
}

/// Executes a single [`SmartFilterKind`] on an RGBA32F image.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Input image.
/// - `&SmartFilterKind` - Filter operation and parameters.
///
/// # Returns
///
/// - `Rgba32FImage` - Filtered result image.
pub(crate) fn run_smart_filter_kind(img: &Rgba32FImage, kind: &SmartFilterKind) -> Rgba32FImage {
    match kind {
        SmartFilterKind::GaussianBlur { radius } => smart_gaussian_blur(img, *radius),
        SmartFilterKind::UnsharpMask {
            amount,
            radius,
            threshold,
        } => {
            let blurred: Rgba32FImage = smart_gaussian_blur(img, *radius);
            let src: &[[f32; 4]] = img.as_raw().as_chunks::<4>().0;
            let blur: &[[f32; 4]] = blurred.as_raw().as_chunks::<4>().0;
            let (w, h): (u32, u32) = img.dimensions();
            let mut out: Rgba32FImage = Rgba32FImage::new(w, h);
            let amt: f32 = *amount;
            let thr: f32 = *threshold;
            out.as_mut()
                .as_chunks_mut::<4>()
                .0
                .par_iter_mut()
                .enumerate()
                .for_each(|(i, dst): (usize, &mut [f32; 4])| {
                    let s: [f32; 4] = sanitize_smart_px(src[i]);
                    let b: [f32; 4] = sanitize_smart_px(blur[i]);
                    let mut res: [f32; 4] = s;
                    for c in 0..3 {
                        let diff: f64 = f64::from(s[c]) - f64::from(b[c]);
                        if diff.abs() >= f64::from(thr) {
                            res[c] = saturate_f64_to_f32(f64::from(s[c]) + diff * f64::from(amt));
                        }
                    }
                    *dst = res;
                });
            out
        }
        SmartFilterKind::HighPass { radius } => {
            let blurred: Rgba32FImage = smart_gaussian_blur(img, *radius);
            let src: &[[f32; 4]] = img.as_raw().as_chunks::<4>().0;
            let blur: &[[f32; 4]] = blurred.as_raw().as_chunks::<4>().0;
            let (w, h): (u32, u32) = img.dimensions();
            let mut out: Rgba32FImage = Rgba32FImage::new(w, h);
            out.as_mut()
                .as_chunks_mut::<4>()
                .0
                .par_iter_mut()
                .enumerate()
                .for_each(|(i, dst): (usize, &mut [f32; 4])| {
                    let s: [f32; 4] = sanitize_smart_px(src[i]);
                    let b: [f32; 4] = sanitize_smart_px(blur[i]);
                    *dst = [
                        saturate_f64_to_f32(0.5 + (f64::from(s[0]) - f64::from(b[0]))),
                        saturate_f64_to_f32(0.5 + (f64::from(s[1]) - f64::from(b[1]))),
                        saturate_f64_to_f32(0.5 + (f64::from(s[2]) - f64::from(b[2]))),
                        s[3],
                    ];
                });
            out
        }
        SmartFilterKind::MotionBlur {
            angle_deg,
            distance,
        } => smart_motion_blur(img, *angle_deg, *distance),
        SmartFilterKind::RadialBlur {
            center,
            amount,
            zoom,
        } => smart_radial_blur(img, *center, *amount, *zoom),
        SmartFilterKind::AddNoise {
            amount,
            gaussian,
            monochromatic,
            seed,
        } => smart_add_noise(img, *amount, *gaussian, *monochromatic, *seed),
        SmartFilterKind::Median { radius } => smart_median(img, *radius),
        SmartFilterKind::Emboss {
            angle_deg,
            height,
            amount,
        } => smart_emboss(img, *angle_deg, *height, *amount),
        SmartFilterKind::DisplacementMap {
            scale_x,
            scale_y,
            wrap,
            map_width,
            map_height,
            map_rg,
        } => smart_displacement_map(
            img,
            (*scale_x, *scale_y),
            *wrap,
            (*map_width, *map_height),
            map_rg,
        ),
        SmartFilterKind::LensBlur {
            radius,
            blades,
            rotation_deg,
            specular_brightness,
            specular_threshold,
        } => smart_lens_blur(
            img,
            *radius,
            *blades,
            *rotation_deg,
            *specular_brightness,
            *specular_threshold,
        ),
        SmartFilterKind::Minimum { radius } => smart_morph_rect(img, *radius, false),
        SmartFilterKind::Maximum { radius } => smart_morph_rect(img, *radius, true),
    }
}

/// Applies a commercial pixel filter (`HighPass`, `MotionBlur`, `RadialBlur`, `DisplacementMap`) directly to the active layer respecting locks and selection.
///
/// # Arguments
///
/// - `&mut State` - Target document state.
/// - `&SmartFilterKind` - Validated filter specification.
///
/// # Returns
///
/// - `Result<(), String>` - Completion status or validation/lock error.
pub(crate) fn apply_commercial_filter(
    state: &mut State,
    kind: &SmartFilterKind,
) -> Result<(), String> {
    kind.validate()?;
    let active: usize = state.get_active();
    if state.get_layers()[active].get_lock_pixels() {
        return Err(ERROR_PIXELS_LOCKED.to_owned());
    }
    let lock_alpha: bool = state.get_layers()[active].get_lock_alpha();
    let src_img: Rgba32FImage = state.get_layers()[active].source_image().clone();
    let mut filtered: Rgba32FImage = run_smart_filter_kind(&src_img, kind);
    let src_px: &[[f32; 4]] = src_img.as_raw().as_chunks::<4>().0;
    let selection: Option<Arc<[f32]>> = state.get_selection_arc();
    filtered
        .as_mut()
        .as_chunks_mut::<4>()
        .0
        .par_iter_mut()
        .enumerate()
        .for_each(|(i, dst): (usize, &mut [f32; 4])| {
            let orig: [f32; 4] = src_px[i];
            let sel: f32 = selection
                .as_ref()
                .map_or(1.0, |s: &Arc<[f32]>| s[i].clamp(0.0, 1.0));
            if sel <= 0.0 {
                *dst = orig;
                return;
            }
            if sel < 1.0 {
                let clean: [f32; 4] = sanitize_smart_px(orig);
                let sf: f64 = f64::from(sel);
                let inv_sf: f64 = 1.0 - sf;
                for c in 0..3 {
                    dst[c] =
                        saturate_f64_to_f32(f64::from(clean[c]) * inv_sf + f64::from(dst[c]) * sf);
                }
                dst[3] = (clean[3] + (dst[3] - clean[3]) * sel).clamp(0.0, 1.0);
            }
            if lock_alpha {
                dst[3] = sanitize_smart_px(orig)[3];
            }
        });
    state.get_mut_layers()[active].set_image(Arc::new(filtered));
    Ok(())
}

/// Evaluates a [`SmartObject`] from immutable source through cumulative homography and enabled filters.
///
/// # Arguments
///
/// - `&SmartObject` - Smart Object descriptor.
/// - `(u32, u32)` - Target canvas `(width, height)`.
///
/// # Returns
///
/// - `Result<Rgba32FImage, String>` - Rendered canvas image or error.
pub(crate) fn render_smart_object(
    smart: &SmartObject,
    dims: (u32, u32),
) -> Result<Rgba32FImage, String> {
    let src: &Rgba32FImage = smart.source_image();
    let mat: [[f64; 3]; 3] = smart.get_transform();
    let mut current: Rgba32FImage = if src.dimensions() == dims && is_identity_matrix(mat) {
        src.clone()
    } else {
        Resampler::warp_homography(src, mat, dims.0, dims.1, smart.get_resample_filter())?
    };
    let w: usize = dims.0 as usize;
    if w == 0 || dims.1 == 0 {
        return Ok(current);
    }
    for filter in smart.get_filters() {
        if !filter.get_enabled() || filter.get_opacity() <= 0.0 {
            continue;
        }
        let filtered: Rgba32FImage = run_smart_filter_kind(&current, filter.get_kind());
        let op: f32 = filter.get_opacity().clamp(0.0, 1.0);
        let blend: Blend = filter.get_blend();
        if blend == Blend::Normal && op >= 1.0 {
            current = filtered;
            continue;
        }
        let mode: BlendMode = blend.to_core_mode();
        let filt_px: &[[f32; 4]] = filtered.as_raw().as_chunks::<4>().0;
        current
            .as_mut()
            .as_chunks_mut::<4>()
            .0
            .par_chunks_mut(w)
            .enumerate()
            .for_each(|(y, row): (usize, &mut [[f32; 4]])| {
                let row_off: usize = y * w;
                for (x, dst) in row.iter_mut().enumerate() {
                    let base: [f32; 4] = sanitize_smart_px(*dst);
                    let fpx: [f32; 4] = sanitize_smart_px(filt_px[row_off + x]);
                    let op_f64: f64 = f64::from(op);
                    let inv_op: f64 = 1.0 - op_f64;
                    if blend == Blend::Normal {
                        let a: f32 = base[3] + (fpx[3] - base[3]) * op;
                        *dst = [
                            saturate_f64_to_f32(
                                f64::from(base[0]) * inv_op + f64::from(fpx[0]) * op_f64,
                            ),
                            saturate_f64_to_f32(
                                f64::from(base[1]) * inv_op + f64::from(fpx[1]) * op_f64,
                            ),
                            saturate_f64_to_f32(
                                f64::from(base[2]) * inv_op + f64::from(fpx[2]) * op_f64,
                            ),
                            a.clamp(0.0, 1.0),
                        ];
                    } else {
                        let rgb: [f32; 3] =
                            mode.blend_rgb([base[0], base[1], base[2]], [fpx[0], fpx[1], fpx[2]]);
                        let cr: f64 = f64::from(saturate_f64_to_f32(f64::from(rgb[0])));
                        let cg: f64 = f64::from(saturate_f64_to_f32(f64::from(rgb[1])));
                        let cb: f64 = f64::from(saturate_f64_to_f32(f64::from(rgb[2])));
                        *dst = [
                            saturate_f64_to_f32(f64::from(base[0]) * inv_op + cr * op_f64),
                            saturate_f64_to_f32(f64::from(base[1]) * inv_op + cg * op_f64),
                            saturate_f64_to_f32(f64::from(base[2]) * inv_op + cb * op_f64),
                            base[3],
                        ];
                    }
                }
            });
    }
    Ok(current)
}
