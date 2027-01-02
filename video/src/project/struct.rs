use super::*;

/// Styling properties for an animated text overlay clip or subtitle track.
#[derive(Clone, Data, Debug, Deserialize, PartialEq, Serialize)]
pub struct TextStyle {
    /// UTF-8 title string rendered on the frame.
    pub(crate) text: String,
    /// Glyph height in output pixels.
    #[get(type(copy))]
    pub(crate) font_size: u32,
    /// Foreground linear RGBA color.
    #[get(type(copy))]
    pub(crate) color: [f32; 4],
    /// Optional translucent backdrop bar color.
    #[get(type(copy))]
    pub(crate) bg_color: [f32; 4],
    /// Normalized horizontal anchor position in `0..=1`.
    #[get(type(copy))]
    pub(crate) pos_x: f32,
    /// Normalized vertical anchor position in `0..=1`.
    #[get(type(copy))]
    pub(crate) pos_y: f32,
    /// Outline stroke width in pixels.
    #[get(type(copy))]
    pub(crate) stroke_px: u32,
    /// Horizontal text alignment.
    #[get(type(copy))]
    pub(crate) align: TextAlign,
    /// Linear RGBA color for the anti-aliased outline stroke.
    #[get(type(copy))]
    #[serde(default = "default_stroke_color")]
    pub(crate) stroke_color: [f32; 4],
    /// Linear RGBA color for the soft drop shadow (`alpha == 0` disables shadow).
    #[get(type(copy))]
    #[serde(default)]
    pub(crate) shadow_color: [f32; 4],
    /// Horizontal drop shadow offset in pixels.
    #[get(type(copy))]
    #[serde(default)]
    pub(crate) shadow_offset_x: f32,
    /// Vertical drop shadow offset in pixels.
    #[get(type(copy))]
    #[serde(default)]
    pub(crate) shadow_offset_y: f32,
    /// Soft drop shadow Gaussian/box blur radius in pixels.
    #[get(type(copy))]
    #[serde(default)]
    pub(crate) shadow_blur_px: f32,
    /// Additional horizontal spacing between glyphs in pixels.
    #[get(type(copy))]
    #[serde(default)]
    pub(crate) letter_spacing: f32,
    /// Multi-line vertical line-height multiplier (default `1.25`).
    #[get(type(copy))]
    #[serde(default = "default_line_height")]
    pub(crate) line_height: f32,
    /// Maximum line width fraction of canvas width for automatic wrapping (`<= 0` disables wrap).
    #[get(type(copy))]
    #[serde(default = "default_max_width_frac")]
    pub(crate) max_width_frac: f32,
}

/// 2D affine placement of a clip inside the timeline frame.
#[derive(Clone, Copy, Data, Debug, Deserialize, PartialEq, Serialize)]
pub struct ClipTransform {
    /// Horizontal translation in normalized canvas width units (`-2..=2`).
    #[get(type(copy))]
    pub(crate) tx: f32,
    /// Vertical translation in normalized canvas height units (`-2..=2`).
    #[get(type(copy))]
    pub(crate) ty: f32,
    /// Horizontal scale factor (`1.0` is native fit).
    #[get(type(copy))]
    pub(crate) scale_x: f32,
    /// Vertical scale factor (`1.0` is native fit).
    #[get(type(copy))]
    pub(crate) scale_y: f32,
    /// Clockwise rotation in degrees.
    #[get(type(copy))]
    pub(crate) rotation_deg: f32,
}

/// Normalized source crop region prior to clip transform and grading.
#[derive(Clone, Copy, Data, Debug, Deserialize, PartialEq, Serialize)]
pub struct CropRect {
    /// Left edge fraction in `0..=1`.
    #[get(type(copy))]
    pub(crate) x: f32,
    /// Top edge fraction in `0..=1`.
    #[get(type(copy))]
    pub(crate) y: f32,
    /// Width fraction in `0..=1`.
    #[get(type(copy))]
    pub(crate) width: f32,
    /// Height fraction in `0..=1`.
    #[get(type(copy))]
    pub(crate) height: f32,
    /// Optional locked aspect preset.
    #[get(type(copy))]
    pub(crate) aspect: AspectPreset,
}

/// Transition specification applied at the head or tail of a clip.
#[derive(Clone, Copy, Data, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct ClipTransition {
    /// Transition effect style.
    #[get(type(copy))]
    pub(crate) kind: TransitionKind,
    /// Duration of the transition in seconds.
    #[get(type(copy))]
    pub(crate) duration_sec: f64,
}

/// One scalar animation knot on a [`KeyframeTrack`].
#[derive(Clone, Copy, Data, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct ScalarKeyframe {
    /// Timeline timestamp in seconds.
    #[get(type(copy))]
    pub(crate) time_sec: f64,
    /// Parameter scalar value at `time_sec`.
    #[get(type(copy))]
    pub(crate) value: f32,
    /// Easing curve from this keyframe to the next keyframe.
    #[get(type(copy))]
    pub(crate) interp: KeyframeInterp,
}

/// Time-sorted scalar keyframe curve supporting Hold, Linear, Smooth and Cubic Bezier handles.
#[derive(Clone, Data, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct KeyframeTrack {
    /// Ordered animation knots sorted by ascending `time_sec`.
    pub(crate) keyframes: Vec<ScalarKeyframe>,
}

/// One playback speed control point on a [`SpeedRamp`] curve.
#[derive(Clone, Copy, Data, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct SpeedKeyframe {
    /// Local clip elapsed timeline timestamp in seconds (`>= 0.0`).
    #[get(type(copy))]
    pub(crate) time_sec: f64,
    /// Instantaneous playback rate multiplier (`0.05..=16.0`).
    #[get(type(copy))]
    pub(crate) speed: f64,
}

/// Piecewise-linear variable speed ramp with exact analytical source-time integration and inversion.
#[derive(Clone, Data, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct SpeedRamp {
    /// Ordered speed knots sorted by ascending `time_sec`.
    pub(crate) keyframes: Vec<SpeedKeyframe>,
}

/// Complete non-destructive Photoshop & color grading pipeline attached to a video clip or adjustment track.
#[derive(Clone, Data, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct VideoPsGrade {
    /// Full 19-parameter linear Develop adjustments.
    pub(crate) adjustments: Adjustments,
    /// 8-band HSL, 3-way color wheels, channel mixer, filmic tone mapping and grain.
    pub(crate) color_grade: ColorGrade,
    /// Optional embedded `.cube` 3D LUT text.
    #[get(skip)]
    pub(crate) lut_cube: Option<String>,
    /// Optional spatial denoising profile (NLM, Wavelet, Guided, Bilateral).
    #[get(skip)]
    pub(crate) denoise: Option<DenoiseProfile>,
    /// Temporal multi-frame denoise blend strength in `0..=1`.
    #[get(type(copy))]
    pub(crate) temporal_denoise: f32,
    /// Optional Unsharp Mask sharpening parameters.
    #[get(skip)]
    pub(crate) unsharp: Option<UnsharpMask>,
    /// Optional optical lens distortion and perspective correction.
    #[get(skip)]
    pub(crate) lens: Option<LensCorrection>,
    /// Optional box/Gaussian blur radius in pixels for FX or privacy masking.
    #[get(type(copy))]
    pub(crate) blur_radius: f32,
    /// Optional mosaic pixelation block size (`<= 1` disabled).
    #[get(type(copy))]
    pub(crate) pixelate_size: u32,
    /// Optional chromatic RGB split / glitch effect strength in `0..=1`.
    #[get(type(copy))]
    pub(crate) glitch_amount: f32,
}

/// One clip placed on a video track.
#[derive(Clone, Data, Debug, Deserialize, PartialEq, Serialize)]
pub struct VideoClip {
    /// Stable clip identifier unique within the timeline.
    #[get(type(copy))]
    pub(crate) id: u64,
    /// Human-readable clip label.
    pub(crate) name: String,
    /// Backing media or generator payload.
    pub(crate) kind: ClipKind,
    /// Start position on the timeline in seconds.
    #[get(type(copy))]
    pub(crate) timeline_start_sec: f64,
    /// Inclusive source trim in-point in seconds.
    #[get(type(copy))]
    pub(crate) source_in_sec: f64,
    /// Exclusive source trim out-point in seconds.
    #[get(type(copy))]
    pub(crate) source_out_sec: f64,
    /// Playback rate multiplier (`1.0` = real time, `0.1..=16.0`).
    #[get(type(copy))]
    pub(crate) speed: f64,
    /// Play source frames backward from out-point to in-point.
    #[get(type(copy))]
    pub(crate) reversed: bool,
    /// Optional frozen source timestamp in seconds overriding playback time.
    #[get(skip)]
    pub(crate) freeze_frame_sec: Option<f64>,
    /// Clip compositing opacity in `0..=1`.
    #[get(type(copy))]
    pub(crate) opacity: f32,
    /// Clip compositing blend mode across all 27 Photoshop modes.
    #[get(type(copy))]
    pub(crate) blend: BlendMode,
    /// 2D affine clip placement.
    #[get(type(copy))]
    pub(crate) transform: ClipTransform,
    /// Pre-transform normalized crop rectangle.
    #[get(type(copy))]
    pub(crate) crop: CropRect,
    /// Full Video PS color, LUT, denoise and FX pipeline.
    pub(crate) grade: VideoPsGrade,
    /// Ordered stack of animated geometric, luma or chroma-key masks.
    pub(crate) masks: Vec<VideoMask>,
    /// Head transition effect.
    #[get(type(copy))]
    pub(crate) transition_in: ClipTransition,
    /// Tail transition effect.
    #[get(type(copy))]
    pub(crate) transition_out: ClipTransition,
    /// Mute embedded clip audio during export.
    #[get(type(copy))]
    pub(crate) muted: bool,
    /// Embedded clip audio gain (`1.0` = 100%).
    #[get(type(copy))]
    pub(crate) volume: f32,
    /// Audio fade-in duration in seconds.
    #[get(type(copy))]
    pub(crate) fade_in_sec: f64,
    /// Audio fade-out duration in seconds.
    #[get(type(copy))]
    pub(crate) fade_out_sec: f64,
    /// Animated scalar keyframe tracks keyed by [`AnimParam`].
    #[serde(default)]
    pub(crate) keyframes: BTreeMap<AnimParam, KeyframeTrack>,
    /// Optional variable piecewise-linear speed ramp overriding constant `speed`.
    #[serde(default)]
    pub(crate) speed_ramp: SpeedRamp,
    /// Temporal frame retiming interpolation mode (`Nearest`, `FrameBlend`, `OpticalFlow`).
    #[get(type(copy))]
    #[serde(default)]
    pub(crate) retiming: RetimingMode,
    /// Composable stack of linear RGBA32F video effects applied after grading.
    #[serde(default)]
    pub(crate) effects: Vec<VideoEffect>,
    /// Optional low-resolution proxy media path used when project proxy mode is enabled.
    #[get(skip)]
    #[serde(default)]
    pub(crate) proxy_path: Option<String>,
    /// Optional motion-graphics [`TitlePreset`] metadata when this clip was constructed from a preset.
    #[get(skip)]
    #[serde(default)]
    pub(crate) title_preset: Option<TitlePreset>,
}

/// One synchronized camera angle inside a [`ClipKind::MultiCam`] clip.
#[derive(Clone, Data, Debug, Deserialize, PartialEq, Serialize)]
pub struct MultiCamAngle {
    /// Human-readable camera angle label (e.g. `CamA`).
    pub(crate) name: String,
    /// Media payload backing this camera angle.
    pub(crate) kind: ClipKind,
    /// Synchronization offset in seconds added when evaluating this angle's source timestamp.
    #[get(type(copy))]
    pub(crate) sync_offset_sec: f64,
}

/// One non-destructive angle switch event on a [`ClipKind::MultiCam`] clip.
#[derive(Clone, Copy, Data, Debug, Deserialize, PartialEq, Serialize)]
pub struct MultiCamCut {
    /// Local clip timestamp in seconds where playback switches to `angle_index`.
    #[get(type(copy))]
    pub(crate) time_sec: f64,
    /// Zero-based index into the multicam clip's `angles` list.
    #[get(type(copy))]
    pub(crate) angle_index: usize,
}

/// Editorial timeline marker with optional span duration, comment and color tag.
#[derive(Clone, Data, Debug, Deserialize, PartialEq, Serialize)]
pub struct TimelineMarker {
    /// Stable marker identifier unique within the project.
    #[get(type(copy))]
    pub(crate) id: u64,
    /// Timeline start timestamp in seconds.
    #[get(type(copy))]
    pub(crate) time_sec: f64,
    /// Optional marker span duration in seconds (`0.0` for point markers).
    #[get(type(copy))]
    pub(crate) duration_sec: f64,
    /// Short marker title or chapter label.
    pub(crate) name: String,
    /// Detailed editorial comment or note.
    pub(crate) comment: String,
    /// Display RGBA color tag.
    #[get(type(copy))]
    pub(crate) color: [f32; 4],
}

/// One video or adjustment track in bottom-to-top compositing order.
#[derive(Clone, Data, Debug, Deserialize, PartialEq, Serialize)]
pub struct VideoTrack {
    /// Stable track identifier.
    #[get(type(copy))]
    pub(crate) id: u64,
    /// User-visible track label.
    pub(crate) name: String,
    /// Whether the track participates in compositing.
    #[get(type(copy))]
    pub(crate) visible: bool,
    /// Lock flag preventing accidental edits.
    #[get(type(copy))]
    pub(crate) locked: bool,
    /// Track-wide opacity multiplier in `0..=1`.
    #[get(type(copy))]
    pub(crate) opacity: f32,
    /// Track-wide blend mode.
    #[get(type(copy))]
    pub(crate) blend: BlendMode,
    /// When true, clips on this track apply their `VideoPsGrade` non-destructively to the composite beneath.
    #[get(type(copy))]
    pub(crate) adjustment_track: bool,
    /// Ordered clips belonging to this track.
    pub(crate) clips: Vec<VideoClip>,
}

/// One clip placed on a dedicated audio track.
#[derive(Clone, Data, Debug, Deserialize, PartialEq, Serialize)]
pub struct AudioClip {
    /// Stable clip identifier.
    #[get(type(copy))]
    pub(crate) id: u64,
    /// Human-readable clip label.
    pub(crate) name: String,
    /// Path to source audio or media file.
    pub(crate) source_path: String,
    /// Timeline start time in seconds.
    #[get(type(copy))]
    pub(crate) timeline_start_sec: f64,
    /// Source in-point in seconds.
    #[get(type(copy))]
    pub(crate) source_in_sec: f64,
    /// Source out-point in seconds.
    #[get(type(copy))]
    pub(crate) source_out_sec: f64,
    /// Linear amplitude gain (`1.0` = unity).
    #[get(type(copy))]
    pub(crate) gain: f32,
    /// Stereo pan in `-1..=1`.
    #[get(type(copy))]
    pub(crate) pan: f32,
    /// Fade-in ramp in seconds.
    #[get(type(copy))]
    pub(crate) fade_in_sec: f64,
    /// Fade-out ramp in seconds.
    #[get(type(copy))]
    pub(crate) fade_out_sec: f64,
    /// Mute switch for this clip.
    #[get(type(copy))]
    pub(crate) muted: bool,
    /// Animated scalar keyframe tracks (e.g. `Volume`, `Pan`).
    #[serde(default)]
    pub(crate) keyframes: BTreeMap<AnimParam, KeyframeTrack>,
    /// Clip-level audio DSP effects rack (EQ, gate, compressor, limiter).
    #[get(type(copy))]
    #[serde(default)]
    pub(crate) effects: AudioEffects,
}

/// One dedicated audio track in the timeline mixer.
#[derive(Clone, Data, Debug, Deserialize, PartialEq, Serialize)]
pub struct AudioTrack {
    /// Stable track identifier.
    #[get(type(copy))]
    pub(crate) id: u64,
    /// User-visible track label.
    pub(crate) name: String,
    /// Track mute flag.
    #[get(type(copy))]
    pub(crate) muted: bool,
    /// Track solo flag.
    #[get(type(copy))]
    pub(crate) solo: bool,
    /// Track fader gain (`1.0` = unity).
    #[get(type(copy))]
    pub(crate) gain: f32,
    /// Track stereo pan in `-1..=1`.
    #[get(type(copy))]
    pub(crate) pan: f32,
    /// Audio clips on this track.
    pub(crate) clips: Vec<AudioClip>,
    /// Track-level audio DSP effects rack including sidechain ducking.
    #[get(type(copy))]
    #[serde(default)]
    pub(crate) effects: AudioEffects,
}

/// Complete serializable multi-track video editing project (`.dvid`).
#[derive(Clone, Data, Debug, Deserialize, PartialEq, Serialize)]
pub struct TimelineProject {
    /// Project display title.
    pub(crate) name: String,
    /// Output frame width in pixels.
    #[get(type(copy))]
    pub(crate) width: u32,
    /// Output frame height in pixels.
    #[get(type(copy))]
    pub(crate) height: u32,
    /// Output timeline frame rate in frames per second.
    #[get(type(copy))]
    pub(crate) fps: f64,
    /// Canvas aspect preset.
    #[get(type(copy))]
    pub(crate) aspect: AspectPreset,
    /// Current playhead timestamp in seconds.
    #[get(type(copy))]
    pub(crate) playhead_sec: f64,
    /// Next unique entity identifier.
    #[get(type(copy))]
    pub(crate) next_id: u64,
    /// Ordered video and adjustment tracks (bottom to top).
    pub(crate) video_tracks: Vec<VideoTrack>,
    /// Ordered audio tracks.
    pub(crate) audio_tracks: Vec<AudioTrack>,
    /// Ordered subtitle tracks burned onto rendered timeline frames.
    #[serde(default)]
    pub(crate) subtitle_tracks: Vec<SubtitleTrack>,
    /// Time-sorted editorial timeline markers and chapter spans.
    #[serde(default)]
    pub(crate) markers: Vec<TimelineMarker>,
    /// When true, video clips with a configured `proxy_path` decode from proxy media instead of master files.
    #[get(type(copy))]
    #[serde(default)]
    pub(crate) use_proxies: bool,
}

/// Stateful editing session wrapping a [`TimelineProject`] with Undo/Redo history, media bank, streaming pipes and LRU frame cache.
#[derive(Data, Debug)]
pub struct VideoSession {
    /// Process-unique project identifier used to isolate multi-project shared cache entries.
    #[get(type(copy))]
    #[get_mut(skip)]
    #[set(skip)]
    pub(crate) project_id: u64,
    /// Active mutable timeline project.
    pub(crate) project: TimelineProject,
    /// Undo history snapshots with operation labels.
    pub(crate) undo_stack: Vec<(String, TimelineProject)>,
    /// Redo history snapshots with operation labels.
    pub(crate) redo_stack: Vec<(String, TimelineProject)>,
    /// Monotonic revision counter incremented on every committed mutation.
    #[get(type(copy))]
    pub(crate) revision: u64,
    /// Strictly monotonic cache invalidation epoch incremented on every edit, undo, redo or source update.
    #[get(type(copy))]
    pub(crate) cache_epoch: u64,
    /// Saved revision counter for accurate dirty tracking.
    #[get(type(copy))]
    pub(crate) saved_revision: u64,
    /// In-memory registered frame sequences keyed by `source_id` with O(1) clone sharing.
    pub(crate) memory_sources: BTreeMap<String, Arc<Vec<Rgba32FImage>>>,
    /// Bounded LRU cache of decoded source frames for exclusive single-session rendering.
    pub(crate) frame_cache: FrameCache,
    /// Thread-safe source frame cache used during concurrent `&self` parallel rendering.
    #[get(pub(crate))]
    #[get_mut(skip)]
    #[set(skip)]
    pub(crate) concurrent_frame_cache: Arc<Mutex<FrameCache>>,
    /// Revision-and-timestamp-keyed LRU cache of fully rendered timeline frames for standalone scrubbing.
    pub(crate) render_cache: VideoFrameCache,
    /// Optional shared multi-project sharded LRU frame cache attached via [`VideoSession::attach_shared_cache`].
    #[get(skip)]
    #[get_mut(skip)]
    #[set(skip)]
    pub(crate) shared_cache: Option<Arc<VideoWorkspaceCache>>,
    /// Bounded cache of parsed 3D `.cube` LUT tables keyed by inline LUT text.
    pub(crate) lut_cache: BTreeMap<String, Arc<CubeLut>>,
    /// Thread-safe parsed 3D `.cube` LUT cache used during concurrent `&self` parallel rendering.
    #[get(pub(crate))]
    #[get_mut(skip)]
    #[set(skip)]
    pub(crate) concurrent_lut_cache: Arc<Mutex<BTreeMap<String, Arc<CubeLut>>>>,
    /// Thread-safe reusable pool of persistent FFmpeg streaming pipe decoders shared across edits and projects.
    #[get_mut(skip)]
    #[set(skip)]
    pub(crate) stream_pool: Arc<StreamingDecoderPool>,
}

/// One diagnostic issue uncovered by [`TimelineProject::audit_health`].
#[derive(Clone, Data, Debug, Deserialize, PartialEq, Serialize)]
pub struct HealthIssue {
    /// Structured defect category.
    #[get(type(copy))]
    pub(crate) kind: HealthIssueKind,
    /// Warning vs blocking export error severity.
    #[get(type(copy))]
    pub(crate) severity: HealthSeverity,
    /// Optional identifier of the offending clip, track or marker.
    #[get(skip)]
    pub(crate) entity_id: Option<u64>,
    /// Human-readable diagnostic summary.
    pub(crate) message: String,
}

/// Complete pre-export timeline health audit report returned by [`TimelineProject::audit_health`].
#[derive(Clone, Data, Debug, Deserialize, PartialEq, Serialize)]
pub struct ProjectHealthReport {
    /// True only when zero errors and zero warnings were detected.
    #[get(type(copy))]
    pub(crate) healthy: bool,
    /// Total number of blocking error-level issues.
    #[get(type(copy))]
    pub(crate) error_count: usize,
    /// Total number of non-blocking warning-level issues.
    #[get(type(copy))]
    pub(crate) warning_count: usize,
    /// Ordered diagnostic findings discovered across all tracks and markers.
    pub(crate) issues: Vec<HealthIssue>,
}
