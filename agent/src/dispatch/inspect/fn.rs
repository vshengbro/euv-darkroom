use super::*;

/// Dispatches system capability discovery and all 8 multi-dimensional inspection and visual QA tools.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `&str` - Tool identifier.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Tool arguments.
///
/// # Returns
/// `Option<DispatchOutcome>` - Dispatched result when handled.
pub(crate) fn dispatch_inspect(
    engine: &mut AgentEngine,
    tool: &str,
    sid: Option<&str>,
    args: &Value,
) -> Option<DispatchOutcome> {
    match tool {
        TOOL_SYSTEM_CAPABILITIES => Some(Ok(system_capabilities())),
        TOOL_INSPECT_SUMMARY => Some(inspect_summary(engine, sid)),
        TOOL_INSPECT_SCOPES => Some(inspect_scopes(engine, sid, args)),
        TOOL_INSPECT_PROBE_COLOR => Some(inspect_probe_color(engine, sid, args)),
        TOOL_INSPECT_LIGHT_METER => Some(inspect_light_meter(engine, sid)),
        TOOL_INSPECT_COVERAGE => Some(inspect_coverage(engine, sid)),
        TOOL_INSPECT_METADATA => Some(inspect_metadata(engine, args)),
        TOOL_INSPECT_PREVIEW_IMAGE => Some(inspect_preview_image(engine, sid, args)),
        TOOL_INSPECT_COMPARE_SNAPSHOTS => Some(inspect_compare_snapshots(engine, sid, args)),
        _ => None,
    }
}

/// Returns complete Darkroom engine capabilities, supported blend modes, combiners, color spaces and codecs.
///
/// # Returns
/// `(Option<String>, u64, Value)` - Capability descriptor JSON.
fn system_capabilities() -> (Option<String>, u64, Value) {
    let blends: Vec<Value> = BlendMode::all()
        .iter()
        .map(|b: &BlendMode| Value::String(b.key().to_string()))
        .collect();
    let combiners: Vec<Value> = vec![
        Value::String(V_MEAN.to_string()),
        Value::String(V_SIGMA.to_string()),
        Value::String(V_MEDIAN.to_string()),
        Value::String(V_MAXIMUM.to_string()),
        Value::String(V_TRAIL.to_string()),
        Value::String(V_WINSORIZED.to_string()),
        Value::String(V_KAPPA_SIGMA.to_string()),
        Value::String(V_LINEAR_FIT.to_string()),
        Value::String(V_WEIGHTED_MEAN.to_string()),
    ];
    let spaces: Vec<Value> = vec![
        Value::String(K_LINEAR_SRGB.to_string()),
        Value::String(K_DISPLAY_P3.to_string()),
        Value::String(K_ADOBE_RGB.to_string()),
        Value::String(K_ACES_CG.to_string()),
        Value::String(K_REC_2020.to_string()),
    ];
    let codecs: Vec<Value> = vec![
        Value::String(K_H264.to_string()),
        Value::String(K_H265.to_string()),
        Value::String("vp9".to_string()),
        Value::String(K_PRORES.to_string()),
        Value::String("gif".to_string()),
        Value::String(K_PNG_SEQ.to_string()),
    ];
    let mut out: Map<String, Value> = Map::new();
    out.insert(
        K_ENGINE.to_string(),
        Value::String(MCP_SERVER_NAME.to_string()),
    );
    out.insert(
        KEY_VERSION.to_string(),
        Value::String(MCP_SERVER_VERSION.to_string()),
    );
    out.insert(
        K_TOOL_COUNT.to_string(),
        Value::from(ToolCatalog::all().len()),
    );
    out.insert(K_BLEND_MODES.to_string(), Value::Array(blends));
    out.insert(K_STACK_COMBINERS.to_string(), Value::Array(combiners));
    out.insert(K_COLOR_SPACES.to_string(), Value::Array(spaces));
    out.insert(K_VIDEO_CODECS.to_string(), Value::Array(codecs));
    (None, 0, Value::Object(out))
}

/// Returns a complete structural summary of the target photo or video session.
///
/// # Arguments
/// - `&AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Detailed session summary JSON.
fn inspect_summary(
    engine: &AgentEngine,
    sid: Option<&str>,
) -> Result<(Option<String>, u64, Value), String> {
    let target_sid: String = engine.resolve_session_id(sid)?;
    let entry: &SessionEntry = engine
        .get_sessions()
        .get(&target_sid)
        .ok_or_else(|| ERR_NO_SESSION.to_string())?;
    let rev: u64 = entry.get_revision();
    let mut out: Map<String, Value> = Map::new();
    out.insert(
        KEY_SESSION_ID.to_string(),
        Value::String(target_sid.clone()),
    );
    out.insert(K_REVISION.to_string(), Value::from(rev));
    out.insert(K_DIRTY.to_string(), Value::Bool(entry.is_dirty()));
    out.insert(
        K_CHECKPOINT_COUNT.to_string(),
        Value::from(entry.get_checkpoints().len()),
    );
    match entry.get_payload() {
        SessionPayload::Photo(doc) => {
            let (w, h): (u32, u32) = doc.active_image().dimensions();
            let history: Vec<Value> = doc
                .history_entries()
                .iter()
                .map(|s: &String| Value::String(s.clone()))
                .collect();
            let channels: Vec<Value> = doc
                .saved_channels()
                .into_iter()
                .map(Value::String)
                .collect();
            out.insert(K_KIND.to_string(), Value::String(K_PHOTO.to_string()));
            out.insert(K_WIDTH.to_string(), Value::from(w));
            out.insert(K_HEIGHT.to_string(), Value::from(h));
            out.insert(K_ACTIVE.to_string(), Value::from(doc.active()));
            out.insert(
                K_HAS_SELECTION.to_string(),
                Value::Bool(doc.selection().is_some()),
            );
            out.insert(K_LAYERS.to_string(), photo::layers_json(doc));
            out.insert(K_HISTORY.to_string(), Value::Array(history));
            out.insert(K_CHANNELS.to_string(), Value::Array(channels));
        }
        SessionPayload::Video(vs) => {
            let proj: &TimelineProject = vs.get_project();
            out.insert(K_KIND.to_string(), Value::String(K_VIDEO.to_string()));
            out.insert(K_WIDTH.to_string(), Value::from(proj.get_width()));
            out.insert(K_HEIGHT.to_string(), Value::from(proj.get_height()));
            out.insert("fps".to_string(), Value::from(proj.get_fps()));
            out.insert(
                K_PLAYHEAD_SEC.to_string(),
                Value::from(proj.get_playhead_sec()),
            );
            out.insert(K_DURATION_SEC.to_string(), Value::from(proj.duration_sec()));
            out.insert(
                K_TRACK_COUNT.to_string(),
                Value::from(proj.get_video_tracks().len()),
            );
            out.insert(
                K_AUDIO_TRACK_COUNT.to_string(),
                Value::from(proj.get_audio_tracks().len()),
            );
            out.insert(K_PROJECT.to_string(), to_value(proj).unwrap_or(Value::Null));
        }
    }
    Ok((Some(target_sid), rev, Value::Object(out)))
}

/// Computes full multi-dimensional image or video-frame scopes (histogram, waveform, parade, vectorscope, zones).
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Tool arguments (`scope_width`, `scope_height`, `vectorscope_size`, optional `time_sec`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Serialized `ImageScopes`.
fn inspect_scopes(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let sw: usize = opt_u32(args, K_SCOPE_WIDTH, 128).clamp(16, 512) as usize;
    let sh: usize = opt_u32(args, K_SCOPE_HEIGHT, 64).clamp(16, 256) as usize;
    let vsize: usize = opt_u32(args, K_VECTORSCOPE_SIZE, 64).clamp(16, 256) as usize;
    let time_opt: Option<f64> = args.get(K_TIME_SEC).and_then(Value::as_f64);
    let (target_sid, rev, img): (String, u64, Rgba32FImage) =
        render_snapshot_image(engine, sid, None, time_opt)?;
    let scopes: ImageScopes = Develop::compute_scopes(&img, sw, sh, vsize);
    let val: Value = to_value(&scopes).map_err(|_| ERR_INVALID_ARG.to_string())?;
    Ok((Some(target_sid), rev, val))
}

/// Probes complete multi-space color telemetry (Linear, sRGB8/16, Hex, HSL, HSV, Lab, OKLab, CMYK, EV) at `(x, y)`.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Tool arguments (`x`, `y`, optional `radius`, `time_sec`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Serialized `ColorSample`.
fn inspect_probe_color(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let x: u32 = req_u32(args, "x")?;
    let y: u32 = req_u32(args, "y")?;
    let radius: u32 = opt_u32(args, K_RADIUS, 0);
    let time_opt: Option<f64> = args.get(K_TIME_SEC).and_then(Value::as_f64);
    let (target_sid, rev, img): (String, u64, Rgba32FImage) =
        render_snapshot_image(engine, sid, None, time_opt)?;
    let sample: ColorSample =
        Develop::probe_color(&img, x, y, radius).ok_or_else(|| ERR_NO_PIXEL.to_string())?;
    let val: Value = to_value(&sample).map_err(|_| ERR_INVALID_ARG.to_string())?;
    let mut out: Map<String, Value> = Map::new();
    out.insert("x".to_string(), Value::from(x));
    out.insert("y".to_string(), Value::from(y));
    out.insert(K_SAMPLE.to_string(), val);
    Ok((Some(target_sid), rev, Value::Object(out)))
}

/// Computes linear region metering stats for canvas and active selection on a photo session.
///
/// # Arguments
/// - `&AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Canvas and selection metering JSON.
fn inspect_light_meter(
    engine: &AgentEngine,
    sid: Option<&str>,
) -> Result<(Option<String>, u64, Value), String> {
    read_photo(engine, sid, |doc: &Document| {
        let meter: LightMeter = doc.meter();
        let mut out: Map<String, Value> = Map::new();
        out.insert(
            K_CANVAS.to_string(),
            meter.get_canvas().map_or(Value::Null, light_stats_json),
        );
        out.insert(
            K_SELECTION.to_string(),
            meter.get_selection().map_or(Value::Null, light_stats_json),
        );
        Ok(Value::Object(out))
    })
}

/// Computes exact coverage geometry for selection, active layer alpha and active layer mask.
///
/// # Arguments
/// - `&AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Coverage geometry JSON.
fn inspect_coverage(
    engine: &AgentEngine,
    sid: Option<&str>,
) -> Result<(Option<String>, u64, Value), String> {
    read_photo(engine, sid, |doc: &Document| {
        let [sel, alpha, mask]: [Option<CoverageStats>; 3] = doc.coverage_stats();
        let mut out: Map<String, Value> = Map::new();
        out.insert(
            K_SELECTION.to_string(),
            sel.map_or(Value::Null, coverage_stats_json),
        );
        out.insert(
            K_ALPHA.to_string(),
            alpha.map_or(Value::Null, coverage_stats_json),
        );
        out.insert(
            K_MASK.to_string(),
            mask.map_or(Value::Null, coverage_stats_json),
        );
        Ok(Value::Object(out))
    })
}

/// Inspects structured EXIF, RAW, FITS, SER, PSD or raster file metadata under sandbox enforcement.
///
/// # Arguments
/// - `&AgentEngine` - Engine state carrying sandbox configuration.
/// - `&Value` - Tool arguments (`path`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Serialized `MediaMetadata`.
fn inspect_metadata(
    engine: &AgentEngine,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let path: &str = req_str(args, K_PATH)?;
    let bytes: Vec<u8> = read_sandboxed_file(engine.get_sandbox(), path)?;
    let ext: &str = path.rsplit('.').next().unwrap_or("");
    let meta: MediaMetadata = Formats::inspect_metadata(&bytes, ext);
    let val: Value = to_value(&meta).map_err(|_| ERR_INVALID_ARG.to_string())?;
    let mut out: Map<String, Value> = Map::new();
    out.insert(K_PATH.to_string(), Value::String(path.to_string()));
    out.insert(K_METADATA.to_string(), val);
    Ok((None, 0, Value::Object(out)))
}

/// Renders a downscaled PNG or JPEG visual preview with optional scopes overlay and Base64 payload.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`max_dim`, `format`, `jpeg_quality`, `time_sec`, `include_scopes_overlay`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Structured preview metadata and Base64 bytes.
fn inspect_preview_image(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let max_dim: u32 = opt_u32(args, K_MAX_DIM, 512).clamp(16, 2048);
    let fmt: String = opt_str(args, K_FORMAT)
        .unwrap_or(K_PNG_EXT)
        .to_ascii_lowercase();
    let jpeg_q: u8 = opt_u32(args, K_JPEG_QUALITY, 85).clamp(1, 100) as u8;
    let time_opt: Option<f64> = args.get(K_TIME_SEC).and_then(Value::as_f64);
    let include_overlay: bool = opt_bool(args, K_INCLUDE_SCOPES_OVERLAY, false);
    let (target_sid, rev, source_img): (String, u64, Rgba32FImage) =
        render_snapshot_image(engine, sid, None, time_opt)?;
    let (src_w, src_h): (u32, u32) = source_img.dimensions();
    let (out_w, out_h, bytes): (u32, u32, Vec<u8>) =
        encode_preview_image(&source_img, max_dim, &fmt, jpeg_q, include_overlay)?;
    let mime: &str = if fmt == V_JPEG { MIME_JPEG } else { MIME_PNG };
    let b64: String = encode_base64(&bytes);
    let mut out: Map<String, Value> = Map::new();
    out.insert(K_WIDTH.to_string(), Value::from(out_w));
    out.insert(K_HEIGHT.to_string(), Value::from(out_h));
    out.insert(K_SOURCE_WIDTH.to_string(), Value::from(src_w));
    out.insert(K_SOURCE_HEIGHT.to_string(), Value::from(src_h));
    out.insert(K_FORMAT.to_string(), Value::String(fmt));
    out.insert(K_MIME_TYPE.to_string(), Value::String(mime.to_string()));
    out.insert(K_BYTES.to_string(), Value::from(bytes.len()));
    out.insert(
        K_INCLUDE_SCOPES_OVERLAY.to_string(),
        Value::Bool(include_overlay),
    );
    out.insert(K_DATA_BASE64.to_string(), Value::String(b64));
    Ok((Some(target_sid), rev, Value::Object(out)))
}

/// Computes exact quantitative visual QA metrics (PSNR dB, SSIM, MSE, MAE, Max Delta, CIEDE2000) between snapshots.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Default session ID fallback.
/// - `&Value` - Comparison arguments (`source_session_id`, `source_checkpoint`, `target_session_id`, `target_checkpoint`, `time_sec`, `include_alpha`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Quantitative visual difference report.
fn inspect_compare_snapshots(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let src_sid: Option<&str> = opt_str(args, K_SOURCE_SESSION_ID).or(sid);
    let src_cp: Option<&str> = opt_str(args, K_SOURCE_CHECKPOINT);
    let dst_sid: Option<&str> = opt_str(args, K_TARGET_SESSION_ID).or(src_sid);
    let dst_cp: Option<&str> = opt_str(args, K_TARGET_CHECKPOINT);
    let time_opt: Option<f64> = args.get(K_TIME_SEC).and_then(Value::as_f64);
    let include_alpha: bool = opt_bool(args, K_INCLUDE_ALPHA, false);
    let (resolved_src, rev, img_a): (String, u64, Rgba32FImage) =
        render_snapshot_image(engine, src_sid, src_cp, time_opt)?;
    let (_, _, img_b): (String, u64, Rgba32FImage) =
        render_snapshot_image(engine, dst_sid, dst_cp, time_opt)?;
    let (wa, ha): (u32, u32) = img_a.dimensions();
    let (wb, hb): (u32, u32) = img_b.dimensions();
    if wa != wb || ha != hb {
        return Err(format!("{ERR_DIM_MISMATCH}: ({wa}x{ha}) vs ({wb}x{hb})"));
    }
    let metrics: Value = compute_image_qa_metrics(&img_a, &img_b, include_alpha);
    Ok((Some(resolved_src), rev, metrics))
}

/// Computes exact PSNR (dB), windowed SSIM, MSE, MAE, Max Delta and CIEDE2000 (mean/P95/max).
///
/// # Arguments
/// - `&Rgba32FImage` - Reference linear RGBA32F image.
/// - `&Rgba32FImage` - Target linear RGBA32F image of identical dimensions.
/// - `bool` - Whether alpha participates in MSE/MAE/Max Delta calculations.
///
/// # Returns
/// `Value` - Structured JSON visual QA metrics object.
fn compute_image_qa_metrics(
    img_a: &Rgba32FImage,
    img_b: &Rgba32FImage,
    include_alpha: bool,
) -> Value {
    let (w, h): (u32, u32) = img_a.dimensions();
    let count: usize = (w as usize).saturating_mul(h as usize).max(1);
    let channels: usize = if include_alpha { 4 } else { 3 };
    let mut sq_sum: f64 = 0.0;
    let mut abs_sum: f64 = 0.0;
    let mut max_delta: f64 = 0.0;
    let mut luma_a: Vec<f64> = Vec::with_capacity(count);
    let mut luma_b: Vec<f64> = Vec::with_capacity(count);
    let mut delta_es: Vec<f64> = Vec::with_capacity(count);
    let mut de_sum: f64 = 0.0;
    for y in 0..h {
        for x in 0..w {
            let pa: [f32; 4] = img_a.get_pixel(x, y).0;
            let pb: [f32; 4] = img_b.get_pixel(x, y).0;
            let sa: [f64; 4] = [
                f64::from(ColorMath::linear_to_srgb(pa[0].clamp(0.0, 1.0))),
                f64::from(ColorMath::linear_to_srgb(pa[1].clamp(0.0, 1.0))),
                f64::from(ColorMath::linear_to_srgb(pa[2].clamp(0.0, 1.0))),
                f64::from(pa[3].clamp(0.0, 1.0)),
            ];
            let sb: [f64; 4] = [
                f64::from(ColorMath::linear_to_srgb(pb[0].clamp(0.0, 1.0))),
                f64::from(ColorMath::linear_to_srgb(pb[1].clamp(0.0, 1.0))),
                f64::from(ColorMath::linear_to_srgb(pb[2].clamp(0.0, 1.0))),
                f64::from(pb[3].clamp(0.0, 1.0)),
            ];
            for c in 0..channels {
                let d: f64 = (sa[c] - sb[c]).abs();
                sq_sum += d * d;
                abs_sum += d;
                if d > max_delta {
                    max_delta = d;
                }
            }
            luma_a.push(0.2126 * sa[0] + 0.7152 * sa[1] + 0.0722 * sa[2]);
            luma_b.push(0.2126 * sb[0] + 0.7152 * sb[1] + 0.0722 * sb[2]);
            let lab_a: [f32; 3] = ColorMath::linear_to_lab([pa[0], pa[1], pa[2]]);
            let lab_b: [f32; 3] = ColorMath::linear_to_lab([pb[0], pb[1], pb[2]]);
            let de: f64 = f64::from(ColorMath::delta_e_2000(lab_a, lab_b));
            de_sum += de;
            delta_es.push(de);
        }
    }
    let denom: f64 = (count * channels) as f64;
    let mse: f64 = sq_sum / denom;
    let mae: f64 = abs_sum / denom;
    let psnr_infinite: bool = mse <= 1.0e-12;
    let psnr_db: f64 = if psnr_infinite {
        999.0
    } else {
        (10.0 * (1.0 / mse).log10()).min(999.0)
    };
    let ssim: f64 = compute_windowed_ssim(&luma_a, &luma_b, w as usize, h as usize);
    delta_es.sort_by(|a: &f64, b: &f64| a.total_cmp(b));
    let de_mean: f64 = de_sum / (count as f64);
    let p95_idx: usize = (((delta_es.len().saturating_sub(1)) as f64) * 0.95).round() as usize;
    let de_p95: f64 = delta_es.get(p95_idx).copied().unwrap_or(0.0);
    let de_max: f64 = delta_es.last().copied().unwrap_or(0.0);
    let mut out: Map<String, Value> = Map::new();
    out.insert(K_WIDTH.to_string(), Value::from(w));
    out.insert(K_HEIGHT.to_string(), Value::from(h));
    out.insert(K_MSE.to_string(), Value::from(mse));
    out.insert(K_PSNR_DB.to_string(), Value::from(psnr_db));
    out.insert(K_PSNR_INFINITE.to_string(), Value::Bool(psnr_infinite));
    out.insert(K_SSIM.to_string(), Value::from(ssim));
    out.insert(K_MAE.to_string(), Value::from(mae));
    out.insert(K_MAX_DELTA.to_string(), Value::from(max_delta));
    out.insert(K_CIEDE2000_MEAN.to_string(), Value::from(de_mean));
    out.insert(K_CIEDE2000_P95.to_string(), Value::from(de_p95));
    out.insert(K_CIEDE2000_MAX.to_string(), Value::from(de_max));
    out.insert(
        K_IS_IDENTICAL.to_string(),
        Value::Bool(psnr_infinite && max_delta <= 1.0e-6),
    );
    Value::Object(out)
}

/// Computes Wang et al. (2004) windowed Structural Similarity Index on normalized luminance planes.
///
/// # Arguments
/// - `&[f64]` - Reference luminance plane in `0..=1`.
/// - `&[f64]` - Target luminance plane in `0..=1`.
/// - `usize` - Image width.
/// - `usize` - Image height.
///
/// # Returns
/// `f64` - Mean windowed SSIM score.
fn compute_windowed_ssim(a: &[f64], b: &[f64], width: usize, height: usize) -> f64 {
    if width == 0 || height == 0 {
        return 1.0;
    }
    let win: usize = 8.min(width).min(height).max(1);
    let stride: usize = if width <= 64 && height <= 64 {
        1
    } else {
        (win / 2).max(1)
    };
    let c1: f64 = 0.0001;
    let c2: f64 = 0.0009;
    let n: f64 = (win * win) as f64;
    let mut sum_ssim: f64 = 0.0;
    let mut windows: usize = 0;
    let mut wy: usize = 0;
    while wy + win <= height {
        let mut wx: usize = 0;
        while wx + win <= width {
            let mut sum_a: f64 = 0.0;
            let mut sum_b: f64 = 0.0;
            let mut sum_a2: f64 = 0.0;
            let mut sum_b2: f64 = 0.0;
            let mut sum_ab: f64 = 0.0;
            for dy in 0..win {
                let row: usize = (wy + dy) * width + wx;
                for dx in 0..win {
                    let va: f64 = a[row + dx];
                    let vb: f64 = b[row + dx];
                    sum_a += va;
                    sum_b += vb;
                    sum_a2 += va * va;
                    sum_b2 += vb * vb;
                    sum_ab += va * vb;
                }
            }
            let mu_a: f64 = sum_a / n;
            let mu_b: f64 = sum_b / n;
            let var_a: f64 = (sum_a2 / n - mu_a * mu_a).max(0.0);
            let var_b: f64 = (sum_b2 / n - mu_b * mu_b).max(0.0);
            let cov_ab: f64 = sum_ab / n - mu_a * mu_b;
            let num: f64 = (2.0 * mu_a * mu_b + c1) * (2.0 * cov_ab + c2);
            let den: f64 = (mu_a * mu_a + mu_b * mu_b + c1) * (var_a + var_b + c2);
            sum_ssim += if den.abs() > 1.0e-12 { num / den } else { 1.0 };
            windows += 1;
            wx += stride;
        }
        wy += stride;
    }
    if windows == 0 {
        1.0
    } else {
        sum_ssim / (windows as f64)
    }
}

/// Converts a [`LightStats`] snapshot into a JSON object.
///
/// # Arguments
/// - `LightStats` - Metering statistics.
///
/// # Returns
/// `Value` - Structured JSON representation.
fn light_stats_json(stats: LightStats) -> Value {
    let mut m: Map<String, Value> = Map::new();
    m.insert(K_COUNT.to_string(), Value::from(stats.get_count()));
    m.insert(K_WEIGHT.to_string(), Value::from(stats.get_weight()));
    m.insert(
        K_MEAN.to_string(),
        to_value(stats.get_mean()).unwrap_or(Value::Null),
    );
    m.insert(
        K_MINIMUM.to_string(),
        to_value(stats.get_minimum()).unwrap_or(Value::Null),
    );
    m.insert(
        K_MAXIMUM.to_string(),
        to_value(stats.get_maximum()).unwrap_or(Value::Null),
    );
    m.insert(
        K_STDDEV.to_string(),
        to_value(stats.get_stddev()).unwrap_or(Value::Null),
    );
    Value::Object(m)
}

/// Converts a [`CoverageStats`] snapshot into a JSON object.
///
/// # Arguments
/// - `CoverageStats` - Coverage geometry.
///
/// # Returns
/// `Value` - Structured JSON representation.
fn coverage_stats_json(stats: CoverageStats) -> Value {
    let mut m: Map<String, Value> = Map::new();
    m.insert(K_POSITIVE.to_string(), Value::from(stats.get_positive()));
    m.insert(K_FULL.to_string(), Value::from(stats.get_full()));
    m.insert(K_AREA.to_string(), Value::from(stats.get_area()));
    m.insert(
        K_BOUNDS.to_string(),
        to_value(stats.get_bounds()).unwrap_or(Value::Null),
    );
    m.insert(
        K_CENTER.to_string(),
        to_value(stats.get_center()).unwrap_or(Value::Null),
    );
    Value::Object(m)
}
