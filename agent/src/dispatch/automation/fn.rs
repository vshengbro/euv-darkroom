use super::*;

/// Dispatches batch execution, preset/macro library management, and cross-session transfer tools.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `&str` - Tool identifier.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Tool arguments.
///
/// # Returns
/// `Option<DispatchOutcome>` - Dispatched result when handled.
pub(crate) fn dispatch_automation(
    engine: &mut AgentEngine,
    tool: &str,
    sid: Option<&str>,
    args: &Value,
) -> Option<DispatchOutcome> {
    match tool {
        TOOL_BATCH_RUN => Some(batch_run(engine, args)),
        TOOL_PRESET_SAVE => Some(preset_save(engine, args)),
        TOOL_PRESET_LIST => Some(Ok(preset_list(engine, args))),
        TOOL_PRESET_APPLY => Some(preset_apply(engine, sid, args)),
        TOOL_PRESET_DELETE => Some(preset_delete(engine, args)),
        TOOL_SESSION_TRANSFER_LAYER => Some(transfer_layer(engine, sid, args)),
        TOOL_SESSION_TRANSFER_CLIP => Some(transfer_clip(engine, sid, args)),
        _ => None,
    }
}

/// Allocates collision-free sandbox-validated output file paths for batch items in input order.
///
/// # Arguments
/// - `&AgentSandboxConfig` - Active sandbox policy for write-path validation.
/// - `&Path` - Validated output directory path.
/// - `&[String]` - Ordered input file paths.
/// - `&str` - Optional filename suffix appended before the extension.
/// - `&str` - Lowercase target export extension.
///
/// # Returns
/// `Result<Vec<String>, String>` - Unique validated output paths aligned 1:1 with `inputs`.
pub(crate) fn allocate_batch_output_paths(
    sandbox: &AgentSandboxConfig,
    out_dir: &Path,
    inputs: &[String],
    suffix: &str,
    export_fmt: &str,
) -> Result<Vec<String>, String> {
    let mut output_paths: Vec<String> = Vec::with_capacity(inputs.len());
    let mut seen_names: BTreeSet<String> = BTreeSet::new();
    for input_path in inputs {
        let stem: String = Path::new(input_path)
            .file_stem()
            .and_then(|s: &OsStr| s.to_str())
            .filter(|s: &&str| !s.is_empty())
            .unwrap_or(DEFAULT_BATCH_STEM)
            .to_string();
        let mut candidate_name: String = format!("{stem}{suffix}.{export_fmt}");
        let mut disambig: usize = 2;
        while seen_names.contains(&candidate_name.to_ascii_lowercase()) {
            candidate_name = format!("{stem}_{disambig}{suffix}.{export_fmt}");
            disambig += 1;
        }
        seen_names.insert(candidate_name.to_ascii_lowercase());
        let output_file: PathBuf = out_dir.join(candidate_name);
        let output_path_str: String = output_file.to_string_lossy().to_string();
        let _: PathBuf = sandbox.validate_write_path(&output_path_str)?;
        output_paths.push(output_path_str);
    }
    Ok(output_paths)
}

/// Executes indexed batch items either sequentially or across a bounded Rayon thread pool in exact input order.
///
/// # Arguments
/// - `&[String]` - Validated input file paths.
/// - `&[String]` - Validated output file paths matching `inputs`.
/// - `usize` - Requested worker concurrency (`1..=32`).
/// - `F` - Per-item thread-safe worker closure returning `(input, output, outcome, elapsed_ms)`.
///
/// # Returns
/// `Vec<(String, String, Result<u64, String>, f64)>` - Deterministic ordered per-item results.
pub(crate) fn run_batch_workers<F>(
    inputs: &[String],
    outputs: &[String],
    concurrency: usize,
    worker_fn: F,
) -> Vec<(String, String, Result<u64, String>, f64)>
where
    F: Fn(usize, &str, &str) -> (String, String, Result<u64, String>, f64) + Sync,
{
    let total: usize = inputs.len();
    #[cfg(not(target_arch = "wasm32"))]
    if concurrency > 1 && total > 1 {
        let threads: usize = concurrency.min(total);
        if let Ok(pool) = ThreadPoolBuilder::new().num_threads(threads).build() {
            return pool.install(|| {
                (0..total)
                    .into_par_iter()
                    .map(|idx: usize| worker_fn(idx, &inputs[idx], &outputs[idx]))
                    .collect()
            });
        }
        return (0..total)
            .into_par_iter()
            .map(|idx: usize| worker_fn(idx, &inputs[idx], &outputs[idx]))
            .collect();
    }
    #[cfg(target_arch = "wasm32")]
    let _: usize = concurrency;
    (0..total)
        .map(|idx: usize| worker_fn(idx, &inputs[idx], &outputs[idx]))
        .collect()
}

/// Applies a multi-step pipeline across local input files with optional Rayon concurrency and telemetry.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `&Value` - Batch arguments (`inputs`, `output_dir`, `steps`, `export_format`, `export_options`, `continue_on_error`, `suffix`, `concurrency`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Batch summary, telemetry and ordered per-file outcomes.
fn batch_run(
    engine: &mut AgentEngine,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let inputs_raw: &Vec<Value> = args
        .get(K_INPUTS)
        .and_then(Value::as_array)
        .ok_or_else(|| format!("{ERR_MISSING_ARG}: {K_INPUTS}"))?;
    let mut inputs: Vec<String> = Vec::with_capacity(inputs_raw.len());
    for item in inputs_raw {
        let p: &str = item
            .as_str()
            .ok_or_else(|| format!("{ERR_INVALID_ARG}: {K_INPUTS}"))?;
        let _: PathBuf = engine.get_sandbox().validate_read_path(p)?;
        inputs.push(p.to_string());
    }
    let output_dir_str: &str = req_str(args, K_OUTPUT_DIR)?;
    let out_dir: PathBuf = ensure_sandboxed_dir(engine.get_sandbox(), output_dir_str)?;
    let steps: &Vec<Value> = args
        .get(KEY_STEPS)
        .and_then(Value::as_array)
        .ok_or_else(|| format!("{ERR_MISSING_ARG}: {KEY_STEPS}"))?;
    let dry_check: AgentResponse = engine.dry_run_batch_steps(steps);
    if !dry_check.get_ok() {
        return Err(dry_check.error().unwrap_or(ERR_INVALID_ARG).to_string());
    }
    let export_fmt: String = opt_str(args, K_EXPORT_FORMAT)
        .unwrap_or(K_PNG_EXT)
        .to_ascii_lowercase();
    let export_opts: Option<Value> = args.get(K_EXPORT_OPTIONS).cloned();
    let continue_on_error: bool = opt_bool(args, K_CONTINUE_ON_ERROR, false);
    let suffix: &str = opt_str(args, K_SUFFIX).unwrap_or("");
    let concurrency: usize = opt_u32(args, K_CONCURRENCY, 1).clamp(1, 32) as usize;
    let total: usize = inputs.len();
    let output_paths: Vec<String> =
        allocate_batch_output_paths(engine.get_sandbox(), &out_dir, &inputs, suffix, &export_fmt)?;
    let batch_start: BenchTimer = bench_start();
    let mut succeeded: usize = 0;
    let mut failed: usize = 0;
    let mut sum_item_ms: f64 = 0.0;
    let mut items: Vec<Value> = Vec::with_capacity(total);
    if concurrency > 1 && total > 1 {
        let sandbox_cfg: AgentSandboxConfig = engine.get_sandbox().clone();
        let presets_snap: BTreeMap<String, AgentPreset> = engine.get_presets().clone();
        let macros_snap: BTreeMap<String, AgentMacro> = engine.get_macros().clone();
        let log_level: String = engine.mcp_log_level().to_string();
        let steps_owned: Vec<Value> = steps.clone();
        let cancel_opt: Option<Arc<AtomicBool>> = engine.cancel_flag_arc();
        let outcomes: Vec<(String, String, Result<u64, String>, f64)> = run_batch_workers(
            &inputs,
            &output_paths,
            concurrency,
            |idx: usize, in_p: &str, out_p: &str| {
                let item_start: BenchTimer = bench_start();
                if cancel_opt
                    .as_ref()
                    .is_some_and(|f: &Arc<AtomicBool>| f.load(Ordering::SeqCst))
                {
                    return (
                        in_p.to_string(),
                        out_p.to_string(),
                        Err(ERR_JOB_CANCELLED.to_string()),
                        0.0,
                    );
                }
                let mut worker: AgentEngine = AgentEngine::with_sandbox(sandbox_cfg.clone());
                worker.set_presets(presets_snap.clone());
                worker.set_macros(macros_snap.clone());
                worker.set_mcp_log_level(log_level.clone());
                worker.set_cancel_flag_arc(cancel_opt.clone());
                let temp_sid: String = format!("{PREFIX_BATCH_SESSION}w-{idx}");
                let res: Result<u64, String> = run_single_batch_file(
                    &mut worker,
                    &temp_sid,
                    in_p,
                    out_p,
                    &steps_owned,
                    &export_fmt,
                    export_opts.as_ref(),
                );
                let elapsed: f64 = bench_elapsed_ms(item_start);
                (in_p.to_string(), out_p.to_string(), res, elapsed)
            },
        );
        let mut first_err: Option<String> = None;
        for (idx, (input_path, output_path_str, item_outcome, item_ms)) in
            outcomes.into_iter().enumerate()
        {
            sum_item_ms += item_ms;
            engine.emit_progress(idx + 1, total, &input_path);
            match item_outcome {
                Ok(bytes) => {
                    succeeded += 1;
                    let mut row: Map<String, Value> = Map::new();
                    row.insert(K_INPUT.to_string(), Value::String(input_path));
                    row.insert(K_OUTPUT.to_string(), Value::String(output_path_str));
                    row.insert(KEY_STEP_OK.to_string(), Value::Bool(true));
                    row.insert(K_BYTES.to_string(), Value::from(bytes));
                    row.insert(K_ELAPSED_MS.to_string(), Value::from(item_ms));
                    items.push(Value::Object(row));
                }
                Err(err) => {
                    failed += 1;
                    if first_err.is_none() {
                        first_err = Some(err.clone());
                    }
                    let mut row: Map<String, Value> = Map::new();
                    row.insert(K_INPUT.to_string(), Value::String(input_path));
                    row.insert(K_OUTPUT.to_string(), Value::String(output_path_str));
                    row.insert(KEY_STEP_OK.to_string(), Value::Bool(false));
                    row.insert(K_ERROR.to_string(), Value::String(err));
                    row.insert(K_ELAPSED_MS.to_string(), Value::from(item_ms));
                    items.push(Value::Object(row));
                }
            }
        }
        if let Some(err) = first_err
            && !continue_on_error
        {
            return Err(err);
        }
    } else {
        let prev_active: Option<String> = engine.active_session().map(str::to_string);
        let saved_progress_token: Option<Value> = engine.progress_token().cloned();
        for (idx, (input_path, output_path_str)) in
            inputs.iter().zip(output_paths.iter()).enumerate()
        {
            if engine.is_cancelled() {
                return Err(ERR_JOB_CANCELLED.to_string());
            }
            let temp_sid: String = engine.allocate_session_id(PREFIX_BATCH_SESSION);
            engine.set_active_progress_token(None);
            let item_start: BenchTimer = bench_start();
            let item_outcome: Result<u64, String> = run_single_batch_file(
                engine,
                &temp_sid,
                input_path,
                output_path_str,
                steps,
                &export_fmt,
                export_opts.as_ref(),
            );
            let item_ms: f64 = bench_elapsed_ms(item_start);
            sum_item_ms += item_ms;
            engine.get_mut_sessions().remove(&temp_sid);
            engine.evict_scopes_for_session(&temp_sid);
            engine.set_active_session(prev_active.clone());
            engine.set_active_progress_token(saved_progress_token.clone());
            engine.emit_progress(idx + 1, total, input_path);
            match item_outcome {
                Ok(bytes) => {
                    succeeded += 1;
                    let mut row: Map<String, Value> = Map::new();
                    row.insert(K_INPUT.to_string(), Value::String(input_path.clone()));
                    row.insert(K_OUTPUT.to_string(), Value::String(output_path_str.clone()));
                    row.insert(KEY_STEP_OK.to_string(), Value::Bool(true));
                    row.insert(K_BYTES.to_string(), Value::from(bytes));
                    row.insert(K_ELAPSED_MS.to_string(), Value::from(item_ms));
                    items.push(Value::Object(row));
                }
                Err(err) => {
                    failed += 1;
                    let mut row: Map<String, Value> = Map::new();
                    row.insert(K_INPUT.to_string(), Value::String(input_path.clone()));
                    row.insert(K_OUTPUT.to_string(), Value::String(output_path_str.clone()));
                    row.insert(KEY_STEP_OK.to_string(), Value::Bool(false));
                    row.insert(K_ERROR.to_string(), Value::String(err.clone()));
                    row.insert(K_ELAPSED_MS.to_string(), Value::from(item_ms));
                    items.push(Value::Object(row));
                    if !continue_on_error {
                        return Err(err);
                    }
                }
            }
        }
    }
    let total_elapsed_ms: f64 = bench_elapsed_ms(batch_start);
    let parallel_speedup: f64 = if total_elapsed_ms > 0.000_1 {
        sum_item_ms / total_elapsed_ms
    } else {
        1.0
    };
    let mut out: Map<String, Value> = Map::new();
    out.insert(K_TOTAL.to_string(), Value::from(total));
    out.insert(K_SUCCEEDED.to_string(), Value::from(succeeded));
    out.insert(K_FAILED.to_string(), Value::from(failed));
    out.insert(K_CONCURRENCY.to_string(), Value::from(concurrency));
    out.insert(
        K_TOTAL_ELAPSED_MS.to_string(),
        Value::from(total_elapsed_ms),
    );
    out.insert(K_SUM_ITEM_MS.to_string(), Value::from(sum_item_ms));
    out.insert(
        K_PARALLEL_SPEEDUP.to_string(),
        Value::from(parallel_speedup),
    );
    out.insert(K_ITEMS.to_string(), Value::Array(items));
    Ok((None, 0, Value::Object(out)))
}

/// Runs `session.open_file` -> `pipeline.run` -> `session.export_image` for one batch item.
///
/// # Arguments
/// - `&mut AgentEngine` - Target or isolated worker engine.
/// - `&str` - Temporary session identifier.
/// - `&str` - Input file path.
/// - `&str` - Output file path.
/// - `&[Value]` - Pipeline steps array.
/// - `&str` - Export format extension.
/// - `Option<&Value>` - Optional serialized `ExportOptions`.
///
/// # Returns
/// `Result<u64, String>` - Exported byte length or error message.
fn run_single_batch_file(
    engine: &mut AgentEngine,
    temp_sid: &str,
    input_path: &str,
    output_path: &str,
    steps: &[Value],
    export_fmt: &str,
    export_opts: Option<&Value>,
) -> Result<u64, String> {
    let mut open_args: Map<String, Value> = Map::new();
    open_args.insert(K_PATH.to_string(), Value::String(input_path.to_string()));
    let open_resp: AgentResponse = engine.call(AgentRequest::new(
        TOOL_SESSION_OPEN_FILE.to_string(),
        Some(temp_sid.to_string()),
        Value::Object(open_args),
    ));
    if !open_resp.get_ok() {
        return Err(open_resp.error().unwrap_or(ERR_INVALID_ARG).to_string());
    }
    let mut pipe_args: Map<String, Value> = Map::new();
    pipe_args.insert(KEY_STEPS.to_string(), Value::Array(steps.to_vec()));
    let pipe_resp: AgentResponse = engine.call(AgentRequest::new(
        TOOL_PIPELINE_RUN.to_string(),
        Some(temp_sid.to_string()),
        Value::Object(pipe_args),
    ));
    if !pipe_resp.get_ok() {
        return Err(pipe_resp.error().unwrap_or(ERR_INVALID_ARG).to_string());
    }
    let mut exp_args: Map<String, Value> = Map::new();
    exp_args.insert(K_PATH.to_string(), Value::String(output_path.to_string()));
    exp_args.insert(
        K_EXTENSION.to_string(),
        Value::String(export_fmt.to_string()),
    );
    if let Some(opts) = export_opts {
        exp_args.insert(K_OPTIONS.to_string(), opts.clone());
    }
    let exp_resp: AgentResponse = engine.call(AgentRequest::new(
        TOOL_SESSION_EXPORT_IMAGE.to_string(),
        Some(temp_sid.to_string()),
        Value::Object(exp_args),
    ));
    if !exp_resp.get_ok() {
        return Err(exp_resp.error().unwrap_or(ERR_INVALID_ARG).to_string());
    }
    Ok(exp_resp
        .get_result()
        .get(K_BYTES)
        .and_then(Value::as_u64)
        .unwrap_or(0))
}

/// Saves a validated multi-step pipeline preset/macro into [`AgentEngine`].
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `&Value` - Arguments (`name`, `steps`, optional `description`, `category`, `overwrite`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Saved preset metadata.
fn preset_save(
    engine: &mut AgentEngine,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let name: String = req_str(args, K_NAME)?.to_string();
    let description: String = opt_str(args, K_DESCRIPTION).unwrap_or("").to_string();
    let category: String = opt_str(args, K_CATEGORY).unwrap_or(K_CUSTOM).to_string();
    let overwrite: bool = opt_bool(args, K_OVERWRITE, true);
    let steps: Vec<Value> = args
        .get(KEY_STEPS)
        .and_then(Value::as_array)
        .cloned()
        .ok_or_else(|| format!("{ERR_MISSING_ARG}: {KEY_STEPS}"))?;
    if engine.get_presets().contains_key(&name) && !overwrite {
        return Err(format!("{ERR_PRESET_EXISTS}: {name}"));
    }
    let check: AgentResponse = engine.dry_run_standalone_steps(&steps);
    if !check.get_ok() {
        return Err(check.error().unwrap_or(ERR_INVALID_ARG).to_string());
    }
    let step_count: usize = steps.len();
    let preset: AgentPreset = AgentPreset {
        name: name.clone(),
        description,
        category,
        steps,
    };
    engine.get_mut_presets().insert(name.clone(), preset);
    let total: usize = engine.get_presets().len();
    let mut out: Map<String, Value> = Map::new();
    out.insert(K_NAME.to_string(), Value::String(name));
    out.insert(KEY_STEP_COUNT.to_string(), Value::from(step_count));
    out.insert(K_TOTAL_PRESETS.to_string(), Value::from(total));
    Ok((None, 0, Value::Object(out)))
}

/// Lists saved pipeline presets/macros with optional category filter.
///
/// # Arguments
/// - `&AgentEngine` - Engine state.
/// - `&Value` - Optional `category` filter.
///
/// # Returns
/// `(Option<String>, u64, Value)` - Ordered list of preset definitions.
fn preset_list(engine: &AgentEngine, args: &Value) -> (Option<String>, u64, Value) {
    let filter_cat: Option<&str> = opt_str(args, K_CATEGORY);
    let presets: Vec<Value> = engine
        .get_presets()
        .values()
        .filter(|p: &&AgentPreset| {
            filter_cat.is_none_or(|c: &str| p.get_category().eq_ignore_ascii_case(c))
        })
        .map(|p: &AgentPreset| {
            let mut m: Map<String, Value> = Map::new();
            m.insert(K_NAME.to_string(), Value::String(p.get_name().clone()));
            m.insert(
                K_DESCRIPTION.to_string(),
                Value::String(p.get_description().clone()),
            );
            m.insert(
                K_CATEGORY.to_string(),
                Value::String(p.get_category().clone()),
            );
            m.insert(KEY_STEP_COUNT.to_string(), Value::from(p.get_steps().len()));
            m.insert(KEY_STEPS.to_string(), Value::Array(p.get_steps().clone()));
            Value::Object(m)
        })
        .collect();
    let mut out: Map<String, Value> = Map::new();
    out.insert(K_PRESETS.to_string(), Value::Array(presets));
    (None, 0, Value::Object(out))
}

/// Atomically applies a saved preset/macro to the target session via `pipeline.run`.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`name`, optional `dry_run`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Pipeline execution summary.
fn preset_apply(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let name: String = req_str(args, K_NAME)?.to_string();
    let dry_run: bool = opt_bool(args, KEY_DRY_RUN, false);
    let steps: Vec<Value> = engine
        .get_presets()
        .get(&name)
        .map(|p: &AgentPreset| p.get_steps().clone())
        .ok_or_else(|| format!("{ERR_PRESET_NOT_FOUND}: {name}"))?;
    let mut pipe_args: Map<String, Value> = Map::new();
    pipe_args.insert(KEY_STEPS.to_string(), Value::Array(steps));
    pipe_args.insert(KEY_DRY_RUN.to_string(), Value::Bool(dry_run));
    let resp: AgentResponse =
        engine.run_pipeline(sid.map(str::to_string), &Value::Object(pipe_args));
    if !resp.get_ok() {
        return Err(resp.error().unwrap_or(ERR_INVALID_ARG).to_string());
    }
    let mut out: Map<String, Value> = resp.get_result().as_object().cloned().unwrap_or_default();
    out.insert(K_PRESET_NAME.to_string(), Value::String(name));
    Ok((
        resp.session_id().map(str::to_string),
        resp.get_revision(),
        Value::Object(out),
    ))
}

/// Deletes a named preset/macro from [`AgentEngine`].
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `&Value` - Arguments (`name`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Deletion confirmation.
fn preset_delete(
    engine: &mut AgentEngine,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let name: String = req_str(args, K_NAME)?.to_string();
    if engine.get_mut_presets().remove(&name).is_none() {
        return Err(format!("{ERR_PRESET_NOT_FOUND}: {name}"));
    }
    let mut out: Map<String, Value> = Map::new();
    out.insert(K_NAME.to_string(), Value::String(name));
    out.insert(K_DELETED.to_string(), Value::Bool(true));
    out.insert(
        K_REMAINING.to_string(),
        Value::from(engine.get_presets().len()),
    );
    Ok((None, 0, Value::Object(out)))
}

/// Transfers a photo layer across sessions with optional resampling and property preservation.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional fallback target session ID.
/// - `&Value` - Arguments (`source_session_id`, `target_session_id`, `layer_index`, `name`, `preserve_props`, `resample`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Target session layer stack summary.
fn transfer_layer(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let src_sid: String = req_str(args, K_SOURCE_SESSION_ID)?.to_string();
    let dst_sid: String = engine.resolve_session_id(opt_str(args, K_TARGET_SESSION_ID).or(sid))?;
    let preserve_props: bool = opt_bool(args, K_PRESERVE_PROPS, true);
    let resample: ResampleFilter = parse_filter(opt_str(args, K_RESAMPLE).or(Some(V_LANCZOS3)));
    let name_override: Option<String> = opt_str(args, K_NAME).map(str::to_string);
    let layer_index_opt: Option<usize> = args
        .get(K_LAYER_INDEX)
        .and_then(Value::as_u64)
        .map(|v: u64| v as usize);
    let transferred: TransferredLayer = {
        let src_doc: &Document = engine
            .photo_document(&src_sid)
            .ok_or_else(|| ERR_NOT_PHOTO.to_string())?;
        let idx: usize = layer_index_opt.unwrap_or_else(|| src_doc.active());
        let layer: &Layer = src_doc
            .layers()
            .get(idx)
            .ok_or_else(|| format!("{ERR_LAYER_INDEX_OOB}: {idx}"))?;
        let adjustment: Option<LayerAdjustment> = layer.get_adjustment().cloned();
        let style: Option<LayerStyle> = layer.get_style().cloned();
        TransferredLayer {
            name: name_override.unwrap_or_else(|| layer.get_name_ref().clone()),
            image: layer.source_image().clone(),
            visible: layer.get_visible(),
            opacity: layer.get_opacity(),
            fill_opacity: layer.get_fill_opacity(),
            blend: layer.get_blend(),
            clipped: layer.get_clipped(),
            lock_alpha: layer.get_lock_alpha(),
            lock_pixels: layer.get_lock_pixels(),
            curves: layer.curves(),
            adjustment,
            style,
            mask: layer.mask().map(|m: &[f32]| m.to_vec()),
            mask_enabled: layer.get_mask_enabled(),
        }
    };
    let (dst_w, dst_h): (u32, u32) = {
        let dst_doc: &Document = engine
            .photo_document(&dst_sid)
            .ok_or_else(|| ERR_NOT_PHOTO.to_string())?;
        dst_doc.active_image().dimensions()
    };
    engine.check_memory_budget(sandbox::estimate_image_bytes(dst_w, dst_h))?;
    let (src_w, src_h): (u32, u32) = transferred.image.dimensions();
    let placed_img: Rgba32FImage = if src_w != dst_w || src_h != dst_h {
        Resampler::resize(&transferred.image, dst_w, dst_h, resample)?
    } else {
        transferred.image
    };
    mutate_photo(engine, Some(&dst_sid), |doc: &mut Document| {
        doc.edit(Edit::Add(transferred.name, placed_img))?;
        if preserve_props {
            doc.edit(Edit::Opacity(transferred.opacity))?;
            doc.edit(Edit::SetFillOpacity(transferred.fill_opacity))?;
            doc.edit(Edit::Blend(transferred.blend))?;
            if !transferred.visible {
                doc.edit(Edit::Toggle)?;
            }
            if transferred.clipped {
                doc.edit(Edit::ToggleClipping)?;
            }
            if transferred.lock_alpha {
                doc.edit(Edit::SetLockAlpha(true))?;
            }
            if transferred.lock_pixels {
                doc.edit(Edit::SetLockPixels(true))?;
            }
            doc.edit(Edit::Curves(transferred.curves))?;
            if transferred.adjustment.is_some() {
                doc.edit(Edit::SetAdjustment(transferred.adjustment))?;
            }
            if transferred.style.is_some() {
                doc.edit(Edit::SetLayerStyle(transferred.style))?;
            }
            if src_w == dst_w
                && src_h == dst_h
                && let Some(mask_data) = transferred.mask
            {
                doc.edit(Edit::Coverage(mask_data, false))?;
                doc.edit(Edit::RevealSelection)?;
                if !transferred.mask_enabled {
                    doc.edit(Edit::ToggleMask)?;
                }
            }
        }
        Ok(photo::layers_json(doc))
    })
}

/// Transfers a video clip (and any backing memory frame sequence) from one video session to another.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional fallback target session ID.
/// - `&Value` - Arguments (`source_session_id`, `target_session_id`, `clip_id`, optional `target_track_id`, `start_sec`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - New clip ID, track ID and target timeline duration.
fn transfer_clip(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let src_sid: String = req_str(args, K_SOURCE_SESSION_ID)?.to_string();
    let dst_sid: String = engine.resolve_session_id(opt_str(args, K_TARGET_SESSION_ID).or(sid))?;
    let clip_id: u64 = req_u64(args, K_CLIP_ID)?;
    let explicit_track: Option<u64> = args.get(K_TARGET_TRACK_ID).and_then(Value::as_u64);
    let start_override: Option<f64> = args.get(K_START_SEC).and_then(Value::as_f64);
    let (mut cloned_clip, mem_source): (VideoClip, Option<(String, Vec<Rgba32FImage>)>) = {
        let src_vs: &VideoSession = engine
            .video_session(&src_sid)
            .ok_or_else(|| ERR_NOT_VIDEO.to_string())?;
        let clip: VideoClip = src_vs
            .find_clip(clip_id)
            .cloned()
            .ok_or_else(|| ERR_CLIP_NOT_FOUND.to_string())?;
        let mem: Option<(String, Vec<Rgba32FImage>)> = match clip.get_kind() {
            ClipKind::MemoryFrames { source_id, .. } => src_vs
                .get_memory_sources()
                .get(source_id)
                .map(|frames: &Arc<Vec<Rgba32FImage>>| {
                    (source_id.clone(), frames.as_ref().clone())
                }),
            _ => None,
        };
        (clip, mem)
    };
    if let Some((_, ref frames)) = mem_source {
        let extra: usize = frames.iter().fold(0_usize, |acc: usize, f: &Rgba32FImage| {
            let (w, h): (u32, u32) = f.dimensions();
            acc.saturating_add(sandbox::estimate_image_bytes(w, h))
        });
        engine.check_memory_budget(extra)?;
    }
    cloned_clip.set_id(0);
    if let Some(st) = start_override {
        cloned_clip.set_timeline_start_sec(st);
    }
    mutate_video(engine, Some(&dst_sid), |dst_vs: &mut VideoSession| {
        if let Some((source_id, frames)) = mem_source {
            dst_vs.register_memory_source(source_id, frames);
        }
        let track_id: u64 = match explicit_track {
            Some(tid) => tid,
            None => dst_vs
                .get_project()
                .get_video_tracks()
                .first()
                .map(|t: &VideoTrack| t.get_id())
                .ok_or_else(|| ERR_NO_TRACK.to_string())?,
        };
        let new_clip_id: u64 = dst_vs.add_video_clip(track_id, cloned_clip)?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_SOURCE_SESSION_ID.to_string(), Value::String(src_sid));
        out.insert(
            K_TARGET_SESSION_ID.to_string(),
            Value::String(dst_sid.clone()),
        );
        out.insert(K_SOURCE_CLIP_ID.to_string(), Value::from(clip_id));
        out.insert(K_CLIP_ID.to_string(), Value::from(new_clip_id));
        out.insert(K_TRACK_ID.to_string(), Value::from(track_id));
        out.insert(
            K_DURATION_SEC.to_string(),
            Value::from(dst_vs.get_project().duration_sec()),
        );
        Ok(Value::Object(out))
    })
}
