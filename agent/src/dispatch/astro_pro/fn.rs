use super::*;

/// Dispatches all 18 Wave 4 Astrophotography tools (Starless, SCNR, GHS/Arcsinh/MTF/STF, PCC, Cosmetic, LocalNorm, Mosaic, PSF Deconv, Bayer Drizzle, Lucky Telemetry, Ephemeris Comet, Oblate Derotate, Star Tilt, Adaptive AP).
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `&str` - Dotted tool identifier.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Tool arguments object.
///
/// # Returns
/// `Option<DispatchOutcome>` - Dispatched result when handled.
pub(crate) fn dispatch_astro_pro(
    engine: &mut AgentEngine,
    tool: &str,
    sid: Option<&str>,
    args: &Value,
) -> Option<DispatchOutcome> {
    match tool {
        TOOL_ASTRO_STARLESS => Some(astro_starless(engine, sid, args)),
        TOOL_ASTRO_RECOMPOSE_STARS => Some(astro_recompose_stars(engine, sid, args)),
        TOOL_ASTRO_SCNR => Some(astro_scnr(engine, sid, args)),
        TOOL_ASTRO_STRETCH_GHS => Some(astro_stretch_ghs(engine, sid, args)),
        TOOL_ASTRO_STRETCH_ARCSINH => Some(astro_stretch_arcsinh(engine, sid, args)),
        TOOL_ASTRO_STRETCH_MTF => Some(astro_stretch_mtf(engine, sid, args)),
        TOOL_ASTRO_AUTO_STF => Some(astro_auto_stf(engine, sid, args)),
        TOOL_ASTRO_PCC_COLOR_CALIBRATE => Some(astro_pcc_color_calibrate(engine, sid, args)),
        TOOL_ASTRO_COSMETIC_CORRECT => Some(astro_cosmetic_correct(engine, sid, args)),
        TOOL_ASTRO_LOCAL_NORMALIZE => Some(astro_local_normalize(engine, sid, args)),
        TOOL_ASTRO_MOSAIC_STITCH => Some(astro_mosaic_stitch(engine, sid, args)),
        TOOL_ASTRO_DECONVOLVE_PSF => Some(astro_deconvolve_psf(engine, sid, args)),
        TOOL_ASTRO_DRIZZLE_BAYER => Some(astro_drizzle_bayer(engine, sid, args)),
        TOOL_ASTRO_LUCKY_TELEMETRY => Some(astro_lucky_telemetry(engine, sid)),
        TOOL_ASTRO_COMET_STACK => Some(astro_comet_stack(engine, sid, args)),
        TOOL_ASTRO_PLANETARY_DEROTATE => Some(astro_planetary_derotate(engine, sid, args)),
        TOOL_ASTRO_STAR_TILT_DIAGNOSTICS => Some(astro_star_tilt_diagnostics(engine, sid, args)),
        TOOL_ASTRO_ADAPTIVE_AP_STACK => Some(astro_adaptive_ap_stack(engine, sid, args)),
        TOOL_ASTRO_STACK_WITH_REJECTION_MAPS => {
            Some(astro_stack_with_rejection_maps(engine, sid, args))
        }
        TOOL_ASTRO_BLEND_NARROWBAND => Some(astro_blend_narrowband(engine, sid, args)),
        TOOL_ASTRO_EXTRACT_BACKGROUND_DBE => Some(astro_extract_background_dbe(engine, sid, args)),
        TOOL_ASTRO_REDUCE_STARS_MORPH => Some(astro_reduce_stars_morph(engine, sid, args)),
        TOOL_ASTRO_REPAIR_STAR_CORES => Some(astro_repair_star_cores(engine, sid, args)),
        TOOL_ASTRO_DECONVOLVE_WIENER_PSF => Some(astro_deconvolve_wiener_psf(engine, sid, args)),
        TOOL_ASTRO_ALIGN_SURFACE_FFT => Some(astro_align_surface_fft(engine, sid, args)),
        TOOL_ASTRO_HDR_MULTISCALE_TRANSFORM => {
            Some(astro_hdr_multiscale_transform(engine, sid, args))
        }
        TOOL_ASTRO_REPROJECT_WCS_MOSAIC => Some(astro_reproject_wcs_mosaic(engine, args)),
        TOOL_ASTRO_PROJECT_CATALOG_OBJECTS => Some(astro_project_catalog_objects(args)),
        TOOL_ASTRO_WCS_TRANSFORM => Some(astro_wcs_transform(args)),
        TOOL_ASTRO_ESTIMATE_PSF => Some(astro_estimate_psf(engine, sid, args)),
        _ => None,
    }
}

/// Extracts starless background and star-only layer/session from the active photo layer.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`options`, `stars_session_id`, `add_stars_layer`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Starless dimensions and optional stars session ID.
fn astro_starless(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let opts: StarlessOptions = match args.get(K_OPTIONS) {
        Some(v) => validation::deserialize_with_defaults(v, K_OPTIONS)?,
        None => StarlessOptions::default(),
    };
    let stars_sid_opt: Option<String> = opt_str(args, K_STARS_SESSION_ID).map(str::to_string);
    let add_stars_layer: bool = opt_bool(args, K_ADD_STARS_LAYER, stars_sid_opt.is_none());
    let src_sid: String = engine.resolve_session_id(sid)?;
    let (starless_img, stars_img): (Rgba32FImage, Rgba32FImage) = {
        let doc: &Document = engine
            .photo_document(&src_sid)
            .ok_or_else(|| ERR_NOT_PHOTO.to_string())?;
        Astro::extract_starless(doc.active_image(), &opts)?
    };
    let (w, h): (u32, u32) = starless_img.dimensions();
    let staged_stars_doc: Option<(String, Document)> =
        if let Some(ref target_stars_sid) = stars_sid_opt {
            let stars_doc: Document = Document::new(stars_img.clone())?;
            engine.check_session_budget(
                target_stars_sid,
                sandbox::estimate_document_bytes(&stars_doc),
            )?;
            Some((target_stars_sid.clone(), stars_doc))
        } else {
            None
        };
    let (res_sid, rev, _): (Option<String>, u64, Value) =
        mutate_photo(engine, Some(&src_sid), |doc: &mut Document| {
            let backup: Document = doc.clone();
            let outcome: Result<(), String> = (|| -> Result<(), String> {
                doc.edit(Edit::Filter(starless_img))?;
                if add_stars_layer {
                    doc.edit(Edit::Add(V_STARS_LAYER_NAME.to_string(), stars_img))?;
                }
                Ok(())
            })();
            if let Err(err) = outcome {
                *doc = backup;
                return Err(err);
            }
            Ok(Value::Null)
        })?;
    if let Some((target_stars_sid, stars_doc)) = staged_stars_doc {
        engine.attach_photo(target_stars_sid, stars_doc);
    }
    let mut out: Map<String, Value> = Map::new();
    out.insert(K_WIDTH.to_string(), Value::from(w));
    out.insert(K_HEIGHT.to_string(), Value::from(h));
    if let Some(ssid) = stars_sid_opt {
        out.insert(K_STARS_SESSION_ID.to_string(), Value::String(ssid));
    }
    Ok((res_sid, rev, Value::Object(out)))
}

/// Recomposes a starless image with a star-only layer or session using HDR-safe blending.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`stars_session_id`, `stars_layer_index`, `mode`, `strength`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Recomposition confirmation.
fn astro_recompose_stars(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let mode: StarRecomposeMode = match args.get(K_MODE) {
        Some(v) => validation::deserialize_at(v, K_MODE)?,
        None => StarRecomposeMode::Screen,
    };
    let strength: f32 = opt_f32(args, K_STRENGTH, 1.0);
    let src_sid: String = engine.resolve_session_id(sid)?;
    let stars_img: Rgba32FImage = if let Some(ssid) = opt_str(args, K_STARS_SESSION_ID) {
        let sdoc: &Document = engine
            .photo_document(ssid)
            .ok_or_else(|| ERR_NO_SESSION.to_string())?;
        sdoc.render()
    } else if let Some(idx) = args
        .get(K_STARS_LAYER_INDEX)
        .and_then(Value::as_u64)
        .map(|n: u64| n as usize)
    {
        let doc: &Document = engine
            .photo_document(&src_sid)
            .ok_or_else(|| ERR_NOT_PHOTO.to_string())?;
        doc.layers()
            .get(idx)
            .ok_or_else(|| ERR_STARS_SOURCE.to_string())?
            .source_image()
            .clone()
    } else {
        return Err(ERR_STARS_SOURCE.to_string());
    };
    mutate_photo(engine, Some(&src_sid), |doc: &mut Document| {
        let recomposed: Rgba32FImage =
            Astro::recompose_stars(doc.active_image(), &stars_img, mode, strength)?;
        doc.edit(Edit::Filter(recomposed))?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_STRENGTH.to_string(), Value::from(strength));
        out.insert(K_MODE.to_string(), to_value(mode).unwrap_or(Value::Null));
        Ok(Value::Object(out))
    })
}

/// Applies Subtractive Chromatic Noise Reduction (SCNR) to suppress color casts.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`channel`, `method`, `amount`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Applied SCNR summary.
fn astro_scnr(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let channel: ScnrChannel = match args.get(K_CHANNEL) {
        Some(v) => validation::deserialize_at(v, K_CHANNEL)?,
        None => ScnrChannel::Green,
    };
    let method: ScnrMethod = match args.get(K_METHOD) {
        Some(v) => validation::deserialize_at(v, K_METHOD)?,
        None => ScnrMethod::AverageNeutral,
    };
    let amount: f32 = opt_f32(args, K_AMOUNT, 1.0);
    mutate_photo(engine, sid, |doc: &mut Document| {
        let res: Rgba32FImage = Astro::scnr(doc.active_image(), channel, method, amount)?;
        doc.edit(Edit::Filter(res))?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(
            K_CHANNEL.to_string(),
            to_value(channel).unwrap_or(Value::Null),
        );
        out.insert(
            K_METHOD.to_string(),
            to_value(method).unwrap_or(Value::Null),
        );
        out.insert(K_AMOUNT.to_string(), Value::from(amount));
        Ok(Value::Object(out))
    })
}

/// Applies Generalized Hyperbolic Stretch (GHS) to the active layer.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`options`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - GHS stretch confirmation.
fn astro_stretch_ghs(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let opts: GhsOptions = match args.get(K_OPTIONS) {
        Some(v) => validation::deserialize_with_defaults(v, K_OPTIONS)?,
        None => GhsOptions::default(),
    };
    mutate_photo(engine, sid, |doc: &mut Document| {
        let res: Rgba32FImage = Astro::stretch_ghs(doc.active_image(), &opts)?;
        doc.edit(Edit::Filter(res))?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(
            K_STRETCH_FACTOR.to_string(),
            Value::from(opts.get_stretch_factor()),
        );
        Ok(Value::Object(out))
    })
}

/// Applies color-preserving Arcsinh stretch to the active layer.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`stretch_factor`, `black_point`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Arcsinh stretch confirmation.
fn astro_stretch_arcsinh(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let factor: f32 = opt_f32(args, K_STRETCH_FACTOR, 10.0);
    let black_point: f32 = opt_f32(args, K_BLACK_POINT, 0.0);
    mutate_photo(engine, sid, |doc: &mut Document| {
        let res: Rgba32FImage = Astro::stretch_arcsinh(doc.active_image(), factor, black_point)?;
        doc.edit(Edit::Filter(res))?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_STRETCH_FACTOR.to_string(), Value::from(factor));
        out.insert(K_BLACK_POINT.to_string(), Value::from(black_point));
        Ok(Value::Object(out))
    })
}

/// Applies Midtones Transfer Function (MTF) stretch to the active layer.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`shadows`, `midtones`, `highlights`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - MTF stretch confirmation.
fn astro_stretch_mtf(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let shadows: f32 = opt_f32(args, K_SHADOWS, 0.0);
    let midtones: f32 = opt_f32(args, K_MIDTONES, 0.5);
    let highlights: f32 = opt_f32(args, K_HIGHLIGHTS, 1.0);
    mutate_photo(engine, sid, |doc: &mut Document| {
        let res: Rgba32FImage =
            Astro::stretch_mtf(doc.active_image(), shadows, midtones, highlights)?;
        doc.edit(Edit::Filter(res))?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_SHADOWS.to_string(), Value::from(shadows));
        out.insert(K_MIDTONES.to_string(), Value::from(midtones));
        out.insert(K_HIGHLIGHTS.to_string(), Value::from(highlights));
        Ok(Value::Object(out))
    })
}

/// Applies automatic MAD Screen Transfer Function (STF) stretch with optional background neutralization.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`options`, `neutralize_background`, `neutralize_upper_limit`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Auto-STF confirmation.
fn astro_auto_stf(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let opts: AutoStfOptions = match args.get(K_OPTIONS) {
        Some(v) => validation::deserialize_with_defaults(v, K_OPTIONS)?,
        None => AutoStfOptions::default(),
    };
    let do_neutralize: bool = opt_bool(args, K_NEUTRALIZE_BG, false);
    let upper_limit: f32 = opt_f32(args, K_NEUTRALIZE_LIMIT, 0.25);
    mutate_photo(engine, sid, |doc: &mut Document| {
        let base: Rgba32FImage = if do_neutralize {
            Astro::neutralize_background(doc.active_image(), upper_limit)?
        } else {
            doc.active_image().clone()
        };
        let res: Rgba32FImage = Astro::auto_stf(&base, &opts)?;
        doc.edit(Edit::Filter(res))?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_ACTIVE.to_string(), Value::from(doc.active()));
        out.insert(K_NEUTRALIZE_BG.to_string(), Value::Bool(do_neutralize));
        Ok(Value::Object(out))
    })
}

/// Applies Photometric Color Calibration (PCC) using detected unsaturated field stars.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`options`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - PCC confirmation.
fn astro_pcc_color_calibrate(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let opts: PccOptions = match args.get(K_OPTIONS) {
        Some(v) => validation::deserialize_with_defaults(v, K_OPTIONS)?,
        None => PccOptions::default(),
    };
    mutate_photo(engine, sid, |doc: &mut Document| {
        let res: Rgba32FImage = Astro::photometric_color_calibrate(doc.active_image(), &opts)?;
        doc.edit(Edit::Filter(res))?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_ACTIVE.to_string(), Value::from(doc.active()));
        Ok(Value::Object(out))
    })
}

/// Repairs hot/cold pixels, defect maps, and bad sensor columns/rows.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`options`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Cosmetic repair confirmation.
fn astro_cosmetic_correct(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let opts: CosmeticOptions = match args.get(K_OPTIONS) {
        Some(v) => validation::deserialize_with_defaults(v, K_OPTIONS)?,
        None => CosmeticOptions::default(),
    };
    mutate_photo(engine, sid, |doc: &mut Document| {
        let res: Rgba32FImage = Astro::cosmetic_correct(doc.active_image(), &opts)?;
        doc.edit(Edit::Filter(res))?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_ACTIVE.to_string(), Value::from(doc.active()));
        Ok(Value::Object(out))
    })
}

/// Applies 2D local scale and additive gradient normalization against a reference layer or session.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`reference_session_id`, `reference_layer_index`, `options`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Normalization confirmation.
fn astro_local_normalize(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let opts: LocalNormOptions = match args.get(K_OPTIONS) {
        Some(v) => validation::deserialize_with_defaults(v, K_OPTIONS)?,
        None => LocalNormOptions::default(),
    };
    let src_sid: String = engine.resolve_session_id(sid)?;
    let ref_img: Rgba32FImage = if let Some(rsid) = opt_str(args, K_REF_SESSION_ID) {
        let rdoc: &Document = engine
            .photo_document(rsid)
            .ok_or_else(|| ERR_NO_SESSION.to_string())?;
        rdoc.render()
    } else if let Some(idx) = args
        .get(K_REF_LAYER_INDEX)
        .and_then(Value::as_u64)
        .map(|n: u64| n as usize)
    {
        let doc: &Document = engine
            .photo_document(&src_sid)
            .ok_or_else(|| ERR_NOT_PHOTO.to_string())?;
        doc.layers()
            .get(idx)
            .ok_or_else(|| ERR_REF_SOURCE.to_string())?
            .source_image()
            .clone()
    } else {
        return Err(ERR_REF_SOURCE.to_string());
    };
    mutate_photo(engine, Some(&src_sid), |doc: &mut Document| {
        let res: Rgba32FImage = Astro::local_normalize(&ref_img, doc.active_image(), &opts)?;
        doc.edit(Edit::Filter(res))?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_ACTIVE.to_string(), Value::from(doc.active()));
        Ok(Value::Object(out))
    })
}

/// Stitches multi-panel astrophotography mosaic layers into a new photo session.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional source session ID.
/// - `&Value` - Arguments (`options`, `output_session_id`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Mosaic output session ID and dimensions.
fn astro_mosaic_stitch(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let opts: MosaicOptions = match args.get(K_OPTIONS) {
        Some(v) => validation::deserialize_with_defaults(v, K_OPTIONS)?,
        None => MosaicOptions::default(),
    };
    let output_sid_opt: Option<String> = opt_str(args, K_OUTPUT_SESSION).map(str::to_string);
    let src_sid: String = engine.resolve_session_id(sid)?;
    let stitched: Rgba32FImage = {
        let doc: &Document = engine
            .photo_document(&src_sid)
            .ok_or_else(|| ERR_NOT_PHOTO.to_string())?;
        let refs: Vec<&Rgba32FImage> = doc.images();
        Astro::stitch_mosaic(&refs, &opts)?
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

/// Estimates empirical Moffat PSF and applies regularized Richardson-Lucy PSF deconvolution.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`estimate_psf`, `psf_detect_sigma`, `options`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Deconvolution summary and optional estimated PSF.
fn astro_deconvolve_psf(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let estimate_psf: bool = opt_bool(args, K_ESTIMATE_PSF, false);
    let detect_sigma: f32 = opt_f32(args, K_PSF_DETECT_SIGMA, 3.5);
    let mut opts: DeconvolveRegularizedOptions = match args.get(K_OPTIONS) {
        Some(v) => validation::deserialize_with_defaults(v, K_OPTIONS)?,
        None => DeconvolveRegularizedOptions::default(),
    };
    mutate_photo(engine, sid, |doc: &mut Document| {
        let mut est_json: Option<Value> = None;
        if estimate_psf
            && opts.try_get_psf().is_none()
            && let Ok(psf) = Astro::estimate_moffat_psf(doc.active_image(), detect_sigma)
        {
            let psf_val: Value = to_value(&psf).unwrap_or(Value::Null);
            let _: &mut DeconvolveRegularizedOptions = opts.set_psf(Some(psf));
            est_json = Some(psf_val);
        }
        let res: Rgba32FImage = Astro::deconvolve_rl_regularized(doc.active_image(), &opts)?;
        doc.edit(Edit::Filter(res))?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_ITERATIONS.to_string(), Value::from(opts.get_iterations()));
        if let Some(pv) = est_json {
            out.insert(K_ESTIMATED_PSF.to_string(), pv);
        }
        Ok(Value::Object(out))
    })
}

/// Runs native Bayer CFA Drizzle supersampling across document layers into a new photo session.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional source session ID.
/// - `&Value` - Arguments (`options`, `output_session_id`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Drizzled session ID and dimensions.
fn astro_drizzle_bayer(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let opts: BayerDrizzleOptions = match args.get(K_OPTIONS) {
        Some(v) => validation::deserialize_with_defaults(v, K_OPTIONS)?,
        None => BayerDrizzleOptions::default(),
    };
    let output_sid_opt: Option<String> = opt_str(args, K_OUTPUT_SESSION).map(str::to_string);
    let src_sid: String = engine.resolve_session_id(sid)?;
    let drizzled: Rgba32FImage = {
        let doc: &Document = engine
            .photo_document(&src_sid)
            .ok_or_else(|| ERR_NOT_PHOTO.to_string())?;
        let refs: Vec<&Rgba32FImage> = doc.images();
        Astro::drizzle_bayer(&refs, &opts)?
    };
    let (w, h): (u32, u32) = drizzled.dimensions();
    let new_doc: Document = Document::new(drizzled)?;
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

/// Analyzes lucky-imaging seeing sharpness across all document layers without mutating pixels.
///
/// # Arguments
/// - `&AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Serialized [`LuckyTelemetry`] JSON.
fn astro_lucky_telemetry(
    engine: &AgentEngine,
    sid: Option<&str>,
) -> Result<(Option<String>, u64, Value), String> {
    read_photo(engine, sid, |doc: &Document| {
        let refs: Vec<&Rgba32FImage> = doc.images();
        let report: LuckyTelemetry = Astro::analyze_lucky_telemetry(&refs)?;
        to_value(&report).map_err(|_| ERR_INVALID_ARG.to_string())
    })
}

/// Executes timestamped starless-pass ephemeris comet stacking across document layers.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`options`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Stacked comet source and layer counts.
fn astro_comet_stack(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let raw: &Value = args
        .get(K_OPTIONS)
        .ok_or_else(|| format!("{ERR_MISSING_ARG}: {K_OPTIONS}"))?;
    let opts: CometEphemerisOptions = validation::deserialize_with_defaults(raw, K_OPTIONS)?;
    mutate_photo(engine, sid, |doc: &mut Document| {
        let refs: Vec<&Rgba32FImage> = doc.images();
        let count: usize = refs.len();
        let stacked: Rgba32FImage = Astro::stack_comet_ephemeris(&refs, &opts)?;
        doc.edit(Edit::Stack(K_DEFAULT_STACK_NAME.to_string(), stacked))?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_SOURCE_COUNT.to_string(), Value::from(count));
        out.insert(K_LAYER_COUNT.to_string(), Value::from(doc.layers().len()));
        Ok(Value::Object(out))
    })
}

/// Executes oblate spheroid mid-epoch planetary derotation across timestamped layers.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`options`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Derotated stack summary.
fn astro_planetary_derotate(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let raw: &Value = args
        .get(K_OPTIONS)
        .ok_or_else(|| format!("{ERR_MISSING_ARG}: {K_OPTIONS}"))?;
    let opts: OblateDerotationOptions = validation::deserialize_with_defaults(raw, K_OPTIONS)?;
    mutate_photo(engine, sid, |doc: &mut Document| {
        let refs: Vec<&Rgba32FImage> = doc.images();
        let count: usize = refs.len();
        let derotated: Rgba32FImage = Astro::derotate_planet_oblate(&refs, &opts)?;
        doc.edit(Edit::Stack(K_DEFAULT_STACK_NAME.to_string(), derotated))?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_SOURCE_COUNT.to_string(), Value::from(count));
        out.insert(K_LAYER_COUNT.to_string(), Value::from(doc.layers().len()));
        Ok(Value::Object(out))
    })
}

/// Inspects 3x3 optical sensor tilt and field curvature across the active photo layer.
///
/// # Arguments
/// - `&AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`sigma`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Serialized [`StarTiltReport`] JSON.
fn astro_star_tilt_diagnostics(
    engine: &AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let sigma: f32 = opt_f32(args, K_SIGMA, 3.5);
    read_photo(engine, sid, |doc: &Document| {
        let report: StarTiltReport = Astro::analyze_star_tilt(doc.active_image(), sigma)?;
        to_value(&report).map_err(|_| ERR_INVALID_ARG.to_string())
    })
}

/// Runs AutoStakkert-style adaptive multi-scale Alignment Point placement and optional stacking.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`options`, `analyze_only`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Placed APs and stacking diagnostics.
fn astro_adaptive_ap_stack(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let opts: AdaptiveApOptions = match args.get(K_OPTIONS) {
        Some(v) => validation::deserialize_with_defaults(v, K_OPTIONS)?,
        None => AdaptiveApOptions::default(),
    };
    let analyze_only: bool = opt_bool(args, K_ANALYZE_ONLY, false);
    if analyze_only {
        return read_photo(engine, sid, |doc: &Document| {
            let aps: Vec<AlignmentPoint> = Astro::place_adaptive_aps(doc.active_image(), &opts)?;
            let mut out: Map<String, Value> = Map::new();
            out.insert(K_AP_COUNT.to_string(), Value::from(aps.len()));
            out.insert(
                K_ALIGNMENT_POINTS.to_string(),
                to_value(&aps).unwrap_or(Value::Null),
            );
            Ok(Value::Object(out))
        });
    }
    mutate_photo(engine, sid, |doc: &mut Document| {
        let refs: Vec<&Rgba32FImage> = doc.images();
        let aps: Vec<AlignmentPoint> = Astro::place_adaptive_aps(doc.active_image(), &opts)?;
        let res: StackResult = Astro::stack_adaptive_aps(&refs, &opts)?;
        let used: usize = res.get_used();
        let rejected: usize = res.get_rejected();
        doc.edit(Edit::Stack(
            K_DEFAULT_STACK_NAME.to_string(),
            res.into_image(),
        ))?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_AP_COUNT.to_string(), Value::from(aps.len()));
        out.insert(K_USED.to_string(), Value::from(used));
        out.insert(K_REJECTED.to_string(), Value::from(rejected));
        Ok(Value::Object(out))
    })
}

/// Stacks all document layers while atomically emitting low and high pixel rejection fraction map sessions.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional source photo session ID.
/// - `&Value` - Arguments (`options`, `output_session_id`, `low_rejection_session_id`, `high_rejection_session_id`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Stacking diagnostics plus stacked, low and high rejection session IDs.
fn astro_stack_with_rejection_maps(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let opts: StackOptions = match args.get(K_OPTIONS) {
        Some(v) => validation::deserialize_with_defaults(v, K_OPTIONS)?,
        None => StackOptions::default(),
    };
    let src_sid: String = engine.resolve_session_id(sid)?;
    let out_sid_opt: Option<String> = opt_str(args, K_OUTPUT_SESSION).map(str::to_string);
    let low_sid: String = opt_str(args, K_LOW_REJECTION_SESSION_ID)
        .map(str::to_string)
        .unwrap_or_else(|| engine.allocate_session_id(PREFIX_REJECT_LOW));
    let high_sid: String = opt_str(args, K_HIGH_REJECTION_SESSION_ID)
        .map(str::to_string)
        .unwrap_or_else(|| engine.allocate_session_id(PREFIX_REJECT_HIGH));
    let stacked_target: String = out_sid_opt.clone().unwrap_or_else(|| src_sid.clone());
    if low_sid == high_sid || low_sid == stacked_target || high_sid == stacked_target {
        return Err(ERR_DUPLICATE_REJECTION_IDS.to_string());
    }
    let (res, low_map, high_map): (StackResult, Rgba32FImage, Rgba32FImage) = {
        let doc: &Document = engine
            .photo_document(&src_sid)
            .ok_or_else(|| ERR_NOT_PHOTO.to_string())?;
        let refs: Vec<&Rgba32FImage> = doc.images();
        Astro::stack_with_rejection_maps(&refs, &opts)?
    };
    let used: usize = res.get_used();
    let rejected: usize = res.get_rejected();
    let quality: Vec<f32> = res.get_quality().clone();
    let decisions: Vec<Value> = res
        .get_decisions()
        .iter()
        .map(|d: &FrameDecision| to_value(d).unwrap_or(Value::Null))
        .collect();
    let stacked_img: Rgba32FImage = res.into_image();
    let (w, h): (u32, u32) = stacked_img.dimensions();
    let low_doc: Document = Document::new(low_map)?;
    let high_doc: Document = Document::new(high_map)?;
    let low_bytes: usize = sandbox::estimate_document_bytes(&low_doc);
    let high_bytes: usize = sandbox::estimate_document_bytes(&high_doc);
    let (final_sid, rev): (String, u64) = if let Some(target_out) = out_sid_opt {
        let out_doc: Document = Document::new(stacked_img)?;
        let out_bytes: usize = sandbox::estimate_document_bytes(&out_doc);
        let budget_items: [(&str, usize); 3] = [
            (target_out.as_str(), out_bytes),
            (low_sid.as_str(), low_bytes),
            (high_sid.as_str(), high_bytes),
        ];
        engine.check_multi_session_budget(&budget_items)?;
        engine.attach_photo(low_sid.clone(), low_doc);
        engine.attach_photo(high_sid.clone(), high_doc);
        engine.attach_photo(target_out.clone(), out_doc);
        (target_out, 0)
    } else {
        let budget_items: [(&str, usize); 2] = [
            (low_sid.as_str(), low_bytes),
            (high_sid.as_str(), high_bytes),
        ];
        engine.check_multi_session_budget(&budget_items)?;
        let (_, r, _): (Option<String>, u64, Value) =
            mutate_photo(engine, Some(&src_sid), |doc: &mut Document| {
                doc.edit(Edit::Stack(K_DEFAULT_STACK_NAME.to_string(), stacked_img))?;
                Ok(Value::Null)
            })?;
        engine.attach_photo(low_sid.clone(), low_doc);
        engine.attach_photo(high_sid.clone(), high_doc);
        engine.set_active_session(Some(src_sid.clone()));
        (src_sid, r)
    };
    let mut out: Map<String, Value> = Map::new();
    out.insert(K_USED.to_string(), Value::from(used));
    out.insert(K_REJECTED.to_string(), Value::from(rejected));
    out.insert(
        K_QUALITY.to_string(),
        to_value(&quality).unwrap_or(Value::Null),
    );
    out.insert(K_DECISIONS.to_string(), Value::Array(decisions));
    out.insert(K_WIDTH.to_string(), Value::from(w));
    out.insert(K_HEIGHT.to_string(), Value::from(h));
    out.insert(
        K_STACKED_SESSION_ID.to_string(),
        Value::String(final_sid.clone()),
    );
    out.insert(
        K_LOW_REJECTION_SESSION_ID.to_string(),
        Value::String(low_sid),
    );
    out.insert(
        K_HIGH_REJECTION_SESSION_ID.to_string(),
        Value::String(high_sid),
    );
    Ok((Some(final_sid), rev, Value::Object(out)))
}

/// Resolves an optional auxiliary channel image from either a named photo session or a layer index on `base_sid`.
///
/// # Arguments
/// - `&AgentEngine` - Engine state.
/// - `&str` - Fallback base photo session ID for layer-index lookups.
/// - `&Value` - Tool arguments object.
/// - `&str` - Session ID argument key.
/// - `&str` - Layer index argument key.
///
/// # Returns
/// `Result<Option<Rgba32FImage>, String>` - Cloned channel image when requested, or `None`.
fn resolve_optional_channel(
    engine: &AgentEngine,
    base_sid: &str,
    args: &Value,
    sid_key: &str,
    layer_key: &str,
) -> Result<Option<Rgba32FImage>, String> {
    if let Some(ch_sid) = opt_str(args, sid_key) {
        let doc: &Document = engine
            .photo_document(ch_sid)
            .ok_or_else(|| ERR_NO_SESSION.to_string())?;
        return Ok(Some(doc.render()));
    }
    if let Some(idx) = args
        .get(layer_key)
        .and_then(Value::as_u64)
        .map(|n: u64| n as usize)
    {
        let doc: &Document = engine
            .photo_document(base_sid)
            .ok_or_else(|| ERR_NOT_PHOTO.to_string())?;
        let layer: &Layer = doc
            .layers()
            .get(idx)
            .ok_or_else(|| ERR_LAYER_INDEX_OOB.to_string())?;
        return Ok(Some(layer.source_image().clone()));
    }
    Ok(None)
}

/// Blends narrowband Ha/OIII/SII and optional broadband RGB channels across `ShoHubble`, `HooBicolor`, `Foraxx`, or `HaRgbContinuum` palettes.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional base photo session ID.
/// - `&Value` - Arguments (`ha_session_id`, `oiii_session_id`, `sii_session_id`, `rgb_session_id`, `oiii_layer_index`, `sii_layer_index`, `rgb_layer_index`, `options`, `output_session_id`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Blended dimensions, palette and target session ID.
fn astro_blend_narrowband(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let opts: NarrowbandOptions = match args.get(K_OPTIONS) {
        Some(v) => validation::deserialize_with_defaults(v, K_OPTIONS)?,
        None => NarrowbandOptions::default(),
    };
    let base_sid: String = engine.resolve_session_id(sid)?;
    let ha_sid: &str = opt_str(args, K_HA_SESSION_ID).unwrap_or(base_sid.as_str());
    let ha_img: Rgba32FImage = {
        let doc: &Document = engine
            .photo_document(ha_sid)
            .ok_or_else(|| ERR_NOT_PHOTO.to_string())?;
        doc.active_image().clone()
    };
    let oiii_img: Option<Rgba32FImage> = resolve_optional_channel(
        engine,
        &base_sid,
        args,
        K_OIII_SESSION_ID,
        K_OIII_LAYER_INDEX,
    )?;
    let sii_img: Option<Rgba32FImage> =
        resolve_optional_channel(engine, &base_sid, args, K_SII_SESSION_ID, K_SII_LAYER_INDEX)?;
    let rgb_img: Option<Rgba32FImage> =
        resolve_optional_channel(engine, &base_sid, args, K_RGB_SESSION_ID, K_RGB_LAYER_INDEX)?;
    let blended: Rgba32FImage = Astro::blend_narrowband(
        &ha_img,
        oiii_img.as_ref(),
        sii_img.as_ref(),
        rgb_img.as_ref(),
        &opts,
    )?;
    let (w, h): (u32, u32) = blended.dimensions();
    let palette_val: Value = to_value(opts.get_palette()).unwrap_or(Value::Null);
    if let Some(target_sid) = opt_str(args, K_OUTPUT_SESSION) {
        let out_doc: Document = Document::new(blended)?;
        engine.check_session_budget(target_sid, sandbox::estimate_document_bytes(&out_doc))?;
        engine.attach_photo(target_sid.to_string(), out_doc);
        let mut out: Map<String, Value> = Map::new();
        out.insert(
            KEY_SESSION_ID.to_string(),
            Value::String(target_sid.to_string()),
        );
        out.insert(K_PALETTE.to_string(), palette_val);
        out.insert(K_WIDTH.to_string(), Value::from(w));
        out.insert(K_HEIGHT.to_string(), Value::from(h));
        return Ok((Some(target_sid.to_string()), 0, Value::Object(out)));
    }
    mutate_photo(engine, Some(&base_sid), |doc: &mut Document| {
        doc.edit(Edit::Filter(blended))?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_ACTIVE.to_string(), Value::from(doc.active()));
        out.insert(K_PALETTE.to_string(), palette_val);
        out.insert(K_WIDTH.to_string(), Value::from(w));
        out.insert(K_HEIGHT.to_string(), Value::from(h));
        Ok(Value::Object(out))
    })
}

/// Runs Dynamic Background Extraction (DBE) thin-plate spline sky modeling with atomic budget enforcement.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (optional `options`, optional `sky_model_session_id`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Corrected dimensions and optional sky model session ID.
fn astro_extract_background_dbe(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let opts: DbeOptions = match args.get(K_OPTIONS) {
        Some(v) => validation::deserialize_with_defaults(v, K_OPTIONS)?,
        None => DbeOptions::default(),
    };
    let sky_sid_opt: Option<String> = opt_str(args, K_SKY_MODEL_SESSION_ID).map(str::to_string);
    let src_sid: String = engine.resolve_session_id(sid)?;
    if sky_sid_opt.as_deref() == Some(src_sid.as_str()) {
        return Err(ERR_DUPLICATE_SKY_MODEL_ID.to_string());
    }
    let (corrected, sky_model): (Rgba32FImage, Rgba32FImage) = {
        let doc: &Document = engine
            .photo_document(&src_sid)
            .ok_or_else(|| ERR_NOT_PHOTO.to_string())?;
        Astro::extract_background_dbe(doc.active_image(), &opts)?
    };
    let (w, h): (u32, u32) = corrected.dimensions();
    let staged_sky: Option<(String, Document)> = if let Some(ref sky_sid) = sky_sid_opt {
        let sky_doc: Document = Document::new(sky_model)?;
        engine.check_session_budget(sky_sid, sandbox::estimate_document_bytes(&sky_doc))?;
        Some((sky_sid.clone(), sky_doc))
    } else {
        None
    };
    let (res_sid, rev, _): (Option<String>, u64, Value) =
        mutate_photo(engine, Some(&src_sid), |doc: &mut Document| {
            doc.edit(Edit::Filter(corrected))?;
            Ok(Value::Null)
        })?;
    if let Some((sky_sid, sky_doc)) = staged_sky {
        engine.attach_photo(sky_sid, sky_doc);
        engine.set_active_session(Some(src_sid));
    }
    let mut out: Map<String, Value> = Map::new();
    out.insert(K_WIDTH.to_string(), Value::from(w));
    out.insert(K_HEIGHT.to_string(), Value::from(h));
    out.insert(
        K_MODE.to_string(),
        to_value(opts.get_mode()).unwrap_or(Value::Null),
    );
    if let Some(sky_sid) = sky_sid_opt {
        out.insert(K_SKY_MODEL_SESSION_ID.to_string(), Value::String(sky_sid));
    }
    Ok((res_sid, rev, Value::Object(out)))
}

/// Applies non-destructive nebula-preserving morphological star reduction to the active layer.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (optional `options`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Applied star reduction parameters.
fn astro_reduce_stars_morph(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let opts: StarReduceOptions = match args.get(K_OPTIONS) {
        Some(v) => validation::deserialize_with_defaults(v, K_OPTIONS)?,
        None => StarReduceOptions::default(),
    };
    mutate_photo(engine, sid, |doc: &mut Document| {
        let reduced: Rgba32FImage = Astro::reduce_stars_morph(doc.active_image(), &opts)?;
        doc.edit(Edit::Filter(reduced))?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_ACTIVE.to_string(), Value::from(doc.active()));
        out.insert(K_AMOUNT.to_string(), Value::from(opts.get_amount()));
        out.insert(K_RADIUS.to_string(), Value::from(opts.get_radius()));
        Ok(Value::Object(out))
    })
}

/// Restores clipped star-core chromaticity and circularizes elongated stars on the active layer.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (optional `options`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Applied star core repair confirmation.
fn astro_repair_star_cores(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let opts: StarRepairOptions = match args.get(K_OPTIONS) {
        Some(v) => validation::deserialize_with_defaults(v, K_OPTIONS)?,
        None => StarRepairOptions::default(),
    };
    mutate_photo(engine, sid, |doc: &mut Document| {
        let repaired: Rgba32FImage = Astro::repair_star_cores(doc.active_image(), &opts)?;
        doc.edit(Edit::Filter(repaired))?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_ACTIVE.to_string(), Value::from(doc.active()));
        Ok(Value::Object(out))
    })
}

/// Applies frequency-domain FFT Wiener PSF deconvolution with optional empirical Moffat PSF estimation.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`estimate_psf`, `psf_detect_sigma`, `options`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Deconvolution confirmation and optional estimated PSF.
fn astro_deconvolve_wiener_psf(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let estimate_psf: bool = opt_bool(args, K_ESTIMATE_PSF, false);
    let detect_sigma: f32 = opt_f32(args, K_PSF_DETECT_SIGMA, 3.5);
    let mut opts: WienerDeconvolveOptions = match args.get(K_OPTIONS) {
        Some(v) => validation::deserialize_with_defaults(v, K_OPTIONS)?,
        None => WienerDeconvolveOptions::default(),
    };
    mutate_photo(engine, sid, |doc: &mut Document| {
        let mut est_json: Option<Value> = None;
        if estimate_psf
            && opts.try_get_psf().is_none()
            && let Ok(psf) = Astro::estimate_moffat_psf(doc.active_image(), detect_sigma)
        {
            let psf_val: Value = to_value(&psf).unwrap_or(Value::Null);
            let _: &mut WienerDeconvolveOptions = opts.set_psf(Some(psf));
            est_json = Some(psf_val);
        }
        let res: Rgba32FImage = Astro::deconvolve_wiener_psf(doc.active_image(), &opts)?;
        doc.edit(Edit::Filter(res))?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_ACTIVE.to_string(), Value::from(doc.active()));
        out.insert(K_PSF_SIGMA.to_string(), Value::from(opts.get_psf_sigma()));
        if let Some(pv) = est_json {
            out.insert(K_ESTIMATED_PSF.to_string(), pv);
        }
        Ok(Value::Object(out))
    })
}

/// Aligns the active photo layer to a reference session via FFT phase correlation surface registration.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional target session ID.
/// - `&Value` - Arguments (`reference_session_id`, optional `filter`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Subpixel translation `(dx, dy)` and correlation `score`.
fn astro_align_surface_fft(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let ref_sid: &str = req_str(args, K_REF_SESSION_ID)?;
    let filter: ResampleFilter = parse_filter(opt_str(args, K_FILTER));
    let ref_img: Rgba32FImage = engine
        .photo_document(ref_sid)
        .ok_or_else(|| ERR_NO_SESSION.to_string())?
        .render();
    mutate_photo(engine, sid, |doc: &mut Document| {
        let (aligned, dx, dy, score): (Rgba32FImage, f32, f32, f32) =
            Astro::align_surface_fft(&ref_img, doc.active_image(), filter)?;
        doc.edit(Edit::Filter(aligned))?;
        let mut out: Map<String, Value> = Map::new();
        out.insert("dx".to_string(), Value::from(dx));
        out.insert("dy".to_string(), Value::from(dy));
        out.insert(K_SCORE_FFT.to_string(), Value::from(score));
        Ok(Value::Object(out))
    })
}

/// Compresses bright nebula/galaxy cores via multi-scale HDR Multiscale Transform on the active layer.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (optional `options`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Applied HDRMT summary.
fn astro_hdr_multiscale_transform(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let opts: HdrMtOptions = match args.get(K_OPTIONS) {
        Some(v) => validation::deserialize_with_defaults(v, K_OPTIONS)?,
        None => HdrMtOptions::default(),
    };
    mutate_photo(engine, sid, |doc: &mut Document| {
        let res: Rgba32FImage = Astro::hdr_multiscale_transform(doc.active_image(), &opts)?;
        doc.edit(Edit::Filter(res))?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_ACTIVE.to_string(), Value::from(doc.active()));
        out.insert(K_LAYERS.to_string(), Value::from(opts.get_layers()));
        out.insert(K_ITERATIONS.to_string(), Value::from(opts.get_iterations()));
        out.insert(K_AMOUNT.to_string(), Value::from(opts.get_amount()));
        Ok(Value::Object(out))
    })
}

/// Reprojects and feather-blends multiple WCS-solved photo sessions into a new sky mosaic session.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `&Value` - Arguments (`panels`, optional `options`, `output_session_id`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - New mosaic session ID, dimensions and output WCS.
fn astro_reproject_wcs_mosaic(
    engine: &mut AgentEngine,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let raw_panels: &Vec<Value> = args
        .get(K_PANELS)
        .and_then(Value::as_array)
        .ok_or_else(|| format!("{ERR_MISSING_ARG}: {K_PANELS}"))?;
    if raw_panels.is_empty() {
        return Err(ERR_EMPTY_WCS_PANELS.to_string());
    }
    let opts: WcsMosaicOptions = match args.get(K_OPTIONS) {
        Some(v) => validation::deserialize_with_defaults(v, K_OPTIONS)?,
        None => WcsMosaicOptions::default(),
    };
    let mut owned: Vec<(Rgba32FImage, WcsSolution)> = Vec::with_capacity(raw_panels.len());
    for (idx, item) in raw_panels.iter().enumerate() {
        let psid: &str = req_str(item, KEY_SESSION_ID)?;
        let raw_wcs: &Value = item
            .get(K_WCS)
            .ok_or_else(|| format!("{ERR_MISSING_ARG}: {K_PANELS}[{idx}].{K_WCS}"))?;
        let wcs: WcsSolution =
            validation::deserialize_with_defaults(raw_wcs, &format!("{K_PANELS}[{idx}].{K_WCS}"))?;
        let img: Rgba32FImage = engine
            .photo_document(psid)
            .ok_or_else(|| ERR_NO_SESSION.to_string())?
            .render();
        owned.push((img, wcs));
    }
    let refs: Vec<(&Rgba32FImage, &WcsSolution)> = owned
        .iter()
        .map(|(img, wcs): &(Rgba32FImage, WcsSolution)| (img, wcs))
        .collect();
    let (mosaic, out_wcs): (Rgba32FImage, WcsSolution) = Astro::reproject_wcs_mosaic(&refs, &opts)?;
    let (w, h): (u32, u32) = mosaic.dimensions();
    let new_doc: Document = Document::new(mosaic)?;
    let target_sid: String = opt_str(args, K_OUTPUT_SESSION)
        .map(str::to_string)
        .unwrap_or_else(|| engine.allocate_session_id(PREFIX_PHOTO_SESSION));
    engine.check_session_budget(&target_sid, sandbox::estimate_document_bytes(&new_doc))?;
    engine.attach_photo(target_sid.clone(), new_doc);
    let mut out: Map<String, Value> = Map::new();
    out.insert(
        KEY_SESSION_ID.to_string(),
        Value::String(target_sid.clone()),
    );
    out.insert(K_WIDTH.to_string(), Value::from(w));
    out.insert(K_HEIGHT.to_string(), Value::from(h));
    out.insert(K_PANEL_COUNT.to_string(), Value::from(owned.len()));
    out.insert(
        K_OUTPUT_WCS.to_string(),
        to_value(&out_wcs).unwrap_or(Value::Null),
    );
    Ok((Some(target_sid), 0, Value::Object(out)))
}

/// Projects celestial sky catalog entries through a FITS WCS TAN+SIP solution into image pixel coordinates.
///
/// # Arguments
/// - `&Value` - Arguments (`wcs`, `width`, `height`, `entries`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Projected [`AnnotatedObject`] list and in-bounds count.
fn astro_project_catalog_objects(args: &Value) -> Result<(Option<String>, u64, Value), String> {
    let raw_wcs: &Value = args
        .get(K_WCS)
        .ok_or_else(|| format!("{ERR_MISSING_ARG}: {K_WCS}"))?;
    let wcs: WcsSolution = validation::deserialize_with_defaults(raw_wcs, K_WCS)?;
    let width: u32 = req_u32(args, K_WIDTH)?;
    let height: u32 = req_u32(args, K_HEIGHT)?;
    let raw_entries: &Vec<Value> = args
        .get(K_ENTRIES)
        .and_then(Value::as_array)
        .ok_or_else(|| format!("{ERR_MISSING_ARG}: {K_ENTRIES}"))?;
    let mut entries: Vec<SkyCatalogEntry> = Vec::with_capacity(raw_entries.len());
    for (idx, item) in raw_entries.iter().enumerate() {
        let entry: SkyCatalogEntry =
            validation::deserialize_with_defaults(item, &format!("{K_ENTRIES}[{idx}]"))?;
        entries.push(entry);
    }
    let objects: Vec<AnnotatedObject> =
        Astro::project_catalog_objects(&wcs, width, height, &entries)?;
    let in_bounds: usize = objects
        .iter()
        .filter(|o: &&AnnotatedObject| o.get_in_bounds())
        .count();
    let mut out: Map<String, Value> = Map::new();
    out.insert(K_COUNT.to_string(), Value::from(objects.len()));
    out.insert(K_IN_BOUNDS_COUNT.to_string(), Value::from(in_bounds));
    out.insert(
        K_OBJECTS.to_string(),
        to_value(&objects).unwrap_or(Value::Null),
    );
    Ok((None, 0, Value::Object(out)))
}

/// Transforms pixel coordinates to J2000 `(RA, Dec)` or sky coordinates to pixels using a FITS WCS solution.
///
/// # Arguments
/// - `&Value` - Arguments (`wcs`, `direction`, `points`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Transformed coordinate pairs.
fn astro_wcs_transform(args: &Value) -> Result<(Option<String>, u64, Value), String> {
    let raw_wcs: &Value = args
        .get(K_WCS)
        .ok_or_else(|| format!("{ERR_MISSING_ARG}: {K_WCS}"))?;
    let wcs: WcsSolution = validation::deserialize_with_defaults(raw_wcs, K_WCS)?;
    let direction: &str = req_str(args, K_DIRECTION)?;
    let raw_pts: &Value = args
        .get(K_POINTS)
        .ok_or_else(|| format!("{ERR_MISSING_ARG}: {K_POINTS}"))?;
    let pts: Vec<[f64; 2]> = validation::deserialize_at(raw_pts, K_POINTS)?;
    let mut converted: Vec<Value> = Vec::with_capacity(pts.len());
    for [a, b] in pts {
        let (x, y): (f64, f64) = match direction {
            V_PIXEL_TO_SKY => Astro::wcs_pixel_to_sky(&wcs, a, b)?,
            V_SKY_TO_PIXEL => Astro::wcs_sky_to_pixel(&wcs, a, b)?,
            other => return Err(format!("{ERR_INVALID_ARG}: {other}")),
        };
        converted.push(Value::Array(vec![Value::from(x), Value::from(y)]));
    }
    let mut out: Map<String, Value> = Map::new();
    out.insert(
        K_DIRECTION.to_string(),
        Value::String(direction.to_string()),
    );
    out.insert(K_COUNT.to_string(), Value::from(converted.len()));
    out.insert(K_POINTS.to_string(), Value::Array(converted));
    Ok((None, 0, Value::Object(out)))
}

/// Estimates the empirical elliptical Moffat PSF from unsaturated field stars without mutating the document.
///
/// # Arguments
/// - `&AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (optional `sigma`, `include_kernel`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Serialized [`MoffatPsf`] JSON.
fn astro_estimate_psf(
    engine: &AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let sigma: f32 = opt_f32(args, K_SIGMA, 3.5);
    let include_kernel: bool = opt_bool(args, K_INCLUDE_KERNEL, true);
    read_photo(engine, sid, |doc: &Document| {
        let psf: MoffatPsf = Astro::estimate_moffat_psf(doc.active_image(), sigma)?;
        let mut psf_val: Value = to_value(&psf).unwrap_or(Value::Null);
        if !include_kernel && let Some(obj) = psf_val.as_object_mut() {
            let _: Option<Value> = obj.remove(K_KERNEL);
        }
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_PSF.to_string(), psf_val);
        Ok(Value::Object(out))
    })
}
