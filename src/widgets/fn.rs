use super::*;

/// Resolve the shared theme tokens for one of the four commercial studio presets.
///
/// # Arguments
///
/// - `StudioTheme` - Target studio theme preset.
///
/// # Returns
///
/// - `ThemeTokens`: Resolved design tokens.
pub(crate) fn theme_for_preset(preset: StudioTheme) -> ThemeTokens {
    let (scheme, mode): (DesignScheme, ThemeMode) = theme_scheme_mode(preset);
    ThemeTokens::resolve(scheme, mode)
}

/// Map a [`StudioTheme`] preset to its `(DesignScheme, ThemeMode)` pair.
///
/// # Arguments
///
/// - `StudioTheme` - Target studio theme preset.
///
/// # Returns
///
/// - `(DesignScheme, ThemeMode)`: Canonical scheme and mode.
pub(crate) fn theme_scheme_mode(preset: StudioTheme) -> (DesignScheme, ThemeMode) {
    match preset {
        StudioTheme::Dark => (DesignScheme::Shadcn, ThemeMode::Dark),
        StudioTheme::Light => (DesignScheme::Shadcn, ThemeMode::Light),
        StudioTheme::Obsidian => (DesignScheme::Cupertino, ThemeMode::Dark),
        StudioTheme::HighContrast => (DesignScheme::Monochrome, ThemeMode::Dark),
    }
}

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
    theme_for_preset(if light {
        StudioTheme::Light
    } else {
        StudioTheme::Dark
    })
}

/// Resolve the current ambient theme tokens without subscribing reactive observers.
///
/// # Returns
///
/// - `ThemeTokens`: Live theme tokens.
pub(crate) fn theme() -> ThemeTokens {
    UiThemeState::live_tokens_untracked(theme_for(false))
}

/// Resolve the current ambient theme tokens reactively inside `bind_style` effects.
///
/// # Returns
///
/// - `ThemeTokens`: Live theme tokens subscribed to theme updates.
pub(crate) fn live_theme() -> ThemeTokens {
    UiThemeState::use_live_tokens(theme_for(false))
}

/// Switch the live studio theme in-place across all mounted `euv-ui` and custom nodes.
///
/// # Arguments
///
/// - `Desk` - Active editor signals.
/// - `StudioTheme` - Requested theme preset.
pub(crate) fn apply_studio_theme(d: Desk, preset: StudioTheme) {
    let (scheme, mode): (DesignScheme, ThemeMode) = theme_scheme_mode(preset);
    let pref: ThemeModePreference = match mode {
        ThemeMode::Light => ThemeModePreference::Light,
        ThemeMode::Dark => ThemeModePreference::Dark,
    };
    let _: bool = d.extras.studio_theme.set_if_changed(preset);
    let _: bool = d
        .extras
        .light_theme
        .set_if_changed(preset == StudioTheme::Light);
    if let Some(state) = UiThemeState::active() {
        state.select_scheme(scheme);
        state.set_mode_preference(pref, mode == ThemeMode::Dark);
    }
}

/// Pick a WCAG AA (>=4.5:1) accent heading color matched to the active theme surface.
///
/// # Arguments
///
/// - `ThemeTokens` - Active theme tokens.
///
/// # Returns
///
/// - `Color`: High-contrast heading foreground color.
pub(crate) fn accent_fg(tokens: ThemeTokens) -> Color {
    let palette: ThemePalette = tokens.get_palette();
    if tokens.get_scheme() == DesignScheme::Monochrome {
        return palette.get_foreground();
    }
    if tokens.get_mode() == ThemeMode::Light {
        Color::hex(0x0b5e54)
    } else {
        Color::hex(0x6ee7d8)
    }
}

/// Pick a WCAG AA (>=4.5:1) numeric readout color matched to the active theme surface.
///
/// # Arguments
///
/// - `ThemeTokens` - Active theme tokens.
///
/// # Returns
///
/// - `Color`: High-contrast readout foreground color.
pub(crate) fn readout_fg(tokens: ThemeTokens) -> Color {
    let palette: ThemePalette = tokens.get_palette();
    if tokens.get_scheme() == DesignScheme::Monochrome {
        return palette.get_foreground();
    }
    if tokens.get_mode() == ThemeMode::Light {
        Color::hex(0x1d4ed8)
    } else {
        Color::hex(0x93c5fd)
    }
}

/// Pick a WCAG AA (>=7:1) status bar text color matched to the active theme surface.
///
/// # Arguments
///
/// - `ThemeTokens` - Active theme tokens.
///
/// # Returns
///
/// - `Color`: High-contrast status foreground color.
pub(crate) fn status_fg(tokens: ThemeTokens) -> Color {
    let palette: ThemePalette = tokens.get_palette();
    if tokens.get_scheme() == DesignScheme::Monochrome {
        return palette.get_foreground();
    }
    if tokens.get_mode() == ThemeMode::Light {
        Color::hex(0x1e293b)
    } else {
        Color::hex(0xd2dde8)
    }
}

/// Pick the viewport canvas backdrop color for the active studio preset.
///
/// # Arguments
///
/// - `StudioTheme` - Active studio theme preset.
/// - `ThemeTokens` - Resolved theme tokens.
///
/// # Returns
///
/// - `Color`: Stage background color.
pub(crate) fn stage_bg(preset: StudioTheme, tokens: ThemeTokens) -> Color {
    match preset {
        StudioTheme::Dark => Color::hex(0x0b0d11),
        StudioTheme::Light => Color::hex(0xe2e8f0),
        StudioTheme::Obsidian => Color::hex(0x000000),
        StudioTheme::HighContrast => tokens.get_palette().get_background(),
    }
}

/// Pick the root shell background color for the active studio preset.
///
/// # Arguments
///
/// - `StudioTheme` - Active studio theme preset.
/// - `ThemeTokens` - Resolved theme tokens.
///
/// # Returns
///
/// - `Color`: Root shell background color.
pub(crate) fn shell_bg(preset: StudioTheme, tokens: ThemeTokens) -> Color {
    match preset {
        StudioTheme::Dark
        | StudioTheme::Obsidian
        | StudioTheme::Light
        | StudioTheme::HighContrast => tokens.get_palette().get_background(),
    }
}

/// Pick the inspector surface background color for the active studio preset.
///
/// # Arguments
///
/// - `StudioTheme` - Active studio theme preset.
/// - `ThemeTokens` - Resolved theme tokens.
///
/// # Returns
///
/// - `Color`: Panel surface background color.
pub(crate) fn panel_bg(preset: StudioTheme, tokens: ThemeTokens) -> Color {
    match preset {
        StudioTheme::Dark
        | StudioTheme::Obsidian
        | StudioTheme::Light
        | StudioTheme::HighContrast => tokens.get_palette().get_card(),
    }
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

/// Mount a standard caption with live theme contrast updates.
///
/// # Arguments
///
/// - `&str` - Caption text.
///
/// # Returns
///
/// - `NodeId`: Caption node.
pub(crate) fn label(text: &str) -> NodeId {
    let node: NodeId = Context::current().text(
        text.to_owned(),
        label_style(13.0, theme().get_palette().get_foreground()),
    );
    Context::current().bind_style(node, move || {
        label_style(13.0, live_theme().get_palette().get_foreground())
    });
    Context::current().get_scene().with_write(
        |tree: &mut SceneTree| UiThemeState::mark_owned(tree, &[node]),
        (),
    );
    node
}

/// Mount a section heading in the inspector with live theme contrast updates.
///
/// # Arguments
///
/// - `&str` - Section name.
///
/// # Returns
///
/// - `NodeId`: Heading node.
pub(crate) fn title(text: &str) -> NodeId {
    let init_tok: ThemeTokens = theme();
    let base: Style = label_style(13.0, accent_fg(init_tok));
    let style: Style = style! {
        base
        Text::Weight(FontWeight::SemiBold)
    };
    let node: NodeId = Context::current().text(text.to_owned(), style);
    Context::current().bind_style(node, move || {
        let base_live: Style = label_style(13.0, accent_fg(live_theme()));
        style! {
            base_live
            Text::Weight(FontWeight::SemiBold)
        }
    });
    Context::current().get_scene().with_write(
        |tree: &mut SceneTree| UiThemeState::mark_owned(tree, &[node]),
        (),
    );
    node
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
        Space::Gap(Length::Number(6.0))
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
        .reactive_text(label_style(12.0, readout_fg(theme())), move || {
            format!("{:+.2}", signal.get())
        });
    Context::current().bind_style(number, move || label_style(12.0, readout_fg(live_theme())));
    Context::current().get_scene().with_write(
        |tree: &mut SceneTree| UiThemeState::mark_owned(tree, &[number]),
        (),
    );
    let line: NodeId = row(vec![label(name), spacer(), number]);
    let slider_parts: EuvPartStyles =
        EuvPartStyles::new().with(EuvUiPart::Text, style! { Layout::Display(Display::None) });
    let track: NodeId = EuvSlider::new(signal, minimum, maximum, theme())
        .parts(slider_parts)
        .mount();
    let style: Style = style! {
        Flex::Direction(FlexDirection::Column)
        Flex::Shrink(FlexFactor::Number(0.0))
        Flex::AlignItems(AlignItems::Stretch)
        Space::Gap(Length::Number(2.0))
    };
    view! { column { style: style { line } { track } } }
}

/// Mount an action using the shared live theme.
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

/// Mount a compact square-ish dock or tab button with accessible naming.
///
/// # Arguments
///
/// - `&str` - Short visible label.
/// - `bool` - Highlight as active.
/// - `&str` - Accessible description.
/// - `F` - Click callback.
///
/// # Returns
///
/// - `NodeId`: Clickable compact button.
pub(crate) fn dock_button<F>(name: &str, active: bool, a11y: &str, cb: F) -> NodeId
where
    F: Fn() + 'static,
{
    let compact_style: Style = style! {
        Width::Size(Length::Percent(100.0))
        Space::Padding(Edges::symmetric(4.0, 2.0))
    };
    let base: EuvButton = EuvButton::new(name.to_string(), theme())
        .small()
        .style(compact_style)
        .on_click(move |_: &Event| cb());
    let node: NodeId = if active {
        base.mount()
    } else {
        base.secondary().mount()
    };
    let label_owned: String = a11y.to_owned();
    Context::current().get_scene().with_write(
        |tree: &mut SceneTree| {
            if let Some(target) = tree.get_node_mut(node) {
                target.set_a11y(Some(A11yProps::new(A11yRole::Button, label_owned)));
            }
        },
        (),
    );
    node
}

/// Bind a text input to a string signal with an inline trailing clear affordance.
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
    let clear_style: Style = style! {
        Space::Padding(Edges::symmetric(2.0, 6.0))
        Height::Size(Length::Number(22.0))
    };
    let clear_btn: NodeId = EuvButton::new(CLEAR_BTN.to_owned(), theme())
        .small()
        .ghost()
        .style(clear_style)
        .on_click(move |_: &Event| {
            let _: bool = sig.set_if_changed(String::new());
        })
        .mount();
    EuvInput::new(sig, hint.to_string(), theme())
        .trailing(clear_btn)
        .mount()
}

/// Keep short commands in one equal-width row on compact screens.
///
/// # Arguments
///
/// - `Vec<NodeId>` - One to four small buttons.
///
/// # Returns
///
/// - `NodeId`: Row with equally-sized button slots.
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
        Space::Gap(Length::Number(8.0))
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

/// Wrap a panel subtree inside a recoverable `EuvErrorBoundary` isolation domain.
///
/// # Arguments
///
/// - `&str` - Boundary name for fault telemetry.
/// - `Signal<u64>` - External reset key signal.
/// - `Style` - Flex layout style for the boundary container.
/// - `F` - Lazy subtree builder.
///
/// # Returns
///
/// - `NodeId`: Mounted error boundary host node.
pub(crate) fn panel_boundary<F>(
    name: &str,
    reset_key: Signal<u64>,
    host_style: Style,
    build: F,
) -> NodeId
where
    F: FnMut() -> NodeId + 'static,
{
    EuvErrorBoundary::new(name.to_owned(), theme())
        .reset_key(reset_key)
        .style(host_style)
        .content(build)
        .mount()
}

/// Dismiss any active floating toast notification immediately.
///
/// # Arguments
///
/// - `Desk` - Active editor signals.
pub(crate) fn dismiss_toast(d: Desk) {
    let _: bool = d.extras.toast_open.set_if_changed(false);
    let _: bool = d.extras.toast_msg.set_if_changed(String::new());
}

/// Show a transient floating `EuvToast` notification with auto-dismissal.
///
/// # Arguments
///
/// - `Desk` - Active editor signals.
/// - `&str` - Notification text.
/// - `EuvTone` - Semantic notification tone.
pub(crate) fn show_toast(d: Desk, msg: &str, tone: EuvTone) {
    let epoch: u64 = d.extras.toast_epoch.get_untracked().wrapping_add(1);
    let _: bool = d.extras.toast_epoch.set(epoch);
    let _: bool = d.extras.toast_msg.set(msg.to_owned());
    let _: bool = d.extras.toast_tone.set(tone);
    let _: bool = d.extras.toast_open.set(true);
    let _: u64 = Context::current().schedule_timeout(TOAST_DISMISS_MS, move || {
        if d.extras.toast_epoch.get_untracked() == epoch {
            let _: bool = d.extras.toast_open.set_if_changed(false);
        }
    });
}
