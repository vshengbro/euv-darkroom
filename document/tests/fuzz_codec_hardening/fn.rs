use super::*;

fn wrap_v4_raw(raw: &[u8]) -> Vec<u8> {
    let mut encoder: ZlibEncoder<Vec<u8>> = ZlibEncoder::new(Vec::new(), Compression::fast());
    encoder.write_all(raw).unwrap();
    let compressed: Vec<u8> = encoder.finish().unwrap();
    let mut out: Vec<u8> = b"DRKDOC01".to_vec();
    out.extend_from_slice(&4_u32.to_le_bytes());
    out.extend_from_slice(&compressed);
    out
}

fn unwrap_v4_raw(encoded: &[u8]) -> Vec<u8> {
    let mut decoder: ZlibDecoder<&[u8]> = ZlibDecoder::new(&encoded[12..]);
    let mut raw: Vec<u8> = Vec::new();
    decoder.read_to_end(&mut raw).unwrap();
    raw
}

#[test]
fn exhaustive_wave3_edit_and_smart_filter_edge_dims_and_hdr_fuzz() {
    let shapes: [(u32, u32); 4] = [(1, 1), (1, 32), (32, 1), (16, 16)];
    for (w, h) in shapes {
        let img: Rgba32FImage = Rgba32FImage::from_fn(w, h, |x: u32, y: u32| {
            if (x + y).is_multiple_of(3) {
                Rgba([1.0e6, 0.5, 250.0, 1.0])
            } else if x == 0 && y == 0 {
                Rgba([0.0; 4])
            } else {
                Rgba([0.2, 0.4, 0.6, 1.0])
            }
        });
        let mut doc: Document = Document::new(img).unwrap();
        doc.edit(Edit::SelectColorRange(
            [0.2, 0.4, 0.6],
            0.3,
            SelectionOp::Replace,
        ))
        .unwrap();
        assert!(doc.selection().unwrap().iter().all(|v: &f32| v.is_finite()));
        doc.edit(Edit::SelectLuminosityRange(
            0.0,
            0.2,
            0.7,
            1.0,
            SelectionOp::Replace,
        ))
        .unwrap();
        assert!(doc.selection().unwrap().iter().all(|v: &f32| v.is_finite()));
        doc.edit(Edit::SelectFocusArea(0.25, 0.2, SelectionOp::Replace))
            .unwrap();
        assert!(doc.selection().unwrap().iter().all(|v: &f32| v.is_finite()));
        doc.edit(Edit::Deselect).unwrap();
        doc.edit(Edit::HighPass(2.0)).unwrap();
        doc.edit(Edit::MotionBlur(45.0, 6.0)).unwrap();
        doc.edit(Edit::RadialBlur((0.5, 0.5), 25.0, true)).unwrap();
        doc.edit(Edit::RadialBlur((0.5, 0.5), 25.0, false)).unwrap();
        doc.edit(Edit::DisplacementMap(
            4.0,
            -3.0,
            true,
            2,
            2,
            vec![[0.2, 0.8], [0.8, 0.2], [0.5, 0.5], [1.0, 0.0]],
        ))
        .unwrap();
        doc.edit(Edit::DisplacementMap(
            4.0,
            -3.0,
            false,
            1,
            1,
            vec![[0.7, 0.3]],
        ))
        .unwrap();
        doc.edit(Edit::SaveLayerComp(
            "EdgeComp".into(),
            "fuzz".into(),
            true,
            true,
            true,
        ))
        .unwrap();
        doc.edit(Edit::SetLayerStyleVisible(false)).unwrap();
        doc.edit(Edit::ApplyLayerComp("EdgeComp".into())).unwrap();
        doc.edit(Edit::ConvertToSmartObject).unwrap();
        doc.edit(Edit::AddSmartFilter(SmartFilter::enabled(
            SmartFilterKind::DisplacementMap {
                scale_x: 3.0,
                scale_y: 3.0,
                wrap: true,
                map_width: 2,
                map_height: 2,
                map_rg: vec![[0.25, 0.75]; 4],
            },
        )))
        .unwrap();
        assert!(doc.render().as_raw().iter().all(|v: &f32| v.is_finite()));
    }
    let extreme_hdr: Rgba32FImage = Rgba32FImage::from_fn(8, 8, |x: u32, y: u32| {
        if (x + y).is_multiple_of(2) {
            Rgba([3.0e38, -3.0e38, 1.0e38, 1.0])
        } else {
            Rgba([-2.0e38, 3.0e38, -1.0e38, 0.5])
        }
    });
    let mut hdr_doc: Document = Document::new(extreme_hdr).unwrap();
    hdr_doc
        .edit(Edit::SelectColorRange(
            [1.0, 0.5, 0.2],
            0.4,
            SelectionOp::Replace,
        ))
        .unwrap();
    assert!(
        hdr_doc
            .selection()
            .unwrap()
            .iter()
            .all(|v: &f32| v.is_finite())
    );
    hdr_doc
        .edit(Edit::SelectLuminosityRange(
            0.0,
            0.25,
            0.75,
            1.0,
            SelectionOp::Replace,
        ))
        .unwrap();
    assert!(
        hdr_doc
            .selection()
            .unwrap()
            .iter()
            .all(|v: &f32| v.is_finite())
    );
    hdr_doc
        .edit(Edit::SelectFocusArea(0.3, 0.2, SelectionOp::Replace))
        .unwrap();
    assert!(
        hdr_doc
            .selection()
            .unwrap()
            .iter()
            .all(|v: &f32| v.is_finite())
    );
    hdr_doc.edit(Edit::Rect(1, 1, 4, 4)).unwrap();
    hdr_doc.edit(Edit::Feather(1.5)).unwrap();
    hdr_doc.edit(Edit::HighPass(3.5)).unwrap();
    assert!(
        hdr_doc
            .render()
            .as_raw()
            .iter()
            .all(|v: &f32| v.is_finite())
    );
    hdr_doc.edit(Edit::MotionBlur(30.0, 20.0)).unwrap();
    assert!(
        hdr_doc
            .render()
            .as_raw()
            .iter()
            .all(|v: &f32| v.is_finite())
    );
    hdr_doc
        .edit(Edit::RadialBlur((0.5, 0.5), 60.0, true))
        .unwrap();
    assert!(
        hdr_doc
            .render()
            .as_raw()
            .iter()
            .all(|v: &f32| v.is_finite())
    );
    hdr_doc
        .edit(Edit::RadialBlur((0.5, 0.5), 60.0, false))
        .unwrap();
    assert!(
        hdr_doc
            .render()
            .as_raw()
            .iter()
            .all(|v: &f32| v.is_finite())
    );
    hdr_doc
        .edit(Edit::DisplacementMap(
            4.0,
            4.0,
            true,
            2,
            2,
            vec![[0.1, 0.9]; 4],
        ))
        .unwrap();
    assert!(
        hdr_doc
            .render()
            .as_raw()
            .iter()
            .all(|v: &f32| v.is_finite())
    );
    hdr_doc.edit(Edit::ConvertToSmartObject).unwrap();
    hdr_doc
        .edit(Edit::AddSmartFilter(SmartFilter::new(
            SmartFilterKind::Emboss {
                angle_deg: 45.0,
                height: 2,
                amount: 4.0,
            },
            Blend::Multiply,
            0.5,
            true,
        )))
        .unwrap();
    assert!(
        hdr_doc
            .render()
            .as_raw()
            .iter()
            .all(|v: &f32| v.is_finite())
    );
    let mut bad_px: Rgba32FImage = Rgba32FImage::from_pixel(4, 4, Rgba([0.2, 0.3, 0.4, 1.0]));
    bad_px.put_pixel(0, 0, Rgba([f32::NAN, 0.0, 0.0, 1.0]));
    assert!(Document::new(bad_px).is_err());
    let mut inf_px: Rgba32FImage = Rgba32FImage::from_pixel(4, 4, Rgba([0.2, 0.3, 0.4, 1.0]));
    inf_px.put_pixel(1, 1, Rgba([0.0, f32::INFINITY, f32::NEG_INFINITY, 1.0]));
    assert!(Document::new(inf_px).is_err());
}

#[test]
fn malformed_v4_dproj_chunks_oom_truncation_trailing_and_bitflip_fuzz() {
    let base: Rgba32FImage = Rgba32FImage::from_pixel(8, 8, Rgba([0.2, 0.4, 0.6, 1.0]));
    let mut doc: Document = Document::new(base).unwrap();
    doc.edit(Edit::AddShapeLayer(
        "Shape".into(),
        ShapeLayer::from_path(
            VectorPath::ellipse(4.0, 4.0, 3.0, 3.0),
            Some([0.9, 0.3, 0.1, 1.0]),
            None,
            0.0,
        ),
    ))
    .unwrap();
    doc.edit(Edit::SetVectorMask(Some(VectorMask::from_path(
        VectorPath::rect(1.0, 1.0, 6.0, 6.0),
    ))))
    .unwrap();
    doc.edit(Edit::AddTextLayer(
        "Text".into(),
        TextLayerData::simple("HI".into(), (1.0, 1.0), 8.0, [1.0; 4]),
    ))
    .unwrap();
    doc.edit(Edit::ConvertToSmartObject).unwrap();
    doc.edit(Edit::AddSmartFilter(SmartFilter::enabled(
        SmartFilterKind::DisplacementMap {
            scale_x: 2.0,
            scale_y: 2.0,
            wrap: false,
            map_width: 2,
            map_height: 2,
            map_rg: vec![[0.6, 0.4]; 4],
        },
    )))
    .unwrap();
    doc.edit(Edit::CreateGroup("Folder".into(), vec![1, 2], None))
        .unwrap();
    doc.edit(Edit::AddGuide(Guide::new(
        GuideOrientation::Horizontal,
        4.0,
        [0.0, 1.0, 1.0, 1.0],
    )))
    .unwrap();
    doc.edit(Edit::SaveLayerComp(
        "Main".into(),
        "All chunks".into(),
        true,
        true,
        true,
    ))
    .unwrap();
    let encoded: Vec<u8> = doc.encode().unwrap();
    let reopened: Document = Document::decode(&encoded).unwrap();
    assert_eq!(reopened.render().as_raw(), doc.render().as_raw());
    let raw: Vec<u8> = unwrap_v4_raw(&encoded);
    for magic in [b"GRPS", b"SMRT", b"LYOT", b"COMP"] {
        assert!(raw.windows(4).any(|w: &[u8]| w == magic));
    }
    let step: usize = (encoded.len() / 24).max(1);
    let mut cut: usize = 0;
    while cut < encoded.len() {
        assert!(Document::decode(&encoded[..cut]).is_err());
        cut += step;
    }
    let mut trailing: Vec<u8> = encoded.clone();
    trailing.extend_from_slice(&[9, 8, 7]);
    assert!(Document::decode(&trailing).is_err());
    for bad_tag in [b"COMP", b"LYOT", b"GRPS", b"SMRT", b"JUNK"] {
        let mut with_oom: Vec<u8> = raw.clone();
        with_oom.extend_from_slice(bad_tag);
        with_oom.extend_from_slice(&u32::MAX.to_le_bytes());
        let wrapped: Vec<u8> = wrap_v4_raw(&with_oom);
        assert!(Document::decode(&wrapped).is_err());
    }
    let comp_pos: usize = raw.windows(4).position(|w: &[u8]| w == b"COMP").unwrap();
    let mut dup_comp: Vec<u8> = raw.clone();
    dup_comp.extend_from_slice(&raw[comp_pos..]);
    assert!(Document::decode(&wrap_v4_raw(&dup_comp)).is_err());
    let mut bad_comp_raw: Vec<u8> = raw[..comp_pos].to_vec();
    let bad_comp_json: &[u8] = br#"[{"name":"Bad","comment":"","capture_visibility":true,"capture_position":true,"capture_appearance":true,"entries":[{"layer_name":"L","visible":true,"position":[0,0],"opacity":2.5,"blend":"Normal","style_visible":true}]}]"#;
    bad_comp_raw.extend_from_slice(b"COMP");
    bad_comp_raw.extend_from_slice(&(bad_comp_json.len() as u32).to_le_bytes());
    bad_comp_raw.extend_from_slice(bad_comp_json);
    assert!(Document::decode(&wrap_v4_raw(&bad_comp_raw)).is_err());
    let mut bad_disp_raw: Vec<u8> = raw.clone();
    if let Some(pos) = bad_disp_raw
        .windows(16)
        .position(|w: &[u8]| w == b"displacement_map")
    {
        bad_disp_raw[pos] = b'X';
        assert!(Document::decode(&wrap_v4_raw(&bad_disp_raw)).is_err());
    }
    let mut rng: u64 = 0x5eed_cafe_1234_5678;
    for _ in 0..64 {
        rng = rng.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        let idx: usize = (rng as usize) % encoded.len();
        let mut mutated: Vec<u8> = encoded.clone();
        mutated[idx] ^= ((rng >> 32) as u8).max(1);
        let _: Result<Document, String> = Document::decode(&mutated);
    }
}
