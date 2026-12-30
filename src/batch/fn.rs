use super::*;

/// Parse a finite command parameter within inclusive limits.
///
/// # Arguments
///
/// - `&str` - Numeric token.
/// - `f32` - Lower limit.
/// - `f32` - Upper limit.
///
/// # Returns
///
/// - `Result<f32, String>`: Validated value or argument error.
pub(crate) fn number(arg: &str, low: f32, high: f32) -> Result<f32, String> {
    arg.parse::<f32>()
        .ok()
        .filter(|v: &f32| (low..=high).contains(v))
        .ok_or_else(|| INVALID.into())
}

/// Adjust an existing selection without flattening the source layers.
///
/// # Arguments
///
/// - `&[String]` - Input project, edge operation and pixel radius.
///
/// # Returns
///
/// - `Result<(Document, String), String>`: Updated document and summary or error.
pub(crate) fn refine_project(args: &[String]) -> Result<(Document, String), String> {
    let [source, mode, radius] = args else {
        return Err(INVALID.into());
    };
    if suffix(Path::new(source)) != PROJECT {
        return Err(INVALID.into());
    }
    let size: u32 = edge_radius(radius).ok_or(INVALID)?;
    let edit: Edit = match mode.as_str() {
        EXPAND => Edit::ExpandSelection(size),
        CONTRACT => Edit::ContractSelection(size),
        RIM => Edit::SelectionRim(size),
        _ => return Err(INVALID.into()),
    };
    let mut doc: Document = open_sequence(&args[..1])?;
    doc.edit(edit)?;
    Ok((doc, format!("{DO_REFINE} {mode} {size} px")))
}

/// Create a luminosity selection from one supported photo or project.
///
/// # Arguments
///
/// - `&[String]` - Input, low, high, transition and selection mode.
///
/// # Returns
///
/// - `Result<Document, String>`: Selected document or argument error.
pub(crate) fn luminosity(args: &[String]) -> Result<Document, String> {
    let [_, low, high, transition, mode] = args else {
        return Err(INVALID.into());
    };
    let low: f32 = number(low, 0.0, 1.0)?;
    let high: f32 = number(high, 0.0, 1.0)?;
    if low > high {
        return Err(INVALID.into());
    }
    let transition: f32 = number(transition, 0.0, 1.0)?;
    let (intersect, reveal): (bool, bool) = match mode.as_str() {
        SELECT => (false, false),
        INTERSECT => (true, false),
        REVEAL => (false, true),
        _ => return Err(INVALID.into()),
    };
    let mut doc: Document = open_sequence(&args[..1])?;
    doc.edit(Edit::Luminosity(low, high, transition, intersect))?;
    if reveal {
        doc.edit(Edit::RevealSelection)?;
    }
    Ok(doc)
}

/// Load a CLI input sequence with the same decoder as the editor.
///
/// # Arguments
///
/// - `&[String]` - Ordered file names.
///
/// # Returns
///
/// - `Result<Document, String>`: Document with one layer per frame.
pub(crate) fn open_sequence(paths: &[String]) -> Result<Document, String> {
    import_frames(
        paths
            .iter()
            .map(|name: &String| read_source(PathBuf::from(name))),
        None,
    )
}

/// Align red and blue channels to the green reference.
///
/// # Arguments
///
/// - `&[String]` - Input followed by auto or four channel offsets.
///
/// # Returns
///
/// - `Result<(Document, String), String>`: Edited document and applied offsets or error.
pub(crate) fn rgb_align(args: &[String]) -> Result<(Document, String), String> {
    let [input, rest @ ..] = args else {
        return Err(INVALID.into());
    };
    let request: Option<[f32; 4]> = match rest {
        [mode] if mode == RGB_AUTO => None,
        [rx, ry, bx, by] => Some([
            number(rx, -16.0, 16.0)?,
            number(ry, -16.0, 16.0)?,
            number(bx, -16.0, 16.0)?,
            number(by, -16.0, 16.0)?,
        ]),
        _ => return Err(INVALID.into()),
    };
    let mut doc: Document = open_sequence(from_ref(input))?;
    let (offsets, _): ([f32; 4], bool) = align_channels(&mut doc, request)?;
    Ok((
        doc,
        format!(
            "{DO_RGB_ALIGN} RX {} RY {} BX {} BY {}",
            offsets[0], offsets[1], offsets[2], offsets[3]
        ),
    ))
}

/// Publish the synchronized output only if the destination is unused.
///
/// # Arguments
///
/// - `&Path` - New destination.
/// - `&[u8]` - Complete encoded output.
///
/// # Returns
///
/// - `Result<(), String>`: Write status.
pub(crate) fn write_new(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let dir: &Path = path.parent().ok_or(INVALID)?;
    let mut tmp: NamedTempFile =
        NamedTempFile::new_in(dir).map_err(|e: io::Error| e.to_string())?;
    io::Write::write_all(&mut tmp, bytes).map_err(|e: io::Error| e.to_string())?;
    tmp.as_file()
        .sync_all()
        .map_err(|e: io::Error| e.to_string())?;
    tmp.persist_noclobber(path)
        .map_err(|e: PersistError| e.to_string())?;
    Ok(())
}

/// Align frames or add a quality-selected stack to a document.
///
/// # Arguments
///
/// - `&[String]` - Registration and input arguments.
/// - `bool` - Stop before stacking.
///
/// # Returns
///
/// - `Result<(Document, String), String>`: Edited document and frame report.
pub(crate) fn integration(args: &[String], align_only: bool) -> Result<(Document, String), String> {
    let mode: Registration = registration(&args[0])?;
    let mut doc: Document = open_sequence(&args[if align_only { 1 } else { 3 }..])?;
    let frames: Vec<&Rgba32FImage> = doc.images();
    let count: usize = frames.len();
    if count < 2 {
        return Err(NEED_TWO.to_owned());
    }
    if align_only {
        let shifted: Vec<Rgba32FImage> = Astro::align(&frames, mode)?;
        doc.edit(Edit::Align(shifted))?;
        return Ok((doc, format!("aligned {count}")));
    }
    let options: StackOptions = stack_options(mode, &args[1], &args[2])?;
    let result: StackResult = Astro::stack(&frames, &options)?;
    let used: usize = result.get_used();
    doc.edit(Edit::Stack(STACK_NAME.into(), result.into_image()))?;
    Ok((doc, format!("stacked {used}/{count}")))
}

/// Validate named development parameters in slider order.
///
/// # Arguments
///
/// - `&[String]` - Key and value pairs.
///
/// # Returns
///
/// - `Result<Adjustments, String>`: Development settings or an invalid-argument error.
pub(crate) fn adjustments(args: &[String]) -> Result<Adjustments, String> {
    let mut settings: Adjustments = Adjustments::default();
    for arg in args {
        let (k, v): (&str, &str) = arg.split_once('=').ok_or(INVALID)?;
        let Some((_, _, (low, high), set, _)) = TRACKS
            .into_iter()
            .find(|(_, key, _, _, _): &Track| *key == k)
        else {
            return Err(INVALID.into());
        };
        set(&mut settings, number(v, low, high)?);
    }
    Ok(settings)
}

/// Read one calibration image unless the caller omitted the slot.
///
/// # Arguments
///
/// - `&str` - File name or omission marker.
///
/// # Returns
///
/// - `Result<Option<Rgba32FImage>, String>`: Optional master frame.
pub(crate) fn master(path: &str) -> Result<Option<Rgba32FImage>, String> {
    if path == DASH {
        return Ok(None);
    }
    let (p, b): (PathBuf, Vec<u8>) = read_source(PathBuf::from(path))?;
    let mut frames: Vec<Rgba32FImage> = Formats::decode(&b, &suffix(&p))?;
    if frames.len() != 1 {
        return Err(SINGLE.into());
    }
    Ok(frames.pop())
}

/// Warm up each kernel and report the median of five measured runs.
///
/// # Returns
///
/// - `Result<String, String>`: Image dimensions, thread count and timings.
pub(crate) fn benchmark() -> Result<String, String> {
    let doc: Document = sample()?;
    let frame: &Rgba32FImage = doc.active_image();
    let settings: Adjustments = Adjustments::from([
        0.6, 0.2, 0.0, 0.0, 0.0, 0.0, 0.1, 0.0, 0.2, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
    ]);
    let mut options: StackOptions = StackOptions::default();
    options.set_registration(Registration::None);
    options.set_combine(Combine::Mean);
    options.set_keep(1.0);
    options.set_local(false);
    let mut lines: Vec<String> = Vec::new();
    for op in [DO_GRADE, DO_WAVE, DO_STACK] {
        let mut times: Vec<f64> = Vec::new();
        for i in 0..6 {
            let start: Instant = Instant::now();
            let result: Rgba32FImage = match op {
                DO_GRADE => Develop::develop(frame, &settings),
                DO_WAVE => Astro::wavelets(frame, [0.33; 6], 0.002),
                _ => Astro::stack(&[frame; 8], &options)?.into_image(),
            };
            let ms: f64 = start.elapsed().as_secs_f64() * 1e3;
            drop(black_box(result));
            if i > 0 {
                times.push(ms);
            }
        }
        times.sort_by(f64::total_cmp);
        lines.push(format!("{op}: {:.2} ms median (n=5)", times[2]));
    }
    Ok(format!(
        "{}x{}, {} threads: {}",
        frame.width(),
        frame.height(),
        current_num_threads(),
        lines.join("; ")
    ))
}
/// Validate a single recording, interval and explicit sample convention.
///
/// # Arguments
///
/// - `&[String]` - Recording, first frame, last frame and convention.
///
/// # Returns
///
/// - `Result<(&Path, SerSelection), String>`: Input path and range.
pub(crate) fn ser_arguments(args: &[String]) -> Result<(&Path, SerSelection), String> {
    let [path, first, last, convention] = args else {
        return Err(INVALID.into());
    };
    let siril: bool = match convention.as_str() {
        SER_SPEC => false,
        SER_SIRIL => true,
        _ => return Err(INVALID.into()),
    };
    Ok((Path::new(path), ser_selection(first, last, siril)?))
}
/// Parse a shared registration mode.
///
/// # Arguments
///
/// - `&str` - Mode token.
///
/// # Returns
///
/// - `Result<Registration, String>`: Mode or invalid argument.
fn registration(name: &str) -> Result<Registration, String> {
    ALIGNMENTS
        .into_iter()
        .find_map(|(_, key, mode): (&str, &str, Registration)| (key == name).then_some(mode))
        .ok_or_else(|| INVALID.into())
}

/// Parse identical quality controls for loose images and recording windows.
///
/// # Arguments
///
/// - `Registration` - Registration method.
/// - `&str` - Combiner name.
/// - `&str` - Fraction of frames to keep.
///
/// # Returns
///
/// - `Result<StackOptions, String>`: Validated integration settings.
fn stack_options(mode: Registration, name: &str, fraction: &str) -> Result<StackOptions, String> {
    let combine: Combine = INTEGRATORS
        .into_iter()
        .find_map(|(_, key, method): (&str, &str, Combine)| (key == name).then_some(method))
        .ok_or(INVALID)?;
    let keep: f32 = number(fraction, f32::MIN_POSITIVE, 1.0)?;
    let mut options: StackOptions = StackOptions::default();
    options.set_registration(mode);
    options.set_combine(combine);
    options.set_keep(keep);
    options.set_local(matches!(mode, Registration::Planet | Registration::Surface));
    Ok(options)
}

/// Validate the frame range and registration settings before decoding any frames.
///
/// # Arguments
///
/// - `&[String]` - Seven SER integration arguments.
///
/// # Returns
///
/// - `Result<(&Path, SerSelection, StackOptions), String>` - Source, window and settings.
fn ser_settings(args: &[String]) -> Result<(&Path, SerSelection, StackOptions), String> {
    let (path, selection): (&Path, SerSelection) = ser_arguments(&args[..4])?;
    if selection.0 == selection.1 {
        return Err(NEED_TWO.into());
    }
    let options: StackOptions = stack_options(registration(&args[4])?, &args[5], &args[6])?;
    Ok((path, selection, options))
}

/// Measure the same automatic selection and global alignment as a full stack without rendering.
///
/// # Arguments
///
/// - `&str` - Stack or SER stack command.
/// - `&[String]` - Source and selection options without the destination.
///
/// # Returns
///
/// - `Result<StackReport, String>` - Full-frame decisions and global offsets.
pub(crate) fn stack_report(command: &str, args: &[String]) -> Result<StackReport, String> {
    if command == DO_SER_STACK && args.len() == 7 {
        let (path, selection, options): (&Path, SerSelection, StackOptions) = ser_settings(args)?;
        let images: Vec<Rgba32FImage> = read_ser(path, selection)?;
        let frames: Vec<&Rgba32FImage> = images.iter().collect();
        let result: StackResult<()> = Astro::analyze_stack(&frames, &options)?;
        return StackReport::from_sources(
            ser_names(path, selection.0).take(frames.len()).enumerate(),
            &result,
            options,
            StackScope::FullFrame,
        );
    }
    if command != DO_STACK || args.len() < 4 {
        return Err(INVALID.into());
    }
    let options: StackOptions = stack_options(registration(&args[0])?, &args[1], &args[2])?;
    let doc: Document = open_sequence(&args[3..])?;
    let frames: Vec<&Rgba32FImage> = doc.images();
    if frames.len() < 2 {
        return Err(NEED_TWO.into());
    }
    let result: StackResult<()> = Astro::analyze_stack(&frames, &options)?;
    StackReport::capture(&doc, &result, options, StackScope::FullFrame)
}

/// Integrate a selected recording without materializing unused frames as layers.
///
/// # Arguments
///
/// - `&[String]` - Window arguments and three integration controls.
/// - `bool` - Keep the original frames for an editable project.
///
/// # Returns
///
/// - `Result<(Document, String), String>`: Stack and selection report.
pub(crate) fn ser_stack(args: &[String], project: bool) -> Result<(Document, String), String> {
    let (path, selection, options): (&Path, SerSelection, StackOptions) = ser_settings(args)?;
    let images: Vec<Rgba32FImage> = read_ser(path, selection)?;
    let count: usize = images.len();
    let frames: Vec<&Rgba32FImage> = images.iter().collect();
    let result: StackResult = Astro::stack(&frames, &options)?;
    let used: usize = result.get_used();
    let doc: Document = if project {
        let mut source: Document = ser_document(path, selection.0, images)?;
        source.edit(Edit::Stack(STACK_NAME.into(), result.into_image()))?;
        source
    } else {
        Document::new(result.into_image())?
    };
    Ok((
        doc,
        format!("stacked {used}/{count} · {}–{}", selection.0, selection.1),
    ))
}
/// Create a point-source project while keeping the original layers intact.
///
/// # Arguments
///
/// - `&[String]` - Input file, threshold, radius, feather and selection operation.
///
/// # Returns
///
/// - `Result<(Document, String), String>` - Edited project and candidate count.
pub(crate) fn star_project(args: &[String]) -> Result<(Document, String), String> {
    let [_, threshold, radius, feather, action] = args else {
        return Err(INVALID.into());
    };
    let settings: [f32; 3] = [
        number(threshold, 2.0, 12.0)?,
        number(radius, 1.0, 12.0)?,
        number(feather, 0.0, 12.0)?,
    ];
    let mode: StarScope = match action.as_str() {
        SELECT | REVEAL => StarScope::Select,
        STAR_PROTECT => StarScope::Protect,
        INTERSECT => StarScope::Intersect,
        STAR_EXCLUDE => StarScope::Exclude,
        _ => return Err(INVALID.into()),
    };
    let mut doc: Document = open_sequence(&args[..1])?;
    let detected: usize = stellar_selection(&mut doc, settings, mode)?;
    if action == REVEAL {
        doc.edit(Edit::RevealSelection)?;
    }
    Ok((doc, format!("{DO_STARS} {detected}")))
}
/// Parse exactly six bounded coefficients without allocating a token vector.
///
/// # Arguments
///
/// - `&str` - Comma-separated scale values, finest first.
/// - `f32` - Lowest allowed gain or noise level.
///
/// # Returns
///
/// - `Result<[f32; 6], String>` - Validated band values or an argument error.
pub(crate) fn bands(arg: &str, minimum: f32) -> Result<[f32; 6], String> {
    let mut values: [f32; 6] = [0.0; 6];
    let mut tokens: Split<'_, char> = arg.split(',');
    for value in &mut values {
        *value = number(tokens.next().ok_or(INVALID)?, minimum, 5.0)?;
    }
    if tokens.next().is_some() {
        return Err(INVALID.into());
    }
    Ok(values)
}
/// Build a selection or enabled mask without flattening source layers.
///
/// # Arguments
///
/// - `&str` - Selection command.
/// - `&[String]` - Input path, source kind, optional geometry and operation.
///
/// # Returns
///
/// - `Result<(Document, String), String>` - Layered project and job report or validation error.
pub(crate) fn selection_project(
    command: &str,
    args: &[String],
) -> Result<(Document, String), String> {
    let [_, kind, params @ .., mode] = args else {
        return Err(INVALID.into());
    };
    let op: SelectionOp = match mode.as_str() {
        SELECT => SelectionOp::Replace,
        REVEAL if command != DO_LAYER_SELECT => SelectionOp::Replace,
        GRADIENT_ADD => SelectionOp::Add,
        INTERSECT => SelectionOp::Intersect,
        GRADIENT_REMOVE => SelectionOp::Subtract,
        _ => return Err(INVALID.into()),
    };
    let edit: Edit = match (command, params) {
        (DO_LAYER_SELECT, []) => {
            let source: SelectionSource = match kind.as_str() {
                RAW_ALPHA => SelectionSource::Alpha,
                SAVED_MASK => SelectionSource::Mask,
                _ => return Err(INVALID.into()),
            };
            Edit::LayerSelection(source, op)
        }
        (DO_COLOR_RANGE, [x, y, u, v]) => {
            let scope: ColorScope = match kind.as_str() {
                ALL_COLORS => ColorScope::All,
                CONNECTED => ColorScope::Connected,
                _ => return Err(INVALID.into()),
            };
            Edit::ColorRange(
                (coordinate(x)?, coordinate(y)?),
                number(u, 0.0, 1.0)?,
                number(v, 0.0, 1.0)?,
                scope,
                op,
            )
        }
        (DO_GRADIENT, [x, y, u, v]) => {
            let shape: GradientShape = match kind.as_str() {
                GRADIENT_LINE => GradientShape::Linear,
                GRADIENT_CIRCLE => GradientShape::Radial,
                _ => return Err(INVALID.into()),
            };
            let parse: fn(&str) -> Result<u32, &'static str> =
                |value: &str| value.parse::<u32>().map_err(|_: ParseIntError| INVALID);
            let start: (u32, u32) = (parse(x)?, parse(y)?);
            let end: (u32, u32) = (parse(u)?, parse(v)?);
            Edit::GradientSelection(start, end, shape, op)
        }
        _ => return Err(INVALID.into()),
    };
    let mut doc: Document = open_sequence(&args[..1])?;
    doc.edit(edit)?;
    if mode == REVEAL {
        doc.edit(Edit::RevealSelection)?;
    }
    Ok((doc, format!("{command} {kind} {mode}")))
}

/// Parse one unsigned decimal raw-image coordinate.
///
/// # Arguments
///
/// - `&str` - Numeric token without a sign or radix prefix.
///
/// # Returns
///
/// - `Result<u32, String>`: Pixel coordinate or argument error.
fn coordinate(arg: &str) -> Result<u32, String> {
    if arg.is_empty() || !arg.bytes().all(|byte: u8| byte.is_ascii_digit()) {
        return Err(INVALID.into());
    }
    arg.parse::<u32>()
        .map_err(|_: ParseIntError| INVALID.into())
}

/// Clone original active-layer samples along a validated pixel path.
///
/// # Arguments
///
/// - `&[String]` - Input, source, brush controls and pixel endpoint pairs.
///
/// # Returns
///
/// - `Result<Document, String>`: Edited document or validation error.
pub(crate) fn clone_stamp(args: &[String]) -> Result<Document, String> {
    let [input, sx, sy, radius, hardness, opacity, vertices @ ..] = args else {
        return Err(INVALID.into());
    };
    let (pairs, remainder): (&[[String; 2]], &[String]) = vertices.as_chunks::<2>();
    if pairs.is_empty() || !remainder.is_empty() || pairs.len() > MAX_STAMP_VERTICES {
        return Err(INVALID.into());
    }
    let source: (u32, u32) = (coordinate(sx)?, coordinate(sy)?);
    let radius: f32 = number(radius, 1.0, 250.0)?;
    let hardness: f32 = number(hardness, 0.0, 1.0)?;
    let opacity: f32 = number(opacity, 0.0, 1.0)?;
    if opacity <= 0.0 {
        return Err(INVALID.into());
    }
    let mut path: Vec<(u32, u32)> = Vec::with_capacity(pairs.len());
    for [x, y] in pairs {
        path.push((coordinate(x)?, coordinate(y)?));
    }
    let mut doc: Document = open_sequence(from_ref(input))?;
    doc.edit(Edit::CloneStamp(source, path, radius, hardness, opacity))?;
    Ok(doc)
}
