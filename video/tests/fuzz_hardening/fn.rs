use super::*;

#[test]
fn exhaustive_fuzz_malformed_parsers_and_extreme_nle_inputs_never_panic() {
    let garbage_inputs: [&str; 12] = [
        "",
        "   \n\t\r\n",
        "{not valid json",
        "DARKROOM-CUT 1\n",
        "DARKROOM-CUT 1\n-\n0\nNaN\nInf\nblur@NaN=Inf:1e999=-999\nNaN,Inf,0,0\nout:999999,999999,-5,0~NaN@smooth:NaN:Inf:a,b\naudio:NaN:Inf:-1\nNaN\n-\n",
        "source=a.mp4\nstart=NaN\nend=-5\ncrop=1,2\nmask=out:0,0,0,0~-99@hold:\neffect=blur@abc=def\n",
        "TITLE: Broken\n001 AX V C 99:99:99:99 00:00:00:00 00:00:00:00 00:00:00:00\n002 AX V D 99999999999999999999 00:00:00:00 00:00:01:00\n* LOC: bad\n",
        "000000000000000000000000000000000000000000",
        "1\n00:00:00,000 --> 99:99:99,999\nHello\n\n2\ninvalid --> line\n",
        "WEBVTT\n\nNaN --> Inf\n\0\0\0",
        "[Events]\nDialogue: 0,bad,bad,Default,,0,0,0,,{\\an8}Hi",
        "source=x.mp4\nwidth=9999999999\nheight=0\nfps=0\nplayhead=-100\n",
    ];
    for raw in garbage_inputs {
        let _: Result<TimelineProject, String> = TimelineProject::from_json(raw);
        let _: Result<TimelineProject, String> = TimelineProject::from_legacy_dcut(raw);
        let _: Result<TimelineProject, String> = TimelineProject::from_edl(raw);
        for fmt in [
            SubtitleFormat::Srt,
            SubtitleFormat::Vtt,
            SubtitleFormat::Ass,
        ] {
            let _: Result<Vec<SubtitleCue>, String> = SubtitleIo::parse(raw, fmt);
        }
    }
    let tiny_images: Vec<Rgba32FImage> = vec![
        Rgba32FImage::new(0, 0),
        Rgba32FImage::from_pixel(
            1,
            1,
            Rgba([f32::NAN, f32::INFINITY, f32::NEG_INFINITY, f32::NAN]),
        ),
        Rgba32FImage::from_pixel(1, 16, Rgba([0.5, 0.5, 0.5, 1.0])),
        Rgba32FImage::from_pixel(16, 1, Rgba([0.2, 0.8, 0.4, 1.0])),
    ];
    let extreme_effects: Vec<VideoEffect> = vec![
        VideoEffect::GaussianBlur { radius: f32::NAN },
        VideoEffect::GaussianBlur { radius: 9999.0 },
        VideoEffect::MotionBlur {
            angle_deg: f32::INFINITY,
            distance_px: f32::NAN,
            samples: 0,
        },
        VideoEffect::RadialBlur {
            center_x: f32::NAN,
            center_y: f32::INFINITY,
            strength: f32::NAN,
            spin: true,
            samples: 0,
        },
        VideoEffect::Bloom {
            threshold: f32::NAN,
            radius: f32::INFINITY,
            intensity: f32::NAN,
        },
        VideoEffect::Halation {
            threshold: -5.0,
            radius: 0.0,
            intensity: f32::INFINITY,
            warmth: f32::NAN,
        },
        VideoEffect::Vignette {
            amount: f32::NAN,
            midpoint: f32::INFINITY,
            feather: -1.0,
            roundness: f32::NAN,
        },
        VideoEffect::ChromaticAberration {
            strength: f32::NAN,
            radial: true,
        },
        VideoEffect::LensDistortion {
            k1: f32::NAN,
            k2: f32::INFINITY,
            zoom: 0.0,
        },
        VideoEffect::DropShadow {
            offset_x: f32::NAN,
            offset_y: f32::INFINITY,
            blur_radius: -2.0,
            color: [f32::NAN, 0.0, 0.0, f32::INFINITY],
        },
        VideoEffect::CornerPin {
            top_left: [f32::NAN, 0.0],
            top_right: [1.0, 0.0],
            bottom_right: [1.0, 1.0],
            bottom_left: [0.0, 1.0],
        },
    ];
    for img in &tiny_images {
        for fx in &extreme_effects {
            let out: Rgba32FImage = fx.apply(img);
            assert_eq!(out.dimensions(), img.dimensions());
            assert!(out.as_raw().iter().all(|v: &f32| v.is_finite()));
        }
        let _: Motion4Dof = VideoTracker::estimate_4dof_motion(img, img, 4);
        let _: Vec<SceneCut> =
            VideoTracker::detect_scene_cuts(&[img.clone(), img.clone()], f64::NAN, f32::NAN);
        let _: Result<Vec<Rgba32FImage>, String> =
            VideoTracker::stabilize_sequence(&[img.clone(), img.clone()], 0, 4);
    }
    let mut session: VideoSession =
        VideoSession::new(TimelineProject::new("Fuzz".to_string(), 32, 32, 30.0));
    let vt: u64 = session.get_project().get_video_tracks()[0].get_id();
    let mut clip: VideoClip = VideoClip::with_kind(
        0,
        "Extreme".to_string(),
        ClipKind::SolidColor {
            rgba: [0.5, 0.5, 0.5, 1.0],
        },
        0.0,
        0.0,
        2.0,
    );
    clip.set_keyframe(
        AnimParam::Opacity,
        ScalarKeyframe::new(
            0.0,
            f32::NAN,
            KeyframeInterp::Bezier {
                out_x: f32::NAN,
                out_y: f32::INFINITY,
                in_x: -5.0,
                in_y: 5.0,
            },
        ),
    );
    clip.set_keyframe(
        AnimParam::RotationDeg,
        ScalarKeyframe::new(1.0, f32::INFINITY, KeyframeInterp::Smooth),
    );
    clip.set_keyframe(
        AnimParam::ScaleX,
        ScalarKeyframe::new(0.5, 0.0, KeyframeInterp::Linear),
    );
    let cid: u64 = session.add_video_clip(vt, clip).unwrap();
    assert!(session.trim_clip(cid, 0.0, 2.0, f64::NAN).is_err());
    assert!(session.trim_clip(cid, 0.0, 2.0, -1.0).is_err());
    assert!(session.trim_clip(cid, 0.0, 2.0, 1.0e9).is_err());
    assert!(session.render_frame_at(f64::NAN).is_err());
    assert!(session.render_frame_at(-1.0).is_err());
    let rendered: Rgba32FImage = session.render_frame_at(0.5).unwrap();
    assert_eq!(rendered.dimensions(), (32, 32));
    assert!(rendered.as_raw().iter().all(|v: &f32| v.is_finite()));
    let nan_pcm: Vec<f32> = vec![f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 0.0, 0.0, 0.0];
    let _: Vec<(f64, f64)> = AudioIo::detect_silence_regions(&nan_pcm, 8000, 1, f32::NAN, f64::NAN);
    let _: Result<LoudnessReport, String> = AudioIo::measure_loudness_pcm(&nan_pcm, 1, 8000);
}

#[test]
fn non_finite_opacity_crop_and_audio_params_with_empty_keyframes_render_finitely() {
    let mut session: VideoSession = VideoSession::new(TimelineProject::new(
        "EmptyKfFuzz".to_string(),
        32,
        32,
        30.0,
    ));
    let vt: u64 = session.get_project().get_video_tracks()[0].get_id();
    let mut clip: VideoClip = VideoClip::with_kind(
        0,
        "PoisonedEmptyKf".to_string(),
        ClipKind::SolidColor {
            rgba: [0.6, 0.3, 0.2, 1.0],
        },
        0.0,
        0.0,
        2.0,
    );
    clip.set_opacity(f32::NAN);
    assert!(clip.effective_opacity_at(0.5).is_finite());
    assert!((clip.effective_opacity_at(0.5) - 1.0).abs() < 1.0e-5);
    clip.set_opacity(f32::INFINITY);
    assert!(clip.effective_opacity_at(0.5).is_finite());
    clip.set_opacity(f32::NEG_INFINITY);
    assert!(clip.effective_opacity_at(0.5).is_finite());
    clip.set_opacity(f32::NAN);
    let mut bad_crop: CropRect = CropRect::default();
    bad_crop
        .set_x(f32::NAN)
        .set_y(f32::INFINITY)
        .set_width(f32::NAN)
        .set_height(f32::NEG_INFINITY);
    clip.set_crop(bad_crop);
    let eff_crop: CropRect = clip.effective_crop_at(0.5);
    assert!(eff_crop.get_x().is_finite() && (0.0..=0.99).contains(&eff_crop.get_x()));
    assert!(eff_crop.get_y().is_finite() && (0.0..=0.99).contains(&eff_crop.get_y()));
    assert!(eff_crop.get_width().is_finite() && (0.01..=1.0).contains(&eff_crop.get_width()));
    assert!(eff_crop.get_height().is_finite() && (0.01..=1.0).contains(&eff_crop.get_height()));
    clip.set_volume(f32::NAN);
    assert!(clip.effective_volume_at(0.5).is_finite());
    let mut aclip: AudioClip = AudioClip::from_file(
        1,
        "BadAudio".to_string(),
        "/tmp/a.wav".to_string(),
        0.0,
        0.0,
        1.0,
    );
    aclip.set_gain(f32::NAN).set_pan(f32::INFINITY);
    assert!(aclip.effective_gain_at(0.5).is_finite());
    assert!(aclip.effective_pan_at(0.5).is_finite());
    session.add_video_clip(vt, clip).unwrap();
    let rendered: Rgba32FImage = session.render_frame_at(0.5).unwrap();
    assert_eq!(rendered.dimensions(), (32, 32));
    assert!(rendered.as_raw().iter().all(|v: &f32| v.is_finite()));
}
