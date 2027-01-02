use super::*;

/// Inherent implementation of [`MediaMetadata`].
impl MediaMetadata {
    /// Return signed decimal GPS latitude in degrees when present.
    ///
    /// # Returns
    /// `Option<f64>` - Latitude in degrees (North positive, South negative).
    pub fn gps_latitude(&self) -> Option<f64> {
        let Self { gps_latitude, .. } = self;
        *gps_latitude
    }

    /// Return signed decimal GPS longitude in degrees when present.
    ///
    /// # Returns
    /// `Option<f64>` - Longitude in degrees (East positive, West negative).
    pub fn gps_longitude(&self) -> Option<f64> {
        let Self { gps_longitude, .. } = self;
        *gps_longitude
    }

    /// Return signed GPS altitude in meters above sea level when present.
    ///
    /// # Returns
    /// `Option<f64>` - Altitude in meters.
    pub fn gps_altitude_m(&self) -> Option<f64> {
        let Self { gps_altitude_m, .. } = self;
        *gps_altitude_m
    }
}

/// Inherent implementation of [`XmpSidecar`].
impl XmpSidecar {
    /// Parse an Adobe XMP sidecar XML document into structured metadata and Camera Raw settings.
    ///
    /// # Arguments
    /// - `&str` - UTF-8 XMP sidecar XML text.
    ///
    /// # Returns
    /// `Result<Self, String>` - Parsed XMP sidecar or a format error.
    pub fn parse(xml: &str) -> Result<Self, String> {
        parse_xmp_sidecar(xml)
    }

    /// Serialize this XMP sidecar into an Adobe Lightroom / Camera Raw compatible `.xmp` XML packet.
    ///
    /// # Returns
    /// `String` - Complete XMP sidecar XML document.
    pub fn to_xml(&self) -> String {
        serialize_xmp_sidecar(self)
    }
}

/// Checked access to classic TIFF directories, relative to the embedded header.
impl<'a> TiffReader<'a> {
    /// Verify the byte order and classic TIFF signature.
    ///
    /// # Arguments
    ///
    /// - `&'a [u8]` - TIFF header and its payload.
    ///
    /// # Returns
    ///
    /// - `Option<Self>` - `Some(...)` on success, `None` otherwise.
    pub(crate) fn new(bytes: &'a [u8]) -> Option<Self> {
        if bytes.len() < 8 {
            return None;
        }
        let little: bool = if bytes.starts_with(TIFF_LITTLE) {
            true
        } else if bytes.starts_with(TIFF_BIG) {
            false
        } else {
            return None;
        };
        let reader: Self = Self { bytes, little };
        if reader.u16(2)? != 42 {
            return None;
        }
        Some(reader)
    }

    /// Read a word without alignment assumptions.
    ///
    /// # Arguments
    ///
    /// - `usize` - Byte offset relative to the TIFF header.
    ///
    /// # Returns
    ///
    /// - `Option<u16>` - `Some(...)` on success, `None` otherwise.
    fn u16(&self, offset: usize) -> Option<u16> {
        let bytes: [u8; 2] = self
            .get_bytes()
            .get(offset..offset.checked_add(2)?)?
            .try_into()
            .ok()?;
        Some(if self.get_little() {
            u16::from_le_bytes(bytes)
        } else {
            u16::from_be_bytes(bytes)
        })
    }

    /// Read a directory pointer or numeric component.
    ///
    /// # Arguments
    ///
    /// - `usize` - Byte offset relative to the TIFF header.
    ///
    /// # Returns
    ///
    /// - `Option<u32>` - `Some(...)` on success, `None` otherwise.
    pub(super) fn u32(&self, offset: usize) -> Option<u32> {
        let bytes: [u8; 4] = self
            .get_bytes()
            .get(offset..offset.checked_add(4)?)?
            .try_into()
            .ok()?;
        Some(if self.get_little() {
            u32::from_le_bytes(bytes)
        } else {
            u32::from_be_bytes(bytes)
        })
    }

    /// Read a sanitized ASCII string tag value bounded by `META_MAX_TEXT` and `META_MAX_CHARS`.
    ///
    /// # Arguments
    /// - `usize` - Inline 4-byte value/offset slot address.
    /// - `u32` - Declared component count.
    ///
    /// # Returns
    /// `Option<String>` - Trimmed non-empty string if valid UTF-8.
    fn read_ascii(&self, slot: usize, count: u32) -> Option<String> {
        let length: usize = count as usize;
        if !(1..=META_MAX_TEXT).contains(&length) {
            return None;
        }
        let start: usize = if length <= 4 {
            slot
        } else {
            self.u32(slot)? as usize
        };
        let raw: &[u8] = self.get_bytes().get(start..start.checked_add(length)?)?;
        let text: String = str::from_utf8(raw)
            .ok()?
            .chars()
            .take(META_MAX_CHARS)
            .map(|ch: char| if ch.is_control() { ' ' } else { ch })
            .collect();
        let value: &str = text.trim();
        (!value.is_empty()).then(|| value.to_owned())
    }

    /// Read a 3-rational DMS triplet from a GPS IFD entry into decimal degrees.
    ///
    /// # Arguments
    /// - `usize` - Inline 4-byte value/offset slot address.
    /// - `u16` - Declared TIFF field type.
    /// - `u32` - Declared component count.
    ///
    /// # Returns
    /// `Option<f64>` - Unsigned decimal degrees when all three rationals are valid.
    fn read_gps_dms(&self, slot: usize, kind: u16, count: u32) -> Option<f64> {
        if kind != TYPE_RATIONAL || count < 3 {
            return None;
        }
        let start: usize = self.u32(slot)? as usize;
        let mut parts: [f64; 3] = [0.0; 3];
        for (i, part) in parts.iter_mut().enumerate() {
            let base: usize = start.checked_add(i * 8)?;
            let n: u32 = self.u32(base)?;
            let d: u32 = self.u32(base.checked_add(4)?)?;
            if d == 0 {
                return None;
            }
            *part = f64::from(n) / f64::from(d);
        }
        let deg: f64 = parts[0] + parts[1] / 60.0 + parts[2] / 3600.0;
        deg.is_finite().then_some(deg)
    }

    /// Parse a bounded GPS IFD into decimal latitude, longitude, and altitude.
    ///
    /// # Arguments
    /// - `usize` - GPS IFD byte offset relative to the TIFF header.
    /// - `&mut GpsCoordinates` - Output `(lat, lon, alt)` tuple.
    fn read_gps_ifd(&self, offset: usize, gps: &mut GpsCoordinates) {
        let count: usize = match self.u16(offset) {
            Some(value) if value <= META_MAX_ENTRIES => value as usize,
            _ => return,
        };
        let mut lat_ref: Option<String> = None;
        let mut lon_ref: Option<String> = None;
        let mut lat_deg: Option<f64> = None;
        let mut lon_deg: Option<f64> = None;
        let mut alt_ref: u8 = 0;
        let mut alt_m: Option<f64> = None;
        for index in 0..count {
            let entry: usize = match offset.checked_add(2 + index * 12) {
                Some(v) => v,
                None => break,
            };
            let tag: u16 = match self.u16(entry) {
                Some(v) => v,
                None => continue,
            };
            let kind: u16 = match self.u16(entry + 2) {
                Some(v) => v,
                None => continue,
            };
            let items: u32 = match self.u32(entry + 4) {
                Some(v) => v,
                None => continue,
            };
            let slot: usize = entry + 8;
            match tag {
                GPS_TAG_LAT_REF if kind == TYPE_ASCII => {
                    lat_ref = self.read_ascii(slot, items);
                }
                GPS_TAG_LON_REF if kind == TYPE_ASCII => {
                    lon_ref = self.read_ascii(slot, items);
                }
                GPS_TAG_LAT => {
                    lat_deg = self.read_gps_dms(slot, kind, items);
                }
                GPS_TAG_LON => {
                    lon_deg = self.read_gps_dms(slot, kind, items);
                }
                GPS_TAG_ALT_REF if kind == TYPE_BYTE && items >= 1 => {
                    if let Some(&b) = self.get_bytes().get(slot) {
                        alt_ref = b;
                    }
                }
                GPS_TAG_ALT if kind == TYPE_RATIONAL && items == 1 => {
                    if let Some(start) = self.u32(slot).map(|v: u32| v as usize)
                        && let (Some(n), Some(d)) = (self.u32(start), self.u32(start + 4))
                        && d > 0
                    {
                        alt_m = Some(f64::from(n) / f64::from(d));
                    }
                }
                _ => {}
            }
        }
        if let Some(deg) = lat_deg {
            let signed: f64 = if lat_ref.as_deref() == Some("S") {
                -deg
            } else {
                deg
            };
            gps.0 = Some(signed);
        }
        if let Some(deg) = lon_deg {
            let signed: f64 = if lon_ref.as_deref() == Some("W") {
                -deg
            } else {
                deg
            };
            gps.1 = Some(signed);
        }
        if let Some(meters) = alt_m {
            gps.2 = Some(if alt_ref == 1 { -meters } else { meters });
        }
    }

    /// Resolve and format a single permitted camera field, never a raw byte dump.
    ///
    /// # Arguments
    ///
    /// - `usize` - Validated entry address.
    /// - `u16` - EXIF tag.
    /// - `u16` - Declared storage type.
    /// - `u32` - Number of stored components.
    /// - `bool` - Whether expanded metadata tags beyond core camera info are included.
    ///
    /// # Returns
    ///
    /// - `Option<String>` - Sanitized text or a measured value with units.
    fn field(
        &self,
        entry: usize,
        tag: u16,
        kind: u16,
        count: u32,
        extended: bool,
    ) -> Option<String> {
        let slot: usize = entry + 8;
        match tag {
            key if kind == TYPE_ASCII
                && ([
                    TAG_MAKE,
                    TAG_MODEL,
                    TAG_LENS_MODEL,
                    TAG_DATETIME,
                    TAG_DATETIME_ORIGINAL,
                    TAG_OFFSET,
                ]
                .contains(&key)
                    || (extended && [TAG_SOFTWARE, TAG_ARTIST, TAG_COPYRIGHT].contains(&key))) =>
            {
                self.read_ascii(slot, count)
            }
            TAG_ISO if count == 1 => {
                let iso: u32 = match kind {
                    TYPE_SHORT => u32::from(self.u16(slot)?),
                    TYPE_LONG => self.u32(slot)?,
                    _ => return None,
                };
                (iso > 0).then(|| iso.to_string())
            }
            key if [TAG_EXPOSURE, TAG_FNUMBER, TAG_FOCAL].contains(&key)
                && count == 1
                && matches!(kind, TYPE_RATIONAL | TYPE_SRATIONAL) =>
            {
                let start: usize = self.u32(slot)? as usize;
                let n: u32 = self.u32(start)?;
                let d: u32 = self.u32(start.checked_add(4)?)?;
                if n == 0 || d == 0 || (kind == TYPE_SRATIONAL && (n as i32 <= 0 || d as i32 <= 0))
                {
                    return None;
                }
                let value: f64 = f64::from(n) / f64::from(d);
                Some(match tag {
                    TAG_FNUMBER => format!("f/{value:.1}"),
                    TAG_FOCAL => format!("{value} mm"),
                    _ if n < d && d.is_multiple_of(n) => format!("1/{} s", d / n),
                    _ if d / n > 10 => format!("{n}/{d} s"),
                    _ => format!("{value} s"),
                })
            }
            TAG_EXPOSURE_BIAS
                if extended && count == 1 && matches!(kind, TYPE_SRATIONAL | TYPE_RATIONAL) =>
            {
                let start: usize = self.u32(slot)? as usize;
                let n: i32 = self.u32(start)? as i32;
                let d: i32 = self.u32(start.checked_add(4)?)? as i32;
                if d == 0 {
                    return None;
                }
                let ev: f64 = f64::from(n) / f64::from(d);
                Some(format!("{ev:+.2} EV"))
            }
            TAG_METERING_MODE if extended && count == 1 && kind == TYPE_SHORT => {
                let code: u16 = self.u16(slot)?;
                Some(
                    match code {
                        1 => METERING_AVERAGE,
                        2 => METERING_CENTER,
                        3 => METERING_SPOT,
                        4 => METERING_MULTI_SPOT,
                        5 => METERING_PATTERN,
                        6 => METERING_PARTIAL,
                        _ => METERING_UNKNOWN,
                    }
                    .to_string(),
                )
            }
            TAG_FLASH if extended && count == 1 && kind == TYPE_SHORT => {
                let code: u16 = self.u16(slot)?;
                Some(
                    if code & 1 != 0 {
                        FLASH_FIRED
                    } else {
                        FLASH_NOT_FIRED
                    }
                    .to_string(),
                )
            }
            TAG_FOCAL_35MM if extended && count == 1 && kind == TYPE_SHORT => {
                let mm: u16 = self.u16(slot)?;
                (mm > 0).then(|| format!("{mm} mm"))
            }
            TAG_WHITE_BALANCE if extended && count == 1 && kind == TYPE_SHORT => {
                let code: u16 = self.u16(slot)?;
                Some(if code == 0 { WB_AUTO } else { WB_MANUAL }.to_string())
            }
            TAG_ORIENTATION if extended && count == 1 && kind == TYPE_SHORT => {
                let code: u16 = self.u16(slot)?;
                (1..=8).contains(&code).then(|| code.to_string())
            }
            TAG_COLOR_SPACE if extended && count == 1 && kind == TYPE_SHORT => {
                let code: u16 = self.u16(slot)?;
                Some(
                    if code == 1 {
                        COLOR_SPACE_SRGB
                    } else {
                        COLOR_SPACE_UNCALIBRATED
                    }
                    .to_string(),
                )
            }
            _ => None,
        }
    }

    /// Read the first numeric scalar from a SHORT or LONG TIFF entry.
    ///
    /// # Arguments
    ///
    /// - `usize` - Validated entry address.
    /// - `u16` - Declared storage type.
    /// - `u32` - Number of stored components.
    ///
    /// # Returns
    ///
    /// - `Option<u32>` - First positive scalar component when decodable.
    fn first_u32(&self, entry: usize, kind: u16, count: u32) -> Option<u32> {
        if count == 0 {
            return None;
        }
        let slot: usize = entry + 8;
        match kind {
            TYPE_SHORT => {
                if count <= 2 {
                    Some(u32::from(self.u16(slot)?))
                } else {
                    let start: usize = self.u32(slot)? as usize;
                    Some(u32::from(self.u16(start)?))
                }
            }
            TYPE_LONG => {
                if count == 1 {
                    self.u32(slot)
                } else {
                    let start: usize = self.u32(slot)? as usize;
                    self.u32(start)
                }
            }
            _ => None,
        }
    }

    /// Extract raw bytes of a TIFF IPTC-NAA (`0x83BB`) tag when present.
    ///
    /// # Arguments
    /// - `usize` - Validated entry address.
    /// - `u16` - Declared storage type.
    /// - `u32` - Number of stored elements.
    ///
    /// # Returns
    /// `Option<&'a [u8]>` - Raw IPTC IIM payload bytes.
    fn read_iptc_tag(&self, entry: usize, kind: u16, count: u32) -> Option<&'a [u8]> {
        let elem_size: usize = match kind {
            TYPE_BYTE | TYPE_ASCII | TYPE_UNDEFINED => 1,
            TYPE_LONG => 4,
            _ => return None,
        };
        let byte_len: usize = (count as usize).checked_mul(elem_size)?;
        if !(5..=65_536).contains(&byte_len) {
            return None;
        }
        let slot: usize = entry + 8;
        let start: usize = if byte_len <= 4 {
            slot
        } else {
            self.u32(slot)? as usize
        };
        self.get_bytes().get(start..start.checked_add(byte_len)?)
    }

    /// Resolve single or multi-entry child IFD offsets (EXIF, SubIFDs, or GPS).
    ///
    /// # Arguments
    ///
    /// - `usize` - Validated entry address.
    /// - `u16` - Declared storage type.
    /// - `u32` - Number of stored offsets.
    ///
    /// # Returns
    ///
    /// - `Vec<usize>` - Valid child IFD byte offsets within the TIFF payload.
    fn child_ifd_offsets(&self, entry: usize, kind: u16, count: u32) -> Vec<usize> {
        let mut out: Vec<usize> = Vec::new();
        if !matches!(kind, TYPE_LONG | TYPE_IFD) || count == 0 {
            return out;
        }
        let slot: usize = entry + 8;
        if count == 1 {
            if let Some(pointer) = self.u32(slot)
                && pointer >= 8
            {
                out.push(pointer as usize);
            }
            return out;
        }
        let bounded: usize = count.min(META_MAX_SUBIFDS) as usize;
        let base: usize = match self.u32(slot) {
            Some(pointer) if pointer >= 8 => pointer as usize,
            _ => return out,
        };
        for idx in 0..bounded {
            let item_offset: usize = match base.checked_add(idx * 4) {
                Some(val) => val,
                None => break,
            };
            if let Some(pointer) = self.u32(item_offset)
                && pointer >= 8
            {
                out.push(pointer as usize);
            }
        }
        out
    }

    /// Traverse bounded directories once, collecting camera tags and optionally GPS/IPTC/extended EXIF.
    ///
    /// # Arguments
    ///
    /// - `usize` - Byte offset relative to the TIFF header.
    /// - `usize` - Current subdirectory depth.
    /// - `&mut BTreeMap<u16, String>` - First valid value per recognized tag.
    /// - `&mut Option<TiffGeometry>` - Largest `(width, height, bit_depth)` discovered across IFDs.
    /// - `&mut Vec<usize>` - Visited offsets for cycle and count limits.
    /// - `Option<(&mut GpsCoordinates, &mut Vec<u8>)>` - Optional extended GPS/IPTC sinks.
    pub(super) fn read_ifd(
        &self,
        offset: usize,
        depth: usize,
        values: &mut BTreeMap<u16, String>,
        best_geom: &mut Option<TiffGeometry>,
        visited: &mut Vec<usize>,
        mut extended: Option<(&mut GpsCoordinates, &mut Vec<u8>)>,
    ) {
        if depth > META_MAX_DEPTH || visited.len() >= META_MAX_IFDS || visited.contains(&offset) {
            return;
        }
        visited.push(offset);
        let count: usize = match self.u16(offset) {
            Some(value) if value <= META_MAX_ENTRIES => value as usize,
            _ => return,
        };
        let table_end: usize = match offset.checked_add(2 + count * 12) {
            Some(value) => value,
            None => return,
        };
        if table_end
            .checked_add(4)
            .is_none_or(|value: usize| value > self.get_bytes().len())
        {
            return;
        }
        let is_extended: bool = extended.is_some();
        let mut ifd_w: Option<u32> = None;
        let mut ifd_h: Option<u32> = None;
        let mut ifd_bits: Option<u32> = None;
        for index in 0..count {
            let entry: usize = offset + 2 + index * 12;
            let tag: u16 = match self.u16(entry) {
                Some(value) => value,
                None => continue,
            };
            let field_type: u16 = match self.u16(entry + 2) {
                Some(value) => value,
                None => continue,
            };
            let items: u32 = match self.u32(entry + 4) {
                Some(value) => value,
                None => continue,
            };
            if tag == TAG_IMAGE_WIDTH && items == 1 {
                ifd_w = self.first_u32(entry, field_type, items);
                continue;
            }
            if tag == TAG_IMAGE_LENGTH && items == 1 {
                ifd_h = self.first_u32(entry, field_type, items);
                continue;
            }
            if tag == TAG_BITS_PER_SAMPLE {
                ifd_bits = self.first_u32(entry, field_type, items);
                continue;
            }
            if tag == TAG_IPTC_NAA {
                if let Some((_, iptc_sink)) = extended.as_mut()
                    && iptc_sink.is_empty()
                    && let Some(raw_iptc) = self.read_iptc_tag(entry, field_type, items)
                {
                    iptc_sink.extend_from_slice(raw_iptc);
                }
                continue;
            }
            if tag == TAG_GPS {
                if let Some((gps_sink, _)) = extended.as_mut() {
                    let offsets: Vec<usize> = self.child_ifd_offsets(entry, field_type, items);
                    for pointer in offsets {
                        self.read_gps_ifd(pointer, gps_sink);
                    }
                }
                continue;
            }
            if matches!(tag, TAG_EXIF | TAG_SUBIFD) {
                continue;
            }
            if !values.contains_key(&tag)
                && let Some(value) = self.field(entry, tag, field_type, items, is_extended)
            {
                values.insert(tag, value);
            }
        }
        if let (Some(w), Some(h)) = (ifd_w, ifd_h)
            && w > 0
            && h > 0
        {
            let bits: u32 = ifd_bits.unwrap_or(0);
            let area: u64 = u64::from(w) * u64::from(h);
            let replace: bool = match *best_geom {
                None => true,
                Some((pw, ph, pb)) => {
                    let prev_area: u64 = u64::from(pw) * u64::from(ph);
                    area > prev_area || (area == prev_area && bits > pb)
                }
            };
            if replace {
                *best_geom = Some((w, h, bits));
            }
        }
        for child_tag in [TAG_EXIF, TAG_SUBIFD] {
            for index in 0..count {
                let entry: usize = offset + 2 + index * 12;
                let tag: u16 = match self.u16(entry) {
                    Some(value) => value,
                    None => continue,
                };
                let field_type: u16 = match self.u16(entry + 2) {
                    Some(value) => value,
                    None => continue,
                };
                let items: u32 = match self.u32(entry + 4) {
                    Some(value) => value,
                    None => continue,
                };
                if tag == child_tag {
                    let offsets: Vec<usize> = self.child_ifd_offsets(entry, field_type, items);
                    for pointer in offsets {
                        let sub_ext: Option<(&mut GpsCoordinates, &mut Vec<u8>)> = extended
                            .as_mut()
                            .map(|(g, i): &mut (&mut GpsCoordinates, &mut Vec<u8>)| {
                                (&mut **g, &mut **i)
                            });
                        self.read_ifd(pointer, depth + 1, values, best_geom, visited, sub_ext);
                    }
                }
            }
        }
        if let Some(next) = self.u32(table_end)
            && next >= 8
        {
            self.read_ifd(next as usize, depth, values, best_geom, visited, extended);
        }
    }
}
