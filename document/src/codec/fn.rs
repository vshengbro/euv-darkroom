use super::*;

/// Default serde mask density (`1.0`) for legacy v4 payloads.
///
/// # Returns
///
/// - `f32` - Full mask density `1.0`.
pub(crate) fn default_mask_density() -> f32 {
    1.0
}

/// Default serde mask link state (`true`) for legacy v4 payloads.
///
/// # Returns
///
/// - `bool` - Linked mask flag `true`.
pub(crate) fn default_mask_linked() -> bool {
    true
}

/// Default serde layer style visibility (`true`) for legacy v4 payloads.
///
/// # Returns
///
/// - `bool` - Visible style flag `true`.
pub(crate) fn default_style_visible() -> bool {
    true
}

/// Appends a little-endian unsigned integer to project bytes.
///
/// # Arguments
///
/// - `&mut Vec<u8>` - Destination project bytes.
/// - `u32` - The integer to append.
pub(crate) fn push_u32(bytes: &mut Vec<u8>, value: u32) {
    bytes.extend_from_slice(&value.to_le_bytes());
}

/// Appends a little-endian floating-point bit pattern to project bytes.
///
/// # Arguments
///
/// - `&mut Vec<u8>` - Destination project bytes.
/// - `f32` - The sample to append.
pub(crate) fn push_f32(bytes: &mut Vec<u8>, value: f32) {
    bytes.extend_from_slice(&value.to_bits().to_le_bytes());
}

/// Appends a validated length-prefixed UTF-8 string to project bytes.
///
/// # Arguments
///
/// - `&mut Vec<u8>` - Destination project bytes.
/// - `&str` - The string to append.
///
/// # Returns
///
/// - `Result<(), String>` - Success or a name validation error.
pub(crate) fn push_string(bytes: &mut Vec<u8>, value: &str) -> Result<(), String> {
    validate_name(value)?;
    push_u32(bytes, value.len() as u32);
    bytes.extend_from_slice(value.as_bytes());
    Ok(())
}

/// Maps a blend mode to its stable project identifier.
///
/// # Arguments
///
/// - `Blend` - The blend mode to encode.
///
/// # Returns
///
/// - `u8` - The project blend identifier.
pub(crate) fn blend_id(blend: Blend) -> u8 {
    match blend {
        Blend::Normal => 0,
        Blend::Multiply => 1,
        Blend::Screen => 2,
        Blend::Overlay => 3,
        Blend::Lighten => 4,
        Blend::Darken => 5,
        Blend::Difference => 6,
        Blend::ColorDodge => 7,
        Blend::ColorBurn => 8,
        Blend::SoftLight => 9,
        Blend::HardLight => 10,
        Blend::Exclusion => 11,
        Blend::Dissolve => 12,
        Blend::LinearBurn => 13,
        Blend::DarkerColor => 14,
        Blend::LinearDodge => 15,
        Blend::LighterColor => 16,
        Blend::VividLight => 17,
        Blend::LinearLight => 18,
        Blend::PinLight => 19,
        Blend::HardMix => 20,
        Blend::Subtract => 21,
        Blend::Divide => 22,
        Blend::Hue => 23,
        Blend::Saturation => 24,
        Blend::Color => 25,
        Blend::Luminosity => 26,
        Blend::PassThrough => 27,
    }
}

/// Maps a stable project identifier to a blend mode.
///
/// # Arguments
///
/// - `u8` - The project blend identifier.
///
/// # Returns
///
/// - `Result<Blend, String>` - The blend mode or an unknown-identifier error.
pub(crate) fn blend_from_id(id: u8) -> Result<Blend, String> {
    match id {
        0 => Ok(Blend::Normal),
        1 => Ok(Blend::Multiply),
        2 => Ok(Blend::Screen),
        3 => Ok(Blend::Overlay),
        4 => Ok(Blend::Lighten),
        5 => Ok(Blend::Darken),
        6 => Ok(Blend::Difference),
        7 => Ok(Blend::ColorDodge),
        8 => Ok(Blend::ColorBurn),
        9 => Ok(Blend::SoftLight),
        10 => Ok(Blend::HardLight),
        11 => Ok(Blend::Exclusion),
        12 => Ok(Blend::Dissolve),
        13 => Ok(Blend::LinearBurn),
        14 => Ok(Blend::DarkerColor),
        15 => Ok(Blend::LinearDodge),
        16 => Ok(Blend::LighterColor),
        17 => Ok(Blend::VividLight),
        18 => Ok(Blend::LinearLight),
        19 => Ok(Blend::PinLight),
        20 => Ok(Blend::HardMix),
        21 => Ok(Blend::Subtract),
        22 => Ok(Blend::Divide),
        23 => Ok(Blend::Hue),
        24 => Ok(Blend::Saturation),
        25 => Ok(Blend::Color),
        26 => Ok(Blend::Luminosity),
        27 => Ok(Blend::PassThrough),
        _ => Err(ERROR_UNKNOWN_BLEND.into()),
    }
}

/// Maps a [`ResampleFilter`] to a stable v4 codec identifier.
///
/// # Arguments
///
/// - `ResampleFilter` - Filter variant.
///
/// # Returns
///
/// - `u8` - Stable filter identifier.
pub(crate) fn resample_filter_id(filter: ResampleFilter) -> u8 {
    match filter {
        ResampleFilter::Nearest => 0,
        ResampleFilter::Bilinear => 1,
        ResampleFilter::Bicubic => 2,
        ResampleFilter::Lanczos3 => 3,
    }
}

/// Maps a v4 codec identifier back to [`ResampleFilter`].
///
/// # Arguments
///
/// - `u8` - Encoded filter identifier.
///
/// # Returns
///
/// - `Result<ResampleFilter, String>` - Decoded filter or metadata error.
pub(crate) fn resample_filter_from_id(id: u8) -> Result<ResampleFilter, String> {
    match id {
        0 => Ok(ResampleFilter::Nearest),
        1 => Ok(ResampleFilter::Bilinear),
        2 => Ok(ResampleFilter::Bicubic),
        3 => Ok(ResampleFilter::Lanczos3),
        _ => Err(ERROR_V4_METADATA.to_owned()),
    }
}

/// Check whether a document snapshot requires the v4 extended project format.
///
/// # Arguments
///
/// - `&State` - Document snapshot to inspect.
///
/// # Returns
///
/// - `bool` - `true` when any layer, channel, group, or layout metadata uses v4-only features.
pub(crate) fn requires_v4(state: &State) -> bool {
    if !state.get_channels().is_empty()
        || !state.get_groups().is_empty()
        || !state.get_guides().is_empty()
        || state.get_grid() != GridConfig::default()
        || !state.get_artboards().is_empty()
        || !state.get_slices().is_empty()
        || !state.get_layer_comps().is_empty()
    {
        return true;
    }
    state.get_layers().iter().any(|layer: &Layer| {
        blend_id(layer.get_blend()) >= 12
            || (layer.get_fill_opacity() - 1.0).abs() > 1.0e-6
            || (layer.get_mask_density() - 1.0).abs() > 1.0e-6
            || layer.get_mask_feather() > 0.0
            || !layer.get_mask_linked()
            || !layer.get_style_visible()
            || layer.get_position() != (0, 0)
            || layer.get_lock_alpha()
            || layer.get_lock_pixels()
            || layer.get_blend_if().is_some()
            || layer.get_blend_if_config().is_some()
            || layer.get_group_id().is_some()
            || layer.get_adjustment().is_some()
            || layer.get_style().is_some()
            || layer.get_shape().is_some()
            || layer.get_vector_mask().is_some()
            || layer.get_text_layer().is_some()
            || layer.get_smart_object().is_some()
    })
}

/// Validates a project's pixel dimensions and returns the sample count.
///
/// # Arguments
///
/// - `u32` - Image width.
/// - `u32` - Image height.
///
/// # Returns
///
/// - `Result<usize, String>` - The pixel count or a dimension error.
pub(crate) fn project_pixel_count(width: u32, height: u32) -> Result<usize, String> {
    validate_dimensions(width, height)?;
    usize::try_from(
        u64::from(width)
            .checked_mul(u64::from(height))
            .ok_or_else(|| ERROR_PROJECT_SIZE.to_string())?,
    )
    .map_err(|_| ERROR_PROJECT_SIZE.to_string())
}

/// Adds one checked payload size to the running project size.
///
/// # Arguments
///
/// - `&mut usize` - Running encoded size.
/// - `usize` - Additional byte count.
///
/// # Returns
///
/// - `Result<(), String>` - Success or a size-limit error.
pub(crate) fn add_encoded_size(total: &mut usize, additional: usize) -> Result<(), String> {
    *total = total
        .checked_add(additional)
        .filter(|size: &usize| *size <= MAX_PROJECT_BYTES)
        .ok_or_else(|| ERROR_PROJECT_SIZE.to_string())?;
    Ok(())
}

/// Validates and measures a complete document before allocating its encoding.
///
/// # Arguments
///
/// - `&State` - The immutable document snapshot to encode.
///
/// # Returns
///
/// - `Result<usize, String>` - Exact encoded size or a validation error.
pub(crate) fn encoded_project_size(state: &State) -> Result<usize, String> {
    let (width, height): (u32, u32) = state.dimensions();
    let pixels: usize = project_pixel_count(width, height)?;
    let mut size: usize = 0;
    add_encoded_size(&mut size, PROJECT_MAGIC.len())?;
    add_encoded_size(&mut size, 4 * 5 + 1)?;
    for layer in state.get_layers() {
        validate_name(layer.get_name_ref())?;
        add_encoded_size(&mut size, 4 + layer.get_name_ref().len())?;
        add_encoded_size(&mut size, 1 + 4 + 1 + 1)?;
        add_encoded_size(&mut size, 1 + 1 + 4 + CURVE_SAMPLES * 4)?;
        if let Some(mask) = layer.mask() {
            if mask.len() != pixels {
                return Err(ERROR_MASK_SIZE.into());
            }
            if mask
                .iter()
                .any(|sample: &f32| !sample.is_finite() || !(0.0..=1.0).contains(sample))
            {
                return Err(ERROR_MASK_SAMPLE.into());
            }
            add_encoded_size(
                &mut size,
                pixels
                    .checked_mul(4)
                    .ok_or_else(|| ERROR_PROJECT_SIZE.to_string())?,
            )?;
        }
        let curves: [[f32; 5]; 4] = layer.curves();
        if curves
            .iter()
            .flatten()
            .any(|sample: &f32| !sample.is_finite() || !(0.0..=1.0).contains(sample))
        {
            return Err(ERROR_CURVE_SAMPLE.into());
        }
        add_encoded_size(
            &mut size,
            pixels
                .checked_mul(16)
                .ok_or_else(|| ERROR_PROJECT_SIZE.to_string())?,
        )?;
    }
    if state.get_selection_ref().is_some() {
        add_encoded_size(
            &mut size,
            pixels
                .checked_mul(4)
                .ok_or_else(|| ERROR_PROJECT_SIZE.to_string())?,
        )?;
    }
    Ok(size)
}

/// Reads and validates a boolean project flag.
///
/// # Arguments
///
/// - `&mut Reader<'_>` - Project cursor.
///
/// # Returns
///
/// - `Result<bool, String>` - The flag or a validation error.
pub(crate) fn read_flag(reader: &mut Reader<'_>) -> Result<bool, String> {
    match reader.u8()? {
        0 => Ok(false),
        1 => Ok(true),
        _ => Err(ERROR_INVALID_FLAG.into()),
    }
}

/// Reads a bounded range of validated floating-point samples.
///
/// # Arguments
///
/// - `&mut Reader<'_>` - Project cursor.
/// - `usize` - Number of samples to read.
/// - `&str` - Validation error for an invalid sample.
///
/// # Returns
///
/// - `Result<Vec<f32>, String>` - Decoded samples or a validation error.
pub(crate) fn read_samples(
    reader: &mut Reader<'_>,
    count: usize,
    error: &str,
) -> Result<Vec<f32>, String> {
    let byte_count: usize = count
        .checked_mul(4)
        .ok_or_else(|| ERROR_PROJECT_SIZE.to_string())?;
    if byte_count > reader.remaining() {
        return Err(ERROR_TRUNCATED.into());
    }
    let mut samples: Vec<f32> = vec![0.0; count];
    for sample in &mut samples {
        *sample = reader.f32()?;
        if !sample.is_finite() || !(0.0..=1.0).contains(sample) {
            return Err(error.to_string());
        }
    }
    Ok(samples)
}

/// Reads and validates four five-point tone curves.
///
/// # Arguments
///
/// - `&mut Reader<'_>` - Project cursor.
///
/// # Returns
///
/// - `Result<[[f32; 5]; 4], String>` - Decoded curves or a validation error.
pub(crate) fn read_curves(reader: &mut Reader<'_>) -> Result<[[f32; 5]; 4], String> {
    if reader.remaining() < CURVE_SAMPLES * 4 {
        return Err(ERROR_TRUNCATED.into());
    }
    let mut curves: [[f32; 5]; 4] = [[0.0; CURVE_POINTS]; CURVE_CHANNELS];
    for channel in &mut curves {
        for sample in channel {
            *sample = reader.f32()?;
            if !sample.is_finite() || !(0.0..=1.0).contains(sample) {
                return Err(ERROR_CURVE_SAMPLE.into());
            }
        }
    }
    Ok(curves)
}
