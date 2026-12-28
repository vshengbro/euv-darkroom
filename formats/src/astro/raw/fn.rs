use super::*;

/// Apply a RAW orientation using flips followed by transposition.
///
/// # Arguments
/// - `&mut Rgba32FImage` - Developed image to transform in place.
/// - `decoders::Orientation` - Orientation declared by the RAW file.
fn apply_orientation(image: &mut Rgba32FImage, orientation: decoders::Orientation) {
    let (transpose, horizontal, vertical): (bool, bool, bool) = orientation.to_flips();
    if horizontal {
        *image = imageops::flip_horizontal(image);
    }
    if vertical {
        *image = imageops::flip_vertical(image);
    }
    if transpose {
        *image = ImageBuffer::from_fn(image.height(), image.width(), |x: u32, y: u32| {
            *image.get_pixel(y, x)
        });
    }
}

/// Convert a rawler development result into straight-alpha RGBA32F.
///
/// # Arguments
/// - `imgop::develop::Intermediate` - Developed rawler pixels.
///
/// # Returns
/// `Result<Rgba32FImage, String>` - Linear RGBA image or an error.
fn intermediate_to_rgba(
    intermediate: imgop::develop::Intermediate,
) -> Result<Rgba32FImage, String> {
    match intermediate {
        imgop::develop::Intermediate::Monochrome(pixels) => {
            let width: u32 =
                u32::try_from(pixels.dim().w).map_err(|_| RAW_ERROR_SIZE.to_string())?;
            let height: u32 =
                u32::try_from(pixels.dim().h).map_err(|_| RAW_ERROR_SIZE.to_string())?;
            validate_dimensions(width, height)?;
            let mut rgba: Vec<f32> = Vec::with_capacity(pixels.data.len() * 4);
            for value in pixels.data {
                if !value.is_finite() {
                    return Err(RAW_ERROR_DEVELOP.to_string());
                }
                rgba.extend_from_slice(&[value, value, value, 1.0]);
            }
            Rgba32FImage::from_raw(width, height, rgba).ok_or_else(|| RAW_ERROR_SIZE.to_string())
        }
        imgop::develop::Intermediate::ThreeColor(pixels) => {
            let width: u32 = u32::try_from(pixels.width).map_err(|_| RAW_ERROR_SIZE.to_string())?;
            let height: u32 =
                u32::try_from(pixels.height).map_err(|_| RAW_ERROR_SIZE.to_string())?;
            validate_dimensions(width, height)?;
            let mut rgba: Vec<f32> = Vec::with_capacity(pixels.data.len() * 4);
            for pixel in pixels.data {
                if pixel.iter().any(|value: &f32| !value.is_finite()) {
                    return Err(RAW_ERROR_DEVELOP.to_string());
                }
                rgba.extend_from_slice(&[pixel[0], pixel[1], pixel[2], 1.0]);
            }
            Rgba32FImage::from_raw(width, height, rgba).ok_or_else(|| RAW_ERROR_SIZE.to_string())
        }
        imgop::develop::Intermediate::FourColor(_) => Err(RAW_ERROR_COLOR.to_string()),
    }
}

/// Decode and develop the first native RAW image to linear sRGB primaries.
///
/// # Arguments
/// - `&[u8]` - Encoded RAW bytes.
///
/// # Returns
/// `Result<Vec<Rgba32FImage>, String>` - One developed frame or an error.
pub(crate) fn decode_raw(bytes: &[u8]) -> Result<Vec<Rgba32FImage>, String> {
    validate_input(bytes)?;
    let image: Rgba32FImage = raw_catch(
        || -> Result<Rgba32FImage, String> {
            let source: rawsource::RawSource = rawsource::RawSource::new_from_slice(bytes);
            let raw: RawImage =
                decode_raw_source(&source, &decoders::RawDecodeParams::default())
                    .map_err(|error: RawlerError| format!("{RAW_ERROR_DECODE}: {error}"))?;
            let width: u32 = u32::try_from(raw.width).map_err(|_| RAW_ERROR_SIZE.to_string())?;
            let height: u32 = u32::try_from(raw.height).map_err(|_| RAW_ERROR_SIZE.to_string())?;
            validate_dimensions(width, height)?;
            let expected: usize = raw
                .width
                .checked_mul(raw.height)
                .and_then(|value: usize| value.checked_mul(raw.cpp))
                .ok_or_else(|| RAW_ERROR_SIZE.to_string())?;
            if raw.data.as_f32().len() != expected {
                return Err(RAW_ERROR_SIZE.to_string());
            }
            let develop: imgop::develop::RawDevelop = imgop::develop::RawDevelop::new_with(&[
                imgop::develop::ProcessingStep::Rescale,
                imgop::develop::ProcessingStep::Demosaic,
                imgop::develop::ProcessingStep::FujiRotate,
                imgop::develop::ProcessingStep::CropActiveArea,
                imgop::develop::ProcessingStep::WhiteBalance,
                imgop::develop::ProcessingStep::Calibrate,
                imgop::develop::ProcessingStep::CropDefault,
            ]);
            let intermediate: imgop::develop::Intermediate = develop
                .develop_intermediate(&raw)
                .map_err(|error: RawlerError| format!("{RAW_ERROR_DEVELOP}: {error}"))?;
            let mut image: Rgba32FImage = intermediate_to_rgba(intermediate)?;
            apply_orientation(&mut image, raw.orientation);
            Ok(image)
        },
        RAW_ERROR_PANIC,
    )
    .unwrap_or_else(|message: String| Err(format!("{RAW_ERROR_DEVELOP}: {message}")))?;
    validate_image(&image)?;
    Ok(vec![image])
}
