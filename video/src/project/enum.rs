use super::*;

/// Standard cinema, broadcast and social aspect ratio presets.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub enum AspectPreset {
    /// Custom canvas aspect ratio without locking.
    Free,
    /// Standard 16:9 widescreen HD/UHD.
    #[default]
    Widescreen16x9,
    /// Vertical 9:16 social / mobile video.
    Vertical9x16,
    /// Anamorphic 2.39:1 cinema widescreen.
    Cinema239,
    /// Classic 4:3 academy aspect.
    Classic4x3,
    /// Square 1:1 social format.
    Square1x1,
}

/// Source payload backing a timeline video clip.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub enum ClipKind {
    /// Video container file path decoded on native platforms.
    VideoFile {
        /// Path to source video file.
        path: String,
    },
    /// Still photo or graphic file overlaid onto the timeline.
    ImageFile {
        /// Path to source image file.
        path: String,
    },
    /// In-memory RGBA32F frame sequence registered on [`VideoSession`].
    MemoryFrames {
        /// Registered source identifier.
        source_id: String,
        /// Frame rate of the registered sequence.
        fps: f64,
    },
    /// Solid RGBA32F color generator clip.
    SolidColor {
        /// Linear RGBA color.
        rgba: [f32; 4],
    },
    /// Procedural text title / lower-third overlay clip.
    TextOverlay(TextStyle),
}

/// Horizontal text alignment for timeline titles.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub enum TextAlign {
    /// Left-aligned text.
    Left,
    /// Centered text.
    #[default]
    Center,
    /// Right-aligned text.
    Right,
}

/// Built-in video clip transition styles.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub enum TransitionKind {
    /// Hard cut without transition.
    #[default]
    None,
    /// Alpha cross-dissolve.
    Crossfade,
    /// Dip through black.
    FadeBlack,
    /// Dip through white.
    FadeWhite,
    /// Directional left-to-right wipe.
    WipeLeft,
    /// Directional right-to-left wipe.
    WipeRight,
    /// Directional top-to-bottom wipe.
    WipeDown,
    /// Directional bottom-to-top wipe.
    WipeUp,
    /// Horizontal slide reveal from left.
    SlideLeft,
    /// Horizontal slide reveal from right.
    SlideRight,
    /// Scale zoom-in reveal.
    ZoomIn,
    /// Scale zoom-out reveal.
    ZoomOut,
}
