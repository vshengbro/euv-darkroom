use super::*;

/// Pure-Rust real-time audio mastering DSP filters applied in place onto interleaved PCM.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub enum AudioFilter {
    /// Split-band dynamic sibilance de-esser attenuating harsh vocal energy above `freq_hz`.
    DeEsser {
        /// Sibilance high-pass detection frequency in Hertz (`2000.0..=12000.0`).
        freq_hz: f32,
        /// Sibilance detector threshold in dBFS (`-60.0..=0.0`).
        threshold_db: f32,
        /// Attenuation compression ratio above threshold (`1.0..=20.0`).
        ratio: f32,
        /// Maximum sibilance gain reduction in decibels (`0.0..=24.0`).
        max_reduction_db: f32,
    },
    /// Mono-compatible Mid/Side stereo image widener with optional mono-bass crossover.
    StereoWidener {
        /// Side-channel gain multiplier (`0.0` = pure mono, `1.0` = unity, `2.0` = wide).
        width: f32,
        /// Low-frequency mono-bass crossover in Hertz (`0.0..=500.0`) keeping sub-bass mono-safe.
        mono_bass_hz: f32,
    },
}
