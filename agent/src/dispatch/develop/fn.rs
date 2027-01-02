use super::*;

/// Dispatches linear Develop, Color Grading, LUT, Denoise, Sharpen, Lens, HDR, Focus Stack and RAW tools.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `&str` - Tool identifier.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Tool arguments.
///
/// # Returns
/// `Option<DispatchOutcome>` - Dispatched result when handled.
pub(crate) fn dispatch_develop(
    engine: &mut AgentEngine,
    tool: &str,
    sid: Option<&str>,
    args: &Value,
) -> Option<DispatchOutcome> {
    match tool {
        TOOL_DEVELOP_ADJUST => Some(develop_adjust(engine, sid, args)),
        TOOL_DEVELOP_COLOR_GRADE => Some(develop_color_grade(engine, sid, args)),
        TOOL_DEVELOP_CURVES => Some(develop_curves(engine, sid, args)),
        TOOL_DEVELOP_APPLY_LUT => Some(develop_apply_lut(engine, sid, args)),
        TOOL_DEVELOP_DENOISE => Some(develop_denoise(engine, sid, args)),
        TOOL_DEVELOP_SHARPEN => Some(develop_sharpen(engine, sid, args)),
        TOOL_DEVELOP_LENS_CORRECT => Some(develop_lens_correct(engine, sid, args)),
        TOOL_DEVELOP_EXTRACT_BG => Some(develop_extract_bg(engine, sid, args)),
        TOOL_DEVELOP_HDR_MERGE => Some(develop_hdr_merge(engine, sid, args)),
        TOOL_DEVELOP_FOCUS_STACK => Some(develop_focus_stack(engine, sid, args)),
        TOOL_DEVELOP_RAW_OPEN => Some(develop_raw_open(engine, sid, args)),
        TOOL_DEVELOP_LOCAL_ADJUSTMENTS => Some(develop_local_adjustments(engine, sid, args)),
        TOOL_DEVELOP_CAMERA_CALIBRATION => Some(develop_camera_calibration(engine, sid, args)),
        TOOL_DEVELOP_TONE_CURVE => Some(develop_tone_curve(engine, sid, args)),
        TOOL_DEVELOP_AUTO_WB => Some(develop_auto_wb(engine, sid, args)),
        TOOL_DEVELOP_AUTO_TONE => Some(develop_auto_tone(engine, sid, args)),
        TOOL_DEVELOP_EXPOSURE_FUSION => Some(develop_exposure_fusion(engine, sid)),
        TOOL_DEVELOP_STITCH_PANORAMA => Some(develop_stitch_panorama(engine, sid, args)),
        TOOL_DEVELOP_DIAGNOSTIC_OVERLAY => Some(develop_diagnostic_overlay(engine, sid, args)),
        TOOL_DEVELOP_APPLY_LUT_FILE => Some(develop_apply_lut_file(engine, sid, args)),
        TOOL_DEVELOP_POST_CROP_VIGNETTE => Some(develop_post_crop_vignette(engine, sid, args)),
        TOOL_DEVELOP_FUSED_GRADE => Some(develop_fused_grade(engine, sid, args)),
        TOOL_DEVELOP_FILM_EMULATION => Some(develop_film_emulation(engine, sid, args)),
        TOOL_DEVELOP_ORTON_GLOW => Some(develop_orton_glow(engine, sid, args)),
        TOOL_DEVELOP_TILT_SHIFT_BLUR => Some(develop_tilt_shift_blur(engine, sid, args)),
        TOOL_DEVELOP_BW_CHANNEL_MIXER => Some(develop_bw_channel_mixer(engine, sid, args)),
        TOOL_DEVELOP_EXPORT_CUBE_LUT => Some(develop_export_cube_lut(engine, args)),
        TOOL_DEVELOP_LENS_BLUR_BOKEH => Some(develop_lens_blur_bokeh(engine, sid, args)),
        TOOL_DEVELOP_FREQUENCY_SEPARATION_RETOUCH => {
            Some(develop_frequency_separation_retouch(engine, sid, args))
        }
        TOOL_DEVELOP_UNIFORM_SKIN_TONES => Some(develop_uniform_skin_tones(engine, sid, args)),
        TOOL_DEVELOP_ESTIMATE_HORIZON_ANGLE => Some(develop_estimate_horizon_angle(engine, sid)),
        TOOL_DEVELOP_CIE_1931_GAMUT => Some(develop_cie_1931_gamut(engine, sid, args)),
        _ => None,
    }
}

/// Applies linear-light Develop adjustments, auto levels, gradient removal or gray-card WB.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Tool arguments.
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Updated session state and WB reading if sampled.
fn develop_adjust(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let mut adj: Adjustments = match args.get(K_ADJUSTMENTS) {
        Some(v) => validation::deserialize_with_defaults(v, K_ADJUSTMENTS)?,
        None => Adjustments::default(),
    };
    let auto_levels: bool = opt_bool(args, K_AUTO_LEVELS, false);
    let remove_gradient: bool = opt_bool(args, K_REMOVE_GRADIENT, false);
    let reduce_stars: f32 = opt_f32(args, K_REDUCE_STARS, 0.0);
    let star_threshold: f32 = opt_f32(args, K_STAR_THRESHOLD, 0.15);
    let gray_card_xy: Option<(u32, u32)> = match args.get(K_GRAY_CARD) {
        Some(v) => {
            let arr: &Vec<Value> = v.as_array().ok_or_else(|| ERR_INVALID_ARG.to_string())?;
            if arr.len() < 2 {
                return Err(ERR_INVALID_ARG.to_string());
            }
            let x: u32 = arr[0]
                .as_u64()
                .and_then(|n: u64| u32::try_from(n).ok())
                .ok_or_else(|| ERR_INVALID_ARG.to_string())?;
            let y: u32 = arr[1]
                .as_u64()
                .and_then(|n: u64| u32::try_from(n).ok())
                .ok_or_else(|| ERR_INVALID_ARG.to_string())?;
            Some((x, y))
        }
        None => None,
    };
    mutate_photo(engine, sid, |doc: &mut Document| {
        let mut working: Rgba32FImage = doc.active_image().clone();
        let mut sampled_wb: Option<[f32; 2]> = None;
        if let Some((gx, gy)) = gray_card_xy {
            let wb: [f32; 2] =
                Develop::gray_card(&working, gx, gy).ok_or_else(|| ERR_NO_GRAY_CARD.to_string())?;
            adj.set_temperature(wb[0]).set_tint(wb[1]);
            sampled_wb = Some(wb);
        }
        if adj != Adjustments::default() {
            working = Develop::develop(&working, &adj);
        }
        if auto_levels {
            working = Develop::auto_levels(&working);
        }
        if remove_gradient {
            working = Develop::remove_gradient(&working);
        }
        if reduce_stars > 0.0 {
            working = Develop::reduce_stars(&working, reduce_stars, star_threshold);
        }
        doc.edit(Edit::Filter(working))?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_LAYER_COUNT.to_string(), Value::from(doc.layers().len()));
        if let Some([temp, tint]) = sampled_wb {
            out.insert(K_TEMPERATURE.to_string(), Value::from(temp));
            out.insert(K_TINT.to_string(), Value::from(tint));
        }
        Ok(Value::Object(out))
    })
}

/// Applies pro commercial `ColorGrade` (HSL, 3-way wheels, channel mixer, filmic tone map, grain).
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Tool arguments containing `grade`.
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Updated document revision.
fn develop_color_grade(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let raw: &Value = args
        .get(K_GRADE)
        .ok_or_else(|| format!("{ERR_MISSING_ARG}: {K_GRADE}"))?;
    let grade: ColorGrade = validation::deserialize_with_defaults(raw, K_GRADE)?;
    mutate_photo(engine, sid, |doc: &mut Document| {
        let graded: Rgba32FImage = Develop::color_grade(doc.active_image(), &grade);
        doc.edit(Edit::Filter(graded))?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_ACTIVE.to_string(), Value::from(doc.active()));
        Ok(Value::Object(out))
    })
}

/// Sets non-destructive 4-channel (Master/R/G/B) 5-point tone curves on the active layer.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Tool arguments containing `curves` (`[[f32; 5]; 4]`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Applied curves confirmation.
fn develop_curves(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let raw: &Value = args
        .get(K_CURVES)
        .ok_or_else(|| format!("{ERR_MISSING_ARG}: {K_CURVES}"))?;
    let curves: [[f32; 5]; 4] = validation::deserialize_at(raw, K_CURVES)?;
    mutate_photo(engine, sid, |doc: &mut Document| {
        doc.edit(Edit::Curves(curves))?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_ACTIVE.to_string(), Value::from(doc.active()));
        Ok(Value::Object(out))
    })
}

/// Applies a 3D `.cube` LUT from inline text or disk with tetrahedral interpolation.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Tool arguments (`cube_text` or `path`, optional `strength`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Applied LUT confirmation.
fn develop_apply_lut(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let cube_text: String = if let Some(inline) = opt_str(args, K_CUBE_TEXT) {
        inline.to_string()
    } else if let Some(path) = opt_str(args, K_PATH) {
        let bytes: Vec<u8> = read_sandboxed_file(engine.get_sandbox(), path)?;
        String::from_utf8(bytes).map_err(|_| ERR_INVALID_UTF8.to_string())?
    } else {
        return Err(ERR_NO_LUT_INPUT.to_string());
    };
    let strength: f32 = opt_f32(args, K_STRENGTH, 1.0);
    let lut: CubeLut = CubeLut::parse_cube(&cube_text)?;
    mutate_photo(engine, sid, |doc: &mut Document| {
        let out_img: Rgba32FImage = Develop::apply_lut(doc.active_image(), &lut, strength);
        doc.edit(Edit::Filter(out_img))?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_STRENGTH.to_string(), Value::from(strength));
        Ok(Value::Object(out))
    })
}

/// Applies multi-method spatial denoising (NLM, Wavelet Bayes, Guided, Bilateral) to the active layer.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Tool arguments containing `profile`.
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Applied denoise confirmation.
fn develop_denoise(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let raw: &Value = args
        .get(K_PROFILE)
        .ok_or_else(|| format!("{ERR_MISSING_ARG}: {K_PROFILE}"))?;
    let profile: DenoiseProfile = validation::deserialize_with_defaults(raw, K_PROFILE)?;
    mutate_photo(engine, sid, |doc: &mut Document| {
        let out_img: Rgba32FImage = Develop::denoise_advanced(doc.active_image(), &profile);
        doc.edit(Edit::Filter(out_img))?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(
            K_MODE.to_string(),
            Value::String(profile.get_method().key().to_string()),
        );
        Ok(Value::Object(out))
    })
}

/// Applies Unsharp Mask or High-Pass Overlay sharpening to the active layer.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Tool arguments (`mode`, `radius`, `amount`, `threshold`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Sharpening summary.
fn develop_sharpen(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let mode: String = opt_str(args, K_MODE)
        .unwrap_or(V_UNSHARP)
        .to_ascii_lowercase();
    let radius: f32 = opt_f32(args, K_RADIUS, 1.5);
    let amount: f32 = opt_f32(args, K_AMOUNT, 1.0);
    let threshold: f32 = opt_f32(args, K_THRESHOLD, 0.01);
    mutate_photo(engine, sid, |doc: &mut Document| {
        let out_img: Rgba32FImage = if mode == V_HIGH_PASS {
            Develop::high_pass_sharpen(doc.active_image(), radius.round().max(1.0) as u32, amount)
        } else {
            let mut usm: UnsharpMask = UnsharpMask::default();
            usm.set_amount(amount)
                .set_radius(radius.round().max(1.0) as u32)
                .set_threshold(threshold);
            Develop::unsharp_mask(doc.active_image(), &usm)
        };
        doc.edit(Edit::Filter(out_img))?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_MODE.to_string(), Value::String(mode));
        Ok(Value::Object(out))
    })
}

/// Applies optical `LensCorrection` (distortion, lateral CA, vignette, straighten, perspective).
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Tool arguments containing `lens`.
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Correction confirmation.
fn develop_lens_correct(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let raw: &Value = args
        .get(K_LENS)
        .ok_or_else(|| format!("{ERR_MISSING_ARG}: {K_LENS}"))?;
    let lens: LensCorrection = validation::deserialize_with_defaults(raw, K_LENS)?;
    mutate_photo(engine, sid, |doc: &mut Document| {
        let out_img: Rgba32FImage = Develop::lens_correct(doc.active_image(), &lens);
        doc.edit(Edit::Filter(out_img))?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_ACTIVE.to_string(), Value::from(doc.active()));
        Ok(Value::Object(out))
    })
}

/// Performs 2D polynomial automatic background extraction (degree 1..=3).
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Tool arguments (`degree`, optional `subtract`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Extraction summary.
fn develop_extract_bg(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let degree: u8 = opt_u32(args, K_DEGREE, 2).clamp(1, 3) as u8;
    let subtract: bool = opt_bool(args, K_SUBTRACT, true);
    mutate_photo(engine, sid, |doc: &mut Document| {
        let flat: Rgba32FImage =
            Develop::extract_background_poly_mode(doc.active_image(), degree, subtract)?;
        doc.edit(Edit::Filter(flat))?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_DEGREE.to_string(), Value::from(degree));
        out.insert(K_SUBTRACT.to_string(), Value::Bool(subtract));
        Ok(Value::Object(out))
    })
}

/// Merges all layers in the photo document into one HDR composite (EV merge or exposure fusion).
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Tool arguments (`ev_offsets`, `fusion`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Stacked HDR confirmation.
fn develop_hdr_merge(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let fusion: bool = opt_bool(args, K_FUSION, false);
    let deghost: f32 = opt_f32(args, K_DEGHOST_STRENGTH, 0.0);
    let ev_offsets: Vec<f32> = match args.get(K_EV_OFFSETS) {
        Some(v) => validation::deserialize_at(v, K_EV_OFFSETS)?,
        None => Vec::new(),
    };
    mutate_photo(engine, sid, |doc: &mut Document| {
        let refs: Vec<&Rgba32FImage> = doc.images();
        if refs.is_empty() {
            return Err(ERR_NEED_LAYERS.to_string());
        }
        let merged: Rgba32FImage = if fusion || ev_offsets.is_empty() {
            Develop::exposure_fusion(&refs)?
        } else if deghost > 0.0 {
            Develop::hdr_merge_deghosted(&refs, &ev_offsets, deghost)?
        } else {
            Develop::hdr_merge(&refs, &ev_offsets)?
        };
        let count: usize = refs.len();
        doc.edit(Edit::Stack(K_DEFAULT_STACK_NAME.to_string(), merged))?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_SOURCE_COUNT.to_string(), Value::from(count));
        out.insert(K_LAYER_COUNT.to_string(), Value::from(doc.layers().len()));
        Ok(Value::Object(out))
    })
}

/// Focus-stacks all layers in the photo session using local sharpness pyramids with optional alignment.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Tool arguments (`radius`, optional `align`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Focus-stacked summary.
fn develop_focus_stack(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let radius: u32 = opt_u32(args, K_RADIUS, 3).max(1);
    let align: bool = opt_bool(args, K_ALIGN, false);
    mutate_photo(engine, sid, |doc: &mut Document| {
        let refs: Vec<&Rgba32FImage> = doc.images();
        if refs.is_empty() {
            return Err(ERR_NEED_LAYERS.to_string());
        }
        let count: usize = refs.len();
        let stacked: Rgba32FImage = if align {
            Develop::focus_stack_aligned(&refs, radius)?
        } else {
            Develop::focus_stack(&refs, radius)?
        };
        doc.edit(Edit::Stack(K_DEFAULT_STACK_NAME.to_string(), stacked))?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_SOURCE_COUNT.to_string(), Value::from(count));
        out.insert(K_RADIUS.to_string(), Value::from(radius));
        out.insert(K_ALIGN.to_string(), Value::Bool(align));
        Ok(Value::Object(out))
    })
}

/// Opens and develops a RAW or DNG file using explicit `RawDevelopOptions`.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional explicit session ID.
/// - `&Value` - Tool arguments (`path`, optional `options`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - New photo session ID and image dimensions.
fn develop_raw_open(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let path: &str = req_str(args, K_PATH)?;
    let opts: RawDevelopOptions = match args.get(K_OPTIONS) {
        Some(v) => validation::deserialize_with_defaults(v, K_OPTIONS)?,
        None => RawDevelopOptions::default(),
    };
    let bytes: Vec<u8> = read_sandboxed_file(engine.get_sandbox(), path)?;
    let img: Rgba32FImage = Formats::decode_raw_with_options(&bytes, &opts)?;
    let (w, h): (u32, u32) = img.dimensions();
    let doc: Document = Document::new(img)?;
    let id: String = sid
        .map(str::to_string)
        .unwrap_or_else(|| engine.allocate_session_id(PREFIX_PHOTO_SESSION));
    engine.check_session_budget(&id, sandbox::estimate_document_bytes(&doc))?;
    engine.attach_photo(id.clone(), doc);
    if let Some(entry) = engine.get_mut_sessions().get_mut(&id) {
        entry.set_source_path(Some(path.to_string()));
    }
    let mut out: Map<String, Value> = Map::new();
    out.insert(KEY_SESSION_ID.to_string(), Value::String(id.clone()));
    out.insert(K_WIDTH.to_string(), Value::from(w));
    out.insert(K_HEIGHT.to_string(), Value::from(h));
    Ok((Some(id), 0, Value::Object(out)))
}

/// Applies one or more local adjustment mask layers to the active photo layer.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`layers`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Count of applied local adjustment layers.
fn develop_local_adjustments(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let raw_arr: &Vec<Value> = args
        .get(K_LAYERS)
        .and_then(Value::as_array)
        .ok_or_else(|| format!("{ERR_MISSING_ARG}: {K_LAYERS}"))?;
    let mut layers: Vec<LocalAdjustment> = Vec::with_capacity(raw_arr.len());
    for (idx, item) in raw_arr.iter().enumerate() {
        let layer: LocalAdjustment =
            validation::deserialize_with_defaults(item, &format!("{K_LAYERS}[{idx}]"))?;
        layers.push(layer);
    }
    let count: usize = layers.len();
    mutate_photo(engine, sid, |doc: &mut Document| {
        let out_img: Rgba32FImage = Develop::apply_local_adjustments(doc.active_image(), &layers);
        doc.edit(Edit::Filter(out_img))?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_COUNT.to_string(), Value::from(count));
        Ok(Value::Object(out))
    })
}

/// Applies Adobe-style [`CameraCalibration`] primary hue/saturation matrices to the active layer.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`calibration`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Applied calibration confirmation.
fn develop_camera_calibration(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let raw: &Value = args
        .get(K_CALIBRATION)
        .ok_or_else(|| format!("{ERR_MISSING_ARG}: {K_CALIBRATION}"))?;
    let cal: CameraCalibration = validation::deserialize_with_defaults(raw, K_CALIBRATION)?;
    mutate_photo(engine, sid, |doc: &mut Document| {
        let out_img: Rgba32FImage = Develop::apply_camera_calibration(doc.active_image(), &cal);
        doc.edit(Edit::Filter(out_img))?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_ACTIVE.to_string(), Value::from(doc.active()));
        Ok(Value::Object(out))
    })
}

/// Applies a 4-region [`ParametricCurve`] and per-channel Hermite [`PointCurve`] stack.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`curve`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Applied curve confirmation.
fn develop_tone_curve(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let raw: &Value = args
        .get(K_CURVE)
        .ok_or_else(|| format!("{ERR_MISSING_ARG}: {K_CURVE}"))?;
    let curve: ParametricCurve = validation::deserialize_with_defaults(raw, K_CURVE)?;
    mutate_photo(engine, sid, |doc: &mut Document| {
        let out_img: Rgba32FImage = Develop::apply_tone_curve(doc.active_image(), &curve);
        doc.edit(Edit::Filter(out_img))?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_ACTIVE.to_string(), Value::from(doc.active()));
        Ok(Value::Object(out))
    })
}

/// Estimates automatic neutral white balance and optionally applies it to the active layer.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`apply`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Estimated `temperature`, `tint`, and `applied`.
fn develop_auto_wb(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let apply: bool = opt_bool(args, K_APPLY, true);
    if !apply {
        return read_photo(engine, sid, |doc: &Document| {
            let [temp, tint]: [f32; 2] = Develop::auto_white_balance(doc.active_image());
            let mut out: Map<String, Value> = Map::new();
            out.insert(K_TEMPERATURE.to_string(), Value::from(temp));
            out.insert(K_TINT.to_string(), Value::from(tint));
            out.insert(K_APPLIED.to_string(), Value::Bool(false));
            Ok(Value::Object(out))
        });
    }
    mutate_photo(engine, sid, |doc: &mut Document| {
        let [temp, tint]: [f32; 2] = Develop::auto_white_balance(doc.active_image());
        let mut adj: Adjustments = Adjustments::default();
        adj.set_temperature(temp).set_tint(tint);
        let out_img: Rgba32FImage = Develop::develop(doc.active_image(), &adj);
        doc.edit(Edit::Filter(out_img))?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_TEMPERATURE.to_string(), Value::from(temp));
        out.insert(K_TINT.to_string(), Value::from(tint));
        out.insert(K_APPLIED.to_string(), Value::Bool(true));
        Ok(Value::Object(out))
    })
}

/// Estimates automatic tone [`Adjustments`] and optionally applies them to the active layer.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`apply`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Computed `adjustments` and `applied` flag.
fn develop_auto_tone(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let apply: bool = opt_bool(args, K_APPLY, true);
    if !apply {
        return read_photo(engine, sid, |doc: &Document| {
            let adj: Adjustments = Develop::auto_tone(doc.active_image());
            let mut out: Map<String, Value> = Map::new();
            out.insert(
                K_ADJUSTMENTS.to_string(),
                to_value(adj).unwrap_or(Value::Null),
            );
            out.insert(K_APPLIED.to_string(), Value::Bool(false));
            Ok(Value::Object(out))
        });
    }
    mutate_photo(engine, sid, |doc: &mut Document| {
        let adj: Adjustments = Develop::auto_tone(doc.active_image());
        let out_img: Rgba32FImage = Develop::develop(doc.active_image(), &adj);
        doc.edit(Edit::Filter(out_img))?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(
            K_ADJUSTMENTS.to_string(),
            to_value(adj).unwrap_or(Value::Null),
        );
        out.insert(K_APPLIED.to_string(), Value::Bool(true));
        Ok(Value::Object(out))
    })
}

/// Merges all document layers via Mertens exposure fusion into one stacked layer.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Fusion source and layer counts.
fn develop_exposure_fusion(
    engine: &mut AgentEngine,
    sid: Option<&str>,
) -> Result<(Option<String>, u64, Value), String> {
    mutate_photo(engine, sid, |doc: &mut Document| {
        let refs: Vec<&Rgba32FImage> = doc.images();
        if refs.is_empty() {
            return Err(ERR_NEED_LAYERS.to_string());
        }
        let count: usize = refs.len();
        let fused: Rgba32FImage = Develop::exposure_fusion(&refs)?;
        doc.edit(Edit::Stack(K_DEFAULT_STACK_NAME.to_string(), fused))?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_SOURCE_COUNT.to_string(), Value::from(count));
        out.insert(K_LAYER_COUNT.to_string(), Value::from(doc.layers().len()));
        Ok(Value::Object(out))
    })
}

/// Stitches overlapping document layers into a Planar, Cylindrical, or Spherical panorama.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional source session ID.
/// - `&Value` - Arguments (`options`, optional `output_session_id`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Output panorama session ID and dimensions.
fn develop_stitch_panorama(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let opts: PanoramaOptions = match args.get(K_OPTIONS) {
        Some(v) => validation::deserialize_with_defaults(v, K_OPTIONS)?,
        None => PanoramaOptions::default(),
    };
    let output_sid_opt: Option<String> = opt_str(args, K_OUTPUT_SESSION).map(str::to_string);
    let src_sid: String = engine.resolve_session_id(sid)?;
    let stitched: Rgba32FImage = {
        let doc: &Document = engine
            .photo_document(&src_sid)
            .ok_or_else(|| ERR_NOT_PHOTO.to_string())?;
        let refs: Vec<&Rgba32FImage> = doc.images();
        if refs.is_empty() {
            return Err(ERR_NEED_LAYERS.to_string());
        }
        Develop::stitch_panorama(&refs, &opts)?
    };
    let (w, h): (u32, u32) = stitched.dimensions();
    let new_doc: Document = Document::new(stitched)?;
    let target_sid: String =
        output_sid_opt.unwrap_or_else(|| engine.allocate_session_id(PREFIX_PHOTO_SESSION));
    engine.check_session_budget(&target_sid, sandbox::estimate_document_bytes(&new_doc))?;
    engine.attach_photo(target_sid.clone(), new_doc);
    let mut out: Map<String, Value> = Map::new();
    out.insert(
        KEY_SESSION_ID.to_string(),
        Value::String(target_sid.clone()),
    );
    out.insert(K_WIDTH.to_string(), Value::from(w));
    out.insert(K_HEIGHT.to_string(), Value::from(h));
    Ok((Some(target_sid), 0, Value::Object(out)))
}

/// Evaluates one display diagnostic overlay mode over a linear image.
///
/// # Arguments
/// - `&str` - Diagnostic mode (`false_color_ire`, `zebra`, `focus_peaking`, `gamut_warning`, `soft_proof`).
/// - `&Rgba32FImage` - Source linear image.
/// - `&Value` - Tool arguments object holding thresholds, overlay color and color spaces.
///
/// # Returns
/// `Result<Rgba32FImage, String>` - Rendered diagnostic overlay or invalid-mode error.
fn render_diagnostic_image(
    mode: &str,
    img: &Rgba32FImage,
    args: &Value,
) -> Result<Rgba32FImage, String> {
    let threshold_ire: f32 = opt_f32(args, K_THRESHOLD_IRE, 95.0);
    let threshold: f32 = opt_f32(args, K_THRESHOLD, 0.15);
    let overlay_rgb: [f32; 3] = match args.get(K_OVERLAY_RGB) {
        Some(v) => validation::deserialize_at(v, K_OVERLAY_RGB)?,
        None => DEFAULT_OVERLAY_RGB,
    };
    let src_space: WorkingColorSpace = parse_working_color_space(opt_str(args, K_SOURCE_SPACE));
    let dst_space: WorkingColorSpace = parse_working_color_space(opt_str(args, K_TARGET_SPACE));
    let black_lift: f32 = opt_f32(args, K_BLACK_POINT_LIFT, 0.0);
    match mode {
        V_FALSE_COLOR_IRE => Ok(Develop::render_false_color_ire(img)),
        V_ZEBRA => Ok(Develop::render_zebra(img, threshold_ire)),
        V_FOCUS_PEAKING => Ok(Develop::render_focus_peaking(img, threshold, overlay_rgb)),
        V_GAMUT_WARNING => Ok(Develop::render_gamut_warning(
            img,
            src_space,
            dst_space,
            overlay_rgb,
        )),
        V_SOFT_PROOF => Ok(Develop::soft_proof(img, src_space, dst_space, black_lift)),
        other => Err(format!("{ERR_INVALID_ARG}: {other}")),
    }
}

/// Renders display diagnostic overlays (`false_color_ire`, `zebra`, `focus_peaking`, `gamut_warning`, `soft_proof`).
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`mode`, thresholds, color spaces, optional `output_session_id`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Resulting session ID, mode and dimensions.
fn develop_diagnostic_overlay(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let mode: &str = req_str(args, K_MODE)?;
    let output_sid_opt: Option<String> = opt_str(args, K_OUTPUT_SESSION).map(str::to_string);
    if let Some(target_sid) = output_sid_opt {
        let src_sid: String = engine.resolve_session_id(sid)?;
        let diag: Rgba32FImage = {
            let doc: &Document = engine
                .photo_document(&src_sid)
                .ok_or_else(|| ERR_NOT_PHOTO.to_string())?;
            let rendered: Rgba32FImage = doc.render();
            render_diagnostic_image(mode, &rendered, args)?
        };
        let (w, h): (u32, u32) = diag.dimensions();
        let new_doc: Document = Document::new(diag)?;
        engine.check_session_budget(&target_sid, sandbox::estimate_document_bytes(&new_doc))?;
        engine.attach_photo(target_sid.clone(), new_doc);
        let mut out: Map<String, Value> = Map::new();
        out.insert(
            KEY_SESSION_ID.to_string(),
            Value::String(target_sid.clone()),
        );
        out.insert(K_MODE.to_string(), Value::String(mode.to_string()));
        out.insert(K_WIDTH.to_string(), Value::from(w));
        out.insert(K_HEIGHT.to_string(), Value::from(h));
        return Ok((Some(target_sid), 0, Value::Object(out)));
    }
    mutate_photo(engine, sid, |doc: &mut Document| {
        let diag: Rgba32FImage = render_diagnostic_image(mode, doc.active_image(), args)?;
        let (w, h): (u32, u32) = diag.dimensions();
        doc.edit(Edit::Filter(diag))?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_MODE.to_string(), Value::String(mode.to_string()));
        out.insert(K_WIDTH.to_string(), Value::from(w));
        out.insert(K_HEIGHT.to_string(), Value::from(h));
        Ok(Value::Object(out))
    })
}

/// Applies a `.cube`, `.3dl`, or HaldCLUT image LUT from disk or inline text.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`path` or `text`, optional `format`, `strength`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Applied LUT format and strength.
fn develop_apply_lut_file(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let strength: f32 = opt_f32(args, K_STRENGTH, 1.0);
    let requested_fmt: String = opt_str(args, K_FORMAT)
        .unwrap_or(V_AUTO)
        .to_ascii_lowercase();
    let (lut, used_fmt): (CubeLut, String) = if let Some(inline) = opt_str(args, K_TEXT) {
        if requested_fmt == "3dl" {
            (CubeLut::parse_3dl(inline)?, "3dl".to_string())
        } else {
            (CubeLut::parse_cube(inline)?, V_CUBE.to_string())
        }
    } else if let Some(path) = opt_str(args, K_PATH) {
        let bytes: Vec<u8> = read_sandboxed_file(engine.get_sandbox(), path)?;
        let ext: String = Path::new(path)
            .extension()
            .and_then(OsStr::to_str)
            .unwrap_or("")
            .to_ascii_lowercase();
        let resolved_fmt: &str = if requested_fmt != V_AUTO {
            requested_fmt.as_str()
        } else if ext == "3dl" {
            "3dl"
        } else if ext == V_CUBE {
            V_CUBE
        } else {
            V_HALD
        };
        if resolved_fmt == "3dl" {
            let txt: String = String::from_utf8(bytes).map_err(|_| ERR_INVALID_UTF8.to_string())?;
            (CubeLut::parse_3dl(&txt)?, "3dl".to_string())
        } else if resolved_fmt == V_CUBE {
            let txt: String = String::from_utf8(bytes).map_err(|_| ERR_INVALID_UTF8.to_string())?;
            (CubeLut::parse_cube(&txt)?, V_CUBE.to_string())
        } else {
            let frames: Vec<Rgba32FImage> = Formats::decode(&bytes, &ext)?;
            let first: &Rgba32FImage =
                frames.first().ok_or_else(|| ERR_EMPTY_FRAMES.to_string())?;
            (CubeLut::from_hald_clut(first)?, V_HALD.to_string())
        }
    } else {
        return Err(ERR_LUT_FILE_INPUT.to_string());
    };
    mutate_photo(engine, sid, |doc: &mut Document| {
        let out_img: Rgba32FImage = Develop::apply_lut(doc.active_image(), &lut, strength);
        doc.edit(Edit::Filter(out_img))?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_LUT_FORMAT.to_string(), Value::String(used_fmt));
        out.insert(K_STRENGTH.to_string(), Value::from(strength));
        Ok(Value::Object(out))
    })
}

/// Applies a creative [`PostCropVignette`] to the active photo layer.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`vignette`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Applied vignette confirmation.
fn develop_post_crop_vignette(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let raw: &Value = args
        .get(K_VIGNETTE)
        .ok_or_else(|| format!("{ERR_MISSING_ARG}: {K_VIGNETTE}"))?;
    let vig: PostCropVignette = validation::deserialize_with_defaults(raw, K_VIGNETTE)?;
    mutate_photo(engine, sid, |doc: &mut Document| {
        let out_img: Rgba32FImage = Develop::apply_post_crop_vignette(doc.active_image(), &vig);
        doc.edit(Edit::Filter(out_img))?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_ACTIVE.to_string(), Value::from(doc.active()));
        Ok(Value::Object(out))
    })
}

/// Parses an analog [`FilmStock`] preset from `FilmStock::key()`, PascalCase variant, or serde snake_case.
///
/// # Arguments
/// - `&str` - Film stock identifier string.
///
/// # Returns
/// `Result<FilmStock, String>` - Matched film stock or validation error.
fn parse_film_stock(raw: &str) -> Result<FilmStock, String> {
    if let Some(stock) = FilmStock::from_key(raw) {
        return Ok(stock);
    }
    match raw {
        V_STOCK_PORTRA400 => return Ok(FilmStock::Portra400),
        V_STOCK_VELVIA50 => return Ok(FilmStock::Velvia50),
        V_STOCK_KODACHROME64 => return Ok(FilmStock::Kodachrome64),
        V_STOCK_CINESTILL800T => return Ok(FilmStock::Cinestill800T),
        V_STOCK_TRIX400 => return Ok(FilmStock::TriX400),
        V_STOCK_ILFORDHP5 => return Ok(FilmStock::IlfordHp5),
        _ => {}
    }
    from_value::<FilmStock>(Value::String(raw.to_string()))
        .map_err(|_| format!("{ERR_INVALID_FILM_STOCK}: {raw}"))
}

/// Executes single-pass fused 4K development combining adjustments, calibration, tone curves, grading, and optional LUT.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`adjustments`, `calibration`, `curve`, `grade`, `lut_cube`, `lut_path`, `lut_strength`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Active layer index and LUT usage flag.
fn develop_fused_grade(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let adjustments: Adjustments = match args.get(K_ADJUSTMENTS) {
        Some(v) => validation::deserialize_with_defaults(v, K_ADJUSTMENTS)?,
        None => Adjustments::default(),
    };
    let calibration: CameraCalibration = match args.get(K_CALIBRATION) {
        Some(v) => validation::deserialize_with_defaults(v, K_CALIBRATION)?,
        None => CameraCalibration::default(),
    };
    let curve: ParametricCurve = match args.get(K_CURVE) {
        Some(v) => validation::deserialize_with_defaults(v, K_CURVE)?,
        None => ParametricCurve::default(),
    };
    let grade: ColorGrade = match args.get(K_GRADE) {
        Some(v) => validation::deserialize_with_defaults(v, K_GRADE)?,
        None => ColorGrade::default(),
    };
    let lut_strength: f32 = opt_f32(args, K_LUT_STRENGTH, 1.0);
    let lut_opt: Option<CubeLut> = if let Some(inline) = opt_str(args, K_LUT_CUBE) {
        Some(CubeLut::parse_cube(inline)?)
    } else if let Some(path) = opt_str(args, K_LUT_PATH) {
        let bytes: Vec<u8> = read_sandboxed_file(engine.get_sandbox(), path)?;
        let ext: String = Path::new(path)
            .extension()
            .and_then(OsStr::to_str)
            .unwrap_or("")
            .to_ascii_lowercase();
        if ext == "3dl" {
            let txt: String = String::from_utf8(bytes).map_err(|_| ERR_INVALID_UTF8.to_string())?;
            Some(CubeLut::parse_3dl(&txt)?)
        } else if ext == V_CUBE || ext.is_empty() {
            let txt: String = String::from_utf8(bytes).map_err(|_| ERR_INVALID_UTF8.to_string())?;
            Some(CubeLut::parse_cube(&txt)?)
        } else {
            let frames: Vec<Rgba32FImage> = Formats::decode(&bytes, &ext)?;
            let first: &Rgba32FImage =
                frames.first().ok_or_else(|| ERR_EMPTY_FRAMES.to_string())?;
            Some(CubeLut::from_hald_clut(first)?)
        }
    } else {
        None
    };
    mutate_photo(engine, sid, |doc: &mut Document| {
        let lut_pair: Option<(&CubeLut, f32)> =
            lut_opt.as_ref().map(|lut: &CubeLut| (lut, lut_strength));
        let out_img: Rgba32FImage = Develop::develop_and_grade_fused(
            doc.active_image(),
            &adjustments,
            &calibration,
            &curve,
            &grade,
            lut_pair,
        );
        doc.edit(Edit::Filter(out_img))?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_ACTIVE.to_string(), Value::from(doc.active()));
        out.insert(K_USED_LUT.to_string(), Value::Bool(lut_opt.is_some()));
        Ok(Value::Object(out))
    })
}

/// Applies calibrated analog [`FilmStock`] emulation to the active photo layer.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`stock`, `strength`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Applied canonical stock key and strength.
fn develop_film_emulation(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let stock_raw: &str = req_str(args, K_STOCK)?;
    let stock: FilmStock = parse_film_stock(stock_raw)?;
    let strength: f32 = opt_f32(args, K_STRENGTH, 1.0);
    mutate_photo(engine, sid, |doc: &mut Document| {
        let out_img: Rgba32FImage =
            Develop::apply_film_emulation(doc.active_image(), stock, strength);
        doc.edit(Edit::Filter(out_img))?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_ACTIVE.to_string(), Value::from(doc.active()));
        out.insert(K_STOCK.to_string(), Value::String(stock.key().to_string()));
        out.insert(K_STRENGTH.to_string(), Value::from(strength));
        Ok(Value::Object(out))
    })
}

/// Applies dreamy Michael Orton highlight bloom to the active photo layer.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`radius`, `strength`, `contrast`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Applied Orton glow parameters.
fn develop_orton_glow(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let radius: u32 = opt_u32(args, K_RADIUS, 12);
    let strength: f32 = opt_f32(args, K_STRENGTH, 0.35);
    let contrast: f32 = opt_f32(args, K_CONTRAST, 0.8);
    mutate_photo(engine, sid, |doc: &mut Document| {
        let out_img: Rgba32FImage =
            Develop::orton_glow(doc.active_image(), radius, strength, contrast);
        doc.edit(Edit::Filter(out_img))?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_ACTIVE.to_string(), Value::from(doc.active()));
        out.insert(K_RADIUS.to_string(), Value::from(radius));
        out.insert(K_STRENGTH.to_string(), Value::from(strength));
        out.insert(K_CONTRAST.to_string(), Value::from(contrast));
        Ok(Value::Object(out))
    })
}

/// Applies linear tilt-shift variable depth-of-field miniature blur to the active photo layer.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`center_y`, `band_width`, `transition`, `max_radius`, `bokeh_boost`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Applied tilt-shift parameters.
fn develop_tilt_shift_blur(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let center_y: f32 = opt_f32(args, K_CENTER_Y, 0.5);
    let band_width: f32 = opt_f32(args, K_BAND_WIDTH, 0.2);
    let transition: f32 = opt_f32(args, K_TRANSITION, 0.15);
    let max_radius: u32 = opt_u32(args, K_MAX_RADIUS, 12);
    let bokeh_boost: f32 = opt_f32(args, K_BOKEH_BOOST, 0.25);
    mutate_photo(engine, sid, |doc: &mut Document| {
        let out_img: Rgba32FImage = Develop::tilt_shift_blur(
            doc.active_image(),
            center_y,
            band_width,
            transition,
            max_radius,
            bokeh_boost,
        );
        doc.edit(Edit::Filter(out_img))?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_ACTIVE.to_string(), Value::from(doc.active()));
        out.insert(K_CENTER_Y.to_string(), Value::from(center_y));
        out.insert(K_MAX_RADIUS.to_string(), Value::from(max_radius));
        Ok(Value::Object(out))
    })
}

/// Converts the active layer to monochrome via 6-hue `[R,Y,G,C,B,M]` luminance filtering and optional split toning.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`weights`, `tint_hue`, `tint_sat`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Applied monochrome mixer confirmation.
fn develop_bw_channel_mixer(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let weights: [f32; 6] = match args.get(K_WEIGHTS) {
        Some(v) => validation::deserialize_at(v, K_WEIGHTS)?,
        None => [0.0; 6],
    };
    let tint_hue: f32 = opt_f32(args, K_TINT_HUE, 0.0);
    let tint_sat: f32 = opt_f32(args, K_TINT_SAT, 0.0);
    mutate_photo(engine, sid, |doc: &mut Document| {
        let out_img: Rgba32FImage =
            Develop::bw_channel_mixer(doc.active_image(), weights, tint_hue, tint_sat);
        doc.edit(Edit::Filter(out_img))?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_ACTIVE.to_string(), Value::from(doc.active()));
        out.insert(K_TINT_HUE.to_string(), Value::from(tint_hue));
        out.insert(K_TINT_SAT.to_string(), Value::from(tint_sat));
        Ok(Value::Object(out))
    })
}

/// Bakes full Develop parameters and optional analog film stock into an Adobe 3D `.cube` LUT.
///
/// # Arguments
/// - `&AgentEngine` - Engine state carrying sandbox configuration.
/// - `&Value` - Arguments (`title`, `size`, `adjustments`, `calibration`, `curve`, `grade`, `film_stock`, `film_strength`, `output_path`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Serialized `.cube` text, LUT dimensions and optional output path.
fn develop_export_cube_lut(
    engine: &AgentEngine,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let output_path_opt: Option<&str> = opt_str(args, K_OUTPUT_PATH);
    if let Some(p) = output_path_opt {
        let _: PathBuf = engine.get_sandbox().validate_write_path(p)?;
    }
    let title: &str = opt_str(args, K_TITLE).unwrap_or(V_DEFAULT_LUT_TITLE);
    let size: usize = opt_u32(args, K_SIZE, 33).clamp(2, 65) as usize;
    let adjustments: Adjustments = match args.get(K_ADJUSTMENTS) {
        Some(v) => validation::deserialize_with_defaults(v, K_ADJUSTMENTS)?,
        None => Adjustments::default(),
    };
    let calibration: CameraCalibration = match args.get(K_CALIBRATION) {
        Some(v) => validation::deserialize_with_defaults(v, K_CALIBRATION)?,
        None => CameraCalibration::default(),
    };
    let curve: ParametricCurve = match args.get(K_CURVE) {
        Some(v) => validation::deserialize_with_defaults(v, K_CURVE)?,
        None => ParametricCurve::default(),
    };
    let grade: ColorGrade = match args.get(K_GRADE) {
        Some(v) => validation::deserialize_with_defaults(v, K_GRADE)?,
        None => ColorGrade::default(),
    };
    let film_pair: Option<(FilmStock, f32)> = match opt_str(args, K_FILM_STOCK) {
        Some(raw) => Some((parse_film_stock(raw)?, opt_f32(args, K_FILM_STRENGTH, 1.0))),
        None => None,
    };
    let lut: CubeLut =
        Develop::bake_lut_3d(&adjustments, &calibration, &curve, &grade, film_pair, size)?;
    let cube_text: String = Develop::export_cube_lut(&lut, title);
    if let Some(p) = output_path_opt {
        write_sandboxed_file(engine.get_sandbox(), p, cube_text.as_bytes())?;
    }
    let mut out: Map<String, Value> = Map::new();
    out.insert(K_TITLE.to_string(), Value::String(title.to_string()));
    out.insert(K_SIZE.to_string(), Value::from(size));
    out.insert(K_BYTES.to_string(), Value::from(cube_text.len()));
    out.insert(K_CUBE_TEXT.to_string(), Value::String(cube_text));
    if let Some(p) = output_path_opt {
        out.insert(K_OUTPUT_PATH.to_string(), Value::String(p.to_string()));
    }
    Ok((None, 0, Value::Object(out)))
}

/// Applies depth-guided polygonal bokeh lens blur to the active photo layer.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`depth_map`, `depth_session_id`, `focus_depth`, `max_radius`, `blades`, `specular_boost`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Applied bokeh parameters.
fn develop_lens_blur_bokeh(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let focus_depth: f32 = opt_f32(args, K_FOCUS_DEPTH, 0.5);
    let max_radius: u32 = opt_u32(args, K_MAX_RADIUS, 12);
    let blades: u32 = opt_u32(args, K_BLADES_DEV, 6);
    let specular_boost: f32 = opt_f32(args, K_SPECULAR_BOOST, 0.25);
    let depth_opt: Option<Vec<f32>> = if let Some(raw_dm) = args.get(K_DEPTH_MAP) {
        Some(validation::deserialize_at(raw_dm, K_DEPTH_MAP)?)
    } else if let Some(depth_sid) = opt_str(args, K_DEPTH_SESSION_ID) {
        let depth_doc: &Document = engine
            .photo_document(depth_sid)
            .ok_or_else(|| ERR_NO_SESSION.to_string())?;
        let rendered: Rgba32FImage = depth_doc.render();
        let map: Vec<f32> = rendered
            .pixels()
            .map(|p: &Rgba<f32>| (0.2126 * p[0] + 0.7152 * p[1] + 0.0722 * p[2]).clamp(0.0, 1.0))
            .collect();
        Some(map)
    } else {
        None
    };
    mutate_photo(engine, sid, |doc: &mut Document| {
        let (w, h): (u32, u32) = doc.active_image().dimensions();
        if let Some(ref dm) = depth_opt
            && dm.len() != (w as usize) * (h as usize)
        {
            return Err(ERR_DEPTH_MAP_LEN.to_string());
        }
        let out_img: Rgba32FImage = Develop::lens_blur_bokeh(
            doc.active_image(),
            depth_opt.as_deref(),
            focus_depth,
            max_radius,
            blades,
            specular_boost,
        );
        doc.edit(Edit::Filter(out_img))?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_ACTIVE.to_string(), Value::from(doc.active()));
        out.insert(K_FOCUS_DEPTH.to_string(), Value::from(focus_depth));
        out.insert(K_MAX_RADIUS.to_string(), Value::from(max_radius));
        out.insert(K_BLADES_DEV.to_string(), Value::from(blades));
        Ok(Value::Object(out))
    })
}

/// Applies single-pass edge-preserving frequency separation portrait retouching to the active layer.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`radius`, `smoothing`, `texture_preserve`, `skin_protect`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Applied retouch parameters.
fn develop_frequency_separation_retouch(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let radius: u32 = opt_u32(args, K_RADIUS, 4).clamp(1, 64);
    let smoothing: f32 = opt_f32(args, K_SMOOTHING, 0.5);
    let texture_preserve: f32 = opt_f32(args, K_TEXTURE_PRESERVE, 0.85);
    let skin_protect: f32 = opt_f32(args, K_SKIN_PROTECT, 0.8);
    mutate_photo(engine, sid, |doc: &mut Document| {
        let out_img: Rgba32FImage = Develop::frequency_separation_retouch(
            doc.active_image(),
            radius,
            smoothing,
            texture_preserve,
            skin_protect,
        );
        doc.edit(Edit::Filter(out_img))?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_ACTIVE.to_string(), Value::from(doc.active()));
        out.insert(K_RADIUS.to_string(), Value::from(radius));
        out.insert(K_SMOOTHING.to_string(), Value::from(smoothing));
        Ok(Value::Object(out))
    })
}

/// Harmonizes portrait skin tones in OKLab toward a target skin RGB within perceptual tolerance.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`target_rgb`, `hue_uniformity`, `chroma_uniformity`, `lightness_uniformity`, `tolerance`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Applied skin-tone harmonization summary.
fn develop_uniform_skin_tones(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let raw_rgb: &Value = args
        .get(K_TARGET_RGB_DEV)
        .ok_or_else(|| format!("{ERR_MISSING_ARG}: {K_TARGET_RGB_DEV}"))?;
    let target_rgb: [f32; 3] = validation::deserialize_at(raw_rgb, K_TARGET_RGB_DEV)?;
    let hue_u: f32 = opt_f32(args, K_HUE_UNIFORMITY, 0.5);
    let chroma_u: f32 = opt_f32(args, K_CHROMA_UNIFORMITY, 0.4);
    let lightness_u: f32 = opt_f32(args, K_LIGHTNESS_UNIFORMITY, 0.3);
    let tolerance: f32 = opt_f32(args, K_TOLERANCE, 25.0);
    mutate_photo(engine, sid, |doc: &mut Document| {
        let out_img: Rgba32FImage = Develop::uniform_skin_tones(
            doc.active_image(),
            target_rgb,
            hue_u,
            chroma_u,
            lightness_u,
            tolerance,
        );
        doc.edit(Edit::Filter(out_img))?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_ACTIVE.to_string(), Value::from(doc.active()));
        out.insert(K_TOLERANCE.to_string(), Value::from(tolerance));
        Ok(Value::Object(out))
    })
}

/// Estimates horizon tilt angle in degrees on the rendered photo session without mutating pixels.
///
/// # Arguments
/// - `&AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Estimated `angle_deg` JSON.
fn develop_estimate_horizon_angle(
    engine: &AgentEngine,
    sid: Option<&str>,
) -> Result<(Option<String>, u64, Value), String> {
    read_photo(engine, sid, |doc: &Document| {
        let rendered: Rgba32FImage = doc.render();
        let angle_deg: f32 = Develop::estimate_horizon_angle(&rendered);
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_ANGLE_DEG_DEV.to_string(), Value::from(angle_deg));
        Ok(Value::Object(out))
    })
}

/// Computes the 2D CIE 1931 xy chromaticity gamut density grid for the rendered photo session.
///
/// # Arguments
/// - `&AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (optional `grid_size`, `include_grid`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Gamut grid statistics and optional flattened cell values.
fn develop_cie_1931_gamut(
    engine: &AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let grid_size: usize = opt_u32(args, K_GRID_SIZE, 64).clamp(8, 256) as usize;
    let include_grid: bool = opt_bool(args, K_INCLUDE_GRID, false);
    read_photo(engine, sid, |doc: &Document| {
        let rendered: Rgba32FImage = doc.render();
        let grid: Vec<f32> = Develop::compute_cie_1931_gamut_grid(&rendered, grid_size);
        let nonzero: usize = grid.iter().filter(|&&v: &&f32| v > 0.0).count();
        let max_d: f32 = grid.iter().copied().fold(0.0_f32, f32::max);
        let sum_d: f64 = grid.iter().map(|&v: &f32| f64::from(v)).sum();
        let mean_d: f64 = if grid.is_empty() {
            0.0
        } else {
            sum_d / (grid.len() as f64)
        };
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_GRID_SIZE.to_string(), Value::from(grid_size));
        out.insert(K_NONZERO_CELLS.to_string(), Value::from(nonzero));
        out.insert(K_MAX_DENSITY.to_string(), Value::from(max_d));
        out.insert(K_MEAN_DENSITY.to_string(), Value::from(mean_d));
        if include_grid {
            out.insert(
                K_GRID_CELLS.to_string(),
                to_value(&grid).unwrap_or(Value::Null),
            );
        }
        Ok(Value::Object(out))
    })
}
