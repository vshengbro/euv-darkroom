use super::*;

#[test]
fn pro_masking_color_range_luminosity_range_and_focus_area_match_oracles() {
    let color_img: Rgba32FImage = Rgba32FImage::from_fn(30, 10, |x: u32, _: u32| {
        if x < 10 {
            Rgba([0.9, 0.1, 0.1, 1.0])
        } else if x < 20 {
            Rgba([0.9, 0.45, 0.1, 1.0])
        } else {
            Rgba([0.1, 0.2, 0.9, 1.0])
        }
    });
    let mut cdoc: Document = Document::new(color_img).unwrap();
    cdoc.edit(Edit::SelectColorRange(
        [0.9, 0.1, 0.1],
        0.22,
        SelectionOp::Replace,
    ))
    .unwrap();
    let csel: &[f32] = cdoc.selection().unwrap();
    let red_cov: f32 = csel[5 * 30 + 5];
    let orange_cov: f32 = csel[5 * 30 + 15];
    let blue_cov: f32 = csel[5 * 30 + 25];
    assert!(red_cov > 0.99, "red_cov={red_cov}");
    assert!(
        orange_cov > 0.0 && orange_cov < 0.95,
        "orange_cov={orange_cov}"
    );
    assert!(blue_cov < 0.01, "blue_cov={blue_cov}");
    cdoc.edit(Edit::SelectColorRange(
        [0.1, 0.2, 0.9],
        0.15,
        SelectionOp::Add,
    ))
    .unwrap();
    let csel_add: &[f32] = cdoc.selection().unwrap();
    assert!(csel_add[5 * 30 + 5] > 0.99);
    assert!(csel_add[5 * 30 + 25] > 0.99);
    assert!(
        cdoc.edit(Edit::SelectColorRange(
            [-0.1, 0.0, 0.0],
            0.2,
            SelectionOp::Replace
        ))
        .is_err()
    );
    assert!(
        cdoc.edit(Edit::SelectColorRange(
            [0.5, 0.5, 0.5],
            0.0,
            SelectionOp::Replace
        ))
        .is_err()
    );
    let grad: Rgba32FImage = Rgba32FImage::from_fn(101, 4, |x: u32, _: u32| {
        let v: f32 = x as f32 / 100.0;
        Rgba([v, v, v, 1.0])
    });
    let mut ldoc: Document = Document::new(grad).unwrap();
    ldoc.edit(Edit::SelectLuminosityRange(
        0.0,
        0.0,
        0.2,
        0.4,
        SelectionOp::Replace,
    ))
    .unwrap();
    let shadows: Vec<f32> = ldoc.selection().unwrap().to_vec();
    ldoc.edit(Edit::SelectLuminosityRange(
        0.2,
        0.4,
        0.6,
        0.8,
        SelectionOp::Replace,
    ))
    .unwrap();
    let midtones: Vec<f32> = ldoc.selection().unwrap().to_vec();
    ldoc.edit(Edit::SelectLuminosityRange(
        0.6,
        0.8,
        1.0,
        1.0,
        SelectionOp::Replace,
    ))
    .unwrap();
    let highlights: Vec<f32> = ldoc.selection().unwrap().to_vec();
    assert!(shadows[10] > 0.99 && midtones[10] < 0.01 && highlights[10] < 0.01);
    assert!(shadows[50] < 0.01 && midtones[50] > 0.99 && highlights[50] < 0.01);
    assert!(shadows[90] < 0.01 && midtones[90] < 0.01 && highlights[90] > 0.99);
    for x in 0..101 {
        let sum: f32 = shadows[x] + midtones[x] + highlights[x];
        assert!((sum - 1.0).abs() < 1.0e-5, "x={x} sum={sum}");
    }
    assert!(
        ldoc.edit(Edit::SelectLuminosityRange(
            0.5,
            0.3,
            0.6,
            0.8,
            SelectionOp::Replace
        ))
        .is_err()
    );
    let focus_img: Rgba32FImage = Rgba32FImage::from_fn(96, 96, |x: u32, y: u32| {
        if (28..68).contains(&x) && (28..68).contains(&y) {
            let hi: f32 = if ((x / 2) + (y / 2)).is_multiple_of(2) {
                0.92
            } else {
                0.08
            };
            Rgba([hi, hi * 0.9, hi * 0.8, 1.0])
        } else {
            let bg: f32 = 0.45 + 0.03 * ((x as f32 * 0.04).sin() + (y as f32 * 0.04).cos());
            Rgba([bg, bg, bg, 1.0])
        }
    });
    let mut fdoc: Document = Document::new(focus_img).unwrap();
    fdoc.edit(Edit::SelectFocusArea(0.25, 0.15, SelectionOp::Replace))
        .unwrap();
    let fsel: &[f32] = fdoc.selection().unwrap();
    let mut inter: f64 = 0.0;
    let mut uni: f64 = 0.0;
    for y in 0..96_usize {
        for x in 0..96_usize {
            let gt: bool = (28..68).contains(&x) && (28..68).contains(&y);
            let pred: bool = fsel[y * 96 + x] >= 0.5;
            if gt && pred {
                inter += 1.0;
            }
            if gt || pred {
                uni += 1.0;
            }
        }
    }
    let iou: f64 = inter / uni.max(1.0);
    assert!(iou > 0.82, "focus area IoU={iou:.3}");
    let mut flat_doc: Document =
        Document::new(Rgba32FImage::from_pixel(16, 16, Rgba([0.4, 0.4, 0.4, 1.0]))).unwrap();
    flat_doc
        .edit(Edit::SelectFocusArea(0.3, 0.1, SelectionOp::Replace))
        .unwrap();
    assert!(
        flat_doc
            .selection()
            .unwrap()
            .iter()
            .all(|v: &f32| v.is_finite() && *v == 0.0)
    );
    assert!(
        flat_doc
            .edit(Edit::SelectFocusArea(1.5, 0.1, SelectionOp::Replace))
            .is_err()
    );
}

#[test]
fn commercial_filters_high_pass_motion_radial_displacement_and_smart_v4() {
    let step_img: Rgba32FImage = Rgba32FImage::from_fn(48, 48, |x: u32, _: u32| {
        if x < 24 {
            Rgba([0.2, 0.2, 0.2, 1.0])
        } else {
            Rgba([0.8, 0.8, 0.8, 1.0])
        }
    });
    let mut hp_doc: Document = Document::new(step_img.clone()).unwrap();
    hp_doc.edit(Edit::HighPass(3.0)).unwrap();
    let hp_out: Rgba32FImage = hp_doc.render();
    assert!((hp_out.get_pixel(2, 24).0[0] - 0.5).abs() < 1.0e-3);
    assert!(hp_out.get_pixel(24, 24).0[0] > 0.65);
    assert!(hp_out.get_pixel(23, 24).0[0] < 0.35);
    let impulse: Rgba32FImage = Rgba32FImage::from_fn(48, 48, |x: u32, y: u32| {
        if x == 24 && y == 24 {
            Rgba([1.0, 1.0, 1.0, 1.0])
        } else {
            Rgba([0.0, 0.0, 0.0, 1.0])
        }
    });
    let mut mb_doc: Document = Document::new(impulse.clone()).unwrap();
    mb_doc.edit(Edit::MotionBlur(0.0, 12.0)).unwrap();
    let mb_out: Rgba32FImage = mb_doc.render();
    assert!(mb_out.get_pixel(28, 24).0[0] > 0.05);
    assert!(mb_out.get_pixel(24, 28).0[0] < 1.0e-5);
    let mut rb_doc: Document = Document::new(step_img.clone()).unwrap();
    rb_doc.edit(Edit::Rect(16, 16, 16, 16)).unwrap();
    rb_doc
        .edit(Edit::RadialBlur((0.5, 0.5), 40.0, true))
        .unwrap();
    assert_eq!(rb_doc.render().get_pixel(2, 2).0[0], 0.2);
    let mut rb_spin: Document = Document::new(step_img.clone()).unwrap();
    rb_spin
        .edit(Edit::RadialBlur((0.5, 0.5), 40.0, false))
        .unwrap();
    assert_ne!(rb_spin.render().as_raw(), step_img.as_raw());
    let stripe: Rgba32FImage = Rgba32FImage::from_fn(48, 48, |x: u32, _: u32| {
        if (20..28).contains(&x) {
            Rgba([0.95, 0.15, 0.1, 1.0])
        } else {
            Rgba([0.1, 0.2, 0.4, 1.0])
        }
    });
    let neutral_map: Vec<[f32; 2]> = vec![[0.5, 0.5]; 16];
    let mut id_disp: Document = Document::new(stripe.clone()).unwrap();
    id_disp
        .edit(Edit::DisplacementMap(12.0, 12.0, false, 4, 4, neutral_map))
        .unwrap();
    let id_diff: f32 = id_disp
        .render()
        .as_raw()
        .iter()
        .zip(stripe.as_raw().iter())
        .map(|(a, b): (&f32, &f32)| (a - b).abs())
        .fold(0.0_f32, f32::max);
    assert!(id_diff < 1.0e-5, "neutral displacement id_diff={id_diff}");
    let shift_map: Vec<[f32; 2]> = vec![[1.0, 0.5]; 16];
    let mut clamp_disp: Document = Document::new(stripe.clone()).unwrap();
    clamp_disp
        .edit(Edit::DisplacementMap(
            10.0,
            0.0,
            false,
            4,
            4,
            shift_map.clone(),
        ))
        .unwrap();
    assert!(clamp_disp.render().get_pixel(14, 24).0[0] > 0.9);
    assert!(clamp_disp.render().get_pixel(24, 24).0[0] < 0.2);
    let mut wrap_disp: Document = Document::new(stripe.clone()).unwrap();
    wrap_disp
        .edit(Edit::DisplacementMap(
            24.0,
            0.0,
            true,
            4,
            4,
            shift_map.clone(),
        ))
        .unwrap();
    assert!(wrap_disp.render().get_pixel(46, 24).0[0] > 0.9);
    let mut smart_doc: Document = Document::new(stripe.clone()).unwrap();
    smart_doc.edit(Edit::ConvertToSmartObject).unwrap();
    let disp_filter: SmartFilter = SmartFilter::enabled(SmartFilterKind::DisplacementMap {
        scale_x: 10.0,
        scale_y: 0.0,
        wrap: false,
        map_width: 4,
        map_height: 4,
        map_rg: shift_map,
    });
    smart_doc
        .edit(Edit::AddSmartFilter(disp_filter.clone()))
        .unwrap();
    assert_eq!(smart_doc.render().as_raw(), clamp_disp.render().as_raw());
    let encoded: Vec<u8> = smart_doc.encode().unwrap();
    let mut decoded: Document = Document::decode(&encoded).unwrap();
    assert_eq!(decoded.render().as_raw(), smart_doc.render().as_raw());
    decoded
        .edit(Edit::UpdateSmartFilter(
            0,
            SmartFilter::new(disp_filter.get_kind().clone(), Blend::Normal, 1.0, false),
        ))
        .unwrap();
    assert_eq!(decoded.render().as_raw(), stripe.as_raw());
    let mut locked_doc: Document = Document::new(stripe).unwrap();
    locked_doc.edit(Edit::SetLockPixels(true)).unwrap();
    assert!(locked_doc.edit(Edit::HighPass(2.0)).is_err());
    assert!(locked_doc.edit(Edit::MotionBlur(0.0, 5.0)).is_err());
    assert!(
        locked_doc
            .edit(Edit::DisplacementMap(
                10.0,
                0.0,
                false,
                1,
                1,
                vec![[0.5, 0.5]]
            ))
            .is_err()
    );
    locked_doc.edit(Edit::SetLockPixels(false)).unwrap();
    assert!(
        locked_doc
            .edit(Edit::DisplacementMap(
                999.0,
                0.0,
                false,
                1,
                1,
                vec![[0.5, 0.5]]
            ))
            .is_err()
    );
    assert!(
        locked_doc
            .edit(Edit::DisplacementMap(
                10.0,
                0.0,
                false,
                2,
                2,
                vec![[0.5, 0.5]]
            ))
            .is_err()
    );
    assert!(
        locked_doc
            .edit(Edit::DisplacementMap(
                10.0,
                0.0,
                false,
                1,
                1,
                vec![[f32::NAN, 0.5]]
            ))
            .is_err()
    );
}
