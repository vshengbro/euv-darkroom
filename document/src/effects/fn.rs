use super::*;

/// Evaluate one non-destructive layer adjustment on a linear RGB triplet.
///
/// # Arguments
///
/// - `LayerAdjustment` - Adjustment descriptor.
/// - `[f32; 3]` - Input linear RGB from the underlying composite.
///
/// # Returns
///
/// - `[f32; 3]` - Adjusted linear RGB triplet.
pub(crate) fn apply_adjustment_rgb(adjustment: LayerAdjustment, rgb: [f32; 3]) -> [f32; 3] {
    match adjustment {
        LayerAdjustment::Exposure {
            exposure,
            offset,
            gamma,
        } => {
            let gain: f32 = 2.0_f32.powf(exposure);
            let inv_gamma: f32 = 1.0 / gamma.max(0.1);
            let mut out: [f32; 3] = [0.0; 3];
            for c in 0..3 {
                let v: f32 = rgb[c] * gain + offset;
                out[c] = if v >= 0.0 { v.powf(inv_gamma) } else { v };
            }
            out
        }
        LayerAdjustment::BrightnessContrast {
            brightness,
            contrast,
        } => {
            let slope: f32 = 2.0_f32.powf(contrast * 1.5);
            let shift: f32 = brightness * 0.5;
            let mut out: [f32; 3] = [0.0; 3];
            for c in 0..3 {
                out[c] = ((rgb[c] + shift) - 0.18) * slope + 0.18;
            }
            out
        }
        LayerAdjustment::Levels {
            black,
            gamma,
            white,
            out_black,
            out_white,
        } => {
            let span: f32 = (white - black).max(1.0e-5);
            let inv_gamma: f32 = 1.0 / gamma.max(0.1);
            let out_span: f32 = out_white - out_black;
            let mut out: [f32; 3] = [0.0; 3];
            for c in 0..3 {
                let s: f32 = ColorMath::linear_to_srgb(rgb[c]);
                let norm: f32 = ((s - black) / span).clamp(0.0, 1.0).powf(inv_gamma);
                out[c] = ColorMath::srgb_to_linear((out_black + norm * out_span).clamp(0.0, 1.0));
            }
            out
        }
        LayerAdjustment::Hsl {
            hue,
            saturation,
            lightness,
        } => {
            let srgb: [f32; 3] = [
                ColorMath::linear_to_srgb(rgb[0]),
                ColorMath::linear_to_srgb(rgb[1]),
                ColorMath::linear_to_srgb(rgb[2]),
            ];
            let mut hsl: [f32; 3] = ColorMath::rgb_to_hsl(srgb);
            hsl[0] = (hsl[0] + hue).rem_euclid(360.0);
            hsl[1] = if saturation >= 0.0 {
                hsl[1] + (1.0 - hsl[1]) * saturation
            } else {
                hsl[1] * (1.0 + saturation)
            }
            .clamp(0.0, 1.0);
            hsl[2] = if lightness >= 0.0 {
                hsl[2] + (1.0 - hsl[2]) * lightness
            } else {
                hsl[2] * (1.0 + lightness)
            }
            .clamp(0.0, 1.0);
            let adj_srgb: [f32; 3] = ColorMath::hsl_to_rgb(hsl);
            [
                ColorMath::srgb_to_linear(adj_srgb[0]),
                ColorMath::srgb_to_linear(adj_srgb[1]),
                ColorMath::srgb_to_linear(adj_srgb[2]),
            ]
        }
        LayerAdjustment::ColorBalance {
            shadows,
            midtones,
            highlights,
        } => {
            let luma: f32 = ColorMath::linear_to_srgb(ColorMath::luminance(rgb));
            let w_sh: f32 = (1.0 - luma).powi(2);
            let w_hi: f32 = luma * luma;
            let w_mid: f32 = 4.0 * luma * (1.0 - luma);
            let mut out: [f32; 3] = [0.0; 3];
            for c in 0..3 {
                let shift: f32 = shadows[c] * w_sh + midtones[c] * w_mid + highlights[c] * w_hi;
                out[c] = rgb[c] * 2.0_f32.powf(shift * 0.75);
            }
            out
        }
        LayerAdjustment::BlackAndWhite { weights } => {
            let srgb: [f32; 3] = [
                ColorMath::linear_to_srgb(rgb[0]),
                ColorMath::linear_to_srgb(rgb[1]),
                ColorMath::linear_to_srgb(rgb[2]),
            ];
            let [h, s, _]: [f32; 3] = ColorMath::rgb_to_hsl(srgb);
            let base: f32 = ColorMath::luminance(rgb);
            let sector: f32 = (h / 60.0).rem_euclid(6.0);
            let idx0: usize = (sector.floor() as usize) % 6;
            let idx1: usize = (idx0 + 1) % 6;
            let frac: f32 = sector.fract();
            let hue_weight: f32 = weights[idx0] * (1.0 - frac) + weights[idx1] * frac;
            let gain: f32 = 1.0 + s * (hue_weight - 0.5);
            let gray: f32 = (base * gain).max(0.0);
            [gray, gray, gray]
        }
        LayerAdjustment::GradientMap { low, mid, high } => {
            let t: f32 = ColorMath::linear_to_srgb(ColorMath::luminance(rgb)).clamp(0.0, 1.0);
            let mut out: [f32; 3] = [0.0; 3];
            for c in 0..3 {
                out[c] = if t <= 0.5 {
                    let u: f32 = t * 2.0;
                    low[c] + (mid[c] - low[c]) * u
                } else {
                    let u: f32 = (t - 0.5) * 2.0;
                    mid[c] + (high[c] - mid[c]) * u
                };
            }
            out
        }
        LayerAdjustment::Invert => [1.0 - rgb[0], 1.0 - rgb[1], 1.0 - rgb[2]],
        LayerAdjustment::Threshold { level } => {
            let s: f32 = ColorMath::linear_to_srgb(ColorMath::luminance(rgb));
            if s >= level {
                [1.0, 1.0, 1.0]
            } else {
                [0.0, 0.0, 0.0]
            }
        }
        LayerAdjustment::Posterize { levels } => {
            let steps: f32 = f32::from(levels.max(2) - 1);
            let mut out: [f32; 3] = [0.0; 3];
            for c in 0..3 {
                let s: f32 = ColorMath::linear_to_srgb(rgb[c]);
                let q: f32 = (s * steps).round() / steps;
                out[c] = ColorMath::srgb_to_linear(q);
            }
            out
        }
        LayerAdjustment::Vibrance {
            vibrance,
            saturation,
        } => {
            let luma: f32 = ColorMath::luminance(rgb);
            let max_c: f32 = rgb[0].max(rgb[1]).max(rgb[2]);
            let min_c: f32 = rgb[0].min(rgb[1]).min(rgb[2]);
            let sat: f32 = if max_c > 1.0e-5 {
                ((max_c - min_c) / max_c).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let factor: f32 = (1.0 + saturation + vibrance * (1.0 - sat)).max(0.0);
            [
                luma + (rgb[0] - luma) * factor,
                luma + (rgb[1] - luma) * factor,
                luma + (rgb[2] - luma) * factor,
            ]
        }
    }
}

/// Blur an alpha plane separably using a Gaussian kernel for drop shadows and glows.
///
/// # Arguments
///
/// - `&[f32]` - Row-major alpha plane.
/// - `(u32, u32)` - Plane `(width, height)`.
/// - `u32` - Blur radius in pixels.
///
/// # Returns
///
/// - `Vec<f32>` - Blurred alpha plane.
pub(crate) fn blur_alpha_plane(alpha: &[f32], dims: (u32, u32), radius: u32) -> Vec<f32> {
    if radius == 0 {
        return alpha.to_vec();
    }
    let sigma: f32 = (radius as f32 * 0.5).max(0.5);
    let extent: i32 = (sigma * 2.5).ceil().min(radius as f32) as i32;
    let mut weights: Vec<f32> = Vec::with_capacity(extent as usize * 2 + 1);
    for offset in -extent..=extent {
        let x: f32 = offset as f32;
        weights.push((-0.5 * x * x / (sigma * sigma)).exp());
    }
    let mut mid: Vec<f32> = vec![0.0; alpha.len()];
    let mut out: Vec<f32> = vec![0.0; alpha.len()];
    blur_pass(alpha, &mut mid, dims, &weights, extent, false);
    blur_pass(&mid, &mut out, dims, &weights, extent, true);
    out
}

/// Render a layer's non-destructive style stack onto the output canvas behind the layer.
///
/// # Arguments
///
/// - `&mut [f32]` - Destination straight-alpha RGBA canvas slice.
/// - `&[f32]` - Effective alpha silhouette of the styled layer.
/// - `(u32, u32)` - Canvas `(width, height)`.
/// - `LayerStyle` - Style configuration to render.
pub(crate) fn render_layer_style(
    canvas: &mut [f32],
    alpha: &[f32],
    dims: (u32, u32),
    style: LayerStyle,
) {
    let width: usize = dims.0 as usize;
    let height: usize = dims.1 as usize;
    if let Some(shadow) = style.get_drop_shadow() {
        let blurred: Vec<f32> = blur_alpha_plane(alpha, dims, shadow.get_blur_radius());
        let color: [f32; 4] = shadow.get_color();
        let ox: i32 = shadow.get_offset_x();
        let oy: i32 = shadow.get_offset_y();
        canvas.par_chunks_exact_mut(width * 4).enumerate().for_each(
            |(y, row): (usize, &mut [f32])| {
                let sy: i32 = y as i32 - oy;
                if sy < 0 || sy >= height as i32 {
                    return;
                }
                let src_row: usize = sy as usize * width;
                for x in 0..width {
                    let sx: i32 = x as i32 - ox;
                    if sx < 0 || sx >= width as i32 {
                        continue;
                    }
                    let cov: f32 = blurred[src_row + sx as usize] * color[3];
                    if cov > 0.0 {
                        let px: &mut [f32] = &mut row[x * 4..x * 4 + 4];
                        let dst: [f32; 4] = [px[0], px[1], px[2], px[3]];
                        let out: [f32; 4] = BlendMode::Normal.composite_pixel(
                            dst,
                            [color[0], color[1], color[2], cov],
                            x as u32,
                            y as u32,
                        );
                        px.copy_from_slice(&out);
                    }
                }
            },
        );
    }
    if let Some(glow) = style.get_outer_glow() {
        let blurred: Vec<f32> = blur_alpha_plane(alpha, dims, glow.get_blur_radius());
        let color: [f32; 4] = glow.get_color();
        let spread: f32 = glow.get_spread();
        canvas
            .par_chunks_exact_mut(4)
            .enumerate()
            .for_each(|(i, px): (usize, &mut [f32])| {
                let outer: f32 = (blurred[i] * spread * (1.0 - alpha[i])).clamp(0.0, 1.0);
                let cov: f32 = outer * color[3];
                if cov > 0.0 {
                    let dst: [f32; 4] = [px[0], px[1], px[2], px[3]];
                    let out: [f32; 4] = BlendMode::Screen.composite_pixel(
                        dst,
                        [color[0], color[1], color[2], cov],
                        (i % width) as u32,
                        (i / width) as u32,
                    );
                    px.copy_from_slice(&out);
                }
            });
    }
    if let Some(stroke) = style.get_stroke() {
        let radius: u32 = stroke.get_width().clamp(1, MAX_STYLE_STROKE);
        if let Some(dilated) = dilate_alpha_radius(alpha, dims, radius) {
            let color: [f32; 4] = stroke.get_color();
            canvas
                .par_chunks_exact_mut(4)
                .enumerate()
                .for_each(|(i, px): (usize, &mut [f32])| {
                    let ring: f32 = (dilated[i] - alpha[i]).clamp(0.0, 1.0);
                    let cov: f32 = ring * color[3];
                    if cov > 0.0 {
                        let dst: [f32; 4] = [px[0], px[1], px[2], px[3]];
                        let out: [f32; 4] = BlendMode::Normal.composite_pixel(
                            dst,
                            [color[0], color[1], color[2], cov],
                            (i % width) as u32,
                            (i / width) as u32,
                        );
                        px.copy_from_slice(&out);
                    }
                });
        }
    }
}

/// Dilate an alpha plane by any stroke radius in `1..=64` via chained circular expansions.
///
/// # Arguments
///
/// - `&[f32]` - Input alpha plane.
/// - `(u32, u32)` - Image `(width, height)`.
/// - `u32` - Total dilation radius in pixels.
///
/// # Returns
///
/// - `Option<Vec<f32>>` - Dilated alpha plane when expansion succeeds.
fn dilate_alpha_radius(alpha: &[f32], dims: (u32, u32), radius: u32) -> Option<Vec<f32>> {
    let mut remaining: u32 = radius.clamp(1, MAX_STYLE_STROKE);
    let mut current: Vec<f32> = alpha.to_vec();
    while remaining > 0 {
        let step: u32 = remaining.min(32);
        current = morphology_selection(
            Some(&current),
            dims.0,
            dims.1,
            step,
            SelectionMorphology::Expand,
        )
        .ok()?;
        remaining -= step;
    }
    Some(current)
}
