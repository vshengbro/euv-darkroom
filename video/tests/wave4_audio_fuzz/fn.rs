use super::*;

fn synth_stereo_program(sample_rate: u32, duration_sec: f64, amplitude: f32) -> Vec<f32> {
    let frames: usize = (f64::from(sample_rate) * duration_sec).round() as usize;
    let mut pcm: Vec<f32> = Vec::with_capacity(frames * 2);
    for i in 0..frames {
        let t: f32 = i as f32 / sample_rate as f32;
        let tone: f32 = (2.0 * PI * 440.0 * t).sin() * 0.65 + (2.0 * PI * 1200.0 * t).sin() * 0.35;
        let burst: f32 = if (i % 12_000) < 120 { 2.4 } else { 1.0 };
        let sample: f32 = tone * amplitude * burst;
        pcm.push(sample);
        pcm.push(sample * 0.92);
    }
    pcm
}

#[test]
fn broadcast_loudness_normalization_hits_target_lufs_and_brickwall_ceiling() {
    let sr: u32 = 48_000;
    let quiet_program: Vec<f32> = synth_stereo_program(sr, 2.0, 0.04);
    for target in [-14.0_f64, -23.0_f64] {
        let norm: Vec<f32> =
            AudioIo::normalize_loudness(&quiet_program, 2, sr, target, -1.0).unwrap();
        assert_eq!(norm.len(), quiet_program.len());
        assert!(norm.iter().all(|v: &f32| v.is_finite()));
        let report: LoudnessReport = AudioIo::measure_loudness_pcm(&norm, 2, sr).unwrap();
        let lufs_err: f64 = (report.get_integrated_lufs() - target).abs();
        assert!(
            lufs_err <= 0.5,
            "target={target} measured={:.3} err={lufs_err:.3}",
            report.get_integrated_lufs()
        );
        assert!(
            report.get_true_peak_dbtp() <= -1.0 + 0.05,
            "true_peak exceeded ceiling: {:.3} dBTP",
            report.get_true_peak_dbtp()
        );
    }
    let hot_program: Vec<f32> = synth_stereo_program(sr, 2.0, 0.85);
    let web_norm: Vec<f32> = AudioIo::normalize_loudness(&hot_program, 2, sr, -14.0, -1.0).unwrap();
    let web_rep: LoudnessReport = AudioIo::measure_loudness_pcm(&web_norm, 2, sr).unwrap();
    assert!((web_rep.get_integrated_lufs() - (-14.0)).abs() <= 0.5);
    assert!(web_rep.get_true_peak_dbtp() <= -1.0 + 0.05);
}

#[test]
fn audio_limiter_enforces_true_peak_ceiling_and_preserves_quiet_dynamics() {
    let sr: u32 = 48_000;
    let frames: usize = 24_000;
    let mut pcm: Vec<f32> = Vec::with_capacity(frames * 2);
    for i in 0..frames {
        let t: f32 = i as f32 / sr as f32;
        let base: f32 = (2.0 * PI * 1000.0 * t).sin() * 0.05;
        let val: f32 = if (10_000..10_200).contains(&i) {
            (2.0 * PI * 6000.0 * t + 0.35).sin() * 3.2
        } else {
            base
        };
        pcm.push(val);
        pcm.push(val);
    }
    pcm[100] = f32::NAN;
    pcm[101] = f32::INFINITY;
    let orig_quiet: f32 = pcm[2000];
    let limiter: AudioLimiter = AudioLimiter::broadcast_default();
    limiter.process_interleaved(&mut pcm, 2, sr);
    assert!(pcm.iter().all(|v: &f32| v.is_finite()));
    let rep: LoudnessReport = AudioIo::measure_loudness_pcm(&pcm, 2, sr).unwrap();
    assert!(
        rep.get_true_peak_dbtp() <= -1.0 + 0.05,
        "true peak={:.3} dBTP",
        rep.get_true_peak_dbtp()
    );
    assert!((pcm[2000] - orig_quiet).abs() < 1.0e-5);
}

#[test]
fn constant_power_pan_law_preserves_minus_3db_center_and_unit_power_in_mixdown() {
    let (cl, cr): (f32, f32) = AudioIo::constant_power_pan_gains(0.0);
    let inv_sqrt2: f32 = 0.5_f32.sqrt();
    assert!((cl - inv_sqrt2).abs() < 1.0e-5);
    assert!((cr - inv_sqrt2).abs() < 1.0e-5);
    let (ll, lr): (f32, f32) = AudioIo::constant_power_pan_gains(-1.0);
    assert!((ll - 1.0).abs() < 1.0e-5 && lr.abs() < 1.0e-5);
    let (rl, rr): (f32, f32) = AudioIo::constant_power_pan_gains(1.0);
    assert!(rl.abs() < 1.0e-5 && (rr - 1.0).abs() < 1.0e-5);
    for step in -10..=10 {
        let p: f32 = step as f32 * 0.1;
        let (gl, gr): (f32, f32) = AudioIo::constant_power_pan_gains(p);
        let power: f32 = gl * gl + gr * gr;
        assert!((power - 1.0).abs() < 1.0e-5, "pan={p} power={power}");
    }
    let mono_a: Vec<f32> = vec![0.4; 4096];
    let mono_b: Vec<f32> = vec![0.4; 4096];
    let mixed: Vec<f32> = AudioIo::mixdown_audio(
        &[(&mono_a, 1.0, -1.0), (&mono_b, 1.0, 1.0)],
        1,
        48_000,
        None,
    )
    .unwrap();
    assert_eq!(mixed.len(), 8192);
    assert!((mixed[10] - 0.4).abs() < 1.0e-5);
    assert!((mixed[11] - 0.4).abs() < 1.0e-5);
    let center_mix: Vec<f32> =
        AudioIo::mixdown_audio(&[(&mono_a, 1.0, 0.0)], 1, 48_000, None).unwrap();
    assert!((center_mix[10] - 0.4 * inv_sqrt2).abs() < 1.0e-5);
    assert!((center_mix[11] - 0.4 * inv_sqrt2).abs() < 1.0e-5);
    let loud_stem: Vec<f32> = vec![2.5; 4096];
    let limited_mix: Vec<f32> = AudioIo::mixdown_audio(
        &[(&loud_stem, 1.0, 0.0)],
        1,
        48_000,
        Some(AudioLimiter::broadcast_default()),
    )
    .unwrap();
    let mix_rep: LoudnessReport = AudioIo::measure_loudness_pcm(&limited_mix, 2, 48_000).unwrap();
    assert!(mix_rep.get_true_peak_dbtp() <= -1.0 + 0.05);
}

#[test]
fn wave4_exhaustive_fuzz_temporal_timecode_titles_cache_and_audio_never_panic() {
    let imgs: Vec<Rgba32FImage> = vec![
        Rgba32FImage::new(0, 0),
        Rgba32FImage::from_pixel(
            1,
            1,
            Rgba([f32::NAN, f32::INFINITY, f32::NEG_INFINITY, f32::NAN]),
        ),
        Rgba32FImage::from_pixel(1, 16, Rgba([0.3, 0.4, 0.5, 1.0])),
        Rgba32FImage::from_pixel(16, 1, Rgba([0.7, 0.2, 0.1, 1.0])),
    ];
    let fx_cases: Vec<VideoEffect> = vec![
        VideoEffect::TemporalDenoise {
            strength: f32::NAN,
            motion_threshold: f32::NEG_INFINITY,
            radius_frames: 0,
        },
        VideoEffect::TemporalDenoise {
            strength: 5.0,
            motion_threshold: 0.0,
            radius_frames: 255,
        },
        VideoEffect::TimecodeBurnIn {
            fps: f64::NAN,
            start_offset_sec: f64::NEG_INFINITY,
            font_scale: f32::NAN,
            opacity: f32::INFINITY,
        },
        VideoEffect::TimecodeBurnIn {
            fps: 0.0,
            start_offset_sec: 1.0e12,
            font_scale: -3.0,
            opacity: 0.5,
        },
    ];
    for img in &imgs {
        let win: [&Rgba32FImage; 2] = [img, img];
        let td: Rgba32FImage = VideoEffect::apply_temporal_denoise(&win, 99, f32::NAN, f32::NAN);
        assert_eq!(td.dimensions(), img.dimensions());
        assert!(td.as_raw().iter().all(|v: &f32| v.is_finite()));
        for fx in &fx_cases {
            let out: Rgba32FImage = fx.apply_at_time(img, f64::NAN);
            assert_eq!(out.dimensions(), img.dimensions());
            assert!(out.as_raw().iter().all(|v: &f32| v.is_finite()));
        }
    }
    let empty_td: Rgba32FImage = VideoEffect::apply_temporal_denoise(&[], 0, 0.8, 0.1);
    assert_eq!(empty_td.dimensions(), (0, 0));
    for preset in [
        TitlePreset::LowerThird,
        TitlePreset::CenteredCard,
        TitlePreset::EndCrawl,
    ] {
        let clip: VideoClip = VideoClip::from_title_preset(
            1,
            preset,
            "Title %中|Bad\n".to_string(),
            String::new(),
            f64::NAN,
            f64::NEG_INFINITY,
        );
        assert!(clip.effective_opacity_at(0.1).is_finite());
        assert!(clip.effective_transform_at(0.1).get_tx().is_finite());
    }
    let mut cache: VideoFrameCache = VideoFrameCache::with_budget(0, 0);
    cache.insert(
        1,
        f64::NAN,
        Arc::new(Rgba32FImage::from_pixel(4, 4, Rgba([0.5; 4]))),
    );
    assert!(cache.get(1, f64::NAN, 4, 4).is_none());
    assert!(cache.get(1, -1.0, 4, 4).is_none());
    let mut bad_pcm: Vec<f32> = vec![
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        f32::MAX,
        -f32::MAX,
        0.0,
    ];
    AudioLimiter::new(f32::NAN, f32::INFINITY, f32::NEG_INFINITY).process_interleaved(
        &mut bad_pcm,
        2,
        48_000,
    );
    assert!(bad_pcm.iter().all(|v: &f32| v.is_finite()));
    let mut poison_sess: VideoSession =
        VideoSession::new(TimelineProject::new("PoisonFused".to_string(), 1, 1, 30.0));
    poison_sess.register_memory_source("p1".to_string(), vec![imgs[1].clone()]);
    let p_vt: u64 = poison_sess.get_project().get_video_tracks()[0].get_id();
    let p_clip: VideoClip = VideoClip::with_kind(
        0,
        "P".to_string(),
        ClipKind::MemoryFrames {
            source_id: "p1".to_string(),
            fps: 30.0,
        },
        0.0,
        0.0,
        1.0,
    );
    poison_sess.add_video_clip(p_vt, p_clip).unwrap();
    let p_out: Arc<Rgba32FImage> = poison_sess.render_frame_cached_at(0.0).unwrap();
    assert!(p_out.as_raw().iter().all(|v: &f32| v.is_finite()));
    let mut id_poison: VideoSession = VideoSession::new(TimelineProject::new(
        "PoisonIdFused".to_string(),
        16,
        16,
        30.0,
    ));
    let p16: Rgba32FImage = Rgba32FImage::from_pixel(
        16,
        16,
        Rgba([f32::NAN, f32::INFINITY, f32::NEG_INFINITY, f32::NAN]),
    );
    id_poison.register_memory_source("p16".to_string(), vec![p16]);
    let p16_vt: u64 = id_poison.get_project().get_video_tracks()[0].get_id();
    let mut p16_clip: VideoClip = VideoClip::with_kind(
        0,
        "P16".to_string(),
        ClipKind::MemoryFrames {
            source_id: "p16".to_string(),
            fps: 30.0,
        },
        0.0,
        0.0,
        1.0,
    );
    let mut p16_adj: Adjustments = Adjustments::default();
    p16_adj.set_exposure(2.0);
    let mut p16_grade: VideoPsGrade = VideoPsGrade::default();
    p16_grade.set_adjustments(p16_adj);
    p16_clip.set_grade(p16_grade);
    id_poison.add_video_clip(p16_vt, p16_clip).unwrap();
    let p16_out: Arc<Rgba32FImage> = id_poison.render_frame_cached_at(0.0).unwrap();
    assert!(p16_out.as_raw().iter().all(|v: &f32| v.is_finite()));
    assert!(AudioIo::normalize_loudness(&[], 2, 48_000, -14.0, -1.0).is_err());
    assert!(AudioIo::normalize_loudness(&bad_pcm, 0, 48_000, -14.0, -1.0).is_err());
    assert!(AudioIo::normalize_loudness(&bad_pcm, 2, 48_000, f64::NAN, -1.0).is_err());
    let silent_norm: Vec<f32> =
        AudioIo::normalize_loudness(&vec![0.0; 48_000], 1, 48_000, -14.0, -1.0).unwrap();
    assert!(silent_norm.iter().all(|v: &f32| v.is_finite()));
    let (pl, pr): (f32, f32) = AudioIo::constant_power_pan_gains(f32::NAN);
    assert!(pl.is_finite() && pr.is_finite());
    let mix_bad: Vec<f32> = AudioIo::mixdown_audio(
        &[(
            &[f32::NAN, f32::INFINITY, -0.5, 0.5],
            f32::NAN,
            f32::INFINITY,
        )],
        2,
        48_000,
        Some(AudioLimiter::broadcast_default()),
    )
    .unwrap();
    assert!(mix_bad.iter().all(|v: &f32| v.is_finite()));
    let _: Result<TimelineProject, String> = TimelineProject::from_legacy_dcut(
        "title_preset=lower_third|NaN|Inf|%中|%ZZ\neffect=temporal_denoise@NaN:Inf:999\neffect=timecode_burnin@NaN:-5:0:Inf\n",
    );
}
