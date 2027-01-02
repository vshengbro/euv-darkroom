use super::*;

/// Read a big-endian `u16` from ISOBMFF bytes at `off`.
///
/// # Arguments
/// - `&[u8]` - Source bytes.
/// - `usize` - Byte offset.
///
/// # Returns
/// `Option<u16>` - Decoded 16-bit integer when within bounds.
fn iso_u16(bytes: &[u8], off: usize) -> Option<u16> {
    let raw: [u8; 2] = bytes.get(off..off.checked_add(2)?)?.try_into().ok()?;
    Some(u16::from_be_bytes(raw))
}

/// Read a big-endian `u32` from ISOBMFF bytes at `off`.
///
/// # Arguments
/// - `&[u8]` - Source bytes.
/// - `usize` - Byte offset.
///
/// # Returns
/// `Option<u32>` - Decoded 32-bit integer when within bounds.
fn iso_u32(bytes: &[u8], off: usize) -> Option<u32> {
    let raw: [u8; 4] = bytes.get(off..off.checked_add(4)?)?.try_into().ok()?;
    Some(u32::from_be_bytes(raw))
}

/// Read a big-endian `u64` from ISOBMFF bytes at `off`.
///
/// # Arguments
/// - `&[u8]` - Source bytes.
/// - `usize` - Byte offset.
///
/// # Returns
/// `Option<u64>` - Decoded 64-bit integer when within bounds.
fn iso_u64(bytes: &[u8], off: usize) -> Option<u64> {
    let raw: [u8; 8] = bytes.get(off..off.checked_add(8)?)?.try_into().ok()?;
    Some(u64::from_be_bytes(raw))
}

/// Read a variable-width (`0`, `4`, or `8` bytes) big-endian unsigned integer from `iloc`.
///
/// # Arguments
/// - `&[u8]` - Source slice.
/// - `&mut usize` - Cursor advanced by `width` bytes on success.
/// - `u8` - Field byte width (`0`, `4`, or `8`).
///
/// # Returns
/// `Option<u64>` - Decoded integer or `None` on invalid width or truncation.
fn read_iloc_var(bytes: &[u8], pos: &mut usize, width: u8) -> Option<u64> {
    match width {
        0 => Some(0),
        4 => {
            let v: u64 = u64::from(iso_u32(bytes, *pos)?);
            *pos = pos.checked_add(4)?;
            Some(v)
        }
        8 => {
            let v: u64 = iso_u64(bytes, *pos)?;
            *pos = pos.checked_add(8)?;
            Some(v)
        }
        _ => None,
    }
}

/// Parse one ISOBMFF box header starting at `pos` inside `slice`.
///
/// # Arguments
/// - `&'a [u8]` - Parent box byte slice.
/// - `usize` - Offset of the child box within `slice`.
///
/// # Returns
/// `Option<IsoBox<'a>>` - `(box_type, payload, next_pos)` or `None` on malformed header.
fn next_iso_box<'a>(slice: &'a [u8], pos: usize) -> Option<IsoBox<'a>> {
    if pos.checked_add(8)? > slice.len() {
        return None;
    }
    let size32: u32 = iso_u32(slice, pos)?;
    let kind: [u8; 4] = slice[pos + 4..pos + 8].try_into().ok()?;
    let (header_len, total_len): (usize, usize) = if size32 == 0 {
        (8, slice.len() - pos)
    } else if size32 == 1 {
        let size64: u64 = iso_u64(slice, pos + 8)?;
        let len: usize = usize::try_from(size64).ok()?;
        if len < 16 {
            return None;
        }
        (16, len)
    } else {
        let len: usize = size32 as usize;
        if len < 8 {
            return None;
        }
        (8, len)
    };
    let end: usize = pos.checked_add(total_len)?;
    if end > slice.len() {
        return None;
    }
    let payload_start: usize = pos.checked_add(header_len)?;
    Some((kind, &slice[payload_start..end], end))
}

/// Check whether `bytes` begins with an AVIF/HEIF/HEIC ISOBMFF `ftyp` box.
///
/// # Arguments
/// - `&[u8]` - Encoded file bytes.
///
/// # Returns
/// `bool` - True when the file starts with an `ftyp` box declaring an AVIF/HEIF/HEIC brand.
pub(crate) fn is_isobmff_image(bytes: &[u8]) -> bool {
    let Some((kind, payload, _)) = next_iso_box(bytes, 0) else {
        return false;
    };
    if &kind != ISOBMFF_BOX_FTYP || payload.len() < 8 {
        return false;
    }
    let major: String = String::from_utf8_lossy(&payload[0..4]).to_string();
    let known: [&str; 7] = [
        ISOBMFF_BRAND_AVIF,
        ISOBMFF_BRAND_AVIS,
        ISOBMFF_BRAND_HEIC,
        ISOBMFF_BRAND_HEIX,
        ISOBMFF_BRAND_HEIF,
        ISOBMFF_BRAND_MIF1,
        ISOBMFF_BRAND_MSF1,
    ];
    if known.contains(&major.as_str()) {
        return true;
    }
    for chunk in payload[8..].as_chunks::<4>().0.iter().take(64) {
        let brand: String = String::from_utf8_lossy(chunk).to_string();
        if known.contains(&brand.as_str()) {
            return true;
        }
    }
    false
}

/// Parse an `iinf` box to identify `Exif` and XMP `mime` item IDs.
///
/// # Arguments
/// - `&[u8]` - Full-box payload of `iinf`.
/// - `&mut Option<u32>` - Populated with the `Exif` item ID when found.
/// - `&mut Option<u32>` - Populated with the XMP `mime` item ID when found.
///
/// # Returns
/// `()` - Updates item IDs in place.
fn parse_iinf_box(payload: &[u8], exif_id: &mut Option<u32>, xmp_id: &mut Option<u32>) {
    if payload.len() < 6 {
        return;
    }
    let version: u8 = payload[0];
    let (count, mut pos): (usize, usize) = if version == 0 {
        let Some(c) = iso_u16(payload, 4) else {
            return;
        };
        (usize::from(c), 6)
    } else {
        let Some(c) = iso_u32(payload, 4) else {
            return;
        };
        (c as usize, 8)
    };
    let limit: usize = count.min(ISOBMFF_MAX_ITEMS);
    let mut seen: usize = 0;
    while pos < payload.len() && seen < limit {
        let Some((kind, body, next)) = next_iso_box(payload, pos) else {
            break;
        };
        pos = next;
        seen += 1;
        if &kind != ISOBMFF_BOX_INFE || body.len() < 12 {
            continue;
        }
        let iv: u8 = body[0];
        let (item_id, type_off): (u32, usize) = if iv == 2 {
            let Some(id16) = iso_u16(body, 4) else {
                continue;
            };
            (u32::from(id16), 8)
        } else if iv >= 3 && body.len() >= 14 {
            let Some(id32) = iso_u32(body, 4) else {
                continue;
            };
            (id32, 10)
        } else {
            continue;
        };
        let Some(item_type) = body.get(type_off..type_off + 4) else {
            continue;
        };
        if item_type == ISOBMFF_ITEM_EXIF && exif_id.is_none() {
            *exif_id = Some(item_id);
        } else if item_type == ISOBMFF_ITEM_MIME && xmp_id.is_none() {
            let rest_str: String = String::from_utf8_lossy(&body[type_off + 4..]).to_string();
            let lower: String = rest_str.to_ascii_lowercase();
            if lower.contains(ISOBMFF_MIME_RDF) || lower.contains(ISOBMFF_XMP_MARKER) {
                *xmp_id = Some(item_id);
            }
        }
    }
}

/// Parse an `iloc` box into a map of item IDs to extent lists.
///
/// # Arguments
/// - `&[u8]` - Full-box payload of `iloc`.
///
/// # Returns
/// `BTreeMap<u32, ItemLocEntry>` - Decoded item location extents.
fn parse_iloc_box(payload: &[u8]) -> BTreeMap<u32, ItemLocEntry> {
    let mut locs: BTreeMap<u32, ItemLocEntry> = BTreeMap::new();
    if payload.len() < 8 {
        return locs;
    }
    let version: u8 = payload[0];
    let offset_size: u8 = payload[4] >> 4;
    let length_size: u8 = payload[4] & 0x0F;
    let base_offset_size: u8 = payload[5] >> 4;
    let index_size: u8 = if version == 1 || version == 2 {
        payload[5] & 0x0F
    } else {
        0
    };
    let valid_sizes: [u8; 3] = [0, 4, 8];
    if !valid_sizes.contains(&offset_size)
        || !valid_sizes.contains(&length_size)
        || !valid_sizes.contains(&base_offset_size)
        || !valid_sizes.contains(&index_size)
    {
        return locs;
    }
    let mut pos: usize = 6;
    let item_count: usize = if version < 2 {
        let Some(c) = iso_u16(payload, pos) else {
            return locs;
        };
        pos += 2;
        usize::from(c)
    } else {
        let Some(c) = iso_u32(payload, pos) else {
            return locs;
        };
        pos += 4;
        c as usize
    };
    for _ in 0..item_count.min(ISOBMFF_MAX_ITEMS) {
        let item_id: u32 = if version < 2 {
            let Some(v) = iso_u16(payload, pos) else {
                break;
            };
            pos += 2;
            u32::from(v)
        } else {
            let Some(v) = iso_u32(payload, pos) else {
                break;
            };
            pos += 4;
            v
        };
        let mut method: u8 = 0;
        if version == 1 || version == 2 {
            let Some(cm) = iso_u16(payload, pos) else {
                break;
            };
            pos += 2;
            method = (cm & 0x0F) as u8;
        }
        if pos.checked_add(2).is_none_or(|e: usize| e > payload.len()) {
            break;
        }
        pos += 2;
        let Some(base_off) = read_iloc_var(payload, &mut pos, base_offset_size) else {
            break;
        };
        let Some(ext_count) = iso_u16(payload, pos) else {
            break;
        };
        pos += 2;
        let mut extents: Vec<(u64, u64)> = Vec::new();
        for _ in 0..usize::from(ext_count).min(64) {
            if read_iloc_var(payload, &mut pos, index_size).is_none() {
                break;
            }
            let Some(ext_off) = read_iloc_var(payload, &mut pos, offset_size) else {
                break;
            };
            let Some(ext_len) = read_iloc_var(payload, &mut pos, length_size) else {
                break;
            };
            if let Some(abs_off) = base_off.checked_add(ext_off) {
                extents.push((abs_off, ext_len));
            }
        }
        let _: Option<ItemLocEntry> = locs.insert(item_id, (method, extents));
    }
    locs
}

/// Read an item's concatenated payload bytes from file offsets or an `idat` box.
///
/// # Arguments
/// - `&[u8]` - Complete ISOBMFF file bytes.
/// - `Option<&[u8]>` - Optional `idat` box payload slice.
/// - `&ItemLocEntry` - Location entry `(construction_method, extents)`.
///
/// # Returns
/// `Option<Vec<u8>>` - Bounded item payload bytes when valid.
fn read_iloc_item(file: &[u8], idat: Option<&[u8]>, entry: &ItemLocEntry) -> Option<Vec<u8>> {
    let base_slice: &[u8] = match entry.0 {
        0 => file,
        1 => idat?,
        _ => return None,
    };
    let mut out: Vec<u8> = Vec::new();
    for &(off, len) in &entry.1 {
        let off_u: usize = usize::try_from(off).ok()?;
        let len_u: usize = usize::try_from(len).ok()?;
        if out.len().checked_add(len_u)? > ISOBMFF_MAX_META_PAYLOAD {
            return None;
        }
        let end: usize = off_u.checked_add(len_u)?;
        let chunk: &[u8] = base_slice.get(off_u..end)?;
        out.extend_from_slice(chunk);
    }
    if out.is_empty() { None } else { Some(out) }
}

/// Parse an `ipma` box returning the 1-based `ipco` property indices for `primary_id`.
///
/// # Arguments
/// - `&[u8]` - Full-box payload of `ipma`.
/// - `u32` - Primary item identifier from `pitm`.
///
/// # Returns
/// `Vec<usize>` - 1-based `ipco` indices associated with `primary_id`.
fn parse_ipma_for_item(payload: &[u8], primary_id: u32) -> Vec<usize> {
    let mut props: Vec<usize> = Vec::new();
    if payload.len() < 8 {
        return props;
    }
    let version: u8 = payload[0];
    let wide_index: bool = (payload[3] & 1) != 0;
    let Some(entry_count) = iso_u32(payload, 4) else {
        return props;
    };
    let mut pos: usize = 8;
    for _ in 0..(entry_count as usize).min(ISOBMFF_MAX_ITEMS) {
        let item_id: u32 = if version < 1 {
            let Some(v) = iso_u16(payload, pos) else {
                break;
            };
            pos += 2;
            u32::from(v)
        } else {
            let Some(v) = iso_u32(payload, pos) else {
                break;
            };
            pos += 4;
            v
        };
        let Some(&assoc_count) = payload.get(pos) else {
            break;
        };
        pos += 1;
        for _ in 0..usize::from(assoc_count) {
            let idx: usize = if wide_index {
                let Some(v) = iso_u16(payload, pos) else {
                    return props;
                };
                pos += 2;
                usize::from(v & 0x7FFF)
            } else {
                let Some(&v) = payload.get(pos) else {
                    return props;
                };
                pos += 1;
                usize::from(v & 0x7F)
            };
            if item_id == primary_id && idx > 0 {
                props.push(idx);
            }
        }
    }
    props
}

/// Apply one `ipco` property box (`ispe`, `pixi`, `colr`, or `irot`) to `info` and `icc_out`.
///
/// # Arguments
/// - `[u8; 4]` - Four-byte property box type.
/// - `&[u8]` - Property box payload.
/// - `&mut IsobmffInfo` - Target metadata struct.
/// - `&mut Option<Vec<u8>>` - Target ICC profile output.
/// - `bool` - True when selecting by largest `ispe` fallback instead of explicit `ipma`.
///
/// # Returns
/// `()` - Updates `info` and `icc_out` in place.
fn apply_ipco_property(
    kind: [u8; 4],
    payload: &[u8],
    info: &mut IsobmffInfo,
    icc_out: &mut Option<Vec<u8>>,
    largest_ispe_only: bool,
) {
    if &kind == ISOBMFF_BOX_ISPE && payload.len() >= 12 {
        if let (Some(w), Some(h)) = (iso_u32(payload, 4), iso_u32(payload, 8)) {
            let cur_area: u64 = u64::from(info.get_width()) * u64::from(info.get_height());
            let new_area: u64 = u64::from(w) * u64::from(h);
            if !largest_ispe_only || new_area >= cur_area {
                info.set_width(w);
                info.set_height(h);
            }
        }
    } else if &kind == ISOBMFF_BOX_PIXI && payload.len() >= 5 {
        let ch: usize = usize::from(payload[4]).min(16);
        if let Some(bits) = payload.get(5..5 + ch) {
            info.set_bits_per_channel(bits.to_vec());
        }
    } else if &kind == ISOBMFF_BOX_COLR && payload.len() >= 4 {
        let ctype: &[u8] = &payload[0..4];
        info.set_color_type(String::from_utf8_lossy(ctype).to_string());
        if ctype == ISOBMFF_COLR_NCLX && payload.len() >= 11 {
            if let (Some(p), Some(t), Some(m)) = (
                iso_u16(payload, 4),
                iso_u16(payload, 6),
                iso_u16(payload, 8),
            ) {
                info.set_color_primaries(p);
                info.set_transfer_characteristics(t);
                info.set_matrix_coefficients(m);
                info.set_full_range((payload[10] & 0x80) != 0);
            }
        } else if (ctype == ISOBMFF_COLR_RICC || ctype == ISOBMFF_COLR_PROF)
            && payload.len() > 4
            && payload.len() <= ISOBMFF_MAX_META_PAYLOAD
        {
            let profile: Vec<u8> = payload[4..].to_vec();
            info.set_has_icc_profile(true);
            info.set_icc_profile_bytes(profile.len());
            *icc_out = Some(profile);
        }
    } else if &kind == ISOBMFF_BOX_IROT && !payload.is_empty() {
        let angle: u16 = u16::from(payload[0] & 0x03) * 90;
        info.set_rotation_ccw_deg(angle);
    }
}

/// Inspect an AVIF, HEIC, or HEIF ISOBMFF container returning metadata and optional ICC/EXIF/XMP payloads.
///
/// # Arguments
/// - `&[u8]` - Complete ISOBMFF file bytes.
///
/// # Returns
/// `Result<IsobmffDetailed, String>` - Structured info plus optional ICC, EXIF TIFF, and XMP data.
pub(crate) fn inspect_isobmff_detailed(bytes: &[u8]) -> Result<IsobmffDetailed, String> {
    if bytes.len() < 16 || bytes.len() > MAX_INPUT_BYTES {
        return Err(ISOBMFF_ERROR_INVALID.to_string());
    }
    let mut info: IsobmffInfo = IsobmffInfo::default();
    let mut saw_ftyp: bool = false;
    let mut primary_id: Option<u32> = None;
    let mut exif_id: Option<u32> = None;
    let mut xmp_id: Option<u32> = None;
    let mut ilocs: BTreeMap<u32, ItemLocEntry> = BTreeMap::new();
    let mut idat_slice: Option<&[u8]> = None;
    let mut ipco_props: Vec<([u8; 4], &[u8])> = Vec::new();
    let mut ipma_slices: Vec<&[u8]> = Vec::new();
    let mut pos: usize = 0;
    let mut boxes_seen: usize = 0;
    while pos < bytes.len() && boxes_seen < ISOBMFF_MAX_BOXES {
        let Some((kind, payload, next)) = next_iso_box(bytes, pos) else {
            if !saw_ftyp {
                return Err(ISOBMFF_ERROR_INVALID.to_string());
            }
            break;
        };
        pos = next;
        boxes_seen += 1;
        if &kind == ISOBMFF_BOX_FTYP {
            if payload.len() < 8 {
                return Err(ISOBMFF_ERROR_INVALID.to_string());
            }
            saw_ftyp = true;
            info.set_major_brand(String::from_utf8_lossy(&payload[0..4]).to_string());
            let mut compat: Vec<String> = Vec::new();
            for chunk in payload[8..].as_chunks::<4>().0.iter().take(64) {
                compat.push(String::from_utf8_lossy(chunk).to_string());
            }
            info.set_compatible_brands(compat);
        } else if &kind == ISOBMFF_BOX_META && payload.len() >= 4 {
            let mut mpos: usize = 4;
            let mut mboxes: usize = 0;
            while mpos < payload.len() && mboxes < ISOBMFF_MAX_BOXES {
                let Some((mkind, mpayload, mnext)) = next_iso_box(payload, mpos) else {
                    break;
                };
                mpos = mnext;
                mboxes += 1;
                if &mkind == ISOBMFF_BOX_PITM && mpayload.len() >= 6 {
                    primary_id = if mpayload[0] == 0 {
                        iso_u16(mpayload, 4).map(u32::from)
                    } else {
                        iso_u32(mpayload, 4)
                    };
                } else if &mkind == ISOBMFF_BOX_IINF {
                    parse_iinf_box(mpayload, &mut exif_id, &mut xmp_id);
                } else if &mkind == ISOBMFF_BOX_ILOC {
                    ilocs = parse_iloc_box(mpayload);
                } else if &mkind == ISOBMFF_BOX_IDAT {
                    idat_slice = Some(mpayload);
                } else if &mkind == ISOBMFF_BOX_IPRP {
                    let mut ppos: usize = 0;
                    while ppos < mpayload.len() {
                        let Some((pkind, ppayload, pnext)) = next_iso_box(mpayload, ppos) else {
                            break;
                        };
                        ppos = pnext;
                        if &pkind == ISOBMFF_BOX_IPCO {
                            let mut cpos: usize = 0;
                            while cpos < ppayload.len() && ipco_props.len() < ISOBMFF_MAX_ITEMS {
                                let Some((ckind, cpayload, cnext)) = next_iso_box(ppayload, cpos)
                                else {
                                    break;
                                };
                                cpos = cnext;
                                ipco_props.push((ckind, cpayload));
                            }
                        } else if &pkind == ISOBMFF_BOX_IPMA {
                            ipma_slices.push(ppayload);
                        }
                    }
                }
            }
        }
    }
    if !saw_ftyp {
        return Err(ISOBMFF_ERROR_INVALID.to_string());
    }
    let mut primary_prop_indices: Vec<usize> = Vec::new();
    if let Some(pid) = primary_id {
        for slice in ipma_slices {
            primary_prop_indices.extend(parse_ipma_for_item(slice, pid));
        }
    }
    let mut icc_out: Option<Vec<u8>> = None;
    if !primary_prop_indices.is_empty() {
        for idx_1based in primary_prop_indices {
            if let Some(&(kind, payload)) = ipco_props.get(idx_1based - 1) {
                apply_ipco_property(kind, payload, &mut info, &mut icc_out, false);
            }
        }
    } else {
        for &(kind, payload) in &ipco_props {
            apply_ipco_property(kind, payload, &mut info, &mut icc_out, true);
        }
    }
    let mut exif_tiff_out: Option<Vec<u8>> = None;
    if let Some(eid) = exif_id
        && let Some(loc) = ilocs.get(&eid)
        && let Some(raw_exif) = read_iloc_item(bytes, idat_slice, loc)
        && raw_exif.len() >= 12
        && let Some(prefix_len) = iso_u32(&raw_exif, 0)
        && let Some(tiff_start) = 4_usize.checked_add(prefix_len as usize)
        && let Some(tiff_slice) = raw_exif.get(tiff_start..)
        && (tiff_slice.starts_with(TIFF_LITTLE) || tiff_slice.starts_with(TIFF_BIG))
    {
        info.set_has_exif(true);
        let parsed: MediaMetadata = inspect_file_metadata(tiff_slice, EXT_TIFF);
        info.set_exif_camera(parsed.get_camera().clone());
        info.set_exif_orientation(parsed.get_orientation());
        exif_tiff_out = Some(tiff_slice.to_vec());
    }
    let mut xmp_out: Option<String> = None;
    if let Some(xid) = xmp_id
        && let Some(loc) = ilocs.get(&xid)
        && let Some(raw_xmp) = read_iloc_item(bytes, idat_slice, loc)
        && let Ok(text) = String::from_utf8(raw_xmp)
    {
        info.set_has_xmp(true);
        xmp_out = Some(text);
    }
    Ok((info, icc_out, exif_tiff_out, xmp_out))
}

/// Inspect an AVIF, HEIC, or HEIF ISOBMFF container returning structured metadata.
///
/// # Arguments
/// - `&[u8]` - Complete ISOBMFF file bytes.
///
/// # Returns
/// `Result<IsobmffInfo, String>` - Parsed ISOBMFF info or a validation error.
pub(crate) fn inspect_isobmff_bytes(bytes: &[u8]) -> Result<IsobmffInfo, String> {
    inspect_isobmff_detailed(bytes).map(|(info, _, _, _): IsobmffDetailed| info)
}
