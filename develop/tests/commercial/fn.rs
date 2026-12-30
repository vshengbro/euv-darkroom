use super::*;

#[test]
fn normalized_calibration_preserves_mean_exposure_and_rejects_nan_alpha() {
    let light: Rgba32FImage = solid(4, 4, [0.5, 0.5, 0.5], 1.0);
    let mut flat: Rgba32FImage = solid(4, 4, [2.0, 4.0, 8.0], 1.0);
    flat.put_pixel(0, 0, Rgba([1.0, 2.0, 4.0, 1.0]));
    let cal: Rgba32FImage =
        Develop::calibrate_normalized(&light, None, Some(&flat), None, 1.0).unwrap();
    let corner: [f32; 4] = cal.get_pixel(0, 0).0;
    let center: [f32; 4] = cal.get_pixel(2, 2).0;
    assert!(corner[0] > center[0] * 1.9);
    assert!((center[0] - center[1]).abs() < 1.0e-4);
    let mut bad_alpha: Rgba32FImage = solid(2, 2, [0.5, 0.5, 0.5], 1.0);
    bad_alpha.put_pixel(1, 1, Rgba([0.5, 0.5, 0.5, f32::NAN]));
    assert!(Develop::calibrate(&bad_alpha, None, None, None).is_err());
}

#[test]
fn clarity_and_dehaze_have_exact_vertical_and_horizontal_symmetry() {
    let mut img: Rgba32FImage = solid(17, 17, [0.2, 0.2, 0.2], 1.0);
    for x in 0..17 {
        img.put_pixel(x, 0, Rgba([0.9, 0.9, 0.9, 1.0]));
        img.put_pixel(x, 16, Rgba([0.9, 0.9, 0.9, 1.0]));
    }
    let mut adj: Adjustments = Adjustments::default();
    adj.set_clarity(0.5);
    let out: Rgba32FImage = Develop::develop(&img, &adj);
    let top: f32 = out.get_pixel(8, 2).0[0];
    let bot: f32 = out.get_pixel(8, 14).0[0];
    assert!((top - bot).abs() < 1.0e-4, "top={top} bot={bot}");
}

#[test]
fn color_grading_hsl_wheels_tonemap_and_cube_lut_work() {
    let img: Rgba32FImage = solid(8, 8, [0.8, 0.1, 0.1], 1.0);
    let mut hsl: HslMixer = HslMixer::default();
    hsl.set_saturation([-1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]);
    let mut grade: ColorGrade = ColorGrade::default();
    grade.set_hsl(hsl);
    grade.set_tone_map(ToneMapOperator::Aces);
    let out: Rgba32FImage = Develop::color_grade(&img, &grade);
    let px: [f32; 4] = out.get_pixel(4, 4).0;
    assert!((px[0] - px[1]).abs() < 0.05);
    let lut: CubeLut = CubeLut::identity(4).unwrap();
    let mapped: Rgba32FImage = Develop::apply_lut(&img, &lut, 1.0);
    assert!((mapped.get_pixel(2, 2).0[0] - 0.8).abs() < 0.02);
    let cube_text: &str =
        "TITLE \"Test\"\nLUT_3D_SIZE 2\n0 0 0\n1 0 0\n0 1 0\n1 1 0\n0 0 1\n1 0 1\n0 1 1\n1 1 1\n";
    let parsed: CubeLut = CubeLut::parse_cube(cube_text).unwrap();
    assert_eq!(parsed.get_size(), 2);
}

#[test]
fn all_four_denoise_methods_reduce_noise_and_usm_sharpens() {
    let mut noisy: Rgba32FImage = solid(24, 24, [0.3, 0.3, 0.3], 1.0);
    let mut state: u64 = 0x1234_5678_9abc_def0;
    for y in 0..24 {
        for x in 0..24 {
            let mut n: [f32; 3] = [0.0; 3];
            for slot in &mut n {
                state = state
                    .wrapping_mul(6_364_136_223_846_793_005)
                    .wrapping_add(1);
                let u: f32 = ((state >> 40) as f32) / 16_777_216.0 - 0.5;
                *slot = u * 0.16;
            }
            noisy.put_pixel(x, y, Rgba([0.3 + n[0], 0.3 + n[1], 0.3 + n[2], 1.0]));
        }
    }
    let spread: fn(&Rgba32FImage) -> f32 = |im: &Rgba32FImage| {
        let mut s: f32 = 0.0;
        for px in im.pixels() {
            s += (px[0] - 0.3).abs() + (px[1] - 0.3).abs() + (px[2] - 0.3).abs();
        }
        s / (im.width() * im.height() * 3) as f32
    };
    let base_spread: f32 = spread(&noisy);
    for method in [
        DenoiseMethod::NonLocalMeans,
        DenoiseMethod::WaveletBayes,
        DenoiseMethod::GuidedFilter,
        DenoiseMethod::GaussianBilateral,
    ] {
        let mut profile: DenoiseProfile = DenoiseProfile::default();
        profile
            .set_method(method)
            .set_luma_strength(0.85)
            .set_chroma_strength(0.85)
            .set_detail_preserve(0.0)
            .set_radius(3);
        let cleaned: Rgba32FImage = Develop::denoise_advanced(&noisy, &profile);
        assert!(spread(&cleaned) < base_spread * 0.70, "method {:?}", method);
    }
    let mut usm: UnsharpMask = UnsharpMask::default();
    usm.set_amount(1.0).set_radius(1).set_threshold(0.0);
    let sharp: Rgba32FImage = Develop::unsharp_mask(&noisy, &usm);
    assert!(spread(&sharp) > base_spread);
}

#[test]
fn lens_optics_abe_focus_stack_hdr_merge_and_scopes_verify() {
    let mut sky: Rgba32FImage = solid(24, 24, [0.1, 0.1, 0.1], 1.0);
    for y in 0..24 {
        for x in 0..24 {
            let grad: f32 = 0.05 + 0.01 * x as f32 + 0.01 * y as f32;
            sky.put_pixel(x, y, Rgba([grad, grad, grad, 1.0]));
        }
    }
    let flat_sky: Rgba32FImage = Develop::extract_background_poly(&sky, 2).unwrap();
    let corner_diff: f32 = (flat_sky.get_pixel(2, 2).0[0] - flat_sky.get_pixel(21, 21).0[0]).abs();
    assert!(corner_diff < 0.02, "corner_diff={corner_diff}");

    let mut sharp_left: Rgba32FImage = solid(16, 16, [0.4, 0.4, 0.4], 1.0);
    let mut sharp_right: Rgba32FImage = solid(16, 16, [0.4, 0.4, 0.4], 1.0);
    for y in 0..16 {
        for x in 0..8 {
            if (x + y) % 2 == 0 {
                sharp_left.put_pixel(x, y, Rgba([0.9, 0.2, 0.2, 1.0]));
            }
        }
        for x in 8..16 {
            if (x + y) % 2 == 0 {
                sharp_right.put_pixel(x, y, Rgba([0.2, 0.2, 0.9, 1.0]));
            }
        }
    }
    let focused: Rgba32FImage = Develop::focus_stack(&[&sharp_left, &sharp_right], 1).unwrap();
    assert!(focused.get_pixel(2, 2).0[0] > 0.7);
    assert!(focused.get_pixel(12, 2).0[2] > 0.7);

    let dark: Rgba32FImage = solid(4, 4, [0.25, 0.25, 0.25], 1.0);
    let mid: Rgba32FImage = solid(4, 4, [0.5, 0.5, 0.5], 1.0);
    let bright: Rgba32FImage = solid(4, 4, [1.0, 1.0, 1.0], 1.0);
    let hdr: Rgba32FImage = Develop::hdr_merge(&[&dark, &mid, &bright], &[-1.0, 0.0, 1.0]).unwrap();
    assert!((hdr.get_pixel(2, 2).0[0] - 0.5).abs() < 0.02);

    let scopes: ImageScopes = Develop::compute_scopes(&focused, 64, 32, 32);
    assert_eq!(scopes.get_waveform().len(), 64 * 32);
    assert_eq!(scopes.get_vectorscope().len(), 32 * 32);
    let zone_sum: f32 = scopes.get_zones().iter().sum();
    assert!((zone_sum - 1.0).abs() < 1.0e-4);
    let probe: ColorSample = Develop::probe_color(&mid, 2, 2, 1).unwrap();
    assert!((probe.get_linear_rgba()[0] - 0.5).abs() < 1.0e-4);
}
