use super::*;

fn frame(value: f32) -> Rgba32FImage {
    Rgba32FImage::from_pixel(8, 8, image::Rgba([value, value, value, 1.0]))
}

#[test]
fn modes_combine_known_values() {
    let images: Vec<Rgba32FImage> = vec![frame(1.0), frame(2.0), frame(3.0), frame(100.0)];
    let frames: Vec<&Rgba32FImage> = images.iter().collect();
    let mut options: StackOptions = StackOptions::default();
    options.set_combine(Combine::Sigma);
    options.set_keep(1.0);
    let sigma: StackResult = Astro::stack(&frames, &options).unwrap();
    assert!(
        (sigma.get_image().get_pixel(4, 4).0[0] - 2.0).abs() < 1.0e-5,
        "sigma {}",
        sigma.get_image().get_pixel(4, 4).0[0]
    );
    assert_eq!(sigma.get_used(), 4);
    let mut options: StackOptions = StackOptions::default();
    options.set_combine(Combine::Maximum);
    options.set_keep(1.0);
    let maximum: StackResult = Astro::stack(&frames, &options).unwrap();
    assert!((maximum.get_image().get_pixel(4, 4).0[0] - 3.0).abs() < 1.0e-5);
    let mut options: StackOptions = StackOptions::default();
    options.set_combine(Combine::Median);
    let median: StackResult = Astro::stack(&frames, &options).unwrap();
    assert!((median.get_image().get_pixel(4, 4).0[0] - 2.0).abs() < 1.0e-5);
}

#[test]
fn median_rejects_hot_channels_without_discarding_other_channels() {
    let images: Vec<Rgba32FImage> = vec![
        Rgba32FImage::from_pixel(8, 8, Rgba([0.0, 0.0, 0.0, 1.0])),
        Rgba32FImage::from_pixel(8, 8, Rgba([10.0, 1.0, 0.0, 1.0])),
        Rgba32FImage::from_pixel(8, 8, Rgba([30.0, 100.0, 0.0, 1.0])),
        Rgba32FImage::from_pixel(8, 8, Rgba([20.0, 2.0, 0.0, 1.0])),
    ];
    let frames: Vec<&Rgba32FImage> = images.iter().collect();
    let mut options: StackOptions = StackOptions::default();
    options.set_combine(Combine::Median);
    options.set_keep(1.0);
    let result: StackResult = Astro::stack(&frames, &options).unwrap();
    assert_eq!(result.get_image().get_pixel(4, 4).0, [15.0, 1.0, 0.0, 1.0]);
}

#[test]
fn maximum_rejects_hot_channels_without_discarding_other_channels() {
    let images: Vec<Rgba32FImage> = vec![
        Rgba32FImage::from_pixel(8, 8, Rgba([0.0, 0.0, 0.0, 1.0])),
        Rgba32FImage::from_pixel(8, 8, Rgba([10.0, 1.0, 0.0, 1.0])),
        Rgba32FImage::from_pixel(8, 8, Rgba([30.0, 100.0, 0.0, 1.0])),
        Rgba32FImage::from_pixel(8, 8, Rgba([20.0, 2.0, 0.0, 1.0])),
    ];
    let frames: Vec<&Rgba32FImage> = images.iter().collect();
    let mut options: StackOptions = StackOptions::default();
    options.set_combine(Combine::Maximum);
    options.set_keep(1.0);
    let result: StackResult = Astro::stack(&frames, &options).unwrap();
    assert_eq!(result.get_image().get_pixel(4, 4).0, [30.0, 2.0, 0.0, 1.0]);
}

#[test]
fn sigma_clips_rgb_without_rejecting_alpha_variation() {
    let images: Vec<Rgba32FImage> = vec![
        Rgba32FImage::from_pixel(8, 8, Rgba([0.0, 0.0, 0.0, 0.1])),
        Rgba32FImage::from_pixel(8, 8, Rgba([10.0, 10.0, 10.0, 0.2])),
        Rgba32FImage::from_pixel(8, 8, Rgba([20.0, 20.0, 20.0, 0.3])),
        Rgba32FImage::from_pixel(8, 8, Rgba([30.0, 30.0, 30.0, 1.0])),
    ];
    let frames: Vec<&Rgba32FImage> = images.iter().collect();
    let mut options: StackOptions = StackOptions::default();
    options.set_combine(Combine::Sigma);
    options.set_keep(1.0);
    let result: StackResult = Astro::stack(&frames, &options).unwrap();
    let pixel: [f32; 4] = result.get_image().get_pixel(4, 4).0;
    assert!((pixel[0] - 23.75).abs() < 1.0e-5, "{pixel:?}");
    assert!((pixel[3] - 0.4).abs() < 1.0e-6, "{pixel:?}");
}

#[test]
fn zero_mad_rejects_outliers_in_every_robust_mode() {
    let images: Vec<Rgba32FImage> = vec![frame(1.0), frame(1.0), frame(1.0), frame(100.0)];
    let frames: Vec<&Rgba32FImage> = images.iter().collect();
    for mode in [Combine::Sigma, Combine::Median, Combine::Maximum] {
        let mut options: StackOptions = StackOptions::default();
        options.set_combine(mode);
        options.set_keep(1.0);
        let result: StackResult = Astro::stack(&frames, &options).unwrap();
        assert_eq!(result.get_image().get_pixel(4, 4).0, [1.0; 4], "{mode:?}");
    }
}

#[test]
fn extreme_finite_values_do_not_disable_rgb_clipping() {
    let cold: f32 = -2.0e38;
    let images: Vec<Rgba32FImage> = vec![
        Rgba32FImage::from_pixel(8, 8, Rgba([-f32::MAX, -f32::MAX, -f32::MAX, 1.0])),
        Rgba32FImage::from_pixel(8, 8, Rgba([cold, cold, cold, 1.0])),
        Rgba32FImage::from_pixel(8, 8, Rgba([f32::MAX, f32::MAX, f32::MAX, 1.0])),
    ];
    let frames: Vec<&Rgba32FImage> = images.iter().collect();
    let retained: f32 = ((f64::from(-f32::MAX) + f64::from(cold)) / 2.0) as f32;
    for mode in [Combine::Sigma, Combine::Median, Combine::Maximum] {
        let mut options: StackOptions = StackOptions::default();
        options.set_combine(mode);
        options.set_keep(1.0);
        let result: StackResult = Astro::stack(&frames, &options).unwrap();
        let expected: f32 = if mode == Combine::Maximum {
            cold
        } else {
            retained
        };
        let actual: f32 = result.get_image().get_pixel(4, 4).0[0];
        assert!(
            (actual - expected).abs() <= expected.abs() * 1.0e-6,
            "{mode:?}: {actual} != {expected}"
        );
    }
}

#[test]
fn mean_is_arithmetic_without_sigma_clipping() {
    let images: Vec<Rgba32FImage> = vec![frame(1.0), frame(2.0), frame(3.0), frame(100.0)];
    let frames: Vec<&Rgba32FImage> = images.iter().collect();
    let mut options: StackOptions = StackOptions::default();
    options.set_combine(Combine::Mean);
    options.set_keep(1.0);
    let result: StackResult = Astro::stack(&frames, &options).unwrap();
    assert!((result.get_image().get_pixel(4, 4).0[0] - 26.5).abs() < 1.0e-5);
}

#[test]
fn transparent_pixels_have_straight_zero_rgb() {
    let transparent: Rgba32FImage =
        Rgba32FImage::from_pixel(8, 8, image::Rgba([0.0, 0.0, 0.0, 0.0]));
    let frames: Vec<&Rgba32FImage> = vec![&transparent];
    let result: StackResult = Astro::stack(&frames, &StackOptions::default()).unwrap();
    let image: Rgba32FImage = result.into_image();
    assert_eq!(image.get_pixel(0, 0).0, [0.0; 4]);
}
#[test]
fn mean_respects_straight_alpha_and_does_not_darken_uncovered_edges() {
    let clear: Rgba32FImage = Rgba32FImage::from_pixel(16, 12, Rgba([99.0, 0.0, -1.0, 0.0]));
    let source: Rgba32FImage = Rgba32FImage::from_pixel(16, 12, Rgba([1.5, -0.125, 0.75, 0.5]));
    let combined: Rgba32FImage = Astro::stack(&[&clear, &source], &StackOptions::default())
        .unwrap()
        .into_image();
    assert_eq!(combined.get_pixel(0, 0).0, [1.5, -0.125, 0.75, 0.25]);
    assert_eq!(combined.get_pixel(15, 11).0, [1.5, -0.125, 0.75, 0.25]);
}

#[test]
fn mean_preserves_extreme_finite_values_without_accumulator_overflow() {
    let limit: Rgba32FImage = frame(f32::MAX);
    let result: StackResult = Astro::stack(&[&limit, &limit], &StackOptions::default()).unwrap();
    assert_eq!(result.get_image().get_pixel(0, 0), limit.get_pixel(0, 0));
}
#[test]
fn all_modes_ignore_hidden_rgb_and_keep_straight_alpha() {
    let clear: Rgba32FImage = Rgba32FImage::from_pixel(12, 8, Rgba([99.0, 0.0, -1.0, 0.0]));
    let source: Rgba32FImage = Rgba32FImage::from_pixel(12, 8, Rgba([1.5, -0.125, 0.75, 0.5]));
    for mode in [Combine::Sigma, Combine::Maximum, Combine::Median] {
        let mut options: StackOptions = StackOptions::default();
        options.set_combine(mode);
        let result: StackResult = Astro::stack(&[&clear, &source], &options).unwrap();
        assert_eq!(
            result.get_image().get_pixel(1, 2).0,
            [1.5, -0.125, 0.75, 0.25],
            "{mode:?}"
        );
        let empty: StackResult = Astro::stack(&[&clear, &clear], &options).unwrap();
        assert_eq!(empty.get_image().get_pixel(1, 2).0, [0.0; 4]);
    }
}
