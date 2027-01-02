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

/// Downscales an RGBA32F image to fit `max_dim`, optionally appends a visual scopes strip, and encodes PNG/JPEG bytes.
///
/// # Arguments
/// - `&Rgba32FImage` - Rendered linear image.
/// - `u32` - Maximum width or height after downscaling.
/// - `&str` - Output format (`"png"` or `"jpeg"`).
/// - `u8` - JPEG quality (`1..=100`).
/// - `bool` - Whether to append a visual RGB histogram and 11-zone scopes strip.
///
/// # Returns
/// `Result<(u32, u32, Vec<u8>), String>` - Output dimensions and encoded image bytes.
pub(crate) fn encode_preview_image(
    source: &Rgba32FImage,
    max_dim: u32,
    format: &str,
    jpeg_quality: u8,
    include_scopes_overlay: bool,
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
    let resized: Rgba32FImage = if dst_w != src_w || dst_h != src_h {
        Resampler::resize(source, dst_w, dst_h, ResampleFilter::Bilinear)?
    } else {
        source.clone()
    };
    let final_img: Rgba32FImage = if include_scopes_overlay {
        let scopes: ImageScopes = Develop::compute_scopes(source, 128, 64, 64);
        compose_preview_with_scopes_strip(&resized, &scopes)
    } else {
        resized
    };
    let (out_w, out_h): (u32, u32) = final_img.dimensions();
    let mut opts: ExportOptions = ExportOptions::default();
    opts.set_bit_depth(ExportBitDepth::Bits8)
        .set_jpeg_quality(jpeg_quality.clamp(1, 100))
        .set_flatten_alpha(format == V_JPEG);
    let bytes: Vec<u8> = Formats::encode_with_options(&final_img, format, &opts)?;
    Ok((out_w, out_h, bytes))
}

/// Appends a compact bottom scopes bar (RGB histogram + 11-zone exposure strip) beneath a preview frame.
///
/// # Arguments
/// - `&Rgba32FImage` - Downscaled preview image.
/// - `&ImageScopes` - Computed broadcast scopes of the source frame.
///
/// # Returns
/// `Rgba32FImage` - Combined preview image with visual scopes footer.
fn compose_preview_with_scopes_strip(preview: &Rgba32FImage, scopes: &ImageScopes) -> Rgba32FImage {
    let (pw, ph): (u32, u32) = preview.dimensions();
    let strip_h: u32 = (ph / 3).clamp(32, 96);
    let zone_h: u32 = 8;
    let hist_h: u32 = strip_h.saturating_sub(zone_h).max(16);
    let mut out: Rgba32FImage =
        Rgba32FImage::from_pixel(pw, ph + strip_h, Rgba([0.04, 0.04, 0.05, 1.0]));
    for y in 0..ph {
        for x in 0..pw {
            out.put_pixel(x, y, *preview.get_pixel(x, y));
        }
    }
    let hists: &[Vec<u32>; 4] = scopes.get_histograms();
    let peak: f32 = hists
        .iter()
        .take(3)
        .flat_map(|h: &Vec<u32>| h.iter().copied())
        .max()
        .unwrap_or(1)
        .max(1) as f32;
    for x in 0..pw {
        let bin: usize = ((x as usize) * 255 / (pw.max(2) as usize - 1)).min(255);
        let hr: u32 = ((hists[0][bin] as f32 / peak) * (hist_h as f32)).round() as u32;
        let hg: u32 = ((hists[1][bin] as f32 / peak) * (hist_h as f32)).round() as u32;
        let hb: u32 = ((hists[2][bin] as f32 / peak) * (hist_h as f32)).round() as u32;
        for dy in 0..hist_h {
            let from_bottom: u32 = hist_h - 1 - dy;
            let r: f32 = if from_bottom < hr { 0.75 } else { 0.04 };
            let g: f32 = if from_bottom < hg { 0.75 } else { 0.04 };
            let b: f32 = if from_bottom < hb { 0.75 } else { 0.05 };
            out.put_pixel(x, ph + dy, Rgba([r, g, b, 1.0]));
        }
    }
    let zones: [f32; 11] = scopes.get_zones();
    for x in 0..pw {
        let zi: usize = ((x as usize) * 11 / pw.max(1) as usize).min(10);
        let shade: f32 = ColorMath::srgb_to_linear((zi as f32) / 10.0);
        let fill: u32 = (zones[zi].clamp(0.0, 1.0) * (zone_h as f32)).ceil() as u32;
        for dy in 0..zone_h {
            let from_bottom: u32 = zone_h - 1 - dy;
            let px: [f32; 4] = if from_bottom < fill {
                [0.2 + 0.7 * shade, 0.4 + 0.5 * shade, 0.9, 1.0]
            } else {
                [shade * 0.3, shade * 0.3, shade * 0.3, 1.0]
            };
            out.put_pixel(x, ph + hist_h + dy, Rgba(px));
        }
    }
    out
}

/// Rasterizes a dedicated 512x288 broadcast scopes PNG (Histogram, Waveform, RGB Parade, Vectorscope, 11-Zone bar).
///
/// # Arguments
/// - `&Rgba32FImage` - Rendered source photo or video frame.
///
/// # Returns
/// `Result<Vec<u8>, String>` - Encoded PNG bytes.
pub(crate) fn render_scopes_png_bytes(source: &Rgba32FImage) -> Result<Vec<u8>, String> {
    let scopes: ImageScopes = Develop::compute_scopes(source, 256, 128, 128);
    let mut canvas: Rgba32FImage =
        Rgba32FImage::from_pixel(512, 288, Rgba([0.03, 0.03, 0.04, 1.0]));
    let hists: &[Vec<u32>; 4] = scopes.get_histograms();
    let peak: f32 = hists
        .iter()
        .take(3)
        .flat_map(|h: &Vec<u32>| h.iter().copied())
        .max()
        .unwrap_or(1)
        .max(1) as f32;
    for x in 0..256_u32 {
        let bin: usize = x as usize;
        let hr: u32 = ((hists[0][bin] as f32 / peak) * 124.0).round() as u32;
        let hg: u32 = ((hists[1][bin] as f32 / peak) * 124.0).round() as u32;
        let hb: u32 = ((hists[2][bin] as f32 / peak) * 124.0).round() as u32;
        for y in 0..128_u32 {
            let from_bottom: u32 = 127 - y;
            let r: f32 = if from_bottom < hr { 0.8 } else { 0.03 };
            let g: f32 = if from_bottom < hg { 0.8 } else { 0.03 };
            let b: f32 = if from_bottom < hb { 0.8 } else { 0.04 };
            canvas.put_pixel(x, y, Rgba([r, g, b, 1.0]));
        }
    }
    let wave: &[f32] = scopes.get_waveform();
    for y in 0..128_u32 {
        for x in 0..256_u32 {
            let v: f32 = wave[(y as usize) * 256 + (x as usize)].clamp(0.0, 1.0);
            if v > 0.001 {
                canvas.put_pixel(256 + x, y, Rgba([0.1 * v, 0.85 * v, 0.65 * v, 1.0]));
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
                    let mut rgb: [f32; 4] = [0.03, 0.03, 0.04, 1.0];
                    rgb[ch] = 0.9 * v;
                    canvas.put_pixel(x_off + dx, 128 + y, Rgba(rgb));
                }
            }
        }
    }
    let vec_grid: &[f32] = scopes.get_vectorscope();
    for y in 0..128_u32 {
        for x in 0..128_u32 {
            let v: f32 = vec_grid[(y as usize) * 128 + (x as usize)].clamp(0.0, 1.0);
            let px: [f32; 4] = if v > 0.001 {
                [0.2 + 0.7 * v, 0.85 * v, 0.95 * v, 1.0]
            } else if x == 64 || y == 64 {
                [0.12, 0.12, 0.14, 1.0]
            } else {
                [0.03, 0.03, 0.04, 1.0]
            };
            canvas.put_pixel(320 + x, 128 + y, Rgba(px));
        }
    }
    let zones: [f32; 11] = scopes.get_zones();
    for x in 0..512_u32 {
        let zi: usize = ((x as usize) * 11 / 512).min(10);
        let shade: f32 = ColorMath::srgb_to_linear((zi as f32) / 10.0);
        let bar_h: u32 = (zones[zi].clamp(0.0, 1.0) * 28.0).ceil() as u32;
        for dy in 0..32_u32 {
            let from_bottom: u32 = 31 - dy;
            let px: [f32; 4] = if from_bottom < bar_h {
                [0.25 + 0.65 * shade, 0.55 + 0.35 * shade, 0.95, 1.0]
            } else {
                [shade * 0.25, shade * 0.25, shade * 0.25, 1.0]
            };
            canvas.put_pixel(x, 256 + dy, Rgba(px));
        }
    }
    let mut opts: ExportOptions = ExportOptions::default();
    opts.set_bit_depth(ExportBitDepth::Bits8);
    Formats::encode_with_options(&canvas, K_PNG_EXT, &opts)
}

/// Renders a downscaled PNG preview for an open session and returns standard Base64 (used by MCP resources).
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
    let (_, _, img): (String, u64, Rgba32FImage) =
        render_snapshot_image(engine, Some(sid), None, None)?;
    let (_, _, bytes): (u32, u32, Vec<u8>) =
        encode_preview_image(&img, max_dim, K_PNG_EXT, 90, false)?;
    Ok(encode_base64(&bytes))
}

/// Renders a broadcast scopes PNG chart for an open session and returns standard Base64 (used by MCP resources).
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
    let (_, _, img): (String, u64, Rgba32FImage) =
        render_snapshot_image(engine, Some(sid), None, None)?;
    let bytes: Vec<u8> = render_scopes_png_bytes(&img)?;
    Ok(encode_base64(&bytes))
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
    Ok((Some(sid), vrev, val))
}
