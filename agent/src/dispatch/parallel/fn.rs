use super::*;

/// Dispatches all 12 Wave 7 parallel orchestration, workspace management, and async job tools on [`AgentEngine`].
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `&str` - Dotted tool identifier.
/// - `Option<&str>` - Optional target session ID.
/// - `&Value` - Tool argument object.
///
/// # Returns
/// `Option<DispatchOutcome>` - Dispatched outcome when the tool belongs to Wave 7.
pub(crate) fn dispatch_parallel(
    engine: &mut AgentEngine,
    tool: &str,
    sid: Option<&str>,
    args: &Value,
) -> Option<DispatchOutcome> {
    match tool {
        TOOL_PARALLEL_EXECUTE => Some(parallel_execute_engine(engine, args)),
        TOOL_PARALLEL_MAP_SESSIONS => Some(parallel_map_sessions_engine(engine, args)),
        TOOL_WORKSPACE_OPEN_MANY => Some(workspace_open_many_engine(engine, args)),
        TOOL_WORKSPACE_LIST_PROJECTS => Some(Ok(workspace_list_projects_engine(engine, args))),
        TOOL_WORKSPACE_MEMORY_STATS => Some(Ok(workspace_memory_stats_engine(engine))),
        TOOL_WORKSPACE_TRANSFER_LAYER => Some(workspace_transfer_layer_engine(engine, sid, args)),
        TOOL_WORKSPACE_TRANSFER_GRADE => Some(workspace_transfer_grade_engine(engine, sid, args)),
        TOOL_JOBS_SUBMIT => Some(jobs_submit_engine(engine, sid, args)),
        TOOL_JOBS_STATUS => Some(jobs_status_engine(engine, args)),
        TOOL_JOBS_AWAIT => Some(jobs_await_engine(engine, args)),
        TOOL_JOBS_CANCEL => Some(jobs_cancel_engine(engine, args)),
        TOOL_JOBS_LIST => Some(Ok(jobs_list_engine(engine, args))),
        _ => None,
    }
}

/// Parses a `parallel.execute` tasks JSON array into indexed [`ParsedParallelTask`] descriptors.
///
/// # Arguments
/// - `&Value` - Tool arguments containing `tasks`.
///
/// # Returns
/// `Result<Vec<ParsedParallelTask>, String>` - Ordered task list or validation error.
pub(crate) fn parse_parallel_tasks(args: &Value) -> Result<Vec<ParsedParallelTask>, String> {
    let raw_tasks: &Vec<Value> = args
        .get(KP_TASKS)
        .and_then(Value::as_array)
        .ok_or_else(|| ERR_PARALLEL_NO_TASKS.to_string())?;
    if raw_tasks.is_empty() {
        return Err(ERR_PARALLEL_NO_TASKS.to_string());
    }
    let mut parsed: Vec<ParsedParallelTask> = Vec::with_capacity(raw_tasks.len());
    for (idx, item) in raw_tasks.iter().enumerate() {
        let tool: String = item
            .get(KEY_TOOL)
            .and_then(Value::as_str)
            .ok_or_else(|| format!("{ERR_MISSING_ARG}: {KEY_TOOL}"))?
            .to_string();
        let id: String = item
            .get(KP_ID)
            .and_then(Value::as_str)
            .map(str::to_string)
            .unwrap_or_else(|| format!("{KP_TASK_PREFIX}{idx}"));
        let task_args: Value = item
            .get(KEY_ARGS)
            .cloned()
            .unwrap_or_else(|| Value::Object(Map::new()));
        let session_id: Option<String> = item
            .get(KEY_SESSION_ID)
            .and_then(Value::as_str)
            .or_else(|| task_args.get(KEY_SESSION_ID).and_then(Value::as_str))
            .map(str::to_string);
        parsed.push(ParsedParallelTask {
            index: idx,
            id,
            tool,
            session_id,
            args: task_args,
            recipe: None,
            recipe_intensity: 1.0,
        });
    }
    Ok(parsed)
}

/// Resolves target session IDs for `parallel.map_sessions` from explicit arrays or `"*"` domain filtering.
///
/// # Arguments
/// - `&BTreeMap<String, bool>` - Open session domain map (`true` = photo, `false` = video).
/// - `&Value` - Arguments containing optional `session_ids`, `domain`, `tool`, `recipe`.
///
/// # Returns
/// `Result<Vec<String>, String>` - Ordered target session IDs.
pub(crate) fn resolve_map_session_ids(
    sessions_is_photo: &BTreeMap<String, bool>,
    args: &Value,
) -> Result<Vec<String>, String> {
    if let Some(arr) = args.get(KP_SESSION_IDS).and_then(Value::as_array) {
        let mut explicit: Vec<String> = Vec::with_capacity(arr.len());
        for item in arr {
            let sid: &str = item
                .as_str()
                .ok_or_else(|| format!("{ERR_INVALID_ARG}: {KP_SESSION_IDS}"))?;
            explicit.push(sid.to_string());
        }
        if explicit.is_empty() {
            return Err(ERR_MAP_NO_SESSIONS.to_string());
        }
        return Ok(explicit);
    }
    let explicit_domain: Option<&str> = opt_str(args, KP_DOMAIN);
    let inferred_domain: &str = match explicit_domain {
        Some(d) => d,
        None => {
            if let Some(tool) = opt_str(args, KEY_TOOL) {
                let inner_args: Value = args
                    .get(KEY_ARGS)
                    .cloned()
                    .unwrap_or_else(|| Value::Object(Map::new()));
                if engine::tool_expects_video(tool, &inner_args) {
                    KP_VIDEO
                } else if engine::tool_expects_photo(tool, &inner_args) {
                    KP_PHOTO
                } else {
                    KP_ALL
                }
            } else if let Some(recipe) = opt_str(args, KP_RECIPE) {
                let lower: String = recipe.to_ascii_lowercase();
                if lower.starts_with(PREFIX_VIDEO_SESSION) || lower.starts_with(KP_VIDEO_UNDERSCORE)
                {
                    KP_VIDEO
                } else {
                    KP_PHOTO
                }
            } else {
                KP_ALL
            }
        }
    };
    let mut matched: Vec<String> = Vec::new();
    for (sid, &is_photo) in sessions_is_photo {
        let keep: bool = match inferred_domain {
            KP_PHOTO => is_photo,
            KP_VIDEO => !is_photo,
            _ => true,
        };
        if keep {
            matched.push(sid.clone());
        }
    }
    if matched.is_empty() {
        return Err(ERR_MAP_NO_SESSIONS.to_string());
    }
    Ok(matched)
}

/// Expands `parallel.map_sessions` arguments and resolved session IDs into per-session [`ParsedParallelTask`] items.
///
/// # Arguments
/// - `&[String]` - Resolved target session IDs.
/// - `&Value` - Arguments containing one of `tool`, `macro_name`, or `recipe`.
///
/// # Returns
/// `Result<Vec<ParsedParallelTask>, String>` - Per-session task definitions.
pub(crate) fn build_map_session_tasks(
    target_sids: &[String],
    args: &Value,
) -> Result<Vec<ParsedParallelTask>, String> {
    let tool_opt: Option<&str> = opt_str(args, KEY_TOOL);
    let macro_opt: Option<&str> = opt_str(args, KP_MACRO_NAME);
    let recipe_opt: Option<&str> = opt_str(args, KP_RECIPE);
    if tool_opt.is_none() && macro_opt.is_none() && recipe_opt.is_none() {
        return Err(ERR_MAP_NO_TARGET.to_string());
    }
    let intensity: f64 = opt_f64(args, KP_INTENSITY, 1.0).clamp(0.0, 2.0);
    let mut out: Vec<ParsedParallelTask> = Vec::with_capacity(target_sids.len());
    for (idx, sid) in target_sids.iter().enumerate() {
        if let Some(tool) = tool_opt {
            let task_args: Value = args
                .get(KEY_ARGS)
                .cloned()
                .unwrap_or_else(|| Value::Object(Map::new()));
            out.push(ParsedParallelTask {
                index: idx,
                id: format!("{sid}:{tool}"),
                tool: tool.to_string(),
                session_id: Some(sid.clone()),
                args: task_args,
                recipe: None,
                recipe_intensity: 1.0,
            });
        } else if let Some(macro_name) = macro_opt {
            let mut m_args: Map<String, Value> = Map::new();
            m_args.insert(K_NAME.to_string(), Value::String(macro_name.to_string()));
            m_args.insert(KEY_SESSION_ID.to_string(), Value::String(sid.clone()));
            if let Some(vars) = args.get(KP_VARIABLES) {
                m_args.insert(KP_VARIABLES.to_string(), vars.clone());
            }
            out.push(ParsedParallelTask {
                index: idx,
                id: format!("{sid}:{macro_name}"),
                tool: TOOL_MACRO_PLAY.to_string(),
                session_id: Some(sid.clone()),
                args: Value::Object(m_args),
                recipe: None,
                recipe_intensity: 1.0,
            });
        } else if let Some(recipe) = recipe_opt {
            out.push(ParsedParallelTask {
                index: idx,
                id: format!("{sid}:{recipe}"),
                tool: TOOL_PIPELINE_RUN.to_string(),
                session_id: Some(sid.clone()),
                args: Value::Object(Map::new()),
                recipe: Some(recipe.to_string()),
                recipe_intensity: intensity,
            });
        }
    }
    Ok(out)
}

/// Executes a single [`ParsedParallelTask`] (tool, macro, or recipe plan + pipeline) on an [`AgentEngine`].
///
/// # Arguments
/// - `&mut AgentEngine` - Target engine instance.
/// - `&ParsedParallelTask` - Parsed task descriptor.
///
/// # Returns
/// `AgentResponse` - Resulting execution envelope.
pub(crate) fn execute_single_task_on_engine(
    engine: &mut AgentEngine,
    task: &ParsedParallelTask,
) -> AgentResponse {
    if let Some(recipe_name) = task.recipe() {
        let mut plan_args: Map<String, Value> = Map::new();
        plan_args.insert(KP_GOAL.to_string(), Value::String(recipe_name.to_string()));
        plan_args.insert(
            KP_INTENSITY.to_string(),
            Value::from(task.get_recipe_intensity()),
        );
        plan_args.insert(KP_VALIDATE.to_string(), Value::Bool(true));
        let plan_resp: AgentResponse = engine.call(AgentRequest::new(
            TOOL_AGENT_PLAN_RECIPE.to_string(),
            task.session_id().map(str::to_string),
            Value::Object(plan_args),
        ));
        if !plan_resp.get_ok() {
            return plan_resp;
        }
        let steps_val: Value = plan_resp
            .get_result()
            .get(KEY_STEPS)
            .cloned()
            .unwrap_or_else(|| Value::Array(Vec::new()));
        let mut pipe_args: Map<String, Value> = Map::new();
        pipe_args.insert(KEY_STEPS.to_string(), steps_val);
        return engine.call(AgentRequest::new(
            TOOL_PIPELINE_RUN.to_string(),
            task.session_id().map(str::to_string),
            Value::Object(pipe_args),
        ));
    }
    engine.call(AgentRequest::new(
        task.get_tool().clone(),
        task.session_id().map(str::to_string),
        task.get_args().clone(),
    ))
}

/// Formats the aggregated result JSON object returned by `parallel.execute` and `parallel.map_sessions`.
///
/// # Arguments
/// - `&[ParallelTaskRow]` - Ordered per-task execution rows (`0..N`).
/// - `usize` - Effective worker concurrency.
/// - `f64` - Total wall-clock elapsed milliseconds.
/// - `usize` - Peak observed concurrent session lanes.
/// - `Option<usize>` - Optional count of mapped sessions (`parallel.map_sessions`).
///
/// # Returns
/// `Value` - Structured JSON telemetry and ordered task result array.
pub(crate) fn format_parallel_execute_result(
    rows: &[ParallelTaskRow],
    concurrency: usize,
    wall_ms: f64,
    max_parallel_sessions: usize,
    mapped_sessions: Option<usize>,
) -> Value {
    let total: usize = rows.len();
    let mut succeeded: usize = 0;
    let mut failed: usize = 0;
    let mut sum_task_ms: f64 = 0.0;
    let mut results_json: Vec<Value> = Vec::with_capacity(total);
    for row in rows {
        if row.get_ok() {
            succeeded += 1;
        } else {
            failed += 1;
        }
        sum_task_ms += row.get_elapsed_ms();
        results_json.push(row.to_json());
    }
    let speedup: f64 = if wall_ms > 0.000_1 {
        sum_task_ms / wall_ms
    } else {
        1.0
    };
    let mut out: Map<String, Value> = Map::new();
    out.insert(K_TOTAL.to_string(), Value::from(total));
    out.insert(K_SUCCEEDED.to_string(), Value::from(succeeded));
    out.insert(K_FAILED.to_string(), Value::from(failed));
    out.insert(K_CONCURRENCY.to_string(), Value::from(concurrency));
    out.insert(KP_WALL_MS.to_string(), Value::from(wall_ms));
    out.insert(KP_SUM_TASK_MS.to_string(), Value::from(sum_task_ms));
    out.insert(K_PARALLEL_SPEEDUP.to_string(), Value::from(speedup));
    out.insert(
        KP_MAX_PARALLEL_SESSIONS.to_string(),
        Value::from(max_parallel_sessions),
    );
    if let Some(mapped) = mapped_sessions {
        out.insert(KP_MAPPED_SESSIONS.to_string(), Value::from(mapped));
    }
    out.insert(KEY_RESULTS.to_string(), Value::Array(results_json));
    Value::Object(out)
}

/// Decodes one local photo, RAW, PSD, FITS, `.darkroom`, `.dvid`/`.dcut`, or video file completely lock-free.
///
/// # Arguments
/// - `&AgentSandboxConfig` - Active sandbox policy for path validation.
/// - `usize` - Zero-based file index in `workspace.open_many`.
/// - `&Value` - `WorkspaceOpenFileSpec` JSON object.
///
/// # Returns
/// `Result<DecodedWorkspaceFile, String>` - Decoded session payload and metadata.
pub(crate) fn decode_workspace_file(
    sandbox: &AgentSandboxConfig,
    index: usize,
    spec: &Value,
) -> Result<DecodedWorkspaceFile, String> {
    let path: &str = req_str(spec, K_PATH)?;
    let requested_sid: Option<String> = opt_str(spec, KEY_SESSION_ID).map(str::to_string);
    let kind_hint: &str = opt_str(spec, K_KIND).unwrap_or(KP_AUTO);
    let ext: String = path.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    let is_video_proj: bool = ext == KP_DVID_EXT || ext == KP_DCUT_EXT;
    let is_video_media: bool =
        kind_hint == KP_VIDEO || (kind_hint == KP_AUTO && KP_VIDEO_EXTS.contains(&ext.as_str()));
    if is_video_proj {
        let bytes: Vec<u8> = read_sandboxed_file(sandbox, path)?;
        let text: String = String::from_utf8(bytes).map_err(|_| ERR_INVALID_UTF8.to_string())?;
        let proj: TimelineProject = if ext == KP_DCUT_EXT || !text.trim_start().starts_with('{') {
            TimelineProject::from_legacy_dcut(&text)?
        } else {
            TimelineProject::from_json(&text)?
        };
        sandbox::validate_timeline_project_paths(sandbox, &proj)?;
        let vs: VideoSession = VideoSession::new(proj);
        let est_bytes: usize = sandbox::estimate_video_bytes(&vs);
        return Ok(DecodedWorkspaceFile {
            index,
            path: path.to_string(),
            requested_sid,
            payload: SessionPayload::Video(Box::new(vs)),
            kind: KP_VIDEO.to_string(),
            estimated_bytes: est_bytes,
            raw_mode: None,
        });
    }
    if is_video_media {
        let resolved: PathBuf = sandbox.validate_read_path(path)?;
        #[cfg(not(target_arch = "wasm32"))]
        if !resolved.is_file() {
            return Err(format!("{ERR_VIDEO_FILE_NOT_FOUND}: {path}"));
        }
        let resolved_str: String = resolved.to_string_lossy().to_string();
        let probe_res: Result<MediaProbe, String> = VideoIo::probe_file(&resolved_str);
        let (width, height, fps, duration_sec): (u32, u32, f64, f64) = match probe_res {
            Ok(probe) => (
                probe.get_width().max(16),
                probe.get_height().max(16),
                opt_f64(spec, KP_FPS, probe.fps().unwrap_or(30.0)),
                opt_f64(spec, K_DURATION_SEC, probe.duration_sec().unwrap_or(5.0)).max(0.05),
            ),
            Err(_) => {
                let fallback_fps: f64 = opt_f64(spec, KP_FPS, 30.0);
                let fallback_dur: f64 = opt_f64(spec, K_DURATION_SEC, 5.0).max(0.05);
                (1920, 1080, fallback_fps, fallback_dur)
            }
        };
        let stem: String = Path::new(path)
            .file_stem()
            .and_then(|s: &OsStr| s.to_str())
            .filter(|s: &&str| !s.is_empty())
            .unwrap_or(KP_DEFAULT_PROJECT_NAME)
            .to_string();
        let proj: TimelineProject = TimelineProject::new(stem.clone(), width, height, fps);
        let mut vs: VideoSession = VideoSession::new(proj);
        let track_id: u64 = vs
            .get_project()
            .get_video_tracks()
            .first()
            .map(|t: &VideoTrack| t.get_id())
            .ok_or_else(|| ERR_NO_TRACK.to_string())?;
        let clip_name: String = if stem.is_empty() {
            KP_DEFAULT_CLIP_NAME.to_string()
        } else {
            stem
        };
        let clip: VideoClip =
            VideoClip::from_video(0, clip_name, resolved_str, 0.0, 0.0, duration_sec);
        let _: u64 = vs.add_video_clip(track_id, clip)?;
        let est_bytes: usize = sandbox::estimate_video_bytes(&vs);
        return Ok(DecodedWorkspaceFile {
            index,
            path: path.to_string(),
            requested_sid,
            payload: SessionPayload::Video(Box::new(vs)),
            kind: KP_VIDEO.to_string(),
            estimated_bytes: est_bytes,
            raw_mode: None,
        });
    }
    let bytes: Vec<u8> = read_sandboxed_file(sandbox, path)?;
    let mut raw_mode: Option<String> = None;
    let doc: Document = if ext == K_DARKROOM_EXT {
        Document::decode(&bytes)?
    } else if ext == K_PSD_EXT || ext == K_PSB_EXT {
        let compat: bool = opt_bool(spec, K_PSD_COMPAT, true);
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
        let opts: RawDevelopOptions = match spec.get(KP_RAW_OPTIONS) {
            Some(v) => validation::deserialize_with_defaults(v, KP_RAW_OPTIONS)?,
            None => RawDevelopOptions::default(),
        };
        let allow_preview_fallback: bool = opt_bool(spec, KP_RAW_PREVIEW_FALLBACK, true);
        match Formats::decode_raw_with_options(&bytes, &opts) {
            Ok(img) => {
                raw_mode = Some(KP_RAW_DEMOSAIC.to_string());
                Document::new(img)?
            }
            Err(raw_err) => {
                if allow_preview_fallback {
                    let preview_img: Rgba32FImage = Formats::decode_raw_thumbnail(&bytes, 2048)?;
                    raw_mode = Some(KP_RAW_EMBEDDED_PREVIEW.to_string());
                    Document::new(preview_img)?
                } else {
                    return Err(raw_err);
                }
            }
        }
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
    let est_bytes: usize = sandbox::estimate_document_bytes(&doc);
    Ok(DecodedWorkspaceFile {
        index,
        path: path.to_string(),
        requested_sid,
        payload: SessionPayload::Photo(doc),
        kind: KP_PHOTO.to_string(),
        estimated_bytes: est_bytes,
        raw_mode,
    })
}

/// Decodes a list of `WorkspaceOpenFileSpec` objects in parallel across a bounded Rayon pool.
///
/// # Arguments
/// - `&AgentSandboxConfig` - Sandbox policy for upfront path validation and file reads.
/// - `&[Value]` - Array of `WorkspaceOpenFileSpec` JSON objects.
/// - `usize` - Bounded thread count (`1..=32`).
///
/// # Returns
/// `Result<Vec<Result<DecodedWorkspaceFile, String>>, String>` - Ordered decode outcomes after upfront sandbox check.
pub(crate) fn decode_workspace_files_parallel(
    sandbox: &AgentSandboxConfig,
    files: &[Value],
    concurrency: usize,
) -> Result<Vec<Result<DecodedWorkspaceFile, String>>, String> {
    if files.is_empty() {
        return Err(ERR_WORKSPACE_NO_FILES.to_string());
    }
    for spec in files {
        let path: &str = req_str(spec, K_PATH)?;
        let _: PathBuf = sandbox.validate_read_path(path)?;
    }
    let total: usize = files.len();
    #[cfg(not(target_arch = "wasm32"))]
    if concurrency > 1 && total > 1 {
        let threads: usize = concurrency.min(total);
        if let Ok(pool) = ThreadPoolBuilder::new().num_threads(threads).build() {
            return Ok(pool.install(|| {
                (0..total)
                    .into_par_iter()
                    .map(|idx: usize| decode_workspace_file(sandbox, idx, &files[idx]))
                    .collect()
            }));
        }
        return Ok((0..total)
            .into_par_iter()
            .map(|idx: usize| decode_workspace_file(sandbox, idx, &files[idx]))
            .collect());
    }
    #[cfg(target_arch = "wasm32")]
    let _: usize = concurrency;
    Ok((0..total)
        .map(|idx: usize| decode_workspace_file(sandbox, idx, &files[idx]))
        .collect())
}

/// Resamples a flat single-channel coverage mask from `(src_w, src_h)` to `(dst_w, dst_h)`.
///
/// # Arguments
/// - `&[f32]` - Source mask values in `0..=1`.
/// - `u32` - Source width.
/// - `u32` - Source height.
/// - `u32` - Target width.
/// - `u32` - Target height.
/// - `ResampleFilter` - Resampling filter.
///
/// # Returns
/// `Result<Vec<f32>, String>` - Resampled mask clamped to `0.0..=1.0`.
fn resample_mask_f32(
    mask: &[f32],
    src_w: u32,
    src_h: u32,
    dst_w: u32,
    dst_h: u32,
    filter: ResampleFilter,
) -> Result<Vec<f32>, String> {
    let expected: usize = (src_w as usize).saturating_mul(src_h as usize);
    if mask.len() != expected {
        return Err(ERR_INVALID_ARG.to_string());
    }
    let mut img: Rgba32FImage = Rgba32FImage::new(src_w, src_h);
    for y in 0..src_h {
        let row_off: usize = (y as usize).saturating_mul(src_w as usize);
        for x in 0..src_w {
            let v: f32 = mask[row_off + x as usize];
            img.put_pixel(x, y, Rgba([v, v, v, 1.0]));
        }
    }
    let resized: Rgba32FImage = Resampler::resize(&img, dst_w, dst_h, filter)?;
    let mut out: Vec<f32> = Vec::with_capacity((dst_w as usize).saturating_mul(dst_h as usize));
    for y in 0..dst_h {
        for x in 0..dst_w {
            out.push(resized.get_pixel(x, y)[0].clamp(0.0, 1.0));
        }
    }
    Ok(out)
}

/// Transfers one layer with full non-destructive metadata, Blend-If and resampled mask between two photo documents.
///
/// # Arguments
/// - `&Document` - Source photo document.
/// - `&mut Document` - Target photo document.
/// - `&Value` - Transfer arguments (`layer_index`, `name`, `resample`, `preserve_props`, `preserve_mask`).
///
/// # Returns
/// `Result<(usize, bool, u32, u32, Value), String>` - `(source_layer_index, resampled, width, height, layers_json)`.
pub(crate) fn transfer_layer_between_docs(
    src_doc: &Document,
    dst_doc: &mut Document,
    args: &Value,
) -> Result<(usize, bool, u32, u32, Value), String> {
    let preserve_props: bool = opt_bool(args, K_PRESERVE_PROPS, true);
    let preserve_mask: bool = opt_bool(args, KP_PRESERVE_MASK, true);
    let name_override: Option<String> = opt_str(args, K_NAME).map(str::to_string);
    let resample: ResampleFilter = match args.get(K_RESAMPLE) {
        Some(v) => validation::deserialize_at(v, K_RESAMPLE)?,
        None => ResampleFilter::Lanczos3,
    };
    let idx: usize = args
        .get(K_LAYER_INDEX)
        .and_then(Value::as_u64)
        .map_or_else(|| src_doc.active(), |v: u64| v as usize);
    let layer: &Layer = src_doc
        .layers()
        .get(idx)
        .ok_or_else(|| format!("{ERR_LAYER_INDEX_OOB}: {idx}"))?;
    let layer_name: String = name_override.unwrap_or_else(|| layer.get_name_ref().clone());
    let src_img: Rgba32FImage = layer.source_image().clone();
    let (src_w, src_h): (u32, u32) = src_img.dimensions();
    let (dst_w, dst_h): (u32, u32) = dst_doc.active_image().dimensions();
    let resampled: bool = src_w != dst_w || src_h != dst_h;
    let placed_img: Rgba32FImage = if resampled {
        Resampler::resize(&src_img, dst_w, dst_h, resample)?
    } else {
        src_img
    };
    let visible: bool = layer.get_visible();
    let opacity: f32 = layer.get_opacity();
    let fill_opacity: f32 = layer.get_fill_opacity();
    let blend: Blend = layer.get_blend();
    let clipped: bool = layer.get_clipped();
    let lock_alpha: bool = layer.get_lock_alpha();
    let lock_pixels: bool = layer.get_lock_pixels();
    let curves: [[f32; 5]; 4] = layer.curves();
    let adjustment: Option<LayerAdjustment> = layer.get_adjustment().cloned();
    let style: Option<LayerStyle> = layer.get_style().cloned();
    let blend_if_cfg: Option<BlendIfConfig> = layer.get_blend_if_config();
    let mask_enabled: bool = layer.get_mask_enabled();
    let mask_density: f32 = layer.get_mask_density();
    let mask_feather: f32 = layer.get_mask_feather();
    let mask_linked: bool = layer.get_mask_linked();
    let transferred_mask: Option<Vec<f32>> = if preserve_mask {
        match layer.mask() {
            Some(m) => {
                if resampled {
                    Some(resample_mask_f32(m, src_w, src_h, dst_w, dst_h, resample)?)
                } else {
                    Some(m.to_vec())
                }
            }
            None => None,
        }
    } else {
        None
    };
    dst_doc.edit(Edit::Add(layer_name, placed_img))?;
    if preserve_props {
        dst_doc.edit(Edit::Opacity(opacity))?;
        dst_doc.edit(Edit::SetFillOpacity(fill_opacity))?;
        dst_doc.edit(Edit::Blend(blend))?;
        if !visible {
            dst_doc.edit(Edit::Toggle)?;
        }
        if clipped {
            dst_doc.edit(Edit::ToggleClipping)?;
        }
        if lock_alpha {
            dst_doc.edit(Edit::SetLockAlpha(true))?;
        }
        if lock_pixels {
            dst_doc.edit(Edit::SetLockPixels(true))?;
        }
        dst_doc.edit(Edit::Curves(curves))?;
        if adjustment.is_some() {
            dst_doc.edit(Edit::SetAdjustment(adjustment))?;
        }
        if style.is_some() {
            dst_doc.edit(Edit::SetLayerStyle(style))?;
        }
        if blend_if_cfg.is_some() {
            dst_doc.edit(Edit::SetBlendIfConfig(blend_if_cfg))?;
        }
    }
    if let Some(mask_data) = transferred_mask {
        dst_doc.edit(Edit::Coverage(mask_data, false))?;
        dst_doc.edit(Edit::RevealSelection)?;
        if !mask_enabled {
            dst_doc.edit(Edit::ToggleMask)?;
        }
        dst_doc.edit(Edit::SetMaskDensity(mask_density))?;
        dst_doc.edit(Edit::SetMaskFeather(mask_feather))?;
        dst_doc.edit(Edit::SetMaskLinked(mask_linked))?;
    }
    Ok((idx, resampled, dst_w, dst_h, photo::layers_json(dst_doc)))
}

/// Computes the average OKLab `(L, a, b)` coordinates across a linear RGBA32F image.
///
/// # Arguments
/// - `&Rgba32FImage` - Input image.
///
/// # Returns
/// `[f32; 3]` - Mean OKLab `(L, a, b)`.
fn mean_oklab(img: &Rgba32FImage) -> [f32; 3] {
    let (w, h): (u32, u32) = img.dimensions();
    let step_x: u32 = (w / 64).max(1);
    let step_y: u32 = (h / 64).max(1);
    let mut sum_l: f64 = 0.0;
    let mut sum_a: f64 = 0.0;
    let mut sum_b: f64 = 0.0;
    let mut count: u64 = 0;
    let mut y: u32 = 0;
    while y < h {
        let mut x: u32 = 0;
        while x < w {
            let px: &Rgba<f32> = img.get_pixel(x, y);
            let lab: [f32; 3] =
                ColorMath::linear_to_oklab([px[0].max(0.0), px[1].max(0.0), px[2].max(0.0)]);
            sum_l += lab[0] as f64;
            sum_a += lab[1] as f64;
            sum_b += lab[2] as f64;
            count += 1;
            x += step_x;
        }
        y += step_y;
    }
    let inv: f64 = 1.0 / (count.max(1) as f64);
    [
        (sum_l * inv) as f32,
        (sum_a * inv) as f32,
        (sum_b * inv) as f32,
    ]
}

/// Resolves an explicit clip ID or the first video clip ID on a [`VideoSession`].
///
/// # Arguments
/// - `&VideoSession` - Target video timeline session.
/// - `Option<u64>` - Optional explicit clip ID.
///
/// # Returns
/// `Result<u64, String>` - Resolved existing video clip ID.
fn resolve_video_clip_id(vs: &VideoSession, explicit: Option<u64>) -> Result<u64, String> {
    if let Some(cid) = explicit {
        if vs.find_clip(cid).is_some() {
            return Ok(cid);
        }
        return Err(ERR_CLIP_NOT_FOUND.to_string());
    }
    for track in vs.get_project().get_video_tracks() {
        if let Some(first) = track.get_clips().first() {
            return Ok(first.get_id());
        }
    }
    Err(ERR_VIDEO_NO_CLIPS.to_string())
}

/// Renders one linear RGBA32F reference frame from an immutable [`SessionEntry`].
///
/// # Arguments
/// - `&SessionEntry` - Source photo or video session entry.
/// - `f64` - Timestamp in seconds when reading a video timeline.
///
/// # Returns
/// `Result<Rgba32FImage, String>` - Rendered linear frame.
fn render_entry_frame_readonly(
    entry: &SessionEntry,
    time_sec: f64,
) -> Result<Rgba32FImage, String> {
    match entry.get_payload() {
        SessionPayload::Photo(doc) => Ok(doc.render()),
        SessionPayload::Video(vs) => {
            let mut cloned_vs: VideoSession = (**vs).clone();
            cloned_vs.render_frame_at(time_sec)
        }
    }
}

/// Transfers color grading or OKLab shot color matching from `src` to `dst` completely in memory.
///
/// # Arguments
/// - `&SessionEntry` - Source session entry (photo or video).
/// - `&mut SessionEntry` - Target session entry (photo or video).
/// - `&Value` - Transfer arguments (`mode`, `source_clip_id`, `target_clip_id`, `copy_effects`, `strength`, `source_time_sec`, `target_time_sec`).
///
/// # Returns
/// `Result<Value, String>` - Structured grade transfer summary JSON.
pub(crate) fn transfer_grade_between_entries(
    src: &SessionEntry,
    dst: &mut SessionEntry,
    args: &Value,
) -> Result<Value, String> {
    let mode_req: &str = opt_str(args, K_MODE).unwrap_or(KP_AUTO);
    let copy_effects: bool = opt_bool(args, KP_COPY_EFFECTS, false);
    let strength: f32 = opt_f32(args, K_STRENGTH, 1.0).clamp(0.0, 1.0);
    let src_time: f64 = opt_f64(args, KP_SOURCE_TIME_SEC, 0.0);
    let dst_time: f64 = opt_f64(args, KP_TARGET_TIME_SEC, 0.0);
    let src_clip_opt: Option<u64> = args.get(KP_SOURCE_CLIP_ID).and_then(Value::as_u64);
    let dst_clip_opt: Option<u64> = args.get(KP_TARGET_CLIP_ID).and_then(Value::as_u64);
    let src_is_video: bool = matches!(src.get_payload(), SessionPayload::Video(_));
    let dst_is_video: bool = matches!(dst.get_payload(), SessionPayload::Video(_));
    let effective_mode: &str = if mode_req == KP_AUTO {
        if src_is_video && dst_is_video {
            KP_CLIP_GRADE
        } else {
            KP_OKLAB_MATCH
        }
    } else {
        mode_req
    };
    if effective_mode == KP_CLIP_GRADE {
        let SessionPayload::Video(src_vs) = src.get_payload() else {
            return Err(ERR_GRADE_MODE_CLIP_ONLY.to_string());
        };
        let src_cid: u64 = resolve_video_clip_id(src_vs, src_clip_opt)?;
        let src_clip: &VideoClip = src_vs
            .find_clip(src_cid)
            .ok_or_else(|| ERR_CLIP_NOT_FOUND.to_string())?;
        let cloned_grade: VideoPsGrade = src_clip.get_grade().clone();
        let cloned_effects: Vec<VideoEffect> = src_clip.get_effects().clone();
        let SessionPayload::Video(dst_vs) = dst.get_mut_payload() else {
            return Err(ERR_GRADE_MODE_CLIP_ONLY.to_string());
        };
        let dst_cid: u64 = resolve_video_clip_id(dst_vs, dst_clip_opt)?;
        let mut effects_copied: usize = 0;
        dst_vs.mutate_clip(dst_cid, |c: &mut VideoClip| {
            let _: &mut VideoClip = c.set_grade(cloned_grade);
            if copy_effects {
                effects_copied = cloned_effects.len();
                let _: &mut VideoClip = c.set_effects(cloned_effects);
            }
        })?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(
            K_SOURCE_SESSION_ID.to_string(),
            Value::String(src.get_id().clone()),
        );
        out.insert(
            K_TARGET_SESSION_ID.to_string(),
            Value::String(dst.get_id().clone()),
        );
        out.insert(K_MODE.to_string(), Value::String(KP_CLIP_GRADE.to_string()));
        out.insert(KP_SOURCE_CLIP_ID.to_string(), Value::from(src_cid));
        out.insert(KP_TARGET_CLIP_ID.to_string(), Value::from(dst_cid));
        out.insert(KP_COPIED_EFFECTS.to_string(), Value::from(effects_copied));
        out.insert(K_STRENGTH.to_string(), Value::from(strength));
        return Ok(Value::Object(out));
    }
    let src_frame: Rgba32FImage = render_entry_frame_readonly(src, src_time)?;
    match dst.get_mut_payload() {
        SessionPayload::Photo(dst_doc) => {
            let matched: Rgba32FImage =
                VideoIo::match_clip_color(dst_doc.active_image(), &src_frame, strength);
            let (w, h): (u32, u32) = matched.dimensions();
            dst_doc.edit(Edit::Filter(matched))?;
            let mut out: Map<String, Value> = Map::new();
            out.insert(
                K_SOURCE_SESSION_ID.to_string(),
                Value::String(src.get_id().clone()),
            );
            out.insert(
                K_TARGET_SESSION_ID.to_string(),
                Value::String(dst.get_id().clone()),
            );
            out.insert(
                K_MODE.to_string(),
                Value::String(KP_OKLAB_MATCH.to_string()),
            );
            out.insert(K_WIDTH.to_string(), Value::from(w));
            out.insert(K_HEIGHT.to_string(), Value::from(h));
            out.insert(K_STRENGTH.to_string(), Value::from(strength));
            out.insert(KP_COPIED_EFFECTS.to_string(), Value::from(0));
            Ok(Value::Object(out))
        }
        SessionPayload::Video(dst_vs) => {
            let dst_frame: Rgba32FImage = dst_vs.render_frame_at(dst_time)?;
            let src_lab: [f32; 3] = mean_oklab(&src_frame);
            let dst_lab: [f32; 3] = mean_oklab(&dst_frame);
            let dl: f32 = (src_lab[0] - dst_lab[0]) * strength;
            let da: f32 = (src_lab[1] - dst_lab[1]) * strength;
            let db: f32 = (src_lab[2] - dst_lab[2]) * strength;
            let dst_cid: u64 = resolve_video_clip_id(dst_vs, dst_clip_opt)?;
            dst_vs.mutate_clip(dst_cid, |c: &mut VideoClip| {
                let adj: &mut Adjustments = c.get_mut_grade().get_mut_adjustments();
                let exp: f32 = (adj.get_exposure() + dl * 2.0).clamp(-4.0, 4.0);
                let temp: f32 = (adj.get_temperature() + db * 2.5).clamp(-1.0, 1.0);
                let tint: f32 = (adj.get_tint() + da * 2.5).clamp(-1.0, 1.0);
                let _: &mut Adjustments = adj.set_exposure(exp);
                let _: &mut Adjustments = adj.set_temperature(temp);
                let _: &mut Adjustments = adj.set_tint(tint);
            })?;
            let mut out: Map<String, Value> = Map::new();
            out.insert(
                K_SOURCE_SESSION_ID.to_string(),
                Value::String(src.get_id().clone()),
            );
            out.insert(
                K_TARGET_SESSION_ID.to_string(),
                Value::String(dst.get_id().clone()),
            );
            out.insert(
                K_MODE.to_string(),
                Value::String(KP_OKLAB_MATCH.to_string()),
            );
            out.insert(KP_TARGET_CLIP_ID.to_string(), Value::from(dst_cid));
            out.insert(K_STRENGTH.to_string(), Value::from(strength));
            out.insert(KP_COPIED_EFFECTS.to_string(), Value::from(0));
            Ok(Value::Object(out))
        }
    }
}

/// Formats one open [`SessionEntry`] row for `workspace.list_projects`.
///
/// # Arguments
/// - `&SessionEntry` - Open photo or video session entry.
/// - `usize` - Active background job count referencing this session.
///
/// # Returns
/// `Value` - Structured project descriptor object.
pub(crate) fn format_project_row(entry: &SessionEntry, active_jobs: usize) -> Value {
    let payload_bytes: usize = sandbox::estimate_payload_bytes(entry.get_payload());
    let cp_bytes: usize =
        entry
            .get_checkpoints()
            .values()
            .fold(0_usize, |acc: usize, cp: &SessionCheckpoint| {
                acc.saturating_add(sandbox::estimate_payload_bytes(cp.get_payload()))
            });
    let est_bytes: usize = payload_bytes.saturating_add(cp_bytes);
    let cp_names: Vec<Value> = entry
        .get_checkpoints()
        .keys()
        .map(|k: &String| Value::String(k.clone()))
        .collect();
    let mut row: Map<String, Value> = Map::new();
    row.insert(
        KEY_SESSION_ID.to_string(),
        Value::String(entry.get_id().clone()),
    );
    row.insert(K_REVISION.to_string(), Value::from(entry.get_revision()));
    row.insert(
        KP_SAVED_REVISION.to_string(),
        Value::from(entry.get_saved_revision()),
    );
    row.insert(K_DIRTY.to_string(), Value::Bool(entry.is_dirty()));
    row.insert(KP_ESTIMATED_BYTES.to_string(), Value::from(est_bytes));
    row.insert(
        KP_CHECKPOINT_COUNT.to_string(),
        Value::from(entry.get_checkpoints().len()),
    );
    row.insert(KP_CHECKPOINTS.to_string(), Value::Array(cp_names));
    row.insert(
        KP_SOURCE_PATH.to_string(),
        entry
            .source_path()
            .map_or(Value::Null, |p: &str| Value::String(p.to_string())),
    );
    row.insert(KP_ACTIVE_JOBS.to_string(), Value::from(active_jobs));
    match entry.get_payload() {
        SessionPayload::Photo(doc) => {
            let (w, h): (u32, u32) = doc.active_image().dimensions();
            row.insert(K_KIND.to_string(), Value::String(KP_PHOTO.to_string()));
            row.insert(K_WIDTH.to_string(), Value::from(w));
            row.insert(K_HEIGHT.to_string(), Value::from(h));
            row.insert(K_LAYER_COUNT.to_string(), Value::from(doc.layers().len()));
        }
        SessionPayload::Video(vs) => {
            let clip_count: usize = vs
                .get_project()
                .get_video_tracks()
                .iter()
                .map(|t: &VideoTrack| t.get_clips().len())
                .sum();
            row.insert(K_KIND.to_string(), Value::String(KP_VIDEO.to_string()));
            row.insert(
                K_WIDTH.to_string(),
                Value::from(vs.get_project().get_width()),
            );
            row.insert(
                K_HEIGHT.to_string(),
                Value::from(vs.get_project().get_height()),
            );
            row.insert(KP_FPS.to_string(), Value::from(vs.get_project().get_fps()));
            row.insert(
                K_DURATION_SEC.to_string(),
                Value::from(vs.get_project().duration_sec()),
            );
            row.insert(KP_CLIP_COUNT.to_string(), Value::from(clip_count));
        }
    }
    Value::Object(row)
}

/// Builds the structured JSON response for `workspace.memory_stats`.
///
/// # Arguments
/// - `&[(String, String, usize, usize, u64)]` - Per-project tuples `(sid, kind, payload_bytes, cp_bytes, revision)`.
/// - `usize` - Preview cache byte footprint.
/// - `usize` - Preview cache entry count.
/// - `usize` - Broadcast scopes cache entry count.
/// - `usize` - Scopes PNG cache entry count.
/// - `&AgentSandboxConfig` - Active sandbox configuration for budget ceilings.
/// - `usize` - Active background job count.
///
/// # Returns
/// `Value` - Structured workspace memory telemetry object.
pub(crate) fn build_memory_stats_value(
    per_project: &[(String, String, usize, usize, u64)],
    preview_cache_bytes: usize,
    preview_cache_entries: usize,
    scopes_cache_entries: usize,
    scopes_png_entries: usize,
    sandbox: &AgentSandboxConfig,
    active_jobs: usize,
) -> Value {
    let mut session_bytes: usize = 0;
    let mut checkpoint_bytes: usize = 0;
    let mut rows: Vec<Value> = Vec::with_capacity(per_project.len());
    for (sid, kind, p_bytes, c_bytes, rev) in per_project {
        session_bytes = session_bytes.saturating_add(*p_bytes);
        checkpoint_bytes = checkpoint_bytes.saturating_add(*c_bytes);
        let mut row: Map<String, Value> = Map::new();
        row.insert(KEY_SESSION_ID.to_string(), Value::String(sid.clone()));
        row.insert(K_KIND.to_string(), Value::String(kind.clone()));
        row.insert(KP_PAYLOAD_BYTES.to_string(), Value::from(*p_bytes));
        row.insert(KP_CHECKPOINT_BYTES.to_string(), Value::from(*c_bytes));
        row.insert(
            KP_TOTAL_BYTES.to_string(),
            Value::from(p_bytes.saturating_add(*c_bytes)),
        );
        row.insert(K_REVISION.to_string(), Value::from(*rev));
        rows.push(Value::Object(row));
    }
    let total_bytes: usize = session_bytes
        .saturating_add(checkpoint_bytes)
        .saturating_add(preview_cache_bytes);
    let max_mem: usize = sandbox.get_max_memory_bytes().max(1);
    let pressure_ratio: f64 = (total_bytes as f64) / (max_mem as f64);
    let mut out: Map<String, Value> = Map::new();
    out.insert(KP_SESSION_COUNT.to_string(), Value::from(per_project.len()));
    out.insert(
        KP_MAX_SESSIONS.to_string(),
        Value::from(sandbox.get_max_sessions()),
    );
    out.insert(KP_SESSION_BYTES.to_string(), Value::from(session_bytes));
    out.insert(
        KP_CHECKPOINT_BYTES.to_string(),
        Value::from(checkpoint_bytes),
    );
    out.insert(
        KP_PREVIEW_CACHE_BYTES.to_string(),
        Value::from(preview_cache_bytes),
    );
    out.insert(
        KP_PREVIEW_CACHE_ENTRIES.to_string(),
        Value::from(preview_cache_entries),
    );
    out.insert(
        KP_SCOPES_CACHE_ENTRIES.to_string(),
        Value::from(scopes_cache_entries),
    );
    out.insert(
        KP_SCOPES_PNG_ENTRIES.to_string(),
        Value::from(scopes_png_entries),
    );
    out.insert(KP_TOTAL_BYTES.to_string(), Value::from(total_bytes));
    out.insert(KP_MAX_MEMORY_BYTES.to_string(), Value::from(max_mem));
    out.insert(KP_PRESSURE_RATIO.to_string(), Value::from(pressure_ratio));
    out.insert(KP_ACTIVE_JOBS.to_string(), Value::from(active_jobs));
    out.insert(KP_PROJECTS.to_string(), Value::Array(rows));
    Value::Object(out)
}

/// Executes one isolated per-session lane for `parallel.execute` on standalone [`AgentEngine`].
///
/// # Arguments
/// - `(String, SessionEntry, Vec<ParsedParallelTask>)` - Owned session ID, entry, and ordered tasks for this lane.
/// - `&EngineLaneCtx` - Shared lane configuration and atomic concurrency counters.
///
/// # Returns
/// `ParallelLaneOutcome` - Updated session entry, auxiliary created sessions, and ordered task rows.
fn execute_engine_lane(
    lane: (String, SessionEntry, Vec<ParsedParallelTask>),
    ctx: &EngineLaneCtx,
) -> ParallelLaneOutcome {
    let (sid, entry, group): (String, SessionEntry, Vec<ParsedParallelTask>) = lane;
    let cur: usize = ctx.get_active_ctr().fetch_add(1, Ordering::SeqCst) + 1;
    let _: usize = ctx.get_max_par_ctr().fetch_max(cur, Ordering::SeqCst);
    let atomic_per_session: bool = ctx.get_atomic_per_session();
    let fail_fast: bool = ctx.get_fail_fast();
    let parent_cancel: Option<Arc<AtomicBool>> = ctx.parent_cancel();
    let backup: Option<SessionEntry> = if atomic_per_session {
        Some(entry.clone())
    } else {
        None
    };
    let mut worker: AgentEngine = AgentEngine::with_sandbox(ctx.get_sandbox().clone());
    worker.set_presets(ctx.get_presets().clone());
    worker.set_macros(ctx.get_macros().clone());
    worker.set_mcp_log_level(ctx.get_log_level().clone());
    *worker.get_mut_ui_bridge() = Arc::clone(ctx.get_ui_bridge());
    worker.set_next_session_num_arc(Arc::clone(ctx.get_next_session_num()));
    worker.set_cancel_flag_arc(parent_cancel.clone());
    worker.get_mut_sessions().insert(sid.clone(), entry);
    worker.set_active_session(Some(sid.clone()));
    let mut rows: Vec<ParallelTaskRow> = Vec::with_capacity(group.len());
    let mut lane_failed: bool = false;
    for (pos, task) in group.iter().enumerate() {
        let cancelled: bool = parent_cancel
            .as_ref()
            .is_some_and(|f: &Arc<AtomicBool>| f.load(Ordering::SeqCst));
        if cancelled || (fail_fast && ctx.get_fail_flag().load(Ordering::SeqCst)) {
            lane_failed = true;
            rows.push(ParallelTaskRow {
                index: task.get_index(),
                id: task.get_id().clone(),
                tool: task.get_tool().clone(),
                session_id: Some(sid.clone()),
                ok: false,
                revision: 0,
                result: Value::Null,
                error: Some(ERR_JOB_CANCELLED.to_string()),
                rolled_back: false,
                elapsed_ms: 0.0,
            });
            if atomic_per_session {
                for rem_task in &group[pos + 1..] {
                    rows.push(ParallelTaskRow {
                        index: rem_task.get_index(),
                        id: rem_task.get_id().clone(),
                        tool: rem_task.get_tool().clone(),
                        session_id: Some(sid.clone()),
                        ok: false,
                        revision: 0,
                        result: Value::Null,
                        error: Some(ERR_TASK_ROLLED_BACK.to_string()),
                        rolled_back: true,
                        elapsed_ms: 0.0,
                    });
                }
                break;
            }
            continue;
        }
        let t0: BenchTimer = bench_start();
        let resp: AgentResponse = execute_single_task_on_engine(&mut worker, task);
        let elapsed: f64 = bench_elapsed_ms(t0);
        if !resp.get_ok() {
            lane_failed = true;
            if fail_fast {
                ctx.get_fail_flag().store(true, Ordering::SeqCst);
            }
        }
        rows.push(ParallelTaskRow {
            index: task.get_index(),
            id: task.get_id().clone(),
            tool: task.get_tool().clone(),
            session_id: resp
                .session_id()
                .map(str::to_string)
                .or_else(|| Some(sid.clone())),
            ok: resp.get_ok(),
            revision: resp.get_revision(),
            result: resp.get_result().clone(),
            error: resp.error().map(str::to_string),
            rolled_back: false,
            elapsed_ms: elapsed,
        });
        if lane_failed && atomic_per_session {
            for rem_task in &group[pos + 1..] {
                rows.push(ParallelTaskRow {
                    index: rem_task.get_index(),
                    id: rem_task.get_id().clone(),
                    tool: rem_task.get_tool().clone(),
                    session_id: Some(sid.clone()),
                    ok: false,
                    revision: 0,
                    result: Value::Null,
                    error: Some(ERR_TASK_ROLLED_BACK.to_string()),
                    rolled_back: true,
                    elapsed_ms: 0.0,
                });
            }
            break;
        }
    }
    let (final_entry, aux_map): (Option<SessionEntry>, BTreeMap<String, SessionEntry>) =
        if lane_failed && atomic_per_session {
            for row in &mut rows {
                row.set_rolled_back(true);
            }
            let restored: Option<SessionEntry> =
                backup.or_else(|| worker.get_mut_sessions().remove(&sid));
            (restored, BTreeMap::new())
        } else {
            let main_e: Option<SessionEntry> = worker.get_mut_sessions().remove(&sid).or(backup);
            let aux: BTreeMap<String, SessionEntry> = worker.get_sessions().clone();
            (main_e, aux)
        };
    let _: usize = ctx.get_active_ctr().fetch_sub(1, Ordering::SeqCst);
    (sid, final_entry, aux_map, rows)
}

/// Runs a parsed task list across disjoint open sessions in parallel on standalone [`AgentEngine`].
///
/// # Arguments
/// - `&mut AgentEngine` - Engine hosting open sessions.
/// - `&[ParsedParallelTask]` - Parsed ordered tasks.
/// - `usize` - Bounded Rayon concurrency (`1..=32`).
/// - `bool` - Whether to stop remaining tasks on failure and return an error.
/// - `bool` - Whether to roll back any single session whose task fails.
/// - `Option<usize>` - Optional mapped session count for `parallel.map_sessions`.
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Aggregated parallel execution report.
fn execute_tasks_on_engine(
    engine: &mut AgentEngine,
    tasks: &[ParsedParallelTask],
    concurrency: usize,
    fail_fast: bool,
    atomic_per_session: bool,
    mapped_sessions: Option<usize>,
) -> Result<(Option<String>, u64, Value), String> {
    let wall_start: BenchTimer = bench_start();
    let active_snap: Option<String> = engine.active_session().map(str::to_string);
    let mut first_other_for_sid: BTreeMap<String, usize> = BTreeMap::new();
    let mut global_other_idx: Option<usize> = None;
    let mut is_single_lane_flags: Vec<bool> = Vec::with_capacity(tasks.len());
    for task in tasks {
        let single: bool = if let Some(sid) = task.session_id() {
            engine.get_sessions().contains_key(sid)
                && !hub::tool_requires_hub_or_multi(task.get_tool(), task.get_args())
        } else {
            false
        };
        is_single_lane_flags.push(single);
        if !single {
            let refs: BTreeSet<String> = hub::collect_referenced_session_ids(
                task.get_tool(),
                task.session_id(),
                task.get_args(),
                active_snap.as_deref(),
            );
            if refs.is_empty() {
                global_other_idx = Some(
                    global_other_idx
                        .map_or(task.get_index(), |cur: usize| cur.min(task.get_index())),
                );
            } else {
                for rsid in refs {
                    first_other_for_sid
                        .entry(rsid)
                        .and_modify(|cur: &mut usize| *cur = (*cur).min(task.get_index()))
                        .or_insert(task.get_index());
                }
            }
        }
    }
    let mut ordered_sids: BTreeSet<String> = BTreeSet::new();
    for (pos, task) in tasks.iter().enumerate() {
        if is_single_lane_flags[pos]
            && let Some(sid) = task.session_id()
        {
            let blocked_by_sid: bool = first_other_for_sid
                .get(sid)
                .is_some_and(|&o_idx: &usize| o_idx < task.get_index());
            let blocked_by_global: bool =
                global_other_idx.is_some_and(|g_idx: usize| g_idx < task.get_index());
            if blocked_by_sid || blocked_by_global {
                ordered_sids.insert(sid.to_string());
            }
        }
    }
    let mut lane_tasks: BTreeMap<String, Vec<ParsedParallelTask>> = BTreeMap::new();
    let mut sequential_tasks: Vec<ParsedParallelTask> = Vec::new();
    for (pos, task) in tasks.iter().enumerate() {
        if is_single_lane_flags[pos]
            && let Some(sid) = task.session_id()
            && !ordered_sids.contains(sid)
        {
            lane_tasks
                .entry(sid.to_string())
                .or_default()
                .push(task.clone());
        } else {
            sequential_tasks.push(task.clone());
        }
    }
    let mut extracted_lanes: Vec<(String, SessionEntry, Vec<ParsedParallelTask>)> =
        Vec::with_capacity(lane_tasks.len());
    for (sid, group) in lane_tasks {
        if let Some(entry) = engine.get_mut_sessions().remove(&sid) {
            extracted_lanes.push((sid, entry, group));
        }
    }
    let ctx: EngineLaneCtx = EngineLaneCtx {
        sandbox: engine.get_sandbox().clone(),
        presets: engine.get_presets().clone(),
        macros: engine.get_macros().clone(),
        log_level: engine.mcp_log_level().to_string(),
        ui_bridge: Arc::clone(engine.get_ui_bridge()),
        next_session_num: engine.next_session_num_arc(),
        parent_cancel: engine.cancel_flag_arc(),
        fail_flag: AtomicBool::new(false),
        active_ctr: AtomicUsize::new(0),
        max_par_ctr: AtomicUsize::new(0),
        fail_fast,
        atomic_per_session,
    };
    let lane_count: usize = extracted_lanes.len();
    let lane_outcomes: Vec<ParallelLaneOutcome> = {
        #[cfg(not(target_arch = "wasm32"))]
        if concurrency > 1 && lane_count > 1 {
            let threads: usize = concurrency.min(lane_count);
            if let Ok(pool) = ThreadPoolBuilder::new().num_threads(threads).build() {
                pool.install(|| {
                    extracted_lanes
                        .into_par_iter()
                        .map(|lane: (String, SessionEntry, Vec<ParsedParallelTask>)| {
                            execute_engine_lane(lane, &ctx)
                        })
                        .collect()
                })
            } else {
                extracted_lanes
                    .into_par_iter()
                    .map(|lane: (String, SessionEntry, Vec<ParsedParallelTask>)| {
                        execute_engine_lane(lane, &ctx)
                    })
                    .collect()
            }
        } else {
            extracted_lanes
                .into_iter()
                .map(|lane: (String, SessionEntry, Vec<ParsedParallelTask>)| {
                    execute_engine_lane(lane, &ctx)
                })
                .collect()
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _: usize = lane_count;
            extracted_lanes
                .into_iter()
                .map(|lane: (String, SessionEntry, Vec<ParsedParallelTask>)| {
                    execute_engine_lane(lane, &ctx)
                })
                .collect()
        }
    };
    let mut all_rows: Vec<ParallelTaskRow> = Vec::with_capacity(tasks.len());
    for (sid, entry_opt, aux_map, rows) in lane_outcomes {
        engine.evict_scopes_for_session(&sid);
        if let Some(entry) = entry_opt {
            engine.get_mut_sessions().insert(sid, entry);
        }
        for (aux_sid, aux_entry) in aux_map {
            let est: usize = sandbox::estimate_payload_bytes(aux_entry.get_payload());
            if engine.check_session_budget(&aux_sid, est).is_ok() {
                engine.evict_scopes_for_session(&aux_sid);
                engine.get_mut_sessions().insert(aux_sid, aux_entry);
            }
        }
        all_rows.extend(rows);
    }
    let parent_cancel_seq: Option<Arc<AtomicBool>> = engine.cancel_flag_arc();
    let mut seq_backups: BTreeMap<String, Option<SessionEntry>> = BTreeMap::new();
    let mut seq_failed_sids: BTreeSet<String> = BTreeSet::new();
    let mut seq_rows_by_sid: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for task in &sequential_tasks {
        let task_sid_opt: Option<&str> = task.session_id();
        if atomic_per_session
            && let Some(sid) = task_sid_opt
            && seq_failed_sids.contains(sid)
        {
            all_rows.push(ParallelTaskRow {
                index: task.get_index(),
                id: task.get_id().clone(),
                tool: task.get_tool().clone(),
                session_id: Some(sid.to_string()),
                ok: false,
                revision: 0,
                result: Value::Null,
                error: Some(ERR_TASK_ROLLED_BACK.to_string()),
                rolled_back: true,
                elapsed_ms: 0.0,
            });
            continue;
        }
        let cancelled: bool = parent_cancel_seq
            .as_ref()
            .is_some_and(|f: &Arc<AtomicBool>| f.load(Ordering::SeqCst));
        if cancelled || (fail_fast && ctx.get_fail_flag().load(Ordering::SeqCst)) {
            let row_idx: usize = all_rows.len();
            all_rows.push(ParallelTaskRow {
                index: task.get_index(),
                id: task.get_id().clone(),
                tool: task.get_tool().clone(),
                session_id: task_sid_opt.map(str::to_string),
                ok: false,
                revision: 0,
                result: Value::Null,
                error: Some(ERR_JOB_CANCELLED.to_string()),
                rolled_back: false,
                elapsed_ms: 0.0,
            });
            if atomic_per_session && let Some(sid) = task_sid_opt {
                seq_rows_by_sid
                    .entry(sid.to_string())
                    .or_default()
                    .push(row_idx);
                seq_failed_sids.insert(sid.to_string());
                if let Some(backup) = seq_backups.remove(sid) {
                    engine.evict_scopes_for_session(sid);
                    match backup {
                        Some(orig) => {
                            let _: Option<SessionEntry> =
                                engine.get_mut_sessions().insert(sid.to_string(), orig);
                        }
                        None => {
                            let _: Option<SessionEntry> = engine.get_mut_sessions().remove(sid);
                        }
                    }
                }
                if let Some(indices) = seq_rows_by_sid.get(sid) {
                    for &ridx in indices {
                        all_rows[ridx].set_rolled_back(true);
                    }
                }
            }
            continue;
        }
        if atomic_per_session
            && let Some(sid) = task_sid_opt
            && !seq_backups.contains_key(sid)
        {
            let mutates: bool = task.recipe().is_some()
                || !ToolCatalog::annotations_for(task.get_tool()).get_read_only_hint();
            if mutates {
                let snap: Option<SessionEntry> = engine.get_sessions().get(sid).cloned();
                seq_backups.insert(sid.to_string(), snap);
            }
        }
        let t0: BenchTimer = bench_start();
        let resp: AgentResponse = execute_single_task_on_engine(engine, task);
        let elapsed: f64 = bench_elapsed_ms(t0);
        if !resp.get_ok() && fail_fast {
            ctx.get_fail_flag().store(true, Ordering::SeqCst);
        }
        let row_idx: usize = all_rows.len();
        all_rows.push(ParallelTaskRow {
            index: task.get_index(),
            id: task.get_id().clone(),
            tool: task.get_tool().clone(),
            session_id: resp
                .session_id()
                .map(str::to_string)
                .or_else(|| task_sid_opt.map(str::to_string)),
            ok: resp.get_ok(),
            revision: resp.get_revision(),
            result: resp.get_result().clone(),
            error: resp.error().map(str::to_string),
            rolled_back: false,
            elapsed_ms: elapsed,
        });
        if let Some(sid) = task_sid_opt {
            seq_rows_by_sid
                .entry(sid.to_string())
                .or_default()
                .push(row_idx);
            if !resp.get_ok() && atomic_per_session {
                seq_failed_sids.insert(sid.to_string());
                if let Some(backup) = seq_backups.remove(sid) {
                    engine.evict_scopes_for_session(sid);
                    match backup {
                        Some(orig) => {
                            let _: Option<SessionEntry> =
                                engine.get_mut_sessions().insert(sid.to_string(), orig);
                        }
                        None => {
                            let _: Option<SessionEntry> = engine.get_mut_sessions().remove(sid);
                        }
                    }
                }
                if let Some(indices) = seq_rows_by_sid.get(sid) {
                    for &ridx in indices {
                        all_rows[ridx].set_rolled_back(true);
                    }
                }
            }
        }
    }
    all_rows.sort_by_key(|r: &ParallelTaskRow| r.get_index());
    let wall_ms: f64 = bench_elapsed_ms(wall_start);
    let peak_par: usize = ctx.get_max_par_ctr().load(Ordering::SeqCst).max(1);
    if fail_fast && let Some(first_fail) = all_rows.iter().find(|r: &&ParallelTaskRow| !r.get_ok())
    {
        return Err(first_fail.error().unwrap_or(ERR_INVALID_ARG).to_string());
    }
    let out: Value =
        format_parallel_execute_result(&all_rows, concurrency, wall_ms, peak_par, mapped_sessions);
    Ok((None, 0, out))
}

/// Handles `parallel.execute` on standalone [`AgentEngine`].
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `&Value` - Tool arguments (`tasks`, optional `concurrency`, `fail_fast`, `atomic_per_session`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Ordered results and parallel telemetry.
fn parallel_execute_engine(
    engine: &mut AgentEngine,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let tasks: Vec<ParsedParallelTask> = parse_parallel_tasks(args)?;
    let default_conc: u32 = (tasks.len().clamp(1, 8)) as u32;
    let concurrency: usize = opt_u32(args, K_CONCURRENCY, default_conc).clamp(1, 32) as usize;
    let fail_fast: bool = opt_bool(args, KP_FAIL_FAST, false);
    let atomic_per_session: bool = opt_bool(args, KP_ATOMIC_PER_SESSION, true);
    execute_tasks_on_engine(
        engine,
        &tasks,
        concurrency,
        fail_fast,
        atomic_per_session,
        None,
    )
}

/// Handles `parallel.map_sessions` on standalone [`AgentEngine`].
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `&Value` - Tool arguments (`session_ids`, `domain`, `tool`/`macro_name`/`recipe`, `concurrency`, `fail_fast`, `atomic_per_session`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Ordered per-session results and parallel telemetry.
fn parallel_map_sessions_engine(
    engine: &mut AgentEngine,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let domain_map: BTreeMap<String, bool> = engine
        .get_sessions()
        .iter()
        .map(|(k, v): (&String, &SessionEntry)| {
            (
                k.clone(),
                matches!(v.get_payload(), SessionPayload::Photo(_)),
            )
        })
        .collect();
    let target_sids: Vec<String> = resolve_map_session_ids(&domain_map, args)?;
    let tasks: Vec<ParsedParallelTask> = build_map_session_tasks(&target_sids, args)?;
    let default_conc: u32 = (tasks.len().clamp(1, 8)) as u32;
    let concurrency: usize = opt_u32(args, K_CONCURRENCY, default_conc).clamp(1, 32) as usize;
    let fail_fast: bool = opt_bool(args, KP_FAIL_FAST, false);
    let atomic_per_session: bool = opt_bool(args, KP_ATOMIC_PER_SESSION, true);
    execute_tasks_on_engine(
        engine,
        &tasks,
        concurrency,
        fail_fast,
        atomic_per_session,
        Some(target_sids.len()),
    )
}

/// Handles `workspace.open_many` on standalone [`AgentEngine`].
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `&Value` - Arguments (`files`, optional `concurrency`, `continue_on_error`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Opened session list and timing telemetry.
fn workspace_open_many_engine(
    engine: &mut AgentEngine,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let files: &Vec<Value> = args
        .get(KP_FILES)
        .and_then(Value::as_array)
        .ok_or_else(|| ERR_WORKSPACE_NO_FILES.to_string())?;
    let default_conc: u32 = (files.len().clamp(1, 8)) as u32;
    let concurrency: usize = opt_u32(args, K_CONCURRENCY, default_conc).clamp(1, 32) as usize;
    let continue_on_error: bool = opt_bool(args, K_CONTINUE_ON_ERROR, false);
    let wall_start: BenchTimer = bench_start();
    let decoded_list: Vec<Result<DecodedWorkspaceFile, String>> =
        decode_workspace_files_parallel(engine.get_sandbox(), files, concurrency)?;
    let mut ready: Vec<(String, DecodedWorkspaceFile)> = Vec::new();
    let mut errors: BTreeMap<usize, (String, String)> = BTreeMap::new();
    for (idx, res) in decoded_list.into_iter().enumerate() {
        match res {
            Ok(dec) => {
                let prefix: &str = if dec.get_kind() == KP_VIDEO {
                    PREFIX_VIDEO_SESSION
                } else {
                    PREFIX_PHOTO_SESSION
                };
                let sid: String = dec
                    .requested_sid()
                    .map(str::to_string)
                    .unwrap_or_else(|| engine.allocate_session_id(prefix));
                ready.push((sid, dec));
            }
            Err(err) => {
                if !continue_on_error {
                    return Err(err);
                }
                let p: String = files[idx]
                    .get(K_PATH)
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string();
                errors.insert(idx, (p, err));
            }
        }
    }
    let budget_items: Vec<(&str, usize)> = ready
        .iter()
        .map(|(sid, dec): &(String, DecodedWorkspaceFile)| {
            (sid.as_str(), dec.get_estimated_bytes())
        })
        .collect();
    engine.check_multi_session_budget(&budget_items)?;
    let mut item_rows: BTreeMap<usize, Value> = BTreeMap::new();
    let mut opened_sids: Vec<Value> = Vec::with_capacity(ready.len());
    let mut last_sid: Option<String> = None;
    for (sid, dec) in ready {
        let idx: usize = dec.get_index();
        let path: String = dec.get_path().clone();
        let kind: String = dec.get_kind().clone();
        let raw_mode: Option<String> = dec.raw_mode().map(str::to_string);
        let est_bytes: usize = dec.get_estimated_bytes();
        let entry: SessionEntry = SessionEntry {
            id: sid.clone(),
            payload: dec.payload,
            revision: 0,
            saved_revision: 0,
            source_path: Some(path.clone()),
            checkpoints: BTreeMap::new(),
        };
        engine.evict_scopes_for_session(&sid);
        engine.get_mut_sessions().insert(sid.clone(), entry);
        engine.set_active_session(Some(sid.clone()));
        last_sid = Some(sid.clone());
        opened_sids.push(Value::String(sid.clone()));
        let mut row: Map<String, Value> = Map::new();
        row.insert(KEY_INDEX_FIELD.to_string(), Value::from(idx));
        row.insert(KEY_SESSION_ID.to_string(), Value::String(sid));
        row.insert(K_PATH.to_string(), Value::String(path));
        row.insert(K_KIND.to_string(), Value::String(kind));
        row.insert(KP_ESTIMATED_BYTES.to_string(), Value::from(est_bytes));
        row.insert(KEY_STEP_OK.to_string(), Value::Bool(true));
        if let Some(rm) = raw_mode {
            row.insert(KP_RAW_MODE.to_string(), Value::String(rm));
        }
        item_rows.insert(idx, Value::Object(row));
    }
    let failed: usize = errors.len();
    for (idx, (path, err)) in errors {
        let mut row: Map<String, Value> = Map::new();
        row.insert(KEY_INDEX_FIELD.to_string(), Value::from(idx));
        row.insert(K_PATH.to_string(), Value::String(path));
        row.insert(KEY_STEP_OK.to_string(), Value::Bool(false));
        row.insert(K_ERROR.to_string(), Value::String(err));
        item_rows.insert(idx, Value::Object(row));
    }
    let wall_ms: f64 = bench_elapsed_ms(wall_start);
    let succeeded: usize = opened_sids.len();
    let items_vec: Vec<Value> = item_rows.into_values().collect();
    let mut out: Map<String, Value> = Map::new();
    out.insert(K_TOTAL.to_string(), Value::from(files.len()));
    out.insert(K_SUCCEEDED.to_string(), Value::from(succeeded));
    out.insert(K_FAILED.to_string(), Value::from(failed));
    out.insert(K_CONCURRENCY.to_string(), Value::from(concurrency));
    out.insert(KP_WALL_MS.to_string(), Value::from(wall_ms));
    out.insert(KP_SESSION_IDS.to_string(), Value::Array(opened_sids));
    out.insert(KP_ITEMS.to_string(), Value::Array(items_vec));
    Ok((last_sid, 0, Value::Object(out)))
}

/// Handles `workspace.list_projects` on standalone [`AgentEngine`].
///
/// # Arguments
/// - `&AgentEngine` - Engine state.
/// - `&Value` - Optional `{kind}` filter (`"all"`, `"photo"`, `"video"`).
///
/// # Returns
/// `(Option<String>, u64, Value)` - Active session ID and workspace project inventory.
fn workspace_list_projects_engine(
    engine: &AgentEngine,
    args: &Value,
) -> (Option<String>, u64, Value) {
    let filter_kind: &str = opt_str(args, K_KIND).unwrap_or(KP_ALL);
    let mut projects: Vec<Value> = Vec::new();
    let mut photo_count: usize = 0;
    let mut video_count: usize = 0;
    let mut total_bytes: usize = 0;
    for entry in engine.get_sessions().values() {
        let is_photo: bool = matches!(entry.get_payload(), SessionPayload::Photo(_));
        let keep: bool = match filter_kind {
            KP_PHOTO => is_photo,
            KP_VIDEO => !is_photo,
            _ => true,
        };
        if !keep {
            continue;
        }
        if is_photo {
            photo_count += 1;
        } else {
            video_count += 1;
        }
        let active_jobs: usize = engine
            .get_job_manager()
            .active_job_count_for_session(entry.get_id());
        let row: Value = format_project_row(entry, active_jobs);
        total_bytes =
            total_bytes.saturating_add(row[KP_ESTIMATED_BYTES].as_u64().unwrap_or(0) as usize);
        projects.push(row);
    }
    let mut out: Map<String, Value> = Map::new();
    out.insert(KP_COUNT.to_string(), Value::from(projects.len()));
    out.insert(KP_PHOTO_COUNT.to_string(), Value::from(photo_count));
    out.insert(KP_VIDEO_COUNT.to_string(), Value::from(video_count));
    out.insert(
        KP_ACTIVE_SESSION.to_string(),
        engine
            .active_session()
            .map_or(Value::Null, |s: &str| Value::String(s.to_string())),
    );
    out.insert(KP_TOTAL_EST_BYTES.to_string(), Value::from(total_bytes));
    out.insert(KP_PROJECTS.to_string(), Value::Array(projects));
    (
        engine.active_session().map(str::to_string),
        0,
        Value::Object(out),
    )
}

/// Handles `workspace.memory_stats` on standalone [`AgentEngine`].
///
/// # Arguments
/// - `&AgentEngine` - Engine state.
///
/// # Returns
/// `(Option<String>, u64, Value)` - Memory usage telemetry across projects and caches.
fn workspace_memory_stats_engine(engine: &AgentEngine) -> (Option<String>, u64, Value) {
    let mut per_project: Vec<(String, String, usize, usize, u64)> = Vec::new();
    for entry in engine.get_sessions().values() {
        let kind: String = match entry.get_payload() {
            SessionPayload::Photo(_) => KP_PHOTO.to_string(),
            SessionPayload::Video(_) => KP_VIDEO.to_string(),
        };
        let p_bytes: usize = sandbox::estimate_payload_bytes(entry.get_payload());
        let c_bytes: usize =
            entry
                .get_checkpoints()
                .values()
                .fold(0_usize, |acc: usize, cp: &SessionCheckpoint| {
                    acc.saturating_add(sandbox::estimate_payload_bytes(cp.get_payload()))
                });
        per_project.push((
            entry.get_id().clone(),
            kind,
            p_bytes,
            c_bytes,
            entry.get_revision(),
        ));
    }
    let out: Value = build_memory_stats_value(
        &per_project,
        engine.get_preview_cache_bytes(),
        engine.get_preview_cache().len(),
        engine.get_scopes_cache().len(),
        engine.get_scopes_png_cache().len(),
        engine.get_sandbox(),
        engine.get_job_manager().active_job_count(),
    );
    (engine.active_session().map(str::to_string), 0, out)
}

/// Handles `workspace.transfer_layer` on standalone [`AgentEngine`].
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional fallback target session ID.
/// - `&Value` - Transfer arguments.
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Target session revision and transfer metadata.
fn workspace_transfer_layer_engine(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let src_sid: String = req_str(args, K_SOURCE_SESSION_ID)?.to_string();
    let dst_sid: String = engine.resolve_session_id(opt_str(args, K_TARGET_SESSION_ID).or(sid))?;
    let (dst_w, dst_h): (u32, u32) = {
        let dst_doc: &Document = engine
            .photo_document(&dst_sid)
            .ok_or_else(|| ERR_NOT_PHOTO.to_string())?;
        dst_doc.active_image().dimensions()
    };
    engine.check_memory_budget(sandbox::estimate_image_bytes(dst_w, dst_h))?;
    let src_doc_cloned: Document = engine
        .photo_document(&src_sid)
        .ok_or_else(|| ERR_NOT_PHOTO.to_string())?
        .clone();
    mutate_photo(engine, Some(&dst_sid), |dst_doc: &mut Document| {
        let (src_idx, resampled, w, h, layers_v): (usize, bool, u32, u32, Value) =
            transfer_layer_between_docs(&src_doc_cloned, dst_doc, args)?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_SOURCE_SESSION_ID.to_string(), Value::String(src_sid));
        out.insert(
            K_TARGET_SESSION_ID.to_string(),
            Value::String(dst_sid.clone()),
        );
        out.insert(KP_SOURCE_LAYER_INDEX.to_string(), Value::from(src_idx));
        out.insert(KP_RESAMPLED.to_string(), Value::Bool(resampled));
        out.insert(K_WIDTH.to_string(), Value::from(w));
        out.insert(K_HEIGHT.to_string(), Value::from(h));
        out.insert(
            K_LAYER_COUNT.to_string(),
            Value::from(dst_doc.layers().len()),
        );
        out.insert(K_LAYERS.to_string(), layers_v);
        Ok(Value::Object(out))
    })
}

/// Handles `workspace.transfer_grade` on standalone [`AgentEngine`].
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional fallback target session ID.
/// - `&Value` - Transfer arguments.
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Target session revision and grade transfer summary.
fn workspace_transfer_grade_engine(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let src_sid: String = req_str(args, K_SOURCE_SESSION_ID)?.to_string();
    let dst_sid: String = engine.resolve_session_id(opt_str(args, K_TARGET_SESSION_ID).or(sid))?;
    let src_entry: SessionEntry = engine
        .get_sessions()
        .get(&src_sid)
        .ok_or_else(|| ERR_NO_SESSION.to_string())?
        .clone();
    let entry: &mut SessionEntry = engine
        .get_mut_sessions()
        .get_mut(&dst_sid)
        .ok_or_else(|| ERR_NO_SESSION.to_string())?;
    let result: Value = transfer_grade_between_entries(&src_entry, entry, args)?;
    let rev: u64 = entry.bump_revision();
    engine.evict_scopes_for_session(&dst_sid);
    Ok((Some(dst_sid), rev, result))
}

/// Reports whether a background job submitted on standalone [`AgentEngine`] needs visibility into all open sessions.
///
/// # Arguments
/// - `&str` - Dotted tool identifier.
/// - `&Value` - Tool argument object.
/// - `usize` - Current recursion depth.
///
/// # Returns
/// `bool` - `true` when the detached worker requires a snapshot of all open workspace sessions.
fn tool_needs_all_sessions(tool: &str, args: &Value, depth: usize) -> bool {
    if depth >= MAX_CALL_DEPTH {
        return true;
    }
    if matches!(
        tool,
        TOOL_WORKSPACE_LIST_PROJECTS
            | TOOL_WORKSPACE_MEMORY_STATS
            | TOOL_SESSION_LIST
            | TOOL_MACRO_PLAY
    ) {
        return true;
    }
    if tool == TOOL_PARALLEL_MAP_SESSIONS {
        return args.get(KP_SESSION_IDS).and_then(Value::as_array).is_none();
    }
    if tool == TOOL_PIPELINE_RUN || tool == TOOL_PIPELINE_BENCHMARK {
        if args.get(KEY_DRY_RUN).and_then(Value::as_bool) == Some(true) {
            return true;
        }
        if let Some(steps) = args.get(KEY_STEPS).and_then(Value::as_array) {
            for step in steps {
                if let Some(st) = step.get(KEY_TOOL).and_then(Value::as_str) {
                    let s_args: Value = step
                        .get(KEY_ARGS)
                        .cloned()
                        .unwrap_or_else(|| Value::Object(Map::new()));
                    if tool_needs_all_sessions(st, &s_args, depth + 1) {
                        return true;
                    }
                }
            }
        }
    }
    if tool == TOOL_PARALLEL_EXECUTE
        && let Some(tasks) = args.get(KEY_ARG_TASKS).and_then(Value::as_array)
    {
        for task in tasks {
            if let Some(tt) = task.get(KEY_TOOL).and_then(Value::as_str) {
                let t_args: Value = task
                    .get(KEY_ARGS)
                    .cloned()
                    .unwrap_or_else(|| Value::Object(Map::new()));
                if tool_needs_all_sessions(tt, &t_args, depth + 1) {
                    return true;
                }
            }
        }
    }
    false
}

/// Commits any pending session deltas from a finished standalone [`AgentEngine`] async job.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine receiving completed job mutations.
/// - `&str` - Completed job ID.
fn commit_engine_job_delta(engine: &mut AgentEngine, job_id: &str) {
    let Some((changed, removed, worker_next_num)) =
        engine.get_job_manager().take_pending_engine_delta(job_id)
    else {
        return;
    };
    if worker_next_num > engine.get_next_session_num() {
        engine.set_next_session_num(worker_next_num);
    }
    for rem_sid in removed {
        engine.evict_scopes_for_session(&rem_sid);
        let _: Option<SessionEntry> = engine.get_mut_sessions().remove(&rem_sid);
    }
    for (sid, entry) in changed {
        let est: usize = sandbox::estimate_payload_bytes(entry.get_payload());
        if engine.check_session_budget(&sid, est).is_ok() {
            engine.evict_scopes_for_session(&sid);
            engine.get_mut_sessions().insert(sid, entry);
        }
    }
}

/// Handles `jobs.submit` on standalone [`AgentEngine`] using a detached bounded worker thread.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional fallback session ID.
/// - `&Value` - Arguments (`tool`, optional `session_id`, `args`, `label`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Immediately returned job descriptor.
fn jobs_submit_engine(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let inner_tool: String = req_str(args, KEY_TOOL)?.to_string();
    if inner_tool == TOOL_JOBS_SUBMIT || inner_tool == TOOL_JOBS_AWAIT {
        return Err(ERR_JOB_RECURSIVE_CALL.to_string());
    }
    let inner_args: Value = args
        .get(KEY_ARGS)
        .cloned()
        .unwrap_or_else(|| Value::Object(Map::new()));
    ToolCatalog::validate_args(&inner_tool, &inner_args)?;
    engine::validate_step_sandbox_paths(engine.get_sandbox(), &inner_tool, &inner_args, 1)?;
    let target_sid: Option<String> = opt_str(args, KEY_SESSION_ID)
        .or(sid)
        .or_else(|| inner_args.get(KEY_SESSION_ID).and_then(Value::as_str))
        .map(str::to_string);
    let label: String = opt_str(args, KP_LABEL).unwrap_or(&inner_tool).to_string();
    let referenced: BTreeSet<String> = hub::collect_referenced_session_ids(
        &inner_tool,
        target_sid.as_deref(),
        &inner_args,
        engine.active_session(),
    );
    let mut worker: AgentEngine = AgentEngine::with_sandbox(engine.get_sandbox().clone());
    worker.set_presets(engine.get_presets().clone());
    worker.set_macros(engine.get_macros().clone());
    worker.set_mcp_log_level(engine.mcp_log_level().to_string());
    *worker.get_mut_ui_bridge() = Arc::clone(engine.get_ui_bridge());
    worker.set_next_session_num_arc(engine.next_session_num_arc());
    let mut initial_revs: BTreeMap<String, u64> = BTreeMap::new();
    let copy_all: bool = tool_needs_all_sessions(&inner_tool, &inner_args, 0);
    if copy_all {
        for (k, v) in engine.get_sessions() {
            initial_revs.insert(k.clone(), v.get_revision());
            worker.get_mut_sessions().insert(k.clone(), v.clone());
        }
    } else {
        for ref_sid in &referenced {
            if let Some(entry) = engine.get_sessions().get(ref_sid) {
                initial_revs.insert(ref_sid.clone(), entry.get_revision());
                worker
                    .get_mut_sessions()
                    .insert(ref_sid.clone(), entry.clone());
            }
        }
    }
    worker.set_active_session(target_sid.clone().or_else(|| {
        engine
            .active_session()
            .filter(|a: &&str| worker.get_sessions().contains_key(*a))
            .map(str::to_string)
    }));
    let session_list: Vec<String> = referenced.into_iter().collect();
    let job_mgr: Arc<JobManager> = Arc::clone(engine.get_job_manager());
    let (job_id, cancel_flag, async_mode): (String, Arc<AtomicBool>, bool) =
        JobManager::submit_job(
            &job_mgr,
            inner_tool.clone(),
            label.clone(),
            session_list.clone(),
            move |flag: Arc<AtomicBool>| {
                worker.set_cancel_flag_arc(Some(flag));
                let resp: AgentResponse =
                    worker.call(AgentRequest::new(inner_tool, target_sid, inner_args));
                let mut changed: BTreeMap<String, SessionEntry> = BTreeMap::new();
                let mut removed: BTreeSet<String> = BTreeSet::new();
                for (k, init_rev) in &initial_revs {
                    match worker.get_sessions().get(k) {
                        Some(cur) if cur.get_revision() != *init_rev => {
                            changed.insert(k.clone(), cur.clone());
                        }
                        None => {
                            removed.insert(k.clone());
                        }
                        _ => {}
                    }
                }
                for (k, cur) in worker.get_sessions() {
                    if !initial_revs.contains_key(k) {
                        changed.insert(k.clone(), cur.clone());
                    }
                }
                let final_next_num: u64 = worker.get_next_session_num();
                (resp, Some(changed), removed, final_next_num)
            },
        )?;
    let _: Arc<AtomicBool> = cancel_flag;
    if !async_mode {
        commit_engine_job_delta(engine, &job_id);
    }
    let summary: Value = engine
        .get_job_manager()
        .format_submit_response(&job_id, async_mode)?;
    Ok((None, 0, summary))
}

/// Handles `jobs.status` on standalone [`AgentEngine`].
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `&Value` - Arguments (`job_id`, optional `include_result`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Job status summary JSON.
fn jobs_status_engine(
    engine: &mut AgentEngine,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let job_id: &str = req_str(args, KP_JOB_ID)?;
    let include_result: bool = opt_bool(args, KP_INCLUDE_RESULT, true);
    commit_engine_job_delta(engine, job_id);
    let val: Value = engine
        .get_job_manager()
        .status_json(job_id, include_result)?;
    Ok((None, 0, val))
}

/// Handles `jobs.await` on standalone [`AgentEngine`].
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `&Value` - Arguments (`job_id`, optional `timeout_ms`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Final or timed-out job status JSON.
fn jobs_await_engine(
    engine: &mut AgentEngine,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let job_id: &str = req_str(args, KP_JOB_ID)?;
    let timeout_ms: u64 = args
        .get(KP_TIMEOUT_MS)
        .and_then(Value::as_u64)
        .unwrap_or(30_000)
        .min(600_000);
    let val: Value = engine.get_job_manager().await_job(job_id, timeout_ms)?;
    commit_engine_job_delta(engine, job_id);
    Ok((None, 0, val))
}

/// Handles `jobs.cancel` on standalone [`AgentEngine`].
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `&Value` - Arguments (`job_id`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Cancellation status JSON.
fn jobs_cancel_engine(
    engine: &mut AgentEngine,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let job_id: &str = req_str(args, KP_JOB_ID)?;
    let val: Value = engine.get_job_manager().cancel_job(job_id)?;
    Ok((None, 0, val))
}

/// Handles `jobs.list` on standalone [`AgentEngine`].
///
/// # Arguments
/// - `&AgentEngine` - Engine state.
/// - `&Value` - Optional `{status, limit}` filter.
///
/// # Returns
/// `(Option<String>, u64, Value)` - Filtered list of tracked background jobs.
fn jobs_list_engine(engine: &AgentEngine, args: &Value) -> (Option<String>, u64, Value) {
    let filter: &str = opt_str(args, KP_STATUS).unwrap_or(KP_ALL);
    let limit: usize = opt_u32(args, KP_LIMIT, 50).clamp(1, 200) as usize;
    let val: Value = engine.get_job_manager().list_jobs(filter, limit);
    (None, 0, val)
}
