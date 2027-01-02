use super::*;

/// Compresses bright galaxy and nebula cores via à-trous B3 wavelet HDR Multiscale Transform.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Linear or stretched straight-alpha input image.
/// - `&HdrMtOptions` - Scale count, iterations, blend amount, gamma, hue and lightness mask settings.
///
/// # Returns
///
/// - `Result<Rgba32FImage, String>` - Core-compressed HDRMT image or validation error.
pub(crate) fn hdr_multiscale_transform(
    image: &Rgba32FImage,
    options: &HdrMtOptions,
) -> Result<Rgba32FImage, String> {
    let (width, height): (u32, u32) = image.dimensions();
    if width == 0 || height == 0 {
        return Err(String::from(HDRMT_EMPTY_ERROR));
    }
    let layers: u32 = options.get_layers();
    if !(2..=8).contains(&layers) {
        return Err(String::from(HDRMT_LAYERS_ERROR));
    }
    let iterations: u32 = options.get_iterations();
    if !(1..=5).contains(&iterations) {
        return Err(String::from(HDRMT_ITERS_ERROR));
    }
    let amount: f32 = options.get_amount();
    if !amount.is_finite() || !(0.0..=1.0).contains(&amount) {
        return Err(String::from(HDRMT_AMOUNT_ERROR));
    }
    let gamma: f32 = options.get_gamma();
    if !gamma.is_finite() || !(0.2..=4.0).contains(&gamma) {
        return Err(String::from(HDRMT_GAMMA_ERROR));
    }
    let w: usize = width as usize;
    let h: usize = height as usize;
    let count: usize = w * h;
    let src_px: &[[f32; 4]] = &image.as_raw().as_chunks::<4>().0[..count];
    let mut output: Rgba32FImage = Rgba32FImage::new(width, height);
    let dst_px: &mut [[f32; 4]] = &mut output.as_mut().as_chunks_mut::<4>().0[..count];
    let chunk: usize = (count / 16).clamp(1024, 32_768);
    if amount == 0.0 {
        dst_px.par_chunks_mut(chunk).enumerate().for_each(
            |(ci, dst_blk): (usize, &mut [[f32; 4]])| {
                let start: usize = ci * chunk;
                let src_blk: &[[f32; 4]] = &src_px[start..start + dst_blk.len()];
                for i in 0..dst_blk.len() {
                    dst_blk[i] = sanitize_passthrough(src_blk[i]);
                }
            },
        );
        return Ok(output);
    }
    let peak: f64 = src_px
        .par_chunks(chunk)
        .map(|blk: &[[f32; 4]]| {
            let mut local_max: f64 = 0.0;
            for &p in blk {
                if p[3].is_finite()
                    && p[3] > 0.0
                    && p[0].is_finite()
                    && p[1].is_finite()
                    && p[2].is_finite()
                {
                    let y: f64 = 0.2126 * f64::from(p[0]).max(0.0)
                        + 0.7152 * f64::from(p[1]).max(0.0)
                        + 0.0722 * f64::from(p[2]).max(0.0);
                    if y > local_max {
                        local_max = y;
                    }
                }
            }
            local_max
        })
        .reduce(|| 0.0, f64::max);
    if !peak.is_finite() || peak <= HDRMT_LUMA_EPS {
        dst_px.par_chunks_mut(chunk).enumerate().for_each(
            |(ci, dst_blk): (usize, &mut [[f32; 4]])| {
                let start: usize = ci * chunk;
                let src_blk: &[[f32; 4]] = &src_px[start..start + dst_blk.len()];
                for i in 0..dst_blk.len() {
                    dst_blk[i] = sanitize_passthrough(src_blk[i]);
                }
            },
        );
        return Ok(output);
    }
    let inv_peak: f64 = 1.0 / peak;
    let mut orig_norm: Vec<f32> = vec![0.0; count];
    orig_norm
        .par_chunks_mut(chunk)
        .enumerate()
        .for_each(|(ci, dst): (usize, &mut [f32])| {
            let start: usize = ci * chunk;
            let src_blk: &[[f32; 4]] = &src_px[start..start + dst.len()];
            for i in 0..dst.len() {
                let p: [f32; 4] = src_blk[i];
                if p[3].is_finite()
                    && p[3] > 0.0
                    && p[0].is_finite()
                    && p[1].is_finite()
                    && p[2].is_finite()
                {
                    let y: f64 = (0.2126 * f64::from(p[0]).max(0.0)
                        + 0.7152 * f64::from(p[1]).max(0.0)
                        + 0.0722 * f64::from(p[2]).max(0.0))
                        * inv_peak;
                    dst[i] = y.clamp(0.0, 1.0) as f32;
                }
            }
        });
    let mut work: Vec<f32> = orig_norm.clone();
    let mut cur: Vec<f32> = vec![0.0; count];
    let mut smooth: Vec<f32> = vec![0.0; count];
    let mut horiz: Vec<f32> = vec![0.0; count];
    let mut detail_sum: Vec<f32> = vec![0.0; count];
    let mut weighted_detail: Vec<f32> = vec![0.0; count];
    let compress_k: f32 = HDRMT_COMPRESS_K * gamma;
    let detail_boost: f32 = HDRMT_DETAIL_BOOST * gamma;
    let use_mask: bool = options.get_lightness_mask();
    let inv_layers: f32 = 1.0 / layers as f32;
    for _ in 0..iterations {
        cur.copy_from_slice(&work);
        detail_sum.fill(0.0);
        weighted_detail.fill(0.0);
        let mut dilation: usize = 1;
        for scale_idx in 0..layers {
            atrous_b3_plane(&cur, &mut smooth, &mut horiz, w, h, dilation);
            let scale_weight: f32 = (layers - scale_idx) as f32 * inv_layers;
            detail_sum
                .par_chunks_mut(chunk)
                .zip(weighted_detail.par_chunks_mut(chunk))
                .enumerate()
                .for_each(|(ci, (d_blk, wd_blk)): (usize, (&mut [f32], &mut [f32]))| {
                    let start: usize = ci * chunk;
                    let c_blk: &[f32] = &cur[start..start + d_blk.len()];
                    let s_blk: &[f32] = &smooth[start..start + d_blk.len()];
                    for i in 0..d_blk.len() {
                        let wj: f32 = c_blk[i] - s_blk[i];
                        d_blk[i] += wj;
                        wd_blk[i] += wj * scale_weight;
                    }
                });
            swap(&mut cur, &mut smooth);
            dilation = dilation.saturating_mul(2);
        }
        work.par_chunks_mut(chunk)
            .enumerate()
            .for_each(|(ci, w_blk): (usize, &mut [f32])| {
                let start: usize = ci * chunk;
                let r_blk: &[f32] = &cur[start..start + w_blk.len()];
                let d_blk: &[f32] = &detail_sum[start..start + w_blk.len()];
                let wd_blk: &[f32] = &weighted_detail[start..start + w_blk.len()];
                for i in 0..w_blk.len() {
                    let res: f32 = r_blk[i].clamp(0.0, 1.0);
                    let m: f32 = if use_mask {
                        let t: f32 = (res / HDRMT_MASK_CEIL).clamp(0.0, 1.0);
                        t * t * (3.0 - 2.0 * t)
                    } else {
                        1.0
                    };
                    let res_full: f32 = res / (1.0 + compress_k * res);
                    let res_comp: f32 = res * (1.0 - m) + res_full * m;
                    let y_hdr: f32 =
                        (res_comp + d_blk[i] + detail_boost * m * res * wd_blk[i]).clamp(0.0, 1.0);
                    w_blk[i] = y_hdr;
                }
            });
    }
    let preserve_hue: bool = options.get_preserve_hue();
    let amt_f64: f64 = f64::from(amount);
    let inv_amt_f64: f64 = 1.0 - amt_f64;
    let max_f32: f64 = f64::from(f32::MAX);
    dst_px
        .par_chunks_mut(chunk)
        .enumerate()
        .for_each(|(ci, dst_blk): (usize, &mut [[f32; 4]])| {
            let start: usize = ci * chunk;
            let src_blk: &[[f32; 4]] = &src_px[start..start + dst_blk.len()];
            let orig_blk: &[f32] = &orig_norm[start..start + dst_blk.len()];
            let new_blk: &[f32] = &work[start..start + dst_blk.len()];
            for i in 0..dst_blk.len() {
                let s: [f32; 4] = sanitize_passthrough(src_blk[i]);
                if s[3] <= 0.0 {
                    dst_blk[i] = s;
                    continue;
                }
                let y0_norm: f64 = f64::from(orig_blk[i]);
                if y0_norm <= HDRMT_LUMA_EPS {
                    dst_blk[i] = [s[0].max(0.0), s[1].max(0.0), s[2].max(0.0), s[3]];
                    continue;
                }
                let y_blended: f64 = inv_amt_f64 * y0_norm + amt_f64 * f64::from(new_blk[i]);
                let ratio: f64 = (y_blended / y0_norm).clamp(0.0, 16.0);
                let r0: f64 = f64::from(s[0]).max(0.0);
                let g0: f64 = f64::from(s[1]).max(0.0);
                let b0: f64 = f64::from(s[2]).max(0.0);
                if preserve_hue || peak > 1.0e6 {
                    dst_blk[i] = [
                        (r0 * ratio).clamp(0.0, max_f32) as f32,
                        (g0 * ratio).clamp(0.0, max_f32) as f32,
                        (b0 * ratio).clamp(0.0, max_f32) as f32,
                        s[3],
                    ];
                } else {
                    let lab: [f32; 3] =
                        ColorMath::linear_to_oklab([r0 as f32, g0 as f32, b0 as f32]);
                    let l_ratio: f32 = ratio.cbrt() as f32;
                    let c_scale: f32 = l_ratio.min(1.0);
                    let rgb: [f32; 3] = ColorMath::oklab_to_linear([
                        (lab[0] * l_ratio).max(0.0),
                        lab[1] * c_scale,
                        lab[2] * c_scale,
                    ]);
                    dst_blk[i] = [
                        rgb[0].clamp(0.0, f32::MAX),
                        rgb[1].clamp(0.0, f32::MAX),
                        rgb[2].clamp(0.0, f32::MAX),
                        s[3],
                    ];
                }
            }
        });
    Ok(output)
}

/// Convolves a scalar plane separably with the dilated 5-tap B3 spline à-trous kernel.
///
/// # Arguments
///
/// - `&[f32]` - Input scalar plane of length `w * h`.
/// - `&mut [f32]` - Output smoothed scalar plane of length `w * h`.
/// - `&mut [f32]` - Scratch horizontal pass buffer of length `w * h`.
/// - `usize` - Plane width.
/// - `usize` - Plane height.
/// - `usize` - À-trous tap dilation stride.
fn atrous_b3_plane(
    src: &[f32],
    dst: &mut [f32],
    horiz: &mut [f32],
    w: usize,
    h: usize,
    dilation: usize,
) {
    let last_x: isize = (w - 1) as isize;
    let last_y: isize = (h - 1) as isize;
    let d1: isize = dilation as isize;
    let d2: isize = d1.saturating_mul(2);
    horiz
        .par_chunks_mut(w)
        .enumerate()
        .for_each(|(y, h_row): (usize, &mut [f32])| {
            let s_row: &[f32] = &src[y * w..(y + 1) * w];
            for (x, slot) in h_row.iter_mut().enumerate() {
                let xi: isize = x as isize;
                let xm2: usize = (xi - d2).clamp(0, last_x) as usize;
                let xm1: usize = (xi - d1).clamp(0, last_x) as usize;
                let xp1: usize = (xi + d1).clamp(0, last_x) as usize;
                let xp2: usize = (xi + d2).clamp(0, last_x) as usize;
                *slot = B3_K0 * (s_row[xm2] + s_row[xp2])
                    + B3_K1 * (s_row[xm1] + s_row[xp1])
                    + B3_K2 * s_row[x];
            }
        });
    dst.par_chunks_mut(w)
        .enumerate()
        .for_each(|(y, d_row): (usize, &mut [f32])| {
            let yi: isize = y as isize;
            let r_m2: &[f32] = &horiz[(yi - d2).clamp(0, last_y) as usize * w..][..w];
            let r_m1: &[f32] = &horiz[(yi - d1).clamp(0, last_y) as usize * w..][..w];
            let r_0: &[f32] = &horiz[y * w..][..w];
            let r_p1: &[f32] = &horiz[(yi + d1).clamp(0, last_y) as usize * w..][..w];
            let r_p2: &[f32] = &horiz[(yi + d2).clamp(0, last_y) as usize * w..][..w];
            for x in 0..w {
                d_row[x] =
                    B3_K0 * (r_m2[x] + r_p2[x]) + B3_K1 * (r_m1[x] + r_p1[x]) + B3_K2 * r_0[x];
            }
        });
}

/// Replaces non-finite pixel components with zero while keeping finite pixels bit-identical.
///
/// # Arguments
///
/// - `[f32; 4]` - Source RGBA pixel.
///
/// # Returns
///
/// - `[f32; 4]` - Finite RGBA pixel.
fn sanitize_passthrough(p: [f32; 4]) -> [f32; 4] {
    let ok: bool = p[0].is_finite() && p[1].is_finite() && p[2].is_finite() && p[3].is_finite();
    if ok {
        p
    } else {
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
}
