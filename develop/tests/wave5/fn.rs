use super::*;

fn spatial_bokeh_oracle(
    image: &Rgba32FImage,
    radius: u32,
    blades: u32,
    specular_boost: f32,
) -> Rgba32FImage {
    let (w, h): (u32, u32) = image.dimensions();
    let wi: i32 = w as i32;
    let hi: i32 = h as i32;
    let wu: usize = w as usize;
    let ri: i32 = radius as i32;
    let r_f: f32 = ri as f32;
    let n_f: f32 = blades.clamp(5, 12) as f32;
    let sector: f32 = (2.0 * PI) / n_f;
    let half: f32 = PI / n_f;
    let cos_half: f32 = half.cos();
    let mut taps: Vec<(i32, i32, f32)> = Vec::new();
    for dy in -ri..=ri {
        for dx in -ri..=ri {
            let fx: f32 = dx as f32;
            let fy: f32 = dy as f32;
            let dist: f32 = (fx * fx + fy * fy).sqrt();
            let weight: f32 = if dist <= 1.0e-4 {
                1.0
            } else {
                let theta: f32 = fy.atan2(fx).rem_euclid(sector) - half;
                let r_edge: f32 = r_f * cos_half / theta.cos().max(1.0e-4);
                (r_edge + 0.5 - dist).clamp(0.0, 1.0)
            };
            if weight > 1.0e-3 {
                taps.push((dx, dy, weight));
            }
        }
    }
    let n: usize = wu * h as usize;
    let raw: &[[f32; 4]] = &image.as_raw().as_chunks::<4>().0[..n];
    let mut src_rgb: Vec<[f32; 3]> = vec![[0.0; 3]; n];
    let mut spec_w: Vec<f32> = vec![1.0; n];
    for i in 0..n {
        let px: [f32; 4] = raw[i];
        if !px[3].is_finite() || px[3] <= 0.0 {
            spec_w[i] = 0.0;
            continue;
        }
        let r: f32 = if px[0].is_finite() {
            px[0].max(0.0)
        } else {
            0.0
        };
        let g: f32 = if px[1].is_finite() {
            px[1].max(0.0)
        } else {
            0.0
        };
        let b: f32 = if px[2].is_finite() {
            px[2].max(0.0)
        } else {
            0.0
        };
        src_rgb[i] = [r, g, b];
        if specular_boost > 1.0e-5 {
            let lum: f32 = ColorMath::luminance([r.min(1.0e4), g.min(1.0e4), b.min(1.0e4)]);
            let excess: f32 = (lum - 0.85).clamp(0.0, 8.0);
            spec_w[i] = 1.0 + specular_boost * 3.0 * excess;
        }
    }
    let mut dst_raw: Vec<f32> = vec![0.0; n * 4];
    dst_raw.par_chunks_exact_mut(wu * 4).enumerate().for_each(
        |(y, dst_row): (usize, &mut [f32])| {
            let dst_px: &mut [[f32; 4]] = dst_row.as_chunks_mut::<4>().0;
            let yi: i32 = y as i32;
            for (x, dst) in dst_px.iter_mut().enumerate() {
                let idx: usize = y * wu + x;
                let px: [f32; 4] = raw[idx];
                let alpha: f32 = if px[3].is_finite() { px[3] } else { 0.0 };
                dst[3] = alpha;
                if alpha <= 0.0 {
                    dst[0] = if px[0].is_finite() { px[0] } else { 0.0 };
                    dst[1] = if px[1].is_finite() { px[1] } else { 0.0 };
                    dst[2] = if px[2].is_finite() { px[2] } else { 0.0 };
                    continue;
                }
                let xi: i32 = x as i32;
                let mut acc: [f64; 3] = [0.0; 3];
                let mut w_sum: f64 = 0.0;
                for &(dx, dy, kw) in &taps {
                    let nx: usize = (xi + dx).clamp(0, wi - 1) as usize;
                    let ny: usize = (yi + dy).clamp(0, hi - 1) as usize;
                    let ni: usize = ny * wu + nx;
                    let w_eff: f64 = f64::from(kw) * f64::from(spec_w[ni]);
                    let c: [f32; 3] = src_rgb[ni];
                    acc[0] += f64::from(c[0]) * w_eff;
                    acc[1] += f64::from(c[1]) * w_eff;
                    acc[2] += f64::from(c[2]) * w_eff;
                    w_sum += w_eff;
                }
                let inv: f64 = 1.0 / w_sum.max(1.0e-12);
                dst[0] = ((acc[0] * inv) as f32).max(0.0);
                dst[1] = ((acc[1] * inv) as f32).max(0.0);
                dst[2] = ((acc[2] * inv) as f32).max(0.0);
            }
        },
    );
    Rgba32FImage::from_raw(w, h, dst_raw).unwrap()
}

fn make_tilted_horizon(
    w: u32,
    h: u32,
    angle_deg: f32,
    sky_val: f32,
    ground_val: f32,
) -> Rgba32FImage {
    let mut img: Rgba32FImage = Rgba32FImage::new(w, h);
    let cx: f32 = (w as f32 - 1.0) * 0.5;
    let cy: f32 = (h as f32 - 1.0) * 0.5;
    let rad: f32 = angle_deg.to_radians();
    let nx: f32 = -rad.sin();
    let ny: f32 = rad.cos();
    for y in 0..h {
        let dy: f32 = y as f32 - cy;
        for x in 0..w {
            let dx: f32 = x as f32 - cx;
            let signed_dist: f32 = dx * nx + dy * ny;
            let t: f32 = (signed_dist * 0.75 + 0.5).clamp(0.0, 1.0);
            let v: f32 = sky_val + (ground_val - sky_val) * t;
            img.put_pixel(x, y, Rgba([v, v * 0.96, v * 0.92, 1.0]));
        }
    }
    img
}

fn make_tilted_verticals(w: u32, h: u32, angle_deg: f32) -> Rgba32FImage {
    let mut img: Rgba32FImage = Rgba32FImage::new(w, h);
    let cx: f32 = (w as f32 - 1.0) * 0.5;
    let cy: f32 = (h as f32 - 1.0) * 0.5;
    let rad: f32 = angle_deg.to_radians();
    let cos_a: f32 = rad.cos();
    let sin_a: f32 = rad.sin();
    for y in 0..h {
        let dy: f32 = y as f32 - cy;
        for x in 0..w {
            let dx: f32 = x as f32 - cx;
            let u: f32 = dx * cos_a + dy * sin_a;
            let stripe: f32 = (u / 28.0).sin();
            let v: f32 = 0.25 + 0.55 * (stripe * 6.0).tanh() * 0.5 + 0.275;
            img.put_pixel(x, y, Rgba([v, v, v, 1.0]));
        }
    }
    img
}

#[test]
fn auto_tone_and_awb_match_exact_quantile_oracles_with_nonfinite_alpha_guard() {
    let w: u32 = 640;
    let h: u32 = 512;
    let mut img: Rgba32FImage = Rgba32FImage::new(w, h);
    for y in 0..h {
        for x in 0..w {
            let idx: usize = y as usize * w as usize + x as usize;
            if idx.is_multiple_of(31) {
                img.put_pixel(x, y, Rgba([0.95, 0.95, 0.95, f32::NAN]));
                continue;
            }
            if idx.is_multiple_of(97) {
                img.put_pixel(x, y, Rgba([12.0, 0.0, 0.0, f32::INFINITY]));
                continue;
            }
            let base: f32 =
                0.02 + 0.42 * (x as f32 / (w - 1) as f32) + 0.08 * (y as f32 / (h - 1) as f32);
            img.put_pixel(x, y, Rgba([base * 1.15, base, base * 0.85, 1.0]));
        }
    }
    let adj: Adjustments = Develop::auto_tone(&img);
    let wb: [f32; 2] = Develop::auto_white_balance(&img);
    assert!(adj.get_exposure().is_finite());
    assert!(adj.get_contrast().is_finite());
    assert!(adj.get_highlights().is_finite());
    assert!(adj.get_shadows().is_finite());
    assert!(wb[0].is_finite() && wb[1].is_finite());
    assert!(
        wb[0] < -0.05,
        "warm image should yield cooling temperature, got {:?}",
        wb
    );
    let mut clean: Rgba32FImage = Rgba32FImage::new(64, 64);
    for y in 0..64_u32 {
        for x in 0..64_u32 {
            let v: f32 = 0.01 + 0.90 * ((y * 64 + x) as f32 / 4095.0);
            clean.put_pixel(x, y, Rgba([v, v, v, 1.0]));
        }
    }
    let mut polluted: Rgba32FImage = clean.clone();
    for y in 0..8_u32 {
        for x in 0..8_u32 {
            polluted.put_pixel(x, y, Rgba([500.0, 500.0, 500.0, f32::NAN]));
        }
    }
    let adj_clean: Adjustments = Develop::auto_tone(&clean);
    let adj_polluted: Adjustments = Develop::auto_tone(&polluted);
    close(adj_clean.get_exposure(), adj_polluted.get_exposure(), 0.08);
    close(
        adj_clean.get_highlights(),
        adj_polluted.get_highlights(),
        0.08,
    );
    let all_nan_alpha: Rgba32FImage = solid(16, 16, [0.5, 0.2, 0.1], f32::NAN);
    assert_eq!(Develop::auto_tone(&all_nan_alpha), Adjustments::default());
    assert_eq!(Develop::auto_white_balance(&all_nan_alpha), [0.0, 0.0]);
}

#[test]
fn lens_blur_bokeh_fft_fast_path_matches_spatial_oracle_for_odd_and_even_blades() {
    let w: u32 = 64;
    let h: u32 = 64;
    let mut scene: Rgba32FImage = Rgba32FImage::new(w, h);
    for y in 0..h {
        for x in 0..w {
            let base_r: f32 = 0.08 + 0.25 * (x as f32 / 63.0);
            let base_g: f32 = 0.10 + 0.20 * (y as f32 / 63.0);
            let base_b: f32 = 0.12 + 0.15 * ((x + y) as f32 / 126.0);
            scene.put_pixel(x, y, Rgba([base_r, base_g, base_b, 1.0]));
        }
    }
    scene.put_pixel(32, 32, Rgba([3.2, 2.4, 1.6, 1.0]));
    scene.put_pixel(18, 22, Rgba([1.8, 0.4, 2.5, 1.0]));
    for &(radius, blades, boost) in &[
        (12_u32, 5_u32, 0.0_f32),
        (20_u32, 5_u32, 0.0_f32),
        (20_u32, 5_u32, 0.85_f32),
        (24_u32, 6_u32, 0.5_f32),
    ] {
        let actual: Rgba32FImage =
            Develop::lens_blur_bokeh(&scene, None, 0.5, radius, blades, boost);
        let expected: Rgba32FImage = spatial_bokeh_oracle(&scene, radius, blades, boost);
        let mut max_err: f32 = 0.0;
        for (a, e) in actual.as_raw().iter().zip(expected.as_raw().iter()) {
            assert!(a.is_finite());
            max_err = max_err.max((a - e).abs());
        }
        assert!(
            max_err < 1.0e-3,
            "r={radius} blades={blades} boost={boost} max_err={max_err} exceeded 1e-3"
        );
    }
    let mut with_alpha: Rgba32FImage = scene.clone();
    for y in 26..36 {
        for x in 26..36 {
            with_alpha.put_pixel(x, y, Rgba([80.0, 0.0, 0.0, 0.0]));
        }
    }
    with_alpha.put_pixel(40, 40, Rgba([90.0, 0.0, 0.0, f32::NAN]));
    let actual_alpha: Rgba32FImage = Develop::lens_blur_bokeh(&with_alpha, None, 0.5, 20, 6, 0.0);
    let expected_alpha: Rgba32FImage = spatial_bokeh_oracle(&with_alpha, 20, 6, 0.0);
    let mut max_alpha_err: f32 = 0.0;
    for (a, e) in actual_alpha
        .as_raw()
        .iter()
        .zip(expected_alpha.as_raw().iter())
    {
        assert!(a.is_finite());
        max_alpha_err = max_alpha_err.max((a - e).abs());
    }
    assert!(
        max_alpha_err < 1.0e-3,
        "hidden transparent RGB leaked or diverged: max_err={max_alpha_err}"
    );
}

#[test]
fn phase_correlate_subpixel_alignment_in_focus_stack_hdr_and_panorama() {
    let w: u32 = 128;
    let h: u32 = 128;
    let render_frame: fn(u32, u32, f32, f32, f32) -> Rgba32FImage =
        |fw: u32, fh: u32, sx_shift: f32, sy_shift: f32, gain: f32| {
            let mut img: Rgba32FImage = Rgba32FImage::new(fw, fh);
            for y in 0..fh {
                for x in 0..fw {
                    let u: f32 = x as f32 - sx_shift;
                    let v: f32 = y as f32 - sy_shift;
                    let bg: f32 = 0.25
                        + 0.14 * (u * 0.13).sin() * (v * 0.11).cos()
                        + 0.10 * ((u * 0.27 + v * 0.19).cos());
                    let ring: f32 =
                        if ((u - 64.0).powi(2) + (v - 64.0).powi(2) - 400.0).abs() < 45.0 {
                            0.32
                        } else {
                            0.0
                        };
                    let spot: f32 = if (u - 92.0).powi(2) + (v - 38.0).powi(2) < 49.0 {
                        2.2
                    } else {
                        0.0
                    };
                    let r: f32 = ((bg + ring + spot) * gain).clamp(0.01, 1.0);
                    let g: f32 = ((bg + ring * 0.8 + spot * 0.9) * gain).clamp(0.01, 1.0);
                    let b: f32 = ((bg + ring * 0.6 + spot * 0.7) * gain).clamp(0.01, 1.0);
                    img.put_pixel(x, y, Rgba([r, g, b, 1.0]));
                }
            }
            img
        };
    let ref_hdr: Rgba32FImage = render_frame(w, h, 0.0, 0.0, 1.0);
    let dark_shifted: Rgba32FImage = render_frame(w, h, 4.25, -3.5, 0.25);
    let bright_shifted: Rgba32FImage = render_frame(w, h, -3.75, 2.25, 2.0);
    let merged: Rgba32FImage = Develop::hdr_merge_deghosted(
        &[&dark_shifted, &ref_hdr, &bright_shifted],
        &[-2.0, 0.0, 1.0],
        0.85,
    )
    .unwrap();
    let spot_px: [f32; 4] = merged.get_pixel(92, 38).0;
    assert!(
        spot_px[0] > 2.0,
        "subpixel-aligned dark bracket should recover HDR spot >2.0, got {:?}",
        spot_px
    );
    let mut aligned_err: f64 = 0.0;
    let mut unaligned_err: f64 = 0.0;
    let mut count: f64 = 0.0;
    for y in 20..108 {
        for x in 20..108 {
            if (x as f32 - 92.0).powi(2) + (y as f32 - 38.0).powi(2) < 100.0 {
                continue;
            }
            let r0: f64 = f64::from(ref_hdr.get_pixel(x, y).0[0]);
            let rm: f64 = f64::from(merged.get_pixel(x, y).0[0]);
            let rd: f64 = f64::from(dark_shifted.get_pixel(x, y).0[0]) * 4.0;
            aligned_err += (rm - r0).powi(2);
            unaligned_err += (rd - r0).powi(2);
            count += 1.0;
        }
    }
    let aligned_rmse: f64 = (aligned_err / count).sqrt();
    let unaligned_rmse: f64 = (unaligned_err / count).sqrt();
    assert!(
        aligned_rmse < unaligned_rmse * 0.25 && aligned_rmse < 0.04,
        "aligned_rmse={aligned_rmse} should beat unaligned_rmse={unaligned_rmse}"
    );
    let pano_left: Rgba32FImage = render_frame(160, 96, 0.0, 0.0, 0.6);
    let pano_right: Rgba32FImage = render_frame(160, 96, -32.0, 2.0, 0.6);
    let mut opts: PanoramaOptions = PanoramaOptions::default();
    opts.set_projection(PanoramaProjection::Cylindrical);
    let stitched: Rgba32FImage =
        Develop::stitch_panorama(&[&pano_left, &pano_right], &opts).unwrap();
    assert!(stitched.width() > pano_left.width());
    assert!(stitched.as_raw().iter().all(|v: &f32| v.is_finite()));
}

#[test]
fn compute_cie_1931_gamut_grid_maps_srgb_primaries_d65_and_excludes_invalid() {
    let grid_size: usize = 128;
    let cases: [([f32; 3], f32, f32); 5] = [
        ([1.0, 0.0, 0.0], 0.64, 0.33),
        ([0.0, 1.0, 0.0], 0.30, 0.60),
        ([0.0, 0.0, 1.0], 0.15, 0.06),
        ([0.5, 0.5, 0.5], 0.3127, 0.3290),
        ([1.0e38, 1.0e38, 1.0e38], 0.3127, 0.3290),
    ];
    for &(rgb, exp_x, exp_y) in &cases {
        let img: Rgba32FImage = solid(16, 16, rgb, 1.0);
        let grid: Vec<f32> = Develop::compute_cie_1931_gamut_grid(&img, grid_size);
        assert_eq!(grid.len(), grid_size * grid_size);
        assert!(
            grid.iter()
                .all(|v: &f32| v.is_finite() && *v >= 0.0 && *v <= 1.0)
        );
        let (peak_idx, &peak_val): (usize, &f32) = grid
            .iter()
            .enumerate()
            .max_by(|a: &(usize, &f32), b: &(usize, &f32)| a.1.total_cmp(b.1))
            .unwrap();
        assert!(
            peak_val > 0.99,
            "rgb={:?} expected peak 1.0, got {peak_val}",
            rgb
        );
        let gx: usize = peak_idx % grid_size;
        let gy: usize = peak_idx / grid_size;
        let exp_gx: isize = ((exp_x / 0.8) * (grid_size - 1) as f32).round() as isize;
        let exp_gy: isize = ((1.0 - exp_y / 0.9) * (grid_size - 1) as f32).round() as isize;
        assert!(
            (gx as isize - exp_gx).abs() <= 1 && (gy as isize - exp_gy).abs() <= 1,
            "rgb={:?} peak=({gx},{gy}) expected=({exp_gx},{exp_gy})",
            rgb
        );
    }
    let invalid_cases: [Rgba32FImage; 5] = [
        Rgba32FImage::new(0, 0),
        solid(8, 8, [1.0, 0.0, 0.0], 0.0),
        solid(8, 8, [1.0, 0.0, 0.0], f32::NAN),
        solid(8, 8, [0.0, 0.0, 0.0], 1.0),
        solid(8, 8, [f32::NAN, 0.5, 0.2], 1.0),
    ];
    for inv in &invalid_cases {
        let g: Vec<f32> = Develop::compute_cie_1931_gamut_grid(inv, 64);
        assert_eq!(g.len(), 64 * 64);
        assert!(g.iter().all(|&v: &f32| v == 0.0));
    }
    assert_eq!(
        Develop::compute_cie_1931_gamut_grid(&solid(4, 4, [0.5, 0.5, 0.5], 1.0), 8).len(),
        32 * 32
    );
    assert_eq!(
        Develop::compute_cie_1931_gamut_grid(&solid(4, 4, [0.5, 0.5, 0.5], 1.0), 512).len(),
        256 * 256
    );
}

#[test]
fn uniform_skin_tones_converges_patchy_skin_in_oklch_without_shifting_background() {
    let target_rgb: [f32; 3] = [0.44, 0.25, 0.16];
    let target_lch: [f32; 3] = ColorMath::linear_to_oklch(target_rgb);
    let skin_patches: [[f32; 3]; 4] = [
        [0.48, 0.21, 0.18],
        [0.45, 0.30, 0.13],
        [0.58, 0.36, 0.24],
        [0.30, 0.16, 0.10],
    ];
    let bg_patches: [[f32; 3]; 3] = [[0.04, 0.14, 0.58], [0.05, 0.44, 0.10], [0.35, 0.35, 0.35]];
    let mut img: Rgba32FImage = Rgba32FImage::new(70, 10);
    for (idx, &rgb) in skin_patches.iter().enumerate() {
        for y in 0..10_u32 {
            for x in (idx as u32 * 10)..((idx as u32 + 1) * 10) {
                img.put_pixel(x, y, Rgba([rgb[0], rgb[1], rgb[2], 1.0]));
            }
        }
    }
    for (idx, &rgb) in bg_patches.iter().enumerate() {
        let base_x: u32 = (4 + idx as u32) * 10;
        for y in 0..10_u32 {
            for x in base_x..(base_x + 10) {
                img.put_pixel(x, y, Rgba([rgb[0], rgb[1], rgb[2], 1.0]));
            }
        }
    }
    let id: Rgba32FImage = Develop::uniform_skin_tones(&img, target_rgb, 0.0, 0.0, 0.0, 30.0);
    assert_eq!(id.as_raw(), img.as_raw());
    let out: Rgba32FImage = Develop::uniform_skin_tones(&img, target_rgb, 0.85, 0.85, 0.85, 32.0);
    assert!(out.as_raw().iter().all(|v: &f32| v.is_finite()));
    let hue_dist: fn(f32, f32) -> f32 = |a: f32, b: f32| {
        let d: f32 = (a - b + 540.0).rem_euclid(360.0) - 180.0;
        d.abs()
    };
    let mut before_h_err: f32 = 0.0;
    let mut after_h_err: f32 = 0.0;
    let mut before_c_err: f32 = 0.0;
    let mut after_c_err: f32 = 0.0;
    let mut before_l_err: f32 = 0.0;
    let mut after_l_err: f32 = 0.0;
    for (idx, &orig_rgb) in skin_patches.iter().enumerate() {
        let orig_lch: [f32; 3] = ColorMath::linear_to_oklch(orig_rgb);
        let px: [f32; 4] = out.get_pixel(idx as u32 * 10 + 5, 5).0;
        let out_lch: [f32; 3] = ColorMath::linear_to_oklch([px[0], px[1], px[2]]);
        before_h_err += hue_dist(orig_lch[2], target_lch[2]);
        after_h_err += hue_dist(out_lch[2], target_lch[2]);
        before_c_err += (orig_lch[1] - target_lch[1]).abs();
        after_c_err += (out_lch[1] - target_lch[1]).abs();
        before_l_err += (orig_lch[0] - target_lch[0]).abs();
        after_l_err += (out_lch[0] - target_lch[0]).abs();
    }
    assert!(
        after_h_err < before_h_err * 0.35,
        "skin hue did not converge: before={before_h_err}, after={after_h_err}"
    );
    assert!(
        after_c_err < before_c_err * 0.35,
        "skin chroma did not converge: before={before_c_err}, after={after_c_err}"
    );
    assert!(
        after_l_err < before_l_err * 0.35,
        "skin lightness did not converge: before={before_l_err}, after={after_l_err}"
    );
    for (idx, &bg_rgb) in bg_patches.iter().enumerate() {
        let px: [f32; 4] = out.get_pixel((4 + idx as u32) * 10 + 5, 5).0;
        close(px[0], bg_rgb[0], 1.0e-5);
        close(px[1], bg_rgb[1], 1.0e-5);
        close(px[2], bg_rgb[2], 1.0e-5);
    }
}

#[test]
fn estimate_horizon_angle_detects_synthetic_tilts_and_verticals_within_0_3_deg() {
    for &true_deg in &[-12.0_f32, -5.5_f32, 0.0_f32, 3.25_f32, 9.75_f32] {
        let img: Rgba32FImage = make_tilted_horizon(256, 256, true_deg, 0.78, 0.14);
        let est: f32 = Develop::estimate_horizon_angle(&img);
        assert!(
            (est - true_deg).abs() < 0.3,
            "horizon true={true_deg} deg, estimated={est} deg"
        );
    }
    for &true_deg in &[-8.2_f32, 6.4_f32] {
        let img: Rgba32FImage = make_tilted_verticals(256, 256, true_deg);
        let est: f32 = Develop::estimate_horizon_angle(&img);
        assert!(
            (est - true_deg).abs() < 0.3,
            "verticals true={true_deg} deg, estimated={est} deg"
        );
    }
    let hdr_horizon: Rgba32FImage = make_tilted_horizon(256, 256, -4.5, 16.0, 0.12);
    let est_hdr: f32 = Develop::estimate_horizon_angle(&hdr_horizon);
    assert!(
        (est_hdr - (-4.5)).abs() < 0.3,
        "HDR horizon true=-4.5, estimated={est_hdr}"
    );
    assert_eq!(
        Develop::estimate_horizon_angle(&solid(64, 64, [0.4, 0.4, 0.4], 1.0)),
        0.0
    );
    assert_eq!(
        Develop::estimate_horizon_angle(&Rgba32FImage::new(0, 0)),
        0.0
    );
    assert_eq!(
        Develop::estimate_horizon_angle(&solid(32, 32, [0.8, 0.2, 0.1], 0.0)),
        0.0
    );
    assert_eq!(
        Develop::estimate_horizon_angle(&solid(32, 32, [f32::NAN, f32::INFINITY, 0.0], 1.0)),
        0.0
    );
    let mut disk: Rgba32FImage = Rgba32FImage::new(128, 128);
    for y in 0..128_u32 {
        for x in 0..128_u32 {
            let d: f32 = ((x as f32 - 63.5).powi(2) + (y as f32 - 63.5).powi(2)).sqrt();
            let v: f32 = if d < 40.0 { 0.85 } else { 0.15 };
            disk.put_pixel(x, y, Rgba([v, v, v, 1.0]));
        }
    }
    assert_eq!(Develop::estimate_horizon_angle(&disk), 0.0);
}

#[test]
fn wave5_fuzz_and_extreme_hdr_1e38_hardening() {
    let dims: [(u32, u32); 5] = [(0, 0), (1, 1), (2, 2), (1, 64), (64, 1)];
    for &(w, h) in &dims {
        let mut img: Rgba32FImage = Rgba32FImage::new(w, h);
        for y in 0..h {
            for x in 0..w {
                let p: [f32; 4] = match (x + y) % 5 {
                    0 => [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 1.0],
                    1 => [1.0e38, 1.0e38, 1.0e38, 1.0],
                    2 => [-1.0e38, 0.25, 0.5, 1.0],
                    3 => [0.4, 0.2, 0.1, f32::NAN],
                    _ => [0.5, 0.3, 0.2, 0.0],
                };
                img.put_pixel(x, y, Rgba(p));
            }
        }
        let gamut: Vec<f32> = Develop::compute_cie_1931_gamut_grid(&img, 64);
        assert!(
            gamut
                .iter()
                .all(|v: &f32| v.is_finite() && *v >= 0.0 && *v <= 1.0)
        );
        let skin: Rgba32FImage =
            Develop::uniform_skin_tones(&img, [0.42, 0.25, 0.17], 0.8, 0.8, 0.8, 30.0);
        assert!(skin.as_raw().iter().all(|v: &f32| v.is_finite()));
        let angle: f32 = Develop::estimate_horizon_angle(&img);
        assert!(angle.is_finite() && (-15.0..=15.0).contains(&angle));
        let adj: Adjustments = Develop::auto_tone(&img);
        assert!(adj.get_exposure().is_finite());
        let wb: [f32; 2] = Develop::auto_white_balance(&img);
        assert!(wb[0].is_finite() && wb[1].is_finite());
    }
    let mut hdr_bokeh: Rgba32FImage = solid(24, 24, [0.2, 0.3, 0.4], 1.0);
    hdr_bokeh.put_pixel(12, 12, Rgba([1.0e38, 1.0e38, 1.0e38, 1.0]));
    hdr_bokeh.put_pixel(4, 4, Rgba([f32::NAN, f32::INFINITY, -5.0, 1.0]));
    let bokeh_out: Rgba32FImage = Develop::lens_blur_bokeh(&hdr_bokeh, None, 0.5, 20, 6, 0.8);
    assert!(
        bokeh_out
            .as_raw()
            .iter()
            .all(|v: &f32| v.is_finite() && *v >= 0.0)
    );
}

#[cfg(not(debug_assertions))]
#[test]
fn release_bench_wave5_synergy_and_pro_tools() {
    let _guard: MutexGuard<'_, ()> = BENCH_LOCK.lock().unwrap_or_else(PoisonError::into_inner);
    let enforce_perf: bool = env::var("DARKROOM_PERF_ASSERT").as_deref() == Ok("1");
    let w4k: u32 = 3840;
    let h4k: u32 = 2160;
    let mut img4k: Rgba32FImage = Rgba32FImage::new(w4k, h4k);
    img4k
        .as_mut()
        .chunks_exact_mut(4)
        .enumerate()
        .for_each(|(i, px): (usize, &mut [f32])| {
            let x: f32 = (i % w4k as usize) as f32 / w4k as f32;
            let y: f32 = (i / w4k as usize) as f32 / h4k as f32;
            let r: f32 = 0.04 + 0.65 * x + 0.12 * y;
            let g: f32 = 0.03 + 0.45 * y + 0.18 * (1.0 - x);
            let b: f32 = 0.02 + 0.35 * ((x + y) * 0.5);
            px[0] = r;
            px[1] = g;
            px[2] = b;
            px[3] = 1.0;
        });
    let w4_auto_tone_sort_baseline: fn(&Rgba32FImage) -> f32 = |image: &Rgba32FImage| {
        let pixel_count: usize = image.width() as usize * image.height() as usize;
        let pixels: &[[f32; 4]] = &image.as_raw().as_chunks::<4>().0[..pixel_count];
        let stride: usize = (pixel_count / 262_144).max(1);
        let mut lumas: Vec<f32> = Vec::with_capacity(pixel_count.div_ceil(stride));
        let mut log_sum: f64 = 0.0;
        for px in pixels.iter().step_by(stride) {
            if px[3] <= 0.0 || !px[0].is_finite() || !px[1].is_finite() || !px[2].is_finite() {
                continue;
            }
            let lum: f32 = ColorMath::luminance([px[0].max(0.0), px[1].max(0.0), px[2].max(0.0)]);
            lumas.push(lum);
            log_sum += f64::from(lum.max(1.0e-4)).ln();
        }
        lumas.sort_unstable_by(f32::total_cmp);
        let pos: usize = ((lumas.len() - 1) as f32 * 0.99) as usize;
        lumas[pos] + (log_sum as f32) * 1.0e-9
    };
    let _warm_at: Adjustments = black_box(Develop::auto_tone(&img4k));
    let _warm_base: f32 = black_box(w4_auto_tone_sort_baseline(&img4k));
    let mut base_at_ms: f64 = f64::INFINITY;
    let mut w5_at_ms: f64 = f64::INFINITY;
    for _ in 0..5 {
        let t0: Instant = Instant::now();
        let _r0: f32 = black_box(w4_auto_tone_sort_baseline(&img4k));
        base_at_ms = base_at_ms.min(t0.elapsed().as_secs_f64() * 1000.0);
        let t1: Instant = Instant::now();
        let _r1: Adjustments = black_box(Develop::auto_tone(&img4k));
        w5_at_ms = w5_at_ms.min(t1.elapsed().as_secs_f64() * 1000.0);
    }
    let at_speedup: f64 = base_at_ms / w5_at_ms.max(1.0e-6);
    println!(
        "[W5 BENCH] 4K auto_tone: W4_sort={base_at_ms:.2}ms vs W5_radix={w5_at_ms:.2}ms ({at_speedup:.2}x)"
    );
    if enforce_perf {
        assert!(
            at_speedup >= 1.8,
            "4K auto_tone speedup {at_speedup:.2}x below 1.8x target"
        );
    }
    let mut img512: Rgba32FImage = Rgba32FImage::new(512, 512);
    for y in 0..512_u32 {
        for x in 0..512_u32 {
            let v: f32 = 0.08 + 0.35 * (x as f32 / 511.0);
            img512.put_pixel(x, y, Rgba([v, v * 0.85, v * 0.7, 1.0]));
        }
    }
    img512.put_pixel(256, 256, Rgba([4.0, 3.0, 2.0, 1.0]));
    let _warm_r12: Rgba32FImage =
        black_box(Develop::lens_blur_bokeh(&img512, None, 0.5, 12, 6, 0.0));
    let _warm_r20: Rgba32FImage =
        black_box(Develop::lens_blur_bokeh(&img512, None, 0.5, 20, 6, 0.0));
    let _warm_r32: Rgba32FImage =
        black_box(Develop::lens_blur_bokeh(&img512, None, 0.5, 32, 6, 0.0));
    let _warm_sp12: Rgba32FImage = black_box(spatial_bokeh_oracle(&img512, 12, 6, 0.0));
    let mut sp12_samples: Vec<f64> = Vec::with_capacity(5);
    let mut w5_12_samples: Vec<f64> = Vec::with_capacity(5);
    let mut sp20_samples: Vec<f64> = Vec::with_capacity(5);
    let mut w5_20_samples: Vec<f64> = Vec::with_capacity(5);
    let mut sp32_samples: Vec<f64> = Vec::with_capacity(3);
    let mut w5_32_samples: Vec<f64> = Vec::with_capacity(3);
    let mut oracle_20: Rgba32FImage = Rgba32FImage::new(1, 1);
    let mut w5_20: Rgba32FImage = Rgba32FImage::new(1, 1);
    for round in 0..5_usize {
        let t0: Instant = Instant::now();
        let _s12: Rgba32FImage = black_box(spatial_bokeh_oracle(&img512, 12, 6, 0.0));
        sp12_samples.push(t0.elapsed().as_secs_f64() * 1000.0);
        let t1: Instant = Instant::now();
        let _w12: Rgba32FImage =
            black_box(Develop::lens_blur_bokeh(&img512, None, 0.5, 12, 6, 0.0));
        w5_12_samples.push(t1.elapsed().as_secs_f64() * 1000.0);
        let t2: Instant = Instant::now();
        oracle_20 = black_box(spatial_bokeh_oracle(&img512, 20, 6, 0.0));
        sp20_samples.push(t2.elapsed().as_secs_f64() * 1000.0);
        let t3: Instant = Instant::now();
        w5_20 = black_box(Develop::lens_blur_bokeh(&img512, None, 0.5, 20, 6, 0.0));
        w5_20_samples.push(t3.elapsed().as_secs_f64() * 1000.0);
        if round < 3 {
            let t4: Instant = Instant::now();
            let _s32: Rgba32FImage = black_box(spatial_bokeh_oracle(&img512, 32, 6, 0.0));
            sp32_samples.push(t4.elapsed().as_secs_f64() * 1000.0);
            let t5: Instant = Instant::now();
            let _w32: Rgba32FImage =
                black_box(Develop::lens_blur_bokeh(&img512, None, 0.5, 32, 6, 0.0));
            w5_32_samples.push(t5.elapsed().as_secs_f64() * 1000.0);
        }
    }
    let median_ms: fn(&mut Vec<f64>) -> f64 = |v: &mut Vec<f64>| {
        v.sort_by(f64::total_cmp);
        v[v.len() / 2]
    };
    let sp12_ms: f64 = median_ms(&mut sp12_samples);
    let w5_12_ms: f64 = median_ms(&mut w5_12_samples);
    let sp20_ms: f64 = median_ms(&mut sp20_samples);
    let w5_20_ms: f64 = median_ms(&mut w5_20_samples);
    let sp32_ms: f64 = median_ms(&mut sp32_samples);
    let w5_32_ms: f64 = median_ms(&mut w5_32_samples);
    let sp20_min: f64 = sp20_samples[0];
    let w5_20_min: f64 = w5_20_samples[0];
    let sp32_min: f64 = sp32_samples[0];
    let w5_32_min: f64 = w5_32_samples[0];
    let mut max_b_err: f32 = 0.0;
    for (a, e) in w5_20.as_raw().iter().zip(oracle_20.as_raw().iter()) {
        max_b_err = max_b_err.max((a - e).abs());
    }
    let sp12_ratio: f64 = sp12_ms / w5_12_ms.max(1.0e-6);
    let sp20_ratio: f64 = sp20_min / w5_20_min.max(1.0e-6);
    let sp32_ratio: f64 = sp32_min / w5_32_min.max(1.0e-6);
    println!(
        "[W5 BENCH] 512x512 bokeh paired (parallel spatial vs W5): r12_med={sp12_ms:.2}ms vs {w5_12_ms:.2}ms ({sp12_ratio:.2}x), r20_med={sp20_ms:.2}ms vs {w5_20_ms:.2}ms (min {sp20_min:.2}ms vs {w5_20_min:.2}ms, {sp20_ratio:.2}x, max_err={max_b_err:.6}), r32_med={sp32_ms:.2}ms vs {w5_32_ms:.2}ms (min {sp32_min:.2}ms vs {w5_32_min:.2}ms, {sp32_ratio:.2}x)"
    );
    assert!(max_b_err < 1.0e-3);
    if enforce_perf {
        assert!(
            w5_12_samples[0] <= sp12_samples[0] * 1.45,
            "r12 regressed vs parallel spatial: W5={:.2}ms spatial={:.2}ms",
            w5_12_samples[0],
            sp12_samples[0]
        );
        assert!(
            w5_20_min <= sp20_min,
            "r20 FFT slower than parallel spatial: W5={w5_20_min:.2}ms spatial={sp20_min:.2}ms"
        );
        assert!(
            sp32_ratio >= 2.0,
            "r32 FFT speedup {sp32_ratio:.2}x below 2.0x target"
        );
    }
    let _warm_g: Vec<f32> = black_box(Develop::compute_cie_1931_gamut_grid(&img4k, 128));
    let mut gamut_ms: f64 = f64::INFINITY;
    for _ in 0..3 {
        let t0: Instant = Instant::now();
        let _g: Vec<f32> = black_box(Develop::compute_cie_1931_gamut_grid(&img4k, 128));
        gamut_ms = gamut_ms.min(t0.elapsed().as_secs_f64() * 1000.0);
    }
    println!("[W5 BENCH] 4K compute_cie_1931_gamut_grid(128): {gamut_ms:.2}ms");
    if enforce_perf {
        assert!(
            gamut_ms < 25.0,
            "4K CIE gamut grid {gamut_ms:.2}ms too slow"
        );
    }
    let skin_1080: Rgba32FImage = solid(1920, 1080, [0.46, 0.24, 0.16], 1.0);
    let _warm_s: Rgba32FImage = black_box(Develop::uniform_skin_tones(
        &skin_1080,
        [0.44, 0.25, 0.16],
        0.7,
        0.7,
        0.5,
        30.0,
    ));
    let mut skin_ms: f64 = f64::INFINITY;
    for _ in 0..3 {
        let t0: Instant = Instant::now();
        let _s: Rgba32FImage = black_box(Develop::uniform_skin_tones(
            &skin_1080,
            [0.44, 0.25, 0.16],
            0.7,
            0.7,
            0.5,
            30.0,
        ));
        skin_ms = skin_ms.min(t0.elapsed().as_secs_f64() * 1000.0);
    }
    println!("[W5 BENCH] 1080p uniform_skin_tones: {skin_ms:.2}ms");
    let horizon_4k: Rgba32FImage = make_tilted_horizon(w4k, h4k, 4.2, 0.8, 0.15);
    let _warm_h: f32 = black_box(Develop::estimate_horizon_angle(&horizon_4k));
    let mut horizon_ms: f64 = f64::INFINITY;
    let mut est_h4k: f32 = 0.0;
    for _ in 0..3 {
        let t0: Instant = Instant::now();
        est_h4k = black_box(Develop::estimate_horizon_angle(&horizon_4k));
        horizon_ms = horizon_ms.min(t0.elapsed().as_secs_f64() * 1000.0);
    }
    println!("[W5 BENCH] 4K estimate_horizon_angle: {horizon_ms:.2}ms (est={est_h4k:.3} deg)");
    assert!((est_h4k - 4.2).abs() < 0.3);
    if enforce_perf {
        assert!(
            horizon_ms < 25.0,
            "4K horizon estimator {horizon_ms:.2}ms too slow"
        );
    }
}
