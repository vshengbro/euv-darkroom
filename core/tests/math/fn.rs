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

fn oracle_dft_2d(
    plane: &[f32],
    width: usize,
    height: usize,
    fft_w: usize,
    fft_h: usize,
) -> Vec<[f32; 2]> {
    let mut out: Vec<[f32; 2]> = vec![[0.0; 2]; fft_w * fft_h];
    for v in 0..fft_h {
        for u in 0..fft_w {
            let mut re: f64 = 0.0;
            let mut im: f64 = 0.0;
            for y in 0..height {
                for x in 0..width {
                    let angle: f64 = -2.0
                        * consts::PI
                        * ((u * x) as f64 / fft_w as f64 + (v * y) as f64 / fft_h as f64);
                    let val: f64 = f64::from(plane[y * width + x]);
                    re += val * angle.cos();
                    im += val * angle.sin();
                }
            }
            out[v * fft_w + u] = [re as f32, im as f32];
        }
    }
    out
}

fn oracle_morph_rect(
    plane: &[f32],
    width: usize,
    height: usize,
    radius: usize,
    is_dilate: bool,
) -> Vec<f32> {
    let r_i: isize = radius as isize;
    let w_i: isize = width as isize;
    let h_i: isize = height as isize;
    let mut out: Vec<f32> = vec![0.0; width * height];
    for y in 0..height {
        for x in 0..width {
            let mut best: f32 = if is_dilate {
                f32::NEG_INFINITY
            } else {
                f32::INFINITY
            };
            for dy in -r_i..=r_i {
                let sy: usize = (y as isize + dy).clamp(0, h_i - 1) as usize;
                for dx in -r_i..=r_i {
                    let sx: usize = (x as isize + dx).clamp(0, w_i - 1) as usize;
                    let v: f32 = plane[sy * width + sx];
                    best = if is_dilate { best.max(v) } else { best.min(v) };
                }
            }
            out[y * width + x] = best;
        }
    }
    out
}

fn oracle_disk_dilate(mask: &[bool], width: usize, height: usize, radius: f32) -> Vec<bool> {
    let r2: f64 = f64::from(radius) * f64::from(radius);
    let r_i: isize = radius.ceil() as isize;
    let mut out: Vec<bool> = vec![false; width * height];
    for y in 0..height {
        for x in 0..width {
            let mut hit: bool = false;
            for dy in -r_i..=r_i {
                let sy: isize = y as isize + dy;
                if sy < 0 || sy >= height as isize {
                    continue;
                }
                for dx in -r_i..=r_i {
                    let sx: isize = x as isize + dx;
                    if sx < 0 || sx >= width as isize {
                        continue;
                    }
                    let d2: f64 = (dx * dx + dy * dy) as f64;
                    if d2 <= r2 && mask[sy as usize * width + sx as usize] {
                        hit = true;
                        break;
                    }
                }
                if hit {
                    break;
                }
            }
            out[y * width + x] = hit;
        }
    }
    out
}

fn oracle_box_mean_var(
    plane: &[f32],
    width: usize,
    height: usize,
    radius: usize,
) -> (Vec<f32>, Vec<f32>) {
    let r_i: isize = radius as isize;
    let w_i: isize = width as isize;
    let h_i: isize = height as isize;
    let count: f64 = ((2 * radius + 1) * (2 * radius + 1)) as f64;
    let mut mean: Vec<f32> = vec![0.0; width * height];
    let mut var: Vec<f32> = vec![0.0; width * height];
    for y in 0..height {
        for x in 0..width {
            let mut sum: f64 = 0.0;
            let mut sum2: f64 = 0.0;
            for dy in -r_i..=r_i {
                let sy: usize = (y as isize + dy).clamp(0, h_i - 1) as usize;
                for dx in -r_i..=r_i {
                    let sx: usize = (x as isize + dx).clamp(0, w_i - 1) as usize;
                    let v: f64 = f64::from(plane[sy * width + sx]);
                    sum += v;
                    sum2 += v * v;
                }
            }
            let m: f64 = sum / count;
            let v: f64 = (sum2 / count - m * m).max(0.0);
            mean[y * width + x] = m as f32;
            var[y * width + x] = v as f32;
        }
    }
    (mean, var)
}

fn eval_synthetic_scene(x: f64, y: f64, w: f64, h: f64) -> f32 {
    let blobs: [(f64, f64, f64, f64); 5] = [
        (0.32 * w, 0.41 * h, 4.5, 1.4),
        (0.61 * w, 0.35 * h, 3.2, -1.1),
        (0.48 * w, 0.67 * h, 5.1, 1.8),
        (0.25 * w, 0.72 * h, 2.8, 0.9),
        (0.73 * w, 0.58 * h, 3.7, -1.3),
    ];
    let mut acc: f64 = 0.25 * (x * 0.29 + y * 0.17).sin() + 0.18 * (x * 0.13 - y * 0.31).cos();
    for (cx, cy, sigma, amp) in blobs {
        let dx: f64 = x - cx;
        let dy: f64 = y - cy;
        acc += amp * (-(dx * dx + dy * dy) / (2.0 * sigma * sigma)).exp();
    }
    acc as f32
}

#[test]
fn fft_2d_real_roundtrips_power_of_two_and_prime_dims_and_matches_dft_oracle() {
    let w: usize = 13;
    let h: usize = 9;
    let plane: Vec<f32> = (0..w * h)
        .map(|i: usize| ((i as f32 * 0.37).sin() * 2.5) + ((i % 7) as f32 * 0.15))
        .collect();
    let (spec, fft_w, fft_h): (Vec<[f32; 2]>, usize, usize) =
        ImageMath::fft_2d_real(&plane, w, h).unwrap();
    assert_eq!((fft_w, fft_h), (16, 16));
    let expected_spec: Vec<[f32; 2]> = oracle_dft_2d(&plane, w, h, fft_w, fft_h);
    for i in 0..spec.len() {
        assert!(
            (spec[i][0] - expected_spec[i][0]).abs() < 1.0e-3,
            "DFT re mismatch at bin {i}: got={} exp={}",
            spec[i][0],
            expected_spec[i][0]
        );
        assert!(
            (spec[i][1] - expected_spec[i][1]).abs() < 1.0e-3,
            "DFT im mismatch at bin {i}: got={} exp={}",
            spec[i][1],
            expected_spec[i][1]
        );
    }
    let time_energy: f64 = plane
        .iter()
        .map(|v: &f32| f64::from(*v) * f64::from(*v))
        .sum();
    let freq_energy: f64 = spec
        .iter()
        .map(|c: &[f32; 2]| f64::from(c[0]) * f64::from(c[0]) + f64::from(c[1]) * f64::from(c[1]))
        .sum::<f64>()
        / (fft_w * fft_h) as f64;
    assert!((time_energy - freq_energy).abs() / time_energy.max(1.0) < 1.0e-4);
    for (rw, rh) in [
        (1usize, 1usize),
        (1, 9),
        (9, 1),
        (37, 23),
        (64, 32),
        (256, 128),
    ] {
        let data: Vec<f32> = (0..rw * rh)
            .map(|i: usize| (i as f32 * 0.11).sin() * 3.0 - (i as f32 * 0.07).cos())
            .collect();
        let (sp, fw, fh): (Vec<[f32; 2]>, usize, usize) =
            ImageMath::fft_2d_real(&data, rw, rh).unwrap();
        let restored: Vec<f32> = ImageMath::ifft_2d_real(&sp, fw, fh, rw, rh).unwrap();
        assert_eq!(restored.len(), data.len());
        for i in 0..data.len() {
            assert!(
                (restored[i] - data[i]).abs() < 1.0e-4,
                "FFT roundtrip ({rw}x{rh}) mismatch at {i}: got={} exp={}",
                restored[i],
                data[i]
            );
        }
    }
    assert_eq!(
        ImageMath::fft_2d_real(&[], 0, 0).unwrap(),
        (Vec::new(), 0, 0)
    );
    assert!(ImageMath::fft_2d_real(&plane[..5], w, h).is_err());
    assert!(ImageMath::ifft_2d_real(&spec, 15, 16, 10, 10).is_err());
    assert!(ImageMath::ifft_2d_real(&spec, 16, 16, 17, 16).is_err());
}

#[test]
fn phase_correlate_subpixel_recovers_integer_and_fractional_shifts_below_005_px() {
    for (w, h, shifts) in [
        (
            128usize,
            128usize,
            vec![
                (0.0_f64, 0.0_f64),
                (7.0, -4.0),
                (3.37, -5.68),
                (-5.68, 3.37),
                (-0.42, 0.28),
            ],
        ),
        (
            97usize,
            71usize,
            vec![(4.25, -1.75), (-1.75, 4.25), (6.62, 3.18)],
        ),
    ] {
        let mut reference: Vec<f32> = vec![0.0; w * h];
        for y in 0..h {
            for x in 0..w {
                reference[y * w + x] = eval_synthetic_scene(x as f64, y as f64, w as f64, h as f64);
            }
        }
        for (true_dx, true_dy) in shifts {
            let mut target: Vec<f32> = vec![0.0; w * h];
            for y in 0..h {
                for x in 0..w {
                    target[y * w + x] = eval_synthetic_scene(
                        x as f64 - true_dx,
                        y as f64 - true_dy,
                        w as f64,
                        h as f64,
                    );
                }
            }
            let (dx, dy, peak): (f32, f32, f32) =
                ImageMath::phase_correlate_subpixel(&reference, &target, w, h).unwrap();
            assert!(
                peak > 0.05 && peak.is_finite(),
                "weak peak ({w}x{h}) shift=({true_dx},{true_dy}): peak={peak}"
            );
            assert!(
                (f64::from(dx) - true_dx).abs() < 0.05,
                "dx mismatch ({w}x{h}) true=({true_dx},{true_dy}) got=({dx},{dy})"
            );
            assert!(
                (f64::from(dy) - true_dy).abs() < 0.05,
                "dy mismatch ({w}x{h}) true=({true_dx},{true_dy}) got=({dx},{dy})"
            );
        }
    }
    let bw: usize = 96;
    let bh: usize = 80;
    let hdr_ref: Vec<f32> = (0..bw * bh)
        .map(|i: usize| {
            eval_synthetic_scene((i % bw) as f64, (i / bw) as f64, bw as f64, bh as f64) * 1.0e9
        })
        .collect();
    let hdr_tgt: Vec<f32> = (0..bw * bh)
        .map(|i: usize| {
            let v: f32 = eval_synthetic_scene(
                (i % bw) as f64 - 2.65,
                (i / bw) as f64 + 3.40,
                bw as f64,
                bh as f64,
            );
            (v * 1.75 + 0.4) * 1.0e9
        })
        .collect();
    let (hdx, hdy, hpeak): (f32, f32, f32) =
        ImageMath::phase_correlate_subpixel(&hdr_ref, &hdr_tgt, bw, bh).unwrap();
    assert!(hpeak > 0.05 && (hdx - 2.65).abs() < 0.05 && (hdy + 3.40).abs() < 0.05);
    let flat: Vec<f32> = vec![0.5; 32 * 32];
    let (fdx, fdy, fpeak): (f32, f32, f32) =
        ImageMath::phase_correlate_subpixel(&flat, &flat, 32, 32).unwrap();
    assert_eq!((fdx, fdy, fpeak), (0.0, 0.0, 0.0));
    assert!(ImageMath::phase_correlate_subpixel(&flat[..10], &flat, 32, 32).is_err());
}

#[test]
fn van_herk_morphology_and_edt_disk_masks_match_brute_force_oracles_across_radii() {
    let w: usize = 53;
    let h: usize = 37;
    let plane: Vec<f32> = (0..w * h)
        .map(|i: usize| ((i * 29) % 199) as f32 * 0.05 - 4.0)
        .collect();
    for radius in [0usize, 1, 2, 5, 17, 60] {
        let eroded: Vec<f32> = ImageMath::erode_rect_plane(&plane, w, h, radius).unwrap();
        let exp_erode: Vec<f32> = oracle_morph_rect(&plane, w, h, radius, false);
        assert_eq!(eroded, exp_erode, "erode mismatch at r={radius}");
        let dilated: Vec<f32> = ImageMath::dilate_rect_plane(&plane, w, h, radius).unwrap();
        let exp_dilate: Vec<f32> = oracle_morph_rect(&plane, w, h, radius, true);
        assert_eq!(dilated, exp_dilate, "dilate mismatch at r={radius}");
    }
    let big_w: usize = 256;
    let big_h: usize = 192;
    let big_plane: Vec<f32> = (0..big_w * big_h)
        .map(|i: usize| ((i * 41) % 313) as f32 / 312.0)
        .collect();
    let big_dil: Vec<f32> = ImageMath::dilate_rect_plane(&big_plane, big_w, big_h, 7).unwrap();
    let big_ero: Vec<f32> = ImageMath::erode_rect_plane(&big_plane, big_w, big_h, 7).unwrap();
    for i in 0..big_plane.len() {
        assert!(big_ero[i] <= big_plane[i] && big_plane[i] <= big_dil[i]);
    }
    let mw: usize = 47;
    let mh: usize = 31;
    let mut mask: Vec<bool> = vec![false; mw * mh];
    mask[15 * mw + 20] = true;
    mask[4 * mw + 7] = true;
    mask[28 * mw + 43] = true;
    for radius in [0.0_f32, 1.0, 2.5, 5.0, 9.3] {
        let dil: Vec<bool> = ImageMath::dilate_disk_mask(&mask, mw, mh, radius).unwrap();
        let exp_dil: Vec<bool> = oracle_disk_dilate(&mask, mw, mh, radius);
        assert_eq!(dil, exp_dil, "dilate_disk_mask mismatch at r={radius}");
        let inv_mask: Vec<bool> = mask.iter().map(|&v: &bool| !v).collect();
        let ero_inv: Vec<bool> = ImageMath::erode_disk_mask(&inv_mask, mw, mh, radius).unwrap();
        let dual: Vec<bool> = dil.iter().map(|&v: &bool| !v).collect();
        assert_eq!(
            ero_inv, dual,
            "erode_disk_mask duality mismatch at r={radius}"
        );
    }
    let all_true: Vec<bool> = vec![true; 17 * 13];
    assert_eq!(
        ImageMath::erode_disk_mask(&all_true, 17, 13, 4.0).unwrap(),
        all_true
    );
    let all_false: Vec<bool> = vec![false; 17 * 13];
    assert_eq!(
        ImageMath::dilate_disk_mask(&all_false, 17, 13, 4.0).unwrap(),
        all_false
    );
    assert!(ImageMath::erode_rect_plane(&plane[..3], w, h, 2).is_err());
    assert!(ImageMath::dilate_disk_mask(&mask[..3], mw, mh, 2.0).is_err());
}

#[test]
fn box_mean_var_plane_matches_exact_2d_window_stats_and_is_non_negative() {
    let w: usize = 43;
    let h: usize = 29;
    let plane: Vec<f32> = (0..w * h)
        .map(|i: usize| (i as f32 * 0.23).sin() * 15.0 + 100.0)
        .collect();
    for radius in [0usize, 1, 3, 10, 50] {
        let (mean, var): (Vec<f32>, Vec<f32>) =
            ImageMath::box_mean_var_plane(&plane, w, h, radius).unwrap();
        let (exp_mean, exp_var): (Vec<f32>, Vec<f32>) = oracle_box_mean_var(&plane, w, h, radius);
        for i in 0..plane.len() {
            assert!(
                (mean[i] - exp_mean[i]).abs() < 1.0e-3,
                "mean mismatch r={radius} at {i}: got={} exp={}",
                mean[i],
                exp_mean[i]
            );
            assert!(
                var[i] >= 0.0 && (var[i] - exp_var[i]).abs() < 1.0e-3,
                "var mismatch r={radius} at {i}: got={} exp={}",
                var[i],
                exp_var[i]
            );
        }
    }
    let big_const: Vec<f32> = vec![1000.0; 256 * 192];
    let (cm, cv): (Vec<f32>, Vec<f32>) =
        ImageMath::box_mean_var_plane(&big_const, 256, 192, 8).unwrap();
    assert!(cm.iter().all(|&v: &f32| (v - 1000.0).abs() < 1.0e-4));
    assert!(cv.iter().all(|&v: &f32| (0.0..=1.0e-5).contains(&v)));
    let (hm, hv): (Vec<f32>, Vec<f32>) =
        ImageMath::box_mean_var_plane(&plane, w, h, usize::MAX).unwrap();
    assert!(hm.iter().all(|v: &f32| v.is_finite()));
    assert!(hv.iter().all(|v: &f32| v.is_finite() && *v >= 0.0));
    assert!(ImageMath::box_mean_var_plane(&plane[..3], w, h, 2).is_err());
}

#[test]
fn math_wave3_perf_benchmark() {
    let fft_n: usize = if cfg!(debug_assertions) { 64 } else { 1024 };
    let pc_n: usize = if cfg!(debug_assertions) { 64 } else { 512 };
    let (w4, h4): (usize, usize) = if cfg!(debug_assertions) {
        (128, 72)
    } else {
        (3840, 2160)
    };
    let fft_in: Vec<f32> = (0..fft_n * fft_n)
        .map(|i: usize| ((i * 19) % 256) as f32 / 255.0)
        .collect();
    let t0: Instant = Instant::now();
    let (spec, fw, fh): (Vec<[f32; 2]>, usize, usize) =
        ImageMath::fft_2d_real(black_box(&fft_in), fft_n, fft_n).unwrap();
    let fft_ms: f64 = t0.elapsed().as_secs_f64() * 1000.0;
    let t1: Instant = Instant::now();
    let inv: Vec<f32> = ImageMath::ifft_2d_real(black_box(&spec), fw, fh, fft_n, fft_n).unwrap();
    let ifft_ms: f64 = t1.elapsed().as_secs_f64() * 1000.0;
    assert!((inv[0] - fft_in[0]).abs() < 1.0e-3);
    let mut pc_ref: Vec<f32> = vec![0.0; pc_n * pc_n];
    let mut pc_tgt: Vec<f32> = vec![0.0; pc_n * pc_n];
    for y in 0..pc_n {
        for x in 0..pc_n {
            pc_ref[y * pc_n + x] =
                eval_synthetic_scene(x as f64, y as f64, pc_n as f64, pc_n as f64);
            pc_tgt[y * pc_n + x] =
                eval_synthetic_scene(x as f64 - 4.35, y as f64 + 2.75, pc_n as f64, pc_n as f64);
        }
    }
    let t2: Instant = Instant::now();
    let (dx, dy, _): (f32, f32, f32) =
        ImageMath::phase_correlate_subpixel(black_box(&pc_ref), black_box(&pc_tgt), pc_n, pc_n)
            .unwrap();
    let pc_ms: f64 = t2.elapsed().as_secs_f64() * 1000.0;
    assert!((dx - 4.35).abs() < 0.05 && (dy + 2.75).abs() < 0.05);
    let plane4: Vec<f32> = (0..w4 * h4)
        .map(|i: usize| ((i * 37) % 1024) as f32 / 1024.0)
        .collect();
    let t3: Instant = Instant::now();
    let dil3: Vec<f32> = ImageMath::dilate_rect_plane(black_box(&plane4), w4, h4, 3).unwrap();
    let dil3_ms: f64 = t3.elapsed().as_secs_f64() * 1000.0;
    let t4: Instant = Instant::now();
    let dil64: Vec<f32> = ImageMath::dilate_rect_plane(black_box(&plane4), w4, h4, 64).unwrap();
    let dil64_ms: f64 = t4.elapsed().as_secs_f64() * 1000.0;
    let t5: Instant = Instant::now();
    let (mv_m, mv_v): (Vec<f32>, Vec<f32>) =
        ImageMath::box_mean_var_plane(black_box(&plane4), w4, h4, 16).unwrap();
    let mv_ms: f64 = t5.elapsed().as_secs_f64() * 1000.0;
    assert!(dil64[0] >= dil3[0] && mv_m[0].is_finite() && mv_v[0] >= 0.0);
    println!(
        "[bench:math-w3] FFT/IFFT {}^2: {:.2}/{:.2}ms | PhaseCorr {}^2: {:.2}ms | Dilate4K r3/r64: {:.2}/{:.2}ms | MeanVar4K r16: {:.2}ms",
        fft_n, fft_ms, ifft_ms, pc_n, pc_ms, dil3_ms, dil64_ms, mv_ms,
    );
}
