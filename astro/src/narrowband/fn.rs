use super::*;

/// Blends narrowband Ha, OIII and SII channels or injects continuum-subtracted Ha into RGB.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Linear Hydrogen-alpha channel image.
/// - `Option<&Rgba32FImage>` - Optional OIII channel image.
/// - `Option<&Rgba32FImage>` - Optional SII channel image.
/// - `Option<&Rgba32FImage>` - Optional broadband RGB image.
/// - `&NarrowbandOptions` - Palette, weights, continuum scale, SCNR and star preservation settings.
///
/// # Returns
///
/// - `Result<Rgba32FImage, String>` - Blended narrowband image or validation error.
pub(crate) fn blend_narrowband(
    ha: &Rgba32FImage,
    oiii: Option<&Rgba32FImage>,
    sii: Option<&Rgba32FImage>,
    rgb: Option<&Rgba32FImage>,
    options: &NarrowbandOptions,
) -> Result<Rgba32FImage, String> {
    let (width, height): (u32, u32) = ha.dimensions();
    if width == 0 || height == 0 {
        return Err(String::from(NB_EMPTY_ERROR));
    }
    let ha_w: f32 = options.get_ha_weight();
    let oiii_w: f32 = options.get_oiii_weight();
    let sii_w: f32 = options.get_sii_weight();
    let ha_bad: bool = !ha_w.is_finite() || !(0.0..=5.0).contains(&ha_w);
    let oiii_bad: bool = !oiii_w.is_finite() || !(0.0..=5.0).contains(&oiii_w);
    let sii_bad: bool = !sii_w.is_finite() || !(0.0..=5.0).contains(&sii_w);
    let any_bad: bool = ha_bad || oiii_bad;
    if any_bad || sii_bad {
        return Err(String::from(NB_WEIGHT_ERROR));
    }
    let cont_scale: f32 = options.get_continuum_scale();
    if !cont_scale.is_finite() || !(0.0..=2.0).contains(&cont_scale) {
        return Err(String::from(NB_CONTINUUM_ERROR));
    }
    let scnr_amt: f32 = options.get_scnr_amount();
    if !scnr_amt.is_finite() || !(0.0..=1.0).contains(&scnr_amt) {
        return Err(String::from(NB_SCNR_ERROR));
    }
    for extra in [oiii, sii, rgb].into_iter().flatten() {
        if extra.dimensions() != (width, height) {
            return Err(String::from(NB_DIM_ERROR));
        }
    }
    let palette: NarrowbandPalette = options.get_palette();
    let ha_w_f64: f64 = f64::from(ha_w);
    let oiii_w_f64: f64 = f64::from(oiii_w);
    let sii_w_f64: f64 = f64::from(sii_w);
    let cont_scale_f64: f64 = f64::from(cont_scale);
    let count: usize = width as usize * height as usize;
    let ha_px: &[[f32; 4]] = &ha.as_raw().as_chunks::<4>().0[..count];
    let chunk: usize = (count / 32).clamp(1024, 16_384);
    let mut output: Rgba32FImage = Rgba32FImage::new(width, height);
    let dst_px: &mut [[f32; 4]] = &mut output.as_mut().as_chunks_mut::<4>().0[..count];
    match palette {
        NarrowbandPalette::ShoHubble => {
            let oiii_img: &Rgba32FImage = oiii.ok_or_else(|| String::from(NB_OIII_REQ_ERROR))?;
            let sii_img: &Rgba32FImage = sii.ok_or_else(|| String::from(NB_SII_REQ_ERROR))?;
            let o_px: &[[f32; 4]] = &oiii_img.as_raw().as_chunks::<4>().0[..count];
            let s_px: &[[f32; 4]] = &sii_img.as_raw().as_chunks::<4>().0[..count];
            dst_px.par_chunks_mut(chunk).enumerate().for_each(
                |(ci, dst_blk): (usize, &mut [[f32; 4]])| {
                    let start: usize = ci * chunk;
                    for (i, slot) in dst_blk.iter_mut().enumerate() {
                        let idx: usize = start + i;
                        let alpha: f32 = finite_alpha(ha_px[idx][3]);
                        let r: f32 = saturate_nonneg_f32(channel_luma(s_px[idx]) * sii_w_f64);
                        let g: f32 = saturate_nonneg_f32(channel_luma(ha_px[idx]) * ha_w_f64);
                        let b: f32 = saturate_nonneg_f32(channel_luma(o_px[idx]) * oiii_w_f64);
                        *slot = [r, g, b, alpha];
                    }
                },
            );
        }
        NarrowbandPalette::HooBicolor => {
            let oiii_img: &Rgba32FImage = oiii.ok_or_else(|| String::from(NB_OIII_REQ_ERROR))?;
            let o_px: &[[f32; 4]] = &oiii_img.as_raw().as_chunks::<4>().0[..count];
            dst_px.par_chunks_mut(chunk).enumerate().for_each(
                |(ci, dst_blk): (usize, &mut [[f32; 4]])| {
                    let start: usize = ci * chunk;
                    for (i, slot) in dst_blk.iter_mut().enumerate() {
                        let idx: usize = start + i;
                        let alpha: f32 = finite_alpha(ha_px[idx][3]);
                        let r: f32 = saturate_nonneg_f32(channel_luma(ha_px[idx]) * ha_w_f64);
                        let o: f32 = saturate_nonneg_f32(channel_luma(o_px[idx]) * oiii_w_f64);
                        *slot = [r, o, o, alpha];
                    }
                },
            );
        }
        NarrowbandPalette::Foraxx => {
            let oiii_img: &Rgba32FImage = oiii.ok_or_else(|| String::from(NB_OIII_REQ_ERROR))?;
            let sii_img: &Rgba32FImage = sii.ok_or_else(|| String::from(NB_SII_REQ_ERROR))?;
            let o_px: &[[f32; 4]] = &oiii_img.as_raw().as_chunks::<4>().0[..count];
            let s_px: &[[f32; 4]] = &sii_img.as_raw().as_chunks::<4>().0[..count];
            dst_px.par_chunks_mut(chunk).enumerate().for_each(
                |(ci, dst_blk): (usize, &mut [[f32; 4]])| {
                    let start: usize = ci * chunk;
                    for (i, slot) in dst_blk.iter_mut().enumerate() {
                        let idx: usize = start + i;
                        let alpha: f32 = finite_alpha(ha_px[idx][3]);
                        let h: f64 = channel_luma(ha_px[idx]) * ha_w_f64;
                        let o: f64 = channel_luma(o_px[idx]) * oiii_w_f64;
                        let s: f64 = channel_luma(s_px[idx]) * sii_w_f64;
                        let h_n: f64 = h / (1.0 + h);
                        let o_n: f64 = o / (1.0 + o);
                        let w_r: f64 = if o_n <= 0.0 {
                            0.0
                        } else {
                            o_n.powf((1.0 - o_n).clamp(0.0, 1.0))
                        };
                        let ho: f64 = (h_n * o_n).clamp(0.0, 1.0);
                        let w_g: f64 = if ho <= 0.0 {
                            0.0
                        } else {
                            ho.powf((1.0 - ho).clamp(0.0, 1.0))
                        };
                        let r: f32 = saturate_nonneg_f32(w_r * s + (1.0 - w_r) * h);
                        let g: f32 = saturate_nonneg_f32(w_g * h + (1.0 - w_g) * o);
                        let b: f32 = saturate_nonneg_f32(o);
                        *slot = [r, g, b, alpha];
                    }
                },
            );
        }
        NarrowbandPalette::HaRgbContinuum => {
            let rgb_img: &Rgba32FImage = rgb.ok_or_else(|| String::from(NB_RGB_REQ_ERROR))?;
            let rgb_px: &[[f32; 4]] = &rgb_img.as_raw().as_chunks::<4>().0[..count];
            let ha_sky: f64 = median_plane_luma(ha_px);
            let r_sky: f64 = median_red_channel(rgb_px);
            dst_px.par_chunks_mut(chunk).enumerate().for_each(
                |(ci, dst_blk): (usize, &mut [[f32; 4]])| {
                    let start: usize = ci * chunk;
                    for (i, slot) in dst_blk.iter_mut().enumerate() {
                        let idx: usize = start + i;
                        let p: [f32; 4] = rgb_px[idx];
                        let alpha: f32 = finite_alpha(p[3]);
                        let r0: f64 = f64::from(finite_nonneg(p[0]));
                        let g0: f32 = finite_nonneg(p[1]);
                        let b0: f32 = finite_nonneg(p[2]);
                        let ha_val: f64 = channel_luma(ha_px[idx]);
                        let ha_net: f64 =
                            ((ha_val - ha_sky) - cont_scale_f64 * (r0 - r_sky)).max(0.0);
                        *slot = [saturate_nonneg_f32(r0 + ha_w_f64 * ha_net), g0, b0, alpha];
                    }
                },
            );
        }
    }
    if scnr_amt > 0.0 {
        output = stretch::scnr(
            &output,
            ScnrChannel::Green,
            ScnrMethod::AverageNeutral,
            scnr_amt,
        )?;
    }
    if options.get_preserve_star_color()
        && palette != NarrowbandPalette::HaRgbContinuum
        && let Some(rgb_img) = rgb
        && let Ok((mask, star_count)) = selection::star_mask(rgb_img, 4.0, 2.5, 2.0)
        && star_count > 0
    {
        let rgb_px: &[[f32; 4]] = &rgb_img.as_raw().as_chunks::<4>().0[..count];
        let out_px: &mut [[f32; 4]] = &mut output.as_mut().as_chunks_mut::<4>().0[..count];
        out_px
            .par_chunks_mut(chunk)
            .enumerate()
            .for_each(|(ci, blk): (usize, &mut [[f32; 4]])| {
                let start: usize = ci * chunk;
                for (i, slot) in blk.iter_mut().enumerate() {
                    let idx: usize = start + i;
                    let w_s: f64 = f64::from(mask[idx].clamp(0.0, 1.0));
                    if w_s <= 0.0 {
                        continue;
                    }
                    let inv: f64 = 1.0 - w_s;
                    let sr: f64 = f64::from(finite_nonneg(rgb_px[idx][0]));
                    let sg: f64 = f64::from(finite_nonneg(rgb_px[idx][1]));
                    let sb: f64 = f64::from(finite_nonneg(rgb_px[idx][2]));
                    slot[0] = saturate_nonneg_f32(f64::from(slot[0]) * inv + sr * w_s);
                    slot[1] = saturate_nonneg_f32(f64::from(slot[1]) * inv + sg * w_s);
                    slot[2] = saturate_nonneg_f32(f64::from(slot[2]) * inv + sb * w_s);
                }
            });
    }
    Ok(output)
}

/// Sanitizes a scalar channel to a finite non-negative value.
///
/// # Arguments
///
/// - `f32` - Input scalar channel value.
///
/// # Returns
///
/// - `f32` - Finite value clamped at zero.
fn finite_nonneg(v: f32) -> f32 {
    if v.is_finite() { v.max(0.0) } else { 0.0 }
}

/// Sanitizes an alpha channel to a finite `[0, 1]` coverage value.
///
/// # Arguments
///
/// - `f32` - Input alpha value.
///
/// # Returns
///
/// - `f32` - Finite coverage in `0.0..=1.0`.
fn finite_alpha(a: f32) -> f32 {
    if a.is_finite() {
        a.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// Clamps a non-negative `f64` intensity into finite `[0.0, f32::MAX]` range.
///
/// # Arguments
///
/// - `f64` - Computed scalar channel intensity.
///
/// # Returns
///
/// - `f32` - Finite non-negative intensity saturated at `f32::MAX`.
fn saturate_nonneg_f32(v: f64) -> f32 {
    if v.is_finite() {
        v.clamp(0.0, f64::from(f32::MAX)) as f32
    } else if v.is_sign_positive() && v.is_infinite() {
        f32::MAX
    } else {
        0.0
    }
}

/// Extracts sanitized Rec.709 linear luminance from an RGBA narrowband pixel.
///
/// # Arguments
///
/// - `[f32; 4]` - Input linear RGBA pixel.
///
/// # Returns
///
/// - `f64` - Non-negative finite luminance in double precision.
fn channel_luma(p: [f32; 4]) -> f64 {
    let r: f64 = f64::from(finite_nonneg(p[0]));
    let g: f64 = f64::from(finite_nonneg(p[1]));
    let b: f64 = f64::from(finite_nonneg(p[2]));
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

/// Estimates stratified sky luminance median on a narrowband plane.
///
/// # Arguments
///
/// - `&[[f32; 4]]` - Pixel slice.
///
/// # Returns
///
/// - `f64` - Median luminance across visible pixels.
fn median_plane_luma(pixels: &[[f32; 4]]) -> f64 {
    let step: usize = (pixels.len() / NB_SKY_SAMPLES).max(1);
    let mut vals: Vec<f64> = Vec::with_capacity((pixels.len() / step) + 1);
    let mut idx: usize = 0;
    while idx < pixels.len() {
        let p: [f32; 4] = pixels[idx];
        if finite_alpha(p[3]) > 0.0 {
            vals.push(channel_luma(p));
        }
        idx += step;
    }
    if vals.is_empty() {
        0.0
    } else {
        combine::median(&mut vals)
    }
}

/// Estimates stratified sky Red-channel median on an RGB plane.
///
/// # Arguments
///
/// - `&[[f32; 4]]` - Pixel slice.
///
/// # Returns
///
/// - `f64` - Median Red intensity across visible pixels.
fn median_red_channel(pixels: &[[f32; 4]]) -> f64 {
    let step: usize = (pixels.len() / NB_SKY_SAMPLES).max(1);
    let mut vals: Vec<f64> = Vec::with_capacity((pixels.len() / step) + 1);
    let mut idx: usize = 0;
    while idx < pixels.len() {
        let p: [f32; 4] = pixels[idx];
        if finite_alpha(p[3]) > 0.0 {
            vals.push(f64::from(finite_nonneg(p[0])));
        }
        idx += step;
    }
    if vals.is_empty() {
        0.0
    } else {
        combine::median(&mut vals)
    }
}
