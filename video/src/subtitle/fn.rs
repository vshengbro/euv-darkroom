use super::*;

/// Detects subtitle format from header markers and dialogue prefixes.
///
/// # Arguments
/// - `&str` - Subtitle text content.
///
/// # Returns
/// - `SubtitleFormat` - Detected subtitle format.
pub(crate) fn detect_subtitle_format_impl(content: &str) -> SubtitleFormat {
    let trimmed: &str = content.trim_start_matches('\u{feff}').trim_start();
    if trimmed.starts_with(VTT_HEADER) {
        return SubtitleFormat::Vtt;
    }
    if trimmed.contains(ASS_SECTION_EVENTS)
        || trimmed.contains(ASS_SECTION_SCRIPT)
        || trimmed
            .lines()
            .any(|l: &str| l.trim_start().starts_with(ASS_PREFIX_DIALOGUE))
    {
        return SubtitleFormat::Ass;
    }
    SubtitleFormat::Srt
}

/// Parses subtitle cues using the requested format parser.
///
/// # Arguments
/// - `&str` - Subtitle text content.
/// - `SubtitleFormat` - Target format parser.
///
/// # Returns
/// - `Result<Vec<SubtitleCue>, String>` - Time-sorted cues or parse error.
pub(crate) fn parse_subtitles_impl(
    content: &str,
    format: SubtitleFormat,
) -> Result<Vec<SubtitleCue>, String> {
    let clean: String = content.trim_start_matches('\u{feff}').replace("\r\n", "\n");
    let mut cues: Vec<SubtitleCue> = match format {
        SubtitleFormat::Srt => parse_srt_or_vtt(&clean, false)?,
        SubtitleFormat::Vtt => parse_srt_or_vtt(&clean, true)?,
        SubtitleFormat::Ass => parse_ass(&clean)?,
    };
    cues.sort_by(|a: &SubtitleCue, b: &SubtitleCue| {
        a.get_start_sec().total_cmp(&b.get_start_sec())
    });
    for (idx, cue) in cues.iter_mut().enumerate() {
        cue.set_id(idx as u64 + 1);
    }
    Ok(cues)
}

/// Parses SubRip (`.srt`) or WebVTT (`.vtt`) subtitle documents.
///
/// # Arguments
/// - `&str` - LF-normalized subtitle text.
/// - `bool` - True when parsing WebVTT syntax (skips header/NOTE/STYLE blocks).
///
/// # Returns
/// - `Result<Vec<SubtitleCue>, String>` - Extracted subtitle cues.
fn parse_srt_or_vtt(text: &str, is_vtt: bool) -> Result<Vec<SubtitleCue>, String> {
    let mut cues: Vec<SubtitleCue> = Vec::new();
    let lines: Vec<&str> = text.lines().collect();
    let mut i: usize = 0;
    while i < lines.len() {
        let trimmed: &str = lines[i].trim();
        if trimmed.is_empty() {
            i += 1;
            continue;
        }
        if is_vtt
            && (trimmed.starts_with(VTT_HEADER)
                || trimmed.starts_with(VTT_NOTE_PREFIX)
                || trimmed.starts_with(VTT_STYLE_PREFIX))
        {
            while i < lines.len() && !lines[i].trim().is_empty() {
                i += 1;
            }
            continue;
        }
        let timing_line: &str = if trimmed.contains(SUBTITLE_ARROW) {
            trimmed
        } else if i + 1 < lines.len() && lines[i + 1].contains(SUBTITLE_ARROW) {
            i += 1;
            lines[i].trim()
        } else {
            i += 1;
            continue;
        };
        let Some((start_sec, end_sec)) = parse_arrow_timing(timing_line) else {
            return Err(ERR_SUBTITLE_PARSE.to_string());
        };
        i += 1;
        let mut body_lines: Vec<String> = Vec::new();
        while i < lines.len() && !lines[i].trim().is_empty() {
            body_lines.push(strip_basic_html_tags(lines[i].trim_end()));
            i += 1;
        }
        let body: String = body_lines.join("\n");
        if !body.is_empty() && end_sec > start_sec {
            cues.push(SubtitleCue::new(
                cues.len() as u64 + 1,
                start_sec,
                end_sec,
                body,
            ));
        }
    }
    Ok(cues)
}

/// Parses Advanced SubStation Alpha (`.ass` / `.ssa`) `[Events]` dialogue lines.
///
/// # Arguments
/// - `&str` - LF-normalized ASS document text.
///
/// # Returns
/// - `Result<Vec<SubtitleCue>, String>` - Extracted subtitle cues.
fn parse_ass(text: &str) -> Result<Vec<SubtitleCue>, String> {
    let mut cues: Vec<SubtitleCue> = Vec::new();
    let mut in_events: bool = false;
    let mut start_col: usize = 1;
    let mut end_col: usize = 2;
    let mut style_col: usize = 3;
    let mut text_col: usize = 9;
    for raw_line in text.lines() {
        let line: &str = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            in_events = line.eq_ignore_ascii_case(ASS_SECTION_EVENTS);
            continue;
        }
        if in_events && let Some(rest) = line.strip_prefix(ASS_PREFIX_FORMAT) {
            for (idx, col) in rest.split(',').enumerate() {
                let key: String = col.trim().to_ascii_lowercase();
                if key == ASS_COL_START {
                    start_col = idx;
                } else if key == ASS_COL_END {
                    end_col = idx;
                } else if key == ASS_COL_STYLE {
                    style_col = idx;
                } else if key == ASS_COL_TEXT {
                    text_col = idx;
                }
            }
            continue;
        }
        if let Some(rest) = line.strip_prefix(ASS_PREFIX_DIALOGUE) {
            let fields: Vec<&str> = rest.trim_start().splitn(text_col + 1, ',').collect();
            if fields.len() <= text_col.max(end_col).max(start_col) {
                continue;
            }
            let Some(start_sec) = parse_timestamp(fields[start_col].trim()) else {
                return Err(ERR_SUBTITLE_PARSE.to_string());
            };
            let Some(end_sec) = parse_timestamp(fields[end_col].trim()) else {
                return Err(ERR_SUBTITLE_PARSE.to_string());
            };
            let style_name: String = fields.get(style_col).map_or_else(
                || DEFAULT_SUBTITLE_STYLE.to_string(),
                |s: &&str| s.trim().to_string(),
            );
            let raw_text: String = strip_ass_override_tags(fields[text_col])
                .replace(ASS_NEWLINE_UPPER, "\n")
                .replace(ASS_NEWLINE_LOWER, "\n");
            if end_sec > start_sec {
                let mut cue: SubtitleCue =
                    SubtitleCue::new(cues.len() as u64 + 1, start_sec, end_sec, raw_text);
                if !style_name.is_empty() {
                    cue.set_style_name(style_name);
                }
                cues.push(cue);
            }
        }
    }
    Ok(cues)
}

/// Parses an SRT/VTT `start --> end [settings]` line into `(start_sec, end_sec)`.
///
/// # Arguments
/// - `&str` - Timing line containing `-->`.
///
/// # Returns
/// - `Option<(f64, f64)>` - Parsed inclusive start and exclusive end timestamps.
fn parse_arrow_timing(line: &str) -> Option<(f64, f64)> {
    let (left, right): (&str, &str) = line.split_once(SUBTITLE_ARROW)?;
    let start_tok: &str = left.split_whitespace().next()?;
    let end_tok: &str = right.split_whitespace().next()?;
    let start_sec: f64 = parse_timestamp(start_tok)?;
    let end_sec: f64 = parse_timestamp(end_tok)?;
    Some((start_sec, end_sec))
}

/// Parses `HH:MM:SS,mmm`, `HH:MM:SS.mmm`, `MM:SS.mmm`, or `H:MM:SS.cc` into seconds.
///
/// # Arguments
/// - `&str` - Timestamp token.
///
/// # Returns
/// - `Option<f64>` - Parsed timestamp in seconds.
fn parse_timestamp(token: &str) -> Option<f64> {
    let norm: String = token.trim().replace(',', ".");
    let parts: Vec<&str> = norm.split(':').collect();
    let (h, m, s): (f64, f64, f64) = match parts.as_slice() {
        [hs, ms, ss] => (
            hs.parse::<f64>().ok()?,
            ms.parse::<f64>().ok()?,
            ss.parse::<f64>().ok()?,
        ),
        [ms, ss] => (0.0, ms.parse::<f64>().ok()?, ss.parse::<f64>().ok()?),
        _ => return None,
    };
    let total: f64 = h * 3600.0 + m * 60.0 + s;
    if total.is_finite() && total >= 0.0 {
        Some(total)
    } else {
        None
    }
}

/// Strips inline ASS `{...}` override tag blocks from dialogue text.
///
/// # Arguments
/// - `&str` - Raw ASS text payload.
///
/// # Returns
/// - `String` - Plain subtitle text without `{...}` tags.
fn strip_ass_override_tags(text: &str) -> String {
    let mut out: String = String::with_capacity(text.len());
    let mut depth: usize = 0;
    for ch in text.chars() {
        if ch == '{' {
            depth += 1;
        } else if ch == '}' {
            depth = depth.saturating_sub(1);
        } else if depth == 0 {
            out.push(ch);
        }
    }
    out
}

/// Strips lightweight HTML inline formatting tags (`<i>`, `<b>`, `<u>`, `<font ...>`) from SRT/VTT lines.
///
/// # Arguments
/// - `&str` - Single cue text line.
///
/// # Returns
/// - `String` - Clean UTF-8 text line.
fn strip_basic_html_tags(text: &str) -> String {
    let mut out: String = String::with_capacity(text.len());
    let mut in_tag: bool = false;
    for ch in text.chars() {
        if ch == '<' {
            in_tag = true;
        } else if ch == '>' && in_tag {
            in_tag = false;
        } else if !in_tag {
            out.push(ch);
        }
    }
    out
}

/// Serializes subtitle cues to SRT, WebVTT or ASS format.
///
/// # Arguments
/// - `&[SubtitleCue]` - Subtitle cues to serialize.
/// - `SubtitleFormat` - Output subtitle format.
///
/// # Returns
/// - `String` - Serialized subtitle file string.
pub(crate) fn serialize_subtitles_impl(cues: &[SubtitleCue], format: SubtitleFormat) -> String {
    let mut sorted: Vec<&SubtitleCue> = cues.iter().collect();
    sorted.sort_by(|a: &&SubtitleCue, b: &&SubtitleCue| {
        a.get_start_sec().total_cmp(&b.get_start_sec())
    });
    match format {
        SubtitleFormat::Srt => {
            let mut out: String = String::new();
            for (idx, cue) in sorted.iter().enumerate() {
                let st: String = format_hms_ms(cue.get_start_sec(), ',');
                let en: String = format_hms_ms(cue.get_end_sec(), ',');
                out.push_str(&format!(
                    "{}\n{} {} {}\n{}\n\n",
                    idx + 1,
                    st,
                    SUBTITLE_ARROW,
                    en,
                    cue.get_text()
                ));
            }
            out
        }
        SubtitleFormat::Vtt => {
            let mut out: String = format!("{VTT_HEADER}\n\n");
            for cue in sorted {
                let st: String = format_hms_ms(cue.get_start_sec(), '.');
                let en: String = format_hms_ms(cue.get_end_sec(), '.');
                out.push_str(&format!(
                    "{} {} {}\n{}\n\n",
                    st,
                    SUBTITLE_ARROW,
                    en,
                    cue.get_text()
                ));
            }
            out
        }
        SubtitleFormat::Ass => {
            let mut out: String = ASS_SERIALIZE_HEADER.to_string();
            for cue in sorted {
                let st: String = format_ass_time(cue.get_start_sec());
                let en: String = format_ass_time(cue.get_end_sec());
                let style: &str = if cue.get_style_name().is_empty() {
                    DEFAULT_SUBTITLE_STYLE
                } else {
                    cue.get_style_name().as_str()
                };
                let escaped: String = cue.get_text().replace('\n', ASS_NEWLINE_UPPER);
                out.push_str(&format!(
                    "{ASS_PREFIX_DIALOGUE} 0,{st},{en},{style},,0,0,0,,{escaped}\n"
                ));
            }
            out
        }
    }
}

/// Formats seconds as `HH:MM:SS<sep>mmm`.
///
/// # Arguments
/// - `f64` - Timestamp in seconds.
/// - `char` - Millisecond separator (`','` for SRT, `'.'` for VTT).
///
/// # Returns
/// - `String` - Formatted timestamp.
fn format_hms_ms(sec: f64, sep: char) -> String {
    let total_ms: u64 = (sec.max(0.0) * 1000.0).round() as u64;
    let ms: u64 = total_ms % 1000;
    let total_s: u64 = total_ms / 1000;
    let s: u64 = total_s % 60;
    let total_m: u64 = total_s / 60;
    let m: u64 = total_m % 60;
    let h: u64 = total_m / 60;
    format!("{h:02}:{m:02}:{s:02}{sep}{ms:03}")
}

/// Formats seconds as ASS `H:MM:SS.cc` centiseconds.
///
/// # Arguments
/// - `f64` - Timestamp in seconds.
///
/// # Returns
/// - `String` - Formatted ASS timestamp.
fn format_ass_time(sec: f64) -> String {
    let total_cs: u64 = (sec.max(0.0) * 100.0).round() as u64;
    let cs: u64 = total_cs % 100;
    let total_s: u64 = total_cs / 100;
    let s: u64 = total_s % 60;
    let total_m: u64 = total_s / 60;
    let m: u64 = total_m % 60;
    let h: u64 = total_m / 60;
    format!("{h}:{m:02}:{s:02}.{cs:02}")
}
