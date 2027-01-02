use super::*;

/// Formats a non-negative timestamp in seconds as SMPTE `HH:MM:SS:FF` timecode at `fps`.
///
/// # Arguments
/// - `f64` - Timestamp in seconds.
/// - `f64` - Timeline frame rate in frames per second.
///
/// # Returns
/// - `String` - Zero-padded SMPTE timecode string.
pub(crate) fn sec_to_smpte(sec: f64, fps: f64) -> String {
    let rate: u64 = if fps.is_finite() && fps >= 1.0 {
        fps.round().clamp(1.0, 240.0) as u64
    } else {
        30
    };
    let safe_sec: f64 = if sec.is_finite() && sec > 0.0 {
        sec.min(359_999.0)
    } else {
        0.0
    };
    let total_frames: u64 = (safe_sec * rate as f64).round() as u64;
    let ff: u64 = total_frames % rate;
    let total_secs: u64 = total_frames / rate;
    let ss: u64 = total_secs % 60;
    let mm: u64 = (total_secs / 60) % 60;
    let hh: u64 = (total_secs / 3600).min(99);
    format!("{hh:02}:{mm:02}:{ss:02}:{ff:02}")
}

/// Parses a SMPTE `HH:MM:SS:FF` or drop-frame `HH:MM:SS;FF` timecode into seconds at `fps`.
///
/// # Arguments
/// - `&str` - SMPTE timecode token.
/// - `f64` - Reference timeline frame rate in fps.
///
/// # Returns
/// - `Option<f64>` - Parsed timestamp in seconds when well-formed.
fn parse_smpte_to_sec(token: &str, fps: f64) -> Option<f64> {
    let normalized: String = token.trim().replace(';', ":");
    let parts: Vec<&str> = normalized.split(':').collect();
    if parts.len() != 4 {
        return None;
    }
    let hh: u64 = parts[0].parse::<u64>().ok()?;
    let mm: u64 = parts[1].parse::<u64>().ok()?;
    let ss: u64 = parts[2].parse::<u64>().ok()?;
    let ff: u64 = parts[3].parse::<u64>().ok()?;
    let rate: f64 = if fps.is_finite() && fps >= 1.0 {
        fps.round().clamp(1.0, 240.0)
    } else {
        DEFAULT_FPS
    };
    if hh > 99 || mm >= 60 || ss >= 60 || ff as f64 >= rate {
        return None;
    }
    Some((hh * 3600 + mm * 60 + ss) as f64 + ff as f64 / rate)
}

/// Extracts an uppercase CMX 3600 reel token (up to 8 ASCII alphanumeric chars) from a media path.
///
/// # Arguments
/// - `&str` - Source media path or identifier.
///
/// # Returns
/// - `String` - Uppercase CMX 3600 reel token.
fn reel_name_from_path(path: &str) -> String {
    let stem: &str = path
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(EDL_DEFAULT_REEL)
        .split('.')
        .next()
        .unwrap_or(EDL_DEFAULT_REEL);
    let cleaned: String = stem
        .chars()
        .filter(|c: &char| c.is_ascii_alphanumeric())
        .take(8)
        .map(|c: char| c.to_ascii_uppercase())
        .collect();
    if cleaned.is_empty() {
        EDL_DEFAULT_REEL.to_string()
    } else {
        cleaned
    }
}

/// Builds a sanitized uppercase CMX 3600 reel identifier (up to 8 ASCII alphanumeric chars).
///
/// # Arguments
/// - `&VideoClip` - Source video clip.
///
/// # Returns
/// - `String` - Uppercase CMX 3600 reel token.
fn clip_reel_name(clip: &VideoClip) -> String {
    match clip.get_kind() {
        ClipKind::SolidColor { .. } | ClipKind::TextOverlay(_) => EDL_BLACK_REEL.to_string(),
        ClipKind::VideoFile { path } | ClipKind::ImageFile { path } => reel_name_from_path(path),
        _ => EDL_DEFAULT_REEL.to_string(),
    }
}

/// Reports whether a CMX 3600 channel token designates an audio-only track (`A`, `A2`, `AA`, etc.).
///
/// # Arguments
/// - `&str` - Third-column CMX 3600 channel token.
///
/// # Returns
/// - `bool` - True when the event targets audio tracks without video.
fn is_audio_only_edl_channel(channel: &str) -> bool {
    let upper: String = channel.to_ascii_uppercase();
    upper.contains('A') && !upper.contains('V') && !upper.contains('B')
}

/// Exports a [`TimelineProject`] into a standard CMX 3600 EDL document.
///
/// # Arguments
/// - `&TimelineProject` - Source timeline project.
///
/// # Returns
/// - `String` - CMX 3600 EDL text interoperable with Premiere Pro, DaVinci Resolve and Avid.
pub(crate) fn export_project_edl(project: &TimelineProject) -> String {
    let fps: f64 = if project.get_fps().is_finite() && project.get_fps() >= 1.0 {
        project.get_fps()
    } else {
        DEFAULT_FPS
    };
    let mut out: String = String::new();
    let safe_title: String = sanitize_edl_line(project.get_name());
    out.push_str(&format!("{EDL_PREFIX_TITLE} {safe_title}\n"));
    out.push_str(&format!("{EDL_FCM_NDF}\n"));
    out.push_str(&format!("{EDL_PREFIX_FPS} {fps:.3}\n\n"));
    let mut event_num: usize = 1;
    for track in project.get_video_tracks() {
        if track.get_adjustment_track() {
            continue;
        }
        for clip in track.get_clips() {
            let reel: String = clip_reel_name(clip);
            let tr: ClipTransition = clip.get_transition_in();
            let tr_frames: u64 = (tr.get_duration_sec().max(0.0) * fps)
                .round()
                .clamp(1.0, 999.0) as u64;
            let tr_code: String = match tr.get_kind() {
                TransitionKind::None => EDL_TRANS_CUT.to_string(),
                TransitionKind::Crossfade
                | TransitionKind::Dissolve
                | TransitionKind::FadeBlack
                | TransitionKind::DipBlack
                | TransitionKind::FadeWhite
                | TransitionKind::DipWhite => format!("D    {tr_frames:03}"),
                _ => format!("W001 {tr_frames:03}"),
            };
            let src_in: String = sec_to_smpte(clip.get_source_in_sec(), fps);
            let src_out: String = sec_to_smpte(clip.get_source_out_sec(), fps);
            let rec_in: String = sec_to_smpte(clip.get_timeline_start_sec(), fps);
            let rec_out: String = sec_to_smpte(clip.timeline_end_sec(), fps);
            out.push_str(&format!(
                "{event_num:03}  {reel:<8} V     {tr_code} {src_in} {src_out} {rec_in} {rec_out}\n"
            ));
            let safe_name: String = sanitize_edl_line(clip.get_name());
            out.push_str(&format!("{EDL_PREFIX_CLIP_NAME} {safe_name}\n"));
            if let ClipKind::VideoFile { path } | ClipKind::ImageFile { path } = clip.get_kind() {
                let safe_path: String = sanitize_edl_line(path);
                out.push_str(&format!("{EDL_PREFIX_SOURCE_FILE} {safe_path}\n"));
            }
            out.push('\n');
            event_num += 1;
        }
    }
    for atrack in project.get_audio_tracks() {
        for aclip in atrack.get_clips() {
            let reel: String = reel_name_from_path(aclip.get_source_path());
            let src_in: String = sec_to_smpte(aclip.get_source_in_sec(), fps);
            let src_out: String = sec_to_smpte(aclip.get_source_out_sec(), fps);
            let rec_in: String = sec_to_smpte(aclip.get_timeline_start_sec(), fps);
            let rec_out: String = sec_to_smpte(aclip.timeline_end_sec(), fps);
            out.push_str(&format!(
                "{event_num:03}  {reel:<8} A     {EDL_TRANS_CUT} {src_in} {src_out} {rec_in} {rec_out}\n"
            ));
            let safe_name: String = sanitize_edl_line(aclip.get_name());
            let safe_path: String = sanitize_edl_line(aclip.get_source_path());
            out.push_str(&format!("{EDL_PREFIX_CLIP_NAME} {safe_name}\n"));
            if !safe_path.trim().is_empty() {
                out.push_str(&format!("{EDL_PREFIX_SOURCE_FILE} {safe_path}\n"));
            }
            out.push('\n');
            event_num += 1;
        }
    }
    for marker in project.get_markers() {
        let tc: String = sec_to_smpte(marker.get_time_sec(), fps);
        let safe_marker: String = sanitize_edl_line(marker.get_name());
        out.push_str(&format!(
            "{EDL_PREFIX_LOC} {tc} {EDL_LOC_COLOR_CYAN} {safe_marker}\n"
        ));
    }
    out
}

/// Replaces embedded CR/LF characters with single spaces so EDL comment lines remain single-line.
///
/// # Arguments
/// - `&str` - Raw metadata text.
///
/// # Returns
/// - `String` - Single-line sanitized text.
fn sanitize_edl_line(raw: &str) -> String {
    raw.replace(['\r', '\n'], " ")
}

/// Parses a CMX 3600 EDL document into a multi-track [`TimelineProject`].
///
/// # Arguments
/// - `&str` - Raw UTF-8 CMX 3600 EDL text.
///
/// # Returns
/// - `Result<TimelineProject, String>` - Reconstructed timeline project or parse error.
pub(crate) fn import_project_edl(text: &str) -> Result<TimelineProject, String> {
    let mut title: String = DEFAULT_PROJECT_NAME.to_string();
    let mut fps: f64 = DEFAULT_FPS;
    for raw in text.lines() {
        let line: &str = raw.trim();
        if let Some(rest) = line.strip_prefix(EDL_PREFIX_TITLE) {
            let trimmed: &str = rest.trim();
            if !trimmed.is_empty() {
                title = trimmed.to_string();
            }
        } else if let Some(rest) = line.strip_prefix(EDL_PREFIX_FPS)
            && let Ok(parsed) = rest.trim().parse::<f64>()
            && parsed.is_finite()
            && (1.0..=240.0).contains(&parsed)
        {
            fps = parsed;
        }
    }
    let mut project: TimelineProject =
        TimelineProject::new(title, DEFAULT_WIDTH, DEFAULT_HEIGHT, fps);
    let mut clips: Vec<VideoClip> = Vec::new();
    let mut audio_clips: Vec<AudioClip> = Vec::new();
    let mut last_is_audio: Option<bool> = None;
    for raw in text.lines() {
        let line: &str = raw.trim();
        if line.is_empty() {
            continue;
        }
        if let Some(rest) = line.strip_prefix(EDL_PREFIX_CLIP_NAME) {
            let name: &str = rest.trim();
            if !name.is_empty() {
                if last_is_audio == Some(true) {
                    if let Some(last) = audio_clips.last_mut() {
                        last.set_name(name.to_string());
                    }
                } else if let Some(last) = clips.last_mut() {
                    last.set_name(name.to_string());
                }
            }
            continue;
        }
        if let Some(rest) = line.strip_prefix(EDL_PREFIX_SOURCE_FILE) {
            let path: &str = rest.trim();
            if !path.is_empty() {
                if last_is_audio == Some(true) {
                    if let Some(last) = audio_clips.last_mut() {
                        last.set_source_path(path.to_string());
                    }
                } else if let Some(last) = clips.last_mut() {
                    last.set_kind(ClipKind::VideoFile {
                        path: path.to_string(),
                    });
                }
            }
            continue;
        }
        if let Some(rest) = line.strip_prefix(EDL_PREFIX_LOC) {
            let mut parts: SplitWhitespace<'_> = rest.split_whitespace();
            if let Some(tc_tok) = parts.next()
                && let Some(t_sec) = parse_smpte_to_sec(tc_tok, fps)
            {
                let _color_tok: Option<&str> = parts.next();
                let label: String = parts.collect::<Vec<&str>>().join(" ");
                let marker_name: String = if label.is_empty() {
                    EDL_DEFAULT_MARKER_NAME.to_string()
                } else {
                    label
                };
                let mid: u64 = project.allocate_id();
                project
                    .get_mut_markers()
                    .push(TimelineMarker::new(mid, t_sec, marker_name));
            }
            continue;
        }
        let tokens: Vec<&str> = line.split_whitespace().collect();
        if tokens.len() < 8 || tokens[0].parse::<u32>().is_err() {
            continue;
        }
        let n: usize = tokens.len();
        let Some(src_in) = parse_smpte_to_sec(tokens[n - 4], fps) else {
            continue;
        };
        let Some(src_out) = parse_smpte_to_sec(tokens[n - 3], fps) else {
            continue;
        };
        let Some(rec_in) = parse_smpte_to_sec(tokens[n - 2], fps) else {
            continue;
        };
        let Some(rec_out) = parse_smpte_to_sec(tokens[n - 1], fps) else {
            continue;
        };
        if src_out <= src_in || rec_out <= rec_in {
            continue;
        }
        let reel: &str = tokens[1];
        let channel_tok: &str = tokens[2];
        if is_audio_only_edl_channel(channel_tok) {
            let cid: u64 = project.allocate_id();
            let aclip: AudioClip = AudioClip::from_file(
                cid,
                reel.to_string(),
                reel.to_string(),
                rec_in,
                src_in,
                src_out,
            );
            audio_clips.push(aclip);
            last_is_audio = Some(true);
            continue;
        }
        let trans_tok: &str = tokens[3];
        let dur_frames: f64 = if n >= 9 {
            tokens[4].parse::<f64>().unwrap_or(0.0).max(0.0)
        } else {
            0.0
        };
        let transition_in: ClipTransition = if trans_tok.starts_with('D') {
            let mut tr: ClipTransition = ClipTransition::default();
            tr.set_kind(TransitionKind::Dissolve)
                .set_duration_sec((dur_frames / fps).max(0.0));
            tr
        } else if trans_tok.starts_with('W') {
            let mut tr: ClipTransition = ClipTransition::default();
            tr.set_kind(TransitionKind::WipeLeft)
                .set_duration_sec((dur_frames / fps).max(0.0));
            tr
        } else {
            ClipTransition::default()
        };
        let kind: ClipKind = if reel.eq_ignore_ascii_case(EDL_BLACK_REEL) {
            ClipKind::SolidColor {
                rgba: [0.0, 0.0, 0.0, 1.0],
            }
        } else {
            ClipKind::VideoFile {
                path: reel.to_string(),
            }
        };
        let cid: u64 = project.allocate_id();
        let mut clip: VideoClip =
            VideoClip::with_kind(cid, reel.to_string(), kind, rec_in, src_in, src_out);
        let speed: f64 = ((src_out - src_in) / (rec_out - rec_in)).clamp(0.1, 16.0);
        clip.set_speed(speed).set_transition_in(transition_in);
        clips.push(clip);
        last_is_audio = Some(false);
    }
    if clips.is_empty() && audio_clips.is_empty() {
        return Err(ERR_EDL_FORMAT.to_string());
    }
    clips.sort_by(|a: &VideoClip, b: &VideoClip| {
        a.get_timeline_start_sec()
            .total_cmp(&b.get_timeline_start_sec())
    });
    audio_clips.sort_by(|a: &AudioClip, b: &AudioClip| {
        a.get_timeline_start_sec()
            .total_cmp(&b.get_timeline_start_sec())
    });
    project.get_mut_video_tracks()[0].set_clips(clips);
    if !project.get_audio_tracks().is_empty() {
        project.get_mut_audio_tracks()[0].set_clips(audio_clips);
    }
    project
        .get_mut_markers()
        .sort_by(|a: &TimelineMarker, b: &TimelineMarker| {
            a.get_time_sec().total_cmp(&b.get_time_sec())
        });
    Ok(project)
}

/// Escapes reserved XML characters (`&`, `<`, `>`, `"`, `'`) in text or attribute values.
///
/// # Arguments
/// - `&str` - Raw UTF-8 input string.
///
/// # Returns
/// - `String` - XML-safe escaped string.
fn xml_escape(raw: &str) -> String {
    let mut out: String = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '&' => out.push_str(XML_ENT_AMP),
            '<' => out.push_str(XML_ENT_LT),
            '>' => out.push_str(XML_ENT_GT),
            '"' => out.push_str(XML_ENT_QUOT),
            '\'' => out.push_str(XML_ENT_APOS),
            '\t' | '\n' | '\r' => out.push(ch),
            c if c.is_control() => {}
            other => out.push(other),
        }
    }
    out
}

/// Formats seconds as an FCPXML rational time string (e.g. `1200/3000s` or `0s`).
///
/// # Arguments
/// - `f64` - Time value in seconds.
/// - `f64` - Timeline frame rate in fps.
///
/// # Returns
/// - `String` - Rational FCPXML timestamp string.
fn sec_to_fcpxml_time(sec: f64, fps: f64) -> String {
    if !sec.is_finite() || sec <= 0.0 {
        return FCPXML_ZERO_SEC.to_string();
    }
    let rate: u64 = if fps.is_finite() && fps >= 1.0 {
        fps.round().clamp(1.0, 240.0) as u64
    } else {
        30
    };
    let frames: u64 = (sec.min(359_999.0) * rate as f64).round() as u64;
    if frames == 0 {
        FCPXML_ZERO_SEC.to_string()
    } else {
        format!("{frames}/{rate}s")
    }
}

/// Exports a [`TimelineProject`] as a well-formed Final Cut Pro FCPXML 1.9 document.
///
/// # Arguments
/// - `&TimelineProject` - Source multi-track timeline project.
///
/// # Returns
/// - `String` - Well-formed FCPXML 1.9 document text.
pub(crate) fn export_project_fcpxml(project: &TimelineProject) -> String {
    let fps: f64 = if project.get_fps().is_finite() && project.get_fps() >= 1.0 {
        project.get_fps()
    } else {
        DEFAULT_FPS
    };
    let rate_u64: u64 = fps.round().clamp(1.0, 240.0) as u64;
    let width: u32 = project.get_width();
    let height: u32 = project.get_height();
    let mut asset_ids: BTreeMap<String, String> = BTreeMap::new();
    let mut asset_xml: String = String::new();
    let mut next_res: usize = 2;
    for track in project.get_video_tracks() {
        for clip in track.get_clips() {
            if let ClipKind::VideoFile { path } | ClipKind::ImageFile { path } = clip.get_kind()
                && !asset_ids.contains_key(path)
            {
                let rid: String = format!("r{next_res}");
                next_res += 1;
                let esc_name: String = xml_escape(clip.get_name());
                let esc_path: String = xml_escape(path);
                let dur_str: String = sec_to_fcpxml_time(clip.get_source_out_sec().max(0.1), fps);
                asset_xml.push_str(&format!(
                    "        <asset id=\"{rid}\" name=\"{esc_name}\" src=\"file://{esc_path}\" start=\"{FCPXML_ZERO_SEC}\" duration=\"{dur_str}\" hasVideo=\"1\" hasAudio=\"1\"/>\n"
                ));
                asset_ids.insert(path.clone(), rid);
            }
        }
    }
    for atrack in project.get_audio_tracks() {
        for aclip in atrack.get_clips() {
            let path: &String = aclip.get_source_path();
            if !asset_ids.contains_key(path) {
                let rid: String = format!("r{next_res}");
                next_res += 1;
                let esc_name: String = xml_escape(aclip.get_name());
                let esc_path: String = xml_escape(path);
                let dur_str: String = sec_to_fcpxml_time(aclip.get_source_out_sec().max(0.1), fps);
                asset_xml.push_str(&format!(
                    "        <asset id=\"{rid}\" name=\"{esc_name}\" src=\"file://{esc_path}\" start=\"{FCPXML_ZERO_SEC}\" duration=\"{dur_str}\" hasVideo=\"0\" hasAudio=\"1\"/>\n"
                ));
                asset_ids.insert(path.clone(), rid);
            }
        }
    }
    let proj_name: String = xml_escape(project.get_name());
    let total_dur: String = sec_to_fcpxml_time(project.duration_sec(), fps);
    let mut out: String = String::new();
    out.push_str(FCPXML_HEADER);
    out.push_str(FCPXML_RESOURCES_OPEN);
    out.push_str(&format!(
        "        <format id=\"r1\" name=\"FFVideoFormat{height}p{rate_u64}\" frameDuration=\"1/{rate_u64}s\" width=\"{width}\" height=\"{height}\"/>\n"
    ));
    out.push_str(&asset_xml);
    out.push_str(FCPXML_RESOURCES_CLOSE);
    out.push_str(FCPXML_LIBRARY_OPEN);
    out.push_str(&format!("        <event name=\"{FCPXML_EVENT_NAME}\">\n"));
    out.push_str(&format!("            <project name=\"{proj_name}\">\n"));
    out.push_str(&format!(
        "                <sequence format=\"r1\" duration=\"{total_dur}\" tcStart=\"{FCPXML_ZERO_SEC}\" tcFormat=\"NDF\">\n"
    ));
    out.push_str(FCPXML_SPINE_OPEN);
    for (ti, track) in project.get_video_tracks().iter().enumerate() {
        let lane_attr: String = if ti == 0 {
            String::new()
        } else {
            format!(" lane=\"{ti}\"")
        };
        for clip in track.get_clips() {
            let tr: ClipTransition = clip.get_transition_in();
            if tr.get_kind() != TransitionKind::None && tr.get_duration_sec() > 0.0 {
                let tr_name: &str = match tr.get_kind() {
                    TransitionKind::Crossfade
                    | TransitionKind::Dissolve
                    | TransitionKind::FadeBlack
                    | TransitionKind::DipBlack
                    | TransitionKind::FadeWhite
                    | TransitionKind::DipWhite => FCPXML_TRANS_DISSOLVE,
                    _ => FCPXML_TRANS_WIPE,
                };
                let tr_off: String = sec_to_fcpxml_time(clip.get_timeline_start_sec(), fps);
                let tr_dur: String = sec_to_fcpxml_time(tr.get_duration_sec(), fps);
                out.push_str(&format!(
                    "                        <transition name=\"{tr_name}\" offset=\"{tr_off}\" duration=\"{tr_dur}\"/>\n"
                ));
            }
            let esc_name: String = xml_escape(clip.get_name());
            let off_str: String = sec_to_fcpxml_time(clip.get_timeline_start_sec(), fps);
            let dur_str: String = sec_to_fcpxml_time(clip.timeline_duration_sec(), fps);
            let start_str: String = sec_to_fcpxml_time(clip.get_source_in_sec(), fps);
            match clip.get_kind() {
                ClipKind::VideoFile { path } | ClipKind::ImageFile { path } => {
                    if let Some(rid) = asset_ids.get(path) {
                        out.push_str(&format!(
                            "                        <asset-clip ref=\"{rid}\" name=\"{esc_name}\"{lane_attr} offset=\"{off_str}\" duration=\"{dur_str}\" start=\"{start_str}\"/>\n"
                        ));
                    }
                }
                ClipKind::TextOverlay(style) => {
                    let esc_text: String = xml_escape(style.get_text());
                    out.push_str(&format!(
                        "                        <title name=\"{esc_name}\"{lane_attr} offset=\"{off_str}\" duration=\"{dur_str}\" start=\"{start_str}\"><text>{esc_text}</text></title>\n"
                    ));
                }
                _ => {
                    out.push_str(&format!(
                        "                        <gap name=\"{esc_name}\"{lane_attr} offset=\"{off_str}\" duration=\"{dur_str}\" start=\"{start_str}\"/>\n"
                    ));
                }
            }
        }
    }
    for (ai, atrack) in project.get_audio_tracks().iter().enumerate() {
        let lane_num: i64 = -(ai as i64 + 1);
        for aclip in atrack.get_clips() {
            if let Some(rid) = asset_ids.get(aclip.get_source_path()) {
                let esc_name: String = xml_escape(aclip.get_name());
                let off_str: String = sec_to_fcpxml_time(aclip.get_timeline_start_sec(), fps);
                let dur_str: String = sec_to_fcpxml_time(aclip.timeline_duration_sec(), fps);
                let start_str: String = sec_to_fcpxml_time(aclip.get_source_in_sec(), fps);
                out.push_str(&format!(
                    "                        <asset-clip ref=\"{rid}\" name=\"{esc_name}\" lane=\"{lane_num}\" offset=\"{off_str}\" duration=\"{dur_str}\" start=\"{start_str}\"/>\n"
                ));
            }
        }
    }
    for marker in project.get_markers() {
        let m_start: String = sec_to_fcpxml_time(marker.get_time_sec(), fps);
        let m_dur_val: f64 = if marker.get_duration_sec() > 0.0 {
            marker.get_duration_sec()
        } else {
            FCPXML_POINT_MARKER_DUR
        };
        let m_dur: String = sec_to_fcpxml_time(m_dur_val, fps);
        let m_val: String = xml_escape(marker.get_name());
        let m_note: String = xml_escape(marker.get_comment());
        out.push_str(&format!(
            "                        <marker start=\"{m_start}\" duration=\"{m_dur}\" value=\"{m_val}\" note=\"{m_note}\"/>\n"
        ));
    }
    out.push_str(FCPXML_BODY_CLOSE);
    out.push_str(FCPXML_FOOTER);
    out
}

/// Converts a timeline timestamp or duration in seconds into finite clamped chapter milliseconds.
///
/// # Arguments
/// - `f64` - Timestamp or duration in seconds.
///
/// # Returns
/// - `u64` - Finite millisecond timestamp clamped to `0..=MAX_CHAPTER_TIME_SEC * 1000`.
fn sec_to_chapter_ms(sec: f64) -> u64 {
    if sec.is_finite() && sec > 0.0 {
        (sec.min(MAX_CHAPTER_TIME_SEC) * 1000.0).round() as u64
    } else {
        0
    }
}

/// Formats a non-negative chapter timestamp as `MM:SS` (or `HH:MM:SS` when `>= 1 hour` or `use_hours`).
///
/// # Arguments
/// - `f64` - Timestamp in seconds.
/// - `bool` - Whether to force `HH:MM:SS` formatting.
///
/// # Returns
/// - `String` - YouTube-compatible chapter timestamp string.
fn format_chapter_timestamp(sec: f64, use_hours: bool) -> String {
    let total: u64 = if sec.is_finite() && sec > 0.0 {
        sec.floor().min(MAX_CHAPTER_TIME_SEC) as u64
    } else {
        0
    };
    let hh: u64 = total / 3600;
    let mm: u64 = (total / 60) % 60;
    let ss: u64 = total % 60;
    if use_hours || hh > 0 {
        format!("{hh:02}:{mm:02}:{ss:02}")
    } else {
        format!("{mm:02}:{ss:02}")
    }
}

/// Escapes reserved FFmpeg metadata characters (`=`, `;`, `#`, `\`, `\n`, `\r`).
///
/// # Arguments
/// - `&str` - Raw chapter title text.
///
/// # Returns
/// - `String` - Escaped FFmpeg metadata value.
fn escape_ffmetadata(raw: &str) -> String {
    let mut out: String = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '=' | ';' | '#' | '\\' => {
                out.push('\\');
                out.push(ch);
            }
            '\n' | '\r' => out.push(' '),
            other => out.push(other),
        }
    }
    out
}

/// Exports timeline [`TimelineMarker`]s as YouTube / podcast chapter text (`MM:SS Title` per line).
///
/// # Arguments
/// - `&TimelineProject` - Source timeline project holding editorial markers.
///
/// # Returns
/// - `String` - Chronological chapter description text.
pub(crate) fn export_project_chapters_text(project: &TimelineProject) -> String {
    let mut markers: Vec<&TimelineMarker> = project.get_markers().iter().collect();
    if markers.is_empty() {
        return String::new();
    }
    markers.sort_by(|a: &&TimelineMarker, b: &&TimelineMarker| {
        sec_to_chapter_ms(a.get_time_sec()).cmp(&sec_to_chapter_ms(b.get_time_sec()))
    });
    let use_hours: bool = markers
        .iter()
        .any(|m: &&TimelineMarker| m.get_time_sec().is_finite() && m.get_time_sec() >= 3600.0);
    let mut out: String = String::new();
    for marker in markers {
        let ts: String = format_chapter_timestamp(marker.get_time_sec(), use_hours);
        let title: String = sanitize_edl_line(marker.get_name());
        let label: &str = if title.trim().is_empty() {
            EDL_DEFAULT_MARKER_NAME
        } else {
            title.trim()
        };
        out.push_str(&format!("{ts} {label}\n"));
    }
    out
}

/// Exports timeline [`TimelineMarker`]s as an FFmpeg `;FFMETADATA1` chapters document.
///
/// # Arguments
/// - `&TimelineProject` - Source timeline project holding editorial markers.
///
/// # Returns
/// - `String` - FFmpeg `;FFMETADATA1` text ready for `-map_metadata` chapter muxing.
pub(crate) fn export_project_ffmpeg_chapters(project: &TimelineProject) -> String {
    let mut markers: Vec<&TimelineMarker> = project.get_markers().iter().collect();
    markers.sort_by(|a: &&TimelineMarker, b: &&TimelineMarker| {
        sec_to_chapter_ms(a.get_time_sec()).cmp(&sec_to_chapter_ms(b.get_time_sec()))
    });
    let mut out: String = String::from(FFMETADATA_HEADER);
    let proj_end_ms: u64 = sec_to_chapter_ms(project.duration_sec());
    for (idx, marker) in markers.iter().enumerate() {
        let start_ms: u64 = sec_to_chapter_ms(marker.get_time_sec());
        let dur_ms: u64 = sec_to_chapter_ms(marker.get_duration_sec());
        let end_ms: u64 = if dur_ms > 0 {
            start_ms.saturating_add(dur_ms)
        } else if let Some(next_m) = markers.get(idx + 1) {
            sec_to_chapter_ms(next_m.get_time_sec()).max(start_ms)
        } else {
            proj_end_ms.max(start_ms.saturating_add(1000))
        };
        let escaped: String = escape_ffmetadata(marker.get_name());
        let title: &str = if escaped.trim().is_empty() {
            EDL_DEFAULT_MARKER_NAME
        } else {
            escaped.trim()
        };
        out.push_str(FFMETADATA_CHAPTER);
        out.push_str(&format!("START={start_ms}\nEND={end_ms}\ntitle={title}\n"));
    }
    out
}
