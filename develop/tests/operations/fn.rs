use super::*;

#[test]
fn star_reduction_suppresses_bright_highpass_without_touching_background() {
    let mut input: Rgba32FImage = Rgba32FImage::from_pixel(3, 3, Rgba([0.0, 0.0, 0.0, 1.0]));
    input.put_pixel(1, 1, Rgba([1.0, 1.0, 1.0, 1.0]));
    let output: Rgba32FImage = Develop::reduce_stars(&input, 1.0, 0.1);
    assert!(output.get_pixel(1, 1)[0] < 0.2);
    assert!(output.get_pixel(1, 1)[0] > 0.0);
    close(output.get_pixel(0, 0)[0], 0.0, 1.0e-6);
    assert_eq!(
        Develop::reduce_stars(&input, 0.0, 0.1).as_raw(),
        input.as_raw()
    );
}

#[test]
fn exposure_fusion_validates_inputs_and_preserves_alpha() {
    let first: Rgba32FImage = solid(1, 1, [0.25, 0.25, 0.25], 0.125);
    let second: Rgba32FImage = solid(1, 1, [4.0, 4.0, 4.0], 1.0);
    assert!(Develop::exposure_fusion(&[]).is_err());
    let wrong_size: Rgba32FImage = solid(2, 1, [1.0; 3], 1.0);
    assert!(Develop::exposure_fusion(&[&first, &wrong_size]).is_err());
    let single: Rgba32FImage = Develop::exposure_fusion(&[&first]).expect("valid");
    assert_eq!(single.as_raw(), first.as_raw());
    let fused: Rgba32FImage = Develop::exposure_fusion(&[&first, &second]).expect("valid");
    assert!(fused.get_pixel(0, 0)[0] > 0.25 && fused.get_pixel(0, 0)[0] < 4.0);
    assert_eq!(fused.get_pixel(0, 0)[3], 0.125);
    let identical: Rgba32FImage = Develop::exposure_fusion(&[&first, &first]).expect("valid");
    close(identical.get_pixel(0, 0)[0], 0.25, 1.0e-6);
}
