use super::*;

#[test]
fn blend_narrowband_supports_sho_hoo_foraxx_and_hargb_continuum_palettes() {
    let w: u32 = 48;
    let h: u32 = 48;
    let ha: Rgba32FImage = Rgba32FImage::from_fn(w, h, |x: u32, y: u32| {
        let mut v: f32 = 0.02;
        if (6..18).contains(&x) && (6..18).contains(&y) {
            v += 0.8;
        }
        let d_star: f32 = (x as f32 + 0.5 - 36.5).powi(2) + (y as f32 + 0.5 - 36.5).powi(2);
        v += 0.9 * (-d_star / 2.2).exp();
        Rgba([v, v, v, 1.0])
    });
    let oiii: Rgba32FImage = Rgba32FImage::from_fn(w, h, |x: u32, y: u32| {
        let mut v: f32 = 0.02;
        if (24..36).contains(&x) && (6..18).contains(&y) {
            v += 0.7;
        }
        Rgba([v, v, v, 1.0])
    });
    let sii: Rgba32FImage = Rgba32FImage::from_fn(w, h, |x: u32, y: u32| {
        let mut v: f32 = 0.02;
        if (6..18).contains(&x) && (24..36).contains(&y) {
            v += 0.6;
        }
        Rgba([v, v, v, 1.0])
    });
    let rgb: Rgba32FImage = Rgba32FImage::from_fn(w, h, |x: u32, y: u32| {
        let d_star: f32 = (x as f32 + 0.5 - 36.5).powi(2) + (y as f32 + 0.5 - 36.5).powi(2);
        let star: f32 = (-d_star / 2.2).exp();
        Rgba([0.02 + 0.9 * star, 0.02 + 0.5 * star, 0.02 + 1.2 * star, 1.0])
    });
    let mut sho_opts: NarrowbandOptions = NarrowbandOptions::default();
    sho_opts
        .set_palette(NarrowbandPalette::ShoHubble)
        .set_ha_weight(1.0)
        .set_oiii_weight(1.0)
        .set_sii_weight(1.0)
        .set_scnr_amount(0.0);
    let sho: Rgba32FImage =
        Astro::blend_narrowband(&ha, Some(&oiii), Some(&sii), None, &sho_opts).unwrap();
    let sho_ha: [f32; 4] = sho.get_pixel(12, 12).0;
    let sho_oiii: [f32; 4] = sho.get_pixel(30, 12).0;
    let sho_sii: [f32; 4] = sho.get_pixel(12, 30).0;
    assert!((sho_ha[1] - 0.82).abs() < 1.0e-4 && (sho_ha[0] - 0.02).abs() < 1.0e-4);
    assert!((sho_oiii[2] - 0.72).abs() < 1.0e-4 && (sho_oiii[1] - 0.02).abs() < 1.0e-4);
    assert!((sho_sii[0] - 0.62).abs() < 1.0e-4 && (sho_sii[2] - 0.02).abs() < 1.0e-4);
    let mut sho_scnr_opts: NarrowbandOptions = sho_opts;
    sho_scnr_opts
        .set_scnr_amount(0.8)
        .set_preserve_star_color(true);
    let sho_scnr: Rgba32FImage =
        Astro::blend_narrowband(&ha, Some(&oiii), Some(&sii), Some(&rgb), &sho_scnr_opts).unwrap();
    assert!(sho_scnr.get_pixel(12, 12).0[1] < sho_ha[1] * 0.5);
    assert!(
        sho_scnr.get_pixel(36, 36).0[2] > 0.7,
        "broadband blue star color not preserved: {:?}",
        sho_scnr.get_pixel(36, 36).0
    );
    let mut hoo_opts: NarrowbandOptions = NarrowbandOptions::default();
    hoo_opts.set_palette(NarrowbandPalette::HooBicolor);
    let hoo: Rgba32FImage =
        Astro::blend_narrowband(&ha, Some(&oiii), None, None, &hoo_opts).unwrap();
    let hoo_ha: [f32; 4] = hoo.get_pixel(12, 12).0;
    let hoo_oiii: [f32; 4] = hoo.get_pixel(30, 12).0;
    assert!((hoo_ha[0] - 0.82).abs() < 1.0e-4 && (hoo_ha[2] - 0.02).abs() < 1.0e-4);
    assert!((hoo_oiii[1] - 0.72).abs() < 1.0e-4 && (hoo_oiii[2] - 0.72).abs() < 1.0e-4);
    let mut foraxx_opts: NarrowbandOptions = NarrowbandOptions::default();
    foraxx_opts.set_palette(NarrowbandPalette::Foraxx);
    let foraxx: Rgba32FImage =
        Astro::blend_narrowband(&ha, Some(&oiii), Some(&sii), None, &foraxx_opts).unwrap();
    let fx_ha: [f32; 4] = foraxx.get_pixel(12, 12).0;
    let fx_oiii: [f32; 4] = foraxx.get_pixel(30, 12).0;
    assert!(
        fx_ha[0] > fx_ha[1] && fx_ha[0] > 0.5,
        "Foraxx pure Ha should map warm red, got {fx_ha:?}"
    );
    assert!(
        fx_oiii[1] > 0.5 && fx_oiii[2] > 0.5 && fx_oiii[0] < 0.1,
        "Foraxx pure OIII should map teal, got {fx_oiii:?}"
    );
    let mut cont_opts: NarrowbandOptions = NarrowbandOptions::default();
    cont_opts
        .set_palette(NarrowbandPalette::HaRgbContinuum)
        .set_ha_weight(1.0)
        .set_continuum_scale(1.0);
    let hargb: Rgba32FImage =
        Astro::blend_narrowband(&ha, None, None, Some(&rgb), &cont_opts).unwrap();
    let neb_px: [f32; 4] = hargb.get_pixel(12, 12).0;
    let star_px: [f32; 4] = hargb.get_pixel(36, 36).0;
    let star_rgb: [f32; 4] = rgb.get_pixel(36, 36).0;
    assert!(
        neb_px[0] > 0.75 && (neb_px[1] - 0.02).abs() < 1.0e-4,
        "Ha emission nebula not injected into Red: {neb_px:?}"
    );
    assert!(
        (star_px[0] - star_rgb[0]).abs() < 0.05 && (star_px[2] - star_rgb[2]).abs() < 1.0e-4,
        "continuum subtraction should keep broadband star untouched: {star_px:?} vs {star_rgb:?}"
    );
    assert!(Astro::blend_narrowband(&ha, Some(&oiii), None, None, &sho_opts).is_err());
    assert!(Astro::blend_narrowband(&ha, None, None, None, &cont_opts).is_err());
    let mut bad_opts: NarrowbandOptions = sho_opts;
    bad_opts.set_ha_weight(-1.0);
    assert!(Astro::blend_narrowband(&ha, Some(&oiii), Some(&sii), None, &bad_opts).is_err());
}
