use super::*;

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
