use super::*;

#[test]
fn camera_calibration_preserves_neutral_grays_and_shifts_primaries_and_shadow_tint() {
    let neutral: Rgba32FImage = solid(4, 4, [0.18, 0.18, 0.18], 0.8);
    let id_cal: CameraCalibration = CameraCalibration::default();
    assert_eq!(
        Develop::apply_camera_calibration(&neutral, &id_cal).as_raw(),
        neutral.as_raw()
    );
    let mut cal: CameraCalibration = CameraCalibration::default();
    cal.set_red_hue(0.4)
        .set_blue_hue(-0.6)
        .set_green_saturation(0.5);
    let gray_out: [f32; 4] = Develop::apply_camera_calibration(&neutral, &cal)
        .get_pixel(2, 2)
        .0;
    close(gray_out[0], 0.18, 1.0e-4);
    close(gray_out[1], 0.18, 1.0e-4);
    close(gray_out[2], 0.18, 1.0e-4);
    assert_eq!(gray_out[3], 0.8);
    let blue: Rgba32FImage = solid(2, 2, [0.05, 0.05, 0.8], 1.0);
    let blue_shifted: [f32; 4] = Develop::apply_camera_calibration(&blue, &cal)
        .get_pixel(0, 0)
        .0;
    assert!(
        blue_shifted[1] > 0.10,
        "blue_hue < 0 should shift blue toward teal/green: {:?}",
        blue_shifted
    );
    let mut sh_cal: CameraCalibration = CameraCalibration::default();
    sh_cal.set_shadow_tint(0.9);
    let dark: Rgba32FImage = solid(2, 2, [0.02, 0.02, 0.02], 1.0);
    let bright: Rgba32FImage = solid(2, 2, [0.9, 0.9, 0.9], 1.0);
    let dark_out: [f32; 4] = Develop::apply_camera_calibration(&dark, &sh_cal)
        .get_pixel(0, 0)
        .0;
    let bright_out: [f32; 4] = Develop::apply_camera_calibration(&bright, &sh_cal)
        .get_pixel(0, 0)
        .0;
    assert!(dark_out[0] > dark_out[1] && dark_out[2] > dark_out[1]);
    close(bright_out[0], bright_out[1], 1.0e-5);
}

#[test]
fn point_curve_fritsch_carlson_is_monotonic_and_preserves_exact_knot_bits() {
    assert!(PointCurve::from_points(vec![[0.0, 0.0]]).is_err());
    assert!(PointCurve::from_points(vec![[0.5, 0.2], [0.5, 0.8]]).is_err());
    assert!(PointCurve::from_points(vec![[f32::NAN, 0.0], [1.0, 1.0]]).is_err());
    let tiny: f32 = 1.0e-7_f32;
    let knots: Vec<[f32; 2]> = vec![
        [0.0, tiny],
        [0.2, 0.05],
        [0.3, 0.05],
        [0.5, 0.85],
        [0.7, 0.85],
        [1.0, 1.0],
    ];
    let curve: PointCurve = PointCurve::from_points(knots.clone()).unwrap();
    for knot in &knots {
        assert_eq!(curve.evaluate(knot[0]).to_bits(), knot[1].to_bits());
    }
    let mut prev: f32 = 0.0;
    for i in 0..=1000_u32 {
        let x: f32 = i as f32 / 1000.0;
        let y: f32 = curve.evaluate(x);
        assert!(
            y >= prev - 1.0e-6,
            "non-monotonic at x={x}: prev={prev} y={y}"
        );
        assert!(
            y >= tiny - 1.0e-7 && y <= 1.000_001,
            "overshoot at x={x}: y={y}"
        );
        prev = y;
    }
    close(curve.evaluate(0.25), 0.05, 1.0e-6);
    close(curve.evaluate(0.60), 0.85, 1.0e-6);
}

#[test]
fn parametric_curve_targets_four_regions_and_preserves_hdr() {
    let id: ParametricCurve = ParametricCurve::default();
    let img: Rgba32FImage = Rgba32FImage::from_raw(
        4,
        1,
        vec![
            0.01, 0.01, 0.01, 0.9, 0.12, 0.12, 0.12, 0.9, 0.65, 0.65, 0.65, 0.9, 2.5, 2.5, 2.5, 0.9,
        ],
    )
    .unwrap();
    assert_eq!(Develop::apply_tone_curve(&img, &id).as_raw(), img.as_raw());
    let mut hi_curve: ParametricCurve = ParametricCurve::default();
    hi_curve.set_highlights(0.8);
    let hi_out: Rgba32FImage = Develop::apply_tone_curve(&img, &hi_curve);
    assert!(hi_out.get_pixel(2, 0).0[0] > 0.65);
    close(hi_out.get_pixel(0, 0).0[0], 0.01, 0.005);
    assert!(hi_out.get_pixel(3, 0).0[0] > 1.5);
    assert_eq!(hi_out.get_pixel(3, 0).0[3], 0.9);
    let mut sh_curve: ParametricCurve = ParametricCurve::default();
    sh_curve.set_shadows(0.8);
    let sh_out: Rgba32FImage = Develop::apply_tone_curve(&img, &sh_curve);
    assert!(sh_out.get_pixel(0, 0).0[0] > 0.015);
    close(sh_out.get_pixel(2, 0).0[0], 0.65, 0.02);
    let mut mixed: ParametricCurve = ParametricCurve::default();
    mixed
        .set_shadows(1.0)
        .set_darks(-1.0)
        .set_lights(1.0)
        .set_highlights(-1.0);
    let mut prev: f32 = 0.0;
    for i in 0..=256_u32 {
        let x: f32 = i as f32 / 256.0;
        let y: f32 = mixed.evaluate_parametric(x);
        assert!(y >= prev - 1.0e-5, "parametric non-monotonic at x={x}");
        prev = y;
    }
}

#[test]
fn post_crop_vignette_supports_dark_bright_roundness_feather_and_highlights() {
    let img: Rgba32FImage = solid(40, 20, [0.5, 0.5, 0.5], 0.6);
    let neutral: PostCropVignette = PostCropVignette::default();
    assert_eq!(
        Develop::apply_post_crop_vignette(&img, &neutral).as_raw(),
        img.as_raw()
    );
    let mut dark_vig: PostCropVignette = PostCropVignette::default();
    dark_vig
        .set_amount(-0.8)
        .set_midpoint(0.4)
        .set_feather(0.5)
        .set_roundness(0.0)
        .set_highlights(0.0);
    let dark_out: Rgba32FImage = Develop::apply_post_crop_vignette(&img, &dark_vig);
    close(dark_out.get_pixel(20, 10).0[0], 0.5, 1.0e-4);
    assert!(dark_out.get_pixel(0, 0).0[0] < 0.25);
    assert_eq!(dark_out.get_pixel(0, 0).0[3], 0.6);
    let mut bright_vig: PostCropVignette = dark_vig;
    bright_vig.set_amount(0.8);
    let bright_out: Rgba32FImage = Develop::apply_post_crop_vignette(&img, &bright_vig);
    close(bright_out.get_pixel(20, 10).0[0], 0.5, 1.0e-4);
    assert!(bright_out.get_pixel(0, 0).0[0] > 0.75);
    let mut hdr_corner: Rgba32FImage = img.clone();
    hdr_corner.put_pixel(0, 0, Rgba([2.0, 2.0, 2.0, 1.0]));
    let mut hi_prot: PostCropVignette = dark_vig;
    hi_prot.set_highlights(1.0);
    let unprot_v: f32 = Develop::apply_post_crop_vignette(&hdr_corner, &dark_vig)
        .get_pixel(0, 0)
        .0[0];
    let prot_v: f32 = Develop::apply_post_crop_vignette(&hdr_corner, &hi_prot)
        .get_pixel(0, 0)
        .0[0];
    assert!(prot_v > unprot_v * 2.0, "prot={prot_v} unprot={unprot_v}");
    let mut circ: PostCropVignette = dark_vig;
    circ.set_roundness(1.0).set_midpoint(0.5);
    let circ_out: Rgba32FImage = Develop::apply_post_crop_vignette(&img, &circ);
    let mut rect: PostCropVignette = dark_vig;
    rect.set_roundness(-1.0).set_midpoint(0.5);
    let rect_out: Rgba32FImage = Develop::apply_post_crop_vignette(&img, &rect);
    assert!((circ_out.get_pixel(1, 10).0[0] - rect_out.get_pixel(1, 10).0[0]).abs() > 0.02);
}

#[test]
fn lens_correction_axial_defringing_targets_purple_and_green_edges_only() {
    let mut img: Rgba32FImage = solid(32, 32, [0.05, 0.05, 0.05], 1.0);
    for y in 0..16 {
        for x in 16..32 {
            img.put_pixel(x, y, Rgba([0.95, 0.95, 0.95, 1.0]));
        }
        img.put_pixel(15, y, Rgba([0.65, 0.08, 0.75, 1.0]));
        img.put_pixel(16, y, Rgba([0.08, 0.75, 0.15, 1.0]));
    }
    for y in 20..30 {
        for x in 2..12 {
            img.put_pixel(x, y, Rgba([0.65, 0.08, 0.75, 1.0]));
        }
        for x in 18..28 {
            img.put_pixel(x, y, Rgba([0.08, 0.75, 0.15, 1.0]));
        }
    }
    let mut lens: LensCorrection = LensCorrection::default();
    lens.set_defringe_purple_amount(1.0)
        .set_defringe_green_amount(1.0);
    let out: Rgba32FImage = Develop::lens_correct(&img, &lens);
    let chroma: fn([f32; 4]) -> f32 =
        |p: [f32; 4]| p[0].max(p[1]).max(p[2]) - p[0].min(p[1]).min(p[2]);
    let p_edge_before: f32 = chroma(img.get_pixel(15, 8).0);
    let p_edge_after: f32 = chroma(out.get_pixel(15, 8).0);
    assert!(
        p_edge_after < p_edge_before * 0.35,
        "purple edge fringe not removed: before={p_edge_before} after={p_edge_after}"
    );
    let g_edge_before: f32 = chroma(img.get_pixel(16, 8).0);
    let g_edge_after: f32 = chroma(out.get_pixel(16, 8).0);
    assert!(
        g_edge_after < g_edge_before * 0.35,
        "green edge fringe not removed: before={g_edge_before} after={g_edge_after}"
    );
    let solid_purple_before: [f32; 4] = img.get_pixel(7, 25).0;
    let solid_purple_after: [f32; 4] = out.get_pixel(7, 25).0;
    close(solid_purple_after[0], solid_purple_before[0], 1.0e-4);
    close(solid_purple_after[1], solid_purple_before[1], 1.0e-4);
    close(solid_purple_after[2], solid_purple_before[2], 1.0e-4);
    let solid_green_before: [f32; 4] = img.get_pixel(23, 25).0;
    let solid_green_after: [f32; 4] = out.get_pixel(23, 25).0;
    close(solid_green_after[0], solid_green_before[0], 1.0e-4);
    close(solid_green_after[1], solid_green_before[1], 1.0e-4);
    close(solid_green_after[2], solid_green_before[2], 1.0e-4);
}
