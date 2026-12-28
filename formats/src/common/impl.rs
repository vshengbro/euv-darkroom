use super::*;

/// Inherent implementation of [`Formats`].
impl Formats {
    /// Maximum encoded input bytes accepted by the native decoder.
    pub const MAX_INPUT_BYTES: usize = MAX_INPUT_BYTES;

    /// Decode an image or astronomy file into linear, unassociated RGBA32F frames.
    ///
    /// # Arguments
    /// - `&[u8]` - Encoded file contents.
    /// - `&str` - Lowercase or uppercase file extension without a dot.
    ///
    /// # Returns
    /// `Result<Vec<Rgba32FImage>, String>` - All decoded frames in file order, or a descriptive error.
    pub fn decode(bytes: &[u8], extension: &str) -> Result<Vec<Rgba32FImage>, String> {
        validate_input(bytes)?;
        let extension: String = normalized_extension(extension);
        #[cfg(all(feature = "rawler", not(target_arch = "wasm32")))]
        if [
            EXT_RAW, EXT_DNG, EXT_CR2, EXT_CR3, EXT_NEF, EXT_NRW, EXT_ARW, EXT_ORF, EXT_RAF,
            EXT_RW2, EXT_PEF,
        ]
        .contains(&extension.as_str())
        {
            return decode_raw(bytes);
        }
        match extension.as_str() {
            EXT_SER => decode_ser(bytes),
            EXT_FITS | EXT_FIT => decode_fits(bytes),
            EXT_EXR => decode_raster(bytes, ImageFormat::OpenExr),
            _ => {
                let format: ImageFormat = ImageFormat::from_extension(&extension)
                    .ok_or_else(|| format!("{FORMAT_ERROR_EXTENSION}: {extension}"))?;
                if format == ImageFormat::Gif {
                    decode_gif(bytes)
                } else {
                    decode_raster(bytes, format)
                }
            }
        }
    }

    /// Encode one linear, unassociated RGBA32F image in the requested format.
    ///
    /// # Arguments
    /// - `&Rgba32FImage` - Linear RGBA32F samples with straight alpha.
    /// - `&str` - Lowercase or uppercase file extension without a dot.
    ///
    /// # Returns
    /// `Result<Vec<u8>, String>` - Encoded bytes, or a descriptive error for unsupported or invalid input.
    pub fn encode(image: &Rgba32FImage, extension: &str) -> Result<Vec<u8>, String> {
        validate_image(image)?;
        let extension: String = normalized_extension(extension);
        let mut output: Vec<u8> = Vec::new();
        match extension.as_str() {
            EXT_PNG => {
                let data: Vec<u8> = to_srgb16(image);
                PngEncoder::new(&mut output)
                    .write_image(
                        &data,
                        image.width(),
                        image.height(),
                        ExtendedColorType::Rgba16,
                    )
                    .map_err(map_image_error)?;
            }
            EXT_TIF | EXT_TIFF => {
                let data: Vec<u8> = to_srgb16(image);
                TiffEncoder::new(Cursor::new(&mut output))
                    .write_image(
                        &data,
                        image.width(),
                        image.height(),
                        ExtendedColorType::Rgba16,
                    )
                    .map_err(map_image_error)?;
            }
            EXT_JPG | EXT_JPEG => {
                let data: Vec<u8> = to_srgb8_rgb(image);
                JpegEncoder::new_with_quality(&mut output, JPEG_QUALITY)
                    .encode(
                        &data,
                        image.width(),
                        image.height(),
                        ExtendedColorType::Rgb8,
                    )
                    .map_err(map_image_error)?;
            }
            EXT_WEBP => {
                let data: Vec<u8> = to_srgb8(image);
                WebPEncoder::new_lossless(&mut output)
                    .encode(
                        &data,
                        image.width(),
                        image.height(),
                        ExtendedColorType::Rgba8,
                    )
                    .map_err(map_image_error)?;
            }
            EXT_EXR => {
                let data: Vec<u8> = image
                    .as_raw()
                    .iter()
                    .flat_map(|value: &f32| value.to_ne_bytes())
                    .collect();
                OpenExrEncoder::new(Cursor::new(&mut output))
                    .write_image(
                        &data,
                        image.width(),
                        image.height(),
                        ExtendedColorType::Rgba32F,
                    )
                    .map_err(map_image_error)?;
            }
            EXT_FITS | EXT_FIT => return encode_fits(image),
            _ => return Err(format!("{FORMAT_ERROR_ENCODE}: {extension}")),
        }
        Ok(output)
    }
}
