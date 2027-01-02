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

/// Configures full [`AudioEffects`] DSP rack on an audio track or audio clip.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`track_id` or `audio_clip_id`, `effects`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Configured DSP effects and generated FFmpeg filters.
fn video_audio_dsp(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let track_id_opt: Option<u64> = args.get(K_TRACK_ID).and_then(Value::as_u64);
    let clip_id_opt: Option<u64> = args.get(K_AUDIO_CLIP_ID).and_then(Value::as_u64);
    if track_id_opt.is_none() && clip_id_opt.is_none() {
        return Err(ERR_NO_AUDIO_TARGET.to_string());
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
