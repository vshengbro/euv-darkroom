use super::*;

#[test]
fn cubic_bezier_ellipse_area_matches_pi_r_squared_and_boolean_ops_are_exact() {
    let circle: VectorPath = VectorPath::ellipse(64.0, 64.0, 30.0, 30.0);
    assert!(circle.validate().is_ok());
    let bounds: [f32; 4] = circle.bounds().unwrap();
    assert!((bounds[0] - 34.0).abs() < 0.5 && (bounds[2] - 94.0).abs() < 0.5);
    let mask: Vec<f32> = circle.rasterize_mask((128, 128), false);
    let area: f64 = mask.iter().map(|&v: &f32| f64::from(v)).sum();
    let expected_area: f64 = PI * 30.0 * 30.0;
    assert!(
        (area - expected_area).abs() / expected_area < 0.015,
        "circle area={area} expected={expected_area}"
    );
    let rect_a: VectorPath = VectorPath::rect(10.0, 10.0, 30.0, 30.0);
    let rect_b: VectorPath = VectorPath::rect(25.0, 10.0, 30.0, 30.0);
    for (op, expected) in [
        (PathBoolOp::Union, 1350.0_f64),
        (PathBoolOp::Subtract, 450.0_f64),
        (PathBoolOp::Intersect, 450.0_f64),
        (PathBoolOp::Exclude, 900.0_f64),
    ] {
        let shape: ShapeLayer = ShapeLayer::new(
            vec![(rect_a.clone(), PathBoolOp::Union), (rect_b.clone(), op)],
            Some([1.0, 0.2, 0.1, 1.0]),
            None,
            0.0,
            false,
        );
        let img: Rgba32FImage = shape.rasterize((80, 60));
        let alpha_sum: f64 = img.pixels().map(|p: &Rgba<f32>| f64::from(p.0[3])).sum();
        assert!(
            (alpha_sum - expected).abs() < 4.0,
            "op={op:?} area={alpha_sum} expected={expected}"
        );
    }
    let base: Rgba32FImage = Rgba32FImage::from_pixel(80, 60, Rgba([0.1, 0.1, 0.1, 1.0]));
    let mut doc: Document = Document::new(base).unwrap();
    let stroked: ShapeLayer = ShapeLayer::from_path(
        VectorPath::rect(16.0, 12.0, 32.0, 24.0),
        Some([0.8, 0.1, 0.1, 1.0]),
        Some([0.1, 0.9, 0.2, 1.0]),
        4.0,
    );
    doc.edit(Edit::AddShapeLayer("Box".into(), stroked))
        .unwrap();
    assert!(doc.layers()[1].get_shape().is_some());
    let rendered: Rgba32FImage = doc.render();
    assert!(rendered.get_pixel(32, 24).0[0] > 0.75);
    assert!(rendered.get_pixel(16, 24).0[1] > 0.8);
    let line: VectorPath = VectorPath::polygon(&[(5.0, 50.0), (70.0, 50.0)], false);
    doc.edit(Edit::StrokePath(line, 3.0, [0.0, 0.0, 1.0, 1.0]))
        .unwrap();
    assert!(doc.active_image().get_pixel(40, 50).0[2] > 0.85);
    doc.edit(Edit::PathToSelection(rect_a, SelectionOp::Replace))
        .unwrap();
    let sel: &[f32] = doc.selection().unwrap();
    assert!((sel[20 * 80 + 20] - 1.0).abs() < 1.0e-4);
    assert_eq!(sel[5 * 80 + 5], 0.0);
    let bad_path: VectorPath = VectorPath::new(vec![BezierNode::corner(f32::NAN, 0.0)], true);
    assert!(
        doc.edit(Edit::PathToSelection(bad_path, SelectionOp::Replace))
            .is_err()
    );
}

#[test]
fn vector_mask_composes_with_raster_mask_matches_render_region_and_persists_v4() {
    let base: Rgba32FImage = Rgba32FImage::from_pixel(64, 64, Rgba([0.0, 0.0, 1.0, 1.0]));
    let top: Rgba32FImage = Rgba32FImage::from_pixel(64, 64, Rgba([1.0, 0.0, 0.0, 1.0]));
    let mut doc: Document = Document::new(base).unwrap();
    doc.edit(Edit::Add("Masked".into(), top)).unwrap();
    doc.edit(Edit::Rect(0, 0, 48, 64)).unwrap();
    doc.edit(Edit::RevealSelection).unwrap();
    let mut vm: VectorMask = VectorMask::from_path(VectorPath::rect(16.0, 16.0, 32.0, 32.0));
    vm.set_feather(3.0);
    doc.edit(Edit::SetVectorMask(Some(vm.clone()))).unwrap();
    assert_eq!(doc.layers()[1].get_vector_mask(), Some(&vm));
    let full: Rgba32FImage = doc.render();
    assert!(full.get_pixel(32, 32).0[0] > 0.95);
    assert!(full.get_pixel(56, 32).0[2] > 0.95);
    assert!(full.get_pixel(8, 32).0[2] > 0.95);
    let edge_px: [f32; 4] = full.get_pixel(16, 32).0;
    assert!(edge_px[0] > 0.1 && edge_px[0] < 0.9);
    let tile: Rgba32FImage = doc.render_region(12, 20, 24, 24).unwrap();
    for y in 0..24 {
        for x in 0..24 {
            let a: [f32; 4] = tile.get_pixel(x, y).0;
            let b: [f32; 4] = full.get_pixel(12 + x, 20 + y).0;
            for c in 0..4 {
                assert!((a[c] - b[c]).abs() < 1.0e-3);
            }
        }
    }
    let sampled: [f32; 4] = doc.sample_composite(16, 32).unwrap();
    for c in 0..4 {
        assert!((sampled[c] - edge_px[c]).abs() < 1.0e-3);
    }
    let encoded: Vec<u8> = doc.encode().unwrap();
    let decoded: Document = Document::decode(&encoded).unwrap();
    assert_eq!(decoded.layers()[1].get_vector_mask(), Some(&vm));
    assert_eq!(decoded.render().as_raw(), full.as_raw());
    assert!(doc.undo());
    assert!(doc.layers()[1].get_vector_mask().is_none());
    assert!(doc.redo());
    assert_eq!(doc.layers()[1].get_vector_mask(), Some(&vm));
}
