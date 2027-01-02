use super::*;

#[test]
fn develop_and_grade_fused_matches_chained_pipeline_across_all_stages() {
    let img: Rgba32FImage = Rgba32FImage::from_fn(48, 32, |x: u32, y: u32| {
        let r: f32 = 0.02 + (x as f32 / 47.0) * 1.4;
        let g: f32 = 0.05 + (y as f32 / 31.0) * 0.9;
        let b: f32 = 0.08 + ((x + y) as f32 / 78.0) * 0.7;
        let a: f32 = if x == 0 && y == 0 { 0.0 } else { 0.85 };
        Rgba([r, g, b, a])
    });
    let mut adj: Adjustments = Adjustments::default();
    adj.set_exposure(0.35)
        .set_temperature(0.20)
        .set_tint(-0.10)
        .set_contrast(0.15)
        .set_highlights(-0.25)
        .set_shadows(0.30)
        .set_vibrance(0.20);
    let mut cal: CameraCalibration = CameraCalibration::default();
    cal.set_shadow_tint(0.15)
        .set_red_hue(0.20)
        .set_blue_saturation(0.25);
    let mut curve: ParametricCurve = ParametricCurve::default();
    curve.set_highlights(-0.20).set_shadows(0.25);
    let mut hsl: HslMixer = HslMixer::default();
    hsl.set_saturation([0.2, 0.0, -0.15, 0.0, 0.1, 0.2, 0.0, 0.0]);
    let mut sh_w: ColorWheel = ColorWheel::default();
    sh_w.set_hue_deg(210.0).set_saturation(0.25);
    let mut wheels: ColorWheels = ColorWheels::default();
    wheels.set_shadows(sh_w);
    let mut grade: ColorGrade = ColorGrade::default();
    grade
        .set_hsl(hsl)
        .set_wheels(wheels)
        .set_tone_map(ToneMapOperator::Aces);
    let lut: CubeLut = CubeLut::identity(17).unwrap();
    let step1: Rgba32FImage = Develop::develop(&img, &adj);
    let step2: Rgba32FImage = Develop::apply_camera_calibration(&step1, &cal);
    let step3: Rgba32FImage = Develop::apply_tone_curve(&step2, &curve);
    let step4: Rgba32FImage = Develop::color_grade(&step3, &grade);
    let chained: Rgba32FImage = Develop::apply_lut(&step4, &lut, 0.75);
    let fused: Rgba32FImage =
        Develop::develop_and_grade_fused(&img, &adj, &cal, &curve, &grade, Some((&lut, 0.75)));
    assert_eq!(fused.dimensions(), chained.dimensions());
    let mut max_diff: f32 = 0.0;
    for y in 0..32 {
        for x in 0..48 {
            let fp: [f32; 4] = fused.get_pixel(x, y).0;
            let cp: [f32; 4] = chained.get_pixel(x, y).0;
            for c in 0..4 {
                assert!(fp[c].is_finite());
                let d: f32 = (fp[c] - cp[c]).abs();
                if d > max_diff {
                    max_diff = d;
                }
            }
        }
    }
    assert!(
        max_diff < 0.015,
        "fused vs chained diverged by max_diff={max_diff}"
    );
    let big: Rgba32FImage = Rgba32FImage::from_fn(256, 256, |x: u32, y: u32| {
        let r: f32 = (x as f32 / 255.0) * 1.3;
        let g: f32 = (y as f32 / 255.0) * 0.95;
        let b: f32 = ((x + y) as f32 / 510.0) * 0.85;
        let a: f32 = if x == 0 && y == 0 { 0.0 } else { 1.0 };
        Rgba([r, g, b, a])
    });
    let b1: Rgba32FImage = Develop::develop(&big, &adj);
    let b2: Rgba32FImage = Develop::apply_camera_calibration(&b1, &cal);
    let b3: Rgba32FImage = Develop::apply_tone_curve(&b2, &curve);
    let b4: Rgba32FImage = Develop::color_grade(&b3, &grade);
    let big_chained: Rgba32FImage = Develop::apply_lut(&b4, &lut, 0.75);
    let big_fused: Rgba32FImage =
        Develop::develop_and_grade_fused(&big, &adj, &cal, &curve, &grade, Some((&lut, 0.75)));
    let mut big_max_diff: f32 = 0.0;
    for y in 0..256 {
        for x in 0..256 {
            let fp: [f32; 4] = big_fused.get_pixel(x, y).0;
            let cp: [f32; 4] = big_chained.get_pixel(x, y).0;
            for c in 0..4 {
                assert!(fp[c].is_finite());
                big_max_diff = big_max_diff.max((fp[c] - cp[c]).abs());
            }
        }
    }
    assert!(
        big_max_diff < 0.015,
        "baked 33^3 fused vs chained diverged by max_diff={big_max_diff}"
    );
}

#[test]
fn film_emulation_applies_distinct_calibrated_looks_and_cinestill_halation() {
    for stock in [
        FilmStock::Portra400,
        FilmStock::Velvia50,
        FilmStock::Kodachrome64,
        FilmStock::Cinestill800T,
        FilmStock::TriX400,
        FilmStock::IlfordHp5,
    ] {
        assert_eq!(FilmStock::from_key(stock.key()), Some(stock));
    }
    assert_eq!(FilmStock::from_key("unknown_film"), None);
    let base: Rgba32FImage = solid(32, 32, [0.45, 0.30, 0.18], 1.0);
    let noop: Rgba32FImage = Develop::apply_film_emulation(&base, FilmStock::Portra400, 0.0);
    assert_eq!(noop.as_raw(), base.as_raw());
    let portra: Rgba32FImage = Develop::apply_film_emulation(&base, FilmStock::Portra400, 1.0);
    let velvia: Rgba32FImage = Develop::apply_film_emulation(&base, FilmStock::Velvia50, 1.0);
    let kodak: Rgba32FImage = Develop::apply_film_emulation(&base, FilmStock::Kodachrome64, 1.0);
    let chroma: fn([f32; 4]) -> f32 =
        |p: [f32; 4]| p[0].max(p[1]).max(p[2]) - p[0].min(p[1]).min(p[2]);
    assert!(chroma(velvia.get_pixel(16, 16).0) > chroma(portra.get_pixel(16, 16).0));
    assert_ne!(portra.get_pixel(16, 16).0, kodak.get_pixel(16, 16).0);
    let mut night: Rgba32FImage = solid(48, 48, [0.04, 0.05, 0.07], 1.0);
    for y in 20..28 {
        for x in 20..28 {
            night.put_pixel(x, y, Rgba([2.5, 2.5, 2.5, 1.0]));
        }
    }
    let cine: Rgba32FImage = Develop::apply_film_emulation(&night, FilmStock::Cinestill800T, 1.0);
    let halo_px: [f32; 4] = cine.get_pixel(29, 24).0;
    let far_px: [f32; 4] = cine.get_pixel(4, 4).0;
    assert!(
        halo_px[0] > far_px[0] + 0.05 && halo_px[0] > halo_px[2] + 0.03,
        "Cinestill800T should emit red-orange halation around bright specular: halo={:?} far={:?}",
        halo_px,
        far_px
    );
    let trix: Rgba32FImage = Develop::apply_film_emulation(&base, FilmStock::TriX400, 1.0);
    let hp5: Rgba32FImage = Develop::apply_film_emulation(&base, FilmStock::IlfordHp5, 1.0);
    let tp: [f32; 4] = trix.get_pixel(16, 16).0;
    let hp: [f32; 4] = hp5.get_pixel(16, 16).0;
    close(tp[0], tp[1], 1.0e-5);
    close(tp[1], tp[2], 1.0e-5);
    close(hp[0], hp[1], 1.0e-5);
    close(hp[1], hp[2], 1.0e-5);
    let shadow: Rgba32FImage = solid(16, 16, [0.04, 0.04, 0.04], 1.0);
    let trix_sh: f32 = Develop::apply_film_emulation(&shadow, FilmStock::TriX400, 1.0)
        .get_pixel(8, 8)
        .0[0];
    let hp5_sh: f32 = Develop::apply_film_emulation(&shadow, FilmStock::IlfordHp5, 1.0)
        .get_pixel(8, 8)
        .0[0];
    assert!(
        hp5_sh > trix_sh,
        "HP5 should retain more open shadow latitude than Tri-X"
    );
}

#[test]
fn orton_glow_blooms_highlights_and_scales_with_strength_and_contrast() {
    let mut img: Rgba32FImage = solid(48, 48, [0.08, 0.08, 0.08], 1.0);
    for y in 20..28 {
        for x in 20..28 {
            img.put_pixel(x, y, Rgba([1.2, 1.0, 0.8, 1.0]));
        }
    }
    let noop: Rgba32FImage = Develop::orton_glow(&img, 6, 0.0, 0.5);
    assert_eq!(noop.as_raw(), img.as_raw());
    let soft: Rgba32FImage = Develop::orton_glow(&img, 6, 0.4, 0.3);
    let strong: Rgba32FImage = Develop::orton_glow(&img, 6, 1.0, 0.8);
    let halo_orig: f32 = img.get_pixel(30, 24).0[0];
    let halo_soft: f32 = soft.get_pixel(30, 24).0[0];
    let halo_strong: f32 = strong.get_pixel(30, 24).0[0];
    assert!(
        halo_strong > halo_soft && halo_soft > halo_orig + 0.02,
        "expected monotonic bloom: orig={halo_orig} soft={halo_soft} strong={halo_strong}"
    );
    assert!(strong.as_raw().iter().all(|v: &f32| v.is_finite()));
}

#[test]
fn tilt_shift_blur_preserves_focus_band_blurs_exterior_and_boosts_bokeh() {
    let mut img: Rgba32FImage = Rgba32FImage::new(64, 64);
    for y in 0..64_u32 {
        for x in 0..64_u32 {
            let chk: f32 = if (x + y).is_multiple_of(2) {
                0.85
            } else {
                0.15
            };
            img.put_pixel(x, y, Rgba([chk, chk, chk, 1.0]));
        }
    }
    let out: Rgba32FImage = Develop::tilt_shift_blur(&img, 0.5, 0.25, 0.2, 6, 0.0);
    for x in 10..54 {
        assert_eq!(out.get_pixel(x, 32).0, img.get_pixel(x, 32).0);
    }
    let top_diff: f32 = (out.get_pixel(32, 4).0[0] - out.get_pixel(33, 4).0[0]).abs();
    let mid_diff: f32 = (out.get_pixel(32, 32).0[0] - out.get_pixel(33, 32).0[0]).abs();
    assert!(
        mid_diff > 0.65 && top_diff < 0.15,
        "expected sharp center ({mid_diff}) and blurred exterior ({top_diff})"
    );
    let mut lights: Rgba32FImage = solid(64, 64, [0.05, 0.05, 0.05], 1.0);
    lights.put_pixel(32, 6, Rgba([2.5, 2.5, 2.5, 1.0]));
    let no_bokeh: Rgba32FImage = Develop::tilt_shift_blur(&lights, 0.5, 0.2, 0.15, 5, 0.0);
    let boosted: Rgba32FImage = Develop::tilt_shift_blur(&lights, 0.5, 0.2, 0.15, 5, 0.9);
    assert!(boosted.get_pixel(33, 6).0[0] > no_bokeh.get_pixel(33, 6).0[0]);
}

#[test]
fn bw_channel_mixer_filters_six_hues_preserves_grays_and_applies_split_toning() {
    let mut img: Rgba32FImage = Rgba32FImage::new(4, 1);
    img.put_pixel(0, 0, Rgba([0.8, 0.1, 0.1, 1.0]));
    img.put_pixel(1, 0, Rgba([0.1, 0.1, 0.8, 1.0]));
    img.put_pixel(2, 0, Rgba([0.4, 0.4, 0.4, 1.0]));
    img.put_pixel(3, 0, Rgba([0.1, 0.8, 0.1, 1.0]));
    let red_filter: Rgba32FImage =
        Develop::bw_channel_mixer(&img, [0.9, 0.0, 0.0, 0.0, -0.8, 0.0], 0.0, 0.0);
    let r_out: [f32; 4] = red_filter.get_pixel(0, 0).0;
    let b_out: [f32; 4] = red_filter.get_pixel(1, 0).0;
    let gray_out: [f32; 4] = red_filter.get_pixel(2, 0).0;
    close(r_out[0], r_out[1], 1.0e-5);
    close(b_out[0], b_out[2], 1.0e-5);
    assert!(r_out[0] > b_out[0] * 3.0);
    close(gray_out[0], 0.4, 1.0e-4);
    let sepia: Rgba32FImage = Develop::bw_channel_mixer(&img, [0.0; 6], 35.0, 0.7);
    let sp: [f32; 4] = sepia.get_pixel(2, 0).0;
    assert!(
        sp[0] > sp[2] + 0.04,
        "warm sepia toning should shift red above blue: {:?}",
        sp
    );
}

#[test]
fn release_bench_4k_fused_pipeline_beats_chained_passes() {
    let _bench_guard: MutexGuard<'_, ()> = BENCH_LOCK
        .lock()
        .unwrap_or_else(|e: PoisonError<MutexGuard<'_, ()>>| e.into_inner());
    if cfg!(debug_assertions) {
        let tiny: Rgba32FImage = solid(16, 16, [0.3, 0.4, 0.5], 1.0);
        let out: Rgba32FImage = Develop::develop_and_grade_fused(
            &tiny,
            &Adjustments::default(),
            &CameraCalibration::default(),
            &ParametricCurve::default(),
            &ColorGrade::default(),
            None,
        );
        assert_eq!(out.dimensions(), (16, 16));
        return;
    }
    let img_4k: Rgba32FImage = Rgba32FImage::from_fn(3840, 2160, |x: u32, y: u32| {
        let r: f32 = ((x % 256) as f32 / 255.0) * 0.8 + 0.05;
        let g: f32 = ((y % 256) as f32 / 255.0) * 0.8 + 0.05;
        Rgba([r, g, 0.5 * (r + g), 1.0])
    });
    let mut adj: Adjustments = Adjustments::default();
    adj.set_exposure(0.3)
        .set_temperature(0.2)
        .set_highlights(-0.2)
        .set_shadows(0.25)
        .set_vibrance(0.2);
    let mut cal: CameraCalibration = CameraCalibration::default();
    cal.set_red_hue(0.15).set_blue_saturation(0.2);
    let mut curve: ParametricCurve = ParametricCurve::default();
    curve.set_highlights(-0.15).set_shadows(0.2);
    let mut grade: ColorGrade = ColorGrade::default();
    grade.set_tone_map(ToneMapOperator::Aces);
    let lut33: CubeLut = CubeLut::identity(33).unwrap();
    let _warm: Rgba32FImage = black_box(Develop::develop_and_grade_fused(
        black_box(&img_4k),
        &adj,
        &cal,
        &curve,
        &grade,
        Some((&lut33, 1.0)),
    ));
    let t_chain: Instant = Instant::now();
    let s1: Rgba32FImage = Develop::develop(black_box(&img_4k), &adj);
    let t1: f64 = t_chain.elapsed().as_secs_f64() * 1000.0;
    let s2: Rgba32FImage = Develop::apply_camera_calibration(&s1, &cal);
    let t2: f64 = t_chain.elapsed().as_secs_f64() * 1000.0;
    let s3: Rgba32FImage = Develop::apply_tone_curve(&s2, &curve);
    let t3: f64 = t_chain.elapsed().as_secs_f64() * 1000.0;
    let s4: Rgba32FImage = Develop::color_grade(&s3, &grade);
    let t4: f64 = t_chain.elapsed().as_secs_f64() * 1000.0;
    let chained: Rgba32FImage = black_box(Develop::apply_lut(&s4, &lut33, 1.0));
    let chained_ms: f64 = t_chain.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(chained.dimensions(), (3840, 2160));
    drop(s1);
    drop(s2);
    drop(s3);
    drop(s4);
    let t_fused: Instant = Instant::now();
    let fused: Rgba32FImage = black_box(Develop::develop_and_grade_fused(
        black_box(&img_4k),
        &adj,
        &cal,
        &curve,
        &grade,
        Some((&lut33, 1.0)),
    ));
    let fused_ms: f64 = t_fused.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(fused.dimensions(), (3840, 2160));
    let speedup: f64 = chained_ms / fused_ms.max(0.001);
    println!(
        "BENCH W3 4K FUSED: stages=({t1:.1},{:.1},{:.1},{:.1},{:.1}) chained={chained_ms:.2}ms fused={fused_ms:.2}ms speedup={speedup:.2}x",
        t2 - t1,
        t3 - t2,
        t4 - t3,
        chained_ms - t4
    );
    assert!(
        speedup >= 2.5,
        "expected fused 4K pipeline >= 2.5x faster than chained ({chained_ms:.2}ms vs {fused_ms:.2}ms)"
    );
}
