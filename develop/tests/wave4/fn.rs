use super::*;

#[test]
fn bake_lut_3d_and_export_cube_lut_roundtrip_and_match_pipeline() {
    let mut adj: Adjustments = Adjustments::default();
    adj.set_exposure(0.25)
        .set_temperature(0.18)
        .set_highlights(-0.2)
        .set_shadows(0.2)
        .set_vibrance(0.15);
    let mut cal: CameraCalibration = CameraCalibration::default();
    cal.set_shadow_tint(0.12)
        .set_red_hue(0.15)
        .set_blue_saturation(0.2);
    let mut curve: ParametricCurve = ParametricCurve::default();
    curve.set_highlights(-0.15).set_shadows(0.2);
    let mut hsl: HslMixer = HslMixer::default();
    hsl.set_saturation([0.15, 0.0, -0.1, 0.0, 0.1, 0.15, 0.0, 0.0]);
    let mut sh_w: ColorWheel = ColorWheel::default();
    sh_w.set_hue_deg(210.0).set_saturation(0.2);
    let mut wheels: ColorWheels = ColorWheels::default();
    wheels.set_shadows(sh_w);
    let mut grade: ColorGrade = ColorGrade::default();
    grade
        .set_hsl(hsl)
        .set_wheels(wheels)
        .set_tone_map(ToneMapOperator::Aces);
    assert!(Develop::bake_lut_3d(&adj, &cal, &curve, &grade, None, 0).is_err());
    assert!(Develop::bake_lut_3d(&adj, &cal, &curve, &grade, None, 1).is_err());
    assert!(Develop::bake_lut_3d(&adj, &cal, &curve, &grade, None, 66).is_err());
    let lut17: CubeLut =
        Develop::bake_lut_3d(&adj, &cal, &curve, &grade, None, 17).expect("17^3 bake");
    assert_eq!(lut17.get_size(), 17);
    assert!(!lut17.get_is_1d());
    let lut33: CubeLut =
        Develop::bake_lut_3d(&adj, &cal, &curve, &grade, None, 33).expect("33^3 bake");
    assert_eq!(lut33.get_size(), 33);
    let lut65: CubeLut =
        Develop::bake_lut_3d(&adj, &cal, &curve, &grade, None, 65).expect("65^3 bake");
    assert_eq!(lut65.get_size(), 65);
    let cube_text: String = Develop::export_cube_lut(&lut33, "Studio \"Look\"\nInjected\r");
    assert!(cube_text.contains("TITLE \"Studio Look Injected\""));
    assert!(cube_text.contains("LUT_3D_SIZE 33"));
    let parsed: CubeLut = CubeLut::parse_cube(&cube_text).expect("roundtrip parse_cube");
    assert_eq!(parsed.get_size(), 33);
    assert!(!parsed.get_is_1d());
    let mut max_tbl_err: f32 = 0.0;
    for (a, b) in lut33.get_table().iter().zip(parsed.get_table().iter()) {
        for c in 0..3 {
            max_tbl_err = max_tbl_err.max((a[c] - b[c]).abs());
        }
    }
    assert!(
        max_tbl_err < 2.0e-5,
        "exported cube table drifted by {max_tbl_err}"
    );
    let ramp: Rgba32FImage = Rgba32FImage::from_fn(48, 32, |x: u32, y: u32| {
        let r: f32 = (x as f32 / 47.0) * 0.92 + 0.02;
        let g: f32 = (y as f32 / 31.0) * 0.90 + 0.03;
        let b: f32 = ((x + y) as f32 / 78.0) * 0.88 + 0.04;
        Rgba([r, g, b, 1.0])
    });
    let fused_ref: Rgba32FImage =
        Develop::develop_and_grade_fused(&ramp, &adj, &cal, &curve, &grade, None);
    let applied: Rgba32FImage = Develop::apply_lut(&ramp, &parsed, 1.0);
    let mut max_px_err: f32 = 0.0;
    for y in 0..32 {
        for x in 0..48 {
            let p0: [f32; 4] = fused_ref.get_pixel(x, y).0;
            let p1: [f32; 4] = applied.get_pixel(x, y).0;
            for c in 0..3 {
                max_px_err = max_px_err.max((p0[c] - p1[c]).abs());
            }
        }
    }
    assert!(
        max_px_err < 0.015,
        "baked 33^3 LUT vs fused pipeline diverged by {max_px_err}"
    );
    let lut_film: CubeLut = Develop::bake_lut_3d(
        &Adjustments::default(),
        &CameraCalibration::default(),
        &ParametricCurve::default(),
        &ColorGrade::default(),
        Some((FilmStock::TriX400, 1.0)),
        17,
    )
    .expect("film bake");
    let film_out: Rgba32FImage = Develop::apply_lut(&ramp, &lut_film, 1.0);
    let sample_bw: [f32; 4] = film_out.get_pixel(30, 10).0;
    close(sample_bw[0], sample_bw[1], 2.0e-3);
    close(sample_bw[1], sample_bw[2], 2.0e-3);
    let lut_1d: CubeLut = CubeLut::identity_1d(17).unwrap();
    let txt_1d: String = Develop::export_cube_lut(&lut_1d, "Id1D");
    let parsed_1d: CubeLut = CubeLut::parse_cube(&txt_1d).expect("1d roundtrip");
    assert!(parsed_1d.get_is_1d());
    assert_eq!(parsed_1d.get_size(), 17);
    let shaped: CubeLut = CubeLut::identity(4)
        .unwrap()
        .with_shaper(vec![[0.0; 3], [0.25; 3], [1.0; 3]])
        .unwrap();
    let txt_sh: String = Develop::export_cube_lut(&shaped, "Shaped");
    let parsed_sh: CubeLut = CubeLut::parse_cube(&txt_sh).expect("shaper roundtrip");
    assert_eq!(parsed_sh.get_size(), 4);
    assert_eq!(parsed_sh.get_shaper_1d().len(), 3);
    let hdr_cube: CubeLut = CubeLut::parse_cube(
        "LUT_3D_SIZE 2\nDOMAIN_MIN 0 0 0\nDOMAIN_MAX 4 4 4\n0 0 0\n2 0 0\n0 2 0\n2 2 0\n0 0 2\n2 0 2\n0 2 2\n2 2 2\n",
    )
    .unwrap();
    let txt_hdr: String = Develop::export_cube_lut(&hdr_cube, "Hdr");
    let parsed_hdr: CubeLut = CubeLut::parse_cube(&txt_hdr).expect("hdr roundtrip");
    assert!(parsed_hdr.is_hdr_domain());
    close(parsed_hdr.get_domain_max()[0], 4.0, 1.0e-5);
}

#[test]
fn lens_blur_bokeh_polygonal_aperture_depth_focus_and_specular_bloom() {
    let checker: Rgba32FImage = Rgba32FImage::from_fn(64, 64, |x: u32, y: u32| {
        let v: f32 = if ((x / 2) + (y / 2)).is_multiple_of(2) {
            0.85
        } else {
            0.10
        };
        Rgba([v, v * 0.9, v * 0.8, 1.0])
    });
    let zero_r: Rgba32FImage = Develop::lens_blur_bokeh(&checker, None, 0.5, 0, 6, 0.5);
    assert_eq!(zero_r.as_raw(), checker.as_raw());
    let mut point_light: Rgba32FImage = solid(65, 65, [0.02, 0.02, 0.02], 1.0);
    point_light.put_pixel(32, 32, Rgba([6.0, 5.5, 5.0, 1.0]));
    let hex_low: Rgba32FImage = Develop::lens_blur_bokeh(&point_light, None, 0.5, 10, 6, 0.0);
    let hex_hi: Rgba32FImage = Develop::lens_blur_bokeh(&point_light, None, 0.5, 10, 6, 0.95);
    let mut energy_low: f32 = 0.0;
    let mut energy_hi: f32 = 0.0;
    for y in 20..=44 {
        for x in 20..=44 {
            energy_low += hex_low.get_pixel(x, y).0[0];
            energy_hi += hex_hi.get_pixel(x, y).0[0];
        }
    }
    assert!(
        energy_hi > energy_low * 1.4,
        "specular boost should bloom bright bokeh: low={energy_low} hi={energy_hi}"
    );
    let vertex_sample: f32 = hex_hi.get_pixel(42, 32).0[0];
    let edge_mid_sample: f32 = hex_hi.get_pixel(32, 42).0[0];
    assert!(
        vertex_sample > edge_mid_sample + 0.01,
        "6-blade hexagon vertex at +x ({vertex_sample}) should extend further than flat face at +y ({edge_mid_sample})"
    );
    let mut depth: Vec<f32> = vec![0.5; 64 * 64];
    for y in 0..64 {
        for x in 32..64 {
            depth[y * 64 + x] = 1.0;
        }
    }
    let dof: Rgba32FImage = Develop::lens_blur_bokeh(&checker, Some(&depth), 0.5, 6, 6, 0.0);
    let mut left_max_err: f32 = 0.0;
    for y in 0..64 {
        for x in 0..32 {
            let a: [f32; 4] = dof.get_pixel(x, y).0;
            let b: [f32; 4] = checker.get_pixel(x, y).0;
            for c in 0..4 {
                left_max_err = left_max_err.max((a[c] - b[c]).abs());
            }
        }
    }
    assert!(
        left_max_err < 1.0e-5,
        "in-focus depth plane must stay strictly sharp, err={left_max_err}"
    );
    let mut right_contrast_src: f32 = 0.0;
    let mut right_contrast_dof: f32 = 0.0;
    for y in 8..56 {
        for x in 40..56 {
            right_contrast_src += (checker.get_pixel(x, y).0[0] - 0.475).abs();
            right_contrast_dof += (dof.get_pixel(x, y).0[0] - 0.475).abs();
        }
    }
    assert!(
        right_contrast_dof < right_contrast_src * 0.45,
        "out-of-focus background should blur strongly: src={right_contrast_src} dof={right_contrast_dof}"
    );
}

#[test]
fn frequency_separation_retouch_smooths_skin_blotches_preserves_pores_edges_and_non_skin() {
    let portrait: Rgba32FImage = Rgba32FImage::from_fn(64, 64, |x: u32, y: u32| {
        if x < 40 && y < 44 {
            let blotch: f32 = if ((x / 8) + (y / 8)).is_multiple_of(2) {
                0.08
            } else {
                -0.08
            };
            let pore: f32 = if (x + y).is_multiple_of(2) {
                0.025
            } else {
                -0.025
            };
            Rgba([
                0.55 + blotch + pore,
                0.35 + blotch * 0.7 + pore,
                0.23 + blotch * 0.5 + pore,
                1.0,
            ])
        } else if x >= 40 && y < 44 {
            Rgba([0.03, 0.03, 0.03, 1.0])
        } else {
            let fold: f32 = if ((x / 8) + (y / 8)).is_multiple_of(2) {
                0.08
            } else {
                -0.08
            };
            Rgba([0.06, 0.14 + fold * 0.3, 0.65 + fold, 1.0])
        }
    });
    let noop_s: Rgba32FImage = Develop::frequency_separation_retouch(&portrait, 4, 0.0, 1.0, 0.0);
    assert_eq!(noop_s.as_raw(), portrait.as_raw());
    let noop_r: Rgba32FImage = Develop::frequency_separation_retouch(&portrait, 0, 0.8, 1.0, 0.0);
    assert_eq!(noop_r.as_raw(), portrait.as_raw());
    let keep_tex: Rgba32FImage = Develop::frequency_separation_retouch(&portrait, 5, 0.9, 1.0, 1.0);
    let soft_tex: Rgba32FImage = Develop::frequency_separation_retouch(&portrait, 5, 0.9, 0.0, 1.0);
    let uniform_retouch: Rgba32FImage =
        Develop::frequency_separation_retouch(&portrait, 5, 0.9, 1.0, 0.0);
    let measure_blotch: fn(&Rgba32FImage) -> f32 = |im: &Rgba32FImage| {
        let mut sum_hi: f32 = 0.0;
        let mut sum_lo: f32 = 0.0;
        let mut n_hi: f32 = 0.0;
        let mut n_lo: f32 = 0.0;
        for y in 8..32 {
            for x in 8..32 {
                let v: f32 = im.get_pixel(x, y).0[0];
                if ((x / 8) + (y / 8)).is_multiple_of(2) {
                    sum_hi += v;
                    n_hi += 1.0;
                } else {
                    sum_lo += v;
                    n_lo += 1.0;
                }
            }
        }
        (sum_hi / n_hi - sum_lo / n_lo).abs()
    };
    let measure_pore: fn(&Rgba32FImage) -> f32 = |im: &Rgba32FImage| {
        let mut diff_sum: f32 = 0.0;
        let mut cnt: f32 = 0.0;
        for y in 10..30 {
            for x in 10..30 {
                let v0: f32 = im.get_pixel(x, y).0[0];
                let v1: f32 = im.get_pixel(x + 1, y).0[0];
                diff_sum += (v0 - v1).abs();
                cnt += 1.0;
            }
        }
        diff_sum / cnt
    };
    let src_blotch: f32 = measure_blotch(&portrait);
    let ret_blotch: f32 = measure_blotch(&keep_tex);
    assert!(
        ret_blotch < src_blotch * 0.72,
        "low-frequency skin blotches should smooth: src={src_blotch} ret={ret_blotch}"
    );
    let src_pore: f32 = measure_pore(&portrait);
    let keep_pore: f32 = measure_pore(&keep_tex);
    let soft_pore: f32 = measure_pore(&soft_tex);
    assert!(
        keep_pore > src_pore * 0.65 && keep_pore > soft_pore * 1.4,
        "texture_preserve should retain fine skin pores: src={src_pore} keep={keep_pore} soft={soft_pore}"
    );
    let eye_px: [f32; 4] = keep_tex.get_pixel(44, 20).0;
    assert!(
        eye_px[0] < 0.08,
        "dark eye edge must remain free of bright skin halo bleed: {:?}",
        eye_px
    );
    let mut blue_diff_prot: f32 = 0.0;
    let mut blue_diff_unif: f32 = 0.0;
    for y in 48..60 {
        for x in 8..32 {
            blue_diff_prot += (keep_tex.get_pixel(x, y).0[2] - portrait.get_pixel(x, y).0[2]).abs();
            blue_diff_unif +=
                (uniform_retouch.get_pixel(x, y).0[2] - portrait.get_pixel(x, y).0[2]).abs();
        }
    }
    assert!(
        blue_diff_prot < blue_diff_unif * 0.35,
        "skin_protect should shield non-skin blue garment: prot={blue_diff_prot} unif={blue_diff_unif}"
    );
}

#[test]
fn wave4_fuzz_and_extreme_hdr_1e38_hardening() {
    let shapes: [(u32, u32); 5] = [(0, 0), (1, 1), (2, 2), (1, 64), (64, 1)];
    let patterns: [[f32; 4]; 9] = [
        [0.25, 0.35, 0.45, 1.0],
        [f32::NAN, 0.3, 0.4, 1.0],
        [0.3, f32::INFINITY, 0.4, 1.0],
        [0.3, 0.4, f32::NEG_INFINITY, 1.0],
        [1.0e6, 5.0e5, 2.5e5, 1.0],
        [1.0e38, 1.0e38, 1.0e38, 1.0],
        [-2.0, 0.5, 1.5, 1.0],
        [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ];
    let mut adj: Adjustments = Adjustments::default();
    adj.set_exposure(0.5)
        .set_temperature(0.2)
        .set_highlights(-0.3)
        .set_shadows(0.3)
        .set_vibrance(0.2);
    let baked: CubeLut = Develop::bake_lut_3d(
        &adj,
        &CameraCalibration::default(),
        &ParametricCurve::default(),
        &ColorGrade::default(),
        Some((FilmStock::Portra400, f32::NAN)),
        17,
    )
    .expect("nan strength film bake");
    let cube_txt: String = Develop::export_cube_lut(&baked, "Fuzz\n\"Test\"");
    assert!(CubeLut::parse_cube(&cube_txt).is_ok());
    for (w, h) in shapes {
        let mut img: Rgba32FImage = Rgba32FImage::new(w, h);
        for y in 0..h {
            for x in 0..w {
                let idx: usize = ((y * w + x) as usize) % patterns.len();
                img.put_pixel(x, y, Rgba(patterns[idx]));
            }
        }
        let n: usize = w as usize * h as usize;
        let bad_depth: Vec<f32> = (0..n)
            .map(|i: usize| match i % 4 {
                0 => f32::NAN,
                1 => f32::INFINITY,
                2 => -5.0,
                _ => 0.8,
            })
            .collect();
        let b1: Rgba32FImage =
            Develop::lens_blur_bokeh(&img, Some(&bad_depth), f32::NAN, 4, 0, f32::INFINITY);
        assert!(b1.as_raw().iter().all(|v: &f32| v.is_finite()));
        let b2: Rgba32FImage = Develop::lens_blur_bokeh(&img, Some(&[0.5]), 0.5, 0, 99, -1.0);
        assert!(b2.as_raw().iter().all(|v: &f32| v.is_finite()));
        let fs1: Rgba32FImage =
            Develop::frequency_separation_retouch(&img, 4, f32::NAN, f32::INFINITY, -2.0);
        assert!(fs1.as_raw().iter().all(|v: &f32| v.is_finite()));
        let fs2: Rgba32FImage = Develop::frequency_separation_retouch(&img, 3, 0.8, 0.7, 0.6);
        assert!(fs2.as_raw().iter().all(|v: &f32| v.is_finite()));
        let lut_out: Rgba32FImage = Develop::apply_lut(&img, &baked, 0.8);
        assert!(lut_out.as_raw().iter().all(|v: &f32| v.is_finite()));
        let _sc: ImageScopes = Develop::compute_scopes(&img, 64, 32, 32);
    }
    let hdr_big: Rgba32FImage = solid(256, 256, [1.0e38, 1.0e38, 1.0e38], 1.0);
    let dev_hdr: Rgba32FImage = Develop::develop(&hdr_big, &adj);
    assert!(dev_hdr.as_raw().iter().all(|v: &f32| v.is_finite()));
    let lut33: CubeLut = CubeLut::identity(33).unwrap();
    let lut_hdr: Rgba32FImage = Develop::apply_lut(&hdr_big, &lut33, 1.0);
    assert!(lut_hdr.as_raw().iter().all(|v: &f32| v.is_finite()));
    let sc_hdr: ImageScopes = Develop::compute_scopes(&hdr_big, 256, 128, 128);
    assert_eq!(sc_hdr.get_linear_range().get_visible(), 65_536);
}

#[test]
fn release_bench_wave4_4k_hot_paths() {
    let _bench_guard: MutexGuard<'_, ()> = BENCH_LOCK
        .lock()
        .unwrap_or_else(|e: PoisonError<MutexGuard<'_, ()>>| e.into_inner());
    let lut33: CubeLut = CubeLut::identity(33).unwrap();
    let mut adj: Adjustments = Adjustments::default();
    adj.set_exposure(0.35)
        .set_temperature(0.20)
        .set_tint(-0.10)
        .set_highlights(-0.25)
        .set_shadows(0.30)
        .set_vibrance(0.20);
    if cfg!(debug_assertions) {
        let tiny: Rgba32FImage = solid(16, 16, [0.3, 0.4, 0.5], 1.0);
        assert_eq!(
            Develop::apply_lut(&tiny, &lut33, 1.0).dimensions(),
            (16, 16)
        );
        assert_eq!(Develop::develop(&tiny, &adj).dimensions(), (16, 16));
        assert_eq!(
            Develop::compute_scopes(&tiny, 64, 32, 32)
                .get_linear_range()
                .get_visible(),
            256
        );
        return;
    }
    let img_4k: Rgba32FImage = Rgba32FImage::from_fn(3840, 2160, |x: u32, y: u32| {
        let r: f32 = ((x % 256) as f32 / 255.0) * 0.8 + 0.05;
        let g: f32 = ((y % 256) as f32 / 255.0) * 0.8 + 0.05;
        Rgba([r, g, 0.5 * (r + g), 1.0])
    });
    let _w1: Rgba32FImage = black_box(Develop::apply_lut(black_box(&img_4k), &lut33, 1.0));
    let mut lut_ms: f64 = f64::INFINITY;
    for _ in 0..3 {
        let t: Instant = Instant::now();
        let o: Rgba32FImage = black_box(Develop::apply_lut(black_box(&img_4k), &lut33, 1.0));
        lut_ms = lut_ms.min(t.elapsed().as_secs_f64() * 1000.0);
        assert_eq!(o.dimensions(), (3840, 2160));
    }
    let _w2: ImageScopes = black_box(Develop::compute_scopes(black_box(&img_4k), 256, 128, 128));
    let mut scopes_ms: f64 = f64::INFINITY;
    for _ in 0..3 {
        let t: Instant = Instant::now();
        let sc: ImageScopes = black_box(Develop::compute_scopes(black_box(&img_4k), 256, 128, 128));
        scopes_ms = scopes_ms.min(t.elapsed().as_secs_f64() * 1000.0);
        assert_eq!(sc.get_linear_range().get_visible(), 3840 * 2160);
    }
    let _w3: Rgba32FImage = black_box(Develop::develop(black_box(&img_4k), &adj));
    let mut dev_ms: f64 = f64::INFINITY;
    for _ in 0..3 {
        let t: Instant = Instant::now();
        let d: Rgba32FImage = black_box(Develop::develop(black_box(&img_4k), &adj));
        dev_ms = dev_ms.min(t.elapsed().as_secs_f64() * 1000.0);
        assert_eq!(d.dimensions(), (3840, 2160));
    }
    println!(
        "BENCH W4 4K: apply_lut_33={lut_ms:.2}ms scopes={scopes_ms:.2}ms develop_global={dev_ms:.2}ms"
    );
}

#[test]
fn compute_scopes_fast128_matches_standard_hue_and_excludes_nonfinite_alpha() {
    let multi_hue: Rgba32FImage = Rgba32FImage::from_fn(300, 240, |x: u32, y: u32| {
        let fx: f32 = x as f32 / 299.0;
        let fy: f32 = y as f32 / 239.0;
        let r: f32 = (0.1 + 0.8 * fx * (1.0 - 0.5 * fy)).clamp(0.0, 1.0);
        let g: f32 = (0.08 + 0.75 * fy * (1.0 - 0.6 * fx)).clamp(0.0, 1.0);
        let b: f32 = (0.15 + 0.8 * (1.0 - fx) * (0.4 + 0.6 * fy)).clamp(0.0, 1.0);
        Rgba([r, g, b, 1.0])
    });
    let sc_fast: ImageScopes = Develop::compute_scopes(&multi_hue, 256, 128, 128);
    let sc_std: ImageScopes = Develop::compute_scopes(&multi_hue, 256, 128, 64);
    assert_eq!(sc_fast.get_histograms(), sc_std.get_histograms());
    assert_eq!(sc_fast.get_waveform(), sc_std.get_waveform());
    let hue_fast: f32 = sc_fast.get_dominant_hue_deg();
    let hue_std: f32 = sc_std.get_dominant_hue_deg();
    let mut hue_diff: f32 = (hue_fast - hue_std).abs();
    if hue_diff > 180.0 {
        hue_diff = 360.0 - hue_diff;
    }
    assert!(
        hue_diff < 2.0,
        "Fast128 dominant hue drifted from standard path: fast={hue_fast} std={hue_std} diff={hue_diff}"
    );
    close(sc_fast.get_mean_chroma(), sc_std.get_mean_chroma(), 0.01);
    let balanced: Rgba32FImage = Rgba32FImage::from_fn(256, 256, |x: u32, _y: u32| {
        if x < 120 {
            Rgba([0.7, 0.2, 0.2, 1.0])
        } else {
            Rgba([0.2, 0.7, 0.7, 1.0])
        }
    });
    let bal_fast: ImageScopes = Develop::compute_scopes(&balanced, 256, 128, 128);
    let bal_std: ImageScopes = Develop::compute_scopes(&balanced, 256, 128, 64);
    let mut bal_diff: f32 =
        (bal_fast.get_dominant_hue_deg() - bal_std.get_dominant_hue_deg()).abs();
    if bal_diff > 180.0 {
        bal_diff = 360.0 - bal_diff;
    }
    assert!(
        bal_diff < 2.0,
        "balanced complementary hues drifted: fast={} std={}",
        bal_fast.get_dominant_hue_deg(),
        bal_std.get_dominant_hue_deg()
    );
    let neutral_big: Rgba32FImage = solid(256, 256, [0.3, 0.3, 0.3], 1.0);
    let neu_sc: ImageScopes = Develop::compute_scopes(&neutral_big, 256, 128, 128);
    close(neu_sc.get_mean_chroma(), 0.0, 1.0e-5);
    let mut alpha_img: Rgba32FImage = solid(256, 256, [0.25, 0.4, 0.55], 1.0);
    for i in 0..100_u32 {
        alpha_img.put_pixel(i, 0, Rgba([0.9, 0.1, 0.1, f32::NAN]));
        alpha_img.put_pixel(i, 1, Rgba([0.9, 0.1, 0.1, f32::INFINITY]));
        alpha_img.put_pixel(i, 2, Rgba([0.9, 0.1, 0.1, f32::NEG_INFINITY]));
        alpha_img.put_pixel(i, 3, Rgba([0.9, 0.1, 0.1, 0.0]));
    }
    let expected_vis: u64 = 256 * 256 - 400;
    let a_fast128: ImageScopes = Develop::compute_scopes(&alpha_img, 256, 128, 128);
    let a_std128: ImageScopes = Develop::compute_scopes(&alpha_img, 256, 128, 64);
    let a_stdgen: ImageScopes = Develop::compute_scopes(&alpha_img, 256, 129, 128);
    assert_eq!(a_fast128.get_linear_range().get_visible(), expected_vis);
    assert_eq!(a_std128.get_linear_range().get_visible(), expected_vis);
    assert_eq!(a_stdgen.get_linear_range().get_visible(), expected_vis);
    let mut alpha_small: Rgba32FImage = solid(64, 64, [0.25, 0.4, 0.55], 1.0);
    for i in 0..16_u32 {
        alpha_small.put_pixel(i, 0, Rgba([0.9, 0.1, 0.1, f32::NAN]));
        alpha_small.put_pixel(i, 1, Rgba([0.9, 0.1, 0.1, f32::INFINITY]));
    }
    let a_small128: ImageScopes = Develop::compute_scopes(&alpha_small, 256, 128, 128);
    assert_eq!(a_small128.get_linear_range().get_visible(), 64 * 64 - 32);
}
