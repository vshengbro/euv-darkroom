use super::*;

/// Decode a bounded PSD v1 or PSB v2 file into ordered bottom-to-top layers.
///
/// # Arguments
/// - `&[u8]` - Complete PSD file bytes.
///
/// # Returns
/// `Result<Vec<PsdLayer>, String>` - Bottom-to-top layers or a descriptive error.
pub(crate) fn decode_psd(bytes: &[u8]) -> Result<Vec<PsdLayer>, String> {
    decode_psd_inner(bytes, false)
}

/// Decode a PSD v1 or PSB v2 file with permissive Adobe Photoshop compatibility.
///
/// # Arguments
/// - `&[u8]` - Complete PSD or PSB file bytes.
///
/// # Returns
/// `Result<Vec<PsdLayer>, String>` - Bottom-to-top layers or a descriptive error.
pub(crate) fn decode_psd_compat(bytes: &[u8]) -> Result<Vec<PsdLayer>, String> {
    decode_psd_inner(bytes, true)
}

/// Return the number of base color channels for a supported PSD color mode.
///
/// # Arguments
/// - `u16` - PSD header color mode identifier.
///
/// # Returns
/// `Result<u16, String>` - Color channel count or an unsupported-mode error.
fn color_mode_channels(color_mode: u16) -> Result<u16, String> {
    match color_mode {
        PSD_GRAYSCALE_MODE => Ok(1),
        PSD_RGB_MODE | PSD_LAB_MODE => Ok(3),
        PSD_CMYK_MODE => Ok(4),
        _ => Err(PSD_ERROR_MODE.to_string()),
    }
}

/// Internal PSD/PSB decoder supporting strict and permissive compatibility modes.
///
/// # Arguments
/// - `&[u8]` - Complete PSD file bytes.
/// - `bool` - Enable permissive compatibility mode for third-party PSD files.
///
/// # Returns
/// `Result<Vec<PsdLayer>, String>` - Bottom-to-top layers or a descriptive error.
fn decode_psd_inner(bytes: &[u8], compat: bool) -> Result<Vec<PsdLayer>, String> {
    validate_input(bytes)?;
    let mut reader: Reader<'_> = Reader::new(bytes);
    if reader.take(PSD_SIGNATURE.len())? != PSD_SIGNATURE {
        return Err(PSD_ERROR_SIGNATURE.to_string());
    }
    let version: u16 = reader.u16()?;
    if version != PSD_VERSION && version != PSB_VERSION {
        return Err(PSD_ERROR_VERSION.to_string());
    }
    reader.skip(6)?;
    let channels: u16 = reader.u16()?;
    let height: u32 = reader.u32()?;
    let width: u32 = reader.u32()?;
    let depth: u16 = reader.u16()?;
    let color_mode: u16 = reader.u16()?;
    let color_channels: u16 = color_mode_channels(color_mode)?;
    let max_strict_channels: u16 = color_channels + 1;
    if (!compat && !(color_channels..=max_strict_channels).contains(&channels))
        || (compat && channels < color_channels)
    {
        return Err(PSD_ERROR_CHANNELS.to_string());
    }
    if ![PSD_DEPTH_8, PSD_DEPTH_16, PSD_DEPTH_32].contains(&depth) {
        return Err(PSD_ERROR_DEPTH.to_string());
    }
    let bad_dims: bool = width == 0
        || height == 0
        || width > i32::MAX as u32
        || height > i32::MAX as u32
        || (version == PSB_VERSION && (width > PSD_MAX_DIMENSION || height > PSD_MAX_DIMENSION));
    if bad_dims {
        return Err(PSD_ERROR_RECT.to_string());
    }
    validate_dimensions(width, height)?;
    let color_mode_length: usize = reader.u32()? as usize;
    reader.skip(color_mode_length)?;
    skip_section(&mut reader, PSD_VERSION)?;
    let layer_mask_length: usize = reader.length(version)?;
    let layer_mask: &[u8] = reader.take(layer_mask_length)?;
    let doc: PsdDocInfo = PsdDocInfo {
        width,
        height,
        depth,
        color_mode,
        version,
        compat,
    };
    let layers: Vec<PsdLayer> = parse_layer_mask(layer_mask, doc)?;
    if layers.is_empty() {
        let image: Rgba32FImage = decode_composite(&mut reader, doc, channels, true)?
            .ok_or_else(|| PSD_ERROR_TRUNCATED.to_string())?;
        return Ok(vec![PsdLayer::new(
            PSD_BACKGROUND_NAME.to_string(),
            true,
            1.0,
            PsdBlend::Normal,
            image,
        )?]);
    }
    if !compat || !reader.is_empty() {
        let _: Option<Rgba32FImage> = decode_composite(&mut reader, doc, channels, false)?;
    }
    Ok(layers)
}

/// Encode ordered layers as a 32-bit float PSD v1 RGB file.
///
/// # Arguments
/// - `&[PsdLayer]` - Validated layers sharing one canvas size.
///
/// # Returns
/// `Result<Vec<u8>, String>` - PSD bytes or a descriptive error.
pub(crate) fn encode_psd(layers: &[PsdLayer]) -> Result<Vec<u8>, String> {
    encode_document(layers, PSD_VERSION, ExportBitDepth::Float32)
}

/// Encode ordered layers using the requested PSD/PSB version and sample bit depth.
///
/// # Arguments
/// - `&[PsdLayer]` - Validated layers sharing one canvas.
/// - `u16` - PSD version one or PSB version two.
/// - `ExportBitDepth` - Target channel bit depth (`Bits8`, `Bits16`, or `Float32`).
///
/// # Returns
/// `Result<Vec<u8>, String>` - Encoded bytes or a validation error.
pub(crate) fn encode_document(
    layers: &[PsdLayer],
    version: u16,
    bit_depth: ExportBitDepth,
) -> Result<Vec<u8>, String> {
    encode_document_with_icc(layers, version, bit_depth, None)
}

/// Encode ordered layers as a PSD v1 or PSB v2 file with an optional ICC profile (`0x040F`).
///
/// # Arguments
/// - `&[PsdLayer]` - Validated layers sharing one canvas.
/// - `u16` - PSD version one or PSB version two.
/// - `ExportBitDepth` - Target channel bit depth (`Bits8`, `Bits16`, or `Float32`).
/// - `Option<&[u8]>` - Optional raw ICC profile embedded in Image Resource Block `1039`.
///
/// # Returns
/// `Result<Vec<u8>, String>` - Encoded bytes or a validation error.
pub(crate) fn encode_document_with_icc(
    layers: &[PsdLayer],
    version: u16,
    bit_depth: ExportBitDepth,
    icc: Option<&[u8]>,
) -> Result<Vec<u8>, String> {
    if layers.is_empty() {
        return Err(PSD_ERROR_LAYERS.to_string());
    }
    validate_frame_count(layers.len())?;
    let width: u32 = layers[0].get_image().width();
    let height: u32 = layers[0].get_image().height();
    validate_dimensions(width, height)?;
    let canvas_pixels: usize = (width as usize)
        .checked_mul(height as usize)
        .ok_or_else(|| PSD_ERROR_LENGTH.to_string())?;
    let total_pixels: usize = canvas_pixels
        .checked_mul(layers.len())
        .ok_or_else(|| FORMAT_ERROR_MEMORY.to_string())?;
    validate_total_pixels(total_pixels)?;
    for layer in layers {
        validate_image(layer.get_image())?;
        if layer.get_image().dimensions() != (width, height) {
            return Err(PSD_ERROR_DIMENSIONS.to_string());
        }
        if !layer.get_opacity().is_finite() || !(0.0..=1.0).contains(&layer.get_opacity()) {
            return Err(PSD_ERROR_OPACITY.to_string());
        }
        if !layer.get_fill_opacity().is_finite() || !(0.0..=1.0).contains(&layer.get_fill_opacity())
        {
            return Err(PSD_ERROR_FILL_OPACITY.to_string());
        }
    }
    let depth: u16 = match bit_depth {
        ExportBitDepth::Bits8 => PSD_DEPTH_8,
        ExportBitDepth::Bits16 => PSD_DEPTH_16,
        ExportBitDepth::Float16 | ExportBitDepth::Float32 => PSD_DEPTH_32,
    };
    let single_direct: bool = layers.len() == 1
        && layers[0].get_section_divider() == PsdSectionDivider::Normal
        && layers[0].get_visible()
        && layers[0].mask().is_none()
        && !layers[0].get_clipped()
        && (layers[0].get_opacity() * layers[0].get_fill_opacity() - 1.0).abs() <= 1.0e-6;
    let (encoded_layers, composite_planes): (Vec<PsdEncodedLayer>, Vec<Vec<u8>>) = if single_direct
    {
        let (planes, all_positive_alpha): ([Vec<u8>; 4], bool) =
            extract_rgba_planes_fused(layers[0].get_image(), depth);
        let encoded: PsdEncodedLayer =
            encode_layer_with_planes(&layers[0], &planes, width, height, depth, version)?;
        let comp: Vec<Vec<u8>> = if all_positive_alpha {
            planes.into_iter().collect()
        } else {
            let composite: Rgba32FImage = composite_layers(layers, width, height)?;
            extract_rgba_planes_fused(&composite, depth)
                .0
                .into_iter()
                .collect()
        };
        (vec![encoded], comp)
    } else {
        let encoded: Vec<PsdEncodedLayer> = layers
            .par_iter()
            .map(|layer: &PsdLayer| encode_layer(layer, width, height, depth, version))
            .collect::<Result<Vec<PsdEncodedLayer>, String>>()?;
        let composite: Rgba32FImage = composite_layers(layers, width, height)?;
        let comp: Vec<Vec<u8>> = extract_rgba_planes_fused(&composite, depth)
            .0
            .into_iter()
            .collect();
        (encoded, comp)
    };
    let layer_info_len: usize = 2 + encoded_layers
        .iter()
        .map(|(record, blocks): &PsdEncodedLayer| {
            record.len()
                + blocks
                    .iter()
                    .map(|block: &Vec<u8>| block.len())
                    .sum::<usize>()
        })
        .sum::<usize>();
    let composite_bytes: usize = composite_planes
        .iter()
        .map(|plane: &Vec<u8>| plane.len())
        .sum::<usize>();
    let icc_extra: usize = icc.map_or(0, |p: &[u8]| p.len() + 32);
    let mut bytes: Vec<u8> = Vec::with_capacity(64 + icc_extra + layer_info_len + composite_bytes);
    bytes.extend_from_slice(&psd_header(width, height, depth, version, icc));
    let layer_mask_offset: usize = bytes.len();
    let _: Result<(), String> = push_length(&mut bytes, 0, version);
    push_length(&mut bytes, layer_info_len, version)?;
    push_i16(
        &mut bytes,
        i16::try_from(layers.len()).map_err(|_| PSD_ERROR_LAYERS.to_string())?,
    );
    for (record, _) in &encoded_layers {
        bytes.extend_from_slice(record);
    }
    for (_, blocks) in encoded_layers {
        for block in blocks {
            bytes.extend_from_slice(&block);
        }
    }
    push_u32(&mut bytes, 0);
    let layer_mask_length: usize = bytes.len() - layer_mask_offset - length_width(version);
    write_length(&mut bytes, layer_mask_offset, layer_mask_length, version)?;
    push_u16(&mut bytes, PSD_COMPRESSION_RAW);
    for plane in composite_planes {
        bytes.extend_from_slice(&plane);
    }
    if version == PSD_VERSION && bytes.len() > MAX_INPUT_BYTES {
        return Err(PSD_ERROR_OUTPUT.to_string());
    }
    Ok(bytes)
}

/// Composite visible content layers from bottom to top in linear light.
///
/// # Arguments
/// - `&[PsdLayer]` - Validated file-ordered layers.
/// - `u32` - Canvas width.
/// - `u32` - Canvas height.
///
/// # Returns
/// `Result<Rgba32FImage, String>` - Straight-alpha composite or a non-finite-result error.
fn composite_layers(layers: &[PsdLayer], width: u32, height: u32) -> Result<Rgba32FImage, String> {
    let mut output: Rgba32FImage = Rgba32FImage::new(width, height);
    let pixels: &mut [f32] = output.as_mut();
    let pixel_count: usize = width as usize * height as usize;
    let mut previous_clip: Vec<f32> = if layers.iter().any(|layer: &PsdLayer| layer.get_clipped()) {
        vec![1.0; pixel_count]
    } else {
        Vec::new()
    };
    let mut previous_clipped: bool = false;
    let mut last_content: Option<usize> = None;
    for (index, layer) in layers.iter().enumerate() {
        if layer.get_section_divider() != PsdSectionDivider::Normal {
            continue;
        }
        let base_index: Option<usize> = if layer.get_clipped() {
            last_content.filter(|prev: &usize| layers[*prev].get_visible())
        } else {
            None
        };
        if !layer.get_visible() {
            previous_clipped = false;
            last_content = Some(index);
            continue;
        }
        let opacity: f32 = layer.get_opacity() * layer.get_fill_opacity();
        if opacity == 0.0 {
            previous_clipped = base_index.is_some();
            last_content = Some(index);
            continue;
        }
        let blend: PsdBlend = layer.get_blend();
        let mask: Option<&[f32]> = if layer.get_mask_enabled() {
            layer.mask()
        } else {
            None
        };
        if let Some(prev_idx) = base_index {
            let base: &PsdLayer = &layers[prev_idx];
            let base_mask: Option<&[f32]> = if base.get_mask_enabled() {
                base.mask()
            } else {
                None
            };
            let base_opacity: f32 = base.get_opacity() * base.get_fill_opacity();
            let inherit_previous: bool = previous_clipped;
            pixels
                .par_chunks_exact_mut(4)
                .zip(layer.get_image().as_raw().par_chunks_exact(4))
                .enumerate()
                .zip(previous_clip.par_iter_mut())
                .with_min_len(4096)
                .for_each(|((pixel_idx, (out, pixel)), inherited): ClippedPixel<'_>| {
                    let base_alpha: f32 = base.get_image().as_raw()[pixel_idx * 4 + 3]
                        * base_mask.map_or(1.0, |values: &[f32]| values[pixel_idx])
                        * base_opacity;
                    let clip: f32 = base_alpha * if inherit_previous { *inherited } else { 1.0 };
                    *inherited = clip;
                    let alpha: f32 = pixel[3]
                        * mask.map_or(1.0, |values: &[f32]| values[pixel_idx])
                        * opacity
                        * clip;
                    if alpha <= 0.0 {
                        return;
                    }
                    let x: u32 = (pixel_idx % width as usize) as u32;
                    let y: u32 = (pixel_idx / width as usize) as u32;
                    composite_pixel(out, [pixel[0], pixel[1], pixel[2], alpha], blend, x, y);
                });
            previous_clipped = true;
        } else if last_content.is_none()
            && blend == PsdBlend::Normal
            && mask.is_none()
            && (opacity - 1.0).abs() <= 1.0e-6
        {
            previous_clipped = false;
            pixels
                .par_chunks_exact_mut(4)
                .zip(layer.get_image().as_raw().par_chunks_exact(4))
                .with_min_len(4096)
                .for_each(|(out, pixel): (&mut [f32], &[f32])| {
                    if pixel[3] > 0.0 {
                        out.copy_from_slice(pixel);
                    }
                });
        } else {
            previous_clipped = false;
            pixels
                .par_chunks_exact_mut(4)
                .zip(layer.get_image().as_raw().par_chunks_exact(4))
                .enumerate()
                .with_min_len(4096)
                .for_each(|(pixel_idx, (out, pixel)): (usize, (&mut [f32], &[f32]))| {
                    let alpha: f32 =
                        pixel[3] * mask.map_or(1.0, |values: &[f32]| values[pixel_idx]) * opacity;
                    if alpha <= 0.0 {
                        return;
                    }
                    let x: u32 = (pixel_idx % width as usize) as u32;
                    let y: u32 = (pixel_idx / width as usize) as u32;
                    composite_pixel(out, [pixel[0], pixel[1], pixel[2], alpha], blend, x, y);
                });
        }
        last_content = Some(index);
    }
    validate_image(&output)?;
    Ok(output)
}

/// Composite one straight-alpha source pixel over a destination pixel using darkroom-core.
///
/// # Arguments
/// - `&mut [f32]` - Destination RGBA samples.
/// - `[f32; 4]` - Source RGBA samples with effective alpha.
/// - `PsdBlend` - Blend mode for overlapping coverage.
/// - `u32` - Pixel column.
/// - `u32` - Pixel row.
///
/// # Returns
/// `()` - Updates the destination in place.
fn composite_pixel(output: &mut [f32], source: [f32; 4], blend: PsdBlend, x: u32, y: u32) {
    let backdrop: [f32; 4] = [output[0], output[1], output[2], output[3]];
    let result: [f32; 4] = blend.to_core().composite_pixel(backdrop, source, x, y);
    output.copy_from_slice(&result);
}

/// Build a PSD v1 or PSB v2 RGB header with an optional ICC Image Resource Block (`0x040F`).
///
/// # Arguments
/// - `u32` - Canvas width.
/// - `u32` - Canvas height.
/// - `u16` - Bits per sample.
/// - `u16` - PSD v1 or PSB v2 version.
/// - `Option<&[u8]>` - Optional raw ICC color profile bytes.
///
/// # Returns
/// `Vec<u8>` - Header through the image-resources section.
fn psd_header(width: u32, height: u32, depth: u16, version: u16, icc: Option<&[u8]>) -> Vec<u8> {
    let mut bytes: Vec<u8> = PSD_SIGNATURE.to_vec();
    push_u16(&mut bytes, version);
    bytes.extend_from_slice(&[0; 6]);
    push_u16(&mut bytes, PSD_COMPOSITE_CHANNELS);
    push_u32(&mut bytes, height);
    push_u32(&mut bytes, width);
    push_u16(&mut bytes, depth);
    push_u16(&mut bytes, PSD_RGB_MODE);
    push_u32(&mut bytes, 0);
    if let Some(profile) = icc
        && !profile.is_empty()
        && let Ok(profile_len) = u32::try_from(profile.len())
    {
        let pad: usize = profile.len() & 1;
        let block_len: usize = 12 + profile.len() + pad;
        if let Ok(sec_len) = u32::try_from(block_len) {
            push_u32(&mut bytes, sec_len);
            bytes.extend_from_slice(PSD_RESOURCE_SIGNATURE);
            push_u16(&mut bytes, PSD_ICC_RES_ID);
            bytes.extend_from_slice(&[0, 0]);
            push_u32(&mut bytes, profile_len);
            bytes.extend_from_slice(profile);
            if pad == 1 {
                bytes.push(0);
            }
            return bytes;
        }
    }
    let _: Result<(), String> = push_length(&mut bytes, 0, PSD_VERSION);
    bytes
}

/// Extract an embedded ICC color profile from PSD/PSB Image Resource Block `0x040F` (`1039`).
///
/// # Arguments
/// - `&[u8]` - Complete PSD or PSB file bytes.
///
/// # Returns
/// `Option<Vec<u8>>` - Raw ICC profile bytes when embedded in the image-resources section.
pub(crate) fn extract_psd_icc_profile(bytes: &[u8]) -> Option<Vec<u8>> {
    if bytes.len() < 34 || &bytes[0..4] != PSD_SIGNATURE {
        return None;
    }
    let version: u16 = u16::from_be_bytes([bytes[4], bytes[5]]);
    if version != PSD_VERSION && version != PSB_VERSION {
        return None;
    }
    let color_len: usize =
        u32::from_be_bytes([bytes[26], bytes[27], bytes[28], bytes[29]]) as usize;
    let res_len_off: usize = 30_usize.checked_add(color_len)?;
    let res_len_bytes: [u8; 4] = bytes.get(res_len_off..res_len_off + 4)?.try_into().ok()?;
    let res_len: usize = u32::from_be_bytes(res_len_bytes) as usize;
    let res_start: usize = res_len_off.checked_add(4)?;
    let res_end: usize = res_start.checked_add(res_len)?;
    let res: &[u8] = bytes.get(res_start..res_end)?;
    let mut pos: usize = 0;
    while pos + 12 <= res.len() {
        let sig: &[u8] = &res[pos..pos + 4];
        if sig != PSD_RESOURCE_SIGNATURE && sig != PSD_RESOURCE_SIGNATURE_64 {
            break;
        }
        let res_id: u16 = u16::from_be_bytes([res[pos + 4], res[pos + 5]]);
        let name_len: usize = usize::from(res[pos + 6]);
        let name_padded: usize = (1 + name_len) + ((1 + name_len) & 1);
        let size_off: usize = pos.checked_add(6)?.checked_add(name_padded)?;
        let size_bytes: [u8; 4] = res.get(size_off..size_off + 4)?.try_into().ok()?;
        let data_len: usize = u32::from_be_bytes(size_bytes) as usize;
        let data_start: usize = size_off.checked_add(4)?;
        let data_end: usize = data_start.checked_add(data_len)?;
        let payload: &[u8] = res.get(data_start..data_end)?;
        if res_id == PSD_ICC_RES_ID && !payload.is_empty() {
            return Some(payload.to_vec());
        }
        pos = data_end.checked_add(data_len & 1)?;
    }
    None
}

/// Consume one length-prefixed PSD section.
///
/// # Arguments
/// - `&mut Reader<'_>` - Cursor positioned at the section length.
/// - `u16` - PSD or PSB file version.
///
/// # Returns
/// `Result<(), String>` - Success or a bounds error.
fn skip_section(reader: &mut Reader<'_>, version: u16) -> Result<(), String> {
    let length: usize = reader.length(version)?;
    reader.skip(length)
}

/// Parse the layer-and-mask section into validated layers.
///
/// # Arguments
/// - `&[u8]` - Layer-and-mask section bytes.
/// - `PsdDocInfo` - Document dimensions, bit depth, color mode, version, and compat flags.
///
/// # Returns
/// `Result<Vec<PsdLayer>, String>` - File-ordered layers or a descriptive error.
fn parse_layer_mask(bytes: &[u8], doc: PsdDocInfo) -> Result<Vec<PsdLayer>, String> {
    if bytes.is_empty() {
        return Ok(Vec::new());
    }
    let mut reader: Reader<'_> = Reader::new(bytes);
    let layer_info_length: usize = reader.length(doc.version)?;
    let layer_info: &[u8] = reader.take(layer_info_length)?;
    let global_mask_length: usize = if !doc.compat || reader.remaining() >= 4 {
        reader.u32()? as usize
    } else {
        0
    };
    if global_mask_length != 0 {
        if doc.compat {
            reader.skip(global_mask_length)?;
        } else {
            return Err(PSD_ERROR_MASK.to_string());
        }
    }
    let mut lr_layers: Option<Vec<PsdLayer>> = None;
    if !reader.is_empty() {
        if !doc.compat {
            return Err(PSD_ERROR_LENGTH.to_string());
        }
        lr_layers = parse_additional_layer_sections(&mut reader, doc)?;
    }
    if layer_info.is_empty() {
        return Ok(lr_layers.unwrap_or_default());
    }
    let parsed: Vec<PsdLayer> = parse_layer_info_block(layer_info, doc)?;
    if parsed.is_empty() {
        return Ok(lr_layers.unwrap_or_default());
    }
    Ok(parsed)
}

/// Scans trailing additional layer info blocks for Photoshop 16/32-bit `Lr16`/`Lr32` layer lists.
///
/// # Arguments
/// - `&mut Reader<'_>` - Reader positioned after global layer mask info.
/// - `PsdDocInfo` - Document dimensions, bit depth, color mode, version, and compat flags.
///
/// # Returns
/// `Result<Option<Vec<PsdLayer>>, String>` - Decoded layers if `Lr16`/`Lr32` was present.
fn parse_additional_layer_sections(
    reader: &mut Reader<'_>,
    doc: PsdDocInfo,
) -> Result<Option<Vec<PsdLayer>>, String> {
    let compat_doc: PsdDocInfo = PsdDocInfo {
        compat: true,
        ..doc
    };
    while reader.remaining() >= 12 {
        let sig: &[u8] = reader.take(4)?;
        if sig != PSD_RESOURCE_SIGNATURE && sig != PSD_RESOURCE_SIGNATURE_64 {
            break;
        }
        let key: [u8; 4] = reader
            .take(4)?
            .try_into()
            .map_err(|_| PSD_ERROR_TRUNCATED.to_string())?;
        let is_64_key: bool =
            doc.version == PSB_VERSION && (&key == PSD_INFO_LR16 || &key == PSD_INFO_LR32);
        let len: usize = if is_64_key {
            reader.length(PSB_VERSION)?
        } else {
            reader.u32()? as usize
        };
        let padded_len: usize = len
            .checked_add(len % 2)
            .unwrap_or(len)
            .min(reader.remaining());
        let data: &[u8] = reader.take(padded_len)?;
        let payload: &[u8] = &data[..len.min(data.len())];
        if &key == PSD_INFO_LR16 || &key == PSD_INFO_LR32 {
            let layers: Vec<PsdLayer> = parse_layer_info_block(payload, compat_doc)?;
            if !layers.is_empty() {
                return Ok(Some(layers));
            }
        }
    }
    Ok(None)
}

/// Parses one layer-info section payload into ordered `PsdLayer` entries in parallel.
///
/// # Arguments
/// - `&[u8]` - Layer-info bytes starting with signed layer count.
/// - `PsdDocInfo` - Document dimensions, bit depth, color mode, version, and compat flags.
///
/// # Returns
/// `Result<Vec<PsdLayer>, String>` - Decoded layers.
fn parse_layer_info_block(layer_info: &[u8], doc: PsdDocInfo) -> Result<Vec<PsdLayer>, String> {
    let mut layer_reader: Reader<'_> = Reader::new(layer_info);
    let count: usize = usize::from(layer_reader.i16()?.unsigned_abs());
    if count == 0 {
        if !doc.compat && !layer_reader.is_empty() {
            let global_info_length: usize = layer_reader.u32()? as usize;
            if global_info_length != 0 || !layer_reader.is_empty() {
                return Err(PSD_ERROR_LENGTH.to_string());
            }
        }
        return Ok(Vec::new());
    }
    validate_frame_count(count)?;
    let canvas_pixels: usize = (doc.width as usize)
        .checked_mul(doc.height as usize)
        .ok_or_else(|| PSD_ERROR_LENGTH.to_string())?;
    let mut total_pixels: usize = 0_usize;
    let mut records: Vec<PsdLayerRecord> = Vec::with_capacity(count);
    for _ in 0..count {
        total_pixels = total_pixels
            .checked_add(canvas_pixels)
            .ok_or_else(|| FORMAT_ERROR_MEMORY.to_string())?;
        validate_total_pixels(total_pixels)?;
        records.push(parse_layer_record(&mut layer_reader, doc)?);
    }
    let mut sliced: Vec<(PsdLayerRecord, Vec<&[u8]>)> = Vec::with_capacity(count);
    for record in records {
        let mut required_bytes: usize = 0_usize;
        for length in &record.lengths {
            required_bytes = required_bytes
                .checked_add(usize::try_from(*length).map_err(|_| PSD_ERROR_LENGTH.to_string())?)
                .ok_or_else(|| PSD_ERROR_LENGTH.to_string())?;
        }
        if required_bytes > layer_reader.remaining() {
            return Err(PSD_ERROR_TRUNCATED.to_string());
        }
        let mut blocks: Vec<&[u8]> = Vec::with_capacity(record.lengths.len());
        for length in &record.lengths {
            let block_len: usize =
                usize::try_from(*length).map_err(|_| PSD_ERROR_LENGTH.to_string())?;
            blocks.push(layer_reader.take(block_len)?);
        }
        sliced.push((record, blocks));
    }
    if !doc.compat && !layer_reader.is_empty() {
        let padding_length: usize = layer_reader.remaining();
        if padding_length > 4 {
            return Err(PSD_ERROR_LENGTH.to_string());
        }
        let padding: &[u8] = layer_reader.take(padding_length)?;
        if padding.iter().any(|value: &u8| *value != 0) {
            return Err(PSD_ERROR_LENGTH.to_string());
        }
    }
    sliced
        .into_par_iter()
        .map(|(record, blocks): (PsdLayerRecord, Vec<&[u8]>)| {
            decode_layer_record(record, &blocks, doc)
        })
        .collect()
}

/// Map a PSD layer channel ID into a fixed 6-slot table `[c0, c1, c2, c3, alpha, mask]`.
///
/// # Arguments
/// - `i16` - Signed PSD channel identifier.
/// - `u16` - Number of color channels in the document's color mode.
///
/// # Returns
/// `Option<usize>` - Slot index when the channel ID is valid for the color mode.
fn channel_slot(id: i16, color_channels: u16) -> Option<usize> {
    if id >= 0 && (id as u16) < color_channels {
        Some(id as usize)
    } else if id == PSD_CHANNEL_ALPHA {
        Some(4)
    } else if id == PSD_CHANNEL_MASK {
        Some(5)
    } else {
        None
    }
}

/// Parse one layer record without reading its channel payload.
///
/// # Arguments
/// - `&mut Reader<'_>` - Cursor positioned at the layer rectangle.
/// - `PsdDocInfo` - Document dimensions, bit depth, color mode, version, and compat flags.
///
/// # Returns
/// `Result<PsdLayerRecord, String>` - Validated layer metadata or a descriptive error.
fn parse_layer_record(reader: &mut Reader<'_>, doc: PsdDocInfo) -> Result<PsdLayerRecord, String> {
    let top: i32 = reader.i32()?;
    let left: i32 = reader.i32()?;
    let bottom: i32 = reader.i32()?;
    let right: i32 = reader.i32()?;
    if right < left || bottom < top {
        return Err(PSD_ERROR_RECT.to_string());
    }
    let color_channels: u16 = color_mode_channels(doc.color_mode)?;
    let channel_count: u16 = reader.u16()?;
    if !doc.compat && channel_count != color_channels + 1 && channel_count != color_channels + 2 {
        return Err(PSD_ERROR_LAYER_CHANNELS.to_string());
    }
    if doc.compat && channel_count < color_channels {
        return Err(PSD_ERROR_LAYER_CHANNELS.to_string());
    }
    let mut ids: Vec<i16> = Vec::with_capacity(usize::from(channel_count));
    let mut lengths: Vec<u64> = Vec::with_capacity(usize::from(channel_count));
    let mut seen: [bool; 6] = [false; 6];
    for _ in 0..channel_count {
        let id: i16 = reader.i16()?;
        let length: u64 = reader.length(doc.version)? as u64;
        if let Some(slot) = channel_slot(id, color_channels) {
            if seen[slot] {
                return Err(PSD_ERROR_LAYER_CHANNELS.to_string());
            }
            seen[slot] = true;
        } else if !doc.compat {
            return Err(PSD_ERROR_LAYER_CHANNELS.to_string());
        }
        ids.push(id);
        lengths.push(length);
    }
    let missing_color: bool = seen[..usize::from(color_channels)].contains(&false);
    let strict_missing: bool = missing_color || !seen[4];
    let mask_mismatch: bool = (channel_count == color_channels + 1) == seen[5];
    let invalid_channels: bool = if doc.compat {
        missing_color
    } else {
        strict_missing || mask_mismatch
    };
    if invalid_channels {
        return Err(PSD_ERROR_LAYER_CHANNELS.to_string());
    }
    if reader.take(PSD_RESOURCE_SIGNATURE.len())? != PSD_RESOURCE_SIGNATURE {
        return Err(PSD_ERROR_BLEND.to_string());
    }
    let blend_code: [u8; 4] = reader
        .take(4)?
        .try_into()
        .map_err(|_| PSD_ERROR_TRUNCATED.to_string())?;
    let blend: PsdBlend = match parse_blend(&blend_code) {
        Ok(mode) => mode,
        Err(_) if doc.compat => PsdBlend::Normal,
        Err(err) => return Err(err),
    };
    let opacity: f32 = f32::from(reader.u8()?) / 255.0;
    let clipped: u8 = reader.u8()?;
    if !doc.compat && clipped > 1 {
        return Err(PSD_ERROR_CLIPPING.to_string());
    }
    let flags: u8 = reader.u8()?;
    if !doc.compat && flags & !PSD_FLAG_SUPPORTED != 0 {
        return Err(PSD_ERROR_FLAGS.to_string());
    }
    reader.skip(1)?;
    let extra_length: usize = reader.u32()? as usize;
    let extra_bytes: &[u8] = reader.take(extra_length)?;
    let extra: PsdLayerExtra = parse_layer_extra(extra_bytes, doc.width, doc.height, doc.compat)?;
    if !doc.compat {
        let allow_empty: bool = extra.section_divider != PsdSectionDivider::Normal;
        let empty_bad: bool = if allow_empty {
            right < left || bottom < top
        } else {
            right <= left || bottom <= top
        };
        let out_of_bounds: bool = left < 0
            || top < 0
            || empty_bad
            || i64::from(right) > i64::from(doc.width)
            || i64::from(bottom) > i64::from(doc.height);
        if out_of_bounds {
            return Err(PSD_ERROR_RECT.to_string());
        }
    }
    Ok(PsdLayerRecord {
        name: extra.name,
        visible: flags & PSD_FLAG_VISIBLE == 0,
        opacity,
        fill_opacity: extra.fill_opacity,
        blend,
        rect: [left, top, right, bottom],
        ids,
        lengths,
        mask: extra.mask,
        clipped: clipped == 1,
        has_alpha: seen[4],
        section_divider: extra.section_divider,
        section_pass_through: extra.section_pass_through,
    })
}

/// Decode channel payloads for one layer into a full-canvas linear RGBA32F `PsdLayer`.
///
/// # Arguments
/// - `PsdLayerRecord` - Validated layer metadata.
/// - `&[&'a [u8]]` - Pre-sliced channel payloads matching `record.ids`.
/// - `PsdDocInfo` - Document dimensions, bit depth, color mode, version, and compat flags.
///
/// # Returns
/// `Result<PsdLayer, String>` - Validated full-canvas layer or a descriptive error.
fn decode_layer_record<'a>(
    record: PsdLayerRecord,
    raw_blocks: &[&'a [u8]],
    doc: PsdDocInfo,
) -> Result<PsdLayer, String> {
    let color_channels: u16 = color_mode_channels(doc.color_mode)?;
    let [left, top, right, bottom]: [i32; 4] = record.rect;
    let width: u32 = (i64::from(right) - i64::from(left)) as u32;
    let height: u32 = (i64::from(bottom) - i64::from(top)) as u32;
    let canvas_pixels: usize = (doc.width as usize)
        .checked_mul(doc.height as usize)
        .ok_or_else(|| PSD_ERROR_LENGTH.to_string())?;
    let sample_count: usize = canvas_pixels
        .checked_mul(4)
        .ok_or_else(|| FORMAT_ERROR_MEMORY.to_string())?;
    let mask_dims: (u32, u32) =
        record
            .mask
            .as_ref()
            .map_or((doc.width, doc.height), |m: &PsdMaskRecord| {
                (
                    (i64::from(m.rect[2]) - i64::from(m.rect[0])).max(0) as u32,
                    (i64::from(m.rect[3]) - i64::from(m.rect[1])).max(0) as u32,
                )
            });
    let decoded_channels: Vec<DecodedChannelSlot<'a>> = record
        .ids
        .par_iter()
        .zip(raw_blocks.par_iter())
        .map(|(&id, &raw_block): (&i16, &&'a [u8])| {
            let Some(slot) = channel_slot(id, color_channels) else {
                return Ok((None, None));
            };
            let (pw, ph): (u32, u32) = if slot == 5 {
                mask_dims
            } else {
                (width, height)
            };
            if pw == 0 || ph == 0 {
                return Ok((Some(slot), None));
            }
            let mut channel_reader: Reader<'a> = Reader::new(raw_block);
            let compression: u16 = channel_reader.u16()?;
            let plane: Cow<'a, [u8]> = decode_plane_cow(
                &mut channel_reader,
                compression,
                pw,
                ph,
                doc.depth,
                if doc.compat {
                    None
                } else {
                    Some(raw_block.len())
                },
                doc.version,
            )?;
            validate_plane_finite(&plane, doc.depth)?;
            Ok((Some(slot), Some(plane)))
        })
        .collect::<Result<Vec<DecodedChannelSlot<'a>>, String>>()?;
    let mut slot_planes: [Option<Cow<'a, [u8]>>; 6] = [None, None, None, None, None, None];
    for (slot_opt, plane_opt) in decoded_channels {
        if let (Some(slot), Some(plane)) = (slot_opt, plane_opt) {
            slot_planes[slot] = Some(plane);
        }
    }
    let mut decoded_mask: Option<PsdMaskRecord> = record.mask;
    if let Some(mask_plane) = slot_planes[5].as_deref() {
        let mask: &mut PsdMaskRecord = decoded_mask
            .as_mut()
            .ok_or_else(|| PSD_ERROR_MASK.to_string())?;
        scatter_mask_plane(mask, mask_plane, (doc.width, doc.height), doc.depth);
    }
    let mut rgba: Vec<f32> = vec![0.0; sample_count];
    if width > 0 && height > 0 {
        let color_refs: [Option<&[u8]>; 5] = [
            slot_planes[0].as_deref(),
            slot_planes[1].as_deref(),
            slot_planes[2].as_deref(),
            slot_planes[3].as_deref(),
            if record.has_alpha {
                slot_planes[4].as_deref()
            } else {
                None
            },
        ];
        assemble_rgba_planes(&mut rgba, &color_refs, record.rect, doc)?;
    }
    let image: Rgba32FImage = Rgba32FImage::from_raw(doc.width, doc.height, rgba)
        .ok_or_else(|| PSD_ERROR_LENGTH.to_string())?;
    let mut layer: PsdLayer = PsdLayer::new(
        record.name,
        record.visible,
        record.opacity,
        record.blend,
        image,
    )?
    .with_fill_opacity(record.fill_opacity)?
    .with_clipped(record.clipped)
    .with_section_divider(record.section_divider)
    .with_section_pass_through(record.section_pass_through);
    if let Some(mask) = decoded_mask {
        layer = layer.with_mask(mask.samples, mask.enabled)?;
    }
    Ok(layer)
}

/// Scatter a decoded layer mask plane into its full-canvas mask buffer.
///
/// # Arguments
/// - `&mut PsdMaskRecord` - Destination mask buffer and metadata.
/// - `&[u8]` - Decoded planar mask sample bytes.
/// - `(u32, u32)` - Canvas width and height.
/// - `u16` - Bits per sample.
///
/// # Returns
/// `()` - Updates `mask.samples` in place.
fn scatter_mask_plane(mask: &mut PsdMaskRecord, plane: &[u8], canvas_dims: (u32, u32), depth: u16) {
    let (canvas_width, canvas_height): (u32, u32) = canvas_dims;
    let [ml, mt, mr, mb]: [i32; 4] = mask.rect;
    let mask_width: usize = (i64::from(mr) - i64::from(ml)).max(0) as usize;
    let mask_height: usize = (i64::from(mb) - i64::from(mt)).max(0) as usize;
    for row in 0..mask_height {
        let cy: i64 = i64::from(mt) + row as i64;
        if cy < 0 || cy >= i64::from(canvas_height) {
            continue;
        }
        for column in 0..mask_width {
            let cx: i64 = i64::from(ml) + column as i64;
            if cx < 0 || cx >= i64::from(canvas_width) {
                continue;
            }
            let source_index: usize = row * mask_width + column;
            let target_index: usize = cy as usize * canvas_width as usize + cx as usize;
            let mut sample: f32 = decode_raw_unit(plane, source_index, depth);
            if mask.invert {
                sample = 1.0 - sample;
            }
            if let Some(target) = mask.samples.get_mut(target_index) {
                *target = sample.clamp(0.0, 1.0);
            }
        }
    }
}

/// Convert planar PSD color/alpha buffers in Grayscale, RGB, CMYK, or Lab into linear RGBA32F.
///
/// # Arguments
/// - `&mut [f32]` - Full-canvas destination RGBA buffer.
/// - `&[Option<&[u8]>; 5]` - Planar slices `[c0, c1, c2, c3, alpha]`.
/// - `[i32; 4]` - Source rectangle `[left, top, right, bottom]`.
/// - `PsdDocInfo` - Document dimensions, bit depth, color mode, and compat flags.
///
/// # Returns
/// `Result<(), String>` - Success or a rectangle bounds error.
fn assemble_rgba_planes(
    rgba: &mut [f32],
    planes: &[Option<&[u8]>; 5],
    rect: [i32; 4],
    doc: PsdDocInfo,
) -> Result<(), String> {
    let [left, top, right, bottom]: [i32; 4] = rect;
    let width: usize = (i64::from(right) - i64::from(left)).max(0) as usize;
    let height: usize = (i64::from(bottom) - i64::from(top)).max(0) as usize;
    if !doc.compat
        && (left < 0
            || top < 0
            || i64::from(right) > i64::from(doc.width)
            || i64::from(bottom) > i64::from(doc.height))
    {
        return Err(PSD_ERROR_RECT.to_string());
    }
    let y_start: usize = (0_i64.max(-i64::from(top))) as usize;
    let y_end: usize = height.min((i64::from(doc.height) - i64::from(top)).max(0) as usize);
    let x_start: usize = (0_i64.max(-i64::from(left))) as usize;
    let x_end: usize = width.min((i64::from(doc.width) - i64::from(left)).max(0) as usize);
    if y_start >= y_end || x_start >= x_end {
        return Ok(());
    }
    let canvas_stride: usize = doc.width as usize * 4;
    let dst_y_start: usize = (i64::from(top) + y_start as i64) as usize;
    let dst_y_end: usize = (i64::from(top) + y_end as i64) as usize;
    let dst_x_start: usize = (i64::from(left) + x_start as i64) as usize;
    let lut8: &[f32; SRGB_U8_LUT_LEN] = srgb_u8_to_linear_lut();
    let lut16: &[f32] = srgb_u16_to_linear_lut();
    let c0: &[u8] = planes[0].unwrap_or(&[]);
    let c1: &[u8] = planes[1].unwrap_or(&[]);
    let c2: &[u8] = planes[2].unwrap_or(&[]);
    let c3: &[u8] = planes[3].unwrap_or(&[]);
    let alpha_plane: Option<&[u8]> = planes[4];
    rgba[dst_y_start * canvas_stride..dst_y_end * canvas_stride]
        .par_chunks_exact_mut(canvas_stride)
        .enumerate()
        .for_each(|(rel_y, dst_row): (usize, &mut [f32])| {
            let src_y: usize = y_start + rel_y;
            let src_row_base: usize = src_y * width;
            let dst_slice: &mut [f32] =
                &mut dst_row[dst_x_start * 4..(dst_x_start + (x_end - x_start)) * 4];
            match doc.color_mode {
                PSD_RGB_MODE => {
                    let row_pixels: usize = x_end - x_start;
                    let src_start: usize = src_row_base + x_start;
                    let dst_px: &mut [[f32; 4]] = dst_slice.as_chunks_mut::<4>().0;
                    match doc.depth {
                        PSD_DEPTH_8 => {
                            let r_s: &[u8] = &c0[src_start..src_start + row_pixels];
                            let g_s: &[u8] = &c1[src_start..src_start + row_pixels];
                            let b_s: &[u8] = &c2[src_start..src_start + row_pixels];
                            if let Some(a_p) = alpha_plane {
                                let a_s: &[u8] = &a_p[src_start..src_start + row_pixels];
                                let inv255: f32 = 1.0 / 255.0;
                                for idx in 0..row_pixels {
                                    dst_px[idx] = [
                                        lut8[usize::from(r_s[idx])],
                                        lut8[usize::from(g_s[idx])],
                                        lut8[usize::from(b_s[idx])],
                                        f32::from(a_s[idx]) * inv255,
                                    ];
                                }
                            } else {
                                for idx in 0..row_pixels {
                                    dst_px[idx] = [
                                        lut8[usize::from(r_s[idx])],
                                        lut8[usize::from(g_s[idx])],
                                        lut8[usize::from(b_s[idx])],
                                        1.0,
                                    ];
                                }
                            }
                        }
                        PSD_DEPTH_16 => {
                            let b0: usize = src_start * 2;
                            let b1: usize = (src_start + row_pixels) * 2;
                            let r_s: &[[u8; 2]] = c0[b0..b1].as_chunks::<2>().0;
                            let g_s: &[[u8; 2]] = c1[b0..b1].as_chunks::<2>().0;
                            let b_s: &[[u8; 2]] = c2[b0..b1].as_chunks::<2>().0;
                            if let Some(a_p) = alpha_plane {
                                let a_s: &[[u8; 2]] = a_p[b0..b1].as_chunks::<2>().0;
                                let inv65535: f32 = 1.0 / 65_535.0;
                                for idx in 0..row_pixels {
                                    dst_px[idx] = [
                                        lut16[usize::from(u16::from_be_bytes(r_s[idx]))],
                                        lut16[usize::from(u16::from_be_bytes(g_s[idx]))],
                                        lut16[usize::from(u16::from_be_bytes(b_s[idx]))],
                                        f32::from(u16::from_be_bytes(a_s[idx])) * inv65535,
                                    ];
                                }
                            } else {
                                for idx in 0..row_pixels {
                                    dst_px[idx] = [
                                        lut16[usize::from(u16::from_be_bytes(r_s[idx]))],
                                        lut16[usize::from(u16::from_be_bytes(g_s[idx]))],
                                        lut16[usize::from(u16::from_be_bytes(b_s[idx]))],
                                        1.0,
                                    ];
                                }
                            }
                        }
                        PSD_DEPTH_32 => {
                            let b0: usize = src_start * 4;
                            let b1: usize = (src_start + row_pixels) * 4;
                            let r_s: &[[u8; 4]] = c0[b0..b1].as_chunks::<4>().0;
                            let g_s: &[[u8; 4]] = c1[b0..b1].as_chunks::<4>().0;
                            let b_s: &[[u8; 4]] = c2[b0..b1].as_chunks::<4>().0;
                            if let Some(a_p) = alpha_plane {
                                let a_s: &[[u8; 4]] = a_p[b0..b1].as_chunks::<4>().0;
                                for idx in 0..row_pixels {
                                    dst_px[idx] = [
                                        f32::from_be_bytes(r_s[idx]),
                                        f32::from_be_bytes(g_s[idx]),
                                        f32::from_be_bytes(b_s[idx]),
                                        f32::from_be_bytes(a_s[idx]),
                                    ];
                                }
                            } else {
                                for idx in 0..row_pixels {
                                    dst_px[idx] = [
                                        f32::from_be_bytes(r_s[idx]),
                                        f32::from_be_bytes(g_s[idx]),
                                        f32::from_be_bytes(b_s[idx]),
                                        1.0,
                                    ];
                                }
                            }
                        }
                        _ => {}
                    }
                }
                PSD_GRAYSCALE_MODE => {
                    for (dx, px) in dst_slice.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                        let sidx: usize = src_row_base + x_start + dx;
                        let g: f32 = decode_srgb_fast(c0, sidx, doc.depth, lut8, lut16);
                        px[0] = g;
                        px[1] = g;
                        px[2] = g;
                        px[3] =
                            alpha_plane.map_or(1.0, |a: &[u8]| decode_raw_unit(a, sidx, doc.depth));
                    }
                }
                PSD_CMYK_MODE => {
                    for (dx, px) in dst_slice.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                        let sidx: usize = src_row_base + x_start + dx;
                        let ci: f32 = decode_raw_unit(c0, sidx, doc.depth);
                        let mi: f32 = decode_raw_unit(c1, sidx, doc.depth);
                        let yi: f32 = decode_raw_unit(c2, sidx, doc.depth);
                        let ki: f32 = decode_raw_unit(c3, sidx, doc.depth);
                        let rgb: [f32; 3] = cmyk_inverted_to_linear_srgb([ci, mi, yi, ki]);
                        px[0] = rgb[0];
                        px[1] = rgb[1];
                        px[2] = rgb[2];
                        px[3] =
                            alpha_plane.map_or(1.0, |a: &[u8]| decode_raw_unit(a, sidx, doc.depth));
                    }
                }
                PSD_LAB_MODE => {
                    for (dx, px) in dst_slice.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                        let sidx: usize = src_row_base + x_start + dx;
                        let (l_star, a_star, b_star): (f32, f32, f32) =
                            decode_lab_triplet(c0, c1, c2, sidx, doc.depth);
                        let rgb: [f32; 3] = lab_d50_to_linear_srgb([l_star, a_star, b_star]);
                        px[0] = rgb[0];
                        px[1] = rgb[1];
                        px[2] = rgb[2];
                        px[3] =
                            alpha_plane.map_or(1.0, |a: &[u8]| decode_raw_unit(a, sidx, doc.depth));
                    }
                }
                _ => {}
            }
        });
    Ok(())
}

/// Decode one sRGB-encoded or 32-bit linear planar sample using cached LUTs.
///
/// # Arguments
/// - `&[u8]` - Source planar bytes.
/// - `usize` - Pixel index within the plane.
/// - `u16` - Bits per sample.
/// - `&[f32; SRGB_U8_LUT_LEN]` - Cached 8-bit sRGB-to-linear LUT.
/// - `&[f32]` - Cached 16-bit sRGB-to-linear LUT.
///
/// # Returns
/// `f32` - Linear sample value.
fn decode_srgb_fast(
    plane: &[u8],
    pixel: usize,
    depth: u16,
    lut8: &[f32; SRGB_U8_LUT_LEN],
    lut16: &[f32],
) -> f32 {
    match depth {
        PSD_DEPTH_8 => lut8[usize::from(plane[pixel])],
        PSD_DEPTH_16 => {
            let offset: usize = pixel * 2;
            let code: u16 = u16::from_be_bytes([plane[offset], plane[offset + 1]]);
            lut16[usize::from(code)]
        }
        PSD_DEPTH_32 => {
            let offset: usize = pixel * 4;
            f32::from_be_bytes([
                plane[offset],
                plane[offset + 1],
                plane[offset + 2],
                plane[offset + 3],
            ])
        }
        _ => 0.0,
    }
}

/// Decode one un-curved normalized planar sample (`0..=1` for 8/16-bit, raw float for 32-bit).
///
/// # Arguments
/// - `&[u8]` - Source planar bytes.
/// - `usize` - Pixel index within the plane.
/// - `u16` - Bits per sample.
///
/// # Returns
/// `f32` - Linear unit sample value.
fn decode_raw_unit(plane: &[u8], pixel: usize, depth: u16) -> f32 {
    match depth {
        PSD_DEPTH_8 => f32::from(plane[pixel]) * (1.0 / 255.0),
        PSD_DEPTH_16 => {
            let offset: usize = pixel * 2;
            f32::from(u16::from_be_bytes([plane[offset], plane[offset + 1]])) * (1.0 / 65_535.0)
        }
        PSD_DEPTH_32 => {
            let offset: usize = pixel * 4;
            f32::from_be_bytes([
                plane[offset],
                plane[offset + 1],
                plane[offset + 2],
                plane[offset + 3],
            ])
        }
        _ => 0.0,
    }
}

/// Decode one Photoshop CIE Lab pixel triplet `(L*, a*, b*)` from three planar buffers.
///
/// # Arguments
/// - `&[u8]` - `L*` channel plane.
/// - `&[u8]` - `a*` channel plane.
/// - `&[u8]` - `b*` channel plane.
/// - `usize` - Pixel index within each plane.
/// - `u16` - Bits per sample.
///
/// # Returns
/// `(f32, f32, f32)` - CIE Lab `(L*, a*, b*)` coordinates.
fn decode_lab_triplet(
    l_plane: &[u8],
    a_plane: &[u8],
    b_plane: &[u8],
    pixel: usize,
    depth: u16,
) -> (f32, f32, f32) {
    match depth {
        PSD_DEPTH_8 => (
            f32::from(l_plane[pixel]) * (100.0 / 255.0),
            f32::from(a_plane[pixel]) - 128.0,
            f32::from(b_plane[pixel]) - 128.0,
        ),
        PSD_DEPTH_16 => {
            let off: usize = pixel * 2;
            let l_raw: u16 = u16::from_be_bytes([l_plane[off], l_plane[off + 1]]);
            let a_raw: u16 = u16::from_be_bytes([a_plane[off], a_plane[off + 1]]);
            let b_raw: u16 = u16::from_be_bytes([b_plane[off], b_plane[off + 1]]);
            (
                f32::from(l_raw) * (100.0 / 65_535.0),
                (f32::from(a_raw) - 32_768.0) / 256.0,
                (f32::from(b_raw) - 32_768.0) / 256.0,
            )
        }
        PSD_DEPTH_32 => (
            decode_raw_unit(l_plane, pixel, PSD_DEPTH_32),
            decode_raw_unit(a_plane, pixel, PSD_DEPTH_32),
            decode_raw_unit(b_plane, pixel, PSD_DEPTH_32),
        ),
        _ => (0.0, 0.0, 0.0),
    }
}

/// Decode a Pascal layer name from ASCII or UTF-8 bytes.
///
/// # Arguments
/// - `&[u8]` - Pascal name payload without its length byte.
///
/// # Returns
/// `String` - Decoded name with a lossy UTF-8 fallback.
fn decode_layer_name(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// Parse layer extra data including mask, Unicode name, `lsct` section divider, and `iOpa` fill opacity.
///
/// # Arguments
/// - `&[u8]` - Layer extra-data bytes.
/// - `u32` - Canvas width.
/// - `u32` - Canvas height.
/// - `bool` - Permissive compatibility mode.
///
/// # Returns
/// `Result<PsdLayerExtra, String>` - Parsed extra metadata or a validation error.
fn parse_layer_extra(
    bytes: &[u8],
    canvas_width: u32,
    canvas_height: u32,
    compat: bool,
) -> Result<PsdLayerExtra, String> {
    let mut reader: Reader<'_> = Reader::new(bytes);
    let mask_length: usize = reader.u32()? as usize;
    let mask: Option<PsdMaskRecord> = if mask_length == 0 {
        None
    } else {
        Some(parse_layer_mask_data(
            reader.take(mask_length)?,
            canvas_width,
            canvas_height,
            compat,
        )?)
    };
    let ranges_length: usize = reader.u32()? as usize;
    reader.skip(ranges_length)?;
    let name_length: usize = usize::from(reader.u8()?);
    let name_bytes: &[u8] = reader.take(name_length)?;
    let name: String = decode_layer_name(name_bytes);
    let padding: usize = (4 - ((name_length + 1) % 4)) % 4;
    reader.skip(padding)?;
    let mut unicode_name: Option<String> = None;
    let mut fill_opacity: f32 = 1.0;
    let mut seen_fill_opacity: bool = false;
    let mut section_divider: PsdSectionDivider = PsdSectionDivider::Normal;
    let mut section_pass_through: bool = false;
    let mut seen_section: bool = false;
    while !reader.is_empty() {
        let sig: &[u8] = reader.take(PSD_RESOURCE_SIGNATURE.len())?;
        if sig != PSD_RESOURCE_SIGNATURE && !(compat && sig == PSD_RESOURCE_SIGNATURE_64) {
            if compat {
                break;
            }
            return Err(PSD_ERROR_LAYER_INFO.to_string());
        }
        let key: [u8; 4] = reader
            .take(4)?
            .try_into()
            .map_err(|_| PSD_ERROR_TRUNCATED.to_string())?;
        let length: usize = reader.u32()? as usize;
        let padded_length: usize = length
            .checked_add(length % 2)
            .ok_or_else(|| PSD_ERROR_LENGTH.to_string())?;
        let data: &[u8] = reader.take(if compat {
            padded_length.min(reader.remaining())
        } else {
            padded_length
        })?;
        let data: &[u8] = &data[..length.min(data.len())];
        match &key {
            PSD_INFO_UNICODE => {
                if unicode_name.is_some() || data.len() < 4 {
                    return Err(PSD_ERROR_NAME.to_string());
                }
                let units_length: usize = u32::from_be_bytes(
                    data[..4]
                        .try_into()
                        .map_err(|_| PSD_ERROR_NAME.to_string())?,
                ) as usize;
                if units_length
                    .checked_mul(2)
                    .is_none_or(|value: usize| value != data.len() - 4)
                {
                    return Err(PSD_ERROR_NAME.to_string());
                }
                let mut units: Vec<u16> = Vec::with_capacity(units_length);
                for unit in data[4..].as_chunks::<2>().0 {
                    units.push(u16::from_be_bytes(*unit));
                }
                unicode_name =
                    Some(String::from_utf16(&units).map_err(|_| PSD_ERROR_NAME.to_string())?);
            }
            PSD_INFO_SECTION => {
                if (!compat && (seen_section || ![4, 12, 16].contains(&data.len())))
                    || data.len() < 4
                {
                    return Err(PSD_ERROR_LAYER_INFO.to_string());
                }
                let code: u32 = u32::from_be_bytes(
                    data[..4]
                        .try_into()
                        .map_err(|_| PSD_ERROR_LAYER_INFO.to_string())?,
                );
                section_divider = match code {
                    0 => PsdSectionDivider::Normal,
                    1 => PsdSectionDivider::OpenFolder,
                    2 => PsdSectionDivider::ClosedFolder,
                    3 => PsdSectionDivider::BoundingSectionDivider,
                    _ if compat => PsdSectionDivider::Normal,
                    _ => return Err(PSD_ERROR_LAYER_INFO.to_string()),
                };
                if data.len() >= 12 {
                    if &data[4..8] != PSD_RESOURCE_SIGNATURE {
                        if !compat {
                            return Err(PSD_ERROR_LAYER_INFO.to_string());
                        }
                    } else if &data[8..12] == PSD_BLEND_PASS_THROUGH {
                        section_pass_through = true;
                    }
                }
                seen_section = true;
            }
            PSD_INFO_FILL_OPACITY => {
                if (!compat && (seen_fill_opacity || (data.len() != 1 && data.len() != 4)))
                    || data.is_empty()
                {
                    return Err(PSD_ERROR_LAYER_INFO.to_string());
                }
                fill_opacity = f32::from(data[0]) / 255.0;
                seen_fill_opacity = true;
            }
            _ if [
                PSD_INFO_ID,
                PSD_INFO_PROTECTED,
                PSD_INFO_LABEL_COLOR,
                PSD_INFO_VISIBILITY,
                PSD_INFO_BACKGROUND,
                PSD_INFO_REFERENCE,
            ]
            .contains(&&key) => {}
            _ if compat => {}
            _ => return Err(PSD_ERROR_LAYER_INFO.to_string()),
        }
    }
    Ok(PsdLayerExtra {
        name: unicode_name.unwrap_or(name),
        mask,
        fill_opacity,
        section_divider,
        section_pass_through,
    })
}

/// Parses a PSD layer mask metadata record honoring default fill color and invert flag.
///
/// # Arguments
/// - `&[u8]` - Layer mask metadata bytes.
/// - `u32` - Canvas width.
/// - `u32` - Canvas height.
/// - `bool` - Permissive compatibility mode.
///
/// # Returns
/// `Result<PsdMaskRecord, String>` - Initialized mask buffer and bounds.
fn parse_layer_mask_data(
    bytes: &[u8],
    canvas_width: u32,
    canvas_height: u32,
    compat: bool,
) -> Result<PsdMaskRecord, String> {
    let mut reader: Reader<'_> = Reader::new(bytes);
    let top: i32 = reader.i32()?;
    let left: i32 = reader.i32()?;
    let bottom: i32 = reader.i32()?;
    let right: i32 = reader.i32()?;
    if compat {
        if right < left || bottom < top {
            return Err(PSD_ERROR_MASK.to_string());
        }
    } else {
        let out_of_bounds: bool = left < 0
            || top < 0
            || right <= left
            || bottom <= top
            || i64::from(right) > i64::from(canvas_width)
            || i64::from(bottom) > i64::from(canvas_height);
        if out_of_bounds {
            return Err(PSD_ERROR_MASK.to_string());
        }
    }
    let default_color: u8 = reader.u8()?;
    let flags: u8 = reader.u8()?;
    if !compat && flags & !0x07 != 0 {
        return Err(PSD_ERROR_MASK.to_string());
    }
    if !compat
        && (reader.remaining() > 3
            || reader
                .take(reader.remaining())?
                .iter()
                .any(|value: &u8| *value != 0))
    {
        return Err(PSD_ERROR_MASK.to_string());
    }
    let invert: bool = flags & 4 != 0;
    let fill_base: f32 = if compat {
        f32::from(default_color) / 255.0
    } else {
        0.0
    };
    let fill: f32 = if invert && compat {
        1.0 - fill_base
    } else {
        fill_base
    };
    let samples: Vec<f32> = vec![fill; canvas_width as usize * canvas_height as usize];
    Ok(PsdMaskRecord {
        samples,
        enabled: flags & 2 == 0,
        invert,
        rect: [left, top, right, bottom],
    })
}

/// Validate and optionally decode the composite image with zero-copy RAW validation.
///
/// # Arguments
/// - `&mut Reader<'_>` - Cursor positioned at composite compression.
/// - `PsdDocInfo` - Document dimensions, bit depth, color mode, version, and compat flags.
/// - `u16` - Composite channel count.
/// - `bool` - Whether to retain decoded RGBA samples.
///
/// # Returns
/// `Result<Option<Rgba32FImage>, String>` - Optional image or a descriptive error.
fn decode_composite(
    reader: &mut Reader<'_>,
    doc: PsdDocInfo,
    channels: u16,
    keep: bool,
) -> Result<Option<Rgba32FImage>, String> {
    let compression: u16 = reader.u16()?;
    if ![
        PSD_COMPRESSION_RAW,
        PSD_COMPRESSION_RLE,
        PSD_COMPRESSION_ZIP,
        PSD_COMPRESSION_ZIP_PREDICTION,
    ]
    .contains(&compression)
    {
        return Err(PSD_ERROR_COMPRESSION.to_string());
    }
    let pixels: usize = (doc.width as usize)
        .checked_mul(doc.height as usize)
        .ok_or_else(|| PSD_ERROR_LENGTH.to_string())?;
    let row_bytes: usize = (doc.width as usize)
        .checked_mul(usize::from(doc.depth / 8))
        .ok_or_else(|| PSD_ERROR_LENGTH.to_string())?;
    let plane_bytes: usize = row_bytes
        .checked_mul(doc.height as usize)
        .ok_or_else(|| PSD_ERROR_LENGTH.to_string())?;
    if compression == PSD_COMPRESSION_RAW {
        let composite_bytes: usize = plane_bytes
            .checked_mul(channels as usize)
            .ok_or_else(|| PSD_ERROR_LENGTH.to_string())?;
        if composite_bytes > reader.remaining() {
            return Err(PSD_ERROR_TRUNCATED.to_string());
        }
        if !keep {
            let raw_all: &[u8] = reader.take(composite_bytes)?;
            validate_plane_finite(raw_all, doc.depth)?;
            if !doc.compat && !reader.is_empty() {
                return Err(PSD_ERROR_LENGTH.to_string());
            }
            return Ok(None);
        }
    }
    let mut row_lengths: Vec<u32> = Vec::new();
    if compression == PSD_COMPRESSION_RLE {
        let entries: usize = (doc.height as usize)
            .checked_mul(channels as usize)
            .ok_or_else(|| PSD_ERROR_LENGTH.to_string())?;
        row_lengths = read_rle_row_lengths(reader, entries, doc.version)?;
    }
    let mut decoded_planes: Vec<Cow<'_, [u8]>> = Vec::with_capacity(channels as usize);
    if matches!(
        compression,
        PSD_COMPRESSION_ZIP | PSD_COMPRESSION_ZIP_PREDICTION
    ) {
        let total_height: u32 = doc
            .height
            .checked_mul(u32::from(channels))
            .ok_or_else(|| PSD_ERROR_LENGTH.to_string())?;
        let mut planes: Vec<u8> = decode_zip_plane(reader, doc.width, total_height, doc.depth)?;
        if compression == PSD_COMPRESSION_ZIP_PREDICTION {
            undo_prediction(&mut planes, doc.width, doc.depth)?;
        }
        for chunk in planes.chunks_exact(plane_bytes) {
            validate_plane_finite(chunk, doc.depth)?;
            decoded_planes.push(Cow::Owned(chunk.to_vec()));
        }
    } else if compression == PSD_COMPRESSION_RAW {
        for _ in 0..channels as usize {
            let plane: &[u8] = reader.take(plane_bytes)?;
            validate_plane_finite(plane, doc.depth)?;
            decoded_planes.push(Cow::Borrowed(plane));
        }
    } else {
        for channel in 0..channels as usize {
            let mut row_slices: Vec<&[u8]> = Vec::with_capacity(doc.height as usize);
            for row in 0..doc.height as usize {
                let index: usize = channel * doc.height as usize + row;
                let length: usize = usize::try_from(
                    *row_lengths
                        .get(index)
                        .ok_or_else(|| PSD_ERROR_LENGTH.to_string())?,
                )
                .map_err(|_| PSD_ERROR_LENGTH.to_string())?;
                row_slices.push(reader.take(length)?);
            }
            let output: Vec<u8> = decode_rle_rows(&row_slices, row_bytes, plane_bytes)?;
            validate_plane_finite(&output, doc.depth)?;
            decoded_planes.push(Cow::Owned(output));
        }
    }
    if !doc.compat && !reader.is_empty() {
        return Err(PSD_ERROR_LENGTH.to_string());
    }
    if !keep {
        return Ok(None);
    }
    let color_channels: usize = usize::from(color_mode_channels(doc.color_mode)?);
    let mut color_refs: [Option<&[u8]>; 5] = [None; 5];
    for (ch, slot) in color_refs.iter_mut().enumerate().take(color_channels) {
        *slot = decoded_planes.get(ch).map(|p: &Cow<'_, [u8]>| p.as_ref());
    }
    if decoded_planes.len() > color_channels {
        color_refs[4] = decoded_planes
            .get(color_channels)
            .map(|p: &Cow<'_, [u8]>| p.as_ref());
    }
    let sample_count: usize = pixels
        .checked_mul(4)
        .ok_or_else(|| FORMAT_ERROR_MEMORY.to_string())?;
    let mut rgba: Vec<f32> = vec![0.0; sample_count];
    assemble_rgba_planes(
        &mut rgba,
        &color_refs,
        [0, 0, doc.width as i32, doc.height as i32],
        doc,
    )?;
    let image: Rgba32FImage = Rgba32FImage::from_raw(doc.width, doc.height, rgba)
        .ok_or_else(|| PSD_ERROR_LENGTH.to_string())?;
    validate_image(&image)?;
    Ok(Some(image))
}

/// Reject non-finite values in a 32-bit float plane in parallel.
///
/// # Arguments
/// - `&[u8]` - Big-endian planar sample bytes.
/// - `u16` - Bits per sample.
///
/// # Returns
/// `Result<(), String>` - Success or a non-finite-sample error.
fn validate_plane_finite(plane: &[u8], depth: u16) -> Result<(), String> {
    if depth != PSD_DEPTH_32 {
        return Ok(());
    }
    let chunks: &[[u8; 4]] = plane.as_chunks::<4>().0;
    let has_nonfinite: bool = if chunks.len() >= 16_384 {
        chunks.par_chunks(4096).any(|block: &[[u8; 4]]| {
            block
                .iter()
                .any(|sample: &[u8; 4]| !f32::from_be_bytes(*sample).is_finite())
        })
    } else {
        chunks
            .iter()
            .any(|sample: &[u8; 4]| !f32::from_be_bytes(*sample).is_finite())
    };
    if has_nonfinite {
        return Err(FORMAT_ERROR_NONFINITE.to_string());
    }
    Ok(())
}

/// Read a complete PackBits row-length table before any payload.
///
/// # Arguments
/// - `&mut Reader<'_>` - Cursor positioned at the first row length.
/// - `usize` - Number of row-length entries.
/// - `u16` - PSD or PSB file version.
///
/// # Returns
/// `Result<Vec<u32>, String>` - Row lengths or a truncation error.
fn read_rle_row_lengths(
    reader: &mut Reader<'_>,
    entries: usize,
    version: u16,
) -> Result<Vec<u32>, String> {
    let table_bytes: usize = entries
        .checked_mul(if version == PSB_VERSION { 4 } else { 2 })
        .ok_or_else(|| PSD_ERROR_LENGTH.to_string())?;
    if table_bytes > reader.remaining() {
        return Err(PSD_ERROR_TRUNCATED.to_string());
    }
    let mut lengths: Vec<u32> = Vec::with_capacity(entries);
    for _ in 0..entries {
        lengths.push(if version == PSB_VERSION {
            reader.u32()?
        } else {
            u32::from(reader.u16()?)
        });
    }
    Ok(lengths)
}

/// Decode PackBits-compressed row slices into one contiguous plane in parallel.
///
/// # Arguments
/// - `&[&[u8]]` - Compressed PackBits byte slices, one per row.
/// - `usize` - Uncompressed byte length of one row.
/// - `usize` - Total uncompressed byte length of the plane.
///
/// # Returns
/// `Result<Vec<u8>, String>` - Decoded planar bytes or a malformed-stream error.
fn decode_rle_rows(
    row_slices: &[&[u8]],
    row_bytes: usize,
    plane_length: usize,
) -> Result<Vec<u8>, String> {
    let mut output: Vec<u8> = vec![0; plane_length];
    if row_slices.len() >= 32 {
        output
            .par_chunks_exact_mut(row_bytes)
            .zip(row_slices.par_iter())
            .try_for_each(|(dst, &compressed): (&mut [u8], &&[u8])| {
                decode_packbits_into(compressed, dst)
            })?;
    } else {
        for (dst, &compressed) in output.chunks_exact_mut(row_bytes).zip(row_slices.iter()) {
            decode_packbits_into(compressed, dst)?;
        }
    }
    Ok(output)
}

/// Decode one RAW, PackBits, ZIP, or ZIP-prediction channel plane without copying RAW bytes.
///
/// # Arguments
/// - `&mut Reader<'a>` - Cursor positioned at the channel row table or samples.
/// - `u16` - Channel compression method.
/// - `u32` - Plane width.
/// - `u32` - Plane height.
/// - `u16` - Bits per sample.
/// - `Option<usize>` - Expected channel byte length when known.
/// - `u16` - PSD or PSB file version.
///
/// # Returns
/// `Result<Cow<'a, [u8]>, String>` - Borrowed or owned planar sample bytes or a descriptive error.
fn decode_plane_cow<'a>(
    reader: &mut Reader<'a>,
    compression: u16,
    width: u32,
    height: u32,
    depth: u16,
    expected_length: Option<usize>,
    version: u16,
) -> Result<Cow<'a, [u8]>, String> {
    let row_bytes: usize = (width as usize)
        .checked_mul(usize::from(depth / 8))
        .ok_or_else(|| PSD_ERROR_LENGTH.to_string())?;
    let plane_length: usize = row_bytes
        .checked_mul(height as usize)
        .ok_or_else(|| PSD_ERROR_LENGTH.to_string())?;
    match compression {
        PSD_COMPRESSION_RAW => {
            let expected_plane_length: usize = plane_length
                .checked_add(2)
                .ok_or_else(|| PSD_ERROR_LENGTH.to_string())?;
            if expected_length.is_some_and(|value: usize| value != expected_plane_length) {
                return Err(PSD_ERROR_LENGTH.to_string());
            }
            Ok(Cow::Borrowed(reader.take(plane_length)?))
        }
        PSD_COMPRESSION_RLE => {
            let start_remaining: usize = reader.remaining();
            let row_lengths: Vec<u32> = read_rle_row_lengths(reader, height as usize, version)?;
            let mut row_slices: Vec<&[u8]> = Vec::with_capacity(height as usize);
            for length in row_lengths {
                let len: usize =
                    usize::try_from(length).map_err(|_| PSD_ERROR_LENGTH.to_string())?;
                row_slices.push(reader.take(len)?);
            }
            let consumed: usize = start_remaining - reader.remaining();
            let expected_channel_length: usize = consumed
                .checked_add(2)
                .ok_or_else(|| PSD_ERROR_LENGTH.to_string())?;
            if expected_length.is_some_and(|value: usize| value != expected_channel_length) {
                return Err(PSD_ERROR_LENGTH.to_string());
            }
            Ok(Cow::Owned(decode_rle_rows(
                &row_slices,
                row_bytes,
                plane_length,
            )?))
        }
        PSD_COMPRESSION_ZIP | PSD_COMPRESSION_ZIP_PREDICTION => {
            let start_remaining: usize = reader.remaining();
            let mut output: Vec<u8> = decode_zip_plane(reader, width, height, depth)?;
            if compression == PSD_COMPRESSION_ZIP_PREDICTION {
                undo_prediction(&mut output, width, depth)?;
            }
            let consumed: usize = start_remaining - reader.remaining();
            let expected_channel_length: usize = consumed
                .checked_add(2)
                .ok_or_else(|| PSD_ERROR_LENGTH.to_string())?;
            if expected_length.is_some_and(|value: usize| value != expected_channel_length) {
                return Err(PSD_ERROR_LENGTH.to_string());
            }
            Ok(Cow::Owned(output))
        }
        _ => Err(PSD_ERROR_COMPRESSION.to_string()),
    }
}

/// Undo PSD/PSB horizontal ZIP prediction across rows in parallel.
///
/// # Arguments
/// - `&mut [u8]` - Planar channel bytes to restore in place.
/// - `u32` - Plane width in pixels.
/// - `u16` - Bits per sample (`8`, `16`, or `32`).
///
/// # Returns
/// `Result<(), String>` - Success or a row-length overflow error.
fn undo_prediction(data: &mut [u8], width: u32, depth: u16) -> Result<(), String> {
    let row_bytes: usize = (width as usize)
        .checked_mul(usize::from(depth / 8))
        .ok_or_else(|| PSD_ERROR_LENGTH.to_string())?;
    if depth == PSD_DEPTH_16 {
        data.par_chunks_exact_mut(row_bytes)
            .for_each(|row: &mut [u8]| {
                let mut previous: u16 = 0;
                for sample in row.as_chunks_mut::<2>().0 {
                    let value: u16 = u16::from_be_bytes(*sample);
                    previous = previous.wrapping_add(value);
                    *sample = previous.to_be_bytes();
                }
            });
        return Ok(());
    }
    let w: usize = width as usize;
    data.par_chunks_exact_mut(row_bytes).for_each_init(
        || vec![0_u8; if depth == PSD_DEPTH_32 { row_bytes } else { 0 }],
        |restored: &mut Vec<u8>, row: &mut [u8]| {
            let mut previous: u8 = 0;
            for value in row.iter_mut() {
                previous = previous.wrapping_add(*value);
                *value = previous;
            }
            if depth == PSD_DEPTH_32 {
                for pixel in 0..w {
                    restored[pixel * 4] = row[pixel];
                    restored[pixel * 4 + 1] = row[w + pixel];
                    restored[pixel * 4 + 2] = row[w * 2 + pixel];
                    restored[pixel * 4 + 3] = row[w * 3 + pixel];
                }
                row.copy_from_slice(restored);
            }
        },
    );
    Ok(())
}

/// Inflate one zlib-compressed channel plane and advance the cursor.
///
/// # Arguments
/// - `&mut Reader<'_>` - Cursor positioned at the zlib stream.
/// - `u32` - Plane width.
/// - `u32` - Plane height.
/// - `u16` - Bits per sample.
///
/// # Returns
/// `Result<Vec<u8>, String>` - Inflated bytes or a compression error.
fn decode_zip_plane(
    reader: &mut Reader<'_>,
    width: u32,
    height: u32,
    depth: u16,
) -> Result<Vec<u8>, String> {
    let expected: usize = (width as usize)
        .checked_mul(height as usize)
        .and_then(|value: usize| value.checked_mul(usize::from(depth / 8)))
        .ok_or_else(|| PSD_ERROR_LENGTH.to_string())?;
    let compressed: &[u8] = reader
        .get_bytes()
        .get(reader.get_position()..)
        .ok_or_else(|| PSD_ERROR_TRUNCATED.to_string())?;
    let mut decoder: ZlibDecoder<&[u8]> = ZlibDecoder::new(compressed);
    let mut output: Vec<u8> = Vec::with_capacity(expected);
    let read: io::Result<usize> = decoder
        .by_ref()
        .take((expected + 1) as u64)
        .read_to_end(&mut output);
    read.map_err(|_| format!("{PSD_ERROR_COMPRESSION}: {width}x{height}x{depth}"))?;
    if output.len() != expected {
        return Err(format!(
            "{PSD_ERROR_COMPRESSION}: decoded {} of {expected} bytes at {width}x{height}x{depth}",
            output.len()
        ));
    }
    let consumed: usize = decoder.total_in() as usize;
    reader.skip(consumed)?;
    Ok(output)
}

/// Decode one bounded PackBits row directly into a pre-allocated output slice.
///
/// # Arguments
/// - `&[u8]` - Compressed row bytes.
/// - `&mut [u8]` - Destination row slice with exact expected byte length.
///
/// # Returns
/// `Result<(), String>` - Success or a malformed-stream error.
fn decode_packbits_into(compressed: &[u8], out: &mut [u8]) -> Result<(), String> {
    let expected: usize = out.len();
    let mut reader: Reader<'_> = Reader::new(compressed);
    let mut written: usize = 0;
    while !reader.is_empty() {
        let control: u8 = reader.u8()?;
        match control {
            0..=127 => {
                let length: usize = usize::from(control) + 1;
                let end: usize = written
                    .checked_add(length)
                    .ok_or_else(|| PSD_ERROR_PACKBITS.to_string())?;
                if end > expected {
                    return Err(PSD_ERROR_PACKBITS.to_string());
                }
                out[written..end].copy_from_slice(reader.take(length)?);
                written = end;
            }
            128 => {}
            129..=255 => {
                let length: usize = 257 - usize::from(control);
                let value: u8 = reader.u8()?;
                let end: usize = written
                    .checked_add(length)
                    .ok_or_else(|| PSD_ERROR_PACKBITS.to_string())?;
                if end > expected {
                    return Err(PSD_ERROR_PACKBITS.to_string());
                }
                out[written..end].fill(value);
                written = end;
            }
        }
    }
    if written != expected {
        return Err(PSD_ERROR_PACKBITS.to_string());
    }
    Ok(())
}

/// Map a Photoshop blend key to the public blend enum.
///
/// # Arguments
/// - `&[u8; 4]` - Four-byte blend key.
///
/// # Returns
/// `Result<PsdBlend, String>` - Blend mode or an unsupported-key error.
fn parse_blend(code: &[u8; 4]) -> Result<PsdBlend, String> {
    match code {
        PSD_BLEND_NORMAL => Ok(PsdBlend::Normal),
        PSD_BLEND_DISSOLVE => Ok(PsdBlend::Dissolve),
        PSD_BLEND_DARKEN => Ok(PsdBlend::Darken),
        PSD_BLEND_MULTIPLY => Ok(PsdBlend::Multiply),
        PSD_BLEND_COLOR_BURN => Ok(PsdBlend::ColorBurn),
        PSD_BLEND_LINEAR_BURN => Ok(PsdBlend::LinearBurn),
        PSD_BLEND_DARKER_COLOR => Ok(PsdBlend::DarkerColor),
        PSD_BLEND_LIGHTEN => Ok(PsdBlend::Lighten),
        PSD_BLEND_SCREEN => Ok(PsdBlend::Screen),
        PSD_BLEND_COLOR_DODGE => Ok(PsdBlend::ColorDodge),
        PSD_BLEND_LINEAR_DODGE => Ok(PsdBlend::LinearDodge),
        PSD_BLEND_LIGHTER_COLOR => Ok(PsdBlend::LighterColor),
        PSD_BLEND_OVERLAY => Ok(PsdBlend::Overlay),
        PSD_BLEND_SOFT_LIGHT => Ok(PsdBlend::SoftLight),
        PSD_BLEND_HARD_LIGHT => Ok(PsdBlend::HardLight),
        PSD_BLEND_VIVID_LIGHT => Ok(PsdBlend::VividLight),
        PSD_BLEND_LINEAR_LIGHT => Ok(PsdBlend::LinearLight),
        PSD_BLEND_PIN_LIGHT => Ok(PsdBlend::PinLight),
        PSD_BLEND_HARD_MIX => Ok(PsdBlend::HardMix),
        PSD_BLEND_DIFFERENCE => Ok(PsdBlend::Difference),
        PSD_BLEND_EXCLUSION => Ok(PsdBlend::Exclusion),
        PSD_BLEND_SUBTRACT => Ok(PsdBlend::Subtract),
        PSD_BLEND_DIVIDE => Ok(PsdBlend::Divide),
        PSD_BLEND_HUE => Ok(PsdBlend::Hue),
        PSD_BLEND_SATURATION => Ok(PsdBlend::Saturation),
        PSD_BLEND_COLOR => Ok(PsdBlend::Color),
        PSD_BLEND_LUMINOSITY => Ok(PsdBlend::Luminosity),
        _ => Err(PSD_ERROR_BLEND.to_string()),
    }
}

/// Map a public blend mode to its Photoshop key.
///
/// # Arguments
/// - `PsdBlend` - Blend mode.
///
/// # Returns
/// `&'static [u8; 4]` - Four-byte blend key.
fn blend_code(blend: PsdBlend) -> &'static [u8; 4] {
    match blend {
        PsdBlend::Normal => PSD_BLEND_NORMAL,
        PsdBlend::Dissolve => PSD_BLEND_DISSOLVE,
        PsdBlend::Darken => PSD_BLEND_DARKEN,
        PsdBlend::Multiply => PSD_BLEND_MULTIPLY,
        PsdBlend::ColorBurn => PSD_BLEND_COLOR_BURN,
        PsdBlend::LinearBurn => PSD_BLEND_LINEAR_BURN,
        PsdBlend::DarkerColor => PSD_BLEND_DARKER_COLOR,
        PsdBlend::Lighten => PSD_BLEND_LIGHTEN,
        PsdBlend::Screen => PSD_BLEND_SCREEN,
        PsdBlend::ColorDodge => PSD_BLEND_COLOR_DODGE,
        PsdBlend::LinearDodge => PSD_BLEND_LINEAR_DODGE,
        PsdBlend::LighterColor => PSD_BLEND_LIGHTER_COLOR,
        PsdBlend::Overlay => PSD_BLEND_OVERLAY,
        PsdBlend::SoftLight => PSD_BLEND_SOFT_LIGHT,
        PsdBlend::HardLight => PSD_BLEND_HARD_LIGHT,
        PsdBlend::VividLight => PSD_BLEND_VIVID_LIGHT,
        PsdBlend::LinearLight => PSD_BLEND_LINEAR_LIGHT,
        PsdBlend::PinLight => PSD_BLEND_PIN_LIGHT,
        PsdBlend::HardMix => PSD_BLEND_HARD_MIX,
        PsdBlend::Difference => PSD_BLEND_DIFFERENCE,
        PsdBlend::Exclusion => PSD_BLEND_EXCLUSION,
        PsdBlend::Subtract => PSD_BLEND_SUBTRACT,
        PsdBlend::Divide => PSD_BLEND_DIVIDE,
        PsdBlend::Hue => PSD_BLEND_HUE,
        PsdBlend::Saturation => PSD_BLEND_SATURATION,
        PsdBlend::Color => PSD_BLEND_COLOR,
        PsdBlend::Luminosity => PSD_BLEND_LUMINOSITY,
    }
}

/// Encode one layer record and compress its channel payloads in parallel.
///
/// # Arguments
/// - `&PsdLayer` - Layer to encode.
/// - `u32` - Canvas width.
/// - `u32` - Canvas height.
/// - `u16` - Target bit depth (`8`, `16`, or `32`).
/// - `u16` - PSD or PSB file version.
///
/// # Returns
/// `Result<(Vec<u8>, Vec<Vec<u8>>), String>` - Layer record and channel payloads or a size error.
fn encode_layer(
    layer: &PsdLayer,
    width: u32,
    height: u32,
    depth: u16,
    version: u16,
) -> Result<(Vec<u8>, Vec<Vec<u8>>), String> {
    let (planes, _): ([Vec<u8>; 4], bool) = extract_rgba_planes_fused(layer.get_image(), depth);
    encode_layer_with_planes(layer, &planes, width, height, depth, version)
}

/// Encode one layer record and compress its pre-extracted channel planes in parallel.
///
/// # Arguments
/// - `&PsdLayer` - Layer to encode.
/// - `&[Vec<u8>; 4]` - Pre-extracted big-endian `[R, G, B, A]` planar channel bytes.
/// - `u32` - Canvas width.
/// - `u32` - Canvas height.
/// - `u16` - Target bit depth (`8`, `16`, or `32`).
/// - `u16` - PSD or PSB file version.
///
/// # Returns
/// `Result<(Vec<u8>, Vec<Vec<u8>>), String>` - Layer record and channel payloads or a size error.
fn encode_layer_with_planes(
    layer: &PsdLayer,
    planes: &[Vec<u8>; 4],
    width: u32,
    height: u32,
    depth: u16,
    version: u16,
) -> Result<(Vec<u8>, Vec<Vec<u8>>), String> {
    let has_mask: bool = layer.mask().is_some();
    let total_channels: usize = PSD_LAYER_CHANNELS as usize + usize::from(has_mask);
    let blocks: Vec<Vec<u8>> = (0..total_channels)
        .into_par_iter()
        .map(|index: usize| {
            let owned_mask: Vec<u8>;
            let plane: &[u8] = if index < PSD_LAYER_CHANNELS as usize {
                &planes[index]
            } else {
                owned_mask = extract_mask_plane_depth(layer.mask().unwrap_or(&[]), depth);
                &owned_mask
            };
            if version == PSB_VERSION {
                match encode_zip_prediction_plane_depth(plane, width, depth)? {
                    Some(block) => Ok(block),
                    None => encode_channel_depth(plane, width, height, depth, version),
                }
            } else {
                encode_channel_depth(plane, width, height, depth, version)
            }
        })
        .collect::<Result<Vec<Vec<u8>>, String>>()?;
    let mut record: Vec<u8> = Vec::new();
    push_i32(&mut record, 0);
    push_i32(&mut record, 0);
    push_i32(&mut record, height as i32);
    push_i32(&mut record, width as i32);
    push_u16(&mut record, PSD_LAYER_CHANNELS + u16::from(has_mask));
    for (index, id) in [
        PSD_CHANNEL_RED,
        PSD_CHANNEL_GREEN,
        PSD_CHANNEL_BLUE,
        PSD_CHANNEL_ALPHA,
    ]
    .into_iter()
    .enumerate()
    {
        push_i16(&mut record, id);
        push_length(&mut record, blocks[index].len(), version)?;
    }
    if has_mask {
        push_i16(&mut record, PSD_CHANNEL_MASK);
        push_length(&mut record, blocks[4].len(), version)?;
    }
    record.extend_from_slice(PSD_RESOURCE_SIGNATURE);
    record.extend_from_slice(blend_code(layer.get_blend()));
    record.push((layer.get_opacity() * 255.0).round() as u8);
    record.push(u8::from(layer.get_clipped()));
    record.push(if layer.get_visible() {
        0
    } else {
        PSD_FLAG_VISIBLE
    });
    record.push(0);
    let mut extra: Vec<u8> = Vec::new();
    push_layer_mask(&mut extra, layer, width, height)?;
    push_u32(&mut extra, 0);
    push_pascal_name(&mut extra, layer.get_name_ref())?;
    push_unicode_name(&mut extra, layer.get_name_ref())?;
    push_fill_opacity(&mut extra, layer.get_fill_opacity());
    push_section_divider(
        &mut extra,
        layer.get_section_divider(),
        layer.get_section_pass_through(),
    );
    push_u32(
        &mut record,
        u32::try_from(extra.len()).map_err(|_| PSD_ERROR_OUTPUT.to_string())?,
    );
    record.extend_from_slice(&extra);
    Ok((record, blocks))
}

/// Append an optional `iOpa` fill opacity block when fill opacity differs from 1.0.
///
/// # Arguments
/// - `&mut Vec<u8>` - Layer extra-data destination buffer.
/// - `f32` - Layer fill opacity in `0..=1`.
///
/// # Returns
/// `()` - Appends an `iOpa` additional-info block when non-default.
fn push_fill_opacity(bytes: &mut Vec<u8>, fill_opacity: f32) {
    if (fill_opacity - 1.0).abs() <= 1.0e-6 {
        return;
    }
    let byte: u8 = (fill_opacity.clamp(0.0, 1.0) * 255.0).round() as u8;
    bytes.extend_from_slice(PSD_RESOURCE_SIGNATURE);
    bytes.extend_from_slice(PSD_INFO_FILL_OPACITY);
    push_u32(bytes, 4);
    bytes.extend_from_slice(&[byte, 0, 0, 0]);
}

/// Append an optional `lsct` section divider block for layer folder group markers.
///
/// # Arguments
/// - `&mut Vec<u8>` - Layer extra-data destination buffer.
/// - `PsdSectionDivider` - Layer section divider type.
/// - `bool` - Whether the folder uses Pass Through blending.
///
/// # Returns
/// `()` - Appends an `lsct` additional-info block when `divider != Normal`.
fn push_section_divider(bytes: &mut Vec<u8>, divider: PsdSectionDivider, pass_through: bool) {
    let code: u32 = match divider {
        PsdSectionDivider::Normal => return,
        PsdSectionDivider::OpenFolder => 1,
        PsdSectionDivider::ClosedFolder => 2,
        PsdSectionDivider::BoundingSectionDivider => 3,
    };
    bytes.extend_from_slice(PSD_RESOURCE_SIGNATURE);
    bytes.extend_from_slice(PSD_INFO_SECTION);
    if pass_through {
        push_u32(bytes, 12);
        push_u32(bytes, code);
        bytes.extend_from_slice(PSD_RESOURCE_SIGNATURE);
        bytes.extend_from_slice(PSD_BLEND_PASS_THROUGH);
    } else {
        push_u32(bytes, 4);
        push_u32(bytes, code);
    }
}

/// Write the layer mask metadata record inside layer extra data.
///
/// # Arguments
/// - `&mut Vec<u8>` - Destination extra-data buffer.
/// - `&PsdLayer` - Source layer.
/// - `u32` - Canvas width.
/// - `u32` - Canvas height.
///
/// # Returns
/// `Result<(), String>` - Success or an output-size error.
fn push_layer_mask(
    bytes: &mut Vec<u8>,
    layer: &PsdLayer,
    width: u32,
    height: u32,
) -> Result<(), String> {
    if layer.mask().is_none() {
        push_u32(bytes, 0);
        return Ok(());
    }
    let mut data: Vec<u8> = Vec::new();
    for value in [0_i32, 0, height as i32, width as i32] {
        push_i32(&mut data, value);
    }
    data.push(255);
    data.push(if layer.get_mask_enabled() { 0 } else { 2 });
    let padding: usize = (4 - (data.len() % 4)) % 4;
    data.resize(data.len() + padding, 0);
    push_u32(
        bytes,
        u32::try_from(data.len()).map_err(|_| PSD_ERROR_OUTPUT.to_string())?,
    );
    bytes.extend_from_slice(&data);
    Ok(())
}

/// Split an RGBA32F image into all four big-endian planar buffers in a single parallel row pass.
///
/// # Arguments
/// - `&Rgba32FImage` - Source linear RGBA32F image.
/// - `u16` - Target bit depth (`8`, `16`, or `32`).
///
/// # Returns
/// `([Vec<u8>; 4], bool)` - Big-endian `[R, G, B, A]` planes and whether all pixels have `alpha > 0.0`.
fn extract_rgba_planes_fused(image: &Rgba32FImage, depth: u16) -> ([Vec<u8>; 4], bool) {
    let width: usize = image.width() as usize;
    let height: usize = image.height() as usize;
    let pixels: usize = width * height;
    let src_px: &[[f32; 4]] = image.as_raw().as_chunks::<4>().0;
    let elem_bytes: usize = usize::from(depth / 8);
    let row_bytes: usize = width * elem_bytes;
    let mut r_plane: Vec<u8> = vec![0; pixels * elem_bytes];
    let mut g_plane: Vec<u8> = vec![0; pixels * elem_bytes];
    let mut b_plane: Vec<u8> = vec![0; pixels * elem_bytes];
    let mut a_plane: Vec<u8> = vec![0; pixels * elem_bytes];
    let all_positive: bool = match depth {
        PSD_DEPTH_8 => {
            let srgb8_lut: &[u8] = linear_to_srgb_u8_lut();
            let lut_max: usize = SRGB_U16_LUT_LEN - 1;
            r_plane
                .par_chunks_exact_mut(row_bytes)
                .zip(g_plane.par_chunks_exact_mut(row_bytes))
                .zip(b_plane.par_chunks_exact_mut(row_bytes))
                .zip(a_plane.par_chunks_exact_mut(row_bytes))
                .zip(src_px.par_chunks_exact(width))
                .map(|((((rr, gr), br), ar), src_row): FusedPlaneRow<'_>| {
                    let mut row_pos: bool = true;
                    for idx in 0..width {
                        let px: [f32; 4] = src_row[idx];
                        if px[3] <= 0.0 {
                            row_pos = false;
                        }
                        rr[idx] = srgb8_lut
                            [((px[0].clamp(0.0, 1.0) * 65_535.0).round() as usize).min(lut_max)];
                        gr[idx] = srgb8_lut
                            [((px[1].clamp(0.0, 1.0) * 65_535.0).round() as usize).min(lut_max)];
                        br[idx] = srgb8_lut
                            [((px[2].clamp(0.0, 1.0) * 65_535.0).round() as usize).min(lut_max)];
                        ar[idx] = (px[3].clamp(0.0, 1.0) * 255.0).round() as u8;
                    }
                    row_pos
                })
                .reduce(|| true, |a: bool, b: bool| a && b)
        }
        PSD_DEPTH_16 => {
            let srgb16_table: &[f64] = srgb_u16_curve_table();
            r_plane
                .par_chunks_exact_mut(row_bytes)
                .zip(g_plane.par_chunks_exact_mut(row_bytes))
                .zip(b_plane.par_chunks_exact_mut(row_bytes))
                .zip(a_plane.par_chunks_exact_mut(row_bytes))
                .zip(src_px.par_chunks_exact(width))
                .map(|((((rr, gr), br), ar), src_row): FusedPlaneRow<'_>| {
                    let mut row_pos: bool = true;
                    let r_out: &mut [[u8; 2]] = rr.as_chunks_mut::<2>().0;
                    let g_out: &mut [[u8; 2]] = gr.as_chunks_mut::<2>().0;
                    let b_out: &mut [[u8; 2]] = br.as_chunks_mut::<2>().0;
                    let a_out: &mut [[u8; 2]] = ar.as_chunks_mut::<2>().0;
                    for idx in 0..width {
                        let px: [f32; 4] = src_row[idx];
                        if px[3] <= 0.0 {
                            row_pos = false;
                        }
                        r_out[idx] = linear_to_srgb_u16(px[0], srgb16_table).to_be_bytes();
                        g_out[idx] = linear_to_srgb_u16(px[1], srgb16_table).to_be_bytes();
                        b_out[idx] = linear_to_srgb_u16(px[2], srgb16_table).to_be_bytes();
                        a_out[idx] =
                            ((px[3].clamp(0.0, 1.0) * 65_535.0).round() as u16).to_be_bytes();
                    }
                    row_pos
                })
                .reduce(|| true, |a: bool, b: bool| a && b)
        }
        _ => r_plane
            .par_chunks_exact_mut(row_bytes)
            .zip(g_plane.par_chunks_exact_mut(row_bytes))
            .zip(b_plane.par_chunks_exact_mut(row_bytes))
            .zip(a_plane.par_chunks_exact_mut(row_bytes))
            .zip(src_px.par_chunks_exact(width))
            .map(|((((rr, gr), br), ar), src_row): FusedPlaneRow<'_>| {
                let mut row_pos: bool = true;
                let r_out: &mut [[u8; 4]] = rr.as_chunks_mut::<4>().0;
                let g_out: &mut [[u8; 4]] = gr.as_chunks_mut::<4>().0;
                let b_out: &mut [[u8; 4]] = br.as_chunks_mut::<4>().0;
                let a_out: &mut [[u8; 4]] = ar.as_chunks_mut::<4>().0;
                for idx in 0..width {
                    let px: [f32; 4] = src_row[idx];
                    if px[3] <= 0.0 {
                        row_pos = false;
                    }
                    r_out[idx] = px[0].to_be_bytes();
                    g_out[idx] = px[1].to_be_bytes();
                    b_out[idx] = px[2].to_be_bytes();
                    a_out[idx] = px[3].to_be_bytes();
                }
                row_pos
            })
            .reduce(|| true, |a: bool, b: bool| a && b),
    };
    ([r_plane, g_plane, b_plane, a_plane], all_positive)
}

/// Extract a layer mask plane at 8-bit, 16-bit, or 32-bit float depth in parallel.
///
/// # Arguments
/// - `&[f32]` - Full-canvas linear mask samples in `0..=1`.
/// - `u16` - Target bit depth (`8`, `16`, or `32`).
///
/// # Returns
/// `Vec<u8>` - Big-endian planar mask bytes.
fn extract_mask_plane_depth(samples: &[f32], depth: u16) -> Vec<u8> {
    match depth {
        PSD_DEPTH_8 => samples
            .par_iter()
            .map(|value: &f32| (value.clamp(0.0, 1.0) * 255.0).round() as u8)
            .collect(),
        PSD_DEPTH_16 => {
            let mut plane: Vec<u8> = vec![0; samples.len() * 2];
            plane
                .par_chunks_exact_mut(2)
                .zip(samples.par_iter())
                .with_min_len(4096)
                .for_each(|(dst, value): (&mut [u8], &f32)| {
                    let code: u16 = (value.clamp(0.0, 1.0) * 65_535.0).round() as u16;
                    dst.copy_from_slice(&code.to_be_bytes());
                });
            plane
        }
        _ => {
            let mut plane: Vec<u8> = vec![0; samples.len() * 4];
            plane
                .par_chunks_exact_mut(4)
                .zip(samples.par_iter())
                .with_min_len(4096)
                .for_each(|(dst, value): (&mut [u8], &f32)| {
                    dst.copy_from_slice(&value.clamp(0.0, 1.0).to_be_bytes());
                });
            plane
        }
    }
}

/// Compress a channel plane using PSD/PSB ZIP with horizontal prediction for 8/16/32-bit depth.
///
/// # Arguments
/// - `&[u8]` - Uncompressed big-endian planar channel bytes.
/// - `u32` - Plane width in pixels.
/// - `u16` - Bits per sample (`8`, `16`, or `32`).
///
/// # Returns
/// `Result<Option<Vec<u8>>, String>` - Compression-tagged ZIP-prediction block or an error.
fn encode_zip_prediction_plane_depth(
    plane: &[u8],
    width: u32,
    depth: u16,
) -> Result<Option<Vec<u8>>, String> {
    let row_bytes: usize = (width as usize)
        .checked_mul(usize::from(depth / 8))
        .ok_or_else(|| PSD_ERROR_LENGTH.to_string())?;
    let w: usize = width as usize;
    let mut predicted: Vec<u8> = vec![0; plane.len()];
    match depth {
        PSD_DEPTH_8 => {
            predicted
                .par_chunks_exact_mut(row_bytes)
                .zip(plane.par_chunks_exact(row_bytes))
                .for_each(|(dst, src): (&mut [u8], &[u8])| {
                    let mut prev: u8 = 0;
                    for (d, &s) in dst.iter_mut().zip(src.iter()) {
                        *d = s.wrapping_sub(prev);
                        prev = s;
                    }
                });
        }
        PSD_DEPTH_16 => {
            predicted
                .par_chunks_exact_mut(row_bytes)
                .zip(plane.par_chunks_exact(row_bytes))
                .for_each(|(dst, src): (&mut [u8], &[u8])| {
                    let mut prev: u16 = 0;
                    for (d, s) in dst
                        .as_chunks_mut::<2>()
                        .0
                        .iter_mut()
                        .zip(src.as_chunks::<2>().0.iter())
                    {
                        let cur: u16 = u16::from_be_bytes(*s);
                        *d = cur.wrapping_sub(prev).to_be_bytes();
                        prev = cur;
                    }
                });
        }
        _ => {
            predicted
                .par_chunks_exact_mut(row_bytes)
                .zip(plane.par_chunks_exact(row_bytes))
                .for_each(|(dst, src): (&mut [u8], &[u8])| {
                    for pixel in 0..w {
                        dst[pixel] = src[pixel * 4];
                        dst[w + pixel] = src[pixel * 4 + 1];
                        dst[w * 2 + pixel] = src[pixel * 4 + 2];
                        dst[w * 3 + pixel] = src[pixel * 4 + 3];
                    }
                    for index in (1..row_bytes).rev() {
                        dst[index] = dst[index].wrapping_sub(dst[index - 1]);
                    }
                });
        }
    }
    let mut encoder: ZlibEncoder<Vec<u8>> = ZlibEncoder::new(Vec::new(), Compression::fast());
    encoder
        .write_all(&predicted)
        .map_err(|_| PSD_ERROR_COMPRESSION.to_string())?;
    let compressed: Vec<u8> = encoder
        .finish()
        .map_err(|_| PSD_ERROR_COMPRESSION.to_string())?;
    let mut output: Vec<u8> = Vec::with_capacity(2 + compressed.len());
    push_u16(&mut output, PSD_COMPRESSION_ZIP_PREDICTION);
    output.extend_from_slice(&compressed);
    Ok(Some(output))
}

/// Encode a channel plane using PackBits RLE or RAW fallback for any supported bit depth.
///
/// # Arguments
/// - `&[u8]` - Planar sample bytes.
/// - `u32` - Plane width.
/// - `u32` - Plane height.
/// - `u16` - Bits per sample (`8`, `16`, or `32`).
/// - `u16` - PSD v1 or PSB v2 file version.
///
/// # Returns
/// `Result<Vec<u8>, String>` - Compression-tagged channel bytes or a size error.
fn encode_channel_depth(
    plane: &[u8],
    width: u32,
    height: u32,
    depth: u16,
    version: u16,
) -> Result<Vec<u8>, String> {
    let row_bytes: usize = (width as usize)
        .checked_mul(usize::from(depth / 8))
        .ok_or_else(|| PSD_ERROR_LENGTH.to_string())?;
    let max_row: usize = if version == PSB_VERSION {
        u32::MAX as usize
    } else {
        usize::from(u16::MAX)
    };
    if row_bytes > max_row {
        let mut block: Vec<u8> = Vec::with_capacity(2 + plane.len());
        push_u16(&mut block, PSD_COMPRESSION_RAW);
        block.extend_from_slice(plane);
        return Ok(block);
    }
    if let Some(block) = encode_rle_plane(plane, row_bytes, height, version)? {
        return Ok(block);
    }
    let mut block: Vec<u8> = Vec::with_capacity(2 + plane.len());
    push_u16(&mut block, PSD_COMPRESSION_RAW);
    block.extend_from_slice(plane);
    Ok(block)
}

/// Encode a complete PackBits channel in parallel when every row length fits.
///
/// # Arguments
/// - `&[u8]` - Planar sample bytes.
/// - `usize` - Bytes per row.
/// - `u32` - Plane height.
/// - `u16` - PSD v1 or PSB v2 file version.
///
/// # Returns
/// `Result<Option<Vec<u8>>, String>` - Compression-tagged bytes, fallback signal, or an error.
fn encode_rle_plane(
    plane: &[u8],
    row_bytes: usize,
    height: u32,
    version: u16,
) -> Result<Option<Vec<u8>>, String> {
    let max_row: usize = if version == PSB_VERSION {
        u32::MAX as usize
    } else {
        usize::from(u16::MAX)
    };
    let expected_bytes: usize = row_bytes
        .checked_mul(height as usize)
        .ok_or_else(|| PSD_ERROR_LENGTH.to_string())?;
    if plane.len() != expected_bytes {
        return Err(PSD_ERROR_LENGTH.to_string());
    }
    let strip_rows: usize = 16;
    let strip_bytes: usize = row_bytes
        .checked_mul(strip_rows)
        .ok_or_else(|| PSD_ERROR_LENGTH.to_string())?;
    let strips: Vec<(Vec<u8>, Vec<usize>)> = if height >= 32 {
        plane
            .par_chunks(strip_bytes)
            .map(|strip: &[u8]| encode_packbits_strip(strip, row_bytes))
            .collect()
    } else {
        plane
            .chunks(strip_bytes)
            .map(|strip: &[u8]| encode_packbits_strip(strip, row_bytes))
            .collect()
    };
    let mut payload_len: usize = 0_usize;
    for (buf, lens) in &strips {
        for &rlen in lens {
            if rlen > max_row {
                return Ok(None);
            }
        }
        payload_len += buf.len();
    }
    let table_len: usize = height as usize * if version == PSB_VERSION { 4 } else { 2 };
    let mut output: Vec<u8> = Vec::with_capacity(2 + table_len + payload_len);
    push_u16(&mut output, PSD_COMPRESSION_RLE);
    for (_, lens) in &strips {
        for &rlen in lens {
            if version == PSB_VERSION {
                push_u32(
                    &mut output,
                    u32::try_from(rlen).map_err(|_| PSD_ERROR_OUTPUT.to_string())?,
                );
            } else {
                push_u16(
                    &mut output,
                    u16::try_from(rlen).map_err(|_| PSD_ERROR_OUTPUT.to_string())?,
                );
            }
        }
    }
    for (buf, _) in strips {
        output.extend_from_slice(&buf);
    }
    Ok(Some(output))
}

/// Encode a contiguous strip of PSD rows with PackBits into one shared output buffer.
///
/// # Arguments
/// - `&[u8]` - Uncompressed strip bytes containing whole rows of `row_bytes`.
/// - `usize` - Byte width of one row.
///
/// # Returns
/// `(Vec<u8>, Vec<usize>)` - Concatenated PackBits row bytes and per-row encoded lengths.
fn encode_packbits_strip(strip: &[u8], row_bytes: usize) -> (Vec<u8>, Vec<usize>) {
    let row_count: usize = strip.len() / row_bytes;
    let mut buf: Vec<u8> = Vec::with_capacity(strip.len() + (strip.len() >> 6) + row_count * 2);
    let mut lens: Vec<usize> = Vec::with_capacity(row_count);
    for row in strip.chunks_exact(row_bytes) {
        let start: usize = buf.len();
        encode_packbits_row_into(row, &mut buf);
        lens.push(buf.len() - start);
    }
    (buf, lens)
}

/// Append one PackBits-compressed PSD row directly into `output`.
///
/// # Arguments
/// - `&[u8]` - Uncompressed row bytes.
/// - `&mut Vec<u8>` - Destination byte buffer.
///
/// # Returns
/// `()` - Appends PackBits literal and repeat packets in place.
fn encode_packbits_row_into(row: &[u8], output: &mut Vec<u8>) {
    let len: usize = row.len();
    let mut position: usize = 0;
    while position < len {
        let b0: u8 = row[position];
        if position + 2 < len && row[position + 1] == b0 && row[position + 2] == b0 {
            let mut run: usize = 3;
            let max_run: usize = (len - position).min(128);
            while run < max_run && row[position + run] == b0 {
                run += 1;
            }
            output.push((257 - run) as u8);
            output.push(b0);
            position += run;
            continue;
        }
        let start: usize = position;
        position += 1;
        let limit: usize = (start + 128).min(len);
        while position < limit {
            if position + 2 < len
                && row[position] == row[position + 1]
                && row[position] == row[position + 2]
            {
                break;
            }
            position += 1;
        }
        let literal: &[u8] = &row[start..position];
        output.push((literal.len() - 1) as u8);
        output.extend_from_slice(literal);
    }
}

/// Append a padded ASCII or UTF-8 Pascal layer name.
///
/// # Arguments
/// - `&mut Vec<u8>` - Destination byte buffer.
/// - `&str` - Layer name.
///
/// # Returns
/// `Result<(), String>` - Success or a name-size error.
fn push_pascal_name(bytes: &mut Vec<u8>, name: &str) -> Result<(), String> {
    let mut length: usize = name.len();
    if length > PSD_NAME_MAX {
        length = PSD_NAME_MAX;
        while !name.is_char_boundary(length) {
            length -= 1;
        }
    }
    let name_bytes: &[u8] = &name.as_bytes()[..length];
    bytes.push(u8::try_from(length).map_err(|_| PSD_ERROR_OUTPUT.to_string())?);
    bytes.extend_from_slice(name_bytes);
    let padding: usize = (4 - ((length + 1) % 4)) % 4;
    bytes.resize(bytes.len() + padding, 0);
    Ok(())
}

/// Append the Unicode layer-name additional-info block when needed.
///
/// # Arguments
/// - `&mut Vec<u8>` - Destination byte buffer.
/// - `&str` - Layer name.
///
/// # Returns
/// `Result<(), String>` - Success or a name-size error.
fn push_unicode_name(bytes: &mut Vec<u8>, name: &str) -> Result<(), String> {
    if name.is_ascii() && name.len() <= PSD_NAME_MAX {
        return Ok(());
    }
    let mut units: Vec<u16> = Vec::with_capacity(name.len());
    for value in name.chars() {
        let mut buffer: [u16; 2] = [0; 2];
        let encoded: &mut [u16] = value.encode_utf16(&mut buffer);
        units.extend_from_slice(encoded);
    }
    let data_length: usize = units
        .len()
        .checked_mul(2)
        .and_then(|value: usize| value.checked_add(4))
        .ok_or_else(|| PSD_ERROR_OUTPUT.to_string())?;
    bytes.extend_from_slice(PSD_RESOURCE_SIGNATURE);
    bytes.extend_from_slice(PSD_INFO_UNICODE);
    push_u32(
        bytes,
        u32::try_from(data_length).map_err(|_| PSD_ERROR_OUTPUT.to_string())?,
    );
    push_u32(
        bytes,
        u32::try_from(units.len()).map_err(|_| PSD_ERROR_OUTPUT.to_string())?,
    );
    for unit in units {
        push_u16(bytes, unit);
    }
    Ok(())
}

/// Return the byte width of a PSD v1 (4) or PSB v2 (8) length field.
///
/// # Arguments
/// - `u16` - PSD or PSB file version.
///
/// # Returns
/// `usize` - Length field width in bytes.
fn length_width(version: u16) -> usize {
    if version == PSB_VERSION { 8 } else { 4 }
}

/// Append a 32-bit (PSD) or 64-bit (PSB) big-endian section length.
///
/// # Arguments
/// - `&mut Vec<u8>` - Destination byte buffer.
/// - `usize` - Byte length value.
/// - `u16` - PSD or PSB file version.
///
/// # Returns
/// `Result<(), String>` - Success or an output-bounds error.
fn push_length(bytes: &mut Vec<u8>, value: usize, version: u16) -> Result<(), String> {
    if version == PSB_VERSION {
        let value: u64 = u64::try_from(value).map_err(|_| PSD_ERROR_OUTPUT.to_string())?;
        bytes.extend_from_slice(&value.to_be_bytes());
    } else {
        push_u32(
            bytes,
            u32::try_from(value).map_err(|_| PSD_ERROR_OUTPUT.to_string())?,
        );
    }
    Ok(())
}

/// Patch a 32-bit (PSD) or 64-bit (PSB) big-endian section length in place.
///
/// # Arguments
/// - `&mut [u8]` - Destination byte buffer.
/// - `usize` - Byte offset of the length field.
/// - `usize` - Byte length value.
/// - `u16` - PSD or PSB file version.
///
/// # Returns
/// `Result<(), String>` - Success or an output-bounds error.
fn write_length(bytes: &mut [u8], offset: usize, value: usize, version: u16) -> Result<(), String> {
    if version == PSB_VERSION {
        let value: u64 = u64::try_from(value).map_err(|_| PSD_ERROR_OUTPUT.to_string())?;
        let target: &mut [u8] = bytes
            .get_mut(offset..offset + 8)
            .ok_or_else(|| PSD_ERROR_OUTPUT.to_string())?;
        target.copy_from_slice(&value.to_be_bytes());
        Ok(())
    } else {
        write_u32(
            bytes,
            offset,
            u32::try_from(value).map_err(|_| PSD_ERROR_OUTPUT.to_string())?,
        )
    }
}

/// Append an unsigned 16-bit integer in big-endian order.
///
/// # Arguments
/// - `&mut Vec<u8>` - Destination byte buffer.
/// - `u16` - Integer value.
///
/// # Returns
/// `()` - Appends two bytes.
fn push_u16(bytes: &mut Vec<u8>, value: u16) {
    bytes.extend_from_slice(&value.to_be_bytes());
}

/// Append an unsigned 32-bit integer in big-endian order.
///
/// # Arguments
/// - `&mut Vec<u8>` - Destination byte buffer.
/// - `u32` - Integer value.
///
/// # Returns
/// `()` - Appends four bytes.
fn push_u32(bytes: &mut Vec<u8>, value: u32) {
    bytes.extend_from_slice(&value.to_be_bytes());
}

/// Append a signed 16-bit integer in big-endian order.
///
/// # Arguments
/// - `&mut Vec<u8>` - Destination byte buffer.
/// - `i16` - Integer value.
///
/// # Returns
/// `()` - Appends two bytes.
fn push_i16(bytes: &mut Vec<u8>, value: i16) {
    push_u16(bytes, value as u16);
}

/// Append a signed 32-bit integer in big-endian order.
///
/// # Arguments
/// - `&mut Vec<u8>` - Destination byte buffer.
/// - `i32` - Integer value.
///
/// # Returns
/// `()` - Appends four bytes.
fn push_i32(bytes: &mut Vec<u8>, value: i32) {
    push_u32(bytes, value as u32);
}

/// Patch a big-endian unsigned 32-bit field in place.
///
/// # Arguments
/// - `&mut [u8]` - Mutable byte buffer.
/// - `usize` - Field offset.
/// - `u32` - Integer value.
///
/// # Returns
/// `Result<(), String>` - Success or a bounds error.
fn write_u32(bytes: &mut [u8], offset: usize, value: u32) -> Result<(), String> {
    let target: &mut [u8] = bytes
        .get_mut(offset..offset + 4)
        .ok_or_else(|| PSD_ERROR_OUTPUT.to_string())?;
    target.copy_from_slice(&value.to_be_bytes());
    Ok(())
}
