use super::*;

/// Decode a RAW source through the optional native decoder.
///
/// # Arguments
/// - `&rawsource::RawSource` - Opened native RAW source.
/// - `&decoders::RawDecodeParams` - Decoder configuration.
///
/// # Returns
/// - `Result<RawImage, RawlerError>` - Decoded native frame or decoder error.
fn decode_raw_source(
    source: &rawsource::RawSource,
    params: &decoders::RawDecodeParams,
) -> Result<RawImage, RawlerError> {
    rawler::decode(source, params)
}

/// Run a fallible RAW operation while converting panic payloads to errors.
///
/// # Arguments
/// - `F` - RAW operation to execute.
/// - `&str` - Message used when the payload has no readable text.
///
/// # Returns
/// - `Result<T, String>` - Operation result or readable panic text.
fn raw_catch<T, F>(operation: F, fallback: &str) -> Result<T, String>
where
    F: FnOnce() -> T,
{
    catch_unwind(AssertUnwindSafe(operation)).map_err(|payload: Box<dyn Any + Send>| {
        payload
            .downcast_ref::<String>()
            .cloned()
            .or_else(|| {
                payload
                    .downcast_ref::<&str>()
                    .map(|value: &&str| (*value).to_string())
            })
            .unwrap_or_else(|| fallback.to_string())
    })
}

/// Convert developed RGB samples into oriented straight-alpha RGBA in parallel.
///
/// # Arguments
///
/// - `u32` - Source width.
/// - `u32` - Source height.
/// - `(bool, bool, bool)` - Transpose, horizontal flip, and vertical flip flags.
/// - `&[T]` - Developed samples in source row-major order.
/// - `F` - Validates one sample and converts it to straight RGBA.
///
/// # Returns
///
/// - `Result<Rgba32FImage, String>` - Oriented linear RGBA image or an error.
fn developed_rgba<T, F>(
    width: u32,
    height: u32,
    flips: (bool, bool, bool),
    pixels: &[T],
    convert: F,
) -> Result<Rgba32FImage, String>
where
    T: Sync,
    F: Fn(&T) -> Option<[f32; 4]> + Sync,
{
    let pixel_count: usize = (width as usize)
        .checked_mul(height as usize)
        .ok_or_else(|| RAW_ERROR_SIZE.to_string())?;
    if pixels.len() != pixel_count {
        return Err(RAW_ERROR_SIZE.to_string());
    }
    let sample_count: usize = pixel_count
        .checked_mul(4)
        .ok_or_else(|| RAW_ERROR_SIZE.to_string())?;
    let (output_width, output_height): (u32, u32) = if flips.0 {
        (height, width)
    } else {
        (width, height)
    };
    let mut rgba: Vec<f32> = vec![0.0; sample_count];
    let invalid: AtomicBool = AtomicBool::new(false);
    if flips == (false, false, false) {
        rgba.par_chunks_exact_mut(4)
            .zip(pixels.par_iter())
            .with_min_len(8192)
            .for_each(|(dst, sample): (&mut [f32], &T)| match convert(sample) {
                Some(pixel) => dst.copy_from_slice(&pixel),
                None => invalid.store(true, Ordering::Relaxed),
            });
    } else {
        let (transpose, horizontal, vertical): (bool, bool, bool) = flips;
        let src_w: usize = width as usize;
        let src_h: usize = height as usize;
        let out_w: usize = output_width as usize;
        rgba.par_chunks_exact_mut(out_w * 4).enumerate().for_each(
            |(dst_y, row): (usize, &mut [f32])| {
                for (dst_x, dst_px) in row.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                    let (fx, fy): (usize, usize) = if transpose {
                        (dst_y, dst_x)
                    } else {
                        (dst_x, dst_y)
                    };
                    let sx: usize = if horizontal { src_w - 1 - fx } else { fx };
                    let sy: usize = if vertical { src_h - 1 - fy } else { fy };
                    match convert(&pixels[sy * src_w + sx]) {
                        Some(pixel) => *dst_px = pixel,
                        None => invalid.store(true, Ordering::Relaxed),
                    }
                }
            },
        );
    }
    if invalid.load(Ordering::Relaxed) {
        return Err(RAW_ERROR_DEVELOP.to_string());
    }
    ImageBuffer::from_raw(output_width, output_height, rgba)
        .ok_or_else(|| RAW_ERROR_SIZE.to_string())
}

/// Convert a rawler rendered image into oriented straight-alpha RGBA32F.
///
/// # Arguments
///
/// - `RenderedImage` - Rendered linear rawler pixels.
/// - `decoders::Orientation` - Orientation declared by the RAW file.
///
/// # Returns
///
/// - `Result<Rgba32FImage, String>` - Linear RGBA image or an error.
fn rendered_to_rgba(
    rendered: RenderedImage,
    orientation: decoders::Orientation,
) -> Result<Rgba32FImage, String> {
    let flips: (bool, bool, bool) = orientation.to_flips();
    let width: u32 = u32::try_from(rendered.width).map_err(|_| RAW_ERROR_SIZE.to_string())?;
    let height: u32 = u32::try_from(rendered.height).map_err(|_| RAW_ERROR_SIZE.to_string())?;
    validate_dimensions(width, height)?;
    match rendered.channels {
        1 => developed_rgba(width, height, flips, &rendered.data, |value: &f32| {
            value.is_finite().then_some([*value, *value, *value, 1.0])
        }),
        3 => {
            let triplets: &[[f32; 3]] = rendered.data.as_chunks::<3>().0;
            developed_rgba(width, height, flips, triplets, |pixel: &[f32; 3]| {
                pixel
                    .iter()
                    .all(|value: &f32| value.is_finite())
                    .then_some([pixel[0], pixel[1], pixel[2], 1.0])
            })
        }
        _ => Err(RAW_ERROR_COLOR.to_string()),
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
    decode_raw_configured(bytes, &RawDevelopOptions::default())
}

/// Attempt single-pass L1/L2 strip-fused Bayer `u16` development matching rawler color calibration.
///
/// # Arguments
/// - `&RawImage` - Decoded native RAW image.
/// - `decoders::Orientation` - Target output orientation.
/// - `&RawDevelopOptions` - RAW development options.
/// - `bool` - True when half-size 2x2 superpixel preview is requested.
///
/// # Returns
/// `Option<Result<Rgba32FImage, String>>` - `None` when the image requires rawler's general renderer.
fn try_develop_fused_bayer(
    raw: &RawImage,
    orient: decoders::Orientation,
    options: &RawDevelopOptions,
    half_size: bool,
) -> Option<Result<Rgba32FImage, String>> {
    if raw.cpp != 1 {
        return None;
    }
    let demosaic_alg: DemosaicAlgorithm = options.get_demosaic();
    let eligible_alg: bool = half_size || demosaic_alg == DemosaicAlgorithm::Auto;
    if !eligible_alg || options.get_highlight_mode() != RawHighlightMode::Clip {
        return None;
    }
    if raw.linearization_table.is_some()
        || raw.opcode_list(OpcodeStage::List1).is_some()
        || raw.opcode_list(OpcodeStage::List2).is_some()
        || raw.opcode_list(OpcodeStage::List3).is_some()
    {
        return None;
    }
    if !raw.blacklevel.delta_h.is_empty()
        || !raw.blacklevel.delta_v.is_empty()
        || raw.blacklevel.cpp != 1
        || raw.blacklevel.width > 2
        || raw.blacklevel.height > 2
    {
        return None;
    }
    if raw.camera.best_quality_scale_factors() != (1.0, 1.0) {
        return None;
    }
    let samples: &[u16] = match &raw.data {
        RawImageData::Integer(data) => data.as_slice(),
        RawImageData::Float(_) => return None,
    };
    let cfa: &CFAConfig = match &raw.photometric {
        RawPhotometricInterpretation::Cfa(cfg) => cfg,
        _ => return None,
    };
    if cfa.layout != CFALayout::Rectangular
        || cfa.cfa.width != 2
        || cfa.cfa.height != 2
        || !cfa.cfa.is_rgb()
    {
        return None;
    }
    let lookup: [usize; 256] = cfa.colors.plane_lookup_table();
    let tile: [usize; 4] = [
        lookup[cfa.cfa.color_at(0, 0)],
        lookup[cfa.cfa.color_at(0, 1)],
        lookup[cfa.cfa.color_at(1, 0)],
        lookup[cfa.cfa.color_at(1, 1)],
    ];
    if tile.iter().any(|&c: &usize| c > 2) {
        return None;
    }
    let full_rect: Rect = Rect::new(Point::zero(), Dim2::new(raw.width, raw.height));
    let active: Rect = raw.active_area.unwrap_or(full_rect);
    let crop: Rect = raw.crop_area.or(raw.active_area).unwrap_or(full_rect);
    let crop_in_active: bool = crop.p.x >= active.p.x
        && crop.p.y >= active.p.y
        && crop.p.x + crop.d.w <= active.p.x + active.d.w
        && crop.p.y + crop.d.h <= active.p.y + active.d.h;
    let crop_invalid: bool = !crop_in_active || crop.d.w < 4;
    if crop_invalid || crop.d.h < 4 {
        return None;
    }
    if raw.whitelevel.0.is_empty() {
        return None;
    }
    let max_black: f32 = raw.blacklevel.max_level(0, active);
    let range: f32 = raw.whitelevel.0[0] as f32 - max_black;
    if !range.is_finite() || range <= 0.0 {
        return None;
    }
    let black_2x2: [[f32; 2]; 2] = [
        [
            raw.blacklevel.level(0, 0, 0, active),
            raw.blacklevel.level(0, 1, 0, active),
        ],
        [
            raw.blacklevel.level(1, 0, 0, active),
            raw.blacklevel.level(1, 1, 0, active),
        ],
    ];
    let raw_wb: Option<[f32; 3]> = if options.get_white_balance() == RawWhiteBalance::AsShot {
        if raw.wb_coeffs[..3]
            .iter()
            .all(|c: &f32| c.is_finite() && *c > 0.0)
        {
            Some([raw.wb_coeffs[0], raw.wb_coeffs[1], raw.wb_coeffs[2]])
        } else {
            raw.best_calibration_slot()
                .and_then(|slot: CalibrationSlot<'_>| d65_white_balance::<3>(&slot))
        }
    } else {
        None
    };
    let (wb_norm, clip_limit): ([f32; 3], f32) = match raw_wb {
        Some(coeffs) => {
            let smallest: f32 = coeffs[0].min(coeffs[1]).min(coeffs[2]);
            (
                [
                    coeffs[0] / smallest,
                    coeffs[1] / smallest,
                    coeffs[2] / smallest,
                ],
                1.0,
            )
        }
        None => ([1.0, 1.0, 1.0], f32::INFINITY),
    };
    let scale_2x2: [[f32; 2]; 2] = [
        [wb_norm[tile[0]] / range, wb_norm[tile[1]] / range],
        [wb_norm[tile[2]] / range, wb_norm[tile[3]] / range],
    ];
    let slots: Vec<CalibrationSlot<'_>> = raw
        .as_shot_camera_profile_index()
        .map(|index: usize| raw.calibration_slots(index))
        .unwrap_or_default();
    let cam2rgb: [[f32; 3]; 3] = camera_to_output(
        &slots,
        raw.analog_balance.as_deref(),
        &wb_norm,
        OutputSpace::Srgb,
    )
    .0;
    if !cam2rgb.iter().flatten().all(|v: &f32| v.is_finite()) {
        return None;
    }
    let flips: (bool, bool, bool) = orient.to_flips();
    let params: FusedBayerParams = FusedBayerParams {
        full_w: raw.width,
        full_h: raw.height,
        active_x: active.p.x,
        active_y: active.p.y,
        active_w: active.d.w,
        active_h: active.d.h,
        crop_x: crop.p.x,
        crop_y: crop.p.y,
        crop_w: crop.d.w,
        crop_h: crop.d.h,
        tile,
        black_2x2,
        scale_2x2,
        clip_limit,
        cam2rgb,
        flips,
        hot_pixel: options.get_hot_pixel_suppression(),
    };
    if half_size && !params.hot_pixel {
        let img: Rgba32FImage = match demosaic_bayer_half_size_fused_u16_to_rgba(samples, &params) {
            Some(img) => img,
            None => return Some(Err(RAW_ERROR_SIZE.to_string())),
        };
        return Some(Ok(img));
    }
    if half_size {
        return None;
    }
    let img: Rgba32FImage = match demosaic_bayer_fused_u16_to_rgba(samples, &params) {
        Some(img) => img,
        None => return Some(Err(RAW_ERROR_SIZE.to_string())),
    };
    Some(Ok(img))
}

/// Decode and develop a native RAW image applying full rawler 0.9.0 demosaic, highlight, and half-size overrides.
///
/// # Arguments
/// - `&[u8]` - Encoded RAW bytes.
/// - `&RawDevelopOptions` - RAW development parameters.
///
/// # Returns
/// `Result<Vec<Rgba32FImage>, String>` - Developed linear frame or an error.
pub(crate) fn decode_raw_configured(
    bytes: &[u8],
    options: &RawDevelopOptions,
) -> Result<Vec<Rgba32FImage>, String> {
    validate_input(bytes)?;
    let use_orient: bool = options.get_use_camera_orientation();
    let white_balance: RawWhiteBalance = options.get_white_balance();
    let highlight_mode: RawHighlightMode = options.get_highlight_mode();
    let demosaic_alg: DemosaicAlgorithm = options.get_demosaic();
    let half_size: bool = options.get_half_size() || demosaic_alg == DemosaicAlgorithm::HalfSize;
    let hot_pixel: bool = options.get_hot_pixel_suppression();
    let mut image: Rgba32FImage = raw_catch(
        || -> Result<Rgba32FImage, String> {
            let source: rawsource::RawSource = rawsource::RawSource::new_from_slice(bytes);
            let mut raw: RawImage =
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
            let samples: usize = match &raw.data {
                RawImageData::Integer(data) => data.len(),
                RawImageData::Float(data) => data.len(),
            };
            if samples != expected {
                return Err(RAW_ERROR_SIZE.to_string());
            }
            let orient: decoders::Orientation = if use_orient {
                raw.orientation.unwrap_or(decoders::Orientation::Normal)
            } else {
                decoders::Orientation::Normal
            };
            if let Some(fused_res) = try_develop_fused_bayer(&raw, orient, options, half_size) {
                return fused_res;
            }
            if hot_pixel && raw.cpp == 1 {
                let is_bayer: bool = matches!(
                    &raw.photometric,
                    RawPhotometricInterpretation::Cfa(cfg)
                        if cfg.layout == CFALayout::Rectangular
                            && cfg.cfa.width == 2
                            && cfg.cfa.height == 2
                );
                if is_bayer {
                    let full_rect: Rect =
                        Rect::new(Point::zero(), Dim2::new(raw.width, raw.height));
                    let active: Rect = raw.active_area.unwrap_or(full_rect);
                    let max_b: f32 = raw.blacklevel.max_level(0, active);
                    let white_v: f32 = raw.whitelevel.0.first().copied().unwrap_or(65_535) as f32;
                    let range: f32 = (white_v - max_b).max(1.0);
                    let rw: usize = raw.width;
                    let rh: usize = raw.height;
                    match &mut raw.data {
                        RawImageData::Integer(buf) => {
                            suppress_bayer_hot_pixels_u16_in_place(buf, rw, rh, range);
                        }
                        RawImageData::Float(buf) => {
                            suppress_bayer_hot_pixels_in_place(buf, rw, rh);
                        }
                    }
                }
            }
            let mut steps: Vec<imgop::develop::ProcessingStep> = vec![
                imgop::develop::ProcessingStep::Rescale,
                imgop::develop::ProcessingStep::Demosaic,
                imgop::develop::ProcessingStep::FujiRotate,
                imgop::develop::ProcessingStep::CropActiveArea,
            ];
            if white_balance == RawWhiteBalance::AsShot {
                steps.push(imgop::develop::ProcessingStep::WhiteBalance);
            }
            steps.push(imgop::develop::ProcessingStep::Calibrate);
            steps.push(imgop::develop::ProcessingStep::CropDefault);
            let mut develop: imgop::develop::RawDevelop =
                imgop::develop::RawDevelop::new_with(&steps);
            develop.highlights = match highlight_mode {
                RawHighlightMode::Clip => HighlightMode::Clip,
                RawHighlightMode::Blend
                | RawHighlightMode::Reconstruct
                | RawHighlightMode::Compress => HighlightMode::Compress,
            };
            develop.bayer_demosaic = match demosaic_alg {
                DemosaicAlgorithm::Auto | DemosaicAlgorithm::Ppg | DemosaicAlgorithm::HalfSize => {
                    BayerDemosaic::Ppg
                }
                DemosaicAlgorithm::Ahd => BayerDemosaic::Ahd,
                DemosaicAlgorithm::Vng => BayerDemosaic::Vng,
                DemosaicAlgorithm::Rcd => BayerDemosaic::Rcd,
                DemosaicAlgorithm::Bilinear => BayerDemosaic::Bilinear,
            };
            develop.xtrans_demosaic = match demosaic_alg {
                DemosaicAlgorithm::Vng => XTransDemosaic::Vng,
                _ => XTransDemosaic::Markesteijn,
            };
            let demosaic_quality: DemosaicQuality = if half_size {
                DemosaicQuality::Preview
            } else {
                DemosaicQuality::Quality
            };
            let render_opts: RenderOptions = RenderOptions {
                demosaic: demosaic_quality,
                extended_range: highlight_mode != RawHighlightMode::Clip,
                ..develop.render_options()
            };
            let rendered: RenderedImage = imgop::render::render(raw, &render_opts)
                .map_err(|error: RawlerError| format!("{RAW_ERROR_DEVELOP}: {error}"))?;
            rendered_to_rgba(rendered, orient)
        },
        RAW_ERROR_PANIC,
    )
    .unwrap_or_else(|message: String| Err(format!("{RAW_ERROR_DEVELOP}: {message}")))?;
    let modified: bool = apply_raw_develop_options(&mut image, options)?;
    if modified {
        validate_image(&image)?;
    }
    Ok(vec![image])
}
