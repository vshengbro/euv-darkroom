use super::*;

/// Dispatches deterministic recipe planning tools (`agent.plan_recipe`).
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `&str` - Tool identifier.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Tool arguments.
///
/// # Returns
/// `Option<DispatchOutcome>` - Dispatched result when handled.
pub(crate) fn dispatch_planner(
    engine: &mut AgentEngine,
    tool: &str,
    sid: Option<&str>,
    args: &Value,
) -> Option<DispatchOutcome> {
    match tool {
        TOOL_AGENT_PLAN_RECIPE => Some(plan_recipe(engine, sid, args)),
        _ => None,
    }
}

/// Deterministically plans a validated, executable `pipeline.run` step array from goal and session telemetry.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional target session ID.
/// - `&Value` - Arguments (`goal`, optional `intensity`, `target_aspect`, `export_path`, `validate`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Telemetry summary, rationale, validation flag and `steps`.
fn plan_recipe(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let goal: String = req_str(args, K_GOAL)?.to_ascii_lowercase();
    let intensity: f64 = opt_f64(args, K_INTENSITY, 1.0).clamp(0.0, 2.0);
    let target_aspect: Option<&str> = opt_str(args, K_TARGET_ASPECT);
    let export_path: Option<&str> = opt_str(args, K_EXPORT_PATH);
    let should_validate: bool = opt_bool(args, K_VALIDATE, true);
    let resolved_sid: Option<String> = engine.resolve_session_id(sid).ok();
    let tel: PlannerTelemetry = collect_session_telemetry(engine, resolved_sid.as_deref())?;
    let median_luma: f64 = tel.get_median_luma();
    let dr_ev: f64 = tel.get_dynamic_range_ev();
    let clipped_hi: u64 = tel.get_clipped_highlights();
    let mean_chroma: f64 = tel.get_mean_chroma();
    let mut steps: Vec<Value> = Vec::new();
    let mut rationale: Vec<Value> = Vec::new();
    match goal.as_str() {
        GOAL_PORTRAIT => {
            let exp_lift: f64 = if median_luma < 0.42 {
                ((0.45 - median_luma) * 2.2 * intensity).clamp(0.1, 2.5)
            } else if median_luma > 0.72 {
                (-((median_luma - 0.65) * 1.6 * intensity)).clamp(-1.5, -0.05)
            } else {
                0.08 * intensity
            };
            let hi_rec: f64 = if clipped_hi > 0 {
                (-0.35 * intensity).clamp(-1.0, 0.0)
            } else {
                (-0.12 * intensity).clamp(-0.6, 0.0)
            };
            let mut adj: Map<String, Value> = Map::new();
            adj.insert(K_EXPOSURE.to_string(), Value::from(round3(exp_lift)));
            adj.insert(K_HIGHLIGHTS.to_string(), Value::from(round3(hi_rec)));
            adj.insert(
                K_SHADOWS.to_string(),
                Value::from(round3((0.18 * intensity).clamp(0.0, 1.0))),
            );
            adj.insert(
                K_TEMPERATURE.to_string(),
                Value::from(round3((0.06 * intensity).clamp(-0.5, 0.5))),
            );
            adj.insert(
                K_VIBRANCE.to_string(),
                Value::from(round3((0.12 * intensity).clamp(0.0, 1.0))),
            );
            let mut adj_args: Map<String, Value> = Map::new();
            adj_args.insert(K_ADJUSTMENTS.to_string(), Value::Object(adj));
            steps.push(make_step(TOOL_DEVELOP_ADJUST, Value::Object(adj_args)));
            rationale.push(Value::String(format!(
                "Median luma {median_luma:.2} -> deterministic exposure {exp_lift:+.2} EV and highlight recovery {hi_rec:.2}"
            )));
            let mut prof: Map<String, Value> = Map::new();
            prof.insert(
                K_METHOD.to_string(),
                Value::String(V_GUIDED_FILTER.to_string()),
            );
            prof.insert(
                K_LUMA_STRENGTH.to_string(),
                Value::from(round3((0.25 * intensity).clamp(0.05, 0.8))),
            );
            prof.insert(
                K_CHROMA_STRENGTH.to_string(),
                Value::from(round3((0.35 * intensity).clamp(0.05, 0.9))),
            );
            prof.insert(K_DETAIL_PRESERVE.to_string(), Value::from(0.75));
            prof.insert(K_RADIUS.to_string(), Value::from(2));
            let mut den_args: Map<String, Value> = Map::new();
            den_args.insert(K_PROFILE.to_string(), Value::Object(prof));
            steps.push(make_step(TOOL_DEVELOP_DENOISE, Value::Object(den_args)));
            rationale.push(Value::String(RATIONALE_PORTRAIT_DENOISE.to_string()));
        }
        GOAL_LANDSCAPE => {
            let exp_adj: f64 = if median_luma < 0.35 {
                ((0.40 - median_luma) * 1.8 * intensity).clamp(0.05, 2.0)
            } else {
                0.0
            };
            let contrast_boost: f64 = if dr_ev < 5.0 {
                (0.28 * intensity).clamp(0.05, 1.0)
            } else {
                (0.14 * intensity).clamp(0.0, 0.6)
            };
            let vib_boost: f64 = if mean_chroma < 0.18 {
                (0.32 * intensity).clamp(0.05, 1.0)
            } else {
                (0.15 * intensity).clamp(0.0, 0.6)
            };
            let mut adj: Map<String, Value> = Map::new();
            adj.insert(K_EXPOSURE.to_string(), Value::from(round3(exp_adj)));
            adj.insert(K_CONTRAST.to_string(), Value::from(round3(contrast_boost)));
            adj.insert(
                K_CLARITY.to_string(),
                Value::from(round3((0.22 * intensity).clamp(0.0, 1.0))),
            );
            adj.insert(
                K_DEHAZE.to_string(),
                Value::from(round3((0.18 * intensity).clamp(0.0, 1.0))),
            );
            adj.insert(K_VIBRANCE.to_string(), Value::from(round3(vib_boost)));
            let mut adj_args: Map<String, Value> = Map::new();
            adj_args.insert(K_ADJUSTMENTS.to_string(), Value::Object(adj));
            steps.push(make_step(TOOL_DEVELOP_ADJUST, Value::Object(adj_args)));
            let mut sh_args: Map<String, Value> = Map::new();
            sh_args.insert(K_MODE.to_string(), Value::String(V_UNSHARP.to_string()));
            sh_args.insert(K_RADIUS.to_string(), Value::from(1.5));
            sh_args.insert(
                K_AMOUNT.to_string(),
                Value::from(round3((0.75 * intensity).clamp(0.1, 2.5))),
            );
            sh_args.insert(K_THRESHOLD.to_string(), Value::from(0.01));
            steps.push(make_step(TOOL_DEVELOP_SHARPEN, Value::Object(sh_args)));
            rationale.push(Value::String(format!(
                "Dynamic range {dr_ev:.1} EV and chroma {mean_chroma:.2} -> clarity/dehaze, vibrance {vib_boost:.2} and USM"
            )));
        }
        GOAL_ASTRO => {
            let mut bg_args: Map<String, Value> = Map::new();
            bg_args.insert(K_DEGREE.to_string(), Value::from(2));
            bg_args.insert(K_SUBTRACT.to_string(), Value::Bool(true));
            steps.push(make_step(TOOL_DEVELOP_EXTRACT_BG, Value::Object(bg_args)));
            let stretch_val: f64 = if median_luma < 0.15 {
                (14.0 * intensity).clamp(1.0, 50.0)
            } else {
                (5.0 * intensity).clamp(0.5, 25.0)
            };
            let mut adj: Map<String, Value> = Map::new();
            adj.insert(K_STRETCH.to_string(), Value::from(round3(stretch_val)));
            let mut adj_args: Map<String, Value> = Map::new();
            adj_args.insert(K_ADJUSTMENTS.to_string(), Value::Object(adj));
            steps.push(make_step(TOOL_DEVELOP_ADJUST, Value::Object(adj_args)));
            let mut wav_args: Map<String, Value> = Map::new();
            wav_args.insert(K_MODE.to_string(), Value::String(V_OKLAB.to_string()));
            wav_args.insert(
                K_GAINS.to_string(),
                Value::Array(vec![
                    Value::from(round3((0.20 * intensity).clamp(0.0, 1.0))),
                    Value::from(round3((0.12 * intensity).clamp(0.0, 1.0))),
                    Value::from(round3((0.06 * intensity).clamp(0.0, 1.0))),
                    Value::from(0.0),
                    Value::from(0.0),
                    Value::from(0.0),
                ]),
            );
            steps.push(make_step(TOOL_ASTRO_WAVELETS, Value::Object(wav_args)));
            rationale.push(Value::String(format!(
                "Sky median {median_luma:.3} -> degree-2 background removal, asinh stretch {stretch_val:.1} and OKLab wavelets"
            )));
        }
        GOAL_PRODUCT => {
            let mut adj_args: Map<String, Value> = Map::new();
            adj_args.insert(K_AUTO_LEVELS.to_string(), Value::Bool(true));
            steps.push(make_step(TOOL_DEVELOP_ADJUST, Value::Object(adj_args)));
            let mut sh_args: Map<String, Value> = Map::new();
            sh_args.insert(K_MODE.to_string(), Value::String(V_UNSHARP.to_string()));
            sh_args.insert(K_RADIUS.to_string(), Value::from(1.2));
            sh_args.insert(
                K_AMOUNT.to_string(),
                Value::from(round3((0.9 * intensity).clamp(0.2, 2.5))),
            );
            sh_args.insert(K_THRESHOLD.to_string(), Value::from(0.015));
            steps.push(make_step(TOOL_DEVELOP_SHARPEN, Value::Object(sh_args)));
            rationale.push(Value::String(RATIONALE_PRODUCT_CLEAN.to_string()));
        }
        GOAL_CINEMATIC => {
            let mut grade: Map<String, Value> = Map::new();
            grade.insert(K_TONE_MAP.to_string(), Value::String(V_ACES.to_string()));
            let mut grade_args: Map<String, Value> = Map::new();
            grade_args.insert(K_GRADE.to_string(), Value::Object(grade));
            steps.push(make_step(
                TOOL_DEVELOP_COLOR_GRADE,
                Value::Object(grade_args),
            ));
            let mut adj: Map<String, Value> = Map::new();
            adj.insert(
                K_CONTRAST.to_string(),
                Value::from(round3((0.18 * intensity).clamp(0.0, 1.0))),
            );
            adj.insert(
                K_VIBRANCE.to_string(),
                Value::from(round3((0.12 * intensity).clamp(0.0, 1.0))),
            );
            let mut adj_args: Map<String, Value> = Map::new();
            adj_args.insert(K_ADJUSTMENTS.to_string(), Value::Object(adj));
            steps.push(make_step(TOOL_DEVELOP_ADJUST, Value::Object(adj_args)));
            rationale.push(Value::String(RATIONALE_CINEMATIC.to_string()));
        }
        GOAL_LOW_LIGHT => {
            let mut prof: Map<String, Value> = Map::new();
            prof.insert(
                K_METHOD.to_string(),
                Value::String(V_NON_LOCAL_MEANS.to_string()),
            );
            prof.insert(
                K_LUMA_STRENGTH.to_string(),
                Value::from(round3((0.45 * intensity).clamp(0.1, 1.0))),
            );
            prof.insert(
                K_CHROMA_STRENGTH.to_string(),
                Value::from(round3((0.65 * intensity).clamp(0.1, 1.0))),
            );
            prof.insert(K_DETAIL_PRESERVE.to_string(), Value::from(0.65));
            prof.insert(K_RADIUS.to_string(), Value::from(2));
            let mut den_args: Map<String, Value> = Map::new();
            den_args.insert(K_PROFILE.to_string(), Value::Object(prof));
            steps.push(make_step(TOOL_DEVELOP_DENOISE, Value::Object(den_args)));
            let exp_lift: f64 = ((0.40 - median_luma).max(0.1) * 1.6 * intensity).clamp(0.15, 2.0);
            let mut adj: Map<String, Value> = Map::new();
            adj.insert(K_EXPOSURE.to_string(), Value::from(round3(exp_lift)));
            adj.insert(
                K_SHADOWS.to_string(),
                Value::from(round3((0.25 * intensity).clamp(0.0, 1.0))),
            );
            let mut adj_args: Map<String, Value> = Map::new();
            adj_args.insert(K_ADJUSTMENTS.to_string(), Value::Object(adj));
            steps.push(make_step(TOOL_DEVELOP_ADJUST, Value::Object(adj_args)));
            rationale.push(Value::String(format!(
                "Low-light median {median_luma:.2} -> OKLab NLM denoise before +{exp_lift:.2} EV lift"
            )));
        }
        GOAL_HDR => {
            let mut grade: Map<String, Value> = Map::new();
            grade.insert(K_TONE_MAP.to_string(), Value::String(V_AGX.to_string()));
            let mut grade_args: Map<String, Value> = Map::new();
            grade_args.insert(K_GRADE.to_string(), Value::Object(grade));
            steps.push(make_step(
                TOOL_DEVELOP_COLOR_GRADE,
                Value::Object(grade_args),
            ));
            let mut adj: Map<String, Value> = Map::new();
            adj.insert(
                K_HIGHLIGHTS.to_string(),
                Value::from(round3((-0.3 * intensity).clamp(-1.0, 0.0))),
            );
            adj.insert(
                K_SHADOWS.to_string(),
                Value::from(round3((0.25 * intensity).clamp(0.0, 1.0))),
            );
            let mut adj_args: Map<String, Value> = Map::new();
            adj_args.insert(K_ADJUSTMENTS.to_string(), Value::Object(adj));
            steps.push(make_step(TOOL_DEVELOP_ADJUST, Value::Object(adj_args)));
            rationale.push(Value::String(RATIONALE_HDR_AGX.to_string()));
        }
        GOAL_VIDEO_SOCIAL => {
            let clip_id: u64 = tel.get_first_clip_id().unwrap_or(1);
            let aspect: &str = target_aspect.unwrap_or(V_9X16);
            let mut props_args: Map<String, Value> = Map::new();
            props_args.insert(K_CLIP_ID.to_string(), Value::from(clip_id));
            props_args.insert(K_ASPECT.to_string(), Value::String(aspect.to_string()));
            steps.push(make_step(
                TOOL_VIDEO_SET_CLIP_PROPS,
                Value::Object(props_args),
            ));
            let mut cg: Map<String, Value> = Map::new();
            cg.insert(K_TONE_MAP.to_string(), Value::String(V_FILMIC.to_string()));
            let mut vgrade: Map<String, Value> = Map::new();
            vgrade.insert(K_COLOR_GRADE.to_string(), Value::Object(cg));
            vgrade.insert(
                K_TEMPORAL_DENOISE.to_string(),
                Value::from(round3((0.2 * intensity).clamp(0.0, 1.0))),
            );
            let mut grade_args: Map<String, Value> = Map::new();
            grade_args.insert(K_CLIP_ID.to_string(), Value::from(clip_id));
            grade_args.insert(K_GRADE.to_string(), Value::Object(vgrade));
            steps.push(make_step(
                TOOL_VIDEO_SET_CLIP_GRADE,
                Value::Object(grade_args),
            ));
            rationale.push(Value::String(format!(
                "Reframe clip #{clip_id} to {aspect} aspect and apply filmic VideoPsGrade"
            )));
        }
        _ => return Err(format!("{ERR_UNKNOWN_GOAL}: {goal}")),
    }
    if let Some(exp_path) = export_path {
        if tel.get_is_video() || goal == GOAL_VIDEO_SOCIAL {
            let mut exp_args: Map<String, Value> = Map::new();
            exp_args.insert(
                K_OUTPUT_PATH.to_string(),
                Value::String(exp_path.to_string()),
            );
            steps.push(make_step(TOOL_VIDEO_EXPORT, Value::Object(exp_args)));
        } else {
            let mut exp_args: Map<String, Value> = Map::new();
            exp_args.insert(K_PATH.to_string(), Value::String(exp_path.to_string()));
            steps.push(make_step(
                TOOL_SESSION_EXPORT_IMAGE,
                Value::Object(exp_args),
            ));
        }
    }
    let validated: bool = if should_validate {
        let dry: AgentResponse = engine.dry_run_pipeline(resolved_sid.clone(), &steps);
        if !dry.get_ok() {
            return Err(dry.error().unwrap_or(ERR_INVALID_ARG).to_string());
        }
        true
    } else {
        false
    };
    let rev: u64 = tel.get_revision();
    let mut out: Map<String, Value> = Map::new();
    out.insert(K_GOAL.to_string(), Value::String(goal));
    out.insert(
        KEY_SESSION_ID.to_string(),
        resolved_sid.clone().map_or(Value::Null, Value::String),
    );
    out.insert(K_TELEMETRY.to_string(), tel.get_json().clone());
    out.insert(K_RATIONALE.to_string(), Value::Array(rationale));
    out.insert(K_VALIDATED.to_string(), Value::Bool(validated));
    out.insert(KEY_STEPS.to_string(), Value::Array(steps));
    Ok((resolved_sid, rev, Value::Object(out)))
}

/// Collects live broadcast scopes telemetry from an open photo or video session for deterministic planning.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional resolved session ID.
///
/// # Returns
/// `Result<PlannerTelemetry, String>` - Computed telemetry or canonical defaults when no session is open.
fn collect_session_telemetry(
    engine: &mut AgentEngine,
    sid: Option<&str>,
) -> Result<PlannerTelemetry, String> {
    let Some(target_sid) = sid else {
        return Ok(PlannerTelemetry {
            json: Value::Null,
            is_video: false,
            first_clip_id: None,
            median_luma: 0.45,
            dynamic_range_ev: 6.0,
            clipped_highlights: 0,
            mean_chroma: 0.2,
            revision: 0,
        });
    };
    let (is_video, first_clip_id, rev, img): (bool, Option<u64>, u64, Rgba32FImage) = {
        let entry: &mut SessionEntry = engine
            .get_mut_sessions()
            .get_mut(target_sid)
            .ok_or_else(|| ERR_NO_SESSION.to_string())?;
        let rev: u64 = entry.get_revision();
        match entry.get_mut_payload() {
            SessionPayload::Photo(doc) => (false, None, rev, doc.render()),
            SessionPayload::Video(vs) => {
                let first_id: Option<u64> = vs
                    .get_project()
                    .get_video_tracks()
                    .iter()
                    .flat_map(|t: &VideoTrack| t.get_clips().iter())
                    .next()
                    .map(|c: &VideoClip| c.get_id());
                let t: f64 = vs.get_project().get_playhead_sec();
                let frame: Rgba32FImage = vs.render_frame_at(t)?;
                (true, first_id, rev, frame)
            }
        }
    };
    let (w, h): (u32, u32) = img.dimensions();
    let scopes: ImageScopes = Develop::compute_scopes(&img, 64, 32, 32);
    let median_luma: f64 = f64::from(scopes.get_percentiles_luma()[3]);
    let dr_ev: f64 = f64::from(scopes.get_dynamic_range_ev());
    let clipped_hi: u64 = scopes.get_linear_range().get_highlights();
    let clipped_lo: u64 = scopes.get_linear_range().get_shadows();
    let mean_chroma: f64 = f64::from(scopes.get_mean_chroma());
    let mut tmap: Map<String, Value> = Map::new();
    tmap.insert(
        K_KIND.to_string(),
        Value::String(if is_video { K_VIDEO } else { K_PHOTO }.to_string()),
    );
    tmap.insert(K_WIDTH.to_string(), Value::from(w));
    tmap.insert(K_HEIGHT.to_string(), Value::from(h));
    tmap.insert(K_MEDIAN_LUMA.to_string(), Value::from(round3(median_luma)));
    tmap.insert(K_DYNAMIC_RANGE_EV.to_string(), Value::from(round3(dr_ev)));
    tmap.insert(K_CLIPPED_HIGHLIGHTS.to_string(), Value::from(clipped_hi));
    tmap.insert(K_CLIPPED_SHADOWS.to_string(), Value::from(clipped_lo));
    tmap.insert(K_MEAN_CHROMA.to_string(), Value::from(round3(mean_chroma)));
    Ok(PlannerTelemetry {
        json: Value::Object(tmap),
        is_video,
        first_clip_id,
        median_luma,
        dynamic_range_ev: dr_ev,
        clipped_highlights: clipped_hi,
        mean_chroma,
        revision: rev,
    })
}

/// Constructs one `{tool, args}` pipeline step JSON object.
///
/// # Arguments
/// - `&str` - Dotted tool identifier.
/// - `Value` - Tool argument object.
///
/// # Returns
/// `Value` - Serialized pipeline step.
fn make_step(tool: &str, args: Value) -> Value {
    let mut m: Map<String, Value> = Map::new();
    m.insert(KEY_TOOL.to_string(), Value::String(tool.to_string()));
    m.insert(KEY_ARGS.to_string(), args);
    Value::Object(m)
}

/// Rounds a floating-point parameter to 3 decimal places for deterministic JSON serialization.
///
/// # Arguments
/// - `f64` - Input value.
///
/// # Returns
/// `f64` - Deterministically rounded value.
fn round3(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}
