use super::*;

pub(crate) const COMMAND: &str = "video";
pub(crate) const INVALID: &str = "Invalid or missing video argument. Use --help.";
pub(crate) const TIME_ORDER: &str = "END must be greater than START.";
pub(crate) const TO_EOF: &str = "eof";
pub(crate) const END_DURATION: &str = "END exceeds the source duration";
pub(crate) const TIME_DECIMAL: &str = "START and END must be finite nonnegative decimal seconds.";
pub(crate) const AUDIO_ERROR: &str =
    "Use mute or audio:percent:in_ms:out_ms (0–200%, 0–600000 ms).";
pub(crate) const AUDIO_NO_END: &str = "淡出需要明确的出点秒数";
pub(crate) const AUDIO_OVERLAP: &str = "淡入与淡出总时长不能超过选段";
pub(crate) const AUDIO_MISSING: &str = "原片无音轨，请先还原音量和淡化";
pub(crate) const KEEP_AUDIO: &str = "keep";
pub(super) const AUDIO: &str = "audio";
pub(super) const MAX_VOLUME: u32 = 200;
pub(super) const MAX_FADE_MS: u32 = 600_000;
pub(crate) const ORIGINAL_AUDIO: ClipAudio = ClipAudio {
    muted: false,
    volume: 100,
    fade_in: 0,
    fade_out: 0,
};
pub(crate) const MUTE: &str = "mute";
pub(crate) const EFFECT_ERROR: &str = "EFFECT must be none, mono, blur, negative, denoise-light, denoise, denoise-strong or denoise-temporal. Except for none, append @percent or @time=percent[:time=percent...] with 1–16 increasing source times and whole percentages 0–100.";
// A five-frame filter needs two preceding decoded frames, not two clock ticks.
pub(super) const HISTORY_FRAMES: u8 = 2;
pub(super) const HISTORY_SECONDS: f64 = 0.25;
pub(crate) const CONTEXT_PREFIX: &str = "from:";
pub(super) const CONTEXT_ERROR: &str =
    "from:IN is for denoise-temporal PNG only; IN must not exceed START.";
pub(crate) const FULL_STRENGTH: u8 = 100;
pub(super) const MIX_MARKER: char = '@';
pub(super) const KEY_VALUE: char = '=';
pub(crate) const MAX_STRENGTH_KEYS: usize = 16;
pub(crate) const CROP_ERROR: &str = "CROP must be - or x,y,w,h with positive integer pixels.";
pub(crate) const MASK_ERROR: &str = "MASK must be - or [outside:]x,y,w,h[~pixels][@t0:t1:x1,y1[:t2:x2,y2...]] with 2–16 increasing times.";
pub(super) const OUTSIDE_PREFIX: &str = "outside:";
pub(crate) const FEATHER_MARKER: char = '~';
pub(crate) const FEATHER_ERROR: &str =
    "MASK feather must be a nonnegative integer smaller than half the shorter side.";
pub(crate) const MAX_MASK_KEYS: usize = 16;
/// Seconds per step label, leaving a guard on each side of the source second.
pub(super) const HOLD_SLOT: usize = 4;
pub(super) const HOLD_BLOCK: usize = HOLD_SLOT * MAX_MASK_KEYS;
pub(crate) const SMOOTH_PREFIX: &str = "smooth:";
pub(crate) const HOLD_PREFIX: &str = "hold:";
pub(crate) const MOTION_MARKER: char = '@';
pub(crate) const OMIT: &str = "-";
pub(crate) const INPUT_ERROR: &str =
    "IN must be an existing local regular file, not a URL, playlist or option.";
pub(crate) const INPUT_EXTENSIONS: [&str; 6] = ["mp4", "mov", "m4v", "mkv", "webm", "avi"];
pub(crate) const OUTPUT_ERROR: &str =
    "OUT must be a new local .mp4 or .png file without pattern characters.";
pub(crate) const OUTPUT_EXISTS: &str = "Output already exists; use a new path.";
pub(crate) const MP4_EXTENSION: &str = "mp4";
pub(crate) const PNG_EXTENSION: &str = "png";
pub(crate) const PERCENT: char = '%';
pub(crate) const FFMPEG_MISSING: &str = "ffmpeg is not installed or is not available on PATH.";
pub(crate) const FFMPEG_SPAWN: &str = "ffmpeg could not be started.";
pub(crate) const UNKNOWN_FFMPEG_ERROR: &str = "unknown ffmpeg error";
pub(crate) const FFMPEG_INPUT: &str = "ffmpeg could not open IN as an allowed single-file video.";
pub(crate) const FFMPEG_FAILED: &str = "ffmpeg could not render the requested video.";
pub(crate) const DECODE_FAILED: &str =
    "ffmpeg could not decode the requested frame; check that the source is complete.";
pub(crate) const NO_FRAMES: &str = "ffmpeg produced no video frames; check START and END.";
pub(crate) const EMPTY_OUTPUT: &str = "ffmpeg produced an empty output file.";
pub(crate) const CROP_BOUNDS: &str = "CROP rectangle exceeds the input frame bounds.";
pub(crate) const MASK_BOUNDS: &str = "MASK rectangle exceeds the post-crop frame bounds.";
pub(crate) const FFMPEG: &str = "ffmpeg";
pub(crate) const DURATION_PRECISION: f64 = 0.01;
pub(super) const FFMPEG_DIR: &str = "DARKROOM_FFMPEG_DIR";
pub(super) const INVALID_DIR: &str = "DARKROOM_FFMPEG_DIR must be an absolute path.";
/// Never enable network, stream playlists or interactive input on a user-selected file.
pub(super) const INPUT_POLICY: [&str; 6] = [
    "-hide_banner",
    "-nostdin",
    "-protocol_whitelist",
    "file",
    "-format_whitelist",
    "mov,matroska,webm,avi",
];
pub(super) const STAGING: &str = ".tmp-darkroom-";
pub(super) const INPUT_OPTION: &str = "-i";
pub(super) const SEEK: &str = "-ss";
pub(super) const LENGTH: &str = "-t";
pub(super) const SOURCE_CLOCK: [&str; 2] = ["-copyts", "-start_at_zero"];
pub(super) const AUDIO_FILTER: &str = "-af";
pub(crate) const FRAME_EPSILON: f64 = 1e-7;
pub(super) const RGB_FILTER: &str = "format=rgb24";
// 120 sub-ticks per millisecond represent 24, 25, 30, 60 and their NTSC variants.
pub(super) const MOTION_TICKS: u32 = 120;
/// Exact ticks per second on the expanded millisecond clock.
pub(crate) const MOTION_HZ: u32 = MOTION_TICKS * 1000;
pub(super) const FILTER_COMPLEX: &str = "-filter_complex";
pub(super) const RENDER: [&str; 2] = ["-loglevel", "level+error"];
pub(super) const STILL_DIAGNOSTICS: [&str; 2] = ["-loglevel", "level+verbose"];
pub(super) const FAILURE_LEVELS: [&str; 3] = ["[error]", "[fatal]", "[panic]"];
pub(super) const GRAPH_INPUT: &str = "[graph ";
pub(super) const RATE_RATIO: &str = "fr:";
pub(super) const MILLISECOND_BASE: &str = "tb:1/1000";
/// One nanosecond of frame-period error, expressed in motion ticks.
pub(super) const PERIOD_TOLERANCE: f64 = MOTION_HZ as f64 / 1_000_000_000.0;
pub(super) const RATE_PRECISION: f64 = 0.005_001;
pub(super) const VIDEO_TRACK: [&str; 6] = [
    "-map",
    "[video]",
    "-map_metadata",
    "-1",
    "-map_chapters",
    "-1",
];
pub(super) const AUDIO_TRACK: [&str; 6] = ["-map", "0:a:0?", "-c:a", "aac", "-b:a", "192k"];
pub(super) const MP4_FLAGS: [&str; 13] = [
    "-c:v",
    "libx264",
    "-fps_mode",
    "passthrough",
    "-preset",
    "veryfast",
    "-crf",
    "18",
    "-movflags",
    "+faststart",
    "-f",
    MP4_EXTENSION,
    "-pix_fmt",
];
pub(super) const PNG_FLAGS: [&str; 10] = [
    "-c:v",
    PNG_EXTENSION,
    "-pix_fmt",
    "rgb24",
    "-frames:v",
    "1",
    "-update",
    "1",
    "-f",
    "image2",
];
pub(super) const YUV420P: &str = "yuv420p";
pub(super) const YUV444P: &str = "yuv444p";
/// Overwrite only the private temporary file; publication refuses to clobber.
pub(super) const WRITE_TEMP: [&str; 4] = ["-progress", "pipe:1", "-nostats", "-y"];
pub(crate) const VIDEO_STREAM: &str = "Video:";
pub(crate) const AUDIO_STREAM: &str = "Audio:";
pub(crate) const DURATION_MARKER: &str = "Duration:";
pub(crate) const ROTATION_MARKER: &str = "rotation of ";
pub(super) const DISPLAY_MATRIX: &str = "display matrix";
pub(super) const LEGACY_MATRIX: &str = "displaymatrix";
pub(crate) const DIMENSION_X: char = 'x';
pub(crate) const FRAME_PROGRESS: &str = "frame=";
pub(crate) const ORIGINAL: MovieEffect = MovieEffect {
    token: "none",
    label: "原色",
    filter: "",
};
pub(super) const NEGATIVE: MovieEffect = MovieEffect {
    token: "negative",
    label: "负片",
    filter: "negate",
};
pub(crate) const BASIC_EFFECTS: [MovieEffect; 4] = [
    ORIGINAL,
    MovieEffect {
        token: "mono",
        label: "黑白",
        filter: "hue=s=0",
    },
    MovieEffect {
        token: "blur",
        label: "模糊",
        filter: "gblur=sigma=4:steps=3",
    },
    NEGATIVE,
];
// Compare the two neighbors on each side, rejecting large changes per channel.
pub(crate) const TEMPORAL: MovieEffect = MovieEffect {
    token: "denoise-temporal",
    label: "时域降噪",
    filter: "format=gbrp,atadenoise=s=5:a=p:0a=0.10:0b=0.16:1a=0.10:1b=0.16:2a=0.10:2b=0.16,format=rgb24",
};
// Shared order for the two rows of denoising controls.
pub(crate) const DENOISE_EFFECTS: [MovieEffect; 4] = [
    MovieEffect {
        token: "denoise-light",
        label: "轻度降噪",
        filter: "format=gbrp,bilateral=sigmaS=1.25:sigmaR=0.04:planes=7",
    },
    MovieEffect {
        token: "denoise",
        label: "标准降噪",
        filter: "format=gbrp,bilateral=sigmaS=2:sigmaR=0.075:planes=7",
    },
    MovieEffect {
        token: "denoise-strong",
        label: "强力降噪",
        filter: "format=gbrp,bilateral=sigmaS=3:sigmaR=0.125:planes=7",
    },
    TEMPORAL,
];
pub(crate) const URL_SCHEME: &str = "://";
pub(crate) const DASH: char = '-';
pub(crate) const SLASH: char = '/';
pub(crate) const BACKSLASH: char = '\\';
pub(crate) const COLON: char = ':';
pub(crate) const COMMA: char = ',';
pub(crate) const DOT: u8 = b'.';

pub(super) const STREAM: &str = "Stream #";
pub(super) const FPS: &str = " fps";
pub(super) const COVER: &str = "(attached pic)";
