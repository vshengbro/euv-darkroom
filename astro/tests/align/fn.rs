use super::*;

fn disc(cx: f32, cy: f32) -> Rgba32FImage {
    let mut image: Rgba32FImage = Rgba32FImage::new(96, 96);
    for y in 0..96 {
        for x in 0..96 {
            let radius: f32 =
                ((x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2)).sqrt();
            let value: f32 = if radius < 24.0 { 0.8 } else { 0.02 };
            image.put_pixel(x, y, image::Rgba([value, value * 0.7, value * 0.4, 1.0]));
        }
    }
    image
}

fn shift_nearest(source: &Rgba32FImage, dx: f32, dy: f32) -> Rgba32FImage {
    let mut output: Rgba32FImage = Rgba32FImage::new(source.width(), source.height());
    for y in 0..source.height() {
        for x in 0..source.width() {
            let sx: i64 = x as i64 - dx as i64;
            let sy: i64 = y as i64 - dy as i64;
            if sx >= 0 && sy >= 0 && sx < source.width() as i64 && sy < source.height() as i64 {
                output.put_pixel(x, y, *source.get_pixel(sx as u32, sy as u32));
            }
        }
    }
    output
}

#[test]
fn planetary_subpixel_shift_is_measured() {
    let reference: Rgba32FImage = disc(48.0, 48.0);
    let shifted: Rgba32FImage = disc(51.25, 46.5);
    let frames: Vec<&Rgba32FImage> = vec![&reference, &shifted];
    let mut options: StackOptions = StackOptions::default();
    options.set_registration(Registration::Planet);
    options.set_local(false);
    let result: StackResult = Astro::stack(&frames, &options).unwrap();
    assert!(
        result.get_offsets()[1].get_dx().abs() - 3.25 < 0.12,
        "dx {}",
        result.get_offsets()[1].get_dx()
    );
    assert!(
        result.get_offsets()[1].get_dy().abs() - 1.5 < 0.12,
        "dy {}",
        result.get_offsets()[1].get_dy()
    );
    assert_eq!(result.get_image().dimensions(), (96, 96));
}

#[test]
fn local_planet_refinement_produces_finite_stack() {
    let reference: Rgba32FImage = disc(48.0, 48.0);
    let shifted: Rgba32FImage = disc(50.5, 47.0);
    let frames: Vec<&Rgba32FImage> = vec![&reference, &shifted];
    let mut options: StackOptions = StackOptions::default();
    options.set_registration(Registration::Planet);
    let result: StackResult = Astro::stack(&frames, &options).unwrap();
    assert_eq!(result.get_used(), 2);
    assert!(
        result
            .get_image()
            .pixels()
            .all(|pixel: &Rgba<f32>| pixel.0.iter().all(|value: &f32| value.is_finite()))
    );
}

#[test]
fn surface_registration_recovers_texture_shift() {
    let mut reference: Rgba32FImage = Rgba32FImage::new(128, 128);
    for y in 0..128 {
        for x in 0..128 {
            let value: f32 = 0.3
                + 0.1 * (x as f32 * 0.31).sin() * (y as f32 * 0.23).cos()
                + 0.05 * (x as f32 * 0.77 + y as f32 * 0.19).sin();
            reference.put_pixel(x, y, image::Rgba([value, value, value, 1.0]));
        }
    }
    let shifted: Rgba32FImage = shift_nearest(&reference, -3.0, 2.0);
    let frames: Vec<&Rgba32FImage> = vec![&reference, &shifted];
    let mut options: StackOptions = StackOptions::default();
    options.set_registration(Registration::Surface);
    options.set_local(false);
    let result: StackResult = Astro::stack(&frames, &options).unwrap();
    assert!(
        result.get_offsets()[1].get_dx().abs() - 3.0 < 0.5,
        "global dx {}",
        result.get_offsets()[1].get_dx()
    );
    assert!(
        result.get_offsets()[1].get_dy().abs() - 2.0 < 0.5,
        "global dy {}",
        result.get_offsets()[1].get_dy()
    );
    let aligned: Vec<Rgba32FImage> = Astro::align(&frames, Registration::Surface).unwrap();
    let error: f32 = aligned[1]
        .pixels()
        .zip(reference.pixels())
        .enumerate()
        .filter(|(index, _pair): &(usize, (&Rgba<f32>, &Rgba<f32>))| {
            let x: u32 = (*index as u32) % 128;
            let y: u32 = (*index as u32) / 128;
            (6..122).contains(&x) && (6..122).contains(&y)
        })
        .map(|(_index, (a, b)): (usize, (&Rgba<f32>, &Rgba<f32>))| (a.0[0] - b.0[0]).abs())
        .sum::<f32>()
        / (116.0 * 116.0);
    assert!(
        error < 0.025,
        "mean absolute surface alignment error {error}"
    );
}

fn star_image(rotation: f32, dx: f32, dy: f32) -> Rgba32FImage {
    let points: [(f32, f32, f32); 9] = [
        (28.0, 31.0, 1.0),
        (72.0, 24.0, 0.8),
        (116.0, 38.0, 0.9),
        (39.0, 78.0, 0.7),
        (83.0, 69.0, 1.0),
        (132.0, 91.0, 0.8),
        (24.0, 126.0, 0.9),
        (69.0, 119.0, 0.6),
        (112.0, 132.0, 0.7),
    ];
    let mut output: Rgba32FImage = Rgba32FImage::new(160, 160);
    let (sin, cos): (f32, f32) = rotation.sin_cos();
    for (px, py, brightness) in points {
        let rx: f32 = px - 80.0;
        let ry: f32 = py - 80.0;
        let cx: f32 = 80.0 + cos * rx - sin * ry + dx;
        let cy: f32 = 80.0 + sin * rx + cos * ry + dy;
        for y in (cy as i32 - 4)..=(cy as i32 + 4) {
            for x in (cx as i32 - 4)..=(cx as i32 + 4) {
                if x >= 0 && y >= 0 && x < 160 && y < 160 {
                    let distance: f32 =
                        (x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2);
                    let value: f32 = (-distance / 2.0).exp() * brightness;
                    let pixel: Rgba<f32> = *output.get_pixel(x as u32, y as u32);
                    output.put_pixel(
                        x as u32,
                        y as u32,
                        image::Rgba([
                            pixel.0[0] + value,
                            pixel.0[1] + value,
                            pixel.0[2] + value,
                            1.0,
                        ]),
                    );
                }
            }
        }
    }
    output
}

#[test]
fn star_registration_recovers_rotation_and_translation() {
    let reference: Rgba32FImage = star_image(0.0, 0.0, 0.0);
    let shifted: Rgba32FImage = star_image(0.045, 2.0, -1.5);
    let frames: Vec<&Rgba32FImage> = vec![&reference, &shifted];
    let mut options: StackOptions = StackOptions::default();
    options.set_registration(Registration::Stars);
    options.set_local(false);
    let result: StackResult = Astro::stack(&frames, &options).unwrap();
    assert!(
        (result.get_offsets()[1].get_rotation() - 0.045).abs() < 0.01,
        "rotation {}",
        result.get_offsets()[1].get_rotation()
    );
    assert!(
        (result.get_offsets()[1].get_dx() - 2.0).abs() < 1.0,
        "dx {}",
        result.get_offsets()[1].get_dx()
    );
    assert!(
        (result.get_offsets()[1].get_dy() + 1.5).abs() < 1.0,
        "dy {}",
        result.get_offsets()[1].get_dy()
    );
}
fn asymmetric_star_image(rotation: f32, dx: f32, dy: f32) -> Rgba32FImage {
    let points: [(f32, f32, f32); 14] = [
        (19.3, 17.7, 0.4),
        (58.2, 11.9, 1.0),
        (103.6, 16.4, 0.6),
        (145.1, 28.3, 0.9),
        (33.8, 53.1, 0.8),
        (87.4, 41.6, 0.5),
        (126.9, 57.8, 1.0),
        (157.2, 79.4, 0.7),
        (12.6, 97.3, 0.9),
        (64.7, 88.2, 0.3),
        (109.1, 101.7, 0.8),
        (147.6, 119.2, 0.6),
        (27.4, 142.8, 1.0),
        (91.2, 151.6, 0.7),
    ];
    let mut output: Rgba32FImage = Rgba32FImage::new(192, 192);
    let (sin, cos): (f32, f32) = rotation.sin_cos();
    for (px, py, brightness) in points {
        let rx: f32 = px - 96.0;
        let ry: f32 = py - 96.0;
        let cx: f32 = 96.0 + cos * rx - sin * ry + dx;
        let cy: f32 = 96.0 + sin * rx + cos * ry + dy;
        for y in (cy as i32 - 4)..=(cy as i32 + 4) {
            for x in (cx as i32 - 4)..=(cx as i32 + 4) {
                if x >= 0 && y >= 0 && x < 192 && y < 192 {
                    let distance: f32 =
                        (x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2);
                    let value: f32 = (-distance / 2.0).exp() * brightness;
                    let pixel: Rgba<f32> = *output.get_pixel(x as u32, y as u32);
                    output.put_pixel(
                        x as u32,
                        y as u32,
                        image::Rgba([
                            pixel.0[0] + value,
                            pixel.0[1] + value,
                            pixel.0[2] + value,
                            1.0,
                        ]),
                    );
                }
            }
        }
    }
    output
}

#[test]
fn star_refinement_recovers_asymmetric_subpixel_rigid_transform() {
    let reference: Rgba32FImage = asymmetric_star_image(0.0, 0.0, 0.0);
    let moved: Rgba32FImage = asymmetric_star_image(-0.065, 3.25, -1.7);
    let mut options: StackOptions = StackOptions::default();
    options.set_registration(Registration::Stars);
    options.set_local(false);
    let result: StackResult = Astro::stack(&[&reference, &moved], &options).unwrap();
    let offset: darkroom_astro::Offset = result.get_offsets()[1];
    println!("estimated {offset:?}");
    assert!(
        (offset.get_rotation() + 0.065).abs() < 0.005,
        "rotation {offset:?}"
    );
    assert!((offset.get_dx() - 3.25).abs() < 0.04, "dx {offset:?}");
    assert!((offset.get_dy() + 1.7).abs() < 0.04, "dy {offset:?}");
}

#[test]
fn registered_reference_and_integer_shift_do_not_spread_point_sources() {
    let mut reference: Rgba32FImage = Rgba32FImage::from_pixel(96, 96, Rgba([0.0, 0.0, 0.0, 1.0]));
    for y in 32..65 {
        for x in 32..65 {
            reference.put_pixel(x, y, Rgba([0.35, 0.4, 0.6, 1.0]));
        }
    }
    reference.put_pixel(48, 48, Rgba([4.0, 1.3, 0.7, 1.0]));
    let moved: Rgba32FImage = shift_nearest(&reference, 3.0, -2.0);
    let frames: [&Rgba32FImage; 2] = [&reference, &moved];
    let aligned: Vec<Rgba32FImage> = Astro::align(&frames, Registration::Planet).unwrap();
    assert!(aligned[0] == reference, "the reference must stay bit-exact");
    assert!((aligned[1].get_pixel(48, 48)[0] - 4.0).abs() < 0.002);
    let mut settings: StackOptions = StackOptions::default();
    settings.set_registration(Registration::Planet);
    settings.set_local(false);
    let stacked: StackResult = Astro::stack(&frames, &settings).unwrap();
    assert!((stacked.get_image().get_pixel(48, 48)[0] - 4.0).abs() < 0.002);
}
#[test]
fn multi_point_alignment_compensates_opposed_local_motion_on_both_sides() {
    let reference: Rgba32FImage = Rgba32FImage::from_fn(192, 192, |x: u32, y: u32| {
        let v: f32 = 0.55
            + 0.14 * (x as f32 * 0.73 + y as f32 * 0.23).sin()
            + 0.08 * (x as f32 * 0.41 - y as f32 * 0.84).cos()
            + 0.07 * (x as f32 * 0.14 + y as f32 * 0.09).cos();
        Rgba([v, v, v, 1.0])
    });
    let moved: Rgba32FImage = Rgba32FImage::from_fn(192, 192, |x: u32, y: u32| {
        let shift: i32 = if x < 48 {
            2
        } else if x >= 144 {
            -2
        } else {
            0
        };
        *reference.get_pixel((x as i32 - shift).clamp(0, 191) as u32, y)
    });
    let mut settings: StackOptions = StackOptions::default();
    settings.set_registration(Registration::Surface);
    settings.set_grid_size(4);
    settings.set_search_radius(4);
    settings.set_local(true);
    let result: StackResult = Astro::stack(&[&reference, &moved], &settings).unwrap();
    for start in [16, 64, 112, 160] {
        let mut before: f32 = 0.0;
        let mut after: f32 = 0.0;
        for y in 32..160 {
            for x in start..(start + 16) {
                let value: f32 = reference.get_pixel(x, y)[0];
                before += (value - moved.get_pixel(x, y)[0]).abs() * 0.5;
                after += (value - result.get_image().get_pixel(x, y)[0]).abs();
            }
        }
        assert!(
            after < before * 0.45 + 2048.0 * 0.01,
            "tile {start}: before {before}, after {after}"
        );
    }
}

fn hdr_green_planet(shift: f32) -> Rgba32FImage {
    let mut image: Rgba32FImage = Rgba32FImage::from_pixel(96, 96, Rgba([0.0; 4]));
    if shift < 0.0 {
        image.put_pixel(59, 60, Rgba([1.6, 8.0, 3.2, -shift]));
        image.put_pixel(60, 60, Rgba([1.6, 8.0, 3.2, 1.0 + shift]));
    } else if shift > 0.0 {
        image.put_pixel(60, 60, Rgba([1.6, 8.0, 3.2, 1.0 - shift]));
        image.put_pixel(61, 60, Rgba([1.6, 8.0, 3.2, shift]));
    } else {
        image.put_pixel(60, 60, Rgba([1.6, 8.0, 3.2, 1.0]));
    }
    image
}

fn opaque_planet_frame(shift: f32) -> Rgba32FImage {
    let mut image: Rgba32FImage = Rgba32FImage::from_pixel(96, 96, Rgba([0.0, 0.0, 0.0, 1.0]));
    if shift < 0.0 {
        let left: f32 = -shift;
        let right: f32 = 1.0 + shift;
        image.put_pixel(59, 60, Rgba([1.6 * left, 8.0 * left, 3.2 * left, 1.0]));
        image.put_pixel(60, 60, Rgba([1.6 * right, 8.0 * right, 3.2 * right, 1.0]));
    } else if shift > 0.0 {
        let left: f32 = 1.0 - shift;
        let right: f32 = shift;
        image.put_pixel(60, 60, Rgba([1.6 * left, 8.0 * left, 3.2 * left, 1.0]));
        image.put_pixel(61, 60, Rgba([1.6 * right, 8.0 * right, 3.2 * right, 1.0]));
    } else {
        image.put_pixel(60, 60, Rgba([1.6, 8.0, 3.2, 1.0]));
    }
    image
}

#[test]
fn transparent_hidden_rgb_does_not_bias_transform_estimation() {
    let reference: Rgba32FImage = hdr_green_planet(0.0);
    let mut shifted: Rgba32FImage = hdr_green_planet(0.75);
    for y in 0..96 {
        for x in 0..96 {
            if shifted.get_pixel(x, y)[3] == 0.0 {
                let hidden: [f32; 3] = if (x + y) % 2 == 0 {
                    [99.0, 0.0, 0.0]
                } else {
                    [0.0, 99.0, 0.0]
                };
                shifted.put_pixel(x, y, Rgba([hidden[0], hidden[1], hidden[2], 0.0]));
            }
        }
    }
    let mut options: StackOptions = StackOptions::default();
    options.set_registration(Registration::Planet);
    options.set_local(false);
    options.set_keep(1.0);
    let result: StackResult = Astro::stack(&[&reference, &shifted], &options).unwrap();
    assert_eq!(result.get_used(), 2);
    assert!(
        (result.get_offsets()[1].get_dx() - 0.75).abs() < 0.02,
        "dx {}",
        result.get_offsets()[1].get_dx()
    );
    assert!(
        result.get_offsets()[1].get_dy().abs() < 0.02,
        "dy {}",
        result.get_offsets()[1].get_dy()
    );
}

#[test]
fn subpixel_alignment_premultiplies_hidden_rgb() {
    let reference: Rgba32FImage = hdr_green_planet(0.0);
    let mut shifted: Rgba32FImage = hdr_green_planet(0.75);
    shifted.put_pixel(47, 8, Rgba([1.0, 0.0, 0.0, 1.0]));
    shifted.put_pixel(48, 8, Rgba([99.0, 0.0, 0.0, 0.0]));
    let aligned: Vec<Rgba32FImage> =
        Astro::align(&[&reference, &shifted], Registration::Planet).unwrap();
    let pixel: [f32; 4] = aligned[1].get_pixel(47, 8).0;
    assert!((pixel[0] - 1.0).abs() < 1.0e-4, "red {}", pixel[0]);
    assert_eq!(pixel[1], 0.0);
    assert_eq!(pixel[2], 0.0);
    assert!((pixel[3] - 0.25).abs() < 1.0e-4, "alpha {}", pixel[3]);
}

#[test]
fn subpixel_borders_use_fractional_coverage_on_both_sides() {
    let reference: Rgba32FImage = opaque_planet_frame(0.0);
    for (shift, edge_x, expected_alpha) in [
        (-0.75_f32, 0_u32, 0.25_f32),
        (-0.25, 0, 0.75),
        (0.25, 95, 0.75),
        (0.75, 95, 0.25),
    ] {
        let shifted: Rgba32FImage = opaque_planet_frame(shift);
        let aligned: Vec<Rgba32FImage> =
            Astro::align(&[&reference, &shifted], Registration::Planet).unwrap();
        let pixel: [f32; 4] = aligned[1].get_pixel(edge_x, 8).0;
        assert!(
            (pixel[3] - expected_alpha).abs() < 1.0e-4,
            "shift {shift}: alpha {}",
            pixel[3]
        );
        assert_eq!(
            &pixel[..3],
            &[0.0; 3],
            "shift {shift}: border rgb {:?}",
            pixel
        );
        for y in 1..95 {
            for x in 1..95 {
                assert_eq!(
                    aligned[1].get_pixel(x, y)[3],
                    1.0,
                    "shift {shift}: interior alpha at {x},{y}"
                );
            }
        }
        let mut options: StackOptions = StackOptions::default();
        options.set_registration(Registration::Planet);
        options.set_local(false);
        options.set_keep(1.0);
        let stacked: StackResult = Astro::stack(&[&reference, &shifted], &options).unwrap();
        for (x, y) in [(1, 1), (48, 48), (94, 94)] {
            assert_eq!(
                stacked.get_image().get_pixel(x, y)[3],
                1.0,
                "shift {shift}: stacked interior alpha at {x},{y}"
            );
        }
    }
}

#[test]
fn integer_registration_preserves_hdr_pixels_exactly() {
    let mut reference: Rgba32FImage = Rgba32FImage::from_pixel(32, 32, Rgba([0.0, 0.0, 0.0, 1.0]));
    for y in 8..24 {
        for x in 8..24 {
            reference.put_pixel(x, y, Rgba([0.2, 0.4, 0.6, 1.0]));
        }
    }
    let hdr: [f32; 4] = [65_504.0, 32_768.0, 16_384.0, 1.0];
    reference.put_pixel(12, 12, Rgba(hdr));
    let moved: Rgba32FImage = shift_nearest(&reference, 3.0, -2.0);
    let aligned: Vec<Rgba32FImage> =
        Astro::align(&[&reference, &moved], Registration::Planet).unwrap();
    assert_eq!(aligned[0], reference);
    assert_eq!(aligned[1].get_pixel(12, 12).0, hdr);
}
#[test]
fn rotated_opaque_star_field_has_no_interior_coverage_holes() {
    let mut reference: Rgba32FImage = star_image(0.0, 0.0, 0.0);
    let mut moved: Rgba32FImage = star_image(0.045, 2.0, -1.5);
    for frame in [&mut reference, &mut moved] {
        for pixel in frame.pixels_mut() {
            pixel[3] = 1.0;
        }
    }
    let aligned: Vec<Rgba32FImage> =
        Astro::align(&[&reference, &moved], Registration::Stars).unwrap();
    for y in 10..150 {
        for x in 10..150 {
            assert_eq!(
                aligned[1].get_pixel(x, y)[3],
                1.0,
                "interior hole at {x},{y}"
            );
        }
    }
    assert!(
        aligned[1]
            .pixels()
            .any(|p: &Rgba<f32>| p[3] > 0.0 && p[3] < 1.0)
    );
}
