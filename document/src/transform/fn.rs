use super::*;

/// Apply a centered Free Transform (scale, rotate, skew, translate) to the active layer and its mask.
///
/// # Arguments
///
/// - `&mut State` - Target document state.
/// - `(f64, f64)` - Translation `(tx, ty)` in pixels.
/// - `(f64, f64)` - Scale factors `(sx, sy)`.
/// - `f64` - Clockwise rotation angle in degrees.
/// - `(f64, f64)` - Horizontal and vertical skew angles in degrees.
/// - `ResampleFilter` - Reconstruction kernel.
///
/// # Returns
///
/// - `Result<(), String>` - Completion status or validation error.
pub(crate) fn apply_free_transform(
    state: &mut State,
    translate: (f64, f64),
    scale: (f64, f64),
    rotate_deg: f64,
    skew_deg: (f64, f64),
    filter: ResampleFilter,
) -> Result<(), String> {
    if !translate.0.is_finite()
        || !translate.1.is_finite()
        || !scale.0.is_finite()
        || !scale.1.is_finite()
        || scale.0.abs() < 1.0e-4
        || scale.1.abs() < 1.0e-4
        || !rotate_deg.is_finite()
        || !skew_deg.0.is_finite()
        || !skew_deg.1.is_finite()
    {
        return Err(ERROR_TRANSFORM_PARAM.to_owned());
    }
    let (w, h): (u32, u32) = state.dimensions();
    let pivot: (f64, f64) = (f64::from(w) * 0.5, f64::from(h) * 0.5);
    let mat: [[f64; 3]; 3] =
        Resampler::affine_matrix(pivot, translate, scale, rotate_deg, skew_deg);
    apply_homography(state, mat, filter)
}

/// Apply an arbitrary 3x3 projective homography to the active layer and its optional mask.
///
/// # Arguments
///
/// - `&mut State` - Target document state.
/// - `[[f64; 3]; 3]` - Forward projective homography matrix.
/// - `ResampleFilter` - Reconstruction kernel.
///
/// # Returns
///
/// - `Result<(), String>` - Completion status or validation error.
pub(crate) fn apply_homography(
    state: &mut State,
    forward: [[f64; 3]; 3],
    filter: ResampleFilter,
) -> Result<(), String> {
    let active: usize = state.get_active();
    if state.get_layers()[active].get_lock_pixels() {
        return Err(ERROR_PIXELS_LOCKED.to_owned());
    }
    let (w, h): (u32, u32) = state.dimensions();
    let warped: Rgba32FImage = Resampler::warp_homography(
        state.get_layers()[active].source_image(),
        forward,
        w,
        h,
        filter,
    )?;
    if state.get_layers()[active].get_mask_linked()
        && let Some(mask) = state.get_layers()[active].mask()
    {
        let mut mask_rgba: Vec<f32> = vec![0.0; w as usize * h as usize * 4];
        for (i, &m) in mask.iter().enumerate() {
            mask_rgba[i * 4] = m;
            mask_rgba[i * 4 + 3] = 1.0;
        }
        if let Some(mask_img) = Rgba32FImage::from_raw(w, h, mask_rgba) {
            let warped_mask: Rgba32FImage =
                Resampler::warp_homography(&mask_img, forward, w, h, ResampleFilter::Bilinear)?;
            let new_mask: Vec<f32> = warped_mask
                .as_raw()
                .as_chunks::<4>()
                .0
                .iter()
                .map(|px: &[f32; 4]| (px[0] * px[3]).clamp(0.0, 1.0))
                .collect();
            state.get_mut_layers()[active].set_mask(Some(Arc::from(new_mask)));
        }
    }
    state.get_mut_layers()[active].set_image(Arc::new(warped));
    Ok(())
}

/// Apply a Photoshop Liquify warp stroke onto the active layer.
///
/// # Arguments
///
/// - `&mut State` - Target document state.
/// - `&[(f32, f32)]` - Stroke polyline points.
/// - `f32` - Positive brush radius.
/// - `f32` - Warp strength in `(0, 1]`.
/// - `LiquifyMode` - Liquify brush mode.
///
/// # Returns
///
/// - `Result<(), String>` - Completion status or validation error.
pub(crate) fn apply_liquify(
    state: &mut State,
    points: &[(f32, f32)],
    radius: f32,
    strength: f32,
    mode: LiquifyMode,
) -> Result<(), String> {
    let active: usize = state.get_active();
    if state.get_layers()[active].get_lock_pixels() {
        return Err(ERROR_PIXELS_LOCKED.to_owned());
    }
    if !radius.is_finite()
        || radius <= 0.0
        || radius > MAX_RETOUCH_RADIUS
        || !strength.is_finite()
        || strength <= 0.0
        || strength > 1.0
        || points.is_empty()
        || points.len() > MAX_STROKE_POINTS
        || points
            .iter()
            .any(|p: &(f32, f32)| !p.0.is_finite() || !p.1.is_finite())
    {
        return Err(ERROR_LIQUIFY_PARAM.to_owned());
    }
    let (w, h): (u32, u32) = state.dimensions();
    let w_usize: usize = w as usize;
    let h_usize: usize = h as usize;
    let mut disp_x: Vec<f32> = vec![0.0; w_usize * h_usize];
    let mut disp_y: Vec<f32> = vec![0.0; w_usize * h_usize];
    for (idx, &(cx, cy)) in points.iter().enumerate() {
        let (vx, vy): (f32, f32) = if idx == 0 {
            (0.0, 0.0)
        } else {
            (cx - points[idx - 1].0, cy - points[idx - 1].1)
        };
        let min_x: i32 = (cx - radius).floor().max(0.0) as i32;
        let max_x: i32 = (cx + radius).ceil().min(w as f32) as i32;
        let min_y: i32 = (cy - radius).floor().max(0.0) as i32;
        let max_y: i32 = (cy + radius).ceil().min(h as f32) as i32;
        for py in min_y..max_y {
            for px in min_x..max_x {
                let rx: f32 = px as f32 - cx;
                let ry: f32 = py as f32 - cy;
                let r: f32 = (rx * rx + ry * ry).sqrt();
                if r >= radius {
                    continue;
                }
                let falloff: f32 = (1.0 - r / radius).powi(2) * strength;
                let slot: usize = py as usize * w_usize + px as usize;
                match mode {
                    LiquifyMode::Push => {
                        disp_x[slot] -= vx * falloff;
                        disp_y[slot] -= vy * falloff;
                    }
                    LiquifyMode::Bloat => {
                        disp_x[slot] -= rx * falloff * 0.45;
                        disp_y[slot] -= ry * falloff * 0.45;
                    }
                    LiquifyMode::Pucker => {
                        disp_x[slot] += rx * falloff * 0.45;
                        disp_y[slot] += ry * falloff * 0.45;
                    }
                    LiquifyMode::TwirlCw | LiquifyMode::TwirlCcw => {
                        let sign: f32 = if mode == LiquifyMode::TwirlCw {
                            1.0
                        } else {
                            -1.0
                        };
                        let angle: f32 = sign * falloff * 1.2;
                        let (s, c): (f32, f32) = angle.sin_cos();
                        let nx: f32 = rx * c - ry * s - rx;
                        let ny: f32 = rx * s + ry * c - ry;
                        disp_x[slot] += nx;
                        disp_y[slot] += ny;
                    }
                }
            }
        }
    }
    let src: &Rgba32FImage = state.get_layers()[active].source_image();
    let mut out_raw: Vec<f32> = vec![0.0; w_usize * h_usize * 4];
    out_raw
        .par_chunks_exact_mut(w_usize * 4)
        .enumerate()
        .for_each(|(y, row): (usize, &mut [f32])| {
            let base: usize = y * w_usize;
            for x in 0..w_usize {
                let idx: usize = base + x;
                let sx: f32 = x as f32 + disp_x[idx];
                let sy: f32 = y as f32 + disp_y[idx];
                let px: [f32; 4] = Resampler::sample(src, sx, sy, ResampleFilter::Bilinear, true);
                row[x * 4..x * 4 + 4].copy_from_slice(&px);
            }
        });
    if let Some(warped) = Rgba32FImage::from_raw(w, h, out_raw) {
        state.get_mut_layers()[active].set_image(Arc::new(warped));
    }
    Ok(())
}

/// Resize the document canvas around an anchor without scaling layer pixels.
///
/// # Arguments
///
/// - `&mut State` - Target document state.
/// - `u32` - New canvas width.
/// - `u32` - New canvas height.
/// - `CanvasAnchor` - Anchor alignment for existing pixels.
/// - `[f32; 4]` - Fill color for newly revealed areas on the bottom layer (transparent for upper layers).
///
/// # Returns
///
/// - `Result<(), String>` - Completion status or validation error.
pub(crate) fn apply_canvas_size(
    state: &mut State,
    new_w: u32,
    new_h: u32,
    anchor: CanvasAnchor,
    fill: [f32; 4],
) -> Result<(), String> {
    validate_color(fill)?;
    if new_w == 0 || new_h == 0 || u64::from(new_w) * u64::from(new_h) > MAX_PIXELS {
        return Err(ERROR_CANVAS_SIZE.to_owned());
    }
    let (old_w, old_h): (u32, u32) = state.dimensions();
    let dx: i64 = match anchor {
        CanvasAnchor::TopLeft | CanvasAnchor::CenterLeft | CanvasAnchor::BottomLeft => 0,
        CanvasAnchor::TopCenter | CanvasAnchor::Center | CanvasAnchor::BottomCenter => {
            (i64::from(new_w) - i64::from(old_w)) / 2
        }
        CanvasAnchor::TopRight | CanvasAnchor::CenterRight | CanvasAnchor::BottomRight => {
            i64::from(new_w) - i64::from(old_w)
        }
    };
    let dy: i64 = match anchor {
        CanvasAnchor::TopLeft | CanvasAnchor::TopCenter | CanvasAnchor::TopRight => 0,
        CanvasAnchor::CenterLeft | CanvasAnchor::Center | CanvasAnchor::CenterRight => {
            (i64::from(new_h) - i64::from(old_h)) / 2
        }
        CanvasAnchor::BottomLeft | CanvasAnchor::BottomCenter | CanvasAnchor::BottomRight => {
            i64::from(new_h) - i64::from(old_h)
        }
    };
    let layers: &mut Vec<Layer> = state.get_mut_layers();
    for (layer_idx, layer) in layers.iter_mut().enumerate() {
        let bg: Rgba<f32> = if layer_idx == 0 {
            Rgba(fill)
        } else {
            Rgba([0.0; 4])
        };
        let mut out: Rgba32FImage = Rgba32FImage::from_pixel(new_w, new_h, bg);
        let src: &Rgba32FImage = layer.source_image();
        for ny in 0..new_h {
            let oy: i64 = i64::from(ny) - dy;
            if oy < 0 || oy >= i64::from(old_h) {
                continue;
            }
            for nx in 0..new_w {
                let ox: i64 = i64::from(nx) - dx;
                if ox < 0 || ox >= i64::from(old_w) {
                    continue;
                }
                out.put_pixel(nx, ny, *src.get_pixel(ox as u32, oy as u32));
            }
        }
        layer.set_image(Arc::new(out));
        if let Some(old_mask) = layer.mask() {
            let mut new_mask: Vec<f32> = vec![1.0; new_w as usize * new_h as usize];
            for ny in 0..new_h {
                let oy: i64 = i64::from(ny) - dy;
                if oy < 0 || oy >= i64::from(old_h) {
                    continue;
                }
                for nx in 0..new_w {
                    let ox: i64 = i64::from(nx) - dx;
                    if ox < 0 || ox >= i64::from(old_w) {
                        continue;
                    }
                    new_mask[ny as usize * new_w as usize + nx as usize] =
                        old_mask[oy as usize * old_w as usize + ox as usize];
                }
            }
            layer.set_mask(Some(Arc::from(new_mask)));
        }
    }
    for group in state.get_mut_groups() {
        if let Some(old_mask) = group.mask() {
            let mut new_mask: Vec<f32> = vec![1.0; new_w as usize * new_h as usize];
            for ny in 0..new_h {
                let oy: i64 = i64::from(ny) - dy;
                if oy < 0 || oy >= i64::from(old_h) {
                    continue;
                }
                for nx in 0..new_w {
                    let ox: i64 = i64::from(nx) - dx;
                    if ox < 0 || ox >= i64::from(old_w) {
                        continue;
                    }
                    new_mask[ny as usize * new_w as usize + nx as usize] =
                        old_mask[oy as usize * old_w as usize + ox as usize];
                }
            }
            group.set_mask(Some(Arc::from(new_mask)));
        }
    }
    state.set_selection(None);
    Ok(())
}

/// Resize every layer and optional mask/selection using premultiplied-alpha filtering.
///
/// # Arguments
///
/// - `&mut State` - Target document state.
/// - `u32` - Target width.
/// - `u32` - Target height.
/// - `ResampleFilter` - Reconstruction filter kernel.
///
/// # Returns
///
/// - `Result<(), String>` - Completion status or validation error.
pub(crate) fn apply_resize_filtered(
    state: &mut State,
    width: u32,
    height: u32,
    filter: ResampleFilter,
) -> Result<(), String> {
    if width == 0 || height == 0 || u64::from(width) * u64::from(height) > MAX_PIXELS {
        return Err(ERROR_CANVAS_SIZE.to_owned());
    }
    let (old_w, old_h): (u32, u32) = state.dimensions();
    for layer in state.get_mut_layers() {
        let resized: Rgba32FImage = Resampler::resize(layer.source_image(), width, height, filter)?;
        layer.set_image(Arc::new(resized));
        if let Some(mask) = layer.mask() {
            let mut m_rgba: Vec<f32> = vec![0.0; old_w as usize * old_h as usize * 4];
            for (i, &v) in mask.iter().enumerate() {
                m_rgba[i * 4] = v;
                m_rgba[i * 4 + 3] = 1.0;
            }
            if let Some(m_img) = Rgba32FImage::from_raw(old_w, old_h, m_rgba) {
                let r_mask: Rgba32FImage =
                    Resampler::resize(&m_img, width, height, ResampleFilter::Bilinear)?;
                let vals: Vec<f32> = r_mask
                    .as_raw()
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .map(|px: &[f32; 4]| px[0].clamp(0.0, 1.0))
                    .collect();
                layer.set_mask(Some(Arc::from(vals)));
            }
        }
    }
    for group in state.get_mut_groups() {
        if let Some(mask) = group.mask() {
            let mut m_rgba: Vec<f32> = vec![0.0; old_w as usize * old_h as usize * 4];
            for (i, &v) in mask.iter().enumerate() {
                m_rgba[i * 4] = v;
                m_rgba[i * 4 + 3] = 1.0;
            }
            if let Some(m_img) = Rgba32FImage::from_raw(old_w, old_h, m_rgba) {
                let r_mask: Rgba32FImage =
                    Resampler::resize(&m_img, width, height, ResampleFilter::Bilinear)?;
                let vals: Vec<f32> = r_mask
                    .as_raw()
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .map(|px: &[f32; 4]| px[0].clamp(0.0, 1.0))
                    .collect();
                group.set_mask(Some(Arc::from(vals)));
            }
        }
    }
    state.set_selection(None);
    Ok(())
}
