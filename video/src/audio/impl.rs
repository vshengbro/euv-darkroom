use super::*;

/// Default flat 1 kHz parametric EQ band.
impl Default for EqBand {
    /// Creates a flat 1 kHz peaking EQ band with unity gain.
    ///
    /// # Returns
    /// - `Self` - Neutral EQ band.
    fn default() -> Self {
        Self {
            freq_hz: 1000.0,
            gain_db: 0.0,
            q: 1.0,
        }
    }
}

/// Default disabled broadcast compressor.
impl Default for CompressorSettings {
    /// Creates disabled compressor settings with sensible vocal defaults.
    ///
    /// # Returns
    /// - `Self` - Default compressor settings.
    fn default() -> Self {
        Self {
            enabled: false,
            threshold_db: -18.0,
            ratio: 4.0,
            attack_ms: 10.0,
            release_ms: 120.0,
            makeup_db: 0.0,
        }
    }
}

/// Default disabled brickwall limiter.
impl Default for LimiterSettings {
    /// Creates disabled limiter settings targeting `-1.0 dBFS`.
    ///
    /// # Returns
    /// - `Self` - Default limiter settings.
    fn default() -> Self {
        Self {
            enabled: false,
            limit_db: -1.0,
            attack_ms: 5.0,
            release_ms: 50.0,
        }
    }
}

/// Default disabled downward noise gate.
impl Default for NoiseGateSettings {
    /// Creates disabled noise gate settings targeting `-45.0 dBFS`.
    ///
    /// # Returns
    /// - `Self` - Default noise gate settings.
    fn default() -> Self {
        Self {
            enabled: false,
            threshold_db: -45.0,
            ratio: 4.0,
            attack_ms: 10.0,
            release_ms: 150.0,
        }
    }
}

/// Default disabled sidechain ducker.
impl Default for SidechainDucking {
    /// Creates disabled sidechain ducking settings.
    ///
    /// # Returns
    /// - `Self` - Default sidechain ducking settings.
    fn default() -> Self {
        Self {
            enabled: false,
            key_track_id: 0,
            threshold_db: -24.0,
            ratio: 6.0,
            attack_ms: 10.0,
            release_ms: 200.0,
        }
    }
}

/// Inherent implementation of [`AudioEffects`].
impl AudioEffects {
    /// Creates an audio effect rack with standard 3-band EQ center frequencies (`100 Hz`, `1 kHz`, `8 kHz`).
    ///
    /// # Returns
    /// - `Self` - Neutral 3-band effect rack.
    pub fn standard_3band() -> Self {
        Self {
            eq_low: EqBand {
                freq_hz: 100.0,
                gain_db: 0.0,
                q: 0.8,
            },
            eq_mid: EqBand {
                freq_hz: 1000.0,
                gain_db: 0.0,
                q: 1.0,
            },
            eq_high: EqBand {
                freq_hz: 8000.0,
                gain_db: 0.0,
                q: 0.8,
            },
            compressor: CompressorSettings::default(),
            limiter: LimiterSettings::default(),
            noise_gate: NoiseGateSettings::default(),
            sidechain: SidechainDucking::default(),
        }
    }

    /// Reports whether every EQ band and dynamics processor is bypassed or flat.
    ///
    /// # Returns
    /// - `bool` - True when no audio DSP filters need to be applied.
    pub fn is_neutral(&self) -> bool {
        let eq_flat: bool = self.get_eq_low().get_gain_db().abs() <= 1.0e-2
            && self.get_eq_mid().get_gain_db().abs() <= 1.0e-2
            && self.get_eq_high().get_gain_db().abs() <= 1.0e-2;
        let dyn_off: bool = !self.get_compressor().get_enabled()
            && !self.get_limiter().get_enabled()
            && !self.get_noise_gate().get_enabled()
            && !self.get_sidechain().get_enabled();
        eq_flat && dyn_off
    }

    /// Builds ordered FFmpeg per-stream audio filter clauses for EQ, gate, compressor and limiter.
    ///
    /// # Returns
    /// - `Vec<String>` - FFmpeg audio filter expressions excluding multi-input sidechain compression.
    pub fn to_ffmpeg_filters(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        let gate: NoiseGateSettings = self.get_noise_gate();
        if gate.get_enabled() {
            let thr: f64 = db_to_linear(f64::from(gate.get_threshold_db().clamp(-80.0, 0.0)))
                .clamp(1.0e-4, 1.0);
            let ratio: f32 = gate.get_ratio().clamp(1.0, 9000.0);
            let atk: f32 = gate.get_attack_ms().clamp(0.01, 2000.0);
            let rel: f32 = gate.get_release_ms().clamp(0.01, 9000.0);
            out.push(format!(
                "agate=threshold={thr:.6}:ratio={ratio:.3}:attack={atk:.2}:release={rel:.2}"
            ));
        }
        let bands: [(EqBand, f32); 3] = [
            (self.get_eq_low(), 100.0),
            (self.get_eq_mid(), 1000.0),
            (self.get_eq_high(), 8000.0),
        ];
        for (band, fallback_freq) in bands {
            let gain: f32 = band.get_gain_db().clamp(-24.0, 24.0);
            if gain.abs() > 1.0e-2 {
                let freq: f32 = if band.get_freq_hz() > 10.0 {
                    band.get_freq_hz().clamp(20.0, 20_000.0)
                } else {
                    fallback_freq
                };
                let q: f32 = band.get_q().clamp(0.1, 12.0);
                out.push(format!("equalizer=f={freq:.2}:t=q:w={q:.3}:g={gain:.3}"));
            }
        }
        let comp: CompressorSettings = self.get_compressor();
        if comp.get_enabled() {
            let thr: f64 = db_to_linear(f64::from(comp.get_threshold_db().clamp(-60.0, 0.0)))
                .clamp(0.001, 1.0);
            let ratio: f32 = comp.get_ratio().clamp(1.0, 20.0);
            let atk: f32 = comp.get_attack_ms().clamp(0.01, 2000.0);
            let rel: f32 = comp.get_release_ms().clamp(0.01, 9000.0);
            let makeup: f64 =
                db_to_linear(f64::from(comp.get_makeup_db().clamp(0.0, 36.0))).clamp(1.0, 64.0);
            out.push(format!(
                "acompressor=threshold={thr:.6}:ratio={ratio:.3}:attack={atk:.2}:release={rel:.2}:makeup={makeup:.4}"
            ));
        }
        let lim: LimiterSettings = self.get_limiter();
        if lim.get_enabled() {
            let limit: f64 =
                db_to_linear(f64::from(lim.get_limit_db().clamp(-24.0, 0.0))).clamp(0.0625, 1.0);
            let atk: f32 = lim.get_attack_ms().clamp(0.1, 80.0);
            let rel: f32 = lim.get_release_ms().clamp(1.0, 8000.0);
            out.push(format!(
                "alimiter=limit={limit:.6}:attack={atk:.2}:release={rel:.2}"
            ));
        }
        out
    }
}

/// Inherent implementation of [`WaveformPeaks`].
impl WaveformPeaks {
    /// Downsamples this peak envelope by integer `factor`, preserving exact min/max and RMS envelopes.
    ///
    /// # Arguments
    /// - `usize` - Reduction factor (`>= 1`).
    ///
    /// # Returns
    /// - `Self` - Coarser resolution waveform peak pyramid level.
    pub fn downsample(&self, factor: usize) -> Self {
        let step: usize = factor.max(1);
        if step == 1 || self.get_max_peaks().is_empty() {
            return self.clone();
        }
        let len: usize = self.get_max_peaks().len();
        let out_len: usize = len.div_ceil(step);
        let mut mins: Vec<f32> = Vec::with_capacity(out_len);
        let mut maxs: Vec<f32> = Vec::with_capacity(out_len);
        let mut rmss: Vec<f32> = Vec::with_capacity(out_len);
        let src_min: &[f32] = self.get_min_peaks();
        let src_max: &[f32] = self.get_max_peaks();
        let src_rms: &[f32] = self.get_rms_peaks();
        for start in (0..len).step_by(step) {
            let end: usize = (start + step).min(len);
            let mut mn: f32 = f32::INFINITY;
            let mut mx: f32 = f32::NEG_INFINITY;
            let mut sum_sq: f64 = 0.0;
            for i in start..end {
                mn = mn.min(src_min[i]);
                mx = mx.max(src_max[i]);
                let r: f64 = f64::from(src_rms[i]);
                sum_sq += r * r;
            }
            let count: f64 = (end - start).max(1) as f64;
            mins.push(if mn.is_finite() { mn } else { 0.0 });
            maxs.push(if mx.is_finite() { mx } else { 0.0 });
            rmss.push((sum_sq / count).sqrt() as f32);
        }
        Self {
            sample_rate: self.get_sample_rate(),
            channels: self.get_channels(),
            duration_sec: self.get_duration_sec(),
            samples_per_bucket: self.get_samples_per_bucket().saturating_mul(step),
            min_peaks: mins,
            max_peaks: maxs,
            rms_peaks: rmss,
        }
    }
}

/// Inherent implementation of [`AudioIo`].
impl AudioIo {
    /// Measures EBU R128 / ITU-R BS.1770-4 loudness, RMS and 4x True-Peak from interleaved float32 PCM.
    ///
    /// # Arguments
    /// - `&[f32]` - Interleaved linear PCM samples in `-1..=1`.
    /// - `usize` - Number of audio channels (`>= 1`).
    /// - `u32` - Sample rate in Hertz (`>= 8000`).
    ///
    /// # Returns
    /// - `Result<LoudnessReport, String>` - Computed broadcast loudness report or validation error.
    pub fn measure_loudness_pcm(
        samples: &[f32],
        channels: usize,
        sample_rate: u32,
    ) -> Result<LoudnessReport, String> {
        measure_loudness_pcm_impl(samples, channels, sample_rate)
    }

    /// Decodes a local audio/video file and computes its EBU R128 loudness, RMS and 4x True-Peak report.
    ///
    /// # Arguments
    /// - `&str` - Local audio or media container path.
    ///
    /// # Returns
    /// - `Result<LoudnessReport, String>` - Computed broadcast loudness report or decode error.
    pub fn measure_loudness(path: &str) -> Result<LoudnessReport, String> {
        let (samples, channels, sample_rate): (Vec<f32>, usize, u32) = decode_audio_pcm_impl(path)?;
        measure_loudness_pcm_impl(&samples, channels, sample_rate)
    }

    /// Extracts min/max/RMS waveform peak buckets from interleaved float32 PCM samples.
    ///
    /// # Arguments
    /// - `&[f32]` - Interleaved linear PCM samples.
    /// - `usize` - Channel count (`>= 1`).
    /// - `u32` - Sample rate in Hertz.
    /// - `usize` - Target number of waveform buckets (`>= 1`).
    ///
    /// # Returns
    /// - `Result<WaveformPeaks, String>` - Extracted waveform peak envelope.
    pub fn extract_waveform_peaks_pcm(
        samples: &[f32],
        channels: usize,
        sample_rate: u32,
        bucket_count: usize,
    ) -> Result<WaveformPeaks, String> {
        extract_waveform_peaks_pcm_impl(samples, channels, sample_rate, bucket_count)
    }

    /// Decodes a local audio/video file and extracts waveform min/max/RMS peaks at `bucket_count` resolution.
    ///
    /// # Arguments
    /// - `&str` - Local audio or media container path.
    /// - `usize` - Target number of waveform buckets (`>= 1`).
    ///
    /// # Returns
    /// - `Result<WaveformPeaks, String>` - Extracted waveform peak envelope.
    pub fn extract_waveform_peaks(
        path: &str,
        bucket_count: usize,
    ) -> Result<WaveformPeaks, String> {
        let (samples, channels, sample_rate): (Vec<f32>, usize, u32) = decode_audio_pcm_impl(path)?;
        extract_waveform_peaks_pcm_impl(&samples, channels, sample_rate, bucket_count)
    }

    /// Decodes a local media file once and extracts a multi-resolution waveform peak pyramid.
    ///
    /// # Arguments
    /// - `&str` - Local audio or media container path.
    /// - `&[usize]` - Requested bucket counts for each pyramid level.
    ///
    /// # Returns
    /// - `Result<Vec<WaveformPeaks>, String>` - Waveform envelopes matching each requested level.
    pub fn extract_waveform_pyramid(
        path: &str,
        bucket_counts: &[usize],
    ) -> Result<Vec<WaveformPeaks>, String> {
        if bucket_counts.is_empty() {
            return Err(ERR_AUDIO_INPUT.to_string());
        }
        let (samples, channels, sample_rate): (Vec<f32>, usize, u32) = decode_audio_pcm_impl(path)?;
        let mut levels: Vec<WaveformPeaks> = Vec::with_capacity(bucket_counts.len());
        for &count in bucket_counts {
            levels.push(extract_waveform_peaks_pcm_impl(
                &samples,
                channels,
                sample_rate,
                count,
            )?);
        }
        Ok(levels)
    }

    /// Detects contiguous silence intervals `(start_sec, end_sec)` below `threshold_db` lasting at least `min_duration_sec`.
    ///
    /// # Arguments
    /// - `&[f32]` - Interleaved linear PCM samples in `-1..=1`.
    /// - `u32` - Sample rate in Hertz (`>= 1`).
    /// - `u16` - Channel count (`>= 1`).
    /// - `f32` - RMS silence threshold in dBFS (e.g. `-40.0`).
    /// - `f64` - Minimum silence region length in seconds.
    ///
    /// # Returns
    /// - `Vec<(f64, f64)>` - Ordered `(start_sec, end_sec)` silence spans suitable for jump-cut editing.
    pub fn detect_silence_regions(
        samples: &[f32],
        sample_rate: u32,
        channels: u16,
        threshold_db: f32,
        min_duration_sec: f64,
    ) -> Vec<(f64, f64)> {
        detect_silence_regions_impl(
            samples,
            sample_rate,
            channels,
            threshold_db,
            min_duration_sec,
        )
    }
}
