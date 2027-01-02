use super::*;

/// Cached 256-entry exact sRGB `u8` to linear `f32` lookup table.
pub(crate) static SRGB_U8_TO_LINEAR_LUT: OnceLock<[f32; 256]> = OnceLock::new();
/// Cached 65536-entry linear `[0, 1]` to sRGB `u8` lookup table.
pub(crate) static LINEAR_TO_SRGB_U8_LUT: OnceLock<Vec<u8>> = OnceLock::new();
/// Cached 4097-entry linear `[0, 1]` to sRGB `f32` lookup table for 16-bit interpolation.
pub(crate) static LINEAR_TO_SRGB_F32_LUT: OnceLock<Vec<f32>> = OnceLock::new();
/// Cached list of encoder names supported by the host FFmpeg executable.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) static FFMPEG_ENCODERS_CACHE: OnceLock<Vec<String>> = OnceLock::new();
/// Cached runtime usability probe results for desktop hardware encoders (`encoder_name -> usable`).
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) static FFMPEG_USABLE_HW_CACHE: OnceLock<Mutex<BTreeMap<String, bool>>> = OnceLock::new();
