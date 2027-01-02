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

/// Animatable scalar parameter channel controlled by a [`KeyframeTrack`].
#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
pub enum AnimParam {
    /// Clip compositing opacity (`0..=1`).
    Opacity,
    /// Normalized horizontal translation (`-2..=2`).
    Tx,
    /// Normalized vertical translation (`-2..=2`).
    Ty,
    /// Horizontal scale factor.
    ScaleX,
    /// Vertical scale factor.
    ScaleY,
    /// Clockwise rotation in degrees.
    RotationDeg,
    /// Normalized crop left edge (`0..=1`).
    CropX,
    /// Normalized crop top edge (`0..=1`).
    CropY,
    /// Normalized crop width (`0..=1`).
    CropWidth,
    /// Normalized crop height (`0..=1`).
    CropHeight,
    /// Linear audio volume / gain multiplier.
    Volume,
    /// Develop exposure EV offset.
    Exposure,
    /// Develop saturation offset (`-1..=1`).
    Saturation,
    /// Blur FX radius in pixels.
    BlurRadius,
    /// Stereo audio pan position (`-1..=1`).
    Pan,
}

/// Frame interpolation strategy used when a clip's effective playback speed differs from native rate.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub enum RetimingMode {
    /// Snap to the nearest decoded source frame without temporal interpolation.
    #[default]
    Nearest,
    /// Linearly cross-blend the two bracketing source frames by fractional frame offset.
    FrameBlend,
    /// Block-matching motion-compensated bidirectional optical flow synthesis.
    OpticalFlow,
}
