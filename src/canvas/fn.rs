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
            let p: [f32; 4] = snap.doc.active_image().get_pixel(left, top).0;
            let convert: fn(f32) -> u8 = |v: f32| -> u8 {
                let v: f32 = v.clamp(0.0, 1.0);
                (255.0
                    * if v < 0.0031308 {
                        12.92 * v
                    } else {
                        1.055 * v.powf(1.0 / 2.4) - 0.055
                    })
                .round() as u8
            };
            d.color
                .set(Color::rgb(convert(p[0]), convert(p[1]), convert(p[2])));
            d.message(&format!("RGB   {:.4}   {:.4}   {:.4}", p[0], p[1], p[2]));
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
    let buffer: ImageBuffer = if d.compare.get_untracked() {
        d.before.get_untracked()
    } else {
        d.draft
            .get_untracked()
            .or_else(|| d.stretch.get_untracked())
            .unwrap_or_else(|| snap.buffer.clone())
    };
    let rect: Rect = stage(d, bounds);
    list.push(DrawCommand::PushClip(bounds));
    list.push(DrawCommand::Image {
        rect,
        buffer,
        radius: CornerRadius::all(0.0),
        opacity: 1.0,
    });
    let (w, h): (u32, u32) = snap.doc.active_image().dimensions();
    let point: &dyn Fn((f32, f32)) -> Point = &|(x, y): (f32, f32)| {
        Point::new(
            rect.get_x() + x / w as f32 * rect.get_width(),
            rect.get_y() + y / h as f32 * rect.get_height(),
        )
    };
    let tool: usize = d.tool.get_untracked();
    let path: Vec<(f32, f32)> = d.trail.get_untracked();
    if d.tool_panel.get_untracked() == ToolPanel::Stamp {
        if !d.compare.get_untracked()
            && let Some((sx, sy)) = d.stamp_origin.get_untracked()
        {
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
        } else if matches!(tool, 1..=5 | 14) {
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
    if d.busy.get_untracked() || d.compare.get_untracked() || d.draft.get_untracked().is_some() {
        return;
    }
    let tool: usize = d.tool.get_untracked();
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
    let ramp: bool = d.tool_panel.get_untracked() == ToolPanel::Gradient;
    let stamp: bool = d.tool_panel.get_untracked() == ToolPanel::Stamp;
    let pan: bool = tool == 0 && !ramp && !stamp;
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
        draw(d, rect, list);
    };
    let handle = move |event: &Event| match event.get_kind() {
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
            if mods.get_ctrl() || mods.get_meta() {
                match ch.to_ascii_lowercase() {
                    'z' => d.history(mods.get_shift()),
                    's' => save_as(d, PROJECT),
                    'o' => open_dialog(d, 0),
                    _ => {}
                }
            } else {
                if matches!(ch.to_ascii_lowercase(), 'b' | 'e' | 'h') {
                    d.trail.set(Vec::new());
                    d.stamp_origin.set_if_changed(None);
                    d.tool_panel.set(ToolPanel::Shelf);
                }
                match ch.to_ascii_lowercase() {
                    'b' => {
                        d.tool.set(1);
                    }
                    'e' => {
                        d.tool.set(2);
                    }
                    'h' => {
                        d.tool.set(0);
                    }
                    '0' => d.fit(),
                    _ => {}
                }
            }
        }
        _ => {}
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
    ctx.on_pointer_down(node, handle.clone());
    ctx.on_pointer_up(node, handle.clone());
    ctx.on_pointer_move(node, handle.clone());
    ctx.on_pointer_cancel(node, handle.clone());
    ctx.on_pointer_leave(node, handle.clone());
    ctx.on_scroll(node, handle.clone());
    ctx.on_key(node, handle);
    watch(node, move || {
        let _: Option<Arc<Snapshot>> = d.shot.try_get();
        let _: bool = d.compare.get();
        let _: Option<ImageBuffer> = d.draft.get();
        let _: Option<ImageBuffer> = d.stretch.get();
        let _: f32 = d.zoom.get();
        let _: (f32, f32) = d.pan.get();
        let _: Vec<(f32, f32)> = d.trail.get();
        let _: Option<(u32, u32)> = d.stamp_origin.get();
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
    let scene: SceneHandle = Context::current().get_scene().clone();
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

/// Draw RGB histograms for the committed composite.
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
        let Some(snap) = d.shot.try_get_untracked() else {
            return;
        };
        let peak: f32 = (*snap.hist.iter().flatten().max().unwrap_or(&1) as f32)
            .max(1.0)
            .ln_1p();
        let colors: [Color; 3] = [
            Color::rgba(255, 134, 124, 164),
            Color::rgba(95, 232, 169, 164),
            Color::rgba(104, 163, 253, 174),
        ];
        for (bins, color) in snap.hist.iter().zip(colors) {
            for (i, n) in bins.iter().enumerate() {
                let x: f32 = b.get_x() + i as f32 * b.get_width() / 256.0;
                let y: f32 = b.get_y() + b.get_height();
                let height: f32 = (*n as f32).ln_1p() / peak * b.get_height();
                stroke(
                    list,
                    Point::new(x, y),
                    Point::new(x, y - height),
                    color,
                    b.get_width() / 256.0,
                );
            }
        }
    };
    let style: Style = style! {
        Width::Size(Length::Percent(100.0))
        Height::Size(Length::Number(68.0))
        Paint::Background(Color::hex(0x101217))
    };
    let node: NodeId = Context::current().canvas(style, painter);
    watch(node, move || {
        let _: Option<Arc<Snapshot>> = d.shot.try_get();
    });
    node
}
