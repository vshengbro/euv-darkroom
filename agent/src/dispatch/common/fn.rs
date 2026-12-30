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

/// Reads bytes from a local file path on non-WASM targets.
///
/// # Arguments
/// - `&str` - Local file path.
///
/// # Returns
/// `Result<Vec<u8>, String>` - File contents or error.
pub(crate) fn read_local_file(path: &str) -> Result<Vec<u8>, String> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        fs::read(path).map_err(|_| format!("{ERR_IO_READ}: {path}"))
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _: &str = path;
        Err(ERR_IO_UNAVAILABLE.to_string())
    }
}

/// Writes bytes to a local file path on non-WASM targets.
///
/// # Arguments
/// - `&str` - Local file path.
/// - `&[u8]` - File bytes to write.
///
/// # Returns
/// `Result<(), String>` - Success or error.
pub(crate) fn write_local_file(path: &str, bytes: &[u8]) -> Result<(), String> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        fs::write(path, bytes).map_err(|_| format!("{ERR_IO_WRITE}: {path}"))
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _: (&str, &[u8]) = (path, bytes);
        Err(ERR_IO_UNAVAILABLE.to_string())
    }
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
