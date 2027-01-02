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

/// Before/After canvas comparison presentation mode.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum CompareMode {
    /// Normal processed composite view.
    #[default]
    Off,
    /// Full-frame original baseline view.
    Original,
    /// Interactive draggable vertical split-wipe divider between After and Before.
    SplitWipe,
    /// Matched dual side-by-side Before and After viewports.
    SideBySide,
}

/// Real-time viewport diagnostic overlay computed asynchronously as a GPU texture.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum DiagnosticOverlay {
    /// No diagnostic tint active.
    #[default]
    None,
    /// Broadcast Arri/Atomos IRE False Color exposure map.
    FalseColorIre,
    /// 45-degree diagonal Zebra highlight/shadow clipping stripes.
    Zebra,
    /// Sobel edge-gradient Focus Peaking overlay.
    FocusPeaking,
    /// Out-of-sRGB-gamut HDR pixel warning overlay.
    GamutWarning,
}

/// Composition and alignment guide grid rendered over the photo canvas.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum CanvasGuideMode {
    /// Guides hidden.
    #[default]
    Off,
    /// Classic 3x3 Rule-of-Thirds overlay.
    RuleOfThirds,
    /// Phi (0.382 / 0.618) Golden-Ratio composition overlay.
    GoldenRatio,
    /// Fine pixel-aligned grid lines.
    PixelGrid,
}

/// Pixel scope used for quality measurements at stack submission.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum StackScope {
    FullFrame,
    OriginalSelection,
}

/// Media domain owned by one multi-project studio tab.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum ProjectKind {
    /// Linear-light Photo, RAW, Layers, and Astronomy document tab.
    #[default]
    Photo,
    /// Multi-track Video NLE timeline project tab.
    Video,
}
