use super::*;

#[test]
fn render_false_color_ire_maps_crushed_midgray_skin_and_clipped_zones() {
    let mut img: Rgba32FImage = Rgba32FImage::new(5, 1);
    img.put_pixel(0, 0, Rgba([0.0, 0.0, 0.0, 1.0]));
    img.put_pixel(1, 0, Rgba([0.18, 0.18, 0.18, 1.0]));
    img.put_pixel(2, 0, Rgba([0.27, 0.27, 0.27, 1.0]));
    img.put_pixel(3, 0, Rgba([1.2, 1.2, 1.2, 0.5]));
    img.put_pixel(4, 0, Rgba([0.5, 0.5, 0.5, 0.0]));
    let fc: Rgba32FImage = Develop::render_false_color_ire(&img);
    let crushed: [f32; 4] = fc.get_pixel(0, 0).0;
    let midgray: [f32; 4] = fc.get_pixel(1, 0).0;
    let skin: [f32; 4] = fc.get_pixel(2, 0).0;
    let clipped: [f32; 4] = fc.get_pixel(3, 0).0;
    let hidden: [f32; 4] = fc.get_pixel(4, 0).0;
    assert!(crushed[2] > crushed[1] && crushed[0] > 0.1);
    assert!(midgray[1] > midgray[0] * 2.0 && midgray[1] > midgray[2] * 2.0);
    assert!(skin[0] > 0.7 && skin[2] > 0.3 && skin[0] > skin[1]);
    assert!(clipped[0] > 0.9 && clipped[1] < 0.05 && clipped[2] < 0.05);
    assert_eq!(clipped[3], 0.5);
    assert_eq!(hidden, [0.5, 0.5, 0.5, 0.0]);
}

#[test]
fn render_zebra_stripes_only_pixels_at_or_above_threshold_ire() {
    let mut img: Rgba32FImage = Rgba32FImage::new(32, 16);
    for y in 0..16 {
        for x in 0..32 {
            let v: f32 = if x < 16 { 0.18 } else { 0.95 };
            img.put_pixel(x, y, Rgba([v, v, v, 1.0]));
        }
    }
    let zebra: Rgba32FImage = Develop::render_zebra(&img, 90.0);
    for y in 0..16 {
        for x in 0..16 {
            assert_eq!(zebra.get_pixel(x, y).0, [0.18, 0.18, 0.18, 1.0]);
        }
    }
    let mut bright_hits: u32 = 0;
    let mut dark_hits: u32 = 0;
    for y in 0..16 {
        for x in 16..32 {
            let px: [f32; 4] = zebra.get_pixel(x, y).0;
            if px[0] > 0.98 {
                bright_hits += 1;
            } else if px[0] < 0.1 {
                dark_hits += 1;
            }
        }
    }
    assert!(bright_hits > 60 && dark_hits > 60);
}

#[test]
fn render_focus_peaking_highlights_sharp_edges_and_preserves_flat_regions() {
    let mut img: Rgba32FImage = solid(32, 32, [0.25, 0.25, 0.25], 1.0);
    for y in 8..24 {
        for x in 16..24 {
            img.put_pixel(x, y, Rgba([0.9, 0.9, 0.9, 1.0]));
        }
    }
    let overlay: [f32; 3] = [1.0, 0.05, 0.05];
    let peak: Rgba32FImage = Develop::render_focus_peaking(&img, 0.2, overlay);
    assert_eq!(peak.get_pixel(2, 2).0, [0.25, 0.25, 0.25, 1.0]);
    let edge_px: [f32; 4] = peak.get_pixel(16, 16).0;
    assert!(
        edge_px[0] > edge_px[1] + 0.15,
        "expected red focus peaking on sharp edge, got {:?}",
        edge_px
    );
}

#[test]
fn render_gamut_warning_and_soft_proof_detect_and_clip_out_of_gamut_colors() {
    let mut img: Rgba32FImage = Rgba32FImage::new(3, 1);
    img.put_pixel(0, 0, Rgba([0.3, 0.4, 0.5, 1.0]));
    img.put_pixel(1, 0, Rgba([0.0, 0.85, 0.0, 1.0]));
    img.put_pixel(2, 0, Rgba([1.4, 0.2, 0.1, 1.0]));
    let warn_color: [f32; 3] = [1.0, 0.0, 0.85];
    let warned: Rgba32FImage = Develop::render_gamut_warning(
        &img,
        WorkingColorSpace::Rec2020,
        WorkingColorSpace::LinearSrgb,
        warn_color,
    );
    assert_eq!(warned.get_pixel(0, 0).0, [0.3, 0.4, 0.5, 1.0]);
    assert_eq!(warned.get_pixel(1, 0).0, [1.0, 0.0, 0.85, 1.0]);
    assert_eq!(warned.get_pixel(2, 0).0, [1.0, 0.0, 0.85, 1.0]);
    let proofed: Rgba32FImage = Develop::soft_proof(
        &img,
        WorkingColorSpace::Rec2020,
        WorkingColorSpace::LinearSrgb,
        0.0,
    );
    let in_gamut: [f32; 4] = proofed.get_pixel(0, 0).0;
    close(in_gamut[0], 0.3, 1.0e-4);
    close(in_gamut[1], 0.4, 1.0e-4);
    close(in_gamut[2], 0.5, 1.0e-4);
    let clipped_green: [f32; 4] = proofed.get_pixel(1, 0).0;
    assert!(
        clipped_green[0] > 0.05,
        "Rec2020 primary green soft-proofed to sRGB should desaturate: {:?}",
        clipped_green
    );
    let matte: Rgba32FImage = Develop::soft_proof(
        &solid(4, 4, [0.0, 0.0, 0.0], 1.0),
        WorkingColorSpace::LinearSrgb,
        WorkingColorSpace::LinearSrgb,
        0.04,
    );
    assert!(matte.get_pixel(0, 0).0[0] > 0.03);
}

#[test]
fn cube_lut_supports_1d_cube_3dl_hald_clut_and_hdr_domain_shaper() {
    let cube_1d_text: &str =
        "TITLE \"Invert1D\"\nLUT_1D_SIZE 3\n0.0 0.0 0.0\n0.7 0.5 0.3\n1.0 1.0 1.0\n";
    let lut_1d: CubeLut = CubeLut::parse_cube(cube_1d_text).unwrap();
    assert!(lut_1d.get_is_1d());
    assert_eq!(lut_1d.get_size(), 3);
    let eval_1d: [f32; 3] = lut_1d.evaluate([0.5, 0.5, 0.5]);
    close(eval_1d[0], 0.7, 1.0e-5);
    close(eval_1d[1], 0.5, 1.0e-5);
    close(eval_1d[2], 0.3, 1.0e-5);
    let id_1d: CubeLut = CubeLut::identity_1d(17).unwrap();
    assert!(id_1d.get_is_1d());
    let sample_img: Rgba32FImage = solid(8, 8, [0.35, 0.55, 0.75], 1.0);
    let mapped_1d: Rgba32FImage = Develop::apply_lut(&sample_img, &id_1d, 1.0);
    close(mapped_1d.get_pixel(0, 0).0[0], 0.35, 1.0e-3);
    let dl3_text: &str = "3DMESH\nMesh 2 12\n0 512 1023\n\
0 0 0\n0 0 2048\n0 0 4095\n\
0 2048 0\n0 2048 2048\n0 2048 4095\n\
0 4095 0\n0 4095 2048\n0 4095 4095\n\
2048 0 0\n2048 0 2048\n2048 0 4095\n\
2048 2048 0\n2048 2048 2048\n2048 2048 4095\n\
2048 4095 0\n2048 4095 2048\n2048 4095 4095\n\
4095 0 0\n4095 0 2048\n4095 0 4095\n\
4095 2048 0\n4095 2048 2048\n4095 2048 4095\n\
4095 4095 0\n4095 4095 2048\n4095 4095 4095\n";
    let lut_3dl: CubeLut = CubeLut::parse_3dl(dl3_text).unwrap();
    assert!(!lut_3dl.get_is_1d());
    assert_eq!(lut_3dl.get_size(), 3);
    let eval_red: [f32; 3] = lut_3dl.evaluate([1.0, 0.0, 0.0]);
    close(eval_red[0], 1.0, 1.0e-3);
    close(eval_red[2], 0.0, 1.0e-3);
    let eval_blue: [f32; 3] = lut_3dl.evaluate([0.0, 0.0, 1.0]);
    close(eval_blue[0], 0.0, 1.0e-3);
    close(eval_blue[2], 1.0, 1.0e-3);
    let hald_id: Rgba32FImage = CubeLut::identity_hald_clut(4).unwrap();
    assert_eq!(hald_id.dimensions(), (64, 64));
    let mut warm_adj: Adjustments = Adjustments::default();
    warm_adj.set_temperature(0.45).set_exposure(0.3);
    let graded_hald: Rgba32FImage = Develop::develop(&hald_id, &warm_adj);
    let hald_lut: CubeLut = CubeLut::from_hald_clut(&graded_hald).unwrap();
    assert_eq!(hald_lut.get_size(), 16);
    let direct: Rgba32FImage = Develop::develop(&sample_img, &warm_adj);
    let via_hald: Rgba32FImage = Develop::apply_lut(&sample_img, &hald_lut, 1.0);
    for c in 0..3 {
        close(
            via_hald.get_pixel(0, 0).0[c],
            direct.get_pixel(0, 0).0[c],
            0.025,
        );
    }
    assert!(CubeLut::from_hald_clut(&solid(10, 10, [0.5; 3], 1.0)).is_err());
    let hdr_cube_text: &str = "TITLE \"HdrGain\"\nLUT_3D_SIZE 2\nDOMAIN_MIN 0.0 0.0 0.0\nDOMAIN_MAX 4.0 4.0 4.0\n\
0.0 0.0 0.0\n2.0 0.0 0.0\n0.0 2.0 0.0\n2.0 2.0 0.0\n\
0.0 0.0 2.0\n2.0 0.0 2.0\n0.0 2.0 2.0\n2.0 2.0 2.0\n";
    let hdr_lut: CubeLut = CubeLut::parse_cube(hdr_cube_text).unwrap();
    let hdr_img: Rgba32FImage = solid(4, 4, [3.0, 2.0, 1.0], 1.0);
    let hdr_out: Rgba32FImage = Develop::apply_lut(&hdr_img, &hdr_lut, 1.0);
    close(hdr_out.get_pixel(0, 0).0[0], 1.5, 1.0e-3);
    close(hdr_out.get_pixel(0, 0).0[1], 1.0, 1.0e-3);
    close(hdr_out.get_pixel(0, 0).0[2], 0.5, 1.0e-3);
    let shaped: CubeLut = CubeLut::identity(4)
        .unwrap()
        .with_shaper(vec![[0.0; 3], [0.25; 3], [1.0; 3]])
        .unwrap();
    let sh_eval: [f32; 3] = shaped.evaluate([0.5, 0.5, 0.5]);
    close(sh_eval[0], 0.25, 1.0e-3);
}

#[test]
fn hdr_lut_and_focus_peaking_sanitize_nonfinite_inputs() {
    let hdr_cube_text: &str = "TITLE \"HdrGain\"\nLUT_3D_SIZE 2\nDOMAIN_MIN 0.0 0.0 0.0\nDOMAIN_MAX 4.0 4.0 4.0\n\
0.0 0.0 0.0\n2.0 0.0 0.0\n0.0 2.0 0.0\n2.0 2.0 0.0\n\
0.0 0.0 2.0\n2.0 0.0 2.0\n0.0 2.0 2.0\n2.0 2.0 2.0\n";
    let hdr_lut: CubeLut = CubeLut::parse_cube(hdr_cube_text).unwrap();
    let eval_nan: [f32; 3] = hdr_lut.evaluate([f32::NAN, 2.0, 1.0]);
    assert!(eval_nan.iter().all(|v: &f32| v.is_finite()));
    close(eval_nan[1], 1.0, 1.0e-4);
    close(eval_nan[2], 0.5, 1.0e-4);
    let mut img: Rgba32FImage = solid(16, 16, [0.4, 0.4, 0.4], 1.0);
    img.put_pixel(4, 4, Rgba([f32::NAN, 0.4, 0.5, 1.0]));
    img.put_pixel(8, 8, Rgba([f32::INFINITY, f32::NEG_INFINITY, 0.5, 1.0]));
    let lut_full: Rgba32FImage = Develop::apply_lut(&img, &hdr_lut, 1.0);
    assert!(lut_full.as_raw().iter().all(|v: &f32| v.is_finite()));
    let lut_half: Rgba32FImage = Develop::apply_lut(&img, &hdr_lut, 0.5);
    assert!(lut_half.as_raw().iter().all(|v: &f32| v.is_finite()));
    let peak: Rgba32FImage = Develop::render_focus_peaking(&img, 0.2, [1.0, 0.05, 0.05]);
    assert!(peak.as_raw().iter().all(|v: &f32| v.is_finite()));
}

#[test]
fn release_bench_4k_develop_and_apply_lut_throughput() {
    let _bench_guard: MutexGuard<'_, ()> = BENCH_LOCK
        .lock()
        .unwrap_or_else(|e: PoisonError<MutexGuard<'_, ()>>| e.into_inner());
    if cfg!(debug_assertions) {
        let tiny: Rgba32FImage = solid(16, 16, [0.3, 0.4, 0.5], 1.0);
        let lut: CubeLut = CubeLut::identity(17).unwrap();
        let out: Rgba32FImage = Develop::apply_lut(&tiny, &lut, 1.0);
        assert_eq!(out.dimensions(), (16, 16));
        return;
    }
    let img_4k: Rgba32FImage = Rgba32FImage::from_fn(3840, 2160, |x: u32, y: u32| {
        let r: f32 = ((x % 256) as f32 / 255.0) * 0.8 + 0.05;
        let g: f32 = ((y % 256) as f32 / 255.0) * 0.8 + 0.05;
        Rgba([r, g, 0.5 * (r + g), 1.0])
    });
    let lut33: CubeLut = CubeLut::identity(33).unwrap();
    let _warm_lut: Rgba32FImage = black_box(Develop::apply_lut(black_box(&img_4k), &lut33, 1.0));
    let t0: Instant = Instant::now();
    let out_lut: Rgba32FImage = black_box(Develop::apply_lut(black_box(&img_4k), &lut33, 1.0));
    let lut_4k_ms: f64 = t0.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(out_lut.dimensions(), (3840, 2160));
    let mut adj: Adjustments = Adjustments::default();
    adj.set_exposure(0.4)
        .set_temperature(0.25)
        .set_tint(-0.1)
        .set_highlights(-0.3)
        .set_shadows(0.35)
        .set_vibrance(0.25);
    let _warm_dev: Rgba32FImage = black_box(Develop::develop(black_box(&img_4k), &adj));
    let t1: Instant = Instant::now();
    let out_dev: Rgba32FImage = black_box(Develop::develop(black_box(&img_4k), &adj));
    let dev_4k_ms: f64 = t1.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(out_dev.dimensions(), (3840, 2160));
    println!("BENCH W2 4K: apply_lut_33={lut_4k_ms:.2}ms develop_global={dev_4k_ms:.2}ms");
}
