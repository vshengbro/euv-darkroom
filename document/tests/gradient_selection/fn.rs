use super::*;

fn gradient_document(width: u32, height: u32) -> Document {
    let image: Rgba32FImage =
        Rgba32FImage::from_fn(width, height, |_: u32, _: u32| Rgba([2.0, -0.5, 0.25, 0.0]));
    Document::new(image).unwrap()
}

fn assert_gradient_traits<T>()
where
    T: Copy + Clone + Eq + PartialEq,
{
}

#[test]
fn gradient_selection_types_are_public_copy_values() {
    assert_gradient_traits::<GradientShape>();
    assert_gradient_traits::<SelectionOp>();
    assert!(!format!("{:?}", GradientShape::Linear).is_empty());
    assert!(!format!("{:?}", SelectionOp::Intersect).is_empty());
    assert_eq!(GradientShape::Linear, GradientShape::Linear);
    assert_eq!(GradientShape::Radial, GradientShape::Radial);
    assert_eq!(SelectionOp::Replace, SelectionOp::Replace);
    assert_eq!(SelectionOp::Add, SelectionOp::Add);
    assert_eq!(SelectionOp::Intersect, SelectionOp::Intersect);
    assert_eq!(SelectionOp::Subtract, SelectionOp::Subtract);
}

#[test]
fn linear_gradient_replace_uses_integer_pixels_and_smoothstep_coverage() {
    let mut doc: Document = gradient_document(5, 3);
    doc.edit(Edit::Opacity(0.0)).unwrap();
    doc.edit(Edit::Toggle).unwrap();
    doc.edit(Edit::GradientSelection(
        (0, 1),
        (4, 1),
        GradientShape::Linear,
        SelectionOp::Replace,
    ))
    .unwrap();
    let selection: &[f32] = doc.selection().unwrap();
    let expected: [f32; 15] = [
        1.0, 0.84375, 0.5, 0.15625, 0.0, 1.0, 0.84375, 0.5, 0.15625, 0.0, 1.0, 0.84375, 0.5,
        0.15625, 0.0,
    ];
    assert_eq!(selection, &expected);
    assert_eq!(doc.active_image().get_pixel(0, 0).0[3], 0.0);
    assert_eq!(doc.layers()[0].get_opacity(), 0.0);
    assert!(!doc.layers()[0].get_visible());
}

#[test]
fn radial_gradient_replace_is_circular_in_pixel_space() {
    let mut doc: Document = gradient_document(7, 5);
    doc.edit(Edit::GradientSelection(
        (1, 0),
        (6, 0),
        GradientShape::Radial,
        SelectionOp::Replace,
    ))
    .unwrap();
    let selection: &[f32] = doc.selection().unwrap();
    assert_eq!(selection.len(), 35);
    assert_eq!(selection[1], 1.0);
    assert_eq!(selection[4], 0.352);
    assert_eq!(selection[5], 0.104);
    assert_eq!(selection[6], 0.0);
    assert_eq!(selection[4 + 7 * 4], 0.0);
    assert_eq!(selection[6 + 7 * 4], 0.0);
}

#[test]
fn diagonal_linear_gradient_is_directed_and_projects_off_axis_pixels() {
    let mut forward: Document = gradient_document(5, 5);
    forward
        .edit(Edit::GradientSelection(
            (0, 0),
            (4, 4),
            GradientShape::Linear,
            SelectionOp::Replace,
        ))
        .unwrap();
    let selection: &[f32] = forward.selection().unwrap();
    assert_eq!(selection[0], 1.0);
    assert_eq!(selection[1], 0.95703125);
    assert_eq!(selection[5], 0.95703125);
    assert_eq!(selection[6], 0.84375);
    assert_eq!(selection[4], 0.5);
    assert_eq!(selection[18], 0.15625);
    assert_eq!(selection[19], 0.04296875);
    assert_eq!(selection[24], 0.0);
    let mut reverse: Document = gradient_document(5, 5);
    reverse
        .edit(Edit::GradientSelection(
            (4, 4),
            (0, 0),
            GradientShape::Linear,
            SelectionOp::Replace,
        ))
        .unwrap();
    let selection: &[f32] = reverse.selection().unwrap();
    assert_eq!(selection[24], 1.0);
    assert_eq!(selection[23], 0.95703125);
    assert_eq!(selection[19], 0.95703125);
    assert_eq!(selection[18], 0.84375);
    assert_eq!(selection[4], 0.5);
    assert_eq!(selection[0], 0.0);
}

#[test]
fn large_gradient_covers_every_parallel_chunk_and_remainder() {
    let mut doc: Document = gradient_document(5000, 2);
    doc.edit(Edit::GradientSelection(
        (0, 0),
        (4999, 0),
        GradientShape::Linear,
        SelectionOp::Replace,
    ))
    .unwrap();
    let selection: &[f32] = doc.selection().unwrap();
    assert_eq!(selection.len(), 10_000);
    for index in [0, 1, 4094, 4095, 4096, 8191, 8192, 9999] {
        let t: f64 = ((index % 5000) as f64 / 4999.0).clamp(0.0, 1.0);
        let expected: f32 = ((1.0 - t) * (1.0 - t) * (1.0 + 2.0 * t)) as f32;
        assert_eq!(selection[index].to_bits(), expected.to_bits(), "{index}");
        let mirrored: usize = if index < 5000 {
            index + 5000
        } else {
            index - 5000
        };
        assert_eq!(selection[mirrored].to_bits(), expected.to_bits(), "{index}");
    }
}

#[test]
fn gradient_selection_history_noop_and_persistence_are_lossless() {
    let mut doc: Document = gradient_document(5, 3);
    doc.edit(Edit::GradientSelection(
        (0, 1),
        (4, 1),
        GradientShape::Linear,
        SelectionOp::Replace,
    ))
    .unwrap();
    let pointer: *const f32 = doc.selection().unwrap().as_ptr();
    let encoded: Vec<u8> = doc.encode().unwrap();
    let expected: Vec<f32> = doc.selection().unwrap().to_vec();
    doc.edit(Edit::GradientSelection(
        (0, 1),
        (4, 1),
        GradientShape::Linear,
        SelectionOp::Replace,
    ))
    .unwrap();
    assert_eq!(doc.selection().unwrap().as_ptr(), pointer);
    assert!(!doc.redo());
    assert!(doc.undo());
    assert!(doc.selection().is_none());
    assert!(doc.redo());
    assert_eq!(doc.selection().unwrap().as_ptr(), pointer);
    assert_eq!(doc.encode().unwrap(), encoded);
    let decoded: Document = Document::decode(&encoded).unwrap();
    assert_eq!(decoded.selection(), Some(expected.as_slice()));
    assert_eq!(
        decoded
            .selection()
            .unwrap()
            .iter()
            .map(|value: &f32| value.to_bits())
            .collect::<Vec<_>>(),
        expected
            .iter()
            .map(|value: &f32| value.to_bits())
            .collect::<Vec<_>>()
    );
    assert_eq!(decoded.encode().unwrap(), encoded);
}

#[test]
fn gradient_selection_combines_soft_coverage_with_each_operation() {
    let cases: [(SelectionOp, [f32; 5]); 4] = [
        (SelectionOp::Replace, [1.0, 0.84375, 0.5, 0.15625, 0.0]),
        (SelectionOp::Add, [1.0, 0.84375, 0.5, 0.15625, 0.0625]),
        (
            SelectionOp::Intersect,
            [1.0, 0.421875, 0.125, 0.01953125, 0.0],
        ),
        (
            SelectionOp::Subtract,
            [0.0, 0.078125, 0.125, 0.10546875, 0.0625],
        ),
    ];
    for (operation, expected) in cases {
        let mut doc: Document = gradient_document(5, 1);
        doc.edit(Edit::Coverage(vec![1.0, 0.5, 0.25, 0.125, 0.0625], false))
            .unwrap();
        doc.edit(Edit::GradientSelection(
            (0, 0),
            (4, 0),
            GradientShape::Linear,
            operation,
        ))
        .unwrap();
        assert_eq!(doc.selection(), Some(&expected[..]), "{operation:?}");
    }
}

#[test]
fn invalid_gradient_endpoints_preserve_state_and_redo() {
    let mut doc: Document = gradient_document(5, 3);
    doc.edit(Edit::GradientSelection(
        (0, 0),
        (4, 2),
        GradientShape::Linear,
        SelectionOp::Replace,
    ))
    .unwrap();
    doc.edit(Edit::GradientSelection(
        (1, 1),
        (3, 1),
        GradientShape::Radial,
        SelectionOp::Replace,
    ))
    .unwrap();
    assert!(doc.undo());
    let pointer: *const f32 = doc.selection().unwrap().as_ptr();
    let image_pointer: *const f32 = doc.active_image().as_raw().as_ptr();
    let encoded: Vec<u8> = doc.encode().unwrap();
    let cases: [Edit; 10] = [
        Edit::GradientSelection((5, 0), (1, 0), GradientShape::Linear, SelectionOp::Replace),
        Edit::GradientSelection((0, 3), (1, 0), GradientShape::Linear, SelectionOp::Replace),
        Edit::GradientSelection((0, 0), (5, 0), GradientShape::Linear, SelectionOp::Replace),
        Edit::GradientSelection((0, 0), (0, 3), GradientShape::Linear, SelectionOp::Replace),
        Edit::GradientSelection(
            (u32::MAX, 0),
            (0, 0),
            GradientShape::Radial,
            SelectionOp::Replace,
        ),
        Edit::GradientSelection(
            (0, 0),
            (0, u32::MAX),
            GradientShape::Radial,
            SelectionOp::Replace,
        ),
        Edit::GradientSelection((1, 1), (1, 1), GradientShape::Linear, SelectionOp::Replace),
        Edit::GradientSelection((1, 1), (1, 1), GradientShape::Radial, SelectionOp::Replace),
        Edit::GradientSelection((5, 3), (5, 3), GradientShape::Linear, SelectionOp::Replace),
        Edit::GradientSelection((0, 0), (5, 3), GradientShape::Radial, SelectionOp::Replace),
    ];
    for edit in cases {
        assert!(doc.edit(edit).is_err());
        assert_eq!(doc.encode().unwrap(), encoded);
        assert_eq!(doc.selection().unwrap().as_ptr(), pointer);
        assert_eq!(doc.active_image().as_raw().as_ptr(), image_pointer);
        assert!(doc.redo());
        assert!(doc.undo());
        assert_eq!(doc.selection().unwrap().as_ptr(), pointer);
    }
}

#[test]
fn gradient_combinations_require_prior_selection_without_losing_redo() {
    let mut doc: Document = gradient_document(4, 2);
    doc.edit(Edit::GradientSelection(
        (0, 0),
        (3, 1),
        GradientShape::Linear,
        SelectionOp::Replace,
    ))
    .unwrap();
    assert!(doc.undo());
    let encoded: Vec<u8> = doc.encode().unwrap();
    for operation in [
        SelectionOp::Add,
        SelectionOp::Intersect,
        SelectionOp::Subtract,
    ] {
        assert!(
            doc.edit(Edit::GradientSelection(
                (0, 0),
                (3, 1),
                GradientShape::Radial,
                operation,
            ))
            .is_err()
        );
        assert!(doc.selection().is_none());
        assert_eq!(doc.encode().unwrap(), encoded);
        assert!(doc.redo());
        assert!(doc.selection().is_some());
        assert!(doc.undo());
        assert!(doc.selection().is_none());
    }
}

#[test]
fn entirely_zero_gradient_results_are_atomic_and_preserve_redo() {
    let cases: [(SelectionOp, [f32; 4]); 2] = [
        (SelectionOp::Intersect, [0.0, 0.0, 0.0, 1.0]),
        (SelectionOp::Subtract, [1.0, 0.0, 0.0, 0.0]),
    ];
    for (operation, prior) in cases {
        let mut doc: Document = gradient_document(4, 1);
        doc.edit(Edit::Coverage(prior.to_vec(), false)).unwrap();
        doc.edit(Edit::GradientSelection(
            (0, 0),
            (3, 0),
            GradientShape::Linear,
            SelectionOp::Replace,
        ))
        .unwrap();
        assert!(doc.undo());
        let pointer: *const f32 = doc.selection().unwrap().as_ptr();
        let encoded: Vec<u8> = doc.encode().unwrap();
        assert!(
            doc.edit(Edit::GradientSelection(
                (0, 0),
                (3, 0),
                GradientShape::Linear,
                operation,
            ))
            .is_err()
        );
        assert_eq!(doc.selection(), Some(&prior[..]));
        assert_eq!(doc.selection().unwrap().as_ptr(), pointer);
        assert_eq!(doc.encode().unwrap(), encoded);
        assert!(doc.redo());
        assert!(doc.undo());
        assert_eq!(doc.selection().unwrap().as_ptr(), pointer);
    }
}

#[test]
fn gradient_radius_and_vertical_presets_keep_coverage_across_scanline_boundaries() {
    for (width, height) in [(513_u32, 129_u32), (1, 8_247), (20_001, 1), (2051, 37)] {
        let mut doc: Document = gradient_document(width, height);
        let center: (u32, u32) = (width / 2, height / 2);
        let end: (u32, u32) = if height == 1 {
            (center.0 + 5, 0)
        } else {
            (center.0, center.1 + 5)
        };
        let count: usize = (width * height) as usize;
        let prior: Vec<f32> = (0..count).map(|i: usize| (i % 17) as f32 / 16.0).collect();
        doc.edit(Edit::Coverage(prior.clone(), false)).unwrap();
        for shape in [GradientShape::Linear, GradientShape::Radial] {
            for mode in [
                SelectionOp::Replace,
                SelectionOp::Add,
                SelectionOp::Intersect,
                SelectionOp::Subtract,
            ] {
                let mut child: Document = doc.clone();
                child
                    .edit(Edit::GradientSelection(center, end, shape, mode))
                    .unwrap();
                let values: &[f32] = child.selection().unwrap();
                assert_eq!(values.len(), count);
                for (index, actual) in values.iter().enumerate() {
                    let x: f64 = (index % width as usize) as f64 - f64::from(center.0);
                    let y: f64 = (index / width as usize) as f64 - f64::from(center.1);
                    let distance: f64 = match shape {
                        GradientShape::Linear if height == 1 => x,
                        GradientShape::Linear => y,
                        GradientShape::Radial => x.hypot(y),
                    };
                    let t: f64 = (distance / 5.0).clamp(0.0, 1.0);
                    let weight: f32 = (1.0 - t * t * (3.0 - 2.0 * t)) as f32;
                    let expected: f32 = match mode {
                        SelectionOp::Replace => weight,
                        SelectionOp::Add => prior[index].max(weight),
                        SelectionOp::Intersect => prior[index] * weight,
                        SelectionOp::Subtract => prior[index] * (1.0 - weight),
                    };
                    assert_eq!(
                        *actual, expected,
                        "{width} {height} {index} {shape:?} {mode:?}"
                    );
                }
            }
        }
        assert_eq!(doc.selection().unwrap(), prior);
    }
}
