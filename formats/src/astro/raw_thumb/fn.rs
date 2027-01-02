use super::*;

/// Read an endian-aware `u16` from TIFF/RAW bytes at `offset`.
///
/// # Arguments
/// - `&[u8]` - Source byte slice.
/// - `usize` - Byte offset.
/// - `bool` - True for little-endian (`II`), false for big-endian (`MM`).
///
/// # Returns
/// `Option<u16>` - Decoded 16-bit integer when within bounds.
fn thumb_u16(bytes: &[u8], offset: usize, little: bool) -> Option<u16> {
    let raw: [u8; 2] = bytes.get(offset..offset.checked_add(2)?)?.try_into().ok()?;
    Some(if little {
        u16::from_le_bytes(raw)
    } else {
        u16::from_be_bytes(raw)
    })
}

/// Read an endian-aware `u32` from TIFF/RAW bytes at `offset`.
///
/// # Arguments
/// - `&[u8]` - Source byte slice.
/// - `usize` - Byte offset.
/// - `bool` - True for little-endian (`II`), false for big-endian (`MM`).
///
/// # Returns
/// `Option<u32>` - Decoded 32-bit integer when within bounds.
fn thumb_u32(bytes: &[u8], offset: usize, little: bool) -> Option<u32> {
    let raw: [u8; 4] = bytes.get(offset..offset.checked_add(4)?)?.try_into().ok()?;
    Some(if little {
        u32::from_le_bytes(raw)
    } else {
        u32::from_be_bytes(raw)
    })
}

/// Parse a baseline/progressive JPEG header returning `(width, height)` while rejecting Lossless SOF3.
///
/// # Arguments
/// - `&[u8]` - Candidate JPEG slice.
///
/// # Returns
/// `Option<(u32, u32)>` - Valid non-lossless JPEG dimensions when the stream starts with SOI and has SOF0/SOF1/SOF2.
fn parse_preview_jpeg_dims(jpeg: &[u8]) -> Option<(u32, u32)> {
    if jpeg.len() < THUMB_MIN_JPEG_BYTES || !jpeg.starts_with(THUMB_JPEG_SOI) {
        return None;
    }
    let mut pos: usize = 2;
    let mut steps: usize = 0;
    while pos + 1 < jpeg.len() && steps < 128 {
        steps += 1;
        if jpeg[pos] != 0xFF {
            return None;
        }
        while pos < jpeg.len() && jpeg[pos] == 0xFF {
            pos += 1;
        }
        if pos >= jpeg.len() {
            return None;
        }
        let marker: u8 = jpeg[pos];
        pos += 1;
        if marker == 0xD9 || marker == 0xDA {
            return None;
        }
        if marker == 0x00 || marker == 0x01 {
            continue;
        }
        if (0xD0..=0xD7).contains(&marker) {
            continue;
        }
        let seg_len: usize = usize::from(thumb_u16(jpeg, pos, false)?);
        if seg_len < 2 || pos.checked_add(seg_len)? > jpeg.len() {
            return None;
        }
        if marker == 0xC3 || marker == 0xC7 {
            return None;
        }
        if [0xC0, 0xC1, 0xC2].contains(&marker) {
            let h: u32 = u32::from(thumb_u16(jpeg, pos + 3, false)?);
            let w: u32 = u32::from(thumb_u16(jpeg, pos + 5, false)?);
            if w > 0 && h > 0 {
                return Some((w, h));
            }
            return None;
        }
        pos += seg_len;
    }
    None
}

/// Read an inline or indirect unsigned integer scalar from one 12-byte TIFF IFD entry.
///
/// # Arguments
/// - `&[u8]` - Base TIFF buffer.
/// - `usize` - Byte offset of the 12-byte IFD entry.
/// - `u16` - TIFF field type.
/// - `u32` - Item count.
/// - `bool` - True for little-endian TIFF.
///
/// # Returns
/// `Option<u32>` - First integer value when readable.
fn read_entry_u32(bytes: &[u8], entry: usize, ftype: u16, count: u32, little: bool) -> Option<u32> {
    if count == 0 {
        return None;
    }
    match ftype {
        3 => {
            if count <= 2 {
                Some(u32::from(thumb_u16(bytes, entry + 8, little)?))
            } else {
                let off: usize = thumb_u32(bytes, entry + 8, little)? as usize;
                Some(u32::from(thumb_u16(bytes, off, little)?))
            }
        }
        4 | 13 => {
            if count == 1 {
                thumb_u32(bytes, entry + 8, little)
            } else {
                let off: usize = thumb_u32(bytes, entry + 8, little)? as usize;
                thumb_u32(bytes, off, little)
            }
        }
        _ => None,
    }
}

/// Read a bounded list of `u32` child IFD offsets from one 12-byte TIFF entry.
///
/// # Arguments
/// - `&[u8]` - Base TIFF buffer.
/// - `usize` - Byte offset of the 12-byte IFD entry.
/// - `u16` - TIFF field type.
/// - `u32` - Entry count.
/// - `bool` - True for little-endian TIFF.
///
/// # Returns
/// `Vec<usize>` - Decoded child IFD offsets (up to 16).
fn read_ifd_offset_list(
    bytes: &[u8],
    entry: usize,
    ftype: u16,
    count: u32,
    little: bool,
) -> Vec<usize> {
    if ftype != 4 && ftype != 13 {
        return Vec::new();
    }
    if count == 0 {
        return Vec::new();
    }
    if count == 1 {
        return thumb_u32(bytes, entry + 8, little)
            .map(|v: u32| vec![v as usize])
            .unwrap_or_default();
    }
    let Some(base) = thumb_u32(bytes, entry + 8, little).map(|v: u32| v as usize) else {
        return Vec::new();
    };
    let limit: usize = (count as usize).min(16);
    let mut out: Vec<usize> = Vec::with_capacity(limit);
    for idx in 0..limit {
        let Some(pos) = base.checked_add(idx * 4) else {
            break;
        };
        let Some(val) = thumb_u32(bytes, pos, little) else {
            break;
        };
        out.push(val as usize);
    }
    out
}

/// Record a validated embedded JPEG slice candidate if within bounds and non-lossless.
///
/// # Arguments
/// - `&[u8]` - Complete RAW file buffer.
/// - `usize` - Candidate byte offset relative to file start.
/// - `usize` - Candidate byte length.
/// - `&mut Vec<ThumbCandidate>` - Output list of `(offset, length, width, height)`.
///
/// # Returns
/// `()` - Appends valid candidates in place.
fn push_jpeg_candidate(
    bytes: &[u8],
    offset: usize,
    length: usize,
    candidates: &mut Vec<ThumbCandidate>,
) {
    if length < THUMB_MIN_JPEG_BYTES {
        return;
    }
    let Some(end) = offset.checked_add(length) else {
        return;
    };
    let Some(slice) = bytes.get(offset..end) else {
        return;
    };
    if let Some((w, h)) = parse_preview_jpeg_dims(slice) {
        candidates.push((offset, length, w, h));
    }
}

/// Walk a TIFF container starting at `base_offset` to collect embedded JPEG previews and root orientation.
///
/// # Arguments
/// - `&[u8]` - Complete file bytes.
/// - `usize` - Byte offset of the TIFF header (`II`/`MM`).
/// - `&mut Vec<ThumbCandidate>` - Collected `(abs_offset, length, width, height)` previews.
/// - `&mut u32` - Captured root EXIF orientation (`1..=8`).
///
/// # Returns
/// `()` - Populates `candidates` and `root_orient`.
fn scan_tiff_for_jpegs(
    bytes: &[u8],
    base_offset: usize,
    candidates: &mut Vec<ThumbCandidate>,
    root_orient: &mut u32,
) {
    let Some(tiff) = bytes.get(base_offset..) else {
        return;
    };
    if tiff.len() < 8 {
        return;
    }
    let little: bool = if &tiff[0..2] == THUMB_TIFF_LE {
        true
    } else if &tiff[0..2] == THUMB_TIFF_BE {
        false
    } else {
        return;
    };
    let Some(magic) = thumb_u16(tiff, 2, little) else {
        return;
    };
    let valid_magic: bool = [42, 0x4F52, 0x0055].contains(&magic);
    if !valid_magic {
        return;
    }
    let Some(first_ifd) = thumb_u32(tiff, 4, little).map(|v: u32| v as usize) else {
        return;
    };
    let mut visited: BTreeSet<usize> = BTreeSet::new();
    let mut queue: Vec<usize> = vec![first_ifd];
    let mut is_root: bool = true;
    while let Some(ifd_off) = queue.pop() {
        if visited.len() >= THUMB_MAX_IFDS {
            break;
        }
        if ifd_off == 0 || !visited.insert(ifd_off) {
            continue;
        }
        let Some(raw_count) = thumb_u16(tiff, ifd_off, little).map(usize::from) else {
            continue;
        };
        let count: usize = raw_count.min(THUMB_MAX_ENTRIES);
        let mut jpeg_off: Option<usize> = None;
        let mut jpeg_len: Option<usize> = None;
        let mut strip_off: Option<usize> = None;
        let mut strip_len: Option<usize> = None;
        let mut compression: Option<u32> = None;
        for idx in 0..count {
            let Some(entry) = ifd_off
                .checked_add(2)
                .and_then(|v: usize| v.checked_add(idx * 12))
            else {
                break;
            };
            if entry.checked_add(12).is_none_or(|e: usize| e > tiff.len()) {
                break;
            }
            let Some(tag) = thumb_u16(tiff, entry, little) else {
                break;
            };
            let Some(ftype) = thumb_u16(tiff, entry + 2, little) else {
                break;
            };
            let Some(items) = thumb_u32(tiff, entry + 4, little) else {
                break;
            };
            match tag {
                THUMB_TAG_ORIENTATION => {
                    if is_root
                        && *root_orient == 1
                        && let Some(val) = read_entry_u32(tiff, entry, ftype, items, little)
                        && (1..=8).contains(&val)
                    {
                        *root_orient = val;
                    }
                }
                THUMB_TAG_JPEG_OFFSET => {
                    jpeg_off =
                        read_entry_u32(tiff, entry, ftype, items, little).map(|v: u32| v as usize);
                }
                THUMB_TAG_JPEG_LENGTH => {
                    jpeg_len =
                        read_entry_u32(tiff, entry, ftype, items, little).map(|v: u32| v as usize);
                }
                THUMB_TAG_COMPRESSION => {
                    compression = read_entry_u32(tiff, entry, ftype, items, little);
                }
                THUMB_TAG_STRIP_OFFSETS if items == 1 => {
                    strip_off =
                        read_entry_u32(tiff, entry, ftype, items, little).map(|v: u32| v as usize);
                }
                THUMB_TAG_STRIP_COUNTS if items == 1 => {
                    strip_len =
                        read_entry_u32(tiff, entry, ftype, items, little).map(|v: u32| v as usize);
                }
                THUMB_TAG_SUBIFD | THUMB_TAG_EXIF_IFD | THUMB_TAG_NIKON_PREVIEW_IFD => {
                    for child in read_ifd_offset_list(tiff, entry, ftype, items, little) {
                        if !visited.contains(&child) {
                            queue.push(child);
                        }
                    }
                }
                THUMB_TAG_MAKERNOTE => {
                    if base_offset == 0
                        && items > 18
                        && let Some(mn_off) =
                            thumb_u32(tiff, entry + 8, little).map(|v: u32| v as usize)
                        && tiff
                            .get(mn_off..mn_off.saturating_add(6))
                            .is_some_and(|hdr: &[u8]| hdr == THUMB_NIKON_HEADER)
                        && let Some(sub_base) = mn_off.checked_add(10)
                    {
                        let mut ignored_orient: u32 = 1;
                        scan_tiff_for_jpegs(bytes, sub_base, candidates, &mut ignored_orient);
                    }
                }
                _ => {}
            }
        }
        is_root = false;
        if let (Some(off), Some(len)) = (jpeg_off, jpeg_len)
            && let Some(abs_off) = base_offset.checked_add(off)
        {
            push_jpeg_candidate(bytes, abs_off, len, candidates);
        }
        if matches!(compression, Some(6 | 7))
            && let (Some(off), Some(len)) = (strip_off, strip_len)
            && let Some(abs_off) = base_offset.checked_add(off)
        {
            push_jpeg_candidate(bytes, abs_off, len, candidates);
        }
        if let Some(next_pos) = ifd_off
            .checked_add(2)
            .and_then(|v: usize| v.checked_add(count * 12))
            && let Some(next_ifd) = thumb_u32(tiff, next_pos, little).map(|v: u32| v as usize)
            && next_ifd != 0
            && !visited.contains(&next_ifd)
        {
            queue.push(next_ifd);
        }
    }
}

/// Collect all valid embedded JPEG preview candidates and the root EXIF orientation from a RAW buffer.
///
/// # Arguments
/// - `&[u8]` - Complete RAW file bytes (NEF, CR2, ARW, DNG, ORF, RW2, PEF, RAF, or TIFF).
///
/// # Returns
/// `Result<(Vec<ThumbCandidate>, u32), String>` - Candidates `(offset, len, w, h)` and root orientation.
fn collect_raw_thumbnails(bytes: &[u8]) -> Result<(Vec<ThumbCandidate>, u32), String> {
    validate_input(bytes)?;
    let mut candidates: Vec<ThumbCandidate> = Vec::new();
    let mut root_orient: u32 = 1;
    if bytes.len() >= 92 && bytes[..15] == *THUMB_RAF_MAGIC {
        let jpeg_off: usize = thumb_u32(bytes, 84, false).unwrap_or(0) as usize;
        let jpeg_len: usize = thumb_u32(bytes, 88, false).unwrap_or(0) as usize;
        push_jpeg_candidate(bytes, jpeg_off, jpeg_len, &mut candidates);
    } else {
        scan_tiff_for_jpegs(bytes, 0, &mut candidates, &mut root_orient);
    }
    if candidates.is_empty() {
        return Err(THUMB_ERROR_MISSING.to_string());
    }
    Ok((candidates, root_orient))
}

/// Return whether an embedded JPEG carries its own APP1 EXIF orientation tag.
///
/// # Arguments
/// - `&[u8]` - Embedded JPEG bytes.
///
/// # Returns
/// `bool` - True when the JPEG already contains an APP1 `Exif\0\0` segment.
fn jpeg_has_exif_segment(jpeg: &[u8]) -> bool {
    let mut pos: usize = 2;
    let mut steps: usize = 0;
    while pos + 4 < jpeg.len() && steps < 32 {
        steps += 1;
        if jpeg[pos] != 0xFF {
            break;
        }
        while pos < jpeg.len() && jpeg[pos] == 0xFF {
            pos += 1;
        }
        if pos >= jpeg.len() {
            break;
        }
        let marker: u8 = jpeg[pos];
        pos += 1;
        if marker == 0xDA || marker == 0xD9 {
            break;
        }
        if marker == 0x00 || marker == 0x01 {
            continue;
        }
        if (0xD0..=0xD7).contains(&marker) {
            continue;
        }
        let Some(seg_len) = thumb_u16(jpeg, pos, false).map(usize::from) else {
            break;
        };
        if seg_len < 2
            || pos
                .checked_add(seg_len)
                .is_none_or(|e: usize| e > jpeg.len())
        {
            break;
        }
        if marker == 0xE1
            && jpeg
                .get(pos + 2..pos + 8)
                .is_some_and(|hdr: &[u8]| hdr == THUMB_EXIF_MAGIC)
        {
            return true;
        }
        pos += seg_len;
    }
    false
}

/// Extract the highest-resolution embedded JPEG preview from a RAW/TIFF/NEF/CR2/ARW/DNG/RAF buffer.
///
/// # Arguments
/// - `&[u8]` - Complete RAW file bytes.
///
/// # Returns
/// `Result<Vec<u8>, String>` - Raw JPEG bytes or an error if no embedded preview exists.
pub(crate) fn extract_raw_thumbnail_bytes(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let (candidates, _): (Vec<ThumbCandidate>, u32) = collect_raw_thumbnails(bytes)?;
    let (off, len, _, _): ThumbCandidate = candidates
        .into_iter()
        .max_by_key(|&(_, len, w, h): &ThumbCandidate| (u64::from(w) * u64::from(h), len))
        .ok_or_else(|| THUMB_ERROR_MISSING.to_string())?;
    Ok(bytes[off..off + len].to_vec())
}

/// Extract and decode the best-fitting embedded RAW preview JPEG to linear RGBA32F with orientation.
///
/// # Arguments
/// - `&[u8]` - Complete RAW file bytes.
/// - `u32` - Minimum preferred long edge in pixels (`0` selects the highest-resolution preview).
///
/// # Returns
/// `Result<Rgba32FImage, String>` - Oriented linear RGBA32F preview image or an error.
pub(crate) fn decode_raw_thumbnail_image(
    bytes: &[u8],
    max_edge: u32,
) -> Result<Rgba32FImage, String> {
    let (candidates, root_orient): (Vec<ThumbCandidate>, u32) = collect_raw_thumbnails(bytes)?;
    let chosen: ThumbCandidate = if max_edge == 0 {
        candidates
            .into_iter()
            .max_by_key(|&(_, len, w, h): &ThumbCandidate| (u64::from(w) * u64::from(h), len))
            .ok_or_else(|| THUMB_ERROR_MISSING.to_string())?
    } else {
        let matching: Option<ThumbCandidate> = candidates
            .iter()
            .copied()
            .filter(|&(_, _, w, h): &ThumbCandidate| w.max(h) >= max_edge)
            .min_by_key(|&(_, len, w, h): &ThumbCandidate| (u64::from(w) * u64::from(h), len));
        match matching {
            Some(c) => c,
            None => candidates
                .into_iter()
                .max_by_key(|&(_, len, w, h): &ThumbCandidate| (u64::from(w) * u64::from(h), len))
                .ok_or_else(|| THUMB_ERROR_MISSING.to_string())?,
        }
    };
    let jpeg: &[u8] = &bytes[chosen.0..chosen.0 + chosen.1];
    let mut frames: Vec<Rgba32FImage> = decode_raster(jpeg, ImageFormat::Jpeg)?;
    let mut image: Rgba32FImage = frames
        .pop()
        .ok_or_else(|| THUMB_ERROR_MISSING.to_string())?;
    if root_orient > 1 && !jpeg_has_exif_segment(jpeg) {
        image = apply_exif_orientation(image, root_orient);
    }
    Ok(image)
}
