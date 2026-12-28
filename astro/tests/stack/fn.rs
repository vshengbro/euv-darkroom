use super::*;

#[test]
fn empty_and_mismatched_inputs_are_errors() {
    let empty: Vec<&Rgba32FImage> = vec![];
    assert!(Astro::stack(&empty, &StackOptions::default()).is_err());
    assert!(Astro::align(&empty, Registration::None).is_err());
    let small: Rgba32FImage = Rgba32FImage::new(8, 8);
    let other: Rgba32FImage = Rgba32FImage::new(9, 8);
    let frames: Vec<&Rgba32FImage> = vec![&small, &other];
    assert!(
        Astro::stack(&frames, &StackOptions::default())
            .unwrap_err()
            .contains("dimensions")
    );
    assert!(
        Astro::align(&frames, Registration::None)
            .unwrap_err()
            .contains("dimensions")
    );
}

#[test]
fn invalid_keep_and_blank_reference_are_errors() {
    let blank: Rgba32FImage = Rgba32FImage::from_pixel(32, 32, image::Rgba([0.0; 4]));
    let frames: Vec<&Rgba32FImage> = vec![&blank];
    let mut options: StackOptions = StackOptions::default();
    options.set_keep(1.1);
    assert!(
        Astro::stack(&frames, &options)
            .unwrap_err()
            .contains("keep")
    );
    assert!(
        Astro::align(&frames, Registration::Planet)
            .unwrap_err()
            .contains("blank")
    );
    assert!(
        Astro::align(&frames, Registration::Stars)
            .unwrap_err()
            .contains("blank")
    );
    assert!(
        Astro::align(&frames, Registration::Surface)
            .unwrap_err()
            .contains("blank")
    );
}

#[test]
fn none_registration_preserves_order_and_quality() {
    let first: Rgba32FImage = Rgba32FImage::from_pixel(16, 16, image::Rgba([0.1, 0.2, 0.3, 1.0]));
    let second: Rgba32FImage = Rgba32FImage::from_pixel(16, 16, image::Rgba([0.4, 0.5, 0.6, 1.0]));
    let frames: Vec<&Rgba32FImage> = vec![&first, &second];
    let aligned: Vec<Rgba32FImage> = Astro::align(&frames, Registration::None).unwrap();
    assert_eq!(aligned[0].get_pixel(3, 3).0, first.get_pixel(3, 3).0);
    assert_eq!(aligned[1].get_pixel(3, 3).0, second.get_pixel(3, 3).0);
    let result: StackResult = Astro::stack(&frames, &StackOptions::default()).unwrap();
    assert_eq!(result.get_used(), 2);
    assert_eq!(result.get_offsets().len(), 2);
    assert_eq!(result.get_quality().len(), 2);
    assert!(result.get_quality()[1] > result.get_quality()[0]);
}

#[test]
fn stacking_reduces_measured_noise() {
    let mut clean: Rgba32FImage = Rgba32FImage::new(64, 64);
    for y in 0..64 {
        for x in 0..64 {
            let value: f32 = 0.35 + 0.08 * (x as f32 * 0.21).sin() + 0.05 * (y as f32 * 0.17).cos();
            clean.put_pixel(x, y, image::Rgba([value, value, value, 1.0]));
        }
    }
    let mut images: Vec<Rgba32FImage> = Vec::new();
    for seed in 1_u32..=24 {
        let mut noisy: Rgba32FImage = Rgba32FImage::new(64, 64);
        for y in 0..64 {
            for x in 0..64 {
                let mut state: u32 = seed
                    .wrapping_mul(374_761_393)
                    .wrapping_add(y * 64 + x)
                    .wrapping_mul(668_265_263)
                    .wrapping_mul(1_289_745_871);
                state = (state ^ (state >> 13)).wrapping_mul(1_278_432_179);
                state = state ^ (state >> 16);
                let noise: f32 = (state as f32 / u32::MAX as f32 - 0.5) * 0.1;
                let value: f32 = clean.get_pixel(x, y).0[0] + noise;
                noisy.put_pixel(x, y, image::Rgba([value, value, value, 1.0]));
            }
        }
        images.push(noisy);
    }
    let frames: Vec<&Rgba32FImage> = images.iter().collect();
    let mut options: StackOptions = StackOptions::default();
    options.set_keep(1.0);
    let result: StackResult = Astro::stack(&frames, &options).unwrap();
    let single_error: f32 = images[0]
        .pixels()
        .zip(clean.pixels())
        .map(|(a, b): (&Rgba<f32>, &Rgba<f32>)| (a.0[0] - b.0[0]).abs())
        .sum::<f32>()
        / 4096.0;
    let stacked_error: f32 = result
        .get_image()
        .pixels()
        .zip(clean.pixels())
        .map(|(a, b): (&Rgba<f32>, &Rgba<f32>)| (a.0[0] - b.0[0]).abs())
        .sum::<f32>()
        / 4096.0;
    assert_eq!(result.get_used(), images.len());
    assert!(
        stacked_error < single_error * 0.35,
        "single {single_error}, stacked {stacked_error}"
    );
    let manual_image: Rgba32FImage = Rgba32FImage::from_fn(64, 64, |x: u32, y: u32| {
        let value: f32 = frames
            .iter()
            .map(|frame: &&Rgba32FImage| frame.get_pixel(x, y).0[0])
            .sum::<f32>()
            / frames.len() as f32;
        image::Rgba([value, value, value, 1.0])
    });
    let manual_error: f32 = manual_image
        .pixels()
        .zip(clean.pixels())
        .map(|(a, b): (&Rgba<f32>, &Rgba<f32>)| (a.0[0] - b.0[0]).abs())
        .sum::<f32>()
        / 4096.0;
    let mut maximum_difference: f32 = 0.0;
    let mut worst: (u32, u32, f32, f32) = (0, 0, 0.0, 0.0);
    for y in 0..64 {
        for x in 0..64 {
            let difference: f32 =
                (result.get_image().get_pixel(x, y).0[0] - manual_image.get_pixel(x, y).0[0]).abs();
            if difference > maximum_difference {
                maximum_difference = difference;
                worst = (
                    x,
                    y,
                    result.get_image().get_pixel(x, y).0[0],
                    manual_image.get_pixel(x, y).0[0],
                );
            }
        }
    }
    assert!(
        maximum_difference < 1.0e-5,
        "single {single_error}, stacked {stacked_error}, manual {manual_error}, maximum {maximum_difference}, worst {worst:?}, used {}",
        result.get_used()
    );
    assert!(
        manual_error < single_error * 0.35,
        "single {single_error}, manual {manual_error}"
    );
}
#[test]
fn pixel_centers_survive_identity_registration_and_every_combiner() {
    let mut star: Rgba32FImage = Rgba32FImage::from_pixel(19, 17, Rgba([-0.125, 0.0, 0.1, 1.0]));
    for (x, y) in [(0, 0), (9, 7), (18, 16), (0, 16), (18, 0)] {
        star.put_pixel(x, y, Rgba([3.5, 0.25, 0.75, 1.0]));
    }
    let frames: [&Rgba32FImage; 2] = [&star, &star];
    let aligned: Vec<Rgba32FImage> = Astro::align(&frames, Registration::None).unwrap();
    assert!(
        aligned.iter().all(|frame: &Rgba32FImage| frame == &star),
        "identity alignment blurred stars"
    );
    for mode in [
        Combine::Mean,
        Combine::Median,
        Combine::Sigma,
        Combine::Maximum,
    ] {
        let mut options: StackOptions = StackOptions::default();
        options.set_keep(1.0);
        options.set_combine(mode);
        let combined: Rgba32FImage = Astro::stack(&frames, &options).unwrap().into_image();
        assert_eq!(
            combined.get_pixel(9, 7),
            star.get_pixel(9, 7),
            "{mode:?} moved a star"
        );
        assert_eq!(combined.get_pixel(8, 6), star.get_pixel(8, 6));
        assert!(
            combined == star,
            "{mode:?} altered identical inputs near edges"
        );
    }
}
#[test]
fn keep_fraction_does_not_reinsert_blurry_reference_into_output() {
    let flat: Rgba32FImage = Rgba32FImage::from_pixel(32, 32, Rgba([0.01, 0.01, 0.01, 1.0]));
    let sharp: Rgba32FImage = Rgba32FImage::from_fn(32, 32, |x: u32, y: u32| {
        let v: f32 = ((x + y) % 2) as f32;
        Rgba([v, v, v, 1.0])
    });
    let mut options: StackOptions = StackOptions::default();
    options.set_keep(0.5);
    let result: StackResult = Astro::stack(&[&flat, &sharp], &options).unwrap();
    assert_eq!(result.get_used(), 1);
    assert_eq!(result.get_rejected(), 1);
    assert!(result.get_image() == &sharp);
    assert_eq!(result.get_offsets().len(), 2);
}
