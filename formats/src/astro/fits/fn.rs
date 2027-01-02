use super::*;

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
            raw.get(1..)
                .and_then(|s: &str| s.split_once('\''))
                .map_or(raw, |(v, _): (&str, &str)| v.trim_end())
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
        if keyword == "END" {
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
    let byte_index: usize = index
        .checked_mul((bitpix.unsigned_abs() as usize) / 8)
        .ok_or_else(|| FITS_ERROR_SIZE.to_string())?;
    let width: usize = (bitpix.unsigned_abs() as usize) / 8;
    let raw: &[u8] = data
        .get(byte_index..byte_index + width)
        .ok_or_else(|| FITS_ERROR_TRUNCATED.to_string())?;
    let mut array: [u8; 8] = [0; 8];
    array[..width].copy_from_slice(raw);
    Ok(match bitpix {
        8 => f64::from(array[0]),
        16 => f64::from(i16::from_be_bytes([array[0], array[1]])),
        32 => f64::from(i32::from_be_bytes(
            array[..4]
                .try_into()
                .map_err(|_| FITS_ERROR_SIZE.to_string())?,
        )),
        64 => i64::from_be_bytes(array) as f64,
        -32 => f64::from(f32::from_be_bytes(
            array[..4]
                .try_into()
                .map_err(|_| FITS_ERROR_SIZE.to_string())?,
        )),
        -64 => f64::from_be_bytes(array),
        _ => return Err(FITS_ERROR_BITPIX.to_string()),
    })
}

/// Maps a FITS BAYERPAT keyword value to the internal Bayer pattern code (`8..=11`).
///
/// # Arguments
/// - `&BTreeMap<String, String>` - Parsed FITS header map.
///
/// # Returns
/// `Option<u32>` - Bayer ID when a supported pattern is declared.
fn fits_bayer_id(header: &BTreeMap<String, String>) -> Option<u32> {
    let pat: String = header.get(FITS_KEY_BAYERPAT)?.trim().to_ascii_uppercase();
    match pat.as_str() {
        FITS_BAYER_RGGB => Some(8),
        FITS_BAYER_GRBG => Some(9),
        FITS_BAYER_GBRG => Some(10),
        FITS_BAYER_BGGR => Some(11),
        _ => None,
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
    let samples: usize = (width as usize)
        .checked_mul(height as usize)
        .and_then(|value: usize| value.checked_mul(channels))
        .ok_or_else(|| FITS_ERROR_SIZE.to_string())?;
    let data_size: usize = samples
        .checked_mul((bitpix.unsigned_abs() as usize) / 8)
        .ok_or_else(|| FITS_ERROR_SIZE.to_string())?;
    let data_end: usize = data_offset
        .checked_add(data_size)
        .ok_or_else(|| FITS_ERROR_SIZE.to_string())?;
    let data: &[u8] = bytes
        .get(data_offset..data_end)
        .ok_or_else(|| FITS_ERROR_TRUNCATED.to_string())?;
    let scale: f64 = real(&header, FITS_KEY_BSCALE, 1.0)?;
    let zero: f64 = real(&header, FITS_KEY_BZERO, 0.0)?;
    let pixel_count: usize = (width as usize)
        .checked_mul(height as usize)
        .ok_or_else(|| FITS_ERROR_SIZE.to_string())?;
    let bottom_up: bool = header
        .get(FITS_KEY_ROWORDER)
        .is_some_and(|v: &String| v.trim().eq_ignore_ascii_case(FITS_ROWORDER_BOTTOM_UP));
    let bayer: Option<u32> = if channels == 1 && width >= 2 && height >= 2 {
        fits_bayer_id(&header)
    } else {
        None
    };
    let mut image: Rgba32FImage = if let Some(bayer_id) = bayer {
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
        let mut img: Rgba32FImage = expand_mono(&mono, width, height, bayer_id)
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
            pixels
                .par_chunks_exact_mut(4)
                .enumerate()
                .with_min_len(4096)
                .try_for_each(
                    |(index, pixel): (usize, &mut [f32])| -> Result<(), String> {
                        let raw_val: f64 =
                            read_sample(data, channel * pixel_count + index, bitpix)?;
                        if raw_val.is_nan() && bitpix < 0 {
                            pixel.copy_from_slice(&[0.0; 4]);
                            return Ok(());
                        }
                        let value: f32 = (raw_val * scale + zero) as f32;
                        if !value.is_finite() {
                            return Err(FITS_ERROR_SAMPLE.into());
                        }
                        if channels == 1 {
                            pixel[..3].fill(value);
                        } else {
                            pixel[channel] = value;
                        }
                        Ok(())
                    },
                )?;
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

/// Append one formatted FITS header card.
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
        output.resize(output.len() + FITS_CARD_SIZE - card.len(), b' ');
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
    validate_image(image)?;
    let opaque: bool = image
        .as_raw()
        .as_chunks::<4>()
        .0
        .iter()
        .all(|pixel: &[f32; 4]| pixel[3] == 1.0);
    let grayscale: bool = image
        .as_raw()
        .as_chunks::<4>()
        .0
        .iter()
        .all(|pixel: &[f32; 4]| pixel[0] == pixel[1] && pixel[1] == pixel[2]);
    let channels: usize = if grayscale && opaque {
        1
    } else if opaque {
        3
    } else {
        4
    };
    let naxis: usize = if channels == 1 { 2 } else { 3 };
    let mut output: Vec<u8> = Vec::new();
    output.extend_from_slice(FITS_SIMPLE_CARD);
    output.resize(output.len() + FITS_CARD_SIZE - FITS_SIMPLE_CARD.len(), b' ');
    push_card(&mut output, FITS_KEY_BITPIX, FITS_BITPIX_F32);
    push_card(&mut output, FITS_KEY_NAXIS, &naxis.to_string());
    push_card(&mut output, FITS_KEY_NAXIS1, &image.width().to_string());
    push_card(&mut output, FITS_KEY_NAXIS2, &image.height().to_string());
    if naxis == 3 {
        push_card(&mut output, FITS_KEY_NAXIS3, &channels.to_string());
    }
    push_card(&mut output, FITS_KEY_BSCALE, FITS_ONE);
    push_card(&mut output, FITS_KEY_BZERO, FITS_ZERO);
    output.extend_from_slice(FITS_END);
    output.resize(output.len() + FITS_CARD_SIZE - FITS_END.len(), b' ');
    output.resize(padded(output.len())?, b' ');
    for channel in 0..channels {
        for pixel in image.pixels() {
            output.extend_from_slice(&pixel[channel].to_be_bytes());
        }
    }
    output.resize(padded(output.len())?, 0);
    Ok(output)
}
