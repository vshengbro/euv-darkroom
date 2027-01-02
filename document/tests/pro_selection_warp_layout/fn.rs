use super::*;

#[test]
fn edge_decontaminate_quick_select_and_select_subject_match_ground_truth() {
    let fringe_img: Rgba32FImage = Rgba32FImage::from_fn(48, 48, |x: u32, y: u32| {
        if (12..36).contains(&x) && (12..36).contains(&y) {
            Rgba([0.9, 0.1, 0.1, 1.0])
        } else if (10..38).contains(&x) && (10..38).contains(&y) {
            Rgba([0.1, 0.9, 0.1, 0.45])
        } else {
            Rgba([0.0, 0.9, 0.0, 0.0])
        }
    });
    let mut decon_doc: Document = Document::new(fringe_img).unwrap();
    decon_doc.edit(Edit::EdgeDecontaminate(1.0)).unwrap();
    let edge_px: [f32; 4] = decon_doc.active_image().get_pixel(11, 24).0;
    let core_px: [f32; 4] = decon_doc.active_image().get_pixel(24, 24).0;
    assert!(
        edge_px[0] > 0.45 && edge_px[1] < 0.55,
        "decontaminated edge_px={edge_px:?}"
    );
    assert_eq!(core_px, [0.9, 0.1, 0.1, 1.0]);
    let disk_img: Rgba32FImage = Rgba32FImage::from_fn(80, 80, |x: u32, y: u32| {
        let dx: f32 = x as f32 - 40.0;
        let dy: f32 = y as f32 - 40.0;
        if dx * dx + dy * dy <= 18.0 * 18.0 {
            Rgba([0.12, 0.25, 0.88, 1.0])
        } else {
            Rgba([0.75, 0.65, 0.42, 1.0])
        }
    });
    let mut qs_doc: Document = Document::new(disk_img.clone()).unwrap();
    qs_doc
        .edit(Edit::QuickSelect(
            vec![(38.0, 40.0), (42.0, 40.0)],
            4.0,
            SelectionOp::Replace,
        ))
        .unwrap();
    let qs_sel: &[f32] = qs_doc.selection().unwrap();
    let mut qs_inter: f64 = 0.0;
    let mut qs_union: f64 = 0.0;
    for y in 0..80 {
        for x in 0..80 {
            let dx: f32 = x as f32 - 40.0;
            let dy: f32 = y as f32 - 40.0;
            let truth_in: bool = dx * dx + dy * dy <= 18.0 * 18.0;
            let pred_in: bool = qs_sel[y * 80 + x] >= 0.5;
            if truth_in && pred_in {
                qs_inter += 1.0;
            }
            if truth_in || pred_in {
                qs_union += 1.0;
            }
        }
    }
    let qs_iou: f64 = qs_inter / qs_union.max(1.0);
    assert!(qs_iou > 0.85, "quick select IoU={qs_iou}");
    let mut subj_doc: Document = Document::new(disk_img).unwrap();
    subj_doc.edit(Edit::SelectSubject).unwrap();
    let subj_sel: &[f32] = subj_doc.selection().unwrap();
    let mut sub_inter: f64 = 0.0;
    let mut sub_union: f64 = 0.0;
    for y in 0..80 {
        for x in 0..80 {
            let dx: f32 = x as f32 - 40.0;
            let dy: f32 = y as f32 - 40.0;
            let truth_in: bool = dx * dx + dy * dy <= 18.0 * 18.0;
            let pred_in: bool = subj_sel[y * 80 + x] >= 0.5;
            if truth_in && pred_in {
                sub_inter += 1.0;
            }
            if truth_in || pred_in {
                sub_union += 1.0;
            }
        }
    }
    let sub_iou: f64 = sub_inter / sub_union.max(1.0);
    assert!(sub_iou > 0.85, "select subject IoU={sub_iou}");
}

#[test]
fn mesh_warp_and_puppet_warp_map_control_points_accurately_and_move_linked_masks() {
    let marker_img: Rgba32FImage = Rgba32FImage::from_fn(64, 64, |x: u32, y: u32| {
        let dx: f32 = x as f32 - 31.5;
        let dy: f32 = y as f32 - 31.5;
        if dx * dx + dy * dy <= 9.0 {
            Rgba([1.0, 0.0, 0.0, 1.0])
        } else {
            Rgba([0.1, 0.2, 0.8, 1.0])
        }
    });
    let mut mesh_doc: Document = Document::new(marker_img.clone()).unwrap();
    mesh_doc.edit(Edit::Rect(28, 28, 8, 8)).unwrap();
    mesh_doc.edit(Edit::RevealSelection).unwrap();
    let pts: Vec<(f32, f32)> = vec![
        (0.0, 0.0),
        (31.5, 0.0),
        (63.0, 0.0),
        (0.0, 31.5),
        (41.5, 25.5),
        (63.0, 31.5),
        (0.0, 63.0),
        (31.5, 63.0),
        (63.0, 63.0),
    ];
    mesh_doc
        .edit(Edit::MeshWarp(3, 3, pts, ResampleFilter::Bilinear))
        .unwrap();
    let moved_px: [f32; 4] = mesh_doc.active_image().get_pixel(42, 26).0;
    assert!(
        moved_px[0] > 0.85 && moved_px[2] < 0.2,
        "mesh warp marker={moved_px:?}"
    );
    let moved_mask: &[f32] = mesh_doc.layers()[0].mask().unwrap();
    assert!(moved_mask[26 * 64 + 42] > 0.5);
    let mut puppet_doc: Document = Document::new(marker_img).unwrap();
    puppet_doc.edit(Edit::Rect(28, 28, 8, 8)).unwrap();
    puppet_doc.edit(Edit::RevealSelection).unwrap();
    let pins: Vec<((f32, f32), (f32, f32))> = vec![
        ((10.0, 10.0), (10.0, 10.0)),
        ((54.0, 54.0), (54.0, 54.0)),
        ((31.5, 31.5), (41.5, 35.5)),
    ];
    puppet_doc
        .edit(Edit::PuppetWarp(pins, 1.0, ResampleFilter::Bilinear))
        .unwrap();
    let p_px: [f32; 4] = puppet_doc.active_image().get_pixel(42, 36).0;
    assert!(
        p_px[0] > 0.85 && p_px[2] < 0.2,
        "puppet warp marker={p_px:?}"
    );
    assert!(puppet_doc.layers()[0].mask().unwrap()[36 * 64 + 42] > 0.5);
    assert!(
        puppet_doc
            .edit(Edit::MeshWarp(1, 3, vec![], ResampleFilter::Bilinear))
            .is_err()
    );
    assert!(
        puppet_doc
            .edit(Edit::PuppetWarp(vec![], 1.0, ResampleFilter::Bilinear))
            .is_err()
    );
}

#[test]
fn layout_guides_grid_artboards_slices_roundtrip_v4_and_wave2_perf() {
    let base: Rgba32FImage = Rgba32FImage::from_pixel(128, 128, Rgba([0.2, 0.3, 0.4, 1.0]));
    let mut doc: Document = Document::new(base).unwrap();
    let g1: Guide = Guide::new(GuideOrientation::Horizontal, 32.0, [0.0, 1.0, 1.0, 1.0]);
    let g2: Guide = Guide::new(GuideOrientation::Vertical, 64.0, [0.0, 1.0, 1.0, 1.0]);
    doc.edit(Edit::AddGuide(g1)).unwrap();
    doc.edit(Edit::AddGuide(g2)).unwrap();
    assert_eq!(doc.guides(), &[g1, g2]);
    let grid: GridConfig = GridConfig::new(true, 16.0, 4, [0.5, 0.5, 0.5, 0.5]);
    doc.edit(Edit::SetGridConfig(grid)).unwrap();
    assert_eq!(doc.grid(), grid);
    let ab: Artboard = Artboard::new(1, "Hero".into(), 0, 0, 128, 128, Some([1.0, 1.0, 1.0, 1.0]));
    doc.edit(Edit::AddArtboard(ab.clone())).unwrap();
    assert!(doc.edit(Edit::AddArtboard(ab.clone())).is_err());
    let sl: Slice = Slice::new(1, "Logo".into(), 8, 8, 48, 24, "https://example.com".into());
    doc.edit(Edit::AddSlice(sl.clone())).unwrap();
    assert!(doc.edit(Edit::AddSlice(sl.clone())).is_err());
    let encoded: Vec<u8> = doc.encode().unwrap();
    let decoded: Document = Document::decode(&encoded).unwrap();
    assert_eq!(decoded.guides(), &[g1, g2]);
    assert_eq!(decoded.grid(), grid);
    assert_eq!(decoded.artboards(), &[ab]);
    assert_eq!(decoded.slices(), &[sl]);
    doc.edit(Edit::RemoveGuide(0)).unwrap();
    assert_eq!(doc.guides(), &[g2]);
    doc.edit(Edit::ClearGuides).unwrap();
    assert!(doc.guides().is_empty());
    doc.edit(Edit::RemoveArtboard(1)).unwrap();
    assert!(doc.artboards().is_empty());
    doc.edit(Edit::RemoveSlice(1)).unwrap();
    assert!(doc.slices().is_empty());
    assert!(doc.undo());
    assert_eq!(doc.slices().len(), 1);
    let side: u32 = if cfg!(debug_assertions) { 64 } else { 512 };
    let bench_img: Rgba32FImage = Rgba32FImage::from_fn(side, side, |x: u32, y: u32| {
        let dx: f32 = x as f32 - side as f32 * 0.5;
        let dy: f32 = y as f32 - side as f32 * 0.5;
        if dx * dx + dy * dy <= (side as f32 * 0.22).powi(2) {
            Rgba([0.85, 0.2, 0.15, 1.0])
        } else {
            Rgba([0.15, 0.35, 0.55, 1.0])
        }
    });
    let mut bdoc: Document = Document::new(bench_img).unwrap();
    let t0: Instant = Instant::now();
    bdoc.edit(Edit::AddShapeLayer(
        "Circ".into(),
        ShapeLayer::from_path(
            VectorPath::ellipse(
                side as f32 * 0.5,
                side as f32 * 0.5,
                side as f32 * 0.3,
                side as f32 * 0.3,
            ),
            Some([0.9, 0.4, 0.1, 1.0]),
            Some([1.0, 1.0, 1.0, 1.0]),
            4.0,
        ),
    ))
    .unwrap();
    let shape_ms: f64 = t0.elapsed().as_secs_f64() * 1000.0;
    let t1: Instant = Instant::now();
    bdoc.edit(Edit::AddTextLayer(
        "Txt".into(),
        TextLayerData::simple("DARKROOM PRO".into(), (16.0, 16.0), 32.0, [1.0; 4]),
    ))
    .unwrap();
    let text_ms: f64 = t1.elapsed().as_secs_f64() * 1000.0;
    bdoc.edit(Edit::Select(0)).unwrap();
    bdoc.edit(Edit::ConvertToSmartObject).unwrap();
    let t2: Instant = Instant::now();
    bdoc.edit(Edit::AddSmartFilter(SmartFilter::enabled(
        SmartFilterKind::GaussianBlur { radius: 16.0 },
    )))
    .unwrap();
    let smart_blur_ms: f64 = t2.elapsed().as_secs_f64() * 1000.0;
    let t3: Instant = Instant::now();
    bdoc.edit(Edit::SelectSubject).unwrap();
    let subject_ms: f64 = t3.elapsed().as_secs_f64() * 1000.0;
    bdoc.edit(Edit::RasterizeSmartObject).unwrap();
    let t4: Instant = Instant::now();
    bdoc.edit(Edit::BrushStroke(
        vec![(16.0, 16.0), (side as f32 - 16.0, side as f32 - 16.0)],
        [1.0, 0.8, 0.2, 0.9],
        BrushPreset::default(),
        RetouchBrush::Brush,
    ))
    .unwrap();
    let brush_ms: f64 = t4.elapsed().as_secs_f64() * 1000.0;
    let t5: Instant = Instant::now();
    bdoc.edit(Edit::PuppetWarp(
        vec![
            ((8.0, 8.0), (8.0, 8.0)),
            (
                (side as f32 - 8.0, side as f32 - 8.0),
                (side as f32 - 8.0, side as f32 - 8.0),
            ),
            (
                (side as f32 * 0.5, side as f32 * 0.5),
                (side as f32 * 0.55, side as f32 * 0.45),
            ),
        ],
        1.0,
        ResampleFilter::Bilinear,
    ))
    .unwrap();
    let puppet_ms: f64 = t5.elapsed().as_secs_f64() * 1000.0;
    println!(
        "[ps-engine w2 perf {side}x{side}] shape={shape_ms:.2}ms text={text_ms:.2}ms smart_blur16={smart_blur_ms:.2}ms select_subject={subject_ms:.2}ms brush_tiled={brush_ms:.2}ms puppet_mls={puppet_ms:.2}ms"
    );
}

#[test]
fn wave2_edge_zero_one_by_one_and_non_finite_hardening() {
    let shape0: ShapeLayer = ShapeLayer::from_path(
        VectorPath::rect(0.0, 0.0, 4.0, 4.0),
        Some([1.0; 4]),
        Some([0.0, 0.0, 0.0, 1.0]),
        1.0,
    );
    assert_eq!(shape0.rasterize((0, 0)).dimensions(), (0, 0));
    let txt0: TextLayerData = TextLayerData::simple("A".into(), (0.0, 0.0), 12.0, [1.0; 4]);
    assert_eq!(txt0.rasterize((0, 0)).dimensions(), (0, 0));
    let img1: Rgba32FImage = Rgba32FImage::from_pixel(1, 1, Rgba([0.5, 0.4, 0.3, 1.0]));
    let mut doc1: Document = Document::new(img1).unwrap();
    doc1.edit(Edit::SelectSubject).unwrap();
    doc1.edit(Edit::QuickSelect(
        vec![(0.5, 0.5)],
        1.0,
        SelectionOp::Replace,
    ))
    .unwrap();
    doc1.edit(Edit::EdgeDecontaminate(0.5)).unwrap();
    doc1.edit(Edit::MeshWarp(
        2,
        2,
        vec![(0.0, 0.0), (0.0, 0.0), (0.0, 0.0), (0.0, 0.0)],
        ResampleFilter::Bilinear,
    ))
    .unwrap();
    doc1.edit(Edit::PuppetWarp(
        vec![((0.0, 0.0), (0.0, 0.0))],
        1.0,
        ResampleFilter::Bicubic,
    ))
    .unwrap();
    doc1.edit(Edit::BrushStroke(
        vec![(0.5, 0.5)],
        [0.8, 0.2, 0.1, 1.0],
        BrushPreset::default(),
        RetouchBrush::Blur,
    ))
    .unwrap();
    doc1.edit(Edit::BrushStroke(
        vec![(0.5, 0.5)],
        [0.8, 0.2, 0.1, 1.0],
        BrushPreset::default(),
        RetouchBrush::Sharpen,
    ))
    .unwrap();
    doc1.edit(Edit::FloodFill(
        (0, 0),
        [0.2, 0.6, 0.9, 1.0],
        0.1,
        true,
        1.0,
        Blend::Normal,
    ))
    .unwrap();
    doc1.edit(Edit::MixerBrush(
        vec![(0.5, 0.5)],
        MixerBrushConfig::default(),
    ))
    .unwrap();
    doc1.edit(Edit::PatternStamp(
        vec![(0.5, 0.5)],
        BrushPreset::default(),
        1,
        1,
        vec![[0.3, 0.7, 0.5, 1.0]],
        1.0,
        (0.0, 0.0),
    ))
    .unwrap();
    doc1.edit(Edit::ConvertToSmartObject).unwrap();
    doc1.edit(Edit::AddSmartFilter(SmartFilter::enabled(
        SmartFilterKind::GaussianBlur { radius: 2.0 },
    )))
    .unwrap();
    let r1: Rgba32FImage = doc1.render();
    assert!(r1.as_raw().iter().all(|v: &f32| v.is_finite()));
    let mut poisoned: Rgba32FImage = Rgba32FImage::from_pixel(16, 16, Rgba([0.2, 0.3, 0.4, 1.0]));
    poisoned.put_pixel(
        6,
        6,
        Rgba([f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 1.0]),
    );
    assert!(Document::new(poisoned).is_err());
    let mut hdr: Rgba32FImage = Rgba32FImage::from_fn(16, 16, |x: u32, y: u32| {
        if (4..12).contains(&x) && (4..12).contains(&y) {
            Rgba([1.0e4, 0.25, 50.0, 1.0])
        } else if x == 0 && y == 0 {
            Rgba([0.0, 0.0, 0.0, 0.0])
        } else {
            Rgba([0.15, 0.3, 0.5, 1.0])
        }
    });
    hdr.put_pixel(1, 1, Rgba([1.0e5, 0.0, 0.0, 1.0]));
    let mut pdoc: Document = Document::new(hdr.clone()).unwrap();
    pdoc.edit(Edit::SelectSubject).unwrap();
    let sel_sub: &[f32] = pdoc.selection().unwrap();
    assert!(sel_sub.iter().all(|v: &f32| v.is_finite()));
    pdoc.edit(Edit::QuickSelect(
        vec![(8.0, 8.0)],
        2.0,
        SelectionOp::Replace,
    ))
    .unwrap();
    let sel_qs: &[f32] = pdoc.selection().unwrap();
    assert!(sel_qs.iter().all(|v: &f32| v.is_finite()));
    pdoc.edit(Edit::EdgeDecontaminate(0.8)).unwrap();
    assert!(pdoc.render().as_raw().iter().all(|v: &f32| v.is_finite()));
    let mut wdoc: Document = Document::new(hdr.clone()).unwrap();
    wdoc.edit(Edit::MeshWarp(
        2,
        2,
        vec![(0.0, 0.0), (15.0, 0.0), (0.0, 15.0), (15.0, 15.0)],
        ResampleFilter::Bicubic,
    ))
    .unwrap();
    assert!(wdoc.render().as_raw().iter().all(|v: &f32| v.is_finite()));
    let mut ppdoc: Document = Document::new(hdr.clone()).unwrap();
    ppdoc
        .edit(Edit::PuppetWarp(
            vec![((2.0, 2.0), (2.0, 2.0)), ((12.0, 12.0), (13.0, 11.0))],
            1.5,
            ResampleFilter::Bilinear,
        ))
        .unwrap();
    assert!(ppdoc.render().as_raw().iter().all(|v: &f32| v.is_finite()));
    let mut mdoc: Document = Document::new(hdr.clone()).unwrap();
    mdoc.edit(Edit::MixerBrush(
        vec![(6.0, 6.0), (12.0, 6.0)],
        MixerBrushConfig::default(),
    ))
    .unwrap();
    assert!(mdoc.render().as_raw().iter().all(|v: &f32| v.is_finite()));
    let all_kinds: [SmartFilterKind; 8] = [
        SmartFilterKind::GaussianBlur { radius: 2.0 },
        SmartFilterKind::UnsharpMask {
            amount: 0.8,
            radius: 2.0,
            threshold: 0.01,
        },
        SmartFilterKind::HighPass { radius: 2.0 },
        SmartFilterKind::MotionBlur {
            angle_deg: 30.0,
            distance: 4.0,
        },
        SmartFilterKind::RadialBlur {
            center: (0.5, 0.5),
            amount: 20.0,
            zoom: true,
        },
        SmartFilterKind::AddNoise {
            amount: 0.05,
            gaussian: true,
            monochromatic: false,
            seed: 42,
        },
        SmartFilterKind::Median { radius: 1 },
        SmartFilterKind::Emboss {
            angle_deg: 135.0,
            height: 1,
            amount: 1.0,
        },
    ];
    for kind in all_kinds {
        let mut sdoc: Document = Document::new(hdr.clone()).unwrap();
        sdoc.edit(Edit::ConvertToSmartObject).unwrap();
        sdoc.edit(Edit::AddSmartFilter(SmartFilter::enabled(kind.clone())))
            .unwrap();
        let out: Rgba32FImage = sdoc.render();
        assert!(
            out.as_raw().iter().all(|v: &f32| v.is_finite()),
            "smart filter {kind:?} leaked non-finite pixel"
        );
    }
    let strip: Rgba32FImage = Rgba32FImage::from_fn(1, 32, |_: u32, y: u32| {
        if (10..22).contains(&y) {
            Rgba([0.9, 0.2, 0.1, 1.0])
        } else {
            Rgba([0.1, 0.2, 0.6, 1.0])
        }
    });
    let mut strip_doc: Document = Document::new(strip).unwrap();
    strip_doc.edit(Edit::SelectSubject).unwrap();
    strip_doc
        .edit(Edit::QuickSelect(
            vec![(0.5, 16.0)],
            1.0,
            SelectionOp::Replace,
        ))
        .unwrap();
    strip_doc
        .edit(Edit::PuppetWarp(
            vec![((0.0, 4.0), (0.0, 4.0)), ((0.0, 28.0), (0.0, 26.0))],
            1.0,
            ResampleFilter::Bilinear,
        ))
        .unwrap();
    assert!(
        strip_doc
            .render()
            .as_raw()
            .iter()
            .all(|v: &f32| v.is_finite())
    );
    let mut bblur: Document = Document::new(Rgba32FImage::from_fn(24, 24, |x: u32, _: u32| {
        if x < 12 {
            Rgba([0.0, 0.0, 0.0, 1.0])
        } else {
            Rgba([1.0, 1.0, 1.0, 1.0])
        }
    }))
    .unwrap();
    let mut bpreset: BrushPreset = BrushPreset::default();
    bpreset.set_radius(4.0);
    bblur
        .edit(Edit::BrushStroke(
            vec![(12.0, 12.0)],
            [1.0; 4],
            bpreset,
            RetouchBrush::Blur,
        ))
        .unwrap();
    let blurred_edge: f32 = bblur.render().get_pixel(11, 12).0[0];
    assert!(blurred_edge > 0.05 && blurred_edge < 0.95);
}

#[test]
fn mesh_warp_identity_uniform_grid_is_exact_without_boundary_distortion() {
    let w: u32 = 128;
    let h: u32 = 128;
    let ramp: Rgba32FImage = Rgba32FImage::from_fn(w, h, |x: u32, y: u32| {
        Rgba([
            x as f32 / (w - 1) as f32,
            y as f32 / (h - 1) as f32,
            0.5,
            1.0,
        ])
    });
    for dim in [2_u32, 4_u32] {
        let mut pts: Vec<(f32, f32)> = Vec::new();
        for r in 0..dim {
            for c in 0..dim {
                pts.push((
                    c as f32 * (w - 1) as f32 / (dim - 1) as f32,
                    r as f32 * (h - 1) as f32 / (dim - 1) as f32,
                ));
            }
        }
        let mut doc: Document = Document::new(ramp.clone()).unwrap();
        doc.edit(Edit::MeshWarp(dim, dim, pts, ResampleFilter::Bilinear))
            .unwrap();
        let out: Rgba32FImage = doc.render();
        let mut max_err: f32 = 0.0;
        for y in 0..h {
            for x in 0..w {
                let a: [f32; 4] = ramp.get_pixel(x, y).0;
                let b: [f32; 4] = out.get_pixel(x, y).0;
                for c in 0..4 {
                    max_err = max_err.max((a[c] - b[c]).abs());
                }
            }
        }
        assert!(
            max_err < 1.0e-4,
            "identity {dim}x{dim} mesh warp max_err={max_err}"
        );
    }
}
