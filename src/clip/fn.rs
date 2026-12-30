use super::*;

/// Restrict references in a portable project to one local filename.
///
/// # Arguments
///
/// - `&str` - Name stored in the project or entered in the editor.
///
/// # Returns
///
/// - `Result<&str, String>` - Leaf name without a directory or protocol.
pub(crate) fn leaf(name: &str) -> Result<&str, String> {
    if name.contains(SEPARATORS)
        || name.chars().any(char::is_control)
        || Path::new(name).file_name().and_then(OsStr::to_str) != Some(name)
    {
        return Err(BAD_NAME.into());
    }
    Ok(name)
}

/// Identify accidental replacements cheaply without reading a whole movie.
///
/// # Arguments
///
/// - `&Path` - Local video file next to the project.
///
/// # Returns
///
/// - `Result<String, String>` - Byte length and stable checksum of three sampled blocks.
fn identity(source: &Path) -> Result<String, String> {
    if !source
        .symlink_metadata()
        .is_ok_and(|m: fs::Metadata| m.is_file())
    {
        return Err(MISSING.into());
    }
    let mut input: File = File::open(source).map_err(|_: io::Error| MISSING)?;
    let bytes: u64 = input.metadata().map_err(|_: io::Error| MISSING)?.len();
    let mut block: [u8; SAMPLE] = [0; SAMPLE];
    let size: usize = bytes.min(SAMPLE as u64) as usize;
    let last: u64 = bytes - size as u64;
    let mut tag: u64 = OFFSET;
    for pos in [0, last / 2, last] {
        input
            .seek(SeekFrom::Start(pos))
            .and_then(|_: u64| input.read_exact(&mut block[..size]))
            .map_err(|_: io::Error| MISSING)?;
        for byte in &block[..size] {
            tag = (tag ^ u64::from(*byte)).wrapping_mul(PRIME);
        }
    }
    Ok(format!("{bytes}:{tag:016x}"))
}

/// Parse the fixed versioned record without accepting arbitrary paths or options.
///
/// # Arguments
///
/// - `&Path` - Directory containing the project.
/// - `&str` - Bounded project contents.
///
/// # Returns
///
/// - `Result<Plan, String>` - Editable clip settings validated against the original media.
fn parse(dir: &Path, text: &str) -> Result<Plan, String> {
    if text.len() as u64 > LIMIT || !text.ends_with(LINE) {
        return Err(INVALID.into());
    }
    let fields: Vec<&str> = text.lines().take(RECORD_FIELDS + 1).collect();
    let [
        HEADER,
        name,
        tag,
        start,
        end,
        effect,
        crop,
        mask,
        audio,
        head,
        anchor,
    ] = fields.as_slice()
    else {
        return Err(INVALID.into());
    };
    let path: PathBuf = dir.join(leaf(name)?);
    let source: String = path.to_str().ok_or(BAD_NAME)?.to_owned();
    movie::local_input(&source).map_err(|_: String| MISSING)?;
    if identity(&path)? != *tag {
        return Err(MISSING.into());
    }
    let start: f64 = movie::seconds(start)?;
    let end: Option<f64> = if *end == movie::TO_EOF {
        None
    } else {
        Some(movie::seconds(end)?)
    };
    let head: f64 = movie::seconds(head)?;
    if head < start || end.is_some_and(|stop: f64| head >= stop) {
        return Err(movie::TIME_ORDER.into());
    }
    let audio: movie::ClipAudio = if *audio == movie::KEEP_AUDIO {
        movie::ORIGINAL_AUDIO
    } else {
        movie::ClipAudio::parse(audio)?
    };
    audio.validate(start, end, None)?;
    let effect: movie::EffectMix = movie::parse_effect(effect)?;
    movie::rectangle(crop, movie::CROP_ERROR)?;
    let mut mask: Option<movie::EffectMask> = movie::effect_mask(mask)?;
    if *anchor != movie::OMIT {
        let key: &mut movie::EffectMask = mask.as_mut().ok_or(INVALID)?;
        if !key.points.is_empty() {
            return Err(INVALID.into());
        }
        key.points.push(movie::MaskPoint {
            time: movie::seconds(anchor)?,
            x: key.area.x,
            y: key.area.y,
        });
    }
    Ok(Plan {
        source,
        start,
        end,
        head,
        effect,
        crop: (*crop).into(),
        mask,
        audio,
    })
}

/// Build the same bounded renderer arguments for a restored plan or live preview.
///
/// # Arguments
///
/// - `&Plan` - Validated clip settings.
/// - `bool` - Render just the playhead frame instead of the whole cut.
///
/// # Returns
///
/// - `Vec<String>` - Arguments with an empty output path.
pub(crate) fn arguments(plan: &Plan, frame: bool) -> Vec<String> {
    let mask: String = plan
        .mask
        .as_ref()
        .map_or_else(|| movie::OMIT.into(), movie::EffectMask::argument);
    let mut args: Vec<String> = vec![
        movie::COMMAND.into(),
        String::new(),
        plan.source.clone(),
        if frame { plan.head } else { plan.start }.to_string(),
        plan.end
            .map_or_else(|| movie::TO_EOF.into(), |stop: f64| stop.to_string()),
        plan.effect.argument(),
        plan.crop.clone(),
        mask,
    ];
    if frame && plan.effect.preset == movie::TEMPORAL {
        args.push(format!("{}{}", movie::CONTEXT_PREFIX, plan.start));
    } else if !frame && plan.audio != movie::ORIGINAL_AUDIO {
        args.push(plan.audio.argument());
    }
    args
}

/// Render into a private folder. Saving a project checks the output without
/// allocating the full floating-point photo buffer used by the editor.
///
/// # Arguments
///
/// - `Vec<String>` - Frozen playhead arguments.
///
/// # Returns
///
/// - `Result<(TempDir, PathBuf, movie::Probe), String>` - Folder guard, image path and source measurements.
pub(crate) fn render_still(
    mut args: Vec<String>,
) -> Result<(TempDir, PathBuf, movie::Probe), String> {
    let dir: TempDir = tempdir().map_err(|e: io::Error| e.to_string())?;
    let target: PathBuf = dir.path().join(STILL);
    args[1] = target.to_str().ok_or(BAD_NAME)?.to_owned();
    let (_, info): (String, movie::Probe) = movie::video(&args[1..], None)?;
    Ok((dir, target, info))
}

/// Publish a sidecar only after its record and processed playhead have been checked.
///
/// # Arguments
///
/// - `&Path` - New project beside the source file.
/// - `&[String]` - Captured video command including its operation and destination.
/// - `f64` - Current source time.
/// - `Option<f64>` - First key waiting for a second position.
///
/// # Returns
///
/// - `Result<String, String>` - Confirmation or error without replacing a file.
pub(crate) fn save(
    path: &Path,
    args: &[String],
    head: f64,
    anchor: Option<f64>,
) -> Result<String, String> {
    let [_, _, input, start, end, effect, crop, mask, flags @ ..] = args else {
        return Err(INVALID.into());
    };
    // Store 100% in the original spelling even for command-line project creation.
    let effect: String = movie::parse_effect(effect)?.argument();
    let audio: String = movie::parse_audio(flags)?.argument();
    if path.exists() {
        return Err(EXISTING.into());
    }
    let source: PathBuf = movie::local_input(input)?;
    let parent: &Path = source.parent().ok_or(BAD_NAME)?;
    let dir: PathBuf = absolute(path).map_err(|_: io::Error| BAD_NAME)?;
    let dir: &Path = dir.parent().ok_or(BAD_NAME)?;
    if suffix(path) != EXTENSION
        || fs::canonicalize(dir).map_err(|_: io::Error| BAD_NAME)?
            != fs::canonicalize(parent).map_err(|_: io::Error| BAD_NAME)?
    {
        return Err(BAD_NAME.into());
    }
    let name: &str = leaf(source.file_name().and_then(OsStr::to_str).ok_or(BAD_NAME)?)?;
    let tag: String = identity(&source)?;
    let pending: String = anchor.map_or_else(|| movie::OMIT.into(), |t: f64| t.to_string());
    let text: String = format!(
        "{HEADER}\n{name}\n{tag}\n{start}\n{end}\n{effect}\n{crop}\n{mask}\n{audio}\n{head}\n{pending}\n"
    );
    let plan: Plan = parse(dir, &text)?;
    let (_, _, info): (TempDir, PathBuf, movie::Probe) = render_still(arguments(&plan, true))?;
    movie::validate_time(plan.start, plan.end.unwrap_or(plan.start), &info)?;
    plan.audio.validate(plan.start, plan.end, Some(&info))?;
    batch::write_new(path, text.as_bytes())?;
    Ok(PROJECT_SAVED.into())
}

/// Read a bounded local file; the linked video is always resolved beside it.
///
/// # Arguments
///
/// - `&Path` - Existing desktop clip project.
///
/// # Returns
///
/// - `Result<Plan, String>` - Restored plan or a format or source error.
pub(crate) fn load(path: &Path) -> Result<Plan, String> {
    if suffix(path) != EXTENSION
        || !path
            .symlink_metadata()
            .is_ok_and(|m: fs::Metadata| m.is_file() && m.len() <= LIMIT)
    {
        return Err(INVALID.into());
    }
    let mut text: String = String::new();
    let file: File = File::open(path).map_err(|_: io::Error| INVALID)?;
    file.take(LIMIT + 1)
        .read_to_string(&mut text)
        .map_err(|_: io::Error| INVALID)?;
    let project: PathBuf = absolute(path).map_err(|_: io::Error| BAD_NAME)?;
    parse(project.parent().ok_or(BAD_NAME)?, &text)
}

/// Export an existing project without exposing the output path to its contents.
///
/// # Arguments
///
/// - `&Path` - Versioned edit record.
/// - `&str` - Explicit caller-selected output.
///
/// # Returns
///
/// - `Result<String, String>` - Renderer result.
pub(crate) fn render(path: &Path, out: &str) -> Result<String, String> {
    let plan: Plan = load(path)?;
    let mut args: Vec<String> = arguments(&plan, suffix(Path::new(out)) == movie::PNG_EXTENSION);
    args[1] = out.into();
    movie::video(&args[1..], Some(plan.head)).map(|(report, _): (String, movie::Probe)| report)
}
