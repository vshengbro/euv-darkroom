use super::*;

fn build_synthetic_bayer_dng(width: u32, height: u32, samples: &[u16]) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    out.extend_from_slice(b"II");
    out.extend_from_slice(&42_u16.to_le_bytes());
    out.extend_from_slice(&8_u32.to_le_bytes());
    let num_entries: u16 = 13;
    let ifd_size: usize = 2 + usize::from(num_entries) * 12 + 4;
    let ext_start: usize = 8 + ifd_size;
    let dng_ver: [u8; 4] = [1, 4, 0, 0];
    let cfa_dim: [u8; 4] = [2, 0, 2, 0];
    let cfa_pat: [u8; 4] = [0, 1, 1, 2];
    let black_val: u32 = 0;
    let white_val: u32 = 65_535;
    let strip_bytes: usize = samples.len() * 2;
    let strip_off: u32 = ext_start as u32;
    out.extend_from_slice(&num_entries.to_le_bytes());
    let push_entry = |buf: &mut Vec<u8>, tag: u16, ftype: u16, count: u32, val: [u8; 4]| {
        buf.extend_from_slice(&tag.to_le_bytes());
        buf.extend_from_slice(&ftype.to_le_bytes());
        buf.extend_from_slice(&count.to_le_bytes());
        buf.extend_from_slice(&val);
    };
    push_entry(&mut out, 0x0100, 4, 1, width.to_le_bytes());
    push_entry(&mut out, 0x0101, 4, 1, height.to_le_bytes());
    push_entry(&mut out, 0x0102, 3, 1, [16, 0, 0, 0]);
    push_entry(&mut out, 0x0103, 3, 1, [1, 0, 0, 0]);
    push_entry(&mut out, 0x0106, 3, 1, [0x23, 0x80, 0, 0]);
    push_entry(&mut out, 0x0111, 4, 1, strip_off.to_le_bytes());
    push_entry(&mut out, 0x0115, 3, 1, [1, 0, 0, 0]);
    push_entry(&mut out, 0x0116, 4, 1, height.to_le_bytes());
    push_entry(&mut out, 0x0117, 4, 1, (strip_bytes as u32).to_le_bytes());
    push_entry(&mut out, 0x828D, 3, 2, cfa_dim);
    push_entry(&mut out, 0x828E, 1, 4, cfa_pat);
    push_entry(&mut out, 0xC612, 1, 4, dng_ver);
    push_entry(&mut out, 0xC61D, 4, 1, white_val.to_le_bytes());
    let _unused_black: u32 = black_val;
    out.extend_from_slice(&0_u32.to_le_bytes());
    assert_eq!(out.len(), ext_start);
    for &sample in samples {
        out.extend_from_slice(&sample.to_le_bytes());
    }
    out
}

fn read_tiff_u16_le(bytes: &[u8], off: usize) -> u16 {
    u16::from_le_bytes([bytes[off], bytes[off + 1]])
}

fn read_tiff_u32_le(bytes: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([bytes[off], bytes[off + 1], bytes[off + 2], bytes[off + 3]])
}

fn parse_ifd0_tags_le(bytes: &[u8]) -> BTreeMap<u16, (u16, u32, usize)> {
    assert!(bytes.len() >= 8);
    assert_eq!(&bytes[0..2], b"II");
    assert_eq!(read_tiff_u16_le(bytes, 2), 42);
    let ifd_off: usize = read_tiff_u32_le(bytes, 4) as usize;
    let count: usize = usize::from(read_tiff_u16_le(bytes, ifd_off));
    let mut map: BTreeMap<u16, (u16, u32, usize)> = BTreeMap::new();
    for i in 0..count {
        let pos: usize = ifd_off + 2 + i * 12;
        let tag: u16 = read_tiff_u16_le(bytes, pos);
        let ftype: u16 = read_tiff_u16_le(bytes, pos + 2);
        let items: u32 = read_tiff_u32_le(bytes, pos + 4);
        let _: Option<(u16, u32, usize)> = map.insert(tag, (ftype, items, pos + 8));
    }
    map
}

fn next_prng(state: &mut u64) -> u64 {
    *state = state
        .wrapping_mul(6_364_136_223_846_793_005)
        .wrapping_add(1_442_695_040_888_963_407);
    *state
}

fn build_hdr_asymmetric_image(width: u32, height: u32) -> Rgba32FImage {
    let mut img: Rgba32FImage = Rgba32FImage::new(width, height);
    for y in 0..height {
        for x in 0..width {
            let fx: f32 = x as f32 / width.max(1) as f32;
            let fy: f32 = y as f32 / height.max(1) as f32;
            let r: f32 = if x == 0 && y == 0 {
                0.0
            } else if x == width - 1 && y == 0 {
                100.0
            } else if x == 0 && y == height - 1 {
                0.25
            } else if x == width - 1 && y == height - 1 {
                4.0
            } else {
                0.05 + fx * 3.5 + fy * 0.8
            };
            let g: f32 = if x == 0 && y == 0 {
                0.0
            } else if x == width - 1 && y == 0 {
                12.5
            } else {
                0.02 + fy * 2.5 + fx * 0.4
            };
            let b: f32 = if x == 0 && y == 0 {
                0.0
            } else if x == width - 1 && y == height - 1 {
                25.0
            } else {
                0.01 + (1.0 - fx) * 1.5 + fy * 1.2
            };
            img.put_pixel(x, y, Rgba([r, g, b, 1.0]));
        }
    }
    img
}

#[test]
fn fused_bayer_raw_demosaic_and_hot_pixel_suppression_match_oracle_and_clean_stuck_pixels() {
    let default_opts: RawDevelopOptions = RawDevelopOptions::default();
    assert!(!default_opts.get_hot_pixel_suppression());
    let w: u32 = 48;
    let h: u32 = 36;
    let tile: [usize; 4] = [0, 1, 1, 2];
    let mut clean: Vec<u16> = vec![0; (w * h) as usize];
    for y in 0..h as usize {
        for x in 0..w as usize {
            let ch: usize = tile[(y % 2) * 2 + (x % 2)];
            let val: f32 = if x < 24 {
                match ch {
                    0 => 0.22,
                    1 => 0.36,
                    _ => 0.18,
                }
            } else {
                match ch {
                    0 => 0.62,
                    1 => 0.54,
                    _ => 0.48,
                }
            };
            clean[y * w as usize + x] = (val * 65_535.0).round() as u16;
        }
    }
    let mut defected: Vec<u16> = clean.clone();
    defected[10 * w as usize + 10] = 65_535;
    defected[11 * w as usize + 15] = 65_535;
    defected[20 * w as usize + 34] = 0;
    defected[21 * w as usize + 39] = 0;
    let clean_dng: Vec<u8> = build_synthetic_bayer_dng(w, h, &clean);
    let defect_dng: Vec<u8> = build_synthetic_bayer_dng(w, h, &defected);
    let clean_ref: Rgba32FImage =
        Formats::decode_raw_with_options(&clean_dng, &RawDevelopOptions::default()).unwrap();
    let raw_unfiltered: Rgba32FImage =
        Formats::decode_raw_with_options(&defect_dng, &RawDevelopOptions::default()).unwrap();
    let mut hot_opts: RawDevelopOptions = RawDevelopOptions::default();
    hot_opts.set_hot_pixel_suppression(true);
    let filtered: Rgba32FImage = Formats::decode_raw_with_options(&defect_dng, &hot_opts).unwrap();
    let hot_px_unfilt: &Rgba<f32> = raw_unfiltered.get_pixel(10, 10);
    let hot_px_ref: &Rgba<f32> = clean_ref.get_pixel(10, 10);
    let hot_px_filt: &Rgba<f32> = filtered.get_pixel(10, 10);
    assert!((hot_px_unfilt[0] - hot_px_ref[0]).abs() > 0.5);
    assert!((hot_px_filt[0] - hot_px_ref[0]).abs() < 0.02);
    let dead_px_unfilt: &Rgba<f32> = raw_unfiltered.get_pixel(34, 20);
    let dead_px_ref: &Rgba<f32> = clean_ref.get_pixel(34, 20);
    let dead_px_filt: &Rgba<f32> = filtered.get_pixel(34, 20);
    assert!((dead_px_unfilt[0] - dead_px_ref[0]).abs() > 0.4);
    assert!((dead_px_filt[0] - dead_px_ref[0]).abs() < 0.02);
    let edge_ref: &Rgba<f32> = clean_ref.get_pixel(24, 18);
    let edge_filt: &Rgba<f32> = filtered.get_pixel(24, 18);
    for c in 0..3 {
        assert!((edge_ref[c] - edge_filt[c]).abs() < 1.0e-4);
    }
    let clean_with_hot: Rgba32FImage =
        Formats::decode_raw_with_options(&clean_dng, &hot_opts).unwrap();
    let mut max_clean_diff: f32 = 0.0;
    for (&a, &b) in clean_ref
        .as_raw()
        .iter()
        .zip(clean_with_hot.as_raw().iter())
    {
        max_clean_diff = max_clean_diff.max((a - b).abs());
    }
    assert!(max_clean_diff < 1.0e-4);
    for (ew, eh) in [(1_u32, 1_u32), (2, 2), (3, 3), (5, 5)] {
        let small: Vec<u16> = vec![32_000; (ew * eh) as usize];
        let sdng: Vec<u8> = build_synthetic_bayer_dng(ew, eh, &small);
        let simg: Rgba32FImage = Formats::decode_raw_with_options(&sdng, &hot_opts).unwrap();
        assert_eq!(simg.dimensions(), (ew, eh));
    }
}

#[cfg(all(feature = "rawler", not(target_arch = "wasm32")))]
#[test]
fn real_nikon_nefs_fused_45mp_demosaic_accuracy_and_speed_benchmark() {
    let paths: [&str; 2] = [
        "/Users/vshengbro/Pictures/Nikon Transfer 2/003/DSC_0148.NEF",
        "/Users/vshengbro/Pictures/Nikon Transfer 2/003/DSC_0146.NEF",
    ];
    for path_str in paths {
        let path: &Path = Path::new(path_str);
        if !path.exists() {
            continue;
        }
        let bytes: Vec<u8> = fs::read(path).unwrap();
        let t_fused0: Instant = Instant::now();
        let fused_full: Rgba32FImage =
            Formats::decode_raw_with_options(&bytes, &RawDevelopOptions::default()).unwrap();
        let fused_ms: f64 = t_fused0.elapsed().as_secs_f64() * 1000.0;
        let mut ppg_opts: RawDevelopOptions = RawDevelopOptions::default();
        ppg_opts.set_demosaic(DemosaicAlgorithm::Ppg);
        let t_ppg0: Instant = Instant::now();
        let ppg_ref: Rgba32FImage = Formats::decode_raw_with_options(&bytes, &ppg_opts).unwrap();
        let ppg_ms: f64 = t_ppg0.elapsed().as_secs_f64() * 1000.0;
        let mut half_opts: RawDevelopOptions = RawDevelopOptions::default();
        half_opts.set_half_size(true);
        let t_half0: Instant = Instant::now();
        let fused_half: Rgba32FImage =
            Formats::decode_raw_with_options(&bytes, &half_opts).unwrap();
        let half_ms: f64 = t_half0.elapsed().as_secs_f64() * 1000.0;
        let mut hot_opts: RawDevelopOptions = RawDevelopOptions::default();
        hot_opts.set_hot_pixel_suppression(true);
        let t_hot0: Instant = Instant::now();
        let fused_hot: Rgba32FImage = Formats::decode_raw_with_options(&bytes, &hot_opts).unwrap();
        let hot_ms: f64 = t_hot0.elapsed().as_secs_f64() * 1000.0;
        assert_eq!(fused_full.dimensions(), ppg_ref.dimensions());
        assert_eq!(fused_hot.dimensions(), ppg_ref.dimensions());
        assert_eq!(
            fused_half.dimensions(),
            (ppg_ref.width() / 2, ppg_ref.height() / 2)
        );
        let total_px: f64 = (ppg_ref.width() as f64) * (ppg_ref.height() as f64);
        let mut sum_fused: [f64; 3] = [0.0; 3];
        let mut sum_ppg: [f64; 3] = [0.0; 3];
        let mut sum_hot: [f64; 3] = [0.0; 3];
        let mut sum_abs: f64 = 0.0;
        let fused_raw: &[[f32; 4]] = fused_full.as_raw().as_chunks::<4>().0;
        let ppg_raw: &[[f32; 4]] = ppg_ref.as_raw().as_chunks::<4>().0;
        let hot_raw: &[[f32; 4]] = fused_hot.as_raw().as_chunks::<4>().0;
        for idx in (0..fused_raw.len()).step_by(4) {
            let fpx: [f32; 4] = fused_raw[idx];
            let ppx: [f32; 4] = ppg_raw[idx];
            let hpx: [f32; 4] = hot_raw[idx];
            for c in 0..3 {
                assert!(fpx[c].is_finite() && hpx[c].is_finite());
                sum_fused[c] += f64::from(fpx[c]);
                sum_ppg[c] += f64::from(ppx[c]);
                sum_hot[c] += f64::from(hpx[c]);
                sum_abs += f64::from((fpx[c] - ppx[c]).abs());
            }
        }
        let sampled: f64 = total_px / 4.0;
        let mean_abs_diff: f64 = sum_abs / (sampled * 3.0);
        for c in 0..3 {
            let mf: f64 = sum_fused[c] / sampled;
            let mp: f64 = sum_ppg[c] / sampled;
            let mh: f64 = sum_hot[c] / sampled;
            assert!((mf - mp).abs() < 1.0e-3);
            assert!((mh - mf).abs() < 1.0e-3);
        }
        let mut half_sum: [f64; 3] = [0.0; 3];
        let half_raw: &[[f32; 4]] = fused_half.as_raw().as_chunks::<4>().0;
        for px in half_raw {
            for c in 0..3 {
                assert!(px[c].is_finite());
                half_sum[c] += f64::from(px[c]);
            }
        }
        for c in 0..3 {
            let m_half: f64 = half_sum[c] / (half_raw.len() as f64);
            let m_ppg: f64 = sum_ppg[c] / sampled;
            assert!((m_half - m_ppg).abs() < 2.0e-3);
        }
        println!(
            "[W4-NEF-BENCH] {} ({}x{}): fused_full={:.1}ms rawler_ppg={:.1}ms fused_half={:.1}ms fused_hotpx={:.1}ms mean_abs_diff={:.6}",
            path_str,
            ppg_ref.width(),
            ppg_ref.height(),
            fused_ms,
            ppg_ms,
            half_ms,
            hot_ms,
            mean_abs_diff
        );
        assert!(mean_abs_diff < 5.0e-3);
    }
}

#[test]
fn hdri_radiance_rgbe_pfm_and_exr_compressions_roundtrip() {
    assert_eq!(ExrCompression::default(), ExrCompression::Zip);
    assert_eq!(
        ExportOptions::default().get_exr_compression(),
        ExrCompression::Zip
    );
    let hdr_img: Rgba32FImage = build_hdr_asymmetric_image(64, 48);
    let hdr_bytes: Vec<u8> = Formats::encode(&hdr_img, "hdr").unwrap();
    assert!(hdr_bytes.starts_with(b"#?RADIANCE\n"));
    let hdr_decoded: Vec<Rgba32FImage> = Formats::decode(&hdr_bytes, "hdr").unwrap();
    assert_eq!(hdr_decoded.len(), 1);
    assert_eq!(hdr_decoded[0].dimensions(), (64, 48));
    let oracle_hdr: Rgba32FImage =
        image::load_from_memory_with_format(&hdr_bytes, ImageFormat::Hdr)
            .unwrap()
            .into_rgba32f();
    assert_eq!(oracle_hdr.dimensions(), (64, 48));
    for y in 0..48_u32 {
        for x in 0..64_u32 {
            let src_px: &Rgba<f32> = hdr_img.get_pixel(x, y);
            let dec_px: &Rgba<f32> = hdr_decoded[0].get_pixel(x, y);
            let orc_px: &Rgba<f32> = oracle_hdr.get_pixel(x, y);
            assert_eq!(dec_px[3], 1.0);
            let peak: f32 = src_px[0].max(src_px[1]).max(src_px[2]);
            let tol: f32 = (peak / 128.0).max(1.0e-5);
            for c in 0..3 {
                assert!((dec_px[c] - src_px[c]).abs() <= tol);
                assert!((orc_px[c] - src_px[c]).abs() <= tol * 1.5);
            }
        }
    }
    assert_eq!(hdr_decoded[0].get_pixel(0, 0).0, [0.0, 0.0, 0.0, 1.0]);
    let mut extreme_hdr: Rgba32FImage = Rgba32FImage::new(2, 1);
    extreme_hdr.put_pixel(0, 0, Rgba([1.0e38, 1.0e37, 0.0, 1.0]));
    extreme_hdr.put_pixel(1, 0, Rgba([0.0, 0.0, 0.0, 1.0]));
    let ext_bytes: Vec<u8> = Formats::encode(&extreme_hdr, "hdr").unwrap();
    let ext_dec: Rgba32FImage = Formats::decode(&ext_bytes, "hdr").unwrap().remove(0);
    assert!(ext_dec.get_pixel(0, 0)[0] > 1.0e36);
    assert!(ext_dec.get_pixel(0, 0)[0].is_finite());
    assert_eq!(ext_dec.get_pixel(1, 0).0, [0.0, 0.0, 0.0, 1.0]);
    for (tw, th) in [(1_u32, 1_u32), (4, 3), (7, 5)] {
        let tiny: Rgba32FImage = build_hdr_asymmetric_image(tw, th);
        let tbytes: Vec<u8> = Formats::encode(&tiny, "hdr").unwrap();
        let tdec: Vec<Rgba32FImage> = Formats::decode(&tbytes, "hdr").unwrap();
        assert_eq!(tdec[0].dimensions(), (tw, th));
    }
    let mut custom_hdr: Vec<u8> =
        b"#?RADIANCE\nFORMAT=32-bit_rle_rgbe\nEXPOSURE=2.0\n\n+Y 2 -X 2\n".to_vec();
    custom_hdr.extend_from_slice(&[128, 0, 0, 129, 0, 128, 0, 129]);
    custom_hdr.extend_from_slice(&[0, 0, 128, 129, 128, 128, 128, 129]);
    let oriented_hdr: Rgba32FImage = Formats::decode(&custom_hdr, "hdr").unwrap().remove(0);
    assert_eq!(oriented_hdr.dimensions(), (2, 2));
    assert!((oriented_hdr.get_pixel(1, 1)[0] - 0.5).abs() < 0.02);
    assert!((oriented_hdr.get_pixel(0, 1)[1] - 0.5).abs() < 0.02);
    assert!((oriented_hdr.get_pixel(1, 0)[2] - 0.5).abs() < 0.02);
    let pfm_bytes: Vec<u8> = Formats::encode(&hdr_img, "pfm").unwrap();
    assert!(pfm_bytes.starts_with(b"PF\n64 48\n-1.0\n"));
    let pfm_dec: Vec<Rgba32FImage> = Formats::decode(&pfm_bytes, "pfm").unwrap();
    assert_eq!(pfm_dec.len(), 1);
    assert_eq!(pfm_dec[0].dimensions(), (64, 48));
    for y in 0..48_u32 {
        for x in 0..64_u32 {
            let src_px: &Rgba<f32> = hdr_img.get_pixel(x, y);
            let dec_px: &Rgba<f32> = pfm_dec[0].get_pixel(x, y);
            assert_eq!(dec_px[0].to_bits(), src_px[0].to_bits());
            assert_eq!(dec_px[1].to_bits(), src_px[1].to_bits());
            assert_eq!(dec_px[2].to_bits(), src_px[2].to_bits());
            assert_eq!(dec_px[3], 1.0);
        }
    }
    let mut be_pfm: Vec<u8> = b"PF\n2 2\n2.0\n".to_vec();
    for v in [
        0.1_f32, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9, 1.0, 1.1, 1.2,
    ] {
        be_pfm.extend_from_slice(&v.to_be_bytes());
    }
    let be_dec: Rgba32FImage = Formats::decode(&be_pfm, "pfm").unwrap().remove(0);
    assert!((be_dec.get_pixel(0, 1)[0] - 0.2).abs() < 1.0e-5);
    assert!((be_dec.get_pixel(1, 0)[2] - 2.4).abs() < 1.0e-5);
    let mut gray_pfm: Vec<u8> = b"Pf\n2 1\n-0.5\n".to_vec();
    gray_pfm.extend_from_slice(&2.0_f32.to_le_bytes());
    gray_pfm.extend_from_slice(&6.0_f32.to_le_bytes());
    let gray_dec: Rgba32FImage = Formats::decode(&gray_pfm, "pfm").unwrap().remove(0);
    assert!((gray_dec.get_pixel(0, 0)[0] - 1.0).abs() < 1.0e-5);
    assert!((gray_dec.get_pixel(1, 0)[2] - 3.0).abs() < 1.0e-5);
    let mut exr_src: Rgba32FImage = Rgba32FImage::new(128, 96);
    for y in 0..96_u32 {
        for x in 0..128_u32 {
            let block: f32 = ((x / 16) as f32) * 0.5 + ((y / 16) as f32) * 0.25;
            let peak: f32 = if x == 127 && y == 0 { 24.0 } else { block };
            exr_src.put_pixel(x, y, Rgba([peak, block * 0.5, block * 0.25, 0.75]));
        }
    }
    for depth in [ExportBitDepth::Float32, ExportBitDepth::Float16] {
        let mut sizes: Vec<usize> = Vec::new();
        for comp in [
            ExrCompression::None,
            ExrCompression::Rle,
            ExrCompression::Zip,
        ] {
            let mut opts: ExportOptions = ExportOptions::default();
            opts.set_bit_depth(depth);
            opts.set_exr_compression(comp);
            let exr_bytes: Vec<u8> = Formats::encode_with_options(&exr_src, "exr", &opts).unwrap();
            sizes.push(exr_bytes.len());
            let exr_dec: Rgba32FImage = Formats::decode(&exr_bytes, "exr").unwrap().remove(0);
            assert_eq!(exr_dec.dimensions(), (128, 96));
            for y in 0..96_u32 {
                for x in 0..128_u32 {
                    let s: &Rgba<f32> = exr_src.get_pixel(x, y);
                    let d: &Rgba<f32> = exr_dec.get_pixel(x, y);
                    for c in 0..4 {
                        if depth == ExportBitDepth::Float32 {
                            assert_eq!(d[c].to_bits(), s[c].to_bits());
                        } else {
                            let tol: f32 = (s[c].abs() * 0.005).max(0.002);
                            assert!((d[c] - s[c]).abs() <= tol);
                        }
                    }
                }
            }
        }
        assert!(sizes[1] < sizes[0]);
        assert!(sizes[2] * 2 < sizes[0]);
    }
    let odd_exr_src: Rgba32FImage = build_hdr_asymmetric_image(17, 13);
    let mut odd_rle_opts: ExportOptions = ExportOptions::default();
    odd_rle_opts.set_bit_depth(ExportBitDepth::Float32);
    odd_rle_opts.set_exr_compression(ExrCompression::Rle);
    let odd_exr_bytes: Vec<u8> =
        Formats::encode_with_options(&odd_exr_src, "exr", &odd_rle_opts).unwrap();
    let odd_exr_dec: Rgba32FImage = Formats::decode(&odd_exr_bytes, "exr").unwrap().remove(0);
    assert_eq!(odd_exr_dec.dimensions(), (17, 13));
    assert_eq!(
        odd_exr_dec.get_pixel(16, 0)[0].to_bits(),
        odd_exr_src.get_pixel(16, 0)[0].to_bits()
    );
}

#[test]
fn universal_icc_embedding_and_cmyk_tiff_gcr_roundtrip() {
    let mut img: Rgba32FImage = Rgba32FImage::new(32, 24);
    for y in 0..24_u32 {
        for x in 0..32_u32 {
            let r: f32 = (x as f32) / 31.0;
            let g: f32 = (y as f32) / 23.0;
            let b: f32 = 0.35;
            img.put_pixel(x, y, Rgba([r * r, g * g, b * b, 1.0]));
        }
    }
    let spaces: [(WorkingColorSpace, &str); 5] = [
        (WorkingColorSpace::LinearSrgb, "sRGB"),
        (WorkingColorSpace::DisplayP3, "Display P3"),
        (WorkingColorSpace::AdobeRgb, "Adobe RGB"),
        (WorkingColorSpace::Rec2020, "Rec.2020"),
        (WorkingColorSpace::AcesCg, "ACEScg"),
    ];
    for (space, expected_desc) in spaces {
        let mut opts: ExportOptions = ExportOptions::default();
        opts.set_color_space(space);
        opts.set_bit_depth(ExportBitDepth::Bits16);
        for ext in ["png", "jpg", "tiff", "psd", "psb"] {
            let encoded: Vec<u8> = Formats::encode_with_options(&img, ext, &opts).unwrap();
            let icc: Vec<u8> = Formats::extract_icc_profile(&encoded, ext).unwrap();
            let info: IccProfileInfo = Formats::inspect_icc_profile(&icc).unwrap();
            assert!(info.get_description().contains(expected_desc));
            assert!(info.get_red_xy()[0] > 0.5);
            if ext == "psd" || ext == "psb" {
                let layers: Vec<PsdLayer> = Formats::decode_psd(&encoded).unwrap();
                assert_eq!(layers.len(), 1);
                assert_eq!(layers[0].get_image().dimensions(), (32, 24));
            }
        }
    }
    let layer_a: PsdLayer = PsdLayer::new(
        "LayerA".to_string(),
        true,
        1.0,
        PsdBlend::Normal,
        img.clone(),
    )
    .unwrap();
    let layer_b: PsdLayer = PsdLayer::new(
        "LayerB".to_string(),
        true,
        0.5,
        PsdBlend::Multiply,
        img.clone(),
    )
    .unwrap();
    let multi_psd: Vec<u8> = Formats::encode_psd_with_icc(
        &[layer_a, layer_b],
        ExportBitDepth::Bits16,
        WorkingColorSpace::DisplayP3,
    )
    .unwrap();
    let multi_icc: Vec<u8> = Formats::extract_icc_profile(&multi_psd, "psd").unwrap();
    let multi_info: IccProfileInfo = Formats::inspect_icc_profile(&multi_icc).unwrap();
    assert!(multi_info.get_description().contains("Display P3"));
    let multi_layers: Vec<PsdLayer> = Formats::decode_psd(&multi_psd).unwrap();
    assert_eq!(multi_layers.len(), 2);
    let mut chart: Rgba32FImage = Rgba32FImage::new(48, 32);
    let swatches: [[f32; 3]; 12] = [
        [1.0, 1.0, 1.0],
        [0.0, 0.0, 0.0],
        [0.214, 0.214, 0.214],
        [1.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        [0.0, 0.0, 1.0],
        [0.0, 1.0, 1.0],
        [1.0, 0.0, 1.0],
        [1.0, 1.0, 0.0],
        [0.6, 0.25, 0.1],
        [0.12, 0.45, 0.8],
        [0.35, 0.72, 0.22],
    ];
    for y in 0..32_u32 {
        for x in 0..48_u32 {
            let idx: usize = ((y as usize / 16) * 6 + (x as usize / 8)).min(11);
            let rgb: [f32; 3] = swatches[idx];
            chart.put_pixel(x, y, Rgba([rgb[0], rgb[1], rgb[2], 1.0]));
        }
    }
    assert!(
        Formats::encode_cmyk_tiff(
            &chart,
            ExportBitDepth::Float32,
            TiffCompression::Uncompressed
        )
        .is_err()
    );
    assert!(
        Formats::encode_cmyk_tiff(
            &chart,
            ExportBitDepth::Float16,
            TiffCompression::Uncompressed
        )
        .is_err()
    );
    let raw_cmyk8: Vec<u8> =
        Formats::encode_cmyk_tiff(&chart, ExportBitDepth::Bits8, TiffCompression::Uncompressed)
            .unwrap();
    let tags: BTreeMap<u16, (u16, u32, usize)> = parse_ifd0_tags_le(&raw_cmyk8);
    assert_eq!(read_tiff_u16_le(&raw_cmyk8, tags[&0x0106].2), 5);
    assert_eq!(read_tiff_u16_le(&raw_cmyk8, tags[&0x0115].2), 4);
    assert_eq!(read_tiff_u16_le(&raw_cmyk8, tags[&0x014C].2), 1);
    assert_eq!(read_tiff_u16_le(&raw_cmyk8, tags[&0x014E].2), 4);
    assert!(!tags.contains_key(&0x0152));
    let strip_off: usize = read_tiff_u32_le(&raw_cmyk8, tags[&0x0111].2) as usize;
    assert_eq!(&raw_cmyk8[strip_off..strip_off + 4], &[0, 0, 0, 0]);
    let black_off: usize = strip_off + 8 * 4;
    assert_eq!(&raw_cmyk8[black_off..black_off + 4], &[0, 0, 0, 255]);
    let gray_off: usize = strip_off + 16 * 4;
    assert_eq!(raw_cmyk8[gray_off], 0);
    assert_eq!(raw_cmyk8[gray_off + 1], 0);
    assert_eq!(raw_cmyk8[gray_off + 2], 0);
    assert!(raw_cmyk8[gray_off + 3] > 100 && raw_cmyk8[gray_off + 3] < 155);
    let cyan_off: usize = strip_off + (16 * 48) * 4;
    assert_eq!(&raw_cmyk8[cyan_off..cyan_off + 4], &[255, 0, 0, 0]);
    for depth in [ExportBitDepth::Bits8, ExportBitDepth::Bits16] {
        for comp in [
            TiffCompression::Uncompressed,
            TiffCompression::PackBits,
            TiffCompression::Deflate,
        ] {
            let encoded: Vec<u8> = Formats::encode_cmyk_tiff(&chart, depth, comp).unwrap();
            let decoded: Vec<Rgba32FImage> = Formats::decode(&encoded, "tiff").unwrap();
            assert_eq!(decoded.len(), 1);
            assert_eq!(decoded[0].dimensions(), (48, 32));
            let multipage: Vec<Rgba32FImage> = Formats::decode_tiff_multipage(&encoded).unwrap();
            assert_eq!(multipage.len(), 1);
            let mut max_err: f32 = 0.0;
            for y in 0..32_u32 {
                for x in 0..48_u32 {
                    let s: &Rgba<f32> = chart.get_pixel(x, y);
                    let d: &Rgba<f32> = decoded[0].get_pixel(x, y);
                    assert_eq!(d[3], 1.0);
                    for c in 0..3 {
                        max_err = max_err.max((s[c] - d[c]).abs());
                    }
                }
            }
            let tol: f32 = if depth == ExportBitDepth::Bits16 {
                2.0e-4
            } else {
                1.2e-2
            };
            assert!(max_err <= tol);
        }
    }
    let multi_strip_cmyk: Rgba32FImage = Rgba32FImage::from_fn(17, 65, |x: u32, y: u32| {
        Rgba([(x as f32) / 16.0, (y as f32) / 64.0, 0.25, 1.0])
    });
    let ms_bytes: Vec<u8> = Formats::encode_cmyk_tiff(
        &multi_strip_cmyk,
        ExportBitDepth::Bits16,
        TiffCompression::Deflate,
    )
    .unwrap();
    let ms_dec: Rgba32FImage = Formats::decode(&ms_bytes, "tiff").unwrap().remove(0);
    assert_eq!(ms_dec.dimensions(), (17, 65));
    assert!((ms_dec.get_pixel(16, 64)[0] - 1.0).abs() < 2.0e-4);
    assert!((ms_dec.get_pixel(16, 64)[1] - 1.0).abs() < 2.0e-4);
}

#[test]
fn wave4_malformed_hdri_exr_cmyk_and_raw_fuzz_never_panics() {
    assert!(Formats::decode(&[], "hdr").is_err());
    assert!(Formats::decode(b"#?RADIANCE\n\n-Y 1000000 +X 1000000\n", "hdr").is_err());
    assert!(
        Formats::decode(
            b"#?RADIANCE\nFORMAT=32-bit_rle_rgbe\n\n-Y 1 +X 8\n\x02\x02\x00\x08\x00",
            "hdr"
        )
        .is_err()
    );
    assert!(
        Formats::decode(
            b"#?RADIANCE\nFORMAT=32-bit_rle_rgbe\nEXPOSURE=0.0\n\n-Y 1 +X 1\n\x80\x80\x80\x80",
            "hdr"
        )
        .is_err()
    );
    assert!(
        Formats::decode(
            b"#?RADIANCE\nFORMAT=unknown\n\n-Y 1 +X 1\n\x00\x00\x00\x00",
            "hdr"
        )
        .is_err()
    );
    assert!(Formats::decode(&[], "pfm").is_err());
    assert!(Formats::decode(b"P6\n2 2\n-1.0\n", "pfm").is_err());
    assert!(Formats::decode(b"PF\n0 2\n-1.0\n", "pfm").is_err());
    assert!(Formats::decode(b"PF\n999999 999999\n-1.0\n", "pfm").is_err());
    assert!(Formats::decode(b"PF\n1 1\n0.0\n\x00\x00\x00\x00", "pfm").is_err());
    assert!(Formats::decode(b"PF\n1 1\n-1.0\n\x00\x00", "pfm").is_err());
    let mut nan_pfm: Vec<u8> = b"Pf\n1 1\n-1.0\n".to_vec();
    nan_pfm.extend_from_slice(&f32::NAN.to_le_bytes());
    assert!(Formats::decode(&nan_pfm, "pfm").is_err());
    let mut nan_img: Rgba32FImage = Rgba32FImage::new(4, 4);
    nan_img.put_pixel(1, 1, Rgba([f32::NAN, 0.5, 0.5, 1.0]));
    for comp in [
        ExrCompression::None,
        ExrCompression::Rle,
        ExrCompression::Zip,
    ] {
        let mut opts: ExportOptions = ExportOptions::default();
        opts.set_exr_compression(comp);
        assert!(Formats::encode_with_options(&nan_img, "exr", &opts).is_err());
    }
    assert!(Formats::encode(&nan_img, "hdr").is_err());
    assert!(Formats::encode(&nan_img, "pfm").is_err());
    assert!(
        Formats::encode_cmyk_tiff(
            &nan_img,
            ExportBitDepth::Bits8,
            TiffCompression::Uncompressed
        )
        .is_err()
    );
    assert!(Formats::extract_icc_profile(b"8BPS\x00\x01", "psd").is_none());
    assert!(Formats::extract_icc_profile(b"NOT_PSD_DATA", "psd").is_none());
    let seed_img: Rgba32FImage = build_hdr_asymmetric_image(16, 12);
    let valid_hdr: Vec<u8> = Formats::encode(&seed_img, "hdr").unwrap();
    let valid_pfm: Vec<u8> = Formats::encode(&seed_img, "pfm").unwrap();
    let mut rle_opts: ExportOptions = ExportOptions::default();
    rle_opts.set_exr_compression(ExrCompression::Rle);
    let valid_exr_rle: Vec<u8> = Formats::encode_with_options(&seed_img, "exr", &rle_opts).unwrap();
    let valid_cmyk: Vec<u8> =
        Formats::encode_cmyk_tiff(&seed_img, ExportBitDepth::Bits16, TiffCompression::Deflate)
            .unwrap();
    let mut psd_opts: ExportOptions = ExportOptions::default();
    psd_opts.set_color_space(WorkingColorSpace::DisplayP3);
    let valid_psd: Vec<u8> = Formats::encode_with_options(&seed_img, "psd", &psd_opts).unwrap();
    let valid_dng: Vec<u8> = build_synthetic_bayer_dng(8, 8, &[20_000; 64]);
    let mut hot_opts: RawDevelopOptions = RawDevelopOptions::default();
    hot_opts.set_hot_pixel_suppression(true);
    let mut prng: u64 = 0x5741_5645_3400_1337;
    for round in 0..48_usize {
        for (template, ext) in [
            (&valid_hdr, "hdr"),
            (&valid_pfm, "pfm"),
            (&valid_exr_rle, "exr"),
            (&valid_cmyk, "tiff"),
        ] {
            let mut mutated: Vec<u8> = template.clone();
            let cut: usize = (next_prng(&mut prng) as usize) % (mutated.len() + 1);
            if round % 3 == 0 {
                mutated.truncate(cut);
            } else {
                for _ in 0..4 {
                    let pos: usize = (next_prng(&mut prng) as usize) % mutated.len();
                    mutated[pos] ^= (next_prng(&mut prng) & 0xFF) as u8;
                }
            }
            let _: Result<Vec<Rgba32FImage>, String> = Formats::decode(&mutated, ext);
        }
        let mut mut_psd: Vec<u8> = valid_psd.clone();
        let pos: usize = (next_prng(&mut prng) as usize) % mut_psd.len();
        mut_psd[pos] ^= (next_prng(&mut prng) & 0xFF) as u8;
        let _: Option<Vec<u8>> = Formats::extract_icc_profile(&mut_psd, "psd");
        let _: Result<Vec<PsdLayer>, String> = Formats::decode_psd(&mut_psd);
        let mut mut_dng: Vec<u8> = valid_dng.clone();
        let dpos: usize = (next_prng(&mut prng) as usize) % mut_dng.len();
        mut_dng[dpos] ^= (next_prng(&mut prng) & 0xFF) as u8;
        let _: Result<Rgba32FImage, String> = Formats::decode_raw_with_options(&mut_dng, &hot_opts);
    }
}
