use super::*;

#[test]
fn mask_density_feather_and_unlink_are_non_destructive_and_persist_v4() {
    let base: Rgba32FImage = Rgba32FImage::from_pixel(24, 16, Rgba([0.0, 0.0, 1.0, 1.0]));
    let top: Rgba32FImage = Rgba32FImage::from_fn(24, 16, |x: u32, _: u32| {
        if (4..12).contains(&x) {
            Rgba([1.0, 0.0, 0.0, 1.0])
        } else {
            Rgba([0.0, 1.0, 0.0, 1.0])
        }
    });
    let mut doc: Document = Document::new(base).unwrap();
    doc.edit(Edit::Add("Top".into(), top)).unwrap();
    doc.edit(Edit::Rect(0, 0, 12, 16)).unwrap();
    doc.edit(Edit::RevealSelection).unwrap();
    let stored_mask: Vec<f32> = doc.layers()[1].mask().unwrap().to_vec();
    assert_eq!(doc.render().get_pixel(20, 8).0[2], 1.0);
    doc.edit(Edit::SetMaskDensity(0.5)).unwrap();
    assert_eq!(doc.layers()[1].mask().unwrap(), stored_mask.as_slice());
    let half_px: [f32; 4] = doc.render().get_pixel(20, 8).0;
    assert!((half_px[1] - 0.5).abs() < 1.0e-4);
    assert!((half_px[2] - 0.5).abs() < 1.0e-4);
    doc.edit(Edit::SetMaskDensity(1.0)).unwrap();
    doc.edit(Edit::SetMaskFeather(4.0)).unwrap();
    assert_eq!(doc.layers()[1].mask().unwrap(), stored_mask.as_slice());
    let feathered_edge: [f32; 4] = doc.render().get_pixel(12, 8).0;
    assert!(feathered_edge[1] > 0.1 && feathered_edge[1] < 0.9);
    let feathered_sample: [f32; 4] = doc.sample_composite(12, 8).unwrap();
    assert!((feathered_sample[1] - feathered_edge[1]).abs() < 1.0e-4);
    let feathered_tile: Rgba32FImage = doc.render_region(8, 4, 8, 8).unwrap();
    assert!((feathered_tile.get_pixel(4, 4).0[1] - feathered_edge[1]).abs() < 1.0e-4);
    doc.edit(Edit::SetMaskLinked(false)).unwrap();
    let mask_before_move: Vec<f32> = doc.layers()[1].mask().unwrap().to_vec();
    doc.edit(Edit::Move(6, 0)).unwrap();
    assert_eq!(doc.layers()[1].mask().unwrap(), mask_before_move.as_slice());
    assert!((doc.layers()[1].source_image().get_pixel(10, 8).0[0] - 1.0).abs() < 1.0e-5);
    let encoded: Vec<u8> = doc.encode().unwrap();
    let decoded: Document = Document::decode(&encoded).unwrap();
    assert!((decoded.layers()[1].get_mask_feather() - 4.0).abs() < 1.0e-5);
    assert!(!decoded.layers()[1].get_mask_linked());
    assert_eq!(decoded.render().as_raw(), doc.render().as_raw());
    doc.edit(Edit::SetMaskLinked(true)).unwrap();
    doc.edit(Edit::Move(2, 0)).unwrap();
    assert_ne!(doc.layers()[1].mask().unwrap(), mask_before_move.as_slice());
    doc.edit(Edit::SetMaskDensity(0.5)).unwrap();
    let before_apply: Rgba32FImage = doc.render();
    doc.edit(Edit::ApplyMask).unwrap();
    assert!(doc.layers()[1].mask().is_none());
    assert_eq!(doc.layers()[1].get_mask_density(), 1.0);
    assert_eq!(doc.layers()[1].get_mask_feather(), 0.0);
    let after_apply: Rgba32FImage = doc.render();
    let max_diff: f32 = before_apply
        .as_raw()
        .iter()
        .zip(after_apply.as_raw().iter())
        .map(|(a, b): (&f32, &f32)| (a - b).abs())
        .fold(0.0_f32, f32::max);
    assert!(max_diff < 1.0e-4, "apply mask diff={max_diff}");
}

#[test]
fn blend_if_config_handles_source_and_underlying_gray_and_rgb_channels() {
    let under: Rgba32FImage = Rgba32FImage::from_fn(4, 1, |x: u32, _: u32| match x {
        0 => Rgba([0.0, 0.0, 0.0, 1.0]),
        1 => Rgba([1.0, 0.0, 0.0, 1.0]),
        2 => Rgba([0.0, 1.0, 0.0, 1.0]),
        _ => Rgba([1.0, 1.0, 1.0, 1.0]),
    });
    let over: Rgba32FImage = Rgba32FImage::from_fn(4, 1, |x: u32, _: u32| match x {
        0 => Rgba([0.0, 0.0, 1.0, 1.0]),
        1 => Rgba([0.0, 0.0, 1.0, 1.0]),
        2 => Rgba([0.0, 0.0, 1.0, 1.0]),
        _ => Rgba([0.0, 0.0, 0.0, 1.0]),
    });
    let mut doc: Document = Document::new(under).unwrap();
    doc.edit(Edit::Add("Over".into(), over)).unwrap();
    let mut cfg: BlendIfConfig = BlendIfConfig::default();
    cfg.set_red(BlendIfChannel::new(
        [0.0, 0.0, 1.0, 1.0],
        [0.0, 0.0, 0.4, 0.6],
    ));
    cfg.set_gray(BlendIfChannel::new(
        [0.1, 0.2, 1.0, 1.0],
        [0.0, 0.0, 1.0, 1.0],
    ));
    doc.edit(Edit::SetBlendIfConfig(Some(cfg))).unwrap();
    let rendered: Rgba32FImage = doc.render();
    assert!((rendered.get_pixel(0, 0).0[2] - 1.0).abs() < 1.0e-4);
    assert!((rendered.get_pixel(1, 0).0[0] - 1.0).abs() < 1.0e-4);
    assert!((rendered.get_pixel(1, 0).0[2]).abs() < 1.0e-4);
    assert!((rendered.get_pixel(2, 0).0[2] - 1.0).abs() < 1.0e-4);
    assert!((rendered.get_pixel(3, 0).0[0] - 1.0).abs() < 1.0e-4);
    let tile: Rgba32FImage = doc.render_region(0, 0, 4, 1).unwrap();
    assert_eq!(tile.as_raw(), rendered.as_raw());
    for x in 0..4 {
        let s: [f32; 4] = doc.sample_composite(x, 0).unwrap();
        let r: [f32; 4] = rendered.get_pixel(x, 0).0;
        for c in 0..4 {
            assert!((s[c] - r[c]).abs() < 1.0e-5);
        }
    }
    let encoded: Vec<u8> = doc.encode().unwrap();
    let decoded: Document = Document::decode(&encoded).unwrap();
    assert_eq!(decoded.layers()[1].get_blend_if_config(), Some(cfg));
    assert_eq!(decoded.render().as_raw(), rendered.as_raw());
}

#[test]
fn small_mask_feather_radii_are_nonzero_and_strictly_monotonic() {
    let base: Rgba32FImage = Rgba32FImage::from_pixel(32, 16, Rgba([0.0, 0.0, 0.0, 1.0]));
    let top: Rgba32FImage = Rgba32FImage::from_pixel(32, 16, Rgba([1.0, 1.0, 1.0, 1.0]));
    let mut doc: Document = Document::new(base).unwrap();
    doc.edit(Edit::Add("Top".into(), top)).unwrap();
    doc.edit(Edit::Rect(0, 0, 16, 16)).unwrap();
    doc.edit(Edit::RevealSelection).unwrap();
    let mut prev_out: f32 = 0.0;
    let mut prev_in: f32 = 1.0;
    for r in [0.9_f32, 1.0, 1.1, 1.2, 2.0, 4.0] {
        doc.edit(Edit::SetMaskFeather(r)).unwrap();
        let img: Rgba32FImage = doc.render();
        let out_val: f32 = img.get_pixel(16, 8).0[0];
        let in_val: f32 = img.get_pixel(15, 8).0[0];
        assert!(
            out_val > prev_out + 1.0e-3 && out_val < 0.5,
            "r={r}: out={out_val} prev_out={prev_out}"
        );
        assert!(
            in_val < prev_in - 1.0e-3 && in_val > 0.5,
            "r={r}: in={in_val} prev_in={prev_in}"
        );
        prev_out = out_val;
        prev_in = in_val;
    }
}
