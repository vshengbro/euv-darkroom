use super::*;

fn draw_elliptical_star(
    img: &mut Rgba32FImage,
    center: (f32, f32),
    sigma_maj: f32,
    sigma_min: f32,
    pa: f32,
    rgb: [f32; 3],
) {
    let (w, h): (u32, u32) = img.dimensions();
    let (cx, cy): (f32, f32) = center;
    let (sin_p, cos_p): (f32, f32) = pa.sin_cos();
    let rad: i32 = (sigma_maj * 4.5).ceil() as i32;
    for y in (cy as i32 - rad).max(0)..=(cy as i32 + rad).min(h as i32 - 1) {
        for x in (cx as i32 - rad).max(0)..=(cx as i32 + rad).min(w as i32 - 1) {
            let dx: f32 = x as f32 + 0.5 - cx;
            let dy: f32 = y as f32 + 0.5 - cy;
            let u: f32 = cos_p * dx + sin_p * dy;
            let v: f32 = -sin_p * dx + cos_p * dy;
            let k: f32 = (-(u * u) / (2.0 * sigma_maj * sigma_maj)
                - (v * v) / (2.0 * sigma_min * sigma_min))
                .exp();
            let p: &mut Rgba<f32> = img.get_pixel_mut(x as u32, y as u32);
            p.0[0] += rgb[0] * k;
            p.0[1] += rgb[1] * k;
            p.0[2] += rgb[2] * k;
        }
    }
}

#[test]
fn reduce_stars_morph_shrinks_star_fwhm_and_preserves_nebula() {
    let nebula: Rgba32FImage = Rgba32FImage::from_fn(128, 128, |x: u32, y: u32| {
        let dx: f32 = x as f32 - 36.0;
        let dy: f32 = y as f32 - 64.0;
        let neb: f32 = 0.25 * (-(dx * dx + dy * dy) / (2.0 * 18.0 * 18.0)).exp();
        Rgba([0.03 + neb * 1.1, 0.03 + neb * 0.4, 0.03 + neb * 0.7, 1.0])
    });
    let mut img: Rgba32FImage = nebula.clone();
    for center in [(88.5_f32, 36.5_f32), (92.5, 88.5), (64.5, 64.5)] {
        draw_elliptical_star(&mut img, center, 2.4, 2.4, 0.0, [1.4, 1.2, 0.9]);
    }
    let before: StarFieldReport = Astro::measure_stars(&img, 4.0).unwrap();
    let mut opts: StarReduceOptions = StarReduceOptions::default();
    opts.set_amount(0.8);
    opts.set_radius(2);
    opts.set_sigma(4.0);
    opts.set_preserve_nebula(true);
    let reduced: Rgba32FImage = Astro::reduce_stars_morph(&img, &opts).unwrap();
    let after: StarFieldReport = Astro::measure_stars(&reduced, 4.0).unwrap();
    assert!(before.get_count() >= 3 && after.get_count() >= 3);
    assert!(
        after.get_median_fwhm() < before.get_median_fwhm() * 0.85,
        "FWHM not reduced: before={}, after={}",
        before.get_median_fwhm(),
        after.get_median_fwhm()
    );
    assert!(
        after.get_median_hfr() < before.get_median_hfr() * 0.88,
        "HFR not reduced: before={}, after={}",
        before.get_median_hfr(),
        after.get_median_hfr()
    );
    let neb_before: [f32; 4] = img.get_pixel(32, 64).0;
    let neb_after: [f32; 4] = reduced.get_pixel(32, 64).0;
    for ch in 0..4 {
        assert_eq!(
            neb_before[ch].to_bits(),
            neb_after[ch].to_bits(),
            "nebula outside star footprints was modified on channel {ch}"
        );
    }
    let mut zero_opts: StarReduceOptions = opts;
    zero_opts.set_amount(0.0);
    let identity: Rgba32FImage = Astro::reduce_stars_morph(&img, &zero_opts).unwrap();
    assert_eq!(identity, img);
    assert!(Astro::reduce_stars_morph(&Rgba32FImage::new(0, 0), &opts).is_err());
    let mut bad_rad: StarReduceOptions = opts;
    bad_rad.set_radius(0);
    assert!(Astro::reduce_stars_morph(&img, &bad_rad).is_err());
}

#[test]
fn repair_star_cores_restores_halo_chroma_and_circularizes_elongated_stars() {
    let mut img: Rgba32FImage = Rgba32FImage::from_pixel(128, 128, Rgba([0.02, 0.02, 0.02, 1.0]));
    draw_elliptical_star(&mut img, (40.5, 64.5), 3.2, 3.2, 0.0, [2.4, 1.6, 0.7]);
    for py in 38..=43 {
        for px in 62..=67 {
            let p: &mut Rgba<f32> = img.get_pixel_mut(py, px);
            if p.0[0] >= 0.95 {
                p.0[0] = 1.0;
                p.0[1] = 0.65;
                p.0[2] = 1.0;
            }
        }
    }
    draw_elliptical_star(&mut img, (90.5, 64.5), 3.4, 1.8, 0.35, [0.85, 0.80, 0.75]);
    let before_report: StarFieldReport = Astro::measure_stars(&img, 4.0).unwrap();
    let before_ecc: f32 = before_report
        .get_stars()
        .iter()
        .find(|s: &&StarMetric| (s.get_x() - 90.5).abs() < 3.0)
        .unwrap()
        .get_eccentricity();
    let mut opts: StarRepairOptions = StarRepairOptions::default();
    opts.set_clip_threshold(0.95);
    opts.set_chroma_strength(1.0);
    opts.set_roundness_strength(0.9);
    opts.set_max_eccentricity(0.3);
    let repaired: Rgba32FImage = Astro::repair_star_cores(&img, &opts).unwrap();
    let core: [f32; 4] = repaired.get_pixel(40, 64).0;
    assert!(
        core[0] > core[1] && core[1] > core[2],
        "magenta clipped core did not recover golden halo hue (R>G>B): got {core:?}"
    );
    let after_report: StarFieldReport = Astro::measure_stars(&repaired, 4.0).unwrap();
    let after_ecc: f32 = after_report
        .get_stars()
        .iter()
        .find(|s: &&StarMetric| (s.get_x() - 90.5).abs() < 3.0)
        .unwrap()
        .get_eccentricity();
    assert!(
        after_ecc < before_ecc * 0.65,
        "elongated star eccentricity not reduced: before={before_ecc}, after={after_ecc}"
    );
    assert!(Astro::repair_star_cores(&Rgba32FImage::new(0, 0), &opts).is_err());
    let mut bad_clip: StarRepairOptions = opts;
    bad_clip.set_clip_threshold(0.1);
    assert!(Astro::repair_star_cores(&img, &bad_clip).is_err());
}
