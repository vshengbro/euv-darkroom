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

fn oracle_ssim_box9(img_a: &Rgba32FImage, img_b: &Rgba32FImage) -> f32 {
    let w: usize = img_a.width() as usize;
    let h: usize = img_a.height() as usize;
    let mut la: Vec<f64> = vec![0.0; w * h];
    let mut lb: Vec<f64> = vec![0.0; w * h];
    let raw_a: &[f32] = img_a.as_raw();
    let raw_b: &[f32] = img_b.as_raw();
    for i in 0..(w * h) {
        let base: usize = i * 4;
        let ra: f64 = if raw_a[base].is_finite() {
            f64::from(raw_a[base]).clamp(0.0, 1.0e15)
        } else {
            0.0
        };
        let ga: f64 = if raw_a[base + 1].is_finite() {
            f64::from(raw_a[base + 1]).clamp(0.0, 1.0e15)
        } else {
            0.0
        };
        let ba: f64 = if raw_a[base + 2].is_finite() {
            f64::from(raw_a[base + 2]).clamp(0.0, 1.0e15)
        } else {
            0.0
        };
        let rb: f64 = if raw_b[base].is_finite() {
            f64::from(raw_b[base]).clamp(0.0, 1.0e15)
        } else {
            0.0
        };
        let gb: f64 = if raw_b[base + 1].is_finite() {
            f64::from(raw_b[base + 1]).clamp(0.0, 1.0e15)
        } else {
            0.0
        };
        let bb: f64 = if raw_b[base + 2].is_finite() {
            f64::from(raw_b[base + 2]).clamp(0.0, 1.0e15)
        } else {
            0.0
        };
        la[i] = 0.2126 * ra + 0.7152 * ga + 0.0722 * ba;
        lb[i] = 0.2126 * rb + 0.7152 * gb + 0.0722 * bb;
    }
    let c1: f64 = 1.0e-4;
    let c2: f64 = 9.0e-4;
    let mut sum: f64 = 0.0;
    let r: isize = 4;
    let wi: isize = w as isize;
    let hi: isize = h as isize;
    for y in 0..h {
        for x in 0..w {
            let mut sa: f64 = 0.0;
            let mut sb: f64 = 0.0;
            let mut saa: f64 = 0.0;
            let mut sbb: f64 = 0.0;
            let mut sab: f64 = 0.0;
            for dy in -r..=r {
                let sy: usize = (y as isize + dy).clamp(0, hi - 1) as usize;
                for dx in -r..=r {
                    let sx: usize = (x as isize + dx).clamp(0, wi - 1) as usize;
                    let a: f64 = la[sy * w + sx];
                    let b: f64 = lb[sy * w + sx];
                    sa += a;
                    sb += b;
                    saa += a * a;
                    sbb += b * b;
                    sab += a * b;
                }
            }
            let inv_n: f64 = 1.0 / 81.0;
            let ma: f64 = sa * inv_n;
            let mb: f64 = sb * inv_n;
            let va: f64 = (saa * inv_n - ma * ma).max(0.0);
            let vb: f64 = (sbb * inv_n - mb * mb).max(0.0);
            let max_cov: f64 = (va * vb).sqrt();
            let cov: f64 = (sab * inv_n - ma * mb).clamp(-max_cov, max_cov);
            let num: f64 = (2.0 * ma * mb + c1) * (2.0 * cov + c2);
            let den: f64 = (ma * ma + mb * mb + c1) * (va + vb + c2);
            sum += (num / den).clamp(-1.0, 1.0);
        }
    }
    (sum / (w * h) as f64) as f32
}

#[test]
fn pyramids_reconstruct_below_1e5_and_multiband_blend_eliminates_seams() {
    for (w, h, levels) in [
        (1usize, 1usize, 4usize),
        (1, 13, 5),
        (13, 1, 5),
        (53, 37, 6),
        (64, 64, 6),
        (257, 193, 6),
    ] {
        let plane: Vec<f32> = (0..w * h)
            .map(|i: usize| (i as f32 * 0.17).sin() * 2.5 + (i % 19) as f32 * 0.1)
            .collect();
        let g_pyr: Vec<(Vec<f32>, usize, usize)> =
            ImageMath::build_gaussian_pyramid(&plane, w, h, levels).unwrap();
        assert!(!g_pyr.is_empty() && g_pyr.len() <= levels);
        assert_eq!((g_pyr[0].1, g_pyr[0].2), (w, h));
        let l_pyr: Vec<(Vec<f32>, usize, usize)> =
            ImageMath::build_laplacian_pyramid(&plane, w, h, levels).unwrap();
        assert_eq!(l_pyr.len(), g_pyr.len());
        let (rec, rw, rh): (Vec<f32>, usize, usize) =
            ImageMath::reconstruct_laplacian_pyramid(&l_pyr).unwrap();
        assert_eq!((rw, rh), (w, h));
        for (idx, (&g, &e)) in rec.iter().zip(plane.iter()).enumerate() {
            assert!(
                (g - e).abs() < 1.0e-5,
                "pyramid recon ({w}x{h}) mismatch at {idx}: got={g} exp={e}"
            );
        }
    }
    let flat: Vec<f32> = vec![7.25; 53 * 37];
    let flat_pyr: Vec<(Vec<f32>, usize, usize)> =
        ImageMath::build_gaussian_pyramid(&flat, 53, 37, 6).unwrap();
    for (lvl, (buf, _, _)) in flat_pyr.iter().enumerate() {
        assert!(
            buf.iter().all(|&v: &f32| (v - 7.25).abs() < 1.0e-5),
            "constant drift at level {lvl}"
        );
    }
    assert!(
        ImageMath::build_gaussian_pyramid(&flat, 53, 37, 0)
            .unwrap()
            .is_empty()
    );
    assert!(
        ImageMath::build_gaussian_pyramid(&[], 0, 0, 4)
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        ImageMath::reconstruct_laplacian_pyramid(&[]).unwrap(),
        (Vec::new(), 0, 0)
    );
    assert!(ImageMath::build_gaussian_pyramid(&flat[..5], 53, 37, 4).is_err());
    let bw: u32 = 64;
    let bh: u32 = 48;
    let img_a: Rgba32FImage = Rgba32FImage::from_pixel(bw, bh, Rgba([0.1, 0.2, 0.3, 1.0]));
    let img_b: Rgba32FImage = Rgba32FImage::from_pixel(bw, bh, Rgba([0.9, 0.8, 0.7, 1.0]));
    let mask_zero: Vec<f32> = vec![0.0; (bw * bh) as usize];
    let mask_one: Vec<f32> = vec![1.0; (bw * bh) as usize];
    let blend_a: Rgba32FImage =
        ImageMath::multiband_blend_rgba(&img_a, &img_b, &mask_zero, 5).unwrap();
    let blend_b: Rgba32FImage =
        ImageMath::multiband_blend_rgba(&img_a, &img_b, &mask_one, 5).unwrap();
    for (pa, pb) in blend_a.as_raw().iter().zip(img_a.as_raw().iter()) {
        assert!((pa - pb).abs() < 1.0e-4);
    }
    for (pa, pb) in blend_b.as_raw().iter().zip(img_b.as_raw().iter()) {
        assert!((pa - pb).abs() < 1.0e-4);
    }
    let mut step_mask: Vec<f32> = vec![0.0; (bw * bh) as usize];
    for y in 0..(bh as usize) {
        for x in 32..(bw as usize) {
            step_mask[y * bw as usize + x] = 1.0;
        }
    }
    let blended: Rgba32FImage =
        ImageMath::multiband_blend_rgba(&img_a, &img_b, &step_mask, 5).unwrap();
    let left_r: f32 = blended.get_pixel(2, 24).0[0];
    let seam_l: f32 = blended.get_pixel(31, 24).0[0];
    let seam_r: f32 = blended.get_pixel(32, 24).0[0];
    let right_r: f32 = blended.get_pixel(61, 24).0[0];
    assert!(left_r < 0.2 && right_r > 0.8);
    assert!(
        (seam_r - seam_l).abs() < 0.35,
        "multiband seam too harsh: left={seam_l} right={seam_r}"
    );
    let hdr_a: Rgba32FImage = Rgba32FImage::from_pixel(bw, bh, Rgba([50.0, 1.0, 0.5, 1.0]));
    let hdr_b: Rgba32FImage = Rgba32FImage::from_pixel(bw, bh, Rgba([1.0, 1.0, 0.5, 1.0]));
    let hdr_blend: Rgba32FImage =
        ImageMath::multiband_blend_rgba(&hdr_a, &hdr_b, &step_mask, 5).unwrap();
    assert!(
        hdr_blend
            .as_raw()
            .iter()
            .all(|v: &f32| v.is_finite() && (0.0..=50.5).contains(v))
    );
    let wrong_img: Rgba32FImage = Rgba32FImage::from_pixel(16, 16, Rgba([0.0; 4]));
    assert!(ImageMath::multiband_blend_rgba(&img_a, &wrong_img, &step_mask, 4).is_err());
    assert!(ImageMath::multiband_blend_rgba(&img_a, &img_b, &step_mask[..10], 4).is_err());
}

#[test]
fn optical_flow_pyramidal_and_warp_recover_shifts_and_rotations_below_015_px() {
    let w: usize = 128;
    let h: usize = 128;
    let reference: Vec<f32> = (0..w * h)
        .map(|i: usize| eval_synthetic_scene((i % w) as f64, (i / w) as f64, w as f64, h as f64))
        .collect();
    for (true_dx, true_dy) in [(3.4_f64, -2.6_f64), (-4.2, 1.8)] {
        let target: Vec<f32> = (0..w * h)
            .map(|i: usize| {
                eval_synthetic_scene(
                    (i % w) as f64 - true_dx,
                    (i / w) as f64 - true_dy,
                    w as f64,
                    h as f64,
                )
            })
            .collect();
        let flow: FlowField =
            ImageMath::optical_flow_pyramidal(&reference, &target, w, h, 4, 4).unwrap();
        assert_eq!((flow.get_width(), flow.get_height()), (w, h));
        let mut err_x: f64 = 0.0;
        let mut err_y: f64 = 0.0;
        let mut count: f64 = 0.0;
        for y in 24..(h - 24) {
            for x in 24..(w - 24) {
                let idx: usize = y * w + x;
                err_x += (f64::from(flow.get_dx()[idx]) - true_dx).abs();
                err_y += (f64::from(flow.get_dy()[idx]) - true_dy).abs();
                count += 1.0;
            }
        }
        let mae_x: f64 = err_x / count;
        let mae_y: f64 = err_y / count;
        assert!(
            mae_x < 0.15 && mae_y < 0.15,
            "shift ({true_dx},{true_dy}) flow MAE too high: ({mae_x}, {mae_y})"
        );
        let ref_img: Rgba32FImage = Rgba32FImage::from_fn(w as u32, h as u32, |x: u32, y: u32| {
            let v: f32 = reference[y as usize * w + x as usize];
            Rgba([v, v * 0.5, 0.25, 1.0])
        });
        let tgt_img: Rgba32FImage = Rgba32FImage::from_fn(w as u32, h as u32, |x: u32, y: u32| {
            let v: f32 = target[y as usize * w + x as usize];
            Rgba([v, v * 0.5, 0.25, 1.0])
        });
        let warped: Rgba32FImage = ImageMath::warp_rgba_by_flow(&tgt_img, &flow).unwrap();
        let mut before_err2: f64 = 0.0;
        let mut after_err2: f64 = 0.0;
        for y in 24..(h - 24) {
            for x in 24..(w - 24) {
                let r_v: f64 = f64::from(ref_img.get_pixel(x as u32, y as u32).0[0]);
                let t_v: f64 = f64::from(tgt_img.get_pixel(x as u32, y as u32).0[0]);
                let w_v: f64 = f64::from(warped.get_pixel(x as u32, y as u32).0[0]);
                before_err2 += (t_v - r_v) * (t_v - r_v);
                after_err2 += (w_v - r_v) * (w_v - r_v);
            }
        }
        assert!(
            after_err2 * 25.0 < before_err2,
            "flow warp failed to align: before={before_err2} after={after_err2}"
        );
    }
    let angle: f64 = 3.0_f64.to_radians();
    let cos_a: f64 = angle.cos();
    let sin_a: f64 = angle.sin();
    let cx: f64 = 64.0;
    let cy: f64 = 64.0;
    let rot_target: Vec<f32> = (0..w * h)
        .map(|i: usize| {
            let rx: f64 = (i % w) as f64 - cx;
            let ry: f64 = (i / w) as f64 - cy;
            let sx: f64 = cos_a * rx + sin_a * ry + cx;
            let sy: f64 = -sin_a * rx + cos_a * ry + cy;
            eval_synthetic_scene(sx, sy, w as f64, h as f64)
        })
        .collect();
    let rot_flow: FlowField =
        ImageMath::optical_flow_pyramidal(&reference, &rot_target, w, h, 4, 4).unwrap();
    let mut r_err_x: f64 = 0.0;
    let mut r_err_y: f64 = 0.0;
    let mut r_cnt: f64 = 0.0;
    for y in 28..(h - 28) {
        for x in 28..(w - 28) {
            let rx: f64 = x as f64 - cx;
            let ry: f64 = y as f64 - cy;
            let tx: f64 = cos_a * rx - sin_a * ry + cx;
            let ty: f64 = sin_a * rx + cos_a * ry + cy;
            let exp_dx: f64 = tx - x as f64;
            let exp_dy: f64 = ty - y as f64;
            let idx: usize = y * w + x;
            r_err_x += (f64::from(rot_flow.get_dx()[idx]) - exp_dx).abs();
            r_err_y += (f64::from(rot_flow.get_dy()[idx]) - exp_dy).abs();
            r_cnt += 1.0;
        }
    }
    assert!(
        r_err_x / r_cnt < 0.15 && r_err_y / r_cnt < 0.15,
        "rotation flow MAE too high: ({}, {})",
        r_err_x / r_cnt,
        r_err_y / r_cnt
    );
    let dim_ref: Vec<f32> = reference.iter().map(|&v: &f32| v * 1.0e-5).collect();
    let dim_tgt: Vec<f32> = (0..w * h)
        .map(|i: usize| {
            eval_synthetic_scene(
                (i % w) as f64 - 2.3,
                (i / w) as f64 + 1.7,
                w as f64,
                h as f64,
            ) * 1.0e-5
        })
        .collect();
    let dim_flow: FlowField =
        ImageMath::optical_flow_pyramidal(&dim_ref, &dim_tgt, w, h, 4, 4).unwrap();
    let mid_idx: usize = 64 * w + 64;
    assert!((dim_flow.get_dx()[mid_idx] - 2.3).abs() < 0.15);
    assert!((dim_flow.get_dy()[mid_idx] + 1.7).abs() < 0.15);
    let flat: Vec<f32> = vec![0.5; 32 * 32];
    let zero_flow: FlowField =
        ImageMath::optical_flow_pyramidal(&flat, &flat, 32, 32, 3, 3).unwrap();
    assert!(zero_flow.get_dx().iter().all(|&v: &f32| v == 0.0));
    assert!(ImageMath::optical_flow_pyramidal(&flat[..5], &flat, 32, 32, 3, 3).is_err());
}

#[test]
fn perceptual_qa_ssim_psnr_and_delta_e_2000_stats_match_oracles() {
    let w: u32 = 64;
    let h: u32 = 48;
    let img_a: Rgba32FImage = Rgba32FImage::from_fn(w, h, |x: u32, y: u32| {
        Rgba([
            x as f32 / w as f32 * 0.8 + 0.1,
            y as f32 / h as f32 * 0.8 + 0.1,
            ((x + y) % 32) as f32 / 32.0 * 0.6 + 0.2,
            1.0,
        ])
    });
    let img_b: Rgba32FImage = Rgba32FImage::from_fn(w, h, |x: u32, y: u32| {
        let p: [f32; 4] = img_a.get_pixel(x, y).0;
        Rgba([
            p[0] + 0.08 * ((x % 5) as f32 * 0.25),
            (p[1] - 0.04).max(0.0),
            p[2] + 0.03,
            1.0,
        ])
    });
    assert!((ImageMath::ssim_rgba(&img_a, &img_a).unwrap() - 1.0).abs() < 1.0e-6);
    assert_eq!(ImageMath::psnr_rgba(&img_a, &img_a).unwrap(), 999.0);
    assert_eq!(
        ImageMath::delta_e_2000_stats(&img_a, &img_a).unwrap(),
        (0.0, 0.0, 0.0)
    );
    let got_ssim: f32 = ImageMath::ssim_rgba(&img_a, &img_b).unwrap();
    let exp_ssim: f32 = oracle_ssim_box9(&img_a, &img_b);
    assert!(
        (got_ssim - exp_ssim).abs() < 1.0e-5,
        "SSIM mismatch: got={got_ssim} exp={exp_ssim}"
    );
    let got_psnr: f32 = ImageMath::psnr_rgba(&img_a, &img_b).unwrap();
    let mut mse_sum: f64 = 0.0;
    for (pa, pb) in img_a.pixels().zip(img_b.pixels()) {
        for c in 0..3 {
            let d: f64 = f64::from(pa.0[c]) - f64::from(pb.0[c]);
            mse_sum += d * d;
        }
    }
    let exp_psnr: f32 = (-10.0 * (mse_sum / (3.0 * (w * h) as f64)).log10()) as f32;
    assert!(
        (got_psnr - exp_psnr).abs() < 1.0e-4,
        "PSNR mismatch: got={got_psnr} exp={exp_psnr}"
    );
    let (got_mean, got_p95, got_max): (f32, f32, f32) =
        ImageMath::delta_e_2000_stats(&img_a, &img_b).unwrap();
    let mut exp_des: Vec<f32> = Vec::with_capacity((w * h) as usize);
    for (pa, pb) in img_a.pixels().zip(img_b.pixels()) {
        let la: [f32; 3] = ColorMath::linear_to_lab([pa.0[0], pa.0[1], pa.0[2]]);
        let lb: [f32; 3] = ColorMath::linear_to_lab([pb.0[0], pb.0[1], pb.0[2]]);
        exp_des.push(ColorMath::delta_e_2000(la, lb));
    }
    let exp_mean: f32 =
        (exp_des.iter().map(|&v: &f32| f64::from(v)).sum::<f64>() / exp_des.len() as f64) as f32;
    exp_des.sort_by(|a: &f32, b: &f32| a.total_cmp(b));
    let rank: f64 = 0.95 * (exp_des.len() - 1) as f64;
    let r_lo: usize = rank.floor() as usize;
    let r_hi: usize = rank.ceil() as usize;
    let frac: f64 = rank - r_lo as f64;
    let exp_p95: f32 =
        (f64::from(exp_des[r_lo]) * (1.0 - frac) + f64::from(exp_des[r_hi]) * frac) as f32;
    let exp_max: f32 = *exp_des.last().unwrap();
    assert!((got_mean - exp_mean).abs() < 1.0e-2);
    assert!((got_p95 - exp_p95).abs() < 1.0e-2);
    assert!((got_max - exp_max).abs() < 1.0e-2);
    let thin_black: Rgba32FImage = Rgba32FImage::from_pixel(70_000, 1, Rgba([0.0, 0.0, 0.0, 1.0]));
    let thin_white: Rgba32FImage = Rgba32FImage::from_pixel(70_000, 1, Rgba([1.0, 1.0, 1.0, 1.0]));
    assert!(ImageMath::ssim_rgba(&thin_black, &thin_white).unwrap() < 0.01);
    assert!(ImageMath::psnr_rgba(&thin_black, &thin_white).unwrap() < 1.0);
    let (thin_de, _, _): (f32, f32, f32) =
        ImageMath::delta_e_2000_stats(&thin_black, &thin_white).unwrap();
    assert!(thin_de > 90.0);
    let nan_img: Rgba32FImage = Rgba32FImage::from_pixel(264, 264, Rgba([f32::NAN, 0.5, 0.5, 1.0]));
    let ref_264: Rgba32FImage = Rgba32FImage::from_pixel(264, 264, Rgba([0.85, 0.5, 0.5, 1.0]));
    assert!(ImageMath::ssim_rgba(&nan_img, &ref_264).unwrap() < 0.99);
    assert!(ImageMath::psnr_rgba(&nan_img, &ref_264).unwrap() < 20.0);
    let (nan_de, _, _): (f32, f32, f32) =
        ImageMath::delta_e_2000_stats(&nan_img, &ref_264).unwrap();
    assert!(nan_de > 30.0);
    let bad: Rgba32FImage = Rgba32FImage::from_pixel(8, 8, Rgba([0.0; 4]));
    assert!(ImageMath::ssim_rgba(&img_a, &bad).is_err());
    assert!(ImageMath::psnr_rgba(&img_a, &bad).is_err());
    assert!(ImageMath::delta_e_2000_stats(&img_a, &bad).is_err());
}

#[test]
fn ssim_rgba_survives_isolated_extreme_hdr_stars_without_cancellation() {
    let w: u32 = 64;
    let h: u32 = 64;
    let base_a: Rgba32FImage = Rgba32FImage::from_fn(w, h, |x: u32, y: u32| {
        let s: u32 =
            (x.wrapping_mul(73_856_093) ^ y.wrapping_mul(19_349_663)).wrapping_mul(83_492_791);
        let v: f32 = 0.15 + ((s >> 16) % 701) as f32 / 1000.0;
        Rgba([v, v, v, 1.0])
    });
    let base_b: Rgba32FImage = Rgba32FImage::from_fn(w, h, |x: u32, y: u32| {
        let s: u32 = ((x + 17).wrapping_mul(29_712_150) ^ (y + 31).wrapping_mul(48_913_328))
            .wrapping_mul(15_485_863);
        let v: f32 = 0.15 + ((s >> 16) % 701) as f32 / 1000.0;
        Rgba([v, v, v, 1.0])
    });
    for star in [1.0e4_f32, 1.0e8, 1.0e10, 1.0e15] {
        let mut a: Rgba32FImage = base_a.clone();
        let mut b: Rgba32FImage = base_b.clone();
        a.put_pixel(2, 2, Rgba([star, star, star, 1.0]));
        b.put_pixel(2, 2, Rgba([star, star, star, 1.0]));
        let got: f32 = ImageMath::ssim_rgba(&a, &b).unwrap();
        let exp: f32 = oracle_ssim_box9(&a, &b);
        assert!(
            (got - exp).abs() < 1.0e-4,
            "star={star:e} SSIM cancellation mismatch: got={got} exp={exp}"
        );
    }
    let mut corner_a: Rgba32FImage = base_a.clone();
    let mut corner_b: Rgba32FImage = base_b.clone();
    corner_a.put_pixel(0, 0, Rgba([1.0e15, 1.0e15, 1.0e15, 1.0]));
    corner_b.put_pixel(11, 7, Rgba([1.0e15, 1.0e15, 1.0e15, 1.0]));
    let got_c: f32 = ImageMath::ssim_rgba(&corner_a, &corner_b).unwrap();
    let exp_c: f32 = oracle_ssim_box9(&corner_a, &corner_b);
    assert!(
        (got_c - exp_c).abs() < 1.0e-4,
        "corner/asymmetric 1e15 star SSIM mismatch: got={got_c} exp={exp_c}"
    );
}

#[test]
fn rgba_planar_swizzles_and_premul_unpremul_match_oracles() {
    let n: usize = 20_003;
    let orig: Vec<[f32; 4]> = (0..n)
        .map(|i: usize| {
            [
                ((i * 37) % 1009) as f32 / 300.0 - 0.5,
                ((i * 73) % 1009) as f32 / 300.0 - 0.5,
                ((i * 109) % 1009) as f32 / 300.0 - 0.5,
                ((i * 17) % 255 + 1) as f32 / 255.0,
            ]
        })
        .collect();
    let mut r: Vec<f32> = vec![0.0; n];
    let mut g: Vec<f32> = vec![0.0; n];
    let mut b: Vec<f32> = vec![0.0; n];
    let alpha: Vec<f32> = orig.iter().map(|p: &[f32; 4]| p[3]).collect();
    ImageMath::rgba_to_planar_rgb(&orig, &mut r, &mut g, &mut b);
    for i in 0..n {
        assert_eq!(r[i].to_bits(), orig[i][0].to_bits());
        assert_eq!(g[i].to_bits(), orig[i][1].to_bits());
        assert_eq!(b[i].to_bits(), orig[i][2].to_bits());
    }
    let mut roundtrip: Vec<[f32; 4]> = vec![[0.0; 4]; n];
    ImageMath::planar_rgb_to_rgba(&r, &g, &b, Some(&alpha), &mut roundtrip);
    for i in 0..n {
        for c in 0..4 {
            assert_eq!(roundtrip[i][c].to_bits(), orig[i][c].to_bits());
        }
    }
    let mut opaque: Vec<[f32; 4]> = vec![[0.0; 4]; n];
    ImageMath::planar_rgb_to_rgba(&r, &g, &b, None, &mut opaque);
    assert!(opaque.iter().all(|p: &[f32; 4]| p[3] == 1.0));
    let mut work: Vec<[f32; 4]> = orig.clone();
    ImageMath::premultiply_rgba_in_place(&mut work);
    for i in 0..n {
        let a: f32 = orig[i][3];
        assert!((work[i][0] - orig[i][0] * a).abs() < 1.0e-6);
        assert!((work[i][1] - orig[i][1] * a).abs() < 1.0e-6);
        assert!((work[i][2] - orig[i][2] * a).abs() < 1.0e-6);
        assert_eq!(work[i][3], a);
    }
    ImageMath::unpremultiply_rgba_in_place(&mut work);
    for i in 0..n {
        assert!((work[i][0] - orig[i][0]).abs() < 1.0e-4);
        assert!((work[i][1] - orig[i][1]).abs() < 1.0e-4);
        assert!((work[i][2] - orig[i][2]).abs() < 1.0e-4);
        assert_eq!(work[i][3], orig[i][3]);
    }
    let mut edge: Vec<[f32; 4]> = vec![
        [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 0.0],
        [0.5, 0.6, 0.7, f32::NAN],
        [1.0e38, -1.0e38, 1.0e38, 0.01],
        [0.8, 0.4, 0.2, 1.0e-8],
        [0.8, 0.4, 0.2, -0.5],
        [0.8, 0.4, 0.2, 2.5],
    ];
    let mut edge_u: Vec<[f32; 4]> = edge.clone();
    ImageMath::premultiply_rgba_in_place(&mut edge);
    assert!(
        edge.iter().all(
            |p: &[f32; 4]| p.iter().all(|c: &f32| c.is_finite()) && (0.0..=1.0).contains(&p[3])
        )
    );
    ImageMath::unpremultiply_rgba_in_place(&mut edge_u);
    assert!(
        edge_u.iter().all(
            |p: &[f32; 4]| p.iter().all(|c: &f32| c.is_finite()) && (0.0..=1.0).contains(&p[3])
        )
    );
}

#[test]
fn math_wave5_perf_benchmark() {
    let (w4, h4): (usize, usize) = if cfg!(debug_assertions) {
        (128, 72)
    } else {
        (3840, 2160)
    };
    let flow_n: usize = if cfg!(debug_assertions) { 64 } else { 512 };
    let n4: usize = w4 * h4;
    let plane4: Vec<f32> = (0..n4)
        .map(|i: usize| ((i * 37) % 1024) as f32 / 1024.0)
        .collect();
    let t0: Instant = Instant::now();
    let g_pyr: Vec<(Vec<f32>, usize, usize)> =
        ImageMath::build_gaussian_pyramid(black_box(&plane4), w4, h4, 6).unwrap();
    let gpyr_ms: f64 = t0.elapsed().as_secs_f64() * 1000.0;
    let t1: Instant = Instant::now();
    let l_pyr: Vec<(Vec<f32>, usize, usize)> =
        ImageMath::build_laplacian_pyramid(black_box(&plane4), w4, h4, 6).unwrap();
    let lpyr_ms: f64 = t1.elapsed().as_secs_f64() * 1000.0;
    let flow_ref: Vec<f32> = (0..flow_n * flow_n)
        .map(|i: usize| {
            eval_synthetic_scene(
                (i % flow_n) as f64,
                (i / flow_n) as f64,
                flow_n as f64,
                flow_n as f64,
            )
        })
        .collect();
    let flow_tgt: Vec<f32> = (0..flow_n * flow_n)
        .map(|i: usize| {
            eval_synthetic_scene(
                (i % flow_n) as f64 - 2.5,
                (i / flow_n) as f64 + 1.5,
                flow_n as f64,
                flow_n as f64,
            )
        })
        .collect();
    let t2: Instant = Instant::now();
    let flow: FlowField = ImageMath::optical_flow_pyramidal(
        black_box(&flow_ref),
        black_box(&flow_tgt),
        flow_n,
        flow_n,
        4,
        4,
    )
    .unwrap();
    let flow_ms: f64 = t2.elapsed().as_secs_f64() * 1000.0;
    let raw_a: Vec<f32> = (0..n4 * 4)
        .map(|i: usize| {
            if i % 4 == 3 {
                0.85
            } else {
                ((i * 29) % 256) as f32 / 255.0
            }
        })
        .collect();
    let raw_b: Vec<f32> = raw_a
        .iter()
        .enumerate()
        .map(|(i, &v): (usize, &f32)| if i % 4 == 3 { v } else { (v + 0.02).min(1.0) })
        .collect();
    let img_a: Rgba32FImage = Rgba32FImage::from_raw(w4 as u32, h4 as u32, raw_a).unwrap();
    let img_b: Rgba32FImage = Rgba32FImage::from_raw(w4 as u32, h4 as u32, raw_b).unwrap();
    let t3: Instant = Instant::now();
    let ssim: f32 = ImageMath::ssim_rgba(black_box(&img_a), black_box(&img_b)).unwrap();
    let ssim_ms: f64 = t3.elapsed().as_secs_f64() * 1000.0;
    let t4: Instant = Instant::now();
    let psnr: f32 = ImageMath::psnr_rgba(black_box(&img_a), black_box(&img_b)).unwrap();
    let psnr_ms: f64 = t4.elapsed().as_secs_f64() * 1000.0;
    let t5: Instant = Instant::now();
    let de: (f32, f32, f32) =
        ImageMath::delta_e_2000_stats(black_box(&img_a), black_box(&img_b)).unwrap();
    let de_ms: f64 = t5.elapsed().as_secs_f64() * 1000.0;
    let mut rgba_buf: Vec<[f32; 4]> = vec![[0.5, 0.3, 0.8, 0.75]; n4];
    let mut pr: Vec<f32> = vec![0.0; n4];
    let mut pg: Vec<f32> = vec![0.0; n4];
    let mut pb: Vec<f32> = vec![0.0; n4];
    ImageMath::rgba_to_planar_rgb(&rgba_buf, &mut pr, &mut pg, &mut pb);
    ImageMath::planar_rgb_to_rgba(&pr, &pg, &pb, None, &mut rgba_buf);
    let t6: Instant = Instant::now();
    ImageMath::rgba_to_planar_rgb(black_box(&rgba_buf), &mut pr, &mut pg, &mut pb);
    let to_pl_ms: f64 = t6.elapsed().as_secs_f64() * 1000.0;
    let t7: Instant = Instant::now();
    ImageMath::planar_rgb_to_rgba(
        black_box(&pr),
        black_box(&pg),
        black_box(&pb),
        None,
        &mut rgba_buf,
    );
    let to_rg_ms: f64 = t7.elapsed().as_secs_f64() * 1000.0;
    let t8: Instant = Instant::now();
    ImageMath::premultiply_rgba_in_place(black_box(&mut rgba_buf));
    let pre_ms: f64 = t8.elapsed().as_secs_f64() * 1000.0;
    let t9: Instant = Instant::now();
    ImageMath::unpremultiply_rgba_in_place(black_box(&mut rgba_buf));
    let unpre_ms: f64 = t9.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(g_pyr.len(), l_pyr.len());
    assert!(
        flow.get_dx()[0].is_finite() && ssim.is_finite() && psnr.is_finite() && de.0.is_finite()
    );
    println!(
        "[bench:math-w5] {}x{} gpyr6: {:.2}ms | lpyr6: {:.2}ms | flow({}^2): {:.2}ms | ssim: {:.2}ms | psnr: {:.2}ms | de2000: {:.2}ms | to_planar: {:.2}ms | to_rgba: {:.2}ms | premul: {:.2}ms | unpremul: {:.2}ms",
        w4,
        h4,
        gpyr_ms,
        lpyr_ms,
        flow_n,
        flow_ms,
        ssim_ms,
        psnr_ms,
        de_ms,
        to_pl_ms,
        to_rg_ms,
        pre_ms,
        unpre_ms,
    );
}

fn oracle_median_window(plane: &[f32], width: usize, height: usize, radius: usize) -> Vec<f32> {
    let mut out: Vec<f32> = vec![0.0; width * height];
    let r_i: isize = radius as isize;
    let w_last: isize = (width - 1) as isize;
    let h_last: isize = (height - 1) as isize;
    let mut win: Vec<f32> = Vec::with_capacity((2 * radius + 1) * (2 * radius + 1));
    for y in 0..height {
        for x in 0..width {
            win.clear();
            for dy in -r_i..=r_i {
                let sy: usize = (y as isize + dy).clamp(0, h_last) as usize;
                for dx in -r_i..=r_i {
                    let sx: usize = (x as isize + dx).clamp(0, w_last) as usize;
                    let v: f32 = plane[sy * width + sx];
                    win.push(if v.is_finite() { v } else { 0.0 });
                }
            }
            win.sort_by(|a: &f32, b: &f32| a.total_cmp(b));
            out[y * width + x] = win[win.len() / 2];
        }
    }
    out
}

fn oracle_poisson_max_residual(
    target: &Rgba32FImage,
    source: &Rgba32FImage,
    blended: &Rgba32FImage,
    mask: &[bool],
    mixed: bool,
) -> f64 {
    let w: usize = target.width() as usize;
    let h: usize = target.height() as usize;
    let raw_t: &[f32] = target.as_raw();
    let raw_s: &[f32] = source.as_raw();
    let raw_f: &[f32] = blended.as_raw();
    let mut max_res: f64 = 0.0;
    for y in 0..h {
        for x in 0..w {
            let idx: usize = y * w + x;
            if !mask[idx] {
                continue;
            }
            for c in 0..3 {
                let f_p: f64 = f64::from(raw_f[idx * 4 + c]);
                let t_p: f64 = f64::from(raw_t[idx * 4 + c]);
                let s_p: f64 = f64::from(raw_s[idx * 4 + c]);
                let mut lhs: f64 = 0.0;
                let mut rhs: f64 = 0.0;
                for (nx_i, ny_i) in [
                    (x as isize - 1, y as isize),
                    (x as isize + 1, y as isize),
                    (x as isize, y as isize - 1),
                    (x as isize, y as isize + 1),
                ] {
                    if nx_i >= 0 && ny_i >= 0 && (nx_i as usize) < w && (ny_i as usize) < h {
                        let q: usize = ny_i as usize * w + nx_i as usize;
                        let f_q: f64 = f64::from(raw_f[q * 4 + c]);
                        let dt: f64 = t_p - f64::from(raw_t[q * 4 + c]);
                        let ds: f64 = s_p - f64::from(raw_s[q * 4 + c]);
                        let g_pq: f64 = if mixed && dt.abs() > ds.abs() { dt } else { ds };
                        lhs += f_p - f_q;
                        rhs += g_pq;
                    }
                }
                let res: f64 = (lhs - rhs).abs();
                if res > max_res {
                    max_res = res;
                }
            }
        }
    }
    max_res
}

#[test]
fn median_3x3_and_5x5_match_exact_sorted_oracles_and_01_principle() {
    for bits in 0_u32..512 {
        let mut pat: Vec<f32> = vec![0.0; 9];
        for (i, slot) in pat.iter_mut().enumerate() {
            *slot = if ((bits >> i) & 1) != 0 { 1.0 } else { 0.0 };
        }
        let got: Vec<f32> = ImageMath::median_3x3_plane(&pat, 3, 3).unwrap();
        let exp: f32 = if bits.count_ones() >= 5 { 1.0 } else { 0.0 };
        assert_eq!(got[4], exp, "0-1 principle failed for mask {bits:#011b}");
    }
    let specials: [f32; 8] = [
        -1.0e38,
        -0.5,
        0.0,
        0.25,
        1.0e38,
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
    ];
    for (w, h) in [(1, 1), (1, 7), (7, 1), (2, 3), (5, 5), (17, 13), (64, 48)] {
        let plane: Vec<f32> = (0..w * h)
            .map(|i: usize| {
                if i.is_multiple_of(29) {
                    specials[(i / 29) % specials.len()]
                } else {
                    (((i * 97 + 13) % 211) as f32 - 100.0) * 0.125
                }
            })
            .collect();
        let m3: Vec<f32> = ImageMath::median_3x3_plane(&plane, w, h).unwrap();
        let o3: Vec<f32> = oracle_median_window(&plane, w, h, 1);
        for (idx, (&g, &e)) in m3.iter().zip(o3.iter()).enumerate() {
            assert_eq!(
                g.to_bits(),
                e.to_bits(),
                "median3x3 ({w}x{h}) bit mismatch at {idx}: got={g} exp={e}"
            );
        }
        let m5: Vec<f32> = ImageMath::median_5x5_plane(&plane, w, h).unwrap();
        let o5: Vec<f32> = oracle_median_window(&plane, w, h, 2);
        for (idx, (&g, &e)) in m5.iter().zip(o5.iter()).enumerate() {
            assert_eq!(
                g.to_bits(),
                e.to_bits(),
                "median5x5 ({w}x{h}) bit mismatch at {idx}: got={g} exp={e}"
            );
        }
    }
    assert!(ImageMath::median_3x3_plane(&[], 0, 0).unwrap().is_empty());
    assert!(ImageMath::median_5x5_plane(&[], 0, 0).unwrap().is_empty());
    assert!(ImageMath::median_3x3_plane(&[0.0; 5], 3, 3).is_err());
    assert!(ImageMath::median_5x5_plane(&[0.0; 5], 3, 3).is_err());
}

#[test]
fn clahe_plane_enhances_local_contrast_preserves_constants_and_bounds() {
    let w: usize = 64;
    let h: usize = 64;
    for c_val in [0.5_f32, -12.3, 1.0e38] {
        let flat: Vec<f32> = vec![c_val; w * h];
        let out: Vec<f32> = ImageMath::clahe_plane(&flat, w, h, (4, 4), 2.5).unwrap();
        assert!(
            out.iter().all(|&v: &f32| (v - c_val).abs() == 0.0),
            "constant field drifted for {c_val}"
        );
    }
    let ramp: Vec<f32> = (0..w * h)
        .map(|i: usize| (i % w) as f32 / (w - 1) as f32)
        .collect();
    let id_out: Vec<f32> = ImageMath::clahe_plane(&ramp, w, h, (4, 4), 1.0).unwrap();
    for (i, (&g, &e)) in id_out.iter().zip(ramp.iter()).enumerate() {
        assert!(
            (g - e).abs() < 1.0e-3,
            "clip_limit=1.0 should be near-identity at {i}: got={g} exp={e}"
        );
    }
    let mut low_c: Vec<f32> = (0..w * h)
        .map(|i: usize| 0.40 + 0.20 * ((i % w) as f32 / (w - 1) as f32))
        .collect();
    low_c[0] = 0.0;
    low_c[w * h - 1] = 1.0;
    let enh_global: Vec<f32> = ImageMath::clahe_plane(&low_c, w, h, (1, 1), 3.0).unwrap();
    assert!(
        enh_global
            .iter()
            .all(|&v: &f32| v.is_finite() && (0.0..=1.0).contains(&v))
    );
    let row_y: usize = 32;
    let in_span: f32 = low_c[row_y * w + 56] - low_c[row_y * w + 8];
    let out_span_g: f32 = enh_global[row_y * w + 56] - enh_global[row_y * w + 8];
    assert!(
        out_span_g > in_span * 2.0,
        "global CLAHE failed to expand contrast: in_span={in_span} out_span={out_span_g}"
    );
    let enh_tiled: Vec<f32> = ImageMath::clahe_plane(&low_c, w, h, (4, 4), 3.0).unwrap();
    assert!(
        enh_tiled
            .iter()
            .all(|&v: &f32| v.is_finite() && (0.0..=1.0).contains(&v))
    );
    let mut local_tex: Vec<f32> = (0..w * h)
        .map(|i: usize| {
            let x: f32 = (i % w) as f32;
            let y: f32 = (i / w) as f32;
            0.45 + 0.05 * (x * 0.55).sin() * (y * 0.55).cos()
        })
        .collect();
    local_tex[0] = 0.0;
    local_tex[w * h - 1] = 1.0;
    let enh_tex: Vec<f32> = ImageMath::clahe_plane(&local_tex, w, h, (4, 4), 3.0).unwrap();
    let mut in_lo: f32 = f32::INFINITY;
    let mut in_hi: f32 = f32::NEG_INFINITY;
    let mut out_lo: f32 = f32::INFINITY;
    let mut out_hi: f32 = f32::NEG_INFINITY;
    for y in 16..48 {
        for x in 16..48 {
            let idx: usize = y * w + x;
            in_lo = in_lo.min(local_tex[idx]);
            in_hi = in_hi.max(local_tex[idx]);
            out_lo = out_lo.min(enh_tex[idx]);
            out_hi = out_hi.max(enh_tex[idx]);
        }
    }
    assert!(
        (out_hi - out_lo) > (in_hi - in_lo) * 2.2,
        "tiled CLAHE failed to expand local texture contrast: in={} out={}",
        in_hi - in_lo,
        out_hi - out_lo
    );
    for x in 1..w {
        assert!(
            enh_global[row_y * w + x] + 1.0e-5 >= enh_global[row_y * w + x - 1],
            "CLAHE broke ramp monotonicity at x={x}"
        );
    }
    let mut max_step: f32 = 0.0;
    for x in 1..w {
        let d: f32 = (enh_tiled[row_y * w + x] - enh_tiled[row_y * w + x - 1]).abs();
        if d > max_step {
            max_step = d;
        }
    }
    assert!(
        max_step < 0.06,
        "CLAHE tile boundary seam too harsh: {max_step}"
    );
    assert!(
        ImageMath::clahe_plane(&[], 0, 0, (4, 4), 2.0)
            .unwrap()
            .is_empty()
    );
    let zero_grid: Vec<f32> = ImageMath::clahe_plane(&ramp, w, h, (0, 0), 2.0).unwrap();
    assert_eq!(zero_grid.len(), w * h);
    let tiny_span: Vec<f32> = ramp.iter().map(|&v: &f32| v * 1.0e-30).collect();
    let tiny_out: Vec<f32> = ImageMath::clahe_plane(&tiny_span, w, h, (2, 2), 2.5).unwrap();
    assert!(
        tiny_out
            .iter()
            .all(|v: &f32| v.is_finite() && *v >= 0.0 && *v <= 1.0e-29)
    );
    for bad_clip in [0.0_f32, -2.0, f32::NAN, f32::INFINITY] {
        let out_c: Vec<f32> = ImageMath::clahe_plane(&ramp, w, h, (4, 4), bad_clip).unwrap();
        assert!(out_c.iter().all(|v: &f32| v.is_finite()));
    }
    assert!(ImageMath::clahe_plane(&ramp[..10], w, h, (4, 4), 2.0).is_err());
}

#[test]
fn warp_perspective_and_lens_distortion_match_oracles_with_zero_alpha_halo() {
    let w: u32 = 64;
    let h: u32 = 64;
    let grad_img: Rgba32FImage = Rgba32FImage::from_fn(w, h, |x: u32, y: u32| {
        Rgba([
            x as f32 / w as f32,
            y as f32 / h as f32,
            0.25 + 0.5 * ((x + y) as f32 / (w + h) as f32),
            1.0,
        ])
    });
    let eye: [[f64; 3]; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    for bicubic in [false, true] {
        let id_p: Rgba32FImage =
            ImageMath::warp_perspective_rgba(&grad_img, eye, w, h, bicubic).unwrap();
        let id_l: Rgba32FImage =
            ImageMath::warp_lens_distortion_rgba(&grad_img, 0.0, 0.0, 0.0, 0.0, 0.0, bicubic)
                .unwrap();
        for (a, b) in id_p.as_raw().iter().zip(grad_img.as_raw().iter()) {
            assert_eq!(a.to_bits(), b.to_bits());
        }
        for (a, b) in id_l.as_raw().iter().zip(grad_img.as_raw().iter()) {
            assert_eq!(a.to_bits(), b.to_bits());
        }
    }
    let h_proj: [[f64; 3]; 3] = [
        [0.98, -0.05, 4.25],
        [0.04, 0.96, -2.5],
        [0.0012, -0.0008, 1.0],
    ];
    let c00: f64 = h_proj[1][1] * h_proj[2][2] - h_proj[1][2] * h_proj[2][1];
    let c01: f64 = -(h_proj[1][0] * h_proj[2][2] - h_proj[1][2] * h_proj[2][0]);
    let c02: f64 = h_proj[1][0] * h_proj[2][1] - h_proj[1][1] * h_proj[2][0];
    let det_h: f64 = h_proj[0][0] * c00 + h_proj[0][1] * c01 + h_proj[0][2] * c02;
    let c10: f64 = -(h_proj[0][1] * h_proj[2][2] - h_proj[0][2] * h_proj[2][1]);
    let c11: f64 = h_proj[0][0] * h_proj[2][2] - h_proj[0][2] * h_proj[2][0];
    let c12: f64 = -(h_proj[0][0] * h_proj[2][1] - h_proj[0][1] * h_proj[2][0]);
    let c20: f64 = h_proj[0][1] * h_proj[1][2] - h_proj[0][2] * h_proj[1][1];
    let c21: f64 = -(h_proj[0][0] * h_proj[1][2] - h_proj[0][2] * h_proj[1][0]);
    let c22: f64 = h_proj[0][0] * h_proj[1][1] - h_proj[0][1] * h_proj[1][0];
    let h_inv: [[f64; 3]; 3] = [
        [c00 / det_h, c10 / det_h, c20 / det_h],
        [c01 / det_h, c11 / det_h, c21 / det_h],
        [c02 / det_h, c12 / det_h, c22 / det_h],
    ];
    for bicubic in [false, true] {
        let wp: Rgba32FImage =
            ImageMath::warp_perspective_rgba(&grad_img, h_proj, w, h, bicubic).unwrap();
        for y in 12..(h - 12) {
            for x in 12..(w - 12) {
                let fx: f64 = x as f64;
                let fy: f64 = y as f64;
                let sw_d: f64 = h_inv[2][0] * fx + h_inv[2][1] * fy + h_inv[2][2];
                let sx: f64 = (h_inv[0][0] * fx + h_inv[0][1] * fy + h_inv[0][2]) / sw_d;
                let sy: f64 = (h_inv[1][0] * fx + h_inv[1][1] * fy + h_inv[1][2]) / sw_d;
                let exp: [f32; 4] = [
                    (sx / w as f64) as f32,
                    (sy / h as f64) as f32,
                    (0.25 + 0.5 * (sx + sy) / (w + h) as f64) as f32,
                    1.0,
                ];
                let p_got: [f32; 4] = wp.get_pixel(x, y).0;
                for c in 0..4 {
                    assert!(
                        (p_got[c] - exp[c]).abs() < 1.0e-5,
                        "warp_perspective (bicubic={bicubic}) analytical mismatch at ({x},{y}) c={c}: got={} exp={}",
                        p_got[c],
                        exp[c]
                    );
                }
            }
        }
    }
    let solid_over_trans: Rgba32FImage = Rgba32FImage::from_fn(w, h, |x: u32, y: u32| {
        if (16..48).contains(&x) && (16..48).contains(&y) {
            Rgba([0.8, 0.4, 0.2, 1.0])
        } else {
            Rgba([1000.0, 0.0, 0.0, 0.0])
        }
    });
    for bicubic in [false, true] {
        let wp: Rgba32FImage =
            ImageMath::warp_perspective_rgba(&solid_over_trans, h_proj, w, h, bicubic).unwrap();
        let wl: Rgba32FImage = ImageMath::warp_lens_distortion_rgba(
            &solid_over_trans,
            -0.25,
            0.08,
            0.0,
            0.01,
            -0.01,
            bicubic,
        )
        .unwrap();
        for img in [&wp, &wl] {
            for px in img.pixels() {
                assert!(px.0.iter().all(|c: &f32| c.is_finite()));
                assert!((0.0..=1.0).contains(&px.0[3]));
                if px.0[3] > 0.01 {
                    assert!(
                        (px.0[0] - 0.8).abs() < 1.0e-4
                            && (px.0[1] - 0.4).abs() < 1.0e-4
                            && (px.0[2] - 0.2).abs() < 1.0e-4,
                        "alpha ringing or hidden RGB bleed (bicubic={bicubic}): {:?}",
                        px.0
                    );
                }
            }
        }
    }
    let sym_src: Rgba32FImage = Rgba32FImage::from_fn(w, h, |x: u32, y: u32| {
        let dx: f32 = x as f32 - 31.5;
        let dy: f32 = y as f32 - 31.5;
        let r: f32 = (dx * dx + dy * dy).sqrt() / 45.0;
        Rgba([r, 1.0 - r, 0.5, 1.0])
    });
    let sym_out: Rgba32FImage =
        ImageMath::warp_lens_distortion_rgba(&sym_src, -0.2, 0.05, -0.01, 0.0, 0.0, true).unwrap();
    for y in 0..h {
        for x in 0..w {
            let p0: [f32; 4] = sym_out.get_pixel(x, y).0;
            let px: [f32; 4] = sym_out.get_pixel(w - 1 - x, y).0;
            let py: [f32; 4] = sym_out.get_pixel(x, h - 1 - y).0;
            for c in 0..4 {
                assert!((p0[c] - px[c]).abs() < 1.0e-4);
                assert!((p0[c] - py[c]).abs() < 1.0e-4);
            }
        }
    }
    let scaled_eye: [[f64; 3]; 3] = [[2.5, 0.0, 0.0], [0.0, 2.5, 0.0], [0.0, 0.0, 2.5]];
    let id_scaled: Rgba32FImage =
        ImageMath::warp_perspective_rgba(&grad_img, scaled_eye, w, h, true).unwrap();
    assert_eq!(id_scaled.as_raw(), grad_img.as_raw());
    let horizon: [[f64; 3]; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.05, 0.0, 1.0]];
    let hor_out: Rgba32FImage =
        ImageMath::warp_perspective_rgba(&grad_img, horizon, w, h, true).unwrap();
    assert!(hor_out.as_raw().iter().all(|v: &f32| v.is_finite()));
    let rot90: [[f64; 3]; 3] = [
        [0.0, -1.0, (w - 1) as f64],
        [1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0],
    ];
    let rot_out: Rgba32FImage =
        ImageMath::warp_perspective_rgba(&grad_img, rot90, w, h, false).unwrap();
    let p_rot: [f32; 4] = rot_out.get_pixel(w - 1 - 10, 20).0;
    let p_orig: [f32; 4] = grad_img.get_pixel(20, 10).0;
    for c in 0..4 {
        assert!((p_rot[c] - p_orig[c]).abs() < 1.0e-5);
    }
    let singular: [[f64; 3]; 3] = [[1.0, 2.0, 3.0], [2.0, 4.0, 6.0], [0.0, 0.0, 1.0]];
    assert!(ImageMath::warp_perspective_rgba(&grad_img, singular, w, h, true).is_err());
    assert!(ImageMath::warp_perspective_rgba(&grad_img, eye, 0, h, false).is_err());
    assert!(
        ImageMath::warp_lens_distortion_rgba(&grad_img, f64::NAN, 0.0, 0.0, 0.0, 0.0, false)
            .is_err()
    );
}

#[test]
fn solve_poisson_blend_rgba_converges_below_1e4_residual_and_matches_analytical_oracles() {
    let w: u32 = 64;
    let h: u32 = 64;
    let target: Rgba32FImage = Rgba32FImage::from_fn(w, h, |x: u32, y: u32| {
        let fx: f32 = x as f32 / w as f32;
        let fy: f32 = y as f32 / h as f32;
        Rgba([
            0.2 + 0.5 * fx * fx + 0.3 * fy,
            0.4 + 0.2 * fx - 0.1 * fy * fy,
            0.6 - 0.3 * fx * fy,
            0.9,
        ])
    });
    let shifted_src: Rgba32FImage = Rgba32FImage::from_fn(w, h, |x: u32, y: u32| {
        let p: [f32; 4] = target.get_pixel(x, y).0;
        Rgba([p[0] + 0.35, p[1] - 0.2, p[2] + 0.5, 1.0])
    });
    let mut circ_mask: Vec<bool> = vec![false; (w * h) as usize];
    for y in 0..h {
        for x in 0..w {
            let dx: i32 = x as i32 - 32;
            let dy: i32 = y as i32 - 32;
            if dx * dx + dy * dy <= 18 * 18 {
                circ_mask[y as usize * w as usize + x as usize] = true;
            }
        }
    }
    let exact_shift: Rgba32FImage =
        ImageMath::solve_poisson_blend_rgba(&target, &shifted_src, &circ_mask, false).unwrap();
    for (p_got, p_exp) in exact_shift.pixels().zip(target.pixels()) {
        for c in 0..4 {
            assert!(
                (p_got.0[c] - p_exp.0[c]).abs() < 1.0e-4,
                "constant-shift Poisson oracle mismatch c={c}: got={} exp={}",
                p_got.0[c],
                p_exp.0[c]
            );
        }
    }
    let flat_target: Rgba32FImage = Rgba32FImage::from_pixel(w, h, Rgba([0.5, 0.4, 0.3, 1.0]));
    let textured_src: Rgba32FImage = Rgba32FImage::from_fn(w, h, |x: u32, y: u32| {
        let fx: f32 = x as f32 / w as f32;
        let fy: f32 = y as f32 / h as f32;
        Rgba([
            0.8 + 0.3 * (fx * 12.0).sin() * (fy * 10.0).cos(),
            0.2 + 0.4 * fx * (1.0 - fy),
            0.9 - 0.3 * (fx - 0.5) * (fx - 0.5),
            1.0,
        ])
    });
    let blended: Rgba32FImage =
        ImageMath::solve_poisson_blend_rgba(&flat_target, &textured_src, &circ_mask, false)
            .unwrap();
    let res_circ: f64 =
        oracle_poisson_max_residual(&flat_target, &textured_src, &blended, &circ_mask, false);
    assert!(
        res_circ < 1.0e-4,
        "circular Poisson residual too high: {res_circ}"
    );
    let mut edge_mask: Vec<bool> = vec![false; (w * h) as usize];
    for y in 0..24 {
        for x in 0..24 {
            edge_mask[y * w as usize + x] = true;
        }
    }
    let edge_blend: Rgba32FImage =
        ImageMath::solve_poisson_blend_rgba(&flat_target, &textured_src, &edge_mask, false)
            .unwrap();
    let res_edge: f64 =
        oracle_poisson_max_residual(&flat_target, &textured_src, &edge_blend, &edge_mask, false);
    assert!(
        res_edge < 1.0e-4,
        "edge-touching Poisson residual too high: {res_edge}"
    );
    let striped_target: Rgba32FImage = Rgba32FImage::from_fn(w, h, |x: u32, _: u32| {
        let v: f32 = if x == 32 { 0.95 } else { 0.2 };
        Rgba([v, v, v, 1.0])
    });
    let smooth_src: Rgba32FImage = Rgba32FImage::from_pixel(w, h, Rgba([0.6, 0.6, 0.6, 1.0]));
    let mixed_out: Rgba32FImage =
        ImageMath::solve_poisson_blend_rgba(&striped_target, &smooth_src, &circ_mask, true)
            .unwrap();
    let plain_out: Rgba32FImage =
        ImageMath::solve_poisson_blend_rgba(&striped_target, &smooth_src, &circ_mask, false)
            .unwrap();
    let mixed_stripe: f32 =
        (mixed_out.get_pixel(32, 32).0[0] - mixed_out.get_pixel(30, 32).0[0]).abs();
    let plain_stripe: f32 =
        (plain_out.get_pixel(32, 32).0[0] - plain_out.get_pixel(30, 32).0[0]).abs();
    assert!(
        mixed_stripe > 0.4 && plain_stripe < 0.05,
        "mixed gradients failed: mixed_stripe={mixed_stripe} plain_stripe={plain_stripe}"
    );
    let res_mixed: f64 =
        oracle_poisson_max_residual(&striped_target, &smooth_src, &mixed_out, &circ_mask, true);
    assert!(
        res_mixed < 1.0e-4,
        "mixed Poisson residual too high: {res_mixed}"
    );
    let empty_mask: Vec<bool> = vec![false; (w * h) as usize];
    let untouched: Rgba32FImage =
        ImageMath::solve_poisson_blend_rgba(&target, &textured_src, &empty_mask, false).unwrap();
    assert_eq!(untouched.as_raw(), target.as_raw());
    let full_mask: Vec<bool> = vec![true; (w * h) as usize];
    let full_out: Rgba32FImage =
        ImageMath::solve_poisson_blend_rgba(&target, &textured_src, &full_mask, false).unwrap();
    assert!(full_out.as_raw().iter().all(|v: &f32| v.is_finite()));
    let full_mixed: Rgba32FImage =
        ImageMath::solve_poisson_blend_rgba(&target, &textured_src, &full_mask, true).unwrap();
    assert!(full_mixed.as_raw().iter().all(|v: &f32| v.is_finite()));
    let mut two_islands: Vec<bool> = vec![false; (w * h) as usize];
    for y in 6..18 {
        for x in 6..18 {
            two_islands[y * w as usize + x] = true;
        }
    }
    for y in 42..56 {
        for x in 42..56 {
            two_islands[y * w as usize + x] = true;
        }
    }
    let island_out: Rgba32FImage =
        ImageMath::solve_poisson_blend_rgba(&flat_target, &textured_src, &two_islands, false)
            .unwrap();
    let res_islands: f64 = oracle_poisson_max_residual(
        &flat_target,
        &textured_src,
        &island_out,
        &two_islands,
        false,
    );
    assert!(
        res_islands < 1.0e-4,
        "disconnected island residual too high: {res_islands}"
    );
    let mut slit_mask: Vec<bool> = vec![false; (w * h) as usize];
    for y in 8..56 {
        for x in 8..56 {
            if x != 32 {
                slit_mask[y * w as usize + x] = true;
            }
        }
    }
    let slit_out: Rgba32FImage =
        ImageMath::solve_poisson_blend_rgba(&flat_target, &textured_src, &slit_mask, false)
            .unwrap();
    let res_slit: f64 =
        oracle_poisson_max_residual(&flat_target, &textured_src, &slit_out, &slit_mask, false);
    assert!(
        res_slit < 1.0e-4,
        "1px slit Poisson residual too high: {res_slit}"
    );
    let hdr_target: Rgba32FImage =
        Rgba32FImage::from_pixel(32, 32, Rgba([500.0, 250.0, 100.0, 1.0]));
    let hdr_src: Rgba32FImage = Rgba32FImage::from_fn(32, 32, |x: u32, y: u32| {
        Rgba([520.0 + x as f32, 240.0 + y as f32, 110.0, 1.0])
    });
    let mut hdr_mask: Vec<bool> = vec![false; 32 * 32];
    for y in 6..26 {
        for x in 6..26 {
            hdr_mask[y * 32 + x] = true;
        }
    }
    let hdr_out: Rgba32FImage =
        ImageMath::solve_poisson_blend_rgba(&hdr_target, &hdr_src, &hdr_mask, false).unwrap();
    let res_hdr: f64 =
        oracle_poisson_max_residual(&hdr_target, &hdr_src, &hdr_out, &hdr_mask, false);
    assert!(
        res_hdr < 1.0e-4,
        "HDR f64 Poisson residual too high: {res_hdr}"
    );
    let bad_img: Rgba32FImage = Rgba32FImage::from_pixel(8, 8, Rgba([0.0; 4]));
    assert!(ImageMath::solve_poisson_blend_rgba(&target, &bad_img, &circ_mask, false).is_err());
    assert!(
        ImageMath::solve_poisson_blend_rgba(&target, &textured_src, &[true; 5], false).is_err()
    );
}

#[test]
fn solve_poisson_blend_rgba_converges_on_full_canvas_mixed_and_single_anchor_masks() {
    let nw: u32 = 96;
    let nh: u32 = 80;
    let n_tgt: Rgba32FImage = Rgba32FImage::from_fn(nw, nh, |x: u32, y: u32| {
        let fx: f32 = x as f32 / nw as f32;
        let fy: f32 = y as f32 / nh as f32;
        Rgba([
            0.3 + 0.4 * (fx * 9.0).sin() * (fy * 7.0).cos(),
            0.5 + 0.25 * fx - 0.15 * fy,
            0.2 + 0.3 * fy * fy,
            1.0,
        ])
    });
    let n_src: Rgba32FImage = Rgba32FImage::from_fn(nw, nh, |x: u32, y: u32| {
        let fx: f32 = x as f32 / nw as f32;
        let fy: f32 = y as f32 / nh as f32;
        Rgba([
            0.6 + 0.25 * (fx * 13.0).cos() + 0.15 * (fy * 11.0).sin(),
            0.2 + 0.35 * (fx + fy),
            0.7 - 0.2 * (fx * 5.0).sin(),
            1.0,
        ])
    });
    let full_mask: Vec<bool> = vec![true; (nw * nh) as usize];
    let full_mixed: Rgba32FImage =
        ImageMath::solve_poisson_blend_rgba(&n_tgt, &n_src, &full_mask, true).unwrap();
    let res_full_mixed: f64 =
        oracle_poisson_max_residual(&n_tgt, &n_src, &full_mixed, &full_mask, true);
    assert!(
        res_full_mixed < 1.0e-4,
        "full-canvas mixed Poisson residual too high: {res_full_mixed}"
    );
    let mut one_pin_mask: Vec<bool> = vec![true; (nw * nh) as usize];
    one_pin_mask[0] = false;
    for mixed in [false, true] {
        let pin_out: Rgba32FImage =
            ImageMath::solve_poisson_blend_rgba(&n_tgt, &n_src, &one_pin_mask, mixed).unwrap();
        let res_pin: f64 =
            oracle_poisson_max_residual(&n_tgt, &n_src, &pin_out, &one_pin_mask, mixed);
        assert!(
            res_pin < 1.0e-4,
            "all-but-one-pixel Poisson (mixed={mixed}) residual too high: {res_pin}"
        );
        if !mixed {
            let pin_t: [f32; 4] = n_tgt.get_pixel(0, 0).0;
            let pin_s: [f32; 4] = n_src.get_pixel(0, 0).0;
            let mut max_shift_err: f32 = 0.0;
            for y in 0..nh {
                for x in 0..nw {
                    let g: [f32; 4] = pin_out.get_pixel(x, y).0;
                    let s: [f32; 4] = n_src.get_pixel(x, y).0;
                    for c in 0..3 {
                        let exp: f32 = s[c] + (pin_t[c] - pin_s[c]);
                        max_shift_err = max_shift_err.max((g[c] - exp).abs());
                    }
                }
            }
            assert!(
                max_shift_err < 1.0e-4,
                "all-but-one-pixel exact source+const shift mismatch: {max_shift_err}"
            );
        }
    }
}

#[test]
fn solve_poisson_blend_rgba_is_scale_invariant_across_dark_sdr_faint_and_hdr() {
    let dw: u32 = if cfg!(debug_assertions) { 128 } else { 1024 };
    let dh: u32 = if cfg!(debug_assertions) { 64 } else { 512 };
    let dark_tgt: Rgba32FImage = Rgba32FImage::from_pixel(dw, dh, Rgba([0.01, 0.01, 0.01, 1.0]));
    let dark_src: Rgba32FImage = Rgba32FImage::from_fn(dw, dh, |x: u32, _: u32| {
        let v: f32 = (0.01 + 0.005 * (consts::PI * (x as f64 + 0.5) / dw as f64).cos()) as f32;
        Rgba([v, v, v, 1.0])
    });
    let dark_mask: Vec<bool> = vec![true; (dw * dh) as usize];
    let dark_out: Rgba32FImage =
        ImageMath::solve_poisson_blend_rgba(&dark_tgt, &dark_src, &dark_mask, true).unwrap();
    let mut max_dark_err: f32 = 0.0;
    for (p_got, p_exp) in dark_out.pixels().zip(dark_src.pixels()) {
        for c in 0..3 {
            max_dark_err = max_dark_err.max((p_got.0[c] - p_exp.0[c]).abs());
        }
    }
    assert!(
        max_dark_err < 1.0e-5,
        "dark-shadow SDR smooth cosine mismatch: {max_dark_err}"
    );
    let fw: u32 = 64;
    let fh: u32 = 64;
    let mut pin_mask: Vec<bool> = vec![true; (fw * fh) as usize];
    pin_mask[0] = false;
    let mut box_mask: Vec<bool> = vec![false; (fw * fh) as usize];
    for y in 12..52 {
        for x in 12..52 {
            box_mask[y * fw as usize + x] = true;
        }
    }
    for scale in [1.0e-7_f32, 1.0e-5_f32] {
        let f_tgt: Rgba32FImage =
            Rgba32FImage::from_pixel(fw, fh, Rgba([scale, scale, scale, 1.0]));
        let f_src: Rgba32FImage = Rgba32FImage::from_fn(fw, fh, |x: u32, y: u32| {
            let fx: f32 = x as f32 / fw as f32;
            let fy: f32 = y as f32 / fh as f32;
            let mod_v: f32 = 2.0 + 0.3 * (fx * 8.0).sin() * (fy * 6.0).cos();
            Rgba([scale * 2.0, scale * mod_v, scale * (1.5 + 0.5 * fx), 1.0])
        });
        for (mask_ref, is_pin) in [(&pin_mask, true), (&box_mask, false)] {
            for mixed in [false, true] {
                let f_out: Rgba32FImage =
                    ImageMath::solve_poisson_blend_rgba(&f_tgt, &f_src, mask_ref, mixed).unwrap();
                let rel_res: f64 =
                    oracle_poisson_max_residual(&f_tgt, &f_src, &f_out, mask_ref, mixed)
                        / f64::from(scale);
                assert!(
                    rel_res < 1.0e-4,
                    "faint linear (scale={scale:e}, pin={is_pin}, mixed={mixed}) rel_res={rel_res}"
                );
                if is_pin && !mixed {
                    let center_r: f32 = f_out.get_pixel(fw / 2, fh / 2).0[0];
                    let rel_err: f32 = (center_r - scale).abs() / scale;
                    assert!(
                        rel_err < 1.0e-3,
                        "faint pin shift error (scale={scale:e}): got={center_r:e} exp={scale:e} rel={rel_err}"
                    );
                }
            }
        }
    }
    let hdr_scale: f32 = 1.0e20;
    let h_tgt: Rgba32FImage =
        Rgba32FImage::from_pixel(fw, fh, Rgba([hdr_scale, hdr_scale, hdr_scale, 1.0]));
    let h_src: Rgba32FImage = Rgba32FImage::from_fn(fw, fh, |x: u32, y: u32| {
        let fx: f32 = x as f32 / fw as f32;
        let fy: f32 = y as f32 / fh as f32;
        let v: f32 = hdr_scale * (1.2 + 0.3 * (fx * 10.0).sin() * (fy * 8.0).cos());
        Rgba([v, hdr_scale * (0.8 + 0.4 * fx), hdr_scale * 1.5, 1.0])
    });
    let h_out: Rgba32FImage =
        ImageMath::solve_poisson_blend_rgba(&h_tgt, &h_src, &box_mask, false).unwrap();
    assert!(h_out.as_raw().iter().all(|v: &f32| v.is_finite()));
    let hdr_rel_res: f64 = oracle_poisson_max_residual(&h_tgt, &h_src, &h_out, &box_mask, false)
        / f64::from(hdr_scale);
    assert!(
        hdr_rel_res < 1.0e-5,
        "extreme HDR 1e20 Poisson rel_res={hdr_rel_res}"
    );
}

#[test]
fn math_wave6_perf_benchmark() {
    let (w4, h4): (usize, usize) = if cfg!(debug_assertions) {
        (128, 72)
    } else {
        (3840, 2160)
    };
    let p_n: usize = if cfg!(debug_assertions) { 64 } else { 512 };
    let n4: usize = w4 * h4;
    let plane4: Vec<f32> = (0..n4)
        .map(|i: usize| ((i * 37) % 1024) as f32 / 1024.0)
        .collect();
    let t0: Instant = Instant::now();
    let m3: Vec<f32> = ImageMath::median_3x3_plane(black_box(&plane4), w4, h4).unwrap();
    let m3_ms: f64 = t0.elapsed().as_secs_f64() * 1000.0;
    let t1: Instant = Instant::now();
    let m5: Vec<f32> = ImageMath::median_5x5_plane(black_box(&plane4), w4, h4).unwrap();
    let m5_ms: f64 = t1.elapsed().as_secs_f64() * 1000.0;
    let t2: Instant = Instant::now();
    let cl: Vec<f32> = ImageMath::clahe_plane(black_box(&plane4), w4, h4, (8, 8), 2.5).unwrap();
    let cl_ms: f64 = t2.elapsed().as_secs_f64() * 1000.0;
    let raw4: Vec<f32> = (0..n4 * 4)
        .map(|i: usize| {
            if i % 4 == 3 {
                1.0
            } else {
                ((i * 29) % 256) as f32 / 255.0
            }
        })
        .collect();
    let img4: Rgba32FImage = Rgba32FImage::from_raw(w4 as u32, h4 as u32, raw4).unwrap();
    let h_mat: [[f64; 3]; 3] = [
        [0.98, -0.02, 24.0],
        [0.015, 0.99, -12.0],
        [1.5e-5, -1.0e-5, 1.0],
    ];
    let t3: Instant = Instant::now();
    let wp_lin: Rgba32FImage =
        ImageMath::warp_perspective_rgba(black_box(&img4), h_mat, w4 as u32, h4 as u32, false)
            .unwrap();
    let wp_lin_ms: f64 = t3.elapsed().as_secs_f64() * 1000.0;
    let t4: Instant = Instant::now();
    let wp_bic: Rgba32FImage =
        ImageMath::warp_perspective_rgba(black_box(&img4), h_mat, w4 as u32, h4 as u32, true)
            .unwrap();
    let wp_bic_ms: f64 = t4.elapsed().as_secs_f64() * 1000.0;
    let t5: Instant = Instant::now();
    let wl_lin: Rgba32FImage = ImageMath::warp_lens_distortion_rgba(
        black_box(&img4),
        -0.18,
        0.04,
        -0.01,
        0.002,
        -0.001,
        false,
    )
    .unwrap();
    let wl_lin_ms: f64 = t5.elapsed().as_secs_f64() * 1000.0;
    let t6: Instant = Instant::now();
    let wl_bic: Rgba32FImage = ImageMath::warp_lens_distortion_rgba(
        black_box(&img4),
        -0.18,
        0.04,
        -0.01,
        0.002,
        -0.001,
        true,
    )
    .unwrap();
    let wl_bic_ms: f64 = t6.elapsed().as_secs_f64() * 1000.0;
    let p_tgt: Rgba32FImage =
        Rgba32FImage::from_pixel(p_n as u32, p_n as u32, Rgba([0.4, 0.5, 0.6, 1.0]));
    let p_src: Rgba32FImage = Rgba32FImage::from_fn(p_n as u32, p_n as u32, |x: u32, y: u32| {
        let fx: f32 = x as f32 / p_n as f32;
        let fy: f32 = y as f32 / p_n as f32;
        Rgba([
            0.7 + 0.25 * (fx * 14.0).sin() * (fy * 12.0).cos(),
            0.3 + 0.35 * fx,
            0.8 - 0.3 * fy,
            1.0,
        ])
    });
    let mut p_mask: Vec<bool> = vec![false; p_n * p_n];
    let pad: usize = p_n / 16;
    for y in pad..(p_n - pad) {
        for x in pad..(p_n - pad) {
            p_mask[y * p_n + x] = true;
        }
    }
    let t7: Instant = Instant::now();
    let p_out: Rgba32FImage = ImageMath::solve_poisson_blend_rgba(
        black_box(&p_tgt),
        black_box(&p_src),
        black_box(&p_mask),
        false,
    )
    .unwrap();
    let p_ms: f64 = t7.elapsed().as_secs_f64() * 1000.0;
    let p_res: f64 = oracle_poisson_max_residual(&p_tgt, &p_src, &p_out, &p_mask, false);
    assert!(p_res < 1.0e-4, "poisson({p_n}^2) residual={p_res}");
    assert!(
        m3[0].is_finite()
            && m5[0].is_finite()
            && cl[0].is_finite()
            && wp_lin.as_raw()[0].is_finite()
            && wp_bic.as_raw()[0].is_finite()
            && wl_lin.as_raw()[0].is_finite()
            && wl_bic.as_raw()[0].is_finite()
    );
    println!(
        "[bench:math-w6] {}x{} med3: {:.2}ms | med5: {:.2}ms | clahe: {:.2}ms | persp(lin/bic): {:.2}/{:.2}ms | lens(lin/bic): {:.2}/{:.2}ms | poisson({}^2): {:.2}ms (res={:.2e})",
        w4, h4, m3_ms, m5_ms, cl_ms, wp_lin_ms, wp_bic_ms, wl_lin_ms, wl_bic_ms, p_n, p_ms, p_res,
    );
}
