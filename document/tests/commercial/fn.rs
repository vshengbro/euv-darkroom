use super::*;

#[test]
fn non_destructive_adjustment_layer_and_v4_roundtrip() {
    let base: Rgba32FImage = Rgba32FImage::from_pixel(8, 8, Rgba([0.25, 0.5, 0.75, 1.0]));
    let mut doc: Document = Document::new(base).unwrap();
    doc.edit(Edit::AddAdjustment(
        "Exposure +1".into(),
        LayerAdjustment::Exposure {
            exposure: 1.0,
            offset: 0.0,
            gamma: 1.0,
        },
    ))
    .unwrap();
    let rendered: Rgba32FImage = doc.render();
    let px: [f32; 4] = rendered.get_pixel(4, 4).0;
    assert!((px[0] - 0.5).abs() < 1.0e-4);
    assert!((px[1] - 1.0).abs() < 1.0e-4);
    assert!((px[2] - 1.5).abs() < 1.0e-4);
    let encoded: Vec<u8> = doc.encode().unwrap();
    let decoded: Document = Document::decode(&encoded).unwrap();
    assert_eq!(decoded.render().as_raw(), rendered.as_raw());
    assert!(doc.history_entries().len() >= 2);
}

#[test]
fn lasso_magic_wand_and_saved_channels_preserve_weights() {
    let mut img: Rgba32FImage = Rgba32FImage::from_pixel(16, 16, Rgba([0.1, 0.1, 0.1, 1.0]));
    for y in 4..12 {
        for x in 4..12 {
            img.put_pixel(x, y, Rgba([0.9, 0.2, 0.1, 1.0]));
        }
    }
    let mut doc: Document = Document::new(img).unwrap();
    doc.edit(Edit::MagicWand(
        (6, 6),
        0.05,
        true,
        false,
        SelectionOp::Replace,
    ))
    .unwrap();
    assert_eq!(doc.selection().unwrap()[6 * 16 + 6], 1.0);
    assert_eq!(doc.selection().unwrap()[0], 0.0);
    doc.edit(Edit::SaveChannel("Subject".into())).unwrap();
    assert_eq!(doc.saved_channels(), vec!["Subject".to_owned()]);
    doc.edit(Edit::Deselect).unwrap();
    assert!(doc.selection().is_none());
    doc.edit(Edit::LoadChannel("Subject".into(), SelectionOp::Replace))
        .unwrap();
    assert_eq!(doc.selection().unwrap()[6 * 16 + 6], 1.0);
    doc.edit(Edit::Lasso(
        vec![(2.0, 2.0), (14.0, 2.0), (14.0, 14.0), (2.0, 14.0)],
        SelectionOp::Replace,
    ))
    .unwrap();
    assert_eq!(doc.selection().unwrap()[8 * 16 + 8], 1.0);
    assert_eq!(doc.selection().unwrap()[0], 0.0);
}

#[test]
fn retouch_healing_liquify_transform_and_canvas_size_work_cleanly() {
    let mut img: Rgba32FImage = Rgba32FImage::from_pixel(24, 24, Rgba([0.4, 0.4, 0.4, 1.0]));
    img.put_pixel(12, 12, Rgba([1.0, 0.0, 0.0, 1.0]));
    let mut doc: Document = Document::new(img).unwrap();
    doc.edit(Edit::SpotHeal((12, 12), 2.5, 0.5)).unwrap();
    let healed: [f32; 4] = doc.active_image().get_pixel(12, 12).0;
    assert!((healed[0] - 0.4).abs() < 0.08);
    assert!((healed[1] - 0.4).abs() < 0.08);
    doc.edit(Edit::FreeTransform(
        (2.0, -1.0),
        (1.0, 1.0),
        15.0,
        (0.0, 0.0),
        ResampleFilter::Bicubic,
    ))
    .unwrap();
    doc.edit(Edit::Liquify(
        vec![(10.0, 10.0), (14.0, 10.0)],
        4.0,
        0.5,
        LiquifyMode::Push,
    ))
    .unwrap();
    doc.edit(Edit::CanvasSize(
        32,
        28,
        CanvasAnchor::Center,
        [0.0, 0.0, 0.0, 1.0],
    ))
    .unwrap();
    assert_eq!(doc.active_image().dimensions(), (32, 28));
}

#[test]
fn hdr_blends_shade_empty_preview_and_feather_bounds_are_safe() {
    let bottom: Rgba32FImage = Rgba32FImage::from_pixel(4, 4, Rgba([-0.5, 2.5, 0.5, 1.0]));
    let top: Rgba32FImage = Rgba32FImage::from_pixel(4, 4, Rgba([0.8, 1.0, 2.0, 1.0]));
    let mut doc: Document = Document::new(bottom).unwrap();
    doc.edit(Edit::Add("Top".into(), top)).unwrap();
    for &blend in Blend::all() {
        doc.edit(Edit::Blend(blend)).unwrap();
        let out: Rgba32FImage = doc.render();
        assert!(out.as_raw().iter().all(|v: &f32| v.is_finite()));
    }
    doc.edit(Edit::Ellipse(0, 0, 4, 4)).unwrap();
    let mut empty: RgbaImage = RgbaImage::new(0, 0);
    doc.shade_selection(&mut empty);
    assert!(doc.edit(Edit::Feather(1000.0)).is_err());
    doc.edit(Edit::Feather(0.0)).unwrap();
}

#[test]
fn frequency_separation_splits_low_and_high_and_reconstructs_losslessly() {
    let orig: Rgba32FImage = Rgba32FImage::from_fn(24, 24, |x: u32, y: u32| {
        let low_r: f32 = 0.2 + 0.4 * (x as f32 / 24.0);
        let low_g: f32 = 0.3 + 0.3 * (y as f32 / 24.0);
        let detail: f32 = if (x + y).is_multiple_of(2) {
            0.08
        } else {
            -0.08
        };
        Rgba([low_r + detail, low_g - detail, 0.35 + detail * 0.5, 1.0])
    });
    let mut doc: Document = Document::new(orig.clone()).unwrap();
    let before: Rgba32FImage = doc.render();
    doc.edit(Edit::FrequencySeparation(3)).unwrap();
    assert_eq!(doc.layers().len(), 3);
    assert!(!doc.layers()[0].get_visible());
    assert_eq!(doc.layers()[1].get_blend(), Blend::Normal);
    assert_eq!(doc.layers()[2].get_blend(), Blend::LinearLight);
    let after: Rgba32FImage = doc.render();
    let max_err: f32 = before
        .as_raw()
        .iter()
        .zip(after.as_raw().iter())
        .map(|(a, b): (&f32, &f32)| (a - b).abs())
        .fold(0.0_f32, f32::max);
    assert!(max_err < 1.0e-4, "frequency separation max_err={max_err}");
    let low_img: &Rgba32FImage = doc.layers()[1].source_image();
    let diff_orig: f32 = (orig.get_pixel(12, 12).0[0] - orig.get_pixel(13, 12).0[0]).abs();
    let diff_low: f32 = (low_img.get_pixel(12, 12).0[0] - low_img.get_pixel(13, 12).0[0]).abs();
    assert!(diff_low < diff_orig * 0.5);
    assert!(doc.undo());
    assert_eq!(doc.layers().len(), 1);
    assert!(doc.layers()[0].get_visible());
}

#[test]
fn edge_refine_selection_snaps_rough_mask_to_sharp_luminance_boundary() {
    let img: Rgba32FImage = Rgba32FImage::from_fn(32, 16, |x: u32, _y: u32| {
        if x < 16 {
            Rgba([0.05, 0.05, 0.05, 1.0])
        } else {
            Rgba([0.85, 0.85, 0.85, 1.0])
        }
    });
    let mut doc: Document = Document::new(img).unwrap();
    doc.edit(Edit::Rect(0, 0, 19, 16)).unwrap();
    doc.edit(Edit::EdgeRefineSelection(3, 0.01)).unwrap();
    let sel: &[f32] = doc.selection().unwrap();
    let inside: f32 = sel[8 * 32 + 14];
    let spilled: f32 = sel[8 * 32 + 17];
    assert!(inside > 0.85, "inside={inside}");
    assert!(spilled < 0.25, "spilled={spilled}");
}

#[test]
fn clipped_adjustment_propagates_base_clip_and_sample_composite_matches_styled_render() {
    let base: Rgba32FImage = Rgba32FImage::from_fn(8, 8, |x: u32, _y: u32| {
        if x < 4 {
            Rgba([0.5, 0.2, 0.1, 1.0])
        } else {
            Rgba([0.0, 0.0, 0.0, 0.0])
        }
    });
    let top: Rgba32FImage = Rgba32FImage::from_pixel(8, 8, Rgba([0.0, 0.0, 1.0, 1.0]));
    let mut doc: Document = Document::new(base).unwrap();
    doc.edit(Edit::AddAdjustment(
        "Exp".into(),
        LayerAdjustment::Exposure {
            exposure: 1.0,
            offset: 0.0,
            gamma: 1.0,
        },
    ))
    .unwrap();
    doc.edit(Edit::ToggleClipping).unwrap();
    doc.edit(Edit::Add("Top".into(), top)).unwrap();
    doc.edit(Edit::ToggleClipping).unwrap();
    let rendered: Rgba32FImage = doc.render();
    assert!((rendered.get_pixel(2, 4).0[2] - 1.0).abs() < 1.0e-5);
    assert!((rendered.get_pixel(2, 4).0[3] - 1.0).abs() < 1.0e-5);
    assert_eq!(rendered.get_pixel(6, 4).0[3], 0.0);
    doc.edit(Edit::Select(0)).unwrap();
    doc.edit(Edit::SetLayerStyle(Some(LayerStyle::with_stroke(
        2,
        [1.0, 1.0, 0.0, 1.0],
    ))))
    .unwrap();
    let styled_render: Rgba32FImage = doc.render();
    let stroke_px: [f32; 4] = styled_render.get_pixel(4, 4).0;
    assert!(stroke_px[0] > 0.5 && stroke_px[3] > 0.5);
    let sampled: [f32; 4] = doc.sample_composite(4, 4).unwrap();
    for c in 0..4 {
        assert!((sampled[c] - stroke_px[c]).abs() < 1.0e-5);
    }
}

#[test]
fn merge_down_clears_baked_effects_and_channels_survive_geometry_edits() {
    let base: Rgba32FImage = Rgba32FImage::from_fn(8, 8, |x: u32, _y: u32| {
        if x < 4 {
            Rgba([0.8, 0.4, 0.2, 1.0])
        } else {
            Rgba([0.0, 0.0, 0.0, 0.0])
        }
    });
    let top: Rgba32FImage = Rgba32FImage::from_pixel(8, 8, Rgba([0.2, 0.6, 0.4, 0.5]));
    let mut doc: Document = Document::new(base).unwrap();
    doc.edit(Edit::SetFillOpacity(0.5)).unwrap();
    doc.edit(Edit::SetLayerStyle(Some(LayerStyle::with_stroke(
        1,
        [1.0, 0.0, 0.0, 1.0],
    ))))
    .unwrap();
    doc.edit(Edit::Add("Top".into(), top)).unwrap();
    let before_merge: Rgba32FImage = doc.render();
    doc.edit(Edit::MergeDown).unwrap();
    let after_merge: Rgba32FImage = doc.render();
    assert_eq!(doc.layers()[0].get_fill_opacity(), 1.0);
    assert!(doc.layers()[0].get_style().is_none());
    assert!(doc.layers()[0].get_blend_if().is_none());
    let max_diff: f32 = before_merge
        .as_raw()
        .iter()
        .zip(after_merge.as_raw().iter())
        .map(|(a, b): (&f32, &f32)| (a - b).abs())
        .fold(0.0_f32, f32::max);
    assert!(max_diff < 1.0e-4, "merge_down double applied: {max_diff}");
    doc.edit(Edit::Rect(0, 0, 4, 4)).unwrap();
    doc.edit(Edit::SaveChannel("ROI".into())).unwrap();
    doc.edit(Edit::Resize(16, 12)).unwrap();
    doc.edit(Edit::LoadChannel("ROI".into(), SelectionOp::Replace))
        .unwrap();
    assert_eq!(doc.selection().unwrap().len(), 16 * 12);
    doc.edit(Edit::Rotate).unwrap();
    doc.edit(Edit::LoadChannel("ROI".into(), SelectionOp::Replace))
        .unwrap();
    assert_eq!(doc.selection().unwrap().len(), 12 * 16);
    doc.edit(Edit::Crop(1, 1, 6, 8)).unwrap();
    doc.edit(Edit::LoadChannel("ROI".into(), SelectionOp::Replace))
        .unwrap();
    assert_eq!(doc.selection().unwrap().len(), 6 * 8);
    let edge: Rgba32FImage = Rgba32FImage::from_fn(8, 8, |x: u32, _y: u32| {
        if x < 4 {
            Rgba([1.0, 0.5, 0.25, 1.0])
        } else {
            Rgba([0.0, 0.0, 0.0, 0.0])
        }
    });
    let mut edge_doc: Document = Document::new(edge).unwrap();
    edge_doc.edit(Edit::Resize(4, 4)).unwrap();
    for px in edge_doc.active_image().pixels() {
        if px[3] > 1.0e-4 {
            assert!((px[0] - 1.0).abs() < 1.0e-4);
            assert!((px[1] - 0.5).abs() < 1.0e-4);
        }
    }
}

#[test]
fn lock_pixels_lock_alpha_and_wide_stroke_style_behave_accurately() {
    let base: Rgba32FImage = Rgba32FImage::from_fn(80, 80, |x: u32, y: u32| {
        if (36..44).contains(&x) && (36..44).contains(&y) {
            Rgba([0.4, 0.4, 0.4, 1.0])
        } else {
            Rgba([0.0, 0.0, 0.0, 0.0])
        }
    });
    let mut doc: Document = Document::new(base).unwrap();
    doc.edit(Edit::SetLockPixels(true)).unwrap();
    assert!(doc.edit(Edit::Fill([1.0, 0.0, 0.0, 1.0])).is_err());
    assert!(doc.edit(Edit::Move(1, 0)).is_err());
    assert!(doc.edit(Edit::FlipX).is_err());
    assert!(
        doc.edit(Edit::Stroke(
            vec![(40.0, 40.0)],
            2.0,
            [1.0, 0.0, 0.0, 1.0],
            PaintTool::Brush,
        ))
        .is_err()
    );
    doc.edit(Edit::SetLockPixels(false)).unwrap();
    doc.edit(Edit::SetLockAlpha(true)).unwrap();
    doc.edit(Edit::Fill([0.0, 1.0, 0.0, 1.0])).unwrap();
    assert_eq!(doc.active_image().get_pixel(0, 0).0[3], 0.0);
    assert!((doc.active_image().get_pixel(40, 40).0[1] - 1.0).abs() < 1.0e-5);
    assert!((doc.active_image().get_pixel(40, 40).0[3] - 1.0).abs() < 1.0e-5);
    doc.edit(Edit::SetLayerStyle(Some(LayerStyle::with_stroke(
        36,
        [1.0, 0.0, 0.0, 1.0],
    ))))
    .unwrap();
    let wide: Rgba32FImage = doc.render();
    assert!(wide.get_pixel(78, 40).0[3] > 0.5);
}
