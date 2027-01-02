use super::*;

fn oracle_edt_2d(mask: &[bool], width: usize, height: usize) -> Vec<f32> {
    let mut features: Vec<(usize, usize)> = Vec::new();
    for y in 0..height {
        for x in 0..width {
            if mask[y * width + x] {
                features.push((x, y));
            }
        }
    }
    if features.is_empty() {
        return vec![f32::INFINITY; width * height];
    }
    let mut out: Vec<f32> = vec![0.0; width * height];
    for y in 0..height {
        for x in 0..width {
            let mut best: f64 = f64::INFINITY;
            for &(fx, fy) in features.iter() {
                let dx: f64 = x as f64 - fx as f64;
                let dy: f64 = y as f64 - fy as f64;
                let d2: f64 = dx * dx + dy * dy;
                if d2 < best {
                    best = d2;
                }
            }
            out[y * width + x] = best as f32;
        }
    }
    out
}

fn oracle_convolve_separable(
    plane: &[f32],
    width: usize,
    height: usize,
    kx: &[f32],
    ky: &[f32],
) -> Vec<f32> {
    let rx: isize = (kx.len() / 2) as isize;
    let ry: isize = (ky.len() / 2) as isize;
    let w_i: isize = width as isize;
    let h_i: isize = height as isize;
    let mut tmp: Vec<f32> = vec![0.0; width * height];
    for y in 0..height {
        for x in 0..width {
            let mut acc: f64 = 0.0;
            for (k, &w) in kx.iter().enumerate() {
                let sx: usize = (x as isize + k as isize - rx).clamp(0, w_i - 1) as usize;
                acc += f64::from(plane[y * width + sx]) * f64::from(w);
            }
            tmp[y * width + x] = acc as f32;
        }
    }
    let mut out: Vec<f32> = vec![0.0; width * height];
    for y in 0..height {
        for x in 0..width {
            let mut acc: f64 = 0.0;
            for (k, &w) in ky.iter().enumerate() {
                let sy: usize = (y as isize + k as isize - ry).clamp(0, h_i - 1) as usize;
                acc += f64::from(tmp[sy * width + x]) * f64::from(w);
            }
            out[y * width + x] = acc as f32;
        }
    }
    out
}

#[test]
fn distance_transform_2d_matches_brute_force_oracle_across_edge_cases() {
    let width: usize = 37;
    let height: usize = 23;
    let mut mask: Vec<bool> = vec![false; width * height];
    let seeds: [(usize, usize); 7] = [
        (0, 0),
        (36, 22),
        (3, 19),
        (17, 5),
        (18, 6),
        (29, 14),
        (11, 21),
    ];
    for (x, y) in seeds {
        mask[y * width + x] = true;
    }
    let got: Vec<f32> = ImageMath::distance_transform_2d(&mask, width, height).unwrap();
    let expected: Vec<f32> = oracle_edt_2d(&mask, width, height);
    assert_eq!(got.len(), expected.len());
    for i in 0..got.len() {
        assert_eq!(got[i], expected[i], "EDT mismatch at idx {i}");
    }
    let mut single: Vec<bool> = vec![false; 29 * 23];
    single[19 * 29 + 3] = true;
    let single_dt: Vec<f32> = ImageMath::distance_transform_2d(&single, 29, 23).unwrap();
    assert_eq!(single_dt[19 * 29 + 3], 0.0);
    assert_eq!(single_dt[3 * 29 + 19], 512.0);
    let empty_mask: Vec<bool> = vec![false; 17 * 13];
    let inf_dt: Vec<f32> = ImageMath::distance_transform_2d(&empty_mask, 17, 13).unwrap();
    assert!(inf_dt.iter().all(|v: &f32| v.is_infinite() && *v > 0.0));
    let full_mask: Vec<bool> = vec![true; 17 * 13];
    let zero_dt: Vec<f32> = ImageMath::distance_transform_2d(&full_mask, 17, 13).unwrap();
    assert!(zero_dt.iter().all(|v: &f32| *v == 0.0));
    let large_w: usize = 257;
    let large_h: usize = 193;
    let mut large_mask: Vec<bool> = vec![false; large_w * large_h];
    large_mask[17 * large_w + 43] = true;
    large_mask[151 * large_w + 219] = true;
    let large_dt: Vec<f32> =
        ImageMath::distance_transform_2d(&large_mask, large_w, large_h).unwrap();
    for y in (0..large_h).step_by(19) {
        for x in (0..large_w).step_by(23) {
            let d1: f32 = ((x as isize - 43).pow(2) + (y as isize - 17).pow(2)) as f32;
            let d2: f32 = ((x as isize - 219).pow(2) + (y as isize - 151).pow(2)) as f32;
            assert_eq!(large_dt[y * large_w + x], d1.min(d2));
        }
    }
    assert!(
        ImageMath::distance_transform_2d(&[], 0, 0)
            .unwrap()
            .is_empty()
    );
    assert!(ImageMath::distance_transform_2d(&mask[..10], width, height).is_err());
}

#[test]
fn integral_image_f64_matches_naive_rect_sums_across_asymmetric_planes() {
    let width: usize = 41;
    let height: usize = 29;
    let mut plane: Vec<f32> = vec![0.0; width * height];
    for y in 0..height {
        for x in 0..width {
            let idx: usize = y * width + x;
            plane[idx] = ((x as f32 * 0.37 - y as f32 * 0.61).sin() * 12.5)
                + if idx == 13 * width + 7 { 1.0e5 } else { 0.0 };
        }
    }
    let sat: Vec<f64> = ImageMath::integral_image_f64(&plane, width, height).unwrap();
    let stride: usize = width + 1;
    assert_eq!(sat.len(), (width + 1) * (height + 1));
    for &top_val in sat.iter().take(width + 1) {
        assert_eq!(top_val, 0.0);
    }
    for y in 0..=height {
        assert_eq!(sat[y * stride], 0.0);
    }
    let rects: [(usize, usize, usize, usize); 7] = [
        (0, 0, width, height),
        (7, 13, 8, 14),
        (13, 7, 14, 8),
        (0, 0, 5, 3),
        (36, 24, 41, 29),
        (4, 9, 27, 22),
        (11, 2, 39, 28),
    ];
    for (x0, y0, x1, y1) in rects {
        let sat_sum: f64 = sat[y1 * stride + x1] - sat[y0 * stride + x1] - sat[y1 * stride + x0]
            + sat[y0 * stride + x0];
        let mut naive: f64 = 0.0;
        for y in y0..y1 {
            for x in x0..x1 {
                naive += f64::from(plane[y * width + x]);
            }
        }
        assert!(
            (sat_sum - naive).abs() < 1.0e-7 * naive.abs().max(1.0),
            "rect ({x0},{y0})..({x1},{y1}) mismatch: sat={sat_sum} naive={naive}"
        );
    }
    let big_w: usize = 320;
    let big_h: usize = 240;
    let big_plane: Vec<f32> = (0..big_w * big_h)
        .map(|i: usize| ((i % 97) as f32) * 0.25 - 5.0)
        .collect();
    let big_sat: Vec<f64> = ImageMath::integral_image_f64(&big_plane, big_w, big_h).unwrap();
    let total_naive: f64 = big_plane.iter().map(|v: &f32| f64::from(*v)).sum();
    let total_sat: f64 = big_sat[big_h * (big_w + 1) + big_w];
    assert!((total_sat - total_naive).abs() < 1.0e-6);
    assert_eq!(ImageMath::integral_image_f64(&[], 0, 0).unwrap(), vec![0.0]);
    assert!(ImageMath::integral_image_f64(&plane[..10], width, height).is_err());
}

#[test]
fn box_blur_3pass_plane_is_monotonic_non_noop_at_radius_1_and_matches_gaussian() {
    let width: usize = 96;
    let height: usize = 64;
    let mut impulse: Vec<f32> = vec![0.0; width * height];
    let cx: usize = 48;
    let cy: usize = 32;
    impulse[cy * width + cx] = 1.0;
    let mut prev_peak: f32 = 1.1;
    for radius in [0.0_f32, 0.5, 0.9, 1.0, 1.1, 1.5, 2.0, 2.5, 4.0, 12.0] {
        let blurred: Vec<f32> =
            ImageMath::box_blur_3pass_plane(&impulse, width, height, radius).unwrap();
        let peak: f32 = blurred[cy * width + cx];
        let sum: f64 = blurred.iter().map(|v: &f32| f64::from(*v)).sum();
        assert!(
            (sum - 1.0).abs() < 1.0e-4,
            "energy drift at radius {radius}: sum={sum}"
        );
        assert!(
            peak < prev_peak,
            "peak not strictly decreasing at radius {radius}: peak={peak} prev={prev_peak}"
        );
        if radius >= 1.0 {
            assert!(
                peak < 0.85,
                "radius {radius} failed to blur impulse (peak={peak})"
            );
        }
        prev_peak = peak;
    }
    let mut step: Vec<f32> = vec![0.0; width * height];
    for y in 0..height {
        for x in 0..48 {
            step[y * width + x] = 1.0;
        }
    }
    for radius in [0.9_f32, 1.0, 1.1, 1.5, 2.0, 5.0] {
        let blurred: Vec<f32> =
            ImageMath::box_blur_3pass_plane(&step, width, height, radius).unwrap();
        let outside: f32 = blurred[32 * width + 48];
        let inside: f32 = blurred[32 * width + 47];
        assert!(
            outside > 0.05 && inside < 0.95,
            "step edge did not blur at radius {radius}: inside={inside} outside={outside}"
        );
    }
    let small_const: Vec<f32> = vec![0.42; 11 * 7];
    for radius in [1.0_f32, 3.0, 25.0, 1.0e8] {
        let out: Vec<f32> = ImageMath::box_blur_3pass_plane(&small_const, 11, 7, radius).unwrap();
        for &v in out.iter() {
            assert!((v - 0.42).abs() < 1.0e-5, "const drift at r={radius}: {v}");
        }
    }
    let unchanged_nan: Vec<f32> =
        ImageMath::box_blur_3pass_plane(&impulse, width, height, f32::NAN).unwrap();
    assert_eq!(unchanged_nan, impulse);
    let unchanged_neg: Vec<f32> =
        ImageMath::box_blur_3pass_plane(&impulse, width, height, -2.0).unwrap();
    assert_eq!(unchanged_neg, impulse);
    assert!(ImageMath::box_blur_3pass_plane(&impulse[..5], width, height, 3.0).is_err());
}

#[test]
fn convolve_separable_plane_matches_direct_2d_oracle_including_asymmetric_kernels() {
    let width: usize = 67;
    let height: usize = 43;
    let mut plane: Vec<f32> = vec![0.0; width * height];
    for y in 0..height {
        for x in 0..width {
            plane[y * width + x] = (x as f32 * 0.13).sin() + (y as f32 * 0.29).cos() * 0.7;
        }
    }
    let gauss7: [f32; 7] = [
        0.00598, 0.060626, 0.241843, 0.383103, 0.241843, 0.060626, 0.00598,
    ];
    let got_sym: Vec<f32> =
        ImageMath::convolve_separable_plane(&plane, width, height, &gauss7, &gauss7).unwrap();
    let exp_sym: Vec<f32> = oracle_convolve_separable(&plane, width, height, &gauss7, &gauss7);
    for i in 0..got_sym.len() {
        assert!(
            (got_sym[i] - exp_sym[i]).abs() < 1.0e-5,
            "symmetric conv mismatch at {i}: got={} exp={}",
            got_sym[i],
            exp_sym[i]
        );
    }
    let asym_x: [f32; 4] = [-1.0, 0.25, 1.5, 0.75];
    let asym_y: [f32; 3] = [0.2, 0.5, 0.3];
    let got_asym: Vec<f32> =
        ImageMath::convolve_separable_plane(&plane, width, height, &asym_x, &asym_y).unwrap();
    let exp_asym: Vec<f32> = oracle_convolve_separable(&plane, width, height, &asym_x, &asym_y);
    for i in 0..got_asym.len() {
        assert!(
            (got_asym[i] - exp_asym[i]).abs() < 1.0e-5,
            "asymmetric conv mismatch at {i}: got={} exp={}",
            got_asym[i],
            exp_asym[i]
        );
    }
    let big_w: usize = 260;
    let big_h: usize = 180;
    let big_plane: Vec<f32> = (0..big_w * big_h)
        .map(|i: usize| ((i * 19) % 251) as f32 / 250.0)
        .collect();
    let got_big: Vec<f32> =
        ImageMath::convolve_separable_plane(&big_plane, big_w, big_h, &gauss7, &gauss7).unwrap();
    let exp_big: Vec<f32> = oracle_convolve_separable(&big_plane, big_w, big_h, &gauss7, &gauss7);
    for i in 0..got_big.len() {
        assert!((got_big[i] - exp_big[i]).abs() < 1.0e-5);
    }
    let clone_empty: Vec<f32> =
        ImageMath::convolve_separable_plane(&plane, width, height, &[], &gauss7).unwrap();
    assert_eq!(clone_empty, plane);
    assert!(
        ImageMath::convolve_separable_plane(&plane[..4], width, height, &gauss7, &gauss7).is_err()
    );
}

#[test]
fn math_wave2_perf_benchmark() {
    let (width, height): (usize, usize) = if cfg!(debug_assertions) {
        (128, 72)
    } else {
        (3840, 2160)
    };
    let n: usize = width * height;
    let mut mask: Vec<bool> = vec![false; n];
    for y in (height / 4)..(height * 3 / 4) {
        mask[y * width + width / 4] = true;
        mask[y * width + width * 3 / 4] = true;
    }
    let plane: Vec<f32> = (0..n)
        .map(|i: usize| ((i * 31) % 1024) as f32 / 1024.0)
        .collect();
    let kernel9: [f32; 9] = [
        0.0048, 0.0285, 0.1029, 0.2210, 0.2856, 0.2210, 0.1029, 0.0285, 0.0048,
    ];
    let t0: Instant = Instant::now();
    let edt: Vec<f32> = ImageMath::distance_transform_2d(black_box(&mask), width, height).unwrap();
    let edt_ms: f64 = t0.elapsed().as_secs_f64() * 1000.0;
    let t1: Instant = Instant::now();
    let sat: Vec<f64> = ImageMath::integral_image_f64(black_box(&plane), width, height).unwrap();
    let sat_ms: f64 = t1.elapsed().as_secs_f64() * 1000.0;
    let t2: Instant = Instant::now();
    let blurred: Vec<f32> =
        ImageMath::box_blur_3pass_plane(black_box(&plane), width, height, 12.0).unwrap();
    let blur_ms: f64 = t2.elapsed().as_secs_f64() * 1000.0;
    let t3: Instant = Instant::now();
    let conv: Vec<f32> =
        ImageMath::convolve_separable_plane(black_box(&plane), width, height, &kernel9, &kernel9)
            .unwrap();
    let conv_ms: f64 = t3.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(edt[height / 2 * width + width / 4], 0.0);
    assert!(sat[(height) * (width + 1) + width].is_finite());
    assert!(blurred[n / 2].is_finite());
    assert!(conv[n / 2].is_finite());
    println!(
        "[bench:math-w2] {}x{} EDT: {:.2}ms | SAT: {:.2}ms | box3(r=12): {:.2}ms | conv9x9: {:.2}ms",
        width, height, edt_ms, sat_ms, blur_ms, conv_ms,
    );
}
