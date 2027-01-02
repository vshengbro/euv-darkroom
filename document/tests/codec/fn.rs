use super::*;

#[test]
fn project_round_trip_is_lossless_and_clone_safe() {
    let image: Rgba32FImage = Rgba32FImage::from_fn(2, 1, |x: u32, _: u32| {
        if x == 0 {
            Rgba([1.25, -0.5, 3.0, 0.75])
        } else {
            Rgba([0.0, 1.0, 0.0, 1.0])
        }
    });
    let mut doc: Document = Document::new(image).unwrap();
    doc.edit(Edit::Rename("浮动 🎨".into())).unwrap();
    doc.edit(Edit::Opacity(0.4)).unwrap();
    doc.edit(Edit::Blend(Blend::Screen)).unwrap();
    doc.edit(Edit::Rect(0, 0, 1, 1)).unwrap();
    let decoded: Document = Document::decode(&doc.encode().unwrap()).unwrap();
    assert_eq!(decoded.layers()[0].get_name_ref(), "浮动 🎨");
    assert_eq!(decoded.layers()[0].get_opacity(), 0.4);
    assert_eq!(decoded.layers()[0].get_blend(), Blend::Screen);
    assert_eq!(decoded.selection(), doc.selection());
    assert_eq!(decoded.active_image(), doc.active_image());
    assert_eq!(decoded.render(), doc.render());
}

#[test]
fn codec_rejects_oversized_declared_payload_before_truncation() {
    let mut bytes: Vec<u8> = b"DRKDOC01".to_vec();
    bytes.extend_from_slice(&1_u32.to_le_bytes());
    bytes.extend_from_slice(&8192_u32.to_le_bytes());
    bytes.extend_from_slice(&8192_u32.to_le_bytes());
    bytes.extend_from_slice(&0_u32.to_le_bytes());
    bytes.extend_from_slice(&2_u32.to_le_bytes());
    bytes.push(0);
    let result: Result<Document, String> = Document::decode(&bytes);
    assert!(result.is_err());
    let error: String = result.expect_err("decoding must fail");
    assert!(error.contains("size limit"), "{error}");
}

#[test]
fn codec_rejects_truncation_trailing_and_nonfinite() {
    let doc: Document = Document::new(Rgba32FImage::from_pixel(1, 1, Rgba([0.0; 4]))).unwrap();
    let bytes: Vec<u8> = doc.encode().unwrap();
    assert!(Document::decode(&bytes[..bytes.len() - 1]).is_err());
    let mut trailing: Vec<u8> = bytes.clone();
    trailing.push(0);
    assert!(Document::decode(&trailing).is_err());
    let mut nonfinite: Vec<u8> = bytes;
    let offset: usize = nonfinite.len() - 16;
    nonfinite[offset..offset + 4].copy_from_slice(&f32::NAN.to_le_bytes());
    assert!(Document::decode(&nonfinite).is_err());
    assert!(Document::decode(b"not a project").is_err());
}

fn append_u32(bytes: &mut Vec<u8>, value: u32) {
    bytes.extend_from_slice(&value.to_le_bytes());
}

fn append_f32(bytes: &mut Vec<u8>, value: f32) {
    bytes.extend_from_slice(&value.to_bits().to_le_bytes());
}

fn clipped_flag_offset(bytes: &[u8]) -> usize {
    let name_len: u32 = u32::from_le_bytes(bytes[29..33].try_into().unwrap());
    39 + name_len as usize
}

fn v1_project() -> Vec<u8> {
    let mut bytes: Vec<u8> = b"DRKDOC01".to_vec();
    append_u32(&mut bytes, 1);
    append_u32(&mut bytes, 2);
    append_u32(&mut bytes, 1);
    append_u32(&mut bytes, 0);
    append_u32(&mut bytes, 1);
    bytes.push(1);
    append_u32(&mut bytes, 1);
    bytes.extend_from_slice(b"L");
    bytes.push(1);
    append_f32(&mut bytes, 0.5);
    bytes.push(2);
    for value in [1.25, -0.5, 3.0, 0.75, 0.0, 1.0, 0.0, 1.0] {
        append_f32(&mut bytes, value);
    }
    for value in [0.25, 1.0] {
        append_f32(&mut bytes, value);
    }
    bytes
}

fn v2_project(
    selection_flag: u8,
    mask_flag: u8,
    mask_enabled: u8,
    mask_len: u32,
    mask: &[f32],
    curves: [[f32; 5]; 4],
) -> Vec<u8> {
    let mut bytes: Vec<u8> = b"DRKDOC01".to_vec();
    append_u32(&mut bytes, 2);
    append_u32(&mut bytes, 2);
    append_u32(&mut bytes, 1);
    append_u32(&mut bytes, 0);
    append_u32(&mut bytes, 1);
    bytes.push(selection_flag);
    append_u32(&mut bytes, 1);
    bytes.extend_from_slice(b"L");
    bytes.push(1);
    append_f32(&mut bytes, 0.5);
    bytes.push(0);
    bytes.push(mask_flag);
    bytes.push(mask_enabled);
    append_u32(&mut bytes, mask_len);
    for value in mask {
        append_f32(&mut bytes, *value);
    }
    for channel in curves {
        for value in channel {
            append_f32(&mut bytes, value);
        }
    }
    for value in [1.25, -0.5, 3.0, 0.75, 0.0, 1.0, 0.0, 1.0] {
        append_f32(&mut bytes, value);
    }
    if selection_flag == 1 {
        for value in [0.25, 1.0] {
            append_f32(&mut bytes, value);
        }
    }
    bytes
}

fn sample_curves() -> [[f32; 5]; 4] {
    [
        [0.0, 0.125, 0.5, 0.875, 1.0],
        [0.0, 0.25, 0.5, 0.75, 1.0],
        [-0.0, 0.2, 0.4, 0.8, 1.0],
        [0.0, 0.1, 0.3, 0.9, 1.0],
    ]
}

#[test]
fn project_round_trip_preserves_mask_curves_and_pixel_bits() {
    let curves: [[f32; 5]; 4] = sample_curves();
    let mut doc: Document = Document::new(Rgba32FImage::from_pixel(
        2,
        1,
        Rgba([1.25, -0.5, 3.0, 0.75]),
    ))
    .unwrap();
    doc.edit(Edit::Rect(0, 0, 1, 1)).unwrap();
    doc.edit(Edit::LayerMask).unwrap();
    doc.edit(Edit::Curves(curves)).unwrap();
    doc.edit(Edit::ToggleMask).unwrap();
    assert_eq!(doc.layers()[0].mask(), Some(&[0.0, 1.0][..]));
    let original: Rgba32FImage = doc.active_image().clone();
    let encoded: Vec<u8> = doc.encode().unwrap();
    assert_eq!(&encoded[8..12], &3_u32.to_le_bytes());
    let decoded: Document = Document::decode(&encoded).unwrap();
    let layer: &Layer = &decoded.layers()[0];
    let expected: [f32; 2] = [0.0, 1.0];
    let actual: &[f32] = layer.mask().expect("decoded layer mask");
    assert_eq!(actual.len(), expected.len());
    for (index, (actual, expected)) in actual.iter().zip(expected).enumerate() {
        assert_eq!(actual.to_bits(), expected.to_bits(), "mask sample {index}");
    }
    assert!(!layer.get_mask_enabled());
    assert_eq!(layer.curves(), curves);
    assert_eq!(layer.curves()[2][0].to_bits(), curves[2][0].to_bits());
    assert_eq!(decoded.active_image(), &original);
}

#[test]
fn v1_project_decodes_without_masks_and_with_identity_curves() {
    let decoded: Document = Document::decode(&v1_project()).expect("valid version one project");
    let layer: &Layer = &decoded.layers()[0];
    assert!(layer.mask().is_none());
    assert!(layer.get_mask_enabled());
    assert!(!layer.get_clipped());
    assert_eq!(layer.curves(), [[0.0, 0.25, 0.5, 0.75, 1.0]; 4]);
    assert_eq!(decoded.layers()[0].get_name_ref(), "L");
    assert_eq!(decoded.layers()[0].get_opacity(), 0.5);
    assert_eq!(decoded.layers()[0].get_blend(), Blend::Screen);
    assert_eq!(decoded.selection(), Some(&[0.25, 1.0][..]));
    assert_eq!(
        decoded.active_image(),
        &Rgba32FImage::from_fn(2, 1, |x: u32, _: u32| {
            if x == 0 {
                Rgba([1.25, -0.5, 3.0, 0.75])
            } else {
                Rgba([0.0, 1.0, 0.0, 1.0])
            }
        })
    );
}

#[test]
fn v2_decode_preserves_signed_zero_mask_and_curve_samples() {
    let mut curves: [[f32; 5]; 4] = sample_curves();
    curves[0][0] = -0.0;
    let bytes: Vec<u8> = v2_project(1, 1, 1, 2, &[-0.0, 1.0], curves);
    let decoded: Document = Document::decode(&bytes).unwrap();
    let layer: &Layer = &decoded.layers()[0];
    let mask: &[f32] = layer.mask().unwrap();
    assert_eq!(mask[0].to_bits(), 0x8000_0000);
    assert_eq!(layer.curves()[0][0].to_bits(), 0x8000_0000);
}

#[test]
fn codec_rejects_invalid_v2_flags_and_mask_sizes() {
    for (selection_flag, mask_flag, mask_enabled) in [(2, 0, 1), (1, 2, 1), (1, 0, 2)] {
        let bytes: Vec<u8> = v2_project(
            selection_flag,
            mask_flag,
            mask_enabled,
            0,
            &[],
            sample_curves(),
        );
        assert!(Document::decode(&bytes).is_err());
    }
    for (mask_flag, mask_len) in [(1, 0), (1, 1), (1, 3), (0, 1), (1, u32::MAX)] {
        let bytes: Vec<u8> = v2_project(1, mask_flag, 1, mask_len, &[], sample_curves());
        assert!(Document::decode(&bytes).is_err());
    }
}

#[test]
fn codec_rejects_nonfinite_and_out_of_range_v2_samples() {
    for value in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -0.01, 1.01] {
        let bytes: Vec<u8> = v2_project(1, 1, 1, 2, &[value, 0.5], sample_curves());
        assert!(Document::decode(&bytes).is_err(), "mask sample {value}");
        let mut curves: [[f32; 5]; 4] = sample_curves();
        curves[2][3] = value;
        let bytes: Vec<u8> = v2_project(1, 1, 1, 2, &[0.25, 0.75], curves);
        assert!(Document::decode(&bytes).is_err(), "curve sample {value}");
    }
}

#[test]
fn codec_rejects_every_truncated_v2_prefix() {
    let bytes: Vec<u8> = v2_project(1, 1, 1, 2, &[0.25, 0.75], sample_curves());
    for length in 0..bytes.len() {
        assert!(
            Document::decode(&bytes[..length]).is_err(),
            "truncated length {length}"
        );
    }
    let mut trailing: Vec<u8> = bytes;
    trailing.push(0);
    assert!(Document::decode(&trailing).is_err());
}

#[test]
fn v2_project_upgrades_to_v3_without_enabling_clipping() {
    let bytes: Vec<u8> = v2_project(1, 1, 1, 2, &[0.25, 0.75], sample_curves());
    let decoded: Document = Document::decode(&bytes).unwrap();
    assert!(!decoded.layers()[0].get_clipped());
    let upgraded: Vec<u8> = decoded.encode().unwrap();
    assert_eq!(&upgraded[8..12], &3_u32.to_le_bytes());
    let reopened: Document = Document::decode(&upgraded).unwrap();
    assert!(!reopened.layers()[0].get_clipped());
    assert_eq!(reopened.layers()[0].mask(), Some(&[0.25, 0.75][..]));
    assert_eq!(reopened.layers()[0].curves(), sample_curves());
    assert_eq!(reopened.render(), decoded.render());
}

#[test]
fn v3_round_trip_preserves_clipping_masks_and_render() -> Result<(), String> {
    let base: Rgba32FImage =
        Rgba32FImage::from_raw(2, 1, vec![1.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 0.0])
            .ok_or("base fixture")?;
    let top: Rgba32FImage = Rgba32FImage::from_pixel(2, 1, Rgba([0.0, 1.0, 0.0, 1.0]));
    let doc: Document = Document::from_layers(vec![
        Layer::new("base".into(), true, 1.0, Blend::Normal, base)?,
        Layer::new("top".into(), true, 1.0, Blend::Normal, top)?
            .with_mask(vec![0.5, 0.25], true)?
            .with_clipped(true),
    ])?;
    let encoded: Vec<u8> = doc.encode().unwrap();
    assert_eq!(&encoded[8..12], &3_u32.to_le_bytes());
    let decoded: Document = Document::decode(&encoded)?;
    assert!(decoded.layers()[1].get_clipped());
    assert_eq!(decoded.layers()[1].mask(), Some(&[0.5, 0.25][..]));
    assert_eq!(decoded.render(), doc.render());
    Ok(())
}

#[test]
fn v3_rejects_invalid_clipping_flags_truncation_and_trailing_data() {
    let doc: Document = Document::new(Rgba32FImage::from_pixel(1, 1, Rgba([0.0; 4]))).unwrap();
    let bytes: Vec<u8> = doc.encode().unwrap();
    assert_eq!(&bytes[8..12], &3_u32.to_le_bytes());
    for length in 0..bytes.len() {
        assert!(
            Document::decode(&bytes[..length]).is_err(),
            "truncated length {length}"
        );
    }
    let mut trailing: Vec<u8> = bytes.clone();
    trailing.push(0);
    assert!(Document::decode(&trailing).is_err());
    let mut invalid: Vec<u8> = bytes;
    let offset: usize = clipped_flag_offset(&invalid);
    invalid[offset] = 2;
    let error: String = Document::decode(&invalid).expect_err("invalid clipping flag");
    assert!(error.contains("invalid project flag"), "{error}");
}

#[test]
fn codec_rejects_unsupported_project_versions() {
    for version in [0_u32, 4] {
        let mut bytes: Vec<u8> = v1_project();
        bytes[8..12].copy_from_slice(&version.to_le_bytes());
        assert!(Document::decode(&bytes).is_err());
    }
}

#[test]
fn single_layer_without_selection_reopens_even_with_minimum_name() {
    for name in ["L", "Layer 1", "星空"] {
        let image: Rgba32FImage = Rgba32FImage::from_pixel(1, 1, Rgba([1.25, -0.25, 0.5, 0.75]));
        let mut doc: Document = Document::new(image).unwrap();
        doc.edit(Edit::Rename(name.into())).unwrap();
        let data: Vec<u8> = doc.encode().unwrap();
        let restored: Document = Document::decode(&data).expect("complete single-layer project");
        assert_eq!(restored.layers()[0].get_name_ref(), name);
        assert_eq!(restored.active_image(), doc.active_image());
        assert!(restored.selection().is_none());
        assert!(Document::decode(&data[..data.len() - 1]).is_err());
    }
}

#[test]
fn full_selection_can_be_revealed_after_reopening() {
    let image: Rgba32FImage = Rgba32FImage::from_pixel(2, 1, Rgba([0.0, 2.5, -0.2, 0.25]));
    let mut doc: Document = Document::new(image.clone()).unwrap();
    doc.edit(Edit::Rect(0, 0, 2, 1)).unwrap();
    doc.edit(Edit::LayerMask).unwrap();
    let mut again: Document = Document::decode(&doc.encode().unwrap()).unwrap();
    assert_eq!(again.layers()[0].mask(), Some(&[0.0, 0.0][..]));
    assert_eq!(again.render(), Rgba32FImage::new(2, 1));
    again.edit(Edit::RemoveMask).unwrap();
    assert_eq!(again.render(), image);
}

#[test]
fn v4_codec_rejects_trailing_garbage_bytes() {
    let mut doc: Document =
        Document::new(Rgba32FImage::from_pixel(4, 4, Rgba([0.2, 0.4, 0.6, 1.0]))).unwrap();
    doc.edit(Edit::AddGuide(Guide::new(
        GuideOrientation::Vertical,
        2.0,
        [0.0, 1.0, 1.0, 1.0],
    )))
    .unwrap();
    let encoded: Vec<u8> = doc.encode().unwrap();
    assert!(Document::decode(&encoded).is_ok());
    for extra in [&[1_u8, 2, 3, 4][..], &[0_u8][..]] {
        let mut bad: Vec<u8> = encoded.clone();
        bad.extend_from_slice(extra);
        let err: String = Document::decode(&bad).expect_err("trailing v4 bytes must fail");
        assert!(err.contains("trailing"), "unexpected error: {err}");
    }
}
