use super::*;

#[test]
fn consecutive_clipped_layers_multiply_recursive_base_coverage() -> Result<(), String> {
    let base: Rgba32FImage =
        Rgba32FImage::from_raw(2, 1, vec![1.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 0.5])
            .ok_or("base fixture")?;
    let middle: Rgba32FImage = Rgba32FImage::from_pixel(2, 1, Rgba([0.0, 1.0, 0.0, 0.5]));
    let top: Rgba32FImage = Rgba32FImage::from_pixel(2, 1, Rgba([0.0, 0.0, 1.0, 1.0]));
    let doc: Document = Document::from_layers(vec![
        Layer::new("base".into(), true, 1.0, Blend::Normal, base)?,
        Layer::new("middle".into(), true, 1.0, Blend::Normal, middle)?.with_clipped(true),
        Layer::new("top".into(), true, 1.0, Blend::Normal, top)?.with_clipped(true),
    ])?;
    let rendered: Rgba32FImage = doc.render();
    assert_eq!(rendered.get_pixel(0, 0).0[3], 1.0);
    assert!((rendered.get_pixel(1, 0).0[3] - 0.71875).abs() < 1e-6);
    Ok(())
}

#[test]
fn clipping_multiplies_enabled_masks_and_opacity() -> Result<(), String> {
    let base: Rgba32FImage = Rgba32FImage::from_pixel(1, 1, Rgba([1.0, 0.0, 0.0, 0.8]));
    let top: Rgba32FImage = Rgba32FImage::from_pixel(1, 1, Rgba([0.0, 1.0, 0.0, 0.5]));
    let doc: Document = Document::from_layers(vec![
        Layer::new("base".into(), true, 0.5, Blend::Normal, base)?.with_mask(vec![0.5], true)?,
        Layer::new("top".into(), true, 0.4, Blend::Normal, top)?
            .with_mask(vec![0.25], true)?
            .with_clipped(true),
    ])?;
    assert!((doc.render().get_pixel(0, 0).0[3] - 0.208).abs() < 1e-6);
    Ok(())
}

#[test]
fn clipping_ignores_disabled_masks() -> Result<(), String> {
    let base: Rgba32FImage = Rgba32FImage::from_pixel(1, 1, Rgba([1.0, 0.0, 0.0, 0.8]));
    let top: Rgba32FImage = Rgba32FImage::from_pixel(1, 1, Rgba([0.0, 1.0, 0.0, 0.5]));
    let doc: Document = Document::from_layers(vec![
        Layer::new("base".into(), true, 0.5, Blend::Normal, base)?.with_mask(vec![0.5], false)?,
        Layer::new("top".into(), true, 0.4, Blend::Normal, top)?
            .with_mask(vec![0.25], false)?
            .with_clipped(true),
    ])?;
    assert!((doc.render().get_pixel(0, 0).0[3] - 0.448).abs() < 1e-6);
    Ok(())
}

#[test]
fn clipped_layer_with_hidden_immediate_base_is_unclipped() -> Result<(), String> {
    let bottom: Rgba32FImage = Rgba32FImage::from_pixel(1, 1, Rgba([1.0, 0.0, 0.0, 0.5]));
    let top: Rgba32FImage = Rgba32FImage::from_pixel(1, 1, Rgba([0.0, 1.0, 0.0, 1.0]));
    let doc: Document = Document::from_layers(vec![
        Layer::new("base".into(), false, 1.0, Blend::Normal, bottom)?,
        Layer::new("clipped".into(), true, 1.0, Blend::Normal, top)?.with_clipped(true),
    ])?;
    assert_eq!(doc.render().get_pixel(0, 0).0, [0.0, 1.0, 0.0, 1.0]);
    Ok(())
}

#[test]
fn clipped_layer_with_zero_opacity_base_has_zero_coverage() -> Result<(), String> {
    let bottom: Rgba32FImage = Rgba32FImage::from_pixel(1, 1, Rgba([1.0, 0.0, 0.0, 1.0]));
    let top: Rgba32FImage = Rgba32FImage::from_pixel(1, 1, Rgba([0.0, 1.0, 0.0, 1.0]));
    let doc: Document = Document::from_layers(vec![
        Layer::new("base".into(), true, 0.0, Blend::Normal, bottom)?,
        Layer::new("clipped".into(), true, 1.0, Blend::Normal, top)?.with_clipped(true),
    ])?;
    assert_eq!(doc.render().get_pixel(0, 0).0, [0.0; 4]);
    Ok(())
}

#[test]
fn clipped_layer_with_transparent_base_has_zero_coverage() -> Result<(), String> {
    let bottom: Rgba32FImage = Rgba32FImage::from_pixel(1, 1, Rgba([1.0, 0.0, 0.0, 0.0]));
    let top: Rgba32FImage = Rgba32FImage::from_pixel(1, 1, Rgba([0.0, 1.0, 0.0, 1.0]));
    let doc: Document = Document::from_layers(vec![
        Layer::new("base".into(), true, 1.0, Blend::Normal, bottom)?,
        Layer::new("clipped".into(), true, 1.0, Blend::Normal, top)?.with_clipped(true),
    ])?;
    assert_eq!(doc.render().get_pixel(0, 0).0, [0.0; 4]);
    Ok(())
}

#[test]
fn clipped_first_layer_renders_without_a_base() -> Result<(), String> {
    let image: Rgba32FImage = Rgba32FImage::from_pixel(1, 1, Rgba([0.2, 0.4, 0.6, 0.5]));
    let doc: Document = Document::from_layers(vec![
        Layer::new("first".into(), true, 1.0, Blend::Normal, image.clone())?.with_clipped(true),
    ])?;
    assert_eq!(doc.render(), image);
    Ok(())
}

#[test]
fn clipped_multiply_layer_limits_blending_to_base_coverage() -> Result<(), String> {
    let bottom: Rgba32FImage =
        Rgba32FImage::from_raw(2, 1, vec![0.5, 0.4, 0.2, 1.0, 0.2, 0.3, 0.4, 0.0])
            .ok_or("bottom fixture")?;
    let top: Rgba32FImage = Rgba32FImage::from_pixel(2, 1, Rgba([0.2, 0.6, 0.8, 1.0]));
    let doc: Document = Document::from_layers(vec![
        Layer::new("base".into(), true, 1.0, Blend::Normal, bottom)?,
        Layer::new("clipped".into(), true, 1.0, Blend::Multiply, top)?.with_clipped(true),
    ])?;
    let rendered: Rgba32FImage = doc.render();
    let covered: [f32; 4] = rendered.get_pixel(0, 0).0;
    for (actual, expected) in covered.into_iter().zip([0.1, 0.24, 0.16, 1.0]) {
        assert!((actual - expected).abs() < 1e-6, "{covered:?}");
    }
    assert_eq!(rendered.get_pixel(1, 0).0, [0.0; 4]);
    Ok(())
}

#[test]
fn toggling_clipping_records_undo_and_redo() -> Result<(), String> {
    let bottom: Rgba32FImage =
        Rgba32FImage::from_raw(2, 1, vec![1.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 0.0])
            .ok_or("bottom fixture")?;
    let top: Rgba32FImage = Rgba32FImage::from_pixel(2, 1, Rgba([0.0, 1.0, 0.0, 1.0]));
    let mut doc: Document = Document::from_layers(vec![
        Layer::new("base".into(), true, 1.0, Blend::Normal, bottom)?,
        Layer::new("clipped".into(), true, 1.0, Blend::Normal, top)?.with_clipped(true),
    ])?;
    let clipped: Rgba32FImage = doc.render();
    doc.edit(Edit::Select(1))?;
    doc.edit(Edit::ToggleClipping)?;
    assert!(!doc.layers()[1].get_clipped());
    assert_eq!(doc.render().get_pixel(1, 0).0, [0.0, 1.0, 0.0, 1.0]);
    assert!(doc.undo());
    assert!(doc.layers()[1].get_clipped());
    assert_eq!(doc.render(), clipped);
    assert!(doc.redo());
    assert!(!doc.layers()[1].get_clipped());
    assert_eq!(doc.render().get_pixel(1, 0).0, [0.0, 1.0, 0.0, 1.0]);
    Ok(())
}

#[test]
fn clipped_normal_layer_is_limited_to_immediate_base_alpha() -> Result<(), String> {
    let bottom: Rgba32FImage =
        Rgba32FImage::from_raw(2, 1, vec![1.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 0.0])
            .ok_or("bottom fixture")?;
    let top: Rgba32FImage = Rgba32FImage::from_pixel(2, 1, Rgba([0.0, 1.0, 0.0, 1.0]));
    let doc: Document = Document::from_layers(vec![
        Layer::new("base".into(), true, 1.0, Blend::Normal, bottom)?,
        Layer::new("clipped".into(), true, 1.0, Blend::Normal, top)?.with_clipped(true),
    ])?;
    assert!(!doc.layers()[0].get_clipped());
    assert!(doc.layers()[1].get_clipped());
    let rendered: Rgba32FImage = doc.render();
    assert_eq!(rendered.get_pixel(0, 0).0, [0.0, 1.0, 0.0, 1.0]);
    assert_eq!(rendered.get_pixel(1, 0).0, [0.0; 4]);
    Ok(())
}
