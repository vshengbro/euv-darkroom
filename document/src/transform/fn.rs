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
    let warped: Rgba32FImage =
        if let Some(smart) = state.get_mut_layers()[active].smart_object.as_mut() {
            let combined: [[f64; 3]; 3] = mat3_mul(forward, smart.get_transform());
            smart.set_transform(combined);
            smart.set_resample_filter(filter);
            smart.render_to_canvas((w, h))?
        } else {
            Resampler::warp_homography(
                state.get_layers()[active].source_image(),
                forward,
                w,
                h,
                filter,
            )?
        };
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
    let shift_mat: [[f64; 3]; 3] = [
        [1.0, 0.0, dx as f64],
        [0.0, 1.0, dy as f64],
        [0.0, 0.0, 1.0],
    ];
    let layers: &mut Vec<Layer> = state.get_mut_layers();
    for (layer_idx, layer) in layers.iter_mut().enumerate() {
        let out: Rgba32FImage = if let Some(smart) = layer.smart_object.as_mut() {
            let combined: [[f64; 3]; 3] = mat3_mul(shift_mat, smart.get_transform());
            smart.set_transform(combined);
            smart.render_to_canvas((new_w, new_h))?
        } else {
            let bg: Rgba<f32> = if layer_idx == 0 {
                Rgba(fill)
            } else {
                Rgba([0.0; 4])
            };
            let mut raster: Rgba32FImage = Rgba32FImage::from_pixel(new_w, new_h, bg);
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
                    raster.put_pixel(nx, ny, *src.get_pixel(ox as u32, oy as u32));
                }
            }
            raster
        };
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
    let sx: f64 = f64::from(width) / f64::from(old_w);
    let sy: f64 = f64::from(height) / f64::from(old_h);
    let scale_mat: [[f64; 3]; 3] = [
        [sx, 0.0, 0.5 * (sx - 1.0)],
        [0.0, sy, 0.5 * (sy - 1.0)],
        [0.0, 0.0, 1.0],
    ];
    for layer in state.get_mut_layers() {
        let resized: Rgba32FImage = if let Some(smart) = layer.smart_object.as_mut() {
            let combined: [[f64; 3]; 3] = mat3_mul(scale_mat, smart.get_transform());
            smart.set_transform(combined);
            smart.set_resample_filter(filter);
            smart.render_to_canvas((width, height))?
        } else {
            Resampler::resize(layer.source_image(), width, height, filter)?
        };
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

/// Evaluates 1D Catmull-Rom spline basis weights for parameter `t` in `[0, 1]`.
///
/// # Arguments
///
/// - `f32` - Segment parameter `t`.
///
/// # Returns
///
/// - `[f32; 4]` - Basis weights for `[p-1, p0, p1, p2]`.
fn catmull_rom_weights(t: f32) -> [f32; 4] {
    let t2: f32 = t * t;
    let t3: f32 = t2 * t;
    [
        -0.5 * t + t2 - 0.5 * t3,
        1.0 - 2.5 * t2 + 1.5 * t3,
        0.5 * t + 2.0 * t2 - 1.5 * t3,
        -0.5 * t2 + 0.5 * t3,
    ]
}

/// Evaluates 1D horizontal Catmull-Rom interpolation across one control-mesh row using linear boundary reflection.
///
/// # Arguments
///
/// - `usize` - Row index inside the control grid.
/// - `usize` - Horizontal cell index in `0..=cols - 2`.
/// - `[f32; 4]` - Catmull-Rom basis weights for `[p-1, p0, p1, p2]`.
/// - `usize` - Grid column count (`>= 2`).
/// - `&[(f32, f32)]` - Row-major control point coordinates.
///
/// # Returns
///
/// - `(f32, f32)` - Interpolated coordinate along the row.
fn eval_mesh_row(
    row: usize,
    iu: usize,
    wu: [f32; 4],
    cols: usize,
    pts: &[(f32, f32)],
) -> (f32, f32) {
    let base: usize = row * cols;
    let p0: (f32, f32) = pts[base + iu];
    let p1: (f32, f32) = pts[base + iu + 1];
    let pm1: (f32, f32) = if iu > 0 {
        pts[base + iu - 1]
    } else {
        (2.0 * p0.0 - p1.0, 2.0 * p0.1 - p1.1)
    };
    let p2: (f32, f32) = if iu + 2 < cols {
        pts[base + iu + 2]
    } else {
        (2.0 * p1.0 - p0.0, 2.0 * p1.1 - p0.1)
    };
    (
        pm1.0 * wu[0] + p0.0 * wu[1] + p1.0 * wu[2] + p2.0 * wu[3],
        pm1.1 * wu[0] + p0.1 * wu[1] + p1.1 * wu[2] + p2.1 * wu[3],
    )
}

/// Evaluates the bicubic Catmull-Rom control mesh surface `F(u, v) -> (x, y)` for `u, v` in `[0, 1]`.
///
/// # Arguments
///
/// - `f32` - Normalized horizontal parameter `u`.
/// - `f32` - Normalized vertical parameter `v`.
/// - `usize` - Grid column count (`>= 2`).
/// - `usize` - Grid row count (`>= 2`).
/// - `&[(f32, f32)]` - Row-major control point coordinates.
///
/// # Returns
///
/// - `(f32, f32)` - Interpolated destination coordinate `(x, y)`.
fn eval_mesh_surface(u: f32, v: f32, cols: usize, rows: usize, pts: &[(f32, f32)]) -> (f32, f32) {
    let su: f32 = u.clamp(0.0, 1.0) * (cols - 1) as f32;
    let sv: f32 = v.clamp(0.0, 1.0) * (rows - 1) as f32;
    let iu: usize = (su.floor() as usize).min(cols - 2);
    let iv: usize = (sv.floor() as usize).min(rows - 2);
    let tu: f32 = (su - iu as f32).clamp(0.0, 1.0);
    let tv: f32 = (sv - iv as f32).clamp(0.0, 1.0);
    let wu: [f32; 4] = catmull_rom_weights(tu);
    let wv: [f32; 4] = catmull_rom_weights(tv);
    let q0: (f32, f32) = eval_mesh_row(iv, iu, wu, cols, pts);
    let q1: (f32, f32) = eval_mesh_row(iv + 1, iu, wu, cols, pts);
    let qm1: (f32, f32) = if iv > 0 {
        eval_mesh_row(iv - 1, iu, wu, cols, pts)
    } else {
        (2.0 * q0.0 - q1.0, 2.0 * q0.1 - q1.1)
    };
    let q2: (f32, f32) = if iv + 2 < rows {
        eval_mesh_row(iv + 2, iu, wu, cols, pts)
    } else {
        (2.0 * q1.0 - q0.0, 2.0 * q1.1 - q0.1)
    };
    (
        qm1.0 * wv[0] + q0.0 * wv[1] + q1.0 * wv[2] + q2.0 * wv[3],
        qm1.1 * wv[0] + q0.1 * wv[1] + q1.1 * wv[2] + q2.1 * wv[3],
    )
}

/// Evaluates the 1D Mitchell-Netravali bicubic kernel weight at distance `x`.
///
/// # Arguments
///
/// - `f32` - Absolute distance in pixels.
///
/// # Returns
///
/// - `f32` - Kernel weight.
fn bicubic_kernel(x: f32) -> f32 {
    let ax: f32 = x.abs();
    if ax < 1.0 {
        1.5 * ax * ax * ax - 2.5 * ax * ax + 1.0
    } else if ax < 2.0 {
        -0.5 * ax * ax * ax + 2.5 * ax * ax - 4.0 * ax + 2.0
    } else {
        0.0
    }
}

/// Samples a straight-alpha RGBA image at continuous `(sx, sy)` using the requested [`ResampleFilter`].
///
/// # Arguments
///
/// - `&[[f32; 4]]` - Source row-major RGBA slice.
/// - `usize` - Image width.
/// - `usize` - Image height.
/// - `f32` - Continuous source X coordinate.
/// - `f32` - Continuous source Y coordinate.
/// - `ResampleFilter` - Reconstruction kernel.
///
/// # Returns
///
/// - `[f32; 4]` - Sampled straight-alpha RGBA pixel (`[0; 4]` when outside image bounds).
fn sample_warped_rgba(
    src: &[[f32; 4]],
    w: usize,
    h: usize,
    sx: f32,
    sy: f32,
    filter: ResampleFilter,
) -> [f32; 4] {
    if w == 0
        || h == 0
        || !sx.is_finite()
        || !sy.is_finite()
        || sx < -0.5
        || sy < -0.5
        || sx > w as f32 - 0.5
        || sy > h as f32 - 0.5
    {
        return [0.0; 4];
    }
    let clean: &dyn Fn([f32; 4]) -> [f32; 4] = &|p: [f32; 4]| -> [f32; 4] {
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
    };
    let cx: f32 = sx.clamp(0.0, (w - 1) as f32);
    let cy: f32 = sy.clamp(0.0, (h - 1) as f32);
    match filter {
        ResampleFilter::Nearest => {
            let ix: usize = (cx.round() as usize).min(w - 1);
            let iy: usize = (cy.round() as usize).min(h - 1);
            clean(src[iy * w + ix])
        }
        ResampleFilter::Bilinear => {
            let x0: usize = cx.floor() as usize;
            let y0: usize = cy.floor() as usize;
            let x1: usize = (x0 + 1).min(w - 1);
            let y1: usize = (y0 + 1).min(h - 1);
            let tx: f32 = cx - x0 as f32;
            let ty: f32 = cy - y0 as f32;
            let weights: [f32; 4] = [
                (1.0 - tx) * (1.0 - ty),
                tx * (1.0 - ty),
                (1.0 - tx) * ty,
                tx * ty,
            ];
            let pts: [[f32; 4]; 4] = [
                clean(src[y0 * w + x0]),
                clean(src[y0 * w + x1]),
                clean(src[y1 * w + x0]),
                clean(src[y1 * w + x1]),
            ];
            let mut acc: [f32; 4] = [0.0; 4];
            for (p, wt) in pts.iter().zip(weights.iter()) {
                let pa: f32 = p[3] * *wt;
                acc[0] += p[0] * pa;
                acc[1] += p[1] * pa;
                acc[2] += p[2] * pa;
                acc[3] += pa;
            }
            if acc[3] > 1.0e-6 {
                let inv_a: f32 = 1.0 / acc[3];
                [
                    acc[0] * inv_a,
                    acc[1] * inv_a,
                    acc[2] * inv_a,
                    acc[3].clamp(0.0, 1.0),
                ]
            } else {
                [0.0; 4]
            }
        }
        ResampleFilter::Bicubic | ResampleFilter::Lanczos3 => {
            let ix: isize = cx.floor() as isize;
            let iy: isize = cy.floor() as isize;
            let mut acc: [f32; 4] = [0.0; 4];
            let mut w_tot: f32 = 0.0;
            for dy in -1..=2 {
                let py: usize = (iy + dy).clamp(0, (h - 1) as isize) as usize;
                let wy: f32 = bicubic_kernel(cy - (iy + dy) as f32);
                for dx in -1..=2 {
                    let px: usize = (ix + dx).clamp(0, (w - 1) as isize) as usize;
                    let wt: f32 = wy * bicubic_kernel(cx - (ix + dx) as f32);
                    let p: [f32; 4] = clean(src[py * w + px]);
                    let pa: f32 = p[3] * wt;
                    acc[0] += p[0] * pa;
                    acc[1] += p[1] * pa;
                    acc[2] += p[2] * pa;
                    acc[3] += pa;
                    w_tot += wt;
                }
            }
            if w_tot.abs() > 1.0e-6 {
                let a: f32 = (acc[3] / w_tot).clamp(0.0, 1.0);
                if a > 1.0e-6 {
                    let inv: f32 = 1.0 / (a * w_tot);
                    [acc[0] * inv, acc[1] * inv, acc[2] * inv, a]
                } else {
                    [0.0; 4]
                }
            } else {
                [0.0; 4]
            }
        }
    }
}

/// Bilinearly samples a scalar mask plane at continuous `(sx, sy)` (`0` outside bounds).
///
/// # Arguments
///
/// - `&[f32]` - Row-major mask plane.
/// - `usize` - Width.
/// - `usize` - Height.
/// - `f32` - Continuous X coordinate.
/// - `f32` - Continuous Y coordinate.
///
/// # Returns
///
/// - `f32` - Sampled coverage in `0..=1`.
fn sample_warped_mask(mask: &[f32], w: usize, h: usize, sx: f32, sy: f32) -> f32 {
    if w == 0
        || h == 0
        || !sx.is_finite()
        || !sy.is_finite()
        || sx < -0.5
        || sy < -0.5
        || sx > w as f32 - 0.5
        || sy > h as f32 - 0.5
    {
        return 0.0;
    }
    let cx: f32 = sx.clamp(0.0, (w - 1) as f32);
    let cy: f32 = sy.clamp(0.0, (h - 1) as f32);
    let x0: usize = cx.floor() as usize;
    let y0: usize = cy.floor() as usize;
    let x1: usize = (x0 + 1).min(w - 1);
    let y1: usize = (y0 + 1).min(h - 1);
    let tx: f32 = cx - x0 as f32;
    let ty: f32 = cy - y0 as f32;
    let top: f32 = mask[y0 * w + x0] + (mask[y0 * w + x1] - mask[y0 * w + x0]) * tx;
    let bot: f32 = mask[y1 * w + x0] + (mask[y1 * w + x1] - mask[y1 * w + x0]) * tx;
    (top + (bot - top) * ty).clamp(0.0, 1.0)
}

/// Applies a smooth bicubic control-grid Mesh Warp to the active layer and its linked mask.
///
/// # Arguments
///
/// - `&mut State` - Target document state.
/// - `u32` - Control grid column count (`2..=32`).
/// - `u32` - Control grid row count (`2..=32`).
/// - `&[(f32, f32)]` - Row-major destination control positions `(x, y)` in pixel coordinates.
/// - `ResampleFilter` - Reconstruction kernel.
///
/// # Returns
///
/// - `Result<(), String>` - Completion status or validation error.
pub(crate) fn apply_mesh_warp(
    state: &mut State,
    cols: u32,
    rows: u32,
    control_points: &[(f32, f32)],
    filter: ResampleFilter,
) -> Result<(), String> {
    if !(2..=MAX_MESH_GRID_DIM).contains(&cols)
        || !(2..=MAX_MESH_GRID_DIM).contains(&rows)
        || control_points.len() != cols as usize * rows as usize
        || !control_points
            .iter()
            .all(|p: &(f32, f32)| p.0.is_finite() && p.1.is_finite())
    {
        return Err(ERROR_MESH_WARP_PARAM.to_owned());
    }
    let active: usize = state.get_active();
    if state.get_layers()[active].get_lock_pixels() {
        return Err(ERROR_PIXELS_LOCKED.to_owned());
    }
    let (w_u32, h_u32): (u32, u32) = state.dimensions();
    let w: usize = w_u32 as usize;
    let h: usize = h_u32 as usize;
    let c_usize: usize = cols as usize;
    let r_usize: usize = rows as usize;
    let lut_n: usize = 32;
    let mut seed_uv: Vec<(f32, f32)> = Vec::with_capacity(lut_n * lut_n);
    let mut seed_xy: Vec<(f32, f32)> = Vec::with_capacity(lut_n * lut_n);
    for iv in 0..lut_n {
        let v: f32 = iv as f32 / (lut_n - 1) as f32;
        for iu in 0..lut_n {
            let u: f32 = iu as f32 / (lut_n - 1) as f32;
            seed_uv.push((u, v));
            seed_xy.push(eval_mesh_surface(u, v, c_usize, r_usize, control_points));
        }
    }
    let src_img: Rgba32FImage = state.get_layers()[active].source_image().clone();
    let src_px: &[[f32; 4]] = src_img.as_raw().as_chunks::<4>().0;
    let linked_mask: Option<Arc<[f32]>> = state.get_layers()[active]
        .mask
        .as_ref()
        .filter(|_: &&Arc<[f32]>| state.get_layers()[active].get_mask_linked())
        .cloned();
    let mut out_img: Rgba32FImage = Rgba32FImage::new(w_u32, h_u32);
    let mut out_mask: Option<Vec<f32>> =
        linked_mask.as_ref().map(|_: &Arc<[f32]>| vec![0.0; w * h]);
    let max_x: f32 = (w.saturating_sub(1)) as f32;
    let max_y: f32 = (h.saturating_sub(1)) as f32;
    let invert_pixel: &(dyn Fn(f32, f32) -> Option<(f32, f32)> + Sync) = &|dx: f32, dy: f32| {
        let mut best_idx: usize = 0;
        let mut best_d2: f32 = f32::MAX;
        for (i, &(sx, sy)) in seed_xy.iter().enumerate() {
            let d2: f32 = (sx - dx).powi(2) + (sy - dy).powi(2);
            if d2 < best_d2 {
                best_d2 = d2;
                best_idx = i;
            }
        }
        let mut u: f32 = seed_uv[best_idx].0;
        let mut v: f32 = seed_uv[best_idx].1;
        let eps: f32 = 1.0e-3;
        for _ in 0..10 {
            let cur: (f32, f32) = eval_mesh_surface(u, v, c_usize, r_usize, control_points);
            let ex: f32 = dx - cur.0;
            let ey: f32 = dy - cur.1;
            if ex * ex + ey * ey < 1.0e-5 {
                break;
            }
            let pu: (f32, f32) =
                eval_mesh_surface((u + eps).min(1.0), v, c_usize, r_usize, control_points);
            let mu: (f32, f32) =
                eval_mesh_surface((u - eps).max(0.0), v, c_usize, r_usize, control_points);
            let du_step: f32 = ((u + eps).min(1.0) - (u - eps).max(0.0)).max(1.0e-5);
            let pv: (f32, f32) =
                eval_mesh_surface(u, (v + eps).min(1.0), c_usize, r_usize, control_points);
            let mv: (f32, f32) =
                eval_mesh_surface(u, (v - eps).max(0.0), c_usize, r_usize, control_points);
            let dv_step: f32 = ((v + eps).min(1.0) - (v - eps).max(0.0)).max(1.0e-5);
            let j00: f32 = (pu.0 - mu.0) / du_step;
            let j10: f32 = (pu.1 - mu.1) / du_step;
            let j01: f32 = (pv.0 - mv.0) / dv_step;
            let j11: f32 = (pv.1 - mv.1) / dv_step;
            let det: f32 = j00 * j11 - j01 * j10;
            if det.abs() < 1.0e-8 {
                break;
            }
            let inv_det: f32 = 1.0 / det;
            let step_u: f32 = (j11 * ex - j01 * ey) * inv_det;
            let step_v: f32 = (-j10 * ex + j00 * ey) * inv_det;
            u = (u + step_u.clamp(-0.25, 0.25)).clamp(0.0, 1.0);
            v = (v + step_v.clamp(-0.25, 0.25)).clamp(0.0, 1.0);
        }
        let check: (f32, f32) = eval_mesh_surface(u, v, c_usize, r_usize, control_points);
        let resid: f32 = (check.0 - dx).powi(2) + (check.1 - dy).powi(2);
        if resid <= 1.5 {
            Some((u * max_x, v * max_y))
        } else {
            None
        }
    };
    out_img
        .as_mut()
        .as_chunks_mut::<4>()
        .0
        .par_chunks_mut(w)
        .enumerate()
        .for_each(|(y, row): (usize, &mut [[f32; 4]])| {
            let dy: f32 = y as f32;
            for (x, slot) in row.iter_mut().enumerate() {
                if let Some((sx, sy)) = invert_pixel(x as f32, dy) {
                    *slot = sample_warped_rgba(src_px, w, h, sx, sy, filter);
                } else {
                    *slot = [0.0; 4];
                }
            }
        });
    if let (Some(src_m), Some(dst_m)) = (linked_mask.as_ref(), out_mask.as_mut()) {
        dst_m
            .par_chunks_exact_mut(w)
            .enumerate()
            .for_each(|(y, row): (usize, &mut [f32])| {
                let dy: f32 = y as f32;
                for (x, slot) in row.iter_mut().enumerate() {
                    *slot = invert_pixel(x as f32, dy).map_or(0.0, |(sx, sy): (f32, f32)| {
                        sample_warped_mask(src_m, w, h, sx, sy)
                    });
                }
            });
    }
    if let Some(new_mask) = out_mask {
        state.get_mut_layers()[active].set_mask(Some(Arc::from(new_mask)));
    }
    state.get_mut_layers()[active].set_image(Arc::new(out_img));
    Ok(())
}

/// Evaluates inverse Schaefer Rigid Moving Least Squares (MLS) deformation from `dst_pins -> src_pins`.
///
/// # Arguments
///
/// - `(f32, f32)` - Destination query pixel `(vx, vy)`.
/// - `&[WarpPin]` - Control pins `(src, dst)`.
/// - `f32` - Falloff stiffness exponent `alpha` in `0.5..=4.0`.
///
/// # Returns
///
/// - `(f32, f32)` - Mapped source coordinate `(sx, sy)`.
fn eval_rigid_mls_inverse(v: (f32, f32), pins: &[WarpPin], stiffness: f32) -> (f32, f32) {
    if pins.len() == 1 {
        let (src, dst): ((f32, f32), (f32, f32)) = pins[0];
        return (v.0 + (src.0 - dst.0), v.1 + (src.1 - dst.1));
    }
    let mut weights: [f64; MAX_PUPPET_PINS] = [0.0; MAX_PUPPET_PINS];
    let mut w_sum: f64 = 0.0;
    let mut px_sum: f64 = 0.0;
    let mut py_sum: f64 = 0.0;
    let mut qx_sum: f64 = 0.0;
    let mut qy_sum: f64 = 0.0;
    let exp: f64 = f64::from(stiffness);
    for (i, &(src, dst)) in pins.iter().enumerate() {
        let dx: f64 = f64::from(v.0 - dst.0);
        let dy: f64 = f64::from(v.1 - dst.1);
        let d2: f64 = dx * dx + dy * dy;
        if d2 < 1.0e-6 {
            return src;
        }
        let wt: f64 = 1.0 / d2.powf(exp);
        weights[i] = wt;
        w_sum += wt;
        px_sum += wt * f64::from(dst.0);
        py_sum += wt * f64::from(dst.1);
        qx_sum += wt * f64::from(src.0);
        qy_sum += wt * f64::from(src.1);
    }
    if w_sum <= 1.0e-18 {
        return v;
    }
    let inv_w: f64 = 1.0 / w_sum;
    let p_star_x: f64 = px_sum * inv_w;
    let p_star_y: f64 = py_sum * inv_w;
    let q_star_x: f64 = qx_sum * inv_w;
    let q_star_y: f64 = qy_sum * inv_w;
    let mut a: f64 = 0.0;
    let mut b: f64 = 0.0;
    for (i, &(src, dst)) in pins.iter().enumerate() {
        let wt: f64 = weights[i];
        let phx: f64 = f64::from(dst.0) - p_star_x;
        let phy: f64 = f64::from(dst.1) - p_star_y;
        let qhx: f64 = f64::from(src.0) - q_star_x;
        let qhy: f64 = f64::from(src.1) - q_star_y;
        a += wt * (phx * qhx + phy * qhy);
        b += wt * (phx * qhy - phy * qhx);
    }
    let mu: f64 = (a * a + b * b).sqrt();
    if mu <= 1.0e-12 {
        return (
            (q_star_x + (f64::from(v.0) - p_star_x)) as f32,
            (q_star_y + (f64::from(v.1) - p_star_y)) as f32,
        );
    }
    let cos_t: f64 = a / mu;
    let sin_t: f64 = b / mu;
    let dvx: f64 = f64::from(v.0) - p_star_x;
    let dvy: f64 = f64::from(v.1) - p_star_y;
    (
        (q_star_x + cos_t * dvx - sin_t * dvy) as f32,
        (q_star_y + sin_t * dvx + cos_t * dvy) as f32,
    )
}

/// Applies pin-driven Rigid Moving Least Squares Puppet Warp to the active layer and linked mask.
///
/// # Arguments
///
/// - `&mut State` - Target document state.
/// - `&[WarpPin]` - Control pins `(source_pos, target_pos)` (`1..=64`).
/// - `f32` - Deformation stiffness exponent in `0.5..=4.0`.
/// - `ResampleFilter` - Reconstruction kernel.
///
/// # Returns
///
/// - `Result<(), String>` - Completion status or validation error.
pub(crate) fn apply_puppet_warp(
    state: &mut State,
    pins: &[WarpPin],
    stiffness: f32,
    filter: ResampleFilter,
) -> Result<(), String> {
    let bad_pins: bool = pins.is_empty() || pins.len() > MAX_PUPPET_PINS;
    let bad_stiffness: bool = !stiffness.is_finite() || !(0.5..=4.0).contains(&stiffness);
    let bad_header: bool = bad_pins || bad_stiffness;
    let pins_finite: bool = pins.iter().all(|&(s, d): &WarpPin| {
        s.0.is_finite() && s.1.is_finite() && d.0.is_finite() && d.1.is_finite()
    });
    if bad_header || !pins_finite {
        return Err(ERROR_PUPPET_WARP_PARAM.to_owned());
    }
    let active: usize = state.get_active();
    if state.get_layers()[active].get_lock_pixels() {
        return Err(ERROR_PIXELS_LOCKED.to_owned());
    }
    let (w_u32, h_u32): (u32, u32) = state.dimensions();
    let w: usize = w_u32 as usize;
    let h: usize = h_u32 as usize;
    let src_img: Rgba32FImage = state.get_layers()[active].source_image().clone();
    let src_px: &[[f32; 4]] = src_img.as_raw().as_chunks::<4>().0;
    let linked_mask: Option<Arc<[f32]>> = state.get_layers()[active]
        .mask
        .as_ref()
        .filter(|_: &&Arc<[f32]>| state.get_layers()[active].get_mask_linked())
        .cloned();
    let mut out_img: Rgba32FImage = Rgba32FImage::new(w_u32, h_u32);
    out_img
        .as_mut()
        .as_chunks_mut::<4>()
        .0
        .par_chunks_mut(w)
        .enumerate()
        .for_each(|(y, row): (usize, &mut [[f32; 4]])| {
            let vy: f32 = y as f32;
            for (x, slot) in row.iter_mut().enumerate() {
                let (sx, sy): (f32, f32) = eval_rigid_mls_inverse((x as f32, vy), pins, stiffness);
                *slot = sample_warped_rgba(src_px, w, h, sx, sy, filter);
            }
        });
    if let Some(src_m) = linked_mask {
        let mut new_mask: Vec<f32> = vec![0.0; w * h];
        new_mask
            .par_chunks_exact_mut(w)
            .enumerate()
            .for_each(|(y, row): (usize, &mut [f32])| {
                let vy: f32 = y as f32;
                for (x, slot) in row.iter_mut().enumerate() {
                    let (sx, sy): (f32, f32) =
                        eval_rigid_mls_inverse((x as f32, vy), pins, stiffness);
                    *slot = sample_warped_mask(&src_m, w, h, sx, sy);
                }
            });
        state.get_mut_layers()[active].set_mask(Some(Arc::from(new_mask)));
    }
    state.get_mut_layers()[active].set_image(Arc::new(out_img));
    Ok(())
}
