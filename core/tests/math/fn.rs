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

fn oracle_box_f64(plane: &[f64], width: usize, height: usize, radius: usize) -> Vec<f64> {
    let r_i: isize = radius as isize;
    let w_i: isize = width as isize;
    let h_i: isize = height as isize;
    let count: f64 = ((2 * radius + 1) * (2 * radius + 1)) as f64;
    let mut out: Vec<f64> = vec![0.0; width * height];
    for y in 0..height {
        for x in 0..width {
            let mut acc: f64 = 0.0;
            for dy in -r_i..=r_i {
                let sy: usize = (y as isize + dy).clamp(0, h_i - 1) as usize;
                for dx in -r_i..=r_i {
                    let sx: usize = (x as isize + dx).clamp(0, w_i - 1) as usize;
                    acc += plane[sy * width + sx];
                }
            }
            out[y * width + x] = acc / count;
        }
    }
    out
}

fn oracle_guided_filter(
    guide: &[f32],
    src: &[f32],
    width: usize,
    height: usize,
    radius: usize,
    eps: f32,
) -> Vec<f32> {
    let n: usize = width * height;
    let g: Vec<f64> = guide.iter().map(|&v: &f32| f64::from(v)).collect();
    let p: Vec<f64> = src.iter().map(|&v: &f32| f64::from(v)).collect();
    let gg: Vec<f64> = g.iter().map(|&v: &f64| v * v).collect();
    let gp: Vec<f64> = g
        .iter()
        .zip(p.iter())
        .map(|(&a, &b): (&f64, &f64)| a * b)
        .collect();
    let mean_g: Vec<f64> = oracle_box_f64(&g, width, height, radius);
    let mean_p: Vec<f64> = oracle_box_f64(&p, width, height, radius);
    let mean_gg: Vec<f64> = oracle_box_f64(&gg, width, height, radius);
    let mean_gp: Vec<f64> = oracle_box_f64(&gp, width, height, radius);
    let mut a: Vec<f64> = vec![0.0; n];
    let mut b: Vec<f64> = vec![0.0; n];
    let eps_d: f64 = f64::from(eps).max(1.0e-12);
    for i in 0..n {
        let var_g: f64 = (mean_gg[i] - mean_g[i] * mean_g[i]).max(0.0);
        let cov_gp: f64 = mean_gp[i] - mean_g[i] * mean_p[i];
        a[i] = cov_gp / (var_g + eps_d);
        b[i] = mean_p[i] - a[i] * mean_g[i];
    }
    let mean_a: Vec<f64> = oracle_box_f64(&a, width, height, radius);
    let mean_b: Vec<f64> = oracle_box_f64(&b, width, height, radius);
    (0..n)
        .map(|i: usize| (mean_a[i] * g[i] + mean_b[i]) as f32)
        .collect()
}

fn oracle_bilateral_plane(
    plane: &[f32],
    width: usize,
    height: usize,
    sigma_spatial: f32,
    sigma_range: f32,
) -> Vec<f32> {
    let rad: isize = (sigma_spatial * 3.0).ceil() as isize;
    let inv_2s2: f64 = 1.0 / (2.0 * f64::from(sigma_spatial) * f64::from(sigma_spatial));
    let inv_2r2: f64 = 1.0 / (2.0 * f64::from(sigma_range) * f64::from(sigma_range));
    let mut out: Vec<f32> = vec![0.0; width * height];
    for y in 0..height {
        for x in 0..width {
            let center: f64 = f64::from(plane[y * width + x]);
            let mut sum_v: f64 = 0.0;
            let mut sum_w: f64 = 0.0;
            for dy in -rad..=rad {
                let sy: isize = y as isize + dy;
                if sy < 0 || sy >= height as isize {
                    continue;
                }
                for dx in -rad..=rad {
                    let sx: isize = x as isize + dx;
                    if sx < 0 || sx >= width as isize {
                        continue;
                    }
                    let v: f64 = f64::from(plane[sy as usize * width + sx as usize]);
                    let ds2: f64 = (dx * dx + dy * dy) as f64;
                    let dr: f64 = v - center;
                    let w: f64 = (-ds2 * inv_2s2 - dr * dr * inv_2r2).exp();
                    sum_v += w * v;
                    sum_w += w;
                }
            }
            out[y * width + x] = (sum_v / sum_w) as f32;
        }
    }
    out
}

fn oracle_convolve_2d(
    plane: &[f32],
    width: usize,
    height: usize,
    kernel: &[f32],
    k_w: usize,
    k_h: usize,
) -> Vec<f32> {
    let rx: isize = (k_w / 2) as isize;
    let ry: isize = (k_h / 2) as isize;
    let w_i: isize = width as isize;
    let h_i: isize = height as isize;
    let mut out: Vec<f32> = vec![0.0; width * height];
    for y in 0..height {
        for x in 0..width {
            let mut acc: f64 = 0.0;
            for ky in 0..k_h {
                let sy: usize = (y as isize - (ky as isize - ry)).clamp(0, h_i - 1) as usize;
                for kx in 0..k_w {
                    let sx: usize = (x as isize - (kx as isize - rx)).clamp(0, w_i - 1) as usize;
                    acc += f64::from(plane[sy * width + sx]) * f64::from(kernel[ky * k_w + kx]);
                }
            }
            out[y * width + x] = acc as f32;
        }
    }
    out
}

fn oracle_ccl_bfs(
    mask: &[bool],
    width: usize,
    height: usize,
    eight_connected: bool,
) -> (Vec<u32>, Vec<[f64; 7]>) {
    let mut labels: Vec<u32> = vec![0; width * height];
    let mut comps: Vec<[f64; 7]> = Vec::new();
    let mut queue: Vec<(usize, usize)> = Vec::new();
    let offsets4: [(isize, isize); 4] = [(-1, 0), (1, 0), (0, -1), (0, 1)];
    let offsets8: [(isize, isize); 8] = [
        (-1, 0),
        (1, 0),
        (0, -1),
        (0, 1),
        (-1, -1),
        (1, -1),
        (-1, 1),
        (1, 1),
    ];
    let dirs: &[(isize, isize)] = if eight_connected {
        &offsets8
    } else {
        &offsets4
    };
    for sy in 0..height {
        for sx in 0..width {
            let s_idx: usize = sy * width + sx;
            if !mask[s_idx] || labels[s_idx] != 0 {
                continue;
            }
            let lbl: u32 = comps.len() as u32 + 1;
            labels[s_idx] = lbl;
            queue.clear();
            queue.push((sx, sy));
            let mut head: usize = 0;
            let mut area: u64 = 0;
            let mut min_x: u32 = u32::MAX;
            let mut min_y: u32 = u32::MAX;
            let mut max_x: u32 = 0;
            let mut max_y: u32 = 0;
            let mut sum_x: f64 = 0.0;
            let mut sum_y: f64 = 0.0;
            while head < queue.len() {
                let (cx, cy): (usize, usize) = queue[head];
                head += 1;
                area += 1;
                min_x = min_x.min(cx as u32);
                min_y = min_y.min(cy as u32);
                max_x = max_x.max(cx as u32 + 1);
                max_y = max_y.max(cy as u32 + 1);
                sum_x += cx as f64;
                sum_y += cy as f64;
                for &(dx, dy) in dirs.iter() {
                    let nx: isize = cx as isize + dx;
                    let ny: isize = cy as isize + dy;
                    if nx < 0 || ny < 0 || nx >= width as isize || ny >= height as isize {
                        continue;
                    }
                    let n_idx: usize = ny as usize * width + nx as usize;
                    if mask[n_idx] && labels[n_idx] == 0 {
                        labels[n_idx] = lbl;
                        queue.push((nx as usize, ny as usize));
                    }
                }
            }
            comps.push([
                area as f64,
                f64::from(min_x),
                f64::from(min_y),
                f64::from(max_x),
                f64::from(max_y),
                sum_x / area as f64,
                sum_y / area as f64,
            ]);
        }
    }
    (labels, comps)
}

#[test]
fn guided_filter_plane_matches_exact_oracle_and_preserves_edges() {
    let w: usize = 43;
    let h: usize = 29;
    let guide: Vec<f32> = (0..w * h)
        .map(|i: usize| {
            let x: usize = i % w;
            let y: usize = i / w;
            let step: f32 = if x > 21 { 1.0 } else { 0.0 };
            step + (x as f32 * 0.21 + y as f32 * 0.37).sin() * 0.15
        })
        .collect();
    let src: Vec<f32> = (0..w * h)
        .map(|i: usize| guide[i] * 0.8 + ((i * 31) % 97) as f32 / 400.0 - 0.1)
        .collect();
    for radius in [0usize, 1, 3, 7] {
        for eps in [1.0e-4_f32, 1.0e-2] {
            let got_self: Vec<f32> =
                ImageMath::guided_filter_plane(&guide, &guide, w, h, radius, eps).unwrap();
            let exp_self: Vec<f32> = oracle_guided_filter(&guide, &guide, w, h, radius, eps);
            for i in 0..got_self.len() {
                assert!(
                    (got_self[i] - exp_self[i]).abs() < 1.0e-4,
                    "self guided mismatch r={radius} eps={eps} at {i}: got={} exp={}",
                    got_self[i],
                    exp_self[i]
                );
            }
            let got_cross: Vec<f32> =
                ImageMath::guided_filter_plane(&guide, &src, w, h, radius, eps).unwrap();
            let exp_cross: Vec<f32> = oracle_guided_filter(&guide, &src, w, h, radius, eps);
            for i in 0..got_cross.len() {
                assert!(
                    (got_cross[i] - exp_cross[i]).abs() < 1.0e-4,
                    "cross guided mismatch r={radius} eps={eps} at {i}: got={} exp={}",
                    got_cross[i],
                    exp_cross[i]
                );
            }
        }
    }
    let big_const: Vec<f32> = vec![123.5; 257 * 193];
    let out_const: Vec<f32> =
        ImageMath::guided_filter_plane(&big_const, &big_const, 257, 193, 9, 1.0e-3).unwrap();
    assert!(out_const.iter().all(|&v: &f32| (v - 123.5).abs() < 1.0e-4));
    let huge_r: Vec<f32> =
        ImageMath::guided_filter_plane(&guide, &src, w, h, usize::MAX, 1.0e-2).unwrap();
    assert!(huge_r.iter().all(|v: &f32| v.is_finite()));
    let strip: Vec<f32> = (0..17).map(|i: usize| (i as f32 * 0.3).sin()).collect();
    let gf_1x17: Vec<f32> =
        ImageMath::guided_filter_plane(&strip, &strip, 1, 17, 3, 1.0e-3).unwrap();
    let exp_1x17: Vec<f32> = oracle_guided_filter(&strip, &strip, 1, 17, 3, 1.0e-3);
    for (g, e) in gf_1x17.iter().zip(exp_1x17.iter()) {
        assert!((g - e).abs() < 1.0e-4);
    }
    let gf_17x1: Vec<f32> =
        ImageMath::guided_filter_plane(&strip, &strip, 17, 1, 3, 1.0e-3).unwrap();
    let exp_17x1: Vec<f32> = oracle_guided_filter(&strip, &strip, 17, 1, 3, 1.0e-3);
    for (g, e) in gf_17x1.iter().zip(exp_17x1.iter()) {
        assert!((g - e).abs() < 1.0e-4);
    }
    assert!(
        ImageMath::guided_filter_plane(&[], &[], 0, 0, 4, 1.0e-3)
            .unwrap()
            .is_empty()
    );
    assert!(ImageMath::guided_filter_plane(&guide[..5], &src, w, h, 3, 1.0e-3).is_err());
}

#[test]
fn bilateral_grid_plane_approximates_brute_force_bilateral_and_preserves_step_edges() {
    let w: usize = 64;
    let h: usize = 48;
    let mut plane: Vec<f32> = vec![0.0; w * h];
    for y in 0..h {
        for x in 0..w {
            let base: f32 = if x < 32 { 0.1 } else { 0.9 };
            let noise: f32 = (((x * 37 + y * 73) % 101) as f32 / 100.0 - 0.5) * 0.08;
            plane[y * w + x] = base + noise;
        }
    }
    let got: Vec<f32> = ImageMath::bilateral_grid_plane(&plane, w, h, 4.0, 0.12).unwrap();
    let expected: Vec<f32> = oracle_bilateral_plane(&plane, w, h, 4.0, 0.12);
    let mut sum_abs: f64 = 0.0;
    let mut count: f64 = 0.0;
    for y in 6..(h - 6) {
        for x in 6..(w - 6) {
            sum_abs += f64::from((got[y * w + x] - expected[y * w + x]).abs());
            count += 1.0;
        }
    }
    let mae: f64 = sum_abs / count;
    assert!(
        mae < 0.025,
        "bilateral grid MAE too high vs brute-force: {mae}"
    );
    assert!(got[24 * w + 16] < 0.15 && got[24 * w + 48] > 0.85);
    assert!(got[24 * w + 31] < 0.25 && got[24 * w + 32] > 0.75);
    let big_const: Vec<f32> = vec![42.25; 257 * 193];
    let out_const: Vec<f32> =
        ImageMath::bilateral_grid_plane(&big_const, 257, 193, 8.0, 0.1).unwrap();
    assert!(out_const.iter().all(|&v: &f32| (v - 42.25).abs() < 1.0e-4));
    let mut hdr_plane: Vec<f32> = plane.clone();
    hdr_plane[10] = 1.0e9;
    let out_hdr: Vec<f32> = ImageMath::bilateral_grid_plane(&hdr_plane, w, h, 4.0, 0.1).unwrap();
    assert!(out_hdr.iter().all(|v: &f32| v.is_finite()));
    let passthrough: Vec<f32> = ImageMath::bilateral_grid_plane(&plane, w, h, 0.0, 0.1).unwrap();
    assert_eq!(passthrough, plane);
    assert!(
        ImageMath::bilateral_grid_plane(&[], 0, 0, 4.0, 0.1)
            .unwrap()
            .is_empty()
    );
    assert!(ImageMath::bilateral_grid_plane(&plane[..5], w, h, 4.0, 0.1).is_err());
}

#[test]
fn fft_convolve_2d_matches_direct_2d_oracle_and_wiener_deconvolves_blurred_signal() {
    let w: usize = 53;
    let h: usize = 37;
    let plane: Vec<f32> = (0..w * h)
        .map(|i: usize| {
            let x: f32 = (i % w) as f32;
            let y: f32 = (i / w) as f32;
            (x * 0.19).sin() + (y * 0.27).cos() * 0.6 + 2.0
        })
        .collect();
    let kw_odd: usize = 9;
    let kh_odd: usize = 7;
    let mut ker_odd: Vec<f32> = vec![0.0; kw_odd * kh_odd];
    let mut k_sum: f32 = 0.0;
    for ky in 0..kh_odd {
        for kx in 0..kw_odd {
            let dx: f32 = kx as f32 - 4.0 + 0.7;
            let dy: f32 = ky as f32 - 3.0 - 0.4;
            let v: f32 = (-(dx * dx + dy * dy) / 5.0).exp();
            ker_odd[ky * kw_odd + kx] = v;
            k_sum += v;
        }
    }
    for v in ker_odd.iter_mut() {
        *v /= k_sum;
    }
    let got_odd: Vec<f32> =
        ImageMath::fft_convolve_2d(&plane, w, h, &ker_odd, kw_odd, kh_odd).unwrap();
    let exp_odd: Vec<f32> = oracle_convolve_2d(&plane, w, h, &ker_odd, kw_odd, kh_odd);
    for i in 0..got_odd.len() {
        assert!(
            (got_odd[i] - exp_odd[i]).abs() < 1.0e-3,
            "fft_convolve odd mismatch at {i}: got={} exp={}",
            got_odd[i],
            exp_odd[i]
        );
    }
    let ker_even: Vec<f32> = (0..24)
        .map(|i: usize| ((i * 7 + 3) % 19) as f32 * 0.02)
        .collect();
    let got_even: Vec<f32> = ImageMath::fft_convolve_2d(&plane, w, h, &ker_even, 6, 4).unwrap();
    let exp_even: Vec<f32> = oracle_convolve_2d(&plane, w, h, &ker_even, 6, 4);
    for i in 0..got_even.len() {
        assert!(
            (got_even[i] - exp_even[i]).abs() < 1.0e-3,
            "fft_convolve even mismatch at {i}: got={} exp={}",
            got_even[i],
            exp_even[i]
        );
    }
    let mut impulse_plane: Vec<f32> = vec![0.0; 32 * 32];
    impulse_plane[15 * 32 + 12] = 1.0;
    let mut shift_ker: Vec<f32> = vec![0.0; 7 * 7];
    shift_ker[4 * 7 + 5] = 1.0;
    let shifted: Vec<f32> =
        ImageMath::fft_convolve_2d(&impulse_plane, 32, 32, &shift_ker, 7, 7).unwrap();
    assert!((shifted[16 * 32 + 14] - 1.0).abs() < 1.0e-4);
    assert!(shifted[14 * 32 + 10].abs() < 1.0e-4);
    let unshifted: Vec<f32> =
        ImageMath::fft_wiener_deconvolve_2d(&shifted, 32, 32, &shift_ker, 7, 7, 1.0e-6).unwrap();
    assert!((unshifted[15 * 32 + 12] - 1.0).abs() < 1.0e-3);
    let sw: usize = 96;
    let sh: usize = 96;
    let clean: Vec<f32> = (0..sw * sh)
        .map(|i: usize| {
            eval_synthetic_scene((i % sw) as f64, (i / sw) as f64, sw as f64, sh as f64)
        })
        .collect();
    let mut psf: Vec<f32> = vec![0.0; 11 * 11];
    let mut p_sum: f32 = 0.0;
    for ky in 0..11 {
        for kx in 0..11 {
            let dx: f32 = kx as f32 - 5.0;
            let dy: f32 = ky as f32 - 5.0;
            let v: f32 = (-(dx * dx + dy * dy) / 6.0).exp();
            psf[ky * 11 + kx] = v;
            p_sum += v;
        }
    }
    for v in psf.iter_mut() {
        *v /= p_sum;
    }
    let blurred: Vec<f32> = ImageMath::fft_convolve_2d(&clean, sw, sh, &psf, 11, 11).unwrap();
    let deconv: Vec<f32> =
        ImageMath::fft_wiener_deconvolve_2d(&blurred, sw, sh, &psf, 11, 11, 1.0e-4).unwrap();
    let mut blur_err2: f64 = 0.0;
    let mut dec_err2: f64 = 0.0;
    for y in 16..(sh - 16) {
        for x in 16..(sw - 16) {
            let idx: usize = y * sw + x;
            let be: f64 = f64::from(blurred[idx] - clean[idx]);
            let de: f64 = f64::from(deconv[idx] - clean[idx]);
            blur_err2 += be * be;
            dec_err2 += de * de;
        }
    }
    assert!(
        dec_err2 * 16.0 < blur_err2,
        "wiener did not sharply recover interior: blur_err2={blur_err2} dec_err2={dec_err2}"
    );
    let zero_psf: Vec<f32> = vec![0.0; 9];
    let zero_out: Vec<f32> =
        ImageMath::fft_wiener_deconvolve_2d(&blurred, sw, sh, &zero_psf, 3, 3, 1.0e-3).unwrap();
    assert!(zero_out.iter().all(|&v: &f32| v == 0.0));
    let flat: Vec<f32> = vec![3.5; w * h];
    let flat_conv: Vec<f32> =
        ImageMath::fft_convolve_2d(&flat, w, h, &ker_odd, kw_odd, kh_odd).unwrap();
    assert!(flat_conv.iter().all(|&v: &f32| (v - 3.5).abs() < 1.0e-3));
    assert!(ImageMath::fft_convolve_2d(&plane[..3], w, h, &ker_odd, kw_odd, kh_odd).is_err());
    assert!(ImageMath::fft_wiener_deconvolve_2d(&plane, w, h, &psf[..3], 11, 11, 1.0e-3).is_err());
}

#[test]
fn connected_components_and_flood_fill_match_bfs_oracle_for_4_and_8_connectivity() {
    let w: usize = 29;
    let h: usize = 23;
    let mut mask: Vec<bool> = vec![false; w * h];
    mask[0] = true;
    mask[w - 1] = true;
    mask[(h - 1) * w] = true;
    mask[(h - 1) * w + (w - 1)] = true;
    for x in 4..10 {
        mask[3 * w + x] = true;
        mask[7 * w + x] = true;
    }
    for y in 3..=7 {
        mask[y * w + 4] = true;
        mask[y * w + 9] = true;
    }
    mask[4 * w + 10] = true;
    mask[5 * w + 11] = true;
    mask[6 * w + 12] = true;
    for y in 12..18 {
        mask[y * w + 15] = true;
        mask[y * w + 22] = true;
    }
    for x in 15..=22 {
        mask[17 * w + x] = true;
    }
    mask[12 * w + 17] = true;
    mask[13 * w + 18] = true;
    for eight_connected in [false, true] {
        let res: ConnectedComponentsResult =
            ImageMath::connected_components_mask(&mask, w, h, eight_connected).unwrap();
        let (exp_labels, exp_comps): (Vec<u32>, Vec<[f64; 7]>) =
            oracle_ccl_bfs(&mask, w, h, eight_connected);
        assert_eq!(res.get_components().len(), exp_comps.len());
        assert_eq!(res.get_labels().len(), mask.len());
        let mut map_got_to_exp: Vec<u32> = vec![0; res.get_components().len() + 1];
        for i in 0..mask.len() {
            let gl: u32 = res.get_labels()[i];
            let el: u32 = exp_labels[i];
            if !mask[i] {
                assert_eq!(gl, 0);
                assert_eq!(el, 0);
            } else {
                assert!(gl >= 1 && (gl as usize) <= res.get_components().len());
                if map_got_to_exp[gl as usize] == 0 {
                    map_got_to_exp[gl as usize] = el;
                } else {
                    assert_eq!(map_got_to_exp[gl as usize], el);
                }
            }
        }
        for (idx, comp) in res.get_components().iter().enumerate() {
            let c: &ConnectedComponent = comp;
            let expected_id: usize = map_got_to_exp[idx + 1] as usize - 1;
            let exp: [f64; 7] = exp_comps[expected_id];
            assert_eq!(c.get_label(), (idx + 1) as u32);
            assert_eq!(c.get_area(), exp[0] as u64);
            assert_eq!(c.get_min_x(), exp[1] as u32);
            assert_eq!(c.get_min_y(), exp[2] as u32);
            assert_eq!(c.get_max_x(), exp[3] as u32);
            assert_eq!(c.get_max_y(), exp[4] as u32);
            assert!((f64::from(c.get_centroid_x()) - exp[5]).abs() < 1.0e-4);
            assert!((f64::from(c.get_centroid_y()) - exp[6]).abs() < 1.0e-4);
        }
        let seed_lbl: u32 = res.get_labels()[3 * w + 4];
        let filled: Vec<bool> =
            ImageMath::flood_fill_mask(&mask, w, h, 4, 3, eight_connected).unwrap();
        for (&f, &l) in filled.iter().zip(res.get_labels().iter()) {
            assert_eq!(f, l == seed_lbl);
        }
        let bg_fill: Vec<bool> =
            ImageMath::flood_fill_mask(&mask, w, h, 1, 1, eight_connected).unwrap();
        assert!(bg_fill.iter().all(|&v: &bool| !v));
        let oob_fill: Vec<bool> =
            ImageMath::flood_fill_mask(&mask, w, h, w + 5, h + 5, eight_connected).unwrap();
        assert!(oob_fill.iter().all(|&v: &bool| !v));
    }
    let res4: ConnectedComponentsResult =
        ImageMath::connected_components_mask(&mask, w, h, false).unwrap();
    let res8: ConnectedComponentsResult =
        ImageMath::connected_components_mask(&mask, w, h, true).unwrap();
    assert!(res4.get_components().len() > res8.get_components().len());
    let big_w: usize = 257;
    let big_h: usize = 193;
    let mut big_mask: Vec<bool> = vec![false; big_w * big_h];
    for y in 10usize..180 {
        if y.is_multiple_of(2) {
            for x in 10..240 {
                big_mask[y * big_w + x] = true;
            }
        } else if (y / 2).is_multiple_of(2) {
            big_mask[y * big_w + 239] = true;
        } else {
            big_mask[y * big_w + 10] = true;
        }
    }
    let snake_ccl: ConnectedComponentsResult =
        ImageMath::connected_components_mask(&big_mask, big_w, big_h, false).unwrap();
    assert_eq!(snake_ccl.get_components().len(), 1);
    let snake_fill: Vec<bool> =
        ImageMath::flood_fill_mask(&big_mask, big_w, big_h, 10, 10, false).unwrap();
    assert_eq!(snake_fill, big_mask);
    assert!(ImageMath::connected_components_mask(&mask[..3], w, h, true).is_err());
    assert!(ImageMath::flood_fill_mask(&mask[..3], w, h, 0, 0, true).is_err());
}

#[test]
fn histogram_luma_and_quantile_plane_fast_match_exact_sorted_oracles() {
    let n: usize = 120_000;
    let mut plane: Vec<f32> = Vec::with_capacity(n + 6);
    for i in 0..n {
        let u: f32 = ((i * 7919) % 100_003) as f32 / 100_003.0;
        plane.push(u * u * 2.0 - 0.25);
    }
    plane.push(1.0e9);
    plane.push(-1.0e6);
    plane.push(f32::NAN);
    plane.push(f32::INFINITY);
    plane.push(f32::NEG_INFINITY);
    plane.push(0.0);
    for bins in [1usize, 16, 256, 4096] {
        let got_hist: Vec<u64> = ImageMath::histogram_luma(&plane, bins, -0.5, 2.0).unwrap();
        let mut exp_hist: Vec<u64> = vec![0; bins];
        let scale: f64 = bins as f64 / 2.5;
        for &v in plane.iter() {
            if !v.is_finite() {
                continue;
            }
            let idx: usize = if v <= -0.5 {
                0
            } else if v >= 2.0 {
                bins - 1
            } else {
                (((f64::from(v) + 0.5) * scale) as usize).min(bins - 1)
            };
            exp_hist[idx] += 1;
        }
        assert_eq!(got_hist, exp_hist, "histogram mismatch for bins={bins}");
    }
    assert!(ImageMath::histogram_luma(&plane, 0, 0.0, 1.0).is_err());
    assert!(ImageMath::histogram_luma(&plane, 16, 1.0, 1.0).is_err());
    assert!(ImageMath::histogram_luma(&plane, 16, f32::NAN, 1.0).is_err());
    let qs: [f32; 9] = [0.0, 0.01, 0.1, 0.25, 0.5, 0.75, 0.9, 0.99, 1.0];
    let got_q: Vec<f32> = ImageMath::quantile_plane_fast(&plane, &qs);
    let mut sorted: Vec<f32> = plane
        .iter()
        .copied()
        .filter(|v: &f32| v.is_finite())
        .collect();
    sorted.sort_by(|a: &f32, b: &f32| a.total_cmp(b));
    let last: usize = sorted.len() - 1;
    for (qi, &q) in qs.iter().enumerate() {
        let rank: f64 = f64::from(q) * last as f64;
        let lo: usize = rank.floor() as usize;
        let hi: usize = rank.ceil() as usize;
        let frac: f64 = rank - lo as f64;
        let exp: f32 = (f64::from(sorted[lo]) * (1.0 - frac) + f64::from(sorted[hi]) * frac) as f32;
        let scale: f32 = exp.abs().max(1.0);
        assert!(
            (got_q[qi] - exp).abs() / scale < 1.0e-3,
            "quantile {q} mismatch: got={} exp={}",
            got_q[qi],
            exp
        );
    }
    let const_big: Vec<f32> = vec![0.42; 100_000];
    let cq: Vec<f32> = ImageMath::quantile_plane_fast(&const_big, &[0.0, 0.5, 1.0]);
    assert!(cq.iter().all(|&v: &f32| (v - 0.42).abs() < 1.0e-6));
    let mut bimodal: Vec<f32> = vec![0.0; 50_000];
    bimodal.extend(vec![1.0; 50_000]);
    let bm_q: Vec<f32> = ImageMath::quantile_plane_fast(&bimodal, &[0.0, 0.5, 1.0]);
    assert!((bm_q[0] - 0.0).abs() < 1.0e-6);
    assert!((bm_q[1] - 0.5).abs() < 1.0e-6);
    assert!((bm_q[2] - 1.0).abs() < 1.0e-6);
    let all_nan: Vec<f32> = vec![f32::NAN, f32::INFINITY];
    assert_eq!(ImageMath::quantile_plane_fast(&all_nan, &[0.5]), vec![0.0]);
    assert!(ImageMath::quantile_plane_fast(&plane, &[]).is_empty());
}

#[test]
fn math_wave4_perf_benchmark() {
    let (w4, h4): (usize, usize) = if cfg!(debug_assertions) {
        (128, 72)
    } else {
        (3840, 2160)
    };
    let fft_n: usize = if cfg!(debug_assertions) { 64 } else { 512 };
    let k_n: usize = if cfg!(debug_assertions) { 9 } else { 65 };
    let n4: usize = w4 * h4;
    let plane4: Vec<f32> = (0..n4)
        .map(|i: usize| ((i * 37) % 1024) as f32 / 1024.0)
        .collect();
    let t0: Instant = Instant::now();
    let gf: Vec<f32> =
        ImageMath::guided_filter_plane(black_box(&plane4), black_box(&plane4), w4, h4, 16, 1.0e-2)
            .unwrap();
    let gf_ms: f64 = t0.elapsed().as_secs_f64() * 1000.0;
    let t1: Instant = Instant::now();
    let bg: Vec<f32> =
        ImageMath::bilateral_grid_plane(black_box(&plane4), w4, h4, 16.0, 0.1).unwrap();
    let bg_ms: f64 = t1.elapsed().as_secs_f64() * 1000.0;
    let fft_plane: Vec<f32> = (0..fft_n * fft_n)
        .map(|i: usize| ((i * 17) % 251) as f32 / 250.0)
        .collect();
    let ker_fft: Vec<f32> = vec![1.0 / (k_n * k_n) as f32; k_n * k_n];
    let t2: Instant = Instant::now();
    let fc: Vec<f32> =
        ImageMath::fft_convolve_2d(black_box(&fft_plane), fft_n, fft_n, &ker_fft, k_n, k_n)
            .unwrap();
    let fc_ms: f64 = t2.elapsed().as_secs_f64() * 1000.0;
    let sp_n: usize = if cfg!(debug_assertions) { 16 } else { 64 };
    let sp_plane: Vec<f32> = fft_plane[..sp_n * sp_n].to_vec();
    let t2s: Instant = Instant::now();
    let sp_ref: Vec<f32> = oracle_convolve_2d(black_box(&sp_plane), sp_n, sp_n, &ker_fft, k_n, k_n);
    let sp_scaled_ms: f64 =
        t2s.elapsed().as_secs_f64() * 1000.0 * ((fft_n * fft_n) as f64 / (sp_n * sp_n) as f64);
    let mask4: Vec<bool> = (0..n4)
        .map(|i: usize| {
            let x: usize = i % w4;
            let y: usize = i / w4;
            (x % 64) < 20 && (y % 64) < 20
        })
        .collect();
    let t3: Instant = Instant::now();
    let ccl: ConnectedComponentsResult =
        ImageMath::connected_components_mask(black_box(&mask4), w4, h4, true).unwrap();
    let ccl_ms: f64 = t3.elapsed().as_secs_f64() * 1000.0;
    let t4: Instant = Instant::now();
    let hist: Vec<u64> = ImageMath::histogram_luma(black_box(&plane4), 1024, 0.0, 1.0).unwrap();
    let hist_ms: f64 = t4.elapsed().as_secs_f64() * 1000.0;
    let t5: Instant = Instant::now();
    let qs: Vec<f32> = ImageMath::quantile_plane_fast(black_box(&plane4), &[0.01, 0.5, 0.99]);
    let q_ms: f64 = t5.elapsed().as_secs_f64() * 1000.0;
    assert!(gf[0].is_finite() && bg[0].is_finite() && fc[0].is_finite() && sp_ref[0].is_finite());
    assert!(!ccl.get_components().is_empty() && hist.iter().sum::<u64>() == n4 as u64);
    assert!(qs[0] <= qs[1] && qs[1] <= qs[2]);
    println!(
        "[bench:math-w4] {}x{} guided16: {:.2}ms | bilateral16: {:.2}ms | fft_conv({}^2,{}x{}): {:.2}ms (vs spatial ~{:.1}ms, {:.1}x) | CCL: {:.2}ms | hist: {:.2}ms | quantile: {:.2}ms",
        w4,
        h4,
        gf_ms,
        bg_ms,
        fft_n,
        k_n,
        k_n,
        fc_ms,
        sp_scaled_ms,
        sp_scaled_ms / fc_ms.max(1.0e-6),
        ccl_ms,
        hist_ms,
        q_ms,
    );
}
