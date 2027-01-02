/// Error message when audio PCM input has invalid channel count, sample rate or empty buffer.
pub(crate) const ERR_AUDIO_INPUT: &str = "invalid audio pcm input parameters";
/// Error message when desktop FFmpeg audio decoding fails.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const ERR_AUDIO_DECODE: &str = "failed to decode audio stream via ffmpeg";
/// FFmpeg argument selecting float32 little-endian raw PCM output format.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_VAL_F32LE: &str = "f32le";
/// FFmpeg argument selecting no video stream during audio decode.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_ARG_VN: &str = "-vn";
/// FFmpeg argument selecting audio sample rate.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_ARG_AR: &str = "-ar";
/// FFmpeg argument selecting audio channel count.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_ARG_AC: &str = "-ac";
/// Default PCM analysis sample rate (48 kHz broadcast standard).
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const AUDIO_ANALYSIS_SAMPLE_RATE: u32 = 48_000;
/// Default PCM analysis sample rate formatted for FFmpeg CLI.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_VAL_SR_48000: &str = "48000";
/// Default PCM analysis channel count (stereo).
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) const FFMPEG_VAL_AC_2: &str = "2";
/// Floor decibel level reported for silence.
pub(crate) const SILENCE_FLOOR_DB: f64 = -144.0;
/// ITU-R BS.1770-4 loudness offset constant in LUFS.
pub(crate) const BS1770_LUFS_OFFSET: f64 = -0.691;
/// ITU-R BS.1770-4 absolute gating threshold in LUFS.
pub(crate) const BS1770_ABS_GATE_LUFS: f64 = -70.0;
/// ITU-R BS.1770-4 relative gating offset in LU.
pub(crate) const BS1770_REL_GATE_LU: f64 = -10.0;
/// ITU-R BS.1770-4 stage-1 high-shelf analog center frequency in Hz.
pub(crate) const BS1770_SHELF_F0: f64 = 1_681.974_450_955_533;
/// ITU-R BS.1770-4 stage-1 high-shelf gain in dB.
pub(crate) const BS1770_SHELF_GAIN_DB: f64 = 3.999_843_853_973_347;
/// ITU-R BS.1770-4 stage-1 high-shelf quality factor.
pub(crate) const BS1770_SHELF_Q: f64 = 0.707_175_236_955_419_6;
/// ITU-R BS.1770-4 stage-2 RLB high-pass center frequency in Hz.
pub(crate) const BS1770_HP_F0: f64 = 38.135_470_876_024_44;
/// ITU-R BS.1770-4 stage-2 RLB high-pass quality factor.
pub(crate) const BS1770_HP_Q: f64 = 0.500_327_037_323_877_3;
/// Number of taps per polyphase branch in the 4x oversampling True-Peak FIR filter.
pub(crate) const TRUE_PEAK_TAPS: usize = 12;
/// Window subdivisions per second (10 ms analysis hop) used for silence detection.
pub(crate) const SILENCE_WINDOWS_PER_SEC: u32 = 100;
/// Default dBFS threshold when silence detection receives a non-finite threshold.
pub(crate) const DEFAULT_SILENCE_THRESHOLD_DB: f32 = -40.0;
/// Default minimum silence region duration in seconds when caller passes a non-finite bound.
pub(crate) const DEFAULT_SILENCE_MIN_DUR_SEC: f64 = 0.25;
/// Broadcast-standard default True-Peak limiter ceiling in dBTP (`-1.0 dBTP` EBU R128 / ITU-R BS.1770).
pub(crate) const DEFAULT_LIMITER_CEILING_DBTP: f32 = -1.0;
/// Default lookahead window in milliseconds for [`AudioLimiter`].
pub(crate) const DEFAULT_LIMITER_LOOKAHEAD_MS: f32 = 5.0;
/// Default release recovery constant in milliseconds for [`AudioLimiter`].
pub(crate) const DEFAULT_LIMITER_RELEASE_MS: f32 = 60.0;
/// Slight safety margin multiplier preventing inter-sample FIR ringing from exceeding the nominal ceiling.
pub(crate) const LIMITER_TP_HEADROOM: f64 = 0.996;
/// Maximum closed-loop refinement iterations during target-LUFS loudness normalization.
pub(crate) const NORMALIZE_MAX_ITERS: usize = 6;
/// Integrated loudness convergence tolerance in LU for [`AudioIo::normalize_loudness`].
pub(crate) const NORMALIZE_TOLERANCE_LU: f64 = 0.08;
/// Error returned when loudness normalization receives invalid target LUFS or ceiling parameters.
pub(crate) const ERR_NORMALIZE_PARAMS: &str = "invalid loudness normalization parameters";
/// Default sibilance crossover frequency in Hertz for [`AudioFilter::DeEsser`].
pub(crate) const DEFAULT_DEESSER_FREQ_HZ: f32 = 6000.0;
/// Default sibilance detection threshold in dBFS for [`AudioFilter::DeEsser`].
pub(crate) const DEFAULT_DEESSER_THRESHOLD_DB: f32 = -24.0;
/// Default sibilance compression ratio for [`AudioFilter::DeEsser`].
pub(crate) const DEFAULT_DEESSER_RATIO: f32 = 4.0;
/// Default maximum sibilance attenuation in dB for [`AudioFilter::DeEsser`].
pub(crate) const DEFAULT_DEESSER_MAX_REDUCTION_DB: f32 = 12.0;
/// Default minimum tempo bound in BPM for [`AudioIo::detect_beats`].
pub(crate) const DEFAULT_BEAT_MIN_BPM: f32 = 60.0;
/// Default maximum tempo bound in BPM for [`AudioIo::detect_beats`].
pub(crate) const DEFAULT_BEAT_MAX_BPM: f32 = 180.0;
/// Analysis hop rate in frames per second (`200 Hz` = `5 ms` resolution) for beat detection.
pub(crate) const BEAT_HOPS_PER_SEC: u32 = 200;
