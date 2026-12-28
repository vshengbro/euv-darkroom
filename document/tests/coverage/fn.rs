use super::*;

fn source() -> Rgba32FImage {
    Rgba32FImage::from_raw(
        3,
        2,
        vec![
            -0.5, 0.25, 1.5, 0.0, 0.1, 0.2, 0.3, 0.25, 0.4, 0.5, 0.6, 0.5, 0.7, 0.8, 0.9, 0.75,
            1.0, 1.25, -1.0, 1.0, 2.0, 3.0, 4.0, 0.125,
        ],
    )
    .unwrap()
}

#[test]
fn coverage_installs_owned_row_major_planes_and_distinguishes_zero_from_deselect() {
    let mut doc: Document = Document::new(source()).unwrap();
    doc.edit(Edit::Add("Top".into(), source())).unwrap();
    doc.edit(Edit::LayerMask).unwrap();
    doc.edit(Edit::Rect(0, 0, 1, 1)).unwrap();
    let image_pointers: Vec<*const f32> = doc
        .images()
        .into_iter()
        .map(|image: &Rgba32FImage| image.as_raw().as_ptr())
        .collect();
    let image_bytes: Vec<Vec<f32>> = doc
        .images()
        .into_iter()
        .map(|image: &Rgba32FImage| image.as_raw().to_vec())
        .collect();
    let mask_pointer: *const f32 = doc.layers()[1].mask().unwrap().as_ptr();
    let plane: Vec<f32> = vec![0.0, 0.25, 0.5, 0.75, 1.0, 0.125];
    doc.edit(Edit::Coverage(plane.clone(), false)).unwrap();
    assert_eq!(doc.selection(), Some(plane.as_slice()));
    assert_eq!(
        doc.images()
            .into_iter()
            .map(|image: &Rgba32FImage| image.as_raw().as_ptr())
            .collect::<Vec<_>>(),
        image_pointers
    );
    assert_eq!(
        doc.images()
            .into_iter()
            .map(|image: &Rgba32FImage| image.as_raw().to_vec())
            .collect::<Vec<_>>(),
        image_bytes
    );
    assert_eq!(doc.layers()[1].mask().unwrap().as_ptr(), mask_pointer);
    doc.edit(Edit::Coverage(vec![0.0; 6], false)).unwrap();
    assert_eq!(doc.selection(), Some(&[0.0; 6][..]));
    doc.edit(Edit::Deselect).unwrap();
    assert_eq!(doc.selection(), None);
}

#[test]
fn coverage_rejects_invalid_dimensions_and_values_without_changing_state_or_redo() {
    let mut doc: Document = Document::new(source()).unwrap();
    let first: Vec<f32> = vec![0.0, 0.25, 0.5, 0.75, 1.0, 0.125];
    doc.edit(Edit::Coverage(first.clone(), false)).unwrap();
    doc.edit(Edit::Coverage(vec![1.0; 6], false)).unwrap();
    assert!(doc.undo());
    let selection_pointer: *const f32 = doc.selection().unwrap().as_ptr();
    let image_pointer: *const f32 = doc.active_image().as_raw().as_ptr();
    let encoded: Vec<u8> = doc.encode().unwrap();
    let invalid: Vec<Vec<f32>> = vec![
        vec![],
        vec![0.0; 5],
        vec![0.0; 7],
        vec![0.0, 0.0, f32::NAN, 0.0, 0.0, 0.0],
        vec![0.0, 0.0, f32::INFINITY, 0.0, 0.0, 0.0],
        vec![0.0, 0.0, f32::NEG_INFINITY, 0.0, 0.0, 0.0],
        vec![0.0, 0.0, -0.01, 0.0, 0.0, 0.0],
        vec![0.0, 0.0, 1.01, 0.0, 0.0, 0.0],
    ];
    for plane in invalid {
        for intersect in [false, true] {
            assert!(doc.edit(Edit::Coverage(plane.clone(), intersect)).is_err());
            assert_eq!(doc.encode().unwrap(), encoded);
            assert_eq!(doc.selection(), Some(first.as_slice()));
            assert_eq!(doc.selection().unwrap().as_ptr(), selection_pointer);
            assert_eq!(doc.active_image().as_raw().as_ptr(), image_pointer);
            assert!(doc.redo());
            assert_eq!(doc.selection(), Some(&[1.0; 6][..]));
            assert!(doc.undo());
            assert_eq!(doc.selection().unwrap().as_ptr(), selection_pointer);
        }
    }
    assert!(doc.undo());
    assert_eq!(doc.selection(), None);
    assert!(!doc.undo());
}

#[test]
fn coverage_intersection_multiplies_fractional_row_major_weights_reproducibly() {
    let prior: Vec<f32> = vec![1.0, 0.25, 0.5, 0.75, 0.0, 1.0];
    let plane: Vec<f32> = vec![0.5, 0.5, 0.25, 0.5, 1.0, 0.125];
    let expected: Vec<f32> = vec![0.5, 0.125, 0.125, 0.375, 0.0, 0.125];
    for _ in 0..2 {
        let mut doc: Document = Document::new(source()).unwrap();
        let image_pointer: *const f32 = doc.active_image().as_raw().as_ptr();
        doc.edit(Edit::Coverage(prior.clone(), false)).unwrap();
        doc.edit(Edit::Coverage(plane.clone(), true)).unwrap();
        assert_eq!(doc.selection(), Some(expected.as_slice()));
        assert_eq!(doc.active_image().as_raw().as_ptr(), image_pointer);
        let selection_pointer: *const f32 = doc.selection().unwrap().as_ptr();
        assert!(doc.undo());
        assert_eq!(doc.selection(), Some(prior.as_slice()));
        assert!(doc.redo());
        assert_eq!(doc.selection(), Some(expected.as_slice()));
        assert_eq!(doc.selection().unwrap().as_ptr(), selection_pointer);
    }
}

#[test]
fn coverage_intersection_without_selection_is_atomic_and_preserves_redo() {
    let mut doc: Document = Document::new(source()).unwrap();
    let plane: Vec<f32> = vec![0.0, 0.25, 0.5, 0.75, 1.0, 0.125];
    doc.edit(Edit::Coverage(plane.clone(), false)).unwrap();
    let selection_pointer: *const f32 = doc.selection().unwrap().as_ptr();
    assert!(doc.undo());
    let image_pointer: *const f32 = doc.active_image().as_raw().as_ptr();
    let encoded: Vec<u8> = doc.encode().unwrap();
    assert!(doc.edit(Edit::Coverage(plane.clone(), true)).is_err());
    assert_eq!(doc.selection(), None);
    assert_eq!(doc.active_image().as_raw().as_ptr(), image_pointer);
    assert_eq!(doc.encode().unwrap(), encoded);
    assert!(doc.redo());
    assert_eq!(doc.selection(), Some(plane.as_slice()));
    assert_eq!(doc.selection().unwrap().as_ptr(), selection_pointer);
    assert!(doc.undo());
    assert_eq!(doc.selection(), None);
}

#[test]
fn coverage_noop_preserves_the_exact_selection_snapshot_for_redo() {
    let mut doc: Document = Document::new(source()).unwrap();
    let plane: Vec<f32> = vec![0.0, 0.1, 0.2, 0.3, 0.4, 1.0];
    doc.edit(Edit::Coverage(plane.clone(), false)).unwrap();
    let selection_pointer: *const f32 = doc.selection().unwrap().as_ptr();
    doc.edit(Edit::Coverage(plane.clone(), false)).unwrap();
    doc.edit(Edit::Coverage(vec![1.0; 6], true)).unwrap();
    assert_eq!(doc.selection(), Some(plane.as_slice()));
    assert_eq!(doc.selection().unwrap().as_ptr(), selection_pointer);
    assert!(!doc.redo());
    assert!(doc.undo());
    assert_eq!(doc.selection(), None);
    assert!(doc.redo());
    assert_eq!(doc.selection(), Some(plane.as_slice()));
    assert_eq!(doc.selection().unwrap().as_ptr(), selection_pointer);
}

#[test]
fn coverage_fractional_plane_round_trips_without_losing_bits() {
    let mut doc: Document = Document::new(source()).unwrap();
    let plane: Vec<f32> = vec![0.0, 0.1, 0.2, 0.3, 0.4, 1.0];
    doc.edit(Edit::Coverage(plane.clone(), false)).unwrap();
    let encoded: Vec<u8> = doc.encode().unwrap();
    let decoded: Document = Document::decode(&encoded).unwrap();
    assert_eq!(decoded.selection(), Some(plane.as_slice()));
    assert_eq!(
        decoded
            .selection()
            .unwrap()
            .iter()
            .map(|value: &f32| value.to_bits())
            .collect::<Vec<_>>(),
        plane
            .iter()
            .map(|value: &f32| value.to_bits())
            .collect::<Vec<_>>()
    );
    assert_eq!(decoded.active_image().as_raw(), doc.active_image().as_raw());
    assert_eq!(decoded.encode().unwrap(), encoded);
}

#[test]
fn coverage_weights_move_through_reveal_selection_and_load_mask() {
    let mut doc: Document = Document::new(source()).unwrap();
    let plane: Vec<f32> = vec![0.0, 0.1, 0.2, 0.3, 0.4, 1.0];
    doc.edit(Edit::Coverage(plane.clone(), false)).unwrap();
    let selection_pointer: *const f32 = doc.selection().unwrap().as_ptr();
    let image_pointer: *const f32 = doc.active_image().as_raw().as_ptr();
    let image_bytes: Vec<f32> = doc.active_image().as_raw().to_vec();
    doc.edit(Edit::RevealSelection).unwrap();
    assert_eq!(doc.selection(), None);
    assert_eq!(doc.layers()[0].mask(), Some(plane.as_slice()));
    assert_eq!(doc.layers()[0].mask().unwrap().as_ptr(), selection_pointer);
    assert!(doc.layers()[0].get_mask_enabled());
    assert_eq!(doc.active_image().as_raw().as_ptr(), image_pointer);
    assert!(doc.undo());
    assert_eq!(doc.selection(), Some(plane.as_slice()));
    assert_eq!(doc.selection().unwrap().as_ptr(), selection_pointer);
    assert_eq!(doc.layers()[0].mask(), None);
    assert!(doc.redo());
    assert_eq!(doc.layers()[0].mask().unwrap().as_ptr(), selection_pointer);
    doc.edit(Edit::ToggleMask).unwrap();
    doc.edit(Edit::Rect(0, 0, 1, 1)).unwrap();
    let prior_pointer: *const f32 = doc.selection().unwrap().as_ptr();
    doc.edit(Edit::LoadMask).unwrap();
    assert_eq!(doc.selection(), Some(plane.as_slice()));
    assert_eq!(doc.selection().unwrap().as_ptr(), selection_pointer);
    assert_eq!(doc.layers()[0].mask().unwrap().as_ptr(), selection_pointer);
    assert!(!doc.layers()[0].get_mask_enabled());
    assert_eq!(doc.active_image().as_raw().as_ptr(), image_pointer);
    assert_eq!(doc.active_image().as_raw(), image_bytes.as_slice());
    assert!(doc.undo());
    assert_eq!(doc.selection().unwrap().as_ptr(), prior_pointer);
    assert!(doc.redo());
    assert_eq!(doc.selection().unwrap().as_ptr(), selection_pointer);
    let encoded: Vec<u8> = doc.encode().unwrap();
    let mut decoded: Document = Document::decode(&encoded).unwrap();
    assert_eq!(decoded.selection(), Some(plane.as_slice()));
    assert_eq!(decoded.layers()[0].mask(), Some(plane.as_slice()));
    assert!(!decoded.layers()[0].get_mask_enabled());
    assert_eq!(decoded.active_image().as_raw(), image_bytes.as_slice());
    decoded.edit(Edit::Deselect).unwrap();
    let decoded_mask_pointer: *const f32 = decoded.layers()[0].mask().unwrap().as_ptr();
    decoded.edit(Edit::LoadMask).unwrap();
    assert_eq!(decoded.selection(), Some(plane.as_slice()));
    assert_eq!(decoded.selection().unwrap().as_ptr(), decoded_mask_pointer);
    assert!(!decoded.layers()[0].get_mask_enabled());
}
