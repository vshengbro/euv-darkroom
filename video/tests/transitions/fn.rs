use super::*;

fn render_ab_pair(kind: TransitionKind, t: f64) -> Rgba32FImage {
    let mut session: VideoSession =
        VideoSession::new(TimelineProject::new("AB".to_string(), 64, 64, 20.0));
    let vt: u64 = session.get_project().get_video_tracks()[0].get_id();
    let clip_a: VideoClip = VideoClip::with_kind(
        0,
        "ClipA".to_string(),
        ClipKind::SolidColor {
            rgba: [0.9, 0.1, 0.1, 1.0],
        },
        0.0,
        0.0,
        2.0,
    );
    let mut clip_b: VideoClip = VideoClip::with_kind(
        0,
        "ClipB".to_string(),
        ClipKind::SolidColor {
            rgba: [0.1, 0.2, 0.9, 1.0],
        },
        1.0,
        0.0,
        2.0,
    );
    let mut tr: ClipTransition = ClipTransition::default();
    tr.set_kind(kind).set_duration_sec(1.0);
    clip_b.set_transition_in(tr);
    session.add_video_clip(vt, clip_a).unwrap();
    session.add_video_clip(vt, clip_b).unwrap();
    session.render_frame_at(t).unwrap()
}

#[test]
fn overlapping_ab_transitions_composite_outgoing_and_incoming_clips_smoothly() {
    let dissolve: Rgba32FImage = render_ab_pair(TransitionKind::Dissolve, 1.5);
    let dm: [f32; 4] = dissolve.get_pixel(32, 32).0;
    assert!((dm[0] - 0.5).abs() < 0.08 && (dm[2] - 0.5).abs() < 0.08);
    let push_l: Rgba32FImage = render_ab_pair(TransitionKind::PushLeft, 1.5);
    assert!(push_l.get_pixel(8, 32).0[0] > 0.7);
    assert!(push_l.get_pixel(56, 32).0[2] > 0.7);
    let push_r: Rgba32FImage = render_ab_pair(TransitionKind::PushRight, 1.5);
    assert!(push_r.get_pixel(8, 32).0[2] > 0.7);
    assert!(push_r.get_pixel(56, 32).0[0] > 0.7);
    let push_u: Rgba32FImage = render_ab_pair(TransitionKind::PushUp, 1.5);
    assert!(push_u.get_pixel(32, 8).0[0] > 0.7);
    assert!(push_u.get_pixel(32, 56).0[2] > 0.7);
    let push_d: Rgba32FImage = render_ab_pair(TransitionKind::PushDown, 1.5);
    assert!(push_d.get_pixel(32, 8).0[2] > 0.7);
    assert!(push_d.get_pixel(32, 56).0[0] > 0.7);
    let dip_b: Rgba32FImage = render_ab_pair(TransitionKind::DipBlack, 1.5);
    assert!(dip_b.get_pixel(32, 32).0[0] < 0.05 && dip_b.get_pixel(32, 32).0[2] < 0.05);
    let dip_b_early: Rgba32FImage = render_ab_pair(TransitionKind::DipBlack, 1.25);
    assert!(dip_b_early.get_pixel(32, 32).0[0] > 0.35 && dip_b_early.get_pixel(32, 32).0[2] < 0.1);
    let dip_w: Rgba32FImage = render_ab_pair(TransitionKind::DipWhite, 1.5);
    assert!(dip_w.get_pixel(32, 32).0[0] > 0.95 && dip_w.get_pixel(32, 32).0[2] > 0.95);
    let iris: Rgba32FImage = render_ab_pair(TransitionKind::IrisCircle, 1.5);
    assert!(iris.get_pixel(32, 32).0[2] > 0.7);
    assert!(iris.get_pixel(2, 2).0[0] > 0.7);
    let clock: Rgba32FImage = render_ab_pair(TransitionKind::ClockWipe, 1.5);
    assert!(clock.get_pixel(52, 32).0[2] > 0.7);
    assert!(clock.get_pixel(12, 32).0[0] > 0.7);
    let fwipe: Rgba32FImage = render_ab_pair(TransitionKind::FeatheredWipe, 1.5);
    assert!(fwipe.get_pixel(4, 32).0[2] > 0.8);
    assert!(fwipe.get_pixel(60, 32).0[0] > 0.8);
    assert!((fwipe.get_pixel(32, 32).0[0] - 0.5).abs() < 0.15);
    let whip: Rgba32FImage = render_ab_pair(TransitionKind::WhipPan, 1.5);
    assert!(whip.get_pixel(4, 32).0[0] > whip.get_pixel(60, 32).0[0]);
    let mut lm_sess: VideoSession =
        VideoSession::new(TimelineProject::new("LM".to_string(), 64, 32, 20.0));
    let lvt: u64 = lm_sess.get_project().get_video_tracks()[0].get_id();
    let grad_a: Rgba32FImage = Rgba32FImage::from_fn(64, 32, |x: u32, _y: u32| {
        let v: f32 = x as f32 / 63.0;
        Rgba([v, v, v, 1.0])
    });
    lm_sess.register_memory_source("gradA".to_string(), vec![grad_a]);
    let ca: VideoClip = VideoClip::with_kind(
        0,
        "GradA".to_string(),
        ClipKind::MemoryFrames {
            source_id: "gradA".to_string(),
            fps: 20.0,
        },
        0.0,
        0.0,
        2.0,
    );
    let mut cb: VideoClip = VideoClip::with_kind(
        0,
        "BlueB".to_string(),
        ClipKind::SolidColor {
            rgba: [0.0, 0.0, 0.95, 1.0],
        },
        1.0,
        0.0,
        2.0,
    );
    let mut lm_tr: ClipTransition = ClipTransition::default();
    lm_tr
        .set_kind(TransitionKind::LumaMatte)
        .set_duration_sec(1.0);
    cb.set_transition_in(lm_tr);
    lm_sess.add_video_clip(lvt, ca).unwrap();
    lm_sess.add_video_clip(lvt, cb).unwrap();
    let lm_mid: Rgba32FImage = lm_sess.render_frame_at(1.5).unwrap();
    assert!(lm_mid.get_pixel(4, 16).0[2] > 0.7);
    assert!(lm_mid.get_pixel(60, 16).0[0] > 0.7);
    let mut out_sess: VideoSession =
        VideoSession::new(TimelineProject::new("OutTr".to_string(), 32, 32, 20.0));
    let ovt: u64 = out_sess.get_project().get_video_tracks()[0].get_id();
    let mut out_a: VideoClip = VideoClip::with_kind(
        0,
        "OutA".to_string(),
        ClipKind::SolidColor {
            rgba: [1.0, 0.0, 0.0, 1.0],
        },
        0.0,
        0.0,
        2.0,
    );
    let mut tr_out: ClipTransition = ClipTransition::default();
    tr_out
        .set_kind(TransitionKind::Dissolve)
        .set_duration_sec(1.0);
    out_a.set_transition_out(tr_out);
    let out_b: VideoClip = VideoClip::with_kind(
        0,
        "OutB".to_string(),
        ClipKind::SolidColor {
            rgba: [0.0, 0.0, 1.0, 1.0],
        },
        1.0,
        0.0,
        2.0,
    );
    out_sess.add_video_clip(ovt, out_a).unwrap();
    out_sess.add_video_clip(ovt, out_b).unwrap();
    let out_mid: Rgba32FImage = out_sess.render_frame_at(1.5).unwrap();
    assert!((out_mid.get_pixel(16, 16).0[0] - 0.5).abs() < 0.05);
    assert!((out_mid.get_pixel(16, 16).0[2] - 0.5).abs() < 0.05);
}
