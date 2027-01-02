use super::*;

fn bench_starfield(
    width: u32,
    height: u32,
    star_count: usize,
    rotation: f32,
    dx: f32,
    dy: f32,
) -> Rgba32FImage {
    let mut img: Rgba32FImage = Rgba32FImage::from_fn(width, height, |x: u32, y: u32| {
        let bg: f32 = 0.02 + 0.01 * (x as f32 / width as f32) + 0.008 * (y as f32 / height as f32);
        let ripple: f32 = 0.0015 * ((x.wrapping_mul(73) ^ y.wrapping_mul(137)) % 17) as f32 / 16.0;
        Rgba([bg + ripple, bg + ripple * 0.9, bg + ripple * 1.1, 1.0])
    });
    let cx0: f32 = width as f32 * 0.5;
    let cy0: f32 = height as f32 * 0.5;
    let (sin, cos): (f32, f32) = rotation.sin_cos();
    let mut state: u64 = 0x9e37_79b9_7f4a_7c15;
    for idx in 0..star_count {
        state ^= state >> 12;
        state ^= state << 25;
        state ^= state >> 27;
        let rx_n: f32 = ((state.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 40) as f32) / 16_777_216.0;
        state ^= state >> 12;
        state ^= state << 25;
        state ^= state >> 27;
        let ry_n: f32 = ((state.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 40) as f32) / 16_777_216.0;
        let px: f32 = 32.0 + rx_n * (width as f32 - 64.0);
        let py: f32 = 32.0 + ry_n * (height as f32 - 64.0);
        let amp: f32 = 0.45 + 1.2 * ((idx * 37 % 100) as f32 / 100.0);
        let rel_x: f32 = px - cx0;
        let rel_y: f32 = py - cy0;
        let sx: f32 = cx0 + cos * rel_x - sin * rel_y + dx;
        let sy: f32 = cy0 + sin * rel_x + cos * rel_y + dy;
        for oy in -6_i32..=6 {
            for ox in -6_i32..=6 {
                let ix: i32 = sx as i32 + ox;
                let iy: i32 = sy as i32 + oy;
                if ix >= 0 && iy >= 0 && ix < width as i32 && iy < height as i32 {
                    let d2: f32 = (ix as f32 + 0.5 - sx).powi(2) + (iy as f32 + 0.5 - sy).powi(2);
                    let v: f32 = (-d2 / 3.2).exp() * amp;
                    let p: &mut Rgba<f32> = img.get_pixel_mut(ix as u32, iy as u32);
                    p.0[0] += v;
                    p.0[1] += v * 0.95;
                    p.0[2] += v * 0.9;
                }
            }
        }
    }
    img
}

#[test]
fn astro_core_release_perf_benchmark() {
    let field_ref: Rgba32FImage = bench_starfield(512, 512, 85, 0.0, 0.0, 0.0);
    let field_rot: Rgba32FImage = bench_starfield(512, 512, 85, 0.42, 7.5, -5.25);
    let gains: [f32; 6] = [0.6, 0.4, 0.25, 0.1, 0.0, 0.0];
    let noise: [f32; 6] = [1.5, 1.0, 0.5, 0.0, 0.0, 0.0];
    let _warm_w: Rgba32FImage = Astro::wavelets(&field_ref, gains, 1.0);
    let t_w: Instant = Instant::now();
    let out_w: Rgba32FImage = Astro::wavelets(&field_ref, gains, 1.0);
    let ms_w: f64 = t_w.elapsed().as_secs_f64() * 1000.0;
    let _warm_lw: Rgba32FImage = Astro::luma_wavelets(&field_ref, gains, noise, 0.2).unwrap();
    let t_lw: Instant = Instant::now();
    let out_lw: Rgba32FImage = Astro::luma_wavelets(&field_ref, gains, noise, 0.2).unwrap();
    let ms_lw: f64 = t_lw.elapsed().as_secs_f64() * 1000.0;
    let mut rl_opts: DeconvolveOptions = DeconvolveOptions::default();
    rl_opts
        .set_psf_sigma(2.2)
        .set_iterations(15)
        .set_deringing(0.25)
        .set_luma_only(false);
    let _warm_rl: Rgba32FImage = Astro::deconvolve_rl(&field_ref, &rl_opts).unwrap();
    let t_rl: Instant = Instant::now();
    let out_rl: Rgba32FImage = Astro::deconvolve_rl(&field_ref, &rl_opts).unwrap();
    let ms_rl: f64 = t_rl.elapsed().as_secs_f64() * 1000.0;
    let mut reg_opts: StackOptions = StackOptions::default();
    reg_opts
        .set_registration(Registration::Stars)
        .set_local(false)
        .set_keep(1.0);
    let _warm_reg: StackResult = Astro::stack(&[&field_ref, &field_rot], &reg_opts).unwrap();
    let t_reg: Instant = Instant::now();
    let out_reg: StackResult = Astro::stack(&[&field_ref, &field_rot], &reg_opts).unwrap();
    let ms_reg: f64 = t_reg.elapsed().as_secs_f64() * 1000.0;
    let measured: Offset = out_reg.get_offsets()[1];
    assert!((measured.get_rotation() - 0.42).abs() < 0.02);
    assert!((measured.get_dx() - 7.5).abs() < 0.35);
    assert!((measured.get_dy() + 5.25).abs() < 0.35);
    assert_eq!(out_w.dimensions(), (512, 512));
    assert_eq!(out_lw.dimensions(), (512, 512));
    assert_eq!(out_rl.dimensions(), (512, 512));
    let t_sl: Instant = Instant::now();
    let (sl, st): (Rgba32FImage, Rgba32FImage) =
        Astro::extract_starless(&field_ref, &StarlessOptions::default()).unwrap();
    let ms_sl: f64 = t_sl.elapsed().as_secs_f64() * 1000.0;
    let t_ghs: Instant = Instant::now();
    let ghs_out: Rgba32FImage = Astro::stretch_ghs(&sl, &GhsOptions::default()).unwrap();
    let ms_ghs: f64 = t_ghs.elapsed().as_secs_f64() * 1000.0;
    let t_pcc: Instant = Instant::now();
    let pcc_out: Rgba32FImage =
        Astro::photometric_color_calibrate(&field_ref, &PccOptions::default()).unwrap();
    let ms_pcc: f64 = t_pcc.elapsed().as_secs_f64() * 1000.0;
    let stack_frames: [&Rgba32FImage; 7] = [
        &field_ref, &field_ref, &field_ref, &field_ref, &field_ref, &field_ref, &field_ref,
    ];
    let mut win_opts: StackOptions = StackOptions::default();
    win_opts
        .set_registration(Registration::None)
        .set_combine(Combine::Winsorized)
        .set_keep(1.0)
        .set_local(false);
    let _warm_win: StackResult = Astro::stack(&stack_frames, &win_opts).unwrap();
    let t_win: Instant = Instant::now();
    let win_out: StackResult = Astro::stack(&stack_frames, &win_opts).unwrap();
    let ms_win: f64 = t_win.elapsed().as_secs_f64() * 1000.0;
    let mut ks_opts: StackOptions = win_opts.clone();
    ks_opts.set_combine(Combine::KappaSigma);
    let t_ks: Instant = Instant::now();
    let ks_out: StackResult = Astro::stack(&stack_frames, &ks_opts).unwrap();
    let ms_ks: f64 = t_ks.elapsed().as_secs_f64() * 1000.0;
    let t_arc: Instant = Instant::now();
    let arc_out: Rgba32FImage = Astro::stretch_arcsinh(&sl, 50.0, 0.0).unwrap();
    let ms_arc: f64 = t_arc.elapsed().as_secs_f64() * 1000.0;
    let t_stf: Instant = Instant::now();
    let stf_out: Rgba32FImage = Astro::auto_stf(&sl, &AutoStfOptions::default()).unwrap();
    let ms_stf: f64 = t_stf.elapsed().as_secs_f64() * 1000.0;
    let t_scnr: Instant = Instant::now();
    let scnr_out: Rgba32FImage =
        Astro::scnr(&sl, ScnrChannel::Green, ScnrMethod::AverageNeutral, 0.8).unwrap();
    let ms_scnr: f64 = t_scnr.elapsed().as_secs_f64() * 1000.0;
    let psf: MoffatPsf = Astro::estimate_moffat_psf(&field_ref, 4.0).unwrap();
    let mut rl_psf_opts: DeconvolveRegularizedOptions = DeconvolveRegularizedOptions::default();
    rl_psf_opts
        .set_psf(Some(psf))
        .set_iterations(12)
        .set_luma_only(true);
    let _warm_rl_psf: Rgba32FImage =
        Astro::deconvolve_rl_regularized(&field_ref, &rl_psf_opts).unwrap();
    let t_rl_psf: Instant = Instant::now();
    let rl_psf_out: Rgba32FImage =
        Astro::deconvolve_rl_regularized(&field_ref, &rl_psf_opts).unwrap();
    let ms_rl_psf: f64 = t_rl_psf.elapsed().as_secs_f64() * 1000.0;
    let _warm_dbe: (Rgba32FImage, Rgba32FImage) =
        Astro::extract_background_dbe(&field_ref, &DbeOptions::default()).unwrap();
    let t_dbe: Instant = Instant::now();
    let (dbe_out, _dbe_mod): (Rgba32FImage, Rgba32FImage) =
        Astro::extract_background_dbe(&field_ref, &DbeOptions::default()).unwrap();
    let ms_dbe: f64 = t_dbe.elapsed().as_secs_f64() * 1000.0;
    let t_ms: Instant = Instant::now();
    let star_rep: StarFieldReport = Astro::measure_stars(&field_ref, 4.0).unwrap();
    let ms_stars: f64 = t_ms.elapsed().as_secs_f64() * 1000.0;
    let t_red: Instant = Instant::now();
    let red_out: Rgba32FImage =
        Astro::reduce_stars_morph(&field_ref, &StarReduceOptions::default()).unwrap();
    let ms_red: f64 = t_red.elapsed().as_secs_f64() * 1000.0;
    let t_rep: Instant = Instant::now();
    let rep_out: Rgba32FImage =
        Astro::repair_star_cores(&field_ref, &StarRepairOptions::default()).unwrap();
    let ms_rep: f64 = t_rep.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(st.dimensions(), (512, 512));
    assert_eq!(ghs_out.dimensions(), (512, 512));
    assert_eq!(pcc_out.dimensions(), (512, 512));
    assert_eq!(win_out.get_image().dimensions(), (512, 512));
    assert_eq!(ks_out.get_image().dimensions(), (512, 512));
    assert_eq!(arc_out.dimensions(), (512, 512));
    assert_eq!(stf_out.dimensions(), (512, 512));
    assert_eq!(scnr_out.dimensions(), (512, 512));
    assert_eq!(rl_psf_out.dimensions(), (512, 512));
    assert_eq!(dbe_out.dimensions(), (512, 512));
    assert_eq!(red_out.dimensions(), (512, 512));
    assert_eq!(rep_out.dimensions(), (512, 512));
    assert!(star_rep.get_count() >= 50);
    println!(
        "BENCH_ASTRO_512: wavelets={ms_w:.2}ms luma_wavelets={ms_lw:.2}ms rl_rgb_15={ms_rl:.2}ms rl_psf={ms_rl_psf:.2}ms star_reg_85={ms_reg:.2}ms starless={ms_sl:.2}ms dbe={ms_dbe:.2}ms measure_stars={ms_stars:.2}ms reduce_stars={ms_red:.2}ms repair_stars={ms_rep:.2}ms ghs={ms_ghs:.2}ms pcc={ms_pcc:.2}ms winsor7={ms_win:.2}ms kappasigma7={ms_ks:.2}ms arcsinh={ms_arc:.2}ms autostf={ms_stf:.2}ms scnr={ms_scnr:.2}ms"
    );
}
