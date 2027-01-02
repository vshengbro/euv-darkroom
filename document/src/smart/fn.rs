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
                    let mut acc: f32 = 0.0;
                    for (ki, &wt) in weights.iter().enumerate() {
                        let sx: usize = (xi + ki as isize - ext_i).clamp(0, max_x) as usize;
                        acc += srow[sx] * wt;
                    }
                    *slot = acc;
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
                    let mut acc: f32 = 0.0;
                    for (ki, &wt) in weights.iter().enumerate() {
                        let sy: usize = (yi + ki as isize - ext_i).clamp(0, max_y) as usize;
                        acc += scol[sy] * wt;
                    }
                    *slot = acc;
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
                let inv_a: f32 = 1.0 / a;
                *dst = [br[i] * inv_a, bg[i] * inv_a, bb[i] * inv_a, a];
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
/// - `[f32; 4]` - Premultiplied bilinear RGBA sample `[r*a, g*a, b*a, a]`.
fn sample_bilinear_premul(src: &[[f32; 4]], w: usize, h: usize, x: f32, y: f32) -> [f32; 4] {
    if w == 0 || h == 0 {
        return [0.0; 4];
    }
    let cx: f32 = x.clamp(0.0, (w - 1) as f32);
    let cy: f32 = y.clamp(0.0, (h - 1) as f32);
    let x0: usize = cx.floor() as usize;
    let y0: usize = cy.floor() as usize;
    let x1: usize = (x0 + 1).min(w - 1);
    let y1: usize = (y0 + 1).min(h - 1);
    let tx: f32 = cx - x0 as f32;
    let ty: f32 = cy - y0 as f32;
    let w00: f32 = (1.0 - tx) * (1.0 - ty);
    let w10: f32 = tx * (1.0 - ty);
    let w01: f32 = (1.0 - tx) * ty;
    let w11: f32 = tx * ty;
    let p00: [f32; 4] = sanitize_smart_px(src[y0 * w + x0]);
    let p10: [f32; 4] = sanitize_smart_px(src[y0 * w + x1]);
    let p01: [f32; 4] = sanitize_smart_px(src[y1 * w + x0]);
    let p11: [f32; 4] = sanitize_smart_px(src[y1 * w + x1]);
    let a00: f32 = p00[3] * w00;
    let a10: f32 = p10[3] * w10;
    let a01: f32 = p01[3] * w01;
    let a11: f32 = p11[3] * w11;
    [
        p00[0] * a00 + p10[0] * a10 + p01[0] * a01 + p11[0] * a11,
        p00[1] * a00 + p10[1] * a10 + p01[1] * a01 + p11[1] * a11,
        p00[2] * a00 + p10[2] * a10 + p01[2] * a01 + p11[2] * a11,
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
    let inv_cnt: f32 = 1.0 / (half_steps * 2 + 1) as f32;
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
                let mut acc: [f32; 4] = [0.0; 4];
                for s in -half_steps..=half_steps {
                    let off: f32 = s as f32 * step_scale;
                    let sample: [f32; 4] =
                        sample_bilinear_premul(src, w, h, xf + dx * off, yf + dy * off);
                    for c in 0..4 {
                        acc[c] += sample[c];
                    }
                }
                let a: f32 = (acc[3] * inv_cnt).clamp(0.0, 1.0);
                if a > 1.0e-6 {
                    let inv_a: f32 = inv_cnt / a;
                    *dst = [acc[0] * inv_a, acc[1] * inv_a, acc[2] * inv_a, a];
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
    let inv_cnt: f32 = 1.0 / (taps * 2 + 1) as f32;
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
                let mut acc: [f32; 4] = [0.0; 4];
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
                    let sample: [f32; 4] = sample_bilinear_premul(src, w, h, sx, sy);
                    for c in 0..4 {
                        acc[c] += sample[c];
                    }
                }
                let a: f32 = (acc[3] * inv_cnt).clamp(0.0, 1.0);
                if a > 1.0e-6 {
                    let inv_a: f32 = inv_cnt / a;
                    *dst = [acc[0] * inv_a, acc[1] * inv_a, acc[2] * inv_a, a];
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
                let d: f32 = sample_one(base_key);
                *dst = [p[0] + d, p[1] + d, p[2] + d, p[3]];
            } else {
                let dr: f32 = sample_one(base_key);
                let dg: f32 = sample_one(base_key ^ 1);
                let db: f32 = sample_one(base_key ^ 2);
                *dst = [p[0] + dr, p[1] + dg, p[2] + db, p[3]];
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
                let p_plus: [f32; 4] = sample_bilinear_premul(src, w, h, xf + ox, yf + oy);
                let p_minus: [f32; 4] = sample_bilinear_premul(src, w, h, xf - ox, yf - oy);
                let r_p: f32 = if p_plus[3] > 1.0e-6 {
                    p_plus[0] / p_plus[3]
                } else {
                    0.0
                };
                let g_p: f32 = if p_plus[3] > 1.0e-6 {
                    p_plus[1] / p_plus[3]
                } else {
                    0.0
                };
                let b_p: f32 = if p_plus[3] > 1.0e-6 {
                    p_plus[2] / p_plus[3]
                } else {
                    0.0
                };
                let r_m: f32 = if p_minus[3] > 1.0e-6 {
                    p_minus[0] / p_minus[3]
                } else {
                    0.0
                };
                let g_m: f32 = if p_minus[3] > 1.0e-6 {
                    p_minus[1] / p_minus[3]
                } else {
                    0.0
                };
                let b_m: f32 = if p_minus[3] > 1.0e-6 {
                    p_minus[2] / p_minus[3]
                } else {
                    0.0
                };
                *dst = [
                    0.5 + (r_p - r_m) * amount,
                    0.5 + (g_p - g_m) * amount,
                    0.5 + (b_p - b_m) * amount,
                    sanitize_smart_px(src[y * w + x])[3],
                ];
            }
        });
    out
}

/// Executes a single [`SmartFilterKind`] on an RGBA32F image.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Input image.
/// - `SmartFilterKind` - Filter operation and parameters.
///
/// # Returns
///
/// - `Rgba32FImage` - Filtered result image.
fn run_smart_filter_kind(img: &Rgba32FImage, kind: SmartFilterKind) -> Rgba32FImage {
    match kind {
        SmartFilterKind::GaussianBlur { radius } => smart_gaussian_blur(img, radius),
        SmartFilterKind::UnsharpMask {
            amount,
            radius,
            threshold,
        } => {
            let blurred: Rgba32FImage = smart_gaussian_blur(img, radius);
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
                    let mut res: [f32; 4] = s;
                    for c in 0..3 {
                        let diff: f32 = s[c] - b[c];
                        if diff.abs() >= threshold {
                            res[c] = s[c] + diff * amount;
                        }
                    }
                    *dst = res;
                });
            out
        }
        SmartFilterKind::HighPass { radius } => {
            let blurred: Rgba32FImage = smart_gaussian_blur(img, radius);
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
                        0.5 + (s[0] - b[0]),
                        0.5 + (s[1] - b[1]),
                        0.5 + (s[2] - b[2]),
                        s[3],
                    ];
                });
            out
        }
        SmartFilterKind::MotionBlur {
            angle_deg,
            distance,
        } => smart_motion_blur(img, angle_deg, distance),
        SmartFilterKind::RadialBlur {
            center,
            amount,
            zoom,
        } => smart_radial_blur(img, center, amount, zoom),
        SmartFilterKind::AddNoise {
            amount,
            gaussian,
            monochromatic,
            seed,
        } => smart_add_noise(img, amount, gaussian, monochromatic, seed),
        SmartFilterKind::Median { radius } => smart_median(img, radius),
        SmartFilterKind::Emboss {
            angle_deg,
            height,
            amount,
        } => smart_emboss(img, angle_deg, height, amount),
    }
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
                    if blend == Blend::Normal {
                        let a: f32 = base[3] + (fpx[3] - base[3]) * op;
                        *dst = [
                            base[0] + (fpx[0] - base[0]) * op,
                            base[1] + (fpx[1] - base[1]) * op,
                            base[2] + (fpx[2] - base[2]) * op,
                            a.clamp(0.0, 1.0),
                        ];
                    } else {
                        let rgb: [f32; 3] =
                            mode.blend_rgb([base[0], base[1], base[2]], [fpx[0], fpx[1], fpx[2]]);
                        *dst = [
                            base[0] + (rgb[0] - base[0]) * op,
                            base[1] + (rgb[1] - base[1]) * op,
                            base[2] + (rgb[2] - base[2]) * op,
                            base[3],
                        ];
                    }
                }
            });
    }
    Ok(current)
}
