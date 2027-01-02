use super::*;

/// Read an endian-aware `u16` from TIFF bytes at `off` with checked bounds.
///
/// # Arguments
/// - `&[u8]` - Source byte slice.
/// - `usize` - Byte offset.
/// - `bool` - True for little-endian (`II`), false for big-endian (`MM`).
///
/// # Returns
/// `Option<u16>` - Decoded 16-bit integer when within bounds.
fn tiff_u16(bytes: &[u8], off: usize, little: bool) -> Option<u16> {
    let raw: [u8; 2] = bytes.get(off..off.checked_add(2)?)?.try_into().ok()?;
    Some(if little {
        u16::from_le_bytes(raw)
    } else {
        u16::from_be_bytes(raw)
    })
}

/// Read an endian-aware `u32` from TIFF bytes at `off` with checked bounds.
///
/// # Arguments
/// - `&[u8]` - Source byte slice.
/// - `usize` - Byte offset.
/// - `bool` - True for little-endian (`II`), false for big-endian (`MM`).
///
/// # Returns
/// `Option<u32>` - Decoded 32-bit integer when within bounds.
fn tiff_u32(bytes: &[u8], off: usize, little: bool) -> Option<u32> {
    let raw: [u8; 4] = bytes.get(off..off.checked_add(4)?)?.try_into().ok()?;
    Some(if little {
        u32::from_le_bytes(raw)
    } else {
        u32::from_be_bytes(raw)
    })
}

/// Read an endian-aware `u64` from BigTIFF bytes at `off` with checked bounds.
///
/// # Arguments
/// - `&[u8]` - Source byte slice.
/// - `usize` - Byte offset.
/// - `bool` - True for little-endian (`II`), false for big-endian (`MM`).
///
/// # Returns
/// `Option<u64>` - Decoded 64-bit integer when within bounds.
fn tiff_u64(bytes: &[u8], off: usize, little: bool) -> Option<u64> {
    let raw: [u8; 8] = bytes.get(off..off.checked_add(8)?)?.try_into().ok()?;
    Some(if little {
        u64::from_le_bytes(raw)
    } else {
        u64::from_be_bytes(raw)
    })
}

/// Compress one strip byte buffer with TIFF 6.0 PackBits run-length encoding.
///
/// # Arguments
/// - `&[u8]` - Uncompressed strip bytes.
///
/// # Returns
/// `Vec<u8>` - PackBits-compressed bytes.
fn packbits_encode_strip(raw: &[u8]) -> Vec<u8> {
    let len: usize = raw.len();
    let mut out: Vec<u8> = Vec::with_capacity(len + (len >> 6) + 8);
    let mut pos: usize = 0;
    while pos < len {
        let b0: u8 = raw[pos];
        if pos + 2 < len && raw[pos + 1] == b0 && raw[pos + 2] == b0 {
            let mut run: usize = 3;
            let max_run: usize = (len - pos).min(128);
            while run < max_run && raw[pos + run] == b0 {
                run += 1;
            }
            out.push((257 - run) as u8);
            out.push(b0);
            pos += run;
            continue;
        }
        let start: usize = pos;
        pos += 1;
        let limit: usize = (start + 128).min(len);
        while pos < limit {
            if pos + 2 < len && raw[pos] == raw[pos + 1] && raw[pos] == raw[pos + 2] {
                break;
            }
            pos += 1;
        }
        let lit: &[u8] = &raw[start..pos];
        out.push((lit.len() - 1) as u8);
        out.extend_from_slice(lit);
    }
    out
}

/// Decompress one TIFF PackBits strip into an exact-length output buffer.
///
/// # Arguments
/// - `&[u8]` - Compressed PackBits bytes.
/// - `usize` - Exact expected uncompressed byte count.
///
/// # Returns
/// `Result<Vec<u8>, String>` - Decompressed strip bytes or a stream error.
fn packbits_decode_strip(src: &[u8], expected: usize) -> Result<Vec<u8>, String> {
    let mut out: Vec<u8> = Vec::with_capacity(expected);
    let mut pos: usize = 0;
    while pos < src.len() && out.len() < expected {
        let ctrl: u8 = src[pos];
        pos += 1;
        match ctrl {
            0..=127 => {
                let count: usize = usize::from(ctrl) + 1;
                let end_src: usize = pos
                    .checked_add(count)
                    .ok_or_else(|| TIFF_ERROR_COMPRESSION.to_string())?;
                if end_src > src.len() || out.len() + count > expected {
                    return Err(TIFF_ERROR_COMPRESSION.to_string());
                }
                out.extend_from_slice(&src[pos..end_src]);
                pos = end_src;
            }
            128 => {}
            129..=255 => {
                let count: usize = 257 - usize::from(ctrl);
                if pos >= src.len() || out.len() + count > expected {
                    return Err(TIFF_ERROR_COMPRESSION.to_string());
                }
                let val: u8 = src[pos];
                pos += 1;
                out.resize(out.len() + count, val);
            }
        }
    }
    if out.len() != expected {
        return Err(TIFF_ERROR_COMPRESSION.to_string());
    }
    Ok(out)
}

/// Apply TIFF horizontal differencing predictor (`Predictor = 2`) in place for 8-bit or 16-bit LE rows.
///
/// # Arguments
/// - `&mut [u8]` - Strip pixel bytes in little-endian order.
/// - `usize` - Image width in pixels.
/// - `usize` - Samples per pixel (`4` for RGBA).
/// - `bool` - True for 16-bit samples, false for 8-bit samples.
///
/// # Returns
/// `()` - Encodes horizontal differences in place.
fn apply_tiff_horizontal_diff_le(data: &mut [u8], width: usize, spp: usize, is_16bit: bool) {
    if is_16bit {
        let row_bytes: usize = width * spp * 2;
        for row in data.chunks_exact_mut(row_bytes) {
            let samples: &mut [[u8; 2]] = row.as_chunks_mut::<2>().0;
            for idx in (spp..samples.len()).rev() {
                let cur: u16 = u16::from_le_bytes(samples[idx]);
                let prev: u16 = u16::from_le_bytes(samples[idx - spp]);
                samples[idx] = cur.wrapping_sub(prev).to_le_bytes();
            }
        }
    } else {
        let row_bytes: usize = width * spp;
        for row in data.chunks_exact_mut(row_bytes) {
            for idx in (spp..row.len()).rev() {
                row[idx] = row[idx].wrapping_sub(row[idx - spp]);
            }
        }
    }
}

/// Apply Adobe Tech Note 3 floating-point horizontal predictor (`Predictor = 3`) on 32-bit LE float rows.
///
/// # Arguments
/// - `&[u8]` - Little-endian IEEE-754 `f32` strip bytes.
/// - `usize` - Image width in pixels.
/// - `usize` - Samples per pixel (`4` for RGBA).
///
/// # Returns
/// `Vec<u8>` - Byte-shuffled and delta-encoded strip bytes.
fn apply_tiff_float_predictor_le(data: &[u8], width: usize, spp: usize) -> Vec<u8> {
    let row_samples: usize = width * spp;
    let row_bytes: usize = row_samples * 4;
    let mut out: Vec<u8> = vec![0; data.len()];
    for (dst_row, src_row) in out
        .chunks_exact_mut(row_bytes)
        .zip(data.chunks_exact(row_bytes))
    {
        for (sample_idx, le_bytes) in src_row.as_chunks::<4>().0.iter().enumerate() {
            dst_row[sample_idx] = le_bytes[3];
            dst_row[row_samples + sample_idx] = le_bytes[2];
            dst_row[row_samples * 2 + sample_idx] = le_bytes[1];
            dst_row[row_samples * 3 + sample_idx] = le_bytes[0];
        }
        for idx in (spp..row_bytes).rev() {
            dst_row[idx] = dst_row[idx].wrapping_sub(dst_row[idx - spp]);
        }
    }
    out
}

/// Undo TIFF horizontal differencing predictor (`Predictor = 2`) in place for 8-bit or 16-bit rows.
///
/// # Arguments
/// - `&mut [u8]` - Decoded strip bytes in file endianness.
/// - `usize` - Image width in pixels.
/// - `usize` - Samples per pixel in this strip.
/// - `u16` - Bits per sample (`8` or `16`).
/// - `bool` - True for little-endian TIFF, false for big-endian.
///
/// # Returns
/// `()` - Restores pixel samples in place.
fn undo_tiff_horizontal_diff(data: &mut [u8], width: usize, spp: usize, bits: u16, little: bool) {
    if bits == 16 {
        let row_bytes: usize = width * spp * 2;
        for row in data.chunks_exact_mut(row_bytes) {
            let samples: &mut [[u8; 2]] = row.as_chunks_mut::<2>().0;
            for idx in spp..samples.len() {
                let cur: u16 = if little {
                    u16::from_le_bytes(samples[idx])
                } else {
                    u16::from_be_bytes(samples[idx])
                };
                let prev: u16 = if little {
                    u16::from_le_bytes(samples[idx - spp])
                } else {
                    u16::from_be_bytes(samples[idx - spp])
                };
                let sum: u16 = cur.wrapping_add(prev);
                samples[idx] = if little {
                    sum.to_le_bytes()
                } else {
                    sum.to_be_bytes()
                };
            }
        }
    } else if bits == 8 {
        let row_bytes: usize = width * spp;
        for row in data.chunks_exact_mut(row_bytes) {
            for idx in spp..row.len() {
                row[idx] = row[idx].wrapping_add(row[idx - spp]);
            }
        }
    }
}

/// Undo Adobe Tech Note 3 floating-point predictor (`Predictor = 3`) into file-endian IEEE `f32` bytes.
///
/// # Arguments
/// - `&mut [u8]` - Decompressed strip bytes restored in place.
/// - `usize` - Image width in pixels.
/// - `usize` - Samples per pixel in this strip.
/// - `bool` - True to write little-endian output bytes, false for big-endian.
///
/// # Returns
/// `()` - Reconstructs float byte order in place.
fn undo_tiff_float_predictor(data: &mut [u8], width: usize, spp: usize, little: bool) {
    let row_samples: usize = width * spp;
    let row_bytes: usize = row_samples * 4;
    let mut scratch: Vec<u8> = vec![0; row_bytes];
    for row in data.chunks_exact_mut(row_bytes) {
        for idx in spp..row_bytes {
            row[idx] = row[idx].wrapping_add(row[idx - spp]);
        }
        for sample_idx in 0..row_samples {
            let b3: u8 = row[sample_idx];
            let b2: u8 = row[row_samples + sample_idx];
            let b1: u8 = row[row_samples * 2 + sample_idx];
            let b0: u8 = row[row_samples * 3 + sample_idx];
            let base: usize = sample_idx * 4;
            if little {
                scratch[base] = b0;
                scratch[base + 1] = b1;
                scratch[base + 2] = b2;
                scratch[base + 3] = b3;
            } else {
                scratch[base] = b3;
                scratch[base + 1] = b2;
                scratch[base + 2] = b1;
                scratch[base + 3] = b0;
            }
        }
        row.copy_from_slice(&scratch);
    }
}

/// Convert one horizontal strip of linear RGBA32F pixels into packed little-endian RGBA bytes.
///
/// # Arguments
/// - `&[[f32; 4]]` - Complete image pixel slice.
/// - `usize` - Image width in pixels.
/// - `usize` - Starting row `y0`.
/// - `usize` - Exclusive ending row `y1`.
/// - `ExportBitDepth` - Target TIFF bit depth (`Bits8`, `Bits16`, or `Float32`).
///
/// # Returns
/// `Vec<u8>` - Packed little-endian RGBA bytes for rows `y0..y1`.
fn convert_tiff_strip_le(
    pixels: &[[f32; 4]],
    width: usize,
    y0: usize,
    y1: usize,
    bit_depth: ExportBitDepth,
) -> Vec<u8> {
    let rows: usize = y1 - y0;
    let slice: &[[f32; 4]] = &pixels[y0 * width..y1 * width];
    match bit_depth {
        ExportBitDepth::Bits8 => {
            let lut: &[u8] = linear_to_srgb_u8_lut();
            let lut_max: usize = SRGB_U16_LUT_LEN - 1;
            let mut out: Vec<u8> = vec![0; rows * width * 4];
            for (dst, px) in out.as_chunks_mut::<4>().0.iter_mut().zip(slice.iter()) {
                dst[0] = lut[((px[0].clamp(0.0, 1.0) * 65_535.0).round() as usize).min(lut_max)];
                dst[1] = lut[((px[1].clamp(0.0, 1.0) * 65_535.0).round() as usize).min(lut_max)];
                dst[2] = lut[((px[2].clamp(0.0, 1.0) * 65_535.0).round() as usize).min(lut_max)];
                dst[3] = (px[3].clamp(0.0, 1.0) * 255.0).round() as u8;
            }
            out
        }
        ExportBitDepth::Bits16 => {
            let table: &[f64] = srgb_u16_curve_table();
            let mut out: Vec<u8> = vec![0; rows * width * 8];
            for (dst, px) in out.as_chunks_mut::<8>().0.iter_mut().zip(slice.iter()) {
                let r: [u8; 2] = linear_to_srgb_u16(px[0], table).to_le_bytes();
                let g: [u8; 2] = linear_to_srgb_u16(px[1], table).to_le_bytes();
                let b: [u8; 2] = linear_to_srgb_u16(px[2], table).to_le_bytes();
                let a: [u8; 2] = quantize_u16(f64::from(px[3].clamp(0.0, 1.0))).to_le_bytes();
                dst[0] = r[0];
                dst[1] = r[1];
                dst[2] = g[0];
                dst[3] = g[1];
                dst[4] = b[0];
                dst[5] = b[1];
                dst[6] = a[0];
                dst[7] = a[1];
            }
            out
        }
        ExportBitDepth::Float16 | ExportBitDepth::Float32 => {
            let mut out: Vec<u8> = vec![0; rows * width * 16];
            for (dst, px) in out.as_chunks_mut::<16>().0.iter_mut().zip(slice.iter()) {
                dst[0..4].copy_from_slice(&px[0].to_le_bytes());
                dst[4..8].copy_from_slice(&px[1].to_le_bytes());
                dst[8..12].copy_from_slice(&px[2].to_le_bytes());
                dst[12..16].copy_from_slice(&px[3].to_le_bytes());
            }
            out
        }
    }
}

/// Encode all strips of one TIFF page in parallel with the requested bit depth and compression.
///
/// # Arguments
/// - `&Rgba32FImage` - Validated linear RGBA32F page image.
/// - `ExportBitDepth` - Target storage bit depth.
/// - `TiffCompression` - Compression mode (`Uncompressed`, `PackBits`, or `Deflate`).
///
/// # Returns
/// `Result<TiffEncodedPage, String>` - Encoded page geometry and strip payloads or an error.
fn encode_tiff_page_strips(
    image: &Rgba32FImage,
    bit_depth: ExportBitDepth,
    compression: TiffCompression,
) -> Result<TiffEncodedPage, String> {
    let width: u32 = image.width();
    let height: u32 = image.height();
    let w: usize = width as usize;
    let h: usize = height as usize;
    let rows_per_strip: u32 = TIFF_STRIP_ROWS.min(height).max(1);
    let rps: usize = rows_per_strip as usize;
    let num_strips: usize = h.div_ceil(rps);
    let pixels: &[[f32; 4]] = image.as_raw().as_chunks::<4>().0;
    let strips: Vec<Vec<u8>> = (0..num_strips)
        .into_par_iter()
        .map(|strip_idx: usize| -> Result<Vec<u8>, String> {
            let y0: usize = strip_idx * rps;
            let y1: usize = (y0 + rps).min(h);
            let mut raw: Vec<u8> = convert_tiff_strip_le(pixels, w, y0, y1, bit_depth);
            match compression {
                TiffCompression::Uncompressed => Ok(raw),
                TiffCompression::PackBits => Ok(packbits_encode_strip(&raw)),
                TiffCompression::Deflate => {
                    let pre: Vec<u8> = match bit_depth {
                        ExportBitDepth::Bits8 => {
                            apply_tiff_horizontal_diff_le(&mut raw, w, 4, false);
                            raw
                        }
                        ExportBitDepth::Bits16 => {
                            apply_tiff_horizontal_diff_le(&mut raw, w, 4, true);
                            raw
                        }
                        ExportBitDepth::Float16 | ExportBitDepth::Float32 => {
                            apply_tiff_float_predictor_le(&raw, w, 4)
                        }
                    };
                    let mut zenc: ZlibEncoder<Vec<u8>> =
                        ZlibEncoder::new(Vec::new(), Compression::fast());
                    zenc.write_all(&pre)
                        .map_err(|_| TIFF_ERROR_COMPRESSION.to_string())?;
                    zenc.finish()
                        .map_err(|_| TIFF_ERROR_COMPRESSION.to_string())
                }
            }
        })
        .collect::<Result<Vec<Vec<u8>>, String>>()?;
    Ok((width, height, rows_per_strip, strips))
}

/// Compute the byte size of one serialized TIFF IFD and its external tag payloads.
///
/// # Arguments
/// - `&[TiffIfdEntry]` - Tag entries for one page IFD.
///
/// # Returns
/// `usize` - Total even-aligned byte size of the IFD and its external values.
fn measure_tiff_ifd(entries: &[TiffIfdEntry]) -> usize {
    let mut total: usize = 2 + entries.len() * 12 + 4;
    for (_, _, _, payload) in entries {
        if payload.len() > 4 {
            total += payload.len() + (payload.len() & 1);
        }
    }
    total
}

/// Serialize one classic little-endian TIFF IFD and its external tag values at `base_offset`.
///
/// # Arguments
/// - `&mut [TiffIfdEntry]` - Tag entries sorted ascending by tag ID in place.
/// - `usize` - File byte offset where this IFD starts.
/// - `u32` - File byte offset of the next page IFD (`0` for final page).
///
/// # Returns
/// `Result<Vec<u8>, String>` - Serialized IFD and external tag payloads or an overflow error.
fn serialize_tiff_ifd(
    entries: &mut [TiffIfdEntry],
    base_offset: usize,
    next_ifd: u32,
) -> Result<Vec<u8>, String> {
    entries.sort_by_key(|entry: &TiffIfdEntry| entry.0);
    let header_len: usize = 2 + entries.len() * 12 + 4;
    let total_len: usize = measure_tiff_ifd(entries);
    let mut out: Vec<u8> = Vec::with_capacity(total_len);
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    let mut ext_cursor: usize = base_offset
        .checked_add(header_len)
        .ok_or_else(|| TIFF_ERROR_ENCODE.to_string())?;
    let mut ext_data: Vec<u8> = Vec::with_capacity(total_len.saturating_sub(header_len));
    for (tag, ftype, count, payload) in entries.iter() {
        out.extend_from_slice(&tag.to_le_bytes());
        out.extend_from_slice(&ftype.to_le_bytes());
        out.extend_from_slice(&count.to_le_bytes());
        if payload.len() <= 4 {
            let mut inline: [u8; 4] = [0; 4];
            inline[..payload.len()].copy_from_slice(payload);
            out.extend_from_slice(&inline);
        } else {
            let off_u32: u32 =
                u32::try_from(ext_cursor).map_err(|_| TIFF_ERROR_ENCODE.to_string())?;
            out.extend_from_slice(&off_u32.to_le_bytes());
            ext_data.extend_from_slice(payload);
            let padded: usize = payload.len() + (payload.len() & 1);
            if payload.len() & 1 == 1 {
                ext_data.push(0);
            }
            ext_cursor = ext_cursor
                .checked_add(padded)
                .ok_or_else(|| TIFF_ERROR_ENCODE.to_string())?;
        }
    }
    out.extend_from_slice(&next_ifd.to_le_bytes());
    out.extend_from_slice(&ext_data);
    Ok(out)
}

/// Encode one or more linear RGBA32F images into a Rayon-parallel classic multi-page TIFF 6.0 file.
///
/// # Arguments
/// - `&[Rgba32FImage]` - Ordered page images (may have independent dimensions).
/// - `ExportBitDepth` - Sample precision (`Bits8`, `Bits16`, or `Float32`).
/// - `TiffCompression` - Strip compression (`Uncompressed`, `PackBits`, or `Deflate`).
/// - `Option<&[u8]>` - Optional ICC profile embedded in IFD0 tag `0x8773`.
/// - `Option<&str>` - Optional UTF-8 XMP packet embedded in IFD0 tag `0x02BC`.
///
/// # Returns
/// `Result<Vec<u8>, String>` - Complete multi-page TIFF 6.0 byte stream or an error.
pub(crate) fn encode_tiff_pages_fast(
    pages: &[Rgba32FImage],
    bit_depth: ExportBitDepth,
    compression: TiffCompression,
    icc: Option<&[u8]>,
    xmp: Option<&str>,
) -> Result<Vec<u8>, String> {
    if pages.is_empty() {
        return Err(TIFF_ERROR_PAGES.to_string());
    }
    validate_frame_count(pages.len())?;
    let mut total_pixels: usize = 0;
    for page in pages {
        validate_image(page)?;
        let p: usize = (page.width() as usize)
            .checked_mul(page.height() as usize)
            .ok_or_else(|| FORMAT_ERROR_MEMORY.to_string())?;
        total_pixels = total_pixels
            .checked_add(p)
            .ok_or_else(|| FORMAT_ERROR_MEMORY.to_string())?;
    }
    validate_total_pixels(total_pixels)?;
    let encoded_pages: Vec<TiffEncodedPage> = pages
        .iter()
        .map(|page: &Rgba32FImage| encode_tiff_page_strips(page, bit_depth, compression))
        .collect::<Result<Vec<TiffEncodedPage>, String>>()?;
    let (bits_val, sample_fmt): (u16, u16) = match bit_depth {
        ExportBitDepth::Bits8 => (8, TIFF_SAMPLE_UINT),
        ExportBitDepth::Bits16 => (16, TIFF_SAMPLE_UINT),
        ExportBitDepth::Float16 | ExportBitDepth::Float32 => (32, TIFF_SAMPLE_IEEE_FLOAT),
    };
    let comp_code: u16 = match compression {
        TiffCompression::Uncompressed => TIFF_COMP_NONE,
        TiffCompression::PackBits => TIFF_COMP_PACKBITS,
        TiffCompression::Deflate => TIFF_COMP_DEFLATE,
    };
    let pred_code: u16 = match compression {
        TiffCompression::Deflate => match bit_depth {
            ExportBitDepth::Bits8 | ExportBitDepth::Bits16 => TIFF_PRED_HORIZONTAL,
            ExportBitDepth::Float16 | ExportBitDepth::Float32 => TIFF_PRED_FLOAT,
        },
        TiffCompression::Uncompressed | TiffCompression::PackBits => TIFF_PRED_NONE,
    };
    let mut bits_vec: Vec<u8> = Vec::with_capacity(8);
    let mut fmt_vec: Vec<u8> = Vec::with_capacity(8);
    for _ in 0..4 {
        bits_vec.extend_from_slice(&bits_val.to_le_bytes());
        fmt_vec.extend_from_slice(&sample_fmt.to_le_bytes());
    }
    let mut page_ifds: Vec<Vec<TiffIfdEntry>> = Vec::with_capacity(encoded_pages.len());
    let mut total_payload_bytes: usize = 0;
    for (page_idx, (width, height, rps, strips)) in encoded_pages.iter().enumerate() {
        let n_strips: usize = strips.len();
        let mut counts_bytes: Vec<u8> = Vec::with_capacity(n_strips * 4);
        for strip in strips {
            let slen: u32 =
                u32::try_from(strip.len()).map_err(|_| TIFF_ERROR_ENCODE.to_string())?;
            counts_bytes.extend_from_slice(&slen.to_le_bytes());
            total_payload_bytes = total_payload_bytes
                .checked_add(strip.len() + (strip.len() & 1))
                .ok_or_else(|| TIFF_ERROR_ENCODE.to_string())?;
        }
        let mut entries: Vec<TiffIfdEntry> = Vec::with_capacity(18);
        entries.push((TIFF_TAG_WIDTH, 4, 1, width.to_le_bytes().to_vec()));
        entries.push((TIFF_TAG_HEIGHT, 4, 1, height.to_le_bytes().to_vec()));
        entries.push((TIFF_TAG_BITS_PER_SAMPLE, 3, 4, bits_vec.clone()));
        entries.push((TIFF_TAG_COMPRESSION, 3, 1, comp_code.to_le_bytes().to_vec()));
        entries.push((
            TIFF_TAG_PHOTOMETRIC,
            3,
            1,
            TIFF_PHOTO_RGB.to_le_bytes().to_vec(),
        ));
        entries.push((
            TIFF_TAG_STRIP_OFFSETS,
            4,
            n_strips as u32,
            vec![0; n_strips * 4],
        ));
        entries.push((TIFF_TAG_ORIENTATION, 3, 1, 1_u16.to_le_bytes().to_vec()));
        entries.push((
            TIFF_TAG_SAMPLES_PER_PIXEL,
            3,
            1,
            4_u16.to_le_bytes().to_vec(),
        ));
        entries.push((TIFF_TAG_ROWS_PER_STRIP, 4, 1, rps.to_le_bytes().to_vec()));
        entries.push((TIFF_TAG_STRIP_BYTE_COUNTS, 4, n_strips as u32, counts_bytes));
        entries.push((TIFF_TAG_PLANAR_CONFIG, 3, 1, 1_u16.to_le_bytes().to_vec()));
        if pred_code != TIFF_PRED_NONE {
            entries.push((TIFF_TAG_PREDICTOR, 3, 1, pred_code.to_le_bytes().to_vec()));
        }
        entries.push((TIFF_TAG_EXTRA_SAMPLES, 3, 1, 2_u16.to_le_bytes().to_vec()));
        entries.push((TIFF_TAG_SAMPLE_FORMAT, 3, 4, fmt_vec.clone()));
        if page_idx == 0 {
            if let Some(profile) = icc
                && !profile.is_empty()
            {
                let plen: u32 =
                    u32::try_from(profile.len()).map_err(|_| TIFF_ERROR_ENCODE.to_string())?;
                entries.push((TIFF_TAG_ICC_DATA, 7, plen, profile.to_vec()));
            }
            if let Some(xml) = xmp
                && !xml.is_empty()
            {
                let xbytes: Vec<u8> = xml.as_bytes().to_vec();
                let xlen: u32 =
                    u32::try_from(xbytes.len()).map_err(|_| TIFF_ERROR_ENCODE.to_string())?;
                entries.push((TIFF_TAG_XMP_DATA, 1, xlen, xbytes));
            }
        }
        page_ifds.push(entries);
    }
    let mut ifd_offsets: Vec<usize> = Vec::with_capacity(page_ifds.len());
    let mut cursor: usize = 8;
    for entries in &page_ifds {
        ifd_offsets.push(cursor);
        cursor = cursor
            .checked_add(measure_tiff_ifd(entries))
            .ok_or_else(|| TIFF_ERROR_ENCODE.to_string())?;
    }
    let data_start: usize = cursor;
    let total_size: usize = data_start
        .checked_add(total_payload_bytes)
        .ok_or_else(|| TIFF_ERROR_ENCODE.to_string())?;
    let _: u32 = u32::try_from(total_size).map_err(|_| TIFF_ERROR_ENCODE.to_string())?;
    let mut strip_cursor: usize = data_start;
    for (page_idx, (_, _, _, strips)) in encoded_pages.iter().enumerate() {
        let mut offsets_bytes: Vec<u8> = Vec::with_capacity(strips.len() * 4);
        for strip in strips {
            let off_u32: u32 =
                u32::try_from(strip_cursor).map_err(|_| TIFF_ERROR_ENCODE.to_string())?;
            offsets_bytes.extend_from_slice(&off_u32.to_le_bytes());
            strip_cursor += strip.len() + (strip.len() & 1);
        }
        for entry in &mut page_ifds[page_idx] {
            if entry.0 == TIFF_TAG_STRIP_OFFSETS {
                entry.3 = offsets_bytes.clone();
            }
        }
    }
    let mut out: Vec<u8> = Vec::with_capacity(total_size);
    out.extend_from_slice(TIFF_LITTLE);
    out.extend_from_slice(&TIFF_MAGIC_CLASSIC.to_le_bytes());
    out.extend_from_slice(&8_u32.to_le_bytes());
    for (page_idx, entries) in page_ifds.iter_mut().enumerate() {
        let next_ifd: u32 = if page_idx + 1 < ifd_offsets.len() {
            u32::try_from(ifd_offsets[page_idx + 1]).map_err(|_| TIFF_ERROR_ENCODE.to_string())?
        } else {
            0
        };
        let ifd_bytes: Vec<u8> = serialize_tiff_ifd(entries, ifd_offsets[page_idx], next_ifd)?;
        out.extend_from_slice(&ifd_bytes);
    }
    for (_, _, _, strips) in encoded_pages {
        for strip in strips {
            let odd: bool = strip.len() & 1 == 1;
            out.extend_from_slice(&strip);
            if odd {
                out.push(0);
            }
        }
    }
    Ok(out)
}

/// Convert sRGB channel intensities in `0..=1` to print-ready GCR CMYK ink fractions in `0..=1`.
///
/// # Arguments
/// - `f32` - sRGB red intensity in `0..=1`.
/// - `f32` - sRGB green intensity in `0..=1`.
/// - `f32` - sRGB blue intensity in `0..=1`.
///
/// # Returns
/// `[f32; 4]` - Gray Component Replacement `[C, M, Y, K]` ink coverage fractions.
fn srgb_to_cmyk_gcr(r: f32, g: f32, b: f32) -> [f32; 4] {
    let c0: f32 = (1.0 - r).clamp(0.0, 1.0);
    let m0: f32 = (1.0 - g).clamp(0.0, 1.0);
    let y0: f32 = (1.0 - b).clamp(0.0, 1.0);
    let k: f32 = c0.min(m0).min(y0);
    let inv_k: f32 = 1.0 - k;
    if inv_k <= 1.0e-6 {
        [0.0, 0.0, 0.0, 1.0]
    } else {
        [(c0 - k) / inv_k, (m0 - k) / inv_k, (y0 - k) / inv_k, k]
    }
}

/// Convert one horizontal strip of linear RGBA32F pixels into little-endian 8-bit or 16-bit GCR CMYK bytes.
///
/// # Arguments
/// - `&[[f32; 4]]` - Complete linear RGBA32F image pixels.
/// - `usize` - Image width in pixels.
/// - `usize` - Starting row `y0`.
/// - `usize` - Exclusive ending row `y1`.
/// - `bool` - True for 16-bit CMYK samples, false for 8-bit CMYK samples.
///
/// # Returns
/// `Vec<u8>` - Packed little-endian CMYK strip bytes.
fn convert_cmyk_strip_le(
    pixels: &[[f32; 4]],
    width: usize,
    y0: usize,
    y1: usize,
    is_16bit: bool,
) -> Vec<u8> {
    let rows: usize = y1 - y0;
    let slice: &[[f32; 4]] = &pixels[y0 * width..y1 * width];
    let table: &[f64] = srgb_u16_curve_table();
    let inv65535: f32 = 1.0 / 65_535.0;
    if is_16bit {
        let mut out: Vec<u8> = vec![0; rows * width * 8];
        for (dst, px) in out.as_chunks_mut::<8>().0.iter_mut().zip(slice.iter()) {
            let r: f32 = f32::from(linear_to_srgb_u16(px[0], table)) * inv65535;
            let g: f32 = f32::from(linear_to_srgb_u16(px[1], table)) * inv65535;
            let b: f32 = f32::from(linear_to_srgb_u16(px[2], table)) * inv65535;
            let cmyk: [f32; 4] = srgb_to_cmyk_gcr(r, g, b);
            let c: [u8; 2] = ((cmyk[0] * 65_535.0).round() as u16).to_le_bytes();
            let m: [u8; 2] = ((cmyk[1] * 65_535.0).round() as u16).to_le_bytes();
            let y: [u8; 2] = ((cmyk[2] * 65_535.0).round() as u16).to_le_bytes();
            let k: [u8; 2] = ((cmyk[3] * 65_535.0).round() as u16).to_le_bytes();
            dst[0] = c[0];
            dst[1] = c[1];
            dst[2] = m[0];
            dst[3] = m[1];
            dst[4] = y[0];
            dst[5] = y[1];
            dst[6] = k[0];
            dst[7] = k[1];
        }
        out
    } else {
        let mut out: Vec<u8> = vec![0; rows * width * 4];
        for (dst, px) in out.as_chunks_mut::<4>().0.iter_mut().zip(slice.iter()) {
            let r: f32 = f32::from(linear_to_srgb_u16(px[0], table)) * inv65535;
            let g: f32 = f32::from(linear_to_srgb_u16(px[1], table)) * inv65535;
            let b: f32 = f32::from(linear_to_srgb_u16(px[2], table)) * inv65535;
            let cmyk: [f32; 4] = srgb_to_cmyk_gcr(r, g, b);
            dst[0] = (cmyk[0] * 255.0).round().clamp(0.0, 255.0) as u8;
            dst[1] = (cmyk[1] * 255.0).round().clamp(0.0, 255.0) as u8;
            dst[2] = (cmyk[2] * 255.0).round().clamp(0.0, 255.0) as u8;
            dst[3] = (cmyk[3] * 255.0).round().clamp(0.0, 255.0) as u8;
        }
        out
    }
}

/// Encode a linear RGBA32F image into a print-ready GCR CMYK 8-bit or 16-bit TIFF 6.0 file in parallel.
///
/// # Arguments
/// - `&Rgba32FImage` - Validated linear RGBA32F image.
/// - `ExportBitDepth` - Sample precision (`Bits8` or `Bits16`).
/// - `TiffCompression` - Strip compression (`Uncompressed`, `PackBits`, or `Deflate`).
///
/// # Returns
/// `Result<Vec<u8>, String>` - Complete separated CMYK TIFF 6.0 byte stream or an error.
pub(crate) fn encode_cmyk_tiff_fast(
    image: &Rgba32FImage,
    bit_depth: ExportBitDepth,
    compression: TiffCompression,
) -> Result<Vec<u8>, String> {
    validate_image(image)?;
    let (bits_val, is_16bit): (u16, bool) = match bit_depth {
        ExportBitDepth::Bits8 => (8, false),
        ExportBitDepth::Bits16 => (16, true),
        ExportBitDepth::Float16 | ExportBitDepth::Float32 => {
            return Err(TIFF_ERROR_CMYK_DEPTH.to_string());
        }
    };
    let width: u32 = image.width();
    let height: u32 = image.height();
    let w: usize = width as usize;
    let h: usize = height as usize;
    let rows_per_strip: u32 = TIFF_STRIP_ROWS.min(height).max(1);
    let rps: usize = rows_per_strip as usize;
    let num_strips: usize = h.div_ceil(rps);
    let pixels: &[[f32; 4]] = image.as_raw().as_chunks::<4>().0;
    let strips: Vec<Vec<u8>> = (0..num_strips)
        .into_par_iter()
        .map(|strip_idx: usize| -> Result<Vec<u8>, String> {
            let y0: usize = strip_idx * rps;
            let y1: usize = (y0 + rps).min(h);
            let mut raw: Vec<u8> = convert_cmyk_strip_le(pixels, w, y0, y1, is_16bit);
            match compression {
                TiffCompression::Uncompressed => Ok(raw),
                TiffCompression::PackBits => Ok(packbits_encode_strip(&raw)),
                TiffCompression::Deflate => {
                    apply_tiff_horizontal_diff_le(&mut raw, w, 4, is_16bit);
                    let mut zenc: ZlibEncoder<Vec<u8>> =
                        ZlibEncoder::new(Vec::new(), Compression::fast());
                    zenc.write_all(&raw)
                        .map_err(|_| TIFF_ERROR_COMPRESSION.to_string())?;
                    zenc.finish()
                        .map_err(|_| TIFF_ERROR_COMPRESSION.to_string())
                }
            }
        })
        .collect::<Result<Vec<Vec<u8>>, String>>()?;
    let comp_code: u16 = match compression {
        TiffCompression::Uncompressed => TIFF_COMP_NONE,
        TiffCompression::PackBits => TIFF_COMP_PACKBITS,
        TiffCompression::Deflate => TIFF_COMP_DEFLATE,
    };
    let pred_code: u16 = match compression {
        TiffCompression::Deflate => TIFF_PRED_HORIZONTAL,
        TiffCompression::Uncompressed | TiffCompression::PackBits => TIFF_PRED_NONE,
    };
    let mut bits_vec: Vec<u8> = Vec::with_capacity(8);
    let mut fmt_vec: Vec<u8> = Vec::with_capacity(8);
    for _ in 0..4 {
        bits_vec.extend_from_slice(&bits_val.to_le_bytes());
        fmt_vec.extend_from_slice(&TIFF_SAMPLE_UINT.to_le_bytes());
    }
    let mut counts_bytes: Vec<u8> = Vec::with_capacity(strips.len() * 4);
    let mut total_payload_bytes: usize = 0;
    for strip in &strips {
        let slen: u32 = u32::try_from(strip.len()).map_err(|_| TIFF_ERROR_ENCODE.to_string())?;
        counts_bytes.extend_from_slice(&slen.to_le_bytes());
        total_payload_bytes = total_payload_bytes
            .checked_add(strip.len() + (strip.len() & 1))
            .ok_or_else(|| TIFF_ERROR_ENCODE.to_string())?;
    }
    let mut entries: Vec<TiffIfdEntry> = Vec::with_capacity(16);
    entries.push((TIFF_TAG_WIDTH, 4, 1, width.to_le_bytes().to_vec()));
    entries.push((TIFF_TAG_HEIGHT, 4, 1, height.to_le_bytes().to_vec()));
    entries.push((TIFF_TAG_BITS_PER_SAMPLE, 3, 4, bits_vec));
    entries.push((TIFF_TAG_COMPRESSION, 3, 1, comp_code.to_le_bytes().to_vec()));
    entries.push((
        TIFF_TAG_PHOTOMETRIC,
        3,
        1,
        TIFF_PHOTO_SEPARATED.to_le_bytes().to_vec(),
    ));
    entries.push((
        TIFF_TAG_STRIP_OFFSETS,
        4,
        strips.len() as u32,
        vec![0; strips.len() * 4],
    ));
    entries.push((TIFF_TAG_ORIENTATION, 3, 1, 1_u16.to_le_bytes().to_vec()));
    entries.push((
        TIFF_TAG_SAMPLES_PER_PIXEL,
        3,
        1,
        4_u16.to_le_bytes().to_vec(),
    ));
    entries.push((
        TIFF_TAG_ROWS_PER_STRIP,
        4,
        1,
        rows_per_strip.to_le_bytes().to_vec(),
    ));
    entries.push((
        TIFF_TAG_STRIP_BYTE_COUNTS,
        4,
        strips.len() as u32,
        counts_bytes,
    ));
    entries.push((TIFF_TAG_PLANAR_CONFIG, 3, 1, 1_u16.to_le_bytes().to_vec()));
    if pred_code != TIFF_PRED_NONE {
        entries.push((TIFF_TAG_PREDICTOR, 3, 1, pred_code.to_le_bytes().to_vec()));
    }
    entries.push((
        TIFF_TAG_INK_SET,
        3,
        1,
        TIFF_INK_SET_CMYK.to_le_bytes().to_vec(),
    ));
    entries.push((TIFF_TAG_NUMBER_OF_INKS, 3, 1, 4_u16.to_le_bytes().to_vec()));
    entries.push((TIFF_TAG_SAMPLE_FORMAT, 3, 4, fmt_vec));
    let data_start: usize = 8_usize
        .checked_add(measure_tiff_ifd(&entries))
        .ok_or_else(|| TIFF_ERROR_ENCODE.to_string())?;
    let total_size: usize = data_start
        .checked_add(total_payload_bytes)
        .ok_or_else(|| TIFF_ERROR_ENCODE.to_string())?;
    let _: u32 = u32::try_from(total_size).map_err(|_| TIFF_ERROR_ENCODE.to_string())?;
    let mut strip_cursor: usize = data_start;
    let mut offsets_bytes: Vec<u8> = Vec::with_capacity(strips.len() * 4);
    for strip in &strips {
        let off_u32: u32 =
            u32::try_from(strip_cursor).map_err(|_| TIFF_ERROR_ENCODE.to_string())?;
        offsets_bytes.extend_from_slice(&off_u32.to_le_bytes());
        strip_cursor += strip.len() + (strip.len() & 1);
    }
    for entry in &mut entries {
        if entry.0 == TIFF_TAG_STRIP_OFFSETS {
            entry.3 = offsets_bytes.clone();
        }
    }
    let mut out: Vec<u8> = Vec::with_capacity(total_size);
    out.extend_from_slice(TIFF_LITTLE);
    out.extend_from_slice(&TIFF_MAGIC_CLASSIC.to_le_bytes());
    out.extend_from_slice(&8_u32.to_le_bytes());
    let ifd_bytes: Vec<u8> = serialize_tiff_ifd(&mut entries, 8, 0)?;
    out.extend_from_slice(&ifd_bytes);
    for strip in strips {
        let odd: bool = strip.len() & 1 == 1;
        out.extend_from_slice(&strip);
        if odd {
            out.push(0);
        }
    }
    Ok(out)
}

/// Parse one classic TIFF IFD into a tag map and the next IFD offset.
///
/// # Arguments
/// - `&[u8]` - Complete TIFF file bytes.
/// - `usize` - Starting byte offset of the IFD.
/// - `bool` - True for little-endian TIFF, false for big-endian.
///
/// # Returns
/// `Result<(TiffTagMap, usize), String>` - Tag map and next IFD offset (`0` if terminal).
fn parse_classic_tiff_ifd(
    bytes: &[u8],
    offset: usize,
    little: bool,
) -> Result<(TiffTagMap, usize), String> {
    let count: usize =
        usize::from(tiff_u16(bytes, offset, little).ok_or_else(|| TIFF_ERROR_HEADER.to_string())?);
    if count > BIGTIFF_MAX_ENTRIES {
        return Err(TIFF_ERROR_HEADER.to_string());
    }
    let table_end: usize = offset
        .checked_add(2)
        .and_then(|v: usize| v.checked_add(count.checked_mul(12)?))
        .ok_or_else(|| TIFF_ERROR_HEADER.to_string())?;
    let next_off_end: usize = table_end
        .checked_add(4)
        .ok_or_else(|| TIFF_ERROR_HEADER.to_string())?;
    if next_off_end > bytes.len() {
        return Err(TIFF_ERROR_HEADER.to_string());
    }
    let mut tags: TiffTagMap = BTreeMap::new();
    for idx in 0..count {
        let pos: usize = offset + 2 + idx * 12;
        let tag: u16 = tiff_u16(bytes, pos, little).ok_or_else(|| TIFF_ERROR_HEADER.to_string())?;
        let ftype: u16 =
            tiff_u16(bytes, pos + 2, little).ok_or_else(|| TIFF_ERROR_HEADER.to_string())?;
        let items: u32 =
            tiff_u32(bytes, pos + 4, little).ok_or_else(|| TIFF_ERROR_HEADER.to_string())?;
        let _: Option<(u16, u32, usize)> = tags.insert(tag, (ftype, items, pos));
    }
    let next_ifd: usize =
        tiff_u32(bytes, table_end, little).ok_or_else(|| TIFF_ERROR_HEADER.to_string())? as usize;
    Ok((tags, next_ifd))
}

/// Read the first unsigned integer value of a classic TIFF tag.
///
/// # Arguments
/// - `&[u8]` - Complete TIFF bytes.
/// - `&TiffTagMap` - Parsed IFD tag map.
/// - `u16` - Target tag identifier.
/// - `bool` - True for little-endian TIFF.
///
/// # Returns
/// `Option<u32>` - First decoded integer value when present and readable.
fn read_tiff_tag_u32(bytes: &[u8], tags: &TiffTagMap, tag: u16, little: bool) -> Option<u32> {
    let &(ftype, count, pos): &(u16, u32, usize) = tags.get(&tag)?;
    if count == 0 {
        return None;
    }
    match ftype {
        1 => {
            if count <= 4 {
                Some(u32::from(*bytes.get(pos + 8)?))
            } else {
                let off: usize = tiff_u32(bytes, pos + 8, little)? as usize;
                Some(u32::from(*bytes.get(off)?))
            }
        }
        3 => {
            if count <= 2 {
                Some(u32::from(tiff_u16(bytes, pos + 8, little)?))
            } else {
                let off: usize = tiff_u32(bytes, pos + 8, little)? as usize;
                Some(u32::from(tiff_u16(bytes, off, little)?))
            }
        }
        4 => {
            if count == 1 {
                tiff_u32(bytes, pos + 8, little)
            } else {
                let off: usize = tiff_u32(bytes, pos + 8, little)? as usize;
                tiff_u32(bytes, off, little)
            }
        }
        _ => None,
    }
}

/// Read a bounded list of unsigned integers (`SHORT` or `LONG`) from a classic TIFF tag.
///
/// # Arguments
/// - `&[u8]` - Complete TIFF bytes.
/// - `&TiffTagMap` - Parsed IFD tag map.
/// - `u16` - Target tag identifier.
/// - `bool` - True for little-endian TIFF.
///
/// # Returns
/// `Option<Vec<usize>>` - Decoded integer list when present and bounds-valid.
fn read_tiff_tag_usize_list(
    bytes: &[u8],
    tags: &TiffTagMap,
    tag: u16,
    little: bool,
) -> Option<Vec<usize>> {
    let &(ftype, count, pos): &(u16, u32, usize) = tags.get(&tag)?;
    let n: usize = count as usize;
    if n == 0 || n > 131_072 {
        return None;
    }
    let elem_size: usize = match ftype {
        3 => 2,
        4 => 4,
        _ => return None,
    };
    let total_bytes: usize = n.checked_mul(elem_size)?;
    let base: usize = if total_bytes <= 4 {
        pos + 8
    } else {
        tiff_u32(bytes, pos + 8, little)? as usize
    };
    if base.checked_add(total_bytes)? > bytes.len() {
        return None;
    }
    let mut out: Vec<usize> = Vec::with_capacity(n);
    for idx in 0..n {
        let off: usize = base + idx * elem_size;
        let val: usize = if elem_size == 2 {
            usize::from(tiff_u16(bytes, off, little)?)
        } else {
            tiff_u32(bytes, off, little)? as usize
        };
        out.push(val);
    }
    Some(out)
}

/// Decode one compressed or raw TIFF strip into linear RGBA32F pixels directly into `dst`.
///
/// # Arguments
/// - `&[u8]` - Raw or compressed strip bytes from file.
/// - `&mut [f32]` - Destination RGBA32F slice for this strip (`strip_rows * width * 4`).
/// - `(usize, usize)` - `(width, strip_rows)`.
/// - `(u16, u16, u16, u16, u16)` - `(compression, predictor, bits, spp, sample_format)`.
/// - `bool` - True for little-endian TIFF.
/// - `bool` - True to convert integer sRGB codes through the sRGB-to-linear LUT.
/// - `bool` - True when the strip stores separated 4-channel CMYK ink values.
///
/// # Returns
/// `Result<(), String>` - Success or a decompression/validation error.
fn decode_tiff_strip_into_rgba(
    raw_strip: &[u8],
    dst: &mut [f32],
    dims: (usize, usize),
    fmt: (u16, u16, u16, u16, u16),
    little: bool,
    apply_srgb_lut: bool,
    is_cmyk: bool,
) -> Result<(), String> {
    let (width, strip_rows): (usize, usize) = dims;
    let (comp, pred, bits, spp, sample_fmt): (u16, u16, u16, u16, u16) = fmt;
    let spp_usize: usize = usize::from(spp);
    let sample_bytes: usize = usize::from(bits / 8);
    let expected: usize = width
        .checked_mul(strip_rows)
        .and_then(|v: usize| v.checked_mul(spp_usize))
        .and_then(|v: usize| v.checked_mul(sample_bytes))
        .ok_or_else(|| TIFF_ERROR_LAYOUT.to_string())?;
    let mut decoded: Cow<'_, [u8]> = match comp {
        TIFF_COMP_NONE => {
            if raw_strip.len() < expected {
                return Err(TIFF_ERROR_LAYOUT.to_string());
            }
            Cow::Borrowed(&raw_strip[..expected])
        }
        TIFF_COMP_PACKBITS => Cow::Owned(packbits_decode_strip(raw_strip, expected)?),
        TIFF_COMP_DEFLATE | TIFF_COMP_OLD_DEFLATE => {
            let mut zdec: ZlibDecoder<&[u8]> = ZlibDecoder::new(raw_strip);
            let mut buf: Vec<u8> = Vec::with_capacity(expected);
            let read_res: io::Result<usize> = zdec
                .by_ref()
                .take((expected + 1) as u64)
                .read_to_end(&mut buf);
            read_res.map_err(|_| TIFF_ERROR_COMPRESSION.to_string())?;
            if buf.len() != expected {
                return Err(TIFF_ERROR_COMPRESSION.to_string());
            }
            Cow::Owned(buf)
        }
        _ => return Err(TIFF_ERROR_COMPRESSION.to_string()),
    };
    if pred == TIFF_PRED_HORIZONTAL {
        undo_tiff_horizontal_diff(decoded.to_mut(), width, spp_usize, bits, little);
    } else if pred == TIFF_PRED_FLOAT && bits == 32 {
        undo_tiff_float_predictor(decoded.to_mut(), width, spp_usize, little);
    }
    let src: &[u8] = decoded.as_ref();
    let lut8: &[f32; SRGB_U8_LUT_LEN] = srgb_u8_to_linear_lut();
    let lut16: &[f32] = srgb_u16_to_linear_lut();
    let inv255: f32 = 1.0 / 255.0;
    let inv65535: f32 = 1.0 / 65_535.0;
    let dst_px: &mut [[f32; 4]] = dst.as_chunks_mut::<4>().0;
    if is_cmyk {
        let lut_max: usize = lut16.len() - 1;
        match (sample_fmt, bits, spp) {
            (TIFF_SAMPLE_UINT, 8, 4) => {
                for (d, s) in dst_px.iter_mut().zip(src.as_chunks::<4>().0.iter()) {
                    let k_inv: f32 = 1.0 - f32::from(s[3]) * inv255;
                    let r_s: f32 = (1.0 - f32::from(s[0]) * inv255) * k_inv;
                    let g_s: f32 = (1.0 - f32::from(s[1]) * inv255) * k_inv;
                    let b_s: f32 = (1.0 - f32::from(s[2]) * inv255) * k_inv;
                    d[0] = lut16[((r_s.clamp(0.0, 1.0) * 65_535.0).round() as usize).min(lut_max)];
                    d[1] = lut16[((g_s.clamp(0.0, 1.0) * 65_535.0).round() as usize).min(lut_max)];
                    d[2] = lut16[((b_s.clamp(0.0, 1.0) * 65_535.0).round() as usize).min(lut_max)];
                    d[3] = 1.0;
                }
                return Ok(());
            }
            (TIFF_SAMPLE_UINT, 16, 4) => {
                for (d, s) in dst_px.iter_mut().zip(src.as_chunks::<8>().0.iter()) {
                    let (c, m, y, k): (u16, u16, u16, u16) = if little {
                        (
                            u16::from_le_bytes([s[0], s[1]]),
                            u16::from_le_bytes([s[2], s[3]]),
                            u16::from_le_bytes([s[4], s[5]]),
                            u16::from_le_bytes([s[6], s[7]]),
                        )
                    } else {
                        (
                            u16::from_be_bytes([s[0], s[1]]),
                            u16::from_be_bytes([s[2], s[3]]),
                            u16::from_be_bytes([s[4], s[5]]),
                            u16::from_be_bytes([s[6], s[7]]),
                        )
                    };
                    let k_inv: f32 = 1.0 - f32::from(k) * inv65535;
                    let r_s: f32 = (1.0 - f32::from(c) * inv65535) * k_inv;
                    let g_s: f32 = (1.0 - f32::from(m) * inv65535) * k_inv;
                    let b_s: f32 = (1.0 - f32::from(y) * inv65535) * k_inv;
                    d[0] = lut16[((r_s.clamp(0.0, 1.0) * 65_535.0).round() as usize).min(lut_max)];
                    d[1] = lut16[((g_s.clamp(0.0, 1.0) * 65_535.0).round() as usize).min(lut_max)];
                    d[2] = lut16[((b_s.clamp(0.0, 1.0) * 65_535.0).round() as usize).min(lut_max)];
                    d[3] = 1.0;
                }
                return Ok(());
            }
            _ => return Err(TIFF_ERROR_LAYOUT.to_string()),
        }
    }
    match (sample_fmt, bits, spp) {
        (TIFF_SAMPLE_UINT, 8, 4) => {
            if apply_srgb_lut {
                for (d, s) in dst_px.iter_mut().zip(src.as_chunks::<4>().0.iter()) {
                    d[0] = lut8[usize::from(s[0])];
                    d[1] = lut8[usize::from(s[1])];
                    d[2] = lut8[usize::from(s[2])];
                    d[3] = f32::from(s[3]) * inv255;
                }
            } else {
                for (d, s) in dst_px.iter_mut().zip(src.as_chunks::<4>().0.iter()) {
                    d[0] = f32::from(s[0]) * inv255;
                    d[1] = f32::from(s[1]) * inv255;
                    d[2] = f32::from(s[2]) * inv255;
                    d[3] = f32::from(s[3]) * inv255;
                }
            }
        }
        (TIFF_SAMPLE_UINT, 8, 3) => {
            if apply_srgb_lut {
                for (d, s) in dst_px.iter_mut().zip(src.as_chunks::<3>().0.iter()) {
                    d[0] = lut8[usize::from(s[0])];
                    d[1] = lut8[usize::from(s[1])];
                    d[2] = lut8[usize::from(s[2])];
                    d[3] = 1.0;
                }
            } else {
                for (d, s) in dst_px.iter_mut().zip(src.as_chunks::<3>().0.iter()) {
                    d[0] = f32::from(s[0]) * inv255;
                    d[1] = f32::from(s[1]) * inv255;
                    d[2] = f32::from(s[2]) * inv255;
                    d[3] = 1.0;
                }
            }
        }
        (TIFF_SAMPLE_UINT, 8, 1) => {
            for (d, &g) in dst_px.iter_mut().zip(src.iter()) {
                let lin: f32 = if apply_srgb_lut {
                    lut8[usize::from(g)]
                } else {
                    f32::from(g) * inv255
                };
                *d = [lin, lin, lin, 1.0];
            }
        }
        (TIFF_SAMPLE_UINT, 16, 4) => {
            for (d, s) in dst_px.iter_mut().zip(src.as_chunks::<8>().0.iter()) {
                let (r, g, b, a): (u16, u16, u16, u16) = if little {
                    (
                        u16::from_le_bytes([s[0], s[1]]),
                        u16::from_le_bytes([s[2], s[3]]),
                        u16::from_le_bytes([s[4], s[5]]),
                        u16::from_le_bytes([s[6], s[7]]),
                    )
                } else {
                    (
                        u16::from_be_bytes([s[0], s[1]]),
                        u16::from_be_bytes([s[2], s[3]]),
                        u16::from_be_bytes([s[4], s[5]]),
                        u16::from_be_bytes([s[6], s[7]]),
                    )
                };
                if apply_srgb_lut {
                    d[0] = lut16[usize::from(r)];
                    d[1] = lut16[usize::from(g)];
                    d[2] = lut16[usize::from(b)];
                } else {
                    d[0] = f32::from(r) * inv65535;
                    d[1] = f32::from(g) * inv65535;
                    d[2] = f32::from(b) * inv65535;
                }
                d[3] = f32::from(a) * inv65535;
            }
        }
        (TIFF_SAMPLE_UINT, 16, 3) => {
            for (d, s) in dst_px.iter_mut().zip(src.as_chunks::<6>().0.iter()) {
                let (r, g, b): (u16, u16, u16) = if little {
                    (
                        u16::from_le_bytes([s[0], s[1]]),
                        u16::from_le_bytes([s[2], s[3]]),
                        u16::from_le_bytes([s[4], s[5]]),
                    )
                } else {
                    (
                        u16::from_be_bytes([s[0], s[1]]),
                        u16::from_be_bytes([s[2], s[3]]),
                        u16::from_be_bytes([s[4], s[5]]),
                    )
                };
                if apply_srgb_lut {
                    d[0] = lut16[usize::from(r)];
                    d[1] = lut16[usize::from(g)];
                    d[2] = lut16[usize::from(b)];
                } else {
                    d[0] = f32::from(r) * inv65535;
                    d[1] = f32::from(g) * inv65535;
                    d[2] = f32::from(b) * inv65535;
                }
                d[3] = 1.0;
            }
        }
        (TIFF_SAMPLE_UINT, 16, 1) => {
            for (d, s) in dst_px.iter_mut().zip(src.as_chunks::<2>().0.iter()) {
                let v: u16 = if little {
                    u16::from_le_bytes(*s)
                } else {
                    u16::from_be_bytes(*s)
                };
                let lin: f32 = if apply_srgb_lut {
                    lut16[usize::from(v)]
                } else {
                    f32::from(v) * inv65535
                };
                *d = [lin, lin, lin, 1.0];
            }
        }
        (TIFF_SAMPLE_IEEE_FLOAT, 32, 4) => {
            for (d, s) in dst_px.iter_mut().zip(src.as_chunks::<16>().0.iter()) {
                let px: [f32; 4] = if little {
                    [
                        f32::from_le_bytes([s[0], s[1], s[2], s[3]]),
                        f32::from_le_bytes([s[4], s[5], s[6], s[7]]),
                        f32::from_le_bytes([s[8], s[9], s[10], s[11]]),
                        f32::from_le_bytes([s[12], s[13], s[14], s[15]]),
                    ]
                } else {
                    [
                        f32::from_be_bytes([s[0], s[1], s[2], s[3]]),
                        f32::from_be_bytes([s[4], s[5], s[6], s[7]]),
                        f32::from_be_bytes([s[8], s[9], s[10], s[11]]),
                        f32::from_be_bytes([s[12], s[13], s[14], s[15]]),
                    ]
                };
                if px.iter().any(|v: &f32| !v.is_finite()) {
                    return Err(FORMAT_ERROR_NONFINITE.to_string());
                }
                *d = px;
            }
        }
        (TIFF_SAMPLE_IEEE_FLOAT, 32, 3) => {
            for (d, s) in dst_px.iter_mut().zip(src.as_chunks::<12>().0.iter()) {
                let px: [f32; 4] = if little {
                    [
                        f32::from_le_bytes([s[0], s[1], s[2], s[3]]),
                        f32::from_le_bytes([s[4], s[5], s[6], s[7]]),
                        f32::from_le_bytes([s[8], s[9], s[10], s[11]]),
                        1.0,
                    ]
                } else {
                    [
                        f32::from_be_bytes([s[0], s[1], s[2], s[3]]),
                        f32::from_be_bytes([s[4], s[5], s[6], s[7]]),
                        f32::from_be_bytes([s[8], s[9], s[10], s[11]]),
                        1.0,
                    ]
                };
                if px.iter().any(|v: &f32| !v.is_finite()) {
                    return Err(FORMAT_ERROR_NONFINITE.to_string());
                }
                *d = px;
            }
        }
        (TIFF_SAMPLE_IEEE_FLOAT, 32, 1) => {
            for (d, s) in dst_px.iter_mut().zip(src.as_chunks::<4>().0.iter()) {
                let v: f32 = if little {
                    f32::from_le_bytes(*s)
                } else {
                    f32::from_be_bytes(*s)
                };
                if !v.is_finite() {
                    return Err(FORMAT_ERROR_NONFINITE.to_string());
                }
                *d = [v, v, v, 1.0];
            }
        }
        _ => return Err(TIFF_ERROR_LAYOUT.to_string()),
    }
    Ok(())
}

/// Extract an optional embedded ICC profile from one parsed TIFF IFD tag map.
///
/// # Arguments
/// - `&'a [u8]` - Complete TIFF bytes.
/// - `&TiffTagMap` - Parsed IFD tag map.
/// - `bool` - True for little-endian TIFF.
///
/// # Returns
/// `Option<&'a [u8]>` - Embedded ICC profile slice when present and valid.
fn read_ifd_icc_slice<'a>(bytes: &'a [u8], tags: &TiffTagMap, little: bool) -> Option<&'a [u8]> {
    let &(ftype, count, pos): &(u16, u32, usize) = tags.get(&TIFF_TAG_ICC_DATA)?;
    if ftype != 1 && ftype != 7 {
        return None;
    }
    let len: usize = count as usize;
    if !(132..=MAX_INPUT_BYTES).contains(&len) {
        return None;
    }
    let off: usize = tiff_u32(bytes, pos + 8, little)? as usize;
    bytes.get(off..off.checked_add(len)?)
}

/// Decode one classic stripped TIFF IFD in parallel into an oriented linear RGBA32F image.
///
/// # Arguments
/// - `&[u8]` - Complete TIFF bytes.
/// - `&TiffTagMap` - Parsed IFD tag map.
/// - `bool` - True for little-endian TIFF.
///
/// # Returns
/// `Option<Result<Rgba32FImage, String>>` - `None` when the IFD uses exotic TIFF features requiring fallback.
fn try_decode_classic_ifd_fast(
    bytes: &[u8],
    tags: &TiffTagMap,
    little: bool,
) -> Option<Result<Rgba32FImage, String>> {
    if tags.contains_key(&TIFF_TAG_TILE_OFFSETS) {
        return None;
    }
    let width: u32 = read_tiff_tag_u32(bytes, tags, TIFF_TAG_WIDTH, little)?;
    let height: u32 = read_tiff_tag_u32(bytes, tags, TIFF_TAG_HEIGHT, little)?;
    let comp: u16 = read_tiff_tag_u32(bytes, tags, TIFF_TAG_COMPRESSION, little)
        .unwrap_or(u32::from(TIFF_COMP_NONE)) as u16;
    if ![
        TIFF_COMP_NONE,
        TIFF_COMP_PACKBITS,
        TIFF_COMP_DEFLATE,
        TIFF_COMP_OLD_DEFLATE,
    ]
    .contains(&comp)
    {
        return None;
    }
    let photo: u16 = read_tiff_tag_u32(bytes, tags, TIFF_TAG_PHOTOMETRIC, little)? as u16;
    let is_cmyk: bool = photo == TIFF_PHOTO_SEPARATED;
    if photo != TIFF_PHOTO_RGB && photo != TIFF_PHOTO_MIN_BLACK && !is_cmyk {
        return None;
    }
    let planar: u16 =
        read_tiff_tag_u32(bytes, tags, TIFF_TAG_PLANAR_CONFIG, little).unwrap_or(1) as u16;
    if planar != 1 {
        return None;
    }
    let spp: u16 =
        read_tiff_tag_u32(bytes, tags, TIFF_TAG_SAMPLES_PER_PIXEL, little).unwrap_or(1) as u16;
    let valid_photo_spp: bool = (photo == TIFF_PHOTO_MIN_BLACK && spp == 1)
        || (photo == TIFF_PHOTO_RGB && [3, 4].contains(&spp))
        || (is_cmyk && spp == 4);
    if !valid_photo_spp {
        return None;
    }
    let bits: u16 = if let Some(bps_list) =
        read_tiff_tag_usize_list(bytes, tags, TIFF_TAG_BITS_PER_SAMPLE, little)
    {
        let first: usize = *bps_list.first()?;
        if bps_list.iter().any(|&v: &usize| v != first) {
            return None;
        }
        first as u16
    } else {
        read_tiff_tag_u32(bytes, tags, TIFF_TAG_BITS_PER_SAMPLE, little).unwrap_or(8) as u16
    };
    let sample_fmt: u16 = read_tiff_tag_u32(bytes, tags, TIFF_TAG_SAMPLE_FORMAT, little)
        .unwrap_or(u32::from(TIFF_SAMPLE_UINT)) as u16;
    let valid_fmt: bool = (sample_fmt == TIFF_SAMPLE_UINT && (bits == 8 || bits == 16))
        || (!is_cmyk && sample_fmt == TIFF_SAMPLE_IEEE_FLOAT && bits == 32);
    if !valid_fmt {
        return None;
    }
    let pred: u16 = read_tiff_tag_u32(bytes, tags, TIFF_TAG_PREDICTOR, little).unwrap_or(1) as u16;
    if ![TIFF_PRED_NONE, TIFF_PRED_HORIZONTAL, TIFF_PRED_FLOAT].contains(&pred) {
        return None;
    }
    if let Err(err) = validate_dimensions(width, height) {
        return Some(Err(err));
    }
    let Some(offsets) = read_tiff_tag_usize_list(bytes, tags, TIFF_TAG_STRIP_OFFSETS, little)
    else {
        return Some(Err(TIFF_ERROR_LAYOUT.to_string()));
    };
    let Some(counts) = read_tiff_tag_usize_list(bytes, tags, TIFF_TAG_STRIP_BYTE_COUNTS, little)
    else {
        return Some(Err(TIFF_ERROR_LAYOUT.to_string()));
    };
    if offsets.len() != counts.len() || offsets.is_empty() {
        return Some(Err(TIFF_ERROR_LAYOUT.to_string()));
    }
    let rps: usize = read_tiff_tag_u32(bytes, tags, TIFF_TAG_ROWS_PER_STRIP, little)
        .unwrap_or(height)
        .clamp(1, height) as usize;
    let expected_strips: usize = (height as usize).div_ceil(rps);
    if offsets.len() < expected_strips {
        return Some(Err(TIFF_ERROR_LAYOUT.to_string()));
    }
    let mut strip_slices: Vec<&[u8]> = Vec::with_capacity(expected_strips);
    for idx in 0..expected_strips {
        let Some(end) = offsets[idx].checked_add(counts[idx]) else {
            return Some(Err(TIFF_ERROR_LAYOUT.to_string()));
        };
        let Some(slice) = bytes.get(offsets[idx]..end) else {
            return Some(Err(TIFF_ERROR_LAYOUT.to_string()));
        };
        strip_slices.push(slice);
    }
    let custom_icc: Option<([[f32; 3]; 3], Vec<f32>)> = if sample_fmt == TIFF_SAMPLE_UINT {
        read_ifd_icc_slice(bytes, tags, little)
            .and_then(parse_icc_to_srgb)
            .filter(|(mat, lut): &([[f32; 3]; 3], Vec<f32>)| !is_standard_srgb_icc(mat, lut))
    } else {
        None
    };
    let apply_srgb_lut: bool = custom_icc.is_none();
    let w: usize = width as usize;
    let h: usize = height as usize;
    let mut rgba: Vec<f32> = vec![0.0; w * h * 4];
    let strip_stride: usize = rps * w * 4;
    let decode_res: Result<(), String> = rgba
        .par_chunks_mut(strip_stride)
        .enumerate()
        .try_for_each(|(idx, dst): (usize, &mut [f32])| {
            let y0: usize = idx * rps;
            let strip_rows: usize = (h - y0).min(rps);
            decode_tiff_strip_into_rgba(
                strip_slices[idx],
                dst,
                (w, strip_rows),
                (comp, pred, bits, spp, sample_fmt),
                little,
                apply_srgb_lut,
                is_cmyk,
            )
        });
    if let Err(err) = decode_res {
        return Some(Err(err));
    }
    let Some(mut image) = Rgba32FImage::from_raw(width, height, rgba) else {
        return Some(Err(TIFF_ERROR_LAYOUT.to_string()));
    };
    if let Some((matrix, trc_lut)) = custom_icc {
        apply_icc_to_linear_srgb(&mut image, matrix, &trc_lut);
    }
    let orient: u32 = read_tiff_tag_u32(bytes, tags, TIFF_TAG_ORIENTATION, little).unwrap_or(1);
    if (2..=8).contains(&orient) {
        image = apply_exif_orientation(image, orient);
    }
    Some(Ok(image))
}

/// Attempt fast Rayon-parallel decoding of a single- or multi-page classic TIFF file.
///
/// # Arguments
/// - `&[u8]` - Complete TIFF file bytes.
///
/// # Returns
/// `Option<Result<Vec<Rgba32FImage>, String>>` - `None` when exotic TIFF features need fallback.
pub(crate) fn try_decode_tiff_fast(bytes: &[u8]) -> Option<Result<Vec<Rgba32FImage>, String>> {
    if bytes.len() < 8 {
        return None;
    }
    let little: bool = if &bytes[0..2] == TIFF_LITTLE {
        true
    } else if &bytes[0..2] == TIFF_BIG {
        false
    } else {
        return None;
    };
    if tiff_u16(bytes, 2, little)? != TIFF_MAGIC_CLASSIC {
        return None;
    }
    let mut next_off: usize = tiff_u32(bytes, 4, little)? as usize;
    let mut visited: BTreeSet<usize> = BTreeSet::new();
    let mut pages: Vec<Rgba32FImage> = Vec::new();
    let mut total_pixels: usize = 0;
    while next_off != 0 {
        if !visited.insert(next_off) {
            break;
        }
        if pages.len() >= MAX_FRAMES {
            return Some(Err(FORMAT_ERROR_FRAMES.to_string()));
        }
        let (tags, next): (TiffTagMap, usize) =
            match parse_classic_tiff_ifd(bytes, next_off, little) {
                Ok(parsed) => parsed,
                Err(err) => return Some(Err(err)),
            };
        let page: Rgba32FImage = match try_decode_classic_ifd_fast(bytes, &tags, little)? {
            Ok(img) => img,
            Err(err) => return Some(Err(err)),
        };
        let pixels: usize = (page.width() as usize).saturating_mul(page.height() as usize);
        total_pixels = total_pixels.saturating_add(pixels);
        if let Err(err) = validate_total_pixels(total_pixels) {
            return Some(Err(err));
        }
        pages.push(page);
        next_off = next;
    }
    if pages.is_empty() {
        return Some(Err(TIFF_ERROR_HEADER.to_string()));
    }
    Some(Ok(pages))
}

/// Decode all pages of a classic multi-page TIFF file into ordered linear RGBA32F images.
///
/// # Arguments
/// - `&[u8]` - Complete TIFF file bytes.
///
/// # Returns
/// `Result<Vec<Rgba32FImage>, String>` - Decoded page images or a descriptive error.
pub(crate) fn decode_tiff_multipage_bytes(bytes: &[u8]) -> Result<Vec<Rgba32FImage>, String> {
    validate_input(bytes)?;
    if let Some(res) = try_decode_tiff_fast(bytes) {
        return res;
    }
    decode_raster(bytes, ImageFormat::Tiff)
}

/// Read the first integer value of a 20-byte BigTIFF directory entry without allocating buffers.
///
/// # Arguments
/// - `&[u8]` - Complete BigTIFF file bytes.
/// - `usize` - Offset of the 20-byte entry.
/// - `u16` - BigTIFF field type.
/// - `u64` - Element count.
/// - `bool` - True for little-endian BigTIFF.
///
/// # Returns
/// `Option<u64>` - First integer value when readable within bounds.
fn read_bigtiff_entry_u64(
    bytes: &[u8],
    entry: usize,
    ftype: u16,
    count: u64,
    little: bool,
) -> Option<u64> {
    if count == 0 {
        return None;
    }
    let val_off: usize = entry.checked_add(12)?;
    match ftype {
        1 => {
            if count <= 8 {
                Some(u64::from(*bytes.get(val_off)?))
            } else {
                let ptr: usize = usize::try_from(tiff_u64(bytes, val_off, little)?).ok()?;
                Some(u64::from(*bytes.get(ptr)?))
            }
        }
        3 => {
            if count <= 4 {
                Some(u64::from(tiff_u16(bytes, val_off, little)?))
            } else {
                let ptr: usize = usize::try_from(tiff_u64(bytes, val_off, little)?).ok()?;
                Some(u64::from(tiff_u16(bytes, ptr, little)?))
            }
        }
        4 => {
            if count <= 2 {
                Some(u64::from(tiff_u32(bytes, val_off, little)?))
            } else {
                let ptr: usize = usize::try_from(tiff_u64(bytes, val_off, little)?).ok()?;
                Some(u64::from(tiff_u32(bytes, ptr, little)?))
            }
        }
        16 | 18 => {
            if count == 1 {
                tiff_u64(bytes, val_off, little)
            } else {
                let ptr: usize = usize::try_from(tiff_u64(bytes, val_off, little)?).ok()?;
                tiff_u64(bytes, ptr, little)
            }
        }
        _ => None,
    }
}

/// Inspect a BigTIFF (`version = 43`) file header and IFD chain with zero pixel allocation.
///
/// # Arguments
/// - `&[u8]` - BigTIFF byte slice (header and IFD structures).
///
/// # Returns
/// `Result<BigTiffInfo, String>` - Streaming BigTIFF summary or a validation error.
pub(crate) fn inspect_bigtiff_bytes(bytes: &[u8]) -> Result<BigTiffInfo, String> {
    if bytes.len() < 16 || bytes.len() > MAX_INPUT_BYTES {
        return Err(TIFF_ERROR_BIGTIFF.to_string());
    }
    let little: bool = if &bytes[0..2] == TIFF_LITTLE {
        true
    } else if &bytes[0..2] == TIFF_BIG {
        false
    } else {
        return Err(TIFF_ERROR_BIGTIFF.to_string());
    };
    let version: u16 = tiff_u16(bytes, 2, little).ok_or_else(|| TIFF_ERROR_BIGTIFF.to_string())?;
    let offset_byte_size: u16 =
        tiff_u16(bytes, 4, little).ok_or_else(|| TIFF_ERROR_BIGTIFF.to_string())?;
    let reserved: u16 = tiff_u16(bytes, 6, little).ok_or_else(|| TIFF_ERROR_BIGTIFF.to_string())?;
    if version != TIFF_MAGIC_BIGTIFF
        || offset_byte_size != TIFF_BIGTIFF_OFFSET_BYTES
        || reserved != 0
    {
        return Err(TIFF_ERROR_BIGTIFF.to_string());
    }
    let first_ifd_offset: u64 =
        tiff_u64(bytes, 8, little).ok_or_else(|| TIFF_ERROR_BIGTIFF.to_string())?;
    let mut visited: BTreeSet<u64> = BTreeSet::new();
    let mut cursor: u64 = first_ifd_offset;
    let mut ifds: Vec<BigTiffIfdInfo> = Vec::new();
    while cursor != 0 && ifds.len() < BIGTIFF_MAX_IFDS {
        if cursor < 16 {
            return Err(TIFF_ERROR_BIGTIFF.to_string());
        }
        if !visited.insert(cursor) {
            break;
        }
        let off: usize = usize::try_from(cursor).map_err(|_| TIFF_ERROR_BIGTIFF.to_string())?;
        let entry_count: u64 =
            tiff_u64(bytes, off, little).ok_or_else(|| TIFF_ERROR_BIGTIFF.to_string())?;
        let count_usize: usize =
            usize::try_from(entry_count).map_err(|_| TIFF_ERROR_BIGTIFF.to_string())?;
        if count_usize > BIGTIFF_MAX_ENTRIES {
            return Err(TIFF_ERROR_BIGTIFF.to_string());
        }
        let entries_start: usize = off
            .checked_add(8)
            .ok_or_else(|| TIFF_ERROR_BIGTIFF.to_string())?;
        let table_bytes: usize = count_usize
            .checked_mul(20)
            .ok_or_else(|| TIFF_ERROR_BIGTIFF.to_string())?;
        let next_pos: usize = entries_start
            .checked_add(table_bytes)
            .ok_or_else(|| TIFF_ERROR_BIGTIFF.to_string())?;
        let next_end: usize = next_pos
            .checked_add(8)
            .ok_or_else(|| TIFF_ERROR_BIGTIFF.to_string())?;
        if next_end > bytes.len() {
            return Err(TIFF_ERROR_BIGTIFF.to_string());
        }
        let mut info: BigTiffIfdInfo = BigTiffIfdInfo {
            offset: cursor,
            entry_count,
            ..BigTiffIfdInfo::default()
        };
        for idx in 0..count_usize {
            let entry: usize = entries_start + idx * 20;
            let tag: u16 =
                tiff_u16(bytes, entry, little).ok_or_else(|| TIFF_ERROR_BIGTIFF.to_string())?;
            let ftype: u16 =
                tiff_u16(bytes, entry + 2, little).ok_or_else(|| TIFF_ERROR_BIGTIFF.to_string())?;
            let count: u64 =
                tiff_u64(bytes, entry + 4, little).ok_or_else(|| TIFF_ERROR_BIGTIFF.to_string())?;
            match tag {
                TIFF_TAG_WIDTH => {
                    if let Some(v) = read_bigtiff_entry_u64(bytes, entry, ftype, count, little) {
                        info.set_width(v);
                    }
                }
                TIFF_TAG_HEIGHT => {
                    if let Some(v) = read_bigtiff_entry_u64(bytes, entry, ftype, count, little) {
                        info.set_height(v);
                    }
                }
                TIFF_TAG_BITS_PER_SAMPLE => {
                    if let Some(v) = read_bigtiff_entry_u64(bytes, entry, ftype, count, little) {
                        info.set_bits_per_sample(v.min(u64::from(u16::MAX)) as u16);
                    }
                }
                TIFF_TAG_COMPRESSION => {
                    if let Some(v) = read_bigtiff_entry_u64(bytes, entry, ftype, count, little) {
                        info.set_compression(v.min(u64::from(u16::MAX)) as u16);
                    }
                }
                TIFF_TAG_PHOTOMETRIC => {
                    if let Some(v) = read_bigtiff_entry_u64(bytes, entry, ftype, count, little) {
                        info.set_photometric(v.min(u64::from(u16::MAX)) as u16);
                    }
                }
                TIFF_TAG_SAMPLES_PER_PIXEL => {
                    if let Some(v) = read_bigtiff_entry_u64(bytes, entry, ftype, count, little) {
                        info.set_samples_per_pixel(v.min(u64::from(u16::MAX)) as u16);
                    }
                }
                TIFF_TAG_SAMPLE_FORMAT => {
                    if let Some(v) = read_bigtiff_entry_u64(bytes, entry, ftype, count, little) {
                        info.set_sample_format(v.min(u64::from(u16::MAX)) as u16);
                    }
                }
                TIFF_TAG_STRIP_OFFSETS | TIFF_TAG_TILE_OFFSETS => {
                    info.set_strip_or_tile_count(count);
                }
                _ => {}
            }
        }
        ifds.push(info);
        cursor = tiff_u64(bytes, next_pos, little).ok_or_else(|| TIFF_ERROR_BIGTIFF.to_string())?;
    }
    Ok(BigTiffInfo {
        little_endian: little,
        version,
        offset_byte_size,
        first_ifd_offset,
        ifds,
    })
}
