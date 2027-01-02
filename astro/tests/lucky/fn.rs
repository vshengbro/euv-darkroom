use super::*;

fn bayer_channel(pattern: BayerPattern, x: u32, y: u32) -> usize {
    let odd_x: bool = (x & 1) == 1;
    let odd_y: bool = (y & 1) == 1;
    match (pattern, odd_x, odd_y) {
        (BayerPattern::Rggb, false, false)
        | (BayerPattern::Bggr, true, true)
        | (BayerPattern::Grbg, true, false)
        | (BayerPattern::Gbrg, false, true) => 0,
        (BayerPattern::Rggb, true, true)
        | (BayerPattern::Bggr, false, false)
        | (BayerPattern::Grbg, false, true)
        | (BayerPattern::Gbrg, true, false) => 2,
        _ => 1,
    }
}

fn synthetic_bayer_scene(pattern: BayerPattern, dx: f32, dy: f32) -> Rgba32FImage {
    Rgba32FImage::from_fn(48, 48, |x: u32, y: u32| {
        let sx: f32 = x as f32 + 0.5 - dx;
        let sy: f32 = y as f32 + 0.5 - dy;
        let mut rgb: [f32; 3] = [0.02, 0.02, 0.02];
        let d_red: f32 = (sx - 16.0).powi(2) + (sy - 16.0).powi(2);
        let d_green: f32 = (sx - 32.0).powi(2) + (sy - 16.0).powi(2);
        let d_blue: f32 = (sx - 24.0).powi(2) + (sy - 32.0).powi(2);
        rgb[0] += 1.4 * (-d_red / 6.0).exp();
        rgb[1] += 1.4 * (-d_green / 6.0).exp();
        rgb[2] += 1.4 * (-d_blue / 6.0).exp();
        let ch: usize = bayer_channel(pattern, x, y);
        let v: f32 = rgb[ch];
        Rgba([v, v, v, 1.0])
    })
}

#[test]
fn drizzle_bayer_reconstructs_full_color_across_all_four_cfa_patterns() {
    for pattern in [
        BayerPattern::Rggb,
        BayerPattern::Bggr,
        BayerPattern::Grbg,
        BayerPattern::Gbrg,
    ] {
        let shifts: [(f32, f32); 4] = [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)];
        let owned: Vec<Rgba32FImage> = shifts
            .iter()
            .map(|&(dx, dy): &(f32, f32)| synthetic_bayer_scene(pattern, dx, dy))
            .collect();
        let refs: Vec<&Rgba32FImage> = owned.iter().collect();
        let mut opts: BayerDrizzleOptions = BayerDrizzleOptions::default();
        opts.set_scale(2)
            .set_drop_fraction(0.85)
            .set_pattern(pattern)
            .set_registration(Registration::Surface);
        let out: Rgba32FImage = Astro::drizzle_bayer(&refs, &opts).unwrap();
        assert_eq!(out.dimensions(), (96, 96));
        let red_star: [f32; 4] = out.get_pixel(32, 32).0;
        let green_star: [f32; 4] = out.get_pixel(64, 32).0;
        let blue_star: [f32; 4] = out.get_pixel(48, 64).0;
        assert!(
            red_star[0] > 0.7 && red_star[0] > red_star[1] * 3.0 && red_star[0] > red_star[2] * 3.0,
            "pattern={pattern:?} red_star={red_star:?}"
        );
        assert!(
            green_star[1] > 0.7
                && green_star[1] > green_star[0] * 3.0
                && green_star[1] > green_star[2] * 3.0,
            "pattern={pattern:?} green_star={green_star:?}"
        );
        assert!(
            blue_star[2] > 0.7
                && blue_star[2] > blue_star[0] * 3.0
                && blue_star[2] > blue_star[1] * 3.0,
            "pattern={pattern:?} blue_star={blue_star:?}"
        );
    }
}

#[test]
fn adaptive_aps_skip_black_space_subdivide_craters_and_align_local_seeing() {
    let reference: Rgba32FImage = Rgba32FImage::from_fn(128, 128, |x: u32, y: u32| {
        let dx: f32 = x as f32 + 0.5 - 64.0;
        let dy: f32 = y as f32 + 0.5 - 64.0;
        let r: f32 = dx.hypot(dy);
        if r > 44.0 {
            return Rgba([0.0, 0.0, 0.0, 1.0]);
        }
        let base: f32 = 0.45 * (1.0 - 0.25 * (r / 44.0));
        let detail: f32 = if dx < 0.0 {
            0.22 * (x as f32 * 0.7).sin() * (y as f32 * 0.6).cos()
        } else {
            0.06 * (x as f32 * 0.25).sin() * (y as f32 * 0.25).cos()
        };
        let v: f32 = (base + detail).max(0.05);
        Rgba([v, v * 0.92, v * 0.85, 1.0])
    });
    let mut ap_opts: AdaptiveApOptions = AdaptiveApOptions::default();
    ap_opts
        .set_min_ap_size(16)
        .set_max_ap_size(32)
        .set_min_contrast(0.04)
        .set_max_points(64)
        .set_search_radius(6)
        .set_keep(1.0);
    let aps: Vec<AlignmentPoint> = Astro::place_adaptive_aps(&reference, &ap_opts).unwrap();
    assert!(aps.len() >= 4, "too few APs placed: {}", aps.len());
    for ap in &aps {
        let dist: f32 = (ap.get_x() - 64.0).hypot(ap.get_y() - 64.0);
        assert!(
            dist < 52.0,
            "AP placed on empty black space at ({}, {})",
            ap.get_x(),
            ap.get_y()
        );
    }
    let warped: Rgba32FImage = Rgba32FImage::from_fn(128, 128, |x: u32, y: u32| {
        let shift_x: i32 = if x < 64 { 2 } else { -2 };
        let sx: u32 = (x as i32 - shift_x).clamp(0, 127) as u32;
        *reference.get_pixel(sx, y)
    });
    let stacked: StackResult = Astro::stack_adaptive_aps(&[&reference, &warped], &ap_opts).unwrap();
    assert_eq!(stacked.get_used(), 2);
    let mut before_err: f32 = 0.0;
    let mut after_err: f32 = 0.0;
    for y in 40..88 {
        for x in 32..56 {
            let r: f32 = reference.get_pixel(x, y).0[0];
            before_err += (r - warped.get_pixel(x, y).0[0]).abs() * 0.5;
            after_err += (r - stacked.get_image().get_pixel(x, y).0[0]).abs();
        }
    }
    assert!(
        after_err < before_err * 0.65,
        "adaptive AP stack did not improve local crater alignment: before={before_err}, after={after_err}"
    );
}

#[test]
fn lucky_telemetry_ranks_seeing_quality_and_recommends_keep_fraction() {
    let mut frames: Vec<Rgba32FImage> = Vec::new();
    let blur_levels: [f32; 8] = [0.45, 0.25, 0.12, 0.06, 0.40, 0.04, 0.30, 0.18];
    for &amp in &blur_levels {
        let img: Rgba32FImage = Rgba32FImage::from_fn(48, 48, |x: u32, y: u32| {
            let v: f32 = 0.3 + amp * (x as f32 * 0.85).sin() * (y as f32 * 0.85).cos();
            Rgba([v, v, v, 1.0])
        });
        frames.push(img);
    }
    let refs: Vec<&Rgba32FImage> = frames.iter().collect();
    let tel: LuckyTelemetry = Astro::analyze_lucky_telemetry(&refs).unwrap();
    assert_eq!(tel.get_frame_count(), 8);
    assert_eq!(tel.get_sorted_indices()[0], 0);
    assert_eq!(tel.get_sorted_indices()[1], 4);
    assert_eq!(*tel.get_sorted_indices().last().unwrap(), 5);
    assert!((tel.get_sorted_scores()[0] - 1.0).abs() < 1.0e-5);
    for w in tel.get_sorted_scores().windows(2) {
        assert!(w[0] >= w[1]);
    }
    assert!(tel.get_p90_quality() >= tel.get_median_quality());
    assert!(tel.get_frames_above_50pct() >= tel.get_frames_above_75pct());
    assert!((0.1..=1.0).contains(&tel.get_recommended_keep()));
    assert!(Astro::analyze_lucky_telemetry(&[]).is_err());
}

#[test]
fn stabilize_roi_centers_drifting_planet_across_frames() {
    let shifts: [(f32, f32); 5] = [
        (0.0, 0.0),
        (8.5, -5.25),
        (-6.0, 7.5),
        (11.25, 4.0),
        (-9.5, -6.0),
    ];
    let frames: Vec<Rgba32FImage> = shifts
        .iter()
        .map(|&(dx, dy): &(f32, f32)| {
            Rgba32FImage::from_fn(96, 96, |x: u32, y: u32| {
                let cx: f32 = 48.0 + dx;
                let cy: f32 = 48.0 + dy;
                let r: f32 = (x as f32 + 0.5 - cx).hypot(y as f32 + 0.5 - cy);
                let v: f32 = if r < 14.0 {
                    0.85 * (1.0 - 0.25 * (r / 14.0))
                } else {
                    0.0
                };
                Rgba([v, v * 0.8, v * 0.6, 1.0])
            })
        })
        .collect();
    let refs: Vec<&Rgba32FImage> = frames.iter().collect();
    let mut opts: RoiStabilizeOptions = RoiStabilizeOptions::default();
    opts.set_registration(Registration::Planet)
        .set_crop_width(48)
        .set_crop_height(48);
    let (stabilized, offsets): (Vec<Rgba32FImage>, Vec<Offset>) =
        Astro::stabilize_roi(&refs, &opts).unwrap();
    assert_eq!(stabilized.len(), 5);
    assert_eq!(offsets.len(), 5);
    for (idx, frame) in stabilized.iter().enumerate() {
        assert_eq!(frame.dimensions(), (48, 48));
        let mut mx: f32 = 0.0;
        let mut my: f32 = 0.0;
        let mut sum: f32 = 0.0;
        for y in 0..48 {
            for x in 0..48 {
                let v: f32 = frame.get_pixel(x, y).0[0];
                if v > 0.1 {
                    mx += v * (x as f32 + 0.5);
                    my += v * (y as f32 + 0.5);
                    sum += v;
                }
            }
        }
        let cx: f32 = mx / sum;
        let cy: f32 = my / sum;
        assert!(
            (cx - 24.0).abs() < 0.6 && (cy - 24.0).abs() < 0.6,
            "frame {idx} planet not centered: ({cx}, {cy})"
        );
        assert!((offsets[idx].get_dx() - shifts[idx].0).abs() < 0.3);
        assert!((offsets[idx].get_dy() - shifts[idx].1).abs() < 0.3);
    }
    let mut auto_opts: RoiStabilizeOptions = RoiStabilizeOptions::default();
    auto_opts
        .set_registration(Registration::Planet)
        .set_crop_width(0)
        .set_crop_height(0)
        .set_padding(10);
    let (auto_frames, _auto_off): (Vec<Rgba32FImage>, Vec<Offset>) =
        Astro::stabilize_roi(&refs, &auto_opts).unwrap();
    assert_eq!(auto_frames.len(), 5);
    let (aw, ah): (u32, u32) = auto_frames[0].dimensions();
    assert!((44..=56).contains(&aw) && (44..=56).contains(&ah));
    let sparse_bayer: [Rgba32FImage; 2] = [
        synthetic_bayer_scene(BayerPattern::Rggb, 0.0, 0.0),
        synthetic_bayer_scene(BayerPattern::Rggb, 1.0, 1.0),
    ];
    let mut b_opts: BayerDrizzleOptions = BayerDrizzleOptions::default();
    b_opts
        .set_scale(2)
        .set_drop_fraction(0.75)
        .set_pattern(BayerPattern::Rggb)
        .set_registration(Registration::Surface)
        .set_sky_norm(SkyNormalization::Additive);
    let sparse_out: Rgba32FImage =
        Astro::drizzle_bayer(&[&sparse_bayer[0], &sparse_bayer[1]], &b_opts).unwrap();
    assert!(sparse_out.get_pixel(32, 32).0[0] > 0.6);
    assert!(sparse_out.as_raw().iter().all(|v: &f32| v.is_finite()));
}

#[test]
fn drizzle_bayer_scale_3_small_drop_has_no_interior_holes_and_preserves_transparent_border() {
    let flat: Rgba32FImage = Rgba32FImage::from_pixel(16, 16, Rgba([0.5, 0.5, 0.5, 1.0]));
    for drop_frac in [0.5_f32, 0.1_f32] {
        let mut opts: BayerDrizzleOptions = BayerDrizzleOptions::default();
        opts.set_scale(3)
            .set_drop_fraction(drop_frac)
            .set_pattern(BayerPattern::Rggb)
            .set_registration(Registration::None);
        let out: Rgba32FImage = Astro::drizzle_bayer(&[&flat], &opts).unwrap();
        assert_eq!(out.dimensions(), (48, 48));
        for y in 0..48 {
            for x in 0..48 {
                let p: [f32; 4] = out.get_pixel(x, y).0;
                assert!(
                    (p[0] - 0.5).abs() < 1.0e-3
                        && (p[1] - 0.5).abs() < 1.0e-3
                        && (p[2] - 0.5).abs() < 1.0e-3
                        && p[3] > 0.99,
                    "hole at ({x}, {y}) for scale=3 drop={drop_frac}: {p:?}"
                );
            }
        }
    }
    let bordered: Rgba32FImage = Rgba32FImage::from_fn(16, 16, |x: u32, y: u32| {
        if (4..12).contains(&x) && (4..12).contains(&y) {
            Rgba([0.5, 0.5, 0.5, 1.0])
        } else {
            Rgba([0.0, 0.0, 0.0, 0.0])
        }
    });
    let mut border_opts: BayerDrizzleOptions = BayerDrizzleOptions::default();
    border_opts
        .set_scale(3)
        .set_drop_fraction(0.1)
        .set_pattern(BayerPattern::Rggb)
        .set_registration(Registration::None);
    let border_out: Rgba32FImage = Astro::drizzle_bayer(&[&bordered], &border_opts).unwrap();
    assert_eq!(border_out.get_pixel(0, 0).0[3], 0.0);
    assert_eq!(border_out.get_pixel(47, 47).0[3], 0.0);
    let center: [f32; 4] = border_out.get_pixel(24, 24).0;
    assert!((center[0] - 0.5).abs() < 1.0e-3 && center[3] > 0.99);
}
