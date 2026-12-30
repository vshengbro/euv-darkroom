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
fn coverage_preview_uses_raw_weights_on_hidden_layers_without_editing() -> Result<(), String> {
    let layer: Layer = Layer::new("hidden".into(), false, 0.125, Blend::Normal, source())?
        .with_mask(vec![0.25, 0.5, 1.0, 0.0, 0.75, 0.125], false)?;
    let mut doc: Document = Document::from_layers(vec![layer])?;
    doc.edit(Edit::Coverage(
        vec![1.0, 0.75, 0.5, 0.25, 0.125, 0.0],
        false,
    ))?;
    let saved: Vec<u8> = doc.encode()?;
    for (channel, expected) in [
        (CoverageChannel::Selection, [255, 191, 128, 64, 32, 0]),
        (CoverageChannel::Alpha, [0, 64, 128, 191, 255, 32]),
        (CoverageChannel::Mask, [64, 128, 255, 0, 191, 32]),
    ] {
        let gray = doc
            .coverage_preview(channel, 4096)?
            .ok_or("missing proof")?;
        assert_eq!(gray.dimensions(), (3, 2));
        for (pixel, value) in gray.pixels().zip(expected) {
            assert_eq!(pixel.0, [value, value, value, 255]);
        }
    }
    assert_eq!(doc.encode()?, saved);
    assert!(doc.undo());
    assert!(doc.selection().is_none());
    Ok(())
}

#[test]
fn coverage_preview_averages_fractional_footprints_and_last_edges() -> Result<(), String> {
    for (w, h) in [(5, 3), (3, 5)] {
        let image: Rgba32FImage = Rgba32FImage::from_fn(w, h, |x: u32, y: u32| {
            let on: bool = (x, y) == (1, 1) || (x, y) == (w - 1, h - 1);
            Rgba([1.0, 0.125, 0.5, if on { 1.0 } else { 0.0 }])
        });
        let weights: Vec<f32> = image.pixels().map(|p: &Rgba<f32>| p[3]).collect();
        let mut doc: Document = Document::from_layers(vec![
            Layer::new("ink".into(), true, 1.0, Blend::Normal, image)?
                .with_mask(weights.clone(), false)?,
        ])?;
        doc.edit(Edit::Coverage(weights, false))?;
        for channel in [
            CoverageChannel::Selection,
            CoverageChannel::Alpha,
            CoverageChannel::Mask,
        ] {
            let result = doc.coverage_preview(channel, 3)?.ok_or("missing plane")?;
            assert_eq!(result.dimensions(), if w > h { (3, 2) } else { (2, 3) });
            for (x, y, value) in [
                (0, 0, 34),
                (1, 0, 17),
                (2, 0, 0),
                (0, 1, 34),
                (1, 1, 17),
                (2, 1, 102),
            ] {
                let (u, v): (u32, u32) = if w > h { (x, y) } else { (y, x) };
                assert_eq!(result.get_pixel(u, v).0, [value, value, value, 255]);
            }
            let tiny = doc.coverage_preview(channel, 1)?.ok_or("empty proxy")?;
            assert_eq!(tiny.as_raw(), &[34, 34, 34, 255]);
        }
    }
    Ok(())
}

#[test]
fn coverage_preview_distinguishes_missing_channels_and_zero_weights() -> Result<(), String> {
    let mut doc: Document = Document::new(Rgba32FImage::new(257, 1))?;
    for channel in [CoverageChannel::Selection, CoverageChannel::Mask] {
        assert!(doc.coverage_preview(channel, 0).is_err());
        assert!(doc.coverage_preview(channel, 1)?.is_none());
    }
    doc.edit(Edit::Coverage(vec![0.0; 257], false))?;
    doc.edit(Edit::RevealSelection)?;
    assert!(doc.selection().is_none());
    doc.edit(Edit::LoadMask)?;
    for channel in [
        CoverageChannel::Selection,
        CoverageChannel::Alpha,
        CoverageChannel::Mask,
    ] {
        let proof = doc
            .coverage_preview(channel, 9)?
            .ok_or("zero channel omitted")?;
        assert_eq!(proof.dimensions(), (9, 1));
        assert!(proof.pixels().all(|p: &Rgba<u8>| p.0 == [0, 0, 0, 255]));
    }
    Ok(())
}

#[test]
fn coverage_preview_shading_preserves_alpha_and_inactive_storage() -> Result<(), String> {
    let mut doc: Document = Document::new(source())?;
    let mut proof = doc
        .coverage_preview(CoverageChannel::Alpha, 3)?
        .ok_or("alpha")?;
    let original = proof.clone();
    doc.shade_selection(&mut proof);
    assert_eq!(proof, original);
    doc.edit(Edit::Coverage(vec![1.0, 0.0, 0.5, 0.25, 0.75, 1.0], false))?;
    let mut proxy = doc
        .coverage_preview(CoverageChannel::Alpha, 1)?
        .ok_or("alpha")?;
    proxy.get_pixel_mut(0, 0).0 = [255, 128, 64, 37];
    doc.shade_selection(&mut proxy);
    assert_eq!(proxy.get_pixel(0, 0).0, [204, 102, 51, 37]);
    assert_eq!(doc.active_image(), &source());
    Ok(())
}

#[test]
fn plane_metrics_keep_hidden_alpha_disabled_mask_and_feather_separate() -> Result<(), String> {
    let layer: Layer = Layer::new("hidden".into(), false, 0.125, Blend::Normal, source())?
        .with_mask(vec![0.0, 0.0, 0.5, 0.0, 0.0, 0.25], false)?;
    let mut doc: Document = Document::from_layers(vec![layer])?;
    doc.edit(Edit::Coverage(vec![1.0, 0.0, 0.0, 0.25, 0.5, 0.0], false))?;
    let saved: Vec<u8> = doc.encode()?;
    let [Some(region), Some(alpha), Some(mask)] = doc.coverage_stats() else {
        return Err("missing plane".into());
    };
    assert_eq!(region.get_positive(), 3);
    assert_eq!(region.get_full(), 1);
    assert_eq!(region.get_area(), 1.75);
    assert_eq!(region.get_bounds(), Some([0, 0, 2, 2]));
    assert_eq!(region.get_center(), Some([2.0 / 7.0, 3.0 / 7.0]));
    assert_eq!(alpha.get_positive(), 5);
    assert_eq!(alpha.get_full(), 1);
    assert_eq!(alpha.get_area(), 2.625);
    assert_eq!(alpha.get_bounds(), Some([0, 0, 3, 2]));
    assert_eq!(alpha.get_center(), Some([20.0 / 21.0, 15.0 / 21.0]));
    assert_eq!(mask.get_positive(), 2);
    assert_eq!(mask.get_full(), 0);
    assert_eq!(mask.get_area(), 0.75);
    assert_eq!(mask.get_bounds(), Some([2, 0, 1, 2]));
    assert_eq!(mask.get_center(), Some([2.0, 1.0 / 3.0]));
    assert_eq!(doc.encode()?, saved);
    assert!(doc.undo());
    assert!(doc.selection().is_none());
    Ok(())
}

#[test]
fn plane_metrics_distinguish_missing_zero_and_subnormal_coverage() -> Result<(), String> {
    let mut doc: Document = Document::new(Rgba32FImage::new(7, 3))?;
    let [region, Some(alpha), mask] = doc.coverage_stats() else {
        return Err("alpha unavailable".into());
    };
    assert_eq!(region, None);
    assert_eq!(mask, None);
    assert_eq!(alpha.get_bounds(), None);
    assert_eq!(alpha.get_center(), None);
    assert_eq!(alpha.get_area(), 0.0);
    let mut control: Vec<f32> = vec![0.0; 21];
    control[20] = f32::from_bits(1);
    doc.edit(Edit::Coverage(control, false))?;
    let region = doc.coverage_stats()[0].ok_or("no tiny selection")?;
    assert_eq!(region.get_area(), f64::from(f32::from_bits(1)));
    assert_eq!(region.get_center(), Some([6.0, 2.0]));
    assert_eq!(region.get_bounds(), Some([6, 2, 1, 1]));
    assert_eq!(region.get_positive(), 1);
    Ok(())
}

#[test]
fn plane_metrics_do_not_lose_faint_edges_after_a_solid_block() -> Result<(), String> {
    let tiny: f32 = 2.0f32.powi(-40);
    let w: u32 = 257;
    let h: u32 = 129;
    let img: Rgba32FImage = Rgba32FImage::from_fn(w, h, |x: u32, y: u32| {
        Rgba([1.0, 0.0, 0.25, if y * w + x < 16384 { 1.0 } else { tiny }])
    });
    let doc: Document = Document::new(img)?;
    let stats = doc.coverage_stats()[1].ok_or("no alpha")?;
    assert_eq!(stats.get_positive(), u64::from(w * h));
    assert_eq!(stats.get_full(), 16384);
    assert_eq!(stats.get_bounds(), Some([0, 0, w, h]));
    let expected: f64 = 16384.0 + f64::from(w * h - 16384) * f64::from(tiny);
    assert!(
        (stats.get_area() - expected).abs() < 1e-11,
        "{} vs {expected}",
        stats.get_area()
    );
    Ok(())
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
