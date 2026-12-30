use super::*;

/// Decode a bounded PSD v1 or PSB v2 RGB file into ordered layers.
///
/// # Arguments
/// - `&[u8]` - Complete PSD file bytes.
///
/// # Returns
/// `Result<Vec<PsdLayer>, String>` - Bottom-to-top layers or a descriptive error.
pub(crate) fn decode_psd(bytes: &[u8]) -> Result<Vec<PsdLayer>, String> {
    decode_psd_inner(bytes, false)
}

/// Decode a PSD v1 or PSB v2 RGB file with permissive Adobe Photoshop compatibility.
///
/// # Arguments
/// - `&[u8]` - Complete PSD or PSB file bytes.
///
/// # Returns
/// `Result<Vec<PsdLayer>, String>` - Bottom-to-top layers or a descriptive error.
pub(crate) fn decode_psd_compat(bytes: &[u8]) -> Result<Vec<PsdLayer>, String> {
    decode_psd_inner(bytes, true)
}

/// Internal PSD/PSB decoder supporting both strict and permissive modes.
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
    if reader.u16()? != PSD_RGB_MODE {
        return Err(PSD_ERROR_MODE.to_string());
    }
    if (!compat && !(3..=PSD_COMPOSITE_CHANNELS).contains(&channels)) || (compat && channels < 3) {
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
    let layers: Vec<PsdLayer> =
        parse_layer_mask(layer_mask, width, height, depth, version, compat)?;
    if layers.is_empty() {
        let image: Rgba32FImage = decode_composite(
            &mut reader,
            (width, height),
            depth,
            channels,
            true,
            version,
            compat,
        )?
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
        decode_composite(
            &mut reader,
            (width, height),
            depth,
            channels,
            false,
            version,
            compat,
        )?;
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
    encode_document(layers, PSD_VERSION)
}

/// Encode ordered layers using the requested PSD or PSB version.
///
/// # Arguments
/// - `&[PsdLayer]` - Validated layers sharing one canvas.
/// - `u16` - PSD version one or PSB version two.
///
/// # Returns
/// `Result<Vec<u8>, String>` - Encoded bytes or a validation error.
pub(crate) fn encode_document(layers: &[PsdLayer], version: u16) -> Result<Vec<u8>, String> {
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
    }
    let mut bytes: Vec<u8> = psd_header(width, height, PSD_DEPTH_32, version);
    let layer_mask_offset: usize = bytes.len();
    let _: Result<(), String> = push_length(&mut bytes, 0, version);
    let mut layer_info: Vec<u8> = Vec::new();
    push_i16(
        &mut layer_info,
        i16::try_from(layers.len()).map_err(|_| PSD_ERROR_LAYERS.to_string())?,
    );
    let mut channel_data: Vec<Vec<Vec<u8>>> = Vec::new();
    for layer in layers {
        let (record, blocks): (Vec<u8>, Vec<Vec<u8>>) =
            encode_layer(layer, width, height, version)?;
        layer_info.extend_from_slice(&record);
        channel_data.push(blocks);
    }
    for blocks in channel_data {
        for block in blocks {
            layer_info.extend_from_slice(&block);
        }
    }
    push_length(&mut bytes, layer_info.len(), version)?;
    bytes.extend_from_slice(&layer_info);
    push_u32(&mut bytes, 0);
    let layer_mask_length: usize = bytes.len() - layer_mask_offset - length_width(version);
    write_length(&mut bytes, layer_mask_offset, layer_mask_length, version)?;
    let composite: Rgba32FImage = composite_layers(layers, width, height)?;
    push_u16(&mut bytes, PSD_COMPRESSION_RAW);
    for channel in 0..PSD_LAYER_CHANNELS {
        bytes.extend_from_slice(&extract_plane(&composite, channel as usize));
    }
    if version == PSD_VERSION && bytes.len() > MAX_INPUT_BYTES {
        return Err(PSD_ERROR_OUTPUT.to_string());
    }
    Ok(bytes)
}

/// Composite visible layers from bottom to top in linear light.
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
    for (index, layer) in layers.iter().enumerate() {
        let clipped: bool = layer.get_clipped() && index > 0 && layers[index - 1].get_visible();
        if !layer.get_visible() {
            previous_clipped = false;
            continue;
        }
        let opacity: f32 = layer.get_opacity();
        if opacity == 0.0 {
            previous_clipped = clipped;
            continue;
        }
        let blend: PsdBlend = layer.get_blend();
        let mask: Option<&[f32]> = if layer.get_mask_enabled() {
            layer.mask()
        } else {
            None
        };
        if clipped {
            let base: &PsdLayer = &layers[index - 1];
            let base_mask: Option<&[f32]> = if base.get_mask_enabled() {
                base.mask()
            } else {
                None
            };
            let inherit_previous: bool = previous_clipped;
            pixels
                .par_chunks_exact_mut(4)
                .zip(layer.get_image().as_raw().par_chunks_exact(4))
                .enumerate()
                .zip(previous_clip.par_iter_mut())
                .with_min_len(4096)
                .for_each(|((index, (out, pixel)), inherited): ClippedPixel<'_>| {
                    let base_alpha: f32 = base.get_image().as_raw()[index * 4 + 3]
                        * base_mask.map_or(1.0, |values: &[f32]| values[index])
                        * base.get_opacity();
                    let clip: f32 = base_alpha * if inherit_previous { *inherited } else { 1.0 };
                    *inherited = clip;
                    let alpha: f32 = pixel[3]
                        * mask.map_or(1.0, |values: &[f32]| values[index])
                        * opacity
                        * clip;
                    if alpha <= 0.0 {
                        return;
                    }
                    let x: u32 = (index % width as usize) as u32;
                    let y: u32 = (index / width as usize) as u32;
                    composite_pixel(out, [pixel[0], pixel[1], pixel[2], alpha], blend, x, y);
                });
            previous_clipped = true;
        } else {
            previous_clipped = false;
            pixels
                .par_chunks_exact_mut(4)
                .zip(layer.get_image().as_raw().par_chunks_exact(4))
                .enumerate()
                .with_min_len(4096)
                .for_each(|(index, (out, pixel)): (usize, (&mut [f32], &[f32]))| {
                    let alpha: f32 =
                        pixel[3] * mask.map_or(1.0, |values: &[f32]| values[index]) * opacity;
                    if alpha <= 0.0 {
                        return;
                    }
                    let x: u32 = (index % width as usize) as u32;
                    let y: u32 = (index / width as usize) as u32;
                    composite_pixel(out, [pixel[0], pixel[1], pixel[2], alpha], blend, x, y);
                });
        }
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

/// Build a PSD v1 or PSB v2 RGB header.
///
/// # Arguments
/// - `u32` - Canvas width.
/// - `u32` - Canvas height.
/// - `u16` - Bits per sample.
///
/// # Returns
/// `Vec<u8>` - Header through the image-resources section.
fn psd_header(width: u32, height: u32, depth: u16, version: u16) -> Vec<u8> {
    let mut bytes: Vec<u8> = PSD_SIGNATURE.to_vec();
    push_u16(&mut bytes, version);
    bytes.extend_from_slice(&[0; 6]);
    push_u16(&mut bytes, PSD_COMPOSITE_CHANNELS);
    push_u32(&mut bytes, height);
    push_u32(&mut bytes, width);
    push_u16(&mut bytes, depth);
    push_u16(&mut bytes, PSD_RGB_MODE);
    push_u32(&mut bytes, 0);
    let _: Result<(), String> = push_length(&mut bytes, 0, PSD_VERSION);
    bytes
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
/// - `u32` - Canvas width.
/// - `u32` - Canvas height.
/// - `u16` - Bits per sample.
/// - `u16` - PSD or PSB file version.
/// - `bool` - Permissive compatibility mode.
///
/// # Returns
/// `Result<Vec<PsdLayer>, String>` - File-ordered layers or a descriptive error.
fn parse_layer_mask(
    bytes: &[u8],
    width: u32,
    height: u32,
    depth: u16,
    version: u16,
    compat: bool,
) -> Result<Vec<PsdLayer>, String> {
    if bytes.is_empty() {
        return Ok(Vec::new());
    }
    let mut reader: Reader<'_> = Reader::new(bytes);
    let layer_info_length: usize = reader.length(version)?;
    let layer_info: &[u8] = reader.take(layer_info_length)?;
    let global_mask_length: usize = if !compat || reader.remaining() >= 4 {
        reader.u32()? as usize
    } else {
        0
    };
    if global_mask_length != 0 {
        if compat {
            reader.skip(global_mask_length)?;
        } else {
            return Err(PSD_ERROR_MASK.to_string());
        }
    }
    let mut lr_layers: Option<Vec<PsdLayer>> = None;
    if !reader.is_empty() {
        if !compat {
            return Err(PSD_ERROR_LENGTH.to_string());
        }
        lr_layers = parse_additional_layer_sections(&mut reader, width, height, depth, version)?;
    }
    if layer_info.is_empty() {
        return Ok(lr_layers.unwrap_or_default());
    }
    let parsed: Vec<PsdLayer> =
        parse_layer_info_block(layer_info, width, height, depth, version, compat)?;
    if parsed.is_empty() {
        return Ok(lr_layers.unwrap_or_default());
    }
    Ok(parsed)
}

/// Scans trailing additional layer info blocks for Photoshop 16/32-bit `Lr16`/`Lr32` layer lists.
///
/// # Arguments
/// - `&mut Reader<'_>` - Reader positioned after global layer mask info.
/// - `u32` - Canvas width.
/// - `u32` - Canvas height.
/// - `u16` - Bit depth.
/// - `u16` - PSD or PSB version.
///
/// # Returns
/// `Result<Option<Vec<PsdLayer>>, String>` - Decoded layers if `Lr16`/`Lr32` was present.
fn parse_additional_layer_sections(
    reader: &mut Reader<'_>,
    width: u32,
    height: u32,
    depth: u16,
    version: u16,
) -> Result<Option<Vec<PsdLayer>>, String> {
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
            version == PSB_VERSION && (&key == PSD_INFO_LR16 || &key == PSD_INFO_LR32);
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
            let layers: Vec<PsdLayer> =
                parse_layer_info_block(payload, width, height, depth, version, true)?;
            if !layers.is_empty() {
                return Ok(Some(layers));
            }
        }
    }
    Ok(None)
}

/// Parses one layer-info section payload into ordered `PsdLayer` entries.
///
/// # Arguments
/// - `&[u8]` - Layer-info bytes starting with signed layer count.
/// - `u32` - Canvas width.
/// - `u32` - Canvas height.
/// - `u16` - Bit depth.
/// - `u16` - PSD or PSB version.
/// - `bool` - Permissive Adobe compatibility mode.
///
/// # Returns
/// `Result<Vec<PsdLayer>, String>` - Decoded layers.
fn parse_layer_info_block(
    layer_info: &[u8],
    width: u32,
    height: u32,
    depth: u16,
    version: u16,
    compat: bool,
) -> Result<Vec<PsdLayer>, String> {
    let mut layer_reader: Reader<'_> = Reader::new(layer_info);
    let count: usize = usize::from(layer_reader.i16()?.unsigned_abs());
    if count == 0 {
        if !compat && !layer_reader.is_empty() {
            let global_info_length: usize = layer_reader.u32()? as usize;
            if global_info_length != 0 || !layer_reader.is_empty() {
                return Err(PSD_ERROR_LENGTH.to_string());
            }
        }
        return Ok(Vec::new());
    }
    validate_frame_count(count)?;
    let canvas_pixels: usize = (width as usize)
        .checked_mul(height as usize)
        .ok_or_else(|| PSD_ERROR_LENGTH.to_string())?;
    let mut total_pixels: usize = 0_usize;
    let mut records: Vec<PsdLayerRecord> = Vec::with_capacity(count);
    for _ in 0..count {
        total_pixels = total_pixels
            .checked_add(canvas_pixels)
            .ok_or_else(|| FORMAT_ERROR_MEMORY.to_string())?;
        validate_total_pixels(total_pixels)?;
        records.push(parse_layer_record(
            &mut layer_reader,
            width,
            height,
            version,
            compat,
        )?);
    }
    let mut layers: Vec<PsdLayer> = Vec::with_capacity(count);
    for record in records {
        layers.push(decode_layer_record(
            record,
            &mut layer_reader,
            width,
            height,
            depth,
            version,
            compat,
        )?);
    }
    if !compat && !layer_reader.is_empty() {
        let padding_length: usize = layer_reader.remaining();
        if padding_length > 4 {
            return Err(PSD_ERROR_LENGTH.to_string());
        }
        let padding: &[u8] = layer_reader.take(padding_length)?;
        if padding.iter().any(|value: &u8| *value != 0) {
            return Err(PSD_ERROR_LENGTH.to_string());
        }
    }
    Ok(layers)
}

/// Parse one layer record without reading its channel payload.
///
/// # Arguments
/// - `&mut Reader<'_>` - Cursor positioned at the layer rectangle.
/// - `u32` - Canvas width.
/// - `u32` - Canvas height.
/// - `u16` - PSD or PSB file version.
/// - `bool` - Permissive compatibility mode.
///
/// # Returns
/// `Result<PsdLayerRecord, String>` - Validated layer metadata or a descriptive error.
fn parse_layer_record(
    reader: &mut Reader<'_>,
    canvas_width: u32,
    canvas_height: u32,
    version: u16,
    compat: bool,
) -> Result<PsdLayerRecord, String> {
    let top: i32 = reader.i32()?;
    let left: i32 = reader.i32()?;
    let bottom: i32 = reader.i32()?;
    let right: i32 = reader.i32()?;
    if compat {
        if right < left || bottom < top {
            return Err(PSD_ERROR_RECT.to_string());
        }
    } else {
        let out_of_bounds: bool = left < 0
            || top < 0
            || right <= left
            || bottom <= top
            || i64::from(right) > i64::from(canvas_width)
            || i64::from(bottom) > i64::from(canvas_height);
        if out_of_bounds {
            return Err(PSD_ERROR_RECT.to_string());
        }
    }
    let channel_count: u16 = reader.u16()?;
    if !compat && channel_count != PSD_LAYER_CHANNELS && channel_count != PSD_LAYER_CHANNELS + 1 {
        return Err(PSD_ERROR_LAYER_CHANNELS.to_string());
    }
    if compat && channel_count < 3 {
        return Err(PSD_ERROR_LAYER_CHANNELS.to_string());
    }
    let mut ids: Vec<i16> = Vec::with_capacity(usize::from(channel_count));
    let mut lengths: Vec<u64> = Vec::with_capacity(usize::from(channel_count));
    let mut seen: [bool; 5] = [false; 5];
    for _ in 0..channel_count {
        let id: i16 = reader.i16()?;
        let length: u64 = reader.length(version)? as u64;
        let known: Option<usize> = match id {
            PSD_CHANNEL_RED => Some(0),
            PSD_CHANNEL_GREEN => Some(1),
            PSD_CHANNEL_BLUE => Some(2),
            PSD_CHANNEL_ALPHA => Some(3),
            PSD_CHANNEL_MASK => Some(4),
            _ => None,
        };
        if let Some(channel) = known {
            if seen[channel] {
                return Err(PSD_ERROR_LAYER_CHANNELS.to_string());
            }
            seen[channel] = true;
        } else if !compat {
            return Err(PSD_ERROR_LAYER_CHANNELS.to_string());
        }
        ids.push(id);
        lengths.push(length);
    }
    if compat {
        if seen[..3].contains(&false) {
            return Err(PSD_ERROR_LAYER_CHANNELS.to_string());
        }
    } else if seen[..4].contains(&false) || (channel_count == 4) == seen[4] {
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
        Err(_) if compat => PsdBlend::Normal,
        Err(err) => return Err(err),
    };
    let opacity: f32 = f32::from(reader.u8()?) / 255.0;
    let clipped: u8 = reader.u8()?;
    if !compat && clipped > 1 {
        return Err(PSD_ERROR_CLIPPING.to_string());
    }
    let flags: u8 = reader.u8()?;
    if !compat && flags & !PSD_FLAG_SUPPORTED != 0 {
        return Err(PSD_ERROR_FLAGS.to_string());
    }
    reader.skip(1)?;
    let extra_length: usize = reader.u32()? as usize;
    let extra_bytes: &[u8] = reader.take(extra_length)?;
    let (name, mask): (String, Option<PsdMaskRecord>) =
        parse_layer_extra(extra_bytes, canvas_width, canvas_height, compat)?;
    Ok(PsdLayerRecord {
        name,
        visible: flags & PSD_FLAG_VISIBLE == 0,
        opacity,
        blend,
        rect: [left, top, right, bottom],
        ids,
        lengths,
        mask,
        clipped: clipped == 1,
        has_alpha: seen[3],
    })
}

/// Decode channel payloads that follow all layer records.
///
/// # Arguments
/// - `PsdLayerRecord` - Validated layer metadata.
/// - `&mut Reader<'_>` - Cursor positioned at the layer channel payload.
/// - `u32` - Canvas width.
/// - `u32` - Canvas height.
/// - `u16` - Bits per sample.
/// - `u16` - PSD or PSB file version.
/// - `bool` - Permissive compatibility mode.
///
/// # Returns
/// `Result<PsdLayer, String>` - Validated full-canvas layer or a descriptive error.
fn decode_layer_record(
    record: PsdLayerRecord,
    reader: &mut Reader<'_>,
    canvas_width: u32,
    canvas_height: u32,
    depth: u16,
    version: u16,
    compat: bool,
) -> Result<PsdLayer, String> {
    let mut required_channel_bytes: usize = 0_usize;
    for length in &record.lengths {
        required_channel_bytes = required_channel_bytes
            .checked_add(usize::try_from(*length).map_err(|_| PSD_ERROR_LENGTH.to_string())?)
            .ok_or_else(|| PSD_ERROR_LENGTH.to_string())?;
    }
    if required_channel_bytes > reader.remaining() {
        return Err(PSD_ERROR_TRUNCATED.to_string());
    }
    let [left, top, right, bottom]: [i32; 4] = record.rect;
    let width: u32 = (i64::from(right) - i64::from(left)) as u32;
    let height: u32 = (i64::from(bottom) - i64::from(top)) as u32;
    let canvas_pixels: usize = (canvas_width as usize)
        .checked_mul(canvas_height as usize)
        .ok_or_else(|| PSD_ERROR_LENGTH.to_string())?;
    let sample_count: usize = canvas_pixels
        .checked_mul(4)
        .ok_or_else(|| FORMAT_ERROR_MEMORY.to_string())?;
    let mut rgba: Vec<f32> = vec![0.0; sample_count];
    if !record.has_alpha && width > 0 && height > 0 {
        for y in 0..height as usize {
            let cy: i64 = i64::from(top) + y as i64;
            if cy < 0 || cy >= i64::from(canvas_height) {
                continue;
            }
            for x in 0..width as usize {
                let cx: i64 = i64::from(left) + x as i64;
                if cx >= 0 && cx < i64::from(canvas_width) {
                    let target: usize = (cy as usize * canvas_width as usize + cx as usize) * 4 + 3;
                    rgba[target] = 1.0;
                }
            }
        }
    }
    let mut decoded_mask: Option<PsdMaskRecord> = record.mask;
    for index in 0..record.ids.len() {
        let length: usize =
            usize::try_from(record.lengths[index]).map_err(|_| PSD_ERROR_LENGTH.to_string())?;
        let raw_block: &[u8] = reader.take(length)?;
        let id: i16 = record.ids[index];
        let is_known: bool = matches!(
            id,
            PSD_CHANNEL_RED
                | PSD_CHANNEL_GREEN
                | PSD_CHANNEL_BLUE
                | PSD_CHANNEL_ALPHA
                | PSD_CHANNEL_MASK
        );
        if !is_known {
            continue;
        }
        let is_mask: bool = id == PSD_CHANNEL_MASK;
        let (pw, ph): (u32, u32) = if is_mask {
            let mrect: [i32; 4] = decoded_mask.as_ref().map_or(
                [0, 0, canvas_width as i32, canvas_height as i32],
                |m: &PsdMaskRecord| m.rect,
            );
            (
                (i64::from(mrect[2]) - i64::from(mrect[0])).max(0) as u32,
                (i64::from(mrect[3]) - i64::from(mrect[1])).max(0) as u32,
            )
        } else {
            (width, height)
        };
        if pw == 0 || ph == 0 {
            continue;
        }
        let mut channel_reader: Reader<'_> = Reader::new(raw_block);
        let compression: u16 = channel_reader.u16()?;
        let plane: Vec<u8> = decode_plane(
            &mut channel_reader,
            compression,
            pw,
            ph,
            depth,
            if compat { None } else { Some(length) },
            version,
        )?;
        if is_mask {
            let mask: &mut PsdMaskRecord = decoded_mask
                .as_mut()
                .ok_or_else(|| PSD_ERROR_MASK.to_string())?;
            let [ml, mt, _, _]: [i32; 4] = mask.rect;
            let mask_width: usize = pw as usize;
            let mask_height: usize = ph as usize;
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
                    let mut sample: f32 = decode_sample(&plane, source_index, depth, false);
                    if mask.invert {
                        sample = 1.0 - sample;
                    }
                    if let Some(target) = mask.samples.get_mut(target_index) {
                        *target = sample.clamp(0.0, 1.0);
                    }
                }
            }
            continue;
        }
        let channel: usize = match id {
            PSD_CHANNEL_RED => 0,
            PSD_CHANNEL_GREEN => 1,
            PSD_CHANNEL_BLUE => 2,
            PSD_CHANNEL_ALPHA => 3,
            _ => return Err(PSD_ERROR_LAYER_CHANNELS.to_string()),
        };
        scatter_plane(
            &mut rgba,
            &plane,
            (canvas_width, canvas_height),
            [left, top, right, bottom],
            depth,
            channel,
            compat,
        )?;
    }
    let image: Rgba32FImage = Rgba32FImage::from_raw(canvas_width, canvas_height, rgba)
        .ok_or_else(|| PSD_ERROR_LENGTH.to_string())?;
    let mut layer: PsdLayer = PsdLayer::new(
        record.name,
        record.visible,
        record.opacity,
        record.blend,
        image,
    )?
    .with_clipped(record.clipped);
    if let Some(mask) = decoded_mask {
        layer = layer.with_mask(mask.samples, mask.enabled)?;
    }
    Ok(layer)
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

/// Parse layer metadata and resolve the Unicode name.
///
/// # Arguments
/// - `&[u8]` - Layer extra-data bytes.
/// - `u32` - Canvas width.
/// - `u32` - Canvas height.
/// - `bool` - Permissive compatibility mode.
///
/// # Returns
/// `Result<(String, Option<PsdMaskRecord>), String>` - Layer name and mask metadata or an error.
fn parse_layer_extra(
    bytes: &[u8],
    canvas_width: u32,
    canvas_height: u32,
    compat: bool,
) -> Result<(String, Option<PsdMaskRecord>), String> {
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
    Ok((unicode_name.unwrap_or(name), mask))
}

/// Parses a PSD layer mask metadata record honoring default fill color and invert flag.
///
/// # Arguments
///
/// - `&[u8]` - Layer mask metadata bytes.
/// - `u32` - Canvas width.
/// - `u32` - Canvas height.
/// - `bool` - Permissive compatibility mode.
///
/// # Returns
///
/// - `Result<PsdMaskRecord, String>` - Initialized mask buffer and bounds.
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

/// Validate and optionally decode the composite image.
///
/// # Arguments
/// - `&mut Reader<'_>` - Cursor positioned at composite compression.
/// - `(u32, u32)` - Canvas width and height.
/// - `u16` - Bits per sample.
/// - `u16` - Composite channel count.
/// - `bool` - Whether to retain decoded RGBA samples.
/// - `u16` - PSD or PSB file version.
/// - `bool` - Permissive compatibility mode.
///
/// # Returns
/// `Result<Option<Rgba32FImage>, String>` - Optional image or a descriptive error.
fn decode_composite(
    reader: &mut Reader<'_>,
    dims: (u32, u32),
    depth: u16,
    channels: u16,
    keep: bool,
    version: u16,
    compat: bool,
) -> Result<Option<Rgba32FImage>, String> {
    let (width, height): (u32, u32) = dims;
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
    let pixels: usize = (width as usize)
        .checked_mul(height as usize)
        .ok_or_else(|| PSD_ERROR_LENGTH.to_string())?;
    let row_bytes: usize = (width as usize)
        .checked_mul(usize::from(depth / 8))
        .ok_or_else(|| PSD_ERROR_LENGTH.to_string())?;
    if compression == PSD_COMPRESSION_RAW {
        let plane_bytes: usize = row_bytes
            .checked_mul(height as usize)
            .ok_or_else(|| PSD_ERROR_LENGTH.to_string())?;
        let composite_bytes: usize = plane_bytes
            .checked_mul(channels as usize)
            .ok_or_else(|| PSD_ERROR_LENGTH.to_string())?;
        if composite_bytes > reader.remaining() {
            return Err(PSD_ERROR_TRUNCATED.to_string());
        }
    }
    let mut row_lengths: Vec<u32> = Vec::new();
    if compression == PSD_COMPRESSION_RLE {
        let entries: usize = (height as usize)
            .checked_mul(channels as usize)
            .ok_or_else(|| PSD_ERROR_LENGTH.to_string())?;
        row_lengths = read_rle_row_lengths(reader, entries, version)?;
    }
    let sample_count: usize = pixels
        .checked_mul(4)
        .ok_or_else(|| FORMAT_ERROR_MEMORY.to_string())?;
    let mut rgba: Vec<f32> = if keep {
        vec![0.0; sample_count]
    } else {
        Vec::new()
    };
    let plane_bytes: usize = row_bytes
        .checked_mul(height as usize)
        .ok_or_else(|| PSD_ERROR_LENGTH.to_string())?;
    let zip_planes: Option<Vec<Vec<u8>>> = if matches!(
        compression,
        PSD_COMPRESSION_ZIP | PSD_COMPRESSION_ZIP_PREDICTION
    ) {
        let total_height: u32 = height
            .checked_mul(u32::from(channels))
            .ok_or_else(|| PSD_ERROR_LENGTH.to_string())?;
        let mut planes: Vec<u8> = decode_zip_plane(reader, width, total_height, depth)?;
        if compression == PSD_COMPRESSION_ZIP_PREDICTION {
            undo_prediction(&mut planes, width, depth)?;
        }
        Some(
            planes
                .chunks_exact(plane_bytes)
                .map(|plane: &[u8]| plane.to_vec())
                .collect(),
        )
    } else {
        None
    };
    for channel in 0..channels as usize {
        let plane: Vec<u8> = if let Some(planes) = &zip_planes {
            planes
                .get(channel)
                .cloned()
                .ok_or_else(|| PSD_ERROR_LENGTH.to_string())?
        } else {
            match compression {
                PSD_COMPRESSION_RAW => decode_plane(
                    reader,
                    PSD_COMPRESSION_RAW,
                    width,
                    height,
                    depth,
                    None,
                    version,
                )?,
                _ => {
                    let mut output: Vec<u8> = Vec::new();
                    for row in 0..height as usize {
                        let index: usize = channel * height as usize + row;
                        let length: usize = usize::try_from(
                            *row_lengths
                                .get(index)
                                .ok_or_else(|| PSD_ERROR_LENGTH.to_string())?,
                        )
                        .map_err(|_| PSD_ERROR_LENGTH.to_string())?;
                        let compressed: &[u8] = reader.take(length)?;
                        output.extend_from_slice(&decode_packbits(compressed, row_bytes)?);
                    }
                    output
                }
            }
        };
        validate_plane_finite(&plane, depth)?;
        if keep && channel < 4 {
            for pixel in 0..pixels {
                rgba[pixel * 4 + channel] = decode_sample(&plane, pixel, depth, channel < 3);
            }
        }
    }
    if !compat && !reader.is_empty() {
        return Err(PSD_ERROR_LENGTH.to_string());
    }
    if !keep {
        return Ok(None);
    }
    if channels == 3 {
        for pixel in 0..pixels {
            rgba[pixel * 4 + 3] = 1.0;
        }
    }
    let image: Rgba32FImage =
        Rgba32FImage::from_raw(width, height, rgba).ok_or_else(|| PSD_ERROR_LENGTH.to_string())?;
    validate_image(&image)?;
    Ok(Some(image))
}

/// Reject non-finite values in a 32-bit float plane.
///
/// # Arguments
/// - `&[u8]` - Big-endian planar sample bytes.
/// - `u16` - Bits per sample.
///
/// # Returns
/// `Result<(), String>` - Success or a non-finite-sample error.
fn validate_plane_finite(plane: &[u8], depth: u16) -> Result<(), String> {
    if depth == PSD_DEPTH_32
        && plane
            .as_chunks::<4>()
            .0
            .iter()
            .any(|sample: &[u8; 4]| !f32::from_be_bytes(*sample).is_finite())
    {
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

/// Decode one raw or PackBits channel plane.
///
/// # Arguments
/// - `&mut Reader<'_>` - Cursor positioned at the channel row table or samples.
/// - `u16` - Channel compression method.
/// - `u32` - Plane width.
/// - `u32` - Plane height.
/// - `u16` - Bits per sample.
/// - `Option<usize>` - Expected channel byte length when known.
/// - `u16` - PSD or PSB file version.
///
/// # Returns
/// `Result<Vec<u8>, String>` - Planar sample bytes or a descriptive error.
fn decode_plane(
    reader: &mut Reader<'_>,
    compression: u16,
    width: u32,
    height: u32,
    depth: u16,
    expected_length: Option<usize>,
    version: u16,
) -> Result<Vec<u8>, String> {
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
            Ok(reader.take(plane_length)?.to_vec())
        }
        PSD_COMPRESSION_RLE => {
            let start_remaining: usize = reader.remaining();
            let row_lengths: Vec<u32> = read_rle_row_lengths(reader, height as usize, version)?;
            let mut output: Vec<u8> = Vec::new();
            for length in row_lengths {
                let compressed: &[u8] = reader
                    .take(usize::try_from(length).map_err(|_| PSD_ERROR_LENGTH.to_string())?)?;
                output.extend_from_slice(&decode_packbits(compressed, row_bytes)?);
            }
            let consumed: usize = start_remaining - reader.remaining();
            let expected_channel_length: usize = consumed
                .checked_add(2)
                .ok_or_else(|| PSD_ERROR_LENGTH.to_string())?;
            if expected_length.is_some_and(|value: usize| value != expected_channel_length) {
                return Err(PSD_ERROR_LENGTH.to_string());
            }
            Ok(output)
        }
        PSD_COMPRESSION_ZIP | PSD_COMPRESSION_ZIP_PREDICTION => {
            let start_remaining: usize = reader.remaining();
            let output: Vec<u8> = decode_zip_plane(reader, width, height, depth)?;
            if compression == PSD_COMPRESSION_ZIP_PREDICTION {
                let mut output: Vec<u8> = output;
                undo_prediction(&mut output, width, depth)?;
                let consumed: usize = start_remaining - reader.remaining();
                let expected_channel_length: usize = consumed
                    .checked_add(2)
                    .ok_or_else(|| PSD_ERROR_LENGTH.to_string())?;
                if expected_length.is_some_and(|value: usize| value != expected_channel_length) {
                    return Err(PSD_ERROR_LENGTH.to_string());
                }
                return Ok(output);
            }
            let consumed: usize = start_remaining - reader.remaining();
            let expected_channel_length: usize = consumed
                .checked_add(2)
                .ok_or_else(|| PSD_ERROR_LENGTH.to_string())?;
            if expected_length.is_some_and(|value: usize| value != expected_channel_length) {
                return Err(PSD_ERROR_LENGTH.to_string());
            }
            Ok(output)
        }
        _ => Err(PSD_ERROR_COMPRESSION.to_string()),
    }
}

/// Body of the `undo_prediction` free function.
///
/// # Arguments
///
/// - `&mut [u8]` - Mutable reference to a `[u8]` (mutated in place).
/// - `u32` - A 32-bit unsigned integer (`u32`).
/// - `u16` - A `u16` parameter.
///
/// # Returns
///
/// - `Result<(), String>` - Result of the operation; an `Err` variant on failure.
fn undo_prediction(data: &mut [u8], width: u32, depth: u16) -> Result<(), String> {
    let row_bytes: usize = (width as usize)
        .checked_mul(usize::from(depth / 8))
        .ok_or_else(|| PSD_ERROR_LENGTH.to_string())?;
    if depth == PSD_DEPTH_16 {
        for row in data.chunks_exact_mut(row_bytes) {
            let mut previous: u16 = 0;
            for sample in row.as_chunks_mut::<2>().0 {
                let value: u16 = u16::from_be_bytes(*sample);
                previous = previous.wrapping_add(value);
                *sample = previous.to_be_bytes();
            }
        }
        return Ok(());
    }
    for row in data.chunks_exact_mut(row_bytes) {
        let mut previous: u8 = 0;
        for value in row {
            previous = previous.wrapping_add(*value);
            *value = previous;
        }
    }
    if depth == PSD_DEPTH_32 {
        for row in data.chunks_exact_mut(row_bytes) {
            let mut restored: Vec<u8> = vec![0; row.len()];
            for pixel in 0..width as usize {
                for byte in 0..4 {
                    restored[pixel * 4 + byte] = row[byte * width as usize + pixel];
                }
            }
            row.copy_from_slice(&restored);
        }
    }
    Ok(())
}

/// Body of the `decode_zip_plane` free function.
///
/// # Arguments
///
/// - `&mut Reader<'_>` - Mutable reference to a `Reader<'_>` (mutated in place).
/// - `u32` - A 32-bit unsigned integer (`u32`).
/// - `u32` - A 32-bit unsigned integer (`u32`).
/// - `u16` - A `u16` parameter.
///
/// # Returns
///
/// - `Result<Vec<u8>, String>` - Result of the operation; an `Err` variant on failure.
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
    let mut output: Vec<u8> = Vec::new();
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

/// Decode one bounded PackBits row.
///
/// # Arguments
/// - `&[u8]` - Compressed row bytes.
/// - `usize` - Expected decoded row length.
///
/// # Returns
/// `Result<Vec<u8>, String>` - Decoded row or a malformed-stream error.
fn decode_packbits(compressed: &[u8], expected: usize) -> Result<Vec<u8>, String> {
    let mut reader: Reader<'_> = Reader::new(compressed);
    let mut output: Vec<u8> = Vec::new();
    while !reader.is_empty() {
        let control: u8 = reader.u8()?;
        match control {
            0..=127 => {
                let length: usize = usize::from(control) + 1;
                output.extend_from_slice(reader.take(length)?);
            }
            128 => {}
            129..=255 => {
                let length: usize = 257 - usize::from(control);
                let value: u8 = reader.u8()?;
                output.resize(
                    output
                        .len()
                        .checked_add(length)
                        .ok_or_else(|| PSD_ERROR_PACKBITS.to_string())?,
                    value,
                );
            }
        }
        if output.len() > expected {
            return Err(PSD_ERROR_PACKBITS.to_string());
        }
    }
    if output.len() != expected {
        return Err(PSD_ERROR_PACKBITS.to_string());
    }
    Ok(output)
}

/// Decode one planar sample into normalized linear RGBA form.
///
/// # Arguments
/// - `&[u8]` - Planar sample bytes.
/// - `usize` - Pixel index within the plane.
/// - `u16` - Bits per sample.
/// - `bool` - Whether sRGB-to-linear transfer applies.
///
/// # Returns
/// `f32` - Decoded sample.
fn decode_sample(plane: &[u8], pixel: usize, depth: u16, color: bool) -> f32 {
    match depth {
        PSD_DEPTH_8 => {
            let value: f32 = f32::from(plane[pixel]) / 255.0;
            if color { srgb_to_linear(value) } else { value }
        }
        PSD_DEPTH_16 => {
            let offset: usize = pixel * 2;
            let value: f32 = f32::from(u16::from_be_bytes(
                plane[offset..offset + 2].try_into().unwrap_or([0; 2]),
            )) / 65_535.0;
            if color { srgb_to_linear(value) } else { value }
        }
        PSD_DEPTH_32 => {
            let offset: usize = pixel * 4;
            f32::from_be_bytes(plane[offset..offset + 4].try_into().unwrap_or([0; 4]))
        }
        _ => 0.0,
    }
}

/// Scatter one decoded plane into a full-canvas RGBA buffer, clipping out-of-bounds pixels in compat mode.
///
/// # Arguments
/// - `&mut [f32]` - Destination RGBA samples.
/// - `&[u8]` - Source planar samples.
/// - `(u32, u32)` - Canvas width and height.
/// - `[i32; 4]` - Layer left, top, right, and bottom bounds.
/// - `u16` - Bits per sample.
/// - `usize` - Destination RGBA channel index.
/// - `bool` - Permissive compatibility clipping.
///
/// # Returns
/// `Result<(), String>` - Success or a rectangle error.
fn scatter_plane(
    rgba: &mut [f32],
    plane: &[u8],
    canvas_dims: (u32, u32),
    rect: [i32; 4],
    depth: u16,
    channel: usize,
    compat: bool,
) -> Result<(), String> {
    let (canvas_width, canvas_height): (u32, u32) = canvas_dims;
    let [left, top, right, bottom]: [i32; 4] = rect;
    let width: usize = (i64::from(right) - i64::from(left)).max(0) as usize;
    let height: usize = (i64::from(bottom) - i64::from(top)).max(0) as usize;
    for y in 0..height {
        let cy: i64 = i64::from(top) + y as i64;
        if cy < 0 || cy >= i64::from(canvas_height) {
            if compat {
                continue;
            }
            return Err(PSD_ERROR_RECT.to_string());
        }
        for x in 0..width {
            let cx: i64 = i64::from(left) + x as i64;
            if cx < 0 || cx >= i64::from(canvas_width) {
                if compat {
                    continue;
                }
                return Err(PSD_ERROR_RECT.to_string());
            }
            let source: usize = y * width + x;
            let target: usize = (cy as usize * canvas_width as usize + cx as usize) * 4 + channel;
            let value: f32 = decode_sample(plane, source, depth, channel < 3);
            let sample: &mut f32 = rgba
                .get_mut(target)
                .ok_or_else(|| PSD_ERROR_RECT.to_string())?;
            *sample = value;
        }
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

/// Encode one layer record and retain its channel payloads.
///
/// # Arguments
/// - `&PsdLayer` - Layer to encode.
/// - `u32` - Canvas width.
/// - `u32` - Canvas height.
/// - `u16` - PSD or PSB file version.
///
/// # Returns
/// `Result<(Vec<u8>, Vec<Vec<u8>>), String>` - Layer record and channel payloads or a size error.
fn encode_layer(
    layer: &PsdLayer,
    width: u32,
    height: u32,
    version: u16,
) -> Result<(Vec<u8>, Vec<Vec<u8>>), String> {
    let mut blocks: Vec<Vec<u8>> = Vec::new();
    for channel in 0..PSD_LAYER_CHANNELS as usize {
        let plane: Vec<u8> = extract_plane(layer.get_image(), channel);
        let block: Vec<u8> = if version == PSB_VERSION {
            match encode_zip_prediction_plane(&plane, width, height)? {
                Some(block) => block,
                None => encode_channel(&plane, width, height, version)?,
            }
        } else {
            encode_channel(&plane, width, height, version)?
        };
        blocks.push(block);
    }
    if let Some(samples) = layer.mask() {
        let plane: Vec<u8> = samples
            .iter()
            .flat_map(|value: &f32| value.clamp(0.0, 1.0).to_be_bytes())
            .collect();
        let block: Vec<u8> = if version == PSB_VERSION {
            match encode_zip_prediction_plane(&plane, width, height)? {
                Some(block) => block,
                None => encode_channel(&plane, width, height, version)?,
            }
        } else {
            encode_channel(&plane, width, height, version)?
        };
        blocks.push(block);
    }
    let has_mask: bool = layer.mask().is_some();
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
    push_u32(
        &mut record,
        u32::try_from(extra.len()).map_err(|_| PSD_ERROR_OUTPUT.to_string())?,
    );
    record.extend_from_slice(&extra);
    Ok((record, blocks))
}

/// Body of the `push_layer_mask` free function.
///
/// # Arguments
///
/// - `&mut Vec<u8>` - Mutable reference to a `Vec<u8>` (mutated in place).
/// - `&PsdLayer` - Shared reference to a `PsdLayer`.
/// - `u32` - A 32-bit unsigned integer (`u32`).
/// - `u32` - A 32-bit unsigned integer (`u32`).
///
/// # Returns
///
/// - `Result<(), String>` - Result of the operation; an `Err` variant on failure.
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

/// Extract one big-endian float channel from an RGBA image.
///
/// # Arguments
/// - `&Rgba32FImage` - Source linear image.
/// - `usize` - RGBA channel index.
///
/// # Returns
/// `Vec<u8>` - Planar 32-bit float bytes.
fn extract_plane(image: &Rgba32FImage, channel: usize) -> Vec<u8> {
    let mut plane: Vec<u8> = Vec::with_capacity(image.as_raw().len());
    for pixel in image.as_raw().as_chunks::<4>().0 {
        plane.extend_from_slice(&pixel[channel].to_be_bytes());
    }
    plane
}

/// Body of the `encode_zip_prediction_plane` free function.
///
/// # Arguments
///
/// - `&[u8]` - Shared reference to a `[u8]`.
/// - `u32` - A 32-bit unsigned integer (`u32`).
/// - `u32` - A 32-bit unsigned integer (`u32`).
///
/// # Returns
///
/// - `Result<Option<Vec<u8>>, String>` - Result of the operation; an `Err` variant on failure.
fn encode_zip_prediction_plane(
    plane: &[u8],
    width: u32,
    _height: u32,
) -> Result<Option<Vec<u8>>, String> {
    let row_bytes: usize = (width as usize)
        .checked_mul(4)
        .ok_or_else(|| PSD_ERROR_LENGTH.to_string())?;
    let mut output: Vec<u8> = Vec::new();
    push_u16(&mut output, PSD_COMPRESSION_ZIP_PREDICTION);
    let mut predicted: Vec<u8> = Vec::with_capacity(plane.len());
    for row in plane.chunks_exact(row_bytes) {
        for byte in 0..4 {
            for pixel in 0..width as usize {
                predicted.push(row[pixel * 4 + byte]);
            }
        }
        let start: usize = predicted.len() - row_bytes;
        for index in (start + 1..predicted.len()).rev() {
            predicted[index] = predicted[index].wrapping_sub(predicted[index - 1]);
        }
    }
    let mut encoder: ZlibEncoder<Vec<u8>> = ZlibEncoder::new(Vec::new(), Compression::default());
    encoder
        .write_all(&predicted)
        .map_err(|_| PSD_ERROR_COMPRESSION.to_string())?;
    let compressed: Vec<u8> = encoder
        .finish()
        .map_err(|_| PSD_ERROR_COMPRESSION.to_string())?;
    output.extend_from_slice(&compressed);
    Ok(Some(output))
}

/// Encode a channel using PackBits or raw fallback.
///
/// # Arguments
/// - `&[u8]` - Planar 32-bit float samples.
/// - `u32` - Plane width.
/// - `u32` - Plane height.
/// - `u16` - PSD v1 or PSB v2 file version.
///
/// # Returns
/// `Result<Vec<u8>, String>` - Compression-tagged channel bytes or a size error.
fn encode_channel(plane: &[u8], width: u32, height: u32, version: u16) -> Result<Vec<u8>, String> {
    let row_bytes: usize = (width as usize)
        .checked_mul(4)
        .ok_or_else(|| PSD_ERROR_LENGTH.to_string())?;
    let max_row: usize = if version == PSB_VERSION {
        u32::MAX as usize
    } else {
        usize::from(u16::MAX)
    };
    if row_bytes > max_row {
        let mut block: Vec<u8> = Vec::new();
        push_u16(&mut block, PSD_COMPRESSION_RAW);
        block.extend_from_slice(plane);
        return Ok(block);
    }
    if let Some(block) = encode_rle_plane(plane, row_bytes, height, version)? {
        return Ok(block);
    }
    let mut block: Vec<u8> = Vec::new();
    push_u16(&mut block, PSD_COMPRESSION_RAW);
    block.extend_from_slice(plane);
    Ok(block)
}

/// Encode a complete PackBits channel when every row length fits.
///
/// # Arguments
/// - `&[u8]` - Planar 32-bit float samples.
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
    let mut rows: Vec<Vec<u8>> = Vec::new();
    for row in 0..height as usize {
        let start: usize = row
            .checked_mul(row_bytes)
            .ok_or_else(|| PSD_ERROR_LENGTH.to_string())?;
        let end: usize = start
            .checked_add(row_bytes)
            .ok_or_else(|| PSD_ERROR_LENGTH.to_string())?;
        let compressed: Vec<u8> = encode_packbits_row(
            plane
                .get(start..end)
                .ok_or_else(|| PSD_ERROR_LENGTH.to_string())?,
        );
        if compressed.len() > max_row {
            return Ok(None);
        }
        rows.push(compressed);
    }
    let mut output: Vec<u8> = Vec::new();
    push_u16(&mut output, PSD_COMPRESSION_RLE);
    for row in &rows {
        if version == PSB_VERSION {
            push_u32(
                &mut output,
                u32::try_from(row.len()).map_err(|_| PSD_ERROR_OUTPUT.to_string())?,
            );
        } else {
            push_u16(
                &mut output,
                u16::try_from(row.len()).map_err(|_| PSD_ERROR_OUTPUT.to_string())?,
            );
        }
    }
    for row in rows {
        output.extend_from_slice(&row);
    }
    Ok(Some(output))
}

/// Encode one row with Photoshop PackBits literal and repeat controls.
///
/// # Arguments
/// - `&[u8]` - Uncompressed row bytes.
///
/// # Returns
/// `Vec<u8>` - PackBits row bytes.
fn encode_packbits_row(row: &[u8]) -> Vec<u8> {
    let mut output: Vec<u8> = Vec::new();
    let mut position: usize = 0;
    while position < row.len() {
        let mut run: usize = 1;
        while run < 128 && position + run < row.len() && row[position + run] == row[position] {
            run += 1;
        }
        if run >= 3 {
            output.push((257 - run) as u8);
            output.push(row[position]);
            position += run;
            continue;
        }
        let start: usize = position;
        position += run;
        while position < row.len() && position - start < 128 {
            let mut next_run: usize = 1;
            while next_run < 128
                && position + next_run < row.len()
                && row[position + next_run] == row[position]
            {
                next_run += 1;
            }
            if next_run >= 3 {
                break;
            }
            position += next_run.min(128 - (position - start));
        }
        let literal: &[u8] = &row[start..position];
        output.push((literal.len() - 1) as u8);
        output.extend_from_slice(literal);
    }
    output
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

/// Append the Unicode layer-name additional-info block.
///
/// # Arguments
/// - `&mut Vec<u8>` - Destination byte buffer.
/// - `&str` - Layer name.
///
/// # Returns
/// `Result<(), String>` - Success or a name-size error.
fn push_unicode_name(bytes: &mut Vec<u8>, name: &str) -> Result<(), String> {
    let mut units: Vec<u16> = Vec::new();
    for value in name.chars() {
        let mut buffer: [u16; 2] = [0; 2];
        let encoded: &mut [u16] = value.encode_utf16(&mut buffer);
        units.extend_from_slice(encoded);
    }
    if name.is_ascii() && name.len() <= PSD_NAME_MAX {
        return Ok(());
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

/// Body of the `length_width` free function.
///
/// # Arguments
///
/// - `u16` - A `u16` parameter.
///
/// # Returns
///
/// - `usize` - A non-negative integer.
fn length_width(version: u16) -> usize {
    if version == PSB_VERSION { 8 } else { 4 }
}

/// Body of the `push_length` free function.
///
/// # Arguments
///
/// - `&mut Vec<u8>` - Mutable reference to a `Vec<u8>` (mutated in place).
/// - `usize` - A non-negative integer (`usize`).
/// - `u16` - A `u16` parameter.
///
/// # Returns
///
/// - `Result<(), String>` - Result of the operation; an `Err` variant on failure.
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

/// Body of the `write_length` free function.
///
/// # Arguments
///
/// - `&mut [u8]` - Mutable reference to a `[u8]` (mutated in place).
/// - `usize` - A non-negative integer (`usize`).
/// - `usize` - A non-negative integer (`usize`).
/// - `u16` - A `u16` parameter.
///
/// # Returns
///
/// - `Result<(), String>` - Result of the operation; an `Err` variant on failure.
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
