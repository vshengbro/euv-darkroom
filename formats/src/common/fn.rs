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

/// Return the lazily initialized 256-entry IEEE 802.3 CRC-32 lookup table.
///
/// # Returns
/// `&'static [u32; 256]` - Precomputed CRC-32 table.
fn png_crc32_table() -> &'static [u32; 256] {
    PNG_CRC32_TABLE.get_or_init(|| {
        let mut table: [u32; 256] = [0; 256];
        for (index, slot) in table.iter_mut().enumerate() {
            let mut crc: u32 = index as u32;
            for _ in 0..8 {
                if crc & 1 != 0 {
                    crc = (crc >> 1) ^ 0xEDB8_8320;
                } else {
                    crc >>= 1;
                }
            }
            *slot = crc;
        }
        table
    })
}

/// Compute standard IEEE 802.3 CRC-32 over a PNG chunk type and data payload using a 256-entry LUT.
///
/// # Arguments
/// - `&[u8; 4]` - Four-byte PNG chunk type.
/// - `&[u8]` - Chunk payload bytes.
///
/// # Returns
/// `u32` - CRC-32 checksum.
fn png_chunk_crc32(chunk_type: &[u8; 4], data: &[u8]) -> u32 {
    let table: &[u32; 256] = png_crc32_table();
    let mut crc: u32 = 0xFFFF_FFFF;
    for &byte in chunk_type {
        crc = table[((crc ^ u32::from(byte)) & 0xFF) as usize] ^ (crc >> 8);
    }
    for &byte in data {
        crc = table[((crc ^ u32::from(byte)) & 0xFF) as usize] ^ (crc >> 8);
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

/// Convert a finite IEEE-754 `f32` into half-precision (`f16`) bits using round-to-nearest-even.
///
/// Finite HDR values exceeding `±65504.0` clamp to the maximum finite half (`±65504.0`) so EXR
/// round-trips remain finite.
///
/// # Arguments
/// - `f32` - Linear floating-point channel value.
///
/// # Returns
/// `u16` - IEEE-754 binary16 bit pattern.
fn f32_to_f16_bits(value: f32) -> u16 {
    let bits: u32 = value.to_bits();
    let sign: u16 = ((bits >> 16) & 0x8000) as u16;
    let exp: i32 = ((bits >> 23) & 0xFF) as i32;
    let mant: u32 = bits & 0x007F_FFFF;
    if exp == 255 {
        if mant != 0 {
            return sign | 0x7E00;
        }
        return sign | 0x7C00;
    }
    let unbiased: i32 = exp - 127;
    if unbiased > 15 {
        return sign | 0x7BFF;
    }
    if unbiased < -25 {
        return sign;
    }
    if unbiased < -14 {
        let full_mant: u32 = mant | 0x0080_0000;
        let shift: u32 = (-14 - unbiased + 13) as u32;
        let half_mant: u32 = full_mant >> shift;
        let rem_mask: u32 = (1_u32 << shift) - 1;
        let rem: u32 = full_mant & rem_mask;
        let halfway: u32 = 1_u32 << (shift - 1);
        let round_up: bool = rem > halfway || (rem == halfway && (half_mant & 1) != 0);
        return sign | (half_mant + u32::from(round_up)) as u16;
    }
    let half_exp: u32 = ((unbiased + 15) as u32) << 10;
    let truncated: u32 = mant >> 13;
    let rem: u32 = mant & 0x1FFF;
    let round_up: bool = rem > 0x1000 || (rem == 0x1000 && (truncated & 1) != 0);
    let combined: u32 = half_exp + truncated + u32::from(round_up);
    if combined >= 0x7C00 {
        return sign | 0x7BFF;
    }
    sign | combined as u16
}

/// Append one OpenEXR 2.0 header attribute `(name, type, size, value)` to `header`.
///
/// # Arguments
/// - `&mut Vec<u8>` - Destination OpenEXR header buffer.
/// - `&[u8]` - Null-terminated attribute name.
/// - `&[u8]` - Null-terminated attribute type name.
/// - `&[u8]` - Serialized attribute payload.
///
/// # Returns
/// `()` - Appends the attribute bytes in place.
fn push_exr_attr(header: &mut Vec<u8>, name: &[u8], kind: &[u8], value: &[u8]) {
    header.extend_from_slice(name);
    header.extend_from_slice(kind);
    header.extend_from_slice(&(value.len() as u32).to_le_bytes());
    header.extend_from_slice(value);
}

/// Apply OpenEXR byte separation and horizontal delta prediction to a planar scanline block.
///
/// # Arguments
/// - `&[u8]` - Raw planar scanline bytes in little-endian sample order.
///
/// # Returns
/// `Vec<u8>` - Byte-separated and delta-predicted buffer ready for RLE or zlib compression.
fn exr_predict_bytes(raw: &[u8]) -> Vec<u8> {
    let raw_len: usize = raw.len();
    let half_len: usize = raw_len.div_ceil(2);
    let mut pre: Vec<u8> = vec![0; raw_len];
    let mut t1: usize = 0;
    let mut t2: usize = half_len;
    let mut src_idx: usize = 0;
    while src_idx + 1 < raw_len {
        pre[t1] = raw[src_idx];
        pre[t2] = raw[src_idx + 1];
        t1 += 1;
        t2 += 1;
        src_idx += 2;
    }
    if src_idx < raw_len {
        pre[t1] = raw[src_idx];
    }
    for i in (1..raw_len).rev() {
        pre[i] = pre[i].wrapping_sub(pre[i - 1]).wrapping_add(128);
    }
    pre
}

/// Pack byte-separated delta-predicted bytes using OpenEXR signed run-length encoding.
///
/// # Arguments
/// - `&[u8]` - Delta-predicted single-scanline bytes.
///
/// # Returns
/// `Vec<u8>` - OpenEXR RLE token stream.
fn exr_rle_compress(data: &[u8]) -> Vec<u8> {
    let len: usize = data.len();
    let mut out: Vec<u8> = Vec::with_capacity(len);
    let mut run_start: usize = 0;
    let mut run_end: usize = 1;
    while run_start < len {
        while run_end < len
            && data[run_start] == data[run_end]
            && ((run_end - run_start) as i32) - 1 < 127
        {
            run_end += 1;
        }
        if run_end - run_start >= 3 {
            out.push((((run_end - run_start) as i32) - 1) as u8);
            out.push(data[run_start]);
            run_start = run_end;
            run_end += 1;
        } else {
            while run_end < len && run_end - run_start < 127 {
                let starts_run: bool = run_end + 2 < len
                    && data[run_end] == data[run_end + 1]
                    && data[run_end + 1] == data[run_end + 2];
                if starts_run {
                    break;
                }
                run_end += 1;
            }
            out.push(((run_start as i32) - (run_end as i32)) as u8);
            out.extend_from_slice(&data[run_start..run_end]);
            run_start = run_end;
            run_end += 1;
        }
    }
    out
}

/// Encode one OpenEXR scanline chunk with the requested compression (`None`, `Rle`, or `Zip`).
///
/// # Arguments
/// - `&[[f32; 4]]` - Complete linear RGBA32F pixel buffer.
/// - `usize` - Image width in pixels.
/// - `usize` - Starting scanline index `y0`.
/// - `usize` - Exclusive ending scanline index `y1`.
/// - `bool` - True for IEEE-754 `Float16` HALF channels, false for `Float32`.
/// - `ExrCompression` - OpenEXR compression codec.
///
/// # Returns
/// `Result<(i32, Vec<u8>), String>` - Chunk starting `y` and compressed (or raw fallback) bytes.
fn encode_exr_block(
    pixels: &[[f32; 4]],
    width: usize,
    y0: usize,
    y1: usize,
    half_float: bool,
    compression: ExrCompression,
) -> Result<(i32, Vec<u8>), String> {
    let sample_bytes: usize = if half_float { 2 } else { 4 };
    let line_bytes: usize = width * 4 * sample_bytes;
    let lines: usize = y1 - y0;
    let raw_len: usize = lines * line_bytes;
    let mut raw: Vec<u8> = Vec::with_capacity(raw_len);
    let ch_order: [usize; 4] = [3, 2, 1, 0];
    for y in y0..y1 {
        let row: &[[f32; 4]] = &pixels[y * width..(y + 1) * width];
        for ch in ch_order {
            if half_float {
                for px in row {
                    raw.extend_from_slice(&f32_to_f16_bits(px[ch]).to_le_bytes());
                }
            } else {
                for px in row {
                    raw.extend_from_slice(&px[ch].to_le_bytes());
                }
            }
        }
    }
    let payload: Vec<u8> = match compression {
        ExrCompression::None => raw,
        ExrCompression::Rle => {
            let pre: Vec<u8> = exr_predict_bytes(&raw);
            let compressed: Vec<u8> = exr_rle_compress(&pre);
            if compressed.len() < raw_len {
                compressed
            } else {
                raw
            }
        }
        ExrCompression::Zip => {
            let pre: Vec<u8> = exr_predict_bytes(&raw);
            let mut encoder: ZlibEncoder<Vec<u8>> =
                ZlibEncoder::new(Vec::new(), Compression::fast());
            encoder
                .write_all(&pre)
                .map_err(|_| FORMAT_ERROR_EXR.to_string())?;
            let compressed: Vec<u8> = encoder.finish().map_err(|_| FORMAT_ERROR_EXR.to_string())?;
            if compressed.len() < raw_len {
                compressed
            } else {
                raw
            }
        }
    };
    Ok((y0 as i32, payload))
}

/// Encode a linear RGBA32F image as a Rayon-parallel OpenEXR 2.0 file (`Float16` or `Float32`).
///
/// # Arguments
/// - `&Rgba32FImage` - Validated linear RGBA32F image.
/// - `bool` - True to write 16-bit half-float (`HALF`) channels, false for 32-bit `FLOAT`.
/// - `ExrCompression` - Lossless OpenEXR scanline compression mode (`None`, `Rle`, or `Zip`).
///
/// # Returns
/// `Result<Vec<u8>, String>` - Complete OpenEXR 2.0 byte stream or an encoding error.
pub(crate) fn encode_exr_parallel(
    image: &Rgba32FImage,
    half_float: bool,
    compression: ExrCompression,
) -> Result<Vec<u8>, String> {
    validate_image(image)?;
    let width: usize = image.width() as usize;
    let height: usize = image.height() as usize;
    let pixels: &[[f32; 4]] = image.as_raw().as_chunks::<4>().0;
    let pixel_type: i32 = if half_float {
        EXR_PIXEL_HALF
    } else {
        EXR_PIXEL_FLOAT
    };
    let (comp_code, lines_per_chunk): (u8, usize) = match compression {
        ExrCompression::None => (EXR_COMPRESSION_NONE, EXR_RLE_LINES),
        ExrCompression::Rle => (EXR_COMPRESSION_RLE, EXR_RLE_LINES),
        ExrCompression::Zip => (EXR_COMPRESSION_ZIP, EXR_ZIP_LINES),
    };
    let mut header: Vec<u8> = Vec::with_capacity(512);
    header.extend_from_slice(EXR_MAGIC);
    header.extend_from_slice(&EXR_VERSION_SCANLINE.to_le_bytes());
    let mut chlist: Vec<u8> = Vec::with_capacity(80);
    for name in EXR_CH_NAMES {
        chlist.extend_from_slice(name);
        chlist.extend_from_slice(&pixel_type.to_le_bytes());
        chlist.extend_from_slice(&[0_u8; 4]);
        chlist.extend_from_slice(&1_i32.to_le_bytes());
        chlist.extend_from_slice(&1_i32.to_le_bytes());
    }
    chlist.push(0);
    push_exr_attr(&mut header, EXR_ATTR_CHANNELS, EXR_TYPE_CHLIST, &chlist);
    push_exr_attr(
        &mut header,
        EXR_ATTR_COMPRESSION,
        EXR_TYPE_COMPRESSION,
        &[comp_code],
    );
    let mut box2i: [u8; 16] = [0; 16];
    box2i[8..12].copy_from_slice(&((width - 1) as i32).to_le_bytes());
    box2i[12..16].copy_from_slice(&((height - 1) as i32).to_le_bytes());
    push_exr_attr(&mut header, EXR_ATTR_DATA_WINDOW, EXR_TYPE_BOX2I, &box2i);
    push_exr_attr(&mut header, EXR_ATTR_DISPLAY_WINDOW, EXR_TYPE_BOX2I, &box2i);
    push_exr_attr(&mut header, EXR_ATTR_LINE_ORDER, EXR_TYPE_LINE_ORDER, &[0]);
    push_exr_attr(
        &mut header,
        EXR_ATTR_PIXEL_ASPECT,
        EXR_TYPE_FLOAT,
        &1.0_f32.to_le_bytes(),
    );
    push_exr_attr(
        &mut header,
        EXR_ATTR_SCREEN_CENTER,
        EXR_TYPE_V2F,
        &[0_u8; 8],
    );
    push_exr_attr(
        &mut header,
        EXR_ATTR_SCREEN_WIDTH,
        EXR_TYPE_FLOAT,
        &1.0_f32.to_le_bytes(),
    );
    header.push(0);
    let num_chunks: usize = height.div_ceil(lines_per_chunk);
    let chunks: Vec<(i32, Vec<u8>)> = (0..num_chunks)
        .into_par_iter()
        .map(|chunk_idx: usize| {
            let y0: usize = chunk_idx * lines_per_chunk;
            let y1: usize = (y0 + lines_per_chunk).min(height);
            encode_exr_block(pixels, width, y0, y1, half_float, compression)
        })
        .collect::<Result<Vec<(i32, Vec<u8>)>, String>>()?;
    let table_bytes: usize = num_chunks * 8;
    let payload_total: usize = chunks
        .iter()
        .map(|(_, data): &(i32, Vec<u8>)| 8 + data.len())
        .sum();
    let mut output: Vec<u8> = Vec::with_capacity(header.len() + table_bytes + payload_total);
    output.extend_from_slice(&header);
    let mut cursor_off: u64 = (header.len() + table_bytes) as u64;
    for (_, data) in &chunks {
        output.extend_from_slice(&cursor_off.to_le_bytes());
        cursor_off += (8 + data.len()) as u64;
    }
    for (y0, data) in chunks {
        output.extend_from_slice(&y0.to_le_bytes());
        output.extend_from_slice(&(data.len() as i32).to_le_bytes());
        output.extend_from_slice(&data);
    }
    Ok(output)
}

/// Compute an RFC 1950 Adler-32 checksum over one uncompressed strip.
///
/// # Arguments
/// - `&[u8]` - Uncompressed filtered scanline bytes.
///
/// # Returns
/// `u32` - Adler-32 checksum.
fn adler32_chunk(data: &[u8]) -> u32 {
    let mut s1: u64 = 1;
    let mut s2: u64 = 0;
    for block in data.chunks(ADLER32_NMAX) {
        for &byte in block {
            s1 += u64::from(byte);
            s2 += s1;
        }
        s1 %= ADLER32_MOD;
        s2 %= ADLER32_MOD;
    }
    ((s2 << 16) | s1) as u32
}

/// Combine two adjacent Adler-32 checksums in O(1) modular arithmetic.
///
/// # Arguments
/// - `u32` - Adler-32 of the preceding data prefix.
/// - `u32` - Adler-32 of the appended slice.
/// - `usize` - Uncompressed byte length of the appended slice.
///
/// # Returns
/// `u32` - Combined Adler-32 checksum of the concatenated stream.
fn adler32_combine(adler1: u32, adler2: u32, len2: usize) -> u32 {
    let rem: u64 = (len2 as u64) % ADLER32_MOD;
    let s1_a: u64 = u64::from(adler1 & 0xFFFF);
    let s2_a: u64 = u64::from(adler1 >> 16);
    let s1_b: u64 = u64::from(adler2 & 0xFFFF);
    let s2_b: u64 = u64::from(adler2 >> 16);
    let sum1: u64 = (s1_a + s1_b + ADLER32_MOD - 1) % ADLER32_MOD;
    let sum2: u64 = (rem * s1_a + s2_a + s2_b + ADLER32_MOD - rem) % ADLER32_MOD;
    ((sum2 << 16) | sum1) as u32
}

/// Deflate one horizontal strip of PNG scanlines into a byte-aligned raw RFC 1951 deflate chunk.
///
/// # Arguments
/// - `&[u8]` - Filtered scanline strip bytes.
/// - `bool` - True for the final strip (emits `BFINAL=1`), false for intermediate `Sync`-flushed strips.
///
/// # Returns
/// `Result<Vec<u8>, String>` - Raw deflate bitstream bytes or an encoding error.
fn deflate_raw_strip(input: &[u8], is_last: bool) -> Result<Vec<u8>, String> {
    let mut comp: Compress = Compress::new(Compression::fast(), false);
    let mut out: Vec<u8> = Vec::with_capacity(input.len() / 2 + 128);
    let mut scratch: Vec<u8> = vec![0; 65_536];
    let mut in_pos: usize = 0;
    while in_pos < input.len() {
        let before_in: u64 = comp.total_in();
        let before_out: u64 = comp.total_out();
        let status: Status = comp
            .compress(&input[in_pos..], &mut scratch, FlushCompress::None)
            .map_err(|_| FORMAT_ERROR_APNG.to_string())?;
        let consumed: usize = (comp.total_in() - before_in) as usize;
        let produced: usize = (comp.total_out() - before_out) as usize;
        in_pos += consumed;
        out.extend_from_slice(&scratch[..produced]);
        if matches!(status, Status::StreamEnd) {
            break;
        }
    }
    let flush: FlushCompress = if is_last {
        FlushCompress::Finish
    } else {
        FlushCompress::Sync
    };
    loop {
        let before_out: u64 = comp.total_out();
        let status: Status = comp
            .compress(&[], &mut scratch, flush)
            .map_err(|_| FORMAT_ERROR_APNG.to_string())?;
        let produced: usize = (comp.total_out() - before_out) as usize;
        out.extend_from_slice(&scratch[..produced]);
        if is_last {
            if matches!(status, Status::StreamEnd) {
                break;
            }
        } else if produced < scratch.len() {
            break;
        }
    }
    Ok(out)
}

/// Convert and `Sub`-filter one horizontal strip directly from linear RGBA32F to PNG scanlines.
///
/// # Arguments
/// - `&[[f32; 4]]` - Complete linear RGBA32F pixel slice.
/// - `usize` - Image width in pixels.
/// - `usize` - Starting row index `y0`.
/// - `usize` - Exclusive ending row index `y1`.
/// - `bool` - True for 16-bit big-endian sRGB RGBA16, false for 8-bit sRGB RGBA8.
///
/// # Returns
/// `Vec<u8>` - Filtered PNG scanline bytes ready for deflation.
fn filter_png_sub_strip_linear(
    pixels: &[[f32; 4]],
    width: usize,
    y0: usize,
    y1: usize,
    is_16bit: bool,
) -> Vec<u8> {
    let bpp: usize = if is_16bit { 8 } else { 4 };
    let row_bytes: usize = width * bpp;
    let rows: usize = y1 - y0;
    let mut filtered: Vec<u8> = Vec::with_capacity(rows * (row_bytes + 1));
    if is_16bit {
        let table: &[f64] = srgb_u16_curve_table();
        let mut be_row: Vec<u8> = vec![0; row_bytes];
        for y in y0..y1 {
            let src_row: &[[f32; 4]] = &pixels[y * width..(y + 1) * width];
            for (dst, px) in be_row.as_chunks_mut::<8>().0.iter_mut().zip(src_row.iter()) {
                let r: [u8; 2] = linear_to_srgb_u16(px[0], table).to_be_bytes();
                let g: [u8; 2] = linear_to_srgb_u16(px[1], table).to_be_bytes();
                let b: [u8; 2] = linear_to_srgb_u16(px[2], table).to_be_bytes();
                let a: [u8; 2] = quantize_u16(f64::from(px[3].clamp(0.0, 1.0))).to_be_bytes();
                dst[0] = r[0];
                dst[1] = r[1];
                dst[2] = g[0];
                dst[3] = g[1];
                dst[4] = b[0];
                dst[5] = b[1];
                dst[6] = a[0];
                dst[7] = a[1];
            }
            filtered.push(1);
            filtered.extend_from_slice(&be_row[..8]);
            for idx in 8..row_bytes {
                filtered.push(be_row[idx].wrapping_sub(be_row[idx - 8]));
            }
        }
    } else {
        let lut: &[u8] = linear_to_srgb_u8_lut();
        let lut_max: usize = SRGB_U16_LUT_LEN - 1;
        let mut row_buf: Vec<u8> = vec![0; row_bytes];
        for y in y0..y1 {
            let src_row: &[[f32; 4]] = &pixels[y * width..(y + 1) * width];
            for (dst, px) in row_buf
                .as_chunks_mut::<4>()
                .0
                .iter_mut()
                .zip(src_row.iter())
            {
                dst[0] = fast_srgb8(px[0], lut, lut_max);
                dst[1] = fast_srgb8(px[1], lut, lut_max);
                dst[2] = fast_srgb8(px[2], lut, lut_max);
                dst[3] = (px[3].clamp(0.0, 1.0) * 255.0).round() as u8;
            }
            filtered.push(1);
            filtered.extend_from_slice(&row_buf[..4]);
            for idx in 4..row_bytes {
                filtered.push(row_buf[idx].wrapping_sub(row_buf[idx - 4]));
            }
        }
    }
    filtered
}

/// Encode a linear RGBA32F image directly to a Rayon-parallel RFC 1950/1951 PNG stream (`PngSpeed::Fast`).
///
/// Fuses sRGB LUT quantization, PNG `Sub` filtering, Adler-32, and raw deflate per L2-resident
/// horizontal strip with zero full-image staging buffer.
///
/// # Arguments
/// - `&Rgba32FImage` - Linear RGBA32F image in target color space.
/// - `bool` - True for 16-bit RGBA16 PNG, false for 8-bit RGBA8 PNG.
/// - `Option<Vec<u8>>` - Optional ICC profile embedded as `iCCP`.
///
/// # Returns
/// `Result<Vec<u8>, String>` - Complete spec-compliant PNG bytes.
pub(crate) fn encode_png_linear_fast(
    image: &Rgba32FImage,
    is_16bit: bool,
    icc: Option<Vec<u8>>,
) -> Result<Vec<u8>, String> {
    let width: usize = image.width() as usize;
    let height: usize = image.height() as usize;
    let pixels: &[[f32; 4]] = image.as_raw().as_chunks::<4>().0;
    let strip_count: usize = if height >= 64 {
        PNG_PARALLEL_STRIPS.min(height)
    } else {
        1
    };
    let rows_per_strip: usize = height.div_ceil(strip_count);
    let mut ranges: Vec<(usize, usize)> = Vec::with_capacity(strip_count);
    let mut y: usize = 0;
    while y < height {
        let end: usize = (y + rows_per_strip).min(height);
        ranges.push((y, end));
        y = end;
    }
    let last_idx: usize = ranges.len() - 1;
    let strip_results: Vec<(Vec<u8>, u32, usize)> = ranges
        .par_iter()
        .enumerate()
        .map(|(idx, &(y0, y1)): (usize, &(usize, usize))| {
            let filtered: Vec<u8> = filter_png_sub_strip_linear(pixels, width, y0, y1, is_16bit);
            let adler: u32 = adler32_chunk(&filtered);
            let raw_len: usize = filtered.len();
            let deflated: Vec<u8> = deflate_raw_strip(&filtered, idx == last_idx)?;
            Ok((deflated, adler, raw_len))
        })
        .collect::<Result<Vec<(Vec<u8>, u32, usize)>, String>>()?;
    let deflate_total: usize = strip_results
        .iter()
        .map(|(buf, _, _): &(Vec<u8>, u32, usize)| buf.len())
        .sum();
    let mut idat: Vec<u8> = Vec::with_capacity(2 + deflate_total + 4);
    idat.extend_from_slice(&PNG_ZLIB_FAST_HEADER);
    let mut combined_adler: u32 = 1;
    for (idx, (chunk, adler, raw_len)) in strip_results.into_iter().enumerate() {
        idat.extend_from_slice(&chunk);
        combined_adler = if idx == 0 {
            adler
        } else {
            adler32_combine(combined_adler, adler, raw_len)
        };
    }
    idat.extend_from_slice(&combined_adler.to_be_bytes());
    let mut png: Vec<u8> = Vec::with_capacity(idat.len() + 2048);
    png.extend_from_slice(PNG_SIGNATURE);
    let mut ihdr: [u8; 13] = [0; 13];
    ihdr[0..4].copy_from_slice(&image.width().to_be_bytes());
    ihdr[4..8].copy_from_slice(&image.height().to_be_bytes());
    ihdr[8] = if is_16bit { 16 } else { 8 };
    ihdr[9] = 6;
    push_png_chunk(&mut png, PNG_CHUNK_IHDR, &ihdr);
    if let Some(profile) = icc {
        let mut zenc: ZlibEncoder<Vec<u8>> = ZlibEncoder::new(Vec::new(), Compression::fast());
        if zenc.write_all(&profile).is_ok()
            && let Ok(zicc) = zenc.finish()
        {
            let mut iccp: Vec<u8> = Vec::with_capacity(PNG_ICCP_NAME.len() + 1 + zicc.len());
            iccp.extend_from_slice(PNG_ICCP_NAME);
            iccp.push(0);
            iccp.extend_from_slice(&zicc);
            push_png_chunk(&mut png, PNG_CHUNK_ICCP, &iccp);
        }
    }
    push_png_chunk(&mut png, PNG_CHUNK_IDAT, &idat);
    push_png_chunk(&mut png, PNG_CHUNK_IEND, &[]);
    Ok(png)
}

/// Encode PNG pixels using the requested [`PngSpeed`] preset and optional ICC profile.
///
/// # Arguments
/// - `&[u8]` - Packed RGBA8 or RGBA16 pixel bytes.
/// - `u32` - Image width.
/// - `u32` - Image height.
/// - `ExtendedColorType` - PNG pixel color type (`Rgba8` or `Rgba16`).
/// - `Option<Vec<u8>>` - Optional ICC profile to embed as `iCCP`.
/// - `PngSpeed` - Compression speed preset.
///
/// # Returns
/// `Result<Vec<u8>, String>` - Encoded PNG bytes or a codec error.
pub(crate) fn encode_png_with_speed(
    data: &[u8],
    width: u32,
    height: u32,
    color: ExtendedColorType,
    icc: Option<Vec<u8>>,
    speed: PngSpeed,
) -> Result<Vec<u8>, String> {
    let (compression, filter): (CompressionType, FilterType) = match speed {
        PngSpeed::Fast => (CompressionType::Fast, FilterType::Sub),
        PngSpeed::Default => (CompressionType::Default, FilterType::Adaptive),
        PngSpeed::Best => (CompressionType::Best, FilterType::Adaptive),
    };
    let mut output: Vec<u8> = Vec::new();
    let mut encoder: PngEncoder<&mut Vec<u8>> =
        PngEncoder::new_with_quality(&mut output, compression, filter);
    if let Some(profile) = icc {
        let _: bool = encoder.set_icc_profile(profile).is_ok();
    }
    encoder
        .write_image(data, width, height, color)
        .map_err(map_image_error)?;
    Ok(output)
}

/// Embed an Adobe XMP RDF/XML packet as a PNG `iTXt` chunk immediately after `IHDR`.
///
/// # Arguments
/// - `&[u8]` - Valid PNG byte stream.
/// - `&str` - UTF-8 XMP RDF/XML payload.
///
/// # Returns
/// `Result<Vec<u8>, String>` - PNG byte stream containing the embedded `iTXt` chunk.
pub(crate) fn embed_png_xmp(png: &[u8], xmp_xml: &str) -> Result<Vec<u8>, String> {
    if png.len() < 33 || !png.starts_with(PNG_SIGNATURE) {
        return Err(FORMAT_ERROR_APNG.to_string());
    }
    let ihdr_len: usize = u32::from_be_bytes([png[8], png[9], png[10], png[11]]) as usize;
    let insert_pos: usize = 8_usize
        .checked_add(12)
        .and_then(|v: usize| v.checked_add(ihdr_len))
        .ok_or_else(|| FORMAT_ERROR_APNG.to_string())?;
    if insert_pos > png.len() {
        return Err(FORMAT_ERROR_APNG.to_string());
    }
    let mut itxt: Vec<u8> = Vec::with_capacity(PNG_XMP_KEYWORD.len() + 5 + xmp_xml.len());
    itxt.extend_from_slice(PNG_XMP_KEYWORD);
    itxt.extend_from_slice(&[0, 0, 0, 0, 0]);
    itxt.extend_from_slice(xmp_xml.as_bytes());
    let mut out: Vec<u8> = Vec::with_capacity(png.len() + itxt.len() + 12);
    out.extend_from_slice(&png[..insert_pos]);
    push_png_chunk(&mut out, PNG_CHUNK_ITXT, &itxt);
    out.extend_from_slice(&png[insert_pos..]);
    Ok(out)
}

/// Embed an Adobe XMP RDF/XML packet into a JPEG byte stream as an `APP1` segment.
///
/// # Arguments
/// - `&[u8]` - Valid JPEG byte stream starting with SOI (`0xFF 0xD8`).
/// - `&str` - UTF-8 XMP RDF/XML payload.
///
/// # Returns
/// `Result<Vec<u8>, String>` - JPEG byte stream with `APP1` XMP or an error if over 64KB.
pub(crate) fn embed_jpeg_xmp(jpeg: &[u8], xmp_xml: &str) -> Result<Vec<u8>, String> {
    if jpeg.len() < 4 || !jpeg.starts_with(JPEG_SOI_BYTES) {
        return Err(FORMAT_ERROR_ENCODE.to_string());
    }
    let seg_len: usize = 2_usize
        .checked_add(JPEG_XMP_NS.len())
        .and_then(|v: usize| v.checked_add(xmp_xml.len()))
        .ok_or_else(|| FORMAT_ERROR_XMP_LIMIT.to_string())?;
    if seg_len > usize::from(u16::MAX) {
        return Err(FORMAT_ERROR_XMP_LIMIT.to_string());
    }
    let mut insert_pos: usize = 2;
    if jpeg.len() >= 6 && jpeg[2] == 0xFF && jpeg[3] == 0xE0 {
        let app0_len: usize = usize::from(u16::from_be_bytes([jpeg[4], jpeg[5]]));
        if app0_len >= 2
            && let Some(end) = 4_usize.checked_add(app0_len)
            && end <= jpeg.len()
        {
            insert_pos = end;
        }
    }
    let mut out: Vec<u8> = Vec::with_capacity(jpeg.len() + seg_len + 2);
    out.extend_from_slice(&jpeg[..insert_pos]);
    out.extend_from_slice(JPEG_APP1_BYTES);
    out.extend_from_slice(&(seg_len as u16).to_be_bytes());
    out.extend_from_slice(JPEG_XMP_NS);
    out.extend_from_slice(xmp_xml.as_bytes());
    out.extend_from_slice(&jpeg[insert_pos..]);
    Ok(out)
}

/// Extract an Adobe XMP packet from PNG `iTXt` chunks (uncompressed or zlib-compressed).
///
/// # Arguments
/// - `&[u8]` - Complete PNG byte stream.
///
/// # Returns
/// `Option<String>` - Decoded UTF-8 XMP XML string when present.
fn extract_png_xmp(bytes: &[u8]) -> Option<String> {
    if bytes.len() < 20 || !bytes.starts_with(PNG_SIGNATURE) {
        return None;
    }
    let mut pos: usize = 8;
    while pos.checked_add(12)? <= bytes.len() {
        let len: usize = u32::from_be_bytes(bytes[pos..pos + 4].try_into().ok()?) as usize;
        let kind: &[u8] = &bytes[pos + 4..pos + 8];
        let data_start: usize = pos + 8;
        let data_end: usize = data_start.checked_add(len)?;
        let next: usize = data_end.checked_add(4)?;
        if next > bytes.len() {
            return None;
        }
        if kind == PNG_CHUNK_ITXT {
            let payload: &[u8] = &bytes[data_start..data_end];
            if payload.len() >= PNG_XMP_KEYWORD.len() + 5
                && payload.starts_with(PNG_XMP_KEYWORD)
                && payload[PNG_XMP_KEYWORD.len()] == 0
            {
                let rest: &[u8] = &payload[PNG_XMP_KEYWORD.len() + 1..];
                let comp_flag: u8 = rest[0];
                let after_flags: &[u8] = &rest[2..];
                if let Some(lang_nul) = after_flags.iter().position(|&b: &u8| b == 0)
                    && let Some(after_lang) = after_flags.get(lang_nul + 1..)
                    && let Some(trans_nul) = after_lang.iter().position(|&b: &u8| b == 0)
                    && let Some(text_bytes) = after_lang.get(trans_nul + 1..)
                {
                    if comp_flag == 0
                        && let Ok(text) = str::from_utf8(text_bytes)
                    {
                        return Some(text.to_string());
                    }
                    if comp_flag == 1 {
                        let mut dec: ZlibDecoder<&[u8]> = ZlibDecoder::new(text_bytes);
                        let mut inflated: Vec<u8> = Vec::new();
                        let limit: u64 = (MAX_INPUT_BYTES.min(8 * 1024 * 1024)) as u64;
                        if dec.by_ref().take(limit).read_to_end(&mut inflated).is_ok()
                            && let Ok(text) = String::from_utf8(inflated)
                        {
                            return Some(text);
                        }
                    }
                }
            }
        }
        if kind == PNG_CHUNK_IEND {
            break;
        }
        pos = next;
    }
    None
}

/// Extract an Adobe XMP packet from JPEG `APP1` segments.
///
/// # Arguments
/// - `&[u8]` - Complete JPEG byte stream.
///
/// # Returns
/// `Option<String>` - Decoded UTF-8 XMP XML string when present.
fn extract_jpeg_xmp(bytes: &[u8]) -> Option<String> {
    if bytes.len() < 4 || !bytes.starts_with(JPEG_SOI_BYTES) {
        return None;
    }
    let mut pos: usize = 2;
    let mut steps: usize = 0;
    while pos + 4 <= bytes.len() && steps < 256 {
        steps += 1;
        if bytes[pos] != 0xFF {
            return None;
        }
        while pos < bytes.len() && bytes[pos] == 0xFF {
            pos += 1;
        }
        if pos >= bytes.len() {
            return None;
        }
        let marker: u8 = bytes[pos];
        pos += 1;
        if marker == 0xDA || marker == 0xD9 {
            return None;
        }
        if marker == 0x00 || marker == 0x01 {
            continue;
        }
        if (0xD0..=0xD7).contains(&marker) {
            continue;
        }
        let seg_len: usize = usize::from(u16::from_be_bytes(
            bytes.get(pos..pos + 2)?.try_into().ok()?,
        ));
        if seg_len < 2 || pos.checked_add(seg_len)? > bytes.len() {
            return None;
        }
        if marker == 0xE1 {
            let payload: &[u8] = &bytes[pos + 2..pos + seg_len];
            if let Some(xml_bytes) = payload.strip_prefix(JPEG_XMP_NS) {
                return str::from_utf8(xml_bytes).ok().map(str::to_string);
            }
        }
        pos += seg_len;
    }
    None
}

/// Read an endian-aware `u16` from TIFF bytes for XMP tag extraction.
///
/// # Arguments
/// - `&[u8]` - TIFF buffer.
/// - `usize` - Byte offset.
/// - `bool` - True for little-endian TIFF.
///
/// # Returns
/// `Option<u16>` - Decoded integer if within bounds.
fn tiff_xmp_u16(bytes: &[u8], off: usize, little: bool) -> Option<u16> {
    let raw: [u8; 2] = bytes.get(off..off.checked_add(2)?)?.try_into().ok()?;
    Some(if little {
        u16::from_le_bytes(raw)
    } else {
        u16::from_be_bytes(raw)
    })
}

/// Read an endian-aware `u32` from TIFF bytes for XMP tag extraction.
///
/// # Arguments
/// - `&[u8]` - TIFF buffer.
/// - `usize` - Byte offset.
/// - `bool` - True for little-endian TIFF.
///
/// # Returns
/// `Option<u32>` - Decoded integer if within bounds.
fn tiff_xmp_u32(bytes: &[u8], off: usize, little: bool) -> Option<u32> {
    let raw: [u8; 4] = bytes.get(off..off.checked_add(4)?)?.try_into().ok()?;
    Some(if little {
        u32::from_le_bytes(raw)
    } else {
        u32::from_be_bytes(raw)
    })
}

/// Extract an Adobe XMP packet from TIFF/DNG/NEF IFD tag `0x02BC` (700).
///
/// # Arguments
/// - `&[u8]` - Complete TIFF/RAW byte stream.
///
/// # Returns
/// `Option<String>` - Decoded UTF-8 XMP XML string when present.
fn extract_tiff_xmp(bytes: &[u8]) -> Option<String> {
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
    if tiff_xmp_u16(bytes, 2, little)? != 42 {
        return None;
    }
    let ifd_off: usize = tiff_xmp_u32(bytes, 4, little)? as usize;
    let count: usize = usize::from(tiff_xmp_u16(bytes, ifd_off, little)?).min(256);
    for idx in 0..count {
        let entry: usize = ifd_off.checked_add(2)?.checked_add(idx * 12)?;
        if entry.checked_add(12)? > bytes.len() {
            return None;
        }
        if tiff_xmp_u16(bytes, entry, little)? != TIFF_TAG_XMP {
            continue;
        }
        let len: usize = tiff_xmp_u32(bytes, entry + 4, little)? as usize;
        if len == 0 || len > 8 * 1024 * 1024 {
            return None;
        }
        let data_off: usize = tiff_xmp_u32(bytes, entry + 8, little)? as usize;
        let slice: &[u8] = bytes.get(data_off..data_off.checked_add(len)?)?;
        let trimmed: &[u8] = slice.split(|&b: &u8| b == 0).next().unwrap_or(slice);
        return str::from_utf8(trimmed).ok().map(str::to_string);
    }
    None
}

/// Extract an Adobe XMP packet from PSD/PSB image resource block `1060` (`0x0424`).
///
/// # Arguments
/// - `&[u8]` - Complete PSD or PSB byte stream.
///
/// # Returns
/// `Option<String>` - Decoded UTF-8 XMP XML string when present.
fn extract_psd_xmp(bytes: &[u8]) -> Option<String> {
    if bytes.len() < 34 || &bytes[0..4] != PSD_SIGNATURE {
        return None;
    }
    let color_len: usize = u32::from_be_bytes(bytes[26..30].try_into().ok()?) as usize;
    let res_len_off: usize = 30_usize.checked_add(color_len)?;
    let res_len: usize = u32::from_be_bytes(
        bytes
            .get(res_len_off..res_len_off.checked_add(4)?)?
            .try_into()
            .ok()?,
    ) as usize;
    let res_start: usize = res_len_off.checked_add(4)?;
    let res_end: usize = res_start.checked_add(res_len)?;
    let res: &[u8] = bytes.get(res_start..res_end)?;
    let mut pos: usize = 0;
    while pos.checked_add(12)? <= res.len() {
        if &res[pos..pos + 4] != PSD_RESOURCE_SIGNATURE {
            break;
        }
        let id: u16 = u16::from_be_bytes([res[pos + 4], res[pos + 5]]);
        let name_len: usize = usize::from(res[pos + 6]);
        let name_padded: usize = name_len + 1 + usize::from((name_len + 1) % 2 == 1);
        let size_off: usize = pos.checked_add(6)?.checked_add(name_padded)?;
        let size: usize = u32::from_be_bytes(
            res.get(size_off..size_off.checked_add(4)?)?
                .try_into()
                .ok()?,
        ) as usize;
        let data_start: usize = size_off.checked_add(4)?;
        let data_end: usize = data_start.checked_add(size)?;
        if data_end > res.len() {
            break;
        }
        if id == PSD_XMP_RES_ID {
            return str::from_utf8(&res[data_start..data_end])
                .ok()
                .map(str::to_string);
        }
        pos = data_end.checked_add(size % 2)?;
    }
    None
}

/// Extract an embedded Adobe XMP RDF/XML packet from PNG, JPEG, TIFF/RAW, PSD/PSB, or ISOBMFF bytes.
///
/// # Arguments
/// - `&[u8]` - Encoded image file bytes.
///
/// # Returns
/// `Option<String>` - Embedded XMP XML text when found.
pub(crate) fn extract_xmp_packet(bytes: &[u8]) -> Option<String> {
    if bytes.is_empty() || bytes.len() > MAX_INPUT_BYTES {
        return None;
    }
    if bytes.starts_with(PNG_SIGNATURE) {
        return extract_png_xmp(bytes);
    }
    if bytes.starts_with(JPEG_SOI_BYTES) {
        return extract_jpeg_xmp(bytes);
    }
    if bytes.starts_with(PSD_SIGNATURE) {
        return extract_psd_xmp(bytes);
    }
    if is_isobmff_image(bytes) {
        return inspect_isobmff_detailed(bytes)
            .ok()
            .and_then(|(_, _, _, xmp): IsobmffDetailed| xmp);
    }
    extract_tiff_xmp(bytes)
}

/// Append one RIFF chunk `(fourcc, size_le, payload, optional_pad_byte)` to `out`.
///
/// # Arguments
/// - `&mut Vec<u8>` - Destination RIFF byte buffer.
/// - `&[u8; 4]` - Four-byte chunk identifier.
/// - `&[u8]` - Chunk payload bytes.
///
/// # Returns
/// `Result<(), String>` - Success or an overflow error when chunk exceeds 4GB.
fn push_riff_chunk(out: &mut Vec<u8>, fourcc: &[u8; 4], payload: &[u8]) -> Result<(), String> {
    let size: u32 = u32::try_from(payload.len()).map_err(|_| FORMAT_ERROR_WEBP_ANIM.to_string())?;
    out.extend_from_slice(fourcc);
    out.extend_from_slice(&size.to_le_bytes());
    out.extend_from_slice(payload);
    if payload.len() & 1 == 1 {
        out.push(0);
    }
    Ok(())
}

/// Encode a 24-bit unsigned little-endian integer into 3 bytes.
///
/// # Arguments
/// - `u32` - Value in `0..=0x00FF_FFFF`.
///
/// # Returns
/// `[u8; 3]` - Little-endian 24-bit bytes.
fn encode_u24_le(value: u32) -> [u8; 3] {
    [
        (value & 0xFF) as u8,
        ((value >> 8) & 0xFF) as u8,
        ((value >> 16) & 0xFF) as u8,
    ]
}

/// Decode a 24-bit unsigned little-endian integer from 3 bytes.
///
/// # Arguments
/// - `&[u8]` - Slice with at least 3 bytes.
///
/// # Returns
/// `u32` - Decoded unsigned integer.
fn decode_u24_le(bytes: &[u8]) -> u32 {
    u32::from_le_bytes([bytes[0], bytes[1], bytes[2], 0])
}

/// Check whether a WebP RIFF byte stream contains an animated `ANIM`/`ANMF` container.
///
/// # Arguments
/// - `&[u8]` - Encoded WebP file bytes.
///
/// # Returns
/// `bool` - True when the stream starts with `RIFF....WEBP` and contains an `ANMF` chunk.
pub(crate) fn is_animated_webp(bytes: &[u8]) -> bool {
    if bytes.len() < 20 || &bytes[0..4] != WEBP_RIFF_TAG || &bytes[8..12] != WEBP_FOURCC {
        return false;
    }
    let mut pos: usize = 12;
    let mut steps: usize = 0;
    while pos + 8 <= bytes.len() && steps < 64 {
        steps += 1;
        let fourcc: &[u8] = &bytes[pos..pos + 4];
        let size: usize = u32::from_le_bytes([
            bytes[pos + 4],
            bytes[pos + 5],
            bytes[pos + 6],
            bytes[pos + 7],
        ]) as usize;
        if fourcc == WEBP_CHUNK_ANIM || fourcc == WEBP_CHUNK_ANMF {
            return true;
        }
        let Some(next) = pos
            .checked_add(8)
            .and_then(|v: usize| v.checked_add(size))
            .and_then(|v: usize| v.checked_add(size & 1))
        else {
            return false;
        };
        if next > bytes.len() {
            return false;
        }
        pos = next;
    }
    false
}

/// Encode timed linear frames into a pure-Rust RIFF/WebP `VP8X`/`ANIM`/`ANMF` multi-frame stream.
///
/// # Arguments
/// - `&[AnimationFrame]` - Ordered frames sharing one canvas size.
/// - `u32` - Loop count (`0` for infinite playback, clamped to `u16::MAX`).
///
/// # Returns
/// `Result<Vec<u8>, String>` - Complete animated WebP container bytes or an error.
pub(crate) fn encode_webp_animation(
    frames: &[AnimationFrame],
    loop_count: u32,
) -> Result<Vec<u8>, String> {
    if frames.is_empty() {
        return Err(FORMAT_ERROR_FRAMES.to_string());
    }
    validate_frame_count(frames.len())?;
    let (width, height): (u32, u32) = frames[0].get_image().dimensions();
    validate_dimensions(width, height)?;
    if width > 0x0100_0000 || height > 0x0100_0000 {
        return Err(FORMAT_ERROR_DIMENSIONS.to_string());
    }
    let frame_pixels: usize = (width as usize)
        .checked_mul(height as usize)
        .ok_or_else(|| FORMAT_ERROR_MEMORY.to_string())?;
    let total_pixels: usize = frame_pixels
        .checked_mul(frames.len())
        .ok_or_else(|| FORMAT_ERROR_MEMORY.to_string())?;
    validate_total_pixels(total_pixels)?;
    for frame in frames {
        validate_image(frame.get_image())?;
        if frame.get_image().dimensions() != (width, height) {
            return Err(FORMAT_ERROR_DIMENSIONS.to_string());
        }
    }
    let encoded_frames: Vec<(Vec<u8>, u32)> = frames
        .par_iter()
        .map(|frame: &AnimationFrame| -> Result<(Vec<u8>, u32), String> {
            let rgba8: Vec<u8> = to_srgb8(frame.get_image());
            let mut single: Vec<u8> = Vec::new();
            WebPEncoder::new_lossless(&mut single)
                .encode(&rgba8, width, height, ExtendedColorType::Rgba8)
                .map_err(map_image_error)?;
            if single.len() < 20 || &single[0..4] != WEBP_RIFF_TAG || &single[8..12] != WEBP_FOURCC
            {
                return Err(FORMAT_ERROR_WEBP_ANIM.to_string());
            }
            Ok((single[12..].to_vec(), frame.get_delay_ms()))
        })
        .collect::<Result<Vec<(Vec<u8>, u32)>, String>>()?;
    let mut body: Vec<u8> = Vec::new();
    body.extend_from_slice(WEBP_FOURCC);
    let mut vp8x: [u8; 10] = [0; 10];
    vp8x[0] = 0x12;
    vp8x[4..7].copy_from_slice(&encode_u24_le(width - 1));
    vp8x[7..10].copy_from_slice(&encode_u24_le(height - 1));
    push_riff_chunk(&mut body, WEBP_CHUNK_VP8X, &vp8x)?;
    let mut anim: [u8; 6] = [0; 6];
    let loops_u16: u16 = loop_count.min(u32::from(u16::MAX)) as u16;
    anim[4..6].copy_from_slice(&loops_u16.to_le_bytes());
    push_riff_chunk(&mut body, WEBP_CHUNK_ANIM, &anim)?;
    for (bitstream_chunks, delay_ms) in encoded_frames {
        let mut anmf: Vec<u8> = Vec::with_capacity(16 + bitstream_chunks.len());
        anmf.extend_from_slice(&encode_u24_le(0));
        anmf.extend_from_slice(&encode_u24_le(0));
        anmf.extend_from_slice(&encode_u24_le(width - 1));
        anmf.extend_from_slice(&encode_u24_le(height - 1));
        anmf.extend_from_slice(&encode_u24_le(delay_ms.min(0x00FF_FFFF)));
        anmf.push(0x02);
        anmf.extend_from_slice(&bitstream_chunks);
        push_riff_chunk(&mut body, WEBP_CHUNK_ANMF, &anmf)?;
    }
    let riff_size: u32 =
        u32::try_from(body.len()).map_err(|_| FORMAT_ERROR_WEBP_ANIM.to_string())?;
    let mut out: Vec<u8> = Vec::with_capacity(8 + body.len());
    out.extend_from_slice(WEBP_RIFF_TAG);
    out.extend_from_slice(&riff_size.to_le_bytes());
    out.extend_from_slice(&body);
    Ok(out)
}

/// Wrap raw `ANMF` sub-frame chunks (`VP8L`, `VP8 `, or `ALPH`+`VP8 `) into a standalone WebP stream.
///
/// # Arguments
/// - `&[u8]` - Frame bitstream sub-chunks from inside an `ANMF` chunk.
/// - `u32` - Frame width in pixels.
/// - `u32` - Frame height in pixels.
///
/// # Returns
/// `Result<Vec<u8>, String>` - Standalone RIFF/WebP stream decodable by standard WebP decoders.
fn wrap_anmf_subchunks(subchunks: &[u8], fw: u32, fh: u32) -> Result<Vec<u8>, String> {
    let mut has_alph: bool = false;
    let mut has_image: bool = false;
    let mut pos: usize = 0;
    let mut clean: Vec<u8> = Vec::with_capacity(subchunks.len());
    while pos + 8 <= subchunks.len() {
        let fourcc: &[u8] = &subchunks[pos..pos + 4];
        let size: usize = u32::from_le_bytes([
            subchunks[pos + 4],
            subchunks[pos + 5],
            subchunks[pos + 6],
            subchunks[pos + 7],
        ]) as usize;
        let data_end: usize = pos
            .checked_add(8)
            .and_then(|v: usize| v.checked_add(size))
            .ok_or_else(|| FORMAT_ERROR_WEBP_ANIM.to_string())?;
        if data_end > subchunks.len() {
            return Err(FORMAT_ERROR_WEBP_ANIM.to_string());
        }
        let next: usize = data_end
            .checked_add(size & 1)
            .ok_or_else(|| FORMAT_ERROR_WEBP_ANIM.to_string())?
            .min(subchunks.len());
        if fourcc == WEBP_CHUNK_ALPH {
            has_alph = true;
            let tag: [u8; 4] = fourcc
                .try_into()
                .map_err(|_| FORMAT_ERROR_WEBP_ANIM.to_string())?;
            push_riff_chunk(&mut clean, &tag, &subchunks[pos + 8..data_end])?;
        } else if fourcc == WEBP_CHUNK_VP8L || fourcc == WEBP_CHUNK_VP8 {
            has_image = true;
            let tag: [u8; 4] = fourcc
                .try_into()
                .map_err(|_| FORMAT_ERROR_WEBP_ANIM.to_string())?;
            push_riff_chunk(&mut clean, &tag, &subchunks[pos + 8..data_end])?;
        }
        pos = next;
    }
    if !has_image {
        return Err(FORMAT_ERROR_WEBP_ANIM.to_string());
    }
    let mut body: Vec<u8> = Vec::with_capacity(clean.len() + 24);
    body.extend_from_slice(WEBP_FOURCC);
    if has_alph {
        let mut vp8x: [u8; 10] = [0; 10];
        vp8x[0] = 0x10;
        vp8x[4..7].copy_from_slice(&encode_u24_le(fw.saturating_sub(1)));
        vp8x[7..10].copy_from_slice(&encode_u24_le(fh.saturating_sub(1)));
        push_riff_chunk(&mut body, WEBP_CHUNK_VP8X, &vp8x)?;
    }
    body.extend_from_slice(&clean);
    let riff_size: u32 =
        u32::try_from(body.len()).map_err(|_| FORMAT_ERROR_WEBP_ANIM.to_string())?;
    let mut out: Vec<u8> = Vec::with_capacity(8 + body.len());
    out.extend_from_slice(WEBP_RIFF_TAG);
    out.extend_from_slice(&riff_size.to_le_bytes());
    out.extend_from_slice(&body);
    Ok(out)
}

/// Decode a pure-Rust animated (or static) WebP RIFF stream into timed linear [`AnimationFrame`]s.
///
/// # Arguments
/// - `&[u8]` - Complete WebP file bytes.
///
/// # Returns
/// `Result<Vec<AnimationFrame>, String>` - Decoded animation frames or a descriptive error.
pub(crate) fn decode_webp_animation(bytes: &[u8]) -> Result<Vec<AnimationFrame>, String> {
    validate_input(bytes)?;
    if bytes.len() < 12 || &bytes[0..4] != WEBP_RIFF_TAG || &bytes[8..12] != WEBP_FOURCC {
        return Err(FORMAT_ERROR_WEBP_ANIM.to_string());
    }
    if !is_animated_webp(bytes) {
        let mut imgs: Vec<Rgba32FImage> = decode_raster(bytes, ImageFormat::WebP)?;
        let img: Rgba32FImage = imgs
            .pop()
            .ok_or_else(|| FORMAT_ERROR_WEBP_ANIM.to_string())?;
        return Ok(vec![AnimationFrame::new(img, 100)?]);
    }
    let riff_declared: usize =
        u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]) as usize;
    let riff_end: usize = 8_usize
        .checked_add(riff_declared)
        .ok_or_else(|| FORMAT_ERROR_WEBP_ANIM.to_string())?
        .min(bytes.len());
    let mut canvas_w: u32 = 0;
    let mut canvas_h: u32 = 0;
    let mut bg_rgba: [f32; 4] = [0.0, 0.0, 0.0, 0.0];
    let mut anmf_chunks: Vec<&[u8]> = Vec::new();
    let mut pos: usize = 12;
    let lut8: &[f32; SRGB_U8_LUT_LEN] = srgb_u8_to_linear_lut();
    while pos + 8 <= riff_end {
        let fourcc: &[u8] = &bytes[pos..pos + 4];
        let size: usize = u32::from_le_bytes([
            bytes[pos + 4],
            bytes[pos + 5],
            bytes[pos + 6],
            bytes[pos + 7],
        ]) as usize;
        let data_start: usize = pos + 8;
        let data_end: usize = data_start
            .checked_add(size)
            .ok_or_else(|| FORMAT_ERROR_WEBP_ANIM.to_string())?;
        if data_end > riff_end {
            return Err(FORMAT_ERROR_WEBP_ANIM.to_string());
        }
        let payload: &[u8] = &bytes[data_start..data_end];
        if fourcc == WEBP_CHUNK_VP8X && payload.len() >= 10 {
            canvas_w = decode_u24_le(&payload[4..7]) + 1;
            canvas_h = decode_u24_le(&payload[7..10]) + 1;
        } else if fourcc == WEBP_CHUNK_ANIM && payload.len() >= 6 {
            bg_rgba = [
                lut8[usize::from(payload[2])],
                lut8[usize::from(payload[1])],
                lut8[usize::from(payload[0])],
                f32::from(payload[3]) / 255.0,
            ];
        } else if fourcc == WEBP_CHUNK_ANMF {
            if anmf_chunks.len() >= MAX_FRAMES {
                return Err(FORMAT_ERROR_FRAMES.to_string());
            }
            anmf_chunks.push(payload);
        }
        pos = data_end
            .checked_add(size & 1)
            .ok_or_else(|| FORMAT_ERROR_WEBP_ANIM.to_string())?;
    }
    validate_dimensions(canvas_w, canvas_h)?;
    if anmf_chunks.is_empty() {
        return Err(FORMAT_ERROR_WEBP_ANIM.to_string());
    }
    let frame_pixels: usize = (canvas_w as usize)
        .checked_mul(canvas_h as usize)
        .ok_or_else(|| FORMAT_ERROR_MEMORY.to_string())?;
    let total_pixels: usize = frame_pixels
        .checked_mul(anmf_chunks.len())
        .ok_or_else(|| FORMAT_ERROR_MEMORY.to_string())?;
    validate_total_pixels(total_pixels)?;
    let mut canvas: Rgba32FImage = Rgba32FImage::from_pixel(canvas_w, canvas_h, Rgba(bg_rgba));
    let mut out_frames: Vec<AnimationFrame> = Vec::with_capacity(anmf_chunks.len());
    for payload in anmf_chunks {
        if payload.len() < 24 {
            return Err(FORMAT_ERROR_WEBP_ANIM.to_string());
        }
        let fx: u32 = decode_u24_le(&payload[0..3])
            .checked_mul(2)
            .ok_or_else(|| FORMAT_ERROR_WEBP_ANIM.to_string())?;
        let fy: u32 = decode_u24_le(&payload[3..6])
            .checked_mul(2)
            .ok_or_else(|| FORMAT_ERROR_WEBP_ANIM.to_string())?;
        let fw: u32 = decode_u24_le(&payload[6..9]) + 1;
        let fh: u32 = decode_u24_le(&payload[9..12]) + 1;
        let delay_ms: u32 = decode_u24_le(&payload[12..15]);
        let flags: u8 = payload[15];
        let dispose_bg: bool = (flags & 0x01) != 0;
        let no_blend: bool = (flags & 0x02) != 0;
        let x_out: bool = fx.checked_add(fw).is_none_or(|e: u32| e > canvas_w);
        let y_out: bool = fy.checked_add(fh).is_none_or(|e: u32| e > canvas_h);
        if x_out || y_out {
            return Err(FORMAT_ERROR_WEBP_ANIM.to_string());
        }
        let standalone: Vec<u8> = wrap_anmf_subchunks(&payload[16..], fw, fh)?;
        let mut decoded_vec: Vec<Rgba32FImage> = decode_raster(&standalone, ImageFormat::WebP)?;
        let sub_img: Rgba32FImage = decoded_vec
            .pop()
            .ok_or_else(|| FORMAT_ERROR_WEBP_ANIM.to_string())?;
        if sub_img.dimensions() != (fw, fh) {
            return Err(FORMAT_ERROR_WEBP_ANIM.to_string());
        }
        let cw: usize = canvas_w as usize;
        let fw_u: usize = fw as usize;
        let src_px: &[[f32; 4]] = sub_img.as_raw().as_chunks::<4>().0;
        let dst_px: &mut [[f32; 4]] = canvas.as_mut().as_chunks_mut::<4>().0;
        for row in 0..fh as usize {
            let cy: usize = fy as usize + row;
            let src_row: &[[f32; 4]] = &src_px[row * fw_u..(row + 1) * fw_u];
            let dst_row: &mut [[f32; 4]] =
                &mut dst_px[cy * cw + fx as usize..cy * cw + fx as usize + fw_u];
            if no_blend {
                dst_row.copy_from_slice(src_row);
            } else {
                for (d, s) in dst_row.iter_mut().zip(src_row.iter()) {
                    let sa: f32 = s[3].clamp(0.0, 1.0);
                    let da: f32 = d[3].clamp(0.0, 1.0);
                    let out_a: f32 = sa + da * (1.0 - sa);
                    if out_a > 1.0e-6 {
                        for c in 0..3 {
                            d[c] = (s[c] * sa + d[c] * da * (1.0 - sa)) / out_a;
                        }
                        d[3] = out_a;
                    } else {
                        *d = [0.0, 0.0, 0.0, 0.0];
                    }
                }
            }
        }
        out_frames.push(AnimationFrame::new(canvas.clone(), delay_ms)?);
        if dispose_bg {
            let dst_clear: &mut [[f32; 4]] = canvas.as_mut().as_chunks_mut::<4>().0;
            for row in 0..fh as usize {
                let cy: usize = fy as usize + row;
                let dst_row: &mut [[f32; 4]] =
                    &mut dst_clear[cy * cw + fx as usize..cy * cw + fx as usize + fw_u];
                dst_row.fill(bg_rgba);
            }
        }
    }
    Ok(out_frames)
}
