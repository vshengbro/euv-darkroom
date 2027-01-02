use super::*;

#[test]
fn compound_clips_markers_multicam_and_proxies_render_and_persist() {
    let mut inner_proj: TimelineProject =
        TimelineProject::new("Compound".to_string(), 48, 32, 20.0);
    let inner_clip: VideoClip = VideoClip::with_kind(
        inner_proj.allocate_id(),
        "InnerGreen".to_string(),
        ClipKind::SolidColor {
            rgba: [0.1, 0.85, 0.2, 1.0],
        },
        0.0,
        0.0,
        3.0,
    );
    inner_proj.get_mut_video_tracks()[0]
        .get_mut_clips()
        .push(inner_clip);
    let mut session: VideoSession =
        VideoSession::new(TimelineProject::new("Main".to_string(), 48, 32, 20.0));
    let vt: u64 = session.get_project().get_video_tracks()[0].get_id();
    let compound: VideoClip = VideoClip::compound_clip(0, "NestedSeq".to_string(), inner_proj, 0.0);
    session.add_video_clip(vt, compound).unwrap();
    let f_comp: Rgba32FImage = session.render_frame_at(1.0).unwrap();
    assert!(f_comp.get_pixel(24, 16).0[1] > 0.8);
    let mut m1: TimelineMarker = TimelineMarker::new(0, 1.5, "Chapter 1".to_string());
    m1.set_duration_sec(0.5)
        .set_comment("Beat drop".to_string())
        .set_color([1.0, 0.3, 0.2, 1.0]);
    let mid1: u64 = session.add_marker(m1).unwrap();
    let mid2: u64 = session
        .add_marker(TimelineMarker::new(0, 0.5, "Intro".to_string()))
        .unwrap();
    assert_eq!(session.get_project().get_markers()[0].get_id(), mid2);
    session
        .update_marker(mid1, |m: &mut TimelineMarker| {
            m.set_name("Hook".to_string());
        })
        .unwrap();
    assert_eq!(session.find_marker(mid1).unwrap().get_name(), "Hook");
    assert_eq!(session.markers_in_range(1.0, 2.0).len(), 1);
    session.remove_marker(mid2).unwrap();
    assert!(session.find_marker(mid2).is_none());
    session.undo().unwrap();
    assert!(session.find_marker(mid2).is_some());
    let mc_vt: u64 = session.add_video_track("MultiCamTrack".to_string(), false);
    let mc_clip: VideoClip = VideoClip::with_kind(
        0,
        "MC".to_string(),
        ClipKind::MultiCam {
            angles: vec![
                MultiCamAngle::new(
                    "CamA".to_string(),
                    ClipKind::SolidColor {
                        rgba: [0.9, 0.1, 0.1, 1.0],
                    },
                    0.0,
                ),
                MultiCamAngle::new(
                    "CamB".to_string(),
                    ClipKind::SolidColor {
                        rgba: [0.1, 0.2, 0.9, 1.0],
                    },
                    0.0,
                ),
            ],
            active_angle: 0,
            cuts: Vec::new(),
        },
        0.0,
        0.0,
        3.0,
    );
    let mc_id: u64 = session.add_video_clip(mc_vt, mc_clip).unwrap();
    session.switch_multicam_angle(mc_id, 1.5, 1).unwrap();
    let f_cam_a: Rgba32FImage = session.render_frame_at(0.5).unwrap();
    let f_cam_b: Rgba32FImage = session.render_frame_at(2.0).unwrap();
    assert!(f_cam_a.get_pixel(10, 10).0[0] > 0.8);
    assert!(f_cam_b.get_pixel(10, 10).0[2] > 0.8);
    let json: String = session.get_project().to_json().unwrap();
    let roundtrip: TimelineProject = TimelineProject::from_json(&json).unwrap();
    assert_eq!(&roundtrip, session.get_project());
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[test]
fn proxy_mode_switches_between_full_master_and_proxy_media() {
    let full_path: PathBuf = env::temp_dir().join("darkroom_r47_master.mp4");
    let proxy_path: PathBuf = env::temp_dir().join("darkroom_r47_proxy.mp4");
    let s1: ExitStatus = Command::new("ffmpeg")
        .args([
            "-y",
            "-loglevel",
            "error",
            "-f",
            "lavfi",
            "-i",
            "color=c=red:s=64x48:r=10:d=0.5",
            "-c:v",
            "libx264",
            "-pix_fmt",
            "yuv420p",
            full_path.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    let s2: ExitStatus = Command::new("ffmpeg")
        .args([
            "-y",
            "-loglevel",
            "error",
            "-f",
            "lavfi",
            "-i",
            "color=c=blue:s=32x24:r=10:d=0.5",
            "-c:v",
            "libx264",
            "-pix_fmt",
            "yuv420p",
            proxy_path.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert!(s1.success() && s2.success());
    let mut session: VideoSession =
        VideoSession::new(TimelineProject::new("Proxy".to_string(), 64, 48, 10.0));
    let vt: u64 = session.get_project().get_video_tracks()[0].get_id();
    let mut clip: VideoClip = VideoClip::from_video(
        0,
        "Shot".to_string(),
        full_path.to_str().unwrap().to_string(),
        0.0,
        0.0,
        0.5,
    );
    clip.set_proxy_path(Some(proxy_path.to_str().unwrap().to_string()));
    session.add_video_clip(vt, clip).unwrap();
    let master_frame: Rgba32FImage = session.render_frame_at(0.1).unwrap();
    assert!(master_frame.get_pixel(32, 24).0[0] > 0.6);
    session.get_mut_project().set_use_proxies(true);
    let proxy_frame: Rgba32FImage = session.render_frame_at(0.1).unwrap();
    assert!(proxy_frame.get_pixel(32, 24).0[2] > 0.6);
    let _: Result<(), Error> = fs::remove_file(&full_path);
    let _: Result<(), Error> = fs::remove_file(&proxy_path);
}

#[test]
fn slip_slide_roll_edit_and_ripple_insert_preserve_nle_invariants() {
    let mut session: VideoSession =
        VideoSession::new(TimelineProject::new("TrimOps".to_string(), 64, 36, 24.0));
    let vt: u64 = session.get_project().get_video_tracks()[0].get_id();
    let c1: u64 = session
        .add_video_clip(
            vt,
            VideoClip::with_kind(
                0,
                "A".to_string(),
                ClipKind::SolidColor {
                    rgba: [1.0, 0.0, 0.0, 1.0],
                },
                0.0,
                2.0,
                6.0,
            ),
        )
        .unwrap();
    let c2: u64 = session
        .add_video_clip(
            vt,
            VideoClip::with_kind(
                0,
                "B".to_string(),
                ClipKind::SolidColor {
                    rgba: [0.0, 1.0, 0.0, 1.0],
                },
                4.0,
                2.0,
                5.0,
            ),
        )
        .unwrap();
    let c3: u64 = session
        .add_video_clip(
            vt,
            VideoClip::with_kind(
                0,
                "C".to_string(),
                ClipKind::SolidColor {
                    rgba: [0.0, 0.0, 1.0, 1.0],
                },
                7.0,
                2.0,
                6.0,
            ),
        )
        .unwrap();
    session.slip_clip(c2, 1.0).unwrap();
    let b_slipped: &VideoClip = session.find_clip(c2).unwrap();
    assert!((b_slipped.get_timeline_start_sec() - 4.0).abs() < 1.0e-5);
    assert!((b_slipped.timeline_duration_sec() - 3.0).abs() < 1.0e-5);
    assert!((b_slipped.get_source_in_sec() - 3.0).abs() < 1.0e-5);
    assert!((b_slipped.get_source_out_sec() - 6.0).abs() < 1.0e-5);
    session.slide_clip(c2, 1.0).unwrap();
    assert!((session.find_clip(c1).unwrap().timeline_end_sec() - 5.0).abs() < 1.0e-5);
    assert!((session.find_clip(c2).unwrap().get_timeline_start_sec() - 5.0).abs() < 1.0e-5);
    assert!((session.find_clip(c2).unwrap().timeline_duration_sec() - 3.0).abs() < 1.0e-5);
    assert!((session.find_clip(c3).unwrap().get_timeline_start_sec() - 8.0).abs() < 1.0e-5);
    assert!((session.find_clip(c3).unwrap().timeline_end_sec() - 11.0).abs() < 1.0e-5);
    session.roll_edit(c1, c2, -0.5).unwrap();
    assert!((session.find_clip(c1).unwrap().timeline_end_sec() - 4.5).abs() < 1.0e-5);
    assert!((session.find_clip(c2).unwrap().get_timeline_start_sec() - 4.5).abs() < 1.0e-5);
    assert!((session.find_clip(c2).unwrap().timeline_end_sec() - 8.0).abs() < 1.0e-5);
    let inserted: u64 = session
        .ripple_insert_clip(
            vt,
            VideoClip::with_kind(
                0,
                "Insert".to_string(),
                ClipKind::SolidColor {
                    rgba: [1.0, 1.0, 0.0, 1.0],
                },
                4.5,
                0.0,
                2.0,
            ),
        )
        .unwrap();
    assert!(
        (session
            .find_clip(inserted)
            .unwrap()
            .get_timeline_start_sec()
            - 4.5)
            .abs()
            < 1.0e-5
    );
    assert!((session.find_clip(c2).unwrap().get_timeline_start_sec() - 6.5).abs() < 1.0e-5);
    assert!((session.find_clip(c3).unwrap().get_timeline_start_sec() - 10.0).abs() < 1.0e-5);
    session.undo().unwrap();
    assert!((session.find_clip(c2).unwrap().get_timeline_start_sec() - 4.5).abs() < 1.0e-5);
    let mid_ins: u64 = session
        .ripple_insert_clip(
            vt,
            VideoClip::with_kind(
                0,
                "MidInsert".to_string(),
                ClipKind::SolidColor {
                    rgba: [0.5, 0.5, 0.5, 1.0],
                },
                2.0,
                0.0,
                1.5,
            ),
        )
        .unwrap();
    assert!((session.find_clip(c1).unwrap().timeline_end_sec() - 2.0).abs() < 1.0e-5);
    assert!((session.find_clip(mid_ins).unwrap().timeline_end_sec() - 3.5).abs() < 1.0e-5);
    assert!((session.find_clip(c2).unwrap().get_timeline_start_sec() - 6.0).abs() < 1.0e-5);
    let mut deep: TimelineProject = TimelineProject::new("Leaf".to_string(), 16, 16, 10.0);
    let leaf_id: u64 = deep.allocate_id();
    deep.get_mut_video_tracks()[0]
        .get_mut_clips()
        .push(VideoClip::with_kind(
            leaf_id,
            "L".to_string(),
            ClipKind::SolidColor { rgba: [1.0; 4] },
            0.0,
            0.0,
            1.0,
        ));
    for _ in 0..10 {
        let mut parent: TimelineProject = TimelineProject::new("Nest".to_string(), 16, 16, 10.0);
        let cid: u64 = parent.allocate_id();
        parent.get_mut_video_tracks()[0]
            .get_mut_clips()
            .push(VideoClip::compound_clip(cid, "C".to_string(), deep, 0.0));
        deep = parent;
    }
    let mut deep_sess: VideoSession = VideoSession::new(deep);
    assert!(deep_sess.render_frame_at(0.5).is_err());
}
