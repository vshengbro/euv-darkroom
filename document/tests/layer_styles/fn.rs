use super::*;

#[test]
fn stroke_positions_inside_center_outside_place_ring_accurately() {
    let base: Rgba32FImage = Rgba32FImage::from_fn(48, 48, |x: u32, y: u32| {
        if (14..34).contains(&x) && (14..34).contains(&y) {
            Rgba([0.2, 0.2, 0.2, 1.0])
        } else {
            Rgba([0.0, 0.0, 0.0, 0.0])
        }
    });
    let mut outside_doc: Document = Document::new(base.clone()).unwrap();
    outside_doc
        .edit(Edit::SetLayerStyle(Some(LayerStyle::with_stroke_position(
            4,
            StrokePosition::Outside,
            [1.0, 0.0, 0.0, 1.0],
        ))))
        .unwrap();
    let out_img: Rgba32FImage = outside_doc.render();
    assert!(out_img.get_pixel(11, 24).0[0] > 0.9);
    assert!((out_img.get_pixel(15, 24).0[0] - 0.2).abs() < 1.0e-4);
    let mut inside_doc: Document = Document::new(base.clone()).unwrap();
    inside_doc
        .edit(Edit::SetLayerStyle(Some(LayerStyle::with_stroke_position(
            4,
            StrokePosition::Inside,
            [0.0, 1.0, 0.0, 1.0],
        ))))
        .unwrap();
    let in_img: Rgba32FImage = inside_doc.render();
    assert_eq!(in_img.get_pixel(11, 24).0[3], 0.0);
    assert!(in_img.get_pixel(15, 24).0[1] > 0.9);
    assert!((in_img.get_pixel(24, 24).0[1] - 0.2).abs() < 1.0e-4);
    let mut center_doc: Document = Document::new(base).unwrap();
    center_doc
        .edit(Edit::SetLayerStyle(Some(LayerStyle::with_stroke_position(
            4,
            StrokePosition::Center,
            [0.0, 0.0, 1.0, 1.0],
        ))))
        .unwrap();
    let ctr_img: Rgba32FImage = center_doc.render();
    assert!(ctr_img.get_pixel(13, 24).0[2] > 0.9);
    assert!(ctr_img.get_pixel(14, 24).0[2] > 0.9);
    assert!((ctr_img.get_pixel(24, 24).0[2] - 0.2).abs() < 1.0e-4);
}

#[test]
fn inner_shadow_inner_glow_bevel_satin_and_overlays_render_and_roundtrip_v4() {
    let base: Rgba32FImage = Rgba32FImage::from_fn(48, 48, |x: u32, y: u32| {
        if (10..38).contains(&x) && (10..38).contains(&y) {
            Rgba([0.5, 0.5, 0.5, 1.0])
        } else {
            Rgba([0.0, 0.0, 0.0, 0.0])
        }
    });
    let mut shadow_doc: Document = Document::new(base.clone()).unwrap();
    let mut shadow_style: LayerStyle = LayerStyle::default();
    shadow_style.set_inner_shadow(Some(InnerShadowStyle::with_offset(
        4,
        4,
        3,
        [0.0, 0.0, 0.0, 0.9],
    )));
    shadow_doc
        .edit(Edit::SetLayerStyle(Some(shadow_style)))
        .unwrap();
    let sh_img: Rgba32FImage = shadow_doc.render();
    assert_eq!(sh_img.get_pixel(4, 24).0[3], 0.0);
    assert!(sh_img.get_pixel(11, 11).0[0] < 0.35);
    assert!(sh_img.get_pixel(35, 35).0[0] > sh_img.get_pixel(11, 11).0[0] + 0.1);
    let mut glow_doc: Document = Document::new(base.clone()).unwrap();
    let mut glow_style: LayerStyle = LayerStyle::default();
    glow_style.set_inner_glow(Some(InnerGlowStyle::new(
        5,
        0.0,
        [1.0, 1.0, 0.0, 0.9],
        Blend::Screen,
        false,
    )));
    glow_doc
        .edit(Edit::SetLayerStyle(Some(glow_style)))
        .unwrap();
    let gl_img: Rgba32FImage = glow_doc.render();
    assert!(gl_img.get_pixel(11, 24).0[0] > gl_img.get_pixel(24, 24).0[0] + 0.1);
    let mut bevel_a: Document = Document::new(base.clone()).unwrap();
    let mut bevel_b: Document = Document::new(base.clone()).unwrap();
    let bevel: BevelEmbossStyle =
        BevelEmbossStyle::inner_bevel(3.0, 4, [1.0, 1.0, 1.0, 0.9], [0.0, 0.0, 0.0, 0.9]);
    let mut style_a: LayerStyle = LayerStyle::default();
    style_a.set_global_light(GlobalLight::new(135.0, 30.0));
    style_a.set_bevel_emboss(Some(bevel));
    let mut style_b: LayerStyle = LayerStyle::default();
    style_b.set_global_light(GlobalLight::new(-45.0, 30.0));
    style_b.set_bevel_emboss(Some(bevel));
    bevel_a.edit(Edit::SetLayerStyle(Some(style_a))).unwrap();
    bevel_b.edit(Edit::SetLayerStyle(Some(style_b))).unwrap();
    let img_a: Rgba32FImage = bevel_a.render();
    let img_b: Rgba32FImage = bevel_b.render();
    assert!(img_a.get_pixel(11, 11).0[0] > img_a.get_pixel(36, 36).0[0] + 0.05);
    assert!(img_b.get_pixel(36, 36).0[0] > img_b.get_pixel(11, 11).0[0] + 0.05);
    let mut full_doc: Document = Document::new(base).unwrap();
    let mut full_style: LayerStyle = LayerStyle::with_drop_shadow(2, 2, 4, [0.0, 0.0, 0.0, 0.5]);
    full_style.set_satin(Some(SatinStyle::new(
        3,
        3,
        3,
        [0.2, 0.0, 0.4, 0.4],
        Blend::Multiply,
        false,
    )));
    full_style.set_color_overlay(Some(ColorOverlayStyle::new(
        [0.9, 0.2, 0.1, 0.5],
        Blend::Normal,
    )));
    full_style.set_gradient_overlay(Some(GradientOverlayStyle::new(
        (0.0, 0.0),
        (1.0, 0.0),
        GradientFillShape::Linear,
        vec![(0.0, [0.0, 0.0, 1.0, 0.5]), (1.0, [1.0, 1.0, 0.0, 0.5])],
        0.5,
        Blend::Screen,
    )));
    full_style.set_pattern_overlay(Some(PatternOverlayStyle::new(
        2,
        2,
        vec![
            [1.0, 1.0, 1.0, 0.5],
            [0.0, 0.0, 0.0, 0.5],
            [0.0, 0.0, 0.0, 0.5],
            [1.0, 1.0, 1.0, 0.5],
        ],
        1.0,
        (0.0, 0.0),
        0.3,
        Blend::Overlay,
    )));
    full_doc
        .edit(Edit::SetLayerStyle(Some(full_style)))
        .unwrap();
    let full_render: Rgba32FImage = full_doc.render();
    let encoded: Vec<u8> = full_doc.encode().unwrap();
    let decoded: Document = Document::decode(&encoded).unwrap();
    assert_eq!(decoded.render().as_raw(), full_render.as_raw());
}

#[test]
fn small_radius_blur_styles_are_nonzero_and_monotonic() {
    let base: Rgba32FImage = Rgba32FImage::from_fn(32, 32, |x: u32, y: u32| {
        if (10..22).contains(&x) && (10..22).contains(&y) {
            Rgba([0.3, 0.3, 0.3, 1.0])
        } else {
            Rgba([0.0, 0.0, 0.0, 0.0])
        }
    });
    let mut glow1: Document = Document::new(base.clone()).unwrap();
    glow1
        .edit(Edit::SetLayerStyle(Some(LayerStyle::with_outer_glow(
            1,
            2.0,
            [1.0, 1.0, 0.0, 1.0],
        ))))
        .unwrap();
    let g1_px: [f32; 4] = glow1.render().get_pixel(9, 16).0;
    assert!(g1_px[3] > 0.05 && g1_px[0] > 0.5, "glow r=1 px={g1_px:?}");
    let mut glow2: Document = Document::new(base.clone()).unwrap();
    glow2
        .edit(Edit::SetLayerStyle(Some(LayerStyle::with_outer_glow(
            2,
            2.0,
            [1.0, 1.0, 0.0, 1.0],
        ))))
        .unwrap();
    let g2_px: [f32; 4] = glow2.render().get_pixel(9, 16).0;
    assert!(
        g2_px[3] > g1_px[3],
        "glow r=2 alpha {} should exceed r=1 alpha {}",
        g2_px[3],
        g1_px[3]
    );
    let mut sh1: Document = Document::new(base.clone()).unwrap();
    sh1.edit(Edit::SetLayerStyle(Some(LayerStyle::with_drop_shadow(
        0,
        0,
        1,
        [0.0, 0.0, 0.0, 1.0],
    ))))
    .unwrap();
    assert!(sh1.render().get_pixel(9, 16).0[3] > 0.05);
    let mut ig1: Document = Document::new(base).unwrap();
    let mut ig_style: LayerStyle = LayerStyle::default();
    ig_style.set_inner_glow(Some(InnerGlowStyle::new(
        1,
        0.0,
        [1.0, 0.0, 0.0, 1.0],
        Blend::Screen,
        false,
    )));
    ig1.edit(Edit::SetLayerStyle(Some(ig_style))).unwrap();
    assert!(ig1.render().get_pixel(10, 16).0[0] > 0.35);
}
