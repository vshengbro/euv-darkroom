use super::*;

/// Dispatches all 12 astronomical stacking, drizzle, deconvolution, wavelet, star metrics, comet, derotation and calibration tools.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `&str` - Tool name.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Tool arguments.
///
/// # Returns
/// `Option<DispatchOutcome>` - Dispatched result when handled.
pub(crate) fn dispatch_astro(
    engine: &mut AgentEngine,
    tool: &str,
    sid: Option<&str>,
    args: &Value,
) -> Option<DispatchOutcome> {
    match tool {
        TOOL_ASTRO_STACK => Some(astro_stack(engine, sid, args)),
        TOOL_ASTRO_ANALYZE => Some(astro_analyze(engine, sid, args)),
        TOOL_ASTRO_ALIGN => Some(astro_align(engine, sid, args)),
        TOOL_ASTRO_DRIZZLE => Some(astro_drizzle(engine, sid, args)),
        TOOL_ASTRO_DECONVOLVE => Some(astro_deconvolve(engine, sid, args)),
        TOOL_ASTRO_WAVELETS => Some(astro_wavelets(engine, sid, args)),
        TOOL_ASTRO_STAR_MASK => Some(astro_star_mask(engine, sid, args)),
        TOOL_ASTRO_MEASURE_STARS => Some(astro_measure_stars(engine, sid, args)),
        TOOL_ASTRO_STACK_COMET => Some(astro_stack_comet(engine, sid, args)),
        TOOL_ASTRO_DEROTATE_PLANET => Some(astro_derotate_planet(engine, sid, args)),
        TOOL_ASTRO_BUILD_MASTER => Some(astro_build_master(engine, sid, args)),
        TOOL_ASTRO_RGB_DISPERSION => Some(astro_rgb_dispersion(engine, sid, args)),
        _ => None,
    }
}

/// Registers, selects and combines all layers in the photo document into a new stacked layer.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Tool arguments (`options`, `use_selection`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Stacking diagnostics summary.
fn astro_stack(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let opts: StackOptions = match args.get(K_OPTIONS) {
        Some(v) => from_value(v.clone()).map_err(|_| ERR_INVALID_ARG.to_string())?,
        None => StackOptions::default(),
    };
    let use_sel: bool = opt_bool(args, K_USE_SELECTION, false);
    mutate_photo(engine, sid, |doc: &mut Document| {
        let refs: Vec<&Rgba32FImage> = doc.images();
        if refs.is_empty() {
            return Err(ERR_NEED_LAYERS.to_string());
        }
        let result: StackResult = if use_sel {
            if let Some(weights) = doc.selection() {
                Astro::stack_in_selection(&refs, &opts, weights)?
            } else {
                Astro::stack(&refs, &opts)?
            }
        } else {
            Astro::stack(&refs, &opts)?
        };
        let used: usize = result.get_used();
        let rejected: usize = result.get_rejected();
        let quality: Vec<f32> = result.get_quality().clone();
        let decisions: Vec<FrameDecision> = result.get_decisions().clone();
        let offsets: Vec<Offset> = result.get_offsets().clone();
        doc.edit(Edit::Stack(
            K_DEFAULT_STACK_NAME.to_string(),
            result.into_image(),
        ))?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_USED.to_string(), Value::from(used));
        out.insert(K_REJECTED.to_string(), Value::from(rejected));
        out.insert(
            K_QUALITY.to_string(),
            to_value(&quality).unwrap_or(Value::Null),
        );
        out.insert(
            K_DECISIONS.to_string(),
            to_value(&decisions).unwrap_or(Value::Null),
        );
        out.insert(
            K_OFFSETS.to_string(),
            to_value(&offsets).unwrap_or(Value::Null),
        );
        Ok(Value::Object(out))
    })
}

/// Analyzes subframe sharpness, decisions and offsets without modifying pixels.
///
/// # Arguments
/// - `&AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Tool arguments (`options`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Per-frame diagnostics JSON.
fn astro_analyze(
    engine: &AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let opts: StackOptions = match args.get(K_OPTIONS) {
        Some(v) => from_value(v.clone()).map_err(|_| ERR_INVALID_ARG.to_string())?,
        None => StackOptions::default(),
    };
    read_photo(engine, sid, |doc: &Document| {
        let refs: Vec<&Rgba32FImage> = doc.images();
        let report: StackResult<()> = Astro::analyze_stack(&refs, &opts)?;
        to_value(&report).map_err(|_| ERR_INVALID_ARG.to_string())
    })
}

/// Aligns all document layers to the reference frame using Planet, Stars or Surface registration.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Tool arguments (`mode`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Count of aligned layers.
fn astro_align(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let mode: Registration = parse_registration(opt_str(args, K_MODE));
    mutate_photo(engine, sid, |doc: &mut Document| {
        let refs: Vec<&Rgba32FImage> = doc.images();
        let aligned: Vec<Rgba32FImage> = Astro::align(&refs, mode)?;
        let count: usize = aligned.len();
        doc.edit(Edit::Align(aligned))?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_ALIGNED_COUNT.to_string(), Value::from(count));
        Ok(Value::Object(out))
    })
}

/// Runs 2x or 3x subpixel Drizzle supersampling across document layers.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional source session ID.
/// - `&Value` - Tool arguments (`options`, optional `output_session_id`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Resulting session ID and dimensions.
fn astro_drizzle(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let opts: DrizzleOptions = match args.get(K_OPTIONS) {
        Some(v) => from_value(v.clone()).map_err(|_| ERR_INVALID_ARG.to_string())?,
        None => DrizzleOptions::default(),
    };
    let output_sid_opt: Option<String> = opt_str(args, K_OUTPUT_SESSION).map(str::to_string);
    let src_sid: String = engine.resolve_session_id(sid)?;
    let drizzled: Rgba32FImage = {
        let doc: &Document = engine
            .photo_document(&src_sid)
            .ok_or_else(|| ERR_NOT_PHOTO.to_string())?;
        let refs: Vec<&Rgba32FImage> = doc.images();
        Astro::drizzle(&refs, &opts)?
    };
    let (w, h): (u32, u32) = drizzled.dimensions();
    let new_doc: Document = Document::new(drizzled)?;
    let target_sid: String =
        output_sid_opt.unwrap_or_else(|| engine.allocate_session_id(PREFIX_PHOTO_SESSION));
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

/// Applies Richardson-Lucy PSF deconvolution to the active layer.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Tool arguments (`options`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Deconvolution summary.
fn astro_deconvolve(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let opts: DeconvolveOptions = match args.get(K_OPTIONS) {
        Some(v) => from_value(v.clone()).map_err(|_| ERR_INVALID_ARG.to_string())?,
        None => DeconvolveOptions::default(),
    };
    mutate_photo(engine, sid, |doc: &mut Document| {
        let out_img: Rgba32FImage = Astro::deconvolve_rl(doc.active_image(), &opts)?;
        doc.edit(Edit::Filter(out_img))?;
        to_value(opts).map_err(|_| ERR_INVALID_ARG.to_string())
    })
}

/// Applies 6-scale B3 à-trous wavelets in RGB, Luma, or OKLab hue-preserving mode.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Tool arguments (`gains`, optional `mode`, `noise`, `guard`, `denoise`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Wavelet mode confirmation.
fn astro_wavelets(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let raw_gains: &Value = args
        .get(K_GAINS)
        .ok_or_else(|| format!("{ERR_MISSING_ARG}: {K_GAINS}"))?;
    let gains: [f32; 6] = from_value(raw_gains.clone()).map_err(|_| ERR_INVALID_ARG.to_string())?;
    let noise: [f32; 6] = match args.get(K_NOISE) {
        Some(v) => from_value(v.clone()).map_err(|_| ERR_INVALID_ARG.to_string())?,
        None => [0.0; 6],
    };
    let guard: f32 = opt_f32(args, K_GUARD, 0.5);
    let denoise: f32 = opt_f32(args, K_DENOISE, 0.0);
    let mode: String = opt_str(args, K_MODE)
        .unwrap_or(V_OKLAB)
        .to_ascii_lowercase();
    mutate_photo(engine, sid, |doc: &mut Document| {
        let out_img: Rgba32FImage = match mode.as_str() {
            V_LUMA => Astro::luma_wavelets(doc.active_image(), gains, noise, guard)?,
            V_OKLAB => Astro::luma_wavelets_oklab(doc.active_image(), gains, noise, guard)?,
            _ => Astro::wavelets(doc.active_image(), gains, denoise),
        };
        doc.edit(Edit::Filter(out_img))?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_MODE.to_string(), Value::String(mode));
        Ok(Value::Object(out))
    })
}

/// Detects compact stars and installs a star protection selection mask.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Tool arguments (`sigma`, `radius`, `feather`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Detected star count.
fn astro_star_mask(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let sigma: f32 = opt_f32(args, K_SIGMA, 5.0);
    let radius: f32 = opt_f32(args, K_RADIUS, 3.0);
    let feather: f32 = opt_f32(args, K_FEATHER, 2.0);
    mutate_photo(engine, sid, |doc: &mut Document| {
        let (weights, count): (Vec<f32>, usize) =
            Astro::star_mask(doc.active_image(), sigma, radius, feather)?;
        doc.edit(Edit::Coverage(weights, false))?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_STAR_COUNT.to_string(), Value::from(count));
        Ok(Value::Object(out))
    })
}

/// Measures star centroids, FWHM, HFR, eccentricity, flux and sky noise.
///
/// # Arguments
/// - `&AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Tool arguments (`sigma`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Serialized `StarFieldReport`.
fn astro_measure_stars(
    engine: &AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let sigma: f32 = opt_f32(args, K_SIGMA, 5.0);
    read_photo(engine, sid, |doc: &Document| {
        let report: StarFieldReport = Astro::measure_stars(doc.active_image(), sigma)?;
        to_value(&report).map_err(|_| ERR_INVALID_ARG.to_string())
    })
}

/// Runs dual-pass star + comet stacking across document layers.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Tool arguments (`options`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Stacked layer confirmation.
fn astro_stack_comet(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let raw: &Value = args
        .get(K_OPTIONS)
        .ok_or_else(|| format!("{ERR_MISSING_ARG}: {K_OPTIONS}"))?;
    let opts: CometOptions = from_value(raw.clone()).map_err(|_| ERR_INVALID_ARG.to_string())?;
    mutate_photo(engine, sid, |doc: &mut Document| {
        let refs: Vec<&Rgba32FImage> = doc.images();
        let count: usize = refs.len();
        let stacked: Rgba32FImage = Astro::stack_comet(&refs, &opts)?;
        doc.edit(Edit::Stack(K_DEFAULT_STACK_NAME.to_string(), stacked))?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_SOURCE_COUNT.to_string(), Value::from(count));
        Ok(Value::Object(out))
    })
}

/// Runs spherical planetary derotation across timestamped document layers.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Tool arguments (`options`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Derotated layer confirmation.
fn astro_derotate_planet(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let raw: &Value = args
        .get(K_OPTIONS)
        .ok_or_else(|| format!("{ERR_MISSING_ARG}: {K_OPTIONS}"))?;
    let opts: DerotationOptions =
        from_value(raw.clone()).map_err(|_| ERR_INVALID_ARG.to_string())?;
    mutate_photo(engine, sid, |doc: &mut Document| {
        let refs: Vec<&Rgba32FImage> = doc.images();
        let count: usize = refs.len();
        let derotated: Rgba32FImage = Astro::derotate_planet(&refs, &opts)?;
        doc.edit(Edit::Stack(K_DEFAULT_STACK_NAME.to_string(), derotated))?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_SOURCE_COUNT.to_string(), Value::from(count));
        Ok(Value::Object(out))
    })
}

/// Builds a Master Bias, Master Dark, or unit-normalized Master Flat frame from document layers.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Tool arguments (`kind`, optional `combine`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Master frame confirmation.
fn astro_build_master(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let kind_raw: &str = req_str(args, K_KIND)?;
    let kind: MasterKind = match kind_raw.to_ascii_lowercase().as_str() {
        V_BIAS => MasterKind::Bias,
        V_DARK => MasterKind::Dark,
        V_FLAT => MasterKind::Flat,
        _ => return Err(format!("{ERR_INVALID_ARG}: {kind_raw}")),
    };
    let combine: Combine = parse_combine(opt_str(args, K_COMBINE));
    mutate_photo(engine, sid, |doc: &mut Document| {
        let refs: Vec<&Rgba32FImage> = doc.images();
        let count: usize = refs.len();
        let master: Rgba32FImage = Astro::build_master(&refs, kind, combine)?;
        doc.edit(Edit::Stack(kind_raw.to_string(), master))?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_KIND.to_string(), Value::String(kind_raw.to_string()));
        out.insert(K_SOURCE_COUNT.to_string(), Value::from(count));
        Ok(Value::Object(out))
    })
}

/// Measures and optionally corrects atmospheric RGB dispersion relative to green.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Tool arguments (`apply`, optional `offsets`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Measured or applied `[red_dx, red_dy, blue_dx, blue_dy]`.
fn astro_rgb_dispersion(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let apply: bool = opt_bool(args, K_APPLY, false);
    let manual: Option<[f32; 4]> = match args.get(K_OFFSETS) {
        Some(v) => Some(from_value(v.clone()).map_err(|_| ERR_INVALID_ARG.to_string())?),
        None => None,
    };
    if apply {
        mutate_photo(engine, sid, |doc: &mut Document| {
            let offsets: [f32; 4] = match manual {
                Some(o) => o,
                None => Astro::measure_rgb(doc.active_image())?,
            };
            let shifted: Rgba32FImage = Astro::shift_rgb(doc.active_image(), offsets)?;
            doc.edit(Edit::Filter(shifted))?;
            let mut out: Map<String, Value> = Map::new();
            out.insert(
                K_OFFSETS.to_string(),
                to_value(offsets).unwrap_or(Value::Null),
            );
            Ok(Value::Object(out))
        })
    } else {
        read_photo(engine, sid, |doc: &Document| {
            let offsets: [f32; 4] = match manual {
                Some(o) => o,
                None => Astro::measure_rgb(doc.active_image())?,
            };
            let mut out: Map<String, Value> = Map::new();
            out.insert(
                K_OFFSETS.to_string(),
                to_value(offsets).unwrap_or(Value::Null),
            );
            Ok(Value::Object(out))
        })
    }
}
