use super::*;

/// Collect only camera and exposure tags from TIFF or JPEG EXIF.
///
/// # Arguments
///
/// - `&[u8]` - Original encoded bytes.
///
/// # Returns
///
/// - `Vec<(String, String)>` - Available label and value pairs.
pub(crate) fn camera_metadata(bytes: &[u8]) -> Vec<(String, String)> {
    parse_tiff_metadata(bytes).0
}

/// Parses camera metadata rows and largest TIFF IFD geometry in a single pass.
///
/// # Arguments
///
/// - `&[u8]` - Original encoded bytes.
///
/// # Returns
///
/// - `TiffMetadataParsed` - Metadata rows and optional `(width, height, bit_depth)`.
fn parse_tiff_metadata(bytes: &[u8]) -> TiffMetadataParsed {
    let is_tiff: bool = bytes.starts_with(TIFF_LITTLE) || bytes.starts_with(TIFF_BIG);
    let payload: &[u8] = if is_tiff {
        bytes
    } else {
        match jpeg_exif(bytes) {
            Some(value) => value,
            None => return (Vec::new(), None),
        }
    };
    let mut values: BTreeMap<u16, String> = BTreeMap::new();
    let mut best_geom: Option<TiffGeometry> = None;
    if let Some(reader) = TiffReader::new(payload)
        && let Some(root) = reader.u32(4)
        && root >= 8
    {
        let mut visited: Vec<usize> = Vec::new();
        reader.read_ifd(root as usize, 0, &mut values, &mut best_geom, &mut visited);
    }
    let tiff_geom: Option<TiffGeometry> = if is_tiff { best_geom } else { None };
    (format_metadata(&values), tiff_geom)
}

/// Inspects structured EXIF, FITS, SER, PSD or raster metadata from encoded file bytes.
///
/// # Arguments
/// - `&[u8]` - Encoded file bytes.
/// - `&str` - File extension without leading dot.
///
/// # Returns
/// `MediaMetadata` - Populated multi-dimensional metadata snapshot.
pub(crate) fn inspect_file_metadata(bytes: &[u8], extension: &str) -> MediaMetadata {
    let ext: String = normalized_extension(extension);
    let mut meta: MediaMetadata = MediaMetadata::default();
    meta.set_format(ext.to_ascii_uppercase());
    let (cam_rows, tiff_geom): TiffMetadataParsed = parse_tiff_metadata(bytes);
    for (k, v) in &cam_rows {
        if k == LABEL_CAMERA {
            meta.set_camera(v.clone());
        } else if k == LABEL_LENS {
            meta.set_lens(v.clone());
        } else if k == LABEL_ISO {
            meta.set_iso(v.clone());
        } else if k == LABEL_EXPOSURE {
            meta.set_exposure(v.clone());
        } else if k == LABEL_APERTURE {
            meta.set_aperture(v.clone());
        } else if k == LABEL_FOCAL {
            meta.set_focal_length(v.clone());
        } else if k == LABEL_DATETIME {
            meta.set_datetime(v.clone());
        }
    }
    meta.set_extra(cam_rows);
    if ext == EXT_FITS || ext == EXT_FIT || bytes.starts_with(FITS_SIMPLE) {
        meta.set_format(META_FMT_FITS.to_string());
        let headers: BTreeMap<String, String> = parse_fits_headers(bytes);
        if let Some(w) = headers
            .get(FITS_KEY_NAXIS1)
            .and_then(|v: &String| v.parse().ok())
        {
            meta.set_width(w);
        }
        if let Some(h) = headers
            .get(FITS_KEY_NAXIS2)
            .and_then(|v: &String| v.parse().ok())
        {
            meta.set_height(h);
        }
        if let Some(bp) = headers
            .get(FITS_KEY_BITPIX)
            .and_then(|v: &String| v.parse::<i32>().ok())
        {
            meta.set_bit_depth(bp.unsigned_abs());
        }
        meta.set_frame_count(1);
        meta.set_fits_headers(headers);
        return meta;
    }
    if ext == EXT_SER || bytes.starts_with(SER_MAGIC) {
        meta.set_format(META_FMT_SER.to_string());
        if let Some(info) = parse_ser_metadata(bytes) {
            meta.set_width(info.width);
            meta.set_height(info.height);
            meta.set_bit_depth(info.depth);
            meta.set_frame_count(info.frame_count);
            meta.set_ser_observer(info.observer);
            meta.set_ser_instrument(info.instrument);
            meta.set_ser_telescope(info.telescope);
            meta.set_ser_timestamps_sec(info.timestamps_sec);
        }
        return meta;
    }
    if ext == META_EXT_PSD || ext == META_EXT_PSB || bytes.starts_with(PSD_SIGNATURE) {
        if bytes.len() >= 26 {
            let ver: u16 = u16::from_be_bytes([bytes[4], bytes[5]]);
            let height: u32 = u32::from_be_bytes([bytes[14], bytes[15], bytes[16], bytes[17]]);
            let width: u32 = u32::from_be_bytes([bytes[18], bytes[19], bytes[20], bytes[21]]);
            let depth: u16 = u16::from_be_bytes([bytes[22], bytes[23]]);
            meta.set_format(if ver == 2 {
                META_FMT_PSB.to_string()
            } else {
                META_FMT_PSD.to_string()
            });
            meta.set_width(width);
            meta.set_height(height);
            meta.set_bit_depth(u32::from(depth));
        }
        return meta;
    }
    if let Some(fmt) = ImageFormat::from_extension(&ext)
        && let Ok(decoder) = ImageReader::with_format(Cursor::new(bytes), fmt).into_decoder()
    {
        let (w, h): (u32, u32) = decoder.dimensions();
        meta.set_width(w);
        meta.set_height(h);
        meta.set_bit_depth(u32::from(decoder.color_type().bits_per_pixel()));
        meta.set_frame_count(1);
    }
    if meta.get_width() == 0
        && let Some((w, h, bits)) = tiff_geom
    {
        meta.set_width(w);
        meta.set_height(h);
        meta.set_bit_depth(bits);
        meta.set_frame_count(1);
    }
    meta
}

/// Locate the first JPEG APP1 EXIF payload before image scan data.
///
/// # Arguments
/// - `&[u8]` - JPEG file bytes.
///
/// # Returns
/// - `Option<&[u8]>` - TIFF payload when a complete APP1 segment exists.
fn jpeg_exif(bytes: &[u8]) -> Option<&[u8]> {
    if bytes.len() < 4 || bytes[..2] != [0xff, 0xd8] {
        return None;
    }
    let mut offset: usize = 2;
    while offset + 4 <= bytes.len() {
        if bytes[offset] != 0xff {
            return None;
        }
        while offset < bytes.len() && bytes[offset] == 0xff {
            offset += 1;
        }
        let marker: u8 = *bytes.get(offset)?;
        offset += 1;
        if marker == 0xda || marker == 0xd9 {
            return None;
        }
        if marker == 0x01 || (0xd0..=0xd7).contains(&marker) {
            continue;
        }
        let length: usize =
            u16::from_be_bytes([*bytes.get(offset)?, *bytes.get(offset + 1)?]) as usize;
        if length < 2 {
            return None;
        }
        let end: usize = offset.checked_add(length)?;
        if end > bytes.len() {
            return None;
        }
        if marker == 0xe1 {
            let payload: &[u8] = &bytes[offset + 2..end];
            if let Some(value) = payload.strip_prefix(EXIF_PREFIX) {
                return Some(value);
            }
        }
        offset = end;
    }
    None
}

/// Order camera fields for the inspector.
///
/// # Arguments
///
/// - `&BTreeMap<u16, String>` - Sanitized camera fields keyed by TIFF tag.
///
/// # Returns
///
/// - `Vec<(String, String)>` - Available label and value pairs.
fn format_metadata(values: &BTreeMap<u16, String>) -> Vec<(String, String)> {
    let mut info: Vec<(String, String)> = Vec::new();
    let make: &str = values.get(&TAG_MAKE).map(String::as_str).unwrap_or("");
    let model: &str = values.get(&TAG_MODEL).map(String::as_str).unwrap_or("");
    let camera: String = [make, model]
        .into_iter()
        .filter(|part: &&str| !part.is_empty())
        .collect::<Vec<&str>>()
        .join(" ");
    push_metadata(&mut info, LABEL_CAMERA, &camera);
    push_metadata(
        &mut info,
        LABEL_LENS,
        values
            .get(&TAG_LENS_MODEL)
            .map(String::as_str)
            .unwrap_or(""),
    );
    push_metadata(
        &mut info,
        LABEL_ISO,
        values.get(&TAG_ISO).map(String::as_str).unwrap_or(""),
    );
    for (tag, label) in [
        (TAG_EXPOSURE, LABEL_EXPOSURE),
        (TAG_FNUMBER, LABEL_APERTURE),
        (TAG_FOCAL, LABEL_FOCAL),
    ] {
        if let Some(value) = values.get(&tag) {
            push_metadata(&mut info, label, value);
        }
    }
    let date: &str = values
        .get(&TAG_DATETIME_ORIGINAL)
        .or_else(|| values.get(&TAG_DATETIME))
        .map(String::as_str)
        .unwrap_or("");
    if let Some((day, time)) = date.split_once(' ')
        && day.len() == 10
        && day.is_ascii()
    {
        let mut normalized: String = format!("{} {}", day.replace(':', "-"), time.trim());
        if let Some(offset) = values.get(&TAG_OFFSET)
            && values.contains_key(&TAG_DATETIME_ORIGINAL)
        {
            normalized.push(' ');
            normalized.push_str(offset);
        }
        push_metadata(&mut info, LABEL_DATETIME, &normalized);
    }
    info
}

/// Skip absent fields and bound combined strings.
///
/// # Arguments
///
/// - `&mut Vec<(String, String)>` - Output rows.
/// - `&str` - Label.
/// - `&str` - Display value.
fn push_metadata(info: &mut Vec<(String, String)>, key: &str, value: &str) {
    if !value.trim().is_empty() {
        info.push((
            key.to_string(),
            value.trim().chars().take(META_MAX_CHARS).collect(),
        ));
    }
}
