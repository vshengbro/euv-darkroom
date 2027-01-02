use super::*;

fn add_star(img: &mut Rgba32FImage, cx: f32, cy: f32, sigma: f32, rgb: [f32; 3]) {
    let (w, h): (u32, u32) = img.dimensions();
    let rad: i32 = (sigma * 4.5).ceil() as i32;
    let denom: f32 = 2.0 * sigma * sigma;
    for y in (cy as i32 - rad).max(0)..=(cy as i32 + rad).min(h as i32 - 1) {
        for x in (cx as i32 - rad).max(0)..=(cx as i32 + rad).min(w as i32 - 1) {
            let d2: f32 = (x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2);
            let k: f32 = (-d2 / denom).exp();
            let p: &mut Rgba<f32> = img.get_pixel_mut(x as u32, y as u32);
            p.0[0] += rgb[0] * k;
            p.0[1] += rgb[1] * k;
            p.0[2] += rgb[2] * k;
        }
    }
}

#[test]
fn dbe_subtraction_recovers_synthetic_gradient_below_1e_3_despite_stars_and_nebula() {
    let w: u32 = 192;
    let h: u32 = 192;
    let true_grad = |x: u32, y: u32| -> [f32; 3] {
        let u: f32 = (x as f32 / (w - 1) as f32) * 2.0 - 1.0;
        let v: f32 = (y as f32 / (h - 1) as f32) * 2.0 - 1.0;
        let r: f32 = 0.08 + 0.045 * u - 0.03 * v + 0.018 * u * u + 0.012 * u * v - 0.015 * v * v;
        let g: f32 = 0.06 + 0.032 * u + 0.025 * v - 0.012 * u * u + 0.01 * v * v;
        let b: f32 = 0.05 - 0.02 * u + 0.035 * v + 0.015 * (u * u + v * v);
        [r, g, b]
    };
    let mut img: Rgba32FImage = Rgba32FImage::from_fn(w, h, |x: u32, y: u32| {
        let g: [f32; 3] = true_grad(x, y);
        let dx: f32 = x as f32 - 96.0;
        let dy: f32 = y as f32 - 96.0;
        let neb: f32 = 0.22 * (-(dx * dx + dy * dy) / (2.0 * 14.0 * 14.0)).exp();
        Rgba([g[0] + neb, g[1] + neb * 0.4, g[2] + neb * 0.7, 1.0])
    });
    for (sx, sy) in [
        (30.5_f32, 34.5_f32),
        (160.5_f32, 42.5_f32),
        (48.5_f32, 150.5_f32),
        (148.5_f32, 158.5_f32),
        (96.5_f32, 32.5_f32),
    ] {
        add_star(&mut img, sx, sy, 1.8, [1.5, 1.3, 1.1]);
    }
    let mut opts: DbeOptions = DbeOptions::default();
    opts.set_mode(DbeMode::Subtraction);
    opts.set_grid_cols(8);
    opts.set_grid_rows(8);
    opts.set_sample_radius(8);
    opts.set_tolerance(2.0);
    opts.set_smoothing(0.2);
    opts.set_normalize(true);
    let (corrected, model): (Rgba32FImage, Rgba32FImage) =
        Astro::extract_background_dbe(&img, &opts).unwrap();
    assert_eq!(corrected.dimensions(), (w, h));
    assert_eq!(model.dimensions(), (w, h));
    let mut sum_err: f64 = 0.0;
    let mut samples: usize = 0;
    for y in (12..h - 12).step_by(4) {
        for x in (12..w - 12).step_by(4) {
            let d_neb: f32 = ((x as f32 - 96.0).powi(2) + (y as f32 - 96.0).powi(2)).sqrt();
            if d_neb < 42.0 {
                continue;
            }
            let truth: [f32; 3] = true_grad(x, y);
            let est: [f32; 4] = model.get_pixel(x, y).0;
            for ch in 0..3 {
                sum_err += f64::from((est[ch] - truth[ch]).abs());
            }
            samples += 3;
        }
    }
    let mean_err: f64 = sum_err / samples as f64;
    assert!(
        mean_err < 1.0e-3,
        "DBE sky model error too large: mean_err={mean_err}"
    );
    let mut c_vals: Vec<f32> = Vec::new();
    for (x, y) in [(18_u32, 18_u32), (174, 18), (18, 174), (174, 174)] {
        c_vals.push(corrected.get_pixel(x, y).0[0]);
    }
    let min_c: f32 = c_vals.iter().copied().fold(f32::INFINITY, f32::min);
    let max_c: f32 = c_vals.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    assert!(
        max_c - min_c < 2.0e-3,
        "DBE subtraction left corner spread {}: {:?}",
        max_c - min_c,
        c_vals
    );
    assert!(corrected.get_pixel(96, 96).0[0] > 0.25);
}

#[test]
fn dbe_division_flattens_vignetting_and_supports_user_samples_and_validation() {
    let w: u32 = 160;
    let h: u32 = 160;
    let vig_img: Rgba32FImage = Rgba32FImage::from_fn(w, h, |x: u32, y: u32| {
        let u: f32 = (x as f32 / (w - 1) as f32) * 2.0 - 1.0;
        let v: f32 = (y as f32 / (h - 1) as f32) * 2.0 - 1.0;
        let vig: f32 = 1.0 - 0.28 * (u * u + v * v);
        Rgba([0.20 * vig, 0.16 * vig, 0.12 * vig, 1.0])
    });
    let mut opts: DbeOptions = DbeOptions::default();
    opts.set_mode(DbeMode::Division);
    opts.set_grid_cols(7);
    opts.set_grid_rows(7);
    opts.set_sample_radius(6);
    opts.set_normalize(true);
    let (flat_out, _model): (Rgba32FImage, Rgba32FImage) =
        Astro::extract_background_dbe(&vig_img, &opts).unwrap();
    let center: f32 = flat_out.get_pixel(80, 80).0[0];
    let corner: f32 = flat_out.get_pixel(12, 12).0[0];
    assert!(
        (center - corner).abs() < 2.0e-3,
        "DBE division did not flatten vignetting: center={center}, corner={corner}"
    );
    let mut user_pts: Vec<DbeSamplePoint> = Vec::new();
    for &gy in &[16.0_f32, 80.0_f32, 144.0_f32] {
        for &gx in &[16.0_f32, 80.0_f32, 144.0_f32] {
            let mut pt: DbeSamplePoint = DbeSamplePoint::default();
            pt.set_x(gx);
            pt.set_y(gy);
            pt.set_weight(1.0);
            user_pts.push(pt);
        }
    }
    let mut user_opts: DbeOptions = DbeOptions::default();
    user_opts.set_mode(DbeMode::Division);
    user_opts.set_samples(user_pts);
    let (user_out, _): (Rgba32FImage, Rgba32FImage) =
        Astro::extract_background_dbe(&vig_img, &user_opts).unwrap();
    assert!((user_out.get_pixel(80, 80).0[0] - user_out.get_pixel(16, 16).0[0]).abs() < 3.0e-3);
    assert!(Astro::extract_background_dbe(&Rgba32FImage::new(0, 0), &opts).is_err());
    let mut bad_grid: DbeOptions = DbeOptions::default();
    bad_grid.set_grid_cols(1);
    assert!(Astro::extract_background_dbe(&vig_img, &bad_grid).is_err());
    let mut bad_smooth: DbeOptions = DbeOptions::default();
    bad_smooth.set_smoothing(f32::NAN);
    assert!(Astro::extract_background_dbe(&vig_img, &bad_smooth).is_err());
}
