use super::*;

#[test]
fn scnr_neutralizes_selected_channel_for_all_three_methods() {
    let img: Rgba32FImage = Rgba32FImage::from_fn(4, 2, |x: u32, y: u32| {
        if x == 0 && y == 0 {
            Rgba([0.2, 0.8, 0.4, 0.9])
        } else if x == 1 && y == 0 {
            Rgba([0.6, 0.3, 0.5, 1.0])
        } else {
            Rgba([0.9, 0.7, 0.2, 0.0])
        }
    });
    let avg: Rgba32FImage =
        Astro::scnr(&img, ScnrChannel::Green, ScnrMethod::AverageNeutral, 1.0).unwrap();
    assert!((avg.get_pixel(0, 0).0[1] - 0.3).abs() < 1.0e-5);
    assert!((avg.get_pixel(1, 0).0[1] - 0.3).abs() < 1.0e-5);
    assert_eq!(avg.get_pixel(0, 0).0[0], 0.2);
    assert_eq!(avg.get_pixel(0, 0).0[2], 0.4);
    assert_eq!(avg.get_pixel(0, 0).0[3].to_bits(), 0.9_f32.to_bits());
    assert_eq!(avg.get_pixel(2, 0).0, img.get_pixel(2, 0).0);
    let max_n: Rgba32FImage =
        Astro::scnr(&img, ScnrChannel::Green, ScnrMethod::MaximumNeutral, 1.0).unwrap();
    assert!((max_n.get_pixel(0, 0).0[1] - 0.4).abs() < 1.0e-5);
    let min_n: Rgba32FImage =
        Astro::scnr(&img, ScnrChannel::Green, ScnrMethod::MinimumNeutral, 1.0).unwrap();
    assert!((min_n.get_pixel(0, 0).0[1] - 0.2).abs() < 1.0e-5);
    let half: Rgba32FImage =
        Astro::scnr(&img, ScnrChannel::Green, ScnrMethod::AverageNeutral, 0.5).unwrap();
    assert!((half.get_pixel(0, 0).0[1] - 0.55).abs() < 1.0e-5);
    let red: Rgba32FImage =
        Astro::scnr(&img, ScnrChannel::Red, ScnrMethod::MaximumNeutral, 1.0).unwrap();
    assert!((red.get_pixel(1, 0).0[0] - 0.5).abs() < 1.0e-5);
    assert!(Astro::scnr(&img, ScnrChannel::Blue, ScnrMethod::AverageNeutral, 1.5).is_err());
    assert!(
        Astro::scnr(
            &img,
            ScnrChannel::Blue,
            ScnrMethod::AverageNeutral,
            f32::NAN
        )
        .is_err()
    );
}

#[test]
fn stretch_mtf_obeys_exact_analytic_identities() {
    let img: Rgba32FImage = Rgba32FImage::from_fn(5, 1, |x: u32, _: u32| {
        let v: f32 = [0.0, 0.1, 0.25, 0.5, 1.0][x as usize];
        Rgba([v, v, v, 1.0])
    });
    let id: Rgba32FImage = Astro::stretch_mtf(&img, 0.0, 0.5, 1.0).unwrap();
    for x in 0..5 {
        assert!((id.get_pixel(x, 0).0[0] - img.get_pixel(x, 0).0[0]).abs() < 1.0e-6);
    }
    let m: f32 = 0.25;
    let out: Rgba32FImage = Astro::stretch_mtf(&img, 0.0, m, 1.0).unwrap();
    assert_eq!(out.get_pixel(0, 0).0[0], 0.0);
    assert!((out.get_pixel(2, 0).0[0] - 0.5).abs() < 1.0e-5);
    assert_eq!(out.get_pixel(4, 0).0[0], 1.0);
    assert!(out.get_pixel(1, 0).0[0] > 0.1 && out.get_pixel(1, 0).0[0] < 0.5);
    assert!(out.get_pixel(3, 0).0[0] > 0.5 && out.get_pixel(3, 0).0[0] < 1.0);
    assert!(Astro::stretch_mtf(&img, 0.5, 0.25, 0.5).is_err());
    assert!(Astro::stretch_mtf(&img, 0.0, 0.0, 1.0).is_err());
    assert!(Astro::stretch_mtf(&img, 0.0, 1.0, 1.0).is_err());
}

#[test]
fn auto_stf_maps_dark_linear_background_to_target_median_linked_and_unlinked() {
    let img: Rgba32FImage = Rgba32FImage::from_fn(64, 64, |x: u32, y: u32| {
        let jitter: f32 = (((x * 37 + y * 53) % 19) as f32 - 9.0) * 0.0004;
        let star: f32 = if (x as i32 - 32).abs() <= 1 && (y as i32 - 32).abs() <= 1 {
            0.8
        } else {
            0.0
        };
        Rgba([
            (0.012 + jitter + star).max(0.0),
            (0.025 + jitter + star).max(0.0),
            (0.016 + jitter + star).max(0.0),
            1.0,
        ])
    });
    let mut unlinked_opts: AutoStfOptions = AutoStfOptions::default();
    unlinked_opts.set_target_background(0.25).set_linked(false);
    let unlinked: Rgba32FImage = Astro::auto_stf(&img, &unlinked_opts).unwrap();
    for ch in 0..3 {
        let mut vals: Vec<f32> = unlinked.pixels().map(|p: &Rgba<f32>| p.0[ch]).collect();
        vals.sort_by(f32::total_cmp);
        let med: f32 = vals[vals.len() / 2];
        assert!(
            (med - 0.25).abs() < 0.02,
            "unlinked ch {ch} median={med}, expected ~0.25"
        );
    }
    let mut linked_opts: AutoStfOptions = AutoStfOptions::default();
    linked_opts.set_target_background(0.25).set_linked(true);
    let linked: Rgba32FImage = Astro::auto_stf(&img, &linked_opts).unwrap();
    let mut med_rgb: [f32; 3] = [0.0; 3];
    for ch in 0..3 {
        let mut vals: Vec<f32> = linked.pixels().map(|p: &Rgba<f32>| p.0[ch]).collect();
        vals.sort_by(f32::total_cmp);
        med_rgb[ch] = vals[vals.len() / 2];
    }
    assert!(
        med_rgb[1] > med_rgb[2] && med_rgb[2] > med_rgb[0],
        "linked STF must preserve relative channel order: {med_rgb:?}"
    );
}

#[test]
fn stretch_arcsinh_preserves_exact_color_ratios_and_lifts_faint_signal() {
    let img: Rgba32FImage = Rgba32FImage::from_fn(4, 1, |x: u32, _: u32| match x {
        0 => Rgba([0.04, 0.02, 0.01, 1.0]),
        1 => Rgba([0.02, 0.06, 0.03, 1.0]),
        2 => Rgba([1.0, 1.0, 1.0, 1.0]),
        _ => Rgba([0.0, 0.0, 0.0, 1.0]),
    });
    let out: Rgba32FImage = Astro::stretch_arcsinh(&img, 50.0, 0.0).unwrap();
    let p0: [f32; 4] = out.get_pixel(0, 0).0;
    assert!(p0[0] > 0.15, "faint signal should be lifted: {}", p0[0]);
    assert!((p0[0] / p0[1] - 2.0).abs() < 1.0e-4);
    assert!((p0[1] / p0[2] - 2.0).abs() < 1.0e-4);
    let p1: [f32; 4] = out.get_pixel(1, 0).0;
    assert!((p1[1] / p1[0] - 3.0).abs() < 1.0e-4);
    assert!((p1[1] / p1[2] - 2.0).abs() < 1.0e-4);
    assert!((out.get_pixel(2, 0).0[0] - 1.0).abs() < 1.0e-5);
    assert_eq!(out.get_pixel(3, 0).0[0], 0.0);
    let identity: Rgba32FImage = Astro::stretch_arcsinh(&img, 0.0, 0.0).unwrap();
    assert!((identity.get_pixel(0, 0).0[0] - 0.04).abs() < 1.0e-6);
    assert!(Astro::stretch_arcsinh(&img, -1.0, 0.0).is_err());
    assert!(Astro::stretch_arcsinh(&img, 10.0, 1.0).is_err());
}

#[test]
fn stretch_ghs_is_strictly_monotonic_c1_across_all_b_regimes_and_protects_bounds() {
    let ramp: Rgba32FImage = Rgba32FImage::from_fn(201, 1, |x: u32, _: u32| {
        let v: f32 = x as f32 / 200.0;
        Rgba([v, v * 0.6, v * 0.3, 1.0])
    });
    for b in [-3.0_f32, -1.0, 0.0, 1.5, 6.0] {
        let mut opts: GhsOptions = GhsOptions::default();
        opts.set_stretch_factor(4.0)
            .set_local_intensity(b)
            .set_symmetry_point(0.2)
            .set_shadow_protect(0.05)
            .set_highlight_protect(0.85)
            .set_color_stretch(false);
        let out: Rgba32FImage = Astro::stretch_ghs(&ramp, &opts).unwrap();
        assert!((out.get_pixel(0, 0).0[0] - 0.0).abs() < 1.0e-5);
        assert!((out.get_pixel(200, 0).0[0] - 1.0).abs() < 1.0e-5);
        for x in 1..201 {
            let prev: f32 = out.get_pixel(x - 1, 0).0[0];
            let curr: f32 = out.get_pixel(x, 0).0[0];
            assert!(
                curr > prev && curr.is_finite(),
                "GHS non-monotonic at b={b}, x={x}: {prev} -> {curr}"
            );
        }
        let slope_sp: f32 = out.get_pixel(41, 0).0[0] - out.get_pixel(39, 0).0[0];
        let slope_hi: f32 = out.get_pixel(191, 0).0[0] - out.get_pixel(189, 0).0[0];
        assert!(
            slope_sp > slope_hi * 1.2,
            "GHS b={b} should concentrate slope near SP: sp={slope_sp}, hi={slope_hi}"
        );
    }
    let mut color_opts: GhsOptions = GhsOptions::default();
    color_opts
        .set_stretch_factor(3.0)
        .set_local_intensity(1.0)
        .set_symmetry_point(0.2)
        .set_color_stretch(true);
    let color_out: Rgba32FImage = Astro::stretch_ghs(&ramp, &color_opts).unwrap();
    let sample: [f32; 4] = color_out.get_pixel(40, 0).0;
    assert!((sample[1] / sample[0] - 0.6).abs() < 1.0e-3);
    assert!((sample[2] / sample[0] - 0.3).abs() < 1.0e-3);
    let mut id_opts: GhsOptions = GhsOptions::default();
    id_opts.set_stretch_factor(0.0);
    let id_out: Rgba32FImage = Astro::stretch_ghs(&ramp, &id_opts).unwrap();
    assert!((id_out.get_pixel(73, 0).0[0] - ramp.get_pixel(73, 0).0[0]).abs() < 1.0e-6);
    let mut bad_opts: GhsOptions = GhsOptions::default();
    bad_opts.set_symmetry_point(0.3).set_highlight_protect(0.2);
    assert!(Astro::stretch_ghs(&ramp, &bad_opts).is_err());
    let hdr: Rgba32FImage = Rgba32FImage::from_fn(2, 1, |x: u32, _: u32| {
        if x == 0 {
            Rgba([2.5, 1.5, 0.5, 1.0])
        } else {
            Rgba([9.0, 9.0, 9.0, 0.0])
        }
    });
    let ghs_hdr: Rgba32FImage = Astro::stretch_ghs(&hdr, &GhsOptions::default()).unwrap();
    assert!(ghs_hdr.get_pixel(0, 0).0[0] > 1.0 && ghs_hdr.get_pixel(0, 0).0[0].is_finite());
    assert_eq!(ghs_hdr.get_pixel(1, 0).0, hdr.get_pixel(1, 0).0);
    let bp_out: Rgba32FImage = Astro::stretch_arcsinh(&ramp, 20.0, 0.05).unwrap();
    assert_eq!(bp_out.get_pixel(10, 0).0[0], 0.0);
    assert!(bp_out.get_pixel(12, 0).0[0] > 0.0);
    let flat_const: Rgba32FImage = Rgba32FImage::from_pixel(16, 16, Rgba([0.1, 0.1, 0.1, 1.0]));
    let stf_const: Rgba32FImage = Astro::auto_stf(&flat_const, &AutoStfOptions::default()).unwrap();
    assert!(
        stf_const
            .pixels()
            .all(|p: &Rgba<f32>| p.0.iter().all(|v: &f32| v.is_finite()))
    );
}
