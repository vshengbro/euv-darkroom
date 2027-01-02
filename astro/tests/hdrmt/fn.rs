use super::*;

#[test]
fn hdr_multiscale_transform_compresses_core_reveals_detail_and_preserves_hue() {
    let w: u32 = 128;
    let h: u32 = 128;
    let img: Rgba32FImage = Rgba32FImage::from_fn(w, h, |x: u32, y: u32| {
        let dx: f32 = x as f32 - 64.0;
        let dy: f32 = y as f32 - 64.0;
        let r2: f32 = dx * dx + dy * dy;
        let r: f32 = r2.sqrt();
        let outer: f32 = (-r2 / (40.0 * 40.0)).exp() * 0.22;
        let core: f32 = (-r2 / (22.0 * 22.0)).exp() * 0.72;
        let spiral: f32 =
            (-r2 / (20.0 * 20.0)).exp() * (r * 0.85 + dy.atan2(dx) * 2.0).sin() * 0.055;
        let luma: f32 = (0.02 + outer + core + spiral).clamp(0.01, 0.98);
        Rgba([luma, luma * 0.72, luma * 0.45, 1.0])
    });
    let mut id_opts: HdrMtOptions = HdrMtOptions::default();
    id_opts.set_amount(0.0);
    let id_out: Rgba32FImage = Astro::hdr_multiscale_transform(&img, &id_opts).unwrap();
    assert_eq!(id_out.as_raw(), img.as_raw());
    let mut opts: HdrMtOptions = HdrMtOptions::default();
    opts.set_layers(5)
        .set_iterations(2)
        .set_amount(1.0)
        .set_gamma(1.0)
        .set_preserve_hue(true)
        .set_lightness_mask(true);
    let out: Rgba32FImage = Astro::hdr_multiscale_transform(&img, &opts).unwrap();
    assert!(
        out.as_raw()
            .iter()
            .all(|v: &f32| v.is_finite() && *v >= 0.0)
    );
    let mut in_vals: Vec<f64> = Vec::new();
    let mut out_vals: Vec<f64> = Vec::new();
    for y in 48..80 {
        for x in 48..80 {
            let p_in: [f32; 4] = img.get_pixel(x, y).0;
            let p_out: [f32; 4] = out.get_pixel(x, y).0;
            assert!(p_out[0] <= 1.0 + 1.0e-5, "core clipped: {:?}", p_out);
            let rg_in: f32 = p_in[0] / p_in[1];
            let bg_in: f32 = p_in[2] / p_in[1];
            let rg_out: f32 = p_out[0] / p_out[1];
            let bg_out: f32 = p_out[2] / p_out[1];
            assert!(
                (rg_out - rg_in).abs() < 1.0e-4 && (bg_out - bg_in).abs() < 1.0e-4,
                "hue ratio drifted: in=({rg_in},{bg_in}) out=({rg_out},{bg_out})"
            );
            in_vals.push(f64::from(p_in[0]));
            out_vals.push(f64::from(p_out[0]));
        }
    }
    let n: f64 = in_vals.len() as f64;
    let mean_in: f64 = in_vals.iter().sum::<f64>() / n;
    let mean_out: f64 = out_vals.iter().sum::<f64>() / n;
    let std_in: f64 = (in_vals
        .iter()
        .map(|v: &f64| (*v - mean_in).powi(2))
        .sum::<f64>()
        / n)
        .sqrt();
    let std_out: f64 = (out_vals
        .iter()
        .map(|v: &f64| (*v - mean_out).powi(2))
        .sum::<f64>()
        / n)
        .sqrt();
    assert!(
        mean_out < mean_in * 0.78,
        "core mean={mean_out} must compress vs input mean={mean_in}"
    );
    let contrast_in: f64 = std_in / mean_in;
    let contrast_out: f64 = std_out / mean_out;
    assert!(
        contrast_out > contrast_in * 1.35,
        "core relative contrast={contrast_out} must increase vs input={contrast_in}"
    );
    let sky_in: f32 = img.get_pixel(6, 6).0[0];
    let sky_out: f32 = out.get_pixel(6, 6).0[0];
    assert!(
        (sky_out - sky_in).abs() < 0.015,
        "lightness mask must protect dark sky: in={sky_in}, out={sky_out}"
    );
    let mut bad_layers: HdrMtOptions = opts;
    bad_layers.set_layers(1);
    assert!(Astro::hdr_multiscale_transform(&img, &bad_layers).is_err());
    let mut bad_iters: HdrMtOptions = opts;
    bad_iters.set_iterations(0);
    assert!(Astro::hdr_multiscale_transform(&img, &bad_iters).is_err());
    let mut bad_amt: HdrMtOptions = opts;
    bad_amt.set_amount(1.5);
    assert!(Astro::hdr_multiscale_transform(&img, &bad_amt).is_err());
    let mut bad_gamma: HdrMtOptions = opts;
    bad_gamma.set_gamma(0.0);
    assert!(Astro::hdr_multiscale_transform(&img, &bad_gamma).is_err());
    assert!(Astro::hdr_multiscale_transform(&Rgba32FImage::new(0, 0), &opts).is_err());
}
