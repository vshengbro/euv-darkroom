use super::*;

fn image(pixels: Vec<[f32; 4]>) -> Rgba32FImage {
    Rgba32FImage::from_raw(
        pixels.len() as u32,
        1,
        pixels.into_iter().flatten().collect(),
    )
    .unwrap()
}

#[test]
fn luminosity_uses_raw_active_layer_and_preserves_shared_state() {
    let mut doc: Document = Document::new(image(vec![
        [-1.0, -1.0, -1.0, 1.0],
        [0.5, 0.5, 0.5, 0.25],
        [1.0, 1.0, 1.0, 1.0],
        [50.0, 50.0, 50.0, 0.0],
    ]))
    .unwrap();
    doc.edit(Edit::LayerMask).unwrap();
    doc.edit(Edit::ReverseMask).unwrap();
    let image_pointer: *const f32 = doc.active_image().as_raw().as_ptr();
    let mask_pointer: *const f32 = doc.layers()[0].mask().unwrap().as_ptr();
    doc.edit(Edit::Curves([[0.1, 0.2, 0.3, 0.4, 0.5]; 4]))
        .unwrap();
    doc.edit(Edit::Opacity(0.0)).unwrap();
    doc.edit(Edit::Toggle).unwrap();
    doc.edit(Edit::Luminosity(0.74, 0.76, 0.0, false)).unwrap();
    assert_eq!(doc.selection(), Some(&[0.0, 1.0, 0.0, 0.0][..]));
    assert_eq!(doc.active_image().as_raw().as_ptr(), image_pointer);
    assert_eq!(doc.layers()[0].mask().unwrap().as_ptr(), mask_pointer);
    assert_eq!(doc.layers()[0].mask(), Some(&[0.0; 4][..]));
    assert!(!doc.layers()[0].get_visible());
    assert_eq!(doc.layers()[0].get_opacity(), 0.0);
    assert_eq!(doc.active_image().get_pixel(1, 0).0, [0.5, 0.5, 0.5, 0.25]);
    let selection_pointer: *const f32 = doc.selection().unwrap().as_ptr();
    assert!(doc.undo());
    assert_eq!(doc.selection(), None);
    assert_eq!(doc.active_image().as_raw().as_ptr(), image_pointer);
    assert_eq!(doc.layers()[0].mask().unwrap().as_ptr(), mask_pointer);
    assert!(doc.redo());
    assert_eq!(doc.selection().unwrap().as_ptr(), selection_pointer);
    let decoded: Document = Document::decode(&doc.encode().unwrap()).unwrap();
    assert_eq!(decoded.selection(), Some(&[0.0, 1.0, 0.0, 0.0][..]));
    assert_eq!(decoded.active_image(), doc.active_image());
    assert_eq!(decoded.layers()[0].mask(), Some(&[0.0; 4][..]));
    assert!(!decoded.layers()[0].get_visible());
    assert_eq!(decoded.layers()[0].get_opacity(), 0.0);
}

#[test]
fn luminosity_large_sparse_image_uses_every_visible_sample_and_final_pixel() {
    let count: usize = 131_073;
    let mut pixels: Vec<f32> = vec![0.0; count * 4];
    pixels[3] = 1.0;
    let middle: usize = 65_536;
    pixels[middle * 4..middle * 4 + 4].copy_from_slice(&[0.5, 0.5, 0.5, 1.0]);
    let last: usize = count - 1;
    pixels[last * 4..last * 4 + 4].copy_from_slice(&[2.0, 2.0, 2.0, 1.0]);
    let mut doc: Document =
        Document::new(Rgba32FImage::from_raw(count as u32, 1, pixels).unwrap()).unwrap();
    doc.edit(Edit::Luminosity(0.2, 0.3, 0.0, false)).unwrap();
    let selection: &[f32] = doc.selection().unwrap();
    assert_eq!(selection.len(), count);
    assert_eq!(selection[middle], 1.0);
    assert_eq!(selection[last], 0.0);
    assert_eq!(
        selection
            .iter()
            .filter(|value: &&f32| **value == 1.0)
            .count(),
        1
    );
}

#[test]
fn luminosity_soft_transition_is_inclusive_and_intersects_prior_coverage() {
    let mut doc: Document = Document::new(image(vec![
        [0.0, 0.0, 0.0, 1.0],
        [0.25, 0.25, 0.25, 1.0],
        [0.5, 0.5, 0.5, 1.0],
        [0.75, 0.75, 0.75, 1.0],
        [1.0, 1.0, 1.0, 1.0],
    ]))
    .unwrap();
    doc.edit(Edit::Luminosity(0.25, 0.75, 0.5, false)).unwrap();
    assert_eq!(doc.selection(), Some(&[0.5, 1.0, 1.0, 1.0, 0.5][..]));
    doc.edit(Edit::Rect(0, 0, 3, 1)).unwrap();
    doc.edit(Edit::Luminosity(0.25, 0.75, 0.5, true)).unwrap();
    assert_eq!(doc.selection(), Some(&[0.5, 1.0, 1.0, 0.0, 0.0][..]));
}

#[test]
fn luminosity_rounds_normalized_luminance_to_f32_before_exact_boundaries() {
    let above_one: f32 = f32::from_bits(1.0_f32.to_bits() + 1);
    let boundary: f32 = (f64::from(above_one) / 10.0) as f32;
    let mut doc: Document = Document::new(image(vec![
        [0.0, 0.0, 0.0, 1.0],
        [above_one, above_one, above_one, 1.0],
        [10.0, 10.0, 10.0, 1.0],
    ]))
    .unwrap();
    doc.edit(Edit::Luminosity(boundary, boundary, 0.0, false))
        .unwrap();
    assert_eq!(doc.selection(), Some(&[0.0, 1.0, 0.0][..]));
}

#[test]
fn luminosity_uses_order_statistics_and_full_range_only_for_identical_samples() {
    let mut pixels: Vec<[f32; 4]> = vec![[0.0, 0.0, 0.0, 1.0]; 2_000];
    pixels[0] = [-10.0, -10.0, -10.0, 1.0];
    pixels[1] = [100.0, 100.0, 100.0, 1.0];
    for pixel in &mut pixels[1_000..1_998] {
        *pixel = [1.0, 1.0, 1.0, 1.0];
    }
    pixels[1_998] = [0.5, 0.5, 0.5, 1.0];
    pixels[1_999] = [0.5, 0.5, 0.5, 1.0];
    let mut doc: Document = Document::new(image(pixels)).unwrap();
    doc.edit(Edit::Luminosity(0.49, 0.51, 0.0, false)).unwrap();
    let selection: &[f32] = doc.selection().unwrap();
    assert_eq!(selection.len(), 2_000);
    assert_eq!(selection[1_998], 1.0);
    assert_eq!(selection[1_999], 1.0);
    assert_eq!(
        selection
            .iter()
            .filter(|value: &&f32| **value == 1.0)
            .count(),
        2
    );
    doc.edit(Edit::Luminosity(0.6, 0.7, 0.0, false)).unwrap();
    assert_eq!(doc.selection(), Some(&vec![0.0; 2_000][..]));
}

#[test]
fn luminosity_identical_samples_are_relative_half_and_transparent_pixels_are_zero() {
    let mut doc: Document = Document::new(image(vec![
        [0.5, 0.5, 0.5, 1.0],
        [0.5, 0.5, 0.5, 0.25],
        [9.0, 9.0, 9.0, 0.0],
    ]))
    .unwrap();
    doc.edit(Edit::Luminosity(0.5, 0.5, 0.0, false)).unwrap();
    assert_eq!(doc.selection(), Some(&[1.0, 1.0, 0.0][..]));
}

#[test]
fn luminosity_without_visible_finite_pixels_is_atomic() {
    let mut doc: Document =
        Document::new(image(vec![[1.0, 2.0, 3.0, 0.0], [4.0, 5.0, 6.0, 0.0]])).unwrap();
    doc.edit(Edit::Rect(0, 0, 1, 1)).unwrap();
    let selection_pointer: *const f32 = doc.selection().unwrap().as_ptr();
    let image_pointer: *const f32 = doc.active_image().as_raw().as_ptr();
    let error: String = doc
        .edit(Edit::Luminosity(0.0, 1.0, 0.0, false))
        .unwrap_err();
    assert!(error.contains("no visible"));
    assert_eq!(doc.selection().unwrap().as_ptr(), selection_pointer);
    assert_eq!(doc.active_image().as_raw().as_ptr(), image_pointer);
    assert!(doc.undo());
    assert_eq!(doc.selection(), None);
    assert!(!doc.undo());
}

#[test]
fn luminosity_invalid_parameters_and_missing_intersection_are_atomic() {
    let mut doc: Document =
        Document::new(image(vec![[0.0, 0.0, 0.0, 1.0], [1.0, 1.0, 1.0, 1.0]])).unwrap();
    doc.edit(Edit::Rect(0, 0, 1, 1)).unwrap();
    doc.edit(Edit::LayerMask).unwrap();
    let selection_pointer: *const f32 = doc.selection().unwrap().as_ptr();
    let mask_pointer: *const f32 = doc.layers()[0].mask().unwrap().as_ptr();
    let image_pointer: *const f32 = doc.active_image().as_raw().as_ptr();
    let encoded: Vec<u8> = doc.encode().unwrap();
    let invalid: [(f32, f32, f32, bool); 8] = [
        (f32::NAN, 1.0, 0.0, false),
        (0.0, f32::INFINITY, 0.0, false),
        (-0.1, 1.0, 0.0, false),
        (0.0, 1.1, 0.0, false),
        (0.8, 0.2, 0.0, false),
        (0.0, 1.0, -0.1, false),
        (0.0, 1.0, 1.1, false),
        (0.0, 1.0, f32::NAN, false),
    ];
    for (low, high, transition, intersect) in invalid {
        assert!(
            doc.edit(Edit::Luminosity(low, high, transition, intersect))
                .is_err()
        );
        assert_eq!(doc.encode().unwrap(), encoded);
        assert_eq!(doc.selection().unwrap().as_ptr(), selection_pointer);
        assert_eq!(doc.layers()[0].mask().unwrap().as_ptr(), mask_pointer);
        assert_eq!(doc.active_image().as_raw().as_ptr(), image_pointer);
    }
    doc.edit(Edit::Deselect).unwrap();
    let encoded: Vec<u8> = doc.encode().unwrap();
    assert!(doc.edit(Edit::Luminosity(0.0, 1.0, 0.0, true)).is_err());
    assert_eq!(doc.selection(), None);
    assert_eq!(doc.encode().unwrap(), encoded);
}

fn mix64(mut value: u64) -> u64 {
    value = value.wrapping_add(0x9e37_79b9_7f4a_7c15);
    value = (value ^ (value >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    value ^ (value >> 31)
}

fn representative_bounds(values: &[f32]) -> (f64, f64) {
    let capacity: usize = 131_071;
    let mut samples: Vec<f64> = Vec::with_capacity(131_072);
    for (index, value) in values[..values.len() - 1].iter().enumerate() {
        if samples.len() < capacity {
            samples.push(f64::from(*value));
        } else {
            let slot: u64 = mix64(index as u64) % (index as u64 + 1);
            if slot < capacity as u64 {
                samples[slot as usize] = f64::from(*value);
            }
        }
    }
    samples.push(f64::from(values[values.len() - 1]));
    let rank: usize = (samples.len() - 1) / 1_000;
    let high_rank: usize = samples.len() - 1 - rank;
    samples.select_nth_unstable_by(rank, |a: &f64, b: &f64| a.total_cmp(b));
    let black: f64 = samples[rank];
    samples.select_nth_unstable_by(high_rank, |a: &f64, b: &f64| a.total_cmp(b));
    (black, samples[high_rank])
}

#[test]
fn luminosity_large_image_uses_deterministic_bounded_representative_sample() {
    let count: usize = 150_000;
    let values: Vec<f32> = (0..count)
        .map(|index: usize| ((index * 48_271) % 100_003) as f32 / 100_002.0)
        .collect();
    let (black, white) = representative_bounds(&values);
    let low: f32 = black as f32;
    let high: f32 = (black + 0.0001) as f32;
    let expected: Vec<f32> = values
        .iter()
        .map(|value: &f32| {
            let normalized: f32 =
                (((f64::from(*value) - black) / (white - black)) as f32).clamp(0.0, 1.0);
            f32::from((low..=high).contains(&normalized))
        })
        .collect();
    let source: Rgba32FImage = Rgba32FImage::from_fn(count as u32, 1, |x: u32, _: u32| {
        let value: f32 = values[x as usize];
        Rgba([value, value, value, 1.0])
    });
    let mut doc: Document = Document::new(source).unwrap();
    doc.edit(Edit::Luminosity(low, high, 0.0, false)).unwrap();
    assert_eq!(doc.selection(), Some(expected.as_slice()));
    let pointer: *const f32 = doc.selection().unwrap().as_ptr();
    doc.edit(Edit::Luminosity(low, high, 0.0, false)).unwrap();
    assert_eq!(doc.selection().unwrap().as_ptr(), pointer);
}
