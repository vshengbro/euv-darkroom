use super::*;

#[test]
fn subtitle_srt_vtt_ass_parse_serialize_and_cross_convert() {
    let srt_src: &str = "1\r\n00:00:01,250 --> 00:00:03,750\r\nHello World\r\n你好世界\r\n\r\n2\r\n00:00:04,000 --> 00:00:06,500\r\nSecond Cue!\r\n";
    assert_eq!(SubtitleIo::detect_format(srt_src), SubtitleFormat::Srt);
    let cues: Vec<SubtitleCue> = SubtitleIo::parse(srt_src, SubtitleFormat::Srt).unwrap();
    assert_eq!(cues.len(), 2);
    assert!((cues[0].get_start_sec() - 1.25).abs() < 1.0e-5);
    assert!((cues[0].get_end_sec() - 3.75).abs() < 1.0e-5);
    assert_eq!(cues[0].get_text(), "Hello World\n你好世界");
    assert_eq!(cues[1].get_text(), "Second Cue!");

    let srt_out: String = SubtitleIo::serialize(&cues, SubtitleFormat::Srt);
    let srt_rt: Vec<SubtitleCue> = SubtitleIo::parse(&srt_out, SubtitleFormat::Srt).unwrap();
    assert_eq!(srt_rt.len(), 2);
    assert_eq!(srt_rt[0].get_text(), cues[0].get_text());

    let vtt_src: &str = "WEBVTT\n\nNOTE ignore this comment\n\n00:01.500 --> 00:03.250 align:center\nLine A\nLine B\n\n00:00:05.000 --> 00:00:07.125\nFinal\n";
    assert_eq!(SubtitleIo::detect_format(vtt_src), SubtitleFormat::Vtt);
    let vtt_cues: Vec<SubtitleCue> = SubtitleIo::parse(vtt_src, SubtitleFormat::Vtt).unwrap();
    assert_eq!(vtt_cues.len(), 2);
    assert!((vtt_cues[0].get_start_sec() - 1.5).abs() < 1.0e-5);
    assert_eq!(vtt_cues[0].get_text(), "Line A\nLine B");
    let vtt_out: String = SubtitleIo::serialize(&vtt_cues, SubtitleFormat::Vtt);
    assert!(vtt_out.starts_with("WEBVTT"));
    let vtt_rt: Vec<SubtitleCue> = SubtitleIo::parse(&vtt_out, SubtitleFormat::Vtt).unwrap();
    assert_eq!(vtt_rt.len(), 2);
    assert_eq!(vtt_rt[1].get_text(), "Final");

    let ass_out: String = SubtitleIo::serialize(&cues, SubtitleFormat::Ass);
    assert_eq!(SubtitleIo::detect_format(&ass_out), SubtitleFormat::Ass);
    assert!(ass_out.contains("[Events]"));
    assert!(ass_out.contains("Dialogue:"));
    let ass_rt: Vec<SubtitleCue> = SubtitleIo::parse(&ass_out, SubtitleFormat::Ass).unwrap();
    assert_eq!(ass_rt.len(), 2);
    assert!((ass_rt[0].get_start_sec() - 1.25).abs() < 0.02);
    assert_eq!(ass_rt[0].get_text(), "Hello World\n你好世界");
}

#[test]
fn subtitle_burn_in_and_aa_text_shadow_wrap_spacing_and_cjk_render() {
    let mut session: VideoSession =
        VideoSession::new(TimelineProject::new("Sub".to_string(), 240, 140, 20.0));
    let vt: u64 = session.get_project().get_video_tracks()[0].get_id();
    session
        .add_video_clip(
            vt,
            VideoClip::with_kind(
                0,
                "BG".to_string(),
                ClipKind::SolidColor {
                    rgba: [0.05, 0.08, 0.12, 1.0],
                },
                0.0,
                0.0,
                5.0,
            ),
        )
        .unwrap();
    let srt: &str = "1\n00:00:01,000 --> 00:00:03,000\nHELLO 中文字幕\n";
    let sub_tid: u64 = session
        .import_subtitles("MainSub".to_string(), srt, SubtitleFormat::Srt)
        .unwrap();
    let exported: String = session
        .export_subtitles(sub_tid, SubtitleFormat::Vtt)
        .unwrap();
    assert!(exported.contains("HELLO 中文字幕"));

    let before: Rgba32FImage = session.render_frame_at(0.5).unwrap();
    let during: Rgba32FImage = session.render_frame_at(2.0).unwrap();
    let after: Rgba32FImage = session.render_frame_at(3.5).unwrap();
    let bright_count = |img: &Rgba32FImage| -> usize {
        img.pixels()
            .filter(|p: &&Rgba<f32>| p.0[0] > 0.7 && p.0[1] > 0.7 && p.0[2] > 0.7)
            .count()
    };
    assert_eq!(bright_count(&before), 0);
    assert!(bright_count(&during) > 20);
    assert_eq!(bright_count(&after), 0);

    let mut aa_sess: VideoSession =
        VideoSession::new(TimelineProject::new("AA".to_string(), 160, 100, 20.0));
    let t_aa: u64 = aa_sess.get_project().get_video_tracks()[0].get_id();
    let mut style_aa: TextStyle = TextStyle::default();
    style_aa
        .set_text("O".to_string())
        .set_font_size(36)
        .set_color([1.0, 1.0, 1.0, 1.0])
        .set_bg_color([0.0, 0.0, 0.0, 0.0])
        .set_pos_x(0.5)
        .set_pos_y(0.5)
        .set_stroke_px(3);
    aa_sess
        .add_video_clip(
            t_aa,
            VideoClip::with_kind(
                0,
                "AA".to_string(),
                ClipKind::TextOverlay(style_aa),
                0.0,
                0.0,
                1.0,
            ),
        )
        .unwrap();
    let aa_img: Rgba32FImage = aa_sess.render_frame_at(0.2).unwrap();
    let mid_tones: usize = aa_img
        .pixels()
        .filter(|p: &&Rgba<f32>| p.0[0] > 0.05 && p.0[0] < 0.95)
        .count();
    assert!(
        mid_tones > 0,
        "supersampled anti-aliasing must produce smooth edge coverage"
    );

    let mut sh_sess: VideoSession =
        VideoSession::new(TimelineProject::new("Shadow".to_string(), 160, 100, 20.0));
    let t_bg: u64 = sh_sess.get_project().get_video_tracks()[0].get_id();
    let t_fg: u64 = sh_sess.add_video_track("Text".to_string(), false);
    sh_sess
        .add_video_clip(
            t_bg,
            VideoClip::with_kind(
                0,
                "White".to_string(),
                ClipKind::SolidColor {
                    rgba: [1.0, 1.0, 1.0, 1.0],
                },
                0.0,
                0.0,
                1.0,
            ),
        )
        .unwrap();
    let mut style_sh: TextStyle = TextStyle::default();
    style_sh
        .set_text("H".to_string())
        .set_font_size(28)
        .set_color([0.9, 0.1, 0.1, 1.0])
        .set_bg_color([0.0, 0.0, 0.0, 0.0])
        .set_stroke_px(0)
        .set_pos_x(0.5)
        .set_pos_y(0.5)
        .set_shadow_color([0.0, 0.0, 0.0, 0.85])
        .set_shadow_offset_x(6.0)
        .set_shadow_offset_y(6.0)
        .set_shadow_blur_px(2.0);
    sh_sess
        .add_video_clip(
            t_fg,
            VideoClip::with_kind(
                0,
                "ShadowText".to_string(),
                ClipKind::TextOverlay(style_sh),
                0.0,
                0.0,
                1.0,
            ),
        )
        .unwrap();
    let sh_img: Rgba32FImage = sh_sess.render_frame_at(0.2).unwrap();
    let dark_shadow: usize = sh_img
        .pixels()
        .filter(|p: &&Rgba<f32>| p.0[0] < 0.7 && (p.0[0] - p.0[2]).abs() < 0.1)
        .count();
    assert!(
        dark_shadow > 10,
        "drop shadow must darken background pixels"
    );

    let render_bounds = |style: TextStyle| -> (u32, u32) {
        let mut s: VideoSession =
            VideoSession::new(TimelineProject::new("B".to_string(), 240, 160, 20.0));
        let tid: u64 = s.get_project().get_video_tracks()[0].get_id();
        s.add_video_clip(
            tid,
            VideoClip::with_kind(
                0,
                "T".to_string(),
                ClipKind::TextOverlay(style),
                0.0,
                0.0,
                1.0,
            ),
        )
        .unwrap();
        let img: Rgba32FImage = s.render_frame_at(0.2).unwrap();
        let mut min_x: u32 = 240;
        let mut max_x: u32 = 0;
        let mut min_y: u32 = 160;
        let mut max_y: u32 = 0;
        for y in 0..160u32 {
            for x in 0..240u32 {
                if img.get_pixel(x, y).0[0] > 0.2 {
                    min_x = min_x.min(x);
                    max_x = max_x.max(x);
                    min_y = min_y.min(y);
                    max_y = max_y.max(y);
                }
            }
        }
        (max_x.saturating_sub(min_x), max_y.saturating_sub(min_y))
    };

    let mut tight: TextStyle = TextStyle::default();
    tight
        .set_text("AB".to_string())
        .set_font_size(21)
        .set_bg_color([0.0; 4])
        .set_stroke_px(0)
        .set_pos_x(0.5)
        .set_pos_y(0.5)
        .set_letter_spacing(0.0);
    let mut wide: TextStyle = tight.clone();
    wide.set_letter_spacing(16.0);
    let (tight_w, _): (u32, u32) = render_bounds(tight);
    let (wide_w, _): (u32, u32) = render_bounds(wide);
    assert!(
        wide_w >= tight_w + 10,
        "letter spacing must widen text: tight={tight_w} wide={wide_w}"
    );

    let mut one_line: TextStyle = TextStyle::default();
    one_line
        .set_text("SHORT".to_string())
        .set_font_size(18)
        .set_bg_color([0.0; 4])
        .set_stroke_px(0)
        .set_pos_x(0.5)
        .set_pos_y(0.5)
        .set_max_width_frac(0.4);
    let mut wrapped: TextStyle = one_line.clone();
    wrapped.set_text("HELLO WORLD WRAPPING TEXT LINE".to_string());
    let (_, one_h): (u32, u32) = render_bounds(one_line);
    let (_, wrap_h): (u32, u32) = render_bounds(wrapped);
    assert!(
        wrap_h > one_h + 12,
        "wrapping must span multiple lines: one_h={one_h} wrap_h={wrap_h}"
    );

    let render_cjk = |ch: &str| -> Vec<f32> {
        let mut s: VideoSession =
            VideoSession::new(TimelineProject::new("CJK".to_string(), 64, 64, 20.0));
        let tid: u64 = s.get_project().get_video_tracks()[0].get_id();
        let mut st: TextStyle = TextStyle::default();
        st.set_text(ch.to_string())
            .set_font_size(28)
            .set_bg_color([0.0; 4])
            .set_stroke_px(0)
            .set_pos_x(0.5)
            .set_pos_y(0.5);
        s.add_video_clip(
            tid,
            VideoClip::with_kind(0, "C".to_string(), ClipKind::TextOverlay(st), 0.0, 0.0, 1.0),
        )
        .unwrap();
        s.render_frame_at(0.2)
            .unwrap()
            .pixels()
            .map(|p: &Rgba<f32>| p.0[0])
            .collect()
    };
    let g_zhong: Vec<f32> = render_cjk("中");
    let g_wen: Vec<f32> = render_cjk("文");
    let sum_zhong: f32 = g_zhong.iter().copied().sum();
    let diff_cjk: f32 = g_zhong
        .iter()
        .zip(g_wen.iter())
        .map(|(a, b): (&f32, &f32)| (a - b).abs())
        .sum();
    assert!(sum_zhong > 10.0, "CJK glyph must render non-empty coverage");
    assert!(
        diff_cjk > 5.0,
        "distinct CJK glyphs must render distinct bitmaps"
    );
}
