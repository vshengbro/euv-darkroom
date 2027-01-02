use super::*;

#[test]
fn brush_preset_elliptical_tip_scatter_jitter_blend_and_tonal_dodge_burn() {
    let blank: Rgba32FImage = Rgba32FImage::from_pixel(64, 64, Rgba([0.0, 0.0, 0.0, 0.0]));
    let mut horiz_doc: Document = Document::new(blank.clone()).unwrap();
    let mut ellip: BrushPreset = BrushPreset::default();
    ellip.set_radius(16.0);
    ellip.set_hardness(1.0);
    ellip.set_roundness(0.25);
    ellip.set_angle_deg(0.0);
    horiz_doc
        .edit(Edit::BrushStroke(
            vec![(32.0, 32.0)],
            [1.0, 1.0, 1.0, 1.0],
            ellip,
            RetouchBrush::Brush,
        ))
        .unwrap();
    assert!(horiz_doc.active_image().get_pixel(44, 32).0[3] > 0.9);
    assert_eq!(horiz_doc.active_image().get_pixel(32, 44).0[3], 0.0);
    let mut vert_doc: Document = Document::new(blank.clone()).unwrap();
    ellip.set_angle_deg(90.0);
    vert_doc
        .edit(Edit::BrushStroke(
            vec![(32.0, 32.0)],
            [1.0, 1.0, 1.0, 1.0],
            ellip,
            RetouchBrush::Brush,
        ))
        .unwrap();
    assert!(vert_doc.active_image().get_pixel(32, 44).0[3] > 0.9);
    assert_eq!(vert_doc.active_image().get_pixel(44, 32).0[3], 0.0);
    let mut dyn_preset: BrushPreset = BrushPreset::default();
    dyn_preset.set_radius(6.0);
    dyn_preset.set_spacing(0.5);
    dyn_preset.set_scatter(1.5);
    dyn_preset.set_size_jitter(0.5);
    dyn_preset.set_opacity_jitter(0.4);
    dyn_preset.set_flow_jitter(0.4);
    dyn_preset.set_seed(77);
    let mut sc_a: Document = Document::new(blank.clone()).unwrap();
    let mut sc_b: Document = Document::new(blank.clone()).unwrap();
    let mut sc_c: Document = Document::new(blank).unwrap();
    sc_a.edit(Edit::BrushStroke(
        vec![(8.0, 32.0), (56.0, 32.0)],
        [1.0, 0.4, 0.2, 1.0],
        dyn_preset,
        RetouchBrush::Brush,
    ))
    .unwrap();
    sc_b.edit(Edit::BrushStroke(
        vec![(8.0, 32.0), (56.0, 32.0)],
        [1.0, 0.4, 0.2, 1.0],
        dyn_preset,
        RetouchBrush::Brush,
    ))
    .unwrap();
    assert_eq!(sc_a.active_image().as_raw(), sc_b.active_image().as_raw());
    dyn_preset.set_seed(999);
    sc_c.edit(Edit::BrushStroke(
        vec![(8.0, 32.0), (56.0, 32.0)],
        [1.0, 0.4, 0.2, 1.0],
        dyn_preset,
        RetouchBrush::Brush,
    ))
    .unwrap();
    assert_ne!(sc_a.active_image().as_raw(), sc_c.active_image().as_raw());
    let tones: Rgba32FImage = Rgba32FImage::from_fn(40, 20, |x: u32, _: u32| {
        if x < 20 {
            Rgba([0.15, 0.15, 0.15, 1.0])
        } else {
            Rgba([0.85, 0.85, 0.85, 1.0])
        }
    });
    let mut sh_doc: Document = Document::new(tones.clone()).unwrap();
    let mut hi_doc: Document = Document::new(tones).unwrap();
    let mut sh_preset: BrushPreset = BrushPreset::default();
    sh_preset.set_radius(8.0);
    sh_preset.set_tonal_range(TonalRange::Shadows);
    sh_doc
        .edit(Edit::BrushStroke(
            vec![(10.0, 10.0), (30.0, 10.0)],
            [1.0, 1.0, 1.0, 1.0],
            sh_preset,
            RetouchBrush::Dodge,
        ))
        .unwrap();
    let sh_dark_delta: f32 = sh_doc.active_image().get_pixel(10, 10).0[0] - 0.15;
    let sh_bright_delta: f32 = sh_doc.active_image().get_pixel(30, 10).0[0] - 0.85;
    assert!(
        sh_dark_delta > sh_bright_delta * 2.0,
        "shadow dodge dark={sh_dark_delta} bright={sh_bright_delta}"
    );
    let mut hi_preset: BrushPreset = sh_preset;
    hi_preset.set_tonal_range(TonalRange::Highlights);
    hi_doc
        .edit(Edit::BrushStroke(
            vec![(10.0, 10.0), (30.0, 10.0)],
            [1.0, 1.0, 1.0, 1.0],
            hi_preset,
            RetouchBrush::Dodge,
        ))
        .unwrap();
    let hi_dark_delta: f32 = hi_doc.active_image().get_pixel(10, 10).0[0] - 0.15;
    let hi_bright_delta: f32 = hi_doc.active_image().get_pixel(30, 10).0[0] - 0.85;
    assert!(
        hi_bright_delta > hi_dark_delta * 3.0,
        "highlight dodge dark={hi_dark_delta} bright={hi_bright_delta}"
    );
    let mut mult_doc: Document =
        Document::new(Rgba32FImage::from_pixel(32, 32, Rgba([0.8, 0.8, 0.8, 1.0]))).unwrap();
    let mut mult_preset: BrushPreset = BrushPreset::default();
    mult_preset.set_radius(8.0);
    mult_preset.set_blend(Blend::Multiply);
    mult_doc
        .edit(Edit::BrushStroke(
            vec![(16.0, 16.0)],
            [0.5, 0.25, 1.0, 1.0],
            mult_preset,
            RetouchBrush::Brush,
        ))
        .unwrap();
    let mp: [f32; 4] = mult_doc.active_image().get_pixel(16, 16).0;
    assert!((mp[0] - 0.4).abs() < 1.0e-3 && (mp[1] - 0.2).abs() < 1.0e-3);
}

#[test]
fn flood_fill_mixer_brush_and_pattern_stamp_respect_connectivity_and_locks() {
    let split: Rgba32FImage = Rgba32FImage::from_fn(48, 32, |x: u32, _: u32| {
        if (22..26).contains(&x) {
            Rgba([0.9, 0.9, 0.9, 1.0])
        } else {
            Rgba([0.1, 0.2, 0.3, 1.0])
        }
    });
    let mut contig_doc: Document = Document::new(split.clone()).unwrap();
    contig_doc
        .edit(Edit::FloodFill(
            (8, 16),
            [0.9, 0.1, 0.1, 1.0],
            0.05,
            true,
            1.0,
            Blend::Normal,
        ))
        .unwrap();
    assert!((contig_doc.active_image().get_pixel(8, 16).0[0] - 0.9).abs() < 1.0e-4);
    assert!((contig_doc.active_image().get_pixel(24, 16).0[0] - 0.9).abs() < 1.0e-4);
    assert!((contig_doc.active_image().get_pixel(38, 16).0[0] - 0.1).abs() < 1.0e-4);
    let mut global_doc: Document = Document::new(split).unwrap();
    global_doc
        .edit(Edit::FloodFill(
            (8, 16),
            [0.9, 0.1, 0.1, 1.0],
            0.05,
            false,
            1.0,
            Blend::Normal,
        ))
        .unwrap();
    assert!((global_doc.active_image().get_pixel(38, 16).0[0] - 0.9).abs() < 1.0e-4);
    assert!((global_doc.active_image().get_pixel(24, 16).0[1] - 0.9).abs() < 1.0e-4);
    let two_tone: Rgba32FImage = Rgba32FImage::from_fn(64, 32, |x: u32, _: u32| {
        if x < 28 {
            Rgba([1.0, 0.0, 0.0, 1.0])
        } else {
            Rgba([1.0, 1.0, 1.0, 1.0])
        }
    });
    let mut mix_doc: Document = Document::new(two_tone).unwrap();
    let mut mix_preset: BrushPreset = BrushPreset::default();
    mix_preset.set_radius(8.0);
    mix_preset.set_spacing(0.2);
    let mix_cfg: MixerBrushConfig =
        MixerBrushConfig::new(mix_preset, 0.9, 0.0, 0.0, [1.0, 0.0, 0.0, 1.0]);
    mix_doc
        .edit(Edit::MixerBrush(vec![(14.0, 16.0), (48.0, 16.0)], mix_cfg))
        .unwrap();
    let carried: [f32; 4] = mix_doc.active_image().get_pixel(36, 16).0;
    assert!(
        carried[0] > 0.95 && carried[1] < 0.75,
        "mixer brush should carry red into white: {carried:?}"
    );
    let mut pat_doc: Document =
        Document::new(Rgba32FImage::from_pixel(48, 48, Rgba([0.0, 0.0, 0.0, 1.0]))).unwrap();
    let mut pat_preset: BrushPreset = BrushPreset::default();
    pat_preset.set_radius(10.0);
    pat_preset.set_hardness(1.0);
    let checker: Vec<[f32; 4]> = vec![
        [1.0, 0.0, 0.0, 1.0],
        [0.0, 1.0, 0.0, 1.0],
        [0.0, 1.0, 0.0, 1.0],
        [1.0, 0.0, 0.0, 1.0],
    ];
    pat_doc
        .edit(Edit::PatternStamp(
            vec![(24.0, 24.0)],
            pat_preset,
            2,
            2,
            checker.clone(),
            1.0,
            (0.0, 0.0),
        ))
        .unwrap();
    assert!(pat_doc.active_image().get_pixel(24, 24).0[0] > 0.9);
    assert!(pat_doc.active_image().get_pixel(25, 24).0[1] > 0.9);
    assert_eq!(pat_doc.active_image().get_pixel(2, 2).0[0], 0.0);
    pat_doc.edit(Edit::SetLockPixels(true)).unwrap();
    assert!(
        pat_doc
            .edit(Edit::PatternStamp(
                vec![(24.0, 24.0)],
                pat_preset,
                2,
                2,
                checker,
                1.0,
                (0.0, 0.0),
            ))
            .is_err()
    );
    assert!(
        pat_doc
            .edit(Edit::FloodFill(
                (100, 100),
                [1.0; 4],
                0.1,
                true,
                1.0,
                Blend::Normal,
            ))
            .is_err()
    );
}
