use super::*;

#[test]
fn hidden_rgb_does_not_contaminate_premultiplied_luminance_or_mad() {
    let mut image: Rgba32FImage = Rgba32FImage::new(3, 1);
    image.put_pixel(0, 0, Rgba([1.0, 1.0, 1.0, 0.5]));
    image.put_pixel(1, 0, Rgba([1000.0, -1000.0, f32::NAN, 0.0]));
    image.put_pixel(2, 0, Rgba([3.0, 3.0, 3.0, 0.5]));
    let mut gains: [f32; 6] = [0.0; 6];
    gains[0] = 1.0;
    let output: Rgba32FImage =
        Astro::luma_wavelets(&image, gains, [5.0, 0.0, 0.0, 0.0, 0.0, 0.0], 0.0).unwrap();
    assert!((f64::from(output.get_pixel(0, 0).0[0]) - 5.0 / 6.0).abs() < 1.0e-6);
    assert!((f64::from(output.get_pixel(2, 0).0[0]) - 19.0 / 6.0).abs() < 1.0e-6);
    assert_eq!(output.get_pixel(0, 0).0[3].to_bits(), 0.5f32.to_bits());
    assert_eq!(output.get_pixel(2, 0).0[3].to_bits(), 0.5f32.to_bits());
    assert_eq!(output.get_pixel(1, 0).0[0].to_bits(), 1000.0f32.to_bits());
    assert_eq!(
        output.get_pixel(1, 0).0[1].to_bits(),
        (-1000.0f32).to_bits()
    );
    assert!(output.get_pixel(1, 0).0[2].is_nan());
    assert_eq!(output.get_pixel(1, 0).0[3].to_bits(), 0.0f32.to_bits());
}

#[test]
fn invalid_visible_samples_are_excluded_and_bit_preserved() {
    let mut image: Rgba32FImage = Rgba32FImage::new(3, 1);
    image.put_pixel(0, 0, Rgba([1.0, 1.0, 1.0, 1.0]));
    image.put_pixel(1, 0, Rgba([f32::NAN, 2.0, 3.0, 1.0]));
    image.put_pixel(2, 0, Rgba([1.0, 1.0, 1.0, 1.0]));
    let mut gains: [f32; 6] = [0.0; 6];
    gains[0] = 1.0;
    let output: Rgba32FImage = Astro::luma_wavelets(&image, gains, [5.0; 6], 1.0).unwrap();
    assert_eq!(output.get_pixel(0, 0).0[0], 1.0);
    assert_eq!(output.get_pixel(2, 0).0[0], 1.0);
    assert!(output.get_pixel(1, 0).0[0].is_nan());
    assert_eq!(output.get_pixel(1, 0).0[1].to_bits(), 2.0f32.to_bits());
    assert_eq!(output.get_pixel(1, 0).0[2].to_bits(), 3.0f32.to_bits());
}

#[test]
fn empty_images_and_parameter_boundaries_are_safe() {
    let empty: Rgba32FImage = Rgba32FImage::new(0, 0);
    let output: Rgba32FImage = Astro::luma_wavelets(&empty, [5.0; 6], [5.0; 6], 1.0).unwrap();
    assert_eq!(output.dimensions(), (0, 0));
    let image: Rgba32FImage = Rgba32FImage::new(1, 1);
    assert!(Astro::luma_wavelets(&image, [-1.0; 6], [0.0; 6], 0.0).is_ok());
    assert!(Astro::luma_wavelets(&image, [f32::NAN; 6], [0.0; 6], 0.0).is_err());
    assert!(Astro::luma_wavelets(&image, [f32::INFINITY; 6], [0.0; 6], 0.0).is_err());
    assert!(Astro::luma_wavelets(&image, [-1.01; 6], [0.0; 6], 0.0).is_err());
    assert!(Astro::luma_wavelets(&image, [5.01; 6], [0.0; 6], 0.0).is_err());
    assert!(Astro::luma_wavelets(&image, [0.0; 6], [-0.01; 6], 0.0).is_err());
    assert!(Astro::luma_wavelets(&image, [0.0; 6], [5.01; 6], 0.0).is_err());
    assert!(Astro::luma_wavelets(&image, [0.0; 6], [f32::NAN; 6], 0.0).is_err());
    assert!(Astro::luma_wavelets(&image, [0.0; 6], [0.0; 6], -0.01).is_err());
    assert!(Astro::luma_wavelets(&image, [0.0; 6], [0.0; 6], 1.01).is_err());
    assert!(Astro::luma_wavelets(&image, [0.0; 6], [0.0; 6], f32::NAN).is_err());
}

#[test]
fn sixth_band_gain_adds_equal_luminance_delta_and_preserves_alpha() {
    let image: Rgba32FImage = Rgba32FImage::from_fn(19, 13, |x: u32, y: u32| {
        let value: f32 = ((x * 37 + y * 19) % 23) as f32 - 11.0;
        let alpha: f32 = if (x + y).is_multiple_of(5) { 0.0 } else { 0.5 };
        Rgba([value, value * 0.5 - 1.0, -value * 0.25, alpha])
    });
    let mut gains: [f32; 6] = [0.0; 6];
    gains[5] = 0.5;
    let output: Rgba32FImage = Astro::luma_wavelets(&image, gains, [0.0; 6], 0.0).unwrap();
    let mut changed: usize = 0;
    for (index, (source, filtered)) in image.pixels().zip(output.pixels()).enumerate() {
        assert_eq!(
            source.0[3].to_bits(),
            filtered.0[3].to_bits(),
            "alpha {index}"
        );
        if source.0[3] == 0.0 {
            assert_eq!(&source.0[..3], &filtered.0[..3], "hidden {index}");
        } else {
            let delta: f32 = filtered.0[0] - source.0[0];
            for channel in 1..3 {
                assert!(
                    (filtered.0[channel] - source.0[channel] - delta).abs() < 2.0e-5,
                    "pixel {index} channel {channel}"
                );
            }
            changed += usize::from(delta != 0.0);
        }
    }
    assert!(changed > 0);
}

#[test]
fn large_images_use_deterministic_bounded_sampling() {
    let image: Rgba32FImage = Rgba32FImage::from_fn(257, 257, |x: u32, y: u32| {
        let value: f32 = ((x * 31 + y * 17 + x * y) % 41) as f32 - 20.0;
        Rgba([value, value * 0.5, value * 0.25, 0.5])
    });
    let mut gains: [f32; 6] = [0.0; 6];
    let mut noise: [f32; 6] = [0.0; 6];
    gains[5] = 0.5;
    noise[5] = 1.0;
    let first: Rgba32FImage = Astro::luma_wavelets(&image, gains, noise, 0.0).unwrap();
    let second: Rgba32FImage = Astro::luma_wavelets(&image, gains, noise, 0.0).unwrap();
    assert_eq!(first.as_raw(), second.as_raw());
    assert!(
        first
            .pixels()
            .all(|pixel: &Rgba<f32>| pixel.0.iter().all(|value: &f32| value.is_finite()))
    );
}

#[test]
fn zero_mad_keeps_full_detail_correction() {
    let mut image: Rgba32FImage = Rgba32FImage::new(3, 1);
    for (x, value) in [0.0, 2.0, 0.0].into_iter().enumerate() {
        image.put_pixel(x as u32, 0, Rgba([value, value, value, 1.0]));
    }
    let mut gains: [f32; 6] = [0.0; 6];
    gains[0] = 0.5;
    let noisy: Rgba32FImage =
        Astro::luma_wavelets(&image, gains, [5.0, 0.0, 0.0, 0.0, 0.0, 0.0], 0.0).unwrap();
    let clean: Rgba32FImage = Astro::luma_wavelets(&image, gains, [0.0; 6], 0.0).unwrap();
    assert_eq!(noisy.as_raw(), clean.as_raw());
}

#[test]
fn constant_image_is_unchanged_under_active_filters() {
    let image: Rgba32FImage = Rgba32FImage::from_fn(7, 5, |_, _| {
        let value: f32 = -2.0;
        Rgba([value, value * 0.5, value * 2.0, 0.5])
    });
    let output: Rgba32FImage = Astro::luma_wavelets(&image, [5.0; 6], [5.0; 6], 1.0).unwrap();
    for (source, filtered) in image.pixels().zip(output.pixels()) {
        for channel in 0..3 {
            assert!((source.0[channel] - filtered.0[channel]).abs() < 1.0e-6);
        }
        assert_eq!(source.0[3], filtered.0[3]);
    }
}

#[test]
fn guard_limits_correction_to_original_visible_three_by_three_range() {
    let mut image: Rgba32FImage = Rgba32FImage::new(3, 1);
    for (x, value) in [0.0, 2.0, 0.0].into_iter().enumerate() {
        image.put_pixel(x as u32, 0, Rgba([value, value, value, 1.0]));
    }
    let mut gains: [f32; 6] = [0.0; 6];
    gains[0] = 5.0;
    let unguarded: Rgba32FImage = Astro::luma_wavelets(&image, gains, [0.0; 6], 0.0).unwrap();
    let half: Rgba32FImage = Astro::luma_wavelets(&image, gains, [0.0; 6], 0.5).unwrap();
    let guarded: Rgba32FImage = Astro::luma_wavelets(&image, gains, [0.0; 6], 1.0).unwrap();
    for (x, expected) in [-2.5, 8.25, -2.5].into_iter().enumerate() {
        assert!((f64::from(unguarded.get_pixel(x as u32, 0).0[0]) - expected).abs() < 1.0e-6);
    }
    for (x, expected) in [-1.25, 5.125, -1.25].into_iter().enumerate() {
        assert!((f64::from(half.get_pixel(x as u32, 0).0[0]) - expected).abs() < 1.0e-6);
    }
    for (x, expected) in [0.0, 2.0, 0.0].into_iter().enumerate() {
        assert!((f64::from(guarded.get_pixel(x as u32, 0).0[0]) - expected).abs() < 1.0e-6);
    }
}

#[test]
fn mad_uses_lower_median_for_even_visible_samples() {
    let mut image: Rgba32FImage = Rgba32FImage::new(4, 1);
    for (x, value) in [0.0, 1.0, 2.0, 4.0].into_iter().enumerate() {
        image.put_pixel(x as u32, 0, Rgba([value, value, value, 1.0]));
    }
    let output: Rgba32FImage =
        Astro::luma_wavelets(&image, [0.0; 6], [1.0, 0.0, 0.0, 0.0, 0.0, 0.0], 0.0).unwrap();
    for (x, expected) in [0.185325, 1.125, 2.185325, 3.814675]
        .into_iter()
        .enumerate()
    {
        let actual: f32 = output.get_pixel(x as u32, 0).0[0];
        assert!(
            (f64::from(actual) - expected).abs() < 2.0e-6,
            "pixel {x}: {actual} != {expected}"
        );
    }
}

#[test]
fn first_band_gain_has_analytic_separable_b3_response() {
    let mut image: Rgba32FImage = Rgba32FImage::new(3, 1);
    for (x, value) in [0.0, 2.0, 0.0].into_iter().enumerate() {
        image.put_pixel(x as u32, 0, Rgba([value, value, value, 1.0]));
    }
    let mut gains: [f32; 6] = [0.0; 6];
    gains[0] = 0.5;
    let output: Rgba32FImage = Astro::luma_wavelets(&image, gains, [0.0; 6], 0.0).unwrap();
    for (x, expected) in [-0.25, 2.625, -0.25].into_iter().enumerate() {
        let pixel: Rgba<f32> = *output.get_pixel(x as u32, 0);
        for channel in 0..3 {
            assert!(
                (f64::from(pixel.0[channel]) - expected).abs() < 1.0e-6,
                "pixel {x} channel {channel}: {:?}",
                pixel.0
            );
        }
        assert_eq!(pixel.0[3], 1.0);
    }
}

#[test]
fn neutral_luma_wavelets_bit_preserves_hidden_and_signed_values() {
    let mut image: Rgba32FImage = Rgba32FImage::new(2, 1);
    image.put_pixel(0, 0, Rgba([-0.0, f32::MAX, -2.0, 1.0]));
    image.put_pixel(1, 0, Rgba([f32::NAN, f32::INFINITY, -0.0, 0.0]));
    let output: Rgba32FImage = Astro::luma_wavelets(&image, [0.0; 6], [0.0; 6], 0.0).unwrap();
    assert!(
        output
            .as_raw()
            .iter()
            .zip(image.as_raw())
            .all(|(left, right): (&f32, &f32)| left.to_bits() == right.to_bits())
    );
    assert!(output.get_pixel(0, 0).0[0].is_sign_negative());
}
#[test]
fn guarded_filter_skips_fully_hidden_and_invalid_neighborhoods() {
    let mut image: Rgba32FImage = Rgba32FImage::from_pixel(7, 1, Rgba([17.0, -0.0, -2.0, 0.0]));
    image.put_pixel(0, 0, Rgba([2.0, 2.0, 2.0, 0.5]));
    image.put_pixel(1, 0, Rgba([4.0, 4.0, 4.0, 1.0]));
    image.put_pixel(6, 0, Rgba([f32::NAN, 2.0, 3.0, 1.0]));
    let result: Rgba32FImage = Astro::luma_wavelets(&image, [1.0; 6], [0.0; 6], 1.0).unwrap();
    for (before, after) in image.as_raw().iter().zip(result.as_raw()) {
        assert_eq!(before.to_bits(), after.to_bits());
    }
}
#[test]
fn denoising_large_periodic_fields_uses_visible_samples_across_all_phases() {
    let mut noise: [f32; 6] = [0.0; 6];
    noise[0] = 5.0;
    for height in [128, 129, 512] {
        let image: Rgba32FImage = Rgba32FImage::from_fn(512, height * 2, |x: u32, y: u32| {
            if y < height {
                return Rgba([999.0, -1.0, 0.0, 0.0]);
            }
            let value: f32 = (x % 4) as f32;
            Rgba([value, value, value, 0.5])
        });
        let output: Rgba32FImage = Astro::luma_wavelets(&image, [0.0; 6], noise, 0.0).unwrap();
        assert_eq!(output.get_pixel(128, 1), image.get_pixel(128, 1));
        for x in 128..132 {
            let expected: f32 = [1.25, 1.25, 1.75, 1.75][(x % 4) as usize];
            let pixel: &Rgba<f32> = output.get_pixel(x, height + 8);
            assert!(
                (pixel[0] - expected).abs() < 1.0e-5,
                "{height} @ {x}: {pixel:?}"
            );
            assert_eq!(pixel[3], 0.5);
        }
    }
}
#[test]
fn large_finite_hdr_overshoots_saturate_instead_of_becoming_infinite() {
    let image: Rgba32FImage = Rgba32FImage::from_fn(3, 1, |x: u32, _: u32| {
        let value: f32 = if x == 1 { f32::MAX } else { f32::MIN };
        Rgba([value, value, value, 1.0])
    });
    let output: Rgba32FImage = Astro::luma_wavelets(&image, [5.0; 6], [0.0; 6], 0.0).unwrap();
    assert_eq!(output, image);
}
#[test]
fn wavelet_processing_ignores_trailing_backing_storage() {
    let values: Vec<f32> = vec![1.0, 1.0, 1.0, 0.5, 3.0, 3.0, 3.0, 1.0, 9.0, 8.0, 7.0, 0.0];
    let image: Rgba32FImage = Rgba32FImage::from_raw(2, 1, values).unwrap();
    let cropped: Rgba32FImage = Rgba32FImage::from_raw(2, 1, image.as_raw()[..8].to_vec()).unwrap();
    let reference: Rgba32FImage = Astro::luma_wavelets(&cropped, [0.5; 6], [1.0; 6], 0.0).unwrap();
    let output: Rgba32FImage = Astro::luma_wavelets(&image, [0.5; 6], [1.0; 6], 0.0).unwrap();
    assert_eq!(&output.as_raw()[..8], reference.as_raw());
    assert_eq!(&output.as_raw()[8..], &image.as_raw()[8..]);
}

#[test]
fn luma_wavelets_preserve_source_color_space() {
    let mut image: Rgba32FImage = Rgba32FImage::from_fn(3, 1, |x: u32, _: u32| {
        let value: f32 = x as f32;
        Rgba([value, value, value, 1.0])
    });
    image.set_color_space(Cicp::SRGB_LINEAR).unwrap();
    let neutral: Rgba32FImage = Astro::luma_wavelets(&image, [0.0; 6], [0.0; 6], 0.0).unwrap();
    let filtered: Rgba32FImage = Astro::luma_wavelets(&image, [1.0; 6], [1.0; 6], 0.0).unwrap();
    assert_eq!(neutral.color_space(), Cicp::SRGB_LINEAR);
    assert_eq!(filtered.color_space(), Cicp::SRGB_LINEAR);
}
