use super::*;

/// Dispatches all 15 multi-track Video editing, Video PS, Masking, Motion Tracking and Export tools.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `&str` - Tool identifier.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Tool arguments.
///
/// # Returns
/// `Option<DispatchOutcome>` - Dispatched result when handled.
pub(crate) fn dispatch_video(
    engine: &mut AgentEngine,
    tool: &str,
    sid: Option<&str>,
    args: &Value,
) -> Option<DispatchOutcome> {
    match tool {
        TOOL_VIDEO_CREATE => Some(video_create(engine, sid, args)),
        TOOL_VIDEO_OPEN_PROJECT => Some(video_open_project(engine, sid, args)),
        TOOL_VIDEO_SAVE_PROJECT => Some(video_save_project(engine, sid, args)),
        TOOL_VIDEO_PROBE => Some(video_probe(engine, args)),
        TOOL_VIDEO_ADD_TRACK => Some(video_add_track(engine, sid, args)),
        TOOL_VIDEO_ADD_CLIP => Some(video_add_clip(engine, sid, args)),
        TOOL_VIDEO_ADD_AUDIO_CLIP => Some(video_add_audio_clip(engine, sid, args)),
        TOOL_VIDEO_SET_AUDIO_TRACK => Some(video_set_audio_track(engine, sid, args)),
        TOOL_VIDEO_SPLIT_CLIP => Some(video_split_clip(engine, sid, args)),
        TOOL_VIDEO_TRIM_CLIP => Some(video_trim_clip(engine, sid, args)),
        TOOL_VIDEO_REMOVE_CLIP => Some(video_remove_clip(engine, sid, args)),
        TOOL_VIDEO_SET_CLIP_PROPS => Some(video_set_clip_props(engine, sid, args)),
        TOOL_VIDEO_SET_CLIP_GRADE => Some(video_set_clip_grade(engine, sid, args)),
        TOOL_VIDEO_ADD_MASK => Some(video_add_mask(engine, sid, args)),
        TOOL_VIDEO_TRACK_MOTION => Some(video_track_motion(engine, sid, args)),
        TOOL_VIDEO_RENDER_FRAME => Some(video_render_frame(engine, sid, args)),
        TOOL_VIDEO_EXPORT => Some(video_export(engine, sid, args)),
        _ => None,
    }
}

/// Creates a new multi-track video editing timeline session.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional explicit session ID.
/// - `&Value` - Tool arguments (`name`, `width`, `height`, `fps`, `aspect`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - New video session ID and geometry.
fn video_create(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let name: String = opt_str(args, K_NAME)
        .unwrap_or(K_DEFAULT_VIDEO_NAME)
        .to_string();
    let width: u32 = opt_u32(args, K_WIDTH, 1920);
    let height: u32 = opt_u32(args, K_HEIGHT, 1080);
    let fps: f64 = opt_f64(args, "fps", 30.0);
    let aspect: AspectPreset = parse_aspect(opt_str(args, K_ASPECT));
    let mut proj: TimelineProject = TimelineProject::new(name, width, height, fps);
    proj.set_aspect(aspect);
    let w: u32 = proj.get_width();
    let h: u32 = proj.get_height();
    let rate: f64 = proj.get_fps();
    let default_track: u64 = proj
        .get_video_tracks()
        .first()
        .map_or(1, |t: &VideoTrack| t.get_id());
    let vs: VideoSession = VideoSession::new(proj);
    let id: String = sid
        .map(str::to_string)
        .unwrap_or_else(|| engine.allocate_session_id(PREFIX_VIDEO_SESSION));
    engine.check_session_budget(&id, sandbox::estimate_video_bytes(&vs))?;
    engine.attach_video(id.clone(), vs);
    let mut out: Map<String, Value> = Map::new();
    out.insert(KEY_SESSION_ID.to_string(), Value::String(id.clone()));
    out.insert(K_WIDTH.to_string(), Value::from(w));
    out.insert(K_HEIGHT.to_string(), Value::from(h));
    out.insert("fps".to_string(), Value::from(rate));
    out.insert(K_TRACK_ID.to_string(), Value::from(default_track));
    Ok((Some(id), 0, Value::Object(out)))
}

/// Opens a `.dvid` JSON or legacy `.dcut` video project from disk or inline text.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional explicit session ID.
/// - `&Value` - Tool arguments (`path` or `text`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Opened video session summary.
fn video_open_project(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let path_opt: Option<&str> = opt_str(args, K_PATH);
    let text: String = if let Some(inline) = opt_str(args, K_TEXT) {
        inline.to_string()
    } else if let Some(path) = path_opt {
        let bytes: Vec<u8> = read_sandboxed_file(engine.get_sandbox(), path)?;
        String::from_utf8(bytes).map_err(|_| ERR_INVALID_UTF8.to_string())?
    } else {
        return Err(ERR_NO_VIDEO_SOURCE.to_string());
    };
    let is_dcut: bool = path_opt
        .and_then(|p: &str| p.rsplit('.').next())
        .is_some_and(|e: &str| e.eq_ignore_ascii_case(K_DCUT_EXT))
        || !text.trim_start().starts_with('{');
    let proj: TimelineProject = if is_dcut {
        TimelineProject::from_legacy_dcut(&text)?
    } else {
        TimelineProject::from_json(&text)?
    };
    sandbox::validate_timeline_project_paths(engine.get_sandbox(), &proj)?;
    let w: u32 = proj.get_width();
    let h: u32 = proj.get_height();
    let dur: f64 = proj.duration_sec();
    let vs: VideoSession = VideoSession::new(proj);
    let id: String = sid
        .map(str::to_string)
        .unwrap_or_else(|| engine.allocate_session_id(PREFIX_VIDEO_SESSION));
    engine.check_session_budget(&id, sandbox::estimate_video_bytes(&vs))?;
    engine.attach_video(id.clone(), vs);
    if let Some(path) = path_opt
        && let Some(entry) = engine.get_mut_sessions().get_mut(&id)
    {
        entry.set_source_path(Some(path.to_string()));
    }
    let mut out: Map<String, Value> = Map::new();
    out.insert(KEY_SESSION_ID.to_string(), Value::String(id.clone()));
    out.insert(K_WIDTH.to_string(), Value::from(w));
    out.insert(K_HEIGHT.to_string(), Value::from(h));
    out.insert(K_DURATION_SEC.to_string(), Value::from(dur));
    Ok((Some(id), 0, Value::Object(out)))
}

/// Saves a video timeline session to disk as a `.dvid` JSON file.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Tool arguments (`path`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Written byte count and path.
fn video_save_project(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let path: &str = req_str(args, K_PATH)?;
    let sandbox_cfg: AgentSandboxConfig = engine.get_sandbox().clone();
    let _: PathBuf = sandbox_cfg.validate_write_path(path)?;
    let target_sid: String = engine.resolve_session_id(sid)?;
    let entry: &mut SessionEntry = engine
        .get_mut_sessions()
        .get_mut(&target_sid)
        .ok_or_else(|| ERR_NO_SESSION.to_string())?;
    let json_text: String = match entry.get_mut_payload() {
        SessionPayload::Video(vs) => {
            let text: String = vs.get_project().to_json()?;
            write_sandboxed_file(&sandbox_cfg, path, text.as_bytes())?;
            vs.mark_saved();
            text
        }
        SessionPayload::Photo(_) => return Err(ERR_NOT_VIDEO.to_string()),
    };
    entry.mark_saved();
    entry.set_source_path(Some(path.to_string()));
    let rev: u64 = entry.get_revision();
    let mut out: Map<String, Value> = Map::new();
    out.insert(K_PATH.to_string(), Value::String(path.to_string()));
    out.insert(K_BYTES.to_string(), Value::from(json_text.len()));
    Ok((Some(target_sid), rev, Value::Object(out)))
}

/// Probes technical dimensions, fps, duration and audio stream presence of a local video file.
///
/// # Arguments
/// - `&AgentEngine` - Engine state carrying sandbox configuration.
/// - `&Value` - Tool arguments (`path`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Serialized `MediaProbe`.
fn video_probe(engine: &AgentEngine, args: &Value) -> Result<(Option<String>, u64, Value), String> {
    let path: &str = req_str(args, K_PATH)?;
    let resolved: PathBuf = engine.get_sandbox().validate_read_path(path)?;
    let probe: MediaProbe = VideoIo::probe_file(&resolved.to_string_lossy())?;
    let val: Value = to_value(probe).map_err(|_| ERR_INVALID_ARG.to_string())?;
    Ok((None, 0, val))
}

/// Adds a new video, adjustment, or audio track to the timeline.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Tool arguments (`name`, optional `kind`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Newly assigned `track_id`.
fn video_add_track(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let name: String = req_str(args, K_NAME)?.to_string();
    let kind: String = opt_str(args, K_KIND)
        .unwrap_or(V_VIDEO)
        .to_ascii_lowercase();
    mutate_video(engine, sid, |vs: &mut VideoSession| {
        let track_id: u64 = match kind.as_str() {
            V_ADJUSTMENT => vs.add_video_track(name, true),
            V_AUDIO => vs.add_audio_track(name),
            _ => vs.add_video_track(name, false),
        };
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_TRACK_ID.to_string(), Value::from(track_id));
        out.insert(K_KIND.to_string(), Value::String(kind));
        Ok(Value::Object(out))
    })
}

/// Adds a video file, image overlay, solid color, or animated text clip to a video track.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Tool arguments (`kind`, `start_sec`, `duration_sec`, optional `track_id`, `name`, `source_in_sec`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Assigned `clip_id`, `track_id` and timeline duration.
fn video_add_clip(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let raw_kind: &Value = args
        .get(K_KIND)
        .ok_or_else(|| format!("{ERR_MISSING_ARG}: {K_KIND}"))?;
    let kind: ClipKind = validation::deserialize_at(raw_kind, K_KIND)?;
    sandbox::validate_clip_kind_paths(engine.get_sandbox(), &kind)?;
    let start_sec: f64 = req_f64(args, K_START_SEC)?;
    let duration_sec: f64 = req_f64(args, K_DURATION_SEC)?;
    let source_in_sec: f64 = opt_f64(args, K_SOURCE_IN_SEC, 0.0);
    let name: String = opt_str(args, K_NAME)
        .unwrap_or(K_DEFAULT_CLIP_NAME)
        .to_string();
    let explicit_track: Option<u64> = args.get(K_TRACK_ID).and_then(Value::as_u64);
    mutate_video(engine, sid, |vs: &mut VideoSession| {
        let track_id: u64 = match explicit_track {
            Some(tid) => tid,
            None => vs
                .get_project()
                .get_video_tracks()
                .first()
                .map(|t: &VideoTrack| t.get_id())
                .ok_or_else(|| ERR_NO_TRACK.to_string())?,
        };
        let clip: VideoClip = VideoClip::with_kind(
            0,
            name,
            kind,
            start_sec,
            source_in_sec,
            source_in_sec + duration_sec,
        );
        let clip_id: u64 = vs.add_video_clip(track_id, clip)?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_TRACK_ID.to_string(), Value::from(track_id));
        out.insert(K_CLIP_ID.to_string(), Value::from(clip_id));
        out.insert(
            K_DURATION_SEC.to_string(),
            Value::from(vs.get_project().duration_sec()),
        );
        Ok(Value::Object(out))
    })
}

/// Adds an audio clip onto a dedicated audio mixer track (auto-creating one if `track_id` is omitted).
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Tool arguments (`path`, `start_sec`, `duration_sec`, optional `track_id`, `name`, `source_in_sec`, `gain`, `pan`, `fade_in_sec`, `fade_out_sec`, `muted`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Assigned `clip_id` and `audio_track_count`.
fn video_add_audio_clip(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let path: String = req_str(args, K_PATH)?.to_string();
    let _: PathBuf = engine.get_sandbox().validate_read_path(&path)?;
    let start_sec: f64 = req_f64(args, K_START_SEC)?;
    let duration_sec: f64 = req_f64(args, K_DURATION_SEC)?;
    let source_in_sec: f64 = opt_f64(args, K_SOURCE_IN_SEC, 0.0);
    let name: String = opt_str(args, K_NAME)
        .unwrap_or(K_DEFAULT_CLIP_NAME)
        .to_string();
    let track_id: u64 = args.get(K_TRACK_ID).and_then(Value::as_u64).unwrap_or(0);
    let gain: f32 = opt_f32(args, K_GAIN, 1.0).max(0.0);
    let pan: f32 = opt_f32(args, K_PAN, 0.0).clamp(-1.0, 1.0);
    let fade_in: f64 = opt_f64(args, K_FADE_IN_SEC, 0.0).max(0.0);
    let fade_out: f64 = opt_f64(args, K_FADE_OUT_SEC, 0.0).max(0.0);
    let muted: bool = opt_bool(args, K_MUTED, false);
    mutate_video(engine, sid, |vs: &mut VideoSession| {
        let mut clip: AudioClip = AudioClip::from_file(
            0,
            name,
            path,
            start_sec,
            source_in_sec,
            source_in_sec + duration_sec,
        );
        clip.set_gain(gain)
            .set_pan(pan)
            .set_fade_in_sec(fade_in)
            .set_fade_out_sec(fade_out)
            .set_muted(muted);
        let clip_id: u64 = vs.add_audio_clip(track_id, clip)?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_CLIP_ID.to_string(), Value::from(clip_id));
        out.insert(
            K_AUDIO_TRACK_COUNT.to_string(),
            Value::from(vs.get_project().get_audio_tracks().len()),
        );
        Ok(Value::Object(out))
    })
}

/// Updates mute, solo, gain and pan settings on an audio track.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Tool arguments (`track_id` + optional `muted`, `solo`, `gain`, `pan`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Updated track ID confirmation.
fn video_set_audio_track(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let track_id: u64 = req_u64(args, K_TRACK_ID)?;
    let muted: Option<bool> = args.get(K_MUTED).and_then(Value::as_bool);
    let solo: Option<bool> = args.get(K_SOLO).and_then(Value::as_bool);
    let gain: Option<f32> = args
        .get(K_GAIN)
        .and_then(Value::as_f64)
        .map(|v: f64| v as f32);
    let pan: Option<f32> = args
        .get(K_PAN)
        .and_then(Value::as_f64)
        .map(|v: f64| v as f32);
    mutate_video(engine, sid, |vs: &mut VideoSession| {
        vs.mutate_audio_track(track_id, |track: &mut AudioTrack| {
            if let Some(m) = muted {
                track.set_muted(m);
            }
            if let Some(s) = solo {
                track.set_solo(s);
            }
            if let Some(g) = gain {
                track.set_gain(g.max(0.0));
            }
            if let Some(p) = pan {
                track.set_pan(p.clamp(-1.0, 1.0));
            }
        })?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_TRACK_ID.to_string(), Value::from(track_id));
        Ok(Value::Object(out))
    })
}

/// Splits a video clip at a timeline timestamp into two contiguous clips.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Tool arguments (`clip_id`, `split_sec`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Left and right clip IDs.
fn video_split_clip(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let clip_id: u64 = req_u64(args, K_CLIP_ID)?;
    let split_sec: f64 = req_f64(args, K_SPLIT_SEC)?;
    mutate_video(engine, sid, |vs: &mut VideoSession| {
        let (left_id, right_id): (u64, u64) = vs.split_clip_at(clip_id, split_sec)?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_LEFT_CLIP_ID.to_string(), Value::from(left_id));
        out.insert(K_RIGHT_CLIP_ID.to_string(), Value::from(right_id));
        Ok(Value::Object(out))
    })
}

/// Trims a video clip's source in/out bounds and playback speed.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Tool arguments (`clip_id`, `source_in_sec`, `source_out_sec`, optional `speed`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Updated timeline duration.
fn video_trim_clip(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let clip_id: u64 = req_u64(args, K_CLIP_ID)?;
    let source_in: f64 = req_f64(args, K_SOURCE_IN_SEC)?;
    let source_out: f64 = req_f64(args, K_SOURCE_OUT_SEC)?;
    let speed: f64 = opt_f64(args, K_SPEED, 1.0);
    mutate_video(engine, sid, |vs: &mut VideoSession| {
        vs.trim_clip(clip_id, source_in, source_out, speed)?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_CLIP_ID.to_string(), Value::from(clip_id));
        out.insert(
            K_DURATION_SEC.to_string(),
            Value::from(vs.get_project().duration_sec()),
        );
        Ok(Value::Object(out))
    })
}

/// Deletes a clip from the timeline with optional ripple gap closing.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Tool arguments (`clip_id`, optional `ripple`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Remaining timeline duration.
fn video_remove_clip(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let clip_id: u64 = req_u64(args, K_CLIP_ID)?;
    let ripple: bool = opt_bool(args, K_RIPPLE, false);
    mutate_video(engine, sid, |vs: &mut VideoSession| {
        vs.remove_clip(clip_id, ripple)?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_CLIP_ID.to_string(), Value::from(clip_id));
        out.insert(
            K_DURATION_SEC.to_string(),
            Value::from(vs.get_project().duration_sec()),
        );
        Ok(Value::Object(out))
    })
}

/// Updates transform, crop, aspect, speed, reverse, freeze, blend, transitions and audio mix on a clip.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Tool arguments (`clip_id` + optional properties).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Updated clip summary.
fn video_set_clip_props(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let clip_id: u64 = req_u64(args, K_CLIP_ID)?;
    let transform: Option<ClipTransform> = match args.get(K_TRANSFORM) {
        Some(v) => Some(validation::deserialize_with_defaults(v, K_TRANSFORM)?),
        None => None,
    };
    let crop: Option<CropRect> = match args.get(K_CROP) {
        Some(v) => Some(validation::deserialize_with_defaults(v, K_CROP)?),
        None => None,
    };
    let aspect: Option<AspectPreset> = opt_str(args, K_ASPECT).map(|s: &str| parse_aspect(Some(s)));
    let speed: Option<f64> = match args.get(K_SPEED) {
        Some(v) => {
            let s: f64 = v.as_f64().ok_or_else(|| ERR_INVALID_ARG.to_string())?;
            if !s.is_finite() || !(0.1..=16.0).contains(&s) {
                return Err(ERR_INVALID_ARG.to_string());
            }
            Some(s)
        }
        None => None,
    };
    let opacity: Option<f32> = args
        .get(K_OPACITY)
        .and_then(Value::as_f64)
        .map(|v: f64| v as f32);
    let blend: Option<BlendMode> = match opt_str(args, K_BLEND) {
        Some(name) => {
            Some(BlendMode::from_key(name).ok_or_else(|| format!("{ERR_INVALID_ARG}: {name}"))?)
        }
        None => None,
    };
    let reversed: Option<bool> = args.get(K_REVERSED).and_then(Value::as_bool);
    let freeze_update: Option<Option<f64>> = args.get(K_FREEZE_FRAME).map(|v: &Value| v.as_f64());
    let transition_in: Option<ClipTransition> = match args.get(K_TRANSITION_IN) {
        Some(v) => Some(validation::deserialize_with_defaults(v, K_TRANSITION_IN)?),
        None => None,
    };
    let transition_out: Option<ClipTransition> = match args.get(K_TRANSITION_OUT) {
        Some(v) => Some(validation::deserialize_with_defaults(v, K_TRANSITION_OUT)?),
        None => None,
    };
    let muted: Option<bool> = args.get(K_MUTED).and_then(Value::as_bool);
    let volume: Option<f32> = args
        .get(K_VOLUME)
        .and_then(Value::as_f64)
        .map(|v: f64| v as f32);
    let fade_in: Option<f64> = args.get(K_FADE_IN_SEC).and_then(Value::as_f64);
    let fade_out: Option<f64> = args.get(K_FADE_OUT_SEC).and_then(Value::as_f64);
    let sandbox_cfg: AgentSandboxConfig = engine.get_sandbox().clone();
    mutate_video(engine, sid, |vs: &mut VideoSession| {
        let proj_w: u32 = vs.get_project().get_width();
        let proj_h: u32 = vs.get_project().get_height();
        let (src_w, src_h): (u32, u32) = if aspect.is_some() {
            resolve_clip_source_dims(vs, &sandbox_cfg, clip_id).unwrap_or((proj_w, proj_h))
        } else {
            (proj_w, proj_h)
        };
        vs.mutate_clip(clip_id, |clip: &mut VideoClip| {
            if let Some(tr) = transform {
                clip.set_transform(tr);
            }
            if let Some(cr) = crop {
                clip.set_crop(cr);
            } else if let Some(asp) = aspect {
                clip.set_crop(asp.fit_crop(src_w, src_h));
            }
            if let Some(spd) = speed {
                clip.set_speed(spd);
            }
            if let Some(op) = opacity {
                clip.set_opacity(op.clamp(0.0, 1.0));
            }
            if let Some(bl) = blend {
                clip.set_blend(bl);
            }
            if let Some(rev) = reversed {
                clip.set_reversed(rev);
            }
            if let Some(fr) = freeze_update {
                clip.set_freeze_frame_sec(fr);
            }
            if let Some(ti) = transition_in {
                clip.set_transition_in(ti);
            }
            if let Some(to) = transition_out {
                clip.set_transition_out(to);
            }
            if let Some(m) = muted {
                clip.set_muted(m);
            }
            if let Some(vol) = volume {
                clip.set_volume(vol.max(0.0));
            }
            if let Some(fi) = fade_in {
                clip.set_fade_in_sec(fi.max(0.0));
            }
            if let Some(fo) = fade_out {
                clip.set_fade_out_sec(fo.max(0.0));
            }
        })?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_CLIP_ID.to_string(), Value::from(clip_id));
        Ok(Value::Object(out))
    })
}

/// Resolves the native pixel dimensions of a clip's underlying source media when known.
///
/// # Arguments
/// - `&VideoSession` - Active timeline session.
/// - `&AgentSandboxConfig` - Sandbox policy governing local image/video reads.
/// - `u64` - Target clip identifier.
///
/// # Returns
/// `Option<(u32, u32)>` - Source `(width, height)` if resolvable from memory frames or media metadata.
fn resolve_clip_source_dims(
    vs: &VideoSession,
    sandbox: &AgentSandboxConfig,
    clip_id: u64,
) -> Option<(u32, u32)> {
    let clip: &VideoClip = vs.find_clip(clip_id)?;
    match clip.get_kind() {
        ClipKind::MemoryFrames { source_id, .. } => vs
            .get_memory_sources()
            .get(source_id)
            .and_then(|frames: &Arc<Vec<Rgba32FImage>>| frames.first())
            .map(Rgba32FImage::dimensions),
        ClipKind::VideoFile { path } => {
            let resolved: PathBuf = sandbox.validate_read_path(path).ok()?;
            VideoIo::probe_file(&resolved.to_string_lossy())
                .ok()
                .filter(|p: &MediaProbe| p.get_width() > 0 && p.get_height() > 0)
                .map(|p: MediaProbe| (p.get_width(), p.get_height()))
        }
        ClipKind::ImageFile { path } => {
            let bytes: Vec<u8> = read_sandboxed_file(sandbox, path).ok()?;
            let ext: &str = path.rsplit('.').next().unwrap_or("");
            let meta: MediaMetadata = Formats::inspect_metadata(&bytes, ext);
            if meta.get_width() > 0 && meta.get_height() > 0 {
                Some((meta.get_width(), meta.get_height()))
            } else {
                None
            }
        }
        _ => None,
    }
}

/// Attaches a full `VideoPsGrade` pipeline to a video or adjustment clip.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Tool arguments (`clip_id`, `grade`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Updated clip confirmation.
fn video_set_clip_grade(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let clip_id: u64 = req_u64(args, K_CLIP_ID)?;
    let raw: &Value = args
        .get(K_GRADE)
        .ok_or_else(|| format!("{ERR_MISSING_ARG}: {K_GRADE}"))?;
    let grade: VideoPsGrade = validation::deserialize_with_defaults(raw, K_GRADE)?;
    mutate_video(engine, sid, |vs: &mut VideoSession| {
        vs.mutate_clip(clip_id, |clip: &mut VideoClip| {
            clip.set_grade(grade);
        })?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_CLIP_ID.to_string(), Value::from(clip_id));
        Ok(Value::Object(out))
    })
}

/// Attaches a geometric, luminosity, or ChromaKey mask to a clip.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Tool arguments (`clip_id`, `mask`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Assigned `mask_id` and mask count.
fn video_add_mask(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let clip_id: u64 = req_u64(args, K_CLIP_ID)?;
    let raw: &Value = args
        .get(K_MASK)
        .ok_or_else(|| format!("{ERR_MISSING_ARG}: {K_MASK}"))?;
    let mut mask: VideoMask = validation::deserialize_at(raw, K_MASK)?;
    mutate_video(engine, sid, |vs: &mut VideoSession| {
        if mask.get_id() == 0 {
            let id: u64 = vs.get_mut_project().allocate_id();
            mask.set_id(id);
        }
        let mask_id: u64 = mask.get_id();
        vs.mutate_clip(clip_id, |clip: &mut VideoClip| {
            clip.get_mut_masks().push(mask);
        })?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_CLIP_ID.to_string(), Value::from(clip_id));
        out.insert(K_MASK_ID.to_string(), Value::from(mask_id));
        Ok(Value::Object(out))
    })
}

/// Runs planar NCC motion tracking across rendered clip frames and optionally binds keyframes to a mask.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Tool arguments (`clip_id`, `patch`, optional `mask_id`, `frame_count`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Tracked motion trajectory and attachment flag.
fn video_track_motion(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let clip_id: u64 = req_u64(args, K_CLIP_ID)?;
    let raw_patch: &Value = args
        .get(K_PATCH)
        .ok_or_else(|| format!("{ERR_MISSING_ARG}: {K_PATCH}"))?;
    let patch: TrackPatch = validation::deserialize_with_defaults(raw_patch, K_PATCH)?;
    let mask_id_opt: Option<u64> = args.get(K_MASK_ID).and_then(Value::as_u64);
    let frame_count: usize = opt_u32(args, K_FRAME_COUNT, 8).clamp(2, 120) as usize;
    mutate_video(engine, sid, |vs: &mut VideoSession| {
        let clip_ref: &VideoClip = vs
            .find_clip(clip_id)
            .ok_or_else(|| ERR_CLIP_NOT_FOUND.to_string())?;
        let start_sec: f64 = clip_ref.get_timeline_start_sec();
        let dur_sec: f64 = clip_ref.timeline_duration_sec().max(1.0e-3);
        let proj_fps: f64 = vs.get_project().get_fps().max(1.0);
        let last_t: f64 = (start_sec + dur_sec - 1.0 / proj_fps).max(start_sec);
        let span: f64 = (last_t - start_sec).max(0.0);
        let step: f64 = if frame_count > 1 && span > 0.0 {
            span / (frame_count - 1) as f64
        } else {
            1.0 / proj_fps
        };
        let eff_fps: f64 = (1.0 / step).max(1.0);
        let mut frames: Vec<Rgba32FImage> = Vec::with_capacity(frame_count);
        for i in 0..frame_count {
            let t: f64 = (start_sec + (i as f64) * step).min(last_t);
            frames.push(vs.render_clip_frame_at(clip_id, t)?);
        }
        let points: Vec<TrackPoint> =
            VideoTracker::track_sequence(&frames, eff_fps, start_sec, &patch)?;
        let mut attached: bool = false;
        if let Some(mid) = mask_id_opt {
            let keyframes: Vec<MaskKeyframe> = VideoTracker::to_mask_keyframes(&points);
            vs.mutate_clip(clip_id, |clip: &mut VideoClip| {
                if let Some(mask) = clip
                    .get_mut_masks()
                    .iter_mut()
                    .find(|m: &&mut VideoMask| m.get_id() == mid)
                {
                    mask.set_keyframes(keyframes);
                    attached = true;
                }
            })?;
        }
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_POINTS_TRACKED.to_string(), Value::from(points.len()));
        out.insert(K_KEYFRAMES_ATTACHED.to_string(), Value::Bool(attached));
        out.insert(
            K_POINTS.to_string(),
            to_value(&points).unwrap_or(Value::Null),
        );
        Ok(Value::Object(out))
    })
}

/// Renders a composited timeline frame at `time_sec`, optionally exporting to a photo session or computing scopes.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Tool arguments (`time_sec`, optional `to_photo_session`, `include_scopes`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Frame dimensions, optional photo session ID and scopes.
fn video_render_frame(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let time_sec: f64 = req_f64(args, K_TIME_SEC)?;
    let to_photo: Option<String> = opt_str(args, K_TO_PHOTO_SESSION).map(str::to_string);
    let include_scopes: bool = opt_bool(args, K_INCLUDE_SCOPES, false);
    let target_sid: String = engine.resolve_session_id(sid)?;
    let (frame, rev): (Rgba32FImage, u64) = {
        let entry: &mut SessionEntry = engine
            .get_mut_sessions()
            .get_mut(&target_sid)
            .ok_or_else(|| ERR_NO_SESSION.to_string())?;
        match entry.get_mut_payload() {
            SessionPayload::Video(vs) => (vs.render_frame_at(time_sec)?, vs.get_revision()),
            SessionPayload::Photo(_) => return Err(ERR_NOT_VIDEO.to_string()),
        }
    };
    let (w, h): (u32, u32) = frame.dimensions();
    let mut out: Map<String, Value> = Map::new();
    out.insert(K_FRAME_WIDTH.to_string(), Value::from(w));
    out.insert(K_FRAME_HEIGHT.to_string(), Value::from(h));
    out.insert(K_TIME_SEC.to_string(), Value::from(time_sec));
    if include_scopes {
        let scopes: ImageScopes = Develop::compute_scopes(&frame, 256, 128, 128);
        out.insert(
            K_SCOPES.to_string(),
            to_value(&scopes).unwrap_or(Value::Null),
        );
    }
    if let Some(photo_sid) = to_photo {
        let doc: Document = Document::new(frame)?;
        engine.check_session_budget(&photo_sid, sandbox::estimate_document_bytes(&doc))?;
        engine.attach_photo(photo_sid.clone(), doc);
        out.insert(K_PHOTO_SESSION_ID.to_string(), Value::String(photo_sid));
    }
    Ok((Some(target_sid), rev, Value::Object(out)))
}

/// Exports the rendered multi-track video timeline to H.264, H.265, VP9, ProRes, GIF, or PNG sequence.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Tool arguments (`output_path`, optional `preset`, optional `options`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Output path and exported frame count.
fn video_export(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let output_path: &str = req_str(args, K_OUTPUT_PATH)?;
    let resolved_out: PathBuf = engine.get_sandbox().validate_write_path(output_path)?;
    let resolved_str: String = resolved_out.to_string_lossy().to_string();
    let base_opts: VideoExportOptions = match args.get(K_DELIVERY_PRESET) {
        Some(v) => {
            let preset: DeliveryPreset = validation::deserialize_at(v, K_DELIVERY_PRESET)?;
            VideoExportOptions::from_preset(preset)
        }
        None => VideoExportOptions::default(),
    };
    let opts: VideoExportOptions = match args.get(K_OPTIONS) {
        Some(v) => {
            if args.get(K_DELIVERY_PRESET).is_some() {
                let mut merged: Value = to_value(base_opts).unwrap_or(Value::Null);
                if let (Some(base_map), Some(patch_map)) = (merged.as_object_mut(), v.as_object()) {
                    for (k, pv) in patch_map {
                        base_map.insert(k.clone(), pv.clone());
                    }
                }
                validation::deserialize_at(&merged, K_OPTIONS)?
            } else {
                validation::deserialize_with_defaults(v, K_OPTIONS)?
            }
        }
        None => base_opts,
    };
    mutate_video(engine, sid, |vs: &mut VideoSession| {
        let frames: usize = VideoIo::export_to_file(vs, &resolved_str, &opts)?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(
            K_OUTPUT_PATH.to_string(),
            Value::String(output_path.to_string()),
        );
        out.insert(K_FRAMES_EXPORTED.to_string(), Value::from(frames));
        Ok(Value::Object(out))
    })
}
