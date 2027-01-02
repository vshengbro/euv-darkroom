use super::*;

/// Returns the default opaque black stroke color for serde backwards compatibility.
///
/// # Returns
/// - `[f32; 4]` - Opaque black RGBA color.
pub(crate) fn default_stroke_color() -> [f32; 4] {
    [0.0, 0.0, 0.0, 1.0]
}

/// Returns the default multi-line text line-height multiplier for serde compatibility.
///
/// # Returns
/// - `f32` - Default line height (`1.25`).
pub(crate) fn default_line_height() -> f32 {
    1.25
}

/// Returns the default normalized wrapping width fraction for serde compatibility.
///
/// # Returns
/// - `f32` - Default max width fraction (`0.9`).
pub(crate) fn default_max_width_frac() -> f32 {
    0.9
}

/// Returns `v` when finite, or `fallback` when `v` is NaN or infinite.
///
/// # Arguments
/// - `f32` - Candidate scalar value.
/// - `f32` - Safe finite fallback value.
///
/// # Returns
/// - `f32` - Finite scalar value.
pub(crate) fn sanitize_finite_f32(v: f32, fallback: f32) -> f32 {
    if v.is_finite() { v } else { fallback }
}

/// Parses a legacy `.dcut` project (either key=value or 11-line `DARKROOM-CUT 1` record format) into a [`TimelineProject`].
///
/// # Arguments
/// - `&str` - UTF-8 text of a legacy `.dcut` file.
///
/// # Returns
/// - `Result<TimelineProject, String>` - Converted timeline project or a parse error.
pub(crate) fn parse_legacy_dcut(text: &str) -> Result<TimelineProject, String> {
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    if lines.first().copied() == Some(DCUT_RECORD_HEADER) {
        return parse_legacy_dcut_record(&lines);
    }
    parse_legacy_dcut_kv(&lines)
}

/// Parses an 11-line `DARKROOM-CUT 1` legacy record into a [`TimelineProject`].
///
/// # Arguments
/// - `&[&str]` - Trimmed lines of the record.
///
/// # Returns
/// - `Result<TimelineProject, String>` - Converted timeline project or parse error.
fn parse_legacy_dcut_record(lines: &[&str]) -> Result<TimelineProject, String> {
    if lines.len() < 10 {
        return Err(ERR_DCUT_FORMAT.to_string());
    }
    let source: String = lines[1].to_string();
    if source.is_empty() || source == "-" {
        return Err(ERR_DCUT_FORMAT.to_string());
    }
    let start: f64 = lines[3].parse::<f64>().unwrap_or(0.0).max(0.0);
    let end: Option<f64> = lines[4]
        .parse::<f64>()
        .ok()
        .filter(|v: &f64| v.is_finite() && *v > start);
    let effect_spec: &str = lines[5];
    let crop_spec: &str = lines[6];
    let mask_spec: &str = lines[7];
    let audio_spec: &str = lines[8];
    let playhead: f64 = lines[9].parse::<f64>().unwrap_or(start).max(0.0);
    let mut project: TimelineProject = TimelineProject::new(
        DEFAULT_PROJECT_NAME.to_string(),
        DEFAULT_WIDTH,
        DEFAULT_HEIGHT,
        DEFAULT_FPS,
    );
    let clip_end: f64 = end.unwrap_or(start + 10.0);
    let mut clip: VideoClip = VideoClip::from_video(
        project.allocate_id(),
        DEFAULT_CLIP_NAME.to_string(),
        source,
        0.0,
        start,
        clip_end,
    );
    apply_dcut_audio_token(&mut clip, audio_spec);
    if let Some(crop) = parse_dcut_crop(crop_spec, DEFAULT_WIDTH, DEFAULT_HEIGHT) {
        clip.set_crop(crop);
    }
    if let Some(mask) = parse_dcut_mask(
        project.allocate_id(),
        mask_spec,
        None,
        None,
        None,
        (DEFAULT_WIDTH, DEFAULT_HEIGHT, start),
    ) {
        clip.get_mut_masks().push(mask);
    }
    apply_dcut_effect(&mut clip, effect_spec, 1.0, start);
    project.get_mut_video_tracks()[0].get_mut_clips().push(clip);
    project.set_playhead_sec((playhead - start).max(0.0));
    Ok(project)
}

/// Parses a key=value legacy `.dcut` file into a [`TimelineProject`].
///
/// # Arguments
/// - `&[&str]` - Trimmed lines of the key=value file.
///
/// # Returns
/// - `Result<TimelineProject, String>` - Converted timeline project or parse error.
fn parse_legacy_dcut_kv(lines: &[&str]) -> Result<TimelineProject, String> {
    let mut source: String = String::new();
    let mut width: u32 = DEFAULT_WIDTH;
    let mut height: u32 = DEFAULT_HEIGHT;
    let mut fps: f64 = DEFAULT_FPS;
    let mut start: f64 = 0.0;
    let mut end: Option<f64> = None;
    let mut playhead: f64 = 0.0;
    let mut muted: bool = false;
    let mut volume: f32 = 1.0;
    let mut fade_in: f64 = 0.0;
    let mut fade_out: f64 = 0.0;
    let mut audio_token: Option<&str> = None;
    let mut crop_spec: Option<&str> = None;
    let mut mask_spec: Option<&str> = None;
    let mut mask_feather: Option<f32> = None;
    let mut mask_invert: Option<bool> = None;
    let mut motion_spec: Option<&str> = None;
    let mut effect_spec: String = String::new();
    let mut strength: f32 = 1.0;
    for &line in lines {
        if let Some(val) = line.strip_prefix(DCUT_PREFIX_SOURCE) {
            source = val.trim().to_string();
        } else if let Some(val) = line.strip_prefix(DCUT_PREFIX_WIDTH) {
            if let Ok(parsed) = val.trim().parse::<u32>()
                && parsed >= 16
            {
                width = parsed;
            }
        } else if let Some(val) = line.strip_prefix(DCUT_PREFIX_HEIGHT) {
            if let Ok(parsed) = val.trim().parse::<u32>()
                && parsed >= 16
            {
                height = parsed;
            }
        } else if let Some(val) = line.strip_prefix(DCUT_PREFIX_FPS) {
            if let Ok(parsed) = val.trim().parse::<f64>()
                && parsed.is_finite()
                && parsed > 0.0
            {
                fps = parsed;
            }
        } else if let Some(val) = line.strip_prefix(DCUT_PREFIX_START) {
            start = val.trim().parse::<f64>().unwrap_or(0.0).max(0.0);
        } else if let Some(val) = line.strip_prefix(DCUT_PREFIX_END) {
            if let Ok(parsed) = val.trim().parse::<f64>()
                && parsed.is_finite()
                && parsed > start
            {
                end = Some(parsed);
            }
        } else if let Some(val) = line.strip_prefix(DCUT_PREFIX_PLAYHEAD) {
            playhead = val.trim().parse::<f64>().unwrap_or(0.0).max(0.0);
        } else if let Some(val) = line.strip_prefix(DCUT_PREFIX_MUTE) {
            muted = parse_dcut_bool(val);
        } else if let Some(val) = line.strip_prefix(DCUT_PREFIX_VOLUME) {
            volume = (val.trim().parse::<f32>().unwrap_or(100.0) / 100.0).clamp(0.0, 4.0);
        } else if let Some(val) = line.strip_prefix(DCUT_PREFIX_FADE_IN) {
            fade_in = val.trim().parse::<f64>().unwrap_or(0.0).max(0.0) / 1000.0;
        } else if let Some(val) = line.strip_prefix(DCUT_PREFIX_FADE_OUT) {
            fade_out = val.trim().parse::<f64>().unwrap_or(0.0).max(0.0) / 1000.0;
        } else if let Some(val) = line.strip_prefix(DCUT_PREFIX_AUDIO) {
            audio_token = Some(val.trim());
        } else if let Some(val) = line.strip_prefix(DCUT_PREFIX_CROP) {
            crop_spec = Some(val.trim());
        } else if let Some(val) = line.strip_prefix(DCUT_PREFIX_MASK) {
            mask_spec = Some(val.trim());
        } else if let Some(val) = line.strip_prefix(DCUT_PREFIX_MASK_FEATHER) {
            if let Ok(parsed) = val.trim().parse::<f32>()
                && parsed.is_finite()
                && parsed >= 0.0
            {
                mask_feather = Some(parsed);
            }
        } else if let Some(val) = line.strip_prefix(DCUT_PREFIX_MASK_INVERT) {
            mask_invert = Some(parse_dcut_bool(val));
        } else if let Some(val) = line.strip_prefix(DCUT_PREFIX_MASK_OUTSIDE) {
            mask_invert = Some(parse_dcut_bool(val));
        } else if let Some(val) = line.strip_prefix(DCUT_PREFIX_MOTION) {
            motion_spec = Some(val.trim());
        } else if let Some(val) = line.strip_prefix(DCUT_PREFIX_EFFECT) {
            effect_spec = val.trim().to_ascii_lowercase();
        } else if let Some(val) = line.strip_prefix(DCUT_PREFIX_STRENGTH) {
            strength = (val.trim().parse::<f32>().unwrap_or(100.0) / 100.0).clamp(0.0, 1.0);
        }
    }
    if source.is_empty() {
        return Err(ERR_DCUT_FORMAT.to_string());
    }
    let mut project: TimelineProject =
        TimelineProject::new(DEFAULT_PROJECT_NAME.to_string(), width, height, fps);
    let clip_end: f64 = end.unwrap_or(start + 10.0);
    let mut clip: VideoClip = VideoClip::from_video(
        project.allocate_id(),
        DEFAULT_CLIP_NAME.to_string(),
        source,
        0.0,
        start,
        clip_end,
    );
    clip.set_muted(muted)
        .set_volume(volume)
        .set_fade_in_sec(fade_in)
        .set_fade_out_sec(fade_out);
    if let Some(tok) = audio_token {
        apply_dcut_audio_token(&mut clip, tok);
    }
    if let Some(spec) = crop_spec
        && let Some(crop) = parse_dcut_crop(spec, width, height)
    {
        clip.set_crop(crop);
    }
    if let Some(spec) = mask_spec
        && let Some(mask) = parse_dcut_mask(
            project.allocate_id(),
            spec,
            mask_feather,
            mask_invert,
            motion_spec,
            (width, height, start),
        )
    {
        clip.get_mut_masks().push(mask);
    }
    apply_dcut_effect(&mut clip, &effect_spec, strength, start);
    project.get_mut_video_tracks()[0].get_mut_clips().push(clip);
    project.set_playhead_sec((playhead - start).max(0.0));
    Ok(project)
}

/// Evaluates a legacy `.dcut` boolean flag (`1` or `true`).
///
/// # Arguments
/// - `&str` - Raw attribute value.
///
/// # Returns
/// - `bool` - Parsed boolean flag.
fn parse_dcut_bool(raw: &str) -> bool {
    let trimmed: &str = raw.trim();
    trimmed == "1" || trimmed.eq_ignore_ascii_case(DCUT_LITERAL_TRUE)
}

/// Parses a compact `.dcut` audio directive (`-`, `mute`, `audio:P:IN:OUT`, `mute:P:IN:OUT`) onto a clip.
///
/// # Arguments
/// - `&mut VideoClip` - Target video clip to configure.
/// - `&str` - Compact audio directive token.
fn apply_dcut_audio_token(clip: &mut VideoClip, token: &str) {
    let t: &str = token.trim();
    if t.is_empty() || t == "-" {
        return;
    }
    if t.eq_ignore_ascii_case(DCUT_AUDIO_MUTE) {
        clip.set_muted(true);
        return;
    }
    let (is_muted, rest): (bool, &str) = if let Some(r) = t.strip_prefix(DCUT_AUDIO_MUTE_PREFIX) {
        (true, r)
    } else if let Some(r) = t.strip_prefix(DCUT_AUDIO_PREFIX) {
        (false, r)
    } else {
        return;
    };
    let parts: Vec<&str> = rest.split(':').collect();
    clip.set_muted(is_muted);
    if let Some(vol_str) = parts.first()
        && let Ok(pct) = vol_str.trim().parse::<f32>()
        && pct.is_finite()
    {
        clip.set_volume((pct / 100.0).clamp(0.0, 4.0));
    }
    if let Some(in_str) = parts.get(1)
        && let Ok(ms) = in_str.trim().parse::<f64>()
        && ms.is_finite()
    {
        clip.set_fade_in_sec(ms.max(0.0) / 1000.0);
    }
    if let Some(out_str) = parts.get(2)
        && let Ok(ms) = out_str.trim().parse::<f64>()
        && ms.is_finite()
    {
        clip.set_fade_out_sec(ms.max(0.0) / 1000.0);
    }
}

/// Parses a legacy `x,y,w,h` crop directive in either pixel or normalized `0..=1` coordinates.
///
/// # Arguments
/// - `&str` - Raw crop directive token.
/// - `u32` - Canvas width in pixels.
/// - `u32` - Canvas height in pixels.
///
/// # Returns
/// - `Option<CropRect>` - Normalized crop rectangle if valid.
fn parse_dcut_crop(spec: &str, width: u32, height: u32) -> Option<CropRect> {
    let trimmed: &str = spec.trim();
    if trimmed.is_empty() || trimmed == "-" {
        return None;
    }
    let vals: Vec<f32> = trimmed
        .split(',')
        .filter_map(|s: &str| s.trim().parse::<f32>().ok())
        .collect();
    if vals.len() != 4 || vals.iter().any(|v: &f32| !v.is_finite()) {
        return None;
    }
    let is_px: bool = vals.iter().any(|v: &f32| *v > 1.0);
    let inv_w: f32 = if is_px {
        1.0 / width.max(1) as f32
    } else {
        1.0
    };
    let inv_h: f32 = if is_px {
        1.0 / height.max(1) as f32
    } else {
        1.0
    };
    let nx: f32 = (vals[0] * inv_w).clamp(0.0, 0.99);
    let ny: f32 = (vals[1] * inv_h).clamp(0.0, 0.99);
    let nw: f32 = (vals[2] * inv_w).clamp(0.01, 1.0 - nx);
    let nh: f32 = (vals[3] * inv_h).clamp(0.01, 1.0 - ny);
    let mut crop: CropRect = CropRect::full();
    crop.set_x(nx).set_y(ny).set_width(nw).set_height(nh);
    Some(crop)
}

/// Parses a legacy `.dcut` rectangular mask specification with optional inversion, feather and motion path.
///
/// # Arguments
/// - `u64` - Unique mask ID allocated by the project.
/// - `&str` - Mask directive (`[out:]x,y,w,h[~feather][@[smooth:|hold:]t0:t1:x1,y1...]`).
/// - `Option<f32>` - Optional external `mask_feather=` override.
/// - `Option<bool>` - Optional external `mask_invert=` override.
/// - `Option<&str>` - Optional external `motion=` trajectory override.
/// - `(u32, u32, f64)` - Canvas `(width, height, clip_start_sec)`.
///
/// # Returns
/// - `Option<VideoMask>` - Constructed video mask if geometry is valid.
fn parse_dcut_mask(
    id: u64,
    spec: &str,
    feather_override: Option<f32>,
    invert_override: Option<bool>,
    motion_override: Option<&str>,
    ctx: (u32, u32, f64),
) -> Option<VideoMask> {
    let trimmed: &str = spec.trim();
    if trimmed.is_empty() || trimmed == "-" {
        return None;
    }
    let (width, height, clip_start): (u32, u32, f64) = ctx;
    let (mut invert, body): (bool, &str) =
        if let Some(rest) = trimmed.strip_prefix(DCUT_MASK_OUT_PREFIX) {
            (true, rest)
        } else {
            (false, trimmed)
        };
    if let Some(inv) = invert_override {
        invert = inv;
    }
    let (geom_part, inline_motion): (&str, Option<&str>) = match body.split_once('@') {
        Some((g, m)) => (g, Some(m)),
        None => (body, None),
    };
    let (rect_part, inline_feather): (&str, f32) = match geom_part.split_once('~') {
        Some((r, f)) => (
            r,
            f.trim()
                .parse::<f32>()
                .ok()
                .filter(|v: &f32| v.is_finite() && *v >= 0.0)
                .unwrap_or(0.0),
        ),
        None => (geom_part, 0.0),
    };
    let feather_px: f32 = feather_override.unwrap_or(inline_feather).max(0.0);
    let vals: Vec<f32> = rect_part
        .split(',')
        .filter_map(|s: &str| s.trim().parse::<f32>().ok())
        .collect();
    if vals.len() != 4 || vals.iter().any(|v: &f32| !v.is_finite()) {
        return None;
    }
    let is_px: bool = vals.iter().any(|v: &f32| *v > 1.0);
    let inv_w: f32 = if is_px {
        1.0 / width.max(1) as f32
    } else {
        1.0
    };
    let inv_h: f32 = if is_px {
        1.0 / height.max(1) as f32
    } else {
        1.0
    };
    let nx: f32 = (vals[0] * inv_w).clamp(0.0, 0.99);
    let ny: f32 = (vals[1] * inv_h).clamp(0.0, 0.99);
    let nw: f32 = (vals[2] * inv_w).clamp(0.01, 1.0);
    let nh: f32 = (vals[3] * inv_h).clamp(0.01, 1.0);
    let mut mask: VideoMask = VideoMask::new(
        id,
        MaskShape::Rectangle {
            x: nx,
            y: ny,
            width: nw,
            height: nh,
            corner_radius: 0.0,
        },
        false,
    );
    mask.set_name(DEFAULT_DCUT_MASK_NAME.to_string())
        .set_invert(invert)
        .set_feather_px(feather_px);
    if let Some(m_str) = motion_override.or(inline_motion) {
        let keys: Vec<MaskKeyframe> =
            parse_dcut_mask_motion(m_str, (nx, ny), (width, height, clip_start));
        for k in keys {
            mask.set_keyframe(k);
        }
    }
    Some(mask)
}

/// Parses a legacy mask motion directive `[smooth:|hold:]t0:t1:x1,y1[:t2:x2,y2...]` into [`MaskKeyframe`]s.
///
/// # Arguments
/// - `&str` - Motion directive payload after `@`.
/// - `(f32, f32)` - Base normalized mask origin `(nx, ny)`.
/// - `(u32, u32, f64)` - Canvas `(width, height, clip_start_sec)`.
///
/// # Returns
/// - `Vec<MaskKeyframe>` - Parsed animated mask keyframes.
fn parse_dcut_mask_motion(
    spec: &str,
    origin: (f32, f32),
    ctx: (u32, u32, f64),
) -> Vec<MaskKeyframe> {
    let (width, height, clip_start): (u32, u32, f64) = ctx;
    let (ox, oy): (f32, f32) = origin;
    let trimmed: &str = spec.trim();
    let (interp, body): (KeyframeInterp, &str) =
        if let Some(rest) = trimmed.strip_prefix(DCUT_MOTION_SMOOTH) {
            (KeyframeInterp::Smooth, rest)
        } else if let Some(rest) = trimmed.strip_prefix(DCUT_MOTION_HOLD) {
            (KeyframeInterp::Hold, rest)
        } else {
            (KeyframeInterp::Linear, trimmed)
        };
    let tokens: Vec<&str> = body.split(':').collect();
    if tokens.len() < 3 {
        return Vec::new();
    }
    let Ok(t0) = tokens[0].trim().parse::<f64>() else {
        return Vec::new();
    };
    let mut out: Vec<MaskKeyframe> = Vec::new();
    out.push(MaskKeyframe {
        time_sec: (t0 - clip_start).max(0.0),
        tx: 0.0,
        ty: 0.0,
        scale_x: 1.0,
        scale_y: 1.0,
        rotation_deg: 0.0,
        opacity: 1.0,
        interp,
    });
    let mut i: usize = 1;
    while i + 1 < tokens.len() {
        if let Ok(tk) = tokens[i].trim().parse::<f64>()
            && let Some((xs, ys)) = tokens[i + 1].split_once(',')
            && let Ok(rx) = xs.trim().parse::<f32>()
            && let Ok(ry) = ys.trim().parse::<f32>()
            && tk.is_finite()
            && rx.is_finite()
            && ry.is_finite()
        {
            let is_px: bool = rx > 1.0 || ry > 1.0;
            let dest_x: f32 = if is_px { rx / width.max(1) as f32 } else { rx };
            let dest_y: f32 = if is_px { ry / height.max(1) as f32 } else { ry };
            out.push(MaskKeyframe {
                time_sec: (tk - clip_start).max(0.0),
                tx: dest_x - ox,
                ty: dest_y - oy,
                scale_x: 1.0,
                scale_y: 1.0,
                rotation_deg: 0.0,
                opacity: 1.0,
                interp,
            });
        }
        i += 2;
    }
    out
}

/// Parses a legacy `.dcut` effect directive (`name[@pct|@t0=v0:t1=v1...]`) onto a clip's grade and keyframes.
///
/// # Arguments
/// - `&mut VideoClip` - Target video clip to update.
/// - `&str` - Effect directive string.
/// - `f32` - Fallback normalized scalar strength (`0..=1`).
/// - `f64` - Clip source start timestamp in seconds.
fn apply_dcut_effect(clip: &mut VideoClip, spec: &str, default_strength: f32, clip_start: f64) {
    let trimmed: &str = spec.trim();
    if trimmed.is_empty() || trimmed == "-" || trimmed.eq_ignore_ascii_case(DCUT_EFFECT_NONE) {
        return;
    }
    let (name_raw, param_opt): (&str, Option<&str>) = match trimmed.split_once('@') {
        Some((n, p)) => (n.trim(), Some(p.trim())),
        None => (trimmed, None),
    };
    let name: String = name_raw.to_ascii_lowercase();
    let mut scalar_strength: f32 = default_strength.clamp(0.0, 1.0);
    let mut curve: Vec<(f64, f32)> = Vec::new();
    if let Some(p_str) = param_opt {
        if p_str.contains('=') {
            for pair in p_str.split(':') {
                if let Some((ts, vs)) = pair.split_once('=')
                    && let Ok(t_val) = ts.trim().parse::<f64>()
                    && let Ok(v_pct) = vs.trim().parse::<f32>()
                    && t_val.is_finite()
                    && v_pct.is_finite()
                {
                    let tl_t: f64 = (t_val - clip_start).max(0.0);
                    let norm_s: f32 = (v_pct / 100.0).clamp(0.0, 1.0);
                    curve.push((tl_t, norm_s));
                }
            }
            if let Some(&(_, first_s)) = curve.first() {
                scalar_strength = first_s;
            }
        } else if let Ok(pct) = p_str.parse::<f32>()
            && pct.is_finite()
        {
            scalar_strength = (pct / 100.0).clamp(0.0, 1.0);
        }
    }
    let mut grade: VideoPsGrade = VideoPsGrade::default();
    if name == DCUT_EFFECT_MONO {
        grade.get_mut_adjustments().set_saturation(-scalar_strength);
    } else if name == DCUT_EFFECT_WARM {
        grade
            .get_mut_adjustments()
            .set_temperature(0.35 * scalar_strength);
    } else if name == DCUT_EFFECT_COOL {
        grade
            .get_mut_adjustments()
            .set_temperature(-0.35 * scalar_strength);
    } else if name == DCUT_EFFECT_VIVID {
        grade
            .get_mut_adjustments()
            .set_vibrance(0.45 * scalar_strength)
            .set_contrast(0.18 * scalar_strength);
    } else if name == DCUT_EFFECT_BLUR {
        grade.set_blur_radius(6.0 * scalar_strength);
    } else if name == DCUT_EFFECT_NEGATIVE {
        grade
            .get_mut_adjustments()
            .set_contrast(-scalar_strength)
            .set_exposure(-0.35 * scalar_strength);
    } else if name == DCUT_EFFECT_DENOISE_LIGHT {
        let mut prof: DenoiseProfile = DenoiseProfile::default();
        prof.set_method(DenoiseMethod::GaussianBilateral)
            .set_luma_strength(0.25 * scalar_strength)
            .set_chroma_strength(0.35 * scalar_strength)
            .set_radius(2);
        grade.set_denoise(Some(prof));
    } else if name == DCUT_EFFECT_DENOISE {
        let mut prof: DenoiseProfile = DenoiseProfile::default();
        prof.set_method(DenoiseMethod::GuidedFilter)
            .set_luma_strength(0.5 * scalar_strength)
            .set_chroma_strength(0.6 * scalar_strength)
            .set_radius(3);
        grade
            .set_denoise(Some(prof))
            .set_temporal_denoise(0.6 * scalar_strength);
    } else if name == DCUT_EFFECT_DENOISE_STRONG {
        let mut prof: DenoiseProfile = DenoiseProfile::default();
        prof.set_method(DenoiseMethod::NonLocalMeans)
            .set_luma_strength(0.85 * scalar_strength)
            .set_chroma_strength(0.9 * scalar_strength)
            .set_radius(4);
        grade
            .set_denoise(Some(prof))
            .set_temporal_denoise(0.75 * scalar_strength);
    } else if name == DCUT_EFFECT_DENOISE_TEMPORAL {
        grade.set_temporal_denoise(0.85 * scalar_strength);
    }
    clip.set_grade(grade);
    for (tl_t, s) in curve {
        if name == DCUT_EFFECT_BLUR {
            clip.set_keyframe(
                AnimParam::BlurRadius,
                ScalarKeyframe::new(tl_t, 6.0 * s, KeyframeInterp::Linear),
            );
        } else if name == DCUT_EFFECT_MONO {
            clip.set_keyframe(
                AnimParam::Saturation,
                ScalarKeyframe::new(tl_t, -s, KeyframeInterp::Linear),
            );
        } else if name == DCUT_EFFECT_VIVID {
            clip.set_keyframe(
                AnimParam::Saturation,
                ScalarKeyframe::new(tl_t, 0.45 * s, KeyframeInterp::Linear),
            );
        } else if name == DCUT_EFFECT_NEGATIVE {
            clip.set_keyframe(
                AnimParam::Exposure,
                ScalarKeyframe::new(tl_t, -0.35 * s, KeyframeInterp::Linear),
            );
        }
    }
}
