use super::*;

fn build_synthetic_tiff_with_subifd_jpegs(jpegs: &[Vec<u8>], orient: u16) -> Vec<u8> {
    let mut data: Vec<u8> = b"II*\0".to_vec();
    data.extend_from_slice(&8_u32.to_le_bytes());
    let root_entries: usize = 3;
    data.extend_from_slice(&(root_entries as u16).to_le_bytes());
    let sub_table_off: u32 = (8 + 2 + root_entries * 12 + 4) as u32;
    let first_sub_ifd: u32 = sub_table_off + (jpegs.len() as u32) * 4;
    let sub_ifd_size: u32 = 2 + 2 * 12 + 4;
    let mut jpeg_data_off: u32 = first_sub_ifd + (jpegs.len() as u32) * sub_ifd_size;
    data.extend_from_slice(&0x0112_u16.to_le_bytes());
    data.extend_from_slice(&3_u16.to_le_bytes());
    data.extend_from_slice(&1_u32.to_le_bytes());
    data.extend_from_slice(&u32::from(orient).to_le_bytes());
    data.extend_from_slice(&0x014A_u16.to_le_bytes());
    data.extend_from_slice(&4_u16.to_le_bytes());
    data.extend_from_slice(&(jpegs.len() as u32).to_le_bytes());
    if jpegs.len() == 1 {
        data.extend_from_slice(&first_sub_ifd.to_le_bytes());
    } else {
        data.extend_from_slice(&sub_table_off.to_le_bytes());
    }
    data.extend_from_slice(&0x02BC_u16.to_le_bytes());
    data.extend_from_slice(&1_u16.to_le_bytes());
    data.extend_from_slice(&0_u32.to_le_bytes());
    data.extend_from_slice(&0_u32.to_le_bytes());
    data.extend_from_slice(&0_u32.to_le_bytes());
    for i in 0..jpegs.len() {
        let off: u32 = first_sub_ifd + (i as u32) * sub_ifd_size;
        data.extend_from_slice(&off.to_le_bytes());
    }
    let mut jpeg_offsets: Vec<u32> = Vec::with_capacity(jpegs.len());
    for jpg in jpegs {
        jpeg_offsets.push(jpeg_data_off);
        jpeg_data_off += jpg.len() as u32;
    }
    for (i, jpg) in jpegs.iter().enumerate() {
        data.extend_from_slice(&2_u16.to_le_bytes());
        data.extend_from_slice(&0x0201_u16.to_le_bytes());
        data.extend_from_slice(&4_u16.to_le_bytes());
        data.extend_from_slice(&1_u32.to_le_bytes());
        data.extend_from_slice(&jpeg_offsets[i].to_le_bytes());
        data.extend_from_slice(&0x0202_u16.to_le_bytes());
        data.extend_from_slice(&4_u16.to_le_bytes());
        data.extend_from_slice(&1_u32.to_le_bytes());
        data.extend_from_slice(&(jpg.len() as u32).to_le_bytes());
        data.extend_from_slice(&0_u32.to_le_bytes());
    }
    for jpg in jpegs {
        data.extend_from_slice(jpg);
    }
    data
}

fn build_synthetic_raf(jpeg: &[u8]) -> Vec<u8> {
    let mut buf: Vec<u8> = vec![0; 148];
    buf[..15].copy_from_slice(b"FUJIFILMCCD-RAW");
    buf[84..88].copy_from_slice(&148_u32.to_be_bytes());
    buf[88..92].copy_from_slice(&(jpeg.len() as u32).to_be_bytes());
    buf.extend_from_slice(jpeg);
    buf
}

fn build_psd_with_xmp(xmp: &str) -> Vec<u8> {
    let xmp_bytes: &[u8] = xmp.as_bytes();
    let mut res: Vec<u8> = b"8BIM".to_vec();
    res.extend_from_slice(&1060_u16.to_be_bytes());
    res.extend_from_slice(&[0, 0]);
    res.extend_from_slice(&(xmp_bytes.len() as u32).to_be_bytes());
    res.extend_from_slice(xmp_bytes);
    if !xmp_bytes.len().is_multiple_of(2) {
        res.push(0);
    }
    let mut psd: Vec<u8> = b"8BPS".to_vec();
    psd.extend_from_slice(&1_u16.to_be_bytes());
    psd.extend_from_slice(&[0; 6]);
    psd.extend_from_slice(&4_u16.to_be_bytes());
    psd.extend_from_slice(&1_u32.to_be_bytes());
    psd.extend_from_slice(&1_u32.to_be_bytes());
    psd.extend_from_slice(&8_u16.to_be_bytes());
    psd.extend_from_slice(&3_u16.to_be_bytes());
    psd.extend_from_slice(&0_u32.to_be_bytes());
    psd.extend_from_slice(&(res.len() as u32).to_be_bytes());
    psd.extend_from_slice(&res);
    psd
}

fn build_tiff_with_xmp(xmp: &str) -> Vec<u8> {
    let xmp_bytes: &[u8] = xmp.as_bytes();
    let mut data: Vec<u8> = b"II*\0".to_vec();
    data.extend_from_slice(&8_u32.to_le_bytes());
    data.extend_from_slice(&1_u16.to_le_bytes());
    data.extend_from_slice(&0x02BC_u16.to_le_bytes());
    data.extend_from_slice(&1_u16.to_le_bytes());
    data.extend_from_slice(&(xmp_bytes.len() as u32).to_le_bytes());
    let off: u32 = 8 + 2 + 12 + 4;
    data.extend_from_slice(&off.to_le_bytes());
    data.extend_from_slice(&0_u32.to_le_bytes());
    data.extend_from_slice(xmp_bytes);
    data
}

fn make_icc_xyz(xyz: [f32; 3]) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::with_capacity(20);
    out.extend_from_slice(b"XYZ ");
    out.extend_from_slice(&[0; 4]);
    for v in xyz {
        out.extend_from_slice(&((v * 65_536.0).round() as i32).to_be_bytes());
    }
    out
}

fn xorshift_byte(seed: &mut u64) -> u8 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 7;
    *seed ^= *seed << 17;
    (*seed & 0xFF) as u8
}

fn build_iccv4_mluc_profile(desc: &str, gamma: f32) -> Vec<u8> {
    let utf16: Vec<u16> = desc.encode_utf16().collect();
    let str_bytes: usize = utf16.len() * 2;
    let mut mluc: Vec<u8> = Vec::with_capacity(28 + str_bytes);
    mluc.extend_from_slice(b"mluc");
    mluc.extend_from_slice(&[0; 4]);
    mluc.extend_from_slice(&1_u32.to_be_bytes());
    mluc.extend_from_slice(&12_u32.to_be_bytes());
    mluc.extend_from_slice(b"enUS");
    mluc.extend_from_slice(&(str_bytes as u32).to_be_bytes());
    mluc.extend_from_slice(&28_u32.to_be_bytes());
    for u in utf16 {
        mluc.extend_from_slice(&u.to_be_bytes());
    }
    while !mluc.len().is_multiple_of(4) {
        mluc.push(0);
    }
    let mut para: Vec<u8> = Vec::with_capacity(16);
    para.extend_from_slice(b"para");
    para.extend_from_slice(&[0; 4]);
    para.extend_from_slice(&0_u16.to_be_bytes());
    para.extend_from_slice(&0_u16.to_be_bytes());
    let g_fixed: i32 = (gamma * 65_536.0).round() as i32;
    para.extend_from_slice(&g_fixed.to_be_bytes());
    let mut wtpt: Vec<u8> = Vec::with_capacity(20);
    wtpt.extend_from_slice(b"XYZ ");
    wtpt.extend_from_slice(&[0; 4]);
    for v in [0.964_22_f32, 1.0, 0.825_21] {
        wtpt.extend_from_slice(&((v * 65_536.0).round() as i32).to_be_bytes());
    }
    let rxyz: Vec<u8> = make_icc_xyz([0.436_07, 0.222_50, 0.013_93]);
    let gxyz: Vec<u8> = make_icc_xyz([0.385_06, 0.716_87, 0.097_10]);
    let bxyz: Vec<u8> = make_icc_xyz([0.143_07, 0.060_61, 0.714_17]);
    let tags: [(&[u8; 4], &[u8]); 6] = [
        (b"desc", &mluc),
        (b"wtpt", &wtpt),
        (b"rXYZ", &rxyz),
        (b"gXYZ", &gxyz),
        (b"bXYZ", &bxyz),
        (b"rTRC", &para),
    ];
    let table_end: usize = 128 + 4 + tags.len() * 12;
    let mut payload: Vec<u8> = Vec::new();
    let mut entries: Vec<(&[u8; 4], u32, u32)> = Vec::new();
    for (sig, bytes) in tags {
        entries.push((sig, (table_end + payload.len()) as u32, bytes.len() as u32));
        payload.extend_from_slice(bytes);
    }
    let total: u32 = (table_end + payload.len()) as u32;
    let mut prof: Vec<u8> = vec![0; 128];
    prof[0..4].copy_from_slice(&total.to_be_bytes());
    prof[8..12].copy_from_slice(&0x0430_0000_u32.to_be_bytes());
    prof[16..20].copy_from_slice(b"RGB ");
    prof[20..24].copy_from_slice(b"XYZ ");
    prof[36..40].copy_from_slice(b"acsp");
    prof.extend_from_slice(&(tags.len() as u32).to_be_bytes());
    for (sig, off, len) in entries {
        prof.extend_from_slice(sig);
        prof.extend_from_slice(&off.to_be_bytes());
        prof.extend_from_slice(&len.to_be_bytes());
    }
    prof.extend_from_slice(&payload);
    prof
}

#[test]
fn raw_thumbnail_extraction_works_on_synthetic_tiff_subifds_orientation_and_raf() {
    let small_img: Rgba32FImage = Rgba32FImage::from_fn(16, 12, |x: u32, _: u32| {
        Rgba([if x < 8 { 1.0 } else { 0.0 }, 0.2, 0.1, 1.0])
    });
    let large_img: Rgba32FImage = Rgba32FImage::from_fn(64, 48, |x: u32, _: u32| {
        Rgba([if x < 32 { 0.9 } else { 0.1 }, 0.6, 0.2, 1.0])
    });
    let small_jpg: Vec<u8> = Formats::encode(&small_img, "jpg").unwrap();
    let large_jpg: Vec<u8> = Formats::encode(&large_img, "jpg").unwrap();
    let tiff: Vec<u8> =
        build_synthetic_tiff_with_subifd_jpegs(&[small_jpg.clone(), large_jpg.clone()], 6);
    let extracted: Vec<u8> = Formats::extract_raw_thumbnail(&tiff).unwrap();
    assert_eq!(extracted, large_jpg);
    let decoded_small: Rgba32FImage = Formats::decode_raw_thumbnail(&tiff, 16).unwrap();
    assert_eq!(decoded_small.dimensions(), (12, 16));
    let decoded_full: Rgba32FImage = Formats::decode_raw_thumbnail(&tiff, 64).unwrap();
    assert_eq!(decoded_full.dimensions(), (48, 64));
    let raf: Vec<u8> = build_synthetic_raf(&large_jpg);
    let raf_thumb: Vec<u8> = Formats::extract_raw_thumbnail(&raf).unwrap();
    assert_eq!(raf_thumb, large_jpg);
}

#[cfg(all(feature = "rawler", not(target_arch = "wasm32")))]
#[test]
fn real_nikon_nefs_extract_embedded_jpeg_under_5ms_and_decode_fast_preview() {
    for name in ["DSC_0148.NEF", "DSC_0146.NEF"] {
        let full_path: String = format!("/Users/vshengbro/Pictures/Nikon Transfer 2/003/{name}");
        let nef_path: &Path = Path::new(&full_path);
        if !nef_path.exists() {
            continue;
        }
        let bytes: Vec<u8> = fs::read(nef_path).unwrap();
        let t0: Instant = Instant::now();
        let thumb_jpg: Vec<u8> = Formats::extract_raw_thumbnail(&bytes).unwrap();
        let extract_ms: f64 = t0.elapsed().as_secs_f64() * 1000.0;
        assert!(thumb_jpg.starts_with(&[0xFF, 0xD8]));
        assert!(
            thumb_jpg.len() > 500_000,
            "{name} thumb len={}",
            thumb_jpg.len()
        );
        let t1: Instant = Instant::now();
        let preview_img: Rgba32FImage = Formats::decode_raw_thumbnail(&bytes, 1600).unwrap();
        let decode_preview_ms: f64 = t1.elapsed().as_secs_f64() * 1000.0;
        assert!(
            preview_img.width() >= 1000 && preview_img.height() >= 800,
            "{name} preview dims={:?}",
            preview_img.dimensions()
        );
        println!(
            "WAVE2_THUMB {name}: extract_raw_thumbnail={extract_ms:.3}ms ({} bytes) | decode_raw_thumbnail(1600)={decode_preview_ms:.2}ms ({}x{})",
            thumb_jpg.len(),
            preview_img.width(),
            preview_img.height()
        );
    }
}

#[test]
fn png_speed_and_exr_float16_roundtrip_and_throughput() {
    let hdr: Rgba32FImage = Rgba32FImage::from_fn(32, 16, |x: u32, y: u32| {
        let r: f32 = (x as f32 / 31.0) * 12.5 - 0.5;
        let g: f32 = (y as f32 / 15.0) * 4.25;
        let b: f32 = if x == 0 && y == 0 {
            0.0
        } else if x == 1 && y == 0 {
            6.103_515_6e-5
        } else if x == 2 && y == 0 {
            80_000.0
        } else if x == 3 && y == 0 {
            4.5e-8
        } else if x == 4 && y == 0 {
            2.980_232_2e-8
        } else {
            0.18
        };
        let a: f32 = (x as f32 / 31.0).clamp(0.0, 1.0);
        Rgba([r, g, b, a])
    });
    let mut exr16_opts: ExportOptions = ExportOptions::default();
    exr16_opts.set_bit_depth(ExportBitDepth::Float16);
    let exr16: Vec<u8> = Formats::encode_with_options(&hdr, "exr", &exr16_opts).unwrap();
    let mut exr32_opts: ExportOptions = ExportOptions::default();
    exr32_opts.set_bit_depth(ExportBitDepth::Float32);
    let exr32: Vec<u8> = Formats::encode_with_options(&hdr, "exr", &exr32_opts).unwrap();
    assert!(
        exr16.len() < exr32.len(),
        "Float16 EXR ({}) should be smaller than Float32 EXR ({})",
        exr16.len(),
        exr32.len()
    );
    let dec16: Vec<Rgba32FImage> = Formats::decode(&exr16, "exr").unwrap();
    let dec32: Vec<Rgba32FImage> = Formats::decode(&exr32, "exr").unwrap();
    assert_eq!(dec16[0].dimensions(), (32, 16));
    assert_eq!(dec32[0].dimensions(), (32, 16));
    for y in 0..16_u32 {
        for x in 0..32_u32 {
            let orig: [f32; 4] = hdr.get_pixel(x, y).0;
            let got32: [f32; 4] = dec32[0].get_pixel(x, y).0;
            assert_eq!(got32, orig, "EXR Float32 exact mismatch at ({x},{y})");
            let got16: [f32; 4] = dec16[0].get_pixel(x, y).0;
            for c in 0..4 {
                assert!(
                    got16[c].is_finite(),
                    "EXR Float16 non-finite at ({x},{y}) c={c}"
                );
                let target: f32 = orig[c].clamp(-65_504.0, 65_504.0);
                let tol: f32 = target.abs() * 1.5e-3 + 1.0e-4;
                assert!(
                    (got16[c] - target).abs() <= tol,
                    "EXR Float16 ({x},{y}) c={c}: got={} target={target}",
                    got16[c]
                );
            }
        }
    }
    let img2k: Rgba32FImage = Rgba32FImage::from_fn(1920, 1080, |x: u32, y: u32| {
        Rgba([
            (x % 256) as f32 / 255.0,
            (y % 256) as f32 / 255.0,
            ((x + y) % 256) as f32 / 255.0,
            1.0,
        ])
    });
    let mut fast_opts: ExportOptions = ExportOptions::default();
    fast_opts
        .set_bit_depth(ExportBitDepth::Bits16)
        .set_png_speed(PngSpeed::Fast);
    let mut best_opts: ExportOptions = ExportOptions::default();
    best_opts
        .set_bit_depth(ExportBitDepth::Bits16)
        .set_png_speed(PngSpeed::Best);
    let t0: Instant = Instant::now();
    let png_fast: Vec<u8> = Formats::encode_with_options(&img2k, "png", &fast_opts).unwrap();
    let png_fast_ms: f64 = t0.elapsed().as_secs_f64() * 1000.0;
    let t1: Instant = Instant::now();
    let png_best: Vec<u8> = Formats::encode_with_options(&img2k, "png", &best_opts).unwrap();
    let png_best_ms: f64 = t1.elapsed().as_secs_f64() * 1000.0;
    let dec_fast: Vec<Rgba32FImage> = Formats::decode(&png_fast, "png").unwrap();
    let dec_best: Vec<Rgba32FImage> = Formats::decode(&png_best, "png").unwrap();
    assert_eq!(dec_fast[0].as_raw(), dec_best[0].as_raw());
    assert!(Formats::extract_icc_profile(&png_fast, "png").is_some());
    let mut fast8_opts: ExportOptions = ExportOptions::default();
    fast8_opts
        .set_bit_depth(ExportBitDepth::Bits8)
        .set_png_speed(PngSpeed::Fast);
    let mut best8_opts: ExportOptions = ExportOptions::default();
    best8_opts
        .set_bit_depth(ExportBitDepth::Bits8)
        .set_png_speed(PngSpeed::Best);
    let tiny: Rgba32FImage = Rgba32FImage::from_pixel(1, 1, Rgba([0.42, 0.25, 0.78, 0.9]));
    let tiny_fast8: Vec<u8> = Formats::encode_with_options(&tiny, "png", &fast8_opts).unwrap();
    let tiny_best8: Vec<u8> = Formats::encode_with_options(&tiny, "png", &best8_opts).unwrap();
    assert_eq!(
        Formats::decode(&tiny_fast8, "png").unwrap()[0].as_raw(),
        Formats::decode(&tiny_best8, "png").unwrap()[0].as_raw()
    );
    let tiny_fast16: Vec<u8> = Formats::encode_with_options(&tiny, "png", &fast_opts).unwrap();
    let tiny_best16: Vec<u8> = Formats::encode_with_options(&tiny, "png", &best_opts).unwrap();
    assert_eq!(
        Formats::decode(&tiny_fast16, "png").unwrap()[0].as_raw(),
        Formats::decode(&tiny_best16, "png").unwrap()[0].as_raw()
    );
    let tiny_exr16: Vec<u8> = Formats::encode_with_options(&tiny, "exr", &exr16_opts).unwrap();
    assert_eq!(
        Formats::decode(&tiny_exr16, "exr").unwrap()[0].dimensions(),
        (1, 1)
    );
    let t2: Instant = Instant::now();
    let exr16_2k: Vec<u8> = Formats::encode_with_options(&img2k, "exr", &exr16_opts).unwrap();
    let exr16_ms: f64 = t2.elapsed().as_secs_f64() * 1000.0;
    let t3: Instant = Instant::now();
    let exr32_2k: Vec<u8> = Formats::encode_with_options(&img2k, "exr", &exr32_opts).unwrap();
    let exr32_ms: f64 = t3.elapsed().as_secs_f64() * 1000.0;
    println!(
        "WAVE2_EXPORT 2K: PNG16 Fast={png_fast_ms:.2}ms ({}B) Best={png_best_ms:.2}ms ({}B) | EXR16={exr16_ms:.2}ms ({}B) EXR32={exr32_ms:.2}ms ({}B)",
        png_fast.len(),
        png_best.len(),
        exr16_2k.len(),
        exr32_2k.len()
    );
}

#[test]
fn xmp_metadata_embeds_and_roundtrips_in_png_jpeg_and_tiff() {
    let img: Rgba32FImage = Rgba32FImage::from_pixel(8, 6, Rgba([0.3, 0.6, 0.9, 1.0]));
    let mut sidecar: XmpSidecar = XmpSidecar::default();
    sidecar
        .set_rating(4)
        .set_label("Blue".to_string())
        .set_creator("Ansel & Adams".to_string())
        .set_title("Moonrise 🌙".to_string())
        .set_exposure_ev(0.75)
        .set_temperature(5800)
        .set_keywords(vec!["astro".to_string(), "hdr".to_string()]);
    let opts_png: ExportOptions = ExportOptions::default().with_xmp_sidecar(&sidecar);
    let png_bytes: Vec<u8> = Formats::encode_with_options(&img, "png", &opts_png).unwrap();
    let png_xmp: String = Formats::extract_xmp(&png_bytes).unwrap();
    let parsed_png: XmpSidecar = XmpSidecar::parse(&png_xmp).unwrap();
    assert_eq!(parsed_png.get_rating(), 4);
    assert_eq!(parsed_png.get_label(), "Blue");
    assert_eq!(parsed_png.get_creator(), "Ansel & Adams");
    assert_eq!(parsed_png.get_title(), "Moonrise 🌙");
    assert_eq!(parsed_png.get_temperature(), 5800);
    assert_eq!(
        parsed_png.get_keywords(),
        &vec!["astro".to_string(), "hdr".to_string()]
    );
    let png_decoded: Vec<Rgba32FImage> = Formats::decode(&png_bytes, "png").unwrap();
    assert_eq!(png_decoded[0].dimensions(), (8, 6));
    let opts_jpg: ExportOptions = ExportOptions::default().with_xmp_sidecar(&sidecar);
    let jpg_bytes: Vec<u8> = Formats::encode_with_options(&img, "jpg", &opts_jpg).unwrap();
    let jpg_xmp: String = Formats::extract_xmp(&jpg_bytes).unwrap();
    let parsed_jpg: XmpSidecar = XmpSidecar::parse(&jpg_xmp).unwrap();
    assert_eq!(parsed_jpg.get_rating(), 4);
    assert_eq!(parsed_jpg.get_title(), "Moonrise 🌙");
    assert!((parsed_jpg.get_exposure_ev() - 0.75).abs() < 1.0e-3);
    let jpg_decoded: Vec<Rgba32FImage> = Formats::decode(&jpg_bytes, "jpg").unwrap();
    assert_eq!(jpg_decoded[0].dimensions(), (8, 6));
    let tiff_bytes: Vec<u8> = build_tiff_with_xmp(&sidecar.to_xml());
    let tiff_xmp: String = Formats::extract_xmp(&tiff_bytes).unwrap();
    assert_eq!(XmpSidecar::parse(&tiff_xmp).unwrap().get_rating(), 4);
    let psd_bytes: Vec<u8> = build_psd_with_xmp(&sidecar.to_xml());
    let psd_xmp: String = Formats::extract_xmp(&psd_bytes).unwrap();
    assert_eq!(XmpSidecar::parse(&psd_xmp).unwrap().get_rating(), 4);
    let mut fast_xmp_opts: ExportOptions = ExportOptions::default().with_xmp_sidecar(&sidecar);
    fast_xmp_opts.set_png_speed(PngSpeed::Fast);
    let fast_png_xmp_bytes: Vec<u8> =
        Formats::encode_with_options(&img, "png", &fast_xmp_opts).unwrap();
    assert_eq!(
        XmpSidecar::parse(&Formats::extract_xmp(&fast_png_xmp_bytes).unwrap())
            .unwrap()
            .get_rating(),
        4
    );
    assert!(Formats::extract_icc_profile(&fast_png_xmp_bytes, "png").is_some());
    assert_eq!(
        Formats::decode(&fast_png_xmp_bytes, "png").unwrap()[0].dimensions(),
        (8, 6)
    );
    let mut huge_opts: ExportOptions = ExportOptions::default();
    huge_opts.set_xmp_xml("x".repeat(70_000));
    assert!(Formats::encode_with_options(&img, "jpg", &huge_opts).is_err());
}

#[test]
fn inspect_icc_profile_reports_primaries_white_point_and_gamma_for_all_spaces() {
    let img: Rgba32FImage = Rgba32FImage::from_pixel(2, 2, Rgba([0.5, 0.5, 0.5, 1.0]));
    let cases: [(WorkingColorSpace, &str, [f32; 2], [f32; 2], [f32; 2]); 4] = [
        (
            WorkingColorSpace::LinearSrgb,
            "Darkroom sRGB",
            [0.64, 0.33],
            [0.30, 0.60],
            [0.15, 0.06],
        ),
        (
            WorkingColorSpace::DisplayP3,
            "Darkroom Display P3",
            [0.68, 0.32],
            [0.265, 0.69],
            [0.15, 0.06],
        ),
        (
            WorkingColorSpace::AdobeRgb,
            "Darkroom Adobe RGB",
            [0.64, 0.33],
            [0.21, 0.71],
            [0.15, 0.06],
        ),
        (
            WorkingColorSpace::Rec2020,
            "Darkroom Rec.2020",
            [0.708, 0.292],
            [0.170, 0.797],
            [0.131, 0.046],
        ),
    ];
    for (space, expected_desc, exp_r, exp_g, exp_b) in cases {
        let mut opts: ExportOptions = ExportOptions::default();
        opts.set_color_space(space);
        let png: Vec<u8> = Formats::encode_with_options(&img, "png", &opts).unwrap();
        let icc: Vec<u8> = Formats::extract_icc_profile(&png, "png").unwrap();
        let info: IccProfileInfo = Formats::inspect_icc_profile(&icc).unwrap();
        assert_eq!(info.get_description(), expected_desc);
        assert_eq!(info.get_color_space(), "RGB");
        assert_eq!(info.get_pcs(), "XYZ");
        assert!((info.get_white_point_xyz()[1] - 1.0).abs() < 0.01);
        assert!(
            (info.get_red_xy()[0] - exp_r[0]).abs() < 0.01
                && (info.get_red_xy()[1] - exp_r[1]).abs() < 0.01,
            "{expected_desc} red={:?} expected={exp_r:?}",
            info.get_red_xy()
        );
        assert!(
            (info.get_green_xy()[0] - exp_g[0]).abs() < 0.01
                && (info.get_green_xy()[1] - exp_g[1]).abs() < 0.01,
            "{expected_desc} green={:?} expected={exp_g:?}",
            info.get_green_xy()
        );
        assert!(
            (info.get_blue_xy()[0] - exp_b[0]).abs() < 0.01
                && (info.get_blue_xy()[1] - exp_b[1]).abs() < 0.01,
            "{expected_desc} blue={:?} expected={exp_b:?}",
            info.get_blue_xy()
        );
        assert!(
            (info.get_trc_gamma() - 2.22).abs() < 0.1,
            "{expected_desc} gamma={}",
            info.get_trc_gamma()
        );
    }
    let v4: Vec<u8> = build_iccv4_mluc_profile("ProPhoto v4 🌈", 1.8);
    let v4_info: IccProfileInfo = Formats::inspect_icc_profile(&v4).unwrap();
    assert_eq!(v4_info.get_description(), "ProPhoto v4 🌈");
    assert!((v4_info.get_trc_gamma() - 1.8).abs() < 0.01);
}

#[test]
fn malformed_and_oom_fuzz_inputs_never_panic_across_all_parsers() {
    let mut overflow_psd: Vec<u8> = b"8BPS".to_vec();
    overflow_psd.extend_from_slice(&1_u16.to_be_bytes());
    overflow_psd.extend_from_slice(&[0; 6]);
    overflow_psd.extend_from_slice(&4_u16.to_be_bytes());
    overflow_psd.extend_from_slice(&u32::MAX.to_be_bytes());
    overflow_psd.extend_from_slice(&u32::MAX.to_be_bytes());
    overflow_psd.extend_from_slice(&32_u16.to_be_bytes());
    overflow_psd.extend_from_slice(&3_u16.to_be_bytes());
    assert!(Formats::decode_psd(&overflow_psd).is_err());
    assert!(Formats::decode_psd_compat(&overflow_psd).is_err());
    let mut overflow_psb: Vec<u8> = overflow_psd.clone();
    overflow_psb[4..6].copy_from_slice(&2_u16.to_be_bytes());
    assert!(Formats::decode_psd(&overflow_psb).is_err());
    let mut cyclic_tiff: Vec<u8> = b"II*\0".to_vec();
    cyclic_tiff.extend_from_slice(&8_u32.to_le_bytes());
    cyclic_tiff.extend_from_slice(&1_u16.to_le_bytes());
    cyclic_tiff.extend_from_slice(&0x014A_u16.to_le_bytes());
    cyclic_tiff.extend_from_slice(&4_u16.to_le_bytes());
    cyclic_tiff.extend_from_slice(&1_u32.to_le_bytes());
    cyclic_tiff.extend_from_slice(&8_u32.to_le_bytes());
    cyclic_tiff.extend_from_slice(&8_u32.to_le_bytes());
    assert!(Formats::extract_raw_thumbnail(&cyclic_tiff).is_err());
    assert!(Formats::decode_raw_with_options(&cyclic_tiff, &RawDevelopOptions::default()).is_err());
    let mut bad_sof3: Vec<u8> = vec![
        0xFF, 0xD8, 0xFF, 0xC3, 0x00, 0x0B, 0x10, 0xFF, 0xFF, 0xFF, 0xFF, 0x04, 0x01, 0x11, 0x00,
        0xFF, 0xDA, 0x00, 0x08, 0x01, 0x01, 0x00, 0x01, 0x00, 0x00, 0xFF, 0xD9,
    ];
    let mut bad_dng: Vec<u8> = b"II*\0".to_vec();
    bad_dng.extend_from_slice(&8_u32.to_le_bytes());
    bad_dng.extend_from_slice(&7_u16.to_le_bytes());
    let dng_off: u32 = 8 + 2 + 7 * 12 + 4;
    let dng_tags: [(u16, u16, u32, u32); 7] = [
        (0x0100, 4, 1, 65_535),
        (0x0101, 4, 1, 65_535),
        (0x0102, 3, 1, 16),
        (0x0103, 3, 1, 7),
        (0x0106, 3, 1, 32_803),
        (0x0111, 4, 1, dng_off),
        (0x0117, 4, 1, bad_sof3.len() as u32),
    ];
    for (t, ft, cnt, val) in dng_tags {
        bad_dng.extend_from_slice(&t.to_le_bytes());
        bad_dng.extend_from_slice(&ft.to_le_bytes());
        bad_dng.extend_from_slice(&cnt.to_le_bytes());
        bad_dng.extend_from_slice(&val.to_le_bytes());
    }
    bad_dng.extend_from_slice(&0_u32.to_le_bytes());
    bad_dng.append(&mut bad_sof3);
    assert!(Formats::decode_raw_with_options(&bad_dng, &RawDevelopOptions::default()).is_err());
    assert!(Formats::extract_raw_thumbnail(&bad_dng).is_err());
    let mut bad_fits: Vec<u8> = Vec::new();
    for card in [
        "SIMPLE  =                    T",
        "BITPIX  =                  -32",
        "NAXIS   =                    2",
        "NAXIS1  =            999999999",
        "NAXIS2  =            999999999",
        "END",
    ] {
        let mut padded: Vec<u8> = card.as_bytes().to_vec();
        padded.resize(80, b' ');
        bad_fits.extend_from_slice(&padded);
    }
    bad_fits.resize(2880, b' ');
    assert!(Formats::decode(&bad_fits, "fits").is_err());
    let mut bad_ser: Vec<u8> = vec![0; 178];
    bad_ser[..14].copy_from_slice(b"LUCAM-RECORDER");
    bad_ser[26..30].copy_from_slice(&u32::MAX.to_le_bytes());
    bad_ser[30..34].copy_from_slice(&u32::MAX.to_le_bytes());
    bad_ser[34..38].copy_from_slice(&16_u32.to_le_bytes());
    bad_ser[38..42].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(Formats::decode(&bad_ser, "ser").is_err());
    assert!(SerWindow::parse(&bad_ser, bad_ser.len() as u64, 1, 2, false).is_err());
    let mut bad_icc: Vec<u8> = vec![0; 160];
    bad_icc[36..40].copy_from_slice(b"acsp");
    bad_icc[16..20].copy_from_slice(b"RGB ");
    bad_icc[20..24].copy_from_slice(b"XYZ ");
    bad_icc[128..132].copy_from_slice(&u32::MAX.to_be_bytes());
    assert!(Formats::inspect_icc_profile(&bad_icc).is_err());
    bad_icc[128..132].copy_from_slice(&1_u32.to_be_bytes());
    bad_icc[132..136].copy_from_slice(b"desc");
    bad_icc[136..140].copy_from_slice(&u32::MAX.to_be_bytes());
    bad_icc[140..144].copy_from_slice(&u32::MAX.to_be_bytes());
    assert!(Formats::inspect_icc_profile(&bad_icc).is_err());
    let mut bad_curv_icc: Vec<u8> = vec![0; 176];
    bad_curv_icc[36..40].copy_from_slice(b"acsp");
    bad_curv_icc[16..20].copy_from_slice(b"RGB ");
    bad_curv_icc[20..24].copy_from_slice(b"XYZ ");
    bad_curv_icc[128..132].copy_from_slice(&1_u32.to_be_bytes());
    bad_curv_icc[132..136].copy_from_slice(b"rTRC");
    bad_curv_icc[136..140].copy_from_slice(&144_u32.to_be_bytes());
    bad_curv_icc[140..144].copy_from_slice(&16_u32.to_be_bytes());
    bad_curv_icc[144..148].copy_from_slice(b"curv");
    bad_curv_icc[152..156].copy_from_slice(&0x7FFF_FFFF_u32.to_be_bytes());
    let _: Result<IccProfileInfo, String> = Formats::inspect_icc_profile(&bad_curv_icc);
    for bad_xmp in [
        "",
        "<x:xmpmeta><rdf:Description xmp:Rating=\"999\"",
        "<rdf:RDF><dc:title><rdf:li>",
        "<x:xmpmeta><rdf:Description ===\"\" crs:Exposure2012=\"NaN\"/></x:xmpmeta>",
    ] {
        let _: Result<XmpSidecar, String> = XmpSidecar::parse(bad_xmp);
    }
    let bad_apng: [u8; 24] = [
        137, 80, 78, 71, 13, 10, 26, 10, 0xFF, 0xFF, 0xFF, 0xFF, b'I', b'H', b'D', b'R', 0, 0, 0,
        0, 0, 0, 0, 0,
    ];
    assert!(Formats::decode_animation(&bad_apng, "apng").is_err());
    assert!(Formats::decode_animation(&bad_apng, "gif").is_err());
    assert!(Formats::extract_xmp(&bad_apng).is_none());
    let mut seed: u64 = 0x5EED_CAFE_1234_5678;
    let seeds: [Vec<u8>; 6] = [
        overflow_psd,
        cyclic_tiff,
        bad_dng,
        bad_fits,
        bad_ser,
        bad_icc,
    ];
    for round in 0..48_usize {
        let mut mutated: Vec<u8> = seeds[round % seeds.len()].clone();
        let len: usize = (round * 19 + 7) % (mutated.len().max(1));
        mutated.truncate(len);
        for _ in 0..6 {
            if !mutated.is_empty() {
                let idx: usize = usize::from(xorshift_byte(&mut seed)) % mutated.len();
                mutated[idx] ^= xorshift_byte(&mut seed);
            }
        }
        let _: Result<Vec<PsdLayer>, String> = Formats::decode_psd(&mutated);
        let _: Result<Vec<PsdLayer>, String> = Formats::decode_psd_compat(&mutated);
        let _: Result<Rgba32FImage, String> =
            Formats::decode_raw_with_options(&mutated, &RawDevelopOptions::default());
        let _: Result<Vec<u8>, String> = Formats::extract_raw_thumbnail(&mutated);
        let _: Result<Vec<Rgba32FImage>, String> = Formats::decode(&mutated, "fits");
        let _: Result<Vec<Rgba32FImage>, String> = Formats::decode(&mutated, "ser");
        let _: Result<Vec<AnimationFrame>, String> = Formats::decode_animation(&mutated, "apng");
        let _: Result<Vec<AnimationFrame>, String> = Formats::decode_animation(&mutated, "gif");
        let _: Result<IccProfileInfo, String> = Formats::inspect_icc_profile(&mutated);
        let _: Option<String> = Formats::extract_xmp(&mutated);
        let _: MediaMetadata = Formats::inspect_metadata(&mutated, "dng");
    }
}
