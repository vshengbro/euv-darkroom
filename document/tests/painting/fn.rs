use super::*;

#[test]
fn reduced_preview_preserves_tiny_filter_outputs_and_black_samples() -> Result<(), String> {
    let mut doc: Document = Document::new(Rgba32FImage::from_pixel(
        2,
        1,
        Rgba([65_504.0, 0.0, 1.0, 1.0]),
    ))?;
    doc.edit(Edit::Rect(0, 0, 2, 1))?;
    let expected: [f32; 4] = [2.0_f32.powi(-60), 0.125, 0.0, 1.0];
    let mut proxy: Document = doc.preview_filtered(1, |_: &Rgba32FImage| {
        Ok(Rgba32FImage::from_pixel(1, 1, Rgba(expected)))
    })?;
    assert_eq!(proxy.render().get_pixel(0, 0).0, expected);
    assert!(!proxy.undo());
    Ok(())
}

#[test]
fn reduced_preview_rejects_bad_filter_results_and_protects_the_original() -> Result<(), String> {
    let mut doc: Document =
        Document::new(Rgba32FImage::from_pixel(4, 1, Rgba([0.5, 0.1, 0.0, 0.5])))?;
    doc.edit(Edit::Coverage(vec![1.0, 0.0, 0.5, 0.25], false))?;
    doc.edit(Edit::Curves([[0.0, 0.7, 0.8, 0.9, 1.0]; 4]))?;
    let before: Vec<u8> = doc.encode()?;
    for edge in [1, 4] {
        let identity: Document =
            doc.preview_filtered(edge, |raw: &Rgba32FImage| Ok(raw.clone()))?;
        assert_eq!(identity.render(), doc.preview_proxy(edge)?.render());
        assert!(
            doc.preview_filtered(edge, |_: &Rgba32FImage| Ok(Rgba32FImage::new(3, 1)))
                .is_err()
        );
        assert!(
            doc.preview_filtered(edge, |_: &Rgba32FImage| Err(String::from("filter failed")))
                .is_err()
        );
        assert!(
            doc.preview_filtered(edge, |raw: &Rgba32FImage| {
                let mut bad: Rgba32FImage = raw.clone();
                bad.get_pixel_mut(0, 0)[0] = f32::NAN;
                Ok(bad)
            })
            .is_err()
        );
    }
    assert_eq!(before, doc.encode()?);
    Ok(())
}

#[test]
fn reduced_preview_keeps_fractional_mask_and_master_channel_order() -> Result<(), String> {
    let mut doc: Document = Document::new(Rgba32FImage::from_fn(3, 1, |x: u32, _: u32| {
        Rgba(match x {
            0 => [1.5, 0.25, 0.0, 0.5],
            1 => [0.25, 0.125, 0.75, 1.0],
            _ => [39.0, 99.0, 59.0, 1.0],
        })
    }))?;
    doc.edit(Edit::Coverage(vec![1.0, 0.25, 0.0], false))?;
    doc.edit(Edit::RevealSelection)?;
    doc.edit(Edit::Opacity(0.5))?;
    doc.edit(Edit::Curves([
        [0.0, 0.125, 0.9, 0.95, 1.0],
        [0.0, 0.3, 0.7, 0.9, 1.0],
        [0.0, 0.9, 0.25, 0.8, 0.7],
        [0.1, 0.5, 0.6, 0.0, 0.9],
    ]))?;
    for enabled in [true, false] {
        if !enabled {
            doc.edit(Edit::ToggleMask)?;
        }
        let before: Vec<u8> = doc.encode()?;
        let full: Rgba32FImage = doc.render();
        let small: Rgba32FImage = doc.preview_proxy(2)?.render();
        assert_eq!(small.dimensions(), (2, 1));
        for x in 0..2 {
            let end: [f32; 4] = full.get_pixel(2 * x, 0).0;
            let mid: [f32; 4] = full.get_pixel(1, 0).0;
            let actual: [f32; 4] = small.get_pixel(x, 0).0;
            let alpha: f32 = 2.0 * end[3] + mid[3];
            assert!((actual[3] - alpha / 3.0).abs() < 1.0e-6);
            for c in 0..3 {
                let expected: f32 = (2.0 * end[c] * end[3] + mid[c] * mid[3]) / alpha;
                assert!((actual[c] - expected).abs() <= 1.0e-6 * expected.abs().max(1.0));
            }
        }
        assert_eq!(doc.encode()?, before);
    }
    Ok(())
}

#[test]
fn reduced_preview_exposure_filters_raw_before_curves_and_uses_original_selection()
-> Result<(), String> {
    let mut doc: Document = Document::new(Rgba32FImage::from_fn(4, 1, |x: u32, _: u32| {
        let v: f32 = if x.is_multiple_of(2) { 0.125 } else { 0.375 };
        Rgba([v, v, v, 1.0])
    }))?;
    let mut curves: [[f32; 5]; 4] = [[0.0, 0.25, 0.5, 0.75, 1.0]; 4];
    curves[0] = [0.0, 0.65, 0.75, 0.9, 1.0];
    doc.edit(Edit::Curves(curves))?;
    doc.edit(Edit::Coverage(vec![1.0, 0.0, 0.5, 1.0], false))?;
    let before: Vec<u8> = doc.encode()?;
    let twice: fn(&Rgba32FImage) -> Result<Rgba32FImage, String> =
        |source: &Rgba32FImage| -> Result<Rgba32FImage, String> {
            let mut output: Rgba32FImage = source.clone();
            for pixel in output.pixels_mut() {
                for channel in 0..3 {
                    pixel[channel] *= 2.0;
                }
            }
            Ok(output)
        };
    let proxy: Document = doc.preview_filtered(2, |raw: &Rgba32FImage| {
        assert_eq!(raw.dimensions(), (2, 1));
        assert_eq!(raw.get_pixel(0, 0)[0], 0.25);
        twice(raw)
    })?;
    assert_eq!(before, doc.encode()?);
    doc.edit(Edit::Filter(twice(doc.active_image())?))?;
    let full: Rgba32FImage = doc.render();
    let result: Rgba32FImage = proxy.render();
    for x in 0..2 {
        let expected: f32 = (full.get_pixel(2 * x, 0)[0] + full.get_pixel(2 * x + 1, 0)[0]) * 0.5;
        assert_eq!(result.get_pixel(x, 0)[0], expected);
    }
    Ok(())
}

#[test]
fn reduced_preview_maps_nonlinear_curves_before_averaging() -> Result<(), String> {
    let mut doc: Document = Document::new(Rgba32FImage::from_fn(2, 1, |x: u32, _: u32| {
        let v: f32 = x as f32;
        Rgba([v, v, v, 1.0])
    }))?;
    let curves: [[f32; 5]; 4] = [[0.0, 1.0, 1.0, 1.0, 1.0]; 4];
    doc.edit(Edit::Curves(curves))?;
    let original: Vec<u8> = doc.encode()?;
    let full: Rgba32FImage = doc.render();
    let proxy: Document = doc.preview_proxy(1)?;
    let rendered: Rgba32FImage = proxy.render();
    for channel in 0..3 {
        let average: f32 = (full.get_pixel(0, 0)[channel] + full.get_pixel(1, 0)[channel]) * 0.5;
        assert_eq!(average, 0.5);
        assert_eq!(rendered.get_pixel(0, 0)[channel], average);
    }
    assert_eq!(rendered.get_pixel(0, 0)[3], 1.0);
    assert_eq!(proxy.preview_proxy(1)?.render(), rendered);
    let unchanged: Document = doc.preview_proxy(2)?;
    assert_eq!(unchanged.render(), full);
    assert_eq!(unchanged.active_image(), doc.active_image());
    assert_eq!(unchanged.layers()[0].curves(), curves);
    assert_eq!(original, doc.encode()?);
    Ok(())
}

fn solid(width: u32, height: u32, color: [f32; 4]) -> Rgba32FImage {
    Rgba32FImage::from_fn(width, height, |_: u32, _: u32| Rgba(color))
}

#[test]
fn stroke_respects_radius_selection_and_undo() {
    let mut doc: Document = Document::new(solid(8, 8, [0.0; 4])).unwrap();
    doc.edit(Edit::Stroke(
        vec![(3.5, 3.5)],
        1.0,
        [1.0, 0.0, 0.0, 1.0],
        PaintTool::Brush,
    ))
    .unwrap();
    assert!(doc.active_image().get_pixel(3, 3).0[3] > 0.9);
    assert_eq!(doc.active_image().get_pixel(0, 0).0, [0.0; 4]);
    assert!(doc.undo());
    assert_eq!(doc.active_image().get_pixel(3, 3).0, [0.0; 4]);
    doc.edit(Edit::Rect(3, 3, 1, 1)).unwrap();
    doc.edit(Edit::Stroke(
        vec![(0.5, 0.5)],
        1.0,
        [1.0; 4],
        PaintTool::Brush,
    ))
    .unwrap();
    assert_eq!(doc.active_image().get_pixel(0, 0).0, [0.0; 4]);
    doc.edit(Edit::Deselect).unwrap();
    doc.edit(Edit::Stroke(
        vec![(0.5, 0.5)],
        1.0,
        [1.0; 4],
        PaintTool::Eraser,
    ))
    .unwrap();
    assert_eq!(doc.active_image().get_pixel(0, 0).0, [0.0; 4]);
}

#[test]
fn linear_gradient_reaches_both_endpoint_colors() {
    let mut doc: Document = Document::new(solid(3, 3, [0.0; 4])).unwrap();
    doc.edit(Edit::LinearGradient(
        [1.0, 0.0, 0.0, 1.0],
        [0.0, 0.0, 1.0, 1.0],
    ))
    .unwrap();
    assert_eq!(doc.active_image().get_pixel(0, 0).0, [1.0, 0.0, 0.0, 1.0]);
    assert_eq!(doc.active_image().get_pixel(2, 2).0, [0.0, 0.0, 1.0, 1.0]);
}

#[test]
fn radial_gradient_reaches_center_and_corners() {
    let mut doc: Document = Document::new(solid(3, 3, [0.0; 4])).unwrap();
    doc.edit(Edit::RadialGradient(
        [1.0, 0.0, 0.0, 1.0],
        [0.0, 0.0, 1.0, 1.0],
    ))
    .unwrap();
    assert_eq!(doc.active_image().get_pixel(1, 1).0, [1.0, 0.0, 0.0, 1.0]);
    assert_eq!(doc.active_image().get_pixel(0, 0).0, [0.0, 0.0, 1.0, 1.0]);
}

#[test]
fn mask_wand_and_fill() {
    let mut doc: Document = Document::new(solid(3, 3, [0.2, 0.4, 0.6, 1.0])).unwrap();
    doc.edit(Edit::Rect(0, 0, 3, 3)).unwrap();
    doc.edit(Edit::Mask).unwrap();
    assert_eq!(doc.active_image().get_pixel(1, 1).0[3], 0.0);
    assert!(doc.undo());
    assert_eq!(doc.active_image().get_pixel(1, 1).0[3], 1.0);
    doc.edit(Edit::Wand(0.01, false)).unwrap();
    assert_eq!(doc.selection(), Some(&[1.0; 9][..]));
    doc.edit(Edit::Fill([1.0, 0.0, 0.0, 0.5])).unwrap();
    assert_eq!(doc.active_image().get_pixel(1, 1).0, [0.6, 0.2, 0.3, 1.0]);
    doc.edit(Edit::ClearMask).unwrap();
    assert_eq!(doc.active_image().get_pixel(1, 1).0[3], 1.0);
    doc.edit(Edit::InvertMask).unwrap();
    assert_eq!(doc.active_image().get_pixel(1, 1).0[3], 0.0);
}
#[test]
fn preview_proxy_bounds_memory_and_preserves_linear_masked_coverage() -> Result<(), String> {
    let mut doc: Document = Document::new(Rgba32FImage::from_fn(4, 2, |x: u32, _: u32| {
        if x == 0 {
            Rgba([90.0, 10.0, 3.0, 0.0])
        } else {
            Rgba([2.0, 4.0, 8.0, 1.0])
        }
    }))?;
    doc.edit(Edit::Rect(0, 0, 1, 2))?;
    doc.edit(Edit::LayerMask)?;
    doc.edit(Edit::Rect(1, 0, 3, 2))?;
    doc.edit(Edit::Add("invisible".into(), Rgba32FImage::new(4, 2)))?;
    doc.edit(Edit::Toggle)?;
    doc.edit(Edit::Select(0))?;
    doc.edit(Edit::Rect(1, 0, 3, 2))?;
    let before: Vec<u8> = doc.encode()?;
    let mut reduced: Document = doc.preview_proxy(2)?;
    assert_eq!(reduced.layers().len(), 1);
    assert_eq!(reduced.active(), 0);
    assert_eq!(reduced.active_image().dimensions(), (2, 1));
    assert_eq!(
        reduced.active_image().get_pixel(0, 0).0,
        [2.0, 4.0, 8.0, 0.5]
    );
    assert_eq!(reduced.render().get_pixel(0, 0).0, [2.0, 4.0, 8.0, 0.5]);
    assert_eq!(reduced.selection(), Some([0.5, 1.0].as_slice()));
    assert!(!reduced.undo());
    assert!(doc.preview_proxy(0).is_err());
    assert_eq!(before, doc.encode()?);
    Ok(())
}
