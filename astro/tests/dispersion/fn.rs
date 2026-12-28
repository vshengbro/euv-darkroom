use super::*;

#[test]
fn rich_noisy_sky_still_recovers_the_bright_sources_beyond_the_candidate_budget() {
    let mut frame: Rgba32FImage = star_field(
        286,
        202,
        &[
            (41.1, 80.3),
            (158.2, 31.4),
            (228.0, 112.9),
            (183.1, 174.9),
            (249.3, 164.5),
        ],
        [3.0, 1.0],
        [-2.0, -2.0],
    );
    let mut seed: u64 = 325;
    for pixel in frame.pixels_mut() {
        for channel in &mut pixel.0[..3] {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            *channel += ((seed >> 32) as f32 / 4294967296.0) * 0.008;
        }
    }
    assert_offsets(&frame, [-3.0, -1.0, 2.0, 2.0], 0.1);
}

#[test]
fn extremely_dim_individual_colors_preserve_the_measured_translation() {
    let mut frame: Rgba32FImage = star_field(
        140,
        135,
        &[(31.5, 41.0), (96.2, 53.4), (52.7, 108.3), (79.1, 25.3)],
        [1.0, -2.0],
        [-2.0, 3.0],
    );
    for pixel in frame.pixels_mut() {
        pixel[0] *= 1.0e-20;
        pixel[2] *= 1.0e-16;
    }
    assert_offsets(&frame, [-1.0, 2.0, 2.0, -3.0], 0.05);
}

#[test]
fn low_alpha_background_noise_does_not_bias_measurement() {
    let mut image: Rgba32FImage = star_field(
        193,
        161,
        &[(67.0, 61.0), (101.0, 48.0), (83.0, 94.0), (119.0, 101.0)],
        [2.35, -1.4],
        [-3.2, 4.45],
    );
    for y in 0..161 {
        for x in 0..193 {
            let opaque: bool = (48..144).contains(&x) && (40..120).contains(&y);
            let pixel: &mut Rgba<f32> = image.get_pixel_mut(x, y);
            if opaque {
                pixel[3] = 1.0;
            } else {
                let value: f32 = planet_value(x as f32 * 0.08, y as f32 * 0.08);
                *pixel = Rgba([value * 1.4, value * 0.85, value * 2.1, 1.0e-6]);
            }
        }
    }
    assert_offsets(&image, [-2.35, 1.4, 3.2, -4.45], 0.2);
}

#[test]
fn distant_patches_on_a_wide_mosaic_do_not_overflow_squared_distances() {
    let mut frame: Rgba32FImage =
        Rgba32FImage::from_pixel(54000, 42, Rgba([0.01, 0.01, 0.01, 1.0]));
    for x in [42, 53000, 53300, 53800] {
        for y in 12..31 {
            for u in x - 10..x + 11 {
                let value: f32 =
                    (-(((u as i32 - x as i32).pow(2) + (y as i32 - 21).pow(2)) as f32) / 4.0).exp();
                *frame.get_pixel_mut(u, y) = Rgba([value, value, value, 1.0]);
            }
        }
    }
    assert_offsets(&frame, [0.0; 4], 0.0);
}

#[test]
fn isolated_hot_green_sample_does_not_erase_every_usable_star() {
    let mut frame: Rgba32FImage = star_field(
        160,
        156,
        &[
            (31.2, 41.0),
            (96.2, 53.4),
            (52.7, 108.3),
            (79.1, 25.3),
            (112.4, 92.7),
        ],
        [1.0, -2.0],
        [-2.0, 3.0],
    );
    frame.get_pixel_mut(133, 121)[1] = 1.0e6;
    assert_offsets(&frame, [-1.0, 2.0, 2.0, -3.0], 0.05);
}

fn star_field(
    width: usize,
    height: usize,
    centers: &[(f32, f32)],
    red: [f32; 2],
    blue: [f32; 2],
) -> Rgba32FImage {
    let backgrounds: [f32; 3] = [0.02, 0.03, 0.01];
    let shifts: [[f32; 2]; 3] = [red, [0.0, 0.0], blue];
    let mut image: Rgba32FImage = Rgba32FImage::new(width as u32, height as u32);
    for y in 0..height as i32 {
        for x in 0..width as i32 {
            let mut values: [f32; 3] = backgrounds;
            for (index, center) in centers.iter().enumerate() {
                let amplitude: f32 = 1.8 / (1.0 + (index % 3) as f32);
                for channel in 0..3 {
                    let dx: f32 = x as f32 - center.0 - shifts[channel][0];
                    let dy: f32 = y as f32 - center.1 - shifts[channel][1];
                    values[channel] += amplitude * (-(dx * dx + dy * dy) / 3.125).exp();
                }
            }
            image.put_pixel(
                x as u32,
                y as u32,
                Rgba([values[0], values[1], values[2], 1.0]),
            );
        }
    }
    image
}

fn assert_offsets(image: &Rgba32FImage, expected: [f32; 4], tolerance: f32) {
    let measured: [f32; 4] = Astro::measure_rgb(image).expect("measurable field");
    for index in 0..4 {
        assert!(
            (measured[index] - expected[index]).abs() <= tolerance,
            "axis {index}: measured {measured:?}, expected {expected:?}"
        );
    }
}

fn sparse_star_field(
    width: usize,
    height: usize,
    centers: &[(f32, f32)],
    red: [f32; 2],
    blue: [f32; 2],
) -> Rgba32FImage {
    let mut image: Rgba32FImage = Rgba32FImage::new(width as u32, height as u32);
    for pixel in image.pixels_mut() {
        *pixel = Rgba([0.02, 0.03, 0.01, 1.0]);
    }
    let shifts: [[f32; 2]; 3] = [red, [0.0, 0.0], blue];
    for (index, center) in centers.iter().enumerate() {
        let amplitude: f32 = 1.8 / (1.0 + (index % 3) as f32);
        for channel in 0..3 {
            let center_x: f32 = center.0 + shifts[channel][0];
            let center_y: f32 = center.1 + shifts[channel][1];
            let minimum_x: i32 = (center_x - 9.0).ceil().max(0.0) as i32;
            let maximum_x: i32 = (center_x + 9.0).floor().min(width as f32 - 1.0) as i32;
            let minimum_y: i32 = (center_y - 9.0).ceil().max(0.0) as i32;
            let maximum_y: i32 = (center_y + 9.0).floor().min(height as f32 - 1.0) as i32;
            for y in minimum_y..=maximum_y {
                for x in minimum_x..=maximum_x {
                    let dx: f32 = x as f32 - center_x;
                    let dy: f32 = y as f32 - center_y;
                    let value: f32 = amplitude * (-(dx * dx + dy * dy) / 3.125).exp();
                    let pixel: &mut Rgba<f32> = image.get_pixel_mut(x as u32, y as u32);
                    pixel[channel] += value;
                }
            }
        }
    }
    image
}

fn planet_value(x: f32, y: f32) -> f32 {
    0.55 + 0.18 * (0.17 * x + 0.11 * y).sin()
        + 0.12 * (0.07 * x - 0.23 * y).cos()
        + 0.08 * (0.43 * x + 0.31 * y).sin()
}

fn planet_field(width: usize, height: usize, red: [f32; 2], blue: [f32; 2]) -> Rgba32FImage {
    let gains: [f32; 3] = [1.4, 0.85, 2.1];
    let backgrounds: [f32; 3] = [0.03, 0.02, 0.01];
    let shifts: [[f32; 2]; 3] = [red, [0.0, 0.0], blue];
    let mut image: Rgba32FImage = Rgba32FImage::new(width as u32, height as u32);
    for y in 0..height {
        for x in 0..width {
            let mut values: [f32; 3] = backgrounds;
            for channel in 0..3 {
                values[channel] += gains[channel]
                    * planet_value(x as f32 - shifts[channel][0], y as f32 - shifts[channel][1]);
            }
            image.put_pixel(
                x as u32,
                y as u32,
                Rgba([values[0], values[1], values[2], 1.0]),
            );
        }
    }
    image
}

#[test]
fn aligned_textured_field_has_exact_zero_offsets() {
    let image: Rgba32FImage = star_field(
        129,
        97,
        &[(31.0, 28.0), (83.0, 35.0), (47.0, 69.0), (101.0, 73.0)],
        [0.0, 0.0],
        [0.0, 0.0],
    );
    assert_eq!(Astro::measure_rgb(&image).expect("aligned field"), [0.0; 4]);
}

#[test]
fn independent_integer_channel_shifts_are_corrective_translations() {
    let image: Rgba32FImage = star_field(
        161,
        129,
        &[
            (29.0, 31.0),
            (73.0, 24.0),
            (117.0, 43.0),
            (38.0, 91.0),
            (102.0, 101.0),
        ],
        [3.0, -2.0],
        [-4.0, 5.0],
    );
    assert_offsets(&image, [-3.0, 2.0, 4.0, -5.0], 0.2);
}

#[test]
fn independent_fractional_stars_are_measured_in_two_dimensions() {
    let image: Rgba32FImage = star_field(
        151,
        137,
        &[
            (27.0, 33.0),
            (69.0, 25.0),
            (113.0, 39.0),
            (35.0, 99.0),
            (96.0, 107.0),
        ],
        [2.35, -1.4],
        [-3.2, 4.45],
    );
    assert_offsets(&image, [-2.35, 1.4, 3.2, -4.45], 0.2);
}

#[test]
fn fractional_alpha_preserves_the_measured_translation() {
    let mut image: Rgba32FImage = star_field(
        193,
        161,
        &[(61.0, 55.0), (103.0, 47.0), (78.0, 101.0), (126.0, 108.0)],
        [2.35, -1.4],
        [-3.2, 4.45],
    );
    for pixel in image.pixels_mut() {
        pixel[3] = 0.5;
    }
    assert_offsets(&image, [-2.35, 1.4, 3.2, -4.45], 0.2);
}

#[test]
fn near_search_boundary_is_refined_before_rejection() {
    let centers: &[(f32, f32)] = &[(61.0, 55.0), (103.0, 47.0), (78.0, 101.0), (126.0, 108.0)];
    for shift in [7.25_f32, 7.5, 7.75] {
        let image: Rgba32FImage = star_field(193, 161, centers, [shift, 0.0], [0.0, 0.0]);
        assert_offsets(&image, [-shift, 0.0, 0.0, 0.0], 0.2);
    }
    for shift in [8.0_f32, 8.25] {
        let image: Rgba32FImage = star_field(193, 161, centers, [shift, 0.0], [0.0, 0.0]);
        assert!(
            Astro::measure_rgb(&image).is_err(),
            "accepted boundary shift {shift}"
        );
    }
}

#[test]
fn non_square_megapixel_sparse_field_uses_bounded_patch_scoring() {
    let image: Rgba32FImage = sparse_star_field(
        1201,
        941,
        &[
            (71.0, 83.0),
            (301.0, 47.0),
            (577.0, 129.0),
            (863.0, 61.0),
            (1093.0, 151.0),
            (133.0, 421.0),
            (419.0, 517.0),
            (731.0, 389.0),
            (1019.0, 547.0),
            (251.0, 799.0),
            (591.0, 871.0),
            (941.0, 783.0),
        ],
        [3.4, -2.25],
        [-5.6, 4.3],
    );
    assert!(image.width() as usize * image.height() as usize > 1_000_000);
    assert_offsets(&image, [-3.4, 2.25, 5.6, -4.3], 0.2);
}

#[test]
fn aligned_planet_like_texture_is_valid_zero() {
    let image: Rgba32FImage = planet_field(193, 161, [0.0, 0.0], [0.0, 0.0]);
    assert_eq!(
        Astro::measure_rgb(&image).expect("aligned texture"),
        [0.0; 4]
    );
}

#[test]
fn aligned_texture_snaps_tiny_noise_to_exact_zero() {
    let mut image: Rgba32FImage = planet_field(193, 161, [0.0, 0.0], [0.0, 0.0]);
    for (index, pixel) in image.pixels_mut().enumerate() {
        let noise: f32 = ((index * 17 + 3) % 13) as f32 - 6.0;
        for channel in 0..3 {
            pixel[channel] += noise * 0.0005;
        }
    }
    assert_eq!(
        Astro::measure_rgb(&image).expect("noisy aligned texture"),
        [0.0; 4]
    );
}

#[test]
fn fractional_planet_like_texture_is_measured_in_two_dimensions() {
    let image: Rgba32FImage = planet_field(193, 161, [1.6, -2.3], [-2.4, 3.1]);
    assert_offsets(&image, [-1.6, 2.3, 2.4, -3.1], 0.2);
}

#[test]
fn periodic_two_dimensional_texture_is_rejected_as_ambiguous() {
    let mut image: Rgba32FImage = Rgba32FImage::new(129, 113);
    for y in 0..113 {
        for x in 0..129 {
            let value: f32 =
                0.5 + 0.25 * (TAU * x as f32 / 5.0).sin() * (TAU * y as f32 / 5.0).cos();
            image.put_pixel(x, y, Rgba([value, value, value, 1.0]));
        }
    }
    assert!(Astro::measure_rgb(&image).is_err());
}

#[test]
fn flat_and_tiny_images_are_rejected() {
    let mut flat: Rgba32FImage = Rgba32FImage::new(64, 64);
    for pixel in flat.pixels_mut() {
        *pixel = Rgba([0.2, 0.4, 0.8, 1.0]);
    }
    assert!(Astro::measure_rgb(&flat).is_err());
    let mut tiny: Rgba32FImage = Rgba32FImage::new(8, 8);
    for y in 0..8 {
        for x in 0..8 {
            let value: f32 = (x * x + y * y) as f32;
            tiny.put_pixel(x, y, Rgba([value, value, value, 1.0]));
        }
    }
    assert!(Astro::measure_rgb(&tiny).is_err());
}

#[test]
fn one_dimensional_diagonal_texture_is_rejected() {
    let mut image: Rgba32FImage = Rgba32FImage::new(129, 113);
    for y in 0..113 {
        for x in 0..129 {
            let value: f32 = 0.5 + 0.2 * (0.37 * (x + y) as f32).sin();
            image.put_pixel(x, y, Rgba([value, value, value, 1.0]));
        }
    }
    assert!(Astro::measure_rgb(&image).is_err());
}

#[test]
fn unrelated_red_channel_is_rejected_without_guessing() {
    let image: Rgba32FImage = star_field(
        181,
        137,
        &[
            (29.0, 31.0),
            (73.0, 24.0),
            (117.0, 43.0),
            (38.0, 91.0),
            (102.0, 101.0),
        ],
        [30.0, 0.0],
        [0.0, 0.0],
    );
    assert!(Astro::measure_rgb(&image).is_err());
}

#[test]
fn out_of_range_boundary_extremum_is_rejected() {
    let image: Rgba32FImage = star_field(
        181,
        137,
        &[
            (29.0, 31.0),
            (73.0, 24.0),
            (117.0, 43.0),
            (38.0, 91.0),
            (102.0, 101.0),
        ],
        [9.5, 0.0],
        [0.0, 0.0],
    );
    assert!(Astro::measure_rgb(&image).is_err());
}

#[test]
fn hidden_nonfinite_pixels_do_not_affect_measurement() {
    let mut image: Rgba32FImage = sparse_star_field(
        151,
        137,
        &[(35.0, 35.0), (105.0, 45.0), (45.0, 100.0), (110.0, 105.0)],
        [2.2, -1.3],
        [-3.4, 2.6],
    );
    for y in 0..137 {
        for x in 0..151 {
            if !(24..=126).contains(&x) || !(18..=119).contains(&y) {
                image.put_pixel(
                    x,
                    y,
                    Rgba([f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 0.0]),
                );
            }
        }
    }
    assert_offsets(&image, [-2.2, 1.3, 3.4, -2.6], 0.2);
}

#[test]
fn independent_gain_and_background_preserve_signed_hdr_measurement() {
    let mut image: Rgba32FImage = sparse_star_field(
        151,
        137,
        &[
            (27.0, 33.0),
            (69.0, 25.0),
            (113.0, 39.0),
            (35.0, 99.0),
            (96.0, 107.0),
        ],
        [2.35, -1.4],
        [-3.2, 4.45],
    );
    let gains: [f32; 3] = [0.2, 3.5, 1.75];
    let backgrounds: [f32; 3] = [12.0, -4.0, 0.125];
    for pixel in image.pixels_mut() {
        for channel in 0..3 {
            pixel[channel] = pixel[channel] * gains[channel] + backgrounds[channel];
        }
    }
    assert!(image.pixels().any(|pixel: &Rgba<f32>| pixel[0] > 1.0));
    assert!(image.pixels().any(|pixel: &Rgba<f32>| pixel[1] < 0.0));
    assert_offsets(&image, [-2.35, 1.4, 3.2, -4.45], 0.2);
}
