use super::*;

#[test]
fn calibration_without_frames_is_identity() {
    let input: Rgba32FImage =
        Rgba32FImage::from_raw(1, 1, vec![0.25, 0.5, 8.0, 0.125]).expect("fixture");
    let output: Rgba32FImage = Develop::calibrate(&input, None, None, None).expect("valid");
    assert_eq!(output.as_raw(), input.as_raw());
}

#[test]
fn calibration_subtracts_bias_and_dark_without_clipping_hdr() {
    let light: Rgba32FImage = solid(1, 1, [1.0, 0.5, 2.0], 0.75);
    let dark: Rgba32FImage = solid(1, 1, [0.2, 0.2, 0.2], 1.0);
    let bias: Rgba32FImage = solid(1, 1, [0.1, 0.1, 0.1], 1.0);
    let output: Rgba32FImage =
        Develop::calibrate(&light, Some(&dark), None, Some(&bias)).expect("valid");
    close(output.get_pixel(0, 0)[0], 0.8, 1.0e-6);
    close(output.get_pixel(0, 0)[1], 0.3, 1.0e-6);
    close(output.get_pixel(0, 0)[2], 1.8, 1.0e-6);
    assert_eq!(output.get_pixel(0, 0)[3], 0.75);
}

#[test]
fn calibration_divides_bias_corrected_light_by_flat() {
    let light: Rgba32FImage = solid(1, 1, [1.0, 2.0, 4.0], 1.0);
    let dark: Rgba32FImage = solid(1, 1, [0.2, 0.2, 0.2], 1.0);
    let bias: Rgba32FImage = solid(1, 1, [0.1, 0.1, 0.1], 1.0);
    let flat: Rgba32FImage = solid(1, 1, [1.1, 2.1, 4.1], 1.0);
    let output: Rgba32FImage =
        Develop::calibrate(&light, Some(&dark), Some(&flat), Some(&bias)).expect("valid");
    close(output.get_pixel(0, 0)[0], 0.8, 1.0e-6);
    close(output.get_pixel(0, 0)[1], 0.9, 1.0e-6);
    close(output.get_pixel(0, 0)[2], 0.95, 1.0e-6);
}

#[test]
fn calibration_rejects_invalid_frames() {
    let light: Rgba32FImage = solid(2, 2, [1.0; 3], 1.0);
    let wrong_size: Rgba32FImage = solid(1, 1, [1.0; 3], 1.0);
    let zero_flat: Rgba32FImage = solid(2, 2, [0.0; 3], 1.0);
    let bias: Rgba32FImage = solid(2, 2, [0.1; 3], 1.0);
    assert!(Develop::calibrate(&light, Some(&wrong_size), None, None).is_err());
    assert!(Develop::calibrate(&light, None, Some(&zero_flat), Some(&bias)).is_err());
    assert!(Develop::calibrate(&Rgba32FImage::new(0, 0), None, None, None).is_err());
    let nonfinite: Rgba32FImage = solid(1, 1, [f32::NAN, 1.0, 1.0], 1.0);
    assert!(Develop::calibrate(&nonfinite, None, None, None).is_err());
}
