use super::*;

fn linear_sample() -> Rgba32FImage {
    Rgba32FImage::from_fn(2, 1, |x: u32, _y: u32| {
        let value: f32 = if x == 0 { 0.5 } else { 2.0 };
        Rgba([value, value, value, 1.0])
    })
}

#[test]
fn png_round_trip_normalizes_srgb() {
    let image: Rgba32FImage = linear_sample();
    let encoded: Vec<u8> = Formats::encode(&image, "png").unwrap();
    let frames: Vec<Rgba32FImage> = Formats::decode(&encoded, "png").unwrap();
    assert_eq!(frames.len(), 1);
    assert_eq!(frames[0].dimensions(), (2, 1));
    let decoded: f32 = frames[0].get_pixel(0, 0).0[0];
    assert!((decoded - 0.5).abs() < 1.0 / 255.0);
    let highlight: f32 = frames[0].get_pixel(1, 0).0[0];
    assert!((highlight - 1.0).abs() < 1.0 / 255.0);
}

#[test]
fn exr_round_trip_preserves_hdr_and_alpha() {
    let image: Rgba32FImage = linear_sample();
    let encoded: Vec<u8> = Formats::encode(&image, "exr").unwrap();
    let frames: Vec<Rgba32FImage> = Formats::decode(&encoded, "exr").unwrap();
    assert_eq!(frames.len(), 1);
    assert_eq!(frames[0].get_pixel(1, 0).0, [2.0, 2.0, 2.0, 1.0]);
}

#[test]
fn preview_is_srgb_unassociated_and_never_upscales() {
    let image: Rgba32FImage =
        Rgba32FImage::from_fn(4, 2, |_x: u32, _y: u32| Rgba([0.5, 0.5, 0.5, 0.5]));
    let preview: RgbaImage = Formats::preview(&image, 8);
    assert_eq!(preview.dimensions(), (4, 2));
    assert_eq!(preview.get_pixel(0, 0).0, [188, 188, 188, 128]);
}

#[test]
fn tiff_and_png_default_to_16_bit_rgba() {
    let image: Rgba32FImage = linear_sample();
    for extension in ["png", "tif", "tiff"] {
        let encoded: Vec<u8> = Formats::encode(&image, extension).unwrap();
        let format: ImageFormat = ImageFormat::from_extension(extension).unwrap();
        let decoded: DynamicImage = image::load_from_memory_with_format(&encoded, format).unwrap();
        assert!(
            matches!(decoded, DynamicImage::ImageRgba16(_)),
            "{extension}"
        );
    }
}

#[test]
fn quantize_srgb_only_after_the_full_transfer() {
    let pixels: [[u32; 4]; 3] = [
        [0x3c8f_cf17, 0x3da9_f376, 0x3cd6_addb, 0x3f80_0000],
        [0x3d78_d8e4, 0x3f0d_3fbc, 0x3d6a_aff3, 0x3f80_0000],
        [0x3ef5_4766, 0x3f09_9edc, 0x3b4d_2e1c, 0x3f80_0000],
    ];
    let image: Rgba32FImage = Rgba32FImage::from_fn(3, 1, |x: u32, _: u32| {
        Rgba(pixels[x as usize].map(f32::from_bits))
    });
    for extension in ["png", "tiff"] {
        let encoded: Vec<u8> = Formats::encode(&image, extension).unwrap();
        let decoded: DynamicImage = image::load_from_memory(&encoded).unwrap();
        assert_eq!(
            decoded.as_rgba16().unwrap().as_raw().as_slice(),
            &[
                9225, 20903, 11557, 65535, 17918, 50362, 17399, 65535, 47277, 49779, 2651, 65535
            ],
            "{extension}"
        );
    }
}

#[test]
fn quantize_linear_alpha_without_double_rounding() {
    let image: Rgba32FImage =
        Rgba32FImage::from_pixel(1, 1, Rgba([-0.1, 0.5, 1.1, f32::from_bits(0x3e8d_018d)]));
    for extension in ["png", "tif"] {
        let encoded: Vec<u8> = Formats::encode(&image, extension).unwrap();
        let decoded: DynamicImage = image::load_from_memory(&encoded).unwrap();
        assert_eq!(
            decoded.as_rgba16().unwrap().get_pixel(0, 0).0,
            [0, 48192, 65535, 18048],
            "{extension}"
        );
    }
}

#[test]
fn quantize_partial_rows_without_changing_channel_order() {
    let image: Rgba32FImage = Rgba32FImage::from_fn(257, 129, |x: u32, y: u32| {
        Rgba([
            f32::from_bits(0x3da9_f376),
            (x % 2) as f32,
            (y % 2) as f32,
            f32::from_bits(0x3e8d_018d),
        ])
    });
    for extension in ["png", "tiff"] {
        let encoded: Vec<u8> = Formats::encode(&image, extension).unwrap();
        let decoded: DynamicImage = image::load_from_memory(&encoded).unwrap();
        let pixels = decoded.as_rgba16().unwrap();
        assert_eq!(pixels.dimensions(), (257, 129));
        for (x, y, pixel) in pixels.enumerate_pixels() {
            let green: u16 = if x.is_multiple_of(2) { 0 } else { u16::MAX };
            let blue: u16 = if y.is_multiple_of(2) { 0 } else { u16::MAX };
            assert_eq!(pixel.0, [20903, green, blue, 18048], "{extension} {x} {y}");
        }
    }
}

#[test]
fn quantize_both_sides_of_every_srgb_word_boundary() {
    let image: Rgba32FImage = Rgba32FImage::from_fn(512, 256, |x: u32, y: u32| {
        let code: u32 = y * 256 + x / 2;
        let midpoint: f64 = (f64::from(code) + 0.5) / 65_535.0;
        let linear: f32 = if midpoint <= 0.04045 {
            (midpoint / 12.92) as f32
        } else {
            ((midpoint + 0.055) / 1.055).powf(2.4) as f32
        };
        let sample: f32 = if x.is_multiple_of(2) {
            linear.next_down()
        } else {
            linear.next_up()
        };
        Rgba([sample, sample, sample, 1.0])
    });
    let encoded: Vec<u8> = Formats::encode(&image, "png").unwrap();
    let decoded: DynamicImage = image::load_from_memory(&encoded).unwrap();
    let pixels = decoded.as_rgba16().unwrap();
    assert_eq!(pixels.dimensions(), image.dimensions());
    for (x, y, pixel) in pixels.enumerate_pixels() {
        let code: u16 = (y * 256 + x.div_ceil(2)).min(65_535) as u16;
        assert_eq!(pixel.0, [code, code, code, u16::MAX], "{x} {y}");
    }
}

#[test]
fn jpeg_and_webp_encode_srgb_and_decode() {
    let image: Rgba32FImage = linear_sample();
    for extension in ["jpg", "jpeg", "webp"] {
        let encoded: Vec<u8> = Formats::encode(&image, extension).unwrap();
        let frames: Vec<Rgba32FImage> = Formats::decode(&encoded, extension).unwrap();
        assert_eq!(frames.len(), 1);
        assert!(frames[0].get_pixel(0, 0).0[0] > 0.45);
        assert!(frames[0].get_pixel(0, 0).0[0] < 0.55);
    }
}

#[test]
fn jpeg_orientation_is_applied_during_decode() {
    let image: Rgba32FImage =
        Rgba32FImage::from_raw(2, 1, vec![1.0, 0.0, 0.0, 1.0, 0.0, 1.0, 0.0, 1.0]).unwrap();
    let encoded: Vec<u8> = Formats::encode(&image, "jpg").unwrap();
    let mut exif: Vec<u8> =
        b"Exif\0\0II*\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0\x06\0\0\0\0\0\0\0\0\0\0\0".to_vec();
    let payload: usize = exif.len() + 2;
    let mut segment: Vec<u8> = vec![0xff, 0xe1, (payload >> 8) as u8, payload as u8];
    segment.append(&mut exif);
    let mut oriented: Vec<u8> = encoded[..2].to_vec();
    oriented.extend_from_slice(&segment);
    oriented.extend_from_slice(&encoded[2..]);
    let frames: Vec<Rgba32FImage> = Formats::decode(&oriented, "jpg").unwrap();
    assert_eq!(frames[0].dimensions(), (1, 2));
    assert!(frames[0].get_pixel(0, 0).0[0] > frames[0].get_pixel(0, 0).0[1]);
    assert!(frames[0].get_pixel(0, 1).0[1] > frames[0].get_pixel(0, 1).0[0]);
}

#[test]
fn preview_downscales_proportionally() {
    let image: Rgba32FImage = Rgba32FImage::from_raw(4, 2, vec![0.5; 32]).unwrap();
    let preview: RgbaImage = Formats::preview(&image, 2);
    assert_eq!(preview.dimensions(), (2, 1));
}

#[test]
fn non_finite_samples_are_rejected() {
    let image: Rgba32FImage = Rgba32FImage::from_raw(1, 1, vec![f32::NAN, 0.0, 0.0, 1.0]).unwrap();
    assert!(Formats::encode(&image, "exr").is_err());
}

#[test]
fn public_signatures_match_the_contract() {
    let decoder: fn(&[u8], &str) -> Result<Vec<Rgba32FImage>, String> = Formats::decode;
    let encoder: fn(&Rgba32FImage, &str) -> Result<Vec<u8>, String> = Formats::encode;
    let preview_fn: fn(&Rgba32FImage, u32) -> RgbaImage = Formats::preview;
    assert!(decoder(b"", "unknown").is_err());
    assert!(encoder(&linear_sample(), "unknown").is_err());
    assert_eq!(preview_fn(&linear_sample(), 0).dimensions(), (2, 1));
}

#[test]
fn unsupported_extension_returns_an_error() {
    let image: Rgba32FImage = linear_sample();
    assert!(Formats::decode(b"", "not-a-format").is_err());
    assert!(Formats::encode(&image, "not-a-format").is_err());
}

#[cfg(all(
    target_pointer_width = "64",
    not(any(target_os = "android", target_os = "ios", target_env = "ohos"))
))]
#[test]
fn desktop_photo_at_twenty_four_megapixels_fits_the_decode_budget() {
    let input: DynamicImage = DynamicImage::new_luma8(6000, 4000);
    let mut encoded: Cursor<Vec<u8>> = Cursor::new(Vec::new());
    input
        .write_to(&mut encoded, ImageFormat::Png)
        .expect("encode test photo");
    let frames: Vec<Rgba32FImage> =
        Formats::decode(encoded.get_ref(), "png").expect("load 24 MP image");
    assert_eq!(frames[0].dimensions(), (6000, 4000));
    assert_eq!(frames[0].get_pixel(5999, 3999).0, [0.0, 0.0, 0.0, 1.0]);
}
