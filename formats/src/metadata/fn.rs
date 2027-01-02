use super::*;

/// Collect only non-sensitive camera and exposure tags from TIFF or JPEG EXIF.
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

/// Parses non-sensitive camera metadata rows and largest TIFF IFD geometry in a single pass.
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
        reader.read_ifd(
            root as usize,
            0,
            &mut values,
            &mut best_geom,
            &mut visited,
            None,
        );
    }
    let tiff_geom: Option<TiffGeometry> = if is_tiff { best_geom } else { None };
    (format_metadata(&values), tiff_geom)
}

/// Inspects structured EXIF, GPS, IPTC, FITS, SER, PSD or raster metadata from encoded file bytes.
///
/// # Arguments
/// - `&[u8]` - Encoded file bytes.
/// - `&str` - File extension without leading dot.
///
/// # Returns
/// `MediaMetadata` - Populated multi-dimensional metadata snapshot.
pub(crate) fn inspect_file_metadata(bytes: &[u8], extension: &str) -> MediaMetadata {
    let ext: String = normalized_extension(extension);
    if ([EXT_AVIF, EXT_HEIC, EXT_HEIF].contains(&ext.as_str()) || is_isobmff_image(bytes))
        && let Ok((iso_info, _, exif_tiff, _)) = inspect_isobmff_detailed(bytes)
    {
        let mut iso_meta: MediaMetadata = exif_tiff
            .as_deref()
            .map(|tiff: &[u8]| inspect_file_metadata(tiff, EXT_TIFF))
            .unwrap_or_default();
        let fmt_name: String = if !iso_info.get_major_brand().is_empty() {
            iso_info.get_major_brand().to_ascii_uppercase()
        } else {
            ext.to_ascii_uppercase()
        };
        iso_meta.set_format(fmt_name);
        if iso_info.get_width() > 0 {
            iso_meta.set_width(iso_info.get_width());
        }
        if iso_info.get_height() > 0 {
            iso_meta.set_height(iso_info.get_height());
        }
        if let Some(&depth) = iso_info.get_bits_per_channel().first() {
            iso_meta.set_bit_depth(u32::from(depth));
        }
        if iso_meta.get_orientation() == 0 && iso_info.get_rotation_ccw_deg() != 0 {
            let mapped_orient: u16 = match iso_info.get_rotation_ccw_deg() {
                90 => 8,
                180 => 3,
                270 => 6,
                _ => 1,
            };
            iso_meta.set_orientation(mapped_orient);
        }
        iso_meta.set_frame_count(1);
        return iso_meta;
    }
    let mut meta: MediaMetadata = MediaMetadata::default();
    meta.set_format(ext.to_ascii_uppercase());
    let is_tiff: bool = bytes.starts_with(TIFF_LITTLE) || bytes.starts_with(TIFF_BIG);
    let tiff_payload: Option<&[u8]> = if is_tiff {
        Some(bytes)
    } else {
        jpeg_exif(bytes)
    };
    let mut values: BTreeMap<u16, String> = BTreeMap::new();
    let mut best_geom: Option<TiffGeometry> = None;
    let mut gps: GpsCoordinates = (None, None, None);
    let mut raw_iptc: Vec<u8> = Vec::new();
    if let Some(payload) = tiff_payload
        && let Some(reader) = TiffReader::new(payload)
        && let Some(root) = reader.u32(4)
        && root >= 8
    {
        let mut visited: Vec<usize> = Vec::new();
        reader.read_ifd(
            root as usize,
            0,
            &mut values,
            &mut best_geom,
            &mut visited,
            Some((&mut gps, &mut raw_iptc)),
        );
    }
    if raw_iptc.is_empty()
        && let Some(app13_iptc) = jpeg_app13_iptc(bytes)
    {
        raw_iptc.extend_from_slice(app13_iptc);
    }
    let cam_rows: Vec<(String, String)> = format_metadata(&values);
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
    apply_extended_exif_tags(&mut meta, &values);
    meta.set_gps_latitude(gps.0);
    meta.set_gps_longitude(gps.1);
    meta.set_gps_altitude_m(gps.2);
    if !raw_iptc.is_empty() {
        parse_iptc_iim(&raw_iptc, &mut meta);
    }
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
            if let Some(psd_iptc) = extract_psd_iptc_resource(bytes) {
                parse_iptc_iim(psd_iptc, &mut meta);
            }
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
        && let Some((w, h, bits)) = if is_tiff { best_geom } else { None }
    {
        meta.set_width(w);
        meta.set_height(h);
        meta.set_bit_depth(bits);
        meta.set_frame_count(1);
    }
    meta
}

/// Populate expanded EXIF metadata fields on `MediaMetadata` from parsed TIFF tag map.
///
/// # Arguments
/// - `&mut MediaMetadata` - Metadata record updated in place.
/// - `&BTreeMap<u16, String>` - Decoded TIFF/EXIF tag values.
fn apply_extended_exif_tags(meta: &mut MediaMetadata, values: &BTreeMap<u16, String>) {
    if let Some(v) = values.get(&TAG_SOFTWARE) {
        meta.set_software(v.clone());
    }
    if let Some(v) = values.get(&TAG_ARTIST) {
        meta.set_artist(v.clone());
    }
    if let Some(v) = values.get(&TAG_COPYRIGHT) {
        meta.set_copyright(v.clone());
    }
    if let Some(v) = values.get(&TAG_EXPOSURE_BIAS) {
        meta.set_exposure_bias(v.clone());
    }
    if let Some(v) = values.get(&TAG_METERING_MODE) {
        meta.set_metering_mode(v.clone());
    }
    if let Some(v) = values.get(&TAG_FLASH) {
        meta.set_flash(v.clone());
    }
    if let Some(v) = values.get(&TAG_FOCAL_35MM) {
        meta.set_focal_length_35mm(v.clone());
    }
    if let Some(v) = values.get(&TAG_WHITE_BALANCE) {
        meta.set_white_balance_mode(v.clone());
    }
    if let Some(v) = values
        .get(&TAG_ORIENTATION)
        .and_then(|s: &String| s.parse::<u16>().ok())
    {
        meta.set_orientation(v);
    }
    if let Some(v) = values.get(&TAG_COLOR_SPACE) {
        meta.set_color_space_tag(v.clone());
    }
}

/// Scan Photoshop `8BIM` image resource blocks for an IPTC-NAA (`0x0404`) payload.
///
/// # Arguments
/// - `&[u8]` - Photoshop Image Resource Block sequence.
///
/// # Returns
/// `Option<&[u8]>` - Raw IPTC IIM data slice when present.
fn find_8bim_iptc(resources: &[u8]) -> Option<&[u8]> {
    let mut pos: usize = 0;
    while pos + 12 <= resources.len() {
        if &resources[pos..pos + 4] != IPTC_BIM_SIG {
            return None;
        }
        let res_id: u16 = u16::from_be_bytes([resources[pos + 4], resources[pos + 5]]);
        let name_len: usize = usize::from(resources[pos + 6]);
        let padded_name: usize = (name_len + 1) + ((name_len + 1) % 2);
        let len_pos: usize = pos.checked_add(6)?.checked_add(padded_name)?;
        if len_pos + 4 > resources.len() {
            return None;
        }
        let data_len: usize = u32::from_be_bytes([
            resources[len_pos],
            resources[len_pos + 1],
            resources[len_pos + 2],
            resources[len_pos + 3],
        ]) as usize;
        let data_start: usize = len_pos + 4;
        let data_end: usize = data_start.checked_add(data_len)?;
        if data_end > resources.len() {
            return None;
        }
        if res_id == IPTC_RESOURCE_ID {
            return Some(&resources[data_start..data_end]);
        }
        pos = data_end + (data_len % 2);
    }
    None
}

/// Extract IPTC IIM bytes from a PSD/PSB file's Image Resources section.
///
/// # Arguments
/// - `&[u8]` - Complete PSD/PSB file bytes.
///
/// # Returns
/// `Option<&[u8]>` - IPTC IIM slice when embedded in the image resources section.
fn extract_psd_iptc_resource(bytes: &[u8]) -> Option<&[u8]> {
    if bytes.len() < 34 || !bytes.starts_with(PSD_SIGNATURE) {
        return None;
    }
    let color_len: usize =
        u32::from_be_bytes([bytes[26], bytes[27], bytes[28], bytes[29]]) as usize;
    let res_len_pos: usize = 30_usize.checked_add(color_len)?;
    let res_len_bytes: [u8; 4] = bytes.get(res_len_pos..res_len_pos + 4)?.try_into().ok()?;
    let res_len: usize = u32::from_be_bytes(res_len_bytes) as usize;
    let res_start: usize = res_len_pos + 4;
    let resources: &[u8] = bytes.get(res_start..res_start.checked_add(res_len)?)?;
    find_8bim_iptc(resources)
}

/// Locate the first JPEG APP13 Photoshop IPTC-IIM payload before image scan data.
///
/// # Arguments
/// - `&[u8]` - JPEG file bytes.
///
/// # Returns
/// `Option<&[u8]>` - IPTC IIM bytes when an APP13 `Photoshop 3.0` segment with `0x0404` exists.
fn jpeg_app13_iptc(bytes: &[u8]) -> Option<&[u8]> {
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
        if marker == 0xed {
            let payload: &[u8] = &bytes[offset + 2..end];
            if let Some(resources) = payload.strip_prefix(PHOTOSHOP_APP13_PREFIX)
                && let Some(iptc) = find_8bim_iptc(resources)
            {
                return Some(iptc);
            }
        }
        offset = end;
    }
    None
}

/// Parse IPTC IIM Application Record 2 datasets into `MediaMetadata` fields.
///
/// # Arguments
/// - `&[u8]` - Raw IPTC IIM dataset stream.
/// - `&mut MediaMetadata` - Metadata snapshot updated in place.
fn parse_iptc_iim(data: &[u8], meta: &mut MediaMetadata) {
    let mut pos: usize = 0;
    let mut city: String = String::new();
    let mut country: String = String::new();
    let mut keywords: Vec<String> = Vec::new();
    while pos + 5 <= data.len() {
        if data[pos] != 0x1c {
            pos += 1;
            continue;
        }
        let record: u8 = data[pos + 1];
        let dataset: u8 = data[pos + 2];
        let raw_len: u16 = u16::from_be_bytes([data[pos + 3], data[pos + 4]]);
        let (val_start, val_len): (usize, usize) = if raw_len & 0x8000 != 0 {
            let ext_bytes: usize = usize::from(raw_len & 0x7fff);
            if ext_bytes > 4 || pos + 5 + ext_bytes > data.len() {
                break;
            }
            let mut big_len: usize = 0;
            for b in &data[pos + 5..pos + 5 + ext_bytes] {
                big_len = (big_len << 8) | usize::from(*b);
            }
            (pos + 5 + ext_bytes, big_len)
        } else {
            (pos + 5, usize::from(raw_len))
        };
        let val_end: usize = match val_start.checked_add(val_len) {
            Some(v) if v <= data.len() => v,
            _ => break,
        };
        if record == 2 {
            let text: String = String::from_utf8_lossy(&data[val_start..val_end])
                .chars()
                .take(META_MAX_CHARS)
                .map(|c: char| if c.is_control() { ' ' } else { c })
                .collect::<String>()
                .trim()
                .to_string();
            if !text.is_empty() {
                match dataset {
                    5 => {
                        meta.set_iptc_title(text);
                    }
                    25 => {
                        if !keywords.contains(&text) {
                            keywords.push(text);
                        }
                    }
                    80 => {
                        meta.set_iptc_creator(text);
                    }
                    90 => {
                        city = text;
                    }
                    101 => {
                        country = text;
                    }
                    116 => {
                        meta.set_iptc_copyright(text);
                    }
                    120 => {
                        meta.set_iptc_caption(text);
                    }
                    _ => {}
                }
            }
        }
        pos = val_end;
    }
    if !keywords.is_empty() {
        meta.set_iptc_keywords(keywords);
    }
    let location: String = match (city.is_empty(), country.is_empty()) {
        (false, false) => format!("{city}, {country}"),
        (false, true) => city,
        (true, false) => country,
        (true, true) => String::new(),
    };
    if !location.is_empty() {
        meta.set_iptc_location(location);
    }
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

/// Escape special XML characters in text or attribute payloads.
///
/// # Arguments
/// - `&str` - Unescaped UTF-8 text.
///
/// # Returns
/// `String` - XML-escaped string.
fn xml_escape(input: &str) -> String {
    let mut out: String = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str(XMP_XML_AMP),
            '<' => out.push_str(XMP_XML_LT),
            '>' => out.push_str(XMP_XML_GT),
            '"' => out.push_str(XMP_XML_QUOT),
            '\'' => out.push_str(XMP_XML_APOS),
            _ => out.push(ch),
        }
    }
    out
}

/// Unescape standard XML entities back into UTF-8 characters.
///
/// # Arguments
/// - `&str` - XML-encoded text.
///
/// # Returns
/// `String` - Decoded plain text.
fn xml_unescape(input: &str) -> String {
    input
        .replace(XMP_XML_QUOT, "\"")
        .replace(XMP_XML_APOS, "'")
        .replace(XMP_XML_LT, "<")
        .replace(XMP_XML_GT, ">")
        .replace(XMP_XML_AMP, "&")
}

/// Extract all `<rdf:li ...>text</rdf:li>` element values within an XML fragment.
///
/// # Arguments
/// - `&str` - Inner XML of an RDF container (`dc:subject`, `dc:title`, etc.).
///
/// # Returns
/// `Vec<String>` - Unescaped list item strings in document order.
fn extract_rdf_li_values(fragment: &str) -> Vec<String> {
    let mut items: Vec<String> = Vec::new();
    let mut rest: &str = fragment;
    while let Some(open_pos) = rest.find(XMP_LI_OPEN) {
        let after_open: &str = &rest[open_pos + XMP_LI_OPEN.len()..];
        let gt_pos: usize = match after_open.find('>') {
            Some(p) => p,
            None => break,
        };
        let content_start: &str = &after_open[gt_pos + 1..];
        let close_pos: usize = match content_start.find(XMP_LI_CLOSE) {
            Some(p) => p,
            None => break,
        };
        let raw_val: &str = &content_start[..close_pos];
        let decoded: String = xml_unescape(raw_val.trim());
        if !decoded.is_empty() {
            items.push(decoded);
        }
        rest = &content_start[close_pos + XMP_LI_CLOSE.len()..];
    }
    items
}

/// Extract the inner XML between `<tag ...>` and `</tag>`.
///
/// # Arguments
/// - `&'a str` - Complete XMP XML string.
/// - `&str` - Qualified tag name such as `dc:title`.
///
/// # Returns
/// `Option<&'a str>` - Inner XML content when the element is present.
fn extract_xml_element<'a>(xml: &'a str, tag: &str) -> Option<&'a str> {
    let open_pat: String = format!("<{tag}");
    let close_pat: String = format!("</{tag}>");
    let mut cursor: &'a str = xml;
    while let Some(start) = cursor.find(&open_pat) {
        let after: &'a str = &cursor[start + open_pat.len()..];
        let next: u8 = *after.as_bytes().first()?;
        let boundary_ok: bool = next.is_ascii_whitespace() || next == XMP_BYTE_GT;
        if !boundary_ok && next != XMP_BYTE_SLASH {
            cursor = after;
            continue;
        }
        let gt: usize = after.find('>')?;
        if gt > 0 && after.as_bytes()[gt - 1] == XMP_BYTE_SLASH {
            cursor = &after[gt + 1..];
            continue;
        }
        let body: &'a str = &after[gt + 1..];
        let end: usize = body.find(&close_pat)?;
        return Some(&body[..end]);
    }
    None
}

/// Parse XML `key="value"` attributes from an `<rdf:Description ...>` opening tag.
///
/// # Arguments
/// - `&str` - Slice containing attribute assignments inside `<rdf:Description ...>`.
///
/// # Returns
/// `Vec<(String, String)>` - Parsed `(key, unescaped_value)` pairs.
fn parse_xml_attributes(header: &str) -> Vec<(String, String)> {
    let mut attrs: Vec<(String, String)> = Vec::new();
    let bytes: &[u8] = header.as_bytes();
    let mut pos: usize = 0;
    while pos < bytes.len() {
        while pos < bytes.len() && bytes[pos].is_ascii_whitespace() {
            pos += 1;
        }
        if pos >= bytes.len() {
            break;
        }
        if bytes[pos] == XMP_BYTE_SLASH || bytes[pos] == XMP_BYTE_GT {
            break;
        }
        let key_start: usize = pos;
        while pos < bytes.len()
            && !bytes[pos].is_ascii_whitespace()
            && bytes[pos] != XMP_BYTE_EQ
            && bytes[pos] != XMP_BYTE_GT
        {
            pos += 1;
        }
        let key: &str = &header[key_start..pos];
        while pos < bytes.len() && bytes[pos].is_ascii_whitespace() {
            pos += 1;
        }
        if pos >= bytes.len() || bytes[pos] != XMP_BYTE_EQ {
            continue;
        }
        pos += 1;
        while pos < bytes.len() && bytes[pos].is_ascii_whitespace() {
            pos += 1;
        }
        if pos >= bytes.len() {
            break;
        }
        if bytes[pos] != XMP_BYTE_DQUOTE && bytes[pos] != XMP_BYTE_SQUOTE {
            break;
        }
        let quote: u8 = bytes[pos];
        pos += 1;
        let val_start: usize = pos;
        while pos < bytes.len() && bytes[pos] != quote {
            pos += 1;
        }
        if pos >= bytes.len() {
            break;
        }
        let val: String = xml_unescape(&header[val_start..pos]);
        pos += 1;
        if !key.is_empty() {
            attrs.push((key.to_string(), val));
        }
    }
    attrs
}

/// Apply one parsed XMP attribute key-value pair onto an [`XmpSidecar`].
///
/// # Arguments
/// - `&mut XmpSidecar` - Sidecar being populated.
/// - `&str` - Qualified XMP attribute name.
/// - `&str` - Unescaped attribute value.
fn apply_xmp_attr(sidecar: &mut XmpSidecar, key: &str, value: &str) {
    if key == XMP_ATTR_ABOUT || key == XMP_PREFIX_XMLNS || key.starts_with(XMP_PREFIX_XMLNS_COLON) {
        return;
    }
    match key {
        XMP_ATTR_RATING => {
            if let Ok(v) = value.trim().parse::<u8>() {
                sidecar.set_rating(v.min(5));
            }
        }
        XMP_ATTR_LABEL => {
            sidecar.set_label(value.to_string());
        }
        XMP_ATTR_CREATE_DATE => {
            sidecar.set_create_date(value.to_string());
        }
        XMP_ATTR_CREATOR_TOOL => {
            sidecar.set_software(value.to_string());
        }
        XMP_ATTR_EXPOSURE => {
            if let Ok(v) = value.trim().parse::<f32>()
                && v.is_finite()
            {
                sidecar.set_exposure_ev(v);
            }
        }
        XMP_ATTR_TEMPERATURE => {
            if let Ok(v) = value.trim().parse::<u32>() {
                sidecar.set_temperature(v);
            }
        }
        XMP_ATTR_TINT => {
            if let Ok(v) = value.trim().parse::<i32>() {
                sidecar.set_tint(v);
            }
        }
        XMP_ATTR_CONTRAST => {
            if let Ok(v) = value.trim().parse::<i32>() {
                sidecar.set_contrast(v);
            }
        }
        XMP_ATTR_HIGHLIGHTS => {
            if let Ok(v) = value.trim().parse::<i32>() {
                sidecar.set_highlights(v);
            }
        }
        XMP_ATTR_SHADOWS => {
            if let Ok(v) = value.trim().parse::<i32>() {
                sidecar.set_shadows(v);
            }
        }
        XMP_ATTR_WHITES => {
            if let Ok(v) = value.trim().parse::<i32>() {
                sidecar.set_whites(v);
            }
        }
        XMP_ATTR_BLACKS => {
            if let Ok(v) = value.trim().parse::<i32>() {
                sidecar.set_blacks(v);
            }
        }
        XMP_ATTR_CLARITY => {
            if let Ok(v) = value.trim().parse::<i32>() {
                sidecar.set_clarity(v);
            }
        }
        XMP_ATTR_VIBRANCE => {
            if let Ok(v) = value.trim().parse::<i32>() {
                sidecar.set_vibrance(v);
            }
        }
        XMP_ATTR_SATURATION => {
            if let Ok(v) = value.trim().parse::<i32>() {
                sidecar.set_saturation(v);
            }
        }
        _ => {
            let _: Option<String> = sidecar
                .get_mut_custom_tags()
                .insert(key.to_string(), value.to_string());
        }
    }
}

/// Parse an Adobe XMP sidecar XML document into an [`XmpSidecar`].
///
/// # Arguments
/// - `&str` - UTF-8 XMP XML text.
///
/// # Returns
/// `Result<XmpSidecar, String>` - Populated XMP sidecar or a parse error.
pub(crate) fn parse_xmp_sidecar(xml: &str) -> Result<XmpSidecar, String> {
    if xml.len() > MAX_INPUT_BYTES {
        return Err(FORMAT_ERROR_INPUT.to_string());
    }
    if !xml.contains(XMP_MARKER_META) && !xml.contains(XMP_MARKER_RDF) {
        return Err(XMP_ERROR_FORMAT.to_string());
    }
    let mut sidecar: XmpSidecar = XmpSidecar::default();
    let mut rest: &str = xml;
    while let Some(desc_pos) = rest.find(XMP_DESC_OPEN) {
        let after: &str = &rest[desc_pos + XMP_DESC_OPEN.len()..];
        let gt_pos: usize = match after.find('>') {
            Some(p) => p,
            None => return Err(XMP_ERROR_FORMAT.to_string()),
        };
        let attr_str: &str = &after[..gt_pos];
        for (key, value) in parse_xml_attributes(attr_str) {
            apply_xmp_attr(&mut sidecar, &key, &value);
        }
        rest = &after[gt_pos + 1..];
    }
    if let Some(body) = extract_xml_element(xml, XMP_TAG_CREATOR) {
        let items: Vec<String> = extract_rdf_li_values(body);
        if let Some(first) = items.into_iter().next() {
            sidecar.set_creator(first);
        }
    }
    if let Some(body) = extract_xml_element(xml, XMP_TAG_RIGHTS) {
        let items: Vec<String> = extract_rdf_li_values(body);
        if let Some(first) = items.into_iter().next() {
            sidecar.set_copyright(first);
        }
    }
    if let Some(body) = extract_xml_element(xml, XMP_TAG_TITLE) {
        let items: Vec<String> = extract_rdf_li_values(body);
        if let Some(first) = items.into_iter().next() {
            sidecar.set_title(first);
        }
    }
    if let Some(body) = extract_xml_element(xml, XMP_TAG_DESCRIPTION) {
        let items: Vec<String> = extract_rdf_li_values(body);
        if let Some(first) = items.into_iter().next() {
            sidecar.set_description(first);
        }
    }
    if let Some(body) = extract_xml_element(xml, XMP_TAG_SUBJECT) {
        let items: Vec<String> = extract_rdf_li_values(body);
        if !items.is_empty() {
            sidecar.set_keywords(items);
        }
    }
    Ok(sidecar)
}

/// Return whether a byte is valid inside an XML attribute name for XMP serialization.
///
/// # Arguments
/// - `u8` - Candidate ASCII byte.
///
/// # Returns
/// `bool` - True when allowed in a qualified XML attribute name.
fn is_valid_xmp_attr_byte(byte: u8) -> bool {
    if byte.is_ascii_alphanumeric() {
        return true;
    }
    XMP_ATTR_EXTRA_BYTES.contains(&byte)
}

/// Serialize an [`XmpSidecar`] into an Adobe-compatible XMP RDF/XML sidecar string.
///
/// # Arguments
/// - `&XmpSidecar` - Sidecar fields to serialize.
///
/// # Returns
/// `String` - Complete XMP XML document.
pub(crate) fn serialize_xmp_sidecar(sidecar: &XmpSidecar) -> String {
    let mut out: String = String::from(XMP_PACKET_START);
    if sidecar.get_rating() > 0 {
        out.push_str(&format!(
            "\n   {XMP_ATTR_RATING}=\"{}\"",
            sidecar.get_rating().min(5)
        ));
    }
    if !sidecar.get_label().is_empty() {
        out.push_str(&format!(
            "\n   {XMP_ATTR_LABEL}=\"{}\"",
            xml_escape(sidecar.get_label())
        ));
    }
    if !sidecar.get_create_date().is_empty() {
        out.push_str(&format!(
            "\n   {XMP_ATTR_CREATE_DATE}=\"{}\"",
            xml_escape(sidecar.get_create_date())
        ));
    }
    if !sidecar.get_software().is_empty() {
        out.push_str(&format!(
            "\n   {XMP_ATTR_CREATOR_TOOL}=\"{}\"",
            xml_escape(sidecar.get_software())
        ));
    }
    if sidecar.get_exposure_ev().abs() > 1.0e-6 {
        out.push_str(&format!(
            "\n   {XMP_ATTR_EXPOSURE}=\"{:+.2}\"",
            sidecar.get_exposure_ev()
        ));
    }
    if sidecar.get_temperature() > 0 {
        out.push_str(&format!(
            "\n   {XMP_ATTR_TEMPERATURE}=\"{}\"",
            sidecar.get_temperature()
        ));
    }
    if sidecar.get_tint() != 0 {
        out.push_str(&format!(
            "\n   {XMP_ATTR_TINT}=\"{:+}\"",
            sidecar.get_tint()
        ));
    }
    if sidecar.get_contrast() != 0 {
        out.push_str(&format!(
            "\n   {XMP_ATTR_CONTRAST}=\"{:+}\"",
            sidecar.get_contrast()
        ));
    }
    if sidecar.get_highlights() != 0 {
        out.push_str(&format!(
            "\n   {XMP_ATTR_HIGHLIGHTS}=\"{:+}\"",
            sidecar.get_highlights()
        ));
    }
    if sidecar.get_shadows() != 0 {
        out.push_str(&format!(
            "\n   {XMP_ATTR_SHADOWS}=\"{:+}\"",
            sidecar.get_shadows()
        ));
    }
    if sidecar.get_whites() != 0 {
        out.push_str(&format!(
            "\n   {XMP_ATTR_WHITES}=\"{:+}\"",
            sidecar.get_whites()
        ));
    }
    if sidecar.get_blacks() != 0 {
        out.push_str(&format!(
            "\n   {XMP_ATTR_BLACKS}=\"{:+}\"",
            sidecar.get_blacks()
        ));
    }
    if sidecar.get_clarity() != 0 {
        out.push_str(&format!(
            "\n   {XMP_ATTR_CLARITY}=\"{:+}\"",
            sidecar.get_clarity()
        ));
    }
    if sidecar.get_vibrance() != 0 {
        out.push_str(&format!(
            "\n   {XMP_ATTR_VIBRANCE}=\"{:+}\"",
            sidecar.get_vibrance()
        ));
    }
    if sidecar.get_saturation() != 0 {
        out.push_str(&format!(
            "\n   {XMP_ATTR_SATURATION}=\"{:+}\"",
            sidecar.get_saturation()
        ));
    }
    for (key, value) in sidecar.get_custom_tags() {
        let valid_name: bool = !key.is_empty() && key.bytes().all(is_valid_xmp_attr_byte);
        if valid_name {
            out.push_str(&format!("\n   {key}=\"{}\"", xml_escape(value)));
        }
    }
    out.push_str(">\n");
    if !sidecar.get_creator().is_empty() {
        out.push_str(&format!(
            "   <{XMP_TAG_CREATOR}><rdf:Seq><rdf:li>{}</rdf:li></rdf:Seq></{XMP_TAG_CREATOR}>\n",
            xml_escape(sidecar.get_creator())
        ));
    }
    if !sidecar.get_copyright().is_empty() {
        out.push_str(&format!(
            "   <{XMP_TAG_RIGHTS}><rdf:Alt><rdf:li xml:lang=\"x-default\">{}</rdf:li></rdf:Alt></{XMP_TAG_RIGHTS}>\n",
            xml_escape(sidecar.get_copyright())
        ));
    }
    if !sidecar.get_title().is_empty() {
        out.push_str(&format!(
            "   <{XMP_TAG_TITLE}><rdf:Alt><rdf:li xml:lang=\"x-default\">{}</rdf:li></rdf:Alt></{XMP_TAG_TITLE}>\n",
            xml_escape(sidecar.get_title())
        ));
    }
    if !sidecar.get_description().is_empty() {
        out.push_str(&format!(
            "   <{XMP_TAG_DESCRIPTION}><rdf:Alt><rdf:li xml:lang=\"x-default\">{}</rdf:li></rdf:Alt></{XMP_TAG_DESCRIPTION}>\n",
            xml_escape(sidecar.get_description())
        ));
    }
    if !sidecar.get_keywords().is_empty() {
        out.push_str(&format!("   <{XMP_TAG_SUBJECT}><rdf:Bag>\n"));
        for keyword in sidecar.get_keywords() {
            out.push_str(&format!("    <rdf:li>{}</rdf:li>\n", xml_escape(keyword)));
        }
        out.push_str(&format!("   </rdf:Bag></{XMP_TAG_SUBJECT}>\n"));
    }
    out.push_str(XMP_PACKET_END);
    out
}
