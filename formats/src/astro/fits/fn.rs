use super::*;

/// Extract the inner body of a FITS single-quoted string preserving escaped `''` pairs.
///
/// # Arguments
/// - `&str` - Trimmed card value starting with a single quote.
///
/// # Returns
/// `&str` - Raw inner string before `''` unescaping with trailing spaces trimmed.
fn parse_fits_quoted(raw: &str) -> &str {
    let bytes: &[u8] = raw.as_bytes();
    let mut pos: usize = 1;
    while pos < bytes.len() {
        if bytes[pos] == FITS_BYTE_QUOTE {
            if pos + 1 < bytes.len() && bytes[pos + 1] == FITS_BYTE_QUOTE {
                pos += 2;
                continue;
            }
            return raw[1..pos].trim_end();
        }
        pos += 1;
    }
    raw
}

/// Parse one 80-byte FITS card.
///
/// # Arguments
/// - `&[u8]` - One FITS card.
///
/// # Returns
/// `Result<(&str, Option<&str>), String>` - Keyword and optional value.
fn parse_card(card: &[u8]) -> Result<(&str, Option<&str>), String> {
    let text: &str = str::from_utf8(card)
        .map_err(|_| format!("{FITS_ERROR_HEADER}: {}", String::from_utf8_lossy(card)))?;
    let keyword: &str = text.get(..8).unwrap_or_default().trim();
    let value: Option<&str> = text.get(10..).map(|raw: &str| {
        let raw: &str = raw.trim();
        if raw.starts_with('\'') {
            parse_fits_quoted(raw)
        } else {
            raw.split('/').next().unwrap_or(raw).trim()
        }
    });
    Ok((keyword, value))
}

/// Read FITS cards through END and return the padded data offset.
///
/// # Arguments
/// - `&[u8]` - Entire FITS file.
/// - `usize` - Header start offset.
///
/// # Returns
/// `Result<(BTreeMap<String, String>, usize), String>` - Header values and data offset.
fn read_header(bytes: &[u8], start: usize) -> Result<(BTreeMap<String, String>, usize), String> {
    let mut values: BTreeMap<String, String> = BTreeMap::new();
    let mut offset: usize = start;
    loop {
        let end: usize = offset
            .checked_add(FITS_CARD_SIZE)
            .ok_or_else(|| FITS_ERROR_HEADER.to_string())?;
        let card: &[u8] = bytes
            .get(offset..end)
            .ok_or_else(|| FITS_ERROR_TRUNCATED.to_string())?;
        let (keyword, value): (&str, Option<&str>) = parse_card(card)?;
        if keyword == FITS_KEY_END {
            let data_offset: usize = start
                .checked_add(
                    (offset - start)
                        .checked_add(FITS_CARD_SIZE)
                        .ok_or_else(|| FITS_ERROR_HEADER.to_string())?,
                )
                .ok_or_else(|| FITS_ERROR_HEADER.to_string())?
                .div_ceil(FITS_BLOCK_SIZE)
                .checked_mul(FITS_BLOCK_SIZE)
                .ok_or_else(|| FITS_ERROR_HEADER.to_string())?;
            return Ok((values, data_offset));
        }
        if let Some(value) = value {
            values.insert(keyword.to_string(), value.replace("''", "'"));
        }
        offset = end;
    }
}

/// Extracts primary FITS header key-value cards for metadata inspection.
///
/// # Arguments
/// - `&[u8]` - Encoded FITS file bytes.
///
/// # Returns
/// `BTreeMap<String, String>` - Header keywords or empty map if invalid.
pub(crate) fn parse_fits_headers(bytes: &[u8]) -> BTreeMap<String, String> {
    if bytes.len() < FITS_CARD_SIZE || &bytes[..8] != FITS_SIMPLE {
        return BTreeMap::new();
    }
    read_header(bytes, 0)
        .map(|(headers, _): (BTreeMap<String, String>, usize)| headers)
        .unwrap_or_default()
}

/// Read a mandatory integer header value.
///
/// # Arguments
/// - `&BTreeMap<String, String>` - Parsed header values.
/// - `&str` - Header keyword.
///
/// # Returns
/// `Result<i64, String>` - Integer value or an error.
fn integer(header: &BTreeMap<String, String>, keyword: &str) -> Result<i64, String> {
    header
        .get(keyword)
        .ok_or_else(|| format!("{FITS_ERROR_HEADER}: missing {keyword}"))?
        .parse()
        .map_err(|_| format!("{FITS_ERROR_HEADER}: invalid {keyword}"))
}

/// Read a floating-point header value with a default.
///
/// # Arguments
/// - `&BTreeMap<String, String>` - Parsed header values.
/// - `&str` - Header keyword.
/// - `f64` - Value used when the keyword is absent.
///
/// # Returns
/// `Result<f64, String>` - Floating-point value or an error.
fn real(header: &BTreeMap<String, String>, keyword: &str, default: f64) -> Result<f64, String> {
    header
        .get(keyword)
        .map(|value: &String| value.replace('D', "E"))
        .as_deref()
        .map_or(Ok(default), |value: &str| {
            value
                .parse()
                .map_err(|_| format!("{FITS_ERROR_HEADER}: invalid {keyword}"))
        })
}

/// Round a FITS data-unit size up to a complete block.
///
/// # Arguments
/// - `usize` - Unpadded data-unit size.
///
/// # Returns
/// `Result<usize, String>` - Padded size or an overflow error.
fn padded(data_size: usize) -> Result<usize, String> {
    data_size
        .checked_add(FITS_BLOCK_SIZE - 1)
        .map(|value: usize| value / FITS_BLOCK_SIZE * FITS_BLOCK_SIZE)
        .ok_or_else(|| FITS_ERROR_SIZE.to_string())
}

/// Read one big-endian FITS sample and widen it to f64.
///
/// # Arguments
/// - `&[u8]` - FITS data unit.
/// - `usize` - Sample index.
/// - `i32` - FITS BITPIX value.
///
/// # Returns
/// `Result<f64, String>` - Sample value or an error.
fn read_sample(data: &[u8], index: usize, bitpix: i32) -> Result<f64, String> {
    let width: usize = (bitpix.unsigned_abs() as usize) / 8;
    let byte_index: usize = index
        .checked_mul(width)
        .ok_or_else(|| FITS_ERROR_SIZE.to_string())?;
    let raw: &[u8] = data
        .get(byte_index..byte_index + width)
        .ok_or_else(|| FITS_ERROR_TRUNCATED.to_string())?;
    Ok(match bitpix {
        8 => f64::from(raw[0]),
        16 => f64::from(i16::from_be_bytes([raw[0], raw[1]])),
        32 => f64::from(i32::from_be_bytes([raw[0], raw[1], raw[2], raw[3]])),
        64 => i64::from_be_bytes([
            raw[0], raw[1], raw[2], raw[3], raw[4], raw[5], raw[6], raw[7],
        ]) as f64,
        -32 => f64::from(f32::from_be_bytes([raw[0], raw[1], raw[2], raw[3]])),
        -64 => f64::from_be_bytes([
            raw[0], raw[1], raw[2], raw[3], raw[4], raw[5], raw[6], raw[7],
        ]),
        _ => return Err(FITS_ERROR_BITPIX.to_string()),
    })
}

/// Maps a FITS BAYERPAT keyword value to the internal Bayer pattern tile (`0=R, 1=G, 2=B`).
///
/// # Arguments
/// - `&BTreeMap<String, String>` - Parsed FITS header map.
///
/// # Returns
/// `Option<[usize; 4]>` - Bayer tile when a supported pattern is declared.
fn fits_bayer_tile(header: &BTreeMap<String, String>) -> Option<[usize; 4]> {
    let pat: String = header.get(FITS_KEY_BAYERPAT)?.trim().to_ascii_uppercase();
    match pat.as_str() {
        FITS_BAYER_RGGB => Some([0, 1, 1, 2]),
        FITS_BAYER_GRBG => Some([1, 0, 2, 1]),
        FITS_BAYER_GBRG => Some([1, 2, 0, 1]),
        FITS_BAYER_BGGR => Some([2, 1, 1, 0]),
        _ => None,
    }
}

/// Decode one planar FITS channel into an interleaved RGBA32F slice using specialized parallel loops.
///
/// # Arguments
/// - `&[u8]` - Planar channel bytes.
/// - `&mut [f32]` - Interleaved RGBA32F destination buffer.
/// - `usize` - Channel index (`0..channels`).
/// - `usize` - Total channel count (`1`, `3`, or `4`).
/// - `i32` - FITS BITPIX code.
/// - `f64` - FITS BSCALE multiplier.
/// - `f64` - FITS BZERO offset.
///
/// # Returns
/// `Result<(), String>` - Success or an invalid-sample error.
fn decode_fits_channel_fast(
    plane: &[u8],
    pixels: &mut [f32],
    channel: usize,
    channels: usize,
    bitpix: i32,
    scale: f64,
    zero: f64,
) -> Result<(), String> {
    let identity: bool = scale == 1.0 && zero == 0.0;
    match bitpix {
        -32 => pixels
            .par_chunks_exact_mut(4)
            .zip(plane.par_chunks_exact(4))
            .with_min_len(8192)
            .try_for_each(|(px, raw): (&mut [f32], &[u8])| -> Result<(), String> {
                let raw_f: f32 = f32::from_be_bytes([raw[0], raw[1], raw[2], raw[3]]);
                if raw_f.is_nan() {
                    px.copy_from_slice(&[0.0; 4]);
                    return Ok(());
                }
                let value: f32 = if identity {
                    raw_f
                } else {
                    (f64::from(raw_f) * scale + zero) as f32
                };
                if !value.is_finite() {
                    return Err(FITS_ERROR_SAMPLE.to_string());
                }
                if channels == 1 {
                    px[0] = value;
                    px[1] = value;
                    px[2] = value;
                } else {
                    px[channel] = value;
                }
                Ok(())
            }),
        16 => pixels
            .par_chunks_exact_mut(4)
            .zip(plane.par_chunks_exact(2))
            .with_min_len(8192)
            .try_for_each(|(px, raw): (&mut [f32], &[u8])| -> Result<(), String> {
                let raw_i: i16 = i16::from_be_bytes([raw[0], raw[1]]);
                let value: f32 = (f64::from(raw_i) * scale + zero) as f32;
                if !value.is_finite() {
                    return Err(FITS_ERROR_SAMPLE.to_string());
                }
                if channels == 1 {
                    px[0] = value;
                    px[1] = value;
                    px[2] = value;
                } else {
                    px[channel] = value;
                }
                Ok(())
            }),
        8 => pixels
            .par_chunks_exact_mut(4)
            .zip(plane.par_iter())
            .with_min_len(8192)
            .try_for_each(|(px, &raw_u): (&mut [f32], &u8)| -> Result<(), String> {
                let value: f32 = (f64::from(raw_u) * scale + zero) as f32;
                if !value.is_finite() {
                    return Err(FITS_ERROR_SAMPLE.to_string());
                }
                if channels == 1 {
                    px[0] = value;
                    px[1] = value;
                    px[2] = value;
                } else {
                    px[channel] = value;
                }
                Ok(())
            }),
        _ => pixels
            .par_chunks_exact_mut(4)
            .enumerate()
            .with_min_len(4096)
            .try_for_each(|(index, px): (usize, &mut [f32])| -> Result<(), String> {
                let raw_val: f64 = read_sample(plane, index, bitpix)?;
                if raw_val.is_nan() && bitpix < 0 {
                    px.copy_from_slice(&[0.0; 4]);
                    return Ok(());
                }
                let value: f32 = (raw_val * scale + zero) as f32;
                if !value.is_finite() {
                    return Err(FITS_ERROR_SAMPLE.to_string());
                }
                if channels == 1 {
                    px[0] = value;
                    px[1] = value;
                    px[2] = value;
                } else {
                    px[channel] = value;
                }
                Ok(())
            }),
    }
}

/// Decode one image HDU or skip a non-image HDU.
///
/// # Arguments
/// - `&[u8]` - Entire FITS file.
/// - `usize` - HDU start offset.
///
/// # Returns
/// `Result<(Option<Rgba32FImage>, usize), String>` - Optional image and next HDU offset.
fn decode_hdu(bytes: &[u8], start: usize) -> Result<(Option<Rgba32FImage>, usize), String> {
    let (header, data_offset): (BTreeMap<String, String>, usize) = read_header(bytes, start)?;
    let extension: &str = header
        .get(FITS_KEY_XTENSION)
        .map(String::as_str)
        .unwrap_or_default();
    if !extension.is_empty() && extension != FITS_KEY_IMAGE {
        let naxis: i64 = integer(&header, FITS_KEY_NAXIS)?;
        if !(0..=999).contains(&naxis) {
            return Err(FITS_ERROR_AXES.to_owned());
        }
        let bitpix: i64 = integer(&header, FITS_KEY_BITPIX)?;
        if ![8, 16, 32, 64, -32, -64].contains(&bitpix) {
            return Err(FITS_ERROR_BITPIX.to_owned());
        }
        let pcount: usize =
            usize::try_from(integer(&header, FITS_KEY_PCOUNT)?).map_err(|_| FITS_ERROR_SIZE)?;
        let gcount: usize =
            usize::try_from(integer(&header, FITS_KEY_GCOUNT)?).map_err(|_| FITS_ERROR_SIZE)?;
        if gcount == 0 {
            return Err(FITS_ERROR_SIZE.into());
        }
        let mut elements: usize = usize::from(naxis > 0);
        for axis in 1..=naxis {
            let key: String = format!("{FITS_KEY_NAXIS}{axis}");
            let length: usize =
                usize::try_from(integer(&header, &key)?).map_err(|_| FITS_ERROR_SIZE)?;
            elements = elements.checked_mul(length).ok_or(FITS_ERROR_SIZE)?;
        }
        let data_size: usize = elements
            .checked_add(pcount)
            .and_then(|value: usize| value.checked_mul(gcount))
            .and_then(|value: usize| value.checked_mul(bitpix.unsigned_abs() as usize / 8))
            .ok_or(FITS_ERROR_SIZE)?;
        let next: usize = data_offset
            .checked_add(padded(data_size)?)
            .ok_or_else(|| FITS_ERROR_SIZE.to_string())?;
        return Ok((None, next));
    }
    let naxis: i64 = integer(&header, FITS_KEY_NAXIS)?;
    if naxis == 0 {
        return Ok((None, data_offset));
    }
    if !(1..=3).contains(&naxis) {
        return Err(FITS_ERROR_AXES.to_string());
    }
    let width: u32 = u32::try_from(integer(&header, FITS_KEY_NAXIS1)?)
        .map_err(|_| FITS_ERROR_AXES.to_string())?;
    let height: u32 = u32::try_from(integer(&header, FITS_KEY_NAXIS2)?)
        .map_err(|_| FITS_ERROR_AXES.to_string())?;
    let channels: usize = if naxis == 3 {
        usize::try_from(integer(&header, FITS_KEY_NAXIS3)?)
            .map_err(|_| FITS_ERROR_AXES.to_string())?
    } else {
        1
    };
    if channels != 1 && channels != 3 && channels != 4 {
        return Err(FITS_ERROR_AXES.to_string());
    }
    validate_dimensions(width, height)?;
    let bitpix: i32 = i32::try_from(integer(&header, FITS_KEY_BITPIX)?)
        .map_err(|_| FITS_ERROR_BITPIX.to_string())?;
    if ![8, 16, 32, 64, -32, -64].contains(&bitpix) {
        return Err(FITS_ERROR_BITPIX.into());
    }
    let elem_bytes: usize = (bitpix.unsigned_abs() as usize) / 8;
    let pixel_count: usize = (width as usize)
        .checked_mul(height as usize)
        .ok_or_else(|| FITS_ERROR_SIZE.to_string())?;
    let plane_bytes: usize = pixel_count
        .checked_mul(elem_bytes)
        .ok_or_else(|| FITS_ERROR_SIZE.to_string())?;
    let data_size: usize = plane_bytes
        .checked_mul(channels)
        .ok_or_else(|| FITS_ERROR_SIZE.to_string())?;
    let data_end: usize = data_offset
        .checked_add(data_size)
        .ok_or_else(|| FITS_ERROR_SIZE.to_string())?;
    let data: &[u8] = bytes
        .get(data_offset..data_end)
        .ok_or_else(|| FITS_ERROR_TRUNCATED.to_string())?;
    let scale: f64 = real(&header, FITS_KEY_BSCALE, 1.0)?;
    let zero: f64 = real(&header, FITS_KEY_BZERO, 0.0)?;
    let bottom_up: bool = header
        .get(FITS_KEY_ROWORDER)
        .is_some_and(|v: &String| v.trim().eq_ignore_ascii_case(FITS_ROWORDER_BOTTOM_UP));
    let bayer: Option<[usize; 4]> = if channels == 1 && width >= 2 && height >= 2 {
        fits_bayer_tile(&header)
    } else {
        None
    };
    let mut image: Rgba32FImage = if let Some(bayer_tile) = bayer {
        let mut mono: Vec<f32> = vec![0.0; pixel_count];
        let mut valid_mask: Vec<bool> = vec![true; pixel_count];
        for index in 0..pixel_count {
            let raw_val: f64 = read_sample(data, index, bitpix)?;
            if raw_val.is_nan() && bitpix < 0 {
                valid_mask[index] = false;
                mono[index] = 0.0;
            } else {
                let value: f32 = (raw_val * scale + zero) as f32;
                if !value.is_finite() {
                    return Err(FITS_ERROR_SAMPLE.into());
                }
                mono[index] = value;
            }
        }
        let mut img: Rgba32FImage = demosaic_bayer_mhc_rows(&mono, width, height, bayer_tile)
            .ok_or_else(|| FITS_ERROR_SIZE.to_string())?;
        for (idx, px) in img.as_mut().as_chunks_mut::<4>().0.iter_mut().enumerate() {
            if !valid_mask[idx] {
                *px = [0.0; 4];
            }
        }
        img
    } else {
        let mut pixels: Vec<f32> = vec![1.0; pixel_count * 4];
        for channel in 0..channels {
            let plane: &[u8] = &data[channel * plane_bytes..(channel + 1) * plane_bytes];
            decode_fits_channel_fast(plane, &mut pixels, channel, channels, bitpix, scale, zero)?;
        }
        Rgba32FImage::from_raw(width, height, pixels).ok_or_else(|| FITS_ERROR_SIZE.to_string())?
    };
    if bottom_up {
        image = imageops::flip_vertical(&image);
    }
    let next: usize = data_offset
        .checked_add(padded(data_size)?)
        .ok_or_else(|| FITS_ERROR_SIZE.to_string())?;
    Ok((Some(image), next))
}

/// Decode every non-empty FITS image HDU in file order.
///
/// # Arguments
/// - `&[u8]` - Encoded FITS bytes.
///
/// # Returns
/// `Result<Vec<Rgba32FImage>, String>` - Linear frames or an error.
pub(crate) fn decode_fits(bytes: &[u8]) -> Result<Vec<Rgba32FImage>, String> {
    validate_input(bytes)?;
    let mut offset: usize = 0;
    let mut frames: Vec<Rgba32FImage> = Vec::new();
    let mut total_pixels: usize = 0;
    while offset < bytes.len() {
        let card: &[u8] = bytes
            .get(offset..offset + 8)
            .ok_or_else(|| FITS_ERROR_TRUNCATED.to_string())?;
        if card != FITS_SIMPLE && card != FITS_XTENSION {
            return Err(format!("{FITS_ERROR_HEADER} at offset {offset}"));
        }
        let (image, next): (Option<Rgba32FImage>, usize) = decode_hdu(bytes, offset)?;
        if let Some(image) = image {
            total_pixels = total_pixels
                .checked_add(image.width() as usize * image.height() as usize)
                .ok_or_else(|| FITS_ERROR_SIZE.to_string())?;
            validate_total_pixels(total_pixels)?;
            frames.push(image);
            validate_frame_count(frames.len())?;
        }
        if next <= offset || next > bytes.len() {
            return Err(FITS_ERROR_SIZE.to_string());
        }
        offset = next;
    }
    validate_frame_count(frames.len())?;
    Ok(frames)
}

/// Append one formatted numeric or boolean FITS header card.
///
/// # Arguments
/// - `&mut Vec<u8>` - Output byte buffer.
/// - `&str` - Header keyword.
/// - `&str` - Header value.
fn push_card(output: &mut Vec<u8>, keyword: &str, value: &str) {
    let card: String = format!("{keyword:<8}= {value:>20}");
    let card: &str = card.get(..FITS_CARD_SIZE).unwrap_or(&card);
    output.extend_from_slice(card.as_bytes());
    if card.len() < FITS_CARD_SIZE {
        output.resize(output.len() + FITS_CARD_SIZE - card.len(), FITS_BYTE_SPACE);
    }
}

/// Append one sanitized custom FITS header card (numeric, boolean, or single-quoted string).
///
/// # Arguments
/// - `&mut Vec<u8>` - Output byte buffer.
/// - `&str` - User-provided keyword.
/// - `&str` - User-provided value string.
fn push_custom_card(output: &mut Vec<u8>, raw_key: &str, raw_value: &str) {
    let key: String = raw_key
        .trim()
        .to_ascii_uppercase()
        .chars()
        .filter(|c: &char| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .take(8)
        .collect();
    if key.is_empty()
        || [
            FITS_KEY_SIMPLE,
            FITS_KEY_BITPIX,
            FITS_KEY_NAXIS,
            FITS_KEY_NAXIS1,
            FITS_KEY_NAXIS2,
            FITS_KEY_NAXIS3,
            FITS_KEY_BSCALE,
            FITS_KEY_BZERO,
            FITS_KEY_END,
            FITS_KEY_XTENSION,
            FITS_KEY_EXTEND,
            FITS_KEY_PCOUNT,
            FITS_KEY_GCOUNT,
        ]
        .contains(&key.as_str())
    {
        return;
    }
    let val: &str = raw_value.trim();
    let is_numeric: bool = val.parse::<i64>().is_ok() || val.parse::<f64>().is_ok();
    let is_bool: bool = val == "T" || val == "F";
    if is_numeric || is_bool {
        push_card(output, &key, val);
    } else {
        let mut clipped: String = String::with_capacity(66);
        for ch in val.chars() {
            if !(32..=126).contains(&(ch as u32)) {
                continue;
            }
            let need: usize = if ch == '\'' { 2 } else { 1 };
            if clipped.len() + need > 66 {
                break;
            }
            if ch == '\'' {
                clipped.push('\'');
                clipped.push('\'');
            } else {
                clipped.push(ch);
            }
        }
        let formatted: String = format!("{key:<8}= '{clipped:<8}'");
        let slice: &str = formatted.get(..FITS_CARD_SIZE).unwrap_or(&formatted);
        output.extend_from_slice(slice.as_bytes());
        if slice.len() < FITS_CARD_SIZE {
            output.resize(output.len() + FITS_CARD_SIZE - slice.len(), FITS_BYTE_SPACE);
        }
    }
}

/// Encode a linear RGBA32F image as a big-endian float32 FITS file.
///
/// # Arguments
/// - `&Rgba32FImage` - Linear input image.
///
/// # Returns
/// `Result<Vec<u8>, String>` - FITS bytes or an error.
pub(crate) fn encode_fits(image: &Rgba32FImage) -> Result<Vec<u8>, String> {
    encode_fits_with_options(image, ExportBitDepth::Float32, &BTreeMap::new())
}

/// Encode a linear RGBA32F image as FITS (8-bit, lossless 16-bit integer, or 32-bit float) with custom header keywords.
///
/// # Arguments
/// - `&Rgba32FImage` - Linear input image.
/// - `ExportBitDepth` - Requested sample precision (`Bits8`, `Bits16`, or `Float32`).
/// - `&BTreeMap<String, String>` - Custom FITS header keywords preserved in the primary header.
///
/// # Returns
/// `Result<Vec<u8>, String>` - Encoded FITS bytes or an error.
pub(crate) fn encode_fits_with_options(
    image: &Rgba32FImage,
    bit_depth: ExportBitDepth,
    custom_headers: &BTreeMap<String, String>,
) -> Result<Vec<u8>, String> {
    validate_image(image)?;
    let pixels: &[[f32; 4]] = image.as_raw().as_chunks::<4>().0;
    let opaque: bool = pixels
        .par_iter()
        .with_min_len(8192)
        .all(|pixel: &[f32; 4]| pixel[3] == 1.0);
    let grayscale: bool = pixels
        .par_iter()
        .with_min_len(8192)
        .all(|pixel: &[f32; 4]| pixel[0] == pixel[1] && pixel[1] == pixel[2]);
    let channels: usize = if grayscale && opaque {
        1
    } else if opaque {
        3
    } else {
        4
    };
    let naxis: usize = if channels == 1 { 2 } else { 3 };
    let (bitpix_str, bscale_str, bzero_str, elem_bytes): (&str, &str, &str, usize) = match bit_depth
    {
        ExportBitDepth::Bits8 => (FITS_BITPIX_U8, FITS_BSCALE_U8, FITS_ZERO, 1),
        ExportBitDepth::Bits16 => (FITS_BITPIX_I16, FITS_BSCALE_U16, FITS_BZERO_U16, 2),
        ExportBitDepth::Float16 | ExportBitDepth::Float32 => {
            (FITS_BITPIX_F32, FITS_ONE, FITS_ZERO, 4)
        }
    };
    let mut output: Vec<u8> = Vec::new();
    output.extend_from_slice(FITS_SIMPLE_CARD);
    output.resize(
        output.len() + FITS_CARD_SIZE - FITS_SIMPLE_CARD.len(),
        FITS_BYTE_SPACE,
    );
    push_card(&mut output, FITS_KEY_BITPIX, bitpix_str);
    push_card(&mut output, FITS_KEY_NAXIS, &naxis.to_string());
    push_card(&mut output, FITS_KEY_NAXIS1, &image.width().to_string());
    push_card(&mut output, FITS_KEY_NAXIS2, &image.height().to_string());
    if naxis == 3 {
        push_card(&mut output, FITS_KEY_NAXIS3, &channels.to_string());
    }
    push_card(&mut output, FITS_KEY_BSCALE, bscale_str);
    push_card(&mut output, FITS_KEY_BZERO, bzero_str);
    for (key, value) in custom_headers {
        push_custom_card(&mut output, key, value);
    }
    output.extend_from_slice(FITS_END);
    output.resize(
        output.len() + FITS_CARD_SIZE - FITS_END.len(),
        FITS_BYTE_SPACE,
    );
    let header_len: usize = padded(output.len())?;
    output.resize(header_len, FITS_BYTE_SPACE);
    let plane_bytes: usize = pixels
        .len()
        .checked_mul(elem_bytes)
        .ok_or_else(|| FITS_ERROR_SIZE.to_string())?;
    let payload_bytes: usize = plane_bytes
        .checked_mul(channels)
        .ok_or_else(|| FITS_ERROR_SIZE.to_string())?;
    let total_len: usize = padded(
        header_len
            .checked_add(payload_bytes)
            .ok_or_else(|| FITS_ERROR_SIZE.to_string())?,
    )?;
    output.resize(total_len, 0);
    let data_slice: &mut [u8] = &mut output[header_len..header_len + payload_bytes];
    data_slice
        .par_chunks_exact_mut(plane_bytes)
        .enumerate()
        .for_each(|(channel, dst_plane): (usize, &mut [u8])| match bit_depth {
            ExportBitDepth::Float16 | ExportBitDepth::Float32 => {
                dst_plane
                    .par_chunks_exact_mut(4)
                    .zip(pixels.par_iter())
                    .with_min_len(8192)
                    .for_each(|(dst, px): (&mut [u8], &[f32; 4])| {
                        dst.copy_from_slice(&px[channel].to_be_bytes());
                    });
            }
            ExportBitDepth::Bits16 => {
                dst_plane
                    .par_chunks_exact_mut(2)
                    .zip(pixels.par_iter())
                    .with_min_len(8192)
                    .for_each(|(dst, px): (&mut [u8], &[f32; 4])| {
                        let code: i32 = (px[channel].clamp(0.0, 1.0) * 65_535.0 + 0.5) as i32;
                        let signed: i16 = (code - 32_768) as i16;
                        dst.copy_from_slice(&signed.to_be_bytes());
                    });
            }
            ExportBitDepth::Bits8 => {
                dst_plane
                    .par_iter_mut()
                    .zip(pixels.par_iter())
                    .with_min_len(8192)
                    .for_each(|(dst, px): (&mut u8, &[f32; 4])| {
                        *dst = (px[channel].clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                    });
            }
        });
    Ok(output)
}
