use super::*;

#[test]
fn video_frame_cache_lru_eviction_budget_and_session_auto_invalidation() {
    let mut cache: VideoFrameCache = VideoFrameCache::with_budget(3, 64 * 16 * 2);
    let f1: Arc<Rgba32FImage> =
        Arc::new(Rgba32FImage::from_pixel(8, 8, Rgba([0.1, 0.2, 0.3, 1.0])));
    let f2: Arc<Rgba32FImage> =
        Arc::new(Rgba32FImage::from_pixel(8, 8, Rgba([0.4, 0.5, 0.6, 1.0])));
    let f3: Arc<Rgba32FImage> =
        Arc::new(Rgba32FImage::from_pixel(8, 8, Rgba([0.7, 0.8, 0.9, 1.0])));
    cache.insert(1, 0.0, Arc::clone(&f1));
    cache.insert(1, 0.5, Arc::clone(&f2));
    assert_eq!(cache.len(), 2);
    assert!(cache.get_used_bytes() <= cache.get_max_bytes());
    let hit1: Arc<Rgba32FImage> = cache.get(1, 0.0, 8, 8).unwrap();
    assert!(Arc::ptr_eq(&hit1, &f1));
    cache.insert(1, 1.0, Arc::clone(&f3));
    assert_eq!(cache.len(), 2);
    assert!(cache.get(1, 0.5, 8, 8).is_none());
    assert!(cache.get(1, 0.0, 8, 8).is_some());
    assert!(cache.get(2, 0.0, 8, 8).is_none());
    assert!(cache.is_empty());
    let mut session: VideoSession = VideoSession::new(TimelineProject::new(
        "CacheAutoInv".to_string(),
        32,
        32,
        30.0,
    ));
    let vt: u64 = session.get_project().get_video_tracks()[0].get_id();
    let clip: VideoClip = VideoClip::with_kind(
        0,
        "Red".to_string(),
        ClipKind::SolidColor {
            rgba: [0.8, 0.2, 0.1, 1.0],
        },
        0.0,
        0.0,
        2.0,
    );
    let cid: u64 = session.add_video_clip(vt, clip).unwrap();
    let a1: Arc<Rgba32FImage> = session.render_frame_cached_at(0.5).unwrap();
    let a2: Arc<Rgba32FImage> = session.render_frame_cached_at(0.5).unwrap();
    assert!(Arc::ptr_eq(&a1, &a2));
    assert_eq!(session.get_render_cache().get_hits(), 1);
    assert!((a1.get_pixel(16, 16).0[0] - 0.8).abs() < 1.0e-5);
    session
        .mutate_clip(cid, |c: &mut VideoClip| {
            c.set_opacity(0.25);
        })
        .unwrap();
    let b1: Arc<Rgba32FImage> = session.render_frame_cached_at(0.5).unwrap();
    assert!(!Arc::ptr_eq(&a1, &b1));
    assert!((b1.get_pixel(16, 16).0[0] - 0.2).abs() < 1.0e-4);
    session.undo().unwrap();
    let u1: Arc<Rgba32FImage> = session.render_frame_cached_at(0.5).unwrap();
    assert!((u1.get_pixel(16, 16).0[0] - 0.8).abs() < 1.0e-4);
    session
        .mutate_clip(cid, |c: &mut VideoClip| {
            c.set_opacity(0.5);
        })
        .unwrap();
    let c1: Arc<Rgba32FImage> = session.render_frame_cached_at(0.5).unwrap();
    assert!((c1.get_pixel(16, 16).0[0] - 0.4).abs() < 1.0e-4);
    session
        .mutate_clip(cid, |c: &mut VideoClip| {
            c.set_keyframe(
                AnimParam::Opacity,
                ScalarKeyframe::new(0.5, 0.75, KeyframeInterp::Linear),
            );
        })
        .unwrap();
    let k1: Arc<Rgba32FImage> = session.render_frame_cached_at(0.5).unwrap();
    assert!((k1.get_pixel(16, 16).0[0] - 0.6).abs() < 1.0e-4);
    session.set_use_proxies(true);
    assert!(session.get_render_cache().is_empty());
}

#[test]
fn fused_identity_compositor_matches_reference_grade_and_blend_oracles() {
    let base: Rgba32FImage = Rgba32FImage::from_fn(48, 32, |x: u32, y: u32| {
        let u: f32 = x as f32 / 47.0;
        let v: f32 = y as f32 / 31.0;
        Rgba([0.15 + 0.7 * u, 0.2 + 0.5 * v, 0.35 + 0.4 * (1.0 - u), 1.0])
    });
    let top: Rgba32FImage = Rgba32FImage::from_fn(48, 32, |x: u32, y: u32| {
        let u: f32 = x as f32 / 47.0;
        let v: f32 = y as f32 / 31.0;
        Rgba([0.2 + 0.6 * v, 0.1 + 0.8 * u, 0.5 - 0.3 * v, 0.75])
    });
    let mut adj: Adjustments = Adjustments::default();
    adj.set_exposure(0.65)
        .set_temperature(0.25)
        .set_tint(-0.15)
        .set_contrast(0.3)
        .set_highlights(-0.2)
        .set_shadows(0.25)
        .set_whites(0.15)
        .set_blacks(0.1)
        .set_saturation(0.2)
        .set_vibrance(0.3)
        .set_stretch(0.15);
    let mut grade: VideoPsGrade = VideoPsGrade::default();
    grade.set_adjustments(adj);
    let expected_top: Rgba32FImage = Develop::develop(&top, &adj);
    for blend in [BlendMode::Normal, BlendMode::Multiply, BlendMode::Screen] {
        let mut session: VideoSession =
            VideoSession::new(TimelineProject::new("Fused".to_string(), 48, 32, 30.0));
        session.register_memory_source("base".to_string(), vec![base.clone()]);
        session.register_memory_source("top".to_string(), vec![top.clone()]);
        let vt1: u64 = session.get_project().get_video_tracks()[0].get_id();
        let vt2: u64 = session.add_video_track("Top".to_string(), false);
        let c1: VideoClip = VideoClip::with_kind(
            0,
            "Base".to_string(),
            ClipKind::MemoryFrames {
                source_id: "base".to_string(),
                fps: 30.0,
            },
            0.0,
            0.0,
            1.0,
        );
        let mut c2: VideoClip = VideoClip::with_kind(
            0,
            "Top".to_string(),
            ClipKind::MemoryFrames {
                source_id: "top".to_string(),
                fps: 30.0,
            },
            0.0,
            0.0,
            1.0,
        );
        c2.set_grade(grade.clone())
            .set_opacity(0.6)
            .set_blend(blend);
        session.add_video_clip(vt1, c1).unwrap();
        session.add_video_clip(vt2, c2).unwrap();
        let rendered: Rgba32FImage = session.render_frame_at(0.0).unwrap();
        let mut max_err: f32 = 0.0;
        for y in 0..32u32 {
            for x in 0..48u32 {
                let d: [f32; 4] = base.get_pixel(x, y).0;
                let mut s: [f32; 4] = expected_top.get_pixel(x, y).0;
                s[3] *= 0.6;
                let oracle: [f32; 4] = if blend == BlendMode::Normal {
                    let sa: f32 = s[3].clamp(0.0, 1.0);
                    let inv: f32 = 1.0 - sa;
                    [
                        s[0] * sa + d[0] * inv,
                        s[1] * sa + d[1] * inv,
                        s[2] * sa + d[2] * inv,
                        1.0,
                    ]
                } else {
                    blend.composite_pixel(d, s, x, y)
                };
                let got: [f32; 4] = rendered.get_pixel(x, y).0;
                for c in 0..4 {
                    max_err = max_err.max((got[c] - oracle[c]).abs());
                }
            }
        }
        assert!(max_err < 1.0e-4, "blend={blend:?} max_err={max_err}");
    }
}

#[test]
fn temporal_denoise_reduces_static_noise_without_ghosting_moving_edges() {
    let mut frames: Vec<Rgba32FImage> = Vec::new();
    let noise_offsets: [f32; 5] = [-0.04, 0.03, -0.05, 0.04, 0.02];
    for (fi, &n_off) in noise_offsets.iter().enumerate() {
        let sq_x: u32 = 8 + (fi as u32) * 10;
        let frame: Rgba32FImage = Rgba32FImage::from_fn(64, 48, |x: u32, y: u32| {
            let in_box: bool = x >= sq_x && x < sq_x + 8 && (16..28).contains(&y);
            if in_box {
                Rgba([0.92, 0.92, 0.92, 1.0])
            } else {
                let sign: f32 = if (x + y + fi as u32).is_multiple_of(2) {
                    1.0
                } else {
                    -1.0
                };
                let bg: f32 = (0.25 + n_off * sign).clamp(0.0, 1.0);
                Rgba([bg, bg, bg, 1.0])
            }
        });
        frames.push(frame);
    }
    let refs: Vec<&Rgba32FImage> = frames.iter().collect();
    let denoised: Rgba32FImage = VideoEffect::apply_temporal_denoise(&refs, 2, 0.95, 0.15);
    let mut raw_mse: f64 = 0.0;
    let mut out_mse: f64 = 0.0;
    let mut bg_cnt: usize = 0;
    for y in 0..12u32 {
        for x in 0..64u32 {
            let dr: f64 = f64::from(frames[2].get_pixel(x, y).0[0] - 0.25);
            let dd: f64 = f64::from(denoised.get_pixel(x, y).0[0] - 0.25);
            raw_mse += dr * dr;
            out_mse += dd * dd;
            bg_cnt += 1;
        }
    }
    raw_mse /= bg_cnt as f64;
    out_mse /= bg_cnt as f64;
    assert!(
        out_mse < raw_mse * 0.45,
        "temporal denoise must reduce static noise: out_mse={out_mse:.6} raw_mse={raw_mse:.6}"
    );
    let moving_px: f32 = denoised.get_pixel(32, 22).0[0];
    assert!(
        (moving_px - 0.92).abs() < 1.0e-4,
        "moving square must not ghost: got={moving_px}"
    );
    let vacated_px: f32 = denoised.get_pixel(22, 22).0[0];
    assert!(
        (vacated_px - 0.25).abs() < 0.06,
        "vacated background must not ghost from previous frame: got={vacated_px}"
    );
    let mut session: VideoSession =
        VideoSession::new(TimelineProject::new("TempFx".to_string(), 64, 48, 10.0));
    session.register_memory_source("seq".to_string(), frames);
    let vt: u64 = session.get_project().get_video_tracks()[0].get_id();
    let mut clip: VideoClip = VideoClip::with_kind(
        0,
        "Noisy".to_string(),
        ClipKind::MemoryFrames {
            source_id: "seq".to_string(),
            fps: 10.0,
        },
        0.0,
        0.0,
        0.5,
    );
    clip.add_effect(VideoEffect::TemporalDenoise {
        strength: 0.95,
        motion_threshold: 0.15,
        radius_frames: 2,
    });
    session.add_video_clip(vt, clip).unwrap();
    let tl_frame: Rgba32FImage = session.render_frame_at(0.2).unwrap();
    assert!((tl_frame.get_pixel(32, 22).0[0] - 0.92).abs() < 1.0e-4);
}

#[test]
fn timecode_burnin_and_title_presets_render_and_roundtrip_dcut() {
    let mut session: VideoSession =
        VideoSession::new(TimelineProject::new("Dailies".to_string(), 320, 180, 30.0));
    let vt1: u64 = session.get_project().get_video_tracks()[0].get_id();
    let vt2: u64 = session.add_video_track("Titles".to_string(), false);
    let mut base: VideoClip = VideoClip::with_kind(
        0,
        "Slate".to_string(),
        ClipKind::SolidColor {
            rgba: [0.15, 0.20, 0.25, 1.0],
        },
        0.0,
        0.0,
        4.0,
    );
    base.add_effect(VideoEffect::TimecodeBurnIn {
        fps: 30.0,
        start_offset_sec: 3600.0,
        font_scale: 1.0,
        opacity: 0.95,
    });
    session.add_video_clip(vt1, base).unwrap();
    let f0: Rgba32FImage = session.render_frame_at(0.0).unwrap();
    let f1: Rgba32FImage = session.render_frame_at(1.5).unwrap();
    let mut tc_diff: f32 = 0.0;
    for y in 140..180u32 {
        for x in 60..260u32 {
            tc_diff += (f0.get_pixel(x, y).0[0] - f1.get_pixel(x, y).0[0]).abs();
        }
    }
    assert!(tc_diff > 5.0);
    let lt_id: u64 = session
        .add_title_preset(
            vt2,
            TitlePreset::LowerThird,
            "Jane Doe".to_string(),
            "Director | Unit A".to_string(),
            0.0,
            2.0,
        )
        .unwrap();
    let cc_id: u64 = session
        .add_title_preset(
            vt2,
            TitlePreset::CenteredCard,
            "CHAPTER ONE".to_string(),
            "Arrival".to_string(),
            2.0,
            1.5,
        )
        .unwrap();
    let ec_id: u64 = session
        .add_title_preset(
            vt2,
            TitlePreset::EndCrawl,
            "CREDITS".to_string(),
            "Visual Effects\nColor Grading".to_string(),
            3.5,
            2.0,
        )
        .unwrap();
    let lt_clip: &VideoClip = session.find_clip(lt_id).unwrap();
    assert!(lt_clip.effective_transform_at(0.0).get_tx() < -0.2);
    assert!(lt_clip.effective_transform_at(1.0).get_tx().abs() < 1.0e-3);
    assert!(lt_clip.effective_opacity_at(1.0) > 0.9);
    let cc_clip: &VideoClip = session.find_clip(cc_id).unwrap();
    assert!(cc_clip.effective_transform_at(2.0).get_scale_x() < 0.9);
    assert!((cc_clip.effective_transform_at(2.75).get_scale_x() - 1.0).abs() < 1.0e-3);
    let ec_clip: &VideoClip = session.find_clip(ec_id).unwrap();
    assert!(ec_clip.effective_transform_at(3.5).get_ty() > 0.4);
    assert!(ec_clip.effective_transform_at(5.5).get_ty() < -0.4);
    let mut dcut_proj: TimelineProject =
        TimelineProject::new("DcutRT".to_string(), 1280, 720, 24.0);
    let mut main_clip: VideoClip = VideoClip::from_video(
        dcut_proj.allocate_id(),
        "Master".to_string(),
        "/media/scene01.mov".to_string(),
        0.0,
        1.0,
        9.0,
    );
    main_clip.add_effect(VideoEffect::TemporalDenoise {
        strength: 0.75,
        motion_threshold: 0.14,
        radius_frames: 2,
    });
    main_clip.add_effect(VideoEffect::TimecodeBurnIn {
        fps: 24.0,
        start_offset_sec: 120.0,
        font_scale: 1.2,
        opacity: 0.9,
    });
    dcut_proj.get_mut_video_tracks()[0]
        .get_mut_clips()
        .push(main_clip);
    let t_track_id: u64 = dcut_proj.allocate_id();
    let mut title_track: VideoTrack = VideoTrack::new(t_track_id, "GFX".to_string(), false);
    title_track
        .get_mut_clips()
        .push(VideoClip::from_title_preset(
            dcut_proj.allocate_id(),
            TitlePreset::LowerThird,
            "Host | 100%".to_string(),
            "Live".to_string(),
            0.5,
            3.0,
        ));
    title_track
        .get_mut_clips()
        .push(VideoClip::from_title_preset(
            dcut_proj.allocate_id(),
            TitlePreset::EndCrawl,
            "END".to_string(),
            "Line 1\nLine 2".to_string(),
            5.0,
            3.0,
        ));
    dcut_proj.get_mut_video_tracks().push(title_track);
    let serialized: String = dcut_proj.to_legacy_dcut();
    assert!(serialized.contains("temporal_denoise@"));
    assert!(serialized.contains("timecode_burnin@"));
    assert!(serialized.contains("title_preset=lower_third|"));
    assert!(serialized.contains("title_preset=end_crawl|"));
    let restored: TimelineProject = TimelineProject::from_legacy_dcut(&serialized).unwrap();
    let r_main: &VideoClip = &restored.get_video_tracks()[0].get_clips()[0];
    assert_eq!(r_main.get_effects().len(), 2);
    assert!(matches!(
        r_main.get_effects()[0],
        VideoEffect::TemporalDenoise {
            radius_frames: 2,
            ..
        }
    ));
    assert!(matches!(
        r_main.get_effects()[1],
        VideoEffect::TimecodeBurnIn { .. }
    ));
    let r_titles: &[VideoClip] = restored.get_video_tracks()[1].get_clips();
    assert_eq!(r_titles.len(), 2);
    assert_eq!(r_titles[0].title_preset(), Some(TitlePreset::LowerThird));
    assert_eq!(r_titles[1].title_preset(), Some(TitlePreset::EndCrawl));
    if let ClipKind::TextOverlay(st) = r_titles[0].get_kind() {
        assert_eq!(st.get_text(), "Host | 100%\nLive");
    } else {
        panic!("expected text overlay");
    }
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[test]
fn ride_mp4_1080p_cache_scrub_and_fused_composite_benchmarks() {
    let media_path: &str = "/Users/vshengbro/Movies/euv-gta-ride-20261226/ride.mp4";
    if !PathBuf::from(media_path).exists() {
        return;
    }
    let mut session: VideoSession = VideoSession::new(TimelineProject::new(
        "RideW4Bench".to_string(),
        1920,
        1080,
        30.0,
    ));
    let vt: u64 = session.get_project().get_video_tracks()[0].get_id();
    let mut clip: VideoClip = VideoClip::from_video(
        0,
        "Ride".to_string(),
        media_path.to_string(),
        0.0,
        0.0,
        10.0,
    );
    let mut adj: Adjustments = Adjustments::default();
    adj.set_exposure(0.35)
        .set_contrast(0.15)
        .set_saturation(0.2);
    let mut grade: VideoPsGrade = VideoPsGrade::default();
    grade.set_adjustments(adj);
    clip.set_grade(grade);
    session.add_video_clip(vt, clip).unwrap();
    let t_cold: Instant = Instant::now();
    let cold: Arc<Rgba32FImage> = session.render_frame_cached_at(2.0).unwrap();
    let cold_ms: f64 = t_cold.elapsed().as_secs_f64() * 1000.0;
    let t_hot: Instant = Instant::now();
    let mut hot_ref: Arc<Rgba32FImage> = Arc::clone(&cold);
    for _ in 0..200 {
        hot_ref = session.render_frame_cached_at(2.0).unwrap();
    }
    let hot_ms: f64 = t_hot.elapsed().as_secs_f64() * 1000.0 / 200.0;
    assert!(Arc::ptr_eq(&cold, &hot_ref));
    assert_eq!(cold.dimensions(), (1920, 1080));
    assert!(
        hot_ms <= 0.05,
        "cached 1080p scrub lookup must be <= 0.05ms, got {hot_ms:.5}ms"
    );
    let speedup: f64 = cold_ms / hot_ms.max(1.0e-6);
    assert!(
        speedup >= 100.0,
        "cached lookup speedup must be >= 100x, got {speedup:.1}x"
    );
    let _: Rgba32FImage = session.render_frame_at(2.0).unwrap();
    let t_fused: Instant = Instant::now();
    let fused_out: Rgba32FImage = session.render_frame_at(2.0).unwrap();
    let fused_ms: f64 = t_fused.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(fused_out.dimensions(), (1920, 1080));
    assert!(fused_out.as_raw().iter().all(|v: &f32| v.is_finite()));
    println!(
        "[W4 BENCH ride.mp4 1080p] cold={cold_ms:.2}ms | cached={hot_ms:.5}ms ({speedup:.0}x) | identity_fused_grade={fused_ms:.2}ms ({:.1}fps)",
        1000.0 / fused_ms.max(0.001)
    );
}
