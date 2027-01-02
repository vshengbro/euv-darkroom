use super::*;

/// Converts a decibel value to linear amplitude gain.
///
/// # Arguments
/// - `f64` - Level in decibels.
///
/// # Returns
/// - `f64` - Linear amplitude ratio.
pub(crate) fn db_to_linear(db: f64) -> f64 {
    10.0_f64.powf(db / 20.0)
}

/// Converts a linear amplitude ratio to decibels clamped at [`SILENCE_FLOOR_DB`].
///
/// # Arguments
/// - `f64` - Non-negative linear amplitude.
///
/// # Returns
/// - `f64` - Level in dBFS.
fn linear_to_db(amp: f64) -> f64 {
    if !amp.is_finite() || amp <= 1.0e-12 {
        SILENCE_FLOOR_DB
    } else {
        (20.0 * amp.log10()).max(SILENCE_FLOOR_DB)
    }
}

/// Computes ITU-R BS.1770-4 Stage-1 high-shelf biquad coefficients `[b0, b1, b2, a1, a2]` for `sample_rate`.
///
/// # Arguments
/// - `f64` - Audio sample rate in Hertz.
///
/// # Returns
/// - `[f64; 5]` - Normalized biquad coefficients `[b0, b1, b2, a1, a2]`.
fn k_weight_shelf_coeffs(sample_rate: f64) -> [f64; 5] {
    if (sample_rate - 48_000.0).abs() < 1.0 {
        return [
            1.535_124_859_586_97,
            -2.691_696_189_406_38,
            1.198_392_810_852_85,
            -1.690_659_293_182_41,
            0.732_480_774_215_85,
        ];
    }
    let vh: f64 = 10.0_f64.powf(BS1770_SHELF_GAIN_DB / 20.0);
    let vb: f64 = vh.powf(0.499_666_774_154_541_6);
    let k: f64 = (PI * BS1770_SHELF_F0 / sample_rate).tan();
    let k2: f64 = k * k;
    let a0: f64 = 1.0 + k / BS1770_SHELF_Q + k2;
    let b0: f64 = (vh + vb * k / BS1770_SHELF_Q + k2) / a0;
    let b1: f64 = 2.0 * (k2 - vh) / a0;
    let b2: f64 = (vh - vb * k / BS1770_SHELF_Q + k2) / a0;
    let a1: f64 = 2.0 * (k2 - 1.0) / a0;
    let a2: f64 = (1.0 - k / BS1770_SHELF_Q + k2) / a0;
    [b0, b1, b2, a1, a2]
}

/// Computes ITU-R BS.1770-4 Stage-2 RLB high-pass biquad coefficients `[b0, b1, b2, a1, a2]` for `sample_rate`.
///
/// # Arguments
/// - `f64` - Audio sample rate in Hertz.
///
/// # Returns
/// - `[f64; 5]` - Normalized biquad coefficients `[b0, b1, b2, a1, a2]`.
fn k_weight_highpass_coeffs(sample_rate: f64) -> [f64; 5] {
    if (sample_rate - 48_000.0).abs() < 1.0 {
        return [1.0, -2.0, 1.0, -1.990_047_454_833_98, 0.990_072_250_366_21];
    }
    let k: f64 = (PI * BS1770_HP_F0 / sample_rate).tan();
    let k2: f64 = k * k;
    let a0: f64 = 1.0 + k / BS1770_HP_Q + k2;
    let a1: f64 = 2.0 * (k2 - 1.0) / a0;
    let a2: f64 = (1.0 - k / BS1770_HP_Q + k2) / a0;
    [1.0, -2.0, 1.0, a1, a2]
}

/// Applies one Direct Form II Transposed biquad filter in place to a single audio channel.
///
/// # Arguments
/// - `&mut [f64]` - Mono channel sample buffer modified in place.
/// - `[f64; 5]` - Normalized coefficients `[b0, b1, b2, a1, a2]`.
fn apply_biquad(channel: &mut [f64], coeffs: [f64; 5]) {
    let [b0, b1, b2, a1, a2]: [f64; 5] = coeffs;
    let mut z1: f64 = 0.0;
    let mut z2: f64 = 0.0;
    for sample in channel.iter_mut() {
        let x: f64 = *sample;
        let y: f64 = b0 * x + z1;
        z1 = b1 * x - a1 * y + z2;
        z2 = b2 * x - a2 * y;
        *sample = y;
    }
}

/// Computes unity-DC-gain Blackman-windowed sinc FIR taps for one fractional 4x oversampling phase.
///
/// # Arguments
/// - `f64` - Fractional sample offset in `(0.0, 1.0)`.
///
/// # Returns
/// - `[f64; TRUE_PEAK_TAPS]` - Normalized FIR filter taps summing exactly to `1.0`.
fn true_peak_phase_taps(delta: f64) -> [f64; TRUE_PEAK_TAPS] {
    let mut taps: [f64; TRUE_PEAK_TAPS] = [0.0; TRUE_PEAK_TAPS];
    let center: f64 = 5.0 + delta;
    let half_w: f64 = (TRUE_PEAK_TAPS as f64) * 0.5;
    let mut sum: f64 = 0.0;
    for (k, slot) in taps.iter_mut().enumerate() {
        let x: f64 = k as f64 - center;
        let sinc: f64 = if x.abs() < 1.0e-12 {
            1.0
        } else {
            let px: f64 = PI * x;
            px.sin() / px
        };
        let u: f64 = ((x + half_w) / (2.0 * half_w)).clamp(0.0, 1.0);
        let win: f64 = 0.42 - 0.5 * (2.0 * PI * u).cos() + 0.08 * (4.0 * PI * u).cos();
        let w: f64 = sinc * win;
        *slot = w;
        sum += w;
    }
    if sum.abs() > 1.0e-12 {
        for slot in taps.iter_mut() {
            *slot /= sum;
        }
    }
    taps
}

/// Measures 4x oversampled inter-sample True-Peak amplitude across one channel via windowed-sinc polyphase FIR.
///
/// # Arguments
/// - `&[f32]` - Interleaved audio buffer.
/// - `usize` - Total channel count.
/// - `usize` - Channel index to scan.
///
/// # Returns
/// - `f64` - Maximum linear 4x oversampled true-peak magnitude.
fn channel_true_peak(samples: &[f32], channels: usize, ch: usize) -> f64 {
    let frames: usize = samples.len() / channels;
    let phases: [[f64; TRUE_PEAK_TAPS]; 3] = [
        true_peak_phase_taps(0.25),
        true_peak_phase_taps(0.50),
        true_peak_phase_taps(0.75),
    ];
    let mut ring: [f64; TRUE_PEAK_TAPS] = [0.0; TRUE_PEAK_TAPS];
    let mut max_peak: f64 = 0.0;
    for frame in 0..frames {
        let raw: f64 = f64::from(samples[frame * channels + ch]);
        max_peak = max_peak.max(raw.abs());
        for k in (1..TRUE_PEAK_TAPS).rev() {
            ring[k] = ring[k - 1];
        }
        ring[0] = raw;
        if frame + 1 >= TRUE_PEAK_TAPS {
            for phase in &phases {
                let mut acc: f64 = 0.0;
                for tap in 0..TRUE_PEAK_TAPS {
                    acc += ring[tap] * phase[tap];
                }
                max_peak = max_peak.max(acc.abs());
            }
        }
    }
    max_peak
}

/// Computes EBU R128 / ITU-R BS.1770-4 loudness, RMS, sample peak and True-Peak from interleaved PCM.
///
/// # Arguments
/// - `&[f32]` - Interleaved linear PCM samples.
/// - `usize` - Channel count (`>= 1`).
/// - `u32` - Sample rate in Hertz (`>= 8000`).
///
/// # Returns
/// - `Result<LoudnessReport, String>` - Complete broadcast loudness metrics.
pub(crate) fn measure_loudness_pcm_impl(
    samples: &[f32],
    channels: usize,
    sample_rate: u32,
) -> Result<LoudnessReport, String> {
    if channels == 0 || sample_rate < 8000 {
        return Err(ERR_AUDIO_INPUT.to_string());
    }
    if samples.len() < channels {
        return Err(ERR_AUDIO_INPUT.to_string());
    }
    let frames: usize = samples.len() / channels;
    let mut sum_sq_all: f64 = 0.0;
    let mut sample_peak: f64 = 0.0;
    for &s in &samples[..frames * channels] {
        let v: f64 = f64::from(s);
        sample_peak = sample_peak.max(v.abs());
        sum_sq_all += v * v;
    }
    let rms_dbfs: f64 = linear_to_db((sum_sq_all / (frames * channels) as f64).sqrt());
    let sample_peak_dbfs: f64 = linear_to_db(sample_peak);
    let mut true_peak_lin: f64 = sample_peak;
    for ch in 0..channels {
        true_peak_lin = true_peak_lin.max(channel_true_peak(samples, channels, ch));
    }
    let true_peak_dbtp: f64 = linear_to_db(true_peak_lin);
    let shelf: [f64; 5] = k_weight_shelf_coeffs(f64::from(sample_rate));
    let hp: [f64; 5] = k_weight_highpass_coeffs(f64::from(sample_rate));
    let mut k_weighted: Vec<Vec<f64>> = Vec::with_capacity(channels);
    for ch in 0..channels {
        let mut buf: Vec<f64> = Vec::with_capacity(frames);
        for f in 0..frames {
            buf.push(f64::from(samples[f * channels + ch]));
        }
        apply_biquad(&mut buf, shelf);
        apply_biquad(&mut buf, hp);
        k_weighted.push(buf);
    }
    let ch_weights: Vec<f64> = (0..channels)
        .map(|ch: usize| {
            if channels >= 5 && (ch == 3) {
                0.0
            } else if channels >= 5 && (ch == 4 || ch == 5) {
                1.41
            } else {
                1.0
            }
        })
        .collect();
    let mut frame_energy: Vec<f64> = vec![0.0; frames];
    for (ch_buf, &w_ch) in k_weighted.iter().zip(ch_weights.iter()) {
        for (slot, &v) in frame_energy.iter_mut().zip(ch_buf.iter()) {
            *slot += w_ch * v * v;
        }
    }
    let mut prefix_energy: Vec<f64> = Vec::with_capacity(frames + 1);
    prefix_energy.push(0.0);
    let mut running: f64 = 0.0;
    for e in frame_energy {
        running += e;
        prefix_energy.push(running);
    }
    let block_400: usize = ((f64::from(sample_rate) * 0.4).round() as usize).max(1);
    let hop_100: usize = ((f64::from(sample_rate) * 0.1).round() as usize).max(1);
    let block_3000: usize = ((f64::from(sample_rate) * 3.0).round() as usize).max(1);
    let mut momentary_energies: Vec<f64> = Vec::new();
    let mut momentary_max: f64 = SILENCE_FLOOR_DB;
    if frames >= block_400 {
        let mut pos: usize = 0;
        while pos + block_400 <= frames {
            let mean_e: f64 =
                (prefix_energy[pos + block_400] - prefix_energy[pos]) / block_400 as f64;
            let lufs: f64 = if mean_e > 1.0e-18 {
                BS1770_LUFS_OFFSET + 10.0 * mean_e.log10()
            } else {
                SILENCE_FLOOR_DB
            };
            momentary_max = momentary_max.max(lufs);
            momentary_energies.push(mean_e);
            pos += hop_100;
        }
    } else {
        let mean_e: f64 = prefix_energy[frames] / frames.max(1) as f64;
        let lufs: f64 = if mean_e > 1.0e-18 {
            BS1770_LUFS_OFFSET + 10.0 * mean_e.log10()
        } else {
            SILENCE_FLOOR_DB
        };
        momentary_max = lufs;
        momentary_energies.push(mean_e);
    }
    let abs_passed: Vec<f64> = momentary_energies
        .iter()
        .copied()
        .filter(|&e: &f64| {
            e > 1.0e-18 && (BS1770_LUFS_OFFSET + 10.0 * e.log10()) > BS1770_ABS_GATE_LUFS
        })
        .collect();
    let integrated_lufs: f64 = if abs_passed.is_empty() {
        SILENCE_FLOOR_DB
    } else {
        let mean_abs: f64 = abs_passed.iter().sum::<f64>() / abs_passed.len() as f64;
        let rel_thresh: f64 = BS1770_LUFS_OFFSET + 10.0 * mean_abs.log10() + BS1770_REL_GATE_LU;
        let rel_passed: Vec<f64> = abs_passed
            .iter()
            .copied()
            .filter(|&e: &f64| (BS1770_LUFS_OFFSET + 10.0 * e.log10()) > rel_thresh)
            .collect();
        if rel_passed.is_empty() {
            SILENCE_FLOOR_DB
        } else {
            let mean_rel: f64 = rel_passed.iter().sum::<f64>() / rel_passed.len() as f64;
            (BS1770_LUFS_OFFSET + 10.0 * mean_rel.log10()).max(SILENCE_FLOOR_DB)
        }
    };
    let mut short_term_vals: Vec<f64> = Vec::new();
    let mut short_term_max: f64 = SILENCE_FLOOR_DB;
    if frames >= block_3000 {
        let mut pos: usize = 0;
        while pos + block_3000 <= frames {
            let mean_e: f64 =
                (prefix_energy[pos + block_3000] - prefix_energy[pos]) / block_3000 as f64;
            if mean_e > 1.0e-18 {
                let lufs: f64 = BS1770_LUFS_OFFSET + 10.0 * mean_e.log10();
                short_term_max = short_term_max.max(lufs);
                if lufs > BS1770_ABS_GATE_LUFS {
                    short_term_vals.push(lufs);
                }
            }
            pos += hop_100;
        }
    } else {
        short_term_max = momentary_max;
        if integrated_lufs > BS1770_ABS_GATE_LUFS {
            short_term_vals.push(integrated_lufs);
        }
    }
    let loudness_range_lu: f64 = if short_term_vals.len() >= 2 {
        let rel_lra: f64 = integrated_lufs - 20.0;
        let mut gated: Vec<f64> = short_term_vals
            .into_iter()
            .filter(|&v: &f64| v >= rel_lra)
            .collect();
        if gated.len() >= 2 {
            gated.sort_by(|a: &f64, b: &f64| a.total_cmp(b));
            let lo_idx: usize = ((gated.len() - 1) as f64 * 0.10).round() as usize;
            let hi_idx: usize = ((gated.len() - 1) as f64 * 0.95).round() as usize;
            (gated[hi_idx] - gated[lo_idx]).max(0.0)
        } else {
            0.0
        }
    } else {
        0.0
    };
    Ok(LoudnessReport {
        integrated_lufs,
        short_term_max_lufs: short_term_max,
        momentary_max_lufs: momentary_max,
        loudness_range_lu,
        rms_dbfs,
        sample_peak_dbfs,
        true_peak_dbtp,
    })
}

/// Extracts min/max/RMS waveform peak buckets from interleaved float32 PCM samples.
///
/// # Arguments
/// - `&[f32]` - Interleaved linear PCM samples.
/// - `usize` - Channel count (`>= 1`).
/// - `u32` - Sample rate in Hertz (`>= 1`).
/// - `usize` - Target bucket count (`>= 1`).
///
/// # Returns
/// - `Result<WaveformPeaks, String>` - Computed peak envelope.
pub(crate) fn extract_waveform_peaks_pcm_impl(
    samples: &[f32],
    channels: usize,
    sample_rate: u32,
    bucket_count: usize,
) -> Result<WaveformPeaks, String> {
    if channels == 0 || sample_rate == 0 || bucket_count == 0 || samples.len() < channels {
        return Err(ERR_AUDIO_INPUT.to_string());
    }
    let total_frames: usize = samples.len() / channels;
    let buckets: usize = bucket_count.max(1);
    let mut min_peaks: Vec<f32> = Vec::with_capacity(buckets);
    let mut max_peaks: Vec<f32> = Vec::with_capacity(buckets);
    let mut rms_peaks: Vec<f32> = Vec::with_capacity(buckets);
    for b in 0..buckets {
        let f_start: usize = b * total_frames / buckets;
        let f_end: usize = ((b + 1) * total_frames / buckets)
            .max(f_start + 1)
            .min(total_frames);
        let mut mn: f32 = f32::INFINITY;
        let mut mx: f32 = f32::NEG_INFINITY;
        let mut sum_sq: f64 = 0.0;
        let mut count: usize = 0;
        for f in f_start..f_end {
            let mut mono: f32 = 0.0;
            for ch in 0..channels {
                let s: f32 = samples[f * channels + ch];
                mono += s;
            }
            mono /= channels as f32;
            mn = mn.min(mono);
            mx = mx.max(mono);
            sum_sq += f64::from(mono) * f64::from(mono);
            count += 1;
        }
        min_peaks.push(if mn.is_finite() { mn } else { 0.0 });
        max_peaks.push(if mx.is_finite() { mx } else { 0.0 });
        rms_peaks.push(if count > 0 {
            (sum_sq / count as f64).sqrt() as f32
        } else {
            0.0
        });
    }
    Ok(WaveformPeaks {
        sample_rate,
        channels,
        duration_sec: total_frames as f64 / f64::from(sample_rate),
        samples_per_bucket: total_frames.div_ceil(buckets).max(1),
        min_peaks,
        max_peaks,
        rms_peaks,
    })
}

/// Detects contiguous silence spans `(start_sec, end_sec)` where windowed RMS falls below `threshold_db`.
///
/// # Arguments
/// - `&[f32]` - Interleaved linear PCM samples.
/// - `u32` - Sample rate in Hertz.
/// - `u16` - Interleaved channel count.
/// - `f32` - Silence threshold in dBFS.
/// - `f64` - Minimum span duration in seconds.
///
/// # Returns
/// - `Vec<(f64, f64)>` - Chronological `(start_sec, end_sec)` silence regions.
pub(crate) fn detect_silence_regions_impl(
    samples: &[f32],
    sample_rate: u32,
    channels: u16,
    threshold_db: f32,
    min_duration_sec: f64,
) -> Vec<(f64, f64)> {
    let ch: usize = usize::from(channels);
    if sample_rate == 0 || ch == 0 || samples.len() < ch {
        return Vec::new();
    }
    let thresh_db: f64 = if threshold_db.is_finite() {
        f64::from(threshold_db.clamp(-140.0, 0.0))
    } else {
        f64::from(DEFAULT_SILENCE_THRESHOLD_DB)
    };
    let min_dur: f64 = if min_duration_sec.is_finite() && min_duration_sec >= 0.0 {
        min_duration_sec
    } else {
        DEFAULT_SILENCE_MIN_DUR_SEC
    };
    let total_frames: usize = samples.len() / ch;
    let win_frames: usize = (sample_rate / SILENCE_WINDOWS_PER_SEC).max(1) as usize;
    let sr_f: f64 = f64::from(sample_rate);
    let mut regions: Vec<(f64, f64)> = Vec::new();
    let mut run_start: Option<usize> = None;
    let mut f: usize = 0;
    while f < total_frames {
        let f_end: usize = (f + win_frames).min(total_frames);
        let mut sum_sq: f64 = 0.0;
        let mut count: usize = 0;
        for frame_idx in f..f_end {
            let base: usize = frame_idx * ch;
            for c in 0..ch {
                let raw: f32 = samples[base + c];
                let v: f64 = if raw.is_finite() { f64::from(raw) } else { 0.0 };
                sum_sq += v * v;
                count += 1;
            }
        }
        let rms: f64 = if count > 0 {
            (sum_sq / count as f64).sqrt()
        } else {
            0.0
        };
        let db: f64 = if rms > 1.0e-10 {
            20.0 * rms.log10()
        } else {
            SILENCE_FLOOR_DB
        };
        if db < thresh_db {
            if run_start.is_none() {
                run_start = Some(f);
            }
        } else if let Some(s_frame) = run_start.take() {
            let start_sec: f64 = s_frame as f64 / sr_f;
            let end_sec: f64 = f as f64 / sr_f;
            if end_sec - start_sec >= min_dur {
                regions.push((start_sec, end_sec));
            }
        }
        f = f_end;
    }
    if let Some(s_frame) = run_start {
        let start_sec: f64 = s_frame as f64 / sr_f;
        let end_sec: f64 = total_frames as f64 / sr_f;
        if end_sec - start_sec >= min_dur {
            regions.push((start_sec, end_sec));
        }
    }
    regions
}

/// Decodes an audio/media file to interleaved 48 kHz stereo float32 PCM via FFmpeg on desktop targets.
///
/// # Arguments
/// - `&str` - Local media path.
///
/// # Returns
/// - `Result<(Vec<f32>, usize, u32), String>` - `(samples, channels, sample_rate)`.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
pub(crate) fn decode_audio_pcm_impl(path: &str) -> Result<(Vec<f32>, usize, u32), String> {
    let out: Output = Command::new(resolve_ffmpeg_bin())
        .args([
            FFMPEG_ARG_NOSTDIN,
            FFMPEG_ARG_LOGLEVEL,
            FFMPEG_VAL_ERROR,
            FFMPEG_ARG_INPUT,
            path,
            FFMPEG_ARG_VN,
            FFMPEG_ARG_AR,
            FFMPEG_VAL_SR_48000,
            FFMPEG_ARG_AC,
            FFMPEG_VAL_AC_2,
            FFMPEG_ARG_FMT,
            FFMPEG_VAL_F32LE,
            FFMPEG_VAL_PIPE_OUT,
        ])
        .output()
        .map_err(|_| ERR_AUDIO_DECODE.to_string())?;
    if !out.status.success() || out.stdout.len() < 8 {
        return Err(ERR_AUDIO_DECODE.to_string());
    }
    let samples: Vec<f32> = out
        .stdout
        .as_chunks::<4>()
        .0
        .iter()
        .map(|chunk: &[u8; 4]| f32::from_le_bytes(*chunk))
        .collect();
    Ok((samples, 2, AUDIO_ANALYSIS_SAMPLE_RATE))
}

/// Fallback audio PCM decode stub on non-desktop targets.
///
/// # Arguments
/// - `&str` - Local media path.
///
/// # Returns
/// - `Result<(Vec<f32>, usize, u32), String>` - Platform unsupported error.
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
#[cfg(any(not(target_os = "linux"), target_env = "ohos"))]
pub(crate) fn decode_audio_pcm_impl(_path: &str) -> Result<(Vec<f32>, usize, u32), String> {
    Err(ERR_VIDEO_PLATFORM.to_string())
}
