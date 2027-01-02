/// Default name for newly created timeline projects.
pub(crate) const DEFAULT_PROJECT_NAME: &str = "Untitled Video";
/// Default name for newly created video tracks.
pub(crate) const DEFAULT_TRACK_VIDEO: &str = "Video 1";
/// Default name for newly created audio tracks.
pub(crate) const DEFAULT_TRACK_AUDIO: &str = "Audio 1";
/// Default name for newly created video clips.
pub(crate) const DEFAULT_CLIP_NAME: &str = "Clip";
/// Default name for legacy imported masks.
pub(crate) const DEFAULT_DCUT_MASK_NAME: &str = "Legacy Mask";
/// Undo label for marker mutations.
pub(crate) const UNDO_LABEL_MARKER: &str = "Marker";
/// Undo label for multicam angle switches.
pub(crate) const UNDO_LABEL_MULTICAM: &str = "MultiCam";
/// Undo label for NLE trim operations (slip, slide, roll, ripple insert).
pub(crate) const UNDO_LABEL_TRIM: &str = "Trim";
/// Undo label for split-screen and PiP layout preset application.
pub(crate) const UNDO_LABEL_LAYOUT: &str = "Layout";
/// Undo label for multi-timestamp clip splits.
pub(crate) const UNDO_LABEL_MULTI_SPLIT: &str = "MultiSplit";
/// Default canvas width in pixels.
pub(crate) const DEFAULT_WIDTH: u32 = 1920;
/// Default canvas height in pixels.
pub(crate) const DEFAULT_HEIGHT: u32 = 1080;
/// Default timeline frame rate in frames per second.
pub(crate) const DEFAULT_FPS: f64 = 30.0;
/// Maximum retained undo snapshots per session.
pub(crate) const MAX_UNDO_DEPTH: usize = 64;
/// Error returned when a target track ID is missing.
pub(crate) const ERR_TRACK_NOT_FOUND: &str = "video or audio track not found";
/// Error returned when mutating clips on a locked video track.
pub(crate) const ERR_TRACK_LOCKED: &str = "video track is locked";
/// Error returned when a target clip ID is missing.
pub(crate) const ERR_CLIP_NOT_FOUND: &str = "clip not found in timeline";
/// Error returned when a target marker ID is missing.
pub(crate) const ERR_MARKER_NOT_FOUND: &str = "timeline marker not found";
/// Error returned when a multicam clip or angle index is invalid.
pub(crate) const ERR_INVALID_MULTICAM: &str = "invalid multicam clip or angle index";
/// Error returned when clip time ranges, speeds, or trim bounds are invalid.
pub(crate) const ERR_INVALID_RANGE: &str = "invalid clip time range or speed";
/// Error returned when a split timestamp does not fall strictly inside a clip.
pub(crate) const ERR_INVALID_SPLIT: &str = "split time must lie strictly inside clip bounds";
/// Error returned when undo or redo history is empty.
pub(crate) const ERR_EMPTY_HISTORY: &str = "nothing to undo or redo";
/// Error returned when `.dvid` JSON serialization or deserialization fails.
pub(crate) const ERR_PROJECT_JSON: &str = "invalid timeline project JSON";
/// Error returned when legacy `.dcut` text cannot be parsed.
pub(crate) const ERR_DCUT_FORMAT: &str = "invalid legacy dcut project format";
/// Header marker identifying the 11-line legacy `DARKROOM-CUT 1` record format.
pub(crate) const DCUT_RECORD_HEADER: &str = "DARKROOM-CUT 1";
/// Key prefix for legacy `.dcut` source file path.
pub(crate) const DCUT_PREFIX_SOURCE: &str = "source=";
/// Key prefix for legacy `.dcut` canvas width.
pub(crate) const DCUT_PREFIX_WIDTH: &str = "width=";
/// Key prefix for legacy `.dcut` canvas height.
pub(crate) const DCUT_PREFIX_HEIGHT: &str = "height=";
/// Key prefix for legacy `.dcut` frame rate.
pub(crate) const DCUT_PREFIX_FPS: &str = "fps=";
/// Key prefix for legacy `.dcut` clip start timestamp.
pub(crate) const DCUT_PREFIX_START: &str = "start=";
/// Key prefix for legacy `.dcut` clip end timestamp.
pub(crate) const DCUT_PREFIX_END: &str = "end=";
/// Key prefix for legacy `.dcut` playhead timestamp.
pub(crate) const DCUT_PREFIX_PLAYHEAD: &str = "playhead=";
/// Key prefix for legacy `.dcut` mute flag.
pub(crate) const DCUT_PREFIX_MUTE: &str = "mute=";
/// Key prefix for legacy `.dcut` volume percentage.
pub(crate) const DCUT_PREFIX_VOLUME: &str = "volume=";
/// Key prefix for legacy `.dcut` fade-in duration in milliseconds.
pub(crate) const DCUT_PREFIX_FADE_IN: &str = "fade_in=";
/// Key prefix for legacy `.dcut` fade-out duration in milliseconds.
pub(crate) const DCUT_PREFIX_FADE_OUT: &str = "fade_out=";
/// Key prefix for legacy `.dcut` compact audio directive.
pub(crate) const DCUT_PREFIX_AUDIO: &str = "audio=";
/// Key prefix for legacy `.dcut` crop rectangle directive.
pub(crate) const DCUT_PREFIX_CROP: &str = "crop=";
/// Key prefix for legacy `.dcut` mask rectangle and motion directive.
pub(crate) const DCUT_PREFIX_MASK: &str = "mask=";
/// Key prefix for legacy `.dcut` mask feather radius in pixels.
pub(crate) const DCUT_PREFIX_MASK_FEATHER: &str = "mask_feather=";
/// Key prefix for legacy `.dcut` mask inversion boolean.
pub(crate) const DCUT_PREFIX_MASK_INVERT: &str = "mask_invert=";
/// Key prefix for legacy `.dcut` outside-mask alias boolean.
pub(crate) const DCUT_PREFIX_MASK_OUTSIDE: &str = "mask_outside=";
/// Key prefix for legacy `.dcut` mask motion trajectory directive.
pub(crate) const DCUT_PREFIX_MOTION: &str = "motion=";
/// Key prefix for legacy `.dcut` effect name and optional strength or keyframes.
pub(crate) const DCUT_PREFIX_EFFECT: &str = "effect=";
/// Key prefix for legacy `.dcut` scalar effect strength percentage.
pub(crate) const DCUT_PREFIX_STRENGTH: &str = "strength=";
/// Legacy `.dcut` true boolean literal.
pub(crate) const DCUT_LITERAL_TRUE: &str = "true";
/// Legacy `.dcut` compact audio mute keyword.
pub(crate) const DCUT_AUDIO_MUTE: &str = "mute";
/// Legacy `.dcut` compact audio mute prefix with gain/fade parameters.
pub(crate) const DCUT_AUDIO_MUTE_PREFIX: &str = "mute:";
/// Legacy `.dcut` compact audio active prefix with gain/fade parameters.
pub(crate) const DCUT_AUDIO_PREFIX: &str = "audio:";
/// Legacy `.dcut` inverted outside-mask prefix.
pub(crate) const DCUT_MASK_OUT_PREFIX: &str = "out:";
/// Legacy `.dcut` smooth mask motion interpolation prefix.
pub(crate) const DCUT_MOTION_SMOOTH: &str = "smooth:";
/// Legacy `.dcut` hold mask motion interpolation prefix.
pub(crate) const DCUT_MOTION_HOLD: &str = "hold:";
/// Legacy `.dcut` no-op effect keyword.
pub(crate) const DCUT_EFFECT_NONE: &str = "none";
/// Legacy `.dcut` monochrome effect keyword.
pub(crate) const DCUT_EFFECT_MONO: &str = "mono";
/// Legacy `.dcut` warm temperature effect keyword.
pub(crate) const DCUT_EFFECT_WARM: &str = "warm";
/// Legacy `.dcut` cool temperature effect keyword.
pub(crate) const DCUT_EFFECT_COOL: &str = "cool";
/// Legacy `.dcut` vivid vibrance effect keyword.
pub(crate) const DCUT_EFFECT_VIVID: &str = "vivid";
/// Legacy `.dcut` blur effect keyword.
pub(crate) const DCUT_EFFECT_BLUR: &str = "blur";
/// Legacy `.dcut` negative inversion effect keyword.
pub(crate) const DCUT_EFFECT_NEGATIVE: &str = "negative";
/// Legacy `.dcut` light spatial denoise effect keyword.
pub(crate) const DCUT_EFFECT_DENOISE_LIGHT: &str = "denoise-light";
/// Legacy `.dcut` standard denoise effect keyword.
pub(crate) const DCUT_EFFECT_DENOISE: &str = "denoise";
/// Legacy `.dcut` strong spatial denoise effect keyword.
pub(crate) const DCUT_EFFECT_DENOISE_STRONG: &str = "denoise-strong";
/// Legacy `.dcut` temporal denoise effect keyword.
pub(crate) const DCUT_EFFECT_DENOISE_TEMPORAL: &str = "denoise-temporal";
/// Extended `.dcut` motion-aware temporal denoise [`VideoEffect::TemporalDenoise`] keyword.
pub(crate) const DCUT_EFFECT_TEMPORAL_DENOISE: &str = "temporal_denoise";
/// Extended `.dcut` SMPTE dailies [`VideoEffect::TimecodeBurnIn`] keyword.
pub(crate) const DCUT_EFFECT_TIMECODE_BURNIN: &str = "timecode_burnin";
/// Extended `.dcut` commercial [`VideoEffect::ChromaKey`] keyword.
pub(crate) const DCUT_EFFECT_CHROMA_KEY: &str = "chroma_key";
/// Extended `.dcut` cinema highlight [`VideoEffect::Halation`] keyword.
pub(crate) const DCUT_EFFECT_HALATION: &str = "halation";
/// Extended `.dcut` cinema [`VideoEffect::AnamorphicStreak`] keyword.
pub(crate) const DCUT_EFFECT_ANAMORPHIC_STREAK: &str = "anamorphic_streak";
/// Extended `.dcut` bilateral-grid [`VideoEffect::SkinBeautyDenoise`] keyword.
pub(crate) const DCUT_EFFECT_SKIN_BEAUTY: &str = "skin_beauty";
/// Undo label for freeze-frame insertion.
pub(crate) const UNDO_LABEL_FREEZE: &str = "FreezeFrame";
/// Undo label for clip playback reversal.
pub(crate) const UNDO_LABEL_REVERSE: &str = "ReverseClip";
/// Display suffix appended to generated freeze-frame hold clips.
pub(crate) const FREEZE_CLIP_SUFFIX: &str = " (Freeze)";
/// Health audit message when a timeline contains no video or audio clips.
pub(crate) const HEALTH_MSG_EMPTY: &str = "timeline contains no video or audio clips";
/// Health audit message for unintended same-track clip overlap.
pub(crate) const HEALTH_MSG_OVERLAP: &str = "overlapping clips on same track without transition";
/// Health audit message for a zero-duration or non-finite clip range.
pub(crate) const HEALTH_MSG_ZERO_DUR: &str = "clip has zero or non-finite duration";
/// Health audit message for a marker falling outside valid timeline bounds.
pub(crate) const HEALTH_MSG_MARKER_RANGE: &str =
    "marker timestamp or span is outside timeline bounds";
/// Health audit message for a clip referencing an empty or missing media file.
pub(crate) const HEALTH_MSG_MISSING_MEDIA: &str =
    "clip references a missing or empty media file path";
/// Health audit message for a clip referencing an empty or missing proxy file.
pub(crate) const HEALTH_MSG_MISSING_PROXY: &str =
    "clip references a missing or empty proxy file path";
/// Health audit message for a clip containing non-finite keyframe, mask or speed-ramp parameters.
pub(crate) const HEALTH_MSG_NON_FINITE_KF: &str =
    "clip contains non-finite keyframe, mask or speed-ramp parameter";
/// Extended `.dcut` directive prefix for persisted motion-graphics [`TitlePreset`] overlays.
pub(crate) const DCUT_PREFIX_TITLE_PRESET: &str = "title_preset=";
/// Serialization key for [`TitlePreset::LowerThird`].
pub(crate) const TITLE_PRESET_KEY_LOWER_THIRD: &str = "lower_third";
/// Serialization key for [`TitlePreset::CenteredCard`].
pub(crate) const TITLE_PRESET_KEY_CENTERED_CARD: &str = "centered_card";
/// Serialization key for [`TitlePreset::EndCrawl`].
pub(crate) const TITLE_PRESET_KEY_END_CRAWL: &str = "end_crawl";
/// Default overlay track name created for `.dcut` imported title presets.
pub(crate) const DEFAULT_TRACK_TITLES: &str = "Titles";
/// Undo label for title preset insertion.
pub(crate) const UNDO_LABEL_TITLE: &str = "TitlePreset";
/// Percent-escape token for `%` in `.dcut` delimited fields.
pub(crate) const DCUT_ESC_PCT: &str = "%25";
/// Percent-escape token for `|` in `.dcut` delimited fields.
pub(crate) const DCUT_ESC_PIPE: &str = "%7C";
/// Percent-escape token for `\n` in `.dcut` delimited fields.
pub(crate) const DCUT_ESC_LF: &str = "%0A";
/// Percent-escape token for `\r` in `.dcut` delimited fields.
pub(crate) const DCUT_ESC_CR: &str = "%0D";
/// ASCII percent byte prefix starting `.dcut` hex escapes.
pub(crate) const DCUT_ESC_BYTE: u8 = b'%';
/// ASCII `'0'` byte lower bound for `.dcut` hex nibble decoding.
pub(crate) const DCUT_HEX_ZERO: u8 = b'0';
/// ASCII `'9'` byte upper bound for `.dcut` hex nibble decoding.
pub(crate) const DCUT_HEX_NINE: u8 = b'9';
/// ASCII `'a'` byte lower bound for `.dcut` lowercase hex nibble decoding.
pub(crate) const DCUT_HEX_LOWER_A: u8 = b'a';
/// ASCII `'f'` byte upper bound for `.dcut` lowercase hex nibble decoding.
pub(crate) const DCUT_HEX_LOWER_F: u8 = b'f';
/// ASCII `'A'` byte lower bound for `.dcut` uppercase hex nibble decoding.
pub(crate) const DCUT_HEX_UPPER_A: u8 = b'A';
/// ASCII `'F'` byte upper bound for `.dcut` uppercase hex nibble decoding.
pub(crate) const DCUT_HEX_UPPER_F: u8 = b'F';
