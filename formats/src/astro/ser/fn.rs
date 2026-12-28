use super::*;

/// Read a little-endian SER header integer.
///
/// # Arguments
/// - `&[u8]` - SER header bytes.
/// - `usize` - Integer offset.
///
/// # Returns
/// `Result<u32, String>` - Header integer or an error.
pub(super) fn read_u32(bytes: &[u8], offset: usize) -> Result<u32, String> {
    let raw: [u8; 4] = bytes
        .get(offset..offset + 4)
        .ok_or_else(|| SER_ERROR_HEADER.to_string())?
        .try_into()
        .map_err(|_| SER_ERROR_HEADER.to_string())?;
    Ok(u32::from_le_bytes(raw))
}

/// Read a SER sample using the declared payload endianness.
///
/// # Arguments
/// - `&[u8]` - SER frame bytes.
/// - `usize` - Sample offset.
/// - `bool` - Whether samples are little-endian.
///
/// # Returns
/// `Result<u16, String>` - Sample value or an error.
pub(super) fn read_u16(bytes: &[u8], offset: usize, little: bool) -> Result<u16, String> {
    let raw: [u8; 2] = bytes
        .get(offset..offset + 2)
        .ok_or_else(|| SER_ERROR_TRUNCATED.to_string())?
        .try_into()
        .map_err(|_| SER_ERROR_TRUNCATED.to_string())?;
    Ok(if little {
        u16::from_le_bytes(raw)
    } else {
        u16::from_be_bytes(raw)
    })
}

/// Expand a single measured plane into straight RGBA samples.
///
/// # Arguments
///
/// - `&[f32]` - Sensor values in scan order.
/// - `u32` - Width of the recording.
/// - `u32` - Height of the recording.
/// - `u32` - Bayer color identifier.
///
/// # Returns
///
/// - `Option<Rgba32FImage>` - Demosaiced image if the dimensions are valid.
pub(super) fn expand_mono(
    samples: &[f32],
    width: u32,
    height: u32,
    color: u32,
) -> Option<Rgba32FImage> {
    let stride: usize = width as usize;
    let tile: [usize; 4] = BAYER_TILES[(color - 8) as usize];
    let mut rgba: Vec<f32> = Vec::with_capacity(samples.len() * 4);
    for (pixel_index, sample) in samples.iter().enumerate() {
        let x: usize = pixel_index % stride;
        let y: usize = pixel_index / stride;
        let known: usize = tile[(y % 2) * 2 + x % 2];
        let mut pixel: [f32; 4] = [0.0, 0.0, 0.0, 1.0];
        let mut count: [u8; 3] = [0; 3];
        for py in y.saturating_sub(1)..=(y + 1).min(height as usize - 1) {
            for px in x.saturating_sub(1)..=(x + 1).min(stride - 1) {
                let channel: usize = tile[(py % 2) * 2 + px % 2];
                if channel != known {
                    pixel[channel] += samples[py * stride + px];
                    count[channel] += 1;
                }
            }
        }
        pixel[known] = *sample;
        count[known] = 1;
        for channel in 0..3 {
            pixel[channel] /= f32::from(count[channel]);
        }
        rgba.extend_from_slice(&pixel);
    }
    Rgba32FImage::from_raw(width, height, rgba)
}

/// Decode every mono/Bayer/RGB/BGR SER frame into linear RGBA32F.
///
/// # Arguments
/// - `&[u8]` - Encoded SER bytes.
///
/// # Returns
/// `Result<Vec<Rgba32FImage>, String>` - Linear frames or an error.
pub(crate) fn decode_ser(bytes: &[u8]) -> Result<Vec<Rgba32FImage>, String> {
    validate_input(bytes)?;
    let frame_count: u32 = read_u32(bytes, 38)?;
    let window: SerWindow = SerWindow::parse(bytes, bytes.len() as u64, 1, frame_count, false)?;
    let start: usize = window.get_offset() as usize;
    window.decode(&bytes[start..start + window.get_length()])
}
