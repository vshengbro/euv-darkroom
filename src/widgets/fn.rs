use super::*;

/// Resolve the shared theme tokens for dark or light mode.
///
/// # Arguments
///
/// - `bool` - True to resolve light mode tokens, false for dark mode.
///
/// # Returns
///
/// - `ThemeTokens`: Resolved theme tokens.
pub(crate) fn theme_for(light: bool) -> ThemeTokens {
    ThemeTokens::resolve(
        DesignScheme::Shadcn,
        if light {
            ThemeMode::Light
        } else {
            ThemeMode::Dark
        },
    )
}

/// Resolve the shared dark theme for controls and inspector text.
///
/// # Returns
///
/// - `ThemeTokens`: Current theme tokens.
pub(crate) fn theme() -> ThemeTokens {
    theme_for(false)
}

/// Configure ellipsis and shrink behavior for a single caption.
///
/// # Arguments
///
/// - `f32` - Font size in logical pixels.
/// - `Color` - Foreground color.
///
/// # Returns
///
/// - `Style`: Text style.
pub(crate) fn label_style(size: f32, color: Color) -> Style {
    style! {
        Text::Size(Length::Number(size))
        Text::Color(color)
        Text::Overflow(TextOverflow::Ellipsis)
        Width::Min(Length::Number(0.0))
        Flex::Shrink(FlexFactor::One)
    }
}

/// Mount a standard caption.
///
/// # Arguments
///
/// - `&str` - Caption text.
///
/// # Returns
///
/// - `NodeId`: Caption node.
pub(crate) fn label(text: &str) -> NodeId {
    Context::current().text(
        text.to_owned(),
        label_style(13.0, theme().get_palette().get_foreground()),
    )
}

/// Mount a section heading in the inspector.
///
/// # Arguments
///
/// - `&str` - Section name.
///
/// # Returns
///
/// - `NodeId`: Heading node.
pub(crate) fn title(text: &str) -> NodeId {
    let base: Style = label_style(13.0, Color::hex(0x76ddcd));
    let style: Style = style! {
        base
        Text::Weight(FontWeight::SemiBold)
    };
    Context::current().text(text.to_owned(), style)
}

/// Place controls in one horizontal group.
///
/// # Arguments
///
/// - `Vec<NodeId>` - Children in screen order.
///
/// # Returns
///
/// - `NodeId`: Row container.
pub(crate) fn row(nodes: Vec<NodeId>) -> NodeId {
    let style: Style = style! {
        Flex::Direction(FlexDirection::Row)
        Flex::AlignItems(AlignItems::Center)
        Space::Gap(Length::Number(7.0))
        Flex::Shrink(FlexFactor::Number(0.0))
    };
    let node: NodeId = view! { row{ style: style } };
    Context::current().append_many(node, &nodes);
    node
}

/// Reserve the remaining horizontal space between toolbar groups.
///
/// # Returns
///
/// - `NodeId`: Flexible spacer.
pub(crate) fn spacer() -> NodeId {
    let style: Style = style! {
        Flex::Grow(FlexFactor::One)
        Width::Min(Length::Number(0.0))
    };
    view! { column{ style: style } }
}

/// Connect a segmented control to the selected inspector index.
///
/// # Arguments
///
/// - `&[&str]` - Ordered section titles.
/// - `Signal<usize>` - Active segment.
///
/// # Returns
///
/// - `NodeId`: Segmented control.
pub(crate) fn tabs(names: &[&str], selected: Signal<usize>) -> NodeId {
    let names: Vec<String> = names.iter().map(|name: &&str| (*name).to_owned()).collect();
    EuvSegmented::new(names, selected, theme()).mount()
}

/// Pair a bounded slider with its live numeric value.
///
/// # Arguments
///
/// - `&str` - Setting label.
/// - `Signal<f32>` - Editable value.
/// - `f32` - Lower limit.
/// - `f32` - Upper limit.
///
/// # Returns
///
/// - `NodeId`: Slider and readout.
pub(crate) fn control(name: &str, signal: Signal<f32>, minimum: f32, maximum: f32) -> NodeId {
    let number: NodeId = Context::current()
        .reactive_text(label_style(12.0, Color::hex(0x98c8e0)), move || {
            format!("{:+.2}", signal.get())
        });
    let line: NodeId = row(vec![label(name), spacer(), number]);
    let track: NodeId = EuvSlider::new(signal, minimum, maximum, theme()).mount();
    let style: Style = style! {
        Flex::Direction(FlexDirection::Column)
        Flex::Shrink(FlexFactor::Number(0.0))
        Flex::AlignItems(AlignItems::Stretch)
        Space::Gap(Length::Number(2.0))
    };
    view! { column { style: style { line } { track } } }
}

/// Mount an action using the shared theme.
///
/// # Arguments
///
/// - `&str` - Button label.
/// - `bool` - Highlight the primary action.
/// - `F` - Action to invoke.
///
/// # Returns
///
/// - `NodeId`: Clickable node.
pub(crate) fn button<F>(name: &str, primary: bool, cb: F) -> NodeId
where
    F: Fn() + 'static,
{
    let base: EuvButton = EuvButton::new(name.to_string(), theme())
        .small()
        .on_click(move |_: &Event| cb());
    if primary {
        base.mount()
    } else {
        base.secondary().mount()
    }
}

/// Bind a text input to a string signal.
///
/// # Arguments
///
/// - `Signal<String>` - Editable string.
/// - `&str` - Empty value prompt.
///
/// # Returns
///
/// - `NodeId`: Input node.
pub(crate) fn field(sig: Signal<String>, hint: &str) -> NodeId {
    EuvInput::new(sig, hint.to_string(), theme()).mount()
}

/// Keep short commands in one equal-width row on compact screens.
///
/// # Arguments
///
/// - `Vec<NodeId>` - One to four small buttons.
///
/// # Returns
///
/// - `NodeId` - Row with equally-sized button slots.
pub(crate) fn equal_row(nodes: Vec<NodeId>) -> NodeId {
    let style: Style = style! {
        Flex::Direction(FlexDirection::Column)
        Flex::Grow(FlexFactor::One)
        Flex::Basis(Length::Number(0.0))
        Flex::AlignItems(AlignItems::Stretch)
        Width::Min(Length::Number(0.0))
    };
    row(nodes
        .into_iter()
        .map(|button_node: NodeId| {
            view! { column{style:style {button_node}} }
        })
        .collect())
}

/// Group a short set of related actions.
///
/// # Arguments
///
/// - `Vec<NodeId>` - Actions in display order.
///
/// # Returns
///
/// - `NodeId`: Button group.
pub(crate) fn group(nodes: Vec<NodeId>) -> NodeId {
    view! { EuvActionRow{for node in nodes{{node}}} }
}

/// Add vertically arranged nodes to the inspector.
///
/// # Arguments
///
/// - `Vec<NodeId>` - Ordered children.
///
/// # Returns
///
/// - `NodeId`: Column host.
pub(crate) fn stack_panel(nodes: Vec<NodeId>) -> NodeId {
    let style: Style = style! {
        Flex::Direction(FlexDirection::Column)
        Flex::AlignItems(AlignItems::Stretch)
        Flex::Shrink(FlexFactor::Number(0.0))
        Width::Size(Length::Percent(100.0))
        Space::Gap(Length::Number(9.0))
    };
    let host: NodeId = view! { column{style:style} };
    Context::current().append_many(host, &nodes);
    host
}

/// Rebuild only the children that depend on tracked signals.
///
/// # Arguments
///
/// - `F` - Child builder.
///
/// # Returns
///
/// - `NodeId`: Reactive host.
pub(crate) fn dynamic<F>(build: F) -> NodeId
where
    F: FnMut() -> Vec<NodeId> + 'static,
{
    let host: NodeId = stack_panel(Vec::new());
    Context::current().bind_children(host, build);
    host
}
