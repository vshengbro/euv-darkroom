use super::*;

/// Dispatches macro recording, listing, export and import tools (`macro.*`).
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `&str` - Tool identifier.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Tool arguments.
///
/// # Returns
/// `Option<DispatchOutcome>` - Dispatched outcome when handled.
pub(crate) fn dispatch_macros(
    engine: &mut AgentEngine,
    tool: &str,
    sid: Option<&str>,
    args: &Value,
) -> Option<DispatchOutcome> {
    match tool {
        TOOL_MACRO_RECORD_START => Some(macro_record_start(engine, sid, args)),
        TOOL_MACRO_RECORD_STOP => Some(macro_record_stop(engine, args)),
        TOOL_MACRO_LIST => Some(Ok(macro_list(engine, args))),
        TOOL_MACRO_EXPORT_JSON => Some(macro_export_json(engine, args)),
        TOOL_MACRO_IMPORT_JSON => Some(macro_import_json(engine, args)),
        TOOL_MACRO_PLAY => {
            let resp: AgentResponse = play_macro_response(engine, sid.map(str::to_string), args);
            if resp.get_ok() {
                Some(Ok((
                    resp.session_id().map(str::to_string),
                    resp.get_revision(),
                    resp.get_result().clone(),
                )))
            } else {
                Some(Err(resp.error().unwrap_or(ERR_INVALID_ARG).to_string()))
            }
        }
        _ => None,
    }
}

/// Starts recording top-level agent actions into an active macro buffer.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID filter fallback.
/// - `&Value` - Arguments (`name`, optional `description`, `session_id`, `overwrite`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Recording status payload.
fn macro_record_start(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    if engine.active_recording().is_some() {
        return Err(ERR_MACRO_ALREADY_RECORDING.to_string());
    }
    let name: String = req_str(args, K_NAME)?.to_string();
    let description: String = opt_str(args, K_DESCRIPTION).unwrap_or("").to_string();
    let filter_sid: Option<String> = opt_str(args, KEY_SESSION_ID).or(sid).map(str::to_string);
    let overwrite: bool = opt_bool(args, K_OVERWRITE, false);
    if engine.get_macros().contains_key(&name) && !overwrite {
        return Err(format!("{ERR_MACRO_EXISTS}: {name}"));
    }
    engine.set_active_recording_state(Some(MacroRecording {
        name: name.clone(),
        description: description.clone(),
        session_id: filter_sid.clone(),
        overwrite,
        steps: Vec::new(),
    }));
    let mut out: Map<String, Value> = Map::new();
    out.insert(K_NAME.to_string(), Value::String(name));
    out.insert(K_DESCRIPTION.to_string(), Value::String(description));
    out.insert(
        KEY_SESSION_ID.to_string(),
        filter_sid.clone().map_or(Value::Null, Value::String),
    );
    out.insert(K_MACRO_RECORDING.to_string(), Value::Bool(true));
    Ok((filter_sid, 0, Value::Object(out)))
}

/// Stops an active macro recording and optionally saves the recorded [`AgentMacro`].
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `&Value` - Arguments (optional `save`, `parameters`, `guard`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Recorded step count and saved flag.
fn macro_record_stop(
    engine: &mut AgentEngine,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let Some(rec) = engine.take_active_recording() else {
        return Err(ERR_MACRO_NOT_RECORDING.to_string());
    };
    let save: bool = opt_bool(args, V_SAVE, true);
    let parameters: Vec<MacroParameter> = match args.get(K_MACRO_PARAMETERS) {
        Some(v) => from_value(v.clone()).map_err(|_| ERR_INVALID_ARG.to_string())?,
        None => Vec::new(),
    };
    let guard: Option<MacroQualityGuard> = match args.get(K_GUARD) {
        Some(v) if !v.is_null() => {
            Some(from_value(v.clone()).map_err(|_| ERR_INVALID_ARG.to_string())?)
        }
        _ => None,
    };
    let name: String = rec.get_name().clone();
    let description: String = rec.get_description().clone();
    let step_count: usize = rec.get_steps().len();
    let steps_json: Value = to_value(rec.get_steps()).unwrap_or(Value::Array(Vec::new()));
    if save {
        if engine.get_macros().contains_key(&name) && !rec.get_overwrite() {
            return Err(format!("{ERR_MACRO_EXISTS}: {name}"));
        }
        let macro_def: AgentMacro = AgentMacro {
            version: DEFAULT_MACRO_VERSION,
            name: name.clone(),
            description: description.clone(),
            parameters,
            steps: rec.get_steps().clone(),
            guard,
        };
        engine.get_mut_macros().insert(name.clone(), macro_def);
    }
    let mut out: Map<String, Value> = Map::new();
    out.insert(K_NAME.to_string(), Value::String(name));
    out.insert(K_DESCRIPTION.to_string(), Value::String(description));
    out.insert(KEY_STEP_COUNT.to_string(), Value::from(step_count));
    out.insert(KEY_STEPS.to_string(), steps_json);
    out.insert(K_MACRO_SAVED.to_string(), Value::Bool(save));
    Ok((None, 0, Value::Object(out)))
}

/// Lists all saved macros and active recording status in deterministic alphabetical order.
///
/// # Arguments
/// - `&AgentEngine` - Engine state.
/// - `&Value` - Optional `{include_steps}` flag.
///
/// # Returns
/// `(Option<String>, u64, Value)` - Recording state and saved macro summaries.
fn macro_list(engine: &AgentEngine, args: &Value) -> (Option<String>, u64, Value) {
    let include_steps: bool = opt_bool(args, K_MACRO_INCLUDE_STEPS, false);
    let rec_val: Value = match engine.active_recording() {
        Some(rec) => {
            let mut rm: Map<String, Value> = Map::new();
            rm.insert(K_NAME.to_string(), Value::String(rec.get_name().clone()));
            rm.insert(
                KEY_STEP_COUNT.to_string(),
                Value::from(rec.get_steps().len()),
            );
            rm.insert(
                KEY_SESSION_ID.to_string(),
                rec.session_id()
                    .map_or(Value::Null, |s: &str| Value::String(s.to_string())),
            );
            Value::Object(rm)
        }
        None => Value::Null,
    };
    let rows: Vec<Value> = engine
        .get_macros()
        .values()
        .map(|m: &AgentMacro| {
            let mut row: Map<String, Value> = Map::new();
            row.insert(K_MACRO_VERSION.to_string(), Value::from(m.get_version()));
            row.insert(K_NAME.to_string(), Value::String(m.get_name().clone()));
            row.insert(
                K_DESCRIPTION.to_string(),
                Value::String(m.get_description().clone()),
            );
            row.insert(KEY_STEP_COUNT.to_string(), Value::from(m.get_steps().len()));
            row.insert(
                K_MACRO_PARAMETERS.to_string(),
                to_value(m.get_parameters()).unwrap_or(Value::Array(Vec::new())),
            );
            if include_steps {
                row.insert(
                    KEY_STEPS.to_string(),
                    to_value(m.get_steps()).unwrap_or(Value::Array(Vec::new())),
                );
            }
            Value::Object(row)
        })
        .collect();
    let count: usize = rows.len();
    let mut out: Map<String, Value> = Map::new();
    out.insert(K_MACRO_RECORDING.to_string(), rec_val);
    out.insert(K_COUNT.to_string(), Value::from(count));
    out.insert(K_MACRO_MACROS.to_string(), Value::Array(rows));
    (None, 0, Value::Object(out))
}

/// Exports a saved [`AgentMacro`] as portable versioned JSON string and structured object.
///
/// # Arguments
/// - `&AgentEngine` - Engine state.
/// - `&Value` - Arguments (`name`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Serialized macro JSON payload.
fn macro_export_json(
    engine: &AgentEngine,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let name: &str = req_str(args, K_NAME)?;
    let Some(macro_def) = engine.get_macros().get(name) else {
        return Err(format!("{ERR_MACRO_NOT_FOUND}: {name}"));
    };
    let macro_json: String = to_string(macro_def).map_err(|_| ERR_MACRO_SERIALIZE.to_string())?;
    let macro_val: Value = to_value(macro_def).map_err(|_| ERR_MACRO_SERIALIZE.to_string())?;
    let mut out: Map<String, Value> = Map::new();
    out.insert(K_NAME.to_string(), Value::String(name.to_string()));
    out.insert(
        K_MACRO_VERSION.to_string(),
        Value::from(macro_def.get_version()),
    );
    out.insert(K_MACRO_JSON.to_string(), Value::String(macro_json));
    out.insert(K_MACRO_OBJ.to_string(), macro_val);
    Ok((None, 0, Value::Object(out)))
}

/// Imports and validates a portable [`AgentMacro`] from `macro_json` string or `macro` object.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `&Value` - Arguments (`macro_json` or `macro`, optional `name_override`, `overwrite`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Imported macro metadata.
fn macro_import_json(
    engine: &mut AgentEngine,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let raw_val: Value = if let Some(s) = opt_str(args, K_MACRO_JSON) {
        from_str(s).map_err(|_| ERR_MACRO_PARSE_FAILED.to_string())?
    } else if let Some(obj) = args.get(K_MACRO_OBJ) {
        obj.clone()
    } else {
        return Err(ERR_MACRO_IMPORT_EMPTY.to_string());
    };
    let mut macro_def: AgentMacro =
        from_value(raw_val).map_err(|_| ERR_MACRO_PARSE_FAILED.to_string())?;
    if let Some(override_name) = opt_str(args, K_MACRO_NAME_OVERRIDE) {
        macro_def.set_name(override_name.to_string());
    }
    if macro_def.get_name().trim().is_empty() {
        return Err(ERR_MACRO_PARSE_FAILED.to_string());
    }
    if macro_def.get_steps().is_empty() {
        return Err(ERR_MACRO_EMPTY_STEPS.to_string());
    }
    for step in macro_def.get_steps() {
        if ToolCatalog::find(step.get_tool()).is_none() {
            return Err(format!("{ERR_UNKNOWN_TOOL}: {}", step.get_tool()));
        }
    }
    let overwrite: bool = opt_bool(args, K_OVERWRITE, false);
    let name: String = macro_def.get_name().clone();
    if engine.get_macros().contains_key(&name) && !overwrite {
        return Err(format!("{ERR_MACRO_EXISTS}: {name}"));
    }
    let step_count: usize = macro_def.get_steps().len();
    engine.get_mut_macros().insert(name.clone(), macro_def);
    let mut out: Map<String, Value> = Map::new();
    out.insert(K_NAME.to_string(), Value::String(name));
    out.insert(KEY_STEP_COUNT.to_string(), Value::from(step_count));
    out.insert(K_MACRO_IMPORTED.to_string(), Value::Bool(true));
    Ok((None, 0, Value::Object(out)))
}

/// Executes `macro.play` with `{{var}}` templating, conditional quality guards, dry-run and batch replay.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<String>` - Optional target session ID.
/// - `&Value` - Macro replay arguments.
///
/// # Returns
/// `AgentResponse` - Detailed replay report or rolled-back error envelope.
pub(crate) fn play_macro_response(
    engine: &mut AgentEngine,
    req_sid: Option<String>,
    args: &Value,
) -> AgentResponse {
    let name: String = match req_str(args, K_NAME) {
        Ok(n) => n.to_string(),
        Err(err) => return AgentResponse::failure(TOOL_MACRO_PLAY.to_string(), req_sid, err),
    };
    let Some(macro_def) = engine.get_macros().get(&name).cloned() else {
        return AgentResponse::failure(
            TOOL_MACRO_PLAY.to_string(),
            req_sid,
            format!("{ERR_MACRO_NOT_FOUND}: {name}"),
        );
    };
    let vars: Map<String, Value> = build_macro_var_map(&macro_def, args);
    let resolved_steps: Vec<(String, Value, Option<MacroQualityGuard>)> =
        match resolve_macro_steps(&macro_def, &vars) {
            Ok(s) => s,
            Err(err) => return AgentResponse::failure(TOOL_MACRO_PLAY.to_string(), req_sid, err),
        };
    let top_guard: Option<MacroQualityGuard> = match args.get(K_GUARD) {
        Some(v) if !v.is_null() => match from_value(v.clone()) {
            Ok(g) => Some(g),
            Err(_) => {
                return AgentResponse::failure(
                    TOOL_MACRO_PLAY.to_string(),
                    req_sid,
                    ERR_INVALID_ARG.to_string(),
                );
            }
        },
        _ => macro_def.guard().cloned(),
    };
    if let Some(inputs_val) = args.get(K_INPUTS).and_then(Value::as_array) {
        return play_macro_batch_replay(
            engine,
            &name,
            inputs_val,
            args,
            &resolved_steps,
            top_guard.as_ref(),
        );
    }
    let dry_run: bool = opt_bool(args, KEY_DRY_RUN, false);
    if dry_run {
        let plain_steps: Vec<Value> = resolved_steps
            .iter()
            .map(|(t, a, _): &(String, Value, Option<MacroQualityGuard>)| {
                let mut sm: Map<String, Value> = Map::new();
                sm.insert(KEY_TOOL.to_string(), Value::String(t.clone()));
                sm.insert(KEY_ARGS.to_string(), a.clone());
                Value::Object(sm)
            })
            .collect();
        return engine.dry_run_pipeline(req_sid, &plain_steps);
    }
    play_macro_single_session(engine, &name, req_sid, &resolved_steps, top_guard.as_ref())
}

/// Builds the merged variable lookup map from macro parameter defaults and explicit `variables` overrides.
///
/// # Arguments
/// - `&AgentMacro` - Macro definition with optional default parameters.
/// - `&Value` - `macro.play` arguments object.
///
/// # Returns
/// `Map<String, Value>` - Effective variable map for `{{var}}` substitution.
fn build_macro_var_map(macro_def: &AgentMacro, args: &Value) -> Map<String, Value> {
    let mut vars: Map<String, Value> = Map::new();
    for param in macro_def.get_parameters() {
        if let Some(def_v) = param.default_value() {
            vars.insert(param.get_name().clone(), def_v.clone());
        }
    }
    if let Some(overrides) = args.get(K_MACRO_VARIABLES).and_then(Value::as_object) {
        for (k, v) in overrides {
            vars.insert(k.clone(), v.clone());
        }
    }
    vars
}

/// Resolves all `{{var}}` placeholders in a macro's steps and validates resulting step arguments.
///
/// # Arguments
/// - `&AgentMacro` - Macro definition.
/// - `&Map<String, Value>` - Effective variable bindings.
///
/// # Returns
/// `Result<Vec<(String, Value, Option<MacroQualityGuard>)>, String>` - Concrete resolved steps.
fn resolve_macro_steps(
    macro_def: &AgentMacro,
    vars: &Map<String, Value>,
) -> Result<Vec<(String, Value, Option<MacroQualityGuard>)>, String> {
    let mut out: Vec<(String, Value, Option<MacroQualityGuard>)> =
        Vec::with_capacity(macro_def.get_steps().len());
    for step in macro_def.get_steps() {
        let raw_args: Value = if step.get_args().is_object() {
            step.get_args().clone()
        } else {
            Value::Object(Map::new())
        };
        let resolved: Value = resolve_template_value(&raw_args, vars)?;
        ToolCatalog::validate_args(step.get_tool(), &resolved)?;
        out.push((step.get_tool().clone(), resolved, step.guard().cloned()));
    }
    Ok(out)
}

/// Recursively resolves `{{var}}` template placeholders inside any JSON value.
///
/// # Arguments
/// - `&Value` - Template JSON value.
/// - `&Map<String, Value>` - Variable bindings.
///
/// # Returns
/// `Result<Value, String>` - Substituted JSON value or missing-variable error.
fn resolve_template_value(val: &Value, vars: &Map<String, Value>) -> Result<Value, String> {
    match val {
        Value::String(s) => resolve_template_string(s, vars),
        Value::Array(items) => {
            let mut out: Vec<Value> = Vec::with_capacity(items.len());
            for item in items {
                out.push(resolve_template_value(item, vars)?);
            }
            Ok(Value::Array(out))
        }
        Value::Object(map) => {
            let mut out: Map<String, Value> = Map::new();
            for (k, v) in map {
                out.insert(k.clone(), resolve_template_value(v, vars)?);
            }
            Ok(Value::Object(out))
        }
        other => Ok(other.clone()),
    }
}

/// Substitutes exact typed `"{{var}}"` placeholders or embedded string interpolations.
///
/// # Arguments
/// - `&str` - Candidate template string.
/// - `&Map<String, Value>` - Variable bindings.
///
/// # Returns
/// `Result<Value, String>` - Typed substituted value or interpolated string.
fn resolve_template_string(raw: &str, vars: &Map<String, Value>) -> Result<Value, String> {
    let trimmed: &str = raw.trim();
    if let Some(inner) = trimmed
        .strip_prefix("{{")
        .and_then(|s: &str| s.strip_suffix("}}"))
        && !inner.contains("{{")
        && !inner.contains("}}")
    {
        let key: &str = inner.trim();
        let Some(bound) = vars.get(key) else {
            return Err(format!("{ERR_UNRESOLVED_MACRO_VAR}: {{{{{key}}}}}"));
        };
        return Ok(bound.clone());
    }
    if !raw.contains("{{") {
        return Ok(Value::String(raw.to_string()));
    }
    let mut rendered: String = String::with_capacity(raw.len());
    let mut rest: &str = raw;
    while let Some(open_idx) = rest.find("{{") {
        rendered.push_str(&rest[..open_idx]);
        let after_open: &str = &rest[open_idx + 2..];
        let Some(close_idx) = after_open.find("}}") else {
            rendered.push_str("{{");
            rest = after_open;
            continue;
        };
        let key: &str = after_open[..close_idx].trim();
        let Some(bound) = vars.get(key) else {
            return Err(format!("{ERR_UNRESOLVED_MACRO_VAR}: {{{{{key}}}}}"));
        };
        match bound {
            Value::String(s) => rendered.push_str(s),
            Value::Number(n) => rendered.push_str(&n.to_string()),
            Value::Bool(b) => rendered.push_str(&b.to_string()),
            Value::Null => {}
            other => rendered.push_str(&to_string(other).unwrap_or_default()),
        }
        rest = &after_open[close_idx + 2..];
    }
    rendered.push_str(rest);
    Ok(Value::String(rendered))
}

/// Replays resolved macro steps against a single target session with transactional guard rollback.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `&str` - Macro name.
/// - `Option<String>` - Optional target session ID.
/// - `&[(String, Value, Option<MacroQualityGuard>)]` - Resolved macro steps.
/// - `Option<&MacroQualityGuard>` - Optional post-macro quality guard.
///
/// # Returns
/// `AgentResponse` - Execution report or rolled-back failure envelope.
fn play_macro_single_session(
    engine: &mut AgentEngine,
    name: &str,
    req_sid: Option<String>,
    steps: &[(String, Value, Option<MacroQualityGuard>)],
    top_guard: Option<&MacroQualityGuard>,
) -> AgentResponse {
    let backup_sessions: BTreeMap<String, SessionEntry> = engine.get_sessions().clone();
    let backup_active: Option<String> = engine.active_session().map(str::to_string);
    let backup_next: u64 = engine.get_next_session_num();
    let backup_ui_state: UiViewState = engine.ui_bridge_state();
    let initial_sid: Option<String> = req_sid
        .clone()
        .or_else(|| engine.active_session().map(str::to_string));
    let baseline_img: Option<Rgba32FImage> = initial_sid
        .as_deref()
        .and_then(|s: &str| render_snapshot_image(engine, Some(s), None, None).ok())
        .map(|(_, _, img): (String, u64, Rgba32FImage)| img);
    let mut current_sid: Option<String> = initial_sid;
    let mut final_rev: u64 = 0;
    let mut executed_steps: usize = 0;
    let mut skipped_steps: usize = 0;
    let mut stopped_early: bool = false;
    let mut results: Vec<Value> = Vec::with_capacity(steps.len());
    let mut guard_evals: Vec<Value> = Vec::new();
    for (idx, (step_tool, step_args, step_guard)) in steps.iter().enumerate() {
        let step_sid: Option<String> = step_args
            .get(KEY_SESSION_ID)
            .and_then(Value::as_str)
            .map(str::to_string)
            .or_else(|| current_sid.clone());
        let action: &str = step_guard
            .as_ref()
            .and_then(|g: &MacroQualityGuard| g.on_trigger())
            .unwrap_or(V_GUARD_RUN_STEP);
        if let Some(guard) = step_guard
            && action == V_GUARD_RUN_STEP
        {
            let (triggered, telemetry): (bool, Value) = match evaluate_quality_guard(
                engine,
                step_sid.as_deref(),
                baseline_img.as_ref(),
                guard,
            ) {
                Ok(v) => v,
                Err(err) => {
                    restore_macro_backup(
                        engine,
                        backup_sessions,
                        backup_active,
                        backup_next,
                        backup_ui_state,
                    );
                    return macro_rollback_failure(current_sid, idx, err, Value::Null);
                }
            };
            guard_evals.push(telemetry.clone());
            if !triggered {
                skipped_steps += 1;
                let mut skip_row: Map<String, Value> = Map::new();
                skip_row.insert(KEY_INDEX_FIELD.to_string(), Value::from(idx));
                skip_row.insert(KEY_TOOL.to_string(), Value::String(step_tool.clone()));
                skip_row.insert(K_MACRO_SKIPPED.to_string(), Value::Bool(true));
                skip_row.insert(K_GUARD.to_string(), telemetry);
                results.push(Value::Object(skip_row));
                continue;
            }
        }
        let resp: AgentResponse = engine.call(AgentRequest::new(
            step_tool.clone(),
            step_sid,
            step_args.clone(),
        ));
        if !resp.get_ok() {
            restore_macro_backup(
                engine,
                backup_sessions,
                backup_active,
                backup_next,
                backup_ui_state,
            );
            let msg: String = resp.error().unwrap_or(ERR_INVALID_ARG).to_string();
            return macro_rollback_failure(current_sid, idx, msg, Value::Null);
        }
        executed_steps += 1;
        if let Some(sid_out) = resp.session_id() {
            current_sid = Some(sid_out.to_string());
        }
        final_rev = resp.get_revision();
        results.push(resp.get_result().clone());
        if let Some(guard) = step_guard
            && action != V_GUARD_RUN_STEP
        {
            let (triggered, telemetry): (bool, Value) = match evaluate_quality_guard(
                engine,
                current_sid.as_deref(),
                baseline_img.as_ref(),
                guard,
            ) {
                Ok(v) => v,
                Err(err) => {
                    restore_macro_backup(
                        engine,
                        backup_sessions,
                        backup_active,
                        backup_next,
                        backup_ui_state,
                    );
                    return macro_rollback_failure(current_sid, idx, err, Value::Null);
                }
            };
            guard_evals.push(telemetry.clone());
            if triggered {
                if action == V_GUARD_ABORT_ROLLBACK {
                    restore_macro_backup(
                        engine,
                        backup_sessions,
                        backup_active,
                        backup_next,
                        backup_ui_state,
                    );
                    return macro_rollback_failure(
                        current_sid,
                        idx,
                        ERR_MACRO_GUARD_ABORT.to_string(),
                        telemetry,
                    );
                }
                if action == V_GUARD_STOP {
                    stopped_early = true;
                    break;
                }
            }
        }
    }
    if let Some(guard) = top_guard {
        let (triggered, telemetry): (bool, Value) = match evaluate_quality_guard(
            engine,
            current_sid.as_deref(),
            baseline_img.as_ref(),
            guard,
        ) {
            Ok(v) => v,
            Err(err) => {
                restore_macro_backup(
                    engine,
                    backup_sessions,
                    backup_active,
                    backup_next,
                    backup_ui_state,
                );
                return macro_rollback_failure(current_sid, executed_steps, err, Value::Null);
            }
        };
        guard_evals.push(telemetry.clone());
        let top_action: &str = guard.on_trigger().unwrap_or(V_GUARD_ABORT_ROLLBACK);
        if triggered && top_action == V_GUARD_ABORT_ROLLBACK {
            restore_macro_backup(
                engine,
                backup_sessions,
                backup_active,
                backup_next,
                backup_ui_state,
            );
            return macro_rollback_failure(
                current_sid,
                executed_steps,
                ERR_MACRO_GUARD_ABORT.to_string(),
                telemetry,
            );
        }
    }
    let mut out: Map<String, Value> = Map::new();
    out.insert(K_NAME.to_string(), Value::String(name.to_string()));
    out.insert(
        K_MACRO_EXECUTED_STEPS.to_string(),
        Value::from(executed_steps),
    );
    out.insert(
        K_MACRO_SKIPPED_STEPS.to_string(),
        Value::from(skipped_steps),
    );
    out.insert(K_MACRO_STOPPED.to_string(), Value::Bool(stopped_early));
    out.insert(K_MACRO_GUARD_EVALS.to_string(), Value::Array(guard_evals));
    out.insert(KEY_RESULTS.to_string(), Value::Array(results));
    AgentResponse::success(
        TOOL_MACRO_PLAY.to_string(),
        current_sid,
        final_rev,
        Value::Object(out),
    )
}

/// Replays a resolved macro across multiple local files in parallel with isolated sessions.
///
/// # Arguments
/// - `&mut AgentEngine` - Parent engine state carrying sandbox, presets, macros and progress token.
/// - `&str` - Macro identifier.
/// - `&[Value]` - Input path JSON string array.
/// - `&Value` - Original `macro.play` arguments.
/// - `&[(String, Value, Option<MacroQualityGuard>)]` - Resolved macro steps.
/// - `Option<&MacroQualityGuard>` - Optional post-macro guard.
///
/// # Returns
/// `AgentResponse` - Ordered multi-file batch replay report with concurrency telemetry.
fn play_macro_batch_replay(
    engine: &mut AgentEngine,
    name: &str,
    inputs_raw: &[Value],
    args: &Value,
    steps: &[(String, Value, Option<MacroQualityGuard>)],
    top_guard: Option<&MacroQualityGuard>,
) -> AgentResponse {
    let Some(out_dir_str) = opt_str(args, K_OUTPUT_DIR) else {
        return AgentResponse::failure(
            TOOL_MACRO_PLAY.to_string(),
            None,
            ERR_MACRO_BATCH_OUTPUT_DIR.to_string(),
        );
    };
    let mut inputs: Vec<String> = Vec::with_capacity(inputs_raw.len());
    for item in inputs_raw {
        let Some(p) = item.as_str() else {
            return AgentResponse::failure(
                TOOL_MACRO_PLAY.to_string(),
                None,
                format!("{ERR_INVALID_ARG}: {K_INPUTS}"),
            );
        };
        if let Err(err) = engine.get_sandbox().validate_read_path(p) {
            return AgentResponse::failure(TOOL_MACRO_PLAY.to_string(), None, err);
        }
        inputs.push(p.to_string());
    }
    let out_dir: PathBuf = match ensure_sandboxed_dir(engine.get_sandbox(), out_dir_str) {
        Ok(d) => d,
        Err(err) => return AgentResponse::failure(TOOL_MACRO_PLAY.to_string(), None, err),
    };
    let export_fmt: String = opt_str(args, K_EXPORT_FORMAT)
        .unwrap_or(K_PNG_EXT)
        .to_ascii_lowercase();
    let export_opts: Option<Value> = args.get(K_EXPORT_OPTIONS).cloned();
    let continue_on_error: bool = opt_bool(args, K_CONTINUE_ON_ERROR, false);
    let suffix: String = opt_str(args, K_SUFFIX).unwrap_or("").to_string();
    let concurrency: usize = opt_u32(args, K_CONCURRENCY, 1).clamp(1, 32) as usize;
    let total: usize = inputs.len();
    let mut output_paths: Vec<String> = Vec::with_capacity(total);
    for input_path in &inputs {
        let stem: String = Path::new(input_path)
            .file_stem()
            .and_then(|s: &OsStr| s.to_str())
            .filter(|s: &&str| !s.is_empty())
            .unwrap_or(DEFAULT_BATCH_STEM)
            .to_string();
        let output_file: PathBuf = out_dir.join(format!("{stem}{suffix}.{export_fmt}"));
        let output_path_str: String = output_file.to_string_lossy().to_string();
        if let Err(err) = engine.get_sandbox().validate_write_path(&output_path_str) {
            return AgentResponse::failure(TOOL_MACRO_PLAY.to_string(), None, err);
        }
        output_paths.push(output_path_str);
    }
    let macro_name: String = name.to_string();
    let steps_owned: Vec<(String, Value, Option<MacroQualityGuard>)> = steps.to_vec();
    let top_guard_owned: Option<MacroQualityGuard> = top_guard.cloned();
    let sandbox_cfg: AgentSandboxConfig = engine.get_sandbox().clone();
    let presets_snap: BTreeMap<String, AgentPreset> = engine.get_presets().clone();
    let macros_snap: BTreeMap<String, AgentMacro> = engine.get_macros().clone();
    let log_level: String = engine.mcp_log_level().to_string();
    let batch_start: BenchTimer = bench_start();
    let outcomes: Vec<(String, String, Result<u64, String>, f64)> = run_batch_workers(
        &inputs,
        &output_paths,
        concurrency,
        |idx: usize, in_p: &str, out_p: &str| {
            let item_start: BenchTimer = bench_start();
            let mut worker: AgentEngine = AgentEngine::with_sandbox(sandbox_cfg.clone());
            worker.set_presets(presets_snap.clone());
            worker.set_macros(macros_snap.clone());
            worker.set_mcp_log_level(log_level.clone());
            let temp_sid: String = format!("{PREFIX_BATCH_SESSION}macro-{idx}");
            let mut open_args: Map<String, Value> = Map::new();
            open_args.insert(K_PATH.to_string(), Value::String(in_p.to_string()));
            let open_resp: AgentResponse = worker.call(AgentRequest::new(
                TOOL_SESSION_OPEN_FILE.to_string(),
                Some(temp_sid.clone()),
                Value::Object(open_args),
            ));
            let res: Result<u64, String> = if !open_resp.get_ok() {
                Err(open_resp.error().unwrap_or(ERR_INVALID_ARG).to_string())
            } else {
                let play_resp: AgentResponse = play_macro_single_session(
                    &mut worker,
                    &macro_name,
                    Some(temp_sid.clone()),
                    &steps_owned,
                    top_guard_owned.as_ref(),
                );
                if !play_resp.get_ok() {
                    Err(play_resp.error().unwrap_or(ERR_INVALID_ARG).to_string())
                } else {
                    let mut exp_args: Map<String, Value> = Map::new();
                    exp_args.insert(K_PATH.to_string(), Value::String(out_p.to_string()));
                    exp_args.insert(K_EXTENSION.to_string(), Value::String(export_fmt.clone()));
                    if let Some(ref opts) = export_opts {
                        exp_args.insert(K_OPTIONS.to_string(), opts.clone());
                    }
                    let exp_resp: AgentResponse = worker.call(AgentRequest::new(
                        TOOL_SESSION_EXPORT_IMAGE.to_string(),
                        Some(temp_sid),
                        Value::Object(exp_args),
                    ));
                    if !exp_resp.get_ok() {
                        Err(exp_resp.error().unwrap_or(ERR_INVALID_ARG).to_string())
                    } else {
                        Ok(exp_resp
                            .get_result()
                            .get(K_BYTES)
                            .and_then(Value::as_u64)
                            .unwrap_or(0))
                    }
                }
            };
            let elapsed: f64 = bench_elapsed_ms(item_start);
            (in_p.to_string(), out_p.to_string(), res, elapsed)
        },
    );
    let total_elapsed_ms: f64 = bench_elapsed_ms(batch_start);
    let mut succeeded: usize = 0;
    let mut failed: usize = 0;
    let mut sum_item_ms: f64 = 0.0;
    let mut items: Vec<Value> = Vec::with_capacity(total);
    let mut first_err: Option<String> = None;
    for (idx, (in_p, out_p, outcome, item_ms)) in outcomes.into_iter().enumerate() {
        sum_item_ms += item_ms;
        engine.emit_progress(idx + 1, total, &in_p);
        match outcome {
            Ok(bytes) => {
                succeeded += 1;
                let mut row: Map<String, Value> = Map::new();
                row.insert(K_INPUT.to_string(), Value::String(in_p));
                row.insert(K_OUTPUT.to_string(), Value::String(out_p));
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
                row.insert(K_INPUT.to_string(), Value::String(in_p));
                row.insert(K_OUTPUT.to_string(), Value::String(out_p));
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
        return AgentResponse::failure(TOOL_MACRO_PLAY.to_string(), None, err);
    }
    let speedup: f64 = if total_elapsed_ms > 0.000_1 {
        sum_item_ms / total_elapsed_ms
    } else {
        1.0
    };
    let mut out: Map<String, Value> = Map::new();
    out.insert(K_NAME.to_string(), Value::String(name.to_string()));
    out.insert(K_TOTAL.to_string(), Value::from(total));
    out.insert(K_SUCCEEDED.to_string(), Value::from(succeeded));
    out.insert(K_FAILED.to_string(), Value::from(failed));
    out.insert(K_CONCURRENCY.to_string(), Value::from(concurrency));
    out.insert(
        K_TOTAL_ELAPSED_MS.to_string(),
        Value::from(total_elapsed_ms),
    );
    out.insert(K_SUM_ITEM_MS.to_string(), Value::from(sum_item_ms));
    out.insert(K_PARALLEL_SPEEDUP.to_string(), Value::from(speedup));
    out.insert(K_ITEMS.to_string(), Value::Array(items));
    AgentResponse::success(TOOL_MACRO_PLAY.to_string(), None, 0, Value::Object(out))
}

/// Evaluates `if_psnr_lt` and `if_clipped_gt` predicates for a [`MacroQualityGuard`].
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Current session ID.
/// - `Option<&Rgba32FImage>` - Pre-macro baseline snapshot captured before step 0.
/// - `&MacroQualityGuard` - Guard specification.
///
/// # Returns
/// `Result<(bool, Value), String>` - `(triggered, telemetry_json)`.
fn evaluate_quality_guard(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    baseline_img: Option<&Rgba32FImage>,
    guard: &MacroQualityGuard,
) -> Result<(bool, Value), String> {
    let mut checks: Vec<bool> = Vec::new();
    let mut telemetry: Map<String, Value> = Map::new();
    if let Some(psnr_limit) = guard.if_psnr_lt() {
        let (_, _, cur_img): (String, u64, Rgba32FImage) =
            render_snapshot_image(engine, sid, None, None)?;
        let ref_img: Rgba32FImage =
            if guard.reference_session_id().is_some() || guard.reference_checkpoint().is_some() {
                let ref_sid: Option<&str> = guard.reference_session_id().or(sid);
                let (_, _, img): (String, u64, Rgba32FImage) =
                    render_snapshot_image(engine, ref_sid, guard.reference_checkpoint(), None)?;
                img
            } else if let Some(base) = baseline_img {
                base.clone()
            } else {
                cur_img.clone()
            };
        let psnr_db: f64 = if ref_img.dimensions() == cur_img.dimensions() {
            let qa: Value =
                inspect::compute_image_qa_metrics(&ref_img, false, &cur_img, false, false);
            qa.get(K_PSNR_DB).and_then(Value::as_f64).unwrap_or(999.0)
        } else {
            0.0
        };
        let hit: bool = psnr_db < psnr_limit;
        checks.push(hit);
        telemetry.insert(K_PSNR_DB.to_string(), Value::from(psnr_db));
        telemetry.insert(K_MACRO_IF_PSNR_LT.to_string(), Value::from(psnr_limit));
    }
    if let Some(clip_limit) = guard.if_clipped_gt() {
        let (_, _, scopes): (String, u64, ImageScopes) =
            get_or_compute_scopes(engine, sid, 128, 64, 64, None)?;
        let clipped_frac: f64 = compute_scopes_clipped_fraction(&scopes);
        let hit: bool = clipped_frac > clip_limit;
        checks.push(hit);
        telemetry.insert(K_MACRO_CLIPPED_FRAC.to_string(), Value::from(clipped_frac));
        telemetry.insert(K_MACRO_IF_CLIPPED_GT.to_string(), Value::from(clip_limit));
    }
    let triggered: bool = if checks.is_empty() {
        false
    } else if guard.mode() == Some(V_GUARD_MODE_ALL) {
        checks.iter().all(|&b: &bool| b)
    } else {
        checks.iter().any(|&b: &bool| b)
    };
    telemetry.insert(K_MACRO_TRIGGERED.to_string(), Value::Bool(triggered));
    if let Some(act) = guard.on_trigger() {
        telemetry.insert(
            K_MACRO_ON_TRIGGER.to_string(),
            Value::String(act.to_string()),
        );
    }
    Ok((triggered, Value::Object(telemetry)))
}

/// Computes peak RGB highlight/shadow endpoint clipping fraction in `0.0..=1.0` from [`ImageScopes`].
///
/// # Arguments
/// - `&ImageScopes` - Computed or cached broadcast scopes.
///
/// # Returns
/// `f64` - Maximum clipped pixel fraction across R, G, and B histograms.
fn compute_scopes_clipped_fraction(scopes: &ImageScopes) -> f64 {
    let hists: &[Vec<u32>; 4] = scopes.get_histograms();
    let mut peak_clipped: f64 = 0.0;
    for bins in hists.iter().take(3_usize) {
        if bins.len() < 256 {
            continue;
        }
        let total: u64 = bins.iter().map(|&v: &u32| u64::from(v)).sum::<u64>().max(1);
        let clipped: u64 = u64::from(bins[0]).saturating_add(u64::from(bins[255]));
        let frac: f64 = (clipped as f64) / (total as f64);
        if frac > peak_clipped {
            peak_clipped = frac;
        }
    }
    peak_clipped.clamp(0.0, 1.0)
}

/// Restores engine session and UI state snapshots after a macro replay error or guard rollback.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `BTreeMap<String, SessionEntry>` - Saved session map.
/// - `Option<String>` - Saved active session ID.
/// - `u64` - Saved session ID counter.
/// - `UiViewState` - Saved Studio UI state snapshot.
fn restore_macro_backup(
    engine: &mut AgentEngine,
    sessions: BTreeMap<String, SessionEntry>,
    active: Option<String>,
    next_num: u64,
    ui_state: UiViewState,
) {
    engine.set_sessions(sessions);
    engine.set_active_session(active);
    engine.set_next_session_num(next_num);
    engine.sync_external_ui_state(ui_state);
    engine.clear_scopes_cache();
}

/// Builds a rolled-back failure [`AgentResponse`] for `macro.play`.
///
/// # Arguments
/// - `Option<String>` - Active session ID context.
/// - `usize` - Step index where failure or rollback occurred.
/// - `String` - Error message.
/// - `Value` - Optional guard evaluation telemetry.
///
/// # Returns
/// `AgentResponse` - Failure envelope with `rolled_back: true`.
fn macro_rollback_failure(
    sid: Option<String>,
    step_idx: usize,
    msg: String,
    guard_val: Value,
) -> AgentResponse {
    let mut err_obj: Map<String, Value> = Map::new();
    err_obj.insert(KEY_STEP_INDEX.to_string(), Value::from(step_idx));
    err_obj.insert(KEY_ROLLED_BACK.to_string(), Value::Bool(true));
    if !guard_val.is_null() {
        err_obj.insert(K_GUARD.to_string(), guard_val);
    }
    let mut fail: AgentResponse = AgentResponse::failure(TOOL_MACRO_PLAY.to_string(), sid, msg);
    fail.set_result(Value::Object(err_obj));
    fail
}
