use super::*;

#[test]
fn periodic_mono_fast_path_preserves_a_single_channels_distinct_endpoints() {
    let mut input: Rgba32FImage = Rgba32FImage::from_fn(512, 256, |x: u32, y: u32| {
        let mono: f32 = 1000.0 + (x % 2) as f32;
        let blue: f32 = if y >= 240 { 1004.0 } else { mono };
        Rgba([mono, mono, blue, 1.0])
    });
    let output: Rgba32FImage = Develop::auto_levels(&input);
    assert_eq!(output.get_pixel(1, 2).0, [1.0, 1.0, 0.25, 1.0]);
    assert_eq!(output.get_pixel(0, 255).0, [0.0, 0.0, 1.0, 1.0]);
    assert!(Develop::stretch_display(&mut input, true));
    assert_eq!(input, output);
}

#[test]
fn level_endpoints_follow_quantile_blocks_at_the_sample_budget_boundary() {
    for width in [65_535_u32, 65_536, 65_537, 131_071, 131_072, 131_073] {
        let input: Rgba32FImage = Rgba32FImage::from_fn(width, 1, |x: u32, _y: u32| {
            let v: f32 = x as f32;
            Rgba([v, v, v, 1.0])
        });
        let result: Rgba32FImage = Develop::auto_levels(&input);
        let size: u32 = width.div_ceil(65_536);
        let blocks: u32 = width.div_ceil(size);
        let tail: u32 = blocks / 1000;
        let first: u32 = tail * size;
        let last: u32 = (blocks - 1 - tail) * size;
        assert_eq!(result.get_pixel(first, 0)[0], 0.0);
        assert!(result.get_pixel(first + size, 0)[0] > 0.0);
        assert!(result.get_pixel(last - 1, 0)[0] < 1.0);
        assert!(result.get_pixel(last + size - 1, 0)[0] >= 1.0);
    }
}

#[test]
fn periodic_levels_measure_both_phases_in_landscape_and_portrait() {
    for (width, height) in [(512_u32, 256_u32), (1, 131_072), (131_072, 1)] {
        let mut input: Rgba32FImage = Rgba32FImage::from_fn(width, height, |x: u32, y: u32| {
            let value: f32 = if (y * width + x).is_multiple_of(2) {
                1000.0
            } else {
                2000.0
            };
            Rgba([value, value, value, 1.0])
        });
        let output: Rgba32FImage = Develop::auto_levels(&input);
        assert_eq!(output.get_pixel(0, 0).0, [0.0, 0.0, 0.0, 1.0]);
        assert_eq!(output.get_pixel(width - 1, height - 1).0, [1.0; 4]);
        assert!(Develop::stretch_display(&mut input, false));
        assert_eq!(output, input);
    }
}

#[test]
fn auto_levels_retains_robust_tail_clipping() {
    let mut input: Rgba32FImage = Rgba32FImage::new(2_000, 1);
    for index in 0..2_000 {
        let value: f32 = index as f32;
        input.put_pixel(index, 0, Rgba([value, value, value, 1.0]));
    }
    let output: Rgba32FImage = Develop::auto_levels(&input);
    close(output.get_pixel(0, 0)[0], 0.0, 1.0e-6);
    close(output.get_pixel(1, 0)[0], 0.0, 1.0e-6);
    close(output.get_pixel(1_997, 0)[0], 1.0, 1.0e-6);
    assert!(output.get_pixel(1_998, 0)[0] > 1.0);
}

#[test]
fn auto_levels_stretches_robust_black_and_white_points() {
    let input: Rgba32FImage = Rgba32FImage::from_raw(
        3,
        1,
        vec![0.2, 0.2, 0.2, 0.25, 0.6, 0.6, 0.6, 0.5, 1.0, 1.0, 1.0, 1.0],
    )
    .expect("fixture");
    let output: Rgba32FImage = Develop::auto_levels(&input);
    close(output.get_pixel(0, 0)[0], 0.0, 1.0e-6);
    close(output.get_pixel(1, 0)[0], 0.5, 1.0e-6);
    close(output.get_pixel(2, 0)[0], 1.0, 1.0e-6);
    assert_eq!(output.get_pixel(0, 0)[3], 0.25);
}

#[test]
fn auto_levels_handles_constant_empty_and_hdr_images() {
    let constant: Rgba32FImage = solid(2, 2, [0.4, 0.4, 0.4], 0.0);
    assert_eq!(Develop::auto_levels(&constant).as_raw(), constant.as_raw());
    let empty: Rgba32FImage = Rgba32FImage::new(0, 0);
    assert_eq!(Develop::auto_levels(&empty).dimensions(), (0, 0));
    let hdr: Rgba32FImage = Rgba32FImage::from_raw(
        3,
        1,
        vec![1.0, 1.0, 1.0, 1.0, 2.0, 2.0, 2.0, 1.0, 4.0, 4.0, 4.0, 1.0],
    )
    .expect("fixture");
    let normalized: Rgba32FImage = Develop::auto_levels(&hdr);
    close(normalized.get_pixel(0, 0)[0], 0.0, 1.0e-6);
    close(normalized.get_pixel(1, 0)[0], 1.0 / 3.0, 1.0e-6);
    close(normalized.get_pixel(2, 0)[0], 1.0, 1.0e-6);
}

#[test]
fn remove_gradient_extracts_horizontal_sky_and_preserves_stars() {
    let mut gradient: Rgba32FImage = Rgba32FImage::new(5, 3);
    for row in 0..3 {
        for column in 0..5 {
            let value: f32 = 0.1 + column as f32 * 0.1;
            gradient.put_pixel(column, row, Rgba([value, value, value, 0.75]));
        }
    }
    let cleaned: Rgba32FImage = Develop::remove_gradient(&gradient);
    let maximum: f32 = cleaned
        .as_raw()
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|pixel: &[f32; 4]| pixel[..3].iter().copied())
        .fold(0.0_f32, f32::max);
    assert!(maximum < 1.0e-6, "maximum residual {maximum}");
    assert_eq!(cleaned.get_pixel(0, 0)[3], 0.75);
    let mut stars: Rgba32FImage = Rgba32FImage::from_pixel(5, 5, Rgba([0.2, 0.2, 0.2, 1.0]));
    stars.put_pixel(2, 2, Rgba([1.0, 1.0, 1.0, 1.0]));
    let extracted: Rgba32FImage = Develop::remove_gradient(&stars);
    close(extracted.get_pixel(2, 2)[0], 0.8, 1.0e-6);
    close(extracted.get_pixel(0, 0)[0], 0.0, 1.0e-6);
}

#[test]
fn remove_gradient_handles_small_images() {
    let single: Rgba32FImage = solid(1, 1, [0.3, 0.3, 0.3], 0.5);
    let output: Rgba32FImage = Develop::remove_gradient(&single);
    close(output.get_pixel(0, 0)[0], 0.0, 1.0e-6);
    assert_eq!(output.get_pixel(0, 0)[3], 0.5);
    assert_eq!(
        Develop::remove_gradient(&Rgba32FImage::new(0, 0)).dimensions(),
        (0, 0)
    );
}
