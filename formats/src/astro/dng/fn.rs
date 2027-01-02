use super::*;

/// Applies user RAW development controls (WB, exposure, highlights, color space, denoise).
///
/// # Arguments
/// - `&mut Rgba32FImage` - Developed linear image in Linear sRGB working space.
/// - `&RawDevelopOptions` - Requested RAW development adjustments.
///
/// # Returns
/// `Result<(), String>` - Success or an invalid-options error.
pub(crate) fn apply_raw_develop_options(
    image: &mut Rgba32FImage,
    options: &RawDevelopOptions,
) -> Result<(), String> {
    let ev: f32 = options.get_exposure_ev();
    if !ev.is_finite() || !(-5.0..=5.0).contains(&ev) {
        return Err(DNG_ERROR_OPTIONS.to_string());
    }
    let denoise: f32 = options.get_denoise_strength();
    if !denoise.is_finite() || !(0.0..=1.0).contains(&denoise) {
        return Err(DNG_ERROR_OPTIONS.to_string());
    }
    let wb_gain: [f32; 3] = compute_wb_gain(image, options.get_white_balance())?;
    let exposure_scale: f32 = 2.0_f32.powf(ev);
    let hl_mode: RawHighlightMode = options.get_highlight_mode();
    let target_space: WorkingColorSpace = options.get_output_space();
    image
        .as_mut()
        .as_chunks_mut::<4>()
        .0
        .par_iter_mut()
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
    Ok(())
}

/// Decodes uncompressed TIFF-EP / DNG (CFA Bayer or linear RGB) in pure Rust across all platforms.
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
                if photo == DNG_PHOTO_CFA || photo == DNG_PHOTO_RGB {
                    img_tags = sub_tags;
                    break;
                }
            }
        }
    }
    let width: u32 = read_u32_first(bytes, &img_tags, DNG_TAG_WIDTH, little)
        .ok_or_else(|| DNG_ERROR_LAYOUT.to_string())?;
    let height: u32 = read_u32_first(bytes, &img_tags, DNG_TAG_HEIGHT, little)
        .ok_or_else(|| DNG_ERROR_LAYOUT.to_string())?;
    validate_dimensions(width, height)?;
    let compression: u32 =
        read_u32_first(bytes, &img_tags, DNG_TAG_COMPRESSION, little).unwrap_or(1);
    if compression != 1 {
        return Err(DNG_ERROR_COMPRESSION.to_string());
    }
    let bits: u32 = read_u32_first(bytes, &img_tags, DNG_TAG_BITS, little).unwrap_or(16);
    if bits != 8 && bits != 12 && bits != 14 && bits != 16 {
        return Err(DNG_ERROR_LAYOUT.to_string());
    }
    let photometric: u32 =
        read_u32_first(bytes, &img_tags, DNG_TAG_PHOTOMETRIC, little).unwrap_or(DNG_PHOTO_CFA);
    let spp: u32 = read_u32_first(bytes, &img_tags, DNG_TAG_SAMPLES_PER_PIXEL, little).unwrap_or(1);
    let offsets: Vec<u32> = read_u32_list(bytes, &img_tags, DNG_TAG_STRIP_OFFSETS, little)
        .ok_or_else(|| DNG_ERROR_LAYOUT.to_string())?;
    let counts: Vec<u32> = read_u32_list(bytes, &img_tags, DNG_TAG_STRIP_COUNTS, little)
        .ok_or_else(|| DNG_ERROR_LAYOUT.to_string())?;
    if offsets.is_empty() || offsets.len() != counts.len() {
        return Err(DNG_ERROR_LAYOUT.to_string());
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
    let pixels: usize = width as usize * height as usize;
    let mut image: Rgba32FImage = if photometric == DNG_PHOTO_CFA && spp == 1 {
        let mut mono: Vec<f32> = Vec::with_capacity(pixels);
        let bytes_per_sample: usize = if bits <= 8 { 1 } else { 2 };
        if raw_bytes.len() < pixels * bytes_per_sample {
            return Err(DNG_ERROR_LAYOUT.to_string());
        }
        for i in 0..pixels {
            let v: f32 = if bytes_per_sample == 1 {
                f32::from(raw_bytes[i])
            } else {
                f32::from(read_u16_e(&raw_bytes, i * 2, little)?)
            };
            mono.push(((v - black) / scale).max(0.0));
        }
        let bayer_id: u32 = parse_cfa_bayer_id(bytes, &img_tags).unwrap_or(8);
        let mut img: Rgba32FImage = expand_mono(&mono, width, height, bayer_id)
            .ok_or_else(|| DNG_ERROR_LAYOUT.to_string())?;
        if options.get_highlight_mode() == RawHighlightMode::Reconstruct {
            reconstruct_sensor_highlights(&mut img);
        }
        if options.get_white_balance() == RawWhiteBalance::AsShot {
            img.as_mut()
                .par_chunks_exact_mut(4)
                .with_min_len(4096)
                .for_each(|px: &mut [f32]| {
                    px[0] *= wb_cam[0];
                    px[1] *= wb_cam[1];
                    px[2] *= wb_cam[2];
                });
        }
        img
    } else if photometric == DNG_PHOTO_RGB && (spp == 3 || spp == 4) {
        let bytes_per_sample: usize = if bits <= 8 { 1 } else { 2 };
        let stride: usize = spp as usize * bytes_per_sample;
        if raw_bytes.len() < pixels * stride {
            return Err(DNG_ERROR_LAYOUT.to_string());
        }
        let apply_cam_wb: bool = options.get_white_balance() == RawWhiteBalance::AsShot;
        let mut rgba: Vec<f32> = Vec::with_capacity(pixels * 4);
        for i in 0..pixels {
            let base: usize = i * stride;
            let mut rgb: [f32; 3] = [0.0; 3];
            for ch in 0..3 {
                let v: f32 = if bytes_per_sample == 1 {
                    f32::from(raw_bytes[base + ch])
                } else {
                    f32::from(read_u16_e(&raw_bytes, base + ch * 2, little)?)
                };
                let gain: f32 = if apply_cam_wb { wb_cam[ch] } else { 1.0 };
                rgb[ch] = ((v - black) / scale).max(0.0) * gain;
            }
            rgba.extend_from_slice(&[rgb[0], rgb[1], rgb[2], 1.0]);
        }
        let mut img: Rgba32FImage = Rgba32FImage::from_raw(width, height, rgba)
            .ok_or_else(|| DNG_ERROR_LAYOUT.to_string())?;
        if options.get_highlight_mode() == RawHighlightMode::Reconstruct {
            reconstruct_sensor_highlights(&mut img);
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
    apply_raw_develop_options(&mut image, options)?;
    validate_image(&image)?;
    Ok(image)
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
fn apply_exif_orientation(image: Rgba32FImage, orientation: u32) -> Rgba32FImage {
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

/// Reads the first integer value of a SHORT or LONG TIFF tag.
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

/// Reads the 3-element DNG AsShotNeutral rational triplet.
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

/// Maps the 4-byte TIFF-EP CFAPattern tag to the internal Bayer pattern ID (`8..=11`).
///
/// # Arguments
/// - `&[u8]` - Complete buffer.
/// - `&BTreeMap<u16, (u16, u32, usize)>` - Parsed IFD map.
///
/// # Returns
/// `Option<u32>` - Bayer ID (`8=RGGB, 9=GRBG, 10=GBRG, 11=BGGR`).
fn parse_cfa_bayer_id(bytes: &[u8], tags: &BTreeMap<u16, (u16, u32, usize)>) -> Option<u32> {
    let &(_ftype, count, pos): &(u16, u32, usize) = tags.get(&DNG_TAG_CFA_PATTERN)?;
    if count != 4 {
        return None;
    }
    let pat: &[u8] = bytes.get(pos..pos + 4)?;
    match pat {
        [0, 1, 1, 2] => Some(8),
        [1, 0, 2, 1] => Some(9),
        [1, 2, 0, 1] => Some(10),
        [2, 1, 1, 0] => Some(11),
        _ => None,
    }
}
