use super::*;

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
    /// Resolve and format a single permitted camera field, never a raw byte dump.
    ///
    /// # Arguments
    ///
    /// - `usize` - Validated entry address.
    /// - `u16` - EXIF tag.
    /// - `u16` - Declared storage type.
    /// - `u32` - Number of stored components.
    ///
    /// # Returns
    ///
    /// - `Option<String>` - Sanitized text or a measured value with units.
    fn field(&self, entry: usize, tag: u16, kind: u16, count: u32) -> Option<String> {
        let slot: usize = entry + 8;
        match tag {
            key if kind == TYPE_ASCII
                && [
                    TAG_MAKE,
                    TAG_MODEL,
                    TAG_LENS_MODEL,
                    TAG_DATETIME,
                    TAG_DATETIME_ORIGINAL,
                    TAG_OFFSET,
                ]
                .contains(&key) =>
            {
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
    /// Resolve single or multi-entry child IFD offsets (EXIF or SubIFDs).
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
    /// Traverse bounded directories once, preferring local fields, EXIF, then SubIFDs.
    ///
    /// # Arguments
    ///
    /// - `usize` - Byte offset relative to the TIFF header.
    /// - `usize` - Current subdirectory depth.
    /// - `&mut BTreeMap<u16, String>` - First valid value per recognized tag.
    /// - `&mut Option<(u32, u32, u32)>` - Largest `(width, height, bit_depth)` discovered across IFDs.
    /// - `&mut Vec<usize>` - Visited offsets for cycle and count limits.
    pub(super) fn read_ifd(
        &self,
        offset: usize,
        depth: usize,
        values: &mut BTreeMap<u16, String>,
        best_geom: &mut Option<(u32, u32, u32)>,
        visited: &mut Vec<usize>,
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
            if matches!(tag, TAG_EXIF | TAG_SUBIFD) || tag == TAG_GPS {
                continue;
            }
            if !values.contains_key(&tag)
                && let Some(value) = self.field(entry, tag, field_type, items)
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
                        self.read_ifd(pointer, depth + 1, values, best_geom, visited);
                    }
                }
            }
        }
        if let Some(next) = self.u32(table_end)
            && next >= 8
        {
            self.read_ifd(next as usize, depth, values, best_geom, visited);
        }
    }
}
