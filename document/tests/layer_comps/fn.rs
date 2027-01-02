use super::*;

#[test]
fn layer_comps_capture_restore_visibility_position_appearance_undo_and_v4() {
    let base: Rgba32FImage = Rgba32FImage::from_pixel(64, 64, Rgba([0.1, 0.1, 0.1, 1.0]));
    let mut doc: Document = Document::new(base).unwrap();
    let red_sq: Rgba32FImage = Rgba32FImage::from_fn(64, 64, |x: u32, y: u32| {
        if (20..32).contains(&x) && (20..32).contains(&y) {
            Rgba([0.9, 0.1, 0.1, 1.0])
        } else {
            Rgba([0.0; 4])
        }
    });
    doc.edit(Edit::Add("RedBox".into(), red_sq)).unwrap();
    let blue_sq: Rgba32FImage = Rgba32FImage::from_fn(64, 64, |x: u32, y: u32| {
        if (36..48).contains(&x) && (20..32).contains(&y) {
            Rgba([0.1, 0.2, 0.95, 1.0])
        } else {
            Rgba([0.0; 4])
        }
    });
    doc.edit(Edit::Add("BlueSmart".into(), blue_sq)).unwrap();
    doc.edit(Edit::ConvertToSmartObject).unwrap();
    let mut st: LayerStyle = LayerStyle::default();
    st.set_drop_shadow(Some(DropShadowStyle::new(4, 4, 3, [1.0, 1.0, 0.0, 0.9])));
    doc.edit(Edit::SetLayerStyle(Some(st))).unwrap();
    doc.edit(Edit::SaveLayerComp(
        "Comp A".into(),
        "Hero default".into(),
        true,
        true,
        true,
    ))
    .unwrap();
    let render_a: Rgba32FImage = doc.render();
    assert!(render_a.get_pixel(25, 25).0[0] > 0.85);
    assert!(render_a.get_pixel(49, 33).0[1] > 0.15);
    doc.edit(Edit::Select(1)).unwrap();
    doc.edit(Edit::Toggle).unwrap();
    doc.edit(Edit::Move(10, 8)).unwrap();
    doc.edit(Edit::Select(2)).unwrap();
    doc.edit(Edit::Move(-12, 10)).unwrap();
    doc.edit(Edit::Opacity(0.4)).unwrap();
    doc.edit(Edit::Blend(Blend::Screen)).unwrap();
    doc.edit(Edit::SetLayerStyleVisible(false)).unwrap();
    assert!(doc.layers()[2].get_style().is_some());
    assert!(!doc.layers()[2].get_style_visible());
    doc.edit(Edit::SaveLayerComp(
        "Comp B".into(),
        "Alt state".into(),
        true,
        true,
        true,
    ))
    .unwrap();
    let render_b: Rgba32FImage = doc.render();
    assert_ne!(render_a.as_raw(), render_b.as_raw());
    assert!(render_b.get_pixel(25, 25).0[0] < 0.2);
    doc.edit(Edit::ApplyLayerComp("Comp A".into())).unwrap();
    assert!(doc.layers()[1].get_visible());
    assert_eq!(doc.layers()[1].get_position(), (0, 0));
    assert_eq!(doc.layers()[2].get_position(), (0, 0));
    assert!((doc.layers()[2].get_opacity() - 1.0).abs() < 1.0e-6);
    assert_eq!(doc.layers()[2].get_blend(), Blend::Normal);
    assert!(doc.layers()[2].get_style_visible());
    assert_eq!(doc.render().as_raw(), render_a.as_raw());
    doc.edit(Edit::ApplyLayerComp("Comp B".into())).unwrap();
    assert!(!doc.layers()[1].get_visible());
    assert_eq!(doc.layers()[1].get_position(), (10, 8));
    assert_eq!(doc.layers()[2].get_position(), (-12, 10));
    assert!((doc.layers()[2].get_opacity() - 0.4).abs() < 1.0e-6);
    assert_eq!(doc.layers()[2].get_blend(), Blend::Screen);
    assert!(!doc.layers()[2].get_style_visible());
    assert_eq!(doc.render().as_raw(), render_b.as_raw());
    assert!(doc.undo());
    assert_eq!(doc.render().as_raw(), render_a.as_raw());
    assert!(doc.redo());
    assert_eq!(doc.render().as_raw(), render_b.as_raw());
    doc.edit(Edit::SaveLayerComp(
        "VisOnly".into(),
        "".into(),
        true,
        false,
        false,
    ))
    .unwrap();
    doc.edit(Edit::ApplyLayerComp("Comp A".into())).unwrap();
    doc.edit(Edit::ApplyLayerComp("VisOnly".into())).unwrap();
    assert!(!doc.layers()[1].get_visible());
    assert_eq!(doc.layers()[2].get_position(), (0, 0));
    assert!((doc.layers()[2].get_opacity() - 1.0).abs() < 1.0e-6);
    let encoded: Vec<u8> = doc.encode().unwrap();
    let mut decoder: ZlibDecoder<&[u8]> = ZlibDecoder::new(&encoded[12..]);
    let mut raw_v4: Vec<u8> = Vec::new();
    decoder.read_to_end(&mut raw_v4).unwrap();
    assert!(raw_v4.windows(4).any(|w: &[u8]| w == b"COMP"));
    let mut decoded: Document = Document::decode(&encoded).unwrap();
    assert_eq!(decoded.layer_comps().len(), 3);
    assert_eq!(
        decoded.layer_comp("Comp A").unwrap().get_comment(),
        "Hero default"
    );
    decoded.edit(Edit::ApplyLayerComp("Comp B".into())).unwrap();
    assert_eq!(decoded.render().as_raw(), render_b.as_raw());
    decoded
        .edit(Edit::RemoveLayerComp("VisOnly".into()))
        .unwrap();
    assert_eq!(decoded.layer_comps().len(), 2);
    assert!(
        decoded
            .edit(Edit::ApplyLayerComp("Missing".into()))
            .is_err()
    );
    assert!(
        decoded
            .edit(Edit::RemoveLayerComp("Missing".into()))
            .is_err()
    );
    assert!(
        decoded
            .edit(Edit::SaveLayerComp("".into(), "".into(), true, true, true))
            .is_err()
    );
}
