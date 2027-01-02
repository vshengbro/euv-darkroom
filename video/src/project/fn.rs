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

/// Parses a legacy `.dcut` key=value project file into a modern [`TimelineProject`].
///
/// # Arguments
/// - `&str` - UTF-8 text of a legacy `.dcut` file.
///
/// # Returns
/// `Result<TimelineProject, String>` - Converted timeline project or a parse error.
pub(crate) fn parse_legacy_dcut(text: &str) -> Result<TimelineProject, String> {
    let mut source: String = String::new();
    let mut start: f64 = 0.0;
    let mut end: Option<f64> = None;
    let mut playhead: f64 = 0.0;
    let mut muted: bool = false;
    let mut volume: f32 = 1.0;
    let mut fade_in: f64 = 0.0;
    let mut fade_out: f64 = 0.0;
    let mut effect: String = String::new();
    let mut strength: f32 = 1.0;
    for raw_line in text.lines() {
        let line: &str = raw_line.trim();
        if let Some(val) = line.strip_prefix(DCUT_PREFIX_SOURCE) {
            source = val.trim().to_string();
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
            muted = val.trim() == "1" || val.trim().eq_ignore_ascii_case("true");
        } else if let Some(val) = line.strip_prefix(DCUT_PREFIX_VOLUME) {
            volume = (val.trim().parse::<f32>().unwrap_or(100.0) / 100.0).clamp(0.0, 4.0);
        } else if let Some(val) = line.strip_prefix(DCUT_PREFIX_FADE_IN) {
            fade_in = val.trim().parse::<f64>().unwrap_or(0.0).max(0.0) / 1000.0;
        } else if let Some(val) = line.strip_prefix(DCUT_PREFIX_FADE_OUT) {
            fade_out = val.trim().parse::<f64>().unwrap_or(0.0).max(0.0) / 1000.0;
        } else if let Some(val) = line.strip_prefix(DCUT_PREFIX_EFFECT) {
            effect = val.trim().to_ascii_lowercase();
        } else if let Some(val) = line.strip_prefix(DCUT_PREFIX_STRENGTH) {
            strength = (val.trim().parse::<f32>().unwrap_or(100.0) / 100.0).clamp(0.0, 1.0);
        }
    }
    if source.is_empty() {
        return Err(ERR_DCUT_FORMAT.to_string());
    }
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
    clip.set_muted(muted)
        .set_volume(volume)
        .set_fade_in_sec(fade_in)
        .set_fade_out_sec(fade_out);
    let mut grade: VideoPsGrade = VideoPsGrade::default();
    if effect == DCUT_EFFECT_MONO {
        grade.get_mut_adjustments().set_saturation(-strength);
    } else if effect == DCUT_EFFECT_WARM {
        grade.get_mut_adjustments().set_temperature(0.35 * strength);
    } else if effect == DCUT_EFFECT_COOL {
        grade
            .get_mut_adjustments()
            .set_temperature(-0.35 * strength);
    } else if effect == DCUT_EFFECT_VIVID {
        grade
            .get_mut_adjustments()
            .set_vibrance(0.45 * strength)
            .set_contrast(0.18 * strength);
    } else if effect == DCUT_EFFECT_BLUR {
        grade.set_blur_radius(6.0 * strength);
    } else if effect == DCUT_EFFECT_DENOISE {
        grade.set_temporal_denoise(0.6 * strength);
    }
    clip.set_grade(grade);
    project.get_mut_video_tracks()[0].get_mut_clips().push(clip);
    project.set_playhead_sec((playhead - start).max(0.0));
    Ok(project)
}
