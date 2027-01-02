use super::*;

/// Stateless media probing, LUT pixel conversion, frame decoding and timeline export service.
pub struct VideoIo;

/// Probed technical metadata of a source video or audio file.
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
    /// Output video codec, audio-only codec or image sequence format.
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
    /// Output bit depth and HDR transfer signaling mode.
    #[get(type(copy))]
    #[serde(default)]
    pub(crate) bit_depth: ExportBitDepth,
    /// Hardware encoder preference with automatic software fallback.
    #[get(type(copy))]
    #[serde(default)]
    pub(crate) hw_accel: HwAccel,
    /// Optional explicit video bitrate target in kbps overriding CRF.
    #[get(skip)]
    #[serde(default)]
    pub(crate) video_bitrate_kbps: Option<u32>,
    /// Encoder speed vs compression preset.
    #[get(type(copy))]
    #[serde(default)]
    pub(crate) preset: EncodePreset,
}

/// Live export progress payload passed to [`VideoIo::export_to_file_with_progress`] callbacks.
#[derive(Clone, Copy, Data, Debug, Default, PartialEq)]
pub struct VideoExportProgress {
    /// Number of frames rendered and piped so far.
    #[get(type(copy))]
    pub(crate) frames_done: usize,
    /// Total expected frame count for the export window.
    #[get(type(copy))]
    pub(crate) total_frames: usize,
    /// Normalized completion ratio in `0.0..=1.0`.
    #[get(type(copy))]
    pub(crate) progress: f32,
    /// Elapsed wall-clock seconds since export began.
    #[get(type(copy))]
    pub(crate) elapsed_sec: f64,
}

/// Persistent FFmpeg rawvideo stdout pipe decoder enabling 50x-100x faster sequential frame streaming.
#[derive(Data, Debug)]
pub struct StreamingDecoder {
    /// Source video container path.
    pub(crate) path: String,
    /// Decoded frame width in pixels.
    #[get(type(copy))]
    pub(crate) width: u32,
    /// Decoded frame height in pixels.
    #[get(type(copy))]
    pub(crate) height: u32,
    /// Stream frame rate in frames per second.
    #[get(type(copy))]
    pub(crate) fps: f64,
    /// Source timestamp where the current stream pipe started.
    #[get(type(copy))]
    pub(crate) start_sec: f64,
    /// Discrete index of the next frame to be read from the active pipe.
    #[get(type(copy))]
    pub(crate) next_frame_idx: i64,
    /// Whether the active pipe reached end-of-stream.
    #[get(type(copy))]
    pub(crate) eof: bool,
    /// Cumulative number of FFmpeg child spawns performed by this decoder instance.
    #[get(type(copy))]
    pub(crate) spawn_count: u64,
    /// Number of spawns already credited to an owning [`StreamingDecoderPool`].
    #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
    #[cfg(not(target_env = "ohos"))]
    #[get(pub(crate), type(copy))]
    #[get_mut(pub(crate))]
    #[set(pub(crate))]
    pub(crate) accounted_spawns: u64,
    /// Active pool lease token releasing concurrency permits on return or drop.
    #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
    #[cfg(not(target_env = "ohos"))]
    #[get(skip)]
    #[get_mut(pub(crate))]
    #[set(pub(crate))]
    pub(crate) pool_lease: Option<DecoderLeaseToken>,
    /// Reusable raw RGBA byte buffer sized to `width * height * 4`.
    #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
    #[cfg(not(target_env = "ohos"))]
    #[get(pub(crate))]
    #[get_mut(pub(crate))]
    #[set(pub(crate))]
    pub(crate) raw_buf: Vec<u8>,
    /// Most recently decoded frame indexed by discrete frame index for instant repeat reads.
    #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
    #[cfg(not(target_env = "ohos"))]
    #[get(skip)]
    #[get_mut(pub(crate))]
    #[set(pub(crate))]
    pub(crate) last_frame: Option<(i64, Arc<Rgba32FImage>)>,
    /// Active desktop FFmpeg child process handle.
    #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
    #[cfg(not(target_env = "ohos"))]
    #[get(skip)]
    #[get_mut(pub(crate))]
    #[set(pub(crate))]
    pub(crate) child: Option<Child>,
    /// Direct stdout pipe handle attached to `child`.
    #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
    #[cfg(not(target_env = "ohos"))]
    #[get(skip)]
    #[get_mut(pub(crate))]
    #[set(pub(crate))]
    pub(crate) stdout: Option<ChildStdout>,
}

/// One idle [`StreamingDecoder`] waiting in [`StreamingDecoderPool`] for lock-free reuse.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[derive(Debug)]
pub(crate) struct IdleDecoderEntry {
    /// Warm persistent streaming decoder ready for checkout.
    pub(crate) decoder: StreamingDecoder,
    /// Monotonic idle insertion sequence number for strict LRU eviction.
    pub(crate) idle_seq: u64,
    /// Wall-clock timestamp when this decoder became idle.
    pub(crate) returned_at: Instant,
}

/// Synchronized idle-bucket state guarded by [`DecoderPoolInner::state`].
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[derive(Debug, Default)]
pub(crate) struct DecoderPoolState {
    /// Idle warm decoders grouped by `(canonical_path, width, height)`.
    pub(crate) idle: HashMap<(String, u32, u32), Vec<IdleDecoderEntry>>,
    /// Cached probed native `(width, height)` keyed by canonical path so `(0, 0)` requests reuse exact keys.
    pub(crate) native_dims: HashMap<String, (u32, u32)>,
    /// Active lease count per thread to guarantee re-entrant same-thread leases never deadlock.
    pub(crate) owner_counts: HashMap<ThreadId, usize>,
    /// Monotonic sequence number assigned whenever a decoder returns to idle.
    pub(crate) next_idle_seq: u64,
    /// Epoch bumped on [`StreamingDecoderPool::close_all`] to retire in-flight pre-close decoders on return.
    pub(crate) generation: u64,
}

/// Lease permit attached to a checked-out [`StreamingDecoder`] ensuring automatic release even on early drop.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[derive(Debug)]
pub(crate) struct DecoderLeaseToken {
    /// Shared pool core owning this lease permit.
    pub(crate) inner: Arc<DecoderPoolInner>,
    /// Thread that originally acquired this lease permit.
    pub(crate) owner: ThreadId,
    /// Pool generation active at lease acquisition time.
    pub(crate) generation: u64,
}

/// Shared atomic and synchronized core backing [`StreamingDecoderPool`].
#[derive(Debug)]
pub(crate) struct DecoderPoolInner {
    /// Configured maximum concurrent/idle pooled decoders (`>= 1`).
    pub(crate) max_decoders: usize,
    /// Cumulative FFmpeg child spawns executed through this pool.
    pub(crate) spawns: AtomicU64,
    /// Cumulative warm decoder reuses served without spawning a new FFmpeg child.
    pub(crate) reuses: AtomicU64,
    /// Cumulative idle decoder evictions executed to honor bounds or age limits.
    pub(crate) evictions: AtomicU64,
    /// Number of decoders currently leased out to active callers.
    pub(crate) active_leases: AtomicUsize,
    /// High-water mark of simultaneously checked-out decoders observed on this pool.
    pub(crate) peak_active_leases: AtomicUsize,
    /// Number of warm decoders currently parked in the idle pool.
    pub(crate) idle_count: AtomicUsize,
    /// Synchronized idle map and re-entrant owner tracking on desktop targets.
    #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
    #[cfg(not(target_env = "ohos"))]
    pub(crate) state: Mutex<DecoderPoolState>,
    /// Condition variable waking blocked callers as soon as a warm decoder returns.
    #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
    #[cfg(not(target_env = "ohos"))]
    pub(crate) available: Condvar,
}

/// Thread-safe bounded reusable pool of persistent FFmpeg [`StreamingDecoder`] pipes keyed by `(canonical_path, width, height)`.
#[derive(Debug)]
pub struct StreamingDecoderPool {
    /// Shared internally synchronized decoder pool state.
    pub(crate) inner: Arc<DecoderPoolInner>,
}

/// One resolved audio segment queued for FFmpeg multi-track audio mixing during export.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[derive(Clone, Debug, Getter)]
pub(crate) struct AudioMixItem {
    /// Local path to source audio or video container.
    #[get(pub(crate))]
    pub(crate) path: String,
    /// Owning [`AudioTrack`] ID when sourced from an audio track (used for sidechain routing).
    #[get(skip)]
    pub(crate) track_id: Option<u64>,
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
    /// Clip-level audio DSP effects rack.
    #[get(pub(crate), type(copy))]
    pub(crate) clip_effects: AudioEffects,
    /// Track-level audio DSP effects rack including sidechain ducking.
    #[get(pub(crate), type(copy))]
    pub(crate) track_effects: AudioEffects,
    /// Optional animated volume keyframe track evaluated along the clip overlap.
    #[get(skip)]
    pub(crate) volume_track: Option<KeyframeTrack>,
    /// Track-level fader gain multiplier applied on top of animated clip volume.
    #[get(pub(crate), type(copy))]
    pub(crate) track_gain: f32,
    /// Overlap start timestamp on the timeline in seconds.
    #[get(pub(crate), type(copy))]
    pub(crate) overlap_start_sec: f64,
}
