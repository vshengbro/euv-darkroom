use super::*;

/// Build the adaptive application shell around the initial image.
///
/// # Arguments
///
/// - `Desk` - Editor signals owned by this window.
///
/// # Returns
///
/// - `NodeId`: Root node.
pub(crate) fn mount(d: Desk) -> NodeId {
    let size: Signal<Size> = Context::current().get_viewport_size();
    let bar: NodeId = dynamic(move || {
        let wide: bool = size.get().get_width() >= 780.0;
        let mut items: Vec<NodeId> = Vec::new();
        if wide {
            items.push(title(BRAND));
            items.push(spacer());
        }
        items.push(button(OPEN_FILE, false, move || open_dialog(d, 0)));
        if wide {
            items.push(button(NEW_INPUT, false, move || open_dialog(d, 1)));
            items.push(button(SAVE_FILE, false, move || save_as(d, PROJECT)));
            items.push(spacer());
        }
        items.push(button(UNDO, false, move || d.history(false)));
        items.push(button(REDO, false, move || d.history(true)));
        if !wide {
            items.push(spacer());
        }
        items.push(button(EXPORT_FILE, true, move || output(d)));
        vec![row(items)]
    });
    let canvas: NodeId = viewport(d);
    let actions: NodeId = dynamic(move || {
        if let Some(action) = d.replace_guard.get() {
            return vec![confirm_bar(d, action)];
        }
        vec![image_tools(d)]
    });
    let image_style: Style = style! {
        Flex::Direction(FlexDirection::Column)
        Flex::AlignItems(AlignItems::Stretch)
        Flex::Grow(FlexFactor::One)
        Flex::Basis(Length::Number(0.0))
        Height::Min(Length::Number(0.0))
        Width::Min(Length::Number(0.0))
        Space::Gap(Length::Number(7.0))
    };
    let image: NodeId = view! { column{style:image_style {canvas} {actions}} };
    let tools: NodeId = inspector(d);
    let content: NodeId = view! { row{{image} {tools}} };
    Context::current().bind_style(content, move || {
        let direction: FlexDirection = if size.get().get_width() < 780.0 {
            FlexDirection::Column
        } else {
            FlexDirection::Row
        };
        style! {
            Flex::Direction(direction)
            Flex::AlignItems(AlignItems::Stretch)
            Flex::Grow(FlexFactor::One)
            Flex::Basis(Length::Number(0.0))
            Height::Min(Length::Number(0.0))
            Width::Min(Length::Number(0.0))
            Space::Gap(Length::Number(10.0))
        }
    });
    let info: NodeId =
        Context::current().reactive_text(label_style(12.0, Color::hex(0xb2c1d0)), move || {
            let msg: String = d.status.get();
            if size.get().get_width() < 780.0 {
                return msg;
            }
            let Some(snap) = d.shot.try_get() else {
                return msg;
            };
            format!(
                "{}    •    {}    /    {}     |     {}",
                snap.description,
                snap.doc.layers()[snap.doc.active()].get_name_ref(),
                if d.tool_panel.get() == ToolPanel::Gradient {
                    RAMP_PANEL
                } else if d.tool_panel.get() == ToolPanel::Stamp {
                    STAMP_PANEL
                } else {
                    BRUSHES
                        .split_whitespace()
                        .nth(d.tool.get())
                        .unwrap_or_default()
                },
                msg
            )
        });
    let frame: Style = style! {
        Flex::Direction(FlexDirection::Column)
        Width::Size(Length::Percent(100.0))
        Height::Size(Length::Percent(100.0))
        Paint::Background(Color::hex(0x14161a))
        Flex::AlignItems(AlignItems::Stretch)
        Space::Padding(Edges::all(9.0))
        Space::Gap(Length::Number(9.0))
        Layout::Overflow(Overflow::Hidden)
    };
    view! { column{style:frame {bar} {content} {info}} }
}

/// Keep the canvas in place when switching between tools and discard controls.
///
/// # Arguments
///
/// - `Desk` - Mounted editor.
///
/// # Returns
///
/// - `NodeId` - Zoom and comparison bar.
fn image_tools(d: Desk) -> NodeId {
    let zoom: NodeId = Context::current()
        .reactive_text(label_style(12.0, Color::hex(0x96ddcf)), move || {
            format!("{:.0}%", d.zoom.get() * 100.0)
        });
    let compare: NodeId = button(COMPARE, false, move || {
        let show: bool = !d.compare.get_untracked();
        d.compare.set(show);
        d.message(if show { BEFORE_MSG } else { DONE });
    });
    let stretch: NodeId = row(Vec::new());
    Context::current().bind_children(stretch, move || {
        let on: bool = d.stretch.get().is_some();
        vec![button(
            if on { DISPLAY_LINEAR } else { DISPLAY_STRETCH },
            on,
            move || d.display_stretch(),
        )]
    });
    row(vec![
        compare,
        stretch,
        spacer(),
        button(ZOOM_OUT, false, move || zoom_by(d, 0.8)),
        zoom,
        button(ZOOM_IN, false, move || zoom_by(d, 1.25)),
        button(FIT, false, move || d.fit()),
    ])
}
