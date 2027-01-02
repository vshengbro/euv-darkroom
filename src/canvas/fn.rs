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
    let buffer: &ImageBuffer = &snap.buffer;
    let (w, h): (f32, f32) = (buffer.get_width() as f32, buffer.get_height() as f32);
    let scale: f32 = (bounds.get_width() / w).min(bounds.get_height() / h) * d.zoom.get_untracked();
    let (x, y): (f32, f32) = d.pan.get_untracked();
    Rect::new(
        bounds.get_x() + (bounds.get_width() - scale * w) * 0.5 + x,
        bounds.get_y() + (bounds.get_height() - scale * h) * 0.5 + y,
        scale * w,
        scale * h,
    )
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
    let data: bool = d.library.get_untracked() == DATA_PAGE;
    let (buffer, warning): (ImageBuffer, Option<ImageBuffer>) = if comparing {
        (d.before.get_untracked(), None)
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
    let rect: Rect = stage(d, bounds);
    list.push(DrawCommand::PushClip(bounds));
    list.push(DrawCommand::FillRoundedRect {
        rect,
        color: Color::hex(0x161920),
        radius: CornerRadius::all(0.0),
        border: Border::new(1.0, Color::rgba(140, 165, 195, 56)),
    });
    for buffer in [Some(buffer), warning].into_iter().flatten() {
        list.push(DrawCommand::Image {
            rect,
            buffer,
            radius: CornerRadius::all(0.0),
            opacity: 1.0,
        });
    }
    let (w, h): (u32, u32) = snap.doc.active_image().dimensions();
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
    if d.compare.get_untracked() && tool != 0 {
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
    let pan: bool = tool == 0 && !ramp && !stamp;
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
    let painter = move |rect: Rect, list: &mut DisplayList| {
        painting.set(rect);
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
        if d.extras.workspace.get_untracked() == WorkspaceMode::VideoStudio {
            video_studio::handle_video_viewport_event(d, event);
            return;
        }
        #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
        #[cfg(not(target_env = "ohos"))]
        if d.library.get_untracked() == cut::PAGE {
            cut::gesture(d, bounds.get(), event);
            return;
        }
        match event.get_kind() {
            EventKind::PointerDown(p) => pointer(d, bounds.get(), *p, true, false),
            EventKind::PointerMove(p) => pointer(d, bounds.get(), *p, false, false),
            EventKind::PointerUp(p) => pointer(d, bounds.get(), *p, false, true),
            EventKind::PointerCancel
            | EventKind::PointerLeave
            | EventKind::KeyDown(KeyCode::Escape, _) => {
                d.trail.set(Vec::new());
            }
            EventKind::Scroll(delta) => zoom_by(d, (-delta.get_y() * 0.008).clamp(-0.4, 0.4).exp()),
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
    watch(node, move || {
        let ws: WorkspaceMode = d.extras.workspace.get();
        if ws == WorkspaceMode::VideoStudio {
            let _: Option<ImageBuffer> = d.extras.video_frame.get();
            let _: f32 = d.extras.video_zoom.get();
            let _: (f32, f32) = d.extras.video_pan.get();
            return;
        }
        let _: Option<Arc<Snapshot>> = d.shot.try_get();
        let _: bool = d.compare.get();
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
