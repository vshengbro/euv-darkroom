use super::*;

fn solid(width: u32, height: u32, color: [f32; 4]) -> Rgba32FImage {
    Rgba32FImage::from_fn(width, height, |_: u32, _: u32| Rgba(color))
}

fn document() -> Document {
    Document::new(solid(2, 2, [1.0, 0.0, 0.0, 1.0])).unwrap()
}

#[test]
fn new_render_and_layer_edits() {
    let mut doc: Document = document();
    assert_eq!(doc.active(), 0);
    assert_eq!(doc.layers().len(), 1);
    assert_eq!(doc.active_image().width(), 2);
    doc.edit(Edit::Add("top".into(), solid(2, 2, [0.0, 0.0, 1.0, 0.5])))
        .unwrap();
    assert_eq!(doc.images().len(), 2);
    assert_eq!(doc.layers()[0].get_name_ref(), "Layer 1");
    let pixel: [f32; 4] = doc.render().get_pixel(0, 0).0;
    assert!((pixel[0] - 0.5).abs() < 1e-6);
    assert!((pixel[2] - 0.5).abs() < 1e-6);
    doc.edit(Edit::Select(0)).unwrap();
    doc.edit(Edit::Down).unwrap();
    assert_eq!(doc.active(), 0);
    doc.edit(Edit::Up).unwrap();
    assert_eq!(doc.active(), 1);
    doc.edit(Edit::Toggle).unwrap();
    assert!(!doc.layers()[1].get_visible());
    assert_eq!(doc.images().len(), 1);
}

#[test]
fn history_is_bounded_and_clone_is_independent() {
    let mut doc: Document = document();
    let mut clone: Document = doc.clone();
    doc.edit(Edit::Rename("changed".into())).unwrap();
    assert_eq!(clone.layers()[0].get_name_ref(), "Layer 1");
    assert_eq!(doc.layers()[0].get_name_ref(), "changed");
    for index in 0..200 {
        doc.edit(Edit::Rename(format!("layer {index}"))).unwrap();
    }
    let mut undos: usize = 0;
    while doc.undo() {
        undos += 1;
    }
    assert_eq!(undos, 63);
    assert!(doc.layers()[0].get_name_ref().starts_with("layer "));
    assert!(doc.redo());
    clone.edit(Edit::Rename("clone".into())).unwrap();
    assert!(doc.layers()[0].get_name_ref().starts_with("layer "));
}

#[test]
fn multiframe_import_and_align_are_single_transactions() {
    let mut doc: Document = document();
    doc.edit(Edit::AddMany(vec![
        ("a".into(), solid(2, 2, [0.0, 1.0, 0.0, 1.0])),
        ("b".into(), solid(2, 2, [0.0, 0.0, 1.0, 1.0])),
    ]))
    .unwrap();
    assert_eq!(doc.layers().len(), 3);
    assert_eq!(doc.active(), 2);
    assert!(doc.undo());
    assert_eq!(doc.layers().len(), 1);
    assert!(doc.redo());
    doc.edit(Edit::Toggle).unwrap();
    doc.edit(Edit::Toggle).unwrap();
    assert!(doc.edit(Edit::Align(vec![solid(2, 2, [1.0; 4])])).is_err());
    assert_eq!(doc.layers().len(), 3);
    doc.edit(Edit::Align(vec![
        solid(2, 2, [1.0; 4]),
        solid(2, 2, [0.5; 4]),
        solid(2, 2, [0.25; 4]),
    ]))
    .unwrap();
    assert_eq!(doc.images().len(), 3);
    assert_eq!(doc.images()[0].get_pixel(0, 0).0, [1.0; 4]);
    assert!(doc.undo());
    assert_eq!(doc.images()[0].get_pixel(0, 0).0, [1.0, 0.0, 0.0, 1.0]);
}

#[test]
fn owned_add_moves_the_image_through_history() {
    let mut doc: Document = document();
    let image: Rgba32FImage = solid(2, 2, [0.0, 1.0, 0.0, 1.0]);
    let pointer: *const f32 = image.as_raw().as_ptr();
    doc.edit(Edit::Add("top".into(), image)).unwrap();
    assert_eq!(doc.images()[1].as_raw().as_ptr(), pointer);
    assert!(doc.undo());
    assert_eq!(doc.images().len(), 1);
    assert!(doc.redo());
    assert_eq!(doc.images()[1].as_raw().as_ptr(), pointer);
}

#[test]
fn owned_add_many_moves_images_through_history() {
    let mut doc: Document = document();
    let first: Rgba32FImage = solid(2, 2, [0.0, 1.0, 0.0, 1.0]);
    let second: Rgba32FImage = solid(2, 2, [0.0, 0.0, 1.0, 1.0]);
    let first_pointer: *const f32 = first.as_raw().as_ptr();
    let second_pointer: *const f32 = second.as_raw().as_ptr();
    doc.edit(Edit::AddMany(vec![
        ("a".into(), first),
        ("b".into(), second),
    ]))
    .unwrap();
    assert_eq!(doc.images()[1].as_raw().as_ptr(), first_pointer);
    assert_eq!(doc.images()[2].as_raw().as_ptr(), second_pointer);
    assert!(doc.undo());
    assert_eq!(doc.images().len(), 1);
    assert!(doc.redo());
    assert_eq!(doc.images()[1].as_raw().as_ptr(), first_pointer);
    assert_eq!(doc.images()[2].as_raw().as_ptr(), second_pointer);
}

#[test]
fn invalid_add_many_rolls_back_the_entire_group() {
    let mut doc: Document = document();
    let original_pointer: *const f32 = doc.active_image().as_raw().as_ptr();
    let error: String = doc
        .edit(Edit::AddMany(vec![
            ("valid".into(), solid(2, 2, [0.0, 1.0, 0.0, 1.0])),
            ("wrong size".into(), Rgba32FImage::new(1, 1)),
        ]))
        .unwrap_err();
    assert_eq!(error, "added image dimensions do not match the document");
    assert_eq!(doc.images().len(), 1);
    assert_eq!(doc.active(), 0);
    assert_eq!(doc.layers()[0].get_name_ref(), "Layer 1");
    assert_eq!(doc.active_image().as_raw().as_ptr(), original_pointer);
    assert!(!doc.undo());
    assert!(!doc.redo());
}

#[test]
fn merge_down_preserves_the_composited_appearance() {
    let mut doc: Document = document();
    doc.edit(Edit::Opacity(0.5)).unwrap();
    doc.edit(Edit::Add("top".into(), solid(2, 2, [0.0, 0.0, 1.0, 1.0])))
        .unwrap();
    let before: Rgba32FImage = doc.render();
    doc.edit(Edit::MergeDown).unwrap();
    assert_eq!(doc.layers().len(), 1);
    assert_eq!(doc.active(), 0);
    assert_eq!(doc.render(), before);
}

#[test]
fn non_square_rotate_transforms_every_layer() {
    let mut doc: Document = Document::new(solid(3, 1, [1.0, 0.0, 0.0, 1.0])).unwrap();
    doc.edit(Edit::Add("top".into(), solid(3, 1, [0.0, 0.0, 1.0, 1.0])))
        .unwrap();
    doc.edit(Edit::Rotate).unwrap();
    assert_eq!(doc.active_image().dimensions(), (1, 3));
    assert!(
        doc.images()
            .iter()
            .all(|image: &&Rgba32FImage| image.dimensions() == (1, 3))
    );
    assert_eq!(doc.active_image().get_pixel(0, 2).0, [0.0, 0.0, 1.0, 1.0]);
}

#[test]
fn invalid_edits_do_not_mutate() {
    let mut doc: Document = document();
    assert!(doc.edit(Edit::Select(9)).is_err());
    assert!(doc.edit(Edit::Opacity(f32::NAN)).is_err());
    assert!(doc.edit(Edit::Resize(0, 2)).is_err());
    assert!(doc.edit(Edit::Crop(1, 1, 2, 2)).is_err());
    assert!(
        doc.edit(Edit::Add("wrong size".into(), Rgba32FImage::new(1, 1)))
            .is_err()
    );
    assert!(doc.edit(Edit::Delete).is_err());
    assert_eq!(doc.active_image().dimensions(), (2, 2));
    assert_eq!(doc.layers()[0].get_name_ref(), "Layer 1");
}

#[test]
fn raster_actions_and_selection_replace() {
    let mut doc: Document = document();
    doc.edit(Edit::Rect(0, 0, 1, 1)).unwrap();
    let selection: &[f32] = doc.selection().unwrap();
    assert_eq!(selection, &[1.0, 0.0, 0.0, 0.0]);
    doc.edit(Edit::Replace(solid(2, 2, [0.0, 1.0, 0.0, 1.0])))
        .unwrap();
    assert_eq!(doc.active_image().get_pixel(0, 0).0, [0.0, 1.0, 0.0, 1.0]);
    assert_eq!(doc.active_image().get_pixel(1, 0).0, [1.0, 0.0, 0.0, 1.0]);
    doc.edit(Edit::InvertSelection).unwrap();
    doc.edit(Edit::Feather(0.5)).unwrap();
    assert!(
        doc.selection()
            .unwrap()
            .iter()
            .all(|value: &f32| *value >= 0.0 && *value <= 1.0)
    );
    doc.edit(Edit::Rotate).unwrap();
    assert_eq!(doc.active_image().dimensions(), (2, 2));
    doc.edit(Edit::Resize(4, 3)).unwrap();
    assert_eq!(doc.active_image().dimensions(), (4, 3));
    doc.edit(Edit::Crop(1, 1, 2, 1)).unwrap();
    assert_eq!(doc.active_image().dimensions(), (2, 1));
    doc.edit(Edit::Deselect).unwrap();
    assert!(doc.selection().is_none());
    doc.edit(Edit::Flatten).unwrap();
    assert_eq!(doc.layers().len(), 1);
}

#[test]
fn three_partial_layers_keep_straight_rgb_between_composites() {
    let mut doc: Document = Document::new(solid(1, 1, [1.0, 0.0, 0.0, 0.5])).unwrap();
    doc.edit(Edit::Add("green".into(), solid(1, 1, [0.0, 1.0, 0.0, 0.5])))
        .unwrap();
    doc.edit(Edit::Add("blue".into(), solid(1, 1, [0.0, 0.0, 1.0, 0.5])))
        .unwrap();
    let p: [f32; 4] = doc.render().get_pixel(0, 0).0;
    for (value, expected) in p.into_iter().zip([1.0 / 7.0, 2.0 / 7.0, 4.0 / 7.0, 0.875]) {
        assert!((value - expected).abs() < 0.000001, "{p:?}");
    }
    let mut lone: Document = Document::new(solid(1, 1, [0.75, 0.4, -1.0, 0.5])).unwrap();
    lone.edit(Edit::Blend(Blend::Multiply)).unwrap();
    assert_eq!(lone.render(), *lone.active_image());
}

#[test]
fn independent_mask_preserves_source_and_undo_and_rejects_untracked_alignment() {
    let source: Rgba32FImage = solid(3, 2, [2.0, -0.4, 0.37, 0.625]);
    let mut doc: Document = Document::new(source.clone()).unwrap();
    doc.edit(Edit::Rect(0, 0, 1, 1)).unwrap();
    doc.edit(Edit::LayerMask).unwrap();
    assert_eq!(doc.active_image(), &source);
    assert_eq!(doc.render().get_pixel(0, 0).0[3], 0.0);
    assert_eq!(doc.render().get_pixel(1, 0).0[3], 0.625);
    let before: Document = doc.clone();
    doc.edit(Edit::ToggleMask).unwrap();
    assert_eq!(doc.render(), source);
    assert!(!doc.layers()[0].get_mask_enabled());
    assert!(doc.undo());
    assert_eq!(doc.render(), before.render());
    assert!(doc.redo());
    doc.edit(Edit::ToggleMask).unwrap();
    doc.edit(Edit::ReverseMask).unwrap();
    assert_eq!(doc.render().get_pixel(0, 0).0[3], 0.625);
    assert_eq!(doc.render().get_pixel(1, 0).0[3], 0.0);
    assert!(doc.edit(Edit::Align(vec![source.clone()])).is_err());
    doc.edit(Edit::RemoveMask).unwrap();
    assert_eq!(doc.render(), source);
    assert!(doc.layers()[0].mask().is_none());
    assert_eq!(before.layers()[0].mask().unwrap()[0], 0.0);
    assert_eq!(doc.active_image(), before.active_image());
}

#[test]
fn mask_tracks_geometry_and_bakes_only_once() {
    let mut doc: Document = Document::new(solid(3, 2, [0.3, 0.5, 1.0, 0.5])).unwrap();
    doc.edit(Edit::Rect(0, 0, 1, 1)).unwrap();
    doc.edit(Edit::LayerMask).unwrap();
    doc.edit(Edit::Rotate).unwrap();
    assert_eq!(
        doc.layers()[0].mask().unwrap(),
        &[1.0, 0.0, 1.0, 1.0, 1.0, 1.0]
    );
    doc.edit(Edit::FlipX).unwrap();
    assert_eq!(doc.layers()[0].mask().unwrap()[0], 0.0);
    doc.edit(Edit::Move(1, 0)).unwrap();
    assert_eq!(doc.layers()[0].mask().unwrap()[1], 0.0);
    doc.edit(Edit::Crop(1, 0, 1, 3)).unwrap();
    assert_eq!(doc.layers()[0].mask().unwrap(), &[0.0, 1.0, 1.0]);
    doc.edit(Edit::Resize(2, 6)).unwrap();
    let mask: &[f32] = doc.layers()[0].mask().unwrap();
    assert_eq!(mask.len(), 12);
    assert!(mask.iter().any(|x: &f32| *x > 0.0 && *x < 1.0));
    let before: Rgba32FImage = doc.render();
    doc.edit(Edit::ApplyMask).unwrap();
    assert_eq!(doc.render(), before);
    assert!(doc.layers()[0].mask().is_none());
    assert!(doc.undo());
    doc.edit(Edit::Duplicate).unwrap();
    let both: Rgba32FImage = doc.render();
    doc.edit(Edit::MergeDown).unwrap();
    assert_eq!(doc.render(), both);
    assert!(doc.layers()[0].mask().is_none());
}

#[test]
fn hide_and_reveal_brush_work_without_selection_and_honor_feathered_bounds() {
    let mut doc: Document = Document::new(solid(2, 1, [0.2, 0.1, 0.6, 0.8])).unwrap();
    doc.edit(Edit::Stroke(
        vec![(0.5, 0.5)],
        0.5,
        [0.5; 4],
        PaintTool::Mask,
    ))
    .unwrap();
    assert_eq!(doc.layers()[0].mask().unwrap(), &[0.5, 1.0]);
    assert_eq!(doc.render().get_pixel(0, 0).0[3], 0.4);
    doc.edit(Edit::Rect(0, 0, 1, 1)).unwrap();
    doc.edit(Edit::Stroke(
        vec![(0.5, 0.5)],
        3.0,
        [0.5; 4],
        PaintTool::Reveal,
    ))
    .unwrap();
    assert_eq!(doc.layers()[0].mask().unwrap(), &[0.75, 1.0]);
    doc.edit(Edit::Feather(1.0)).unwrap();
    doc.edit(Edit::LayerMask).unwrap();
    for (index, value) in doc.selection().unwrap().iter().enumerate() {
        assert_eq!(doc.layers()[0].mask().unwrap()[index], 1.0 - value);
    }
    assert_eq!(doc.active_image(), &solid(2, 1, [0.2, 0.1, 0.6, 0.8]));
}

#[test]
fn editable_curves_preserve_linear_headroom_and_compose_master_first() {
    let identity: [[f32; 5]; 4] = [[0.0, 0.25, 0.5, 0.75, 1.0]; 4];
    let src: Rgba32FImage = Rgba32FImage::from_fn(2, 1, |x: u32, _: u32| {
        if x == 0 {
            Rgba([0.25, 0.25, 0.25, 0.8])
        } else {
            Rgba([-0.2, 1.6, 3.0, 0.5])
        }
    });
    let mut doc: Document = Document::new(src.clone()).unwrap();
    let mut curves: [[f32; 5]; 4] = identity;
    curves[0][1] = 0.5;
    curves[1][2] = 0.75;
    doc.edit(Edit::Curves(curves)).unwrap();
    assert_eq!(doc.active_image(), &src);
    assert_eq!(doc.render().get_pixel(0, 0).0, [0.75, 0.5, 0.5, 0.8]);
    assert_eq!(doc.render().get_pixel(1, 0), src.get_pixel(1, 0));
    assert!(doc.undo());
    assert_eq!(doc.render(), src);
    assert!(doc.redo());
    let adjusted: Rgba32FImage = doc.render();
    doc.edit(Edit::Flatten).unwrap();
    assert_eq!(doc.render(), adjusted);
    assert_eq!(doc.layers()[0].curves(), identity);
    assert!(doc.undo());
    doc.edit(Edit::Curves(identity)).unwrap();
    assert_eq!(doc.render(), src);
    for value in [f32::NAN, -0.1, 1.01, f32::INFINITY] {
        curves[0][0] = value;
        assert!(doc.edit(Edit::Curves(curves)).is_err());
        assert_eq!(doc.render(), src);
    }
}

#[test]
fn curve_plot_interpolates_knots_without_overshooting_or_clipping_hdr() {
    let points: [f32; 5] = [0.05, 0.15, 0.8, 0.8, 0.95];
    let mut previous: f32 = 0.0;
    for i in 0..=1024 {
        let v: f32 = Layer::curve_value(points, i as f32 / 1024.0);
        assert!((previous..=1.0).contains(&v));
        if i % 256 == 0 {
            assert_eq!(v, points[i / 256]);
        }
        previous = v;
    }
    assert!((Layer::curve_value(points, 2.0) - 1.95).abs() < 0.00001);
    assert!((Layer::curve_value(points, -0.5) + 0.45).abs() < 0.00001);
}
#[test]
fn stack_is_a_single_reversible_edit_that_retains_the_original_pixels() {
    let mut doc: Document = document();
    doc.edit(Edit::Add(
        "second".into(),
        solid(2, 2, [1.0, 0.5, 0.1, 0.9]),
    ))
    .unwrap();
    doc.edit(Edit::Add(
        "excluded".into(),
        solid(2, 2, [0.3, 0.2, 0.0, 1.0]),
    ))
    .unwrap();
    doc.edit(Edit::Toggle).unwrap();
    doc.edit(Edit::Select(1)).unwrap();
    let before: Vec<u8> = doc.encode().unwrap();
    assert!(
        doc.edit(Edit::Stack("bad".into(), solid(1, 2, [1.0; 4])))
            .is_err()
    );
    assert_eq!(doc.encode().unwrap(), before);
    let image: Rgba32FImage = solid(2, 2, [1.5, -0.125, 0.5, 0.25]);
    doc.edit(Edit::Stack("result".into(), image.clone()))
        .unwrap();
    assert_eq!(doc.images().len(), 1);
    assert_eq!(doc.active(), 3);
    assert_eq!(doc.render(), image);
    let after: Vec<u8> = doc.encode().unwrap();
    assert!(doc.undo());
    assert_eq!(doc.encode().unwrap(), before);
    assert!(doc.redo());
    assert_eq!(doc.encode().unwrap(), after);
    let mut copy: Document = Document::decode(&after).unwrap();
    assert_eq!(copy.render(), image);
    copy.edit(Edit::Select(0)).unwrap();
    assert_eq!(*copy.active_image(), solid(2, 2, [1.0, 0.0, 0.0, 1.0]));
}
#[test]
fn trim_opaque_honors_mask_and_crops_every_layer_in_one_undo_step() {
    let marked: Rgba32FImage =
        Rgba32FImage::from_fn(7, 5, |x: u32, y: u32| Rgba([x as f32, y as f32, -0.5, 1.0]));
    let mut doc: Document = Document::new(marked).unwrap();
    let plane: Rgba32FImage = Rgba32FImage::from_fn(7, 5, |x: u32, y: u32| {
        let alpha: f32 = if x == 0 || y == 0 || x == 6 && y > 2 {
            0.9999
        } else {
            1.0
        };
        Rgba([2.0, -0.25, 0.0, alpha])
    });
    doc.edit(Edit::Add("stack".into(), plane)).unwrap();
    doc.edit(Edit::Rect(1, 1, 1, 4)).unwrap();
    doc.edit(Edit::LayerMask).unwrap();
    let before: Vec<u8> = doc.encode().unwrap();
    doc.edit(Edit::TrimOpaque).unwrap();
    assert_eq!(doc.active_image().dimensions(), (4, 4));
    assert_eq!(doc.layers()[1].mask().unwrap(), &[1.0; 16]);
    assert_eq!(doc.images()[0].get_pixel(0, 0).0, [2.0, 1.0, -0.5, 1.0]);
    assert!(doc.selection().is_none());
    let after: Vec<u8> = doc.encode().unwrap();
    assert!(doc.undo());
    assert_eq!(doc.encode().unwrap(), before);
    assert!(doc.redo());
    assert_eq!(doc.encode().unwrap(), after);
    let mut disabled: Document = Document::decode(&before).unwrap();
    disabled.edit(Edit::ToggleMask).unwrap();
    disabled.edit(Edit::TrimOpaque).unwrap();
    assert_eq!(disabled.active_image().dimensions(), (5, 4));
    assert_eq!(disabled.layers()[1].mask().unwrap()[0], 0.0);
    assert!(!disabled.layers()[1].get_mask_enabled());
}
#[test]
fn trim_is_no_op_on_full_coverage_and_rejects_empty_without_history() {
    for alpha in [0.0, 0.99999994, 1.0] {
        let mut doc: Document = Document::new(solid(5, 3, [-0.1, 0.5, 2.0, alpha])).unwrap();
        let original: Vec<u8> = doc.encode().unwrap();
        let result: Result<(), String> = doc.edit(Edit::TrimOpaque);
        assert_eq!(result.is_ok(), alpha == 1.0);
        assert!(!doc.undo());
        assert_eq!(doc.encode().unwrap(), original);
    }
}

#[test]
fn trim_matches_exhaustive_area_and_tie_breaks_for_all_three_by_three_masks() {
    for bits in 0u32..512 {
        let input: Rgba32FImage = Rgba32FImage::from_fn(3, 3, |x: u32, y: u32| {
            Rgba([x as f32, y as f32, 2.0, ((bits >> (y * 3 + x)) & 1) as f32])
        });
        let mut area: u32 = 0;
        let mut bounds: (u32, u32, u32, u32) = (0, 0, 0, 0);
        for y in 0..3 {
            for x in 0..3 {
                for w in (1..=3 - x).rev() {
                    for h in 1..=3 - y {
                        if w * h > area
                            && (y..y + h).all(|j: u32| {
                                (x..x + w).all(|i: u32| input.get_pixel(i, j)[3] == 1.0)
                            })
                        {
                            area = w * h;
                            bounds = (x, y, w, h);
                        }
                    }
                }
            }
        }
        let mut doc: Document = Document::new(input).unwrap();
        let result: Result<(), String> = doc.edit(Edit::TrimOpaque);
        if area == 0 {
            assert!(result.is_err());
        } else {
            result.unwrap();
            let out: &Rgba32FImage = doc.active_image();
            let first: &Rgba<f32> = out.get_pixel(0, 0);
            assert_eq!(
                (first[0] as u32, first[1] as u32, out.width(), out.height()),
                bounds,
                "mask {bits:09b}"
            );
            assert!(out.pixels().all(|p: &Rgba<f32>| p[3] == 1.0));
        }
    }
}

#[test]
fn trim_is_consistent_for_wide_panoramas_and_single_scan_lines() {
    for (width, height) in [(601, 1), (601, 9), (1, 601)] {
        let input: Rgba32FImage = Rgba32FImage::from_fn(width, height, |x: u32, y: u32| {
            let along: u32 = x.max(y);
            let valid: bool = (74..584).contains(&along);
            Rgba([x as f32, y as f32, 2.0, if valid { 1.0 } else { 0.0 }])
        });
        let mut doc: Document = Document::new(input).unwrap();
        doc.edit(Edit::TrimOpaque).unwrap();
        assert_eq!(
            doc.active_image().dimensions(),
            if width == 1 { (1, 510) } else { (510, height) }
        );
        let origin: &Rgba<f32> = doc.active_image().get_pixel(0, 0);
        assert_eq!(origin[0] + origin[1], 74.0);
    }
}
#[test]
fn visibility_shortcuts_isolate_one_layer_or_the_others_without_discarding_masks() {
    let mut doc: Document = document();
    doc.edit(Edit::LayerMask).unwrap();
    doc.edit(Edit::Add(
        "second".into(),
        solid(2, 2, [1.5, 0.2, 0.2, 0.5]),
    ))
    .unwrap();
    doc.edit(Edit::Add(
        "third".into(),
        solid(2, 2, [0.2, 0.5, 0.9, 0.25]),
    ))
    .unwrap();
    doc.edit(Edit::Select(1)).unwrap();
    let before: Vec<u8> = doc.encode().unwrap();
    doc.edit(Edit::Solo).unwrap();
    assert_eq!(doc.images().len(), 1);
    assert_eq!(&doc.render(), doc.active_image());
    doc.edit(Edit::Others).unwrap();
    assert_eq!(doc.active(), 1);
    assert_eq!(doc.images().len(), 2);
    assert!(!doc.layers()[1].get_visible());
    assert_eq!(doc.layers()[0].mask().unwrap(), &[1.0; 4]);
    assert!(doc.undo());
    assert!(doc.undo());
    assert_eq!(doc.encode().unwrap(), before);
    let mut base: Document = document();
    assert!(base.edit(Edit::Others).is_err());
    assert!(!base.undo());
}
#[test]
fn curve_white_point_returns_the_exact_control_and_preserves_hdr_distance() {
    for end in [0.05_f32, f32::EPSILON / 8.0, 0.0, 0.95, 1.0, -0.0] {
        let knots: [f32; 5] = [0.0, 0.1, 0.45, 0.7, end];
        assert_eq!(Layer::curve_value(knots, 1.0).to_bits(), end.to_bits());
        for input in [1.0 + f32::EPSILON, 1.25, 1.5, 2.0, 4.0] {
            let expected: f32 = (f64::from(input) - 1.0 + f64::from(end)) as f32;
            assert_eq!(
                Layer::curve_value(knots, input).to_bits(),
                expected.to_bits()
            );
        }
    }
}

#[test]
fn curve_white_point_matches_render_history_and_reopened_project() {
    let image: Rgba32FImage = solid(1, 1, [1.0, 1.0, 1.0, 1.0]);
    let mut doc: Document = Document::new(image.clone()).unwrap();
    let mut curves: [[f32; 5]; 4] = [[0.0, 0.25, 0.5, 0.75, 1.0]; 4];
    curves[1][4] = 0.05;
    curves[2][4] = f32::EPSILON / 8.0;
    doc.edit(Edit::Curves(curves)).unwrap();
    let expected: Rgba32FImage = solid(1, 1, [0.05, f32::EPSILON / 8.0, 1.0, 1.0]);
    assert_eq!(doc.render(), expected);
    assert_eq!(doc.active_image(), &image);
    assert!(doc.undo());
    assert_eq!(doc.render(), image);
    assert!(doc.redo());
    assert_eq!(doc.render(), expected);
    let reopened: Document = Document::decode(&doc.encode().unwrap()).unwrap();
    assert_eq!(reopened.render(), expected);
    assert_eq!(reopened.active_image(), &image);
}
