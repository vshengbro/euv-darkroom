use super::*;

fn add_star_rgb(img: &mut Rgba32FImage, cx: f32, cy: f32, sigma: f32, rgb: [f32; 3]) {
    let (w, h): (u32, u32) = img.dimensions();
    let rad: i32 = (sigma * 4.0).ceil() as i32;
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
fn neutralize_background_removes_sky_cast_while_ignoring_bright_objects() {
    let mut img: Rgba32FImage = Rgba32FImage::from_fn(64, 64, |x: u32, y: u32| {
        let jitter: f32 = (((x * 19 + y * 31) % 7) as f32 - 3.0) * 0.0005;
        Rgba([0.04 + jitter, 0.11 + jitter, 0.06 + jitter, 1.0])
    });
    add_star_rgb(&mut img, 32.5, 32.5, 3.5, [0.9, 0.2, 0.1]);
    let out: Rgba32FImage = Astro::neutralize_background(&img, 0.2).unwrap();
    let bg: [f32; 4] = out.get_pixel(8, 8).0;
    let target: f32 = (0.04 + 0.11 + 0.06) / 3.0;
    assert!((bg[0] - target).abs() < 0.004, "r={}", bg[0]);
    assert!((bg[1] - target).abs() < 0.004, "g={}", bg[1]);
    assert!((bg[2] - target).abs() < 0.004, "b={}", bg[2]);
    assert!(Astro::neutralize_background(&img, 0.001).is_err());
    assert!(Astro::neutralize_background(&img, 0.0).is_err());
    assert!(Astro::neutralize_background(&img, f32::NAN).is_err());
}

#[test]
fn photometric_color_calibrate_recovers_white_balance_rejecting_saturated_and_outlier_stars() {
    let mut img: Rgba32FImage = Rgba32FImage::from_fn(192, 192, |x: u32, y: u32| {
        let n: f32 = (((x * 41 + y * 73) % 13) as f32 - 6.0) * 0.0002;
        Rgba([0.02 + n, 0.07 + n, 0.035 + n, 1.0])
    });
    let normal_stars: [(f32, f32, f32); 10] = [
        (24.5, 28.5, 0.45),
        (68.5, 26.5, 0.52),
        (118.5, 30.5, 0.48),
        (164.5, 34.5, 0.55),
        (30.5, 86.5, 0.40),
        (84.5, 92.5, 0.50),
        (146.5, 88.5, 0.46),
        (36.5, 148.5, 0.53),
        (98.5, 152.5, 0.42),
        (158.5, 146.5, 0.49),
    ];
    for (cx, cy, amp) in normal_stars {
        add_star_rgb(&mut img, cx, cy, 1.6, [amp * 0.62, amp * 1.0, amp * 1.48]);
    }
    add_star_rgb(&mut img, 54.5, 122.5, 1.8, [1.8, 1.8, 1.8]);
    add_star_rgb(&mut img, 128.5, 124.5, 1.8, [2.2, 2.2, 2.2]);
    add_star_rgb(&mut img, 114.5, 62.5, 1.6, [0.55, 0.08, 0.04]);
    let mut opts: PccOptions = PccOptions::default();
    opts.set_white_reference_kelvin(6504.0)
        .set_saturation_limit(0.9)
        .set_outlier_sigma(2.0)
        .set_neutralize_background(true);
    let calibrated: Rgba32FImage = Astro::photometric_color_calibrate(&img, &opts).unwrap();
    let sky: [f32; 4] = calibrated.get_pixel(10, 10).0;
    assert!(
        (sky[0] - sky[1]).abs() < 0.005,
        "sky not neutralized: {sky:?}"
    );
    assert!(
        (sky[2] - sky[1]).abs() < 0.005,
        "sky not neutralized: {sky:?}"
    );
    let star_px: [f32; 4] = calibrated.get_pixel(84, 92).0;
    let sr: f32 = star_px[0] - sky[0];
    let sg: f32 = star_px[1] - sky[1];
    let sb: f32 = star_px[2] - sky[2];
    assert!(
        (sr / sg - 1.0).abs() < 0.08,
        "R/G after D65 PCC={}",
        sr / sg
    );
    assert!(
        (sb / sg - 1.0).abs() < 0.08,
        "B/G after D65 PCC={}",
        sb / sg
    );
    let mut warm_opts: PccOptions = opts;
    warm_opts.set_white_reference_kelvin(3800.0);
    let warm: Rgba32FImage = Astro::photometric_color_calibrate(&img, &warm_opts).unwrap();
    let w_sky: [f32; 4] = warm.get_pixel(10, 10).0;
    let w_star: [f32; 4] = warm.get_pixel(84, 92).0;
    assert!(
        (w_star[0] - w_sky[0]) > (w_star[2] - w_sky[2]) * 1.4,
        "3800K white reference should produce warmer R > B"
    );
    let blank: Rgba32FImage = Rgba32FImage::from_pixel(32, 32, Rgba([0.05, 0.05, 0.05, 1.0]));
    assert!(Astro::photometric_color_calibrate(&blank, &opts).is_err());
}
