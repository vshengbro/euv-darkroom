use super::*;

fn tiff(entries: &[(u16, u16, u32, Vec<u8>)]) -> Vec<u8> {
    tiff_endian(entries, false)
}

fn tiff_endian(entries: &[(u16, u16, u32, Vec<u8>)], little: bool) -> Vec<u8> {
    let mut data: Vec<u8> = if little {
        b"II*\0".to_vec()
    } else {
        b"MM\0*".to_vec()
    };
    data.extend_from_slice(&if little {
        8_u32.to_le_bytes()
    } else {
        8_u32.to_be_bytes()
    });
    data.extend_from_slice(&if little {
        (entries.len() as u16).to_le_bytes()
    } else {
        (entries.len() as u16).to_be_bytes()
    });
    let mut payload: Vec<u8> = Vec::new();
    for &(tag, field_type, count, ref value) in entries {
        data.extend_from_slice(&if little {
            tag.to_le_bytes()
        } else {
            tag.to_be_bytes()
        });
        data.extend_from_slice(&if little {
            field_type.to_le_bytes()
        } else {
            field_type.to_be_bytes()
        });
        data.extend_from_slice(&if little {
            count.to_le_bytes()
        } else {
            count.to_be_bytes()
        });
        if value.len() <= 4 {
            let mut inline: [u8; 4] = [0; 4];
            inline[..value.len()].copy_from_slice(value);
            data.extend_from_slice(&inline);
        } else {
            let offset: u32 = 8 + 2 + entries.len() as u32 * 12 + 4 + payload.len() as u32;
            data.extend_from_slice(&if little {
                offset.to_le_bytes()
            } else {
                offset.to_be_bytes()
            });
            payload.extend_from_slice(value);
        }
    }
    data.extend_from_slice(&if little {
        0_u32.to_le_bytes()
    } else {
        0_u32.to_be_bytes()
    });
    data.extend_from_slice(&payload);
    data
}

fn with_exif(root: &[(u16, u16, u32, Vec<u8>)], exif: &[(u16, u16, u32, Vec<u8>)]) -> Vec<u8> {
    with_exif_pointer(root, exif, false)
}

fn with_exif_pointer(
    root: &[(u16, u16, u32, Vec<u8>)],
    exif: &[(u16, u16, u32, Vec<u8>)],
    pointer_first: bool,
) -> Vec<u8> {
    let pointer_entry: (u16, u16, u32, Vec<u8>) = (0x8769, 4, 1, 0_u32.to_be_bytes().to_vec());
    let mut root_entries: Vec<(u16, u16, u32, Vec<u8>)> = root.to_vec();
    if pointer_first {
        root_entries.insert(0, pointer_entry);
    } else {
        root_entries.push(pointer_entry);
    }
    let mut data: Vec<u8> = tiff(&root_entries);
    let offset: u32 = data.len() as u32 + 8;
    let pointer_index: usize = if pointer_first { 0 } else { root.len() };
    let pointer: usize = 8 + 2 + pointer_index * 12 + 8;
    data[pointer..pointer + 4].copy_from_slice(&offset.to_be_bytes());
    data.extend_from_slice(&tiff(exif));
    let exif_offset: usize = data.len() - tiff(exif).len() + 8;
    let delta: u32 = (exif_offset - 8) as u32;
    let count: u16 = u16::from_be_bytes([data[exif_offset], data[exif_offset + 1]]);
    for index in 0..count as usize {
        let entry: usize = exif_offset + 2 + index * 12;
        let field_type: u16 = u16::from_be_bytes([data[entry + 2], data[entry + 3]]);
        let items: u32 = u32::from_be_bytes(data[entry + 4..entry + 8].try_into().unwrap());
        let size: u32 = match field_type {
            2 => 1,
            3 => 2,
            4 => 4,
            5 | 10 => 8,
            _ => continue,
        };
        if items * size > 4 {
            let pointer: usize = entry + 8;
            let original: u32 = u32::from_be_bytes(data[pointer..pointer + 4].try_into().unwrap());
            data[pointer..pointer + 4].copy_from_slice(&(original + delta).to_be_bytes());
        }
    }
    data
}

fn rational(numerator: u32, denominator: u32) -> Vec<u8> {
    [numerator, denominator]
        .iter()
        .flat_map(|value: &u32| value.to_be_bytes())
        .collect()
}

fn jpeg(tiff: &[u8]) -> Vec<u8> {
    let mut data: Vec<u8> = b"\xff\xd8".to_vec();
    let mut payload: Vec<u8> = b"Exif\0\0".to_vec();
    payload.extend_from_slice(tiff);
    data.push(0xff);
    data.push(0xe1);
    data.extend_from_slice(&((payload.len() + 2) as u16).to_be_bytes());
    data.extend_from_slice(&payload);
    data.extend_from_slice(b"\xff\xd9");
    data
}

fn jpeg_with_exif(tiff: &[u8]) -> Vec<u8> {
    let base: Vec<u8> = Formats::encode(
        &Rgba32FImage::from_pixel(1, 1, Rgba([0.0, 0.0, 0.0, 1.0])),
        "jpg",
    )
    .unwrap();
    let segment: Vec<u8> = jpeg(tiff);
    let mut data: Vec<u8> = base[..2].to_vec();
    data.extend_from_slice(&segment[2..segment.len() - 2]);
    data.extend_from_slice(&base[2..]);
    data
}

fn value<'a>(info: &'a [(String, String)], key: &str) -> Option<&'a str> {
    info.iter()
        .find(|(name, _)| name == key)
        .map(|(_, value)| value.as_str())
}

#[test]
fn camera_info_reads_jpeg_exif_camera_and_exposure() {
    let raw: Vec<u8> = with_exif(
        &[
            (0x010f, 2, 5, b"Acme\0".to_vec()),
            (0x0110, 2, 5, b"X1\0\0\0".to_vec()),
        ],
        &[
            (0x829a, 5, 1, rational(1, 3)),
            (0x829d, 5, 1, rational(28, 10)),
            (0x8827, 3, 1, 100_u16.to_be_bytes().to_vec()),
            (0x920a, 5, 1, rational(50, 1)),
            (0xa434, 2, 8, b"Prime\0\0\0".to_vec()),
            (0x9003, 2, 20, b"2026:12:29 20:01:02\0".to_vec()),
        ],
    );
    let bytes: Vec<u8> = jpeg_with_exif(&raw);
    let info: Vec<(String, String)> = Formats::camera_info(&bytes);
    assert_eq!(value(&info, "相机"), Some("Acme X1"));
    assert_eq!(value(&info, "ISO"), Some("100"));
    assert_eq!(value(&info, "曝光时间"), Some("1/3 s"));
    assert_eq!(value(&info, "光圈"), Some("f/2.8"));
    assert_eq!(value(&info, "焦距"), Some("50 mm"));
    assert!(Formats::decode(&bytes, "jpg").is_ok());
}

#[test]
fn camera_info_prefers_root_fields_over_exif_regardless_of_entry_order() {
    for pointer_first in [false, true] {
        let raw: Vec<u8> = with_exif_pointer(
            &[(0x0110, 2, 6, b"Root\0\0".to_vec())],
            &[
                (0x0110, 2, 8, b"Child\0\0\0".to_vec()),
                (0x8827, 3, 1, 400_u16.to_be_bytes().to_vec()),
            ],
            pointer_first,
        );
        let info: Vec<(String, String)> = Formats::camera_info(&raw);
        assert_eq!(
            value(&info, "相机"),
            Some("Root"),
            "pointer_first={pointer_first}"
        );
        assert_eq!(
            value(&info, "ISO"),
            Some("400"),
            "pointer_first={pointer_first}"
        );
    }
}

#[test]
fn camera_info_prefers_exif_over_subifd_and_falls_back_to_missing_fields() {
    for exif_first in [false, true] {
        let exif_pointer: (u16, u16, u32, Vec<u8>) = (0x8769, 4, 1, 0_u32.to_be_bytes().to_vec());
        let subifd_pointer: (u16, u16, u32, Vec<u8>) = (0x014a, 4, 1, 0_u32.to_be_bytes().to_vec());
        let mut root_entries: Vec<(u16, u16, u32, Vec<u8>)> =
            vec![(0x0110, 2, 6, b"Root\0\0".to_vec())];
        if exif_first {
            root_entries.push(exif_pointer);
            root_entries.push(subifd_pointer);
        } else {
            root_entries.push(subifd_pointer);
            root_entries.push(exif_pointer);
        }
        let mut data: Vec<u8> = tiff(&root_entries);
        let exif: Vec<u8> = tiff(&[
            (0x0110, 2, 6, b"Exif\0\0".to_vec()),
            (0x8827, 3, 1, 400_u16.to_be_bytes().to_vec()),
        ]);
        let subifd: Vec<u8> = tiff(&[
            (0x0110, 2, 4, b"Sub\0".to_vec()),
            (0x8827, 3, 1, 800_u16.to_be_bytes().to_vec()),
            (0xa434, 2, 4, b"Lens".to_vec()),
        ]);
        let exif_offset: u32 = data.len() as u32 + 8;
        let subifd_offset: u32 = exif_offset + exif.len() as u32;
        let exif_index: usize = if exif_first { 1 } else { 2 };
        let subifd_index: usize = if exif_first { 2 } else { 1 };
        let exif_slot: usize = 8 + 2 + exif_index * 12 + 8;
        let subifd_slot: usize = 8 + 2 + subifd_index * 12 + 8;
        data[exif_slot..exif_slot + 4].copy_from_slice(&exif_offset.to_be_bytes());
        data[subifd_slot..subifd_slot + 4].copy_from_slice(&subifd_offset.to_be_bytes());
        data.extend_from_slice(&exif);
        data.extend_from_slice(&subifd);
        let info: Vec<(String, String)> = Formats::camera_info(&data);
        assert_eq!(
            value(&info, "相机"),
            Some("Root"),
            "exif_first={exif_first}"
        );
        assert_eq!(value(&info, "ISO"), Some("400"), "exif_first={exif_first}");
        assert_eq!(
            value(&info, "镜头"),
            Some("Lens"),
            "exif_first={exif_first}"
        );
    }
}

#[test]
fn camera_info_reads_little_endian_tiff_raw_metadata() {
    let mut exposure: Vec<u8> = 1_u32.to_le_bytes().to_vec();
    exposure.extend_from_slice(&3_u32.to_le_bytes());
    let mut aperture: Vec<u8> = 28_u32.to_le_bytes().to_vec();
    aperture.extend_from_slice(&10_u32.to_le_bytes());
    let bytes: Vec<u8> = tiff_endian(
        &[
            (0x010f, 2, 5, b"Acme\0".to_vec()),
            (0x0110, 2, 3, b"D5\0".to_vec()),
            (0x829a, 5, 1, exposure),
            (0x829d, 5, 1, aperture),
            (0x8827, 3, 1, 200_u16.to_le_bytes().to_vec()),
            (0xa434, 2, 8, b"Prime\0\0\0".to_vec()),
        ],
        true,
    );
    let info: Vec<(String, String)> = Formats::camera_info(&bytes);
    assert_eq!(value(&info, "相机"), Some("Acme D5"));
    assert_eq!(value(&info, "ISO"), Some("200"));
    assert_eq!(value(&info, "曝光时间"), Some("1/3 s"));
    assert_eq!(value(&info, "光圈"), Some("f/2.8"));
    assert_eq!(value(&info, "镜头"), Some("Prime"));
}

#[test]
fn camera_info_ignores_gps_and_serial_tags() {
    let bytes: Vec<u8> = tiff(&[
        (0x0110, 2, 5, b"Body\0".to_vec()),
        (0x8825, 4, 1, 0_u32.to_be_bytes().to_vec()),
        (0xa420, 2, 10, b"SECRET123\0".to_vec()),
        (0xa431, 2, 10, b"SERIAL123\0".to_vec()),
        (0xc62a, 2, 10, b"LENSERIAL\0".to_vec()),
    ]);
    let info: Vec<(String, String)> = Formats::camera_info(&bytes);
    assert_eq!(info, vec![("相机".to_string(), "Body".to_string())]);
}

#[test]
fn camera_info_survives_ifd_cycles_and_bad_pointers() {
    let cyclic: Vec<u8> = tiff(&[
        (0x0110, 2, 5, b"Body\0".to_vec()),
        (0x8769, 4, 1, 8_u32.to_be_bytes().to_vec()),
        (0x014a, 4, 1, u32::MAX.to_be_bytes().to_vec()),
    ]);
    assert_eq!(value(&Formats::camera_info(&cyclic), "相机"), Some("Body"));
    let mut bad_offset: Vec<u8> = tiff(&[(0x829a, 5, 1, rational(1, 3))]);
    let pointer: usize = 8 + 2 + 8;
    bad_offset[pointer..pointer + 4].copy_from_slice(&u32::MAX.to_be_bytes());
    assert!(Formats::camera_info(&bad_offset).is_empty());
}

#[test]
fn camera_info_truncation_and_random_inputs_never_panic() {
    let valid: Vec<u8> = jpeg(&with_exif(
        &[(0x0110, 2, 5, b"Body\0".to_vec())],
        &[
            (0x829a, 5, 1, rational(1, 3)),
            (0x9003, 2, 20, b"2026:12:29 20:01:02\0".to_vec()),
        ],
    ));
    for length in 0..valid.len() {
        let info: Vec<(String, String)> = Formats::camera_info(&valid[..length]);
        assert!(info.len() <= 7);
    }
    let mut state: u32 = 0x1234_5678;
    for length in 0..512 {
        let mut bytes: Vec<u8> = Vec::new();
        for _ in 0..length {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            bytes.push((state >> 24) as u8);
        }
        assert!(Formats::camera_info(&bytes).len() <= 7);
    }
}

#[test]
fn camera_info_sanitizes_and_bounds_text_and_omits_empty_values() {
    let mut text: Vec<u8> = vec![b'A'; 600];
    text[10] = 0;
    text[11] = 1;
    text.extend_from_slice(b"\0");
    let info: Vec<(String, String)> =
        Formats::camera_info(&tiff(&[(0xa434, 2, text.len() as u32, text)]));
    let lens: &str = value(&info, "镜头").unwrap();
    assert_eq!(lens.len(), 256);
    assert!(lens.chars().all(|ch: char| !ch.is_control()));
    assert!(Formats::camera_info(b"").is_empty());
    assert!(Formats::camera_info(b"not an image").is_empty());
    let empty: Vec<u8> = tiff(&[
        (0x010f, 2, 1, b"\0".to_vec()),
        (0x829a, 5, 1, rational(0, 0)),
    ]);
    assert!(Formats::camera_info(&empty).is_empty());
}

#[test]
fn camera_follows_nonstandard_root_and_preserves_fractional_shutter_time() {
    let mut shifted: Vec<u8> = tiff(&[(0x0110, 2, 3, b"M3\0".to_vec())]);
    shifted[4..8].copy_from_slice(&24_u32.to_be_bytes());
    shifted.splice(8..8, [0; 16]);
    assert_eq!(value(&Formats::camera_info(&shifted), "相机"), Some("M3"));
    let bytes: Vec<u8> = tiff(&[
        (0x829a, 5, 1, rational(4, 5)),
        (0x9003, 2, 20, b"2026:11:08 08:09:10\0".to_vec()),
    ]);
    let info: Vec<(String, String)> = Formats::camera_info(&bytes);
    assert_eq!(value(&info, "曝光时间"), Some("0.8 s"));
    assert_eq!(value(&info, "拍摄时间"), Some("2026-11-08 08:09:10"));
}

#[test]
fn camera_ignores_invalid_utf8_in_date_instead_of_slicing_inside_a_scalar() {
    let bytes: Vec<u8> = tiff(&[(0x9003, 2, 12, b"123456789\xff0\0".to_vec())]);
    assert_eq!(value(&Formats::camera_info(&bytes), "拍摄时间"), None);
}

#[test]
fn inspect_metadata_reads_multi_subifd_raw_dimensions_and_bit_depth() {
    let sub0: Vec<u8> = tiff(&[
        (0x0100, 4, 1, 1620_u32.to_be_bytes().to_vec()),
        (0x0101, 4, 1, 1080_u32.to_be_bytes().to_vec()),
        (0x0102, 3, 1, 8_u16.to_be_bytes().to_vec()),
    ]);
    let sub1: Vec<u8> = tiff(&[
        (0x0100, 4, 1, 8256_u32.to_be_bytes().to_vec()),
        (0x0101, 4, 1, 5504_u32.to_be_bytes().to_vec()),
        (0x0102, 3, 1, 14_u16.to_be_bytes().to_vec()),
        (0xa434, 2, 4, b"Lens".to_vec()),
    ]);
    let mut data: Vec<u8> = tiff(&[
        (0x0100, 3, 1, 160_u16.to_be_bytes().to_vec()),
        (0x0101, 3, 1, 120_u16.to_be_bytes().to_vec()),
        (0x0102, 3, 1, 8_u16.to_be_bytes().to_vec()),
        (0x010f, 2, 6, b"Nikon\0".to_vec()),
        (0x0110, 2, 6, b"Z 7_2\0".to_vec()),
        (0x014a, 4, 2, vec![0; 8]),
    ]);
    let sub0_offset: u32 = data.len() as u32 + 8;
    let sub1_offset: u32 = sub0_offset + sub0.len() as u32;
    let arr_slot: usize = 8 + 2 + 5 * 12 + 8;
    let arr_offset: usize =
        u32::from_be_bytes(data[arr_slot..arr_slot + 4].try_into().unwrap()) as usize;
    data[arr_offset..arr_offset + 4].copy_from_slice(&sub0_offset.to_be_bytes());
    data[arr_offset + 4..arr_offset + 8].copy_from_slice(&sub1_offset.to_be_bytes());
    data.extend_from_slice(&sub0);
    data.extend_from_slice(&sub1);
    let meta: MediaMetadata = Formats::inspect_metadata(&data, "nef");
    assert_eq!(meta.get_format().as_str(), "NEF");
    assert_eq!(meta.get_width(), 8256);
    assert_eq!(meta.get_height(), 5504);
    assert_eq!(meta.get_bit_depth(), 14);
    assert_eq!(meta.get_frame_count(), 1);
    assert_eq!(meta.get_camera().as_str(), "Nikon Z 7_2");
    assert_eq!(meta.get_lens().as_str(), "Lens");
}
