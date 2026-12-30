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
