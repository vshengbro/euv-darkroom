use super::*;

#[test]
fn edl_roundtrip_preserves_clips_timecodes_transitions_and_markers() {
    let mut project: TimelineProject =
        TimelineProject::new("Edit & Cut".to_string(), 1920, 1080, 30.0);
    let c1: VideoClip = VideoClip::from_video(
        project.allocate_id(),
        "Opening Shot".to_string(),
        "/media/reel_a.mp4".to_string(),
        0.0,
        2.0,
        6.0,
    );
    let mut c2: VideoClip = VideoClip::from_video(
        project.allocate_id(),
        "Action <2>".to_string(),
        "/media/reel_b.mp4".to_string(),
        4.0,
        10.0,
        15.0,
    );
    let mut tr: ClipTransition = ClipTransition::default();
    tr.set_kind(TransitionKind::Dissolve).set_duration_sec(0.5);
    c2.set_transition_in(tr);
    let vt: &mut VideoTrack = &mut project.get_mut_video_tracks()[0];
    vt.get_mut_clips().push(c1);
    vt.get_mut_clips().push(c2);
    let m_id: u64 = project.allocate_id();
    let mut marker: TimelineMarker = TimelineMarker::new(m_id, 3.0, "Beat Drop".to_string());
    marker.set_comment("Sync & hit".to_string());
    project.get_mut_markers().push(marker);
    let edl: String = project.to_edl();
    assert!(edl.contains("TITLE: Edit & Cut"));
    assert!(edl.contains("FCM: NON-DROP FRAME"));
    assert!(edl.contains("00:00:02:00 00:00:06:00 00:00:00:00 00:00:04:00"));
    assert!(edl.contains("* FROM CLIP NAME: Opening Shot"));
    assert!(edl.contains("* SOURCE FILE: /media/reel_b.mp4"));
    assert!(edl.contains("* LOC: 00:00:03:00"));
    let parsed: TimelineProject = TimelineProject::from_edl(&edl).unwrap();
    assert_eq!(parsed.get_name(), "Edit & Cut");
    assert!((parsed.get_fps() - 30.0).abs() < 1.0e-5);
    let clips: &[VideoClip] = parsed.get_video_tracks()[0].get_clips();
    assert_eq!(clips.len(), 2);
    assert_eq!(clips[0].get_name(), "Opening Shot");
    assert!((clips[0].get_source_in_sec() - 2.0).abs() < 1.0e-3);
    assert!((clips[0].get_source_out_sec() - 6.0).abs() < 1.0e-3);
    assert!((clips[0].get_timeline_start_sec() - 0.0).abs() < 1.0e-3);
    assert_eq!(clips[1].get_name(), "Action <2>");
    assert_eq!(
        clips[1].get_transition_in().get_kind(),
        TransitionKind::Dissolve
    );
    assert!((clips[1].get_transition_in().get_duration_sec() - 0.5).abs() < 0.05);
    assert_eq!(parsed.get_markers().len(), 1);
    assert!((parsed.get_markers()[0].get_time_sec() - 3.0).abs() < 1.0e-3);
    let external_edl: &str = "TITLE: Premiere Seq\nFCM: DROP FRAME\n001  AX       V     C        00:00:01;00 00:00:04;15 00:00:00;00 00:00:03;15\n* FROM CLIP NAME: CameraA.mov\n002  AX       V     W001 030 00:00:05;00 00:00:09;00 00:00:03;15 00:00:07;15\n* FROM CLIP NAME: CameraB.mov\n";
    let ext: TimelineProject = TimelineProject::from_edl(external_edl).unwrap();
    assert_eq!(ext.get_name(), "Premiere Seq");
    assert_eq!(ext.get_video_tracks()[0].get_clips().len(), 2);
    assert_eq!(
        ext.get_video_tracks()[0].get_clips()[1]
            .get_transition_in()
            .get_kind(),
        TransitionKind::WipeLeft
    );
}

#[test]
fn fcpxml_export_produces_well_formed_xml_with_lanes_markers_and_escaping() {
    let mut session: VideoSession = VideoSession::new(TimelineProject::new(
        "A & B <Demo>".to_string(),
        1920,
        1080,
        24.0,
    ));
    let vt1: u64 = session.get_project().get_video_tracks()[0].get_id();
    let vt2: u64 = session.add_video_track("Overlay".to_string(), false);
    let at1: u64 = session.get_project().get_audio_tracks()[0].get_id();
    let mut c1: VideoClip = VideoClip::from_video(
        0,
        "Hero \"Clip\" & 1".to_string(),
        "/media/hero.mp4".to_string(),
        0.0,
        0.0,
        4.0,
    );
    let mut tr: ClipTransition = ClipTransition::default();
    tr.set_kind(TransitionKind::Crossfade).set_duration_sec(0.5);
    c1.set_transition_in(tr);
    session.add_video_clip(vt1, c1).unwrap();
    let title: VideoClip =
        VideoClip::text_clip(0, "Lower 3rd".to_string(), "Hi <All>".to_string(), 1.0, 2.0);
    session.add_video_clip(vt2, title).unwrap();
    let aclip: AudioClip = AudioClip::from_file(
        0,
        "BGM".to_string(),
        "/media/bgm.wav".to_string(),
        0.0,
        0.0,
        4.0,
    );
    session.add_audio_clip(at1, aclip).unwrap();
    let mut mk: TimelineMarker = TimelineMarker::new(0, 2.0, "Mark <1>".to_string());
    mk.set_comment("Note 'quoted'".to_string());
    session.add_marker(mk).unwrap();
    let xml: String = session.get_project().to_fcpxml();
    assert!(xml.starts_with("<?xml version=\"1.0\" encoding=\"UTF-8\"?>"));
    assert!(xml.contains("<!DOCTYPE fcpxml>"));
    assert!(xml.contains("<fcpxml version=\"1.9\">"));
    assert!(xml.contains("A &amp; B &lt;Demo&gt;"));
    assert!(xml.contains("Hero &quot;Clip&quot; &amp; 1"));
    assert!(xml.contains("<asset "));
    assert!(xml.contains("<asset-clip "));
    assert!(xml.contains("lane=\"1\""));
    assert!(xml.contains("lane=\"-1\""));
    assert!(xml.contains("<transition "));
    assert!(xml.contains("<marker "));
    assert!(xml.contains("Note &apos;quoted&apos;"));
    assert!(xml.trim_end().ends_with("</fcpxml>"));
}
