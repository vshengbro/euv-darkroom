use super::*;

#[test]
fn curves_channel_mixer_selective_color_and_photo_filter_match_oracles() {
    let base: Rgba32FImage = Rgba32FImage::from_fn(4, 1, |x: u32, _: u32| match x {
        0 => Rgba([0.8, 0.2, 0.1, 1.0]),
        1 => Rgba([0.214, 0.214, 0.214, 1.0]),
        2 => Rgba([0.05, 0.5, 0.85, 1.0]),
        _ => Rgba([1.5, 0.5, 0.25, 1.0]),
    });
    let mut doc: Document = Document::new(base.clone()).unwrap();
    doc.edit(Edit::AddAdjustment(
        "Curves".into(),
        LayerAdjustment::Curves {
            master: vec![(0.0, 0.0), (0.5, 0.75), (1.0, 1.0)],
            red: vec![],
            green: vec![],
            blue: vec![],
        },
    ))
    .unwrap();
    let curved: Rgba32FImage = doc.render();
    assert!(curved.get_pixel(1, 0).0[0] > base.get_pixel(1, 0).0[0] + 0.1);
    assert!(curved.get_pixel(3, 0).0[0] > 1.4);
    let mut mix_doc: Document = Document::new(base.clone()).unwrap();
    mix_doc
        .edit(Edit::AddAdjustment(
            "SwapRB".into(),
            LayerAdjustment::ChannelMixer {
                red: [0.0, 0.0, 1.0, 0.0],
                green: [0.0, 1.0, 0.0, 0.0],
                blue: [1.0, 0.0, 0.0, 0.0],
                monochrome: false,
            },
        ))
        .unwrap();
    let swapped: [f32; 4] = mix_doc.render().get_pixel(0, 0).0;
    assert!((swapped[0] - 0.1).abs() < 1.0e-5);
    assert!((swapped[1] - 0.2).abs() < 1.0e-5);
    assert!((swapped[2] - 0.8).abs() < 1.0e-5);
    mix_doc
        .edit(Edit::SetAdjustment(Some(LayerAdjustment::ChannelMixer {
            red: [0.25, 0.5, 0.25, 0.05],
            green: [0.0, 1.0, 0.0, 0.0],
            blue: [0.0, 0.0, 1.0, 0.0],
            monochrome: true,
        })))
        .unwrap();
    let mono: [f32; 4] = mix_doc.render().get_pixel(0, 0).0;
    let expected_mono: f32 = 0.8 * 0.25 + 0.2 * 0.5 + 0.1 * 0.25 + 0.05;
    assert!((mono[0] - expected_mono).abs() < 1.0e-5);
    assert!((mono[1] - expected_mono).abs() < 1.0e-5);
    assert!((mono[2] - expected_mono).abs() < 1.0e-5);
    let pure_red: Rgba32FImage = Rgba32FImage::from_pixel(2, 2, Rgba([1.0, 0.0, 0.0, 1.0]));
    let mut sel_abs: Document = Document::new(pure_red.clone()).unwrap();
    let mut sel_rel: Document = Document::new(pure_red).unwrap();
    let mut bands: [[f32; 4]; 9] = [[0.0; 4]; 9];
    bands[0] = [0.5, 0.0, 0.0, 0.0];
    sel_abs
        .edit(Edit::AddAdjustment(
            "SelAbs".into(),
            LayerAdjustment::SelectiveColor {
                method_absolute: true,
                adjustments: bands,
            },
        ))
        .unwrap();
    sel_rel
        .edit(Edit::AddAdjustment(
            "SelRel".into(),
            LayerAdjustment::SelectiveColor {
                method_absolute: false,
                adjustments: bands,
            },
        ))
        .unwrap();
    assert!(sel_abs.render().get_pixel(0, 0).0[0] < 0.35);
    assert!(sel_rel.render().get_pixel(0, 0).0[0] > 0.95);
    let mut pf_pres: Document = Document::new(base.clone()).unwrap();
    pf_pres
        .edit(Edit::AddAdjustment(
            "WarmPres".into(),
            LayerAdjustment::PhotoFilter {
                color: [1.0, 0.45, 0.05],
                density: 0.5,
                preserve_luminosity: true,
            },
        ))
        .unwrap();
    let mut pf_raw: Document = Document::new(base.clone()).unwrap();
    pf_raw
        .edit(Edit::AddAdjustment(
            "WarmRaw".into(),
            LayerAdjustment::PhotoFilter {
                color: [1.0, 0.45, 0.05],
                density: 0.5,
                preserve_luminosity: false,
            },
        ))
        .unwrap();
    let p_in: [f32; 4] = base.get_pixel(1, 0).0;
    let p_pres: [f32; 4] = pf_pres.render().get_pixel(1, 0).0;
    let p_raw: [f32; 4] = pf_raw.render().get_pixel(1, 0).0;
    let luma_in: f32 = 0.2126 * p_in[0] + 0.7152 * p_in[1] + 0.0722 * p_in[2];
    let luma_pres: f32 = 0.2126 * p_pres[0] + 0.7152 * p_pres[1] + 0.0722 * p_pres[2];
    let luma_raw: f32 = 0.2126 * p_raw[0] + 0.7152 * p_raw[1] + 0.0722 * p_raw[2];
    assert!(p_pres[0] > p_pres[2]);
    assert!((luma_pres - luma_in).abs() < 1.0e-4);
    assert!(luma_raw < luma_in - 0.02);
}

#[test]
fn color_lookup_cube_parser_1d_and_3d_tetrahedral_and_errors() {
    let cube_3d: &str = "\
# Swap R and B channels in 3D cube
TITLE \"SwapRB\"
DOMAIN_MIN 0.0 0.0 0.0
DOMAIN_MAX 1.0 1.0 1.0
LUT_3D_SIZE 2
0.0 0.0 0.0
0.0 0.0 1.0
0.0 1.0 0.0
0.0 1.0 1.0
1.0 0.0 0.0
1.0 0.0 1.0
1.0 1.0 0.0
1.0 1.0 1.0
";
    let lut3d: LayerAdjustment = LayerAdjustment::from_cube_str(cube_3d).unwrap();
    let img: Rgba32FImage = Rgba32FImage::from_pixel(2, 2, Rgba([0.7, 0.25, 0.05, 1.0]));
    let mut doc: Document = Document::new(img).unwrap();
    doc.edit(Edit::AddAdjustment("LUT3D".into(), lut3d))
        .unwrap();
    let out: [f32; 4] = doc.render().get_pixel(0, 0).0;
    assert!((out[0] - 0.05).abs() < 1.0e-3);
    assert!((out[1] - 0.25).abs() < 1.0e-3);
    assert!((out[2] - 0.7).abs() < 1.0e-3);
    let cube_1d: &str = "\
TITLE \"Invert1D\"
LUT_1D_SIZE 2
1.0 1.0 1.0
0.0 0.0 0.0
";
    let lut1d: LayerAdjustment = LayerAdjustment::from_cube_str(cube_1d).unwrap();
    doc.edit(Edit::SetAdjustment(Some(lut1d))).unwrap();
    let inv_out: [f32; 4] = doc.render().get_pixel(0, 0).0;
    assert!(inv_out[2] > inv_out[0]);
    assert!(LayerAdjustment::from_cube_str("LUT_3D_SIZE 2\n0 0 0\n").is_err());
    assert!(LayerAdjustment::from_cube_str("LUT_3D_SIZE 1\n0 0 0\n").is_err());
    assert!(LayerAdjustment::from_cube_str("NOT_A_CUBE").is_err());
}

#[test]
fn fill_layers_per_channel_adjustments_and_v4_roundtrip() {
    let transparent: Rgba32FImage = Rgba32FImage::from_pixel(8, 8, Rgba([0.0, 0.0, 0.0, 0.0]));
    let mut doc: Document = Document::new(transparent).unwrap();
    doc.edit(Edit::AddAdjustment(
        "Solid".into(),
        LayerAdjustment::SolidColorFill {
            color: [0.8, 0.3, 0.1, 1.0],
        },
    ))
    .unwrap();
    let solid_px: [f32; 4] = doc.render().get_pixel(4, 4).0;
    assert!((solid_px[0] - 0.8).abs() < 1.0e-5);
    assert!((solid_px[3] - 1.0).abs() < 1.0e-5);
    doc.edit(Edit::AddAdjustment(
        "GradFill".into(),
        LayerAdjustment::GradientFillLayer {
            start: (0.0, 0.5),
            end: (1.0, 0.5),
            shape: GradientFillShape::Linear,
            stops: vec![(0.0, [0.0, 0.0, 0.0, 1.0]), (1.0, [1.0, 1.0, 1.0, 1.0])],
        },
    ))
    .unwrap();
    let grad_img: Rgba32FImage = doc.render();
    assert!(grad_img.get_pixel(7, 4).0[0] > grad_img.get_pixel(0, 4).0[0] + 0.7);
    doc.edit(Edit::AddAdjustment(
        "Pattern".into(),
        LayerAdjustment::PatternFillLayer {
            width: 2,
            height: 2,
            pixels: vec![
                [1.0, 0.0, 0.0, 1.0],
                [0.0, 1.0, 0.0, 1.0],
                [0.0, 0.0, 1.0, 1.0],
                [1.0, 1.0, 0.0, 1.0],
            ],
            scale: 1.0,
            offset: (0.0, 0.0),
        },
    ))
    .unwrap();
    let pat_img: Rgba32FImage = doc.render();
    assert!((pat_img.get_pixel(0, 0).0[0] - 1.0).abs() < 1.0e-5);
    assert!((pat_img.get_pixel(2, 0).0[0] - 1.0).abs() < 1.0e-5);
    assert!((pat_img.get_pixel(1, 0).0[1] - 1.0).abs() < 1.0e-5);
    assert!((pat_img.get_pixel(0, 1).0[2] - 1.0).abs() < 1.0e-5);
    doc.edit(Edit::AddAdjustment(
        "LevelsCh".into(),
        LayerAdjustment::LevelsChannels {
            master: [0.0, 1.0, 1.0, 0.0, 1.0],
            red: [0.0, 1.0, 1.0, 0.0, 0.5],
            green: [0.0, 1.0, 1.0, 0.0, 1.0],
            blue: [0.0, 1.0, 1.0, 0.0, 1.0],
        },
    ))
    .unwrap();
    let lv_px: [f32; 4] = doc.render().get_pixel(0, 0).0;
    assert!(lv_px[0] < 0.35);
    doc.edit(Edit::AddAdjustment(
        "HslCh".into(),
        LayerAdjustment::HslChannels {
            master: [0.0, 0.0, 0.0],
            bands: [
                [0.0, 0.0, 0.0],
                [0.0, 0.0, 0.0],
                [0.0, -1.0, 0.0],
                [0.0, 0.0, 0.0],
                [0.0, 0.0, 0.0],
                [0.0, 0.0, 0.0],
            ],
            colorize: false,
        },
    ))
    .unwrap();
    let hsl_green: [f32; 4] = doc.render().get_pixel(1, 0).0;
    assert!((hsl_green[0] - hsl_green[1]).abs() < 1.0e-3);
    doc.edit(Edit::AddAdjustment(
        "BalEx".into(),
        LayerAdjustment::ColorBalanceEx {
            shadows: [0.0; 3],
            midtones: [0.3, -0.1, -0.2],
            highlights: [0.0; 3],
            preserve_luminosity: true,
        },
    ))
    .unwrap();
    doc.edit(Edit::AddAdjustment(
        "GMapN".into(),
        LayerAdjustment::GradientMapStops {
            stops: vec![
                (0.0, [0.0, 0.0, 0.2]),
                (0.3, [0.1, 0.5, 0.8]),
                (0.7, [0.9, 0.6, 0.1]),
                (1.0, [1.0, 1.0, 0.9]),
            ],
        },
    ))
    .unwrap();
    let rendered: Rgba32FImage = doc.render();
    let encoded: Vec<u8> = doc.encode().unwrap();
    let decoded: Document = Document::decode(&encoded).unwrap();
    assert_eq!(decoded.render().as_raw(), rendered.as_raw());
}
