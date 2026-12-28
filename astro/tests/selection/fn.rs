use super::*;

fn gray(width: u32, height: u32, value: f32) -> Rgba32FImage {
    Rgba32FImage::from_pixel(width, height, Rgba([value, value, value, 1.0]))
}

fn assert_empty(image: &Rgba32FImage, sigma: f32, radius: f32, feather: f32) {
    let (weights, count): (Vec<f32>, usize) =
        Astro::star_mask(image, sigma, radius, feather).unwrap();
    assert_eq!(count, 0);
    assert_eq!(
        weights.len(),
        image.width() as usize * image.height() as usize
    );
    assert!(weights.iter().all(|value: &f32| *value == 0.0));
}

fn add_gaussian(image: &mut Rgba32FImage, cx: f32, cy: f32, width: f32, amplitude: f32) {
    for y in 0..image.height() {
        for x in 0..image.width() {
            let dx: f32 = x as f32 + 0.5 - cx;
            let dy: f32 = y as f32 + 0.5 - cy;
            let value: f32 = amplitude * (-(dx * dx + dy * dy) / (2.0 * width * width)).exp();
            let pixel: [f32; 4] = image.get_pixel(x, y).0;
            image.put_pixel(
                x,
                y,
                Rgba([
                    pixel[0] + value,
                    pixel[1] + value,
                    pixel[2] + value,
                    pixel[3],
                ]),
            );
        }
    }
}

fn mask_center(weights: &[f32], width: u32) -> (f32, f32) {
    let mut sx: f64 = 0.0;
    let mut sy: f64 = 0.0;
    let mut sum: f64 = 0.0;
    for (index, weight) in weights.iter().enumerate() {
        let value: f64 = f64::from(*weight);
        sx += value * (index as u32 % width) as f64;
        sy += value * (index as u32 / width) as f64;
        sum += value;
    }
    (sx as f32 / sum as f32, sy as f32 / sum as f32)
}

fn add_noise(image: &mut Rgba32FImage, amplitude: f32) {
    for y in 0..image.height() {
        for x in 0..image.width() {
            let mut state: u32 = (y * image.width() + x + 1)
                .wrapping_mul(374_761_393)
                .wrapping_add(668_265_263);
            state = (state ^ (state >> 13)).wrapping_mul(1_278_432_179);
            state ^= state >> 16;
            let noise: f32 = (state as f32 / u32::MAX as f32 - 0.5) * amplitude;
            let pixel: [f32; 4] = image.get_pixel(x, y).0;
            image.put_pixel(
                x,
                y,
                Rgba([
                    pixel[0] + noise,
                    pixel[1] + noise,
                    pixel[2] + noise,
                    pixel[3],
                ]),
            );
        }
    }
}

#[test]
fn invalid_arguments_and_dimensions_are_rejected() {
    let image: Rgba32FImage = gray(16, 16, 0.0);
    for sigma in [1.99_f32, 12.01, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        assert!(
            Astro::star_mask(&image, sigma, 3.0, 1.0)
                .unwrap_err()
                .contains("sigma")
        );
    }
    for radius in [0.99_f32, 12.01, f32::NAN, f32::INFINITY] {
        assert!(
            Astro::star_mask(&image, 2.0, radius, 1.0)
                .unwrap_err()
                .contains("radius")
        );
    }
    for feather in [-0.01_f32, 12.01, f32::NAN, f32::INFINITY] {
        assert!(
            Astro::star_mask(&image, 2.0, 3.0, feather)
                .unwrap_err()
                .contains("feather")
        );
    }
    assert!(
        Astro::star_mask(&Rgba32FImage::new(0, 8), 2.0, 3.0, 1.0)
            .unwrap_err()
            .contains("dimensions")
    );
    assert!(
        Astro::star_mask(&Rgba32FImage::new(8, 0), 2.0, 3.0, 1.0)
            .unwrap_err()
            .contains("dimensions")
    );
}

#[test]
fn blank_and_constant_fields_return_zero_masks() {
    for value in [0.0_f32, 0.25, 65_535.0] {
        assert_empty(&gray(32, 24, value), 2.0, 3.0, 1.0);
    }
    let transparent: Rgba32FImage = Rgba32FImage::from_pixel(32, 24, Rgba([9.0; 4]));
    assert_empty(&transparent, 2.0, 3.0, 1.0);
}

#[test]
fn invalid_samples_alone_do_not_create_detections() {
    let mut image: Rgba32FImage = gray(24, 24, 0.1);
    image.put_pixel(12, 12, Rgba([f32::NAN, 1.0, 1.0, 1.0]));
    image.put_pixel(4, 4, Rgba([f32::INFINITY, 1.0, 1.0, 1.0]));
    image.put_pixel(8, 8, Rgba([1.0, 1.0, 1.0, f32::NAN]));
    assert_empty(&image, 2.0, 3.0, 1.0);
}

#[test]
fn argument_boundaries_and_small_valid_images_are_accepted() {
    let image: Rgba32FImage = gray(16, 16, 0.1);
    for (sigma, radius, feather) in [(2.0_f32, 1.0, 0.0), (12.0, 12.0, 12.0)] {
        let (weights, count): (Vec<f32>, usize) =
            Astro::star_mask(&image, sigma, radius, feather).unwrap();
        assert_eq!(count, 0);
        assert_eq!(weights, vec![0.0; 16 * 16]);
    }
    assert_empty(&gray(1, 1, 1.0), 2.0, 1.0, 0.0);
    assert_empty(&gray(2, 8, 1.0), 2.0, 1.0, 0.0);
}

#[test]
fn raw_rec709_luma_matches_an_equivalent_gray_source() {
    let mut gray_image: Rgba32FImage = gray(64, 64, 0.05);
    add_gaussian(&mut gray_image, 31.3, 30.7, 1.25, 0.8);
    let mut red_image: Rgba32FImage = Rgba32FImage::new(64, 64);
    for y in 0..64 {
        for x in 0..64 {
            let dx: f32 = x as f32 + 0.5 - 31.3;
            let dy: f32 = y as f32 + 0.5 - 30.7;
            let red: f32 =
                0.05 + (0.8 / 0.2126) * (-(dx * dx + dy * dy) / (2.0 * 1.25 * 1.25)).exp();
            red_image.put_pixel(x, y, Rgba([red, 0.05, 0.05, 1.0]));
        }
    }
    let (gray_weights, gray_count): (Vec<f32>, usize) =
        Astro::star_mask(&gray_image, 2.0, 3.0, 1.0).unwrap();
    let (red_weights, red_count): (Vec<f32>, usize) =
        Astro::star_mask(&red_image, 2.0, 3.0, 1.0).unwrap();
    assert_eq!(gray_count, 1);
    assert_eq!(red_count, 1);
    let maximum_difference: f32 = gray_weights
        .iter()
        .zip(red_weights.iter())
        .map(|(left, right): (&f32, &f32)| (left - right).abs())
        .fold(0.0_f32, f32::max);
    assert!(
        maximum_difference < 1.0_e-4,
        "difference {maximum_difference}"
    );
}

#[test]
fn gaussian_point_source_is_centered_and_fully_covered_inside_radius() {
    let mut image: Rgba32FImage = gray(64, 64, 0.05);
    add_gaussian(&mut image, 31.37, 30.62, 1.25, 0.8);
    let (weights, count): (Vec<f32>, usize) = Astro::star_mask(&image, 2.0, 3.0, 0.0).unwrap();
    assert_eq!(count, 1);
    assert_eq!(weights.len(), 64 * 64);
    let (cx, cy): (f32, f32) = mask_center(&weights, 64);
    assert!((cx + 0.5 - 31.37).abs() < 0.2, "center x {cx}");
    assert!((cy + 0.5 - 30.62).abs() < 0.2, "center y {cy}");
    for y in 28_u32..=32 {
        for x in 29_u32..=33 {
            assert_eq!(weights[(y * 64 + x) as usize], 1.0, "pixel {x},{y}");
        }
    }
    assert_eq!(weights[(20 * 64 + 20) as usize], 0.0);
}

#[test]
fn point_sources_on_sloped_high_count_sky_are_detected() {
    let mut image: Rgba32FImage = Rgba32FImage::from_fn(96, 80, |x: u32, y: u32| {
        let value: f32 = 50_000.0 + 150.0 * x as f32 + 90.0 * y as f32;
        Rgba([value, value, value, 1.0])
    });
    add_gaussian(&mut image, 25.3, 30.4, 1.25, 20_000.0);
    add_gaussian(&mut image, 68.6, 49.2, 1.25, 15_000.0);
    let (weights, count): (Vec<f32>, usize) = Astro::star_mask(&image, 2.0, 3.0, 0.0).unwrap();
    assert_eq!(count, 2);
    assert!(weights[(30 * 96 + 25) as usize] > 0.99);
    assert!(weights[(49 * 96 + 69) as usize] > 0.99);
}

#[test]
fn bounded_noise_estimation_rejects_noise_at_both_scales() {
    for (base, gradient, amplitude, noise) in [
        (0.1_f32, 0.003_f32, 0.4_f32, 0.006_f32),
        (50_000.0_f32, 1.5, 20_000.0, 300.0),
    ] {
        let mut image: Rgba32FImage = Rgba32FImage::from_fn(96, 80, |x: u32, y: u32| {
            let value: f32 = base + gradient * (x as f32 + y as f32);
            Rgba([value, value, value, 1.0])
        });
        add_gaussian(&mut image, 27.3, 31.4, 1.25, amplitude);
        add_gaussian(&mut image, 66.6, 48.2, 1.25, amplitude * 0.8);
        add_noise(&mut image, noise);
        let (weights, count): (Vec<f32>, usize) = Astro::star_mask(&image, 2.0, 3.0, 0.0).unwrap();
        assert_eq!(count, 2, "scale base {base}");
        assert!(weights[(31 * 96 + 27) as usize] > 0.99);
        assert!(weights[(48 * 96 + 67) as usize] > 0.99);
    }
}

#[test]
fn noise_without_point_sources_returns_zero_mask() {
    let mut image: Rgba32FImage = gray(96, 80, 0.2);
    add_noise(&mut image, 0.02);
    assert_empty(&image, 2.0, 3.0, 1.0);
}

#[test]
fn single_and_adjacent_impulses_are_rejected() {
    for pixels in [
        vec![(32_i32, 32_i32)],
        vec![(32, 32), (33, 32)],
        vec![(32, 32), (32, 33)],
        vec![(32, 32), (33, 33)],
    ] {
        let mut image: Rgba32FImage = gray(64, 64, 0.1);
        for (x, y) in pixels {
            image.put_pixel(x as u32, y as u32, Rgba([10.0, 10.0, 10.0, 1.0]));
        }
        assert_empty(&image, 2.0, 3.0, 1.0);
    }
}

#[test]
fn straight_ridged_feature_is_rejected() {
    let mut image: Rgba32FImage = gray(64, 64, 0.1);
    for y in 0..64 {
        for x in 22_u32..=42 {
            let dy: f32 = y as f32 + 0.5 - 32.0;
            let value: f32 = 0.1 + 2.0 * (-(dy * dy) / 2.0).exp();
            image.put_pixel(x, y, Rgba([value, value, value, 1.0]));
        }
    }
    assert_empty(&image, 2.0, 3.0, 1.0);
}

#[test]
fn broad_blob_is_rejected() {
    let mut image: Rgba32FImage = gray(64, 64, 0.1);
    add_gaussian(&mut image, 32.0, 32.0, 5.0, 0.8);
    assert_empty(&image, 2.0, 3.0, 1.0);
}

#[test]
fn linear_slope_has_no_point_source() {
    let image: Rgba32FImage = Rgba32FImage::from_fn(64, 64, |x: u32, y: u32| {
        let value: f32 = 0.05 + 0.01 * x as f32 + 0.003 * y as f32;
        Rgba([value, value, value, 1.0])
    });
    assert_empty(&image, 2.0, 3.0, 1.0);
}

#[test]
fn saturated_two_by_two_peak_with_wings_is_one_centered_source() {
    let mut image: Rgba32FImage = gray(64, 64, 0.02);
    add_gaussian(&mut image, 31.0, 31.0, 1.25, 2.0);
    for pixel in image.pixels_mut() {
        for channel in &mut pixel.0[..3] {
            *channel = channel.min(1.0);
        }
    }
    let (weights, count): (Vec<f32>, usize) = Astro::star_mask(&image, 2.0, 3.0, 0.0).unwrap();
    assert_eq!(count, 1);
    let (cx, cy): (f32, f32) = mask_center(&weights, 64);
    assert!((cx + 0.5 - 31.0).abs() < 0.25, "center x {cx}");
    assert!((cy + 0.5 - 31.0).abs() < 0.25, "center y {cy}");
}

#[test]
fn partial_alpha_does_not_scale_stellar_weights() {
    let mut opaque: Rgba32FImage = gray(64, 64, 0.05);
    add_gaussian(&mut opaque, 31.3, 30.7, 1.25, 0.8);
    let mut partial: Rgba32FImage = opaque.clone();
    for pixel in partial.pixels_mut() {
        pixel[3] = 0.25;
    }
    let (opaque_weights, opaque_count): (Vec<f32>, usize) =
        Astro::star_mask(&opaque, 2.0, 3.0, 1.0).unwrap();
    let (partial_weights, partial_count): (Vec<f32>, usize) =
        Astro::star_mask(&partial, 2.0, 3.0, 1.0).unwrap();
    assert_eq!(opaque_count, 1);
    assert_eq!(partial_count, 1);
    assert_eq!(opaque_weights, partial_weights);
}

#[test]
fn transparent_borders_and_invalid_output_samples_stay_zero() {
    let mut image: Rgba32FImage = gray(64, 64, 0.05);
    add_gaussian(&mut image, 32.0, 32.0, 1.25, 0.8);
    for y in 0..64 {
        for x in 0..64 {
            if x < 4 || y < 4 || x >= 60 || y >= 60 {
                image.put_pixel(x, y, Rgba([99.0, 99.0, 99.0, 0.0]));
            }
        }
    }
    image.put_pixel(37, 32, Rgba([f32::NAN, 1.0, 1.0, 1.0]));
    let (weights, count): (Vec<f32>, usize) = Astro::star_mask(&image, 2.0, 4.0, 4.0).unwrap();
    assert_eq!(count, 1);
    assert_eq!(weights[(32 * 64 + 37) as usize], 0.0);
    for y in 0..4 {
        for x in 0..64 {
            assert_eq!(weights[(y * 64 + x) as usize], 0.0);
        }
    }
}

#[test]
fn incomplete_inner_or_outer_neighborhoods_are_skipped() {
    for (dx, dy, alpha) in [(1_i32, 0_i32, 1.0_f32), (3, 0, 1.0), (3, 0, 0.0)] {
        let mut image: Rgba32FImage = gray(64, 64, 0.05);
        add_gaussian(&mut image, 32.0, 32.0, 1.25, 0.8);
        image.put_pixel(
            (32 + dx) as u32,
            (32 + dy) as u32,
            Rgba([f32::NAN, 1.0, 1.0, alpha]),
        );
        assert_empty(&image, 2.0, 3.0, 1.0);
    }
}

#[test]
fn feather_uses_smoothstep_fractional_coverage() {
    let mut image: Rgba32FImage = gray(64, 64, 0.05);
    add_gaussian(&mut image, 32.0, 32.0, 1.25, 0.8);
    let (weights, count): (Vec<f32>, usize) = Astro::star_mask(&image, 2.0, 2.0, 2.0).unwrap();
    assert_eq!(count, 1);
    let at: fn(&[f32], u32, u32) -> f32 =
        |values: &[f32], x: u32, y: u32| values[(y * 64 + x) as usize];
    assert_eq!(at(&weights, 33, 32), 1.0);
    let edge_distance: f32 = 2.5_f32.hypot(0.5);
    let edge_t: f32 = (edge_distance - 2.0) / 2.0;
    let edge: f32 = 1.0 - edge_t * edge_t * (3.0 - 2.0 * edge_t);
    let outer_distance: f32 = 3.5_f32.hypot(0.5);
    let outer_t: f32 = (outer_distance - 2.0) / 2.0;
    let outer: f32 = 1.0 - outer_t * outer_t * (3.0 - 2.0 * outer_t);
    assert!(
        (at(&weights, 34, 32) - edge).abs() < 1.0_e-5,
        "edge {}",
        at(&weights, 34, 32)
    );
    assert!(
        (at(&weights, 35, 32) - outer).abs() < 1.0_e-5,
        "outer {}",
        at(&weights, 35, 32)
    );
    assert_eq!(at(&weights, 36, 32), 0.0);
}

#[test]
fn overlapping_sources_combine_by_maximum() {
    let mut image: Rgba32FImage = gray(64, 32, 0.05);
    add_gaussian(&mut image, 27.0, 16.0, 1.25, 0.8);
    add_gaussian(&mut image, 37.0, 16.0, 1.25, 0.8);
    let (weights, count): (Vec<f32>, usize) = Astro::star_mask(&image, 2.0, 4.0, 4.0).unwrap();
    assert_eq!(count, 2);
    let midpoint_distance: f32 = 4.5_f32.hypot(0.5);
    let midpoint_t: f32 = (midpoint_distance - 4.0) / 4.0;
    let expected: f32 = 1.0 - midpoint_t * midpoint_t * (3.0 - 2.0 * midpoint_t);
    let midpoint: f32 = weights[(16 * 64 + 32) as usize];
    assert!(
        (midpoint - expected).abs() < 1.0_e-5,
        "midpoint {midpoint}, expected {expected}"
    );
    assert!(weights.iter().all(|value: &f32| *value <= 1.0));
}

#[test]
fn increasing_sigma_monotonically_tightens_selection() {
    let mut image: Rgba32FImage = gray(96, 48, 0.2);
    add_gaussian(&mut image, 20.0, 24.0, 1.25, 0.04);
    add_gaussian(&mut image, 48.0, 24.0, 1.25, 0.08);
    add_gaussian(&mut image, 76.0, 24.0, 1.25, 0.16);
    add_noise(&mut image, 0.01);
    let mut previous_count: usize = usize::MAX;
    let mut previous_sum: f32 = f32::INFINITY;
    let mut previous_selected: Vec<bool> = vec![true; 96 * 48];
    let mut counts: Vec<usize> = Vec::new();
    for sigma in [2.0_f32, 4.0, 8.0, 12.0] {
        let (weights, count): (Vec<f32>, usize) =
            Astro::star_mask(&image, sigma, 3.0, 0.0).unwrap();
        let sum: f32 = weights.iter().sum();
        let selected: Vec<bool> = weights.iter().map(|value: &f32| *value > 0.0).collect();
        assert!(
            count <= previous_count,
            "sigma {sigma}: {count} > {previous_count}"
        );
        assert!(
            sum <= previous_sum + 1.0_e-5,
            "sigma {sigma}: {sum} > {previous_sum}"
        );
        assert!(
            selected
                .iter()
                .zip(previous_selected.iter())
                .all(|(current, previous): (&bool, &bool)| !current || *previous),
            "sigma {sigma} widened selection"
        );
        previous_count = count;
        previous_sum = sum;
        previous_selected = selected;
        counts.push(count);
    }
    assert!(counts[0] > counts[counts.len() - 1], "counts {counts:?}");
    assert!(previous_count < 3);
}

#[test]
fn dense_fields_above_sixty_four_sources_are_not_truncated_at_any_scale() {
    for (width, height, spacing) in [(160_u32, 120_u32, 12_u32), (320, 240, 24)] {
        let mut image: Rgba32FImage = gray(width, height, 0.05);
        for row in 0_u32..8 {
            for column in 0_u32..10 {
                add_gaussian(
                    &mut image,
                    10.0 + (column * spacing) as f32,
                    10.0 + (row * spacing) as f32,
                    1.25,
                    0.8,
                );
            }
        }
        let (weights, count): (Vec<f32>, usize) = Astro::star_mask(&image, 2.0, 3.0, 1.0).unwrap();
        assert_eq!(count, 80, "scale {width}x{height}");
        assert_eq!(weights.len(), width as usize * height as usize);
        for row in 0_u32..8 {
            for column in 0_u32..10 {
                let x: u32 = 10 + column * spacing;
                let y: u32 = 10 + row * spacing;
                assert!(
                    weights[(y * width + x) as usize] > 0.99,
                    "missing source at {x},{y}"
                );
            }
        }
    }
}

#[test]
fn repeated_noisy_field_selection_is_bit_deterministic() {
    let mut image: Rgba32FImage = gray(128, 96, 0.2);
    add_gaussian(&mut image, 31.3, 29.7, 1.25, 0.4);
    add_gaussian(&mut image, 91.6, 62.2, 1.25, 0.3);
    add_noise(&mut image, 0.006);
    let first: (Vec<f32>, usize) = Astro::star_mask(&image, 3.0, 3.0, 2.0).unwrap();
    let second: (Vec<f32>, usize) = Astro::star_mask(&image, 3.0, 3.0, 2.0).unwrap();
    assert_eq!(first.0, second.0);
    assert_eq!(first.1, second.1);
}
#[test]
fn compact_stars_are_retained_at_integer_and_subpixel_centers() {
    for offset in [0.0_f32, 0.25, 0.5, 0.75] {
        for width in [0.85_f32, 1.0, 1.3, 1.75] {
            let mut image: Rgba32FImage = gray(64, 64, 32.0);
            add_gaussian(&mut image, 32.0 + offset, 32.0 + offset, width, 128.0);
            let (plane, count): (Vec<f32>, usize) =
                Astro::star_mask(&image, 5.0, 2.0, 1.0).unwrap();
            assert_eq!(count, 1, "center offset {offset}, width {width}");
            assert_eq!(plane[32 * 64 + 32], 1.0);
        }
    }
}

#[test]
fn broad_diffuse_peak_is_rejected_regardless_of_subpixel_phase() {
    for offset in [0.0_f32, 0.25, 0.5, 0.75] {
        for width in [4.0_f32, 5.0, 9.0, 18.0] {
            let mut image: Rgba32FImage = gray(96, 96, 900.0);
            add_gaussian(&mut image, 48.0 + offset, 48.0 + offset, width, 16000.0);
            assert_empty(&image, 2.0, 3.0, 1.0);
        }
    }
}

#[test]
fn star_geometry_survives_linear_flux_rescaling() {
    for scale in [1.0e-12_f32, 1.0e-9, 1.0, 1.0e20, 1.0e37] {
        let mut image: Rgba32FImage = gray(64, 64, scale);
        add_gaussian(&mut image, 31.5, 32.5, 1.25, scale * 2.0);
        let (plane, count): (Vec<f32>, usize) = Astro::star_mask(&image, 5.0, 3.0, 2.0).unwrap();
        assert_eq!(count, 1, "scale {scale}");
        assert_eq!(plane[32 * 64 + 31], 1.0);
        assert!((plane[32 * 64 + 35] - 0.5).abs() < 0.001);
        assert!(plane.iter().all(|v: &f32| (0.0..=1.0).contains(v)));
    }
}

#[test]
fn structure_across_multiple_pixels_is_measured_against_sky_not_adjacent_peak_wings() {
    let mut image: Rgba32FImage = gray(96, 96, 480.0);
    add_noise(&mut image, 5.0);
    add_gaussian(&mut image, 48.0, 48.0, 1.75, 64.0);
    let (plane, count): (Vec<f32>, usize) = Astro::star_mask(&image, 5.0, 3.0, 1.0).unwrap();
    assert_eq!(count, 1);
    assert_eq!(plane[48 * 96 + 48], 1.0);
}
#[test]
fn periodic_quiet_columns_do_not_hide_background_noise() {
    let mut image: Rgba32FImage = gray(512, 384, 0.2);
    add_noise(&mut image, 0.025);
    for (x, _, pixel) in image.enumerate_pixels_mut() {
        if x % 48 < 2 {
            *pixel = Rgba([0.2, 0.2, 0.2, 1.0]);
        }
    }
    assert_empty(&image, 5.0, 3.0, 2.0);
}
#[test]
fn flat_sampling_stripes_do_not_create_detections_in_a_noisy_field() {
    let mut image: Rgba32FImage = gray(512, 384, 0.2);
    for (x, y, pixel) in image.enumerate_pixels_mut() {
        if (y * 512 + x) % 48 < 2 {
            continue;
        }
        let mut z: u32 = (y * 512 + x + 1).wrapping_mul(374_761_393);
        let mut d: f32 = 0.0;
        for _ in 0..8 {
            z ^= z << 13;
            z ^= z >> 17;
            z ^= z << 5;
            d += z as f32 / u32::MAX as f32 - 0.5;
        }
        let v: f32 = 0.2 + d * 0.01;
        *pixel = Rgba([v, v, v, 1.0]);
    }
    assert_empty(&image, 5.0, 3.0, 2.0);
}
