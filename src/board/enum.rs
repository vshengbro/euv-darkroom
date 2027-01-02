use super::*;

/// Mutually exclusive measurements bound to one committed snapshot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Reading {
    Light(LightMeter, bool),
    Coverage(CoveragePlanes, usize),
}

/// Pending and canceled share the same worker until its single response is drained.
#[derive(Clone, Default)]
pub(crate) enum RangeWarning {
    #[default]
    Off,
    Pending,
    Canceled,
    Visible(ImageBuffer),
}

/// Only a running grayscale job can accept a replacement channel.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum GrayRequest {
    #[default]
    Idle,
    Show(usize),
    Canceled,
}

/// Only an explicit confirmation for this exact request can discard the document.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Pending {
    Open,
    Ser(u32, u32, bool),
    Create(u32, u32),
    Close,
    CloseTab(usize),
}

/// A session-only choice. Loading another document always resets detection.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ScreenMapping {
    Detect,
    Linear,
    Stretch,
}

/// How the current document should use a newly measured point-source plane.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum StarScope {
    Select,
    Protect,
    Intersect,
    Exclude,
}

/// Immutable settings passed from the inspector to a media worker.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum WaveProfile {
    Luminance([f32; 6], [f32; 6], f32),
    Channels([f32; 6], f32),
    OkLab([f32; 6], [f32; 6], f32),
}

/// Top-level commercial editor workspace mode.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum WorkspaceMode {
    /// Linear-light Photo PS, Develop, Layers and Astronomy editor.
    #[default]
    Photo,
    /// Cross-platform Multi-Track Commercial Video Studio.
    VideoStudio,
    /// Real-time Broadcast Scopes, Waveform, Parade, Vectorscope and Star FWHM dashboard.
    Scopes,
    /// Live AI Agent & MCP Console synced with active Photo and Video sessions.
    Agent,
}

/// Live theme preset for the Studio GUI.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum StudioTheme {
    /// Default studio dark theme.
    #[default]
    Dark,
    /// Daylight calibrated light theme.
    Light,
    /// Deep OLED obsidian theme.
    Obsidian,
    /// Ultra-high-contrast monochrome accessibility theme.
    HighContrast,
}

/// User-requested astronomy operation with an explicit scoring scope.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Integration {
    AlignOnly,
    Quality,
    Selection,
}

/// Pixel scope used for quality measurements at stack submission.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum StackScope {
    FullFrame,
    OriginalSelection,
}
