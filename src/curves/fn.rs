use super::*;

/// Convert a fixed input knot and output value into plot coordinates.
///
/// # Arguments
///
/// - `Rect` - Plot bounds.
/// - `usize` - Fixed knot index.
/// - `f32` - Output intensity.
///
/// # Returns
///
/// - `Point`: Handle position.
fn plot_point(bounds: Rect, knot: usize, output: f32) -> Point {
    Point::new(
        bounds.get_x()
            + CURVE_PADDING
            + CURVE_KNOTS[knot] * (bounds.get_width() - 2.0 * CURVE_PADDING),
        bounds.get_y()
            + CURVE_PADDING
            + (1.0 - output) * (bounds.get_height() - 2.0 * CURVE_PADDING),
    )
}

/// Draw the grid, active transfer curve and five movable handles.
///
/// # Arguments
///
/// - `[[f32; 5]; 4]` - RGB master and channel output knots.
/// - `usize` - Active channel.
/// - `Rect` - Plot bounds.
/// - `&mut DisplayList` - Native painter commands.
fn draw_plot(curves: [[f32; 5]; 4], channel: usize, bounds: Rect, list: &mut DisplayList) {
    let left: f32 = bounds.get_x() + CURVE_PADDING;
    let top: f32 = bounds.get_y() + CURVE_PADDING;
    let width: f32 = bounds.get_width() - 2.0 * CURVE_PADDING;
    let height: f32 = bounds.get_height() - 2.0 * CURVE_PADDING;
    let grid: Color = Color::rgba(150, 165, 185, 48);
    let color: Color = Color::hex(CURVE_COLORS[channel]);
    for fraction in CURVE_KNOTS {
        let x: f32 = left + fraction * width;
        let y: f32 = top + fraction * height;
        stroke(
            list,
            Point::new(x, top),
            Point::new(x, top + height),
            grid,
            1.0,
        );
        stroke(
            list,
            Point::new(left, y),
            Point::new(left + width, y),
            grid,
            1.0,
        );
    }
    stroke(
        list,
        Point::new(left, top + height),
        Point::new(left + width, top),
        Color::rgba(156, 169, 193, 102),
        1.0,
    );
    let mut prev: Point = plot_point(bounds, 0, curves[channel][0]);
    for step in 1..=128 {
        let x: f32 = step as f32 / 128.0;
        let y: f32 = Layer::curve_value(curves[channel], x);
        let next: Point = Point::new(left + x * width, top + (1.0 - y) * height);
        stroke(list, prev, next, color, 2.0);
        prev = next;
    }
    for (knot, value) in curves[channel].iter().enumerate() {
        let a: Point = plot_point(bounds, knot, *value);
        list.push(DrawCommand::Circle {
            center: a,
            radius: 5.0,
            color: Color::hex(0x11151b),
        });
        list.push(DrawCommand::Circle {
            center: a,
            radius: 3.0,
            color,
        });
    }
}

/// Find the closest draggable knot within a pointer tolerance.
///
/// # Arguments
///
/// - `[f32; 5]` - Active output knots.
/// - `Rect` - Plot bounds.
/// - `Point` - Pointer position.
///
/// # Returns
///
/// - `Option<usize>`: Selected knot when within tolerance.
fn nearest_handle(curves: [f32; 5], bounds: Rect, point: Point) -> Option<usize> {
    (0..5)
        .min_by(|a: &usize, b: &usize| {
            let pa: Point = plot_point(bounds, *a, curves[*a]);
            let pb: Point = plot_point(bounds, *b, curves[*b]);
            let da: f32 =
                (pa.get_x() - point.get_x()).powi(2) + (pa.get_y() - point.get_y()).powi(2);
            let db: f32 =
                (pb.get_x() - point.get_x()).powi(2) + (pb.get_y() - point.get_y()).powi(2);
            da.total_cmp(&db)
        })
        .filter(|knot: &usize| {
            let handle: Point = plot_point(bounds, *knot, curves[*knot]);
            (handle.get_x() - point.get_x()).abs() <= 16.0
                && (handle.get_y() - point.get_y()).abs() <= 20.0
        })
}

/// Mount the native curve canvas and connect handle dragging.
///
/// # Arguments
///
/// - `Desk` - Editor with preview lifecycle.
/// - `Signal<[[f32; 5]; 4]>` - Editable output knots.
/// - `Signal<usize>` - Active channel.
/// - `Signal<usize>` - Selected knot.
///
/// # Returns
///
/// - `NodeId`: Interactive curve plot.
fn curve_plot(
    d: Desk,
    curves: Signal<[[f32; 5]; 4]>,
    channel: Signal<usize>,
    selected: Signal<usize>,
) -> NodeId {
    let bounds: Rc<Cell<Rect>> = Rc::new(Cell::new(Rect::default()));
    let dragging: Rc<Cell<bool>> = Rc::new(Cell::new(false));
    let painted: Rc<Cell<Rect>> = bounds.clone();
    let painter = move |rect: Rect, list: &mut DisplayList| {
        painted.set(rect);
        draw_plot(curves.get_untracked(), channel.get_untracked(), rect, list);
    };
    let style: Style = style! {
        Width::Size(Length::Percent(100.0))
        Height::Size(Length::Number(CURVE_PLOT_HEIGHT))
        Flex::Shrink(FlexFactor::Number(0.0))
        Paint::Background(Color::hex(0x101217))
        Interact::StopScroll(Toggle::On)
    };
    let node: NodeId = view! { canvas{style:style focusable:true role:A11yRole::Image a11y_label:CURVE_A11Y.to_string() painter:painter} };
    let handle = move |event: &Event| match event.get_kind() {
        EventKind::PointerDown(point) => {
            let rect: Rect = bounds.get();
            let Some(knot) = nearest_handle(
                curves.get_untracked()[channel.get_untracked()],
                rect,
                *point,
            ) else {
                return;
            };
            selected.set(knot);
            dragging.set(true);
            d.clear_draft();
            d.message(CURVE_HINT);
        }
        EventKind::PointerMove(point) => {
            if !dragging.get() {
                return;
            }
            let rect: Rect = bounds.get();
            let knot: usize = selected.get_untracked();
            let index: usize = channel.get_untracked();
            curves.update(|all: &mut [[f32; 5]; 4]| {
                let side: f32 = (rect.get_height() - CURVE_PADDING * 2.0).max(1.0);
                let y: f32 = 1.0 - (point.get_y() - rect.get_y() - CURVE_PADDING) / side;
                all[index][knot] = y.clamp(0.0, 1.0);
                true
            });
        }
        EventKind::PointerUp(_) | EventKind::PointerCancel | EventKind::PointerLeave => {
            dragging.set(false)
        }
        _ => {}
    };
    Context::current().on_pointer_down(node, handle.clone());
    Context::current().on_pointer_up(node, handle.clone());
    Context::current().on_pointer_cancel(node, handle.clone());
    Context::current().on_pointer_leave(node, handle.clone());
    Context::current().on_pointer_move(node, handle);
    canvas::watch(node, move || {
        let _: [[f32; 5]; 4] = curves.get();
        let _: usize = channel.get();
    });
    node
}

/// Build the non-destructive curve editor with four editable channels.
///
/// # Arguments
///
/// - `Desk` - Editor signals.
///
/// # Returns
///
/// - `Vec<NodeId>`: Curve controls in display order.
pub(crate) fn curve_panel(d: Desk) -> Vec<NodeId> {
    let curves: Signal<[[f32; 5]; 4]> = Signal::new(CURVE_IDENTITY);
    let channel: Signal<usize> = Signal::new(0);
    let selected: Signal<usize> = Signal::new(2);
    let sync: NodeId = dynamic(move || {
        let Some(snap) = d.shot.try_get() else {
            return Vec::new();
        };
        let saved: [[f32; 5]; 4] = snap.doc.layers()[snap.doc.active()].curves();
        curves.set_if_changed(saved);
        Vec::new()
    });
    let plot: NodeId = curve_plot(d, curves, channel, selected);
    let output: NodeId = Context::current().reactive_text(
        label_style(12.0, theme().get_palette().get_foreground()),
        move || {
            let index: usize = selected.get();
            format!(
                "{CURVE_KNOT} {} · {CURVE_OUTPUT} {:.2}",
                index + 1,
                curves.get()[channel.get()][index]
            )
        },
    );
    Context::current().bind_style(output, move || {
        label_style(12.0, live_theme().get_palette().get_foreground())
    });
    vec![
        sync,
        title(CURVE_TITLE),
        plot,
        tabs(&CHANNELS, channel),
        output,
        group(vec![
            button(CURVE_S, false, move || {
                d.clear_draft();
                d.message(CURVE_HINT);
                let index: usize = channel.get_untracked();
                curves.update(|all: &mut [[f32; 5]; 4]| {
                    all[index] = CURVE_S_PRESET;
                    true
                });
            }),
            button(CURVE_LIFT, false, move || {
                d.clear_draft();
                d.message(CURVE_HINT);
                let index: usize = channel.get_untracked();
                curves.update(|all: &mut [[f32; 5]; 4]| {
                    all[index] = CURVE_LIFT_PRESET;
                    true
                });
            }),
            button(CURVE_RESET, false, move || {
                d.clear_draft();
                d.message(CURVE_HINT);
                let index: usize = channel.get_untracked();
                curves.update(|all: &mut [[f32; 5]; 4]| {
                    all[index] = CURVE_IDENTITY[index];
                    true
                });
            }),
            button(CURVE_RESET_ALL, false, move || {
                d.clear_draft();
                d.message(CURVE_HINT);
                curves.set(CURVE_IDENTITY);
            }),
        ]),
        label(CURVE_HINT),
        group(vec![
            button(CURVE_PREVIEW, false, move || {
                d.clear_draft();
                d.preview_curves(curves.get_untracked());
            }),
            button(CURVE_APPLY, true, move || {
                let values: [[f32; 5]; 4] = curves.get_untracked();
                d.edit(Edit::Curves(values));
            }),
        ]),
        button(CURVE_BACK, false, move || {
            d.curve_panel.set(false);
            d.clear_draft();
        }),
    ]
}
