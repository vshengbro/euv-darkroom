use super::*;

fn oracle_srgb_to_linear(v: f32) -> f32 {
    if v <= 0.040_45 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

fn oracle_linear_to_srgb_u8(v: f32) -> u8 {
    let c: f32 = v.clamp(0.0, 1.0);
    let s: f32 = if c <= 0.003_130_8 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    };
    (s * 255.0).round() as u8
}

fn decode_base64(input: &str) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    let mut buf: u32 = 0;
    let mut bits: u32 = 0;
    for byte in input.bytes() {
        let val: u32 = match byte {
            b'A'..=b'Z' => u32::from(byte - b'A'),
            b'a'..=b'z' => u32::from(byte - b'a') + 26,
            b'0'..=b'9' => u32::from(byte - b'0') + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' | b'\n' | b'\r' | b' ' | b'\t' => continue,
            _ => panic!("invalid base64 byte {byte}"),
        };
        buf = (buf << 6) | val;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((buf >> bits) & 0xFF) as u8);
        }
    }
    out
}

fn build_tiff_le(entries: &[(u16, u16, u32, Vec<u8>)]) -> Vec<u8> {
    let mut sorted: Vec<(u16, u16, u32, Vec<u8>)> = entries.to_vec();
    sorted.sort_by_key(|(tag, _, _, _): &(u16, u16, u32, Vec<u8>)| *tag);
    let mut data: Vec<u8> = b"II*\0".to_vec();
    data.extend_from_slice(&8_u32.to_le_bytes());
    data.extend_from_slice(&(sorted.len() as u16).to_le_bytes());
    let header_end: usize = 8 + 2 + sorted.len() * 12 + 4;
    let mut payload: Vec<u8> = Vec::new();
    for (tag, ftype, count, val) in sorted {
        data.extend_from_slice(&tag.to_le_bytes());
        data.extend_from_slice(&ftype.to_le_bytes());
        data.extend_from_slice(&count.to_le_bytes());
        if val.len() <= 4 {
            let mut inline: [u8; 4] = [0; 4];
            inline[..val.len()].copy_from_slice(&val);
            data.extend_from_slice(&inline);
        } else {
            let off: u32 = (header_end + payload.len()) as u32;
            data.extend_from_slice(&off.to_le_bytes());
            payload.extend_from_slice(&val);
            if payload.len() % 2 == 1 {
                payload.push(0);
            }
        }
    }
    data.extend_from_slice(&0_u32.to_le_bytes());
    data.extend_from_slice(&payload);
    data
}

fn encode_ljpeg_sof3(
    samples: &[u16],
    width: u16,
    height: u16,
    components: u8,
    precision: u8,
    predictor: u8,
) -> Vec<u8> {
    assert_eq!(
        samples.len(),
        width as usize * height as usize * components as usize
    );
    let mut out: Vec<u8> = vec![0xFF, 0xD8];
    let mut dht: Vec<u8> = vec![0x00];
    let mut counts: [u8; 16] = [0; 16];
    counts[4] = 17;
    dht.extend_from_slice(&counts);
    for sym in 0_u8..=16_u8 {
        dht.push(sym);
    }
    let dht_len: u16 = (dht.len() + 2) as u16;
    out.extend_from_slice(&[0xFF, 0xC4]);
    out.extend_from_slice(&dht_len.to_be_bytes());
    out.extend_from_slice(&dht);
    let mut sof: Vec<u8> = vec![precision];
    sof.extend_from_slice(&height.to_be_bytes());
    sof.extend_from_slice(&width.to_be_bytes());
    sof.push(components);
    for c in 0..components {
        sof.push(c + 1);
        sof.push(0x11);
        sof.push(0x00);
    }
    let sof_len: u16 = (sof.len() + 2) as u16;
    out.extend_from_slice(&[0xFF, 0xC3]);
    out.extend_from_slice(&sof_len.to_be_bytes());
    out.extend_from_slice(&sof);
    let mut sos: Vec<u8> = vec![components];
    for c in 0..components {
        sos.push(c + 1);
        sos.push(0x00);
    }
    sos.push(predictor);
    sos.push(0);
    sos.push(0);
    let sos_len: u16 = (sos.len() + 2) as u16;
    out.extend_from_slice(&[0xFF, 0xDA]);
    out.extend_from_slice(&sos_len.to_be_bytes());
    out.extend_from_slice(&sos);
    let mut bit_buf: u64 = 0;
    let mut bit_cnt: u32 = 0;
    let push_bits = |val: u32, n: u32, buf: &mut u64, cnt: &mut u32, dst: &mut Vec<u8>| {
        *buf = (*buf << n) | u64::from(val & ((1_u32 << n) - 1));
        *cnt += n;
        while *cnt >= 8 {
            *cnt -= 8;
            let byte: u8 = ((*buf >> *cnt) & 0xFF) as u8;
            dst.push(byte);
            if byte == 0xFF {
                dst.push(0x00);
            }
        }
    };
    let w: usize = width as usize;
    let h: usize = height as usize;
    let nc: usize = components as usize;
    let default_pred: i32 = 1_i32 << (precision - 1);
    for y in 0..h {
        for x in 0..w {
            for c in 0..nc {
                let cur: i32 = i32::from(samples[(y * w + x) * nc + c]);
                let pred: i32 = if x == 0 && y == 0 {
                    default_pred
                } else if y == 0 {
                    i32::from(samples[(y * w + (x - 1)) * nc + c])
                } else if x == 0 {
                    i32::from(samples[((y - 1) * w + x) * nc + c])
                } else {
                    let ra: i32 = i32::from(samples[(y * w + (x - 1)) * nc + c]);
                    let rb: i32 = i32::from(samples[((y - 1) * w + x) * nc + c]);
                    let rc: i32 = i32::from(samples[((y - 1) * w + (x - 1)) * nc + c]);
                    match predictor {
                        1 => ra,
                        2 => rb,
                        3 => rc,
                        4 => ra + rb - rc,
                        5 => ra + ((rb - rc) >> 1),
                        6 => rb + ((ra - rc) >> 1),
                        7 => (ra + rb) >> 1,
                        _ => ra,
                    }
                };
                let diff: i32 = ((cur - pred) as i16) as i32;
                if diff == -32768 {
                    push_bits(16, 5, &mut bit_buf, &mut bit_cnt, &mut out);
                } else if diff == 0 {
                    push_bits(0, 5, &mut bit_buf, &mut bit_cnt, &mut out);
                } else {
                    let abs_d: u32 = diff.unsigned_abs();
                    let ssss: u32 = 32 - abs_d.leading_zeros();
                    push_bits(ssss, 5, &mut bit_buf, &mut bit_cnt, &mut out);
                    let bits: u32 = if diff > 0 {
                        diff as u32
                    } else {
                        (diff + ((1_i32 << ssss) - 1)) as u32
                    };
                    push_bits(bits, ssss, &mut bit_buf, &mut bit_cnt, &mut out);
                }
            }
        }
    }
    if bit_cnt > 0 {
        let pad: u32 = 8 - bit_cnt;
        push_bits(
            (1_u32 << pad) - 1,
            pad,
            &mut bit_buf,
            &mut bit_cnt,
            &mut out,
        );
    }
    out.extend_from_slice(&[0xFF, 0xD9]);
    out
}

fn build_psd_color_mode(
    width: u32,
    height: u32,
    depth: u16,
    color_mode: u16,
    channel_ids: &[i16],
    planes: &[Vec<u8>],
) -> Vec<u8> {
    let mut bytes: Vec<u8> = b"8BPS".to_vec();
    bytes.extend_from_slice(&1_u16.to_be_bytes());
    bytes.extend_from_slice(&[0; 6]);
    bytes.extend_from_slice(&(channel_ids.len() as u16).to_be_bytes());
    bytes.extend_from_slice(&height.to_be_bytes());
    bytes.extend_from_slice(&width.to_be_bytes());
    bytes.extend_from_slice(&depth.to_be_bytes());
    bytes.extend_from_slice(&color_mode.to_be_bytes());
    bytes.extend_from_slice(&0_u32.to_be_bytes());
    bytes.extend_from_slice(&0_u32.to_be_bytes());
    let mut record: Vec<u8> = Vec::new();
    record.extend_from_slice(&0_i32.to_be_bytes());
    record.extend_from_slice(&0_i32.to_be_bytes());
    record.extend_from_slice(&(height as i32).to_be_bytes());
    record.extend_from_slice(&(width as i32).to_be_bytes());
    record.extend_from_slice(&(channel_ids.len() as u16).to_be_bytes());
    for (idx, &id) in channel_ids.iter().enumerate() {
        record.extend_from_slice(&id.to_be_bytes());
        record.extend_from_slice(&((planes[idx].len() + 2) as u32).to_be_bytes());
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
    extra.push(3);
    extra.extend_from_slice(b"lay");
    record.extend_from_slice(&(extra.len() as u32).to_be_bytes());
    record.extend_from_slice(&extra);
    for plane in planes {
        record.extend_from_slice(&0_u16.to_be_bytes());
        record.extend_from_slice(plane);
    }
    let mut layer_info: Vec<u8> = Vec::new();
    layer_info.extend_from_slice(&1_i16.to_be_bytes());
    layer_info.extend_from_slice(&record);
    if layer_info.len() % 2 == 1 {
        layer_info.push(0);
    }
    let mut layer_mask: Vec<u8> = Vec::new();
    layer_mask.extend_from_slice(&(layer_info.len() as u32).to_be_bytes());
    layer_mask.extend_from_slice(&layer_info);
    layer_mask.extend_from_slice(&0_u32.to_be_bytes());
    bytes.extend_from_slice(&(layer_mask.len() as u32).to_be_bytes());
    bytes.extend_from_slice(&layer_mask);
    bytes.extend_from_slice(&0_u16.to_be_bytes());
    for plane in planes {
        bytes.extend_from_slice(plane);
    }
    bytes
}

#[test]
fn lut_srgb_roundtrip_matches_exact_iec_oracle_across_all_codes() {
    let ramp8: Rgba32FImage = Rgba32FImage::from_fn(256, 1, |x: u32, _: u32| {
        let lin: f32 = oracle_srgb_to_linear(x as f32 / 255.0);
        Rgba([lin, lin, lin, x as f32 / 255.0])
    });
    let mut opts8: ExportOptions = ExportOptions::default();
    opts8.set_bit_depth(ExportBitDepth::Bits8);
    let png8: Vec<u8> = Formats::encode_with_options(&ramp8, "png", &opts8).unwrap();
    let raw_png: DynamicImage = image::load_from_memory(&png8).unwrap();
    let rgba8: &RgbaImage = raw_png.as_rgba8().unwrap();
    for x in 0..256_u32 {
        let expected: u8 = oracle_linear_to_srgb_u8(ramp8.get_pixel(x, 0).0[0]);
        assert_eq!(rgba8.get_pixel(x, 0).0[0], expected, "code {x}");
        assert_eq!(rgba8.get_pixel(x, 0).0[3], x as u8, "alpha {x}");
    }
    let decoded8: Vec<Rgba32FImage> = Formats::decode(&png8, "png").unwrap();
    for x in 0..256_u32 {
        let expected_lin: f32 = oracle_srgb_to_linear(x as f32 / 255.0);
        let got: f32 = decoded8[0].get_pixel(x, 0).0[0];
        assert!(
            (got - expected_lin).abs() < 1.0e-6,
            "decode srgb8 {x}: got {got} expected {expected_lin}"
        );
    }
    let preview: RgbaImage = Formats::preview(&ramp8, 0);
    for x in 0..256_u32 {
        assert_eq!(preview.get_pixel(x, 0).0[0], x as u8);
    }
}

#[test]
fn demosaic_bayer_mhc_recovers_uniform_colors_and_sharp_edges() {
    let patterns: [[u8; 4]; 4] = [[0, 1, 1, 2], [1, 0, 2, 1], [1, 2, 0, 1], [2, 1, 1, 0]];
    let color: [f32; 3] = [0.78, 0.42, 0.19];
    for pat in patterns {
        let mut cfa: Vec<f32> = Vec::with_capacity(64);
        for y in 0..8_usize {
            for x in 0..8_usize {
                let ch: usize = usize::from(pat[(y % 2) * 2 + (x % 2)]);
                cfa.push(color[ch]);
            }
        }
        let img: Rgba32FImage = Formats::demosaic_bayer_mhc(&cfa, 8, 8, pat).unwrap();
        assert_eq!(img.dimensions(), (8, 8));
        for y in 0..8_u32 {
            for x in 0..8_u32 {
                let px: [f32; 4] = img.get_pixel(x, y).0;
                assert!(
                    (px[0] - color[0]).abs() < 1.0e-4,
                    "R at ({x},{y}) pat={pat:?}"
                );
                assert!(
                    (px[1] - color[1]).abs() < 1.0e-4,
                    "G at ({x},{y}) pat={pat:?}"
                );
                assert!(
                    (px[2] - color[2]).abs() < 1.0e-4,
                    "B at ({x},{y}) pat={pat:?}"
                );
                assert_eq!(px[3], 1.0);
            }
        }
    }
    let w: usize = 16;
    let h: usize = 12;
    let mut edge_cfa: Vec<f32> = Vec::with_capacity(w * h);
    for _y in 0..h {
        for x in 0..w {
            let v: f32 = if x < 8 { 0.1 } else { 0.9 };
            edge_cfa.push(v);
        }
    }
    let edge_img: Rgba32FImage =
        Formats::demosaic_bayer_mhc(&edge_cfa, w as u32, h as u32, [0, 1, 1, 2]).unwrap();
    let left_edge: [f32; 4] = edge_img.get_pixel(7, 6).0;
    let right_edge: [f32; 4] = edge_img.get_pixel(8, 6).0;
    assert!(
        (left_edge[1] - 0.1).abs() < 0.08,
        "vertical edge G zipper on left: {left_edge:?}"
    );
    assert!(
        (right_edge[1] - 0.9).abs() < 0.08,
        "vertical edge G zipper on right: {right_edge:?}"
    );
}

#[test]
fn demosaic_xtrans_6x6_recovers_uniform_and_edge_scenes() {
    let xtrans: [u8; 36] = [
        1, 2, 1, 1, 0, 1, 0, 1, 0, 2, 1, 2, 1, 2, 1, 1, 0, 1, 1, 0, 1, 1, 2, 1, 2, 1, 2, 0, 1, 0,
        1, 0, 1, 1, 2, 1,
    ];
    let w: usize = 18;
    let h: usize = 12;
    let color: [f32; 3] = [0.82, 0.48, 0.22];
    let mut cfa: Vec<f32> = Vec::with_capacity(w * h);
    for y in 0..h {
        for x in 0..w {
            let ch: usize = usize::from(xtrans[(y % 6) * 6 + (x % 6)]);
            cfa.push(color[ch]);
        }
    }
    let img: Rgba32FImage = Formats::demosaic_xtrans(&cfa, w as u32, h as u32, &xtrans).unwrap();
    assert_eq!(img.dimensions(), (w as u32, h as u32));
    for y in 0..h as u32 {
        for x in 0..w as u32 {
            let px: [f32; 4] = img.get_pixel(x, y).0;
            assert!((px[0] - color[0]).abs() < 1.0e-4, "XTrans R ({x},{y})");
            assert!((px[1] - color[1]).abs() < 1.0e-4, "XTrans G ({x},{y})");
            assert!((px[2] - color[2]).abs() < 1.0e-4, "XTrans B ({x},{y})");
            assert_eq!(px[3], 1.0);
        }
    }
}

#[test]
fn dng_supports_tiles_linearization_active_area_color_matrix_and_ljpeg_sof3() {
    let full_w: u32 = 12;
    let full_h: u32 = 10;
    let tile_w: u32 = 8;
    let tile_h: u32 = 8;
    let mut raw_plane: Vec<u16> = vec![0; (full_w * full_h) as usize];
    for y in 0..full_h {
        for x in 0..full_w {
            let in_active: bool = (1..9).contains(&y) && (1..11).contains(&x);
            let val: u16 = if !in_active {
                0
            } else {
                match (y % 2, x % 2) {
                    (0, 0) => 40,
                    (1, 1) => 20,
                    _ => 30,
                }
            };
            raw_plane[(y * full_w + x) as usize] = val;
        }
    }
    let mut lin_table: Vec<u8> = Vec::new();
    for i in 0_u16..=64_u16 {
        lin_table.extend_from_slice(&(i * 100).to_le_bytes());
    }
    let tiles_x: u32 = full_w.div_ceil(tile_w);
    let tiles_y: u32 = full_h.div_ceil(tile_h);
    let mut tile_blobs: Vec<Vec<u8>> = Vec::new();
    for ty in 0..tiles_y {
        for tx in 0..tiles_x {
            let mut tile_samples: Vec<u16> = vec![0; (tile_w * tile_h) as usize];
            for ly in 0..tile_h {
                let sy: u32 = ty * tile_h + ly;
                if sy >= full_h {
                    continue;
                }
                for lx in 0..tile_w {
                    let sx: u32 = tx * tile_w + lx;
                    if sx < full_w {
                        tile_samples[(ly * tile_w + lx) as usize] =
                            raw_plane[(sy * full_w + sx) as usize];
                    }
                }
            }
            tile_blobs.push(encode_ljpeg_sof3(
                &tile_samples,
                tile_w as u16,
                tile_h as u16,
                1,
                12,
                4,
            ));
        }
    }
    let tile_counts: Vec<u8> = tile_blobs
        .iter()
        .flat_map(|b: &Vec<u8>| (b.len() as u32).to_le_bytes())
        .collect();
    let placeholder_offsets: Vec<u8> = vec![0_u8; tile_blobs.len() * 4];
    let active_area: Vec<u8> = [1_u32, 1, 9, 11]
        .into_iter()
        .flat_map(u32::to_le_bytes)
        .collect();
    let as_shot_neutral: Vec<u8> = [(4000_u32, 4000_u32), (3000, 4000), (2000, 4000)]
        .into_iter()
        .flat_map(|(n, d): (u32, u32)| n.to_le_bytes().into_iter().chain(d.to_le_bytes()))
        .collect();
    let mut entries: Vec<(u16, u16, u32, Vec<u8>)> = vec![
        (0x0100, 4, 1, full_w.to_le_bytes().to_vec()),
        (0x0101, 4, 1, full_h.to_le_bytes().to_vec()),
        (0x0102, 3, 1, 12_u16.to_le_bytes().to_vec()),
        (0x0103, 3, 1, 7_u16.to_le_bytes().to_vec()),
        (0x0106, 3, 1, 32803_u16.to_le_bytes().to_vec()),
        (0x0115, 3, 1, 1_u16.to_le_bytes().to_vec()),
        (0x0142, 4, 1, tile_w.to_le_bytes().to_vec()),
        (0x0143, 4, 1, tile_h.to_le_bytes().to_vec()),
        (0x0144, 4, tile_blobs.len() as u32, placeholder_offsets),
        (0x0145, 4, tile_blobs.len() as u32, tile_counts),
        (
            0x828d,
            3,
            2,
            [2_u16, 2].into_iter().flat_map(u16::to_le_bytes).collect(),
        ),
        (0x828e, 1, 4, vec![0, 1, 1, 2]),
        (0xc618, 3, 65, lin_table),
        (0xc61a, 3, 1, 0_u16.to_le_bytes().to_vec()),
        (0xc61d, 3, 1, 6400_u16.to_le_bytes().to_vec()),
        (0xc628, 5, 3, as_shot_neutral),
        (0xc68d, 4, 4, active_area),
    ];
    let header_only: Vec<u8> = build_tiff_le(&entries);
    let mut tile_off: u32 = header_only.len() as u32;
    let mut real_offsets: Vec<u8> = Vec::new();
    for blob in &tile_blobs {
        real_offsets.extend_from_slice(&tile_off.to_le_bytes());
        tile_off += blob.len() as u32;
    }
    for entry in &mut entries {
        if entry.0 == 0x0144 {
            entry.3 = real_offsets.clone();
        }
    }
    let mut dng: Vec<u8> = build_tiff_le(&entries);
    for blob in &tile_blobs {
        dng.extend_from_slice(blob);
    }
    let decoded: Rgba32FImage =
        Formats::decode_raw_with_options(&dng, &RawDevelopOptions::default()).unwrap();
    assert_eq!(decoded.dimensions(), (10, 8));
    let center: [f32; 4] = decoded.get_pixel(5, 4).0;
    assert!(
        (center[0] - center[1]).abs() < 0.02,
        "neutral WB R vs G: {center:?}"
    );
    assert!(
        (center[2] - center[1]).abs() < 0.02,
        "neutral WB B vs G: {center:?}"
    );
    assert!(
        (center[1] - 3000.0 / 6400.0).abs() < 0.02,
        "linearized level: {center:?}"
    );
    let mut bil_opts: RawDevelopOptions = RawDevelopOptions::default();
    bil_opts.set_demosaic(DemosaicAlgorithm::Bilinear);
    let bil: Rgba32FImage = Formats::decode_raw_with_options(&dng, &bil_opts).unwrap();
    assert_eq!(bil.dimensions(), (10, 8));
    let mut half_opts: RawDevelopOptions = RawDevelopOptions::default();
    half_opts
        .set_half_size(true)
        .set_demosaic(DemosaicAlgorithm::HalfSize);
    let half: Rgba32FImage = Formats::decode_raw_with_options(&dng, &half_opts).unwrap();
    assert_eq!(half.dimensions(), (5, 4));
}

#[test]
fn dng_color_matrix_calibration_maps_neutral_and_color_primaries() {
    let w: u32 = 16;
    let h: u32 = 16;
    let mut cfa: Vec<u8> = Vec::with_capacity((w * h * 2) as usize);
    for y in 0..h {
        for x in 0..w {
            let v: u16 = if y < 8 {
                2000
            } else if y % 2 == 0 && x % 2 == 0 {
                3200
            } else {
                400
            };
            cfa.extend_from_slice(&v.to_le_bytes());
        }
    }
    let xyz_d50_to_srgb: [i32; 9] = [31339, -16169, -4906, -9788, 19161, 335, 719, -2290, 14052];
    let cm_bytes: Vec<u8> = xyz_d50_to_srgb
        .into_iter()
        .flat_map(|n: i32| n.to_le_bytes().into_iter().chain(10000_i32.to_le_bytes()))
        .collect();
    let neutral: Vec<u8> = [(1_u32, 1_u32), (1, 1), (1, 1)]
        .into_iter()
        .flat_map(|(n, d): (u32, u32)| n.to_le_bytes().into_iter().chain(d.to_le_bytes()))
        .collect();
    let mut entries: Vec<(u16, u16, u32, Vec<u8>)> = vec![
        (0x0100, 4, 1, w.to_le_bytes().to_vec()),
        (0x0101, 4, 1, h.to_le_bytes().to_vec()),
        (0x0102, 3, 1, 16_u16.to_le_bytes().to_vec()),
        (0x0103, 3, 1, 1_u16.to_le_bytes().to_vec()),
        (0x0106, 3, 1, 32803_u16.to_le_bytes().to_vec()),
        (0x0111, 4, 1, 0_u32.to_le_bytes().to_vec()),
        (0x0115, 3, 1, 1_u16.to_le_bytes().to_vec()),
        (0x0117, 4, 1, (cfa.len() as u32).to_le_bytes().to_vec()),
        (0x828e, 1, 4, vec![0, 1, 1, 2]),
        (0xc61a, 3, 1, 0_u16.to_le_bytes().to_vec()),
        (0xc61d, 3, 1, 4000_u16.to_le_bytes().to_vec()),
        (0xc621, 10, 9, cm_bytes.clone()),
        (0xc622, 10, 9, cm_bytes),
        (0xc628, 5, 3, neutral),
        (0xc65a, 3, 1, 17_u16.to_le_bytes().to_vec()),
        (0xc65b, 3, 1, 21_u16.to_le_bytes().to_vec()),
    ];
    let head: Vec<u8> = build_tiff_le(&entries);
    for entry in &mut entries {
        if entry.0 == 0x0111 {
            entry.3 = (head.len() as u32).to_le_bytes().to_vec();
        }
    }
    let mut dng: Vec<u8> = build_tiff_le(&entries);
    dng.extend_from_slice(&cfa);
    let mut opts: RawDevelopOptions = RawDevelopOptions::default();
    opts.set_highlight_mode(RawHighlightMode::Compress);
    let img: Rgba32FImage = Formats::decode_raw_with_options(&dng, &opts).unwrap();
    let px: [f32; 4] = img.get_pixel(8, 3).0;
    assert!(
        (px[0] - px[1]).abs() < 0.03,
        "neutral color matrix R vs G: {px:?}"
    );
    assert!(
        (px[2] - px[1]).abs() < 0.03,
        "neutral color matrix B vs G: {px:?}"
    );
    assert!((px[1] - 0.5).abs() < 0.05, "neutral luminance: {px:?}");
    let red_px: [f32; 4] = img.get_pixel(8, 12).0;
    assert!(
        red_px[0] > 0.6 && red_px[1] < 0.25 && red_px[2] < 0.25,
        "red primary under ColorMatrix1: {red_px:?}"
    );
}

#[test]
fn webp_quality_controls_lossless_and_compressed_size() {
    let gradient: Rgba32FImage = Rgba32FImage::from_fn(64, 64, |x: u32, y: u32| {
        let r: f32 = ((x * 7 + y * 13) % 64) as f32 / 63.0;
        let g: f32 = ((x * 11 + y * 5) % 64) as f32 / 63.0;
        let b: f32 = ((x * 3 + y * 17) % 64) as f32 / 63.0;
        Rgba([r, g, b, 1.0])
    });
    let mut q100: ExportOptions = ExportOptions::default();
    q100.set_webp_quality(100);
    let lossless: Vec<u8> = Formats::encode_with_options(&gradient, "webp", &q100).unwrap();
    let mut q30: ExportOptions = ExportOptions::default();
    q30.set_webp_quality(30);
    let smaller: Vec<u8> = Formats::encode_with_options(&gradient, "webp", &q30).unwrap();
    assert!(
        smaller.len() < lossless.len(),
        "expected lower webp_quality to compress smaller: q30={} vs q100={}",
        smaller.len(),
        lossless.len()
    );
    let decoded: Vec<Rgba32FImage> = Formats::decode(&smaller, "webp").unwrap();
    assert_eq!(decoded[0].dimensions(), (64, 64));
    let mut bad: ExportOptions = ExportOptions::default();
    bad.set_webp_quality(0);
    assert!(Formats::encode_with_options(&gradient, "webp", &bad).is_err());
    bad.set_webp_quality(101);
    assert!(Formats::encode_with_options(&gradient, "webp", &bad).is_err());
}

#[test]
fn animated_gif_and_apng_roundtrip_frames_and_delays() {
    let f0: AnimationFrame = AnimationFrame::new(
        Rgba32FImage::from_pixel(4, 3, Rgba([1.0, 0.0, 0.0, 1.0])),
        100,
    )
    .unwrap();
    let f1: AnimationFrame = AnimationFrame::new(
        Rgba32FImage::from_pixel(4, 3, Rgba([0.0, 1.0, 0.0, 1.0])),
        200,
    )
    .unwrap();
    let f2: AnimationFrame = AnimationFrame::new(
        Rgba32FImage::from_pixel(4, 3, Rgba([0.0, 0.0, 1.0, 1.0])),
        300,
    )
    .unwrap();
    let frames: Vec<AnimationFrame> = vec![f0, f1, f2];
    let gif_bytes: Vec<u8> = Formats::encode_animation(&frames, "gif", 0).unwrap();
    let gif_decoded: Vec<AnimationFrame> = Formats::decode_animation(&gif_bytes, "gif").unwrap();
    assert_eq!(gif_decoded.len(), 3);
    assert_eq!(gif_decoded[0].get_delay_ms(), 100);
    assert_eq!(gif_decoded[1].get_delay_ms(), 200);
    assert_eq!(gif_decoded[2].get_delay_ms(), 300);
    assert!(gif_decoded[0].get_image().get_pixel(0, 0).0[0] > 0.9);
    assert!(gif_decoded[1].get_image().get_pixel(0, 0).0[1] > 0.9);
    assert!(gif_decoded[2].get_image().get_pixel(0, 0).0[2] > 0.9);
    let apng_bytes: Vec<u8> = Formats::encode_animation(&frames, "apng", 2).unwrap();
    let png_dec: PngDecoder<Cursor<&[u8]>> =
        PngDecoder::new(Cursor::new(apng_bytes.as_slice())).unwrap();
    assert!(png_dec.is_apng().unwrap());
    let apng_reader: ApngDecoder<Cursor<&[u8]>> = png_dec.apng().unwrap();
    assert!(matches!(
        apng_reader.loop_count(),
        LoopCount::Finite(count) if count == NonZeroU32::new(2).unwrap()
    ));
    let apng_decoded: Vec<AnimationFrame> = Formats::decode_animation(&apng_bytes, "apng").unwrap();
    assert_eq!(apng_decoded.len(), 3);
    assert_eq!(apng_decoded[0].get_delay_ms(), 100);
    assert_eq!(apng_decoded[1].get_delay_ms(), 200);
    assert_eq!(apng_decoded[2].get_delay_ms(), 300);
    assert_eq!(
        apng_decoded[0].get_image().get_pixel(1, 1).0,
        [1.0, 0.0, 0.0, 1.0]
    );
    assert_eq!(
        apng_decoded[1].get_image().get_pixel(1, 1).0,
        [0.0, 1.0, 0.0, 1.0]
    );
    assert_eq!(
        apng_decoded[2].get_image().get_pixel(1, 1).0,
        [0.0, 0.0, 1.0, 1.0]
    );
    let via_decode: Vec<Rgba32FImage> = Formats::decode(&apng_bytes, "png").unwrap();
    assert_eq!(via_decode.len(), 3);
}

#[test]
fn pdf_14_export_writes_valid_xref_and_flate_image_and_smask() {
    let img: Rgba32FImage = Rgba32FImage::from_fn(3, 2, |x: u32, y: u32| {
        Rgba([
            if x == 0 { 1.0 } else { 0.0 },
            if y == 1 { 1.0 } else { 0.0 },
            0.25,
            if x == 2 { 0.5 } else { 1.0 },
        ])
    });
    let pdf: Vec<u8> = Formats::encode_pdf(&img).unwrap();
    assert!(pdf.starts_with(b"%PDF-1.4\n"));
    let text: String = String::from_utf8_lossy(&pdf).into_owned();
    assert!(text.contains("/Subtype /Image"));
    assert!(text.contains("/Filter /FlateDecode"));
    assert!(text.contains("/SMask 6 0 R"));
    assert!(text.ends_with("%%EOF\n"));
    let startxref_pos: usize = text.rfind("startxref\n").unwrap();
    let xref_offset: usize = text[startxref_pos + 10..]
        .lines()
        .next()
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    assert!(pdf[xref_offset..].starts_with(b"xref\n0 7\n"));
    let obj4_entry: &str =
        str::from_utf8(&pdf[xref_offset + 9 + 4 * 20..xref_offset + 9 + 5 * 20]).unwrap();
    let obj4_off: usize = obj4_entry[..10].parse().unwrap();
    assert!(pdf[obj4_off..].starts_with(b"4 0 obj\n"));
    let stream_marker: &[u8] = b"stream\n";
    let stream_rel: usize = pdf[obj4_off..]
        .windows(stream_marker.len())
        .position(|w: &[u8]| w == stream_marker)
        .unwrap();
    let stream_start: usize = obj4_off + stream_rel + stream_marker.len();
    let endstream_marker: &[u8] = b"\nendstream";
    let stream_len: usize = pdf[stream_start..]
        .windows(endstream_marker.len())
        .position(|w: &[u8]| w == endstream_marker)
        .unwrap();
    let mut inflated: Vec<u8> = Vec::new();
    let mut zdec: ZlibDecoder<&[u8]> =
        ZlibDecoder::new(&pdf[stream_start..stream_start + stream_len]);
    let _: usize = zdec.read_to_end(&mut inflated).unwrap();
    assert_eq!(inflated.len(), 3 * 2 * 3);
    assert_eq!(inflated[0], 255);
    assert_eq!(inflated[1], 0);
}

#[test]
fn svg_export_embeds_lossless_png_data_uri_roundtripping_pixels() {
    let img: Rgba32FImage = Rgba32FImage::from_fn(4, 2, |x: u32, y: u32| {
        Rgba([x as f32 / 3.0, y as f32, 0.5, 0.75])
    });
    let svg_bytes: Vec<u8> = Formats::encode_svg(&img).unwrap();
    let svg: String = String::from_utf8(svg_bytes).unwrap();
    assert!(svg.contains("<svg "));
    assert!(svg.contains("width=\"4\""));
    assert!(svg.contains("height=\"2\""));
    let prefix: &str = "data:image/png;base64,";
    let start: usize = svg.find(prefix).unwrap() + prefix.len();
    let end: usize = svg[start..].find('"').unwrap() + start;
    let png_bytes: Vec<u8> = decode_base64(&svg[start..end]);
    let decoded: Vec<Rgba32FImage> = Formats::decode(&png_bytes, "png").unwrap();
    assert_eq!(decoded[0].dimensions(), (4, 2));
    assert!((decoded[0].get_pixel(3, 1).0[0] - 1.0).abs() < 1.0e-3);
    assert!((decoded[0].get_pixel(3, 1).0[1] - 1.0).abs() < 1.0e-3);
    assert!((decoded[0].get_pixel(3, 1).0[3] - 0.75).abs() < 0.01);
}

#[test]
fn xmp_sidecar_roundtrips_all_adobe_crs_and_dc_fields() {
    let mut xmp: XmpSidecar = XmpSidecar::default();
    xmp.set_rating(5)
        .set_label("Green".to_string())
        .set_creator("Ansel & Adams".to_string())
        .set_copyright("2026 <Darkroom>".to_string())
        .set_title("Half Dome \"Sunset\"".to_string())
        .set_description("Linear HDR capture".to_string())
        .set_keywords(vec!["landscape".to_string(), "yosemite".to_string()])
        .set_create_date("2026-12-27T15:05:00+08:00".to_string())
        .set_software("Darkroom 1.0".to_string())
        .set_exposure_ev(1.35)
        .set_temperature(5600)
        .set_tint(-8)
        .set_contrast(25)
        .set_highlights(-40)
        .set_shadows(35)
        .set_whites(15)
        .set_blacks(-10)
        .set_clarity(20)
        .set_vibrance(12)
        .set_saturation(5);
    let mut custom: BTreeMap<String, String> = BTreeMap::new();
    let _: Option<String> = custom.insert("darkroom:Preset".to_string(), "Cinematic".to_string());
    xmp.set_custom_tags(custom);
    let xml: String = xmp.to_xml();
    assert!(xml.contains("x:xmpmeta"));
    assert!(xml.contains("Ansel &amp; Adams"));
    let parsed: XmpSidecar = XmpSidecar::parse(&xml).unwrap();
    assert_eq!(parsed.get_rating(), 5);
    assert_eq!(parsed.get_label(), "Green");
    assert_eq!(parsed.get_creator(), "Ansel & Adams");
    assert_eq!(parsed.get_copyright(), "2026 <Darkroom>");
    assert_eq!(parsed.get_title(), "Half Dome \"Sunset\"");
    assert_eq!(parsed.get_description(), "Linear HDR capture");
    assert_eq!(
        parsed.get_keywords(),
        &vec!["landscape".to_string(), "yosemite".to_string()]
    );
    assert_eq!(parsed.get_create_date(), "2026-12-27T15:05:00+08:00");
    assert_eq!(parsed.get_software(), "Darkroom 1.0");
    assert!((parsed.get_exposure_ev() - 1.35).abs() < 1.0e-3);
    assert_eq!(parsed.get_temperature(), 5600);
    assert_eq!(parsed.get_tint(), -8);
    assert_eq!(parsed.get_contrast(), 25);
    assert_eq!(parsed.get_highlights(), -40);
    assert_eq!(parsed.get_shadows(), 35);
    assert_eq!(parsed.get_whites(), 15);
    assert_eq!(parsed.get_blacks(), -10);
    assert_eq!(parsed.get_clarity(), 20);
    assert_eq!(parsed.get_vibrance(), 12);
    assert_eq!(parsed.get_saturation(), 5);
    assert_eq!(
        parsed
            .get_custom_tags()
            .get("darkroom:Preset")
            .map(String::as_str),
        Some("Cinematic")
    );
    assert!(XmpSidecar::parse("<not-xmp/>").is_err());
}

#[test]
fn xmp_extract_element_ignores_tag_prefix_collision() {
    let xml: &str = "<x:xmpmeta xmlns:x=\"adobe:ns:meta/\"><rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\"><rdf:Description rdf:about=\"\"><dc:titleAlt><rdf:Alt><rdf:li>FAKE</rdf:li></rdf:Alt></dc:titleAlt><dc:title><rdf:Alt><rdf:li>REAL</rdf:li></rdf:Alt></dc:title><dc:description/><dc:description><rdf:Alt><rdf:li>BODY</rdf:li></rdf:Alt></dc:description></rdf:Description></rdf:RDF></x:xmpmeta>";
    let parsed: XmpSidecar = XmpSidecar::parse(xml).unwrap();
    assert_eq!(parsed.get_title(), "REAL");
    assert_eq!(parsed.get_description(), "BODY");
}

#[test]
fn metadata_extracts_expanded_exif_gps_and_iptc_while_camera_info_stays_private() {
    let gps_lat: Vec<u8> = [(37_u32, 1_u32), (46, 1), (2964, 100)]
        .into_iter()
        .flat_map(|(n, d): (u32, u32)| n.to_le_bytes().into_iter().chain(d.to_le_bytes()))
        .collect();
    let gps_lon: Vec<u8> = [(122_u32, 1_u32), (25, 1), (984, 100)]
        .into_iter()
        .flat_map(|(n, d): (u32, u32)| n.to_le_bytes().into_iter().chain(d.to_le_bytes()))
        .collect();
    let gps_alt: Vec<u8> = [155_u32, 10_u32]
        .into_iter()
        .flat_map(u32::to_le_bytes)
        .collect();
    let gps_ifd: Vec<u8> = build_tiff_le(&[
        (0x0001, 2, 2, b"N\0".to_vec()),
        (0x0002, 5, 3, gps_lat),
        (0x0003, 2, 2, b"W\0".to_vec()),
        (0x0004, 5, 3, gps_lon),
        (0x0005, 1, 1, vec![0]),
        (0x0006, 5, 1, gps_alt),
    ]);
    let exif_bias: Vec<u8> = [(-2_i32).to_le_bytes(), 3_i32.to_le_bytes()].concat();
    let exif_ifd: Vec<u8> = build_tiff_le(&[
        (0x9204, 10, 1, exif_bias),
        (0x9207, 3, 1, 5_u16.to_le_bytes().to_vec()),
        (0x9209, 3, 1, 1_u16.to_le_bytes().to_vec()),
        (0xa001, 3, 1, 1_u16.to_le_bytes().to_vec()),
        (0xa403, 3, 1, 0_u16.to_le_bytes().to_vec()),
        (0xa405, 3, 1, 50_u16.to_le_bytes().to_vec()),
    ]);
    let mut iptc: Vec<u8> = Vec::new();
    let push_iptc = |dst: &mut Vec<u8>, dataset: u8, val: &str| {
        dst.extend_from_slice(&[0x1C, 0x02, dataset]);
        dst.extend_from_slice(&(val.len() as u16).to_be_bytes());
        dst.extend_from_slice(val.as_bytes());
    };
    push_iptc(&mut iptc, 5, "Golden Gate");
    push_iptc(&mut iptc, 120, "Fog over bridge");
    push_iptc(&mut iptc, 80, "Jane Doe");
    push_iptc(&mut iptc, 116, "Copyright 2026");
    push_iptc(&mut iptc, 25, "bridge");
    push_iptc(&mut iptc, 25, "fog");
    push_iptc(&mut iptc, 90, "San Francisco");
    push_iptc(&mut iptc, 101, "USA");
    let mut root_entries: Vec<(u16, u16, u32, Vec<u8>)> = vec![
        (0x010f, 2, 6, b"Nikon\0".to_vec()),
        (0x0110, 2, 6, b"Z 7_2\0".to_vec()),
        (0x0112, 3, 1, 6_u16.to_le_bytes().to_vec()),
        (0x0131, 2, 9, b"Darkroom\0".to_vec()),
        (0x013b, 2, 9, b"Jane Doe\0".to_vec()),
        (0x8298, 2, 15, b"Copyright 2026\0".to_vec()),
        (0x83bb, 1, iptc.len() as u32, iptc),
        (0x8769, 4, 1, 0_u32.to_le_bytes().to_vec()),
        (0x8825, 4, 1, 0_u32.to_le_bytes().to_vec()),
    ];
    let root_base: Vec<u8> = build_tiff_le(&root_entries);
    let exif_off: u32 = root_base.len() as u32;
    let gps_off: u32 = exif_off + (exif_ifd.len() - 8) as u32;
    let shift_ifd = |ifd_tiff: &[u8], delta: u32| -> Vec<u8> {
        let mut slice: Vec<u8> = ifd_tiff[8..].to_vec();
        let count: usize = usize::from(u16::from_le_bytes([slice[0], slice[1]]));
        for i in 0..count {
            let e: usize = 2 + i * 12;
            let ft: u16 = u16::from_le_bytes([slice[e + 2], slice[e + 3]]);
            let cnt: u32 = u32::from_le_bytes(slice[e + 4..e + 8].try_into().unwrap());
            let sz: u32 = match ft {
                1 | 2 | 7 => 1,
                3 => 2,
                4 | 13 => 4,
                5 | 10 => 8,
                _ => 0,
            };
            if sz * cnt > 4 {
                let p: u32 = u32::from_le_bytes(slice[e + 8..e + 12].try_into().unwrap());
                let fixed: u32 = p - 8 + delta;
                slice[e + 8..e + 12].copy_from_slice(&fixed.to_le_bytes());
            }
        }
        slice
    };
    for entry in &mut root_entries {
        if entry.0 == 0x8769 {
            entry.3 = exif_off.to_le_bytes().to_vec();
        } else if entry.0 == 0x8825 {
            entry.3 = gps_off.to_le_bytes().to_vec();
        }
    }
    let mut tiff_bytes: Vec<u8> = build_tiff_le(&root_entries);
    tiff_bytes.extend_from_slice(&shift_ifd(&exif_ifd, exif_off));
    tiff_bytes.extend_from_slice(&shift_ifd(&gps_ifd, gps_off));
    let cam_only: Vec<(String, String)> = Formats::camera_info(&tiff_bytes);
    assert_eq!(
        cam_only,
        vec![("相机".to_string(), "Nikon Z 7_2".to_string())]
    );
    let meta: MediaMetadata = Formats::inspect_metadata(&tiff_bytes, "tif");
    assert_eq!(meta.get_software(), "Darkroom");
    assert_eq!(meta.get_artist(), "Jane Doe");
    assert_eq!(meta.get_copyright(), "Copyright 2026");
    assert_eq!(meta.get_orientation(), 6);
    assert_eq!(meta.get_focal_length_35mm(), "50 mm");
    assert_eq!(meta.get_metering_mode(), "Pattern");
    assert_eq!(meta.get_flash(), "Fired");
    assert_eq!(meta.get_white_balance_mode(), "Auto");
    assert_eq!(meta.get_color_space_tag(), "sRGB");
    assert!(meta.get_exposure_bias().starts_with("-0.67"));
    let lat: f64 = meta.gps_latitude().unwrap();
    let lon: f64 = meta.gps_longitude().unwrap();
    let alt: f64 = meta.gps_altitude_m().unwrap();
    assert!((lat - 37.7749).abs() < 1.0e-4, "lat={lat}");
    assert!((lon - (-122.4194)).abs() < 1.0e-4, "lon={lon}");
    assert!((alt - 15.5).abs() < 1.0e-3, "alt={alt}");
    assert_eq!(meta.get_iptc_title(), "Golden Gate");
    assert_eq!(meta.get_iptc_caption(), "Fog over bridge");
    assert_eq!(meta.get_iptc_creator(), "Jane Doe");
    assert_eq!(meta.get_iptc_copyright(), "Copyright 2026");
    assert_eq!(
        meta.get_iptc_keywords(),
        &vec!["bridge".to_string(), "fog".to_string()]
    );
    assert_eq!(meta.get_iptc_location(), "San Francisco, USA");
}

#[test]
fn fits_16bit_lossless_and_custom_header_preservation() {
    let codes: [u16; 6] = [0, 1, 32767, 32768, 65534, 65535];
    let img: Rgba32FImage = Rgba32FImage::from_fn(6, 1, |x: u32, _: u32| {
        let v: f32 = f32::from(codes[x as usize]) / 65535.0;
        Rgba([v, v, v, 1.0])
    });
    let mut headers: BTreeMap<String, String> = BTreeMap::new();
    let _: Option<String> = headers.insert("OBJECT".to_string(), "NGC 7000".to_string());
    let _: Option<String> = headers.insert("TELESCOP".to_string(), "FSQ-106".to_string());
    let _: Option<String> = headers.insert("EXPTIME".to_string(), "300.0".to_string());
    let _: Option<String> = headers.insert("FILTER".to_string(), "Ha 3nm".to_string());
    let _: Option<String> = headers.insert("BITPIX".to_string(), "999".to_string());
    let encoded: Vec<u8> =
        Formats::encode_fits_with_headers(&img, ExportBitDepth::Bits16, &headers).unwrap();
    let meta: MediaMetadata = Formats::inspect_metadata(&encoded, "fits");
    assert_eq!(meta.get_bit_depth(), 16);
    assert_eq!(
        meta.get_fits_headers().get("BITPIX").map(String::as_str),
        Some("16")
    );
    assert_eq!(
        meta.get_fits_headers().get("OBJECT").map(String::as_str),
        Some("NGC 7000")
    );
    assert_eq!(
        meta.get_fits_headers().get("TELESCOP").map(String::as_str),
        Some("FSQ-106")
    );
    assert_eq!(
        meta.get_fits_headers().get("EXPTIME").map(String::as_str),
        Some("300.0")
    );
    assert_eq!(
        meta.get_fits_headers().get("FILTER").map(String::as_str),
        Some("Ha 3nm")
    );
    let decoded: Vec<Rgba32FImage> = Formats::decode(&encoded, "fits").unwrap();
    for x in 0..6_u32 {
        let got_code: u16 = (decoded[0].get_pixel(x, 0).0[0] * 65535.0).round() as u16;
        assert_eq!(got_code, codes[x as usize], "16-bit code {x}");
    }
}

#[test]
fn fits_custom_header_preserves_escaped_single_quotes_and_clip_boundary() {
    let img: Rgba32FImage = Rgba32FImage::from_pixel(2, 2, Rgba([0.5, 0.5, 0.5, 1.0]));
    let mut headers: BTreeMap<String, String> = BTreeMap::new();
    let _: Option<String> = headers.insert("OBJECT".to_string(), "M31 'Andromeda'".to_string());
    let _: Option<String> = headers.insert("OBSERVER".to_string(), "O'Brien's Lab".to_string());
    let boundary_val: String = format!("{}'end", "a".repeat(65));
    let _: Option<String> = headers.insert("NOTES".to_string(), boundary_val);
    let encoded: Vec<u8> =
        Formats::encode_fits_with_headers(&img, ExportBitDepth::Bits16, &headers).unwrap();
    let meta: MediaMetadata = Formats::inspect_metadata(&encoded, "fits");
    assert_eq!(
        meta.get_fits_headers().get("OBJECT").map(String::as_str),
        Some("M31 'Andromeda'")
    );
    assert_eq!(
        meta.get_fits_headers().get("OBSERVER").map(String::as_str),
        Some("O'Brien's Lab")
    );
    assert_eq!(
        meta.get_fits_headers().get("NOTES").map(String::as_str),
        Some("a".repeat(65).as_str())
    );
}

#[test]
fn psd_psb_supports_8_16_32_bit_export_folder_groups_and_fill_opacity() {
    let base_img: Rgba32FImage = Rgba32FImage::from_pixel(4, 3, Rgba([0.2, 0.4, 0.8, 1.0]));
    let child_img: Rgba32FImage = Rgba32FImage::from_pixel(4, 3, Rgba([0.9, 0.1, 0.2, 1.0]));
    let empty_img: Rgba32FImage = Rgba32FImage::from_pixel(4, 3, Rgba([0.0, 0.0, 0.0, 0.0]));
    let divider_end: PsdLayer = PsdLayer::new(
        "</Layer group>".to_string(),
        true,
        1.0,
        PsdBlend::Normal,
        empty_img.clone(),
    )
    .unwrap()
    .with_section_divider(PsdSectionDivider::BoundingSectionDivider);
    let child: PsdLayer = PsdLayer::new(
        "Child 🎨".to_string(),
        true,
        0.8,
        PsdBlend::Multiply,
        child_img,
    )
    .unwrap()
    .with_fill_opacity(0.5)
    .unwrap()
    .with_clipped(true)
    .with_mask(vec![0.75; 12], true)
    .unwrap();
    let folder_open: PsdLayer = PsdLayer::new(
        "Group 1".to_string(),
        true,
        1.0,
        PsdBlend::Normal,
        empty_img,
    )
    .unwrap()
    .with_section_divider(PsdSectionDivider::OpenFolder)
    .with_section_pass_through(true);
    let base: PsdLayer =
        PsdLayer::new("Base".to_string(), true, 1.0, PsdBlend::Normal, base_img).unwrap();
    let layers: Vec<PsdLayer> = vec![base, divider_end, child, folder_open];
    for depth in [
        ExportBitDepth::Bits8,
        ExportBitDepth::Bits16,
        ExportBitDepth::Float32,
    ] {
        let psd: Vec<u8> = Formats::encode_psd_with_depth(&layers, depth).unwrap();
        let psb: Vec<u8> = Formats::encode_psb_with_depth(&layers, depth).unwrap();
        let expected_bits: u16 = match depth {
            ExportBitDepth::Bits8 => 8,
            ExportBitDepth::Bits16 => 16,
            ExportBitDepth::Float16 | ExportBitDepth::Float32 => 32,
        };
        assert_eq!(u16::from_be_bytes([psd[22], psd[23]]), expected_bits);
        assert_eq!(u16::from_be_bytes([psb[22], psb[23]]), expected_bits);
        assert_eq!(u16::from_be_bytes([psd[4], psd[5]]), 1);
        assert_eq!(u16::from_be_bytes([psb[4], psb[5]]), 2);
        for encoded in [psd, psb] {
            let decoded: Vec<PsdLayer> = Formats::decode_psd(&encoded).unwrap();
            assert_eq!(decoded.len(), 4);
            assert_eq!(
                decoded[1].get_section_divider(),
                PsdSectionDivider::BoundingSectionDivider
            );
            assert_eq!(decoded[2].get_name_ref(), "Child 🎨");
            assert!((decoded[2].get_fill_opacity() - 0.5).abs() < 0.01);
            assert!(decoded[2].get_clipped());
            assert_eq!(decoded[2].get_blend(), PsdBlend::Multiply);
            assert!(decoded[2].mask().is_some());
            assert_eq!(
                decoded[3].get_section_divider(),
                PsdSectionDivider::OpenFolder
            );
            assert!(decoded[3].get_section_pass_through());
            let tol: f32 = if depth == ExportBitDepth::Bits8 {
                0.02
            } else {
                0.001
            };
            let px: [f32; 4] = decoded[0].get_image().get_pixel(0, 0).0;
            assert!((px[0] - 0.2).abs() < tol, "depth={depth:?} px={px:?}");
            assert!((px[1] - 0.4).abs() < tol, "depth={depth:?} px={px:?}");
            assert!((px[2] - 0.8).abs() < tol, "depth={depth:?} px={px:?}");
        }
    }
}

#[test]
fn psd_imports_grayscale_cmyk_and_lab_modes_to_linear_rgba32f() {
    let gray_psd: Vec<u8> =
        build_psd_color_mode(2, 1, 8, 1, &[0, -1], &[vec![0, 255], vec![128, 255]]);
    let gray_layers: Vec<PsdLayer> = Formats::decode_psd(&gray_psd).unwrap();
    assert_eq!(gray_layers[0].get_image().get_pixel(0, 0).0[0], 0.0);
    assert!((gray_layers[0].get_image().get_pixel(0, 0).0[3] - 128.0 / 255.0).abs() < 0.005);
    assert_eq!(
        gray_layers[0].get_image().get_pixel(1, 0).0,
        [1.0, 1.0, 1.0, 1.0]
    );
    let cmyk_psd: Vec<u8> = build_psd_color_mode(
        3,
        1,
        8,
        4,
        &[0, 1, 2, 3, -1],
        &[
            vec![255, 0, 255],
            vec![255, 255, 255],
            vec![255, 255, 255],
            vec![255, 255, 0],
            vec![255, 255, 255],
        ],
    );
    let cmyk_layers: Vec<PsdLayer> = Formats::decode_psd(&cmyk_psd).unwrap();
    assert_eq!(
        cmyk_layers[0].get_image().get_pixel(0, 0).0,
        [1.0, 1.0, 1.0, 1.0]
    );
    assert_eq!(
        cmyk_layers[0].get_image().get_pixel(1, 0).0,
        [0.0, 1.0, 1.0, 1.0]
    );
    assert_eq!(
        cmyk_layers[0].get_image().get_pixel(2, 0).0,
        [0.0, 0.0, 0.0, 1.0]
    );
    let lab_psd: Vec<u8> = build_psd_color_mode(
        3,
        1,
        8,
        9,
        &[0, 1, 2, -1],
        &[
            vec![255, 0, 136],
            vec![128, 128, 208],
            vec![128, 128, 195],
            vec![255, 255, 255],
        ],
    );
    let lab_layers: Vec<PsdLayer> = Formats::decode_psd(&lab_psd).unwrap();
    let white: [f32; 4] = lab_layers[0].get_image().get_pixel(0, 0).0;
    let black: [f32; 4] = lab_layers[0].get_image().get_pixel(1, 0).0;
    let red: [f32; 4] = lab_layers[0].get_image().get_pixel(2, 0).0;
    assert!(
        (white[0] - 1.0).abs() < 0.02
            && (white[1] - 1.0).abs() < 0.02
            && (white[2] - 1.0).abs() < 0.02
    );
    assert!(black[0] < 0.01 && black[1] < 0.01 && black[2] < 0.01);
    assert!(
        red[0] > 0.6 && red[1] < 0.1 && red[2] < 0.1,
        "lab red={red:?}"
    );
}

#[cfg(all(feature = "rawler", not(target_arch = "wasm32")))]
#[test]
fn real_nikon_nef_full_half_size_demosaic_and_metadata_benchmark() {
    let nef_path: &Path = Path::new("/Users/vshengbro/Pictures/Nikon Transfer 2/003/DSC_0148.NEF");
    if !nef_path.exists() {
        return;
    }
    let bytes: Vec<u8> = fs::read(nef_path).unwrap();
    let meta: MediaMetadata = Formats::inspect_metadata(&bytes, "nef");
    assert!(!meta.get_camera().is_empty());
    assert!(meta.get_width() >= 8000 && meta.get_height() >= 5000);
    let t0: Instant = Instant::now();
    let full: Rgba32FImage =
        Formats::decode_raw_with_options(&bytes, &RawDevelopOptions::default()).unwrap();
    let full_ms: f64 = t0.elapsed().as_secs_f64() * 1000.0;
    let mut half_opts: RawDevelopOptions = RawDevelopOptions::default();
    half_opts
        .set_half_size(true)
        .set_demosaic(DemosaicAlgorithm::HalfSize);
    let t1: Instant = Instant::now();
    let half: Rgba32FImage = Formats::decode_raw_with_options(&bytes, &half_opts).unwrap();
    let half_ms: f64 = t1.elapsed().as_secs_f64() * 1000.0;
    assert!((half.width() as i64 - (full.width() / 2) as i64).abs() <= 4);
    assert!((half.height() as i64 - (full.height() / 2) as i64).abs() <= 4);
    let mut rcd_opts: RawDevelopOptions = RawDevelopOptions::default();
    rcd_opts
        .set_demosaic(DemosaicAlgorithm::Rcd)
        .set_highlight_mode(RawHighlightMode::Compress);
    let t2: Instant = Instant::now();
    let rcd: Rgba32FImage = Formats::decode_raw_with_options(&bytes, &rcd_opts).unwrap();
    let rcd_ms: f64 = t2.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(rcd.dimensions(), full.dimensions());
    let t3: Instant = Instant::now();
    let preview: RgbaImage = Formats::preview(&full, 1024);
    let preview_ms: f64 = t3.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(preview.width().max(preview.height()), 1024);
    println!(
        "DSC_0148.NEF ({}x{}): full={full_ms:.2}ms half_size={half_ms:.2}ms ({}x{}, {:.2}x speedup) rcd={rcd_ms:.2}ms preview45MP->1024={preview_ms:.2}ms",
        full.width(),
        full.height(),
        half.width(),
        half.height(),
        full_ms / half_ms.max(0.01)
    );
}

#[test]
fn wave1_io_throughput_benchmark() {
    let img4k: Rgba32FImage = Rgba32FImage::from_fn(3840, 2160, |x: u32, y: u32| {
        Rgba([
            (x % 256) as f32 / 255.0,
            (y % 256) as f32 / 255.0,
            ((x + y) % 256) as f32 / 255.0,
            1.0,
        ])
    });
    let img2k: Rgba32FImage = Rgba32FImage::from_fn(1920, 1080, |x: u32, y: u32| {
        Rgba([
            (x % 256) as f32 / 255.0,
            (y % 256) as f32 / 255.0,
            ((x + y) % 256) as f32 / 255.0,
            1.0,
        ])
    });
    let t0: Instant = Instant::now();
    let prev: RgbaImage = Formats::preview(&img4k, 1024);
    let prev_ms: f64 = t0.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(prev.width(), 1024);
    let t1: Instant = Instant::now();
    let png16: Vec<u8> = Formats::encode(&img2k, "png").unwrap();
    let png16_enc_ms: f64 = t1.elapsed().as_secs_f64() * 1000.0;
    let t2: Instant = Instant::now();
    let png16_dec: Vec<Rgba32FImage> = Formats::decode(&png16, "png").unwrap();
    let png16_dec_ms: f64 = t2.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(png16_dec[0].dimensions(), (1920, 1080));
    let t3: Instant = Instant::now();
    let jpg4k: Vec<u8> = Formats::encode(&img4k, "jpg").unwrap();
    let jpg4k_enc_ms: f64 = t3.elapsed().as_secs_f64() * 1000.0;
    let t4: Instant = Instant::now();
    let jpg4k_dec: Vec<Rgba32FImage> = Formats::decode(&jpg4k, "jpg").unwrap();
    let jpg4k_dec_ms: f64 = t4.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(jpg4k_dec[0].dimensions(), (3840, 2160));
    let t5: Instant = Instant::now();
    let fits2k: Vec<u8> = Formats::encode(&img2k, "fits").unwrap();
    let fits_enc_ms: f64 = t5.elapsed().as_secs_f64() * 1000.0;
    let t6: Instant = Instant::now();
    let fits_dec: Vec<Rgba32FImage> = Formats::decode(&fits2k, "fits").unwrap();
    let fits_dec_ms: f64 = t6.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(fits_dec[0].dimensions(), (1920, 1080));
    let l0: PsdLayer =
        PsdLayer::new("bg".to_string(), true, 1.0, PsdBlend::Normal, img2k.clone()).unwrap();
    let l1: PsdLayer =
        PsdLayer::new("top".to_string(), true, 0.7, PsdBlend::Multiply, img2k).unwrap();
    let t7: Instant = Instant::now();
    let psd2k: Vec<u8> = Formats::encode_psd(&[l0, l1]).unwrap();
    let psd_enc_ms: f64 = t7.elapsed().as_secs_f64() * 1000.0;
    let t8: Instant = Instant::now();
    let psd_dec: Vec<PsdLayer> = Formats::decode_psd(&psd2k).unwrap();
    let psd_dec_ms: f64 = t8.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(psd_dec.len(), 2);
    println!(
        "BENCH: preview4K->1024={prev_ms:.2}ms | PNG16_2K enc={png16_enc_ms:.2}ms dec={png16_dec_ms:.2}ms | JPG4K enc={jpg4k_enc_ms:.2}ms dec={jpg4k_dec_ms:.2}ms | FITS2K enc={fits_enc_ms:.2}ms dec={fits_dec_ms:.2}ms | PSD2L2K enc={psd_enc_ms:.2}ms dec={psd_dec_ms:.2}ms"
    );
}
