use super::*;

/// Dispatches Session, Layer, Paint, Selection and Transform tools.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `&str` - Tool name.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Tool arguments.
///
/// # Returns
/// `Option<DispatchOutcome>` - Dispatched result when handled.
pub(crate) fn dispatch_photo(
    engine: &mut AgentEngine,
    tool: &str,
    sid: Option<&str>,
    args: &Value,
) -> Option<DispatchOutcome> {
    match tool {
        TOOL_SESSION_LIST => Some(Ok(list_sessions(engine))),
        TOOL_SESSION_CREATE_PHOTO => Some(create_photo_session(engine, sid, args)),
        TOOL_SESSION_OPEN_FILE => Some(open_photo_file(engine, sid, args)),
        TOOL_SESSION_SAVE_PROJECT => Some(save_photo_project(engine, sid, args)),
        TOOL_SESSION_EXPORT_IMAGE => Some(export_photo_image(engine, sid, args)),
        TOOL_SESSION_CLOSE => Some(close_session(engine, sid)),
        TOOL_SESSION_CLONE => Some(clone_session(engine, sid, args)),
        TOOL_SESSION_UNDO => Some(undo_or_redo(engine, sid, true)),
        TOOL_SESSION_REDO => Some(undo_or_redo(engine, sid, false)),
        TOOL_SESSION_HISTORY => Some(session_history(engine, sid, args)),
        TOOL_LAYER_LIST => Some(read_photo(engine, sid, |doc: &Document| {
            Ok(layers_json(doc))
        })),
        TOOL_LAYER_ADD => Some(layer_add(engine, sid, args)),
        TOOL_LAYER_DUPLICATE => Some(layer_duplicate(engine, sid)),
        TOOL_LAYER_REMOVE => Some(mutate_photo(engine, sid, |doc: &mut Document| {
            doc.edit(Edit::Delete)?;
            Ok(layers_json(doc))
        })),
        TOOL_LAYER_SELECT => Some(layer_select(engine, sid, args)),
        TOOL_LAYER_REORDER => Some(layer_reorder(engine, sid, args)),
        TOOL_LAYER_SET_PROPS => Some(layer_set_props(engine, sid, args)),
        TOOL_LAYER_MERGE_DOWN => Some(mutate_photo(engine, sid, |doc: &mut Document| {
            doc.edit(Edit::MergeDown)?;
            Ok(layers_json(doc))
        })),
        TOOL_LAYER_FLATTEN => Some(mutate_photo(engine, sid, |doc: &mut Document| {
            doc.edit(Edit::Flatten)?;
            Ok(layers_json(doc))
        })),
        TOOL_LAYER_ADD_ADJUSTMENT => Some(layer_adjustment(engine, sid, args)),
        TOOL_LAYER_SET_STYLE => Some(layer_style(engine, sid, args)),
        TOOL_LAYER_MASK_ACTION => Some(layer_mask_action(engine, sid, args)),
        TOOL_LAYER_FREQ_SEP => Some(layer_frequency_separation(engine, sid, args)),
        TOOL_PAINT_STROKE => Some(paint_stroke(engine, sid, args)),
        TOOL_PAINT_HEAL_BRUSH => Some(paint_heal_brush(engine, sid, args)),
        TOOL_PAINT_SPOT_HEAL => Some(paint_spot_heal(engine, sid, args)),
        TOOL_PAINT_CLONE_STAMP => Some(paint_clone_stamp(engine, sid, args)),
        TOOL_PAINT_GRADIENT_FILL => Some(paint_gradient_fill(engine, sid, args)),
        TOOL_PAINT_FILL_SOLID => Some(paint_fill_solid(engine, sid, args)),
        TOOL_SELECTION_RECT => Some(selection_rect(engine, sid, args)),
        TOOL_SELECTION_ELLIPSE => Some(selection_ellipse(engine, sid, args)),
        TOOL_SELECTION_LASSO => Some(selection_lasso(engine, sid, args)),
        TOOL_SELECTION_MAGIC_WAND => Some(selection_magic_wand(engine, sid, args)),
        TOOL_SELECTION_COLOR_RANGE => Some(selection_color_range(engine, sid, args)),
        TOOL_SELECTION_LUMINOSITY => Some(selection_luminosity(engine, sid, args)),
        TOOL_SELECTION_GRADIENT => Some(selection_gradient(engine, sid, args)),
        TOOL_SELECTION_REFINE => Some(selection_refine(engine, sid, args)),
        TOOL_SELECTION_CHANNEL => Some(selection_channel(engine, sid, args)),
        TOOL_TRANSFORM_CROP => Some(transform_crop(engine, sid, args)),
        TOOL_TRANSFORM_RESIZE => Some(transform_resize(engine, sid, args)),
        TOOL_TRANSFORM_CANVAS_SIZE => Some(transform_canvas_size(engine, sid, args)),
        TOOL_TRANSFORM_ROTATE_FLIP => Some(transform_rotate_flip(engine, sid, args)),
        TOOL_TRANSFORM_FREE => Some(transform_free(engine, sid, args)),
        TOOL_TRANSFORM_PERSPECTIVE => Some(transform_perspective(engine, sid, args)),
        TOOL_TRANSFORM_LIQUIFY => Some(transform_liquify(engine, sid, args)),
        _ => None,
    }
}

/// Lists all open photo and video sessions.
///
/// # Arguments
/// - `&AgentEngine` - Engine state.
///
/// # Returns
/// `(Option<String>, u64, Value)` - Active session ID, zero revision and session list JSON.
fn list_sessions(engine: &AgentEngine) -> (Option<String>, u64, Value) {
    let items: Vec<Value> = engine
        .get_sessions()
        .values()
        .map(|entry: &SessionEntry| {
            let mut m: Map<String, Value> = Map::new();
            m.insert(
                KEY_SESSION_ID.to_string(),
                Value::String(entry.get_id().clone()),
            );
            m.insert(K_REVISION.to_string(), Value::from(entry.get_revision()));
            m.insert(K_DIRTY.to_string(), Value::Bool(entry.is_dirty()));
            match entry.get_payload() {
                SessionPayload::Photo(doc) => {
                    let (w, h): (u32, u32) = doc.active_image().dimensions();
                    m.insert(K_KIND.to_string(), Value::String(K_PHOTO.to_string()));
                    m.insert(K_WIDTH.to_string(), Value::from(w));
                    m.insert(K_HEIGHT.to_string(), Value::from(h));
                    m.insert(K_LAYER_COUNT.to_string(), Value::from(doc.layers().len()));
                }
                SessionPayload::Video(vs) => {
                    m.insert(K_KIND.to_string(), Value::String(K_VIDEO.to_string()));
                    m.insert(
                        K_WIDTH.to_string(),
                        Value::from(vs.get_project().get_width()),
                    );
                    m.insert(
                        K_HEIGHT.to_string(),
                        Value::from(vs.get_project().get_height()),
                    );
                    m.insert(
                        K_DURATION_SEC.to_string(),
                        Value::from(vs.get_project().duration_sec()),
                    );
                }
            }
            Value::Object(m)
        })
        .collect();
    let mut out: Map<String, Value> = Map::new();
    out.insert(K_SESSIONS.to_string(), Value::Array(items));
    (
        engine.active_session().map(str::to_string),
        0,
        Value::Object(out),
    )
}

/// Creates a blank photo document session.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional desired session ID.
/// - `&Value` - Width, height and optional fill color.
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - New session summary.
fn create_photo_session(
    engine: &mut AgentEngine,
    requested_sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let width: u32 = req_u32(args, K_WIDTH)?;
    let height: u32 = req_u32(args, K_HEIGHT)?;
    let fill: [f32; 4] = match args.get(K_FILL_RGBA) {
        Some(v) => parse_rgba(v)?,
        None => [0.0, 0.0, 0.0, 0.0],
    };
    let sid: String = requested_sid
        .map(str::to_string)
        .unwrap_or_else(|| engine.allocate_session_id(PREFIX_PHOTO_SESSION));
    let est_bytes: usize = sandbox::estimate_image_bytes(width, height);
    engine.check_session_budget(&sid, est_bytes)?;
    let img: Rgba32FImage = Rgba32FImage::from_pixel(width, height, Rgba(fill));
    let doc: Document = Document::new(img)?;
    let out: Value = layers_json(&doc);
    engine.attach_photo(sid.clone(), doc);
    Ok((Some(sid), 0, out))
}

/// Opens a photo, PSD/PSB, RAW/DNG, FITS, SER or `.darkroom` file into a photo session.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments with `path` and optional `psd_compat`.
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Opened session summary.
fn open_photo_file(
    engine: &mut AgentEngine,
    requested_sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let path: &str = req_str(args, K_PATH)?;
    let bytes: Vec<u8> = read_sandboxed_file(engine.get_sandbox(), path)?;
    let ext: String = path.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    let doc: Document = if ext == K_DARKROOM_EXT {
        Document::decode(&bytes)?
    } else if ext == K_PSD_EXT || ext == K_PSB_EXT {
        let compat: bool = opt_bool(args, K_PSD_COMPAT, true);
        let psd_layers: Vec<PsdLayer> = if compat {
            Formats::decode_psd_compat(&bytes)?
        } else {
            Formats::decode_psd(&bytes)?
        };
        let mut layers: Vec<Layer> = Vec::with_capacity(psd_layers.len());
        for pl in psd_layers {
            let mut layer: Layer = Layer::new(
                pl.get_name_ref().clone(),
                pl.get_visible(),
                pl.get_opacity(),
                Blend::from_core_mode(pl.get_blend().to_core()),
                pl.get_image().clone(),
            )?
            .with_clipped(pl.get_clipped());
            if let Some(mask) = pl.mask() {
                layer = layer.with_mask(mask.to_vec(), pl.get_mask_enabled())?;
            }
            layers.push(layer);
        }
        Document::from_layers(layers)?
    } else if RAW_FILE_EXTENSIONS.contains(&ext.as_str()) {
        let img: Rgba32FImage =
            Formats::decode_raw_with_options(&bytes, &RawDevelopOptions::default())?;
        Document::new(img)?
    } else {
        let frames: Vec<Rgba32FImage> = Formats::decode(&bytes, &ext)?;
        if frames.is_empty() {
            return Err(ERR_EMPTY_FRAMES.to_string());
        }
        if frames.len() == 1 {
            Document::new(frames[0].clone())?
        } else {
            let layers: Vec<Layer> = frames
                .into_iter()
                .enumerate()
                .map(|(i, img): (usize, Rgba32FImage)| {
                    Layer::new(
                        format!("{K_DEFAULT_LAYER_NAME} {}", i + 1),
                        true,
                        1.0,
                        Blend::Normal,
                        img,
                    )
                })
                .collect::<Result<Vec<Layer>, String>>()?;
            Document::from_layers(layers)?
        }
    };
    let sid: String = requested_sid
        .map(str::to_string)
        .unwrap_or_else(|| engine.allocate_session_id(PREFIX_PHOTO_SESSION));
    engine.check_session_budget(&sid, sandbox::estimate_document_bytes(&doc))?;
    let summary: Value = layers_json(&doc);
    engine.attach_photo(sid.clone(), doc);
    if let Some(entry) = engine.get_mut_sessions().get_mut(&sid) {
        entry.set_source_path(Some(path.to_string()));
    }
    Ok((Some(sid), 0, summary))
}

/// Saves a photo session to a `.darkroom` file on disk.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Session ID.
/// - `&Value` - Arguments containing `path` and optional `v4` flag.
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Byte size written.
fn save_photo_project(
    engine: &mut AgentEngine,
    requested_sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let path: &str = req_str(args, K_PATH)?;
    let use_v4: bool = opt_bool(args, "v4", true);
    let sid: String = engine.resolve_session_id(requested_sid)?;
    let bytes: Vec<u8> = match engine
        .get_sessions()
        .get(&sid)
        .ok_or_else(|| ERR_NO_SESSION.to_string())?
        .get_payload()
    {
        SessionPayload::Photo(doc) => {
            if use_v4 {
                doc.encode_v4()?
            } else {
                doc.encode()?
            }
        }
        SessionPayload::Video(_) => return Err(ERR_NOT_PHOTO.to_string()),
    };
    write_sandboxed_file(engine.get_sandbox(), path, &bytes)?;
    let rev: u64 = if let Some(entry) = engine.get_mut_sessions().get_mut(&sid) {
        entry.mark_saved();
        entry.set_source_path(Some(path.to_string()));
        entry.get_revision()
    } else {
        0
    };
    let mut out: Map<String, Value> = Map::new();
    out.insert(K_PATH.to_string(), Value::String(path.to_string()));
    out.insert(K_BYTES.to_string(), Value::from(bytes.len()));
    Ok((Some(sid), rev, Value::Object(out)))
}

/// Exports the composited photo session or layered PSD/PSB to disk.
///
/// # Arguments
/// - `&AgentEngine` - Engine state.
/// - `Option<&str>` - Session ID.
/// - `&Value` - Arguments containing `path`, optional `extension` and optional `options`.
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Exported path and byte length.
fn export_photo_image(
    engine: &AgentEngine,
    requested_sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let path: &str = req_str(args, K_PATH)?;
    let ext: String = opt_str(args, K_EXTENSION)
        .or_else(|| path.rsplit('.').next())
        .unwrap_or(K_PNG_EXT)
        .to_ascii_lowercase();
    let opts: ExportOptions = match args.get(K_OPTIONS) {
        Some(v) => validation::deserialize_with_defaults(v, K_OPTIONS)?,
        None => ExportOptions::default(),
    };
    let sandbox_cfg: AgentSandboxConfig = engine.get_sandbox().clone();
    let _: PathBuf = sandbox_cfg.validate_write_path(path)?;
    read_photo(engine, requested_sid, |doc: &Document| {
        let bytes: Vec<u8> = if ext == K_PSD_EXT || ext == K_PSB_EXT {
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
            if ext == K_PSB_EXT {
                Formats::encode_psb(&psd_layers)?
            } else {
                Formats::encode_psd(&psd_layers)?
            }
        } else {
            let composite: Rgba32FImage = doc.render();
            Formats::encode_with_options(&composite, &ext, &opts)?
        };
        write_sandboxed_file(&sandbox_cfg, path, &bytes)?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_PATH.to_string(), Value::String(path.to_string()));
        out.insert(K_BYTES.to_string(), Value::from(bytes.len()));
        Ok(Value::Object(out))
    })
}

/// Closes an open photo or video session.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Session ID.
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Closed confirmation.
fn close_session(
    engine: &mut AgentEngine,
    requested_sid: Option<&str>,
) -> Result<(Option<String>, u64, Value), String> {
    let sid: String = engine.resolve_session_id(requested_sid)?;
    engine.get_mut_sessions().remove(&sid);
    engine.evict_scopes_for_session(&sid);
    if engine.active_session() == Some(sid.as_str()) {
        let next: Option<String> = engine.get_sessions().keys().next().cloned();
        engine.set_active_session(next);
    }
    let mut out: Map<String, Value> = Map::new();
    out.insert(K_CLOSED.to_string(), Value::Bool(true));
    Ok((Some(sid), 0, Value::Object(out)))
}

/// Duplicates an open photo or video session into a new independent session ID for A/B branching.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional source session ID.
/// - `&Value` - Arguments (`target_session_id`, `include_checkpoints`, `activate`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Newly created cloned session summary.
fn clone_session(
    engine: &mut AgentEngine,
    requested_sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let src_sid: String = engine.resolve_session_id(requested_sid)?;
    let include_cps: bool = opt_bool(args, K_INCLUDE_CHECKPOINTS, false);
    let activate: bool = opt_bool(args, K_ACTIVATE, true);
    let (is_photo, est_bytes, w, h): (bool, usize, u32, u32) = {
        let src: &SessionEntry = engine
            .get_sessions()
            .get(&src_sid)
            .ok_or_else(|| ERR_NO_SESSION.to_string())?;
        let mut bytes: usize = sandbox::estimate_payload_bytes(src.get_payload());
        if include_cps {
            for cp in src.get_checkpoints().values() {
                bytes = bytes.saturating_add(sandbox::estimate_payload_bytes(cp.get_payload()));
            }
        }
        match src.get_payload() {
            SessionPayload::Photo(doc) => {
                let (dw, dh): (u32, u32) = doc.active_image().dimensions();
                (true, bytes, dw, dh)
            }
            SessionPayload::Video(vs) => (
                false,
                bytes,
                vs.get_project().get_width(),
                vs.get_project().get_height(),
            ),
        }
    };
    let target_sid: String = opt_str(args, K_TARGET_SESSION_ID)
        .map(str::to_string)
        .unwrap_or_else(|| {
            let prefix: &str = if is_photo {
                PREFIX_PHOTO_SESSION
            } else {
                PREFIX_VIDEO_SESSION
            };
            engine.allocate_session_id(prefix)
        });
    engine.check_session_budget(&target_sid, est_bytes)?;
    let (payload_clone, cps_clone): (SessionPayload, BTreeMap<String, SessionCheckpoint>) = {
        let src: &SessionEntry = engine
            .get_sessions()
            .get(&src_sid)
            .ok_or_else(|| ERR_NO_SESSION.to_string())?;
        let cps: BTreeMap<String, SessionCheckpoint> = if include_cps {
            src.get_checkpoints().clone()
        } else {
            BTreeMap::new()
        };
        (src.get_payload().clone(), cps)
    };
    let cp_count: usize = cps_clone.len();
    let entry: SessionEntry = SessionEntry {
        id: target_sid.clone(),
        payload: payload_clone,
        revision: 0,
        saved_revision: 0,
        source_path: None,
        checkpoints: cps_clone,
    };
    engine.evict_scopes_for_session(&target_sid);
    engine.get_mut_sessions().insert(target_sid.clone(), entry);
    if activate {
        engine.set_active_session(Some(target_sid.clone()));
    }
    let mut out: Map<String, Value> = Map::new();
    out.insert(K_SOURCE_SESSION_ID.to_string(), Value::String(src_sid));
    out.insert(
        KEY_SESSION_ID.to_string(),
        Value::String(target_sid.clone()),
    );
    out.insert(
        K_KIND.to_string(),
        Value::String(if is_photo { K_PHOTO } else { K_VIDEO }.to_string()),
    );
    out.insert(K_WIDTH.to_string(), Value::from(w));
    out.insert(K_HEIGHT.to_string(), Value::from(h));
    out.insert(K_CHECKPOINT_COUNT.to_string(), Value::from(cp_count));
    out.insert(K_ACTIVE.to_string(), Value::Bool(activate));
    Ok((Some(target_sid), 0, Value::Object(out)))
}

/// Runs undo or redo on either a photo document or video timeline session.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Session ID.
/// - `bool` - True for undo, false for redo.
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Updated revision info.
fn undo_or_redo(
    engine: &mut AgentEngine,
    requested_sid: Option<&str>,
    is_undo: bool,
) -> Result<(Option<String>, u64, Value), String> {
    let sid: String = engine.resolve_session_id(requested_sid)?;
    let entry: &mut SessionEntry = engine
        .get_mut_sessions()
        .get_mut(&sid)
        .ok_or_else(|| ERR_NO_SESSION.to_string())?;
    let res: Result<(Value, Option<u64>), String> = match entry.get_mut_payload() {
        SessionPayload::Photo(doc) => {
            let changed: bool = if is_undo { doc.undo() } else { doc.redo() };
            if !changed {
                Err(if is_undo {
                    ERR_UNDO_UNAVAILABLE.to_string()
                } else {
                    ERR_REDO_UNAVAILABLE.to_string()
                })
            } else {
                let (pos, len): (usize, usize) = doc.history_position();
                let mut out: Map<String, Value> = Map::new();
                out.insert(K_INDEX.to_string(), Value::from(pos));
                out.insert(K_LAYER_COUNT.to_string(), Value::from(len));
                Ok((Value::Object(out), None))
            }
        }
        SessionPayload::Video(vs) => {
            let label: String = if is_undo { vs.undo()? } else { vs.redo()? };
            let rev: u64 = vs.get_revision();
            let mut out: Map<String, Value> = Map::new();
            out.insert(K_NAME.to_string(), Value::String(label));
            Ok((Value::Object(out), Some(rev)))
        }
    };
    let (val, video_rev): (Value, Option<u64>) = res?;
    let final_rev: u64 = match video_rev {
        Some(r) => {
            entry.set_revision(r);
            r
        }
        None => entry.bump_revision(),
    };
    engine.evict_scopes_for_session(&sid);
    Ok((Some(sid), final_rev, val))
}

/// Lists or jumps within named history entries of a photo document.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Session ID.
/// - `&Value` - Optional `seek_index`.
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - History labels and active position.
fn session_history(
    engine: &mut AgentEngine,
    requested_sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    if let Some(target) = args.get(K_SEEK_INDEX).and_then(Value::as_u64) {
        return mutate_photo(engine, requested_sid, |doc: &mut Document| {
            if !doc.seek_history(target as usize) {
                return Err(ERR_INVALID_ARG.to_string());
            }
            let (pos, _): (usize, usize) = doc.history_position();
            let mut out: Map<String, Value> = Map::new();
            out.insert(K_INDEX.to_string(), Value::from(pos));
            out.insert(
                K_HISTORY.to_string(),
                to_value(doc.history_entries()).unwrap_or(Value::Null),
            );
            Ok(Value::Object(out))
        });
    }
    read_photo(engine, requested_sid, |doc: &Document| {
        let (pos, _): (usize, usize) = doc.history_position();
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_INDEX.to_string(), Value::from(pos));
        out.insert(
            K_HISTORY.to_string(),
            to_value(doc.history_entries()).unwrap_or(Value::Null),
        );
        Ok(Value::Object(out))
    })
}

/// Serializes full layer stack state to JSON.
///
/// # Arguments
/// - `&Document` - Photo document.
///
/// # Returns
/// `Value` - Structured layer list and active index.
pub(crate) fn layers_json(doc: &Document) -> Value {
    let items: Vec<Value> = doc
        .layers()
        .iter()
        .enumerate()
        .map(|(idx, layer): (usize, &Layer)| {
            let mut obj: Map<String, Value> = Map::new();
            obj.insert(K_INDEX.to_string(), Value::from(idx));
            obj.insert(
                K_NAME.to_string(),
                Value::String(layer.get_name_ref().clone()),
            );
            obj.insert(K_VISIBLE.to_string(), Value::Bool(layer.get_visible()));
            obj.insert(K_OPACITY.to_string(), Value::from(layer.get_opacity()));
            obj.insert(
                K_FILL_OPACITY.to_string(),
                Value::from(layer.get_fill_opacity()),
            );
            obj.insert(
                K_BLEND.to_string(),
                Value::String(layer.get_blend().key().to_string()),
            );
            obj.insert(K_CLIPPED.to_string(), Value::Bool(layer.get_clipped()));
            obj.insert(
                K_LOCK_ALPHA.to_string(),
                Value::Bool(layer.get_lock_alpha()),
            );
            obj.insert(
                K_LOCK_PIXELS.to_string(),
                Value::Bool(layer.get_lock_pixels()),
            );
            obj.insert(K_HAS_MASK.to_string(), Value::Bool(layer.mask().is_some()));
            obj.insert(
                K_MASK_ENABLED.to_string(),
                Value::Bool(layer.get_mask_enabled()),
            );
            obj.insert(
                K_GROUP_ID.to_string(),
                to_value(layer.get_group_id()).unwrap_or(Value::Null),
            );
            obj.insert(
                K_ADJUSTMENT.to_string(),
                to_value(layer.get_adjustment()).unwrap_or(Value::Null),
            );
            obj.insert(
                K_STYLE.to_string(),
                to_value(layer.get_style()).unwrap_or(Value::Null),
            );
            Value::Object(obj)
        })
        .collect();
    let (w, h): (u32, u32) = doc.active_image().dimensions();
    let mut out: Map<String, Value> = Map::new();
    out.insert(K_WIDTH.to_string(), Value::from(w));
    out.insert(K_HEIGHT.to_string(), Value::from(h));
    out.insert(K_ACTIVE.to_string(), Value::from(doc.active()));
    out.insert(K_LAYERS.to_string(), Value::Array(items));
    Value::Object(out)
}

/// Adds a solid or file-backed layer to the photo session.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Session ID.
/// - `&Value` - Layer name, optional fill RGBA or image path.
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Updated layer stack.
fn layer_add(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let name: String = opt_str(args, K_NAME)
        .unwrap_or(K_DEFAULT_LAYER_NAME)
        .to_string();
    let path_opt: Option<String> = opt_str(args, K_PATH).map(str::to_string);
    let fill_opt: Option<[f32; 4]> = match args.get(K_FILL_RGBA) {
        Some(v) => Some(parse_rgba(v)?),
        None => None,
    };
    let sandbox_cfg: AgentSandboxConfig = engine.get_sandbox().clone();
    let target_sid: String = engine.resolve_session_id(sid)?;
    let (cw, ch): (u32, u32) = engine
        .photo_document(&target_sid)
        .ok_or_else(|| ERR_NOT_PHOTO.to_string())?
        .active_image()
        .dimensions();
    engine.check_memory_budget(sandbox::estimate_image_bytes(cw, ch))?;
    mutate_photo(engine, Some(&target_sid), |doc: &mut Document| {
        let (w, h): (u32, u32) = doc.active_image().dimensions();
        let img: Rgba32FImage = if let Some(path) = path_opt {
            let bytes: Vec<u8> = read_sandboxed_file(&sandbox_cfg, &path)?;
            let ext: &str = path.rsplit('.').next().unwrap_or(K_PNG_EXT);
            let mut decoded: Vec<Rgba32FImage> = Formats::decode(&bytes, ext)?;
            decoded
                .drain(..)
                .next()
                .ok_or_else(|| ERR_EMPTY_FRAMES.to_string())?
        } else {
            Rgba32FImage::from_pixel(w, h, Rgba(fill_opt.unwrap_or([0.0; 4])))
        };
        doc.edit(Edit::Add(name, img))?;
        Ok(layers_json(doc))
    })
}

/// Duplicates the active layer while enforcing the configured pixel memory budget.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Session ID.
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Updated layer stack.
fn layer_duplicate(
    engine: &mut AgentEngine,
    sid: Option<&str>,
) -> Result<(Option<String>, u64, Value), String> {
    let target_sid: String = engine.resolve_session_id(sid)?;
    let (cw, ch): (u32, u32) = engine
        .photo_document(&target_sid)
        .ok_or_else(|| ERR_NOT_PHOTO.to_string())?
        .active_image()
        .dimensions();
    engine.check_memory_budget(sandbox::estimate_image_bytes(cw, ch))?;
    mutate_photo(engine, Some(&target_sid), |doc: &mut Document| {
        doc.edit(Edit::Duplicate)?;
        Ok(layers_json(doc))
    })
}

/// Selects active layer by index.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Session ID.
/// - `&Value` - Arguments containing `index`.
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Updated layer stack.
fn layer_select(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let index: usize = req_u32(args, K_INDEX)? as usize;
    mutate_photo(engine, sid, |doc: &mut Document| {
        doc.edit(Edit::Select(index))?;
        Ok(layers_json(doc))
    })
}

/// Moves active layer up or down.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Session ID.
/// - `&Value` - Arguments containing `direction`.
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Updated layer stack.
fn layer_reorder(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let dir: &str = req_str(args, K_DIRECTION)?;
    let edit: Edit = if dir.eq_ignore_ascii_case(V_DOWN) {
        Edit::Down
    } else {
        Edit::Up
    };
    mutate_photo(engine, sid, |doc: &mut Document| {
        doc.edit(edit)?;
        Ok(layers_json(doc))
    })
}

/// Updates layer properties (name, visibility, opacity, fill_opacity, blend, clipping, locks, blend_if, group).
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Session ID.
/// - `&Value` - Property map.
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Updated layer stack.
fn layer_set_props(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let parsed_blend: Option<Blend> = match opt_str(args, K_BLEND) {
        Some(b) => Some(parse_doc_blend(b)?),
        None => None,
    };
    let parsed_blend_if: Option<Option<[f32; 4]>> = match args.get(K_BLEND_IF) {
        Some(bif) if bif.is_null() => Some(None),
        Some(bif) => Some(Some(parse_rgba(bif)?)),
        None => None,
    };
    let parsed_group_id: Option<Option<u32>> = match args.get(K_GROUP_ID) {
        Some(gid) if gid.is_null() => Some(None),
        Some(gid) => Some(Some(
            gid.as_u64()
                .and_then(|v: u64| u32::try_from(v).ok())
                .ok_or_else(|| ERR_INVALID_ARG.to_string())?,
        )),
        None => None,
    };
    mutate_photo(engine, sid, |doc: &mut Document| {
        let backup: Document = doc.clone();
        let outcome: Result<(), String> = (|| -> Result<(), String> {
            if let Some(name) = opt_str(args, K_NAME) {
                doc.edit(Edit::Rename(name.to_string()))?;
            }
            if let Some(vis) = args.get(K_VISIBLE).and_then(Value::as_bool)
                && doc.layers()[doc.active()].get_visible() != vis
            {
                doc.edit(Edit::Toggle)?;
            }
            if opt_bool(args, K_SOLO, false) {
                doc.edit(Edit::Solo)?;
            }
            if let Some(op) = args.get(K_OPACITY).and_then(Value::as_f64) {
                doc.edit(Edit::Opacity(op as f32))?;
            }
            if let Some(fop) = args.get(K_FILL_OPACITY).and_then(Value::as_f64) {
                doc.edit(Edit::SetFillOpacity(fop as f32))?;
            }
            if let Some(blend) = parsed_blend {
                doc.edit(Edit::Blend(blend))?;
            }
            if let Some(clipped) = args.get(K_CLIPPED).and_then(Value::as_bool)
                && doc.layers()[doc.active()].get_clipped() != clipped
            {
                doc.edit(Edit::ToggleClipping)?;
            }
            if let Some(la) = args.get(K_LOCK_ALPHA).and_then(Value::as_bool) {
                doc.edit(Edit::SetLockAlpha(la))?;
            }
            if let Some(lp) = args.get(K_LOCK_PIXELS).and_then(Value::as_bool) {
                doc.edit(Edit::SetLockPixels(lp))?;
            }
            if let Some(bif) = parsed_blend_if {
                doc.edit(Edit::SetBlendIf(bif))?;
            }
            if let Some(gid) = parsed_group_id {
                doc.edit(Edit::SetGroup(gid))?;
            }
            Ok(())
        })();
        if let Err(err) = outcome {
            *doc = backup;
            return Err(err);
        }
        Ok(layers_json(doc))
    })
}

/// Adds or sets a non-destructive adjustment layer.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Session ID.
/// - `&Value` - Arguments with `adjustment`, optional `add_new` and `name`.
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Updated layer stack.
fn layer_adjustment(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let add_new: bool = opt_bool(args, K_ADD_NEW, true);
    let name: String = opt_str(args, K_NAME)
        .unwrap_or(K_DEFAULT_ADJ_NAME)
        .to_string();
    let adj: Option<LayerAdjustment> = if let Some(cube_text) = opt_str(args, K_CUBE_TEXT) {
        Some(LayerAdjustment::from_cube_str(cube_text)?)
    } else {
        match args.get(K_ADJUSTMENT) {
            None | Some(Value::Null) => None,
            Some(v) => Some(validation::deserialize_at(v, K_ADJUSTMENT)?),
        }
    };
    mutate_photo(engine, sid, |doc: &mut Document| {
        if add_new {
            let concrete: LayerAdjustment = adj.ok_or_else(|| ERR_MISSING_ARG.to_string())?;
            doc.edit(Edit::AddAdjustment(name, concrete))?;
        } else {
            doc.edit(Edit::SetAdjustment(adj))?;
        }
        Ok(layers_json(doc))
    })
}

/// Sets or clears non-destructive layer styles on the active layer.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Session ID.
/// - `&Value` - Arguments with `style`.
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Updated layer stack.
fn layer_style(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let style: Option<LayerStyle> = match args.get(K_STYLE) {
        None | Some(Value::Null) => None,
        Some(v) => Some(validation::deserialize_with_defaults(v, K_STYLE)?),
    };
    mutate_photo(engine, sid, |doc: &mut Document| {
        doc.edit(Edit::SetLayerStyle(style))?;
        Ok(layers_json(doc))
    })
}

/// Runs a mask action on the active layer.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Session ID.
/// - `&Value` - Arguments containing `action`.
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Updated layer stack.
fn layer_mask_action(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let action: &str = req_str(args, K_ACTION)?;
    let edit: Edit = match action.to_ascii_lowercase().as_str() {
        "add" => Edit::LayerMask,
        V_TOGGLE => Edit::ToggleMask,
        V_INVERT => Edit::ReverseMask,
        V_REMOVE => Edit::RemoveMask,
        V_APPLY => Edit::ApplyMask,
        V_REVEAL_SEL => Edit::RevealSelection,
        V_LOAD_MASK => Edit::LoadMask,
        V_MASK_SEL => Edit::Mask,
        V_CLEAR_SEL => Edit::ClearMask,
        _ => return Err(format!("{ERR_INVALID_ARG}: {action}")),
    };
    mutate_photo(engine, sid, |doc: &mut Document| {
        doc.edit(edit)?;
        Ok(layers_json(doc))
    })
}

/// Splits the active layer into lossless Low-Frequency and High-Frequency (`LinearLight`) layers.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Session ID.
/// - `&Value` - Arguments with optional `radius` (`1..=64`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Updated layer stack.
fn layer_frequency_separation(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let radius: u32 = opt_u32(args, K_RADIUS, 4);
    mutate_photo(engine, sid, |doc: &mut Document| {
        doc.edit(Edit::FrequencySeparation(radius))?;
        Ok(layers_json(doc))
    })
}

/// Paints a brush or retouch stroke onto the active layer.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Session ID.
/// - `&Value` - Stroke points, tool name, radius, hardness, flow, color.
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Updated layer stack.
fn paint_stroke(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let pts: Vec<(f32, f32)> = parse_points_f32(
        args.get(K_POINTS)
            .ok_or_else(|| ERR_MISSING_ARG.to_string())?,
    )?;
    let tool: &str = req_str(args, K_TOOL)?;
    let radius: f32 = opt_f32(args, K_RADIUS, 12.0);
    let hardness: f32 = opt_f32(args, K_HARDNESS, 0.8);
    let flow: f32 = opt_f32(args, K_FLOW, 1.0);
    let color: [f32; 4] = match args.get(K_COLOR) {
        Some(v) => parse_rgba(v)?,
        None => [1.0, 1.0, 1.0, 1.0],
    };
    let edit: Edit = match tool.to_ascii_lowercase().as_str() {
        V_MASK => Edit::Stroke(pts, radius, color, PaintTool::Mask),
        V_REVEAL => Edit::Stroke(pts, radius, color, PaintTool::Reveal),
        V_BRUSH => Edit::RetouchStroke(pts, radius, hardness, flow, color, RetouchBrush::Brush),
        V_ERASER => Edit::RetouchStroke(pts, radius, hardness, flow, color, RetouchBrush::Eraser),
        V_DODGE => Edit::RetouchStroke(pts, radius, hardness, flow, color, RetouchBrush::Dodge),
        V_BURN => Edit::RetouchStroke(pts, radius, hardness, flow, color, RetouchBrush::Burn),
        V_SMUDGE => Edit::RetouchStroke(pts, radius, hardness, flow, color, RetouchBrush::Smudge),
        V_BLUR => Edit::RetouchStroke(pts, radius, hardness, flow, color, RetouchBrush::Blur),
        V_SHARPEN => Edit::RetouchStroke(pts, radius, hardness, flow, color, RetouchBrush::Sharpen),
        V_SPONGE_SAT => Edit::RetouchStroke(
            pts,
            radius,
            hardness,
            flow,
            color,
            RetouchBrush::SpongeSaturate,
        ),
        V_SPONGE_DESAT => Edit::RetouchStroke(
            pts,
            radius,
            hardness,
            flow,
            color,
            RetouchBrush::SpongeDesaturate,
        ),
        _ => return Err(format!("{ERR_INVALID_ARG}: {tool}")),
    };
    mutate_photo(engine, sid, |doc: &mut Document| {
        doc.edit(edit)?;
        Ok(layers_json(doc))
    })
}

/// Applies gradient-domain Healing Brush along a path.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Session ID.
/// - `&Value` - Source point, path points, radius, hardness, strength, sample_all.
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Updated layer stack.
fn paint_heal_brush(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let src_arr: Vec<(u32, u32)> = parse_points_u32(&Value::Array(vec![
        args.get(K_SOURCE)
            .cloned()
            .ok_or_else(|| ERR_MISSING_ARG.to_string())?,
    ]))?;
    let pts: Vec<(u32, u32)> = parse_points_u32(
        args.get(K_POINTS)
            .ok_or_else(|| ERR_MISSING_ARG.to_string())?,
    )?;
    let radius: f32 = opt_f32(args, K_RADIUS, 10.0);
    let hardness: f32 = opt_f32(args, K_HARDNESS, 0.7);
    let strength: f32 = opt_f32(args, K_STRENGTH, 1.0);
    let sample_all: bool = opt_bool(args, K_SAMPLE_ALL, false);
    mutate_photo(engine, sid, |doc: &mut Document| {
        doc.edit(Edit::HealBrush(
            src_arr[0], pts, radius, hardness, strength, sample_all,
        ))?;
        Ok(layers_json(doc))
    })
}

/// Applies automatic Spot Heal at `(x, y)`.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Session ID.
/// - `&Value` - Coordinates, radius, hardness.
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Updated layer stack.
fn paint_spot_heal(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let x: u32 = req_u32(args, "x")?;
    let y: u32 = req_u32(args, "y")?;
    let radius: f32 = opt_f32(args, K_RADIUS, 10.0);
    let hardness: f32 = opt_f32(args, K_HARDNESS, 0.7);
    mutate_photo(engine, sid, |doc: &mut Document| {
        doc.edit(Edit::SpotHeal((x, y), radius, hardness))?;
        Ok(layers_json(doc))
    })
}

/// Applies Clone Stamp along a path.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Session ID.
/// - `&Value` - Source point, path points, radius, hardness, opacity, sample_all.
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Updated layer stack.
fn paint_clone_stamp(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let src_arr: Vec<(u32, u32)> = parse_points_u32(&Value::Array(vec![
        args.get(K_SOURCE)
            .cloned()
            .ok_or_else(|| ERR_MISSING_ARG.to_string())?,
    ]))?;
    let pts: Vec<(u32, u32)> = parse_points_u32(
        args.get(K_POINTS)
            .ok_or_else(|| ERR_MISSING_ARG.to_string())?,
    )?;
    let radius: f32 = opt_f32(args, K_RADIUS, 10.0);
    let hardness: f32 = opt_f32(args, K_HARDNESS, 0.7);
    let opacity: f32 = opt_f32(args, K_OPACITY, 1.0);
    let sample_all: bool = opt_bool(args, K_SAMPLE_ALL, false);
    mutate_photo(engine, sid, |doc: &mut Document| {
        let edit: Edit = if sample_all {
            Edit::CloneStampAll(src_arr[0], pts, radius, hardness, opacity)
        } else {
            Edit::CloneStamp(src_arr[0], pts, radius, hardness, opacity)
        };
        doc.edit(edit)?;
        Ok(layers_json(doc))
    })
}

/// Applies a multi-stop gradient fill to the active layer.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Session ID.
/// - `&Value` - Start, end, shape, color stops, opacity and blend mode.
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Updated layer stack.
fn paint_gradient_fill(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let endpoints: Vec<(f32, f32)> = parse_points_f32(&Value::Array(vec![
        args.get(K_START)
            .cloned()
            .ok_or_else(|| ERR_MISSING_ARG.to_string())?,
        args.get(K_END)
            .cloned()
            .ok_or_else(|| ERR_MISSING_ARG.to_string())?,
    ]))?;
    let shape: GradientFillShape = match opt_str(args, K_SHAPE)
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        V_RADIAL => GradientFillShape::Radial,
        V_ANGULAR => GradientFillShape::Angle,
        V_REFLECTED => GradientFillShape::Reflected,
        V_DIAMOND => GradientFillShape::Diamond,
        _ => GradientFillShape::Linear,
    };
    let raw_stops: &Vec<Value> = args
        .get(K_STOPS)
        .and_then(Value::as_array)
        .ok_or_else(|| ERR_MISSING_ARG.to_string())?;
    let mut stops: Vec<(f32, [f32; 4])> = Vec::with_capacity(raw_stops.len());
    for item in raw_stops {
        let pos: f32 = opt_f32(item, "pos", 0.0);
        let rgba: [f32; 4] = parse_rgba(
            item.get(K_RGBA)
                .or_else(|| item.get(K_COLOR))
                .ok_or_else(|| ERR_INVALID_ARG.to_string())?,
        )?;
        stops.push((pos, rgba));
    }
    let opacity: f32 = opt_f32(args, K_OPACITY, 1.0);
    let blend: Blend = match opt_str(args, K_BLEND) {
        Some(b) => parse_doc_blend(b)?,
        None => Blend::Normal,
    };
    mutate_photo(engine, sid, |doc: &mut Document| {
        doc.edit(Edit::GradientFill(
            endpoints[0],
            endpoints[1],
            shape,
            stops,
            opacity,
            blend,
        ))?;
        Ok(layers_json(doc))
    })
}

/// Fills active layer or selection with a solid RGBA color.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Session ID.
/// - `&Value` - Solid RGBA array.
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Updated layer stack.
fn paint_fill_solid(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let rgba: [f32; 4] = parse_rgba(
        args.get(K_RGBA)
            .ok_or_else(|| ERR_MISSING_ARG.to_string())?,
    )?;
    mutate_photo(engine, sid, |doc: &mut Document| {
        doc.edit(Edit::Fill(rgba))?;
        Ok(layers_json(doc))
    })
}

/// Creates a rectangular selection.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Session ID.
/// - `&Value` - `x, y, width, height`.
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Coverage summary.
fn selection_rect(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let x: u32 = req_u32(args, "x")?;
    let y: u32 = req_u32(args, "y")?;
    let w: u32 = req_u32(args, K_WIDTH)?;
    let h: u32 = req_u32(args, K_HEIGHT)?;
    mutate_photo(engine, sid, |doc: &mut Document| {
        doc.edit(Edit::Rect(x, y, w, h))?;
        Ok(selection_summary(doc))
    })
}

/// Creates an anti-aliased elliptical selection.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Session ID.
/// - `&Value` - `x, y, width, height`.
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Coverage summary.
fn selection_ellipse(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let x: u32 = req_u32(args, "x")?;
    let y: u32 = req_u32(args, "y")?;
    let w: u32 = req_u32(args, K_WIDTH)?;
    let h: u32 = req_u32(args, K_HEIGHT)?;
    mutate_photo(engine, sid, |doc: &mut Document| {
        doc.edit(Edit::Ellipse(x, y, w, h))?;
        Ok(selection_summary(doc))
    })
}

/// Creates a polygonal/freehand lasso selection.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Session ID.
/// - `&Value` - Vertices and combination op.
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Coverage summary.
fn selection_lasso(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let pts: Vec<(f32, f32)> = parse_points_f32(
        args.get(K_POINTS)
            .ok_or_else(|| ERR_MISSING_ARG.to_string())?,
    )?;
    let op: SelectionOp = parse_sel_op(opt_str(args, "op"));
    mutate_photo(engine, sid, |doc: &mut Document| {
        doc.edit(Edit::Lasso(pts, op))?;
        Ok(selection_summary(doc))
    })
}

/// Runs coordinate Magic Wand selection.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Session ID.
/// - `&Value` - Coordinate, tolerance, contiguous, sample_all and op.
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Coverage summary.
fn selection_magic_wand(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let x: u32 = req_u32(args, "x")?;
    let y: u32 = req_u32(args, "y")?;
    let tol: f32 = opt_f32(args, K_TOLERANCE, 0.12);
    let contig: bool = opt_bool(args, K_CONTIGUOUS, true);
    let sample_all: bool = opt_bool(args, K_SAMPLE_ALL, true);
    let op: SelectionOp = parse_sel_op(opt_str(args, "op"));
    mutate_photo(engine, sid, |doc: &mut Document| {
        doc.edit(Edit::MagicWand((x, y), tol, contig, sample_all, op))?;
        Ok(selection_summary(doc))
    })
}

/// Runs Color Range selection around pixel `(x, y)`.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Session ID.
/// - `&Value` - Coordinate, tolerance, falloff, contiguous and op.
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Coverage summary.
fn selection_color_range(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let x: u32 = req_u32(args, "x")?;
    let y: u32 = req_u32(args, "y")?;
    let tol: f32 = opt_f32(args, K_TOLERANCE, 0.12);
    let falloff: f32 = opt_f32(args, K_FALLOFF, 0.05);
    let scope: ColorScope = if opt_bool(args, K_CONTIGUOUS, false) {
        ColorScope::Connected
    } else {
        ColorScope::All
    };
    let op: SelectionOp = parse_sel_op(opt_str(args, "op"));
    mutate_photo(engine, sid, |doc: &mut Document| {
        doc.edit(Edit::ColorRange((x, y), tol, falloff, scope, op))?;
        Ok(selection_summary(doc))
    })
}

/// Runs linear Luminosity selection.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Session ID.
/// - `&Value` - Low, high, feather, intersect.
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Coverage summary.
fn selection_luminosity(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let low: f32 = req_f32(args, "low")?;
    let high: f32 = req_f32(args, K_HIGH)?;
    let feather: f32 = opt_f32(args, K_FEATHER, 0.05);
    let intersect: bool = opt_bool(args, K_INTERSECT, false);
    mutate_photo(engine, sid, |doc: &mut Document| {
        doc.edit(Edit::Luminosity(low, high, feather, intersect))?;
        Ok(selection_summary(doc))
    })
}

/// Installs a soft gradient selection.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Session ID.
/// - `&Value` - Start, end, shape, op.
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Coverage summary.
fn selection_gradient(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let pts: Vec<(u32, u32)> = parse_points_u32(&Value::Array(vec![
        args.get(K_START)
            .cloned()
            .ok_or_else(|| ERR_MISSING_ARG.to_string())?,
        args.get(K_END)
            .cloned()
            .ok_or_else(|| ERR_MISSING_ARG.to_string())?,
    ]))?;
    let shape: GradientShape =
        if opt_str(args, K_SHAPE).is_some_and(|s: &str| s.eq_ignore_ascii_case(V_RADIAL)) {
            GradientShape::Radial
        } else {
            GradientShape::Linear
        };
    let op: SelectionOp = parse_sel_op(opt_str(args, "op"));
    mutate_photo(engine, sid, |doc: &mut Document| {
        doc.edit(Edit::GradientSelection(pts[0], pts[1], shape, op))?;
        Ok(selection_summary(doc))
    })
}

/// Refines an existing selection (clear, invert, feather, expand, contract, rim, smooth, border).
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Session ID.
/// - `&Value` - Action and optional radius.
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Coverage summary.
fn selection_refine(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let action: &str = req_str(args, K_ACTION)?;
    let radius_f: f32 = opt_f32(args, K_RADIUS, 2.0);
    let radius_u: u32 = radius_f.round().max(1.0) as u32;
    let edit: Edit = match action.to_ascii_lowercase().as_str() {
        V_CLEAR => Edit::Deselect,
        V_INVERT => Edit::InvertSelection,
        V_FEATHER => Edit::Feather(radius_f),
        V_EXPAND => Edit::ExpandSelection(radius_u),
        V_CONTRACT => Edit::ContractSelection(radius_u),
        "rim" => Edit::SelectionRim(radius_u),
        V_SMOOTH => Edit::SmoothSelection(radius_u),
        V_BORDER => Edit::BorderSelection(radius_u),
        V_EDGE_REFINE => Edit::EdgeRefineSelection(radius_u, opt_f32(args, "eps", 0.01)),
        _ => return Err(format!("{ERR_INVALID_ARG}: {action}")),
    };
    mutate_photo(engine, sid, |doc: &mut Document| {
        doc.edit(edit)?;
        Ok(selection_summary(doc))
    })
}

/// Manages named saved alpha selection channels.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Session ID.
/// - `&Value` - Action (`list`, `save`, `load`, `delete`), channel name and op.
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Channel list.
fn selection_channel(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let action: &str = req_str(args, K_ACTION)?;
    if action.eq_ignore_ascii_case(V_LIST) {
        return read_photo(engine, sid, |doc: &Document| {
            let mut out: Map<String, Value> = Map::new();
            out.insert(
                K_CHANNELS.to_string(),
                to_value(doc.saved_channels()).unwrap_or(Value::Null),
            );
            Ok(Value::Object(out))
        });
    }
    let name: String = req_str(args, K_NAME)?.to_string();
    let op: SelectionOp = parse_sel_op(opt_str(args, "op"));
    mutate_photo(engine, sid, |doc: &mut Document| {
        match action.to_ascii_lowercase().as_str() {
            V_SAVE => doc.edit(Edit::SaveChannel(name))?,
            V_LOAD => doc.edit(Edit::LoadChannel(name, op))?,
            V_DELETE => doc.edit(Edit::DeleteChannel(name))?,
            _ => return Err(format!("{ERR_INVALID_ARG}: {action}")),
        }
        let mut out: Map<String, Value> = Map::new();
        out.insert(
            K_CHANNELS.to_string(),
            to_value(doc.saved_channels()).unwrap_or(Value::Null),
        );
        Ok(Value::Object(out))
    })
}

/// Builds a compact JSON summary of current selection coverage.
///
/// # Arguments
/// - `&Document` - Photo document.
///
/// # Returns
/// `Value` - Selection status JSON.
fn selection_summary(doc: &Document) -> Value {
    let active: bool = doc.selection().is_some();
    let area: f64 = doc.coverage_stats()[0]
        .as_ref()
        .map_or(0.0, |s: &CoverageStats| s.get_area());
    let mut out: Map<String, Value> = Map::new();
    out.insert(K_ACTIVE.to_string(), Value::Bool(active));
    out.insert("area".to_string(), Value::from(area));
    Value::Object(out)
}

/// Crops the document to a rectangle or trims transparent margins.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Session ID.
/// - `&Value` - Crop rectangle or `trim_opaque`.
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Updated dimensions.
fn transform_crop(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    if opt_bool(args, K_TRIM_OPAQUE, false) {
        return mutate_photo(engine, sid, |doc: &mut Document| {
            doc.edit(Edit::TrimOpaque)?;
            Ok(layers_json(doc))
        });
    }
    let x: u32 = req_u32(args, "x")?;
    let y: u32 = req_u32(args, "y")?;
    let w: u32 = req_u32(args, K_WIDTH)?;
    let h: u32 = req_u32(args, K_HEIGHT)?;
    mutate_photo(engine, sid, |doc: &mut Document| {
        doc.edit(Edit::Crop(x, y, w, h))?;
        Ok(layers_json(doc))
    })
}

/// Resizes the document with an explicit reconstruction filter.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Session ID.
/// - `&Value` - Target width, height and filter name.
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Updated dimensions.
fn transform_resize(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let w: u32 = req_u32(args, K_WIDTH)?;
    let h: u32 = req_u32(args, K_HEIGHT)?;
    let filter: ResampleFilter = parse_filter(opt_str(args, K_FILTER));
    let target_sid: String = engine.resolve_session_id(sid)?;
    let (layer_count, old_bytes): (usize, usize) = {
        let doc: &Document = engine
            .photo_document(&target_sid)
            .ok_or_else(|| ERR_NOT_PHOTO.to_string())?;
        (doc.layers().len(), sandbox::estimate_document_bytes(doc))
    };
    let new_bytes: usize = sandbox::estimate_image_bytes(w, h).saturating_mul(layer_count.max(1));
    engine.check_memory_budget(new_bytes.saturating_sub(old_bytes))?;
    mutate_photo(engine, Some(&target_sid), |doc: &mut Document| {
        doc.edit(Edit::ResizeFiltered(w, h, filter))?;
        Ok(layers_json(doc))
    })
}

/// Changes canvas size with anchor alignment without scaling layer pixels.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Session ID.
/// - `&Value` - New width, height, anchor and optional fill RGBA.
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Updated dimensions.
fn transform_canvas_size(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let w: u32 = req_u32(args, K_WIDTH)?;
    let h: u32 = req_u32(args, K_HEIGHT)?;
    let anchor: CanvasAnchor = parse_anchor(opt_str(args, K_ANCHOR));
    let fill: [f32; 4] = match args.get(K_FILL_RGBA) {
        Some(v) => parse_rgba(v)?,
        None => [0.0; 4],
    };
    let target_sid: String = engine.resolve_session_id(sid)?;
    let (layer_count, old_bytes): (usize, usize) = {
        let doc: &Document = engine
            .photo_document(&target_sid)
            .ok_or_else(|| ERR_NOT_PHOTO.to_string())?;
        (doc.layers().len(), sandbox::estimate_document_bytes(doc))
    };
    let new_bytes: usize = sandbox::estimate_image_bytes(w, h).saturating_mul(layer_count.max(1));
    engine.check_memory_budget(new_bytes.saturating_sub(old_bytes))?;
    mutate_photo(engine, Some(&target_sid), |doc: &mut Document| {
        doc.edit(Edit::CanvasSize(w, h, anchor, fill))?;
        Ok(layers_json(doc))
    })
}

/// Rotates, flips, or translates the document/active layer.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Session ID.
/// - `&Value` - Operation name and optional `dx`/`dy`.
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Updated state.
fn transform_rotate_flip(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let op: &str = req_str(args, "op")?;
    let edit: Edit = match op.to_ascii_lowercase().as_str() {
        V_ROTATE90 => Edit::Rotate,
        V_FLIP_X => Edit::FlipX,
        V_FLIP_Y => Edit::FlipY,
        V_MOVE => Edit::Move(opt_i32(args, "dx", 0), opt_i32(args, "dy", 0)),
        _ => return Err(format!("{ERR_INVALID_ARG}: {op}")),
    };
    mutate_photo(engine, sid, |doc: &mut Document| {
        doc.edit(edit)?;
        Ok(layers_json(doc))
    })
}

/// Applies centered Free Transform to the active layer.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Session ID.
/// - `&Value` - Translation, scale, rotation degrees, skew degrees and filter.
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Updated state.
fn transform_free(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let tx: f64 = opt_f64(args, "tx", 0.0);
    let ty: f64 = opt_f64(args, "ty", 0.0);
    let sx: f64 = opt_f64(args, K_SCALE_X, 1.0);
    let sy: f64 = opt_f64(args, K_SCALE_Y, 1.0);
    let rot: f64 = opt_f64(args, K_ROTATE_DEG, 0.0);
    let skx: f64 = opt_f64(args, K_SKEW_X, 0.0);
    let sky: f64 = opt_f64(args, K_SKEW_Y, 0.0);
    let filter: ResampleFilter = parse_filter(opt_str(args, K_FILTER));
    mutate_photo(engine, sid, |doc: &mut Document| {
        doc.edit(Edit::FreeTransform(
            (tx, ty),
            (sx, sy),
            rot,
            (skx, sky),
            filter,
        ))?;
        Ok(layers_json(doc))
    })
}

/// Applies a 3x3 perspective homography warp to the active layer.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Session ID.
/// - `&Value` - 3x3 matrix and optional filter.
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Updated state.
fn transform_perspective(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let raw_mat: &Value = args
        .get(K_MATRIX)
        .ok_or_else(|| format!("{ERR_MISSING_ARG}: {K_MATRIX}"))?;
    let matrix: [[f64; 3]; 3] = validation::deserialize_at(raw_mat, K_MATRIX)?;
    let filter: ResampleFilter = parse_filter(opt_str(args, K_FILTER));
    mutate_photo(engine, sid, |doc: &mut Document| {
        doc.edit(Edit::PerspectiveTransform(matrix, filter))?;
        Ok(layers_json(doc))
    })
}

/// Applies single-stroke or multi-stroke Liquify displacement to the active layer.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Session ID.
/// - `&Value` - Either multi-stroke `strokes` + `filter`, or single-stroke `points`, `radius`, `strength`, and `mode`.
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Updated state.
fn transform_liquify(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    if let Some(raw_strokes) = args.get(K_STROKES) {
        let items: &Vec<Value> = raw_strokes
            .as_array()
            .ok_or_else(|| format!("{ERR_INVALID_ARG}: {K_STROKES}"))?;
        let mut strokes: Vec<LiquifyStroke> = Vec::with_capacity(items.len());
        for (idx, item) in items.iter().enumerate() {
            let obj: &Map<String, Value> = item
                .as_object()
                .ok_or_else(|| format!("{ERR_INVALID_ARG}: {K_STROKES}[{idx}]"))?;
            let mut patched: Map<String, Value> = obj.clone();
            if !patched.contains_key(K_LIQ_DENSITY) {
                patched.insert(K_LIQ_DENSITY.to_string(), Value::from(0.5));
            }
            if !patched.contains_key(K_LIQ_PRESSURE) {
                patched.insert(K_LIQ_PRESSURE.to_string(), Value::from(0.5));
            }
            let stroke: LiquifyStroke = validation::deserialize_at(
                &Value::Object(patched),
                &format!("{K_STROKES}[{idx}]"),
            )?;
            strokes.push(stroke);
        }
        let filter: ResampleFilter = parse_filter(opt_str(args, K_FILTER));
        return mutate_photo(engine, sid, |doc: &mut Document| {
            doc.edit(Edit::ApplyLiquify(strokes, filter))?;
            Ok(layers_json(doc))
        });
    }
    let pts: Vec<(f32, f32)> = parse_points_f32(
        args.get(K_POINTS)
            .ok_or_else(|| ERR_MISSING_ARG.to_string())?,
    )?;
    let radius: f32 = opt_f32(args, K_RADIUS, 24.0);
    let strength: f32 = opt_f32(args, K_STRENGTH, 0.5);
    let mode_str: &str = req_str(args, K_MODE)?;
    let mode: LiquifyMode = match mode_str.to_ascii_lowercase().as_str() {
        V_PUSH => LiquifyMode::Push,
        V_FORWARD_WARP => LiquifyMode::ForwardWarp,
        V_RECONSTRUCT => LiquifyMode::Reconstruct,
        V_BLOAT => LiquifyMode::Bloat,
        V_PUCKER => LiquifyMode::Pucker,
        V_TWIRL_CW => LiquifyMode::TwirlCw,
        V_TWIRL_CCW => LiquifyMode::TwirlCcw,
        _ => return Err(format!("{ERR_INVALID_ARG}: {mode_str}")),
    };
    mutate_photo(engine, sid, |doc: &mut Document| {
        doc.edit(Edit::Liquify(pts, radius, strength, mode))?;
        Ok(layers_json(doc))
    })
}
