use super::*;

/// Solve the two stop-domain gains independently of the sample's brightness.
///
/// # Arguments
///
/// - `[f32; 4]` - One unassociated scene-linear RGBA pixel.
///
/// # Returns
///
/// - `Option<[f64; 2]>` - Unbounded temperature and tint, or no usable reference.
pub(crate) fn neutral_gains([r, g, b, alpha]: [f32; 4]) -> Option<[f64; 2]> {
    if ![r, g, b, alpha]
        .into_iter()
        .all(|v: f32| v.is_finite() && v > EPSILON)
    {
        return None;
    }
    let red: f64 = (f64::from(r) / f64::from(g)).log2();
    let blue: f64 = (f64::from(b) / f64::from(g)).log2();
    Some([
        (blue - red) / (2.0 * f64::from(TEMPERATURE_GAIN)),
        -(red + blue) / (4.0 * f64::from(TINT_GAIN)),
    ])
}

/// Repair isolated color spikes against the immutable source before any tone mapping.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Input in straight linear light.
/// - `&mut Rgba32FImage` - Copy of the source to update.
/// - `f32` - Fraction of the outlier replaced by the same-channel local median.
pub(crate) fn repair_hot_pixels(image: &Rgba32FImage, output: &mut Rgba32FImage, amount: f32) {
    let width: usize = image.width() as usize;
    let height: usize = image.height() as usize;
    if width < 2 || height < 2 {
        return;
    }
    let source: &[[f32; 4]] = &image.as_raw().as_chunks::<4>().0[..width * height];
    output.as_mut().as_chunks_mut::<4>().0[..source.len()]
        .par_chunks_exact_mut(width)
        .enumerate()
        .for_each(|(y, row): (usize, &mut [[f32; 4]])| {
            for (x, pixel) in row.iter_mut().enumerate() {
                let [r, g, b, alpha]: [f32; 4] = *pixel;
                if alpha <= 0.0 || !pixel.iter().copied().all(f32::is_finite) {
                    continue;
                }
                let channel: usize = if r >= g && r >= b {
                    0
                } else if g >= b {
                    1
                } else {
                    2
                };
                let peak: f32 = pixel[channel];
                let other: f32 = pixel[(channel + 1) % 3].max(pixel[(channel + 2) % 3]);
                let limit: f32 = (peak * HOT_RATIO).min(peak - HOT_DELTA);
                if peak < HOT_DELTA || other > limit {
                    continue;
                }
                let Some(median) = isolated_median(source, width, x, y, channel, limit) else {
                    continue;
                };
                let mix: f64 = f64::from(amount);
                pixel[channel] = (f64::from(peak) * (1.0 - mix) + f64::from(median) * mix) as f32;
            }
        });
}

/// Reject connected dots and multi-channel highlights before replacing one channel.
///
/// # Arguments
///
/// - `&[[f32; 4]]` - Original pixels, excluding any storage beyond the raster.
/// - `usize` - Nonzero row width.
/// - `usize` - Column of the candidate.
/// - `usize` - Row of the candidate.
/// - `usize` - Dominant RGB channel.
/// - `f32` - Largest neighboring RGB component consistent with an isolated spike.
///
/// # Returns
///
/// - `Option<f32>` - Local median for an isolated defect, otherwise no correction.
fn isolated_median(
    source: &[[f32; 4]],
    width: usize,
    x: usize,
    y: usize,
    channel: usize,
    limit: f32,
) -> Option<f32> {
    let mut samples: [[f32; 8]; 3] = [[0.0; 8]; 3];
    let mut count: usize = 0;
    for ny in y.saturating_sub(1)..=(y + 1).min(source.len() / width - 1) {
        for nx in x.saturating_sub(1)..=(x + 1).min(width - 1) {
            let sample: &[f32; 4] = &source[ny * width + nx];
            if (nx == x && ny == y)
                || sample[3] <= 0.0
                || !sample.iter().copied().all(f32::is_finite)
            {
                continue;
            }
            for c in 0..3 {
                if sample[c] > limit {
                    return None;
                }
                samples[c][count] = sample[c];
            }
            count += 1;
        }
    }
    if count < HOT_SUPPORT {
        return None;
    }
    let median: [f32; 3] = samples.map(|mut values: [f32; 8]| {
        values[..count].sort_unstable_by(f32::total_cmp);
        values[(count - 1) / 2].midpoint(values[count / 2])
    });
    let pixel: &[f32; 4] = &source[y * width + x];
    let rise: [f64; 3] = [0, 1, 2].map(|c: usize| f64::from(pixel[c]) - f64::from(median[c]));
    let guard: f64 = rise[channel] * HOT_COMPANION;
    if rise[(channel + 1) % 3] > guard || rise[(channel + 2) % 3] > guard {
        return None;
    }
    Some(median[channel])
}

/// Check whether further processing is needed after source-pixel repair.
///
/// # Arguments
///
/// - `&Adjustments` - Shared reference to a `Adjustments`.
///
/// # Returns
///
/// - `bool` - A boolean.
pub(crate) fn grade_is_neutral(settings: &Adjustments) -> bool {
    settings.get_exposure() == 0.0
        && settings.get_contrast() == 0.0
        && settings.get_highlights() == 0.0
        && settings.get_shadows() == 0.0
        && settings.get_whites() == 0.0
        && settings.get_blacks() == 0.0
        && settings.get_temperature() == 0.0
        && settings.get_tint() == 0.0
        && settings.get_saturation() == 0.0
        && settings.get_vibrance() == 0.0
        && settings.get_texture() == 0.0
        && settings.get_clarity() == 0.0
        && settings.get_dehaze() == 0.0
        && settings.get_vignette() == 0.0
        && settings.get_sharpen() == 0.0
        && settings.get_denoise() == 0.0
        && settings.get_chroma_noise() == 0.0
        && settings.get_stretch() == 0.0
        && settings.get_gradient() == 0.0
}

/// Check whether all three channels exceed display white in enough visible samples.
/// Even if all remaining pixels are HDR, too many ordinary samples rule out a stretch.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Linear sRGB RGBA image.
///
/// # Returns
///
/// - `bool` - Whether to measure robust endpoints for automatic display mapping.
pub(crate) fn detect_display_counts(image: &Rgba32FImage) -> bool {
    let pixel_count: usize = image.width() as usize * image.height() as usize;
    let size: usize = level_block_size(pixel_count);
    let total: usize = pixel_count.div_ceil(size);
    let max_ordinary: usize = total * (100 - DISPLAY_HDR_MIN_PERCENT) / 100;
    let mut visible: usize = 0;
    let mut ordinary: usize = 0;
    for (ordinal, block) in image.as_raw()[..pixel_count * 4]
        .chunks(size * 4)
        .enumerate()
    {
        let pixel: &[f32] = level_pixel(ordinal, block);
        if pixel[3] > 0.0 {
            visible += 1;
            if !(pixel[0] > DISPLAY_HDR_THRESHOLD
                && pixel[1] > DISPLAY_HDR_THRESHOLD
                && pixel[2] > DISPLAY_HDR_THRESHOLD)
            {
                ordinary += 1;
                if ordinary > max_ordinary {
                    return false;
                }
            }
        }
    }
    visible != 0 && (visible - ordinary) * 100 >= visible * DISPLAY_HDR_MIN_PERCENT
}

/// Precompute per-image hoisted global development constants once before parallel pixel loops.
///
/// # Arguments
///
/// - `&Adjustments` - Active creative adjustments.
///
/// # Returns
///
/// - `GlobalDevelopParams` - Precomputed per-image multipliers and active-stage flags.
pub(crate) fn build_global_params(settings: &Adjustments) -> GlobalDevelopParams {
    let exposure_gain: f32 =
        bounded(settings.get_exposure(), MIN_EXPOSURE_EV, MAX_EXPOSURE_EV).exp2();
    let temperature: f32 = bounded(settings.get_temperature(), MIN_SIGNED, MAX_SIGNED);
    let tint: f32 = bounded(settings.get_tint(), MIN_SIGNED, MAX_SIGNED);
    let wb_gains: [f32; 3] = if temperature != 0.0 || tint != 0.0 {
        let warm: f32 = (temperature * TEMPERATURE_GAIN).exp2();
        let cool: f32 = (-temperature * TEMPERATURE_GAIN).exp2();
        let magenta: f32 = (tint * TINT_GAIN).exp2();
        [
            exposure_gain * warm * magenta,
            exposure_gain / magenta,
            exposure_gain * cool * magenta,
        ]
    } else {
        [exposure_gain, exposure_gain, exposure_gain]
    };
    let contrast: f32 = bounded(settings.get_contrast(), MIN_SIGNED, MAX_SIGNED);
    let highlights: f32 = bounded(settings.get_highlights(), MIN_SIGNED, MAX_SIGNED);
    let shadows: f32 = bounded(settings.get_shadows(), MIN_SIGNED, MAX_SIGNED);
    let whites: f32 = bounded(settings.get_whites(), MIN_SIGNED, MAX_SIGNED);
    let blacks: f32 = bounded(settings.get_blacks(), MIN_SIGNED, MAX_SIGNED);
    let saturation: f32 = bounded(settings.get_saturation(), MIN_SIGNED, MAX_SIGNED);
    let vibrance: f32 = bounded(settings.get_vibrance(), MIN_SIGNED, MAX_SIGNED);
    let stretch: f32 = bounded(settings.get_stretch(), 0.0, UNIT_MAX);
    let softness: f32 = 1.0 + stretch * (STRETCH_SOFTNESS - 1.0);
    let inv_norm: f32 = if stretch != 0.0 {
        1.0 / softness.asinh()
    } else {
        1.0
    };
    GlobalDevelopParams {
        wb_gains,
        has_contrast: contrast != 0.0,
        contrast_exp: contrast.exp2(),
        scene_gray_ln: SCENE_GRAY.ln(),
        has_tonal: highlights != 0.0 || shadows != 0.0 || whites != 0.0,
        highlights,
        shadows,
        whites,
        has_blacks: blacks != 0.0,
        blacks_lift: blacks * BLACK_LIFT,
        has_color: saturation != 0.0 || vibrance != 0.0,
        sat_scale: 1.0 + saturation,
        vibrance,
        has_stretch: stretch != 0.0,
        stretch,
        softness,
        inv_norm,
    }
}

/// Fast branchless SIMD-vectorizable `2.0^x` accurate to full `f32` precision (`< 2e-7` relative error).
///
/// # Arguments
///
/// - `f32` - Exponent value clamped to `[-30.0, 30.0]`.
///
/// # Returns
///
/// - `f32` - Accurate `2.0^x` result.
pub(crate) fn fast_exp2_clamped(x: f32) -> f32 {
    let xc: f32 = x.clamp(-30.0, 30.0);
    let n: f32 = xc.floor();
    let f: f32 = xc - n;
    let ni: i32 = n as i32;
    let pow2_n: f32 = f32::from_bits(((ni + 127) as u32) << 23);
    let poly: f32 = 1.0
        + f * (LN_2 + f * (0.240_226_5 + f * (0.055_504_1 + f * (0.009_618_1 + f * 0.001_333_4))));
    pow2_n * poly
}

/// Apply hoisted per-pixel global development stages reading `src` and writing `dst` in one pass.
///
/// # Arguments
///
/// - `&[f32; 4]` - Source RGBA pixel.
/// - `&mut [f32; 4]` - Destination RGBA pixel.
/// - `&GlobalDevelopParams` - Precomputed per-image global development constants.
pub(crate) fn develop_global_pixel_into(
    src: &[f32; 4],
    dst: &mut [f32; 4],
    params: &GlobalDevelopParams,
) {
    dst[3] = src[3];
    if src[3] <= 0.0 {
        dst[0] = src[0];
        dst[1] = src[1];
        dst[2] = src[2];
        return;
    }
    let mut rgb: [f32; 3] = [
        finite_nonnegative(finite_nonnegative(src[0]) * params.wb_gains[0]),
        finite_nonnegative(finite_nonnegative(src[1]) * params.wb_gains[1]),
        finite_nonnegative(finite_nonnegative(src[2]) * params.wb_gains[2]),
    ];
    if params.has_contrast {
        for value in &mut rgb {
            if *value > 0.0 {
                let logarithm: f32 = params.scene_gray_ln
                    + (value.ln() - params.scene_gray_ln) * params.contrast_exp;
                *value = finite_nonnegative(logarithm.exp());
            }
        }
    }
    if params.has_tonal || params.has_blacks {
        let luma: f32 = luminance(rgb);
        let shadow_mask: f32 = 1.0 - smoothstep(0.0, SHADOW_END, luma);
        let tonal_gain: f32 = if params.has_tonal {
            let highlight_mask: f32 = smoothstep(HIGHLIGHT_START, HIGHLIGHT_END, luma);
            let white_mask: f32 = smoothstep(WHITE_START, WHITE_END, luma);
            fast_exp2_clamped(
                (params.highlights * highlight_mask
                    + params.shadows * shadow_mask
                    + params.whites * white_mask)
                    * TONAL_GAIN,
            )
        } else {
            1.0
        };
        let black_offset: f32 = if params.has_blacks {
            params.blacks_lift * shadow_mask
        } else {
            0.0
        };
        for value in &mut rgb {
            *value = finite_nonnegative(*value * tonal_gain + black_offset);
        }
    }
    if params.has_color {
        let adjusted_luma: f32 = luminance(rgb);
        let maximum: f32 = rgb[0].max(rgb[1]).max(rgb[2]);
        let minimum: f32 = rgb[0].min(rgb[1]).min(rgb[2]);
        let chroma: f32 = (maximum - minimum) / (maximum + EPSILON);
        let color_factor: f32 =
            params.sat_scale * (1.0 + params.vibrance * (1.0 - clamp01(chroma)));
        for value in &mut rgb {
            *value = finite_nonnegative(adjusted_luma + (*value - adjusted_luma) * color_factor);
        }
    }
    if params.has_stretch {
        let one_minus: f32 = 1.0 - params.stretch;
        for value in &mut rgb {
            let mapped: f32 = (params.softness * *value).asinh() * params.inv_norm;
            *value = finite_nonnegative(*value * one_minus + mapped * params.stretch);
        }
    }
    dst[0] = rgb[0];
    dst[1] = rgb[1];
    dst[2] = rgb[2];
}

/// Process a 4-pixel quad through the branch-free SIMD-vectorizable global development path (no contrast/stretch).
///
/// # Arguments
///
/// - `&mut [[f32; 4]]` - Four destination RGBA pixels.
/// - `&[[f32; 4]]` - Four finite, non-negative, visible source RGBA pixels within `[0, 1e15]`.
/// - `&GlobalDevelopParams` - Precomputed per-image global development constants.
fn develop_quad_fast_simple(dq: &mut [[f32; 4]], sq: &[[f32; 4]], params: &GlobalDevelopParams) {
    let wb0: f32 = params.wb_gains[0];
    let wb1: f32 = params.wb_gains[1];
    let wb2: f32 = params.wb_gains[2];
    let mut r: [f32; 4] = [
        sq[0][0] * wb0,
        sq[1][0] * wb0,
        sq[2][0] * wb0,
        sq[3][0] * wb0,
    ];
    let mut g: [f32; 4] = [
        sq[0][1] * wb1,
        sq[1][1] * wb1,
        sq[2][1] * wb1,
        sq[3][1] * wb1,
    ];
    let mut b: [f32; 4] = [
        sq[0][2] * wb2,
        sq[1][2] * wb2,
        sq[2][2] * wb2,
        sq[3][2] * wb2,
    ];
    if params.has_tonal || params.has_blacks {
        let inv_sh: f32 = 1.0 / SHADOW_END;
        let inv_hi: f32 = 1.0 / (HIGHLIGHT_END - HIGHLIGHT_START);
        let inv_wh: f32 = 1.0 / (WHITE_END - WHITE_START);
        let mut luma: [f32; 4] = [0.0; 4];
        let mut sh_mask: [f32; 4] = [0.0; 4];
        for i in 0..4 {
            let y: f32 = r[i] * REC709_RED + g[i] * REC709_GREEN + b[i] * REC709_BLUE;
            luma[i] = y;
            let t_s: f32 = (y * inv_sh).clamp(0.0, 1.0);
            sh_mask[i] = 1.0 - t_s * t_s * (3.0 - 2.0 * t_s);
        }
        let mut gain: [f32; 4] = [1.0; 4];
        if params.has_tonal {
            for i in 0..4 {
                let y: f32 = luma[i];
                let t_h: f32 = ((y - HIGHLIGHT_START) * inv_hi).clamp(0.0, 1.0);
                let hi_mask: f32 = t_h * t_h * (3.0 - 2.0 * t_h);
                let t_w: f32 = ((y - WHITE_START) * inv_wh).clamp(0.0, 1.0);
                let wh_mask: f32 = t_w * t_w * (3.0 - 2.0 * t_w);
                let exp_v: f32 = (params.highlights * hi_mask
                    + params.shadows * sh_mask[i]
                    + params.whites * wh_mask)
                    * TONAL_GAIN;
                gain[i] = fast_exp2_clamped(exp_v);
            }
        }
        if params.has_blacks {
            for i in 0..4 {
                let off: f32 = params.blacks_lift * sh_mask[i];
                r[i] = (r[i] * gain[i] + off).max(0.0);
                g[i] = (g[i] * gain[i] + off).max(0.0);
                b[i] = (b[i] * gain[i] + off).max(0.0);
            }
        } else {
            for i in 0..4 {
                r[i] *= gain[i];
                g[i] *= gain[i];
                b[i] *= gain[i];
            }
        }
    }
    if params.has_color {
        let sat_s: f32 = params.sat_scale;
        let vib: f32 = params.vibrance;
        for i in 0..4 {
            let y: f32 = r[i] * REC709_RED + g[i] * REC709_GREEN + b[i] * REC709_BLUE;
            let hi: f32 = r[i].max(g[i]).max(b[i]);
            let lo: f32 = r[i].min(g[i]).min(b[i]);
            let chroma: f32 = ((hi - lo) / (hi + EPSILON)).clamp(0.0, 1.0);
            let cf: f32 = sat_s * (1.0 + vib * (1.0 - chroma));
            r[i] = (y + (r[i] - y) * cf).max(0.0);
            g[i] = (y + (g[i] - y) * cf).max(0.0);
            b[i] = (y + (b[i] - y) * cf).max(0.0);
        }
    }
    for i in 0..4 {
        dq[i] = [r[i], g[i], b[i], sq[i][3]];
    }
}

/// Apply hoisted SIMD-vectorizable global development across one contiguous RGBA chunk with exact HDR/non-finite fallback.
///
/// # Arguments
///
/// - `&mut [f32]` - Destination RGBA32F chunk slice.
/// - `&[f32]` - Source RGBA32F chunk slice of identical length.
/// - `&GlobalDevelopParams` - Precomputed per-image global development constants.
pub(crate) fn develop_global_chunk_fast(
    dst_chunk: &mut [f32],
    src_chunk: &[f32],
    params: &GlobalDevelopParams,
) {
    let dst_px: &mut [[f32; 4]] = dst_chunk.as_chunks_mut::<4>().0;
    let src_px: &[[f32; 4]] = src_chunk.as_chunks::<4>().0;
    if params.has_contrast || params.has_stretch {
        for (dst, src) in dst_px.iter_mut().zip(src_px.iter()) {
            develop_global_pixel_into(src, dst, params);
        }
        return;
    }
    let quad_count: usize = dst_px.len() / 4;
    let main_len: usize = quad_count * 4;
    for q in 0..quad_count {
        let base: usize = q * 4;
        let sq: &[[f32; 4]] = &src_px[base..base + 4];
        let dq: &mut [[f32; 4]] = &mut dst_px[base..base + 4];
        let a_sum: f32 = sq[0][3] + sq[1][3] + sq[2][3] + sq[3][3];
        let a_min: f32 = sq[0][3].min(sq[1][3]).min(sq[2][3]).min(sq[3][3]);
        let rgb_sum: f32 = (sq[0][0] + sq[0][1] + sq[0][2])
            + (sq[1][0] + sq[1][1] + sq[1][2])
            + (sq[2][0] + sq[2][1] + sq[2][2])
            + (sq[3][0] + sq[3][1] + sq[3][2]);
        let rgb_min: f32 = sq[0][0]
            .min(sq[0][1])
            .min(sq[0][2])
            .min(sq[1][0])
            .min(sq[1][1])
            .min(sq[1][2])
            .min(sq[2][0])
            .min(sq[2][1])
            .min(sq[2][2])
            .min(sq[3][0])
            .min(sq[3][1])
            .min(sq[3][2]);
        if a_sum.is_finite() && a_min > 0.0 && (0.0..=1.0e15).contains(&rgb_sum) && rgb_min >= 0.0 {
            develop_quad_fast_simple(dq, sq, params);
        } else {
            for i in 0..4 {
                develop_global_pixel_into(&sq[i], &mut dq[i], params);
            }
        }
    }
    for (dst, src) in dst_px[main_len..].iter_mut().zip(src_px[main_len..].iter()) {
        develop_global_pixel_into(src, dst, params);
    }
}

/// Apply halo-free fine-scale edge-aware surface texture enhancement via guided-filter detail decomposition.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Linear RGBA32F input image.
/// - `f32` - Signed texture strength in `-1..=1`.
///
/// # Returns
///
/// - `Rgba32FImage` - Texture-enhanced linear RGBA32F image preserving alpha.
pub(crate) fn apply_texture(image: &Rgba32FImage, amount: f32) -> Rgba32FImage {
    let width: u32 = image.width();
    let height: u32 = image.height();
    let plane: Vec<f32> = luma_plane(image);
    let radius: u32 = (local_radius(width, height) / 3).clamp(1, 12);
    let base: Vec<f32> = guided_filter_plane(&plane, width, height, radius, TEXTURE_EPS);
    let mut output: Rgba32FImage = image.clone();
    output
        .as_mut()
        .par_chunks_exact_mut(4)
        .enumerate()
        .for_each(|(index, pixel): (usize, &mut [f32])| {
            let luma: f32 = plane[index];
            let mask: f32 = smoothstep(0.0, 0.01, luma) * (1.0 - smoothstep(2.0, 12.0, luma));
            let target: f32 =
                finite_nonnegative(luma + amount * TEXTURE_GAIN * (luma - base[index]) * mask);
            if luma > EPSILON {
                scale_rgb(pixel, target / luma);
            } else {
                scale_rgb(pixel, 0.0);
            }
        });
    output
}

/// Apply halo-free edge-aware midtone clarity via guided-filter detail decomposition.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Shared reference to a `Rgba32FImage`.
/// - `f32` - A 32-bit float (`f32`).
///
/// # Returns
///
/// - `Rgba32FImage` - A `Rgba32FImage` value.
pub(crate) fn apply_clarity(image: &Rgba32FImage, amount: f32) -> Rgba32FImage {
    let width: u32 = image.width();
    let height: u32 = image.height();
    let plane: Vec<f32> = luma_plane(image);
    let radius: u32 = local_radius(width, height);
    let base: Vec<f32> = guided_filter_plane(&plane, width, height, radius, CLARITY_EPS);
    let mut output: Rgba32FImage = image.clone();
    output
        .as_mut()
        .par_chunks_exact_mut(4)
        .enumerate()
        .for_each(|(index, pixel): (usize, &mut [f32])| {
            let luma: f32 = plane[index];
            let midtone_mask: f32 = smoothstep(0.0, CLARITY_LOW_END, luma)
                * (1.0 - smoothstep(CLARITY_HIGH_START, CLARITY_HIGH_END, luma));
            let target: f32 = finite_nonnegative(
                luma + amount * CLARITY_GAIN * (luma - base[index]) * midtone_mask,
            );
            if luma > EPSILON {
                scale_rgb(pixel, target / luma);
            } else {
                scale_rgb(pixel, 0.0);
            }
        });
    output
}

/// Estimate symmetry-preserving global atmospheric light from the brightest 0.1% dark-channel pixels.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Linear RGBA32F input image.
/// - `&[f32]` - Dark-channel plane.
///
/// # Returns
///
/// - `[f32; 3]` - Per-channel atmospheric light `[A_r, A_g, A_b]`.
fn estimate_airlight(image: &Rgba32FImage, dark: &[f32]) -> [f32; 3] {
    if dark.is_empty() {
        return [1.0; 3];
    }
    let step: usize = (dark.len() / 16_384).max(1);
    let mut sample: Vec<f32> = dark.iter().step_by(step).copied().collect();
    let keep_idx: usize = ((sample.len() as f32 * 0.999).floor() as usize).min(sample.len() - 1);
    sample.select_nth_unstable_by(keep_idx, |a: &f32, b: &f32| a.total_cmp(b));
    let threshold: f32 = sample[keep_idx];
    let pixels: &[[f32; 4]] = &image.as_raw().as_chunks::<4>().0[..dark.len()];
    let (sum_r, sum_g, sum_b, count): (f64, f64, f64, u64) = dark
        .par_iter()
        .zip(pixels.par_iter())
        .fold(
            || (0.0_f64, 0.0_f64, 0.0_f64, 0_u64),
            |(sr, sg, sb, cnt): (f64, f64, f64, u64), (&d, px): (&f32, &[f32; 4])| {
                if d >= threshold && px[3] > 0.0 {
                    (
                        sr + f64::from(finite_nonnegative(px[0])),
                        sg + f64::from(finite_nonnegative(px[1])),
                        sb + f64::from(finite_nonnegative(px[2])),
                        cnt + 1,
                    )
                } else {
                    (sr, sg, sb, cnt)
                }
            },
        )
        .reduce(
            || (0.0_f64, 0.0_f64, 0.0_f64, 0_u64),
            |a: (f64, f64, f64, u64), b: (f64, f64, f64, u64)| {
                (a.0 + b.0, a.1 + b.1, a.2 + b.2, a.3 + b.3)
            },
        );
    if count == 0 {
        return [1.0; 3];
    }
    let inv: f64 = 1.0 / count as f64;
    [
        ((sum_r * inv) as f32).max(EPSILON),
        ((sum_g * inv) as f32).max(EPSILON),
        ((sum_b * inv) as f32).max(EPSILON),
    ]
}

/// Apply guided-filter dark-channel haze removal (`amount > 0`) or physically-based atmospheric mist (`amount < 0`).
///
/// # Arguments
///
/// - `&Rgba32FImage` - Shared reference to a `Rgba32FImage`.
/// - `f32` - Signed dehaze/mist strength in `-1..=1`.
///
/// # Returns
///
/// - `Rgba32FImage` - A `Rgba32FImage` value.
pub(crate) fn apply_dehaze(image: &Rgba32FImage, amount: f32) -> Rgba32FImage {
    let width: u32 = image.width();
    let height: u32 = image.height();
    let guide: Vec<f32> = luma_plane(image);
    let minima: Vec<f32> = image
        .as_raw()
        .par_chunks_exact(4)
        .map(|pixel: &[f32]| {
            finite_nonnegative(pixel[0])
                .min(finite_nonnegative(pixel[1]))
                .min(finite_nonnegative(pixel[2]))
                .min(1.0e12)
        })
        .collect();
    let radius: u32 = local_radius(width, height);
    let dark_raw: Vec<f32> = extreme_filter_plane(&minima, width, height, radius, false);
    let airlight: [f32; 3] = estimate_airlight(image, &dark_raw);
    let guide_radius: u32 = radius.saturating_mul(2).min(MAX_LOCAL_RADIUS);
    if amount > 0.0 {
        let norm_min: Vec<f32> = image
            .as_raw()
            .par_chunks_exact(4)
            .map(|pixel: &[f32]| {
                (finite_nonnegative(pixel[0]) / airlight[0])
                    .min(finite_nonnegative(pixel[1]) / airlight[1])
                    .min(finite_nonnegative(pixel[2]) / airlight[2])
            })
            .collect();
        let dark_norm: Vec<f32> = extreme_filter_plane(&norm_min, width, height, radius, false);
        let raw_trans: Vec<f32> = dark_norm
            .par_iter()
            .map(|&d: &f32| (1.0 - DEHAZE_OMEGA * clamp01(d)).max(DEHAZE_MIN_TRANSMISSION))
            .collect();
        let refined_trans: Vec<f32> = guided_filter_with_guide(
            &guide,
            &raw_trans,
            width,
            height,
            guide_radius,
            DEHAZE_GUIDE_EPS,
        );
        let mut output: Rgba32FImage = image.clone();
        output
            .as_mut()
            .par_chunks_exact_mut(4)
            .enumerate()
            .for_each(|(index, pixel): (usize, &mut [f32])| {
                let transmission: f32 = refined_trans[index].clamp(DEHAZE_MIN_TRANSMISSION, 1.0);
                for (c, value) in pixel.iter_mut().take(3).enumerate() {
                    let src_v: f32 = finite_nonnegative(*value).min(1.0e12);
                    let atm: f32 = airlight[c];
                    let restored: f32 = finite_nonnegative((src_v - atm) / transmission + atm);
                    *value = finite_nonnegative(src_v * (1.0 - amount) + restored * amount);
                }
            });
        output
    } else {
        let mist: f32 = (-amount).clamp(0.0, 1.0);
        let maxima: Vec<f32> = image
            .as_raw()
            .par_chunks_exact(4)
            .map(|pixel: &[f32]| {
                finite_nonnegative(pixel[0])
                    .max(finite_nonnegative(pixel[1]))
                    .max(finite_nonnegative(pixel[2]))
                    .min(1.0e12)
            })
            .collect();
        let air_local: Vec<f32> = box_blur_plane(&maxima, width, height, radius.saturating_mul(3));
        let depth_cue: Vec<f32> = guided_filter_with_guide(
            &guide,
            &dark_raw,
            width,
            height,
            guide_radius,
            DEHAZE_GUIDE_EPS,
        );
        let air_luma: f32 = luminance(airlight).max(0.5);
        let mut output: Rgba32FImage = image.clone();
        output
            .as_mut()
            .par_chunks_exact_mut(4)
            .enumerate()
            .for_each(|(index, pixel): (usize, &mut [f32])| {
                let soft_air: f32 = air_local[index].max(EPSILON);
                let veil: f32 = 0.55 * air_luma + 0.45 * soft_air;
                let cue: f32 = clamp01(depth_cue[index] / soft_air);
                let veil_weight: f32 = (mist * (0.45 + 0.35 * cue)).clamp(0.0, 0.92);
                for value in pixel.iter_mut().take(3) {
                    let src: f32 = finite_nonnegative(*value);
                    *value = finite_nonnegative(src * (1.0 - veil_weight) + veil * veil_weight);
                }
            });
        output
    }
}

/// Implements the `apply_denoise` operation on [`Develop`].
///
/// # Arguments
///
/// - `&Rgba32FImage` - Shared reference to a `Rgba32FImage`.
/// - `f32` - A 32-bit float (`f32`).
///
/// # Returns
///
/// - `Rgba32FImage` - A `Rgba32FImage` value.
pub(crate) fn apply_denoise(image: &Rgba32FImage, amount: f32) -> Rgba32FImage {
    if !image
        .as_raw()
        .as_chunks::<4>()
        .0
        .iter()
        .any(|pixel: &[f32; 4]| pixel[3] > 0.0)
    {
        return image.clone();
    }
    let width: usize = image.width() as usize;
    let height: usize = image.height() as usize;
    let mut output: Rgba32FImage = image.clone();
    output
        .as_mut()
        .par_chunks_exact_mut(4)
        .enumerate()
        .for_each(|(index, pixel): (usize, &mut [f32])| {
            if pixel[3] <= 0.0 {
                return;
            }
            sanitize_rgb_nonfinite(pixel);
            let column: usize = index % width;
            let row: usize = index / width;
            let luma: f32 = luminance([pixel[0], pixel[1], pixel[2]]);
            let mut minimum: f32 = f32::MAX;
            let mut maximum: f32 = f32::NEG_INFINITY;
            let mut neighborhood: [(usize, f32); 9] = [(0, 0.0); 9];
            let mut count: usize = 0;
            for delta_y in -1_i32..=1_i32 {
                for delta_x in -1_i32..=1_i32 {
                    let neighbor_x: i32 = column as i32 + delta_x;
                    let neighbor_y: i32 = row as i32 + delta_y;
                    if neighbor_x < 0
                        || neighbor_y < 0
                        || neighbor_x >= width as i32
                        || neighbor_y >= height as i32
                    {
                        continue;
                    }
                    let neighbor: usize = neighbor_y as usize * width + neighbor_x as usize;
                    let source: &[f32] = &image.as_raw()[neighbor * 4..neighbor * 4 + 4];
                    if source[3] <= 0.0
                        || !source[0].is_finite()
                        || !source[1].is_finite()
                        || !source[2].is_finite()
                    {
                        continue;
                    }
                    let neighbor_luma: f32 = luminance([source[0], source[1], source[2]]);
                    neighborhood[count] = (neighbor, neighbor_luma);
                    count += 1;
                    // Preserve the existing forward-biased radius-one extrema window.
                    if delta_y >= 0 && delta_x >= 0 && source[3] > 0.0 {
                        minimum = minimum.min(neighbor_luma);
                        maximum = maximum.max(neighbor_luma);
                    }
                }
            }
            let sigma: f32 = ((maximum - minimum) * DENOISE_RANGE_GAIN).max(DENOISE_MIN_SIGMA);
            let mut sums: [f32; 3] = [0.0; 3];
            let mut weight_sum: f32 = 0.0;
            for &(neighbor, neighbor_luma) in neighborhood.iter().take(count) {
                if image.as_raw()[neighbor * 4 + 3] <= 0.0 {
                    continue;
                }
                let distance: f32 = (neighbor_luma - luma) / sigma;
                let weight: f32 = if distance.abs() > 8.0 {
                    0.0
                } else {
                    (-0.5 * distance * distance).exp()
                };
                weight_sum += weight;
                for (channel, sum) in sums.iter_mut().enumerate() {
                    *sum += image.as_raw()[neighbor * 4 + channel] * weight;
                }
            }
            if weight_sum > EPSILON {
                for channel in 0..3 {
                    let averaged: f32 = sums[channel] / weight_sum;
                    pixel[channel] =
                        finite_nonnegative(pixel[channel] * (1.0 - amount) + averaged * amount);
                }
            }
        });
    output
}

/// Applies edge-aware chroma-only bilateral filtering without extra image planes.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Linear sRGB RGBA image.
/// - `f32` - Chroma denoising strength in `0..=1`.
///
/// # Returns
///
/// - `Rgba32FImage` - Filtered image with source luminance, alpha and hidden RGB preserved.
pub(crate) fn apply_chroma_noise(image: &Rgba32FImage, amount: f32) -> Rgba32FImage {
    let width: usize = image.width() as usize;
    let height: usize = image.height() as usize;
    let mut output: Rgba32FImage = image.clone();
    output
        .as_mut()
        .par_chunks_exact_mut(4)
        .enumerate()
        .for_each(|(index, pixel): (usize, &mut [f32])| {
            if pixel[3] <= 0.0 {
                return;
            }
            sanitize_rgb_nonfinite(pixel);
            let column: usize = index % width;
            let row: usize = index / width;
            let mut lumas: [f32; 9] = [0.0; 9];
            let mut chromas: [[f32; 3]; 9] = [[0.0; 3]; 9];
            let mut count: usize = 0;
            for delta_y in -1_i32..=1_i32 {
                for delta_x in -1_i32..=1_i32 {
                    let neighbor_x: i32 = column as i32 + delta_x;
                    let neighbor_y: i32 = row as i32 + delta_y;
                    if neighbor_x < 0
                        || neighbor_y < 0
                        || neighbor_x >= width as i32
                        || neighbor_y >= height as i32
                    {
                        continue;
                    }
                    let neighbor: usize = neighbor_y as usize * width + neighbor_x as usize;
                    let source: &[f32] = &image.as_raw()[neighbor * 4..neighbor * 4 + 4];
                    if source[3] <= 0.0
                        || !source[0].is_finite()
                        || !source[1].is_finite()
                        || !source[2].is_finite()
                    {
                        continue;
                    }
                    let luma: f32 = luminance([source[0], source[1], source[2]]);
                    lumas[count] = luma;
                    for channel in 0..3 {
                        chromas[count][channel] = source[channel] - luma;
                    }
                    count += 1;
                }
            }
            let center_luma: f32 = luminance([pixel[0], pixel[1], pixel[2]]);
            let center_chromas: [f32; 3] = [
                pixel[0] - center_luma,
                pixel[1] - center_luma,
                pixel[2] - center_luma,
            ];
            if lumas
                .iter()
                .take(count)
                .all(|sample: &f32| (*sample - center_luma).abs() <= EPSILON)
                && chromas.iter().take(count).all(|sample: &[f32; 3]| {
                    sample
                        .iter()
                        .zip(center_chromas.iter())
                        .all(|(actual, center): (&f32, &f32)| (*actual - *center).abs() <= EPSILON)
                })
            {
                return;
            }
            let mut luma_min: f32 = center_luma;
            let mut luma_max: f32 = center_luma;
            for sample in lumas.iter().take(count) {
                luma_min = luma_min.min(*sample);
                luma_max = luma_max.max(*sample);
            }
            let mut chroma_extent: f32 = 0.0;
            for channel in 0..3 {
                let mut chroma_min: f32 = center_chromas[channel];
                let mut chroma_max: f32 = center_chromas[channel];
                for sample in chromas.iter().take(count) {
                    chroma_min = chroma_min.min(sample[channel]);
                    chroma_max = chroma_max.max(sample[channel]);
                }
                chroma_extent = chroma_extent.max(chroma_max - chroma_min);
            }
            let luma_sigma: f32 =
                ((luma_max - luma_min) * DENOISE_RANGE_GAIN).max(DENOISE_MIN_SIGMA);
            let chroma_sigma: f32 = (chroma_extent * DENOISE_RANGE_GAIN).max(DENOISE_MIN_SIGMA);
            let mut sums: [f32; 3] = [0.0; 3];
            let mut weight_sum: f32 = 0.0;
            for sample in 0..count {
                let luma_distance: f32 = (lumas[sample] - center_luma) / luma_sigma;
                let mut chroma_distance_squared: f32 = 0.0;
                for channel in 0..3 {
                    let distance: f32 =
                        (chromas[sample][channel] - center_chromas[channel]) / chroma_sigma;
                    chroma_distance_squared += distance * distance;
                }
                let distance: f32 = luma_distance * luma_distance + chroma_distance_squared;
                let weight: f32 = if distance > 128.0 {
                    0.0
                } else {
                    (-0.5 * distance).exp()
                };
                weight_sum += weight;
                for channel in 0..3 {
                    sums[channel] += chromas[sample][channel] * weight;
                }
            }
            let mut filtered: [f32; 3] = [0.0; 3];
            if weight_sum > EPSILON {
                for channel in 0..3 {
                    filtered[channel] = sums[channel] / weight_sum;
                }
            }
            let negative_scale: f32 = (0..3)
                .map(|channel: usize| {
                    if filtered[channel] < 0.0 {
                        (center_luma / -filtered[channel]).min(1.0)
                    } else {
                        1.0
                    }
                })
                .fold(1.0, f32::min);
            for channel in 0..3 {
                let target: f32 =
                    finite_nonnegative(center_luma + filtered[channel] * negative_scale);
                pixel[channel] =
                    finite_nonnegative(pixel[channel] * (1.0 - amount) + target * amount);
            }
        });
    output
}

/// Implements the `apply_sharpen` operation on [`Develop`].
///
/// # Arguments
///
/// - `&Rgba32FImage` - Shared reference to a `Rgba32FImage`.
/// - `f32` - A 32-bit float (`f32`).
///
/// # Returns
///
/// - `Rgba32FImage` - A `Rgba32FImage` value.
pub(crate) fn apply_sharpen(image: &Rgba32FImage, amount: f32) -> Rgba32FImage {
    let width: u32 = image.width();
    let height: u32 = image.height();
    let plane: Vec<f32> = luma_plane(image);
    let radius: u32 = (width.min(height) / 256).clamp(1, 4);
    let blurred: Vec<f32> = box_blur_plane(&plane, width, height, radius);
    let mut output: Rgba32FImage = image.clone();
    output
        .as_mut()
        .par_chunks_exact_mut(4)
        .enumerate()
        .for_each(|(index, pixel): (usize, &mut [f32])| {
            let luma: f32 = plane[index];
            let target: f32 =
                finite_nonnegative(luma + amount * SHARPEN_GAIN * (luma - blurred[index]));
            if luma > EPSILON {
                scale_rgb(pixel, target / luma);
            } else {
                scale_rgb(pixel, 0.0);
            }
        });
    output
}

/// Implements the `apply_optics` operation on [`Develop`].
///
/// # Arguments
///
/// - `&Rgba32FImage` - Shared reference to a `Rgba32FImage`.
/// - `f32` - A 32-bit float (`f32`).
/// - `f32` - A 32-bit float (`f32`).
///
/// # Returns
///
/// - `Rgba32FImage` - A `Rgba32FImage` value.
pub(crate) fn apply_optics(image: &Rgba32FImage, vignette: f32, gradient: f32) -> Rgba32FImage {
    let width: f32 = image.width() as f32;
    let height: f32 = image.height() as f32;
    let mut output: Rgba32FImage = image.clone();
    output
        .as_mut()
        .par_chunks_exact_mut(4)
        .enumerate()
        .for_each(|(index, pixel): (usize, &mut [f32])| {
            let column: f32 = (index % image.width() as usize) as f32;
            let row: f32 = (index / image.width() as usize) as f32;
            let normalized_x: f32 = (column + 0.5) / width * 2.0 - 1.0;
            let normalized_y: f32 = (row + 0.5) / height * 2.0 - 1.0;
            let radius_squared: f32 = normalized_x * normalized_x + normalized_y * normalized_y;
            let vignette_gain: f32 = (1.0 - vignette * VIGNETTE_STRENGTH * radius_squared).max(0.0);
            let sky_position: f32 = (1.0 - (row + 0.5) / height).max(0.0);
            let gradient_gain: f32 =
                (-gradient * GRADIENT_STRENGTH * sky_position * sky_position).exp();
            scale_rgb(pixel, vignette_gain * gradient_gain);
        });
    output
}
