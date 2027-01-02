use super::*;

#[test]
fn timeline_editing_split_trim_ripple_undo_redo_and_dvid_roundtrip() {
    let mut session: VideoSession =
        VideoSession::new(TimelineProject::new("Edit".to_string(), 64, 36, 30.0));
    assert!(!session.is_dirty());
    let track1: u64 = session.get_project().get_video_tracks()[0].get_id();
    let clip: VideoClip = VideoClip::with_kind(
        0,
        "Red".to_string(),
        ClipKind::SolidColor {
            rgba: [0.8, 0.1, 0.1, 1.0],
        },
        0.0,
        0.0,
        4.0,
    );
    let cid: u64 = session.add_video_clip(track1, clip).unwrap();
    assert!(session.is_dirty());
    let (left_id, right_id): (u64, u64) = session.split_clip_at(cid, 1.5).unwrap();
    assert_eq!(left_id, cid);
    assert_ne!(right_id, cid);
    assert_eq!(
        session.get_project().get_video_tracks()[0]
            .get_clips()
            .len(),
        2
    );
    session.trim_clip(right_id, 1.5, 3.5, 2.0).unwrap();
    assert!((session.find_clip(right_id).unwrap().timeline_duration_sec() - 1.0).abs() < 1.0e-5);
    session.remove_clip(left_id, true).unwrap();
    assert_eq!(
        session.get_project().get_video_tracks()[0]
            .get_clips()
            .len(),
        1
    );
    assert!(
        session
            .find_clip(right_id)
            .unwrap()
            .get_timeline_start_sec()
            .abs()
            < 1.0e-5
    );
    session.undo().unwrap();
    assert_eq!(
        session.get_project().get_video_tracks()[0]
            .get_clips()
            .len(),
        2
    );
    session.redo().unwrap();
    assert_eq!(
        session.get_project().get_video_tracks()[0]
            .get_clips()
            .len(),
        1
    );
    let json: String = session.get_project().to_json().unwrap();
    let loaded: TimelineProject = TimelineProject::from_json(&json).unwrap();
    assert_eq!(&loaded, session.get_project());
    session.mark_saved();
    assert!(!session.is_dirty());
}

#[test]
fn legacy_dcut_imports_cleanly_into_timeline_project() {
    let dcut: &str = "source=/tmp/demo.mp4\nstart=1.5\nend=6.5\nplayhead=2.5\nmute=1\nvolume=75\nfade_in=250\nfade_out=500\neffect=warm\nstrength=80\n";
    let project: TimelineProject = TimelineProject::from_legacy_dcut(dcut).unwrap();
    let clip: &VideoClip = &project.get_video_tracks()[0].get_clips()[0];
    assert!(clip.get_muted());
    assert!((clip.get_volume() - 0.75).abs() < 1.0e-4);
    assert!((clip.get_fade_in_sec() - 0.25).abs() < 1.0e-4);
    assert!((clip.get_grade().get_adjustments().get_temperature() - 0.28).abs() < 1.0e-4);
    assert!((project.get_playhead_sec() - 1.0).abs() < 1.0e-4);
}

#[test]
fn chromakey_greenscreen_and_video_ps_compositing_work_accurately() {
    let mut session: VideoSession =
        VideoSession::new(TimelineProject::new("Key".to_string(), 48, 32, 24.0));
    let bg_track: u64 = session.get_project().get_video_tracks()[0].get_id();
    let fg_track: u64 = session.add_video_track("Foreground".to_string(), false);
    let adj_track: u64 = session.add_video_track("Grade".to_string(), true);
    let fg_img: Rgba32FImage = Rgba32FImage::from_fn(48, 32, |x: u32, _y: u32| {
        if x < 24 {
            Rgba([0.0, 0.85, 0.0, 1.0])
        } else {
            Rgba([0.8, 0.2, 0.15, 1.0])
        }
    });
    session.register_memory_source("fg".to_string(), vec![fg_img]);
    session
        .add_video_clip(
            bg_track,
            VideoClip::with_kind(
                0,
                "BlueBG".to_string(),
                ClipKind::SolidColor {
                    rgba: [0.05, 0.1, 0.9, 1.0],
                },
                0.0,
                0.0,
                2.0,
            ),
        )
        .unwrap();
    let mut fg_clip: VideoClip = VideoClip::with_kind(
        0,
        "GreenSubject".to_string(),
        ClipKind::MemoryFrames {
            source_id: "fg".to_string(),
            fps: 24.0,
        },
        0.0,
        0.0,
        2.0,
    );
    fg_clip.get_mut_masks().push(VideoMask::new(
        10,
        MaskShape::ChromaKey {
            key_rgb: [0.0, 0.85, 0.0],
            tolerance: 0.12,
            softness: 0.06,
            spill_suppress: 0.7,
        },
        true,
    ));
    session.add_video_clip(fg_track, fg_clip).unwrap();
    let mut adj_clip: VideoClip = VideoClip::with_kind(
        0,
        "ExposureBoost".to_string(),
        ClipKind::SolidColor { rgba: [0.0; 4] },
        0.0,
        0.0,
        2.0,
    );
    adj_clip
        .get_mut_grade()
        .get_mut_adjustments()
        .set_exposure(0.5);
    session.add_video_clip(adj_track, adj_clip).unwrap();
    let frame: Rgba32FImage = session.render_frame_at(0.5).unwrap();
    let left: [f32; 4] = frame.get_pixel(8, 16).0;
    let right: [f32; 4] = frame.get_pixel(36, 16).0;
    assert!(
        left[2] > left[1] * 2.0,
        "green screen left should show blue BG: {left:?}"
    );
    assert!(
        right[0] > right[2] * 2.0,
        "red subject right should stay opaque and boosted: {right:?}"
    );
    let scopes: ImageScopes = session.scopes_at(0.5).unwrap();
    assert!(!scopes.get_histograms()[3].is_empty());
}

#[test]
fn transitions_animated_masks_titles_and_video_denoise_render_cleanly() {
    let mut session: VideoSession =
        VideoSession::new(TimelineProject::new("FX".to_string(), 64, 48, 20.0));
    let t1: u64 = session.get_project().get_video_tracks()[0].get_id();
    let t2: u64 = session.add_video_track("Title".to_string(), false);
    let mut frames: Vec<Rgba32FImage> = Vec::new();
    for k in 0..5 {
        let img: Rgba32FImage = Rgba32FImage::from_fn(64, 48, |x: u32, y: u32| {
            let n: f32 = if (x + y + k).is_multiple_of(2) {
                0.04
            } else {
                -0.04
            };
            Rgba([0.3 + n, 0.3 + n, 0.3 + n, 1.0])
        });
        frames.push(img);
    }
    session.register_memory_source("seq".to_string(), frames);
    let mut clip: VideoClip = VideoClip::with_kind(
        0,
        "Noisy".to_string(),
        ClipKind::MemoryFrames {
            source_id: "seq".to_string(),
            fps: 20.0,
        },
        0.0,
        0.0,
        1.0,
    );
    let mut trans: ClipTransition = ClipTransition::default();
    trans
        .set_kind(TransitionKind::WipeLeft)
        .set_duration_sec(0.4);
    clip.set_transition_in(trans);
    let mut denoise_profile: DenoiseProfile = DenoiseProfile::default();
    denoise_profile
        .set_method(DenoiseMethod::GuidedFilter)
        .set_luma_strength(0.5)
        .set_chroma_strength(0.5)
        .set_radius(2);
    clip.get_mut_grade()
        .set_temporal_denoise(0.8)
        .set_denoise(Some(denoise_profile));
    let mut mask: VideoMask = VideoMask::new(
        20,
        MaskShape::Rectangle {
            x: 0.2,
            y: 0.2,
            width: 0.3,
            height: 0.3,
            corner_radius: 0.02,
        },
        false,
    );
    let mut k0: MaskKeyframe = MaskKeyframe::default();
    k0.set_time_sec(0.0).set_interp(KeyframeInterp::Smooth);
    mask.set_keyframe(k0);
    let mut k1: MaskKeyframe = MaskKeyframe::default();
    k1.set_time_sec(1.0)
        .set_tx(0.4)
        .set_interp(KeyframeInterp::Smooth);
    mask.set_keyframe(k1);
    clip.get_mut_masks().push(mask);
    session.add_video_clip(t1, clip).unwrap();
    let mut style: TextStyle = TextStyle::default();
    style.set_text("DARKROOM".to_string()).set_font_size(14);
    session
        .add_video_clip(
            t2,
            VideoClip::with_kind(
                0,
                "Title".to_string(),
                ClipKind::TextOverlay(style),
                0.0,
                0.0,
                1.0,
            ),
        )
        .unwrap();
    let f_early: Rgba32FImage = session.render_frame_at(0.1).unwrap();
    let f_mid: Rgba32FImage = session.render_frame_at(0.5).unwrap();
    assert!(f_early.get_pixel(60, 8).0[0] < 0.05);
    assert!(f_mid.get_pixel(60, 8).0[0] > 0.15);
    let pngs: Vec<Vec<u8>> =
        VideoIo::render_png_sequence(&mut session, VideoExportOptions::default().set_fps(4.0))
            .unwrap();
    assert_eq!(pngs.len(), 4);
    assert_eq!(&pngs[0][..4], b"\x89PNG");
}

#[test]
fn ncc_planar_tracker_and_stabilizer_follow_moving_target() {
    let mut frames: Vec<Rgba32FImage> = Vec::new();
    for k in 0..4 {
        let shift_x: f32 = k as f32 * 3.0;
        let shift_y: f32 = -(k as f32);
        let img: Rgba32FImage = Rgba32FImage::from_fn(96, 64, |x: u32, y: u32| {
            let dx: f32 = x as f32 - (36.0 + shift_x);
            let dy: f32 = y as f32 - (32.0 + shift_y);
            let r2: f32 = dx * dx + dy * dy;
            let v: f32 = 0.1 + 0.8 * (-r2 / 24.0).exp();
            Rgba([v, v, v, 1.0])
        });
        frames.push(img);
    }
    let mut patch: TrackPatch = TrackPatch::default();
    patch
        .set_x(24.0 / 96.0)
        .set_y(20.0 / 64.0)
        .set_width(24.0 / 96.0)
        .set_height(24.0 / 64.0)
        .set_search_radius(8);
    let points: Vec<TrackPoint> = VideoTracker::track_sequence(&frames, 24.0, 0.0, &patch).unwrap();
    assert_eq!(points.len(), 4);
    let last_dx_px: f32 = points[3].get_dx() * 96.0;
    let last_dy_px: f32 = points[3].get_dy() * 64.0;
    assert!(
        (last_dx_px - 9.0).abs() < 0.75,
        "tracked dx={last_dx_px} expected 9.0"
    );
    assert!(
        (last_dy_px + 3.0).abs() < 0.75,
        "tracked dy={last_dy_px} expected -3.0"
    );
    let keys: Vec<MaskKeyframe> = VideoTracker::to_mask_keyframes(&points);
    assert_eq!(keys.len(), 4);
    let stabilized: Vec<Rgba32FImage> = VideoTracker::stabilize_sequence(&frames, 2, 8).unwrap();
    assert_eq!(stabilized.len(), 4);
}

#[cfg(all(
    any(target_os = "macos", target_os = "windows", target_os = "linux"),
    not(target_env = "ohos")
))]
#[test]
fn desktop_ffmpeg_exports_probed_mp4_and_decodes_frame() {
    let mut session: VideoSession =
        VideoSession::new(TimelineProject::new("MP4".to_string(), 64, 48, 12.0));
    let t1: u64 = session.get_project().get_video_tracks()[0].get_id();
    session
        .add_video_clip(
            t1,
            VideoClip::with_kind(
                0,
                "Gold".to_string(),
                ClipKind::SolidColor {
                    rgba: [0.9, 0.65, 0.1, 1.0],
                },
                0.0,
                0.0,
                0.5,
            ),
        )
        .unwrap();
    let out_path: PathBuf = env::temp_dir().join("darkroom_video_test_export.mp4");
    let path_str: &str = out_path.to_str().unwrap();
    let mut opts: VideoExportOptions = VideoExportOptions::default();
    opts.set_codec(VideoCodec::H264).set_crf(20);
    let exported: usize = VideoIo::export_to_file(&mut session, path_str, &opts).unwrap();
    assert_eq!(exported, 6);
    let probe: MediaProbe = VideoIo::probe_file(path_str).unwrap();
    assert_eq!((probe.get_width(), probe.get_height()), (64, 48));
    let decoded: Rgba32FImage =
        VideoIo::decode_frame_from_file(path_str, 0.1, Some((64, 48))).unwrap();
    let px: [f32; 4] = decoded.get_pixel(32, 24).0;
    assert!(px[0] > px[1] && px[1] > px[2]);
    let _: Result<(), Error> = fs::remove_file(&out_path);
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[test]
fn desktop_ffmpeg_export_preserves_video_audio_and_mixes_audio_tracks() {
    let src_path: PathBuf = env::temp_dir().join("darkroom_video_audio_src.mp4");
    let out_path: PathBuf = env::temp_dir().join("darkroom_video_audio_out.mp4");
    let src_str: &str = src_path.to_str().unwrap();
    let out_str: &str = out_path.to_str().unwrap();
    let status: ExitStatus = Command::new("ffmpeg")
        .args([
            "-y",
            "-loglevel",
            "error",
            "-f",
            "lavfi",
            "-i",
            "color=c=blue:s=64x48:r=12:d=0.6",
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=440:sample_rate=44100:duration=0.6",
            "-c:v",
            "libx264",
            "-pix_fmt",
            "yuv420p",
            "-c:a",
            "aac",
            src_str,
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let src_probe: MediaProbe = VideoIo::probe_file(src_str).unwrap();
    assert!(src_probe.get_has_audio());
    let mut session: VideoSession =
        VideoSession::new(TimelineProject::new("AV".to_string(), 64, 48, 12.0));
    let t1: u64 = session.get_project().get_video_tracks()[0].get_id();
    let mut clip: VideoClip = VideoClip::with_kind(
        0,
        "ClipAV".to_string(),
        ClipKind::VideoFile {
            path: src_str.to_string(),
        },
        0.0,
        0.0,
        0.5,
    );
    clip.set_fade_in_sec(0.05).set_fade_out_sec(0.05);
    session.add_video_clip(t1, clip).unwrap();
    let mut opts: VideoExportOptions = VideoExportOptions::default();
    opts.set_codec(VideoCodec::H264)
        .set_crf(22)
        .set_include_audio(true);
    let frames: usize = VideoIo::export_to_file(&mut session, out_str, &opts).unwrap();
    assert_eq!(frames, 6);
    let out_probe: MediaProbe = VideoIo::probe_file(out_str).unwrap();
    assert!(out_probe.get_has_audio());
    let wav_path: PathBuf = env::temp_dir().join("darkroom_video_bgm.wav");
    let wav_str: &str = wav_path.to_str().unwrap();
    let wav_status: ExitStatus = Command::new("ffmpeg")
        .args([
            "-y",
            "-loglevel",
            "error",
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=523:sample_rate=44100:duration=0.6",
            wav_str,
        ])
        .status()
        .unwrap();
    assert!(wav_status.success());
    let wav_probe: MediaProbe = VideoIo::probe_file(wav_str).unwrap();
    assert!(wav_probe.get_has_audio());
    let at_id: u64 = session.add_audio_track("Music".to_string());
    let aclip: AudioClip =
        AudioClip::from_file(0, "Tone".to_string(), wav_str.to_string(), 0.0, 0.0, 0.5);
    session.add_audio_clip(at_id, aclip).unwrap();
    let mix_path: PathBuf = env::temp_dir().join("darkroom_video_mixed_out.mp4");
    let mix_str: &str = mix_path.to_str().unwrap();
    let mixed_frames: usize = VideoIo::export_to_file(&mut session, mix_str, &opts).unwrap();
    assert_eq!(mixed_frames, 6);
    assert!(VideoIo::probe_file(mix_str).unwrap().get_has_audio());
    let _: Result<(), Error> = fs::remove_file(&src_path);
    let _: Result<(), Error> = fs::remove_file(&out_path);
    let _: Result<(), Error> = fs::remove_file(&wav_path);
    let _: Result<(), Error> = fs::remove_file(&mix_path);
}

#[test]
fn frame_cache_keys_by_dimensions_and_enforces_byte_budget() {
    let mut cache: FrameCache = FrameCache::with_budget(16, 4096);
    let small: Arc<Rgba32FImage> =
        Arc::new(Rgba32FImage::from_pixel(8, 8, Rgba([0.2, 0.3, 0.4, 1.0])));
    let wide: Arc<Rgba32FImage> =
        Arc::new(Rgba32FImage::from_pixel(16, 8, Rgba([0.8, 0.1, 0.1, 1.0])));
    cache.insert("clip.mp4".to_string(), 5, Arc::clone(&small));
    cache.insert("clip.mp4".to_string(), 5, Arc::clone(&wide));
    let hit_small: Arc<Rgba32FImage> = cache.get("clip.mp4", 5, 8, 8).unwrap();
    let hit_wide: Arc<Rgba32FImage> = cache.get("clip.mp4", 5, 16, 8).unwrap();
    assert_eq!(hit_small.dimensions(), (8, 8));
    assert_eq!(hit_wide.dimensions(), (16, 8));
    assert!(cache.get("clip.mp4", 5, 32, 8).is_none());
    let big_a: Arc<Rgba32FImage> =
        Arc::new(Rgba32FImage::from_pixel(16, 16, Rgba([0.5, 0.5, 0.5, 1.0])));
    cache.insert("other.mp4".to_string(), 1, big_a);
    assert!(cache.get_used_bytes() <= 4096);
    assert_eq!(cache.len(), 1);
}

#[test]
fn locked_video_track_blocks_all_clip_mutations_until_unlocked() {
    let mut session: VideoSession =
        VideoSession::new(TimelineProject::new("Lock".to_string(), 32, 32, 24.0));
    let tid: u64 = session.get_project().get_video_tracks()[0].get_id();
    let cid: u64 = session
        .add_video_clip(
            tid,
            VideoClip::with_kind(
                0,
                "Clip".to_string(),
                ClipKind::SolidColor {
                    rgba: [0.4, 0.4, 0.4, 1.0],
                },
                0.0,
                0.0,
                4.0,
            ),
        )
        .unwrap();
    session
        .mutate_video_track(tid, |t: &mut VideoTrack| {
            t.set_locked(true);
        })
        .unwrap();
    assert!(
        session
            .add_video_clip(
                tid,
                VideoClip::with_kind(
                    0,
                    "Blocked".to_string(),
                    ClipKind::SolidColor {
                        rgba: [0.1, 0.1, 0.1, 1.0],
                    },
                    4.0,
                    0.0,
                    1.0,
                ),
            )
            .is_err()
    );
    assert!(session.split_clip_at(cid, 2.0).is_err());
    assert!(session.trim_clip(cid, 0.5, 3.5, 1.0).is_err());
    assert!(session.remove_clip(cid, false).is_err());
    assert!(
        session
            .mutate_clip(cid, |c: &mut VideoClip| {
                c.set_opacity(0.5);
            })
            .is_err()
    );
    session
        .mutate_video_track(tid, |t: &mut VideoTrack| {
            t.set_locked(false);
        })
        .unwrap();
    assert!(session.split_clip_at(cid, 2.0).is_ok());
}

#[test]
fn split_clip_separates_head_tail_transitions_fades_and_mask_keyframes() {
    let mut session: VideoSession =
        VideoSession::new(TimelineProject::new("Split".to_string(), 32, 32, 24.0));
    let tid: u64 = session.get_project().get_video_tracks()[0].get_id();
    let mut clip: VideoClip = VideoClip::with_kind(
        0,
        "Clip".to_string(),
        ClipKind::SolidColor {
            rgba: [0.5, 0.5, 0.5, 1.0],
        },
        0.0,
        0.0,
        4.0,
    );
    let mut t_in: ClipTransition = ClipTransition::default();
    t_in.set_kind(TransitionKind::Crossfade)
        .set_duration_sec(0.5);
    let mut t_out: ClipTransition = ClipTransition::default();
    t_out
        .set_kind(TransitionKind::FadeBlack)
        .set_duration_sec(0.5);
    clip.set_transition_in(t_in)
        .set_transition_out(t_out)
        .set_fade_in_sec(0.3)
        .set_fade_out_sec(0.4);
    let mut mask: VideoMask = VideoMask::new(
        10,
        MaskShape::Rectangle {
            x: 0.2,
            y: 0.2,
            width: 0.4,
            height: 0.4,
            corner_radius: 0.0,
        },
        true,
    );
    let mut k0: MaskKeyframe = MaskKeyframe::default();
    k0.set_time_sec(0.0).set_tx(0.0);
    let mut k1: MaskKeyframe = MaskKeyframe::default();
    k1.set_time_sec(4.0).set_tx(0.8);
    mask.set_keyframe(k0);
    mask.set_keyframe(k1);
    clip.get_mut_masks().push(mask);
    let cid: u64 = session.add_video_clip(tid, clip).unwrap();
    let (left_id, right_id): (u64, u64) = session.split_clip_at(cid, 2.0).unwrap();
    let left: &VideoClip = session.find_clip(left_id).unwrap();
    let right: &VideoClip = session.find_clip(right_id).unwrap();
    assert_eq!(
        left.get_transition_in().get_kind(),
        TransitionKind::Crossfade
    );
    assert_eq!(left.get_transition_out().get_kind(), TransitionKind::None);
    assert!((left.get_fade_in_sec() - 0.3).abs() < 1.0e-5);
    assert!(left.get_fade_out_sec().abs() < 1.0e-5);
    assert_eq!(right.get_transition_in().get_kind(), TransitionKind::None);
    assert_eq!(
        right.get_transition_out().get_kind(),
        TransitionKind::FadeBlack
    );
    assert!(right.get_fade_in_sec().abs() < 1.0e-5);
    assert!((right.get_fade_out_sec() - 0.4).abs() < 1.0e-5);
    let lk: &[MaskKeyframe] = left.get_masks()[0].get_keyframes();
    let rk: &[MaskKeyframe] = right.get_masks()[0].get_keyframes();
    assert!(
        lk.iter()
            .all(|k: &MaskKeyframe| k.get_time_sec() <= 2.0 + 1.0e-6)
    );
    assert!(
        rk.iter()
            .all(|k: &MaskKeyframe| k.get_time_sec() >= 2.0 - 1.0e-6)
    );
    assert!((lk.last().unwrap().get_tx() - 0.4).abs() < 1.0e-4);
    assert!((rk.first().unwrap().get_tx() - 0.4).abs() < 1.0e-4);
}

#[test]
fn adjustment_blend_text_stroke_fade_white_alpha_mask_3pass_and_lut_cache_work() {
    let mut session: VideoSession =
        VideoSession::new(TimelineProject::new("RenderP0".to_string(), 64, 48, 24.0));
    let t1: u64 = session.get_project().get_video_tracks()[0].get_id();
    let adj_tid: u64 = session.add_video_track("Adj".to_string(), true);
    session
        .add_video_clip(
            t1,
            VideoClip::with_kind(
                0,
                "Base".to_string(),
                ClipKind::SolidColor {
                    rgba: [0.5, 0.5, 0.5, 1.0],
                },
                0.0,
                0.0,
                2.0,
            ),
        )
        .unwrap();
    let mut adj: VideoClip = VideoClip::with_kind(
        0,
        "DiffGrade".to_string(),
        ClipKind::SolidColor { rgba: [0.0; 4] },
        0.0,
        0.0,
        2.0,
    );
    adj.set_blend(BlendMode::Difference);
    adj.get_mut_grade().get_mut_adjustments().set_exposure(1.0);
    let cube: &str = "LUT_3D_SIZE 2\n0 0 0\n1 0 0\n0 1 0\n1 1 0\n0 0 1\n1 0 1\n0 1 1\n1 1 1\n";
    adj.get_mut_grade().set_lut_cube(Some(cube.to_string()));
    session.add_video_clip(adj_tid, adj).unwrap();
    let frame_a: Rgba32FImage = session.render_frame_at(0.5).unwrap();
    assert_eq!(session.get_lut_cache().len(), 1);
    let frame_b: Rgba32FImage = session.render_frame_at(1.0).unwrap();
    assert_eq!(session.get_lut_cache().len(), 1);
    assert!((frame_a.get_pixel(16, 16).0[0] - 0.5).abs() < 0.05);
    assert!((frame_b.get_pixel(16, 16).0[0] - 0.5).abs() < 0.05);

    let mut text_sess_no_stroke: VideoSession =
        VideoSession::new(TimelineProject::new("T0".to_string(), 64, 48, 24.0));
    let tt0: u64 = text_sess_no_stroke.get_project().get_video_tracks()[0].get_id();
    let mut style0: TextStyle = TextStyle::default();
    style0
        .set_text("I".to_string())
        .set_font_size(14)
        .set_color([1.0, 1.0, 1.0, 1.0])
        .set_bg_color([0.0, 0.0, 0.0, 0.0])
        .set_pos_x(0.5)
        .set_pos_y(0.5)
        .set_stroke_px(0);
    text_sess_no_stroke
        .add_video_clip(
            tt0,
            VideoClip::with_kind(
                0,
                "T".to_string(),
                ClipKind::TextOverlay(style0),
                0.0,
                0.0,
                1.0,
            ),
        )
        .unwrap();
    let mut text_sess_stroke: VideoSession =
        VideoSession::new(TimelineProject::new("T2".to_string(), 64, 48, 24.0));
    let tt2: u64 = text_sess_stroke.get_project().get_video_tracks()[0].get_id();
    let mut style2: TextStyle = TextStyle::default();
    style2
        .set_text("I".to_string())
        .set_font_size(14)
        .set_color([1.0, 1.0, 1.0, 1.0])
        .set_bg_color([0.0, 0.0, 0.0, 0.0])
        .set_pos_x(0.5)
        .set_pos_y(0.5)
        .set_stroke_px(2);
    text_sess_stroke
        .add_video_clip(
            tt2,
            VideoClip::with_kind(
                0,
                "T".to_string(),
                ClipKind::TextOverlay(style2),
                0.0,
                0.0,
                1.0,
            ),
        )
        .unwrap();
    let mut blue_bg_sess: VideoSession =
        VideoSession::new(TimelineProject::new("TB".to_string(), 64, 48, 24.0));
    let tb0: u64 = blue_bg_sess.get_project().get_video_tracks()[0].get_id();
    let tb1: u64 = blue_bg_sess.add_video_track("Overlay".to_string(), false);
    blue_bg_sess
        .add_video_clip(
            tb0,
            VideoClip::with_kind(
                0,
                "BG".to_string(),
                ClipKind::SolidColor {
                    rgba: [0.0, 0.0, 0.8, 1.0],
                },
                0.0,
                0.0,
                1.0,
            ),
        )
        .unwrap();
    let mut style_s: TextStyle = TextStyle::default();
    style_s
        .set_text("I".to_string())
        .set_font_size(14)
        .set_color([1.0, 1.0, 1.0, 1.0])
        .set_bg_color([0.0, 0.0, 0.0, 0.0])
        .set_pos_x(0.5)
        .set_pos_y(0.5)
        .set_stroke_px(2);
    blue_bg_sess
        .add_video_clip(
            tb1,
            VideoClip::with_kind(
                0,
                "TS".to_string(),
                ClipKind::TextOverlay(style_s),
                0.0,
                0.0,
                1.0,
            ),
        )
        .unwrap();
    let frame_blue: Rgba32FImage = blue_bg_sess.render_frame_at(0.2).unwrap();
    let dark_outline_pixels: usize = frame_blue
        .pixels()
        .filter(|p: &&Rgba<f32>| p.0[0] < 0.05 && p.0[1] < 0.05 && p.0[2] < 0.05)
        .count();
    assert!(dark_outline_pixels > 0);

    let mut fw_sess: VideoSession =
        VideoSession::new(TimelineProject::new("FW".to_string(), 32, 32, 20.0));
    let ft0: u64 = fw_sess.get_project().get_video_tracks()[0].get_id();
    let ft1: u64 = fw_sess.add_video_track("Top".to_string(), false);
    fw_sess
        .add_video_clip(
            ft0,
            VideoClip::with_kind(
                0,
                "DarkBG".to_string(),
                ClipKind::SolidColor {
                    rgba: [0.0, 0.0, 0.0, 1.0],
                },
                0.0,
                0.0,
                1.0,
            ),
        )
        .unwrap();
    let mut top_clip: VideoClip = VideoClip::with_kind(
        0,
        "MaskedFW".to_string(),
        ClipKind::SolidColor {
            rgba: [0.4, 0.4, 0.4, 1.0],
        },
        0.0,
        0.0,
        1.0,
    );
    let mut fw_tr: ClipTransition = ClipTransition::default();
    fw_tr
        .set_kind(TransitionKind::FadeWhite)
        .set_duration_sec(0.5);
    top_clip.set_transition_in(fw_tr);
    top_clip.get_mut_masks().push(VideoMask::new(
        99,
        MaskShape::Rectangle {
            x: 0.5,
            y: 0.0,
            width: 0.5,
            height: 1.0,
            corner_radius: 0.0,
        },
        true,
    ));
    fw_sess.add_video_clip(ft1, top_clip).unwrap();
    let fw_frame: Rgba32FImage = fw_sess.render_frame_at(0.1).unwrap();
    assert!(fw_frame.get_pixel(4, 16).0[0] < 0.01);
    assert!(fw_frame.get_pixel(24, 16).0[0] > 0.7);

    let mut mask_frame: Rgba32FImage = Rgba32FImage::from_pixel(21, 21, Rgba([1.0, 1.0, 1.0, 1.0]));
    let mut dot_mask: VideoMask = VideoMask::new(
        5,
        MaskShape::Rectangle {
            x: 10.0 / 21.0,
            y: 10.0 / 21.0,
            width: 1.0 / 21.0,
            height: 1.0 / 21.0,
            corner_radius: 0.0,
        },
        true,
    );
    dot_mask.set_feather_px(1.0);
    let plane: Vec<f32> = dot_mask.rasterize(&mut mask_frame, 0.0);
    assert!(plane[10 * 21 + 13] > 0.0);
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[test]
fn audio_filter_graph_wires_pan_and_areverse_correctly() {
    let src_path: PathBuf = env::temp_dir().join("darkroom_video_rev_pan_src.mp4");
    let src_str: &str = src_path.to_str().unwrap();
    let status: ExitStatus = Command::new("ffmpeg")
        .args([
            "-y",
            "-loglevel",
            "error",
            "-f",
            "lavfi",
            "-i",
            "color=c=red:s=32x32:r=10:d=1.0",
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=440:sample_rate=44100:duration=1.0",
            "-c:v",
            "libx264",
            "-pix_fmt",
            "yuv420p",
            "-c:a",
            "aac",
            src_str,
        ])
        .status()
        .unwrap();
    assert!(status.success());
    let mut session: VideoSession =
        VideoSession::new(TimelineProject::new("RevPan".to_string(), 32, 32, 10.0));
    let vt: u64 = session.get_project().get_video_tracks()[0].get_id();
    let mut vclip: VideoClip =
        VideoClip::from_video(0, "Rev".to_string(), src_str.to_string(), 0.0, 0.1, 0.9);
    vclip.set_reversed(true);
    session.add_video_clip(vt, vclip).unwrap();
    let at: u64 = session.add_audio_track("Panned".to_string());
    session
        .mutate_audio_track(at, |t: &mut AudioTrack| {
            t.set_pan(-0.75);
        })
        .unwrap();
    let aclip: AudioClip =
        AudioClip::from_file(0, "L".to_string(), src_str.to_string(), 0.0, 0.0, 0.8);
    session.add_audio_clip(at, aclip).unwrap();
    let graph: String = VideoIo::audio_filter_graph(session.get_project(), 0.2, 0.6);
    assert!(graph.contains("areverse"));
    assert!(graph.contains("atrim=start=0.300000:end=0.700000"));
    assert!(graph.contains("pan=stereo|"));
    let out_path: PathBuf = env::temp_dir().join("darkroom_video_rev_pan_out.mp4");
    let out_str: &str = out_path.to_str().unwrap();
    let mut opts: VideoExportOptions = VideoExportOptions::default();
    opts.set_codec(VideoCodec::H264).set_include_audio(true);
    opts.set_range(Some(0.2), Some(0.6));
    let count: usize = VideoIo::export_to_file(&mut session, out_str, &opts).unwrap();
    assert_eq!(count, 4);
    assert!(VideoIo::probe_file(out_str).unwrap().get_has_audio());
    let _: Result<(), Error> = fs::remove_file(&src_path);
    let _: Result<(), Error> = fs::remove_file(&out_path);
}
