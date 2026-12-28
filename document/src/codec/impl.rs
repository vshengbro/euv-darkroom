use super::*;

/// Encodes and decodes versioned lossless project documents.
impl Document {
    /// Maximum encoded project bytes accepted by the native decoder.
    pub const MAX_PROJECT_BYTES: usize = MAX_PROJECT_BYTES;

    /// Serializes the current snapshot without history.
    ///
    /// # Returns
    ///
    /// - `Result<Vec<u8>, String>` - Encoded project bytes or a size error.
    pub fn encode(&self) -> Result<Vec<u8>, String> {
        let state: &State = self.get_state();
        let size: usize = encoded_project_size(state)?;
        let dims: (u32, u32) = state.dimensions();
        let mut bytes: Vec<u8> = Vec::with_capacity(size);
        bytes.extend_from_slice(PROJECT_MAGIC);
        push_u32(&mut bytes, PROJECT_VERSION);
        push_u32(&mut bytes, dims.0);
        push_u32(&mut bytes, dims.1);
        push_u32(&mut bytes, state.get_active() as u32);
        push_u32(&mut bytes, state.get_layers().len() as u32);
        bytes.push(u8::from(state.get_selection_ref().is_some()));
        for layer in state.get_layers() {
            push_string(&mut bytes, layer.get_name_ref())?;
            bytes.push(u8::from(layer.get_visible()));
            push_f32(&mut bytes, layer.get_opacity());
            bytes.push(blend_id(layer.get_blend()));
            bytes.push(u8::from(layer.get_clipped()));
            bytes.push(u8::from(layer.mask().is_some()));
            bytes.push(u8::from(layer.get_mask_enabled()));
            push_u32(
                &mut bytes,
                layer.mask().map_or(0, |mask: &[f32]| mask.len() as u32),
            );
            if let Some(mask) = layer.mask() {
                for value in mask {
                    push_f32(&mut bytes, *value);
                }
            }
            for channel in layer.curves() {
                for value in channel {
                    push_f32(&mut bytes, value);
                }
            }
            for pixel in layer.get_image().pixels() {
                for value in pixel.0 {
                    push_f32(&mut bytes, value);
                }
            }
        }
        if let Some(selection) = state.get_selection_ref() {
            for value in selection.iter() {
                push_f32(&mut bytes, *value);
            }
        }
        Ok(bytes)
    }

    /// Decodes and validates a complete versioned project.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Encoded project bytes.
    ///
    /// # Returns
    ///
    /// - `Result<Self, String>` - The decoded document or a validation error.
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() > MAX_PROJECT_BYTES {
            return Err(ERROR_PROJECT_SIZE.into());
        }
        let mut reader: Reader<'_> = Reader { bytes, offset: 0 };
        if reader.take(PROJECT_MAGIC.len())? != PROJECT_MAGIC {
            return Err("invalid project magic".into());
        }
        let version: u32 = reader.u32()?;
        if version != PROJECT_VERSION_V1
            && version != PROJECT_VERSION_V2
            && version != PROJECT_VERSION
        {
            return Err("unsupported project version".into());
        }
        let width: u32 = reader.u32()?;
        let height: u32 = reader.u32()?;
        validate_dimensions(width, height)?;
        let active: u32 = reader.u32()?;
        let count: u32 = reader.u32()?;
        if count == 0 || count as usize > MAX_LAYERS {
            return Err("invalid layer count".into());
        }
        if active as usize >= count as usize {
            return Err("invalid active layer".into());
        }
        let selection_flag: u8 = reader.u8()?;
        if selection_flag > 1 {
            return Err("invalid selection flag".into());
        }
        let pixel_bytes: u64 = u64::from(width)
            .checked_mul(u64::from(height))
            .and_then(|pixels: u64| pixels.checked_mul(16))
            .ok_or_else(|| ERROR_PROJECT_SIZE.to_string())?;
        let layer_overhead: u64 = match version {
            PROJECT_VERSION_V1 => 4 + 1 + 1 + 4 + 1,
            PROJECT_VERSION_V2 => 4 + 1 + 1 + 4 + 1 + 1 + 1 + 4 + CURVE_SAMPLES as u64 * 4,
            _ => 4 + 1 + 1 + 4 + 1 + 1 + 1 + 1 + 4 + CURVE_SAMPLES as u64 * 4,
        };
        let layer_minimum: u64 = pixel_bytes + layer_overhead;
        let selection_bytes: u64 = u64::from(selection_flag) * (pixel_bytes / 4);
        let payload_minimum: u64 = u64::from(count)
            .checked_mul(layer_minimum)
            .and_then(|layers: u64| layers.checked_add(selection_bytes))
            .ok_or_else(|| ERROR_PROJECT_SIZE.to_string())?;
        let required_total: u64 = payload_minimum
            .checked_add(reader.get_offset() as u64)
            .ok_or_else(|| ERROR_PROJECT_SIZE.to_string())?;
        if required_total > MAX_PROJECT_BYTES as u64 {
            return Err(ERROR_PROJECT_SIZE.into());
        }
        let pixel_count: usize = project_pixel_count(width, height)?;
        if payload_minimum > reader.remaining() as u64 {
            return Err(ERROR_TRUNCATED.into());
        }
        let mut layers: Vec<Layer> = Vec::with_capacity(count as usize);
        for _ in 0..count {
            let name: String = reader.string()?;
            validate_name(&name)?;
            let visible: bool = match reader.u8()? {
                0 => false,
                1 => true,
                _ => return Err("invalid visibility flag".into()),
            };
            let opacity: f32 = reader.f32()?;
            if !opacity.is_finite() || !(0.0..=1.0).contains(&opacity) {
                return Err("invalid layer opacity".into());
            }
            let blend: Blend = blend_from_id(reader.u8()?)?;
            let mut mask: Option<Arc<[f32]>> = None;
            let mut mask_enabled: bool = true;
            let mut curves: [[f32; 5]; 4] = IDENTITY_CURVES;
            let mut clipped: bool = false;
            if version == PROJECT_VERSION {
                clipped = read_flag(&mut reader)?;
            }
            if version == PROJECT_VERSION_V2 || version == PROJECT_VERSION {
                let mask_flag: bool = read_flag(&mut reader)?;
                mask_enabled = read_flag(&mut reader)?;
                let mask_len: usize =
                    usize::try_from(reader.u32()?).map_err(|_| ERROR_MASK_SIZE.to_string())?;
                if mask_flag {
                    if mask_len != pixel_count {
                        return Err(ERROR_MASK_SIZE.into());
                    }
                    mask = Some(Arc::from(read_samples(
                        &mut reader,
                        mask_len,
                        ERROR_MASK_SAMPLE,
                    )?));
                } else if mask_len != 0 {
                    return Err(ERROR_MASK_SIZE.into());
                }
                curves = read_curves(&mut reader)?;
            }
            if pixel_count > reader.remaining() / 16 {
                return Err(ERROR_TRUNCATED.into());
            }
            let mut samples: Vec<f32> = vec![0.0; pixel_count * 4];
            for sample in &mut samples {
                *sample = reader.f32()?;
            }
            let image: Rgba32FImage = Rgba32FImage::from_raw(width, height, samples)
                .ok_or_else(|| "invalid image payload".to_string())?;
            validate_image(&image)?;
            layers.push(Layer {
                name,
                visible,
                opacity,
                blend,
                clipped,
                image: Arc::new(image),
                mask,
                mask_enabled,
                curves,
            });
        }
        let selection: Option<Arc<[f32]>> = if selection_flag == 1 {
            Some(Arc::from(read_samples(
                &mut reader,
                pixel_count,
                "invalid selection sample",
            )?))
        } else {
            None
        };
        if reader.remaining() != 0 {
            return Err("trailing project data".into());
        }
        let state: Arc<State> = Arc::new(State {
            layers,
            active: active as usize,
            selection,
        });
        let history: History = History {
            states: vec![Arc::clone(&state)],
            cursor: 0,
        };
        Ok(Document {
            state,
            history: Arc::new(history),
        })
    }
}

/// Reads primitive values from an encoded project cursor.
impl<'a> Reader<'a> {
    /// Returns the number of unread bytes.
    ///
    /// # Returns
    ///
    /// - `usize` - The remaining byte count.
    pub(crate) fn remaining(&self) -> usize {
        self.get_bytes().len() - self.get_offset()
    }

    /// Advances the cursor and returns a borrowed byte slice.
    ///
    /// # Arguments
    ///
    /// - `usize` - The number of bytes to read.
    ///
    /// # Returns
    ///
    /// - `Result<&[u8], String>` - The requested bytes or a truncation error.
    pub(crate) fn take(&mut self, length: usize) -> Result<&[u8], String> {
        let offset: usize = self.get_offset();
        if length > self.remaining() {
            return Err(ERROR_TRUNCATED.into());
        }
        let end: usize = offset + length;
        let bytes: &'a [u8] = self.get_bytes();
        let result: &[u8] = &bytes[offset..end];
        self.set_offset(end);
        Ok(result)
    }

    /// Reads one unsigned byte.
    ///
    /// # Returns
    ///
    /// - `Result<u8, String>` - The decoded byte or a truncation error.
    pub(crate) fn u8(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }

    /// Reads one little-endian unsigned integer.
    ///
    /// # Returns
    ///
    /// - `Result<u32, String>` - The decoded integer or a truncation error.
    pub(crate) fn u32(&mut self) -> Result<u32, String> {
        let bytes: [u8; 4] = self
            .take(4)?
            .try_into()
            .map_err(|_| "invalid integer".to_string())?;
        Ok(u32::from_le_bytes(bytes))
    }

    /// Reads one little-endian floating-point sample.
    ///
    /// # Returns
    ///
    /// - `Result<f32, String>` - The decoded sample or a truncation error.
    pub(crate) fn f32(&mut self) -> Result<f32, String> {
        let bytes: [u8; 4] = self
            .take(4)?
            .try_into()
            .map_err(|_| "invalid float".to_string())?;
        Ok(f32::from_bits(u32::from_le_bytes(bytes)))
    }

    /// Reads a length-prefixed UTF-8 layer name.
    ///
    /// # Returns
    ///
    /// - `Result<String, String>` - The decoded name or a validation error.
    pub(crate) fn string(&mut self) -> Result<String, String> {
        let length: usize = self.u32()? as usize;
        if length == 0 || length > MAX_NAME_BYTES {
            return Err("invalid layer name length".into());
        }
        let bytes: &[u8] = self.take(length)?;
        String::from_utf8(bytes.to_vec()).map_err(|_| "layer name is not UTF-8".into())
    }
}
