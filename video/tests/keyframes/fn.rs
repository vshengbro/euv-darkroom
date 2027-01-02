use super::*;

#[test]
fn bezier_keyframe_track_evaluates_exact_knots_hold_linear_smooth_and_overshoot() {
    let mut track: KeyframeTrack = KeyframeTrack::new();
    assert_eq!(track.evaluate(0.5, 0.75), 0.75);
    let tiny: f32 = 1.0e-7;
    track.set_keyframe(ScalarKeyframe::new(0.0, tiny, KeyframeInterp::Linear));
    track.set_keyframe(ScalarKeyframe::new(1.0, 2.0, KeyframeInterp::Hold));
    track.set_keyframe(ScalarKeyframe::new(
        2.0,
        4.0,
        KeyframeInterp::Bezier {
            out_x: 0.42,
            out_y: 0.0,
            in_x: 0.58,
            in_y: 1.0,
        },
    ));
    track.set_keyframe(ScalarKeyframe::new(3.0, 10.0, KeyframeInterp::Smooth));
    track.set_keyframe(ScalarKeyframe::new(4.0, 14.0, KeyframeInterp::Linear));
    assert_eq!(track.evaluate(-1.0, 99.0).to_bits(), tiny.to_bits());
    assert_eq!(track.evaluate(0.0, 99.0).to_bits(), tiny.to_bits());
    assert_eq!(track.evaluate(1.0, 99.0).to_bits(), 2.0_f32.to_bits());
    assert_eq!(track.evaluate(1.999, 99.0).to_bits(), 2.0_f32.to_bits());
    assert_eq!(track.evaluate(2.0, 99.0).to_bits(), 4.0_f32.to_bits());
    assert!((track.evaluate(0.5, 0.0) - (tiny + 2.0) * 0.5).abs() < 1.0e-6);
    let q1: f32 = track.evaluate(2.25, 0.0);
    let mid: f32 = track.evaluate(2.5, 0.0);
    let q3: f32 = track.evaluate(2.75, 0.0);
    assert!(
        (mid - 7.0).abs() < 1.0e-3,
        "symmetric ease-in-out midpoint={mid}"
    );
    assert!(q1 < 5.5, "ease-in-out q1 should lag linear (5.5), got {q1}");
    assert!(
        q3 > 8.5,
        "ease-in-out q3 should lead linear (8.5), got {q3}"
    );
    let sm_q1: f32 = track.evaluate(3.25, 0.0);
    let expected_sm_q1: f32 = 10.0 + 4.0 * (0.25_f32 * 0.25 * (3.0 - 2.0 * 0.25));
    assert!((sm_q1 - expected_sm_q1).abs() < 1.0e-5);
    assert_eq!(track.evaluate(5.0, 99.0).to_bits(), 14.0_f32.to_bits());

    let mut bounce: KeyframeTrack = KeyframeTrack::new();
    bounce.set_keyframe(ScalarKeyframe::new(
        0.0,
        0.0,
        KeyframeInterp::Bezier {
            out_x: 0.2,
            out_y: 1.6,
            in_x: 0.8,
            in_y: 1.6,
        },
    ));
    bounce.set_keyframe(ScalarKeyframe::new(1.0, 1.0, KeyframeInterp::Linear));
    assert!(bounce.evaluate(0.5, 0.0) > 1.1);
    assert_eq!(bounce.evaluate(0.0, 9.0).to_bits(), 0.0_f32.to_bits());
    assert_eq!(bounce.evaluate(1.0, 9.0).to_bits(), 1.0_f32.to_bits());

    let (left, right): (KeyframeTrack, KeyframeTrack) = track.split_at(2.5);
    assert!((left.evaluate(2.5, 0.0) - right.evaluate(2.5, 0.0)).abs() < 1.0e-5);
    assert!((left.evaluate(2.5, 0.0) - mid).abs() < 1.0e-5);
}

#[test]
fn render_timeline_frame_applies_animated_transform_crop_opacity_grade_and_splits() {
    let mut session: VideoSession =
        VideoSession::new(TimelineProject::new("Anim".to_string(), 64, 64, 20.0));
    let tid: u64 = session.get_project().get_video_tracks()[0].get_id();
    let img: Rgba32FImage = Rgba32FImage::from_fn(64, 64, |x: u32, y: u32| {
        if x < 32 && y < 32 {
            Rgba([0.8, 0.1, 0.1, 1.0])
        } else {
            Rgba([0.1, 0.2, 0.8, 1.0])
        }
    });
    session.register_memory_source("quad".to_string(), vec![img]);
    let mut clip: VideoClip = VideoClip::with_kind(
        0,
        "AnimClip".to_string(),
        ClipKind::MemoryFrames {
            source_id: "quad".to_string(),
            fps: 20.0,
        },
        0.0,
        0.0,
        2.0,
    );
    clip.set_keyframe(
        AnimParam::Opacity,
        ScalarKeyframe::new(0.0, 0.2, KeyframeInterp::Linear),
    );
    clip.set_keyframe(
        AnimParam::Opacity,
        ScalarKeyframe::new(2.0, 1.0, KeyframeInterp::Linear),
    );
    clip.set_keyframe(
        AnimParam::Tx,
        ScalarKeyframe::new(0.0, 0.0, KeyframeInterp::Linear),
    );
    clip.set_keyframe(
        AnimParam::Tx,
        ScalarKeyframe::new(2.0, 0.5, KeyframeInterp::Linear),
    );
    clip.set_keyframe(
        AnimParam::Exposure,
        ScalarKeyframe::new(0.0, 0.0, KeyframeInterp::Linear),
    );
    clip.set_keyframe(
        AnimParam::Exposure,
        ScalarKeyframe::new(2.0, 1.0, KeyframeInterp::Linear),
    );
    clip.set_keyframe(
        AnimParam::Saturation,
        ScalarKeyframe::new(0.0, 0.0, KeyframeInterp::Linear),
    );
    clip.set_keyframe(
        AnimParam::BlurRadius,
        ScalarKeyframe::new(0.0, 0.0, KeyframeInterp::Linear),
    );
    clip.set_keyframe(
        AnimParam::BlurRadius,
        ScalarKeyframe::new(2.0, 4.0, KeyframeInterp::Linear),
    );
    clip.set_keyframe(
        AnimParam::CropWidth,
        ScalarKeyframe::new(0.0, 1.0, KeyframeInterp::Linear),
    );
    clip.set_keyframe(
        AnimParam::CropWidth,
        ScalarKeyframe::new(2.0, 0.5, KeyframeInterp::Linear),
    );
    clip.set_keyframe(
        AnimParam::Volume,
        ScalarKeyframe::new(0.0, 0.25, KeyframeInterp::Linear),
    );
    clip.set_keyframe(
        AnimParam::Volume,
        ScalarKeyframe::new(2.0, 1.0, KeyframeInterp::Linear),
    );
    let cid: u64 = session.add_video_clip(tid, clip).unwrap();

    let f0: Rgba32FImage = session.render_frame_at(0.0).unwrap();
    let f1: Rgba32FImage = session.render_frame_at(1.0).unwrap();
    let f2: Rgba32FImage = session.render_frame_at(1.99).unwrap();
    assert!(f0.get_pixel(8, 8).0[0] < 0.25);
    assert!(f1.get_pixel(40, 8).0[0] > f0.get_pixel(40, 8).0[0]);
    assert!(f2.get_pixel(48, 16).0[0] > 0.7);
    assert!((session.find_clip(cid).unwrap().effective_volume_at(1.0) - 0.625).abs() < 1.0e-4);

    let json: String = session.get_project().to_json().unwrap();
    let parsed: TimelineProject = TimelineProject::from_json(&json).unwrap();
    assert_eq!(&parsed, session.get_project());

    let (left_id, right_id): (u64, u64) = session.split_clip_at(cid, 1.0).unwrap();
    let left_op: f32 = session
        .find_clip(left_id)
        .unwrap()
        .effective_opacity_at(1.0);
    let right_op: f32 = session
        .find_clip(right_id)
        .unwrap()
        .effective_opacity_at(1.0);
    assert!((left_op - 0.6).abs() < 1.0e-4);
    assert!((right_op - 0.6).abs() < 1.0e-4);

    let mut aclip: AudioClip = AudioClip::from_file(
        0,
        "Voice".to_string(),
        "/tmp/a.wav".to_string(),
        0.0,
        0.0,
        4.0,
    );
    aclip.set_keyframe(
        AnimParam::Volume,
        ScalarKeyframe::new(0.0, 0.2, KeyframeInterp::Linear),
    );
    aclip.set_keyframe(
        AnimParam::Volume,
        ScalarKeyframe::new(4.0, 1.0, KeyframeInterp::Linear),
    );
    assert!((aclip.effective_gain_at(2.0) - 0.6).abs() < 1.0e-4);
}
