/// Error returned when native FFmpeg operations are invoked on non-desktop targets.
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
#[cfg(any(not(target_os = "linux"), target_env = "ohos"))]
pub(crate) const ERR_VIDEO_PLATFORM: &str =
    "native ffmpeg video backend is only available on desktop targets";
/// Error returned when spawning the FFmpeg child process fails.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const ERR_FFMPEG_EXEC: &str = "failed to run ffmpeg process";
/// Error returned when probing video stream metadata fails.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const ERR_FFMPEG_PROBE: &str = "failed to parse video stream metadata";
/// Error returned when FFmpeg frame decoding returns unexpected byte lengths.
pub(crate) const ERR_FFMPEG_DECODE: &str = "ffmpeg frame decode produced unexpected byte length";
/// Error returned when FFmpeg video or audio encoding fails.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const ERR_FFMPEG_ENCODE: &str = "ffmpeg video export failed";
/// Error returned when export is aborted by the progress callback.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const ERR_EXPORT_CANCELLED: &str = "video export cancelled by caller";
/// Error returned when attempting to export an empty timeline range.
pub(crate) const ERR_EXPORT_EMPTY: &str = "timeline duration is zero; nothing to export";
/// Default CRF quality factor for H.264/H.265/VP9/AV1 exports.
pub(crate) const DEFAULT_EXPORT_CRF: u8 = 18;
/// Default audio bitrate in kbps.
pub(crate) const DEFAULT_AUDIO_KBPS: u32 = 192;
/// Maximum index for the 16-bit-indexed linear-to-sRGB u8 lookup table.
pub(crate) const LINEAR_U8_LUT_MAX: usize = 65_535;
/// Number of uniform intervals in the linear-to-sRGB f32 interpolation table.
pub(crate) const LINEAR_F32_LUT_STEPS: usize = 4096;
/// Maximum forward frame gap skipped directly on an open streaming pipe before seeking.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const STREAM_SKIP_THRESHOLD: i64 = 12;
/// Maximum simultaneous open FFmpeg streaming pipes held per session pool.
pub(crate) const MAX_ACTIVE_STREAMS: usize = 8;
/// PNG image format extension key.
pub(crate) const EXT_PNG: &str = "png";
/// Preset name for fastest encoding.
pub(crate) const PRESET_ULTRAFAST: &str = "ultrafast";
/// Preset name for superfast encoding.
pub(crate) const PRESET_SUPERFAST: &str = "superfast";
/// Preset name for veryfast encoding.
pub(crate) const PRESET_VERYFAST: &str = "veryfast";
/// Preset name for faster encoding.
pub(crate) const PRESET_FASTER: &str = "faster";
/// Preset name for fast encoding.
pub(crate) const PRESET_FAST: &str = "fast";
/// Preset name for medium encoding.
pub(crate) const PRESET_MEDIUM: &str = "medium";
/// Preset name for slow encoding.
pub(crate) const PRESET_SLOW: &str = "slow";
/// Preset name for slower encoding.
pub(crate) const PRESET_SLOWER: &str = "slower";
/// Preset name for veryslow encoding.
pub(crate) const PRESET_VERYSLOW: &str = "veryslow";
/// Default FFmpeg binary name on PATH.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_BIN: &str = "ffmpeg";
/// FFmpeg Windows executable filename.
#[cfg(target_os = "windows")]
pub(crate) const FFMPEG_EXE: &str = "ffmpeg.exe";
/// FFmpeg Unix executable filename.
#[cfg(any(target_os = "macos", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_EXE: &str = "ffmpeg";
/// Environment variable specifying an explicit FFmpeg directory.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const ENV_FFMPEG_DIR: &str = "DARKROOM_FFMPEG_DIR";
/// FFmpeg audio reverse filter token.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_FILTER_AREVERSE: &str = "areverse";
/// FFmpeg stereo channel layout filter token.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_FILTER_STEREO: &str = "aformat=channel_layouts=stereo";
/// FFmpeg overwrite flag.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_ARG_OVERWRITE: &str = "-y";
/// FFmpeg non-interactive stdin flag.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_ARG_NOSTDIN: &str = "-nostdin";
/// FFmpeg hide-banner flag.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_ARG_HIDE_BANNER: &str = "-hide_banner";
/// FFmpeg list-encoders query flag.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_ARG_ENCODERS: &str = "-encoders";
/// FFmpeg loglevel flag.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_ARG_LOGLEVEL: &str = "-loglevel";
/// FFmpeg error loglevel value.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_VAL_ERROR: &str = "error";
/// FFmpeg format flag.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_ARG_FMT: &str = "-f";
/// FFmpeg rawvideo container token.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_VAL_RAWVIDEO: &str = "rawvideo";
/// FFmpeg lavfi virtual input token.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_VAL_LAVFI: &str = "lavfi";
/// FFmpeg stereo 48 kHz silence generator source.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_VAL_ANULLSRC: &str = "anullsrc=r=48000:cl=stereo";
/// FFmpeg pixel format flag.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_ARG_PIXFMT: &str = "-pix_fmt";
/// FFmpeg 8-bit RGBA raw pipe pixel format.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_VAL_RGBA: &str = "rgba";
/// FFmpeg 16-bit RGB little-endian raw pipe pixel format for 10-bit/HDR export.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_VAL_RGB48LE: &str = "rgb48le";
/// FFmpeg 8-bit YUV 4:2:0 pixel format.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_VAL_YUV420P: &str = "yuv420p";
/// FFmpeg 10-bit YUV 4:2:0 pixel format.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_VAL_YUV420P10LE: &str = "yuv420p10le";
/// FFmpeg 8-bit YUV 4:2:2 pixel format for DNxHR HQ.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_VAL_YUV422P: &str = "yuv422p";
/// FFmpeg 10-bit YUV 4:2:2 pixel format for ProRes and DNxHR HQX.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_VAL_YUVA444P: &str = "yuv422p10le";
/// FFmpeg frame dimensions flag.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_ARG_SIZE: &str = "-s";
/// FFmpeg frame rate flag.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_ARG_RATE: &str = "-r";
/// FFmpeg input flag.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_ARG_INPUT: &str = "-i";
/// FFmpeg duration flag.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_ARG_DURATION: &str = "-t";
/// FFmpeg seek flag.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_ARG_SEEK: &str = "-ss";
/// FFmpeg video frame limit flag.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_ARG_VFRAMES: &str = "-frames:v";
/// FFmpeg video filter flag.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_ARG_VF: &str = "-vf";
/// FFmpeg video codec flag.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_ARG_VCODEC: &str = "-c:v";
/// FFmpeg video profile flag.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_ARG_VPROFILE: &str = "-profile:v";
/// FFmpeg video bitrate flag.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_ARG_VBITRATE: &str = "-b:v";
/// FFmpeg encoder speed preset flag.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_ARG_PRESET: &str = "-preset";
/// FFmpeg quality factor flag for VideoToolbox hardware encoders.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_ARG_QV: &str = "-q:v";
/// FFmpeg CRF flag.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_ARG_CRF: &str = "-crf";
/// FFmpeg movflags argument.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_ARG_MOVFLAGS: &str = "-movflags";
/// FFmpeg faststart movflag value.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_VAL_FASTSTART: &str = "+faststart";
/// FFmpeg HDR color primaries flag.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_ARG_COLOR_PRIMARIES: &str = "-color_primaries";
/// FFmpeg HDR color transfer flag.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_ARG_COLOR_TRC: &str = "-color_trc";
/// FFmpeg HDR colorspace flag.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_ARG_COLORSPACE: &str = "-colorspace";
/// BT.2020 color primaries identifier.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_VAL_BT2020: &str = "bt2020";
/// SMPTE ST 2084 PQ HDR transfer identifier.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_VAL_SMPTE2084: &str = "smpte2084";
/// BT.2020 non-constant luminance colorspace identifier.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_VAL_BT2020NC: &str = "bt2020nc";
/// FFmpeg stdin pipe identifier.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_VAL_PIPE_IN: &str = "pipe:0";
/// FFmpeg stdout pipe identifier.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_VAL_PIPE_OUT: &str = "pipe:1";
/// Software H.264 encoder name.
pub(crate) const FFMPEG_CODEC_H264: &str = "libx264";
/// Software H.265 encoder name.
pub(crate) const FFMPEG_CODEC_H265: &str = "libx265";
/// Software VP9 encoder name.
pub(crate) const FFMPEG_CODEC_VP9: &str = "libvpx-vp9";
/// Software ProRes encoder name.
pub(crate) const FFMPEG_CODEC_PRORES: &str = "prores_ks";
/// Software SVT-AV1 encoder name.
pub(crate) const FFMPEG_CODEC_SVTAV1: &str = "libsvtav1";
/// Software libaom AV1 fallback encoder name.
pub(crate) const FFMPEG_CODEC_AOMAV1: &str = "libaom-av1";
/// Software DNxHR/DNxHD encoder name.
pub(crate) const FFMPEG_CODEC_DNXHD: &str = "dnxhd";
/// DNxHR HQ 8-bit profile token.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_PROFILE_DNXHR_HQ: &str = "dnxhr_hq";
/// DNxHR HQX 10-bit profile token.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_PROFILE_DNXHR_HQX: &str = "dnxhr_hqx";
/// Animated GIF encoder name.
pub(crate) const FFMPEG_CODEC_GIF: &str = "gif";
/// Apple VideoToolbox H.264 hardware encoder name.
pub(crate) const FFMPEG_CODEC_H264_VT: &str = "h264_videotoolbox";
/// Apple VideoToolbox HEVC hardware encoder name.
pub(crate) const FFMPEG_CODEC_HEVC_VT: &str = "hevc_videotoolbox";
/// Apple VideoToolbox ProRes hardware encoder name.
pub(crate) const FFMPEG_CODEC_PRORES_VT: &str = "prores_videotoolbox";
/// NVIDIA NVENC H.264 hardware encoder name.
pub(crate) const FFMPEG_CODEC_H264_NVENC: &str = "h264_nvenc";
/// NVIDIA NVENC HEVC hardware encoder name.
pub(crate) const FFMPEG_CODEC_HEVC_NVENC: &str = "hevc_nvenc";
/// NVIDIA NVENC AV1 hardware encoder name.
pub(crate) const FFMPEG_CODEC_AV1_NVENC: &str = "av1_nvenc";
/// VAAPI H.264 hardware encoder name.
pub(crate) const FFMPEG_CODEC_H264_VAAPI: &str = "h264_vaapi";
/// VAAPI HEVC hardware encoder name.
pub(crate) const FFMPEG_CODEC_HEVC_VAAPI: &str = "hevc_vaapi";
/// VAAPI AV1 hardware encoder name.
pub(crate) const FFMPEG_CODEC_AV1_VAAPI: &str = "av1_vaapi";
/// Audio WAV PCM encoder name.
pub(crate) const FFMPEG_ACODEC_PCM_S16LE: &str = "pcm_s16le";
/// Audio AAC encoder name.
pub(crate) const FFMPEG_ACODEC_AAC: &str = "aac";
/// Audio FLAC encoder name.
pub(crate) const FFMPEG_ACODEC_FLAC: &str = "flac";
/// Audio Opus encoder name.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_ACODEC_OPUS: &str = "libopus";
/// FFmpeg probe duration header token.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_TOKEN_DURATION: &str = "Duration:";
/// FFmpeg probe video stream token.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_TOKEN_VIDEO: &str = "Video:";
/// FFmpeg probe audio stream token.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_TOKEN_AUDIO: &str = "Audio:";
/// FFmpeg probe frame rate suffix token.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_TOKEN_FPS: &str = "fps";
/// FFmpeg unknown duration sentinel token.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_TOKEN_NA: &str = "N/A";
/// FFmpeg complex filter graph flag.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_ARG_FILTER_COMPLEX: &str = "-filter_complex";
/// FFmpeg stream map flag.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_ARG_MAP: &str = "-map";
/// FFmpeg audio codec flag.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_ARG_ACODEC: &str = "-c:a";
/// FFmpeg audio bitrate flag.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_ARG_ABITRATE: &str = "-b:a";
/// FFmpeg shortest stream duration flag.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_ARG_SHORTEST: &str = "-shortest";
/// FFmpeg primary video input map label.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_VAL_MAP_V0: &str = "0:v:0";
/// FFmpeg mixed audio output filter pad label.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_VAL_MAP_AOUT: &str = "[aout]";
/// FFmpeg audio PTS reset filter token.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_FILTER_ASETPTS: &str = "asetpts=PTS-STARTPTS";
/// FFmpeg 2x atempo speed step filter.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_FILTER_ATEMPO_UP: &str = "atempo=2.0";
/// FFmpeg 0.5x atempo speed step filter.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_FILTER_ATEMPO_DN: &str = "atempo=0.5";
/// FFmpeg hardware encoder quality value when CRF/bitrate is omitted.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_VAL_VT_QUALITY: &str = "65";
/// FFmpeg null muxer format identifier for hardware encoder runtime probes.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_VAL_NULL: &str = "null";
/// FFmpeg synthetic 1-frame lavfi source used to probe hardware encoder usability at runtime.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_VAL_HW_PROBE_SRC: &str = "color=c=black:s=64x64:d=0.04";
/// FFmpeg single-frame count token for runtime probes.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_VAL_ONE: &str = "1";
/// FFmpeg null output sink path token.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_VAL_DASH: &str = "-";
/// Maximum thumbnail count extracted in one filmstrip pass.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const MAX_FILMSTRIP_FRAMES: usize = 256;
/// FFmpeg fast decode flags2 argument.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_ARG_FLAGS2: &str = "-flags2";
/// FFmpeg skip-loop-filter argument.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_ARG_SKIP_LOOP: &str = "-skip_loop_filter";
/// FFmpeg skip-frame argument for fast keyframe-only thumbnail scanning.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_ARG_SKIP_FRAME: &str = "-skip_frame";
/// FFmpeg skip-frame value retaining only I-frames.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_VAL_NOKEY: &str = "nokey";
/// FFmpeg disable-all value for skip_loop_filter.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_VAL_ALL: &str = "all";
/// FFmpeg fps_mode flag replacing legacy vsync.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_ARG_FPS_MODE: &str = "-fps_mode";
/// FFmpeg variable frame rate mode token.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_VAL_VFR: &str = "vfr";
/// FFmpeg disable-audio stream flag.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_ARG_AN: &str = "-an";
/// FFmpeg disable-subtitle stream flag.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_ARG_SN: &str = "-sn";
/// FFmpeg disable-data stream flag.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_ARG_DN: &str = "-dn";
/// Proxy encode CRF quality value balancing speed and preview clarity.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const PROXY_CRF_STR: &str = "28";
/// Proxy encode audio bitrate value.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const PROXY_AUDIO_BITRATE: &str = "96k";
