use super::*;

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
    if image.as_raw().iter().any(|value: &f32| !value.is_finite()) {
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
    let mut frame: Rgba32FImage = dynamic.to_rgba32f();
    if !is_float_color(color) {
        if let Some((matrix, lut)) = icc_profile.as_deref().and_then(parse_icc_to_srgb) {
            apply_icc_to_linear_srgb(&mut frame, matrix, &lut);
        } else {
            frame
                .as_mut()
                .par_chunks_mut(4)
                .with_min_len(4096)
                .for_each(|pixel: &mut [f32]| {
                    for channel in pixel.iter_mut().take(3) {
                        *channel = srgb_to_linear(*channel);
                    }
                });
        }
    }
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
    let decoder: GifDecoder<Cursor<&[u8]>> =
        GifDecoder::new(Cursor::new(bytes)).map_err(map_image_error)?;
    let (width, height): (u32, u32) = decoder.dimensions();
    validate_dimensions(width, height)?;
    let frames: Frames = decoder.into_frames();
    let mut result: Vec<Rgba32FImage> = Vec::new();
    let mut total_pixels: usize = 0;
    for frame in frames {
        let frame: Frame = frame.map_err(map_image_error)?;
        let buffer: RgbaImage = frame.into_buffer();
        let linear: Rgba32FImage = Rgba32FImage::from_raw(
            buffer.width(),
            buffer.height(),
            buffer
                .as_raw()
                .as_chunks::<4>()
                .0
                .iter()
                .flat_map(|rgba: &[u8; 4]| {
                    [
                        srgb_u8_to_linear(rgba[0]),
                        srgb_u8_to_linear(rgba[1]),
                        srgb_u8_to_linear(rgba[2]),
                        f32::from(rgba[3]) / 255.0,
                    ]
                })
                .collect(),
        )
        .ok_or_else(|| FORMAT_ERROR_DIMENSIONS.to_string())?;
        validate_image(&linear)?;
        total_pixels = total_pixels
            .checked_add((buffer.width() as usize) * (buffer.height() as usize))
            .ok_or_else(|| FORMAT_ERROR_MEMORY.to_string())?;
        validate_total_pixels(total_pixels)?;
        result.push(linear);
        validate_frame_count(result.len())?;
    }
    Ok(result)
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

/// Convert linear RGBA32F to clamped 16-bit sRGB RGBA bytes.
///
/// # Arguments
/// - `&Rgba32FImage` - Linear input image.
///
/// # Returns
/// `Vec<u8>` - Native-endian RGBA16 bytes.
pub(crate) fn to_srgb16(image: &Rgba32FImage) -> Vec<u8> {
    let source: &[[f32; 4]] = image.as_raw().as_chunks::<4>().0;
    let table: Vec<f64> = srgb_table(source.len());
    let pixels: Vec<[[u8; 2]; 4]> = source
        .par_iter()
        .with_min_len(4096)
        .map(|pixel: &[f32; 4]| {
            [
                linear_to_srgb_u16(pixel[0], &table),
                linear_to_srgb_u16(pixel[1], &table),
                linear_to_srgb_u16(pixel[2], &table),
                quantize_u16(f64::from(pixel[3])),
            ]
            .map(u16::to_ne_bytes)
        })
        .collect();
    pixels.into_flattened().into_flattened()
}

/// Convert linear RGBA32F to clamped 8-bit sRGB RGBA bytes.
///
/// # Arguments
/// - `&Rgba32FImage` - Linear input image.
///
/// # Returns
/// `Vec<u8>` - RGBA8 bytes.
pub(crate) fn to_srgb8(image: &Rgba32FImage) -> Vec<u8> {
    let pixels: Vec<[u8; 4]> = image
        .as_raw()
        .as_chunks::<4>()
        .0
        .par_iter()
        .with_min_len(4096)
        .map(|pixel: &[f32; 4]| {
            [
                linear_to_srgb_u8(pixel[0]),
                linear_to_srgb_u8(pixel[1]),
                linear_to_srgb_u8(pixel[2]),
                (pixel[3].clamp(0.0, 1.0) * 255.0).round() as u8,
            ]
        })
        .collect();
    pixels.into_flattened()
}

/// Convert linear RGBA32F to clamped 8-bit sRGB RGB bytes.
///
/// # Arguments
/// - `&Rgba32FImage` - Linear input image.
///
/// # Returns
/// `Vec<u8>` - RGB8 bytes without alpha.
pub(crate) fn to_srgb8_rgb(image: &Rgba32FImage) -> Vec<u8> {
    let pixels: Vec<[u8; 3]> = image
        .as_raw()
        .as_chunks::<4>()
        .0
        .par_iter()
        .with_min_len(4096)
        .map(|pixel: &[f32; 4]| {
            [
                linear_to_srgb_u8(pixel[0]),
                linear_to_srgb_u8(pixel[1]),
                linear_to_srgb_u8(pixel[2]),
            ]
        })
        .collect();
    pixels.into_flattened()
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
    let pixels: Vec<[u8; 3]> = image
        .as_raw()
        .as_chunks::<4>()
        .0
        .par_iter()
        .with_min_len(4096)
        .map(|pixel: &[f32; 4]| {
            let a: f32 = pixel[3].clamp(0.0, 1.0);
            let inv: f32 = 1.0 - a;
            [
                linear_to_srgb_u8(pixel[0] * a + matte[0] * inv),
                linear_to_srgb_u8(pixel[1] * a + matte[1] * inv),
                linear_to_srgb_u8(pixel[2] * a + matte[2] * inv),
            ]
        })
        .collect();
    pixels.into_flattened()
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
