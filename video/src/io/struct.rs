use super::*;

/// Stateless media probing, frame decoding and timeline export service.
pub struct VideoIo;

/// Probed technical metadata of a source video file.
#[derive(Clone, Copy, Data, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct MediaProbe {
    /// Frame width in pixels.
    #[get(type(copy))]
    pub(crate) width: u32,
    /// Frame height in pixels.
    #[get(type(copy))]
    pub(crate) height: u32,
    /// Reported frame rate when present.
    #[get(skip)]
    pub(crate) fps: Option<f64>,
    /// Reported duration in seconds when present.
    #[get(skip)]
    pub(crate) duration_sec: Option<f64>,
    /// Whether the media file carries an audio stream.
    #[get(type(copy))]
    pub(crate) has_audio: bool,
}

/// Export configuration for rendering a [`VideoSession`] timeline.
#[derive(Clone, Copy, Data, Debug, Deserialize, PartialEq, Serialize)]
pub struct VideoExportOptions {
    /// Output video codec or sequence format.
    #[get(type(copy))]
    pub(crate) codec: VideoCodec,
    /// Output frame width (`0` = inherit project width).
    #[get(type(copy))]
    pub(crate) width: u32,
    /// Output frame height (`0` = inherit project height).
    #[get(type(copy))]
    pub(crate) height: u32,
    /// Output frame rate (`<= 0.0` = inherit project fps).
    #[get(type(copy))]
    pub(crate) fps: f64,
    /// Quality factor CRF (`0..=51`, lower is higher quality).
    #[get(type(copy))]
    pub(crate) crf: u8,
    /// Audio target bitrate in kbps.
    #[get(type(copy))]
    pub(crate) audio_bitrate_kbps: u32,
    /// Whether to include mixed audio in exported container.
    #[get(type(copy))]
    pub(crate) include_audio: bool,
    /// Optional start time override in seconds.
    #[get(skip)]
    pub(crate) start_sec: Option<f64>,
    /// Optional end time override in seconds.
    #[get(skip)]
    pub(crate) end_sec: Option<f64>,
}

/// One resolved audio segment queued for FFmpeg multi-track audio mixing during export.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[derive(Clone, Debug, Getter)]
pub(crate) struct AudioMixItem {
    /// Local path to source audio or video container.
    #[get(pub(crate))]
    pub(crate) path: String,
    /// Inclusive source trim start in seconds.
    #[get(pub(crate), type(copy))]
    pub(crate) source_in_sec: f64,
    /// Exclusive source trim end in seconds.
    #[get(pub(crate), type(copy))]
    pub(crate) source_out_sec: f64,
    /// Output timeline delay offset in milliseconds.
    #[get(pub(crate), type(copy))]
    pub(crate) delay_ms: u64,
    /// Playback speed factor (`0.1..=16.0`).
    #[get(pub(crate), type(copy))]
    pub(crate) speed: f64,
    /// Linear amplitude gain multiplier.
    #[get(pub(crate), type(copy))]
    pub(crate) gain: f32,
    /// Stereo pan position in `-1.0..=1.0` (`0.0` = center).
    #[get(pub(crate), type(copy))]
    pub(crate) pan: f32,
    /// Whether this audio segment plays in reverse.
    #[get(pub(crate), type(copy))]
    pub(crate) reversed: bool,
    /// Fade-in duration in seconds.
    #[get(pub(crate), type(copy))]
    pub(crate) fade_in_sec: f64,
    /// Fade-out duration in seconds.
    #[get(pub(crate), type(copy))]
    pub(crate) fade_out_sec: f64,
}
