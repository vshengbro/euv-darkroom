use super::*;

fn synthetic_stars(rotation: f32, dx: f32, dy: f32) -> Rgba32FImage {
    let points: [(f32, f32, f32); 12] = [
        (24.3, 21.7, 0.9),
        (61.2, 18.9, 1.4),
        (108.6, 23.4, 0.7),
        (142.1, 35.3, 1.1),
        (31.8, 59.1, 0.8),
        (85.4, 46.6, 0.6),
        (129.9, 63.8, 1.5),
        (151.2, 89.4, 0.75),
        (22.6, 107.3, 1.2),
        (67.7, 94.2, 0.55),
        (114.1, 111.7, 1.0),
        (137.6, 134.2, 0.85),
    ];
    let mut output: Rgba32FImage =
        Rgba32FImage::from_pixel(192, 192, Rgba([0.01, 0.01, 0.01, 1.0]));
    let (sin, cos): (f32, f32) = rotation.sin_cos();
    for (px, py, brightness) in points {
        let rx: f32 = px - 96.0;
        let ry: f32 = py - 96.0;
        let cx: f32 = 96.0 + cos * rx - sin * ry + dx;
        let cy: f32 = 96.0 + sin * rx + cos * ry + dy;
        for y in (cy as i32 - 5)..=(cy as i32 + 5) {
            for x in (cx as i32 - 5)..=(cx as i32 + 5) {
                if x >= 0 && y >= 0 && x < 192 && y < 192 {
                    let distance: f32 =
                        (x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2);
                    let value: f32 = (-distance / 2.2).exp() * brightness;
                    let pixel: Rgba<f32> = *output.get_pixel(x as u32, y as u32);
                    output.put_pixel(
                        x as u32,
                        y as u32,
                        Rgba([
                            pixel.0[0] + value,
                            pixel.0[1] + value,
                            pixel.0[2] + value,
                            1.0,
                        ]),
                    );
                }
            }
        }
    }
    output
}

fn scaled_planet(cx: f32, cy: f32, scale: f32) -> Rgba32FImage {
    Rgba32FImage::from_fn(96, 96, |x: u32, y: u32| {
        let r: f32 = ((x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2)).sqrt();
        let v: f32 = if r < 14.0 {
            scale * (1.0 - 0.3 * (r / 14.0))
        } else {
            0.0
        };
        Rgba([v, v * 0.85, v * 0.7, 1.0])
    })
}

fn draw_gaussian(image: &mut Rgba32FImage, cx: f32, cy: f32, sigma: f32, amp: [f32; 3]) {
    let (w, h): (u32, u32) = image.dimensions();
    let rad: i32 = (sigma * 4.0).ceil() as i32;
    let denom: f32 = 2.0 * sigma * sigma;
    for y in (cy as i32 - rad).max(0)..=(cy as i32 + rad).min(h as i32 - 1) {
        for x in (cx as i32 - rad).max(0)..=(cx as i32 + rad).min(w as i32 - 1) {
            let d2: f32 = (x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2);
            let k: f32 = (-d2 / denom).exp();
            let p: &mut Rgba<f32> = image.get_pixel_mut(x as u32, y as u32);
            p.0[0] += amp[0] * k;
            p.0[1] += amp[1] * k;
            p.0[2] += amp[2] * k;
        }
    }
}

#[test]
fn star_registration_handles_large_rotations_and_meridian_flip() {
    let reference: Rgba32FImage = synthetic_stars(0.0, 0.0, 0.0);
    for (angle, dx, dy) in [
        (0.55_f32, 3.2_f32, -2.1_f32),
        (FRAC_PI_2, -2.5, 1.75),
        (PI, 2.0, -1.5),
    ] {
        let rotated: Rgba32FImage = synthetic_stars(angle, dx, dy);
        let mut options: StackOptions = StackOptions::default();
        options.set_registration(Registration::Stars);
        options.set_local(false);
        let result: StackResult = Astro::stack(&[&reference, &rotated], &options).unwrap();
        let offset: Offset = result.get_offsets()[1];
        let angle_diff: f32 = (offset.get_rotation() - angle)
            .sin()
            .atan2((offset.get_rotation() - angle).cos())
            .abs();
        assert!(
            angle_diff < 0.01,
            "angle={angle}: measured rotation={}, diff={angle_diff}",
            offset.get_rotation()
        );
        assert!(
            (offset.get_dx() - dx).abs() < 0.25,
            "angle={angle}: dx={} expected={dx}",
            offset.get_dx()
        );
        assert!(
            (offset.get_dy() - dy).abs() < 0.25,
            "angle={angle}: dy={} expected={dy}",
            offset.get_dy()
        );
    }
}

#[test]
fn planet_registration_is_invariant_across_hdr_and_faint_scales() {
    for scale in [1.0e-4_f32, 1.0_f32, 1.0e4_f32] {
        let reference: Rgba32FImage = scaled_planet(42.0, 44.0, scale);
        let shifted: Rgba32FImage = scaled_planet(47.25, 41.5, scale);
        let mut options: StackOptions = StackOptions::default();
        options.set_registration(Registration::Planet);
        options.set_local(false);
        let result: StackResult = Astro::stack(&[&reference, &shifted], &options).unwrap();
        let offset: Offset = result.get_offsets()[1];
        assert!(
            (offset.get_dx() - 5.25).abs() < 0.08,
            "scale={scale}: dx={}",
            offset.get_dx()
        );
        assert!(
            (offset.get_dy() + 2.5).abs() < 0.08,
            "scale={scale}: dy={}",
            offset.get_dy()
        );
    }
}

#[test]
fn winsorized_kappa_sigma_and_weighted_mean_reject_outliers() {
    let base: [f32; 5] = [0.20, 0.22, 0.21, 0.19, 4.50];
    let imgs: Vec<Rgba32FImage> = base
        .iter()
        .map(|&v: &f32| Rgba32FImage::from_pixel(16, 16, Rgba([v, v, v, 1.0])))
        .collect();
    let refs: Vec<&Rgba32FImage> = imgs.iter().collect();
    for mode in [
        Combine::Winsorized,
        Combine::KappaSigma,
        Combine::WeightedMean,
    ] {
        let mut opts: StackOptions = StackOptions::default();
        opts.set_combine(mode)
            .set_keep(1.0)
            .set_kappa_low(2.0)
            .set_kappa_high(2.0);
        let out: Rgba32FImage = Astro::stack(&refs, &opts).unwrap().into_image();
        let v: f32 = out.get_pixel(8, 8).0[0];
        assert!(
            (v - 0.205).abs() < 0.02,
            "mode={mode:?}: outlier leaked into mean {v}"
        );
    }
}

#[test]
fn linear_fit_and_sky_normalization_equalize_varying_backgrounds() {
    let mut frames_owned: Vec<Rgba32FImage> = Vec::new();
    for (gain, bg) in [(1.0_f32, 0.1_f32), (1.0, 0.35), (1.0, 0.6), (1.0, 0.15)] {
        let mut img: Rgba32FImage = Rgba32FImage::from_fn(48, 48, |x: u32, y: u32| {
            let sig: f32 = if (16..32).contains(&x) && (16..32).contains(&y) {
                0.4
            } else {
                0.0
            };
            let v: f32 = bg + gain * sig;
            Rgba([v, v, v, 1.0])
        });
        if bg > 0.55 {
            img.put_pixel(24, 24, Rgba([9.0, 9.0, 9.0, 1.0]));
        }
        frames_owned.push(img);
    }
    let refs: Vec<&Rgba32FImage> = frames_owned.iter().collect();
    let mut add_opts: StackOptions = StackOptions::default();
    add_opts
        .set_combine(Combine::Winsorized)
        .set_sky_norm(SkyNormalization::Additive)
        .set_keep(1.0);
    let add_out: Rgba32FImage = Astro::stack(&refs, &add_opts).unwrap().into_image();
    assert!((add_out.get_pixel(4, 4).0[0] - 0.1).abs() < 0.02);
    assert!((add_out.get_pixel(24, 24).0[0] - 0.5).abs() < 0.05);
    let mut lf_opts: StackOptions = StackOptions::default();
    lf_opts.set_combine(Combine::LinearFit).set_keep(1.0);
    let lf_out: Rgba32FImage = Astro::stack(&refs, &lf_opts).unwrap().into_image();
    assert!((lf_out.get_pixel(4, 4).0[0] - 0.1).abs() < 0.02);
    assert!((lf_out.get_pixel(24, 24).0[0] - 0.5).abs() < 0.05);
}

#[test]
fn oklab_luma_wavelets_preserve_saturated_hue_without_negatives() {
    let mut img: Rgba32FImage = Rgba32FImage::from_pixel(32, 32, Rgba([0.35, 0.02, 0.01, 1.0]));
    draw_gaussian(&mut img, 16.0, 16.0, 2.0, [0.5, 0.02, 0.01]);
    let gains: [f32; 6] = [1.5, 0.8, 0.0, 0.0, 0.0, 0.0];
    let out: Rgba32FImage = Astro::luma_wavelets_oklab(&img, gains, [0.0; 6], 0.25).unwrap();
    for p in out.pixels() {
        assert!(p.0[0] >= 0.0 && p.0[1] >= 0.0 && p.0[2] >= 0.0);
        assert!(p.0[0] > p.0[1] && p.0[0] > p.0[2]);
    }
}

#[test]
fn drizzle_2x_reconstructs_supersampled_dithered_stars() {
    let mut frames_owned: Vec<Rgba32FImage> = Vec::new();
    for (dx, dy) in [(0.0_f32, 0.0_f32), (0.5, 0.0), (0.0, 0.5), (0.5, 0.5)] {
        let f: Rgba32FImage = synthetic_stars(0.0, dx, dy);
        frames_owned.push(f);
    }
    let refs: Vec<&Rgba32FImage> = frames_owned.iter().collect();
    let mut opts: DrizzleOptions = DrizzleOptions::default();
    opts.set_scale(2)
        .set_drop_fraction(0.75)
        .set_registration(Registration::Stars);
    let drizzled: Rgba32FImage = Astro::drizzle(&refs, &opts).unwrap();
    assert_eq!(drizzled.dimensions(), (384, 384));
    let peak: f32 = drizzled
        .pixels()
        .map(|p: &Rgba<f32>| p.0[0])
        .fold(0.0_f32, f32::max);
    assert!(peak > 0.8, "expected strong drizzled star peak, got {peak}");
}

#[test]
fn richardson_lucy_deconvolution_sharpens_blurred_point_source() {
    let mut blurred: Rgba32FImage = Rgba32FImage::from_pixel(48, 48, Rgba([0.05, 0.05, 0.05, 1.0]));
    draw_gaussian(&mut blurred, 24.5, 24.5, 2.2, [0.8, 0.6, 0.4]);
    let before_peak: f32 = blurred.get_pixel(24, 24).0[0];
    let mut opts: DeconvolveOptions = DeconvolveOptions::default();
    opts.set_psf_sigma(1.8)
        .set_iterations(12)
        .set_deringing(0.0)
        .set_luma_only(true);
    let sharp: Rgba32FImage = Astro::deconvolve_rl(&blurred, &opts).unwrap();
    let after_peak: f32 = sharp.get_pixel(24, 24).0[0];
    assert!(
        after_peak > before_peak * 1.15,
        "expected RL sharpening: before={before_peak}, after={after_peak}"
    );
    assert!(sharp.get_pixel(24, 24).0[0] > sharp.get_pixel(24, 24).0[2]);
}

#[test]
fn comet_stacking_keeps_both_stationary_stars_and_moving_comet_sharp() {
    let vx: f32 = 4.0;
    let vy: f32 = 2.0;
    let mut frames_owned: Vec<Rgba32FImage> = Vec::new();
    for k in 0..7 {
        let mut frame: Rgba32FImage =
            Rgba32FImage::from_pixel(96, 96, Rgba([0.02, 0.02, 0.02, 1.0]));
        draw_gaussian(&mut frame, 20.5, 20.5, 1.3, [1.2, 1.2, 1.2]);
        draw_gaussian(&mut frame, 74.5, 25.5, 1.3, [1.0, 1.0, 1.0]);
        draw_gaussian(&mut frame, 26.5, 76.5, 1.3, [1.1, 1.1, 1.1]);
        draw_gaussian(&mut frame, 76.5, 72.5, 1.3, [0.9, 0.9, 0.9]);
        let comet_x: f32 = 34.5 + vx * k as f32;
        let comet_y: f32 = 38.5 + vy * k as f32;
        draw_gaussian(&mut frame, comet_x, comet_y, 2.2, [0.2, 0.9, 0.8]);
        frames_owned.push(frame);
    }
    let refs: Vec<&Rgba32FImage> = frames_owned.iter().collect();
    let mut opts: CometOptions = CometOptions::default();
    opts.set_velocity_dx(vx)
        .set_velocity_dy(vy)
        .set_registration(Registration::None)
        .set_combine(Combine::Winsorized)
        .set_kappa(2.0);
    let out: Rgba32FImage = Astro::stack_comet(&refs, &opts).unwrap();
    let star_peak: f32 = out.get_pixel(20, 20).0[0];
    let comet_peak: f32 = out.get_pixel(34, 38).0[1];
    let trail_spot: f32 = out.get_pixel(58, 50).0[1];
    assert!(star_peak > 0.9, "star_peak={star_peak}");
    assert!(comet_peak > 0.6, "comet_peak={comet_peak}");
    assert!(trail_spot < 0.25, "moving comet trail leaked: {trail_spot}");
}

#[test]
fn planetary_derotation_aligns_rotating_equatorial_spot() {
    let period: f32 = 3600.0;
    let times: Vec<f32> = vec![0.0, 120.0, 240.0];
    let radius: f32 = 28.0;
    let frames_owned: Vec<Rgba32FImage> = times
        .iter()
        .map(|&t: &f32| {
            let d_lon: f32 = TAU * t / period;
            let spot_u: f32 = d_lon.sin();
            Rgba32FImage::from_fn(96, 96, |x: u32, y: u32| {
                let dx: f32 = (x as f32 + 0.5 - 48.0) / radius;
                let dy: f32 = (y as f32 + 0.5 - 48.0) / radius;
                let r2: f32 = dx * dx + dy * dy;
                if r2 >= 1.0 {
                    return Rgba([0.0, 0.0, 0.0, 1.0]);
                }
                let base: f32 = 0.55;
                let spot_d2: f32 = (dx - spot_u).powi(2) + dy.powi(2);
                let spot: f32 = if spot_d2 < 0.03 { 0.4 } else { 0.0 };
                Rgba([base + spot, base, base * 0.8, 1.0])
            })
        })
        .collect();
    let refs: Vec<&Rgba32FImage> = frames_owned.iter().collect();
    let mut opts: DerotationOptions = DerotationOptions::default();
    opts.set_timestamps_sec(times)
        .set_rotation_period_sec(period)
        .set_axial_tilt_rad(0.0)
        .set_limb_softness(0.05)
        .set_combine(Combine::Mean);
    let derotated: Rgba32FImage = Astro::derotate_planet(&refs, &opts).unwrap();
    let center_red: f32 = derotated.get_pixel(48, 48).0[0];
    assert!(
        center_red > 0.85,
        "derotation should keep rotating spot sharp at center, got {center_red}"
    );
}

#[test]
fn build_master_flat_normalizes_varying_exposures_to_unit_median() {
    let mut flats: Vec<Rgba32FImage> = Vec::new();
    for scale in [0.4_f32, 0.8, 1.2, 0.6] {
        let img: Rgba32FImage = Rgba32FImage::from_fn(32, 32, |x: u32, y: u32| {
            let r2: f32 = ((x as f32 - 16.0).powi(2) + (y as f32 - 16.0).powi(2)) / 512.0;
            let vig: f32 = (1.0 - 0.3 * r2).max(0.5);
            let v: f32 = scale * vig;
            Rgba([v, v * 1.1, v * 0.9, 1.0])
        });
        flats.push(img);
    }
    let refs: Vec<&Rgba32FImage> = flats.iter().collect();
    let master: Rgba32FImage =
        Astro::build_master(&refs, MasterKind::Flat, Combine::Winsorized).unwrap();
    let center: [f32; 4] = master.get_pixel(16, 16).0;
    let corner: [f32; 4] = master.get_pixel(0, 0).0;
    assert!(center[0] > corner[0] * 1.15);
    assert!((center[0] - center[1]).abs() < 0.03);
    assert!(center[0] > 0.95 && center[0] < 1.25);
}

#[test]
fn measure_stars_reports_accurate_fwhm_hfr_and_eccentricity() {
    let mut img: Rgba32FImage = Rgba32FImage::from_pixel(128, 128, Rgba([0.05, 0.05, 0.05, 1.0]));
    draw_gaussian(&mut img, 32.5, 36.5, 1.6, [1.5, 1.5, 1.5]);
    draw_gaussian(&mut img, 88.5, 42.5, 1.6, [1.2, 1.2, 1.2]);
    draw_gaussian(&mut img, 64.5, 92.5, 1.6, [1.8, 1.8, 1.8]);
    let report: StarFieldReport = Astro::measure_stars(&img, 4.0).unwrap();
    assert_eq!(report.get_count(), 3);
    let expected_fwhm: f32 = 2.3548 * 1.6;
    assert!(
        (report.get_median_fwhm() - expected_fwhm).abs() < 0.45,
        "fwhm={} expected~{expected_fwhm}",
        report.get_median_fwhm()
    );
    assert!(report.get_median_hfr() > 1.2 && report.get_median_hfr() < 2.6);
    assert!(report.get_median_eccentricity() < 0.25);
}

#[test]
fn calibrated_master_flat_subtracts_bias_before_normalization() {
    let bias: Rgba32FImage = Rgba32FImage::from_pixel(32, 32, Rgba([0.2, 0.2, 0.2, 1.0]));
    let mut flats: Vec<Rgba32FImage> = Vec::new();
    for scale in [0.8_f32, 1.0, 1.2] {
        let img: Rgba32FImage = Rgba32FImage::from_fn(32, 32, |x: u32, y: u32| {
            let vig: f32 = if (8..24).contains(&x) && (8..24).contains(&y) {
                1.0
            } else {
                0.5
            };
            let v: f32 = 0.2 + scale * vig;
            Rgba([v, v, v, 1.0])
        });
        flats.push(img);
    }
    let refs: Vec<&Rgba32FImage> = flats.iter().collect();
    let calibrated: Rgba32FImage =
        Astro::build_master_flat_calibrated(&refs, Some(&bias), None, Combine::Winsorized).unwrap();
    let center: f32 = calibrated.get_pixel(16, 16).0[0];
    let corner: f32 = calibrated.get_pixel(2, 2).0[0];
    let ratio: f32 = corner / center;
    assert!(
        (ratio - 0.5).abs() < 0.02,
        "expected 0.50 vignette ratio, got {ratio}"
    );
}

#[test]
fn drizzle_supports_1x_rotation_and_rejects_hot_pixel_outliers() {
    let mut frames_owned: Vec<Rgba32FImage> = Vec::new();
    for k in 0..5 {
        let mut frame: Rgba32FImage = Rgba32FImage::from_pixel(32, 32, Rgba([0.1, 0.1, 0.1, 1.0]));
        if k == 2 {
            frame.put_pixel(16, 16, Rgba([25.0, 25.0, 25.0, 1.0]));
        }
        frames_owned.push(frame);
    }
    let refs: Vec<&Rgba32FImage> = frames_owned.iter().collect();
    let mut opts1: DrizzleOptions = DrizzleOptions::default();
    opts1
        .set_scale(1)
        .set_drop_fraction(0.8)
        .set_registration(Registration::None);
    let out1: Rgba32FImage = Astro::drizzle(&refs, &opts1).unwrap();
    assert_eq!(out1.dimensions(), (32, 32));
    assert!(
        out1.get_pixel(16, 16).0[0] < 0.5,
        "hot pixel leaked into drizzle 1x: {}",
        out1.get_pixel(16, 16).0[0]
    );
    let mut opts2: DrizzleOptions = DrizzleOptions::default();
    opts2
        .set_scale(2)
        .set_drop_fraction(0.8)
        .set_registration(Registration::None);
    let out2: Rgba32FImage = Astro::drizzle(&refs, &opts2).unwrap();
    assert_eq!(out2.dimensions(), (64, 64));
    assert!(
        out2.get_pixel(32, 32).0[0] < 0.5,
        "hot pixel leaked into drizzle 2x: {}",
        out2.get_pixel(32, 32).0[0]
    );
}
