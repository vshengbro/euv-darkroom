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
