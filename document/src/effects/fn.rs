use super::*;

/// Validate one five-parameter Levels tuple `[black, gamma, white, out_black, out_white]`.
///
/// # Arguments
///
/// - `[f32; 5]` - Levels parameter tuple.
///
/// # Returns
///
/// - `bool` - `true` when all parameters are finite and in range.
pub(crate) fn validate_levels_params(params: [f32; 5]) -> bool {
    let [black, gamma, white, out_black, out_white]: [f32; 5] = params;
    black.is_finite()
        && white.is_finite()
        && gamma.is_finite()
        && out_black.is_finite()
        && out_white.is_finite()
        && (0.0..1.0).contains(&black)
        && (black..=1.0).contains(&white)
        && white > black
        && (0.1..=10.0).contains(&gamma)
        && (0.0..=1.0).contains(&out_black)
        && (0.0..=1.0).contains(&out_white)
}

/// Validate a curve knot list (either empty for identity or `>= 2` strictly increasing x knots in `0..=1`).
///
/// # Arguments
///
/// - `&[(f32, f32)]` - Candidate `(x, y)` control knots.
///
/// # Returns
///
/// - `bool` - `true` when valid.
pub(crate) fn validate_curve_knots(knots: &[(f32, f32)]) -> bool {
    if knots.is_empty() {
        return true;
    }
    if knots.len() < 2 || knots.len() > 256 {
        return false;
    }
    let mut prev_x: f32 = -1.0;
    for &(x, y) in knots {
        if !x.is_finite()
            || !y.is_finite()
            || !(0.0..=1.0).contains(&x)
            || !(0.0..=1.0).contains(&y)
            || x <= prev_x
        {
            return false;
        }
        prev_x = x;
    }
    true
}

/// Validate gradient geometry endpoints and stop list.
///
/// # Arguments
///
/// - `(f32, f32)` - Start coordinates.
/// - `(f32, f32)` - End coordinates.
/// - `&[(f32, [f32; 4])]` - Gradient color stops.
///
/// # Returns
///
/// - `bool` - `true` when valid.
pub(crate) fn validate_gradient_spec(
    start: (f32, f32),
    end: (f32, f32),
    stops: &[(f32, [f32; 4])],
) -> bool {
    let dx: f32 = end.0 - start.0;
    let dy: f32 = end.1 - start.1;
    let len_sq: f32 = dx * dx + dy * dy;
    if !start.0.is_finite()
        || !start.1.is_finite()
        || !end.0.is_finite()
        || !end.1.is_finite()
        || !len_sq.is_finite()
        || len_sq <= 1.0e-8
        || stops.len() < 2
    {
        return false;
    }
    stops.iter().all(|(pos, color): &(f32, [f32; 4])| {
        pos.is_finite() && (0.0..=1.0).contains(pos) && validate_color(*color).is_ok()
    })
}

/// Validate tiled pattern dimensions, pixel storage, scale, and offset.
///
/// # Arguments
///
/// - `u32` - Tile width.
/// - `u32` - Tile height.
/// - `&[[f32; 4]]` - Tile pixels.
/// - `f32` - Tile scale factor.
/// - `(f32, f32)` - Tile origin offset.
///
/// # Returns
///
/// - `bool` - `true` when valid.
pub(crate) fn validate_pattern_spec(
    width: u32,
    height: u32,
    pixels: &[[f32; 4]],
    scale: f32,
    offset: (f32, f32),
) -> bool {
    if width == 0
        || height == 0
        || width > MAX_PATTERN_DIM
        || height > MAX_PATTERN_DIM
        || !scale.is_finite()
        || !(0.05..=64.0).contains(&scale)
        || !offset.0.is_finite()
        || !offset.1.is_finite()
    {
        return false;
    }
    let expected: Option<usize> = (width as usize).checked_mul(height as usize);
    expected == Some(pixels.len())
        && pixels
            .iter()
            .all(|px: &[f32; 4]| validate_color(*px).is_ok())
}

/// Parse an Adobe `.cube` 1D or 3D color lookup table from UTF-8 text.
///
/// # Arguments
///
/// - `&str` - Raw `.cube` specification text.
///
/// # Returns
///
/// - `Result<LayerAdjustment, String>` - Validated [`LayerAdjustment::ColorLookup`] or parse error.
pub(crate) fn parse_cube_lut(text: &str) -> Result<LayerAdjustment, String> {
    let mut title: String = String::new();
    let mut size_3d: Option<u32> = None;
    let mut size_1d: Option<u32> = None;
    let mut domain_min: [f32; 3] = [0.0, 0.0, 0.0];
    let mut domain_max: [f32; 3] = [1.0, 1.0, 1.0];
    let mut data: Vec<[f32; 3]> = Vec::new();
    for raw_line in text.lines() {
        let line: &str = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(rest) = line.strip_prefix(CUBE_KEY_TITLE) {
            let cleaned: &str = rest.trim().trim_matches('"');
            title = cleaned.to_owned();
            continue;
        }
        let mut parts: Vec<&str> = line.split_whitespace().collect();
        if parts.is_empty() {
            continue;
        }
        let head: &str = parts[0];
        if head == CUBE_KEY_LUT_3D {
            if parts.len() != 2 || size_3d.is_some() || size_1d.is_some() {
                return Err(ERROR_CUBE_PARSE.to_owned());
            }
            let sz: u32 = parts[1]
                .parse::<u32>()
                .map_err(|_: ParseIntError| ERROR_CUBE_PARSE.to_owned())?;
            if !(2..=MAX_LUT_3D_SIZE).contains(&sz) {
                return Err(ERROR_CUBE_PARSE.to_owned());
            }
            size_3d = Some(sz);
            continue;
        }
        if head == CUBE_KEY_LUT_1D {
            if parts.len() != 2 || size_3d.is_some() || size_1d.is_some() {
                return Err(ERROR_CUBE_PARSE.to_owned());
            }
            let sz: u32 = parts[1]
                .parse::<u32>()
                .map_err(|_: ParseIntError| ERROR_CUBE_PARSE.to_owned())?;
            if !(2..=MAX_LUT_1D_SIZE).contains(&sz) {
                return Err(ERROR_CUBE_PARSE.to_owned());
            }
            size_1d = Some(sz);
            continue;
        }
        if head == CUBE_KEY_DOMAIN_MIN || head == CUBE_KEY_DOMAIN_MAX {
            if parts.len() != 4 {
                return Err(ERROR_CUBE_PARSE.to_owned());
            }
            let mut triplet: [f32; 3] = [0.0; 3];
            for idx in 0..3 {
                triplet[idx] = parts[idx + 1]
                    .parse::<f32>()
                    .map_err(|_: ParseFloatError| ERROR_CUBE_PARSE.to_owned())?;
            }
            if head == CUBE_KEY_DOMAIN_MIN {
                domain_min = triplet;
            } else {
                domain_max = triplet;
            }
            continue;
        }
        if parts.len() != 3 {
            return Err(ERROR_CUBE_PARSE.to_owned());
        }
        let r: f32 = parts
            .remove(0)
            .parse::<f32>()
            .map_err(|_: ParseFloatError| ERROR_CUBE_PARSE.to_owned())?;
        let g: f32 = parts
            .remove(0)
            .parse::<f32>()
            .map_err(|_: ParseFloatError| ERROR_CUBE_PARSE.to_owned())?;
        let b: f32 = parts
            .remove(0)
            .parse::<f32>()
            .map_err(|_: ParseFloatError| ERROR_CUBE_PARSE.to_owned())?;
        if !r.is_finite() || !g.is_finite() || !b.is_finite() {
            return Err(ERROR_CUBE_PARSE.to_owned());
        }
        data.push([r, g, b]);
    }
    let (size, is_3d): (u32, bool) = match (size_3d, size_1d) {
        (Some(sz), None) => (sz, true),
        (None, Some(sz)) => (sz, false),
        _ => return Err(ERROR_CUBE_PARSE.to_owned()),
    };
    let lut: LayerAdjustment = LayerAdjustment::ColorLookup {
        title,
        size,
        is_3d,
        domain_min,
        domain_max,
        data,
    };
    lut.validate()
        .map_err(|_: String| ERROR_CUBE_PARSE.to_owned())?;
    Ok(lut)
}

/// Evaluate one non-destructive layer adjustment on a linear RGB triplet.
///
/// # Arguments
///
/// - `&LayerAdjustment` - Adjustment descriptor.
/// - `[f32; 3]` - Input linear RGB from the underlying composite.
///
/// # Returns
///
/// - `[f32; 3]` - Adjusted linear RGB triplet.
pub(crate) fn apply_adjustment_rgb(adjustment: &LayerAdjustment, rgb: [f32; 3]) -> [f32; 3] {
    match adjustment {
        LayerAdjustment::Exposure {
            exposure,
            offset,
            gamma,
        } => {
            let gain: f32 = 2.0_f32.powf(*exposure);
            let inv_gamma: f32 = 1.0 / gamma.max(0.1);
            let mut out: [f32; 3] = [0.0; 3];
            for c in 0..3 {
                let v: f32 = rgb[c] * gain + *offset;
                out[c] = if v >= 0.0 { v.powf(inv_gamma) } else { v };
            }
            out
        }
        LayerAdjustment::BrightnessContrast {
            brightness,
            contrast,
        } => {
            let slope: f32 = 2.0_f32.powf(*contrast * 1.5);
            let shift: f32 = *brightness * 0.5;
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
            let params: [f32; 5] = [*black, *gamma, *white, *out_black, *out_white];
            [
                apply_levels_channel(rgb[0], params),
                apply_levels_channel(rgb[1], params),
                apply_levels_channel(rgb[2], params),
            ]
        }
        LayerAdjustment::LevelsChannels {
            master,
            red,
            green,
            blue,
        } => {
            let ch: [[f32; 5]; 3] = [*red, *green, *blue];
            let mut out: [f32; 3] = [0.0; 3];
            for c in 0..3 {
                let s: f32 = apply_levels_srgb(ColorMath::linear_to_srgb(rgb[c]), ch[c]);
                out[c] = ColorMath::srgb_to_linear(apply_levels_srgb(s, *master));
            }
            out
        }
        LayerAdjustment::Hsl {
            hue,
            saturation,
            lightness,
        } => apply_hsl_single(rgb, *hue, *saturation, *lightness),
        LayerAdjustment::HslChannels {
            master,
            bands,
            colorize,
        } => apply_hsl_channels(rgb, *master, *bands, *colorize),
        LayerAdjustment::ColorBalance {
            shadows,
            midtones,
            highlights,
        } => apply_color_balance(rgb, *shadows, *midtones, *highlights, false),
        LayerAdjustment::ColorBalanceEx {
            shadows,
            midtones,
            highlights,
            preserve_luminosity,
        } => apply_color_balance(rgb, *shadows, *midtones, *highlights, *preserve_luminosity),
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
        LayerAdjustment::GradientMapStops { stops } => {
            let t: f32 = ColorMath::linear_to_srgb(ColorMath::luminance(rgb)).clamp(0.0, 1.0);
            sample_rgb_stops(stops, t)
        }
        LayerAdjustment::Invert => [1.0 - rgb[0], 1.0 - rgb[1], 1.0 - rgb[2]],
        LayerAdjustment::Threshold { level } => {
            let s: f32 = ColorMath::linear_to_srgb(ColorMath::luminance(rgb));
            if s >= *level {
                [1.0, 1.0, 1.0]
            } else {
                [0.0, 0.0, 0.0]
            }
        }
        LayerAdjustment::Posterize { levels } => {
            let steps: f32 = f32::from((*levels).max(2) - 1);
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
            let factor: f32 = (1.0 + *saturation + *vibrance * (1.0 - sat)).max(0.0);
            [
                luma + (rgb[0] - luma) * factor,
                luma + (rgb[1] - luma) * factor,
                luma + (rgb[2] - luma) * factor,
            ]
        }
        LayerAdjustment::Curves {
            master,
            red,
            green,
            blue,
        } => {
            let channels: [&[(f32, f32)]; 3] = [red, green, blue];
            let mut out: [f32; 3] = [0.0; 3];
            for c in 0..3 {
                let m: f32 = eval_monotone_curve(master, rgb[c]);
                out[c] = eval_monotone_curve(channels[c], m);
            }
            out
        }
        LayerAdjustment::ChannelMixer {
            red,
            green,
            blue,
            monochrome,
        } => {
            let r_out: f32 = rgb[0] * red[0] + rgb[1] * red[1] + rgb[2] * red[2] + red[3];
            if *monochrome {
                [r_out, r_out, r_out]
            } else {
                let g_out: f32 =
                    rgb[0] * green[0] + rgb[1] * green[1] + rgb[2] * green[2] + green[3];
                let b_out: f32 = rgb[0] * blue[0] + rgb[1] * blue[1] + rgb[2] * blue[2] + blue[3];
                [r_out, g_out, b_out]
            }
        }
        LayerAdjustment::SelectiveColor {
            method_absolute,
            adjustments,
        } => apply_selective_color(rgb, *method_absolute, *adjustments),
        LayerAdjustment::PhotoFilter {
            color,
            density,
            preserve_luminosity,
        } => {
            let d: f32 = density.clamp(0.0, 1.0);
            let mut mixed: [f32; 3] = [
                rgb[0] * (1.0 - d) + rgb[0] * color[0] * d,
                rgb[1] * (1.0 - d) + rgb[1] * color[1] * d,
                rgb[2] * (1.0 - d) + rgb[2] * color[2] * d,
            ];
            if *preserve_luminosity {
                let orig_luma: f32 = ColorMath::luminance(rgb);
                let new_luma: f32 = ColorMath::luminance(mixed);
                if orig_luma > 1.0e-6 && new_luma > 1.0e-6 {
                    let scale: f32 = orig_luma / new_luma;
                    for channel in &mut mixed {
                        *channel *= scale;
                    }
                }
            }
            mixed
        }
        LayerAdjustment::ColorLookup {
            title: _,
            size,
            is_3d,
            domain_min,
            domain_max,
            data,
        } => apply_color_lookup(rgb, *size as usize, *is_3d, *domain_min, *domain_max, data),
        LayerAdjustment::SolidColorFill { color } => [color[0], color[1], color[2]],
        LayerAdjustment::GradientFillLayer { stops, .. } => {
            let c: [f32; 4] = sample_rgba_stops(stops, 0.5);
            [c[0], c[1], c[2]]
        }
        LayerAdjustment::PatternFillLayer { pixels, .. } => {
            let c: [f32; 4] = pixels.first().copied().unwrap_or([0.0; 4]);
            [c[0], c[1], c[2]]
        }
    }
}

/// Evaluate a procedural fill layer (`SolidColorFill`, `GradientFillLayer`, `PatternFillLayer`) at canvas pixel `(x, y)`.
///
/// # Arguments
///
/// - `&LayerAdjustment` - Procedural fill layer descriptor.
/// - `u32` - Global canvas pixel column.
/// - `u32` - Global canvas pixel row.
/// - `(u32, u32)` - Full document `(width, height)`.
///
/// # Returns
///
/// - `[f32; 4]` - Straight-alpha linear RGBA pixel generated by the fill layer.
pub(crate) fn sample_fill_layer(
    adjustment: &LayerAdjustment,
    x: u32,
    y: u32,
    doc_dims: (u32, u32),
) -> [f32; 4] {
    match adjustment {
        LayerAdjustment::SolidColorFill { color } => *color,
        LayerAdjustment::GradientFillLayer {
            start,
            end,
            shape,
            stops,
        } => sample_normalized_gradient(*start, *end, *shape, stops, x, y, doc_dims),
        LayerAdjustment::PatternFillLayer {
            width,
            height,
            pixels,
            scale,
            offset,
        } => sample_tiled_pattern(*width, *height, pixels, *scale, *offset, x, y),
        _ => [0.0; 4],
    }
}

/// Apply one display-space levels curve to a linear scalar sample.
///
/// # Arguments
///
/// - `f32` - Linear input sample.
/// - `[f32; 5]` - Levels `[black, gamma, white, out_black, out_white]`.
///
/// # Returns
///
/// - `f32` - Linear output sample.
fn apply_levels_channel(linear: f32, params: [f32; 5]) -> f32 {
    let s: f32 = ColorMath::linear_to_srgb(linear);
    ColorMath::srgb_to_linear(apply_levels_srgb(s, params))
}

/// Apply one levels curve directly in sRGB display space.
///
/// # Arguments
///
/// - `f32` - sRGB input sample.
/// - `[f32; 5]` - Levels `[black, gamma, white, out_black, out_white]`.
///
/// # Returns
///
/// - `f32` - Remapped sRGB sample in `0..=1`.
fn apply_levels_srgb(srgb: f32, params: [f32; 5]) -> f32 {
    let [black, gamma, white, out_black, out_white]: [f32; 5] = params;
    let span: f32 = (white - black).max(1.0e-5);
    let inv_gamma: f32 = 1.0 / gamma.max(0.1);
    let norm: f32 = ((srgb - black) / span).clamp(0.0, 1.0).powf(inv_gamma);
    (out_black + norm * (out_white - out_black)).clamp(0.0, 1.0)
}

/// Apply global HSL rotation/saturation/lightness in sRGB perceptual HSL space.
///
/// # Arguments
///
/// - `[f32; 3]` - Input linear RGB.
/// - `f32` - Hue shift in degrees.
/// - `f32` - Saturation shift in `-1..=1`.
/// - `f32` - Lightness shift in `-1..=1`.
///
/// # Returns
///
/// - `[f32; 3]` - Adjusted linear RGB.
fn apply_hsl_single(rgb: [f32; 3], hue: f32, saturation: f32, lightness: f32) -> [f32; 3] {
    let srgb: [f32; 3] = [
        ColorMath::linear_to_srgb(rgb[0]),
        ColorMath::linear_to_srgb(rgb[1]),
        ColorMath::linear_to_srgb(rgb[2]),
    ];
    let mut hsl: [f32; 3] = ColorMath::rgb_to_hsl(srgb);
    hsl[0] = (hsl[0] + hue).rem_euclid(360.0);
    hsl[1] = shift_unit_hsl(hsl[1], saturation);
    hsl[2] = shift_unit_hsl(hsl[2], lightness);
    let adj_srgb: [f32; 3] = ColorMath::hsl_to_rgb(hsl);
    [
        ColorMath::srgb_to_linear(adj_srgb[0]),
        ColorMath::srgb_to_linear(adj_srgb[1]),
        ColorMath::srgb_to_linear(adj_srgb[2]),
    ]
}

/// Apply Master + 6-hue-band HSL adjustment with optional colorize mode.
///
/// # Arguments
///
/// - `[f32; 3]` - Input linear RGB.
/// - `[f32; 3]` - Master `[hue_deg, saturation, lightness]`.
/// - `[[f32; 3]; 6]` - Per-hue-band `[R, Y, G, C, B, M]` shifts.
/// - `bool` - Whether monochrome colorize mode is active.
///
/// # Returns
///
/// - `[f32; 3]` - Adjusted linear RGB.
fn apply_hsl_channels(
    rgb: [f32; 3],
    master: [f32; 3],
    bands: [[f32; 3]; 6],
    colorize: bool,
) -> [f32; 3] {
    let srgb: [f32; 3] = [
        ColorMath::linear_to_srgb(rgb[0]),
        ColorMath::linear_to_srgb(rgb[1]),
        ColorMath::linear_to_srgb(rgb[2]),
    ];
    let mut hsl: [f32; 3] = ColorMath::rgb_to_hsl(srgb);
    if colorize {
        hsl[0] = master[0].rem_euclid(360.0);
        hsl[1] = master[1].clamp(0.0, 1.0);
        hsl[2] = shift_unit_hsl(hsl[2], master[2]);
    } else {
        let orig_h: f32 = hsl[0];
        let mut dh: f32 = master[0];
        let mut ds: f32 = master[1];
        let mut dl: f32 = master[2];
        for (idx, band) in bands.iter().enumerate() {
            let center: f32 = idx as f32 * 60.0;
            let mut diff: f32 = (orig_h - center).rem_euclid(360.0);
            if diff > 180.0 {
                diff = 360.0 - diff;
            }
            if diff < 60.0 {
                let w: f32 = (1.0 - diff / 60.0).clamp(0.0, 1.0);
                dh += band[0] * w;
                ds += band[1] * w;
                dl += band[2] * w;
            }
        }
        hsl[0] = (hsl[0] + dh).rem_euclid(360.0);
        hsl[1] = shift_unit_hsl(hsl[1], ds.clamp(-1.0, 1.0));
        hsl[2] = shift_unit_hsl(hsl[2], dl.clamp(-1.0, 1.0));
    }
    let adj_srgb: [f32; 3] = ColorMath::hsl_to_rgb(hsl);
    [
        ColorMath::srgb_to_linear(adj_srgb[0]),
        ColorMath::srgb_to_linear(adj_srgb[1]),
        ColorMath::srgb_to_linear(adj_srgb[2]),
    ]
}

/// Shift an HSL saturation or lightness component smoothly toward 0 or 1.
///
/// # Arguments
///
/// - `f32` - Original channel value in `0..=1`.
/// - `f32` - Signed shift in `-1..=1`.
///
/// # Returns
///
/// - `f32` - Shifted value clamped to `0..=1`.
fn shift_unit_hsl(val: f32, delta: f32) -> f32 {
    if delta >= 0.0 {
        val + (1.0 - val) * delta
    } else {
        val * (1.0 + delta)
    }
    .clamp(0.0, 1.0)
}

/// Apply 3-zone Color Balance with optional Rec. 709 luminance preservation.
///
/// # Arguments
///
/// - `[f32; 3]` - Input linear RGB.
/// - `[f32; 3]` - Shadow RGB shift.
/// - `[f32; 3]` - Midtone RGB shift.
/// - `[f32; 3]` - Highlight RGB shift.
/// - `bool` - Preserve Rec. 709 luminance.
///
/// # Returns
///
/// - `[f32; 3]` - Balanced linear RGB.
fn apply_color_balance(
    rgb: [f32; 3],
    shadows: [f32; 3],
    midtones: [f32; 3],
    highlights: [f32; 3],
    preserve_luminosity: bool,
) -> [f32; 3] {
    let orig_luma: f32 = ColorMath::luminance(rgb);
    let luma: f32 = ColorMath::linear_to_srgb(orig_luma);
    let w_sh: f32 = (1.0 - luma).powi(2);
    let w_hi: f32 = luma * luma;
    let w_mid: f32 = 4.0 * luma * (1.0 - luma);
    let mut out: [f32; 3] = [0.0; 3];
    for c in 0..3 {
        let shift: f32 = shadows[c] * w_sh + midtones[c] * w_mid + highlights[c] * w_hi;
        out[c] = rgb[c] * 2.0_f32.powf(shift * 0.75);
    }
    if preserve_luminosity && orig_luma > 1.0e-6 {
        let new_luma: f32 = ColorMath::luminance(out);
        if new_luma > 1.0e-6 {
            let scale: f32 = orig_luma / new_luma;
            for channel in &mut out {
                *channel *= scale;
            }
        }
    }
    out
}

/// Apply Photoshop 9-band Selective Color CMYK ink adjustment in Relative or Absolute mode.
///
/// # Arguments
///
/// - `[f32; 3]` - Input linear RGB.
/// - `bool` - `true` for Absolute mode, `false` for Relative mode.
/// - `[[f32; 4]; 9]` - Nine `[C, M, Y, K]` band shifts.
///
/// # Returns
///
/// - `[f32; 3]` - Adjusted linear RGB.
fn apply_selective_color(
    rgb: [f32; 3],
    method_absolute: bool,
    adjustments: [[f32; 4]; 9],
) -> [f32; 3] {
    let r: f32 = ColorMath::linear_to_srgb(rgb[0]).clamp(0.0, 1.0);
    let g: f32 = ColorMath::linear_to_srgb(rgb[1]).clamp(0.0, 1.0);
    let b: f32 = ColorMath::linear_to_srgb(rgb[2]).clamp(0.0, 1.0);
    let max_c: f32 = r.max(g).max(b);
    let min_c: f32 = r.min(g).min(b);
    let weights: [f32; 9] = [
        (r - g.max(b)).max(0.0),
        (r.min(g) - b).max(0.0),
        (g - r.max(b)).max(0.0),
        (g.min(b) - r).max(0.0),
        (b - r.max(g)).max(0.0),
        (r.min(b) - g).max(0.0),
        ((min_c - 0.5) * 2.0).max(0.0),
        (1.0 - ((max_c - 0.5).abs() + (min_c - 0.5).abs())).clamp(0.0, 1.0),
        ((0.5 - max_c) * 2.0).max(0.0),
    ];
    let mut cmy: [f32; 3] = [1.0 - r, 1.0 - g, 1.0 - b];
    for (band_idx, &w) in weights.iter().enumerate() {
        if w <= 0.0 {
            continue;
        }
        let adj: [f32; 4] = adjustments[band_idx];
        let k_adj: f32 = adj[3];
        for ch in 0..3 {
            let ink: f32 = cmy[ch];
            let c_adj: f32 = adj[ch];
            let delta: f32 = if method_absolute {
                (c_adj + k_adj).clamp(-1.0, 1.0)
            } else {
                ink * (c_adj + k_adj)
            };
            cmy[ch] = (ink + delta * w).clamp(0.0, 1.0);
        }
    }
    [
        ColorMath::srgb_to_linear(1.0 - cmy[0]),
        ColorMath::srgb_to_linear(1.0 - cmy[1]),
        ColorMath::srgb_to_linear(1.0 - cmy[2]),
    ]
}

/// Evaluate an arbitrary knot list with monotone Fritsch-Carlson cubic Hermite interpolation and linear HDR tails.
///
/// # Arguments
///
/// - `&[(f32, f32)]` - Sorted strictly increasing `(x, y)` knots (empty returns identity).
/// - `f32` - Linear input sample.
///
/// # Returns
///
/// - `f32` - Mapped linear output sample.
fn eval_monotone_curve(knots: &[(f32, f32)], x: f32) -> f32 {
    let n: usize = knots.len();
    if n < 2 {
        return x;
    }
    if x <= knots[0].0 {
        return knots[0].1 + (x - knots[0].0);
    }
    if x >= knots[n - 1].0 {
        return knots[n - 1].1 + (x - knots[n - 1].0);
    }
    let mut seg: usize = 0;
    for i in 0..n - 1 {
        if x >= knots[i].0 && x <= knots[i + 1].0 {
            seg = i;
            break;
        }
    }
    let slope_at: fn(&[(f32, f32)], usize) -> f32 = |pts: &[(f32, f32)], idx: usize| -> f32 {
        let len: usize = pts.len();
        if idx == 0 {
            (pts[1].1 - pts[0].1) / (pts[1].0 - pts[0].0).max(1.0e-6)
        } else if idx + 1 == len {
            (pts[len - 1].1 - pts[len - 2].1) / (pts[len - 1].0 - pts[len - 2].0).max(1.0e-6)
        } else {
            let d0: f32 = (pts[idx].1 - pts[idx - 1].1) / (pts[idx].0 - pts[idx - 1].0).max(1.0e-6);
            let d1: f32 = (pts[idx + 1].1 - pts[idx].1) / (pts[idx + 1].0 - pts[idx].0).max(1.0e-6);
            if d0 * d1 <= 0.0 {
                0.0
            } else {
                2.0 * d0 * d1 / (d0 + d1)
            }
        }
    };
    let x0: f32 = knots[seg].0;
    let x1: f32 = knots[seg + 1].0;
    let y0: f32 = knots[seg].1;
    let y1: f32 = knots[seg + 1].1;
    let h: f32 = (x1 - x0).max(1.0e-6);
    let t: f32 = ((x - x0) / h).clamp(0.0, 1.0);
    let m0: f32 = slope_at(knots, seg) * h;
    let m1: f32 = slope_at(knots, seg + 1) * h;
    let t2: f32 = t * t;
    let t3: f32 = t2 * t;
    let val: f32 = (2.0 * t3 - 3.0 * t2 + 1.0) * y0
        + (t3 - 2.0 * t2 + t) * m0
        + (-2.0 * t3 + 3.0 * t2) * y1
        + (t3 - t2) * m1;
    val.clamp(y0.min(y1), y0.max(y1))
}

/// Evaluate a 1D or 3D `.cube` LUT using tetrahedral interpolation in display sRGB space.
///
/// # Arguments
///
/// - `[f32; 3]` - Input linear RGB.
/// - `usize` - LUT lattice edge length `N`.
/// - `bool` - `true` for 3D LUT, `false` for 1D LUT.
/// - `[f32; 3]` - Input domain minimum.
/// - `[f32; 3]` - Input domain maximum.
/// - `&[[f32; 3]]` - LUT table entries.
///
/// # Returns
///
/// - `[f32; 3]` - Output linear RGB.
fn apply_color_lookup(
    rgb: [f32; 3],
    size: usize,
    is_3d: bool,
    domain_min: [f32; 3],
    domain_max: [f32; 3],
    data: &[[f32; 3]],
) -> [f32; 3] {
    if size < 2 {
        return rgb;
    }
    let scale: f32 = (size - 1) as f32;
    let mut coords: [f32; 3] = [0.0; 3];
    for c in 0..3 {
        let s: f32 = ColorMath::linear_to_srgb(rgb[c]);
        let span: f32 = (domain_max[c] - domain_min[c]).max(1.0e-6);
        coords[c] = ((s - domain_min[c]) / span).clamp(0.0, 1.0) * scale;
    }
    let out_srgb: [f32; 3] = if !is_3d {
        let mut res: [f32; 3] = [0.0; 3];
        for c in 0..3 {
            let i0: usize = (coords[c].floor() as usize).min(size - 1);
            let i1: usize = (i0 + 1).min(size - 1);
            let f: f32 = coords[c] - i0 as f32;
            res[c] = data[i0][c] + (data[i1][c] - data[i0][c]) * f;
        }
        res
    } else {
        let r0: usize = (coords[0].floor() as usize).min(size - 1);
        let g0: usize = (coords[1].floor() as usize).min(size - 1);
        let b0: usize = (coords[2].floor() as usize).min(size - 1);
        let r1: usize = (r0 + 1).min(size - 1);
        let g1: usize = (g0 + 1).min(size - 1);
        let b1: usize = (b0 + 1).min(size - 1);
        let fr: f32 = coords[0] - r0 as f32;
        let fg: f32 = coords[1] - g0 as f32;
        let fb: f32 = coords[2] - b0 as f32;
        let at: &dyn Fn(usize, usize, usize) -> [f32; 3] =
            &|r: usize, g: usize, b: usize| -> [f32; 3] { data[(b * size + g) * size + r] };
        let c000: [f32; 3] = at(r0, g0, b0);
        let c111: [f32; 3] = at(r1, g1, b1);
        let mut res: [f32; 3] = [0.0; 3];
        if fr >= fg {
            if fg >= fb {
                let c100: [f32; 3] = at(r1, g0, b0);
                let c110: [f32; 3] = at(r1, g1, b0);
                for c in 0..3 {
                    res[c] = c000[c]
                        + fr * (c100[c] - c000[c])
                        + fg * (c110[c] - c100[c])
                        + fb * (c111[c] - c110[c]);
                }
            } else if fr >= fb {
                let c100: [f32; 3] = at(r1, g0, b0);
                let c101: [f32; 3] = at(r1, g0, b1);
                for c in 0..3 {
                    res[c] = c000[c]
                        + fr * (c100[c] - c000[c])
                        + fb * (c101[c] - c100[c])
                        + fg * (c111[c] - c101[c]);
                }
            } else {
                let c001: [f32; 3] = at(r0, g0, b1);
                let c101: [f32; 3] = at(r1, g0, b1);
                for c in 0..3 {
                    res[c] = c000[c]
                        + fb * (c001[c] - c000[c])
                        + fr * (c101[c] - c001[c])
                        + fg * (c111[c] - c101[c]);
                }
            }
        } else if fb >= fg {
            let c001: [f32; 3] = at(r0, g0, b1);
            let c011: [f32; 3] = at(r0, g1, b1);
            for c in 0..3 {
                res[c] = c000[c]
                    + fb * (c001[c] - c000[c])
                    + fg * (c011[c] - c001[c])
                    + fr * (c111[c] - c011[c]);
            }
        } else if fb >= fr {
            let c010: [f32; 3] = at(r0, g1, b0);
            let c011: [f32; 3] = at(r0, g1, b1);
            for c in 0..3 {
                res[c] = c000[c]
                    + fg * (c010[c] - c000[c])
                    + fb * (c011[c] - c010[c])
                    + fr * (c111[c] - c011[c]);
            }
        } else {
            let c010: [f32; 3] = at(r0, g1, b0);
            let c110: [f32; 3] = at(r1, g1, b0);
            for c in 0..3 {
                res[c] = c000[c]
                    + fg * (c010[c] - c000[c])
                    + fr * (c110[c] - c010[c])
                    + fb * (c111[c] - c110[c]);
            }
        }
        res
    };
    [
        ColorMath::srgb_to_linear(out_srgb[0]),
        ColorMath::srgb_to_linear(out_srgb[1]),
        ColorMath::srgb_to_linear(out_srgb[2]),
    ]
}

/// Evaluate linear interpolation along an arbitrary RGB gradient stop list.
///
/// # Arguments
///
/// - `&[(f32, [f32; 3])]` - Color stops `(position, linear_rgb)`.
/// - `f32` - Normalized sample position in `0..=1`.
///
/// # Returns
///
/// - `[f32; 3]` - Interpolated linear RGB color.
fn sample_rgb_stops(stops: &[(f32, [f32; 3])], t: f32) -> [f32; 3] {
    if stops.is_empty() {
        return [0.0; 3];
    }
    let mut best_lo: (f32, [f32; 3]) = stops[0];
    let mut best_hi: (f32, [f32; 3]) = stops[0];
    let mut min_stop: (f32, [f32; 3]) = stops[0];
    let mut max_stop: (f32, [f32; 3]) = stops[0];
    let mut has_lo: bool = false;
    let mut has_hi: bool = false;
    for &(pos, rgb) in stops {
        if pos < min_stop.0 {
            min_stop = (pos, rgb);
        }
        if pos > max_stop.0 {
            max_stop = (pos, rgb);
        }
        if pos <= t && (!has_lo || pos >= best_lo.0) {
            best_lo = (pos, rgb);
            has_lo = true;
        }
        if pos >= t && (!has_hi || pos <= best_hi.0) {
            best_hi = (pos, rgb);
            has_hi = true;
        }
    }
    if !has_lo {
        return min_stop.1;
    }
    if !has_hi {
        return max_stop.1;
    }
    let span: f32 = best_hi.0 - best_lo.0;
    if span <= 1.0e-6 {
        return best_lo.1;
    }
    let u: f32 = ((t - best_lo.0) / span).clamp(0.0, 1.0);
    [
        best_lo.1[0] + (best_hi.1[0] - best_lo.1[0]) * u,
        best_lo.1[1] + (best_hi.1[1] - best_lo.1[1]) * u,
        best_lo.1[2] + (best_hi.1[2] - best_lo.1[2]) * u,
    ]
}

/// Evaluate linear interpolation along an arbitrary RGBA gradient stop list.
///
/// # Arguments
///
/// - `&[(f32, [f32; 4])]` - Color stops `(position, linear_rgba)`.
/// - `f32` - Normalized sample position in `0..=1`.
///
/// # Returns
///
/// - `[f32; 4]` - Interpolated straight-alpha linear RGBA color.
fn sample_rgba_stops(stops: &[(f32, [f32; 4])], t: f32) -> [f32; 4] {
    if stops.is_empty() {
        return [0.0; 4];
    }
    let mut best_lo: (f32, [f32; 4]) = stops[0];
    let mut best_hi: (f32, [f32; 4]) = stops[0];
    let mut min_stop: (f32, [f32; 4]) = stops[0];
    let mut max_stop: (f32, [f32; 4]) = stops[0];
    let mut has_lo: bool = false;
    let mut has_hi: bool = false;
    for &(pos, rgba) in stops {
        if pos < min_stop.0 {
            min_stop = (pos, rgba);
        }
        if pos > max_stop.0 {
            max_stop = (pos, rgba);
        }
        if pos <= t && (!has_lo || pos >= best_lo.0) {
            best_lo = (pos, rgba);
            has_lo = true;
        }
        if pos >= t && (!has_hi || pos <= best_hi.0) {
            best_hi = (pos, rgba);
            has_hi = true;
        }
    }
    if !has_lo {
        return min_stop.1;
    }
    if !has_hi {
        return max_stop.1;
    }
    let span: f32 = best_hi.0 - best_lo.0;
    if span <= 1.0e-6 {
        return best_lo.1;
    }
    let u: f32 = ((t - best_lo.0) / span).clamp(0.0, 1.0);
    [
        best_lo.1[0] + (best_hi.1[0] - best_lo.1[0]) * u,
        best_lo.1[1] + (best_hi.1[1] - best_lo.1[1]) * u,
        best_lo.1[2] + (best_hi.1[2] - best_lo.1[2]) * u,
        best_lo.1[3] + (best_hi.1[3] - best_lo.1[3]) * u,
    ]
}

/// Evaluate a normalized-coordinate gradient at global pixel `(x, y)` on a canvas of size `doc_dims`.
///
/// # Arguments
///
/// - `(f32, f32)` - Normalized start `(u0, v0)`.
/// - `(f32, f32)` - Normalized end `(u1, v1)`.
/// - `GradientFillShape` - Geometric shape.
/// - `&[(f32, [f32; 4])]` - Gradient stops.
/// - `u32` - Global pixel column.
/// - `u32` - Global pixel row.
/// - `(u32, u32)` - Full document `(width, height)`.
///
/// # Returns
///
/// - `[f32; 4]` - Interpolated linear RGBA pixel.
pub(crate) fn sample_normalized_gradient(
    start: (f32, f32),
    end: (f32, f32),
    shape: GradientFillShape,
    stops: &[(f32, [f32; 4])],
    x: u32,
    y: u32,
    doc_dims: (u32, u32),
) -> [f32; 4] {
    let w: f32 = doc_dims.0.max(1) as f32;
    let h: f32 = doc_dims.1.max(1) as f32;
    let px: f32 = (x as f32 + 0.5) / w;
    let py: f32 = (y as f32 + 0.5) / h;
    let dx: f32 = end.0 - start.0;
    let dy: f32 = end.1 - start.1;
    let len_sq: f32 = (dx * dx + dy * dy).max(1.0e-8);
    let len: f32 = len_sq.sqrt();
    let rx: f32 = px - start.0;
    let ry: f32 = py - start.1;
    let t: f32 = match shape {
        GradientFillShape::Linear => ((rx * dx + ry * dy) / len_sq).clamp(0.0, 1.0),
        GradientFillShape::Radial => ((rx * rx + ry * ry).sqrt() / len).clamp(0.0, 1.0),
        GradientFillShape::Angle => {
            let base: f32 = dy.atan2(dx);
            (ry.atan2(rx) - base).rem_euclid(TAU) / TAU
        }
        GradientFillShape::Reflected => ((rx * dx + ry * dy) / len_sq).abs().clamp(0.0, 1.0),
        GradientFillShape::Diamond => {
            let ux: f32 = (rx * dx + ry * dy).abs() / len_sq;
            let uy: f32 = (-rx * dy + ry * dx).abs() / len_sq;
            (ux + uy).clamp(0.0, 1.0)
        }
    };
    sample_rgba_stops(stops, t)
}

/// Sample a wrap-tiled pattern at global pixel `(x, y)` with scale and origin offset.
///
/// # Arguments
///
/// - `u32` - Tile width.
/// - `u32` - Tile height.
/// - `&[[f32; 4]]` - Tile pixels.
/// - `f32` - Scale factor.
/// - `(f32, f32)` - Origin offset in pixels.
/// - `u32` - Global pixel column.
/// - `u32` - Global pixel row.
///
/// # Returns
///
/// - `[f32; 4]` - Sampled linear RGBA pixel.
pub(crate) fn sample_tiled_pattern(
    width: u32,
    height: u32,
    pixels: &[[f32; 4]],
    scale: f32,
    offset: (f32, f32),
    x: u32,
    y: u32,
) -> [f32; 4] {
    if width == 0 || height == 0 || pixels.is_empty() {
        return [0.0; 4];
    }
    let sx: f32 = ((x as f32 - offset.0) / scale).rem_euclid(width as f32);
    let sy: f32 = ((y as f32 - offset.1) / scale).rem_euclid(height as f32);
    let x0: usize = (sx.floor() as usize) % width as usize;
    let y0: usize = (sy.floor() as usize) % height as usize;
    let fx: f32 = sx - sx.floor();
    let fy: f32 = sy - sy.floor();
    if fx <= 1.0e-5 && fy <= 1.0e-5 {
        return pixels[y0 * width as usize + x0];
    }
    let x1: usize = (x0 + 1) % width as usize;
    let y1: usize = (y0 + 1) % height as usize;
    let p00: [f32; 4] = pixels[y0 * width as usize + x0];
    let p10: [f32; 4] = pixels[y0 * width as usize + x1];
    let p01: [f32; 4] = pixels[y1 * width as usize + x0];
    let p11: [f32; 4] = pixels[y1 * width as usize + x1];
    let w00: f32 = (1.0 - fx) * (1.0 - fy);
    let w10: f32 = fx * (1.0 - fy);
    let w01: f32 = (1.0 - fx) * fy;
    let w11: f32 = fx * fy;
    [
        p00[0] * w00 + p10[0] * w10 + p01[0] * w01 + p11[0] * w11,
        p00[1] * w00 + p10[1] * w10 + p01[1] * w01 + p11[1] * w11,
        p00[2] * w00 + p10[2] * w10 + p01[2] * w01 + p11[2] * w11,
        p00[3] * w00 + p10[3] * w10 + p01[3] * w01 + p11[3] * w11,
    ]
}

/// Compute 3 box filter half-radii matching Gaussian variance `sigma^2` (Peter Kovesi exact formula).
///
/// # Arguments
///
/// - `f32` - Target Gaussian standard deviation `sigma`.
///
/// # Returns
///
/// - `[usize; 3]` - Three 1D box filter half-radii.
fn box_radii_for_sigma(sigma: f32) -> [usize; 3] {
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
    let r0: usize = ((if 0 < m { wl } else { wu }) - 1) / 2;
    let r1: usize = ((if 1 < m { wl } else { wu }) - 1) / 2;
    let r2: usize = ((if 2 < m { wl } else { wu }) - 1) / 2;
    [r0.max(1), r1, r2]
}

/// Execute an exact separable small-radius 1D Gaussian blur pass across parallel rows.
///
/// # Arguments
///
/// - `&[f32]` - Source row-major scalar plane.
/// - `&mut [f32]` - Destination row-major scalar plane.
/// - `usize` - Row width.
/// - `usize` - Row count.
/// - `&[f32]` - Normalized symmetric kernel weights of length `extent * 2 + 1`.
/// - `usize` - Kernel half-width in pixels.
fn gauss_blur_rows_small(
    src: &[f32],
    dst: &mut [f32],
    w: usize,
    h: usize,
    weights: &[f32],
    extent: usize,
) {
    if extent == 0 || w <= 1 || h == 0 {
        dst.copy_from_slice(src);
        return;
    }
    let ext_i: isize = extent as isize;
    let max_x: isize = (w - 1) as isize;
    dst.par_chunks_exact_mut(w)
        .enumerate()
        .for_each(|(y, out_row): (usize, &mut [f32])| {
            let srow: &[f32] = &src[y * w..(y + 1) * w];
            for (x, slot) in out_row.iter_mut().enumerate() {
                let xi: isize = x as isize;
                let mut acc: f32 = 0.0;
                for (ki, &weight) in weights.iter().enumerate() {
                    let sx: usize = (xi + ki as isize - ext_i).clamp(0, max_x) as usize;
                    acc += srow[sx] * weight;
                }
                *slot = acc;
            }
        });
}

/// Execute one strictly O(1)-per-pixel horizontal sliding-window box blur pass across parallel rows.
///
/// # Arguments
///
/// - `&[f32]` - Source row-major scalar plane.
/// - `&mut [f32]` - Destination row-major scalar plane.
/// - `usize` - Row width.
/// - `usize` - Row count.
/// - `usize` - Box half-radius in pixels.
pub(crate) fn box_blur_rows_o1(src: &[f32], dst: &mut [f32], w: usize, h: usize, radius: usize) {
    if radius == 0 || w <= 1 || h == 0 {
        dst.copy_from_slice(src);
        return;
    }
    let inv_win: f64 = 1.0 / (radius * 2 + 1) as f64;
    let r: isize = radius as isize;
    let w_i: isize = w as isize;
    dst.par_chunks_exact_mut(w)
        .enumerate()
        .for_each(|(y, out_row): (usize, &mut [f32])| {
            let srow: &[f32] = &src[y * w..(y + 1) * w];
            let mut acc: f64 = f64::from(srow[0]) * (radius + 1) as f64;
            for dx in 1..=radius {
                acc += f64::from(srow[dx.min(w - 1)]);
            }
            for (x, slot) in out_row.iter_mut().enumerate() {
                let avg: f64 = acc * inv_win;
                *slot = if avg.is_nan() {
                    0.0
                } else {
                    avg.clamp(-f64::from(f32::MAX), f64::from(f32::MAX)) as f32
                };
                let leave: usize = (x as isize - r).clamp(0, w_i - 1) as usize;
                let enter: usize = (x as isize + r + 1).clamp(0, w_i - 1) as usize;
                acc += f64::from(srow[enter]) - f64::from(srow[leave]);
            }
        });
}

/// Transpose a row-major `w x h` scalar plane into `h x w` using L1-cache-blocked parallel tiles.
///
/// # Arguments
///
/// - `&[f32]` - Input plane (`w * h`).
/// - `usize` - Input width.
/// - `usize` - Input height.
///
/// # Returns
///
/// - `Vec<f32>` - Transposed plane (`h * w`).
pub(crate) fn transpose_plane(src: &[f32], w: usize, h: usize) -> Vec<f32> {
    let mut dst: Vec<f32> = vec![0.0; w * h];
    if w == 0 || h == 0 {
        return dst;
    }
    let tile: usize = BLUR_V_STRIP;
    dst.par_chunks_mut(tile * h)
        .enumerate()
        .for_each(|(bx, chunk): (usize, &mut [f32])| {
            let x0: usize = bx * tile;
            let cols: usize = chunk.len() / h;
            let mut y0: usize = 0;
            while y0 < h {
                let y1: usize = (y0 + tile).min(h);
                for y in y0..y1 {
                    let srow: &[f32] = &src[y * w + x0..y * w + x0 + cols];
                    for (dx, &val) in srow.iter().enumerate() {
                        chunk[dx * h + y] = val;
                    }
                }
                y0 = y1;
            }
        });
    dst
}

/// Separable O(1)-per-pixel 3-pass sliding-window box blur approximating a Gaussian kernel.
///
/// Runs all 3 horizontal passes sequentially in row-major order, performs one parallel cache-blocked
/// transpose, runs all 3 vertical passes as cache-contiguous horizontal passes, and transposes back.
///
/// # Arguments
///
/// - `&[f32]` - Input row-major scalar plane.
/// - `(u32, u32)` - Plane `(width, height)`.
/// - `f32` - Blur radius in pixels (`>= 0`).
///
/// # Returns
///
/// - `Vec<f32>` - Smoothly blurred scalar plane in `0..=1`.
pub(crate) fn fast_blur_plane(src: &[f32], dims: (u32, u32), radius: f32) -> Vec<f32> {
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
            let w_val: f32 = (x * x * inv_2sig2).exp();
            weights.push(w_val);
            sum += w_val;
        }
        let inv_sum: f32 = if sum > 0.0 { 1.0 / sum } else { 1.0 };
        for slot in &mut weights {
            *slot *= inv_sum;
        }
        let mut horiz: Vec<f32> = vec![0.0; w * h];
        gauss_blur_rows_small(src, &mut horiz, w, h, &weights, extent);
        let trans_in: Vec<f32> = transpose_plane(&horiz, w, h);
        let mut trans_out: Vec<f32> = vec![0.0; w * h];
        gauss_blur_rows_small(&trans_in, &mut trans_out, h, w, &weights, extent);
        let mut out: Vec<f32> = transpose_plane(&trans_out, h, w);
        out.par_iter_mut().for_each(|dst: &mut f32| {
            *dst = dst.clamp(0.0, 1.0);
        });
        return out;
    }
    let radii: [usize; 3] = box_radii_for_sigma(sigma);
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
    let mut out: Vec<f32> = transpose_plane(&trans_a, h, w);
    out.par_iter_mut().for_each(|dst: &mut f32| {
        *dst = dst.clamp(0.0, 1.0);
    });
    out
}

/// Blur an alpha plane in O(1) time per pixel using 3-pass separable sliding-window box blur.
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
    fast_blur_plane(alpha, dims, radius as f32)
}

/// Precomputes all blur and morphology halo planes required by an active [`LayerStyle`].
///
/// # Arguments
///
/// - `&[f32]` - Effective silhouette alpha plane over `dims`.
/// - `(u32, u32)` - Halo plane `(width, height)`.
/// - `&LayerStyle` - Active layer style parameters.
///
/// # Returns
///
/// - `CachedStyleHalos` - Precomputed scalar halo planes with tracked byte footprint.
pub(crate) fn compute_layer_style_halos(
    alpha: &[f32],
    dims: (u32, u32),
    style: &LayerStyle,
) -> CachedStyleHalos {
    let eff_alpha: Arc<[f32]> = Arc::from(alpha);
    let mut bytes: usize = eff_alpha.len() * 4;
    let binary_level: Option<f32> = binary_alpha_level(alpha);
    let drop_shadow: Option<Arc<[f32]>> = style.get_drop_shadow().map(|shadow: DropShadowStyle| {
        let plane: Arc<[f32]> = Arc::from(blur_alpha_plane(alpha, dims, shadow.get_blur_radius()));
        bytes = bytes.saturating_add(plane.len() * 4);
        plane
    });
    let outer_glow: Option<Arc<[f32]>> = style.get_outer_glow().map(|glow: GlowStyle| {
        let r: u32 = glow.get_blur_radius();
        let raw: Vec<f32> = if let Some(level) = binary_level
            && r > 0
        {
            edt_outer_glow_plane(alpha, dims, r, level)
        } else {
            blur_alpha_plane(alpha, dims, r)
        };
        let plane: Arc<[f32]> = Arc::from(raw);
        bytes = bytes.saturating_add(plane.len() * 4);
        plane
    });
    let stroke_outside_dilated: Option<Arc<[f32]>> = style
        .get_stroke()
        .filter(|stroke: &StrokeStyle| stroke.get_position() == StrokePosition::Outside)
        .and_then(|stroke: StrokeStyle| {
            let radius: u32 = stroke.get_width().clamp(1, MAX_STYLE_STROKE);
            dilate_alpha_radius(alpha, dims, radius).map(|v: Vec<f32>| {
                let plane: Arc<[f32]> = Arc::from(v);
                bytes = bytes.saturating_add(plane.len() * 4);
                plane
            })
        });
    let stroke_interior_ring: Option<Arc<[f32]>> = style
        .get_stroke()
        .filter(|stroke: &StrokeStyle| stroke.get_position() != StrokePosition::Outside)
        .map(|stroke: StrokeStyle| {
            let w_px: u32 = stroke.get_width().clamp(1, MAX_STYLE_STROKE);
            let ring: Vec<f32> = match stroke.get_position() {
                StrokePosition::Inside => {
                    let eroded: Vec<f32> = erode_alpha_radius(alpha, dims, w_px);
                    alpha
                        .par_iter()
                        .zip(eroded.par_iter())
                        .map(|(&a, &e): (&f32, &f32)| (a - e).clamp(0.0, 1.0))
                        .collect()
                }
                StrokePosition::Center => {
                    let half_out: u32 = w_px.div_ceil(2);
                    let half_in: u32 = w_px / 2;
                    let outer: Vec<f32> = dilate_alpha_radius(alpha, dims, half_out)
                        .unwrap_or_else(|| alpha.to_vec());
                    let inner: Vec<f32> = if half_in > 0 {
                        erode_alpha_radius(alpha, dims, half_in)
                    } else {
                        alpha.to_vec()
                    };
                    outer
                        .par_iter()
                        .zip(inner.par_iter())
                        .map(|(&o, &i): (&f32, &f32)| (o - i).clamp(0.0, 1.0))
                        .collect()
                }
                StrokePosition::Outside => Vec::new(),
            };
            let plane: Arc<[f32]> = Arc::from(ring);
            bytes = bytes.saturating_add(plane.len() * 4);
            plane
        });
    let satin: Option<Arc<[f32]>> = style.get_satin().map(|st: SatinStyle| {
        let plane: Arc<[f32]> = Arc::from(blur_alpha_plane(alpha, dims, st.get_blur_radius()));
        bytes = bytes.saturating_add(plane.len() * 4);
        plane
    });
    let inner_shadow: Option<Arc<[f32]>> = style.get_inner_shadow().map(|sh: InnerShadowStyle| {
        let inv: Vec<f32> = alpha.par_iter().map(|&a: &f32| 1.0 - a).collect();
        let plane: Arc<[f32]> = Arc::from(blur_alpha_plane(&inv, dims, sh.get_blur_radius()));
        bytes = bytes.saturating_add(plane.len() * 4);
        plane
    });
    let inner_glow: Option<Arc<[f32]>> = style.get_inner_glow().map(|glow: InnerGlowStyle| {
        let r: u32 = glow.get_blur_radius();
        let raw: Vec<f32> = if let Some(level) = binary_level
            && r > 0
        {
            edt_inner_glow_plane(alpha, dims, r, glow.get_source_center(), level)
        } else {
            let source_plane: Vec<f32> = if glow.get_source_center() {
                alpha.to_vec()
            } else {
                alpha.par_iter().map(|&a: &f32| 1.0 - a).collect()
            };
            blur_alpha_plane(&source_plane, dims, r)
        };
        let plane: Arc<[f32]> = Arc::from(raw);
        bytes = bytes.saturating_add(plane.len() * 4);
        plane
    });
    let bevel_height: Option<Arc<[f32]>> =
        style.get_bevel_emboss().map(|bevel: BevelEmbossStyle| {
            let size: u32 = bevel.get_size();
            let h1: Vec<f32> = if let Some(level) = binary_level
                && size > 0
            {
                edt_bevel_height_plane(alpha, dims, size, bevel.get_inner(), level)
            } else {
                blur_alpha_plane(alpha, dims, size)
            };
            let height_map: Vec<f32> = if bevel.get_soften() > 0 {
                blur_alpha_plane(&h1, dims, bevel.get_soften())
            } else {
                h1
            };
            let plane: Arc<[f32]> = Arc::from(height_map);
            bytes = bytes.saturating_add(plane.len() * 4);
            plane
        });
    CachedStyleHalos {
        eff_alpha,
        drop_shadow,
        outer_glow,
        stroke_outside_dilated,
        stroke_interior_ring,
        satin,
        inner_shadow,
        inner_glow,
        bevel_height,
        bytes,
    }
}

/// Renders behind-layer style effects from precomputed [`CachedStyleHalos`] over a working region.
///
/// # Arguments
///
/// - `&mut [f32]` - Destination straight-alpha RGBA canvas slice for `work_dims`.
/// - `&CachedStyleHalos` - Precomputed halo planes covering `halo_dims`.
/// - `((u32, u32), (u32, u32), (u32, u32))` - `(halo_dims, work_dims, halo_offset)`.
/// - `(u32, u32)` - Working region global top-left `(origin_x, origin_y)`.
/// - `&LayerStyle` - Style configuration to render.
pub(crate) fn render_layer_style_behind_halos(
    canvas: &mut [f32],
    halos: &CachedStyleHalos,
    layout: ((u32, u32), (u32, u32), (u32, u32)),
    origin: (u32, u32),
    style: &LayerStyle,
) {
    let (halo_dims, work_dims, halo_off): ((u32, u32), (u32, u32), (u32, u32)) = layout;
    let hw: usize = halo_dims.0 as usize;
    let hh: usize = halo_dims.1 as usize;
    let ww: usize = work_dims.0 as usize;
    let hox: usize = halo_off.0 as usize;
    let hoy: usize = halo_off.1 as usize;
    let alpha: &[f32] = &halos.eff_alpha;
    if let (Some(shadow), Some(blurred)) = (style.get_drop_shadow(), halos.drop_shadow.as_deref()) {
        let color: [f32; 4] = shadow.get_color();
        let ox: i32 = shadow.get_offset_x();
        let oy: i32 = shadow.get_offset_y();
        canvas.par_chunks_exact_mut(ww * 4).enumerate().for_each(
            |(y, row): (usize, &mut [f32])| {
                let sy: i32 = (hoy + y) as i32 - oy;
                if sy < 0 || sy >= hh as i32 {
                    return;
                }
                let src_row: usize = sy as usize * hw;
                let gy: u32 = origin.1 + y as u32;
                for x in 0..ww {
                    let sx: i32 = (hox + x) as i32 - ox;
                    if sx < 0 || sx >= hw as i32 {
                        continue;
                    }
                    let cov: f32 = blurred[src_row + sx as usize] * color[3];
                    if cov > 0.0 {
                        let px: &mut [f32] = &mut row[x * 4..x * 4 + 4];
                        let dst: [f32; 4] = [px[0], px[1], px[2], px[3]];
                        let out: [f32; 4] = BlendMode::Normal.composite_pixel(
                            dst,
                            [color[0], color[1], color[2], cov],
                            origin.0 + x as u32,
                            gy,
                        );
                        px.copy_from_slice(&out);
                    }
                }
            },
        );
    }
    if let (Some(glow), Some(blurred)) = (style.get_outer_glow(), halos.outer_glow.as_deref()) {
        let color: [f32; 4] = glow.get_color();
        let spread: f32 = glow.get_spread();
        canvas.par_chunks_exact_mut(ww * 4).enumerate().for_each(
            |(y, row): (usize, &mut [f32])| {
                let row_off: usize = (hoy + y) * hw + hox;
                let gy: u32 = origin.1 + y as u32;
                for x in 0..ww {
                    let i: usize = row_off + x;
                    let outer: f32 = (blurred[i] * spread * (1.0 - alpha[i])).clamp(0.0, 1.0);
                    let cov: f32 = outer * color[3];
                    if cov > 0.0 {
                        let px: &mut [f32] = &mut row[x * 4..x * 4 + 4];
                        let dst: [f32; 4] = [px[0], px[1], px[2], px[3]];
                        let out: [f32; 4] = BlendMode::Screen.composite_pixel(
                            dst,
                            [color[0], color[1], color[2], cov],
                            origin.0 + x as u32,
                            gy,
                        );
                        px.copy_from_slice(&out);
                    }
                }
            },
        );
    }
    if let (Some(stroke), Some(dilated)) = (
        style
            .get_stroke()
            .filter(|st: &StrokeStyle| st.get_position() == StrokePosition::Outside),
        halos.stroke_outside_dilated.as_deref(),
    ) {
        let color: [f32; 4] = stroke.get_color();
        canvas.par_chunks_exact_mut(ww * 4).enumerate().for_each(
            |(y, row): (usize, &mut [f32])| {
                let row_off: usize = (hoy + y) * hw + hox;
                let gy: u32 = origin.1 + y as u32;
                for x in 0..ww {
                    let i: usize = row_off + x;
                    let ring: f32 = (dilated[i] - alpha[i]).clamp(0.0, 1.0);
                    let cov: f32 = ring * color[3];
                    if cov > 0.0 {
                        let px: &mut [f32] = &mut row[x * 4..x * 4 + 4];
                        let dst: [f32; 4] = [px[0], px[1], px[2], px[3]];
                        let out: [f32; 4] = BlendMode::Normal.composite_pixel(
                            dst,
                            [color[0], color[1], color[2], cov],
                            origin.0 + x as u32,
                            gy,
                        );
                        px.copy_from_slice(&out);
                    }
                }
            },
        );
    }
}

/// Renders interior layer style effects from precomputed [`CachedStyleHalos`] over a working region.
///
/// # Arguments
///
/// - `&mut [f32]` - Destination straight-alpha RGBA canvas slice for `work_dims`.
/// - `&CachedStyleHalos` - Precomputed halo planes covering `halo_dims`.
/// - `((u32, u32), (u32, u32), (u32, u32))` - `(halo_dims, work_dims, halo_offset)`.
/// - `(u32, u32)` - Working region global top-left `(origin_x, origin_y)`.
/// - `(u32, u32)` - Full document `(width, height)`.
/// - `&LayerStyle` - Style configuration to render.
pub(crate) fn render_layer_style_interior_halos(
    canvas: &mut [f32],
    halos: &CachedStyleHalos,
    layout: ((u32, u32), (u32, u32), (u32, u32)),
    origin: (u32, u32),
    doc_dims: (u32, u32),
    style: &LayerStyle,
) {
    let (halo_dims, work_dims, halo_off): ((u32, u32), (u32, u32), (u32, u32)) = layout;
    let hw: usize = halo_dims.0 as usize;
    let hh: usize = halo_dims.1 as usize;
    let ww: usize = work_dims.0 as usize;
    let hox: usize = halo_off.0 as usize;
    let hoy: usize = halo_off.1 as usize;
    let alpha: &[f32] = &halos.eff_alpha;
    if let Some(ov) = style.get_color_overlay() {
        let color: [f32; 4] = ov.get_color();
        let mode: BlendMode = ov.get_blend().to_core_mode();
        canvas.par_chunks_exact_mut(ww * 4).enumerate().for_each(
            |(y, row): (usize, &mut [f32])| {
                let row_off: usize = (hoy + y) * hw + hox;
                let gy: u32 = origin.1 + y as u32;
                for x in 0..ww {
                    let cov: f32 = alpha[row_off + x] * color[3];
                    if cov > 0.0 {
                        let px: &mut [f32] = &mut row[x * 4..x * 4 + 4];
                        let dst: [f32; 4] = [px[0], px[1], px[2], px[3]];
                        let out: [f32; 4] = mode.composite_pixel(
                            dst,
                            [color[0], color[1], color[2], cov],
                            origin.0 + x as u32,
                            gy,
                        );
                        px.copy_from_slice(&out);
                    }
                }
            },
        );
    }
    if let Some(grad) = style.get_gradient_overlay() {
        let mode: BlendMode = grad.get_blend().to_core_mode();
        let opacity: f32 = grad.get_opacity();
        let start: (f32, f32) = grad.get_start();
        let end: (f32, f32) = grad.get_end();
        let shape: GradientFillShape = grad.get_shape();
        let stops: &[(f32, [f32; 4])] = grad.get_stops();
        canvas.par_chunks_exact_mut(ww * 4).enumerate().for_each(
            |(y, row): (usize, &mut [f32])| {
                let row_off: usize = (hoy + y) * hw + hox;
                let gy: u32 = origin.1 + y as u32;
                for x in 0..ww {
                    let a: f32 = alpha[row_off + x] * opacity;
                    if a > 0.0 {
                        let gx: u32 = origin.0 + x as u32;
                        let mut sample: [f32; 4] =
                            sample_normalized_gradient(start, end, shape, stops, gx, gy, doc_dims);
                        sample[3] *= a;
                        if sample[3] > 0.0 {
                            let px: &mut [f32] = &mut row[x * 4..x * 4 + 4];
                            let dst: [f32; 4] = [px[0], px[1], px[2], px[3]];
                            let out: [f32; 4] = mode.composite_pixel(dst, sample, gx, gy);
                            px.copy_from_slice(&out);
                        }
                    }
                }
            },
        );
    }
    if let Some(pat) = style.get_pattern_overlay() {
        let mode: BlendMode = pat.get_blend().to_core_mode();
        let opacity: f32 = pat.get_opacity();
        let pw: u32 = pat.get_width();
        let ph: u32 = pat.get_height();
        let pixels: &[[f32; 4]] = pat.get_pixels();
        let scale: f32 = pat.get_scale();
        let offset: (f32, f32) = pat.get_offset();
        canvas.par_chunks_exact_mut(ww * 4).enumerate().for_each(
            |(y, row): (usize, &mut [f32])| {
                let row_off: usize = (hoy + y) * hw + hox;
                let gy: u32 = origin.1 + y as u32;
                for x in 0..ww {
                    let a: f32 = alpha[row_off + x] * opacity;
                    if a > 0.0 {
                        let gx: u32 = origin.0 + x as u32;
                        let mut sample: [f32; 4] =
                            sample_tiled_pattern(pw, ph, pixels, scale, offset, gx, gy);
                        sample[3] *= a;
                        if sample[3] > 0.0 {
                            let px: &mut [f32] = &mut row[x * 4..x * 4 + 4];
                            let dst: [f32; 4] = [px[0], px[1], px[2], px[3]];
                            let out: [f32; 4] = mode.composite_pixel(dst, sample, gx, gy);
                            px.copy_from_slice(&out);
                        }
                    }
                }
            },
        );
    }
    if let (Some(satin), Some(blurred)) = (style.get_satin(), halos.satin.as_deref()) {
        let ox: i32 = satin.get_offset_x();
        let oy: i32 = satin.get_offset_y();
        let color: [f32; 4] = satin.get_color();
        let mode: BlendMode = satin.get_blend().to_core_mode();
        let invert: bool = satin.get_invert();
        canvas.par_chunks_exact_mut(ww * 4).enumerate().for_each(
            |(y, row): (usize, &mut [f32])| {
                let hy: usize = hoy + y;
                let row_off: usize = hy * hw + hox;
                let gy: u32 = origin.1 + y as u32;
                for x in 0..ww {
                    let a: f32 = alpha[row_off + x];
                    if a <= 0.0 {
                        continue;
                    }
                    let hx: usize = hox + x;
                    let y1: i32 = hy as i32 - oy;
                    let x1: i32 = hx as i32 - ox;
                    let y2: i32 = hy as i32 + oy;
                    let x2: i32 = hx as i32 + ox;
                    let b1: f32 = if (0..hw as i32).contains(&x1) && (0..hh as i32).contains(&y1) {
                        blurred[y1 as usize * hw + x1 as usize]
                    } else {
                        0.0
                    };
                    let b2: f32 = if (0..hw as i32).contains(&x2) && (0..hh as i32).contains(&y2) {
                        blurred[y2 as usize * hw + x2 as usize]
                    } else {
                        0.0
                    };
                    let raw_val: f32 = (b1 - b2).abs().clamp(0.0, 1.0);
                    let intensity: f32 = if invert { 1.0 - raw_val } else { raw_val };
                    let cov: f32 = intensity * a * color[3];
                    if cov > 0.0 {
                        let px: &mut [f32] = &mut row[x * 4..x * 4 + 4];
                        let dst: [f32; 4] = [px[0], px[1], px[2], px[3]];
                        let out: [f32; 4] = mode.composite_pixel(
                            dst,
                            [color[0], color[1], color[2], cov],
                            origin.0 + x as u32,
                            gy,
                        );
                        px.copy_from_slice(&out);
                    }
                }
            },
        );
    }
    if let (Some(sh), Some(blurred)) = (style.get_inner_shadow(), halos.inner_shadow.as_deref()) {
        let (ox, oy): (i32, i32) = if sh.get_use_global_light() {
            let rad: f32 = style.get_global_light().get_angle_deg().to_radians();
            let dist: f32 = sh.get_distance();
            (
                (-rad.cos() * dist).round() as i32,
                (rad.sin() * dist).round() as i32,
            )
        } else {
            (sh.get_offset_x(), sh.get_offset_y())
        };
        let choke_scale: f32 = 1.0 / (1.0 - sh.get_choke() * 0.9).max(0.05);
        let color: [f32; 4] = sh.get_color();
        let mode: BlendMode = sh.get_blend().to_core_mode();
        canvas.par_chunks_exact_mut(ww * 4).enumerate().for_each(
            |(y, row): (usize, &mut [f32])| {
                let hy: usize = hoy + y;
                let row_off: usize = hy * hw + hox;
                let gy: u32 = origin.1 + y as u32;
                for x in 0..ww {
                    let a: f32 = alpha[row_off + x];
                    if a <= 0.0 {
                        continue;
                    }
                    let sx: i32 = (hox + x) as i32 - ox;
                    let sy: i32 = hy as i32 - oy;
                    let raw_sh: f32 =
                        if (0..hw as i32).contains(&sx) && (0..hh as i32).contains(&sy) {
                            blurred[sy as usize * hw + sx as usize]
                        } else {
                            1.0
                        };
                    let choked: f32 = (raw_sh * choke_scale).clamp(0.0, 1.0);
                    let cov: f32 = choked * a * color[3];
                    if cov > 0.0 {
                        let px: &mut [f32] = &mut row[x * 4..x * 4 + 4];
                        let dst: [f32; 4] = [px[0], px[1], px[2], px[3]];
                        let out: [f32; 4] = mode.composite_pixel(
                            dst,
                            [color[0], color[1], color[2], cov],
                            origin.0 + x as u32,
                            gy,
                        );
                        px.copy_from_slice(&out);
                    }
                }
            },
        );
    }
    if let (Some(glow), Some(blurred)) = (style.get_inner_glow(), halos.inner_glow.as_deref()) {
        let choke_scale: f32 = 1.0 / (1.0 - glow.get_choke() * 0.9).max(0.05);
        let color: [f32; 4] = glow.get_color();
        let mode: BlendMode = glow.get_blend().to_core_mode();
        canvas.par_chunks_exact_mut(ww * 4).enumerate().for_each(
            |(y, row): (usize, &mut [f32])| {
                let row_off: usize = (hoy + y) * hw + hox;
                let gy: u32 = origin.1 + y as u32;
                for x in 0..ww {
                    let a: f32 = alpha[row_off + x];
                    if a <= 0.0 {
                        continue;
                    }
                    let val: f32 = (blurred[row_off + x] * choke_scale).clamp(0.0, 1.0);
                    let cov: f32 = val * a * color[3];
                    if cov > 0.0 {
                        let px: &mut [f32] = &mut row[x * 4..x * 4 + 4];
                        let dst: [f32; 4] = [px[0], px[1], px[2], px[3]];
                        let out: [f32; 4] = mode.composite_pixel(
                            dst,
                            [color[0], color[1], color[2], cov],
                            origin.0 + x as u32,
                            gy,
                        );
                        px.copy_from_slice(&out);
                    }
                }
            },
        );
    }
    if let (Some(bevel), Some(height_map)) =
        (style.get_bevel_emboss(), halos.bevel_height.as_deref())
    {
        let (ang, alt): (f32, f32) = if bevel.get_use_global_light() {
            let gl: GlobalLight = style.get_global_light();
            (
                gl.get_angle_deg().to_radians(),
                gl.get_altitude_deg().to_radians(),
            )
        } else {
            (
                bevel.get_angle_deg().to_radians(),
                bevel.get_altitude_deg().to_radians(),
            )
        };
        let lx: f32 = alt.cos() * ang.cos();
        let ly: f32 = -alt.cos() * ang.sin();
        let lz: f32 = alt.sin();
        let depth: f32 = bevel.get_depth();
        let hi_col: [f32; 4] = bevel.get_highlight_color();
        let sh_col: [f32; 4] = bevel.get_shadow_color();
        let hi_mode: BlendMode = bevel.get_highlight_blend().to_core_mode();
        let sh_mode: BlendMode = bevel.get_shadow_blend().to_core_mode();
        let inner: bool = bevel.get_inner();
        canvas.par_chunks_exact_mut(ww * 4).enumerate().for_each(
            |(y, row): (usize, &mut [f32])| {
                let hy: usize = hoy + y;
                let row_off: usize = hy * hw;
                let gy: u32 = origin.1 + y as u32;
                let ym: usize = hy.saturating_sub(1);
                let yp: usize = (hy + 1).min(hh - 1);
                for x in 0..ww {
                    let hx: usize = hox + x;
                    let a: f32 = alpha[row_off + hx];
                    let mask_cov: f32 = if inner {
                        a
                    } else {
                        (height_map[row_off + hx] * (1.0 - a) + a).clamp(0.0, 1.0)
                    };
                    if mask_cov <= 0.0 {
                        continue;
                    }
                    let xm: usize = hx.saturating_sub(1);
                    let xp: usize = (hx + 1).min(hw - 1);
                    let gx_val: f32 =
                        (height_map[row_off + xp] - height_map[row_off + xm]) * 0.5 * depth * 4.0;
                    let gy_val: f32 =
                        (height_map[yp * hw + hx] - height_map[ym * hw + hx]) * 0.5 * depth * 4.0;
                    let inv_len: f32 = 1.0 / (gx_val * gx_val + gy_val * gy_val + 1.0).sqrt();
                    let nx: f32 = -gx_val * inv_len;
                    let ny: f32 = -gy_val * inv_len;
                    let nz: f32 = inv_len;
                    let dot: f32 = nx * lx + ny * ly + nz * lz;
                    let delta: f32 = dot - lz;
                    if delta.abs() <= 1.0e-4 {
                        continue;
                    }
                    let px: &mut [f32] = &mut row[x * 4..x * 4 + 4];
                    let dst: [f32; 4] = [px[0], px[1], px[2], px[3]];
                    let out: [f32; 4] = if delta > 0.0 {
                        let cov: f32 = (delta * 2.0).clamp(0.0, 1.0) * mask_cov * hi_col[3];
                        hi_mode.composite_pixel(
                            dst,
                            [hi_col[0], hi_col[1], hi_col[2], cov],
                            origin.0 + x as u32,
                            gy,
                        )
                    } else {
                        let cov: f32 = (-delta * 2.0).clamp(0.0, 1.0) * mask_cov * sh_col[3];
                        sh_mode.composite_pixel(
                            dst,
                            [sh_col[0], sh_col[1], sh_col[2], cov],
                            origin.0 + x as u32,
                            gy,
                        )
                    };
                    px.copy_from_slice(&out);
                }
            },
        );
    }
    if let (Some(stroke), Some(ring_plane)) = (
        style
            .get_stroke()
            .filter(|st: &StrokeStyle| st.get_position() != StrokePosition::Outside),
        halos.stroke_interior_ring.as_deref(),
    ) {
        let color: [f32; 4] = stroke.get_color();
        if !ring_plane.is_empty() {
            canvas.par_chunks_exact_mut(ww * 4).enumerate().for_each(
                |(y, row): (usize, &mut [f32])| {
                    let row_off: usize = (hoy + y) * hw + hox;
                    let gy: u32 = origin.1 + y as u32;
                    for x in 0..ww {
                        let cov: f32 = ring_plane[row_off + x] * color[3];
                        if cov > 0.0 {
                            let px: &mut [f32] = &mut row[x * 4..x * 4 + 4];
                            let dst: [f32; 4] = [px[0], px[1], px[2], px[3]];
                            let out: [f32; 4] = BlendMode::Normal.composite_pixel(
                                dst,
                                [color[0], color[1], color[2], cov],
                                origin.0 + x as u32,
                                gy,
                            );
                            px.copy_from_slice(&out);
                        }
                    }
                },
            );
        }
    }
}

/// Checks whether an alpha plane contains at most one distinct positive level (`{0.0, level}`).
///
/// # Arguments
///
/// - `&[f32]` - Row-major alpha plane.
///
/// # Returns
///
/// - `Option<f32>` - `Some(0.0)` when empty, `Some(level)` when two-level binary, or `None` when multi-level soft.
fn binary_alpha_level(alpha: &[f32]) -> Option<f32> {
    let mut level: Option<f32> = None;
    for &v in alpha {
        if v == 0.0 {
            continue;
        }
        match level {
            None => level = Some(v),
            Some(prev) if v == prev => {}
            Some(_) => return None,
        }
    }
    Some(level.unwrap_or(0.0))
}

/// Computes an O(N) smooth exterior glow distance field from a two-level silhouette via 2D EDT.
///
/// # Arguments
///
/// - `&[f32]` - Two-level input alpha plane.
/// - `(u32, u32)` - Plane `(width, height)`.
/// - `u32` - Positive glow radius in pixels.
/// - `f32` - Constant foreground alpha level.
///
/// # Returns
///
/// - `Vec<f32>` - Smoothly decaying exterior glow field in `0..=level`.
fn edt_outer_glow_plane(alpha: &[f32], dims: (u32, u32), radius: u32, level: f32) -> Vec<f32> {
    let w: usize = dims.0 as usize;
    let h: usize = dims.1 as usize;
    if level <= 0.0 || w == 0 || h == 0 {
        return vec![0.0; alpha.len()];
    }
    let fg: Vec<bool> = alpha.par_iter().map(|&v: &f32| v > 0.0).collect();
    let Ok(dt2) = ImageMath::distance_transform_2d(&fg, w, h) else {
        return blur_alpha_plane(alpha, dims, radius);
    };
    let r_eff: f32 = radius as f32 + 0.5;
    let r_eff2: f32 = r_eff * r_eff;
    let inv_r: f32 = 1.0 / r_eff;
    dt2.into_par_iter()
        .map(|d2: f32| {
            if d2 >= r_eff2 {
                0.0
            } else {
                let t: f32 = (1.0 - d2.sqrt() * inv_r).clamp(0.0, 1.0);
                level * t * t * (3.0 - 2.0 * t)
            }
        })
        .collect()
}

/// Computes an O(N) smooth interior glow distance field from a two-level silhouette via 2D EDT.
///
/// # Arguments
///
/// - `&[f32]` - Two-level input alpha plane.
/// - `(u32, u32)` - Plane `(width, height)`.
/// - `u32` - Positive glow radius in pixels.
/// - `bool` - Glow from interior center when `true`, or inward from boundary edges when `false`.
/// - `f32` - Constant foreground alpha level.
///
/// # Returns
///
/// - `Vec<f32>` - Smoothly decaying interior glow field in `0..=level`.
fn edt_inner_glow_plane(
    alpha: &[f32],
    dims: (u32, u32),
    radius: u32,
    source_center: bool,
    level: f32,
) -> Vec<f32> {
    let w: usize = dims.0 as usize;
    let h: usize = dims.1 as usize;
    if level <= 0.0 || w == 0 || h == 0 {
        return vec![0.0; alpha.len()];
    }
    let bg: Vec<bool> = alpha.par_iter().map(|&v: &f32| v <= 0.0).collect();
    let Ok(dt2) = ImageMath::distance_transform_2d(&bg, w, h) else {
        let source_plane: Vec<f32> = if source_center {
            alpha.to_vec()
        } else {
            alpha.par_iter().map(|&a: &f32| 1.0 - a).collect()
        };
        return blur_alpha_plane(&source_plane, dims, radius);
    };
    let r_eff: f32 = radius as f32 + 0.5;
    let inv_r: f32 = 1.0 / r_eff;
    dt2.into_par_iter()
        .map(|d2: f32| {
            let d: f32 = d2.sqrt();
            let t: f32 = if source_center {
                (d * inv_r).clamp(0.0, 1.0)
            } else {
                (1.0 - (d - 0.5).max(0.0) * inv_r).clamp(0.0, 1.0)
            };
            level * t * t * (3.0 - 2.0 * t)
        })
        .collect()
}

/// Computes an O(N) Euclidean bevel elevation ramp from a two-level silhouette via 2D EDT.
///
/// # Arguments
///
/// - `&[f32]` - Two-level input alpha plane.
/// - `(u32, u32)` - Plane `(width, height)`.
/// - `u32` - Positive bevel slope size in pixels.
/// - `bool` - Inner bevel when `true`, outer bevel when `false`.
/// - `f32` - Constant foreground alpha level.
///
/// # Returns
///
/// - `Vec<f32>` - Normalized bevel height map in `0..=level`.
fn edt_bevel_height_plane(
    alpha: &[f32],
    dims: (u32, u32),
    size: u32,
    inner: bool,
    level: f32,
) -> Vec<f32> {
    let w: usize = dims.0 as usize;
    let h: usize = dims.1 as usize;
    if level <= 0.0 || w == 0 || h == 0 {
        return vec![0.0; alpha.len()];
    }
    let mask: Vec<bool> = alpha
        .par_iter()
        .map(|&v: &f32| if inner { v <= 0.0 } else { v > 0.0 })
        .collect();
    let Ok(dt2) = ImageMath::distance_transform_2d(&mask, w, h) else {
        return blur_alpha_plane(alpha, dims, size);
    };
    let inv_s: f32 = 1.0 / (size as f32 + 0.5);
    dt2.into_par_iter()
        .map(|d2: f32| {
            let ramp: f32 = (d2.sqrt() * inv_s).clamp(0.0, 1.0);
            let h_val: f32 = if inner { ramp } else { 1.0 - ramp };
            level * h_val
        })
        .collect()
}

/// Dilate an alpha plane by any stroke radius in `1..=64` via O(N) 2D EDT or chained circular expansions.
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
    let clamped: u32 = radius.clamp(1, MAX_STYLE_STROKE);
    if let Some(level) = binary_alpha_level(alpha) {
        if level <= 0.0 {
            return None;
        }
        let mask: Vec<bool> = alpha.par_iter().map(|&v: &f32| v > 0.0).collect();
        let out_mask: Vec<bool> =
            ImageMath::dilate_disk_mask(&mask, dims.0 as usize, dims.1 as usize, clamped as f32)
                .ok()?;
        return Some(
            out_mask
                .into_par_iter()
                .map(|v: bool| if v { level } else { 0.0 })
                .collect(),
        );
    }
    let mut remaining: u32 = clamped;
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

/// Erode an alpha plane by any stroke radius in `1..=64` via O(N) 2D EDT or chained circular contractions.
///
/// # Arguments
///
/// - `&[f32]` - Input alpha plane.
/// - `(u32, u32)` - Image `(width, height)`.
/// - `u32` - Total erosion radius in pixels.
///
/// # Returns
///
/// - `Vec<f32>` - Eroded alpha plane.
fn erode_alpha_radius(alpha: &[f32], dims: (u32, u32), radius: u32) -> Vec<f32> {
    let clamped: u32 = radius.clamp(1, MAX_STYLE_STROKE);
    if let Some(level) = binary_alpha_level(alpha) {
        if level <= 0.0 {
            return vec![0.0; alpha.len()];
        }
        let mask: Vec<bool> = alpha.par_iter().map(|&v: &f32| v > 0.0).collect();
        if let Ok(out_mask) =
            ImageMath::erode_disk_mask(&mask, dims.0 as usize, dims.1 as usize, clamped as f32)
        {
            return out_mask
                .into_par_iter()
                .map(|v: bool| if v { level } else { 0.0 })
                .collect();
        }
    }
    let mut remaining: u32 = clamped;
    let mut current: Vec<f32> = alpha.to_vec();
    while remaining > 0 {
        let step: u32 = remaining.min(32);
        match morphology_selection(
            Some(&current),
            dims.0,
            dims.1,
            step,
            SelectionMorphology::Contract,
        ) {
            Ok(next) => current = next,
            Err(_) => return vec![0.0; alpha.len()],
        }
        remaining -= step;
    }
    current
}
