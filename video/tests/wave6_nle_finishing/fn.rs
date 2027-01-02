use super::*;

#[test]
fn freeze_frame_and_reverse_clip_render_preserve_transitions_markers_and_undo_atomically() {
    let mut session: VideoSession =
        VideoSession::new(TimelineProject::new("Finish".to_string(), 32, 32, 5.0));
    let frames: Vec<Rgba32FImage> = (0..5u32)
        .map(|i: u32| {
            let v: f32 = (i as f32 + 1.0) * 0.2;
            Rgba32FImage::from_pixel(32, 32, Rgba([v, 0.1, 1.0 - v, 1.0]))
        })
        .collect();
    session.register_memory_source("ramp5".to_string(), frames);
    let vt: u64 = session.get_project().get_video_tracks()[0].get_id();
    let mut c1: VideoClip = VideoClip::with_kind(
        0,
        "Hero".to_string(),
        ClipKind::MemoryFrames {
            source_id: "ramp5".to_string(),
            fps: 5.0,
        },
        0.0,
        0.0,
        1.0,
    );
    let mut tin: ClipTransition = ClipTransition::default();
    tin.set_kind(TransitionKind::FadeBlack)
        .set_duration_sec(0.1);
    let mut tout: ClipTransition = ClipTransition::default();
    tout.set_kind(TransitionKind::Dissolve)
        .set_duration_sec(0.15);
    c1.set_transition_in(tin).set_transition_out(tout);
    let c1_id: u64 = session.add_video_clip(vt, c1).unwrap();
    let c2: VideoClip = VideoClip::with_kind(
        0,
        "Tail".to_string(),
        ClipKind::SolidColor {
            rgba: [0.0, 0.9, 0.0, 1.0],
        },
        1.0,
        0.0,
        0.5,
    );
    let c2_id: u64 = session.add_video_clip(vt, c2).unwrap();
    let mk_id: u64 = session
        .add_marker(TimelineMarker::new(0, 0.25, "Beat1".to_string()))
        .unwrap();
    let before_freeze: TimelineProject = session.get_project().clone();
    let f_at_mid: Rgba32FImage = session.render_frame_at(0.45).unwrap();
    let freeze_id: u64 = session.insert_freeze_frame(c1_id, 0.45, 0.6).unwrap();
    let frozen_start: Rgba32FImage = session.render_frame_at(0.50).unwrap();
    let frozen_end: Rgba32FImage = session.render_frame_at(1.00).unwrap();
    assert!((frozen_start.get_pixel(8, 8).0[0] - f_at_mid.get_pixel(8, 8).0[0]).abs() < 1.0e-5);
    assert!((frozen_end.get_pixel(8, 8).0[0] - f_at_mid.get_pixel(8, 8).0[0]).abs() < 1.0e-5);
    let frozen_clip: &VideoClip = session.find_clip(freeze_id).unwrap();
    assert!(frozen_clip.freeze_frame_sec().is_some());
    assert!(frozen_clip.get_muted());
    let head_clip: &VideoClip = session.find_clip(c1_id).unwrap();
    assert_eq!(
        head_clip.get_transition_in().get_kind(),
        TransitionKind::FadeBlack
    );
    let track_clips: &[VideoClip] = session.get_project().get_video_tracks()[0].get_clips();
    assert_eq!(track_clips.len(), 4);
    assert_eq!(
        track_clips[2].get_transition_out().get_kind(),
        TransitionKind::Dissolve
    );
    let shifted_c2: &VideoClip = session.find_clip(c2_id).unwrap();
    assert!((shifted_c2.get_timeline_start_sec() - 1.6).abs() < 1.0e-5);
    assert!(
        session
            .get_project()
            .get_markers()
            .iter()
            .any(|m: &TimelineMarker| m.get_id() == mk_id)
    );
    session.undo().unwrap();
    assert_eq!(session.get_project(), &before_freeze);
    let pre_rev_first: f32 = session.render_frame_at(0.10).unwrap().get_pixel(4, 4).0[0];
    let pre_rev_last: f32 = session.render_frame_at(0.85).unwrap().get_pixel(4, 4).0[0];
    assert!(pre_rev_last > pre_rev_first + 0.4);
    let now_rev: bool = session.reverse_clip(c1_id).unwrap();
    assert!(now_rev);
    let post_rev_first: f32 = session.render_frame_at(0.10).unwrap().get_pixel(4, 4).0[0];
    let post_rev_last: f32 = session.render_frame_at(0.85).unwrap().get_pixel(4, 4).0[0];
    assert!(post_rev_first > post_rev_last + 0.4);
    let rev_clip: &VideoClip = session.find_clip(c1_id).unwrap();
    assert_eq!(
        rev_clip.get_transition_in().get_kind(),
        TransitionKind::FadeBlack
    );
    assert_eq!(
        rev_clip.get_transition_out().get_kind(),
        TransitionKind::Dissolve
    );
    assert_eq!(session.get_project().get_markers().len(), 1);
    session.undo().unwrap();
    assert!(!session.find_clip(c1_id).unwrap().get_reversed());
    session
        .mutate_video_track(vt, |t: &mut VideoTrack| {
            t.set_locked(true);
        })
        .unwrap();
    assert!(session.insert_freeze_frame(c1_id, 0.4, 0.5).is_err());
    assert!(session.reverse_clip(c1_id).is_err());
    session
        .mutate_video_track(vt, |t: &mut VideoTrack| {
            t.set_locked(false);
        })
        .unwrap();
    assert!(session.insert_freeze_frame(c1_id, 0.4, 0.0).is_err());
    assert!(session.insert_freeze_frame(c1_id, 0.4, f64::NAN).is_err());
    assert!(session.insert_freeze_frame(c1_id, 5.0, 0.5).is_err());
    let edge_start_id: u64 = session.insert_freeze_frame(c1_id, 0.0, 0.4).unwrap();
    assert!(
        (session
            .find_clip(edge_start_id)
            .unwrap()
            .get_timeline_start_sec())
        .abs()
            < 1.0e-5
    );
    assert!((session.find_clip(c1_id).unwrap().get_timeline_start_sec() - 0.4).abs() < 1.0e-5);
}

#[test]
fn timeline_project_audit_health_detects_all_pre_export_defects_and_passes_clean_projects() {
    let empty: TimelineProject = TimelineProject::new("Empty".to_string(), 1920, 1080, 30.0);
    let empty_rep: ProjectHealthReport = empty.audit_health();
    assert!(!empty_rep.get_healthy());
    assert!(!empty_rep.is_ready_for_export());
    assert!(empty_rep.has_issue(HealthIssueKind::EmptyTimeline));
    let mut clean: TimelineProject = TimelineProject::new("Clean".to_string(), 1920, 1080, 30.0);
    let id1: u64 = clean.allocate_id();
    let id2: u64 = clean.allocate_id();
    let mut a_clip: VideoClip = VideoClip::with_kind(
        id1,
        "A".to_string(),
        ClipKind::SolidColor {
            rgba: [0.2, 0.3, 0.4, 1.0],
        },
        0.0,
        0.0,
        2.0,
    );
    let mut tr: ClipTransition = ClipTransition::default();
    tr.set_kind(TransitionKind::Dissolve).set_duration_sec(0.5);
    a_clip.set_transition_out(tr);
    let b_clip: VideoClip = VideoClip::with_kind(
        id2,
        "B".to_string(),
        ClipKind::SolidColor {
            rgba: [0.5, 0.4, 0.3, 1.0],
        },
        1.5,
        0.0,
        2.0,
    );
    clean.get_mut_video_tracks()[0].get_mut_clips().push(a_clip);
    clean.get_mut_video_tracks()[0].get_mut_clips().push(b_clip);
    let mid: u64 = clean.allocate_id();
    clean
        .get_mut_markers()
        .push(TimelineMarker::new(mid, 1.0, "Valid".to_string()));
    let clean_rep: ProjectHealthReport = clean.audit_health();
    assert!(
        clean_rep.get_healthy(),
        "issues={:?}",
        clean_rep.get_issues()
    );
    assert!(clean_rep.is_ready_for_export());
    assert_eq!(clean_rep.get_error_count(), 0);
    assert_eq!(clean_rep.get_warning_count(), 0);
    let mut broken: TimelineProject = TimelineProject::new("Broken".to_string(), 1920, 1080, 30.0);
    let b1_id: u64 = broken.allocate_id();
    let mut b1: VideoClip = VideoClip::from_video(
        b1_id,
        "MissingMedia".to_string(),
        "/nonexistent/darkroom_wave6_missing_video.mp4".to_string(),
        0.0,
        0.0,
        2.0,
    );
    b1.set_proxy_path(Some(
        "/nonexistent/darkroom_wave6_missing_proxy.mp4".to_string(),
    ));
    let mut bad_kf: ScalarKeyframe = ScalarKeyframe::new(0.5, 1.0, KeyframeInterp::Linear);
    bad_kf.set_value(f32::NAN);
    b1.get_mut_keyframes()
        .entry(AnimParam::Opacity)
        .or_default()
        .get_mut_keyframes()
        .push(bad_kf);
    let b2_id: u64 = broken.allocate_id();
    let b2: VideoClip = VideoClip::with_kind(
        b2_id,
        "OverlapPlain".to_string(),
        ClipKind::SolidColor {
            rgba: [1.0, 0.0, 0.0, 1.0],
        },
        1.0,
        0.0,
        2.0,
    );
    let b3_id: u64 = broken.allocate_id();
    let mut b3: VideoClip = VideoClip::with_kind(
        b3_id,
        "ZeroDur".to_string(),
        ClipKind::SolidColor {
            rgba: [0.0, 1.0, 0.0, 1.0],
        },
        3.0,
        1.0,
        1.0,
    );
    b3.set_source_out_sec(1.0);
    broken.get_mut_video_tracks()[0].get_mut_clips().push(b1);
    broken.get_mut_video_tracks()[0].get_mut_clips().push(b2);
    broken.get_mut_video_tracks()[0].get_mut_clips().push(b3);
    let bad_m_id: u64 = broken.allocate_id();
    broken.get_mut_markers().push(TimelineMarker::new(
        bad_m_id,
        99.0,
        "WayPastEnd".to_string(),
    ));
    let rep: ProjectHealthReport = broken.audit_health();
    assert!(!rep.get_healthy());
    assert!(!rep.is_ready_for_export());
    assert!(rep.has_issue(HealthIssueKind::MissingMediaFile));
    assert!(rep.has_issue(HealthIssueKind::MissingProxyFile));
    assert!(rep.has_issue(HealthIssueKind::NonFiniteKeyframe));
    assert!(rep.has_issue(HealthIssueKind::OverlappingClips));
    assert!(rep.has_issue(HealthIssueKind::ZeroDurationClip));
    assert!(rep.has_issue(HealthIssueKind::OutOfRangeMarker));
    assert!(rep.get_error_count() >= 3);
    assert!(rep.get_warning_count() >= 3);
}

#[test]
fn wave6_exhaustive_fuzz_tracker_chroma_beauty_and_health_never_panic() {
    let tiny_cases: Vec<Rgba32FImage> = vec![
        Rgba32FImage::new(0, 0),
        Rgba32FImage::from_pixel(1, 1, Rgba([f32::NAN, f32::INFINITY, -3.0e38, f32::NAN])),
        Rgba32FImage::from_pixel(1, 17, Rgba([3.0e38, -3.0e38, f32::NEG_INFINITY, 1.0])),
        Rgba32FImage::from_pixel(17, 1, Rgba([0.5, f32::NAN, 3.0e38, 0.5])),
        Rgba32FImage::from_pixel(24, 24, Rgba([3.0e38, 3.0e38, 3.0e38, 1.0])),
    ];
    let patch: TrackPatch = TrackPatch::default();
    for img in &tiny_cases {
        let ck: Rgba32FImage = VideoEffect::ChromaKey {
            key_color: [f32::NAN, 1.0, f32::INFINITY],
            tolerance: f32::NAN,
            softness: -1.0,
            spill_suppress: f32::INFINITY,
            choke_px: 100.0,
            feather_px: 100.0,
        }
        .apply(img);
        assert_eq!(ck.dimensions(), img.dimensions());
        assert!(ck.as_raw().iter().all(|v: &f32| v.is_finite()));
        let sb: Rgba32FImage = VideoEffect::SkinBeautyDenoise {
            strength: f32::INFINITY,
            spatial_sigma: f32::NAN,
            range_sigma: -5.0,
            skin_protect: f32::NAN,
        }
        .apply(img);
        assert_eq!(sb.dimensions(), img.dimensions());
        assert!(sb.as_raw().iter().all(|v: &f32| v.is_finite()));
        let sb_valid: Rgba32FImage = VideoEffect::SkinBeautyDenoise {
            strength: 1.0,
            spatial_sigma: 4.0,
            range_sigma: 0.1,
            skin_protect: 0.5,
        }
        .apply(img);
        assert_eq!(sb_valid.dimensions(), img.dimensions());
        assert!(sb_valid.as_raw().iter().all(|v: &f32| v.is_finite()));
        let _tr: Result<TrackPoint, String> = VideoTracker::track_region(img, img, &patch);
        let _m4: Motion4Dof = VideoTracker::estimate_4dof_motion(img, img, 8);
        let _st: Result<Vec<Motion4Dof>, String> =
            VideoTracker::estimate_stabilization(&[img.clone(), img.clone()], 0, 8);
    }
}

#[test]
fn insert_freeze_frame_on_unsorted_track_ripples_by_timeline_time_only() {
    let mut session: VideoSession = VideoSession::new(TimelineProject::new(
        "UnsortedFreeze".to_string(),
        32,
        32,
        30.0,
    ));
    let vt: u64 = session.get_project().get_video_tracks()[0].get_id();
    let a_id: u64 = session
        .add_video_clip(
            vt,
            VideoClip::with_kind(
                0,
                "A".to_string(),
                ClipKind::SolidColor {
                    rgba: [1.0, 0.0, 0.0, 1.0],
                },
                0.0,
                0.0,
                1.0,
            ),
        )
        .unwrap();
    let b_id: u64 = session
        .add_video_clip(
            vt,
            VideoClip::with_kind(
                0,
                "B".to_string(),
                ClipKind::SolidColor {
                    rgba: [0.0, 1.0, 0.0, 1.0],
                },
                1.0,
                0.0,
                1.0,
            ),
        )
        .unwrap();
    let c_id: u64 = session
        .add_video_clip(
            vt,
            VideoClip::with_kind(
                0,
                "C".to_string(),
                ClipKind::SolidColor {
                    rgba: [0.0, 0.0, 1.0, 1.0],
                },
                2.0,
                0.0,
                1.0,
            ),
        )
        .unwrap();
    session
        .mutate_clip(a_id, |c: &mut VideoClip| {
            c.set_timeline_start_sec(5.0);
        })
        .unwrap();
    session
        .mutate_clip(c_id, |c: &mut VideoClip| {
            c.set_timeline_start_sec(7.0);
        })
        .unwrap();
    let freeze_id: u64 = session.insert_freeze_frame(a_id, 5.5, 0.5).unwrap();
    assert!((session.find_clip(b_id).unwrap().get_timeline_start_sec() - 1.0).abs() < 1.0e-5);
    assert!((session.find_clip(a_id).unwrap().get_timeline_start_sec() - 5.0).abs() < 1.0e-5);
    assert!(
        (session
            .find_clip(freeze_id)
            .unwrap()
            .get_timeline_start_sec()
            - 5.5)
            .abs()
            < 1.0e-5
    );
    assert!((session.find_clip(c_id).unwrap().get_timeline_start_sec() - 7.5).abs() < 1.0e-5);
    let clips: &[VideoClip] = session.get_project().get_video_tracks()[0].get_clips();
    for pair in clips.windows(2) {
        assert!(pair[0].get_timeline_start_sec() <= pair[1].get_timeline_start_sec() + 1.0e-6);
    }
    let mut sess2: VideoSession = VideoSession::new(TimelineProject::new(
        "UnsortedLaterFirst".to_string(),
        32,
        32,
        30.0,
    ));
    let vt2: u64 = sess2.get_project().get_video_tracks()[0].get_id();
    let later_id: u64 = sess2
        .add_video_clip(
            vt2,
            VideoClip::with_kind(
                0,
                "Later".to_string(),
                ClipKind::SolidColor {
                    rgba: [0.0, 0.0, 1.0, 1.0],
                },
                0.0,
                0.0,
                1.0,
            ),
        )
        .unwrap();
    let target_id: u64 = sess2
        .add_video_clip(
            vt2,
            VideoClip::with_kind(
                0,
                "Target".to_string(),
                ClipKind::SolidColor {
                    rgba: [1.0, 0.0, 0.0, 1.0],
                },
                5.0,
                0.0,
                1.0,
            ),
        )
        .unwrap();
    sess2
        .mutate_clip(later_id, |c: &mut VideoClip| {
            c.set_timeline_start_sec(6.0);
        })
        .unwrap();
    let _f2: u64 = sess2.insert_freeze_frame(target_id, 5.5, 0.5).unwrap();
    assert!((sess2.find_clip(later_id).unwrap().get_timeline_start_sec() - 6.5).abs() < 1.0e-5);
}

#[test]
fn audit_health_checks_nested_audio_and_proxies_and_all_overlapping_spans() {
    let mut inner: TimelineProject = TimelineProject::new("Inner".to_string(), 1920, 1080, 30.0);
    let inner_vid: u64 = inner.allocate_id();
    let mut inner_vclip: VideoClip = VideoClip::with_kind(
        inner_vid,
        "InnerSolid".to_string(),
        ClipKind::SolidColor {
            rgba: [0.2, 0.4, 0.6, 1.0],
        },
        0.0,
        0.0,
        2.0,
    );
    inner_vclip.set_proxy_path(Some(
        "/nonexistent/darkroom_wave6_nested_missing_proxy.mp4".to_string(),
    ));
    inner.get_mut_video_tracks()[0]
        .get_mut_clips()
        .push(inner_vclip);
    let inner_aid: u64 = inner.allocate_id();
    inner.get_mut_audio_tracks()[0]
        .get_mut_clips()
        .push(AudioClip::from_file(
            inner_aid,
            "NestedAudio".to_string(),
            "/nonexistent/darkroom_wave6_nested_missing_audio.wav".to_string(),
            0.0,
            0.0,
            2.0,
        ));
    let mut outer: TimelineProject = TimelineProject::new("Outer".to_string(), 1920, 1080, 30.0);
    let nid: u64 = outer.allocate_id();
    outer.get_mut_video_tracks()[0]
        .get_mut_clips()
        .push(VideoClip::with_kind(
            nid,
            "Compound".to_string(),
            ClipKind::NestedTimeline {
                project: Box::new(inner),
            },
            0.0,
            0.0,
            2.0,
        ));
    let nested_rep: ProjectHealthReport = outer.audit_health();
    assert!(!nested_rep.is_ready_for_export());
    assert!(nested_rep.has_issue(HealthIssueKind::MissingMediaFile));
    assert!(nested_rep.has_issue(HealthIssueKind::MissingProxyFile));
    let mut overlap_proj: TimelineProject =
        TimelineProject::new("MultiOverlap".to_string(), 1920, 1080, 30.0);
    for (name, start, out) in [("A", 0.0, 10.0), ("B", 1.0, 1.0), ("C", 3.0, 1.0)] {
        let id: u64 = overlap_proj.allocate_id();
        overlap_proj.get_mut_video_tracks()[0]
            .get_mut_clips()
            .push(VideoClip::with_kind(
                id,
                name.to_string(),
                ClipKind::SolidColor {
                    rgba: [0.5, 0.5, 0.5, 1.0],
                },
                start,
                0.0,
                out,
            ));
    }
    let ov_rep: ProjectHealthReport = overlap_proj.audit_health();
    let ov_count: usize = ov_rep
        .get_issues()
        .iter()
        .filter(|i: &&HealthIssue| i.get_kind() == HealthIssueKind::OverlappingClips)
        .count();
    assert_eq!(ov_count, 2, "expected 2 overlap warnings, got {ov_count}");
}
