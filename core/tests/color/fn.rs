use super::*;

#[test]
fn color_spaces_roundtrip_and_color_sample_populates_all_dimensions() {
    let linear: [f32; 3] = [0.35, 0.18, 0.62];
    let lab: [f32; 3] = ColorMath::linear_to_lab(linear);
    let back_lab: [f32; 3] = ColorMath::lab_to_linear(lab);
    for c in 0..3 {
        assert!((linear[c] - back_lab[c]).abs() < 1.0e-4);
    }
    let oklab: [f32; 3] = ColorMath::linear_to_oklab(linear);
    let back_ok: [f32; 3] = ColorMath::oklab_to_linear(oklab);
    for c in 0..3 {
        assert!((linear[c] - back_ok[c]).abs() < 1.0e-4);
    }
    for space in [
        WorkingColorSpace::DisplayP3,
        WorkingColorSpace::AdobeRgb,
        WorkingColorSpace::AcesCg,
        WorkingColorSpace::Rec2020,
    ] {
        let converted: [f32; 3] = space.from_linear_srgb(linear);
        let restored: [f32; 3] = space.to_linear_srgb(converted);
        for c in 0..3 {
            assert!((linear[c] - restored[c]).abs() < 1.0e-4);
        }
    }
    let sample: ColorSample = ColorSample::from_linear([0.18, 0.18, 0.18, 1.0]);
    assert!(sample.get_ev_vs_gray().unwrap().abs() < 1.0e-5);
    assert_eq!(sample.get_srgb8()[3], 255);
    assert_eq!(sample.get_srgb16()[3], 65535);
    assert!(sample.get_hex().starts_with('#'));
}

#[test]
fn image_validation_rejects_nonfinite_alpha_and_median_matches_reference() {
    let mut bad: Rgba32FImage = Rgba32FImage::from_pixel(2, 2, Rgba([0.5, 0.5, 0.5, 1.0]));
    bad.put_pixel(1, 1, Rgba([0.5, 0.5, 0.5, f32::NAN]));
    assert!(ImageMath::validate_rgba(&bad).is_err());
    let mut odd: Vec<f32> = vec![9.0, 1.0, 5.0, 3.0, 7.0];
    assert_eq!(ImageMath::median_f32(&mut odd), 5.0);
    let mut even: Vec<f32> = vec![8.0, 2.0, 6.0, 4.0];
    assert_eq!(ImageMath::median_f32(&mut even), 5.0);
}

#[test]
fn wide_gamut_luminance_extended_srgb_and_cinema_transfer_curves_roundtrip() {
    for space in [
        WorkingColorSpace::LinearSrgb,
        WorkingColorSpace::DisplayP3,
        WorkingColorSpace::AdobeRgb,
        WorkingColorSpace::AcesCg,
        WorkingColorSpace::Rec2020,
    ] {
        let w: [f32; 3] = space.luminance_weights();
        assert!((w[0] + w[1] + w[2] - 1.0).abs() < 1.0e-4);
        assert!((space.luminance([1.0, 1.0, 1.0]) - 1.0).abs() < 1.0e-4);
    }
    let p3_red_y: f32 = ColorMath::luminance_in([1.0, 0.0, 0.0], WorkingColorSpace::DisplayP3);
    let srgb_red_y: f32 = ColorMath::luminance_in([1.0, 0.0, 0.0], WorkingColorSpace::LinearSrgb);
    assert!((p3_red_y - 0.228_974_6).abs() < 1.0e-4);
    assert!((p3_red_y - srgb_red_y).abs() > 0.01);
    for v in [-0.45_f32, -0.002, 0.0, 0.18, 1.0, 3.25] {
        let enc: f32 = ColorMath::linear_to_srgb_extended(v);
        let dec: f32 = ColorMath::srgb_to_linear_extended(enc);
        assert!((dec - v).abs() < 1.0e-4);
    }
    for tf in [
        TransferFunction::Srgb,
        TransferFunction::SrgbExtended,
        TransferFunction::PqSt2084,
        TransferFunction::Hlg,
        TransferFunction::AdobeRgb22,
        TransferFunction::Rec709,
        TransferFunction::AcesCct,
        TransferFunction::SonySLog3,
        TransferFunction::ArriLogC3,
        TransferFunction::ArriLogC4,
    ] {
        assert_eq!(TransferFunction::from_key(tf.key()), Some(tf));
        for v in [0.02_f32, 0.18, 0.65] {
            let encoded: f32 = tf.from_linear(v);
            let decoded: f32 = tf.to_linear(encoded);
            assert!(
                (decoded - v).abs() < 2.0e-4,
                "tf {:?} failed roundtrip for {}: enc={} dec={}",
                tf,
                v,
                encoded,
                decoded
            );
        }
    }
}

#[test]
fn polar_perceptual_ciede2000_bradford_and_soft_gamut_compression_match_references() {
    let rgb: [f32; 3] = [0.42, 0.19, 0.67];
    let oklch: [f32; 3] = ColorMath::linear_to_oklch(rgb);
    let back_oklch: [f32; 3] = ColorMath::oklch_to_linear(oklch);
    for c in 0..3 {
        assert!((rgb[c] - back_oklch[c]).abs() < 1.0e-4);
    }
    let lab: [f32; 3] = ColorMath::linear_to_lab(rgb);
    let lch: [f32; 3] = ColorMath::lab_to_lch(lab);
    let back_lch: [f32; 3] = ColorMath::lch_to_lab(lch);
    for c in 0..3 {
        assert!((lab[c] - back_lch[c]).abs() < 1.0e-4);
    }
    assert!((ColorMath::delta_e_76([50.0, 0.0, 0.0], [53.0, 4.0, 0.0]) - 5.0).abs() < 1.0e-5);
    let de1: f32 = ColorMath::delta_e_2000([50.0, 2.6772, -79.7751], [50.0, 0.0, -82.7485]);
    assert!((de1 - 2.0425).abs() < 2.0e-3);
    let de2: f32 = ColorMath::delta_e_2000([50.0, 3.1571, -77.2803], [50.0, 0.0, -82.7485]);
    assert!((de2 - 2.8615).abs() < 2.0e-3);
    let de7: f32 = ColorMath::delta_e_2000([50.0, -1.3802, -84.2814], [50.0, 0.0, -82.7485]);
    assert!((de7 - 1.0000).abs() < 2.0e-3);
    let d50: [f32; 3] = [0.964_22, 1.0, 0.825_21];
    let d65: [f32; 3] = [0.950_47, 1.0, 1.088_83];
    let mat: [[f32; 3]; 3] = ColorMath::bradford_adaptation_matrix(d50, d65);
    let adapted: [f32; 3] = [
        mat[0][0] * d50[0] + mat[0][1] * d50[1] + mat[0][2] * d50[2],
        mat[1][0] * d50[0] + mat[1][1] * d50[1] + mat[1][2] * d50[2],
        mat[2][0] * d50[0] + mat[2][1] * d50[1] + mat[2][2] * d50[2],
    ];
    for c in 0..3 {
        assert!((adapted[c] - d65[c]).abs() < 1.0e-4);
    }
    let neutral: [f32; 3] = ColorMath::kelvin_tint_gains_bradford(6504.0, 0.0);
    assert!((neutral[0] - 1.0).abs() < 0.03);
    assert!((neutral[1] - 1.0).abs() < 1.0e-5);
    assert!((neutral[2] - 1.0).abs() < 0.03);
    let tungsten: [f32; 3] = ColorMath::kelvin_tint_gains_bradford(3200.0, 0.0);
    assert!(tungsten[2] > tungsten[0]);
    let shade: [f32; 3] = ColorMath::kelvin_tint_gains_bradford(9000.0, 0.0);
    assert!(shade[0] > shade[2]);
    let in_gamut: [f32; 3] = ColorMath::compress_gamut_soft([0.5, 0.4, 0.3], 0.8, 1.2);
    for c in 0..3 {
        assert!((in_gamut[c] - [0.5, 0.4, 0.3][c]).abs() < 1.0e-5);
    }
    let out_gamut: [f32; 3] = ColorMath::compress_gamut_soft([-0.15, 0.8, 0.2], 0.8, 1.25);
    assert!(out_gamut[0] >= 0.0);
    assert!((out_gamut[1] - 0.8).abs() < 1.0e-5);
}

fn oracle_srgb_to_linear_f64(value: f64) -> f64 {
    let clamped: f64 = value.clamp(0.0, 1.0);
    if clamped <= 0.04045 {
        clamped / 12.92
    } else {
        ((clamped + 0.055) / 1.055).powf(2.4)
    }
}

fn oracle_linear_to_srgb_f32(value: f32) -> f32 {
    let clamped: f32 = value.clamp(0.0, 1.0);
    if clamped <= 0.003_130_8 {
        clamped * 12.92
    } else {
        1.055 * clamped.powf(1.0 / 2.4) - 0.055
    }
}

fn oracle_linear_to_srgb_u8(value: f32) -> u8 {
    (oracle_linear_to_srgb_f32(value) * 255.0)
        .round()
        .clamp(0.0, 255.0) as u8
}

fn oracle_linear_to_srgb_u16(value: f32) -> u16 {
    let clamped: f64 = f64::from(value).clamp(0.0, 1.0);
    let enc: f64 = if clamped <= 0.003_130_8 {
        clamped * 12.92
    } else {
        1.055 * clamped.powf(1.0 / 2.4) - 0.055
    };
    (enc * 65535.0).round().clamp(0.0, 65535.0) as u16
}

fn oracle_linear_to_oklab(rgb: [f32; 3]) -> [f32; 3] {
    let l: f64 = 0.412_221_46 * f64::from(rgb[0])
        + 0.536_332_55 * f64::from(rgb[1])
        + 0.051_445_995 * f64::from(rgb[2]);
    let m: f64 = 0.211_903_5 * f64::from(rgb[0])
        + 0.680_699_5 * f64::from(rgb[1])
        + 0.107_396_96 * f64::from(rgb[2]);
    let s: f64 = 0.088_302_46 * f64::from(rgb[0])
        + 0.281_718_84 * f64::from(rgb[1])
        + 0.629_978_7 * f64::from(rgb[2]);
    let l_: f64 = l.cbrt();
    let m_: f64 = m.cbrt();
    let s_: f64 = s.cbrt();
    [
        (0.210_454_26 * l_ + 0.793_617_8 * m_ - 0.004_072_047 * s_) as f32,
        (1.977_998_5 * l_ - 2.428_592_2 * m_ + 0.450_593_7 * s_) as f32,
        (0.025_904_037 * l_ + 0.782_771_77 * m_ - 0.808_675_77 * s_) as f32,
    ]
}

#[test]
fn srgb_lut_conversions_match_independent_ieee_formulas_with_exact_ulp_bounds() {
    assert_eq!(ColorMath::srgb_u8_to_linear(0), 0.0);
    assert_eq!(ColorMath::srgb_u8_to_linear(255), 1.0);
    let mut prev_u8: f32 = -1.0;
    for v in 0..=255u8 {
        let got: f32 = ColorMath::srgb_u8_to_linear(v);
        let expected: f32 = oracle_srgb_to_linear_f64(f64::from(v) / 255.0) as f32;
        assert!(
            (got - expected).abs() < 1.0e-6,
            "srgb_u8_to_linear({v}): got={got} expected={expected}"
        );
        assert!(got >= prev_u8);
        prev_u8 = got;
    }
    assert_eq!(ColorMath::srgb_u16_to_linear(0), 0.0);
    assert_eq!(ColorMath::srgb_u16_to_linear(65535), 1.0);
    let mut prev_u16: f32 = -1.0;
    for v in 0..=65535u16 {
        let got: f32 = ColorMath::srgb_u16_to_linear(v);
        let expected: f32 = oracle_srgb_to_linear_f64(f64::from(v) / 65535.0) as f32;
        assert!(
            (got - expected).abs() < 1.0e-6,
            "srgb_u16_to_linear({v}): got={got} expected={expected}"
        );
        assert!(got >= prev_u16);
        prev_u16 = got;
    }
    for edge in [
        -1.5_f32,
        -0.0,
        0.0,
        0.003_130_8,
        0.18,
        0.5,
        1.0,
        2.5,
        f32::INFINITY,
        f32::NEG_INFINITY,
        f32::NAN,
    ] {
        let got8: u8 = ColorMath::linear_to_srgb_u8(edge);
        let ref8: u8 = if edge.is_nan() {
            0
        } else {
            oracle_linear_to_srgb_u8(edge)
        };
        assert_eq!(got8, ref8, "u8 edge mismatch for {edge}");
        let got16: u16 = ColorMath::linear_to_srgb_u16(edge);
        let ref16: u16 = if edge.is_nan() {
            0
        } else {
            oracle_linear_to_srgb_u16(edge)
        };
        assert!(
            got16.abs_diff(ref16) <= 1,
            "u16 edge mismatch for {edge}: got={got16} ref={ref16}"
        );
    }
    for step in 0..=50_000u32 {
        let x: f32 = step as f32 / 50_000.0;
        assert_eq!(
            ColorMath::linear_to_srgb_u8(x),
            oracle_linear_to_srgb_u8(x),
            "0-ULP mismatch at x={x}"
        );
        let g16: u16 = ColorMath::linear_to_srgb_u16(x);
        let r16: u16 = oracle_linear_to_srgb_u16(x);
        assert!(
            g16.abs_diff(r16) <= 1,
            "u16 >1 ULP mismatch at x={x}: got={g16} ref={r16}"
        );
    }
    for k in 1..=255u32 {
        let boundary_s: f64 = (f64::from(k) - 0.5) / 255.0;
        let boundary_lin: f32 = oracle_srgb_to_linear_f64(boundary_s) as f32;
        let base_bits: u32 = boundary_lin.to_bits();
        for delta in -4i32..=4i32 {
            let bits: u32 = base_bits.wrapping_add_signed(delta);
            let x: f32 = f32::from_bits(bits);
            if x.is_finite() && (0.0..=1.0).contains(&x) {
                assert_eq!(
                    ColorMath::linear_to_srgb_u8(x),
                    oracle_linear_to_srgb_u8(x),
                    "boundary k={k} delta={delta} x={x}"
                );
            }
        }
    }
}

#[test]
fn batch_oklab_and_slice_color_apis_match_scalar_oracles_across_hdr_ranges() {
    for count in [17usize, 16_384usize] {
        let mut lin_rgb: Vec<[f32; 3]> = Vec::with_capacity(count);
        for i in 0..count {
            let t: f32 = i as f32 / count as f32;
            let r: f32 = if i % 11 == 0 { -0.25 + t } else { t * 4.5 };
            let g: f32 = ((i * 7) % 101) as f32 / 100.0;
            let b: f32 = if i % 13 == 0 { 0.0 } else { (1.0 - t) * 2.0 };
            lin_rgb.push([r, g, b]);
        }
        let mut oklab: Vec<[f32; 3]> = vec![[0.0; 3]; count];
        let mut back: Vec<[f32; 3]> = vec![[0.0; 3]; count];
        ColorMath::linear_to_oklab_batch(&lin_rgb, &mut oklab);
        ColorMath::oklab_to_linear_batch(&oklab, &mut back);
        for i in 0..count {
            let ref_lab: [f32; 3] = oracle_linear_to_oklab(lin_rgb[i]);
            for c in 0..3 {
                assert!(
                    (oklab[i][c] - ref_lab[c]).abs() < 1.0e-5,
                    "oklab batch mismatch at {i}[{c}]: got={} ref={}",
                    oklab[i][c],
                    ref_lab[c]
                );
                assert!(
                    (back[i][c] - lin_rgb[i][c]).abs() < 2.0e-4,
                    "oklab roundtrip mismatch at {i}[{c}]: got={} orig={}",
                    back[i][c],
                    lin_rgb[i][c]
                );
            }
        }
        let mut src_u8: Vec<u8> = Vec::with_capacity(count * 4);
        for i in 0..count {
            src_u8.push((i % 256) as u8);
            src_u8.push(((i * 3) % 256) as u8);
            src_u8.push(((i * 7 + 19) % 256) as u8);
            src_u8.push(((i * 13) % 256) as u8);
        }
        let mut lin_rgba: Vec<f32> = vec![0.0; count * 4];
        ColorMath::srgb8_to_linear_rgba_slice(&src_u8, &mut lin_rgba);
        for i in 0..count {
            let base: usize = i * 4;
            for c in 0..3 {
                let expected: f32 =
                    oracle_srgb_to_linear_f64(f64::from(src_u8[base + c]) / 255.0) as f32;
                assert!((lin_rgba[base + c] - expected).abs() < 1.0e-6);
            }
            assert!((lin_rgba[base + 3] - f32::from(src_u8[base + 3]) / 255.0).abs() < 1.0e-6);
        }
        let mut dst_u8: Vec<u8> = vec![0; count * 4];
        ColorMath::linear_rgba_to_srgb8_slice(&lin_rgba, &mut dst_u8);
        assert_eq!(dst_u8, src_u8);
        let mut dst_u16: Vec<u16> = vec![0; count * 4];
        ColorMath::linear_rgba_to_srgb16_slice(&lin_rgba, &mut dst_u16);
        for i in 0..count {
            let base: usize = i * 4;
            for c in 0..3 {
                let expected: u16 = oracle_linear_to_srgb_u16(lin_rgba[base + c]);
                assert!(dst_u16[base + c].abs_diff(expected) <= 1);
            }
            let expected_a: u16 = (lin_rgba[base + 3].clamp(0.0, 1.0) * 65535.0).round() as u16;
            assert_eq!(dst_u16[base + 3], expected_a);
        }
        let matrix: [[f32; 3]; 3] = [
            [0.822_462_1, 0.177_538, 0.0],
            [0.033_194_2, 0.966_805_8, 0.0],
            [0.017_082_6, 0.072_397_4, 0.910_519_9],
        ];
        let mut pixels: Vec<[f32; 4]> = (0..count)
            .map(|i: usize| {
                let base: usize = i * 4;
                [
                    lin_rgba[base],
                    lin_rgba[base + 1],
                    lin_rgba[base + 2],
                    lin_rgba[base + 3],
                ]
            })
            .collect();
        let orig: Vec<[f32; 4]> = pixels.clone();
        ColorMath::apply_matrix3_slice(&mut pixels, matrix);
        for i in 0..count {
            let p: [f32; 4] = orig[i];
            let exp_r: f32 = matrix[0][0] * p[0] + matrix[0][1] * p[1] + matrix[0][2] * p[2];
            let exp_g: f32 = matrix[1][0] * p[0] + matrix[1][1] * p[1] + matrix[1][2] * p[2];
            let exp_b: f32 = matrix[2][0] * p[0] + matrix[2][1] * p[1] + matrix[2][2] * p[2];
            assert!((pixels[i][0] - exp_r).abs() < 1.0e-5);
            assert!((pixels[i][1] - exp_g).abs() < 1.0e-5);
            assert!((pixels[i][2] - exp_b).abs() < 1.0e-5);
            assert_eq!(pixels[i][3].to_bits(), p[3].to_bits());
        }
    }
    for tf in [
        TransferFunction::Srgb,
        TransferFunction::SrgbExtended,
        TransferFunction::PqSt2084,
        TransferFunction::Hlg,
        TransferFunction::AdobeRgb22,
        TransferFunction::Rec709,
        TransferFunction::AcesCct,
        TransferFunction::SonySLog3,
        TransferFunction::ArriLogC3,
        TransferFunction::ArriLogC4,
    ] {
        let input: Vec<f32> = (0..5000usize)
            .map(|i: usize| 0.01 + 0.98 * (i as f32 / 4999.0))
            .collect();
        let mut encoded: Vec<f32> = input.clone();
        ColorMath::apply_transfer_slice(&mut encoded, tf, false);
        for (i, &v) in encoded.iter().enumerate() {
            let expected: f32 = tf.from_linear(input[i]);
            assert!(
                (v - expected).abs() < 1.0e-5,
                "apply_transfer_slice encode mismatch for {:?} at {i}",
                tf
            );
        }
        let mut decoded: Vec<f32> = encoded.clone();
        ColorMath::apply_transfer_slice(&mut decoded, tf, true);
        for (i, &v) in decoded.iter().enumerate() {
            let expected: f32 = tf.to_linear(encoded[i]);
            assert!(
                (v - expected).abs() < 1.0e-5,
                "apply_transfer_slice decode mismatch for {:?} at {i}",
                tf
            );
        }
    }
}

#[test]
fn commercial_color_primitives_satisfy_color_science_invariants() {
    let aces_black: [f32; 3] = ColorMath::aces_rrt_odt_ap1([0.0, 0.0, 0.0]);
    assert_eq!(aces_black, [0.0, 0.0, 0.0]);
    let mut prev_aces_y: f32 = -1.0;
    for level in [0.0_f32, 0.05, 0.18, 0.5, 1.0, 4.0, 16.0, 100.0] {
        let out: [f32; 3] = ColorMath::aces_rrt_odt_ap1([level, level, level]);
        assert!(
            out.iter()
                .all(|v: &f32| v.is_finite() && (0.0..=1.0).contains(v))
        );
        assert!((out[0] - out[1]).abs() < 1.0e-3 && (out[1] - out[2]).abs() < 1.0e-3);
        let y: f32 = ColorMath::luminance(out);
        assert!(y >= prev_aces_y);
        prev_aces_y = y;
    }
    let aces_hdr_red: [f32; 3] = ColorMath::aces_rrt_odt_ap1([20.0, 0.1, 0.1]);
    assert!(aces_hdr_red[0] > aces_hdr_red[1] && aces_hdr_red[1] > 0.1);
    let aces_neg: [f32; 3] = ColorMath::aces_rrt_odt_ap1([-0.5, 0.2, 5.0]);
    assert!(
        aces_neg
            .iter()
            .all(|v: &f32| v.is_finite() && (0.0..=1.0).contains(v))
    );
    let agx_black: [f32; 3] = ColorMath::agx_inset_outset([0.0, 0.0, 0.0]);
    assert!(
        agx_black
            .iter()
            .all(|v: &f32| v.is_finite() && *v <= 1.0e-4)
    );
    let mut prev_agx_y: f32 = -1.0;
    for level in [0.0_f32, 0.02, 0.18, 0.5, 1.0, 4.0, 16.0, 64.0] {
        let out: [f32; 3] = ColorMath::agx_inset_outset([level, level, level]);
        assert!(
            out.iter()
                .all(|v: &f32| v.is_finite() && (0.0..=1.0).contains(v))
        );
        assert!((out[0] - out[1]).abs() < 2.0e-3 && (out[1] - out[2]).abs() < 2.0e-3);
        let y: f32 = ColorMath::luminance(out);
        assert!(y >= prev_agx_y);
        prev_agx_y = y;
    }
    let agx_mid: [f32; 3] = ColorMath::agx_inset_outset([0.18, 0.18, 0.18]);
    assert!((agx_mid[1] - 0.21).abs() < 0.05);
    let agx_hdr_red: [f32; 3] = ColorMath::agx_inset_outset([20.0, 0.0, 0.0]);
    assert!(agx_hdr_red[0] > agx_hdr_red[1] && agx_hdr_red[1] > 0.1);
    let in_gamut: [f32; 3] = [0.42, 0.25, 0.68];
    let kept: [f32; 3] = ColorMath::oklch_gamut_map(in_gamut, WorkingColorSpace::LinearSrgb);
    assert_eq!(kept, in_gamut);
    let p3_red_in_srgb: [f32; 3] = WorkingColorSpace::DisplayP3.to_linear_srgb([1.0, 0.0, 0.0]);
    assert!(p3_red_in_srgb[0] > 1.0 && p3_red_in_srgb[1] < 0.0);
    let p3_kept: [f32; 3] =
        ColorMath::oklch_gamut_map(p3_red_in_srgb, WorkingColorSpace::DisplayP3);
    for c in 0..3 {
        assert!((p3_kept[c] - p3_red_in_srgb[c]).abs() < 1.0e-5);
    }
    let mapped_srgb: [f32; 3] =
        ColorMath::oklch_gamut_map(p3_red_in_srgb, WorkingColorSpace::LinearSrgb);
    assert!(
        mapped_srgb
            .iter()
            .all(|v: &f32| (-1.0e-5..=1.0 + 1.0e-5).contains(v))
    );
    let orig_lch: [f32; 3] = ColorMath::linear_to_oklch(p3_red_in_srgb);
    let mapped_lch: [f32; 3] = ColorMath::linear_to_oklch(mapped_srgb);
    assert!((orig_lch[0] - mapped_lch[0]).abs() < 2.0e-3);
    let hue_diff: f32 = ((orig_lch[2] - mapped_lch[2] + 540.0) % 360.0 - 180.0).abs();
    assert!(hue_diff < 1.0);
    assert!(mapped_lch[1] <= orig_lch[1] + 1.0e-4 && mapped_lch[1] > 0.15);
    let rec2020_green_srgb: [f32; 3] = WorkingColorSpace::Rec2020.to_linear_srgb([0.0, 0.8, 0.0]);
    let mapped_p3: [f32; 3] =
        ColorMath::oklch_gamut_map(rec2020_green_srgb, WorkingColorSpace::DisplayP3);
    let in_p3: [f32; 3] = WorkingColorSpace::DisplayP3.from_linear_srgb(mapped_p3);
    assert!(
        in_p3
            .iter()
            .all(|v: &f32| (-1.0e-4..=1.0 + 1.0e-4).contains(v))
    );
    let d65_xy: [f32; 2] = ColorMath::cie_1931_xy([1.0, 1.0, 1.0]);
    assert!((d65_xy[0] - 0.312_726_6).abs() < 2.0e-4);
    assert!((d65_xy[1] - 0.329_023_1).abs() < 2.0e-4);
    let red_xy: [f32; 2] = ColorMath::cie_1931_xy([1.0, 0.0, 0.0]);
    assert!((red_xy[0] - 0.64).abs() < 5.0e-4 && (red_xy[1] - 0.33).abs() < 5.0e-4);
    let green_xy: [f32; 2] = ColorMath::cie_1931_xy([0.0, 1.0, 0.0]);
    assert!((green_xy[0] - 0.30).abs() < 5.0e-4 && (green_xy[1] - 0.60).abs() < 5.0e-4);
    let blue_xy: [f32; 2] = ColorMath::cie_1931_xy([0.0, 0.0, 1.0]);
    assert!((blue_xy[0] - 0.15).abs() < 5.0e-4 && (blue_xy[1] - 0.06).abs() < 5.0e-4);
    let black_xy: [f32; 2] = ColorMath::cie_1931_xy([0.0, 0.0, 0.0]);
    assert!((black_xy[0] - 0.312_726_6).abs() < 2.0e-4);
    for (xy, expected_k, tol) in [
        ([0.447_57_f32, 0.407_45], 2856.0_f32, 15.0_f32),
        ([0.345_67, 0.358_50], 5003.0, 15.0),
        ([0.332_42, 0.347_43], 5503.0, 15.0),
        ([0.312_726_6, 0.329_023_1], 6504.0, 15.0),
        ([0.299_02, 0.314_85], 7504.0, 20.0),
    ] {
        let got_k: f32 = ColorMath::cct_from_xy(xy);
        assert!(
            (got_k - expected_k).abs() < tol,
            "cct_from_xy({xy:?}): got={got_k} expected={expected_k}"
        );
    }
    for target_k in [
        2000.0_f32, 3200.0, 5000.0, 6504.0, 10_000.0, 15_000.0, 20_000.0,
    ] {
        let xyz: [f32; 3] = ColorMath::planckian_white_xyz(target_k, 0.0);
        let sum: f32 = xyz[0] + xyz[1] + xyz[2];
        let got_k: f32 = ColorMath::cct_from_xy([xyz[0] / sum, xyz[1] / sum]);
        assert!(
            ((got_k - target_k) / target_k).abs() < 0.02,
            "cct roundtrip for {target_k}: got={got_k}"
        );
    }
    let size: usize = 9;
    let denom: f32 = (size - 1) as f32;
    let mut affine_lut: Vec<[f32; 3]> = Vec::with_capacity(size * size * size);
    for b in 0..size {
        for g in 0..size {
            for r in 0..size {
                let rf: f32 = r as f32 / denom;
                let gf: f32 = g as f32 / denom;
                let bf: f32 = b as f32 / denom;
                affine_lut.push([
                    0.5 * rf + 0.3 * gf + 0.1 * bf + 0.05,
                    0.1 * rf + 0.6 * gf + 0.2 * bf + 0.02,
                    0.2 * rf + 0.1 * gf + 0.55 * bf + 0.08,
                ]);
            }
        }
    }
    let simplex_probes: [[f32; 3]; 8] = [
        [0.0, 0.0, 0.0],
        [1.0, 1.0, 1.0],
        [0.47, 0.31, 0.19],
        [0.47, 0.19, 0.31],
        [0.31, 0.19, 0.47],
        [0.19, 0.31, 0.47],
        [0.19, 0.47, 0.31],
        [0.31, 0.47, 0.19],
    ];
    for probe in simplex_probes {
        let got: [f32; 3] = ColorMath::sample_lut_3d_tetrahedral(&affine_lut, size, probe);
        let expected: [f32; 3] = [
            0.5 * probe[0] + 0.3 * probe[1] + 0.1 * probe[2] + 0.05,
            0.1 * probe[0] + 0.6 * probe[1] + 0.2 * probe[2] + 0.02,
            0.2 * probe[0] + 0.1 * probe[1] + 0.55 * probe[2] + 0.08,
        ];
        for c in 0..3 {
            assert!(
                (got[c] - expected[c]).abs() < 1.0e-5,
                "tetrahedral LUT mismatch for {probe:?}[{c}]: got={} exp={}",
                got[c],
                expected[c]
            );
        }
    }
    assert_eq!(
        ColorMath::sample_lut_3d_tetrahedral(&[], 0, [0.2, 0.4, 0.6]),
        [0.2, 0.4, 0.6]
    );
}

#[test]
fn oklab_handles_extreme_finite_hdr_values_without_nan() {
    let extreme_inputs: [[f32; 3]; 13] = [
        [2.0e38, 2.0e38, 2.0e38],
        [-2.0e38, -2.0e38, -2.0e38],
        [1.5e38, 2.5e38, 0.5e38],
        [0.0, 0.0, 0.0],
        [0.5, 0.25, 0.75],
        [1.0e20, 2.0e20, 3.0e20],
        [1.0e28, 1.0e28, 1.0e28],
        [1.0e36, 1.0e36, 1.0e36],
        [1.06e37, 1.06e37, 1.06e37],
        [8.5e37, 8.5e37, 8.5e37],
        [f32::MAX, 0.0, 0.0],
        [3.0e38, 1.0e38, 2.0e38],
        [2.5e38, -1.5e38, 2.0e38],
    ];
    for rgb in extreme_inputs {
        let got: [f32; 3] = ColorMath::linear_to_oklab(rgb);
        let expected: [f32; 3] = oracle_linear_to_oklab(rgb);
        let scale: f32 = expected[0]
            .abs()
            .max(expected[1].abs())
            .max(expected[2].abs())
            .max(1.0);
        for c in 0..3 {
            assert!(
                got[c].is_finite(),
                "linear_to_oklab({rgb:?})[{c}] was non-finite: {}",
                got[c]
            );
            assert!(
                (got[c] - expected[c]).abs() / scale < 1.0e-5,
                "linear_to_oklab({rgb:?})[{c}] mismatch: got={} exp={} scale={}",
                got[c],
                expected[c],
                scale
            );
        }
    }
    let mut batch_out: [[f32; 3]; 13] = [[0.0; 3]; 13];
    ColorMath::linear_to_oklab_batch(&extreme_inputs, &mut batch_out);
    for i in 0..extreme_inputs.len() {
        let expected: [f32; 3] = oracle_linear_to_oklab(extreme_inputs[i]);
        let scale: f32 = expected[0]
            .abs()
            .max(expected[1].abs())
            .max(expected[2].abs())
            .max(1.0);
        for c in 0..3 {
            assert!(batch_out[i][c].is_finite());
            assert!((batch_out[i][c] - expected[c]).abs() / scale < 1.0e-5);
        }
    }
}

#[test]
fn color_perf_benchmark_vs_scalar_baseline() {
    let pixel_count: usize = if cfg!(debug_assertions) {
        16_384
    } else {
        1_048_576
    };
    let mut lin_rgba: Vec<f32> = Vec::with_capacity(pixel_count * 4);
    let mut lin_rgb: Vec<[f32; 3]> = Vec::with_capacity(pixel_count);
    for i in 0..pixel_count {
        let r: f32 = ((i * 37) % 1000) as f32 / 1000.0;
        let g: f32 = ((i * 73) % 1000) as f32 / 1000.0;
        let b: f32 = ((i * 109) % 1000) as f32 / 1000.0;
        lin_rgba.extend_from_slice(&[r, g, b, 1.0]);
        lin_rgb.push([r, g, b]);
    }
    let iters: usize = if cfg!(debug_assertions) { 1 } else { 5 };
    let mut dst_u8_scalar: Vec<u8> = vec![0; pixel_count * 4];
    let mut dst_u8_fast: Vec<u8> = vec![0; pixel_count * 4];
    let mut scalar_srgb_runs: Vec<f64> = Vec::with_capacity(iters);
    let mut fast_srgb_runs: Vec<f64> = Vec::with_capacity(iters);
    ColorMath::linear_rgba_to_srgb8_slice(&lin_rgba, &mut dst_u8_fast);
    for _ in 0..iters {
        let t0: Instant = Instant::now();
        for i in 0..pixel_count {
            let base: usize = i * 4;
            dst_u8_scalar[base] = oracle_linear_to_srgb_u8(lin_rgba[base]);
            dst_u8_scalar[base + 1] = oracle_linear_to_srgb_u8(lin_rgba[base + 1]);
            dst_u8_scalar[base + 2] = oracle_linear_to_srgb_u8(lin_rgba[base + 2]);
            dst_u8_scalar[base + 3] = (lin_rgba[base + 3].clamp(0.0, 1.0) * 255.0).round() as u8;
        }
        scalar_srgb_runs.push(t0.elapsed().as_nanos().max(1) as f64);
        black_box(&dst_u8_scalar);
        let t1: Instant = Instant::now();
        ColorMath::linear_rgba_to_srgb8_slice(black_box(&lin_rgba), &mut dst_u8_fast);
        fast_srgb_runs.push(t1.elapsed().as_nanos().max(1) as f64);
        black_box(&dst_u8_fast);
    }
    scalar_srgb_runs.sort_by(|a: &f64, b: &f64| a.total_cmp(b));
    fast_srgb_runs.sort_by(|a: &f64, b: &f64| a.total_cmp(b));
    let scalar_srgb_ns: f64 = scalar_srgb_runs[iters / 2];
    let fast_srgb_ns: f64 = fast_srgb_runs[iters / 2];
    assert_eq!(dst_u8_fast, dst_u8_scalar);
    let mut oklab_scalar: Vec<[f32; 3]> = vec![[0.0; 3]; pixel_count];
    let mut oklab_fast: Vec<[f32; 3]> = vec![[0.0; 3]; pixel_count];
    let mut scalar_ok_runs: Vec<f64> = Vec::with_capacity(iters);
    let mut fast_ok_runs: Vec<f64> = Vec::with_capacity(iters);
    ColorMath::linear_to_oklab_batch(&lin_rgb, &mut oklab_fast);
    for _ in 0..iters {
        let t2: Instant = Instant::now();
        for i in 0..pixel_count {
            oklab_scalar[i] = oracle_linear_to_oklab(lin_rgb[i]);
        }
        scalar_ok_runs.push(t2.elapsed().as_nanos().max(1) as f64);
        black_box(&oklab_scalar);
        let t3: Instant = Instant::now();
        ColorMath::linear_to_oklab_batch(black_box(&lin_rgb), &mut oklab_fast);
        fast_ok_runs.push(t3.elapsed().as_nanos().max(1) as f64);
        black_box(&oklab_fast);
    }
    scalar_ok_runs.sort_by(|a: &f64, b: &f64| a.total_cmp(b));
    fast_ok_runs.sort_by(|a: &f64, b: &f64| a.total_cmp(b));
    let scalar_ok_ns: f64 = scalar_ok_runs[iters / 2];
    let fast_ok_ns: f64 = fast_ok_runs[iters / 2];
    let srgb_speedup: f64 = scalar_srgb_ns / fast_srgb_ns;
    let ok_speedup: f64 = scalar_ok_ns / fast_ok_ns;
    println!(
        "[bench:color] n={} srgb8: {:.2}ms -> {:.2}ms ({:.1}x) | oklab: {:.2}ms -> {:.2}ms ({:.1}x)",
        pixel_count,
        scalar_srgb_ns / 1.0e6,
        fast_srgb_ns / 1.0e6,
        srgb_speedup,
        scalar_ok_ns / 1.0e6,
        fast_ok_ns / 1.0e6,
        ok_speedup,
    );
    for i in (0..pixel_count).step_by(257) {
        for c in 0..3 {
            assert!((oklab_fast[i][c] - oklab_scalar[i][c]).abs() < 1.0e-5);
        }
    }
}

#[test]
fn all_10_transfer_curves_slice_match_scalar_formulas_across_sdr_and_hdr() {
    let sample_count: usize = 20_000;
    let mut lin_samples: Vec<f32> = Vec::with_capacity(sample_count);
    for i in 0..sample_count {
        let v: f32 = if i < 200 {
            -0.5 + 0.5 * (i as f32 / 200.0)
        } else if i < 2000 {
            1.0e-5 * (1000.0_f32).powf((i - 200) as f32 / 1800.0)
        } else if i < 18_000 {
            (i - 2000) as f32 / 16_000.0
        } else {
            1.0 + 63.0 * ((i - 18_000) as f32 / 2000.0).powi(2)
        };
        lin_samples.push(v);
    }
    for tf in [
        TransferFunction::Srgb,
        TransferFunction::SrgbExtended,
        TransferFunction::PqSt2084,
        TransferFunction::Hlg,
        TransferFunction::AdobeRgb22,
        TransferFunction::Rec709,
        TransferFunction::AcesCct,
        TransferFunction::SonySLog3,
        TransferFunction::ArriLogC3,
        TransferFunction::ArriLogC4,
    ] {
        let mut encoded: Vec<f32> = lin_samples.clone();
        ColorMath::apply_transfer_slice(&mut encoded, tf, false);
        for (i, &got) in encoded.iter().enumerate() {
            let expected: f32 = tf.from_linear(lin_samples[i]);
            let scale: f32 = expected.abs().max(1.0);
            assert!(
                (got - expected).abs() / scale < 2.0e-5,
                "encode mismatch for {:?} at idx {i} (in={}): got={got} exp={expected}",
                tf,
                lin_samples[i]
            );
        }
        let mut decoded: Vec<f32> = encoded.clone();
        ColorMath::apply_transfer_slice(&mut decoded, tf, true);
        for (i, &got) in decoded.iter().enumerate() {
            let expected: f32 = tf.to_linear(encoded[i]);
            let scale: f32 = expected.abs().max(1.0);
            assert!(
                (got - expected).abs() / scale < 2.0e-5,
                "decode mismatch for {:?} at idx {i} (in={}): got={got} exp={expected}",
                tf,
                encoded[i]
            );
        }
    }
}

#[test]
fn delta_e_2000_slice_matches_scalar_sharma_oracle_and_edge_cases() {
    let count: usize = 20_000;
    let mut a: Vec<[f32; 3]> = Vec::with_capacity(count);
    let mut b: Vec<[f32; 3]> = Vec::with_capacity(count);
    a.push([50.0, 0.0, 0.0]);
    b.push([50.0, 0.0, 0.0]);
    a.push([50.0, 2.6772, -79.7751]);
    b.push([50.0, 0.0, -82.7485]);
    a.push([50.0, 3.1571, -77.2803]);
    b.push([50.0, 0.0, -82.7485]);
    a.push([50.0, 2.8361, -74.02]);
    b.push([50.0, 0.0, -82.7485]);
    a.push([60.0, 45.0, -1.0]);
    b.push([60.0, 45.0, 1.0]);
    a.push([25.0, -30.0, -40.0]);
    b.push([75.0, 35.0, 45.0]);
    while a.len() < count {
        let i: usize = a.len();
        let l1: f32 = ((i * 17) % 1000) as f32 * 0.1;
        let a1: f32 = ((i * 43) % 2000) as f32 * 0.1 - 100.0;
        let b1: f32 = ((i * 89) % 2000) as f32 * 0.1 - 100.0;
        let l2: f32 = ((i * 29 + 13) % 1000) as f32 * 0.1;
        let a2: f32 = ((i * 67 + 7) % 2000) as f32 * 0.1 - 100.0;
        let b2: f32 = ((i * 101 + 3) % 2000) as f32 * 0.1 - 100.0;
        a.push([l1, a1, b1]);
        b.push([l2, a2, b2]);
    }
    let mut out: Vec<f32> = vec![0.0; count];
    ColorMath::delta_e_2000_slice(&a, &b, &mut out);
    assert_eq!(out[0], 0.0);
    for i in 0..count {
        let expected: f32 = ColorMath::delta_e_2000(a[i], b[i]);
        assert!(
            (out[i] - expected).abs() < 1.0e-4,
            "delta_e_2000_slice mismatch at {i}: a={:?} b={:?} got={} exp={}",
            a[i],
            b[i],
            out[i],
            expected
        );
    }
}

#[test]
fn sample_lut_3d_tetrahedral_slice_matches_scalar_and_preserves_alpha() {
    let size: usize = 17;
    let mut lut: Vec<[f32; 3]> = Vec::with_capacity(size * size * size);
    for b_idx in 0..size {
        for g_idx in 0..size {
            for r_idx in 0..size {
                let r: f32 = r_idx as f32 / (size - 1) as f32;
                let g: f32 = g_idx as f32 / (size - 1) as f32;
                let b: f32 = b_idx as f32 / (size - 1) as f32;
                lut.push([
                    (0.75 * r + 0.2 * g + 0.05 * b).powf(0.9),
                    (0.1 * r + 0.8 * g + 0.1 * b).powf(1.05),
                    (0.05 * r + 0.15 * g + 0.8 * b).powf(0.95),
                ]);
            }
        }
    }
    let count: usize = 20_000;
    let mut pixels: Vec<[f32; 4]> = (0..count)
        .map(|i: usize| {
            [
                ((i * 37) % 1009) as f32 / 1008.0,
                ((i * 73) % 1009) as f32 / 1008.0,
                ((i * 109) % 1009) as f32 / 1008.0,
                ((i * 53) % 256) as f32 / 255.0,
            ]
        })
        .collect();
    pixels[0] = [-0.25, 1.5, f32::NAN, 0.37];
    let orig: Vec<[f32; 4]> = pixels.clone();
    ColorMath::sample_lut_3d_tetrahedral_slice(&lut, size, &mut pixels);
    for i in 1..count {
        let expected: [f32; 3] =
            ColorMath::sample_lut_3d_tetrahedral(&lut, size, [orig[i][0], orig[i][1], orig[i][2]]);
        for c in 0..3 {
            assert!(
                (pixels[i][c] - expected[c]).abs() < 1.0e-6,
                "LUT slice mismatch at {i}[{c}]: got={} exp={}",
                pixels[i][c],
                expected[c]
            );
        }
        assert_eq!(pixels[i][3].to_bits(), orig[i][3].to_bits());
    }
    assert!(pixels[0].iter().all(|v: &f32| v.is_finite()));
    assert_eq!(pixels[0][3].to_bits(), orig[0][3].to_bits());
    let mut unchanged: Vec<[f32; 4]> = orig[..8].to_vec();
    ColorMath::sample_lut_3d_tetrahedral_slice(&[], 0, &mut unchanged);
    for i in 1..8 {
        assert_eq!(unchanged[i], orig[i]);
    }
}

#[test]
fn color_wave2_perf_benchmark() {
    let de_n: usize = if cfg!(debug_assertions) {
        8_192
    } else {
        1_048_576
    };
    let a: Vec<[f32; 3]> = (0..de_n)
        .map(|i: usize| {
            [
                ((i * 17) % 1000) as f32 * 0.1,
                ((i * 43) % 2000) as f32 * 0.1 - 100.0,
                ((i * 89) % 2000) as f32 * 0.1 - 100.0,
            ]
        })
        .collect();
    let b: Vec<[f32; 3]> = (0..de_n)
        .map(|i: usize| {
            [
                ((i * 29 + 11) % 1000) as f32 * 0.1,
                ((i * 67 + 5) % 2000) as f32 * 0.1 - 100.0,
                ((i * 101 + 3) % 2000) as f32 * 0.1 - 100.0,
            ]
        })
        .collect();
    let mut de_scalar: Vec<f32> = vec![0.0; de_n];
    let mut de_fast: Vec<f32> = vec![0.0; de_n];
    ColorMath::delta_e_2000_slice(&a, &b, &mut de_fast);
    let t0: Instant = Instant::now();
    for i in 0..de_n {
        de_scalar[i] = ColorMath::delta_e_2000(a[i], b[i]);
    }
    let de_scalar_ms: f64 = t0.elapsed().as_secs_f64() * 1000.0;
    black_box(&de_scalar);
    let t1: Instant = Instant::now();
    ColorMath::delta_e_2000_slice(black_box(&a), black_box(&b), &mut de_fast);
    let de_fast_ms: f64 = t1.elapsed().as_secs_f64() * 1000.0;
    black_box(&de_fast);
    for i in (0..de_n).step_by(509) {
        assert!(
            (de_fast[i] - de_scalar[i]).abs() < 1.0e-4,
            "DE2000 mismatch at {i}: a={:?} b={:?} fast={} scalar={}",
            a[i],
            b[i],
            de_fast[i],
            de_scalar[i]
        );
    }
    let lut_size: usize = 33;
    let mut lut: Vec<[f32; 3]> = Vec::with_capacity(lut_size * lut_size * lut_size);
    for b_i in 0..lut_size {
        for g_i in 0..lut_size {
            for r_i in 0..lut_size {
                lut.push([
                    r_i as f32 / (lut_size - 1) as f32,
                    g_i as f32 / (lut_size - 1) as f32,
                    b_i as f32 / (lut_size - 1) as f32,
                ]);
            }
        }
    }
    let lut_n: usize = if cfg!(debug_assertions) {
        16_384
    } else {
        3840 * 2160
    };
    let mut lut_px: Vec<[f32; 4]> = (0..lut_n)
        .map(|i: usize| {
            [
                ((i * 19) % 1000) as f32 / 1000.0,
                ((i * 37) % 1000) as f32 / 1000.0,
                ((i * 71) % 1000) as f32 / 1000.0,
                1.0,
            ]
        })
        .collect();
    let t2: Instant = Instant::now();
    ColorMath::sample_lut_3d_tetrahedral_slice(black_box(&lut), lut_size, &mut lut_px);
    let lut_ms: f64 = t2.elapsed().as_secs_f64() * 1000.0;
    black_box(&lut_px);
    let mut pq_vals: Vec<f32> = (0..de_n)
        .map(|i: usize| (i as f32 / de_n as f32).powi(2))
        .collect();
    let mut pq_scalar: Vec<f32> = pq_vals.clone();
    let t3: Instant = Instant::now();
    for v in pq_scalar.iter_mut() {
        *v = TransferFunction::PqSt2084.from_linear(*v);
    }
    let pq_scalar_ms: f64 = t3.elapsed().as_secs_f64() * 1000.0;
    black_box(&pq_scalar);
    ColorMath::apply_transfer_slice(&mut pq_vals.clone(), TransferFunction::PqSt2084, false);
    let t4: Instant = Instant::now();
    ColorMath::apply_transfer_slice(&mut pq_vals, TransferFunction::PqSt2084, false);
    let pq_fast_ms: f64 = t4.elapsed().as_secs_f64() * 1000.0;
    black_box(&pq_vals);
    println!(
        "[bench:color-w2] DE2000({}): {:.2}ms -> {:.2}ms ({:.1}x) | LUT33({}): {:.2}ms | PQ({}): {:.2}ms -> {:.2}ms ({:.1}x)",
        de_n,
        de_scalar_ms,
        de_fast_ms,
        de_scalar_ms / de_fast_ms.max(1.0e-6),
        lut_n,
        lut_ms,
        de_n,
        pq_scalar_ms,
        pq_fast_ms,
        pq_scalar_ms / pq_fast_ms.max(1.0e-6),
    );
}

#[test]
fn cie_1931_xy_slice_blackbody_rgb_and_batch_oklch_match_oracles() {
    let count: usize = 20_000;
    let mut rgb: Vec<[f32; 3]> = Vec::with_capacity(count);
    rgb.push([0.0, 0.0, 0.0]);
    rgb.push([1.0, 0.0, 0.0]);
    rgb.push([0.0, 1.0, 0.0]);
    rgb.push([0.0, 0.0, 1.0]);
    rgb.push([1.0, 1.0, 1.0]);
    rgb.push([f32::NAN, 0.2, 0.5]);
    while rgb.len() < count {
        let i: usize = rgb.len();
        rgb.push([
            ((i * 37) % 1009) as f32 / 500.0 - 0.1,
            ((i * 73) % 1009) as f32 / 500.0 - 0.1,
            ((i * 109) % 1009) as f32 / 500.0 - 0.1,
        ]);
    }
    let mut xy_out: Vec<[f32; 2]> = vec![[0.0; 2]; count];
    ColorMath::cie_1931_xy_slice(&rgb, &mut xy_out);
    for i in 0..count {
        let expected: [f32; 2] = ColorMath::cie_1931_xy(rgb[i]);
        assert!((xy_out[i][0] - expected[0]).abs() < 1.0e-6);
        assert!((xy_out[i][1] - expected[1]).abs() < 1.0e-6);
    }
    let d65_bb: [f32; 3] = ColorMath::blackbody_rgb(6504.0);
    assert!((d65_bb[0] - 1.0).abs() < 0.02);
    assert!((d65_bb[1] - 1.0).abs() < 0.02);
    assert!((d65_bb[2] - 1.0).abs() < 0.02);
    let warm: [f32; 3] = ColorMath::blackbody_rgb(2000.0);
    assert!((warm[0] - 1.0).abs() < 1.0e-6 && warm[0] > warm[1] && warm[1] > warm[2]);
    let cool: [f32; 3] = ColorMath::blackbody_rgb(12_000.0);
    assert!((cool[2] - 1.0).abs() < 1.0e-6 && cool[2] > cool[1] && cool[1] > cool[0]);
    let mut prev_ratio: f32 = -1.0;
    for kelvin in [
        1700.0_f32, 2500.0, 3500.0, 5000.0, 6504.0, 9000.0, 15_000.0, 25_000.0,
    ] {
        let bb: [f32; 3] = ColorMath::blackbody_rgb(kelvin);
        assert!(
            bb.iter()
                .all(|v: &f32| v.is_finite() && (0.0..=1.0).contains(v))
        );
        let peak: f32 = bb[0].max(bb[1]).max(bb[2]);
        assert!((peak - 1.0).abs() < 1.0e-6);
        let ratio: f32 = bb[2] / bb[0].max(1.0e-6);
        assert!(ratio > prev_ratio);
        prev_ratio = ratio;
    }
    for edge_k in [
        0.0_f32,
        -500.0,
        1.0e9,
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
    ] {
        let bb: [f32; 3] = ColorMath::blackbody_rgb(edge_k);
        assert!(
            bb.iter()
                .all(|v: &f32| v.is_finite() && (0.0..=1.0).contains(v))
        );
        assert!((bb[0].max(bb[1]).max(bb[2]) - 1.0).abs() < 1.0e-6);
    }
    let valid_rgb: Vec<[f32; 3]> = (0..count)
        .map(|i: usize| {
            if i == 0 {
                [0.5, 0.5, 0.5]
            } else {
                [
                    ((i * 23) % 1000) as f32 / 400.0,
                    ((i * 59) % 1000) as f32 / 400.0,
                    ((i * 97) % 1000) as f32 / 400.0,
                ]
            }
        })
        .collect();
    let mut lch_batch: Vec<[f32; 3]> = vec![[0.0; 3]; count];
    ColorMath::linear_to_oklch_batch(&valid_rgb, &mut lch_batch);
    for i in 0..count {
        let expected: [f32; 3] = ColorMath::linear_to_oklch(valid_rgb[i]);
        assert!((lch_batch[i][0] - expected[0]).abs() < 1.0e-4);
        assert!((lch_batch[i][1] - expected[1]).abs() < 1.0e-4);
        if expected[1] > 1.0e-4 {
            let dh_raw: f32 = (lch_batch[i][2] - expected[2]).abs();
            let dh: f32 = dh_raw.min(360.0 - dh_raw);
            assert!(
                dh < 1.0e-2,
                "oklch hue mismatch at {i}: got={} exp={}",
                lch_batch[i][2],
                expected[2]
            );
        }
    }
    let mut back_batch: Vec<[f32; 3]> = vec![[0.0; 3]; count];
    ColorMath::oklch_to_linear_batch(&lch_batch, &mut back_batch);
    for i in 0..count {
        for c in 0..3 {
            assert!(
                (back_batch[i][c] - valid_rgb[i][c]).abs() < 1.0e-4,
                "oklch roundtrip mismatch at {i}[{c}]: got={} exp={}",
                back_batch[i][c],
                valid_rgb[i][c]
            );
        }
    }
}

#[test]
fn color_wave3_perf_benchmark() {
    let n: usize = if cfg!(debug_assertions) {
        16_384
    } else {
        1_048_576
    };
    let rgb: Vec<[f32; 3]> = (0..n)
        .map(|i: usize| {
            [
                ((i * 37) % 1000) as f32 / 1000.0,
                ((i * 73) % 1000) as f32 / 1000.0,
                ((i * 109) % 1000) as f32 / 1000.0,
            ]
        })
        .collect();
    let mut xy: Vec<[f32; 2]> = vec![[0.0; 2]; n];
    let mut lch: Vec<[f32; 3]> = vec![[0.0; 3]; n];
    let mut back: Vec<[f32; 3]> = vec![[0.0; 3]; n];
    ColorMath::cie_1931_xy_slice(&rgb, &mut xy);
    ColorMath::linear_to_oklch_batch(&rgb, &mut lch);
    ColorMath::oklch_to_linear_batch(&lch, &mut back);
    let t0: Instant = Instant::now();
    ColorMath::cie_1931_xy_slice(black_box(&rgb), &mut xy);
    let xy_ms: f64 = t0.elapsed().as_secs_f64() * 1000.0;
    let t1: Instant = Instant::now();
    ColorMath::linear_to_oklch_batch(black_box(&rgb), &mut lch);
    let fwd_ms: f64 = t1.elapsed().as_secs_f64() * 1000.0;
    let t2: Instant = Instant::now();
    ColorMath::oklch_to_linear_batch(black_box(&lch), &mut back);
    let inv_ms: f64 = t2.elapsed().as_secs_f64() * 1000.0;
    assert!(xy[0][0].is_finite() && (back[10][0] - rgb[10][0]).abs() < 1.0e-4);
    println!(
        "[bench:color-w3] n={} cie_xy: {:.2}ms | oklch_fwd: {:.2}ms | oklch_inv: {:.2}ms",
        n, xy_ms, fwd_ms, inv_ms,
    );
}

#[test]
fn apply_matrix_3x3_rgba_slice_and_tone_lut_1d_match_scalar_oracles() {
    let count: usize = 20_003;
    let matrix: [[f32; 3]; 3] = [
        [1.15, -0.10, 0.05],
        [-0.08, 1.05, 0.03],
        [0.02, -0.12, 1.18],
    ];
    let orig: Vec<[f32; 4]> = (0..count)
        .map(|i: usize| {
            [
                ((i * 37) % 1009) as f32 / 300.0 - 0.5,
                ((i * 73) % 1009) as f32 / 300.0 - 0.5,
                ((i * 109) % 1009) as f32 / 300.0 - 0.5,
                ((i * 19) % 256) as f32 / 255.0,
            ]
        })
        .collect();
    let mut got_mat: Vec<[f32; 4]> = orig.clone();
    ColorMath::apply_matrix_3x3_rgba_slice(&mut got_mat, matrix);
    for i in 0..count {
        let p: [f32; 4] = orig[i];
        let er: f32 = matrix[0][0] * p[0] + matrix[0][1] * p[1] + matrix[0][2] * p[2];
        let eg: f32 = matrix[1][0] * p[0] + matrix[1][1] * p[1] + matrix[1][2] * p[2];
        let eb: f32 = matrix[2][0] * p[0] + matrix[2][1] * p[1] + matrix[2][2] * p[2];
        assert!((got_mat[i][0] - er).abs() < 1.0e-5);
        assert!((got_mat[i][1] - eg).abs() < 1.0e-5);
        assert!((got_mat[i][2] - eb).abs() < 1.0e-5);
        assert_eq!(got_mat[i][3].to_bits(), p[3].to_bits());
    }
    let lut_r: Vec<f32> = (0..17)
        .map(|i: usize| (i as f32 / 16.0).powf(0.8))
        .collect();
    let lut_g: Vec<f32> = (0..65)
        .map(|i: usize| (i as f32 / 64.0).powf(1.1))
        .collect();
    let lut_b: Vec<f32> = (0..257)
        .map(|i: usize| (i as f32 / 256.0).powf(1.3))
        .collect();
    let dmin: f32 = -0.25;
    let dmax: f32 = 2.75;
    let mut got_lut: Vec<[f32; 4]> = orig.clone();
    got_lut[0] = [dmin - 1.0, dmax + 1.0, f32::NAN, 0.37];
    got_lut[1] = [f32::NEG_INFINITY, f32::INFINITY, dmin, 0.81];
    let lut_in: Vec<[f32; 4]> = got_lut.clone();
    ColorMath::apply_tone_lut_1d_rgba_slice(&mut got_lut, &lut_r, &lut_g, &lut_b, dmin, dmax);
    for i in 0..count {
        assert_eq!(got_lut[i][3].to_bits(), lut_in[i][3].to_bits());
        let luts: [&[f32]; 3] = [&lut_r, &lut_g, &lut_b];
        for c in 0..3 {
            let v: f32 = lut_in[i][c];
            let l: &[f32] = luts[c];
            let exp: f32 = if !v.is_finite() {
                if v.is_infinite() && v > 0.0 {
                    l[l.len() - 1]
                } else {
                    l[0]
                }
            } else if v <= dmin {
                l[0]
            } else if v >= dmax {
                l[l.len() - 1]
            } else {
                let pos: f64 = (f64::from(v) - f64::from(dmin))
                    / (f64::from(dmax) - f64::from(dmin))
                    * (l.len() - 1) as f64;
                let idx: usize = (pos as usize).min(l.len() - 2);
                let frac: f64 = pos - idx as f64;
                (f64::from(l[idx]) * (1.0 - frac) + f64::from(l[idx + 1]) * frac) as f32
            };
            assert!(
                (got_lut[i][c] - exp).abs() < 1.0e-5,
                "tone lut mismatch at {i}[{c}]: got={} exp={}",
                got_lut[i][c],
                exp
            );
        }
    }
    let mut noop: Vec<[f32; 4]> = vec![[0.2, 0.4, 0.6, 0.9]];
    ColorMath::apply_tone_lut_1d_rgba_slice(&mut noop, &lut_r, &lut_g, &lut_b, 1.0, 1.0);
    assert_eq!(noop[0], [0.2, 0.4, 0.6, 0.9]);
    let mut single_lut: Vec<[f32; 4]> = vec![[0.2, 0.4, 0.6, 0.9]];
    ColorMath::apply_tone_lut_1d_rgba_slice(&mut single_lut, &[0.75], &[], &[0.1, 0.9], 0.0, 1.0);
    assert_eq!(single_lut[0][0], 0.75);
    assert_eq!(single_lut[0][1], 0.4);
    assert!((single_lut[0][2] - 0.58).abs() < 1.0e-5);
    assert_eq!(single_lut[0][3], 0.9);
    let gamma_lut: Vec<f32> = (0..1024)
        .map(|i: usize| (i as f32 / 1023.0).powf(2.2))
        .collect();
    let flat_lut: Vec<f32> = vec![0.5; 1024];
    let mut tiny_dom: Vec<[f32; 4]> = vec![[0.5e-37, 0.25e-37, 0.75e-37, 1.0]; 5];
    ColorMath::apply_tone_lut_1d_rgba_slice(
        &mut tiny_dom,
        &gamma_lut,
        &flat_lut,
        &gamma_lut,
        0.0,
        1.0e-37,
    );
    let exp_r: f32 = 0.5_f32.powf(2.2);
    let exp_b: f32 = 0.75_f32.powf(2.2);
    for (idx, px) in tiny_dom.iter().enumerate() {
        assert!(
            px.iter().all(|c: &f32| c.is_finite()),
            "tiny domain non-finite at {idx}: {px:?}"
        );
        assert!(
            (px[0] - exp_r).abs() < 1.0e-4,
            "tiny dom R at {idx}: {}",
            px[0]
        );
        assert!(
            (px[1] - 0.5).abs() < 1.0e-6,
            "tiny dom G at {idx}: {}",
            px[1]
        );
        assert!(
            (px[2] - exp_b).abs() < 1.0e-4,
            "tiny dom B at {idx}: {}",
            px[2]
        );
        assert_eq!(px[3], 1.0);
    }
    let mut subnorm_dom: Vec<[f32; 4]> =
        vec![[f32::MIN_POSITIVE * 0.5, 0.0, f32::MIN_POSITIVE, 0.5]; 5];
    ColorMath::apply_tone_lut_1d_rgba_slice(
        &mut subnorm_dom,
        &gamma_lut,
        &flat_lut,
        &gamma_lut,
        0.0,
        f32::MIN_POSITIVE,
    );
    for px in subnorm_dom.iter() {
        assert!(px.iter().all(|c: &f32| c.is_finite()));
        assert!((px[0] - exp_r).abs() < 1.0e-4);
        assert!((px[1] - 0.5).abs() < 1.0e-6);
        assert!((px[2] - 1.0).abs() < 1.0e-6);
        assert_eq!(px[3], 0.5);
    }
}

#[test]
fn color_wave4_perf_benchmark() {
    let n: usize = if cfg!(debug_assertions) {
        16_384
    } else {
        3840 * 2160
    };
    let mut px_mat: Vec<[f32; 4]> = (0..n)
        .map(|i: usize| {
            [
                ((i * 37) % 1000) as f32 / 1000.0,
                ((i * 73) % 1000) as f32 / 1000.0,
                ((i * 109) % 1000) as f32 / 1000.0,
                1.0,
            ]
        })
        .collect();
    let mut px_lut: Vec<[f32; 4]> = px_mat.clone();
    let matrix: [[f32; 3]; 3] = [
        [1.1, -0.05, -0.05],
        [-0.04, 1.08, -0.04],
        [-0.02, -0.08, 1.1],
    ];
    let lut: Vec<f32> = (0..1024)
        .map(|i: usize| (i as f32 / 1023.0).powf(0.85))
        .collect();
    let t0: Instant = Instant::now();
    ColorMath::apply_matrix_3x3_rgba_slice(black_box(&mut px_mat), matrix);
    let mat_ms: f64 = t0.elapsed().as_secs_f64() * 1000.0;
    let t1: Instant = Instant::now();
    ColorMath::apply_tone_lut_1d_rgba_slice(black_box(&mut px_lut), &lut, &lut, &lut, 0.0, 1.0);
    let lut_ms: f64 = t1.elapsed().as_secs_f64() * 1000.0;
    assert!(px_mat[0][0].is_finite() && px_lut[0][0].is_finite());
    println!(
        "[bench:color-w4] n={} mat3x3_rgba: {:.2}ms | tone_lut1d_rgba: {:.2}ms",
        n, mat_ms, lut_ms,
    );
}
