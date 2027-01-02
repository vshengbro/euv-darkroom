use super::*;

/// Sanitizes one linear channel sample so non-finite inputs cannot poison downstream filters.
///
/// # Arguments
/// - `f32` - Raw linear channel value.
///
/// # Returns
/// - `f32` - Finite clamped sample.
fn sanitize_channel(v: f32) -> f32 {
    if v.is_finite() {
        v.clamp(-MAX_FINITE_CHANNEL, MAX_FINITE_CHANNEL)
    } else {
        0.0
    }
}

/// Sanitizes all four RGBA channels of a pixel against NaN and infinity.
///
/// # Arguments
/// - `[f32; 4]` - Raw pixel sample.
///
/// # Returns
/// - `[f32; 4]` - Finite RGBA pixel with alpha clamped to `0..=1`.
pub(crate) fn sanitize_pixel(p: [f32; 4]) -> [f32; 4] {
    [
        sanitize_channel(p[0]),
        sanitize_channel(p[1]),
        sanitize_channel(p[2]),
        if p[3].is_finite() {
            p[3].clamp(0.0, 1.0)
        } else {
            0.0
        },
    ]
}

/// Clones an image while sanitizing any non-finite pixels against NaN or infinity propagation.
///
/// # Arguments
/// - `&Rgba32FImage` - Source image.
///
/// # Returns
/// - `Rgba32FImage` - Guaranteed finite copy of `src`.
fn sanitize_image(src: &Rgba32FImage) -> Rgba32FImage {
    let mut out: Rgba32FImage = src.clone();
    let px: &mut [[f32; 4]] = out.as_mut().as_chunks_mut::<4>().0;
    px.par_iter_mut().for_each(|slot: &mut [f32; 4]| {
        *slot = sanitize_pixel(*slot);
    });
    out
}

/// Samples a row-major RGBA32F buffer with direct 4-tap clamped bilinear interpolation.
///
/// # Arguments
/// - `&[[f32; 4]]` - Source pixel buffer of length `w * h`.
/// - `usize` - Source width in pixels.
/// - `usize` - Source height in pixels.
/// - `f32` - Continuous horizontal pixel coordinate.
/// - `f32` - Continuous vertical pixel coordinate.
///
/// # Returns
/// - `[f32; 4]` - Interpolated RGBA pixel.
pub(crate) fn sample_bilinear_clamped(
    src: &[[f32; 4]],
    w: usize,
    h: usize,
    x: f32,
    y: f32,
) -> [f32; 4] {
    if w == 0 || h == 0 || !x.is_finite() || !y.is_finite() {
        return [0.0; 4];
    }
    let max_x: f32 = (w - 1) as f32;
    let max_y: f32 = (h - 1) as f32;
    let cx: f32 = x.clamp(0.0, max_x);
    let cy: f32 = y.clamp(0.0, max_y);
    let x0: usize = cx.floor() as usize;
    let y0: usize = cy.floor() as usize;
    let x1: usize = (x0 + 1).min(w - 1);
    let y1: usize = (y0 + 1).min(h - 1);
    let fx: f32 = cx - x0 as f32;
    let fy: f32 = cy - y0 as f32;
    let ifx: f32 = 1.0 - fx;
    let ify: f32 = 1.0 - fy;
    let w00: f32 = ifx * ify;
    let w10: f32 = fx * ify;
    let w01: f32 = ifx * fy;
    let w11: f32 = fx * fy;
    let r0: usize = y0 * w;
    let r1: usize = y1 * w;
    let p00: [f32; 4] = src[r0 + x0];
    let p10: [f32; 4] = src[r0 + x1];
    let p01: [f32; 4] = src[r1 + x0];
    let p11: [f32; 4] = src[r1 + x1];
    [
        p00[0] * w00 + p10[0] * w10 + p01[0] * w01 + p11[0] * w11,
        p00[1] * w00 + p10[1] * w10 + p01[1] * w01 + p11[1] * w11,
        p00[2] * w00 + p10[2] * w10 + p01[2] * w01 + p11[2] * w11,
        p00[3] * w00 + p10[3] * w10 + p01[3] * w01 + p11[3] * w11,
    ]
}

/// Samples a row-major RGBA32F buffer with bilinear interpolation returning transparent outside bounds.
///
/// # Arguments
/// - `&[[f32; 4]]` - Source pixel buffer of length `w * h`.
/// - `usize` - Source width in pixels.
/// - `usize` - Source height in pixels.
/// - `f32` - Continuous horizontal pixel coordinate.
/// - `f32` - Continuous vertical pixel coordinate.
///
/// # Returns
/// - `[f32; 4]` - Interpolated RGBA pixel or transparent black outside source bounds.
pub(crate) fn sample_bilinear_transparent(
    src: &[[f32; 4]],
    w: usize,
    h: usize,
    x: f32,
    y: f32,
) -> [f32; 4] {
    if w == 0 || h == 0 || !x.is_finite() || !y.is_finite() {
        return [0.0; 4];
    }
    let outside_x: bool = x < -0.5 || x > w as f32 - 0.5;
    let outside_y: bool = y < -0.5 || y > h as f32 - 0.5;
    if outside_x || outside_y {
        return [0.0; 4];
    }
    sample_bilinear_clamped(src, w, h, x, y)
}

/// Applies an ordered sequence of [`VideoEffect`] passes onto a linear RGBA32F image.
///
/// # Arguments
/// - `&Rgba32FImage` - Input frame.
/// - `&[VideoEffect]` - Effect stack evaluated in order.
///
/// # Returns
/// - `Rgba32FImage` - Output frame after applying every effect.
pub(crate) fn apply_video_effects(src: &Rgba32FImage, effects: &[VideoEffect]) -> Rgba32FImage {
    apply_video_effects_at_time(src, effects, 0.0)
}

/// Applies an ordered sequence of [`VideoEffect`] passes onto a linear RGBA32F image at `time_sec`.
///
/// # Arguments
/// - `&Rgba32FImage` - Input frame.
/// - `&[VideoEffect]` - Effect stack evaluated in order.
/// - `f64` - Current timeline timestamp in seconds.
///
/// # Returns
/// - `Rgba32FImage` - Output frame after applying every effect.
pub(crate) fn apply_video_effects_at_time(
    src: &Rgba32FImage,
    effects: &[VideoEffect],
    time_sec: f64,
) -> Rgba32FImage {
    if effects.is_empty() {
        return sanitize_image(src);
    }
    let mut current: Rgba32FImage = apply_video_effect_at_time(src, &effects[0], time_sec);
    for effect in &effects[1..] {
        current = apply_video_effect_at_time(&current, effect, time_sec);
    }
    current
}

/// Dispatches one [`VideoEffect`] kernel onto a linear RGBA32F image at `time_sec = 0.0`.
///
/// # Arguments
/// - `&Rgba32FImage` - Source frame.
/// - `&VideoEffect` - Effect variant and parameters.
///
/// # Returns
/// - `Rgba32FImage` - Processed frame.
pub(crate) fn apply_video_effect(src: &Rgba32FImage, effect: &VideoEffect) -> Rgba32FImage {
    apply_video_effect_at_time(src, effect, 0.0)
}

/// Dispatches one [`VideoEffect`] kernel onto a linear RGBA32F image at timeline timestamp `time_sec`.
///
/// # Arguments
/// - `&Rgba32FImage` - Source frame.
/// - `&VideoEffect` - Effect variant and parameters.
/// - `f64` - Current timeline timestamp in seconds.
///
/// # Returns
/// - `Rgba32FImage` - Processed frame.
pub(crate) fn apply_video_effect_at_time(
    src: &Rgba32FImage,
    effect: &VideoEffect,
    time_sec: f64,
) -> Rgba32FImage {
    match effect {
        VideoEffect::GaussianBlur { radius } => apply_gaussian_blur(src, *radius),
        VideoEffect::MotionBlur {
            angle_deg,
            distance_px,
            samples,
        } => apply_motion_blur(src, *angle_deg, *distance_px, *samples),
        VideoEffect::RadialBlur {
            center_x,
            center_y,
            strength,
            spin,
            samples,
        } => apply_radial_blur(src, *center_x, *center_y, *strength, *spin, *samples),
        VideoEffect::Bloom {
            threshold,
            radius,
            intensity,
        } => apply_glow_pass(src, *threshold, *radius, *intensity, [1.0, 1.0, 1.0]),
        VideoEffect::Halation {
            threshold,
            radius,
            intensity,
            warmth,
        } => {
            let w: f32 = if warmth.is_finite() {
                warmth.clamp(0.0, 1.0)
            } else {
                0.8
            };
            let tint: [f32; 3] = [
                1.0,
                (0.35 * (1.0 - 0.55 * w)).max(0.05),
                (0.08 * (1.0 - 0.85 * w)).max(0.0),
            ];
            apply_glow_pass(src, *threshold, *radius, *intensity, tint)
        }
        VideoEffect::Vignette {
            amount,
            midpoint,
            feather,
            roundness,
        } => apply_vignette(src, *amount, *midpoint, *feather, *roundness),
        VideoEffect::ChromaticAberration { strength, radial } => {
            apply_chromatic_aberration(src, *strength, *radial)
        }
        VideoEffect::LensDistortion { k1, k2, zoom } => apply_lens_distortion(src, *k1, *k2, *zoom),
        VideoEffect::DropShadow {
            offset_x,
            offset_y,
            blur_radius,
            color,
        } => apply_drop_shadow(src, *offset_x, *offset_y, *blur_radius, *color),
        VideoEffect::CornerPin {
            top_left,
            top_right,
            bottom_right,
            bottom_left,
        } => apply_corner_pin(src, *top_left, *top_right, *bottom_right, *bottom_left),
        VideoEffect::TemporalDenoise {
            strength,
            motion_threshold,
            ..
        } => apply_temporal_denoise_spatial(src, *strength, *motion_threshold),
        VideoEffect::TimecodeBurnIn {
            fps,
            start_offset_sec,
            font_scale,
            opacity,
        } => apply_timecode_burnin(
            src,
            time_sec,
            *fps,
            *start_offset_sec,
            *font_scale,
            *opacity,
        ),
        VideoEffect::ChromaKey {
            key_color,
            tolerance,
            softness,
            spill_suppress,
            choke_px,
            feather_px,
        } => apply_chroma_key(
            src,
            *key_color,
            (*tolerance, *softness, *spill_suppress),
            (*choke_px, *feather_px),
        ),
        VideoEffect::AnamorphicStreak {
            threshold,
            length_px,
            intensity,
            tint,
        } => apply_anamorphic_streak(src, *threshold, *length_px, *intensity, *tint),
        VideoEffect::SkinBeautyDenoise {
            strength,
            spatial_sigma,
            range_sigma,
            skin_protect,
        } => apply_skin_beauty_denoise(src, *strength, *spatial_sigma, *range_sigma, *skin_protect),
    }
}

/// Computes three integer box-filter half-radii approximating a Gaussian kernel of standard deviation `sigma`.
///
/// # Arguments
/// - `f32` - Desired Gaussian standard deviation in pixels.
///
/// # Returns
/// - `[usize; 3]` - Three box filter half-radii.
fn gaussian_box_radii(sigma: f32) -> [usize; 3] {
    let s: f64 = f64::from(sigma.clamp(0.0, MAX_BLUR_RADIUS));
    if s < 0.25 {
        return [0, 0, 0];
    }
    let w_ideal: f64 = ((4.0 * s * s) + 1.0).sqrt();
    let mut wl: usize = (w_ideal.floor() as usize).max(1);
    if wl.is_multiple_of(2) {
        wl = wl.saturating_sub(1).max(1);
    }
    let wu: usize = wl + 2;
    let wl_f: f64 = wl as f64;
    let m_ideal: f64 = (12.0 * s * s - 3.0 * wl_f * wl_f - 12.0 * wl_f - 9.0) / (-4.0 * wl_f - 4.0);
    let m: usize = m_ideal.round().clamp(0.0, 3.0) as usize;
    let rl: usize = (wl - 1) / 2;
    let ru: usize = (wu - 1) / 2;
    [
        if m > 0 { rl } else { ru },
        if m > 1 { rl } else { ru },
        if m > 2 { rl } else { ru },
    ]
}

/// Executes one O(1) sliding-window 1D box blur pass over a contiguous row of RGBA pixels.
///
/// # Arguments
/// - `&[[f32; 4]]` - Source row pixels.
/// - `&mut [[f32; 4]]` - Destination row pixels of identical length.
/// - `usize` - Box half-radius in pixels.
fn box_blur_row_rgba(src: &[[f32; 4]], dst: &mut [[f32; 4]], radius: usize) {
    let n: usize = src.len();
    if n == 0 {
        return;
    }
    if radius == 0 {
        dst.copy_from_slice(src);
        return;
    }
    let r: usize = radius;
    let inv_win: f32 = 1.0 / (2 * r + 1) as f32;
    let last: usize = n - 1;
    let first_px: [f32; 4] = src[0];
    let mut acc: [f32; 4] = [
        first_px[0] * (r + 1) as f32,
        first_px[1] * (r + 1) as f32,
        first_px[2] * (r + 1) as f32,
        first_px[3] * (r + 1) as f32,
    ];
    for k in 1..=r {
        let p: [f32; 4] = src[k.min(last)];
        acc[0] += p[0];
        acc[1] += p[1];
        acc[2] += p[2];
        acc[3] += p[3];
    }
    let mut x: usize = 0;
    let mid_start: usize = (r + 1).min(n);
    while x < mid_start {
        dst[x] = [
            acc[0] * inv_win,
            acc[1] * inv_win,
            acc[2] * inv_win,
            acc[3] * inv_win,
        ];
        let leave: [f32; 4] = src[x.saturating_sub(r)];
        let enter: [f32; 4] = src[(x + r + 1).min(last)];
        acc[0] += enter[0] - leave[0];
        acc[1] += enter[1] - leave[1];
        acc[2] += enter[2] - leave[2];
        acc[3] += enter[3] - leave[3];
        x += 1;
    }
    let mid_end: usize = n.saturating_sub(r + 1);
    while x < mid_end {
        dst[x] = [
            acc[0] * inv_win,
            acc[1] * inv_win,
            acc[2] * inv_win,
            acc[3] * inv_win,
        ];
        let leave: [f32; 4] = src[x - r];
        let enter: [f32; 4] = src[x + r + 1];
        acc[0] += enter[0] - leave[0];
        acc[1] += enter[1] - leave[1];
        acc[2] += enter[2] - leave[2];
        acc[3] += enter[3] - leave[3];
        x += 1;
    }
    while x < n {
        dst[x] = [
            acc[0] * inv_win,
            acc[1] * inv_win,
            acc[2] * inv_win,
            acc[3] * inv_win,
        ];
        let leave: [f32; 4] = src[x.saturating_sub(r)];
        let enter: [f32; 4] = src[(x + r + 1).min(last)];
        acc[0] += enter[0] - leave[0];
        acc[1] += enter[1] - leave[1];
        acc[2] += enter[2] - leave[2];
        acc[3] += enter[3] - leave[3];
        x += 1;
    }
}

/// Applies three chained L1-cache-resident 1D box blur passes across every row of a pixel grid in parallel.
///
/// # Arguments
/// - `&[[f32; 4]]` - Source row-major pixels (`w * h`).
/// - `&mut [[f32; 4]]` - Destination row-major pixels (`w * h`).
/// - `usize` - Row width `w`.
/// - `[usize; 3]` - Three box half-radii.
/// - `bool` - When true sanitizes source pixels before blurring.
fn blur_rows_three_pass_rgba(
    src: &[[f32; 4]],
    dst: &mut [[f32; 4]],
    w: usize,
    radii: [usize; 3],
    sanitize_input: bool,
) {
    dst.par_chunks_mut(w).zip(src.par_chunks(w)).for_each_init(
        || (vec![[0.0_f32; 4]; w], vec![[0.0_f32; 4]; w]),
        |(buf0, buf1): &mut (Vec<[f32; 4]>, Vec<[f32; 4]>),
         (d_row, s_row): (&mut [[f32; 4]], &[[f32; 4]])| {
            if sanitize_input {
                for (t, &s) in buf1.iter_mut().zip(s_row.iter()) {
                    *t = sanitize_pixel(s);
                }
                box_blur_row_rgba(buf1, buf0, radii[0]);
            } else {
                box_blur_row_rgba(s_row, buf0, radii[0]);
            }
            box_blur_row_rgba(buf0, buf1, radii[1]);
            box_blur_row_rgba(buf1, d_row, radii[2]);
        },
    );
}

/// Transposes an RGBA32F pixel matrix `(w x h)` into `(h x w)` using parallel L1-sized square tiles.
///
/// # Arguments
/// - `&[[f32; 4]]` - Input matrix of width `w` and height `h`.
/// - `&mut [[f32; 4]]` - Output transposed matrix of width `h` and height `w`.
/// - `usize` - Source width `w`.
/// - `usize` - Source height `h`.
fn transpose_rgba_tiled(src: &[[f32; 4]], dst: &mut [[f32; 4]], w: usize, h: usize) {
    dst.par_chunks_mut(h * TRANSPOSE_TILE).enumerate().for_each(
        |(tx_idx, dst_band): (usize, &mut [[f32; 4]])| {
            let x0: usize = tx_idx * TRANSPOSE_TILE;
            let x_end: usize = (x0 + TRANSPOSE_TILE).min(w);
            let mut y0: usize = 0;
            while y0 < h {
                let y_end: usize = (y0 + TRANSPOSE_TILE).min(h);
                for y in y0..y_end {
                    let s_row: usize = y * w;
                    for x in x0..x_end {
                        dst_band[(x - x0) * h + y] = src[s_row + x];
                    }
                }
                y0 += TRANSPOSE_TILE;
            }
        },
    );
}

/// Convolves one row of RGBA pixels with a small symmetric normalized 1D Gaussian kernel.
///
/// # Arguments
/// - `&[[f32; 4]]` - Sanitized source row pixels.
/// - `&mut [[f32; 4]]` - Destination row pixels of identical length.
/// - `&[f32]` - Symmetric half-kernel weights `[w0, w1, ..., w_half]`.
fn convolve_row_small_gaussian(src: &[[f32; 4]], dst: &mut [[f32; 4]], half_weights: &[f32]) {
    let n: usize = src.len();
    if n == 0 {
        return;
    }
    let last: usize = n - 1;
    let w0: f32 = half_weights[0];
    for (x, slot) in dst.iter_mut().enumerate() {
        let c: [f32; 4] = src[x];
        let mut acc: [f32; 4] = [c[0] * w0, c[1] * w0, c[2] * w0, c[3] * w0];
        for (k, &wk) in half_weights.iter().enumerate().skip(1) {
            let pl: [f32; 4] = src[x.saturating_sub(k)];
            let pr: [f32; 4] = src[(x + k).min(last)];
            acc[0] += (pl[0] + pr[0]) * wk;
            acc[1] += (pl[1] + pr[1]) * wk;
            acc[2] += (pl[2] + pr[2]) * wk;
            acc[3] += (pl[3] + pr[3]) * wk;
        }
        *slot = acc;
    }
}

/// Applies an exact small-sigma separable Gaussian kernel for sub-pixel and small radii (`sigma < 1.5`).
///
/// # Arguments
/// - `&Rgba32FImage` - Input frame.
/// - `f32` - Positive Gaussian standard deviation `< 1.5`.
///
/// # Returns
/// - `Rgba32FImage` - Smoothly blurred frame with exact monotonic sub-pixel response.
fn apply_small_gaussian_blur(src: &Rgba32FImage, sigma: f32) -> Rgba32FImage {
    let (w_u32, h_u32): (u32, u32) = src.dimensions();
    let w: usize = w_u32 as usize;
    let h: usize = h_u32 as usize;
    let half: usize = (sigma * 3.0).ceil().clamp(1.0, 5.0) as usize;
    let inv_2s2: f64 = 1.0 / (2.0 * f64::from(sigma) * f64::from(sigma));
    let mut half_weights: Vec<f32> = Vec::with_capacity(half + 1);
    let mut sum: f64 = 1.0;
    half_weights.push(1.0);
    for k in 1..=half {
        let wt: f64 = (-((k * k) as f64) * inv_2s2).exp();
        half_weights.push(wt as f32);
        sum += 2.0 * wt;
    }
    let inv_sum: f32 = (1.0 / sum) as f32;
    for wt in &mut half_weights {
        *wt *= inv_sum;
    }
    let src_px: &[[f32; 4]] = src.as_raw().as_chunks::<4>().0;
    let len: usize = w * h;
    let mut tmp_a: Vec<[f32; 4]> = vec![[0.0; 4]; len];
    let mut tmp_b: Vec<[f32; 4]> = vec![[0.0; 4]; len];
    tmp_a
        .par_chunks_mut(w)
        .zip(src_px.par_chunks(w))
        .for_each_init(
            || vec![[0.0_f32; 4]; w],
            |san: &mut Vec<[f32; 4]>, (d_row, s_row): (&mut [[f32; 4]], &[[f32; 4]])| {
                for (t, &s) in san.iter_mut().zip(s_row.iter()) {
                    *t = sanitize_pixel(s);
                }
                convolve_row_small_gaussian(san, d_row, &half_weights);
            },
        );
    transpose_rgba_tiled(&tmp_a, &mut tmp_b, w, h);
    tmp_a.par_chunks_mut(h).zip(tmp_b.par_chunks(h)).for_each(
        |(d_row, s_row): (&mut [[f32; 4]], &[[f32; 4]])| {
            convolve_row_small_gaussian(s_row, d_row, &half_weights);
        },
    );
    let mut out: Rgba32FImage = Rgba32FImage::new(w_u32, h_u32);
    let out_px: &mut [[f32; 4]] = out.as_mut().as_chunks_mut::<4>().0;
    transpose_rgba_tiled(&tmp_a, out_px, h, w);
    out
}

/// Applies O(1)-per-pixel separable 3-pass Gaussian blur (with exact small-sigma kernel for `radius < 1.5`) to an RGBA32F image.
///
/// # Arguments
/// - `&Rgba32FImage` - Input linear RGBA32F frame.
/// - `f32` - Blur sigma/radius in pixels.
///
/// # Returns
/// - `Rgba32FImage` - Gaussian-blurred frame.
pub(crate) fn apply_gaussian_blur(src: &Rgba32FImage, radius: f32) -> Rgba32FImage {
    let (w_u32, h_u32): (u32, u32) = src.dimensions();
    let w: usize = w_u32 as usize;
    let h: usize = h_u32 as usize;
    if w == 0 || h == 0 || !radius.is_finite() || radius <= 1.0e-3 {
        return sanitize_image(src);
    }
    let clamped: f32 = radius.clamp(0.0, MAX_BLUR_RADIUS);
    if clamped < 1.5 {
        return apply_small_gaussian_blur(src, clamped);
    }
    let radii: [usize; 3] = gaussian_box_radii(clamped);
    if radii == [0, 0, 0] {
        return apply_small_gaussian_blur(src, clamped);
    }
    let src_px: &[[f32; 4]] = src.as_raw().as_chunks::<4>().0;
    let len: usize = w * h;
    let mut tmp_a: Vec<[f32; 4]> = vec![[0.0; 4]; len];
    let mut tmp_b: Vec<[f32; 4]> = vec![[0.0; 4]; len];
    blur_rows_three_pass_rgba(src_px, &mut tmp_a, w, radii, true);
    transpose_rgba_tiled(&tmp_a, &mut tmp_b, w, h);
    blur_rows_three_pass_rgba(&tmp_b, &mut tmp_a, h, radii, false);
    let mut out: Rgba32FImage = Rgba32FImage::new(w_u32, h_u32);
    let out_px: &mut [[f32; 4]] = out.as_mut().as_chunks_mut::<4>().0;
    transpose_rgba_tiled(&tmp_a, out_px, h, w);
    out
}

/// Applies one O(1) separable box blur pass across an RGBA32F image using tiled transpose.
///
/// # Arguments
/// - `&Rgba32FImage` - Input frame.
/// - `usize` - Box half-radius in pixels.
///
/// # Returns
/// - `Rgba32FImage` - Box-blurred frame.
pub(crate) fn apply_fast_box_blur(src: &Rgba32FImage, radius: usize) -> Rgba32FImage {
    let (w_u32, h_u32): (u32, u32) = src.dimensions();
    let w: usize = w_u32 as usize;
    let h: usize = h_u32 as usize;
    if w == 0 || h == 0 || radius == 0 {
        return sanitize_image(src);
    }
    let src_px: &[[f32; 4]] = src.as_raw().as_chunks::<4>().0;
    let len: usize = w * h;
    let mut tmp_a: Vec<[f32; 4]> = vec![[0.0; 4]; len];
    let mut tmp_b: Vec<[f32; 4]> = vec![[0.0; 4]; len];
    tmp_a
        .par_chunks_mut(w)
        .zip(src_px.par_chunks(w))
        .for_each_init(
            || vec![[0.0_f32; 4]; w],
            |san: &mut Vec<[f32; 4]>, (d_row, s_row): (&mut [[f32; 4]], &[[f32; 4]])| {
                for (t, &s) in san.iter_mut().zip(s_row.iter()) {
                    *t = sanitize_pixel(s);
                }
                box_blur_row_rgba(san, d_row, radius);
            },
        );
    transpose_rgba_tiled(&tmp_a, &mut tmp_b, w, h);
    tmp_a.par_chunks_mut(h).zip(tmp_b.par_chunks(h)).for_each(
        |(d_row, s_row): (&mut [[f32; 4]], &[[f32; 4]])| {
            box_blur_row_rgba(s_row, d_row, radius);
        },
    );
    let mut out: Rgba32FImage = Rgba32FImage::new(w_u32, h_u32);
    let out_px: &mut [[f32; 4]] = out.as_mut().as_chunks_mut::<4>().0;
    transpose_rgba_tiled(&tmp_a, out_px, h, w);
    out
}

/// Applies directional linear motion blur across an RGBA32F frame.
///
/// # Arguments
/// - `&Rgba32FImage` - Input frame.
/// - `f32` - Trail angle in degrees.
/// - `f32` - Trail length in pixels.
/// - `u32` - Tap sample count.
///
/// # Returns
/// - `Rgba32FImage` - Motion-blurred frame.
fn apply_motion_blur(
    src: &Rgba32FImage,
    angle_deg: f32,
    distance_px: f32,
    samples: u32,
) -> Rgba32FImage {
    let (w_u32, h_u32): (u32, u32) = src.dimensions();
    let w: usize = w_u32 as usize;
    let h: usize = h_u32 as usize;
    if w == 0 || h == 0 || !distance_px.is_finite() || distance_px.abs() < 0.25 {
        return sanitize_image(src);
    }
    let n: usize = samples.clamp(MIN_BLUR_SAMPLES, MAX_BLUR_SAMPLES) as usize;
    let dist: f32 = distance_px.clamp(-256.0, 256.0);
    let rad: f32 = if angle_deg.is_finite() {
        angle_deg.to_radians()
    } else {
        0.0
    };
    let (sin_a, cos_a): (f32, f32) = rad.sin_cos();
    let step_x: f32 = (cos_a * dist) / (n - 1) as f32;
    let step_y: f32 = (sin_a * dist) / (n - 1) as f32;
    let start_x: f32 = -0.5 * cos_a * dist;
    let start_y: f32 = -0.5 * sin_a * dist;
    let inv_n: f32 = 1.0 / n as f32;
    let src_px: &[[f32; 4]] = src.as_raw().as_chunks::<4>().0;
    let mut out: Rgba32FImage = Rgba32FImage::new(w_u32, h_u32);
    let out_px: &mut [[f32; 4]] = out.as_mut().as_chunks_mut::<4>().0;
    out_px
        .par_chunks_mut(w)
        .enumerate()
        .for_each(|(y, row): (usize, &mut [[f32; 4]])| {
            let fy: f32 = y as f32 + start_y;
            for (x, slot) in row.iter_mut().enumerate() {
                let mut acc: [f32; 4] = [0.0; 4];
                let mut sx: f32 = x as f32 + start_x;
                let mut sy: f32 = fy;
                for _ in 0..n {
                    let s: [f32; 4] = sanitize_pixel(sample_bilinear_clamped(src_px, w, h, sx, sy));
                    acc[0] += s[0];
                    acc[1] += s[1];
                    acc[2] += s[2];
                    acc[3] += s[3];
                    sx += step_x;
                    sy += step_y;
                }
                *slot = [
                    acc[0] * inv_n,
                    acc[1] * inv_n,
                    acc[2] * inv_n,
                    acc[3] * inv_n,
                ];
            }
        });
    out
}

/// Applies radial zoom or spin blur around `(center_x, center_y)`.
///
/// # Arguments
/// - `&Rgba32FImage` - Input frame.
/// - `f32` - Normalized center X in `0..=1`.
/// - `f32` - Normalized center Y in `0..=1`.
/// - `f32` - Zoom fraction or spin angle in radians.
/// - `bool` - True for rotational spin blur, false for zoom blur.
/// - `u32` - Tap sample count.
///
/// # Returns
/// - `Rgba32FImage` - Radially blurred frame.
fn apply_radial_blur(
    src: &Rgba32FImage,
    center_x: f32,
    center_y: f32,
    strength: f32,
    spin: bool,
    samples: u32,
) -> Rgba32FImage {
    let (w_u32, h_u32): (u32, u32) = src.dimensions();
    let w: usize = w_u32 as usize;
    let h: usize = h_u32 as usize;
    if w == 0 || h == 0 || !strength.is_finite() || strength.abs() < 1.0e-4 {
        return sanitize_image(src);
    }
    let n: usize = samples.clamp(MIN_BLUR_SAMPLES, MAX_BLUR_SAMPLES) as usize;
    let cx: f32 = if center_x.is_finite() {
        center_x.clamp(0.0, 1.0) * w as f32
    } else {
        w as f32 * 0.5
    };
    let cy: f32 = if center_y.is_finite() {
        center_y.clamp(0.0, 1.0) * h as f32
    } else {
        h as f32 * 0.5
    };
    let amt: f32 = strength.clamp(-1.5, 1.5);
    let inv_n: f32 = 1.0 / n as f32;
    let inv_steps: f32 = 1.0 / (n - 1) as f32;
    let spin_trig: Vec<(f32, f32)> = if spin {
        (0..n)
            .map(|i: usize| {
                let t: f32 = i as f32 * inv_steps - 0.5;
                (t * amt).sin_cos()
            })
            .collect()
    } else {
        Vec::new()
    };
    let src_px: &[[f32; 4]] = src.as_raw().as_chunks::<4>().0;
    let mut out: Rgba32FImage = Rgba32FImage::new(w_u32, h_u32);
    let out_px: &mut [[f32; 4]] = out.as_mut().as_chunks_mut::<4>().0;
    out_px
        .par_chunks_mut(w)
        .enumerate()
        .for_each(|(y, row): (usize, &mut [[f32; 4]])| {
            let dy: f32 = y as f32 - cy;
            for (x, slot) in row.iter_mut().enumerate() {
                let dx: f32 = x as f32 - cx;
                let mut acc: [f32; 4] = [0.0; 4];
                if spin {
                    for &(sin_t, cos_t) in &spin_trig {
                        let sx: f32 = cx + cos_t * dx - sin_t * dy;
                        let sy: f32 = cy + sin_t * dx + cos_t * dy;
                        let s: [f32; 4] =
                            sanitize_pixel(sample_bilinear_clamped(src_px, w, h, sx, sy));
                        acc[0] += s[0];
                        acc[1] += s[1];
                        acc[2] += s[2];
                        acc[3] += s[3];
                    }
                } else {
                    for i in 0..n {
                        let scale: f32 = 1.0 - (i as f32 * inv_steps) * amt;
                        let sx: f32 = cx + dx * scale;
                        let sy: f32 = cy + dy * scale;
                        let s: [f32; 4] =
                            sanitize_pixel(sample_bilinear_clamped(src_px, w, h, sx, sy));
                        acc[0] += s[0];
                        acc[1] += s[1];
                        acc[2] += s[2];
                        acc[3] += s[3];
                    }
                }
                *slot = [
                    acc[0] * inv_n,
                    acc[1] * inv_n,
                    acc[2] * inv_n,
                    acc[3] * inv_n,
                ];
            }
        });
    out
}

/// Applies half-resolution bright-pass extraction, Gaussian blur and additive tinted glow for Bloom and Halation.
///
/// # Arguments
/// - `&Rgba32FImage` - Input frame.
/// - `f32` - Linear highlight threshold.
/// - `f32` - Blur spread radius in full-res pixels.
/// - `f32` - Additive glow intensity multiplier.
/// - `[f32; 3]` - RGB tint multiplier applied to glow.
///
/// # Returns
/// - `Rgba32FImage` - Frame with additive optical glow.
fn apply_glow_pass(
    src: &Rgba32FImage,
    threshold: f32,
    radius: f32,
    intensity: f32,
    tint: [f32; 3],
) -> Rgba32FImage {
    let (w_u32, h_u32): (u32, u32) = src.dimensions();
    let w: usize = w_u32 as usize;
    let h: usize = h_u32 as usize;
    let valid_params: bool =
        w > 0 && h > 0 && intensity.is_finite() && intensity > 0.0 && radius.is_finite();
    if !valid_params {
        return sanitize_image(src);
    }
    let thresh: f32 = if threshold.is_finite() {
        threshold.max(0.0)
    } else {
        1.0
    };
    let gain: f32 = intensity.clamp(0.0, 10.0);
    let hw: usize = w.div_ceil(2);
    let hh: usize = h.div_ceil(2);
    let src_px: &[[f32; 4]] = src.as_raw().as_chunks::<4>().0;
    let mut bright: Rgba32FImage = Rgba32FImage::new(hw as u32, hh as u32);
    let bright_px: &mut [[f32; 4]] = bright.as_mut().as_chunks_mut::<4>().0;
    bright_px
        .par_chunks_mut(hw)
        .enumerate()
        .for_each(|(hy, row): (usize, &mut [[f32; 4]])| {
            let y0: usize = (hy * 2).min(h - 1);
            let y1: usize = (hy * 2 + 1).min(h - 1);
            let r0: usize = y0 * w;
            let r1: usize = y1 * w;
            for (hx, slot) in row.iter_mut().enumerate() {
                let x0: usize = (hx * 2).min(w - 1);
                let x1: usize = (hx * 2 + 1).min(w - 1);
                let p00: [f32; 4] = sanitize_pixel(src_px[r0 + x0]);
                let p10: [f32; 4] = sanitize_pixel(src_px[r0 + x1]);
                let p01: [f32; 4] = sanitize_pixel(src_px[r1 + x0]);
                let p11: [f32; 4] = sanitize_pixel(src_px[r1 + x1]);
                let r: f32 = (p00[0] + p10[0] + p01[0] + p11[0]) * 0.25;
                let g: f32 = (p00[1] + p10[1] + p01[1] + p11[1]) * 0.25;
                let b: f32 = (p00[2] + p10[2] + p01[2] + p11[2]) * 0.25;
                let peak: f32 = r.max(g).max(b);
                if peak > thresh {
                    let scale: f32 = (peak - thresh) / peak.max(1.0e-5);
                    *slot = [r * scale, g * scale, b * scale, 1.0];
                } else {
                    *slot = [0.0, 0.0, 0.0, 1.0];
                }
            }
        });
    let blurred: Rgba32FImage = apply_gaussian_blur(&bright, (radius * 0.5).max(0.5));
    let glow_px: &[[f32; 4]] = blurred.as_raw().as_chunks::<4>().0;
    let mut out: Rgba32FImage = Rgba32FImage::new(w_u32, h_u32);
    let out_px: &mut [[f32; 4]] = out.as_mut().as_chunks_mut::<4>().0;
    let gr: f32 = gain * tint[0];
    let gg: f32 = gain * tint[1];
    let gb: f32 = gain * tint[2];
    out_px
        .par_chunks_mut(w)
        .enumerate()
        .for_each(|(y, d_row): (usize, &mut [[f32; 4]])| {
            let s_row: &[[f32; 4]] = &src_px[y * w..(y + 1) * w];
            let gy: f32 = (y as f32 + 0.5) * 0.5 - 0.5;
            for (x, (dst, &s_raw)) in d_row.iter_mut().zip(s_row.iter()).enumerate() {
                let s: [f32; 4] = sanitize_pixel(s_raw);
                let gx: f32 = (x as f32 + 0.5) * 0.5 - 0.5;
                let gl: [f32; 4] = sample_bilinear_clamped(glow_px, hw, hh, gx, gy);
                *dst = [
                    s[0] + gl[0] * gr,
                    s[1] + gl[1] * gg,
                    s[2] + gl[2] * gb,
                    s[3],
                ];
            }
        });
    out
}

/// Applies smooth optical vignetting across an RGBA32F frame.
///
/// # Arguments
/// - `&Rgba32FImage` - Input frame.
/// - `f32` - Vignette strength (`-1..=1`).
/// - `f32` - Normalized radius midpoint (`0..=1`).
/// - `f32` - Transition softness width (`0..=1`).
/// - `f32` - Box-to-circle shape roundness (`0..=1`).
///
/// # Returns
/// - `Rgba32FImage` - Vignetted frame.
fn apply_vignette(
    src: &Rgba32FImage,
    amount: f32,
    midpoint: f32,
    feather: f32,
    roundness: f32,
) -> Rgba32FImage {
    let (w_u32, h_u32): (u32, u32) = src.dimensions();
    let w: usize = w_u32 as usize;
    let h: usize = h_u32 as usize;
    if w == 0 || h == 0 || !amount.is_finite() || amount.abs() < 1.0e-5 {
        return sanitize_image(src);
    }
    let amt: f32 = amount.clamp(-1.0, 1.0);
    let mid: f32 = if midpoint.is_finite() {
        midpoint.clamp(0.0, 1.0)
    } else {
        0.5
    };
    let fth: f32 = if feather.is_finite() {
        feather.clamp(0.01, 1.0)
    } else {
        0.4
    };
    let rnd: f32 = if roundness.is_finite() {
        roundness.clamp(0.0, 1.0)
    } else {
        1.0
    };
    let edge0: f32 = (mid - fth * 0.5).max(0.0);
    let edge1: f32 = (mid + fth * 0.5).max(edge0 + 1.0e-4);
    let inv_span: f32 = 1.0 / (edge1 - edge0);
    let inv_w: f32 = 2.0 / w as f32;
    let inv_h: f32 = 2.0 / h as f32;
    let src_px: &[[f32; 4]] = src.as_raw().as_chunks::<4>().0;
    let mut out: Rgba32FImage = Rgba32FImage::new(w_u32, h_u32);
    let out_px: &mut [[f32; 4]] = out.as_mut().as_chunks_mut::<4>().0;
    out_px
        .par_chunks_mut(w)
        .enumerate()
        .for_each(|(y, d_row): (usize, &mut [[f32; 4]])| {
            let s_row: &[[f32; 4]] = &src_px[y * w..(y + 1) * w];
            let ny: f32 = (y as f32 + 0.5) * inv_h - 1.0;
            let ay: f32 = ny.abs();
            let ny2: f32 = ny * ny;
            for (x, (dst, &s_raw)) in d_row.iter_mut().zip(s_row.iter()).enumerate() {
                let s: [f32; 4] = sanitize_pixel(s_raw);
                let nx: f32 = (x as f32 + 0.5) * inv_w - 1.0;
                let circ: f32 = (nx * nx + ny2).sqrt() * INV_SQRT_2;
                let boxy: f32 = nx.abs().max(ay);
                let dist: f32 = boxy * (1.0 - rnd) + circ * rnd;
                let t: f32 = ((dist - edge0) * inv_span).clamp(0.0, 1.0);
                let smooth: f32 = t * t * (3.0 - 2.0 * t);
                if amt >= 0.0 {
                    let gain: f32 = 1.0 - amt * smooth;
                    *dst = [s[0] * gain, s[1] * gain, s[2] * gain, s[3]];
                } else {
                    let lift: f32 = (-amt) * smooth;
                    *dst = [
                        s[0] + (1.0 - s[0]) * lift,
                        s[1] + (1.0 - s[1]) * lift,
                        s[2] + (1.0 - s[2]) * lift,
                        s[3],
                    ];
                }
            }
        });
    out
}

/// Applies radial or horizontal RGB chromatic aberration dispersion.
///
/// # Arguments
/// - `&Rgba32FImage` - Input frame.
/// - `f32` - Dispersion strength (`-0.5..=0.5`).
/// - `bool` - True for radial scaling from frame center, false for horizontal shift.
///
/// # Returns
/// - `Rgba32FImage` - Dispersed frame.
fn apply_chromatic_aberration(src: &Rgba32FImage, strength: f32, radial: bool) -> Rgba32FImage {
    let (w_u32, h_u32): (u32, u32) = src.dimensions();
    let w: usize = w_u32 as usize;
    let h: usize = h_u32 as usize;
    if w == 0 || h == 0 || !strength.is_finite() || strength.abs() < 1.0e-5 {
        return sanitize_image(src);
    }
    let s: f32 = strength.clamp(-0.5, 0.5);
    let cx: f32 = w as f32 * 0.5;
    let cy: f32 = h as f32 * 0.5;
    let shift_x: f32 = s * w as f32 * 0.05;
    let src_px: &[[f32; 4]] = src.as_raw().as_chunks::<4>().0;
    let mut out: Rgba32FImage = Rgba32FImage::new(w_u32, h_u32);
    let out_px: &mut [[f32; 4]] = out.as_mut().as_chunks_mut::<4>().0;
    out_px
        .par_chunks_mut(w)
        .enumerate()
        .for_each(|(y, row): (usize, &mut [[f32; 4]])| {
            let fy: f32 = y as f32;
            let dy: f32 = fy - cy;
            let ry_r: f32 = cy + dy * (1.0 + s);
            let ry_b: f32 = cy + dy * (1.0 - s);
            let s_row: &[[f32; 4]] = &src_px[y * w..(y + 1) * w];
            for (x, slot) in row.iter_mut().enumerate() {
                let g_px: [f32; 4] = sanitize_pixel(s_row[x]);
                let (rx, ry, bx, by): (f32, f32, f32, f32) = if radial {
                    let dx: f32 = x as f32 - cx;
                    (cx + dx * (1.0 + s), ry_r, cx + dx * (1.0 - s), ry_b)
                } else {
                    (x as f32 + shift_x, fy, x as f32 - shift_x, fy)
                };
                let r_px: [f32; 4] = sanitize_pixel(sample_bilinear_clamped(src_px, w, h, rx, ry));
                let b_px: [f32; 4] = sanitize_pixel(sample_bilinear_clamped(src_px, w, h, bx, by));
                *slot = [r_px[0], g_px[1], b_px[2], g_px[3]];
            }
        });
    out
}

/// Applies Brown-Conrady radial barrel/pincushion lens distortion with optical zoom.
///
/// # Arguments
/// - `&Rgba32FImage` - Input frame.
/// - `f32` - Quadratic radial coefficient `k1`.
/// - `f32` - Quartic radial coefficient `k2`.
/// - `f32` - Post-distortion optical zoom factor.
///
/// # Returns
/// - `Rgba32FImage` - Geometrically warped frame.
fn apply_lens_distortion(src: &Rgba32FImage, k1: f32, k2: f32, zoom: f32) -> Rgba32FImage {
    let (w_u32, h_u32): (u32, u32) = src.dimensions();
    let w: usize = w_u32 as usize;
    let h: usize = h_u32 as usize;
    if w == 0 || h == 0 {
        return sanitize_image(src);
    }
    let ck1: f32 = if k1.is_finite() {
        k1.clamp(-2.0, 2.0)
    } else {
        0.0
    };
    let ck2: f32 = if k2.is_finite() {
        k2.clamp(-2.0, 2.0)
    } else {
        0.0
    };
    let z: f32 = if zoom.is_finite() {
        zoom.clamp(0.1, 10.0)
    } else {
        1.0
    };
    if ck1.abs() < 1.0e-6 && ck2.abs() < 1.0e-6 && (z - 1.0).abs() < 1.0e-6 {
        return sanitize_image(src);
    }
    let cx: f32 = w as f32 * 0.5;
    let cy: f32 = h as f32 * 0.5;
    let half_dim: f32 = (w.max(h) as f32 * 0.5).max(1.0);
    let inv_half_zoom: f32 = 1.0 / (half_dim * z);
    let src_px: &[[f32; 4]] = src.as_raw().as_chunks::<4>().0;
    let mut out: Rgba32FImage = Rgba32FImage::new(w_u32, h_u32);
    let out_px: &mut [[f32; 4]] = out.as_mut().as_chunks_mut::<4>().0;
    out_px
        .par_chunks_mut(w)
        .enumerate()
        .for_each(|(y, row): (usize, &mut [[f32; 4]])| {
            let uy: f32 = (y as f32 + 0.5 - cy) * inv_half_zoom;
            let uy2: f32 = uy * uy;
            for (x, slot) in row.iter_mut().enumerate() {
                let ux: f32 = (x as f32 + 0.5 - cx) * inv_half_zoom;
                let r2: f32 = ux * ux + uy2;
                let factor: f32 = 1.0 + ck1 * r2 + ck2 * r2 * r2;
                let sx: f32 = cx + ux * factor * half_dim - 0.5;
                let sy: f32 = cy + uy * factor * half_dim - 0.5;
                *slot = sanitize_pixel(sample_bilinear_transparent(src_px, w, h, sx, sy));
            }
        });
    out
}

/// Renders a blurred offset drop shadow behind the source frame's alpha silhouette.
///
/// # Arguments
/// - `&Rgba32FImage` - Source straight-alpha frame.
/// - `f32` - Horizontal shadow offset in pixels.
/// - `f32` - Vertical shadow offset in pixels.
/// - `f32` - Gaussian blur radius in pixels.
/// - `[f32; 4]` - Linear shadow RGBA color.
///
/// # Returns
/// - `Rgba32FImage` - Composited frame with drop shadow beneath foreground.
fn apply_drop_shadow(
    src: &Rgba32FImage,
    offset_x: f32,
    offset_y: f32,
    blur_radius: f32,
    color: [f32; 4],
) -> Rgba32FImage {
    let (w_u32, h_u32): (u32, u32) = src.dimensions();
    let w: usize = w_u32 as usize;
    let h: usize = h_u32 as usize;
    let sc: [f32; 4] = sanitize_pixel(color);
    if w == 0 || h == 0 || sc[3] <= 0.0 {
        return sanitize_image(src);
    }
    let ox: f32 = if offset_x.is_finite() { offset_x } else { 0.0 };
    let oy: f32 = if offset_y.is_finite() { offset_y } else { 0.0 };
    let src_px: &[[f32; 4]] = src.as_raw().as_chunks::<4>().0;
    let mut shadow_mask: Rgba32FImage = Rgba32FImage::new(w_u32, h_u32);
    let mask_px: &mut [[f32; 4]] = shadow_mask.as_mut().as_chunks_mut::<4>().0;
    mask_px
        .par_chunks_mut(w)
        .enumerate()
        .for_each(|(y, row): (usize, &mut [[f32; 4]])| {
            let sy: f32 = y as f32 - oy;
            for (x, slot) in row.iter_mut().enumerate() {
                let sx: f32 = x as f32 - ox;
                let sample: [f32; 4] =
                    sanitize_pixel(sample_bilinear_transparent(src_px, w, h, sx, sy));
                *slot = [sc[0], sc[1], sc[2], sample[3] * sc[3]];
            }
        });
    let blurred: Rgba32FImage = if blur_radius.is_finite() && blur_radius >= 0.25 {
        apply_gaussian_blur(&shadow_mask, blur_radius)
    } else {
        shadow_mask
    };
    let sh_px: &[[f32; 4]] = blurred.as_raw().as_chunks::<4>().0;
    let mut out: Rgba32FImage = Rgba32FImage::new(w_u32, h_u32);
    let out_px: &mut [[f32; 4]] = out.as_mut().as_chunks_mut::<4>().0;
    out_px
        .par_iter_mut()
        .zip(src_px.par_iter().zip(sh_px.par_iter()))
        .for_each(
            |(dst, (&fg_raw, &bg)): (&mut [f32; 4], (&[f32; 4], &[f32; 4]))| {
                let fg: [f32; 4] = sanitize_pixel(fg_raw);
                let sa: f32 = fg[3];
                let da: f32 = bg[3].clamp(0.0, 1.0);
                let out_a: f32 = sa + da * (1.0 - sa);
                if out_a <= 1.0e-6 {
                    *dst = [0.0; 4];
                } else {
                    let inv_out: f32 = 1.0 / out_a;
                    let w_bg: f32 = da * (1.0 - sa);
                    *dst = [
                        (fg[0] * sa + bg[0] * w_bg) * inv_out,
                        (fg[1] * sa + bg[1] * w_bg) * inv_out,
                        (fg[2] * sa + bg[2] * w_bg) * inv_out,
                        out_a,
                    ];
                }
            },
        );
    out
}

/// Computes the exact 3x3 adjugate inverse projective homography mapping destination quad coordinates to unit source `[0, 1]^2` without assuming `h8 != 0`.
///
/// # Arguments
/// - `[[f32; 2]; 4]` - Destination corners `[top_left, top_right, bottom_right, bottom_left]`.
///
/// # Returns
/// - `Option<[f64; 9]>` - Row-major 3x3 inverse projective matrix `[m00..m22]` or `None` when degenerate.
fn compute_inverse_corner_homography(dst: [[f32; 2]; 4]) -> Option<[f64; 9]> {
    for pt in &dst {
        if !pt[0].is_finite() || !pt[1].is_finite() {
            return None;
        }
    }
    let x0: f64 = f64::from(dst[0][0]);
    let y0: f64 = f64::from(dst[0][1]);
    let x1: f64 = f64::from(dst[1][0]);
    let y1: f64 = f64::from(dst[1][1]);
    let x2: f64 = f64::from(dst[2][0]);
    let y2: f64 = f64::from(dst[2][1]);
    let x3: f64 = f64::from(dst[3][0]);
    let y3: f64 = f64::from(dst[3][1]);
    let dx1: f64 = x1 - x2;
    let dy1: f64 = y1 - y2;
    let dx2: f64 = x3 - x2;
    let dy2: f64 = y3 - y2;
    let det_q: f64 = dx1 * dy2 - dx2 * dy1;
    if !det_q.is_finite() || det_q.abs() < HOMOGRAPHY_EPS {
        return None;
    }
    let sx: f64 = x0 - x1 + x2 - x3;
    let sy: f64 = y0 - y1 + y2 - y3;
    let g: f64 = (sx * dy2 - sy * dx2) / det_q;
    let h: f64 = (dx1 * sy - dy1 * sx) / det_q;
    let a: f64 = x1 - x0 + g * x1;
    let b: f64 = x3 - x0 + h * x3;
    let c: f64 = x0;
    let d: f64 = y1 - y0 + g * y1;
    let e: f64 = y3 - y0 + h * y3;
    let f: f64 = y0;
    let det_h: f64 = a * (e - f * h) - b * (d - f * g) + c * (d * h - e * g);
    if !det_h.is_finite() || det_h.abs() < HOMOGRAPHY_EPS {
        return None;
    }
    Some([
        e - f * h,
        c * h - b,
        b * f - c * e,
        f * g - d,
        a - c * g,
        c * d - a * f,
        d * h - e * g,
        b * g - a * h,
        a * e - b * d,
    ])
}

/// Applies four-point projective corner-pin warping onto the normalized destination quad.
///
/// # Arguments
/// - `&Rgba32FImage` - Source frame.
/// - `[f32; 2]` - Destination top-left corner.
/// - `[f32; 2]` - Destination top-right corner.
/// - `[f32; 2]` - Destination bottom-right corner.
/// - `[f32; 2]` - Destination bottom-left corner.
///
/// # Returns
/// - `Rgba32FImage` - Projectively warped frame with transparent exterior.
fn apply_corner_pin(
    src: &Rgba32FImage,
    top_left: [f32; 2],
    top_right: [f32; 2],
    bottom_right: [f32; 2],
    bottom_left: [f32; 2],
) -> Rgba32FImage {
    let (w_u32, h_u32): (u32, u32) = src.dimensions();
    let w: usize = w_u32 as usize;
    let h: usize = h_u32 as usize;
    if w == 0 || h == 0 {
        return sanitize_image(src);
    }
    let Some(hm) =
        compute_inverse_corner_homography([top_left, top_right, bottom_right, bottom_left])
    else {
        return Rgba32FImage::new(w_u32, h_u32);
    };
    let src_px: &[[f32; 4]] = src.as_raw().as_chunks::<4>().0;
    let inv_w: f64 = 1.0 / w as f64;
    let inv_h: f64 = 1.0 / h as f64;
    let sx_scale: f64 = (w.saturating_sub(1)) as f64;
    let sy_scale: f64 = (h.saturating_sub(1)) as f64;
    let mut out: Rgba32FImage = Rgba32FImage::new(w_u32, h_u32);
    let out_px: &mut [[f32; 4]] = out.as_mut().as_chunks_mut::<4>().0;
    out_px
        .par_chunks_mut(w)
        .enumerate()
        .for_each(|(y, row): (usize, &mut [[f32; 4]])| {
            let ny: f64 = (y as f64 + 0.5) * inv_h;
            let row_u: f64 = hm[1] * ny + hm[2];
            let row_v: f64 = hm[4] * ny + hm[5];
            let row_w: f64 = hm[7] * ny + hm[8];
            for (x, slot) in row.iter_mut().enumerate() {
                let nx: f64 = (x as f64 + 0.5) * inv_w;
                let denom: f64 = hm[6] * nx + row_w;
                if denom.abs() < 1.0e-12 {
                    continue;
                }
                let u: f64 = (hm[0] * nx + row_u) / denom;
                let v: f64 = (hm[3] * nx + row_v) / denom;
                let outside_u: bool = !(0.0..=1.0).contains(&u);
                let outside_v: bool = !(0.0..=1.0).contains(&v);
                if outside_u || outside_v {
                    continue;
                }
                let sx: f32 = (u * sx_scale) as f32;
                let sy: f32 = (v * sy_scale) as f32;
                *slot = sanitize_pixel(sample_bilinear_clamped(src_px, w, h, sx, sy));
            }
        });
    out
}

/// Applies edge- and motion-aware temporal smoothing across a multi-frame window centered at `center_idx`, strictly rejecting high-delta moving pixels to prevent ghosting.
///
/// # Arguments
/// - `&[&Rgba32FImage]` - Ordered frame slice containing `center_idx` and temporal neighbors.
/// - `usize` - Index of the center frame to denoise.
/// - `f32` - Smoothing strength in `0.0..=1.0`.
/// - `f32` - Per-pixel linear RGB delta threshold above which neighbors receive zero weight.
///
/// # Returns
/// - `Rgba32FImage` - Motion-safe temporally denoised linear RGBA32F frame.
pub(crate) fn apply_temporal_denoise_frames(
    frames: &[&Rgba32FImage],
    center_idx: usize,
    strength: f32,
    motion_threshold: f32,
) -> Rgba32FImage {
    if frames.is_empty() {
        return Rgba32FImage::new(0, 0);
    }
    let idx: usize = center_idx.min(frames.len() - 1);
    let center: &Rgba32FImage = frames[idx];
    let (w_u32, h_u32): (u32, u32) = center.dimensions();
    let s: f32 = if strength.is_finite() {
        strength.clamp(0.0, 1.0)
    } else {
        0.0
    };
    if w_u32 == 0 || h_u32 == 0 || s <= 0.0 {
        return sanitize_image(center);
    }
    let thresh: f32 = if motion_threshold.is_finite() && motion_threshold > 0.0 {
        motion_threshold.clamp(MIN_TEMPORAL_MOTION_THRESHOLD, 2.0)
    } else {
        DEFAULT_TEMPORAL_MOTION_THRESHOLD
    };
    let count: usize = w_u32 as usize * h_u32 as usize;
    let neighbors: Vec<(&[[f32; 4]], f32)> = frames
        .iter()
        .enumerate()
        .filter(|&(k, img): &(usize, &&Rgba32FImage)| {
            k != idx && img.dimensions() == (w_u32, h_u32)
        })
        .map(|(k, img): (usize, &&Rgba32FImage)| {
            let dt: f32 = k.abs_diff(idx).max(1) as f32;
            let t_weight: f32 = 1.0 / (1.0 + 0.35 * (dt - 1.0));
            (&img.as_raw().as_chunks::<4>().0[..count], t_weight)
        })
        .collect();
    if neighbors.is_empty() {
        return apply_temporal_denoise_spatial(center, s, thresh);
    }
    let c_px: &[[f32; 4]] = &center.as_raw().as_chunks::<4>().0[..count];
    let sigma: f32 = (thresh * 0.65).max(1.0e-4);
    let inv_two_sigma2: f32 = 0.5 / (sigma * sigma);
    let mut out: Rgba32FImage = Rgba32FImage::new(w_u32, h_u32);
    let dst: &mut [[f32; 4]] = &mut out.as_mut().as_chunks_mut::<4>().0[..count];
    let row_w: usize = (w_u32 as usize).max(1);
    dst.par_chunks_mut(row_w)
        .enumerate()
        .for_each(|(y, row): (usize, &mut [[f32; 4]])| {
            let row_off: usize = y * row_w;
            for (x, slot) in row.iter_mut().enumerate() {
                let pi: usize = row_off + x;
                let c: [f32; 4] = sanitize_pixel(c_px[pi]);
                let mut sum_r: f32 = c[0];
                let mut sum_g: f32 = c[1];
                let mut sum_b: f32 = c[2];
                let mut w_sum: f32 = 1.0;
                for &(n_px, t_w) in &neighbors {
                    let n: [f32; 4] = sanitize_pixel(n_px[pi]);
                    let dr: f32 = (n[0] - c[0]).abs();
                    let dg: f32 = (n[1] - c[1]).abs();
                    let db: f32 = (n[2] - c[2]).abs();
                    let max_d: f32 = dr.max(dg).max(db);
                    if max_d >= thresh {
                        continue;
                    }
                    let d2_mean: f32 = (dr * dr + dg * dg + db * db) * (1.0 / 3.0);
                    let w: f32 = s * t_w * (-d2_mean * inv_two_sigma2).exp();
                    sum_r += n[0] * w;
                    sum_g += n[1] * w;
                    sum_b += n[2] * w;
                    w_sum += w;
                }
                let inv: f32 = 1.0 / w_sum;
                *slot = [sum_r * inv, sum_g * inv, sum_b * inv, c[3]];
            }
        });
    out
}

/// Edge-preserving 3x3 spatial bilateral fallback used when [`VideoEffect::TemporalDenoise`] is evaluated on a single standalone frame.
///
/// # Arguments
/// - `&Rgba32FImage` - Source frame.
/// - `f32` - Smoothing strength in `0.0..=1.0`.
/// - `f32` - Range rejection threshold preserving high-contrast edges.
///
/// # Returns
/// - `Rgba32FImage` - Edge-preserving denoised linear RGBA32F frame.
fn apply_temporal_denoise_spatial(
    src: &Rgba32FImage,
    strength: f32,
    motion_threshold: f32,
) -> Rgba32FImage {
    let (w_u32, h_u32): (u32, u32) = src.dimensions();
    let s: f32 = if strength.is_finite() {
        strength.clamp(0.0, 1.0)
    } else {
        0.0
    };
    if w_u32 == 0 || h_u32 == 0 || s <= 0.0 {
        return sanitize_image(src);
    }
    let thresh: f32 = if motion_threshold.is_finite() && motion_threshold > 0.0 {
        motion_threshold.clamp(MIN_TEMPORAL_MOTION_THRESHOLD, 2.0)
    } else {
        DEFAULT_TEMPORAL_MOTION_THRESHOLD
    };
    let w: usize = w_u32 as usize;
    let h: usize = h_u32 as usize;
    let src_px: &[[f32; 4]] = &src.as_raw().as_chunks::<4>().0[..w * h];
    let sigma: f32 = (thresh * 0.65).max(1.0e-4);
    let inv_two_sigma2: f32 = 0.5 / (sigma * sigma);
    let mut out: Rgba32FImage = Rgba32FImage::new(w_u32, h_u32);
    let dst: &mut [[f32; 4]] = &mut out.as_mut().as_chunks_mut::<4>().0[..w * h];
    dst.par_chunks_mut(w)
        .enumerate()
        .for_each(|(y, row): (usize, &mut [[f32; 4]])| {
            let y0: usize = y.saturating_sub(1);
            let y1: usize = (y + 1).min(h - 1);
            for (x, slot) in row.iter_mut().enumerate() {
                let c: [f32; 4] = sanitize_pixel(src_px[y * w + x]);
                let x0: usize = x.saturating_sub(1);
                let x1: usize = (x + 1).min(w - 1);
                let mut sum_r: f32 = c[0];
                let mut sum_g: f32 = c[1];
                let mut sum_b: f32 = c[2];
                let mut w_sum: f32 = 1.0;
                for ny in y0..=y1 {
                    let r_off: usize = ny * w;
                    for nx in x0..=x1 {
                        if nx == x && ny == y {
                            continue;
                        }
                        let n: [f32; 4] = sanitize_pixel(src_px[r_off + nx]);
                        let dr: f32 = (n[0] - c[0]).abs();
                        let dg: f32 = (n[1] - c[1]).abs();
                        let db: f32 = (n[2] - c[2]).abs();
                        if dr.max(dg).max(db) >= thresh {
                            continue;
                        }
                        let d2_mean: f32 = (dr * dr + dg * dg + db * db) * (1.0 / 3.0);
                        let wt: f32 = s * 0.5 * (-d2_mean * inv_two_sigma2).exp();
                        sum_r += n[0] * wt;
                        sum_g += n[1] * wt;
                        sum_b += n[2] * wt;
                        w_sum += wt;
                    }
                }
                let inv: f32 = 1.0 / w_sum;
                *slot = [sum_r * inv, sum_g * inv, sum_b * inv, c[3]];
            }
        });
    out
}

/// Burns a crisp SMPTE `HH:MM:SS:FF` dailies timecode pill overlay onto `src` for timestamp `time_sec + start_offset_sec`.
///
/// # Arguments
/// - `&Rgba32FImage` - Source linear RGBA32F frame.
/// - `f64` - Current timeline timestamp in seconds.
/// - `f64` - Reference SMPTE frame rate in frames per second.
/// - `f64` - Starting timecode offset in seconds.
/// - `f32` - Relative font scale multiplier (`0.5..=3.0`).
/// - `f32` - Burn-in overlay opacity in `0.0..=1.0`.
///
/// # Returns
/// - `Rgba32FImage` - Frame with crisp dailies SMPTE timecode composited over the lower center.
fn apply_timecode_burnin(
    src: &Rgba32FImage,
    time_sec: f64,
    fps: f64,
    start_offset_sec: f64,
    font_scale: f32,
    opacity: f32,
) -> Rgba32FImage {
    let (w, h): (u32, u32) = src.dimensions();
    let op: f32 = if opacity.is_finite() {
        opacity.clamp(0.0, 1.0)
    } else {
        1.0
    };
    if w == 0 || h == 0 || op <= 0.0 {
        return sanitize_image(src);
    }
    let eff_fps: f64 = if fps.is_finite() && fps >= 1.0 {
        fps.clamp(1.0, 240.0)
    } else {
        TIMECODE_DEFAULT_FPS
    };
    let safe_t: f64 = if time_sec.is_finite() {
        time_sec.max(0.0)
    } else {
        0.0
    };
    let safe_off: f64 = if start_offset_sec.is_finite() {
        start_offset_sec.max(0.0)
    } else {
        0.0
    };
    let scale: f32 = if font_scale.is_finite() && font_scale > 0.0 {
        font_scale.clamp(0.5, 3.0)
    } else {
        1.0
    };
    let tc_text: String = sec_to_smpte(safe_t + safe_off, eff_fps);
    let font_px: u32 = ((h as f32 * 0.055 * scale).round().clamp(10.0, 96.0)) as u32;
    let mut style: TextStyle = TextStyle::default();
    style
        .set_text(tc_text)
        .set_font_size(font_px)
        .set_color(TIMECODE_FG_RGBA)
        .set_bg_color(TIMECODE_BG_RGBA)
        .set_stroke_px(1)
        .set_stroke_color(TIMECODE_STROKE_RGBA)
        .set_pos_x(0.5)
        .set_pos_y(0.92)
        .set_align(TextAlign::Center)
        .set_letter_spacing(1.5)
        .set_max_width_frac(0.95);
    let overlay: Rgba32FImage = render_text_overlay(&style, w, h);
    let mut out: Rgba32FImage = sanitize_image(src);
    let dst: &mut [[f32; 4]] = out.as_mut().as_chunks_mut::<4>().0;
    let ov: &[[f32; 4]] = overlay.as_raw().as_chunks::<4>().0;
    dst.par_iter_mut()
        .zip(ov.par_iter())
        .for_each(|(d, s): (&mut [f32; 4], &[f32; 4])| {
            let sa: f32 = (s[3] * op).clamp(0.0, 1.0);
            if sa <= 0.0 {
                return;
            }
            let inv: f32 = 1.0 - sa;
            d[0] = s[0] * sa + d[0] * inv;
            d[1] = s[1] * sa + d[1] * inv;
            d[2] = s[2] * sa + d[2] * inv;
            d[3] = (sa + d[3] * inv).clamp(0.0, 1.0);
        });
    out
}

/// Removes tiny isolated foreground tracking markers and fills tiny interior green-screen matte pinholes using [`ImageMath::connected_components_mask`].
///
/// # Arguments
/// - `&mut [f32]` - Row-major matte plane in `0..=1` updated in place.
/// - `usize` - Matte width in pixels.
/// - `usize` - Matte height in pixels.
fn despeckle_chroma_matte(matte: &mut [f32], w: usize, h: usize) {
    if w < CHROMA_DESPECKLE_MIN_DIM || h < CHROMA_DESPECKLE_MIN_DIM {
        return;
    }
    let count: usize = w * h;
    let max_speck: u64 = ((count / CHROMA_DESPECKLE_AREA_DIVISOR)
        .clamp(1, CHROMA_DESPECKLE_MAX_AREA as usize)) as u64;
    let mut fg_mask: Vec<bool> = vec![false; count];
    let mut fg_cnt: usize = 0;
    for (slot, &m) in fg_mask.iter_mut().zip(matte.iter()) {
        let is_fg: bool = m > 0.5;
        *slot = is_fg;
        if is_fg {
            fg_cnt += 1;
        }
    }
    if fg_cnt == 0 || fg_cnt == count {
        return;
    }
    let Ok(fg_cc): Result<ConnectedComponentsResult, String> =
        ImageMath::connected_components_mask(&fg_mask, w, h, true)
    else {
        return;
    };
    let max_fg_area: u64 = fg_cc
        .get_components()
        .iter()
        .map(|c: &ConnectedComponent| c.get_area())
        .max()
        .unwrap_or(0);
    if max_fg_area <= max_speck * 4 {
        return;
    }
    let fg_comps: &[ConnectedComponent] = fg_cc.get_components();
    let mut drop_fg: Vec<bool> = vec![false; fg_comps.len() + 1];
    let mut any_drop: bool = false;
    for comp in fg_comps {
        if comp.get_area() <= max_speck {
            drop_fg[comp.get_label() as usize] = true;
            any_drop = true;
        }
    }
    if any_drop {
        for (m, &lbl) in matte.iter_mut().zip(fg_cc.get_labels().iter()) {
            if lbl > 0 && drop_fg[lbl as usize] {
                *m = 0.0;
            }
        }
    }
    let bg_mask: Vec<bool> = matte.iter().map(|&m: &f32| m <= 0.5).collect();
    let Ok(bg_cc): Result<ConnectedComponentsResult, String> =
        ImageMath::connected_components_mask(&bg_mask, w, h, false)
    else {
        return;
    };
    let bg_comps: &[ConnectedComponent] = bg_cc.get_components();
    let mut fill_bg: Vec<bool> = vec![false; bg_comps.len() + 1];
    let mut any_fill: bool = false;
    for comp in bg_comps {
        let touches_border: bool = comp.get_min_x() == 0
            || comp.get_min_y() == 0
            || (comp.get_max_x() as usize) >= w
            || (comp.get_max_y() as usize) >= h;
        if !touches_border && comp.get_area() <= max_speck {
            fill_bg[comp.get_label() as usize] = true;
            any_fill = true;
        }
    }
    if any_fill {
        for (m, &lbl) in matte.iter_mut().zip(bg_cc.get_labels().iter()) {
            if lbl > 0 && fill_bg[lbl as usize] {
                *m = 1.0;
            }
        }
    }
}

/// Applies arbitrary-color OKLab chroma keying with connected-components despeckle, Van Herk choke/expand, guided hair matte refinement and screen despill.
///
/// # Arguments
/// - `&Rgba32FImage` - Source linear RGBA32F frame.
/// - `[f32; 3]` - Linear RGB screen color to key out.
/// - `(f32, f32, f32)` - Keying parameters `(tolerance, softness, spill_suppress)`.
/// - `(f32, f32)` - Matte refinement parameters `(choke_px, feather_px)`.
///
/// # Returns
/// - `Rgba32FImage` - Despilled RGBA32F frame with transparent keyed screen alpha.
fn apply_chroma_key(
    src: &Rgba32FImage,
    key_color: [f32; 3],
    key_params: (f32, f32, f32),
    edge_params: (f32, f32),
) -> Rgba32FImage {
    let (w_u32, h_u32): (u32, u32) = src.dimensions();
    if w_u32 == 0 || h_u32 == 0 {
        return Rgba32FImage::new(w_u32, h_u32);
    }
    let (raw_tol, raw_soft, raw_spill): (f32, f32, f32) = key_params;
    let (raw_choke, raw_feather): (f32, f32) = edge_params;
    let tol: f32 = if raw_tol.is_finite() {
        raw_tol.clamp(0.0, 1.0)
    } else {
        0.18
    };
    let soft: f32 = if raw_soft.is_finite() {
        raw_soft.clamp(0.0, 1.0)
    } else {
        0.12
    };
    let spill: f32 = if raw_spill.is_finite() {
        raw_spill.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let choke: f32 = if raw_choke.is_finite() {
        raw_choke.clamp(-MAX_CHROMA_CHOKE_PX, MAX_CHROMA_CHOKE_PX)
    } else {
        0.0
    };
    let feather: f32 = if raw_feather.is_finite() {
        raw_feather.clamp(0.0, MAX_CHROMA_FEATHER_PX)
    } else {
        0.0
    };
    let key_rgb: [f32; 3] = [
        sanitize_channel(key_color[0]).max(0.0),
        sanitize_channel(key_color[1]).max(0.0),
        sanitize_channel(key_color[2]).max(0.0),
    ];
    let key_lab: [f32; 3] = ColorMath::linear_to_oklab(key_rgb);
    let key_chroma: f32 = key_lab[1].hypot(key_lab[2]);
    let (ua, ub): (f32, f32) = if key_chroma > 1.0e-5 {
        (key_lab[1] / key_chroma, key_lab[2] / key_chroma)
    } else {
        (0.0, 0.0)
    };
    let dom_channel: Option<(usize, usize, usize)> =
        if key_rgb[1] > key_rgb[0].max(key_rgb[2]) + 0.05 {
            Some((1, 0, 2))
        } else if key_rgb[2] > key_rgb[0].max(key_rgb[1]) + 0.05 {
            Some((2, 0, 1))
        } else if key_rgb[0] > key_rgb[1].max(key_rgb[2]) + 0.05 {
            Some((0, 1, 2))
        } else {
            None
        };
    let w: usize = w_u32 as usize;
    let h: usize = h_u32 as usize;
    let count: usize = w * h;
    let src_px: &[[f32; 4]] = &src.as_raw().as_chunks::<4>().0[..count];
    let need_feather: bool = feather >= 0.25;
    let mut matte: Vec<f32> = vec![0.0; count];
    let mut guide: Vec<f32> = if need_feather {
        vec![0.0; count]
    } else {
        Vec::new()
    };
    if need_feather {
        matte
            .par_chunks_mut(w)
            .zip(guide.par_chunks_mut(w))
            .enumerate()
            .for_each(|(y, (m_row, g_row)): (usize, (&mut [f32], &mut [f32]))| {
                let in_row: &[[f32; 4]] = &src_px[y * w..(y + 1) * w];
                for ((slot, g_slot), &raw) in
                    m_row.iter_mut().zip(g_row.iter_mut()).zip(in_row.iter())
                {
                    let p: [f32; 4] = sanitize_pixel(raw);
                    let rgb: [f32; 3] = [p[0].max(0.0), p[1].max(0.0), p[2].max(0.0)];
                    let luma: f32 = ColorMath::luminance(rgb);
                    *g_slot = if luma <= 1.0 {
                        luma
                    } else {
                        1.0 + (luma - 1.0).ln_1p()
                    };
                    let lab: [f32; 3] = ColorMath::linear_to_oklab(rgb);
                    let da: f32 = lab[1] - key_lab[1];
                    let db: f32 = lab[2] - key_lab[2];
                    let dl: f32 = lab[0] - key_lab[0];
                    let dist: f32 = (da * da + db * db + 0.15 * dl * dl).sqrt() * 2.0;
                    *slot = if dist <= tol {
                        0.0
                    } else if soft <= 1.0e-5 {
                        1.0
                    } else {
                        let t: f32 = ((dist - tol) / soft).clamp(0.0, 1.0);
                        t * t * (3.0 - 2.0 * t)
                    };
                }
            });
    } else {
        matte
            .par_chunks_mut(w)
            .enumerate()
            .for_each(|(y, out_row): (usize, &mut [f32])| {
                let in_row: &[[f32; 4]] = &src_px[y * w..(y + 1) * w];
                for (slot, &raw) in out_row.iter_mut().zip(in_row.iter()) {
                    let p: [f32; 4] = sanitize_pixel(raw);
                    let lab: [f32; 3] =
                        ColorMath::linear_to_oklab([p[0].max(0.0), p[1].max(0.0), p[2].max(0.0)]);
                    let da: f32 = lab[1] - key_lab[1];
                    let db: f32 = lab[2] - key_lab[2];
                    let dl: f32 = lab[0] - key_lab[0];
                    let dist: f32 = (da * da + db * db + 0.15 * dl * dl).sqrt() * 2.0;
                    *slot = if dist <= tol {
                        0.0
                    } else if soft <= 1.0e-5 {
                        1.0
                    } else {
                        let t: f32 = ((dist - tol) / soft).clamp(0.0, 1.0);
                        t * t * (3.0 - 2.0 * t)
                    };
                }
            });
    }
    despeckle_chroma_matte(&mut matte, w, h);
    if choke.abs() >= 0.25 {
        let erode: bool = choke > 0.0;
        let rad: usize = choke.abs().ceil().max(1.0) as usize;
        let frac: f32 = choke.abs().min(1.0);
        let morphed_res: Result<Vec<f32>, String> = if erode {
            ImageMath::erode_rect_plane(&matte, w, h, rad)
        } else {
            ImageMath::dilate_rect_plane(&matte, w, h, rad)
        };
        if let Ok(morphed) = morphed_res {
            if frac < 0.999 {
                let inv: f32 = 1.0 - frac;
                matte.par_chunks_mut(w).zip(morphed.par_chunks(w)).for_each(
                    |(m_row, v_row): (&mut [f32], &[f32])| {
                        for (m, &v) in m_row.iter_mut().zip(v_row.iter()) {
                            *m = (*m * inv + v * frac).clamp(0.0, 1.0);
                        }
                    },
                );
            } else {
                matte = morphed;
            }
        }
    }
    if need_feather {
        let r_guided: usize = feather.round().clamp(1.0, 16.0) as usize;
        let eps: f32 = (0.0015 * feather).clamp(0.0008, 0.02);
        if let Ok(mut refined) = ImageMath::guided_filter_plane(&guide, &matte, w, h, r_guided, eps)
        {
            refined.par_chunks_mut(w).for_each(|row: &mut [f32]| {
                for v in row.iter_mut() {
                    *v = if v.is_finite() {
                        v.clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                }
            });
            matte = refined;
        }
    }
    let mut out: Rgba32FImage = Rgba32FImage::new(w_u32, h_u32);
    let dst: &mut [[f32; 4]] = &mut out.as_mut().as_chunks_mut::<4>().0[..count];
    dst.par_chunks_mut(w)
        .enumerate()
        .for_each(|(y, out_row): (usize, &mut [[f32; 4]])| {
            let row_off: usize = y * w;
            let in_row: &[[f32; 4]] = &src_px[row_off..row_off + w];
            let m_row: &[f32] = &matte[row_off..row_off + w];
            for ((slot, &raw), &m_val) in out_row.iter_mut().zip(in_row.iter()).zip(m_row.iter()) {
                let mut p: [f32; 4] = sanitize_pixel(raw);
                let alpha: f32 = (p[3] * m_val).clamp(0.0, 1.0);
                if spill > 0.0 && alpha > 0.0 {
                    if let Some((dom, o1, o2)) = dom_channel {
                        let limit: f32 = 0.5 * (p[o1].max(0.0) + p[o2].max(0.0));
                        let excess: f32 = (p[dom] - limit).max(0.0);
                        p[dom] = (p[dom] - excess * spill).max(0.0);
                    } else if key_chroma > 1.0e-5 {
                        let lab: [f32; 3] = ColorMath::linear_to_oklab([
                            p[0].max(0.0),
                            p[1].max(0.0),
                            p[2].max(0.0),
                        ]);
                        let proj: f32 = (lab[1] * ua + lab[2] * ub).max(0.0);
                        let adj_lab: [f32; 3] = [
                            lab[0],
                            lab[1] - proj * ua * spill,
                            lab[2] - proj * ub * spill,
                        ];
                        let rgb: [f32; 3] = ColorMath::oklab_to_linear(adj_lab);
                        p[0] = sanitize_channel(rgb[0]).max(0.0);
                        p[1] = sanitize_channel(rgb[1]).max(0.0);
                        p[2] = sanitize_channel(rgb[2]).max(0.0);
                    }
                }
                *slot = [p[0], p[1], p[2], alpha];
            }
        });
    out
}

/// Applies O(1)-per-pixel horizontal cinema anamorphic lens flare streak glare from bright specular highlights.
///
/// # Arguments
/// - `&Rgba32FImage` - Source linear RGBA32F frame.
/// - `f32` - Linear luminance highlight threshold.
/// - `f32` - Horizontal optical streak decay length in pixels (`1.0..=512.0`).
/// - `f32` - Additive glare intensity multiplier (`0.0..=10.0`).
/// - `[f32; 3]` - Linear RGB optical streak color tint.
///
/// # Returns
/// - `Rgba32FImage` - Frame with horizontal anamorphic highlight streaks composited additively.
fn apply_anamorphic_streak(
    src: &Rgba32FImage,
    threshold: f32,
    length_px: f32,
    intensity: f32,
    tint: [f32; 3],
) -> Rgba32FImage {
    let (w_u32, h_u32): (u32, u32) = src.dimensions();
    let inten: f32 = if intensity.is_finite() {
        intensity.clamp(0.0, 10.0)
    } else {
        0.0
    };
    if w_u32 == 0 || h_u32 == 0 || inten <= 0.0 {
        return sanitize_image(src);
    }
    let thresh: f32 = if threshold.is_finite() {
        threshold.max(0.0)
    } else {
        0.8
    };
    let len: f32 = if length_px.is_finite() && length_px > 0.0 {
        length_px.clamp(1.0, MAX_ANAMORPHIC_LENGTH_PX)
    } else {
        64.0
    };
    let clean_tint: [f32; 3] = [
        if tint[0].is_finite() {
            tint[0].clamp(0.0, 4.0)
        } else {
            DEFAULT_ANAMORPHIC_TINT[0]
        },
        if tint[1].is_finite() {
            tint[1].clamp(0.0, 4.0)
        } else {
            DEFAULT_ANAMORPHIC_TINT[1]
        },
        if tint[2].is_finite() {
            tint[2].clamp(0.0, 4.0)
        } else {
            DEFAULT_ANAMORPHIC_TINT[2]
        },
    ];
    let w: usize = w_u32 as usize;
    let h: usize = h_u32 as usize;
    let count: usize = w * h;
    let src_px: &[[f32; 4]] = &src.as_raw().as_chunks::<4>().0[..count];
    let decay: f32 = (-2.2 / len).exp();
    let norm: f32 = ((1.0 - decay).sqrt() * 0.45).clamp(0.08, 0.85);
    let mut streak: Vec<f32> = vec![0.0; count];
    streak
        .par_chunks_mut(w)
        .enumerate()
        .for_each(|(y, out_row): (usize, &mut [f32])| {
            let row: &[[f32; 4]] = &src_px[y * w..(y + 1) * w];
            let mut energy: Vec<f32> = Vec::with_capacity(w);
            for &raw in row {
                let p: [f32; 4] = sanitize_pixel(raw);
                let luma: f32 = ColorMath::luminance([p[0].max(0.0), p[1].max(0.0), p[2].max(0.0)]);
                energy.push((luma - thresh).clamp(0.0, 16.0));
            }
            let mut fwd: f32 = 0.0;
            for x in 0..w {
                fwd = energy[x] + decay * fwd;
                out_row[x] = fwd;
            }
            let mut bwd: f32 = 0.0;
            for x in (0..w).rev() {
                bwd = energy[x] + decay * bwd;
                out_row[x] = ((out_row[x] + bwd - energy[x]) * norm).clamp(0.0, 16.0);
            }
        });
    let mut out: Rgba32FImage = Rgba32FImage::new(w_u32, h_u32);
    let dst: &mut [[f32; 4]] = &mut out.as_mut().as_chunks_mut::<4>().0[..count];
    dst.par_chunks_mut(w)
        .enumerate()
        .for_each(|(y, out_row): (usize, &mut [[f32; 4]])| {
            let y_up: usize = y.saturating_sub(1) * w;
            let y_mid: usize = y * w;
            let y_dn: usize = (y + 1).min(h - 1) * w;
            for (x, slot) in out_row.iter_mut().enumerate() {
                let p: [f32; 4] = sanitize_pixel(src_px[y_mid + x]);
                let s_val: f32 =
                    (0.25 * streak[y_up + x] + 0.5 * streak[y_mid + x] + 0.25 * streak[y_dn + x])
                        * inten;
                *slot = [
                    sanitize_channel(p[0] + s_val * clean_tint[0]),
                    sanitize_channel(p[1] + s_val * clean_tint[1]),
                    sanitize_channel(p[2] + s_val * clean_tint[2]),
                    p[3],
                ];
            }
        });
    out
}

/// Evaluates a smooth perceptual OKLab skin-tone probability weight in `0..=1` for a linear RGB sample.
///
/// # Arguments
/// - `[f32; 3]` - Non-negative finite linear RGB sample.
///
/// # Returns
/// - `f32` - Smooth skin-tone mask weight (`0.0` for cool/non-skin hues, `1.0` for natural skin tones).
fn skin_tone_weight_linear(rgb: [f32; 3]) -> f32 {
    if rgb[0] <= rgb[2] * 1.1 || rgb[0] <= rgb[1] * 0.9 {
        return 0.0;
    }
    let lab: [f32; 3] = ColorMath::linear_to_oklab(rgb);
    if lab[1] <= 0.005 || lab[2] <= 0.005 {
        return 0.0;
    }
    let hue: f32 = lab[2].atan2(lab[1]);
    let chroma: f32 = lab[1].hypot(lab[2]);
    let w_hue: f32 =
        ImageMath::smoothstep(0.05, 0.30, hue) * (1.0 - ImageMath::smoothstep(1.10, 1.35, hue));
    let w_ch: f32 = ImageMath::smoothstep(0.015, 0.04, chroma)
        * (1.0 - ImageMath::smoothstep(0.20, 0.30, chroma));
    let w_l: f32 = ImageMath::smoothstep(0.18, 0.32, lab[0])
        * (1.0 - ImageMath::smoothstep(0.92, 1.05, lab[0]));
    (w_hue * w_ch * w_l).clamp(0.0, 1.0)
}

/// Applies DaVinci-style real-time edge-preserving skin beauty smoothing via [`ImageMath::bilateral_grid_plane`].
///
/// # Arguments
/// - `&Rgba32FImage` - Source linear RGBA32F frame.
/// - `f32` - Overall smoothing blend strength in `0.0..=1.0`.
/// - `f32` - Spatial bilateral sigma in pixels (`1.0..=32.0`).
/// - `f32` - Intensity range bilateral sigma (`0.01..=0.5`).
/// - `f32` - Skin-tone selectivity in `0.0..=1.0` (`0.0` = full-frame, `1.0` = skin tones only).
///
/// # Returns
/// - `Rgba32FImage` - Edge-preserving smoothed linear RGBA32F frame preserving exact alpha.
fn apply_skin_beauty_denoise(
    src: &Rgba32FImage,
    strength: f32,
    spatial_sigma: f32,
    range_sigma: f32,
    skin_protect: f32,
) -> Rgba32FImage {
    let (w_u32, h_u32): (u32, u32) = src.dimensions();
    let s: f32 = if strength.is_finite() {
        strength.clamp(0.0, 1.0)
    } else {
        0.0
    };
    if w_u32 == 0 || h_u32 == 0 || s <= 0.0 {
        return sanitize_image(src);
    }
    let ss: f32 = if spatial_sigma.is_finite() && spatial_sigma > 0.0 {
        spatial_sigma.clamp(MIN_SKIN_BEAUTY_SPATIAL_SIGMA, MAX_SKIN_BEAUTY_SPATIAL_SIGMA)
    } else {
        DEFAULT_SKIN_BEAUTY_SPATIAL_SIGMA
    };
    let sr: f32 = if range_sigma.is_finite() && range_sigma > 0.0 {
        range_sigma.clamp(MIN_SKIN_BEAUTY_RANGE_SIGMA, MAX_SKIN_BEAUTY_RANGE_SIGMA)
    } else {
        DEFAULT_SKIN_BEAUTY_RANGE_SIGMA
    };
    let sp: f32 = if skin_protect.is_finite() {
        skin_protect.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let w: usize = w_u32 as usize;
    let h: usize = h_u32 as usize;
    let count: usize = w * h;
    let src_px: &[[f32; 4]] = &src.as_raw().as_chunks::<4>().0[..count];
    let use_half_chroma: bool = w >= 256 && h >= 256;
    let cw: usize = if use_half_chroma { w.div_ceil(2) } else { w };
    let ch_h: usize = if use_half_chroma { h.div_ceil(2) } else { h };
    let mut y_plane: Vec<f32> = vec![0.0; count];
    let mut co_plane: Vec<f32> = vec![0.0; cw * ch_h];
    let mut cg_plane: Vec<f32> = vec![0.0; cw * ch_h];
    if use_half_chroma {
        y_plane
            .par_chunks_mut(w)
            .enumerate()
            .for_each(|(y, y_row): (usize, &mut [f32])| {
                let row: &[[f32; 4]] = &src_px[y * w..(y + 1) * w];
                for (slot, &raw) in y_row.iter_mut().zip(row.iter()) {
                    let p: [f32; 4] = sanitize_pixel(raw);
                    if p[3] <= 1.0e-4 {
                        *slot = 0.0;
                    } else {
                        let r_t: f32 = compress_hdr_unit(p[0].max(0.0));
                        let g_t: f32 = compress_hdr_unit(p[1].max(0.0));
                        let b_t: f32 = compress_hdr_unit(p[2].max(0.0));
                        *slot = 0.2126 * r_t + 0.7152 * g_t + 0.0722 * b_t;
                    }
                }
            });
        co_plane
            .par_chunks_mut(cw)
            .zip(cg_plane.par_chunks_mut(cw))
            .enumerate()
            .for_each(
                |(hy, (co_row, cg_row)): (usize, (&mut [f32], &mut [f32]))| {
                    let sy0: usize = (hy * 2).min(h - 1);
                    let sy1: usize = (sy0 + 1).min(h - 1);
                    let r0: &[[f32; 4]] = &src_px[sy0 * w..(sy0 + 1) * w];
                    let r1: &[[f32; 4]] = &src_px[sy1 * w..(sy1 + 1) * w];
                    for hx in 0..cw {
                        let sx0: usize = (hx * 2).min(w - 1);
                        let sx1: usize = (sx0 + 1).min(w - 1);
                        let mut sum_co: f32 = 0.0;
                        let mut sum_cg: f32 = 0.0;
                        let mut wt: f32 = 0.0;
                        for &raw in &[r0[sx0], r0[sx1], r1[sx0], r1[sx1]] {
                            let p: [f32; 4] = sanitize_pixel(raw);
                            if p[3] > 1.0e-4 {
                                let r_t: f32 = compress_hdr_unit(p[0].max(0.0));
                                let g_t: f32 = compress_hdr_unit(p[1].max(0.0));
                                let b_t: f32 = compress_hdr_unit(p[2].max(0.0));
                                let yt: f32 = 0.2126 * r_t + 0.7152 * g_t + 0.0722 * b_t;
                                sum_co += r_t - yt;
                                sum_cg += b_t - yt;
                                wt += 1.0;
                            }
                        }
                        if wt > 0.0 {
                            let inv_w: f32 = 1.0 / wt;
                            co_row[hx] = sum_co * inv_w;
                            cg_row[hx] = sum_cg * inv_w;
                        }
                    }
                },
            );
    } else {
        for (i, &raw) in src_px.iter().enumerate() {
            let p: [f32; 4] = sanitize_pixel(raw);
            if p[3] > 1.0e-4 {
                let r_t: f32 = compress_hdr_unit(p[0].max(0.0));
                let g_t: f32 = compress_hdr_unit(p[1].max(0.0));
                let b_t: f32 = compress_hdr_unit(p[2].max(0.0));
                let yt: f32 = 0.2126 * r_t + 0.7152 * g_t + 0.0722 * b_t;
                y_plane[i] = yt;
                co_plane[i] = r_t - yt;
                cg_plane[i] = b_t - yt;
            }
        }
    }
    let chroma_ss: f32 = if use_half_chroma {
        (ss * 0.5).max(1.0)
    } else {
        ss
    };
    let (fy, (fco, fcg)): (Vec<f32>, (Vec<f32>, Vec<f32>)) = join(
        || ImageMath::bilateral_grid_plane(&y_plane, w, h, ss, sr).unwrap_or(y_plane),
        || {
            join(
                || {
                    ImageMath::bilateral_grid_plane(&co_plane, cw, ch_h, chroma_ss, sr)
                        .unwrap_or(co_plane)
                },
                || {
                    ImageMath::bilateral_grid_plane(&cg_plane, cw, ch_h, chroma_ss, sr)
                        .unwrap_or(cg_plane)
                },
            )
        },
    );
    let mut out: Rgba32FImage = Rgba32FImage::new(w_u32, h_u32);
    let dst: &mut [[f32; 4]] = &mut out.as_mut().as_chunks_mut::<4>().0[..count];
    dst.par_chunks_mut(w)
        .enumerate()
        .for_each(|(y, out_row): (usize, &mut [[f32; 4]])| {
            let off: usize = y * w;
            let s_row: &[[f32; 4]] = &src_px[off..off + w];
            let fy_row: &[f32] = &fy[off..off + w];
            let cy_idx: usize = if use_half_chroma {
                (y / 2).min(ch_h - 1)
            } else {
                y
            };
            let co_row: &[f32] = &fco[cy_idx * cw..(cy_idx + 1) * cw];
            let cg_row: &[f32] = &fcg[cy_idx * cw..(cy_idx + 1) * cw];
            for (x, slot) in out_row.iter_mut().enumerate() {
                let p: [f32; 4] = sanitize_pixel(s_row[x]);
                if p[3] <= 1.0e-4 {
                    *slot = p;
                    continue;
                }
                let w_blend: f32 = if sp > 0.0 {
                    let sw: f32 =
                        skin_tone_weight_linear([p[0].max(0.0), p[1].max(0.0), p[2].max(0.0)]);
                    s * (1.0 - sp + sp * sw)
                } else {
                    s
                };
                if w_blend <= 1.0e-5 {
                    *slot = p;
                } else {
                    let cx_idx: usize = if use_half_chroma {
                        (x / 2).min(cw - 1)
                    } else {
                        x
                    };
                    let ys: f32 = fy_row[x];
                    let cos: f32 = co_row[cx_idx];
                    let cgs: f32 = cg_row[cx_idx];
                    let r_t: f32 = (ys + cos).max(0.0);
                    let b_t: f32 = (ys + cgs).max(0.0);
                    let g_t: f32 = ((ys - 0.2126 * r_t - 0.0722 * b_t) / 0.7152).max(0.0);
                    let sr_v: f32 = expand_hdr_unit(r_t);
                    let sg_v: f32 = expand_hdr_unit(g_t);
                    let sb_v: f32 = expand_hdr_unit(b_t);
                    let inv: f32 = 1.0 - w_blend;
                    *slot = [
                        sanitize_channel(p[0] * inv + sr_v * w_blend),
                        sanitize_channel(p[1] * inv + sg_v * w_blend),
                        sanitize_channel(p[2] * inv + sb_v * w_blend),
                        p[3],
                    ];
                }
            }
        });
    out
}

/// Applies identity in SDR `[0, 1]` and smooth logarithmic compression above `1.0` for HDR bilateral-grid stability.
///
/// # Arguments
/// - `f32` - Non-negative linear channel sample.
///
/// # Returns
/// - `f32` - Compressed scalar preserving exact `1:1` SDR scale.
fn compress_hdr_unit(v: f32) -> f32 {
    if v <= 1.0 { v } else { 1.0 + (v - 1.0).ln_1p() }
}

/// Inverts [`compress_hdr_unit`] back into bounded linear channel intensity.
///
/// # Arguments
/// - `f32` - Compressed non-negative scalar sample.
///
/// # Returns
/// - `f32` - Bounded finite linear channel intensity.
fn expand_hdr_unit(v: f32) -> f32 {
    if v <= 1.0 {
        v.max(0.0)
    } else {
        (1.0 + (v - 1.0).min(10.0).exp_m1()).clamp(0.0, MAX_FINITE_CHANNEL)
    }
}
