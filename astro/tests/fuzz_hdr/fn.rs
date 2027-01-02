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
    }
}
