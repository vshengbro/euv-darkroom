use super::*;

fn tone_rms(samples: &[f32], start: usize, end: usize) -> f64 {
    let slice: &[f32] = &samples[start..end.min(samples.len())];
    let sum: f64 = slice
        .iter()
        .map(|&v: &f32| f64::from(v) * f64::from(v))
        .sum();
    (sum / slice.len().max(1) as f64).sqrt()
}

#[test]
fn deesser_attenuates_sibilance_while_preserving_warm_vocal_fundamental() {
    let sr: u32 = 48_000;
    let frames: usize = 24_000;
    let mut sibilant: Vec<f32> = (0..frames)
        .map(|i: usize| {
            let t: f32 = i as f32 / sr as f32;
            (2.0 * PI * 7500.0 * t).sin() * 0.5
        })
        .collect();
    let mut warm: Vec<f32> = (0..frames)
        .map(|i: usize| {
            let t: f32 = i as f32 / sr as f32;
            (2.0 * PI * 300.0 * t).sin() * 0.5
        })
        .collect();
    let raw_sib_rms: f64 = tone_rms(&sibilant, 4000, frames);
    let raw_warm_rms: f64 = tone_rms(&warm, 4000, frames);
    let deesser: AudioFilter = AudioFilter::DeEsser {
        freq_hz: 5500.0,
        threshold_db: -24.0,
        ratio: 6.0,
        max_reduction_db: 14.0,
    };
    deesser.process_interleaved(&mut sibilant, 1, sr);
    deesser.process_interleaved(&mut warm, 1, sr);
    let out_sib_rms: f64 = tone_rms(&sibilant, 4000, frames);
    let out_warm_rms: f64 = tone_rms(&warm, 4000, frames);
    let sib_drop_db: f64 = 20.0 * (raw_sib_rms / out_sib_rms.max(1.0e-9)).log10();
    let warm_diff_db: f64 = (20.0 * (out_warm_rms / raw_warm_rms.max(1.0e-9)).log10()).abs();
    assert!(
        sib_drop_db >= 4.0,
        "expected >=4dB sibilance reduction, got {sib_drop_db:.2}dB"
    );
    assert!(
        warm_diff_db < 0.5,
        "warm vocal fundamental changed too much: {warm_diff_db:.3}dB"
    );
}

#[test]
fn stereo_widener_scales_side_energy_with_bit_exact_mono_compatibility() {
    let sr: u32 = 48_000;
    let frames: usize = 8192;
    let mut orig: Vec<f32> = Vec::with_capacity(frames * 2);
    for i in 0..frames {
        let t: f32 = i as f32 / sr as f32;
        let l: f32 = (2.0 * PI * 1200.0 * t).sin() * 0.4 + (2.0 * PI * 70.0 * t).sin() * 0.2;
        let r: f32 = (2.0 * PI * 1200.0 * t).cos() * 0.2 + (2.0 * PI * 70.0 * t).cos() * 0.2;
        orig.push(l);
        orig.push(r);
    }
    let mut mono_out: Vec<f32> = orig.clone();
    AudioFilter::StereoWidener {
        width: 0.0,
        mono_bass_hz: 0.0,
    }
    .process_interleaved(&mut mono_out, 2, sr);
    for f in 0..frames {
        assert!((mono_out[f * 2] - mono_out[f * 2 + 1]).abs() < 1.0e-6);
        let sum_orig: f32 = orig[f * 2] + orig[f * 2 + 1];
        let sum_mono: f32 = mono_out[f * 2] + mono_out[f * 2 + 1];
        assert!((sum_orig - sum_mono).abs() < 1.0e-5);
    }
    let mut unity_out: Vec<f32> = orig.clone();
    AudioFilter::StereoWidener {
        width: 1.0,
        mono_bass_hz: 0.0,
    }
    .process_interleaved(&mut unity_out, 2, sr);
    for (a, b) in orig.iter().zip(unity_out.iter()) {
        assert!((a - b).abs() < 1.0e-6);
    }
    let mut wide_out: Vec<f32> = orig.clone();
    AudioFilter::StereoWidener {
        width: 1.8,
        mono_bass_hz: 0.0,
    }
    .process_interleaved(&mut wide_out, 2, sr);
    let mut orig_side_sq: f64 = 0.0;
    let mut wide_side_sq: f64 = 0.0;
    for f in 0..frames {
        let sum_orig: f32 = orig[f * 2] + orig[f * 2 + 1];
        let sum_wide: f32 = wide_out[f * 2] + wide_out[f * 2 + 1];
        assert!((sum_orig - sum_wide).abs() < 1.0e-5);
        let s_o: f64 = 0.5 * f64::from(orig[f * 2] - orig[f * 2 + 1]);
        let s_w: f64 = 0.5 * f64::from(wide_out[f * 2] - wide_out[f * 2 + 1]);
        orig_side_sq += s_o * s_o;
        wide_side_sq += s_w * s_w;
    }
    let ratio: f64 = (wide_side_sq / orig_side_sq).sqrt();
    assert!((ratio - 1.8).abs() < 1.0e-4, "side ratio={ratio}");
    let mut bass_wide: Vec<f32> = Vec::with_capacity(frames * 2);
    for i in 0..frames {
        let t: f32 = i as f32 / sr as f32;
        let sub: f32 = (2.0 * PI * 50.0 * t).sin() * 0.4;
        bass_wide.push(sub);
        bass_wide.push(-sub);
    }
    AudioFilter::StereoWidener {
        width: 1.5,
        mono_bass_hz: 180.0,
    }
    .process_interleaved(&mut bass_wide, 2, sr);
    let post_sub_rms: f64 = tone_rms(&bass_wide, 4000, frames * 2);
    assert!(
        post_sub_rms < 0.08,
        "mono_bass_hz should suppress 50Hz side energy: {post_sub_rms}"
    );
}

#[test]
fn beat_detector_tracks_120_bpm_click_track_within_25ms_and_drives_split_at_timestamps() {
    let sr: u32 = 48_000;
    let total_sec: f64 = 4.0;
    let frames: usize = (f64::from(sr) * total_sec) as usize;
    let mut pcm: Vec<f32> = vec![0.0; frames * 2];
    let expected: [f64; 8] = [0.0, 0.5, 1.0, 1.5, 2.0, 2.5, 3.0, 3.5];
    for &beat_t in &expected {
        let start_f: usize = (beat_t * f64::from(sr)).round() as usize;
        let click_len: usize = 960;
        for k in 0..click_len {
            let idx: usize = start_f + k;
            if idx >= frames {
                break;
            }
            let env: f32 = (-(k as f32) / 180.0).exp();
            let t: f32 = k as f32 / sr as f32;
            let click: f32 = env * (2.0 * PI * 1800.0 * t).sin() * 0.9;
            pcm[idx * 2] = click;
            pcm[idx * 2 + 1] = click;
        }
    }
    let detected: Vec<f64> = AudioIo::detect_beats(&pcm, sr, 2, 80.0, 160.0);
    assert_eq!(detected.len(), expected.len(), "detected={detected:?}");
    for (&got, &exp) in detected.iter().zip(expected.iter()) {
        let err_ms: f64 = (got - exp).abs() * 1000.0;
        assert!(
            err_ms < 25.0,
            "beat timing err={err_ms:.2}ms (got={got:.4}, exp={exp:.4})"
        );
    }
    let silence_beats: Vec<f64> = AudioIo::detect_beats(&vec![0.0; frames], sr, 1, 60.0, 180.0);
    assert!(silence_beats.is_empty());
    let mut session: VideoSession =
        VideoSession::new(TimelineProject::new("BeatCut".to_string(), 64, 64, 30.0));
    let vt: u64 = session.get_project().get_video_tracks()[0].get_id();
    let clip: VideoClip = VideoClip::with_kind(
        0,
        "MusicVid".to_string(),
        ClipKind::SolidColor {
            rgba: [0.4, 0.5, 0.6, 1.0],
        },
        0.0,
        0.0,
        4.0,
    );
    let cid: u64 = session.add_video_clip(vt, clip).unwrap();
    let split_ids: Vec<u64> = session.split_at_timestamps(cid, &detected[1..]).unwrap();
    assert_eq!(split_ids.len(), 8);
    session.undo().unwrap();
    assert_eq!(
        session.get_project().get_video_tracks()[0]
            .get_clips()
            .len(),
        1
    );
}

#[test]
fn wave5_exhaustive_fuzz_chroma_match_anamorphic_audio_filters_and_beats_never_panic() {
    let imgs: Vec<Rgba32FImage> = vec![
        Rgba32FImage::new(0, 0),
        Rgba32FImage::from_pixel(
            1,
            1,
            Rgba([f32::NAN, f32::INFINITY, f32::NEG_INFINITY, f32::NAN]),
        ),
        Rgba32FImage::from_pixel(1, 16, Rgba([3.0e38, 3.0e38, 3.0e38, 1.0])),
        Rgba32FImage::from_pixel(16, 1, Rgba([0.0, 1.0, 0.0, 1.0])),
    ];
    let fx_cases: Vec<VideoEffect> = vec![
        VideoEffect::ChromaKey {
            key_color: [f32::NAN, f32::INFINITY, -1.0],
            tolerance: f32::NAN,
            softness: f32::NEG_INFINITY,
            spill_suppress: f32::INFINITY,
            choke_px: f32::NAN,
            feather_px: f32::INFINITY,
        },
        VideoEffect::ChromaKey {
            key_color: [0.0, 1.0, 0.0],
            tolerance: 0.2,
            softness: 0.1,
            spill_suppress: 1.0,
            choke_px: -99.0,
            feather_px: 99.0,
        },
        VideoEffect::Halation {
            threshold: f32::NAN,
            radius: f32::INFINITY,
            intensity: 3.0e38,
            warmth: f32::NAN,
        },
        VideoEffect::AnamorphicStreak {
            threshold: f32::NAN,
            length_px: f32::NEG_INFINITY,
            intensity: 3.0e38,
            tint: [f32::NAN, f32::INFINITY, -5.0],
        },
    ];
    for img in &imgs {
        for fx in &fx_cases {
            let out: Rgba32FImage = fx.apply(img);
            assert_eq!(out.dimensions(), img.dimensions());
            assert!(out.as_raw().iter().all(|v: &f32| v.is_finite()));
        }
        let matched: Rgba32FImage = VideoIo::match_clip_color(img, &imgs[2], f32::NAN);
        assert_eq!(matched.dimensions(), img.dimensions());
        assert!(matched.as_raw().iter().all(|v: &f32| v.is_finite()));
        let matched_hdr: Rgba32FImage = VideoIo::match_clip_color(&imgs[2], img, 1.0);
        assert_eq!(matched_hdr.dimensions(), imgs[2].dimensions());
        assert!(matched_hdr.as_raw().iter().all(|v: &f32| v.is_finite()));
    }
    let mut bad_pcm: Vec<f32> = vec![
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        3.0e38,
        -3.0e38,
        0.2,
    ];
    AudioFilter::DeEsser {
        freq_hz: f32::NAN,
        threshold_db: f32::NEG_INFINITY,
        ratio: f32::INFINITY,
        max_reduction_db: f32::NAN,
    }
    .process_interleaved(&mut bad_pcm, 2, 48_000);
    assert!(bad_pcm.iter().all(|v: &f32| v.is_finite()));
    AudioFilter::StereoWidener {
        width: f32::NAN,
        mono_bass_hz: f32::INFINITY,
    }
    .process_interleaved(&mut bad_pcm, 2, 48_000);
    assert!(bad_pcm.iter().all(|v: &f32| v.is_finite()));
    assert!(AudioIo::detect_beats(&[], 48_000, 2, 60.0, 180.0).is_empty());
    assert!(AudioIo::detect_beats(&bad_pcm, 0, 2, f32::NAN, f32::INFINITY).is_empty());
    assert!(AudioIo::detect_beats(&bad_pcm, 48_000, 0, f32::NAN, f32::INFINITY).is_empty());
    let _: Vec<f64> = AudioIo::detect_beats(&bad_pcm, 48_000, 2, f32::NAN, f32::NEG_INFINITY);
    let _: Result<TimelineProject, String> = TimelineProject::from_legacy_dcut(
        "source=a.mp4\neffect=chroma_key@NaN,Inf,-1:NaN:Inf:99:-99:99\neffect=halation@NaN:Inf:Inf:NaN\neffect=anamorphic_streak@NaN:-5:Inf:NaN,Inf,0\n",
    );
}
