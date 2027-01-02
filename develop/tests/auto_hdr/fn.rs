use super::*;

#[test]
fn auto_white_balance_neutralizes_warm_cool_and_green_casts_and_handles_edge_cases() {
    let neutral: Rgba32FImage = solid(16, 16, [0.35, 0.35, 0.35], 1.0);
    let wb_neutral: [f32; 2] = Develop::auto_white_balance(&neutral);
    close(wb_neutral[0], 0.0, 1.0e-4);
    close(wb_neutral[1], 0.0, 1.0e-4);
    let warm_cast: Rgba32FImage = solid(24, 24, [0.56, 0.40, 0.28], 1.0);
    let wb_warm: [f32; 2] = Develop::auto_white_balance(&warm_cast);
    assert!(
        wb_warm[0] < -0.2,
        "expected negative temp, got {:?}",
        wb_warm
    );
    let mut adj_w: Adjustments = Adjustments::default();
    adj_w.set_temperature(wb_warm[0]).set_tint(wb_warm[1]);
    let fixed_w: Rgba32FImage = Develop::develop(&warm_cast, &adj_w);
    let pw: [f32; 4] = fixed_w.get_pixel(12, 12).0;
    assert!((pw[0] - pw[1]).abs() < 0.02 && (pw[2] - pw[1]).abs() < 0.02);
    let green_cast: Rgba32FImage = solid(24, 24, [0.32, 0.48, 0.32], 1.0);
    let wb_green: [f32; 2] = Develop::auto_white_balance(&green_cast);
    assert!(
        wb_green[1] > 0.2,
        "expected positive tint, got {:?}",
        wb_green
    );
    let mut adj_g: Adjustments = Adjustments::default();
    adj_g.set_temperature(wb_green[0]).set_tint(wb_green[1]);
    let fixed_g: Rgba32FImage = Develop::develop(&green_cast, &adj_g);
    let pg: [f32; 4] = fixed_g.get_pixel(12, 12).0;
    assert!((pg[0] - pg[1]).abs() < 0.02 && (pg[2] - pg[1]).abs() < 0.02);
    let empty: Rgba32FImage = Rgba32FImage::new(0, 0);
    assert_eq!(Develop::auto_white_balance(&empty), [0.0, 0.0]);
    let transparent: Rgba32FImage = solid(8, 8, [0.9, 0.1, 0.1], 0.0);
    assert_eq!(Develop::auto_white_balance(&transparent), [0.0, 0.0]);
}

#[test]
fn auto_white_balance_hybrid_resists_dominant_colored_background_with_white_patch() {
    let mut scene: Rgba32FImage = solid(32, 32, [0.08, 0.14, 0.32], 1.0);
    for y in 4..12 {
        for x in 4..12 {
            scene.put_pixel(x, y, Rgba([0.92, 0.92, 0.92, 1.0]));
        }
    }
    let wb: [f32; 2] = Develop::auto_white_balance(&scene);
    let mut r_sum: f64 = 0.0;
    let mut b_sum: f64 = 0.0;
    let mut g_sum: f64 = 0.0;
    for px in scene.pixels() {
        r_sum += f64::from(px[0]);
        g_sum += f64::from(px[1]);
        b_sum += f64::from(px[2]);
    }
    let gw_temp: f32 = (((b_sum / g_sum).log2() - (r_sum / g_sum).log2()) / (2.0 * 0.6)) as f32;
    assert!(
        wb[0].abs() < gw_temp.abs() * 0.65,
        "hybrid temp {} should resist blue sky much better than pure gray-world {}",
        wb[0],
        gw_temp
    );
}

#[test]
fn auto_tone_lifts_underexposed_tames_overexposed_and_expands_flat_contrast() {
    let dark: Rgba32FImage = solid(32, 32, [0.04, 0.04, 0.04], 1.0);
    let adj_dark: Adjustments = Develop::auto_tone(&dark);
    assert!(adj_dark.get_exposure() > 1.0, "adj={:?}", adj_dark);
    let lifted: Rgba32FImage = Develop::develop(&dark, &adj_dark);
    assert!(lifted.get_pixel(16, 16).0[0] > 0.10);
    let bright: Rgba32FImage = solid(32, 32, [0.85, 0.85, 0.85], 1.0);
    let adj_bright: Adjustments = Develop::auto_tone(&bright);
    assert!(adj_bright.get_exposure() < -1.0, "adj={:?}", adj_bright);
    let mut flat: Rgba32FImage = Rgba32FImage::new(32, 32);
    for y in 0..32 {
        for x in 0..32 {
            let v: f32 = 0.16 + 0.05 * (x as f32 / 31.0);
            flat.put_pixel(x, y, Rgba([v, v, v, 1.0]));
        }
    }
    let adj_flat: Adjustments = Develop::auto_tone(&flat);
    assert!(adj_flat.get_contrast() > 0.05, "adj={:?}", adj_flat);
    let mut backlit: Rgba32FImage = Rgba32FImage::new(32, 32);
    for y in 0..32 {
        for x in 0..32 {
            let v: f32 = if x < 16 { 0.015 } else { 2.2 };
            backlit.put_pixel(x, y, Rgba([v, v, v, 1.0]));
        }
    }
    let adj_back: Adjustments = Develop::auto_tone(&backlit);
    assert!(adj_back.get_highlights() < 0.0, "adj={:?}", adj_back);
    assert!(adj_back.get_shadows() > 0.0, "adj={:?}", adj_back);
    let empty: Rgba32FImage = Rgba32FImage::new(0, 0);
    assert_eq!(Develop::auto_tone(&empty), Adjustments::default());
}

#[test]
fn mertens_laplacian_exposure_fusion_avoids_step_edge_halos_and_preserves_detail() {
    let w: u32 = 64;
    let h: u32 = 64;
    let mut dark: Rgba32FImage = Rgba32FImage::new(w, h);
    let mut bright: Rgba32FImage = Rgba32FImage::new(w, h);
    for y in 0..h {
        for x in 0..w {
            let tex: f32 = if (x + y).is_multiple_of(2) {
                0.03
            } else {
                -0.03
            };
            if x < w / 2 {
                dark.put_pixel(x, y, Rgba([0.01, 0.01, 0.01, 1.0]));
                bright.put_pixel(x, y, Rgba([0.22 + tex, 0.22 + tex, 0.22 + tex, 1.0]));
            } else {
                dark.put_pixel(x, y, Rgba([0.26 + tex, 0.26 + tex, 0.26 + tex, 1.0]));
                bright.put_pixel(x, y, Rgba([3.5, 3.5, 3.5, 1.0]));
            }
        }
    }
    let fused: Rgba32FImage = Develop::exposure_fusion(&[&dark, &bright]).unwrap();
    assert!(fused.as_raw().iter().all(|v: &f32| v.is_finite()));
    let left_even: f32 = fused.get_pixel(12, 32).0[0];
    let left_odd: f32 = fused.get_pixel(13, 32).0[0];
    let right_even: f32 = fused.get_pixel(50, 32).0[0];
    let right_odd: f32 = fused.get_pixel(51, 32).0[0];
    assert!((left_even - left_odd).abs() > 0.02);
    assert!((right_even - right_odd).abs() > 0.02);
    let seam_left: f32 = fused.get_pixel(30, 32).0[0];
    let seam_right: f32 = fused.get_pixel(34, 32).0[0];
    assert!(seam_left < 0.8 && seam_right < 0.8);
    assert!(seam_left > 0.05 && seam_right > 0.05);
}

#[test]
fn focus_stack_aligned_registers_shifted_focal_planes_and_blends_without_halos() {
    let make_scene: fn(f32, f32, bool) -> Rgba32FImage = |dx: f32, dy: f32, sharp_left: bool| {
        let mut img: Rgba32FImage = Rgba32FImage::new(64, 64);
        for y in 0..64_u32 {
            for x in 0..64_u32 {
                let sx: f32 = x as f32 - dx;
                let sy: f32 = y as f32 - dy;
                let bg: f32 = 0.25
                    + 0.15 * (sx * 0.18).sin()
                    + 0.12 * (sy * 0.21).cos()
                    + if ((sx - 32.0).powi(2) + (sy - 32.0).powi(2)) < 144.0 {
                        0.18
                    } else {
                        0.0
                    };
                let high: f32 = 0.22 * (sx * 1.5).sin() * (sy * 1.5).cos();
                let is_left: bool = sx < 32.0;
                let detail: f32 = if is_left == sharp_left { high } else { 0.0 };
                let r: f32 = (bg + if is_left { detail } else { 0.0 }).max(0.02);
                let b: f32 = (bg + if !is_left { detail } else { 0.0 }).max(0.02);
                let g: f32 = (bg + detail * 0.5).max(0.02);
                img.put_pixel(x, y, Rgba([r, g, b, 1.0]));
            }
        }
        img
    };
    let f0: Rgba32FImage = make_scene(0.0, 0.0, true);
    let f1: Rgba32FImage = make_scene(3.5, -2.25, false);
    let stacked: Rgba32FImage = Develop::focus_stack_aligned(&[&f0, &f1], 2).unwrap();
    assert!(stacked.as_raw().iter().all(|v: &f32| v.is_finite()));
    let mut left_energy: f32 = 0.0;
    let mut right_energy: f32 = 0.0;
    for y in 12..52 {
        for x in 10..26 {
            let c: f32 = stacked.get_pixel(x, y).0[0];
            let n: f32 = stacked.get_pixel(x + 1, y).0[0];
            left_energy += (c - n).abs();
        }
        for x in 38..54 {
            let c: f32 = stacked.get_pixel(x, y).0[2];
            let n: f32 = stacked.get_pixel(x + 1, y).0[2];
            right_energy += (c - n).abs();
        }
    }
    assert!(left_energy > 30.0, "left sharp detail lost: {left_energy}");
    assert!(
        right_energy > 25.0,
        "aligned right sharp detail lost: {right_energy}"
    );
    assert!(Develop::focus_stack_aligned(&[&f0], 2).is_err());
}

#[test]
fn hdr_merge_deghosted_aligns_shifted_brackets_and_suppresses_moving_ghosts() {
    let make_bracket: fn(f32, f32, f32, bool) -> Rgba32FImage =
        |ev: f32, dx: f32, dy: f32, add_ghost: bool| {
            let gain: f32 = 2.0_f32.powf(ev);
            let mut img: Rgba32FImage = Rgba32FImage::new(64, 64);
            for y in 0..64_u32 {
                for x in 0..64_u32 {
                    let sx: f32 = x as f32 - dx;
                    let sy: f32 = y as f32 - dy;
                    let base: f32 = 0.25 + 0.12 * (sx * 0.22).sin() + 0.10 * (sy * 0.19).cos();
                    let sun: f32 = if ((sx - 50.0).powi(2) + (sy - 16.0).powi(2)) < 36.0 {
                        2.6
                    } else {
                        0.0
                    };
                    let mut rgb: [f32; 3] = [base + sun, base + sun * 0.9, base + sun * 0.8];
                    if add_ghost && (16..28).contains(&x) && (36..48).contains(&y) {
                        rgb = [0.95, 0.05, 0.05];
                    }
                    img.put_pixel(
                        x,
                        y,
                        Rgba([
                            (rgb[0] * gain).min(1.0),
                            (rgb[1] * gain).min(1.0),
                            (rgb[2] * gain).min(1.0),
                            1.0,
                        ]),
                    );
                }
            }
            img
        };
    let dark: Rgba32FImage = make_bracket(-2.0, 2.5, -1.5, false);
    let mid: Rgba32FImage = make_bracket(0.0, 0.0, 0.0, false);
    let bright_ghost: Rgba32FImage = make_bracket(1.5, -2.0, 1.0, true);
    let merged: Rgba32FImage =
        Develop::hdr_merge_deghosted(&[&dark, &mid, &bright_ghost], &[-2.0, 0.0, 1.5], 0.9)
            .unwrap();
    assert!(merged.as_raw().iter().all(|v: &f32| v.is_finite()));
    let sun_px: [f32; 4] = merged.get_pixel(50, 16).0;
    assert!(
        sun_px[0] > 2.0,
        "aligned dark bracket should recover HDR highlight >2.0, got {:?}",
        sun_px
    );
    let ghost_px: [f32; 4] = merged.get_pixel(22, 42).0;
    let ref_px: [f32; 4] = mid.get_pixel(22, 42).0;
    assert!(
        (ghost_px[0] - ref_px[0]).abs() < 0.08 && (ghost_px[1] - ref_px[1]).abs() < 0.08,
        "moving red ghost was not suppressed: got {:?} vs ref {:?}",
        ghost_px,
        ref_px
    );
    assert!(Develop::hdr_merge_deghosted(&[&dark, &mid], &[-2.0], 0.8).is_err());
}

#[test]
fn focus_stack_aligned_and_exposure_fusion_bound_hdr_pyramid_ringing() {
    let mut f0: Rgba32FImage = Rgba32FImage::new(64, 64);
    let mut f1: Rgba32FImage = Rgba32FImage::new(64, 64);
    for y in 0..64_u32 {
        for x in 0..64_u32 {
            let ripple: f32 = if (x + y).is_multiple_of(2) { 0.5 } else { -0.5 };
            if x < 32 {
                f0.put_pixel(x, y, Rgba([50.0 + ripple, 50.0, 50.0, 1.0]));
                f1.put_pixel(x, y, Rgba([1.0, 1.0, 1.0, 1.0]));
            } else {
                f0.put_pixel(x, y, Rgba([1.0, 1.0, 1.0, 1.0]));
                f1.put_pixel(x, y, Rgba([50.0 + ripple, 50.0, 50.0, 1.0]));
            }
        }
    }
    let stacked: Rgba32FImage = Develop::focus_stack_aligned(&[&f0, &f1], 2).unwrap();
    let max_stack: f32 = stacked
        .as_raw()
        .iter()
        .copied()
        .fold(0.0_f32, |a: f32, b: f32| a.max(b));
    assert!(
        stacked.as_raw().iter().all(|v: &f32| v.is_finite()) && max_stack <= 51.0,
        "HDR pyramid firefly blow-up in focus_stack_aligned: max={max_stack}"
    );
    let fused: Rgba32FImage = Develop::exposure_fusion(&[&f0, &f1]).unwrap();
    let max_fused: f32 = fused
        .as_raw()
        .iter()
        .copied()
        .fold(0.0_f32, |a: f32, b: f32| a.max(b));
    assert!(
        fused.as_raw().iter().all(|v: &f32| v.is_finite()) && max_fused <= 51.0,
        "HDR pyramid firefly blow-up in exposure_fusion: max={max_fused}"
    );
}

#[test]
fn hdr_merge_deghosted_sanitizes_nonfinite_pixels() {
    let mut dark: Rgba32FImage = solid(32, 32, [0.125, 0.125, 0.125], 1.0);
    let mut mid: Rgba32FImage = solid(32, 32, [0.25, 0.25, 0.25], 1.0);
    let mut bright: Rgba32FImage = solid(32, 32, [0.5, 0.5, 0.5], 1.0);
    mid.put_pixel(10, 10, Rgba([f32::NAN, 0.25, 0.25, 1.0]));
    dark.put_pixel(20, 20, Rgba([f32::INFINITY, 0.125, 0.125, 1.0]));
    bright.put_pixel(15, 15, Rgba([f32::NEG_INFINITY, 0.5, 0.5, 1.0]));
    let merged: Rgba32FImage =
        Develop::hdr_merge_deghosted(&[&dark, &mid, &bright], &[-1.0, 0.0, 1.0], 0.8).unwrap();
    assert!(
        merged.as_raw().iter().all(|v: &f32| v.is_finite()),
        "non-finite pixel leaked from hdr_merge_deghosted"
    );
    let recovered: [f32; 4] = merged.get_pixel(10, 10).0;
    close(recovered[0], 0.25, 0.05);
}
