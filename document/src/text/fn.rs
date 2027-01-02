use super::*;

/// Computes horizontal advance width for one Unicode codepoint at `font_size` and `tracking`.
///
/// # Arguments
///
/// - `u32` - Unicode scalar value.
/// - `f32` - Font size in pixels.
/// - `f32` - Additional tracking in pixels.
///
/// # Returns
///
/// - `f32` - Cell advance width in pixels.
fn glyph_advance(cp: u32, font_size: f32, tracking: f32) -> f32 {
    let base: f32 = if cp > 127 {
        font_size * 0.92
    } else if cp == CP_SPACE {
        font_size * 0.45
    } else if cp == CP_TAB {
        font_size * 1.8
    } else {
        font_size * GLYPH_ADVANCE_RATIO
    };
    (base + tracking).max(1.0)
}

/// Computes pixel width of a sequence of Unicode codepoints.
///
/// # Arguments
///
/// - `&[u32]` - Codepoints on one line.
/// - `f32` - Font size in pixels.
/// - `f32` - Tracking in pixels.
///
/// # Returns
///
/// - `f32` - Total horizontal span in pixels.
fn line_pixel_width(line: &[u32], font_size: f32, tracking: f32) -> f32 {
    let mut width: f32 = 0.0;
    for &cp in line {
        width += glyph_advance(cp, font_size, tracking);
    }
    if !line.is_empty() {
        width = (width - tracking).max(0.0);
    }
    width
}

/// Flushes an accumulated word buffer into the current wrapped text line.
///
/// # Arguments
///
/// - `&mut Vec<Vec<u32>>` - Completed wrapped lines.
/// - `&mut Vec<u32>` - Current line buffer.
/// - `&mut f32` - Current line pixel width.
/// - `&mut Vec<u32>` - Pending word codepoints.
/// - `&mut f32` - Pending word pixel width.
/// - `(f32, f32, Option<f32>)` - `(font_size, tracking, wrap_width)`.
fn flush_layout_word(
    out_lines: &mut Vec<Vec<u32>>,
    cur: &mut Vec<u32>,
    cw: &mut f32,
    wbuf: &mut Vec<u32>,
    ww: &mut f32,
    metrics: (f32, f32, Option<f32>),
) {
    if wbuf.is_empty() {
        return;
    }
    let (font_size, tracking, wrap_opt): (f32, f32, Option<f32>) = metrics;
    if let Some(limit) = wrap_opt {
        let space_w: f32 = if cur.is_empty() {
            0.0
        } else {
            glyph_advance(CP_SPACE, font_size, tracking)
        };
        if !cur.is_empty() && *cw + space_w + *ww > limit {
            out_lines.push(cur.clone());
            cur.clear();
            *cw = 0.0;
        } else if !cur.is_empty() {
            cur.push(CP_SPACE);
            *cw += space_w;
        }
        for &cp in wbuf.iter() {
            let adv: f32 = glyph_advance(cp, font_size, tracking);
            if !cur.is_empty() && *cw + adv > limit {
                out_lines.push(cur.clone());
                cur.clear();
                *cw = 0.0;
            }
            cur.push(cp);
            *cw += adv;
        }
    } else {
        if !cur.is_empty() {
            cur.push(CP_SPACE);
            *cw += glyph_advance(CP_SPACE, font_size, tracking);
        }
        cur.extend_from_slice(wbuf);
        *cw += *ww;
    }
    wbuf.clear();
    *ww = 0.0;
}

/// Breaks text into wrapped lines respecting explicit newlines and optional `wrap_width`.
///
/// # Arguments
///
/// - `&TextLayerData` - Text layout specification.
///
/// # Returns
///
/// - `Vec<Vec<u32>>` - Ordered lines of Unicode scalar values.
pub(crate) fn layout_text_lines(data: &TextLayerData) -> Vec<Vec<u32>> {
    let font_size: f32 = data.get_font_size();
    let tracking: f32 = data.get_tracking();
    let metrics: (f32, f32, Option<f32>) = (font_size, tracking, data.get_wrap_width());
    let mut lines: Vec<Vec<u32>> = Vec::new();
    let mut current: Vec<u32> = Vec::new();
    let mut cur_w: f32 = 0.0;
    let mut word: Vec<u32> = Vec::new();
    let mut word_w: f32 = 0.0;
    for ch in data.get_text().chars() {
        let cp: u32 = ch as u32;
        if cp == CP_CR {
            continue;
        }
        if cp == CP_NEWLINE {
            flush_layout_word(
                &mut lines,
                &mut current,
                &mut cur_w,
                &mut word,
                &mut word_w,
                metrics,
            );
            lines.push(current.clone());
            current.clear();
            cur_w = 0.0;
        } else if cp == CP_SPACE || cp == CP_TAB {
            flush_layout_word(
                &mut lines,
                &mut current,
                &mut cur_w,
                &mut word,
                &mut word_w,
                metrics,
            );
        } else {
            word.push(cp);
            word_w += glyph_advance(cp, font_size, tracking);
        }
    }
    flush_layout_word(
        &mut lines,
        &mut current,
        &mut cur_w,
        &mut word,
        &mut word_w,
        metrics,
    );
    if !current.is_empty() || lines.is_empty() {
        lines.push(current);
    }
    lines
}

/// Resolves normalized `[0, 1]^2` vector strokes for any ASCII or Unicode/CJK scalar value.
///
/// # Arguments
///
/// - `u32` - Unicode scalar value.
///
/// # Returns
///
/// - `Vec<((f32, f32), (f32, f32))>` - Normalized stroke segments inside the glyph cell.
fn glyph_vector_strokes(cp: u32) -> Vec<((f32, f32), (f32, f32))> {
    if cp == CP_SPACE || cp == CP_TAB {
        return Vec::new();
    }
    let is_lower: bool = (97..=122).contains(&cp);
    let lookup: u32 = if is_lower { cp - 32 } else { cp };
    for &(code, segs) in GLYPH_ASCII_STROKES {
        if code == lookup {
            if is_lower {
                return segs
                    .iter()
                    .map(|&(a, b): &((f32, f32), (f32, f32))| {
                        (
                            (0.1 + a.0 * 0.8, 0.24 + a.1 * 0.72),
                            (0.1 + b.0 * 0.8, 0.24 + b.1 * 0.72),
                        )
                    })
                    .collect();
            }
            return segs.to_vec();
        }
    }
    let mut h: u64 = u64::from(cp).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    h ^= h >> 27;
    h = h.wrapping_mul(0xbf58_476d_1ce4_e5b9);
    let mut out: Vec<((f32, f32), (f32, f32))> = Vec::with_capacity(6);
    out.push(((0.16, 0.16), (0.84, 0.16)));
    out.push(((0.16, 0.84), (0.84, 0.84)));
    for k in 0..4 {
        let bits: u64 = (h >> (k * 12)) & 0xfff;
        let x0: f32 = 0.18 + ((bits & 7) as f32 / 7.0) * 0.64;
        let y0: f32 = 0.22 + (((bits >> 3) & 7) as f32 / 7.0) * 0.56;
        let x1: f32 = 0.18 + (((bits >> 6) & 7) as f32 / 7.0) * 0.64;
        let y1: f32 = 0.22 + (((bits >> 9) & 7) as f32 / 7.0) * 0.56;
        out.push(((x0, y0), (x1, y1)));
    }
    out
}

/// Rasterizes a [`TextLayerData`] into a smooth SDF anti-aliased RGBA32F image.
///
/// # Arguments
///
/// - `&TextLayerData` - Typography configuration.
/// - `(u32, u32)` - Target canvas `(width, height)`.
///
/// # Returns
///
/// - `Rgba32FImage` - Rendered straight-alpha RGBA32F image.
pub(crate) fn rasterize_text_layer(data: &TextLayerData, dims: (u32, u32)) -> Rgba32FImage {
    let mut img: Rgba32FImage = Rgba32FImage::from_pixel(dims.0, dims.1, Rgba([0.0; 4]));
    let w: usize = dims.0 as usize;
    let h: usize = dims.1 as usize;
    if w == 0 || h == 0 {
        return img;
    }
    let lines: Vec<Vec<u32>> = layout_text_lines(data);
    let font_size: f32 = data.get_font_size();
    let tracking: f32 = data.get_tracking();
    let line_step: f32 = font_size * data.get_leading();
    let origin: (f32, f32) = data.get_origin();
    let align: TextAlign = data.get_align();
    let wrap_w: f32 = data.get_wrap_width().unwrap_or(0.0);
    let stroke_r: f32 = (font_size * GLYPH_STROKE_RATIO).max(0.65);
    let outline_w: f32 = if data.get_stroke_color().is_some() {
        data.get_stroke_width().max(0.0)
    } else {
        0.0
    };
    let outer_r: f32 = stroke_r + outline_w;
    let pad: f32 = outer_r + 1.5;
    let mut segs: Vec<BoundedSegment> = Vec::new();
    let mut min_y: f32 = f32::MAX;
    let mut max_y: f32 = f32::MIN;
    let mut min_x: f32 = f32::MAX;
    let mut max_x: f32 = f32::MIN;
    for (line_idx, line) in lines.iter().enumerate() {
        let lw: f32 = line_pixel_width(line, font_size, tracking);
        let start_x: f32 = match align {
            TextAlign::Left => origin.0,
            TextAlign::Center => {
                if wrap_w > 0.0 {
                    origin.0 + (wrap_w - lw) * 0.5
                } else {
                    origin.0 - lw * 0.5
                }
            }
            TextAlign::Right => {
                if wrap_w > 0.0 {
                    origin.0 + (wrap_w - lw)
                } else {
                    origin.0 - lw
                }
            }
        };
        let top_y: f32 = origin.1 + line_idx as f32 * line_step;
        let mut cursor_x: f32 = start_x;
        for &cp in line {
            let adv: f32 = glyph_advance(cp, font_size, tracking);
            let cell_w: f32 = if cp > 127 {
                font_size * 0.92
            } else {
                font_size * GLYPH_ADVANCE_RATIO
            };
            for (a, b) in glyph_vector_strokes(cp) {
                let pa: (f32, f32) = (cursor_x + a.0 * cell_w, top_y + a.1 * font_size);
                let pb: (f32, f32) = (cursor_x + b.0 * cell_w, top_y + b.1 * font_size);
                let bb: [f32; 4] = [
                    pa.0.min(pb.0) - pad,
                    pa.1.min(pb.1) - pad,
                    pa.0.max(pb.0) + pad,
                    pa.1.max(pb.1) + pad,
                ];
                min_x = min_x.min(bb[0]);
                min_y = min_y.min(bb[1]);
                max_x = max_x.max(bb[2]);
                max_y = max_y.max(bb[3]);
                segs.push((pa, pb, bb));
            }
            cursor_x += adv;
        }
    }
    if segs.is_empty() {
        return img;
    }
    let y0: usize = min_y.floor().max(0.0) as usize;
    let y1: usize = (max_y.ceil().min(h as f32).max(0.0)) as usize;
    let x0: usize = min_x.floor().max(0.0) as usize;
    let x1: usize = (max_x.ceil().min(w as f32).max(0.0)) as usize;
    if y0 >= y1 || x0 >= x1 {
        return img;
    }
    let fill_col: [f32; 4] = data.get_fill_color();
    let stroke_col: Option<[f32; 4]> = data.get_stroke_color();
    let aa: f32 = 0.6;
    let fill_in: f32 = (stroke_r - aa).max(0.0);
    let fill_out: f32 = stroke_r + aa;
    let fill_span: f32 = (fill_out - fill_in).max(1.0e-5);
    let out_in: f32 = (outer_r - aa).max(0.0);
    let out_out: f32 = outer_r + aa;
    let out_span: f32 = (out_out - out_in).max(1.0e-5);
    let max_d_sq: f32 = out_out * out_out + 1.0;
    img.as_mut().as_chunks_mut::<4>().0[y0 * w..y1 * w]
        .par_chunks_exact_mut(w)
        .enumerate()
        .for_each(|(rel_y, row): (usize, &mut [[f32; 4]])| {
            let gy: u32 = (y0 + rel_y) as u32;
            let py: f32 = gy as f32 + 0.5;
            let row_segs: Vec<RowSegment> = segs
                .iter()
                .filter(|(_, _, bb): &&BoundedSegment| py >= bb[1] && py <= bb[3])
                .map(|&(a, b, bb): &BoundedSegment| (a, b, bb[0], bb[2]))
                .collect();
            if row_segs.is_empty() {
                return;
            }
            for (rel_x, px_slot) in row[x0..x1].iter_mut().enumerate() {
                let gx: u32 = (x0 + rel_x) as u32;
                let px: f32 = gx as f32 + 0.5;
                let mut best_sq: f32 = max_d_sq;
                for &(a, b, sx0, sx1) in &row_segs {
                    if px < sx0 || px > sx1 {
                        continue;
                    }
                    let d_sq: f32 = point_segment_dist_sq(px, py, a, b);
                    if d_sq < best_sq {
                        best_sq = d_sq;
                    }
                }
                let dist: f32 = best_sq.sqrt();
                if dist >= out_out {
                    continue;
                }
                let mut acc: [f32; 4] = [0.0; 4];
                if let Some(sc) = stroke_col
                    && outline_w > 0.0
                {
                    let t: f32 = ((out_out - dist) / out_span).clamp(0.0, 1.0);
                    let cov: f32 = t * t * (3.0 - 2.0 * t);
                    let sa: f32 = sc[3] * cov;
                    if sa > 0.0 {
                        acc = [sc[0], sc[1], sc[2], sa];
                    }
                }
                if dist < fill_out {
                    let t: f32 = ((fill_out - dist) / fill_span).clamp(0.0, 1.0);
                    let cov: f32 = t * t * (3.0 - 2.0 * t);
                    let fa: f32 = fill_col[3] * cov;
                    if fa > 0.0 {
                        acc = BlendMode::Normal.composite_pixel(
                            acc,
                            [fill_col[0], fill_col[1], fill_col[2], fa],
                            gx,
                            gy,
                        );
                    }
                }
                *px_slot = acc;
            }
        });
    img
}
