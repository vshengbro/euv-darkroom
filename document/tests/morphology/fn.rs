use super::*;

fn source(width: u32, height: u32) -> Rgba32FImage {
    let pixels: Vec<f32> = (0..width as usize * height as usize)
        .flat_map(|index: usize| {
            [
                index as f32 * 0.25,
                -0.5,
                2.0,
                if index.is_multiple_of(2) { 0.0 } else { 1.0 },
            ]
        })
        .collect();
    Rgba32FImage::from_raw(width, height, pixels).unwrap()
}

fn soft_matrix() -> Vec<f32> {
    vec![0.0, 0.2, 0.0, 0.4, 0.5, 0.6, 0.0, 0.8, 0.0]
}

fn reference_expand(source: &[f32], width: usize, height: usize, radius: u32) -> Vec<f32> {
    let mut output: Vec<f32> = vec![0.0; source.len()];
    let extent: i64 = radius as i64;
    let squared: i64 = extent * extent;
    for y in 0..height {
        for x in 0..width {
            let mut maximum: f32 = 0.0;
            for dy in -extent..=extent {
                let sy: i64 = y as i64 + dy;
                if !(0..height as i64).contains(&sy) {
                    continue;
                }
                for dx in -extent..=extent {
                    if dx * dx + dy * dy > squared {
                        continue;
                    }
                    let sx: i64 = x as i64 + dx;
                    if !(0..width as i64).contains(&sx) {
                        continue;
                    }
                    maximum = maximum.max(source[sy as usize * width + sx as usize]);
                }
            }
            output[y * width + x] = maximum;
        }
    }
    output
}

#[test]
fn expand_selection_uses_exact_closed_disk_and_flat_fractional_max() {
    let mut doc: Document = Document::new(source(3, 3)).unwrap();
    let plane: Vec<f32> = soft_matrix();
    doc.edit(Edit::Coverage(plane, false)).unwrap();
    let image_pointer: *const f32 = doc.active_image().as_raw().as_ptr();
    doc.edit(Edit::ExpandSelection(1)).unwrap();
    assert_eq!(
        doc.selection(),
        Some(&[0.4, 0.5, 0.6, 0.5, 0.8, 0.6, 0.8, 0.8, 0.8,][..])
    );
    assert_eq!(doc.active_image().as_raw().as_ptr(), image_pointer);
    assert!(doc.undo());
    assert_eq!(doc.selection(), Some(soft_matrix().as_slice()));
    assert!(doc.redo());
    assert_eq!(
        doc.selection(),
        Some(&[0.4, 0.5, 0.6, 0.5, 0.8, 0.6, 0.8, 0.8, 0.8,][..])
    );
}

#[test]
fn expand_selection_ignores_rgb_alpha_and_layer_visibility() {
    let mut doc: Document = Document::new(source(3, 3)).unwrap();
    doc.edit(Edit::Coverage(soft_matrix(), false)).unwrap();
    doc.edit(Edit::Toggle).unwrap();
    let rendered: Vec<f32> = doc.render().as_raw().clone();
    let image_pointer: *const f32 = doc.active_image().as_raw().as_ptr();
    doc.edit(Edit::ExpandSelection(1)).unwrap();
    assert_eq!(
        doc.selection(),
        Some(&[0.4, 0.5, 0.6, 0.5, 0.8, 0.6, 0.8, 0.8, 0.8,][..])
    );
    assert_eq!(doc.active_image().as_raw().as_ptr(), image_pointer);
    assert_eq!(doc.render().as_raw(), rendered.as_slice());
    assert!(!doc.layers()[0].get_visible());
}

#[test]
fn expand_selection_errors_are_atomic_and_preserve_redo() {
    let mut doc: Document = Document::new(source(3, 3)).unwrap();
    let prior: Vec<f32> = soft_matrix();
    let future: Vec<f32> = vec![0.25; 9];
    doc.edit(Edit::Coverage(prior.clone(), false)).unwrap();
    doc.edit(Edit::Coverage(future.clone(), false)).unwrap();
    assert!(doc.undo());
    let selection_pointer: *const f32 = doc.selection().unwrap().as_ptr();
    let image_pointer: *const f32 = doc.active_image().as_raw().as_ptr();
    let encoded: Vec<u8> = doc.encode().unwrap();
    for radius in [0, 33, u32::MAX] {
        let error: String = doc.edit(Edit::ExpandSelection(radius)).unwrap_err();
        assert_eq!(error, "circular selection radius must be in 1..=32");
        assert_eq!(doc.selection(), Some(prior.as_slice()));
        assert_eq!(doc.selection().unwrap().as_ptr(), selection_pointer);
        assert_eq!(doc.active_image().as_raw().as_ptr(), image_pointer);
        assert_eq!(doc.encode().unwrap(), encoded);
        assert!(doc.redo());
        assert_eq!(doc.selection(), Some(future.as_slice()));
        assert!(doc.undo());
        assert_eq!(doc.selection().unwrap().as_ptr(), selection_pointer);
    }
    assert!(doc.undo());
    let image_pointer: *const f32 = doc.active_image().as_raw().as_ptr();
    let encoded: Vec<u8> = doc.encode().unwrap();
    assert_eq!(
        doc.edit(Edit::ExpandSelection(1)).unwrap_err(),
        "circular selection edit requires a selection"
    );
    assert_eq!(doc.selection(), None);
    assert_eq!(doc.active_image().as_raw().as_ptr(), image_pointer);
    assert_eq!(doc.encode().unwrap(), encoded);
    assert!(doc.redo());
    assert_eq!(doc.selection(), Some(prior.as_slice()));
    assert_eq!(doc.selection().unwrap().as_ptr(), selection_pointer);
}

#[test]
fn expand_selection_rejects_empty_result_without_losing_selection() {
    let mut doc: Document = Document::new(source(3, 3)).unwrap();
    let plane: Vec<f32> = vec![0.0; 9];
    doc.edit(Edit::Coverage(plane.clone(), false)).unwrap();
    let selection_pointer: *const f32 = doc.selection().unwrap().as_ptr();
    let encoded: Vec<u8> = doc.encode().unwrap();
    assert_eq!(
        doc.edit(Edit::ExpandSelection(32)).unwrap_err(),
        "circular selection edit produced an empty selection"
    );
    assert_eq!(doc.selection(), Some(plane.as_slice()));
    assert_eq!(doc.selection().unwrap().as_ptr(), selection_pointer);
    assert_eq!(doc.encode().unwrap(), encoded);
    assert!(doc.undo());
    assert_eq!(doc.selection(), None);
    assert!(doc.redo());
    assert_eq!(doc.selection().unwrap().as_ptr(), selection_pointer);
}

#[test]
fn expand_selection_matches_brute_force_for_every_supported_radius_on_soft_matrix() {
    let plane: Vec<f32> = (0..35)
        .map(|index: usize| match index % 9 {
            0 => 0.0,
            2 => 0.03125,
            4 => 0.25,
            6 => 0.5,
            8 => 1.0,
            _ => (index * 37 % 101) as f32 / 100.0,
        })
        .collect();
    for radius in 1..=32 {
        let expected: Vec<f32> = reference_expand(&plane, 7, 5, radius);
        let mut doc: Document = Document::new(source(7, 5)).unwrap();
        doc.edit(Edit::Coverage(plane.clone(), false)).unwrap();
        doc.edit(Edit::ExpandSelection(radius)).unwrap();
        assert_eq!(
            doc.selection(),
            Some(expected.as_slice()),
            "radius {radius}"
        );
    }
}

fn reference_contract(source: &[f32], width: usize, height: usize, radius: u32) -> Vec<f32> {
    let mut output: Vec<f32> = vec![0.0; source.len()];
    let extent: i64 = radius as i64;
    let squared: i64 = extent * extent;
    for y in 0..height {
        for x in 0..width {
            let mut minimum: f32 = 1.0;
            for dy in -extent..=extent {
                let sy: i64 = y as i64 + dy;
                if !(0..height as i64).contains(&sy) {
                    continue;
                }
                for dx in -extent..=extent {
                    if dx * dx + dy * dy > squared {
                        continue;
                    }
                    let sx: i64 = x as i64 + dx;
                    if !(0..width as i64).contains(&sx) {
                        continue;
                    }
                    minimum = minimum.min(source[sy as usize * width + sx as usize]);
                }
            }
            output[y * width + x] = minimum;
        }
    }
    output
}

#[test]
fn contract_selection_uses_exact_closed_disk_and_flat_fractional_min() {
    let mut doc: Document = Document::new(source(3, 3)).unwrap();
    let plane: Vec<f32> = soft_matrix();
    doc.edit(Edit::Coverage(plane.clone(), false)).unwrap();
    let image_pointer: *const f32 = doc.active_image().as_raw().as_ptr();
    doc.edit(Edit::ContractSelection(1)).unwrap();
    assert_eq!(
        doc.selection(),
        Some(&[0.0, 0.0, 0.0, 0.0, 0.2, 0.0, 0.0, 0.0, 0.0][..])
    );
    assert_eq!(doc.active_image().as_raw().as_ptr(), image_pointer);
    assert!(doc.undo());
    assert_eq!(doc.selection(), Some(plane.as_slice()));
    assert!(doc.redo());
    assert_eq!(
        doc.selection(),
        Some(&[0.0, 0.0, 0.0, 0.0, 0.2, 0.0, 0.0, 0.0, 0.0][..])
    );
}

#[test]
fn contract_selection_matches_brute_force_for_every_supported_radius_on_soft_matrix() {
    let plane: Vec<f32> = (0..35)
        .map(|index: usize| match index % 9 {
            0 => 0.0,
            2 => 0.03125,
            4 => 0.25,
            6 => 0.5,
            8 => 1.0,
            _ => (index * 37 % 101) as f32 / 100.0,
        })
        .collect();
    for radius in 1..=32 {
        let expected: Vec<f32> = reference_contract(&plane, 7, 5, radius);
        let mut doc: Document = Document::new(source(7, 5)).unwrap();
        doc.edit(Edit::Coverage(plane.clone(), false)).unwrap();
        let result: Result<(), String> = doc.edit(Edit::ContractSelection(radius));
        if expected.iter().any(|value: &f32| *value > 0.0) {
            result.unwrap();
            assert_eq!(
                doc.selection(),
                Some(expected.as_slice()),
                "radius {radius}"
            );
        } else {
            assert_eq!(
                result.unwrap_err(),
                "circular selection edit produced an empty selection"
            );
            assert_eq!(doc.selection(), Some(plane.as_slice()));
        }
    }
}

fn circular_edits(radius: u32) -> [Edit; 3] {
    [
        Edit::ExpandSelection(radius),
        Edit::ContractSelection(radius),
        Edit::SelectionRim(radius),
    ]
}

fn circular_cases(
    plane: &[f32],
    width: usize,
    height: usize,
    radius: u32,
) -> [(Edit, Vec<f32>); 3] {
    [
        (
            Edit::ExpandSelection(radius),
            reference_expand(plane, width, height, radius),
        ),
        (
            Edit::ContractSelection(radius),
            reference_contract(plane, width, height, radius),
        ),
        (
            Edit::SelectionRim(radius),
            reference_rim(plane, width, height, radius),
        ),
    ]
}

fn reference_rim(source: &[f32], width: usize, height: usize, radius: u32) -> Vec<f32> {
    let contracted: Vec<f32> = reference_contract(source, width, height, radius);
    source
        .iter()
        .zip(contracted)
        .map(|(original, minimum): (&f32, f32)| *original - minimum)
        .collect()
}

#[test]
fn selection_rim_uses_original_minus_exact_disk_minimum() {
    let mut doc: Document = Document::new(source(3, 3)).unwrap();
    let plane: Vec<f32> = soft_matrix();
    doc.edit(Edit::Coverage(plane.clone(), false)).unwrap();
    let image_pointer: *const f32 = doc.active_image().as_raw().as_ptr();
    doc.edit(Edit::SelectionRim(1)).unwrap();
    assert_eq!(
        doc.selection(),
        Some(&[0.0, 0.2, 0.0, 0.4, 0.3, 0.6, 0.0, 0.8, 0.0][..])
    );
    assert_eq!(doc.active_image().as_raw().as_ptr(), image_pointer);
    assert!(doc.undo());
    assert_eq!(doc.selection(), Some(plane.as_slice()));
    assert!(doc.redo());
    assert_eq!(
        doc.selection(),
        Some(&[0.0, 0.2, 0.0, 0.4, 0.3, 0.6, 0.0, 0.8, 0.0][..])
    );
}

#[test]
fn selection_rim_matches_brute_force_for_every_supported_radius_on_soft_matrix() {
    let plane: Vec<f32> = (0..35)
        .map(|index: usize| match index % 9 {
            0 => 0.0,
            2 => 0.03125,
            4 => 0.25,
            6 => 0.5,
            8 => 1.0,
            _ => (index * 37 % 101) as f32 / 100.0,
        })
        .collect();
    for radius in 1..=32 {
        let expected: Vec<f32> = reference_rim(&plane, 7, 5, radius);
        let mut doc: Document = Document::new(source(7, 5)).unwrap();
        doc.edit(Edit::Coverage(plane.clone(), false)).unwrap();
        doc.edit(Edit::SelectionRim(radius)).unwrap();
        assert_eq!(
            doc.selection(),
            Some(expected.as_slice()),
            "radius {radius}"
        );
    }
}

#[test]
fn circular_operations_clip_to_canvas_at_corners_without_an_artificial_frame() {
    let plane: Vec<f32> = vec![1.0, 0.25, 0.25, 0.25, 0.25, 0.25, 0.25, 0.25, 0.25];
    let cases: [(Edit, Vec<f32>); 3] = [
        (Edit::ExpandSelection(32), vec![1.0; 9]),
        (Edit::ContractSelection(32), vec![0.25; 9]),
        (
            Edit::SelectionRim(32),
            vec![0.75, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        ),
    ];
    for (edit, expected) in cases {
        let mut doc: Document = Document::new(source(3, 3)).unwrap();
        doc.edit(Edit::Coverage(plane.clone(), false)).unwrap();
        doc.edit(edit).unwrap();
        assert_eq!(doc.selection(), Some(expected.as_slice()));
    }
}

#[test]
fn circular_operations_match_brute_force_on_single_pixel_axes() {
    let plane: Vec<f32> = vec![0.2, 0.4, 0.6, 0.8, 1.0];
    for (width, height) in [(1_u32, 5_u32), (5, 1)] {
        for radius in 1..=32 {
            for (edit, expected) in circular_cases(&plane, width as usize, height as usize, radius)
            {
                let mut doc: Document = Document::new(source(width, height)).unwrap();
                doc.edit(Edit::Coverage(plane.clone(), false)).unwrap();
                doc.edit(edit).unwrap();
                assert_eq!(
                    doc.selection(),
                    Some(expected.as_slice()),
                    "dimensions {width}x{height}, radius {radius}"
                );
            }
        }
    }
}

#[test]
fn circular_operations_handle_a_single_pixel_without_a_frame() {
    let plane: Vec<f32> = vec![0.625];
    for edit in [Edit::ExpandSelection(32), Edit::ContractSelection(32)] {
        let mut doc: Document = Document::new(source(1, 1)).unwrap();
        doc.edit(Edit::Coverage(plane.clone(), false)).unwrap();
        doc.edit(edit).unwrap();
        assert_eq!(doc.selection(), Some(plane.as_slice()));
    }
    let mut doc: Document = Document::new(source(1, 1)).unwrap();
    doc.edit(Edit::Coverage(plane.clone(), false)).unwrap();
    let selection_pointer: *const f32 = doc.selection().unwrap().as_ptr();
    let encoded: Vec<u8> = doc.encode().unwrap();
    assert_eq!(
        doc.edit(Edit::SelectionRim(32)).unwrap_err(),
        "circular selection edit produced an empty selection"
    );
    assert_eq!(doc.selection(), Some(plane.as_slice()));
    assert_eq!(doc.selection().unwrap().as_ptr(), selection_pointer);
    assert_eq!(doc.encode().unwrap(), encoded);
}

#[test]
fn circular_operations_match_brute_force_across_parallel_strips() {
    let plane: Vec<f32> = (0..256 * 160)
        .map(|index: usize| 0.01 + (index * 37 % 101) as f32 * 0.0098)
        .collect();
    for (edit, expected) in circular_cases(&plane, 256, 160, 3) {
        let mut doc: Document = Document::new(source(256, 160)).unwrap();
        doc.edit(Edit::Coverage(plane.clone(), false)).unwrap();
        doc.edit(edit).unwrap();
        assert_eq!(doc.selection(), Some(expected.as_slice()));
    }
}

#[test]
fn circular_operation_errors_are_atomic_and_preserve_redo() {
    let mut doc: Document = Document::new(source(3, 3)).unwrap();
    let prior: Vec<f32> = soft_matrix();
    let future: Vec<f32> = vec![0.25; 9];
    doc.edit(Edit::Coverage(prior.clone(), false)).unwrap();
    doc.edit(Edit::Coverage(future.clone(), false)).unwrap();
    assert!(doc.undo());
    let selection_pointer: *const f32 = doc.selection().unwrap().as_ptr();
    let image_pointer: *const f32 = doc.active_image().as_raw().as_ptr();
    let encoded: Vec<u8> = doc.encode().unwrap();
    for radius in [0, 33, u32::MAX] {
        for edit in circular_edits(radius) {
            assert_eq!(
                doc.edit(edit).unwrap_err(),
                "circular selection radius must be in 1..=32"
            );
            assert_eq!(doc.selection(), Some(prior.as_slice()));
            assert_eq!(doc.selection().unwrap().as_ptr(), selection_pointer);
            assert_eq!(doc.active_image().as_raw().as_ptr(), image_pointer);
            assert_eq!(doc.encode().unwrap(), encoded);
            assert!(doc.redo());
            assert_eq!(doc.selection(), Some(future.as_slice()));
            assert!(doc.undo());
            assert_eq!(doc.selection().unwrap().as_ptr(), selection_pointer);
        }
    }
    assert!(doc.undo());
    let image_pointer: *const f32 = doc.active_image().as_raw().as_ptr();
    let encoded: Vec<u8> = doc.encode().unwrap();
    for edit in circular_edits(1) {
        assert_eq!(
            doc.edit(edit).unwrap_err(),
            "circular selection edit requires a selection"
        );
        assert_eq!(doc.selection(), None);
        assert_eq!(doc.active_image().as_raw().as_ptr(), image_pointer);
        assert_eq!(doc.encode().unwrap(), encoded);
        assert!(doc.redo());
        assert_eq!(doc.selection(), Some(prior.as_slice()));
        assert_eq!(doc.selection().unwrap().as_ptr(), selection_pointer);
        assert!(doc.undo());
        assert_eq!(doc.selection(), None);
    }
}

#[test]
fn circular_operations_reject_empty_results_atomically() {
    let plane: Vec<f32> = vec![0.0; 9];
    for edit in circular_edits(2) {
        let mut doc: Document = Document::new(source(3, 3)).unwrap();
        doc.edit(Edit::Coverage(plane.clone(), false)).unwrap();
        let selection_pointer: *const f32 = doc.selection().unwrap().as_ptr();
        let encoded: Vec<u8> = doc.encode().unwrap();
        assert_eq!(
            doc.edit(edit).unwrap_err(),
            "circular selection edit produced an empty selection"
        );
        assert_eq!(doc.selection(), Some(plane.as_slice()));
        assert_eq!(doc.selection().unwrap().as_ptr(), selection_pointer);
        assert_eq!(doc.encode().unwrap(), encoded);
        assert!(doc.undo());
        assert_eq!(doc.selection(), None);
        assert!(doc.redo());
        assert_eq!(doc.selection().unwrap().as_ptr(), selection_pointer);
    }
}

#[test]
fn circular_operations_reveal_exact_results_and_round_trip_history() {
    let plane: Vec<f32> = soft_matrix();
    for (edit, expected) in circular_cases(&plane, 3, 3, 1) {
        let mut doc: Document = Document::new(source(3, 3)).unwrap();
        doc.edit(Edit::Coverage(plane.clone(), false)).unwrap();
        let image_pointer: *const f32 = doc.active_image().as_raw().as_ptr();
        let image_bytes: Vec<f32> = doc.active_image().as_raw().to_vec();
        doc.edit(edit).unwrap();
        assert_eq!(doc.selection(), Some(expected.as_slice()));
        let selection_pointer: *const f32 = doc.selection().unwrap().as_ptr();
        doc.edit(Edit::RevealSelection).unwrap();
        assert_eq!(doc.selection(), None);
        assert_eq!(doc.layers()[0].mask(), Some(expected.as_slice()));
        assert_eq!(doc.layers()[0].mask().unwrap().as_ptr(), selection_pointer);
        assert!(doc.layers()[0].get_mask_enabled());
        assert!(doc.undo());
        assert_eq!(doc.selection(), Some(expected.as_slice()));
        assert_eq!(doc.selection().unwrap().as_ptr(), selection_pointer);
        assert_eq!(doc.layers()[0].mask(), None);
        assert!(doc.redo());
        assert_eq!(doc.layers()[0].mask().unwrap().as_ptr(), selection_pointer);
        doc.edit(Edit::LoadMask).unwrap();
        assert_eq!(doc.selection(), Some(expected.as_slice()));
        assert_eq!(doc.selection().unwrap().as_ptr(), selection_pointer);
        assert!(doc.undo());
        assert_eq!(doc.selection(), None);
        assert!(doc.redo());
        assert_eq!(doc.selection().unwrap().as_ptr(), selection_pointer);
        assert_eq!(doc.active_image().as_raw().as_ptr(), image_pointer);
        assert_eq!(doc.active_image().as_raw(), image_bytes.as_slice());
    }
}
#[test]
fn circular_selection_tracks_extrema_leaving_wide_windows_and_first_last_row() {
    for (width, height) in [(257, 7), (7, 257), (76, 71)] {
        let plane: Vec<f32> = (0..width * height)
            .map(|i: usize| {
                let x: usize = i % width;
                let y: usize = i / width;
                let ramp: usize = if y.is_multiple_of(2) { x } else { width - x };
                ((ramp + y * 7) % 301 + 1) as f32 / 305.0
            })
            .collect();
        for radius in [4, 9, 32] {
            for (edit, expected) in circular_cases(&plane, width, height, radius) {
                let mut doc: Document = Document::new(source(width as u32, height as u32)).unwrap();
                doc.edit(Edit::Coverage(plane.clone(), false)).unwrap();
                doc.edit(edit).unwrap();
                assert_eq!(doc.selection(), Some(expected.as_slice()));
            }
        }
    }
}
