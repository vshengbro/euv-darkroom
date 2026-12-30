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
pub(crate) fn expand_mono(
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

/// Extracts observer, instrument, telescope, geometry and UTC frame timestamps from a SER stream.
///
/// # Arguments
/// - `&[u8]` - SER recording bytes (header or full recording).
///
/// # Returns
/// `Option<SerHeaderInfo>` - Parsed header metadata and relative timestamps in seconds.
pub(crate) fn parse_ser_metadata(bytes: &[u8]) -> Option<SerHeaderInfo> {
    if bytes.len() < SER_HEADER_SIZE || &bytes[..SER_MAGIC.len()] != SER_MAGIC {
        return None;
    }
    let color: u32 = read_u32(bytes, 18).ok()?;
    let width: u32 = read_u32(bytes, 26).ok()?;
    let height: u32 = read_u32(bytes, 30).ok()?;
    let depth: u32 = read_u32(bytes, 34).ok()?;
    let frame_count: u32 = read_u32(bytes, 38).ok()?;
    let observer: String = trim_ascii_field(&bytes[42..82]);
    let instrument: String = trim_ascii_field(&bytes[82..122]);
    let telescope: String = trim_ascii_field(&bytes[122..162]);
    let channels: usize = match color {
        SER_COLOR_RGB | SER_COLOR_BGR => 3,
        _ => 1,
    };
    let bps: usize = if depth <= 8 { 1 } else { 2 };
    let data_len: usize = (width as usize)
        .checked_mul(height as usize)?
        .checked_mul(channels)?
        .checked_mul(bps)?
        .checked_mul(frame_count as usize)?;
    let trailer_start: usize = SER_HEADER_SIZE.checked_add(data_len)?;
    let trailer_len: usize = (frame_count as usize).checked_mul(SER_TRAILER_SIZE)?;
    let mut timestamps_sec: Vec<f32> = Vec::new();
    if let Some(trailer) = bytes.get(trailer_start..trailer_start + trailer_len) {
        let mut first_tick: Option<u64> = None;
        for chunk in trailer.as_chunks::<8>().0 {
            let tick: u64 = u64::from_le_bytes(*chunk);
            let base: u64 = *first_tick.get_or_insert(tick);
            let delta_sec: f64 = tick.saturating_sub(base) as f64 * 1.0e-7;
            timestamps_sec.push(delta_sec as f32);
        }
    }
    Some(SerHeaderInfo {
        width,
        height,
        depth,
        frame_count,
        observer,
        instrument,
        telescope,
        timestamps_sec,
    })
}

/// Decodes a fixed-width ASCII field stripping trailing NULs and spaces.
///
/// # Arguments
/// - `&[u8]` - Fixed-width header field.
///
/// # Returns
/// `String` - Trimmed readable string.
fn trim_ascii_field(field: &[u8]) -> String {
    let end: usize = field
        .iter()
        .position(|b: &u8| *b == 0)
        .unwrap_or(field.len());
    String::from_utf8_lossy(&field[..end]).trim().to_string()
}
