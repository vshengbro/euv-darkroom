use super::*;

fn ser_header(
    width: u32,
    height: u32,
    depth: u32,
    frames: u32,
    color: u32,
    little: u32,
) -> Vec<u8> {
    let mut bytes: Vec<u8> = b"LUCAM-RECORDER".to_vec();
    for value in [0, color, little, width, height, depth, frames] {
        bytes.extend_from_slice(&value.to_le_bytes());
    }
    bytes.resize(178, 0);
    bytes
}

#[test]
fn ser_decodes_all_rgb_frames_with_declared_endianness() {
    let mut bytes: Vec<u8> = ser_header(1, 1, 16, 2, 100, 0);
    bytes.extend_from_slice(
        &[
            0_u16.to_be_bytes(),
            32_768_u16.to_be_bytes(),
            65_535_u16.to_be_bytes(),
        ]
        .concat(),
    );
    bytes.extend_from_slice(
        &[
            65_535_u16.to_be_bytes(),
            1_u16.to_be_bytes(),
            0_u16.to_be_bytes(),
        ]
        .concat(),
    );
    let frames: Vec<Rgba32FImage> = Formats::decode(&bytes, "ser").unwrap();
    assert_eq!(frames.len(), 2);
    assert!((frames[0].get_pixel(0, 0).0[1] - 0.5).abs() < 1.0 / 65_535.0);
    assert_eq!(frames[0].get_pixel(0, 0).0[0], 0.0);
    assert_eq!(frames[0].get_pixel(0, 0).0[2], 1.0);
    assert_eq!(frames[0].get_pixel(0, 0).0[3], 1.0);
    assert_eq!(frames[1].get_pixel(0, 0).0, [1.0, 1.0 / 65_535.0, 0.0, 1.0]);
}

#[test]
fn ser_decodes_msb_aligned_mono_and_trailer() {
    let mut bytes: Vec<u8> = ser_header(2, 1, 2, 1, 0, 1);
    bytes.extend_from_slice(&[0b1010_0000, 0b0100_0000, 1, 2, 3, 4, 5, 6, 7, 8]);
    let frames: Vec<Rgba32FImage> = Formats::decode(&bytes, "ser").unwrap();
    assert_eq!(frames.len(), 1);
    assert_eq!(
        frames[0].get_pixel(0, 0).0,
        [2.0 / 3.0, 2.0 / 3.0, 2.0 / 3.0, 1.0]
    );
    assert_eq!(
        frames[0].get_pixel(1, 0).0,
        [1.0 / 3.0, 1.0 / 3.0, 1.0 / 3.0, 1.0]
    );
}

#[test]
fn ser_rejects_huge_declared_dimensions_before_allocation() {
    let bytes: Vec<u8> = ser_header(u32::MAX, u32::MAX, 16, 1, 0, 1);
    assert!(Formats::decode(&bytes, "ser").is_err());
}

#[test]
fn ser_rejects_truncated_frames_and_invalid_endianness() {
    let mut bytes: Vec<u8> = ser_header(1, 1, 16, 2, 100, 1);
    bytes.extend_from_slice(&[0_u8; 6]);
    assert!(Formats::decode(&bytes, "ser").is_err());
    let mut bytes: Vec<u8> = ser_header(1, 1, 16, 1, 100, 2);
    bytes.extend_from_slice(&[0_u8; 6]);
    assert!(Formats::decode(&bytes, "ser").is_err());
}
#[test]
fn bayer_capture_patterns_recover_known_channels_on_every_border() {
    for (id, tile) in [
        (8, [255, 128, 128, 32]),
        (9, [128, 255, 32, 128]),
        (10, [128, 32, 255, 128]),
        (11, [32, 128, 128, 255]),
    ] {
        let mut bytes: Vec<u8> = ser_header(5, 5, 8, 1, id, 1);
        for i in 0..25 {
            bytes.push(tile[(i % 5) % 2 + 2 * ((i / 5) % 2)]);
        }
        let frames: Vec<Rgba32FImage> = Formats::decode(&bytes, "ser").expect("Bayer sequence");
        for pixel in frames[0].pixels() {
            assert!((pixel[0] - 1.0).abs() < 0.0001);
            assert!((pixel[1] - 128.0 / 255.0).abs() < 0.0001);
            assert!((pixel[2] - 32.0 / 255.0).abs() < 0.0001);
            assert_eq!(pixel[3], 1.0);
        }
    }
}
#[test]
fn twelve_bit_camera_uses_its_declared_white_point() {
    let mut data: Vec<u8> = ser_header(2, 1, 12, 1, 0, 1);
    data.extend_from_slice(&[0, 8, 255, 15]);
    let frames: Vec<Rgba32FImage> = Formats::decode(&data, "ser").unwrap();
    assert!((frames[0].get_pixel(0, 0)[0] - 2048.0 / 4095.0).abs() < 0.00001);
    assert_eq!(frames[0].get_pixel(1, 0)[0], 1.0);
}

#[test]
fn ser_window_decodes_one_based_inclusive_selection() {
    let mut bytes: Vec<u8> = ser_header(2, 1, 8, 4, 100, 1);
    bytes.extend_from_slice(&[
        10, 10, 10, 20, 20, 20, 30, 30, 30, 40, 40, 40, 50, 50, 50, 60, 60, 60, 70, 70, 70, 80, 80,
        80,
    ]);
    let window: SerWindow = SerWindow::parse(&bytes, bytes.len() as u64, 2, 3, false).unwrap();
    assert_eq!(SerWindow::HEADER_SIZE, 178);
    assert_eq!(window.get_offset(), 184);
    assert_eq!(window.get_length(), 12);
    let frames: Vec<Rgba32FImage> = window.decode(&bytes[184..196]).unwrap();
    assert_eq!(frames.len(), 2);
    assert_eq!(
        frames[0].get_pixel(0, 0).0,
        [30.0 / 255.0, 30.0 / 255.0, 30.0 / 255.0, 1.0]
    );
    assert_eq!(
        frames[1].get_pixel(1, 0).0,
        [60.0 / 255.0, 60.0 / 255.0, 60.0 / 255.0, 1.0]
    );
}

#[test]
fn ser_window_uses_siril_byte_convention_without_guessing() {
    let mut little: Vec<u8> = ser_header(1, 1, 16, 1, 0, 1);
    little.extend_from_slice(&[0x34, 0x12]);
    let window: SerWindow = SerWindow::parse(&little, little.len() as u64, 1, 1, true).unwrap();
    assert_eq!(
        window.decode(&little[178..]).unwrap()[0].get_pixel(0, 0).0[0],
        0x3412 as f32 / 65_535.0
    );
    let window: SerWindow = SerWindow::parse(&little, little.len() as u64, 1, 1, false).unwrap();
    assert_eq!(
        window.decode(&little[178..]).unwrap()[0].get_pixel(0, 0).0[0],
        0x1234 as f32 / 65_535.0
    );
    let mut big: Vec<u8> = ser_header(1, 1, 16, 1, 0, 0);
    big.extend_from_slice(&[0x12, 0x34]);
    let window: SerWindow = SerWindow::parse(&big, big.len() as u64, 1, 1, true).unwrap();
    assert_eq!(
        window.decode(&big[178..]).unwrap()[0].get_pixel(0, 0).0[0],
        0x3412 as f32 / 65_535.0
    );
}

#[test]
fn ser_window_rejects_invalid_ranges_headers_and_payload_lengths() {
    let bytes: Vec<u8> = ser_header(1, 1, 8, 2, 0, 1);
    for (first, last) in [(0, 1), (2, 1), (1, 3), (3, 3)] {
        assert!(SerWindow::parse(&bytes, bytes.len() as u64, first, last, false).is_err());
    }
    assert!(SerWindow::parse(&bytes[..177], 177, 1, 1, false).is_err());
    assert!(SerWindow::parse(&bytes, 179_u64, 1, 1, false).is_err());
    assert!(SerWindow::parse(&bytes, 195_u64, 1, 1, false).is_err());
    assert!(SerWindow::parse(&bytes, 196_u64, 1, 1, false).is_ok());
    assert!(SerWindow::parse(&bytes, 197_u64, 1, 1, false).is_err());
    let mut malformed: Vec<u8> = bytes.clone();
    malformed[0] = b'X';
    assert!(SerWindow::parse(&malformed, malformed.len() as u64, 1, 1, false).is_err());
    for (offset, value) in [(18, 1_u32), (22, 2), (26, 0), (34, 0), (34, 17), (38, 0)] {
        malformed = bytes.clone();
        malformed[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
        assert!(SerWindow::parse(&malformed, malformed.len() as u64, 1, 1, false).is_err());
    }
    let window: SerWindow = SerWindow::parse(&bytes, 180_u64, 1, 1, false).unwrap();
    assert!(window.decode(&[0, 1]).is_err());
    assert!(window.decode(&[]).is_err());
}

#[test]
fn ser_window_allows_recording_wide_offsets_and_selected_frame_caps() {
    let header: Vec<u8> = ser_header(1, 1, 8, 5000, 0, 1);
    let mut bytes: Vec<u8> = header.clone();
    bytes.extend_from_slice(&[7_u8; 5000]);
    let window: SerWindow =
        SerWindow::parse(&bytes, bytes.len() as u64, 4999, 5000, false).unwrap();
    assert_eq!(window.get_offset(), 5176);
    assert_eq!(window.get_length(), 2);
    assert_eq!(window.decode(&bytes[5176..]).unwrap().len(), 2);
    assert!(SerWindow::parse(&bytes, bytes.len() as u64, 1, 5000, false).is_err());
    assert!(SerWindow::parse(&bytes, bytes.len() as u64, 1, 4097, false).is_err());
    let first: u32 = 2_147_483_648;
    let header: Vec<u8> = ser_header(1, 1, 16, first + 1, 0, 1);
    let file_len: u64 = 178 + u64::from(first + 1) * 2;
    let window: SerWindow = SerWindow::parse(&header, file_len, first, first, false).unwrap();
    assert_eq!(window.get_offset(), 4_294_967_472);
    assert_eq!(window.get_length(), 2);
    assert_eq!(
        window.decode(&[0, 9]).unwrap()[0].get_pixel(0, 0).0[0],
        2304.0 / 65_535.0
    );
    assert!(SerWindow::parse(&header, u64::MAX, first, first + 1, false).is_err());
    assert!(
        SerWindow::parse(&ser_header(1, 1, 16, u32::MAX, 0, 1), u64::MAX, 1, 1, false).is_err()
    );
}

#[test]
fn ser_window_preserves_bayer_borders_and_color_order() {
    let header: Vec<u8> = ser_header(5, 5, 8, 2, 8, 1);
    let mut payload: Vec<u8> = vec![
        0, 64, 64, 128, 64, 64, 128, 64, 64, 64, 128, 64, 64, 64, 64, 64, 64, 64, 64, 64, 64, 64,
        64, 64, 64,
    ];
    payload.extend_from_slice(&[64; 25]);
    let window: SerWindow = SerWindow::parse(&header, 178_u64 + 50, 2, 2, false).unwrap();
    let frame: Rgba32FImage = window.decode(&payload[25..]).unwrap().remove(0);
    assert_eq!(
        frame.get_pixel(0, 0).0,
        [64.0 / 255.0, 64.0 / 255.0, 64.0 / 255.0, 1.0]
    );
    assert_eq!(
        frame.get_pixel(4, 4).0,
        [64.0 / 255.0, 64.0 / 255.0, 64.0 / 255.0, 1.0]
    );
    let mut rgb: Vec<u8> = ser_header(1, 1, 8, 2, 100, 1);
    rgb.extend_from_slice(&[10, 20, 30, 40, 50, 60]);
    let window: SerWindow = SerWindow::parse(&rgb, rgb.len() as u64, 2, 2, false).unwrap();
    assert_eq!(
        window.decode(&rgb[181..]).unwrap()[0].get_pixel(0, 0).0,
        [40.0 / 255.0, 50.0 / 255.0, 60.0 / 255.0, 1.0]
    );
    rgb[18..22].copy_from_slice(&101_u32.to_le_bytes());
    let window: SerWindow = SerWindow::parse(&rgb, rgb.len() as u64, 2, 2, false).unwrap();
    assert_eq!(
        window.decode(&rgb[181..]).unwrap()[0].get_pixel(0, 0).0,
        [60.0 / 255.0, 50.0 / 255.0, 40.0 / 255.0, 1.0]
    );
}
