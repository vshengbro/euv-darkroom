use super::*;

#[test]
fn chroma_key_keys_green_blue_screens_suppresses_spill_chokes_feathers_and_composites() {
    let fg: Rgba32FImage = Rgba32FImage::from_fn(64, 64, |x: u32, y: u32| {
        let in_core: bool = (20..44).contains(&x) && (20..44).contains(&y);
        let in_spill_ring: bool = (16..48).contains(&x) && (16..48).contains(&y) && !in_core;
        if in_core {
            Rgba([1.0, 0.0, 0.0, 1.0])
        } else if in_spill_ring {
            Rgba([0.7, 0.85, 0.2, 1.0])
        } else {
            Rgba([0.0, 1.0, 0.0, 1.0])
        }
    });
    let keyed: Rgba32FImage = VideoEffect::ChromaKey {
        key_color: [0.0, 1.0, 0.0],
        tolerance: 0.18,
        softness: 0.10,
        spill_suppress: 1.0,
        choke_px: 0.0,
        feather_px: 0.0,
    }
    .apply(&fg);
    assert_eq!(keyed.get_pixel(4, 4).0[3], 0.0);
    assert!((keyed.get_pixel(32, 32).0[3] - 1.0).abs() < 1.0e-5);
    assert!((keyed.get_pixel(32, 32).0[0] - 1.0).abs() < 1.0e-5);
    assert!(keyed.get_pixel(32, 32).0[1].abs() < 1.0e-5);
    let spilled: [f32; 4] = keyed.get_pixel(18, 32).0;
    assert!(spilled[3] > 0.5);
    assert!(
        spilled[1] <= 0.46,
        "green spill must be suppressed, got g={:.4}",
        spilled[1]
    );
    let choked: Rgba32FImage = VideoEffect::ChromaKey {
        key_color: [0.0, 1.0, 0.0],
        tolerance: 0.18,
        softness: 0.05,
        spill_suppress: 0.8,
        choke_px: 2.0,
        feather_px: 0.0,
    }
    .apply(&fg);
    let opaque_base: usize = keyed.pixels().filter(|p: &&Rgba<f32>| p.0[3] > 0.5).count();
    let opaque_choked: usize = choked
        .pixels()
        .filter(|p: &&Rgba<f32>| p.0[3] > 0.5)
        .count();
    assert!(opaque_choked < opaque_base);
    let feathered: Rgba32FImage = VideoEffect::ChromaKey {
        key_color: [0.0, 1.0, 0.0],
        tolerance: 0.18,
        softness: 0.02,
        spill_suppress: 0.8,
        choke_px: 0.0,
        feather_px: 3.0,
    }
    .apply(&fg);
    let mid_alpha: usize = feathered
        .pixels()
        .filter(|p: &&Rgba<f32>| p.0[3] > 0.05 && p.0[3] < 0.95)
        .count();
    assert!(mid_alpha > 10);
    let blue_screen: Rgba32FImage = Rgba32FImage::from_fn(32, 32, |x: u32, _| {
        if x < 16 {
            Rgba([0.0, 0.0, 1.0, 1.0])
        } else {
            Rgba([0.9, 0.8, 0.1, 1.0])
        }
    });
    let blue_keyed: Rgba32FImage = VideoEffect::ChromaKey {
        key_color: [0.0, 0.0, 1.0],
        tolerance: 0.18,
        softness: 0.08,
        spill_suppress: 0.9,
        choke_px: 0.0,
        feather_px: 0.0,
    }
    .apply(&blue_screen);
    assert_eq!(blue_keyed.get_pixel(4, 16).0[3], 0.0);
    assert!((blue_keyed.get_pixel(24, 16).0[3] - 1.0).abs() < 1.0e-5);
    let mut session: VideoSession =
        VideoSession::new(TimelineProject::new("KeyComp".to_string(), 64, 64, 30.0));
    session.register_memory_source("fg_green".to_string(), vec![fg]);
    let vt1: u64 = session.get_project().get_video_tracks()[0].get_id();
    let vt2: u64 = session.add_video_track("FG".to_string(), false);
    let bg_clip: VideoClip = VideoClip::with_kind(
        0,
        "BlueBG".to_string(),
        ClipKind::SolidColor {
            rgba: [0.1, 0.2, 0.9, 1.0],
        },
        0.0,
        0.0,
        1.0,
    );
    let mut fg_clip: VideoClip = VideoClip::with_kind(
        0,
        "GreenFG".to_string(),
        ClipKind::MemoryFrames {
            source_id: "fg_green".to_string(),
            fps: 30.0,
        },
        0.0,
        0.0,
        1.0,
    );
    fg_clip.add_effect(VideoEffect::ChromaKey {
        key_color: [0.0, 1.0, 0.0],
        tolerance: 0.18,
        softness: 0.10,
        spill_suppress: 1.0,
        choke_px: 0.0,
        feather_px: 0.0,
    });
    session.add_video_clip(vt1, bg_clip).unwrap();
    session.add_video_clip(vt2, fg_clip).unwrap();
    let comp: Rgba32FImage = session.render_frame_at(0.0).unwrap();
    assert!(comp.get_pixel(4, 4).0[2] > 0.85 && comp.get_pixel(4, 4).0[0] < 0.15);
    assert!(comp.get_pixel(32, 32).0[0] > 0.95 && comp.get_pixel(32, 32).0[2] < 0.05);
}

#[test]
fn shot_color_match_transfers_oklab_palette_and_preserves_identity_and_alpha() {
    let cool_target: Rgba32FImage = Rgba32FImage::from_fn(48, 48, |x: u32, y: u32| {
        let u: f32 = x as f32 / 47.0;
        let v: f32 = y as f32 / 47.0;
        Rgba([0.12 + 0.15 * u, 0.25 + 0.20 * v, 0.55 + 0.30 * u, 0.8])
    });
    let warm_ref: Rgba32FImage = Rgba32FImage::from_fn(48, 48, |x: u32, y: u32| {
        let u: f32 = x as f32 / 47.0;
        let v: f32 = y as f32 / 47.0;
        Rgba([0.65 + 0.25 * u, 0.38 + 0.22 * v, 0.12 + 0.10 * v, 1.0])
    });
    let zero_str: Rgba32FImage = VideoIo::match_clip_color(&cool_target, &warm_ref, 0.0);
    for (a, b) in cool_target.as_raw().iter().zip(zero_str.as_raw().iter()) {
        assert!((a - b).abs() < 1.0e-6);
    }
    let self_match: Rgba32FImage = VideoIo::match_clip_color(&cool_target, &cool_target, 1.0);
    let mut self_err: f32 = 0.0;
    for (a, b) in cool_target.as_raw().iter().zip(self_match.as_raw().iter()) {
        self_err = self_err.max((a - b).abs());
    }
    assert!(self_err < 1.0e-4, "self_err={self_err}");
    let matched: Rgba32FImage = VideoIo::match_clip_color(&cool_target, &warm_ref, 1.0);
    let mut mean_r_in: f64 = 0.0;
    let mut mean_b_in: f64 = 0.0;
    let mut mean_r_out: f64 = 0.0;
    let mut mean_b_out: f64 = 0.0;
    for (pin, pout) in cool_target.pixels().zip(matched.pixels()) {
        assert!((pin.0[3] - pout.0[3]).abs() < 1.0e-6);
        mean_r_in += f64::from(pin.0[0]);
        mean_b_in += f64::from(pin.0[2]);
        mean_r_out += f64::from(pout.0[0]);
        mean_b_out += f64::from(pout.0[2]);
    }
    assert!(mean_r_out > mean_r_in * 2.0);
    assert!(mean_b_out < mean_b_in * 0.5);
}

#[test]
fn halation_anamorphic_streak_and_chroma_key_render_and_roundtrip_dcut() {
    let dark_with_headlight: Rgba32FImage = Rgba32FImage::from_fn(96, 48, |x: u32, y: u32| {
        if (46..50).contains(&x) && (22..26).contains(&y) {
            Rgba([3.0, 3.0, 3.0, 1.0])
        } else {
            Rgba([0.02, 0.02, 0.02, 1.0])
        }
    });
    let streaked: Rgba32FImage = VideoEffect::AnamorphicStreak {
        threshold: 0.8,
        length_px: 40.0,
        intensity: 0.9,
        tint: [0.2, 0.5, 1.0],
    }
    .apply(&dark_with_headlight);
    let left_streak: [f32; 4] = streaked.get_pixel(28, 24).0;
    let right_streak: [f32; 4] = streaked.get_pixel(68, 24).0;
    let far_vertical: [f32; 4] = streaked.get_pixel(48, 4).0;
    assert!(left_streak[2] > 0.15 && left_streak[2] > left_streak[0] * 2.0);
    assert!((left_streak[2] - right_streak[2]).abs() < 0.05);
    assert!((far_vertical[2] - 0.02).abs() < 1.0e-4);
    let mut proj: TimelineProject = TimelineProject::new("CinemaFX".to_string(), 1920, 1080, 24.0);
    let mut clip: VideoClip = VideoClip::from_video(
        proj.allocate_id(),
        "Hero".to_string(),
        "/media/hero_green.mov".to_string(),
        0.0,
        0.0,
        6.0,
    );
    clip.add_effect(VideoEffect::ChromaKey {
        key_color: [0.0, 0.95, 0.05],
        tolerance: 0.22,
        softness: 0.14,
        spill_suppress: 0.9,
        choke_px: 1.5,
        feather_px: 2.5,
    });
    clip.add_effect(VideoEffect::Halation {
        threshold: 0.75,
        radius: 14.0,
        intensity: 0.65,
        warmth: 0.88,
    });
    clip.add_effect(VideoEffect::AnamorphicStreak {
        threshold: 0.85,
        length_px: 96.0,
        intensity: 0.7,
        tint: [0.25, 0.55, 1.0],
    });
    proj.get_mut_video_tracks()[0].get_mut_clips().push(clip);
    let dcut: String = proj.to_legacy_dcut();
    assert!(dcut.contains("effect=chroma_key@"));
    assert!(dcut.contains("effect=halation@"));
    assert!(dcut.contains("effect=anamorphic_streak@"));
    let parsed: TimelineProject = TimelineProject::from_legacy_dcut(&dcut).unwrap();
    let r_fx: &[VideoEffect] = parsed.get_video_tracks()[0].get_clips()[0].get_effects();
    assert_eq!(r_fx.len(), 3);
    assert!(matches!(r_fx[0], VideoEffect::ChromaKey { .. }));
    assert!(matches!(r_fx[1], VideoEffect::Halation { .. }));
    assert!(matches!(r_fx[2], VideoEffect::AnamorphicStreak { .. }));
}

#[test]
fn delivery_presets_and_marker_chapters_export_youtube_and_ffmetadata() {
    let yt: VideoExportOptions = DeliveryPreset::YouTube4K.to_export_options();
    assert_eq!(yt.get_codec(), VideoCodec::H265);
    assert_eq!((yt.get_width(), yt.get_height()), (3840, 2160));
    assert!((yt.get_fps() - 60.0).abs() < 1.0e-5);
    assert_eq!(yt.get_bit_depth(), ExportBitDepth::Bit10);
    let reel: VideoExportOptions =
        VideoExportOptions::from_preset(DeliveryPreset::VerticalReel9x16);
    assert_eq!(reel.get_codec(), VideoCodec::H264);
    assert_eq!((reel.get_width(), reel.get_height()), (1080, 1920));
    let cinema: VideoExportOptions = DeliveryPreset::CinemaProRes.to_export_options();
    assert_eq!(cinema.get_codec(), VideoCodec::ProRes);
    assert!((cinema.get_fps() - 24.0).abs() < 1.0e-5);
    assert_eq!(cinema.get_bit_depth(), ExportBitDepth::Bit10);
    let web: VideoExportOptions = DeliveryPreset::WebFast1080p.to_export_options();
    assert_eq!(web.get_codec(), VideoCodec::H264);
    assert_eq!((web.get_width(), web.get_height()), (1920, 1080));
    assert_eq!(web.get_preset(), EncodePreset::Veryfast);
    let mut proj: TimelineProject = TimelineProject::new("Chapters".to_string(), 1920, 1080, 30.0);
    let m1: u64 = proj.allocate_id();
    let m2: u64 = proj.allocate_id();
    let m3: u64 = proj.allocate_id();
    proj.get_mut_markers().push(TimelineMarker::new(
        m2,
        75.0,
        "Color = Grading; #1".to_string(),
    ));
    proj.get_mut_markers()
        .push(TimelineMarker::new(m1, 0.0, "Intro".to_string()));
    proj.get_mut_markers()
        .push(TimelineMarker::new(m3, 185.0, "Outro".to_string()));
    let yt_chapters: String = proj.export_chapters_text();
    assert_eq!(
        yt_chapters,
        "00:00 Intro\n01:15 Color = Grading; #1\n03:05 Outro\n"
    );
    let ffmeta: String = proj.export_ffmpeg_chapters_metadata();
    assert!(ffmeta.starts_with(";FFMETADATA1\n"));
    assert!(ffmeta.contains("[CHAPTER]\nTIMEBASE=1/1000\nSTART=0\nEND=75000\ntitle=Intro\n"));
    assert!(ffmeta.contains("START=75000\nEND=185000\ntitle=Color \\= Grading\\; \\#1\n"));
    let m4: u64 = proj.allocate_id();
    proj.get_mut_markers()
        .push(TimelineMarker::new(m4, 3661.0, "Encore".to_string()));
    let long_chapters: String = proj.export_chapters_text();
    assert!(long_chapters.contains("00:00:00 Intro\n"));
    assert!(long_chapters.contains("01:01:01 Encore\n"));
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[test]
fn ride_mp4_1080p_wave5_chroma_match_halation_and_anamorphic_benchmarks() {
    let media_path: &str = "/Users/vshengbro/Movies/euv-gta-ride-20261226/ride.mp4";
    if !PathBuf::from(media_path).exists() {
        return;
    }
    let frame_a: Rgba32FImage =
        VideoIo::decode_frame_from_file(media_path, 2.0, Some((1920, 1080))).unwrap();
    let frame_b: Rgba32FImage =
        VideoIo::decode_frame_from_file(media_path, 8.0, Some((1920, 1080))).unwrap();
    let t_ck: Instant = Instant::now();
    let out_ck: Rgba32FImage = VideoEffect::ChromaKey {
        key_color: [0.0, 1.0, 0.0],
        tolerance: 0.18,
        softness: 0.10,
        spill_suppress: 0.85,
        choke_px: 1.0,
        feather_px: 2.0,
    }
    .apply(&frame_a);
    let ck_ms: f64 = t_ck.elapsed().as_secs_f64() * 1000.0;
    let t_cm: Instant = Instant::now();
    let out_cm: Rgba32FImage = VideoIo::match_clip_color(&frame_a, &frame_b, 0.8);
    let cm_ms: f64 = t_cm.elapsed().as_secs_f64() * 1000.0;
    let t_hal: Instant = Instant::now();
    let out_hal: Rgba32FImage = VideoEffect::Halation {
        threshold: 0.75,
        radius: 12.0,
        intensity: 0.5,
        warmth: 0.85,
    }
    .apply(&frame_a);
    let hal_ms: f64 = t_hal.elapsed().as_secs_f64() * 1000.0;
    let t_ana: Instant = Instant::now();
    let out_ana: Rgba32FImage = VideoEffect::AnamorphicStreak {
        threshold: 0.75,
        length_px: 96.0,
        intensity: 0.7,
        tint: [0.25, 0.55, 1.0],
    }
    .apply(&frame_a);
    let ana_ms: f64 = t_ana.elapsed().as_secs_f64() * 1000.0;
    for img in [&out_ck, &out_cm, &out_hal, &out_ana] {
        assert_eq!(img.dimensions(), (1920, 1080));
        assert!(img.as_raw().iter().all(|v: &f32| v.is_finite()));
    }
    println!(
        "[W5 BENCH ride.mp4 1080p] ChromaKey={ck_ms:.2}ms ({:.1}fps) | ShotMatch={cm_ms:.2}ms ({:.1}fps) | Halation={hal_ms:.2}ms ({:.1}fps) | Anamorphic={ana_ms:.2}ms ({:.1}fps)",
        1000.0 / ck_ms.max(0.001),
        1000.0 / cm_ms.max(0.001),
        1000.0 / hal_ms.max(0.001),
        1000.0 / ana_ms.max(0.001),
    );
}

#[test]
fn ffmpeg_chapters_handles_non_finite_and_huge_timestamps_without_overflow_or_inversion() {
    let mut solo: TimelineProject = TimelineProject::new("SoloInf".to_string(), 1920, 1080, 30.0);
    let sid: u64 = solo.allocate_id();
    solo.get_mut_markers().push(TimelineMarker::new(
        sid,
        f64::INFINITY,
        "InfMarker".to_string(),
    ));
    let solo_meta: String = solo.export_ffmpeg_chapters_metadata();
    let mut solo_starts: Vec<u64> = Vec::new();
    let mut solo_ends: Vec<u64> = Vec::new();
    for line in solo_meta.lines() {
        if let Some(rest) = line.strip_prefix("START=") {
            solo_starts.push(rest.parse::<u64>().unwrap());
        } else if let Some(rest) = line.strip_prefix("END=") {
            solo_ends.push(rest.parse::<u64>().unwrap());
        }
    }
    assert_eq!(solo_starts.len(), 1);
    assert_eq!(solo_ends.len(), 1);
    assert!(solo_ends[0] >= solo_starts[0]);
    let mut proj: TimelineProject =
        TimelineProject::new("Adversarial".to_string(), 1920, 1080, 30.0);
    let specs: [(f64, f64, &str); 5] = [
        (f64::INFINITY, f64::INFINITY, "InfDur"),
        (f64::NAN, f64::NAN, "NanMarker"),
        (1.0e20, 1.0e20, "HugeMarker"),
        (-5.0, -10.0, "NegMarker"),
        (12.5, 0.0, "NormalMarker"),
    ];
    for &(t, dur, name) in &specs {
        let id: u64 = proj.allocate_id();
        let mut m: TimelineMarker = TimelineMarker::new(id, t, name.to_string());
        m.set_duration_sec(dur);
        proj.get_mut_markers().push(m);
    }
    let text_chapters: String = proj.export_chapters_text();
    assert_eq!(text_chapters.lines().count(), 5);
    let ffmeta: String = proj.export_ffmpeg_chapters_metadata();
    let mut starts: Vec<u64> = Vec::new();
    let mut ends: Vec<u64> = Vec::new();
    for line in ffmeta.lines() {
        if let Some(rest) = line.strip_prefix("START=") {
            starts.push(rest.parse::<u64>().unwrap());
        } else if let Some(rest) = line.strip_prefix("END=") {
            ends.push(rest.parse::<u64>().unwrap());
        }
    }
    assert_eq!(starts.len(), 5);
    assert_eq!(ends.len(), 5);
    for (&s, &e) in starts.iter().zip(ends.iter()) {
        assert!(e >= s, "END {e} < START {s}");
    }
}

#[test]
fn shot_color_match_preserves_scene_referred_hdr_self_match_without_sdr_clipping() {
    let hdr: Rgba32FImage = Rgba32FImage::from_fn(32, 32, |x: u32, y: u32| {
        let u: f32 = x as f32 / 31.0;
        let v: f32 = y as f32 / 31.0;
        Rgba([0.2 + 3.8 * u, 0.2 + 3.0 * v, 0.2 + 2.2 * u * v, 1.0])
    });
    let matched_full: Rgba32FImage = VideoIo::match_clip_color(&hdr, &hdr, 1.0);
    let matched_half: Rgba32FImage = VideoIo::match_clip_color(&hdr, &hdr, 0.5);
    let mut max_err_full: f32 = 0.0;
    let mut max_err_half: f32 = 0.0;
    for ((&a, &b), &c) in hdr
        .as_raw()
        .iter()
        .zip(matched_full.as_raw().iter())
        .zip(matched_half.as_raw().iter())
    {
        assert!(b.is_finite() && c.is_finite());
        max_err_full = max_err_full.max((a - b).abs());
        max_err_half = max_err_half.max((a - c).abs());
    }
    assert!(max_err_full < 1.0e-3, "max_err_full={max_err_full}");
    assert!(max_err_half < 1.0e-3, "max_err_half={max_err_half}");
    let bright_hdr: Rgba32FImage = Rgba32FImage::from_fn(16, 16, |x: u32, y: u32| {
        let u: f32 = x as f32 / 15.0;
        let v: f32 = y as f32 / 15.0;
        Rgba([0.1 + 9.9 * u, 0.1 + 6.4 * v, 0.1 + 3.9 * u, 1.0])
    });
    let bright_match: Rgba32FImage = VideoIo::match_clip_color(&bright_hdr, &bright_hdr, 1.0);
    let mut bright_err: f32 = 0.0;
    for (&a, &b) in bright_hdr.as_raw().iter().zip(bright_match.as_raw().iter()) {
        assert!(b.is_finite());
        bright_err = bright_err.max((a - b).abs());
    }
    assert!(bright_err < 1.0e-3, "bright_err={bright_err}");
    let extreme: Rgba32FImage = Rgba32FImage::from_pixel(8, 8, Rgba([3.0e38, 1.0e38, 0.5, 1.0]));
    let extreme_out: Rgba32FImage = VideoIo::match_clip_color(&extreme, &extreme, 1.0);
    assert!(extreme_out.as_raw().iter().all(|v: &f32| v.is_finite()));
}
