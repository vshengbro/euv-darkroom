use super::*;

/// Dispatches system capability discovery and all 6 multi-dimensional inspection tools.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `&str` - Tool identifier.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Tool arguments.
///
/// # Returns
/// `Option<DispatchOutcome>` - Dispatched result when handled.
pub(crate) fn dispatch_inspect(
    engine: &mut AgentEngine,
    tool: &str,
    sid: Option<&str>,
    args: &Value,
) -> Option<DispatchOutcome> {
    match tool {
        TOOL_SYSTEM_CAPABILITIES => Some(Ok(system_capabilities())),
        TOOL_INSPECT_SUMMARY => Some(inspect_summary(engine, sid)),
        TOOL_INSPECT_SCOPES => Some(inspect_scopes(engine, sid, args)),
        TOOL_INSPECT_PROBE_COLOR => Some(inspect_probe_color(engine, sid, args)),
        TOOL_INSPECT_LIGHT_METER => Some(inspect_light_meter(engine, sid)),
        TOOL_INSPECT_COVERAGE => Some(inspect_coverage(engine, sid)),
        TOOL_INSPECT_METADATA => Some(inspect_metadata(args)),
        _ => None,
    }
}

/// Returns complete Darkroom engine capabilities, supported blend modes, combiners, color spaces and codecs.
///
/// # Returns
/// `(Option<String>, u64, Value)` - Capability descriptor JSON.
fn system_capabilities() -> (Option<String>, u64, Value) {
    let blends: Vec<Value> = BlendMode::all()
        .iter()
        .map(|b: &BlendMode| Value::String(b.key().to_string()))
        .collect();
    let combiners: Vec<Value> = vec![
        Value::String(V_MEAN.to_string()),
        Value::String(V_SIGMA.to_string()),
        Value::String(V_MEDIAN.to_string()),
        Value::String(V_MAXIMUM.to_string()),
        Value::String(V_TRAIL.to_string()),
        Value::String(V_WINSORIZED.to_string()),
        Value::String(V_KAPPA_SIGMA.to_string()),
        Value::String(V_LINEAR_FIT.to_string()),
        Value::String(V_WEIGHTED_MEAN.to_string()),
    ];
    let spaces: Vec<Value> = vec![
        Value::String(K_LINEAR_SRGB.to_string()),
        Value::String(K_DISPLAY_P3.to_string()),
        Value::String(K_ADOBE_RGB.to_string()),
        Value::String(K_ACES_CG.to_string()),
        Value::String(K_REC_2020.to_string()),
    ];
    let codecs: Vec<Value> = vec![
        Value::String(K_H264.to_string()),
        Value::String(K_H265.to_string()),
        Value::String("vp9".to_string()),
        Value::String(K_PRORES.to_string()),
        Value::String("gif".to_string()),
        Value::String(K_PNG_SEQ.to_string()),
    ];
    let mut out: Map<String, Value> = Map::new();
    out.insert(
        K_ENGINE.to_string(),
        Value::String(MCP_SERVER_NAME.to_string()),
    );
    out.insert(
        KEY_VERSION.to_string(),
        Value::String(MCP_SERVER_VERSION.to_string()),
    );
    out.insert(
        K_TOOL_COUNT.to_string(),
        Value::from(ToolCatalog::all().len()),
    );
    out.insert(K_BLEND_MODES.to_string(), Value::Array(blends));
    out.insert(K_STACK_COMBINERS.to_string(), Value::Array(combiners));
    out.insert(K_COLOR_SPACES.to_string(), Value::Array(spaces));
    out.insert(K_VIDEO_CODECS.to_string(), Value::Array(codecs));
    (None, 0, Value::Object(out))
}

/// Returns a complete structural summary of the target photo or video session.
///
/// # Arguments
/// - `&AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Detailed session summary JSON.
fn inspect_summary(
    engine: &AgentEngine,
    sid: Option<&str>,
) -> Result<(Option<String>, u64, Value), String> {
    let target_sid: String = engine.resolve_session_id(sid)?;
    let entry: &SessionEntry = engine
        .get_sessions()
        .get(&target_sid)
        .ok_or_else(|| ERR_NO_SESSION.to_string())?;
    let rev: u64 = entry.get_revision();
    let mut out: Map<String, Value> = Map::new();
    out.insert(
        KEY_SESSION_ID.to_string(),
        Value::String(target_sid.clone()),
    );
    out.insert(K_REVISION.to_string(), Value::from(rev));
    out.insert(K_DIRTY.to_string(), Value::Bool(entry.is_dirty()));
    match entry.get_payload() {
        SessionPayload::Photo(doc) => {
            let (w, h): (u32, u32) = doc.active_image().dimensions();
            let history: Vec<Value> = doc
                .history_entries()
                .iter()
                .map(|s: &String| Value::String(s.clone()))
                .collect();
            let channels: Vec<Value> = doc
                .saved_channels()
                .into_iter()
                .map(Value::String)
                .collect();
            out.insert(K_KIND.to_string(), Value::String(K_PHOTO.to_string()));
            out.insert(K_WIDTH.to_string(), Value::from(w));
            out.insert(K_HEIGHT.to_string(), Value::from(h));
            out.insert(K_ACTIVE.to_string(), Value::from(doc.active()));
            out.insert(
                K_HAS_SELECTION.to_string(),
                Value::Bool(doc.selection().is_some()),
            );
            out.insert(K_LAYERS.to_string(), photo::layers_json(doc));
            out.insert(K_HISTORY.to_string(), Value::Array(history));
            out.insert(K_CHANNELS.to_string(), Value::Array(channels));
        }
        SessionPayload::Video(vs) => {
            let proj: &TimelineProject = vs.get_project();
            out.insert(K_KIND.to_string(), Value::String(K_VIDEO.to_string()));
            out.insert(K_WIDTH.to_string(), Value::from(proj.get_width()));
            out.insert(K_HEIGHT.to_string(), Value::from(proj.get_height()));
            out.insert("fps".to_string(), Value::from(proj.get_fps()));
            out.insert(
                K_PLAYHEAD_SEC.to_string(),
                Value::from(proj.get_playhead_sec()),
            );
            out.insert(K_DURATION_SEC.to_string(), Value::from(proj.duration_sec()));
            out.insert(
                K_TRACK_COUNT.to_string(),
                Value::from(proj.get_video_tracks().len()),
            );
            out.insert(
                K_AUDIO_TRACK_COUNT.to_string(),
                Value::from(proj.get_audio_tracks().len()),
            );
            out.insert(K_PROJECT.to_string(), to_value(proj).unwrap_or(Value::Null));
        }
    }
    Ok((Some(target_sid), rev, Value::Object(out)))
}

/// Computes full multi-dimensional image or video-frame scopes (histogram, waveform, parade, vectorscope, zones).
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Tool arguments (`scope_width`, `scope_height`, `vectorscope_size`, optional `time_sec`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Serialized `ImageScopes`.
fn inspect_scopes(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let sw: usize = opt_u32(args, K_SCOPE_WIDTH, 128).clamp(16, 512) as usize;
    let sh: usize = opt_u32(args, K_SCOPE_HEIGHT, 64).clamp(16, 256) as usize;
    let vsize: usize = opt_u32(args, K_VECTORSCOPE_SIZE, 64).clamp(16, 256) as usize;
    let time_opt: Option<f64> = args.get(K_TIME_SEC).and_then(Value::as_f64);
    let target_sid: String = engine.resolve_session_id(sid)?;
    let entry: &mut SessionEntry = engine
        .get_mut_sessions()
        .get_mut(&target_sid)
        .ok_or_else(|| ERR_NO_SESSION.to_string())?;
    let rev: u64 = entry.get_revision();
    let img: Rgba32FImage = match entry.get_mut_payload() {
        SessionPayload::Photo(doc) => doc.render(),
        SessionPayload::Video(vs) => {
            let t: f64 = time_opt.unwrap_or_else(|| vs.get_project().get_playhead_sec());
            vs.render_frame_at(t)?
        }
    };
    let scopes: ImageScopes = Develop::compute_scopes(&img, sw, sh, vsize);
    let val: Value = to_value(&scopes).map_err(|_| ERR_INVALID_ARG.to_string())?;
    Ok((Some(target_sid), rev, val))
}

/// Probes complete multi-space color telemetry (Linear, sRGB8/16, Hex, HSL, HSV, Lab, OKLab, CMYK, EV) at `(x, y)`.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Tool arguments (`x`, `y`, optional `radius`, `time_sec`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Serialized `ColorSample`.
fn inspect_probe_color(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let x: u32 = req_u32(args, "x")?;
    let y: u32 = req_u32(args, "y")?;
    let radius: u32 = opt_u32(args, K_RADIUS, 0);
    let time_opt: Option<f64> = args.get(K_TIME_SEC).and_then(Value::as_f64);
    let target_sid: String = engine.resolve_session_id(sid)?;
    let entry: &mut SessionEntry = engine
        .get_mut_sessions()
        .get_mut(&target_sid)
        .ok_or_else(|| ERR_NO_SESSION.to_string())?;
    let rev: u64 = entry.get_revision();
    let img: Rgba32FImage = match entry.get_mut_payload() {
        SessionPayload::Photo(doc) => doc.render(),
        SessionPayload::Video(vs) => {
            let t: f64 = time_opt.unwrap_or_else(|| vs.get_project().get_playhead_sec());
            vs.render_frame_at(t)?
        }
    };
    let sample: ColorSample =
        Develop::probe_color(&img, x, y, radius).ok_or_else(|| ERR_NO_PIXEL.to_string())?;
    let val: Value = to_value(&sample).map_err(|_| ERR_INVALID_ARG.to_string())?;
    let mut out: Map<String, Value> = Map::new();
    out.insert("x".to_string(), Value::from(x));
    out.insert("y".to_string(), Value::from(y));
    out.insert(K_SAMPLE.to_string(), val);
    Ok((Some(target_sid), rev, Value::Object(out)))
}

/// Computes linear region metering stats for canvas and active selection on a photo session.
///
/// # Arguments
/// - `&AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Canvas and selection metering JSON.
fn inspect_light_meter(
    engine: &AgentEngine,
    sid: Option<&str>,
) -> Result<(Option<String>, u64, Value), String> {
    read_photo(engine, sid, |doc: &Document| {
        let meter: LightMeter = doc.meter();
        let mut out: Map<String, Value> = Map::new();
        out.insert(
            K_CANVAS.to_string(),
            meter.get_canvas().map_or(Value::Null, light_stats_json),
        );
        out.insert(
            K_SELECTION.to_string(),
            meter.get_selection().map_or(Value::Null, light_stats_json),
        );
        Ok(Value::Object(out))
    })
}

/// Computes exact coverage geometry for selection, active layer alpha and active layer mask.
///
/// # Arguments
/// - `&AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Coverage geometry JSON.
fn inspect_coverage(
    engine: &AgentEngine,
    sid: Option<&str>,
) -> Result<(Option<String>, u64, Value), String> {
    read_photo(engine, sid, |doc: &Document| {
        let [sel, alpha, mask]: [Option<CoverageStats>; 3] = doc.coverage_stats();
        let mut out: Map<String, Value> = Map::new();
        out.insert(
            K_SELECTION.to_string(),
            sel.map_or(Value::Null, coverage_stats_json),
        );
        out.insert(
            K_ALPHA.to_string(),
            alpha.map_or(Value::Null, coverage_stats_json),
        );
        out.insert(
            K_MASK.to_string(),
            mask.map_or(Value::Null, coverage_stats_json),
        );
        Ok(Value::Object(out))
    })
}

/// Inspects structured EXIF, RAW, FITS, SER, PSD or raster file metadata without full pixel export.
///
/// # Arguments
/// - `&Value` - Tool arguments (`path`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Serialized `MediaMetadata`.
fn inspect_metadata(args: &Value) -> Result<(Option<String>, u64, Value), String> {
    let path: &str = req_str(args, K_PATH)?;
    let bytes: Vec<u8> = read_local_file(path)?;
    let ext: &str = path.rsplit('.').next().unwrap_or("");
    let meta: MediaMetadata = Formats::inspect_metadata(&bytes, ext);
    let val: Value = to_value(&meta).map_err(|_| ERR_INVALID_ARG.to_string())?;
    let mut out: Map<String, Value> = Map::new();
    out.insert(K_PATH.to_string(), Value::String(path.to_string()));
    out.insert(K_METADATA.to_string(), val);
    Ok((None, 0, Value::Object(out)))
}

/// Converts a [`LightStats`] snapshot into a JSON object.
///
/// # Arguments
/// - `LightStats` - Metering statistics.
///
/// # Returns
/// `Value` - Structured JSON representation.
fn light_stats_json(stats: LightStats) -> Value {
    let mut m: Map<String, Value> = Map::new();
    m.insert(K_COUNT.to_string(), Value::from(stats.get_count()));
    m.insert(K_WEIGHT.to_string(), Value::from(stats.get_weight()));
    m.insert(
        K_MEAN.to_string(),
        to_value(stats.get_mean()).unwrap_or(Value::Null),
    );
    m.insert(
        K_MINIMUM.to_string(),
        to_value(stats.get_minimum()).unwrap_or(Value::Null),
    );
    m.insert(
        K_MAXIMUM.to_string(),
        to_value(stats.get_maximum()).unwrap_or(Value::Null),
    );
    m.insert(
        K_STDDEV.to_string(),
        to_value(stats.get_stddev()).unwrap_or(Value::Null),
    );
    Value::Object(m)
}

/// Converts a [`CoverageStats`] snapshot into a JSON object.
///
/// # Arguments
/// - `CoverageStats` - Coverage geometry.
///
/// # Returns
/// `Value` - Structured JSON representation.
fn coverage_stats_json(stats: CoverageStats) -> Value {
    let mut m: Map<String, Value> = Map::new();
    m.insert(K_POSITIVE.to_string(), Value::from(stats.get_positive()));
    m.insert(K_FULL.to_string(), Value::from(stats.get_full()));
    m.insert(K_AREA.to_string(), Value::from(stats.get_area()));
    m.insert(
        K_BOUNDS.to_string(),
        to_value(stats.get_bounds()).unwrap_or(Value::Null),
    );
    m.insert(
        K_CENTER.to_string(),
        to_value(stats.get_center()).unwrap_or(Value::Null),
    );
    Value::Object(m)
}
