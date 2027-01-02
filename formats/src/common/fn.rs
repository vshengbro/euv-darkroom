use super::*;

/// Return the default WebP quality value for serde deserialization.
///
/// # Returns
/// `u8` - Default lossless WebP quality (`100`).
pub(crate) fn default_webp_quality() -> u8 {
    WEBP_QUALITY_DEFAULT
}

/// Convert an image-library error into the crate's string error type.
///
/// # Arguments
/// - `ImageError` - Error returned by the image codec.
///
/// # Returns
/// `String` - Descriptive error message.
pub(crate) fn map_image_error(error: ImageError) -> String {
    error.to_string()
}

/// Normalize a user-supplied extension for routing.
///
/// # Arguments
/// - `&str` - File extension.
///
/// # Returns
/// `String` - Trimmed lowercase extension.
pub(crate) fn normalized_extension(extension: &str) -> String {
    extension.trim().to_ascii_lowercase()
}

/// Validate per-frame dimensions against the memory budget.
///
/// # Arguments
/// - `u32` - Image width.
/// - `u32` - Image height.
///
/// # Returns
/// `Result<(), String>` - Success or a dimension/memory error.
pub(crate) fn validate_dimensions(width: u32, height: u32) -> Result<(), String> {
    let pixels: usize = (width as usize)
        .checked_mul(height as usize)
        .ok_or_else(|| FORMAT_ERROR_DIMENSIONS.to_string())?;
    if pixels == 0 {
        return Err(FORMAT_ERROR_DIMENSIONS.to_string());
    }
    let decoded: usize = pixels
        .checked_mul(16)
        .ok_or_else(|| FORMAT_ERROR_MEMORY.to_string())?;
    if pixels > MAX_PIXELS || decoded > MAX_DECODED_BYTES {
        return Err(FORMAT_ERROR_MEMORY.to_string());
    }
    Ok(())
}

/// Validate the aggregate decoded size of all frames.
///
/// # Arguments
/// - `usize` - Total pixel count.
///
/// # Returns
/// `Result<(), String>` - Success or a memory error.
pub(crate) fn validate_total_pixels(total: usize) -> Result<(), String> {
    let decoded: usize = total
        .checked_mul(16)
        .ok_or_else(|| FORMAT_ERROR_MEMORY.to_string())?;
    if decoded > MAX_DECODED_BYTES {
        return Err(FORMAT_ERROR_MEMORY.to_string());
    }
    Ok(())
}

/// Validate an RGBA32F image before preview or export.
///
/// # Arguments
/// - `&Rgba32FImage` - Image to validate.
///
/// # Returns
/// `Result<(), String>` - Success or a validation error.
pub(crate) fn validate_image(image: &Rgba32FImage) -> Result<(), String> {
    validate_dimensions(image.width(), image.height())?;
    let raw: &[f32] = image.as_raw();
    let has_nonfinite: bool = if raw.len() >= 65_536 {
        raw.par_chunks(16_384)
            .any(|chunk: &[f32]| chunk.iter().any(|value: &f32| !value.is_finite()))
    } else {
        raw.iter().any(|value: &f32| !value.is_finite())
    };
    if has_nonfinite {
        return Err(FORMAT_ERROR_NONFINITE.to_string());
    }
    Ok(())
}

/// Return whether an image color type already contains linear float samples.
///
/// # Arguments
/// - `ColorType` - Decoded image color type.
///
/// # Returns
/// `bool` - Whether transfer normalization must be skipped.
fn is_float_color(color: ColorType) -> bool {
    matches!(color, ColorType::Rgb32F | ColorType::Rgba32F)
}

/// Convert an sRGB `DynamicImage` directly to linear RGBA32F using cached 256/65536-entry LUTs in parallel.
///
/// # Arguments
/// - `DynamicImage` - Oriented decoded raster image.
///
/// # Returns
/// `Result<Rgba32FImage, String>` - Linear straight-alpha RGBA32F image.
fn dynamic_srgb_to_linear_rgba32f(dynamic: DynamicImage) -> Result<Rgba32FImage, String> {
    let (width, height): (u32, u32) = dynamic.dimensions();
    let pixels: usize = width as usize * height as usize;
    let lut8: &[f32; SRGB_U8_LUT_LEN] = srgb_u8_to_linear_lut();
    let lut16: &[f32] = srgb_u16_to_linear_lut();
    let inv255: f32 = 1.0 / 255.0;
    let inv65535: f32 = 1.0 / 65_535.0;
    let raw: Vec<f32> = match dynamic {
        DynamicImage::ImageRgb8(buf) => {
            let mut out: Vec<f32> = vec![0.0; pixels * 4];
            out.par_chunks_exact_mut(4 * 1024)
                .zip(buf.as_raw().par_chunks(3 * 1024))
                .for_each(|(dst, src): (&mut [f32], &[u8])| {
                    for (d, s) in dst
                        .as_chunks_mut::<4>()
                        .0
                        .iter_mut()
                        .zip(src.as_chunks::<3>().0)
                    {
                        d[0] = lut8[usize::from(s[0])];
                        d[1] = lut8[usize::from(s[1])];
                        d[2] = lut8[usize::from(s[2])];
                        d[3] = 1.0;
                    }
                });
            let rem_pixels: usize = pixels % 1024;
            if rem_pixels > 0 {
                let start: usize = pixels - rem_pixels;
                let src_tail: &[u8] = &buf.as_raw()[start * 3..];
                let dst_tail: &mut [f32] = &mut out[start * 4..];
                for (d, s) in dst_tail
                    .as_chunks_mut::<4>()
                    .0
                    .iter_mut()
                    .zip(src_tail.as_chunks::<3>().0)
                {
                    d[0] = lut8[usize::from(s[0])];
                    d[1] = lut8[usize::from(s[1])];
                    d[2] = lut8[usize::from(s[2])];
                    d[3] = 1.0;
                }
            }
            out
        }
        DynamicImage::ImageRgba8(buf) => {
            let mut out: Vec<f32> = vec![0.0; pixels * 4];
            out.par_chunks_exact_mut(4)
                .zip(buf.as_raw().par_chunks_exact(4))
                .with_min_len(4096)
                .for_each(|(d, s): (&mut [f32], &[u8])| {
                    d[0] = lut8[usize::from(s[0])];
                    d[1] = lut8[usize::from(s[1])];
                    d[2] = lut8[usize::from(s[2])];
                    d[3] = f32::from(s[3]) * inv255;
                });
            out
        }
        DynamicImage::ImageLuma8(buf) => {
            let mut out: Vec<f32> = vec![0.0; pixels * 4];
            out.par_chunks_exact_mut(4)
                .zip(buf.as_raw().par_iter())
                .with_min_len(4096)
                .for_each(|(d, &g): (&mut [f32], &u8)| {
                    let lin: f32 = lut8[usize::from(g)];
                    d[0] = lin;
                    d[1] = lin;
                    d[2] = lin;
                    d[3] = 1.0;
                });
            out
        }
        DynamicImage::ImageLumaA8(buf) => {
            let mut out: Vec<f32> = vec![0.0; pixels * 4];
            out.par_chunks_exact_mut(4)
                .zip(buf.as_raw().par_chunks_exact(2))
                .with_min_len(4096)
                .for_each(|(d, s): (&mut [f32], &[u8])| {
                    let lin: f32 = lut8[usize::from(s[0])];
                    d[0] = lin;
                    d[1] = lin;
                    d[2] = lin;
                    d[3] = f32::from(s[1]) * inv255;
                });
            out
        }
        DynamicImage::ImageRgb16(buf) => {
            let mut out: Vec<f32> = vec![0.0; pixels * 4];
            out.par_chunks_exact_mut(4)
                .zip(buf.as_raw().par_chunks_exact(3))
                .with_min_len(4096)
                .for_each(|(d, s): (&mut [f32], &[u16])| {
                    d[0] = lut16[usize::from(s[0])];
                    d[1] = lut16[usize::from(s[1])];
                    d[2] = lut16[usize::from(s[2])];
                    d[3] = 1.0;
                });
            out
        }
        DynamicImage::ImageRgba16(buf) => {
            let mut out: Vec<f32> = vec![0.0; pixels * 4];
            out.par_chunks_exact_mut(4)
                .zip(buf.as_raw().par_chunks_exact(4))
                .with_min_len(4096)
                .for_each(|(d, s): (&mut [f32], &[u16])| {
                    d[0] = lut16[usize::from(s[0])];
                    d[1] = lut16[usize::from(s[1])];
                    d[2] = lut16[usize::from(s[2])];
                    d[3] = f32::from(s[3]) * inv65535;
                });
            out
        }
        DynamicImage::ImageLuma16(buf) => {
            let mut out: Vec<f32> = vec![0.0; pixels * 4];
            out.par_chunks_exact_mut(4)
                .zip(buf.as_raw().par_iter())
                .with_min_len(4096)
                .for_each(|(d, &g): (&mut [f32], &u16)| {
                    let lin: f32 = lut16[usize::from(g)];
                    d[0] = lin;
                    d[1] = lin;
                    d[2] = lin;
                    d[3] = 1.0;
                });
            out
        }
        DynamicImage::ImageLumaA16(buf) => {
            let mut out: Vec<f32> = vec![0.0; pixels * 4];
            out.par_chunks_exact_mut(4)
                .zip(buf.as_raw().par_chunks_exact(2))
                .with_min_len(4096)
                .for_each(|(d, s): (&mut [f32], &[u16])| {
                    let lin: f32 = lut16[usize::from(s[0])];
                    d[0] = lin;
                    d[1] = lin;
                    d[2] = lin;
                    d[3] = f32::from(s[1]) * inv65535;
                });
            out
        }
        other => {
            let mut frame: Rgba32FImage = other.to_rgba32f();
            frame
                .as_mut()
                .par_chunks_exact_mut(4)
                .with_min_len(4096)
                .for_each(|pixel: &mut [f32]| {
                    pixel[0] = srgb_to_linear(pixel[0]);
                    pixel[1] = srgb_to_linear(pixel[1]);
                    pixel[2] = srgb_to_linear(pixel[2]);
                });
            return Ok(frame);
        }
    };
    Rgba32FImage::from_raw(width, height, raw).ok_or_else(|| FORMAT_ERROR_DIMENSIONS.to_string())
}

/// Convert an 8-bit sRGB `RgbaImage` directly to linear RGBA32F in parallel using the 256-entry LUT.
///
/// # Arguments
/// - `&RgbaImage` - Source 8-bit sRGB RGBA image.
///
/// # Returns
/// `Result<Rgba32FImage, String>` - Linear RGBA32F image.
fn rgba8_to_linear_rgba32f(buffer: &RgbaImage) -> Result<Rgba32FImage, String> {
    let (width, height): (u32, u32) = buffer.dimensions();
    let pixels: usize = width as usize * height as usize;
    let lut8: &[f32; SRGB_U8_LUT_LEN] = srgb_u8_to_linear_lut();
    let inv255: f32 = 1.0 / 255.0;
    let mut out: Vec<f32> = vec![0.0; pixels * 4];
    out.par_chunks_exact_mut(4)
        .zip(buffer.as_raw().par_chunks_exact(4))
        .with_min_len(4096)
        .for_each(|(d, s): (&mut [f32], &[u8])| {
            d[0] = lut8[usize::from(s[0])];
            d[1] = lut8[usize::from(s[1])];
            d[2] = lut8[usize::from(s[2])];
            d[3] = f32::from(s[3]) * inv255;
        });
    Rgba32FImage::from_raw(width, height, out).ok_or_else(|| FORMAT_ERROR_DIMENSIONS.to_string())
}

/// Decode one raster image and apply metadata orientation.
///
/// # Arguments
/// - `&[u8]` - Encoded image bytes.
/// - `ImageFormat` - Requested codec.
///
/// # Returns
/// `Result<Vec<Rgba32FImage>, String>` - One linear frame or an error.
pub(crate) fn decode_raster(
    bytes: &[u8],
    format: ImageFormat,
) -> Result<Vec<Rgba32FImage>, String> {
    let mut decoder: Box<dyn ImageDecoder> = Box::new(
        ImageReader::with_format(Cursor::new(bytes), format)
            .into_decoder()
            .map_err(map_image_error)?,
    );
    let (width, height): (u32, u32) = decoder.dimensions();
    validate_dimensions(width, height)?;
    let color: ColorType = decoder.color_type();
    let orientation: Orientation = decoder.orientation().map_err(map_image_error)?;
    let icc_profile: Option<Vec<u8>> = decoder.icc_profile().ok().flatten().or_else(|| {
        if format == ImageFormat::Tiff {
            extract_tiff_icc_profile(bytes)
        } else {
            None
        }
    });
    let mut dynamic: DynamicImage = DynamicImage::from_decoder(decoder).map_err(map_image_error)?;
    dynamic.apply_orientation(orientation);
    if is_float_color(color) {
        return Ok(vec![dynamic.to_rgba32f()]);
    }
    if let Some((matrix, lut)) = icc_profile.as_deref().and_then(parse_icc_to_srgb)
        && !is_standard_srgb_icc(&matrix, &lut)
    {
        let mut frame: Rgba32FImage = dynamic.to_rgba32f();
        apply_icc_to_linear_srgb(&mut frame, matrix, &lut);
        return Ok(vec![frame]);
    }
    let frame: Rgba32FImage = dynamic_srgb_to_linear_rgba32f(dynamic)?;
    Ok(vec![frame])
}

/// Decode every GIF animation frame into linear RGBA32F.
///
/// # Arguments
/// - `&[u8]` - Encoded GIF bytes.
///
/// # Returns
/// `Result<Vec<Rgba32FImage>, String>` - Linear frames or an error.
pub(crate) fn decode_gif(bytes: &[u8]) -> Result<Vec<Rgba32FImage>, String> {
    let frames: Vec<AnimationFrame> = decode_gif_animation(bytes)?;
    Ok(frames
        .into_iter()
        .map(|frame: AnimationFrame| frame.image)
        .collect())
}

/// Decode every GIF animation frame together with its millisecond delay.
///
/// # Arguments
/// - `&[u8]` - Encoded GIF bytes.
///
/// # Returns
/// `Result<Vec<AnimationFrame>, String>` - Linear timed frames or an error.
pub(crate) fn decode_gif_animation(bytes: &[u8]) -> Result<Vec<AnimationFrame>, String> {
    let decoder: GifDecoder<Cursor<&[u8]>> =
        GifDecoder::new(Cursor::new(bytes)).map_err(map_image_error)?;
    let (width, height): (u32, u32) = decoder.dimensions();
    validate_dimensions(width, height)?;
    let frames: Frames<'_> = decoder.into_frames();
    let mut result: Vec<AnimationFrame> = Vec::new();
    let mut total_pixels: usize = 0;
    for frame in frames {
        let frame: Frame = frame.map_err(map_image_error)?;
        let (numer, denom): (u32, u32) = frame.delay().numer_denom_ms();
        let delay_ms: u32 = numer / denom.max(1);
        let buffer: RgbaImage = frame.into_buffer();
        let linear: Rgba32FImage = rgba8_to_linear_rgba32f(&buffer)?;
        validate_image(&linear)?;
        total_pixels = total_pixels
            .checked_add((buffer.width() as usize) * (buffer.height() as usize))
            .ok_or_else(|| FORMAT_ERROR_MEMORY.to_string())?;
        validate_total_pixels(total_pixels)?;
        result.push(AnimationFrame {
            image: linear,
            delay_ms,
        });
        validate_frame_count(result.len())?;
    }
    validate_frame_count(result.len())?;
    Ok(result)
}

/// Decode an APNG (or static PNG) animation into linear timed frames.
///
/// # Arguments
/// - `&[u8]` - Encoded PNG or APNG bytes.
///
/// # Returns
/// `Result<Vec<AnimationFrame>, String>` - Linear timed frames or an error.
pub(crate) fn decode_apng_animation(bytes: &[u8]) -> Result<Vec<AnimationFrame>, String> {
    let decoder: PngDecoder<Cursor<&[u8]>> =
        PngDecoder::new(Cursor::new(bytes)).map_err(map_image_error)?;
    let (width, height): (u32, u32) = decoder.dimensions();
    validate_dimensions(width, height)?;
    let is_animated: bool = decoder.is_apng().map_err(map_image_error)?;
    if !is_animated {
        let mut single: Vec<Rgba32FImage> = decode_raster(bytes, ImageFormat::Png)?;
        let img: Rgba32FImage = single
            .pop()
            .ok_or_else(|| FORMAT_ERROR_FRAMES.to_string())?;
        return Ok(vec![AnimationFrame {
            image: img,
            delay_ms: 0,
        }]);
    }
    let apng: ApngDecoder<Cursor<&[u8]>> = decoder.apng().map_err(map_image_error)?;
    let frames: Frames<'_> = apng.into_frames();
    let mut result: Vec<AnimationFrame> = Vec::new();
    let mut total_pixels: usize = 0;
    for frame in frames {
        let frame: Frame = frame.map_err(map_image_error)?;
        let (numer, denom): (u32, u32) = frame.delay().numer_denom_ms();
        let delay_ms: u32 = (u64::from(numer) / u64::from(denom.max(1))) as u32;
        let buffer: RgbaImage = frame.into_buffer();
        let linear: Rgba32FImage = rgba8_to_linear_rgba32f(&buffer)?;
        validate_image(&linear)?;
        total_pixels = total_pixels
            .checked_add((buffer.width() as usize) * (buffer.height() as usize))
            .ok_or_else(|| FORMAT_ERROR_MEMORY.to_string())?;
        validate_total_pixels(total_pixels)?;
        result.push(AnimationFrame {
            image: linear,
            delay_ms,
        });
        validate_frame_count(result.len())?;
    }
    validate_frame_count(result.len())?;
    Ok(result)
}

/// Check whether a PNG byte stream contains an APNG `acTL` animation control chunk.
///
/// # Arguments
/// - `&[u8]` - Encoded PNG bytes.
///
/// # Returns
/// `bool` - True when the PNG carries multiple APNG animation frames.
pub(crate) fn is_apng_bytes(bytes: &[u8]) -> bool {
    PngDecoder::new(Cursor::new(bytes))
        .ok()
        .and_then(|decoder: PngDecoder<Cursor<&[u8]>>| decoder.is_apng().ok())
        .unwrap_or(false)
}

/// Encode timed linear frames as an Animated GIF with configurable loop count.
///
/// # Arguments
/// - `&[AnimationFrame]` - Non-empty same-sized animation frames.
/// - `u32` - Repeat count (`0` for infinite looping).
///
/// # Returns
/// `Result<Vec<u8>, String>` - Encoded GIF bytes or an error.
pub(crate) fn encode_gif_animation(
    frames: &[AnimationFrame],
    loop_count: u32,
) -> Result<Vec<u8>, String> {
    validate_frame_count(frames.len())?;
    let (width, height): (u32, u32) = frames[0].get_image().dimensions();
    validate_dimensions(width, height)?;
    let mut output: Vec<u8> = Vec::new();
    let mut encoder: GifEncoder<&mut Vec<u8>> = GifEncoder::new_with_speed(&mut output, 10);
    let repeat: Repeat = if loop_count == 0 {
        Repeat::Infinite
    } else {
        Repeat::Finite(loop_count.min(u32::from(u16::MAX)) as u16)
    };
    encoder.set_repeat(repeat).map_err(map_image_error)?;
    for frame in frames {
        let img: &Rgba32FImage = frame.get_image();
        validate_image(img)?;
        if img.dimensions() != (width, height) {
            return Err(FORMAT_ERROR_DIMENSIONS.to_string());
        }
        let rgba_bytes: Vec<u8> = to_srgb8(img);
        let rgba_img: RgbaImage = RgbaImage::from_raw(width, height, rgba_bytes)
            .ok_or_else(|| FORMAT_ERROR_DIMENSIONS.to_string())?;
        let delay: Delay = Delay::from_numer_denom_ms(frame.get_delay_ms().max(10), 1);
        let gif_frame: Frame = Frame::from_parts(rgba_img, 0, 0, delay);
        encoder.encode_frame(gif_frame).map_err(map_image_error)?;
    }
    drop(encoder);
    Ok(output)
}

/// Compute standard IEEE 802.3 CRC-32 over a PNG chunk type and data payload.
///
/// # Arguments
/// - `&[u8; 4]` - Four-byte PNG chunk type.
/// - `&[u8]` - Chunk payload bytes.
///
/// # Returns
/// `u32` - CRC-32 checksum.
fn png_chunk_crc32(chunk_type: &[u8; 4], data: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for &byte in chunk_type.iter().chain(data.iter()) {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            if crc & 1 != 0 {
                crc = (crc >> 1) ^ 0xEDB8_8320;
            } else {
                crc >>= 1;
            }
        }
    }
    !crc
}

/// Append one PNG chunk (length, type, payload, CRC-32) to an output buffer.
///
/// # Arguments
/// - `&mut Vec<u8>` - Destination PNG byte stream.
/// - `&[u8; 4]` - Four-byte chunk type identifier.
/// - `&[u8]` - Chunk payload bytes.
fn push_png_chunk(output: &mut Vec<u8>, chunk_type: &[u8; 4], data: &[u8]) {
    output.extend_from_slice(&(data.len() as u32).to_be_bytes());
    output.extend_from_slice(chunk_type);
    output.extend_from_slice(data);
    output.extend_from_slice(&png_chunk_crc32(chunk_type, data).to_be_bytes());
}

/// Zlib-compress one RGBA8 frame formatted as PNG filtered scanlines (filter byte 0 per row).
///
/// # Arguments
/// - `&[u8]` - Flat RGBA8 pixel buffer.
/// - `u32` - Frame width.
/// - `u32` - Frame height.
///
/// # Returns
/// `Result<Vec<u8>, String>` - Zlib-compressed PNG IDAT/fdAT payload.
fn compress_png_rgba8_scanlines(rgba: &[u8], width: u32, height: u32) -> Result<Vec<u8>, String> {
    let row_bytes: usize = width as usize * 4;
    let mut scanlines: Vec<u8> = Vec::with_capacity((row_bytes + 1) * height as usize);
    for row in rgba.chunks_exact(row_bytes) {
        scanlines.push(0);
        scanlines.extend_from_slice(row);
    }
    let mut encoder: ZlibEncoder<Vec<u8>> = ZlibEncoder::new(Vec::new(), Compression::fast());
    encoder
        .write_all(&scanlines)
        .map_err(|_| FORMAT_ERROR_APNG.to_string())?;
    encoder.finish().map_err(|_| FORMAT_ERROR_APNG.to_string())
}

/// Encode timed linear frames as a standards-compliant 8-bit RGBA APNG stream.
///
/// # Arguments
/// - `&[AnimationFrame]` - Non-empty same-sized animation frames.
/// - `u32` - Repeat count (`0` for infinite looping).
///
/// # Returns
/// `Result<Vec<u8>, String>` - Encoded APNG bytes or an error.
pub(crate) fn encode_apng_animation(
    frames: &[AnimationFrame],
    loop_count: u32,
) -> Result<Vec<u8>, String> {
    validate_frame_count(frames.len())?;
    let (width, height): (u32, u32) = frames[0].get_image().dimensions();
    validate_dimensions(width, height)?;
    let mut output: Vec<u8> = Vec::new();
    output.extend_from_slice(PNG_SIGNATURE);
    let mut ihdr: Vec<u8> = Vec::with_capacity(13);
    ihdr.extend_from_slice(&width.to_be_bytes());
    ihdr.extend_from_slice(&height.to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);
    push_png_chunk(&mut output, PNG_CHUNK_IHDR, &ihdr);
    let mut actl: Vec<u8> = Vec::with_capacity(8);
    actl.extend_from_slice(&(frames.len() as u32).to_be_bytes());
    actl.extend_from_slice(&loop_count.to_be_bytes());
    push_png_chunk(&mut output, PNG_CHUNK_ACTL, &actl);
    let mut seq: u32 = 0;
    for (index, frame) in frames.iter().enumerate() {
        let img: &Rgba32FImage = frame.get_image();
        validate_image(img)?;
        if img.dimensions() != (width, height) {
            return Err(FORMAT_ERROR_DIMENSIONS.to_string());
        }
        let rgba: Vec<u8> = to_srgb8(img);
        let compressed: Vec<u8> = compress_png_rgba8_scanlines(&rgba, width, height)?;
        let delay_num: u16 = frame.get_delay_ms().min(u32::from(u16::MAX)) as u16;
        let mut fctl: Vec<u8> = Vec::with_capacity(26);
        fctl.extend_from_slice(&seq.to_be_bytes());
        seq += 1;
        fctl.extend_from_slice(&width.to_be_bytes());
        fctl.extend_from_slice(&height.to_be_bytes());
        fctl.extend_from_slice(&0_u32.to_be_bytes());
        fctl.extend_from_slice(&0_u32.to_be_bytes());
        fctl.extend_from_slice(&delay_num.to_be_bytes());
        fctl.extend_from_slice(&1000_u16.to_be_bytes());
        fctl.push(0);
        fctl.push(0);
        push_png_chunk(&mut output, PNG_CHUNK_FCTL, &fctl);
        if index == 0 {
            push_png_chunk(&mut output, PNG_CHUNK_IDAT, &compressed);
        } else {
            let mut fdat: Vec<u8> = Vec::with_capacity(4 + compressed.len());
            fdat.extend_from_slice(&seq.to_be_bytes());
            seq += 1;
            fdat.extend_from_slice(&compressed);
            push_png_chunk(&mut output, PNG_CHUNK_FDAT, &fdat);
        }
    }
    push_png_chunk(&mut output, PNG_CHUNK_IEND, &[]);
    Ok(output)
}

/// Apply controlled pre-quantization to an 8-bit sRGB RGBA buffer when `webp_quality < 100`.
///
/// # Arguments
/// - `&mut [u8]` - Interleaved RGBA8 pixel buffer modified in place.
/// - `u8` - Requested WebP quality in `1..=100`.
pub(crate) fn quantize_webp_srgb8(data: &mut [u8], quality: u8) {
    if quality >= 100 {
        return;
    }
    let step: u32 = 1 + ((u32::from(100 - quality) * 31) / 99);
    let half: u32 = step / 2;
    data.par_chunks_exact_mut(4)
        .with_min_len(4096)
        .for_each(|px: &mut [u8]| {
            for channel in px.iter_mut().take(3) {
                let q: u32 = ((u32::from(*channel) + half) / step) * step;
                *channel = q.min(255) as u8;
            }
        });
}

/// Encode bytes using standard RFC 4648 Base64 encoding.
///
/// # Arguments
/// - `&[u8]` - Input byte slice.
///
/// # Returns
/// `String` - Base64-encoded ASCII text.
fn encode_base64(input: &[u8]) -> String {
    let mut out: String = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0: u32 = u32::from(chunk[0]);
        let b1: u32 = if chunk.len() > 1 {
            u32::from(chunk[1])
        } else {
            0
        };
        let b2: u32 = if chunk.len() > 2 {
            u32::from(chunk[2])
        } else {
            0
        };
        let triple: u32 = (b0 << 16) | (b1 << 8) | b2;
        out.push(BASE64_ALPHABET[((triple >> 18) & 0x3F) as usize] as char);
        out.push(BASE64_ALPHABET[((triple >> 12) & 0x3F) as usize] as char);
        if chunk.len() > 1 {
            out.push(BASE64_ALPHABET[((triple >> 6) & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(BASE64_ALPHABET[(triple & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

/// Encode a linear RGBA32F image as a pure-Rust PDF 1.4 document with FlateDecode RGB and optional SMask alpha.
///
/// # Arguments
/// - `&Rgba32FImage` - Validated linear RGBA32F image.
///
/// # Returns
/// `Result<Vec<u8>, String>` - Complete PDF 1.4 document bytes or an error.
pub(crate) fn encode_pdf_document(image: &Rgba32FImage) -> Result<Vec<u8>, String> {
    validate_image(image)?;
    let (width, height): (u32, u32) = image.dimensions();
    let has_alpha: bool = image
        .as_raw()
        .as_chunks::<4>()
        .0
        .iter()
        .any(|px: &[f32; 4]| px[3] < 0.999);
    let rgb_bytes: Vec<u8> = to_srgb8_rgb(image);
    let mut rgb_encoder: ZlibEncoder<Vec<u8>> = ZlibEncoder::new(Vec::new(), Compression::fast());
    rgb_encoder
        .write_all(&rgb_bytes)
        .map_err(|_| FORMAT_ERROR_PDF.to_string())?;
    let rgb_stream: Vec<u8> = rgb_encoder
        .finish()
        .map_err(|_| FORMAT_ERROR_PDF.to_string())?;
    let alpha_stream: Option<Vec<u8>> = if has_alpha {
        let alpha_bytes: Vec<u8> = image
            .as_raw()
            .as_chunks::<4>()
            .0
            .par_iter()
            .with_min_len(4096)
            .map(|px: &[f32; 4]| (px[3].clamp(0.0, 1.0) * 255.0 + 0.5) as u8)
            .collect();
        let mut a_enc: ZlibEncoder<Vec<u8>> = ZlibEncoder::new(Vec::new(), Compression::fast());
        a_enc
            .write_all(&alpha_bytes)
            .map_err(|_| FORMAT_ERROR_PDF.to_string())?;
        Some(a_enc.finish().map_err(|_| FORMAT_ERROR_PDF.to_string())?)
    } else {
        None
    };
    let mut pdf: Vec<u8> = Vec::new();
    pdf.extend_from_slice(PDF_HEADER);
    let mut offsets: Vec<usize> = Vec::with_capacity(6);
    offsets.push(pdf.len());
    pdf.extend_from_slice(PDF_OBJ_CATALOG.as_bytes());
    offsets.push(pdf.len());
    pdf.extend_from_slice(PDF_OBJ_PAGES.as_bytes());
    offsets.push(pdf.len());
    let page_obj: String = format!(
        "3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {width} {height}] /Resources << /XObject << /Im0 4 0 R >> >> /Contents 5 0 R >>\nendobj\n"
    );
    pdf.extend_from_slice(page_obj.as_bytes());
    offsets.push(pdf.len());
    let smask_entry: &str = if alpha_stream.is_some() {
        " /SMask 6 0 R"
    } else {
        ""
    };
    let img_header: String = format!(
        "4 0 obj\n<< /Type /XObject /Subtype /Image /Width {width} /Height {height} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /FlateDecode{smask_entry} /Length {} >>\nstream\n",
        rgb_stream.len()
    );
    pdf.extend_from_slice(img_header.as_bytes());
    pdf.extend_from_slice(&rgb_stream);
    pdf.extend_from_slice(PDF_STREAM_END);
    offsets.push(pdf.len());
    let content: String = format!("q\n{width} 0 0 {height} 0 0 cm\n/Im0 Do\nQ\n");
    let content_obj: String = format!(
        "5 0 obj\n<< /Length {} >>\nstream\n{content}\nendstream\nendobj\n",
        content.len()
    );
    pdf.extend_from_slice(content_obj.as_bytes());
    if let Some(alpha_data) = alpha_stream {
        offsets.push(pdf.len());
        let smask_header: String = format!(
            "6 0 obj\n<< /Type /XObject /Subtype /Image /Width {width} /Height {height} /ColorSpace /DeviceGray /BitsPerComponent 8 /Filter /FlateDecode /Length {} >>\nstream\n",
            alpha_data.len()
        );
        pdf.extend_from_slice(smask_header.as_bytes());
        pdf.extend_from_slice(&alpha_data);
        pdf.extend_from_slice(PDF_STREAM_END);
    }
    let xref_offset: usize = pdf.len();
    let total_objects: usize = offsets.len() + 1;
    pdf.extend_from_slice(format!("xref\n0 {total_objects}\n").as_bytes());
    pdf.extend_from_slice(PDF_XREF_ZERO.as_bytes());
    for offset in offsets {
        pdf.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    let trailer: String = format!(
        "trailer\n<< /Size {total_objects} /Root 1 0 R >>\nstartxref\n{xref_offset}\n%%EOF\n"
    );
    pdf.extend_from_slice(trailer.as_bytes());
    Ok(pdf)
}

/// Encode a linear RGBA32F image as a self-contained SVG 1.1 document with an embedded lossless PNG data URI.
///
/// # Arguments
/// - `&Rgba32FImage` - Validated linear RGBA32F image.
///
/// # Returns
/// `Result<Vec<u8>, String>` - UTF-8 SVG document bytes or an error.
pub(crate) fn encode_svg_document(image: &Rgba32FImage) -> Result<Vec<u8>, String> {
    validate_image(image)?;
    let (width, height): (u32, u32) = image.dimensions();
    let rgba8: Vec<u8> = to_srgb8(image);
    let mut png_bytes: Vec<u8> = Vec::new();
    PngEncoder::new(&mut png_bytes)
        .write_image(&rgba8, width, height, ExtendedColorType::Rgba8)
        .map_err(map_image_error)?;
    let encoded_uri: String = encode_base64(&png_bytes);
    let svg: String = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{width}\" height=\"{height}\" viewBox=\"0 0 {width} {height}\">\n  <image width=\"{width}\" height=\"{height}\" href=\"data:image/png;base64,{encoded_uri}\"/>\n</svg>\n"
    );
    Ok(svg.into_bytes())
}

/// Validate a non-empty frame count against the frame limit.
///
/// # Arguments
/// - `usize` - Decoded frame count.
///
/// # Returns
/// `Result<(), String>` - Success or a frame-count error.
pub(crate) fn validate_frame_count(count: usize) -> Result<(), String> {
    if count == 0 || count > MAX_FRAMES {
        return Err(FORMAT_ERROR_FRAMES.to_string());
    }
    Ok(())
}

/// Validate the encoded input size before format parsing.
///
/// # Arguments
/// - `&[u8]` - Encoded file bytes.
///
/// # Returns
/// `Result<(), String>` - Success or an input-size error.
pub(crate) fn validate_input(bytes: &[u8]) -> Result<(), String> {
    if bytes.len() > MAX_INPUT_BYTES {
        return Err(FORMAT_ERROR_INPUT.to_string());
    }
    Ok(())
}

/// Convert linear RGBA32F to clamped 16-bit sRGB RGBA bytes using the cached curve LUT and parallel chunks.
///
/// # Arguments
/// - `&Rgba32FImage` - Linear input image.
///
/// # Returns
/// `Vec<u8>` - Native-endian RGBA16 bytes.
pub(crate) fn to_srgb16(image: &Rgba32FImage) -> Vec<u8> {
    let source: &[[f32; 4]] = image.as_raw().as_chunks::<4>().0;
    let table: &[f64] = srgb_u16_curve_table();
    let mut out: Vec<u8> = vec![0; source.len() * 8];
    out.par_chunks_exact_mut(8)
        .zip(source.par_iter())
        .with_min_len(4096)
        .for_each(|(dst, pixel): (&mut [u8], &[f32; 4])| {
            let r: [u8; 2] = linear_to_srgb_u16(pixel[0], table).to_ne_bytes();
            let g: [u8; 2] = linear_to_srgb_u16(pixel[1], table).to_ne_bytes();
            let b: [u8; 2] = linear_to_srgb_u16(pixel[2], table).to_ne_bytes();
            let a: [u8; 2] = quantize_u16(f64::from(pixel[3])).to_ne_bytes();
            dst[0] = r[0];
            dst[1] = r[1];
            dst[2] = g[0];
            dst[3] = g[1];
            dst[4] = b[0];
            dst[5] = b[1];
            dst[6] = a[0];
            dst[7] = a[1];
        });
    out
}

/// Lookup one linear channel into a pre-fetched 65536-entry linear-to-sRGB8 table.
///
/// # Arguments
/// - `f32` - Linear-light sample.
/// - `&[u8]` - 65536-entry linear-to-sRGB8 LUT.
/// - `usize` - Maximum LUT index.
///
/// # Returns
/// `u8` - Clamped sRGB8 byte.
fn fast_srgb8(value: f32, lut: &[u8], lut_max: usize) -> u8 {
    if value <= 0.0 || value.is_nan() {
        return 0;
    }
    if value >= 1.0 {
        return 255;
    }
    lut[((value * 65_535.0 + 0.5) as usize).min(lut_max)]
}

/// Convert linear RGBA32F to clamped 8-bit sRGB RGBA bytes using the cached 65536-entry LUT.
///
/// # Arguments
/// - `&Rgba32FImage` - Linear input image.
///
/// # Returns
/// `Vec<u8>` - RGBA8 bytes.
pub(crate) fn to_srgb8(image: &Rgba32FImage) -> Vec<u8> {
    let source: &[[f32; 4]] = image.as_raw().as_chunks::<4>().0;
    let lut: &[u8] = linear_to_srgb_u8_lut();
    let lut_max: usize = SRGB_U16_LUT_LEN - 1;
    let mut out: Vec<u8> = vec![0; source.len() * 4];
    out.par_chunks_exact_mut(4)
        .zip(source.par_iter())
        .with_min_len(4096)
        .for_each(|(dst, pixel): (&mut [u8], &[f32; 4])| {
            dst[0] = fast_srgb8(pixel[0], lut, lut_max);
            dst[1] = fast_srgb8(pixel[1], lut, lut_max);
            dst[2] = fast_srgb8(pixel[2], lut, lut_max);
            dst[3] = (pixel[3].clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        });
    out
}

/// Convert linear RGBA32F to clamped 8-bit sRGB RGB bytes using the cached 65536-entry LUT.
///
/// # Arguments
/// - `&Rgba32FImage` - Linear input image.
///
/// # Returns
/// `Vec<u8>` - RGB8 bytes without alpha.
pub(crate) fn to_srgb8_rgb(image: &Rgba32FImage) -> Vec<u8> {
    let source: &[[f32; 4]] = image.as_raw().as_chunks::<4>().0;
    let lut: &[u8] = linear_to_srgb_u8_lut();
    let lut_max: usize = SRGB_U16_LUT_LEN - 1;
    let mut out: Vec<u8> = vec![0; source.len() * 3];
    out.par_chunks_exact_mut(3)
        .zip(source.par_iter())
        .with_min_len(4096)
        .for_each(|(dst, pixel): (&mut [u8], &[f32; 4])| {
            dst[0] = fast_srgb8(pixel[0], lut, lut_max);
            dst[1] = fast_srgb8(pixel[1], lut, lut_max);
            dst[2] = fast_srgb8(pixel[2], lut, lut_max);
        });
    out
}

/// Convert linear RGBA32F to flattened 8-bit sRGB RGB bytes over a linear matte background.
///
/// # Arguments
/// - `&Rgba32FImage` - Linear input image.
/// - `[f32; 3]` - Linear matte background color.
///
/// # Returns
/// `Vec<u8>` - Flattened RGB8 bytes.
pub(crate) fn to_srgb8_rgb_matte(image: &Rgba32FImage, matte: [f32; 3]) -> Vec<u8> {
    let source: &[[f32; 4]] = image.as_raw().as_chunks::<4>().0;
    let lut: &[u8] = linear_to_srgb_u8_lut();
    let lut_max: usize = SRGB_U16_LUT_LEN - 1;
    let mut out: Vec<u8> = vec![0; source.len() * 3];
    out.par_chunks_exact_mut(3)
        .zip(source.par_iter())
        .with_min_len(4096)
        .for_each(|(dst, pixel): (&mut [u8], &[f32; 4])| {
            let a: f32 = pixel[3].clamp(0.0, 1.0);
            let inv: f32 = 1.0 - a;
            dst[0] = fast_srgb8(pixel[0] * a + matte[0] * inv, lut, lut_max);
            dst[1] = fast_srgb8(pixel[1] * a + matte[1] * inv, lut, lut_max);
            dst[2] = fast_srgb8(pixel[2] * a + matte[2] * inv, lut, lut_max);
        });
    out
}

/// Convert an image from Linear sRGB to the requested target working color space.
///
/// # Arguments
/// - `&Rgba32FImage` - Input image in Linear sRGB.
/// - `WorkingColorSpace` - Target linear working space.
///
/// # Returns
/// `Rgba32FImage` - Converted image.
pub(crate) fn convert_image_space(image: &Rgba32FImage, target: WorkingColorSpace) -> Rgba32FImage {
    WorkingColorSpace::LinearSrgb.convert_image(image, target)
}
