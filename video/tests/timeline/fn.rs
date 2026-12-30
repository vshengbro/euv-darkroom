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
