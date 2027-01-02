use super::*;

fn assert_all_finite(img: &Rgba32FImage, label: &str, api: &str) {
    for (idx, &v) in img.as_raw().iter().enumerate() {
        assert!(
            v.is_finite(),
            "{label}::{api}: non-finite value {v} at offset {idx}"
        );
    }
}

#[test]
fn all_public_astro_apis_survive_tiny_nonsquare_zero_hdr_and_nonfinite_fuzz() {
    let mut poisoned: Rgba32FImage = Rgba32FImage::from_pixel(24, 24, Rgba([0.1, 0.2, 0.3, 1.0]));
    poisoned.put_pixel(3, 4, Rgba([f32::NAN, 0.2, 0.3, 1.0]));
    poisoned.put_pixel(10, 11, Rgba([f32::INFINITY, f32::NEG_INFINITY, 0.5, 1.0]));
    poisoned.put_pixel(15, 16, Rgba([0.4, 0.5, 0.6, f32::NAN]));
    let cases: [(&str, Rgba32FImage); 10] = [
        ("empty_0x0", Rgba32FImage::new(0, 0)),
        (
            "tiny_1x1",
            Rgba32FImage::from_pixel(1, 1, Rgba([0.5, 0.4, 0.3, 1.0])),
        ),
        (
            "tiny_2x2",
            Rgba32FImage::from_pixel(2, 2, Rgba([0.5, 0.4, 0.3, 1.0])),
        ),
        (
            "strip_1x16",
            Rgba32FImage::from_pixel(1, 16, Rgba([0.2, 0.3, 0.4, 1.0])),
        ),
        (
            "strip_16x1",
            Rgba32FImage::from_pixel(16, 1, Rgba([0.2, 0.3, 0.4, 1.0])),
        ),
        (
            "zeros_16x16",
            Rgba32FImage::from_pixel(16, 16, Rgba([0.0, 0.0, 0.0, 1.0])),
        ),
        (
            "hdr_1e6",
            Rgba32FImage::from_pixel(16, 16, Rgba([1.0e6, 5.0e5, 2.5e5, 1.0])),
        ),
        (
            "signed_neg",
            Rgba32FImage::from_pixel(16, 16, Rgba([-10.0, -5.0, 0.5, 1.0])),
        ),
        (
            "all_nan",
            Rgba32FImage::from_pixel(
                8,
                8,
                Rgba([f32::NAN, f32::INFINITY, f32::NEG_INFINITY, f32::NAN]),
            ),
        ),
        ("poisoned_24x24", poisoned),
    ];
    for (name, img) in &cases {
        let single: [&Rgba32FImage; 1] = [img];
        let _m: Result<[f32; 4], String> = Astro::measure_rgb(img);
        if let Ok(out) = Astro::shift_rgb(img, [0.5, -0.5, 0.25, 0.25]) {
            assert_all_finite(&out, name, "shift_rgb");
        }
        if let Ok(aligned) = Astro::align(&single, Registration::None) {
            for frame in &aligned {
                assert_all_finite(frame, name, "align");
            }
        }
        let _an: Result<StackResult<()>, String> =
            Astro::analyze_stack(&single, &StackOptions::default());
        if let Ok(st) = Astro::stack(&single, &StackOptions::default()) {
            assert_all_finite(st.get_image(), name, "stack");
        }
        if let Ok((st, lo, hi)) =
            Astro::stack_with_rejection_maps(&single, &StackOptions::default())
        {
            assert_all_finite(st.get_image(), name, "stack_rej_img");
            assert_all_finite(&lo, name, "stack_rej_lo");
            assert_all_finite(&hi, name, "stack_rej_hi");
        }
        let _sm: Result<(Vec<f32>, usize), String> = Astro::star_mask(img, 4.0, 3.0, 2.0);
        if let Ok(out) = Astro::luma_wavelets(img, [0.2; 6], [1.0; 6], 0.2) {
            if !name.contains("nan") && !name.contains("poisoned") {
                assert_all_finite(&out, name, "luma_wavelets");
            } else if *name == "poisoned_24x24" {
                for (src_p, out_p) in img.pixels().zip(out.pixels()) {
                    if src_p.0.iter().all(|v: &f32| v.is_finite()) {
                        assert!(out_p.0.iter().all(|v: &f32| v.is_finite()));
                    }
                }
            }
        }
        if let Ok(out) = Astro::luma_wavelets_oklab(img, [0.2; 6], [1.0; 6], 0.2) {
            if !name.contains("nan") && !name.contains("poisoned") {
                assert_all_finite(&out, name, "luma_wavelets_oklab");
            } else if *name == "poisoned_24x24" {
                for (src_p, out_p) in img.pixels().zip(out.pixels()) {
                    if src_p.0.iter().all(|v: &f32| v.is_finite()) {
                        assert!(out_p.0.iter().all(|v: &f32| v.is_finite()));
                    }
                }
            }
        }
        let wav: Rgba32FImage = Astro::wavelets(img, [0.2; 6], 1.0);
        if !name.contains("nan") && !name.contains("poisoned") {
            assert_all_finite(&wav, name, "wavelets");
        } else {
            for (idx, p) in wav.pixels().enumerate() {
                assert!(
                    p.0[0].is_finite() && p.0[1].is_finite() && p.0[2].is_finite(),
                    "{name}: wavelets RGB non-finite at pixel {idx}: {:?}",
                    p.0
                );
            }
        }
        if let Ok(out) = Astro::drizzle(&single, &DrizzleOptions::default()) {
            assert_all_finite(&out, name, "drizzle");
        }
        if let Ok(out) = Astro::deconvolve_rl(img, &DeconvolveOptions::default()) {
            assert_all_finite(&out, name, "deconvolve_rl");
        }
        if let Ok(out) =
            Astro::deconvolve_rl_regularized(img, &DeconvolveRegularizedOptions::default())
        {
            assert_all_finite(&out, name, "deconvolve_rl_regularized");
        }
        let _psf: Result<MoffatPsf, String> = Astro::estimate_moffat_psf(img, 4.0);
        let _ms: Result<StarFieldReport, String> = Astro::measure_stars(img, 4.0);
        let _tilt: Result<StarTiltReport, String> = Astro::analyze_star_tilt(img, 4.0);
        if let Ok(out) = Astro::stack_comet(&single, &CometOptions::default()) {
            assert_all_finite(&out, name, "stack_comet");
        }
        let mut eph_opts: CometEphemerisOptions = CometEphemerisOptions::default();
        eph_opts.set_timestamps_sec(vec![0.0]);
        if let Ok(out) = Astro::stack_comet_ephemeris(&single, &eph_opts) {
            assert_all_finite(&out, name, "stack_comet_ephemeris");
        }
        let mut derot_opts: DerotationOptions = DerotationOptions::default();
        derot_opts.set_timestamps_sec(vec![0.0]);
        if let Ok(out) = Astro::derotate_planet(&single, &derot_opts) {
            assert_all_finite(&out, name, "derotate_planet");
        }
        let mut oblate_opts: OblateDerotationOptions = OblateDerotationOptions::default();
        oblate_opts.set_timestamps_sec(vec![0.0]);
        if let Ok(out) = Astro::derotate_planet_oblate(&single, &oblate_opts) {
            assert_all_finite(&out, name, "derotate_planet_oblate");
        }
        if let Ok(out) = Astro::build_master(&single, MasterKind::Dark, Combine::Median) {
            assert_all_finite(&out, name, "build_master");
        }
        if let Ok((sl, st)) = Astro::extract_starless(img, &StarlessOptions::default()) {
            assert_all_finite(&sl, name, "extract_starless_sl");
            assert_all_finite(&st, name, "extract_starless_st");
            if let Ok(rec) = Astro::recompose_stars(&sl, &st, StarRecomposeMode::Screen, 1.0) {
                assert_all_finite(&rec, name, "recompose_stars");
            }
        }
        if let Ok(out) = Astro::scnr(img, ScnrChannel::Green, ScnrMethod::AverageNeutral, 0.8) {
            assert_all_finite(&out, name, "scnr");
        }
        if let Ok(out) = Astro::stretch_mtf(img, 0.0, 0.25, 1.0) {
            assert_all_finite(&out, name, "stretch_mtf");
        }
        if let Ok(out) = Astro::auto_stf(img, &AutoStfOptions::default()) {
            assert_all_finite(&out, name, "auto_stf");
        }
        if let Ok(out) = Astro::stretch_arcsinh(img, 25.0, 0.0) {
            assert_all_finite(&out, name, "stretch_arcsinh");
        }
        if let Ok(out) = Astro::stretch_ghs(img, &GhsOptions::default()) {
            assert_all_finite(&out, name, "stretch_ghs");
        }
        if let Ok(out) = Astro::neutralize_background(img, 0.2) {
            assert_all_finite(&out, name, "neutralize_background");
        }
        if let Ok(out) = Astro::photometric_color_calibrate(img, &PccOptions::default()) {
            assert_all_finite(&out, name, "photometric_color_calibrate");
        }
        if let Ok(out) = Astro::cosmetic_correct(img, &CosmeticOptions::default()) {
            assert_all_finite(&out, name, "cosmetic_correct");
        }
        if let Ok(out) =
            Astro::calibrate_optimized(img, Some(img), None, None, &CalibrationOptions::default())
        {
            assert_all_finite(&out, name, "calibrate_optimized");
        }
        if let Ok(out) = Astro::local_normalize(img, img, &LocalNormOptions::default()) {
            assert_all_finite(&out, name, "local_normalize");
        }
        if let Ok(out) = Astro::stitch_mosaic(&single, &MosaicOptions::default()) {
            assert_all_finite(&out, name, "stitch_mosaic");
        }
        if let Ok(out) = Astro::drizzle_bayer(&single, &BayerDrizzleOptions::default()) {
            assert_all_finite(&out, name, "drizzle_bayer");
        }
        let _aps: Result<Vec<AlignmentPoint>, String> =
            Astro::place_adaptive_aps(img, &AdaptiveApOptions::default());
        if let Ok(st) = Astro::stack_adaptive_aps(&single, &AdaptiveApOptions::default()) {
            assert_all_finite(st.get_image(), name, "stack_adaptive_aps");
        }
        let _tel: Result<LuckyTelemetry, String> = Astro::analyze_lucky_telemetry(&single);
        if let Ok((frames, _offs)) = Astro::stabilize_roi(&single, &RoiStabilizeOptions::default())
        {
            for f in &frames {
                assert_all_finite(f, name, "stabilize_roi");
            }
        }
        for palette in [
            NarrowbandPalette::ShoHubble,
            NarrowbandPalette::HooBicolor,
            NarrowbandPalette::Foraxx,
            NarrowbandPalette::HaRgbContinuum,
        ] {
            let mut nb_opts: NarrowbandOptions = NarrowbandOptions::default();
            nb_opts.set_palette(palette);
            if let Ok(out) = Astro::blend_narrowband(img, Some(img), Some(img), Some(img), &nb_opts)
            {
                assert_all_finite(&out, name, "blend_narrowband");
            }
        }
        if let Ok((cor, model)) = Astro::extract_background_dbe(img, &DbeOptions::default()) {
            assert_all_finite(&cor, name, "extract_background_dbe_cor");
            assert_all_finite(&model, name, "extract_background_dbe_model");
        }
        let mut div_opts: DbeOptions = DbeOptions::default();
        div_opts.set_mode(DbeMode::Division);
        if let Ok((cor, model)) = Astro::extract_background_dbe(img, &div_opts) {
            assert_all_finite(&cor, name, "extract_background_dbe_div_cor");
            assert_all_finite(&model, name, "extract_background_dbe_div_model");
        }
        if let Ok(out) = Astro::reduce_stars_morph(img, &StarReduceOptions::default()) {
            assert_all_finite(&out, name, "reduce_stars_morph");
        }
        if let Ok(out) = Astro::repair_star_cores(img, &StarRepairOptions::default()) {
            assert_all_finite(&out, name, "repair_star_cores");
        }
        if let Ok(out) = Astro::deconvolve_wiener_psf(img, &WienerDeconvolveOptions::default()) {
            assert_all_finite(&out, name, "deconvolve_wiener_psf");
        }
        if let Ok((aligned, dx, dy, peak)) =
            Astro::align_surface_fft(img, img, ResampleFilter::Bilinear)
        {
            assert_all_finite(&aligned, name, "align_surface_fft");
            assert!(dx.is_finite() && dy.is_finite() && peak.is_finite());
        }
        if let Ok(out) = Astro::hdr_multiscale_transform(img, &HdrMtOptions::default()) {
            assert_all_finite(&out, name, "hdr_multiscale_transform");
        }
        let wcs_def: WcsSolution = WcsSolution::default();
        if let Ok((mosaic, _wcs)) =
            Astro::reproject_wcs_mosaic(&[(img, &wcs_def)], &WcsMosaicOptions::default())
        {
            assert_all_finite(&mosaic, name, "reproject_wcs_mosaic");
        }
        let cat_entry: SkyCatalogEntry = SkyCatalogEntry::default();
        if let Ok(objs) =
            Astro::project_catalog_objects(&wcs_def, img.width(), img.height(), &[cat_entry])
        {
            for obj in &objs {
                assert!(obj.get_x().is_finite() && obj.get_y().is_finite());
            }
        }
    }
}

#[test]
fn extreme_hdr_narrowband_ghs_arcsinh_and_scnr_saturate_finitely() {
    let hdr_1e38: Rgba32FImage =
        Rgba32FImage::from_pixel(16, 16, Rgba([1.0e38, 1.0e38, 1.0e38, 1.0]));
    for palette in [
        NarrowbandPalette::ShoHubble,
        NarrowbandPalette::HooBicolor,
        NarrowbandPalette::Foraxx,
    ] {
        for scnr_amt in [0.0_f32, 0.8_f32] {
            let mut opts: NarrowbandOptions = NarrowbandOptions::default();
            opts.set_palette(palette);
            opts.set_ha_weight(5.0);
            opts.set_oiii_weight(5.0);
            opts.set_sii_weight(5.0);
            opts.set_scnr_amount(scnr_amt);
            let out: Rgba32FImage =
                Astro::blend_narrowband(&hdr_1e38, Some(&hdr_1e38), Some(&hdr_1e38), None, &opts)
                    .unwrap();
            assert_all_finite(&out, "hdr_1e38", "blend_narrowband");
            let px: [f32; 4] = out.get_pixel(8, 8).0;
            assert!(
                px[0] > 1.0e37 && px[1] > 1.0e37 && px[2] > 1.0e37,
                "palette={palette:?} scnr={scnr_amt}: expected saturated HDR RGB, got {px:?}"
            );
        }
    }
    let sky_rgb: Rgba32FImage = Rgba32FImage::from_pixel(16, 16, Rgba([0.02, 0.02, 0.02, 1.0]));
    let mut ha_spike: Rgba32FImage =
        Rgba32FImage::from_pixel(16, 16, Rgba([0.02, 0.02, 0.02, 1.0]));
    ha_spike.put_pixel(8, 8, Rgba([1.0e38, 1.0e38, 1.0e38, 1.0]));
    let mut cont_opts: NarrowbandOptions = NarrowbandOptions::default();
    cont_opts.set_palette(NarrowbandPalette::HaRgbContinuum);
    cont_opts.set_ha_weight(5.0);
    let cont_out: Rgba32FImage =
        Astro::blend_narrowband(&ha_spike, None, None, Some(&sky_rgb), &cont_opts).unwrap();
    assert_all_finite(&cont_out, "hdr_1e38", "HaRgbContinuum");
    let spike_px: [f32; 4] = cont_out.get_pixel(8, 8).0;
    assert!(
        spike_px[0] > 1.0e37,
        "expected saturated red, got {spike_px:?}"
    );
    assert!((spike_px[1] - 0.02).abs() < 1.0e-6);
    assert!((spike_px[2] - 0.02).abs() < 1.0e-6);
    let mut star_rgb: Rgba32FImage =
        Rgba32FImage::from_pixel(32, 32, Rgba([0.01, 0.01, 0.01, 1.0]));
    for dy in -1_i32..=1 {
        for dx in -1_i32..=1 {
            star_rgb.put_pixel(
                (16 + dx) as u32,
                (16 + dy) as u32,
                Rgba([f32::MAX, f32::MAX, f32::MAX, 1.0]),
            );
        }
    }
    let mut star_opts: NarrowbandOptions = NarrowbandOptions::default();
    star_opts.set_palette(NarrowbandPalette::ShoHubble);
    star_opts.set_ha_weight(5.0);
    star_opts.set_oiii_weight(5.0);
    star_opts.set_sii_weight(5.0);
    star_opts.set_preserve_star_color(true);
    let star_out: Rgba32FImage = Astro::blend_narrowband(
        &star_rgb,
        Some(&star_rgb),
        Some(&star_rgb),
        Some(&star_rgb),
        &star_opts,
    )
    .unwrap();
    assert_all_finite(&star_out, "hdr_star", "blend_narrowband_preserve_stars");
    let hdr_3e38: Rgba32FImage =
        Rgba32FImage::from_pixel(16, 16, Rgba([3.0e38, 3.0e38, 3.0e38, 1.0]));
    for color_stretch in [false, true] {
        for local_b in [1.0_f32, 2.0_f32, -2.0_f32] {
            let mut ghs_opts: GhsOptions = GhsOptions::default();
            ghs_opts.set_stretch_factor(20.0);
            ghs_opts.set_local_intensity(local_b);
            ghs_opts.set_shadow_protect(0.0);
            ghs_opts.set_symmetry_point(0.5);
            ghs_opts.set_highlight_protect(0.5);
            ghs_opts.set_color_stretch(color_stretch);
            let ghs_out: Rgba32FImage = Astro::stretch_ghs(&hdr_3e38, &ghs_opts).unwrap();
            assert_all_finite(&ghs_out, "hdr_3e38", "stretch_ghs");
            let gpx: [f32; 4] = ghs_out.get_pixel(8, 8).0;
            assert!(
                gpx[0] > 1.0e37 && gpx[1] > 1.0e37 && gpx[2] > 1.0e37,
                "ghs color={color_stretch} b={local_b}: expected saturated HDR, got {gpx:?}"
            );
        }
    }
    let arcsinh_lin: Rgba32FImage = Astro::stretch_arcsinh(&hdr_1e38, 0.0, 0.99).unwrap();
    assert_all_finite(&arcsinh_lin, "hdr_1e38", "stretch_arcsinh_linear");
    assert!(arcsinh_lin.get_pixel(8, 8).0[0] > 1.0e37);
    let arcsinh_nl: Rgba32FImage = Astro::stretch_arcsinh(&hdr_1e38, 10.0, 0.99).unwrap();
    assert_all_finite(&arcsinh_nl, "hdr_1e38", "stretch_arcsinh_nonlinear");
    let scnr_in: Rgba32FImage =
        Rgba32FImage::from_pixel(16, 16, Rgba([3.0e38, 3.3e38, 3.0e38, 1.0]));
    let scnr_out: Rgba32FImage = Astro::scnr(
        &scnr_in,
        ScnrChannel::Green,
        ScnrMethod::AverageNeutral,
        1.0,
    )
    .unwrap();
    assert_all_finite(&scnr_out, "hdr_3e38", "scnr_avg");
    let spx: [f32; 4] = scnr_out.get_pixel(8, 8).0;
    assert!(
        (spx[1] - 3.0e38).abs() <= 1.0e33,
        "scnr AverageNeutral failed to suppress 3.3e38 green to 3.0e38: got {spx:?}"
    );
    let max_hdr: Rgba32FImage =
        Rgba32FImage::from_pixel(16, 16, Rgba([f32::MAX, f32::MAX, f32::MAX, 1.0]));
    for method in [
        ScnrMethod::AverageNeutral,
        ScnrMethod::MaximumNeutral,
        ScnrMethod::MinimumNeutral,
    ] {
        let out: Rgba32FImage = Astro::scnr(&max_hdr, ScnrChannel::Green, method, 1.0e-8).unwrap();
        assert_all_finite(&out, "f32_max", "scnr_tiny_amount");
        assert!(out.get_pixel(8, 8).0[1] > 3.0e38);
    }
    let (dbe_sub, dbe_sub_model): (Rgba32FImage, Rgba32FImage) =
        Astro::extract_background_dbe(&hdr_1e38, &DbeOptions::default()).unwrap();
    assert_all_finite(&dbe_sub, "hdr_1e38", "dbe_sub");
    assert_all_finite(&dbe_sub_model, "hdr_1e38", "dbe_sub_model");
    let mut dbe_div_opts: DbeOptions = DbeOptions::default();
    dbe_div_opts.set_mode(DbeMode::Division);
    let (dbe_div, dbe_div_model): (Rgba32FImage, Rgba32FImage) =
        Astro::extract_background_dbe(&hdr_1e38, &dbe_div_opts).unwrap();
    assert_all_finite(&dbe_div, "hdr_1e38", "dbe_div");
    assert_all_finite(&dbe_div_model, "hdr_1e38", "dbe_div_model");
    let mut reduce_all: StarReduceOptions = StarReduceOptions::default();
    reduce_all.set_preserve_nebula(false);
    let red_hdr: Rgba32FImage = Astro::reduce_stars_morph(&max_hdr, &reduce_all).unwrap();
    assert_all_finite(&red_hdr, "f32_max", "reduce_stars_morph");
    let rep_hdr: Rgba32FImage =
        Astro::repair_star_cores(&max_hdr, &StarRepairOptions::default()).unwrap();
    assert_all_finite(&rep_hdr, "f32_max", "repair_star_cores");
    let wcs_def: WcsSolution = WcsSolution::default();
    let (ra_ext, dec_ext): (f64, f64) = Astro::wcs_pixel_to_sky(&wcs_def, 1.0e12, -1.0e12).unwrap();
    assert!(ra_ext.is_finite() && dec_ext.is_finite());
    let wiener_hdr: Rgba32FImage =
        Astro::deconvolve_wiener_psf(&hdr_1e38, &WienerDeconvolveOptions::default()).unwrap();
    assert_all_finite(&wiener_hdr, "hdr_1e38", "deconvolve_wiener_psf");
    let mut wiener_rgb_opts: WienerDeconvolveOptions = WienerDeconvolveOptions::default();
    wiener_rgb_opts.set_luma_only(false);
    let wiener_rgb_hdr: Rgba32FImage =
        Astro::deconvolve_wiener_psf(&hdr_1e38, &wiener_rgb_opts).unwrap();
    assert_all_finite(&wiener_rgb_hdr, "hdr_1e38", "deconvolve_wiener_psf_rgb");
    let (aligned_hdr, dx_h, dy_h, pk_h): (Rgba32FImage, f32, f32, f32) =
        Astro::align_surface_fft(&hdr_1e38, &hdr_1e38, ResampleFilter::Bicubic).unwrap();
    assert_all_finite(&aligned_hdr, "hdr_1e38", "align_surface_fft");
    assert!(dx_h.is_finite() && dy_h.is_finite() && pk_h.is_finite());
    let hdrmt_hdr: Rgba32FImage =
        Astro::hdr_multiscale_transform(&max_hdr, &HdrMtOptions::default()).unwrap();
    assert_all_finite(&hdrmt_hdr, "f32_max", "hdr_multiscale_transform");
    let (wcs_mos_hdr, _out_w): (Rgba32FImage, WcsSolution) =
        Astro::reproject_wcs_mosaic(&[(&hdr_1e38, &wcs_def)], &WcsMosaicOptions::default())
            .unwrap();
    assert_all_finite(&wcs_mos_hdr, "hdr_1e38", "reproject_wcs_mosaic");
    let stf_hdr: Rgba32FImage = Astro::auto_stf(&max_hdr, &AutoStfOptions::default()).unwrap();
    assert_all_finite(&stf_hdr, "f32_max", "auto_stf");
}
