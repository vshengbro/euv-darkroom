use super::*;

#[test]
fn cosmetic_correct_repairs_hot_cold_defect_map_and_bad_lines_while_preserving_stars() {
    let mut img: Rgba32FImage = Rgba32FImage::from_fn(48, 48, |x: u32, y: u32| {
        let base: f32 = 0.20 + 0.001 * (x as f32 + y as f32);
        let noise: f32 = (((x * 29 + y * 53) % 7) as f32 - 3.0) * 0.001;
        Rgba([base + noise, base + noise, base + noise, 1.0])
    });
    for y in 0..48 {
        img.put_pixel(12, y, Rgba([4.5, 4.5, 4.5, 1.0]));
    }
    for x in 0..48 {
        img.put_pixel(x, 18, Rgba([0.0, 0.0, 0.0, 1.0]));
    }
    img.put_pixel(28, 10, Rgba([8.0, 0.24, 0.24, 1.0]));
    img.put_pixel(32, 30, Rgba([0.0, 0.0, 0.0, 1.0]));
    img.put_pixel(38, 38, Rgba([0.75, 0.75, 0.75, 1.0]));
    for y in 20..=30 {
        for x in 20..=30 {
            let d2: f32 = (x as f32 - 25.0).powi(2) + (y as f32 - 25.0).powi(2);
            let k: f32 = (-d2 / (2.0 * 1.6 * 1.6)).exp() * 1.2;
            let p: &mut Rgba<f32> = img.get_pixel_mut(x, y);
            p.0[0] += k;
            p.0[1] += k;
            p.0[2] += k;
        }
    }
    let star_before: f32 = img.get_pixel(25, 25).0[0];
    let mut defect_map: Vec<bool> = vec![false; 48 * 48];
    defect_map[38 * 48 + 38] = true;
    let mut opts: CosmeticOptions = CosmeticOptions::default();
    opts.set_hot_sigma(3.0)
        .set_cold_sigma(3.0)
        .set_defect_map(Some(defect_map))
        .set_bad_columns(vec![12])
        .set_bad_rows(vec![18]);
    let repaired: Rgba32FImage = Astro::cosmetic_correct(&img, &opts).unwrap();
    assert!((repaired.get_pixel(12, 6).0[0] - 0.218).abs() < 0.02);
    assert!((repaired.get_pixel(6, 18).0[0] - 0.224).abs() < 0.02);
    assert!((repaired.get_pixel(12, 18).0[0] - 0.230).abs() < 0.03);
    assert!((repaired.get_pixel(28, 10).0[0] - 0.238).abs() < 0.02);
    assert!((repaired.get_pixel(32, 30).0[0] - 0.262).abs() < 0.02);
    assert!((repaired.get_pixel(38, 38).0[0] - 0.276).abs() < 0.02);
    assert!(
        (repaired.get_pixel(25, 25).0[0] - star_before).abs() < 0.01,
        "optical star was damaged: before={star_before}, after={}",
        repaired.get_pixel(25, 25).0[0]
    );
    let mut bad_map: CosmeticOptions = CosmeticOptions::default();
    bad_map.set_defect_map(Some(vec![false; 10]));
    assert!(Astro::cosmetic_correct(&img, &bad_map).is_err());
}

#[test]
fn calibrate_optimized_solves_dark_scale_subtracts_pedestal_and_applies_flat() {
    let w: u32 = 64;
    let h: u32 = 64;
    let true_dark_scale: f32 = 0.62;
    let read_pedestal: f32 = 0.015;
    let out_pedestal: f32 = 0.01;
    let bias: Rgba32FImage = Rgba32FImage::from_fn(w, h, |x: u32, y: u32| {
        let b: f32 = 0.04 + 0.002 * ((x + y) % 5) as f32;
        Rgba([b, b, b, 1.0])
    });
    let dark_thermal_fn = |x: u32, y: u32| -> f32 {
        let hash: u32 = x.wrapping_mul(2654435761) ^ y.wrapping_mul(2246822519);
        let fpn: f32 = ((hash >> 20) & 0xff) as f32 / 255.0 * 0.06;
        let hot: f32 = if (x * 7 + y * 13).is_multiple_of(41) {
            0.35
        } else {
            0.0
        };
        fpn + hot
    };
    let dark: Rgba32FImage = Rgba32FImage::from_fn(w, h, |x: u32, y: u32| {
        let b: f32 = bias.get_pixel(x, y).0[0];
        let d: f32 = dark_thermal_fn(x, y);
        Rgba([b + d, b + d, b + d, 1.0])
    });
    let flat: Rgba32FImage = Rgba32FImage::from_fn(w, h, |x: u32, y: u32| {
        let dx: f32 = (x as f32 - 32.0) / 32.0;
        let dy: f32 = (y as f32 - 32.0) / 32.0;
        let vig: f32 = 1.0 - 0.35 * (dx * dx + dy * dy);
        Rgba([vig, vig, vig, 1.0])
    });
    let true_optical: f32 = 0.25;
    let light: Rgba32FImage = Rgba32FImage::from_fn(w, h, |x: u32, y: u32| {
        let f: f32 = flat.get_pixel(x, y).0[0];
        let b: f32 = bias.get_pixel(x, y).0[0];
        let d: f32 = dark_thermal_fn(x, y);
        let d2: f32 = (x as f32 - 30.0).powi(2) + (y as f32 - 30.0).powi(2);
        let star: f32 = if d2 < 25.0 {
            1.5 * (-d2 / 3.5).exp()
        } else {
            0.0
        };
        let val: f32 = (true_optical + star) * f + b + read_pedestal + true_dark_scale * d;
        Rgba([val, val, val, 1.0])
    });
    let mut opts: CalibrationOptions = CalibrationOptions::default();
    opts.set_optimize_dark(true)
        .set_read_pedestal(read_pedestal)
        .set_output_pedestal(out_pedestal);
    let calibrated: Rgba32FImage =
        Astro::calibrate_optimized(&light, Some(&dark), Some(&flat), Some(&bias), &opts).unwrap();
    let mut unopt_opts: CalibrationOptions = opts;
    unopt_opts.set_optimize_dark(false).set_dark_scale(1.0);
    let unoptimized: Rgba32FImage =
        Astro::calibrate_optimized(&light, Some(&dark), Some(&flat), Some(&bias), &unopt_opts)
            .unwrap();
    let mut opt_err: f64 = 0.0;
    let mut unopt_err: f64 = 0.0;
    let mut samples: usize = 0;
    for y in 4..60 {
        for x in 4..60 {
            if (x as i32 - 30).abs() <= 6 && (y as i32 - 30).abs() <= 6 {
                continue;
            }
            let flat_med_expected: f64 = f64::from(calibrated.get_pixel(32, 8).0[0]);
            let v_opt: f64 = f64::from(calibrated.get_pixel(x, y).0[0]);
            let v_unopt: f64 = f64::from(unoptimized.get_pixel(x, y).0[0]);
            opt_err += (v_opt - flat_med_expected).abs();
            unopt_err += (v_unopt - flat_med_expected).abs();
            samples += 1;
        }
    }
    let mean_opt: f64 = opt_err / samples as f64;
    let mean_unopt: f64 = unopt_err / samples as f64;
    assert!(
        mean_opt < mean_unopt * 0.15,
        "dark optimization failed: mean_opt={mean_opt}, mean_unopt={mean_unopt}"
    );
    assert!(
        mean_opt < 0.005,
        "residual after optimized calibration too high: {mean_opt}"
    );
    let wrong_dim: Rgba32FImage = Rgba32FImage::new(8, 8);
    assert!(Astro::calibrate_optimized(&light, Some(&wrong_dim), None, None, &opts).is_err());
    let high_k_light: Rgba32FImage = Rgba32FImage::from_fn(w, h, |x: u32, y: u32| {
        let f: f32 = flat.get_pixel(x, y).0[0];
        let b: f32 = bias.get_pixel(x, y).0[0];
        let d: f32 = dark_thermal_fn(x, y);
        let val: f32 = true_optical * f + b + 1.75 * d;
        Rgba([val, val, val, 1.0])
    });
    let mut high_opts: CalibrationOptions = CalibrationOptions::default();
    high_opts.set_optimize_dark(true);
    let high_cal: Rgba32FImage = Astro::calibrate_optimized(
        &high_k_light,
        Some(&dark),
        Some(&flat),
        Some(&bias),
        &high_opts,
    )
    .unwrap();
    let ref_val: f32 = high_cal.get_pixel(32, 32).0[0];
    let mut max_dev: f32 = 0.0;
    for y in 4..60 {
        for x in 4..60 {
            max_dev = max_dev.max((high_cal.get_pixel(x, y).0[0] - ref_val).abs());
        }
    }
    assert!(
        max_dev < 0.015,
        "k=1.75 dark optimization residual {max_dev}"
    );
}
