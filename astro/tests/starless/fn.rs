use super::*;

fn draw_star(image: &mut Rgba32FImage, cx: f32, cy: f32, sigma: f32, rgb: [f32; 3]) {
    let (w, h): (u32, u32) = image.dimensions();
    let rad: i32 = (sigma * 4.5).ceil() as i32;
    let denom: f32 = 2.0 * sigma * sigma;
    for y in (cy as i32 - rad).max(0)..=(cy as i32 + rad).min(h as i32 - 1) {
        for x in (cx as i32 - rad).max(0)..=(cx as i32 + rad).min(w as i32 - 1) {
            let d2: f32 = (x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2);
            let k: f32 = (-d2 / denom).exp();
            let p: &mut Rgba<f32> = image.get_pixel_mut(x as u32, y as u32);
            p.0[0] += rgb[0] * k;
            p.0[1] += rgb[1] * k;
            p.0[2] += rgb[2] * k;
        }
    }
}

fn nebula_with_stars() -> (Rgba32FImage, Rgba32FImage) {
    let nebula: Rgba32FImage = Rgba32FImage::from_fn(128, 128, |x: u32, y: u32| {
        let dx: f32 = x as f32 - 64.0;
        let dy: f32 = y as f32 - 64.0;
        let neb: f32 = 0.25 * (-(dx * dx + dy * dy) / (2.0 * 24.0 * 24.0)).exp();
        let bg: f32 = 0.03 + 0.01 * (x as f32 / 128.0);
        Rgba([bg + neb * 1.1, bg + neb * 0.45, bg + neb * 0.85, 1.0])
    });
    let mut combined: Rgba32FImage = nebula.clone();
    draw_star(&mut combined, 28.5, 32.5, 1.4, [1.4, 1.2, 0.9]);
    draw_star(&mut combined, 66.5, 62.5, 1.6, [2.2, 2.0, 2.5]);
    draw_star(&mut combined, 98.5, 44.5, 1.3, [0.9, 1.1, 1.5]);
    draw_star(&mut combined, 44.5, 96.5, 1.5, [1.6, 0.9, 0.6]);
    draw_star(&mut combined, 92.5, 94.5, 1.4, [1.1, 1.1, 1.1]);
    (nebula, combined)
}

#[test]
fn extract_starless_separates_stars_preserves_nebula_and_conserves_flux() {
    let (nebula, combined): (Rgba32FImage, Rgba32FImage) = nebula_with_stars();
    let opts: StarlessOptions = StarlessOptions::default();
    let (starless, stars_only): (Rgba32FImage, Rgba32FImage) =
        Astro::extract_starless(&combined, &opts).unwrap();
    assert_eq!(starless.dimensions(), combined.dimensions());
    assert_eq!(stars_only.dimensions(), combined.dimensions());
    let star_peak_before: f32 = combined.get_pixel(66, 62).0[0];
    let star_peak_after: f32 = starless.get_pixel(66, 62).0[0];
    let neb_truth: f32 = nebula.get_pixel(66, 62).0[0];
    assert!(
        star_peak_after < star_peak_before * 0.35,
        "star not removed: before={star_peak_before}, after={star_peak_after}"
    );
    assert!(
        (star_peak_after - neb_truth).abs() < 0.12,
        "inpainted nebula drifted: after={star_peak_after}, truth={neb_truth}"
    );
    assert!(
        stars_only.get_pixel(66, 62).0[0] > 1.2,
        "stars_only lost star flux: {}",
        stars_only.get_pixel(66, 62).0[0]
    );
    assert!(
        (starless.get_pixel(52, 64).0[0] - nebula.get_pixel(52, 64).0[0]).abs() < 0.02,
        "nebula away from stars altered"
    );
    assert!(
        stars_only.get_pixel(10, 10).0[0] < 0.01,
        "background leaked into stars_only"
    );
    let recomposed: Rgba32FImage =
        Astro::recompose_stars(&starless, &stars_only, StarRecomposeMode::LinearAdd, 1.0).unwrap();
    for (orig, rec) in combined.pixels().zip(recomposed.pixels()) {
        for ch in 0..3 {
            assert!(
                (orig.0[ch] - rec.0[ch]).abs() < 1.0e-4,
                "flux not conserved: orig={}, rec={}",
                orig.0[ch],
                rec.0[ch]
            );
        }
        assert_eq!(orig.0[3].to_bits(), rec.0[3].to_bits());
    }
}

#[test]
fn recompose_stars_modes_are_hdr_safe_and_match_analytic_formulas() {
    let mut starless: Rgba32FImage = Rgba32FImage::from_pixel(4, 2, Rgba([0.5, 0.25, 2.0, 0.8]));
    let mut stars: Rgba32FImage = Rgba32FImage::from_pixel(4, 2, Rgba([0.5, 0.4, 3.0, 1.0]));
    starless.put_pixel(3, 1, Rgba([99.0, 99.0, 99.0, 0.0]));
    stars.put_pixel(3, 1, Rgba([5.0, 5.0, 5.0, 1.0]));
    let add: Rgba32FImage =
        Astro::recompose_stars(&starless, &stars, StarRecomposeMode::LinearAdd, 1.0).unwrap();
    assert!((add.get_pixel(0, 0).0[0] - 1.0).abs() < 1.0e-5);
    assert!((add.get_pixel(0, 0).0[1] - 0.65).abs() < 1.0e-5);
    assert!((add.get_pixel(0, 0).0[2] - 5.0).abs() < 1.0e-5);
    let screen: Rgba32FImage =
        Astro::recompose_stars(&starless, &stars, StarRecomposeMode::Screen, 1.0).unwrap();
    assert!((screen.get_pixel(0, 0).0[0] - 0.75).abs() < 1.0e-5);
    assert!((screen.get_pixel(0, 0).0[1] - 0.55).abs() < 1.0e-5);
    assert!((screen.get_pixel(0, 0).0[2] - 4.0).abs() < 1.0e-5);
    let unscreen: Rgba32FImage =
        Astro::recompose_stars(&starless, &stars, StarRecomposeMode::Unscreen, 1.0).unwrap();
    assert!(unscreen.get_pixel(0, 0).0[0] > screen.get_pixel(0, 0).0[0]);
    assert!(unscreen.get_pixel(0, 0).0[0] < add.get_pixel(0, 0).0[0]);
    assert!(unscreen.get_pixel(0, 0).0[2] > 2.0 && unscreen.get_pixel(0, 0).0[2].is_finite());
    let zero_strength: Rgba32FImage =
        Astro::recompose_stars(&starless, &stars, StarRecomposeMode::Screen, 0.0).unwrap();
    assert_eq!(zero_strength.get_pixel(0, 0).0, starless.get_pixel(0, 0).0);
    assert_eq!(screen.get_pixel(3, 1).0, starless.get_pixel(3, 1).0);
    let mismatch: Rgba32FImage = Rgba32FImage::new(2, 2);
    assert!(Astro::recompose_stars(&starless, &mismatch, StarRecomposeMode::Screen, 1.0).is_err());
    assert!(Astro::recompose_stars(&starless, &stars, StarRecomposeMode::Screen, -0.1).is_err());
    assert!(
        Astro::recompose_stars(&starless, &stars, StarRecomposeMode::Screen, f32::NAN).is_err()
    );
}

#[test]
fn extract_starless_rejects_invalid_inputs() {
    let empty: Rgba32FImage = Rgba32FImage::new(0, 0);
    assert!(Astro::extract_starless(&empty, &StarlessOptions::default()).is_err());
    let img: Rgba32FImage = Rgba32FImage::from_pixel(16, 16, Rgba([0.1, 0.1, 0.1, 1.0]));
    let mut bad: StarlessOptions = StarlessOptions::default();
    bad.set_sigma(0.5);
    assert!(Astro::extract_starless(&img, &bad).is_err());
    let mut bad_scales: StarlessOptions = StarlessOptions::default();
    bad_scales.set_scales(1);
    assert!(Astro::extract_starless(&img, &bad_scales).is_err());
    let flat_sky: Rgba32FImage = Rgba32FImage::from_pixel(24, 24, Rgba([0.08, 0.09, 0.10, 1.0]));
    let (sl_flat, st_flat): (Rgba32FImage, Rgba32FImage) =
        Astro::extract_starless(&flat_sky, &StarlessOptions::default()).unwrap();
    assert_eq!(sl_flat, flat_sky);
    assert!(
        st_flat
            .pixels()
            .all(|p: &Rgba<f32>| p.0[0] == 0.0 && p.0[1] == 0.0 && p.0[2] == 0.0)
    );
}
