use super::*;

#[test]
fn integer_shifts_move_red_and_blue_independently_on_a_non_square_image() {
    let image: Rgba32FImage = Rgba32FImage::from_fn(5, 3, |x: u32, y: u32| {
        let alpha: f32 = if (x, y) == (2, 1) {
            0.0
        } else {
            0.25 + 0.125 * (x + y) as f32
        };
        Rgba([
            10.0 + (x + 10 * y) as f32,
            100.0 + (2 * x + y) as f32,
            -5.0 - (x + 3 * y) as f32,
            alpha,
        ])
    });
    let output: Rgba32FImage = Astro::shift_rgb(&image, [1.0, -1.0, -2.0, 1.0]).unwrap();
    assert_eq!(output.dimensions(), (5, 3));
    for y in 0..3 {
        for x in 0..5 {
            let destination: &Rgba<f32> = output.get_pixel(x, y);
            let original: &Rgba<f32> = image.get_pixel(x, y);
            assert_eq!(destination.0[1].to_bits(), original.0[1].to_bits());
            assert_eq!(destination.0[3].to_bits(), original.0[3].to_bits());
            if original.0[3] == 0.0 {
                assert_eq!(destination.0, original.0);
                continue;
            }
            for (channel, dx, dy) in [(0, 1, -1), (2, -2, 1)] {
                let sx: i32 = x as i32 - dx;
                let sy: i32 = y as i32 - dy;
                let expected: f32 = if (0..5).contains(&sx) && (0..3).contains(&sy) {
                    let source: &Rgba<f32> = image.get_pixel(sx as u32, sy as u32);
                    if source.0[3] > 0.0 {
                        source.0[channel]
                    } else {
                        original.0[channel]
                    }
                } else {
                    original.0[channel]
                };
                assert_eq!(
                    destination.0[channel].to_bits(),
                    expected.to_bits(),
                    "pixel ({x}, {y}) channel {channel}"
                );
            }
        }
    }
}

#[test]
fn subpixel_shifts_use_independent_bilinear_samples_with_asymmetric_signs() {
    let image: Rgba32FImage = Rgba32FImage::from_fn(4, 3, |x: u32, y: u32| {
        Rgba([
            -3.0 + (x + 4 * y) as f32,
            50.0 + (3 * x + y) as f32,
            8.0 - (2 * x + 3 * y) as f32,
            1.0,
        ])
    });
    let offsets: [f32; 4] = [0.5, -0.25, -0.75, 0.5];
    let output: Rgba32FImage = Astro::shift_rgb(&image, offsets).unwrap();
    for y in 0..3 {
        for x in 0..4 {
            let original: &Rgba<f32> = image.get_pixel(x, y);
            let actual: &Rgba<f32> = output.get_pixel(x, y);
            assert_eq!(actual.0[1].to_bits(), original.0[1].to_bits());
            assert_eq!(actual.0[3].to_bits(), original.0[3].to_bits());
            for (channel, dx, dy) in [(0, offsets[0], offsets[1]), (2, offsets[2], offsets[3])] {
                let sx: f64 = x as f64 - f64::from(dx);
                let sy: f64 = y as f64 - f64::from(dy);
                let expected: f32 = if !(0.0..=3.0).contains(&sx) || !(0.0..=2.0).contains(&sy) {
                    original.0[channel]
                } else {
                    let x0: i32 = sx.floor() as i32;
                    let y0: i32 = sy.floor() as i32;
                    let fx: f64 = sx - x0 as f64;
                    let fy: f64 = sy - y0 as f64;
                    let mut weighted: f64 = 0.0;
                    let mut weight_sum: f64 = 0.0;
                    for (ox, oy, weight) in [
                        (0, 0, (1.0 - fx) * (1.0 - fy)),
                        (1, 0, fx * (1.0 - fy)),
                        (0, 1, (1.0 - fx) * fy),
                        (1, 1, fx * fy),
                    ] {
                        let nx: i32 = x0 + ox;
                        let ny: i32 = y0 + oy;
                        if (0..4).contains(&nx) && (0..3).contains(&ny) {
                            weighted += f64::from(image.get_pixel(nx as u32, ny as u32).0[channel])
                                * weight;
                            weight_sum += weight;
                        }
                    }
                    (weighted / weight_sum) as f32
                };
                assert!(
                    (f64::from(actual.0[channel]) - f64::from(expected)).abs() < 1.0e-6,
                    "pixel ({x}, {y}) channel {channel}: {} != {expected}",
                    actual.0[channel]
                );
            }
        }
    }
}

#[test]
fn bilinear_sampling_ignores_transparent_rgb_and_normalizes_by_alpha() {
    let mut image: Rgba32FImage = Rgba32FImage::new(3, 1);
    image.put_pixel(0, 0, Rgba([10.0, 1.0, -4.0, 0.25]));
    image.put_pixel(1, 0, Rgba([1000.0, 2.0, 800.0, 0.0]));
    image.put_pixel(2, 0, Rgba([7.0, 3.0, 9.0, 0.5]));
    let output: Rgba32FImage = Astro::shift_rgb(&image, [1.5, 0.0, 1.5, 0.0]).unwrap();
    assert_eq!(output.get_pixel(2, 0).0[0].to_bits(), 10.0f32.to_bits());
    assert_eq!(output.get_pixel(2, 0).0[2].to_bits(), (-4.0f32).to_bits());
    assert_eq!(output.get_pixel(1, 0).0, image.get_pixel(1, 0).0);
    let normalized: Rgba32FImage = Astro::shift_rgb(&image, [0.0, 0.0, 0.0, 0.0]).unwrap();
    assert_eq!(normalized.as_raw(), image.as_raw());
    let mut weighted: Rgba32FImage = Rgba32FImage::new(2, 1);
    weighted.put_pixel(0, 0, Rgba([10.0, 1.0, -4.0, 0.25]));
    weighted.put_pixel(1, 0, Rgba([30.0, 3.0, 12.0, 0.75]));
    let normalized: Rgba32FImage = Astro::shift_rgb(&weighted, [0.5, 0.0, 0.5, 0.0]).unwrap();
    assert!((normalized.get_pixel(1, 0).0[0] - 25.0).abs() < 1.0e-6);
    assert!((normalized.get_pixel(1, 0).0[2] - 8.0).abs() < 1.0e-6);
}

#[test]
fn zero_alpha_sample_keeps_the_original_destination_channel_exactly() {
    let mut image: Rgba32FImage = Rgba32FImage::new(3, 1);
    image.put_pixel(0, 0, Rgba([f32::MAX, 1.0, f32::MIN, 0.0]));
    image.put_pixel(1, 0, Rgba([-0.0, 2.0, -7.0, 0.0]));
    image.put_pixel(2, 0, Rgba([-0.0, 3.0, f32::MAX, 0.5]));
    let output: Rgba32FImage = Astro::shift_rgb(&image, [1.5, 0.0, 1.5, 0.0]).unwrap();
    assert_eq!(output.get_pixel(2, 0).0[0].to_bits(), (-0.0f32).to_bits());
    assert_eq!(output.get_pixel(2, 0).0[2].to_bits(), f32::MAX.to_bits());
}

#[test]
fn zero_offsets_are_a_bit_exact_identity_for_signed_hdr_and_hidden_pixels() {
    let mut image: Rgba32FImage = Rgba32FImage::new(2, 2);
    image.put_pixel(0, 0, Rgba([-0.0, f32::MAX, f32::MIN, 1.0]));
    image.put_pixel(1, 0, Rgba([f32::MIN, -0.0, f32::MAX, 0.25]));
    image.put_pixel(0, 1, Rgba([f32::MAX, f32::MIN, -0.0, -0.0]));
    image.put_pixel(1, 1, Rgba([-7.0, 9.0, 11.0, 0.75]));
    for offsets in [[0.0; 4], [-0.0; 4]] {
        let output: Rgba32FImage = Astro::shift_rgb(&image, offsets).unwrap();
        assert_eq!(output.as_raw().len(), image.as_raw().len());
        for (before, after) in image.as_raw().iter().zip(output.as_raw()) {
            assert_eq!(before.to_bits(), after.to_bits());
        }
    }
}

#[test]
fn hdr_and_signed_edge_samples_are_not_clamped() {
    let mut image: Rgba32FImage = Rgba32FImage::new(2, 1);
    image.put_pixel(0, 0, Rgba([f32::MAX, 1.0, f32::MIN, 1.0]));
    image.put_pixel(1, 0, Rgba([f32::MAX, 2.0, f32::MIN, 1.0]));
    let output: Rgba32FImage = Astro::shift_rgb(&image, [0.5, 0.0, 0.5, 0.0]).unwrap();
    assert_eq!(output.get_pixel(1, 0).0[0].to_bits(), f32::MAX.to_bits());
    assert_eq!(output.get_pixel(1, 0).0[2].to_bits(), f32::MIN.to_bits());
    let mut signed: Rgba32FImage = Rgba32FImage::new(2, 1);
    signed.put_pixel(0, 0, Rgba([-4.0, 1.0, 8.0, 1.0]));
    signed.put_pixel(1, 0, Rgba([16.0, 2.0, -2.0, 1.0]));
    let output: Rgba32FImage = Astro::shift_rgb(&signed, [0.5, 0.0, 0.5, 0.0]).unwrap();
    assert!((output.get_pixel(1, 0).0[0] - 6.0).abs() < 1.0e-6);
    assert!((output.get_pixel(1, 0).0[2] - 3.0).abs() < 1.0e-6);
}

#[test]
fn sample_coordinates_outside_inclusive_bounds_keep_original_channel_bits() {
    let image: Rgba32FImage = Rgba32FImage::from_pixel(1, 1, Rgba([-0.0, 3.0, f32::MAX, 0.5]));
    for offsets in [[16.0, 0.0, -16.0, 0.0], [0.25, 0.0, -0.25, 0.0]] {
        let output: Rgba32FImage = Astro::shift_rgb(&image, offsets).unwrap();
        assert_eq!(output.get_pixel(0, 0).0[0].to_bits(), (-0.0f32).to_bits());
        assert_eq!(output.get_pixel(0, 0).0[2].to_bits(), f32::MAX.to_bits());
    }
}

#[test]
fn shifting_ignores_trailing_backing_storage() {
    let values: Vec<f32> = vec![
        1.0,
        2.0,
        3.0,
        1.0,
        4.0,
        5.0,
        6.0,
        1.0,
        -0.0,
        f32::MAX,
        f32::MIN,
        0.0,
    ];
    let image: Rgba32FImage = Rgba32FImage::from_raw(2, 1, values).unwrap();
    let output: Rgba32FImage = Astro::shift_rgb(&image, [1.0, 0.0, 0.0, 0.0]).unwrap();
    assert_eq!(output.get_pixel(1, 0).0[0].to_bits(), 1.0f32.to_bits());
    for (before, after) in image.as_raw()[8..].iter().zip(&output.as_raw()[8..]) {
        assert_eq!(before.to_bits(), after.to_bits());
    }
}

#[test]
fn zero_channel_offset_preserves_signed_hdr_channel_bits() {
    let mut image: Rgba32FImage = Rgba32FImage::new(3, 1);
    image.put_pixel(0, 0, Rgba([-0.0, f32::MAX, f32::MIN, 0.5]));
    image.put_pixel(1, 0, Rgba([f32::MIN, -0.0, f32::MAX, -0.0]));
    image.put_pixel(2, 0, Rgba([7.0, 8.0, 9.0, 1.0]));
    let output: Rgba32FImage = Astro::shift_rgb(&image, [0.0, 0.0, 1.5, 0.0]).unwrap();
    for (before, after) in image.pixels().zip(output.pixels()) {
        for channel in [0, 1, 3] {
            assert_eq!(before.0[channel].to_bits(), after.0[channel].to_bits());
        }
        if before.0[3] == 0.0 {
            assert_eq!(before.0, after.0);
        }
    }
    assert_eq!(output.get_pixel(2, 0).0[2].to_bits(), f32::MIN.to_bits());
}

#[test]
fn empty_images_are_rejected() {
    for (width, height) in [(0, 0), (0, 3), (4, 0)] {
        let image: Rgba32FImage = Rgba32FImage::new(width, height);
        assert!(Astro::shift_rgb(&image, [0.0; 4]).is_err());
    }
}

#[test]
fn nonfinite_samples_and_invalid_alpha_are_rejected_even_for_identity() {
    for channel in 0..4 {
        for value in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            let mut pixels: [f32; 4] = [1.0, 2.0, 3.0, 1.0];
            pixels[channel] = value;
            let image: Rgba32FImage = Rgba32FImage::from_pixel(1, 1, Rgba(pixels));
            assert!(Astro::shift_rgb(&image, [0.0; 4]).is_err());
        }
    }
    for alpha in [-0.01, 1.01, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let image: Rgba32FImage = Rgba32FImage::from_pixel(1, 1, Rgba([1.0, 2.0, 3.0, alpha]));
        assert!(Astro::shift_rgb(&image, [0.0; 4]).is_err());
    }
    let hidden: Rgba32FImage = Rgba32FImage::from_pixel(1, 1, Rgba([f32::NAN, 2.0, 3.0, 0.0]));
    assert!(Astro::shift_rgb(&hidden, [0.0; 4]).is_err());
}

#[test]
fn offsets_must_be_finite_and_within_the_inclusive_sixteen_pixel_limit() {
    let image: Rgba32FImage = Rgba32FImage::from_pixel(1, 1, Rgba([1.0, 2.0, 3.0, 1.0]));
    for index in 0..4 {
        for value in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -16.01, 16.01] {
            let mut offsets: [f32; 4] = [0.0; 4];
            offsets[index] = value;
            assert!(Astro::shift_rgb(&image, offsets).is_err());
        }
        for value in [-16.0, 16.0] {
            let mut offsets: [f32; 4] = [0.0; 4];
            offsets[index] = value;
            assert!(Astro::shift_rgb(&image, offsets).is_ok());
        }
    }
}
