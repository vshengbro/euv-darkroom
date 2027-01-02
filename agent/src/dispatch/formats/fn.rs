use super::*;

/// Dispatches all 7 commercial Formats I/O, ICC/XMP inspection, RAW preview, PDF/SVG, Animation and EXR tools.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `&str` - Dotted tool identifier.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Tool arguments object.
///
/// # Returns
/// `Option<DispatchOutcome>` - Dispatched result when handled.
pub(crate) fn dispatch_formats(
    engine: &mut AgentEngine,
    tool: &str,
    sid: Option<&str>,
    args: &Value,
) -> Option<DispatchOutcome> {
    match tool {
        TOOL_FORMATS_RAW_PREVIEW => Some(formats_raw_preview(engine, args)),
        TOOL_FORMATS_INSPECT_ICC => Some(formats_inspect_icc(engine, args)),
        TOOL_FORMATS_INSPECT_XMP => Some(formats_inspect_xmp(engine, args)),
        TOOL_FORMATS_EXPORT_PDF => Some(formats_export_pdf(engine, sid, args)),
        TOOL_FORMATS_EXPORT_SVG => Some(formats_export_svg(engine, sid, args)),
        TOOL_FORMATS_EXPORT_ANIMATION => Some(formats_export_animation(engine, sid, args)),
        TOOL_FORMATS_ENCODE_EXR => Some(formats_encode_exr(engine, sid, args)),
        _ => None,
    }
}

/// Extracts and decodes an embedded RAW preview thumbnail without full sensor demosaicing.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `&Value` - Arguments (`path`, optional `max_edge`, `output_session_id`, `include_base64`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Thumbnail dimensions, bytes and optional session/base64.
fn formats_raw_preview(
    engine: &mut AgentEngine,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let path: &str = req_str(args, K_PATH)?;
    let max_edge: u32 = opt_u32(args, K_MAX_EDGE, 512).clamp(16, 4096);
    let output_sid_opt: Option<String> = opt_str(args, K_OUTPUT_SESSION).map(str::to_string);
    let include_b64: bool = opt_bool(args, K_INCLUDE_BASE64, output_sid_opt.is_none());
    let bytes: Vec<u8> = read_sandboxed_file(engine.get_sandbox(), path)?;
    let thumb_len: usize = Formats::extract_raw_thumbnail(&bytes).map_or(0, |b: Vec<u8>| b.len());
    let img: Rgba32FImage = Formats::decode_raw_thumbnail(&bytes, max_edge)?;
    let (w, h): (u32, u32) = img.dimensions();
    let mut out: Map<String, Value> = Map::new();
    out.insert(K_WIDTH.to_string(), Value::from(w));
    out.insert(K_HEIGHT.to_string(), Value::from(h));
    out.insert(K_THUMBNAIL_BYTES.to_string(), Value::from(thumb_len));
    if include_b64 {
        let (_, _, png_bytes): (u32, u32, Vec<u8>) =
            encode_preview_image(&img, false, max_edge, K_PNG_EXT, 90, false, None)?;
        out.insert(K_MIME_TYPE.to_string(), Value::String(MIME_PNG.to_string()));
        out.insert(
            K_DATA_BASE64.to_string(),
            Value::String(encode_base64(&png_bytes)),
        );
    }
    if let Some(target_sid) = output_sid_opt {
        let doc: Document = Document::new(img)?;
        engine.check_session_budget(&target_sid, sandbox::estimate_document_bytes(&doc))?;
        engine.attach_photo(target_sid.clone(), doc);
        if let Some(entry) = engine.get_mut_sessions().get_mut(&target_sid) {
            entry.set_source_path(Some(path.to_string()));
        }
        out.insert(
            KEY_SESSION_ID.to_string(),
            Value::String(target_sid.clone()),
        );
        return Ok((Some(target_sid), 0, Value::Object(out)));
    }
    Ok((None, 0, Value::Object(out)))
}

/// Extracts and parses an ICC v2/v4 color profile from an image or standalone `.icc`/`.icm` file.
///
/// # Arguments
/// - `&AgentEngine` - Engine state.
/// - `&Value` - Arguments (`path`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Parsed [`IccProfileInfo`] JSON.
fn formats_inspect_icc(
    engine: &AgentEngine,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let path: &str = req_str(args, K_PATH)?;
    let bytes: Vec<u8> = read_sandboxed_file(engine.get_sandbox(), path)?;
    let ext: String = Path::new(path)
        .extension()
        .and_then(OsStr::to_str)
        .unwrap_or("")
        .to_ascii_lowercase();
    let icc_bytes: Vec<u8> = if ext == EXT_ICC || ext == EXT_ICM {
        bytes
    } else {
        Formats::extract_icc_profile(&bytes, &ext).ok_or_else(|| ERR_NO_ICC.to_string())?
    };
    let info: IccProfileInfo = Formats::inspect_icc_profile(&icc_bytes)?;
    let mut out: Map<String, Value> = Map::new();
    out.insert(K_PATH.to_string(), Value::String(path.to_string()));
    out.insert(K_ICC_BYTES.to_string(), Value::from(icc_bytes.len()));
    out.insert(K_ICC.to_string(), to_value(&info).unwrap_or(Value::Null));
    Ok((None, 0, Value::Object(out)))
}

/// Extracts and parses an Adobe XMP sidecar or embedded XMP packet.
///
/// # Arguments
/// - `&AgentEngine` - Engine state.
/// - `&Value` - Arguments (`path`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Parsed [`XmpSidecar`] and raw XML string.
fn formats_inspect_xmp(
    engine: &AgentEngine,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let path: &str = req_str(args, K_PATH)?;
    let bytes: Vec<u8> = read_sandboxed_file(engine.get_sandbox(), path)?;
    let ext: String = Path::new(path)
        .extension()
        .and_then(OsStr::to_str)
        .unwrap_or("")
        .to_ascii_lowercase();
    let xml: String = if ext == EXT_XMP {
        String::from_utf8(bytes).map_err(|_| ERR_INVALID_UTF8.to_string())?
    } else {
        Formats::extract_xmp(&bytes).ok_or_else(|| ERR_NO_XMP.to_string())?
    };
    let sidecar: XmpSidecar = XmpSidecar::parse(&xml)?;
    let mut out: Map<String, Value> = Map::new();
    out.insert(K_PATH.to_string(), Value::String(path.to_string()));
    out.insert(
        K_SIDECAR.to_string(),
        to_value(&sidecar).unwrap_or(Value::Null),
    );
    out.insert(K_XMP_XML.to_string(), Value::String(xml));
    Ok((None, 0, Value::Object(out)))
}

/// Exports the rendered photo session composite as a standalone PDF file.
///
/// # Arguments
/// - `&AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`output_path`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Exported path and byte count.
fn formats_export_pdf(
    engine: &AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let output_path: &str = req_str(args, K_OUTPUT_PATH)?;
    let _: PathBuf = engine.get_sandbox().validate_write_path(output_path)?;
    read_photo(engine, sid, |doc: &Document| {
        let rendered: Rgba32FImage = doc.render();
        let bytes: Vec<u8> = Formats::encode_pdf(&rendered)?;
        write_sandboxed_file(engine.get_sandbox(), output_path, &bytes)?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(
            K_OUTPUT_PATH.to_string(),
            Value::String(output_path.to_string()),
        );
        out.insert(K_BYTES.to_string(), Value::from(bytes.len()));
        Ok(Value::Object(out))
    })
}

/// Exports the rendered photo session composite as a standalone SVG file.
///
/// # Arguments
/// - `&AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`output_path`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Exported path and byte count.
fn formats_export_svg(
    engine: &AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let output_path: &str = req_str(args, K_OUTPUT_PATH)?;
    let _: PathBuf = engine.get_sandbox().validate_write_path(output_path)?;
    read_photo(engine, sid, |doc: &Document| {
        let rendered: Rgba32FImage = doc.render();
        let bytes: Vec<u8> = Formats::encode_svg(&rendered)?;
        write_sandboxed_file(engine.get_sandbox(), output_path, &bytes)?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(
            K_OUTPUT_PATH.to_string(),
            Value::String(output_path.to_string()),
        );
        out.insert(K_BYTES.to_string(), Value::from(bytes.len()));
        Ok(Value::Object(out))
    })
}

/// Encodes all photo document layers as an Animated GIF or APNG file.
///
/// # Arguments
/// - `&AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`output_path`, `format`, `delay_ms`, `delays_ms`, `loop_count`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Frame count, path and byte count.
fn formats_export_animation(
    engine: &AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let output_path: &str = req_str(args, K_OUTPUT_PATH)?;
    let _: PathBuf = engine.get_sandbox().validate_write_path(output_path)?;
    let format: String = opt_str(args, K_FORMAT)
        .unwrap_or(EXT_GIF)
        .to_ascii_lowercase();
    let default_delay: u32 = opt_u32(args, K_DELAY_MS, 100);
    let delays: Vec<u32> = match args.get(K_DELAYS_MS) {
        Some(v) => validation::deserialize_at(v, K_DELAYS_MS)?,
        None => Vec::new(),
    };
    let loop_count: u32 = opt_u32(args, K_LOOP_COUNT, 0);
    read_photo(engine, sid, |doc: &Document| {
        let refs: Vec<&Rgba32FImage> = doc.images();
        if refs.is_empty() {
            return Err(ERR_NEED_LAYERS.to_string());
        }
        let mut frames: Vec<AnimationFrame> = Vec::with_capacity(refs.len());
        for (idx, img) in refs.into_iter().enumerate() {
            let delay: u32 = delays.get(idx).copied().unwrap_or(default_delay);
            frames.push(AnimationFrame::new(img.clone(), delay)?);
        }
        let bytes: Vec<u8> = Formats::encode_animation(&frames, &format, loop_count)?;
        write_sandboxed_file(engine.get_sandbox(), output_path, &bytes)?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(
            K_OUTPUT_PATH.to_string(),
            Value::String(output_path.to_string()),
        );
        out.insert(K_FORMAT.to_string(), Value::String(format));
        out.insert(K_FRAMES.to_string(), Value::from(frames.len()));
        out.insert(K_BYTES.to_string(), Value::from(bytes.len()));
        Ok(Value::Object(out))
    })
}

/// Encodes the rendered photo composite as a 16-bit half-float or 32-bit float OpenEXR file.
///
/// # Arguments
/// - `&AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`output_path`, `bit_depth`, `color_space`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Output path, bit depth and byte count.
fn formats_encode_exr(
    engine: &AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let output_path: &str = req_str(args, K_OUTPUT_PATH)?;
    let _: PathBuf = engine.get_sandbox().validate_write_path(output_path)?;
    let depth_str: &str = opt_str(args, K_BIT_DEPTH).unwrap_or(V_FLOAT16);
    let bit_depth: ExportBitDepth = if depth_str == V_FLOAT32 {
        ExportBitDepth::Float32
    } else {
        ExportBitDepth::Float16
    };
    let color_space: WorkingColorSpace = parse_working_color_space(opt_str(args, K_COLOR_SPACE));
    let mut opts: ExportOptions = ExportOptions::default();
    opts.set_bit_depth(bit_depth).set_color_space(color_space);
    read_photo(engine, sid, |doc: &Document| {
        let rendered: Rgba32FImage = doc.render();
        let bytes: Vec<u8> = Formats::encode_with_options(&rendered, EXT_EXR, &opts)?;
        write_sandboxed_file(engine.get_sandbox(), output_path, &bytes)?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(
            K_OUTPUT_PATH.to_string(),
            Value::String(output_path.to_string()),
        );
        out.insert(
            K_BIT_DEPTH.to_string(),
            Value::String(depth_str.to_string()),
        );
        out.insert(K_BYTES.to_string(), Value::from(bytes.len()));
        Ok(Value::Object(out))
    })
}
