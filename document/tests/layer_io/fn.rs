use super::*;

#[test]
fn imported_layers_preserve_order_metadata_and_start_with_one_undo_base() -> Result<(), String> {
    let bottom: Rgba32FImage =
        Rgba32FImage::from_raw(2, 1, vec![0.1, 0.2, 0.3, 1.0, 0.4, 0.5, 0.6, 0.5])
            .ok_or("bottom fixture")?;
    let top: Rgba32FImage =
        Rgba32FImage::from_raw(2, 1, vec![1.5, -0.25, 0.0, 0.75, 0.0, 0.0, 2.0, 0.0])
            .ok_or("top fixture")?;
    let layers: Vec<Layer> = vec![
        Layer::new("背景".into(), true, 0.8, Blend::Normal, bottom)?,
        Layer::new("HDR · 星空".into(), false, 0.35, Blend::Screen, top)?,
    ];
    let mut doc: Document = Document::from_layers(layers)?;
    assert_eq!(doc.layers().len(), 2);
    assert_eq!(doc.active(), 1);
    assert_eq!(doc.layers()[0].get_name_ref(), "背景");
    assert!(doc.layers()[0].get_visible());
    assert_eq!(doc.layers()[0].get_opacity(), 0.8);
    assert_eq!(doc.layers()[0].get_blend(), Blend::Normal);
    assert_eq!(doc.layers()[1].get_name_ref(), "HDR · 星空");
    assert!(!doc.layers()[1].get_visible());
    assert_eq!(doc.layers()[1].get_opacity(), 0.35);
    assert_eq!(doc.layers()[1].get_blend(), Blend::Screen);
    assert_eq!(doc.active_image().as_raw()[0], 1.5);
    assert_eq!(doc.active_image().as_raw()[1], -0.25);
    assert!(!doc.undo());
    assert!(!doc.redo());
    Ok(())
}

#[test]
fn baked_layer_applies_curves_and_enabled_mask_without_mutating_source() -> Result<(), String> {
    let image: Rgba32FImage =
        Rgba32FImage::from_raw(2, 1, vec![0.2, 0.4, 0.6, 0.5, 0.1, 0.2, 0.3, 0.25])
            .ok_or("image fixture")?;
    let mut doc: Document = Document::new(image)?;
    doc.edit(Edit::Curves([[0.5; 5]; 4]))?;
    doc.edit(Edit::Coverage(vec![0.5, 0.25], false))?;
    doc.edit(Edit::RevealSelection)?;
    let source: Vec<f32> = doc.active_image().as_raw().to_vec();
    let baked: Rgba32FImage = doc.layers()[0].baked_image();
    assert_eq!(
        baked.as_raw(),
        &[0.5, 0.5, 0.5, 0.25, 0.5, 0.5, 0.5, 0.0625]
    );
    assert_eq!(doc.active_image().as_raw(), source.as_slice());
    doc.edit(Edit::ToggleMask)?;
    let bypassed: Rgba32FImage = doc.layers()[0].baked_image();
    assert_eq!(
        bypassed.as_raw(),
        &[0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 0.25]
    );
    Ok(())
}

#[test]
fn baked_layer_without_adjustments_preserves_every_sample_bit() -> Result<(), String> {
    let image: Rgba32FImage =
        Rgba32FImage::from_raw(2, 1, vec![-0.0, 1.25, -3.5, 0.0, 0.0, 0.0, 0.0, 1.0])
            .ok_or("image fixture")?;
    let doc: Document = Document::new(image)?;
    let baked: Rgba32FImage = doc.layers()[0].baked_image();
    assert_eq!(baked.as_raw(), doc.active_image().as_raw());
    for (actual, expected) in baked.as_raw().iter().zip(doc.active_image().as_raw()) {
        assert_eq!(actual.to_bits(), expected.to_bits());
    }
    Ok(())
}

#[test]
fn layer_with_mask_validates_and_constructs_without_history() -> Result<(), String> {
    let image: Rgba32FImage =
        Rgba32FImage::from_raw(2, 1, vec![0.2, 0.4, 0.6, 0.5, 0.1, 0.2, 0.3, 0.25])
            .ok_or("image fixture")?;
    let layer: Layer = Layer::new("masked".into(), true, 1.0, Blend::Normal, image)?
        .with_mask(vec![0.5, 0.25], false)?;
    assert_eq!(layer.mask(), Some(&[0.5, 0.25][..]));
    assert!(!layer.get_mask_enabled());
    let mut doc: Document = Document::from_layers(vec![layer])?;
    assert!(!doc.undo());
    assert!(!doc.redo());
    for mask in [
        vec![0.5],
        vec![-0.01, 0.5],
        vec![0.5, 1.01],
        vec![f32::NAN, 0.5],
    ] {
        let image: Rgba32FImage = Rgba32FImage::from_pixel(2, 1, Rgba([0.0; 4]));
        assert!(
            Layer::new("invalid".into(), true, 1.0, Blend::Normal, image)
                .and_then(|layer: Layer| layer.with_mask(mask, true))
                .is_err()
        );
    }
    Ok(())
}

#[test]
fn graded_layer_image_applies_curves_without_applying_mask() -> Result<(), String> {
    let image: Rgba32FImage =
        Rgba32FImage::from_raw(2, 1, vec![0.2, 0.4, 0.6, 0.5, 0.1, 0.2, 0.3, 0.25])
            .ok_or("image fixture")?;
    let mut doc: Document = Document::new(image)?;
    doc.edit(Edit::Curves([[0.5; 5]; 4]))?;
    doc.edit(Edit::Coverage(vec![0.5, 0.25], false))?;
    doc.edit(Edit::RevealSelection)?;
    let graded: Rgba32FImage = doc.layers()[0].graded_image();
    assert_eq!(graded.as_raw(), &[0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 0.25]);
    let baked: Rgba32FImage = doc.layers()[0].baked_image();
    assert_eq!(
        baked.as_raw(),
        &[0.5, 0.5, 0.5, 0.25, 0.5, 0.5, 0.5, 0.0625]
    );
    assert_eq!(doc.active_image().as_raw()[3], 0.5);
    assert_eq!(doc.active_image().as_raw()[7], 0.25);
    Ok(())
}

#[test]
fn layer_construction_and_document_import_reject_invalid_state() -> Result<(), String> {
    let one: Rgba32FImage = Rgba32FImage::from_raw(1, 1, vec![0.0; 4]).ok_or("one")?;
    let two: Rgba32FImage = Rgba32FImage::from_raw(2, 1, vec![0.0; 8]).ok_or("two")?;
    assert!(Layer::new(String::new(), true, 1.0, Blend::Normal, one.clone()).is_err());
    assert!(
        Layer::new(
            "bad opacity".into(),
            true,
            f32::NAN,
            Blend::Normal,
            one.clone()
        )
        .is_err()
    );
    assert!(Document::from_layers(Vec::new()).is_err());
    assert!(
        Document::from_layers(vec![
            Layer::new("one".into(), true, 1.0, Blend::Normal, one.clone())?,
            Layer::new("two".into(), true, 1.0, Blend::Normal, two)?,
        ])
        .is_err()
    );
    let mut too_many: Vec<Layer> = Vec::new();
    for index in 0..257 {
        too_many.push(Layer::new(
            format!("layer {index}"),
            true,
            1.0,
            Blend::Normal,
            one.clone(),
        )?);
    }
    assert!(Document::from_layers(too_many).is_err());
    Ok(())
}
