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

/// Focus-stacks all layers in the photo session using local sharpness pyramids.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Tool arguments (`radius`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Focus-stacked summary.
fn develop_focus_stack(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let radius: u32 = opt_u32(args, K_RADIUS, 3).max(1);
    mutate_photo(engine, sid, |doc: &mut Document| {
        let refs: Vec<&Rgba32FImage> = doc.images();
        if refs.is_empty() {
            return Err(ERR_NEED_LAYERS.to_string());
        }
        let count: usize = refs.len();
        let stacked: Rgba32FImage = Develop::focus_stack(&refs, radius)?;
        doc.edit(Edit::Stack(K_DEFAULT_STACK_NAME.to_string(), stacked))?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_SOURCE_COUNT.to_string(), Value::from(count));
        out.insert(K_RADIUS.to_string(), Value::from(radius));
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
