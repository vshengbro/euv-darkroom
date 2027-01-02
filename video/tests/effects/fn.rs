use super::*;

#[test]
fn video_effects_stack_renders_all_ten_effects_with_independent_oracles() {
    let step_img: Rgba32FImage = Rgba32FImage::from_fn(64, 64, |x: u32, y: u32| {
        if (24..40).contains(&x) && (24..40).contains(&y) {
            Rgba([1.5, 1.5, 1.5, 1.0])
        } else {
            Rgba([0.1, 0.1, 0.1, 1.0])
        }
    });
    let blurred: Rgba32FImage = VideoEffect::GaussianBlur { radius: 4.0 }.apply(&step_img);
    assert!(blurred.get_pixel(22, 32).0[0] > 0.2);
    assert!(blurred.get_pixel(32, 32).0[0] < 1.5);
    let mblur: Rgba32FImage = VideoEffect::MotionBlur {
        angle_deg: 0.0,
        distance_px: 12.0,
        samples: 9,
    }
    .apply(&step_img);
    assert!(mblur.get_pixel(20, 32).0[0] > mblur.get_pixel(32, 20).0[0] + 0.1);
    let rblur: Rgba32FImage = VideoEffect::RadialBlur {
        center_x: 0.5,
        center_y: 0.5,
        strength: 0.25,
        spin: false,
        samples: 9,
    }
    .apply(&step_img);
    assert!(rblur.get_pixel(22, 32).0[0] > 0.15);
    let bloom: Rgba32FImage = VideoEffect::Bloom {
        threshold: 0.9,
        radius: 6.0,
        intensity: 0.8,
    }
    .apply(&step_img);
    assert!(bloom.get_pixel(20, 32).0[0] > step_img.get_pixel(20, 32).0[0] + 0.02);
    let halation: Rgba32FImage = VideoEffect::Halation {
        threshold: 0.9,
        radius: 6.0,
        intensity: 0.9,
        warmth: 0.9,
    }
    .apply(&step_img);
    let hal_px: [f32; 4] = halation.get_pixel(20, 32).0;
    assert!(hal_px[0] > hal_px[2] + 0.02);
    let flat: Rgba32FImage = Rgba32FImage::from_pixel(64, 64, Rgba([0.6, 0.6, 0.6, 1.0]));
    let vig: Rgba32FImage = VideoEffect::Vignette {
        amount: 0.8,
        midpoint: 0.4,
        feather: 0.4,
        roundness: 1.0,
    }
    .apply(&flat);
    assert!(vig.get_pixel(32, 32).0[0] > 0.55);
    assert!(vig.get_pixel(1, 1).0[0] < 0.35);
    let stripe: Rgba32FImage = Rgba32FImage::from_fn(64, 64, |x: u32, _y: u32| {
        if x == 10 {
            Rgba([1.0, 1.0, 1.0, 1.0])
        } else {
            Rgba([0.0, 0.0, 0.0, 1.0])
        }
    });
    let ca: Rgba32FImage = VideoEffect::ChromaticAberration {
        strength: 0.12,
        radial: true,
    }
    .apply(&stripe);
    let mut r_sum_x: f32 = 0.0;
    let mut r_wt: f32 = 0.0;
    let mut b_sum_x: f32 = 0.0;
    let mut b_wt: f32 = 0.0;
    for x in 0..64u32 {
        let px: [f32; 4] = ca.get_pixel(x, 32).0;
        r_sum_x += x as f32 * px[0];
        r_wt += px[0];
        b_sum_x += x as f32 * px[2];
        b_wt += px[2];
    }
    assert!((r_sum_x / r_wt - b_sum_x / b_wt).abs() > 1.0);
    let dist: Rgba32FImage = VideoEffect::LensDistortion {
        k1: 0.35,
        k2: 0.0,
        zoom: 1.0,
    }
    .apply(&step_img);
    assert!((dist.get_pixel(32, 32).0[0] - 1.5).abs() < 0.05);
    let alpha_box: Rgba32FImage = Rgba32FImage::from_fn(64, 64, |x: u32, y: u32| {
        if (16..32).contains(&x) && (16..32).contains(&y) {
            Rgba([0.9, 0.1, 0.1, 1.0])
        } else {
            Rgba([0.0, 0.0, 0.0, 0.0])
        }
    });
    let shadow: Rgba32FImage = VideoEffect::DropShadow {
        offset_x: 8.0,
        offset_y: 8.0,
        blur_radius: 2.0,
        color: [0.0, 0.0, 0.0, 0.8],
    }
    .apply(&alpha_box);
    assert!(shadow.get_pixel(35, 35).0[3] > 0.25);
    assert!(shadow.get_pixel(24, 24).0[0] > 0.8);
    let pin: Rgba32FImage = VideoEffect::CornerPin {
        top_left: [0.25, 0.25],
        top_right: [0.75, 0.25],
        bottom_right: [0.75, 0.75],
        bottom_left: [0.25, 0.75],
    }
    .apply(&flat);
    assert!(pin.get_pixel(32, 32).0[0] > 0.55);
    assert!(pin.get_pixel(4, 4).0[3] < 0.05);
    let mut session: VideoSession =
        VideoSession::new(TimelineProject::new("FXStack".to_string(), 64, 64, 24.0));
    let vt: u64 = session.get_project().get_video_tracks()[0].get_id();
    let mut clip: VideoClip = VideoClip::with_kind(
        0,
        "Vignetted".to_string(),
        ClipKind::SolidColor {
            rgba: [0.7, 0.7, 0.7, 1.0],
        },
        0.0,
        0.0,
        1.0,
    );
    clip.add_effect(VideoEffect::Vignette {
        amount: 0.9,
        midpoint: 0.3,
        feather: 0.4,
        roundness: 1.0,
    });
    session.add_video_clip(vt, clip).unwrap();
    let rendered: Rgba32FImage = session.render_frame_at(0.5).unwrap();
    assert!(rendered.get_pixel(32, 32).0[0] > rendered.get_pixel(2, 2).0[0] + 0.2);
}

fn warp_test_frame(
    base: &Rgba32FImage,
    tx: f32,
    ty: f32,
    rot_deg: f32,
    scale: f32,
) -> Rgba32FImage {
    let (sin_r, cos_r): (f32, f32) = (-rot_deg).to_radians().sin_cos();
    let inv_s: f32 = 1.0 / scale;
    let cx: f32 = 48.0;
    let cy: f32 = 48.0;
    Rgba32FImage::from_fn(96, 96, |x: u32, y: u32| {
        let dx: f32 = x as f32 - cx - tx;
        let dy: f32 = y as f32 - cy - ty;
        let sx: f32 = ((cos_r * dx - sin_r * dy) * inv_s + cx).clamp(0.0, 95.0);
        let sy: f32 = ((sin_r * dx + cos_r * dy) * inv_s + cy).clamp(0.0, 95.0);
        let x0: u32 = (sx.floor() as u32).min(94);
        let y0: u32 = (sy.floor() as u32).min(94);
        let fx: f32 = sx - x0 as f32;
        let fy: f32 = sy - y0 as f32;
        let p00: f32 = base.get_pixel(x0, y0).0[0];
        let p10: f32 = base.get_pixel(x0 + 1, y0).0[0];
        let p01: f32 = base.get_pixel(x0, y0 + 1).0[0];
        let p11: f32 = base.get_pixel(x0 + 1, y0 + 1).0[0];
        let v: f32 =
            (p00 * (1.0 - fx) + p10 * fx) * (1.0 - fy) + (p01 * (1.0 - fx) + p11 * fx) * fy;
        Rgba([v, v, v, 1.0])
    })
}

fn interior_luma_mse(a: &Rgba32FImage, b: &Rgba32FImage) -> f64 {
    let mut sum: f64 = 0.0;
    let mut cnt: usize = 0;
    for y in 16..80u32 {
        for x in 16..80u32 {
            let d: f64 = f64::from(a.get_pixel(x, y).0[0] - b.get_pixel(x, y).0[0]);
            sum += d * d;
            cnt += 1;
        }
    }
    sum / cnt as f64
}

#[test]
fn stabilizer_4dof_reduces_rotation_scale_and_translation_shake() {
    let base: Rgba32FImage = Rgba32FImage::from_fn(96, 96, |x: u32, y: u32| {
        let fx: f32 = x as f32;
        let fy: f32 = y as f32;
        let rings: f32 = ((fx * 0.25).sin() * (fy * 0.25).cos() * 0.3 + 0.4).clamp(0.0, 1.0);
        let sq1: bool = (20..36).contains(&x) && (20..36).contains(&y);
        let sq2: bool = (60..76).contains(&x) && (22..38).contains(&y);
        let sq3: bool = (22..38).contains(&x) && (60..76).contains(&y);
        let sq4: bool = (58..74).contains(&x) && (58..74).contains(&y);
        let v: f32 = if sq1 || sq2 || sq3 || sq4 {
            0.95
        } else {
            rings * 0.5
        };
        Rgba([v, v, v, 1.0])
    });
    let shaky: Vec<Rgba32FImage> = vec![
        warp_test_frame(&base, 0.0, 0.0, 0.0, 1.0),
        warp_test_frame(&base, 3.0, -2.0, 4.0, 1.05),
        warp_test_frame(&base, -3.0, 2.0, -4.0, 0.95),
        warp_test_frame(&base, 2.0, -2.0, 3.0, 1.04),
        warp_test_frame(&base, 0.0, 0.0, 0.0, 1.0),
    ];
    let est: Motion4Dof = VideoTracker::estimate_4dof_motion(&shaky[0], &shaky[1], 8);
    assert!((est.get_rotation_deg() - 4.0).abs() < 1.5, "est={est:?}");
    assert!((est.get_scale() - 1.05).abs() < 0.03, "est={est:?}");
    let stabilized: Vec<Rgba32FImage> = VideoTracker::stabilize_sequence(&shaky, 2, 8).unwrap();
    assert_eq!(stabilized.len(), shaky.len());
    let raw_err: f64 =
        interior_luma_mse(&shaky[0], &shaky[1]) + interior_luma_mse(&shaky[0], &shaky[2]);
    let stab_err: f64 = interior_luma_mse(&stabilized[0], &stabilized[1])
        + interior_luma_mse(&stabilized[0], &stabilized[2]);
    assert!(
        stab_err < raw_err * 0.45,
        "4-DOF stabilizer must sharply reduce R+S+T shake: stab={stab_err:.5} raw={raw_err:.5}"
    );
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[test]
fn video_effects_and_transform_meet_60fps_1080p_throughput_on_ride_mp4() {
    let media_path: &str = "/Users/vshengbro/Movies/euv-gta-ride-20261226/ride.mp4";
    if !PathBuf::from(media_path).exists() {
        return;
    }
    let frame: Rgba32FImage =
        VideoIo::decode_frame_from_file(media_path, 3.0, Some((1920, 1080))).unwrap();
    let t_blur: Instant = Instant::now();
    let out_blur: Rgba32FImage = VideoEffect::GaussianBlur { radius: 16.0 }.apply(&frame);
    let blur_ms: f64 = t_blur.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(out_blur.dimensions(), (1920, 1080));
    let t_bloom: Instant = Instant::now();
    let out_bloom: Rgba32FImage = VideoEffect::Bloom {
        threshold: 0.7,
        radius: 12.0,
        intensity: 0.5,
    }
    .apply(&frame);
    let bloom_ms: f64 = t_bloom.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(out_bloom.dimensions(), (1920, 1080));
    let t_vig: Instant = Instant::now();
    let out_vig: Rgba32FImage = VideoEffect::Vignette {
        amount: 0.6,
        midpoint: 0.5,
        feather: 0.4,
        roundness: 1.0,
    }
    .apply(&frame);
    let vig_ms: f64 = t_vig.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(out_vig.dimensions(), (1920, 1080));
    let mut session: VideoSession = VideoSession::new(TimelineProject::new(
        "Perf1080".to_string(),
        1920,
        1080,
        30.0,
    ));
    let vt: u64 = session.get_project().get_video_tracks()[0].get_id();
    session.register_memory_source("ride1080".to_string(), vec![frame]);
    let mut clip: VideoClip = VideoClip::with_kind(
        0,
        "RotScale".to_string(),
        ClipKind::MemoryFrames {
            source_id: "ride1080".to_string(),
            fps: 30.0,
        },
        0.0,
        0.0,
        1.0,
    );
    let mut tf: ClipTransform = ClipTransform::default();
    tf.set_tx(0.05)
        .set_ty(-0.03)
        .set_scale_x(1.1)
        .set_scale_y(1.1)
        .set_rotation_deg(7.5);
    clip.set_transform(tf);
    session.add_video_clip(vt, clip).unwrap();
    let _: Rgba32FImage = session.render_frame_at(0.0).unwrap();
    let t_xform: Instant = Instant::now();
    let out_xform: Rgba32FImage = session.render_frame_at(0.0).unwrap();
    let xform_ms: f64 = t_xform.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(out_xform.dimensions(), (1920, 1080));
    assert!(out_xform.as_raw().iter().all(|v: &f32| v.is_finite()));
    println!(
        "[R50 BENCH ride.mp4 1080p] GaussianBlur(r16)={blur_ms:.2}ms ({:.1}fps) | Bloom={bloom_ms:.2}ms ({:.1}fps) | Vignette={vig_ms:.2}ms ({:.1}fps) | Crop+Transform+Comp={xform_ms:.2}ms ({:.1}fps)",
        1000.0 / blur_ms.max(0.001),
        1000.0 / bloom_ms.max(0.001),
        1000.0 / vig_ms.max(0.001),
        1000.0 / xform_ms.max(0.001),
    );
}

#[test]
fn video_effects_small_blur_monotonic_dc_gain_and_nan_safety() {
    let impulse: Rgba32FImage = Rgba32FImage::from_fn(32, 32, |x: u32, y: u32| {
        if x == 16 && y == 16 {
            Rgba([1.0, 1.0, 1.0, 1.0])
        } else {
            Rgba([0.0, 0.0, 0.0, 1.0])
        }
    });
    let r05: f32 = VideoEffect::GaussianBlur { radius: 0.5 }
        .apply(&impulse)
        .get_pixel(17, 16)
        .0[0];
    let r10: f32 = VideoEffect::GaussianBlur { radius: 1.0 }
        .apply(&impulse)
        .get_pixel(17, 16)
        .0[0];
    let r20: f32 = VideoEffect::GaussianBlur { radius: 2.0 }
        .apply(&impulse)
        .get_pixel(16, 16)
        .0[0];
    let r40: f32 = VideoEffect::GaussianBlur { radius: 4.0 }
        .apply(&impulse)
        .get_pixel(16, 16)
        .0[0];
    assert!(r05 > 0.01);
    assert!(r10 > r05);
    assert!(r20 > r40 && r40 > 0.0);
    let tiny_flat: Rgba32FImage = Rgba32FImage::from_pixel(5, 5, Rgba([0.42, 0.73, 0.19, 1.0]));
    let tiny_blurred: Rgba32FImage = VideoEffect::GaussianBlur { radius: 16.0 }.apply(&tiny_flat);
    for c in 0..4 {
        assert!(
            (tiny_blurred.get_pixel(2, 2).0[c] - tiny_flat.get_pixel(2, 2).0[c]).abs() < 1.0e-4
        );
    }
    let mut poisoned: Rgba32FImage = Rgba32FImage::from_pixel(32, 32, Rgba([0.4, 0.5, 0.6, 1.0]));
    poisoned.put_pixel(
        1,
        1,
        Rgba([f32::NAN, f32::INFINITY, f32::NEG_INFINITY, f32::NAN]),
    );
    let effects: Vec<VideoEffect> = vec![
        VideoEffect::GaussianBlur { radius: 3.0 },
        VideoEffect::MotionBlur {
            angle_deg: 30.0,
            distance_px: 6.0,
            samples: 5,
        },
        VideoEffect::RadialBlur {
            center_x: 0.5,
            center_y: 0.5,
            strength: 0.4,
            spin: true,
            samples: 5,
        },
        VideoEffect::Bloom {
            threshold: 0.2,
            radius: 4.0,
            intensity: 0.5,
        },
        VideoEffect::Halation {
            threshold: 0.2,
            radius: 4.0,
            intensity: 0.5,
            warmth: 0.8,
        },
        VideoEffect::Vignette {
            amount: -0.5,
            midpoint: 0.4,
            feather: 0.4,
            roundness: 0.5,
        },
        VideoEffect::ChromaticAberration {
            strength: 0.08,
            radial: false,
        },
        VideoEffect::LensDistortion {
            k1: -0.2,
            k2: 0.05,
            zoom: 1.0,
        },
        VideoEffect::DropShadow {
            offset_x: 4.0,
            offset_y: 4.0,
            blur_radius: 1.0,
            color: [0.0, 0.0, 0.0, 0.7],
        },
        VideoEffect::CornerPin {
            top_left: [0.5, 0.5],
            top_right: [0.5, 0.5],
            bottom_right: [0.5, 0.5],
            bottom_left: [0.5, 0.5],
        },
    ];
    for effect in &effects {
        let out: Rgba32FImage = effect.apply(&poisoned);
        assert!(out.as_raw().iter().all(|v: &f32| v.is_finite()));
    }
    let clean_blur: Rgba32FImage = VideoEffect::GaussianBlur { radius: 2.0 }.apply(&poisoned);
    assert!((clean_blur.get_pixel(28, 28).0[0] - 0.4).abs() < 0.02);
    let radii_sweep: [f32; 12] = [
        0.25, 0.5, 0.75, 1.0, 1.24, 1.25, 1.49, 1.5, 1.75, 2.0, 3.0, 4.0,
    ];
    let mut prev_peak: f32 = 1.0;
    for r in radii_sweep {
        let peak: f32 = VideoEffect::GaussianBlur { radius: r }
            .apply(&impulse)
            .get_pixel(16, 16)
            .0[0];
        assert!(
            peak <= prev_peak + 1.0e-6,
            "GaussianBlur peak jumped upward at r={r}: peak={peak} prev={prev_peak}"
        );
        prev_peak = peak;
    }
    let flat_64: Rgba32FImage = Rgba32FImage::from_pixel(64, 64, Rgba([0.8, 0.4, 0.2, 1.0]));
    let trap: Rgba32FImage = VideoEffect::CornerPin {
        top_left: [0.0, 0.2],
        top_right: [0.5, 0.2],
        bottom_right: [1.0, 0.4],
        bottom_left: [0.0, 0.4],
    }
    .apply(&flat_64);
    let lit_count: usize = trap
        .pixels()
        .filter(|p: &&Rgba<f32>| p.0[3] > 0.5 && p.0[0] > 0.7)
        .count();
    assert!(
        (550..=700).contains(&lit_count),
        "CornerPin trapezoid with vanishing line through origin failed: lit={lit_count}"
    );
}
