use super::*;

#[test]
fn histogram_uses_display_srgb_bins_and_clips_only_for_counting() {
    let input: Rgba32FImage = Rgba32FImage::from_raw(
        3,
        1,
        vec![0.0, 0.5, 2.0, 0.1, 0.25, 1.0, 0.18, 1.0, 0.1, 0.2, 0.3, 0.0],
    )
    .expect("fixture");
    let bins: [[u32; 256]; 3] = Develop::histogram(&input);
    assert_eq!(bins[0][0], 1);
    assert_eq!(bins[0][89], 1);
    assert_eq!(bins[0][137], 1);
    assert_eq!(bins[1][124], 1);
    assert_eq!(bins[1][188], 1);
    assert_eq!(bins[2][118], 1);
    assert_eq!(bins[2][149], 1);
    assert_eq!(bins[2][255], 1);
    assert_eq!(
        bins.iter()
            .map(|channel: &[u32; 256]| channel.iter().sum::<u32>())
            .sum::<u32>(),
        9
    );
}

#[test]
fn empty_histogram_is_zero_and_negative_values_are_black() {
    let empty: Rgba32FImage = Rgba32FImage::new(0, 0);
    assert_eq!(Develop::histogram(&empty), [[0; 256]; 3]);
    let input: Rgba32FImage = solid(1, 1, [-1.0, f32::NAN, f32::INFINITY], 0.5);
    let bins: [[u32; 256]; 3] = Develop::histogram(&input);
    assert_eq!(bins[0][0], 1);
    assert_eq!(bins[1][0], 1);
    assert_eq!(bins[2][255], 1);
}

#[test]
fn megapixel_histogram_preserves_channel_counts_on_default_worker_stacks() {
    let image: Rgba32FImage = solid(1440, 960, [0.0, 1.0, 0.0], 1.0);
    let bins: [[u32; 256]; 3] = Develop::histogram(&image);
    assert_eq!(bins[0][0], 1_382_400);
    assert_eq!(bins[1][255], 1_382_400);
    assert_eq!(bins[2][0], 1_382_400);
}

#[test]
fn linear_range_counts_pixels_before_display_clamping_and_deduplicates_channels()
-> Result<(), String> {
    let image: Rgba32FImage = Rgba32FImage::from_raw(
        4,
        2,
        vec![
            0.0,
            1.0,
            0.5,
            1.0,
            -0.25,
            -0.1,
            1.75,
            0.125,
            2.0,
            1.25,
            1.0,
            1.0,
            2.0,
            -0.5,
            -0.25,
            0.0,
            1.0,
            0.25,
            0.0,
            1.0,
            1.0 + f32::EPSILON,
            0.5,
            -f32::EPSILON,
            1.0,
            -0.75,
            0.25,
            1.0,
            0.5,
            0.25,
            0.5,
            0.75,
            1.0,
        ],
    )
    .expect("fixture");
    let (bins, whole): ([[u32; 256]; 3], LinearRange) = Develop::visible_levels(&image, None)?;
    assert_eq!(bins, Develop::visible_histogram(&image));
    assert_eq!(bins[0][255], 3);
    assert_eq!(bins[2][0], 2);
    assert_eq!(whole.get_visible(), 7);
    assert_eq!(whole.get_below(), [2, 1, 1]);
    assert_eq!(whole.get_above(), [2, 1, 1]);
    assert_eq!((whole.get_shadows(), whole.get_highlights()), (3, 3));
    let weights: [f32; 8] = [1.0, 0.25, 0.0, 1.0, 0.0, 0.5, 0.0, 0.0];
    let (display, part): ([[u32; 256]; 3], LinearRange) =
        Develop::visible_levels(&image, Some(&weights))?;
    assert_eq!(display, bins);
    assert_eq!(part.get_visible(), 3);
    assert_eq!(part.get_below(), [1, 1, 1]);
    assert_eq!(part.get_above(), [1, 0, 1]);
    assert_eq!((part.get_shadows(), part.get_highlights()), (2, 2));
    Ok(())
}

#[test]
fn linear_range_excludes_nonfinite_samples_and_rejects_invalid_selection_weights()
-> Result<(), String> {
    let image: Rgba32FImage = Rgba32FImage::from_raw(
        3,
        2,
        vec![
            1.0,
            2.0,
            f32::NAN,
            1.0,
            0.0,
            -0.5,
            f32::INFINITY,
            1.0,
            4.0,
            -2.0,
            1.0,
            0.0,
            0.0,
            2.0,
            -3.0,
            f32::NAN,
            1.0,
            2.0,
            0.0,
            f32::INFINITY,
            -0.5,
            0.0,
            1.0,
            0.1,
        ],
    )
    .expect("finite control");
    let (bins, range): ([[u32; 256]; 3], LinearRange) = Develop::visible_levels(&image, None)?;
    assert_eq!(bins, Develop::visible_histogram(&image));
    assert_eq!(range.get_visible(), 1);
    assert_eq!((range.get_shadows(), range.get_highlights()), (1, 0));
    assert_eq!(
        Develop::visible_levels(&image, Some(&[0.0; 6]))?.1,
        LinearRange::default()
    );
    for invalid in [
        vec![1.0; 5],
        vec![1.0; 7],
        vec![1.0, 1.0, -0.1, 0.0, 0.0, 0.0],
        vec![f32::NAN; 6],
        vec![1.1; 6],
        vec![f32::INFINITY; 6],
    ] {
        assert_eq!(
            Develop::visible_levels(&image, Some(&invalid)),
            Err("invalid selection weights".to_owned()),
            "{invalid:?}"
        );
    }
    Ok(())
}

#[test]
fn range_masks_keep_the_last_partial_row_and_match_only_valid_visible_excursions()
-> Result<(), String> {
    let mut image: Rgba32FImage = solid(257, 129, [0.0, 1.0, 0.25], 1.0);
    let n: usize = 257 * 129;
    let mut lows: Vec<f32> = vec![0.0; n];
    let mut highs: Vec<f32> = vec![0.0; n];
    let mut weights: Vec<f32> = vec![0.0; n];
    for (i, rgba) in [
        (1, [1.0001, 0.5, 0.0, 1.0]),
        (16383, [1.0, -0.1, 1.0, 0.5]),
        (16384, [2.0, 0.5, -0.01, 0.1]),
        (16385, [2.0, -3.0, 0.5, 0.0]),
        (n - 2, [2.0, -1.0, f32::NAN, 1.0]),
        (n - 1, [1.0, 2.0, 3.0, 1.0]),
    ] {
        image.put_pixel((i % 257) as u32, (i / 257) as u32, Rgba(rgba));
    }
    lows[16383] = 1.0;
    lows[16384] = 1.0;
    highs[1] = 1.0;
    highs[16384] = 1.0;
    highs[n - 1] = 1.0;
    assert_eq!(Develop::range_mask(&image, RangeSide::Below), lows);
    assert_eq!(Develop::range_mask(&image, RangeSide::Above), highs);
    weights[16384] = 0.375;
    weights[n - 1] = 1.0;
    let (bins, range): ([[u32; 256]; 3], LinearRange) =
        Develop::visible_levels(&image, Some(&weights))?;
    assert_eq!(bins, Develop::visible_histogram(&image));
    assert_eq!(range.get_visible(), 2);
    assert_eq!(range.get_below(), [0, 0, 1]);
    assert_eq!(range.get_above(), [1, 1, 1]);
    assert_eq!((range.get_highlights(), range.get_shadows()), (2, 1));
    Ok(())
}

#[test]
fn range_marks_ignore_transparent_or_invalid_channels_and_distinguish_both_directions() {
    for (pixel, expected) in [
        ([1.0, 0.0, -0.0, 1.0], [false, false]),
        ([-0.00001, 0.0, 1.0, 0.01], [true, false]),
        ([0.0, 1.00001, 0.4, 1.0], [false, true]),
        ([4.0, 2.0, -1.0, 0.25], [true, true]),
        ([4.0, 2.0, -1.0, 0.0], [false, false]),
        ([4.0, f32::NAN, -1.0, 1.0], [false, false]),
        ([f32::INFINITY, 2.0, -1.0, 1.0], [false, false]),
        ([-0.1, 2.0, 0.0, f32::INFINITY], [false, false]),
    ] {
        assert_eq!(LinearRange::excursions(pixel), expected, "{pixel:?}");
    }
}
