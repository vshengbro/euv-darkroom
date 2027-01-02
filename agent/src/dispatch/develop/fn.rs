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
