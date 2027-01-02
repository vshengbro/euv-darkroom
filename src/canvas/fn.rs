use super::*;

/// Decode one sRGB display component into linear light.
///
/// # Arguments
///
/// - `u8` - Eight-bit component.
///
/// # Returns
///
/// - `f32`: Linear intensity.
fn to_linear(v: u8) -> f32 {
    let f: f32 = v as f32 / 255.0;
    if f <= 0.04045 {
        f / 12.92
    } else {
        ((f + 0.055) / 1.055).powf(2.4)
    }
}

/// Convert the current brush color without applying a transfer curve to opacity.
///
/// # Arguments
///
/// - `Desk` - Editor signals.
///
/// # Returns
///
/// - `[f32; 4]`: Linear RGBA color.
pub(crate) fn ink(d: Desk) -> [f32; 4] {
    let c: Color = d.color.get_untracked();
    [
        to_linear(c.get_red()),
        to_linear(c.get_green()),
        to_linear(c.get_blue()),
        d.amount.get_untracked(),
    ]
}

/// Rasterize text on a transparent layer clipped to the image.
///
/// # Arguments
///
/// - `(u32, u32)` - Image size.
/// - `(u32, u32)` - Text origin.
/// - `String` - Text content.
/// - `f32` - Brush radius used for sizing.
/// - `[f32; 4]` - Linear foreground color.
///
/// # Returns
///
/// - `Result<Rgba32FImage, String>`: Full-sized text layer or validation error.
fn text_layer(
    size: (u32, u32),
    point: (u32, u32),
    text: String,
    radius: f32,
    color: [f32; 4],
) -> Result<Rgba32FImage, String> {
    if text.trim().is_empty() {
        return Err(TOOL_TEXT.into());
    }
    let (w, h): (u32, u32) = size;
    let (x, y): (u32, u32) = point;
    let tw: u32 = (w - x).min((radius * 2.5 * text.chars().count() as f32 + 16.0) as u32);
    let th: u32 = (h - y).min((radius * 3.0 + 8.0) as u32);
    let mut renderer: SoftwareRenderer = SoftwareRenderer::with_font_provider(
        tw,
        th,
        RenderConfig::default(),
        NativeSystemFont::system(),
    );
    let mut list: DisplayList = DisplayList::default();
    list.set_scale_factor(1.0)
        .set_viewport(Size::new(tw as f32, th as f32));
    let mut style: TextStyle = TextStyle::default();
    style
        .set_font_size(2.0 * radius)
        .set_color(Color::hex(0xffffff))
        .set_line_height(2.6 * radius)
        .set_overflow(TextOverflow::Clip);
    list.push(DrawCommand::Clear(Color::hex(0)));
    list.push(DrawCommand::TextRun {
        rect: Rect::new(0.0, 0.0, tw as f32, th as f32),
        text,
        style,
    });
    renderer.render(&list, DamageRegion::full());
    let fb: &Framebuffer = renderer.framebuffer_opt().ok_or(ABORT)?;
    let mut image: Rgba32FImage = Rgba32FImage::new(w, h);
    for j in 0..th {
        for i in 0..tw {
            let alpha: f32 = fb.get_pixels()[((j * tw + i) * 4) as usize] as f32 / 255.0;
            image.put_pixel(
                i + x,
                j + y,
                Rgba([color[0], color[1], color[2], alpha * color[3]]),
            );
        }
    }
    Ok(image)
}

/// Commit a finished gesture using image coordinates.
///
/// # Arguments
///
/// - `Desk` - Editor signals.
/// - `Vec<(f32, f32)>` - Sampled path.
/// - `usize` - Selected tool index.
fn complete(d: Desk, trail: Vec<(f32, f32)>, tool: usize) {
    let (Some(&(x, y)), Some(&(u, v))) = (trail.first(), trail.last()) else {
        return;
    };
    let left: u32 = x.min(u) as u32;
    let top: u32 = y.min(v) as u32;
    let width: u32 = x.max(u) as u32 - left + 1;
    let height: u32 = y.max(v) as u32 - top + 1;
    let color: [f32; 4] = ink(d);
    let radius: f32 = d.radius.get_untracked();
    match tool {
        1..=5 => {
            let brush: PaintTool = [
                PaintTool::Brush,
                PaintTool::Eraser,
                PaintTool::Dodge,
                PaintTool::Burn,
                PaintTool::Mask,
            ][tool - 1];
            d.edit(Edit::Stroke(trail, radius, color, brush));
        }
        14 => d.edit(Edit::Stroke(trail, radius, color, PaintTool::Reveal)),
        6 => d.edit(Edit::Rect(left, top, width, height)),
        7 => d.edit(Edit::Ellipse(left, top, width, height)),
        8 if width > 1 && height > 1 => d.edit(Edit::Crop(left, top, width, height)),
        9 => d.edit(Edit::Move((u - x).round() as i32, (v - y).round() as i32)),
        10 => {
            let text: String = d.label.get_untracked();
            d.change(move |doc: &mut Document| {
                let text_image: Rgba32FImage = text_layer(
                    doc.active_image().dimensions(),
                    (left, top),
                    text.clone(),
                    radius,
                    color,
                )?;
                doc.edit(Edit::Add(text, text_image))?;
                Ok(DONE.into())
            });
        }
        11 => {
            let Some(snap) = d.shot.try_get_untracked() else {
                return;
            };
            let p: [f32; 4] = snap
                .doc
                .sample_composite(left, top)
                .unwrap_or_else(|| snap.doc.active_image().get_pixel(left, top).0);
            let [r, g, b]: [u8; 3] = Develop::display_rgb([p[0], p[1], p[2]]);
            d.color.set(Color::rgb(r, g, b));
            let sample: ColorSample = ColorSample::from_linear(p);
            let ev: f32 = sample.get_ev_vs_gray().unwrap_or(0.0);
            d.message(&format!(
                "RGB {:.4} {:.4} {:.4}  {}  {:+.2} EV",
                p[0],
                p[1],
                p[2],
                sample.get_hex(),
                ev
            ));
        }
        12..=13 => {
            d.change(move |doc: &mut Document| {
                let (w, h): (u32, u32) = doc.active_image().dimensions();
                let mut plane: Rgba32FImage = Rgba32FImage::new(w, h);
                for j in 0..height {
                    for i in 0..width {
                        let a: f32 = (2.0 * i as f32 + 1.0) / width as f32 - 1.0;
                        let b: f32 = (2.0 * j as f32 + 1.0) / height as f32 - 1.0;
                        if tool == 12 || a * a + b * b <= 1.0 {
                            plane.put_pixel(i + left, j + top, Rgba(color));
                        }
                    }
                }
                doc.edit(Edit::Add(LAYER_NAME.to_owned(), plane))?;
                Ok(DONE.into())
            });
        }
        15 => d.edit(Edit::Lasso(
            trail,
            d.selection_op
                .try_get_untracked()
                .unwrap_or(SelectionOp::Replace),
        )),
        16 => d.edit(Edit::MagicWand(
            (left, top),
            0.10,
            true,
            true,
            d.selection_op
                .try_get_untracked()
                .unwrap_or(SelectionOp::Replace),
        )),
        17 => d.edit(Edit::SpotHeal(
            (left, top),
            radius,
            d.stamp_hardness.get_untracked(),
        )),
        18..=20 => {
            let brush: RetouchBrush = [
                RetouchBrush::Smudge,
                RetouchBrush::Blur,
                RetouchBrush::Sharpen,
            ][tool - 18];
            d.edit(Edit::RetouchStroke(
                trail,
                radius,
                d.stamp_hardness.get_untracked(),
                d.amount.get_untracked(),
                color,
                brush,
            ));
        }
        21 => {
            let lmode: LiquifyMode = [
                LiquifyMode::Push,
                LiquifyMode::Bloat,
                LiquifyMode::Pucker,
                LiquifyMode::TwirlCw,
                LiquifyMode::TwirlCcw,
            ][d.extras.liquify_mode.get_untracked().min(4)];
            d.edit(Edit::Liquify(
                trail,
                radius,
                d.amount.get_untracked(),
                lmode,
            ));
        }
        _ => {}
    }
}

/// Scale the current view without resampling document pixels.
///
/// # Arguments
///
/// - `Desk` - Editor signals.
/// - `f32` - Zoom multiplier.
pub(crate) fn zoom_by(d: Desk, factor: f32) {
    let old: f32 = d.zoom.get_untracked();
    let next: f32 = (old * factor).clamp(0.10, 32.0);
    let (x, y): (f32, f32) = d.pan.get_untracked();
    d.pan.set((x * next / old, y * next / old));
    d.zoom.set(next);
}

/// Zoom the photo canvas anchored around a specific cursor point inside `bounds`.
///
/// # Arguments
///
/// - `Desk` - Editor signals.
/// - `Rect` - Canvas bounds.
/// - `Point` - Anchor point in canvas coordinates.
/// - `f32` - Zoom multiplier.
pub(crate) fn zoom_at(d: Desk, bounds: Rect, anchor: Point, factor: f32) {
    let old: f32 = d.zoom.get_untracked();
    let next: f32 = (old * factor).clamp(0.10, 32.0);
    if (next - old).abs() < 1e-6 {
        return;
    }
    let ratio: f32 = next / old;
    let cx: f32 = bounds.get_x() + bounds.get_width() * 0.5;
    let cy: f32 = bounds.get_y() + bounds.get_height() * 0.5;
    let (px, py): (f32, f32) = d.pan.get_untracked();
    let dx: f32 = anchor.get_x() - cx;
    let dy: f32 = anchor.get_y() - cy;
    let next_px: f32 = dx - (dx - px) * ratio;
    let next_py: f32 = dy - (dy - py) * ratio;
    d.pan.set((next_px, next_py));
    d.zoom.set(next);
}

/// Locate the live layout bounds of the photo viewport canvas node.
///
/// # Arguments
///
/// - `Desk` - Editor signals.
///
/// # Returns
///
/// - `Rect`: Laid-out canvas rectangle or viewport-derived fallback estimate.
fn find_canvas_bounds(d: Desk) -> Rect {
    let vp: Size = Context::current().get_viewport_size().get_untracked();
    let mut found: Rect = Rect::default();
    if let Some(root) = d.extras.shell_root.get_untracked() {
        Context::current().get_scene().with_read(
            |tree: &SceneTree| {
                let mut stack: Vec<NodeId> = vec![root];
                let mut best_area: f32 = 0.0;
                while let Some(id) = stack.pop() {
                    if let Some(node) = tree.get_node(id) {
                        if matches!(node.get_kind(), NodeKind::Canvas(_)) {
                            let b: Rect = node.get_layout_box().get_bounds();
                            let area: f32 = b.get_width() * b.get_height();
                            if area > best_area {
                                best_area = area;
                                found = b;
                            }
                        }
                        for child in tree.children_vec(id) {
                            stack.push(child);
                        }
                    }
                }
            },
            (),
        );
    }
    if found.get_width() > 8.0 && found.get_height() > 8.0 {
        return found;
    }
    let ratio: f32 = if vp.get_width() < 780.0 {
        1.0
    } else {
        d.extras.split_ratio.get_untracked().clamp(55.0, 82.0) / 100.0
    };
    let est_w: f32 = ((vp.get_width() - 16.0) * ratio - 48.0).max(160.0);
    let est_h: f32 = (vp.get_height() - 140.0).max(120.0);
    Rect::new(0.0, 0.0, est_w, est_h)
}

/// Set zoom so one image pixel maps directly to one logical screen pixel (`1:1`).
///
/// # Arguments
///
/// - `Desk` - Editor signals.
pub(crate) fn actual_pixels(d: Desk) {
    let Some(snap) = d.shot.try_get_untracked() else {
        return;
    };
    let bounds: Rect = find_canvas_bounds(d);
    let w: f32 = snap.buffer.get_width().max(1) as f32;
    let h: f32 = snap.buffer.get_height().max(1) as f32;
    let fit_scale: f32 = (bounds.get_width() / w)
        .min(bounds.get_height() / h)
        .max(1e-4);
    let target_zoom: f32 = (1.0 / fit_scale).clamp(0.10, 32.0);
    d.pan.set((0.0, 0.0));
    d.zoom.set(target_zoom);
    d.message(ACTUAL_PIXELS_MSG);
}

/// Toggle a Before/After canvas comparison mode cleanly.
///
/// # Arguments
///
/// - `Desk` - Editor signals.
/// - `CompareMode` - Requested comparison mode.
pub(crate) fn toggle_compare_mode(d: Desk, target: CompareMode) {
    let cur: CompareMode = d.extras.compare_mode.get_untracked();
    let next: CompareMode = if cur == target {
        CompareMode::Off
    } else {
        target
    };
    d.clear_source();
    let _: bool = d.extras.compare_mode.set(next);
    let _: bool = d.compare.set(next == CompareMode::Original);
    match next {
        CompareMode::Off => d.message(DONE),
        CompareMode::Original => d.message(BEFORE_MSG),
        CompareMode::SplitWipe => d.message(COMPARE_SPLIT_MSG),
        CompareMode::SideBySide => d.message(COMPARE_SIDE_MSG),
    }
}

/// Toggle pixel coordinate rulers along the top and left canvas edges.
///
/// # Arguments
///
/// - `Desk` - Editor signals.
pub(crate) fn toggle_rulers(d: Desk) {
    let next: bool = !d.extras.show_rulers.get_untracked();
    let _: bool = d.extras.show_rulers.set(next);
    d.message(if next { RULERS_ON_MSG } else { RULERS_OFF_MSG });
}

/// Cycle canvas composition guides (`Off -> RuleOfThirds -> GoldenRatio -> PixelGrid -> Off`).
///
/// # Arguments
///
/// - `Desk` - Editor signals.
pub(crate) fn cycle_guide_mode(d: Desk) {
    let next: CanvasGuideMode = match d.extras.guide_mode.get_untracked() {
        CanvasGuideMode::Off => CanvasGuideMode::RuleOfThirds,
        CanvasGuideMode::RuleOfThirds => CanvasGuideMode::GoldenRatio,
        CanvasGuideMode::GoldenRatio => CanvasGuideMode::PixelGrid,
        CanvasGuideMode::PixelGrid => CanvasGuideMode::Off,
    };
    let _: bool = d.extras.guide_mode.set(next);
    d.message(match next {
        CanvasGuideMode::Off => GUIDE_OFF_MSG,
        CanvasGuideMode::RuleOfThirds => GUIDE_THIRDS_MSG,
        CanvasGuideMode::GoldenRatio => GUIDE_GOLDEN_MSG,
        CanvasGuideMode::PixelGrid => GUIDE_PIXEL_MSG,
    });
}

/// Toggle the floating Navigator mini-preview overlay.
///
/// # Arguments
///
/// - `Desk` - Editor signals.
pub(crate) fn toggle_navigator(d: Desk) {
    let next: bool = !d.extras.show_navigator.get_untracked();
    let _: bool = d.extras.show_navigator.set(next);
    d.message(if next { NAV_ON_MSG } else { NAV_OFF_MSG });
}

/// Toggle Rubylith (`Q`) Quick Mask tint over unselected pixels.
///
/// # Arguments
///
/// - `Desk` - Editor signals.
pub(crate) fn toggle_quick_mask(d: Desk) {
    let next: bool = !d.extras.quick_mask.get_untracked();
    let _: bool = d.extras.quick_mask.set(next);
    d.message(if next {
        QUICK_MASK_ON_MSG
    } else {
        QUICK_MASK_OFF_MSG
    });
}

/// Scale the active brush radius and announce the new diameter in the status bar.
///
/// # Arguments
///
/// - `Desk` - Editor signals.
/// - `f32` - Multiplicative scale factor.
pub(crate) fn adjust_brush_radius(d: Desk, factor: f32) {
    let next: f32 = (d.radius.get_untracked() * factor).clamp(1.0, 200.0);
    let _: bool = d.radius.set(next);
    d.message(&format!("画笔半径 {next:.0}px"));
}

/// Activate the interactive 8-handle Crop rectangle on the photo canvas.
///
/// # Arguments
///
/// - `Desk` - Editor signals.
pub(crate) fn start_crop_box(d: Desk) {
    if d.extras.crop_box.get_untracked().is_none() {
        let _: bool = d.extras.crop_box.set(Some([0.10, 0.10, 0.90, 0.90]));
    }
    d.message(CROP_READY_MSG);
}

/// Commit the active interactive 8-handle Crop rectangle to document history.
///
/// # Arguments
///
/// - `Desk` - Editor signals.
pub(crate) fn apply_crop_box(d: Desk) {
    let Some([x0, y0, x1, y1]) = d.extras.crop_box.get_untracked() else {
        return;
    };
    let Some(snap) = d.shot.try_get_untracked() else {
        return;
    };
    let (w, h): (u32, u32) = snap.doc.active_image().dimensions();
    let left: u32 =
        ((x0.min(x1).clamp(0.0, 1.0) * w as f32).floor() as u32).min(w.saturating_sub(1));
    let top: u32 =
        ((y0.min(y1).clamp(0.0, 1.0) * h as f32).floor() as u32).min(h.saturating_sub(1));
    let right: u32 = ((x0.max(x1).clamp(0.0, 1.0) * w as f32).ceil() as u32).clamp(left + 1, w);
    let bottom: u32 = ((y0.max(y1).clamp(0.0, 1.0) * h as f32).ceil() as u32).clamp(top + 1, h);
    let _: bool = d.extras.crop_box.set(None);
    if right > left + 1 && bottom > top + 1 {
        d.edit(Edit::Crop(left, top, right - left, bottom - top));
    }
}

/// Dismiss the active interactive Crop box without modifying the document.
///
/// # Arguments
///
/// - `Desk` - Editor signals.
pub(crate) fn cancel_crop_box(d: Desk) {
    if d.extras.crop_box.get_untracked().is_some() {
        let _: bool = d.extras.crop_box.set(None);
        d.message(CROP_CANCELED_MSG);
    }
}

/// Fit an image buffer into a viewport rectangle using the active zoom and pan.
///
/// # Arguments
///
/// - `Desk` - Editor signals.
/// - `Rect` - Viewport rectangle.
/// - `&ImageBuffer` - Image whose dimensions set the aspect ratio.
///
/// # Returns
///
/// - `Rect`: Destination image rectangle.
fn stage_for(d: Desk, bounds: Rect, buffer: &ImageBuffer) -> Rect {
    let (w, h): (f32, f32) = (
        buffer.get_width().max(1) as f32,
        buffer.get_height().max(1) as f32,
    );
    let scale: f32 = (bounds.get_width() / w).min(bounds.get_height() / h) * d.zoom.get_untracked();
    let (x, y): (f32, f32) = d.pan.get_untracked();
    Rect::new(
        bounds.get_x() + (bounds.get_width() - scale * w) * 0.5 + x,
        bounds.get_y() + (bounds.get_height() - scale * h) * 0.5 + y,
        scale * w,
        scale * h,
    )
}

/// Fit the photo into the available area and apply view transforms.
///
/// # Arguments
///
/// - `Desk` - Editor signals.
/// - `Rect` - Canvas bounds.
///
/// # Returns
///
/// - `Rect`: Destination rectangle.
fn stage(d: Desk, bounds: Rect) -> Rect {
    let Some(snap) = d.shot.try_get_untracked() else {
        return Rect::default();
    };
    stage_for(d, bounds, &snap.buffer)
}

/// Check whether the current photo tool uses a circular brush cursor footprint.
///
/// # Arguments
///
/// - `Desk` - Editor signals.
///
/// # Returns
///
/// - `bool`: True when a brush footprint ring should track hover position.
fn is_brush_cursor_tool(d: Desk) -> bool {
    if d.extras.space_pan.get_untracked() || d.extras.pin_mode.get_untracked() {
        return false;
    }
    if d.tool_panel.get_untracked() == ToolPanel::Stamp {
        return true;
    }
    let tool: usize = d.tool.get_untracked();
    (1..=5).contains(&tool) || tool == 14 || (17..=21).contains(&tool)
}

/// Compute the floating Navigator card outer box and fitted image thumbnail box.
///
/// # Arguments
///
/// - `Rect` - Canvas bounds.
/// - `&ImageBuffer` - Active image buffer for aspect fitting.
///
/// # Returns
///
/// - `(Rect, Rect)`: Outer card rectangle and inner image thumbnail rectangle.
fn navigator_rects(bounds: Rect, buffer: &ImageBuffer) -> (Rect, Rect) {
    let ox: f32 = bounds.get_x() + bounds.get_width() - NAV_BOX_W - NAV_MARGIN;
    let oy: f32 = bounds.get_y() + bounds.get_height() - NAV_BOX_H - NAV_MARGIN;
    let outer: Rect = Rect::new(ox, oy, NAV_BOX_W, NAV_BOX_H);
    let inner_x: f32 = ox + 6.0;
    let inner_y: f32 = oy + 18.0;
    let inner_w: f32 = NAV_BOX_W - 12.0;
    let inner_h: f32 = NAV_BOX_H - 24.0;
    let bw: f32 = buffer.get_width().max(1) as f32;
    let bh: f32 = buffer.get_height().max(1) as f32;
    let s: f32 = (inner_w / bw).min(inner_h / bh);
    let tw: f32 = bw * s;
    let th: f32 = bh * s;
    let thumb: Rect = Rect::new(
        inner_x + (inner_w - tw) * 0.5,
        inner_y + (inner_h - th) * 0.5,
        tw,
        th,
    );
    (outer, thumb)
}

/// Draw a small high-contrast pill badge on the canvas display list.
///
/// # Arguments
///
/// - `&mut DisplayList` - Target display list.
/// - `f32` - Left X position.
/// - `f32` - Top Y position.
/// - `&str` - Short uppercase label.
/// - `Color` - Accent border color.
fn draw_canvas_badge(list: &mut DisplayList, x: f32, y: f32, text: &str, accent: Color) {
    let text_w: f32 = text
        .chars()
        .map(|c: char| if c.is_ascii() { 6.8 } else { 11.2 })
        .sum();
    let w: f32 = (text_w + 16.0).max(46.0);
    let badge: Rect = Rect::new(x, y, w, 18.0);
    list.push(DrawCommand::FillRoundedRect {
        rect: badge,
        color: Color::rgba(12, 16, 22, 218),
        radius: CornerRadius::all(4.0),
        border: Border::new(1.0, accent),
    });
    let mut style: TextStyle = TextStyle::default();
    let _: &mut TextStyle = style
        .set_font_size(10.0)
        .set_color(Color::hex(0xf1f5f9))
        .set_line_height(1.2)
        .set_overflow(TextOverflow::Clip);
    list.push(DrawCommand::TextRun {
        rect: Rect::new(x + 6.0, y + 3.0, w - 10.0, 14.0),
        text: text.to_owned(),
        style,
    });
}

/// Draw composition or pixel grid guide lines across `rect`.
///
/// # Arguments
///
/// - `&mut DisplayList` - Target display list.
/// - `Rect` - Displayed image rectangle.
/// - `CanvasGuideMode` - Active guide mode.
/// - `(u32, u32)` - Image pixel dimensions.
fn draw_guides(list: &mut DisplayList, rect: Rect, mode: CanvasGuideMode, dims: (u32, u32)) {
    if mode == CanvasGuideMode::Off {
        return;
    }
    list.push(DrawCommand::PushClip(rect));
    let shade: Color = Color::rgba(10, 14, 20, 128);
    let light: Color = Color::rgba(125, 240, 224, 175);
    match mode {
        CanvasGuideMode::Off => {}
        CanvasGuideMode::RuleOfThirds | CanvasGuideMode::GoldenRatio => {
            let fracs: [f32; 2] = if mode == CanvasGuideMode::RuleOfThirds {
                [1.0 / 3.0, 2.0 / 3.0]
            } else {
                [0.381_966, 0.618_034]
            };
            for (col, width) in [(shade, 2.0), (light, 1.0)] {
                for f in fracs {
                    let gx: f32 = rect.get_x() + rect.get_width() * f;
                    let gy: f32 = rect.get_y() + rect.get_height() * f;
                    stroke(
                        list,
                        Point::new(gx, rect.get_y()),
                        Point::new(gx, rect.get_y() + rect.get_height()),
                        col,
                        width,
                    );
                    stroke(
                        list,
                        Point::new(rect.get_x(), gy),
                        Point::new(rect.get_x() + rect.get_width(), gy),
                        col,
                        width,
                    );
                }
            }
        }
        CanvasGuideMode::PixelGrid => {
            let (iw, ih): (u32, u32) = dims;
            let pitch: f32 = rect.get_width() / iw.max(1) as f32;
            let cols: usize = if pitch >= 4.0 && iw <= 128 {
                iw as usize
            } else {
                8
            };
            let rows: usize = if pitch >= 4.0 && ih <= 128 {
                ih as usize
            } else {
                8
            };
            let grid_col: Color = Color::rgba(148, 226, 213, 105);
            for i in 1..cols {
                let gx: f32 = rect.get_x() + rect.get_width() * (i as f32 / cols as f32);
                stroke(
                    list,
                    Point::new(gx, rect.get_y()),
                    Point::new(gx, rect.get_y() + rect.get_height()),
                    grid_col,
                    0.8,
                );
            }
            for j in 1..rows {
                let gy: f32 = rect.get_y() + rect.get_height() * (j as f32 / rows as f32);
                stroke(
                    list,
                    Point::new(rect.get_x(), gy),
                    Point::new(rect.get_x() + rect.get_width(), gy),
                    grid_col,
                    0.8,
                );
            }
        }
    }
    list.push(DrawCommand::PopClip);
}

/// Draw the interactive 8-handle Crop box with dimmed outer mask and rule-of-thirds grid.
///
/// # Arguments
///
/// - `&mut DisplayList` - Target display list.
/// - `Rect` - Displayed image rectangle.
/// - `[f32; 4]` - Normalized `[x0, y0, x1, y1]` crop bounds.
fn draw_crop_overlay(list: &mut DisplayList, rect: Rect, cb: [f32; 4]) {
    let cx0: f32 = rect.get_x() + cb[0].min(cb[2]).clamp(0.0, 1.0) * rect.get_width();
    let cy0: f32 = rect.get_y() + cb[1].min(cb[3]).clamp(0.0, 1.0) * rect.get_height();
    let cx1: f32 = rect.get_x() + cb[0].max(cb[2]).clamp(0.0, 1.0) * rect.get_width();
    let cy1: f32 = rect.get_y() + cb[1].max(cb[3]).clamp(0.0, 1.0) * rect.get_height();
    let crop_r: Rect = Rect::new(cx0, cy0, (cx1 - cx0).max(2.0), (cy1 - cy0).max(2.0));
    let dim: Color = Color::rgba(6, 9, 14, 148);
    list.push(DrawCommand::PushClip(rect));
    let strips: [Rect; 4] = [
        Rect::new(
            rect.get_x(),
            rect.get_y(),
            rect.get_width(),
            (cy0 - rect.get_y()).max(0.0),
        ),
        Rect::new(
            rect.get_x(),
            cy1,
            rect.get_width(),
            (rect.get_y() + rect.get_height() - cy1).max(0.0),
        ),
        Rect::new(
            rect.get_x(),
            cy0,
            (cx0 - rect.get_x()).max(0.0),
            (cy1 - cy0).max(0.0),
        ),
        Rect::new(
            cx1,
            cy0,
            (rect.get_x() + rect.get_width() - cx1).max(0.0),
            (cy1 - cy0).max(0.0),
        ),
    ];
    for strip in strips {
        if strip.get_width() > 0.5 && strip.get_height() > 0.5 {
            list.push(DrawCommand::FillRoundedRect {
                rect: strip,
                color: dim,
                radius: CornerRadius::all(0.0),
                border: Border::default(),
            });
        }
    }
    for f in [1.0 / 3.0, 2.0 / 3.0] {
        let gx: f32 = cx0 + crop_r.get_width() * f;
        let gy: f32 = cy0 + crop_r.get_height() * f;
        stroke(
            list,
            Point::new(gx, cy0),
            Point::new(gx, cy1),
            Color::rgba(241, 245, 249, 120),
            0.9,
        );
        stroke(
            list,
            Point::new(cx0, gy),
            Point::new(cx1, gy),
            Color::rgba(241, 245, 249, 120),
            0.9,
        );
    }
    let border_col: Color = Color::hex(0x6ee7d8);
    for pair in [
        Point::new(cx0, cy0),
        Point::new(cx1, cy0),
        Point::new(cx1, cy1),
        Point::new(cx0, cy1),
        Point::new(cx0, cy0),
    ]
    .windows(2)
    {
        stroke(list, pair[0], pair[1], border_col, 1.8);
    }
    let mx: f32 = (cx0 + cx1) * 0.5;
    let my: f32 = (cy0 + cy1) * 0.5;
    let handles: [(f32, f32); 8] = [
        (cx0, cy0),
        (mx, cy0),
        (cx1, cy0),
        (cx1, my),
        (cx1, cy1),
        (mx, cy1),
        (cx0, cy1),
        (cx0, my),
    ];
    for (hx, hy) in handles {
        list.push(DrawCommand::FillRoundedRect {
            rect: Rect::new(hx - 4.0, hy - 4.0, 8.0, 8.0),
            color: Color::hex(0xf8fafc),
            radius: CornerRadius::all(2.0),
            border: Border::new(1.2, Color::hex(0x0f172a)),
        });
    }
    list.push(DrawCommand::PopClip);
}

/// Draw numbered multi-pin `#1..#4` color sampler markers over the photo canvas.
///
/// # Arguments
///
/// - `&mut DisplayList` - Target display list.
/// - `Rect` - Displayed image rectangle.
/// - `(u32, u32)` - Image dimensions.
/// - `&[(u32, u32)]` - Pinned pixel coordinates.
fn draw_color_pins(list: &mut DisplayList, rect: Rect, dims: (u32, u32), pins: &[(u32, u32)]) {
    if pins.is_empty() {
        return;
    }
    let (iw, ih): (u32, u32) = dims;
    list.push(DrawCommand::PushClip(rect));
    let mut style: TextStyle = TextStyle::default();
    let _: &mut TextStyle = style
        .set_font_size(9.0)
        .set_color(Color::hex(0x0f172a))
        .set_line_height(1.15)
        .set_overflow(TextOverflow::Clip);
    for (idx, &(px, py)) in pins.iter().enumerate() {
        let sx: f32 = rect.get_x() + (px as f32 + 0.5) / iw.max(1) as f32 * rect.get_width();
        let sy: f32 = rect.get_y() + (py as f32 + 0.5) / ih.max(1) as f32 * rect.get_height();
        for (col, w) in [(Color::hex(0x0f172a), 2.6), (Color::hex(0xfacc15), 1.2)] {
            stroke(
                list,
                Point::new(sx - 7.0, sy),
                Point::new(sx + 7.0, sy),
                col,
                w,
            );
            stroke(
                list,
                Point::new(sx, sy - 7.0),
                Point::new(sx, sy + 7.0),
                col,
                w,
            );
        }
        list.push(DrawCommand::FillRoundedRect {
            rect: Rect::new(sx + 5.0, sy - 12.0, 14.0, 13.0),
            color: Color::hex(0xfacc15),
            radius: CornerRadius::all(3.0),
            border: Border::new(1.0, Color::hex(0x0f172a)),
        });
        list.push(DrawCommand::TextRun {
            rect: Rect::new(sx + 8.0, sy - 11.0, 10.0, 11.0),
            text: format!("{}", idx + 1),
            style,
        });
    }
    list.push(DrawCommand::PopClip);
}

/// Draw top and left pixel coordinate rulers with live hover cursor ticks.
///
/// # Arguments
///
/// - `&mut DisplayList` - Target display list.
/// - `Rect` - Canvas bounds.
/// - `Rect` - Displayed image rectangle.
/// - `(u32, u32)` - Image pixel dimensions.
/// - `Option<(f32, f32)>` - Active hover coordinates.
fn draw_pixel_rulers(
    list: &mut DisplayList,
    bounds: Rect,
    rect: Rect,
    dims: (u32, u32),
    hover: Option<(f32, f32)>,
) {
    if bounds.get_width() < 80.0 || bounds.get_height() < 80.0 {
        return;
    }
    let (iw, ih): (u32, u32) = dims;
    let bar_bg: Color = Color::rgba(16, 20, 27, 232);
    let border_col: Color = Color::rgba(100, 116, 139, 130);
    let tick_col: Color = Color::rgba(186, 204, 224, 190);
    let top_bar: Rect = Rect::new(
        bounds.get_x(),
        bounds.get_y(),
        bounds.get_width(),
        RULER_TOP_H,
    );
    let left_bar: Rect = Rect::new(
        bounds.get_x(),
        bounds.get_y() + RULER_TOP_H,
        RULER_LEFT_W,
        (bounds.get_height() - RULER_TOP_H).max(0.0),
    );
    list.push(DrawCommand::FillRoundedRect {
        rect: top_bar,
        color: bar_bg,
        radius: CornerRadius::all(0.0),
        border: Border::new(1.0, border_col),
    });
    list.push(DrawCommand::FillRoundedRect {
        rect: left_bar,
        color: bar_bg,
        radius: CornerRadius::all(0.0),
        border: Border::new(1.0, border_col),
    });
    let mut style: TextStyle = TextStyle::default();
    let _: &mut TextStyle = style
        .set_font_size(9.0)
        .set_color(Color::hex(0xcbd5e1))
        .set_line_height(1.15)
        .set_overflow(TextOverflow::Clip);
    list.push(DrawCommand::TextRun {
        rect: Rect::new(bounds.get_x() + 4.0, bounds.get_y() + 3.0, 20.0, 12.0),
        text: RULER_UNIT.to_owned(),
        style,
    });
    let px_per_img_x: f32 = (rect.get_width() / iw.max(1) as f32).max(1e-4);
    let px_per_img_y: f32 = (rect.get_height() / ih.max(1) as f32).max(1e-4);
    let pick_step: fn(f32) -> u32 = |scale: f32| -> u32 {
        for cand in [10u32, 25, 50, 100, 200, 250, 500, 1000] {
            if cand as f32 * scale >= 48.0 {
                return cand;
            }
        }
        2000
    };
    let step_x: u32 = pick_step(px_per_img_x);
    let mut ix: u32 = 0;
    while ix <= iw {
        let sx: f32 = rect.get_x() + ix as f32 * px_per_img_x;
        if sx >= bounds.get_x() + RULER_LEFT_W && sx <= bounds.get_x() + bounds.get_width() - 4.0 {
            stroke(
                list,
                Point::new(sx, bounds.get_y() + RULER_TOP_H - 7.0),
                Point::new(sx, bounds.get_y() + RULER_TOP_H),
                tick_col,
                1.0,
            );
            if sx + 38.0 <= bounds.get_x() + bounds.get_width() {
                list.push(DrawCommand::TextRun {
                    rect: Rect::new(sx + 2.0, bounds.get_y() + 2.0, 36.0, 11.0),
                    text: ix.to_string(),
                    style,
                });
            }
        }
        ix = ix.saturating_add(step_x);
    }
    let step_y: u32 = pick_step(px_per_img_y);
    let mut iy: u32 = 0;
    while iy <= ih {
        let sy: f32 = rect.get_y() + iy as f32 * px_per_img_y;
        if sy >= bounds.get_y() + RULER_TOP_H + 2.0
            && sy <= bounds.get_y() + bounds.get_height() - 4.0
        {
            stroke(
                list,
                Point::new(bounds.get_x() + RULER_LEFT_W - 6.0, sy),
                Point::new(bounds.get_x() + RULER_LEFT_W, sy),
                tick_col,
                1.0,
            );
            if sy + 12.0 <= bounds.get_y() + bounds.get_height() {
                list.push(DrawCommand::TextRun {
                    rect: Rect::new(bounds.get_x() + 2.0, sy + 1.0, 21.0, 11.0),
                    text: iy.to_string(),
                    style,
                });
            }
        }
        iy = iy.saturating_add(step_y);
    }
    if let Some((hx, hy)) = hover {
        let accent: Color = Color::hex(0x6ee7d8);
        if hx >= bounds.get_x() + RULER_LEFT_W {
            stroke(
                list,
                Point::new(hx, bounds.get_y()),
                Point::new(hx, bounds.get_y() + RULER_TOP_H),
                accent,
                1.5,
            );
        }
        if hy >= bounds.get_y() + RULER_TOP_H {
            stroke(
                list,
                Point::new(bounds.get_x(), hy),
                Point::new(bounds.get_x() + RULER_LEFT_W, hy),
                accent,
                1.5,
            );
        }
    }
}

/// Draw the floating bottom-right Navigator mini-preview with live viewport indicator box.
///
/// # Arguments
///
/// - `&mut DisplayList` - Target display list.
/// - `Rect` - Canvas bounds.
/// - `Rect` - Displayed image rectangle.
/// - `&ImageBuffer` - Current composite buffer.
fn draw_navigator_overlay(list: &mut DisplayList, bounds: Rect, rect: Rect, buffer: &ImageBuffer) {
    if bounds.get_width() < 220.0 || bounds.get_height() < 180.0 {
        return;
    }
    let (outer, thumb): (Rect, Rect) = navigator_rects(bounds, buffer);
    list.push(DrawCommand::FillRoundedRect {
        rect: outer,
        color: Color::rgba(14, 18, 25, 232),
        radius: CornerRadius::all(6.0),
        border: Border::new(1.0, Color::rgba(110, 231, 216, 165)),
    });
    let mut style: TextStyle = TextStyle::default();
    let _: &mut TextStyle = style
        .set_font_size(9.5)
        .set_color(Color::hex(0x6ee7d8))
        .set_line_height(1.15)
        .set_overflow(TextOverflow::Clip);
    list.push(DrawCommand::TextRun {
        rect: Rect::new(outer.get_x() + 7.0, outer.get_y() + 3.0, 56.0, 12.0),
        text: NAV_LABEL.to_owned(),
        style,
    });
    list.push(DrawCommand::Image {
        rect: thumb,
        buffer: buffer.clone(),
        radius: CornerRadius::all(2.0),
        opacity: 1.0,
    });
    if rect.get_width() > 1.0 && rect.get_height() > 1.0 {
        let u0: f32 = ((bounds.get_x() - rect.get_x()) / rect.get_width()).clamp(0.0, 1.0);
        let v0: f32 = ((bounds.get_y() - rect.get_y()) / rect.get_height()).clamp(0.0, 1.0);
        let u1: f32 = ((bounds.get_x() + bounds.get_width() - rect.get_x()) / rect.get_width())
            .clamp(0.0, 1.0);
        let v1: f32 = ((bounds.get_y() + bounds.get_height() - rect.get_y()) / rect.get_height())
            .clamp(0.0, 1.0);
        let vx0: f32 = thumb.get_x() + u0 * thumb.get_width();
        let vy0: f32 = thumb.get_y() + v0 * thumb.get_height();
        let vx1: f32 = thumb.get_x() + u1 * thumb.get_width();
        let vy1: f32 = thumb.get_y() + v1 * thumb.get_height();
        let box_col: Color = Color::hex(0x6ee7d8);
        for pair in [
            Point::new(vx0, vy0),
            Point::new(vx1, vy0),
            Point::new(vx1, vy1),
            Point::new(vx0, vy1),
            Point::new(vx0, vy0),
        ]
        .windows(2)
        {
            stroke(list, pair[0], pair[1], box_col, 1.5);
        }
    }
}

/// Draw a dual-contrast live brush footprint ring at the pointer hover position.
///
/// # Arguments
///
/// - `&mut DisplayList` - Target display list.
/// - `Rect` - Displayed image rectangle.
/// - `(f32, f32)` - Hover position.
/// - `f32` - Screen-space brush radius.
fn draw_brush_ring(list: &mut DisplayList, rect: Rect, hover: (f32, f32), radius: f32) {
    let (hx, hy): (f32, f32) = hover;
    if hx < rect.get_x()
        || hx > rect.get_x() + rect.get_width()
        || hy < rect.get_y()
        || hy > rect.get_y() + rect.get_height()
    {
        return;
    }
    list.push(DrawCommand::PushClip(rect));
    for (col, width) in [
        (Color::rgba(10, 14, 20, 210), 2.4),
        (Color::hex(0x6ee7d8), 1.1),
    ] {
        let mut prev: Point = Point::new(hx + radius, hy);
        for i in 1..=36 {
            let (s, c): (f32, f32) = (TAU * i as f32 / 36.0).sin_cos();
            let next: Point = Point::new(hx + radius * c, hy + radius * s);
            stroke(list, prev, next, col, width);
            prev = next;
        }
    }
    list.push(DrawCommand::PopClip);
}

/// Append a line segment to the transient overlay.
///
/// # Arguments
///
/// - `&mut DisplayList` - Canvas display list.
/// - `Point` - Start point.
/// - `Point` - End point.
/// - `Color` - Stroke color.
/// - `f32` - Stroke width.
pub(crate) fn stroke(list: &mut DisplayList, a: Point, b: Point, color: Color, width: f32) {
    list.push(DrawCommand::Line {
        from: a,
        to: b,
        color,
        width,
    });
}

/// Draw the axis and the gradient extent without rasterizing a mask.
///
/// # Arguments
///
/// - `&mut DisplayList` - Transient canvas commands.
/// - `Rect` - Displayed image bounds.
/// - `Point` - Fully selected pixel center.
/// - `Point` - Zero coverage pixel center.
/// - `GradientShape` - Linear or circular falloff.
fn ramp_guide(list: &mut DisplayList, rect: Rect, a: Point, b: Point, shape: GradientShape) {
    let dx: f32 = b.get_x() - a.get_x();
    let dy: f32 = b.get_y() - a.get_y();
    let radius: f32 = dx.hypot(dy);
    let shade: Color = Color::rgba(12, 17, 23, 198);
    let light: Color = Color::hex(0x71eed6);
    list.push(DrawCommand::PushClip(rect));
    if radius > 0.0 {
        for (color, weight) in [(shade, 3.0), (light, 1.2)] {
            stroke(list, a, b, color, weight);
            match shape {
                GradientShape::Linear => {
                    let scale: f32 = rect.get_width().hypot(rect.get_height()) / radius;
                    for t in [0.0, 0.5, 1.0] {
                        let x: f32 = a.get_x() + dx * t;
                        let y: f32 = a.get_y() + dy * t;
                        stroke(
                            list,
                            Point::new(x - dy * scale, y + dx * scale),
                            Point::new(x + dy * scale, y - dx * scale),
                            color,
                            weight,
                        );
                    }
                }
                GradientShape::Radial => {
                    let steps: u32 = ((radius.sqrt() * 5.0).ceil() as u32).clamp(24, 192);
                    let mut last: Point = Point::new(a.get_x() + radius, a.get_y());
                    for i in 1..=steps {
                        let angle: f32 = TAU * i as f32 / steps as f32;
                        let (sin, cos): (f32, f32) = angle.sin_cos();
                        let p: Point =
                            Point::new(a.get_x() + cos * radius, a.get_y() + sin * radius);
                        stroke(list, last, p, color, weight);
                        last = p;
                    }
                }
            }
        }
    }
    for center in [b, a] {
        list.push(DrawCommand::Circle {
            center,
            radius: 5.5,
            color: shade,
        });
        list.push(DrawCommand::Circle {
            center,
            radius: 4.0,
            color: light,
        });
    }
    if radius > 0.0 {
        list.push(DrawCommand::Circle {
            center: b,
            radius: 2.6,
            color: shade,
        });
    }
    list.push(DrawCommand::PopClip);
}

/// Render Dual-Project Simultaneous Split View with Active Project A (left) and Secondary Project B (right).
///
/// # Arguments
///
/// - `Desk` - Active editor signals.
/// - `Rect` - Total viewport canvas bounds.
/// - `&mut DisplayList` - Canvas display list.
///
/// # Returns
///
/// - `bool`: `true` if Dual-Project Split View painted both panes, `false` to fall back to single-pane drawing.
fn draw_dual_project(d: Desk, bounds: Rect, list: &mut DisplayList) -> bool {
    let ws: WorkspaceMode = d.extras.workspace.get_untracked();
    if !matches!(
        ws,
        WorkspaceMode::Photo | WorkspaceMode::VideoStudio | WorkspaceMode::Agent
    ) || !d.extras.dual_project.get_untracked()
        || bounds.get_width() <= 200.0
    {
        return false;
    }
    let active_idx: usize = d.extras.active_tab.get_untracked();
    let Some(sec_idx) = d.secondary_tab_index() else {
        return false;
    };
    let pair: Option<(DocumentTab, DocumentTab)> =
        d.extras.tabs.with_ref(|tabs: &Vec<DocumentTab>| {
            Some((tabs.get(active_idx)?.clone(), tabs.get(sec_idx)?.clone()))
        });
    let Some((tab_a, tab_b)) = pair else {
        return false;
    };
    let loc: StudioLocale = d.extras.locale.get_untracked();
    let buf_a: Option<ImageBuffer> = match tab_a.kind {
        ProjectKind::Photo => d.shot.try_get_untracked().map(|snap: Arc<Snapshot>| {
            d.stretch
                .get_untracked()
                .unwrap_or_else(|| snap.buffer.clone())
        }),
        ProjectKind::Video => d
            .extras
            .video_frame
            .get_untracked()
            .or(tab_a.video_frame.clone()),
    };
    let buf_b: Option<ImageBuffer> = match tab_b.kind {
        ProjectKind::Photo => Some(
            tab_b
                .stretch
                .clone()
                .unwrap_or_else(|| tab_b.snapshot.buffer.clone()),
        ),
        ProjectKind::Video => tab_b.video_frame.clone().or_else(|| {
            tab_b.video.as_ref().and_then(|vs: &Arc<VideoSession>| {
                let t: f64 = vs.get_project().get_playhead_sec();
                vs.render_frames_parallel(&[t])
                    .ok()
                    .and_then(|mut frames: Vec<Rgba32FImage>| frames.pop())
                    .map(|f: Rgba32FImage| video_studio::rgba32f_to_buffer(&f))
            })
        }),
    };
    let (Some(img_a), Some(img_b)) = (buf_a, buf_b) else {
        return false;
    };
    let half_w: f32 = (bounds.get_width() - 8.0) * 0.5;
    let left_vp: Rect = Rect::new(bounds.get_x(), bounds.get_y(), half_w, bounds.get_height());
    let right_vp: Rect = Rect::new(
        bounds.get_x() + half_w + 8.0,
        bounds.get_y(),
        half_w,
        bounds.get_height(),
    );
    let rect_a: Rect = stage_for(d, left_vp, &img_a);
    let rect_b: Rect = stage_for(d, right_vp, &img_b);
    let kind_a: &str = match tab_a.kind {
        ProjectKind::Photo => KIND_BADGE_PHOTO,
        ProjectKind::Video => KIND_BADGE_VIDEO,
    };
    let kind_b: &str = match tab_b.kind {
        ProjectKind::Photo => KIND_BADGE_PHOTO,
        ProjectKind::Video => KIND_BADGE_VIDEO,
    };
    let badge_a: String = format!(
        "A · {} [{kind_a}]",
        shell::localize_tab_title(&tab_a.title, loc)
    );
    let badge_b: String = format!(
        "B · {} [{kind_b}]",
        shell::localize_tab_title(&tab_b.title, loc)
    );
    list.push(DrawCommand::PushClip(bounds));
    list.push(DrawCommand::PushClip(left_vp));
    list.push(DrawCommand::FillRoundedRect {
        rect: rect_a,
        color: Color::hex(0x161920),
        radius: CornerRadius::all(0.0),
        border: Border::new(2.0, Color::hex(0x6ee7d8)),
    });
    list.push(DrawCommand::Image {
        rect: rect_a,
        buffer: img_a,
        radius: CornerRadius::all(0.0),
        opacity: 1.0,
    });
    draw_canvas_badge(
        list,
        left_vp.get_x() + 10.0,
        left_vp.get_y() + 10.0,
        &badge_a,
        Color::hex(0x6ee7d8),
    );
    list.push(DrawCommand::PopClip);
    stroke(
        list,
        Point::new(bounds.get_x() + half_w + 4.0, bounds.get_y()),
        Point::new(
            bounds.get_x() + half_w + 4.0,
            bounds.get_y() + bounds.get_height(),
        ),
        Color::hex(0x6ee7d8),
        2.0,
    );
    list.push(DrawCommand::PushClip(right_vp));
    list.push(DrawCommand::FillRoundedRect {
        rect: rect_b,
        color: Color::hex(0x161920),
        radius: CornerRadius::all(0.0),
        border: Border::new(1.5, Color::rgba(148, 163, 184, 140)),
    });
    list.push(DrawCommand::Image {
        rect: rect_b,
        buffer: img_b,
        radius: CornerRadius::all(0.0),
        opacity: 1.0,
    });
    draw_canvas_badge(
        list,
        right_vp.get_x() + 10.0,
        right_vp.get_y() + 10.0,
        &badge_b,
        Color::hex(0x94a3b8),
    );
    list.push(DrawCommand::PopClip);
    list.push(DrawCommand::PopClip);
    true
}

/// Draw the selected preview and active gesture without changing the image.
///
/// # Arguments
///
/// - `Desk` - Editor signals.
/// - `Rect` - Canvas bounds.
/// - `&mut DisplayList` - Canvas display list.
fn draw(d: Desk, bounds: Rect, list: &mut DisplayList) {
    let Some(snap) = d.shot.try_get_untracked() else {
        return;
    };
    let comparing: bool = d.compare.get_untracked();
    let cmp_mode: CompareMode = d.extras.compare_mode.get_untracked();
    let ab_mode: bool = d.extras.ab_compare.get_untracked();
    let ref_buf: ImageBuffer =
        if ab_mode && let Some(ab_snap) = d.extras.ab_snapshot.get_untracked() {
            ab_snap.buffer.clone()
        } else {
            d.before.get_untracked()
        };
    let data: bool = d.library.get_untracked() == DATA_PAGE;
    let (buffer, warning): (ImageBuffer, Option<ImageBuffer>) = if comparing {
        (ref_buf.clone(), None)
    } else if let Some(draft) = d.draft.get_untracked() {
        (draft, None)
    } else if let Some((_, source)) = d.stack_view.get_untracked() {
        (source, None)
    } else if data
        && d.metric_tab.get_untracked() == 0
        && let Some(proof) = d.gray.get_untracked()
    {
        (proof, None)
    } else {
        let image: ImageBuffer = d
            .stretch
            .get_untracked()
            .unwrap_or_else(|| snap.buffer.clone());
        let overlay: Option<ImageBuffer> = if data
            && d.metric_tab.get_untracked() == information::LEVELS_TAB
            && let RangeWarning::Visible(texture) = d.warning.get_untracked()
        {
            Some(texture)
        } else {
            None
        };
        (image, overlay)
    };
    let diag_tex: Option<ImageBuffer> = if !comparing {
        d.extras.diag_texture.get_untracked()
    } else {
        None
    };
    let (left_lbl, right_lbl): (&str, &str) =
        if ab_mode && d.extras.ab_snapshot.get_untracked().is_some() {
            (BADGE_SNAP_A, BADGE_SNAP_B)
        } else {
            (BADGE_BEFORE, BADGE_AFTER)
        };
    list.push(DrawCommand::PushClip(bounds));
    if cmp_mode == CompareMode::SideBySide && !comparing && bounds.get_width() > 160.0 {
        let half_w: f32 = (bounds.get_width() - 6.0) * 0.5;
        let left_vp: Rect = Rect::new(bounds.get_x(), bounds.get_y(), half_w, bounds.get_height());
        let right_vp: Rect = Rect::new(
            bounds.get_x() + half_w + 6.0,
            bounds.get_y(),
            half_w,
            bounds.get_height(),
        );
        let l_rect: Rect = stage_for(d, left_vp, &ref_buf);
        let r_rect: Rect = stage_for(d, right_vp, &buffer);
        list.push(DrawCommand::PushClip(left_vp));
        list.push(DrawCommand::FillRoundedRect {
            rect: l_rect,
            color: Color::hex(0x161920),
            radius: CornerRadius::all(0.0),
            border: Border::new(1.0, Color::rgba(140, 165, 195, 56)),
        });
        list.push(DrawCommand::Image {
            rect: l_rect,
            buffer: ref_buf,
            radius: CornerRadius::all(0.0),
            opacity: 1.0,
        });
        draw_canvas_badge(
            list,
            left_vp.get_x() + 10.0,
            left_vp.get_y() + 10.0,
            left_lbl,
            Color::hex(0x94a3b8),
        );
        list.push(DrawCommand::PopClip);
        stroke(
            list,
            Point::new(bounds.get_x() + half_w + 3.0, bounds.get_y()),
            Point::new(
                bounds.get_x() + half_w + 3.0,
                bounds.get_y() + bounds.get_height(),
            ),
            Color::hex(0x6ee7d8),
            1.5,
        );
        list.push(DrawCommand::PushClip(right_vp));
        list.push(DrawCommand::FillRoundedRect {
            rect: r_rect,
            color: Color::hex(0x161920),
            radius: CornerRadius::all(0.0),
            border: Border::new(1.0, Color::rgba(140, 165, 195, 56)),
        });
        list.push(DrawCommand::Image {
            rect: r_rect,
            buffer: buffer.clone(),
            radius: CornerRadius::all(0.0),
            opacity: 1.0,
        });
        if let Some(diag) = diag_tex {
            list.push(DrawCommand::Image {
                rect: r_rect,
                buffer: diag,
                radius: CornerRadius::all(0.0),
                opacity: 1.0,
            });
        }
        draw_canvas_badge(
            list,
            right_vp.get_x() + 10.0,
            right_vp.get_y() + 10.0,
            right_lbl,
            Color::hex(0x6ee7d8),
        );
        list.push(DrawCommand::PopClip);
        list.push(DrawCommand::PopClip);
        return;
    }
    let rect: Rect = stage(d, bounds);
    list.push(DrawCommand::FillRoundedRect {
        rect,
        color: Color::hex(0x161920),
        radius: CornerRadius::all(0.0),
        border: Border::new(1.0, Color::rgba(140, 165, 195, 56)),
    });
    for layer_buf in [Some(buffer.clone()), warning, diag_tex]
        .into_iter()
        .flatten()
    {
        list.push(DrawCommand::Image {
            rect,
            buffer: layer_buf,
            radius: CornerRadius::all(0.0),
            opacity: 1.0,
        });
    }
    let split_active: bool =
        cmp_mode == CompareMode::SplitWipe && !comparing && rect.get_width() > 20.0;
    let wipe_x: f32 = if split_active {
        let frac: f32 = d.extras.split_wipe_x.get_untracked().clamp(0.05, 0.95);
        let wx: f32 = rect.get_x() + rect.get_width() * frac;
        let left_clip: Rect = Rect::new(
            rect.get_x(),
            rect.get_y(),
            (wx - rect.get_x()).max(0.0),
            rect.get_height(),
        );
        list.push(DrawCommand::PushClip(left_clip));
        list.push(DrawCommand::Image {
            rect,
            buffer: ref_buf,
            radius: CornerRadius::all(0.0),
            opacity: 1.0,
        });
        list.push(DrawCommand::PopClip);
        wx
    } else {
        0.0
    };
    let (w, h): (u32, u32) = snap.doc.active_image().dimensions();
    if !comparing {
        if d.extras.quick_mask.get_untracked() {
            if let Some(ruby) = &snap.rubylith_texture {
                list.push(DrawCommand::Image {
                    rect,
                    buffer: ruby.clone(),
                    radius: CornerRadius::all(0.0),
                    opacity: 1.0,
                });
            } else {
                list.push(DrawCommand::FillRoundedRect {
                    rect,
                    color: Color::rgba(220, 38, 38, 42),
                    radius: CornerRadius::all(0.0),
                    border: Border::new(1.5, Color::rgba(248, 113, 113, 210)),
                });
            }
        }
        if (!data || (w >= 32 && h >= 32))
            && let Some(ants) = &snap.ants_texture
        {
            list.push(DrawCommand::Image {
                rect,
                buffer: ants.clone(),
                radius: CornerRadius::all(0.0),
                opacity: 1.0,
            });
        }
    }
    if split_active {
        stroke(
            list,
            Point::new(wipe_x, rect.get_y()),
            Point::new(wipe_x, rect.get_y() + rect.get_height()),
            Color::rgba(10, 14, 20, 220),
            4.0,
        );
        stroke(
            list,
            Point::new(wipe_x, rect.get_y()),
            Point::new(wipe_x, rect.get_y() + rect.get_height()),
            Color::hex(0x6ee7d8),
            2.0,
        );
        let cy: f32 = rect.get_y() + rect.get_height() * 0.5;
        list.push(DrawCommand::Circle {
            center: Point::new(wipe_x, cy),
            radius: 11.0,
            color: Color::rgba(12, 16, 23, 235),
        });
        list.push(DrawCommand::Circle {
            center: Point::new(wipe_x, cy),
            radius: 8.5,
            color: Color::hex(0x6ee7d8),
        });
        list.push(DrawCommand::Circle {
            center: Point::new(wipe_x, cy),
            radius: 5.0,
            color: Color::hex(0x0f172a),
        });
        let badge_y: f32 = (rect.get_y() + 8.0).max(bounds.get_y() + RULER_TOP_H + 6.0);
        draw_canvas_badge(
            list,
            (rect.get_x() + 8.0).max(bounds.get_x() + RULER_LEFT_W + 6.0),
            badge_y,
            left_lbl,
            Color::hex(0x94a3b8),
        );
        draw_canvas_badge(
            list,
            (wipe_x + 10.0).min(rect.get_x() + rect.get_width() - 62.0),
            badge_y,
            right_lbl,
            Color::hex(0x6ee7d8),
        );
    }
    draw_guides(list, rect, d.extras.guide_mode.get_untracked(), (w, h));
    if let Some(cb) = d.extras.crop_box.get_untracked() {
        draw_crop_overlay(list, rect, cb);
    }
    let pins: Vec<(u32, u32)> = d.extras.color_pins.get_untracked();
    draw_color_pins(list, rect, (w, h), &pins);
    let point: &dyn Fn((f32, f32)) -> Point = &|(x, y): (f32, f32)| {
        Point::new(
            rect.get_x() + x / w as f32 * rect.get_width(),
            rect.get_y() + y / h as f32 * rect.get_height(),
        )
    };
    let tool: usize = d.tool.get_untracked();
    let path: Vec<(f32, f32)> = d.trail.get_untracked();
    if data || d.tool_panel.get_untracked() == ToolPanel::ColorRange {
        if (!data || d.metric_tab.get_untracked() == 2)
            && !comparing
            && let Some((x, y)) = d.probe.get_untracked()
        {
            stamp_guide(
                list,
                rect,
                point((x as f32 + 0.5, y as f32 + 0.5)),
                None,
                1.0,
            );
        }
    } else if d.tool_panel.get_untracked() == ToolPanel::Stamp {
        if !comparing && let Some((sx, sy)) = d.stamp_origin.get_untracked() {
            let radius: f32 = (d.radius.get_untracked() * rect.get_width() / w as f32).max(1.0);
            let mut source: (f32, f32) = (sx as f32 + 0.5, sy as f32 + 0.5);
            let mut tip: Option<Point> = None;
            if let (Some(&a), Some(&b)) = (path.first(), path.last()) {
                source.0 += b.0 - a.0;
                source.1 += b.1 - a.1;
                tip = Some(point(b));
                let tint: Color = Color::rgba(113, 238, 214, 90);
                for pair in path.windows(2) {
                    stroke(list, point(pair[0]), point(pair[1]), tint, 2.5);
                }
            }
            stamp_guide(list, rect, point(source), tip, radius);
        }
    } else if let (Some(&a), Some(&b)) = (path.first(), path.last()) {
        let color: Color = Color::hex(0x71eed6);
        if d.tool_panel.get_untracked() == ToolPanel::Gradient {
            ramp_guide(
                list,
                rect,
                point(a),
                point(b),
                d.gradient_shape
                    .try_get_untracked()
                    .unwrap_or(GradientShape::Linear),
            );
        } else if (1..=5).contains(&tool) || tool == 14 || (18..=21).contains(&tool) {
            let radius: f32 = (d.radius.get_untracked() * rect.get_width() / w as f32).max(1.0);
            let mut brush: Color = d.color.get_untracked();
            brush.set_alpha((d.amount.get_untracked() * 195.0) as u8);
            list.push(DrawCommand::Circle {
                center: point(a),
                radius,
                color: brush,
            });
            for pair in path.windows(2) {
                stroke(list, point(pair[0]), point(pair[1]), brush, 2.0 * radius);
            }
        } else if tool == 15 {
            for pair in path.windows(2) {
                stroke(list, point(pair[0]), point(pair[1]), color, 1.4);
            }
            if path.len() > 2 {
                stroke(
                    list,
                    point(b),
                    point(a),
                    Color::rgba(113, 238, 214, 140),
                    1.0,
                );
            }
        } else if tool == 9 {
            stroke(list, point(a), point(b), color, 1.6);
            list.push(DrawCommand::Circle {
                center: point(b),
                radius: 4.0,
                color,
            });
        } else if tool == 7 || tool == 13 {
            let (ax, ay): (f32, f32) = a;
            let (bx, by): (f32, f32) = b;
            let cx: f32 = (ax + bx) * 0.5;
            let cy: f32 = (ay + by) * 0.5;
            let rx: f32 = (bx - ax).abs() * 0.5;
            let ry: f32 = (by - ay).abs() * 0.5;
            let mut prev: Point = point((cx + rx, cy));
            for step in 1..=48 {
                let (s, c): (f32, f32) = (TAU * step as f32 / 48.0).sin_cos();
                let next: Point = point((cx + rx * c, cy + ry * s));
                stroke(list, prev, next, color, 1.3);
                prev = next;
            }
        } else if tool > 0 {
            let (ax, ay): (f32, f32) = a;
            let (bx, by): (f32, f32) = b;
            for pair in [a, (bx, ay), b, (ax, by), a].windows(2) {
                stroke(list, point(pair[0]), point(pair[1]), color, 1.3);
            }
        }
    }
    let hover: Option<(f32, f32)> = d.extras.hover_pos.get_untracked();
    if let Some(hpos) = hover
        && is_brush_cursor_tool(d)
    {
        let screen_r: f32 =
            (d.radius.get_untracked() * rect.get_width() / w.max(1) as f32).clamp(3.0, 260.0);
        draw_brush_ring(list, rect, hpos, screen_r);
    }
    if d.extras.show_rulers.get_untracked() {
        draw_pixel_rulers(list, bounds, rect, (w, h), hover);
    }
    if d.extras.show_navigator.get_untracked() {
        draw_navigator_overlay(list, bounds, rect, &buffer);
    }
    list.push(DrawCommand::PopClip);
}

/// Overlay a moving sample cross and a destination footprint without sampling the framebuffer.
///
/// # Arguments
///
/// - `&mut DisplayList` - Preview command buffer.
/// - `Rect` - Displayed image.
/// - `Point` - Source position at the current pointer.
/// - `Option<Point>` - Destination center during a stroke.
/// - `f32` - Brush radius in screen pixels.
fn stamp_guide(list: &mut DisplayList, rect: Rect, source: Point, tip: Option<Point>, radius: f32) {
    list.push(DrawCommand::PushClip(rect));
    let x: f32 = source.get_x();
    let y: f32 = source.get_y();
    for (color, width) in [(Color::hex(0x11181e), 3.4), (Color::hex(0x71eed6), 1.4)] {
        stroke(
            list,
            Point::new(x - 9.0, y),
            Point::new(x + 9.0, y),
            color,
            width,
        );
        stroke(
            list,
            Point::new(x, y - 9.0),
            Point::new(x, y + 9.0),
            color,
            width,
        );
        if let Some(center) = tip {
            let mut last: Point = Point::new(center.get_x() + radius, center.get_y());
            for i in 1..=48 {
                let (s, c): (f32, f32) = (TAU * i as f32 / 48.0).sin_cos();
                let next: Point =
                    Point::new(center.get_x() + radius * c, center.get_y() + radius * s);
                stroke(list, last, next, color, width);
                last = next;
            }
        }
    }
    list.push(DrawCommand::PopClip);
}

/// Pick a source without an edit or submit the entire path as one history entry.
///
/// # Arguments
///
/// - `Desk` - Editor session.
/// - `Vec<(f32, f32)>` - Completed path in image pixel centers.
fn stamp_release(d: Desk, trail: Vec<(f32, f32)>) {
    let Some(&(x, y)) = trail.first() else {
        return;
    };
    let Some(origin) = d.stamp_origin.get_untracked() else {
        d.stamp_origin.set(Some((x as u32, y as u32)));
        d.message(STAMP_READY);
        return;
    };
    let radius: f32 = d.radius.get_untracked();
    let hardness: f32 = d.stamp_hardness.get_untracked();
    let opacity: f32 = d.amount.get_untracked();
    let centers: Vec<(u32, u32)> = trail
        .into_iter()
        .map(|(x, y): (f32, f32)| (x as u32, y as u32))
        .collect();
    d.change(move |doc: &mut Document| {
        doc.edit(Edit::CloneStamp(origin, centers, radius, hardness, opacity))?;
        Ok(STAMP_DONE.into())
    });
}

/// Hit-test the 8 resize handles and interior of an active interactive Crop box.
///
/// # Arguments
///
/// - `Rect` - Displayed image rectangle.
/// - `[f32; 4]` - Normalized `[x0, y0, x1, y1]` crop bounds.
/// - `Point` - Pointer position.
///
/// # Returns
///
/// - `Option<u8>`: Handle index `0..=7` or `8` for interior move.
fn hit_crop_handle(rect: Rect, cb: [f32; 4], p: Point) -> Option<u8> {
    let cx0: f32 = rect.get_x() + cb[0].min(cb[2]).clamp(0.0, 1.0) * rect.get_width();
    let cy0: f32 = rect.get_y() + cb[1].min(cb[3]).clamp(0.0, 1.0) * rect.get_height();
    let cx1: f32 = rect.get_x() + cb[0].max(cb[2]).clamp(0.0, 1.0) * rect.get_width();
    let cy1: f32 = rect.get_y() + cb[1].max(cb[3]).clamp(0.0, 1.0) * rect.get_height();
    let mx: f32 = (cx0 + cx1) * 0.5;
    let my: f32 = (cy0 + cy1) * 0.5;
    let handles: [(f32, f32); 8] = [
        (cx0, cy0),
        (mx, cy0),
        (cx1, cy0),
        (cx1, my),
        (cx1, cy1),
        (mx, cy1),
        (cx0, cy1),
        (cx0, my),
    ];
    for (idx, (hx, hy)) in handles.into_iter().enumerate() {
        if (p.get_x() - hx).abs() <= 12.0 && (p.get_y() - hy).abs() <= 12.0 {
            return Some(idx as u8);
        }
    }
    if p.get_x() >= cx0 && p.get_x() <= cx1 && p.get_y() >= cy0 && p.get_y() <= cy1 {
        return Some(8);
    }
    None
}

/// Update an active Crop box rectangle during a handle or interior drag.
///
/// # Arguments
///
/// - `u8` - Active handle index (`0..=7` or `8` for move).
/// - `f32` - Drag start normalized X.
/// - `f32` - Drag start normalized Y.
/// - `[f32; 4]` - Crop bounds at drag start.
/// - `f32` - Current normalized X.
/// - `f32` - Current normalized Y.
///
/// # Returns
///
/// - `[f32; 4]`: Updated clamped normalized crop bounds.
fn drag_crop_box(handle: u8, sx: f32, sy: f32, orig: [f32; 4], nx: f32, ny: f32) -> [f32; 4] {
    let min_span: f32 = 0.04;
    let mut x0: f32 = orig[0].min(orig[2]).clamp(0.0, 1.0);
    let mut y0: f32 = orig[1].min(orig[3]).clamp(0.0, 1.0);
    let mut x1: f32 = orig[0].max(orig[2]).clamp(0.0, 1.0);
    let mut y1: f32 = orig[1].max(orig[3]).clamp(0.0, 1.0);
    let cx: f32 = nx.clamp(0.0, 1.0);
    let cy: f32 = ny.clamp(0.0, 1.0);
    match handle {
        0 => {
            x0 = cx.min(x1 - min_span);
            y0 = cy.min(y1 - min_span);
        }
        1 => {
            y0 = cy.min(y1 - min_span);
        }
        2 => {
            x1 = cx.max(x0 + min_span);
            y0 = cy.min(y1 - min_span);
        }
        3 => {
            x1 = cx.max(x0 + min_span);
        }
        4 => {
            x1 = cx.max(x0 + min_span);
            y1 = cy.max(y0 + min_span);
        }
        5 => {
            y1 = cy.max(y0 + min_span);
        }
        6 => {
            x0 = cx.min(x1 - min_span);
            y1 = cy.max(y0 + min_span);
        }
        7 => {
            x0 = cx.min(x1 - min_span);
        }
        _ => {
            let bw: f32 = x1 - x0;
            let bh: f32 = y1 - y0;
            let dx: f32 = (nx - sx).clamp(-x0, 1.0 - x1);
            let dy: f32 = (ny - sy).clamp(-y0, 1.0 - y1);
            x0 = (x0 + dx).clamp(0.0, 1.0 - bw);
            y0 = (y0 + dy).clamp(0.0, 1.0 - bh);
            x1 = x0 + bw;
            y1 = y0 + bh;
        }
    }
    [x0, y0, x1, y1]
}

/// Pan the main canvas so the clicked point inside the Navigator thumbnail centers in the viewport.
///
/// # Arguments
///
/// - `Desk` - Editor signals.
/// - `Rect` - Canvas bounds.
/// - `Point` - Pointer position inside the Navigator thumbnail.
fn pan_from_navigator(d: Desk, bounds: Rect, p: Point) {
    let Some(snap) = d.shot.try_get_untracked() else {
        return;
    };
    let (_, thumb): (Rect, Rect) = navigator_rects(bounds, &snap.buffer);
    if thumb.get_width() <= 1.0 || thumb.get_height() <= 1.0 {
        return;
    }
    let u: f32 = ((p.get_x() - thumb.get_x()) / thumb.get_width()).clamp(0.0, 1.0);
    let v: f32 = ((p.get_y() - thumb.get_y()) / thumb.get_height()).clamp(0.0, 1.0);
    let rect: Rect = stage(d, bounds);
    let new_px: f32 = (0.5 - u) * rect.get_width();
    let new_py: f32 = (0.5 - v) * rect.get_height();
    d.pan.set((new_px, new_py));
}

/// Map an input sample into image coordinates or update panning.
///
/// # Arguments
///
/// - `Desk` - Editor signals.
/// - `Rect` - Canvas bounds.
/// - `Point` - Pointer position.
/// - `bool` - Beginning of gesture.
/// - `bool` - End of gesture.
fn pointer(d: Desk, bounds: Rect, p: Point, down: bool, up: bool) {
    if d.busy.get_untracked() || d.draft.get_untracked().is_some() {
        return;
    }
    let tool: usize = d.tool.get_untracked();
    if d.compare.get_untracked() && tool != 0 && !d.extras.space_pan.get_untracked() {
        return;
    }
    let rect: Rect = stage(d, bounds);
    if rect.get_width() <= 0.0 || rect.get_height() <= 0.0 {
        return;
    }
    let Some(snap) = d.shot.try_get_untracked() else {
        return;
    };
    let (w, h): (u32, u32) = snap.doc.active_image().dimensions();
    let x: f32 = (p.get_x() - rect.get_x()) / rect.get_width() * w as f32;
    let y: f32 = (p.get_y() - rect.get_y()) / rect.get_height() * h as f32;
    if d.extras.pin_mode.get_untracked() {
        if down && (0.0..w as f32).contains(&x) && (0.0..h as f32).contains(&y) {
            let ix: u32 = x as u32;
            let iy: u32 = y as u32;
            let mut pins: Vec<(u32, u32)> = d.extras.color_pins.get_untracked();
            if pins.len() >= 4 {
                let _: (u32, u32) = pins.remove(0);
            }
            pins.push((ix, iy));
            let count: usize = pins.len();
            let _: bool = d.extras.color_pins.set(pins);
            let _: bool = d.probe.set_if_changed(Some((ix, iy)));
            let _: bool = d.extras.pin_mode.set(false);
            d.message(&format!("已放置色彩探针 #{count} ({ix}, {iy})"));
        }
        return;
    }
    let data: bool = d.library.get_untracked() == DATA_PAGE;
    if data || d.tool_panel.get_untracked() == ToolPanel::ColorRange {
        if down && (0.0..w as f32).contains(&x) && (0.0..h as f32).contains(&y) {
            d.probe.set_if_changed(Some((x as u32, y as u32)));
            if data {
                d.metric_tab.set_if_changed(2);
            }
        }
        return;
    }
    let ramp: bool = d.tool_panel.get_untracked() == ToolPanel::Gradient;
    let stamp: bool = d.tool_panel.get_untracked() == ToolPanel::Stamp;
    let pan: bool = d.extras.space_pan.get_untracked() || (tool == 0 && !ramp && !stamp);
    if !pan && d.stack_view.get_untracked().is_some() {
        return;
    }
    if down && !pan && (!(0.0..w as f32).contains(&x) || !(0.0..h as f32).contains(&y)) {
        d.trail.set(Vec::new());
        return;
    }
    let point: (f32, f32) = if pan {
        (p.get_x(), p.get_y())
    } else if ramp || stamp {
        (
            x.floor().clamp(0.0, (w - 1) as f32) + 0.5,
            y.floor().clamp(0.0, (h - 1) as f32) + 0.5,
        )
    } else {
        (x.clamp(0.0, (w - 1) as f32), y.clamp(0.0, (h - 1) as f32))
    };
    if down {
        d.trail.set(vec![point]);
        return;
    }
    let mut last: Option<(f32, f32)> = None;
    let mut completed: Vec<(f32, f32)> = Vec::new();
    let mut overflow: bool = false;
    d.trail.update(|path: &mut Vec<(f32, f32)>| {
        last = path.last().copied();
        if last.is_none() {
            return false;
        }
        if pan {
            path.clear();
        } else if ramp && path.len() == 2 {
            path[1] = point;
        }
        if pan || path.last() != Some(&point) {
            if stamp && path.len() >= 65_536 {
                path.clear();
                overflow = true;
                return true;
            }
            path.push(point);
        }
        if up {
            completed = take(path);
        }
        true
    });
    if overflow {
        d.message(STAMP_LIMIT);
    } else if up && stamp {
        stamp_release(d, completed);
    } else if pan && let Some((u, v)) = last {
        let (a, b): (f32, f32) = d.pan.get_untracked();
        d.pan.set((a + point.0 - u, b + point.1 - v));
    } else if up && ramp {
        if let (Some(&(x, y)), Some(&(u, v))) = (completed.first(), completed.last()) {
            apply_ramp(d, (x as u32, y as u32), (u as u32, v as u32));
        }
    } else if up {
        complete(d, completed, tool);
    }
}

/// Connect drawing, zoom and pointer input to one retained node.
///
/// # Arguments
///
/// - `Desk` - Editor signals.
///
/// # Returns
///
/// - `NodeId`: Interactive canvas.
pub(crate) fn viewport(d: Desk) -> NodeId {
    let bounds: Rc<Cell<Rect>> = Rc::new(Cell::new(Rect::default()));
    let painting: Rc<Cell<Rect>> = bounds.clone();
    let last_cursor: Rc<Cell<Option<(f32, f32)>>> = Rc::new(Cell::new(None));
    let wipe_drag: Rc<Cell<bool>> = Rc::new(Cell::new(false));
    let nav_drag: Rc<Cell<bool>> = Rc::new(Cell::new(false));
    let crop_drag: CropDragState = Rc::new(Cell::new(None));
    let painter = move |rect: Rect, list: &mut DisplayList| {
        painting.set(rect);
        if draw_dual_project(d, rect, list) {
            return;
        }
        if d.extras.workspace.get_untracked() == WorkspaceMode::VideoStudio {
            video_studio::draw_video_canvas(d, rect, list);
            return;
        }
        #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
        #[cfg(not(target_env = "ohos"))]
        if d.library.get_untracked() == cut::PAGE {
            cut::draw_frame(d.cut, rect, list);
            return;
        }
        draw(d, rect, list);
    };
    let handle = move |event: &Event| {
        let b: Rect = bounds.get();
        let ws_now: WorkspaceMode = d.extras.workspace.get_untracked();
        if let EventKind::PointerDown(p) = event.get_kind()
            && matches!(
                ws_now,
                WorkspaceMode::Photo | WorkspaceMode::VideoStudio | WorkspaceMode::Agent
            )
            && d.extras.dual_project.get_untracked()
            && b.get_width() > 200.0
            && p.get_x() > b.get_x() + b.get_width() * 0.5
        {
            d.focus_dual_secondary();
            return;
        }
        if d.extras.workspace.get_untracked() == WorkspaceMode::VideoStudio {
            video_studio::handle_video_viewport_event(d, event);
            return;
        }
        #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
        #[cfg(not(target_env = "ohos"))]
        if d.library.get_untracked() == cut::PAGE {
            cut::gesture(d, b, event);
            return;
        }
        match event.get_kind() {
            EventKind::PointerDown(p) => {
                last_cursor.set(Some((p.get_x(), p.get_y())));
                if d.extras.show_navigator.get_untracked()
                    && let Some(snap) = d.shot.try_get_untracked()
                {
                    let (outer, _): (Rect, Rect) = navigator_rects(b, &snap.buffer);
                    if p.get_x() >= outer.get_x()
                        && p.get_x() <= outer.get_x() + outer.get_width()
                        && p.get_y() >= outer.get_y()
                        && p.get_y() <= outer.get_y() + outer.get_height()
                    {
                        nav_drag.set(true);
                        pan_from_navigator(d, b, *p);
                        return;
                    }
                }
                let rect: Rect = stage(d, b);
                if d.extras.compare_mode.get_untracked() == CompareMode::SplitWipe
                    && rect.get_width() > 20.0
                {
                    let frac: f32 = d.extras.split_wipe_x.get_untracked().clamp(0.05, 0.95);
                    let wipe_x: f32 = rect.get_x() + rect.get_width() * frac;
                    if (p.get_x() - wipe_x).abs() <= 14.0 {
                        wipe_drag.set(true);
                        let next_f: f32 =
                            ((p.get_x() - rect.get_x()) / rect.get_width()).clamp(0.05, 0.95);
                        let _: bool = d.extras.split_wipe_x.set_if_changed(next_f);
                        return;
                    }
                }
                if let Some(cb) = d.extras.crop_box.get_untracked()
                    && rect.get_width() > 4.0
                    && rect.get_height() > 4.0
                    && let Some(h_idx) = hit_crop_handle(rect, cb, *p)
                {
                    let sx: f32 = (p.get_x() - rect.get_x()) / rect.get_width();
                    let sy: f32 = (p.get_y() - rect.get_y()) / rect.get_height();
                    crop_drag.set(Some((h_idx, sx, sy, cb)));
                    return;
                }
                pointer(d, b, *p, true, false);
            }
            EventKind::PointerMove(p) => {
                last_cursor.set(Some((p.get_x(), p.get_y())));
                if d.extras.show_rulers.get_untracked() || is_brush_cursor_tool(d) {
                    let _: bool = d
                        .extras
                        .hover_pos
                        .set_if_changed(Some((p.get_x(), p.get_y())));
                }
                if nav_drag.get() {
                    pan_from_navigator(d, b, *p);
                    return;
                }
                let rect: Rect = stage(d, b);
                if wipe_drag.get() && rect.get_width() > 4.0 {
                    let next_f: f32 =
                        ((p.get_x() - rect.get_x()) / rect.get_width()).clamp(0.05, 0.95);
                    let _: bool = d.extras.split_wipe_x.set_if_changed(next_f);
                    return;
                }
                if let Some((h_idx, sx, sy, orig)) = crop_drag.get()
                    && rect.get_width() > 4.0
                    && rect.get_height() > 4.0
                {
                    let nx: f32 = (p.get_x() - rect.get_x()) / rect.get_width();
                    let ny: f32 = (p.get_y() - rect.get_y()) / rect.get_height();
                    let updated: [f32; 4] = drag_crop_box(h_idx, sx, sy, orig, nx, ny);
                    let _: bool = d.extras.crop_box.set(Some(updated));
                    return;
                }
                pointer(d, b, *p, false, false);
            }
            EventKind::PointerUp(p) => {
                if nav_drag.replace(false) || wipe_drag.replace(false) || crop_drag.take().is_some()
                {
                    return;
                }
                pointer(d, b, *p, false, true);
            }
            EventKind::PointerCancel | EventKind::PointerLeave => {
                nav_drag.set(false);
                wipe_drag.set(false);
                crop_drag.set(None);
                last_cursor.set(None);
                let _: bool = d.extras.hover_pos.set_if_changed(None);
                d.trail.set(Vec::new());
            }
            EventKind::Scroll(delta) => {
                let factor: f32 = (-delta.get_y() * 0.008).clamp(-0.4, 0.4).exp();
                let anchor: Point = if let Some((hx, hy)) = last_cursor.get() {
                    Point::new(hx, hy)
                } else {
                    Point::new(
                        b.get_x() + b.get_width() * 0.5,
                        b.get_y() + b.get_height() * 0.5,
                    )
                };
                zoom_at(d, b, anchor, factor);
            }
            EventKind::KeyDown(KeyCode::Escape, _)
            | EventKind::KeyDown(KeyCode::Enter, _)
            | EventKind::KeyDown(KeyCode::Space, _) => {
                let _: bool = dispatch_studio_hotkey(d, event);
            }
            EventKind::KeyDown(KeyCode::Character(ch), mods) => {
                if dispatch_studio_hotkey(d, event) {
                    return;
                }
                if !mods.get_ctrl() && !mods.get_meta() && !studio_modals::any_modal_open(d) {
                    let lower: char = ch.to_ascii_lowercase();
                    if matches!(lower, 'b' | 'e' | 'h' | 'v' | 'c' | 'i' | 'm') {
                        d.trail.set(Vec::new());
                        d.stamp_origin.set_if_changed(None);
                        d.tool_panel.set(ToolPanel::Shelf);
                        if lower != 'c' {
                            let _: bool = d.extras.crop_box.set_if_changed(None);
                        }
                    }
                    match lower {
                        'b' => {
                            d.tool.set(1);
                        }
                        'e' => {
                            d.tool.set(2);
                        }
                        'h' => {
                            d.tool.set(0);
                        }
                        'm' => {
                            d.tool.set(6);
                        }
                        'c' => {
                            d.tool.set(8);
                            start_crop_box(d);
                        }
                        'v' => {
                            d.tool.set(9);
                        }
                        'i' => {
                            d.tool.set(11);
                        }
                        '0' => d.fit(),
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    };
    let style: Style = style! {
        Flex::Grow(FlexFactor::One)
        Flex::Basis(Length::Number(0.0))
        Width::Min(Length::Number(0.0))
        Height::Min(Length::Number(0.0))
        Flex::AlignSelf(AlignSelf::Stretch)
        Interact::StopScroll(Toggle::On)
        Layout::Overflow(Overflow::Hidden)
        Paint::Background(Color::hex(0x0b0d11))
    };
    let node: NodeId = view! { canvas{style:style focusable:true role:A11yRole::Image a11y_label:CANVAS_LABEL.to_string() painter:painter } };
    let mut ctx: Context = Context::current();
    ctx.bind_style(node, move || {
        let preset: StudioTheme = d.extras.studio_theme.get();
        let tok: ThemeTokens = live_theme();
        let bg: Color = stage_bg(preset, tok);
        style! {
            style
            Paint::Background(bg)
        }
    });
    ctx.get_scene().with_write(
        |tree: &mut SceneTree| UiThemeState::mark_owned(tree, &[node]),
        (),
    );
    ctx.on_pointer_down(node, handle.clone());
    ctx.on_pointer_up(node, handle.clone());
    ctx.on_pointer_move(node, handle.clone());
    ctx.on_pointer_cancel(node, handle.clone());
    ctx.on_pointer_leave(node, handle.clone());
    ctx.on_scroll(node, handle.clone());
    ctx.on_key(node, handle);
    ctx.on_context_menu(node, move |_: &Event| {
        let _: bool = d.extras.ctx_menu_open.set(true);
    });
    watch(node, move || {
        let ws: WorkspaceMode = d.extras.workspace.get();
        let _: bool = d.extras.dual_project.get();
        let _: Option<usize> = d.extras.dual_secondary_tab.get();
        let _: usize = d.extras.active_tab.get();
        let _: usize = d.extras.tabs.with_ref(Vec::len);
        if ws == WorkspaceMode::VideoStudio {
            let _: Option<ImageBuffer> = d.extras.video_frame.get();
            let _: f32 = d.extras.video_zoom.get();
            let _: (f32, f32) = d.extras.video_pan.get();
            return;
        }
        let _: Option<Arc<Snapshot>> = d.shot.try_get();
        let _: bool = d.compare.get();
        let _: CompareMode = d.extras.compare_mode.get();
        let _: f32 = d.extras.split_wipe_x.get();
        let _: Option<ImageBuffer> = d.extras.diag_texture.get();
        let _: CanvasGuideMode = d.extras.guide_mode.get();
        let _: bool = d.extras.show_rulers.get();
        let _: bool = d.extras.quick_mask.get();
        let _: bool = d.extras.show_navigator.get();
        let _: Option<(f32, f32)> = d.extras.hover_pos.get();
        let _: Option<[f32; 4]> = d.extras.crop_box.get();
        let _: Vec<(u32, u32)> = d.extras.color_pins.get();
        let _: bool = d.extras.ab_compare.get();
        let _: Option<Arc<Snapshot>> = d.extras.ab_snapshot.get();
        let _: f32 = d.radius.get();
        let _: Option<ImageBuffer> = d.draft.get();
        let _: Option<ImageBuffer> = d.stretch.get();
        let _: Option<(usize, ImageBuffer)> = d.stack_view.get();
        let _: f32 = d.zoom.get();
        let _: (f32, f32) = d.pan.get();
        let _: Vec<(f32, f32)> = d.trail.get();
        let _: Option<(u32, u32)> = d.stamp_origin.get();
        if d.tool_panel.get() == ToolPanel::ColorRange {
            let _: Option<(u32, u32)> = d.probe.get();
        }
        #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
        #[cfg(not(target_env = "ohos"))]
        if d.library.get() == cut::PAGE {
            let _: Option<ImageBuffer> = d.cut.preview.get();
            let _: Option<(Point, Point)> = d.cut.drag.get();
        }
        if d.library.get() == DATA_PAGE {
            match d.metric_tab.get() {
                0 => {
                    let _: Option<ImageBuffer> = d.gray.get();
                }
                information::LEVELS_TAB => {
                    let _: RangeWarning = d.warning.get();
                }
                2 => {
                    let _: Option<(u32, u32)> = d.probe.get();
                }
                _ => {}
            }
        }
    });
    node
}

/// Invalidate a drawing node when tracked signals change.
///
/// # Arguments
///
/// - `NodeId` - Retained node.
/// - `F` - Dependency tracker.
pub(crate) fn watch<F>(node: NodeId, track: F)
where
    F: Fn() + 'static,
{
    let scene: WeakSceneHandle = Context::current().get_scene().downgrade();
    let (scope, _): (Scope, Effect) = Scope::run(|_: Scope| {
        Effect::new(move || {
            track();
            scene.mark_dirty(node, DIRTY_PAINT);
        })
    });
    Context::current()
        .get_scene()
        .with_write(|tree: &mut SceneTree| tree.attach_scope(node, scope), ());
}

/// Draw pre-rasterized RGB histograms for the committed composite using 1 GPU image command.
///
/// # Arguments
///
/// - `Desk` - Editor signals.
///
/// # Returns
///
/// - `NodeId`: Histogram node.
pub(crate) fn graph(d: Desk) -> NodeId {
    let painter = move |b: Rect, list: &mut DisplayList| {
        if b.get_width() < 4.0 || b.get_height() < 4.0 {
            return;
        }
        let Some(snap) = d.shot.try_get_untracked() else {
            return;
        };
        list.push(DrawCommand::PushClip(b));
        list.push(DrawCommand::Image {
            rect: b,
            buffer: snap.hist_texture.clone(),
            radius: CornerRadius::all(3.0),
            opacity: 1.0,
        });
        list.push(DrawCommand::PopClip);
    };
    let style: Style = style! {
        Width::Size(Length::Percent(100.0))
        Height::Size(Length::Number(72.0))
        Paint::Background(Color::hex(0x0f1217))
        Paint::Radius(Length::Number(3.0))
        Layout::Overflow(Overflow::Hidden)
    };
    let node: NodeId = Context::current().canvas(style, painter);
    watch(node, move || {
        let _: Option<Arc<Snapshot>> = d.shot.try_get();
    });
    node
}
