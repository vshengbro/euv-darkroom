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
/// - `&Value` - Arguments (`goal`, optional `intensity`, `target_aspect`, `export_path`, `inputs`, `output_dir`, `validate`).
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
    let mut tel: PlannerTelemetry = collect_session_telemetry(engine, resolved_sid.as_deref())?;
    if goal == GOAL_ASTRO_PLANETARY {
        let disp: Option<[f32; 4]> = resolved_sid
            .as_deref()
            .and_then(|id: &str| engine.photo_document(id))
            .and_then(|doc: &Document| Astro::measure_rgb(doc.active_image()).ok());
        tel.set_rgb_dispersion(disp);
    }
    let mut steps: Vec<Value> = Vec::new();
    let mut rationale: Vec<Value> = Vec::new();
    build_recipe_steps(
        &goal,
        intensity,
        target_aspect,
        args,
        &tel,
        &mut steps,
        &mut rationale,
    )?;
    if let Some(exp_path) = export_path {
        if tel.get_is_video() || is_video_goal(&goal) {
            let mut exp_args: Map<String, Value> = Map::new();
            exp_args.insert(
                K_OUTPUT_PATH.to_string(),
                Value::String(exp_path.to_string()),
            );
            steps.push(make_step(TOOL_VIDEO_EXPORT, Value::Object(exp_args)));
        } else if goal == GOAL_RAW_TO_DNG_ARCHIVE {
            let mut dng_args: Map<String, Value> = Map::new();
            dng_args.insert(
                K_OUTPUT_PATH.to_string(),
                Value::String(exp_path.to_string()),
            );
            dng_args.insert(K_INHERIT_META_PLAN.to_string(), Value::Bool(true));
            steps.push(make_step(TOOL_FORMATS_ENCODE_DNG, Value::Object(dng_args)));
        } else if goal == GOAL_PRINT_CMYK_PACKAGE {
            let mut cmyk_args: Map<String, Value> = Map::new();
            cmyk_args.insert(
                K_OUTPUT_PATH.to_string(),
                Value::String(exp_path.to_string()),
            );
            cmyk_args.insert(
                K_BIT_DEPTH.to_string(),
                Value::String(V_BITS16_PLAN.to_string()),
            );
            cmyk_args.insert(
                K_COMPRESSION_PLAN.to_string(),
                Value::String(V_DEFLATE_PLAN.to_string()),
            );
            steps.push(make_step(
                TOOL_FORMATS_ENCODE_CMYK_TIFF,
                Value::Object(cmyk_args),
            ));
        } else if goal == GOAL_CINEMA_LUT_AUTHORING {
            let mut grade: Map<String, Value> = Map::new();
            grade.insert(K_TONE_MAP.to_string(), Value::String(V_ACES.to_string()));
            let mut lut_args: Map<String, Value> = Map::new();
            lut_args.insert(
                K_TITLE_PLAN.to_string(),
                Value::String(V_TITLE_CINEMA_LUT.to_string()),
            );
            lut_args.insert(K_SIZE.to_string(), Value::from(33));
            lut_args.insert(K_GRADE.to_string(), Value::Object(grade));
            lut_args.insert(
                K_OUTPUT_PATH.to_string(),
                Value::String(exp_path.to_string()),
            );
            steps.push(make_step(
                TOOL_DEVELOP_EXPORT_CUBE_LUT,
                Value::Object(lut_args),
            ));
        } else {
            let mut exp_args: Map<String, Value> = Map::new();
            exp_args.insert(K_PATH.to_string(), Value::String(exp_path.to_string()));
            if goal == GOAL_BATCH_WEB_EXPORT || goal == GOAL_SOCIAL_THUMBNAILS {
                exp_args.insert(K_OPTIONS.to_string(), web_export_options_json());
            }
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

/// Reports whether a planner goal operates on video timeline sessions.
///
/// # Arguments
/// - `&str` - Lowercased planner goal identifier.
///
/// # Returns
/// `bool` - True for video goals.
fn is_video_goal(goal: &str) -> bool {
    goal == GOAL_VIDEO_SOCIAL
        || goal == GOAL_VIDEO_CINEMA_GRADE
        || goal == GOAL_VIDEO_SHORTS_9X16
        || goal == GOAL_VIDEO_AUTO_JUMPCUT
        || goal == GOAL_VIDEO_GRID_2X2
        || goal == GOAL_VIDEO_CHROMA_MASTER
        || goal == GOAL_VIDEO_BEAT_SYNC_REEL
}

/// Populates deterministic `steps` and `rationale` for all 19 supported commercial and Wave 1 recipe goals.
///
/// # Arguments
/// - `&str` - Lowercased goal identifier.
/// - `f64` - Clamped intensity multiplier (`0.0..=2.0`).
/// - `Option<&str>` - Optional target aspect ratio string.
/// - `&Value` - Full planner arguments for optional batch inputs/output_dir.
/// - `&PlannerTelemetry` - Live session broadcast telemetry.
/// - `&mut Vec<Value>` - Output step list.
/// - `&mut Vec<Value>` - Output rationale list.
///
/// # Returns
/// `Result<(), String>` - `Ok(())` on recognized goal or error.
fn build_recipe_steps(
    goal: &str,
    intensity: f64,
    target_aspect: Option<&str>,
    args: &Value,
    tel: &PlannerTelemetry,
    steps: &mut Vec<Value>,
    rationale: &mut Vec<Value>,
) -> Result<(), String> {
    let median_luma: f64 = tel.get_median_luma();
    let dr_ev: f64 = tel.get_dynamic_range_ev();
    let clipped_hi: u64 = tel.get_clipped_highlights();
    let mean_chroma: f64 = tel.get_mean_chroma();
    match goal {
        GOAL_PORTRAIT => {
            plan_portrait_base(intensity, median_luma, clipped_hi, steps, rationale);
        }
        GOAL_PORTRAIT_STUDIO => {
            plan_portrait_base(intensity, median_luma, clipped_hi, steps, rationale);
            let mut grade: Map<String, Value> = Map::new();
            grade.insert(K_TONE_MAP.to_string(), Value::String(V_FILMIC.to_string()));
            let mut grade_args: Map<String, Value> = Map::new();
            grade_args.insert(K_GRADE.to_string(), Value::Object(grade));
            steps.push(make_step(
                TOOL_DEVELOP_COLOR_GRADE,
                Value::Object(grade_args),
            ));
            let mut fs_args: Map<String, Value> = Map::new();
            fs_args.insert(K_RADIUS.to_string(), Value::from(4));
            steps.push(make_step(TOOL_LAYER_FREQ_SEP, Value::Object(fs_args)));
            rationale.push(Value::String(RATIONALE_PORTRAIT_STUDIO.to_string()));
        }
        GOAL_LANDSCAPE => {
            plan_landscape_base(intensity, median_luma, dr_ev, mean_chroma, steps, rationale);
        }
        GOAL_RAW_LANDSCAPE_HDR => {
            let mut grade: Map<String, Value> = Map::new();
            grade.insert(K_TONE_MAP.to_string(), Value::String(V_AGX.to_string()));
            let mut grade_args: Map<String, Value> = Map::new();
            grade_args.insert(K_GRADE.to_string(), Value::Object(grade));
            steps.push(make_step(
                TOOL_DEVELOP_COLOR_GRADE,
                Value::Object(grade_args),
            ));
            let exp_adj: f64 = if median_luma < 0.35 {
                ((0.40 - median_luma) * 1.6 * intensity).clamp(0.05, 1.8)
            } else {
                0.0
            };
            let vib_boost: f64 = if mean_chroma < 0.20 {
                (0.28 * intensity).clamp(0.05, 1.0)
            } else {
                (0.14 * intensity).clamp(0.0, 0.6)
            };
            let mut adj: Map<String, Value> = Map::new();
            adj.insert(K_EXPOSURE.to_string(), Value::from(round3(exp_adj)));
            adj.insert(
                K_HIGHLIGHTS.to_string(),
                Value::from(round3((-0.45 * intensity).clamp(-1.0, 0.0))),
            );
            adj.insert(
                K_SHADOWS.to_string(),
                Value::from(round3((0.35 * intensity).clamp(0.0, 1.0))),
            );
            adj.insert(
                K_CLARITY.to_string(),
                Value::from(round3((0.25 * intensity).clamp(0.0, 1.0))),
            );
            adj.insert(
                K_DEHAZE.to_string(),
                Value::from(round3((0.22 * intensity).clamp(0.0, 1.0))),
            );
            adj.insert(K_VIBRANCE.to_string(), Value::from(round3(vib_boost)));
            let mut adj_args: Map<String, Value> = Map::new();
            adj_args.insert(K_ADJUSTMENTS.to_string(), Value::Object(adj));
            steps.push(make_step(TOOL_DEVELOP_ADJUST, Value::Object(adj_args)));
            let mut lens: Map<String, Value> = Map::new();
            lens.insert(
                K_VIGNETTE_EV.to_string(),
                Value::from(round3((0.25 * intensity).clamp(0.0, 1.5))),
            );
            lens.insert(K_CA_RED.to_string(), Value::from(0.002));
            lens.insert(K_CA_BLUE.to_string(), Value::from(-0.002));
            let mut lens_args: Map<String, Value> = Map::new();
            lens_args.insert(K_LENS.to_string(), Value::Object(lens));
            steps.push(make_step(
                TOOL_DEVELOP_LENS_CORRECT,
                Value::Object(lens_args),
            ));
            steps.push(make_usm_step(1.5, (0.8 * intensity).clamp(0.1, 2.5), 0.01));
            rationale.push(Value::String(RATIONALE_RAW_LANDSCAPE_HDR.to_string()));
        }
        GOAL_ASTRO => {
            plan_astro_stretch_base(intensity, median_luma, steps, rationale);
        }
        GOAL_ASTRO_NARROWBAND => {
            let mut bg_args: Map<String, Value> = Map::new();
            bg_args.insert(K_DEGREE.to_string(), Value::from(2));
            bg_args.insert(K_SUBTRACT.to_string(), Value::Bool(true));
            steps.push(make_step(TOOL_DEVELOP_EXTRACT_BG, Value::Object(bg_args)));
            let stretch_val: f64 = if median_luma < 0.15 {
                (16.0 * intensity).clamp(1.0, 50.0)
            } else {
                (6.0 * intensity).clamp(0.5, 25.0)
            };
            let mut adj: Map<String, Value> = Map::new();
            adj.insert(K_STRETCH.to_string(), Value::from(round3(stretch_val)));
            let mut adj_args: Map<String, Value> = Map::new();
            adj_args.insert(K_ADJUSTMENTS.to_string(), Value::Object(adj));
            adj_args.insert(
                K_REDUCE_STARS.to_string(),
                Value::from(round3((0.35 * intensity).clamp(0.0, 0.9))),
            );
            adj_args.insert(K_STAR_THRESHOLD.to_string(), Value::from(0.65));
            steps.push(make_step(TOOL_DEVELOP_ADJUST, Value::Object(adj_args)));
            let mut deconv_opts: Map<String, Value> = Map::new();
            deconv_opts.insert(K_PSF_SIGMA.to_string(), Value::from(1.4));
            deconv_opts.insert(K_ITERATIONS.to_string(), Value::from(6));
            deconv_opts.insert(K_DERINGING.to_string(), Value::from(0.25));
            deconv_opts.insert(K_LUMA_ONLY.to_string(), Value::Bool(true));
            let mut deconv_args: Map<String, Value> = Map::new();
            deconv_args.insert(K_OPTIONS.to_string(), Value::Object(deconv_opts));
            steps.push(make_step(TOOL_ASTRO_DECONVOLVE, Value::Object(deconv_args)));
            let mut wav_args: Map<String, Value> = Map::new();
            wav_args.insert(K_MODE.to_string(), Value::String(V_OKLAB.to_string()));
            wav_args.insert(
                K_GAINS.to_string(),
                Value::Array(vec![
                    Value::from(round3((0.24 * intensity).clamp(0.0, 1.0))),
                    Value::from(round3((0.16 * intensity).clamp(0.0, 1.0))),
                    Value::from(round3((0.08 * intensity).clamp(0.0, 1.0))),
                    Value::from(0.0),
                    Value::from(0.0),
                    Value::from(0.0),
                ]),
            );
            wav_args.insert(
                K_DENOISE.to_string(),
                Value::from(round3((0.15 * intensity).clamp(0.0, 1.0))),
            );
            steps.push(make_step(TOOL_ASTRO_WAVELETS, Value::Object(wav_args)));
            rationale.push(Value::String(RATIONALE_ASTRO_NARROWBAND.to_string()));
        }
        GOAL_ASTRO_PLANETARY => {
            if let Some(offsets) = tel.get_rgb_dispersion() {
                let mut disp_args: Map<String, Value> = Map::new();
                disp_args.insert(K_APPLY.to_string(), Value::Bool(true));
                disp_args.insert(
                    K_OFFSETS.to_string(),
                    Value::Array(
                        offsets
                            .iter()
                            .map(|&v: &f32| Value::from(round3(f64::from(v))))
                            .collect(),
                    ),
                );
                steps.push(make_step(
                    TOOL_ASTRO_RGB_DISPERSION,
                    Value::Object(disp_args),
                ));
            }
            let mut deconv_opts: Map<String, Value> = Map::new();
            deconv_opts.insert(K_PSF_SIGMA.to_string(), Value::from(1.2));
            deconv_opts.insert(K_ITERATIONS.to_string(), Value::from(8));
            deconv_opts.insert(K_DERINGING.to_string(), Value::from(0.3));
            deconv_opts.insert(K_LUMA_ONLY.to_string(), Value::Bool(true));
            let mut deconv_args: Map<String, Value> = Map::new();
            deconv_args.insert(K_OPTIONS.to_string(), Value::Object(deconv_opts));
            steps.push(make_step(TOOL_ASTRO_DECONVOLVE, Value::Object(deconv_args)));
            let mut wav_args: Map<String, Value> = Map::new();
            wav_args.insert(K_MODE.to_string(), Value::String(V_OKLAB.to_string()));
            wav_args.insert(
                K_GAINS.to_string(),
                Value::Array(vec![
                    Value::from(round3((0.35 * intensity).clamp(0.0, 1.0))),
                    Value::from(round3((0.25 * intensity).clamp(0.0, 1.0))),
                    Value::from(round3((0.15 * intensity).clamp(0.0, 1.0))),
                    Value::from(round3((0.05 * intensity).clamp(0.0, 1.0))),
                    Value::from(0.0),
                    Value::from(0.0),
                ]),
            );
            wav_args.insert(
                K_DENOISE.to_string(),
                Value::from(round3((0.10 * intensity).clamp(0.0, 1.0))),
            );
            steps.push(make_step(TOOL_ASTRO_WAVELETS, Value::Object(wav_args)));
            let mut adj: Map<String, Value> = Map::new();
            adj.insert(
                K_CONTRAST.to_string(),
                Value::from(round3((0.18 * intensity).clamp(0.0, 1.0))),
            );
            adj.insert(
                K_VIBRANCE.to_string(),
                Value::from(round3((0.15 * intensity).clamp(0.0, 1.0))),
            );
            let mut adj_args: Map<String, Value> = Map::new();
            adj_args.insert(K_ADJUSTMENTS.to_string(), Value::Object(adj));
            steps.push(make_step(TOOL_DEVELOP_ADJUST, Value::Object(adj_args)));
            rationale.push(Value::String(RATIONALE_ASTRO_PLANETARY.to_string()));
        }
        GOAL_PRODUCT => {
            let mut adj_args: Map<String, Value> = Map::new();
            adj_args.insert(K_AUTO_LEVELS.to_string(), Value::Bool(true));
            steps.push(make_step(TOOL_DEVELOP_ADJUST, Value::Object(adj_args)));
            steps.push(make_usm_step(1.2, (0.9 * intensity).clamp(0.2, 2.5), 0.015));
            rationale.push(Value::String(RATIONALE_PRODUCT_CLEAN.to_string()));
        }
        GOAL_PRODUCT_WHITE_BG => {
            let mut adj: Map<String, Value> = Map::new();
            adj.insert(
                K_WHITES.to_string(),
                Value::from(round3((0.25 * intensity).clamp(0.0, 1.0))),
            );
            adj.insert(
                K_HIGHLIGHTS.to_string(),
                Value::from(round3((0.12 * intensity).clamp(0.0, 1.0))),
            );
            adj.insert(
                K_CONTRAST.to_string(),
                Value::from(round3((0.15 * intensity).clamp(0.0, 1.0))),
            );
            adj.insert(
                K_CLARITY.to_string(),
                Value::from(round3((0.18 * intensity).clamp(0.0, 1.0))),
            );
            let mut adj_args: Map<String, Value> = Map::new();
            adj_args.insert(K_AUTO_LEVELS.to_string(), Value::Bool(true));
            adj_args.insert(K_ADJUSTMENTS.to_string(), Value::Object(adj));
            steps.push(make_step(TOOL_DEVELOP_ADJUST, Value::Object(adj_args)));
            steps.push(make_guided_denoise_step(
                (0.15 * intensity).clamp(0.05, 0.7),
                (0.30 * intensity).clamp(0.05, 0.8),
                0.85,
                1,
            ));
            steps.push(make_usm_step(1.2, (1.0 * intensity).clamp(0.2, 2.5), 0.015));
            rationale.push(Value::String(RATIONALE_PRODUCT_WHITE_BG.to_string()));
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
            plan_video_grade_recipe(
                &VideoRecipeSpec {
                    clip_id: tel.get_first_clip_id().unwrap_or(1),
                    aspect: target_aspect.unwrap_or(V_9X16),
                    tone_map: V_FILMIC,
                    intensity,
                    with_grain: false,
                    with_fades: false,
                },
                steps,
                rationale,
            );
        }
        GOAL_VIDEO_CINEMA_GRADE => {
            plan_video_grade_recipe(
                &VideoRecipeSpec {
                    clip_id: tel.get_first_clip_id().unwrap_or(1),
                    aspect: target_aspect.unwrap_or(V_239),
                    tone_map: V_ACES,
                    intensity,
                    with_grain: true,
                    with_fades: false,
                },
                steps,
                rationale,
            );
        }
        GOAL_VIDEO_SHORTS_9X16 => {
            plan_video_grade_recipe(
                &VideoRecipeSpec {
                    clip_id: tel.get_first_clip_id().unwrap_or(1),
                    aspect: target_aspect.unwrap_or(V_9X16),
                    tone_map: V_FILMIC,
                    intensity,
                    with_grain: false,
                    with_fades: true,
                },
                steps,
                rationale,
            );
        }
        GOAL_BATCH_WEB_EXPORT => {
            let (web_w, web_h): (u32, u32) =
                capped_aspect_dimensions(tel.get_width(), tel.get_height(), 1920);
            let mut inner: Vec<Value> = Vec::new();
            let mut adj_args: Map<String, Value> = Map::new();
            adj_args.insert(K_AUTO_LEVELS.to_string(), Value::Bool(true));
            inner.push(make_step(TOOL_DEVELOP_ADJUST, Value::Object(adj_args)));
            let mut res_args: Map<String, Value> = Map::new();
            res_args.insert(K_WIDTH.to_string(), Value::from(web_w));
            res_args.insert(K_HEIGHT.to_string(), Value::from(web_h));
            res_args.insert(K_FILTER.to_string(), Value::String(V_LANCZOS3.to_string()));
            inner.push(make_step(TOOL_TRANSFORM_RESIZE, Value::Object(res_args)));
            inner.push(make_usm_step(0.8, (0.65 * intensity).clamp(0.1, 2.0), 0.01));
            if let Some(inputs_val) = args.get(K_INPUTS)
                && let Some(out_dir) = opt_str(args, K_OUTPUT_DIR)
            {
                let mut batch_args: Map<String, Value> = Map::new();
                batch_args.insert(K_INPUTS.to_string(), inputs_val.clone());
                batch_args.insert(K_OUTPUT_DIR.to_string(), Value::String(out_dir.to_string()));
                batch_args.insert(
                    K_EXPORT_FORMAT.to_string(),
                    Value::String(V_JPEG.to_string()),
                );
                batch_args.insert(K_EXPORT_OPTIONS.to_string(), web_export_options_json());
                batch_args.insert(KEY_STEPS.to_string(), Value::Array(inner));
                steps.push(make_step(TOOL_BATCH_RUN, Value::Object(batch_args)));
            } else {
                steps.extend(inner);
            }
            rationale.push(Value::String(RATIONALE_BATCH_WEB_EXPORT.to_string()));
        }
        GOAL_PRINT_SOFT_PROOF => {
            let mut adj: Map<String, Value> = Map::new();
            adj.insert(
                K_BLACKS.to_string(),
                Value::from(round3((0.08 * intensity).clamp(0.0, 0.5))),
            );
            adj.insert(
                K_HIGHLIGHTS.to_string(),
                Value::from(round3((-0.18 * intensity).clamp(-0.8, 0.0))),
            );
            adj.insert(
                K_CONTRAST.to_string(),
                Value::from(round3((0.12 * intensity).clamp(0.0, 0.8))),
            );
            let mut adj_args: Map<String, Value> = Map::new();
            adj_args.insert(K_ADJUSTMENTS.to_string(), Value::Object(adj));
            steps.push(make_step(TOOL_DEVELOP_ADJUST, Value::Object(adj_args)));
            let mut hsl: Map<String, Value> = Map::new();
            let sat_trim: f64 = round3((-0.05 * intensity).clamp(-0.3, 0.0));
            hsl.insert(
                K_SATURATION.to_string(),
                Value::Array(vec![Value::from(sat_trim); 8]),
            );
            let mut grade: Map<String, Value> = Map::new();
            grade.insert(K_TONE_MAP.to_string(), Value::String(V_FILMIC.to_string()));
            grade.insert(K_HSL.to_string(), Value::Object(hsl));
            let mut grade_args: Map<String, Value> = Map::new();
            grade_args.insert(K_GRADE.to_string(), Value::Object(grade));
            steps.push(make_step(
                TOOL_DEVELOP_COLOR_GRADE,
                Value::Object(grade_args),
            ));
            steps.push(make_usm_step(1.8, (0.9 * intensity).clamp(0.15, 2.5), 0.01));
            rationale.push(Value::String(RATIONALE_PRINT_SOFT_PROOF.to_string()));
        }
        GOAL_FOCUS_MACRO_STACK => {
            if tel.get_layer_count() >= 2 {
                let mut fs_args: Map<String, Value> = Map::new();
                fs_args.insert(K_RADIUS.to_string(), Value::from(3));
                steps.push(make_step(TOOL_DEVELOP_FOCUS_STACK, Value::Object(fs_args)));
                rationale.push(Value::String(RATIONALE_FOCUS_MACRO_STACK.to_string()));
            } else {
                rationale.push(Value::String(RATIONALE_FOCUS_MACRO_SINGLE.to_string()));
            }
            steps.push(make_guided_denoise_step(
                (0.18 * intensity).clamp(0.05, 0.7),
                (0.30 * intensity).clamp(0.05, 0.8),
                0.85,
                1,
            ));
            let mut hp_args: Map<String, Value> = Map::new();
            hp_args.insert(K_MODE.to_string(), Value::String(V_HIGH_PASS.to_string()));
            hp_args.insert(K_RADIUS.to_string(), Value::from(1.5));
            hp_args.insert(
                K_AMOUNT.to_string(),
                Value::from(round3((0.7 * intensity).clamp(0.1, 2.5))),
            );
            steps.push(make_step(TOOL_DEVELOP_SHARPEN, Value::Object(hp_args)));
            let mut adj: Map<String, Value> = Map::new();
            adj.insert(
                K_CLARITY.to_string(),
                Value::from(round3((0.20 * intensity).clamp(0.0, 1.0))),
            );
            adj.insert(
                K_VIBRANCE.to_string(),
                Value::from(round3((0.12 * intensity).clamp(0.0, 1.0))),
            );
            let mut adj_args: Map<String, Value> = Map::new();
            adj_args.insert(K_ADJUSTMENTS.to_string(), Value::Object(adj));
            steps.push(make_step(TOOL_DEVELOP_ADJUST, Value::Object(adj_args)));
        }
        GOAL_SOCIAL_THUMBNAILS => {
            let exp_lift: f64 = if median_luma < 0.45 {
                ((0.50 - median_luma) * 1.5 * intensity).clamp(0.05, 1.8)
            } else {
                0.0
            };
            let mut adj: Map<String, Value> = Map::new();
            adj.insert(K_EXPOSURE.to_string(), Value::from(round3(exp_lift)));
            adj.insert(
                K_CONTRAST.to_string(),
                Value::from(round3((0.28 * intensity).clamp(0.05, 1.0))),
            );
            adj.insert(
                K_CLARITY.to_string(),
                Value::from(round3((0.30 * intensity).clamp(0.05, 1.0))),
            );
            adj.insert(
                K_VIBRANCE.to_string(),
                Value::from(round3((0.32 * intensity).clamp(0.05, 1.0))),
            );
            let mut adj_args: Map<String, Value> = Map::new();
            adj_args.insert(K_ADJUSTMENTS.to_string(), Value::Object(adj));
            steps.push(make_step(TOOL_DEVELOP_ADJUST, Value::Object(adj_args)));
            steps.push(make_usm_step(1.2, (1.15 * intensity).clamp(0.2, 2.8), 0.01));
            let (tw, th): (u32, u32) = social_thumbnail_dimensions(
                tel.get_width(),
                tel.get_height(),
                target_aspect.unwrap_or(V_16X9),
            );
            let mut res_args: Map<String, Value> = Map::new();
            res_args.insert(K_WIDTH.to_string(), Value::from(tw));
            res_args.insert(K_HEIGHT.to_string(), Value::from(th));
            res_args.insert(K_FILTER.to_string(), Value::String(V_LANCZOS3.to_string()));
            steps.push(make_step(TOOL_TRANSFORM_RESIZE, Value::Object(res_args)));
            rationale.push(Value::String(RATIONALE_SOCIAL_THUMBNAILS.to_string()));
        }
        GOAL_FILM_PORTRA_PORTRAIT => {
            plan_film_portra_portrait(intensity, median_luma, clipped_hi, steps, rationale);
        }
        GOAL_ASTRO_SHO_NARROWBAND => {
            plan_astro_sho_narrowband(intensity, tel.get_layer_count(), steps, rationale);
        }
        GOAL_VIDEO_AUTO_JUMPCUT => {
            plan_video_auto_jumpcut(intensity, tel, steps, rationale);
        }
        GOAL_VIDEO_GRID_2X2 => {
            plan_video_grid_2x2(intensity, tel, steps, rationale);
        }
        GOAL_RAW_TO_DNG_ARCHIVE => {
            plan_raw_to_dng_archive(
                intensity,
                median_luma,
                clipped_hi,
                args.get(K_EXPORT_PATH).is_some(),
                steps,
                rationale,
            );
        }
        GOAL_PORTRAIT_PRO_RETOUCH => {
            plan_portrait_pro_retouch(intensity, steps, rationale);
        }
        GOAL_ASTRO_DEEP_SKY_MASTER => {
            plan_astro_deep_sky_master(intensity, steps, rationale);
        }
        GOAL_VIDEO_CHROMA_MASTER => {
            plan_video_chroma_master(intensity, tel, steps, rationale);
        }
        GOAL_VIDEO_BEAT_SYNC_REEL => {
            plan_video_beat_sync_reel(intensity, target_aspect, tel, steps, rationale);
        }
        GOAL_PRINT_CMYK_PACKAGE => {
            plan_print_cmyk_package(intensity, steps, rationale);
        }
        GOAL_CINEMA_LUT_AUTHORING => {
            plan_cinema_lut_authoring(intensity, steps, rationale);
        }
        _ => return Err(format!("{ERR_UNKNOWN_GOAL}: {goal}")),
    }
    Ok(())
}

/// Emits fused portrait shaping, Portra 400 emulation and subtle Orton highlight glow steps.
///
/// # Arguments
/// - `f64` - Intensity multiplier.
/// - `f64` - Median luminance from live telemetry.
/// - `u64` - Clipped highlight count.
/// - `&mut Vec<Value>` - Output step list.
/// - `&mut Vec<Value>` - Output rationale list.
fn plan_film_portra_portrait(
    intensity: f64,
    median_luma: f64,
    clipped_hi: u64,
    steps: &mut Vec<Value>,
    rationale: &mut Vec<Value>,
) {
    let exp_lift: f64 = if median_luma < 0.42 {
        ((0.45 - median_luma) * 1.8 * intensity).clamp(0.08, 1.8)
    } else if median_luma > 0.72 {
        (-((median_luma - 0.65) * 1.4 * intensity)).clamp(-1.2, -0.05)
    } else {
        0.06 * intensity
    };
    let hi_rec: f64 = if clipped_hi > 0 {
        (-0.35 * intensity).clamp(-1.0, 0.0)
    } else {
        (-0.14 * intensity).clamp(-0.6, 0.0)
    };
    let mut adj: Map<String, Value> = Map::new();
    adj.insert(K_EXPOSURE.to_string(), Value::from(round3(exp_lift)));
    adj.insert(K_HIGHLIGHTS.to_string(), Value::from(round3(hi_rec)));
    adj.insert(
        K_SHADOWS.to_string(),
        Value::from(round3((0.18 * intensity).clamp(0.0, 1.0))),
    );
    adj.insert(
        K_CLARITY.to_string(),
        Value::from(round3((0.08 * intensity).clamp(0.0, 0.5))),
    );
    let mut grade: Map<String, Value> = Map::new();
    grade.insert(K_TONE_MAP.to_string(), Value::String(V_FILMIC.to_string()));
    let mut fused_args: Map<String, Value> = Map::new();
    fused_args.insert(K_ADJUSTMENTS.to_string(), Value::Object(adj));
    fused_args.insert(K_GRADE.to_string(), Value::Object(grade));
    steps.push(make_step(
        TOOL_DEVELOP_FUSED_GRADE,
        Value::Object(fused_args),
    ));
    let mut film_args: Map<String, Value> = Map::new();
    film_args.insert(
        K_STOCK_PLAN.to_string(),
        Value::String(V_PORTRA_400_PLAN.to_string()),
    );
    film_args.insert(
        K_STRENGTH.to_string(),
        Value::from(round3((0.75 * intensity).clamp(0.1, 1.0))),
    );
    steps.push(make_step(
        TOOL_DEVELOP_FILM_EMULATION,
        Value::Object(film_args),
    ));
    let mut orton_args: Map<String, Value> = Map::new();
    orton_args.insert(K_RADIUS.to_string(), Value::from(10));
    orton_args.insert(
        K_STRENGTH.to_string(),
        Value::from(round3((0.18 * intensity).clamp(0.05, 0.45))),
    );
    orton_args.insert(K_CONTRAST.to_string(), Value::from(0.65));
    steps.push(make_step(
        TOOL_DEVELOP_ORTON_GLOW,
        Value::Object(orton_args),
    ));
    rationale.push(Value::String(RATIONALE_FILM_PORTRA_PORTRAIT.to_string()));
}

/// Emits narrowband SHO/HOO channel blending, adaptive Auto-STF stretch and SCNR green neutralization steps.
///
/// # Arguments
/// - `f64` - Intensity multiplier.
/// - `usize` - Number of layers in the active photo document.
/// - `&mut Vec<Value>` - Output step list.
/// - `&mut Vec<Value>` - Output rationale list.
fn plan_astro_sho_narrowband(
    intensity: f64,
    layer_count: usize,
    steps: &mut Vec<Value>,
    rationale: &mut Vec<Value>,
) {
    let mut nb_opts: Map<String, Value> = Map::new();
    let mut nb_args: Map<String, Value> = Map::new();
    if layer_count == 2 {
        nb_opts.insert(
            K_PALETTE_PLAN.to_string(),
            Value::String(V_HOO_BICOLOR_PLAN.to_string()),
        );
        nb_args.insert(K_OIII_LAYER_IDX_PLAN.to_string(), Value::from(1));
    } else {
        nb_opts.insert(
            K_PALETTE_PLAN.to_string(),
            Value::String(V_SHO_HUBBLE_PLAN.to_string()),
        );
        let oiii_idx: usize = if layer_count >= 3 { 1 } else { 0 };
        let sii_idx: usize = if layer_count >= 3 { 2 } else { 0 };
        nb_args.insert(K_OIII_LAYER_IDX_PLAN.to_string(), Value::from(oiii_idx));
        nb_args.insert(K_SII_LAYER_IDX_PLAN.to_string(), Value::from(sii_idx));
    }
    nb_opts.insert(K_HA_WEIGHT_PLAN.to_string(), Value::from(1.0));
    nb_opts.insert(K_OIII_WEIGHT_PLAN.to_string(), Value::from(1.15));
    nb_opts.insert(K_SII_WEIGHT_PLAN.to_string(), Value::from(1.05));
    nb_opts.insert(K_CONTINUUM_SCALE_PLAN.to_string(), Value::from(1.0));
    nb_opts.insert(
        K_SCNR_AMOUNT_PLAN.to_string(),
        Value::from(round3((0.45 * intensity).clamp(0.0, 1.0))),
    );
    nb_opts.insert(K_PRESERVE_STAR_COLOR_PLAN.to_string(), Value::Bool(false));
    nb_args.insert(K_OPTIONS.to_string(), Value::Object(nb_opts));
    steps.push(make_step(
        TOOL_ASTRO_BLEND_NARROWBAND,
        Value::Object(nb_args),
    ));
    let mut stf_opts: Map<String, Value> = Map::new();
    stf_opts.insert(K_TARGET_BG_PLAN.to_string(), Value::from(0.25));
    stf_opts.insert(K_SHADOWS_CLIP_PLAN.to_string(), Value::from(-2.8));
    stf_opts.insert(K_LINKED_PLAN.to_string(), Value::Bool(false));
    let mut stf_args: Map<String, Value> = Map::new();
    stf_args.insert(K_OPTIONS.to_string(), Value::Object(stf_opts));
    steps.push(make_step(TOOL_ASTRO_AUTO_STF, Value::Object(stf_args)));
    let mut scnr_args: Map<String, Value> = Map::new();
    scnr_args.insert(
        K_CHANNEL_PLAN.to_string(),
        Value::String(V_GREEN_PLAN.to_string()),
    );
    scnr_args.insert(
        K_METHOD.to_string(),
        Value::String(V_AVERAGE_NEUTRAL_PLAN.to_string()),
    );
    scnr_args.insert(
        K_AMOUNT.to_string(),
        Value::from(round3((0.40 * intensity).clamp(0.0, 1.0))),
    );
    steps.push(make_step(TOOL_ASTRO_SCNR, Value::Object(scnr_args)));
    rationale.push(Value::String(RATIONALE_ASTRO_SHO_NARROWBAND.to_string()));
}

/// Emits scene-cut analysis, atomic multi-timestamp clip splitting and clean editorial grading steps.
///
/// # Arguments
/// - `f64` - Intensity multiplier.
/// - `&PlannerTelemetry` - Live timeline telemetry.
/// - `&mut Vec<Value>` - Output step list.
/// - `&mut Vec<Value>` - Output rationale list.
fn plan_video_auto_jumpcut(
    intensity: f64,
    tel: &PlannerTelemetry,
    steps: &mut Vec<Value>,
    rationale: &mut Vec<Value>,
) {
    let mut cut_args: Map<String, Value> = Map::new();
    cut_args.insert(K_SAMPLE_FPS_PLAN.to_string(), Value::from(4.0));
    cut_args.insert(
        K_THRESHOLD.to_string(),
        Value::from(round3((0.35 / intensity.max(0.5)).clamp(0.15, 0.7))),
    );
    steps.push(make_step(
        TOOL_VIDEO_DETECT_SCENE_CUTS,
        Value::Object(cut_args),
    ));
    let clip_id: u64 = tel.get_first_clip_id().unwrap_or(1);
    let ts_vals: Vec<Value> = match tel.get_first_clip_span() {
        Some((start_s, end_s)) if end_s - start_s > 0.05 => {
            let dur: f64 = end_s - start_s;
            vec![
                Value::from(round3(start_s + dur / 3.0)),
                Value::from(round3(start_s + (2.0 * dur) / 3.0)),
            ]
        }
        _ => vec![Value::from(1.0), Value::from(2.0)],
    };
    let mut split_args: Map<String, Value> = Map::new();
    split_args.insert(K_CLIP_ID.to_string(), Value::from(clip_id));
    split_args.insert(K_TIMESTAMPS_PLAN.to_string(), Value::Array(ts_vals));
    steps.push(make_step(
        TOOL_VIDEO_SPLIT_AT_TIMESTAMPS,
        Value::Object(split_args),
    ));
    let mut cg: Map<String, Value> = Map::new();
    cg.insert(K_TONE_MAP.to_string(), Value::String(V_ACES.to_string()));
    let mut vgrade: Map<String, Value> = Map::new();
    vgrade.insert(K_COLOR_GRADE.to_string(), Value::Object(cg));
    let mut grade_args: Map<String, Value> = Map::new();
    grade_args.insert(K_CLIP_ID.to_string(), Value::from(clip_id));
    grade_args.insert(K_GRADE.to_string(), Value::Object(vgrade));
    steps.push(make_step(
        TOOL_VIDEO_SET_CLIP_GRADE,
        Value::Object(grade_args),
    ));
    rationale.push(Value::String(RATIONALE_VIDEO_AUTO_JUMPCUT.to_string()));
}

/// Emits atomic 2x2 split-screen grid layout positioning and balanced primary-feed grading steps.
///
/// # Arguments
/// - `f64` - Intensity multiplier.
/// - `&PlannerTelemetry` - Live timeline telemetry.
/// - `&mut Vec<Value>` - Output step list.
/// - `&mut Vec<Value>` - Output rationale list.
fn plan_video_grid_2x2(
    intensity: f64,
    tel: &PlannerTelemetry,
    steps: &mut Vec<Value>,
    rationale: &mut Vec<Value>,
) {
    let ids: Vec<u64> = if tel.get_clip_ids().is_empty() {
        vec![1, 2, 3, 4]
    } else {
        tel.get_clip_ids().iter().copied().take(4).collect()
    };
    let primary_id: u64 = ids[0];
    let id_vals: Vec<Value> = ids.into_iter().map(Value::from).collect();
    let mut layout_args: Map<String, Value> = Map::new();
    layout_args.insert(K_CLIP_IDS_PLAN.to_string(), Value::Array(id_vals));
    layout_args.insert(
        K_LAYOUT_PLAN.to_string(),
        Value::String(V_GRID_2X2_PLAN.to_string()),
    );
    steps.push(make_step(
        TOOL_VIDEO_APPLY_LAYOUT_PRESET,
        Value::Object(layout_args),
    ));
    let mut adj: Map<String, Value> = Map::new();
    adj.insert(
        K_CONTRAST.to_string(),
        Value::from(round3((0.12 * intensity).clamp(0.0, 0.8))),
    );
    let mut cg: Map<String, Value> = Map::new();
    cg.insert(K_TONE_MAP.to_string(), Value::String(V_ACES.to_string()));
    let mut vgrade: Map<String, Value> = Map::new();
    vgrade.insert(K_ADJUSTMENTS.to_string(), Value::Object(adj));
    vgrade.insert(K_COLOR_GRADE.to_string(), Value::Object(cg));
    let mut grade_args: Map<String, Value> = Map::new();
    grade_args.insert(K_CLIP_ID.to_string(), Value::from(primary_id));
    grade_args.insert(K_GRADE.to_string(), Value::Object(vgrade));
    steps.push(make_step(
        TOOL_VIDEO_SET_CLIP_GRADE,
        Value::Object(grade_args),
    ));
    rationale.push(Value::String(RATIONALE_VIDEO_GRID_2X2.to_string()));
}

/// Emits neutral auto white balance, scene-linear fused highlight preservation and archival checkpoint/DNG steps.
///
/// # Arguments
/// - `f64` - Intensity multiplier.
/// - `f64` - Median luminance from live telemetry.
/// - `u64` - Clipped highlight count.
/// - `bool` - Whether an explicit `export_path` DNG step will be appended by the caller.
/// - `&mut Vec<Value>` - Output step list.
/// - `&mut Vec<Value>` - Output rationale list.
fn plan_raw_to_dng_archive(
    intensity: f64,
    median_luma: f64,
    clipped_hi: u64,
    has_export_path: bool,
    steps: &mut Vec<Value>,
    rationale: &mut Vec<Value>,
) {
    let mut wb_args: Map<String, Value> = Map::new();
    wb_args.insert(K_APPLY.to_string(), Value::Bool(true));
    wb_args.insert(K_PERCENTILE_PLAN.to_string(), Value::from(0.05));
    steps.push(make_step(TOOL_DEVELOP_AUTO_WB, Value::Object(wb_args)));
    let exp_adj: f64 = if median_luma < 0.25 {
        ((0.30 - median_luma) * 1.2 * intensity).clamp(0.05, 1.0)
    } else {
        0.0
    };
    let hi_rec: f64 = if clipped_hi > 0 {
        (-0.30 * intensity).clamp(-0.8, 0.0)
    } else {
        (-0.08 * intensity).clamp(-0.3, 0.0)
    };
    let mut adj: Map<String, Value> = Map::new();
    adj.insert(K_EXPOSURE.to_string(), Value::from(round3(exp_adj)));
    adj.insert(K_HIGHLIGHTS.to_string(), Value::from(round3(hi_rec)));
    adj.insert(
        K_SHADOWS.to_string(),
        Value::from(round3((0.12 * intensity).clamp(0.0, 0.6))),
    );
    let mut grade: Map<String, Value> = Map::new();
    grade.insert(
        K_TONE_MAP.to_string(),
        Value::String(V_NONE_PLAN.to_string()),
    );
    let mut fused_args: Map<String, Value> = Map::new();
    fused_args.insert(K_ADJUSTMENTS.to_string(), Value::Object(adj));
    fused_args.insert(K_GRADE.to_string(), Value::Object(grade));
    steps.push(make_step(
        TOOL_DEVELOP_FUSED_GRADE,
        Value::Object(fused_args),
    ));
    if !has_export_path {
        let mut cp_args: Map<String, Value> = Map::new();
        cp_args.insert(
            K_NAME.to_string(),
            Value::String(V_DNG_ARCHIVE_CP.to_string()),
        );
        cp_args.insert(K_OVERWRITE.to_string(), Value::Bool(true));
        steps.push(make_step(TOOL_CHECKPOINT_SAVE, Value::Object(cp_args)));
    }
    rationale.push(Value::String(RATIONALE_RAW_TO_DNG_ARCHIVE.to_string()));
}

/// Emits baseline telemetry-driven portrait exposure, highlight recovery and guided skin denoise steps.
///
/// # Arguments
/// - `f64` - Intensity multiplier.
/// - `f64` - Median luminance from session scopes.
/// - `u64` - Clipped highlight pixel count.
/// - `&mut Vec<Value>` - Output step list.
/// - `&mut Vec<Value>` - Output rationale list.
fn plan_portrait_base(
    intensity: f64,
    median_luma: f64,
    clipped_hi: u64,
    steps: &mut Vec<Value>,
    rationale: &mut Vec<Value>,
) {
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
    steps.push(make_guided_denoise_step(
        (0.25 * intensity).clamp(0.05, 0.8),
        (0.35 * intensity).clamp(0.05, 0.9),
        0.75,
        2,
    ));
    rationale.push(Value::String(RATIONALE_PORTRAIT_DENOISE.to_string()));
}

/// Emits baseline landscape contrast, clarity, dehaze, vibrance and USM steps.
///
/// # Arguments
/// - `f64` - Intensity multiplier.
/// - `f64` - Median luminance.
/// - `f64` - Dynamic range in EV.
/// - `f64` - Mean chroma.
/// - `&mut Vec<Value>` - Output step list.
/// - `&mut Vec<Value>` - Output rationale list.
fn plan_landscape_base(
    intensity: f64,
    median_luma: f64,
    dr_ev: f64,
    mean_chroma: f64,
    steps: &mut Vec<Value>,
    rationale: &mut Vec<Value>,
) {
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
    steps.push(make_usm_step(1.5, (0.75 * intensity).clamp(0.1, 2.5), 0.01));
    rationale.push(Value::String(format!(
        "Dynamic range {dr_ev:.1} EV and chroma {mean_chroma:.2} -> clarity/dehaze, vibrance {vib_boost:.2} and USM"
    )));
}

/// Emits baseline astrophotography background extraction, asinh stretch and OKLab wavelets steps.
///
/// # Arguments
/// - `f64` - Intensity multiplier.
/// - `f64` - Sky median luminance.
/// - `&mut Vec<Value>` - Output step list.
/// - `&mut Vec<Value>` - Output rationale list.
fn plan_astro_stretch_base(
    intensity: f64,
    median_luma: f64,
    steps: &mut Vec<Value>,
    rationale: &mut Vec<Value>,
) {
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

/// Emits video reframing and `VideoPsGrade` steps for social, shorts and cinema video recipes.
///
/// # Arguments
/// - `&VideoRecipeSpec<'_>` - Deterministic video reframing and grading parameters.
/// - `&mut Vec<Value>` - Output step list.
/// - `&mut Vec<Value>` - Output rationale list.
fn plan_video_grade_recipe(
    spec: &VideoRecipeSpec<'_>,
    steps: &mut Vec<Value>,
    rationale: &mut Vec<Value>,
) {
    let clip_id: u64 = spec.get_clip_id();
    let aspect: &str = spec.get_aspect();
    let tone_map: &str = spec.get_tone_map();
    let intensity: f64 = spec.get_intensity();
    let mut props_args: Map<String, Value> = Map::new();
    props_args.insert(K_CLIP_ID.to_string(), Value::from(clip_id));
    props_args.insert(K_ASPECT.to_string(), Value::String(aspect.to_string()));
    if spec.get_with_fades() {
        let mut fade: Map<String, Value> = Map::new();
        fade.insert(K_KIND.to_string(), Value::String(V_FADE_BLACK.to_string()));
        fade.insert(K_DURATION_SEC.to_string(), Value::from(0.25));
        props_args.insert(K_TRANSITION_IN.to_string(), Value::Object(fade.clone()));
        props_args.insert(K_TRANSITION_OUT.to_string(), Value::Object(fade));
    }
    steps.push(make_step(
        TOOL_VIDEO_SET_CLIP_PROPS,
        Value::Object(props_args),
    ));
    let mut cg: Map<String, Value> = Map::new();
    cg.insert(K_TONE_MAP.to_string(), Value::String(tone_map.to_string()));
    if spec.get_with_grain() {
        let mut grain: Map<String, Value> = Map::new();
        grain.insert(
            K_AMOUNT.to_string(),
            Value::from(round3((0.08 * intensity).clamp(0.0, 0.5))),
        );
        grain.insert(K_SIZE.to_string(), Value::from(1.2));
        grain.insert(K_ROUGHNESS.to_string(), Value::from(0.5));
        grain.insert(K_SEED.to_string(), Value::from(42));
        cg.insert(K_GRAIN.to_string(), Value::Object(grain));
    }
    let mut adj: Map<String, Value> = Map::new();
    adj.insert(
        K_CONTRAST.to_string(),
        Value::from(round3((0.18 * intensity).clamp(0.0, 1.0))),
    );
    adj.insert(
        K_VIBRANCE.to_string(),
        Value::from(round3((0.16 * intensity).clamp(0.0, 1.0))),
    );
    let mut usm: Map<String, Value> = Map::new();
    usm.insert(
        K_AMOUNT.to_string(),
        Value::from(round3((0.45 * intensity).clamp(0.0, 2.0))),
    );
    usm.insert(K_RADIUS.to_string(), Value::from(1));
    usm.insert(K_THRESHOLD.to_string(), Value::from(0.015));
    let mut vgrade: Map<String, Value> = Map::new();
    vgrade.insert(K_ADJUSTMENTS.to_string(), Value::Object(adj));
    vgrade.insert(K_COLOR_GRADE.to_string(), Value::Object(cg));
    vgrade.insert(
        K_TEMPORAL_DENOISE.to_string(),
        Value::from(round3((0.2 * intensity).clamp(0.0, 1.0))),
    );
    vgrade.insert(K_UNSHARP.to_string(), Value::Object(usm));
    let mut grade_args: Map<String, Value> = Map::new();
    grade_args.insert(K_CLIP_ID.to_string(), Value::from(clip_id));
    grade_args.insert(K_GRADE.to_string(), Value::Object(vgrade));
    steps.push(make_step(
        TOOL_VIDEO_SET_CLIP_GRADE,
        Value::Object(grade_args),
    ));
    rationale.push(Value::String(format!(
        "Reframe clip #{clip_id} to {aspect} aspect and apply {tone_map} VideoPsGrade"
    )));
}

/// Builds a `develop.denoise` guided-filter step JSON object.
///
/// # Arguments
/// - `f64` - Luminance denoise strength.
/// - `f64` - Chrominance denoise strength.
/// - `f64` - Edge detail preservation weight.
/// - `u32` - Guided filter radius.
///
/// # Returns
/// `Value` - Pipeline step JSON object.
fn make_guided_denoise_step(luma: f64, chroma: f64, detail: f64, radius: u32) -> Value {
    let mut prof: Map<String, Value> = Map::new();
    prof.insert(
        K_METHOD.to_string(),
        Value::String(V_GUIDED_FILTER.to_string()),
    );
    prof.insert(K_LUMA_STRENGTH.to_string(), Value::from(round3(luma)));
    prof.insert(K_CHROMA_STRENGTH.to_string(), Value::from(round3(chroma)));
    prof.insert(K_DETAIL_PRESERVE.to_string(), Value::from(detail));
    prof.insert(K_RADIUS.to_string(), Value::from(radius));
    let mut den_args: Map<String, Value> = Map::new();
    den_args.insert(K_PROFILE.to_string(), Value::Object(prof));
    make_step(TOOL_DEVELOP_DENOISE, Value::Object(den_args))
}

/// Builds a `develop.sharpen` unsharp mask step JSON object.
///
/// # Arguments
/// - `f64` - Blur radius in pixels.
/// - `f64` - Sharpening amount.
/// - `f64` - Luminance noise threshold.
///
/// # Returns
/// `Value` - Pipeline step JSON object.
fn make_usm_step(radius: f64, amount: f64, threshold: f64) -> Value {
    let mut sh_args: Map<String, Value> = Map::new();
    sh_args.insert(K_MODE.to_string(), Value::String(V_UNSHARP.to_string()));
    sh_args.insert(K_RADIUS.to_string(), Value::from(radius));
    sh_args.insert(K_AMOUNT.to_string(), Value::from(round3(amount)));
    sh_args.insert(K_THRESHOLD.to_string(), Value::from(threshold));
    make_step(TOOL_DEVELOP_SHARPEN, Value::Object(sh_args))
}

/// Builds canonical 8-bit sRGB web export options JSON (`ExportOptions`).
///
/// # Returns
/// `Value` - Serialized `ExportOptions` JSON object.
fn web_export_options_json() -> Value {
    let mut opts: Map<String, Value> = Map::new();
    opts.insert(K_BIT_DEPTH.to_string(), Value::String(V_BITS8.to_string()));
    opts.insert(K_JPEG_QUALITY.to_string(), Value::from(85));
    opts.insert(K_FLATTEN_ALPHA.to_string(), Value::Bool(true));
    opts.insert(
        K_COLOR_SPACE.to_string(),
        Value::String(K_LINEAR_SRGB.to_string()),
    );
    Value::Object(opts)
}

/// Computes aspect-preserving dimensions capped so the longest side never exceeds `max_dim`.
///
/// # Arguments
/// - `u32` - Source width.
/// - `u32` - Source height.
/// - `u32` - Maximum allowed dimension on the longest axis.
///
/// # Returns
/// `(u32, u32)` - Target `(width, height)`.
fn capped_aspect_dimensions(src_w: u32, src_h: u32, max_dim: u32) -> (u32, u32) {
    let w: u32 = src_w.max(1);
    let h: u32 = src_h.max(1);
    let longest: u32 = w.max(h);
    if longest <= max_dim {
        return (w, h);
    }
    let scale: f64 = f64::from(max_dim) / f64::from(longest);
    (
        ((f64::from(w) * scale).round() as u32).max(1),
        ((f64::from(h) * scale).round() as u32).max(1),
    )
}

/// Computes deterministic social thumbnail dimensions bounded safely by source size and `1280` px.
///
/// # Arguments
/// - `u32` - Source width.
/// - `u32` - Source height.
/// - `&str` - Target aspect ratio string (`"16:9"`, `"1:1"`, `"9:16"`, `"4:3"`, etc.).
///
/// # Returns
/// `(u32, u32)` - Target thumbnail `(width, height)`.
fn social_thumbnail_dimensions(src_w: u32, src_h: u32, aspect: &str) -> (u32, u32) {
    let longest: u32 = src_w.max(src_h).clamp(16, 1280);
    match aspect.to_ascii_lowercase().as_str() {
        V_1X1 => (longest, longest),
        V_9X16 => (
            ((f64::from(longest) * 9.0 / 16.0).round() as u32).max(1),
            longest,
        ),
        V_4X3 => (
            longest,
            ((f64::from(longest) * 3.0 / 4.0).round() as u32).max(1),
        ),
        V_239 => (longest, ((f64::from(longest) / 2.39).round() as u32).max(1)),
        _ => (
            longest,
            ((f64::from(longest) * 9.0 / 16.0).round() as u32).max(1),
        ),
    }
}

/// Collects cached live broadcast scopes telemetry from an open photo or video session for deterministic planning.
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
            width: 1280,
            height: 720,
            layer_count: 2,
            first_clip_id: None,
            clip_ids: Vec::new(),
            first_clip_span: None,
            median_luma: 0.45,
            dynamic_range_ev: 6.0,
            clipped_highlights: 0,
            mean_chroma: 0.2,
            revision: 0,
            rgb_dispersion: None,
        });
    };
    let mut tel: PlannerTelemetry = {
        let entry: &SessionEntry = engine
            .get_sessions()
            .get(target_sid)
            .ok_or_else(|| ERR_NO_SESSION.to_string())?;
        let rev: u64 = entry.get_revision();
        match entry.get_payload() {
            SessionPayload::Photo(doc) => {
                let (dw, dh): (u32, u32) = doc.active_image().dimensions();
                PlannerTelemetry {
                    json: Value::Null,
                    is_video: false,
                    width: dw,
                    height: dh,
                    layer_count: doc.layers().len(),
                    first_clip_id: None,
                    clip_ids: Vec::new(),
                    first_clip_span: None,
                    median_luma: 0.45,
                    dynamic_range_ev: 6.0,
                    clipped_highlights: 0,
                    mean_chroma: 0.2,
                    revision: rev,
                    rgb_dispersion: None,
                }
            }
            SessionPayload::Video(vs) => {
                let proj: &TimelineProject = vs.get_project();
                let all_clips: Vec<&VideoClip> = proj
                    .get_video_tracks()
                    .iter()
                    .flat_map(|t: &VideoTrack| t.get_clips().iter())
                    .collect();
                let first_id: Option<u64> = all_clips.first().map(|c: &&VideoClip| c.get_id());
                let first_span: Option<(f64, f64)> = all_clips
                    .first()
                    .map(|c: &&VideoClip| (c.get_timeline_start_sec(), c.timeline_end_sec()));
                let ids: Vec<u64> = all_clips
                    .iter()
                    .take(4)
                    .map(|c: &&VideoClip| c.get_id())
                    .collect();
                PlannerTelemetry {
                    json: Value::Null,
                    is_video: true,
                    width: proj.get_width(),
                    height: proj.get_height(),
                    layer_count: 0,
                    first_clip_id: first_id,
                    clip_ids: ids,
                    first_clip_span: first_span,
                    median_luma: 0.45,
                    dynamic_range_ev: 6.0,
                    clipped_highlights: 0,
                    mean_chroma: 0.2,
                    revision: rev,
                    rgb_dispersion: None,
                }
            }
        }
    };
    let (_, _, scopes): (String, u64, ImageScopes) =
        get_or_compute_scopes(engine, Some(target_sid), 64, 32, 32, None)?;
    let median_luma: f64 = f64::from(scopes.get_percentiles_luma()[3]);
    let dr_ev: f64 = f64::from(scopes.get_dynamic_range_ev());
    let clipped_hi: u64 = scopes.get_linear_range().get_highlights();
    let clipped_lo: u64 = scopes.get_linear_range().get_shadows();
    let mean_chroma: f64 = f64::from(scopes.get_mean_chroma());
    let mut tmap: Map<String, Value> = Map::new();
    tmap.insert(
        K_KIND.to_string(),
        Value::String(if tel.get_is_video() { K_VIDEO } else { K_PHOTO }.to_string()),
    );
    tmap.insert(K_WIDTH.to_string(), Value::from(tel.get_width()));
    tmap.insert(K_HEIGHT.to_string(), Value::from(tel.get_height()));
    tmap.insert(K_MEDIAN_LUMA.to_string(), Value::from(round3(median_luma)));
    tmap.insert(K_DYNAMIC_RANGE_EV.to_string(), Value::from(round3(dr_ev)));
    tmap.insert(K_CLIPPED_HIGHLIGHTS.to_string(), Value::from(clipped_hi));
    tmap.insert(K_CLIPPED_SHADOWS.to_string(), Value::from(clipped_lo));
    tmap.insert(K_MEAN_CHROMA.to_string(), Value::from(round3(mean_chroma)));
    tel.set_json(Value::Object(tmap))
        .set_median_luma(median_luma)
        .set_dynamic_range_ev(dr_ev)
        .set_clipped_highlights(clipped_hi)
        .set_mean_chroma(mean_chroma);
    Ok(tel)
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

/// Emits edge-preserving frequency separation portrait retouching, uniform skin tones and lens blur bokeh steps.
///
/// # Arguments
/// - `f64` - Intensity multiplier.
/// - `&mut Vec<Value>` - Output step list.
/// - `&mut Vec<Value>` - Output rationale list.
fn plan_portrait_pro_retouch(intensity: f64, steps: &mut Vec<Value>, rationale: &mut Vec<Value>) {
    let mut fs_args: Map<String, Value> = Map::new();
    fs_args.insert(K_RADIUS.to_string(), Value::from(4));
    fs_args.insert(
        K_SMOOTHING_PLAN.to_string(),
        Value::from(round3((0.45 * intensity).clamp(0.1, 0.9))),
    );
    fs_args.insert(K_TEXTURE_PRESERVE_PLAN.to_string(), Value::from(0.85));
    fs_args.insert(K_SKIN_PROTECT_PLAN.to_string(), Value::from(0.8));
    steps.push(make_step(
        TOOL_DEVELOP_FREQUENCY_SEPARATION_RETOUCH,
        Value::Object(fs_args),
    ));
    let mut skin_args: Map<String, Value> = Map::new();
    skin_args.insert(
        K_TARGET_RGB_PLAN.to_string(),
        Value::Array(vec![
            Value::from(0.68),
            Value::from(0.45),
            Value::from(0.35),
        ]),
    );
    skin_args.insert(
        K_HUE_UNIFORMITY_PLAN.to_string(),
        Value::from(round3((0.45 * intensity).clamp(0.05, 0.9))),
    );
    skin_args.insert(
        K_CHROMA_UNIFORMITY_PLAN.to_string(),
        Value::from(round3((0.35 * intensity).clamp(0.05, 0.9))),
    );
    skin_args.insert(
        K_LIGHTNESS_UNIFORMITY_PLAN.to_string(),
        Value::from(round3((0.25 * intensity).clamp(0.05, 0.8))),
    );
    skin_args.insert(K_TOLERANCE.to_string(), Value::from(24.0));
    steps.push(make_step(
        TOOL_DEVELOP_UNIFORM_SKIN_TONES,
        Value::Object(skin_args),
    ));
    let mut bokeh_args: Map<String, Value> = Map::new();
    bokeh_args.insert(K_FOCUS_DEPTH_PLAN.to_string(), Value::from(0.5));
    bokeh_args.insert(K_MAX_RADIUS_PLAN.to_string(), Value::from(4));
    bokeh_args.insert(K_BLADES_PLAN.to_string(), Value::from(6));
    bokeh_args.insert(
        K_SPECULAR_BOOST_PLAN.to_string(),
        Value::from(round3((0.25 * intensity).clamp(0.0, 1.0))),
    );
    steps.push(make_step(
        TOOL_DEVELOP_LENS_BLUR_BOKEH,
        Value::Object(bokeh_args),
    ));
    rationale.push(Value::String(RATIONALE_PORTRAIT_PRO_RETOUCH.to_string()));
}

/// Emits DBE sky subtraction, Wiener PSF deconvolution, HDRMT core compression and star refinement steps.
///
/// # Arguments
/// - `f64` - Intensity multiplier.
/// - `&mut Vec<Value>` - Output step list.
/// - `&mut Vec<Value>` - Output rationale list.
fn plan_astro_deep_sky_master(intensity: f64, steps: &mut Vec<Value>, rationale: &mut Vec<Value>) {
    let mut dbe_opts: Map<String, Value> = Map::new();
    dbe_opts.insert(
        K_MODE.to_string(),
        Value::String(V_SUBTRACTION_PLAN.to_string()),
    );
    dbe_opts.insert(K_GRID_COLS_PLAN.to_string(), Value::from(4));
    dbe_opts.insert(K_GRID_ROWS_PLAN.to_string(), Value::from(4));
    dbe_opts.insert(K_SAMPLE_RADIUS_PLAN.to_string(), Value::from(3));
    let mut dbe_args: Map<String, Value> = Map::new();
    dbe_args.insert(K_OPTIONS.to_string(), Value::Object(dbe_opts));
    steps.push(make_step(
        TOOL_ASTRO_EXTRACT_BACKGROUND_DBE,
        Value::Object(dbe_args),
    ));
    let mut w_opts: Map<String, Value> = Map::new();
    w_opts.insert(K_PSF_SIGMA.to_string(), Value::from(1.3));
    w_opts.insert(K_NOISE_TO_SIGNAL_PLAN.to_string(), Value::from(0.05));
    w_opts.insert(K_LUMA_ONLY.to_string(), Value::Bool(true));
    w_opts.insert(K_CLAMP_NON_NEG_PLAN.to_string(), Value::Bool(true));
    let mut w_args: Map<String, Value> = Map::new();
    w_args.insert(K_OPTIONS.to_string(), Value::Object(w_opts));
    steps.push(make_step(
        TOOL_ASTRO_DECONVOLVE_WIENER_PSF,
        Value::Object(w_args),
    ));
    let mut hdr_opts: Map<String, Value> = Map::new();
    hdr_opts.insert(K_LAYERS.to_string(), Value::from(4));
    hdr_opts.insert(K_ITERATIONS.to_string(), Value::from(1));
    hdr_opts.insert(
        K_AMOUNT.to_string(),
        Value::from(round3((0.55 * intensity).clamp(0.1, 1.0))),
    );
    hdr_opts.insert(K_GAMMA_PLAN.to_string(), Value::from(1.2));
    hdr_opts.insert(K_PRESERVE_HUE_PLAN.to_string(), Value::Bool(true));
    hdr_opts.insert(K_LIGHTNESS_MASK_PLAN.to_string(), Value::Bool(true));
    let mut hdr_args: Map<String, Value> = Map::new();
    hdr_args.insert(K_OPTIONS.to_string(), Value::Object(hdr_opts));
    steps.push(make_step(
        TOOL_ASTRO_HDR_MULTISCALE_TRANSFORM,
        Value::Object(hdr_args),
    ));
    let mut sr_opts: Map<String, Value> = Map::new();
    sr_opts.insert(
        K_AMOUNT.to_string(),
        Value::from(round3((0.4 * intensity).clamp(0.05, 0.9))),
    );
    sr_opts.insert(K_RADIUS.to_string(), Value::from(2));
    sr_opts.insert(K_SIGMA.to_string(), Value::from(4.0));
    sr_opts.insert(K_PRESERVE_NEBULA_PLAN.to_string(), Value::Bool(true));
    let mut sr_args: Map<String, Value> = Map::new();
    sr_args.insert(K_OPTIONS.to_string(), Value::Object(sr_opts));
    steps.push(make_step(
        TOOL_ASTRO_REDUCE_STARS_MORPH,
        Value::Object(sr_args),
    ));
    let mut rep_opts: Map<String, Value> = Map::new();
    rep_opts.insert(K_CLIP_THRESHOLD_PLAN.to_string(), Value::from(0.92));
    rep_opts.insert(
        K_CHROMA_STRENGTH_PLAN.to_string(),
        Value::from(round3((0.65 * intensity).clamp(0.1, 1.0))),
    );
    rep_opts.insert(
        K_ROUNDNESS_STRENGTH_PLAN.to_string(),
        Value::from(round3((0.4 * intensity).clamp(0.0, 1.0))),
    );
    let mut rep_args: Map<String, Value> = Map::new();
    rep_args.insert(K_OPTIONS.to_string(), Value::Object(rep_opts));
    steps.push(make_step(
        TOOL_ASTRO_REPAIR_STAR_CORES,
        Value::Object(rep_args),
    ));
    rationale.push(Value::String(RATIONALE_ASTRO_DEEP_SKY_MASTER.to_string()));
}

/// Emits ChromaKey compositing, SkinBeautyDenoise, LowerThird title preset and project health audit steps.
///
/// # Arguments
/// - `f64` - Intensity multiplier.
/// - `&PlannerTelemetry` - Live video timeline telemetry.
/// - `&mut Vec<Value>` - Output step list.
/// - `&mut Vec<Value>` - Output rationale list.
fn plan_video_chroma_master(
    intensity: f64,
    tel: &PlannerTelemetry,
    steps: &mut Vec<Value>,
    rationale: &mut Vec<Value>,
) {
    let cid: u64 = tel.get_first_clip_id().unwrap_or(1);
    let mut ck_body: Map<String, Value> = Map::new();
    ck_body.insert(
        K_KEY_COLOR_PLAN.to_string(),
        Value::Array(vec![Value::from(0.0), Value::from(1.0), Value::from(0.0)]),
    );
    ck_body.insert(K_TOLERANCE.to_string(), Value::from(0.28));
    ck_body.insert(K_SOFTNESS_PLAN.to_string(), Value::from(0.14));
    ck_body.insert(
        K_SPILL_SUPPRESS_PLAN.to_string(),
        Value::from(round3((0.75 * intensity).clamp(0.1, 1.0))),
    );
    ck_body.insert(K_CHOKE_PX_PLAN.to_string(), Value::from(0.0));
    ck_body.insert(K_FEATHER_PX_PLAN.to_string(), Value::from(1.0));
    let mut ck_wrap: Map<String, Value> = Map::new();
    ck_wrap.insert(K_CHROMA_KEY_PLAN.to_string(), Value::Object(ck_body));
    let mut ck_args: Map<String, Value> = Map::new();
    ck_args.insert(K_CLIP_ID.to_string(), Value::from(cid));
    ck_args.insert(K_EFFECT_PLAN.to_string(), Value::Object(ck_wrap));
    steps.push(make_step(TOOL_VIDEO_ADD_EFFECT, Value::Object(ck_args)));
    let mut sb_body: Map<String, Value> = Map::new();
    sb_body.insert(
        K_STRENGTH.to_string(),
        Value::from(round3((0.4 * intensity).clamp(0.05, 1.0))),
    );
    sb_body.insert(K_SPATIAL_SIGMA_PLAN.to_string(), Value::from(4.0));
    sb_body.insert(K_RANGE_SIGMA_PLAN.to_string(), Value::from(0.08));
    sb_body.insert(K_SKIN_PROTECT_PLAN.to_string(), Value::from(0.85));
    let mut sb_wrap: Map<String, Value> = Map::new();
    sb_wrap.insert(K_SKIN_BEAUTY_PLAN.to_string(), Value::Object(sb_body));
    let mut sb_args: Map<String, Value> = Map::new();
    sb_args.insert(K_CLIP_ID.to_string(), Value::from(cid));
    sb_args.insert(K_EFFECT_PLAN.to_string(), Value::Object(sb_wrap));
    steps.push(make_step(TOOL_VIDEO_ADD_EFFECT, Value::Object(sb_args)));
    let mut title_args: Map<String, Value> = Map::new();
    title_args.insert(
        K_PRESET_PLAN.to_string(),
        Value::String(V_LOWER_THIRD_PLAN.to_string()),
    );
    title_args.insert(
        K_TITLE_PLAN.to_string(),
        Value::String(V_TITLE_CHROMA.to_string()),
    );
    title_args.insert(
        K_SUBTITLE_PLAN.to_string(),
        Value::String(V_SUBTITLE_CHROMA.to_string()),
    );
    title_args.insert(K_START_SEC.to_string(), Value::from(0.25));
    title_args.insert(K_DURATION_SEC.to_string(), Value::from(1.5));
    steps.push(make_step(
        TOOL_VIDEO_ADD_TITLE_PRESET,
        Value::Object(title_args),
    ));
    steps.push(make_step(
        TOOL_VIDEO_AUDIT_HEALTH,
        Value::Object(Map::new()),
    ));
    rationale.push(Value::String(RATIONALE_VIDEO_CHROMA_MASTER.to_string()));
}

/// Emits vertical reel reframing, anamorphic highlight streaks, hero title card and health audit steps.
///
/// # Arguments
/// - `f64` - Intensity multiplier.
/// - `Option<&str>` - Optional target aspect ratio override.
/// - `&PlannerTelemetry` - Live video timeline telemetry.
/// - `&mut Vec<Value>` - Output step list.
/// - `&mut Vec<Value>` - Output rationale list.
fn plan_video_beat_sync_reel(
    intensity: f64,
    target_aspect: Option<&str>,
    tel: &PlannerTelemetry,
    steps: &mut Vec<Value>,
    rationale: &mut Vec<Value>,
) {
    let cid: u64 = tel.get_first_clip_id().unwrap_or(1);
    let mut prop_args: Map<String, Value> = Map::new();
    prop_args.insert(K_CLIP_ID.to_string(), Value::from(cid));
    prop_args.insert(
        K_ASPECT.to_string(),
        Value::String(target_aspect.unwrap_or(V_9X16).to_string()),
    );
    steps.push(make_step(
        TOOL_VIDEO_SET_CLIP_PROPS,
        Value::Object(prop_args),
    ));
    let mut ana_body: Map<String, Value> = Map::new();
    ana_body.insert(K_THRESHOLD.to_string(), Value::from(0.75));
    ana_body.insert(K_LENGTH_PX_PLAN.to_string(), Value::from(24.0));
    ana_body.insert(
        K_INTENSITY.to_string(),
        Value::from(round3((0.45 * intensity).clamp(0.05, 3.0))),
    );
    ana_body.insert(
        K_TINT.to_string(),
        Value::Array(vec![Value::from(0.25), Value::from(0.55), Value::from(1.0)]),
    );
    let mut ana_wrap: Map<String, Value> = Map::new();
    ana_wrap.insert(K_ANAMORPHIC_PLAN.to_string(), Value::Object(ana_body));
    let mut ana_args: Map<String, Value> = Map::new();
    ana_args.insert(K_CLIP_ID.to_string(), Value::from(cid));
    ana_args.insert(K_EFFECT_PLAN.to_string(), Value::Object(ana_wrap));
    steps.push(make_step(TOOL_VIDEO_ADD_EFFECT, Value::Object(ana_args)));
    let mut title_args: Map<String, Value> = Map::new();
    title_args.insert(
        K_PRESET_PLAN.to_string(),
        Value::String(V_CENTERED_CARD_PLAN.to_string()),
    );
    title_args.insert(
        K_TITLE_PLAN.to_string(),
        Value::String(V_TITLE_REEL.to_string()),
    );
    title_args.insert(
        K_SUBTITLE_PLAN.to_string(),
        Value::String(V_SUBTITLE_REEL.to_string()),
    );
    title_args.insert(K_START_SEC.to_string(), Value::from(0.0));
    title_args.insert(K_DURATION_SEC.to_string(), Value::from(1.2));
    steps.push(make_step(
        TOOL_VIDEO_ADD_TITLE_PRESET,
        Value::Object(title_args),
    ));
    steps.push(make_step(
        TOOL_VIDEO_AUDIT_HEALTH,
        Value::Object(Map::new()),
    ));
    rationale.push(Value::String(RATIONALE_VIDEO_BEAT_SYNC_REEL.to_string()));
}

/// Emits CIE 1931 gamut inspection, filmic print gamut shaping and output USM steps.
///
/// # Arguments
/// - `f64` - Intensity multiplier.
/// - `&mut Vec<Value>` - Output step list.
/// - `&mut Vec<Value>` - Output rationale list.
fn plan_print_cmyk_package(intensity: f64, steps: &mut Vec<Value>, rationale: &mut Vec<Value>) {
    let mut gamut_args: Map<String, Value> = Map::new();
    gamut_args.insert(K_GRID_SIZE_PLAN.to_string(), Value::from(32));
    gamut_args.insert(K_INCLUDE_GRID_PLAN.to_string(), Value::Bool(false));
    steps.push(make_step(
        TOOL_DEVELOP_CIE_1931_GAMUT,
        Value::Object(gamut_args),
    ));
    let mut grade: Map<String, Value> = Map::new();
    grade.insert(K_TONE_MAP.to_string(), Value::String(V_FILMIC.to_string()));
    let mut grade_args: Map<String, Value> = Map::new();
    grade_args.insert(K_GRADE.to_string(), Value::Object(grade));
    steps.push(make_step(
        TOOL_DEVELOP_COLOR_GRADE,
        Value::Object(grade_args),
    ));
    steps.push(make_usm_step(1.5, (0.85 * intensity).clamp(0.1, 2.5), 0.01));
    rationale.push(Value::String(RATIONALE_PRINT_CMYK_PACKAGE.to_string()));
}

/// Emits fused ACES cinema grading and CIE 1931 gamut inspection steps prior to 3D `.cube` baking.
///
/// # Arguments
/// - `f64` - Intensity multiplier.
/// - `&mut Vec<Value>` - Output step list.
/// - `&mut Vec<Value>` - Output rationale list.
fn plan_cinema_lut_authoring(intensity: f64, steps: &mut Vec<Value>, rationale: &mut Vec<Value>) {
    let mut adj: Map<String, Value> = Map::new();
    adj.insert(
        K_CONTRAST.to_string(),
        Value::from(round3((0.16 * intensity).clamp(0.0, 1.0))),
    );
    adj.insert(
        K_VIBRANCE.to_string(),
        Value::from(round3((0.12 * intensity).clamp(0.0, 1.0))),
    );
    let mut grade: Map<String, Value> = Map::new();
    grade.insert(K_TONE_MAP.to_string(), Value::String(V_ACES.to_string()));
    let mut fused_args: Map<String, Value> = Map::new();
    fused_args.insert(K_ADJUSTMENTS.to_string(), Value::Object(adj));
    fused_args.insert(K_GRADE.to_string(), Value::Object(grade));
    steps.push(make_step(
        TOOL_DEVELOP_FUSED_GRADE,
        Value::Object(fused_args),
    ));
    let mut gamut_args: Map<String, Value> = Map::new();
    gamut_args.insert(K_GRID_SIZE_PLAN.to_string(), Value::from(32));
    gamut_args.insert(K_INCLUDE_GRID_PLAN.to_string(), Value::Bool(false));
    steps.push(make_step(
        TOOL_DEVELOP_CIE_1931_GAMUT,
        Value::Object(gamut_args),
    ));
    rationale.push(Value::String(RATIONALE_CINEMA_LUT_AUTHORING.to_string()));
}
