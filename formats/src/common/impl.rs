use super::*;

/// Default export options matching standard lossless 16-bit and Q95 JPEG defaults.
impl Default for ExportOptions {
    /// Creates high-quality defaults in Linear sRGB.
    ///
    /// # Returns
    /// - `Self` - Default export options.
    fn default() -> Self {
        Self {
            jpeg_quality: JPEG_QUALITY,
            bit_depth: ExportBitDepth::Bits16,
            flatten_alpha: true,
            matte_rgb: [0.0, 0.0, 0.0],
            color_space: WorkingColorSpace::LinearSrgb,
        }
    }
}

/// Default RAW development options preserving camera white balance and Linear sRGB output.
impl Default for RawDevelopOptions {
    /// Creates neutral As-Shot RAW development settings.
    ///
    /// # Returns
    /// - `Self` - Default RAW development configuration.
    fn default() -> Self {
        Self {
            white_balance: RawWhiteBalance::AsShot,
            exposure_ev: 0.0,
            highlight_mode: RawHighlightMode::Clip,
            output_space: WorkingColorSpace::LinearSrgb,
            denoise_strength: 0.0,
            use_camera_orientation: true,
        }
    }
}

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
            if extension == EXT_DNG {
                return decode_raw(bytes).or_else(|_| {
                    decode_dng_pure(bytes, &RawDevelopOptions::default())
                        .map(|img: Rgba32FImage| vec![img])
                });
            }
            return decode_raw(bytes);
        }
        if extension == EXT_DNG {
            return decode_dng_pure(bytes, &RawDevelopOptions::default())
                .map(|img: Rgba32FImage| vec![img]);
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

    /// Decode and develop a RAW or DNG image with configurable white balance, exposure and color space.
    ///
    /// # Arguments
    /// - `&[u8]` - Encoded RAW or DNG file bytes.
    /// - `&RawDevelopOptions` - RAW development parameters.
    ///
    /// # Returns
    /// `Result<Rgba32FImage, String>` - Developed linear RGBA32F image or an error.
    pub fn decode_raw_with_options(
        bytes: &[u8],
        options: &RawDevelopOptions,
    ) -> Result<Rgba32FImage, String> {
        validate_input(bytes)?;
        #[cfg(all(feature = "rawler", not(target_arch = "wasm32")))]
        {
            if let Ok(mut frames) = decode_raw_configured(bytes, options)
                && !frames.is_empty()
            {
                return Ok(frames.remove(0));
            }
        }
        decode_dng_pure(bytes, options)
    }

    /// Read non-sensitive camera and exposure metadata without decoding pixels.
    ///
    /// # Arguments
    /// - `&[u8]` - JPEG APP1 EXIF or TIFF-based RAW bytes.
    ///
    /// # Returns
    /// `Vec<(String, String)>` - Available Chinese-keyed values in display order.
    pub fn camera_info(bytes: &[u8]) -> Vec<(String, String)> {
        camera_metadata(bytes)
    }

    /// Inspect structured camera, FITS, SER, PSD or raster file metadata without full pixel export.
    ///
    /// # Arguments
    /// - `&[u8]` - Encoded file bytes.
    /// - `&str` - File extension without leading dot.
    ///
    /// # Returns
    /// `MediaMetadata` - Populated multi-dimensional metadata snapshot.
    pub fn inspect_metadata(bytes: &[u8], extension: &str) -> MediaMetadata {
        inspect_file_metadata(bytes, extension)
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

    /// Encode one linear RGBA32F image with configurable precision, quality, matte and color space.
    ///
    /// # Arguments
    /// - `&Rgba32FImage` - Linear RGBA32F image in Linear sRGB working space.
    /// - `&str` - Target format extension without dot.
    /// - `&ExportOptions` - Precision, JPEG quality, matte and color space configuration.
    ///
    /// # Returns
    /// `Result<Vec<u8>, String>` - Encoded file bytes or a descriptive error.
    pub fn encode_with_options(
        image: &Rgba32FImage,
        extension: &str,
        options: &ExportOptions,
    ) -> Result<Vec<u8>, String> {
        validate_image(image)?;
        if !(1..=100).contains(&options.get_jpeg_quality()) {
            return Err(FORMAT_ERROR_QUALITY.to_string());
        }
        let converted: Rgba32FImage = convert_image_space(image, options.get_color_space());
        let src: &Rgba32FImage = &converted;
        let icc: Vec<u8> = build_icc_profile(options.get_color_space());
        let extension: String = normalized_extension(extension);
        let mut output: Vec<u8> = Vec::new();
        match extension.as_str() {
            EXT_PNG => match options.get_bit_depth() {
                ExportBitDepth::Bits8 => {
                    let data: Vec<u8> = to_srgb8(src);
                    let mut encoder: PngEncoder<&mut Vec<u8>> = PngEncoder::new(&mut output);
                    let _: bool = encoder.set_icc_profile(icc).is_ok();
                    encoder
                        .write_image(&data, src.width(), src.height(), ExtendedColorType::Rgba8)
                        .map_err(map_image_error)?;
                }
                ExportBitDepth::Bits16 | ExportBitDepth::Float32 => {
                    let data: Vec<u8> = to_srgb16(src);
                    let mut encoder: PngEncoder<&mut Vec<u8>> = PngEncoder::new(&mut output);
                    let _: bool = encoder.set_icc_profile(icc).is_ok();
                    encoder
                        .write_image(&data, src.width(), src.height(), ExtendedColorType::Rgba16)
                        .map_err(map_image_error)?;
                }
            },
            EXT_TIF | EXT_TIFF => match options.get_bit_depth() {
                ExportBitDepth::Bits8 => {
                    let data: Vec<u8> = to_srgb8(src);
                    let mut encoder: TiffEncoder<Cursor<&mut Vec<u8>>> =
                        TiffEncoder::new(Cursor::new(&mut output));
                    let _: bool = encoder.set_icc_profile(icc).is_ok();
                    encoder
                        .write_image(&data, src.width(), src.height(), ExtendedColorType::Rgba8)
                        .map_err(map_image_error)?;
                }
                ExportBitDepth::Bits16 => {
                    let data: Vec<u8> = to_srgb16(src);
                    let mut encoder: TiffEncoder<Cursor<&mut Vec<u8>>> =
                        TiffEncoder::new(Cursor::new(&mut output));
                    let _: bool = encoder.set_icc_profile(icc).is_ok();
                    encoder
                        .write_image(&data, src.width(), src.height(), ExtendedColorType::Rgba16)
                        .map_err(map_image_error)?;
                }
                ExportBitDepth::Float32 => {
                    let data: Vec<u8> = src
                        .as_raw()
                        .iter()
                        .flat_map(|v: &f32| v.to_ne_bytes())
                        .collect();
                    let mut encoder: TiffEncoder<Cursor<&mut Vec<u8>>> =
                        TiffEncoder::new(Cursor::new(&mut output));
                    let _: bool = encoder.set_icc_profile(icc).is_ok();
                    encoder
                        .write_image(&data, src.width(), src.height(), ExtendedColorType::Rgba32F)
                        .map_err(map_image_error)?;
                }
            },
            EXT_JPG | EXT_JPEG => {
                let data: Vec<u8> = if options.get_flatten_alpha() {
                    to_srgb8_rgb_matte(src, options.get_matte_rgb())
                } else {
                    to_srgb8_rgb(src)
                };
                let mut encoder: JpegEncoder<&mut Vec<u8>> =
                    JpegEncoder::new_with_quality(&mut output, options.get_jpeg_quality());
                let _: bool = encoder.set_icc_profile(icc).is_ok();
                encoder
                    .encode(&data, src.width(), src.height(), ExtendedColorType::Rgb8)
                    .map_err(map_image_error)?;
            }
            EXT_WEBP => {
                let data: Vec<u8> = to_srgb8(src);
                let mut encoder: WebPEncoder<&mut Vec<u8>> = WebPEncoder::new_lossless(&mut output);
                let _: bool = encoder.set_icc_profile(icc).is_ok();
                encoder
                    .encode(&data, src.width(), src.height(), ExtendedColorType::Rgba8)
                    .map_err(map_image_error)?;
            }
            EXT_EXR => {
                let data: Vec<u8> = src
                    .as_raw()
                    .iter()
                    .flat_map(|value: &f32| value.to_ne_bytes())
                    .collect();
                OpenExrEncoder::new(Cursor::new(&mut output))
                    .write_image(&data, src.width(), src.height(), ExtendedColorType::Rgba32F)
                    .map_err(map_image_error)?;
            }
            EXT_FITS | EXT_FIT => return encode_fits(src),
            _ => return Err(format!("{FORMAT_ERROR_ENCODE}: {extension}")),
        }
        Ok(output)
    }

    /// Extract an embedded ICC color profile from PNG, JPEG, TIFF, or WebP bytes.
    ///
    /// # Arguments
    /// - `&[u8]` - Encoded image file bytes.
    /// - `&str` - File extension hint without dot.
    ///
    /// # Returns
    /// `Option<Vec<u8>>` - Raw ICC profile bytes when embedded.
    pub fn extract_icc_profile(bytes: &[u8], extension: &str) -> Option<Vec<u8>> {
        let ext: String = normalized_extension(extension);
        if ext == EXT_TIF || ext == EXT_TIFF {
            return extract_tiff_icc_profile(bytes);
        }
        let fmt: ImageFormat = ImageFormat::from_extension(&ext)?;
        let mut decoder: Box<dyn ImageDecoder> = Box::new(
            ImageReader::with_format(Cursor::new(bytes), fmt)
                .into_decoder()
                .ok()?,
        );
        decoder.icc_profile().ok().flatten()
    }
}
