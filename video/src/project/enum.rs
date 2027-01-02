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
    /// Compound clip encapsulating an embedded multi-track [`TimelineProject`].
    NestedTimeline {
        /// Embedded timeline sequence rendered recursively at clip source time.
        project: Box<TimelineProject>,
    },
    /// Synchronized multi-camera container supporting live non-destructive angle switching.
    MultiCam {
        /// Ordered camera angles available inside this multicam clip.
        angles: Vec<MultiCamAngle>,
        /// Default camera angle index used prior to the first scheduled cut.
        active_angle: usize,
        /// Time-sorted non-destructive angle cut switches.
        cuts: Vec<MultiCamCut>,
    },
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

/// Built-in video clip transition styles for solo and true overlapping A-to-B compositing.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub enum TransitionKind {
    /// Hard cut without transition.
    #[default]
    None,
    /// Alpha cross-dissolve.
    Crossfade,
    /// Smooth film cross-dissolve between outgoing clip A and incoming clip B.
    Dissolve,
    /// Dip through black on solo clip transitions.
    FadeBlack,
    /// Dip through white on solo clip transitions.
    FadeWhite,
    /// True A-to-B dip through pure black (A fades out in first half, B fades in during second half).
    DipBlack,
    /// True A-to-B dip through pure white (A rises to white in first half, B descends from white).
    DipWhite,
    /// Directional left-to-right hard wipe.
    WipeLeft,
    /// Directional right-to-left hard wipe.
    WipeRight,
    /// Directional top-to-bottom hard wipe.
    WipeDown,
    /// Directional bottom-to-top hard wipe.
    WipeUp,
    /// Soft feathered left-to-right wipe revealing incoming clip B smoothly over outgoing clip A.
    FeatheredWipe,
    /// Expanding circular iris wipe revealing incoming clip B from canvas center.
    IrisCircle,
    /// Clockwise 360-degree radial sweep wipe starting at 12 o'clock.
    ClockWipe,
    /// Luminance-driven matte transition revealing B first through dark regions of A.
    LumaMatte,
    /// Horizontal slide reveal from left.
    SlideLeft,
    /// Horizontal slide reveal from right.
    SlideRight,
    /// True A-to-B push moving A left off-screen while B pushes in from the right.
    PushLeft,
    /// True A-to-B push moving A right off-screen while B pushes in from the left.
    PushRight,
    /// True A-to-B push moving A upward off-screen while B pushes in from the bottom.
    PushUp,
    /// True A-to-B push moving A downward off-screen while B pushes in from the top.
    PushDown,
    /// High-velocity whip-pan horizontal push with directional motion blur streak.
    WhipPan,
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

/// Commercial split-screen and Picture-in-Picture layout presets applied across multiple clips.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum SplitLayout {
    /// Two clips placed side-by-side in equal left and right halves.
    SideBySide,
    /// Two clips stacked vertically in equal top and bottom halves.
    TopBottom,
    /// Up to four clips arranged in an equal 2x2 quadrant grid.
    Grid2x2,
    /// Primary full-frame clip with a secondary Picture-in-Picture inset in the bottom-right corner.
    PipBottomRight,
}

/// Animated commercial motion-graphics title presets with built-in keyframe choreography.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub enum TitlePreset {
    /// Bottom-left editorial lower-third pill sliding in horizontally with smooth opacity fade.
    #[default]
    LowerThird,
    /// Full-frame centered hero title card with smooth scale-in and opacity fade.
    CenteredCard,
    /// Bottom-to-top linearly scrolling end credits crawl.
    EndCrawl,
}

/// Severity level assigned to an issue detected by [`TimelineProject::audit_health`].
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum HealthSeverity {
    /// Non-fatal editorial warning that may still export cleanly.
    Warning,
    /// Blocking defect that will prevent or corrupt export.
    Error,
}

/// Classification of pre-export timeline defects reported by [`TimelineProject::audit_health`].
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum HealthIssueKind {
    /// Project has no video or audio clips on any track.
    EmptyTimeline,
    /// Two clips on the same track overlap without an A-to-B transition spanning the overlap.
    OverlappingClips,
    /// A clip has zero, negative or non-finite source/timeline duration.
    ZeroDurationClip,
    /// A timeline marker is negative, non-finite or extends beyond total timeline duration.
    OutOfRangeMarker,
    /// A file-backed video, image, multicam or audio clip points to a missing or empty path.
    MissingMediaFile,
    /// A video clip configures a proxy path that is empty or missing on disk.
    MissingProxyFile,
    /// A clip contains a non-finite parameter, Bezier keyframe, mask keyframe or speed-ramp knot.
    NonFiniteKeyframe,
}
