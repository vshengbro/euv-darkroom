use super::*;

/// Inherent implementation of [`SerSpec`].
impl SerSpec {
    /// Validate frame geometry and sample order separately from the selected range.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Fixed-size recording header.
    /// - `bool` - Use the inverted endian flag.
    ///
    /// # Returns
    ///
    /// - `Result<Self, String>` - Validated recording layout.
    fn parse(header: &[u8], siril: bool) -> Result<Self, String> {
        if header.len() < SER_HEADER_SIZE || &header[..SER_MAGIC.len()] != SER_MAGIC {
            return Err(SER_ERROR_HEADER.to_string());
        }
        let color: u32 = read_u32(header, 18)?;
        let endian: u32 = read_u32(header, 22)?;
        if endian != 0 && endian != 1 {
            return Err(SER_ERROR_ENDIAN.to_string());
        }
        let width: u32 = read_u32(header, 26)?;
        let height: u32 = read_u32(header, 30)?;
        let depth: u32 = read_u32(header, 34)?;
        let frame_count: u32 = read_u32(header, 38)?;
        validate_dimensions(width, height)?;
        if frame_count == 0 {
            return Err(FORMAT_ERROR_FRAMES.to_string());
        }
        let channels: usize = match color {
            SER_COLOR_MONO => 1,
            8..=11 if width >= 2 && height >= 2 => 1,
            SER_COLOR_RGB | SER_COLOR_BGR => 3,
            _ => return Err(SER_ERROR_COLOR.to_string()),
        };
        if !(1..=16).contains(&depth) {
            return Err(SER_ERROR_DEPTH.to_string());
        }
        let bytes_per_sample: usize = if depth <= 8 { 1 } else { 2 };
        let frame_size: usize = (width as usize)
            .checked_mul(height as usize)
            .and_then(|value: usize| value.checked_mul(channels))
            .and_then(|value: usize| value.checked_mul(bytes_per_sample))
            .ok_or_else(|| SER_ERROR_SIZE.to_string())?;
        Ok(Self {
            width,
            height,
            depth,
            frame_count,
            color,
            little: if siril { endian == 0 } else { endian == 1 },
            channels,
            bytes_per_sample,
            frame_size,
        })
    }

    /// Accept exactly the data section and an optional complete timestamp table.
    ///
    /// # Arguments
    ///
    /// - `u64` - Recording byte length.
    ///
    /// # Returns
    ///
    /// - `Result<(), String>` - Success for a complete recording.
    fn validate_recording_length(&self, file_len: u64) -> Result<(), String> {
        let data_end: u64 = (SER_HEADER_SIZE as u64)
            .checked_add(
                u64::from(self.get_frame_count())
                    .checked_mul(self.get_frame_size() as u64)
                    .ok_or_else(|| SER_ERROR_SIZE.to_string())?,
            )
            .ok_or_else(|| SER_ERROR_SIZE.to_string())?;
        let trailer: u64 = u64::from(self.get_frame_count())
            .checked_mul(SER_TRAILER_SIZE as u64)
            .ok_or_else(|| SER_ERROR_SIZE.to_string())?;
        let expected_end: u64 = data_end
            .checked_add(trailer)
            .ok_or_else(|| SER_ERROR_SIZE.to_string())?;
        if file_len != data_end && file_len != expected_end {
            return Err(SER_ERROR_TRUNCATED.to_string());
        }
        Ok(())
    }
}

/// Inherent implementation of [`SerWindow`].
impl SerWindow {
    /// Size of the SER v3 header in bytes.
    pub const HEADER_SIZE: usize = SER_HEADER_SIZE;

    /// Validate a recording and select a one-based inclusive frame range.
    ///
    /// # Arguments
    /// - `&[u8]` - At least the complete SER header.
    /// - `u64` - Absolute recording length in bytes.
    /// - `u32` - First selected frame, one-based and inclusive.
    /// - `u32` - Last selected frame, one-based and inclusive.
    /// - `bool` - Use Siril's inverted endian-flag convention.
    ///
    /// # Returns
    /// `Result<SerWindow, String>` - Validated selection or a descriptive error.
    pub fn parse(
        header: &[u8],
        file_len: u64,
        first: u32,
        last: u32,
        siril: bool,
    ) -> Result<Self, String> {
        let spec: SerSpec = SerSpec::parse(header, siril)?;
        spec.validate_recording_length(file_len)?;
        if !(1..=spec.get_frame_count()).contains(&last) || !(1..=last).contains(&first) {
            return Err(FORMAT_ERROR_FRAMES.to_string());
        }
        let count: usize = (last - first + 1) as usize;
        validate_frame_count(count)?;
        let pixels: usize = (spec.get_width() as usize)
            .checked_mul(spec.get_height() as usize)
            .and_then(|value: usize| value.checked_mul(count))
            .ok_or_else(|| SER_ERROR_SIZE.to_string())?;
        validate_total_pixels(pixels)?;
        let length: usize = count
            .checked_mul(spec.get_frame_size())
            .ok_or_else(|| SER_ERROR_SIZE.to_string())?;
        if length > MAX_INPUT_BYTES {
            return Err(FORMAT_ERROR_INPUT.to_string());
        }
        let offset: u64 = (SER_HEADER_SIZE as u64)
            .checked_add(
                u64::from(first - 1)
                    .checked_mul(spec.get_frame_size() as u64)
                    .ok_or_else(|| SER_ERROR_SIZE.to_string())?,
            )
            .ok_or_else(|| SER_ERROR_SIZE.to_string())?;
        if offset
            .checked_add(length as u64)
            .is_none_or(|end: u64| end > file_len)
        {
            return Err(SER_ERROR_TRUNCATED.to_string());
        }
        Ok(Self {
            offset,
            length,
            spec,
        })
    }

    /// Decode exactly the selected payload into linear RGBA32F frames.
    ///
    /// # Arguments
    /// - `&[u8]` - Payload at [`Self::get_offset`] with [`Self::get_length`] bytes.
    ///
    /// # Returns
    /// `Result<Vec<Rgba32FImage>, String>` - Selected frames in recording order or an error.
    pub fn decode(&self, payload: &[u8]) -> Result<Vec<Rgba32FImage>, String> {
        self.decode_with_alignment(payload, false)
    }

    /// Decode the selected payload with explicit MSB-aligned 10/12/14-bit u16 shifting.
    ///
    /// # Arguments
    /// - `&[u8]` - Payload bytes matching [`Self::get_length`].
    /// - `bool` - Shift 9..=15-bit samples right by `16 - depth` when MSB-aligned.
    ///
    /// # Returns
    /// `Result<Vec<Rgba32FImage>, String>` - Decoded linear frames.
    pub fn decode_with_alignment(
        &self,
        payload: &[u8],
        msb_u16: bool,
    ) -> Result<Vec<Rgba32FImage>, String> {
        if payload.len() != self.get_length() {
            return Err(SER_ERROR_TRUNCATED.to_string());
        }
        let spec: &SerSpec = self.get_spec();
        let count: usize = self.get_length() / spec.get_frame_size();
        let max_sample: f32 = ((1_u32 << spec.get_depth()) - 1) as f32;
        (0..count)
            .into_par_iter()
            .map(|frame_index: usize| -> Result<Rgba32FImage, String> {
                let start: usize = frame_index * spec.get_frame_size();
                let end: usize = start + spec.get_frame_size();
                let frame: &[u8] = payload
                    .get(start..end)
                    .ok_or_else(|| SER_ERROR_TRUNCATED.to_string())?;
                let pixels: usize = spec.get_width() as usize * spec.get_height() as usize;
                let bayer: bool = (8..=11).contains(&spec.get_color());
                let mut samples: Vec<f32> = Vec::with_capacity(if bayer { pixels } else { 0 });
                let mut rgba: Vec<f32> = Vec::with_capacity(if bayer { 0 } else { pixels * 4 });
                for pixel_index in 0..pixels {
                    let mut pixel: [f32; 4] = [0.0, 0.0, 0.0, 1.0];
                    for channel in 0..spec.get_channels() {
                        let offset: usize = (pixel_index * spec.get_channels() + channel)
                            * spec.get_bytes_per_sample();
                        let sample: u16 = self.read_sample(frame, offset, msb_u16)?;
                        let target: usize = if spec.get_color() == SER_COLOR_BGR {
                            spec.get_channels() - 1 - channel
                        } else {
                            channel
                        };
                        pixel[target] = f32::from(sample) / max_sample;
                    }
                    if bayer {
                        samples.push(pixel[0]);
                    } else if spec.get_color() == SER_COLOR_MONO {
                        rgba.extend_from_slice(&[pixel[0], pixel[0], pixel[0], 1.0]);
                    } else {
                        rgba.extend_from_slice(&pixel);
                    }
                }
                if bayer {
                    expand_mono(
                        &samples,
                        spec.get_width(),
                        spec.get_height(),
                        spec.get_color(),
                    )
                } else {
                    Rgba32FImage::from_raw(spec.get_width(), spec.get_height(), rgba)
                }
                .ok_or_else(|| SER_ERROR_SIZE.to_string())
            })
            .collect()
    }

    /// Read an aligned sample from a previously validated frame.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Encoded frame bytes.
    /// - `usize` - Offset relative to the first frame byte.
    /// - `bool` - Shift 9..=15-bit u16 samples right by `16 - depth` when MSB-aligned.
    ///
    /// # Returns
    ///
    /// - `Result<u16, String>` - Unsigned camera sample or a bounds error.
    fn read_sample(&self, frame: &[u8], offset: usize, msb_u16: bool) -> Result<u16, String> {
        let spec: &SerSpec = self.get_spec();
        if spec.get_bytes_per_sample() == 1 {
            let byte: u8 = *frame
                .get(offset)
                .ok_or_else(|| SER_ERROR_TRUNCATED.to_string())?;
            Ok(if spec.get_depth() < 8 {
                u16::from(byte) >> (8 - spec.get_depth())
            } else {
                u16::from(byte)
            })
        } else {
            let raw: u16 = read_u16(frame, offset, spec.get_little())?;
            Ok(if msb_u16 && spec.get_depth() < 16 {
                raw >> (16 - spec.get_depth())
            } else {
                raw
            })
        }
    }
}
