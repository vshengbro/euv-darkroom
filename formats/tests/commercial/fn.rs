use super::*;

fn push_fits_card(out: &mut Vec<u8>, key: &str, val: &str) {
    let card: String = format!("{key:<8}= {val:<20}");
    out.extend_from_slice(card.as_bytes());
    out.resize(out.len() + 80 - card.len(), b' ');
}

fn build_synthetic_dng(width: u32, height: u32, cfa_samples: &[u16]) -> Vec<u8> {
    let mut bytes: Vec<u8> = Vec::new();
    bytes.extend_from_slice(b"II");
    bytes.extend_from_slice(&42_u16.to_le_bytes());
    bytes.extend_from_slice(&8_u32.to_le_bytes());
    let num_entries: u16 = 11;
    bytes.extend_from_slice(&num_entries.to_le_bytes());
    let data_offset: u32 = 8 + 2 + u32::from(num_entries) * 12 + 4;
    let strip_bytes: u32 = (cfa_samples.len() * 2) as u32;
    let entries: [(u16, u16, u32, u32); 11] = [
        (0x0100, 4, 1, width),
        (0x0101, 4, 1, height),
        (0x0102, 3, 1, 16),
        (0x0103, 3, 1, 1),
        (0x0106, 3, 1, 32803),
        (0x0111, 4, 1, data_offset),
        (0x0115, 3, 1, 1),
        (0x0117, 4, 1, strip_bytes),
        (0x828e, 1, 4, u32::from_le_bytes([0, 1, 1, 2])),
        (0xc61a, 3, 1, 100),
        (0xc61d, 3, 1, 4100),
    ];
    for (tag, ftype, count, val) in entries {
        bytes.extend_from_slice(&tag.to_le_bytes());
        bytes.extend_from_slice(&ftype.to_le_bytes());
        bytes.extend_from_slice(&count.to_le_bytes());
        bytes.extend_from_slice(&val.to_le_bytes());
    }
    bytes.extend_from_slice(&0_u32.to_le_bytes());
    assert_eq!(bytes.len(), data_offset as usize);
    for &sample in cfa_samples {
        bytes.extend_from_slice(&sample.to_le_bytes());
    }
    bytes
}

#[test]
fn all_27_psd_blends_roundtrip_with_hdr_composite() {
    let all_blends: [PsdBlend; 27] = [
        PsdBlend::Normal,
        PsdBlend::Dissolve,
        PsdBlend::Darken,
        PsdBlend::Multiply,
        PsdBlend::ColorBurn,
        PsdBlend::LinearBurn,
        PsdBlend::DarkerColor,
        PsdBlend::Lighten,
        PsdBlend::Screen,
        PsdBlend::ColorDodge,
        PsdBlend::LinearDodge,
        PsdBlend::LighterColor,
        PsdBlend::Overlay,
        PsdBlend::SoftLight,
        PsdBlend::HardLight,
        PsdBlend::VividLight,
        PsdBlend::LinearLight,
        PsdBlend::PinLight,
        PsdBlend::HardMix,
        PsdBlend::Difference,
        PsdBlend::Exclusion,
        PsdBlend::Subtract,
        PsdBlend::Divide,
        PsdBlend::Hue,
        PsdBlend::Saturation,
        PsdBlend::Color,
        PsdBlend::Luminosity,
    ];
    let layers: Vec<PsdLayer> = all_blends
        .iter()
        .enumerate()
        .map(|(i, &b): (usize, &PsdBlend)| {
            let img: Rgba32FImage = Rgba32FImage::from_fn(4, 2, |x: u32, _y: u32| {
                let v: f32 = if x.is_multiple_of(2) { 0.4 } else { 2.5 };
                Rgba([v, 0.5, 0.2, 0.8])
            });
            PsdLayer::new(format!("blend_{i}"), true, 0.85, b, img).unwrap()
        })
        .collect();
    let encoded: Vec<u8> = Formats::encode_psd(&layers).unwrap();
    let decoded: Vec<PsdLayer> = Formats::decode_psd(&encoded).unwrap();
    assert_eq!(decoded.len(), 27);
    for (i, layer) in decoded.iter().enumerate() {
        assert_eq!(layer.get_blend(), all_blends[i]);
        assert_eq!(
            PsdBlend::from_core(layer.get_blend().to_core()),
            all_blends[i]
        );
    }
}

#[test]
fn psd_compat_decodes_three_channel_out_of_canvas_and_unknown_blocks() {
    let mut bytes: Vec<u8> = b"8BPS".to_vec();
    bytes.extend_from_slice(&1_u16.to_be_bytes());
    bytes.extend_from_slice(&[0; 6]);
    bytes.extend_from_slice(&3_u16.to_be_bytes());
    bytes.extend_from_slice(&2_u32.to_be_bytes());
    bytes.extend_from_slice(&2_u32.to_be_bytes());
    bytes.extend_from_slice(&8_u16.to_be_bytes());
    bytes.extend_from_slice(&3_u16.to_be_bytes());
    bytes.extend_from_slice(&0_u32.to_be_bytes());
    bytes.extend_from_slice(&0_u32.to_be_bytes());
    let mut record: Vec<u8> = Vec::new();
    record.extend_from_slice(&(-1_i32).to_be_bytes());
    record.extend_from_slice(&(-1_i32).to_be_bytes());
    record.extend_from_slice(&2_i32.to_be_bytes());
    record.extend_from_slice(&2_i32.to_be_bytes());
    record.extend_from_slice(&3_u16.to_be_bytes());
    let plane_len: u32 = 2 + 9;
    for ch in [0_i16, 1, 2] {
        record.extend_from_slice(&ch.to_be_bytes());
        record.extend_from_slice(&plane_len.to_be_bytes());
    }
    record.extend_from_slice(b"8BIM");
    record.extend_from_slice(b"norm");
    record.push(255);
    record.push(0);
    record.push(0);
    record.push(0);
    let mut extra: Vec<u8> = Vec::new();
    extra.extend_from_slice(&0_u32.to_be_bytes());
    extra.extend_from_slice(&0_u32.to_be_bytes());
    extra.push(2);
    extra.extend_from_slice(b"bg");
    extra.push(0);
    extra.extend_from_slice(b"8BIM");
    extra.extend_from_slice(b"lmfx");
    extra.extend_from_slice(&4_u32.to_be_bytes());
    extra.extend_from_slice(&[1, 2, 3, 4]);
    record.extend_from_slice(&(extra.len() as u32).to_be_bytes());
    record.extend_from_slice(&extra);
    for val in [255_u8, 128, 0] {
        record.extend_from_slice(&0_u16.to_be_bytes());
        record.extend_from_slice(&[val; 9]);
    }
    let mut layer_info: Vec<u8> = Vec::new();
    layer_info.extend_from_slice(&1_i16.to_be_bytes());
    layer_info.extend_from_slice(&record);
    let mut layer_mask: Vec<u8> = Vec::new();
    layer_mask.extend_from_slice(&(layer_info.len() as u32).to_be_bytes());
    layer_mask.extend_from_slice(&layer_info);
    layer_mask.extend_from_slice(&4_u32.to_be_bytes());
    layer_mask.extend_from_slice(&[0; 4]);
    bytes.extend_from_slice(&(layer_mask.len() as u32).to_be_bytes());
    bytes.extend_from_slice(&layer_mask);
    bytes.extend_from_slice(&0_u16.to_be_bytes());
    bytes.extend_from_slice(&[0_u8; 12]);
    assert!(Formats::decode_psd(&bytes).is_err());
    let layers: Vec<PsdLayer> = Formats::decode_psd_compat(&bytes).unwrap();
    assert_eq!(layers.len(), 1);
    assert_eq!(layers[0].get_name_ref(), "bg");
    assert_eq!(layers[0].get_image().get_pixel(0, 0).0[0], 1.0);
    assert_eq!(layers[0].get_image().get_pixel(0, 0).0[3], 1.0);
}

#[test]
fn fits_handles_nan_blank_roworder_bayerpat_and_headers() {
    let mut fits: Vec<u8> = Vec::new();
    fits.extend_from_slice(b"SIMPLE  =                    T");
    fits.resize(80, b' ');
    push_fits_card(&mut fits, "BITPIX", "-32");
    push_fits_card(&mut fits, "NAXIS", "2");
    push_fits_card(&mut fits, "NAXIS1", "4");
    push_fits_card(&mut fits, "NAXIS2", "4");
    push_fits_card(&mut fits, "ROWORDER", "'BOTTOM-UP'");
    push_fits_card(&mut fits, "BAYERPAT", "'RGGB'");
    push_fits_card(&mut fits, "OBJECT", "'M42 Orion'");
    push_fits_card(&mut fits, "EXPTIME", "120.0");
    fits.extend_from_slice(b"END");
    fits.resize(fits.len().div_ceil(2880) * 2880, b' ');
    let tile: [f32; 4] = [0.8, 0.4, 0.4, 0.1];
    for y in 0..4 {
        for x in 0..4 {
            let v: f32 = if x == 0 && y == 0 {
                f32::NAN
            } else {
                tile[(y % 2) * 2 + (x % 2)]
            };
            fits.extend_from_slice(&v.to_be_bytes());
        }
    }
    fits.resize(fits.len().div_ceil(2880) * 2880, 0);
    let frames: Vec<Rgba32FImage> = Formats::decode(&fits, "fits").unwrap();
    assert_eq!(frames.len(), 1);
    assert_eq!(frames[0].get_pixel(0, 3).0, [0.0; 4]);
    let sample: [f32; 4] = frames[0].get_pixel(2, 1).0;
    assert!((sample[0] - 0.8).abs() < 0.01);
    assert!((sample[1] - 0.4).abs() < 0.01);
    assert!((sample[2] - 0.1).abs() < 0.01);
    let meta: MediaMetadata = Formats::inspect_metadata(&fits, "fits");
    assert_eq!(meta.get_format(), "FITS");
    assert_eq!(meta.get_width(), 4);
    assert_eq!(meta.get_height(), 4);
    assert_eq!(
        meta.get_fits_headers().get("OBJECT").map(String::as_str),
        Some("M42 Orion")
    );
}

#[test]
fn ser_msb_u16_alignment_and_timestamp_metadata_work() {
    let mut bytes: Vec<u8> = b"LUCAM-RECORDER".to_vec();
    for val in [0_u32, 0, 1, 2, 1, 12, 2] {
        bytes.extend_from_slice(&val.to_le_bytes());
    }
    let mut obs: [u8; 40] = [b' '; 40];
    obs[..5].copy_from_slice(b"Astro");
    bytes.extend_from_slice(&obs);
    let mut inst: [u8; 40] = [b' '; 40];
    inst[..6].copy_from_slice(b"ASI585");
    bytes.extend_from_slice(&inst);
    let mut tele: [u8; 40] = [b' '; 40];
    tele[..3].copy_from_slice(b"C11");
    bytes.extend_from_slice(&tele);
    bytes.resize(178, 0);
    let msb_max: u16 = 4095_u16 << 4;
    let msb_half: u16 = 2048_u16 << 4;
    bytes.extend_from_slice(&msb_half.to_le_bytes());
    bytes.extend_from_slice(&msb_max.to_le_bytes());
    bytes.extend_from_slice(&msb_max.to_le_bytes());
    bytes.extend_from_slice(&msb_half.to_le_bytes());
    let t0: u64 = 638_000_000_000_000_000;
    let t1: u64 = t0 + 15_000_000;
    bytes.extend_from_slice(&t0.to_le_bytes());
    bytes.extend_from_slice(&t1.to_le_bytes());
    let window: SerWindow = SerWindow::parse(&bytes, bytes.len() as u64, 1, 2, false).unwrap();
    let decoded: Vec<Rgba32FImage> = window
        .decode_with_alignment(&bytes[178..186], true)
        .unwrap();
    assert!((decoded[0].get_pixel(0, 0).0[0] - 2048.0 / 4095.0).abs() < 1.0e-4);
    assert!((decoded[0].get_pixel(1, 0).0[0] - 1.0).abs() < 1.0e-4);
    let meta: MediaMetadata = Formats::inspect_metadata(&bytes, "ser");
    assert_eq!(meta.get_ser_observer(), "Astro");
    assert_eq!(meta.get_ser_instrument(), "ASI585");
    assert_eq!(meta.get_ser_telescope(), "C11");
    assert_eq!(meta.get_ser_timestamps_sec().len(), 2);
    assert!((meta.get_ser_timestamps_sec()[1] - 1.5).abs() < 1.0e-4);
}

#[test]
fn pure_rust_dng_decoder_and_raw_develop_options_work_cross_platform() {
    let mut cfa: Vec<u16> = Vec::with_capacity(16);
    for y in 0..4 {
        for x in 0..4 {
            let val: u16 = match (y % 2, x % 2) {
                (0, 0) => 2100,
                (1, 1) => 1100,
                _ => 1600,
            };
            cfa.push(val);
        }
    }
    let dng: Vec<u8> = build_synthetic_dng(4, 4, &cfa);
    let base: Rgba32FImage =
        Formats::decode_raw_with_options(&dng, &RawDevelopOptions::default()).unwrap();
    assert_eq!(base.dimensions(), (4, 4));
    let px: [f32; 4] = base.get_pixel(1, 1).0;
    assert!((px[0] - 0.5).abs() < 0.02);
    assert!((px[1] - 0.375).abs() < 0.02);
    assert!((px[2] - 0.25).abs() < 0.02);
    let mut opts: RawDevelopOptions = RawDevelopOptions::default();
    opts.set_exposure_ev(1.0)
        .set_white_balance(RawWhiteBalance::Custom {
            kelvin: 7500.0,
            tint: 0.0,
        })
        .set_highlight_mode(RawHighlightMode::Blend)
        .set_output_space(WorkingColorSpace::DisplayP3)
        .set_denoise_strength(0.2);
    let dev: Rgba32FImage = Formats::decode_raw_with_options(&dng, &opts).unwrap();
    assert!(dev.get_pixel(1, 1).0[0] > px[0] * 1.4);
}

#[test]
fn encode_with_options_supports_8bit_png_32f_tiff_and_jpeg_matte() {
    let img: Rgba32FImage = Rgba32FImage::from_fn(8, 8, |x: u32, _y: u32| {
        if x < 4 {
            Rgba([0.8, 0.2, 0.1, 0.0])
        } else {
            Rgba([1.5, 0.5, 0.25, 1.0])
        }
    });
    let mut png8_opts: ExportOptions = ExportOptions::default();
    png8_opts.set_bit_depth(ExportBitDepth::Bits8);
    let png8: Vec<u8> = Formats::encode_with_options(&img, "png", &png8_opts).unwrap();
    let png_meta: MediaMetadata = Formats::inspect_metadata(&png8, "png");
    assert_eq!(png_meta.get_width(), 8);
    assert_eq!(png_meta.get_bit_depth(), 32);
    let mut tiff32_opts: ExportOptions = ExportOptions::default();
    tiff32_opts.set_bit_depth(ExportBitDepth::Float32);
    let tiff32: Vec<u8> = Formats::encode_with_options(&img, "tiff", &tiff32_opts).unwrap();
    let decoded_tiff: Vec<Rgba32FImage> = Formats::decode(&tiff32, "tiff").unwrap();
    assert!((decoded_tiff[0].get_pixel(6, 4).0[0] - 1.5).abs() < 1.0e-4);
    let mut jpg_opts: ExportOptions = ExportOptions::default();
    jpg_opts
        .set_jpeg_quality(90)
        .set_flatten_alpha(true)
        .set_matte_rgb([1.0, 1.0, 1.0]);
    let jpg: Vec<u8> = Formats::encode_with_options(&img, "jpg", &jpg_opts).unwrap();
    let decoded_jpg: Vec<Rgba32FImage> = Formats::decode(&jpg, "jpg").unwrap();
    assert!(decoded_jpg[0].get_pixel(0, 4).0[0] > 0.8);
    assert!(decoded_jpg[0].get_pixel(0, 4).0[1] > 0.8);
}

#[test]
fn wide_gamut_export_embeds_icc_and_decode_roundtrips_linear_srgb_accurately() {
    let vivid: Rgba32FImage = Rgba32FImage::from_pixel(8, 8, Rgba([0.85, 0.12, 0.08, 1.0]));
    for ext in ["png", "jpg", "tiff"] {
        for space in [WorkingColorSpace::DisplayP3, WorkingColorSpace::AdobeRgb] {
            let mut opts: ExportOptions = ExportOptions::default();
            opts.set_color_space(space)
                .set_bit_depth(ExportBitDepth::Bits8)
                .set_jpeg_quality(98);
            let encoded: Vec<u8> = Formats::encode_with_options(&vivid, ext, &opts).unwrap();
            let icc: Option<Vec<u8>> = Formats::extract_icc_profile(&encoded, ext);
            assert!(
                icc.as_ref().is_some_and(|p: &Vec<u8>| p.len() >= 132),
                "missing ICC in {ext} for {space:?}"
            );
            let decoded: Vec<Rgba32FImage> = Formats::decode(&encoded, ext).unwrap();
            let px: [f32; 4] = decoded[0].get_pixel(4, 4).0;
            assert!(
                (px[0] - 0.85).abs() < 0.03
                    && (px[1] - 0.12).abs() < 0.03
                    && (px[2] - 0.08).abs() < 0.03,
                "ICC roundtrip drift for {ext}/{space:?}: got {px:?}"
            );
        }
    }
}

#[test]
fn dng_custom_wb_avoids_double_as_shot_wb_and_reconstructs_clipped_highlights() {
    let mut cfa: Vec<u16> = Vec::with_capacity(64);
    for y in 0..8 {
        for x in 0..8 {
            let is_center: bool = (2..6).contains(&x) && (2..6).contains(&y);
            let val: u16 = match (y % 2, x % 2) {
                (0, 0) => {
                    if is_center {
                        4100
                    } else {
                        1700
                    }
                }
                (1, 1) => {
                    if is_center {
                        2500
                    } else {
                        1700
                    }
                }
                _ => {
                    if is_center {
                        2500
                    } else {
                        1700
                    }
                }
            };
            cfa.push(val);
        }
    }
    let dng: Vec<u8> = build_synthetic_dng(8, 8, &cfa);
    let mut custom_opts: RawDevelopOptions = RawDevelopOptions::default();
    custom_opts.set_white_balance(RawWhiteBalance::Custom {
        kelvin: 6504.0,
        tint: 0.0,
    });
    custom_opts.set_highlight_mode(RawHighlightMode::Reconstruct);
    let rec: Rgba32FImage = Formats::decode_raw_with_options(&dng, &custom_opts).unwrap();
    let px: [f32; 4] = rec.get_pixel(4, 4).0;
    assert!(px[0].is_finite() && px[1].is_finite() && px[2].is_finite());
    assert!(px[0] >= px[1] * 0.9);
}
