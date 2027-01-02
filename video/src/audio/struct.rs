use super::*;

/// Stateless audio metering and multi-resolution waveform extraction service.
pub struct AudioIo;

/// One parametric peaking EQ band for FFmpeg `equalizer` processing.
#[derive(Clone, Copy, Data, Debug, Deserialize, PartialEq, Serialize)]
pub struct EqBand {
    /// Center frequency in Hertz (`20.0..=20000.0`).
    #[get(type(copy))]
    pub(crate) freq_hz: f32,
    /// Boost or cut gain in decibels (`-24.0..=24.0`).
    #[get(type(copy))]
    pub(crate) gain_db: f32,
    /// Resonance quality factor `Q` (`0.1..=12.0`).
    #[get(type(copy))]
    pub(crate) q: f32,
}

/// Dynamic range compressor configuration mapped to FFmpeg `acompressor`.
#[derive(Clone, Copy, Data, Debug, Deserialize, PartialEq, Serialize)]
pub struct CompressorSettings {
    /// Whether the compressor stage is active.
    #[get(type(copy))]
    pub(crate) enabled: bool,
    /// Detection threshold in dBFS (`-60.0..=0.0`).
    #[get(type(copy))]
    pub(crate) threshold_db: f32,
    /// Compression ratio (`1.0..=20.0`).
    #[get(type(copy))]
    pub(crate) ratio: f32,
    /// Attack time in milliseconds (`0.01..=2000.0`).
    #[get(type(copy))]
    pub(crate) attack_ms: f32,
    /// Release time in milliseconds (`0.01..=9000.0`).
    #[get(type(copy))]
    pub(crate) release_ms: f32,
    /// Post-compression makeup gain in dB (`0.0..=36.0`).
    #[get(type(copy))]
    pub(crate) makeup_db: f32,
}

/// Brickwall lookahead limiter configuration mapped to FFmpeg `alimiter`.
#[derive(Clone, Copy, Data, Debug, Deserialize, PartialEq, Serialize)]
pub struct LimiterSettings {
    /// Whether the limiter stage is active.
    #[get(type(copy))]
    pub(crate) enabled: bool,
    /// Output ceiling limit in dBFS (`-24.0..=0.0`).
    #[get(type(copy))]
    pub(crate) limit_db: f32,
    /// Lookahead attack time in milliseconds (`0.1..=80.0`).
    #[get(type(copy))]
    pub(crate) attack_ms: f32,
    /// Release time in milliseconds (`1.0..=8000.0`).
    #[get(type(copy))]
    pub(crate) release_ms: f32,
}

/// Downward noise gate configuration mapped to FFmpeg `agate`.
#[derive(Clone, Copy, Data, Debug, Deserialize, PartialEq, Serialize)]
pub struct NoiseGateSettings {
    /// Whether the noise gate stage is active.
    #[get(type(copy))]
    pub(crate) enabled: bool,
    /// Open threshold in dBFS (`-80.0..=0.0`).
    #[get(type(copy))]
    pub(crate) threshold_db: f32,
    /// Attenuation ratio below threshold (`1.0..=20.0`).
    #[get(type(copy))]
    pub(crate) ratio: f32,
    /// Gate attack time in milliseconds (`0.01..=2000.0`).
    #[get(type(copy))]
    pub(crate) attack_ms: f32,
    /// Gate release time in milliseconds (`0.01..=9000.0`).
    #[get(type(copy))]
    pub(crate) release_ms: f32,
}

/// Sidechain ducking configuration attenuating a track whenever a key audio track is active.
#[derive(Clone, Copy, Data, Debug, Deserialize, PartialEq, Serialize)]
pub struct SidechainDucking {
    /// Whether sidechain ducking is active.
    #[get(type(copy))]
    pub(crate) enabled: bool,
    /// Identifier of the key [`AudioTrack`] driving ducking attenuation.
    #[get(type(copy))]
    pub(crate) key_track_id: u64,
    /// Sidechain detector threshold in dBFS (`-60.0..=0.0`).
    #[get(type(copy))]
    pub(crate) threshold_db: f32,
    /// Ducking compression ratio (`1.0..=20.0`).
    #[get(type(copy))]
    pub(crate) ratio: f32,
    /// Ducking attack time in milliseconds (`0.01..=2000.0`).
    #[get(type(copy))]
    pub(crate) attack_ms: f32,
    /// Ducking release time in milliseconds (`0.01..=9000.0`).
    #[get(type(copy))]
    pub(crate) release_ms: f32,
}

/// Complete non-destructive audio DSP effect rack attached to an [`AudioTrack`] or [`AudioClip`].
#[derive(Clone, Copy, Data, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct AudioEffects {
    /// Low-frequency parametric EQ band (default 100 Hz).
    #[get(type(copy))]
    pub(crate) eq_low: EqBand,
    /// Mid-frequency parametric EQ band (default 1000 Hz).
    #[get(type(copy))]
    pub(crate) eq_mid: EqBand,
    /// High-frequency parametric EQ band (default 8000 Hz).
    #[get(type(copy))]
    pub(crate) eq_high: EqBand,
    /// Dynamic range compressor stage.
    #[get(type(copy))]
    pub(crate) compressor: CompressorSettings,
    /// Lookahead brickwall limiter stage.
    #[get(type(copy))]
    pub(crate) limiter: LimiterSettings,
    /// Downward noise gate stage.
    #[get(type(copy))]
    pub(crate) noise_gate: NoiseGateSettings,
    /// Track-level sidechain ducking processor.
    #[get(type(copy))]
    pub(crate) sidechain: SidechainDucking,
}

/// EBU R128 / ITU-R BS.1770-4 loudness, RMS and 4x oversampled True-Peak report.
#[derive(Clone, Copy, Data, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct LoudnessReport {
    /// Integrated gated program loudness in LUFS.
    #[get(type(copy))]
    pub(crate) integrated_lufs: f64,
    /// Maximum 3-second short-term loudness in LUFS.
    #[get(type(copy))]
    pub(crate) short_term_max_lufs: f64,
    /// Maximum 400 ms momentary loudness in LUFS.
    #[get(type(copy))]
    pub(crate) momentary_max_lufs: f64,
    /// EBU R128 loudness range (LRA) in LU.
    #[get(type(copy))]
    pub(crate) loudness_range_lu: f64,
    /// Overall unweighted RMS level in dBFS.
    #[get(type(copy))]
    pub(crate) rms_dbfs: f64,
    /// Maximum raw sample peak in dBFS.
    #[get(type(copy))]
    pub(crate) sample_peak_dbfs: f64,
    /// Maximum 4x oversampled True-Peak level in dBTP.
    #[get(type(copy))]
    pub(crate) true_peak_dbtp: f64,
}

/// Multi-resolution audio waveform peak envelope for timeline scrubbing and zoom rendering.
#[derive(Clone, Data, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct WaveformPeaks {
    /// Source PCM sample rate in Hertz.
    #[get(type(copy))]
    pub(crate) sample_rate: u32,
    /// Number of interleaved source channels analyzed.
    #[get(type(copy))]
    pub(crate) channels: usize,
    /// Total analyzed duration in seconds.
    #[get(type(copy))]
    pub(crate) duration_sec: f64,
    /// Number of audio frames represented per peak bucket.
    #[get(type(copy))]
    pub(crate) samples_per_bucket: usize,
    /// Minimum signed sample value per bucket in `-1..=1`.
    pub(crate) min_peaks: Vec<f32>,
    /// Maximum signed sample value per bucket in `-1..=1`.
    pub(crate) max_peaks: Vec<f32>,
    /// Root-mean-square energy per bucket in `0..=1`.
    pub(crate) rms_peaks: Vec<f32>,
}

/// Broadcast lookahead True-Peak brickwall limiter enforcing an exact inter-sample ceiling without clipping.
#[derive(Clone, Copy, Data, Debug, Deserialize, PartialEq, Serialize)]
pub struct AudioLimiter {
    /// Maximum allowed 4x oversampled True-Peak output ceiling in dBTP (`-24.0..=0.0`, default `-1.0`).
    #[get(type(copy))]
    pub(crate) ceiling_dbtp: f32,
    /// Lookahead peak detection window in milliseconds (`0.5..=50.0`, default `5.0`).
    #[get(type(copy))]
    pub(crate) lookahead_ms: f32,
    /// Exponential gain recovery release time in milliseconds (`5.0..=2000.0`, default `60.0`).
    #[get(type(copy))]
    pub(crate) release_ms: f32,
}
