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
    let mut effect_specs: Vec<String> = Vec::new();
    let mut title_specs: Vec<&str> = Vec::new();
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
            let trimmed: String = val.trim().to_ascii_lowercase();
            if !trimmed.is_empty() {
                effect_specs.push(trimmed);
            }
        } else if let Some(val) = line.strip_prefix(DCUT_PREFIX_STRENGTH) {
            strength = (val.trim().parse::<f32>().unwrap_or(100.0) / 100.0).clamp(0.0, 1.0);
        } else if let Some(val) = line.strip_prefix(DCUT_PREFIX_TITLE_PRESET) {
            let trimmed: &str = val.trim();
            if !trimmed.is_empty() {
                title_specs.push(trimmed);
            }
        }
    }
    if source.is_empty() && title_specs.is_empty() {
        return Err(ERR_DCUT_FORMAT.to_string());
    }
    let mut project: TimelineProject =
        TimelineProject::new(DEFAULT_PROJECT_NAME.to_string(), width, height, fps);
    if !source.is_empty() {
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
        for spec in &effect_specs {
            apply_dcut_effect(&mut clip, spec, strength, start);
        }
        project.get_mut_video_tracks()[0].get_mut_clips().push(clip);
    }
    let mut parsed_titles: Vec<VideoClip> = Vec::new();
    for spec in title_specs {
        if let Some(tclip) = parse_dcut_title_preset(project.allocate_id(), spec) {
            parsed_titles.push(tclip);
        }
    }
    if parsed_titles.is_empty() && project.get_video_tracks()[0].get_clips().is_empty() {
        return Err(ERR_DCUT_FORMAT.to_string());
    }
    if !parsed_titles.is_empty() {
        if project.get_video_tracks()[0].get_clips().is_empty() {
            project.get_mut_video_tracks()[0].set_clips(parsed_titles);
        } else {
            let tid: u64 = project.allocate_id();
            let mut overlay: VideoTrack =
                VideoTrack::new(tid, DEFAULT_TRACK_TITLES.to_string(), false);
            overlay.set_clips(parsed_titles);
            project.get_mut_video_tracks().push(overlay);
        }
    }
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
    if name == DCUT_EFFECT_TEMPORAL_DENOISE {
        let mut s_val: f32 = default_strength.clamp(0.0, 1.0);
        let mut thresh: f32 = 0.12;
        let mut radius: u8 = 2;
        if let Some(p_str) = param_opt {
            let parts: Vec<&str> = p_str.split(':').collect();
            if let Some(p0) = parts.first()
                && let Ok(v) = p0.trim().parse::<f32>()
                && v.is_finite()
            {
                s_val = if v > 1.0 {
                    (v / 100.0).clamp(0.0, 1.0)
                } else {
                    v.clamp(0.0, 1.0)
                };
            }
            if let Some(p1) = parts.get(1)
                && let Ok(v) = p1.trim().parse::<f32>()
                && v.is_finite()
                && v > 0.0
            {
                thresh = v.clamp(0.002, 2.0);
            }
            if let Some(p2) = parts.get(2)
                && let Ok(v) = p2.trim().parse::<u8>()
            {
                radius = v.clamp(1, 4);
            }
        }
        clip.add_effect(VideoEffect::TemporalDenoise {
            strength: s_val,
            motion_threshold: thresh,
            radius_frames: radius,
        });
        return;
    }
    if name == DCUT_EFFECT_TIMECODE_BURNIN {
        let mut tc_fps: f64 = DEFAULT_FPS;
        let mut offset_sec: f64 = 0.0;
        let mut font_scale: f32 = 1.0;
        let mut opacity: f32 = 1.0;
        if let Some(p_str) = param_opt {
            let parts: Vec<&str> = p_str.split(':').collect();
            if let Some(p0) = parts.first()
                && let Ok(v) = p0.trim().parse::<f64>()
                && v.is_finite()
                && v >= 1.0
            {
                tc_fps = v.clamp(1.0, 240.0);
            }
            if let Some(p1) = parts.get(1)
                && let Ok(v) = p1.trim().parse::<f64>()
                && v.is_finite()
                && v >= 0.0
            {
                offset_sec = v;
            }
            if let Some(p2) = parts.get(2)
                && let Ok(v) = p2.trim().parse::<f32>()
                && v.is_finite()
                && v > 0.0
            {
                font_scale = v.clamp(0.5, 3.0);
            }
            if let Some(p3) = parts.get(3)
                && let Ok(v) = p3.trim().parse::<f32>()
                && v.is_finite()
            {
                opacity = v.clamp(0.0, 1.0);
            }
        }
        clip.add_effect(VideoEffect::TimecodeBurnIn {
            fps: tc_fps,
            start_offset_sec: offset_sec,
            font_scale,
            opacity,
        });
        return;
    }
    if name == DCUT_EFFECT_CHROMA_KEY {
        let mut key_color: [f32; 3] = [0.0, 1.0, 0.0];
        let mut tolerance: f32 = 0.18;
        let mut softness: f32 = 0.12;
        let mut spill_suppress: f32 = 0.85;
        let mut choke_px: f32 = 0.0;
        let mut feather_px: f32 = 0.0;
        if let Some(p_str) = param_opt {
            let parts: Vec<&str> = p_str.split(':').collect();
            if let Some(rgb_s) = parts.first() {
                let comps: Vec<&str> = rgb_s.split(',').collect();
                if comps.len() == 3
                    && let (Ok(r), Ok(g), Ok(b)) = (
                        comps[0].trim().parse::<f32>(),
                        comps[1].trim().parse::<f32>(),
                        comps[2].trim().parse::<f32>(),
                    )
                    && r.is_finite()
                    && g.is_finite()
                    && b.is_finite()
                {
                    key_color = [r.max(0.0), g.max(0.0), b.max(0.0)];
                }
            }
            if let Some(s) = parts.get(1)
                && let Ok(v) = s.trim().parse::<f32>()
                && v.is_finite()
            {
                tolerance = v.clamp(0.0, 1.0);
            }
            if let Some(s) = parts.get(2)
                && let Ok(v) = s.trim().parse::<f32>()
                && v.is_finite()
            {
                softness = v.clamp(0.0, 1.0);
            }
            if let Some(s) = parts.get(3)
                && let Ok(v) = s.trim().parse::<f32>()
                && v.is_finite()
            {
                spill_suppress = v.clamp(0.0, 1.0);
            }
            if let Some(s) = parts.get(4)
                && let Ok(v) = s.trim().parse::<f32>()
                && v.is_finite()
            {
                choke_px = v.clamp(-8.0, 8.0);
            }
            if let Some(s) = parts.get(5)
                && let Ok(v) = s.trim().parse::<f32>()
                && v.is_finite()
            {
                feather_px = v.clamp(0.0, 16.0);
            }
        }
        clip.add_effect(VideoEffect::ChromaKey {
            key_color,
            tolerance,
            softness,
            spill_suppress,
            choke_px,
            feather_px,
        });
        return;
    }
    if name == DCUT_EFFECT_HALATION {
        let mut threshold: f32 = 0.8;
        let mut radius: f32 = 12.0;
        let mut intensity: f32 = 0.5;
        let mut warmth: f32 = 0.85;
        if let Some(p_str) = param_opt {
            let parts: Vec<&str> = p_str.split(':').collect();
            if let Some(s) = parts.first()
                && let Ok(v) = s.trim().parse::<f32>()
                && v.is_finite()
            {
                threshold = v.max(0.0);
            }
            if let Some(s) = parts.get(1)
                && let Ok(v) = s.trim().parse::<f32>()
                && v.is_finite()
            {
                radius = v.clamp(0.0, 128.0);
            }
            if let Some(s) = parts.get(2)
                && let Ok(v) = s.trim().parse::<f32>()
                && v.is_finite()
            {
                intensity = v.clamp(0.0, 10.0);
            }
            if let Some(s) = parts.get(3)
                && let Ok(v) = s.trim().parse::<f32>()
                && v.is_finite()
            {
                warmth = v.clamp(0.0, 1.0);
            }
        }
        clip.add_effect(VideoEffect::Halation {
            threshold,
            radius,
            intensity,
            warmth,
        });
        return;
    }
    if name == DCUT_EFFECT_ANAMORPHIC_STREAK {
        let mut threshold: f32 = 0.8;
        let mut length_px: f32 = 64.0;
        let mut intensity: f32 = 0.6;
        let mut tint: [f32; 3] = [0.25, 0.55, 1.0];
        if let Some(p_str) = param_opt {
            let parts: Vec<&str> = p_str.split(':').collect();
            if let Some(s) = parts.first()
                && let Ok(v) = s.trim().parse::<f32>()
                && v.is_finite()
            {
                threshold = v.max(0.0);
            }
            if let Some(s) = parts.get(1)
                && let Ok(v) = s.trim().parse::<f32>()
                && v.is_finite()
            {
                length_px = v.clamp(1.0, 512.0);
            }
            if let Some(s) = parts.get(2)
                && let Ok(v) = s.trim().parse::<f32>()
                && v.is_finite()
            {
                intensity = v.clamp(0.0, 10.0);
            }
            if let Some(rgb_s) = parts.get(3) {
                let comps: Vec<&str> = rgb_s.split(',').collect();
                if comps.len() == 3
                    && let (Ok(r), Ok(g), Ok(b)) = (
                        comps[0].trim().parse::<f32>(),
                        comps[1].trim().parse::<f32>(),
                        comps[2].trim().parse::<f32>(),
                    )
                    && r.is_finite()
                    && g.is_finite()
                    && b.is_finite()
                {
                    tint = [r.clamp(0.0, 4.0), g.clamp(0.0, 4.0), b.clamp(0.0, 4.0)];
                }
            }
        }
        clip.add_effect(VideoEffect::AnamorphicStreak {
            threshold,
            length_px,
            intensity,
            tint,
        });
        return;
    }
    if name == DCUT_EFFECT_SKIN_BEAUTY {
        let mut strength: f32 = 0.7;
        let mut spatial_sigma: f32 = 6.0;
        let mut range_sigma: f32 = 0.12;
        let mut skin_protect: f32 = 0.5;
        if let Some(p_str) = param_opt {
            let parts: Vec<&str> = p_str.split(':').collect();
            if let Some(v) = parts
                .first()
                .and_then(|s: &&str| s.trim().parse::<f32>().ok())
                && v.is_finite()
            {
                strength = v.clamp(0.0, 1.0);
            }
            if let Some(v) = parts
                .get(1)
                .and_then(|s: &&str| s.trim().parse::<f32>().ok())
                && v.is_finite()
            {
                spatial_sigma = v.clamp(1.0, 32.0);
            }
            if let Some(v) = parts
                .get(2)
                .and_then(|s: &&str| s.trim().parse::<f32>().ok())
                && v.is_finite()
            {
                range_sigma = v.clamp(0.01, 0.5);
            }
            if let Some(v) = parts
                .get(3)
                .and_then(|s: &&str| s.trim().parse::<f32>().ok())
                && v.is_finite()
            {
                skin_protect = v.clamp(0.0, 1.0);
            }
        }
        clip.add_effect(VideoEffect::SkinBeautyDenoise {
            strength,
            spatial_sigma,
            range_sigma,
            skin_protect,
        });
        return;
    }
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
    let mut grade: VideoPsGrade = clip.get_grade().clone();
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

/// Percent-escapes `%`, `|`, `\n` and `\r` so `.dcut` delimited title fields stay single-line and unambiguous.
///
/// # Arguments
/// - `&str` - Raw UTF-8 field text.
///
/// # Returns
/// - `String` - Escaped `.dcut` field string.
fn escape_dcut_field(raw: &str) -> String {
    let mut out: String = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '%' => out.push_str(DCUT_ESC_PCT),
            '|' => out.push_str(DCUT_ESC_PIPE),
            '\n' => out.push_str(DCUT_ESC_LF),
            '\r' => out.push_str(DCUT_ESC_CR),
            other => out.push(other),
        }
    }
    out
}

/// Decodes a single ASCII hexadecimal byte into a 4-bit nibble.
///
/// # Arguments
/// - `u8` - Candidate ASCII hex digit byte.
///
/// # Returns
/// - `Option<u8>` - Decoded nibble in `0..=15` when valid.
fn decode_hex_nibble(b: u8) -> Option<u8> {
    match b {
        DCUT_HEX_ZERO..=DCUT_HEX_NINE => Some(b - DCUT_HEX_ZERO),
        DCUT_HEX_LOWER_A..=DCUT_HEX_LOWER_F => Some(b - DCUT_HEX_LOWER_A + 10),
        DCUT_HEX_UPPER_A..=DCUT_HEX_UPPER_F => Some(b - DCUT_HEX_UPPER_A + 10),
        _ => None,
    }
}

/// Decodes a percent-escaped `.dcut` delimited title field without slicing UTF-8 boundaries.
///
/// # Arguments
/// - `&str` - Escaped field token.
///
/// # Returns
/// - `String` - Decoded UTF-8 text.
fn unescape_dcut_field(raw: &str) -> String {
    let bytes: &[u8] = raw.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i: usize = 0;
    while i < bytes.len() {
        if bytes[i] == DCUT_ESC_BYTE
            && i + 2 < bytes.len()
            && let (Some(hi), Some(lo)) = (
                decode_hex_nibble(bytes[i + 1]),
                decode_hex_nibble(bytes[i + 2]),
            )
        {
            out.push((hi << 4) | lo);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8(out).unwrap_or_else(|_| raw.to_string())
}

/// Parses one `title_preset=<key>|<start>|<dur>|<title>|<subtitle>` `.dcut` directive into an animated [`VideoClip`].
///
/// # Arguments
/// - `u64` - Allocated unique clip identifier.
/// - `&str` - Delimited `.dcut` title preset payload.
///
/// # Returns
/// - `Option<VideoClip>` - Reconstructed animated title clip when well-formed.
fn parse_dcut_title_preset(clip_id: u64, spec: &str) -> Option<VideoClip> {
    let parts: Vec<&str> = spec.split('|').collect();
    if parts.len() < 4 {
        return None;
    }
    let preset: TitlePreset = TitlePreset::from_key(parts[0])?;
    let start: f64 = parts[1].trim().parse::<f64>().ok()?;
    let dur: f64 = parts[2].trim().parse::<f64>().ok()?;
    let valid: bool = start.is_finite() && start >= 0.0 && dur.is_finite() && dur >= 0.1;
    if !valid {
        return None;
    }
    let title: String = unescape_dcut_field(parts[3]);
    let subtitle: String = parts
        .get(4)
        .map(|s: &&str| unescape_dcut_field(s))
        .unwrap_or_default();
    Some(VideoClip::from_title_preset(
        clip_id, preset, title, subtitle, start, dur,
    ))
}

/// Serializes a [`TimelineProject`] into `.dcut` key=value text preserving primary clip parameters, temporal/timecode effects and [`TitlePreset`] overlays.
///
/// # Arguments
/// - `&TimelineProject` - Source timeline project.
///
/// # Returns
/// - `String` - Portable `.dcut` key=value document.
pub(crate) fn serialize_legacy_dcut(project: &TimelineProject) -> String {
    let mut out: String = String::new();
    let width: u32 = project.get_width();
    let height: u32 = project.get_height();
    let fps: f64 = project.get_fps();
    out.push_str(&format!("{DCUT_PREFIX_WIDTH}{width}\n"));
    out.push_str(&format!("{DCUT_PREFIX_HEIGHT}{height}\n"));
    out.push_str(&format!("{DCUT_PREFIX_FPS}{fps:.4}\n"));
    let mut primary_written: bool = false;
    for track in project.get_video_tracks() {
        for clip in track.get_clips() {
            if !primary_written
                && let ClipKind::VideoFile { path } | ClipKind::ImageFile { path } = clip.get_kind()
            {
                primary_written = true;
                out.push_str(&format!("{DCUT_PREFIX_SOURCE}{path}\n"));
                out.push_str(&format!(
                    "{DCUT_PREFIX_START}{:.4}\n",
                    clip.get_source_in_sec()
                ));
                out.push_str(&format!(
                    "{DCUT_PREFIX_END}{:.4}\n",
                    clip.get_source_out_sec()
                ));
                out.push_str(&format!(
                    "{DCUT_PREFIX_PLAYHEAD}{:.4}\n",
                    clip.get_source_in_sec() + project.get_playhead_sec()
                ));
                if clip.get_muted() {
                    out.push_str(&format!("{DCUT_PREFIX_MUTE}{DCUT_LITERAL_TRUE}\n"));
                }
                let vol_pct: f32 = clip.get_volume() * 100.0;
                out.push_str(&format!("{DCUT_PREFIX_VOLUME}{vol_pct:.2}\n"));
                if clip.get_fade_in_sec() > 0.0 {
                    out.push_str(&format!(
                        "{DCUT_PREFIX_FADE_IN}{:.2}\n",
                        clip.get_fade_in_sec() * 1000.0
                    ));
                }
                if clip.get_fade_out_sec() > 0.0 {
                    out.push_str(&format!(
                        "{DCUT_PREFIX_FADE_OUT}{:.2}\n",
                        clip.get_fade_out_sec() * 1000.0
                    ));
                }
                let crop: CropRect = clip.get_crop();
                if crop != CropRect::full() {
                    out.push_str(&format!(
                        "{DCUT_PREFIX_CROP}{:.4},{:.4},{:.4},{:.4}\n",
                        crop.get_x(),
                        crop.get_y(),
                        crop.get_width(),
                        crop.get_height()
                    ));
                }
                if clip.get_grade().get_temporal_denoise() > 0.0 {
                    let pct: f32 =
                        (clip.get_grade().get_temporal_denoise() / 0.85 * 100.0).clamp(0.0, 100.0);
                    out.push_str(&format!(
                        "{DCUT_PREFIX_EFFECT}{DCUT_EFFECT_DENOISE_TEMPORAL}@{pct:.2}\n"
                    ));
                }
                for fx in clip.get_effects() {
                    match fx {
                        VideoEffect::TemporalDenoise {
                            strength,
                            motion_threshold,
                            radius_frames,
                        } => {
                            out.push_str(&format!(
                                "{DCUT_PREFIX_EFFECT}{DCUT_EFFECT_TEMPORAL_DENOISE}@{strength:.4}:{motion_threshold:.4}:{radius_frames}\n"
                            ));
                        }
                        VideoEffect::TimecodeBurnIn {
                            fps: tc_fps,
                            start_offset_sec,
                            font_scale,
                            opacity,
                        } => {
                            out.push_str(&format!(
                                "{DCUT_PREFIX_EFFECT}{DCUT_EFFECT_TIMECODE_BURNIN}@{tc_fps:.4}:{start_offset_sec:.4}:{font_scale:.4}:{opacity:.4}\n"
                            ));
                        }
                        VideoEffect::ChromaKey {
                            key_color,
                            tolerance,
                            softness,
                            spill_suppress,
                            choke_px,
                            feather_px,
                        } => {
                            out.push_str(&format!(
                                "{DCUT_PREFIX_EFFECT}{DCUT_EFFECT_CHROMA_KEY}@{:.4},{:.4},{:.4}:{tolerance:.4}:{softness:.4}:{spill_suppress:.4}:{choke_px:.4}:{feather_px:.4}\n",
                                key_color[0], key_color[1], key_color[2]
                            ));
                        }
                        VideoEffect::Halation {
                            threshold,
                            radius,
                            intensity,
                            warmth,
                        } => {
                            out.push_str(&format!(
                                "{DCUT_PREFIX_EFFECT}{DCUT_EFFECT_HALATION}@{threshold:.4}:{radius:.4}:{intensity:.4}:{warmth:.4}\n"
                            ));
                        }
                        VideoEffect::AnamorphicStreak {
                            threshold,
                            length_px,
                            intensity,
                            tint,
                        } => {
                            out.push_str(&format!(
                                "{DCUT_PREFIX_EFFECT}{DCUT_EFFECT_ANAMORPHIC_STREAK}@{threshold:.4}:{length_px:.4}:{intensity:.4}:{:.4},{:.4},{:.4}\n",
                                tint[0], tint[1], tint[2]
                            ));
                        }
                        VideoEffect::SkinBeautyDenoise {
                            strength,
                            spatial_sigma,
                            range_sigma,
                            skin_protect,
                        } => {
                            out.push_str(&format!(
                                "{DCUT_PREFIX_EFFECT}{DCUT_EFFECT_SKIN_BEAUTY}@{strength:.4}:{spatial_sigma:.4}:{range_sigma:.4}:{skin_protect:.4}\n"
                            ));
                        }
                        _ => {}
                    }
                }
            } else if let Some(preset) = clip.title_preset()
                && let ClipKind::TextOverlay(style) = clip.get_kind()
            {
                let text: &str = style.get_text();
                let (title, subtitle): (&str, &str) = match text.split_once('\n') {
                    Some((t, s)) => (t, s),
                    None => (text, ""),
                };
                let esc_title: String = escape_dcut_field(title);
                let esc_sub: String = escape_dcut_field(subtitle);
                out.push_str(&format!(
                    "{DCUT_PREFIX_TITLE_PRESET}{}|{:.4}|{:.4}|{esc_title}|{esc_sub}\n",
                    preset.key(),
                    clip.get_timeline_start_sec(),
                    clip.timeline_duration_sec()
                ));
            }
        }
    }
    if !primary_written {
        out.push_str(&format!(
            "{DCUT_PREFIX_PLAYHEAD}{:.4}\n",
            project.get_playhead_sec()
        ));
    }
    out
}

/// Checks whether a referenced media or proxy file path is non-empty and exists on disk on native platforms.
///
/// # Arguments
/// - `&str` - Candidate filesystem path.
///
/// # Returns
/// - `bool` - True when the path is non-empty and accessible on native targets.
#[cfg(not(target_arch = "wasm32"))]
fn media_path_exists(path: &str) -> bool {
    !path.trim().is_empty() && fs::metadata(path).is_ok()
}

/// Checks whether a referenced media or proxy file path is non-empty on `wasm32` targets.
///
/// # Arguments
/// - `&str` - Candidate path string.
///
/// # Returns
/// - `bool` - True when the path is non-empty.
#[cfg(target_arch = "wasm32")]
fn media_path_exists(path: &str) -> bool {
    !path.trim().is_empty()
}

/// Pushes one structured diagnostic issue into `issues`.
///
/// # Arguments
/// - `&mut Vec<HealthIssue>` - Mutable accumulator of health issues.
/// - `HealthIssueKind` - Issue category.
/// - `HealthSeverity` - Severity level.
/// - `Option<u64>` - Optional offending clip or marker ID.
/// - `&str` - Diagnostic message string.
fn push_health_issue(
    issues: &mut Vec<HealthIssue>,
    kind: HealthIssueKind,
    severity: HealthSeverity,
    entity_id: Option<u64>,
    msg: &str,
) {
    issues.push(HealthIssue {
        kind,
        severity,
        entity_id,
        message: msg.to_string(),
    });
}

/// Checks whether a [`KeyframeTrack`] map contains any non-finite timestamp, value or Bezier handle.
///
/// # Arguments
/// - `&BTreeMap<AnimParam, KeyframeTrack>` - Keyframe map to validate.
///
/// # Returns
/// - `bool` - True when at least one keyframe knot contains a non-finite value.
fn keyframes_have_non_finite(tracks: &BTreeMap<AnimParam, KeyframeTrack>) -> bool {
    for track in tracks.values() {
        for kf in track.get_keyframes() {
            if !kf.get_time_sec().is_finite() || !kf.get_value().is_finite() {
                return true;
            }
            if let KeyframeInterp::Bezier {
                out_x,
                out_y,
                in_x,
                in_y,
            } = kf.get_interp()
            {
                let finite_bez: bool =
                    out_x.is_finite() && out_y.is_finite() && in_x.is_finite() && in_y.is_finite();
                if !finite_bez {
                    return true;
                }
            }
        }
    }
    false
}

/// Validates file-backed media references inside a [`ClipKind`] payload recursively up to `depth`.
///
/// # Arguments
/// - `&ClipKind` - Clip source payload to inspect.
/// - `u64` - Owning clip identifier.
/// - `u8` - Recursion guard depth for nested timelines.
/// - `&mut Vec<HealthIssue>` - Health issue output list.
fn audit_clip_kind_media(kind: &ClipKind, clip_id: u64, depth: u8, issues: &mut Vec<HealthIssue>) {
    if depth > 4 {
        return;
    }
    match kind {
        ClipKind::VideoFile { path } | ClipKind::ImageFile { path } => {
            if !media_path_exists(path) {
                push_health_issue(
                    issues,
                    HealthIssueKind::MissingMediaFile,
                    HealthSeverity::Error,
                    Some(clip_id),
                    HEALTH_MSG_MISSING_MEDIA,
                );
            }
        }
        ClipKind::MultiCam { angles, .. } => {
            for angle in angles {
                audit_clip_kind_media(angle.get_kind(), clip_id, depth + 1, issues);
            }
        }
        ClipKind::NestedTimeline { project } => {
            for track in project.get_video_tracks() {
                for nested_clip in track.get_clips() {
                    let ncid: u64 = nested_clip.get_id();
                    audit_clip_kind_media(nested_clip.get_kind(), ncid, depth + 1, issues);
                    if let Some(proxy) = nested_clip.proxy_path()
                        && !media_path_exists(proxy)
                    {
                        push_health_issue(
                            issues,
                            HealthIssueKind::MissingProxyFile,
                            HealthSeverity::Warning,
                            Some(ncid),
                            HEALTH_MSG_MISSING_PROXY,
                        );
                    }
                }
            }
            for track in project.get_audio_tracks() {
                for nested_aclip in track.get_clips() {
                    if !media_path_exists(nested_aclip.get_source_path()) {
                        push_health_issue(
                            issues,
                            HealthIssueKind::MissingMediaFile,
                            HealthSeverity::Error,
                            Some(nested_aclip.get_id()),
                            HEALTH_MSG_MISSING_MEDIA,
                        );
                    }
                }
            }
        }
        ClipKind::MemoryFrames { .. } | ClipKind::SolidColor { .. } | ClipKind::TextOverlay(_) => {}
    }
}

/// Audits a [`TimelineProject`] for pre-export structural, media, overlap, marker and keyframe defects.
///
/// # Arguments
/// - `&TimelineProject` - Timeline project to audit.
///
/// # Returns
/// - `ProjectHealthReport` - Complete structured health report for pre-export and Agent QA gates.
pub(crate) fn audit_project_health(project: &TimelineProject) -> ProjectHealthReport {
    let mut issues: Vec<HealthIssue> = Vec::new();
    let total_v_clips: usize = project
        .get_video_tracks()
        .iter()
        .map(|t: &VideoTrack| t.get_clips().len())
        .sum();
    let total_a_clips: usize = project
        .get_audio_tracks()
        .iter()
        .map(|t: &AudioTrack| t.get_clips().len())
        .sum();
    if total_v_clips == 0 && total_a_clips == 0 {
        push_health_issue(
            &mut issues,
            HealthIssueKind::EmptyTimeline,
            HealthSeverity::Error,
            None,
            HEALTH_MSG_EMPTY,
        );
    }
    for track in project.get_video_tracks() {
        let mut intervals: Vec<(f64, f64, u64, ClipTransition, ClipTransition)> =
            Vec::with_capacity(track.get_clips().len());
        for clip in track.get_clips() {
            let cid: u64 = clip.get_id();
            let s_in: f64 = clip.get_source_in_sec();
            let s_out: f64 = clip.get_source_out_sec();
            let t_start: f64 = clip.get_timeline_start_sec();
            let spd: f64 = clip.get_speed();
            let dur: f64 = clip.timeline_duration_sec();
            let valid_range: bool = s_in.is_finite()
                && s_out.is_finite()
                && t_start.is_finite()
                && spd.is_finite()
                && dur.is_finite()
                && s_out > s_in
                && t_start >= 0.0
                && spd > 0.0
                && dur > 1.0e-6;
            if !valid_range {
                push_health_issue(
                    &mut issues,
                    HealthIssueKind::ZeroDurationClip,
                    HealthSeverity::Error,
                    Some(cid),
                    HEALTH_MSG_ZERO_DUR,
                );
            } else {
                intervals.push((
                    t_start,
                    t_start + dur,
                    cid,
                    clip.get_transition_in(),
                    clip.get_transition_out(),
                ));
            }
            audit_clip_kind_media(clip.get_kind(), cid, 0, &mut issues);
            if let Some(proxy) = clip.proxy_path()
                && !media_path_exists(proxy)
            {
                push_health_issue(
                    &mut issues,
                    HealthIssueKind::MissingProxyFile,
                    HealthSeverity::Warning,
                    Some(cid),
                    HEALTH_MSG_MISSING_PROXY,
                );
            }
            let bad_mask_kf: bool = clip.get_masks().iter().any(|m: &VideoMask| {
                m.get_keyframes().iter().any(|mk: &MaskKeyframe| {
                    let ok_pos: bool = mk.get_time_sec().is_finite()
                        && mk.get_tx().is_finite()
                        && mk.get_ty().is_finite();
                    let ok_xform: bool = mk.get_scale_x().is_finite()
                        && mk.get_scale_y().is_finite()
                        && mk.get_rotation_deg().is_finite()
                        && mk.get_opacity().is_finite();
                    !(ok_pos && ok_xform)
                })
            });
            let bad_ramp: bool =
                clip.get_speed_ramp()
                    .get_keyframes()
                    .iter()
                    .any(|sk: &SpeedKeyframe| {
                        !(sk.get_time_sec().is_finite()
                            && sk.get_speed().is_finite()
                            && sk.get_speed() > 0.0)
                    });
            let bad_kf: bool = !clip.get_opacity().is_finite()
                || keyframes_have_non_finite(clip.get_keyframes())
                || bad_mask_kf
                || bad_ramp;
            if bad_kf {
                push_health_issue(
                    &mut issues,
                    HealthIssueKind::NonFiniteKeyframe,
                    HealthSeverity::Error,
                    Some(cid),
                    HEALTH_MSG_NON_FINITE_KF,
                );
            }
        }
        intervals.sort_by(
            |a: &(f64, f64, u64, ClipTransition, ClipTransition),
             b: &(f64, f64, u64, ClipTransition, ClipTransition)| {
                a.0.total_cmp(&b.0)
            },
        );
        let mut max_end: f64 = f64::NEG_INFINITY;
        let mut max_end_trans_out: ClipTransition = ClipTransition::default();
        for &(start, end, cid, trans_in, trans_out) in &intervals {
            if max_end > start + 1.0e-4 {
                let overlap: f64 = max_end - start;
                let out_d: f64 = if max_end_trans_out.get_kind() != TransitionKind::None
                    && max_end_trans_out.get_duration_sec().is_finite()
                {
                    max_end_trans_out.get_duration_sec().max(0.0)
                } else {
                    0.0
                };
                let in_d: f64 = if trans_in.get_kind() != TransitionKind::None
                    && trans_in.get_duration_sec().is_finite()
                {
                    trans_in.get_duration_sec().max(0.0)
                } else {
                    0.0
                };
                let max_trans: f64 = out_d.max(in_d);
                if max_trans <= 1.0e-5 || overlap > max_trans + 1.0e-4 {
                    push_health_issue(
                        &mut issues,
                        HealthIssueKind::OverlappingClips,
                        HealthSeverity::Warning,
                        Some(cid),
                        HEALTH_MSG_OVERLAP,
                    );
                }
            }
            if end > max_end {
                max_end = end;
                max_end_trans_out = trans_out;
            }
        }
    }
    for track in project.get_audio_tracks() {
        let mut intervals: Vec<(f64, f64, u64)> = Vec::with_capacity(track.get_clips().len());
        for clip in track.get_clips() {
            let cid: u64 = clip.get_id();
            let s_in: f64 = clip.get_source_in_sec();
            let s_out: f64 = clip.get_source_out_sec();
            let t_start: f64 = clip.get_timeline_start_sec();
            let valid_range: bool = s_in.is_finite()
                && s_out.is_finite()
                && t_start.is_finite()
                && s_out > s_in
                && t_start >= 0.0;
            if !valid_range {
                push_health_issue(
                    &mut issues,
                    HealthIssueKind::ZeroDurationClip,
                    HealthSeverity::Error,
                    Some(cid),
                    HEALTH_MSG_ZERO_DUR,
                );
            } else {
                intervals.push((t_start, t_start + (s_out - s_in), cid));
            }
            if !media_path_exists(clip.get_source_path()) {
                push_health_issue(
                    &mut issues,
                    HealthIssueKind::MissingMediaFile,
                    HealthSeverity::Error,
                    Some(cid),
                    HEALTH_MSG_MISSING_MEDIA,
                );
            }
            let bad_kf: bool = !clip.get_gain().is_finite()
                || !clip.get_pan().is_finite()
                || keyframes_have_non_finite(clip.get_keyframes());
            if bad_kf {
                push_health_issue(
                    &mut issues,
                    HealthIssueKind::NonFiniteKeyframe,
                    HealthSeverity::Error,
                    Some(cid),
                    HEALTH_MSG_NON_FINITE_KF,
                );
            }
        }
        intervals.sort_by(|a: &(f64, f64, u64), b: &(f64, f64, u64)| a.0.total_cmp(&b.0));
        let mut max_end: f64 = f64::NEG_INFINITY;
        for &(start, end, cid) in &intervals {
            if max_end > start + 1.0e-4 {
                push_health_issue(
                    &mut issues,
                    HealthIssueKind::OverlappingClips,
                    HealthSeverity::Warning,
                    Some(cid),
                    HEALTH_MSG_OVERLAP,
                );
            }
            if end > max_end {
                max_end = end;
            }
        }
    }
    let tl_dur: f64 = project.duration_sec();
    for marker in project.get_markers() {
        let t: f64 = marker.get_time_sec();
        let d: f64 = marker.get_duration_sec();
        let valid_num: bool = t.is_finite() && d.is_finite() && t >= 0.0 && d >= 0.0;
        let in_bounds: bool = if tl_dur > 0.0 {
            t <= tl_dur + 1.0e-4 && (t + d) <= tl_dur + 1.0e-4
        } else {
            true
        };
        if !valid_num || !in_bounds {
            push_health_issue(
                &mut issues,
                HealthIssueKind::OutOfRangeMarker,
                HealthSeverity::Warning,
                Some(marker.get_id()),
                HEALTH_MSG_MARKER_RANGE,
            );
        }
    }
    let error_count: usize = issues
        .iter()
        .filter(|i: &&HealthIssue| i.get_severity() == HealthSeverity::Error)
        .count();
    let warning_count: usize = issues
        .iter()
        .filter(|i: &&HealthIssue| i.get_severity() == HealthSeverity::Warning)
        .count();
    ProjectHealthReport {
        healthy: error_count == 0 && warning_count == 0,
        error_count,
        warning_count,
        issues,
    }
}
