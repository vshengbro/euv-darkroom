use super::*;

fn source(pixels: Vec<[f32; 4]>) -> Rgba32FImage {
    Rgba32FImage::from_raw(
        pixels.len() as u32,
        1,
        pixels.into_iter().flatten().collect(),
    )
    .unwrap()
}

#[test]
fn filter_without_selection_reuses_owned_image_and_matches_replace() {
    let original: Rgba32FImage = source(vec![[0.0, 0.0, 0.0, 1.0], [0.2, 0.4, 0.6, 0.5]]);
    let incoming: Rgba32FImage = source(vec![[1.0, 0.5, 0.25, 0.25], [0.8, 0.6, 0.4, 0.75]]);
    let expected: Rgba32FImage = incoming.clone();
    let pointer: *const f32 = incoming.as_raw().as_ptr();
    let mut doc: Document = Document::new(original.clone()).unwrap();
    let original_pointer: *const f32 = doc.active_image().as_raw().as_ptr();
    doc.edit(Edit::Filter(incoming)).unwrap();
    assert_eq!(doc.active_image(), &expected);
    assert_eq!(doc.active_image().as_raw().as_ptr(), pointer);
    let mut replaced: Document = Document::new(original).unwrap();
    replaced.edit(Edit::Replace(expected)).unwrap();
    assert_eq!(doc.active_image(), replaced.active_image());
    assert!(doc.undo());
    assert_eq!(doc.active_image().as_raw().as_ptr(), original_pointer);
    assert!(doc.redo());
    assert_eq!(doc.active_image().as_raw().as_ptr(), pointer);
}

#[test]
fn filter_with_selection_preserves_alpha_endpoints_and_hidden_rgb() {
    let original: Rgba32FImage = source(vec![
        [0.0, 0.0, 0.0, 1.0],
        [0.2, 0.4, 0.6, 0.5],
        [7.0, 8.0, 9.0, 0.0],
        [1.0, 2.0, 3.0, 1.0],
    ]);
    let incoming: Rgba32FImage = source(vec![
        [1.0, 1.0, 1.0, 1.0],
        [0.4, 0.8, 1.2, 0.25],
        [70.0, 80.0, 90.0, 1.0],
        [9.0, 9.0, 9.0, 0.0],
    ]);
    let pointer: *const f32 = incoming.as_raw().as_ptr();
    let mut doc: Document = Document::new(original.clone()).unwrap();
    let original_pointer: *const f32 = doc.active_image().as_raw().as_ptr();
    doc.edit(Edit::Rect(0, 0, 3, 1)).unwrap();
    doc.edit(Edit::Filter(incoming)).unwrap();
    assert_eq!(doc.active_image().as_raw().as_ptr(), pointer);
    assert_eq!(
        doc.active_image(),
        &source(vec![
            [1.0, 1.0, 1.0, 1.0],
            [0.4, 0.8, 1.2, 0.5],
            [7.0, 8.0, 9.0, 0.0],
            [1.0, 2.0, 3.0, 1.0],
        ])
    );
    assert!(doc.undo());
    assert_eq!(doc.active_image().as_raw().as_ptr(), original_pointer);
    assert!(doc.redo());
    assert_eq!(doc.active_image().as_raw().as_ptr(), pointer);
    let decoded: Document = Document::decode(&doc.encode().unwrap()).unwrap();
    assert_eq!(decoded.active_image(), doc.active_image());
}

#[test]
fn filter_interpolates_fractional_selection_in_f64_and_identity_is_exact() {
    let original: Rgba32FImage = source(vec![
        [0.0, 0.0, 0.0, 1.0],
        [1.0, 1.0, 1.0, 1.0],
        [2.0, 2.0, 2.0, 1.0],
        [f32::MAX, f32::MAX, f32::MAX, 1.0],
    ]);
    let filtered: Rgba32FImage = source(vec![
        [1.0, 1.0, 1.0, 0.2],
        [3.0, 3.0, 3.0, 0.4],
        [4.0, 4.0, 4.0, 0.6],
        [-f32::MAX, -f32::MAX, -f32::MAX, 0.8],
    ]);
    let mut doc: Document = Document::new(original.clone()).unwrap();
    doc.edit(Edit::Ellipse(0, 0, 4, 1)).unwrap();
    let selection: Vec<f32> = doc.selection().unwrap().to_vec();
    assert!(
        selection
            .iter()
            .any(|value: &f32| *value > 0.0 && *value < 1.0)
    );
    let expected: Vec<f32> = original
        .as_raw()
        .as_chunks::<4>()
        .0
        .iter()
        .zip(filtered.as_raw().as_chunks::<4>().0.iter())
        .zip(selection.iter())
        .flat_map(|((before, after), mask): ((&[f32; 4], &[f32; 4]), &f32)| {
            let mut pixel: [f32; 4] = *before;
            for channel in 0..3 {
                pixel[channel] = (f64::from(before[channel])
                    + (f64::from(after[channel]) - f64::from(before[channel])) * f64::from(*mask))
                    as f32;
            }
            pixel
        })
        .collect();
    doc.edit(Edit::Filter(filtered)).unwrap();
    assert_eq!(doc.active_image().as_raw(), expected.as_slice());
    let mut identity: Document = Document::new(original.clone()).unwrap();
    identity.edit(Edit::Ellipse(0, 0, 4, 1)).unwrap();
    identity.edit(Edit::Filter(original)).unwrap();
    assert_eq!(
        identity.active_image(),
        &source(vec![
            [0.0, 0.0, 0.0, 1.0],
            [1.0, 1.0, 1.0, 1.0],
            [2.0, 2.0, 2.0, 1.0],
            [f32::MAX, f32::MAX, f32::MAX, 1.0],
        ])
    );
}

#[test]
fn filter_invalid_images_are_atomic() {
    let mut doc: Document = Document::new(source(vec![[0.0, 0.0, 0.0, 1.0]])).unwrap();
    let pointer: *const f32 = doc.active_image().as_raw().as_ptr();
    let encoded: Vec<u8> = doc.encode().unwrap();
    assert!(doc.edit(Edit::Filter(Rgba32FImage::new(2, 1))).is_err());
    let invalid: Rgba32FImage =
        Rgba32FImage::from_raw(1, 1, vec![f32::NAN, 0.0, 0.0, 1.0]).unwrap();
    assert!(doc.edit(Edit::Filter(invalid)).is_err());
    assert_eq!(doc.active_image().as_raw().as_ptr(), pointer);
    assert_eq!(doc.encode().unwrap(), encoded);
    assert!(!doc.undo());
    assert!(!doc.redo());
}

#[test]
fn replace_keeps_source_over_alpha_contract() {
    let mut doc: Document = Document::new(source(vec![[0.0, 0.0, 0.0, 0.5]])).unwrap();
    doc.edit(Edit::Rect(0, 0, 1, 1)).unwrap();
    doc.edit(Edit::Replace(source(vec![[1.0, 1.0, 1.0, 0.5]])))
        .unwrap();
    let pixel: [f32; 4] = doc.active_image().get_pixel(0, 0).0;
    assert_eq!(pixel[3], 0.75);
    assert!((pixel[0] - 2.0 / 3.0).abs() < 1e-6);
    assert_eq!(pixel[1], pixel[0]);
    assert_eq!(pixel[2], pixel[0]);
}
