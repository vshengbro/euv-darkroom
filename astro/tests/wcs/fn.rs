use super::*;

#[test]
fn wcs_tan_matches_gnomonic_oracle_and_handles_poles_and_ra_wrap() {
    let mut wcs: WcsSolution = WcsSolution::default();
    wcs.set_crval1(359.95);
    wcs.set_crval2(41.268_75);
    wcs.set_crpix1(512.5);
    wcs.set_crpix2(384.5);
    let scale: f64 = 1.5 / 3600.0;
    let theta: f64 = 27.0_f64.to_radians();
    let (sin_t, cos_t): (f64, f64) = theta.sin_cos();
    wcs.set_cd1_1(-scale * cos_t);
    wcs.set_cd1_2(scale * sin_t);
    wcs.set_cd2_1(scale * sin_t);
    wcs.set_cd2_2(scale * cos_t);
    let (ra0, dec0): (f64, f64) = Astro::wcs_pixel_to_sky(&wcs, 512.5, 384.5).unwrap();
    assert!((ra0 - 359.95).abs() < 1.0e-11);
    assert!((dec0 - 41.268_75).abs() < 1.0e-11);
    for (px, py) in [
        (512.5_f64, 384.5_f64),
        (0.0, 0.0),
        (1024.0, 768.0),
        (100.25, 700.75),
        (950.5, 42.125),
    ] {
        let (ra, dec): (f64, f64) = Astro::wcs_pixel_to_sky(&wcs, px, py).unwrap();
        assert!((0.0..360.0).contains(&ra));
        assert!((-90.0..=90.0).contains(&dec));
        let (rx, ry): (f64, f64) = Astro::wcs_sky_to_pixel(&wcs, ra, dec).unwrap();
        let err: f64 = (rx - px).hypot(ry - py);
        assert!(err < 1.0e-9, "TAN roundtrip err={err} at ({px}, {py})");
    }
    let mut pole: WcsSolution = WcsSolution::default();
    pole.set_crval1(120.0);
    pole.set_crval2(89.8);
    pole.set_crpix1(256.0);
    pole.set_crpix2(256.0);
    pole.set_cd1_1(-2.0 / 3600.0);
    pole.set_cd2_2(2.0 / 3600.0);
    for (px, py) in [(256.0_f64, 256.0_f64), (10.0, 500.0), (490.0, 20.0)] {
        let (ra, dec): (f64, f64) = Astro::wcs_pixel_to_sky(&pole, px, py).unwrap();
        let (rx, ry): (f64, f64) = Astro::wcs_sky_to_pixel(&pole, ra, dec).unwrap();
        assert!((rx - px).hypot(ry - py) < 1.0e-9);
    }
    let mut exact_np: WcsSolution = pole.clone();
    exact_np.set_crval2(90.0);
    let (ra_np, dec_np): (f64, f64) = Astro::wcs_pixel_to_sky(&exact_np, 300.0, 210.0).unwrap();
    let (rx_np, ry_np): (f64, f64) = Astro::wcs_sky_to_pixel(&exact_np, ra_np, dec_np).unwrap();
    assert!((rx_np - 300.0).hypot(ry_np - 210.0) < 1.0e-9);
}

#[test]
fn wcs_tan_sip_roundtrips_below_1e_6_px_and_rejects_singularities() {
    let mut wcs: WcsSolution = WcsSolution::default();
    wcs.set_crval1(83.822_08);
    wcs.set_crval2(-5.391_11);
    wcs.set_crpix1(1024.0);
    wcs.set_crpix2(1024.0);
    wcs.set_cd1_1(-1.2 / 3600.0);
    wcs.set_cd1_2(0.05 / 3600.0);
    wcs.set_cd2_1(0.05 / 3600.0);
    wcs.set_cd2_2(1.2 / 3600.0);
    wcs.set_a_order(3);
    wcs.set_b_order(3);
    wcs.set_a_coeffs(vec![
        (2, 0, 1.8e-6),
        (1, 1, -9.5e-7),
        (0, 2, 1.1e-6),
        (3, 0, 4.2e-10),
        (1, 2, -3.1e-10),
    ]);
    wcs.set_b_coeffs(vec![
        (2, 0, -8.0e-7),
        (1, 1, 1.4e-6),
        (0, 2, -1.5e-6),
        (2, 1, 2.7e-10),
        (0, 3, -3.8e-10),
    ]);
    for (px, py) in [
        (1024.0_f64, 1024.0_f64),
        (64.0, 64.0),
        (1984.0, 128.0),
        (256.5, 1900.25),
        (1999.75, 1980.5),
    ] {
        let (ra, dec): (f64, f64) = Astro::wcs_pixel_to_sky(&wcs, px, py).unwrap();
        let (rx, ry): (f64, f64) = Astro::wcs_sky_to_pixel(&wcs, ra, dec).unwrap();
        let err: f64 = (rx - px).hypot(ry - py);
        assert!(
            err < 1.0e-6,
            "SIP Newton roundtrip err={err} at ({px}, {py})"
        );
    }
    let mut with_ap: WcsSolution = wcs.clone();
    with_ap.set_ap_order(2);
    with_ap.set_bp_order(2);
    with_ap.set_ap_coeffs(vec![(2, 0, -1.8e-6), (1, 1, 9.5e-7), (0, 2, -1.1e-6)]);
    with_ap.set_bp_coeffs(vec![(2, 0, 8.0e-7), (1, 1, -1.4e-6), (0, 2, 1.5e-6)]);
    let (ra_c, dec_c): (f64, f64) = Astro::wcs_pixel_to_sky(&with_ap, 1850.0, 210.0).unwrap();
    let (rx_c, ry_c): (f64, f64) = Astro::wcs_sky_to_pixel(&with_ap, ra_c, dec_c).unwrap();
    assert!((rx_c - 1850.0).hypot(ry_c - 210.0) < 1.0e-6);
    assert!(Astro::wcs_sky_to_pixel(&wcs, 83.822_08 + 180.0, 5.391_11).is_err());
    assert!(Astro::wcs_sky_to_pixel(&wcs, f64::NAN, 0.0).is_err());
    assert!(Astro::wcs_sky_to_pixel(&wcs, 83.0, 95.0).is_err());
    assert!(Astro::wcs_pixel_to_sky(&wcs, f64::INFINITY, 100.0).is_err());
    let mut singular: WcsSolution = WcsSolution::default();
    singular.set_cd1_1(1.0e-4);
    singular.set_cd1_2(2.0e-4);
    singular.set_cd2_1(2.0e-4);
    singular.set_cd2_2(4.0e-4);
    assert!(Astro::wcs_pixel_to_sky(&singular, 10.0, 10.0).is_err());
    assert!(Astro::wcs_sky_to_pixel(&singular, 0.0, 0.0).is_err());
    let mut bad_sip: WcsSolution = WcsSolution::default();
    bad_sip.set_a_order(2);
    bad_sip.set_a_coeffs(vec![(2, 1, 1.0e-6)]);
    assert!(Astro::wcs_pixel_to_sky(&bad_sip, 10.0, 10.0).is_err());
}
