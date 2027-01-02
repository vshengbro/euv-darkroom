use super::*;

fn draw_moffat_star(
    img: &mut Rgba32FImage,
    center: (f32, f32),
    alpha: f32,
    beta: f32,
    axis_ratio: f32,
    pa: f32,
    amp: [f32; 3],
) {
    let (w, h): (u32, u32) = img.dimensions();
    let (cx, cy): (f32, f32) = center;
    let (sin_p, cos_p): (f32, f32) = pa.sin_cos();
    let rad: i32 = 12;
    let inv_a2: f32 = 1.0 / (alpha * alpha);
    let inv_q2: f32 = 1.0 / (axis_ratio * axis_ratio);
    for y in (cy as i32 - rad).max(0)..=(cy as i32 + rad).min(h as i32 - 1) {
        for x in (cx as i32 - rad).max(0)..=(cx as i32 + rad).min(w as i32 - 1) {
            let dx: f32 = x as f32 + 0.5 - cx;
            let dy: f32 = y as f32 + 0.5 - cy;
            let u: f32 = cos_p * dx + sin_p * dy;
            let v: f32 = -sin_p * dx + cos_p * dy;
            let r2: f32 = u * u + v * v * inv_q2;
            let val: f32 = (1.0 + r2 * inv_a2).powf(-beta);
            let p: &mut Rgba<f32> = img.get_pixel_mut(x as u32, y as u32);
            p.0[0] += amp[0] * val;
            p.0[1] += amp[1] * val;
            p.0[2] += amp[2] * val;
        }
    }
}

#[test]
fn estimate_moffat_psf_recovers_fwhm_beta_and_ellipticity() {
    let mut img: Rgba32FImage = Rgba32FImage::from_fn(192, 192, |x: u32, y: u32| {
        let n: f32 = (((x * 41 + y * 67) % 11) as f32 - 5.0) * 0.0002;
        Rgba([0.02 + n, 0.02 + n, 0.02 + n, 1.0])
    });
    let alpha: f32 = 2.4;
    let beta: f32 = 2.8;
    let expected_fwhm: f32 = 2.0 * alpha * (2.0_f32.powf(1.0 / beta) - 1.0).sqrt();
    let stars: [(f32, f32); 9] = [
        (32.3, 34.7),
        (96.6, 28.4),
        (158.2, 36.1),
        (34.8, 98.2),
        (94.4, 96.5),
        (160.1, 92.8),
        (30.5, 156.3),
        (98.7, 160.2),
        (156.4, 154.9),
    ];
    for center in stars {
        draw_moffat_star(&mut img, center, alpha, beta, 1.0, 0.0, [0.7, 0.7, 0.7]);
    }
    let psf: MoffatPsf = Astro::estimate_moffat_psf(&img, 4.0).unwrap();
    assert!(psf.get_stars_used() >= 6);
    assert!(
        (psf.get_fwhm() - expected_fwhm).abs() < 0.45,
        "fwhm={} expected={expected_fwhm}",
        psf.get_fwhm()
    );
    assert!(
        psf.get_beta() >= 1.5 && psf.get_beta() <= 6.0,
        "beta={}",
        psf.get_beta()
    );
    assert!(
        psf.get_axis_ratio() > 0.85,
        "circular star axis_ratio={}",
        psf.get_axis_ratio()
    );
    let ksum: f32 = psf.get_kernel().iter().copied().sum();
    assert!((ksum - 1.0).abs() < 1.0e-4, "kernel sum={ksum}");
    assert_eq!(
        psf.get_kernel().len(),
        psf.get_kernel_size() * psf.get_kernel_size()
    );
    let mut ell_img: Rgba32FImage =
        Rgba32FImage::from_pixel(160, 160, Rgba([0.02, 0.02, 0.02, 1.0]));
    for center in [(40.5, 40.5), (120.5, 40.5), (40.5, 120.5), (120.5, 120.5)] {
        draw_moffat_star(&mut ell_img, center, 2.8, 3.0, 0.62, 0.4, [0.8, 0.8, 0.8]);
    }
    let ell_psf: MoffatPsf = Astro::estimate_moffat_psf(&ell_img, 4.0).unwrap();
    assert!(
        ell_psf.get_axis_ratio() < 0.82,
        "elongated stars not detected: axis_ratio={}",
        ell_psf.get_axis_ratio()
    );
    let blank: Rgba32FImage = Rgba32FImage::from_pixel(32, 32, Rgba([0.05, 0.05, 0.05, 1.0]));
    assert!(Astro::estimate_moffat_psf(&blank, 4.0).is_err());
    assert!(Astro::estimate_moffat_psf(&img, 0.5).is_err());
}

#[test]
fn deconvolve_rl_regularized_sharpens_stars_suppresses_noise_and_prevents_dark_rings() {
    let mut img: Rgba32FImage = Rgba32FImage::from_fn(96, 96, |x: u32, y: u32| {
        let hash: u32 = x.wrapping_mul(374_761_393) ^ y.wrapping_mul(668_265_263);
        let noise: f32 = ((hash >> 20) & 0xff) as f32 / 255.0 * 0.012 - 0.006;
        let v: f32 = (0.06 + noise).max(0.01);
        Rgba([v, v, v, 1.0])
    });
    draw_moffat_star(&mut img, (48.5, 48.5), 2.5, 3.0, 1.0, 0.0, [1.5, 1.2, 0.9]);
    draw_moffat_star(&mut img, (22.5, 24.5), 2.5, 3.0, 1.0, 0.0, [0.9, 0.9, 0.9]);
    draw_moffat_star(&mut img, (74.5, 72.5), 2.5, 3.0, 1.0, 0.0, [1.0, 0.8, 0.7]);
    let psf: MoffatPsf = Astro::estimate_moffat_psf(&img, 4.0).unwrap();
    let before_peak: f32 = img.get_pixel(48, 48).0[0];
    let mut unreg_opts: DeconvolveRegularizedOptions = DeconvolveRegularizedOptions::default();
    unreg_opts
        .set_psf(Some(psf.clone()))
        .set_iterations(15)
        .set_regularization_weight(0.0)
        .set_deringing_dark(0.0)
        .set_deringing_bright(0.0)
        .set_luma_only(true);
    let unreg: Rgba32FImage = Astro::deconvolve_rl_regularized(&img, &unreg_opts).unwrap();
    let mut tv_opts: DeconvolveRegularizedOptions = unreg_opts.clone();
    tv_opts
        .set_regularization(RlRegularization::TotalVariation)
        .set_regularization_weight(0.06)
        .set_deringing_dark(0.85)
        .set_deringing_bright(0.3);
    let tv_out: Rgba32FImage = Astro::deconvolve_rl_regularized(&img, &tv_opts).unwrap();
    let mut wav_opts: DeconvolveRegularizedOptions = tv_opts.clone();
    wav_opts.set_regularization(RlRegularization::Wavelet);
    let wav_out: Rgba32FImage = Astro::deconvolve_rl_regularized(&img, &wav_opts).unwrap();
    assert!(
        tv_out.get_pixel(48, 48).0[0] > before_peak * 1.12,
        "TV-RL did not sharpen star: before={before_peak}, after={}",
        tv_out.get_pixel(48, 48).0[0]
    );
    assert!(
        wav_out.get_pixel(48, 48).0[0] > before_peak * 1.12,
        "Wavelet-RL did not sharpen star: before={before_peak}, after={}",
        wav_out.get_pixel(48, 48).0[0]
    );
    let bg_std = |im: &Rgba32FImage| -> f32 {
        let mut vals: Vec<f32> = Vec::new();
        for y in 4..20 {
            for x in 50..90 {
                vals.push(im.get_pixel(x, y).0[0]);
            }
        }
        let mean: f32 = vals.iter().sum::<f32>() / vals.len() as f32;
        let var: f32 =
            vals.iter().map(|v: &f32| (v - mean).powi(2)).sum::<f32>() / vals.len() as f32;
        var.sqrt()
    };
    let unreg_noise: f32 = bg_std(&unreg);
    let tv_noise: f32 = bg_std(&tv_out);
    let wav_noise: f32 = bg_std(&wav_out);
    assert!(
        tv_noise < unreg_noise * 0.85,
        "TV regularization did not suppress background noise: tv={tv_noise}, unreg={unreg_noise}"
    );
    assert!(
        wav_noise < unreg_noise * 0.85,
        "Wavelet regularization did not suppress background noise: wav={wav_noise}, unreg={unreg_noise}"
    );
    let mut min_ring_unreg: f32 = f32::INFINITY;
    let mut min_ring_tv: f32 = f32::INFINITY;
    for dy in -6_i32..=6 {
        for dx in -6_i32..=6 {
            let r2: i32 = dx * dx + dy * dy;
            if (16..=36).contains(&r2) {
                min_ring_unreg =
                    min_ring_unreg.min(unreg.get_pixel((48 + dx) as u32, (48 + dy) as u32).0[0]);
                min_ring_tv =
                    min_ring_tv.min(tv_out.get_pixel((48 + dx) as u32, (48 + dy) as u32).0[0]);
            }
        }
    }
    assert!(
        min_ring_tv >= min_ring_unreg - 1.0e-4 && min_ring_tv > 0.035,
        "star-support dark deringing allowed dark halo: tv={min_ring_tv}, unreg={min_ring_unreg}"
    );
    let mut bad_opts: DeconvolveRegularizedOptions = DeconvolveRegularizedOptions::default();
    bad_opts.set_regularization_weight(2.0);
    assert!(Astro::deconvolve_rl_regularized(&img, &bad_opts).is_err());
    let mut rgb_auto_opts: DeconvolveRegularizedOptions = DeconvolveRegularizedOptions::default();
    rgb_auto_opts
        .set_psf(None)
        .set_iterations(8)
        .set_regularization_weight(0.05)
        .set_luma_only(false);
    let rgb_out: Rgba32FImage = Astro::deconvolve_rl_regularized(&img, &rgb_auto_opts).unwrap();
    assert!(rgb_out.get_pixel(48, 48).0[0] > before_peak * 1.08);
    assert!(
        rgb_out
            .get_pixel(48, 48)
            .0
            .iter()
            .all(|v: &f32| v.is_finite())
    );
}

#[test]
fn deconvolve_rl_regularized_handles_large_kernels_without_truncation() {
    let img: Rgba32FImage = Rgba32FImage::from_fn(96, 96, |x: u32, y: u32| {
        let dx: f32 = x as f32 + 0.5 - 48.0;
        let dy: f32 = y as f32 + 0.5 - 48.0;
        let v: f32 = 0.02 + 0.95 * (-(dx * dx + dy * dy) / (2.0 * 4.5 * 4.5)).exp();
        Rgba([v, v, v, 1.0])
    });
    let ksize: usize = 25;
    let rad: i32 = 12;
    let mut kernel: Vec<f32> = vec![0.0; ksize * ksize];
    let mut ksum: f32 = 0.0;
    for ky in 0..ksize {
        for kx in 0..ksize {
            let dx: f32 = (kx as i32 - rad) as f32;
            let dy: f32 = (ky as i32 - rad) as f32;
            let val: f32 = (-(dx * dx + dy * dy) / (2.0 * 3.5 * 3.5)).exp();
            kernel[ky * ksize + kx] = val;
            ksum += val;
        }
    }
    for v in &mut kernel {
        *v /= ksum;
    }
    let mut star_img: Rgba32FImage =
        Rgba32FImage::from_pixel(64, 64, Rgba([0.02, 0.02, 0.02, 1.0]));
    draw_moffat_star(
        &mut star_img,
        (32.5, 32.5),
        2.0,
        3.0,
        1.0,
        0.0,
        [0.9, 0.9, 0.9],
    );
    let mut psf: MoffatPsf = Astro::estimate_moffat_psf(&star_img, 4.0).unwrap();
    psf.set_kernel_size(ksize).set_kernel(kernel);
    let centroid = |im: &Rgba32FImage| -> (f32, f32) {
        let mut mx: f64 = 0.0;
        let mut my: f64 = 0.0;
        let mut sum: f64 = 0.0;
        for y in 24..72 {
            for x in 24..72 {
                let w: f64 = f64::from((im.get_pixel(x, y).0[0] - 0.02).max(0.0));
                mx += w * (f64::from(x) + 0.5);
                my += w * (f64::from(y) + 0.5);
                sum += w;
            }
        }
        ((mx / sum) as f32, (my / sum) as f32)
    };
    let mut custom_opts: DeconvolveRegularizedOptions = DeconvolveRegularizedOptions::default();
    custom_opts
        .set_psf(Some(psf))
        .set_iterations(8)
        .set_regularization_weight(0.0)
        .set_deringing_dark(0.0)
        .set_deringing_bright(0.0)
        .set_luma_only(true);
    let out_25: Rgba32FImage = Astro::deconvolve_rl_regularized(&img, &custom_opts).unwrap();
    let (cx25, cy25): (f32, f32) = centroid(&out_25);
    assert!(
        (cx25 - 48.0).abs() < 0.05 && (cy25 - 48.0).abs() < 0.05,
        "25x25 PSF truncated: ({cx25}, {cy25})"
    );
    let mut fallback_opts: DeconvolveRegularizedOptions = custom_opts.clone();
    fallback_opts.set_psf(None).set_psf_sigma(4.5);
    let out_29: Rgba32FImage = Astro::deconvolve_rl_regularized(&img, &fallback_opts).unwrap();
    let (cx29, cy29): (f32, f32) = centroid(&out_29);
    assert!(
        (cx29 - 48.0).abs() < 0.05 && (cy29 - 48.0).abs() < 0.05,
        "sigma=4.5 Gaussian fallback truncated: ({cx29}, {cy29})"
    );
}
