use super::*;

/// Convert an sRGB transfer value to linear light.
///
/// # Arguments
/// - `f32` - Encoded sRGB value.
///
/// # Returns
/// `f32` - Linear-light value.
pub(crate) fn srgb_to_linear(value: f32) -> f32 {
    if value <= SRGB_LINEAR_THRESHOLD {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

/// Convert a linear-light value to clamped sRGB.
///
/// # Arguments
/// - `f32` - Linear-light value.
///
/// # Returns
/// `f32` - Encoded sRGB value.
pub(crate) fn linear_to_srgb(value: f32) -> f32 {
    let value: f32 = value.clamp(0.0, 1.0);
    if value <= SRGB_KNEE {
        value * 12.92
    } else {
        1.055 * value.powf(1.0 / 2.4) - 0.055
    }
}

/// Convert an 8-bit sRGB sample to linear light.
///
/// # Arguments
/// - `u8` - Encoded sRGB byte.
///
/// # Returns
/// `f32` - Linear-light sample.
pub(crate) fn srgb_u8_to_linear(value: u8) -> f32 {
    srgb_to_linear(f32::from(value) / 255.0)
}

/// Convert a linear-light sample to an 8-bit sRGB byte.
///
/// # Arguments
/// - `f32` - Linear-light sample.
///
/// # Returns
/// `u8` - Encoded sRGB byte.
pub(crate) fn linear_to_srgb_u8(value: f32) -> u8 {
    (linear_to_srgb(value) * 255.0).round() as u8
}

/// Compute the nonlinear sRGB branch in unrounded output codes.
///
/// # Arguments
/// - `f32` - Positive linear sample.
///
/// # Returns
/// `f64` - Encoded value before quantization.
fn srgb_code(value: f32) -> f64 {
    (1.055 * f64::from(value).powf(1.0 / 2.4) - 0.055) * f64::from(u16::MAX)
}

/// Sample the power curve at 512 equal intervals per binary exponent.
///
/// # Arguments
/// - `usize` - Pixel count; small exports skip the table.
///
/// # Returns
/// `Vec<f64>` - Shared endpoints, including the final endpoint at one.
pub(crate) fn srgb_table(pixels: usize) -> Vec<f64> {
    if pixels < (SRGB_END - SRGB_START) as usize {
        return Vec::new();
    }
    (SRGB_START..=SRGB_END)
        .map(|i: u32| srgb_code(f32::from_bits(i << SRGB_SHIFT)))
        .collect()
}

/// Encode one linear channel without double rounding at a half-code boundary.
/// For p = 1/2.4 the chord error is at most 65535 × 1.055 × p(1−p) / (8 × 512²),
/// below 0.009 codes. Recompute within 0.01 of either rounding edge in f64.
///
/// # Arguments
/// - `f32` - Linear-light sample.
/// - `&[f64]` - Power curve from `srgb_table` or an empty slice.
///
/// # Returns
/// `u16` - Rounded sRGB word.
pub(crate) fn linear_to_srgb_u16(value: f32, table: &[f64]) -> u16 {
    if value <= SRGB_KNEE {
        return quantize_u16(f64::from(value) * 12.92);
    }
    if value >= 1.0 {
        return u16::MAX;
    }
    if !table.is_empty() && value.is_finite() {
        let bits: u32 = value.to_bits();
        let index: usize = ((bits >> SRGB_SHIFT) - SRGB_START) as usize;
        let t: f64 = f64::from(bits & (SRGB_STEP - 1)) / f64::from(SRGB_STEP);
        let code: f64 = table[index] + (table[index + 1] - table[index]) * t + 0.5;
        let rounded: u16 = code as u16;
        if (0.01..0.99).contains(&(code - f64::from(rounded))) {
            return rounded;
        }
    }
    srgb_code(value).round() as u16
}

/// Round one normalized channel only after computing the full 16-bit code.
///
/// # Arguments
/// - `f64` - Normalized encoded color or straight linear alpha.
///
/// # Returns
/// `u16` - Nearest representable code with ties rounded upward.
pub(crate) fn quantize_u16(value: f64) -> u16 {
    (value.clamp(0.0, 1.0) * f64::from(u16::MAX)).round() as u16
}

/// Multiply a 3x3 matrix by a 3-element vector.
///
/// # Arguments
/// - `[[f32; 3]; 3]` - Row-major 3x3 matrix.
/// - `[f32; 3]` - Input 3-element vector.
///
/// # Returns
/// `[f32; 3]` - Transformed vector.
fn icc_mat3_mul(m: [[f32; 3]; 3], v: [f32; 3]) -> [f32; 3] {
    [
        m[0][0] * v[0] + m[0][1] * v[1] + m[0][2] * v[2],
        m[1][0] * v[0] + m[1][1] * v[1] + m[1][2] * v[2],
        m[2][0] * v[0] + m[2][1] * v[1] + m[2][2] * v[2],
    ]
}

/// Multiply two 3x3 row-major matrices.
///
/// # Arguments
/// - `[[f32; 3]; 3]` - Left 3x3 matrix.
/// - `[[f32; 3]; 3]` - Right 3x3 matrix.
///
/// # Returns
/// `[[f32; 3]; 3]` - Product 3x3 matrix.
fn icc_mat3_mul_mat3(a: [[f32; 3]; 3], b: [[f32; 3]; 3]) -> [[f32; 3]; 3] {
    let mut out: [[f32; 3]; 3] = [[0.0; 3]; 3];
    for r in 0..3 {
        for c in 0..3 {
            out[r][c] = a[r][0] * b[0][c] + a[r][1] * b[1][c] + a[r][2] * b[2][c];
        }
    }
    out
}

/// Encode a floating-point value as an ICC s15Fixed16Number big-endian byte array.
///
/// # Arguments
/// - `f32` - Real value to encode.
///
/// # Returns
/// `[u8; 4]` - Big-endian s15Fixed16Number bytes.
fn icc_s15_fixed16(value: f32) -> [u8; 4] {
    ((f64::from(value) * 65536.0).round() as i32).to_be_bytes()
}

/// Decode a big-endian ICC s15Fixed16Number from `bytes` at `offset`.
///
/// # Arguments
/// - `&[u8]` - Profile buffer.
/// - `usize` - Starting byte offset.
///
/// # Returns
/// `Option<f32>` - Decoded floating-point number.
fn read_icc_s15_fixed16(bytes: &[u8], offset: usize) -> Option<f32> {
    let raw: [u8; 4] = bytes.get(offset..offset + 4)?.try_into().ok()?;
    Some((i32::from_be_bytes(raw) as f64 / 65536.0) as f32)
}

/// Build an ICC v2 `XYZ ` tag payload from a CIE XYZ triplet.
///
/// # Arguments
/// - `[f32; 3]` - CIE XYZ values.
///
/// # Returns
/// `Vec<u8>` - 20-byte ICC `XYZ ` tag payload.
fn icc_xyz_tag(xyz: [f32; 3]) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::with_capacity(20);
    out.extend_from_slice(ICC_PCS_XYZ);
    out.extend_from_slice(&[0; 4]);
    for c in xyz {
        out.extend_from_slice(&icc_s15_fixed16(c));
    }
    out
}

/// Build an ICC v2 `desc` tag payload from an ASCII profile description.
///
/// # Arguments
/// - `&str` - Profile description text.
///
/// # Returns
/// `Vec<u8>` - 4-byte-padded ICC `desc` tag payload.
fn icc_desc_tag(text: &str) -> Vec<u8> {
    let ascii: &[u8] = text.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(90 + ascii.len());
    out.extend_from_slice(ICC_TAG_DESC);
    out.extend_from_slice(&[0; 4]);
    out.extend_from_slice(&((ascii.len() + 1) as u32).to_be_bytes());
    out.extend_from_slice(ascii);
    out.push(0);
    out.extend_from_slice(&[0; 8]);
    out.extend_from_slice(&[0; 2]);
    out.push(0);
    out.extend_from_slice(&[0; 67]);
    while !out.len().is_multiple_of(4) {
        out.push(0);
    }
    out
}

/// Build an ICC v2 `text` tag payload from an ASCII string.
///
/// # Arguments
/// - `&str` - ASCII text.
///
/// # Returns
/// `Vec<u8>` - 4-byte-padded ICC `text` tag payload.
fn icc_text_tag(text: &str) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::with_capacity(12 + text.len());
    out.extend_from_slice(ICC_TYPE_TEXT);
    out.extend_from_slice(&[0; 4]);
    out.extend_from_slice(text.as_bytes());
    out.push(0);
    while !out.len().is_multiple_of(4) {
        out.push(0);
    }
    out
}

/// Build a shared 256-entry ICC `curv` tag representing the exact sRGB TRC.
///
/// # Returns
/// `Vec<u8>` - 4-byte-padded ICC `curv` tag payload.
fn icc_srgb_curv_tag() -> Vec<u8> {
    let mut out: Vec<u8> = Vec::with_capacity(12 + ICC_CURV_ENTRIES * 2);
    out.extend_from_slice(ICC_TYPE_CURV);
    out.extend_from_slice(&[0; 4]);
    out.extend_from_slice(&(ICC_CURV_ENTRIES as u32).to_be_bytes());
    let denom: f32 = (ICC_CURV_ENTRIES - 1) as f32;
    for i in 0..ICC_CURV_ENTRIES {
        let lin: f32 = srgb_to_linear(i as f32 / denom);
        let q: u16 = quantize_u16(f64::from(lin));
        out.extend_from_slice(&q.to_be_bytes());
    }
    while !out.len().is_multiple_of(4) {
        out.push(0);
    }
    out
}

/// Generate a spec-compliant ICC v2.4 RGB Matrix-TRC profile for `space` with sRGB transfer curve.
///
/// # Arguments
/// - `WorkingColorSpace` - Target color space primaries.
///
/// # Returns
/// `Vec<u8>` - Complete ICC v2.4 profile bytes suitable for PNG, JPEG, TIFF, and WebP embedding.
pub(crate) fn build_icc_profile(space: WorkingColorSpace) -> Vec<u8> {
    let desc_str: &str = match space {
        WorkingColorSpace::LinearSrgb => ICC_DESC_SRGB,
        WorkingColorSpace::DisplayP3 => ICC_DESC_P3,
        WorkingColorSpace::AdobeRgb => ICC_DESC_ADOBE,
        WorkingColorSpace::AcesCg => ICC_DESC_ACESCG,
        WorkingColorSpace::Rec2020 => ICC_DESC_REC2020,
    };
    let d65_to_d50: [[f32; 3]; 3] = ColorMath::bradford_adaptation_matrix(ICC_D65_XYZ, ICC_D50_XYZ);
    let r_d50: [f32; 3] = icc_mat3_mul(
        d65_to_d50,
        icc_mat3_mul(ICC_SRGB_TO_XYZ, space.to_linear_srgb([1.0, 0.0, 0.0])),
    );
    let g_d50: [f32; 3] = icc_mat3_mul(
        d65_to_d50,
        icc_mat3_mul(ICC_SRGB_TO_XYZ, space.to_linear_srgb([0.0, 1.0, 0.0])),
    );
    let b_d50: [f32; 3] = icc_mat3_mul(
        d65_to_d50,
        icc_mat3_mul(ICC_SRGB_TO_XYZ, space.to_linear_srgb([0.0, 0.0, 1.0])),
    );
    let desc_bytes: Vec<u8> = icc_desc_tag(desc_str);
    let cprt_bytes: Vec<u8> = icc_text_tag(ICC_COPYRIGHT);
    let wtpt_bytes: Vec<u8> = icc_xyz_tag(ICC_D50_XYZ);
    let rxyz_bytes: Vec<u8> = icc_xyz_tag(r_d50);
    let gxyz_bytes: Vec<u8> = icc_xyz_tag(g_d50);
    let bxyz_bytes: Vec<u8> = icc_xyz_tag(b_d50);
    let curv_bytes: Vec<u8> = icc_srgb_curv_tag();
    let tag_count: u32 = 9;
    let table_end: usize = 128 + 4 + (tag_count as usize) * 12;
    let mut data: Vec<u8> = Vec::new();
    let mut entries: Vec<(&[u8; 4], u32, u32)> = Vec::with_capacity(9);
    let payloads: [(&[u8; 4], &[u8]); 6] = [
        (ICC_TAG_DESC, &desc_bytes),
        (ICC_TAG_CPRT, &cprt_bytes),
        (ICC_TAG_WTPT, &wtpt_bytes),
        (ICC_TAG_RXYZ, &rxyz_bytes),
        (ICC_TAG_GXYZ, &gxyz_bytes),
        (ICC_TAG_BXYZ, &bxyz_bytes),
    ];
    for (sig, payload) in payloads {
        let offset: u32 = (table_end + data.len()) as u32;
        entries.push((sig, offset, payload.len() as u32));
        data.extend_from_slice(payload);
    }
    let curv_offset: u32 = (table_end + data.len()) as u32;
    let curv_len: u32 = curv_bytes.len() as u32;
    data.extend_from_slice(&curv_bytes);
    entries.push((ICC_TAG_RTRC, curv_offset, curv_len));
    entries.push((ICC_TAG_GTRC, curv_offset, curv_len));
    entries.push((ICC_TAG_BTRC, curv_offset, curv_len));
    let total_size: u32 = (table_end + data.len()) as u32;
    let mut profile: Vec<u8> = vec![0; 128];
    profile[0..4].copy_from_slice(&total_size.to_be_bytes());
    profile[4..8].copy_from_slice(ICC_CMM_DARKROOM);
    profile[8..12].copy_from_slice(&0x0240_0000_u32.to_be_bytes());
    profile[12..16].copy_from_slice(ICC_CLASS_MNTR);
    profile[16..20].copy_from_slice(ICC_SPACE_RGB);
    profile[20..24].copy_from_slice(ICC_PCS_XYZ);
    profile[36..40].copy_from_slice(ICC_MAGIC);
    profile[68..72].copy_from_slice(&icc_s15_fixed16(ICC_D50_XYZ[0]));
    profile[72..76].copy_from_slice(&icc_s15_fixed16(ICC_D50_XYZ[1]));
    profile[76..80].copy_from_slice(&icc_s15_fixed16(ICC_D50_XYZ[2]));
    profile.extend_from_slice(&tag_count.to_be_bytes());
    for (sig, offset, len) in entries {
        profile.extend_from_slice(sig);
        profile.extend_from_slice(&offset.to_be_bytes());
        profile.extend_from_slice(&len.to_be_bytes());
    }
    profile.extend_from_slice(&data);
    profile
}

/// Parse an ICC `curv` or `para` TRC tag into a 1024-entry `[0, 1]` decoding LUT.
///
/// # Arguments
/// - `&[u8]` - Tag slice starting at the 4-byte type signature.
///
/// # Returns
/// `Option<Vec<f32>>` - Decoded linear transfer table or `None` if unsupported.
fn parse_icc_trc_lut(tag: &[u8]) -> Option<Vec<f32>> {
    if tag.len() < 12 {
        return None;
    }
    let sig: &[u8] = &tag[0..4];
    let mut lut: Vec<f32> = Vec::with_capacity(ICC_DECODE_LUT_LEN);
    let max_idx: f32 = (ICC_DECODE_LUT_LEN - 1) as f32;
    if sig == ICC_TYPE_CURV {
        let count: usize = u32::from_be_bytes(tag[8..12].try_into().ok()?) as usize;
        if count == 0 {
            for i in 0..ICC_DECODE_LUT_LEN {
                lut.push(i as f32 / max_idx);
            }
            return Some(lut);
        }
        if count == 1 {
            let raw: u16 = u16::from_be_bytes(tag.get(12..14)?.try_into().ok()?);
            let gamma: f32 = f32::from(raw) / 256.0;
            for i in 0..ICC_DECODE_LUT_LEN {
                lut.push((i as f32 / max_idx).powf(gamma));
            }
            return Some(lut);
        }
        if tag.len() < 12 + count * 2 {
            return None;
        }
        let mut table: Vec<f32> = Vec::with_capacity(count);
        for i in 0..count {
            let raw: u16 = u16::from_be_bytes(tag[12 + i * 2..14 + i * 2].try_into().ok()?);
            table.push(f32::from(raw) / 65535.0);
        }
        let last: f32 = (count - 1) as f32;
        for i in 0..ICC_DECODE_LUT_LEN {
            let pos: f32 = (i as f32 / max_idx) * last;
            let lo: usize = (pos.floor() as usize).min(count - 1);
            let hi: usize = (lo + 1).min(count - 1);
            let frac: f32 = pos - lo as f32;
            lut.push(table[lo] + (table[hi] - table[lo]) * frac);
        }
        return Some(lut);
    }
    if sig == ICC_TYPE_PARA {
        let func_type: u16 = u16::from_be_bytes(tag[8..10].try_into().ok()?);
        let g: f32 = read_icc_s15_fixed16(tag, 12)?;
        let a: f32 = read_icc_s15_fixed16(tag, 16).unwrap_or(1.0);
        let b: f32 = read_icc_s15_fixed16(tag, 20).unwrap_or(0.0);
        let c: f32 = read_icc_s15_fixed16(tag, 24).unwrap_or(0.0);
        let d: f32 = read_icc_s15_fixed16(tag, 28).unwrap_or(0.0);
        for i in 0..ICC_DECODE_LUT_LEN {
            let x: f32 = i as f32 / max_idx;
            let y: f32 = match func_type {
                0 => x.powf(g),
                1 => {
                    if x >= -b / a.max(1.0e-6) {
                        (a * x + b).max(0.0).powf(g)
                    } else {
                        0.0
                    }
                }
                2 => {
                    if x >= -b / a.max(1.0e-6) {
                        (a * x + b).max(0.0).powf(g) + c
                    } else {
                        c
                    }
                }
                3 | 4 => {
                    if x >= d {
                        (a * x + b).max(0.0).powf(g)
                    } else {
                        c * x
                    }
                }
                _ => return None,
            };
            lut.push(y.clamp(0.0, 1.0));
        }
        return Some(lut);
    }
    None
}

/// Parse an embedded RGB Matrix-TRC ICC profile into a linear sRGB conversion matrix and TRC LUT.
///
/// # Arguments
/// - `&[u8]` - Embedded ICC profile bytes.
///
/// # Returns
/// `Option<([[f32; 3]; 3], Vec<f32>)>` - Profile-RGB to Linear-sRGB 3x3 matrix and 1D TRC table.
pub(crate) fn parse_icc_to_srgb(icc: &[u8]) -> Option<([[f32; 3]; 3], Vec<f32>)> {
    if icc.len() < 132
        || &icc[36..40] != ICC_MAGIC
        || &icc[16..20] != ICC_SPACE_RGB
        || &icc[20..24] != ICC_PCS_XYZ
    {
        return None;
    }
    let tag_count: usize = u32::from_be_bytes(icc[128..132].try_into().ok()?) as usize;
    if tag_count > 128 || icc.len() < 132 + tag_count * 12 {
        return None;
    }
    let mut r_xyz: Option<[f32; 3]> = None;
    let mut g_xyz: Option<[f32; 3]> = None;
    let mut b_xyz: Option<[f32; 3]> = None;
    let mut trc_lut: Option<Vec<f32>> = None;
    for i in 0..tag_count {
        let base: usize = 132 + i * 12;
        let sig: &[u8] = &icc[base..base + 4];
        let offset: usize = u32::from_be_bytes(icc[base + 4..base + 8].try_into().ok()?) as usize;
        let size: usize = u32::from_be_bytes(icc[base + 8..base + 12].try_into().ok()?) as usize;
        let slice: &[u8] = icc.get(offset..offset.checked_add(size)?)?;
        if (sig == ICC_TAG_RXYZ || sig == ICC_TAG_GXYZ || sig == ICC_TAG_BXYZ)
            && slice.len() >= 20
            && &slice[0..4] == ICC_PCS_XYZ
        {
            let xyz: [f32; 3] = [
                read_icc_s15_fixed16(slice, 8)?,
                read_icc_s15_fixed16(slice, 12)?,
                read_icc_s15_fixed16(slice, 16)?,
            ];
            if sig == ICC_TAG_RXYZ {
                r_xyz = Some(xyz);
            } else if sig == ICC_TAG_GXYZ {
                g_xyz = Some(xyz);
            } else {
                b_xyz = Some(xyz);
            }
        } else if sig == ICC_TAG_RTRC && trc_lut.is_none() {
            trc_lut = parse_icc_trc_lut(slice);
        }
    }
    let r: [f32; 3] = r_xyz?;
    let g: [f32; 3] = g_xyz?;
    let b: [f32; 3] = b_xyz?;
    let lut: Vec<f32> = trc_lut?;
    let profile_d50: [[f32; 3]; 3] = [[r[0], g[0], b[0]], [r[1], g[1], b[1]], [r[2], g[2], b[2]]];
    let d50_to_d65: [[f32; 3]; 3] = ColorMath::bradford_adaptation_matrix(ICC_D50_XYZ, ICC_D65_XYZ);
    let to_srgb: [[f32; 3]; 3] =
        icc_mat3_mul_mat3(ICC_XYZ_TO_SRGB, icc_mat3_mul_mat3(d50_to_d65, profile_d50));
    if !to_srgb.iter().flatten().all(|v: &f32| v.is_finite()) {
        return None;
    }
    Some((to_srgb, lut))
}

/// Convert display-encoded pixels in place into linear sRGB using a parsed ICC profile matrix and TRC LUT.
///
/// # Arguments
/// - `&mut Rgba32FImage` - Normalized `[0, 1]` encoded image converted in place.
/// - `[[f32; 3]; 3]` - Linear profile-RGB to linear-sRGB matrix.
/// - `&[f32]` - Monotonic 1D transfer lookup table.
pub(crate) fn apply_icc_to_linear_srgb(
    frame: &mut Rgba32FImage,
    matrix: [[f32; 3]; 3],
    trc_lut: &[f32],
) {
    let last: f32 = (trc_lut.len().saturating_sub(1)) as f32;
    frame
        .as_mut()
        .par_chunks_mut(4)
        .with_min_len(4096)
        .for_each(|px: &mut [f32]| {
            let mut lin: [f32; 3] = [0.0; 3];
            for c in 0..3 {
                let pos: f32 = px[c].clamp(0.0, 1.0) * last;
                let lo: usize = pos.floor() as usize;
                let hi: usize = (lo + 1).min(trc_lut.len() - 1);
                let frac: f32 = pos - lo as f32;
                lin[c] = trc_lut[lo] + (trc_lut[hi] - trc_lut[lo]) * frac;
            }
            let srgb: [f32; 3] = icc_mat3_mul(matrix, lin);
            px[0] = srgb[0];
            px[1] = srgb[1];
            px[2] = srgb[2];
        });
}

/// Extract an embedded ICC profile directly from TIFF IFD tag 34675 (`0x8773`).
///
/// # Arguments
/// - `&[u8]` - Complete TIFF file bytes.
///
/// # Returns
/// `Option<Vec<u8>>` - Embedded ICC profile bytes when present and bounds-valid.
pub(crate) fn extract_tiff_icc_profile(bytes: &[u8]) -> Option<Vec<u8>> {
    if bytes.len() < 8 {
        return None;
    }
    let little: bool = match &bytes[0..2] {
        b"II" => true,
        b"MM" => false,
        _ => return None,
    };
    if read_tiff_u16(bytes, 2, little)? != 42 {
        return None;
    }
    let ifd_off: usize = read_tiff_u32(bytes, 4, little)? as usize;
    let count: usize = usize::from(read_tiff_u16(bytes, ifd_off, little)?);
    for i in 0..count {
        let entry: usize = ifd_off.checked_add(2)?.checked_add(i.checked_mul(12)?)?;
        let tag: u16 = read_tiff_u16(bytes, entry, little)?;
        if tag != TIFF_TAG_ICC_PROFILE {
            continue;
        }
        let ftype: u16 = read_tiff_u16(bytes, entry + 2, little)?;
        if ftype != 1 && ftype != 7 {
            return None;
        }
        let len: usize = read_tiff_u32(bytes, entry + 4, little)? as usize;
        if !(132..=MAX_INPUT_BYTES).contains(&len) {
            return None;
        }
        let data_off: usize = read_tiff_u32(bytes, entry + 8, little)? as usize;
        return bytes
            .get(data_off..data_off.checked_add(len)?)
            .map(|slice: &[u8]| slice.to_vec());
    }
    None
}

/// Reads an endian-aware unsigned 16-bit integer from TIFF bytes at `off`.
///
/// # Arguments
/// - `&[u8]` - TIFF file bytes.
/// - `usize` - Starting byte offset.
/// - `bool` - True for little-endian (`II`), false for big-endian (`MM`).
///
/// # Returns
/// `Option<u16>` - Decoded 16-bit integer if within bounds.
fn read_tiff_u16(bytes: &[u8], off: usize, little: bool) -> Option<u16> {
    let raw: [u8; 2] = bytes.get(off..off + 2)?.try_into().ok()?;
    Some(if little {
        u16::from_le_bytes(raw)
    } else {
        u16::from_be_bytes(raw)
    })
}

/// Reads an endian-aware unsigned 32-bit integer from TIFF bytes at `off`.
///
/// # Arguments
/// - `&[u8]` - TIFF file bytes.
/// - `usize` - Starting byte offset.
/// - `bool` - True for little-endian (`II`), false for big-endian (`MM`).
///
/// # Returns
/// `Option<u32>` - Decoded 32-bit integer if within bounds.
fn read_tiff_u32(bytes: &[u8], off: usize, little: bool) -> Option<u32> {
    let raw: [u8; 4] = bytes.get(off..off + 4)?.try_into().ok()?;
    Some(if little {
        u32::from_le_bytes(raw)
    } else {
        u32::from_be_bytes(raw)
    })
}
