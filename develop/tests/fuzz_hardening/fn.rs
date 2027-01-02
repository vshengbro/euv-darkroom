use super::*;

fn build_corrupted_fixture(w: u32, h: u32) -> Rgba32FImage {
    let mut img: Rgba32FImage = Rgba32FImage::new(w, h);
    let patterns: [[f32; 4]; 9] = [
        [0.25, 0.35, 0.45, 1.0],
        [f32::NAN, 0.3, 0.4, 1.0],
        [0.3, f32::INFINITY, 0.4, 1.0],
        [0.3, 0.4, f32::NEG_INFINITY, 1.0],
        [1.0e6, 5.0e5, 2.5e5, 1.0],
        [1.0e38, 1.0e38, 1.0e38, 1.0],
        [-2.0, 0.5, 1.5, 1.0],
        [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ];
    for y in 0..h {
        for x in 0..w {
            let idx: usize = ((y * w + x) as usize) % patterns.len();
            img.put_pixel(x, y, Rgba(patterns[idx]));
        }
    }
    img
}

fn assert_all_finite(img: &Rgba32FImage, label: &str) {
    assert!(
        img.as_raw().iter().all(|v: &f32| v.is_finite()),
        "non-finite pixel in {label} ({}x{})",
        img.width(),
        img.height()
    );
}

#[test]
fn exhaustive_fuzz_every_public_develop_api_on_edge_shapes_and_extreme_values() {
    let shapes: [(u32, u32); 5] = [(0, 0), (1, 1), (2, 2), (1, 64), (64, 1)];
    let mut full_adj: Adjustments = Adjustments::default();
    full_adj
        .set_exposure(0.5)
        .set_contrast(0.2)
        .set_highlights(-0.3)
        .set_shadows(0.3)
        .set_whites(0.2)
        .set_blacks(-0.1)
        .set_temperature(0.25)
        .set_tint(-0.15)
        .set_saturation(0.2)
        .set_vibrance(0.25)
        .set_texture(0.3)
        .set_clarity(0.3)
        .set_dehaze(0.25)
        .set_denoise(0.3)
        .set_chroma_noise(0.3)
        .set_sharpen(0.3)
        .set_vignette(0.2)
        .set_gradient(0.2)
        .set_hot_pixel(0.5)
        .set_stretch(0.3);
    let mut cal: CameraCalibration = CameraCalibration::default();
    cal.set_shadow_tint(0.2)
        .set_red_hue(0.2)
        .set_green_saturation(0.2)
        .set_blue_hue(-0.2);
    let mut curve: ParametricCurve = ParametricCurve::default();
    curve.set_highlights(-0.2).set_shadows(0.25);
    let mut grade: ColorGrade = ColorGrade::default();
    let mut grain: FilmGrain = FilmGrain::default();
    grain.set_amount(0.3).set_size(2.0).set_roughness(0.5);
    grade.set_tone_map(ToneMapOperator::AgX).set_grain(grain);
    let mut lens: LensCorrection = LensCorrection::default();
    lens.set_k1(0.05)
        .set_vignette_ev(-0.3)
        .set_defringe_purple_amount(0.5)
        .set_defringe_green_amount(0.5);
    let mut pcv: PostCropVignette = PostCropVignette::default();
    pcv.set_amount(-0.5).set_feather(0.4).set_highlights(0.3);
    let mut usm: UnsharpMask = UnsharpMask::default();
    usm.set_amount(0.8).set_radius(2).set_threshold(0.01);
    let lut3d: CubeLut = CubeLut::identity(4).unwrap();
    let hdr_lut: CubeLut = CubeLut::parse_cube(
        "LUT_3D_SIZE 2\nDOMAIN_MIN 0 0 0\nDOMAIN_MAX 4 4 4\n0 0 0\n1 0 0\n0 1 0\n1 1 0\n0 0 1\n1 0 1\n0 1 1\n1 1 1\n",
    )
    .unwrap();
    let mut local_adj: LocalAdjustment = LocalAdjustment::default();
    local_adj.set_mask(LocalMask::RadialGradient {
        center_x: 0.5,
        center_y: 0.5,
        radius_x: 0.4,
        radius_y: 0.4,
        rotation_deg: 15.0,
        feather: 0.3,
        invert: false,
        opacity: 0.8,
    });
    let mut delta_adj: Adjustments = Adjustments::default();
    delta_adj.set_exposure(0.5);
    local_adj.set_adjustments(delta_adj);
    let pano_opts: PanoramaOptions = PanoramaOptions::default();
    for (w, h) in shapes {
        let img: Rgba32FImage = build_corrupted_fixture(w, h);
        let finite_img: Rgba32FImage = solid(w, h, [1.0e6, 0.25, 0.0], 1.0);
        let dev: Rgba32FImage = Develop::develop(&img, &full_adj);
        assert_all_finite(&dev, "develop");
        let dev_hdr: Rgba32FImage = Develop::develop(&finite_img, &full_adj);
        assert_all_finite(&dev_hdr, "develop_hdr");
        let cal_out: Rgba32FImage = Develop::apply_camera_calibration(&img, &cal);
        assert_all_finite(&cal_out, "apply_camera_calibration");
        let cur_out: Rgba32FImage = Develop::apply_tone_curve(&img, &curve);
        assert_all_finite(&cur_out, "apply_tone_curve");
        let grd_out: Rgba32FImage = Develop::color_grade(&img, &grade);
        assert_all_finite(&grd_out, "color_grade");
        let lut_out: Rgba32FImage = Develop::apply_lut(&img, &lut3d, 0.8);
        assert_all_finite(&lut_out, "apply_lut_sdr");
        let hlut_out: Rgba32FImage = Develop::apply_lut(&img, &hdr_lut, 0.8);
        assert_all_finite(&hlut_out, "apply_lut_hdr");
        let fused_out: Rgba32FImage = Develop::develop_and_grade_fused(
            &img,
            &full_adj,
            &cal,
            &curve,
            &grade,
            Some((&lut3d, 0.8)),
        );
        assert_all_finite(&fused_out, "develop_and_grade_fused");
        let loc_out: Rgba32FImage = Develop::apply_local_adjustments(&img, &[local_adj.clone()]);
        assert_all_finite(&loc_out, "apply_local_adjustments");
        let lens_out: Rgba32FImage = Develop::lens_correct(&img, &lens);
        assert_all_finite(&lens_out, "lens_correct");
        let pcv_out: Rgba32FImage = Develop::apply_post_crop_vignette(&img, &pcv);
        assert_all_finite(&pcv_out, "apply_post_crop_vignette");
        let usm_out: Rgba32FImage = Develop::unsharp_mask(&img, &usm);
        assert_all_finite(&usm_out, "unsharp_mask");
        let hp_out: Rgba32FImage = Develop::high_pass_sharpen(&img, 2, 0.8);
        assert_all_finite(&hp_out, "high_pass_sharpen");
        let stars_out: Rgba32FImage = Develop::reduce_stars(&img, 0.5, 0.1);
        assert_all_finite(&stars_out, "reduce_stars");
        for method in [
            DenoiseMethod::NonLocalMeans,
            DenoiseMethod::WaveletBayes,
            DenoiseMethod::GuidedFilter,
            DenoiseMethod::GaussianBilateral,
        ] {
            let mut prof: DenoiseProfile = DenoiseProfile::default();
            prof.set_method(method)
                .set_luma_strength(0.6)
                .set_chroma_strength(0.6)
                .set_radius(2);
            let dn: Rgba32FImage = Develop::denoise_advanced(&img, &prof);
            assert_all_finite(&dn, method.key());
        }
        let wb: [f32; 2] = Develop::auto_white_balance(&img);
        assert!(wb[0].is_finite() && wb[1].is_finite());
        let at: Adjustments = Develop::auto_tone(&img);
        assert!(at.get_exposure().is_finite());
        let _gc: Option<[f32; 2]> = Develop::gray_card(&img, 0, 0);
        let _pc: Option<ColorSample> = Develop::probe_color(&img, 0, 0, 1);
        let _sc: ImageScopes = Develop::compute_scopes(&img, 32, 16, 16);
        let _hist: [[u32; 256]; 3] = Develop::histogram(&img);
        let _vl: Result<([[u32; 256]; 3], LinearRange), String> =
            Develop::visible_levels(&img, None);
        let _rm: Vec<f32> = Develop::range_mask(&img, RangeSide::Above);
        let _al: Rgba32FImage = Develop::auto_levels(&finite_img);
        let _rg: Rgba32FImage = Develop::remove_gradient(&finite_img);
        let mut stretch_buf: Rgba32FImage = finite_img.clone();
        let _st: bool = Develop::stretch_display(&mut stretch_buf, true);
        if let Ok(abe) = Develop::extract_background_poly_mode(&img, 2, true) {
            assert_all_finite(&abe, "extract_background_poly_mode");
        }
        if let Ok(fs) = Develop::focus_stack(&[&img, &finite_img], 2) {
            assert_all_finite(&fs, "focus_stack");
        }
        if let Ok(fsa) = Develop::focus_stack_aligned(&[&img, &finite_img], 2) {
            assert_all_finite(&fsa, "focus_stack_aligned");
        }
        if let Ok(hm) = Develop::hdr_merge(&[&img, &finite_img], &[-1.0, 1.0]) {
            assert_all_finite(&hm, "hdr_merge");
        }
        if let Ok(hmd) = Develop::hdr_merge_deghosted(&[&img, &finite_img], &[-1.0, 1.0], 0.8) {
            assert_all_finite(&hmd, "hdr_merge_deghosted");
        }
        let _ef: Result<Rgba32FImage, String> = Develop::exposure_fusion(&[&img, &finite_img]);
        if let Ok(ef_ok) = Develop::exposure_fusion(&[&finite_img, &finite_img]) {
            assert_all_finite(&ef_ok, "exposure_fusion");
        }
        let _pano: Result<Rgba32FImage, String> =
            Develop::stitch_panorama(&[&img, &finite_img], &pano_opts);
        let _cal_err: Result<Rgba32FImage, String> = Develop::calibrate(&img, None, None, None);
        assert_all_finite(&Develop::render_false_color_ire(&img), "false_color");
        assert_all_finite(&Develop::render_zebra(&img, 90.0), "zebra");
        assert_all_finite(
            &Develop::render_focus_peaking(&img, 0.2, [1.0, 0.0, 0.0]),
            "focus_peaking",
        );
        assert_all_finite(
            &Develop::render_gamut_warning(
                &img,
                WorkingColorSpace::Rec2020,
                WorkingColorSpace::LinearSrgb,
                [1.0, 0.0, 1.0],
            ),
            "gamut_warning",
        );
        assert_all_finite(
            &Develop::soft_proof(
                &img,
                WorkingColorSpace::Rec2020,
                WorkingColorSpace::LinearSrgb,
                0.03,
            ),
            "soft_proof",
        );
        for stock in [
            FilmStock::Portra400,
            FilmStock::Velvia50,
            FilmStock::Kodachrome64,
            FilmStock::Cinestill800T,
            FilmStock::TriX400,
            FilmStock::IlfordHp5,
        ] {
            assert_all_finite(
                &Develop::apply_film_emulation(&img, stock, 0.8),
                stock.key(),
            );
        }
        assert_all_finite(&Develop::orton_glow(&img, 4, 0.7, 0.5), "orton_glow");
        assert_all_finite(
            &Develop::tilt_shift_blur(&img, 0.5, 0.25, 0.2, 4, 0.5),
            "tilt_shift_blur",
        );
        assert_all_finite(
            &Develop::tilt_shift_blur(&img, 0.5, 0.25, 0.2, 0, 0.5),
            "tilt_shift_blur_zero",
        );
        assert_all_finite(
            &Develop::bw_channel_mixer(&img, [0.5, 0.0, -0.3, 0.0, -0.5, 0.2], 35.0, 0.4),
            "bw_channel_mixer",
        );
    }
    let mut baked_corrupt: Rgba32FImage = build_corrupted_fixture(256, 256);
    baked_corrupt.put_pixel(3, 3, Rgba([0.4, 0.4, 0.4, f32::INFINITY]));
    baked_corrupt.put_pixel(4, 4, Rgba([0.4, 0.4, 0.4, f32::NAN]));
    let mut no_grain_grade: ColorGrade = grade;
    no_grain_grade.set_grain(FilmGrain::default());
    let baked_out: Rgba32FImage = Develop::develop_and_grade_fused(
        &baked_corrupt,
        &delta_adj,
        &cal,
        &curve,
        &no_grain_grade,
        Some((&lut3d, 0.8)),
    );
    assert_all_finite(&baked_out, "develop_and_grade_fused_baked_256");
}
