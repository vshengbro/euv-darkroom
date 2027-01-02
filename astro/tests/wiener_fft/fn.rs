use super::*;

fn asymmetric_nonseparable_psf(size: usize) -> Vec<f32> {
    let rad: isize = (size / 2) as isize;
    let mut k: Vec<f32> = vec![0.0; size * size];
    let mut sum: f64 = 0.0;
    for ky in 0..size {
        let dy: f64 = (ky as isize - rad) as f64;
        for kx in 0..size {
            let dx: f64 = (kx as isize - rad) as f64;
            let u: f64 = 0.8 * dx + 0.6 * dy;
            let v: f64 = -0.6 * dx + 0.8 * dy;
            let core: f64 = (-(u * u / 18.0 + v * v / 4.5)).exp();
            let diag_a: f64 = (-((dx - dy).powi(2) / 1.4 + (dx + dy).powi(2) / 42.0)).exp() * 0.45;
            let coma: f64 = (-(((dx - 2.4).powi(2) + (dy + 1.8).powi(2)) / 6.0)).exp() * 0.35;
            let val: f64 = core + diag_a + coma;
            k[ky * size + kx] = val as f32;
            sum += val;
        }
    }
    let inv: f64 = 1.0 / sum;
    for v in &mut k {
        *v = (f64::from(*v) * inv) as f32;
    }
    k
}

fn convolve_oracle_rgba(img: &Rgba32FImage, kernel: &[f32], ksize: usize) -> Rgba32FImage {
    let (w, h): (u32, u32) = img.dimensions();
    let rad: isize = (ksize / 2) as isize;
    let mut out: Rgba32FImage = Rgba32FImage::new(w, h);
    for y in 0..h {
        for x in 0..w {
            let mut acc: [f64; 3] = [0.0; 3];
            for ky in 0..ksize {
                let sy: u32 = (y as isize - (ky as isize - rad)).clamp(0, h as isize - 1) as u32;
                for kx in 0..ksize {
                    let sx: u32 =
                        (x as isize - (kx as isize - rad)).clamp(0, w as isize - 1) as u32;
                    let wgt: f64 = f64::from(kernel[ky * ksize + kx]);
                    let p: [f32; 4] = img.get_pixel(sx, sy).0;
                    acc[0] += f64::from(p[0]) * wgt;
                    acc[1] += f64::from(p[1]) * wgt;
                    acc[2] += f64::from(p[2]) * wgt;
                }
            }
            let a: f32 = img.get_pixel(x, y).0[3];
            out.put_pixel(x, y, Rgba([acc[0] as f32, acc[1] as f32, acc[2] as f32, a]));
        }
    }
    out
}

fn surface_pattern(x: f64, y: f64) -> [f32; 3] {
    let mut v: f64 = 0.25
        + 0.08 * (x * 0.09 + 0.3).sin() * (y * 0.07 - 0.4).cos()
        + 0.06 * (x * 0.21 - y * 0.14).cos()
        + 0.05 * (x * 0.13 + y * 0.26).sin();
    let craters: [(f64, f64, f64, f64); 5] = [
        (42.0, 38.0, 11.0, 0.28),
        (96.0, 52.0, 15.0, -0.22),
        (118.0, 91.0, 9.0, 0.32),
        (61.0, 86.0, 13.0, 0.24),
        (78.0, 29.0, 8.0, -0.18),
    ];
    for (cx, cy, r, amp) in craters {
        let d: f64 = (x - cx).hypot(y - cy);
        let rim: f64 = (-((d - r).powi(2) / 5.5)).exp();
        let bowl: f64 = (-(d * d / (r * r * 0.55))).exp();
        v += amp * (rim - 0.65 * bowl);
    }
    let b: f32 = v.clamp(0.02, 0.95) as f32;
    [b, b * 0.92, b * 0.84]
}

#[test]
fn deconvolve_wiener_psf_restores_asymmetric_blur_and_preserves_chroma() {
    let w: u32 = 96;
    let h: u32 = 80;
    let sharp: Rgba32FImage = Rgba32FImage::from_fn(w, h, |x: u32, y: u32| {
        let fx: f32 = x as f32;
        let fy: f32 = y as f32;
        let d1: f32 = (fx - 34.0).powi(2) + (fy - 30.0).powi(2);
        let d2: f32 = (fx - 64.0).powi(2) + (fy - 50.0).powi(2);
        let s1: f32 = (-d1 / 1.4).exp() * 1.4;
        let s2: f32 = (-d2 / 1.6).exp() * 1.1;
        let neb: f32 =
            (-(((fx - 48.0) / 14.0).powi(2) + ((fy - 40.0) / 10.0).powi(2))).exp() * 0.22;
        let r: f32 = 0.04 + s1 + s2 * 0.85 + neb * 1.0;
        let g: f32 = 0.04 + s1 * 0.95 + s2 * 0.9 + neb * 0.5;
        let b: f32 = 0.04 + s1 * 0.9 + s2 + neb * 0.25;
        Rgba([r, g, b, 1.0])
    });
    let ksize: usize = 15;
    let kernel: Vec<f32> = asymmetric_nonseparable_psf(ksize);
    let blurred: Rgba32FImage = convolve_oracle_rgba(&sharp, &kernel, ksize);
    let mut psf: MoffatPsf = MoffatPsf::default();
    psf.set_kernel_size(ksize).set_kernel(kernel.clone());
    let mut opts: WienerDeconvolveOptions = WienerDeconvolveOptions::default();
    opts.set_psf(Some(psf.clone()))
        .set_noise_to_signal(1.0e-4)
        .set_luma_only(true)
        .set_clamp_non_negative(true);
    let out_luma: Rgba32FImage = Astro::deconvolve_wiener_psf(&blurred, &opts).unwrap();
    let mut rgb_opts: WienerDeconvolveOptions = opts.clone();
    rgb_opts.set_luma_only(false);
    let out_rgb: Rgba32FImage = Astro::deconvolve_wiener_psf(&blurred, &rgb_opts).unwrap();
    let mut err_blur: f64 = 0.0;
    let mut err_luma: f64 = 0.0;
    let mut err_rgb: f64 = 0.0;
    let mut n: f64 = 0.0;
    for y in 12..(h - 12) {
        for x in 12..(w - 12) {
            let s: [f32; 4] = sharp.get_pixel(x, y).0;
            let b: [f32; 4] = blurred.get_pixel(x, y).0;
            let dl: [f32; 4] = out_luma.get_pixel(x, y).0;
            let dr: [f32; 4] = out_rgb.get_pixel(x, y).0;
            for ch in 0..3 {
                err_blur += (f64::from(b[ch]) - f64::from(s[ch])).powi(2);
                err_luma += (f64::from(dl[ch]) - f64::from(s[ch])).powi(2);
                err_rgb += (f64::from(dr[ch]) - f64::from(s[ch])).powi(2);
            }
            n += 3.0;
        }
    }
    let rmse_blur: f64 = (err_blur / n).sqrt();
    let rmse_luma: f64 = (err_luma / n).sqrt();
    let rmse_rgb: f64 = (err_rgb / n).sqrt();
    assert!(
        rmse_rgb < rmse_blur * 0.5,
        "Wiener RGB RMSE={rmse_rgb} should drop far below blurred RMSE={rmse_blur}"
    );
    assert!(
        rmse_luma < rmse_blur * 0.65,
        "Wiener luma RMSE={rmse_luma} should drop below blurred RMSE={rmse_blur}"
    );
    let pk_blur: f32 = blurred.get_pixel(34, 30).0[0];
    let pk_rgb: f32 = out_rgb.get_pixel(34, 30).0[0];
    assert!(
        pk_rgb > pk_blur * 1.4,
        "Wiener peak={pk_rgb} must recover blurred star peak={pk_blur}"
    );
    let neb_px: [f32; 4] = out_luma.get_pixel(48, 40).0;
    assert!(
        neb_px[0] > neb_px[1] && neb_px[1] > neb_px[2],
        "luma Wiener must preserve nebula chroma order: {neb_px:?}"
    );
    let mut bad_nsr: WienerDeconvolveOptions = opts.clone();
    bad_nsr.set_noise_to_signal(-0.1);
    assert!(Astro::deconvolve_wiener_psf(&blurred, &bad_nsr).is_err());
    let mut bad_psf: MoffatPsf = MoffatPsf::default();
    bad_psf.set_kernel_size(4).set_kernel(vec![0.0625; 16]);
    let mut bad_psf_opts: WienerDeconvolveOptions = opts;
    bad_psf_opts.set_psf(Some(bad_psf));
    assert!(Astro::deconvolve_wiener_psf(&blurred, &bad_psf_opts).is_err());
    assert!(Astro::deconvolve_wiener_psf(&Rgba32FImage::new(0, 0), &rgb_opts).is_err());
}

#[test]
fn deconvolve_rl_regularized_non_separable_large_psf_uses_fft_and_sharpens() {
    let w: u32 = 96;
    let h: u32 = 80;
    let sharp: Rgba32FImage = Rgba32FImage::from_fn(w, h, |x: u32, y: u32| {
        let d2: f32 = (x as f32 - 48.0).powi(2) + (y as f32 - 40.0).powi(2);
        let star: f32 = (-d2 / 1.5).exp() * 1.3;
        Rgba([0.05 + star, 0.05 + star, 0.05 + star, 1.0])
    });
    let ksize: usize = 15;
    let kernel: Vec<f32> = asymmetric_nonseparable_psf(ksize);
    let blurred: Rgba32FImage = convolve_oracle_rgba(&sharp, &kernel, ksize);
    let mut psf: MoffatPsf = MoffatPsf::default();
    psf.set_kernel_size(ksize).set_kernel(kernel);
    let mut opts: DeconvolveRegularizedOptions = DeconvolveRegularizedOptions::default();
    opts.set_psf(Some(psf))
        .set_iterations(8)
        .set_regularization_weight(0.02)
        .set_luma_only(true);
    let out: Rgba32FImage = Astro::deconvolve_rl_regularized(&blurred, &opts).unwrap();
    let pk_in: f32 = blurred.get_pixel(48, 40).0[0];
    let pk_out: f32 = out.get_pixel(48, 40).0[0];
    assert!(
        pk_out > pk_in * 1.35,
        "FFT-backed non-separable RL peak={pk_out} must sharpen blurred peak={pk_in}"
    );
    assert!(
        out.as_raw()
            .iter()
            .all(|v: &f32| v.is_finite() && *v >= 0.0)
    );
}

#[test]
fn align_surface_fft_recovers_subpixel_shift_below_0_05_px_and_aligns() {
    let w: u32 = 160;
    let h: u32 = 128;
    let shift_x: f64 = 7.35;
    let shift_y: f64 = -4.62;
    let reference: Rgba32FImage = Rgba32FImage::from_fn(w, h, |x: u32, y: u32| {
        let rgb: [f32; 3] = surface_pattern(f64::from(x), f64::from(y));
        Rgba([rgb[0], rgb[1], rgb[2], 1.0])
    });
    let target: Rgba32FImage = Rgba32FImage::from_fn(w, h, |x: u32, y: u32| {
        let rgb: [f32; 3] = surface_pattern(f64::from(x) - shift_x, f64::from(y) - shift_y);
        Rgba([rgb[0], rgb[1], rgb[2], 1.0])
    });
    let (aligned, dx, dy, peak): (Rgba32FImage, f32, f32, f32) =
        Astro::align_surface_fft(&reference, &target, ResampleFilter::Bicubic).unwrap();
    assert!(
        (f64::from(dx) - shift_x).abs() < 0.05,
        "dx={dx}, expected {shift_x}"
    );
    assert!(
        (f64::from(dy) - shift_y).abs() < 0.05,
        "dy={dy}, expected {shift_y}"
    );
    assert!(
        (f64::from(dx) - shift_y).abs() > 1.0,
        "transposed axis guard failed"
    );
    assert!(peak.is_finite() && peak > 0.02, "peak={peak}");
    let mut err_before: f64 = 0.0;
    let mut err_after: f64 = 0.0;
    let mut count: f64 = 0.0;
    for y in 20..(h - 20) {
        for x in 20..(w - 20) {
            let r: [f32; 4] = reference.get_pixel(x, y).0;
            let t: [f32; 4] = target.get_pixel(x, y).0;
            let a: [f32; 4] = aligned.get_pixel(x, y).0;
            for ch in 0..3 {
                err_before += (f64::from(t[ch]) - f64::from(r[ch])).powi(2);
                err_after += (f64::from(a[ch]) - f64::from(r[ch])).powi(2);
            }
            count += 3.0;
        }
    }
    let rmse_before: f64 = (err_before / count).sqrt();
    let rmse_after: f64 = (err_after / count).sqrt();
    assert!(
        rmse_after < rmse_before * 0.1,
        "aligned RMSE={rmse_after} should drop >10x vs unaligned RMSE={rmse_before}"
    );
    let wrong_dim: Rgba32FImage = Rgba32FImage::from_pixel(64, 64, Rgba([0.1, 0.1, 0.1, 1.0]));
    assert!(Astro::align_surface_fft(&reference, &wrong_dim, ResampleFilter::Bilinear).is_err());
    assert!(
        Astro::align_surface_fft(
            &Rgba32FImage::new(0, 0),
            &Rgba32FImage::new(0, 0),
            ResampleFilter::Bilinear
        )
        .is_err()
    );
}

fn peak_xy(img: &Rgba32FImage) -> (u32, u32) {
    let mut best: f32 = f32::NEG_INFINITY;
    let mut pos: (u32, u32) = (0, 0);
    for (x, y, px) in img.enumerate_pixels() {
        if px.0[0] > best {
            best = px.0[0];
            pos = (x, y);
        }
    }
    pos
}

fn offcenter_separable_psf(size: usize, ox: f64, oy: f64) -> Vec<f32> {
    let rad: f64 = (size / 2) as f64;
    let mut u: Vec<f64> = vec![0.0; size];
    let mut v: Vec<f64> = vec![0.0; size];
    for i in 0..size {
        let d_y: f64 = i as f64 - (rad + oy);
        let d_x: f64 = i as f64 - (rad + ox);
        u[i] = (-(d_y * d_y) / 3.0).exp();
        v[i] = (-(d_x * d_x) / 3.0).exp();
    }
    let mut k: Vec<f32> = vec![0.0; size * size];
    let mut sum: f64 = 0.0;
    for ky in 0..size {
        for kx in 0..size {
            let val: f64 = u[ky] * v[kx];
            k[ky * size + kx] = val as f32;
            sum += val;
        }
    }
    let inv: f64 = 1.0 / sum;
    for val in &mut k {
        *val = (f64::from(*val) * inv) as f32;
    }
    k
}

fn offcenter_nonseparable_psf(size: usize, ox: f64, oy: f64) -> Vec<f32> {
    let rad: f64 = (size / 2) as f64;
    let mut k: Vec<f32> = vec![0.0; size * size];
    let mut sum: f64 = 0.0;
    for ky in 0..size {
        let dy: f64 = ky as f64 - (rad + oy);
        for kx in 0..size {
            let dx: f64 = kx as f64 - (rad + ox);
            let main_lobe: f64 = (-(dx * dx + dy * dy) / 2.6).exp();
            let diag: f64 = (-((dx - dy).powi(2) / 1.2 + (dx + dy).powi(2) / 18.0)).exp() * 0.25;
            let lobe_b: f64 = (-(((dx - 2.0).powi(2) + (dy + 1.5).powi(2)) / 2.2)).exp() * 0.22;
            let val: f64 = main_lobe + diag + lobe_b;
            k[ky * size + kx] = val as f32;
            sum += val;
        }
    }
    let inv: f64 = 1.0 / sum;
    for val in &mut k {
        *val = (f64::from(*val) * inv) as f32;
    }
    k
}

#[test]
fn offcenter_asymmetric_psf_recovers_exact_star_centroid_across_all_rl_and_wiener_paths() {
    let sharp: Rgba32FImage = Rgba32FImage::from_fn(96, 96, |x: u32, y: u32| {
        let d2: f32 = (x as f32 - 48.0).powi(2) + (y as f32 - 48.0).powi(2);
        let star: f32 = (-d2 / 1.4).exp() * 1.6;
        Rgba([0.04 + star, 0.04 + star, 0.04 + star, 1.0])
    });
    let sep_k: Vec<f32> = offcenter_separable_psf(15, 3.0, -1.0);
    let blurred_sep: Rgba32FImage = convolve_oracle_rgba(&sharp, &sep_k, 15);
    assert_eq!(peak_xy(&blurred_sep), (51, 47));
    let mut psf_sep: MoffatPsf = MoffatPsf::default();
    psf_sep.set_kernel_size(15).set_kernel(sep_k);
    let mut rl_sep_opts: DeconvolveRegularizedOptions = DeconvolveRegularizedOptions::default();
    rl_sep_opts
        .set_psf(Some(psf_sep.clone()))
        .set_iterations(10)
        .set_regularization_weight(0.01)
        .set_luma_only(true);
    let out_sep: Rgba32FImage =
        Astro::deconvolve_rl_regularized(&blurred_sep, &rl_sep_opts).unwrap();
    assert_eq!(
        peak_xy(&out_sep),
        (48, 48),
        "separable RL shifted peak wrong way: {:?}",
        peak_xy(&out_sep)
    );
    let mut wien_opts: WienerDeconvolveOptions = WienerDeconvolveOptions::default();
    wien_opts
        .set_psf(Some(psf_sep))
        .set_noise_to_signal(1.0e-4)
        .set_luma_only(true);
    let out_wien: Rgba32FImage = Astro::deconvolve_wiener_psf(&blurred_sep, &wien_opts).unwrap();
    assert_eq!(peak_xy(&out_wien), (48, 48));
    let small_k: Vec<f32> = offcenter_nonseparable_psf(7, 1.0, -1.0);
    let blurred_small: Rgba32FImage = convolve_oracle_rgba(&sharp, &small_k, 7);
    let mut psf_small: MoffatPsf = MoffatPsf::default();
    psf_small.set_kernel_size(7).set_kernel(small_k);
    let mut rl_small_opts: DeconvolveRegularizedOptions = rl_sep_opts.clone();
    rl_small_opts.set_psf(Some(psf_small));
    let out_small: Rgba32FImage =
        Astro::deconvolve_rl_regularized(&blurred_small, &rl_small_opts).unwrap();
    assert_eq!(peak_xy(&out_small), (48, 48));
    let big_k: Vec<f32> = offcenter_nonseparable_psf(31, 3.0, -2.0);
    let blurred_big: Rgba32FImage = convolve_oracle_rgba(&sharp, &big_k, 31);
    let mut psf_big: MoffatPsf = MoffatPsf::default();
    psf_big.set_kernel_size(31).set_kernel(big_k);
    let mut rl_big_opts: DeconvolveRegularizedOptions = rl_sep_opts;
    rl_big_opts
        .set_psf(Some(psf_big))
        .set_iterations(12)
        .set_deringing_dark(0.0)
        .set_deringing_bright(0.0);
    let out_big: Rgba32FImage =
        Astro::deconvolve_rl_regularized(&blurred_big, &rl_big_opts).unwrap();
    assert_eq!(peak_xy(&out_big), (48, 48));
}

#[test]
fn straight_alpha_hidden_rgb_and_dark_fringe_do_not_bleed_in_align_surface_fft() {
    let w: u32 = 128;
    let h: u32 = 128;
    let shift_x: f64 = 4.5;
    let shift_y: f64 = -3.5;
    let reference: Rgba32FImage = Rgba32FImage::from_fn(w, h, |x: u32, y: u32| {
        if (24..104).contains(&x) && (24..104).contains(&y) {
            let rgb: [f32; 3] = surface_pattern(f64::from(x), f64::from(y));
            Rgba([rgb[0], 0.2, 0.2, 1.0])
        } else {
            Rgba([0.0, 1.0, 0.0, 0.0])
        }
    });
    let target: Rgba32FImage = Rgba32FImage::from_fn(w, h, |x: u32, y: u32| {
        let sx: f64 = f64::from(x) - shift_x;
        let sy: f64 = f64::from(y) - shift_y;
        if (24.0..104.0).contains(&sx) && (24.0..104.0).contains(&sy) {
            let rgb: [f32; 3] = surface_pattern(sx, sy);
            Rgba([rgb[0], 0.2, 0.2, 1.0])
        } else if x < 64 {
            Rgba([0.0, 1.0, 0.0, 0.0])
        } else {
            Rgba([0.0, 0.0, 0.0, 0.0])
        }
    });
    for filter in [
        ResampleFilter::Bilinear,
        ResampleFilter::Bicubic,
        ResampleFilter::Lanczos3,
    ] {
        let (aligned, _dx, _dy, _peak): (Rgba32FImage, f32, f32, f32) =
            Astro::align_surface_fft(&reference, &target, filter).unwrap();
        let mut max_g_err: f32 = 0.0;
        let mut max_b_err: f32 = 0.0;
        for px in aligned.pixels() {
            if px.0[3] > 0.01 {
                max_g_err = max_g_err.max((px.0[1] - 0.2).abs());
                max_b_err = max_b_err.max((px.0[2] - 0.2).abs());
            }
        }
        assert!(
            max_g_err < 1.0e-3,
            "{filter:?}: hidden green bleed max_g_err={max_g_err}"
        );
        assert!(
            max_b_err < 1.0e-3,
            "{filter:?}: dark fringe max_b_err={max_b_err}"
        );
    }
}
