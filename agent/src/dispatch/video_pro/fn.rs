use super::*;

/// Dispatches all 17 Wave 4 Multi-Track Video NLE tools (keyframes, speed ramps, audio DSP/LUFS/waveform, subtitles, 12 effects + 4-DOF stabilizer, 24 transitions, compound clips, markers, proxies, multicam, slip/slide/roll/ripple).
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `&str` - Dotted tool identifier.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Tool arguments object.
///
/// # Returns
/// `Option<DispatchOutcome>` - Dispatched result when handled.
pub(crate) fn dispatch_video_pro(
    engine: &mut AgentEngine,
    tool: &str,
    sid: Option<&str>,
    args: &Value,
) -> Option<DispatchOutcome> {
    match tool {
        TOOL_VIDEO_SET_KEYFRAME => Some(video_set_keyframe(engine, sid, args)),
        TOOL_VIDEO_SET_SPEED_RAMP => Some(video_set_speed_ramp(engine, sid, args)),
        TOOL_VIDEO_AUDIO_DSP => Some(video_audio_dsp(engine, sid, args)),
        TOOL_VIDEO_MEASURE_LOUDNESS_LUFS => Some(video_measure_loudness_lufs(engine, args)),
        TOOL_VIDEO_AUDIO_WAVEFORM => Some(video_audio_waveform(engine, args)),
        TOOL_VIDEO_IMPORT_SUBTITLES => Some(video_import_subtitles(engine, sid, args)),
        TOOL_VIDEO_EXPORT_SUBTITLES => Some(video_export_subtitles(engine, sid, args)),
        TOOL_VIDEO_ADD_EFFECT => Some(video_add_effect(engine, sid, args)),
        TOOL_VIDEO_SET_TRANSITION => Some(video_set_transition(engine, sid, args)),
        TOOL_VIDEO_CREATE_COMPOUND_CLIP => Some(video_create_compound_clip(engine, sid, args)),
        TOOL_VIDEO_ADD_MARKER => Some(video_add_marker(engine, sid, args)),
        TOOL_VIDEO_SET_PROXY => Some(video_set_proxy(engine, sid, args)),
        TOOL_VIDEO_MULTICAM_SWITCH => Some(video_multicam_switch(engine, sid, args)),
        TOOL_VIDEO_SLIP_TRIM => Some(video_slip_trim(engine, sid, args)),
        TOOL_VIDEO_SLIDE_TRIM => Some(video_slide_trim(engine, sid, args)),
        TOOL_VIDEO_ROLL_TRIM => Some(video_roll_trim(engine, sid, args)),
        TOOL_VIDEO_RIPPLE_INSERT => Some(video_ripple_insert(engine, sid, args)),
        TOOL_VIDEO_EXPORT_EDL => Some(video_export_edl(engine, sid, args)),
        TOOL_VIDEO_IMPORT_EDL => Some(video_import_edl(engine, sid, args)),
        TOOL_VIDEO_EXPORT_FCPXML => Some(video_export_fcpxml(engine, sid, args)),
        TOOL_VIDEO_DETECT_SCENE_CUTS => Some(video_detect_scene_cuts(engine, sid, args)),
        TOOL_VIDEO_DETECT_SILENCE_REGIONS => Some(video_detect_silence_regions(engine, args)),
        TOOL_VIDEO_SPLIT_AT_TIMESTAMPS => Some(video_split_at_timestamps(engine, sid, args)),
        TOOL_VIDEO_EXTRACT_FILMSTRIP => Some(video_extract_filmstrip(engine, args)),
        TOOL_VIDEO_GENERATE_PROXY => Some(video_generate_proxy(engine, sid, args)),
        TOOL_VIDEO_APPLY_LAYOUT_PRESET => Some(video_apply_layout_preset(engine, sid, args)),
        TOOL_VIDEO_ADD_TITLE_PRESET => Some(video_add_title_preset(engine, sid, args)),
        TOOL_VIDEO_MATCH_CLIP_COLOR => Some(video_match_clip_color(engine, sid, args)),
        TOOL_VIDEO_NORMALIZE_LOUDNESS => Some(video_normalize_loudness(args)),
        TOOL_VIDEO_DETECT_BEATS => Some(video_detect_beats(args)),
        TOOL_VIDEO_EXPORT_CHAPTERS => Some(video_export_chapters(engine, sid, args)),
        TOOL_VIDEO_INSERT_FREEZE_FRAME => Some(video_insert_freeze_frame(engine, sid, args)),
        TOOL_VIDEO_REVERSE_CLIP => Some(video_reverse_clip(engine, sid, args)),
        TOOL_VIDEO_AUDIT_HEALTH => Some(video_audit_health(engine, sid)),
        TOOL_VIDEO_MIXDOWN_AUDIO => Some(video_mixdown_audio(args)),
        _ => None,
    }
}

/// Sets or removes a scalar animation keyframe on a video or audio clip.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`clip_id`, `audio_clip`, `param`, `time_sec`, `value`, `interp`, `remove`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Keyframe update summary.
fn video_set_keyframe(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let clip_id: u64 = req_u64(args, K_CLIP_ID)?;
    let is_audio: bool = opt_bool(args, K_AUDIO_CLIP, false);
    let raw_param: &Value = args
        .get(K_PARAM)
        .ok_or_else(|| format!("{ERR_MISSING_ARG}: {K_PARAM}"))?;
    let param: AnimParam = validation::deserialize_at(raw_param, K_PARAM)?;
    let time_sec: f64 = req_f64(args, K_TIME_SEC)?;
    let remove: bool = opt_bool(args, K_REMOVE, false);
    let key: Option<ScalarKeyframe> = if remove {
        None
    } else {
        let value: f32 = req_f32(args, K_VALUE)?;
        let interp: KeyframeInterp = match args.get(K_INTERP) {
            Some(v) => validation::deserialize_at(v, K_INTERP)?,
            None => KeyframeInterp::Linear,
        };
        Some(ScalarKeyframe::new(time_sec, value, interp))
    };
    mutate_video(engine, sid, |vs: &mut VideoSession| {
        let mut removed: bool = false;
        if is_audio {
            vs.mutate_audio_clip(clip_id, |c: &mut AudioClip| {
                if let Some(k) = key {
                    c.set_keyframe(param, k);
                } else {
                    removed = c.remove_keyframe(param, time_sec);
                }
            })?;
        } else {
            vs.mutate_clip(clip_id, |c: &mut VideoClip| {
                if let Some(k) = key {
                    c.set_keyframe(param, k);
                } else {
                    removed = c.remove_keyframe(param, time_sec);
                }
            })?;
        }
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_CLIP_ID.to_string(), Value::from(clip_id));
        out.insert(K_PARAM.to_string(), to_value(param).unwrap_or(Value::Null));
        out.insert(K_TIME_SEC.to_string(), Value::from(time_sec));
        out.insert(K_REMOVED.to_string(), Value::Bool(removed));
        Ok(Value::Object(out))
    })
}

/// Configures piecewise-linear [`SpeedRamp`] keyframes and [`RetimingMode`] on a video clip.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`clip_id`, `keyframes`, `retiming`, `clear`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Updated ramp knot count and duration.
fn video_set_speed_ramp(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let clip_id: u64 = req_u64(args, K_CLIP_ID)?;
    let clear: bool = opt_bool(args, V_CLEAR, false);
    let keys: Vec<SpeedKeyframe> = match args.get(K_KEYFRAMES) {
        Some(v) => validation::deserialize_at(v, K_KEYFRAMES)?,
        None => Vec::new(),
    };
    let retiming_opt: Option<RetimingMode> = match args.get(K_RETIMING) {
        Some(v) => Some(validation::deserialize_at(v, K_RETIMING)?),
        None => None,
    };
    mutate_video(engine, sid, |vs: &mut VideoSession| {
        let mut ramp_len: usize = 0;
        let mut dur_sec: f64 = 0.0;
        vs.mutate_clip(clip_id, |c: &mut VideoClip| {
            if clear || !keys.is_empty() {
                let mut ramp: SpeedRamp = SpeedRamp::new();
                for k in &keys {
                    ramp.set_keyframe(k.get_time_sec(), k.get_speed());
                }
                let _: &mut VideoClip = c.set_speed_ramp(ramp);
            }
            if let Some(rt) = retiming_opt {
                let _: &mut VideoClip = c.set_retiming(rt);
            }
            ramp_len = c.get_speed_ramp().len();
            dur_sec = c.timeline_duration_sec();
        })?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_CLIP_ID.to_string(), Value::from(clip_id));
        out.insert(K_COUNT.to_string(), Value::from(ramp_len));
        out.insert(K_DURATION_SEC.to_string(), Value::from(dur_sec));
        Ok(Value::Object(out))
    })
}

/// Configures full [`AudioEffects`] DSP rack on an audio track/clip, or runs in-place [`AudioFilter`] DSP on interleaved PCM.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`track_id`/`audio_clip_id` + `effects`, or `pcm_samples` + `filters`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Configured DSP effects or before/after PCM loudness telemetry.
fn video_audio_dsp(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    if let (Some(raw_pcm), Some(raw_filters)) = (args.get(K_PCM_SAMPLES), args.get(K_FILTERS)) {
        let mut samples: Vec<f32> = validation::deserialize_at(raw_pcm, K_PCM_SAMPLES)?;
        let filters: Vec<AudioFilter> = validation::deserialize_at(raw_filters, K_FILTERS)?;
        let channels: usize = opt_u32(args, K_CHANNELS, 2).max(1) as usize;
        let sample_rate: u32 = opt_u32(args, K_SAMPLE_RATE, 48000);
        let include_pcm: bool = opt_bool(args, K_INCLUDE_PCM, false);
        let before: LoudnessReport =
            AudioIo::measure_loudness_pcm(&samples, channels, sample_rate)?;
        for flt in &filters {
            flt.process_interleaved(&mut samples, channels, sample_rate);
        }
        let after: LoudnessReport = AudioIo::measure_loudness_pcm(&samples, channels, sample_rate)?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_SAMPLE_COUNT.to_string(), Value::from(samples.len()));
        out.insert(K_CHANNELS.to_string(), Value::from(channels));
        out.insert(K_SAMPLE_RATE.to_string(), Value::from(sample_rate));
        out.insert(K_COUNT.to_string(), Value::from(filters.len()));
        out.insert(
            K_BEFORE.to_string(),
            to_value(before).unwrap_or(Value::Null),
        );
        out.insert(K_AFTER.to_string(), to_value(after).unwrap_or(Value::Null));
        if include_pcm {
            out.insert(
                K_PCM_SAMPLES.to_string(),
                to_value(&samples).unwrap_or(Value::Null),
            );
        }
        return Ok((None, 0, Value::Object(out)));
    }
    let track_id_opt: Option<u64> = args.get(K_TRACK_ID).and_then(Value::as_u64);
    let clip_id_opt: Option<u64> = args.get(K_AUDIO_CLIP_ID).and_then(Value::as_u64);
    if track_id_opt.is_none() && clip_id_opt.is_none() {
        return Err(ERR_AUDIO_DSP_ARGS.to_string());
    }
    let raw: &Value = args
        .get(K_EFFECTS)
        .ok_or_else(|| format!("{ERR_MISSING_ARG}: {K_EFFECTS}"))?;
    let effects: AudioEffects = validation::deserialize_with_defaults(raw, K_EFFECTS)?;
    let filters: Vec<Value> = effects
        .to_ffmpeg_filters()
        .into_iter()
        .map(Value::String)
        .collect();
    mutate_video(engine, sid, |vs: &mut VideoSession| {
        let backup: VideoSession = vs.clone();
        let outcome: Result<(), String> = (|| -> Result<(), String> {
            if let Some(tid) = track_id_opt {
                vs.mutate_audio_track(tid, |t: &mut AudioTrack| {
                    let _: &mut AudioTrack = t.set_effects(effects);
                })?;
            }
            if let Some(cid) = clip_id_opt {
                vs.mutate_audio_clip(cid, |c: &mut AudioClip| {
                    let _: &mut AudioClip = c.set_effects(effects);
                })?;
            }
            Ok(())
        })();
        if let Err(err) = outcome {
            *vs = backup;
            return Err(err);
        }
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_FFMPEG_FILTERS.to_string(), Value::Array(filters));
        out.insert(
            K_EFFECTS.to_string(),
            to_value(effects).unwrap_or(Value::Null),
        );
        Ok(Value::Object(out))
    })
}

/// Measures EBU R128 / ITU-R BS.1770-4 loudness (LUFS, LRA, RMS, True-Peak) from a file or PCM buffer.
///
/// # Arguments
/// - `&AgentEngine` - Engine state.
/// - `&Value` - Arguments (`path` or `pcm_samples` + `channels` + `sample_rate`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Serialized [`LoudnessReport`] JSON.
fn video_measure_loudness_lufs(
    engine: &AgentEngine,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let report: LoudnessReport = if let Some(raw_pcm) = args.get(K_PCM_SAMPLES) {
        let samples: Vec<f32> = validation::deserialize_at(raw_pcm, K_PCM_SAMPLES)?;
        let channels: usize = opt_u32(args, K_CHANNELS, 1).max(1) as usize;
        let sample_rate: u32 = opt_u32(args, K_SAMPLE_RATE, 48000);
        AudioIo::measure_loudness_pcm(&samples, channels, sample_rate)?
    } else if let Some(path) = opt_str(args, K_PATH) {
        let resolved: PathBuf = engine.get_sandbox().validate_read_path(path)?;
        let resolved_str: String = resolved.to_string_lossy().into_owned();
        AudioIo::measure_loudness(&resolved_str)?
    } else {
        return Err(ERR_NO_AUDIO_INPUT.to_string());
    };
    let mut out: Map<String, Value> = Map::new();
    out.insert(
        K_REPORT.to_string(),
        to_value(report).unwrap_or(Value::Null),
    );
    Ok((None, 0, Value::Object(out)))
}

/// Extracts single-level or multi-resolution pyramid audio waveform peaks from a file or PCM buffer.
///
/// # Arguments
/// - `&AgentEngine` - Engine state.
/// - `&Value` - Arguments (`path` or `pcm_samples`, `bucket_count` or `bucket_counts`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Serialized [`WaveformPeaks`] JSON.
fn video_audio_waveform(
    engine: &AgentEngine,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let bucket_count: usize = opt_u32(args, K_BUCKET_COUNT, 128).max(1) as usize;
    let bucket_counts: Vec<usize> = match args.get(K_BUCKET_COUNTS) {
        Some(v) => validation::deserialize_at(v, K_BUCKET_COUNTS)?,
        None => Vec::new(),
    };
    let mut out: Map<String, Value> = Map::new();
    if let Some(raw_pcm) = args.get(K_PCM_SAMPLES) {
        let samples: Vec<f32> = validation::deserialize_at(raw_pcm, K_PCM_SAMPLES)?;
        let channels: usize = opt_u32(args, K_CHANNELS, 1).max(1) as usize;
        let sample_rate: u32 = opt_u32(args, K_SAMPLE_RATE, 48000);
        if !bucket_counts.is_empty() {
            let mut levels: Vec<WaveformPeaks> = Vec::with_capacity(bucket_counts.len());
            for count in bucket_counts {
                levels.push(AudioIo::extract_waveform_peaks_pcm(
                    &samples,
                    channels,
                    sample_rate,
                    count,
                )?);
            }
            out.insert(
                K_PYRAMID.to_string(),
                to_value(&levels).unwrap_or(Value::Null),
            );
        } else {
            let peaks: WaveformPeaks =
                AudioIo::extract_waveform_peaks_pcm(&samples, channels, sample_rate, bucket_count)?;
            out.insert(K_PEAKS.to_string(), to_value(&peaks).unwrap_or(Value::Null));
        }
        return Ok((None, 0, Value::Object(out)));
    }
    if let Some(path) = opt_str(args, K_PATH) {
        let resolved: PathBuf = engine.get_sandbox().validate_read_path(path)?;
        let resolved_str: String = resolved.to_string_lossy().into_owned();
        if !bucket_counts.is_empty() {
            let levels: Vec<WaveformPeaks> =
                AudioIo::extract_waveform_pyramid(&resolved_str, &bucket_counts)?;
            out.insert(
                K_PYRAMID.to_string(),
                to_value(&levels).unwrap_or(Value::Null),
            );
        } else {
            let peaks: WaveformPeaks =
                AudioIo::extract_waveform_peaks(&resolved_str, bucket_count)?;
            out.insert(K_PEAKS.to_string(), to_value(&peaks).unwrap_or(Value::Null));
        }
        return Ok((None, 0, Value::Object(out)));
    }
    Err(ERR_NO_AUDIO_INPUT.to_string())
}

/// Imports SRT, WebVTT, or ASS subtitles onto a new timeline subtitle track.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`name`, `content` or `path`, optional `format`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - New subtitle track ID and detected format.
fn video_import_subtitles(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let name: String = opt_str(args, K_NAME)
        .unwrap_or(V_DEFAULT_SUBTITLE_NAME)
        .to_string();
    let content: String = if let Some(inline) = opt_str(args, K_CONTENT) {
        inline.to_string()
    } else if let Some(path) = opt_str(args, K_PATH) {
        let bytes: Vec<u8> = read_sandboxed_file(engine.get_sandbox(), path)?;
        String::from_utf8(bytes).map_err(|_| ERR_INVALID_UTF8.to_string())?
    } else {
        return Err(ERR_NO_SUBTITLE_INPUT.to_string());
    };
    let fmt: SubtitleFormat = match opt_str(args, K_FORMAT) {
        None | Some(V_AUTO_CAP) => SubtitleIo::detect_format(&content),
        Some(_) => {
            validation::deserialize_at(args.get(K_FORMAT).unwrap_or(&Value::Null), K_FORMAT)?
        }
    };
    mutate_video(engine, sid, |vs: &mut VideoSession| {
        let track_id: u64 = vs.import_subtitles(name, &content, fmt)?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_TRACK_ID.to_string(), Value::from(track_id));
        out.insert(K_FORMAT.to_string(), to_value(fmt).unwrap_or(Value::Null));
        Ok(Value::Object(out))
    })
}

/// Serializes a timeline subtitle track to SRT, WebVTT, or ASS and optionally writes to disk.
///
/// # Arguments
/// - `&AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`track_id`, `format`, optional `output_path`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Exported subtitle content and optional path.
fn video_export_subtitles(
    engine: &AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let track_id: u64 = req_u64(args, K_TRACK_ID)?;
    let raw_fmt: &Value = args
        .get(K_FORMAT)
        .ok_or_else(|| format!("{ERR_MISSING_ARG}: {K_FORMAT}"))?;
    let fmt: SubtitleFormat = validation::deserialize_at(raw_fmt, K_FORMAT)?;
    let output_path_opt: Option<&str> = opt_str(args, K_OUTPUT_PATH);
    if let Some(p) = output_path_opt {
        let _: PathBuf = engine.get_sandbox().validate_write_path(p)?;
    }
    read_video(engine, sid, |vs: &VideoSession| {
        let content: String = vs.export_subtitles(track_id, fmt)?;
        if let Some(p) = output_path_opt {
            write_sandboxed_file(engine.get_sandbox(), p, content.as_bytes())?;
        }
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_TRACK_ID.to_string(), Value::from(track_id));
        out.insert(K_FORMAT.to_string(), to_value(fmt).unwrap_or(Value::Null));
        out.insert(K_BYTES.to_string(), Value::from(content.len()));
        out.insert(K_CONTENT.to_string(), Value::String(content));
        if let Some(p) = output_path_opt {
            out.insert(K_OUTPUT_PATH.to_string(), Value::String(p.to_string()));
        }
        Ok(Value::Object(out))
    })
}

/// Attaches one of 12 composable video effects or executes 4-DOF motion stabilization on a clip.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`clip_id`, `effect`, optional `clear`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Updated effect count and optional 4-DOF telemetry.
fn video_add_effect(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let clip_id: u64 = req_u64(args, K_CLIP_ID)?;
    let clear: bool = opt_bool(args, V_CLEAR, false);
    let effect_opt: Option<&Value> = args.get(K_EFFECT);
    mutate_video(engine, sid, |vs: &mut VideoSession| {
        if clear {
            vs.mutate_clip(clip_id, |c: &mut VideoClip| {
                c.get_mut_effects().clear();
            })?;
        }
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_CLIP_ID.to_string(), Value::from(clip_id));
        if let Some(raw_fx) = effect_opt {
            if let Some(pix) = raw_fx.get(K_PIXELATE) {
                let sz: u32 = req_u32(pix, K_SIZE)?;
                vs.mutate_clip(clip_id, |c: &mut VideoClip| {
                    let _: &mut VideoPsGrade = c.get_mut_grade().set_pixelate_size(sz);
                })?;
            } else if let Some(gl) = raw_fx.get(K_GLITCH) {
                let amt: f32 = req_f32(gl, K_AMOUNT)?;
                vs.mutate_clip(clip_id, |c: &mut VideoClip| {
                    let _: &mut VideoPsGrade = c.get_mut_grade().set_glitch_amount(amt);
                })?;
            } else if let Some(stab) = raw_fx.get(K_STABILIZER) {
                let smooth_r: usize = opt_u32(stab, K_SMOOTH_RADIUS, 2).max(1) as usize;
                let search_r: i32 = opt_i32(stab, K_SEARCH_RADIUS, 8).max(1);
                let req_frames: usize = opt_u32(stab, K_FRAME_COUNT, 12).clamp(2, 120) as usize;
                let apply: bool = opt_bool(stab, K_APPLY, true);
                let (clip_start, clip_dur, proj_fps): (f64, f64, f64) = {
                    let clip: &VideoClip = vs
                        .find_clip(clip_id)
                        .ok_or_else(|| ERR_CLIP_NOT_FOUND.to_string())?;
                    (
                        clip.get_timeline_start_sec(),
                        clip.timeline_duration_sec(),
                        vs.get_project().get_fps(),
                    )
                };
                let step: f64 = if req_frames > 1 {
                    clip_dur / (req_frames as f64)
                } else {
                    1.0 / proj_fps.max(1.0)
                };
                let mut frames: Vec<Rgba32FImage> = Vec::with_capacity(req_frames);
                for idx in 0..req_frames {
                    let t: f64 = clip_start + (idx as f64) * step;
                    frames.push(vs.render_clip_frame_at(clip_id, t)?);
                }
                if frames.len() < 2 {
                    return Err(ERR_NEED_STAB_FRAMES.to_string());
                }
                let mut motions: Vec<Motion4Dof> = Vec::with_capacity(frames.len() - 1);
                for idx in 1..frames.len() {
                    motions.push(VideoTracker::estimate_4dof_motion(
                        &frames[idx - 1],
                        &frames[idx],
                        search_r,
                    ));
                }
                let stabilized: Vec<Rgba32FImage> =
                    VideoTracker::stabilize_sequence(&frames, smooth_r, search_r)?;
                let count: usize = stabilized.len();
                if apply {
                    let source_id: String = format!("stabilized-{clip_id}-{}", vs.get_revision());
                    let sample_fps: f64 = ((count as f64) / clip_dur.max(1.0e-3)).max(1.0);
                    vs.push_undo(UNDO_STABILIZE_CLIP);
                    vs.register_memory_source(source_id.clone(), stabilized);
                    vs.mutate_clip(clip_id, |c: &mut VideoClip| {
                        let _: &mut VideoClip = c
                            .set_kind(ClipKind::MemoryFrames {
                                source_id,
                                fps: sample_fps,
                            })
                            .set_source_in_sec(0.0)
                            .set_source_out_sec(clip_dur)
                            .set_speed(1.0)
                            .set_speed_ramp(SpeedRamp::new())
                            .set_reversed(false);
                    })?;
                }
                out.insert(K_STABILIZED_FRAMES.to_string(), Value::from(count));
                out.insert(
                    K_MOTION_4DOF.to_string(),
                    to_value(&motions).unwrap_or(Value::Null),
                );
            } else {
                let fx: VideoEffect = validation::deserialize_at(raw_fx, K_EFFECT)?;
                vs.mutate_clip(clip_id, |c: &mut VideoClip| {
                    c.add_effect(fx);
                })?;
            }
        }
        let fx_count: usize = vs
            .find_clip(clip_id)
            .map_or(0, |c: &VideoClip| c.get_effects().len());
        out.insert(K_EFFECT_COUNT.to_string(), Value::from(fx_count));
        Ok(Value::Object(out))
    })
}

/// Configures head and/or tail clip transitions across all 24 transition styles.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`clip_id`, `transition_in`, `transition_out`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Updated transitions JSON.
fn video_set_transition(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let clip_id: u64 = req_u64(args, K_CLIP_ID)?;
    let tin: Option<ClipTransition> = match args.get(K_TRANSITION_IN) {
        Some(v) => Some(validation::deserialize_with_defaults(v, K_TRANSITION_IN)?),
        None => None,
    };
    let tout: Option<ClipTransition> = match args.get(K_TRANSITION_OUT) {
        Some(v) => Some(validation::deserialize_with_defaults(v, K_TRANSITION_OUT)?),
        None => None,
    };
    mutate_video(engine, sid, |vs: &mut VideoSession| {
        let mut final_in: ClipTransition = ClipTransition::default();
        let mut final_out: ClipTransition = ClipTransition::default();
        vs.mutate_clip(clip_id, |c: &mut VideoClip| {
            if let Some(t) = tin {
                let _: &mut VideoClip = c.set_transition_in(t);
            }
            if let Some(t) = tout {
                let _: &mut VideoClip = c.set_transition_out(t);
            }
            final_in = c.get_transition_in();
            final_out = c.get_transition_out();
        })?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_CLIP_ID.to_string(), Value::from(clip_id));
        out.insert(
            K_TRANSITION_IN.to_string(),
            to_value(final_in).unwrap_or(Value::Null),
        );
        out.insert(
            K_TRANSITION_OUT.to_string(),
            to_value(final_out).unwrap_or(Value::Null),
        );
        Ok(Value::Object(out))
    })
}

/// Encapsulates selected clips into a nested [`TimelineProject`] compound clip.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`track_id`, `name`, `clip_ids`, optional `start_sec`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - New compound clip ID and duration.
fn video_create_compound_clip(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let name: String = req_str(args, K_NAME)?.to_string();
    let clip_ids: Vec<u64> = validation::deserialize_at(
        args.get(K_CLIP_IDS)
            .ok_or_else(|| format!("{ERR_MISSING_ARG}: {K_CLIP_IDS}"))?,
        K_CLIP_IDS,
    )?;
    let requested_track: Option<u64> = args.get(K_TRACK_ID).and_then(Value::as_u64);
    let requested_start: Option<f64> = args.get(K_START_SEC).and_then(Value::as_f64);
    mutate_video(engine, sid, |vs: &mut VideoSession| {
        let mut selected: Vec<VideoClip> = Vec::new();
        for cid in &clip_ids {
            if let Some(clip) = vs.find_clip(*cid) {
                selected.push(clip.clone());
            }
        }
        if selected.is_empty() {
            return Err(ERR_EMPTY_COMPOUND.to_string());
        }
        let min_start: f64 = selected
            .iter()
            .map(|c: &VideoClip| c.get_timeline_start_sec())
            .fold(f64::INFINITY, f64::min);
        let base_start: f64 = if min_start.is_finite() {
            min_start
        } else {
            0.0
        };
        let mut nested: TimelineProject = TimelineProject::new(
            name.clone(),
            vs.get_project().get_width(),
            vs.get_project().get_height(),
            vs.get_project().get_fps(),
        );
        for clip in &mut selected {
            let rel: f64 = (clip.get_timeline_start_sec() - base_start).max(0.0);
            let _: &mut VideoClip = clip.set_timeline_start_sec(rel);
            let new_nested_id: u64 = nested.allocate_id();
            let _: &mut VideoClip = clip.set_id(new_nested_id);
        }
        if let Some(first_track) = nested.get_mut_video_tracks().first_mut() {
            let _: &mut VideoTrack = first_track.set_clips(selected);
        }
        let track_id: u64 = requested_track
            .or_else(|| {
                vs.get_project()
                    .get_video_tracks()
                    .first()
                    .map(|t: &VideoTrack| t.get_id())
            })
            .ok_or_else(|| ERR_NO_TRACK.to_string())?;
        let start_sec: f64 = requested_start.unwrap_or(base_start);
        let comp_dur: f64 = nested.duration_sec();
        let clip: VideoClip = VideoClip::compound_clip(0, name, nested, start_sec);
        let new_id: u64 = vs.add_video_clip(track_id, clip)?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_CLIP_ID.to_string(), Value::from(new_id));
        out.insert(K_TRACK_ID.to_string(), Value::from(track_id));
        out.insert(K_DURATION_SEC.to_string(), Value::from(comp_dur));
        Ok(Value::Object(out))
    })
}

/// Adds, updates, removes, or lists editorial timeline markers.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`action`, `marker_id`, `time_sec`, `duration_sec`, `name`, `comment`, `color`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Marker ID and marker list.
fn video_add_marker(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let action: &str = opt_str(args, K_ACTION).unwrap_or(V_ADD);
    if action == V_LIST {
        return read_video(engine, sid, |vs: &VideoSession| {
            let mut out: Map<String, Value> = Map::new();
            out.insert(
                K_MARKER_COUNT.to_string(),
                Value::from(vs.get_project().get_markers().len()),
            );
            out.insert(
                K_MARKERS.to_string(),
                to_value(vs.get_project().get_markers()).unwrap_or(Value::Null),
            );
            Ok(Value::Object(out))
        });
    }
    mutate_video(engine, sid, |vs: &mut VideoSession| {
        let mut out: Map<String, Value> = Map::new();
        if action == V_REMOVE {
            let mid: u64 = req_u64(args, K_MARKER_ID)?;
            vs.remove_marker(mid)?;
            out.insert(K_MARKER_ID.to_string(), Value::from(mid));
        } else if action == V_UPDATE {
            let mid: u64 = req_u64(args, K_MARKER_ID)?;
            let time_opt: Option<f64> = args.get(K_TIME_SEC).and_then(Value::as_f64);
            let dur_opt: Option<f64> = args.get(K_DURATION_SEC).and_then(Value::as_f64);
            let name_opt: Option<String> = opt_str(args, K_NAME).map(str::to_string);
            let comment_opt: Option<String> = opt_str(args, K_COMMENT).map(str::to_string);
            let color_opt: Option<[f32; 4]> = match args.get(K_COLOR) {
                Some(v) => Some(parse_rgba(v)?),
                None => None,
            };
            vs.update_marker(mid, |m: &mut TimelineMarker| {
                if let Some(t) = time_opt {
                    let _: &mut TimelineMarker = m.set_time_sec(t);
                }
                if let Some(d) = dur_opt {
                    let _: &mut TimelineMarker = m.set_duration_sec(d);
                }
                if let Some(n) = name_opt {
                    let _: &mut TimelineMarker = m.set_name(n);
                }
                if let Some(c) = comment_opt {
                    let _: &mut TimelineMarker = m.set_comment(c);
                }
                if let Some(col) = color_opt {
                    let _: &mut TimelineMarker = m.set_color(col);
                }
            })?;
            out.insert(K_MARKER_ID.to_string(), Value::from(mid));
        } else {
            let time_sec: f64 = req_f64(args, K_TIME_SEC)?;
            let name: String = opt_str(args, K_NAME)
                .unwrap_or(V_DEFAULT_MARKER_NAME)
                .to_string();
            let mut marker: TimelineMarker = TimelineMarker::new(0, time_sec, name);
            let _: &mut TimelineMarker = marker
                .set_duration_sec(opt_f64(args, K_DURATION_SEC, 0.0))
                .set_comment(opt_str(args, K_COMMENT).unwrap_or("").to_string())
                .set_color(match args.get(K_COLOR) {
                    Some(v) => parse_rgba(v)?,
                    None => DEFAULT_MARKER_COLOR,
                });
            let mid: u64 = vs.add_marker(marker)?;
            out.insert(K_MARKER_ID.to_string(), Value::from(mid));
        }
        out.insert(
            K_MARKER_COUNT.to_string(),
            Value::from(vs.get_project().get_markers().len()),
        );
        Ok(Value::Object(out))
    })
}

/// Attaches or clears a clip proxy media path and optionally toggles project-wide proxy playback.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`clip_id`, `proxy_path`, `use_proxies`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Updated proxy playback state.
fn video_set_proxy(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let clip_id_opt: Option<u64> = args.get(K_CLIP_ID).and_then(Value::as_u64);
    let proxy_opt: Option<Option<String>> = match args.get(K_PROXY_PATH) {
        None => None,
        Some(Value::Null) => Some(None),
        Some(v) => {
            let p: &str = v
                .as_str()
                .ok_or_else(|| format!("{ERR_INVALID_ARG}: {K_PROXY_PATH}"))?;
            let _: PathBuf = engine.get_sandbox().validate_read_path(p)?;
            Some(Some(p.to_string()))
        }
    };
    let use_proxies_opt: Option<bool> = args.get(K_USE_PROXIES).and_then(Value::as_bool);
    if (clip_id_opt.is_none() || proxy_opt.is_none()) && use_proxies_opt.is_none() {
        return Err(ERR_MISSING_PROXY_ARG.to_string());
    }
    mutate_video(engine, sid, |vs: &mut VideoSession| {
        if let (Some(cid), Some(p)) = (clip_id_opt, proxy_opt) {
            vs.mutate_clip(cid, |c: &mut VideoClip| {
                let _: &mut VideoClip = c.set_proxy_path(p);
            })?;
        }
        if let Some(flag) = use_proxies_opt {
            vs.push_undo(UNDO_SET_PROXY);
            let _: &mut TimelineProject = vs.get_mut_project().set_use_proxies(flag);
        }
        let mut out: Map<String, Value> = Map::new();
        out.insert(
            K_USE_PROXIES.to_string(),
            Value::Bool(vs.get_project().get_use_proxies()),
        );
        if let Some(cid) = clip_id_opt {
            out.insert(K_CLIP_ID.to_string(), Value::from(cid));
        }
        Ok(Value::Object(out))
    })
}

/// Creates a [`ClipKind::MultiCam`] clip and/or schedules live non-destructive angle switches.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`track_id`, `clip_id`, `name`, `start_sec`, `duration_sec`, `angles`, `active_angle`, `timeline_sec`, `angle_index`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Multicam clip ID and scheduled switch summary.
fn video_multicam_switch(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let existing_clip_opt: Option<u64> = args.get(K_CLIP_ID).and_then(Value::as_u64);
    let mut parsed_angles: Option<Vec<MultiCamAngle>> = None;
    if let Some(raw_angles) = args.get(K_ANGLES).and_then(Value::as_array) {
        let mut list: Vec<MultiCamAngle> = Vec::with_capacity(raw_angles.len());
        for (idx, item) in raw_angles.iter().enumerate() {
            let mut obj: Map<String, Value> = item
                .as_object()
                .ok_or_else(|| format!("{ERR_INVALID_ARG}: {K_ANGLES}[{idx}]"))?
                .clone();
            if !obj.contains_key(K_SYNC_OFFSET_SEC) {
                obj.insert(K_SYNC_OFFSET_SEC.to_string(), Value::from(0.0));
            }
            let angle: MultiCamAngle =
                validation::deserialize_at(&Value::Object(obj), &format!("{K_ANGLES}[{idx}]"))?;
            sandbox::validate_clip_kind_paths(engine.get_sandbox(), angle.get_kind())?;
            list.push(angle);
        }
        parsed_angles = Some(list);
    }
    if existing_clip_opt.is_none() && parsed_angles.is_none() {
        return Err(ERR_NO_MULTICAM_TARGET.to_string());
    }
    let track_id_opt: Option<u64> = args.get(K_TRACK_ID).and_then(Value::as_u64);
    let name: String = opt_str(args, K_NAME)
        .unwrap_or(V_DEFAULT_MULTICAM_NAME)
        .to_string();
    let start_sec: f64 = opt_f64(args, K_START_SEC, 0.0);
    let duration_sec: f64 = opt_f64(args, K_DURATION_SEC, 5.0);
    let active_angle: usize = opt_u32(args, K_ACTIVE_ANGLE, 0) as usize;
    let switch_t_opt: Option<f64> = args.get(K_TIMELINE_SEC).and_then(Value::as_f64);
    let angle_idx_opt: Option<usize> = args
        .get(K_ANGLE_INDEX)
        .and_then(Value::as_u64)
        .map(|n: u64| n as usize);
    mutate_video(engine, sid, |vs: &mut VideoSession| {
        let clip_id: u64 = if let Some(angles) = parsed_angles {
            let tid: u64 = track_id_opt
                .or_else(|| {
                    vs.get_project()
                        .get_video_tracks()
                        .first()
                        .map(|t: &VideoTrack| t.get_id())
                })
                .ok_or_else(|| ERR_NO_TRACK.to_string())?;
            let kind: ClipKind = ClipKind::MultiCam {
                angles,
                active_angle,
                cuts: Vec::new(),
            };
            let clip: VideoClip = VideoClip::with_kind(0, name, kind, start_sec, 0.0, duration_sec);
            vs.add_video_clip(tid, clip)?
        } else {
            existing_clip_opt.ok_or_else(|| ERR_NO_MULTICAM_TARGET.to_string())?
        };
        if let (Some(t), Some(a_idx)) = (switch_t_opt, angle_idx_opt) {
            vs.switch_multicam_angle(clip_id, t, a_idx)?;
        }
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_CLIP_ID.to_string(), Value::from(clip_id));
        if let Some(a_idx) = angle_idx_opt {
            out.insert(K_ANGLE_INDEX.to_string(), Value::from(a_idx));
        }
        Ok(Value::Object(out))
    })
}

/// Slips a clip's source in/out window without moving its timeline span.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`clip_id`, `delta_source_sec`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Updated source in/out timestamps.
fn video_slip_trim(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let clip_id: u64 = req_u64(args, K_CLIP_ID)?;
    let delta: f64 = req_f64(args, K_DELTA_SOURCE_SEC)?;
    mutate_video(engine, sid, |vs: &mut VideoSession| {
        vs.slip_clip(clip_id, delta)?;
        let clip: &VideoClip = vs
            .find_clip(clip_id)
            .ok_or_else(|| ERR_CLIP_NOT_FOUND.to_string())?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_CLIP_ID.to_string(), Value::from(clip_id));
        out.insert(
            K_SOURCE_IN_SEC.to_string(),
            Value::from(clip.get_source_in_sec()),
        );
        out.insert(
            K_SOURCE_OUT_SEC.to_string(),
            Value::from(clip.get_source_out_sec()),
        );
        Ok(Value::Object(out))
    })
}

/// Slides a clip along its track while symmetrically adjusting adjacent neighbor clips.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`clip_id`, `delta_timeline_sec`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Updated clip timeline start.
fn video_slide_trim(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let clip_id: u64 = req_u64(args, K_CLIP_ID)?;
    let delta: f64 = req_f64(args, K_DELTA_TIMELINE_SEC)?;
    mutate_video(engine, sid, |vs: &mut VideoSession| {
        vs.slide_clip(clip_id, delta)?;
        let clip: &VideoClip = vs
            .find_clip(clip_id)
            .ok_or_else(|| ERR_CLIP_NOT_FOUND.to_string())?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_CLIP_ID.to_string(), Value::from(clip_id));
        out.insert(
            K_START_SEC.to_string(),
            Value::from(clip.get_timeline_start_sec()),
        );
        Ok(Value::Object(out))
    })
}

/// Rolls the shared cut point between two adjacent clips by `delta_sec`.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`left_clip_id`, `right_clip_id`, `delta_sec`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Roll edit confirmation.
fn video_roll_trim(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let left_id: u64 = req_u64(args, K_LEFT_CLIP_ID)?;
    let right_id: u64 = req_u64(args, K_RIGHT_CLIP_ID)?;
    let delta: f64 = req_f64(args, K_DELTA_SEC)?;
    mutate_video(engine, sid, |vs: &mut VideoSession| {
        vs.roll_edit(left_id, right_id, delta)?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_LEFT_CLIP_ID.to_string(), Value::from(left_id));
        out.insert(K_RIGHT_CLIP_ID.to_string(), Value::from(right_id));
        out.insert(K_DELTA_SEC.to_string(), Value::from(delta));
        Ok(Value::Object(out))
    })
}

/// Ripple-inserts a video clip onto a track, shifting downstream clips forward.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`track_id`, `name`, `kind`, `start_sec`, `source_in_sec`, `duration_sec`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Inserted clip ID and updated project duration.
fn video_ripple_insert(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let raw_kind: &Value = args
        .get(K_KIND)
        .ok_or_else(|| format!("{ERR_MISSING_ARG}: {K_KIND}"))?;
    let kind: ClipKind = validation::deserialize_at(raw_kind, K_KIND)?;
    sandbox::validate_clip_kind_paths(engine.get_sandbox(), &kind)?;
    let name: String = opt_str(args, K_NAME)
        .unwrap_or(K_DEFAULT_CLIP_NAME)
        .to_string();
    let start_sec: f64 = req_f64(args, K_START_SEC)?;
    let source_in_sec: f64 = opt_f64(args, K_SOURCE_IN_SEC, 0.0);
    let duration_sec: f64 = req_f64(args, K_DURATION_SEC)?;
    let requested_track: Option<u64> = args.get(K_TRACK_ID).and_then(Value::as_u64);
    mutate_video(engine, sid, |vs: &mut VideoSession| {
        let tid: u64 = requested_track
            .or_else(|| {
                vs.get_project()
                    .get_video_tracks()
                    .first()
                    .map(|t: &VideoTrack| t.get_id())
            })
            .ok_or_else(|| ERR_NO_TRACK.to_string())?;
        let clip: VideoClip = VideoClip::with_kind(
            0,
            name,
            kind,
            start_sec,
            source_in_sec,
            source_in_sec + duration_sec,
        );
        let clip_id: u64 = vs.ripple_insert_clip(tid, clip)?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_CLIP_ID.to_string(), Value::from(clip_id));
        out.insert(K_TRACK_ID.to_string(), Value::from(tid));
        out.insert(
            K_DURATION_SEC.to_string(),
            Value::from(vs.get_project().duration_sec()),
        );
        Ok(Value::Object(out))
    })
}

/// Exports the active video timeline as a standard CMX 3600 EDL document and optionally writes it to disk.
///
/// # Arguments
/// - `&AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`output_path`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Serialized EDL text, byte count and optional output path.
fn video_export_edl(
    engine: &AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let out_path_opt: Option<&str> = opt_str(args, K_OUTPUT_PATH);
    if let Some(p) = out_path_opt {
        let _: PathBuf = engine.get_sandbox().validate_write_path(p)?;
    }
    read_video(engine, sid, |vs: &VideoSession| {
        let edl: String = vs.get_project().to_edl();
        let bytes_len: usize = edl.len();
        if let Some(p) = out_path_opt {
            write_sandboxed_file(engine.get_sandbox(), p, edl.as_bytes())?;
        }
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_EDL.to_string(), Value::String(edl));
        out.insert(K_BYTES.to_string(), Value::from(bytes_len));
        if let Some(p) = out_path_opt {
            out.insert(K_OUTPUT_PATH.to_string(), Value::String(p.to_string()));
        }
        Ok(Value::Object(out))
    })
}

/// Imports a CMX 3600 EDL from inline content or a sandboxed file path into a new multi-track video session.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional explicit target session ID.
/// - `&Value` - Arguments (`content` or `path`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Imported video session summary.
fn video_import_edl(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let path_opt: Option<&str> = opt_str(args, K_PATH);
    let text: String = if let Some(inline) = opt_str(args, K_CONTENT) {
        inline.to_string()
    } else if let Some(path) = path_opt {
        let bytes: Vec<u8> = read_sandboxed_file(engine.get_sandbox(), path)?;
        String::from_utf8(bytes).map_err(|_| ERR_INVALID_UTF8.to_string())?
    } else {
        return Err(ERR_NO_EDL_INPUT.to_string());
    };
    let proj: TimelineProject = TimelineProject::from_edl(&text)?;
    sandbox::validate_timeline_project_paths(engine.get_sandbox(), &proj)?;
    let name: String = proj.get_name().clone();
    let w: u32 = proj.get_width();
    let h: u32 = proj.get_height();
    let fps: f64 = proj.get_fps();
    let dur: f64 = proj.duration_sec();
    let clip_count: usize = proj
        .get_video_tracks()
        .iter()
        .map(|t: &VideoTrack| t.get_clips().len())
        .sum();
    let audio_clip_count: usize = proj
        .get_audio_tracks()
        .iter()
        .map(|t: &AudioTrack| t.get_clips().len())
        .sum();
    let marker_count: usize = proj.get_markers().len();
    let vs: VideoSession = VideoSession::new(proj);
    let target_sid: String = sid
        .map(str::to_string)
        .unwrap_or_else(|| engine.allocate_session_id(PREFIX_EDL_SESSION));
    engine.check_session_budget(&target_sid, sandbox::estimate_video_bytes(&vs))?;
    engine.attach_video(target_sid.clone(), vs);
    if let Some(p) = path_opt
        && let Some(entry) = engine.get_mut_sessions().get_mut(&target_sid)
    {
        entry.set_source_path(Some(p.to_string()));
    }
    let mut out: Map<String, Value> = Map::new();
    out.insert(
        KEY_SESSION_ID.to_string(),
        Value::String(target_sid.clone()),
    );
    out.insert(K_NAME.to_string(), Value::String(name));
    out.insert(K_WIDTH.to_string(), Value::from(w));
    out.insert(K_HEIGHT.to_string(), Value::from(h));
    out.insert("fps".to_string(), Value::from(fps));
    out.insert(K_DURATION_SEC.to_string(), Value::from(dur));
    out.insert(K_CLIP_COUNT.to_string(), Value::from(clip_count));
    out.insert(
        K_AUDIO_CLIP_COUNT.to_string(),
        Value::from(audio_clip_count),
    );
    out.insert(K_MARKER_COUNT.to_string(), Value::from(marker_count));
    Ok((Some(target_sid), 0, Value::Object(out)))
}

/// Exports the active video timeline as Final Cut Pro FCPXML 1.10 and optionally writes it to disk.
///
/// # Arguments
/// - `&AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`output_path`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Serialized FCPXML document, byte count and optional output path.
fn video_export_fcpxml(
    engine: &AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let out_path_opt: Option<&str> = opt_str(args, K_OUTPUT_PATH);
    if let Some(p) = out_path_opt {
        let _: PathBuf = engine.get_sandbox().validate_write_path(p)?;
    }
    read_video(engine, sid, |vs: &VideoSession| {
        let xml: String = vs.get_project().to_fcpxml();
        let bytes_len: usize = xml.len();
        if let Some(p) = out_path_opt {
            write_sandboxed_file(engine.get_sandbox(), p, xml.as_bytes())?;
        }
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_FCPXML.to_string(), Value::String(xml));
        out.insert(K_BYTES.to_string(), Value::from(bytes_len));
        if let Some(p) = out_path_opt {
            out.insert(K_OUTPUT_PATH.to_string(), Value::String(p.to_string()));
        }
        Ok(Value::Object(out))
    })
}

/// Detects hard editorial scene cuts across an open video session or sandboxed local video file.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID when analyzing an open video timeline.
/// - `&Value` - Arguments (`path`, `start_sec`, `end_sec`, `sample_fps`, `max_frames`, `threshold`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Detected cut list, scores and timestamps.
fn video_detect_scene_cuts(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let start_sec: f64 = opt_f64(args, K_START_SEC, 0.0).max(0.0);
    let end_sec_opt: Option<f64> = args.get(K_END_SEC).and_then(Value::as_f64);
    let sample_fps: f64 = opt_f64(args, K_SAMPLE_FPS, 5.0).clamp(0.2, 60.0);
    let max_frames: usize = opt_u32(args, K_MAX_FRAMES, 120).clamp(2, 600) as usize;
    let threshold: f32 = opt_f32(args, K_THRESHOLD, 0.35).clamp(0.01, 1.0);
    let (res_sid, rev, frames): (Option<String>, u64, Vec<Rgba32FImage>) =
        if let Some(path) = opt_str(args, K_PATH) {
            let resolved: PathBuf = engine.get_sandbox().validate_read_path(path)?;
            let resolved_str: String = resolved.to_string_lossy().into_owned();
            let mut dec: StreamingDecoder =
                StreamingDecoder::open(&resolved_str, start_sec, sample_fps, Some((160, 90)))?;
            let target_count: usize = match end_sec_opt {
                Some(end_s) if end_s > start_sec => {
                    (((end_s - start_sec) * sample_fps).ceil() as usize).clamp(2, max_frames)
                }
                _ => max_frames,
            };
            let mut collected: Vec<Rgba32FImage> = Vec::with_capacity(target_count);
            while collected.len() < target_count {
                match dec.next_frame()? {
                    Some(frame) => collected.push(frame),
                    None => break,
                }
            }
            dec.close();
            (None, 0, collected)
        } else {
            let target_sid: String = engine.resolve_session_id(sid)?;
            let entry: &mut SessionEntry = engine
                .get_mut_sessions()
                .get_mut(&target_sid)
                .ok_or_else(|| ERR_NO_SESSION.to_string())?;
            let r: u64 = entry.get_revision();
            let vs: &mut VideoSession = match entry.get_mut_payload() {
                SessionPayload::Video(v) => v,
                SessionPayload::Photo(_) => return Err(ERR_NOT_VIDEO.to_string()),
            };
            let proj_dur: f64 = vs.get_project().duration_sec();
            let end_s: f64 = end_sec_opt.unwrap_or(proj_dur).max(start_sec);
            let span: f64 = (end_s - start_sec).max(0.0);
            let count: usize = ((span * sample_fps).floor() as usize + 1).clamp(2, max_frames);
            let step: f64 = 1.0 / sample_fps;
            let mut collected: Vec<Rgba32FImage> = Vec::with_capacity(count);
            for i in 0..count {
                let t: f64 = start_sec + (i as f64) * step;
                if t > end_s + 1.0e-6 {
                    break;
                }
                collected.push(vs.render_frame_at(t)?);
            }
            (Some(target_sid), r, collected)
        };
    if frames.len() < 2 {
        return Err(ERR_NO_SCENE_FRAMES.to_string());
    }
    let cuts: Vec<SceneCut> = VideoTracker::detect_scene_cuts(&frames, sample_fps, threshold);
    let mut cut_objs: Vec<Value> = Vec::with_capacity(cuts.len());
    let mut timestamps: Vec<Value> = Vec::with_capacity(cuts.len());
    for cut in &cuts {
        let abs_t: f64 = start_sec + cut.get_time_sec();
        let mut m: Map<String, Value> = Map::new();
        m.insert(K_TIME_SEC.to_string(), Value::from(abs_t));
        m.insert(
            K_FRAME_INDEX.to_string(),
            Value::from(cut.get_frame_index()),
        );
        m.insert(K_SCORE.to_string(), Value::from(cut.get_score()));
        cut_objs.push(Value::Object(m));
        timestamps.push(Value::from(abs_t));
    }
    let mut out: Map<String, Value> = Map::new();
    out.insert(K_FRAMES_ANALYZED.to_string(), Value::from(frames.len()));
    out.insert(K_SAMPLE_FPS.to_string(), Value::from(sample_fps));
    out.insert(K_THRESHOLD.to_string(), Value::from(threshold));
    out.insert(K_CUT_COUNT.to_string(), Value::from(cuts.len()));
    out.insert(K_CUTS.to_string(), Value::Array(cut_objs));
    out.insert(K_TIMESTAMPS_SEC.to_string(), Value::Array(timestamps));
    Ok((res_sid, rev, Value::Object(out)))
}

/// Detects contiguous audio silence intervals suitable for automated jump-cut editing.
///
/// # Arguments
/// - `&AgentEngine` - Engine state.
/// - `&Value` - Arguments (`pcm_samples` or `path`, `sample_rate`, `channels`, `threshold_db`, `min_duration_sec`, `bucket_count`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Silence spans and split boundary timestamps.
fn video_detect_silence_regions(
    engine: &AgentEngine,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let threshold_db: f32 = opt_f32(args, K_THRESHOLD_DB, -40.0);
    let min_dur: f64 = opt_f64(args, K_MIN_DURATION_SEC, 0.35);
    let spans: Vec<(f64, f64)> = if let Some(raw_pcm) = args.get(K_PCM_SAMPLES) {
        let samples: Vec<f32> = validation::deserialize_at(raw_pcm, K_PCM_SAMPLES)?;
        let channels: u16 = opt_u32(args, K_CHANNELS, 1).clamp(1, 16) as u16;
        let sample_rate: u32 = opt_u32(args, K_SAMPLE_RATE, 48000).max(1);
        AudioIo::detect_silence_regions(&samples, sample_rate, channels, threshold_db, min_dur)
    } else if let Some(path) = opt_str(args, K_PATH) {
        let resolved: PathBuf = engine.get_sandbox().validate_read_path(path)?;
        let resolved_str: String = resolved.to_string_lossy().into_owned();
        let buckets: usize = opt_u32(args, K_BUCKET_COUNT, 1000).clamp(16, 16384) as usize;
        let peaks: WaveformPeaks = AudioIo::extract_waveform_peaks(&resolved_str, buckets)?;
        let rms: &[f32] = peaks.get_rms_peaks();
        let dur: f64 = peaks.get_duration_sec().max(1.0e-6);
        let eff_sr: u32 = ((rms.len() as f64 / dur).round() as u32).max(1);
        AudioIo::detect_silence_regions(rms, eff_sr, 1, threshold_db, min_dur)
    } else {
        return Err(ERR_NO_AUDIO_INPUT.to_string());
    };
    let mut regions: Vec<Value> = Vec::with_capacity(spans.len());
    let mut splits: Vec<f64> = Vec::with_capacity(spans.len() * 2);
    for &(start_s, end_s) in &spans {
        let mut m: Map<String, Value> = Map::new();
        m.insert(K_START_SEC.to_string(), Value::from(start_s));
        m.insert(K_END_SEC.to_string(), Value::from(end_s));
        m.insert(
            K_DURATION_SEC.to_string(),
            Value::from((end_s - start_s).max(0.0)),
        );
        regions.push(Value::Object(m));
        if start_s > 1.0e-4 {
            splits.push(start_s);
        }
        if end_s > start_s + 1.0e-4 {
            splits.push(end_s);
        }
    }
    let split_vals: Vec<Value> = splits.into_iter().map(Value::from).collect();
    let mut out: Map<String, Value> = Map::new();
    out.insert(K_REGION_COUNT.to_string(), Value::from(regions.len()));
    out.insert(K_THRESHOLD_DB.to_string(), Value::from(threshold_db));
    out.insert(K_MIN_DURATION_SEC.to_string(), Value::from(min_dur));
    out.insert(K_REGIONS.to_string(), Value::Array(regions));
    out.insert(K_SPLIT_TIMESTAMPS_SEC.to_string(), Value::Array(split_vals));
    Ok((None, 0, Value::Object(out)))
}

/// Splits a video clip across an array of timeline cut timestamps in one atomic undoable operation.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`clip_id`, `timestamps`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Resulting clip IDs and piece count.
fn video_split_at_timestamps(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let clip_id: u64 = req_u64(args, K_CLIP_ID)?;
    let raw_ts: &Value = args
        .get(K_TIMESTAMPS)
        .ok_or_else(|| format!("{ERR_MISSING_ARG}: {K_TIMESTAMPS}"))?;
    let timestamps: Vec<f64> = validation::deserialize_at(raw_ts, K_TIMESTAMPS)?;
    mutate_video(engine, sid, |vs: &mut VideoSession| {
        let clip_ids: Vec<u64> = vs.split_at_timestamps(clip_id, &timestamps)?;
        let id_vals: Vec<Value> = clip_ids.iter().map(|&id: &u64| Value::from(id)).collect();
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_CLIP_ID.to_string(), Value::from(clip_id));
        out.insert(K_PIECE_COUNT.to_string(), Value::from(clip_ids.len()));
        out.insert(K_CLIP_IDS.to_string(), Value::Array(id_vals));
        Ok(Value::Object(out))
    })
}

/// Extracts evenly distributed filmstrip thumbnails from a sandboxed video file in one FFmpeg pipe pass.
///
/// # Arguments
/// - `&AgentEngine` - Engine state.
/// - `&Value` - Arguments (`path`, `count`, `thumb_width`, `thumb_height`, `include_base64`, `format`, `output_dir`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Extracted thumbnails metadata, base64 images and optional saved paths.
fn video_extract_filmstrip(
    engine: &AgentEngine,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let path: &str = req_str(args, K_PATH)?;
    let resolved: PathBuf = engine.get_sandbox().validate_read_path(path)?;
    let resolved_str: String = resolved.to_string_lossy().into_owned();
    let count: usize = opt_u32(args, K_COUNT, 8).clamp(1, 256) as usize;
    let thumb_w: u32 = opt_u32(args, K_THUMB_WIDTH, 160).clamp(16, 1920);
    let thumb_h: u32 = opt_u32(args, K_THUMB_HEIGHT, 90).clamp(16, 1080);
    let out_dir_opt: Option<&str> = opt_str(args, K_OUTPUT_DIR);
    let include_b64: bool = opt_bool(args, K_INCLUDE_BASE64_V, out_dir_opt.is_none());
    let fmt: String = opt_str(args, K_FORMAT)
        .unwrap_or(V_JPEG)
        .to_ascii_lowercase();
    let is_png: bool = fmt == K_PNG_EXT;
    let ext: &str = if is_png { K_PNG_EXT } else { V_JPEG };
    let mime: &str = if is_png { MIME_PNG } else { MIME_JPEG };
    if let Some(dir_str) = out_dir_opt {
        for idx in 0..count {
            let file_path: PathBuf =
                Path::new(dir_str).join(format!("{PREFIX_FILMSTRIP_FILE}{idx:03}.{ext}"));
            let _: PathBuf = engine
                .get_sandbox()
                .validate_write_path(&file_path.to_string_lossy())?;
        }
    }
    let frames: Vec<Rgba32FImage> =
        VideoIo::extract_filmstrip(&resolved_str, count, thumb_w, thumb_h)?;
    let mut thumbs: Vec<Value> = Vec::with_capacity(frames.len());
    for (idx, frame) in frames.iter().enumerate() {
        let (fw, fh): (u32, u32) = frame.dimensions();
        let mut item: Map<String, Value> = Map::new();
        item.insert(K_INDEX.to_string(), Value::from(idx));
        item.insert(K_WIDTH.to_string(), Value::from(fw));
        item.insert(K_HEIGHT.to_string(), Value::from(fh));
        if include_b64 || out_dir_opt.is_some() {
            let (_, _, bytes): (u32, u32, Vec<u8>) =
                encode_preview_image(frame, false, fw.max(fh), ext, 85, false, None)?;
            if let Some(dir_str) = out_dir_opt {
                let file_path: PathBuf =
                    Path::new(dir_str).join(format!("{PREFIX_FILMSTRIP_FILE}{idx:03}.{ext}"));
                let path_str: String = file_path.to_string_lossy().into_owned();
                write_sandboxed_file(engine.get_sandbox(), &path_str, &bytes)?;
                item.insert(K_OUTPUT_PATH.to_string(), Value::String(path_str));
            }
            if include_b64 {
                item.insert(K_MIME_TYPE.to_string(), Value::String(mime.to_string()));
                item.insert(
                    K_DATA_BASE64.to_string(),
                    Value::String(encode_base64(&bytes)),
                );
            }
        }
        thumbs.push(Value::Object(item));
    }
    let mut out: Map<String, Value> = Map::new();
    out.insert(K_PATH.to_string(), Value::String(path.to_string()));
    out.insert(K_COUNT.to_string(), Value::from(frames.len()));
    out.insert(K_THUMB_WIDTH.to_string(), Value::from(thumb_w));
    out.insert(K_THUMB_HEIGHT.to_string(), Value::from(thumb_h));
    out.insert(K_THUMBNAILS.to_string(), Value::Array(thumbs));
    Ok((None, 0, Value::Object(out)))
}

/// Generates an ultrafast downscaled H.264 editing proxy video file and optionally attaches it to a timeline clip.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID when `attach_clip_id` is provided.
/// - `&Value` - Arguments (`input_path`, `output_path`, `max_width`, `attach_clip_id`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Probed proxy metadata and optional attached clip ID.
fn video_generate_proxy(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let input_path: &str = req_str(args, K_INPUT_PATH)?;
    let output_path: &str = req_str(args, K_OUTPUT_PATH)?;
    let resolved_in: PathBuf = engine.get_sandbox().validate_read_path(input_path)?;
    let resolved_out: PathBuf = engine.get_sandbox().validate_write_path(output_path)?;
    let max_width: u32 = opt_u32(args, K_MAX_WIDTH, 640).clamp(64, 1920);
    let attach_cid: Option<u64> = args.get(K_ATTACH_CLIP_ID).and_then(Value::as_u64);
    let in_str: String = resolved_in.to_string_lossy().into_owned();
    let out_str: String = resolved_out.to_string_lossy().into_owned();
    let probe: MediaProbe = VideoIo::generate_proxy(&in_str, &out_str, max_width)?;
    let mut out: Map<String, Value> = Map::new();
    out.insert(
        K_INPUT_PATH.to_string(),
        Value::String(input_path.to_string()),
    );
    out.insert(
        K_OUTPUT_PATH.to_string(),
        Value::String(output_path.to_string()),
    );
    out.insert(K_MAX_WIDTH.to_string(), Value::from(max_width));
    out.insert(K_PROBE.to_string(), to_value(probe).unwrap_or(Value::Null));
    if let Some(cid) = attach_cid {
        let (res_sid, rev, _): (Option<String>, u64, Value) =
            mutate_video(engine, sid, |vs: &mut VideoSession| {
                vs.mutate_clip(cid, |c: &mut VideoClip| {
                    let _: &mut VideoClip = c.set_proxy_path(Some(output_path.to_string()));
                })?;
                vs.get_mut_project().set_use_proxies(true);
                Ok(Value::Null)
            })?;
        out.insert(K_ATTACHED_CLIP_ID.to_string(), Value::from(cid));
        return Ok((res_sid, rev, Value::Object(out)));
    }
    Ok((None, 0, Value::Object(out)))
}

/// Applies a commercial split-screen or Picture-in-Picture [`SplitLayout`] preset across target clips atomically.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`clip_ids`, `layout`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Applied layout name and clip IDs.
fn video_apply_layout_preset(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let raw_ids: &Value = args
        .get(K_CLIP_IDS)
        .ok_or_else(|| format!("{ERR_MISSING_ARG}: {K_CLIP_IDS}"))?;
    let clip_ids: Vec<u64> = validation::deserialize_at(raw_ids, K_CLIP_IDS)?;
    let raw_layout: &Value = args
        .get(K_LAYOUT)
        .ok_or_else(|| format!("{ERR_MISSING_ARG}: {K_LAYOUT}"))?;
    let layout: SplitLayout = validation::deserialize_at(raw_layout, K_LAYOUT)?;
    mutate_video(engine, sid, |vs: &mut VideoSession| {
        vs.apply_layout_preset(&clip_ids, layout)?;
        let id_vals: Vec<Value> = clip_ids.iter().map(|&id: &u64| Value::from(id)).collect();
        let mut out: Map<String, Value> = Map::new();
        out.insert(
            K_LAYOUT.to_string(),
            to_value(layout).unwrap_or(Value::Null),
        );
        out.insert(K_CLIP_COUNT.to_string(), Value::from(clip_ids.len()));
        out.insert(K_CLIP_IDS.to_string(), Value::Array(id_vals));
        Ok(Value::Object(out))
    })
}

/// Inserts a choreographed commercial motion-graphics [`TitlePreset`] clip onto a video track.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`preset`, `title`, optional `subtitle`, `track_id`, `start_sec`, `duration_sec`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Assigned title `clip_id`, `track_id` and `preset`.
fn video_add_title_preset(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let raw_preset: &Value = args
        .get(K_PRESET_VID)
        .ok_or_else(|| format!("{ERR_MISSING_ARG}: {K_PRESET_VID}"))?;
    let preset: TitlePreset = validation::deserialize_at(raw_preset, K_PRESET_VID)?;
    let title: String = req_str(args, K_TITLE_VID)?.to_string();
    let subtitle: String = opt_str(args, K_SUBTITLE).unwrap_or("").to_string();
    let start_sec: f64 = req_f64(args, K_START_SEC)?;
    let duration_sec: f64 = req_f64(args, K_DURATION_SEC)?;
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
        let clip_id: u64 =
            vs.add_title_preset(track_id, preset, title, subtitle, start_sec, duration_sec)?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_TRACK_ID.to_string(), Value::from(track_id));
        out.insert(K_CLIP_ID.to_string(), Value::from(clip_id));
        out.insert(
            K_PRESET_VID.to_string(),
            to_value(preset).unwrap_or(Value::Null),
        );
        Ok(Value::Object(out))
    })
}

/// Renders an image from either a photo session or a video session at `time_sec`.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `&str` - Session ID.
/// - `f64` - Timestamp in seconds when reading from a video session.
///
/// # Returns
/// `Result<Rgba32FImage, String>` - Rendered linear RGBA32F frame.
fn render_any_session_frame(
    engine: &mut AgentEngine,
    session_id: &str,
    time_sec: f64,
) -> Result<Rgba32FImage, String> {
    let entry: &mut SessionEntry = engine
        .get_mut_sessions()
        .get_mut(session_id)
        .ok_or_else(|| ERR_NO_SESSION.to_string())?;
    match entry.get_mut_payload() {
        SessionPayload::Photo(doc) => Ok(doc.render()),
        SessionPayload::Video(vs) => vs.render_frame_at(time_sec),
    }
}

/// Matches OKLab color distribution of a photo or video frame against a reference session.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional target session ID.
/// - `&Value` - Arguments (`reference_session_id`, optional `strength`, `time_sec`, `reference_time_sec`, `output_session_id`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Matched session ID, dimensions and applied strength.
fn video_match_clip_color(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let ref_sid: &str = req_str(args, K_REF_SID_VID)?;
    let strength: f32 = opt_f32(args, K_STRENGTH, 1.0);
    let time_sec: f64 = opt_f64(args, K_TIME_SEC, 0.0);
    let ref_time_sec: f64 = opt_f64(args, K_REF_TIME_SEC, 0.0);
    let output_sid_opt: Option<String> = opt_str(args, K_OUTPUT_SESSION).map(str::to_string);
    let target_sid: String = engine.resolve_session_id(sid)?;
    let is_photo: bool = engine.photo_document(&target_sid).is_some();
    if let Some(ref out_id) = output_sid_opt
        && (engine.video_session(out_id).is_some() || (out_id == &target_sid && !is_photo))
    {
        return Err(ERR_MATCH_COLOR_VIDEO_COLLISION.to_string());
    }
    let ref_img: Rgba32FImage = render_any_session_frame(engine, ref_sid, ref_time_sec)?;
    if is_photo && output_sid_opt.is_none() {
        return mutate_photo(engine, Some(&target_sid), |doc: &mut Document| {
            let matched: Rgba32FImage =
                VideoIo::match_clip_color(doc.active_image(), &ref_img, strength);
            let (w, h): (u32, u32) = matched.dimensions();
            doc.edit(Edit::Filter(matched))?;
            let mut out: Map<String, Value> = Map::new();
            out.insert(K_WIDTH.to_string(), Value::from(w));
            out.insert(K_HEIGHT.to_string(), Value::from(h));
            out.insert(K_STRENGTH.to_string(), Value::from(strength));
            Ok(Value::Object(out))
        });
    }
    let src_img: Rgba32FImage = render_any_session_frame(engine, &target_sid, time_sec)?;
    let matched: Rgba32FImage = VideoIo::match_clip_color(&src_img, &ref_img, strength);
    let (w, h): (u32, u32) = matched.dimensions();
    let new_doc: Document = Document::new(matched)?;
    let out_sid: String =
        output_sid_opt.unwrap_or_else(|| engine.allocate_session_id(PREFIX_PHOTO_SESSION));
    engine.check_session_budget(&out_sid, sandbox::estimate_document_bytes(&new_doc))?;
    engine.attach_photo(out_sid.clone(), new_doc);
    let mut out: Map<String, Value> = Map::new();
    out.insert(KEY_SESSION_ID.to_string(), Value::String(out_sid.clone()));
    out.insert(K_WIDTH.to_string(), Value::from(w));
    out.insert(K_HEIGHT.to_string(), Value::from(h));
    out.insert(K_STRENGTH.to_string(), Value::from(strength));
    Ok((Some(out_sid), 0, Value::Object(out)))
}

/// Normalizes interleaved PCM audio to target EBU R128 integrated LUFS with True-Peak limiting.
///
/// # Arguments
/// - `&Value` - Arguments (`pcm_samples`, optional `channels`, `sample_rate`, `target_lufs`, `ceiling_dbtp`, `include_pcm`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Before/after loudness reports and optional normalized PCM.
fn video_normalize_loudness(args: &Value) -> Result<(Option<String>, u64, Value), String> {
    let raw_pcm: &Value = args
        .get(K_PCM_SAMPLES)
        .ok_or_else(|| format!("{ERR_MISSING_ARG}: {K_PCM_SAMPLES}"))?;
    let samples: Vec<f32> = validation::deserialize_at(raw_pcm, K_PCM_SAMPLES)?;
    let channels: usize = opt_u32(args, K_CHANNELS, 2).max(1) as usize;
    let sample_rate: u32 = opt_u32(args, K_SAMPLE_RATE, 48000);
    let target_lufs: f64 = opt_f64(args, K_TARGET_LUFS, -14.0);
    let ceiling_dbtp: f64 = opt_f64(args, K_CEILING_DBTP, -1.0);
    let include_pcm: bool = opt_bool(args, K_INCLUDE_PCM, false);
    let before: LoudnessReport = AudioIo::measure_loudness_pcm(&samples, channels, sample_rate)?;
    let normalized: Vec<f32> =
        AudioIo::normalize_loudness(&samples, channels, sample_rate, target_lufs, ceiling_dbtp)?;
    let after: LoudnessReport = AudioIo::measure_loudness_pcm(&normalized, channels, sample_rate)?;
    let mut out: Map<String, Value> = Map::new();
    out.insert(K_SAMPLE_COUNT.to_string(), Value::from(normalized.len()));
    out.insert(K_CHANNELS.to_string(), Value::from(channels));
    out.insert(K_SAMPLE_RATE.to_string(), Value::from(sample_rate));
    out.insert(K_TARGET_LUFS.to_string(), Value::from(target_lufs));
    out.insert(K_CEILING_DBTP.to_string(), Value::from(ceiling_dbtp));
    out.insert(
        K_BEFORE.to_string(),
        to_value(before).unwrap_or(Value::Null),
    );
    out.insert(K_AFTER.to_string(), to_value(after).unwrap_or(Value::Null));
    if include_pcm {
        out.insert(
            K_PCM_SAMPLES.to_string(),
            to_value(&normalized).unwrap_or(Value::Null),
        );
    }
    Ok((None, 0, Value::Object(out)))
}

/// Detects musical beat timestamps and estimated BPM from interleaved PCM audio.
///
/// # Arguments
/// - `&Value` - Arguments (`pcm_samples`, optional `channels`, `sample_rate`, `min_bpm`, `max_bpm`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Beat count, timestamps in seconds and estimated BPM.
fn video_detect_beats(args: &Value) -> Result<(Option<String>, u64, Value), String> {
    let raw_pcm: &Value = args
        .get(K_PCM_SAMPLES)
        .ok_or_else(|| format!("{ERR_MISSING_ARG}: {K_PCM_SAMPLES}"))?;
    let samples: Vec<f32> = validation::deserialize_at(raw_pcm, K_PCM_SAMPLES)?;
    let channels: u16 = opt_u32(args, K_CHANNELS, 2).clamp(1, 16) as u16;
    let sample_rate: u32 = opt_u32(args, K_SAMPLE_RATE, 48000);
    let min_bpm: f32 = opt_f32(args, K_MIN_BPM, 60.0);
    let max_bpm: f32 = opt_f32(args, K_MAX_BPM, 200.0);
    if min_bpm > max_bpm {
        return Err(ERR_INVALID_BPM_RANGE.to_string());
    }
    let beats: Vec<f64> = AudioIo::detect_beats(&samples, sample_rate, channels, min_bpm, max_bpm);
    let est_bpm: Option<f64> = if beats.len() >= 2 {
        let mut diffs: Vec<f64> = beats
            .windows(2)
            .map(|w: &[f64]| w[1] - w[0])
            .filter(|&d: &f64| d > 1.0e-3)
            .collect();
        diffs.sort_by(f64::total_cmp);
        diffs.get(diffs.len() / 2).map(|&med: &f64| 60.0 / med)
    } else {
        None
    };
    let mut out: Map<String, Value> = Map::new();
    out.insert(K_BEAT_COUNT.to_string(), Value::from(beats.len()));
    out.insert(
        K_BEATS_SEC.to_string(),
        to_value(&beats).unwrap_or(Value::Null),
    );
    out.insert(
        K_ESTIMATED_BPM.to_string(),
        est_bpm.map_or(Value::Null, Value::from),
    );
    Ok((None, 0, Value::Object(out)))
}

/// Exports timeline markers as text chapters or FFmpeg `FFMETADATA1` metadata with optional file output.
///
/// # Arguments
/// - `&AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (optional `format`, optional `output_path`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Serialized chapter string, byte length and optional path.
fn video_export_chapters(
    engine: &AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let format: &str = opt_str(args, K_FORMAT).unwrap_or(V_FORMAT_TEXT);
    let output_path_opt: Option<&str> = opt_str(args, K_OUTPUT_PATH);
    if let Some(p) = output_path_opt {
        let _: PathBuf = engine.get_sandbox().validate_write_path(p)?;
    }
    read_video(engine, sid, |vs: &VideoSession| {
        let chapters: String = match format {
            V_FORMAT_TEXT => vs.get_project().export_chapters_text(),
            V_FORMAT_FFMPEG => vs.get_project().export_ffmpeg_chapters_metadata(),
            other => return Err(format!("{ERR_INVALID_ARG}: {other}")),
        };
        if let Some(p) = output_path_opt {
            write_sandboxed_file(engine.get_sandbox(), p, chapters.as_bytes())?;
        }
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_FORMAT.to_string(), Value::String(format.to_string()));
        out.insert(K_BYTES.to_string(), Value::from(chapters.len()));
        out.insert(K_CHAPTERS.to_string(), Value::String(chapters));
        if let Some(p) = output_path_opt {
            out.insert(K_OUTPUT_PATH.to_string(), Value::String(p.to_string()));
        }
        Ok(Value::Object(out))
    })
}

/// Inserts a held freeze-frame clip at `time_sec` for `hold_sec` seconds on an existing video clip.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`clip_id`, `time_sec`, `hold_sec`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Inserted `freeze_clip_id` and updated timeline duration.
fn video_insert_freeze_frame(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let clip_id: u64 = req_u64(args, K_CLIP_ID)?;
    let time_sec: f64 = req_f64(args, K_TIME_SEC)?;
    let hold_sec: f64 = req_f64(args, K_HOLD_SEC)?;
    mutate_video(engine, sid, |vs: &mut VideoSession| {
        let freeze_clip_id: u64 = vs.insert_freeze_frame(clip_id, time_sec, hold_sec)?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_CLIP_ID.to_string(), Value::from(clip_id));
        out.insert(K_FREEZE_CLIP_ID.to_string(), Value::from(freeze_clip_id));
        out.insert(
            K_DURATION_SEC.to_string(),
            Value::from(vs.get_project().duration_sec()),
        );
        Ok(Value::Object(out))
    })
}

/// Toggles reverse playback direction on a video clip in one undoable operation.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`clip_id`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Clip ID and new `reversed` boolean state.
fn video_reverse_clip(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let clip_id: u64 = req_u64(args, K_CLIP_ID)?;
    mutate_video(engine, sid, |vs: &mut VideoSession| {
        let reversed: bool = vs.reverse_clip(clip_id)?;
        let mut out: Map<String, Value> = Map::new();
        out.insert(K_CLIP_ID.to_string(), Value::from(clip_id));
        out.insert(K_REVERSED.to_string(), Value::Bool(reversed));
        Ok(Value::Object(out))
    })
}

/// Audits timeline project health non-destructively prior to export.
///
/// # Arguments
/// - `&AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Serialized [`ProjectHealthReport`] JSON.
fn video_audit_health(
    engine: &AgentEngine,
    sid: Option<&str>,
) -> Result<(Option<String>, u64, Value), String> {
    read_video(engine, sid, |vs: &VideoSession| {
        let report: ProjectHealthReport = vs.get_project().audit_health();
        let mut out: Map<String, Value> = Map::new();
        out.insert(
            K_REPORT.to_string(),
            to_value(&report).unwrap_or(Value::Null),
        );
        Ok(Value::Object(out))
    })
}

/// Mixes multiple gain/pan-adjusted interleaved PCM tracks with optional lookahead True-Peak limiting.
///
/// # Arguments
/// - `&Value` - Arguments (`tracks`, optional `channels`, `sample_rate`, `master_limiter`, `include_pcm`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Mixdown loudness report, counts and optional PCM output.
fn video_mixdown_audio(args: &Value) -> Result<(Option<String>, u64, Value), String> {
    let raw_tracks: &Vec<Value> = args
        .get(K_TRACKS)
        .and_then(Value::as_array)
        .ok_or_else(|| format!("{ERR_MISSING_ARG}: {K_TRACKS}"))?;
    if raw_tracks.is_empty() {
        return Err(ERR_EMPTY_MIX_TRACKS.to_string());
    }
    let channels: usize = opt_u32(args, K_CHANNELS, 2).max(1) as usize;
    let sample_rate: u32 = opt_u32(args, K_SAMPLE_RATE, 48000);
    let include_pcm: bool = opt_bool(args, K_INCLUDE_PCM, false);
    let limiter: Option<AudioLimiter> = match args.get(K_MASTER_LIMITER) {
        Some(v) => Some(validation::deserialize_with_defaults(v, K_MASTER_LIMITER)?),
        None => None,
    };
    let mut owned: Vec<(Vec<f32>, f32, f32)> = Vec::with_capacity(raw_tracks.len());
    for (idx, item) in raw_tracks.iter().enumerate() {
        let raw_pcm: &Value = item
            .get(K_PCM_SAMPLES)
            .ok_or_else(|| format!("{ERR_MISSING_ARG}: {K_TRACKS}[{idx}].{K_PCM_SAMPLES}"))?;
        let pcm: Vec<f32> =
            validation::deserialize_at(raw_pcm, &format!("{K_TRACKS}[{idx}].{K_PCM_SAMPLES}"))?;
        let gain: f32 = opt_f32(item, K_GAIN, 1.0);
        let pan: f32 = opt_f32(item, K_PAN, 0.0);
        owned.push((pcm, gain, pan));
    }
    let refs: Vec<(&[f32], f32, f32)> = owned
        .iter()
        .map(|(pcm, g, p): &(Vec<f32>, f32, f32)| (pcm.as_slice(), *g, *p))
        .collect();
    let mixed: Vec<f32> = AudioIo::mixdown_audio(&refs, channels, sample_rate, limiter)?;
    let report: LoudnessReport = AudioIo::measure_loudness_pcm(&mixed, channels, sample_rate)?;
    let mut out: Map<String, Value> = Map::new();
    out.insert(K_TRACK_COUNT.to_string(), Value::from(owned.len()));
    out.insert(K_SAMPLE_COUNT.to_string(), Value::from(mixed.len()));
    out.insert(K_CHANNELS.to_string(), Value::from(channels));
    out.insert(K_SAMPLE_RATE.to_string(), Value::from(sample_rate));
    out.insert(
        K_REPORT.to_string(),
        to_value(report).unwrap_or(Value::Null),
    );
    if include_pcm {
        out.insert(
            K_PCM_SAMPLES.to_string(),
            to_value(&mixed).unwrap_or(Value::Null),
        );
    }
    Ok((None, 0, Value::Object(out)))
}
