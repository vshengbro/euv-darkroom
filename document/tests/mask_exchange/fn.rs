use super::*;

fn source() -> Rgba32FImage {
    Rgba32FImage::from_raw(
        3,
        1,
        vec![0.0, 0.0, 0.0, 1.0, 0.25, 0.5, 0.75, 0.5, 1.0, 1.0, 1.0, 0.0],
    )
    .unwrap()
}

#[test]
fn reveal_selection_moves_exact_selection_arc_to_enabled_mask_and_clears_atomically() {
    let mut doc: Document = Document::new(source()).unwrap();
    doc.edit(Edit::Ellipse(0, 0, 3, 1)).unwrap();
    let selection_pointer: *const f32 = doc.selection().unwrap().as_ptr();
    let selection: Vec<f32> = doc.selection().unwrap().to_vec();
    assert!(
        selection
            .iter()
            .any(|value: &f32| *value > 0.0 && *value < 1.0)
    );
    doc.edit(Edit::LayerMask).unwrap();
    doc.edit(Edit::ToggleMask).unwrap();
    let old_mask_pointer: *const f32 = doc.layers()[0].mask().unwrap().as_ptr();
    let image_pointer: *const f32 = doc.active_image().as_raw().as_ptr();
    doc.edit(Edit::RevealSelection).unwrap();
    assert_eq!(doc.selection(), None);
    assert_eq!(doc.layers()[0].mask(), Some(selection.as_slice()));
    assert_eq!(doc.layers()[0].mask().unwrap().as_ptr(), selection_pointer);
    assert!(doc.layers()[0].get_mask_enabled());
    assert_eq!(doc.active_image().as_raw().as_ptr(), image_pointer);
    let clone: Document = doc.clone();
    assert_eq!(
        clone.layers()[0].mask().unwrap().as_ptr(),
        selection_pointer
    );
    assert!(doc.undo());
    assert_eq!(doc.selection(), Some(selection.as_slice()));
    assert_eq!(doc.selection().unwrap().as_ptr(), selection_pointer);
    assert_eq!(doc.layers()[0].mask().unwrap().as_ptr(), old_mask_pointer);
    assert!(!doc.layers()[0].get_mask_enabled());
    assert!(doc.redo());
    assert_eq!(doc.selection(), None);
    assert_eq!(doc.layers()[0].mask().unwrap().as_ptr(), selection_pointer);
    let decoded: Document = Document::decode(&doc.encode().unwrap()).unwrap();
    assert_eq!(decoded.selection(), None);
    assert_eq!(decoded.layers()[0].mask(), Some(selection.as_slice()));
    assert!(decoded.layers()[0].get_mask_enabled());
    assert_eq!(decoded.active_image(), doc.active_image());
}

#[test]
fn reveal_selection_without_selection_is_atomic() {
    let mut doc: Document = Document::new(source()).unwrap();
    let encoded: Vec<u8> = doc.encode().unwrap();
    let image_pointer: *const f32 = doc.active_image().as_raw().as_ptr();
    assert!(doc.edit(Edit::RevealSelection).is_err());
    assert_eq!(doc.selection(), None);
    assert_eq!(doc.layers()[0].mask(), None);
    assert_eq!(doc.active_image().as_raw().as_ptr(), image_pointer);
    assert_eq!(doc.encode().unwrap(), encoded);
    assert!(!doc.undo());
    assert!(!doc.redo());
}

#[test]
fn load_mask_replaces_selection_with_disabled_mask_arc_and_preserves_mask() {
    let mut doc: Document = Document::new(source()).unwrap();
    doc.edit(Edit::LayerMask).unwrap();
    doc.edit(Edit::ReverseMask).unwrap();
    doc.edit(Edit::ToggleMask).unwrap();
    let mask_pointer: *const f32 = doc.layers()[0].mask().unwrap().as_ptr();
    let image_pointer: *const f32 = doc.active_image().as_raw().as_ptr();
    doc.edit(Edit::Rect(0, 0, 1, 1)).unwrap();
    let prior_pointer: *const f32 = doc.selection().unwrap().as_ptr();
    doc.edit(Edit::LoadMask).unwrap();
    assert_eq!(doc.selection(), Some(&[0.0, 0.0, 0.0][..]));
    assert_eq!(doc.selection().unwrap().as_ptr(), mask_pointer);
    assert_eq!(doc.layers()[0].mask().unwrap().as_ptr(), mask_pointer);
    assert!(!doc.layers()[0].get_mask_enabled());
    assert_eq!(doc.active_image().as_raw().as_ptr(), image_pointer);
    assert!(doc.undo());
    assert_eq!(doc.selection().unwrap().as_ptr(), prior_pointer);
    assert_eq!(doc.layers()[0].mask().unwrap().as_ptr(), mask_pointer);
    assert!(doc.redo());
    assert_eq!(doc.selection().unwrap().as_ptr(), mask_pointer);
    let mut decoded: Document = Document::decode(&doc.encode().unwrap()).unwrap();
    assert_eq!(decoded.selection(), Some(&[0.0, 0.0, 0.0][..]));
    assert!(!decoded.layers()[0].get_mask_enabled());
    decoded.edit(Edit::Deselect).unwrap();
    let decoded_mask_pointer: *const f32 = decoded.layers()[0].mask().unwrap().as_ptr();
    decoded.edit(Edit::LoadMask).unwrap();
    assert_eq!(decoded.selection().unwrap().as_ptr(), decoded_mask_pointer);
    assert!(!decoded.layers()[0].get_mask_enabled());
}

#[test]
fn load_mask_without_mask_is_atomic() {
    let mut doc: Document = Document::new(source()).unwrap();
    doc.edit(Edit::Rect(0, 0, 1, 1)).unwrap();
    let selection_pointer: *const f32 = doc.selection().unwrap().as_ptr();
    let encoded: Vec<u8> = doc.encode().unwrap();
    assert!(doc.edit(Edit::LoadMask).is_err());
    assert_eq!(doc.selection().unwrap().as_ptr(), selection_pointer);
    assert_eq!(doc.layers()[0].mask(), None);
    assert_eq!(doc.encode().unwrap(), encoded);
    assert!(doc.undo());
    assert_eq!(doc.selection(), None);
    assert!(!doc.undo());
}

#[test]
fn legacy_layer_mask_contract_is_unchanged() {
    let mut doc: Document = Document::new(source()).unwrap();
    doc.edit(Edit::LayerMask).unwrap();
    assert_eq!(doc.layers()[0].mask(), Some(&[1.0; 3][..]));
    assert_eq!(doc.selection(), None);
    doc.edit(Edit::Rect(0, 0, 1, 1)).unwrap();
    doc.edit(Edit::LayerMask).unwrap();
    assert_eq!(doc.layers()[0].mask(), Some(&[0.0, 1.0, 1.0][..]));
    assert_eq!(doc.selection(), Some(&[1.0, 0.0, 0.0][..]));
}
