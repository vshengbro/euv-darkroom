use super::*;

fn fits_card(bytes: &mut Vec<u8>, keyword: &str, value: &str) {
    let card: String = format!("{keyword:<8}= {value:<20}");
    bytes.extend_from_slice(card.as_bytes());
    bytes.resize(bytes.len() + 80 - card.len(), b' ');
}

fn minimal_fits(bitpix: i32, axes: &[u32], data: &[u8]) -> Vec<u8> {
    let mut bytes: Vec<u8> = Vec::new();
    bytes.extend_from_slice(b"SIMPLE  =                    T");
    bytes.resize(
        bytes.len() + 80 - b"SIMPLE  =                    T".len(),
        b' ',
    );
    fits_card(&mut bytes, "BITPIX", &bitpix.to_string());
    fits_card(&mut bytes, "NAXIS", &axes.len().to_string());
    for (index, axis) in axes.iter().enumerate() {
        fits_card(
            &mut bytes,
            &format!("NAXIS{}", index + 1),
            &axis.to_string(),
        );
    }
    fits_card(&mut bytes, "BSCALE", "1");
    fits_card(&mut bytes, "BZERO", "0");
    bytes.extend_from_slice(b"END");
    bytes.resize(bytes.len() + 80 - 3, b' ');
    bytes.resize(bytes.len().div_ceil(2880) * 2880, 0);
    bytes.extend_from_slice(data);
    bytes.resize(bytes.len().div_ceil(2880) * 2880, 0);
    bytes
}

#[test]
fn fits_float_mono_round_trip_preserves_hdr() {
    let image: Rgba32FImage = Rgba32FImage::from_fn(2, 1, |x: u32, _y: u32| {
        let value: f32 = if x == 0 { -2.5 } else { 8.0 };
        Rgba([value, value, value, 1.0])
    });
    let encoded: Vec<u8> = Formats::encode(&image, "fits").unwrap();
    assert_eq!(&encoded[..6], b"SIMPLE");
    let frames: Vec<Rgba32FImage> = Formats::decode(&encoded, "fits").unwrap();
    assert_eq!(frames.len(), 1);
    assert_eq!(frames[0].get_pixel(0, 0).0, [-2.5, -2.5, -2.5, 1.0]);
    assert_eq!(frames[0].get_pixel(1, 0).0, [8.0, 8.0, 8.0, 1.0]);
}

#[test]
fn fits_decodes_planar_rgb_without_transfer_normalization() {
    let data: [f32; 6] = [0.25, 1.0, 0.5, 2.0, 0.75, 3.0];
    let bytes: Vec<u8> = data
        .iter()
        .flat_map(|value: &f32| value.to_be_bytes())
        .collect();
    let encoded: Vec<u8> = minimal_fits(-32, &[2, 1, 3], &bytes);
    let frames: Vec<Rgba32FImage> = Formats::decode(&encoded, "fit").unwrap();
    assert_eq!(frames[0].get_pixel(0, 0).0, [0.25, 0.5, 0.75, 1.0]);
    assert_eq!(frames[0].get_pixel(1, 0).0, [1.0, 2.0, 3.0, 1.0]);
}

#[test]
fn fits_integer_without_bzero_does_not_add_one() {
    let data: [i16; 2] = [0, 1];
    let bytes: Vec<u8> = data
        .iter()
        .flat_map(|value: &i16| value.to_be_bytes())
        .collect();
    let mut encoded: Vec<u8> = minimal_fits(16, &[2, 1], &bytes);
    let position: usize = encoded
        .windows(8)
        .position(|window: &[u8]| window == b"BZERO   ")
        .unwrap();
    encoded[position..position + 8].copy_from_slice(b"COMMENT ");
    let frames: Vec<Rgba32FImage> = Formats::decode(&encoded, "fits").unwrap();
    assert_eq!(frames[0].get_pixel(0, 0).0[0], 0.0);
    assert_eq!(frames[0].get_pixel(1, 0).0[0], 1.0);
}

#[test]
fn fits_rejects_truncated_block_padding() {
    let image: Rgba32FImage = Rgba32FImage::from_raw(1, 1, vec![0.5; 4]).unwrap();
    let mut encoded: Vec<u8> = Formats::encode(&image, "fits").unwrap();
    encoded.pop();
    assert!(Formats::decode(&encoded, "fits").is_err());
}

#[test]
fn fits_rejects_truncated_payload() {
    let mut encoded: Vec<u8> = minimal_fits(-32, &[2, 2], &[0_u8; 12]);
    encoded.truncate(2880 + 12);
    assert!(Formats::decode(&encoded, "fits").is_err());
}

#[test]
fn table_extension_has_one_row_stride_not_one_per_axis() {
    let mut input: Vec<u8> = minimal_fits(8, &[2, 1], &[13, 37]);
    let mut table: Vec<u8> = Vec::new();
    for (key, value) in [
        ("XTENSION", "'TABLE   '"),
        ("BITPIX", "8"),
        ("NAXIS", "2"),
        ("NAXIS1", "80"),
        ("NAXIS2", "30"),
        ("PCOUNT", "0"),
        ("GCOUNT", "1"),
        ("TFIELDS", "1"),
        ("TBCOL1", "1"),
        ("TFORM1", "'A80'"),
    ] {
        fits_card(&mut table, key, value);
    }
    table.extend_from_slice(b"END");
    table.resize(5760, b' ');
    input.extend_from_slice(&table);
    let images: Vec<Rgba32FImage> =
        Formats::decode(&input, "fits").expect("primary image and catalog");
    assert_eq!(images.len(), 1);
    assert_eq!(images[0].dimensions(), (2, 1));
    assert!(Formats::decode(&input[..input.len() - 1], "fits").is_err());
}
#[test]
fn rgb_and_translucent_monochrome_are_lossless_across_planes() {
    for raw in [
        vec![0.1, 0.2, 0.3, 1.0, 0.4, 0.5, 0.6, 1.0],
        vec![1.5, 1.5, 1.5, 0.25, -2.0, -2.0, -2.0, 0.75],
    ] {
        let original: Rgba32FImage = Rgba32FImage::from_raw(2, 1, raw).unwrap();
        let data: Vec<u8> = Formats::encode(&original, "fits").unwrap();
        let frames: Vec<Rgba32FImage> = Formats::decode(&data, "fits").unwrap();
        assert_eq!(frames[0], original);
        assert!(data[..2880].iter().all(|b: &u8| (32..=126).contains(b)));
    }
}
#[test]
fn unknown_sample_width_returns_error_instead_of_panicking() {
    let input: Vec<u8> = minimal_fits(80, &[2, 1], &[0; 20]);
    assert!(Formats::decode(&input, "fits").is_err());
}
