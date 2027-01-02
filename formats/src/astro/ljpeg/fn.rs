use super::*;

/// Read a big-endian `u16` from a JPEG segment buffer.
///
/// # Arguments
/// - `&[u8]` - Source byte slice.
/// - `usize` - Starting offset.
///
/// # Returns
/// `Result<u16, String>` - Decoded big-endian word or a marker error.
fn ljpeg_u16(bytes: &[u8], off: usize) -> Result<u16, String> {
    let raw: [u8; 2] = bytes
        .get(off..off + 2)
        .ok_or_else(|| LJPEG_ERROR_MARKER.to_string())?
        .try_into()
        .map_err(|_| LJPEG_ERROR_MARKER.to_string())?;
    Ok(u16::from_be_bytes(raw))
}

/// Extend a decoded Lossless JPEG Huffman difference value per ITU-T T.81 Table H.2.
///
/// # Arguments
/// - `u8` - Bit-length category `ssss` in `0..=16`.
/// - `&mut LjpegBitReader<'_>` - Entropy bitstream reader.
///
/// # Returns
/// `Result<i32, String>` - Signed prediction residual.
fn ljpeg_read_diff(ssss: u8, reader: &mut LjpegBitReader<'_>) -> Result<i32, String> {
    match ssss {
        0 => Ok(0),
        16 => Ok(-32_768),
        1..=15 => {
            let n: u32 = u32::from(ssss);
            let bits: i32 = reader.read_bits(n)? as i32;
            let threshold: i32 = 1 << (n - 1);
            if bits < threshold {
                Ok(bits - ((1 << n) - 1))
            } else {
                Ok(bits)
            }
        }
        _ => Err(LJPEG_ERROR_DATA.to_string()),
    }
}

/// Decompress an ITU-T T.81 Lossless JPEG (SOF3) payload into interleaved 16-bit samples.
///
/// # Arguments
/// - `&[u8]` - Complete Lossless JPEG byte stream starting with `0xFFD8`.
///
/// # Returns
/// `Result<LjpegFrame, String>` - Decoded sensor frame or a descriptive error.
pub(crate) fn decode_ljpeg_sof3(bytes: &[u8]) -> Result<LjpegFrame, String> {
    if bytes.len() < 4 || bytes[0] != 0xFF || bytes[1] != LJPEG_MARKER_SOI {
        return Err(LJPEG_ERROR_MARKER.to_string());
    }
    let mut pos: usize = 2;
    let mut tables: [Option<LjpegHuffTable>; 4] = [None, None, None, None];
    let mut precision: u8 = 0;
    let mut height: usize = 0;
    let mut width: usize = 0;
    let mut components: usize = 0;
    let mut comp_ids: Vec<u8> = Vec::new();
    let mut restart_interval: usize = 0;
    let mut scan_table_ids: Vec<usize> = Vec::new();
    let mut predictor: u8 = 1;
    let mut point_transform: u8 = 0;
    let mut scan_start: Option<usize> = None;
    while pos + 1 < bytes.len() {
        if bytes[pos] != 0xFF {
            return Err(LJPEG_ERROR_MARKER.to_string());
        }
        while pos < bytes.len() && bytes[pos] == 0xFF {
            pos += 1;
        }
        if pos >= bytes.len() {
            return Err(LJPEG_ERROR_MARKER.to_string());
        }
        let marker: u8 = bytes[pos];
        pos += 1;
        if marker == LJPEG_MARKER_EOI {
            break;
        }
        if marker == 0x00
            || marker == 0x01
            || (LJPEG_MARKER_RST0..=LJPEG_MARKER_RST7).contains(&marker)
        {
            continue;
        }
        let seg_len: usize = usize::from(ljpeg_u16(bytes, pos)?);
        if seg_len < 2 || pos + seg_len > bytes.len() {
            return Err(LJPEG_ERROR_MARKER.to_string());
        }
        let seg: &[u8] = &bytes[pos + 2..pos + seg_len];
        pos += seg_len;
        match marker {
            LJPEG_MARKER_DHT => {
                let mut off: usize = 0;
                while off < seg.len() {
                    if off + 17 > seg.len() {
                        return Err(LJPEG_ERROR_TABLE.to_string());
                    }
                    let tc_th: u8 = seg[off];
                    let tc: u8 = tc_th >> 4;
                    let th: usize = usize::from(tc_th & 0x0F);
                    if tc != 0 || th >= 4 {
                        return Err(LJPEG_ERROR_TABLE.to_string());
                    }
                    let counts: [u8; 16] = seg[off + 1..off + 17]
                        .try_into()
                        .map_err(|_| LJPEG_ERROR_TABLE.to_string())?;
                    let total_syms: usize = counts.iter().map(|&c: &u8| usize::from(c)).sum();
                    if off + 17 + total_syms > seg.len() {
                        return Err(LJPEG_ERROR_TABLE.to_string());
                    }
                    let syms: &[u8] = &seg[off + 17..off + 17 + total_syms];
                    tables[th] = Some(LjpegHuffTable::build(&counts, syms)?);
                    off += 17 + total_syms;
                }
            }
            LJPEG_MARKER_SOF3 => {
                if seg.len() < 6 {
                    return Err(LJPEG_ERROR_PARAMS.to_string());
                }
                precision = seg[0];
                height = usize::from(ljpeg_u16(seg, 1)?);
                width = usize::from(ljpeg_u16(seg, 3)?);
                components = usize::from(seg[5]);
                if !(2..=16).contains(&precision)
                    || width == 0
                    || height == 0
                    || !(1..=4).contains(&components)
                    || seg.len() < 6 + components * 3
                {
                    return Err(LJPEG_ERROR_PARAMS.to_string());
                }
                comp_ids.clear();
                for c in 0..components {
                    comp_ids.push(seg[6 + c * 3]);
                }
            }
            LJPEG_MARKER_DRI => {
                if seg.len() < 2 {
                    return Err(LJPEG_ERROR_MARKER.to_string());
                }
                restart_interval = usize::from(ljpeg_u16(seg, 0)?);
            }
            LJPEG_MARKER_SOS => {
                if seg.is_empty() || components == 0 {
                    return Err(LJPEG_ERROR_PARAMS.to_string());
                }
                let ns: usize = usize::from(seg[0]);
                if ns != components || seg.len() < 1 + ns * 2 + 3 {
                    return Err(LJPEG_ERROR_PARAMS.to_string());
                }
                scan_table_ids.clear();
                for c in 0..ns {
                    let td: usize = usize::from(seg[1 + c * 2 + 1] >> 4);
                    if td >= 4 || tables[td].is_none() {
                        return Err(LJPEG_ERROR_TABLE.to_string());
                    }
                    scan_table_ids.push(td);
                }
                predictor = seg[1 + ns * 2];
                point_transform = seg[1 + ns * 2 + 2] & 0x0F;
                if !(1..=7).contains(&predictor) || point_transform >= precision {
                    return Err(LJPEG_ERROR_PARAMS.to_string());
                }
                scan_start = Some(pos);
                break;
            }
            _ => {}
        }
    }
    let start: usize = scan_start.ok_or_else(|| LJPEG_ERROR_MARKER.to_string())?;
    let total_samples: usize = width
        .checked_mul(height)
        .and_then(|v: usize| v.checked_mul(components))
        .ok_or_else(|| LJPEG_ERROR_PARAMS.to_string())?;
    if total_samples > MAX_PIXELS * 4 {
        return Err(FORMAT_ERROR_MEMORY.to_string());
    }
    let mut raw: Vec<u16> = vec![0; total_samples];
    let mut reader: LjpegBitReader<'_> = LjpegBitReader::new(&bytes[start..]);
    let default_pred: i32 = 1_i32 << (precision - point_transform - 1);
    let mut mcu_index: usize = 0;
    let mut row_start_in_restart: usize = 0;
    for y in 0..height {
        for x in 0..width {
            let restart_here: bool =
                restart_interval > 0 && mcu_index > 0 && mcu_index.is_multiple_of(restart_interval);
            if restart_here {
                reader.consume_restart_marker();
                row_start_in_restart = y;
            }
            for c in 0..components {
                let table: &LjpegHuffTable = tables[scan_table_ids[c]]
                    .as_ref()
                    .ok_or_else(|| LJPEG_ERROR_TABLE.to_string())?;
                let ssss: u8 = table.decode(&mut reader)?;
                let diff: i32 = ljpeg_read_diff(ssss, &mut reader)?;
                let pred: i32 = if (x == 0 && y == row_start_in_restart) || restart_here {
                    default_pred
                } else if y == row_start_in_restart {
                    i32::from(raw[(y * width + (x - 1)) * components + c])
                } else if x == 0 {
                    i32::from(raw[((y - 1) * width + x) * components + c])
                } else {
                    let ra: i32 = i32::from(raw[(y * width + (x - 1)) * components + c]);
                    let rb: i32 = i32::from(raw[((y - 1) * width + x) * components + c]);
                    let rc: i32 = i32::from(raw[((y - 1) * width + (x - 1)) * components + c]);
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
                raw[(y * width + x) * components + c] = pred.wrapping_add(diff) as u16;
            }
            mcu_index += 1;
        }
    }
    if point_transform > 0 {
        let shift: u32 = u32::from(point_transform);
        for sample in &mut raw {
            *sample = sample.wrapping_shl(shift);
        }
    }
    Ok(LjpegFrame {
        width,
        height,
        components,
        precision,
        samples: raw,
    })
}
