use super::*;

#[test]
fn scene_cut_detector_finds_exact_cuts_and_multi_split_is_single_undo() {
    let mut frames: Vec<Rgba32FImage> = Vec::with_capacity(12);
    for i in 0..4u32 {
        let shift: f32 = i as f32 * 0.01;
        frames.push(Rgba32FImage::from_pixel(
            48,
            32,
            Rgba([0.85 - shift, 0.12, 0.10, 1.0]),
        ));
    }
    for i in 0..4u32 {
        let shift: f32 = i as f32 * 0.01;
        frames.push(Rgba32FImage::from_pixel(
            48,
            32,
            Rgba([0.08, 0.15, 0.88 - shift, 1.0]),
        ));
    }
    for i in 0..4u32 {
        let shift: f32 = i as f32 * 0.01;
        frames.push(Rgba32FImage::from_pixel(
            48,
            32,
            Rgba([0.10, 0.82 - shift, 0.14, 1.0]),
        ));
    }
    let cuts: Vec<SceneCut> = VideoTracker::detect_scene_cuts(&frames, 4.0, 0.35);
    assert_eq!(cuts.len(), 2);
    assert_eq!(cuts[0].get_frame_index(), 4);
    assert!((cuts[0].get_time_sec() - 1.0).abs() < 1.0e-5);
    assert!(cuts[0].get_score() > 0.5);
    assert_eq!(cuts[1].get_frame_index(), 8);
    assert!((cuts[1].get_time_sec() - 2.0).abs() < 1.0e-5);
    assert!(cuts[1].get_score() > 0.5);
    let mut session: VideoSession =
        VideoSession::new(TimelineProject::new("MultiSplit".to_string(), 48, 32, 4.0));
    let vt: u64 = session.get_project().get_video_tracks()[0].get_id();
    let cid: u64 = session
        .add_video_clip(
            vt,
            VideoClip::with_kind(
                0,
                "LongClip".to_string(),
                ClipKind::SolidColor {
                    rgba: [0.5, 0.5, 0.5, 1.0],
                },
                0.0,
                0.0,
                3.0,
            ),
        )
        .unwrap();
    let cut_times: Vec<f64> = cuts.iter().map(|c: &SceneCut| c.get_time_sec()).collect();
    let ids: Vec<u64> = session.split_at_timestamps(cid, &cut_times).unwrap();
    assert_eq!(ids.len(), 3);
    assert_eq!(
        session.get_project().get_video_tracks()[0]
            .get_clips()
            .len(),
        3
    );
    assert!((session.find_clip(ids[0]).unwrap().timeline_end_sec() - 1.0).abs() < 1.0e-5);
    assert!((session.find_clip(ids[1]).unwrap().get_timeline_start_sec() - 1.0).abs() < 1.0e-5);
    assert!((session.find_clip(ids[1]).unwrap().timeline_end_sec() - 2.0).abs() < 1.0e-5);
    assert!((session.find_clip(ids[2]).unwrap().get_timeline_start_sec() - 2.0).abs() < 1.0e-5);
    assert!((session.find_clip(ids[2]).unwrap().timeline_end_sec() - 3.0).abs() < 1.0e-5);
    session.undo().unwrap();
    assert_eq!(
        session.get_project().get_video_tracks()[0]
            .get_clips()
            .len(),
        1
    );
    assert!((session.find_clip(cid).unwrap().timeline_end_sec() - 3.0).abs() < 1.0e-5);
}

#[test]
fn silence_detector_identifies_exact_dbfs_silence_windows_with_min_duration() {
    let sr: u32 = 16_000;
    let total_frames: usize = sr as usize * 3;
    let mut samples: Vec<f32> = vec![0.0; total_frames * 2];
    for i in 0..total_frames {
        let t: f64 = i as f64 / sr as f64;
        let is_silent_a: bool = (0.5..1.1).contains(&t);
        let is_brief_dip: bool = (1.5..1.55).contains(&t);
        let is_silent_b: bool = (2.0..2.8).contains(&t);
        let amp: f32 = if is_silent_a || is_brief_dip {
            0.0002
        } else if is_silent_b {
            0.0
        } else {
            0.5 * (2.0 * PI * 440.0 * t as f32).sin()
        };
        samples[i * 2] = amp;
        samples[i * 2 + 1] = amp;
    }
    let regions: Vec<(f64, f64)> = AudioIo::detect_silence_regions(&samples, sr, 2, -40.0, 0.25);
    assert_eq!(regions.len(), 2);
    assert!((regions[0].0 - 0.5).abs() < 0.03);
    assert!((regions[0].1 - 1.1).abs() < 0.03);
    assert!((regions[1].0 - 2.0).abs() < 0.03);
    assert!((regions[1].1 - 2.8).abs() < 0.03);
    assert!(AudioIo::detect_silence_regions(&[], sr, 2, -40.0, 0.1).is_empty());
    assert!(AudioIo::detect_silence_regions(&samples, 0, 2, -40.0, 0.1).is_empty());
    assert!(AudioIo::detect_silence_regions(&samples, sr, 0, -40.0, 0.1).is_empty());
}

#[test]
fn split_screen_and_pip_layout_presets_position_clips_and_undo_atomically() {
    let mut session: VideoSession =
        VideoSession::new(TimelineProject::new("Layouts".to_string(), 64, 64, 24.0));
    let vt1: u64 = session.get_project().get_video_tracks()[0].get_id();
    let vt2: u64 = session.add_video_track("V2".to_string(), false);
    let vt3: u64 = session.add_video_track("V3".to_string(), false);
    let vt4: u64 = session.add_video_track("V4".to_string(), false);
    let c1: u64 = session
        .add_video_clip(
            vt1,
            VideoClip::with_kind(
                0,
                "Red".to_string(),
                ClipKind::SolidColor {
                    rgba: [0.9, 0.1, 0.1, 1.0],
                },
                0.0,
                0.0,
                2.0,
            ),
        )
        .unwrap();
    let c2: u64 = session
        .add_video_clip(
            vt2,
            VideoClip::with_kind(
                0,
                "Blue".to_string(),
                ClipKind::SolidColor {
                    rgba: [0.1, 0.2, 0.9, 1.0],
                },
                0.0,
                0.0,
                2.0,
            ),
        )
        .unwrap();
    let c3: u64 = session
        .add_video_clip(
            vt3,
            VideoClip::with_kind(
                0,
                "Green".to_string(),
                ClipKind::SolidColor {
                    rgba: [0.1, 0.9, 0.2, 1.0],
                },
                0.0,
                0.0,
                2.0,
            ),
        )
        .unwrap();
    let c4: u64 = session
        .add_video_clip(
            vt4,
            VideoClip::with_kind(
                0,
                "Yellow".to_string(),
                ClipKind::SolidColor {
                    rgba: [0.9, 0.9, 0.1, 1.0],
                },
                0.0,
                0.0,
                2.0,
            ),
        )
        .unwrap();
    session
        .apply_layout_preset(&[c1, c2], SplitLayout::SideBySide)
        .unwrap();
    assert!((session.find_clip(c1).unwrap().get_transform().get_tx() + 0.25).abs() < 1.0e-5);
    assert!((session.find_clip(c2).unwrap().get_transform().get_tx() - 0.25).abs() < 1.0e-5);
    session
        .apply_layout_preset(&[c1, c2], SplitLayout::TopBottom)
        .unwrap();
    assert!((session.find_clip(c1).unwrap().get_transform().get_ty() + 0.25).abs() < 1.0e-5);
    assert!((session.find_clip(c2).unwrap().get_transform().get_ty() - 0.25).abs() < 1.0e-5);
    session
        .apply_layout_preset(&[c1, c2, c3, c4], SplitLayout::Grid2x2)
        .unwrap();
    let grid: Rgba32FImage = session.render_frame_at(0.5).unwrap();
    assert!(grid.get_pixel(16, 16).0[0] > 0.8);
    assert!(grid.get_pixel(48, 16).0[2] > 0.8);
    assert!(grid.get_pixel(16, 48).0[1] > 0.8);
    assert!(grid.get_pixel(48, 48).0[0] > 0.8 && grid.get_pixel(48, 48).0[1] > 0.8);
    session
        .apply_layout_preset(&[c1, c2], SplitLayout::PipBottomRight)
        .unwrap();
    assert!((session.find_clip(c1).unwrap().get_transform().get_scale_x() - 1.0).abs() < 1.0e-5);
    assert!(session.find_clip(c2).unwrap().get_transform().get_scale_x() < 0.4);
    assert!(session.find_clip(c2).unwrap().get_transform().get_tx() > 0.2);
    assert!(session.find_clip(c2).unwrap().get_transform().get_ty() > 0.2);
    session.undo().unwrap();
    assert!((session.find_clip(c1).unwrap().get_transform().get_scale_x() - 0.5).abs() < 1.0e-5);
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[test]
fn filmstrip_and_proxy_generation_work_fast_on_real_ride_mp4() {
    let media_path: &str = "/Users/vshengbro/Movies/euv-gta-ride-20261226/ride.mp4";
    if !PathBuf::from(media_path).exists() {
        return;
    }
    let t0: Instant = Instant::now();
    let thumbs: Vec<Rgba32FImage> = VideoIo::extract_filmstrip(media_path, 5, 160, 90).unwrap();
    let strip_ms: f64 = t0.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(thumbs.len(), 5);
    for th in &thumbs {
        assert_eq!(th.dimensions(), (160, 90));
        assert!(th.as_raw().iter().all(|v: &f32| v.is_finite()));
    }
    let mut diff: f32 = 0.0;
    for (a, b) in thumbs[0].as_raw().iter().zip(thumbs[4].as_raw().iter()) {
        diff += (a - b).abs();
    }
    assert!(diff > 1.0);
    let src_short: PathBuf = env::temp_dir().join("darkroom_w3_proxy_src.mp4");
    let proxy_out: PathBuf = env::temp_dir().join("darkroom_w3_proxy_out.mp4");
    let st: ExitStatus = Command::new("ffmpeg")
        .args([
            "-y",
            "-loglevel",
            "error",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=s=640x360:r=15:d=0.6",
            "-c:v",
            "libx264",
            "-pix_fmt",
            "yuv420p",
            src_short.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert!(st.success());
    let short_thumbs: Vec<Rgba32FImage> =
        VideoIo::extract_filmstrip(src_short.to_str().unwrap(), 4, 80, 45).unwrap();
    assert_eq!(short_thumbs.len(), 4);
    assert_eq!(short_thumbs[0].dimensions(), (80, 45));
    let t_proxy: Instant = Instant::now();
    let proxy_probe: MediaProbe = VideoIo::generate_proxy(
        src_short.to_str().unwrap(),
        proxy_out.to_str().unwrap(),
        320,
    )
    .unwrap();
    let proxy_ms: f64 = t_proxy.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(proxy_probe.get_width(), 320);
    assert_eq!(proxy_probe.get_height(), 180);
    println!(
        "[W3 BENCH ride.mp4] filmstrip(5x160x90)={strip_ms:.1}ms | proxy(640->320)={proxy_ms:.1}ms"
    );
    let _: Result<(), Error> = fs::remove_file(&src_short);
    let _: Result<(), Error> = fs::remove_file(&proxy_out);
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[test]
fn filmstrip_yields_distinct_frames_when_count_exceeds_keyframe_count() {
    let media_path: &str = "/Users/vshengbro/Movies/euv-gta-ride-20261226/ride.mp4";
    if !PathBuf::from(media_path).exists() {
        return;
    }
    for count in [5_usize, 8_usize, 12_usize] {
        let thumbs: Vec<Rgba32FImage> =
            VideoIo::extract_filmstrip(media_path, count, 160, 90).unwrap();
        assert_eq!(thumbs.len(), count);
        let mut unique: usize = 0;
        for i in 0..thumbs.len() {
            let mut is_dup: bool = false;
            for j in 0..i {
                let mut diff: f32 = 0.0;
                for (a, b) in thumbs[i].as_raw().iter().zip(thumbs[j].as_raw().iter()) {
                    diff += (a - b).abs();
                }
                if diff < 1.0e-3 {
                    is_dup = true;
                    break;
                }
            }
            if !is_dup {
                unique += 1;
            }
        }
        assert_eq!(unique, count);
    }
}
