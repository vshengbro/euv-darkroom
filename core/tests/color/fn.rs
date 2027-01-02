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
