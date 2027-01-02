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
            webp_quality: WEBP_QUALITY_DEFAULT,
            bit_depth: ExportBitDepth::Bits16,
            png_speed: PngSpeed::Default,
            exr_compression: ExrCompression::Zip,
            flatten_alpha: true,
            matte_rgb: [0.0, 0.0, 0.0],
            color_space: WorkingColorSpace::LinearSrgb,
            xmp_xml: String::new(),
        }
    }
}

/// Inherent implementation of [`ExportOptions`].
impl ExportOptions {
    /// Attach an [`XmpSidecar`] serialized as UTF-8 RDF/XML for PNG `iTXt` or JPEG `APP1` embedding.
    ///
    /// # Arguments
    /// - `&XmpSidecar` - Structured XMP metadata sidecar to embed.
    ///
    /// # Returns
    /// `Self` - Updated export options with embedded XMP packet.
    pub fn with_xmp_sidecar(mut self, sidecar: &XmpSidecar) -> Self {
        self.set_xmp_xml(sidecar.to_xml());
        self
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
            demosaic: DemosaicAlgorithm::Auto,
            half_size: false,
            hot_pixel_suppression: false,
        }
    }
}

/// Inherent implementation of [`AnimationFrame`].
impl AnimationFrame {
    /// Construct a validated animation frame with linear pixels and millisecond display delay.
    ///
    /// # Arguments
    /// - `Rgba32FImage` - Linear straight-alpha RGBA32F pixel buffer.
    /// - `u32` - Display delay in milliseconds.
    ///
    /// # Returns
    /// `Result<Self, String>` - Validated animation frame or an error.
    pub fn new(image: Rgba32FImage, delay_ms: u32) -> Result<Self, String> {
        validate_image(&image)?;
        Ok(Self { image, delay_ms })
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
            EXT_HDR => decode_hdr_parallel(bytes).map(|img: Rgba32FImage| vec![img]),
            EXT_PFM => decode_pfm_parallel(bytes).map(|img: Rgba32FImage| vec![img]),
            EXT_APNG => decode_apng_animation(bytes).map(|frames: Vec<AnimationFrame>| {
                frames
                    .into_iter()
                    .map(|frame: AnimationFrame| frame.image)
                    .collect()
            }),
            EXT_PNG if is_apng_bytes(bytes) => {
                decode_apng_animation(bytes).map(|frames: Vec<AnimationFrame>| {
                    frames
                        .into_iter()
                        .map(|frame: AnimationFrame| frame.image)
                        .collect()
                })
            }
            EXT_TIF | EXT_TIFF => {
                if let Some(res) = try_decode_tiff_fast(bytes) {
                    res
                } else {
                    decode_raster(bytes, ImageFormat::Tiff)
                }
            }
            EXT_WEBP if is_animated_webp(bytes) => {
                decode_webp_animation(bytes).map(|frames: Vec<AnimationFrame>| {
                    frames
                        .into_iter()
                        .map(|frame: AnimationFrame| frame.image)
                        .collect()
                })
            }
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

    /// Decode and develop a RAW or DNG image using neutral As-Shot Linear sRGB defaults.
    ///
    /// # Arguments
    /// - `&[u8]` - Encoded RAW or DNG file bytes.
    ///
    /// # Returns
    /// `Result<Rgba32FImage, String>` - Developed linear RGBA32F image or an error.
    pub fn decode_raw(bytes: &[u8]) -> Result<Rgba32FImage, String> {
        Self::decode_raw_with_options(bytes, &RawDevelopOptions::default())
    }

    /// Decode and develop a RAW or DNG image with configurable white balance, exposure, demosaic, and color space.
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

    /// Demosaic a single-channel Bayer CFA sensor plane using directional edge-aware Malvar-He-Cutler 5x5 interpolation.
    ///
    /// # Arguments
    /// - `&[f32]` - Normalized CFA samples in row-major order.
    /// - `u32` - Sensor width in pixels.
    /// - `u32` - Sensor height in pixels.
    /// - `[u8; 4]` - 2x2 Bayer pattern using `0 = R`, `1 = G`, `2 = B`.
    ///
    /// # Returns
    /// `Result<Rgba32FImage, String>` - Demosaiced linear RGBA32F image or an error.
    pub fn demosaic_bayer_mhc(
        samples: &[f32],
        width: u32,
        height: u32,
        cfa_pattern: [u8; 4],
    ) -> Result<Rgba32FImage, String> {
        validate_dimensions(width, height)?;
        let tile: [usize; 4] = [
            usize::from(cfa_pattern[0]),
            usize::from(cfa_pattern[1]),
            usize::from(cfa_pattern[2]),
            usize::from(cfa_pattern[3]),
        ];
        if tile.iter().any(|&c: &usize| c > 2) {
            return Err(FORMAT_ERROR_DIMENSIONS.to_string());
        }
        demosaic_bayer_mhc_rows(samples, width, height, tile)
            .ok_or_else(|| FORMAT_ERROR_DIMENSIONS.to_string())
    }

    /// Demosaic a single-channel Fuji X-Trans 6x6 CFA sensor plane using directional edge-aware interpolation.
    ///
    /// # Arguments
    /// - `&[f32]` - Normalized CFA samples in row-major order.
    /// - `u32` - Sensor width in pixels.
    /// - `u32` - Sensor height in pixels.
    /// - `&[u8; 36]` - 6x6 X-Trans pattern using `0 = R`, `1 = G`, `2 = B`.
    ///
    /// # Returns
    /// `Result<Rgba32FImage, String>` - Demosaiced linear RGBA32F image or an error.
    pub fn demosaic_xtrans(
        samples: &[f32],
        width: u32,
        height: u32,
        cfa_pattern: &[u8; 36],
    ) -> Result<Rgba32FImage, String> {
        validate_dimensions(width, height)?;
        if cfa_pattern.iter().any(|&c: &u8| c > 2) {
            return Err(FORMAT_ERROR_DIMENSIONS.to_string());
        }
        demosaic_xtrans_rows(samples, width, height, cfa_pattern)
            .ok_or_else(|| FORMAT_ERROR_DIMENSIONS.to_string())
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

    /// Inspect structured camera, GPS, IPTC, FITS, SER, PSD or raster file metadata without full pixel export.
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
                return encode_tiff_pages_fast(
                    from_ref(image),
                    ExportBitDepth::Bits16,
                    TiffCompression::Uncompressed,
                    None,
                    None,
                );
            }
            EXT_DNG => return encode_dng_linear16(image, &DngEncodeOptions::default()),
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
            EXT_EXR => return encode_exr_parallel(image, false, ExrCompression::Zip),
            EXT_HDR => return encode_hdr_parallel(image),
            EXT_PFM => return encode_pfm_parallel(image),
            EXT_PSD => {
                let layer: PsdLayer = PsdLayer::new(
                    PSD_BACKGROUND_NAME.to_string(),
                    true,
                    1.0,
                    PsdBlend::Normal,
                    image.clone(),
                )?;
                return encode_document(from_ref(&layer), PSD_VERSION, ExportBitDepth::Float32);
            }
            EXT_PSB => {
                let layer: PsdLayer = PsdLayer::new(
                    PSD_BACKGROUND_NAME.to_string(),
                    true,
                    1.0,
                    PsdBlend::Normal,
                    image.clone(),
                )?;
                return encode_document(from_ref(&layer), PSB_VERSION, ExportBitDepth::Float32);
            }
            EXT_FITS | EXT_FIT => return encode_fits(image),
            EXT_PDF => return encode_pdf_document(image),
            EXT_SVG => return encode_svg_document(image),
            EXT_GIF => {
                let frame: AnimationFrame = AnimationFrame::new(image.clone(), 100)?;
                return encode_gif_animation(from_ref(&frame), 0);
            }
            EXT_APNG => {
                let frame: AnimationFrame = AnimationFrame::new(image.clone(), 100)?;
                return encode_apng_animation(from_ref(&frame), 0);
            }
            _ => return Err(format!("{FORMAT_ERROR_ENCODE}: {extension}")),
        }
        Ok(output)
    }

    /// Encode one linear RGBA32F image with configurable precision, quality, matte and color space.
    ///
    /// # Arguments
    /// - `&Rgba32FImage` - Linear RGBA32F image in Linear sRGB working space.
    /// - `&str` - Target format extension without dot.
    /// - `&ExportOptions` - Precision, JPEG/WebP quality, matte and color space configuration.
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
        if !(1..=100).contains(&options.get_webp_quality()) {
            return Err(FORMAT_ERROR_WEBP_QUALITY.to_string());
        }
        let converted: Option<Rgba32FImage> =
            if options.get_color_space() == WorkingColorSpace::LinearSrgb {
                None
            } else {
                Some(convert_image_space(image, options.get_color_space()))
            };
        let src: &Rgba32FImage = converted.as_ref().unwrap_or(image);
        let icc: Vec<u8> = build_icc_profile(options.get_color_space());
        let extension: String = normalized_extension(extension);
        let mut output: Vec<u8> = Vec::new();
        match extension.as_str() {
            EXT_PNG => {
                let is_16bit: bool = options.get_bit_depth() != ExportBitDepth::Bits8;
                output = if options.get_png_speed() == PngSpeed::Fast {
                    encode_png_linear_fast(src, is_16bit, Some(icc))?
                } else {
                    let (data, color): (Vec<u8>, ExtendedColorType) = if is_16bit {
                        (to_srgb16(src), ExtendedColorType::Rgba16)
                    } else {
                        (to_srgb8(src), ExtendedColorType::Rgba8)
                    };
                    encode_png_with_speed(
                        &data,
                        src.width(),
                        src.height(),
                        color,
                        Some(icc),
                        options.get_png_speed(),
                    )?
                };
                if !options.get_xmp_xml().is_empty() {
                    output = embed_png_xmp(&output, options.get_xmp_xml())?;
                }
            }
            EXT_TIF | EXT_TIFF => {
                let xmp_opt: Option<&str> =
                    (!options.get_xmp_xml().is_empty()).then_some(options.get_xmp_xml().as_str());
                return encode_tiff_pages_fast(
                    from_ref(src),
                    options.get_bit_depth(),
                    TiffCompression::Uncompressed,
                    Some(&icc),
                    xmp_opt,
                );
            }
            EXT_DNG => {
                let mut dng_opts: DngEncodeOptions = DngEncodeOptions::default();
                dng_opts
                    .set_color_matrix_1(d50_xyz_to_working_space_matrix(options.get_color_space()));
                if !options.get_xmp_xml().is_empty() {
                    dng_opts.set_xmp_xml(options.get_xmp_xml().clone());
                }
                return encode_dng_linear16(src, &dng_opts);
            }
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
                if !options.get_xmp_xml().is_empty() {
                    output = embed_jpeg_xmp(&output, options.get_xmp_xml())?;
                }
            }
            EXT_WEBP => {
                let mut data: Vec<u8> = to_srgb8(src);
                quantize_webp_srgb8(&mut data, options.get_webp_quality());
                let mut encoder: WebPEncoder<&mut Vec<u8>> = WebPEncoder::new_lossless(&mut output);
                let _: bool = encoder.set_icc_profile(icc).is_ok();
                encoder
                    .encode(&data, src.width(), src.height(), ExtendedColorType::Rgba8)
                    .map_err(map_image_error)?;
            }
            EXT_EXR => {
                return encode_exr_parallel(
                    src,
                    options.get_bit_depth() == ExportBitDepth::Float16,
                    options.get_exr_compression(),
                );
            }
            EXT_HDR => return encode_hdr_parallel(src),
            EXT_PFM => return encode_pfm_parallel(src),
            EXT_PSD => {
                let layer: PsdLayer = PsdLayer::new(
                    PSD_BACKGROUND_NAME.to_string(),
                    true,
                    1.0,
                    PsdBlend::Normal,
                    src.clone(),
                )?;
                return encode_document_with_icc(
                    from_ref(&layer),
                    PSD_VERSION,
                    options.get_bit_depth(),
                    Some(&icc),
                );
            }
            EXT_PSB => {
                let layer: PsdLayer = PsdLayer::new(
                    PSD_BACKGROUND_NAME.to_string(),
                    true,
                    1.0,
                    PsdBlend::Normal,
                    src.clone(),
                )?;
                return encode_document_with_icc(
                    from_ref(&layer),
                    PSB_VERSION,
                    options.get_bit_depth(),
                    Some(&icc),
                );
            }
            EXT_FITS | EXT_FIT => {
                return encode_fits_with_options(src, options.get_bit_depth(), &BTreeMap::new());
            }
            EXT_PDF => return encode_pdf_document(src),
            EXT_SVG => return encode_svg_document(src),
            EXT_GIF => {
                let frame: AnimationFrame = AnimationFrame::new(src.clone(), 100)?;
                return encode_gif_animation(from_ref(&frame), 0);
            }
            EXT_APNG => {
                let frame: AnimationFrame = AnimationFrame::new(src.clone(), 100)?;
                return encode_apng_animation(from_ref(&frame), 0);
            }
            _ => return Err(format!("{FORMAT_ERROR_ENCODE}: {extension}")),
        }
        Ok(output)
    }

    /// Encode timed linear frames as an Animated GIF or APNG file.
    ///
    /// # Arguments
    /// - `&[AnimationFrame]` - Ordered animation frames sharing one canvas size.
    /// - `&str` - Target extension (`gif` or `apng`/`png`).
    /// - `u32` - Loop count (`0` for infinite playback).
    ///
    /// # Returns
    /// `Result<Vec<u8>, String>` - Encoded animation bytes or an error.
    pub fn encode_animation(
        frames: &[AnimationFrame],
        extension: &str,
        loop_count: u32,
    ) -> Result<Vec<u8>, String> {
        let ext: String = normalized_extension(extension);
        match ext.as_str() {
            EXT_GIF => encode_gif_animation(frames, loop_count),
            EXT_APNG | EXT_PNG => encode_apng_animation(frames, loop_count),
            EXT_WEBP => encode_webp_animation(frames, loop_count),
            _ => Err(format!("{FORMAT_ERROR_ANIMATION}: {ext}")),
        }
    }

    /// Decode an Animated GIF, APNG, or WebP byte stream into timed linear frames.
    ///
    /// # Arguments
    /// - `&[u8]` - Encoded animation bytes.
    /// - `&str` - Source extension (`gif`, `apng`, `png`, or `webp`).
    ///
    /// # Returns
    /// `Result<Vec<AnimationFrame>, String>` - Decoded timed frames or an error.
    pub fn decode_animation(bytes: &[u8], extension: &str) -> Result<Vec<AnimationFrame>, String> {
        validate_input(bytes)?;
        let ext: String = normalized_extension(extension);
        match ext.as_str() {
            EXT_GIF => decode_gif_animation(bytes),
            EXT_APNG | EXT_PNG => decode_apng_animation(bytes),
            EXT_WEBP => decode_webp_animation(bytes),
            _ => Err(format!("{FORMAT_ERROR_ANIMATION}: {ext}")),
        }
    }

    /// Export a linear RGBA32F image as a pure-Rust PDF 1.4 document.
    ///
    /// # Arguments
    /// - `&Rgba32FImage` - Linear straight-alpha image.
    ///
    /// # Returns
    /// `Result<Vec<u8>, String>` - PDF 1.4 bytes or an error.
    pub fn encode_pdf(image: &Rgba32FImage) -> Result<Vec<u8>, String> {
        encode_pdf_document(image)
    }

    /// Export a linear RGBA32F image as a self-contained SVG 1.1 document.
    ///
    /// # Arguments
    /// - `&Rgba32FImage` - Linear straight-alpha image.
    ///
    /// # Returns
    /// `Result<Vec<u8>, String>` - SVG UTF-8 bytes or an error.
    pub fn encode_svg(image: &Rgba32FImage) -> Result<Vec<u8>, String> {
        encode_svg_document(image)
    }

    /// Encode a linear image as FITS with explicit sample precision and preserved custom header keywords.
    ///
    /// # Arguments
    /// - `&Rgba32FImage` - Linear straight-alpha image.
    /// - `ExportBitDepth` - Requested FITS storage precision (`Bits8`, `Bits16`, or `Float32`).
    /// - `&BTreeMap<String, String>` - Additional FITS header keywords to preserve.
    ///
    /// # Returns
    /// `Result<Vec<u8>, String>` - Encoded FITS bytes or an error.
    pub fn encode_fits_with_headers(
        image: &Rgba32FImage,
        bit_depth: ExportBitDepth,
        headers: &BTreeMap<String, String>,
    ) -> Result<Vec<u8>, String> {
        encode_fits_with_options(image, bit_depth, headers)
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
        if ext == EXT_PSD || ext == EXT_PSB || bytes.starts_with(PSD_SIGNATURE) {
            return extract_psd_icc_profile(bytes);
        }
        if [EXT_AVIF, EXT_HEIC, EXT_HEIF].contains(&ext.as_str()) || is_isobmff_image(bytes) {
            return inspect_isobmff_detailed(bytes)
                .ok()
                .and_then(|(_, icc, _, _): IsobmffDetailed| icc);
        }
        let fmt: ImageFormat = ImageFormat::from_extension(&ext)?;
        let mut decoder: Box<dyn ImageDecoder> = Box::new(
            ImageReader::with_format(Cursor::new(bytes), fmt)
                .into_decoder()
                .ok()?,
        );
        decoder.icc_profile().ok().flatten()
    }

    /// Extract the highest-resolution embedded JPEG preview from a RAW/TIFF/NEF/CR2/ARW/DNG/RAF file.
    ///
    /// # Arguments
    /// - `&[u8]` - Complete RAW file bytes.
    ///
    /// # Returns
    /// `Result<Vec<u8>, String>` - Raw embedded JPEG bytes or an error if none exists.
    pub fn extract_raw_thumbnail(bytes: &[u8]) -> Result<Vec<u8>, String> {
        extract_raw_thumbnail_bytes(bytes)
    }

    /// Extract and decode the best-fitting embedded RAW preview JPEG to oriented linear RGBA32F.
    ///
    /// # Arguments
    /// - `&[u8]` - Complete RAW file bytes.
    /// - `u32` - Minimum preferred long edge in pixels (`0` selects the highest-resolution preview).
    ///
    /// # Returns
    /// `Result<Rgba32FImage, String>` - Oriented linear RGBA32F preview or an error.
    pub fn decode_raw_thumbnail(bytes: &[u8], max_edge: u32) -> Result<Rgba32FImage, String> {
        decode_raw_thumbnail_image(bytes, max_edge)
    }

    /// Extract an embedded Adobe XMP RDF/XML packet from PNG, JPEG, TIFF/RAW, or PSD/PSB bytes.
    ///
    /// # Arguments
    /// - `&[u8]` - Encoded image file bytes.
    ///
    /// # Returns
    /// `Option<String>` - Embedded XMP XML text when present.
    pub fn extract_xmp(bytes: &[u8]) -> Option<String> {
        extract_xmp_packet(bytes)
    }

    /// Inspect an ICC v2/v4 profile returning description, white point, CIE 1931 xy primaries, and gamma.
    ///
    /// # Arguments
    /// - `&[u8]` - Raw ICC profile bytes.
    ///
    /// # Returns
    /// `Result<IccProfileInfo, String>` - Parsed profile diagnostics or a validation error.
    pub fn inspect_icc_profile(bytes: &[u8]) -> Result<IccProfileInfo, String> {
        inspect_icc_profile(bytes)
    }

    /// Encode a linear RGBA32F image as a spec-compliant 16-bit Linear Adobe DNG 1.4 file.
    ///
    /// # Arguments
    /// - `&Rgba32FImage` - Linear RGBA32F image in Linear sRGB working space.
    /// - `&DngEncodeOptions` - Camera calibration, orientation, EXIF, and XMP configuration.
    ///
    /// # Returns
    /// `Result<Vec<u8>, String>` - Complete DNG 1.4 bytes or a validation error.
    pub fn encode_dng(image: &Rgba32FImage, options: &DngEncodeOptions) -> Result<Vec<u8>, String> {
        encode_dng_linear16(image, options)
    }

    /// Encode one or more linear RGBA32F images into a multi-page TIFF 6.0 file in parallel.
    ///
    /// # Arguments
    /// - `&[Rgba32FImage]` - Ordered page images (each page may have independent dimensions).
    /// - `ExportBitDepth` - Sample precision (`Bits8`, `Bits16`, or `Float32`).
    /// - `TiffCompression` - Strip compression (`Uncompressed`, `PackBits`, or `Deflate`).
    ///
    /// # Returns
    /// `Result<Vec<u8>, String>` - Complete multi-page TIFF bytes or a descriptive error.
    pub fn encode_tiff_multipage(
        pages: &[Rgba32FImage],
        bit_depth: ExportBitDepth,
        compression: TiffCompression,
    ) -> Result<Vec<u8>, String> {
        encode_tiff_pages_fast(pages, bit_depth, compression, None, None)
    }

    /// Encode a linear RGBA32F image as a print-ready GCR CMYK 8-bit or 16-bit TIFF 6.0 file.
    ///
    /// # Arguments
    /// - `&Rgba32FImage` - Validated linear RGBA32F image.
    /// - `ExportBitDepth` - Target CMYK precision (`Bits8` or `Bits16`).
    /// - `TiffCompression` - Strip compression (`Uncompressed`, `PackBits`, or `Deflate`).
    ///
    /// # Returns
    /// `Result<Vec<u8>, String>` - Complete CMYK TIFF 6.0 bytes or a descriptive error.
    pub fn encode_cmyk_tiff(
        image: &Rgba32FImage,
        bit_depth: ExportBitDepth,
        compression: TiffCompression,
    ) -> Result<Vec<u8>, String> {
        encode_cmyk_tiff_fast(image, bit_depth, compression)
    }

    /// Decode all pages of a classic multi-page TIFF file into ordered linear RGBA32F images.
    ///
    /// # Arguments
    /// - `&[u8]` - Complete TIFF file bytes.
    ///
    /// # Returns
    /// `Result<Vec<Rgba32FImage>, String>` - Decoded page images in IFD order or an error.
    pub fn decode_tiff_multipage(bytes: &[u8]) -> Result<Vec<Rgba32FImage>, String> {
        decode_tiff_multipage_bytes(bytes)
    }

    /// Inspect a BigTIFF (`version = 43`) header and IFD chain with zero pixel allocation.
    ///
    /// # Arguments
    /// - `&[u8]` - BigTIFF byte slice.
    ///
    /// # Returns
    /// `Result<BigTiffInfo, String>` - Streaming BigTIFF summary or a validation error.
    pub fn inspect_bigtiff(bytes: &[u8]) -> Result<BigTiffInfo, String> {
        inspect_bigtiff_bytes(bytes)
    }

    /// Inspect an AVIF, HEIC, or HEIF ISOBMFF container without decoding compressed pixel bitstreams.
    ///
    /// # Arguments
    /// - `&[u8]` - Complete ISOBMFF container bytes.
    ///
    /// # Returns
    /// `Result<IsobmffInfo, String>` - Parsed ISOBMFF box metadata or a validation error.
    pub fn inspect_isobmff(bytes: &[u8]) -> Result<IsobmffInfo, String> {
        inspect_isobmff_bytes(bytes)
    }
}
