use super::*;

/// Blend an RGBA color onto an existing RGBA8 pixel slice with source-over alpha.
///
/// # Arguments
///
/// - `&mut [u8]` - Destination RGBA8 buffer.
/// - `usize` - Image width in pixels.
/// - `usize` - Image height in pixels.
/// - `usize` - X pixel coordinate.
/// - `usize` - Y pixel coordinate.
/// - `[u8; 4]` - Foreground RGBA color.
fn blend_pixel(buf: &mut [u8], w: usize, h: usize, x: usize, y: usize, fg: [u8; 4]) {
    if x >= w || y >= h || fg[3] == 0 {
        return;
    }
    let idx: usize = (y * w + x) * 4;
    let a: u32 = u32::from(fg[3]);
    let inv: u32 = 255 - a;
    buf[idx] = ((u32::from(fg[0]) * a + u32::from(buf[idx]) * inv) / 255) as u8;
    buf[idx + 1] = ((u32::from(fg[1]) * a + u32::from(buf[idx + 1]) * inv) / 255) as u8;
    buf[idx + 2] = ((u32::from(fg[2]) * a + u32::from(buf[idx + 2]) * inv) / 255) as u8;
    buf[idx + 3] = 255;
}

/// Additively accumulate phosphor energy onto an existing RGBA8 pixel slice.
///
/// # Arguments
///
/// - `&mut [u8]` - Destination RGBA8 buffer.
/// - `usize` - Image width in pixels.
/// - `usize` - Image height in pixels.
/// - `usize` - X pixel coordinate.
/// - `usize` - Y pixel coordinate.
/// - `[u8; 3]` - Additive RGB contribution.
fn add_pixel(buf: &mut [u8], w: usize, h: usize, x: usize, y: usize, rgb: [u8; 3]) {
    if x >= w || y >= h {
        return;
    }
    let idx: usize = (y * w + x) * 4;
    buf[idx] = buf[idx].saturating_add(rgb[0]);
    buf[idx + 1] = buf[idx + 1].saturating_add(rgb[1]);
    buf[idx + 2] = buf[idx + 2].saturating_add(rgb[2]);
    buf[idx + 3] = 255;
}

/// Draw a crisp Bresenham line into an RGBA8 texture buffer.
///
/// # Arguments
///
/// - `&mut [u8]` - Destination RGBA8 buffer.
/// - `usize` - Image width in pixels.
/// - `usize` - Image height in pixels.
/// - `(i32, i32)` - Start pixel coordinate.
/// - `(i32, i32)` - End pixel coordinate.
/// - `[u8; 4]` - Line RGBA color.
fn draw_line_px(buf: &mut [u8], w: usize, h: usize, a: (i32, i32), b: (i32, i32), fg: [u8; 4]) {
    let mut x0: i32 = a.0;
    let mut y0: i32 = a.1;
    let dx: i32 = (b.0 - a.0).abs();
    let dy: i32 = -(b.1 - a.1).abs();
    let sx: i32 = if a.0 < b.0 { 1 } else { -1 };
    let sy: i32 = if a.1 < b.1 { 1 } else { -1 };
    let mut err: i32 = dx + dy;
    loop {
        if x0 >= 0 && y0 >= 0 {
            blend_pixel(buf, w, h, x0 as usize, y0 as usize, fg);
        }
        if x0 == b.0 && y0 == b.1 {
            break;
        }
        let e2: i32 = err * 2;
        if e2 >= dy {
            err += dy;
            x0 += sx;
        }
        if e2 <= dx {
            err += dx;
            y0 += sy;
        }
    }
}

/// Initialize a uniform dark broadcast scope canvas RGBA8 pixel buffer.
///
/// # Arguments
///
/// - `usize` - Texture width.
/// - `usize` - Texture height.
///
/// # Returns
///
/// - `Vec<u8>`: Filled RGBA8 buffer.
fn dark_scope_surface(w: usize, h: usize) -> Vec<u8> {
    let mut bytes: Vec<u8> = vec![0; w * h * 4];
    for px in bytes.as_chunks_mut::<4>().0 {
        px[0] = 15;
        px[1] = 18;
        px[2] = 24;
        px[3] = 255;
    }
    bytes
}

/// Pre-rasterize a 256x128 RGB + Luma log-scale broadcast histogram into one GPU texture.
///
/// # Arguments
///
/// - `&[[u32; 256]; 3]` - 256-bin R, G, B counts.
///
/// # Returns
///
/// - `ImageBuffer`: Ready-to-upload 256x128 RGBA8 histogram texture.
pub(crate) fn rasterize_histogram_texture(hist: &[[u32; 256]; 3]) -> ImageBuffer {
    let (w, h): (usize, usize) = (SCOPE_W, SCOPE_H);
    let mut bytes: Vec<u8> = dark_scope_surface(w, h);
    let grid: [u8; 4] = [140, 165, 190, 36];
    for step in 1..4 {
        let gy: usize = h * step / 4;
        let gx: usize = w * step / 4;
        for x in 0..w {
            blend_pixel(&mut bytes, w, h, x, gy, grid);
        }
        for y in 0..h {
            blend_pixel(&mut bytes, w, h, gx, y, grid);
        }
    }
    let peak: f32 = (*hist.iter().flatten().max().unwrap_or(&1) as f32)
        .max(1.0)
        .ln_1p();
    let tints: [[u8; 3]; 3] = [[210, 56, 52], [44, 196, 118], [52, 128, 225]];
    let rim: [[u8; 4]; 3] = [
        [255, 128, 118, 230],
        [98, 240, 174, 230],
        [114, 176, 255, 235],
    ];
    for x in 0..w {
        let bin_i: usize = (x * 255) / (w - 1);
        for (ch, (fill, top)) in tints.into_iter().zip(rim).enumerate() {
            let count: u32 = hist[ch][bin_i];
            let frac: f32 = (count as f32).ln_1p() / peak;
            let bar_h: usize = ((frac * (h.saturating_sub(4)) as f32).round() as usize).min(h - 1);
            if bar_h > 0 {
                let y_top: usize = h.saturating_sub(bar_h);
                for y in y_top..h {
                    add_pixel(
                        &mut bytes,
                        w,
                        h,
                        x,
                        y,
                        [fill[0] / 2, fill[1] / 2, fill[2] / 2],
                    );
                }
                blend_pixel(&mut bytes, w, h, x, y_top, top);
            }
        }
    }
    ImageBuffer::new(w as u32, h as u32, bytes)
}

/// Pre-rasterize a 256x128 IRE Luma Waveform scope into one GPU texture.
///
/// # Arguments
///
/// - `&ImageScopes` - Computed scope density grids.
///
/// # Returns
///
/// - `ImageBuffer`: Ready-to-upload 256x128 RGBA8 waveform texture.
pub(crate) fn rasterize_waveform_texture(scopes: &ImageScopes) -> ImageBuffer {
    let (w, h): (usize, usize) = (SCOPE_W, SCOPE_H);
    let mut bytes: Vec<u8> = dark_scope_surface(w, h);
    let grid: [u8; 4] = [140, 165, 190, 44];
    for step in 1..4 {
        let gy: usize = h * step / 4;
        for x in 0..w {
            blend_pixel(&mut bytes, w, h, x, gy, grid);
        }
    }
    let sw: usize = scopes.get_scope_width().max(1);
    let sh: usize = scopes.get_scope_height().max(1);
    let data: &[f32] = scopes.get_waveform();
    for y in 0..h {
        let sy: usize = (y * sh / h).min(sh - 1);
        let row_off: usize = sy * sw;
        for x in 0..w {
            let sx: usize = (x * sw / w).min(sw - 1);
            let v: f32 = data[row_off + sx];
            if v > 0.015 {
                let alpha: u8 = (v.powf(0.55) * 240.0).clamp(24.0, 255.0) as u8;
                blend_pixel(&mut bytes, w, h, x, y, [104, 240, 204, alpha]);
            }
        }
    }
    ImageBuffer::new(w as u32, h as u32, bytes)
}

/// Pre-rasterize a 256x128 3-column RGB Parade scope into one GPU texture.
///
/// # Arguments
///
/// - `&ImageScopes` - Computed scope density grids.
///
/// # Returns
///
/// - `ImageBuffer`: Ready-to-upload 256x128 RGBA8 parade texture.
pub(crate) fn rasterize_parade_texture(scopes: &ImageScopes) -> ImageBuffer {
    let (w, h): (usize, usize) = (SCOPE_W, SCOPE_H);
    let mut bytes: Vec<u8> = dark_scope_surface(w, h);
    let grid: [u8; 4] = [140, 165, 190, 44];
    for step in 1..4 {
        let gy: usize = h * step / 4;
        for x in 0..w {
            blend_pixel(&mut bytes, w, h, x, gy, grid);
        }
    }
    let sep: [u8; 4] = [140, 165, 190, 72];
    for k in 1..3 {
        let sx: usize = w * k / 3;
        for y in 0..h {
            blend_pixel(&mut bytes, w, h, sx, y, sep);
        }
    }
    let sw: usize = scopes.get_scope_width().max(1);
    let sh: usize = scopes.get_scope_height().max(1);
    let tints: [[u8; 3]; 3] = [[255, 108, 102], [96, 236, 154], [104, 168, 255]];
    for (ch, tint) in tints.into_iter().enumerate() {
        let x0: usize = w * ch / 3;
        let x1: usize = w * (ch + 1) / 3;
        let span: usize = (x1 - x0).max(1);
        let data: &[f32] = &scopes.get_parade()[ch];
        for y in 0..h {
            let sy: usize = (y * sh / h).min(sh - 1);
            let row_off: usize = sy * sw;
            for x in x0..x1 {
                let sx: usize = ((x - x0) * sw / span).min(sw - 1);
                let v: f32 = data[row_off + sx];
                if v > 0.015 {
                    let alpha: u8 = (v.powf(0.55) * 240.0).clamp(24.0, 255.0) as u8;
                    blend_pixel(&mut bytes, w, h, x, y, [tint[0], tint[1], tint[2], alpha]);
                }
            }
        }
    }
    ImageBuffer::new(w as u32, h as u32, bytes)
}

/// Pre-rasterize a 128x128 circular Cb/Cr Vectorscope into one GPU texture.
///
/// # Arguments
///
/// - `&ImageScopes` - Computed scope density grids.
///
/// # Returns
///
/// - `ImageBuffer`: Ready-to-upload 128x128 RGBA8 vectorscope texture.
pub(crate) fn rasterize_vectorscope_texture(scopes: &ImageScopes) -> ImageBuffer {
    let side: usize = SCOPE_VEC;
    let mut bytes: Vec<u8> = dark_scope_surface(side, side);
    let half: i32 = (side / 2) as i32;
    let rad: f32 = (side as f32) * 0.46;
    let axis: [u8; 4] = [140, 165, 190, 56];
    draw_line_px(
        &mut bytes,
        side,
        side,
        (4, half),
        (side as i32 - 5, half),
        axis,
    );
    draw_line_px(
        &mut bytes,
        side,
        side,
        (half, 4),
        (half, side as i32 - 5),
        axis,
    );
    draw_line_px(
        &mut bytes,
        side,
        side,
        (half, half),
        (half - (rad * 0.52) as i32, half - (rad * 0.85) as i32),
        [240, 178, 128, 130],
    );
    let ring_r: f32 = rad * 0.75;
    let ring_col: [u8; 4] = [140, 165, 190, 52];
    let mut prev: (i32, i32) = (half + ring_r.round() as i32, half);
    for seg in 1..=64 {
        let (s, c): (f32, f32) = (TAU * seg as f32 / 64.0).sin_cos();
        let next: (i32, i32) = (
            half + (ring_r * c).round() as i32,
            half + (ring_r * s).round() as i32,
        );
        draw_line_px(&mut bytes, side, side, prev, next, ring_col);
        prev = next;
    }
    let targets: [(f32, f32, [u8; 4]); 6] = [
        (-0.115, 0.500, [255, 96, 96, 190]),
        (0.385, 0.454, [240, 112, 240, 190]),
        (0.500, -0.046, [104, 168, 255, 190]),
        (0.115, -0.500, [96, 232, 232, 190]),
        (-0.385, -0.454, [96, 236, 154, 190]),
        (-0.500, 0.046, [246, 224, 96, 190]),
    ];
    for (cb_t, cr_t, col) in targets {
        let tx: i32 = half + (cb_t * side as f32 * 0.72).round() as i32;
        let ty: i32 = half - (cr_t * side as f32 * 0.72).round() as i32;
        for d in -2..=2 {
            if tx + d >= 0 && ty - 2 >= 0 {
                blend_pixel(
                    &mut bytes,
                    side,
                    side,
                    (tx + d) as usize,
                    (ty - 2) as usize,
                    col,
                );
            }
            if tx + d >= 0 && ty + 2 >= 0 {
                blend_pixel(
                    &mut bytes,
                    side,
                    side,
                    (tx + d) as usize,
                    (ty + 2) as usize,
                    col,
                );
            }
            if tx - 2 >= 0 && ty + d >= 0 {
                blend_pixel(
                    &mut bytes,
                    side,
                    side,
                    (tx - 2) as usize,
                    (ty + d) as usize,
                    col,
                );
            }
            if tx + 2 >= 0 && ty + d >= 0 {
                blend_pixel(
                    &mut bytes,
                    side,
                    side,
                    (tx + 2) as usize,
                    (ty + d) as usize,
                    col,
                );
            }
        }
    }
    let sz: usize = scopes.get_vectorscope_size().max(1);
    let data: &[f32] = scopes.get_vectorscope();
    for y in 0..side {
        let sy: usize = (y * sz / side).min(sz - 1);
        for x in 0..side {
            let sx: usize = (x * sz / side).min(sz - 1);
            let v: f32 = data[sy * sz + sx];
            if v > 0.015 {
                let cb: f32 = x as f32 / side as f32 - 0.5;
                let cr: f32 = 0.5 - y as f32 / side as f32;
                let r_ch: u8 = ((0.65 + cr * 1.4).clamp(0.15, 1.0) * 255.0) as u8;
                let b_ch: u8 = ((0.65 + cb * 1.7).clamp(0.15, 1.0) * 255.0) as u8;
                let g_ch: u8 = ((0.65 - 0.34 * cb - 0.71 * cr).clamp(0.15, 1.0) * 255.0) as u8;
                let alpha: u8 = (v.powf(0.5) * 245.0).clamp(32.0, 255.0) as u8;
                blend_pixel(&mut bytes, side, side, x, y, [r_ch, g_ch, b_ch, alpha]);
            }
        }
    }
    ImageBuffer::new(side as u32, side as u32, bytes)
}

/// Pre-rasterize the 11-zone exposure distribution bar into one GPU texture.
///
/// # Arguments
///
/// - `&ImageScopes` - Computed scope zone fractions.
///
/// # Returns
///
/// - `ImageBuffer`: Ready-to-upload 256x64 RGBA8 zones texture.
pub(crate) fn rasterize_zones_texture(scopes: &ImageScopes) -> ImageBuffer {
    let (w, h): (usize, usize) = (SCOPE_ZONES_W, SCOPE_ZONES_H);
    let mut bytes: Vec<u8> = dark_scope_surface(w, h);
    let zones: [f32; 11] = scopes.get_zones();
    let peak: f32 = zones.iter().copied().fold(0.01_f32, f32::max);
    let bottom_pad: usize = 4;
    let y_base: usize = h.saturating_sub(bottom_pad);
    let inner_w: usize = w.saturating_sub(6);
    for (i, &frac) in zones.iter().enumerate() {
        let x0: usize = 3 + (i * inner_w / 11) + 2;
        let x1: usize = 3 + (((i + 1) * inner_w) / 11).saturating_sub(2);
        let bar_h: usize = ((frac / peak * (y_base.saturating_sub(6)) as f32).round() as usize)
            .clamp(3, y_base.saturating_sub(2));
        let y0: usize = y_base.saturating_sub(bar_h);
        let tone: u8 = ((i as f32 / 10.0) * 225.0 + 25.0) as u8;
        for y in y0..y_base {
            for x in x0..x1 {
                blend_pixel(&mut bytes, w, h, x, y, [tone, tone, tone, 255]);
            }
        }
    }
    ImageBuffer::new(w as u32, h as u32, bytes)
}

/// Map CIE 1931 `(x, y)` chromaticity coordinates onto pixel `(px, py)` inside a square diagram.
///
/// # Arguments
///
/// - `f32` - CIE `x` coordinate (`0.0..=0.8`).
/// - `f32` - CIE `y` coordinate (`0.0..=0.9`).
/// - `usize` - Square texture dimension in pixels.
///
/// # Returns
///
/// - `(i32, i32)`: Pixel coordinates `(px, py)`.
fn cie_xy_to_px(x: f32, y: f32, side: usize) -> (i32, i32) {
    let pad: f32 = 8.0;
    let span: f32 = (side as f32 - pad * 2.0).max(8.0);
    let px: i32 = (pad + (x / 0.82).clamp(0.0, 1.0) * span).round() as i32;
    let py: i32 = (side as f32 - pad - (y / 0.90).clamp(0.0, 1.0) * span).round() as i32;
    (px, py)
}

/// Draw a closed chromaticity triangle onto the CIE 1931 diagram buffer.
///
/// # Arguments
///
/// - `&mut [u8]` - Destination RGBA8 buffer.
/// - `usize` - Square texture width and height.
/// - `[(f32, f32); 3]` - Triangle primary `(x, y)` vertices `(R, G, B)`.
/// - `[u8; 4]` - Stroke RGBA color.
fn draw_gamut_triangle(buf: &mut [u8], side: usize, tri: [(f32, f32); 3], col: [u8; 4]) {
    let pts: [(i32, i32); 3] = [
        cie_xy_to_px(tri[0].0, tri[0].1, side),
        cie_xy_to_px(tri[1].0, tri[1].1, side),
        cie_xy_to_px(tri[2].0, tri[2].1, side),
    ];
    draw_line_px(buf, side, side, pts[0], pts[1], col);
    draw_line_px(buf, side, side, pts[1], pts[2], col);
    draw_line_px(buf, side, side, pts[2], pts[0], col);
}

/// Test whether a point `(x, y)` lies inside the CIE 1931 spectral horseshoe polygon.
///
/// # Arguments
///
/// - `f32` - Candidate CIE `x`.
/// - `f32` - Candidate CIE `y`.
///
/// # Returns
///
/// - `bool`: True when `(x, y)` is inside the visible chromaticity locus.
fn inside_cie_locus(x: f32, y: f32) -> bool {
    let mut inside: bool = false;
    let mut prev: (f32, f32) = CIE_LOCUS_XY[CIE_LOCUS_XY.len() - 1];
    for &(xi, yi) in &CIE_LOCUS_XY {
        let (xj, yj): (f32, f32) = prev;
        let crosses: bool = (yi > y) != (yj > y);
        if crosses
            && x < (xj - xi) * (y - yi) / ((yj - yi).abs().max(1e-6) * (yj - yi).signum()) + xi
        {
            inside = !inside;
        }
        prev = (xi, yi);
    }
    inside
}

/// Pre-rasterize a 160x160 CIE 1931 xy Chromaticity Gamut Diagram with sRGB, Display-P3, and Rec.2020 triangles.
///
/// # Arguments
///
/// - `&Rgba32FImage` - Linear RGB composite sampled for live chromaticity scatter.
///
/// # Returns
///
/// - `ImageBuffer`: Ready-to-upload 160x160 RGBA8 CIE 1931 diagram texture.
pub(crate) fn rasterize_cie1931_texture(rendered: &Rgba32FImage) -> ImageBuffer {
    let side: usize = SCOPE_CIE_SIZE;
    let mut bytes: Vec<u8> = dark_scope_surface(side, side);
    let pad: f32 = 8.0;
    let span: f32 = (side as f32 - pad * 2.0).max(8.0);
    for py in 0..side {
        let y: f32 = ((side as f32 - pad - py as f32) / span) * 0.90;
        for px in 0..side {
            let x: f32 = ((px as f32 - pad) / span) * 0.82;
            if x >= 0.0 && y > 0.002 && x + y <= 1.0 && inside_cie_locus(x, y) {
                let z: f32 = (1.0 - x - y).max(0.0);
                let cx: f32 = x / y;
                let cz: f32 = z / y;
                let r: f32 = 3.2406 * cx - 1.5372 - 0.4986 * cz;
                let g: f32 = -0.9689 * cx + 1.8758 + 0.0415 * cz;
                let b: f32 = 0.0557 * cx - 0.2040 + 1.0570 * cz;
                let peak: f32 = r.max(g).max(b).max(1e-4);
                let [sr, sg, sb]: [u8; 3] = Develop::display_rgb([
                    (r / peak).max(0.0),
                    (g / peak).max(0.0),
                    (b / peak).max(0.0),
                ]);
                blend_pixel(&mut bytes, side, side, px, py, [sr, sg, sb, 64]);
            }
        }
    }
    let locus_col: [u8; 4] = [190, 210, 232, 185];
    for pair in CIE_LOCUS_XY.windows(2) {
        draw_line_px(
            &mut bytes,
            side,
            side,
            cie_xy_to_px(pair[0].0, pair[0].1, side),
            cie_xy_to_px(pair[1].0, pair[1].1, side),
            locus_col,
        );
    }
    draw_line_px(
        &mut bytes,
        side,
        side,
        cie_xy_to_px(
            CIE_LOCUS_XY[CIE_LOCUS_XY.len() - 1].0,
            CIE_LOCUS_XY[CIE_LOCUS_XY.len() - 1].1,
            side,
        ),
        cie_xy_to_px(CIE_LOCUS_XY[0].0, CIE_LOCUS_XY[0].1, side),
        locus_col,
    );
    draw_gamut_triangle(
        &mut bytes,
        side,
        [(0.708, 0.292), (0.170, 0.797), (0.131, 0.046)],
        [72, 206, 230, 150],
    );
    draw_gamut_triangle(
        &mut bytes,
        side,
        [(0.680, 0.320), (0.265, 0.690), (0.150, 0.060)],
        [244, 182, 72, 185],
    );
    draw_gamut_triangle(
        &mut bytes,
        side,
        [(0.640, 0.330), (0.300, 0.600), (0.150, 0.060)],
        [244, 248, 252, 225],
    );
    let (dw, dh): (u32, u32) = rendered.dimensions();
    let step: u32 = ((dw.max(dh)) / 180).max(1);
    let mut hits: Vec<u32> = vec![0u32; side * side];
    let mut max_hit: u32 = 1;
    let mut y: u32 = 0;
    while y < dh {
        let mut x: u32 = 0;
        while x < dw {
            let p: [f32; 4] = rendered.get_pixel(x, y).0;
            if p[3] > 0.02 {
                let r: f32 = p[0].max(0.0);
                let g: f32 = p[1].max(0.0);
                let b: f32 = p[2].max(0.0);
                let big_x: f32 = 0.4124564 * r + 0.3575761 * g + 0.1804375 * b;
                let big_y: f32 = 0.2126729 * r + 0.7151522 * g + 0.0721750 * b;
                let big_z: f32 = 0.0193339 * r + 0.119_192 * g + 0.9503041 * b;
                let sum: f32 = big_x + big_y + big_z;
                if sum > 1e-4 {
                    let (px, py): (i32, i32) = cie_xy_to_px(big_x / sum, big_y / sum, side);
                    if px >= 0 && py >= 0 && (px as usize) < side && (py as usize) < side {
                        let slot: usize = py as usize * side + px as usize;
                        hits[slot] = hits[slot].saturating_add(1);
                        if hits[slot] > max_hit {
                            max_hit = hits[slot];
                        }
                    }
                }
            }
            x = x.saturating_add(step);
        }
        y = y.saturating_add(step);
    }
    let norm: f32 = (max_hit as f32).ln_1p().max(1.0);
    for py in 0..side {
        for px in 0..side {
            let count: u32 = hits[py * side + px];
            if count > 0 {
                let intensity: f32 = ((count as f32).ln_1p() / norm).clamp(0.2, 1.0);
                let alpha: u8 = (intensity * 245.0) as u8;
                blend_pixel(&mut bytes, side, side, px, py, [255, 250, 224, alpha]);
            }
        }
    }
    let d65: (i32, i32) = cie_xy_to_px(0.3127, 0.3290, side);
    draw_line_px(
        &mut bytes,
        side,
        side,
        (d65.0 - 3, d65.1),
        (d65.0 + 3, d65.1),
        [110, 231, 216, 240],
    );
    draw_line_px(
        &mut bytes,
        side,
        side,
        (d65.0, d65.1 - 3),
        (d65.0, d65.1 + 3),
        [110, 231, 216, 240],
    );
    ImageBuffer::new(side as u32, side as u32, bytes)
}

/// Pre-rasterize a viewport diagnostic overlay (`FalseColorIre`, `Zebra`, `FocusPeaking`, `GamutWarning`).
///
/// # Arguments
///
/// - `&Rgba32FImage` - Linear RGBA32F composite image.
/// - `DiagnosticOverlay` - Requested broadcast diagnostic mode.
///
/// # Returns
///
/// - `Option<ImageBuffer>`: Ready-to-upload diagnostic overlay texture, or `None` when disabled.
pub(crate) fn rasterize_diagnostic_texture(
    rendered: &Rgba32FImage,
    mode: DiagnosticOverlay,
) -> Option<ImageBuffer> {
    if mode == DiagnosticOverlay::None {
        return None;
    }
    let (dw, dh): (u32, u32) = rendered.dimensions();
    if dw == 0 || dh == 0 {
        return None;
    }
    let scale: f32 = (512.0 / dw.max(dh) as f32).min(1.0);
    let rw: u32 = ((dw as f32 * scale).round() as u32).max(1);
    let rh: u32 = ((dh as f32 * scale).round() as u32).max(1);
    let mut out: Vec<u8> = vec![0u8; (rw * rh * 4) as usize];
    let sample: &dyn Fn(u32, u32) -> [f32; 4] = &|x: u32, y: u32| -> [f32; 4] {
        let sx: u32 =
            ((u64::from(x) * u64::from(dw)) / u64::from(rw)).min(u64::from(dw - 1)) as u32;
        let sy: u32 =
            ((u64::from(y) * u64::from(dh)) / u64::from(rh)).min(u64::from(dh - 1)) as u32;
        rendered.get_pixel(sx, sy).0
    };
    let luma: fn([f32; 4]) -> f32 =
        |p: [f32; 4]| -> f32 { 0.2126 * p[0] + 0.7152 * p[1] + 0.0722 * p[2] };
    for y in 0..rh {
        for x in 0..rw {
            let p: [f32; 4] = sample(x, y);
            let idx: usize = ((y * rw + x) * 4) as usize;
            match mode {
                DiagnosticOverlay::None => {}
                DiagnosticOverlay::FalseColorIre => {
                    let y_lin: f32 = luma(p).max(0.0);
                    let ire: f32 = (y_lin.powf(1.0 / 2.2) * 100.0).clamp(0.0, 108.0);
                    let rgba: [u8; 4] = if ire < 2.5 {
                        [76, 29, 149, 235]
                    } else if ire < 10.0 {
                        [29, 78, 216, 225]
                    } else if ire < 20.0 {
                        [6, 182, 212, 215]
                    } else if (38.0..=42.5).contains(&ire) {
                        [34, 197, 94, 225]
                    } else if (52.0..=58.0).contains(&ire) {
                        [244, 114, 182, 220]
                    } else if ire >= 94.0 {
                        [239, 68, 68, 240]
                    } else if ire >= 80.0 {
                        [234, 179, 8, 230]
                    } else {
                        let g: u8 = ((ire / 100.0).clamp(0.0, 1.0) * 215.0) as u8;
                        [g, g, g, 195]
                    };
                    out[idx..idx + 4].copy_from_slice(&rgba);
                }
                DiagnosticOverlay::Zebra => {
                    let peak: f32 = p[0].max(p[1]).max(p[2]);
                    let floor: f32 = p[0].min(p[1]).min(p[2]);
                    if peak >= 0.98 || floor <= 0.002 {
                        let stripe: bool = ((x + y) / 4).is_multiple_of(2);
                        let rgba: [u8; 4] = if peak >= 0.98 {
                            if stripe {
                                [250, 204, 21, 225]
                            } else {
                                [15, 18, 24, 210]
                            }
                        } else if stripe {
                            [56, 189, 248, 215]
                        } else {
                            [15, 18, 24, 200]
                        };
                        out[idx..idx + 4].copy_from_slice(&rgba);
                    }
                }
                DiagnosticOverlay::FocusPeaking => {
                    let xm: u32 = x.saturating_sub(1);
                    let xp: u32 = (x + 1).min(rw - 1);
                    let ym: u32 = y.saturating_sub(1);
                    let yp: u32 = (y + 1).min(rh - 1);
                    let gx: f32 = luma(sample(xp, y)) - luma(sample(xm, y));
                    let gy: f32 = luma(sample(x, yp)) - luma(sample(x, ym));
                    let mag: f32 = gx.abs() + gy.abs();
                    if mag > 0.14 {
                        let a: u8 = ((mag * 360.0).clamp(96.0, 240.0)) as u8;
                        out[idx..idx + 4].copy_from_slice(&[34, 211, 238, a]);
                    }
                }
                DiagnosticOverlay::GamutWarning => {
                    let out_gamut: bool = p[0] < 0.0
                        || p[1] < 0.0
                        || p[2] < 0.0
                        || p[0] > 1.0
                        || p[1] > 1.0
                        || p[2] > 1.0;
                    if out_gamut {
                        out[idx..idx + 4].copy_from_slice(&[236, 72, 153, 215]);
                    }
                }
            }
        }
    }
    Some(ImageBuffer::new(rw, rh, out))
}

/// Recompute the active viewport diagnostic overlay texture asynchronously off the UI thread.
///
/// # Arguments
///
/// - `Desk` - Active editor signals.
pub(crate) fn refresh_diagnostic_overlay(d: Desk) {
    let mode: DiagnosticOverlay = d.extras.diag_overlay.get_untracked();
    if mode == DiagnosticOverlay::None {
        let _: bool = d.extras.diag_texture.set(None);
        return;
    }
    let Some(snap) = d.shot.try_get_untracked() else {
        return;
    };
    run_background_task(
        d.extras.diag_epoch,
        move || {
            let rendered: Rgba32FImage = snap.doc.render();
            Ok(rasterize_diagnostic_texture(&rendered, mode))
        },
        move |tex: Option<ImageBuffer>| {
            let _: bool = d.extras.diag_texture.set(tex);
            d.message(i18n::t_untracked(d, i18n::L_DIAG_READY));
        },
        move |err: String| d.message(&err),
    );
}

/// Toggle or switch the active viewport diagnostic overlay mode.
///
/// # Arguments
///
/// - `Desk` - Active editor signals.
/// - `DiagnosticOverlay` - Target diagnostic mode (clicking active mode turns it off).
pub(crate) fn toggle_diagnostic_overlay(d: Desk, mode: DiagnosticOverlay) {
    let next: DiagnosticOverlay = if d.extras.diag_overlay.get_untracked() == mode {
        DiagnosticOverlay::None
    } else {
        mode
    };
    let _: bool = d.extras.diag_overlay.set(next);
    refresh_diagnostic_overlay(d);
}

/// Rasterize all six broadcast scope GPU textures on a background worker thread.
///
/// # Arguments
///
/// - `&[[u32; 256]; 3]` - RGB histogram bins.
/// - `&ImageScopes` - Computed broadcast scopes.
/// - `&Rgba32FImage` - Linear composite for CIE 1931 chromaticity plotting.
///
/// # Returns
///
/// - `ScopeTextures`: Complete set of pre-rasterized textures.
pub(crate) fn rasterize_all_scopes(
    hist: &[[u32; 256]; 3],
    scopes: &ImageScopes,
    rendered: &Rgba32FImage,
) -> ScopeTextures {
    ScopeTextures {
        histogram: rasterize_histogram_texture(hist),
        waveform: rasterize_waveform_texture(scopes),
        parade: rasterize_parade_texture(scopes),
        vectorscope: rasterize_vectorscope_texture(scopes),
        zones: rasterize_zones_texture(scopes),
        cie_1931: rasterize_cie1931_texture(rendered),
    }
}

/// Computes multi-dimensional broadcast scopes and GPU textures asynchronously off the UI thread.
///
/// # Arguments
///
/// - `Desk` - Active editor signals.
pub(crate) fn refresh_scopes(d: Desk) {
    if d.extras.workspace.get_untracked() == WorkspaceMode::VideoStudio {
        refresh_video_scopes(d);
        return;
    }
    let Some(snap) = d.shot.try_get_untracked() else {
        return;
    };
    run_background_task(
        d.extras.scopes_epoch,
        move || {
            let rendered: Rgba32FImage = snap.doc.render();
            let scopes: ImageScopes =
                Develop::compute_scopes(&rendered, SCOPE_W, SCOPE_H, SCOPE_VEC);
            let textures: ScopeTextures = rasterize_all_scopes(&snap.hist, &scopes, &rendered);
            Ok((Arc::new(scopes), Arc::new(textures)))
        },
        move |(scopes, textures): (Arc<ImageScopes>, Arc<ScopeTextures>)| {
            d.extras.scopes.set(Some(scopes));
            d.extras.scope_textures.set(Some(textures));
            d.message(i18n::t_untracked(d, i18n::L_SCOPES_READY));
        },
        move |err: String| d.message(&err),
    );
}

/// Computes broadcast scopes and GPU textures for the active Video Studio playhead off the UI thread.
///
/// # Arguments
///
/// - `Desk` - Active editor signals.
pub(crate) fn refresh_video_scopes(d: Desk) {
    let mut vs: VideoSession = d.extras.video.get_untracked();
    let t: f64 = vs.get_project().get_playhead_sec();
    run_background_task(
        d.extras.scopes_epoch,
        move || {
            let frame: Rgba32FImage = vs.render_frame_at(t)?;
            let hist: [[u32; 256]; 3] = Develop::visible_histogram(&frame);
            let scopes: ImageScopes = Develop::compute_scopes(&frame, SCOPE_W, SCOPE_H, SCOPE_VEC);
            let textures: ScopeTextures = rasterize_all_scopes(&hist, &scopes, &frame);
            Ok((Arc::new(scopes), Arc::new(textures)))
        },
        move |(scopes, textures): (Arc<ImageScopes>, Arc<ScopeTextures>)| {
            d.extras.scopes.set(Some(scopes));
            d.extras.scope_textures.set(Some(textures));
            d.message(i18n::t_untracked(d, i18n::L_SCOPES_READY));
        },
        move |err: String| d.message(&err),
    );
}

/// Runs photometric star FWHM/HFR/eccentricity diagnostics on the active layer off the UI thread.
///
/// # Arguments
///
/// - `Desk` - Active editor signals.
pub(crate) fn run_star_diagnostics(d: Desk) {
    let Some(snap) = d.shot.try_get_untracked() else {
        return;
    };
    run_cancellable_job(
        d,
        i18n::t_untracked(d, i18n::L_SCOPES_STARS),
        move |_cancel: Arc<AtomicBool>| {
            let report: StarFieldReport = Astro::measure_stars(snap.doc.active_image(), 4.5)?;
            Ok(Arc::new(report))
        },
        move |report: Arc<StarFieldReport>| {
            d.extras.stars_report.set(Some(report));
            d.message(i18n::t_untracked(d, i18n::L_STARS_DIAG_READY));
        },
    );
}

/// Formats full multi-space color telemetry rows for a [`ColorSample`].
///
/// # Arguments
///
/// - `ColorSample` - Sampled color telemetry across all color spaces.
///
/// # Returns
///
/// - `Vec<NodeId>`: Display rows covering sRGB8/16, HSL, HSV, Lab, OKLab, CMYK and EV.
pub(crate) fn color_sample_rows(sample: ColorSample) -> Vec<NodeId> {
    let [r8, g8, b8, _]: [u8; 4] = sample.get_srgb8();
    let [r16, g16, b16, _]: [u16; 4] = sample.get_srgb16();
    let [hh, hs, hl]: [f32; 3] = sample.get_hsl();
    let [vh, vs, vv]: [f32; 3] = sample.get_hsv();
    let [ll, la, lb]: [f32; 3] = sample.get_lab();
    let [ol, oa, ob]: [f32; 3] = sample.get_oklab();
    let [cc, cm, cy, ck]: [f32; 4] = sample.get_cmyk();
    vec![
        scope_metric(LABEL_SRGB8, &format!("{r8} · {g8} · {b8}")),
        scope_metric(LABEL_SRGB16, &format!("{r16} · {g16} · {b16}")),
        scope_metric(
            LABEL_HSL,
            &format!("{hh:.1}° · {:.1}% · {:.1}%", hs * 100.0, hl * 100.0),
        ),
        scope_metric(
            LABEL_HSV,
            &format!("{vh:.1}° · {:.1}% · {:.1}%", vs * 100.0, vv * 100.0),
        ),
        scope_metric(LABEL_LAB, &format!("L {ll:.1} · a {la:+.1} · b {lb:+.1}")),
        scope_metric(LABEL_OKLAB, &format!("L {ol:.3} · a {oa:+.3} · b {ob:+.3}")),
        scope_metric(
            LABEL_CMYK,
            &format!(
                "{:.0}% · {:.0}% · {:.0}% · {:.0}%",
                cc * 100.0,
                cm * 100.0,
                cy * 100.0,
                ck * 100.0
            ),
        ),
        scope_metric(
            LABEL_LUMA_EV,
            &format!(
                "Y {:.4} · {:+.2} EV",
                sample.get_luminance(),
                sample.get_ev_vs_gray().unwrap_or(0.0)
            ),
        ),
    ]
}

/// Renders the standalone Broadcast Scopes & Multi-Dimensional Telemetry workspace panel.
///
/// # Arguments
///
/// - `Desk` - Active editor signals.
///
/// # Returns
///
/// - `Vec<NodeId>`: Visual texture scopes, percentiles, 11-zone bar, probe and star diagnostics.
pub(crate) fn scopes_workspace_panel(d: Desk) -> Vec<NodeId> {
    if d.extras.scope_textures.get_untracked().is_none() {
        refresh_scopes(d);
    }
    let header_and_controls: NodeId = dynamic(move || {
        let loc: StudioLocale = d.extras.locale.get();
        let active: DiagnosticOverlay = d.extras.diag_overlay.get();
        vec![
            title(i18n::tr(loc, i18n::L_SCOPES_HDR)),
            equal_row(vec![
                button(i18n::tr(loc, i18n::L_PHOTO), false, move || {
                    d.extras.workspace.set(WorkspaceMode::Photo);
                }),
                button(i18n::tr(loc, i18n::L_SCOPES_REF), true, move || {
                    refresh_scopes(d);
                }),
                button(i18n::tr(loc, i18n::L_SCOPES_STARS), false, move || {
                    run_star_diagnostics(d);
                }),
            ]),
            equal_row(vec![
                button(
                    i18n::tr(loc, i18n::L_DIAG_OFF),
                    active == DiagnosticOverlay::None,
                    move || {
                        toggle_diagnostic_overlay(d, DiagnosticOverlay::None);
                    },
                ),
                button(
                    i18n::tr(loc, i18n::L_DIAG_IRE),
                    active == DiagnosticOverlay::FalseColorIre,
                    move || toggle_diagnostic_overlay(d, DiagnosticOverlay::FalseColorIre),
                ),
                button(
                    i18n::tr(loc, i18n::L_DIAG_ZEBRA),
                    active == DiagnosticOverlay::Zebra,
                    move || toggle_diagnostic_overlay(d, DiagnosticOverlay::Zebra),
                ),
                button(
                    i18n::tr(loc, i18n::L_DIAG_PEAK),
                    active == DiagnosticOverlay::FocusPeaking,
                    move || toggle_diagnostic_overlay(d, DiagnosticOverlay::FocusPeaking),
                ),
                button(
                    i18n::tr(loc, i18n::L_DIAG_GAMUT),
                    active == DiagnosticOverlay::GamutWarning,
                    move || toggle_diagnostic_overlay(d, DiagnosticOverlay::GamutWarning),
                ),
            ]),
        ]
    });
    let body: NodeId = dynamic(move || {
        let loc: StudioLocale = d.extras.locale.get();
        let mut nodes: Vec<NodeId> = Vec::new();
        if let Some(scopes) = d.extras.scopes.get() {
            let p: [f32; 7] = scopes.get_percentiles_luma();
            let lr: LinearRange = scopes.get_linear_range();
            nodes.push(title(i18n::tr(loc, i18n::L_TELEMETRY_HDR)));
            if let Some(snap) = d.shot.try_get() {
                let (dw, dh): (u32, u32) = snap.doc.active_image().dimensions();
                let dim_val: String = if loc == StudioLocale::En {
                    format!(
                        "{dw}×{dh} ({:.1}MP) · {}L",
                        f64::from(dw) * f64::from(dh) / 1e6,
                        snap.doc.layers().len()
                    )
                } else {
                    format!(
                        "{dw}×{dh} ({:.1}MP) · {} 层",
                        f64::from(dw) * f64::from(dh) / 1e6,
                        snap.doc.layers().len()
                    )
                };
                nodes.push(scope_metric(i18n::tr(loc, i18n::L_DOC_DIM), &dim_val));
            }
            nodes.extend([
                scope_metric(
                    i18n::tr(loc, i18n::L_DR_EV),
                    &format!("{:.2} EV", scopes.get_dynamic_range_ev()),
                ),
                scope_metric(
                    LABEL_PERCENTILES,
                    &format!("{:.3} / {:.3} / {:.3}", p[0], p[3], p[6]),
                ),
                scope_metric(
                    i18n::tr(loc, i18n::L_CHROMA_HUE),
                    &format!(
                        "{:.1}% · {:.0}°",
                        scopes.get_mean_chroma() * 100.0,
                        scopes.get_dominant_hue_deg()
                    ),
                ),
                scope_metric(
                    i18n::tr(loc, i18n::L_HDR_CLIP),
                    &format!("{} / {} px", lr.get_shadows(), lr.get_highlights()),
                ),
                title(i18n::tr(loc, i18n::L_WAVEFORM_HDR)),
                waveform_canvas(d, 64.0),
                title(i18n::tr(loc, i18n::L_PARADE_HDR)),
                parade_canvas(d, 64.0),
                dual_square_scopes(d, loc),
                title(i18n::tr(loc, i18n::L_ZONES_HDR)),
                zones_canvas(d, 42.0),
            ]);
        } else {
            nodes.push(label(i18n::tr(loc, i18n::L_SCOPES_EMPTY_MSG)));
        }
        if let Some((x, y)) = d.probe.get()
            && let Some(snap) = d.shot.try_get()
        {
            let pixel: [f32; 4] = snap
                .doc
                .sample_composite(x, y)
                .unwrap_or_else(|| snap.doc.active_image().get_pixel(x, y).0);
            let sample: ColorSample = ColorSample::from_linear(pixel);
            nodes.push(title(i18n::tr(loc, i18n::L_PROBE_HDR)));
            nodes.extend(color_sample_rows(sample));
        }
        if let Some(stars) = d.extras.stars_report.get() {
            nodes.extend([
                title(i18n::tr(loc, i18n::L_STAR_HDR)),
                scope_metric(
                    i18n::tr(loc, i18n::L_STAR_COUNT),
                    &stars.get_count().to_string(),
                ),
                scope_metric(
                    i18n::tr(loc, i18n::L_STAR_FWHM),
                    &format!(
                        "{:.2} px / {:.2} px",
                        stars.get_median_fwhm(),
                        stars.get_median_hfr()
                    ),
                ),
                scope_metric(
                    i18n::tr(loc, i18n::L_STAR_ECC),
                    &format!(
                        "{:.3} / {:.5}",
                        stars.get_median_eccentricity(),
                        stars.get_sky_noise()
                    ),
                ),
            ]);
        }
        nodes
    });
    vec![header_and_controls, histogram_canvas(d, 54.0), body]
}

/// Renders the compact horizontal dockable broadcast scopes drawer beneath the main viewport.
///
/// # Arguments
///
/// - `Desk` - Active editor signals.
///
/// # Returns
///
/// - `NodeId`: Dockable multi-scope horizontal strip.
pub(crate) fn dockable_scopes_drawer(d: Desk) -> NodeId {
    if d.extras.scope_textures.get_untracked().is_none() {
        refresh_scopes(d);
    }
    let loc: StudioLocale = d.extras.locale.get_untracked();
    let card_style: Style = style! {
        Flex::Direction(FlexDirection::Column)
        Flex::Grow(FlexFactor::One)
        Flex::Basis(Length::Number(0.0))
        Width::Min(Length::Number(0.0))
        Space::Gap(Length::Number(3.0))
    };
    let hist_card: NodeId = view! { column{style:card_style {label(i18n::tr(loc, i18n::L_DOCK_HIST))} {histogram_canvas(d, 88.0)}} };
    let wave_card: NodeId = view! { column{style:card_style {label(i18n::tr(loc, i18n::L_DOCK_WAVE))} {waveform_canvas(d, 88.0)}} };
    let parade_card: NodeId = view! { column{style:card_style {label(i18n::tr(loc, i18n::L_DOCK_PARADE))} {parade_canvas(d, 88.0)}} };
    let vec_card: NodeId = view! { column{style:card_style {label(i18n::tr(loc, i18n::L_DOCK_VEC))} {vectorscope_canvas(d, 88.0)}} };
    let strip_style: Style = style! {
        Flex::Direction(FlexDirection::Row)
        Flex::AlignItems(AlignItems::Stretch)
        Flex::Shrink(FlexFactor::Number(0.0))
        Width::Size(Length::Percent(100.0))
        Space::Gap(Length::Number(6.0))
        Space::Padding(Edges::all(6.0))
        Paint::Background(panel_bg(d.extras.studio_theme.get_untracked(), theme()))
        Paint::Radius(Length::Number(6.0))
        Layout::Overflow(Overflow::Hidden)
    };
    let strip: NodeId =
        view! { row{style:strip_style {hist_card} {wave_card} {parade_card} {vec_card}} };
    Context::current().bind_style(strip, move || {
        let preset: StudioTheme = d.extras.studio_theme.get();
        let tok: ThemeTokens = live_theme();
        style! {
            strip_style
            Paint::Background(panel_bg(preset, tok))
            Paint::Border(Border::new(1.0, tok.get_palette().get_border()))
        }
    });
    Context::current().get_scene().with_write(
        |tree: &mut SceneTree| UiThemeState::mark_owned(tree, &[strip]),
        (),
    );
    strip
}

/// Mount a single GPU-texture scope canvas reading one field from `ScopeTextures`.
///
/// # Arguments
///
/// - `Desk` - Active editor signals.
/// - `f32` - Logical canvas height.
/// - `bool` - True to center a 1:1 square viewport inside the canvas bounds.
/// - `F` - Texture selector closure.
///
/// # Returns
///
/// - `NodeId`: Single-image retained canvas node.
fn texture_scope_canvas<F>(d: Desk, height: f32, preserve_square: bool, select: F) -> NodeId
where
    F: Fn(&ScopeTextures) -> ImageBuffer + 'static,
{
    let painter = move |b: Rect, list: &mut DisplayList| {
        if b.get_width() < 4.0 || b.get_height() < 4.0 {
            return;
        }
        if let Some(textures) = d.extras.scope_textures.get_untracked() {
            let buffer: ImageBuffer = select(&textures);
            let target: Rect = if preserve_square {
                let side: f32 = b.get_width().min(b.get_height());
                Rect::new(
                    b.get_x() + (b.get_width() - side) * 0.5,
                    b.get_y() + (b.get_height() - side) * 0.5,
                    side,
                    side,
                )
            } else {
                b
            };
            list.push(DrawCommand::PushClip(b));
            list.push(DrawCommand::Image {
                rect: target,
                buffer,
                radius: CornerRadius::all(3.0),
                opacity: 1.0,
            });
            list.push(DrawCommand::PopClip);
        }
    };
    let style: Style = scope_canvas_style(height);
    let node: NodeId = Context::current().canvas(style, painter);
    canvas::watch(node, move || {
        let _: Option<Arc<ScopeTextures>> = d.extras.scope_textures.get();
    });
    node
}

/// Renders the texture-backed RGB Histogram scope canvas (1 `DrawCommand::Image`).
///
/// # Arguments
///
/// - `Desk` - Active editor signals.
/// - `f32` - Height in logical pixels.
///
/// # Returns
///
/// - `NodeId`: Retained canvas node.
pub(crate) fn histogram_canvas(d: Desk, height: f32) -> NodeId {
    let painter = move |b: Rect, list: &mut DisplayList| {
        if b.get_width() < 4.0 || b.get_height() < 4.0 {
            return;
        }
        let buffer: Option<ImageBuffer> = d
            .extras
            .scope_textures
            .get_untracked()
            .map(|t: Arc<ScopeTextures>| t.get_histogram().clone())
            .or_else(|| {
                d.shot
                    .try_get_untracked()
                    .map(|s: Arc<Snapshot>| s.hist_texture.clone())
            });
        if let Some(buffer) = buffer {
            list.push(DrawCommand::PushClip(b));
            list.push(DrawCommand::Image {
                rect: b,
                buffer,
                radius: CornerRadius::all(3.0),
                opacity: 1.0,
            });
            list.push(DrawCommand::PopClip);
        }
    };
    let style: Style = scope_canvas_style(height);
    let node: NodeId = Context::current().canvas(style, painter);
    canvas::watch(node, move || {
        let _: Option<Arc<ScopeTextures>> = d.extras.scope_textures.get();
        let _: Option<Arc<Snapshot>> = d.shot.try_get();
    });
    node
}

/// Renders the texture-backed Luma Waveform scope canvas (1 `DrawCommand::Image`).
///
/// # Arguments
///
/// - `Desk` - Active editor signals.
/// - `f32` - Height in logical pixels.
///
/// # Returns
///
/// - `NodeId`: Retained canvas node.
pub(crate) fn waveform_canvas(d: Desk, height: f32) -> NodeId {
    texture_scope_canvas(d, height, false, |t: &ScopeTextures| {
        t.get_waveform().clone()
    })
}

/// Renders the texture-backed 3-column RGB Parade scope canvas (1 `DrawCommand::Image`).
///
/// # Arguments
///
/// - `Desk` - Active editor signals.
/// - `f32` - Height in logical pixels.
///
/// # Returns
///
/// - `NodeId`: Retained canvas node.
pub(crate) fn parade_canvas(d: Desk, height: f32) -> NodeId {
    texture_scope_canvas(d, height, false, |t: &ScopeTextures| t.get_parade().clone())
}

/// Renders the texture-backed circular Cb/Cr Vectorscope canvas (1 `DrawCommand::Image`).
///
/// # Arguments
///
/// - `Desk` - Active editor signals.
/// - `f32` - Height in logical pixels.
///
/// # Returns
///
/// - `NodeId`: Retained canvas node.
pub(crate) fn vectorscope_canvas(d: Desk, height: f32) -> NodeId {
    texture_scope_canvas(d, height, true, |t: &ScopeTextures| {
        t.get_vectorscope().clone()
    })
}

/// Renders the texture-backed CIE 1931 xy Chromaticity Gamut Diagram canvas (1 `DrawCommand::Image`).
///
/// # Arguments
///
/// - `Desk` - Active editor signals.
/// - `f32` - Height in logical pixels.
///
/// # Returns
///
/// - `NodeId`: Retained canvas node.
pub(crate) fn cie1931_canvas(d: Desk, height: f32) -> NodeId {
    texture_scope_canvas(d, height, true, |t: &ScopeTextures| {
        t.get_cie_1931().clone()
    })
}

/// Mount Vectorscope and CIE 1931 Gamut Diagram side by side in one compact 1:1 square row.
///
/// # Arguments
///
/// - `Desk` - Active editor signals.
/// - `StudioLocale` - Active UI language.
///
/// # Returns
///
/// - `NodeId`: Side-by-side dual square scope container.
fn dual_square_scopes(d: Desk, loc: StudioLocale) -> NodeId {
    let col_style: Style = style! {
        Flex::Direction(FlexDirection::Column)
        Flex::Grow(FlexFactor::One)
        Flex::Basis(Length::Number(0.0))
        Width::Min(Length::Number(0.0))
        Space::Gap(Length::Number(3.0))
    };
    let left: NodeId = view! { column{style:col_style {title(i18n::tr(loc, i18n::L_VECTOR_HDR))} {vectorscope_canvas(d, 102.0)}} };
    let right: NodeId = view! { column{style:col_style {title(i18n::tr(loc, i18n::L_CIE_HDR))} {cie1931_canvas(d, 102.0)}} };
    row(vec![left, right])
}

/// Renders the texture-backed 11-Zone Exposure Distribution Bar (1 `DrawCommand::Image`).
///
/// # Arguments
///
/// - `Desk` - Active editor signals.
/// - `f32` - Height in logical pixels.
///
/// # Returns
///
/// - `NodeId`: Retained canvas node.
pub(crate) fn zones_canvas(d: Desk, height: f32) -> NodeId {
    texture_scope_canvas(d, height, false, |t: &ScopeTextures| t.get_zones().clone())
}

/// Builds consistent flat-bordered dark canvas styling for scope widgets.
///
/// # Arguments
///
/// - `f32` - Canvas height in logical pixels.
///
/// # Returns
///
/// - `Style`: Clipped flat scope container style.
fn scope_canvas_style(height: f32) -> Style {
    style! {
        Width::Size(Length::Percent(100.0))
        Height::Size(Length::Number(height))
        Paint::Background(Color::hex(0x0f1217))
        Paint::Radius(Length::Number(3.0))
        Layout::Overflow(Overflow::Hidden)
    }
}

/// Formats one key-value telemetry row for scopes panels.
///
/// # Arguments
///
/// - `&str` - Metric label.
/// - `&str` - Formatted value.
///
/// # Returns
///
/// - `NodeId`: Aligned row node.
fn scope_metric(key: &str, value: &str) -> NodeId {
    row(vec![label(key), spacer(), title(value)])
}
