use super::*;

fn build_tan_sip_wcs(
    crval: (f64, f64),
    crpix: (f64, f64),
    scale_rot: (f64, f64),
    a_coeffs: Vec<(u32, u32, f64)>,
    b_coeffs: Vec<(u32, u32, f64)>,
) -> WcsSolution {
    let scale: f64 = scale_rot.0 / 3600.0;
    let (sin_r, cos_r): (f64, f64) = scale_rot.1.to_radians().sin_cos();
    let mut wcs: WcsSolution = WcsSolution::default();
    wcs.set_crval1(crval.0)
        .set_crval2(crval.1)
        .set_crpix1(crpix.0)
        .set_crpix2(crpix.1)
        .set_cd1_1(-scale * cos_r)
        .set_cd1_2(scale * sin_r)
        .set_cd2_1(scale * sin_r)
        .set_cd2_2(scale * cos_r);
    if !a_coeffs.is_empty() {
        wcs.set_a_order(2).set_a_coeffs(a_coeffs);
    }
    if !b_coeffs.is_empty() {
        wcs.set_b_order(2).set_b_coeffs(b_coeffs);
    }
    wcs
}

#[test]
fn reproject_wcs_mosaic_aligns_tan_sip_panels_below_1e_3_px_and_blends_seam() {
    let wcs0: WcsSolution = build_tan_sip_wcs(
        (180.0, 20.0),
        (48.0, 48.0),
        (2.0, 0.0),
        vec![(2, 0, 1.5e-5), (1, 1, -1.0e-5)],
        vec![(0, 2, -1.2e-5), (1, 1, 8.0e-6)],
    );
    let wcs1: WcsSolution = build_tan_sip_wcs(
        (180.0 - 0.025, 20.0 + 0.006),
        (48.0, 48.0),
        (2.0, 10.0),
        vec![(2, 0, -1.0e-5), (0, 2, 1.2e-5)],
        vec![(2, 0, 9.0e-6), (0, 2, -1.4e-5)],
    );
    let out_wcs_ref: WcsSolution = build_tan_sip_wcs(
        (180.0 - 0.0125, 20.0 + 0.003),
        (80.0, 64.0),
        (2.0, 0.0),
        Vec::new(),
        Vec::new(),
    );
    let ramp0: Rgba32FImage = Rgba32FImage::from_fn(96, 96, |x: u32, y: u32| {
        let (ra, dec): (f64, f64) =
            Astro::wcs_pixel_to_sky(&wcs0, f64::from(x), f64::from(y)).unwrap();
        let (ox, oy): (f64, f64) = Astro::wcs_sky_to_pixel(&out_wcs_ref, ra, dec).unwrap();
        Rgba([ox as f32, oy as f32, 0.5, 1.0])
    });
    let ramp1: Rgba32FImage = Rgba32FImage::from_fn(96, 96, |x: u32, y: u32| {
        let (ra, dec): (f64, f64) =
            Astro::wcs_pixel_to_sky(&wcs1, f64::from(x), f64::from(y)).unwrap();
        let (ox, oy): (f64, f64) = Astro::wcs_sky_to_pixel(&out_wcs_ref, ra, dec).unwrap();
        Rgba([ox as f32, oy as f32, 0.5, 1.0])
    });
    let mut ramp_opts: WcsMosaicOptions = WcsMosaicOptions::default();
    ramp_opts
        .set_output_wcs(Some(out_wcs_ref.clone()))
        .set_output_width(160)
        .set_output_height(128)
        .set_feather_px(16.0)
        .set_match_background(false)
        .set_resample(ResampleFilter::Bicubic);
    let (ramp_mosaic, returned_wcs): (Rgba32FImage, WcsSolution) =
        Astro::reproject_wcs_mosaic(&[(&ramp0, &wcs0), (&ramp1, &wcs1)], &ramp_opts).unwrap();
    assert_eq!(returned_wcs, out_wcs_ref);
    assert_eq!(ramp_mosaic.dimensions(), (160, 128));
    let mut max_pos_err: f64 = 0.0;
    let mut checked: usize = 0;
    for y in 24..104 {
        for x in 24..136 {
            let p: [f32; 4] = ramp_mosaic.get_pixel(x, y).0;
            if p[3] > 0.99 {
                let err: f64 =
                    (f64::from(p[0]) - f64::from(x)).hypot(f64::from(p[1]) - f64::from(y));
                if err > max_pos_err {
                    max_pos_err = err;
                }
                checked += 1;
            }
        }
    }
    assert!(
        checked > 2000,
        "expected large covered mosaic interior, got {checked}"
    );
    assert!(
        max_pos_err < 1.0e-3,
        "WCS TAN+SIP reprojection registration error={max_pos_err} px exceeds 1e-3 px"
    );
    let stars_sky: [(f64, f64); 4] = [
        Astro::wcs_pixel_to_sky(&wcs0, 32.0, 48.0).unwrap(),
        Astro::wcs_pixel_to_sky(&wcs0, 68.0, 48.0).unwrap(),
        Astro::wcs_pixel_to_sky(&wcs1, 48.0, 48.0).unwrap(),
        Astro::wcs_pixel_to_sky(&wcs1, 70.0, 60.0).unwrap(),
    ];
    let make_star_panel = |wcs: &WcsSolution, bg: f32| -> Rgba32FImage {
        let mut img: Rgba32FImage = Rgba32FImage::from_pixel(96, 96, Rgba([bg, bg, bg, 1.0]));
        for &(ra, dec) in &stars_sky {
            if let Ok((sx, sy)) = Astro::wcs_sky_to_pixel(wcs, ra, dec) {
                for y in 0..96_u32 {
                    for x in 0..96_u32 {
                        let d2: f64 = (f64::from(x) - sx).powi(2) + (f64::from(y) - sy).powi(2);
                        if d2 < 36.0 {
                            let v: f32 = (-d2 / 5.0).exp() as f32;
                            let px: &mut Rgba<f32> = img.get_pixel_mut(x, y);
                            px.0[0] += v;
                            px.0[1] += v;
                            px.0[2] += v;
                        }
                    }
                }
            }
        }
        img
    };
    let sp0: Rgba32FImage = make_star_panel(&wcs0, 0.05);
    let sp1: Rgba32FImage = make_star_panel(&wcs1, 0.08);
    let mut auto_opts: WcsMosaicOptions = WcsMosaicOptions::default();
    auto_opts.set_feather_px(20.0).set_match_background(true);
    let (auto_mosaic, auto_wcs): (Rgba32FImage, WcsSolution) =
        Astro::reproject_wcs_mosaic(&[(&sp0, &wcs0), (&sp1, &wcs1)], &auto_opts).unwrap();
    for &(ra, dec) in &stars_sky {
        let (ox, oy): (f64, f64) = Astro::wcs_sky_to_pixel(&auto_wcs, ra, dec).unwrap();
        let ix: u32 = ox.round() as u32;
        let iy: u32 = oy.round() as u32;
        let peak: f32 = auto_mosaic.get_pixel(ix, iy).0[0];
        assert!(
            peak > 0.75,
            "reprojected star missing at ({ox},{oy}): peak={peak}"
        );
    }
    let (s0x, s0y): (f64, f64) = Astro::wcs_sky_to_pixel(
        &auto_wcs,
        Astro::wcs_pixel_to_sky(&wcs0, 16.0, 16.0).unwrap().0,
        Astro::wcs_pixel_to_sky(&wcs0, 16.0, 16.0).unwrap().1,
    )
    .unwrap();
    let (s1x, s1y): (f64, f64) = Astro::wcs_sky_to_pixel(
        &auto_wcs,
        Astro::wcs_pixel_to_sky(&wcs1, 80.0, 80.0).unwrap().0,
        Astro::wcs_pixel_to_sky(&wcs1, 80.0, 80.0).unwrap().1,
    )
    .unwrap();
    let bg0: f32 = auto_mosaic
        .get_pixel(s0x.round() as u32, s0y.round() as u32)
        .0[0];
    let bg1: f32 = auto_mosaic
        .get_pixel(s1x.round() as u32, s1y.round() as u32)
        .0[0];
    assert!(
        (bg0 - bg1).abs() < 0.006,
        "background matching across WCS seam failed: bg0={bg0}, bg1={bg1}"
    );
    assert!(Astro::reproject_wcs_mosaic(&[], &auto_opts).is_err());
    let mut bad_feather: WcsMosaicOptions = auto_opts;
    bad_feather.set_feather_px(1.0);
    assert!(Astro::reproject_wcs_mosaic(&[(&sp0, &wcs0)], &bad_feather).is_err());
}

#[test]
fn project_catalog_objects_maps_sky_entries_with_bounds_and_angular_scale() {
    let wcs: WcsSolution = build_tan_sip_wcs(
        (10.6847, 41.2687),
        (256.0, 192.0),
        (2.0, 15.0),
        vec![(2, 0, 1.0e-6)],
        vec![(0, 2, -1.0e-6)],
    );
    let (ra_in, dec_in): (f64, f64) = Astro::wcs_pixel_to_sky(&wcs, 400.0, 120.0).unwrap();
    let (ra_out, dec_out): (f64, f64) = Astro::wcs_pixel_to_sky(&wcs, 620.0, -30.0).unwrap();
    let mut e_center: SkyCatalogEntry = SkyCatalogEntry::default();
    e_center
        .set_id(String::from("M31"))
        .set_name(String::from("Andromeda Galaxy"))
        .set_ra_deg(10.6847)
        .set_dec_deg(41.2687)
        .set_radius_arcmin(1.5)
        .set_magnitude(3.4);
    let mut e_in: SkyCatalogEntry = SkyCatalogEntry::default();
    e_in.set_id(String::from("M32"))
        .set_name(String::from("Satellite"))
        .set_ra_deg(ra_in)
        .set_dec_deg(dec_in)
        .set_radius_arcmin(0.5)
        .set_magnitude(8.1);
    let mut e_out: SkyCatalogEntry = SkyCatalogEntry::default();
    e_out
        .set_id(String::from("OUT1"))
        .set_name(String::from("Off Frame"))
        .set_ra_deg(ra_out)
        .set_dec_deg(dec_out)
        .set_radius_arcmin(0.25)
        .set_magnitude(10.5);
    let mut e_anti: SkyCatalogEntry = SkyCatalogEntry::default();
    e_anti
        .set_id(String::from("ANTI"))
        .set_name(String::from("Antipode"))
        .set_ra_deg(190.6847)
        .set_dec_deg(-41.2687)
        .set_radius_arcmin(1.0)
        .set_magnitude(5.0);
    let catalog: [SkyCatalogEntry; 4] = [e_center, e_in, e_out, e_anti];
    let projected: Vec<AnnotatedObject> =
        Astro::project_catalog_objects(&wcs, 512, 384, &catalog).unwrap();
    assert_eq!(projected.len(), 3, "antipode entry must be omitted cleanly");
    assert_eq!(projected[0].get_id(), "M31");
    assert!(projected[0].get_in_bounds());
    assert!((projected[0].get_x() - 256.0).abs() < 1.0e-6);
    assert!((projected[0].get_y() - 192.0).abs() < 1.0e-6);
    assert!((projected[0].get_arcsec_per_px() - 2.0).abs() < 0.02);
    assert!((projected[0].get_radius_px() - 45.0).abs() < 0.5);
    assert_eq!(projected[1].get_id(), "M32");
    assert!(projected[1].get_in_bounds());
    assert!((projected[1].get_x() - 400.0).abs() < 1.0e-6);
    assert!((projected[1].get_y() - 120.0).abs() < 1.0e-6);
    assert_eq!(projected[2].get_id(), "OUT1");
    assert!(!projected[2].get_in_bounds());
    assert!((projected[2].get_x() - 620.0).abs() < 1.0e-5);
    assert!((projected[2].get_y() + 30.0).abs() < 1.0e-5);
    let mut bad_dec: SkyCatalogEntry = SkyCatalogEntry::default();
    bad_dec.set_dec_deg(95.0);
    assert!(Astro::project_catalog_objects(&wcs, 512, 384, &[bad_dec]).is_err());
    let mut bad_rad: SkyCatalogEntry = SkyCatalogEntry::default();
    bad_rad.set_radius_arcmin(-1.0);
    assert!(Astro::project_catalog_objects(&wcs, 512, 384, &[bad_rad]).is_err());
    assert!(Astro::project_catalog_objects(&wcs, 0, 384, &catalog).is_err());
}

#[test]
fn reproject_wcs_mosaic_premultiplies_alpha_and_frames_custom_output_wcs_auto_bounds() {
    let panel: Rgba32FImage = Rgba32FImage::from_fn(64, 64, |x: u32, y: u32| {
        if (14..50).contains(&x) && (14..50).contains(&y) {
            Rgba([0.8, 0.4, 0.2, 1.0])
        } else if x < 32 {
            Rgba([0.0, 1.0, 0.0, 0.0])
        } else {
            Rgba([0.0, 0.0, 0.0, 0.0])
        }
    });
    let wcs_rot: WcsSolution = build_tan_sip_wcs(
        (180.0, 20.0),
        (32.0, 32.0),
        (2.0, 15.0),
        Vec::new(),
        Vec::new(),
    );
    for filter in [
        ResampleFilter::Bilinear,
        ResampleFilter::Bicubic,
        ResampleFilter::Lanczos3,
    ] {
        let mut opts: WcsMosaicOptions = WcsMosaicOptions::default();
        opts.set_match_background(false).set_resample(filter);
        let (mosaic, _out_wcs): (Rgba32FImage, WcsSolution) =
            Astro::reproject_wcs_mosaic(&[(&panel, &wcs_rot)], &opts).unwrap();
        let mut visible: usize = 0;
        let mut max_rgb_err: f32 = 0.0;
        for px in mosaic.pixels() {
            if px.0[3] > 0.01 {
                visible += 1;
                max_rgb_err = max_rgb_err
                    .max((px.0[0] - 0.8).abs())
                    .max((px.0[1] - 0.4).abs())
                    .max((px.0[2] - 0.2).abs());
            }
        }
        assert!(visible > 900, "{filter:?}: visible={visible}");
        assert!(
            max_rgb_err < 1.0e-3,
            "{filter:?}: straight-alpha hidden-RGB/fringe err={max_rgb_err}"
        );
    }
    let wcs0: WcsSolution = build_tan_sip_wcs(
        (180.0, 20.0),
        (32.0, 32.0),
        (2.0, 0.0),
        Vec::new(),
        Vec::new(),
    );
    let wcs1: WcsSolution = build_tan_sip_wcs(
        (180.0 - 0.025, 20.0 + 0.006),
        (32.0, 32.0),
        (2.0, 10.0),
        Vec::new(),
        Vec::new(),
    );
    let custom_out: WcsSolution = build_tan_sip_wcs(
        (180.0 - 0.0125, 20.0 + 0.003),
        (0.0, 0.0),
        (2.0, 0.0),
        Vec::new(),
        Vec::new(),
    );
    let solid0: Rgba32FImage = Rgba32FImage::from_pixel(64, 64, Rgba([0.5, 0.5, 0.5, 1.0]));
    let solid1: Rgba32FImage = Rgba32FImage::from_pixel(64, 64, Rgba([0.5, 0.5, 0.5, 1.0]));
    let mut auto_custom_opts: WcsMosaicOptions = WcsMosaicOptions::default();
    auto_custom_opts
        .set_output_wcs(Some(custom_out))
        .set_output_width(0)
        .set_output_height(0)
        .set_match_background(false);
    let (mosaic, shifted_wcs): (Rgba32FImage, WcsSolution) =
        Astro::reproject_wcs_mosaic(&[(&solid0, &wcs0), (&solid1, &wcs1)], &auto_custom_opts)
            .unwrap();
    let (mw, mh): (u32, u32) = mosaic.dimensions();
    for &(wcs_p, cx, cy) in &[(&wcs0, 32.0, 32.0), (&wcs1, 32.0, 32.0)] {
        let (ra, dec): (f64, f64) = Astro::wcs_pixel_to_sky(wcs_p, cx, cy).unwrap();
        let (ox, oy): (f64, f64) = Astro::wcs_sky_to_pixel(&shifted_wcs, ra, dec).unwrap();
        assert!(
            ox >= 0.0 && ox < f64::from(mw) && oy >= 0.0 && oy < f64::from(mh),
            "panel center ({ox}, {oy}) fell outside {mw}x{mh} auto-framed custom WCS canvas"
        );
    }
    let covered: usize = mosaic
        .pixels()
        .filter(|p: &&Rgba<f32>| p.0[3] > 0.5)
        .count();
    let frac: f64 = covered as f64 / (mw as usize * mh as usize) as f64;
    assert!(
        frac > 0.55,
        "custom output_wcs with 0x0 auto dims clipped canvas: coverage={frac:.3}"
    );
}
