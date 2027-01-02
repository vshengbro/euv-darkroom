use super::*;

/// Convert one non-negative linear RGB triplet into a 4-byte Radiance RGBE pixel.
///
/// # Arguments
/// - `[f32; 3]` - Linear RGB channels.
///
/// # Returns
/// `[u8; 4]` - Shared-exponent Radiance RGBE bytes.
fn rgb_to_rgbe(rgb: [f32; 3]) -> [u8; 4] {
    let r: f32 = rgb[0].max(0.0);
    let g: f32 = rgb[1].max(0.0);
    let b: f32 = rgb[2].max(0.0);
    let peak: f32 = r.max(g).max(b);
    if peak < 1.0e-32 {
        return [0, 0, 0, 0];
    }
    let exp_raw: i32 = ((peak.to_bits() >> 23) & 0xFF) as i32 - 126;
    let exp_clamped: i32 = exp_raw.clamp(-126, 126);
    let inv_pow: f32 = f32::from_bits(((127 - exp_clamped) as u32) << 23);
    let rb: u8 = (r * inv_pow * 256.0).round().clamp(0.0, 255.0) as u8;
    let gb: u8 = (g * inv_pow * 256.0).round().clamp(0.0, 255.0) as u8;
    let bb: u8 = (b * inv_pow * 256.0).round().clamp(0.0, 255.0) as u8;
    let eb: u8 = (exp_clamped + 128) as u8;
    [rb, gb, bb, eb]
}

/// Convert one 4-byte Radiance RGBE pixel back to linear RGB scaled by `inv_exposure`.
///
/// # Arguments
/// - `[u8; 4]` - Radiance RGBE bytes.
/// - `f32` - Reciprocal accumulated header exposure factor.
///
/// # Returns
/// `[f32; 3]` - Linear RGB channels.
fn rgbe_to_rgb(rgbe: [u8; 4], inv_exposure: f32) -> [f32; 3] {
    if rgbe[3] == 0 {
        return [0.0, 0.0, 0.0];
    }
    let exp: i32 = i32::from(rgbe[3]) - 136;
    let base: f32 = if exp >= -126 {
        f32::from_bits(((exp + 127) as u32) << 23)
    } else {
        2.0_f32.powi(exp)
    };
    let scale: f32 = base * inv_exposure;
    [
        f32::from(rgbe[0]) * scale,
        f32::from(rgbe[1]) * scale,
        f32::from(rgbe[2]) * scale,
    ]
}

/// Compress one single-channel Radiance scanline byte slice with adaptive RLE.
///
/// # Arguments
/// - `&[u8]` - Channel bytes for one scanline.
/// - `&mut Vec<u8>` - Destination RLE stream buffer.
///
/// # Returns
/// `()` - Appends compressed tokens to `out`.
fn encode_hdr_rle_channel(channel: &[u8], out: &mut Vec<u8>) {
    let len: usize = channel.len();
    let mut pos: usize = 0;
    while pos < len {
        let cur: u8 = channel[pos];
        let mut run: usize = 1;
        let max_run: usize = (len - pos).min(127);
        while run < max_run && channel[pos + run] == cur {
            run += 1;
        }
        if run >= 4 {
            out.push((128 + run) as u8);
            out.push(cur);
            pos += run;
            continue;
        }
        let start: usize = pos;
        pos += 1;
        let limit: usize = (start + 128).min(len);
        while pos < limit {
            let b: u8 = channel[pos];
            if pos + 3 < len
                && channel[pos + 1] == b
                && channel[pos + 2] == b
                && channel[pos + 3] == b
            {
                break;
            }
            pos += 1;
        }
        let lit: &[u8] = &channel[start..pos];
        out.push(lit.len() as u8);
        out.extend_from_slice(lit);
    }
}

/// Encode one RGBA32F scanline into Radiance RGBE bytes (new-style RLE when width allows).
///
/// # Arguments
/// - `&[[f32; 4]]` - One row of linear RGBA32F pixels.
///
/// # Returns
/// `Vec<u8>` - Encoded Radiance scanline bytes.
fn encode_hdr_scanline(row: &[[f32; 4]]) -> Vec<u8> {
    let width: usize = row.len();
    if !(HDR_RLE_MIN_WIDTH..=HDR_RLE_MAX_WIDTH).contains(&width) {
        let mut raw: Vec<u8> = Vec::with_capacity(width * 4);
        for px in row {
            raw.extend_from_slice(&rgb_to_rgbe([px[0], px[1], px[2]]));
        }
        return raw;
    }
    let mut r_ch: Vec<u8> = Vec::with_capacity(width);
    let mut g_ch: Vec<u8> = Vec::with_capacity(width);
    let mut b_ch: Vec<u8> = Vec::with_capacity(width);
    let mut e_ch: Vec<u8> = Vec::with_capacity(width);
    for px in row {
        let rgbe: [u8; 4] = rgb_to_rgbe([px[0], px[1], px[2]]);
        r_ch.push(rgbe[0]);
        g_ch.push(rgbe[1]);
        b_ch.push(rgbe[2]);
        e_ch.push(rgbe[3]);
    }
    let mut out: Vec<u8> = Vec::with_capacity(4 + width * 2);
    out.push(2);
    out.push(2);
    out.push((width >> 8) as u8);
    out.push((width & 0xFF) as u8);
    encode_hdr_rle_channel(&r_ch, &mut out);
    encode_hdr_rle_channel(&g_ch, &mut out);
    encode_hdr_rle_channel(&b_ch, &mut out);
    encode_hdr_rle_channel(&e_ch, &mut out);
    out
}

/// Encode a linear RGBA32F image into Radiance `.hdr` (32-bit RLE RGBE) in parallel.
///
/// # Arguments
/// - `&Rgba32FImage` - Validated linear RGBA32F image.
///
/// # Returns
/// `Result<Vec<u8>, String>` - Complete Radiance `.hdr` byte stream or an error.
pub(crate) fn encode_hdr_parallel(image: &Rgba32FImage) -> Result<Vec<u8>, String> {
    validate_image(image)?;
    let width: usize = image.width() as usize;
    let height: usize = image.height() as usize;
    let pixels: &[[f32; 4]] = image.as_raw().as_chunks::<4>().0;
    let rows: Vec<Vec<u8>> = (0..height)
        .into_par_iter()
        .map(|y: usize| encode_hdr_scanline(&pixels[y * width..(y + 1) * width]))
        .collect();
    let header: String = format!("{HDR_HEADER_PREAMBLE}-Y {height} +X {width}\n");
    let body_len: usize = rows.iter().map(|row: &Vec<u8>| row.len()).sum();
    let mut out: Vec<u8> = Vec::with_capacity(header.len() + body_len);
    out.extend_from_slice(header.as_bytes());
    for row in rows {
        out.extend_from_slice(&row);
    }
    Ok(out)
}

/// Read one LF-terminated ASCII header line starting at `cursor` and advance `cursor`.
///
/// # Arguments
/// - `&'a [u8]` - Complete file bytes.
/// - `&mut usize` - Byte cursor updated past the newline.
///
/// # Returns
/// `Option<&'a str>` - Borrowed line without trailing CR/LF when valid UTF-8.
fn take_ascii_line<'a>(bytes: &'a [u8], cursor: &mut usize) -> Option<&'a str> {
    let start: usize = *cursor;
    if start >= bytes.len() {
        return None;
    }
    let rel_end: usize = bytes[start..].iter().position(|&b: &u8| b == HDR_BYTE_LF)?;
    let mut end: usize = start + rel_end;
    *cursor = end + 1;
    if end > start && bytes[end - 1] == HDR_BYTE_CR {
        end -= 1;
    }
    str::from_utf8(&bytes[start..end]).ok()
}

/// Parse Radiance HDR resolution line (`-Y h +X w` and orientation flips).
///
/// # Arguments
/// - `&str` - Resolution line text.
///
/// # Returns
/// `Result<(u32, u32, bool, bool), String>` - `(width, height, flip_y, flip_x)` or an error.
fn parse_hdr_resolution(line: &str) -> Result<(u32, u32, bool, bool), String> {
    let parts: Vec<&str> = line.split_whitespace().collect();
    if parts.len() != 4 {
        return Err(HDR_ERROR_RESOLUTION.to_string());
    }
    let flip_y: bool = if parts[0] == HDR_AXIS_NEG_Y {
        false
    } else if parts[0] == HDR_AXIS_POS_Y {
        true
    } else {
        return Err(HDR_ERROR_RESOLUTION.to_string());
    };
    let height: u32 = parts[1]
        .parse::<u32>()
        .map_err(|_| HDR_ERROR_RESOLUTION.to_string())?;
    let flip_x: bool = if parts[2] == HDR_AXIS_POS_X {
        false
    } else if parts[2] == HDR_AXIS_NEG_X {
        true
    } else {
        return Err(HDR_ERROR_RESOLUTION.to_string());
    };
    let width: u32 = parts[3]
        .parse::<u32>()
        .map_err(|_| HDR_ERROR_RESOLUTION.to_string())?;
    validate_dimensions(width, height)?;
    Ok((width, height, flip_y, flip_x))
}

/// Decode one Radiance RGBE scanline (new-style RLE, old-style RLE, or uncompressed) into `dst`.
///
/// # Arguments
/// - `&[u8]` - Complete HDR file bytes.
/// - `&mut usize` - Byte cursor advanced past this scanline.
/// - `&mut [[u8; 4]]` - Output RGBE pixels for one scanline (`len == width`).
///
/// # Returns
/// `Result<(), String>` - Success or a scanline corruption error.
fn decode_hdr_scanline(
    bytes: &[u8],
    cursor: &mut usize,
    dst: &mut [[u8; 4]],
) -> Result<(), String> {
    let width: usize = dst.len();
    let head: &[u8] = bytes
        .get(*cursor..*cursor + 4)
        .ok_or_else(|| HDR_ERROR_SCANLINE.to_string())?;
    let is_new_rle: bool = (HDR_RLE_MIN_WIDTH..=HDR_RLE_MAX_WIDTH).contains(&width)
        && head[0] == 2
        && head[1] == 2
        && (head[2] & 0x80) == 0
        && ((usize::from(head[2]) << 8) | usize::from(head[3])) == width;
    if is_new_rle {
        *cursor += 4;
        for ch in 0..4 {
            let mut x: usize = 0;
            while x < width {
                let code: u8 = *bytes
                    .get(*cursor)
                    .ok_or_else(|| HDR_ERROR_SCANLINE.to_string())?;
                *cursor += 1;
                if code == 0 {
                    return Err(HDR_ERROR_SCANLINE.to_string());
                }
                if code > 128 {
                    let count: usize = usize::from(code - 128);
                    let val: u8 = *bytes
                        .get(*cursor)
                        .ok_or_else(|| HDR_ERROR_SCANLINE.to_string())?;
                    *cursor += 1;
                    if x + count > width {
                        return Err(HDR_ERROR_SCANLINE.to_string());
                    }
                    for slot in &mut dst[x..x + count] {
                        slot[ch] = val;
                    }
                    x += count;
                } else {
                    let count: usize = usize::from(code);
                    if x + count > width {
                        return Err(HDR_ERROR_SCANLINE.to_string());
                    }
                    let end: usize = cursor
                        .checked_add(count)
                        .ok_or_else(|| HDR_ERROR_SCANLINE.to_string())?;
                    let lit: &[u8] = bytes
                        .get(*cursor..end)
                        .ok_or_else(|| HDR_ERROR_SCANLINE.to_string())?;
                    *cursor = end;
                    for (slot, &val) in dst[x..x + count].iter_mut().zip(lit.iter()) {
                        slot[ch] = val;
                    }
                    x += count;
                }
            }
        }
        return Ok(());
    }
    let mut x: usize = 0;
    let mut rle_shift: u32 = 0;
    while x < width {
        let end: usize = cursor
            .checked_add(4)
            .ok_or_else(|| HDR_ERROR_SCANLINE.to_string())?;
        let px: &[u8] = bytes
            .get(*cursor..end)
            .ok_or_else(|| HDR_ERROR_SCANLINE.to_string())?;
        *cursor = end;
        if px[0] == 1 && px[1] == 1 && px[2] == 1 {
            if x == 0 || rle_shift >= 24 {
                return Err(HDR_ERROR_SCANLINE.to_string());
            }
            let count: usize = usize::from(px[3]) << rle_shift;
            if count == 0 || x + count > width {
                return Err(HDR_ERROR_SCANLINE.to_string());
            }
            let prev: [u8; 4] = dst[x - 1];
            for slot in &mut dst[x..x + count] {
                *slot = prev;
            }
            x += count;
            rle_shift += 8;
        } else {
            dst[x] = [px[0], px[1], px[2], px[3]];
            x += 1;
            rle_shift = 0;
        }
    }
    Ok(())
}

/// Decode a Radiance `.hdr` (32-bit RLE or raw RGBE) file into linear RGBA32F in parallel.
///
/// # Arguments
/// - `&[u8]` - Complete Radiance `.hdr` file bytes.
///
/// # Returns
/// `Result<Rgba32FImage, String>` - Decoded linear RGBA32F image or an error.
pub(crate) fn decode_hdr_parallel(bytes: &[u8]) -> Result<Rgba32FImage, String> {
    validate_input(bytes)?;
    let mut cursor: usize = 0;
    let first: &str =
        take_ascii_line(bytes, &mut cursor).ok_or_else(|| HDR_ERROR_HEADER.to_string())?;
    let valid_magic: bool = first.starts_with(HDR_MAGIC_RADIANCE)
        || first.starts_with(HDR_MAGIC_RGBE)
        || first.starts_with(HDR_MAGIC_PREFIX);
    if !valid_magic {
        return Err(HDR_ERROR_HEADER.to_string());
    }
    let mut exposure: f32 = 1.0;
    let mut saw_blank: bool = false;
    let mut lines_read: usize = 0;
    while lines_read < 1024 {
        let line: &str =
            take_ascii_line(bytes, &mut cursor).ok_or_else(|| HDR_ERROR_HEADER.to_string())?;
        lines_read += 1;
        if line.is_empty() {
            saw_blank = true;
            break;
        }
        if let Some(fmt_val) = line.strip_prefix(HDR_FORMAT_PREFIX) {
            if fmt_val.trim() != HDR_FORMAT_RGBE {
                return Err(HDR_ERROR_FORMAT.to_string());
            }
        } else if let Some(exp_val) = line.strip_prefix(HDR_EXPOSURE_PREFIX) {
            let parsed: f32 = exp_val
                .trim()
                .parse::<f32>()
                .map_err(|_| HDR_ERROR_EXPOSURE.to_string())?;
            if !parsed.is_finite() || parsed <= 0.0 {
                return Err(HDR_ERROR_EXPOSURE.to_string());
            }
            exposure *= parsed;
        }
    }
    if !saw_blank || !exposure.is_finite() || exposure <= 0.0 {
        return Err(HDR_ERROR_HEADER.to_string());
    }
    let res_line: &str =
        take_ascii_line(bytes, &mut cursor).ok_or_else(|| HDR_ERROR_RESOLUTION.to_string())?;
    let (width, height, flip_y, flip_x): (u32, u32, bool, bool) = parse_hdr_resolution(res_line)?;
    let w: usize = width as usize;
    let h: usize = height as usize;
    let mut rgbe: Vec<[u8; 4]> = vec![[0; 4]; w * h];
    for y in 0..h {
        let row_slice: &mut [[u8; 4]] = &mut rgbe[y * w..(y + 1) * w];
        decode_hdr_scanline(bytes, &mut cursor, row_slice)?;
    }
    let inv_exposure: f32 = 1.0 / exposure;
    let mut rgba: Vec<f32> = vec![0.0; w * h * 4];
    rgba.par_chunks_exact_mut(w * 4).enumerate().for_each(
        |(dst_y, dst_row): (usize, &mut [f32])| {
            let src_y: usize = if flip_y { h - 1 - dst_y } else { dst_y };
            let src_row: &[[u8; 4]] = &rgbe[src_y * w..(src_y + 1) * w];
            let dst_px: &mut [[f32; 4]] = dst_row.as_chunks_mut::<4>().0;
            for (dst_x, out_px) in dst_px.iter_mut().enumerate() {
                let src_x: usize = if flip_x { w - 1 - dst_x } else { dst_x };
                let rgb: [f32; 3] = rgbe_to_rgb(src_row[src_x], inv_exposure);
                *out_px = [rgb[0], rgb[1], rgb[2], 1.0];
            }
        },
    );
    let img: Rgba32FImage =
        Rgba32FImage::from_raw(width, height, rgba).ok_or_else(|| HDR_ERROR_HEADER.to_string())?;
    validate_image(&img)?;
    Ok(img)
}

/// Encode a linear RGBA32F image into little-endian RGB Portable FloatMap (`.pfm`) in parallel.
///
/// # Arguments
/// - `&Rgba32FImage` - Validated linear RGBA32F image.
///
/// # Returns
/// `Result<Vec<u8>, String>` - Complete `.pfm` byte stream (bottom-to-top rows) or an error.
pub(crate) fn encode_pfm_parallel(image: &Rgba32FImage) -> Result<Vec<u8>, String> {
    validate_image(image)?;
    let width: usize = image.width() as usize;
    let height: usize = image.height() as usize;
    let header: String = format!("{PFM_MAGIC_RGB}\n{width} {height}\n-1.0\n");
    let row_bytes: usize = width
        .checked_mul(12)
        .ok_or_else(|| FORMAT_ERROR_MEMORY.to_string())?;
    let body_bytes: usize = row_bytes
        .checked_mul(height)
        .ok_or_else(|| FORMAT_ERROR_MEMORY.to_string())?;
    let total_bytes: usize = header
        .len()
        .checked_add(body_bytes)
        .ok_or_else(|| FORMAT_ERROR_MEMORY.to_string())?;
    let mut out: Vec<u8> = vec![0; total_bytes];
    out[..header.len()].copy_from_slice(header.as_bytes());
    let pixels: &[[f32; 4]] = image.as_raw().as_chunks::<4>().0;
    let body: &mut [u8] = &mut out[header.len()..];
    body.par_chunks_exact_mut(row_bytes).enumerate().for_each(
        |(pfm_y, dst_row): (usize, &mut [u8])| {
            let src_y: usize = height - 1 - pfm_y;
            let src_row: &[[f32; 4]] = &pixels[src_y * width..(src_y + 1) * width];
            for (dst_px, src_px) in dst_row
                .as_chunks_mut::<12>()
                .0
                .iter_mut()
                .zip(src_row.iter())
            {
                dst_px[0..4].copy_from_slice(&src_px[0].to_le_bytes());
                dst_px[4..8].copy_from_slice(&src_px[1].to_le_bytes());
                dst_px[8..12].copy_from_slice(&src_px[2].to_le_bytes());
            }
        },
    );
    Ok(out)
}

/// Decode a little- or big-endian Portable FloatMap (`.pfm` `PF` RGB or `Pf` grayscale) in parallel.
///
/// # Arguments
/// - `&[u8]` - Complete `.pfm` file bytes.
///
/// # Returns
/// `Result<Rgba32FImage, String>` - Decoded linear RGBA32F image or an error.
pub(crate) fn decode_pfm_parallel(bytes: &[u8]) -> Result<Rgba32FImage, String> {
    validate_input(bytes)?;
    let mut cursor: usize = 0;
    let magic: &str = take_ascii_line(bytes, &mut cursor)
        .ok_or_else(|| PFM_ERROR_HEADER.to_string())?
        .trim();
    let channels: usize = if magic == PFM_MAGIC_RGB {
        3
    } else if magic == PFM_MAGIC_GRAY {
        1
    } else {
        return Err(PFM_ERROR_HEADER.to_string());
    };
    let dims_line: &str =
        take_ascii_line(bytes, &mut cursor).ok_or_else(|| PFM_ERROR_HEADER.to_string())?;
    let dims: Vec<&str> = dims_line.split_whitespace().collect();
    if dims.len() != 2 {
        return Err(PFM_ERROR_HEADER.to_string());
    }
    let width: u32 = dims[0]
        .parse::<u32>()
        .map_err(|_| PFM_ERROR_HEADER.to_string())?;
    let height: u32 = dims[1]
        .parse::<u32>()
        .map_err(|_| PFM_ERROR_HEADER.to_string())?;
    validate_dimensions(width, height)?;
    let scale_line: &str = take_ascii_line(bytes, &mut cursor)
        .ok_or_else(|| PFM_ERROR_SCALE.to_string())?
        .trim();
    let raw_scale: f32 = scale_line
        .parse::<f32>()
        .map_err(|_| PFM_ERROR_SCALE.to_string())?;
    if !raw_scale.is_finite() || raw_scale == 0.0 {
        return Err(PFM_ERROR_SCALE.to_string());
    }
    let little: bool = raw_scale < 0.0;
    let scale: f32 = raw_scale.abs();
    let w: usize = width as usize;
    let h: usize = height as usize;
    let row_bytes: usize = w
        .checked_mul(channels)
        .and_then(|v: usize| v.checked_mul(4))
        .ok_or_else(|| FORMAT_ERROR_MEMORY.to_string())?;
    let body_bytes: usize = row_bytes
        .checked_mul(h)
        .ok_or_else(|| FORMAT_ERROR_MEMORY.to_string())?;
    let end: usize = cursor
        .checked_add(body_bytes)
        .ok_or_else(|| PFM_ERROR_TRUNCATED.to_string())?;
    let body: &[u8] = bytes
        .get(cursor..end)
        .ok_or_else(|| PFM_ERROR_TRUNCATED.to_string())?;
    let mut rgba: Vec<f32> = vec![0.0; w * h * 4];
    let has_nonfinite: AtomicBool = AtomicBool::new(false);
    rgba.par_chunks_exact_mut(w * 4).enumerate().for_each(
        |(dst_y, dst_row): (usize, &mut [f32])| {
            let src_y: usize = h - 1 - dst_y;
            let src_row: &[u8] = &body[src_y * row_bytes..(src_y + 1) * row_bytes];
            let dst_px: &mut [[f32; 4]] = dst_row.as_chunks_mut::<4>().0;
            if channels == 3 {
                for (out_px, chunk) in dst_px.iter_mut().zip(src_row.as_chunks::<12>().0.iter()) {
                    let (r, g, b): (f32, f32, f32) = if little {
                        (
                            f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]),
                            f32::from_le_bytes([chunk[4], chunk[5], chunk[6], chunk[7]]),
                            f32::from_le_bytes([chunk[8], chunk[9], chunk[10], chunk[11]]),
                        )
                    } else {
                        (
                            f32::from_be_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]),
                            f32::from_be_bytes([chunk[4], chunk[5], chunk[6], chunk[7]]),
                            f32::from_be_bytes([chunk[8], chunk[9], chunk[10], chunk[11]]),
                        )
                    };
                    let sr: f32 = r * scale;
                    let sg: f32 = g * scale;
                    let sb: f32 = b * scale;
                    if !sr.is_finite() || !sg.is_finite() || !sb.is_finite() {
                        has_nonfinite.store(true, Ordering::Relaxed);
                        return;
                    }
                    *out_px = [sr, sg, sb, 1.0];
                }
            } else {
                for (out_px, chunk) in dst_px.iter_mut().zip(src_row.as_chunks::<4>().0.iter()) {
                    let raw: f32 = if little {
                        f32::from_le_bytes(*chunk)
                    } else {
                        f32::from_be_bytes(*chunk)
                    };
                    let sv: f32 = raw * scale;
                    if !sv.is_finite() {
                        has_nonfinite.store(true, Ordering::Relaxed);
                        return;
                    }
                    *out_px = [sv, sv, sv, 1.0];
                }
            }
        },
    );
    if has_nonfinite.load(Ordering::Relaxed) {
        return Err(FORMAT_ERROR_NONFINITE.to_string());
    }
    Rgba32FImage::from_raw(width, height, rgba).ok_or_else(|| PFM_ERROR_HEADER.to_string())
}
