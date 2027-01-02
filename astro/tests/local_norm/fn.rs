use super::*;

#[test]
fn local_normalize_matches_2d_scale_and_gradient_while_rejecting_transients() {
    let w: u32 = 128;
    let h: u32 = 128;
    let reference: Rgba32FImage = Rgba32FImage::from_fn(w, h, |x: u32, y: u32| {
        let neb: f32 =
            0.18 * (-(x as f32 - 64.0).powi(2) / 900.0 - (y as f32 - 64.0).powi(2) / 900.0).exp();
        let ripple: f32 = 0.02 * (x as f32 * 0.25).sin() * (y as f32 * 0.2).cos();
        let v: f32 = 0.12 + neb + ripple;
        Rgba([v, v * 0.9, v * 0.8, 1.0])
    });
    let mut target: Rgba32FImage = Rgba32FImage::from_fn(w, h, |x: u32, y: u32| {
        let r: [f32; 4] = reference.get_pixel(x, y).0;
        let trans: f32 = 0.65 + 0.25 * (x as f32 / w as f32);
        let grad: f32 = 0.08 * (x as f32 / w as f32) + 0.12 * (y as f32 / h as f32);
        Rgba([
            r[0] * trans + grad,
            r[1] * trans + grad * 1.1,
            r[2] * trans + grad * 0.7,
            1.0,
        ])
    });
    for y in 58..66 {
        for x in 10..118 {
            if (y as i32 - 62).abs() <= 1 {
                target.put_pixel(x, y, Rgba([5.0, 5.0, 5.0, 1.0]));
            }
        }
    }
    let mut opts: LocalNormOptions = LocalNormOptions::default();
    opts.set_scale_px(32)
        .set_reject_sigma(2.5)
        .set_match_scale(true);
    let normalized: Rgba32FImage = Astro::local_normalize(&reference, &target, &opts).unwrap();
    let mut before_err: f64 = 0.0;
    let mut after_err: f64 = 0.0;
    let mut count: usize = 0;
    for y in 8..120 {
        if (56..68).contains(&y) {
            continue;
        }
        for x in 8..120 {
            let r: f64 = f64::from(reference.get_pixel(x, y).0[0]);
            let t: f64 = f64::from(target.get_pixel(x, y).0[0]);
            let n: f64 = f64::from(normalized.get_pixel(x, y).0[0]);
            before_err += (t - r).abs();
            after_err += (n - r).abs();
            count += 1;
        }
    }
    let mean_before: f64 = before_err / count as f64;
    let mean_after: f64 = after_err / count as f64;
    assert!(
        mean_after < mean_before * 0.2,
        "local normalization did not match 2D scale+gradient: before={mean_before}, after={mean_after}"
    );
    let mut add_only: LocalNormOptions = opts;
    add_only.set_match_scale(false);
    let flat_ref: Rgba32FImage = Rgba32FImage::from_pixel(64, 64, Rgba([0.1, 0.1, 0.1, 1.0]));
    let grad_tgt: Rgba32FImage = Rgba32FImage::from_fn(64, 64, |x: u32, y: u32| {
        let v: f32 = 0.1 + 0.2 * (x as f32 / 64.0) + 0.1 * (y as f32 / 64.0);
        Rgba([v, v, v, 1.0])
    });
    let flat_norm: Rgba32FImage = Astro::local_normalize(&flat_ref, &grad_tgt, &add_only).unwrap();
    for y in 8..56 {
        for x in 8..56 {
            assert!(
                (flat_norm.get_pixel(x, y).0[0] - 0.1).abs() < 0.02,
                "additive gradient remained at ({x},{y}): {}",
                flat_norm.get_pixel(x, y).0[0]
            );
        }
    }
    let mismatch: Rgba32FImage = Rgba32FImage::new(32, 32);
    assert!(Astro::local_normalize(&reference, &mismatch, &opts).is_err());
}
