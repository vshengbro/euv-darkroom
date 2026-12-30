use super::*;

/// Validate the fixed video command before starting media processing.
///
/// # Arguments
///
/// - `&[String]` - Output, input, start, end, effect, crop, mask and optional audio settings.
/// - `Option<f64>` - Saved playhead requiring strict project bounds, even for a still.
///
/// # Returns
///
/// - `Result<(String, Probe), String>`: Processing report or validation error.
pub(crate) fn video(args: &[String], project_head: Option<f64>) -> Result<(String, Probe), String> {
    let [output, input, start, end, effect, crop, mask, ..] = args else {
        return Err(INVALID.into());
    };
    let start: f64 = seconds(start)?;
    let end: Option<f64> = if end == TO_EOF {
        None
    } else {
        Some(seconds(end)?)
    };
    if end.is_some_and(|end: f64| end <= start) {
        return Err(TIME_ORDER.into());
    }
    let effect: EffectMix = parse_effect(effect)?;
    let crop: Option<PixelRect> = rectangle(crop, CROP_ERROR)?;
    let mask: Option<EffectMask> = effect_mask(mask)?;
    let (output, kind): (PathBuf, OutputKind) = output_path(output)?;
    let (context, audio): (f64, ClipAudio) = if let [flag] = &args[7..]
        && let Some(time) = flag.strip_prefix(CONTEXT_PREFIX)
    {
        let at: f64 = seconds(time)?;
        if kind != OutputKind::Png || effect.preset != TEMPORAL || at > start {
            return Err(CONTEXT_ERROR.into());
        }
        (at, ORIGINAL_AUDIO)
    } else {
        (start, parse_audio(&args[7..])?)
    };
    let input: PathBuf = local_input(input)?;
    MovieJob {
        input,
        output,
        kind,
        start,
        context,
        end,
        effect,
        crop,
        mask,
        audio,
    }
    .run(project_head)
}

/// Parse the optional audio argument without allowing raw filter text.
///
/// # Arguments
///
/// - `&[String]` - Arguments following the mask.
///
/// # Returns
///
/// - `Result<ClipAudio, String>` - Original, muted or custom settings.
pub(crate) fn parse_audio(flags: &[String]) -> Result<ClipAudio, String> {
    match flags {
        [] => Ok(ORIGINAL_AUDIO),
        [flag] => ClipAudio::parse(flag),
        _ => Err(AUDIO_ERROR.into()),
    }
}

/// Validate one non-pattern output path and select its format.
///
/// # Arguments
///
/// - `&str` - User-supplied output path.
///
/// # Returns
///
/// - `Result<(PathBuf, OutputKind), String>`: Absolute output and format or error.
fn output_path(token: &str) -> Result<(PathBuf, OutputKind), String> {
    if token.is_empty()
        || token.starts_with(DASH)
        || token.contains(URL_SCHEME)
        || token.contains(PERCENT)
        || protocol_prefix(token)
    {
        return Err(OUTPUT_ERROR.into());
    }
    let path: PathBuf = absolute(Path::new(token)).map_err(|_: io::Error| OUTPUT_ERROR)?;
    if path.file_name().is_none() || path.exists() {
        return Err(OUTPUT_EXISTS.into());
    }
    let parent: &Path = path.parent().ok_or(OUTPUT_ERROR)?;
    if !fs::metadata(parent)
        .map(|metadata: fs::Metadata| metadata.is_dir())
        .unwrap_or(false)
    {
        return Err(OUTPUT_ERROR.into());
    }
    let extension: String = suffix(&path);
    let kind: OutputKind = match extension.as_str() {
        MP4_EXTENSION => OutputKind::Mp4,
        PNG_EXTENSION => OutputKind::Png,
        _ => return Err(OUTPUT_ERROR.into()),
    };
    Ok((path, kind))
}

/// Validate one local single-file video input.
///
/// # Arguments
///
/// - `&str` - User-supplied input path.
///
/// # Returns
///
/// - `Result<PathBuf, String>`: Absolute local path or argument error.
pub(crate) fn local_input(token: &str) -> Result<PathBuf, String> {
    if token.is_empty()
        || token.starts_with(DASH)
        || token.contains(URL_SCHEME)
        || protocol_prefix(token)
    {
        return Err(INPUT_ERROR.into());
    }
    let path: PathBuf = absolute(Path::new(token)).map_err(|_: io::Error| INPUT_ERROR)?;
    let metadata: fs::Metadata = fs::metadata(&path).map_err(|_: io::Error| INPUT_ERROR)?;
    if !metadata.is_file() {
        return Err(INPUT_ERROR.into());
    }
    let extension: String = suffix(&path);
    if !INPUT_EXTENSIONS.contains(&extension.as_str()) {
        return Err(INPUT_ERROR.into());
    }
    Ok(path)
}

/// Detect protocol prefixes while allowing Windows drive-letter paths.
///
/// # Arguments
///
/// - `&str` - Candidate path or protocol URL.
///
/// # Returns
///
/// - `bool`: Whether the token starts with a non-drive protocol prefix.
fn protocol_prefix(token: &str) -> bool {
    let end: usize = token.find([SLASH, BACKSLASH]).unwrap_or(token.len());
    let prefix: &str = &token[..end];
    let bytes: &[u8] = prefix.as_bytes();
    prefix.ends_with(COLON)
        && !(bytes.len() == 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == COLON as u8)
}

/// Parse an optional integer pixel rectangle.
///
/// # Arguments
///
/// - `&str` - Omission marker or four comma-separated integers.
/// - `&str` - Diagnostic for malformed rectangles.
///
/// # Returns
///
/// - `Result<Option<PixelRect>, String>`: Rectangle or argument error.
pub(crate) fn rectangle(token: &str, message: &str) -> Result<Option<PixelRect>, String> {
    if token == OMIT {
        return Ok(None);
    }
    let [x, y, width, height]: [u32; 4] = coordinates(token, message)?;
    if width == 0 || height == 0 {
        return Err(message.into());
    }
    Ok(Some(PixelRect {
        x,
        y,
        width,
        height,
    }))
}

/// Read exactly the required number of unsigned pixel coordinates.
///
/// # Arguments
///
/// - `&str` - Comma-separated integer list.
/// - `&str` - Context-specific error.
///
/// # Returns
///
/// - `Result<[u32; N], String>` - Parsed coordinates or a validation error.
fn coordinates<const N: usize>(token: &str, message: &str) -> Result<[u32; N], String> {
    let mut values: [u32; N] = [0; N];
    let mut parts: Split<'_, char> = token.split(COMMA);
    for value in &mut values {
        let part: &str = parts.next().ok_or(message)?;
        if part.is_empty() || !part.bytes().all(|byte: u8| byte.is_ascii_digit()) {
            return Err(message.into());
        }
        *value = part.parse::<u32>().map_err(|_: ParseIntError| message)?;
    }
    if parts.next().is_some() {
        return Err(message.into());
    }
    Ok(values)
}

/// Validate a pixel feather before attaching an optional path.
///
/// # Arguments
///
/// - `PixelRect` - Nonempty rectangle after cropping.
/// - `&str` - Unsigned inward width in pixels.
/// - `bool` - Apply the effect outside the rectangle instead of inside.
///
/// # Returns
///
/// - `Result<EffectMask, String>` - Static mask or invalid width.
pub(crate) fn fixed_mask(
    area: PixelRect,
    radius: &str,
    outside: bool,
) -> Result<EffectMask, String> {
    let [feather]: [u32; 1] = coordinates(radius, FEATHER_ERROR)?;
    if feather > area.feather_limit() {
        return Err(FEATHER_ERROR.into());
    }
    Ok(EffectMask {
        area,
        outside,
        feather,
        points: Vec::new(),
        curve: MotionCurve::Linear,
    })
}

/// Parse an optional static or moving mask without forwarding user expressions.
///
/// # Arguments
///
/// - `&str` - Rectangle, optional inward width and optional keyframe path.
///
/// # Returns
///
/// - `Result<Option<EffectMask>, String>` - Mask specification or argument error.
pub(crate) fn effect_mask(token: &str) -> Result<Option<EffectMask>, String> {
    if token == OMIT {
        return Ok(None);
    }
    let exterior: Option<&str> = token.strip_prefix(OUTSIDE_PREFIX);
    let token: &str = exterior.unwrap_or(token);
    let (origin, track): (&str, Option<&str>) = token
        .split_once(MOTION_MARKER)
        .map_or((token, None), |(base, keys): (&str, &str)| {
            (base, Some(keys))
        });
    let (bounds, radius): (&str, &str) = origin.split_once(FEATHER_MARKER).unwrap_or((origin, "0"));
    let area: PixelRect = rectangle(bounds, MASK_ERROR)?.ok_or(MASK_ERROR)?;
    let mut mask: EffectMask = fixed_mask(area, radius, exterior.is_some())?;
    let Some(track) = track else {
        return Ok(Some(mask));
    };
    let (curve, track): (MotionCurve, &str) = if let Some(keys) = track.strip_prefix(SMOOTH_PREFIX)
    {
        (MotionCurve::Smooth, keys)
    } else if let Some(keys) = track.strip_prefix(HOLD_PREFIX) {
        (MotionCurve::Hold, keys)
    } else {
        (MotionCurve::Linear, track)
    };
    let (first, rest): (&str, &str) = track.split_once(COLON).ok_or(MASK_ERROR)?;
    let mut time: f64 = seconds(first).map_err(|_: String| MASK_ERROR)?;
    mask.curve = curve;
    mask.points.push(MaskPoint {
        time,
        x: area.x,
        y: area.y,
    });
    let mut parts: Split<'_, char> = rest.split(COLON);
    while let Some(token) = parts.next() {
        let next: f64 = seconds(token).map_err(|_: String| MASK_ERROR)?;
        if next <= time || mask.points.len() >= MAX_MASK_KEYS {
            return Err(MASK_ERROR.into());
        }
        let [x, y]: [u32; 2] = coordinates(parts.next().ok_or(MASK_ERROR)?, MASK_ERROR)?;
        mask.points.push(MaskPoint { time: next, x, y });
        time = next;
    }
    Ok(Some(mask))
}

/// Validate an exact effect percentage for both the editor and command line.
///
/// # Arguments
///
/// - `&str` - One to three unsigned ASCII digits.
///
/// # Returns
///
/// - `Option<u8>` - Bounded whole percentage or no value for invalid input.
pub(crate) fn strength(token: &str) -> Option<u8> {
    if token.len() > 3 || !token.bytes().all(|byte: u8| byte.is_ascii_digit()) {
        return None;
    }
    token
        .parse::<u8>()
        .ok()
        .filter(|value: &u8| *value <= FULL_STRENGTH)
}

/// Parse a registered preset and optional contribution without accepting filter text.
///
/// # Arguments
///
/// - `&str` - Preset token with an optional integer percentage.
///
/// # Returns
///
/// - `Result<EffectMix, String>` - Validated effect or argument error.
pub(crate) fn parse_effect(token: &str) -> Result<EffectMix, String> {
    let (name, intensity): (&str, Intensity) = match token.split_once(MIX_MARKER) {
        None => (token, Intensity::Fixed(FULL_STRENGTH)),
        Some((name, value)) if name != ORIGINAL.token => (name, parse_intensity(value)?),
        Some(_) => return Err(EFFECT_ERROR.into()),
    };
    let preset: MovieEffect = BASIC_EFFECTS
        .into_iter()
        .chain(DENOISE_EFFECTS)
        .find(|effect: &MovieEffect| effect.token == name)
        .ok_or(EFFECT_ERROR)?;
    Ok(EffectMix { preset, intensity })
}

/// Reject ambiguous key order before constructing any renderer expressions.
///
/// # Arguments
///
/// - `&str` - Static percentage or time and percentage pairs.
///
/// # Returns
///
/// - `Result<Intensity, String>` - Validated contribution or effect syntax error.
fn parse_intensity(value: &str) -> Result<Intensity, String> {
    if !value.contains(KEY_VALUE) {
        return Ok(Intensity::Fixed(strength(value).ok_or(EFFECT_ERROR)?));
    }
    let mut keys: Vec<StrengthKey> = Vec::new();
    for pair in value.split(COLON) {
        if keys.len() == MAX_STRENGTH_KEYS {
            return Err(EFFECT_ERROR.into());
        }
        let (at, amount): (&str, &str) = pair.split_once(KEY_VALUE).ok_or(EFFECT_ERROR)?;
        let time: f64 = seconds(at).map_err(|_: String| EFFECT_ERROR)?;
        if time > f64::from(u32::MAX)
            || keys
                .last()
                .is_some_and(|prior: &StrengthKey| time <= prior.time)
        {
            return Err(EFFECT_ERROR.into());
        }
        keys.push(StrengthKey {
            time,
            percent: strength(amount).ok_or(EFFECT_ERROR)?,
        });
    }
    Ok(Intensity::Track(keys))
}

/// Parse one finite nonnegative decimal seconds token.
///
/// # Arguments
///
/// - `&str` - Decimal token without an exponent or sign.
///
/// # Returns
///
/// - `Result<f64, String>`: Validated seconds or argument error.
pub(crate) fn seconds(token: &str) -> Result<f64, String> {
    let bytes: &[u8] = token.as_bytes();
    let mut dots: usize = 0;
    let mut digits: usize = 0;
    for byte in bytes {
        if *byte == DOT {
            dots += 1;
        } else if byte.is_ascii_digit() {
            digits += 1;
        } else {
            return Err(TIME_DECIMAL.into());
        }
    }
    if digits == 0 || dots > 1 {
        return Err(TIME_DECIMAL.into());
    }
    let value: f64 = token.parse().map_err(|_: ParseFloatError| TIME_DECIMAL)?;
    if !value.is_finite() {
        return Err(TIME_DECIMAL.into());
    }
    Ok(value)
}

/// Use the selected tool for probing and rendering even if the launcher replaces PATH.
///
/// # Returns
///
/// - `Result<process::Command, String>`: Noninteractive local command or invalid tool directory.
pub(super) fn ffmpeg() -> Result<process::Command, String> {
    let executable: PathBuf = match var_os(FFMPEG_DIR).map(PathBuf::from) {
        None => FFMPEG.into(),
        Some(dir) if dir.is_absolute() => dir.join(FFMPEG),
        Some(_) => return Err(INVALID_DIR.into()),
    };
    let mut command: process::Command = process::Command::new(executable);
    command.args(INPUT_POLICY);
    Ok(command)
}

/// Read video metadata from ffmpeg diagnostics without ffprobe.
///
/// # Arguments
///
/// - `&Path` - Absolute local input path.
///
/// # Returns
///
/// - `Result<Probe, String>`: Display geometry, duration and audio presence or error.
pub(super) fn probe(path: &Path) -> Result<Probe, String> {
    let output: process::Output = ffmpeg()?
        .arg(INPUT_OPTION)
        .arg(path)
        .output()
        .map_err(spawn_error)?;
    let stderr: String = String::from_utf8_lossy(&output.stderr).into_owned();
    let mut streams: Lines<'_> = stderr.lines();
    let video: &str = streams
        .find(|line: &&str| {
            line.trim_start().starts_with(STREAM)
                && line.contains(VIDEO_STREAM)
                && !line.contains(COVER)
        })
        .unwrap_or_default();
    let fps: Option<f64> = video
        .split(COMMA)
        .find_map(|part: &str| part.trim().strip_suffix(FPS)?.parse::<f64>().ok())
        .filter(|rate: &f64| rate.is_finite() && *rate > 0.0);
    let (width, height): (u32, u32) = video_dimensions(video)
        .ok_or_else(|| format!("{FFMPEG_INPUT} {}", diagnostic(&output.stderr)))?;
    let (width, height): (u32, u32) = rotated_dimensions(streams, width, height);
    Ok(Probe {
        fps,
        width,
        height,
        duration: media_duration(&stderr),
        has_audio: stderr
            .lines()
            .any(|line: &str| line.trim_start().starts_with(STREAM) && line.contains(AUDIO_STREAM)),
    })
}

/// Extract the first coded video dimensions from ffmpeg diagnostics.
///
/// # Arguments
///
/// - `&str` - ffmpeg diagnostic text.
///
/// # Returns
///
/// - `Option<(u32, u32)>`: Positive width and height when present.
fn video_dimensions(line: &str) -> Option<(u32, u32)> {
    line.split_whitespace().find_map(|token: &str| {
        let (width, height): (&str, &str) =
            token.trim_end_matches(COMMA).split_once(DIMENSION_X)?;
        let size: (u32, u32) = (width.parse().ok()?, height.parse().ok()?);
        (size.0 > 0 && size.1 > 0).then_some(size)
    })
}

/// Apply only the selected video stream's quarter-turn display matrix.
///
/// # Arguments
///
/// - `Lines<'_>` - Diagnostics immediately following the selected video header.
/// - `u32` - Coded width.
/// - `u32` - Coded height.
///
/// # Returns
///
/// - `(u32, u32)`: Display width and height after autorotation.
fn rotated_dimensions(streams: Lines<'_>, width: u32, height: u32) -> (u32, u32) {
    let angle: Option<f64> = streams
        .map(str::trim_start)
        .take_while(|line: &&str| !line.starts_with(STREAM))
        .find_map(|line: &str| {
            let (name, value): (&str, &str) = line.split_once(COLON)?;
            if !name.eq_ignore_ascii_case(DISPLAY_MATRIX)
                && !name.eq_ignore_ascii_case(LEGACY_MATRIX)
            {
                return None;
            }
            value
                .trim_start()
                .strip_prefix(ROTATION_MARKER)?
                .split_whitespace()
                .next()?
                .parse()
                .ok()
        });
    if angle.is_some_and(|degrees: f64| (degrees.rem_euclid(180.0) - 90.0).abs() < 0.5) {
        (height, width)
    } else {
        (width, height)
    }
}

/// Parse a container duration from ffmpeg diagnostics when available.
///
/// # Arguments
///
/// - `&str` - ffmpeg diagnostic text.
///
/// # Returns
///
/// - `Option<f64>`: Duration in seconds or no reported duration.
fn media_duration(stderr: &str) -> Option<f64> {
    let line: &str = stderr
        .lines()
        .find(|line: &&str| line.trim_start().starts_with(DURATION_MARKER))?;
    let value: &str = line
        .trim_start()
        .strip_prefix(DURATION_MARKER)?
        .trim_start();
    let (clock, _): (&str, &str) = value.split_once(COMMA)?;
    let mut parts: Split<'_, char> = clock.split(COLON);
    let hours: f64 = parts.next()?.parse().ok()?;
    let minutes: f64 = parts.next()?.parse().ok()?;
    let seconds: f64 = parts.next()?.parse().ok()?;
    Some(hours * 3600.0 + minutes * 60.0 + seconds)
}

/// Reject crop and mask rectangles that would be silently clamped.
///
/// # Arguments
///
/// - `&MovieJob` - Validated job.
/// - `&Probe` - Input display geometry.
///
/// # Returns
///
/// - `Result<(), String>`: Bounds acceptance or geometry error.
pub(super) fn validate_geometry(job: &MovieJob, probe: &Probe) -> Result<(), String> {
    if let Some(crop) = job.crop
        && !rectangle_contains((probe.width, probe.height), crop)
    {
        return Err(CROP_BOUNDS.into());
    }
    let width: u32 = job.crop.map_or(probe.width, |crop: PixelRect| crop.width);
    let height: u32 = job.crop.map_or(probe.height, |crop: PixelRect| crop.height);
    if let Some(mask) = &job.mask {
        let bounds: (u32, u32) = (width, height);
        let valid: bool = mask.points.iter().all(|point: &MaskPoint| {
            rectangle_contains(
                bounds,
                PixelRect {
                    x: point.x,
                    y: point.y,
                    ..mask.area
                },
            )
        });
        if !valid || !rectangle_contains(bounds, mask.area) {
            return Err(MASK_BOUNDS.into());
        }
    }
    Ok(())
}

/// Reject time ranges that cannot be satisfied by a measured source.
///
/// # Arguments
///
/// - `f64` - Inclusive start in seconds.
/// - `f64` - Exclusive end in seconds.
/// - `&Probe` - Source measurements, including optional centisecond duration.
///
/// # Returns
///
/// - `Result<(), String>`: Acceptance, missing-frame diagnostic or end-bound error.
pub(crate) fn validate_time(start: f64, end: f64, source: &Probe) -> Result<(), String> {
    let Some(duration) = source.duration else {
        return Ok(());
    };
    if start >= duration {
        return Err(NO_FRAMES.into());
    }
    if end > duration + DURATION_PRECISION {
        return Err(format!("{END_DURATION} {duration:.2} s."));
    }
    Ok(())
}

/// Check one rectangle without overflowing pixel endpoints.
///
/// # Arguments
///
/// - `(u32, u32)` - Outer width and height.
/// - `PixelRect` - Inner rectangle.
///
/// # Returns
///
/// - `bool`: Whether the complete inner rectangle fits.
fn rectangle_contains(outer: (u32, u32), inner: PixelRect) -> bool {
    inner
        .x
        .checked_add(inner.width)
        .is_some_and(|right: u32| right <= outer.0)
        && inner
            .y
            .checked_add(inner.height)
            .is_some_and(|bottom: u32| bottom <= outer.1)
}

/// Crop in full-resolution RGB coordinates, including odd edges.
///
/// # Arguments
///
/// - `PixelRect` - Validated crop or effect area.
///
/// # Returns
///
/// - `String`: Exact crop operation for the filter graph.
fn crop_filter(rect: PixelRect) -> String {
    let PixelRect {
        x,
        y,
        width,
        height,
    } = rect;
    format!("crop={width}:{height}:{x}:{y}:exact=1")
}

/// Mirror the editor's rate recovery on a millisecond decoder clock. A
/// nanosecond-quantized frame duration can yield a slightly different ratio
/// from the muxer's nominal rate. Literal decimal rates stay off this grid.
///
/// # Returns
///
/// - `String` - Source frames per second for a setpts expression.
fn source_rate() -> String {
    let ticks: String = format!("({MOTION_HZ}/FRAME_RATE)");
    format!(
        "if(eq(TB,0.001)*gt(FRAME_RATE,0)*gt(round({ticks}),0)*lte(abs({ticks}-round({ticks})),{PERIOD_TOLERANCE}),{MOTION_HZ}/round({ticks}),FRAME_RATE)"
    )
}

/// Convert a boundary into the first included (or first excluded) source tick.
/// A nominal frame mark may land between ticks on millisecond Matroska clocks.
/// For typed times off that grid, never round back to an earlier picture.
///
/// # Arguments
///
/// - `f64` - Validated nonnegative boundary in seconds.
///
/// # Returns
///
/// - `String` - Filter expression evaluated on the actual decoder time base.
pub(super) fn boundary_tick(time: f64) -> String {
    let frame: String = format!("{time}*{}", source_rate());
    format!(
        "if(lt(abs({frame}-round({frame})),{FRAME_EPSILON}),round({time}/TB),ceil({time}/TB-1e-6))"
    )
}

/// Keep the original PTS and reject only frames outside the half-open window.
/// The rate is available to setpts, not select; tag rejected frames before selection.
///
/// # Arguments
///
/// - `f64` - Inclusive starting time.
/// - `Option<f64>` - Exclusive end, or none to continue to EOF.
///
/// # Returns
///
/// - `String` - Timing filters preceding the shared pixel pipeline.
pub(super) fn trim_window(start: f64, end: Option<f64>) -> String {
    if start == 0.0 && end.is_none() {
        return String::new();
    }
    let mut keep: String = format!("gte(PTS,{})", boundary_tick(start));
    if let Some(limit) = end {
        keep.push_str(&format!("*lt(PTS,{})", boundary_tick(limit)));
    }
    format!("setpts='if({keep},PTS,-1)',select='gte(pts,0)',")
}

/// Recover nominal frame times only when they round back to the decoded PTS.
/// Expand the tick count locally for the two mask filters, then restore it before
/// output. Off-grid timestamps are never rewritten to a nearby frame number.
///
/// # Returns
///
/// - `String` - Temporary per-frame clock for spatial interpolation.
fn mask_clock() -> String {
    let rate: String = source_rate();
    let tick: String = format!("round(round(PTS*TB*ld(0))*{MOTION_TICKS}/(TB*ld(0)))");
    format!(
        ",setpts='st(0,{rate});if(eq(TB,0.001)*gt(ld(0),0)*eq(round({tick}/{MOTION_TICKS}),PTS),{tick},PTS*{MOTION_TICKS})'"
    )
}

/// Evaluate each step on the source clock, before the two placement filters
/// lose access to PTS, TB and FRAME_RATE. Each source second gets one block;
/// the active key chooses a slot within it. Both branches see the same monotone
/// timestamps. The offset is an integer number of ticks, removed after overlay.
///
/// # Arguments
///
/// - `&EffectMask` - Validated hold path with strictly increasing times.
///
/// # Returns
///
/// - `(String, String)` - Filters to carry the key index and restore source PTS.
fn hold_clock(mask: &EffectMask) -> (String, String) {
    let rate: String = source_rate();
    let raw: &str = "if(eq(TB,1/round(1/TB)),PTS/round(1/TB),PTS*TB)";
    // Use the editor's frame arithmetic only for nominal marks which map
    // back to this exact millisecond tick. Preserve VFR offsets otherwise.
    let ticks: String = format!("round({MOTION_HZ}/ld(0))");
    let nominal: String =
        format!("if(eq(ld(0),{MOTION_HZ}/{ticks}),ld(1)*{ticks}/{MOTION_HZ},ld(1)/ld(0))");
    let clock: String = format!(
        "st(0,{rate});st(1,round(PTS*TB*ld(0)));st(2,if(eq(TB,0.001)*gt(ld(0),0)*eq(round(ld(1)/(TB*ld(0))),PTS),{nominal},{raw}))"
    );
    let mut index: String = String::new();
    for key in mask.points.iter().skip(1) {
        index.push_str(&format!("+gte(ld(2),{:e})", key.time));
    }
    let scale: usize = HOLD_BLOCK - 1;
    let tag: String =
        format!(",setpts='{clock};PTS+round(({scale}*floor(PTS*TB)+{HOLD_SLOT}*(0{index}))/TB)'");
    // A one-second margin absorbs tick rounding without crossing slot edges.
    let restore: String = format!(
        "setpts='PTS-round(({HOLD_SLOT}*floor((PTS*TB+1)/{HOLD_SLOT})-floor((PTS*TB+1)/{HOLD_BLOCK}))/TB)'"
    );
    (tag, restore)
}

/// Sum clamped segment displacements, so completed legs contribute their exact
/// offsets without nesting a filter or decoding a second frame for each key.
///
/// # Arguments
///
/// - `&EffectMask` - Validated positions in increasing source-time order.
///
/// # Returns
///
/// - `String` - Identical per-frame pixel positions for both crop and overlay.
fn mask_position(mask: &EffectMask) -> String {
    let clock: String = if mask.curve == MotionCurve::Hold {
        format!("st(0,mod(floor((t+1)/{HOLD_SLOT}),{MAX_MASK_KEYS}));")
    } else {
        String::new()
    };
    let mut x: String = mask.area.x.to_string();
    let mut y: String = mask.area.y.to_string();
    for (index, pair) in mask.points.windows(2).enumerate() {
        let (a, b): (MaskPoint, MaskPoint) = (pair[0], pair[1]);
        let progress: String = match mask.curve {
            MotionCurve::Hold => format!("gt(ld(0),{index})"),
            curve => {
                let fraction: String = format!(
                    "clip((t/{MOTION_TICKS}-{:e})/{:e},0,1)",
                    a.time,
                    b.time - a.time
                );
                if curve == MotionCurve::Smooth {
                    format!("((1-cos(PI*{fraction}))/2)")
                } else {
                    fraction
                }
            }
        };
        if a.x != b.x {
            x.push_str(&format!("+({}-{})*{progress}", b.x, a.x));
        }
        if a.y != b.y {
            y.push_str(&format!("+({}-{})*{progress}", b.y, a.y));
        }
    }
    // Rational frame midpoints can fall a few ulps below the half-pixel tie.
    format!("'{clock}floor({x}+0.5000001)':'{clock}floor({y}+0.5000001)'")
}

/// Build the shared preview and video pixel filter graph.
///
/// # Arguments
///
/// - `&MovieJob` - Validated job.
/// - `u32` - Post-crop output width.
/// - `u32` - Post-crop output height.
///
/// # Returns
///
/// - `String`: Post-crop processing chain, preserving source timestamps.
pub(super) fn video_filter(job: &MovieJob, width: u32, height: u32) -> String {
    let mut filter: String = RGB_FILTER.into();
    if let Some(crop) = job.crop {
        filter.push(COMMA);
        filter.push_str(&crop_filter(crop));
    }
    let preset: MovieEffect = job.effect.get_preset();
    let percent: u8 = match job.effect.get_intensity() {
        Intensity::Fixed(level) => *level,
        Intensity::Track(keys) => {
            let first: u8 = keys[0].percent;
            if keys.iter().any(|k: &StrengthKey| k.percent != first) {
                filter.push_str(",split=3[original][sample]");
                let processed: String = apply_effect(filter, preset, job.mask.as_ref(), true);
                return fade_filter(processed, keys, width, height);
            }
            first
        }
    };
    if preset == ORIGINAL || percent == 0 {
        return filter;
    }
    // Split before the mask clock changes. The processed branch restores the source
    // timestamps before meeting the original, so even a held key uses the same frame.
    if percent < FULL_STRENGTH {
        filter.push_str(",split=2[original]");
    }
    filter = apply_effect(filter, preset, job.mask.as_ref(), percent < FULL_STRENGTH);
    if percent == FULL_STRENGTH {
        return filter;
    }
    let original: u8 = FULL_STRENGTH - percent;
    format!(
        "{filter}[processed];[original][processed]mix=inputs=2:weights={original} {percent}:duration=first,{RGB_FILTER}"
    )
}

/// Evaluate the track on one pixel per source frame, then expand its alpha plane.
/// The full-resolution blend never evaluates a time expression for each RGB sample.
///
/// # Arguments
///
/// - `String` - Full effect and original-source branches.
/// - `&[StrengthKey]` - Nonconstant strength track in source seconds.
/// - `u32` - Frame width after cropping.
/// - `u32` - Frame height after cropping.
///
/// # Returns
///
/// - `String` - Completed RGB graph with the source timestamps restored.
fn fade_filter(processed: String, keys: &[StrengthKey], width: u32, height: u32) -> String {
    let mut percent: String = keys[0].percent.to_string();
    for pair in keys.windows(2) {
        let (a, b): (StrengthKey, StrengthKey) = (pair[0], pair[1]);
        if a.percent != b.percent {
            percent.push_str(&format!(
                "+({}-{})*clip((T/{MOTION_TICKS}-{:e})/{:e},0,1)",
                b.percent,
                a.percent,
                a.time,
                b.time - a.time
            ));
        }
    }
    let clock: String = mask_clock();
    format!(
        "{processed}[processed];[sample]crop=1:1:0:0:exact=1{clock},format=gray,geq=lum='round(255*({percent})/{FULL_STRENGTH})',setpts=round(PTS/{MOTION_TICKS}),scale={width}:{height}:flags=neighbor[weight];[processed][weight]alphamerge[layer];[original][layer]overlay=0:0:format=rgb,{RGB_FILTER}"
    )
}

/// Apply the chosen operation to the post-crop source or its masked region.
///
/// # Arguments
///
/// - `String` - Source branch.
/// - `MovieEffect` - Registered operation.
/// - `Option<&EffectMask>` - Optional effect placement.
/// - `bool` - Whether a subsequent mix needs RGB output.
///
/// # Returns
///
/// - `String` - Full effect before strength adjustment.
fn apply_effect(
    mut filter: String,
    preset: MovieEffect,
    mask: Option<&EffectMask>,
    mix: bool,
) -> String {
    if let Some(area) = mask {
        return masked_filter(filter, preset, area);
    }
    filter.push(COMMA);
    filter.push_str(preset.filter);
    if mix {
        filter.push(COMMA);
        filter.push_str(RGB_FILTER);
    }
    filter
}

/// Composite one full-strength masked effect before adjusting its contribution.
///
/// # Arguments
///
/// - `String` - Post-crop RGB filter chain.
/// - `MovieEffect` - Selected nonempty filter.
/// - `&EffectMask` - Validated placement, feather and side.
///
/// # Returns
///
/// - `String` - Composite in the original frame clock without an output label.
fn masked_filter(mut filter: String, preset: MovieEffect, mask: &EffectMask) -> String {
    let effect: &str = preset.filter;
    // Inversion is pointwise. Blur and denoise need neighbors, and monochrome must
    // preserve the same chroma sampling grid as an unmasked render.
    let PixelRect {
        x,
        y,
        width,
        height,
    } = mask.area;
    let (area, overlay): (String, String) = if !mask.points.is_empty() {
        let (clock, restore): (String, String) = if mask.curve == MotionCurve::Hold {
            hold_clock(mask)
        } else {
            (mask_clock(), format!("setpts=round(PTS/{MOTION_TICKS})"))
        };
        filter.push_str(&clock);
        let position: String = mask_position(mask);
        (
            format!("crop={width}:{height}:{position}:exact=1"),
            format!("{position}:format=rgb:eval=frame,{restore}"),
        )
    } else {
        (
            crop_filter(mask.area),
            format!("{x}:{y}:format=rgb:eval=init"),
        )
    };
    // Keep one time-dependent crop and the same alpha plane in either direction.
    // Outside mode puts the original patch back on a fully processed frame.
    let patch: String = if mask.outside {
        filter.push_str(&format!(
            ",split=2[fx][raw];[fx]{effect},{RGB_FILTER}[base];[raw]"
        ));
        area
    } else {
        filter.push_str(",split=2[base][fx];[fx]");
        if preset == NEGATIVE {
            format!("{area},{effect}")
        } else {
            format!("{effect},{RGB_FILTER},{area}")
        }
    };
    // The path translates without scaling. Generate just one gray alpha plane
    // at patch size, then reuse it at each original source timestamp.
    let mut part: String = format!("{patch},format=rgba");
    if mask.feather > 0 {
        let radius: u32 = mask.feather;
        part.push_str(&format!(
            "[edit];color=s={width}x{height}:r=1,format=gray,trim=end_frame=1,geq=lum='min(255,floor(255*(min(min(X,W-1-X),min(Y,H-1-Y))+0.5)/{radius}+0.5))'[alpha];[edit][alpha]alphamerge"
        ));
    }
    format!("{filter}{part}[part];[base][part]overlay={overlay},{RGB_FILTER}")
}

/// Read the final completed frame count from ffmpeg progress data.
///
/// # Arguments
///
/// - `&[u8]` - ffmpeg stdout progress payload.
///
/// # Returns
///
/// - `u64`: Completed video frames, or zero on missing progress.
pub(super) fn frame_count(data: &[u8]) -> u64 {
    String::from_utf8_lossy(data)
        .lines()
        .rev()
        .find_map(|line: &str| line.strip_prefix(FRAME_PROGRESS)?.trim().parse().ok())
        .unwrap_or_default()
}

/// Classify a zero-frame render without mistaking metadata text for a diagnostic.
/// FFmpeg may report a truncated stream even when the process exits successfully.
///
/// # Arguments
///
/// - `&[u8]` - Level-tagged stderr from the final decode attempt.
///
/// # Returns
///
/// - `&'static str` - A decode failure or a clean empty range.
pub(super) fn empty_render(data: &[u8]) -> &'static str {
    for line in String::from_utf8_lossy(data).lines() {
        let line: &str = line.trim_start();
        let level: &str = match line.split_once("] ") {
            Some((prefix, rest)) if prefix.starts_with('[') && prefix.contains(" @ ") => {
                rest.trim_start()
            }
            _ => line,
        };
        if FAILURE_LEVELS
            .iter()
            .any(|tag: &&str| level.starts_with(tag))
        {
            return DECODE_FAILED;
        }
    }
    NO_FRAMES
}

/// Recover the rational input rate from the still's filter graph when consistent
/// with the rounded stream summary. Never guess an NTSC rate from a decimal.
///
/// # Arguments
///
/// - `&[u8]` - Diagnostics from the single mapped video input.
/// - `Option<f64>` - Rounded frame rate from the input declaration.
///
/// # Returns
///
/// - `Option<f64>` - Matching precise rate or the original reported rate.
pub(super) fn frame_rate(data: &[u8], reported: Option<f64>) -> Option<f64> {
    let rounded: f64 = reported?;
    String::from_utf8_lossy(data)
        .lines()
        .rev()
        .filter(|line: &&str| line.starts_with(GRAPH_INPUT))
        .find_map(|line: &str| {
            let ratio: &str = line
                .split_ascii_whitespace()
                .find_map(|word: &str| word.strip_prefix(RATE_RATIO))?;
            let (n, d): (&str, &str) = ratio.split_once(SLASH)?;
            let mut rate: f64 =
                f64::from(n.parse::<u32>().ok()?) / f64::from(d.parse::<u32>().ok()?);
            if rate > 0.0
                && line
                    .split_ascii_whitespace()
                    .any(|part: &str| part == MILLISECOND_BASE)
            {
                let period: f64 = f64::from(MOTION_HZ) / rate;
                let ticks: f64 = period.round();
                if ticks > 0.0 && (period - ticks).abs() <= PERIOD_TOLERANCE {
                    rate = f64::from(MOTION_HZ) / ticks;
                }
            }
            (rate > 0.0 && (rate - rounded).abs() <= RATE_PRECISION).then_some(rate)
        })
        .or(reported)
}

/// Extract the last useful ffmpeg diagnostic line.
///
/// # Arguments
///
/// - `&[u8]` - ffmpeg stderr payload.
///
/// # Returns
///
/// - `String`: Human-readable diagnostic or fallback text.
pub(super) fn diagnostic(data: &[u8]) -> String {
    String::from_utf8_lossy(data)
        .lines()
        .rev()
        .find(|line: &&str| !line.trim().is_empty())
        .unwrap_or(UNKNOWN_FFMPEG_ERROR)
        .to_string()
}

/// Convert a process spawn failure into a stable user diagnostic.
///
/// # Arguments
///
/// - `io::Error` - Process spawn error.
///
/// # Returns
///
/// - `String`: Missing-ffmpeg or general spawn error.
pub(super) fn spawn_error(error: io::Error) -> String {
    if var_os(FFMPEG_DIR).is_some() {
        format!("{FFMPEG_SPAWN} Check {FFMPEG_DIR}: {error}")
    } else if error.kind() == io::ErrorKind::NotFound {
        FFMPEG_MISSING.into()
    } else {
        format!("{FFMPEG_SPAWN} {error}")
    }
}
