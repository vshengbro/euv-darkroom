use super::*;

fn w3_xorshift(seed: &mut u64) -> u8 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 7;
    *seed ^= *seed << 17;
    (*seed & 0xFF) as u8
}

fn push_isobmff_box(out: &mut Vec<u8>, kind: &[u8; 4], payload: &[u8]) {
    let size: u32 = (8 + payload.len()) as u32;
    out.extend_from_slice(&size.to_be_bytes());
    out.extend_from_slice(kind);
    out.extend_from_slice(payload);
}

fn push_isobmff_full_box(
    out: &mut Vec<u8>,
    kind: &[u8; 4],
    version: u8,
    flags: [u8; 3],
    payload: &[u8],
) {
    let mut body: Vec<u8> = Vec::with_capacity(4 + payload.len());
    body.push(version);
    body.extend_from_slice(&flags);
    body.extend_from_slice(payload);
    push_isobmff_box(out, kind, &body);
}

fn build_synthetic_bigtiff(little: bool) -> Vec<u8> {
    let mut buf: Vec<u8> = Vec::new();
    buf.extend_from_slice(if little { b"II" } else { b"MM" });
    let push_u16 = |dst: &mut Vec<u8>, v: u16| {
        if little {
            dst.extend_from_slice(&v.to_le_bytes());
        } else {
            dst.extend_from_slice(&v.to_be_bytes());
        }
    };
    let push_u64 = |dst: &mut Vec<u8>, v: u64| {
        if little {
            dst.extend_from_slice(&v.to_le_bytes());
        } else {
            dst.extend_from_slice(&v.to_be_bytes());
        }
    };
    let push_entry = |dst: &mut Vec<u8>, tag: u16, ftype: u16, count: u64, val: u64| {
        push_u16(dst, tag);
        push_u16(dst, ftype);
        push_u64(dst, count);
        if ftype == 3 && count == 1 {
            push_u16(dst, val as u16);
            dst.extend_from_slice(&[0_u8; 6]);
        } else {
            push_u64(dst, val);
        }
    };
    push_u16(&mut buf, 43);
    push_u16(&mut buf, 8);
    push_u16(&mut buf, 0);
    push_u64(&mut buf, 16);
    let ifd1_entries: u64 = 7;
    let ifd2_offset: u64 = 16 + 8 + ifd1_entries * 20 + 8;
    push_u64(&mut buf, ifd1_entries);
    push_entry(&mut buf, 0x0100, 16, 1, 8192);
    push_entry(&mut buf, 0x0101, 16, 1, 4320);
    push_entry(&mut buf, 0x0102, 3, 1, 16);
    push_entry(&mut buf, 0x0103, 3, 1, 8);
    push_entry(&mut buf, 0x0106, 3, 1, 2);
    push_entry(&mut buf, 0x0115, 3, 1, 4);
    push_entry(&mut buf, 0x0111, 16, 68, 4096);
    push_u64(&mut buf, ifd2_offset);
    let ifd2_entries: u64 = 7;
    push_u64(&mut buf, ifd2_entries);
    push_entry(&mut buf, 0x0100, 16, 1, 100_000);
    push_entry(&mut buf, 0x0101, 16, 1, 80_000);
    push_entry(&mut buf, 0x0102, 3, 1, 32);
    push_entry(&mut buf, 0x0103, 3, 1, 1);
    push_entry(&mut buf, 0x0106, 3, 1, 2);
    push_entry(&mut buf, 0x0115, 3, 1, 3);
    push_entry(&mut buf, 0x0153, 3, 1, 3);
    push_u64(&mut buf, 0);
    buf
}

fn build_synthetic_avif_with_exif_and_xmp(exif_tiff: &[u8], xmp_xml: &str) -> Vec<u8> {
    let mut ftyp_payload: Vec<u8> = b"avif".to_vec();
    ftyp_payload.extend_from_slice(&0_u32.to_be_bytes());
    ftyp_payload.extend_from_slice(b"mif1miafMA1B");
    let mut ftyp_box: Vec<u8> = Vec::new();
    push_isobmff_box(&mut ftyp_box, b"ftyp", &ftyp_payload);
    let mut exif_item: Vec<u8> = Vec::with_capacity(4 + exif_tiff.len());
    exif_item.extend_from_slice(&0_u32.to_be_bytes());
    exif_item.extend_from_slice(exif_tiff);
    let xmp_bytes: &[u8] = xmp_xml.as_bytes();
    let mut mdat_payload: Vec<u8> = Vec::with_capacity(exif_item.len() + xmp_bytes.len());
    mdat_payload.extend_from_slice(&exif_item);
    mdat_payload.extend_from_slice(xmp_bytes);
    let build_meta = |exif_off: u32, xmp_off: u32| -> Vec<u8> {
        let mut meta_children: Vec<u8> = Vec::new();
        push_isobmff_full_box(&mut meta_children, b"pitm", 0, [0; 3], &1_u16.to_be_bytes());
        let mut iinf_body: Vec<u8> = 4_u16.to_be_bytes().to_vec();
        let mut infe1: Vec<u8> = Vec::new();
        infe1.extend_from_slice(&1_u16.to_be_bytes());
        infe1.extend_from_slice(&0_u16.to_be_bytes());
        infe1.extend_from_slice(b"av01");
        infe1.push(0);
        push_isobmff_full_box(&mut iinf_body, b"infe", 2, [0; 3], &infe1);
        let mut infe2: Vec<u8> = Vec::new();
        infe2.extend_from_slice(&2_u16.to_be_bytes());
        infe2.extend_from_slice(&0_u16.to_be_bytes());
        infe2.extend_from_slice(b"av01");
        infe2.push(0);
        push_isobmff_full_box(&mut iinf_body, b"infe", 2, [0; 3], &infe2);
        let mut infe3: Vec<u8> = Vec::new();
        infe3.extend_from_slice(&3_u16.to_be_bytes());
        infe3.extend_from_slice(&0_u16.to_be_bytes());
        infe3.extend_from_slice(b"Exif");
        infe3.push(0);
        push_isobmff_full_box(&mut iinf_body, b"infe", 2, [0; 3], &infe3);
        let mut infe4: Vec<u8> = Vec::new();
        infe4.extend_from_slice(&4_u16.to_be_bytes());
        infe4.extend_from_slice(&0_u16.to_be_bytes());
        infe4.extend_from_slice(b"mime");
        infe4.push(0);
        infe4.extend_from_slice(b"application/rdf+xml\0");
        push_isobmff_full_box(&mut iinf_body, b"infe", 2, [0; 3], &infe4);
        push_isobmff_full_box(&mut meta_children, b"iinf", 0, [0; 3], &iinf_body);
        let mut ipco_body: Vec<u8> = Vec::new();
        let mut ispe_thumb: Vec<u8> = Vec::new();
        ispe_thumb.extend_from_slice(&320_u32.to_be_bytes());
        ispe_thumb.extend_from_slice(&240_u32.to_be_bytes());
        push_isobmff_full_box(&mut ipco_body, b"ispe", 0, [0; 3], &ispe_thumb);
        let mut ispe_main: Vec<u8> = Vec::new();
        ispe_main.extend_from_slice(&4032_u32.to_be_bytes());
        ispe_main.extend_from_slice(&3024_u32.to_be_bytes());
        push_isobmff_full_box(&mut ipco_body, b"ispe", 0, [0; 3], &ispe_main);
        push_isobmff_full_box(&mut ipco_body, b"pixi", 0, [0; 3], &[3, 10, 10, 10]);
        let mut colr_nclx: Vec<u8> = b"nclx".to_vec();
        colr_nclx.extend_from_slice(&12_u16.to_be_bytes());
        colr_nclx.extend_from_slice(&16_u16.to_be_bytes());
        colr_nclx.extend_from_slice(&9_u16.to_be_bytes());
        colr_nclx.push(0x80);
        push_isobmff_box(&mut ipco_body, b"colr", &colr_nclx);
        push_isobmff_box(&mut ipco_body, b"irot", &[1]);
        let mut iprp_body: Vec<u8> = Vec::new();
        push_isobmff_box(&mut iprp_body, b"ipco", &ipco_body);
        let mut ipma_body: Vec<u8> = 2_u32.to_be_bytes().to_vec();
        ipma_body.extend_from_slice(&2_u16.to_be_bytes());
        ipma_body.push(1);
        ipma_body.push(1);
        ipma_body.extend_from_slice(&1_u16.to_be_bytes());
        ipma_body.push(4);
        ipma_body.push(0x82);
        ipma_body.push(0x83);
        ipma_body.push(4);
        ipma_body.push(5);
        push_isobmff_full_box(&mut iprp_body, b"ipma", 0, [0; 3], &ipma_body);
        push_isobmff_box(&mut meta_children, b"iprp", &iprp_body);
        let mut iloc_body: Vec<u8> = vec![0x44, 0x00];
        iloc_body.extend_from_slice(&2_u16.to_be_bytes());
        iloc_body.extend_from_slice(&3_u16.to_be_bytes());
        iloc_body.extend_from_slice(&0_u16.to_be_bytes());
        iloc_body.extend_from_slice(&1_u16.to_be_bytes());
        iloc_body.extend_from_slice(&exif_off.to_be_bytes());
        iloc_body.extend_from_slice(&(exif_item.len() as u32).to_be_bytes());
        iloc_body.extend_from_slice(&4_u16.to_be_bytes());
        iloc_body.extend_from_slice(&0_u16.to_be_bytes());
        iloc_body.extend_from_slice(&1_u16.to_be_bytes());
        iloc_body.extend_from_slice(&xmp_off.to_be_bytes());
        iloc_body.extend_from_slice(&(xmp_bytes.len() as u32).to_be_bytes());
        push_isobmff_full_box(&mut meta_children, b"iloc", 0, [0; 3], &iloc_body);
        let mut meta_box: Vec<u8> = Vec::new();
        push_isobmff_full_box(&mut meta_box, b"meta", 0, [0; 3], &meta_children);
        meta_box
    };
    let dummy_meta: Vec<u8> = build_meta(0, 0);
    let mdat_data_start: u32 = (ftyp_box.len() + dummy_meta.len() + 8) as u32;
    let real_meta: Vec<u8> = build_meta(mdat_data_start, mdat_data_start + exif_item.len() as u32);
    let mut out: Vec<u8> = Vec::new();
    out.extend_from_slice(&ftyp_box);
    out.extend_from_slice(&real_meta);
    push_isobmff_box(&mut out, b"mdat", &mdat_payload);
    out
}

fn build_synthetic_heic_with_icc(icc: &[u8]) -> Vec<u8> {
    let mut ftyp_payload: Vec<u8> = b"heic".to_vec();
    ftyp_payload.extend_from_slice(&0_u32.to_be_bytes());
    ftyp_payload.extend_from_slice(b"mif1heic");
    let mut out: Vec<u8> = Vec::new();
    push_isobmff_box(&mut out, b"ftyp", &ftyp_payload);
    let mut ipco_body: Vec<u8> = Vec::new();
    let mut ispe_body: Vec<u8> = Vec::new();
    ispe_body.extend_from_slice(&1200_u32.to_be_bytes());
    ispe_body.extend_from_slice(&800_u32.to_be_bytes());
    push_isobmff_full_box(&mut ipco_body, b"ispe", 0, [0; 3], &ispe_body);
    push_isobmff_full_box(&mut ipco_body, b"pixi", 0, [0; 3], &[3, 8, 8, 8]);
    let mut colr_icc: Vec<u8> = b"rICC".to_vec();
    colr_icc.extend_from_slice(icc);
    push_isobmff_box(&mut ipco_body, b"colr", &colr_icc);
    push_isobmff_box(&mut ipco_body, b"irot", &[3]);
    let mut iprp_body: Vec<u8> = Vec::new();
    push_isobmff_box(&mut iprp_body, b"ipco", &ipco_body);
    let mut meta_children: Vec<u8> = Vec::new();
    push_isobmff_box(&mut meta_children, b"iprp", &iprp_body);
    push_isobmff_full_box(&mut out, b"meta", 0, [0; 3], &meta_children);
    out
}

#[test]
fn dng_14_linear_writer_roundtrips_pixels_exif_xmp_and_orientation() {
    let src: Rgba32FImage = Rgba32FImage::from_fn(64, 48, |x: u32, y: u32| {
        let r: f32 = (x as f32 / 63.0) * 0.85 + 0.05;
        let g: f32 = (y as f32 / 47.0) * 0.80 + 0.05;
        let b: f32 = ((x + y) as f32 / 110.0) * 0.75 + 0.05;
        Rgba([r, g, b, 1.0])
    });
    let mut sidecar: XmpSidecar = XmpSidecar::default();
    sidecar
        .set_rating(5)
        .set_creator("Darkroom Pro".to_string())
        .set_title("Linear DNG 1.4 Test".to_string())
        .set_keywords(vec!["dng".to_string(), "linear".to_string()]);
    let mut opts: DngEncodeOptions = DngEncodeOptions::default().with_xmp_sidecar(&sidecar);
    opts.set_camera_make("Nikon".to_string())
        .set_camera_model("Z 7_2".to_string())
        .set_lens_model("NIKKOR Z 24-70mm f/2.8 S".to_string())
        .set_software("Darkroom Wave 3".to_string())
        .set_datetime("2026:12:01 10:30:00".to_string())
        .set_iso(100)
        .set_exposure_sec(0.004)
        .set_f_number(2.8)
        .set_focal_length_mm(50.0)
        .set_baseline_exposure(0.0)
        .set_orientation(1);
    let dng: Vec<u8> = Formats::encode_dng(&src, &opts).unwrap();
    assert!(dng.starts_with(b"II*\0"));
    let meta: MediaMetadata = Formats::inspect_metadata(&dng, "dng");
    assert_eq!(meta.get_width(), 64);
    assert_eq!(meta.get_height(), 48);
    assert_eq!(meta.get_bit_depth(), 16);
    assert!(meta.get_camera().contains("Z 7_2"));
    assert_eq!(meta.get_lens(), "NIKKOR Z 24-70mm f/2.8 S");
    assert_eq!(meta.get_iso(), "100");
    assert_eq!(meta.get_orientation(), 1);
    let extracted_xmp: String = Formats::extract_xmp(&dng).unwrap();
    let parsed_xmp: XmpSidecar = XmpSidecar::parse(&extracted_xmp).unwrap();
    assert_eq!(parsed_xmp.get_rating(), 5);
    assert_eq!(parsed_xmp.get_title(), "Linear DNG 1.4 Test");
    let decoded: Rgba32FImage = Formats::decode_raw(&dng).unwrap();
    assert_eq!(decoded.dimensions(), (64, 48));
    let mut max_err: f32 = 0.0;
    for y in 0..48_u32 {
        for x in 0..64_u32 {
            let a: [f32; 4] = src.get_pixel(x, y).0;
            let b: [f32; 4] = decoded.get_pixel(x, y).0;
            for c in 0..3 {
                assert!(b[c].is_finite());
                max_err = max_err.max((a[c] - b[c]).abs());
            }
        }
    }
    assert!(max_err < 2.0e-3, "Linear DNG roundtrip max_err={max_err}");
    let mut ev_opts: DngEncodeOptions = opts.clone();
    ev_opts.set_baseline_exposure(0.25);
    let dng_ev: Vec<u8> = Formats::encode_dng(&src, &ev_opts).unwrap();
    let dec_ev: Rgba32FImage = Formats::decode_raw(&dng_ev).unwrap();
    assert_eq!(dec_ev.dimensions(), (64, 48));
    let mut rot_opts: DngEncodeOptions = opts.clone();
    rot_opts.set_orientation(6);
    let dng_rot: Vec<u8> = Formats::encode_dng(&src, &rot_opts).unwrap();
    let dec_rot: Rgba32FImage = Formats::decode_raw(&dng_rot).unwrap();
    assert_eq!(dec_rot.dimensions(), (48, 64));
    let tiny: Rgba32FImage = Rgba32FImage::from_pixel(1, 1, Rgba([0.3, 0.5, 0.7, 1.0]));
    let tiny_dng: Vec<u8> = Formats::encode(&tiny, "dng").unwrap();
    let tiny_dec: Vec<Rgba32FImage> = Formats::decode(&tiny_dng, "dng").unwrap();
    assert_eq!(tiny_dec[0].dimensions(), (1, 1));
}

#[test]
fn dng_encode_with_options_preserves_wide_gamut_color_spaces() {
    let src: Rgba32FImage = Rgba32FImage::from_fn(64, 48, |x: u32, y: u32| {
        let r: f32 = (x as f32 / 63.0) * 0.85 + 0.05;
        let g: f32 = (y as f32 / 47.0) * 0.80 + 0.05;
        let b: f32 = ((x + y) as f32 / 110.0) * 0.75 + 0.05;
        Rgba([r, g, b, 1.0])
    });
    for space in [
        WorkingColorSpace::LinearSrgb,
        WorkingColorSpace::DisplayP3,
        WorkingColorSpace::AdobeRgb,
        WorkingColorSpace::AcesCg,
        WorkingColorSpace::Rec2020,
    ] {
        let mut opts: ExportOptions = ExportOptions::default();
        opts.set_color_space(space);
        let dng: Vec<u8> = Formats::encode_with_options(&src, "dng", &opts).unwrap();
        let decoded: Rgba32FImage = Formats::decode_raw(&dng).unwrap();
        assert_eq!(decoded.dimensions(), (64, 48));
        let mut max_err: f32 = 0.0;
        for y in 0..48_u32 {
            for x in 0..64_u32 {
                let a: [f32; 4] = src.get_pixel(x, y).0;
                let b: [f32; 4] = decoded.get_pixel(x, y).0;
                for c in 0..3 {
                    assert!(b[c].is_finite());
                    max_err = max_err.max((a[c] - b[c]).abs());
                }
            }
        }
        assert!(
            max_err < 1.0e-3,
            "DNG wide-gamut roundtrip failed for {space:?}: max_err={max_err}"
        );
    }
}

#[test]
fn multipage_tiff_compressions_predictor_and_bigtiff_inspector() {
    let p0: Rgba32FImage = Rgba32FImage::from_fn(64, 48, |x: u32, y: u32| {
        Rgba([
            x as f32 / 63.0,
            y as f32 / 47.0,
            ((x + y) as f32 / 110.0),
            0.85,
        ])
    });
    let p1: Rgba32FImage = Rgba32FImage::from_fn(32, 24, |x: u32, y: u32| {
        Rgba([
            (x as f32 / 31.0) * 6.5,
            (y as f32 / 23.0) * 2.25,
            0.125,
            1.0,
        ])
    });
    let p2: Rgba32FImage = Rgba32FImage::from_pixel(1, 1, Rgba([0.4, 0.6, 0.2, 0.5]));
    let pages: [Rgba32FImage; 3] = [p0.clone(), p1.clone(), p2.clone()];
    let mut size_uncomp_16: usize = 0;
    let mut size_deflate_16: usize = 0;
    for depth in [
        ExportBitDepth::Bits8,
        ExportBitDepth::Bits16,
        ExportBitDepth::Float32,
    ] {
        for comp in [
            TiffCompression::Uncompressed,
            TiffCompression::PackBits,
            TiffCompression::Deflate,
        ] {
            let encoded: Vec<u8> = Formats::encode_tiff_multipage(&pages, depth, comp).unwrap();
            if depth == ExportBitDepth::Bits16 && comp == TiffCompression::Uncompressed {
                size_uncomp_16 = encoded.len();
            }
            if depth == ExportBitDepth::Bits16 && comp == TiffCompression::Deflate {
                size_deflate_16 = encoded.len();
            }
            let decoded: Vec<Rgba32FImage> = Formats::decode_tiff_multipage(&encoded).unwrap();
            assert_eq!(decoded.len(), 3, "depth={depth:?} comp={comp:?}");
            assert_eq!(decoded[0].dimensions(), (64, 48));
            assert_eq!(decoded[1].dimensions(), (32, 24));
            assert_eq!(decoded[2].dimensions(), (1, 1));
            if depth == ExportBitDepth::Float32 {
                assert_eq!(decoded[1].as_raw(), p1.as_raw(), "Float32 comp={comp:?}");
            } else {
                let tol: f32 = if depth == ExportBitDepth::Bits16 {
                    2.0e-4
                } else {
                    1.0e-2
                };
                for y in 0..48_u32 {
                    for x in 0..64_u32 {
                        let a: [f32; 4] = p0.get_pixel(x, y).0;
                        let b: [f32; 4] = decoded[0].get_pixel(x, y).0;
                        for c in 0..4 {
                            assert!(
                                (a[c] - b[c]).abs() <= tol,
                                "depth={depth:?} comp={comp:?} ({x},{y}) c={c}: a={} b={}",
                                a[c],
                                b[c]
                            );
                        }
                    }
                }
            }
            let oracle_dec: TiffDecoder<Cursor<&[u8]>> =
                TiffDecoder::new(Cursor::new(encoded.as_slice())).unwrap();
            assert_eq!(oracle_dec.dimensions(), (64, 48));
        }
    }
    assert!(
        size_deflate_16 < size_uncomp_16,
        "Deflate16 ({size_deflate_16}) should compress below Uncompressed16 ({size_uncomp_16})"
    );
    for little in [true, false] {
        let big: Vec<u8> = build_synthetic_bigtiff(little);
        let info: BigTiffInfo = Formats::inspect_bigtiff(&big).unwrap();
        assert_eq!(info.get_little_endian(), little);
        assert_eq!(info.get_version(), 43);
        assert_eq!(info.get_offset_byte_size(), 8);
        assert_eq!(info.get_ifds().len(), 2);
        let ifd0: &BigTiffIfdInfo = &info.get_ifds()[0];
        assert_eq!(ifd0.get_width(), 8192);
        assert_eq!(ifd0.get_height(), 4320);
        assert_eq!(ifd0.get_bits_per_sample(), 16);
        assert_eq!(ifd0.get_samples_per_pixel(), 4);
        assert_eq!(ifd0.get_compression(), 8);
        assert_eq!(ifd0.get_strip_or_tile_count(), 68);
        let ifd1: &BigTiffIfdInfo = &info.get_ifds()[1];
        assert_eq!(ifd1.get_width(), 100_000);
        assert_eq!(ifd1.get_height(), 80_000);
        assert_eq!(ifd1.get_bits_per_sample(), 32);
        assert_eq!(ifd1.get_sample_format(), 3);
    }
    let std_tiff: Vec<u8> = Formats::encode_tiff_multipage(
        &pages[..1],
        ExportBitDepth::Bits16,
        TiffCompression::Deflate,
    )
    .unwrap();
    assert!(Formats::inspect_bigtiff(&std_tiff).is_err());
}

#[test]
fn animated_webp_container_roundtrips_frames_delays_alpha_and_disposal() {
    let f0: Rgba32FImage = Rgba32FImage::from_fn(64, 48, |x: u32, _: u32| {
        Rgba([if x < 32 { 0.9 } else { 0.1 }, 0.2, 0.1, 1.0])
    });
    let f1: Rgba32FImage = Rgba32FImage::from_fn(64, 48, |_: u32, y: u32| {
        Rgba([0.1, if y < 24 { 0.85 } else { 0.15 }, 0.3, 0.5])
    });
    let f2: Rgba32FImage = Rgba32FImage::from_pixel(64, 48, Rgba([0.1, 0.2, 0.9, 0.8]));
    let frames: Vec<AnimationFrame> = vec![
        AnimationFrame::new(f0.clone(), 40).unwrap(),
        AnimationFrame::new(f1.clone(), 85).unwrap(),
        AnimationFrame::new(f2.clone(), 150).unwrap(),
    ];
    let webp: Vec<u8> = Formats::encode_animation(&frames, "webp", 3).unwrap();
    assert!(webp.starts_with(b"RIFF"));
    assert_eq!(&webp[8..12], b"WEBP");
    assert_eq!(&webp[12..16], b"VP8X");
    let decoded: Vec<AnimationFrame> = Formats::decode_animation(&webp, "webp").unwrap();
    assert_eq!(decoded.len(), 3);
    assert_eq!(decoded[0].get_delay_ms(), 40);
    assert_eq!(decoded[1].get_delay_ms(), 85);
    assert_eq!(decoded[2].get_delay_ms(), 150);
    let expected_imgs: [&Rgba32FImage; 3] = [&f0, &f1, &f2];
    for (idx, exp) in expected_imgs.iter().enumerate() {
        assert_eq!(decoded[idx].get_image().dimensions(), (64, 48));
        let p_exp: [f32; 4] = exp.get_pixel(10, 10).0;
        let p_got: [f32; 4] = decoded[idx].get_image().get_pixel(10, 10).0;
        for c in 0..4 {
            assert!(
                (p_exp[c] - p_got[c]).abs() < 1.5e-2,
                "frame {idx} c={c}: exp={} got={}",
                p_exp[c],
                p_got[c]
            );
        }
    }
    let decoded_all: Vec<Rgba32FImage> = Formats::decode(&webp, "webp").unwrap();
    assert_eq!(decoded_all.len(), 3);
    let tiny_frames: Vec<AnimationFrame> = vec![
        AnimationFrame::new(
            Rgba32FImage::from_pixel(1, 1, Rgba([1.0, 0.0, 0.0, 1.0])),
            20,
        )
        .unwrap(),
        AnimationFrame::new(
            Rgba32FImage::from_pixel(1, 1, Rgba([0.0, 1.0, 0.0, 1.0])),
            30,
        )
        .unwrap(),
    ];
    let tiny_webp: Vec<u8> = Formats::encode_animation(&tiny_frames, "webp", 0).unwrap();
    let tiny_dec: Vec<AnimationFrame> = Formats::decode_animation(&tiny_webp, "webp").unwrap();
    assert_eq!(tiny_dec.len(), 2);
    assert_eq!(tiny_dec[0].get_image().dimensions(), (1, 1));
    let static_webp: Vec<u8> = Formats::encode(&f0, "webp").unwrap();
    let static_anim: Vec<AnimationFrame> = Formats::decode_animation(&static_webp, "webp").unwrap();
    assert_eq!(static_anim.len(), 1);
}

#[test]
fn isobmff_avif_heif_inspector_parses_ftyp_ispe_pixi_colr_irot_exif_and_xmp() {
    let mut dng_opts: DngEncodeOptions = DngEncodeOptions::default();
    dng_opts
        .set_camera_make("Fujifilm".to_string())
        .set_camera_model("GFX100 II".to_string())
        .set_lens_model("GF 55mm f/1.7".to_string())
        .set_iso(200)
        .set_exposure_sec(0.01)
        .set_f_number(2.0)
        .set_focal_length_mm(55.0)
        .set_orientation(1);
    let mini: Rgba32FImage = Rgba32FImage::from_pixel(2, 2, Rgba([0.5, 0.5, 0.5, 1.0]));
    let exif_tiff: Vec<u8> = Formats::encode_dng(&mini, &dng_opts).unwrap();
    let mut xmp: XmpSidecar = XmpSidecar::default();
    xmp.set_rating(4).set_title("AVIF HDR Frame".to_string());
    let avif: Vec<u8> = build_synthetic_avif_with_exif_and_xmp(&exif_tiff, &xmp.to_xml());
    let info: IsobmffInfo = Formats::inspect_isobmff(&avif).unwrap();
    assert_eq!(info.get_major_brand(), "avif");
    assert!(info.get_compatible_brands().contains(&"mif1".to_string()));
    assert_eq!(info.get_width(), 4032);
    assert_eq!(info.get_height(), 3024);
    assert_eq!(info.get_bits_per_channel(), &vec![10_u8, 10, 10]);
    assert_eq!(info.get_rotation_ccw_deg(), 90);
    assert_eq!(info.get_color_type(), "nclx");
    assert_eq!(info.get_color_primaries(), 12);
    assert_eq!(info.get_transfer_characteristics(), 16);
    assert_eq!(info.get_matrix_coefficients(), 9);
    assert!(info.get_full_range());
    assert!(info.get_has_exif());
    assert!(info.get_exif_camera().contains("GFX100 II"));
    assert!(info.get_has_xmp());
    let meta: MediaMetadata = Formats::inspect_metadata(&avif, "avif");
    assert_eq!(meta.get_format(), "AVIF");
    assert_eq!(meta.get_width(), 4032);
    assert_eq!(meta.get_height(), 3024);
    assert_eq!(meta.get_bit_depth(), 10);
    assert!(meta.get_camera().contains("GFX100 II"));
    assert_eq!(meta.get_iso(), "200");
    let avif_xmp: String = Formats::extract_xmp(&avif).unwrap();
    assert_eq!(XmpSidecar::parse(&avif_xmp).unwrap().get_rating(), 4);
    let mut p3_opts: ExportOptions = ExportOptions::default();
    p3_opts.set_color_space(WorkingColorSpace::DisplayP3);
    let p3_png: Vec<u8> = Formats::encode_with_options(&mini, "png", &p3_opts).unwrap();
    let p3_icc: Vec<u8> = Formats::extract_icc_profile(&p3_png, "png").unwrap();
    let heic: Vec<u8> = build_synthetic_heic_with_icc(&p3_icc);
    let heic_info: IsobmffInfo = Formats::inspect_isobmff(&heic).unwrap();
    assert_eq!(heic_info.get_major_brand(), "heic");
    assert_eq!(heic_info.get_width(), 1200);
    assert_eq!(heic_info.get_height(), 800);
    assert_eq!(heic_info.get_rotation_ccw_deg(), 270);
    assert_eq!(heic_info.get_color_type(), "rICC");
    assert!(heic_info.get_has_icc_profile());
    assert_eq!(heic_info.get_icc_profile_bytes(), p3_icc.len());
    let extracted_icc: Vec<u8> = Formats::extract_icc_profile(&heic, "heic").unwrap();
    let icc_info: IccProfileInfo = Formats::inspect_icc_profile(&extracted_icc).unwrap();
    assert_eq!(icc_info.get_description(), "Darkroom Display P3");
}

#[test]
fn wave3_parallel_tiff_and_psd_io_benchmarks() {
    let img2k: Rgba32FImage = Rgba32FImage::from_fn(1920, 1080, |x: u32, y: u32| {
        Rgba([
            (x % 256) as f32 / 255.0,
            (y % 256) as f32 / 255.0,
            ((x + y) % 256) as f32 / 255.0,
            1.0,
        ])
    });
    let t0: Instant = Instant::now();
    let tif16_uncomp: Vec<u8> = Formats::encode_tiff_multipage(
        from_ref(&img2k),
        ExportBitDepth::Bits16,
        TiffCompression::Uncompressed,
    )
    .unwrap();
    let enc_tif16_ms: f64 = t0.elapsed().as_secs_f64() * 1000.0;
    let t1: Instant = Instant::now();
    let dec_tif16: Vec<Rgba32FImage> = Formats::decode_tiff_multipage(&tif16_uncomp).unwrap();
    let dec_tif16_ms: f64 = t1.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(dec_tif16[0].dimensions(), (1920, 1080));
    let t2: Instant = Instant::now();
    let tif16_def: Vec<u8> = Formats::encode_tiff_multipage(
        from_ref(&img2k),
        ExportBitDepth::Bits16,
        TiffCompression::Deflate,
    )
    .unwrap();
    let enc_tif16_def_ms: f64 = t2.elapsed().as_secs_f64() * 1000.0;
    let t3: Instant = Instant::now();
    let dec_tif16_def: Vec<Rgba32FImage> = Formats::decode_tiff_multipage(&tif16_def).unwrap();
    let dec_tif16_def_ms: f64 = t3.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(dec_tif16_def[0].as_raw(), dec_tif16[0].as_raw());
    let t4: Instant = Instant::now();
    let tif32: Vec<u8> = Formats::encode_tiff_multipage(
        from_ref(&img2k),
        ExportBitDepth::Float32,
        TiffCompression::Uncompressed,
    )
    .unwrap();
    let enc_tif32_ms: f64 = t4.elapsed().as_secs_f64() * 1000.0;
    let t5: Instant = Instant::now();
    let dec_tif32: Vec<Rgba32FImage> = Formats::decode_tiff_multipage(&tif32).unwrap();
    let dec_tif32_ms: f64 = t5.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(dec_tif32[0].as_raw(), img2k.as_raw());
    let layer: PsdLayer = PsdLayer::new(
        "Main".to_string(),
        true,
        1.0,
        PsdBlend::Normal,
        img2k.clone(),
    )
    .unwrap();
    let t6: Instant = Instant::now();
    let psd16: Vec<u8> =
        Formats::encode_psd_with_depth(from_ref(&layer), ExportBitDepth::Bits16).unwrap();
    let enc_psd16_ms: f64 = t6.elapsed().as_secs_f64() * 1000.0;
    let t7: Instant = Instant::now();
    let dec_psd16: Vec<PsdLayer> = Formats::decode_psd(&psd16).unwrap();
    let dec_psd16_ms: f64 = t7.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(dec_psd16[0].get_image().dimensions(), (1920, 1080));
    let t8: Instant = Instant::now();
    let psd32: Vec<u8> = Formats::encode_psd(from_ref(&layer)).unwrap();
    let enc_psd32_ms: f64 = t8.elapsed().as_secs_f64() * 1000.0;
    let t9: Instant = Instant::now();
    let dec_psd32: Vec<PsdLayer> = Formats::decode_psd(&psd32).unwrap();
    let dec_psd32_ms: f64 = t9.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(dec_psd32[0].get_image().as_raw(), img2k.as_raw());
    println!(
        "WAVE3_IO 2K: TIFF16_RAW enc={enc_tif16_ms:.2}ms dec={dec_tif16_ms:.2}ms | TIFF16_DEF enc={enc_tif16_def_ms:.2}ms dec={dec_tif16_def_ms:.2}ms ({}B) | TIFF32_RAW enc={enc_tif32_ms:.2}ms dec={dec_tif32_ms:.2}ms | PSD16 enc={enc_psd16_ms:.2}ms dec={dec_psd16_ms:.2}ms | PSD32 enc={enc_psd32_ms:.2}ms dec={dec_psd32_ms:.2}ms",
        tif16_def.len()
    );
}

#[cfg(all(feature = "rawler", not(target_arch = "wasm32")))]
#[test]
fn real_nikon_nefs_roundtrip_to_linear_dng_tiff_and_psd_in_tmp() {
    let mut half_opts: RawDevelopOptions = RawDevelopOptions::default();
    half_opts.set_half_size(true);
    for name in ["DSC_0148.NEF", "DSC_0146.NEF"] {
        let src_path: String = format!("/Users/vshengbro/Pictures/Nikon Transfer 2/003/{name}");
        if !Path::new(&src_path).exists() {
            continue;
        }
        let nef_bytes: Vec<u8> = fs::read(&src_path).unwrap();
        let meta: MediaMetadata = Formats::inspect_metadata(&nef_bytes, "nef");
        let img: Rgba32FImage = Formats::decode_raw_with_options(&nef_bytes, &half_opts).unwrap();
        let mut xmp: XmpSidecar = XmpSidecar::default();
        xmp.set_rating(5).set_title(format!("Export {name}"));
        let dng_opts: DngEncodeOptions =
            DngEncodeOptions::from_metadata(&meta).with_xmp_sidecar(&xmp);
        let t0: Instant = Instant::now();
        let dng_bytes: Vec<u8> = Formats::encode_dng(&img, &dng_opts).unwrap();
        let dng_enc_ms: f64 = t0.elapsed().as_secs_f64() * 1000.0;
        let tmp_dng: String = format!("/tmp/darkroom-wave3-{name}.dng");
        fs::write(&tmp_dng, &dng_bytes).unwrap();
        let read_dng: Vec<u8> = fs::read(&tmp_dng).unwrap();
        let _: bool = fs::remove_file(&tmp_dng).is_ok();
        let t1: Instant = Instant::now();
        let dec_dng: Rgba32FImage = Formats::decode_raw(&read_dng).unwrap();
        let dng_dec_ms: f64 = t1.elapsed().as_secs_f64() * 1000.0;
        assert_eq!(dec_dng.dimensions(), img.dimensions());
        let dng_meta: MediaMetadata = Formats::inspect_metadata(&read_dng, "dng");
        assert!(dng_meta.get_camera().contains("Z 7_2"));
        assert_eq!(
            XmpSidecar::parse(&Formats::extract_xmp(&read_dng).unwrap())
                .unwrap()
                .get_rating(),
            5
        );
        let mut sum_src: [f64; 3] = [0.0; 3];
        let mut sum_dec: [f64; 3] = [0.0; 3];
        let count: f64 = (img.width() as f64) * (img.height() as f64);
        for (a, b) in img
            .as_raw()
            .as_chunks::<4>()
            .0
            .iter()
            .zip(dec_dng.as_raw().as_chunks::<4>().0.iter())
        {
            for c in 0..3 {
                sum_src[c] += f64::from(a[c].clamp(0.0, 1.0));
                sum_dec[c] += f64::from(b[c].clamp(0.0, 1.0));
            }
        }
        for c in 0..3 {
            let diff: f64 = (sum_src[c] / count - sum_dec[c] / count).abs();
            assert!(diff < 2.0e-2, "{name} channel {c} mean diff={diff}");
        }
        let t2: Instant = Instant::now();
        let tif_bytes: Vec<u8> = Formats::encode_tiff_multipage(
            from_ref(&img),
            ExportBitDepth::Bits16,
            TiffCompression::Deflate,
        )
        .unwrap();
        let tif_enc_ms: f64 = t2.elapsed().as_secs_f64() * 1000.0;
        let tmp_tif: String = format!("/tmp/darkroom-wave3-{name}.tif");
        fs::write(&tmp_tif, &tif_bytes).unwrap();
        let read_tif: Vec<u8> = fs::read(&tmp_tif).unwrap();
        let _: bool = fs::remove_file(&tmp_tif).is_ok();
        let t3: Instant = Instant::now();
        let dec_tif: Vec<Rgba32FImage> = Formats::decode_tiff_multipage(&read_tif).unwrap();
        let tif_dec_ms: f64 = t3.elapsed().as_secs_f64() * 1000.0;
        assert_eq!(dec_tif[0].dimensions(), img.dimensions());
        let psd_layer: PsdLayer =
            PsdLayer::new(name.to_string(), true, 1.0, PsdBlend::Normal, img.clone()).unwrap();
        let t4: Instant = Instant::now();
        let psd_bytes: Vec<u8> =
            Formats::encode_psd_with_depth(from_ref(&psd_layer), ExportBitDepth::Bits16).unwrap();
        let psd_enc_ms: f64 = t4.elapsed().as_secs_f64() * 1000.0;
        let tmp_psd: String = format!("/tmp/darkroom-wave3-{name}.psd");
        fs::write(&tmp_psd, &psd_bytes).unwrap();
        let read_psd: Vec<u8> = fs::read(&tmp_psd).unwrap();
        let _: bool = fs::remove_file(&tmp_psd).is_ok();
        let t5: Instant = Instant::now();
        let dec_psd: Vec<PsdLayer> = Formats::decode_psd(&read_psd).unwrap();
        let psd_dec_ms: f64 = t5.elapsed().as_secs_f64() * 1000.0;
        assert_eq!(dec_psd[0].get_image().dimensions(), img.dimensions());
        println!(
            "WAVE3_REAL {name} ({}x{}): DNG16 enc={dng_enc_ms:.1}ms dec={dng_dec_ms:.1}ms ({}B) | TIFF16_DEF enc={tif_enc_ms:.1}ms dec={tif_dec_ms:.1}ms ({}B) | PSD16 enc={psd_enc_ms:.1}ms dec={psd_dec_ms:.1}ms ({}B)",
            img.width(),
            img.height(),
            dng_bytes.len(),
            tif_bytes.len(),
            psd_bytes.len()
        );
    }
}

#[test]
fn wave3_malformed_and_edge_fuzz_never_panics() {
    assert!(
        Formats::encode_tiff_multipage(&[], ExportBitDepth::Bits16, TiffCompression::Deflate)
            .is_err()
    );
    assert!(Formats::decode_tiff_multipage(&[]).is_err());
    assert!(Formats::inspect_bigtiff(&[]).is_err());
    assert!(Formats::inspect_isobmff(&[]).is_err());
    assert!(Formats::decode_animation(&[], "webp").is_err());
    let mut cyclic_big: Vec<u8> = b"II".to_vec();
    cyclic_big.extend_from_slice(&43_u16.to_le_bytes());
    cyclic_big.extend_from_slice(&8_u16.to_le_bytes());
    cyclic_big.extend_from_slice(&0_u16.to_le_bytes());
    cyclic_big.extend_from_slice(&16_u64.to_le_bytes());
    cyclic_big.extend_from_slice(&0_u64.to_le_bytes());
    cyclic_big.extend_from_slice(&16_u64.to_le_bytes());
    let cyc_info: BigTiffInfo = Formats::inspect_bigtiff(&cyclic_big).unwrap();
    assert_eq!(cyc_info.get_ifds().len(), 1);
    let mut bad_isobmff: Vec<u8> = vec![0, 0, 0, 1, b'f', b't', b'y', b'p'];
    bad_isobmff.extend_from_slice(&u64::MAX.to_be_bytes());
    assert!(Formats::inspect_isobmff(&bad_isobmff).is_err());
    let mut bad_webp: Vec<u8> = b"RIFF".to_vec();
    bad_webp.extend_from_slice(&u32::MAX.to_le_bytes());
    bad_webp.extend_from_slice(b"WEBPVP8X");
    bad_webp.extend_from_slice(&10_u32.to_le_bytes());
    bad_webp.extend_from_slice(&[0x12, 0, 0, 0, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF]);
    assert!(Formats::decode_animation(&bad_webp, "webp").is_err());
    let seeds: [Vec<u8>; 3] = [build_synthetic_bigtiff(true), bad_isobmff, bad_webp];
    let mut seed: u64 = 0xCAFE_BABE_9876_5432;
    for round in 0..48_usize {
        let mut buf: Vec<u8> = seeds[round % seeds.len()].clone();
        let len: usize = (round * 13 + 5) % buf.len().max(1);
        buf.truncate(len);
        for _ in 0..5 {
            if !buf.is_empty() {
                let idx: usize = usize::from(w3_xorshift(&mut seed)) % buf.len();
                buf[idx] ^= w3_xorshift(&mut seed);
            }
        }
        let _: Result<BigTiffInfo, String> = Formats::inspect_bigtiff(&buf);
        let _: Result<IsobmffInfo, String> = Formats::inspect_isobmff(&buf);
        let _: Result<Vec<Rgba32FImage>, String> = Formats::decode_tiff_multipage(&buf);
        let _: Result<Vec<AnimationFrame>, String> = Formats::decode_animation(&buf, "webp");
        let _: Option<String> = Formats::extract_xmp(&buf);
    }
}
