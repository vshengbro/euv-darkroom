#[cfg(not(any(target_os = "macos", target_os = "windows")))]
#[cfg(any(not(target_os = "linux"), target_env = "ohos"))]
pub(crate) const ERR_VIDEO_PLATFORM: &str =
    "native ffmpeg video backend is only available on desktop targets";
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const ERR_FFMPEG_EXEC: &str = "failed to run ffmpeg process";
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const ERR_FFMPEG_PROBE: &str = "failed to parse video stream metadata";
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const ERR_FFMPEG_DECODE: &str = "ffmpeg frame decode produced unexpected byte length";
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const ERR_FFMPEG_ENCODE: &str = "ffmpeg video export failed";
pub(crate) const ERR_EXPORT_EMPTY: &str = "timeline duration is zero; nothing to export";
pub(crate) const DEFAULT_EXPORT_CRF: u8 = 18;
pub(crate) const DEFAULT_AUDIO_KBPS: u32 = 192;
pub(crate) const EXT_PNG: &str = "png";
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_BIN: &str = "ffmpeg";
#[cfg(target_os = "windows")]
pub(crate) const FFMPEG_EXE: &str = "ffmpeg.exe";
#[cfg(any(target_os = "macos", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_EXE: &str = "ffmpeg";
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const ENV_FFMPEG_DIR: &str = "DARKROOM_FFMPEG_DIR";
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_FILTER_AREVERSE: &str = "areverse";
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_FILTER_STEREO: &str = "aformat=channel_layouts=stereo";
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_ARG_OVERWRITE: &str = "-y";
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_ARG_NOSTDIN: &str = "-nostdin";
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_ARG_LOGLEVEL: &str = "-loglevel";
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_VAL_ERROR: &str = "error";
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_ARG_FMT: &str = "-f";
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_VAL_RAWVIDEO: &str = "rawvideo";
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_ARG_PIXFMT: &str = "-pix_fmt";
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_VAL_RGBA: &str = "rgba";
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_VAL_YUV420P: &str = "yuv420p";
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_VAL_YUVA444P: &str = "yuv422p10le";
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_ARG_SIZE: &str = "-s";
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_ARG_RATE: &str = "-r";
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_ARG_INPUT: &str = "-i";
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_ARG_SEEK: &str = "-ss";
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_ARG_VFRAMES: &str = "-frames:v";
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_ARG_VF: &str = "-vf";
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_ARG_VCODEC: &str = "-c:v";
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_ARG_CRF: &str = "-crf";
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_ARG_MOVFLAGS: &str = "-movflags";
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_VAL_FASTSTART: &str = "+faststart";
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_VAL_PIPE_IN: &str = "pipe:0";
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_VAL_PIPE_OUT: &str = "pipe:1";
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_CODEC_H264: &str = "libx264";
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_CODEC_H265: &str = "libx265";
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_CODEC_VP9: &str = "libvpx-vp9";
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_CODEC_PRORES: &str = "prores_ks";
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_CODEC_GIF: &str = "gif";
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_TOKEN_DURATION: &str = "Duration:";
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_TOKEN_VIDEO: &str = "Video:";
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_TOKEN_AUDIO: &str = "Audio:";
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_TOKEN_FPS: &str = "fps";
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_TOKEN_NA: &str = "N/A";
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_ARG_FILTER_COMPLEX: &str = "-filter_complex";
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_ARG_MAP: &str = "-map";
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_ARG_ACODEC: &str = "-c:a";
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_ARG_ABITRATE: &str = "-b:a";
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_ARG_SHORTEST: &str = "-shortest";
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_VAL_MAP_V0: &str = "0:v:0";
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_VAL_MAP_AOUT: &str = "[aout]";
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_ACODEC_AAC: &str = "aac";
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_ACODEC_OPUS: &str = "libopus";
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_FILTER_ASETPTS: &str = "asetpts=PTS-STARTPTS";
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_FILTER_ATEMPO_UP: &str = "atempo=2.0";
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_FILTER_ATEMPO_DN: &str = "atempo=0.5";
