use super::*;

fn solid(width: u32, height: u32, color: [f32; 4]) -> Rgba32FImage {
    Rgba32FImage::from_fn(width, height, |_: u32, _: u32| Rgba(color))
}

fn document() -> Document {
    Document::new(solid(2, 2, [1.0, 0.0, 0.0, 1.0])).unwrap()
}

#[test]
fn color_selection_uses_unclipped_composite_soft_edges_and_visible_alpha() -> Result<(), String> {
    let mut base: Rgba32FImage = solid(7, 1, [1.5, -0.25, 0.125, 1.0]);
    base.put_pixel(1, 0, Rgba([1.625, -0.25, 0.25, 0.25]));
    base.put_pixel(2, 0, Rgba([1.5, 0.0, 0.125, 1.0]));
    base.put_pixel(3, 0, Rgba([1.5, -0.25, 0.5, 1.0]));
    base.put_pixel(4, 0, Rgba([1.5, -0.25, 0.125, 0.0]));
    let mut top: Rgba32FImage = solid(7, 1, [2.5, -0.25, 0.125, 0.0]);
    top.put_pixel(5, 0, Rgba([2.5, -0.25, 0.125, 1.0]));
    top.put_pixel(6, 0, Rgba([2.5, -0.25, 0.125, 1.0]));
    let mut doc: Document = Document::from_layers(vec![
        Layer::new("base".into(), true, 1.0, Blend::Normal, base)?,
        Layer::new("light".into(), true, 0.5, Blend::Normal, top)?
            .with_mask(vec![1.0, 1.0, 1.0, 1.0, 1.0, 0.5, 1.0], true)?,
        Layer::new(
            "hidden".into(),
            false,
            1.0,
            Blend::Normal,
            solid(7, 1, [1.0; 4]),
        )?,
    ])?;
    let original: Vec<u8> = doc.encode()?;
    let pixels: Rgba32FImage = doc.render();
    doc.edit(Edit::ColorRange(
        (0, 0),
        0.125,
        0.25,
        ColorScope::All,
        SelectionOp::Replace,
    ))?;
    assert_eq!(
        doc.selection().ok_or("missing coverage")?,
        &[1.0, 1.0, 0.5, 0.0, 0.0, 0.5, 0.0]
    );
    assert_eq!(doc.render(), pixels);
    let saved: Vec<u8> = doc.encode()?;
    assert_eq!(Document::decode(&saved)?.selection(), doc.selection());
    assert!(doc.undo());
    assert_eq!(doc.encode()?, original);
    assert!(doc.redo());
    assert_eq!(doc.encode()?, saved);
    Ok(())
}

#[test]
fn color_selection_follows_only_four_connected_positive_weights_before_combining()
-> Result<(), String> {
    let mut img: Rgba32FImage = solid(7, 3, [0.75, 0.25, 0.0, 1.0]);
    for (x, y) in [(6, 0), (0, 1), (2, 1), (3, 2), (6, 1), (4, 1)] {
        img.put_pixel(x, y, Rgba([0.0, 0.25, 0.0, 1.0]));
    }
    img.put_pixel(1, 1, Rgba([0.125, 0.25, 0.0, 1.0]));
    img.put_pixel(3, 1, Rgba([0.0, 0.25, 0.0, 0.0]));
    let mut doc: Document = Document::new(img)?;
    let mut previous: Vec<f32> = vec![0.25; 21];
    previous[7] = 0.0;
    previous[8] = 0.75;
    doc.edit(Edit::Coverage(previous.clone(), false))?;
    for (mode, row, other) in [
        (SelectionOp::Replace, [1.0, 0.5, 1.0], 0.0),
        (SelectionOp::Add, [1.0, 0.75, 1.0], 0.25),
        (SelectionOp::Intersect, [0.0, 0.375, 0.25], 0.0),
        (SelectionOp::Subtract, [0.0, 0.375, 0.0], 0.25),
    ] {
        doc.edit(Edit::ColorRange(
            (0, 1),
            0.0,
            0.25,
            ColorScope::Connected,
            mode,
        ))?;
        let mut expected: Vec<f32> = vec![other; 21];
        expected[7..10].copy_from_slice(&row);
        assert_eq!(doc.selection(), Some(expected.as_slice()));
        assert!(doc.undo());
        assert_eq!(doc.selection(), Some(previous.as_slice()));
    }
    doc.edit(Edit::ColorRange(
        (0, 1),
        0.0,
        0.0,
        ColorScope::Connected,
        SelectionOp::Replace,
    ))?;
    assert_eq!(
        doc.selection().ok_or("missing mask")?.iter().sum::<f32>(),
        1.0
    );
    Ok(())
}

#[test]
fn color_selection_errors_leave_project_and_redo_untouched() -> Result<(), String> {
    let mut image: Rgba32FImage = solid(3, 1, [3.0, 0.0, -0.5, 1.0]);
    image.put_pixel(1, 0, Rgba([3.0, 0.0, -0.5, 0.0]));
    image.put_pixel(2, 0, Rgba([1.0, 0.0, 0.0, 1.0]));
    let mut doc: Document = Document::new(image)?;
    let scope: ColorScope = ColorScope::All;
    assert!(
        doc.edit(Edit::ColorRange((0, 0), 0.0, 0.0, scope, SelectionOp::Add))
            .is_err()
    );
    doc.edit(Edit::Rect(0, 0, 1, 1))?;
    let prior: Vec<u8> = doc.encode()?;
    doc.edit(Edit::Deselect)?;
    assert!(doc.undo());
    for action in [
        Edit::ColorRange((0, 0), 0.0, 0.0, scope, SelectionOp::Subtract),
        Edit::ColorRange((2, 0), 0.0, 0.0, scope, SelectionOp::Intersect),
        Edit::ColorRange((1, 0), 0.0, 0.0, scope, SelectionOp::Replace),
        Edit::ColorRange((0, 1), 0.0, 0.0, scope, SelectionOp::Replace),
        Edit::ColorRange((u32::MAX, 0), 0.0, 0.0, scope, SelectionOp::Replace),
        Edit::ColorRange((0, 0), -0.01, 0.0, scope, SelectionOp::Replace),
        Edit::ColorRange((0, 0), f32::NAN, 0.0, scope, SelectionOp::Replace),
        Edit::ColorRange((0, 0), 0.0, f32::INFINITY, scope, SelectionOp::Replace),
        Edit::ColorRange((0, 0), 0.5, 1.25, scope, SelectionOp::Replace),
    ] {
        assert!(doc.edit(action).is_err());
        assert_eq!(doc.encode()?, prior);
    }
    assert!(doc.redo());
    assert!(doc.selection().is_none());
    Ok(())
}

#[test]
fn color_selection_fills_thin_regions_and_paths_across_chunk_boundaries() -> Result<(), String> {
    for (w, h) in [(1, 32769), (32769, 1), (257, 129), (129, 257), (1, 1)] {
        let image: Rgba32FImage = Rgba32FImage::from_fn(w, h, |x: u32, y: u32| {
            let open: bool = w == 1
                || y.is_multiple_of(2)
                || (y % 4 == 1 && x == 0)
                || (y % 4 == 3 && x == w - 1);
            Rgba([if open { 0.0 } else { 1.0 }, 0.0, 0.0, 1.0])
        });
        let mut doc: Document = Document::new(image)?;
        doc.edit(Edit::ColorRange(
            (w - 1, 0),
            0.0,
            0.0,
            ColorScope::Connected,
            SelectionOp::Replace,
        ))?;
        let mask: &[f32] = doc.selection().ok_or("missing connected selection")?;
        for (v, p) in mask.iter().zip(doc.active_image().pixels()) {
            assert_eq!(*v, 1.0 - p[0]);
        }
    }
    Ok(())
}

#[test]
fn meter_accounts_for_alpha_and_feather_without_clamping_hdr_or_counting_hidden_rgb()
-> Result<(), String> {
    let mut image: Rgba32FImage = solid(4, 1, [32.0, 64.0, 128.0, 0.0]);
    image.put_pixel(0, 0, Rgba([2.0, 0.0, -1.0, 0.5]));
    image.put_pixel(1, 0, Rgba([0.0, 1.0, 0.5, 1.0]));
    image.put_pixel(2, 0, Rgba([8.0, 4.0, -2.0, 0.25]));
    let mut doc: Document = Document::new(image)?;
    assert!(doc.meter().get_selection().is_none());
    let whole: LightStats = doc.meter().get_canvas().ok_or("no global measurement")?;
    assert_eq!(whole.get_count(), 3);
    assert_eq!(whole.get_weight(), 1.75);
    assert!((whole.get_mean()[0] - 12.0 / 7.0).abs() < 1e-12);
    doc.edit(Edit::Coverage(vec![1.0, 0.25, 0.0, 1.0], false))?;
    let selected: LightStats = doc.meter().get_selection().ok_or("no selected samples")?;
    assert_eq!(selected.get_count(), 2);
    assert_eq!(selected.get_weight(), 0.75);
    let a: [f64; 4] = [2.0, 0.0, -1.0, 0.353];
    let b: [f64; 4] = [0.0, 1.0, 0.5, 0.7513];
    for i in 0..4 {
        let avg: f64 = (2.0 * a[i] + b[i]) / 3.0;
        let sigma: f64 = ((2.0 * (a[i] - avg).powi(2) + (b[i] - avg).powi(2)) / 3.0).sqrt();
        assert!((selected.get_mean()[i] - avg).abs() < 1e-12);
        assert!((selected.get_stddev()[i] - sigma).abs() < 1e-12);
        assert!((selected.get_minimum()[i] - a[i].min(b[i])).abs() < 1e-12);
        assert!((selected.get_maximum()[i] - a[i].max(b[i])).abs() < 1e-12);
    }
    assert_eq!(doc.meter().get_canvas(), Some(whole));
    assert_eq!(doc.selection(), Some(&[1.0, 0.25, 0.0, 1.0][..]));
    Ok(())
}

#[test]
fn meter_keeps_the_contribution_of_a_faint_hdr_sample_in_either_order() -> Result<(), String> {
    for (width, height) in [(2, 1), (257, 129), (129, 257)] {
        for reverse in [true, false] {
            let mut image: Rgba32FImage = solid(width, height, [4.0, 0.0, 0.0, 0.0]);
            let (a, b): (u32, u32) = if reverse {
                (width * height - 1, 0)
            } else {
                (0, width * height - 1)
            };
            image.put_pixel(
                a % width,
                a / width,
                Rgba([2.0_f32.powi(70), -2.0_f32.powi(70), 1.0, 2.0_f32.powi(-35)]),
            );
            image.put_pixel(b % width, b / width, Rgba([0.0, 0.0, 1.0, 1.0]));
            let mut doc: Document = Document::new(image)?;
            let mut mask: Vec<f32> = vec![0.0; (width * height) as usize];
            mask[a as usize] = 2.0_f32.powi(-35);
            mask[b as usize] = 1.0;
            doc.edit(Edit::Coverage(mask, false))?;
            let result: LightStats = doc.meter().get_selection().ok_or("lost active samples")?;
            assert_eq!(result.get_count(), 2);
            assert_eq!(result.get_mean()[..3], [1.0, -1.0, 1.0]);
            assert_eq!(
                result.get_stddev()[..3],
                [2.0_f64.powi(35), 2.0_f64.powi(35), 0.0]
            );
        }
    }
    Ok(())
}

#[test]
fn meter_compares_both_regions_of_the_same_masked_composite_across_block_edges()
-> Result<(), String> {
    let mut base: Rgba32FImage = solid(257, 129, [0.25, 0.25, 0.25, 1.0]);
    let mut mask: Vec<f32> = vec![0.0; 257 * 129];
    for i in [16_383_usize, 16_384, 257 * 129 - 1] {
        base.put_pixel(
            (i % 257) as u32,
            (i / 257) as u32,
            Rgba([1.0, 1.0, 1.0, 1.0]),
        );
        mask[i] = 0.5;
    }
    let mut doc: Document = Document::from_layers(vec![
        Layer::new("base".into(), true, 1.0, Blend::Normal, base)?,
        Layer::new(
            "paint".into(),
            true,
            0.5,
            Blend::Normal,
            solid(257, 129, [0.0, 0.0, 0.0, 1.0]),
        )?,
        Layer::new(
            "hidden".into(),
            false,
            1.0,
            Blend::Normal,
            solid(257, 129, [8.0, 8.0, 8.0, 1.0]),
        )?,
    ])?;
    doc.edit(Edit::Coverage(mask, false))?;
    let saved: Vec<u8> = doc.encode()?;
    let meter: LightMeter = doc.meter();
    let canvas: LightStats = meter.get_canvas().ok_or("missing canvas")?;
    let selected: LightStats = meter.get_selection().ok_or("missing selection")?;
    assert_eq!(canvas.get_count(), 257 * 129);
    let f: f64 = 3.0 / (257.0 * 129.0);
    assert!((canvas.get_mean()[3] - (0.125 + 0.375 * f)).abs() < 1e-12);
    assert!((canvas.get_stddev()[3] - 0.375 * (f * (1.0 - f)).sqrt()).abs() < 1e-12);
    assert_eq!(selected.get_count(), 3);
    assert_eq!(selected.get_weight(), 1.5);
    assert_eq!(selected.get_mean(), [0.5; 4]);
    assert_eq!(selected.get_stddev(), [0.0; 4]);
    assert_eq!(doc.encode()?, saved);
    assert_eq!(doc.meter(), meter);
    Ok(())
}

#[test]
fn sample_composite_preserves_hdr_and_distinguishes_transparent_from_outside() -> Result<(), String>
{
    let mut image: Rgba32FImage = solid(5, 3, [0.0, 0.0, 0.0, 0.0]);
    image.put_pixel(3, 1, Rgba([2.25, 0.25, -0.5, 0.5]));
    let mut mask: Vec<f32> = vec![0.0; 15];
    mask[8] = 0.375;
    let layer: Layer =
        Layer::new("HDR".into(), true, 0.5, Blend::Normal, image)?.with_mask(mask, true)?;
    let mut doc: Document = Document::from_layers(vec![layer])?;
    doc.edit(Edit::Rect(0, 0, 1, 1))?;
    let before: (usize, usize) = doc.history_position();
    assert_eq!(
        doc.sample_composite(3, 1),
        Some([2.25, 0.25, -0.5, 0.09375])
    );
    assert_eq!(doc.sample_composite(1, 2), Some([0.0; 4]));
    for (x, y) in [(1, 3), (5, 0), (u32::MAX, u32::MAX)] {
        assert_eq!(doc.sample_composite(x, y), None);
    }
    assert_eq!(doc.history_position(), before);
    doc.edit(Edit::Toggle)?;
    assert_eq!(doc.sample_composite(3, 1), Some([0.0; 4]));
    assert!(doc.undo());
    assert_eq!(
        doc.sample_composite(3, 1),
        Some([2.25, 0.25, -0.5, 0.09375])
    );
    Ok(())
}

#[test]
fn sample_composite_matches_render_through_curves_masks_and_nested_clipping() -> Result<(), String>
{
    let base: Rgba32FImage = Rgba32FImage::from_fn(5, 3, |x: u32, y: u32| {
        Rgba([x as f32 * 0.25, y as f32 * 0.25, 0.1, (x + y) as f32 / 6.0])
    });
    let mid: Rgba32FImage = solid(5, 3, [0.3, 0.8, 0.2, 0.65]);
    let top: Rgba32FImage = solid(5, 3, [0.25, 0.5, 0.7, 0.75]);
    let mut curves: [[f32; 5]; 4] = [[0.0, 0.25, 0.5, 0.75, 1.0]; 4];
    curves[0][1] = 0.4;
    curves[2][2] = 0.7;
    for (visible, opacity) in [(true, 0.8), (true, 0.0), (false, 0.8)] {
        let mut doc: Document = Document::from_layers(vec![
            Layer::new("base".into(), true, 0.7, Blend::Normal, base.clone())?
                .with_mask(vec![0.6; 15], true)?,
            Layer::new(
                "middle".into(),
                visible,
                opacity,
                Blend::Screen,
                mid.clone(),
            )?
            .with_mask(vec![0.0; 15], false)?
            .with_clipped(true),
            Layer::new("top".into(), true, 0.85, Blend::Multiply, top.clone())?
                .with_mask(vec![0.7; 15], true)?
                .with_clipped(true),
        ])?;
        doc.edit(Edit::Curves(curves))?;
        let rendered: Rgba32FImage = doc.render();
        for (x, y, pixel) in rendered.enumerate_pixels() {
            assert_eq!(
                doc.sample_composite(x, y)
                    .map(|rgba: [f32; 4]| rgba.map(f32::to_bits)),
                Some(pixel.0.map(f32::to_bits)),
                "{x},{y} middle visible={visible}, opacity={opacity}"
            );
        }
    }
    Ok(())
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
fn visible_replacement_moves_buffers_without_applying_the_scoring_selection() {
    let mut doc: Document = document();
    doc.edit(Edit::Add("skip".into(), solid(2, 2, [0.75; 4])))
        .unwrap();
    doc.edit(Edit::Toggle).unwrap();
    doc.edit(Edit::Add("other".into(), solid(2, 2, [0.25; 4])))
        .unwrap();
    doc.edit(Edit::Rect(0, 0, 1, 1)).unwrap();
    let before: Vec<u8> = doc.encode().unwrap();
    let hidden = |d: &Document| -> *const f32 {
        let mut copy: Document = d.clone();
        copy.edit(Edit::Select(1)).unwrap();
        copy.active_image().as_raw().as_ptr()
    };
    let skipped: *const f32 = hidden(&doc);
    let bottom: Rgba32FImage = solid(2, 2, [0.375; 4]);
    let top: Rgba32FImage = solid(2, 2, [1.25, -0.125, 0.1, 0.5]);
    let pointers: [*const f32; 2] = [bottom.as_raw().as_ptr(), top.as_raw().as_ptr()];
    doc.edit(Edit::Align(vec![bottom, top])).unwrap();
    assert_eq!(doc.images()[1].get_pixel(1, 1).0, [1.25, -0.125, 0.1, 0.5]);
    assert_eq!(doc.selection().unwrap(), [1.0, 0.0, 0.0, 0.0]);
    assert_eq!(hidden(&doc), skipped);
    assert!(doc.undo());
    assert_eq!(doc.encode().unwrap(), before);
    assert!(doc.redo());
    for (image, pointer) in doc.images().iter().zip(pointers) {
        assert!(
            image.as_raw().as_ptr() == pointer,
            "full image copied while replacing visible layers"
        );
    }
}

#[test]
fn hidden_source_borrows_ungraded_pixels_without_reactivating_a_layer() {
    let mut doc: Document = document();
    let p: *const f32 = doc.active_image().as_raw().as_ptr();
    doc.edit(Edit::Curves([[0.0; 5]; 4])).unwrap();
    doc.edit(Edit::Stack("Stack".into(), solid(2, 2, [0.25; 4])))
        .unwrap();
    let before: Vec<u8> = doc.encode().unwrap();
    let original: &Rgba32FImage = doc.layers()[0].source_image();
    assert_eq!(original.as_raw().as_ptr(), p);
    assert_eq!(original.get_pixel(0, 0).0, [1.0, 0.0, 0.0, 1.0]);
    assert_eq!(
        doc.layers()[0].graded_image().get_pixel(0, 0).0,
        [0.0, 0.0, 0.0, 1.0]
    );
    assert_eq!(doc.images().len(), 1);
    assert_eq!(doc.encode().unwrap(), before);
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

#[test]
fn duplicate_keeps_a_distinct_suffix_for_maximum_length_unicode_names() {
    let mut doc: Document = document();
    let original: String = format!("{}X", "星".repeat(341));
    doc.edit(Edit::Rename(original.clone())).unwrap();
    doc.edit(Edit::Duplicate).unwrap();
    let copy: &str = doc.layers()[1].get_name_ref();
    assert_eq!(copy, format!("{} copy", "星".repeat(339)));
    assert_eq!(doc.layers()[0].get_name_ref(), &original);
    assert!(doc.undo());
    assert_eq!(doc.layers()[0].get_name_ref(), &original);
}

#[test]
fn history_jump_restores_selection_and_retains_redo_until_a_new_edit() {
    let mut doc: Document = document();
    assert_eq!(doc.history_position(), (0, 1));
    doc.edit(Edit::Rect(1, 0, 1, 1)).unwrap();
    doc.edit(Edit::Duplicate).unwrap();
    doc.edit(Edit::Opacity(0.25)).unwrap();
    let copy: Document = doc.clone();
    assert!(doc.seek_history(1));
    assert_eq!(doc.history_position(), (1, 4));
    assert_eq!(doc.layers().len(), 1);
    assert_eq!(doc.selection().unwrap(), &[0.0, 1.0, 0.0, 0.0]);
    for invalid in [1, 4, usize::MAX] {
        assert!(!doc.seek_history(invalid));
    }
    assert!(doc.seek_history(3));
    assert_eq!(doc.layers()[1].get_opacity(), 0.25);
    assert!(doc.seek_history(0));
    assert!(doc.selection().is_none());
    doc.edit(Edit::Rename("branch".into())).unwrap();
    assert_eq!(doc.history_position(), (1, 2));
    assert!(!doc.redo());
    assert_eq!(copy.history_position(), (3, 4));
    assert_eq!(copy.layers()[1].get_opacity(), 0.25);
}
