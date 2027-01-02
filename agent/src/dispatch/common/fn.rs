use super::*;

/// Reads a required unsigned 32-bit integer argument from a JSON object.
///
/// # Arguments
/// - `&Value` - Tool argument object.
/// - `&str` - Field key.
///
/// # Returns
/// `Result<u32, String>` - Parsed integer or missing/invalid error.
pub(crate) fn req_u32(args: &Value, key: &str) -> Result<u32, String> {
    let raw: u64 = args
        .get(key)
        .and_then(Value::as_u64)
        .ok_or_else(|| format!("{ERR_MISSING_ARG}: {key}"))?;
    u32::try_from(raw).map_err(|_| format!("{ERR_INVALID_ARG}: {key}"))
}

/// Reads an optional unsigned 32-bit integer with a default fallback.
///
/// # Arguments
/// - `&Value` - Tool argument object.
/// - `&str` - Field key.
/// - `u32` - Fallback default.
///
/// # Returns
/// `u32` - Parsed or default integer.
pub(crate) fn opt_u32(args: &Value, key: &str, default: u32) -> u32 {
    args.get(key)
        .and_then(Value::as_u64)
        .and_then(|v: u64| u32::try_from(v).ok())
        .unwrap_or(default)
}

/// Reads an optional signed 32-bit integer with a default fallback.
///
/// # Arguments
/// - `&Value` - Tool argument object.
/// - `&str` - Field key.
/// - `i32` - Fallback default.
///
/// # Returns
/// `i32` - Parsed or default integer.
pub(crate) fn opt_i32(args: &Value, key: &str, default: i32) -> i32 {
    args.get(key)
        .and_then(Value::as_i64)
        .and_then(|v: i64| i32::try_from(v).ok())
        .unwrap_or(default)
}

/// Reads a required unsigned 64-bit integer argument.
///
/// # Arguments
/// - `&Value` - Tool argument object.
/// - `&str` - Field key.
///
/// # Returns
/// `Result<u64, String>` - Parsed u64 or error.
pub(crate) fn req_u64(args: &Value, key: &str) -> Result<u64, String> {
    args.get(key)
        .and_then(Value::as_u64)
        .ok_or_else(|| format!("{ERR_MISSING_ARG}: {key}"))
}

/// Reads a required f32 argument.
///
/// # Arguments
/// - `&Value` - Tool argument object.
/// - `&str` - Field key.
///
/// # Returns
/// `Result<f32, String>` - Parsed f32 or error.
pub(crate) fn req_f32(args: &Value, key: &str) -> Result<f32, String> {
    args.get(key)
        .and_then(Value::as_f64)
        .map(|v: f64| v as f32)
        .ok_or_else(|| format!("{ERR_MISSING_ARG}: {key}"))
}

/// Reads an optional f32 argument with default.
///
/// # Arguments
/// - `&Value` - Tool argument object.
/// - `&str` - Field key.
/// - `f32` - Default value.
///
/// # Returns
/// `f32` - Parsed or default float.
pub(crate) fn opt_f32(args: &Value, key: &str, default: f32) -> f32 {
    args.get(key)
        .and_then(Value::as_f64)
        .map_or(default, |v: f64| v as f32)
}

/// Reads a required f64 argument.
///
/// # Arguments
/// - `&Value` - Tool argument object.
/// - `&str` - Field key.
///
/// # Returns
/// `Result<f64, String>` - Parsed f64 or error.
pub(crate) fn req_f64(args: &Value, key: &str) -> Result<f64, String> {
    args.get(key)
        .and_then(Value::as_f64)
        .ok_or_else(|| format!("{ERR_MISSING_ARG}: {key}"))
}

/// Reads an optional f64 argument with default.
///
/// # Arguments
/// - `&Value` - Tool argument object.
/// - `&str` - Field key.
/// - `f64` - Default value.
///
/// # Returns
/// `f64` - Parsed or default float.
pub(crate) fn opt_f64(args: &Value, key: &str, default: f64) -> f64 {
    args.get(key).and_then(Value::as_f64).unwrap_or(default)
}

/// Reads an optional boolean argument with default.
///
/// # Arguments
/// - `&Value` - Tool argument object.
/// - `&str` - Field key.
/// - `bool` - Default value.
///
/// # Returns
/// `bool` - Parsed or default flag.
pub(crate) fn opt_bool(args: &Value, key: &str, default: bool) -> bool {
    args.get(key).and_then(Value::as_bool).unwrap_or(default)
}

/// Reads a required string slice argument.
///
/// # Arguments
/// - `&'a Value` - Tool argument object.
/// - `&str` - Field key.
///
/// # Returns
/// `Result<&'a str, String>` - Borrowed string or error.
pub(crate) fn req_str<'a>(args: &'a Value, key: &str) -> Result<&'a str, String> {
    args.get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("{ERR_MISSING_ARG}: {key}"))
}

/// Reads an optional string slice argument.
///
/// # Arguments
/// - `&'a Value` - Tool argument object.
/// - `&str` - Field key.
///
/// # Returns
/// `Option<&'a str>` - Borrowed string if present.
pub(crate) fn opt_str<'a>(args: &'a Value, key: &str) -> Option<&'a str> {
    args.get(key).and_then(Value::as_str)
}

/// Parses a 4-element linear RGBA array from a JSON value.
///
/// # Arguments
/// - `&Value` - Array value `[r, g, b, a]`.
///
/// # Returns
/// `Result<[f32; 4], String>` - RGBA triplet+alpha or invalid-arg error.
pub(crate) fn parse_rgba(val: &Value) -> Result<[f32; 4], String> {
    let arr: &Vec<Value> = val.as_array().ok_or_else(|| ERR_INVALID_ARG.to_string())?;
    if arr.len() < 3 {
        return Err(ERR_INVALID_ARG.to_string());
    }
    let r: f32 = arr[0].as_f64().ok_or_else(|| ERR_INVALID_ARG.to_string())? as f32;
    let g: f32 = arr[1].as_f64().ok_or_else(|| ERR_INVALID_ARG.to_string())? as f32;
    let b: f32 = arr[2].as_f64().ok_or_else(|| ERR_INVALID_ARG.to_string())? as f32;
    let a: f32 = arr
        .get(3)
        .and_then(Value::as_f64)
        .map_or(1.0, |v: f64| v as f32);
    Ok([r, g, b, a])
}

/// Parses a list of 2D float coordinates `[[x, y], ...]`.
///
/// # Arguments
/// - `&Value` - JSON array of 2-element arrays.
///
/// # Returns
/// `Result<Vec<(f32, f32)>, String>` - Parsed coordinate list.
pub(crate) fn parse_points_f32(val: &Value) -> Result<Vec<(f32, f32)>, String> {
    let arr: &Vec<Value> = val.as_array().ok_or_else(|| ERR_INVALID_ARG.to_string())?;
    let mut out: Vec<(f32, f32)> = Vec::with_capacity(arr.len());
    for item in arr {
        let pair: &Vec<Value> = item.as_array().ok_or_else(|| ERR_INVALID_ARG.to_string())?;
        if pair.len() < 2 {
            return Err(ERR_INVALID_ARG.to_string());
        }
        let x: f32 = pair[0]
            .as_f64()
            .ok_or_else(|| ERR_INVALID_ARG.to_string())? as f32;
        let y: f32 = pair[1]
            .as_f64()
            .ok_or_else(|| ERR_INVALID_ARG.to_string())? as f32;
        out.push((x, y));
    }
    Ok(out)
}

/// Parses a list of integer pixel coordinates `[[x, y], ...]`.
///
/// # Arguments
/// - `&Value` - JSON array of 2-element integer arrays.
///
/// # Returns
/// `Result<Vec<(u32, u32)>, String>` - Parsed integer coordinates.
pub(crate) fn parse_points_u32(val: &Value) -> Result<Vec<(u32, u32)>, String> {
    let pts: Vec<(f32, f32)> = parse_points_f32(val)?;
    Ok(pts
        .into_iter()
        .map(|(x, y): (f32, f32)| (x.round().max(0.0) as u32, y.round().max(0.0) as u32))
        .collect())
}

/// Parses a `SelectionOp` string (`replace`, `add`, `intersect`, `subtract`).
///
/// # Arguments
/// - `Option<&str>` - Optional operation string.
///
/// # Returns
/// `SelectionOp` - Parsed selection combination operation.
pub(crate) fn parse_sel_op(raw: Option<&str>) -> SelectionOp {
    match raw.unwrap_or(V_REPLACE).to_ascii_lowercase().as_str() {
        "add" => SelectionOp::Add,
        V_INTERSECT => SelectionOp::Intersect,
        V_SUBTRACT => SelectionOp::Subtract,
        _ => SelectionOp::Replace,
    }
}

/// Parses a `ResampleFilter` key with Bilinear fallback.
///
/// # Arguments
/// - `Option<&str>` - Optional filter name.
///
/// # Returns
/// `ResampleFilter` - Selected resampling filter.
pub(crate) fn parse_filter(raw: Option<&str>) -> ResampleFilter {
    raw.and_then(ResampleFilter::from_key)
        .unwrap_or(ResampleFilter::Bilinear)
}

/// Parses a `Blend` mode name across all 27 Photoshop blend modes.
///
/// # Arguments
/// - `&str` - Blend mode name.
///
/// # Returns
/// `Result<Blend, String>` - Matched blend mode or invalid-arg error.
pub(crate) fn parse_doc_blend(name: &str) -> Result<Blend, String> {
    Blend::from_key(name).ok_or_else(|| format!("{ERR_INVALID_ARG}: {name}"))
}

/// Parses a `CanvasAnchor` string (`center`, `top_left`, etc.).
///
/// # Arguments
/// - `Option<&str>` - Anchor name.
///
/// # Returns
/// `CanvasAnchor` - Resolved canvas anchor.
pub(crate) fn parse_anchor(raw: Option<&str>) -> CanvasAnchor {
    match raw.unwrap_or(V_CENTER).to_ascii_lowercase().as_str() {
        V_TOP_LEFT => CanvasAnchor::TopLeft,
        V_TOP_CENTER => CanvasAnchor::TopCenter,
        V_TOP_RIGHT => CanvasAnchor::TopRight,
        V_MIDDLE_LEFT => CanvasAnchor::CenterLeft,
        V_MIDDLE_RIGHT => CanvasAnchor::CenterRight,
        V_BOTTOM_LEFT => CanvasAnchor::BottomLeft,
        V_BOTTOM_CENTER => CanvasAnchor::BottomCenter,
        V_BOTTOM_RIGHT => CanvasAnchor::BottomRight,
        _ => CanvasAnchor::Center,
    }
}

/// Parses a `Combine` stacking mode string.
///
/// # Arguments
/// - `Option<&str>` - Optional combiner name.
///
/// # Returns
/// `Combine` - Matched combiner with `Winsorized` default.
pub(crate) fn parse_combine(raw: Option<&str>) -> Combine {
    match raw.unwrap_or(V_WINSORIZED).to_ascii_lowercase().as_str() {
        V_MEAN => Combine::Mean,
        V_SIGMA => Combine::Sigma,
        V_MEDIAN => Combine::Median,
        V_MAXIMUM => Combine::Maximum,
        V_TRAIL => Combine::Trail,
        V_KAPPA_SIGMA => Combine::KappaSigma,
        V_LINEAR_FIT => Combine::LinearFit,
        V_WEIGHTED_MEAN => Combine::WeightedMean,
        _ => Combine::Winsorized,
    }
}

/// Parses a `Registration` mode string.
///
/// # Arguments
/// - `Option<&str>` - Optional registration name.
///
/// # Returns
/// `Registration` - Matched registration mode.
pub(crate) fn parse_registration(raw: Option<&str>) -> Registration {
    match raw.unwrap_or(V_STARS).to_ascii_lowercase().as_str() {
        V_PLANET => Registration::Planet,
        V_STARS => Registration::Stars,
        V_SURFACE => Registration::Surface,
        _ => Registration::None,
    }
}

/// Parses an `AspectPreset` name.
///
/// # Arguments
/// - `Option<&str>` - Aspect ratio preset label.
///
/// # Returns
/// `AspectPreset` - Matched preset.
pub(crate) fn parse_aspect(raw: Option<&str>) -> AspectPreset {
    match raw.unwrap_or(V_16X9).to_ascii_lowercase().as_str() {
        V_FREE => AspectPreset::Free,
        V_9X16 => AspectPreset::Vertical9x16,
        V_239 => AspectPreset::Cinema239,
        V_4X3 => AspectPreset::Classic4x3,
        V_1X1 => AspectPreset::Square1x1,
        _ => AspectPreset::Widescreen16x9,
    }
}

/// Reads bytes from a local file path on non-WASM targets after enforcing sandbox rules.
///
/// # Arguments
/// - `&AgentSandboxConfig` - Active sandbox policy.
/// - `&str` - Local file path.
///
/// # Returns
/// `Result<Vec<u8>, String>` - File contents or sandbox/I/O error.
pub(crate) fn read_sandboxed_file(
    sandbox: &AgentSandboxConfig,
    path: &str,
) -> Result<Vec<u8>, String> {
    let resolved: PathBuf = sandbox.validate_read_path(path)?;
    #[cfg(not(target_arch = "wasm32"))]
    {
        fs::read(&resolved).map_err(|_| format!("{ERR_IO_READ}: {path}"))
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _: PathBuf = resolved;
        Err(ERR_IO_UNAVAILABLE.to_string())
    }
}

/// Writes bytes to a local file path on non-WASM targets after enforcing sandbox rules.
///
/// # Arguments
/// - `&AgentSandboxConfig` - Active sandbox policy.
/// - `&str` - Local file path.
/// - `&[u8]` - File bytes to write.
///
/// # Returns
/// `Result<(), String>` - Success or sandbox/I/O error.
pub(crate) fn write_sandboxed_file(
    sandbox: &AgentSandboxConfig,
    path: &str,
    bytes: &[u8],
) -> Result<(), String> {
    let resolved: PathBuf = sandbox.validate_write_path(path)?;
    #[cfg(not(target_arch = "wasm32"))]
    {
        fs::write(&resolved, bytes).map_err(|_| format!("{ERR_IO_WRITE}: {path}"))
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _: (PathBuf, &[u8]) = (resolved, bytes);
        Err(ERR_IO_UNAVAILABLE.to_string())
    }
}

/// Ensures a directory exists inside the configured sandbox on non-WASM targets.
///
/// # Arguments
/// - `&AgentSandboxConfig` - Active sandbox policy.
/// - `&str` - Directory path to create.
///
/// # Returns
/// `Result<PathBuf, String>` - Validated directory path or sandbox/I/O error.
pub(crate) fn ensure_sandboxed_dir(
    sandbox: &AgentSandboxConfig,
    path: &str,
) -> Result<PathBuf, String> {
    let resolved: PathBuf = sandbox.validate_write_path(path)?;
    #[cfg(not(target_arch = "wasm32"))]
    {
        fs::create_dir_all(&resolved).map_err(|_| format!("{ERR_IO_MKDIR}: {path}"))?;
        Ok(resolved)
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _: PathBuf = resolved;
        Err(ERR_IO_UNAVAILABLE.to_string())
    }
}

/// Encodes raw bytes into standard RFC 4648 Base64 without external crate dependencies.
///
/// # Arguments
/// - `&[u8]` - Raw byte slice.
///
/// # Returns
/// `String` - Standard Base64-encoded ASCII string.
pub(crate) fn encode_base64(input: &[u8]) -> String {
    let mut out: String = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0: u32 = u32::from(chunk[0]);
        let b1: u32 = if chunk.len() > 1 {
            u32::from(chunk[1])
        } else {
            0
        };
        let b2: u32 = if chunk.len() > 2 {
            u32::from(chunk[2])
        } else {
            0
        };
        let triple: u32 = (b0 << 16) | (b1 << 8) | b2;
        out.push(BASE64_TABLE[((triple >> 18) & 0x3F) as usize] as char);
        out.push(BASE64_TABLE[((triple >> 12) & 0x3F) as usize] as char);
        if chunk.len() > 1 {
            out.push(BASE64_TABLE[((triple >> 6) & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(BASE64_TABLE[(triple & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

/// Checks whether a photo [`Document`] renders bit-identically to its sole layer (modulo zero-alpha masking).
///
/// # Arguments
/// - `&Document` - Candidate photo document.
///
/// # Returns
/// `bool` - True when borrowing `layers()[0].source_image()` avoids a full `Document::render` copy safely.
pub(crate) fn is_single_layer_identity(doc: &Document) -> bool {
    let layers: &[Layer] = doc.layers();
    if layers.len() != 1 || !doc.groups().is_empty() {
        return false;
    }
    let layer: &Layer = &layers[0];
    layer.get_visible()
        && (layer.get_opacity() - 1.0).abs() <= 1.0e-6
        && (layer.get_fill_opacity() - 1.0).abs() <= 1.0e-6
        && layer.get_blend() == Blend::Normal
        && (layer.mask().is_none() || !layer.get_mask_enabled())
        && layer.get_vector_mask().is_none()
        && layer.get_adjustment().is_none()
        && layer.get_style().is_none()
        && layer.try_get_blend_if().is_none()
        && layer.try_get_blend_if_config().is_none()
        && layer.curves() == IDENTITY_CURVES
}

/// Resolves a photo session or checkpoint into a zero-copy [`SnapshotImage::Borrowed`] when possible.
///
/// # Arguments
/// - `&'a AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `Option<&str>` - Optional checkpoint name.
///
/// # Returns
/// `Result<Option<(String, u64, SnapshotImage<'a>)>, String>` - `Some(...)` for photo sessions, `None` for video.
pub(crate) fn try_borrow_photo_snapshot<'a>(
    engine: &'a AgentEngine,
    sid: Option<&str>,
    checkpoint: Option<&str>,
) -> Result<Option<(String, u64, SnapshotImage<'a>)>, String> {
    let target_sid: String = engine.resolve_session_id(sid)?;
    let entry: &SessionEntry = engine
        .get_sessions()
        .get(&target_sid)
        .ok_or_else(|| ERR_NO_SESSION.to_string())?;
    let (rev, payload): (u64, &SessionPayload) = if let Some(cp_name) = checkpoint {
        let cp: &SessionCheckpoint = entry
            .get_checkpoints()
            .get(cp_name)
            .ok_or_else(|| format!("{ERR_CHECKPOINT_NOT_FOUND}: {cp_name}"))?;
        (cp.get_revision(), cp.get_payload())
    } else {
        (entry.get_revision(), entry.get_payload())
    };
    let SessionPayload::Photo(doc) = payload else {
        return Ok(None);
    };
    let view: SnapshotImage<'a> = if is_single_layer_identity(doc) {
        SnapshotImage::Borrowed {
            image: doc.layers()[0].source_image(),
            mask_zero_alpha: true,
        }
    } else {
        SnapshotImage::Owned(doc.render())
    };
    Ok(Some((target_sid, rev, view)))
}

/// Renders either the live state or a named checkpoint of a photo or video session into an RGBA32F image.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `Option<&str>` - Optional checkpoint name within that session.
/// - `Option<f64>` - Optional video frame timestamp in seconds.
///
/// # Returns
/// `Result<(String, u64, Rgba32FImage), String>` - Resolved session ID, revision and rendered frame.
pub(crate) fn render_snapshot_image(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    checkpoint: Option<&str>,
    time_sec: Option<f64>,
) -> Result<(String, u64, Rgba32FImage), String> {
    let target_sid: String = engine.resolve_session_id(sid)?;
    let entry: &mut SessionEntry = engine
        .get_mut_sessions()
        .get_mut(&target_sid)
        .ok_or_else(|| ERR_NO_SESSION.to_string())?;
    let rev: u64 = entry.get_revision();
    if let Some(cp_name) = checkpoint {
        let cp: &mut SessionCheckpoint = entry
            .get_mut_checkpoints()
            .get_mut(cp_name)
            .ok_or_else(|| format!("{ERR_CHECKPOINT_NOT_FOUND}: {cp_name}"))?;
        let img: Rgba32FImage = match cp.get_mut_payload() {
            SessionPayload::Photo(doc) => doc.render(),
            SessionPayload::Video(vs) => {
                let t: f64 = time_sec.unwrap_or_else(|| vs.get_project().get_playhead_sec());
                vs.render_frame_at(t)?
            }
        };
        return Ok((target_sid, cp.get_revision(), img));
    }
    let img: Rgba32FImage = match entry.get_mut_payload() {
        SessionPayload::Photo(doc) => doc.render(),
        SessionPayload::Video(vs) => {
            let t: f64 = time_sec.unwrap_or_else(|| vs.get_project().get_playhead_sec());
            vs.render_frame_at(t)?
        }
    };
    Ok((target_sid, rev, img))
}

/// Returns the lazily initialized 65536-entry linear-to-sRGB 8-bit LUT.
///
/// # Returns
/// `&'static [u8; 65536]` - Lookup table mapping quantized linear `[0..=65535]` to sRGB `u8`.
pub(crate) fn linear_to_srgb_u8_lut() -> &'static [u8; 65536] {
    LINEAR_TO_SRGB_U8_LUT
        .get_or_init(|| {
            let mut table: Box<[u8; 65536]> = vec![0_u8; 65536]
                .into_boxed_slice()
                .try_into()
                .unwrap_or_else(|_| unreachable!());
            for (idx, slot) in table.iter_mut().enumerate() {
                let lin: f32 = (idx as f32) / 65535.0;
                let srgb: f32 = ColorMath::linear_to_srgb(lin);
                *slot = (srgb * 255.0 + 0.5).clamp(0.0, 255.0) as u8;
            }
            table
        })
        .as_ref()
}

/// Returns the lazily initialized 16385-entry linear-to-sRGB f32 LUT for linear interpolation.
///
/// # Returns
/// `&'static [f32; 16385]` - Lookup table over `[0.0, 1.0]` in `1/16384` steps.
pub(crate) fn linear_to_srgb_f32_lut() -> &'static [f32; 16385] {
    LINEAR_TO_SRGB_F32_LUT
        .get_or_init(|| {
            let mut table: Box<[f32; 16385]> = vec![0.0_f32; 16385]
                .into_boxed_slice()
                .try_into()
                .unwrap_or_else(|_| unreachable!());
            for (idx, slot) in table.iter_mut().enumerate() {
                let lin: f32 = (idx as f32) / 16384.0;
                *slot = ColorMath::linear_to_srgb(lin);
            }
            table
        })
        .as_ref()
}

/// Converts a linear light sample in `[0, 1]` to an 8-bit sRGB channel using a 64 KB LUT (NaN-safe).
///
/// # Arguments
/// - `f32` - Linear channel value.
/// - `&[u8; 65536]` - Pre-fetched sRGB8 lookup table.
///
/// # Returns
/// `u8` - Quantized sRGB8 value in `0..=255`.
pub(crate) fn fast_linear_to_srgb_u8(val: f32, lut: &[u8; 65536]) -> u8 {
    if !val.is_finite() || val <= 0.0 {
        return 0;
    }
    if val >= 1.0 {
        return 255;
    }
    let idx: usize = ((val * 65535.0) + 0.5) as usize;
    lut[idx.min(65535)]
}

/// Converts a linear light sample in `[0, 1]` to an f32 sRGB value using linear LUT interpolation (NaN-safe).
///
/// # Arguments
/// - `f32` - Linear channel value.
/// - `&[f32; 16385]` - Pre-fetched sRGB f32 lookup table.
///
/// # Returns
/// `f32` - Accurate sRGB channel in `0.0..=1.0` (max error `< 2e-6`).
pub(crate) fn fast_linear_to_srgb_f32(val: f32, lut: &[f32; 16385]) -> f32 {
    if !val.is_finite() || val <= 0.0 {
        return 0.0;
    }
    if val >= 1.0 {
        return 1.0;
    }
    if val <= 0.003_130_8 {
        return val * 12.92;
    }
    let scaled: f32 = val * 16384.0;
    let lo: usize = (scaled as usize).min(16383);
    let frac: f32 = scaled - (lo as f32);
    lut[lo] + frac * (lut[lo + 1] - lut[lo])
}

/// Converts a linear light sample in `[0, 1]` to an f32 sRGB value via single-load 16K LUT lookup (NaN-safe).
///
/// # Arguments
/// - `f32` - Linear channel value.
/// - `&[f32; 16385]` - Pre-fetched sRGB f32 lookup table.
///
/// # Returns
/// `f32` - Fast sRGB channel in `0.0..=1.0` (max error `< 4e-5`).
pub(crate) fn fast_linear_to_srgb_f32_direct(val: f32, lut: &[f32; 16385]) -> f32 {
    if !val.is_finite() || val <= 0.0 {
        return 0.0;
    }
    if val >= 1.0 {
        return 1.0;
    }
    if val <= 0.003_130_8 {
        return val * 12.92;
    }
    lut[(val * 16384.0 + 0.5) as usize]
}

/// Looks up cached broadcast scopes for `(session_id, revision, dims, time_bits)` or computes and caches them.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state holding sessions and scopes cache.
/// - `Option<&str>` - Optional session ID.
/// - `usize` - Waveform/parade scope width.
/// - `usize` - Waveform/parade scope height.
/// - `usize` - Vectorscope square grid size.
/// - `Option<f64>` - Optional video timestamp in seconds.
///
/// # Returns
/// `Result<(String, u64, ImageScopes), String>` - Resolved session ID, revision and broadcast scopes.
pub(crate) fn get_or_compute_scopes(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    sw: usize,
    sh: usize,
    vsize: usize,
    time_opt: Option<f64>,
) -> Result<(String, u64, ImageScopes), String> {
    let target_sid: String = engine.resolve_session_id(sid)?;
    let (rev, time_bits): (u64, u64) = {
        let entry: &SessionEntry = engine
            .get_sessions()
            .get(&target_sid)
            .ok_or_else(|| ERR_NO_SESSION.to_string())?;
        let tbits: u64 = match entry.get_payload() {
            SessionPayload::Photo(_) => PHOTO_SCOPES_TIME_SENTINEL,
            SessionPayload::Video(vs) => {
                let t: f64 = time_opt.unwrap_or_else(|| vs.get_project().get_playhead_sec());
                t.to_bits()
            }
        };
        (entry.get_revision(), tbits)
    };
    let key: ScopesCacheKey = (target_sid.clone(), rev, sw, sh, vsize, time_bits);
    if let Some(cached) = engine.get_cached_scopes(&key) {
        return Ok((target_sid, rev, cached.clone()));
    }
    let (_, _, img): (String, u64, Rgba32FImage) =
        render_snapshot_image(engine, Some(&target_sid), None, time_opt)?;
    let scopes: ImageScopes = Develop::compute_scopes(&img, sw, sh, vsize);
    engine.insert_cached_scopes(key, scopes.clone());
    Ok((target_sid, rev, scopes))
}

/// Downscales an RGBA32F image directly to sRGB8 via Rayon + LUT, optionally appends scopes, and encodes PNG/JPEG.
///
/// # Arguments
/// - `&Rgba32FImage` - Rendered linear image.
/// - `u32` - Maximum width or height after downscaling.
/// - `&str` - Output format (`"png"` or `"jpeg"`).
/// - `u8` - JPEG quality (`1..=100`).
/// - `bool` - Whether to append a visual RGB histogram and 11-zone scopes strip.
/// - `Option<&ImageScopes>` - Optional precomputed scopes to reuse when `include_scopes_overlay` is true.
///
/// # Returns
/// `Result<(u32, u32, Vec<u8>), String>` - Output dimensions and encoded image bytes.
pub(crate) fn encode_preview_image(
    source: &Rgba32FImage,
    mask_zero_alpha: bool,
    max_dim: u32,
    format: &str,
    jpeg_quality: u8,
    include_scopes_overlay: bool,
    cached_scopes: Option<&ImageScopes>,
) -> Result<(u32, u32, Vec<u8>), String> {
    let (src_w, src_h): (u32, u32) = source.dimensions();
    let max_side: u32 = src_w.max(src_h).max(1);
    let (dst_w, dst_h): (u32, u32) = if max_side > max_dim {
        let scale: f64 = f64::from(max_dim) / f64::from(max_side);
        (
            ((f64::from(src_w) * scale).round() as u32).max(1),
            ((f64::from(src_h) * scale).round() as u32).max(1),
        )
    } else {
        (src_w.max(1), src_h.max(1))
    };
    let strip_h: u32 = if include_scopes_overlay {
        (dst_h / 3).clamp(32, 96)
    } else {
        0
    };
    let out_h: u32 = dst_h + strip_h;
    let is_jpeg: bool = format == V_JPEG;
    let lut: &[u8; 65536] = linear_to_srgb_u8_lut();
    let mut rgba: Vec<u8> = vec![0_u8; (dst_w as usize) * (out_h as usize) * 4];
    downscale_linear_to_srgb8_rgba(
        source,
        mask_zero_alpha,
        dst_w,
        dst_h,
        is_jpeg,
        lut,
        &mut rgba,
    );
    if include_scopes_overlay {
        let owned_scopes: Option<ImageScopes> = if cached_scopes.is_some() {
            None
        } else {
            Some(Develop::compute_scopes(source, 128, 64, 64))
        };
        let scopes_ref: &ImageScopes = cached_scopes
            .or(owned_scopes.as_ref())
            .unwrap_or_else(|| unreachable!());
        paint_scopes_strip_rgba8(&mut rgba, dst_w, dst_h, strip_h, scopes_ref, lut);
    }
    let bytes: Vec<u8> = if is_jpeg {
        encode_fast_jpeg_from_rgba8(&rgba, dst_w, out_h, jpeg_quality.clamp(1, 100))?
    } else {
        encode_fast_png_rgba8(&rgba, dst_w, out_h)?
    };
    Ok((dst_w, out_h, bytes))
}

/// Reads one RGBA32F pixel from a raw slice, masking RGB to zero when `mask_zero_alpha` and `alpha <= 0`.
///
/// # Arguments
/// - `&[f32]` - Tightly packed RGBA32F pixel buffer.
/// - `usize` - Base float offset (`pixel_idx * 4`).
/// - `bool` - True when transparent pixels must mask RGB to zero.
///
/// # Returns
/// `[f32; 4]` - Sanitized RGBA pixel.
fn fetch_masked_rgba(raw: &[f32], idx: usize, mask_zero_alpha: bool) -> [f32; 4] {
    let a: f32 = if raw[idx + 3].is_finite() {
        raw[idx + 3].clamp(0.0, 1.0)
    } else {
        0.0
    };
    if mask_zero_alpha && a <= 0.0 {
        [0.0, 0.0, 0.0, 0.0]
    } else {
        [raw[idx], raw[idx + 1], raw[idx + 2], a]
    }
}

/// Writes one RGBA8 pixel into a `512`-wide RGBA8 image buffer.
///
/// # Arguments
/// - `&mut [u8]` - Tightly packed RGBA8 pixel buffer of width `512`.
/// - `u32` - Pixel column `x`.
/// - `u32` - Pixel row `y`.
/// - `[u8; 4]` - RGBA8 color value.
fn put_rgba8_512(buf: &mut [u8], x: u32, y: u32, px: [u8; 4]) {
    let off: usize = ((y as usize) * 512 + (x as usize)) * 4;
    buf[off..off + 4].copy_from_slice(&px);
}

/// Downscales or converts linear RGBA32F rows directly to sRGB8 RGBA in parallel using a 64 KB LUT.
///
/// # Arguments
/// - `&Rgba32FImage` - Source linear image.
/// - `bool` - True when zero-alpha source pixels must zero their RGB channels to match `Document::render`.
/// - `u32` - Destination width.
/// - `u32` - Destination height.
/// - `bool` - True when flattening alpha against black matte for JPEG output.
/// - `&[u8; 65536]` - Pre-fetched linear-to-sRGB8 LUT.
/// - `&mut [u8]` - Destination RGBA8 buffer (at least `dst_w * dst_h * 4` bytes).
fn downscale_linear_to_srgb8_rgba(
    source: &Rgba32FImage,
    mask_zero_alpha: bool,
    dst_w: u32,
    dst_h: u32,
    flatten_alpha: bool,
    lut: &[u8; 65536],
    dst_rgba: &mut [u8],
) {
    let (src_w, src_h): (u32, u32) = source.dimensions();
    let raw: &[f32] = source.as_raw();
    let row_bytes: usize = (dst_w as usize) * 4;
    let pixel_slice: &mut [u8] = &mut dst_rgba[..(dst_h as usize) * row_bytes];
    if src_w == dst_w && src_h == dst_h {
        pixel_slice
            .par_chunks_exact_mut(row_bytes)
            .enumerate()
            .for_each(|(y, out_row): (usize, &mut [u8])| {
                let src_row_off: usize = y * (src_w as usize) * 4;
                for x in 0..(dst_w as usize) {
                    let si: usize = src_row_off + x * 4;
                    let di: usize = x * 4;
                    let a_lin: f32 = if raw[si + 3].is_finite() {
                        raw[si + 3].clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    if mask_zero_alpha && a_lin <= 0.0 {
                        out_row[di] = 0;
                        out_row[di + 1] = 0;
                        out_row[di + 2] = 0;
                        out_row[di + 3] = if flatten_alpha { 255 } else { 0 };
                        continue;
                    }
                    let scale: f32 = if flatten_alpha { a_lin } else { 1.0 };
                    out_row[di] = fast_linear_to_srgb_u8(raw[si] * scale, lut);
                    out_row[di + 1] = fast_linear_to_srgb_u8(raw[si + 1] * scale, lut);
                    out_row[di + 2] = fast_linear_to_srgb_u8(raw[si + 2] * scale, lut);
                    out_row[di + 3] = if flatten_alpha {
                        255
                    } else {
                        (a_lin * 255.0 + 0.5) as u8
                    };
                }
            });
        return;
    }
    let sx_scale: f32 = (src_w as f32) / (dst_w as f32);
    let sy_scale: f32 = (src_h as f32) / (dst_h as f32);
    let sw_i: usize = src_w as usize;
    let sh_i: usize = src_h as usize;
    let max_x: usize = sw_i.saturating_sub(1);
    let max_y: usize = sh_i.saturating_sub(1);
    pixel_slice
        .par_chunks_exact_mut(row_bytes)
        .enumerate()
        .for_each(|(dy, out_row): (usize, &mut [u8])| {
            let fy: f32 = ((dy as f32) + 0.5) * sy_scale - 0.5;
            let y0: usize = fy.floor().max(0.0) as usize;
            let y1: usize = (y0 + 1).min(max_y);
            let wy: f32 = (fy - (y0 as f32)).clamp(0.0, 1.0);
            let wy0: f32 = 1.0 - wy;
            let row0: usize = y0.min(max_y) * sw_i * 4;
            let row1: usize = y1 * sw_i * 4;
            for dx in 0..(dst_w as usize) {
                let fx: f32 = ((dx as f32) + 0.5) * sx_scale - 0.5;
                let x0: usize = fx.floor().max(0.0) as usize;
                let x1: usize = (x0 + 1).min(max_x);
                let wx: f32 = (fx - (x0 as f32)).clamp(0.0, 1.0);
                let wx0: f32 = 1.0 - wx;
                let p00: [f32; 4] =
                    fetch_masked_rgba(raw, row0 + x0.min(max_x) * 4, mask_zero_alpha);
                let p10: [f32; 4] = fetch_masked_rgba(raw, row0 + x1 * 4, mask_zero_alpha);
                let p01: [f32; 4] =
                    fetch_masked_rgba(raw, row1 + x0.min(max_x) * 4, mask_zero_alpha);
                let p11: [f32; 4] = fetch_masked_rgba(raw, row1 + x1 * 4, mask_zero_alpha);
                let w00: f32 = wx0 * wy0;
                let w10: f32 = wx * wy0;
                let w01: f32 = wx0 * wy;
                let w11: f32 = wx * wy;
                let r: f32 = p00[0] * w00 + p10[0] * w10 + p01[0] * w01 + p11[0] * w11;
                let g: f32 = p00[1] * w00 + p10[1] * w10 + p01[1] * w01 + p11[1] * w11;
                let b: f32 = p00[2] * w00 + p10[2] * w10 + p01[2] * w01 + p11[2] * w11;
                let a: f32 =
                    (p00[3] * w00 + p10[3] * w10 + p01[3] * w01 + p11[3] * w11).clamp(0.0, 1.0);
                let scale: f32 = if flatten_alpha { a } else { 1.0 };
                let di: usize = dx * 4;
                out_row[di] = fast_linear_to_srgb_u8(r * scale, lut);
                out_row[di + 1] = fast_linear_to_srgb_u8(g * scale, lut);
                out_row[di + 2] = fast_linear_to_srgb_u8(b * scale, lut);
                out_row[di + 3] = if flatten_alpha {
                    255
                } else {
                    (a * 255.0 + 0.5) as u8
                };
            }
        });
}

/// Paints a compact bottom RGB histogram and 11-zone exposure strip directly into an RGBA8 buffer.
///
/// # Arguments
/// - `&mut [u8]` - Full output RGBA8 buffer containing the preview image in rows `0..ph`.
/// - `u32` - Preview width in pixels.
/// - `u32` - Preview image height in pixels.
/// - `u32` - Scopes footer height in pixels.
/// - `&ImageScopes` - Computed broadcast scopes.
/// - `&[u8; 65536]` - Pre-fetched linear-to-sRGB8 LUT.
fn paint_scopes_strip_rgba8(
    rgba: &mut [u8],
    pw: u32,
    ph: u32,
    strip_h: u32,
    scopes: &ImageScopes,
    lut: &[u8; 65536],
) {
    let zone_h: u32 = 8;
    let hist_h: u32 = strip_h.saturating_sub(zone_h).max(16);
    let bg_r: u8 = fast_linear_to_srgb_u8(0.04, lut);
    let bg_g: u8 = bg_r;
    let bg_b: u8 = fast_linear_to_srgb_u8(0.05, lut);
    let hi_c: u8 = fast_linear_to_srgb_u8(0.75, lut);
    let hists: &[Vec<u32>; 4] = scopes.get_histograms();
    let peak: f32 = hists
        .iter()
        .take(3)
        .flat_map(|h: &Vec<u32>| h.iter().copied())
        .max()
        .unwrap_or(1)
        .max(1) as f32;
    let stride: usize = (pw as usize) * 4;
    for x in 0..pw {
        let bin: usize = ((x as usize) * 255 / (pw.max(2) as usize - 1)).min(255);
        let hr: u32 = ((hists[0][bin] as f32 / peak) * (hist_h as f32)).round() as u32;
        let hg: u32 = ((hists[1][bin] as f32 / peak) * (hist_h as f32)).round() as u32;
        let hb: u32 = ((hists[2][bin] as f32 / peak) * (hist_h as f32)).round() as u32;
        for dy in 0..hist_h {
            let from_bottom: u32 = hist_h - 1 - dy;
            let off: usize = ((ph + dy) as usize) * stride + (x as usize) * 4;
            rgba[off] = if from_bottom < hr { hi_c } else { bg_r };
            rgba[off + 1] = if from_bottom < hg { hi_c } else { bg_g };
            rgba[off + 2] = if from_bottom < hb { hi_c } else { bg_b };
            rgba[off + 3] = 255;
        }
    }
    let zones: [f32; 11] = scopes.get_zones();
    for x in 0..pw {
        let zi: usize = ((x as usize) * 11 / pw.max(1) as usize).min(10);
        let shade: f32 = ColorMath::srgb_to_linear((zi as f32) / 10.0);
        let fill: u32 = (zones[zi].clamp(0.0, 1.0) * (zone_h as f32)).ceil() as u32;
        let active_px: [u8; 4] = [
            fast_linear_to_srgb_u8(0.2 + 0.7 * shade, lut),
            fast_linear_to_srgb_u8(0.4 + 0.5 * shade, lut),
            fast_linear_to_srgb_u8(0.9, lut),
            255,
        ];
        let idle_c: u8 = fast_linear_to_srgb_u8(shade * 0.3, lut);
        let idle_px: [u8; 4] = [idle_c, idle_c, idle_c, 255];
        for dy in 0..zone_h {
            let from_bottom: u32 = zone_h - 1 - dy;
            let y: u32 = ph + hist_h + dy;
            if y < ph + strip_h {
                let off: usize = (y as usize) * stride + (x as usize) * 4;
                let px: [u8; 4] = if from_bottom < fill {
                    active_px
                } else {
                    idle_px
                };
                rgba[off..off + 4].copy_from_slice(&px);
            }
        }
    }
}

/// Encodes an RGBA8 buffer to PNG using fast compression and Sub row filtering.
///
/// # Arguments
/// - `&[u8]` - Tightly packed RGBA8 pixel buffer.
/// - `u32` - Width in pixels.
/// - `u32` - Height in pixels.
///
/// # Returns
/// `Result<Vec<u8>, String>` - Standard PNG file bytes.
fn encode_fast_png_rgba8(rgba: &[u8], width: u32, height: u32) -> Result<Vec<u8>, String> {
    let mut out: Vec<u8> = Vec::with_capacity((width as usize) * (height as usize));
    let encoder: PngEncoder<&mut Vec<u8>> =
        PngEncoder::new_with_quality(&mut out, CompressionType::Fast, FilterType::Sub);
    encoder
        .write_image(rgba, width, height, ColorType::Rgba8.into())
        .map_err(|_| ERR_ENCODE_PREVIEW.to_string())?;
    Ok(out)
}

/// Encodes an RGBA8 buffer (already matte-flattened) to RGB8 JPEG bytes.
///
/// # Arguments
/// - `&[u8]` - Tightly packed RGBA8 pixel buffer.
/// - `u32` - Width in pixels.
/// - `u32` - Height in pixels.
/// - `u8` - JPEG quality (`1..=100`).
///
/// # Returns
/// `Result<Vec<u8>, String>` - Standard JPEG file bytes.
fn encode_fast_jpeg_from_rgba8(
    rgba: &[u8],
    width: u32,
    height: u32,
    quality: u8,
) -> Result<Vec<u8>, String> {
    let count: usize = (width as usize) * (height as usize);
    let mut rgb: Vec<u8> = Vec::with_capacity(count * 3);
    for px in rgba.as_chunks::<4>().0 {
        rgb.push(px[0]);
        rgb.push(px[1]);
        rgb.push(px[2]);
    }
    let mut out: Vec<u8> = Vec::with_capacity(count / 2);
    let encoder: JpegEncoder<&mut Vec<u8>> = JpegEncoder::new_with_quality(&mut out, quality);
    encoder
        .write_image(&rgb, width, height, ColorType::Rgb8.into())
        .map_err(|_| ERR_ENCODE_PREVIEW.to_string())?;
    Ok(out)
}

/// Rasterizes a dedicated 512x288 broadcast scopes PNG directly into RGBA8 from computed [`ImageScopes`].
///
/// # Arguments
/// - `&ImageScopes` - Computed broadcast scopes (`256x128` waveform/parade, `128x128` vectorscope).
///
/// # Returns
/// `Result<Vec<u8>, String>` - Encoded PNG bytes.
pub(crate) fn render_scopes_png_bytes_from_scopes(scopes: &ImageScopes) -> Result<Vec<u8>, String> {
    let lut: &[u8; 65536] = linear_to_srgb_u8_lut();
    let bg_r: u8 = fast_linear_to_srgb_u8(0.03, lut);
    let bg_g: u8 = bg_r;
    let bg_b: u8 = fast_linear_to_srgb_u8(0.04, lut);
    let mut rgba: Vec<u8> = Vec::with_capacity(512 * 288 * 4);
    for _ in 0..(512 * 288) {
        rgba.push(bg_r);
        rgba.push(bg_g);
        rgba.push(bg_b);
        rgba.push(255);
    }
    let hists: &[Vec<u32>; 4] = scopes.get_histograms();
    let peak: f32 = hists
        .iter()
        .take(3)
        .flat_map(|h: &Vec<u32>| h.iter().copied())
        .max()
        .unwrap_or(1)
        .max(1) as f32;
    let bar_hi: u8 = fast_linear_to_srgb_u8(0.8, lut);
    for x in 0..256_u32 {
        let bin: usize = x as usize;
        let hr: u32 = ((hists[0][bin] as f32 / peak) * 124.0).round() as u32;
        let hg: u32 = ((hists[1][bin] as f32 / peak) * 124.0).round() as u32;
        let hb: u32 = ((hists[2][bin] as f32 / peak) * 124.0).round() as u32;
        for y in 0..128_u32 {
            let from_bottom: u32 = 127 - y;
            let r: u8 = if from_bottom < hr { bar_hi } else { bg_r };
            let g: u8 = if from_bottom < hg { bar_hi } else { bg_g };
            let b: u8 = if from_bottom < hb { bar_hi } else { bg_b };
            put_rgba8_512(&mut rgba, x, y, [r, g, b, 255]);
        }
    }
    let wave: &[f32] = scopes.get_waveform();
    for y in 0..128_u32 {
        for x in 0..256_u32 {
            let v: f32 = wave[(y as usize) * 256 + (x as usize)].clamp(0.0, 1.0);
            if v > 0.001 {
                put_rgba8_512(
                    &mut rgba,
                    256 + x,
                    y,
                    [
                        fast_linear_to_srgb_u8(0.1 * v, lut),
                        fast_linear_to_srgb_u8(0.85 * v, lut),
                        fast_linear_to_srgb_u8(0.65 * v, lut),
                        255,
                    ],
                );
            }
        }
    }
    let parade: &[Vec<f32>; 3] = scopes.get_parade();
    for ch in 0..3_usize {
        let x_off: u32 = (ch as u32) * 85;
        for y in 0..128_u32 {
            for dx in 0..85_u32 {
                let sx: usize = ((dx as usize) * 255 / 84).min(255);
                let v: f32 = parade[ch][(y as usize) * 256 + sx].clamp(0.0, 1.0);
                if v > 0.001 {
                    let mut px: [u8; 4] = [bg_r, bg_g, bg_b, 255];
                    px[ch] = fast_linear_to_srgb_u8(0.9 * v, lut);
                    put_rgba8_512(&mut rgba, x_off + dx, 128 + y, px);
                }
            }
        }
    }
    let vec_grid: &[f32] = scopes.get_vectorscope();
    let axis_r: u8 = fast_linear_to_srgb_u8(0.12, lut);
    let axis_b: u8 = fast_linear_to_srgb_u8(0.14, lut);
    for y in 0..128_u32 {
        for x in 0..128_u32 {
            let v: f32 = vec_grid[(y as usize) * 128 + (x as usize)].clamp(0.0, 1.0);
            let px: [u8; 4] = if v > 0.001 {
                [
                    fast_linear_to_srgb_u8(0.2 + 0.7 * v, lut),
                    fast_linear_to_srgb_u8(0.85 * v, lut),
                    fast_linear_to_srgb_u8(0.95 * v, lut),
                    255,
                ]
            } else if x == 64 || y == 64 {
                [axis_r, axis_r, axis_b, 255]
            } else {
                [bg_r, bg_g, bg_b, 255]
            };
            put_rgba8_512(&mut rgba, 320 + x, 128 + y, px);
        }
    }
    let zones: [f32; 11] = scopes.get_zones();
    for x in 0..512_u32 {
        let zi: usize = ((x as usize) * 11 / 512).min(10);
        let shade: f32 = ColorMath::srgb_to_linear((zi as f32) / 10.0);
        let bar_h: u32 = (zones[zi].clamp(0.0, 1.0) * 28.0).ceil() as u32;
        let active_px: [u8; 4] = [
            fast_linear_to_srgb_u8(0.25 + 0.65 * shade, lut),
            fast_linear_to_srgb_u8(0.55 + 0.35 * shade, lut),
            fast_linear_to_srgb_u8(0.95, lut),
            255,
        ];
        let idle_c: u8 = fast_linear_to_srgb_u8(shade * 0.25, lut);
        let idle_px: [u8; 4] = [idle_c, idle_c, idle_c, 255];
        for dy in 0..32_u32 {
            let from_bottom: u32 = 31 - dy;
            let px: [u8; 4] = if from_bottom < bar_h {
                active_px
            } else {
                idle_px
            };
            put_rgba8_512(&mut rgba, x, 256 + dy, px);
        }
    }
    encode_fast_png_rgba8(&rgba, 512, 288)
}

/// Resolves `(session_id, revision, time_bits)` for cache keys without rendering image buffers.
///
/// # Arguments
/// - `&AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `Option<f64>` - Optional video timestamp in seconds.
///
/// # Returns
/// `Result<(String, u64, u64), String>` - Resolved `(session_id, revision, time_bits)`.
pub(crate) fn resolve_cache_identity(
    engine: &AgentEngine,
    sid: Option<&str>,
    time_opt: Option<f64>,
) -> Result<(String, u64, u64), String> {
    let target_sid: String = engine.resolve_session_id(sid)?;
    let entry: &SessionEntry = engine
        .get_sessions()
        .get(&target_sid)
        .ok_or_else(|| ERR_NO_SESSION.to_string())?;
    let tbits: u64 = match entry.get_payload() {
        SessionPayload::Photo(_) => PHOTO_SCOPES_TIME_SENTINEL,
        SessionPayload::Video(vs) => {
            let t: f64 = time_opt.unwrap_or_else(|| vs.get_project().get_playhead_sec());
            t.to_bits()
        }
    };
    Ok((target_sid, entry.get_revision(), tbits))
}

/// Looks up a cached encoded PNG/JPEG preview entry or renders, encodes and caches it on miss.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state holding sessions and preview LRU cache.
/// - `Option<&str>` - Optional session ID.
/// - `u32` - Maximum preview dimension (`16..=2048`).
/// - `&str` - Output format (`"png"` or `"jpeg"`).
/// - `u8` - JPEG quality (`1..=100`).
/// - `bool` - Whether to append a scopes footer overlay.
/// - `Option<f64>` - Optional video timestamp in seconds.
///
/// # Returns
/// `Result<(String, u64, CachedPreviewEntry, bool), String>` - `(session_id, revision, entry, cache_hit)`.
pub(crate) fn get_or_render_preview_entry(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    max_dim: u32,
    format: &str,
    jpeg_quality: u8,
    include_scopes_overlay: bool,
    time_opt: Option<f64>,
) -> Result<(String, u64, CachedPreviewEntry, bool), String> {
    let clamped_dim: u32 = max_dim.clamp(16, 2048);
    let fmt: String = format.to_ascii_lowercase();
    let eff_q: u8 = if fmt == V_JPEG {
        jpeg_quality.clamp(1, 100)
    } else {
        0
    };
    let (target_sid, rev, time_bits): (String, u64, u64) =
        resolve_cache_identity(engine, sid, time_opt)?;
    let key: PreviewCacheKey = (
        target_sid.clone(),
        rev,
        clamped_dim,
        fmt.clone(),
        eff_q,
        include_scopes_overlay,
        time_bits,
    );
    if let Some(hit) = engine.get_cached_preview(&key) {
        return Ok((target_sid, rev, hit, true));
    }
    let cached_scopes: Option<ImageScopes> = if include_scopes_overlay {
        let (_, _, sc): (String, u64, ImageScopes) =
            get_or_compute_scopes(engine, Some(&target_sid), 128, 64, 64, time_opt)?;
        Some(sc)
    } else {
        None
    };
    let (src_w, src_h, out_w, out_h, bytes): (u32, u32, u32, u32, Vec<u8>) =
        if let Some((_, _, view)) = try_borrow_photo_snapshot(engine, Some(&target_sid), None)? {
            let (sw, sh): (u32, u32) = view.dimensions();
            let (ow, oh, enc): (u32, u32, Vec<u8>) = encode_preview_image(
                view.image(),
                view.mask_zero_alpha(),
                clamped_dim,
                &fmt,
                jpeg_quality.clamp(1, 100),
                include_scopes_overlay,
                cached_scopes.as_ref(),
            )?;
            (sw, sh, ow, oh, enc)
        } else {
            let (_, _, source_img): (String, u64, Rgba32FImage) =
                render_snapshot_image(engine, Some(&target_sid), None, time_opt)?;
            let (sw, sh): (u32, u32) = source_img.dimensions();
            let (ow, oh, enc): (u32, u32, Vec<u8>) = encode_preview_image(
                &source_img,
                false,
                clamped_dim,
                &fmt,
                jpeg_quality.clamp(1, 100),
                include_scopes_overlay,
                cached_scopes.as_ref(),
            )?;
            (sw, sh, ow, oh, enc)
        };
    let mime: &str = if fmt == V_JPEG { MIME_JPEG } else { MIME_PNG };
    let encoded_bytes: usize = bytes.len();
    let b64_arc: Arc<String> = Arc::new(encode_base64(&bytes));
    let entry: CachedPreviewEntry = CachedPreviewEntry {
        width: out_w,
        height: out_h,
        source_width: src_w,
        source_height: src_h,
        format: fmt,
        mime_type: mime.to_string(),
        encoded_bytes,
        data_base64: b64_arc,
        last_used_tick: 0,
    };
    engine.insert_cached_preview(key, entry.clone());
    Ok((target_sid, rev, entry, false))
}

/// Returns a zero-copy `Arc<String>` Base64 preview tuple backed by the revision-keyed LRU cache.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `u32` - Maximum preview dimension (`16..=2048`).
/// - `&str` - Output format (`"png"` or `"jpeg"`).
/// - `u8` - JPEG quality (`1..=100`).
/// - `bool` - Whether to append a scopes footer overlay.
/// - `Option<f64>` - Optional video timestamp in seconds.
///
/// # Returns
/// `Result<(u32, u32, String, Arc<String>, bool), String>` - `(width, height, mime_type, base64_arc, cache_hit)`.
pub(crate) fn get_or_render_preview_arc(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    max_dim: u32,
    format: &str,
    jpeg_quality: u8,
    include_scopes_overlay: bool,
    time_opt: Option<f64>,
) -> Result<(u32, u32, String, Arc<String>, bool), String> {
    let (_, _, entry, hit): (String, u64, CachedPreviewEntry, bool) = get_or_render_preview_entry(
        engine,
        sid,
        max_dim,
        format,
        jpeg_quality,
        include_scopes_overlay,
        time_opt,
    )?;
    Ok((
        entry.get_width(),
        entry.get_height(),
        entry.get_mime_type().clone(),
        Arc::clone(entry.get_data_base64()),
        hit,
    ))
}

/// Renders a downscaled PNG preview for an open session using the revision-keyed LRU cache.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `&str` - Session identifier.
/// - `u32` - Maximum preview dimension.
///
/// # Returns
/// `Result<String, String>` - Base64-encoded PNG bytes.
pub(crate) fn render_session_preview_png_base64(
    engine: &mut AgentEngine,
    sid: &str,
    max_dim: u32,
) -> Result<String, String> {
    let (_, _, entry, _): (String, u64, CachedPreviewEntry, bool) =
        get_or_render_preview_entry(engine, Some(sid), max_dim, K_PNG_EXT, 90, false, None)?;
    Ok(entry.get_data_base64().as_ref().clone())
}

/// Renders a broadcast scopes PNG chart for an open session using the revision-keyed LRU cache.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `&str` - Session identifier.
///
/// # Returns
/// `Result<String, String>` - Base64-encoded PNG bytes.
pub(crate) fn render_session_scopes_png_base64(
    engine: &mut AgentEngine,
    sid: &str,
) -> Result<String, String> {
    let (target_sid, rev, time_bits): (String, u64, u64) =
        resolve_cache_identity(engine, Some(sid), None)?;
    let key: ScopesPngCacheKey = (target_sid.clone(), rev, time_bits);
    if let Some(hit) = engine.get_cached_scopes_png(&key) {
        return Ok(hit.as_ref().clone());
    }
    let (_, _, scopes): (String, u64, ImageScopes) =
        get_or_compute_scopes(engine, Some(&target_sid), 256, 128, 128, None)?;
    let bytes: Vec<u8> = render_scopes_png_bytes_from_scopes(&scopes)?;
    let b64_arc: Arc<String> = Arc::new(encode_base64(&bytes));
    engine.insert_cached_scopes_png(key, Arc::clone(&b64_arc));
    Ok(b64_arc.as_ref().clone())
}

/// Executes a closure with mutable access to the resolved photo [`Document`], bumping revision.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine instance.
/// - `Option<&str>` - Requested session ID.
/// - `F` - Mutation closure returning a JSON result value.
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Session ID, new revision and JSON result.
pub(crate) fn mutate_photo<F>(
    engine: &mut AgentEngine,
    requested_sid: Option<&str>,
    op: F,
) -> Result<(Option<String>, u64, Value), String>
where
    F: FnOnce(&mut Document) -> Result<Value, String>,
{
    let sid: String = engine.resolve_session_id(requested_sid)?;
    let entry: &mut SessionEntry = engine
        .get_mut_sessions()
        .get_mut(&sid)
        .ok_or_else(|| ERR_NO_SESSION.to_string())?;
    let val: Value = match entry.get_mut_payload() {
        SessionPayload::Photo(doc) => op(doc)?,
        SessionPayload::Video(_) => return Err(ERR_NOT_PHOTO.to_string()),
    };
    let rev: u64 = entry.bump_revision();
    engine.evict_scopes_for_session(&sid);
    Ok((Some(sid), rev, val))
}

/// Executes a read-only closure against the resolved photo [`Document`].
///
/// # Arguments
/// - `&AgentEngine` - Engine instance.
/// - `Option<&str>` - Requested session ID.
/// - `F` - Inspection closure returning JSON.
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Session ID, current revision and JSON result.
pub(crate) fn read_photo<F>(
    engine: &AgentEngine,
    requested_sid: Option<&str>,
    op: F,
) -> Result<(Option<String>, u64, Value), String>
where
    F: FnOnce(&Document) -> Result<Value, String>,
{
    let sid: String = engine.resolve_session_id(requested_sid)?;
    let entry: &SessionEntry = engine
        .get_sessions()
        .get(&sid)
        .ok_or_else(|| ERR_NO_SESSION.to_string())?;
    let rev: u64 = entry.get_revision();
    let val: Value = match entry.get_payload() {
        SessionPayload::Photo(doc) => op(doc)?,
        SessionPayload::Video(_) => return Err(ERR_NOT_PHOTO.to_string()),
    };
    Ok((Some(sid), rev, val))
}

/// Executes a closure with mutable access to the resolved [`VideoSession`].
///
/// # Arguments
/// - `&mut AgentEngine` - Engine instance.
/// - `Option<&str>` - Requested session ID.
/// - `F` - Mutation closure returning JSON.
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Session ID, synced revision and JSON result.
pub(crate) fn mutate_video<F>(
    engine: &mut AgentEngine,
    requested_sid: Option<&str>,
    op: F,
) -> Result<(Option<String>, u64, Value), String>
where
    F: FnOnce(&mut VideoSession) -> Result<Value, String>,
{
    let sid: String = engine.resolve_session_id(requested_sid)?;
    let entry: &mut SessionEntry = engine
        .get_mut_sessions()
        .get_mut(&sid)
        .ok_or_else(|| ERR_NO_SESSION.to_string())?;
    let (val, vrev): (Value, u64) = match entry.get_mut_payload() {
        SessionPayload::Video(vs) => {
            let v: Value = op(vs)?;
            (v, vs.get_revision())
        }
        SessionPayload::Photo(_) => return Err(ERR_NOT_VIDEO.to_string()),
    };
    entry.set_revision(vrev);
    engine.evict_scopes_for_session(&sid);
    Ok((Some(sid), vrev, val))
}

/// Executes a read-only closure against the resolved [`VideoSession`].
///
/// # Arguments
/// - `&AgentEngine` - Engine instance.
/// - `Option<&str>` - Requested session ID.
/// - `F` - Inspection closure returning JSON.
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Session ID, current revision and JSON result.
pub(crate) fn read_video<F>(
    engine: &AgentEngine,
    requested_sid: Option<&str>,
    op: F,
) -> Result<(Option<String>, u64, Value), String>
where
    F: FnOnce(&VideoSession) -> Result<Value, String>,
{
    let sid: String = engine.resolve_session_id(requested_sid)?;
    let entry: &SessionEntry = engine
        .get_sessions()
        .get(&sid)
        .ok_or_else(|| ERR_NO_SESSION.to_string())?;
    let rev: u64 = entry.get_revision();
    let val: Value = match entry.get_payload() {
        SessionPayload::Video(vs) => op(vs)?,
        SessionPayload::Photo(_) => return Err(ERR_NOT_VIDEO.to_string()),
    };
    Ok((Some(sid), rev, val))
}

/// Parses a [`WorkingColorSpace`] identifier string.
///
/// # Arguments
/// - `Option<&str>` - Optional color space name.
///
/// # Returns
/// `WorkingColorSpace` - Matched working space with `LinearSrgb` default.
pub(crate) fn parse_working_color_space(raw: Option<&str>) -> WorkingColorSpace {
    match raw.unwrap_or(K_LINEAR_SRGB).to_ascii_lowercase().as_str() {
        K_DISPLAY_P3 => WorkingColorSpace::DisplayP3,
        K_ADOBE_RGB => WorkingColorSpace::AdobeRgb,
        K_ACES_CG => WorkingColorSpace::AcesCg,
        K_REC_2020 | K_REC2020_COMPACT => WorkingColorSpace::Rec2020,
        _ => WorkingColorSpace::LinearSrgb,
    }
}
