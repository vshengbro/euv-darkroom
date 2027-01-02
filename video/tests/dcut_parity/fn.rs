use super::*;

#[test]
fn legacy_dcut_parses_crop_mask_motion_and_keyframed_strength_directives() {
    let kv_dcut: &str = "source=/tmp/clip.mp4\nwidth=1920\nheight=1080\nfps=30\nstart=1.0\nend=5.0\nplayhead=2.5\ncrop=192,108,960,540\nmask=out:100,100,400,200~12@smooth:1.0:3.0:500,300\neffect=blur@1.0=0:3.0=100:5.0=50\n";
    let proj: TimelineProject = TimelineProject::from_legacy_dcut(kv_dcut).unwrap();
    let clip: &VideoClip = &proj.get_video_tracks()[0].get_clips()[0];
    assert!((clip.get_crop().get_x() - 0.1).abs() < 1.0e-4);
    assert!((clip.get_crop().get_y() - 0.1).abs() < 1.0e-4);
    assert!((clip.get_crop().get_width() - 0.5).abs() < 1.0e-4);
    assert!((clip.get_crop().get_height() - 0.5).abs() < 1.0e-4);
    assert_eq!(clip.get_masks().len(), 1);
    let mask: &VideoMask = &clip.get_masks()[0];
    assert!(mask.get_invert());
    assert!((mask.get_feather_px() - 12.0).abs() < 1.0e-4);
    assert_eq!(mask.get_keyframes().len(), 2);
    assert_eq!(mask.get_keyframes()[0].get_interp(), KeyframeInterp::Smooth);
    assert!(mask.get_keyframes()[1].get_tx() > 0.1);
    assert!(clip.evaluate_param(AnimParam::BlurRadius, 2.0) > 4.0);
    assert!(clip.evaluate_param(AnimParam::BlurRadius, 0.0).abs() < 0.2);
    let record_dcut: &str = "DARKROOM-CUT 1\nride.mp4\n1000:0123456789abcdef\n2.0\n8.0\ndenoise-strong@75\n0,0,1920,1080\n200,150,400,300~8@hold:2.0:5.0:600,450\naudio:150:250:500\n3.5\n-\n";
    let proj_rec: TimelineProject = TimelineProject::from_legacy_dcut(record_dcut).unwrap();
    let rec_clip: &VideoClip = &proj_rec.get_video_tracks()[0].get_clips()[0];
    assert!((rec_clip.get_source_in_sec() - 2.0).abs() < 1.0e-5);
    assert!((rec_clip.get_source_out_sec() - 8.0).abs() < 1.0e-5);
    assert!((rec_clip.get_volume() - 1.5).abs() < 1.0e-4);
    assert!((rec_clip.get_fade_in_sec() - 0.25).abs() < 1.0e-4);
    assert!((rec_clip.get_fade_out_sec() - 0.5).abs() < 1.0e-4);
    assert!(rec_clip.get_grade().denoise().is_some());
    assert_eq!(rec_clip.get_masks().len(), 1);
    assert_eq!(
        rec_clip.get_masks()[0].get_keyframes()[0].get_interp(),
        KeyframeInterp::Hold
    );
    assert!((proj_rec.get_playhead_sec() - 1.5).abs() < 1.0e-4);
}
