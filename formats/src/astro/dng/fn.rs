use super::*;

/// Applies user RAW development controls (WB, exposure, highlights, color space, denoise).
///
/// # Arguments
/// - `&mut Rgba32FImage` - Developed linear image in Linear sRGB working space.
/// - `&RawDevelopOptions` - Requested RAW development adjustments.
///
/// # Returns
/// `Result<bool, String>` - Whether the image was modified, or an invalid-options error.
pub(crate) fn apply_raw_develop_options(
    image: &mut Rgba32FImage,
    options: &RawDevelopOptions,
) -> Result<bool, String> {
    let ev: f32 = options.get_exposure_ev();
    if !ev.is_finite() || !(-5.0..=5.0).contains(&ev) {
        return Err(DNG_ERROR_OPTIONS.to_string());
    }
    let denoise: f32 = options.get_denoise_strength();
    if !denoise.is_finite() || !(0.0..=1.0).contains(&denoise) {
        return Err(DNG_ERROR_OPTIONS.to_string());
    }
    let wb_mode: RawWhiteBalance = options.get_white_balance();
    let hl_mode: RawHighlightMode = options.get_highlight_mode();
    let target_space: WorkingColorSpace = options.get_output_space();
    if wb_mode == RawWhiteBalance::AsShot
        && ev == 0.0
        && hl_mode == RawHighlightMode::Clip
        && target_space == WorkingColorSpace::LinearSrgb
        && denoise == 0.0
    {
        return Ok(false);
    }
    let wb_gain: [f32; 3] = compute_wb_gain(image, wb_mode)?;
    let exposure_scale: f32 = 2.0_f32.powf(ev);
    image
        .as_mut()
        .as_chunks_mut::<4>()
        .0
        .par_iter_mut()
        .with_min_len(4096)
        .for_each(|px: &mut [f32; 4]| {
            if px[3] <= 0.0 {
                return;
            }
            let raw_r: f32 = px[0] * wb_gain[0];
            let raw_g: f32 = px[1] * wb_gain[1];
            let raw_b: f32 = px[2] * wb_gain[2];
            let recovered: [f32; 3] = match hl_mode {
                RawHighlightMode::Clip => [raw_r, raw_g, raw_b],
                RawHighlightMode::Blend => recover_highlight_blend([raw_r, raw_g, raw_b]),
                RawHighlightMode::Reconstruct => {
                    recover_highlight_reconstruct([raw_r, raw_g, raw_b])
                }
                RawHighlightMode::Compress => recover_highlight_compress([raw_r, raw_g, raw_b]),
            };
            let scaled: [f32; 3] = [
                recovered[0] * exposure_scale,
                recovered[1] * exposure_scale,
                recovered[2] * exposure_scale,
            ];
            let mapped: [f32; 3] = target_space.from_linear_srgb(scaled);
            px[0] = mapped[0];
            px[1] = mapped[1];
            px[2] = mapped[2];
        });
    if denoise > 0.0 {
        mild_chroma_denoise(image, denoise);
    }
    Ok(true)
}

/// Decodes uncompressed or Lossless-JPEG stripped/tiled TIFF-EP / DNG in pure Rust across all platforms.
///
/// # Arguments
/// - `&[u8]` - Encoded DNG file bytes.
/// - `&RawDevelopOptions` - RAW development parameters.
///
/// # Returns
/// `Result<Rgba32FImage, String>` - Developed linear RGBA32F image or an error.
pub(crate) fn decode_dng_pure(
    bytes: &[u8],
    options: &RawDevelopOptions,
) -> Result<Rgba32FImage, String> {
    if bytes.len() < 16 {
        return Err(DNG_ERROR_HEADER.to_string());
    }
    let little: bool = if &bytes[..2] == TIFF_LITTLE {
        true
    } else if &bytes[..2] == TIFF_BIG {
        false
    } else {
        return Err(DNG_ERROR_HEADER.to_string());
    };
    let magic: u16 = read_u16_e(bytes, 2, little)?;
    if magic != 42 {
        return Err(DNG_ERROR_HEADER.to_string());
    }
    let root_ifd: usize = read_u32_e(bytes, 4, little)? as usize;
    let root_tags: BTreeMap<u16, (u16, u32, usize)> = parse_ifd_raw(bytes, root_ifd, little)?;
    let mut img_tags: BTreeMap<u16, (u16, u32, usize)> = root_tags.clone();
    if let Some(sub_offsets) = read_u32_list(bytes, &root_tags, DNG_TAG_SUBIFD, little) {
        for sub_off in sub_offsets {
            if let Ok(sub_tags) = parse_ifd_raw(bytes, sub_off as usize, little) {
                let photo: u32 =
                    read_u32_first(bytes, &sub_tags, DNG_TAG_PHOTOMETRIC, little).unwrap_or(0);
                if photo == DNG_PHOTO_CFA || photo == DNG_PHOTO_RGB || photo == DNG_PHOTO_LINEAR_RAW
                {
                    img_tags = sub_tags;
                    break;
                }
            }
        }
    }
    let full_width: u32 = read_u32_first(bytes, &img_tags, DNG_TAG_WIDTH, little)
        .ok_or_else(|| DNG_ERROR_LAYOUT.to_string())?;
    let full_height: u32 = read_u32_first(bytes, &img_tags, DNG_TAG_HEIGHT, little)
        .ok_or_else(|| DNG_ERROR_LAYOUT.to_string())?;
    validate_dimensions(full_width, full_height)?;
    let compression: u32 = read_u32_first(bytes, &img_tags, DNG_TAG_COMPRESSION, little)
        .unwrap_or(DNG_COMPRESSION_NONE);
    if compression != DNG_COMPRESSION_NONE && compression != DNG_COMPRESSION_JPEG {
        return Err(DNG_ERROR_COMPRESSION.to_string());
    }
    let bits: u32 = read_u32_first(bytes, &img_tags, DNG_TAG_BITS, little).unwrap_or(16);
    if bits != 8 && bits != 12 && bits != 14 && bits != 16 {
        return Err(DNG_ERROR_LAYOUT.to_string());
    }
    let photometric: u32 =
        read_u32_first(bytes, &img_tags, DNG_TAG_PHOTOMETRIC, little).unwrap_or(DNG_PHOTO_CFA);
    let spp: u32 = read_u32_first(bytes, &img_tags, DNG_TAG_SAMPLES_PER_PIXEL, little).unwrap_or(1);
    let raw_samples: Vec<u16> = read_dng_samples(
        bytes,
        &img_tags,
        (full_width, full_height),
        spp,
        bits,
        compression,
        little,
    )?;
    let lin_table: Option<Vec<u16>> =
        read_u16_list(bytes, &img_tags, DNG_TAG_LINEARIZATION_TABLE, little)
            .or_else(|| read_u16_list(bytes, &root_tags, DNG_TAG_LINEARIZATION_TABLE, little));
    let black: f32 = read_f32_first(bytes, &img_tags, DNG_TAG_BLACK_LEVEL, little)
        .or_else(|| read_f32_first(bytes, &root_tags, DNG_TAG_BLACK_LEVEL, little))
        .unwrap_or(0.0);
    let default_white: f32 = ((1_u32 << bits) - 1) as f32;
    let white: f32 = read_f32_first(bytes, &img_tags, DNG_TAG_WHITE_LEVEL, little)
        .or_else(|| read_f32_first(bytes, &root_tags, DNG_TAG_WHITE_LEVEL, little))
        .unwrap_or(default_white);
    let scale: f32 = (white - black).max(1.0);
    let neutral: [f32; 3] = read_as_shot_neutral(bytes, &root_tags, little)
        .or_else(|| read_as_shot_neutral(bytes, &img_tags, little))
        .unwrap_or([1.0, 1.0, 1.0]);
    let color_matrix: Option<[[f32; 3]; 3]> =
        resolve_dng_color_matrix(bytes, &root_tags, &img_tags, neutral, little, options);
    let (crop_top, crop_left, crop_bottom, crop_right): (u32, u32, u32, u32) = parse_active_area(
        bytes,
        &img_tags,
        &root_tags,
        full_width,
        full_height,
        little,
    );
    let width: u32 = crop_right - crop_left;
    let height: u32 = crop_bottom - crop_top;
    validate_dimensions(width, height)?;
    let pixels: usize = width as usize * height as usize;
    let lin_slice: Option<&[u16]> = lin_table.as_deref();
    let mut image: Rgba32FImage = if photometric == DNG_PHOTO_CFA && spp == 1 {
        let mut mono: Vec<f32> = Vec::with_capacity(pixels);
        let fw: usize = full_width as usize;
        for y in crop_top as usize..crop_bottom as usize {
            let row_off: usize = y * fw;
            for x in crop_left as usize..crop_right as usize {
                mono.push(linearize_dng_sample(
                    raw_samples[row_off + x],
                    lin_slice,
                    black,
                    scale,
                ));
            }
        }
        let mut img: Rgba32FImage = if let Some(xtrans) =
            parse_cfa_xtrans(bytes, &img_tags, little, crop_left, crop_top)
        {
            let full_x: Rgba32FImage = demosaic_xtrans_rows(&mono, width, height, &xtrans)
                .ok_or_else(|| DNG_ERROR_LAYOUT.to_string())?;
            if options.get_half_size() || options.get_demosaic() == DemosaicAlgorithm::HalfSize {
                downsample_half_linear(&full_x)
            } else {
                full_x
            }
        } else {
            if options.get_hot_pixel_suppression() {
                suppress_bayer_hot_pixels_in_place(&mut mono, width as usize, height as usize);
            }
            let tile: [usize; 4] =
                parse_cfa_bayer_tile(bytes, &img_tags, crop_left, crop_top).unwrap_or([0, 1, 1, 2]);
            let alg: DemosaicAlgorithm = if options.get_half_size() {
                DemosaicAlgorithm::HalfSize
            } else {
                options.get_demosaic()
            };
            match alg {
                DemosaicAlgorithm::HalfSize => {
                    demosaic_bayer_half_size_rows(&mono, width, height, tile)
                }
                DemosaicAlgorithm::Bilinear => {
                    demosaic_bayer_bilinear_rows(&mono, width, height, tile)
                }
                _ => demosaic_bayer_mhc_rows(&mono, width, height, tile),
            }
            .ok_or_else(|| DNG_ERROR_LAYOUT.to_string())?
        };
        if options.get_highlight_mode() == RawHighlightMode::Reconstruct {
            reconstruct_sensor_highlights(&mut img);
        }
        apply_camera_color_calibration(&mut img, color_matrix, neutral, options);
        img
    } else if (photometric == DNG_PHOTO_RGB || photometric == DNG_PHOTO_LINEAR_RAW)
        && (spp == 1 || spp == 3 || spp == 4)
    {
        let fw: usize = full_width as usize;
        let channels: usize = spp as usize;
        let mut rgba: Vec<f32> = Vec::with_capacity(pixels * 4);
        for y in crop_top as usize..crop_bottom as usize {
            for x in crop_left as usize..crop_right as usize {
                let base: usize = (y * fw + x) * channels;
                if channels == 1 {
                    let v: f32 = linearize_dng_sample(raw_samples[base], lin_slice, black, scale);
                    rgba.extend_from_slice(&[v, v, v, 1.0]);
                } else {
                    let r: f32 = linearize_dng_sample(raw_samples[base], lin_slice, black, scale);
                    let g: f32 =
                        linearize_dng_sample(raw_samples[base + 1], lin_slice, black, scale);
                    let b: f32 =
                        linearize_dng_sample(raw_samples[base + 2], lin_slice, black, scale);
                    rgba.extend_from_slice(&[r, g, b, 1.0]);
                }
            }
        }
        let mut img: Rgba32FImage = Rgba32FImage::from_raw(width, height, rgba)
            .ok_or_else(|| DNG_ERROR_LAYOUT.to_string())?;
        if options.get_highlight_mode() == RawHighlightMode::Reconstruct {
            reconstruct_sensor_highlights(&mut img);
        }
        if channels >= 3 {
            apply_camera_color_calibration(&mut img, color_matrix, neutral, options);
        }
        if options.get_half_size() || options.get_demosaic() == DemosaicAlgorithm::HalfSize {
            img = downsample_half_linear(&img);
        }
        img
    } else {
        return Err(DNG_ERROR_LAYOUT.to_string());
    };
    if options.get_use_camera_orientation() {
        let orient: u32 = read_u32_first(bytes, &root_tags, DNG_TAG_ORIENTATION, little)
            .or_else(|| read_u32_first(bytes, &img_tags, DNG_TAG_ORIENTATION, little))
            .unwrap_or(1);
        image = apply_exif_orientation(image, orient);
    }
    let _: bool = apply_raw_develop_options(&mut image, options)?;
    validate_image(&image)?;
    Ok(image)
}

/// Apply optional DNG `LinearizationTable`, black subtraction, and white-level scaling to one sample.
///
/// # Arguments
/// - `u16` - Raw integer sensor code.
/// - `Option<&[u16]>` - Optional DNG linearization lookup table.
/// - `f32` - Black level offset.
/// - `f32` - Positive `(white - black)` normalization scale.
///
/// # Returns
/// `f32` - Non-negative linear normalized sensor sample.
fn linearize_dng_sample(raw_val: u16, lin_table: Option<&[u16]>, black: f32, scale: f32) -> f32 {
    let mapped: u16 = match lin_table {
        Some(tbl) if !tbl.is_empty() => tbl[usize::from(raw_val).min(tbl.len() - 1)],
        _ => raw_val,
    };
    ((f32::from(mapped) - black) / scale).max(0.0)
}

/// Apply either calibrated DNG ColorMatrix or AsShot white-balance gains in parallel.
///
/// # Arguments
/// - `&mut Rgba32FImage` - Sensor-linear RGBA image updated in place.
/// - `Option<[[f32; 3]; 3]>` - Optional camera-to-linear-sRGB 3x3 calibration matrix.
/// - `[f32; 3]` - DNG `AsShotNeutral` triplet.
/// - `&RawDevelopOptions` - Requested white balance policy.
fn apply_camera_color_calibration(
    image: &mut Rgba32FImage,
    color_matrix: Option<[[f32; 3]; 3]>,
    neutral: [f32; 3],
    options: &RawDevelopOptions,
) {
    if let Some(mat) = color_matrix {
        image
            .as_mut()
            .par_chunks_exact_mut(4)
            .with_min_len(4096)
            .for_each(|px: &mut [f32]| {
                let r: f32 = mat[0][0] * px[0] + mat[0][1] * px[1] + mat[0][2] * px[2];
                let g: f32 = mat[1][0] * px[0] + mat[1][1] * px[1] + mat[1][2] * px[2];
                let b: f32 = mat[2][0] * px[0] + mat[2][1] * px[1] + mat[2][2] * px[2];
                px[0] = r.max(0.0);
                px[1] = g.max(0.0);
                px[2] = b.max(0.0);
            });
        return;
    }
    if options.get_white_balance() == RawWhiteBalance::AsShot {
        let wb_cam: [f32; 3] = [
            if neutral[0] > 1.0e-5 {
                neutral[1] / neutral[0]
            } else {
                1.0
            },
            1.0,
            if neutral[2] > 1.0e-5 {
                neutral[1] / neutral[2]
            } else {
                1.0
            },
        ];
        if (wb_cam[0] - 1.0).abs() > 1.0e-6 || (wb_cam[2] - 1.0).abs() > 1.0e-6 {
            image
                .as_mut()
                .par_chunks_exact_mut(4)
                .with_min_len(4096)
                .for_each(|px: &mut [f32]| {
                    px[0] *= wb_cam[0];
                    px[1] *= wb_cam[1];
                    px[2] *= wb_cam[2];
                });
        }
    }
}

/// Downsample a linear RGBA32F image by 2x via 2x2 box averaging for half-size previews.
///
/// # Arguments
/// - `&Rgba32FImage` - Full-resolution linear image.
///
/// # Returns
/// `Rgba32FImage` - Half-resolution linear image.
fn downsample_half_linear(image: &Rgba32FImage) -> Rgba32FImage {
    let (w, h): (u32, u32) = image.dimensions();
    if w < 2 || h < 2 {
        return image.clone();
    }
    let out_w: usize = (w / 2) as usize;
    let out_h: usize = (h / 2) as usize;
    let src_w: usize = w as usize;
    let src: &[[f32; 4]] = image.as_raw().as_chunks::<4>().0;
    let mut out: Vec<f32> = vec![0.0; out_w * out_h * 4];
    out.par_chunks_exact_mut(out_w * 4)
        .enumerate()
        .for_each(|(oy, row): (usize, &mut [f32])| {
            let r0: &[[f32; 4]] = &src[(oy * 2) * src_w..(oy * 2 + 1) * src_w];
            let r1: &[[f32; 4]] = &src[(oy * 2 + 1) * src_w..(oy * 2 + 2) * src_w];
            for ox in 0..out_w {
                let sx: usize = ox * 2;
                let a: [f32; 4] = r0[sx];
                let b: [f32; 4] = r0[sx + 1];
                let c: [f32; 4] = r1[sx];
                let d: [f32; 4] = r1[sx + 1];
                let base: usize = ox * 4;
                row[base] = 0.25 * (a[0] + b[0] + c[0] + d[0]);
                row[base + 1] = 0.25 * (a[1] + b[1] + c[1] + d[1]);
                row[base + 2] = 0.25 * (a[2] + b[2] + c[2] + d[2]);
                row[base + 3] = 0.25 * (a[3] + b[3] + c[3] + d[3]);
            }
        });
    Rgba32FImage::from_raw(out_w as u32, out_h as u32, out).unwrap_or_else(|| image.clone())
}

/// Read all sensor integer samples from either tiled or stripped DNG layouts with optional Lossless JPEG SOF3 decompression.
///
/// # Arguments
/// - `&[u8]` - Complete DNG buffer.
/// - `&BTreeMap<u16, (u16, u32, usize)>` - Image IFD tags.
/// - `(u32, u32)` - Full sensor `(width, height)`.
/// - `u32` - Samples per pixel.
/// - `u32` - Bits per sample.
/// - `u32` - TIFF compression code (`1` uncompressed or `7` Lossless JPEG).
/// - `bool` - True for little-endian TIFF.
///
/// # Returns
/// `Result<Vec<u16>, String>` - Row-major interleaved integer sensor samples.
fn read_dng_samples(
    bytes: &[u8],
    img_tags: &BTreeMap<u16, (u16, u32, usize)>,
    dims: (u32, u32),
    spp: u32,
    bits: u32,
    compression: u32,
    little: bool,
) -> Result<Vec<u16>, String> {
    let (width, height): (u32, u32) = dims;
    let total_samples: usize = (width as usize)
        .checked_mul(height as usize)
        .and_then(|v: usize| v.checked_mul(spp as usize))
        .ok_or_else(|| DNG_ERROR_LAYOUT.to_string())?;
    if let (Some(tile_w), Some(tile_h), Some(tile_offsets), Some(tile_counts)) = (
        read_u32_first(bytes, img_tags, DNG_TAG_TILE_WIDTH, little),
        read_u32_first(bytes, img_tags, DNG_TAG_TILE_LENGTH, little),
        read_u32_list(bytes, img_tags, DNG_TAG_TILE_OFFSETS, little),
        read_u32_list(bytes, img_tags, DNG_TAG_TILE_COUNTS, little),
    ) {
        if tile_w == 0 || tile_h == 0 || tile_offsets.len() != tile_counts.len() {
            return Err(DNG_ERROR_LAYOUT.to_string());
        }
        let tiles_x: usize = width.div_ceil(tile_w) as usize;
        let tiles_y: usize = height.div_ceil(tile_h) as usize;
        let expected_tiles: usize = tiles_x
            .checked_mul(tiles_y)
            .ok_or_else(|| DNG_ERROR_LAYOUT.to_string())?;
        if tile_offsets.len() < expected_tiles {
            return Err(DNG_ERROR_LAYOUT.to_string());
        }
        let tile_samples_expected: usize = (tile_w as usize)
            .checked_mul(tile_h as usize)
            .and_then(|v: usize| v.checked_mul(spp as usize))
            .ok_or_else(|| DNG_ERROR_LAYOUT.to_string())?;
        let decoded_tiles: Result<Vec<Vec<u16>>, String> = (0..expected_tiles)
            .into_par_iter()
            .map(|tile_idx: usize| -> Result<Vec<u16>, String> {
                let start: usize = tile_offsets[tile_idx] as usize;
                let end: usize = start
                    .checked_add(tile_counts[tile_idx] as usize)
                    .ok_or_else(|| DNG_ERROR_LAYOUT.to_string())?;
                let slice: &[u8] = bytes
                    .get(start..end)
                    .ok_or_else(|| DNG_ERROR_LAYOUT.to_string())?;
                decode_dng_chunk(slice, tile_samples_expected, bits, compression, little)
            })
            .collect();
        let tiles: Vec<Vec<u16>> = decoded_tiles?;
        let mut out: Vec<u16> = vec![0; total_samples];
        let w: usize = width as usize;
        let h: usize = height as usize;
        let tw: usize = tile_w as usize;
        let th: usize = tile_h as usize;
        let ch: usize = spp as usize;
        for ty in 0..tiles_y {
            for tx in 0..tiles_x {
                let tile: &[u16] = &tiles[ty * tiles_x + tx];
                let y_start: usize = ty * th;
                let x_start: usize = tx * tw;
                let copy_h: usize = th.min(h - y_start);
                let copy_w: usize = tw.min(w - x_start);
                for ly in 0..copy_h {
                    let src_off: usize = ly * tw * ch;
                    let dst_off: usize = ((y_start + ly) * w + x_start) * ch;
                    let count: usize = copy_w * ch;
                    out[dst_off..dst_off + count].copy_from_slice(&tile[src_off..src_off + count]);
                }
            }
        }
        return Ok(out);
    }
    let offsets: Vec<u32> = read_u32_list(bytes, img_tags, DNG_TAG_STRIP_OFFSETS, little)
        .ok_or_else(|| DNG_ERROR_LAYOUT.to_string())?;
    let counts: Vec<u32> = read_u32_list(bytes, img_tags, DNG_TAG_STRIP_COUNTS, little)
        .ok_or_else(|| DNG_ERROR_LAYOUT.to_string())?;
    if offsets.is_empty() || offsets.len() != counts.len() {
        return Err(DNG_ERROR_LAYOUT.to_string());
    }
    if compression == DNG_COMPRESSION_JPEG {
        let mut out: Vec<u16> = Vec::with_capacity(total_samples);
        for (&off, &cnt) in offsets.iter().zip(counts.iter()) {
            let start: usize = off as usize;
            let end: usize = start
                .checked_add(cnt as usize)
                .ok_or_else(|| DNG_ERROR_LAYOUT.to_string())?;
            let slice: &[u8] = bytes
                .get(start..end)
                .ok_or_else(|| DNG_ERROR_LAYOUT.to_string())?;
            let frame: LjpegFrame = decode_ljpeg_sof3(slice)?;
            if frame.width == 0
                || frame.height == 0
                || frame.components == 0
                || frame.precision == 0
            {
                return Err(DNG_ERROR_LAYOUT.to_string());
            }
            out.extend_from_slice(&frame.samples);
        }
        if out.len() < total_samples {
            return Err(DNG_ERROR_LAYOUT.to_string());
        }
        out.truncate(total_samples);
        return Ok(out);
    }
    let mut raw_bytes: Vec<u8> = Vec::new();
    for (&off, &cnt) in offsets.iter().zip(counts.iter()) {
        let start: usize = off as usize;
        let end: usize = start
            .checked_add(cnt as usize)
            .ok_or_else(|| DNG_ERROR_LAYOUT.to_string())?;
        let slice: &[u8] = bytes
            .get(start..end)
            .ok_or_else(|| DNG_ERROR_LAYOUT.to_string())?;
        raw_bytes.extend_from_slice(slice);
    }
    decode_dng_chunk(&raw_bytes, total_samples, bits, compression, little)
}

/// Decode one uncompressed or Lossless-JPEG DNG tile or strip payload into `u16` samples.
///
/// # Arguments
/// - `&[u8]` - Compressed or raw byte slice.
/// - `usize` - Expected number of integer samples.
/// - `u32` - Declared `BitsPerSample`.
/// - `u32` - TIFF compression code.
/// - `bool` - True for little-endian TIFF.
///
/// # Returns
/// `Result<Vec<u16>, String>` - Decoded 16-bit integer samples.
fn decode_dng_chunk(
    slice: &[u8],
    expected_samples: usize,
    bits: u32,
    compression: u32,
    little: bool,
) -> Result<Vec<u16>, String> {
    if compression == DNG_COMPRESSION_JPEG {
        let frame: LjpegFrame = decode_ljpeg_sof3(slice)?;
        if frame.samples.len() < expected_samples {
            return Err(DNG_ERROR_LAYOUT.to_string());
        }
        return Ok(frame.samples[..expected_samples].to_vec());
    }
    if bits == 8 {
        if slice.len() < expected_samples {
            return Err(DNG_ERROR_LAYOUT.to_string());
        }
        return Ok(slice[..expected_samples]
            .iter()
            .map(|&b: &u8| u16::from(b))
            .collect());
    }
    let word_bytes: usize = expected_samples
        .checked_mul(2)
        .ok_or_else(|| DNG_ERROR_LAYOUT.to_string())?;
    if slice.len() >= word_bytes {
        let mut out: Vec<u16> = Vec::with_capacity(expected_samples);
        for chunk in slice[..word_bytes].as_chunks::<2>().0 {
            out.push(if little {
                u16::from_le_bytes(*chunk)
            } else {
                u16::from_be_bytes(*chunk)
            });
        }
        return Ok(out);
    }
    let packed_bytes: usize = (expected_samples * bits as usize).div_ceil(8);
    if (bits == 12 || bits == 14) && slice.len() >= packed_bytes {
        let mut out: Vec<u16> = Vec::with_capacity(expected_samples);
        let mut bit_buf: u64 = 0;
        let mut bit_cnt: u32 = 0;
        let mut idx: usize = 0;
        let mask: u64 = (1_u64 << bits) - 1;
        for _ in 0..expected_samples {
            while bit_cnt < bits && idx < slice.len() {
                bit_buf = (bit_buf << 8) | u64::from(slice[idx]);
                bit_cnt += 8;
                idx += 1;
            }
            if bit_cnt < bits {
                return Err(DNG_ERROR_LAYOUT.to_string());
            }
            bit_cnt -= bits;
            out.push(((bit_buf >> bit_cnt) & mask) as u16);
        }
        return Ok(out);
    }
    Err(DNG_ERROR_LAYOUT.to_string())
}

/// Resolve and invert DNG `ColorMatrix1`/`ColorMatrix2` into a camera-to-Linear-sRGB 3x3 matrix.
///
/// # Arguments
/// - `&[u8]` - Complete DNG bytes.
/// - `&BTreeMap<u16, (u16, u32, usize)>` - Root IFD tags.
/// - `&BTreeMap<u16, (u16, u32, usize)>` - Image IFD tags.
/// - `[f32; 3]` - DNG `AsShotNeutral` triplet.
/// - `bool` - True for little-endian TIFF.
/// - `&RawDevelopOptions` - Development options controlling As-Shot white balance.
///
/// # Returns
/// `Option<[[f32; 3]; 3]>` - Camera-to-Linear-sRGB matrix when valid DNG color matrices are present.
fn resolve_dng_color_matrix(
    bytes: &[u8],
    root_tags: &BTreeMap<u16, (u16, u32, usize)>,
    img_tags: &BTreeMap<u16, (u16, u32, usize)>,
    neutral: [f32; 3],
    little: bool,
    options: &RawDevelopOptions,
) -> Option<[[f32; 3]; 3]> {
    let cm1: Option<[[f32; 3]; 3]> =
        read_color_matrix(bytes, root_tags, DNG_TAG_COLOR_MATRIX_1, little)
            .or_else(|| read_color_matrix(bytes, img_tags, DNG_TAG_COLOR_MATRIX_1, little));
    let cm2: Option<[[f32; 3]; 3]> =
        read_color_matrix(bytes, root_tags, DNG_TAG_COLOR_MATRIX_2, little)
            .or_else(|| read_color_matrix(bytes, img_tags, DNG_TAG_COLOR_MATRIX_2, little));
    let xyz_to_cam: [[f32; 3]; 3] = match (cm1, cm2) {
        (Some(m1), Some(m2)) => {
            let t1: f32 = illuminant_kelvin(
                read_u32_first(bytes, root_tags, DNG_TAG_CALIBRATION_ILLUM_1, little)
                    .or_else(|| {
                        read_u32_first(bytes, img_tags, DNG_TAG_CALIBRATION_ILLUM_1, little)
                    })
                    .unwrap_or(17),
            );
            let t2: f32 = illuminant_kelvin(
                read_u32_first(bytes, root_tags, DNG_TAG_CALIBRATION_ILLUM_2, little)
                    .or_else(|| {
                        read_u32_first(bytes, img_tags, DNG_TAG_CALIBRATION_ILLUM_2, little)
                    })
                    .unwrap_or(21),
            );
            let target_k: f32 = match options.get_white_balance() {
                RawWhiteBalance::Tungsten => 3200.0,
                RawWhiteBalance::Daylight => 5500.0,
                RawWhiteBalance::Cloudy => 6500.0,
                RawWhiteBalance::Custom { kelvin, .. } => kelvin,
                _ => 5500.0,
            };
            let inv_t1: f32 = 1.0 / t1.max(1000.0);
            let inv_t2: f32 = 1.0 / t2.max(1000.0);
            let inv_target: f32 = 1.0 / target_k.max(1000.0);
            let span: f32 = inv_t2 - inv_t1;
            let alpha: f32 = if span.abs() > 1.0e-7 {
                ((inv_target - inv_t1) / span).clamp(0.0, 1.0)
            } else {
                0.5
            };
            let mut blended: [[f32; 3]; 3] = [[0.0; 3]; 3];
            for r in 0..3 {
                for c in 0..3 {
                    blended[r][c] = m1[r][c] * (1.0 - alpha) + m2[r][c] * alpha;
                }
            }
            blended
        }
        (Some(m1), None) => m1,
        (None, Some(m2)) => m2,
        (None, None) => return None,
    };
    let cam_to_xyz_d50: [[f32; 3]; 3] = invert_mat3(xyz_to_cam)?;
    let neutral_xyz: [f32; 3] = if options.get_white_balance() == RawWhiteBalance::AsShot {
        let xyz: [f32; 3] = dng_mat3_mul(cam_to_xyz_d50, neutral);
        if xyz[0] > 1.0e-4 && xyz[1] > 1.0e-4 && xyz[2] > 1.0e-4 {
            [xyz[0] / xyz[1], 1.0, xyz[2] / xyz[1]]
        } else {
            ICC_D50_XYZ
        }
    } else {
        ICC_D50_XYZ
    };
    let adapt: [[f32; 3]; 3] = ColorMath::bradford_adaptation_matrix(neutral_xyz, ICC_D65_XYZ);
    let mut cam_to_srgb: [[f32; 3]; 3] =
        dng_mat3_mul_mat3(ICC_XYZ_TO_SRGB, dng_mat3_mul_mat3(adapt, cam_to_xyz_d50));
    let ref_cam: [f32; 3] = if options.get_white_balance() == RawWhiteBalance::AsShot {
        neutral
    } else {
        [1.0, 1.0, 1.0]
    };
    let ref_out: [f32; 3] = dng_mat3_mul(cam_to_srgb, ref_cam);
    let ref_scale: f32 = if ref_out[1] > 1.0e-5 {
        ref_cam[1] / ref_out[1]
    } else {
        1.0
    };
    for row in &mut cam_to_srgb {
        for cell in row.iter_mut() {
            *cell *= ref_scale;
        }
    }
    if !cam_to_srgb.iter().flatten().all(|v: &f32| v.is_finite()) {
        return None;
    }
    Some(cam_to_srgb)
}

/// Map a DNG EXIF LightSource illuminant code to approximate Kelvin temperature.
///
/// # Arguments
/// - `u32` - EXIF LightSource tag value.
///
/// # Returns
/// `f32` - Approximate correlated color temperature in Kelvin.
fn illuminant_kelvin(code: u32) -> f32 {
    match code {
        17 => 2856.0,
        18 => 4874.0,
        19 => 6774.0,
        20 => 5500.0,
        21 => 6504.0,
        22 => 7500.0,
        23 => 5003.0,
        _ => 5500.0,
    }
}

/// Multiply a 3x3 matrix by a 3-vector.
///
/// # Arguments
/// - `[[f32; 3]; 3]` - Row-major 3x3 matrix.
/// - `[f32; 3]` - Input vector.
///
/// # Returns
/// `[f32; 3]` - Product vector.
fn dng_mat3_mul(m: [[f32; 3]; 3], v: [f32; 3]) -> [f32; 3] {
    [
        m[0][0] * v[0] + m[0][1] * v[1] + m[0][2] * v[2],
        m[1][0] * v[0] + m[1][1] * v[1] + m[1][2] * v[2],
        m[2][0] * v[0] + m[2][1] * v[1] + m[2][2] * v[2],
    ]
}

/// Multiply two 3x3 row-major matrices.
///
/// # Arguments
/// - `[[f32; 3]; 3]` - Left matrix.
/// - `[[f32; 3]; 3]` - Right matrix.
///
/// # Returns
/// `[[f32; 3]; 3]` - Matrix product.
fn dng_mat3_mul_mat3(a: [[f32; 3]; 3], b: [[f32; 3]; 3]) -> [[f32; 3]; 3] {
    let mut out: [[f32; 3]; 3] = [[0.0; 3]; 3];
    for r in 0..3 {
        for c in 0..3 {
            out[r][c] = a[r][0] * b[0][c] + a[r][1] * b[1][c] + a[r][2] * b[2][c];
        }
    }
    out
}

/// Invert a 3x3 matrix using double precision cofactors.
///
/// # Arguments
/// - `[[f32; 3]; 3]` - Input 3x3 matrix.
///
/// # Returns
/// `Option<[[f32; 3]; 3]>` - Inverse matrix if non-singular.
fn invert_mat3(m: [[f32; 3]; 3]) -> Option<[[f32; 3]; 3]> {
    let a: f64 = f64::from(m[0][0]);
    let b: f64 = f64::from(m[0][1]);
    let c: f64 = f64::from(m[0][2]);
    let d: f64 = f64::from(m[1][0]);
    let e: f64 = f64::from(m[1][1]);
    let f: f64 = f64::from(m[1][2]);
    let g: f64 = f64::from(m[2][0]);
    let h: f64 = f64::from(m[2][1]);
    let i: f64 = f64::from(m[2][2]);
    let c00: f64 = e * i - f * h;
    let c01: f64 = -(d * i - f * g);
    let c02: f64 = d * h - e * g;
    let det: f64 = a * c00 + b * c01 + c * c02;
    if det.abs() < 1.0e-10 || !det.is_finite() {
        return None;
    }
    let inv_det: f64 = 1.0 / det;
    Some([
        [
            (c00 * inv_det) as f32,
            (-(b * i - c * h) * inv_det) as f32,
            ((b * f - c * e) * inv_det) as f32,
        ],
        [
            (c01 * inv_det) as f32,
            ((a * i - c * g) * inv_det) as f32,
            (-(a * f - c * d) * inv_det) as f32,
        ],
        [
            (c02 * inv_det) as f32,
            (-(a * h - b * g) * inv_det) as f32,
            ((a * e - b * d) * inv_det) as f32,
        ],
    ])
}

/// Parse the DNG `ActiveArea` `[top, left, bottom, right]` tag clamped to full dimensions.
///
/// # Arguments
/// - `&[u8]` - Complete DNG bytes.
/// - `&BTreeMap<u16, (u16, u32, usize)>` - Image IFD tags.
/// - `&BTreeMap<u16, (u16, u32, usize)>` - Root IFD tags.
/// - `u32` - Full sensor width.
/// - `u32` - Full sensor height.
/// - `bool` - True for little-endian TIFF.
///
/// # Returns
/// `(u32, u32, u32, u32)` - Validated `(top, left, bottom, right)` active rectangle.
fn parse_active_area(
    bytes: &[u8],
    img_tags: &BTreeMap<u16, (u16, u32, usize)>,
    root_tags: &BTreeMap<u16, (u16, u32, usize)>,
    full_w: u32,
    full_h: u32,
    little: bool,
) -> (u32, u32, u32, u32) {
    let list: Option<Vec<u32>> = read_u32_list(bytes, img_tags, DNG_TAG_ACTIVE_AREA, little)
        .or_else(|| read_u32_list(bytes, root_tags, DNG_TAG_ACTIVE_AREA, little));
    if let Some(area) = list
        && area.len() >= 4
    {
        let top: u32 = area[0];
        let left: u32 = area[1];
        let bottom: u32 = area[2];
        let right: u32 = area[3];
        if top < bottom && left < right && bottom <= full_h && right <= full_w {
            return (top, left, bottom, right);
        }
    }
    (0, 0, full_h, full_w)
}

/// Computes RGB white-balance channel multipliers for the selected mode.
///
/// # Arguments
/// - `&Rgba32FImage` - Input linear image.
/// - `RawWhiteBalance` - Selected white balance policy.
///
/// # Returns
/// `Result<[f32; 3], String>` - Per-channel linear gains or validation error.
fn compute_wb_gain(image: &Rgba32FImage, wb: RawWhiteBalance) -> Result<[f32; 3], String> {
    match wb {
        RawWhiteBalance::AsShot => Ok([1.0, 1.0, 1.0]),
        RawWhiteBalance::Daylight => Ok(kelvin_tint_gains(5500.0, 0.0)),
        RawWhiteBalance::Cloudy => Ok(kelvin_tint_gains(6500.0, 0.0)),
        RawWhiteBalance::Tungsten => Ok(kelvin_tint_gains(3200.0, 0.0)),
        RawWhiteBalance::Custom { kelvin, tint } => {
            if !kelvin.is_finite()
                || !(2000.0..=15000.0).contains(&kelvin)
                || !tint.is_finite()
                || !(-1.0..=1.0).contains(&tint)
            {
                return Err(DNG_ERROR_OPTIONS.to_string());
            }
            Ok(kelvin_tint_gains(kelvin, tint))
        }
        RawWhiteBalance::Auto => {
            let mut sum: [f64; 3] = [0.0; 3];
            let mut count: f64 = 0.0;
            for px in image.as_raw().as_chunks::<4>().0 {
                if px[3] > 0.5 && px[0] > 0.005 && px[1] > 0.005 && px[2] > 0.005 {
                    let peak: f32 = px[0].max(px[1]).max(px[2]);
                    if peak < 0.95 {
                        sum[0] += f64::from(px[0]);
                        sum[1] += f64::from(px[1]);
                        sum[2] += f64::from(px[2]);
                        count += 1.0;
                    }
                }
            }
            if count < 4.0 || sum[1] <= 1.0e-6 {
                return Ok([1.0, 1.0, 1.0]);
            }
            let r_gain: f32 = (sum[1] / sum[0].max(1.0e-6)).clamp(0.25, 4.0) as f32;
            let b_gain: f32 = (sum[1] / sum[2].max(1.0e-6)).clamp(0.25, 4.0) as f32;
            Ok([r_gain, 1.0, b_gain])
        }
    }
}

/// Converts correlated Kelvin temperature and tint shift into linear RGB gains relative to D65.
///
/// # Arguments
/// - `f32` - Temperature in Kelvin.
/// - `f32` - Green-magenta tint in `-1..=1`.
///
/// # Returns
/// `[f32; 3]` - Normalized RGB gains with green fixed at 1.0.
fn kelvin_tint_gains(kelvin: f32, tint: f32) -> [f32; 3] {
    ColorMath::kelvin_tint_gains_bradford(kelvin, tint)
}

/// Reconstruct partially clipped sensor channels in pre-white-balance linear camera space.
///
/// # Arguments
/// - `&mut Rgba32FImage` - Sensor-linear RGBA image updated in place before white balance.
fn reconstruct_sensor_highlights(image: &mut Rgba32FImage) {
    let (width, height): (u32, u32) = image.dimensions();
    let w: usize = width as usize;
    let h: usize = height as usize;
    if w < 3 || h < 3 {
        return;
    }
    let src: Vec<f32> = image.as_raw().to_vec();
    let stride: usize = w * 4;
    image
        .as_mut()
        .par_chunks_mut(stride)
        .enumerate()
        .for_each(|(y, row): (usize, &mut [f32])| {
            for x in 0..w {
                let base: usize = x * 4;
                let r: f32 = row[base];
                let g: f32 = row[base + 1];
                let b: f32 = row[base + 2];
                let clip_r: bool = r >= 0.98;
                let clip_g: bool = g >= 0.98;
                let clip_b: bool = b >= 0.98;
                let clipped_count: u8 = u8::from(clip_r) + u8::from(clip_g) + u8::from(clip_b);
                if clipped_count == 0 || clipped_count == 3 {
                    continue;
                }
                let mut sum: [f32; 3] = [0.0; 3];
                let mut count: f32 = 0.0;
                for dy in y.saturating_sub(2)..=(y + 2).min(h - 1) {
                    for dx in x.saturating_sub(2)..=(x + 2).min(w - 1) {
                        let idx: usize = dy * stride + dx * 4;
                        if src[idx] < 0.96 && src[idx + 1] < 0.96 && src[idx + 2] < 0.96 {
                            sum[0] += src[idx];
                            sum[1] += src[idx + 1];
                            sum[2] += src[idx + 2];
                            count += 1.0;
                        }
                    }
                }
                let ref_rgb: [f32; 3] = if count >= 1.0 {
                    [sum[0] / count, sum[1] / count, sum[2] / count]
                } else {
                    [1.0, 1.0, 1.0]
                };
                let mut scale_sum: f32 = 0.0;
                let mut scale_cnt: f32 = 0.0;
                if !clip_r && ref_rgb[0] > 1.0e-4 {
                    scale_sum += r / ref_rgb[0];
                    scale_cnt += 1.0;
                }
                if !clip_g && ref_rgb[1] > 1.0e-4 {
                    scale_sum += g / ref_rgb[1];
                    scale_cnt += 1.0;
                }
                if !clip_b && ref_rgb[2] > 1.0e-4 {
                    scale_sum += b / ref_rgb[2];
                    scale_cnt += 1.0;
                }
                if scale_cnt > 0.0 {
                    let est: f32 = scale_sum / scale_cnt;
                    if clip_r {
                        row[base] = (ref_rgb[0] * est).max(r);
                    }
                    if clip_g {
                        row[base + 1] = (ref_rgb[1] * est).max(g);
                    }
                    if clip_b {
                        row[base + 2] = (ref_rgb[2] * est).max(b);
                    }
                }
            }
        });
}

/// Softly blends partially clipped highlights toward neutral luminance.
///
/// # Arguments
/// - `[f32; 3]` - Linear RGB channels.
///
/// # Returns
/// `[f32; 3]` - Highlight-blended RGB.
fn recover_highlight_blend(rgb: [f32; 3]) -> [f32; 3] {
    let peak: f32 = rgb[0].max(rgb[1]).max(rgb[2]);
    if peak <= 1.0 {
        return rgb;
    }
    let avg: f32 = (rgb[0] + rgb[1] + rgb[2]) / 3.0;
    let t: f32 = ((peak - 1.0) / 0.8).clamp(0.0, 1.0);
    [
        rgb[0] * (1.0 - t) + avg * t,
        rgb[1] * (1.0 - t) + avg * t,
        rgb[2] * (1.0 - t) + avg * t,
    ]
}

/// Reconstructs clipped highlight channels from unclipped channel ratios.
///
/// # Arguments
/// - `[f32; 3]` - Linear RGB channels.
///
/// # Returns
/// `[f32; 3]` - Highlight-reconstructed RGB.
fn recover_highlight_reconstruct(rgb: [f32; 3]) -> [f32; 3] {
    let peak: f32 = rgb[0].max(rgb[1]).max(rgb[2]);
    if peak <= 1.0 {
        return rgb;
    }
    let min_c: f32 = rgb[0].min(rgb[1]).min(rgb[2]).max(0.0);
    let luma: f32 = 0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2];
    let target_luma: f32 = luma.max(min_c * 1.15);
    let scale: f32 = if luma > 1.0e-5 {
        (target_luma / luma).min(2.0)
    } else {
        1.0
    };
    let t: f32 = ((peak - 1.0) / 1.5).clamp(0.0, 0.75);
    [
        (rgb[0] * scale) * (1.0 - t) + target_luma * t,
        (rgb[1] * scale) * (1.0 - t) + target_luma * t,
        (rgb[2] * scale) * (1.0 - t) + target_luma * t,
    ]
}

/// Smoothly roll off one scalar linear highlight sample above the compression knee.
///
/// # Arguments
/// - `f32` - Linear channel intensity.
///
/// # Returns
/// `f32` - Soft-compressed intensity asymptotically approaching `1.0`.
fn compress_highlight_scalar(value: f32) -> f32 {
    if value <= DNG_HIGHLIGHT_KNEE {
        value
    } else {
        let range: f32 = 1.0 - DNG_HIGHLIGHT_KNEE;
        let excess: f32 = value - DNG_HIGHLIGHT_KNEE;
        DNG_HIGHLIGHT_KNEE + range * excess / (range + excess)
    }
}

/// Apply hue-preserving smooth shoulder compression to linear values above the highlight knee.
///
/// # Arguments
/// - `[f32; 3]` - Linear RGB channels.
///
/// # Returns
/// `[f32; 3]` - Smoothly compressed RGB preserving channel hue order.
fn recover_highlight_compress(rgb: [f32; 3]) -> [f32; 3] {
    let peak: f32 = rgb[0].max(rgb[1]).max(rgb[2]);
    if peak <= DNG_HIGHLIGHT_KNEE {
        return rgb;
    }
    let min_c: f32 = rgb[0].min(rgb[1]).min(rgb[2]);
    let mapped_max: f32 = compress_highlight_scalar(peak);
    let mapped_min: f32 = compress_highlight_scalar(min_c);
    let span: f32 = peak - min_c;
    if span <= 1.0e-6 {
        return [mapped_max, mapped_max, mapped_max];
    }
    let scale: f32 = (mapped_max - mapped_min) / span;
    [
        mapped_min + (rgb[0] - min_c) * scale,
        mapped_min + (rgb[1] - min_c) * scale,
        mapped_min + (rgb[2] - min_c) * scale,
    ]
}

/// Applies mild edge-preserving OKLab chroma smoothing to suppress raw color noise.
///
/// # Arguments
/// - `&mut Rgba32FImage` - Image modified in place.
/// - `f32` - Strength in `0..=1`.
fn mild_chroma_denoise(image: &mut Rgba32FImage, strength: f32) {
    let (width, height): (u32, u32) = image.dimensions();
    if width < 3 || height < 3 {
        return;
    }
    let w: usize = width as usize;
    let h: usize = height as usize;
    let src: Vec<[f32; 3]> = image
        .as_raw()
        .as_chunks::<4>()
        .0
        .par_iter()
        .map(|p: &[f32; 4]| {
            ColorMath::linear_to_oklab([p[0].max(0.0), p[1].max(0.0), p[2].max(0.0)])
        })
        .collect();
    let stride: usize = w * 4;
    image
        .as_mut()
        .par_chunks_mut(stride)
        .enumerate()
        .for_each(|(y, row): (usize, &mut [f32])| {
            let y0: usize = y.saturating_sub(1);
            let y1: usize = (y + 1).min(h - 1);
            for x in 0..w {
                let c: [f32; 3] = src[y * w + x];
                let x0: usize = x.saturating_sub(1);
                let x1: usize = (x + 1).min(w - 1);
                let mut sum_a: f32 = 0.0;
                let mut sum_b: f32 = 0.0;
                let mut w_sum: f32 = 0.0;
                for sy in y0..=y1 {
                    for sx in x0..=x1 {
                        let n: [f32; 3] = src[sy * w + sx];
                        let dl: f32 = (n[0] - c[0]).abs();
                        let weight: f32 = (-dl * dl / 0.01).exp();
                        sum_a += n[1] * weight;
                        sum_b += n[2] * weight;
                        w_sum += weight;
                    }
                }
                if w_sum > 0.0 {
                    let na: f32 = c[1] * (1.0 - strength) + (sum_a / w_sum) * strength;
                    let nb: f32 = c[2] * (1.0 - strength) + (sum_b / w_sum) * strength;
                    let rgb: [f32; 3] = ColorMath::oklab_to_linear([c[0], na, nb]);
                    row[x * 4] = rgb[0].max(0.0);
                    row[x * 4 + 1] = rgb[1].max(0.0);
                    row[x * 4 + 2] = rgb[2].max(0.0);
                }
            }
        });
}

/// Applies an EXIF orientation tag (1..=8) to a decoded RGBA32F image.
///
/// # Arguments
/// - `Rgba32FImage` - Source image.
/// - `u32` - EXIF orientation value.
///
/// # Returns
/// `Rgba32FImage` - Oriented image.
pub(crate) fn apply_exif_orientation(image: Rgba32FImage, orientation: u32) -> Rgba32FImage {
    match orientation {
        2 => imageops::flip_horizontal(&image),
        3 => imageops::rotate180(&image),
        4 => imageops::flip_vertical(&image),
        5 => imageops::flip_horizontal(&imageops::rotate90(&image)),
        6 => imageops::rotate90(&image),
        7 => imageops::flip_horizontal(&imageops::rotate270(&image)),
        8 => imageops::rotate270(&image),
        _ => image,
    }
}

/// Reads a big- or little-endian u16 from a byte slice.
///
/// # Arguments
/// - `&[u8]` - Source bytes.
/// - `usize` - Byte offset.
/// - `bool` - True for little-endian.
///
/// # Returns
/// `Result<u16, String>` - Decoded integer or header error.
fn read_u16_e(bytes: &[u8], offset: usize, little: bool) -> Result<u16, String> {
    let raw: [u8; 2] = bytes
        .get(offset..offset + 2)
        .ok_or_else(|| DNG_ERROR_HEADER.to_string())?
        .try_into()
        .map_err(|_| DNG_ERROR_HEADER.to_string())?;
    Ok(if little {
        u16::from_le_bytes(raw)
    } else {
        u16::from_be_bytes(raw)
    })
}

/// Reads a big- or little-endian u32 from a byte slice.
///
/// # Arguments
/// - `&[u8]` - Source bytes.
/// - `usize` - Byte offset.
/// - `bool` - True for little-endian.
///
/// # Returns
/// `Result<u32, String>` - Decoded integer or header error.
fn read_u32_e(bytes: &[u8], offset: usize, little: bool) -> Result<u32, String> {
    let raw: [u8; 4] = bytes
        .get(offset..offset + 4)
        .ok_or_else(|| DNG_ERROR_HEADER.to_string())?
        .try_into()
        .map_err(|_| DNG_ERROR_HEADER.to_string())?;
    Ok(if little {
        u32::from_le_bytes(raw)
    } else {
        u32::from_be_bytes(raw)
    })
}

/// Reads a big- or little-endian signed i32 from a byte slice.
///
/// # Arguments
/// - `&[u8]` - Source bytes.
/// - `usize` - Byte offset.
/// - `bool` - True for little-endian.
///
/// # Returns
/// `Result<i32, String>` - Decoded signed integer or header error.
fn read_i32_e(bytes: &[u8], offset: usize, little: bool) -> Result<i32, String> {
    read_u32_e(bytes, offset, little).map(|v: u32| v as i32)
}

/// Parses one TIFF IFD into a map of `tag -> (field_type, count, value_or_offset_pos)`.
///
/// # Arguments
/// - `&[u8]` - Complete TIFF/DNG buffer.
/// - `usize` - IFD byte offset.
/// - `bool` - True for little-endian.
///
/// # Returns
/// `Result<BTreeMap<u16, (u16, u32, usize)>, String>` - Parsed IFD entries.
fn parse_ifd_raw(
    bytes: &[u8],
    offset: usize,
    little: bool,
) -> Result<BTreeMap<u16, (u16, u32, usize)>, String> {
    let count: usize = usize::from(read_u16_e(bytes, offset, little)?).min(512);
    let mut map: BTreeMap<u16, (u16, u32, usize)> = BTreeMap::new();
    for i in 0..count {
        let entry: usize = offset + 2 + i * 12;
        if entry + 12 > bytes.len() {
            break;
        }
        let tag: u16 = read_u16_e(bytes, entry, little)?;
        let ftype: u16 = read_u16_e(bytes, entry + 2, little)?;
        let fcount: u32 = read_u32_e(bytes, entry + 4, little)?;
        map.insert(tag, (ftype, fcount, entry + 8));
    }
    Ok(map)
}

/// Resolves the starting byte offset of a TIFF tag's payload.
///
/// # Arguments
/// - `&[u8]` - Complete buffer.
/// - `u16` - TIFF field type.
/// - `u32` - Element count.
/// - `usize` - Offset of the inline 4-byte value/offset slot.
/// - `bool` - True for little-endian.
///
/// # Returns
/// `Option<usize>` - Payload byte offset.
fn tag_data_offset(
    bytes: &[u8],
    ftype: u16,
    count: u32,
    value_pos: usize,
    little: bool,
) -> Option<usize> {
    let elem_size: usize = match ftype {
        1 | 2 | 7 => 1,
        3 => 2,
        4 | 13 => 4,
        5 | 10 => 8,
        _ => return None,
    };
    let total: usize = elem_size.checked_mul(count as usize)?;
    if total <= 4 {
        Some(value_pos)
    } else {
        read_u32_e(bytes, value_pos, little)
            .ok()
            .map(|v: u32| v as usize)
    }
}

/// Reads the first integer value of a BYTE, SHORT or LONG TIFF tag.
///
/// # Arguments
/// - `&[u8]` - Complete buffer.
/// - `&BTreeMap<u16, (u16, u32, usize)>` - Parsed IFD map.
/// - `u16` - Tag identifier.
/// - `bool` - True for little-endian.
///
/// # Returns
/// `Option<u32>` - First integer value if present.
fn read_u32_first(
    bytes: &[u8],
    tags: &BTreeMap<u16, (u16, u32, usize)>,
    tag: u16,
    little: bool,
) -> Option<u32> {
    let &(ftype, count, pos): &(u16, u32, usize) = tags.get(&tag)?;
    if count == 0 {
        return None;
    }
    let off: usize = tag_data_offset(bytes, ftype, count, pos, little)?;
    match ftype {
        1 => bytes.get(off).map(|&b: &u8| u32::from(b)),
        3 => read_u16_e(bytes, off, little).ok().map(u32::from),
        4 | 13 => read_u32_e(bytes, off, little).ok(),
        _ => None,
    }
}

/// Reads a vector of SHORT or LONG integer values for a TIFF tag.
///
/// # Arguments
/// - `&[u8]` - Complete buffer.
/// - `&BTreeMap<u16, (u16, u32, usize)>` - Parsed IFD map.
/// - `u16` - Tag identifier.
/// - `bool` - True for little-endian.
///
/// # Returns
/// `Option<Vec<u32>>` - Decoded values if present.
fn read_u32_list(
    bytes: &[u8],
    tags: &BTreeMap<u16, (u16, u32, usize)>,
    tag: u16,
    little: bool,
) -> Option<Vec<u32>> {
    let &(ftype, count, pos): &(u16, u32, usize) = tags.get(&tag)?;
    let off: usize = tag_data_offset(bytes, ftype, count, pos, little)?;
    let mut out: Vec<u32> = Vec::with_capacity(count as usize);
    for i in 0..count as usize {
        let val: u32 = match ftype {
            3 => u32::from(read_u16_e(bytes, off + i * 2, little).ok()?),
            4 | 13 => read_u32_e(bytes, off + i * 4, little).ok()?,
            _ => return None,
        };
        out.push(val);
    }
    Some(out)
}

/// Reads a vector of SHORT (`u16`) values for a TIFF tag such as `LinearizationTable`.
///
/// # Arguments
/// - `&[u8]` - Complete buffer.
/// - `&BTreeMap<u16, (u16, u32, usize)>` - Parsed IFD map.
/// - `u16` - Tag identifier.
/// - `bool` - True for little-endian.
///
/// # Returns
/// `Option<Vec<u16>>` - Decoded table entries if present.
fn read_u16_list(
    bytes: &[u8],
    tags: &BTreeMap<u16, (u16, u32, usize)>,
    tag: u16,
    little: bool,
) -> Option<Vec<u16>> {
    let &(ftype, count, pos): &(u16, u32, usize) = tags.get(&tag)?;
    if ftype != 3 || count == 0 || count > 65_536 {
        return None;
    }
    let off: usize = tag_data_offset(bytes, ftype, count, pos, little)?;
    let mut out: Vec<u16> = Vec::with_capacity(count as usize);
    for i in 0..count as usize {
        out.push(read_u16_e(bytes, off + i * 2, little).ok()?);
    }
    Some(out)
}

/// Reads the first numeric value of a SHORT, LONG or RATIONAL tag as f32.
///
/// # Arguments
/// - `&[u8]` - Complete buffer.
/// - `&BTreeMap<u16, (u16, u32, usize)>` - Parsed IFD map.
/// - `u16` - Tag identifier.
/// - `bool` - True for little-endian.
///
/// # Returns
/// `Option<f32>` - First numeric value.
fn read_f32_first(
    bytes: &[u8],
    tags: &BTreeMap<u16, (u16, u32, usize)>,
    tag: u16,
    little: bool,
) -> Option<f32> {
    let &(ftype, count, pos): &(u16, u32, usize) = tags.get(&tag)?;
    if count == 0 {
        return None;
    }
    let off: usize = tag_data_offset(bytes, ftype, count, pos, little)?;
    match ftype {
        3 => Some(f32::from(read_u16_e(bytes, off, little).ok()?)),
        4 => Some(read_u32_e(bytes, off, little).ok()? as f32),
        5 => {
            let num: u32 = read_u32_e(bytes, off, little).ok()?;
            let den: u32 = read_u32_e(bytes, off + 4, little).ok()?;
            if den == 0 {
                None
            } else {
                Some(num as f32 / den as f32)
            }
        }
        _ => None,
    }
}

/// Reads a 9-element DNG `ColorMatrix` tag (`SRATIONAL` or `RATIONAL`) as a 3x3 matrix.
///
/// # Arguments
/// - `&[u8]` - Complete buffer.
/// - `&BTreeMap<u16, (u16, u32, usize)>` - Parsed IFD map.
/// - `u16` - Matrix tag identifier (`0xC621` or `0xC622`).
/// - `bool` - True for little-endian.
///
/// # Returns
/// `Option<[[f32; 3]; 3]>` - Row-major 3x3 color matrix when valid.
fn read_color_matrix(
    bytes: &[u8],
    tags: &BTreeMap<u16, (u16, u32, usize)>,
    tag: u16,
    little: bool,
) -> Option<[[f32; 3]; 3]> {
    let &(ftype, count, pos): &(u16, u32, usize) = tags.get(&tag)?;
    if (ftype != 5 && ftype != 10) || count < 9 {
        return None;
    }
    let off: usize = tag_data_offset(bytes, ftype, count, pos, little)?;
    let mut vals: [f32; 9] = [0.0; 9];
    for (i, slot) in vals.iter_mut().enumerate() {
        let v: f32 = if ftype == 10 {
            let num: i32 = read_i32_e(bytes, off + i * 8, little).ok()?;
            let den: i32 = read_i32_e(bytes, off + i * 8 + 4, little).ok()?;
            if den == 0 {
                return None;
            }
            num as f32 / den as f32
        } else {
            let num: u32 = read_u32_e(bytes, off + i * 8, little).ok()?;
            let den: u32 = read_u32_e(bytes, off + i * 8 + 4, little).ok()?;
            if den == 0 {
                return None;
            }
            num as f32 / den as f32
        };
        if !v.is_finite() {
            return None;
        }
        *slot = v;
    }
    Some([
        [vals[0], vals[1], vals[2]],
        [vals[3], vals[4], vals[5]],
        [vals[6], vals[7], vals[8]],
    ])
}

/// Reads the 3-element DNG `AsShotNeutral` rational triplet.
///
/// # Arguments
/// - `&[u8]` - Complete buffer.
/// - `&BTreeMap<u16, (u16, u32, usize)>` - Parsed IFD map.
/// - `bool` - True for little-endian.
///
/// # Returns
/// `Option<[f32; 3]>` - Neutral RGB multipliers.
fn read_as_shot_neutral(
    bytes: &[u8],
    tags: &BTreeMap<u16, (u16, u32, usize)>,
    little: bool,
) -> Option<[f32; 3]> {
    let &(ftype, count, pos): &(u16, u32, usize) = tags.get(&DNG_TAG_AS_SHOT_NEUTRAL)?;
    if ftype != 5 || count < 3 {
        return None;
    }
    let off: usize = tag_data_offset(bytes, ftype, count, pos, little)?;
    let mut out: [f32; 3] = [1.0; 3];
    for (i, slot) in out.iter_mut().enumerate() {
        let num: u32 = read_u32_e(bytes, off + i * 8, little).ok()?;
        let den: u32 = read_u32_e(bytes, off + i * 8 + 4, little).ok()?;
        if den == 0 {
            return None;
        }
        *slot = num as f32 / den as f32;
    }
    Some(out)
}

/// Maps the 4-byte TIFF-EP `CFAPattern` tag to a phase-shifted 2x2 Bayer tile.
///
/// # Arguments
/// - `&[u8]` - Complete buffer.
/// - `&BTreeMap<u16, (u16, u32, usize)>` - Parsed IFD map.
/// - `u32` - Active-area left crop offset.
/// - `u32` - Active-area top crop offset.
///
/// # Returns
/// `Option<[usize; 4]>` - Shifted 2x2 Bayer channel tile (`0=R, 1=G, 2=B`).
fn parse_cfa_bayer_tile(
    bytes: &[u8],
    tags: &BTreeMap<u16, (u16, u32, usize)>,
    crop_left: u32,
    crop_top: u32,
) -> Option<[usize; 4]> {
    let &(_ftype, count, pos): &(u16, u32, usize) = tags.get(&DNG_TAG_CFA_PATTERN)?;
    if count != 4 {
        return None;
    }
    let pat: &[u8] = bytes.get(pos..pos + 4)?;
    if pat.iter().any(|&c: &u8| c > 2) {
        return None;
    }
    let dx: usize = (crop_left % 2) as usize;
    let dy: usize = (crop_top % 2) as usize;
    Some([
        usize::from(pat[(dy % 2) * 2 + (dx % 2)]),
        usize::from(pat[(dy % 2) * 2 + ((dx + 1) % 2)]),
        usize::from(pat[((dy + 1) % 2) * 2 + (dx % 2)]),
        usize::from(pat[((dy + 1) % 2) * 2 + ((dx + 1) % 2)]),
    ])
}

/// Parse a 6x6 Fuji X-Trans `CFAPattern` tag with phase shift for `ActiveArea`.
///
/// # Arguments
/// - `&[u8]` - Complete buffer.
/// - `&BTreeMap<u16, (u16, u32, usize)>` - Parsed IFD map.
/// - `bool` - True for little-endian TIFF.
/// - `u32` - Active-area left crop offset.
/// - `u32` - Active-area top crop offset.
///
/// # Returns
/// `Option<[u8; 36]>` - Shifted 6x6 X-Trans pattern when present.
fn parse_cfa_xtrans(
    bytes: &[u8],
    tags: &BTreeMap<u16, (u16, u32, usize)>,
    little: bool,
    crop_left: u32,
    crop_top: u32,
) -> Option<[u8; 36]> {
    let dims: Vec<u32> = read_u32_list(bytes, tags, DNG_TAG_CFA_REPEAT_DIM, little)?;
    if dims.len() < 2 || dims[0] != 6 || dims[1] != 6 {
        return None;
    }
    let &(ftype, count, pos): &(u16, u32, usize) = tags.get(&DNG_TAG_CFA_PATTERN)?;
    if count != 36 {
        return None;
    }
    let off: usize = tag_data_offset(bytes, ftype, count, pos, little)?;
    let raw: &[u8] = bytes.get(off..off + 36)?;
    if raw.iter().any(|&c: &u8| c > 2) {
        return None;
    }
    let mut shifted: [u8; 36] = [0; 36];
    let dx: usize = (crop_left % 6) as usize;
    let dy: usize = (crop_top % 6) as usize;
    for r in 0..6 {
        for c in 0..6 {
            shifted[r * 6 + c] = raw[((r + dy) % 6) * 6 + ((c + dx) % 6)];
        }
    }
    Some(shifted)
}

/// Parse an EXIF exposure string such as `"1/250s"` or `"2.5s"` into positive seconds.
///
/// # Arguments
/// - `&str` - Human-readable exposure string.
///
/// # Returns
/// `Option<f64>` - Parsed positive duration in seconds when valid.
pub(crate) fn parse_exposure_seconds(text: &str) -> Option<f64> {
    let trimmed: &str = text.trim().trim_end_matches('s').trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Some((num_s, den_s)) = trimmed.split_once('/') {
        let num: f64 = num_s.trim().parse::<f64>().ok()?;
        let den: f64 = den_s.trim().parse::<f64>().ok()?;
        if num.is_finite() && den.is_finite() && num > 0.0 && den > 0.0 {
            return Some(num / den);
        }
        return None;
    }
    let val: f64 = trimmed.parse::<f64>().ok()?;
    if val.is_finite() && val > 0.0 {
        Some(val)
    } else {
        None
    }
}

/// Construct a null-terminated TIFF ASCII tag entry.
///
/// # Arguments
/// - `u16` - TIFF tag identifier.
/// - `&str` - UTF-8 text payload.
///
/// # Returns
/// `DngIfdEntry` - Ready-to-serialize ASCII IFD tag entry.
fn dng_ascii_entry(tag: u16, text: &str) -> DngIfdEntry {
    let mut payload: Vec<u8> = text.as_bytes().to_vec();
    payload.push(0);
    let count: u32 = payload.len() as u32;
    (tag, 2, count, payload)
}

/// Compute the serialized byte size of one little-endian TIFF IFD and its external payloads.
///
/// # Arguments
/// - `&[DngIfdEntry]` - Entries belonging to the IFD.
///
/// # Returns
/// `usize` - Total byte length (even-aligned) required by the IFD and external data.
fn measure_ifd_le(entries: &[DngIfdEntry]) -> usize {
    let mut total: usize = 2 + entries.len() * 12 + 4;
    for (_, _, _, payload) in entries {
        if payload.len() > 4 {
            total += payload.len() + (payload.len() & 1);
        }
    }
    total
}

/// Serialize one little-endian TIFF IFD and its external payloads at `base_offset`.
///
/// # Arguments
/// - `&mut [DngIfdEntry]` - Tag entries (sorted ascending by tag ID in place).
/// - `usize` - File byte offset where this IFD begins.
/// - `u32` - Next IFD offset (`0` for terminal IFD).
///
/// # Returns
/// `Result<Vec<u8>, String>` - Serialized IFD plus external payloads or an offset-overflow error.
fn serialize_ifd_le(
    entries: &mut [DngIfdEntry],
    base_offset: usize,
    next_ifd: u32,
) -> Result<Vec<u8>, String> {
    entries.sort_by_key(|entry: &DngIfdEntry| entry.0);
    let header_len: usize = 2 + entries.len() * 12 + 4;
    let total_len: usize = measure_ifd_le(entries);
    let mut out: Vec<u8> = Vec::with_capacity(total_len);
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    let mut ext_cursor: usize = base_offset
        .checked_add(header_len)
        .ok_or_else(|| DNG_ERROR_ENCODE.to_string())?;
    let mut ext_data: Vec<u8> = Vec::with_capacity(total_len.saturating_sub(header_len));
    for (tag, ftype, count, payload) in entries.iter() {
        out.extend_from_slice(&tag.to_le_bytes());
        out.extend_from_slice(&ftype.to_le_bytes());
        out.extend_from_slice(&count.to_le_bytes());
        if payload.len() <= 4 {
            let mut inline: [u8; 4] = [0; 4];
            inline[..payload.len()].copy_from_slice(payload);
            out.extend_from_slice(&inline);
        } else {
            let off_u32: u32 =
                u32::try_from(ext_cursor).map_err(|_| DNG_ERROR_ENCODE.to_string())?;
            out.extend_from_slice(&off_u32.to_le_bytes());
            ext_data.extend_from_slice(payload);
            let padded: usize = payload.len() + (payload.len() & 1);
            if payload.len() & 1 == 1 {
                ext_data.push(0);
            }
            ext_cursor = ext_cursor
                .checked_add(padded)
                .ok_or_else(|| DNG_ERROR_ENCODE.to_string())?;
        }
    }
    out.extend_from_slice(&next_ifd.to_le_bytes());
    out.extend_from_slice(&ext_data);
    Ok(out)
}

/// Convert positive seconds into a clean EXIF unsigned rational `(numerator, denominator)`.
///
/// # Arguments
/// - `f64` - Positive duration in seconds.
///
/// # Returns
/// `(u32, u32)` - Numerator and denominator for EXIF `ExposureTime`.
fn exposure_to_rational(sec: f64) -> (u32, u32) {
    if sec < 1.0 {
        let inv: f64 = (1.0 / sec).round();
        if (1.0..=1_000_000.0).contains(&inv) && ((1.0 / inv) - sec).abs() <= sec * 1.0e-3 {
            return (1, inv as u32);
        }
        let num: u32 = (sec * 1_000_000.0).round().clamp(1.0, u32::MAX as f64) as u32;
        return (num, 1_000_000);
    }
    let num: u32 = (sec * 1000.0).round().clamp(1.0, u32::MAX as f64) as u32;
    (num, 1000)
}

/// Encode a linear RGBA32F image as a spec-compliant 16-bit Linear Adobe DNG 1.4 TIFF-EP file.
///
/// # Arguments
/// - `&Rgba32FImage` - Linear RGBA32F image in Linear sRGB working space.
/// - `&DngEncodeOptions` - Camera calibration, orientation, EXIF, and XMP configuration.
///
/// # Returns
/// `Result<Vec<u8>, String>` - Complete DNG 1.4 byte stream or a validation error.
pub(crate) fn encode_dng_linear16(
    image: &Rgba32FImage,
    options: &DngEncodeOptions,
) -> Result<Vec<u8>, String> {
    validate_image(image)?;
    let orient: u16 = options.get_orientation();
    if !(1..=8).contains(&orient) {
        return Err(DNG_ERROR_ENCODE.to_string());
    }
    let base_ev: f32 = options.get_baseline_exposure();
    if !base_ev.is_finite() {
        return Err(DNG_ERROR_ENCODE.to_string());
    }
    let neutral: [f32; 3] = options.get_as_shot_neutral();
    if neutral.iter().any(|v: &f32| !v.is_finite() || *v <= 0.0) {
        return Err(DNG_ERROR_ENCODE.to_string());
    }
    let matrix: [[f32; 3]; 3] = options.get_color_matrix_1();
    if matrix.iter().flatten().any(|v: &f32| !v.is_finite()) {
        return Err(DNG_ERROR_ENCODE.to_string());
    }
    let width: u32 = image.width();
    let height: u32 = image.height();
    let rows_per_strip: u32 = DNG_STRIP_ROWS.min(height).max(1);
    let num_strips: usize = height.div_ceil(rows_per_strip) as usize;
    let row_bytes: usize = (width as usize)
        .checked_mul(6)
        .ok_or_else(|| DNG_ERROR_ENCODE.to_string())?;
    let total_pixel_bytes: usize = row_bytes
        .checked_mul(height as usize)
        .ok_or_else(|| DNG_ERROR_ENCODE.to_string())?;
    let mut pixel_bytes: Vec<u8> = vec![0; total_pixel_bytes];
    let src_pixels: &[[f32; 4]] = image.as_raw().as_chunks::<4>().0;
    pixel_bytes
        .par_chunks_exact_mut(row_bytes)
        .zip(src_pixels.par_chunks_exact(width as usize))
        .for_each(|(dst_row, src_row): (&mut [u8], &[[f32; 4]])| {
            for (dst_px, src_px) in dst_row
                .as_chunks_mut::<6>()
                .0
                .iter_mut()
                .zip(src_row.iter())
            {
                let r: [u8; 2] =
                    ((src_px[0].clamp(0.0, 1.0) * 65_535.0).round() as u16).to_le_bytes();
                let g: [u8; 2] =
                    ((src_px[1].clamp(0.0, 1.0) * 65_535.0).round() as u16).to_le_bytes();
                let b: [u8; 2] =
                    ((src_px[2].clamp(0.0, 1.0) * 65_535.0).round() as u16).to_le_bytes();
                dst_px[0] = r[0];
                dst_px[1] = r[1];
                dst_px[2] = g[0];
                dst_px[3] = g[1];
                dst_px[4] = b[0];
                dst_px[5] = b[1];
            }
        });
    let mut exif_entries: Vec<DngIfdEntry> = Vec::with_capacity(8);
    exif_entries.push((DNG_TAG_EXIF_VERSION, 7, 4, DNG_EXIF_VERSION.to_vec()));
    let exp_sec: f64 = options.get_exposure_sec();
    if exp_sec.is_finite() && exp_sec > 0.0 {
        let (num, den): (u32, u32) = exposure_to_rational(exp_sec);
        let mut buf: Vec<u8> = Vec::with_capacity(8);
        buf.extend_from_slice(&num.to_le_bytes());
        buf.extend_from_slice(&den.to_le_bytes());
        exif_entries.push((DNG_TAG_EXIF_EXPOSURE_TIME, 5, 1, buf));
    }
    let fnum: f32 = options.get_f_number();
    if fnum.is_finite() && fnum > 0.0 {
        let mut buf: Vec<u8> = Vec::with_capacity(8);
        buf.extend_from_slice(&((fnum * 100.0).round() as u32).to_le_bytes());
        buf.extend_from_slice(&100_u32.to_le_bytes());
        exif_entries.push((DNG_TAG_EXIF_FNUMBER, 5, 1, buf));
    }
    let iso: u32 = options.get_iso();
    if iso > 0 {
        let iso16: u16 = iso.min(u32::from(u16::MAX)) as u16;
        exif_entries.push((DNG_TAG_EXIF_ISO, 3, 1, iso16.to_le_bytes().to_vec()));
    }
    if !options.get_datetime().trim().is_empty() {
        exif_entries.push(dng_ascii_entry(
            DNG_TAG_EXIF_DATETIME_ORIG,
            options.get_datetime().trim(),
        ));
    }
    let fl_mm: f32 = options.get_focal_length_mm();
    if fl_mm.is_finite() && fl_mm > 0.0 {
        let mut buf: Vec<u8> = Vec::with_capacity(8);
        buf.extend_from_slice(&((fl_mm * 100.0).round() as u32).to_le_bytes());
        buf.extend_from_slice(&100_u32.to_le_bytes());
        exif_entries.push((DNG_TAG_EXIF_FOCAL_LENGTH, 5, 1, buf));
    }
    if !options.get_lens_model().trim().is_empty() {
        exif_entries.push(dng_ascii_entry(
            DNG_TAG_EXIF_LENS_MODEL,
            options.get_lens_model().trim(),
        ));
    }
    let make_text: &str = if options.get_camera_make().trim().is_empty() {
        DNG_DEFAULT_MAKE
    } else {
        options.get_camera_make().trim()
    };
    let model_text: &str = if options.get_camera_model().trim().is_empty() {
        DNG_DEFAULT_MODEL
    } else {
        options.get_camera_model().trim()
    };
    let unique_model: String = if model_text
        .to_ascii_lowercase()
        .starts_with(&make_text.to_ascii_lowercase())
    {
        model_text.to_string()
    } else {
        format!("{make_text} {model_text}")
    };
    let software_text: &str = if options.get_software().trim().is_empty() {
        DNG_DEFAULT_SOFTWARE
    } else {
        options.get_software().trim()
    };
    let mut strip_counts: Vec<u8> = Vec::with_capacity(num_strips * 4);
    let mut strip_rel_offsets: Vec<usize> = Vec::with_capacity(num_strips);
    let mut rel_pos: usize = 0;
    for s in 0..num_strips {
        let y0: u32 = s as u32 * rows_per_strip;
        let strip_h: usize = (height - y0).min(rows_per_strip) as usize;
        let byte_count: usize = strip_h * row_bytes;
        strip_rel_offsets.push(rel_pos);
        strip_counts.extend_from_slice(&(byte_count as u32).to_le_bytes());
        rel_pos += byte_count;
    }
    let mut bits_bytes: Vec<u8> = Vec::with_capacity(6);
    for _ in 0..3 {
        bits_bytes.extend_from_slice(&16_u16.to_le_bytes());
    }
    let mut black_bytes: Vec<u8> = Vec::with_capacity(6);
    for _ in 0..3 {
        black_bytes.extend_from_slice(&0_u16.to_le_bytes());
    }
    let mut white_bytes: Vec<u8> = Vec::with_capacity(12);
    for _ in 0..3 {
        white_bytes.extend_from_slice(&65_535_u32.to_le_bytes());
    }
    let mut crop_origin: Vec<u8> = Vec::with_capacity(8);
    crop_origin.extend_from_slice(&0_u32.to_le_bytes());
    crop_origin.extend_from_slice(&0_u32.to_le_bytes());
    let mut crop_size: Vec<u8> = Vec::with_capacity(8);
    crop_size.extend_from_slice(&width.to_le_bytes());
    crop_size.extend_from_slice(&height.to_le_bytes());
    let mut active_area: Vec<u8> = Vec::with_capacity(16);
    active_area.extend_from_slice(&0_u32.to_le_bytes());
    active_area.extend_from_slice(&0_u32.to_le_bytes());
    active_area.extend_from_slice(&height.to_le_bytes());
    active_area.extend_from_slice(&width.to_le_bytes());
    let mut cm1_bytes: Vec<u8> = Vec::with_capacity(72);
    for row in matrix {
        for cell in row {
            let num: i32 = (f64::from(cell) * 10_000.0).round() as i32;
            cm1_bytes.extend_from_slice(&num.to_le_bytes());
            cm1_bytes.extend_from_slice(&10_000_i32.to_le_bytes());
        }
    }
    let mut neutral_bytes: Vec<u8> = Vec::with_capacity(24);
    for v in neutral {
        let num: u32 = (f64::from(v) * 10_000.0)
            .round()
            .clamp(1.0, u32::MAX as f64) as u32;
        neutral_bytes.extend_from_slice(&num.to_le_bytes());
        neutral_bytes.extend_from_slice(&10_000_u32.to_le_bytes());
    }
    let mut base_ev_bytes: Vec<u8> = Vec::with_capacity(8);
    base_ev_bytes.extend_from_slice(&((f64::from(base_ev) * 1000.0).round() as i32).to_le_bytes());
    base_ev_bytes.extend_from_slice(&1000_i32.to_le_bytes());
    let mut root_entries: Vec<DngIfdEntry> = Vec::with_capacity(32);
    root_entries.push((DNG_TAG_NEW_SUBFILE_TYPE, 4, 1, 0_u32.to_le_bytes().to_vec()));
    root_entries.push((DNG_TAG_WIDTH, 4, 1, width.to_le_bytes().to_vec()));
    root_entries.push((DNG_TAG_HEIGHT, 4, 1, height.to_le_bytes().to_vec()));
    root_entries.push((DNG_TAG_BITS, 3, 3, bits_bytes));
    root_entries.push((DNG_TAG_COMPRESSION, 3, 1, 1_u16.to_le_bytes().to_vec()));
    root_entries.push((
        DNG_TAG_PHOTOMETRIC,
        3,
        1,
        (DNG_PHOTO_LINEAR_RAW as u16).to_le_bytes().to_vec(),
    ));
    root_entries.push(dng_ascii_entry(DNG_TAG_MAKE, make_text));
    root_entries.push(dng_ascii_entry(DNG_TAG_MODEL, model_text));
    root_entries.push((
        DNG_TAG_STRIP_OFFSETS,
        4,
        num_strips as u32,
        vec![0; num_strips * 4],
    ));
    root_entries.push((DNG_TAG_ORIENTATION, 3, 1, orient.to_le_bytes().to_vec()));
    root_entries.push((
        DNG_TAG_SAMPLES_PER_PIXEL,
        3,
        1,
        3_u16.to_le_bytes().to_vec(),
    ));
    root_entries.push((
        DNG_TAG_ROWS_PER_STRIP,
        4,
        1,
        rows_per_strip.to_le_bytes().to_vec(),
    ));
    root_entries.push((DNG_TAG_STRIP_COUNTS, 4, num_strips as u32, strip_counts));
    root_entries.push((DNG_TAG_PLANAR_CONFIG, 3, 1, 1_u16.to_le_bytes().to_vec()));
    root_entries.push(dng_ascii_entry(DNG_TAG_SOFTWARE, software_text));
    if !options.get_datetime().trim().is_empty() {
        root_entries.push(dng_ascii_entry(
            DNG_TAG_DATETIME,
            options.get_datetime().trim(),
        ));
    }
    if !options.get_xmp_xml().is_empty() {
        let xmp_bytes: Vec<u8> = options.get_xmp_xml().as_bytes().to_vec();
        let xmp_len: u32 =
            u32::try_from(xmp_bytes.len()).map_err(|_| DNG_ERROR_ENCODE.to_string())?;
        root_entries.push((DNG_TAG_XMP_PACKET, 1, xmp_len, xmp_bytes));
    }
    root_entries.push((DNG_TAG_EXIF_IFD, 4, 1, 0_u32.to_le_bytes().to_vec()));
    root_entries.push((DNG_TAG_DNG_VERSION, 1, 4, DNG_VERSION_14.to_vec()));
    root_entries.push((DNG_TAG_DNG_BACKWARD_VERSION, 1, 4, DNG_VERSION_14.to_vec()));
    root_entries.push(dng_ascii_entry(DNG_TAG_UNIQUE_CAMERA_MODEL, &unique_model));
    root_entries.push((DNG_TAG_BLACK_LEVEL, 3, 3, black_bytes));
    root_entries.push((DNG_TAG_WHITE_LEVEL, 4, 3, white_bytes));
    root_entries.push((DNG_TAG_DEFAULT_CROP_ORIGIN, 4, 2, crop_origin));
    root_entries.push((DNG_TAG_DEFAULT_CROP_SIZE, 4, 2, crop_size));
    root_entries.push((DNG_TAG_COLOR_MATRIX_1, 10, 9, cm1_bytes));
    root_entries.push((DNG_TAG_AS_SHOT_NEUTRAL, 5, 3, neutral_bytes));
    root_entries.push((DNG_TAG_BASELINE_EXPOSURE, 10, 1, base_ev_bytes));
    root_entries.push((
        DNG_TAG_CALIBRATION_ILLUM_1,
        3,
        1,
        options
            .get_calibration_illuminant_1()
            .to_le_bytes()
            .to_vec(),
    ));
    root_entries.push((DNG_TAG_ACTIVE_AREA, 4, 4, active_area));
    let root_ifd_size: usize = measure_ifd_le(&root_entries);
    let exif_ifd_offset: usize = 8 + root_ifd_size;
    let exif_ifd_size: usize = measure_ifd_le(&exif_entries);
    let pixel_data_offset: usize = exif_ifd_offset + exif_ifd_size;
    let exif_off_u32: u32 =
        u32::try_from(exif_ifd_offset).map_err(|_| DNG_ERROR_ENCODE.to_string())?;
    let mut strip_offsets_bytes: Vec<u8> = Vec::with_capacity(num_strips * 4);
    for rel in strip_rel_offsets {
        let abs_off: usize = pixel_data_offset
            .checked_add(rel)
            .ok_or_else(|| DNG_ERROR_ENCODE.to_string())?;
        let off_u32: u32 = u32::try_from(abs_off).map_err(|_| DNG_ERROR_ENCODE.to_string())?;
        strip_offsets_bytes.extend_from_slice(&off_u32.to_le_bytes());
    }
    for entry in &mut root_entries {
        if entry.0 == DNG_TAG_EXIF_IFD {
            entry.3 = exif_off_u32.to_le_bytes().to_vec();
        } else if entry.0 == DNG_TAG_STRIP_OFFSETS {
            entry.3 = strip_offsets_bytes.clone();
        }
    }
    let root_ifd_bytes: Vec<u8> = serialize_ifd_le(&mut root_entries, 8, 0)?;
    let exif_ifd_bytes: Vec<u8> = serialize_ifd_le(&mut exif_entries, exif_ifd_offset, 0)?;
    let total_size: usize = pixel_data_offset
        .checked_add(pixel_bytes.len())
        .ok_or_else(|| DNG_ERROR_ENCODE.to_string())?;
    let mut output: Vec<u8> = Vec::with_capacity(total_size);
    output.extend_from_slice(TIFF_LITTLE);
    output.extend_from_slice(&42_u16.to_le_bytes());
    output.extend_from_slice(&8_u32.to_le_bytes());
    output.extend_from_slice(&root_ifd_bytes);
    output.extend_from_slice(&exif_ifd_bytes);
    output.extend_from_slice(&pixel_bytes);
    Ok(output)
}
