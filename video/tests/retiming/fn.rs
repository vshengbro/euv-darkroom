use super::*;

#[test]
fn speed_ramp_exact_piecewise_linear_integration_and_duration_inversion() {
    let mut ramp: SpeedRamp = SpeedRamp::new();
    ramp.set_keyframe(0.0, 1.0);
    ramp.set_keyframe(2.0, 3.0);
    assert!((ramp.speed_at(0.0, 1.0) - 1.0).abs() < 1.0e-12);
    assert!((ramp.speed_at(1.0, 1.0) - 2.0).abs() < 1.0e-12);
    assert!((ramp.speed_at(2.0, 1.0) - 3.0).abs() < 1.0e-12);
    assert!((ramp.integrate_source_offset(0.0, 1.0) - 0.0).abs() < 1.0e-12);
    assert!((ramp.integrate_source_offset(1.0, 1.0) - 1.5).abs() < 1.0e-12);
    assert!((ramp.integrate_source_offset(2.0, 1.0) - 4.0).abs() < 1.0e-12);
    assert!((ramp.integrate_source_offset(3.0, 1.0) - 7.0).abs() < 1.0e-12);
    assert!((ramp.timeline_duration_for_span(1.5, 1.0) - 1.0).abs() < 1.0e-9);
    assert!((ramp.timeline_duration_for_span(4.0, 1.0) - 2.0).abs() < 1.0e-9);
    assert!((ramp.timeline_duration_for_span(7.0, 1.0) - 3.0).abs() < 1.0e-9);

    let mut session: VideoSession =
        VideoSession::new(TimelineProject::new("Ramp".to_string(), 32, 32, 30.0));
    let tid: u64 = session.get_project().get_video_tracks()[0].get_id();
    let mut clip: VideoClip = VideoClip::with_kind(
        0,
        "Ramped".to_string(),
        ClipKind::SolidColor {
            rgba: [0.5, 0.5, 0.5, 1.0],
        },
        1.0,
        2.0,
        6.0,
    );
    clip.set_speed_ramp(ramp);
    let cid: u64 = session.add_video_clip(tid, clip).unwrap();
    let stored: &VideoClip = session.find_clip(cid).unwrap();
    assert!((stored.timeline_duration_sec() - 2.0).abs() < 1.0e-9);
    assert!((stored.timeline_end_sec() - 3.0).abs() < 1.0e-9);
    assert!((stored.source_time_at(2.0).unwrap() - 3.5).abs() < 1.0e-9);

    let (left_id, right_id): (u64, u64) = session.split_clip_at(cid, 2.0).unwrap();
    let left: &VideoClip = session.find_clip(left_id).unwrap();
    let right: &VideoClip = session.find_clip(right_id).unwrap();
    assert!((left.timeline_duration_sec() - 1.0).abs() < 1.0e-6);
    assert!((right.timeline_duration_sec() - 1.0).abs() < 1.0e-6);
    assert!((left.get_source_out_sec() - 3.5).abs() < 1.0e-6);
    assert!((right.get_source_in_sec() - 3.5).abs() < 1.0e-6);
    assert!((right.source_time_at(2.5).unwrap() - 4.625).abs() < 1.0e-6);
}

#[test]
fn retiming_nearest_frame_blend_and_optical_flow_motion_compensation() {
    let f0: Rgba32FImage = Rgba32FImage::from_fn(64, 64, |x: u32, y: u32| {
        if (14..22).contains(&x) && (28..36).contains(&y) {
            Rgba([1.0, 1.0, 1.0, 1.0])
        } else {
            Rgba([0.0, 0.0, 0.0, 1.0])
        }
    });
    let f1: Rgba32FImage = Rgba32FImage::from_fn(64, 64, |x: u32, y: u32| {
        if (26..34).contains(&x) && (28..36).contains(&y) {
            Rgba([1.0, 1.0, 1.0, 1.0])
        } else {
            Rgba([0.0, 0.0, 0.0, 1.0])
        }
    });

    let run_mode = |mode: RetimingMode| -> Rgba32FImage {
        let mut session: VideoSession =
            VideoSession::new(TimelineProject::new("Retime".to_string(), 64, 64, 20.0));
        let tid: u64 = session.get_project().get_video_tracks()[0].get_id();
        session.register_memory_source("box".to_string(), vec![f0.clone(), f1.clone()]);
        let mut clip: VideoClip = VideoClip::with_kind(
            0,
            "SlowBox".to_string(),
            ClipKind::MemoryFrames {
                source_id: "box".to_string(),
                fps: 10.0,
            },
            0.0,
            0.0,
            0.2,
        );
        clip.set_speed(0.5).set_retiming(mode);
        session.add_video_clip(tid, clip).unwrap();
        session.render_frame_at(0.1).unwrap()
    };

    let nearest: Rgba32FImage = run_mode(RetimingMode::Nearest);
    let blend: Rgba32FImage = run_mode(RetimingMode::FrameBlend);
    let flow: Rgba32FImage = run_mode(RetimingMode::OpticalFlow);

    assert!(nearest.get_pixel(24, 32).0[0] < 0.05);
    assert!(
        blend.get_pixel(24, 32).0[0] < 0.05,
        "frame blend must not synthesize motion at empty midpoint"
    );
    assert!(
        (blend.get_pixel(18, 32).0[0] - 0.5).abs() < 0.05
            && (blend.get_pixel(30, 32).0[0] - 0.5).abs() < 0.05,
        "frame blend should ghost both old and new boxes at 0.5"
    );
    assert!(
        flow.get_pixel(24, 32).0[0] > 0.85,
        "optical flow should warp moving square to midpoint (24,32), got {}",
        flow.get_pixel(24, 32).0[0]
    );
    assert!(
        flow.get_pixel(17, 32).0[0] < 0.2 && flow.get_pixel(31, 32).0[0] < 0.2,
        "optical flow should not ghost stationary endpoints"
    );
}
