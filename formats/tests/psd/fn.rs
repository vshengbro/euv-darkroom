use super::*;

fn psd_image(pixels: &[[f32; 4]]) -> Rgba32FImage {
    Rgba32FImage::from_raw(2, 1, pixels.iter().flatten().copied().collect()).unwrap()
}

fn push_u16(bytes: &mut Vec<u8>, value: u16) {
    bytes.extend_from_slice(&value.to_be_bytes());
}

fn push_u32(bytes: &mut Vec<u8>, value: u32) {
    bytes.extend_from_slice(&value.to_be_bytes());
}

fn push_u64(bytes: &mut Vec<u8>, value: u64) {
    bytes.extend_from_slice(&value.to_be_bytes());
}

fn push_i32(bytes: &mut Vec<u8>, value: i32) {
    bytes.extend_from_slice(&value.to_be_bytes());
}

fn psd_header(width: u32, height: u32, depth: u16, channels: u16) -> Vec<u8> {
    let mut bytes: Vec<u8> = b"8BPS".to_vec();
    push_u16(&mut bytes, 1);
    bytes.extend_from_slice(&[0; 6]);
    push_u16(&mut bytes, channels);
    push_u32(&mut bytes, height);
    push_u32(&mut bytes, width);
    push_u16(&mut bytes, depth);
    push_u16(&mut bytes, 3);
    push_u32(&mut bytes, 0);
    push_u32(&mut bytes, 0);
    bytes
}

fn pascal_name(bytes: &mut Vec<u8>, name: &str) {
    bytes.push(name.len() as u8);
    bytes.extend_from_slice(name.as_bytes());
    while !bytes.len().is_multiple_of(4) {
        bytes.push(0);
    }
}

fn layer_psd(
    width: u32,
    height: u32,
    depth: u16,
    metadata: (&str, bool, u8, &str),
    planes: [Vec<u8>; 4],
    compression: u16,
) -> Vec<u8> {
    let (name, visible, opacity, blend): (&str, bool, u8, &str) = metadata;
    let blocks: [Vec<u8>; 4] = [
        channel_block(&planes[0], width, depth, compression),
        channel_block(&planes[1], width, depth, compression),
        channel_block(&planes[2], width, depth, compression),
        channel_block(&planes[3], width, depth, compression),
    ];
    let mut composite: Vec<u8> = Vec::new();
    for plane in &planes[..3] {
        composite.extend_from_slice(plane);
    }
    let mut bytes: Vec<u8> = psd_header(width, height, depth, 3);
    let mut record: Vec<u8> = Vec::new();
    push_i32(&mut record, 0);
    push_i32(&mut record, 0);
    push_i32(&mut record, height as i32);
    push_i32(&mut record, width as i32);
    push_u16(&mut record, 4);
    for (index, id) in [0_i16, 1, 2, -1].into_iter().enumerate() {
        push_i16_bytes(&mut record, id);
        push_u32(&mut record, blocks[index].len() as u32);
    }
    record.extend_from_slice(b"8BIM");
    record.extend_from_slice(blend.as_bytes());
    record.push(opacity);
    record.push(0);
    record.push(if visible { 0 } else { 2 });
    record.push(0);
    let mut extra: Vec<u8> = Vec::new();
    push_u32(&mut extra, 0);
    push_u32(&mut extra, 0);
    pascal_name(&mut extra, name);
    push_u32(&mut record, extra.len() as u32);
    record.extend_from_slice(&extra);
    for block in blocks {
        record.extend_from_slice(&block);
    }
    let mut layer_info: Vec<u8> = Vec::new();
    push_i16_bytes(&mut layer_info, 1);
    layer_info.extend_from_slice(&record);
    let mut layer_mask: Vec<u8> = Vec::new();
    push_u32(&mut layer_mask, layer_info.len() as u32);
    layer_mask.extend_from_slice(&layer_info);
    push_u32(&mut layer_mask, 0);
    push_u32(&mut bytes, layer_mask.len() as u32);
    bytes.extend_from_slice(&layer_mask);
    push_u16(&mut bytes, 0);
    bytes.extend_from_slice(&composite);
    bytes
}

fn push_i16_bytes(bytes: &mut Vec<u8>, value: i16) {
    push_u16(bytes, value as u16);
}

fn channel_block(plane: &[u8], width: u32, depth: u16, compression: u16) -> Vec<u8> {
    let mut block: Vec<u8> = Vec::new();
    push_u16(&mut block, compression);
    if compression == 0 {
        block.extend_from_slice(plane);
        return block;
    }
    let row_bytes: usize = width as usize * usize::from(depth / 8);
    let rows: Vec<Vec<u8>> = plane.chunks_exact(row_bytes).map(packbits).collect();
    for row in &rows {
        push_u16(&mut block, row.len() as u16);
    }
    for row in rows {
        block.extend_from_slice(&row);
    }
    block
}

fn packbits(row: &[u8]) -> Vec<u8> {
    let mut output: Vec<u8> = Vec::new();
    let mut position: usize = 0;
    while position < row.len() {
        let mut run: usize = 1;
        while run < 128 && position + run < row.len() && row[position + run] == row[position] {
            run += 1;
        }
        if run >= 3 {
            output.push((257 - run) as u8);
            output.push(row[position]);
            position += run;
            continue;
        }
        let start: usize = position;
        position += run;
        while position < row.len() && position - start < 128 {
            let mut next: usize = 1;
            while next < 128 && position + next < row.len() && row[position + next] == row[position]
            {
                next += 1;
            }
            if next >= 3 {
                break;
            }
            position += next.min(128 - (position - start));
        }
        output.push((position - start - 1) as u8);
        output.extend_from_slice(&row[start..position]);
    }
    output
}

fn rle_composite_psd(width: u32, height: u32, depth: u16, channels: &[Vec<u8>]) -> Vec<u8> {
    let sample_bytes: usize = usize::from(depth / 8);
    let row_bytes: usize = width as usize * sample_bytes;
    let mut rows: Vec<Vec<u8>> = Vec::new();
    for channel in channels {
        for row in channel.chunks_exact(row_bytes) {
            rows.push(packbits(row));
        }
    }
    let mut bytes: Vec<u8> = psd_header(width, height, depth, channels.len() as u16);
    push_u32(&mut bytes, 0);
    push_u16(&mut bytes, 1);
    for row in &rows {
        push_u16(&mut bytes, row.len() as u16);
    }
    for row in rows {
        bytes.extend_from_slice(&row);
    }
    bytes
}

fn raw_composite_psd(width: u32, height: u32, depth: u16, channels: &[Vec<u8>]) -> Vec<u8> {
    let mut bytes: Vec<u8> = psd_header(width, height, depth, channels.len() as u16);
    push_u32(&mut bytes, 0);
    push_u16(&mut bytes, 0);
    for channel in channels {
        bytes.extend_from_slice(channel);
    }
    bytes
}

#[test]
fn psb_v2_roundtrip_uses_64bit_section_channel_and_extra_lengths() {
    let layer: PsdLayer = PsdLayer::new(
        "PSB 图层".to_string(),
        true,
        1.0,
        PsdBlend::Normal,
        psd_image(&[[-0.5, 0.25, 2.0, 0.75], [0.5, 1.0, 0.0, 1.0]]),
    )
    .unwrap();
    let bytes: Vec<u8> = Formats::encode_psb(from_ref(&layer)).unwrap();
    assert_eq!(&bytes[..4], b"8BPS");
    assert_eq!(&bytes[4..6], &2_u16.to_be_bytes());
    assert_eq!(&bytes[26..30], &0_u32.to_be_bytes());
    let mask_offset: usize = 34;
    let mask_length: usize =
        u64::from_be_bytes(bytes[mask_offset..mask_offset + 8].try_into().unwrap()) as usize;
    assert!(mask_length > 100);
    let layer_info_offset: usize = mask_offset + 8;
    let info_length: usize = u64::from_be_bytes(
        bytes[layer_info_offset..layer_info_offset + 8]
            .try_into()
            .unwrap(),
    ) as usize;
    assert_eq!(
        &bytes[layer_info_offset + 8..layer_info_offset + 10],
        &1_i16.to_be_bytes()
    );
    let channel_info_offset: usize = layer_info_offset + 8 + 2 + 16 + 2 + 2;
    let channel_length: usize = u64::from_be_bytes(
        bytes[channel_info_offset..channel_info_offset + 8]
            .try_into()
            .unwrap(),
    ) as usize;
    assert!(channel_length > 8);
    let extra_offset: usize = layer_info_offset + 8 + 2 + 70;
    let extra_length: usize =
        u32::from_be_bytes(bytes[extra_offset..extra_offset + 4].try_into().unwrap()) as usize;
    let channel_offset: usize = extra_offset + 4 + extra_length;
    assert_eq!(
        u16::from_be_bytes(
            bytes[channel_offset..channel_offset + 2]
                .try_into()
                .unwrap()
        ),
        3
    );
    assert!(info_length > 100);
    let decoded: Vec<PsdLayer> = Formats::decode_psd(&bytes).unwrap();
    assert_eq!(decoded.len(), 1);
    assert_eq!(decoded[0].get_name_ref(), "PSB 图层");
    assert_eq!(decoded[0].get_image().as_raw(), layer.get_image().as_raw());
}

#[test]
fn psb_v2_composite_without_layers_uses_64bit_lengths() {
    let mut bytes: Vec<u8> = Vec::new();
    bytes.extend_from_slice(b"8BPS");
    push_u16(&mut bytes, 2);
    bytes.extend_from_slice(&[0; 6]);
    push_u16(&mut bytes, 3);
    push_u32(&mut bytes, 1);
    push_u32(&mut bytes, 1);
    push_u16(&mut bytes, 8);
    push_u16(&mut bytes, 3);
    push_u32(&mut bytes, 0);
    push_u32(&mut bytes, 0);
    push_u64(&mut bytes, 0);
    push_u16(&mut bytes, 0);
    bytes.extend_from_slice(&[255, 128, 0]);
    let layers: Vec<PsdLayer> = Formats::decode_psd(&bytes).unwrap();
    assert_eq!(layers[0].get_name_ref(), "Background");
    assert_eq!(layers[0].get_image().get_pixel(0, 0)[3], 1.0);
}

#[test]
fn psd_decodes_zip_and_zip_prediction_at_every_depth() {
    for compression in [2_u16, 3] {
        for depth in [8_u16, 16, 32] {
            let path: &str = match (compression, depth) {
                (2, 8) => "tests/fixtures/psd/zip2_8.psd",
                (2, 16) => "tests/fixtures/psd/zip2_16.psd",
                (2, 32) => "tests/fixtures/psd/zip2_32.psd",
                (3, 8) => "tests/fixtures/psd/zip3_8.psd",
                (3, 16) => "tests/fixtures/psd/zip3_16.psd",
                (3, 32) => "tests/fixtures/psd/zip3_32.psd",
                _ => unreachable!(),
            };
            let bytes: Vec<u8> = fs::read(path).unwrap();
            let layers: Vec<PsdLayer> = Formats::decode_psd(&bytes).unwrap();
            let pixel: [f32; 4] = layers[0].get_image().get_pixel(2, 1).0;
            let expected_alpha: f32 = match depth {
                8 => 232.0 / 255.0,
                16 => 65_000.0 / 65_535.0,
                32 => 65_000.0 / 65_535.0,
                _ => unreachable!(),
            };
            assert!(
                (pixel[3] - expected_alpha).abs() < 0.000_001,
                "{path}: {pixel:?}"
            );
            assert!(layers[0].get_image().get_pixel(0, 0)[0] >= 0.0);
        }
    }
}

#[test]
fn layer_mask_and_clipping_defaults_and_validation() {
    let layer: PsdLayer = PsdLayer::new(
        "m".to_string(),
        true,
        1.0,
        PsdBlend::Normal,
        psd_image(&[[1.0; 4]; 2]),
    )
    .unwrap();
    assert_eq!(layer.mask(), None);
    assert!(layer.get_mask_enabled());
    assert!(!layer.get_clipped());
    assert!(layer.clone().with_mask(vec![1.0], true).is_err());
    assert!(layer.clone().with_mask(vec![0.0, 1.1], true).is_err());
    assert!(layer.clone().with_mask(vec![0.0, f32::NAN], true).is_err());
    let masked: PsdLayer = layer
        .with_mask(vec![0.25, 0.75], false)
        .unwrap()
        .with_clipped(true);
    assert_eq!(masked.mask(), Some([0.25, 0.75].as_slice()));
    assert!(!masked.get_mask_enabled());
    assert!(masked.get_clipped());
}

#[test]
fn mask_and_clipping_roundtrip_and_affect_composite_independently() {
    let bottom: PsdLayer = PsdLayer::new(
        "bottom".to_string(),
        true,
        1.0,
        PsdBlend::Normal,
        psd_image(&[[1.0, 0.0, 0.0, 1.0], [1.0, 0.0, 0.0, 0.0]]),
    )
    .unwrap();
    let top: PsdLayer = PsdLayer::new(
        "top".to_string(),
        true,
        1.0,
        PsdBlend::Normal,
        psd_image(&[[0.0, 1.0, 0.0, 1.0]; 2]),
    )
    .unwrap()
    .with_mask(vec![1.0, 0.0], true)
    .unwrap()
    .with_clipped(true);
    let bytes: Vec<u8> = Formats::encode_psd(&[bottom, top.clone()]).unwrap();
    let decoded: Vec<PsdLayer> = Formats::decode_psd(&bytes).unwrap();
    assert_eq!(decoded[1].mask(), Some([1.0, 0.0].as_slice()));
    assert!(decoded[1].get_mask_enabled());
    assert!(decoded[1].get_clipped());
    let mask_length: usize = u32::from_be_bytes(bytes[34..38].try_into().unwrap()) as usize;
    let offset: usize = 38 + mask_length;
    assert_eq!(
        u16::from_be_bytes(bytes[offset..offset + 2].try_into().unwrap()),
        0
    );
    let pixel: [f32; 4] = decode_raw_composite(&bytes, offset);
    assert_eq!(pixel, [0.0, 1.0, 0.0, 1.0]);
    let disabled: PsdLayer = PsdLayer::new(
        "top".to_string(),
        true,
        1.0,
        PsdBlend::Normal,
        top.get_image().clone(),
    )
    .unwrap()
    .with_mask(vec![1.0, 0.0], false)
    .unwrap()
    .with_clipped(true);
    let decoded: Vec<PsdLayer> =
        Formats::decode_psd(&Formats::encode_psd(&[decoded[0].clone(), disabled]).unwrap())
            .unwrap();
    assert_eq!(decoded[1].mask(), Some([1.0, 0.0].as_slice()));
    assert!(!decoded[1].get_mask_enabled());
}

fn decode_raw_composite(bytes: &[u8], offset: usize) -> [f32; 4] {
    let mut result: [f32; 4] = [0.0; 4];
    for channel in 0..4 {
        result[channel] = f32::from_be_bytes(
            bytes[offset + 2 + channel * 8..offset + 6 + channel * 8]
                .try_into()
                .unwrap(),
        );
    }
    result
}

#[test]
fn psb_mask_clipping_export_roundtrip() {
    let bottom: PsdLayer = PsdLayer::new(
        "底层".to_string(),
        true,
        1.0,
        PsdBlend::Normal,
        psd_image(&[[1.0, 0.0, 0.0, 1.0], [1.0, 0.0, 0.0, 0.5]]),
    )
    .unwrap();
    let top: PsdLayer = PsdLayer::new(
        "剪贴 🎨".to_string(),
        true,
        0.75,
        PsdBlend::Normal,
        psd_image(&[[0.0, 1.0, 0.0, 1.0]; 2]),
    )
    .unwrap()
    .with_mask(vec![1.0, 0.25], true)
    .unwrap()
    .with_clipped(true);
    let layers: Vec<PsdLayer> = vec![bottom, top];
    let psb: Vec<u8> = Formats::encode_psb(&layers).unwrap();
    let psd: Vec<u8> = Formats::encode_psd(&layers).unwrap();
    let decoded: Vec<PsdLayer> = Formats::decode_psd(&psb).unwrap();
    assert_eq!(decoded[1].get_name_ref(), "剪贴 🎨");
    assert_eq!(decoded[1].mask(), Some([1.0, 0.25].as_slice()));
    assert!(decoded[1].get_clipped());
    assert!(Formats::decode_psd(&psd).is_ok());
    if let Ok(directory) = env::var("DARKROOM_PSD_EXPORT") {
        fs::write(format!("{directory}/interop.psb"), psb).unwrap();
        fs::write(format!("{directory}/interop.psd"), psd).unwrap();
    }
}

#[test]
fn psb_rejects_overflowing_and_truncated_64bit_lengths() {
    let valid: Vec<u8> = Formats::encode_psb(&[PsdLayer::new(
        "x".to_string(),
        true,
        1.0,
        PsdBlend::Normal,
        psd_image(&[[1.0; 4]; 2]),
    )
    .unwrap()])
    .unwrap();
    for offset in [30_usize, 38, 46] {
        let mut bytes: Vec<u8> = valid.clone();
        bytes[offset..offset + 8].copy_from_slice(&u64::MAX.to_be_bytes());
        assert!(Formats::decode_psd(&bytes).is_err());
    }
    for length in 0..valid.len() {
        assert!(
            Formats::decode_psd(&valid[..length]).is_err(),
            "prefix {length}"
        );
    }
}

#[test]
fn psd_mask_crop_is_scattered_and_out_of_canvas_is_rejected() {
    let crop: Vec<u8> = fs::read("tests/fixtures/psd/mask_crop.psd").unwrap();
    let layers: Vec<PsdLayer> = Formats::decode_psd(&crop).unwrap();
    assert_eq!(layers[0].mask(), Some([0.0, 128.0 / 255.0].as_slice()));
    let invalid: Vec<u8> = fs::read("tests/fixtures/psd/mask_invalid.psd").unwrap();
    assert!(Formats::decode_psd(&invalid).is_err());
}

#[test]
fn psd_tools_interoperability_fixtures_preserve_psb_zip_mask_and_clipping() {
    for name in ["interop.psd", "interop.psb"] {
        let bytes: Vec<u8> = fs::read(format!("tests/fixtures/psd/{name}")).unwrap();
        let layers: Vec<PsdLayer> =
            Formats::decode_psd(&bytes).unwrap_or_else(|error: String| panic!("{name}: {error}"));
        assert_eq!(layers.len(), 2);
        assert_eq!(layers[1].get_name_ref(), "剪贴 🎨");
        assert_eq!(layers[1].mask(), Some([1.0, 0.25].as_slice()));
        assert!(layers[1].get_clipped());
    }
}

#[test]
fn psd_32bit_roundtrip_preserves_hdr_straight_alpha_and_metadata() {
    let bottom: PsdLayer = PsdLayer::new(
        "bottom".to_string(),
        true,
        1.0,
        PsdBlend::Normal,
        psd_image(&[[-0.25, 0.0, 2.5, 0.25], [0.1, 0.2, 0.3, 0.75]]),
    )
    .unwrap();
    let top: PsdLayer = PsdLayer::new(
        "top".to_string(),
        false,
        128.0 / 255.0,
        PsdBlend::Multiply,
        psd_image(&[[4.0, -2.0, 0.5, 1.0], [0.0, 1.0, -1.0, 0.0]]),
    )
    .unwrap();
    let bytes: Vec<u8> = Formats::encode_psd(&[bottom.clone(), top.clone()]).unwrap();
    let decoded: Vec<PsdLayer> = Formats::decode_psd(&bytes).unwrap();
    assert_eq!(decoded.len(), 2);
    assert_eq!(decoded[0].get_name_ref(), "bottom");
    assert_eq!(decoded[1].get_name_ref(), "top");
    assert!(decoded[0].get_visible());
    assert!(!decoded[1].get_visible());
    assert_eq!(decoded[0].get_opacity(), 1.0);
    assert_eq!(decoded[1].get_opacity(), 128.0 / 255.0);
    assert_eq!(decoded[0].get_blend(), PsdBlend::Normal);
    assert_eq!(decoded[1].get_blend(), PsdBlend::Multiply);
    assert_eq!(
        decoded[0].get_image().get_pixel(0, 0).0,
        [-0.25, 0.0, 2.5, 0.25]
    );
    assert_eq!(
        decoded[1].get_image().get_pixel(0, 0).0,
        [4.0, -2.0, 0.5, 1.0]
    );
    assert_eq!(decoded[0].get_image().as_raw(), bottom.get_image().as_raw());
    assert_eq!(decoded[1].get_image().as_raw(), top.get_image().as_raw());
}

#[test]
fn psd_decodes_raw_32bit_layer_samples_as_linear_float() {
    let red: Vec<u8> = [-0.5_f32, 1.25_f32]
        .into_iter()
        .flat_map(f32::to_be_bytes)
        .collect();
    let green: Vec<u8> = [0.0_f32, 3.0_f32]
        .into_iter()
        .flat_map(f32::to_be_bytes)
        .collect();
    let blue: Vec<u8> = [2.0_f32, -1.0_f32]
        .into_iter()
        .flat_map(f32::to_be_bytes)
        .collect();
    let alpha: Vec<u8> = [0.25_f32, 0.75_f32]
        .into_iter()
        .flat_map(f32::to_be_bytes)
        .collect();
    let bytes: Vec<u8> = layer_psd(
        2,
        1,
        32,
        ("raw", false, 64, "scrn"),
        [red, green, blue, alpha],
        0,
    );
    let layers: Vec<PsdLayer> = Formats::decode_psd(&bytes).unwrap();
    assert_eq!(layers.len(), 1);
    assert_eq!(layers[0].get_name_ref(), "raw");
    assert!(!layers[0].get_visible());
    assert_eq!(layers[0].get_opacity(), 64.0 / 255.0);
    assert_eq!(layers[0].get_blend(), PsdBlend::Screen);
    assert_eq!(
        layers[0].get_image().get_pixel(0, 0).0,
        [-0.5, 0.0, 2.0, 0.25]
    );
    assert_eq!(
        layers[0].get_image().get_pixel(1, 0).0,
        [1.25, 3.0, -1.0, 0.75]
    );
}

#[test]
fn psd_without_layer_info_decodes_composite_as_background() {
    let bytes: Vec<u8> = raw_composite_psd(
        2,
        1,
        8,
        &[vec![255, 0], vec![0, 128], vec![0, 255], vec![64, 255]],
    );
    let layers: Vec<PsdLayer> = Formats::decode_psd(&bytes).unwrap();
    assert_eq!(layers.len(), 1);
    assert_eq!(layers[0].get_name_ref(), "Background");
    assert!(layers[0].get_visible());
    assert_eq!(layers[0].get_opacity(), 1.0);
    assert_eq!(layers[0].get_blend(), PsdBlend::Normal);
    assert_eq!(layers[0].get_image().get_pixel(0, 0)[0], 1.0);
    assert_eq!(layers[0].get_image().get_pixel(1, 0)[0], 0.0);
    assert!((layers[0].get_image().get_pixel(1, 0)[1] - 0.215_860_5).abs() < 0.000_01);
    assert_eq!(layers[0].get_image().get_pixel(0, 0)[3], 64.0 / 255.0);
}

#[test]
fn psd_decodes_raw_8_and_16_bit_srgb_with_normalized_alpha() {
    for depth in [8_u16, 16] {
        let max: u16 = if depth == 8 { 255 } else { 65_535 };
        let expected_green: f32 = if depth == 8 {
            0.212_230_76
        } else {
            0.214_041_14
        };
        let expected_alpha: f32 = f32::from(max / 4) / f32::from(max);
        let encode: fn(u16, usize) -> Vec<u8> = |value: u16, bytes: usize| {
            if bytes == 1 {
                vec![value as u8]
            } else {
                value.to_be_bytes().to_vec()
            }
        };
        let planes: [Vec<u8>; 4] = [
            encode(max, usize::from(depth / 8)),
            encode(max / 2, usize::from(depth / 8)),
            encode(0, usize::from(depth / 8)),
            encode(max / 4, usize::from(depth / 8)),
        ];
        let bytes: Vec<u8> = layer_psd(1, 1, depth, ("srgb", true, 255, "norm"), planes, 0);
        let layers: Vec<PsdLayer> = Formats::decode_psd(&bytes).unwrap();
        let pixel: [f32; 4] = layers[0].get_image().get_pixel(0, 0).0;
        assert_eq!(pixel[0], 1.0);
        assert!((pixel[1] - expected_green).abs() < 0.000_01);
        assert_eq!(pixel[2], 0.0);
        assert!((pixel[3] - expected_alpha).abs() < 0.000_01);
    }
}

#[test]
fn psd_decodes_rle_layers_at_every_supported_depth() {
    for depth in [8_u16, 16, 32] {
        let sample_bytes: usize = usize::from(depth / 8);
        let mut planes: [Vec<u8>; 4] = [Vec::new(), Vec::new(), Vec::new(), Vec::new()];
        for (channel, plane) in planes.iter_mut().enumerate() {
            for pixel in 0..6_u16 {
                let value: u16 = ((u32::from(pixel) * 10_000 + u32::from(channel as u16) * 1_000)
                    % 65_536) as u16;
                match depth {
                    8 => plane.push(value as u8),
                    16 => plane.extend_from_slice(&value.to_be_bytes()),
                    32 => plane.extend_from_slice(&(f32::from(value) / 65_535.0_f32).to_be_bytes()),
                    _ => {}
                }
            }
            assert_eq!(plane.len(), 6 * sample_bytes);
        }
        let bytes: Vec<u8> = layer_psd(3, 2, depth, ("rle", true, 255, "over"), planes, 1);
        let layers: Vec<PsdLayer> = Formats::decode_psd(&bytes).unwrap();
        assert_eq!(layers[0].get_image().dimensions(), (3, 2));
        assert_eq!(layers[0].get_blend(), PsdBlend::Overlay);
        let expected_alpha: f32 = match depth {
            8 => 8.0 / 255.0,
            16 => 53_000.0 / 65_535.0,
            32 => 53_000.0 / 65_535.0,
            _ => 0.0,
        };
        assert_eq!(layers[0].get_image().get_pixel(2, 1)[3], expected_alpha);
    }
}

#[test]
fn psd_decodes_rle_composite_with_a_shared_row_table() {
    let bytes: Vec<u8> = rle_composite_psd(
        3,
        2,
        8,
        &[vec![255; 6], vec![0; 6], vec![128; 6], vec![64; 6]],
    );
    let layers: Vec<PsdLayer> = Formats::decode_psd(&bytes).unwrap();
    assert_eq!(layers[0].get_name_ref(), "Background");
    assert_eq!(layers[0].get_image().get_pixel(2, 1)[0], 1.0);
    assert_eq!(layers[0].get_image().get_pixel(2, 1)[1], 0.0);
    assert!((layers[0].get_image().get_pixel(2, 1)[2] - 0.215_860_5).abs() < 0.000_01);
    assert!((layers[0].get_image().get_pixel(2, 1)[3] - 64.0 / 255.0).abs() < 0.000_01);
}

#[test]
fn psd_unicode_names_and_all_blend_modes_roundtrip() {
    let blends: [PsdBlend; 12] = [
        PsdBlend::Normal,
        PsdBlend::Multiply,
        PsdBlend::Screen,
        PsdBlend::Overlay,
        PsdBlend::Lighten,
        PsdBlend::Darken,
        PsdBlend::Difference,
        PsdBlend::ColorDodge,
        PsdBlend::ColorBurn,
        PsdBlend::SoftLight,
        PsdBlend::HardLight,
        PsdBlend::Exclusion,
    ];
    let layers: Vec<PsdLayer> = blends
        .iter()
        .enumerate()
        .map(|(index, blend): (usize, &PsdBlend)| {
            PsdLayer::new(
                format!("图层 {index} 🎨"),
                index % 2 == 0,
                1.0,
                *blend,
                psd_image(&[[0.25, 0.5, 0.75, 1.0]; 2]),
            )
            .unwrap()
        })
        .collect();
    let decoded: Vec<PsdLayer> =
        Formats::decode_psd(&Formats::encode_psd(&layers).unwrap()).unwrap();
    assert_eq!(decoded.len(), blends.len());
    for (index, layer) in decoded.iter().enumerate() {
        assert_eq!(layer.get_name_ref(), &format!("图层 {index} 🎨"));
        assert_eq!(layer.get_visible(), index % 2 == 0);
        assert_eq!(layer.get_blend(), blends[index]);
    }
}

#[test]
fn psd_preserves_negative_and_over_one_alpha_samples() {
    let layer: PsdLayer = PsdLayer::new(
        "alpha".to_string(),
        true,
        1.0,
        PsdBlend::Normal,
        psd_image(&[[-1.0, 2.0, -3.0, -0.5], [4.0, 5.0, 6.0, 2.0]]),
    )
    .unwrap();
    let decoded: Vec<PsdLayer> =
        Formats::decode_psd(&Formats::encode_psd(&[layer]).unwrap()).unwrap();
    assert_eq!(
        decoded[0].get_image().get_pixel(0, 0).0,
        [-1.0, 2.0, -3.0, -0.5]
    );
    assert_eq!(
        decoded[0].get_image().get_pixel(1, 0).0,
        [4.0, 5.0, 6.0, 2.0]
    );
}

#[test]
fn psd_rejects_psb_invalid_mode_depth_and_compression() {
    let valid: Vec<u8> = layer_psd(
        1,
        1,
        8,
        ("x", true, 255, "norm"),
        [vec![1], vec![2], vec![3], vec![4]],
        0,
    );
    for (offset, value) in [(4_usize, 2_u16), (22, 1), (24, 1)] {
        let mut bytes: Vec<u8> = valid.clone();
        bytes[offset..offset + 2].copy_from_slice(&value.to_be_bytes());
        assert!(Formats::decode_psd(&bytes).is_err());
    }
    let channel_offset: usize = first_channel_offset(&valid);
    for compression in [2_u16, 3] {
        let mut bytes: Vec<u8> = valid.clone();
        bytes[channel_offset..channel_offset + 2].copy_from_slice(&compression.to_be_bytes());
        assert!(Formats::decode_psd(&bytes).is_err());
    }
    let mut composite: Vec<u8> = raw_composite_psd(1, 1, 8, &[vec![1], vec![2], vec![3]]);
    composite[38..40].copy_from_slice(&2_u16.to_be_bytes());
    assert!(Formats::decode_psd(&composite).is_err());
}

#[test]
fn psd_rejects_groups_invalid_masks_clipping_extra_channels_and_unknown_blends() {
    let image: Rgba32FImage = Rgba32FImage::from_raw(1, 1, vec![1.0, 2.0, 3.0, 4.0]).unwrap();
    let layer: PsdLayer =
        PsdLayer::new("x".repeat(200), true, 1.0, PsdBlend::Normal, image).unwrap();
    let valid: Vec<u8> = Formats::encode_psd(&[layer]).unwrap();
    let mut bytes: Vec<u8> = valid.clone();
    bytes[60..62].copy_from_slice(&5_u16.to_be_bytes());
    assert!(Formats::decode_psd(&bytes).is_err());
    bytes = valid.clone();
    bytes[90..94].copy_from_slice(b"xxxx");
    assert!(Formats::decode_psd(&bytes).is_err());
    bytes = valid.clone();
    bytes[95] = 2;
    assert!(Formats::decode_psd(&bytes).is_err());
    bytes = valid.clone();
    bytes[102..106].copy_from_slice(&1_u32.to_be_bytes());
    assert!(Formats::decode_psd(&bytes).is_err());
    for key in [b"lsct", b"SoLd", b"lmfx", b"clbl"] {
        bytes = valid.clone();
        let unicode_key: usize = unicode_key_offset(&bytes);
        bytes[unicode_key..unicode_key + 4].copy_from_slice(key);
        assert!(Formats::decode_psd(&bytes).is_err());
    }
}

#[test]
fn psd_rejects_out_of_canvas_and_nonfinite_layers() {
    let mut bytes: Vec<u8> = layer_psd(
        1,
        1,
        8,
        ("x", true, 255, "norm"),
        [vec![1], vec![2], vec![3], vec![4]],
        0,
    );
    bytes[56..60].copy_from_slice(&2_i32.to_be_bytes());
    assert!(Formats::decode_psd(&bytes).is_err());
    let mut bytes: Vec<u8> = layer_psd(
        1,
        1,
        32,
        ("x", true, 255, "norm"),
        [
            f32::NAN.to_be_bytes().to_vec(),
            0.0_f32.to_be_bytes().to_vec(),
            0.0_f32.to_be_bytes().to_vec(),
            1.0_f32.to_be_bytes().to_vec(),
        ],
        0,
    );
    assert!(Formats::decode_psd(&bytes).is_err());
    let channel_offset: usize = first_channel_offset(&bytes);
    bytes[channel_offset + 2..channel_offset + 6].copy_from_slice(&f32::INFINITY.to_be_bytes());
    assert!(Formats::decode_psd(&bytes).is_err());
}

#[test]
fn psd_rejects_truncated_and_malicious_lengths() {
    let valid: Vec<u8> = layer_psd(
        1,
        1,
        8,
        ("x", true, 255, "norm"),
        [vec![1], vec![2], vec![3], vec![4]],
        0,
    );
    for cut in [0_usize, 1, 4, 25, 33, 37, 41, 42, 60, valid.len() - 1] {
        assert!(Formats::decode_psd(&valid[..cut]).is_err());
    }
    for offset in [26_usize, 30, 34, 38, 64, 98] {
        let mut bytes: Vec<u8> = valid.clone();
        bytes[offset..offset + 4].copy_from_slice(&u32::MAX.to_be_bytes());
        assert!(Formats::decode_psd(&bytes).is_err());
    }
    let mut huge: Vec<u8> = valid.clone();
    huge[14..18].copy_from_slice(&u32::MAX.to_be_bytes());
    huge[18..22].copy_from_slice(&u32::MAX.to_be_bytes());
    assert!(Formats::decode_psd(&huge).is_err());
}

#[test]
fn psd_rejects_invalid_constructor_and_encode_inputs() {
    let image: Rgba32FImage = psd_image(&[[0.0, 0.0, 0.0, 1.0]; 2]);
    for opacity in [-0.1_f32, 1.1, f32::NAN, f32::INFINITY] {
        assert!(
            PsdLayer::new(
                "x".to_string(),
                true,
                opacity,
                PsdBlend::Normal,
                image.clone()
            )
            .is_err()
        );
    }
    let mut nonfinite: Vec<f32> = image.as_raw().clone();
    nonfinite[0] = f32::NAN;
    let invalid: Rgba32FImage = Rgba32FImage::from_raw(2, 1, nonfinite).unwrap();
    assert!(PsdLayer::new("x".to_string(), true, 1.0, PsdBlend::Normal, invalid).is_err());
    assert!(Formats::encode_psd(&[]).is_err());
    let first: PsdLayer =
        PsdLayer::new("a".to_string(), true, 1.0, PsdBlend::Normal, image.clone()).unwrap();
    let odd: Rgba32FImage = Rgba32FImage::from_raw(1, 1, vec![0.0; 4]).unwrap();
    let second: PsdLayer =
        PsdLayer::new("b".to_string(), true, 1.0, PsdBlend::Normal, odd).unwrap();
    assert!(Formats::encode_psd(&[first, second]).is_err());
}

fn first_channel_offset(bytes: &[u8]) -> usize {
    let extra_length: usize = u32::from_be_bytes(bytes[98..102].try_into().unwrap()) as usize;
    102 + extra_length
}

fn unicode_key_offset(bytes: &[u8]) -> usize {
    let extra: usize = 102;
    let name_length: usize = usize::from(bytes[extra + 8]);
    let padded_name: usize = (name_length + 1).div_ceil(4) * 4;
    extra + 8 + padded_name + 4
}

#[test]
fn psd_three_channel_composite_gets_opaque_alpha() {
    let bytes: Vec<u8> = raw_composite_psd(1, 1, 8, &[vec![255], vec![0], vec![0]]);
    let layers: Vec<PsdLayer> = Formats::decode_psd(&bytes).unwrap();
    assert_eq!(
        layers[0].get_image().get_pixel(0, 0).0,
        [1.0, 0.0, 0.0, 1.0]
    );
}

#[test]
fn psd_accepts_a_smaller_layer_fully_inside_the_canvas() {
    let mut bytes: Vec<u8> = layer_psd(
        1,
        1,
        8,
        ("x", true, 255, "norm"),
        [vec![255], vec![0], vec![0], vec![255]],
        0,
    );
    bytes[14..18].copy_from_slice(&2_u32.to_be_bytes());
    bytes[18..22].copy_from_slice(&2_u32.to_be_bytes());
    bytes[44..48].copy_from_slice(&1_i32.to_be_bytes());
    bytes[48..52].copy_from_slice(&1_i32.to_be_bytes());
    bytes[52..56].copy_from_slice(&2_i32.to_be_bytes());
    bytes[56..60].copy_from_slice(&2_i32.to_be_bytes());
    let layer_mask_length: usize = u32::from_be_bytes(bytes[34..38].try_into().unwrap()) as usize;
    let composite_offset: usize = 38 + layer_mask_length;
    bytes.truncate(composite_offset);
    push_u16(&mut bytes, 0);
    bytes.extend_from_slice(&[0_u8; 12]);
    let layers: Vec<PsdLayer> = Formats::decode_psd(&bytes).unwrap();
    assert_eq!(layers[0].get_image().dimensions(), (2, 2));
    assert_eq!(layers[0].get_image().get_pixel(0, 0).0, [0.0; 4]);
    assert_eq!(
        layers[0].get_image().get_pixel(1, 1).0,
        [1.0, 0.0, 0.0, 1.0]
    );
}

#[test]
fn psd_rejects_malformed_packbits_and_excessive_layer_counts() {
    let mut bytes: Vec<u8> = layer_psd(
        1,
        1,
        8,
        ("x", true, 255, "norm"),
        [vec![1], vec![2], vec![3], vec![4]],
        1,
    );
    let channel: usize = first_channel_offset(&bytes);
    bytes[channel + 4] = 127;
    assert!(Formats::decode_psd(&bytes).is_err());
    let mut bytes: Vec<u8> = layer_psd(
        1,
        1,
        8,
        ("x", true, 255, "norm"),
        [vec![1], vec![2], vec![3], vec![4]],
        1,
    );
    let channel: usize = first_channel_offset(&bytes);
    bytes[channel + 2..channel + 4].copy_from_slice(&u16::MAX.to_be_bytes());
    assert!(Formats::decode_psd(&bytes).is_err());
    let mut bytes: Vec<u8> = layer_psd(
        1,
        1,
        8,
        ("x", true, 255, "norm"),
        [vec![1], vec![2], vec![3], vec![4]],
        0,
    );
    bytes[42..44].copy_from_slice(&4097_i16.to_be_bytes());
    assert!(Formats::decode_psd(&bytes).is_err());
}

#[test]
fn psd_long_unicode_names_survive_pascal_truncation() {
    let name: String = "🎨".repeat(300);
    let layer: PsdLayer = PsdLayer::new(
        name.clone(),
        true,
        1.0,
        PsdBlend::Normal,
        psd_image(&[[0.0, 0.0, 0.0, 1.0]; 2]),
    )
    .unwrap();
    let decoded: Vec<PsdLayer> =
        Formats::decode_psd(&Formats::encode_psd(&[layer]).unwrap()).unwrap();
    assert_eq!(decoded[0].get_name_ref(), &name);
}

#[test]
fn psd_wide_32bit_layers_fall_back_to_raw_channels() {
    let pixels: Vec<f32> = [0.25, 0.5, 0.75, 1.0].repeat(20_000);
    let image: Rgba32FImage = Rgba32FImage::from_raw(20_000, 1, pixels).unwrap();
    let layer: PsdLayer =
        PsdLayer::new("wide".to_string(), true, 1.0, PsdBlend::Normal, image).unwrap();
    let bytes: Vec<u8> = Formats::encode_psd(&[layer]).unwrap();
    let channel: usize = first_channel_offset(&bytes);
    assert_eq!(
        u16::from_be_bytes(bytes[channel..channel + 2].try_into().unwrap()),
        0
    );
    let decoded: Vec<PsdLayer> = Formats::decode_psd(&bytes).unwrap();
    assert_eq!(
        decoded[0].get_image().get_pixel(19_999, 0).0,
        [0.25, 0.5, 0.75, 1.0]
    );
}

#[test]
fn psd_rejects_nonfinite_composite_samples() {
    let bytes: Vec<u8> = raw_composite_psd(
        1,
        1,
        32,
        &[
            f32::NAN.to_be_bytes().to_vec(),
            0.0_f32.to_be_bytes().to_vec(),
            0.0_f32.to_be_bytes().to_vec(),
            1.0_f32.to_be_bytes().to_vec(),
        ],
    );
    assert!(Formats::decode_psd(&bytes).is_err());
}

#[test]
fn psd_rejects_huge_truncated_composites_before_large_allocation() {
    for compression in [0_u16, 1] {
        let mut bytes: Vec<u8> = psd_header(1, 67_108_864, 8, 3);
        push_u32(&mut bytes, 0);
        push_u16(&mut bytes, compression);
        assert!(Formats::decode_psd(&bytes).is_err());
    }
}

#[test]
fn psd_rejects_nonempty_global_layer_masks() {
    let bytes: Vec<u8> = layer_psd(
        1,
        1,
        8,
        ("x", true, 255, "norm"),
        [vec![1], vec![2], vec![3], vec![4]],
        0,
    );
    let info_length: usize = u32::from_be_bytes(bytes[38..42].try_into().unwrap()) as usize;
    let global_mask_offset: usize = 42 + info_length;
    let mut malformed: Vec<u8> = bytes;
    malformed[global_mask_offset..global_mask_offset + 4].copy_from_slice(&1_u32.to_be_bytes());
    assert!(Formats::decode_psd(&malformed).is_err());
}

fn encoded_composite(bytes: &[u8], width: u32, height: u32) -> Rgba32FImage {
    let layer_mask_length: usize = u32::from_be_bytes(bytes[34..38].try_into().unwrap()) as usize;
    let offset: usize = 38 + layer_mask_length;
    assert_eq!(
        u16::from_be_bytes(bytes[offset..offset + 2].try_into().unwrap()),
        0
    );
    let plane_length: usize = width as usize * height as usize * 4;
    let mut rgba: Vec<f32> = Vec::with_capacity(plane_length * 4);
    for pixel in 0..width as usize * height as usize {
        for channel in 0..4_usize {
            let start: usize = offset + 2 + channel * plane_length + pixel * 4;
            rgba.push(f32::from_be_bytes(
                bytes[start..start + 4].try_into().unwrap(),
            ));
        }
    }
    Rgba32FImage::from_raw(width, height, rgba).unwrap()
}

fn expected_blend(source: f32, destination: f32, blend: PsdBlend) -> f32 {
    match blend {
        PsdBlend::Normal => source,
        PsdBlend::Multiply => source * destination,
        PsdBlend::Screen => source + destination - source * destination,
        PsdBlend::Overlay if destination <= 0.5 => 2.0 * source * destination,
        PsdBlend::Overlay => 1.0 - 2.0 * (1.0 - source) * (1.0 - destination),
        PsdBlend::Lighten => source.max(destination),
        PsdBlend::Darken => source.min(destination),
        PsdBlend::Difference => (source - destination).abs(),
        PsdBlend::ColorDodge if destination <= 0.0 => 0.0,
        PsdBlend::ColorDodge => (destination / (1.0 - source)).min(f32::MAX),
        PsdBlend::ColorBurn if destination >= 1.0 => 1.0,
        PsdBlend::ColorBurn => 1.0 - ((1.0 - destination) / source.max(f32::EPSILON)).min(1.0),
        PsdBlend::SoftLight if source <= 0.5 => {
            destination - (1.0 - 2.0 * source) * destination * (1.0 - destination)
        }
        PsdBlend::SoftLight => {
            destination
                + (2.0 * source - 1.0)
                    * ((if destination <= 0.25 {
                        ((16.0 * destination - 12.0) * destination + 4.0) * destination
                    } else {
                        destination.sqrt()
                    }) - destination)
        }
        PsdBlend::HardLight if source <= 0.5 => 2.0 * source * destination,
        PsdBlend::HardLight => 1.0 - 2.0 * (1.0 - source) * (1.0 - destination),
        PsdBlend::Exclusion => source + destination - 2.0 * source * destination,
        _ => unreachable!(),
    }
}

fn expected_composite(
    destination: [f32; 4],
    source: [f32; 4],
    opacity: f32,
    blend: PsdBlend,
) -> [f32; 4] {
    let source_alpha: f32 = source[3] * opacity;
    if source_alpha <= 0.0 {
        return destination;
    }
    let destination_alpha: f32 = destination[3];
    if destination_alpha == 0.0 {
        return [source[0], source[1], source[2], source_alpha];
    }
    let retained: f32 = destination_alpha * (1.0 - source_alpha);
    let alpha: f32 = source_alpha + retained;
    let mut output: [f32; 4] = [0.0; 4];
    for channel in 0..3 {
        let mixed: f32 = if blend == PsdBlend::Normal {
            source[channel]
        } else {
            let blended: f32 = expected_blend(source[channel], destination[channel], blend);
            source[channel] * (1.0 - destination_alpha) + blended * destination_alpha
        };
        output[channel] =
            mixed * (source_alpha / alpha) + destination[channel] * (retained / alpha);
    }
    output[3] = alpha;
    output
}

fn assert_pixel_close(actual: [f32; 4], expected: [f32; 4]) {
    for channel in 0..4 {
        assert!((actual[channel] - expected[channel]).abs() < 0.000_001);
    }
}

#[test]
fn psd_composite_uses_normal_straight_alpha() {
    let bottom: [f32; 4] = [0.8, 0.2, 0.1, 1.0];
    let top: [f32; 4] = [0.2, 0.4, 0.6, 0.5];
    let layers: Vec<PsdLayer> = vec![
        PsdLayer::new(
            "bottom".to_string(),
            true,
            1.0,
            PsdBlend::Normal,
            psd_image(&[bottom, bottom]),
        )
        .unwrap(),
        PsdLayer::new(
            "top".to_string(),
            true,
            1.0,
            PsdBlend::Normal,
            psd_image(&[top, top]),
        )
        .unwrap(),
    ];
    let bytes: Vec<u8> = Formats::encode_psd(&layers).unwrap();
    let composite: Rgba32FImage = encoded_composite(&bytes, 2, 1);
    let expected: [f32; 4] = expected_composite(bottom, top, 1.0, PsdBlend::Normal);
    assert_pixel_close(composite.get_pixel(0, 0).0, expected);
    assert_pixel_close(composite.get_pixel(1, 0).0, expected);
}

#[test]
fn psd_composite_applies_every_blend_mode() {
    let bottom: [f32; 4] = [0.8, 0.4, 0.2, 1.0];
    let top: [f32; 4] = [0.5, 0.6, 0.7, 1.0];
    let blends: [PsdBlend; 12] = [
        PsdBlend::Normal,
        PsdBlend::Multiply,
        PsdBlend::Screen,
        PsdBlend::Overlay,
        PsdBlend::Lighten,
        PsdBlend::Darken,
        PsdBlend::Difference,
        PsdBlend::ColorDodge,
        PsdBlend::ColorBurn,
        PsdBlend::SoftLight,
        PsdBlend::HardLight,
        PsdBlend::Exclusion,
    ];
    for blend in blends {
        let layers: Vec<PsdLayer> = vec![
            PsdLayer::new(
                "bottom".to_string(),
                true,
                1.0,
                PsdBlend::Normal,
                psd_image(&[bottom, bottom]),
            )
            .unwrap(),
            PsdLayer::new("top".to_string(), true, 1.0, blend, psd_image(&[top, top])).unwrap(),
        ];
        let bytes: Vec<u8> = Formats::encode_psd(&layers).unwrap();
        let composite: Rgba32FImage = encoded_composite(&bytes, 2, 1);
        let expected: [f32; 4] = expected_composite(bottom, top, 1.0, blend);
        assert_pixel_close(composite.get_pixel(0, 0).0, expected);
    }
}

#[test]
fn psd_composite_applies_layer_opacity() {
    let bottom: [f32; 4] = [0.8, 0.4, 0.2, 1.0];
    let top: [f32; 4] = [0.5, 0.6, 0.7, 1.0];
    let layers: Vec<PsdLayer> = vec![
        PsdLayer::new(
            "bottom".to_string(),
            true,
            1.0,
            PsdBlend::Normal,
            psd_image(&[bottom, bottom]),
        )
        .unwrap(),
        PsdLayer::new(
            "top".to_string(),
            true,
            0.25,
            PsdBlend::Multiply,
            psd_image(&[top, top]),
        )
        .unwrap(),
    ];
    let bytes: Vec<u8> = Formats::encode_psd(&layers).unwrap();
    let composite: Rgba32FImage = encoded_composite(&bytes, 2, 1);
    let expected: [f32; 4] = expected_composite(bottom, top, 0.25, PsdBlend::Multiply);
    assert_pixel_close(composite.get_pixel(0, 0).0, expected);
}

#[test]
fn psd_composite_skips_hidden_and_zero_opacity_layers() {
    let hidden: [f32; 4] = [1.0, 0.0, 0.0, 1.0];
    let zero: [f32; 4] = [0.0, 1.0, 0.0, 1.0];
    let visible: [f32; 4] = [0.1, 0.2, 0.3, 1.0];
    let layers: Vec<PsdLayer> = vec![
        PsdLayer::new(
            "hidden".to_string(),
            false,
            1.0,
            PsdBlend::Normal,
            psd_image(&[hidden, hidden]),
        )
        .unwrap(),
        PsdLayer::new(
            "zero".to_string(),
            true,
            0.0,
            PsdBlend::Normal,
            psd_image(&[zero, zero]),
        )
        .unwrap(),
        PsdLayer::new(
            "visible".to_string(),
            true,
            1.0,
            PsdBlend::Normal,
            psd_image(&[visible, visible]),
        )
        .unwrap(),
    ];
    let bytes: Vec<u8> = Formats::encode_psd(&layers).unwrap();
    let composite: Rgba32FImage = encoded_composite(&bytes, 2, 1);
    assert_pixel_close(composite.get_pixel(0, 0).0, visible);
}

#[test]
fn psd_composite_skips_zero_opacity_top_layer() {
    let bottom: [f32; 4] = [0.2, 0.4, 0.6, 1.0];
    let top: [f32; 4] = [0.9, 0.1, 0.3, 1.0];
    let layers: Vec<PsdLayer> = vec![
        PsdLayer::new(
            "bottom".to_string(),
            true,
            1.0,
            PsdBlend::Normal,
            psd_image(&[bottom, bottom]),
        )
        .unwrap(),
        PsdLayer::new(
            "top".to_string(),
            true,
            0.0,
            PsdBlend::Multiply,
            psd_image(&[top, top]),
        )
        .unwrap(),
    ];
    let bytes: Vec<u8> = Formats::encode_psd(&layers).unwrap();
    let composite: Rgba32FImage = encoded_composite(&bytes, 2, 1);
    assert_pixel_close(composite.get_pixel(0, 0).0, bottom);
}

#[test]
fn psd_composite_preserves_transparent_pixels() {
    let transparent_bottom: [f32; 4] = [0.8, 0.2, 0.1, 0.0];
    let transparent_top: [f32; 4] = [0.1, 0.9, 0.3, 0.0];
    let opaque_bottom: [f32; 4] = [0.4, 0.5, 0.6, 1.0];
    let layers: Vec<PsdLayer> = vec![
        PsdLayer::new(
            "bottom".to_string(),
            true,
            1.0,
            PsdBlend::Normal,
            psd_image(&[transparent_bottom, opaque_bottom]),
        )
        .unwrap(),
        PsdLayer::new(
            "top".to_string(),
            true,
            1.0,
            PsdBlend::Normal,
            psd_image(&[transparent_top, transparent_top]),
        )
        .unwrap(),
    ];
    let bytes: Vec<u8> = Formats::encode_psd(&layers).unwrap();
    let composite: Rgba32FImage = encoded_composite(&bytes, 2, 1);
    assert_pixel_close(composite.get_pixel(0, 0).0, [0.0, 0.0, 0.0, 0.0]);
    assert_pixel_close(composite.get_pixel(1, 0).0, opaque_bottom);
}

fn expected_srgb(value: f32) -> f32 {
    if value <= 0.040_45 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

#[test]
fn psd_encoder_writes_utf8_pascal_and_luni_for_non_ascii() {
    let layer: PsdLayer = PsdLayer::new(
        "A🌙".to_string(),
        true,
        1.0,
        PsdBlend::Normal,
        psd_image(&[[0.0, 0.0, 0.0, 1.0]; 2]),
    )
    .unwrap();
    let bytes: Vec<u8> = Formats::encode_psd(&[layer]).unwrap();
    let extra: usize = 102;
    assert_eq!(bytes[extra + 8], 5);
    assert_eq!(
        &bytes[extra + 9..extra + 14],
        &[0x41, 0xf0, 0x9f, 0x8c, 0x99]
    );
    assert_eq!(&bytes[extra + 14..extra + 16], &[0, 0]);
    assert_eq!(&bytes[extra + 16..extra + 20], b"8BIM");
    assert_eq!(&bytes[extra + 20..extra + 24], b"luni");
}

#[test]
fn psd_encoder_omits_redundant_unicode_block_for_ascii_names() {
    let layer: PsdLayer = PsdLayer::new(
        "ASCII".to_string(),
        true,
        1.0,
        PsdBlend::Normal,
        psd_image(&[[0.0, 0.0, 0.0, 1.0]; 2]),
    )
    .unwrap();
    let bytes: Vec<u8> = Formats::encode_psd(&[layer]).unwrap();
    let extra_length: usize = u32::from_be_bytes(bytes[98..102].try_into().unwrap()) as usize;
    assert_eq!(extra_length, 16);
    assert_eq!(&bytes[111..116], b"ASCII");
}

#[test]
fn psd_decodes_utf8_pascal_name_without_luni() {
    let bytes: Vec<u8> = layer_psd(
        1,
        1,
        8,
        ("图层🌙", true, 255, "norm"),
        [vec![1], vec![2], vec![3], vec![4]],
        0,
    );
    let layers: Vec<PsdLayer> = Formats::decode_psd(&bytes).unwrap();
    assert_eq!(layers[0].get_name_ref(), "图层🌙");
}

#[test]
fn psd_decodes_psd_tools_raw_and_rle_layers() {
    let layers: Vec<PsdLayer> =
        Formats::decode_psd(include_bytes!("../fixtures/psd/layered8.psd")).unwrap();
    assert_eq!(layers.len(), 4);
    assert!(!layers[0].get_name_ref().is_empty());
    assert!(layers[0].get_visible());
    assert_eq!(layers[0].get_opacity(), 1.0);
    assert_eq!(layers[0].get_blend(), PsdBlend::Normal);
    assert_eq!(layers[1].get_opacity(), 173.0 / 255.0);
    assert_eq!(layers[1].get_blend(), PsdBlend::Multiply);
    assert_eq!(layers[2].get_opacity(), 91.0 / 255.0);
    assert_eq!(layers[2].get_blend(), PsdBlend::Screen);
    assert!(!layers[3].get_visible());
    assert_eq!(layers[3].get_opacity(), 137.0 / 255.0);
    assert_eq!(layers[3].get_blend(), PsdBlend::Difference);
    assert_pixel_close(
        layers[0].get_image().get_pixel(0, 0).0,
        [
            0.0,
            expected_srgb(11.0 / 255.0),
            expected_srgb(23.0 / 255.0),
            0.0,
        ],
    );
    assert_pixel_close(
        layers[2].get_image().get_pixel(0, 0).0,
        [
            expected_srgb(62.0 / 255.0),
            expected_srgb(105.0 / 255.0),
            expected_srgb(49.0 / 255.0),
            0.0,
        ],
    );
    assert_pixel_close(
        layers[3].get_image().get_pixel(12, 8).0,
        [
            expected_srgb(121.0 / 255.0),
            expected_srgb(164.0 / 255.0),
            expected_srgb(82.0 / 255.0),
            1.0,
        ],
    );
}

#[test]
fn psd_decodes_psd_tools_rle_composite() {
    let layers: Vec<PsdLayer> =
        Formats::decode_psd(include_bytes!("../fixtures/psd/flat16.psd")).unwrap();
    assert_eq!(layers.len(), 1);
    assert_eq!(layers[0].get_name_ref(), "Background");
    assert_eq!(layers[0].get_image().dimensions(), (13, 9));
    assert_pixel_close(
        layers[0].get_image().get_pixel(0, 0).0,
        [
            expected_srgb(39_596.0 / 65_535.0),
            expected_srgb(30_582.0 / 65_535.0),
            expected_srgb(17_884.0 / 65_535.0),
            1.0,
        ],
    );
    assert_pixel_close(
        layers[0].get_image().get_pixel(12, 8).0,
        [
            expected_srgb(38_912.0 / 65_535.0),
            expected_srgb(13_594.0 / 65_535.0),
            expected_srgb(33_944.0 / 65_535.0),
            1.0,
        ],
    );
}

#[test]
fn psd_decodes_remaining_psd_tools_fixtures() {
    let layered16: Vec<PsdLayer> =
        Formats::decode_psd(include_bytes!("../fixtures/psd/layered16.psd")).unwrap();
    let hdr32: Vec<PsdLayer> =
        Formats::decode_psd(include_bytes!("../fixtures/psd/hdr32.psd")).unwrap();
    assert_eq!(layered16.len(), 3);
    assert_eq!(hdr32.len(), 3);
    assert_eq!(layered16[1].get_blend(), PsdBlend::Overlay);
    assert_eq!(layered16[2].get_blend(), PsdBlend::ColorDodge);
    assert_eq!(hdr32[1].get_blend(), PsdBlend::Screen);
    assert!(!hdr32[2].get_visible());
}

fn layer_count_offset(bytes: &[u8]) -> usize {
    42 + u32::from_be_bytes(bytes[30..34].try_into().unwrap()) as usize
}

#[test]
fn psd_accepts_negative_layer_counts_and_rejects_overflowing_counts() {
    let mut bytes: Vec<u8> = include_bytes!("../fixtures/psd/layered8.psd").to_vec();
    let offset: usize = layer_count_offset(&bytes);
    bytes[offset..offset + 2].copy_from_slice(&(-4_i16).to_be_bytes());
    let layers: Vec<PsdLayer> = Formats::decode_psd(&bytes).unwrap();
    assert_eq!(layers.len(), 4);
    bytes[offset..offset + 2].copy_from_slice(&i16::MIN.to_be_bytes());
    assert!(Formats::decode_psd(&bytes).is_err());
}

#[test]
fn psd_rejects_unsupported_flag_bits() {
    let mut bytes: Vec<u8> = include_bytes!("../fixtures/psd/layered8.psd").to_vec();
    let offset: usize = layer_count_offset(&bytes) + 54;
    bytes[offset] = 0x80;
    assert!(Formats::decode_psd(&bytes).is_err());
}

fn decode_test_packbits(data: &[u8], expected: usize) -> Vec<u8> {
    let mut output: Vec<u8> = Vec::new();
    let mut offset: usize = 0;
    while offset < data.len() {
        let control: u8 = data[offset];
        offset += 1;
        match control {
            0..=127 => {
                let length: usize = usize::from(control) + 1;
                output.extend_from_slice(&data[offset..offset + length]);
                offset += length;
            }
            128 => {}
            129..=255 => {
                let length: usize = 257 - usize::from(control);
                output.resize(output.len() + length, data[offset]);
                offset += 1;
            }
        }
    }
    assert_eq!(output.len(), expected);
    output
}

#[test]
fn psd_encoder_writes_rle_row_table_before_payload() {
    let pixels: Vec<f32> = vec![
        0.1, 0.2, 0.3, 1.0, 0.4, 0.5, 0.6, 0.5, 0.7, 0.8, 0.9, 0.0, 1.0, 0.2, 0.4, 1.0, 0.3, 0.6,
        0.9, 0.25, 0.2, 0.4, 0.8, 0.75,
    ];
    let image: Rgba32FImage = Rgba32FImage::from_raw(3, 2, pixels.clone()).unwrap();
    let layer: PsdLayer =
        PsdLayer::new("rle".to_string(), true, 1.0, PsdBlend::Normal, image).unwrap();
    let bytes: Vec<u8> = Formats::encode_psd(&[layer]).unwrap();
    let channel: usize = first_channel_offset(&bytes);
    let length: usize = u32::from_be_bytes(bytes[64..68].try_into().unwrap()) as usize;
    let block: &[u8] = &bytes[channel..channel + length];
    assert_eq!(u16::from_be_bytes(block[..2].try_into().unwrap()), 1);
    let expected_plane: Vec<u8> = pixels
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|pixel: &[f32; 4]| pixel[0].to_be_bytes())
        .collect();
    let rows: [Vec<u8>; 2] = [
        packbits(&expected_plane[..12]),
        packbits(&expected_plane[12..]),
    ];
    assert_eq!(
        u16::from_be_bytes(block[2..4].try_into().unwrap()) as usize,
        rows[0].len()
    );
    assert_eq!(
        u16::from_be_bytes(block[4..6].try_into().unwrap()) as usize,
        rows[1].len()
    );
    assert_eq!(&block[6..6 + rows[0].len()], rows[0]);
    assert_eq!(
        &block[6 + rows[0].len()..6 + rows[0].len() + rows[1].len()],
        rows[1]
    );
    let decoded: Vec<u8> = decode_test_packbits(&block[6..6 + rows[0].len()], 12)
        .into_iter()
        .chain(decode_test_packbits(&block[6 + rows[0].len()..], 12))
        .collect();
    assert_eq!(decoded, expected_plane);
}

#[test]
fn psd_decodes_psd_tools_mask_metadata_with_zero_parameters() {
    let layers: Vec<PsdLayer> =
        Formats::decode_psd(include_bytes!("../fixtures/psd/zip32_masks.psd")).unwrap();
    assert_eq!(layers.len(), 5);
    assert!(layers[0].mask().is_some());
    assert!(layers[0].get_mask_enabled());
    assert!(layers[1].mask().is_some());
    assert!(!layers[1].get_mask_enabled());
    assert!(layers[2].get_clipped());
    assert!(layers[3].get_clipped());
    assert!(layers[4].mask().is_none());
}

#[test]
fn psd_composite_clips_against_the_immediate_masked_base_alpha() {
    let base: [f32; 4] = [0.2, 0.3, 0.4, 1.0];
    let middle: [f32; 4] = [0.8, 0.6, 0.4, 0.5];
    let top: [f32; 4] = [1.0, 0.5, 0.0, 1.0];
    let layers: Vec<PsdLayer> = vec![
        PsdLayer::new(
            "base".to_string(),
            true,
            0.5,
            PsdBlend::Normal,
            psd_image(&[base, base]),
        )
        .unwrap()
        .with_mask(vec![0.5, 0.5], true)
        .unwrap(),
        PsdLayer::new(
            "middle".to_string(),
            true,
            1.0,
            PsdBlend::Normal,
            psd_image(&[middle, middle]),
        )
        .unwrap()
        .with_clipped(true),
        PsdLayer::new(
            "top".to_string(),
            true,
            1.0,
            PsdBlend::Normal,
            psd_image(&[top, top]),
        )
        .unwrap()
        .with_clipped(true),
    ];
    let bytes: Vec<u8> = Formats::encode_psd(&layers).unwrap();
    let composite: Rgba32FImage = encoded_composite(&bytes, 2, 1);
    for pixel in composite.as_raw().as_chunks::<4>().0 {
        assert!((pixel[3] - 0.425_781_25).abs() < 1e-6);
    }
}
