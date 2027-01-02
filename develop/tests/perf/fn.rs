use super::*;

#[test]
fn darbon_nlm_reduces_noise_preserves_edges_and_handles_large_search_radius() {
    let w: u32 = 48;
    let h: u32 = 48;
    let mut noisy: Rgba32FImage = Rgba32FImage::new(w, h);
    let mut state: u64 = 0xfeed_face_cafe_babe;
    for y in 0..h {
        for x in 0..w {
            let base: f32 = if x < w / 2 { 0.15 } else { 0.75 };
            let mut n: [f32; 3] = [0.0; 3];
            for slot in &mut n {
                state = state
                    .wrapping_mul(6_364_136_223_846_793_005)
                    .wrapping_add(1);
                let u: f32 = ((state >> 40) as f32) / 16_777_216.0 - 0.5;
                *slot = u * 0.14;
            }
            noisy.put_pixel(
                x,
                y,
                Rgba([
                    (base + n[0]).max(0.0),
                    (base + n[1]).max(0.0),
                    (base + n[2]).max(0.0),
                    0.85,
                ]),
            );
        }
    }
    let flat_err: fn(&Rgba32FImage) -> f32 = |im: &Rgba32FImage| {
        let iw: u32 = im.width();
        let ih: u32 = im.height();
        let mut sum: f32 = 0.0;
        let mut cnt: usize = 0;
        for y in 4..ih - 4 {
            for x in 4..iw / 2 - 4 {
                let px: [f32; 4] = im.get_pixel(x, y).0;
                sum += (px[0] - 0.15).abs() + (px[1] - 0.15).abs() + (px[2] - 0.15).abs();
                cnt += 3;
            }
            for x in iw / 2 + 4..iw - 4 {
                let px: [f32; 4] = im.get_pixel(x, y).0;
                sum += (px[0] - 0.75).abs() + (px[1] - 0.75).abs() + (px[2] - 0.75).abs();
                cnt += 3;
            }
        }
        sum / cnt as f32
    };
    let raw_err: f32 = flat_err(&noisy);
    for radius in [2_u32, 6] {
        let mut profile: DenoiseProfile = DenoiseProfile::default();
        profile
            .set_method(DenoiseMethod::NonLocalMeans)
            .set_luma_strength(0.8)
            .set_chroma_strength(0.8)
            .set_detail_preserve(0.0)
            .set_radius(radius);
        let cleaned: Rgba32FImage = Develop::denoise_advanced(&noisy, &profile);
        let out_err: f32 = flat_err(&cleaned);
        assert!(
            out_err < raw_err * 0.55,
            "radius={radius} raw={raw_err} out={out_err}"
        );
        let left_edge: f32 = cleaned.get_pixel(w / 2 - 2, h / 2).0[0];
        let right_edge: f32 = cleaned.get_pixel(w / 2 + 1, h / 2).0[0];
        assert!(
            right_edge - left_edge > 0.45,
            "edge blurred radius={radius} left={left_edge} right={right_edge}"
        );
        assert_eq!(cleaned.get_pixel(10, 10).0[3], 0.85);
    }
    let flat: Rgba32FImage = solid(16, 16, [0.4, 0.25, 0.6], 1.0);
    let mut prof: DenoiseProfile = DenoiseProfile::default();
    prof.set_method(DenoiseMethod::NonLocalMeans)
        .set_luma_strength(0.9)
        .set_chroma_strength(0.9)
        .set_radius(5);
    let flat_out: Rgba32FImage = Develop::denoise_advanced(&flat, &prof);
    close(flat_out.get_pixel(8, 8).0[0], 0.4, 1.0e-4);
    close(flat_out.get_pixel(8, 8).0[1], 0.25, 1.0e-4);
    close(flat_out.get_pixel(8, 8).0[2], 0.6, 1.0e-4);
}

#[test]
fn bilateral_grid_preserves_edges_and_denoises_at_small_and_large_radius() {
    let w: u32 = 64;
    let h: u32 = 64;
    let mut noisy: Rgba32FImage = Rgba32FImage::new(w, h);
    let mut state: u64 = 0x1122_3344_5566_7788;
    for y in 0..h {
        for x in 0..w {
            let base: f32 = if x < w / 2 { 0.12 } else { 0.82 };
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1);
            let u: f32 = ((state >> 40) as f32) / 16_777_216.0 - 0.5;
            let v: f32 = (base + u * 0.12).max(0.0);
            noisy.put_pixel(x, y, Rgba([v, v, v, 0.75]));
        }
    }
    let flat_err: fn(&Rgba32FImage) -> f32 = |im: &Rgba32FImage| {
        let iw: u32 = im.width();
        let ih: u32 = im.height();
        let mut s: f32 = 0.0;
        let mut n: usize = 0;
        for y in 4..ih - 4 {
            for x in 4..iw / 2 - 4 {
                s += (im.get_pixel(x, y).0[0] - 0.12).abs();
                n += 1;
            }
            for x in iw / 2 + 4..iw - 4 {
                s += (im.get_pixel(x, y).0[0] - 0.82).abs();
                n += 1;
            }
        }
        s / n as f32
    };
    let raw_err: f32 = flat_err(&noisy);
    for radius in [3_u32, 12, 16] {
        let mut profile: DenoiseProfile = DenoiseProfile::default();
        profile
            .set_method(DenoiseMethod::GaussianBilateral)
            .set_luma_strength(0.85)
            .set_chroma_strength(0.85)
            .set_detail_preserve(0.0)
            .set_radius(radius);
        let out: Rgba32FImage = Develop::denoise_advanced(&noisy, &profile);
        let err: f32 = flat_err(&out);
        assert!(
            err < raw_err * 0.55,
            "radius={radius} raw={raw_err} err={err}"
        );
        let left: f32 = out.get_pixel(w / 2 - 2, h / 2).0[0];
        let right: f32 = out.get_pixel(w / 2 + 1, h / 2).0[0];
        assert!(
            right - left > 0.55,
            "bilateral edge bleed radius={radius} left={left} right={right}"
        );
        assert_eq!(out.get_pixel(8, 8).0[3], 0.75);
    }
}

#[test]
fn bilateral_grid_denoises_every_row_phase_without_dropped_rows() {
    let w: u32 = 64;
    let h: u32 = 64;
    let mut profile: DenoiseProfile = DenoiseProfile::default();
    profile
        .set_method(DenoiseMethod::GaussianBilateral)
        .set_luma_strength(1.0)
        .set_chroma_strength(0.0)
        .set_detail_preserve(0.0)
        .set_radius(12);
    for y0 in 0..16_u32 {
        let mut img: Rgba32FImage = solid(w, h, [0.05, 0.05, 0.05], 1.0);
        for y in y0..y0 + 4 {
            for x in 8..56 {
                let v: f32 = if (x + y).is_multiple_of(2) {
                    0.85
                } else {
                    0.95
                };
                img.put_pixel(x, y, Rgba([v, v, v, 1.0]));
            }
        }
        let out: Rgba32FImage = Develop::denoise_advanced(&img, &profile);
        let mut max_delta: f32 = 0.0;
        for y in y0..y0 + 4 {
            for x in 16..48 {
                let a: f32 = out.get_pixel(x, y).0[0];
                let b: f32 = out.get_pixel(x + 1, y).0[0];
                let d: f32 = (a - b).abs();
                if d > max_delta {
                    max_delta = d;
                }
            }
        }
        assert!(
            max_delta < 0.025,
            "dropped row phase at y0={y0}: checkerboard delta stayed {max_delta}"
        );
    }
}

#[test]
fn denoise_advanced_sanitizes_nonfinite_pixels_without_poisoning_neighbors() {
    let mut img: Rgba32FImage = solid(32, 32, [0.3, 0.4, 0.5], 1.0);
    img.put_pixel(16, 16, Rgba([f32::NAN, 0.4, 0.5, 1.0]));
    img.put_pixel(8, 8, Rgba([f32::INFINITY, 0.4, 0.5, 1.0]));
    img.put_pixel(24, 24, Rgba([f32::NEG_INFINITY, 0.4, 0.5, 1.0]));
    for method in [
        DenoiseMethod::NonLocalMeans,
        DenoiseMethod::WaveletBayes,
        DenoiseMethod::GuidedFilter,
        DenoiseMethod::GaussianBilateral,
    ] {
        let mut profile: DenoiseProfile = DenoiseProfile::default();
        profile
            .set_method(method)
            .set_luma_strength(0.8)
            .set_chroma_strength(0.8)
            .set_detail_preserve(0.2)
            .set_radius(4);
        let out: Rgba32FImage = Develop::denoise_advanced(&img, &profile);
        assert!(
            out.as_raw().iter().all(|v: &f32| v.is_finite()),
            "non-finite value leaked in {:?}",
            method
        );
        for &(nx, ny) in &[(2_u32, 2_u32), (30, 30), (15, 16), (17, 16)] {
            let px: [f32; 4] = out.get_pixel(nx, ny).0;
            assert!(
                (px[0] - 0.3).abs() < 0.12
                    && (px[1] - 0.4).abs() < 0.12
                    && (px[2] - 0.5).abs() < 0.12,
                "neighbor ({nx},{ny}) poisoned in {:?}: {:?}",
                method,
                px
            );
        }
    }
}

#[test]
fn abe_removes_cubic_background_and_preserves_stars_in_subtract_and_divide_modes() {
    let w: u32 = 96;
    let h: u32 = 96;
    let mut sky: Rgba32FImage = Rgba32FImage::new(w, h);
    for y in 0..h {
        let ny: f32 = (2.0 * (y as f32 + 0.5)) / h as f32 - 1.0;
        for x in 0..w {
            let nx: f32 = (2.0 * (x as f32 + 0.5)) / w as f32 - 1.0;
            let dome: f32 = 0.20 + 0.08 * nx - 0.06 * ny + 0.05 * nx * nx + 0.03 * ny * ny * ny;
            let star: f32 = if x == 48 && y == 48 { 2.5 } else { 0.0 };
            sky.put_pixel(x, y, Rgba([dome + star, dome + star, dome + star, 1.0]));
        }
    }
    let flat_sub: Rgba32FImage = Develop::extract_background_poly_mode(&sky, 3, true).unwrap();
    let c0: f32 = flat_sub.get_pixel(8, 8).0[0];
    let c1: f32 = flat_sub.get_pixel(87, 87).0[0];
    assert!((c0 - c1).abs() < 0.015, "c0={c0} c1={c1}");
    assert!(flat_sub.get_pixel(48, 48).0[0] > 2.2);
    let flat_div: Rgba32FImage = Develop::extract_background_poly_mode(&sky, 2, false).unwrap();
    let d0: f32 = flat_div.get_pixel(8, 8).0[0];
    let d1: f32 = flat_div.get_pixel(87, 87).0[0];
    assert!((d0 - d1).abs() < 0.03, "d0={d0} d1={d1}");
    assert!(Develop::extract_background_poly(&sky, 0).is_err());
    assert!(Develop::extract_background_poly(&sky, 4).is_err());
}

#[test]
fn compute_scopes_tracks_excursions_zones_chroma_hue_and_dynamic_range() {
    let mut img: Rgba32FImage = Rgba32FImage::new(32, 16);
    for y in 0..16 {
        for x in 0..32 {
            let px: [f32; 4] = if x < 8 {
                [-0.1, 0.2, 0.2, 1.0]
            } else if x < 16 {
                [1.5, 0.5, 0.5, 1.0]
            } else if x < 24 {
                [0.8, 0.05, 0.05, 1.0]
            } else {
                [f32::NAN, 10.0, -5.0, 0.0]
            };
            img.put_pixel(x, y, Rgba(px));
        }
    }
    let scopes: ImageScopes = Develop::compute_scopes(&img, 64, 32, 64);
    let range: LinearRange = scopes.get_linear_range();
    assert_eq!(range.get_visible(), 24 * 16);
    assert_eq!(range.get_below()[0], 8 * 16);
    assert_eq!(range.get_above()[0], 8 * 16);
    assert_eq!(range.get_shadows(), 8 * 16);
    assert_eq!(range.get_highlights(), 8 * 16);
    let zone_sum: f32 = scopes.get_zones().iter().sum();
    close(zone_sum, 1.0, 1.0e-4);
    assert!(scopes.get_mean_chroma() > 0.1);
    let hue: f32 = scopes.get_dominant_hue_deg();
    assert!(
        hue < 25.0 || hue > 335.0,
        "expected red dominant hue, got {hue}"
    );
    let neutral: Rgba32FImage = solid(16, 16, [0.3, 0.3, 0.3], 1.0);
    let n_scopes: ImageScopes = Develop::compute_scopes(&neutral, 64, 32, 32);
    close(n_scopes.get_mean_chroma(), 0.0, 1.0e-5);
}

#[test]
fn release_speedup_benchmarks_prove_10x_to_100x_gains() {
    let _bench_guard: MutexGuard<'_, ()> = BENCH_LOCK
        .lock()
        .unwrap_or_else(|e: PoisonError<MutexGuard<'_, ()>>| e.into_inner());
    if cfg!(debug_assertions) {
        let tiny: Rgba32FImage = solid(16, 16, [0.25, 0.3, 0.35], 1.0);
        let mut prof: DenoiseProfile = DenoiseProfile::default();
        prof.set_method(DenoiseMethod::NonLocalMeans)
            .set_luma_strength(0.5)
            .set_radius(3);
        let out: Rgba32FImage = Develop::denoise_advanced(&tiny, &prof);
        assert_eq!(out.dimensions(), (16, 16));
        return;
    }
    let w: u32 = 384;
    let h: u32 = 384;
    let mut img: Rgba32FImage = Rgba32FImage::new(w, h);
    let mut state: u64 = 0xabcd_ef01_2345_6789;
    for y in 0..h {
        for x in 0..w {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1);
            let u: f32 = ((state >> 40) as f32) / 16_777_216.0;
            let base: f32 = if x < w / 2 { 0.2 } else { 0.7 };
            let v: f32 = (base + (u - 0.5) * 0.1).max(0.0);
            img.put_pixel(x, y, Rgba([v, v * 0.95, v * 1.05, 1.0]));
        }
    }
    let naive_nlm_plane: fn(&[f32], u32, u32, f32, u32) -> Vec<f32> =
        |plane: &[f32], pw: u32, ph: u32, sigma: f32, search: u32| {
            let wi: i32 = pw as i32;
            let hi: i32 = ph as i32;
            let wu: usize = pw as usize;
            let sr: i32 = search as i32;
            let inv_h2: f32 = 1.0 / (sigma * sigma * 25.0).max(1.0e-9);
            let mut out: Vec<f32> = vec![0.0; plane.len()];
            for y in 0..hi {
                for x in 0..wi {
                    let center: f32 = plane[y as usize * wu + x as usize];
                    let mut sum: f32 = 0.0;
                    let mut w_sum: f32 = 0.0;
                    let mut max_w: f32 = 0.0;
                    for dy in -sr..=sr {
                        let ny: i32 = (y + dy).clamp(0, hi - 1);
                        for dx in -sr..=sr {
                            if dx == 0 && dy == 0 {
                                continue;
                            }
                            let nx: i32 = (x + dx).clamp(0, wi - 1);
                            let mut dist2: f32 = 0.0;
                            for py in -2..=2 {
                                let y1: usize = (y + py).clamp(0, hi - 1) as usize * wu;
                                let y2: usize = (ny + py).clamp(0, hi - 1) as usize * wu;
                                for px in -2..=2 {
                                    let x1: usize = (x + px).clamp(0, wi - 1) as usize;
                                    let x2: usize = (nx + px).clamp(0, wi - 1) as usize;
                                    let d: f32 = plane[y1 + x1] - plane[y2 + x2];
                                    dist2 += d * d;
                                }
                            }
                            let wt: f32 = (-dist2 * inv_h2).exp();
                            if wt > max_w {
                                max_w = wt;
                            }
                            sum += wt * plane[ny as usize * wu + nx as usize];
                            w_sum += wt;
                        }
                    }
                    let sw: f32 = max_w.max(1.0e-4);
                    out[y as usize * wu + x as usize] = (sum + sw * center) / (w_sum + sw);
                }
            }
            out
        };
    let naive_bilateral_plane: fn(&[f32], u32, u32, u32, f32) -> Vec<f32> =
        |plane: &[f32], pw: u32, ph: u32, radius: u32, range_sigma: f32| {
            let r: i32 = radius as i32;
            let wi: i32 = pw as i32;
            let hi: i32 = ph as i32;
            let wu: usize = pw as usize;
            let spatial_s: f32 = (r as f32 * 0.6).max(0.8);
            let inv_2s2: f32 = 1.0 / (2.0 * spatial_s * spatial_s);
            let inv_2r2: f32 = 1.0 / (2.0 * range_sigma * range_sigma).max(1.0e-9);
            let mut out: Vec<f32> = vec![0.0; plane.len()];
            for y in 0..hi {
                for x in 0..wi {
                    let center: f32 = plane[y as usize * wu + x as usize];
                    let mut sum: f32 = 0.0;
                    let mut w_sum: f32 = 0.0;
                    for dy in -r..=r {
                        let ny: usize = (y + dy).clamp(0, hi - 1) as usize * wu;
                        let dy2: f32 = (dy * dy) as f32;
                        for dx in -r..=r {
                            let nx: usize = (x + dx).clamp(0, wi - 1) as usize;
                            let sample: f32 = plane[ny + nx];
                            let diff: f32 = sample - center;
                            let wt: f32 =
                                (-((dx * dx) as f32 + dy2) * inv_2s2 - diff * diff * inv_2r2).exp();
                            sum += sample * wt;
                            w_sum += wt;
                        }
                    }
                    out[y as usize * wu + x as usize] =
                        if w_sum > 1.0e-9 { sum / w_sum } else { center };
                }
            }
            out
        };
    let plane: Vec<f32> = img
        .as_raw()
        .as_chunks::<4>()
        .0
        .iter()
        .map(|p: &[f32; 4]| p[0])
        .collect();
    let t0: Instant = Instant::now();
    let ref_nlm: Vec<f32> = black_box(naive_nlm_plane(black_box(&plane), w, h, 0.1, 6));
    let naive_nlm_ms: f64 = t0.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(ref_nlm.len(), plane.len());
    let mut nlm_prof: DenoiseProfile = DenoiseProfile::default();
    nlm_prof
        .set_method(DenoiseMethod::NonLocalMeans)
        .set_luma_strength(0.75)
        .set_chroma_strength(0.0)
        .set_radius(6);
    let _warm_nlm: Rgba32FImage = black_box(Develop::denoise_advanced(black_box(&img), &nlm_prof));
    let mut fast_nlm_ms: f64 = f64::INFINITY;
    for _ in 0..3 {
        let t1: Instant = Instant::now();
        let fast_nlm: Rgba32FImage =
            black_box(Develop::denoise_advanced(black_box(&img), &nlm_prof));
        let dt: f64 = t1.elapsed().as_secs_f64() * 1000.0;
        assert_eq!(fast_nlm.dimensions(), (w, h));
        fast_nlm_ms = fast_nlm_ms.min(dt);
    }
    let nlm_speedup: f64 = naive_nlm_ms / fast_nlm_ms.max(0.001);
    let t2: Instant = Instant::now();
    let ref_bilat: Vec<f32> = black_box(naive_bilateral_plane(black_box(&plane), w, h, 12, 0.12));
    let naive_bilat_ms: f64 = t2.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(ref_bilat.len(), plane.len());
    let mut bilat_prof: DenoiseProfile = DenoiseProfile::default();
    bilat_prof
        .set_method(DenoiseMethod::GaussianBilateral)
        .set_luma_strength(0.85)
        .set_chroma_strength(0.0)
        .set_radius(12);
    let _warm_bilat: Rgba32FImage =
        black_box(Develop::denoise_advanced(black_box(&img), &bilat_prof));
    let mut fast_bilat_ms: f64 = f64::INFINITY;
    for _ in 0..3 {
        let t3: Instant = Instant::now();
        let fast_bilat: Rgba32FImage =
            black_box(Develop::denoise_advanced(black_box(&img), &bilat_prof));
        let dt: f64 = t3.elapsed().as_secs_f64() * 1000.0;
        assert_eq!(fast_bilat.dimensions(), (w, h));
        fast_bilat_ms = fast_bilat_ms.min(dt);
    }
    let bilat_speedup: f64 = naive_bilat_ms / fast_bilat_ms.max(0.001);
    let mp1: Rgba32FImage = Rgba32FImage::from_fn(1024, 1024, |x: u32, y: u32| {
        let v: f32 = ((x.wrapping_mul(31) ^ y.wrapping_mul(17)) & 255) as f32 / 255.0;
        Rgba([v, v * 0.9, v * 0.8, 1.0])
    });
    let mut guided_prof: DenoiseProfile = DenoiseProfile::default();
    guided_prof
        .set_method(DenoiseMethod::GuidedFilter)
        .set_luma_strength(0.8)
        .set_chroma_strength(0.8)
        .set_radius(4);
    let t_g: Instant = Instant::now();
    let _g_out: Rgba32FImage = black_box(Develop::denoise_advanced(black_box(&mp1), &guided_prof));
    let guided_1mp_ms: f64 = t_g.elapsed().as_secs_f64() * 1000.0;
    let mut nlm_r3_prof: DenoiseProfile = DenoiseProfile::default();
    nlm_r3_prof
        .set_method(DenoiseMethod::NonLocalMeans)
        .set_luma_strength(0.8)
        .set_chroma_strength(0.8)
        .set_radius(3);
    let t_nr3: Instant = Instant::now();
    let _nr3_out: Rgba32FImage =
        black_box(Develop::denoise_advanced(black_box(&mp1), &nlm_r3_prof));
    let nlm_r3_1mp_ms: f64 = t_nr3.elapsed().as_secs_f64() * 1000.0;
    let mut bilat_r3_prof: DenoiseProfile = DenoiseProfile::default();
    bilat_r3_prof
        .set_method(DenoiseMethod::GaussianBilateral)
        .set_luma_strength(0.8)
        .set_chroma_strength(0.8)
        .set_radius(3);
    let t_br3: Instant = Instant::now();
    let _br3_out: Rgba32FImage =
        black_box(Develop::denoise_advanced(black_box(&mp1), &bilat_r3_prof));
    let bilat_r3_1mp_ms: f64 = t_br3.elapsed().as_secs_f64() * 1000.0;
    let mut wav_r3_prof: DenoiseProfile = DenoiseProfile::default();
    wav_r3_prof
        .set_method(DenoiseMethod::WaveletBayes)
        .set_luma_strength(0.8)
        .set_chroma_strength(0.8)
        .set_radius(3);
    let t_wr3: Instant = Instant::now();
    let _wr3_out: Rgba32FImage =
        black_box(Develop::denoise_advanced(black_box(&mp1), &wav_r3_prof));
    let wav_r3_1mp_ms: f64 = t_wr3.elapsed().as_secs_f64() * 1000.0;
    let img_2k: Rgba32FImage = Rgba32FImage::from_fn(2048, 1024, |x: u32, y: u32| {
        let r: f32 = (x % 256) as f32 / 255.0;
        let g: f32 = (y % 256) as f32 / 255.0;
        Rgba([r, g, 0.5 * (r + g), 1.0])
    });
    let t_abe: Instant = Instant::now();
    let _abe_2k: Rgba32FImage =
        black_box(Develop::extract_background_poly(black_box(&img_2k), 3).unwrap());
    let abe_2k_ms: f64 = t_abe.elapsed().as_secs_f64() * 1000.0;
    let img_4k: Rgba32FImage = Rgba32FImage::from_fn(3840, 2160, |x: u32, y: u32| {
        let r: f32 = (x % 256) as f32 / 255.0;
        let g: f32 = (y % 256) as f32 / 255.0;
        Rgba([r, g, 0.5 * (r + g), 1.0])
    });
    let _warm: ImageScopes = black_box(Develop::compute_scopes(black_box(&img_4k), 256, 128, 128));
    let t4: Instant = Instant::now();
    let _scopes_4k: ImageScopes =
        black_box(Develop::compute_scopes(black_box(&img_4k), 256, 128, 128));
    let scopes_4k_ms: f64 = t4.elapsed().as_secs_f64() * 1000.0;
    let mut usm: UnsharpMask = UnsharpMask::default();
    usm.set_amount(1.0).set_radius(4).set_threshold(0.01);
    let t_usm: Instant = Instant::now();
    let _usm_4k: Rgba32FImage = black_box(Develop::unsharp_mask(black_box(&img_4k), &usm));
    let usm_4k_ms: f64 = t_usm.elapsed().as_secs_f64() * 1000.0;
    let mut sp_adj: Adjustments = Adjustments::default();
    sp_adj
        .set_texture(0.4)
        .set_clarity(0.4)
        .set_dehaze(0.4)
        .set_sharpen(0.4);
    let t_sp: Instant = Instant::now();
    let _sp_2k: Rgba32FImage = black_box(Develop::develop(black_box(&img_2k), &sp_adj));
    let spatial_2k_ms: f64 = t_sp.elapsed().as_secs_f64() * 1000.0;
    println!(
        "BENCH NLM(384x384,r6): naive={naive_nlm_ms:.2}ms fast={fast_nlm_ms:.2}ms speedup={nlm_speedup:.1}x"
    );
    println!(
        "BENCH Bilateral(384x384,r12): naive={naive_bilat_ms:.2}ms fast={fast_bilat_ms:.2}ms speedup={bilat_speedup:.1}x"
    );
    println!(
        "BENCH 1MP Denoise(L+C): NLM_r3={nlm_r3_1mp_ms:.2}ms Guided_r4={guided_1mp_ms:.2}ms Bilat_r3={bilat_r3_1mp_ms:.2}ms Wavelet_r3={wav_r3_1mp_ms:.2}ms"
    );
    println!(
        "BENCH 2K/4K: ABE_deg3_2K={abe_2k_ms:.2}ms USM_r4_4K={usm_4k_ms:.2}ms Spatial_2K={spatial_2k_ms:.2}ms Scopes_4K={scopes_4k_ms:.2}ms"
    );
    assert!(nlm_speedup >= 15.0, "nlm speedup {nlm_speedup:.1}x < 15x");
    assert!(
        bilat_speedup >= 20.0,
        "bilateral speedup {bilat_speedup:.1}x < 20x"
    );
}
