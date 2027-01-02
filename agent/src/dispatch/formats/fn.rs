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
        TOOL_FORMATS_ENCODE_DNG => Some(formats_encode_dng(engine, sid, args)),
        TOOL_FORMATS_ENCODE_TIFF_MULTIPAGE => {
            Some(formats_encode_tiff_multipage(engine, sid, args))
        }
        TOOL_FORMATS_DECODE_TIFF_MULTIPAGE => {
            Some(formats_decode_tiff_multipage(engine, sid, args))
        }
        TOOL_FORMATS_INSPECT_BIGTIFF => Some(formats_inspect_bigtiff(engine, args)),
        TOOL_FORMATS_INSPECT_ISOBMFF => Some(formats_inspect_isobmff(engine, args)),
        TOOL_FORMATS_ENCODE_CMYK_TIFF => Some(formats_encode_cmyk_tiff(engine, sid, args)),
        TOOL_FORMATS_ENCODE_PSD_ICC => Some(formats_encode_psd_icc(engine, sid, args)),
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

/// Encodes all photo document layers as an Animated GIF, APNG, or Animated WebP file.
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
/// - `&Value` - Arguments (`output_path`, `bit_depth`, `compression`, `color_space`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Output path, bit depth, compression and byte count.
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
    let compression: ExrCompression = match args.get(K_COMPRESSION) {
        Some(v) => validation::deserialize_at(v, K_COMPRESSION)?,
        None => ExrCompression::Zip,
    };
    let comp_label: &str = opt_str(args, K_COMPRESSION).unwrap_or(V_EXR_ZIP);
    let color_space: WorkingColorSpace = parse_working_color_space(opt_str(args, K_COLOR_SPACE));
    let mut opts: ExportOptions = ExportOptions::default();
    opts.set_bit_depth(bit_depth)
        .set_exr_compression(compression)
        .set_color_space(color_space);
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
        out.insert(
            K_COMPRESSION.to_string(),
            Value::String(comp_label.to_string()),
        );
        out.insert(K_BYTES.to_string(), Value::from(bytes.len()));
        Ok(Value::Object(out))
    })
}

/// Encodes the rendered photo composite as a 16-bit Linear Adobe DNG 1.4 archival file.
///
/// # Arguments
/// - `&AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`output_path`, `options`, `inherit_source_metadata`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Output path, dimensions and byte count.
fn formats_encode_dng(
    engine: &AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let output_path: &str = req_str(args, K_OUTPUT_PATH)?;
    let _: PathBuf = engine.get_sandbox().validate_write_path(output_path)?;
    let inherit_meta: bool = opt_bool(args, K_INHERIT_SOURCE_META, false);
    let target_sid: String = engine.resolve_session_id(sid)?;
    let mut base_opts: DngEncodeOptions = DngEncodeOptions::default();
    if inherit_meta
        && let Some(src_path) = engine
            .get_sessions()
            .get(&target_sid)
            .and_then(SessionEntry::source_path)
        && let Ok(src_bytes) = read_sandboxed_file(engine.get_sandbox(), src_path)
    {
        let ext: String = Path::new(src_path)
            .extension()
            .and_then(OsStr::to_str)
            .unwrap_or("")
            .to_ascii_lowercase();
        let meta: MediaMetadata = Formats::inspect_metadata(&src_bytes, &ext);
        base_opts = DngEncodeOptions::from_metadata(&meta);
    }
    let opts: DngEncodeOptions = match args.get(K_OPTIONS) {
        Some(v) => {
            if inherit_meta {
                let mut merged: Value = to_value(&base_opts).unwrap_or(Value::Null);
                if let (Some(base_map), Some(patch_map)) = (merged.as_object_mut(), v.as_object()) {
                    for (k, pv) in patch_map {
                        base_map.insert(k.clone(), pv.clone());
                    }
                }
                validation::deserialize_at(&merged, K_OPTIONS)?
            } else {
                validation::deserialize_with_defaults(v, K_OPTIONS)?
            }
        }
        None => base_opts,
    };
    read_photo(engine, Some(&target_sid), |doc: &Document| {
        let rendered: Rgba32FImage = doc.render();
        let (w, h): (u32, u32) = rendered.dimensions();
        let bytes: Vec<u8> = Formats::encode_dng(&rendered, &opts)?;
        write_sandboxed_file(engine.get_sandbox(), output_path, &bytes)?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(
            K_OUTPUT_PATH.to_string(),
            Value::String(output_path.to_string()),
        );
        out.insert(K_WIDTH.to_string(), Value::from(w));
        out.insert(K_HEIGHT.to_string(), Value::from(h));
        out.insert(K_BYTES.to_string(), Value::from(bytes.len()));
        Ok(Value::Object(out))
    })
}

/// Encodes photo document layers or multiple photo sessions into a multi-page TIFF 6.0 file.
///
/// # Arguments
/// - `&AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`output_path`, `source_session_ids`, `bit_depth`, `compression`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Output path, page count, byte count and encoding settings.
fn formats_encode_tiff_multipage(
    engine: &AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let output_path: &str = req_str(args, K_OUTPUT_PATH)?;
    let _: PathBuf = engine.get_sandbox().validate_write_path(output_path)?;
    let depth_str: &str = opt_str(args, K_BIT_DEPTH).unwrap_or(V_BITS16);
    let bit_depth: ExportBitDepth = match depth_str {
        V_BITS8 => ExportBitDepth::Bits8,
        V_FLOAT32 => ExportBitDepth::Float32,
        _ => ExportBitDepth::Bits16,
    };
    let compression: TiffCompression = match args.get(K_COMPRESSION) {
        Some(v) => validation::deserialize_at(v, K_COMPRESSION)?,
        None => TiffCompression::Deflate,
    };
    let comp_label: &str = opt_str(args, K_COMPRESSION).unwrap_or(V_DEFLATE);
    let (res_sid, rev, pages): (Option<String>, u64, Vec<Rgba32FImage>) =
        if let Some(raw_sids) = args.get(K_SOURCE_SESSION_IDS) {
            let sids: Vec<String> = validation::deserialize_at(raw_sids, K_SOURCE_SESSION_IDS)?;
            let mut imgs: Vec<Rgba32FImage> = Vec::with_capacity(sids.len());
            for item_sid in &sids {
                let doc: &Document = engine
                    .photo_document(item_sid)
                    .ok_or_else(|| ERR_NO_SESSION.to_string())?;
                imgs.push(doc.render());
            }
            (None, 0, imgs)
        } else {
            let target_sid: String = engine.resolve_session_id(sid)?;
            let entry: &SessionEntry = engine
                .get_sessions()
                .get(&target_sid)
                .ok_or_else(|| ERR_NO_SESSION.to_string())?;
            let r: u64 = entry.get_revision();
            let doc: &Document = match entry.get_payload() {
                SessionPayload::Photo(d) => d,
                SessionPayload::Video(_) => return Err(ERR_NOT_PHOTO.to_string()),
            };
            let imgs: Vec<Rgba32FImage> = doc.images().into_iter().cloned().collect();
            (Some(target_sid), r, imgs)
        };
    if pages.is_empty() {
        return Err(ERR_NEED_LAYERS.to_string());
    }
    let bytes: Vec<u8> = Formats::encode_tiff_multipage(&pages, bit_depth, compression)?;
    write_sandboxed_file(engine.get_sandbox(), output_path, &bytes)?;
    let mut out: Map<String, Value> = Map::new();
    out.insert(
        K_OUTPUT_PATH.to_string(),
        Value::String(output_path.to_string()),
    );
    out.insert(K_PAGES.to_string(), Value::from(pages.len()));
    out.insert(K_BYTES.to_string(), Value::from(bytes.len()));
    out.insert(
        K_BIT_DEPTH.to_string(),
        Value::String(depth_str.to_string()),
    );
    out.insert(
        K_COMPRESSION.to_string(),
        Value::String(comp_label.to_string()),
    );
    Ok((res_sid, rev, Value::Object(out)))
}

/// Decodes all pages of a multi-page TIFF file into layers of one photo session or separate sessions.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional explicit target session ID or prefix.
/// - `&Value` - Arguments (`path`, `mode`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Page summary and attached session ID(s).
fn formats_decode_tiff_multipage(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let path: &str = req_str(args, K_PATH)?;
    let mode: &str = opt_str(args, K_MODE).unwrap_or(V_MODE_LAYERS);
    let bytes: Vec<u8> = read_sandboxed_file(engine.get_sandbox(), path)?;
    let mut pages: Vec<Rgba32FImage> = Formats::decode_tiff_multipage(&bytes)?;
    if pages.is_empty() {
        return Err(ERR_EMPTY_TIFF_PAGES.to_string());
    }
    let page_summaries: Vec<Value> = pages
        .iter()
        .enumerate()
        .map(|(idx, img): (usize, &Rgba32FImage)| {
            let (w, h): (u32, u32) = img.dimensions();
            let mut m: Map<String, Value> = Map::new();
            m.insert(K_INDEX.to_string(), Value::from(idx));
            m.insert(K_WIDTH.to_string(), Value::from(w));
            m.insert(K_HEIGHT.to_string(), Value::from(h));
            Value::Object(m)
        })
        .collect();
    let first_dims: (u32, u32) = pages[0].dimensions();
    let uniform_dims: bool = pages
        .iter()
        .all(|p: &Rgba32FImage| p.dimensions() == first_dims);
    let base_sid: String = sid
        .map(str::to_string)
        .unwrap_or_else(|| engine.allocate_session_id(PREFIX_MULTIPAGE_SESSION));
    if mode != V_MODE_SESSIONS && uniform_dims {
        let first: Rgba32FImage = pages.remove(0);
        let mut doc: Document = Document::new(first)?;
        for (idx, img) in pages.into_iter().enumerate() {
            doc.edit(Edit::Add(
                format!("{PREFIX_MULTIPAGE_LAYER}{}", idx + 2),
                img,
            ))?;
        }
        engine.check_session_budget(&base_sid, sandbox::estimate_document_bytes(&doc))?;
        engine.attach_photo(base_sid.clone(), doc);
        if let Some(entry) = engine.get_mut_sessions().get_mut(&base_sid) {
            entry.set_source_path(Some(path.to_string()));
        }
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_PATH.to_string(), Value::String(path.to_string()));
        out.insert(K_PAGE_COUNT.to_string(), Value::from(page_summaries.len()));
        out.insert(K_PAGES.to_string(), Value::Array(page_summaries));
        out.insert(KEY_SESSION_ID.to_string(), Value::String(base_sid.clone()));
        return Ok((Some(base_sid), 0, Value::Object(out)));
    }
    let mut staged: Vec<(String, Document)> = Vec::with_capacity(pages.len());
    for (idx, img) in pages.into_iter().enumerate() {
        let page_sid: String = format!("{base_sid}_{idx}");
        let doc: Document = Document::new(img)?;
        staged.push((page_sid, doc));
    }
    let budget_items: Vec<(&str, usize)> = staged
        .iter()
        .map(|(id, doc): &(String, Document)| (id.as_str(), sandbox::estimate_document_bytes(doc)))
        .collect();
    engine.check_multi_session_budget(&budget_items)?;
    let mut created_ids: Vec<Value> = Vec::with_capacity(staged.len());
    let first_id: String = staged[0].0.clone();
    for (page_sid, doc) in staged {
        engine.attach_photo(page_sid.clone(), doc);
        if let Some(entry) = engine.get_mut_sessions().get_mut(&page_sid) {
            entry.set_source_path(Some(path.to_string()));
        }
        created_ids.push(Value::String(page_sid));
    }
    engine.set_active_session(Some(first_id.clone()));
    let mut out: Map<String, Value> = Map::new();
    out.insert(K_PATH.to_string(), Value::String(path.to_string()));
    out.insert(K_PAGE_COUNT.to_string(), Value::from(page_summaries.len()));
    out.insert(K_PAGES.to_string(), Value::Array(page_summaries));
    out.insert(K_SESSION_IDS.to_string(), Value::Array(created_ids));
    Ok((Some(first_id), 0, Value::Object(out)))
}

/// Inspects a BigTIFF (`version = 43`) 64-bit header and IFD chain with zero pixel allocation.
///
/// # Arguments
/// - `&AgentEngine` - Engine state.
/// - `&Value` - Arguments (`path`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Parsed [`BigTiffInfo`] JSON.
fn formats_inspect_bigtiff(
    engine: &AgentEngine,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let path: &str = req_str(args, K_PATH)?;
    let bytes: Vec<u8> = read_sandboxed_file(engine.get_sandbox(), path)?;
    let info: BigTiffInfo = Formats::inspect_bigtiff(&bytes)?;
    let mut out: Map<String, Value> = Map::new();
    out.insert(K_PATH.to_string(), Value::String(path.to_string()));
    out.insert(K_BYTES.to_string(), Value::from(bytes.len()));
    out.insert(K_INFO.to_string(), to_value(&info).unwrap_or(Value::Null));
    Ok((None, 0, Value::Object(out)))
}

/// Inspects an AVIF, HEIC, or HEIF ISOBMFF container without decoding compressed pixel bitstreams.
///
/// # Arguments
/// - `&AgentEngine` - Engine state.
/// - `&Value` - Arguments (`path`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Parsed [`IsobmffInfo`] JSON.
fn formats_inspect_isobmff(
    engine: &AgentEngine,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let path: &str = req_str(args, K_PATH)?;
    let bytes: Vec<u8> = read_sandboxed_file(engine.get_sandbox(), path)?;
    let info: IsobmffInfo = Formats::inspect_isobmff(&bytes)?;
    let mut out: Map<String, Value> = Map::new();
    out.insert(K_PATH.to_string(), Value::String(path.to_string()));
    out.insert(K_BYTES.to_string(), Value::from(bytes.len()));
    out.insert(K_INFO.to_string(), to_value(&info).unwrap_or(Value::Null));
    Ok((None, 0, Value::Object(out)))
}

/// Encodes the rendered photo composite as an 8-bit or 16-bit prepress CMYK TIFF file.
///
/// # Arguments
/// - `&AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`output_path`, optional `bit_depth`, `compression`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Output path, dimensions, encoding settings and byte count.
fn formats_encode_cmyk_tiff(
    engine: &AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let output_path: &str = req_str(args, K_OUTPUT_PATH)?;
    let _: PathBuf = engine.get_sandbox().validate_write_path(output_path)?;
    let depth_str: &str = opt_str(args, K_BIT_DEPTH).unwrap_or(V_BITS16);
    let bit_depth: ExportBitDepth = if depth_str == V_BITS8 {
        ExportBitDepth::Bits8
    } else {
        ExportBitDepth::Bits16
    };
    let compression: TiffCompression = match args.get(K_COMPRESSION) {
        Some(v) => validation::deserialize_at(v, K_COMPRESSION)?,
        None => TiffCompression::Deflate,
    };
    let comp_label: &str = opt_str(args, K_COMPRESSION).unwrap_or(V_DEFLATE);
    read_photo(engine, sid, |doc: &Document| {
        let rendered: Rgba32FImage = doc.render();
        let (w, h): (u32, u32) = rendered.dimensions();
        let bytes: Vec<u8> = Formats::encode_cmyk_tiff(&rendered, bit_depth, compression)?;
        write_sandboxed_file(engine.get_sandbox(), output_path, &bytes)?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(
            K_OUTPUT_PATH.to_string(),
            Value::String(output_path.to_string()),
        );
        out.insert(K_WIDTH.to_string(), Value::from(w));
        out.insert(K_HEIGHT.to_string(), Value::from(h));
        out.insert(
            K_BIT_DEPTH.to_string(),
            Value::String(depth_str.to_string()),
        );
        out.insert(
            K_COMPRESSION.to_string(),
            Value::String(comp_label.to_string()),
        );
        out.insert(K_BYTES.to_string(), Value::from(bytes.len()));
        Ok(Value::Object(out))
    })
}

/// Encodes all photo document layers into an 8-bit or 16-bit Adobe PSD with embedded ICC profile.
///
/// # Arguments
/// - `&AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`output_path`, optional `bit_depth`, `color_space`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Output path, layer count, encoding settings and byte count.
fn formats_encode_psd_icc(
    engine: &AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let output_path: &str = req_str(args, K_OUTPUT_PATH)?;
    let _: PathBuf = engine.get_sandbox().validate_write_path(output_path)?;
    let depth_str: &str = opt_str(args, K_BIT_DEPTH).unwrap_or(V_BITS16);
    let bit_depth: ExportBitDepth = if depth_str == V_BITS8 {
        ExportBitDepth::Bits8
    } else {
        ExportBitDepth::Bits16
    };
    let space_str: &str = opt_str(args, K_COLOR_SPACE).unwrap_or(V_LINEAR_SRGB_FMT);
    let color_space: WorkingColorSpace = parse_working_color_space(Some(space_str));
    read_photo(engine, sid, |doc: &Document| {
        let psd_layers: Vec<PsdLayer> = doc
            .layers()
            .iter()
            .map(|l: &Layer| {
                let mut pl: PsdLayer = PsdLayer::new(
                    l.get_name_ref().clone(),
                    l.get_visible(),
                    l.get_opacity(),
                    PsdBlend::from_core(l.get_blend().to_core_mode()),
                    l.graded_image(),
                )?
                .with_clipped(l.get_clipped());
                if let Some(m) = l.mask() {
                    pl = pl.with_mask(m.to_vec(), l.get_mask_enabled())?;
                }
                Ok(pl)
            })
            .collect::<Result<Vec<PsdLayer>, String>>()?;
        let layer_count: usize = psd_layers.len();
        let bytes: Vec<u8> = Formats::encode_psd_with_icc(&psd_layers, bit_depth, color_space)?;
        write_sandboxed_file(engine.get_sandbox(), output_path, &bytes)?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(
            K_OUTPUT_PATH.to_string(),
            Value::String(output_path.to_string()),
        );
        out.insert(K_LAYER_COUNT.to_string(), Value::from(layer_count));
        out.insert(
            K_BIT_DEPTH.to_string(),
            Value::String(depth_str.to_string()),
        );
        out.insert(
            K_COLOR_SPACE.to_string(),
            Value::String(space_str.to_string()),
        );
        out.insert(K_BYTES.to_string(), Value::from(bytes.len()));
        Ok(Value::Object(out))
    })
}
