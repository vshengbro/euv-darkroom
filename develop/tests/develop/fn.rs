use super::*;

#[test]
fn gray_card_neutralizes_known_cast_across_exposures_without_mutating_the_source()
-> Result<(), String> {
    for brightness in [0.18_f32, 2.0, 8192.0] {
        for (warmth, bias) in [(0.5_f32, -0.25_f32), (-0.75, 0.5), (1.0, -1.0), (0.0, 0.0)] {
            let mut cast: Adjustments = Adjustments::default();
            cast.set_temperature(warmth).set_tint(bias);
            let gray: Rgba32FImage = solid(7, 5, [brightness; 3], 0.7);
            let input: Rgba32FImage = Develop::develop(&gray, &cast);
            let original: Rgba32FImage = input.clone();
            let [temperature, tint]: [f32; 2] =
                Develop::gray_card(&input, 4, 2).ok_or("missing neutral reference")?;
            close(temperature, -warmth, 0.000001);
            close(tint, -bias, 0.000001);
            let mut correction: Adjustments = Adjustments::default();
            correction.set_temperature(temperature).set_tint(tint);
            let result: Rgba32FImage = Develop::develop(&input, &correction);
            for value in &result.get_pixel(4, 2).0[..3] {
                close(*value / brightness, 1.0, 0.000001);
            }
            assert_eq!(result.get_pixel(4, 2)[3], 0.7);
            assert_eq!(input, original);
        }
    }
    Ok(())
}

#[test]
fn gray_card_uses_local_chromaticity_even_with_a_hot_center_and_hidden_rgb() -> Result<(), String> {
    let mut image: Rgba32FImage = solid(15, 10, [0.5, 0.1, 0.05], 1.0);
    for y in 0..=2 {
        for x in 12..=14 {
            let light: f32 = if x == 12 { 100.0 } else { 0.21 };
            image.put_pixel(x, y, Rgba([light * 0.8, light, light * 1.25, 0.8]));
        }
    }
    image.put_pixel(14, 0, Rgba([24.0, 0.2, 0.1, 1.0]));
    image.put_pixel(13, 0, Rgba([f32::NAN, 10.0, 0.0, 0.0]));
    image.put_pixel(12, 0, Rgba([0.1, f32::INFINITY, 3.0, 1.0]));
    let [temperature, tint]: [f32; 2] =
        Develop::gray_card(&image, 14, 0).ok_or("missed upper-right card")?;
    close(temperature, 0.5365468, 0.000001);
    close(tint, 0.0, 0.000001);
    assert!(Develop::gray_card(&image, 0, 14).is_none());
    assert_eq!(
        Develop::gray_card(&solid(1, 1, [1.0; 3], 1.0), 0, 0),
        Some([0.0; 2])
    );
    Ok(())
}

#[test]
fn gray_card_requires_a_strict_majority_of_the_clipped_footprint() {
    let gray: Rgba<f32> = Rgba([0.25, 0.25, 0.25, 1.0]);
    let hidden: Rgba<f32> = Rgba([0.25, 0.25, 0.25, 0.0]);
    let warm: Rgba<f32> = Rgba([0.3125, 0.25, 0.2, 1.0]);
    let cool: Rgba<f32> = Rgba([0.2, 0.25, 0.3125, 1.0]);
    for (a, b) in [(hidden, hidden), (warm, cool)] {
        let mut patch: Rgba32FImage = Rgba32FImage::from_fn(5, 5, |x: u32, y: u32| {
            if (x + y).is_multiple_of(2) {
                gray
            } else if x < y {
                a
            } else {
                b
            }
        });
        for at in [2, 0] {
            assert_eq!(Develop::gray_card(&patch, at, at), Some([0.0; 2]));
        }
        patch.put_pixel(1, 1, a);
        for at in [2, 0] {
            assert_eq!(Develop::gray_card(&patch, at, at), None);
        }
        let mut edge: Rgba32FImage = Rgba32FImage::from_fn(5, 5, |x: u32, _: u32| match x {
            2 => a,
            3 => b,
            _ => gray,
        });
        assert_eq!(Develop::gray_card(&edge, 1, 2), None, "10/20 is a tie");
        edge.put_pixel(2, 2, gray);
        assert_eq!(Develop::gray_card(&edge, 1, 2), Some([0.0; 2]), "11/20");
    }
}

#[test]
fn gray_card_rejects_an_invalid_anchor_mixed_patch_or_unreachable_gains() {
    for invalid in [
        [0.25, 0.25, 0.25, 0.0],
        [0.0, 0.2, 0.3, 1.0],
        [0.0000001; 4],
        [-0.4, 0.2, 0.3, 1.0],
        [0.3, f32::NAN, 0.2, 1.0],
        [0.5, 0.5, 0.5, f32::INFINITY],
    ] {
        let mut patch: Rgba32FImage = solid(5, 5, [0.2; 3], 1.0);
        patch.put_pixel(2, 2, Rgba(invalid));
        assert!(Develop::gray_card(&patch, 2, 2).is_none());
    }
    let mut sparse: Rgba32FImage = Rgba32FImage::new(5, 5);
    sparse.put_pixel(2, 2, Rgba([0.18, 0.18, 0.18, 1.0]));
    assert!(Develop::gray_card(&sparse, 2, 2).is_none());
    let split: Rgba32FImage = Rgba32FImage::from_fn(4, 4, |x: u32, _y: u32| {
        if x < 2 {
            Rgba([0.22, 0.2, 0.14, 1.0])
        } else {
            Rgba([0.14, 0.2, 0.22, 1.0])
        }
    });
    assert!(Develop::gray_card(&split, 1, 1).is_none());
    for cast in [[0.1, 0.2, 0.4], [0.25, 0.8, 0.25]] {
        assert!(Develop::gray_card(&solid(5, 5, cast, 1.0), 2, 2).is_none());
    }
    assert!(Develop::gray_card(&sparse, u32::MAX, u32::MAX).is_none());
    assert!(Develop::gray_card(&Rgba32FImage::new(0, 0), 0, 0).is_none());
}

#[test]
fn sparse_display_threshold_uses_visible_samples_even_after_a_long_hidden_prefix() {
    for count in [94_u32, 95, 96] {
        let mut image: Rgba32FImage = Rgba32FImage::from_fn(256, 256, |x: u32, y: u32| {
            let position: u32 = y * 256 + x;
            if position < 65_436 {
                return Rgba([0.0; 4]);
            }
            let value: f32 = if position < 65_536 - count {
                0.5
            } else {
                x as f32
            };
            Rgba([value, value, value, 1.0])
        });
        let active: bool = Develop::stretch_display(&mut image, true);
        assert_eq!(active, count >= 95);
        assert_eq!(
            image.get_pixel(255, 255)[0],
            if active { 1.0 } else { 255.0 }
        );
    }
}

#[test]
fn periodic_columns_do_not_hide_a_dominant_hdr_field() {
    let mut input: Rgba32FImage = Rgba32FImage::from_fn(64, 65_536, |x: u32, _y: u32| {
        let value: f32 = if x == 0 { 0.5 } else { x as f32 + 1.0 };
        Rgba([value, value, value, 1.0])
    });
    assert!(Develop::stretch_display(&mut input, true));
    for y in [0, 32_767, 65_535] {
        assert_eq!(input.get_pixel(0, y).0, [0.0, 0.0, 0.0, 1.0]);
        assert_eq!(input.get_pixel(63, y).0, [1.0; 4]);
        close(input.get_pixel(31, y)[0], 31.5 / 63.5, 1.0e-6);
    }
}

#[test]
fn periodic_hdr_highlights_cannot_trigger_a_stretch_on_an_sdr_field() {
    let mut input: Rgba32FImage = Rgba32FImage::from_fn(1024, 256, |x: u32, y: u32| {
        let value: f32 = if x.is_multiple_of(4) {
            y as f32 + 10.0
        } else {
            0.5
        };
        Rgba([value, value, value, 1.0])
    });
    let original: Rgba32FImage = input.clone();
    assert!(!Develop::stretch_display(&mut input, true));
    assert_eq!(original, input);
}

#[test]
fn periodic_transparent_samples_cannot_hide_visible_counts() {
    let mut input: Rgba32FImage = Rgba32FImage::from_fn(512, 512, |x: u32, _y: u32| {
        let value: f32 = 1000.0 + (x % 4) as f32;
        if x.is_multiple_of(4) {
            Rgba([1.0e8, -4.0, 0.0, 0.0])
        } else {
            Rgba([value, value, value, 0.25])
        }
    });
    assert!(Develop::stretch_display(&mut input, true));
    assert_eq!(input.get_pixel(0, 100).0, [1.0e8, -4.0, 0.0, 0.0]);
    assert_eq!(input.get_pixel(1, 100).0, [0.0, 0.0, 0.0, 0.25]);
    assert_eq!(input.get_pixel(2, 100).0, [0.5, 0.5, 0.5, 0.25]);
    assert_eq!(input.get_pixel(3, 100).0, [1.0, 1.0, 1.0, 0.25]);
}

#[test]
fn automatic_display_stretch_accepts_exactly_ninety_five_percent_visible_hdr() {
    let mut input: Rgba32FImage = Rgba32FImage::new(100, 1);
    for index in 0..100 {
        let value: f32 = if index < 95 {
            2.0 + index as f32 * 0.01
        } else {
            0.25
        };
        input.put_pixel(index, 0, Rgba([value, value, value, 1.0]));
    }
    let mut actual: Rgba32FImage = input.clone();
    assert!(Develop::stretch_display(&mut actual, true));
    assert_ne!(actual.as_raw(), input.as_raw());
}

#[test]
fn automatic_display_stretch_rejects_below_ninety_five_percent_visible_hdr() {
    let mut input: Rgba32FImage = Rgba32FImage::new(100, 1);
    for index in 0..100 {
        let value: f32 = if index < 94 {
            2.0 + index as f32 * 0.01
        } else {
            0.25
        };
        input.put_pixel(index, 0, Rgba([value, value, value, 1.0]));
    }
    let original: Rgba32FImage = input.clone();
    assert!(!Develop::stretch_display(&mut input, true));
    assert_eq!(input.as_raw(), original.as_raw());
}

#[test]
fn automatic_display_stretch_requires_all_three_channels_strictly_above_one() {
    let mut input: Rgba32FImage = Rgba32FImage::new(100, 1);
    for index in 0..100 {
        let pixel: Rgba<f32> = if index < 94 {
            Rgba([
                2.0 + index as f32 * 0.01,
                3.0 + index as f32 * 0.01,
                4.0 + index as f32 * 0.01,
                1.0,
            ])
        } else {
            Rgba([2.0, 1.0, 3.0, 1.0])
        };
        input.put_pixel(index, 0, pixel);
    }
    let original: Rgba32FImage = input.clone();
    assert!(!Develop::stretch_display(&mut input, true));
    assert_eq!(input.as_raw(), original.as_raw());
}

#[test]
fn automatic_display_stretch_rejects_normalized_and_sparse_hdr_without_changes() {
    let normalized: Rgba32FImage = Rgba32FImage::from_raw(
        3,
        1,
        vec![0.1, 0.2, 0.3, 1.0, 0.4, 0.5, 0.6, 1.0, 0.7, 0.8, 0.9, 1.0],
    )
    .expect("fixture");
    let mut normalized_actual: Rgba32FImage = normalized.clone();
    assert!(!Develop::stretch_display(&mut normalized_actual, true));
    assert_eq!(normalized_actual.as_raw(), normalized.as_raw());
    let sparse: Rgba32FImage = Rgba32FImage::from_raw(
        3,
        1,
        vec![0.1, 0.2, 0.3, 1.0, 4.0, 5.0, 6.0, 1.0, 0.7, 0.8, 0.9, 1.0],
    )
    .expect("fixture");
    let mut sparse_actual: Rgba32FImage = sparse.clone();
    assert!(!Develop::stretch_display(&mut sparse_actual, true));
    assert_eq!(sparse_actual.as_raw(), sparse.as_raw());
}

#[test]
fn automatic_display_stretch_rejects_flat_empty_transparent_and_hidden_hdr() {
    let flat: Rgba32FImage = solid(3, 3, [2.0, 3.0, 4.0], 1.0);
    let mut flat_actual: Rgba32FImage = flat.clone();
    assert!(!Develop::stretch_display(&mut flat_actual, true));
    assert_eq!(flat_actual.as_raw(), flat.as_raw());
    let empty: Rgba32FImage = Rgba32FImage::new(0, 0);
    let mut empty_actual: Rgba32FImage = empty.clone();
    assert!(!Develop::stretch_display(&mut empty_actual, true));
    assert_eq!(empty_actual.as_raw(), empty.as_raw());
    let transparent: Rgba32FImage = solid(2, 2, [4.0, 5.0, 6.0], 0.0);
    let mut transparent_actual: Rgba32FImage = transparent.clone();
    assert!(!Develop::stretch_display(&mut transparent_actual, true));
    assert_eq!(transparent_actual.as_raw(), transparent.as_raw());
    let hidden: Rgba32FImage = Rgba32FImage::from_raw(
        4,
        1,
        vec![
            0.1, 0.2, 0.3, 1.0, 0.4, 0.5, 0.6, 1.0, 0.7, 0.8, 0.9, 1.0, 100.0, 100.0, 100.0, 0.0,
        ],
    )
    .expect("fixture");
    let mut hidden_actual: Rgba32FImage = hidden.clone();
    assert!(!Develop::stretch_display(&mut hidden_actual, true));
    assert_eq!(hidden_actual.as_raw(), hidden.as_raw());
}

#[test]
fn automatic_display_stretch_rejects_variation_only_outside_robust_endpoints() {
    let mut input: Rgba32FImage = Rgba32FImage::new(2_000, 1);
    for index in 0..2_000 {
        let value: f32 = if index == 1_999 { 100.0 } else { 2.0 };
        input.put_pixel(index, 0, Rgba([value, value, value, 1.0]));
    }
    let original: Rgba32FImage = input.clone();
    assert!(!Develop::stretch_display(&mut input, true));
    assert_eq!(input.as_raw(), original.as_raw());
}

#[test]
fn automatic_display_stretch_ignores_transparent_measurements_and_preserves_pixels() {
    let visible: Rgba32FImage = Rgba32FImage::from_raw(
        3,
        1,
        vec![2.0, 3.0, 4.0, 1.0, 3.0, 4.0, 5.0, 0.5, 4.0, 5.0, 6.0, 0.25],
    )
    .expect("fixture");
    let expected: Rgba32FImage = Develop::auto_levels(&visible);
    let mut input: Rgba32FImage = Rgba32FImage::from_raw(
        4,
        1,
        vec![
            2.0, 3.0, 4.0, 1.0, 3.0, 4.0, 5.0, 0.5, 4.0, 5.0, 6.0, 0.25, 1.0e9, -1.0e9, 1.0e9, 0.0,
        ],
    )
    .expect("fixture");
    let transparent: [f32; 4] = input.get_pixel(3, 0).0;
    assert!(Develop::stretch_display(&mut input, true));
    assert_eq!(&input.as_raw()[..12], expected.as_raw());
    assert_eq!(input.get_pixel(3, 0).0, transparent);
    assert_eq!(input.get_pixel(0, 0)[3], 1.0);
    assert_eq!(input.get_pixel(1, 0)[3], 0.5);
    assert_eq!(input.get_pixel(2, 0)[3], 0.25);
}

#[test]
fn manual_display_stretch_is_active_for_flat_and_empty_images() {
    let flat: Rgba32FImage = solid(2, 2, [2.0, 2.0, 2.0], 1.0);
    let mut flat_actual: Rgba32FImage = flat.clone();
    assert!(Develop::stretch_display(&mut flat_actual, false));
    assert_eq!(flat_actual.as_raw(), flat.as_raw());
    let empty: Rgba32FImage = Rgba32FImage::new(0, 0);
    let mut empty_actual: Rgba32FImage = empty.clone();
    assert!(Develop::stretch_display(&mut empty_actual, false));
    assert_eq!(empty_actual.as_raw(), empty.as_raw());
}

#[test]
fn manual_display_stretch_preserves_transparent_pixels() {
    let visible: Rgba32FImage =
        Rgba32FImage::from_raw(2, 1, vec![2.0, 3.0, 4.0, 1.0, 4.0, 5.0, 6.0, 0.5])
            .expect("fixture");
    let expected: Rgba32FImage = Develop::auto_levels(&visible);
    let mut input: Rgba32FImage = Rgba32FImage::from_raw(
        3,
        1,
        vec![
            2.0, 3.0, 4.0, 1.0, 4.0, 5.0, 6.0, 0.5, 100.0, 100.0, 100.0, 0.0,
        ],
    )
    .expect("fixture");
    assert!(Develop::stretch_display(&mut input, false));
    assert_eq!(&input.as_raw()[..8], expected.as_raw());
    assert_eq!(input.get_pixel(2, 0).0, [100.0, 100.0, 100.0, 0.0]);
}

#[test]
fn automatic_display_stretch_activates_for_dominant_visible_hdr() {
    let input: Rgba32FImage = Rgba32FImage::from_raw(
        3,
        1,
        vec![2.0, 3.0, 4.0, 1.0, 3.0, 4.0, 5.0, 1.0, 4.0, 5.0, 6.0, 1.0],
    )
    .expect("fixture");
    let expected: Rgba32FImage = Develop::auto_levels(&input);
    let mut actual: Rgba32FImage = input.clone();
    assert!(Develop::stretch_display(&mut actual, true));
    assert_eq!(actual.as_raw(), expected.as_raw());
}

#[test]
fn manual_display_stretch_matches_auto_levels_for_opaque_images() {
    let input: Rgba32FImage = Rgba32FImage::from_raw(
        3,
        1,
        vec![0.2, 0.4, 0.6, 1.0, 0.6, 0.8, 1.2, 1.0, 1.0, 1.6, 2.0, 1.0],
    )
    .expect("fixture");
    let expected: Rgba32FImage = Develop::auto_levels(&input);
    let mut actual: Rgba32FImage = input.clone();
    assert!(Develop::stretch_display(&mut actual, false));
    assert_eq!(actual.as_raw(), expected.as_raw());
}

#[test]
fn hot_pixel_distinguishes_tinted_stars_from_a_single_channel_spike() {
    let mut settings: Adjustments = Adjustments::default();
    settings.set_hot_pixel(1.0);
    for channel in 0..3 {
        let mut sky: [f32; 4] = [0.008, 0.015, 0.048, 1.0];
        let mut star: [f32; 4] = [0.048, 0.067, 0.136, 1.0];
        sky[..3].rotate_left(channel);
        star[..3].rotate_left(channel);
        let mut image: Rgba32FImage = Rgba32FImage::from_pixel(7, 3, Rgba(sky));
        image.put_pixel(1, 1, Rgba(star));
        let clean: Rgba32FImage = image.clone();
        image.get_pixel_mut(5, 1)[2 - channel] = 0.136;
        let repaired: Rgba32FImage = Develop::develop(&image, &settings);
        assert_eq!(repaired.get_pixel(5, 1).0, sky);
        assert_eq!(repaired.get_pixel(1, 1).0, star);
        assert_eq!(repaired, clean);
    }
}

#[test]
fn hot_pixel_preserves_adjacent_colors_but_ignores_hidden_light() {
    let mut settings: Adjustments = Adjustments::default();
    settings.set_hot_pixel(1.0);
    for channel in 0..3 {
        let other: usize = (channel + 1) % 3;
        for (x, y) in [(3, 2), (2, 3), (3, 3)] {
            let mut image: Rgba32FImage = solid(5, 5, [0.015625; 3], 1.0);
            image.get_pixel_mut(2, 2)[channel] = 1.0;
            image.get_pixel_mut(x, y)[other] = 0.875;
            let protected: Rgba32FImage = Develop::develop(&image, &settings);
            assert_eq!(protected.get_pixel(2, 2)[channel], 1.0);
            assert_eq!(protected, image);
            image.get_pixel_mut(x, y)[3] = 0.0;
            let repaired: Rgba32FImage = Develop::develop(&image, &settings);
            image.get_pixel_mut(2, 2)[channel] = 0.015625;
            assert_eq!(repaired, image);
        }
    }
}

#[test]
fn hot_pixel_targets_one_channel_and_preserves_stars_pairs_and_edges() {
    let mut image: Rgba32FImage = solid(17, 13, [0.125; 3], 1.0);
    image.put_pixel(11, 3, Rgba([1.5, 1.5, 1.5, 1.0]));
    image.put_pixel(3, 10, Rgba([0.125, 3.0, 0.125, 1.0]));
    image.put_pixel(4, 11, Rgba([0.125, 3.0, 0.125, 1.0]));
    image.put_pixel(14, 11, Rgba([0.125, 0.125, 1.0, 0.0]));
    image.put_pixel(0, 0, Rgba([0.125, 0.125, 1.0, 1.0]));
    image.put_pixel(14, 7, Rgba([-0.25, 0.125, 0.125, 1.0]));
    for y in 6..10 {
        image.put_pixel(8, y, Rgba([1.0, 0.125, 0.125, 1.0]));
    }
    let mut expected: Rgba32FImage = image.clone();
    for (x, y, c) in [(4, 2, 0), (16, 4, 1), (7, 12, 2)] {
        image.get_pixel_mut(x, y)[c] = 2.125;
        image.get_pixel_mut(x, y)[3] = 0.5;
        expected.get_pixel_mut(x, y)[3] = 0.5;
    }
    let mut settings: Adjustments = Adjustments::default();
    assert_eq!(Develop::develop(&image, &settings), image);
    settings.set_hot_pixel(1.0);
    assert_eq!(Develop::develop(&image, &settings), expected);
    settings.set_hot_pixel(0.5);
    assert_eq!(
        Develop::develop(&image, &settings).get_pixel(4, 2).0,
        [1.125, 0.125, 0.125, 0.5]
    );
}

#[test]
fn hot_pixel_needs_five_visible_neighbors_and_handles_extreme_linear_light() {
    let mut settings: Adjustments = Adjustments::default();
    settings.set_hot_pixel(1.0);
    let mut image: Rgba32FImage = solid(3, 3, [4.0, 2.0, 3.0], 1.0);
    for (x, y) in [(0, 0), (0, 1), (0, 2)] {
        image.put_pixel(x, y, Rgba([f32::MAX, 0.0, 0.0, 0.0]));
    }
    image.put_pixel(1, 1, Rgba([f32::MAX, 2.0, 3.0, 1.0]));
    assert_eq!(
        Develop::develop(&image, &settings).get_pixel(1, 1).0,
        [4.0, 2.0, 3.0, 1.0]
    );
    image.get_pixel_mut(1, 0)[3] = 0.0;
    assert_eq!(Develop::develop(&image, &settings), image);
    for (w, h) in [(0, 0), (1, 7), (3, 1), (2, 2)] {
        let tiny: Rgba32FImage = solid(w, h, [1.0, 0.0, 0.0], 1.0);
        assert_eq!(Develop::develop(&tiny, &settings), tiny);
    }
}

#[test]
fn chroma_noise_reduces_chroma_variation_without_changing_luminance() {
    fn luma(pixel: [f32; 4]) -> f32 {
        pixel[0] * 0.2126 + pixel[1] * 0.7152 + pixel[2] * 0.0722
    }
    let noise: [f32; 9] = [0.04, -0.03, 0.02, -0.02, 0.04, -0.03, 0.03, -0.04, 0.0];
    let input: Rgba32FImage = Rgba32FImage::from_fn(3, 3, |x: u32, y: u32| {
        let delta: f32 = noise[(y * 3 + x) as usize];
        Rgba([
            0.52 + delta,
            0.12 - delta * (0.2126 - 0.0722) / 0.7152,
            0.04 - delta,
            1.0,
        ])
    });
    let mut settings: Adjustments = Adjustments::default();
    settings.set_chroma_noise(1.0);
    let output: Rgba32FImage = Develop::develop(&input, &settings);
    let original_center: [f32; 4] = input.get_pixel(1, 1).0;
    let center: [f32; 4] = output.get_pixel(1, 1).0;
    assert!((center[0] - center[2]) < (original_center[0] - original_center[2]));
    for (column, row) in [(0, 0), (1, 1), (2, 2), (2, 0)] {
        let source: [f32; 4] = input.get_pixel(column, row).0;
        let actual: [f32; 4] = output.get_pixel(column, row).0;
        close(luma(source), luma(actual), 2.0e-6);
        assert_eq!(actual[3], source[3]);
    }
}

#[test]
fn chroma_noise_half_strength_is_midpoint_between_zero_and_full() {
    fn luma(pixel: [f32; 4]) -> f32 {
        pixel[0] * 0.2126 + pixel[1] * 0.7152 + pixel[2] * 0.0722
    }
    let noise: [f32; 9] = [0.04, -0.03, 0.02, -0.02, 0.04, -0.03, 0.03, -0.04, 0.0];
    let input: Rgba32FImage = Rgba32FImage::from_fn(3, 3, |x: u32, y: u32| {
        let delta: f32 = noise[(y * 3 + x) as usize];
        Rgba([0.56 + delta, 0.14 - delta * 0.2, 0.08 - delta, 0.75])
    });
    let mut disabled: Adjustments = Adjustments::default();
    disabled.set_chroma_noise(0.0);
    let mut full: Adjustments = Adjustments::default();
    full.set_chroma_noise(1.0);
    let mut half: Adjustments = Adjustments::default();
    half.set_chroma_noise(0.5);
    let zero: Rgba32FImage = Develop::develop(&input, &disabled);
    let full_output: Rgba32FImage = Develop::develop(&input, &full);
    let half_output: Rgba32FImage = Develop::develop(&input, &half);
    assert_eq!(zero.as_raw(), input.as_raw());
    assert_ne!(full_output.as_raw(), input.as_raw());
    assert!(
        input
            .as_raw()
            .as_chunks::<4>()
            .0
            .iter()
            .all(|pixel: &[f32; 4]| pixel[..3].iter().all(|value: &f32| *value > 0.0))
    );
    assert!(
        full_output
            .as_raw()
            .as_chunks::<4>()
            .0
            .iter()
            .all(|pixel: &[f32; 4]| pixel[..3].iter().all(|value: &f32| *value > 0.0))
    );
    for (column, row) in [(0, 0), (1, 1), (2, 2), (2, 0)] {
        let source: [f32; 4] = input.get_pixel(column, row).0;
        let filtered: [f32; 4] = full_output.get_pixel(column, row).0;
        let actual: [f32; 4] = half_output.get_pixel(column, row).0;
        for channel in 0..3 {
            close(
                actual[channel],
                (source[channel] + filtered[channel]) * 0.5,
                2.0e-6,
            );
        }
        close(luma(actual), luma(source), 2.0e-6);
        assert_eq!(actual[3], source[3]);
    }
}

#[test]
fn chroma_noise_preserves_flat_hdr_colors_and_high_contrast_edges() {
    let flat: Rgba32FImage = solid(3, 3, [4.0, 2.0, 1.0], 1.0);
    let edge: Rgba32FImage = Rgba32FImage::from_fn(3, 3, |x: u32, _y: u32| {
        let value: f32 = if x < 2 { 8.0 } else { 0.0 };
        Rgba([value, value, value, 1.0])
    });
    let mut settings: Adjustments = Adjustments::default();
    settings.set_chroma_noise(1.0);
    assert_eq!(Develop::develop(&flat, &settings).as_raw(), flat.as_raw());
    let output: Rgba32FImage = Develop::develop(&edge, &settings);
    assert_eq!(output.get_pixel(1, 1).0, [8.0, 8.0, 8.0, 1.0]);
    assert_eq!(output.get_pixel(2, 1).0, [0.0, 0.0, 0.0, 1.0]);
}

#[test]
fn denoise_matches_neighborhood_reference_across_hdr_edges_and_transparency() {
    fn luma(rgb: [f32; 3]) -> f32 {
        rgb[0] * 0.2126 + rgb[1] * 0.7152 + rgb[2] * 0.0722
    }
    fn reference(image: &Rgba32FImage, amount: f32) -> Rgba32FImage {
        let width: usize = image.width() as usize;
        let height: usize = image.height() as usize;
        let mut output: Rgba32FImage = image.clone();
        for row in 0..height {
            for column in 0..width {
                let index: usize = row * width + column;
                if image.as_raw()[index * 4 + 3] <= 0.0 {
                    continue;
                }
                let center_luma: f32 = luma([
                    image.as_raw()[index * 4],
                    image.as_raw()[index * 4 + 1],
                    image.as_raw()[index * 4 + 2],
                ]);
                let mut minimum: f32 = f32::MAX;
                let mut maximum: f32 = f32::NEG_INFINITY;
                for delta_y in 0_i32..=1_i32 {
                    for delta_x in 0_i32..=1_i32 {
                        let neighbor_x: i32 = (column as i32 + delta_x).min(width as i32 - 1);
                        let neighbor_y: i32 = (row as i32 + delta_y).min(height as i32 - 1);
                        let neighbor: usize = neighbor_y as usize * width + neighbor_x as usize;
                        if image.as_raw()[neighbor * 4 + 3] > 0.0 {
                            let value: f32 = luma([
                                image.as_raw()[neighbor * 4],
                                image.as_raw()[neighbor * 4 + 1],
                                image.as_raw()[neighbor * 4 + 2],
                            ]);
                            minimum = minimum.min(value);
                            maximum = maximum.max(value);
                        }
                    }
                }
                let sigma: f32 = ((maximum - minimum) * 0.25).max(0.02);
                let mut sums: [f32; 3] = [0.0; 3];
                let mut weight_sum: f32 = 0.0;
                for delta_y in -1_i32..=1_i32 {
                    for delta_x in -1_i32..=1_i32 {
                        let neighbor_x: i32 = column as i32 + delta_x;
                        let neighbor_y: i32 = row as i32 + delta_y;
                        if neighbor_x < 0
                            || neighbor_y < 0
                            || neighbor_x >= width as i32
                            || neighbor_y >= height as i32
                        {
                            continue;
                        }
                        let neighbor: usize = neighbor_y as usize * width + neighbor_x as usize;
                        if image.as_raw()[neighbor * 4 + 3] <= 0.0 {
                            continue;
                        }
                        let neighbor_luma: f32 = luma([
                            image.as_raw()[neighbor * 4],
                            image.as_raw()[neighbor * 4 + 1],
                            image.as_raw()[neighbor * 4 + 2],
                        ]);
                        let distance: f32 = (neighbor_luma - center_luma) / sigma;
                        let weight: f32 = if distance.abs() > 8.0 {
                            0.0
                        } else {
                            (-0.5 * distance * distance).exp()
                        };
                        weight_sum += weight;
                        for (channel, sum) in sums.iter_mut().enumerate() {
                            *sum += image.as_raw()[neighbor * 4 + channel] * weight;
                        }
                    }
                }
                if weight_sum > 1.0e-6 {
                    for (channel, sum) in sums.iter().enumerate() {
                        let averaged: f32 = *sum / weight_sum;
                        output.as_mut()[index * 4 + channel] =
                            (image.as_raw()[index * 4 + channel] * (1.0 - amount)
                                + averaged * amount)
                                .max(0.0);
                    }
                }
            }
        }
        output
    }
    let input: Rgba32FImage = Rgba32FImage::from_raw(
        4,
        3,
        vec![
            0.2,
            0.4,
            0.6,
            1.0,
            4.0,
            2.0,
            1.0,
            1.0,
            0.0,
            0.0,
            0.0,
            1.0,
            8.0,
            8.0,
            8.0,
            0.5,
            0.3,
            0.1,
            0.2,
            0.25,
            0.5,
            0.25,
            0.125,
            1.0,
            2.0,
            1.0,
            0.5,
            1.0,
            100.0,
            -4.0,
            f32::NAN,
            0.0,
            1.5,
            0.75,
            0.375,
            1.0,
            0.05,
            0.1,
            0.2,
            1.0,
            0.4,
            0.4,
            0.4,
            1.0,
            0.01,
            0.02,
            0.03,
            1.0,
        ],
    )
    .expect("fixture");
    let mut settings: Adjustments = Adjustments::default();
    settings.set_denoise(0.7);
    let actual: Rgba32FImage = Develop::develop(&input, &settings);
    let expected: Rgba32FImage = reference(&input, 0.7);
    assert_eq!(
        actual
            .as_raw()
            .iter()
            .map(|value: &f32| value.to_bits())
            .collect::<Vec<u32>>(),
        expected
            .as_raw()
            .iter()
            .map(|value: &f32| value.to_bits())
            .collect::<Vec<u32>>()
    );
    assert!(actual.as_raw().iter().any(|value: &f32| *value > 1.0));
    assert_eq!(
        actual.get_pixel(3, 1).0.map(f32::to_bits),
        [
            100.0_f32.to_bits(),
            (-4.0_f32).to_bits(),
            f32::NAN.to_bits(),
            0.0_f32.to_bits()
        ]
    );
}

#[test]
fn denoise_preserves_hidden_rgb_and_excludes_transparent_neighbors() {
    let input: Rgba32FImage = Rgba32FImage::from_raw(
        3,
        1,
        vec![
            0.4,
            0.2,
            0.1,
            1.0,
            100.0,
            -4.0,
            f32::NAN,
            0.0,
            0.4,
            0.2,
            0.1,
            1.0,
        ],
    )
    .expect("fixture");
    let mut settings: Adjustments = Adjustments::default();
    settings.set_denoise(1.0);
    let output: Rgba32FImage = Develop::develop(&input, &settings);
    assert_eq!(
        output.get_pixel(1, 0).0.map(f32::to_bits),
        [
            100.0_f32.to_bits(),
            (-4.0_f32).to_bits(),
            f32::NAN.to_bits(),
            0.0_f32.to_bits()
        ]
    );
    assert_eq!(output.get_pixel(0, 0).0, input.get_pixel(0, 0).0);
    assert_eq!(output.get_pixel(2, 0).0, input.get_pixel(2, 0).0);
}

#[test]
fn chroma_noise_clamps_strength_and_preserves_transparent_pixels() {
    let input: Rgba32FImage = Rgba32FImage::from_fn(3, 3, |x: u32, y: u32| {
        let delta: f32 = ((x + y) as f32 - 2.0) * 0.01;
        if x == 1 && y == 1 {
            Rgba([100.0, -4.0, f32::NAN, 0.0])
        } else {
            Rgba([0.52 + delta, 0.12 - delta * 0.2, 0.04 - delta, 0.5])
        }
    });
    let mut full: Adjustments = Adjustments::default();
    full.set_chroma_noise(1.0);
    let mut clamped: Adjustments = Adjustments::default();
    clamped.set_chroma_noise(100.0);
    assert_eq!(
        Develop::develop(&input, &full)
            .as_raw()
            .iter()
            .map(|value: &f32| value.to_bits())
            .collect::<Vec<u32>>(),
        Develop::develop(&input, &clamped)
            .as_raw()
            .iter()
            .map(|value: &f32| value.to_bits())
            .collect::<Vec<u32>>()
    );
    let output: Rgba32FImage = Develop::develop(&input, &full);
    assert_eq!(
        output.get_pixel(1, 1).0.map(f32::to_bits),
        input.get_pixel(1, 1).0.map(f32::to_bits)
    );
    assert!(
        output
            .as_raw()
            .iter()
            .all(|value: &f32| value.is_finite() || value.is_nan())
    );
    let transparent: Rgba32FImage = solid(4, 4, [100.0, -4.0, f32::NAN], 0.0);
    assert_eq!(
        Develop::develop(&transparent, &full)
            .as_raw()
            .iter()
            .map(|value: &f32| value.to_bits())
            .collect::<Vec<u32>>(),
        transparent
            .as_raw()
            .iter()
            .map(|value: &f32| value.to_bits())
            .collect::<Vec<u32>>()
    );
    let empty: Rgba32FImage = Rgba32FImage::new(0, 0);
    assert_eq!(Develop::develop(&empty, &full).dimensions(), (0, 0));
    let mut disabled: Adjustments = Adjustments::default();
    disabled.set_chroma_noise(0.0);
    assert_eq!(
        Develop::develop(&input, &disabled)
            .as_raw()
            .iter()
            .map(|value: &f32| value.to_bits())
            .collect::<Vec<u32>>(),
        input
            .as_raw()
            .iter()
            .map(|value: &f32| value.to_bits())
            .collect::<Vec<u32>>()
    );
}

#[test]
fn neutral_development_is_bit_identical_and_preserves_hdr_alpha() {
    let input: Rgba32FImage =
        Rgba32FImage::from_raw(2, 1, vec![0.0, 0.25, 8.0, 0.3, -0.0, 0.5, 2.0, 1.0])
            .expect("fixture");
    let output: Rgba32FImage = Develop::develop(&input, &Adjustments::default());
    assert_eq!(output.as_raw(), input.as_raw());
    assert_eq!(output.dimensions(), (2, 1));
}

#[test]
fn exposure_is_ev_and_does_not_clamp_hdr() {
    let input: Rgba32FImage = solid(1, 1, [0.25, 0.5, 4.0], 0.7);
    let settings: Adjustments = Adjustments::from([
        2.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
    ]);
    let output: Rgba32FImage = Develop::develop(&input, &settings);
    close(output.get_pixel(0, 0)[0], 1.0, 1.0e-6);
    close(output.get_pixel(0, 0)[1], 2.0, 1.0e-6);
    close(output.get_pixel(0, 0)[2], 16.0, 1.0e-6);
    assert_eq!(output.get_pixel(0, 0)[3], input.get_pixel(0, 0)[3]);
}

#[test]
fn contrast_pivots_around_scene_gray() {
    let input: Rgba32FImage = Rgba32FImage::from_raw(
        3,
        1,
        vec![
            0.045, 0.045, 0.045, 1.0, 0.18, 0.18, 0.18, 1.0, 0.72, 0.72, 0.72, 1.0,
        ],
    )
    .expect("fixture");
    let bright: Adjustments = Adjustments::from([
        0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
    ]);
    let dark: Adjustments = Adjustments::from([
        0.0, -1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
    ]);
    let high: Rgba32FImage = Develop::develop(&input, &bright);
    let low: Rgba32FImage = Develop::develop(&input, &dark);
    close(high.get_pixel(0, 0)[0], 0.01125, 1.0e-6);
    close(high.get_pixel(1, 0)[0], 0.18, 1.0e-6);
    close(high.get_pixel(2, 0)[0], 2.88, 1.0e-5);
    close(low.get_pixel(0, 0)[0], 0.09, 1.0e-6);
    close(low.get_pixel(1, 0)[0], 0.18, 1.0e-6);
    close(low.get_pixel(2, 0)[0], 0.36, 1.0e-6);
}

#[test]
fn saturation_preserves_luminance_and_vibrance_leaves_gray_neutral() {
    let red: Rgba32FImage = solid(1, 1, [1.0, 0.0, 0.0], 1.0);
    let settings: Adjustments = Adjustments::from([
        0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
    ]);
    let gray: Rgba32FImage = Develop::develop(&red, &settings);
    for channel in 0..3 {
        close(gray.get_pixel(0, 0)[channel], 0.2126, 1.0e-6);
    }
    let neutral: Rgba32FImage = solid(1, 1, [0.18, 0.18, 0.18], 1.0);
    let vibrant: Rgba32FImage = Develop::develop(
        &neutral,
        &Adjustments::from([
            0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
        ]),
    );
    close(vibrant.get_pixel(0, 0)[0], 0.18, 1.0e-6);
}

#[test]
fn white_balance_is_warm_for_positive_temperature() {
    let input: Rgba32FImage = solid(1, 1, [0.18, 0.18, 0.18], 1.0);
    let output: Rgba32FImage = Develop::develop(
        &input,
        &Adjustments::from([
            0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
        ]),
    );
    assert!(output.get_pixel(0, 0)[0] > input.get_pixel(0, 0)[0]);
    assert!(output.get_pixel(0, 0)[2] < input.get_pixel(0, 0)[2]);
    close(output.get_pixel(0, 0)[1], 0.18, 1.0e-6);
}

#[test]
fn tonal_sliders_preserve_black_and_target_their_tones() {
    let black: Rgba32FImage = solid(1, 1, [0.0, 0.0, 0.0], 1.0);
    let lifted: Rgba32FImage = Develop::develop(
        &black,
        &Adjustments::from([
            0.0, 0.0, 0.0, 1.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
        ]),
    );
    close(lifted.get_pixel(0, 0)[0], 0.18, 1.0e-6);
    let dark: Rgba32FImage = solid(1, 1, [0.01, 0.01, 0.01], 1.0);
    let bright: Rgba32FImage = solid(1, 1, [2.0, 2.0, 2.0], 1.0);
    let shadows: Rgba32FImage = Develop::develop(
        &dark,
        &Adjustments::from([
            0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
        ]),
    );
    assert!(shadows.get_pixel(0, 0)[0] > dark.get_pixel(0, 0)[0]);
    let recovered: Rgba32FImage = Develop::develop(
        &bright,
        &Adjustments::from([
            0.0, 0.0, -1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
        ]),
    );
    assert!(recovered.get_pixel(0, 0)[0] < bright.get_pixel(0, 0)[0]);
    assert!(recovered.get_pixel(0, 0)[0] > 0.0);
}

#[test]
fn vignette_and_gradient_darken_edges_without_touching_alpha() {
    let input: Rgba32FImage = solid(3, 3, [0.5, 0.5, 0.5], 0.25);
    let vignetted: Rgba32FImage = Develop::develop(
        &input,
        &Adjustments::from([
            0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0,
        ]),
    );
    close(vignetted.get_pixel(1, 1)[0], 0.5, 1.0e-6);
    assert!(vignetted.get_pixel(0, 0)[0] < 0.5);
    assert_eq!(vignetted.get_pixel(0, 0)[3], 0.25);
    let strip: Rgba32FImage = solid(1, 2, [0.5, 0.5, 0.5], 1.0);
    let gradient: Rgba32FImage = Develop::develop(
        &strip,
        &Adjustments::from([
            0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0,
        ]),
    );
    assert!(gradient.get_pixel(0, 0)[0] < gradient.get_pixel(0, 1)[0]);
}

#[test]
fn local_operations_are_finite_on_small_images_and_affect_impulses() {
    let impulse: Rgba32FImage = Rgba32FImage::from_raw(
        3,
        3,
        vec![
            0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 1.0,
            1.0, 1.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0,
            0.0, 1.0,
        ],
    )
    .expect("fixture");
    let sharpened: Rgba32FImage = Develop::develop(
        &impulse,
        &Adjustments::from([
            0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0,
        ]),
    );
    let denoised: Rgba32FImage = Develop::develop(
        &impulse,
        &Adjustments::from([
            0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0,
        ]),
    );
    let clarified: Rgba32FImage = Develop::develop(
        &impulse,
        &Adjustments::from([
            0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
        ]),
    );
    assert!(sharpened.get_pixel(1, 1)[0] > 1.0);
    assert!(denoised.get_pixel(1, 1)[0] < 1.0);
    assert!(clarified.get_pixel(1, 1)[0] > 1.0);
    let tiny: Rgba32FImage = solid(1, 1, [0.2, 0.2, 0.2], 0.0);
    let all: Adjustments = Adjustments::from([
        0.0, 0.2, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.2, 0.5, 0.5, 0.5, 0.5, 0.5, 0.5,
    ]);
    let result: Rgba32FImage = Develop::develop(&tiny, &all);
    assert!(result.as_raw().iter().all(|value: &f32| value.is_finite()));
}

#[test]
fn stretch_preserves_zero_and_white_and_leaves_hdr_above_one() {
    let input: Rgba32FImage = Rgba32FImage::from_raw(
        3,
        1,
        vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0, 1.0, 4.0, 4.0, 4.0, 1.0],
    )
    .expect("fixture");
    let output: Rgba32FImage = Develop::develop(
        &input,
        &Adjustments::from([
            0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0,
        ]),
    );
    close(output.get_pixel(0, 0)[0], 0.0, 1.0e-6);
    close(output.get_pixel(1, 0)[0], 1.0, 1.0e-5);
    assert!(output.get_pixel(2, 0)[0] > 1.0);
}

#[test]
fn extreme_hdr_does_not_overflow_to_infinity() {
    let input: Rgba32FImage = solid(1, 1, [f32::MAX, f32::MAX, f32::MAX], 1.0);
    let output: Rgba32FImage = Develop::develop(
        &input,
        &Adjustments::from([
            1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
        ]),
    );
    assert!(
        output.as_raw()[..3]
            .iter()
            .all(|value: &f32| value.is_finite())
    );
}

#[test]
fn out_of_range_and_nonfinite_settings_are_bounded() {
    let input: Rgba32FImage =
        Rgba32FImage::from_raw(1, 1, vec![f32::NAN, -1.0, 3.0, f32::NAN]).expect("fixture");
    let settings: Adjustments = Adjustments::from([
        f32::NAN,
        f32::NAN,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        100.0,
        0.0,
        0.0,
        0.0,
        -100.0,
        0.0,
        0.0,
        0.0,
        100.0,
    ]);
    let output: Rgba32FImage = Develop::develop(&input, &settings);
    assert!(
        output.as_raw()[..3]
            .iter()
            .all(|value: &f32| value.is_finite() && *value >= 0.0)
    );
    assert!(output.get_pixel(0, 0)[3].is_nan());
    assert_eq!(
        Develop::develop(&Rgba32FImage::new(0, 0), &settings).dimensions(),
        (0, 0)
    );
}
