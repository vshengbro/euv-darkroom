use super::*;

/// Create per-window settings without storing transient frames in photo history.
///
/// # Returns
///
/// - `Cut` - Editing signals.
pub(crate) fn state() -> Cut {
    Cut {
        source: Signal::new(String::new()),
        project: Signal::new(String::new()),
        start: Signal::new(0.to_string()),
        end: Signal::new(CLIP_END.to_owned()),
        crop: Signal::new(String::new()),
        mask: Signal::new(String::new()),
        feather: Signal::new(0.to_string()),
        outside: Signal::new(false),
        motion: Signal::new(None),
        mute: Signal::new(false),
        volume: Signal::new(movie::ORIGINAL_AUDIO.volume.to_string()),
        fade_in: Signal::new(0.to_string()),
        fade_out: Signal::new(0.to_string()),
        effect: Signal::new(movie::ORIGINAL),
        strength: Signal::new(movie::FULL_STRENGTH.to_string()),
        levels: Signal::new(Vec::new()),
        position: Signal::new(0.0),
        open_head: Signal::new(None),
        preview: Signal::new(None),
        region: Signal::new(None),
        drag: Signal::new(None),
        source_info: Signal::new(None),
    }
}

/// Find the first nominal frame not before a seek, allowing for decimal roundoff.
///
/// # Arguments
///
/// - `f64` - Start timestamp.
/// - `f64` - Nominal frame rate.
///
/// # Returns
///
/// - `f64` - Inclusive frame index.
fn first_index(start: f64, fps: f64) -> f64 {
    (start * fps - movie::FRAME_EPSILON).ceil().max(0.0)
}

/// Form nominal timestamps from integer motion ticks when the rate is exact.
/// Dividing by an already rounded NTSC rate can put a key one float too late.
///
/// # Arguments
///
/// - `f64` - Whole source frame number.
/// - `f64` - Positive source frame rate.
///
/// # Returns
///
/// - `f64` - Seconds on the same clock as the rendered frame.
fn frame_time(frame: f64, fps: f64) -> f64 {
    let hz: f64 = f64::from(movie::MOTION_HZ);
    let ticks: f64 = (hz / fps).round();
    if ticks > 0.0 && hz / ticks == fps {
        frame * ticks / hz
    } else {
        frame / fps
    }
}

/// Map the half-open range to the first nominal frame and the number of steps.
///
/// # Arguments
///
/// - `f64` - Inclusive start in seconds.
/// - `f64` - Exclusive end in seconds.
/// - `f64` - Nominal frame rate.
/// - `Option<f64>` - Container length reported to centisecond precision.
///
/// # Returns
///
/// - `(f64, f64)` - First frame number and nonnegative interval count.
fn frame_span(start: f64, end: f64, fps: f64, duration: Option<f64>) -> (f64, f64) {
    let first: f64 = first_index(start, fps);
    let stop: f64 = if duration == Some(end) {
        (end * fps).round()
    } else {
        first_index(end, fps)
    };
    (first, (stop - first - 1.0).max(0.0))
}

/// Reset only the temporal controls, leaving the frame and grading settings intact.
///
/// # Arguments
///
/// - `Cut` - Active clip.
/// - `Option<f64>` - Source duration if reported by the container.
fn full_range(c: Cut, duration: Option<f64>) {
    ReactiveRuntime::batch(|| {
        c.start.set(0.to_string());
        c.end
            .set(duration.map_or_else(|| CLIP_END.to_owned(), |end: f64| end.to_string()));
        c.position.set(0.0);
        c.open_head.set(None);
    });
}

/// Validate edit boundaries against the currently measured source.
///
/// # Arguments
///
/// - `Cut` - Controls to sample.
///
/// # Returns
///
/// - `Result<Timing, String>` - In point, optional out point and still timestamp or a range error.
fn checked_timing(c: Cut) -> Result<Timing, String> {
    let source: Option<movie::Probe> = measured(c);
    let start: f64 = c
        .start
        .get()
        .trim()
        .parse()
        .map_err(|_: ParseFloatError| TIME_RANGE)?;
    if !start.is_finite() || start < 0.0 {
        return Err(TIME_RANGE.into());
    }
    let duration: Option<f64> = source.and_then(|info: movie::Probe| info.duration);
    let out: String = c.end.get();
    let end: Option<f64> = if out.trim() == CLIP_END {
        duration
    } else {
        Some(
            out.trim()
                .parse()
                .map_err(|_: ParseFloatError| TIME_RANGE)?,
        )
    };
    if let Some(limit) = end {
        if !limit.is_finite() || limit <= start {
            return Err(TIME_RANGE.into());
        }
        if let Some(info) = source {
            movie::validate_time(start, limit, &info)?;
        }
    }
    let position: f64 = f64::from(c.position.get());
    let head: f64 = match (end, source.and_then(|info: movie::Probe| info.fps)) {
        (Some(limit), Some(fps)) => {
            let (first, steps): (f64, f64) = frame_span(start, limit, fps, duration);
            frame_time(first + (position * steps).round(), fps)
        }
        (Some(limit), None) => start + position * (limit - start - 0.001).max(0.0),
        (None, Some(fps)) => c
            .open_head
            .get()
            .unwrap_or_else(|| frame_time(first_index(start, fps), fps)),
        (None, None) => c.open_head.get().unwrap_or(start),
    };
    if !head.is_finite() || end.is_some_and(|limit: f64| head >= limit) {
        return Err(TIME_RANGE.into());
    }
    Ok(Timing { start, end, head })
}

/// Read the width separately so typing a new value cannot erase the path.
///
/// # Arguments
///
/// - `Cut` - Clip fields and editable keyframes.
///
/// # Returns
///
/// - `Result<Option<movie::EffectMask>, String>` - Current mask or an actionable field error.
fn edited_mask(c: Cut) -> Result<Option<movie::EffectMask>, String> {
    let bounds: String = c.mask.get();
    let bounds: &str = bounds.trim();
    if bounds.is_empty() {
        return Ok(None);
    }
    let Some(area) = movie::rectangle(bounds, BAD_MASK)? else {
        return Ok(None);
    };
    let mut mask: movie::EffectMask =
        movie::fixed_mask(area, c.feather.get().trim(), c.outside.get())
            .map_err(|_: String| format!("羽化请输入 0–{} 的整数", area.feather_limit()))?;
    if let Some(path) = c
        .motion
        .get()
        .filter(|p: &movie::EffectMask| p.area == area)
    {
        mask.points = path.points;
        mask.curve = path.curve;
    }
    Ok(Some(mask))
}

/// Capture all current settings once for preview, export or project saving.
///
/// # Arguments
///
/// - `Cut` - Active video controls.
/// - `View` - Drawing previews bypass the region being replaced.
/// - `bool` - A still preview never depends on unfinished sound fields.
///
/// # Returns
///
/// - `Result<clip::Plan, String>` - Snapshot of the edit or a field error.
fn capture(c: Cut, view: View, frame: bool) -> Result<clip::Plan, String> {
    let source: String = c.source.get();
    if source.is_empty() {
        return Err(CHOOSE_FIRST.into());
    }
    let Timing { start, end, head } = checked_timing(c)?;
    let crop: String = c.crop.get();
    let crop: String = if view == View::Crop || crop.trim().is_empty() {
        movie::OMIT.into()
    } else {
        crop.trim().into()
    };
    let processed: bool = view == View::Processed;
    let preset: movie::MovieEffect = if processed {
        c.effect.get()
    } else {
        movie::ORIGINAL
    };
    let intensity: movie::Intensity = if preset == movie::ORIGINAL {
        movie::Intensity::Fixed(movie::FULL_STRENGTH)
    } else {
        let keys: Vec<movie::StrengthKey> = c.levels.get();
        if keys.is_empty() {
            movie::Intensity::Fixed(movie::strength(&c.strength.get()).ok_or(BAD_STRENGTH)?)
        } else {
            movie::Intensity::Track(keys)
        }
    };
    // A still that follows EOF must read new temporal neighbors past the cached duration.
    let end: Option<f64> = if frame && c.end.get_untracked().trim() == CLIP_END {
        None
    } else {
        end
    };
    Ok(clip::Plan {
        source,
        start,
        end,
        head,
        effect: movie::EffectMix { preset, intensity },
        crop,
        mask: if processed { edited_mask(c)? } else { None },
        audio: if frame {
            movie::ORIGINAL_AUDIO
        } else {
            sound(c, start, end)?
        },
    })
}

/// Use the same crop and effect settings for frame previews and movie export.
///
/// # Arguments
///
/// - `Cut` - Video settings.
/// - `bool` - Use the playhead rather than the in point.
///
/// # Returns
///
/// - `Result<Vec<String>, String>` - Arguments with an unfilled destination or an input error.
fn request(c: Cut, frame: bool) -> Result<Vec<String>, String> {
    Ok(clip::arguments(&capture(c, View::Processed, frame)?, frame))
}

/// Decode one exact processed frame for inspection or photo editing.
///
/// # Arguments
///
/// - `Vec<String>` - Frozen preview arguments.
///
/// # Returns
///
/// - `Result<(Rgba32FImage, movie::Probe), String>` - Full resolution frame and source measurements.
fn decode_frame(args: Vec<String>) -> Result<(Rgba32FImage, movie::Probe), String> {
    let (_dir, target, info): (TempDir, PathBuf, movie::Probe) =
        clip::render_still(args).map_err(|error: String| {
            if error == movie::DECODE_FAILED {
                UNREADABLE_FRAME.into()
            } else {
                error
            }
        })?;
    let (_, bytes): (PathBuf, Vec<u8>) = read_source(target)?;
    let frame: Rgba32FImage = Formats::decode(&bytes, movie::PNG_EXTENSION)?
        .pop()
        .ok_or(NO_FILES)?;
    Ok((frame, info))
}

/// Downsample the processed frame before crossing the worker boundary.
///
/// # Arguments
///
/// - `Vec<String>` - Captured clip settings.
///
/// # Returns
///
/// - `Result<(ImageBuffer, movie::Probe, u32, u32), String>` - Preview, source metadata and full output dimensions.
fn proof(args: Vec<String>) -> Result<(ImageBuffer, movie::Probe, u32, u32), String> {
    let (frame, info): (Rgba32FImage, movie::Probe) = decode_frame(args)?;
    let image: RgbaImage = Formats::preview(&frame, 2048);
    Ok((
        ImageBuffer::new(image.width(), image.height(), image.into_raw()),
        info,
        frame.width(),
        frame.height(),
    ))
}

/// Submit an explicit no-clobber export on the media worker.
///
/// # Arguments
///
/// - `Desk` - Current window.
/// - `&str` - Requested file extension.
fn export_clip(d: Desk, ext: &str) {
    if d.busy.get_untracked() {
        d.message(WAIT_MSG);
        return;
    }
    let mut args: Vec<String> = match request(d.cut, ext != movie::MP4_EXTENSION) {
        Ok(values) => values,
        Err(error) => {
            d.message(&error);
            return;
        }
    };
    let Some(file) = FileDialog::new()
        .set_title(SAVE_TITLE)
        .set_file_name(format!("Darkroom.{ext}"))
        .add_filter(ext, &[ext])
        .save_file()
    else {
        return;
    };
    let Some(path) = file.to_str() else {
        d.message(BAD_PATH);
        return;
    };
    if suffix(&file) != ext {
        d.message(EXTENSION_ERROR);
        return;
    }
    args[1] = path.to_owned();
    process(
        d,
        move || Darkroom::batch(&args),
        move |_: String| d.message(SAVED),
    );
}

/// Forget transient geometry whenever the source or its display changes.
///
/// # Arguments
///
/// - `Cut` - Local editor state.
pub(crate) fn invalidate(c: Cut) {
    c.drag.set(None);
    c.region.set(None);
    c.preview.set(None);
}

/// Prepare a normal proof or the precise coordinate space for the next drag.
///
/// # Arguments
///
/// - `Desk` - Window containing the clip.
/// - `View` - Preview stage to render.
fn preview(d: Desk, view: View) {
    preview_at(d, FrameRequest::Inspect(view));
}

/// Commit a seek only after it has produced a real frame.
///
/// # Arguments
///
/// - `Desk` - Window containing the clip.
/// - `FrameRequest` - Automatic proof, explicit inspection or tentative seek.
fn preview_at(d: Desk, request: FrameRequest) {
    let (view, seek): (View, Option<FrameSeek>) = match request {
        FrameRequest::Inspect(view) => (view, None),
        FrameRequest::Seek(target) => (View::Processed, Some(target)),
        FrameRequest::Effect => (View::Processed, None),
    };
    if d.busy.get_untracked() {
        d.message(WAIT_MSG);
        return;
    }
    let c: Cut = d.cut;
    let mut plan: clip::Plan = match capture(c, view, true) {
        Ok(plan) => plan,
        Err(error) => {
            d.message(&error);
            return;
        }
    };
    let start: f64 = plan.start;
    let duration: Option<f64> = measured(c).and_then(|info: movie::Probe| info.duration);
    let expected: Vec<String> = clip::arguments(&plan, true);
    let args: Vec<String> = if let Some(target) = seek {
        plan.head = target.time;
        clip::arguments(&plan, true)
    } else {
        invalidate(c);
        expected.clone()
    };
    let valid = move || {
        d.library.get_untracked() == PAGE
            && capture(c, view, true).is_ok_and(|now: clip::Plan| {
                now.start == start && clip::arguments(&now, true) == expected
            })
    };
    let apply = move |(image, info, w, h): (ImageBuffer, movie::Probe, u32, u32)| {
        // Preserve the decoded time, not the slider fraction, when a recording grows.
        let remap: bool = plan.end.is_none() && duration != info.duration;
        let position: Option<f32> = if remap {
            match project_position(&plan, info) {
                Ok(position) => info.duration.map(|_: f64| position),
                Err(error) => {
                    d.message(&error);
                    return;
                }
            }
        } else {
            seek.and_then(|target: FrameSeek| target.position)
        };
        ReactiveRuntime::batch(|| {
            if let Some(value) = position {
                c.position.set_if_changed(value);
                c.open_head.set_if_changed(None);
            } else if remap || seek.is_some() {
                c.open_head.set_if_changed(Some(plan.head));
            }
            c.source_info.set(Some((plan.source, info)));
        });
        c.preview.set(Some(image));
        c.region
            .set((view != View::Processed).then_some((view, w, h)));
        d.message(match view {
            View::Processed => CLIP_READY,
            View::Crop => PICK_CROP,
            View::Mask => PICK_MASK,
            View::Destination => KEY_PICK,
        });
    };
    if matches!(request, FrameRequest::Effect) {
        d.message(&format!("已选择 · {}", c.effect.get_untracked().label));
        // Explicit jobs reserve the editor. Only an automatic proof can still
        // own the response slot here. Replace its waiting request, not its worker.
        if d.pending_job
            .with_ref(|job: &PendingJob| job.poll.is_some())
        {
            d.pending_job.update(|job: &mut PendingJob| {
                job.next_proof = Some(Box::new(move || {
                    if valid() {
                        preview_at(d, FrameRequest::Effect);
                    }
                }));
                true
            });
            return;
        }
        let _: bool = submit_media(
            d,
            move || proof(args),
            move |result: Result<(ImageBuffer, movie::Probe, u32, u32), String>| {
                let mut next: Option<Box<dyn FnOnce()>> = None;
                d.pending_job.update(|job: &mut PendingJob| {
                    next = job.next_proof.take();
                    next.is_some()
                });
                if let Some(next) = next {
                    next();
                } else if valid() {
                    match result {
                        Ok(frame) => apply(frame),
                        Err(error) => d.message(&error),
                    }
                }
            },
        );
        return;
    }
    process(
        d,
        move || {
            proof(args).map_err(|error: String| {
                if seek.is_some() && error == movie::NO_FRAMES {
                    AT_END.into()
                } else {
                    error
                }
            })
        },
        move |frame: (ImageBuffer, movie::Probe, u32, u32)| {
            if valid() {
                apply(frame);
            }
        },
    );
}

/// Open a new source without inheriting marks or a crop from another clip.
///
/// # Arguments
///
/// - `Desk` - Owner of the editing session.
fn choose(d: Desk) {
    if d.busy.get_untracked() {
        d.message(WAIT_MSG);
        return;
    }
    let Some(file) = FileDialog::new()
        .set_title(PICK_VIDEO)
        .add_filter(LABEL, &movie::INPUT_EXTENSIONS)
        .add_filter(PROJECT_TITLE, &[clip::EXTENSION])
        .pick_file()
    else {
        return;
    };
    if suffix(&file) == clip::EXTENSION {
        read_project(d, file);
        return;
    }
    let Some(path) = file.to_str() else {
        d.message(BAD_PATH);
        return;
    };
    let source: String = path.into();
    let previous: String = d.cut.source.get_untracked();
    let args: Vec<String> = first_frame(&source);
    process(
        d,
        move || proof(args),
        move |(image, info, _, _): (ImageBuffer, movie::Probe, u32, u32)| {
            if d.library.get_untracked() == PAGE && d.cut.source.get_untracked() == previous {
                activate(d, source, info, image);
            }
        },
    );
}

/// Build a project path beside the current source, never from a directory in the name box.
///
/// # Arguments
///
/// - `Cut` - Active video and optional project name.
///
/// # Returns
///
/// - `Result<PathBuf, String>` - Sibling path with a project extension.
fn sibling(c: Cut) -> Result<PathBuf, String> {
    let source: String = c.source.get_untracked();
    if source.is_empty() {
        return Err(CHOOSE_FIRST.into());
    }
    let path: &Path = Path::new(&source);
    let entry: String = c.project.get_untracked();
    if entry.trim().is_empty() {
        return Ok(path.with_extension(clip::EXTENSION));
    }
    let name: &str = clip::leaf(entry.trim())?;
    if suffix(Path::new(name)) == clip::EXTENSION {
        return Ok(path.with_file_name(name));
    }
    Ok(path.with_file_name(format!("{name}.{}", clip::EXTENSION)))
}

/// Snapshot the playhead and a pending first key before queuing the save.
///
/// # Arguments
///
/// - `Desk` - Active editor.
fn save_project(d: Desk) {
    let c: Cut = d.cut;
    let (path, mut plan): (PathBuf, clip::Plan) =
        match sibling(c).and_then(|p: PathBuf| Ok((p, capture(c, View::Processed, false)?))) {
            Ok(captured) => captured,
            Err(error) => {
                d.message(&error);
                return;
            }
        };
    if c.end.get_untracked().trim() == CLIP_END {
        plan.end = None;
    }
    let anchor: Option<f64> =
        plan.mask
            .as_ref()
            .and_then(|m: &movie::EffectMask| match m.points.as_slice() {
                [first] => Some(first.time),
                _ => None,
            });
    let name: String = path
        .file_name()
        .and_then(OsStr::to_str)
        .unwrap_or_default()
        .to_owned();
    let dest: PathBuf = path.clone();
    process(
        d,
        move || clip::save(&dest, &clip::arguments(&plan, false), plan.head, anchor),
        move |message: String| {
            if sibling(c).as_ref() == Ok(&path) {
                c.project.set(name.clone());
            }
            d.message(&format!("{message} · {name}"));
        },
    );
}

/// Read and decode off-thread before replacing the current cut, never the photo document.
///
/// # Arguments
///
/// - `Desk` - Active editor.
/// - `PathBuf` - Selected project.
fn read_project(d: Desk, path: PathBuf) {
    let c: Cut = d.cut;
    let before = move || {
        (
            c.project.get_untracked(),
            request(c, false),
            c.position.get_untracked(),
            c.open_head.get_untracked(),
            c.source.get_untracked(),
        )
    };
    let expected: (
        String,
        Result<Vec<String>, String>,
        f32,
        Option<f64>,
        String,
    ) = before();
    process(
        d,
        move || {
            let name: String = path
                .file_name()
                .and_then(OsStr::to_str)
                .ok_or(BAD_PATH)?
                .into();
            let plan: clip::Plan = clip::load(&path)?;
            let (image, info, _, _): (ImageBuffer, movie::Probe, u32, u32) =
                proof(clip::arguments(&plan, true))?;
            let position: f32 = project_position(&plan, info)?;
            Ok((name, plan, info, position, image))
        },
        move |(name, plan, info, position, image): (
            String,
            clip::Plan,
            movie::Probe,
            f32,
            ImageBuffer,
        )| {
            if d.library.get_untracked() == PAGE && before() == expected {
                restore(d, name, plan, info, position, image);
            }
        },
    );
}

/// Keep transport actions visible even on the narrowest supported window.
///
/// # Arguments
///
/// - `Desk` - Current session.
///
/// # Returns
///
/// - `NodeId` - Top action bar.
pub(crate) fn toolbar(d: Desk) -> NodeId {
    row(vec![
        button(EDIT_PHOTO, false, move || {
            d.tab.set(0);
            d.message(DONE);
        }),
        button(PICK_VIDEO, false, move || choose(d)),
        spacer(),
        button(TRY_FRAME, false, move || preview(d, View::Processed)),
        button(MOVIE_OUT, true, move || {
            export_clip(d, movie::MP4_EXTENSION)
        }),
    ])
}

/// Show the current still timestamp independently of the exported duration.
///
/// # Arguments
///
/// - `Desk` - Current session.
///
/// # Returns
///
/// - `NodeId` - Timecode and image export control.
pub(crate) fn transport(d: Desk) -> NodeId {
    let clock: NodeId =
        Context::current().reactive_text(label_style(13.0, Color::hex(0x76ddcd)), move || {
            checked_timing(d.cut).map_or_else(
                |error: String| error,
                |time: Timing| match time.end {
                    Some(end) => {
                        format!("{:.3} s    ·    时长 {:.3} s", time.head, end - time.start)
                    }
                    None => format!("{:.3} s    ·    至{CLIP_END}", time.head),
                },
            )
        });
    row(vec![
        clock,
        spacer(),
        button(FRAME_OUT, false, move || {
            export_clip(d, movie::PNG_EXTENSION)
        }),
    ])
}

/// Mount the clip inspector and invalidate proofs on every visual setting change.
///
/// # Arguments
///
/// - `Desk` - Current session.
///
/// # Returns
///
/// - `Vec<NodeId>` - Time, crop, effect and audio controls.
pub(crate) fn panel(d: Desk) -> Vec<NodeId> {
    let c: Cut = d.cut;
    let path: NodeId = field(c.source, MOVIE_PATH);
    let frame: Signal<String> = Signal::new(String::new());
    let bound: Cell<bool> = Cell::new(false);
    canvas::watch(path, move || {
        let _: (String, String, String) = (c.source.get(), c.start.get(), c.end.get());
        if bound.replace(true) {
            c.open_head.set_if_changed(None);
        }
    });
    let previous: Cell<Option<FrameKey>> = Cell::new(None);
    canvas::watch(path, move || {
        let effect: movie::MovieEffect = c.effect.get();
        let timing: Option<Timing> = checked_timing(c).ok();
        let next: FrameKey = FrameKey {
            source: c.source.get(),
            time: timing.map(|time: Timing| time.head),
            window: timing
                .filter(|_: &Timing| effect == movie::TEMPORAL)
                .map(|time: Timing| (time.start, time.end)),
            effect,
            strength: c.strength.get(),
            crop: c.crop.get(),
            mask: c.mask.get(),
            feather: c.feather.get(),
            outside: c.outside.get(),
        };
        if let Some(old) = previous.take() {
            if old.source != next.source {
                c.levels.set_if_changed(Vec::new());
            }
            if old.source != next.source || old.mask != next.mask {
                reset_mask_style(c);
            }
            if old.source != next.source || old.crop != next.crop || old.mask != next.mask {
                c.motion.set(None);
            }
            if old != next {
                invalidate(c);
            }
        }
        previous.set(Some(next));
    });
    vec![
        path,
        dynamic(move || {
            source_summary(c)
                .map_or_else(|| vec![label(TOOL_HINT)], |text: String| vec![label(&text)])
        }),
        label(IN_POINT),
        field(c.start, IN_POINT),
        label(OUT_POINT),
        field(c.end, OUT_POINT),
        dynamic(move || {
            if c.end.get().trim() == CLIP_END
                && measured(c).is_none_or(|info: movie::Probe| info.duration.is_none())
            {
                vec![label(OPEN_HINT)]
            } else {
                vec![control(POSITION, c.position, 0.0, 1.0)]
            }
        }),
        group(vec![
            button(MARK_IN, false, move || mark(d, Mark::In)),
            button(MARK_OUT, false, move || mark(d, Mark::Out)),
            button(FULL_CLIP, false, move || mark(d, Mark::Full)),
        ]),
        group(vec![
            button(PREVIOUS, false, move || navigate(d, Navigation::Step(-1))),
            button(NEXT, false, move || navigate(d, Navigation::Step(1))),
            button(TO_LAYER, false, move || insert_frame(d)),
        ]),
        Context::current().reactive_text(label_style(12.0, Color::hex(0x98c8e0)), move || {
            frame_readout(c).unwrap_or_default()
        }),
        group(vec![
            field(frame, FRAME_NUMBER),
            button(JUMP, false, move || {
                let input: String = frame.get_untracked();
                let value: &str = input.trim();
                if value.bytes().all(|byte: u8| byte.is_ascii_digit())
                    && let Ok(number) = value.parse::<u32>()
                {
                    navigate(d, Navigation::Frame(number));
                } else {
                    d.message(BAD_FRAME);
                }
            }),
        ]),
        dynamic(move || effect_controls(d)),
        group(vec![
            button(DRAW_CROP, false, move || preview(d, View::Crop)),
            button(DRAW_MASK, false, move || preview(d, View::Mask)),
            button(RESET_REGIONS, false, move || {
                if !d.busy.get_untracked() {
                    c.crop.set(String::new());
                    c.mask.set(String::new());
                }
                preview(d, View::Processed);
            }),
        ]),
        title(CROP_AREA),
        field(c.crop, RECT_HINT),
        title(FILTER_AREA),
        field(c.mask, RECT_HINT),
        label(RECT_NOTE),
        dynamic(move || region_controls(d)),
        dynamic(move || mask_controls(d)),
        dynamic(move || sound_controls(c)),
        title(PROJECT_TITLE),
        label(PROJECT_NOTE),
        field(c.project, PROJECT_NAME),
        group(vec![
            button(SAVE_CUT, true, move || save_project(d)),
            button(READ_CUT, false, move || match sibling(c) {
                Ok(path) => read_project(d, path),
                Err(error) => d.message(&error),
            }),
            button(PICK_CUT, false, move || {
                if !d.busy.get_untracked()
                    && let Some(path) = FileDialog::new()
                        .set_title(PICK_CUT)
                        .add_filter(PROJECT_TITLE, &[clip::EXTENSION])
                        .pick_file()
                {
                    read_project(d, path);
                }
            }),
        ]),
    ]
}

/// Validate the sound draft independently from the current preview time.
///
/// # Arguments
///
/// - `Cut` - Live controls.
/// - `f64` - Inclusive source start.
/// - `Option<f64>` - Current numeric end when available.
///
/// # Returns
///
/// - `Result<movie::ClipAudio, String>` - Settings or a recoverable field error.
fn sound(c: Cut, start: f64, end: Option<f64>) -> Result<movie::ClipAudio, String> {
    let audio: movie::ClipAudio = movie::ClipAudio::from_fields(
        c.mute.get(),
        &c.volume.get(),
        &c.fade_in.get(),
        &c.fade_out.get(),
    )
    .map_err(|_: String| AUDIO_BAD.to_owned())?;
    let explicit: Option<f64> = end.filter(|_: &f64| c.end.get().trim() != CLIP_END);
    audio.validate(start, explicit, measured(c).as_ref())?;
    Ok(audio)
}

/// Replace the sound fields together on open, reset or project restoration.
///
/// # Arguments
///
/// - `Cut` - Live controls.
/// - `movie::ClipAudio` - Stored sound settings.
fn install_audio(c: Cut, audio: movie::ClipAudio) {
    ReactiveRuntime::batch(|| {
        c.mute.set(audio.muted);
        c.volume.set(audio.volume.to_string());
        c.fade_in.set(audio.fade_in.to_string());
        c.fade_out.set(audio.fade_out.to_string());
    });
}

/// Keep inputs mounted while the summary reacts to incomplete numbers or trim changes.
///
/// # Arguments
///
/// - `Cut` - Live controls.
///
/// # Returns
///
/// - `Vec<NodeId>` - Audio controls without a second frame-preview pipeline.
fn sound_controls(c: Cut) -> Vec<NodeId> {
    let mute: NodeId = EuvCheckbox::new(c.mute, MUTE.to_owned(), theme()).mount();
    let restore: NodeId = button(RESTORE_AUDIO, false, move || {
        install_audio(c, movie::ORIGINAL_AUDIO)
    });
    if measured(c).is_some_and(|info: movie::Probe| !info.has_audio) {
        return vec![mute, label("原片无音轨"), restore];
    }
    let summary: NodeId =
        Context::current().reactive_text(label_style(12.0, Color::hex(0x98c8e0)), move || {
            match checked_timing(c).and_then(|t: Timing| sound(c, t.start, t.end)) {
                Err(error) => error,
                Ok(a) if a.muted => MUTED_NOTE.into(),
                Ok(a) if a.volume == 0 => ZERO_NOTE.into(),
                Ok(a) => format!(
                    "{}% · 淡入 {} / 淡出 {} ms",
                    a.volume, a.fade_in, a.fade_out
                ),
            }
        });
    let preset: NodeId = button(&format!("首尾 {SOFT_AUDIO_MS} ms"), false, move || {
        ReactiveRuntime::batch(|| {
            c.fade_in.set(SOFT_AUDIO_MS.to_string());
            c.fade_out.set(SOFT_AUDIO_MS.to_string());
        });
    });
    vec![
        title(SOUND),
        mute,
        summary,
        label(VOLUME),
        field(c.volume, VOLUME),
        dynamic(move || {
            let raised: bool = c
                .volume
                .get()
                .parse::<u32>()
                .is_ok_and(|v: u32| v > movie::ORIGINAL_AUDIO.volume);
            vec![label(if raised { CLIPPING_HINT } else { AUDIO_HINT })]
        }),
        equal_row(vec![label(FADE_IN), label(FADE_OUT)]),
        equal_row(vec![field(c.fade_in, FADE_IN), field(c.fade_out, FADE_OUT)]),
        equal_row(vec![preset, restore]),
    ]
}

/// Keep denoising pairs on the same row even on compact layouts.
///
/// # Arguments
///
/// - `Desk` - Active clip editor.
///
/// # Returns
///
/// - `Vec<NodeId>` - Active title and presets sharing one selection.
fn effect_controls(d: Desk) -> Vec<NodeId> {
    let c: Cut = d.cut;
    let selected: movie::MovieEffect = c.effect.get();
    let choice = move |effect: movie::MovieEffect| -> NodeId {
        button(effect.label, selected == effect, move || {
            select_effect(d, effect, None)
        })
    };
    let mut controls: Vec<NodeId> = vec![
        label(&format!("当前特效 · {}", selected.label)),
        group(movie::BASIC_EFFECTS.map(choice).into()),
    ];
    for pair in movie::DENOISE_EFFECTS.chunks(2) {
        controls.push(equal_row(pair.iter().copied().map(choice).collect()));
    }
    if selected == movie::TEMPORAL {
        controls.push(label(TEMPORAL_HINT));
    }
    if selected == movie::ORIGINAL {
        return controls;
    }
    let keys: Vec<movie::StrengthKey> = c.levels.get();
    let keyed: bool = !keys.is_empty();
    let readout: NodeId =
        Context::current().reactive_text(label_style(12.0, Color::hex(0x98c8e0)), move || {
            if keyed {
                return match checked_timing(c) {
                    Ok(t) => format!(
                        "当前强度 · {}% · {} 点",
                        level_at(&keys, t.head),
                        keys.len()
                    ),
                    Err(error) => error,
                };
            }
            match movie::strength(&c.strength.get()) {
                Some(0) => "特效强度 · 0%（原色）".into(),
                Some(percent) => format!("特效强度 · {percent}%"),
                None => BAD_STRENGTH.into(),
            }
        });
    let shortcuts: [NodeId; 3] = QUICK_STRENGTH.map(|percent: u8| {
        button(&format!("{percent}%"), false, move || {
            if keyed {
                edit_level(d, LevelEdit::Set(percent));
            } else {
                select_effect(d, selected, Some(percent));
            }
        })
    });
    controls.push(readout);
    if keyed {
        let draft: Signal<String> = Signal::new(String::new());
        controls.extend([
            label(LEVEL_HINT),
            group(vec![
                field(draft, NEW_LEVEL),
                button(WRITE_LEVEL, true, move || record_level(d, draft)),
            ]),
            group(shortcuts.into()),
            group(vec![
                button(PREV_LEVEL, false, move || adjacent_level(d, false)),
                button(NEXT_LEVEL, false, move || adjacent_level(d, true)),
            ]),
            group(vec![
                button(DELETE_LEVEL, false, move || {
                    edit_level(d, LevelEdit::Delete)
                }),
                button(FREEZE_LEVEL, false, move || {
                    edit_level(d, LevelEdit::Freeze)
                }),
            ]),
        ]);
    } else {
        controls.extend([
            group(vec![
                field(c.strength, STRENGTH_FIELD),
                button(SHOW_STRENGTH, true, move || {
                    select_effect(d, selected, None)
                }),
            ]),
            group(shortcuts.into()),
            button(RECORD_LEVEL, false, move || record_level(d, c.strength)),
        ]);
    }
    controls
}

/// Sample the nonempty track for the rounded readout and conversion to a fixed setting.
///
/// # Arguments
///
/// - `&[movie::StrengthKey]` - Chronological levels.
/// - `f64` - Source seconds, not elapsed trim time.
///
/// # Returns
///
/// - `u8` - Closest integer strength, holding the nearest endpoint outside the keys.
fn level_at(keys: &[movie::StrengthKey], time: f64) -> u8 {
    let index: usize = keys.partition_point(|key: &movie::StrengthKey| key.time < time);
    if index == 0 {
        return keys[0].percent;
    }
    let a: movie::StrengthKey = keys[index - 1];
    let Some(b) = keys.get(index) else {
        return a.percent;
    };
    let progress: f64 = (time - a.time) / (b.time - a.time);
    (f64::from(a.percent) + (f64::from(b.percent) - f64::from(a.percent)) * progress).round() as u8
}

/// Keep unfinished text out of the committed strength track.
///
/// # Arguments
///
/// - `Desk` - Active editor.
/// - `Signal<String>` - Fixed value for the first point or a separate draft thereafter.
fn record_level(d: Desk, input: Signal<String>) {
    if let Some(percent) = movie::strength(&input.get_untracked()) {
        edit_level(d, LevelEdit::Set(percent));
    } else {
        d.message(BAD_STRENGTH);
    }
}

/// Match the nearest in-range key mapped to this nominal frame, including a key
/// imported between frames. Retain its original time when replacing the value.
///
/// # Arguments
///
/// - `Cut` - Source frame rate and metadata.
/// - `Timing` - Playhead and half-open trim bounds.
/// - `&[movie::StrengthKey]` - Chronologically ordered strength markers.
///
/// # Returns
///
/// - `Result<usize, usize>` - Existing index or the chronological insertion point.
fn level_slot(c: Cut, timing: Timing, keys: &[movie::StrengthKey]) -> Result<usize, usize> {
    let head: f64 = timing.head;
    let position: usize =
        match keys.binary_search_by(|key: &movie::StrengthKey| key.time.total_cmp(&head)) {
            Ok(hit) => return Ok(hit),
            Err(pos) => pos,
        };
    let fps: f64 = measured(c)
        .and_then(|info: movie::Probe| info.fps)
        .ok_or(position)?;
    let mut best: Result<usize, usize> = Err(position);
    let mut distance: f64 = f64::INFINITY;
    for index in [position.saturating_sub(1), position] {
        if let Some(key) = keys.get(index)
            && key.time >= timing.start
            && timing.end.is_none_or(|end: f64| key.time < end)
            && (key.time * fps).round() == (head * fps).round()
            && (key.time - head).abs() < distance
        {
            best = Ok(index);
            distance = (key.time - head).abs();
        }
    }
    best
}

/// Keep key edits ordered and independent of selection geometry and trim settings.
///
/// # Arguments
///
/// - `Desk` - Active editor.
/// - `LevelEdit` - Change requested at the playhead.
fn edit_level(d: Desk, edit: LevelEdit) {
    if d.busy.get_untracked() {
        d.message(WAIT_MSG);
        return;
    }
    let c: Cut = d.cut;
    if c.source.get_untracked().is_empty() {
        d.message(CHOOSE_FIRST);
        return;
    }
    let timing: Timing = match checked_timing(c) {
        Ok(timing) => timing,
        Err(error) => {
            d.message(&error);
            return;
        }
    };
    let time: f64 = timing.head;
    let mut keys: Vec<movie::StrengthKey> = c.levels.get_untracked();
    let at: Result<usize, usize> = level_slot(c, timing, &keys);
    match edit {
        LevelEdit::Set(percent) => match at {
            Ok(index) => keys[index].percent = percent,
            Err(index) if keys.len() < movie::MAX_STRENGTH_KEYS => {
                keys.insert(index, movie::StrengthKey { time, percent })
            }
            Err(_) => {
                d.message(LEVEL_LIMIT);
                return;
            }
        },
        LevelEdit::Delete => {
            let Ok(index) = at else {
                d.message(LEVEL_MISSING);
                return;
            };
            let key: movie::StrengthKey = keys.remove(index);
            if keys.is_empty() {
                c.strength.set(key.percent.to_string());
            }
        }
        LevelEdit::Freeze => {
            if keys.is_empty() {
                return;
            }
            c.strength.set(level_at(&keys, time).to_string());
            keys.clear();
        }
    }
    c.levels.set(keys);
    preview_at(d, FrameRequest::Effect);
}

/// Jump between strength markers independently of any spatial keys.
///
/// # Arguments
///
/// - `Desk` - Active editor.
/// - `bool` - Whether to move forward.
fn adjacent_level(d: Desk, forward: bool) {
    seek_key(
        d,
        forward,
        d.cut
            .levels
            .get_untracked()
            .into_iter()
            .map(|key: movie::StrengthKey| key.time),
    );
}

/// Change the effect or its contribution without resetting the mask or playhead.
///
/// # Arguments
///
/// - `Desk` - Active editor.
/// - `movie::MovieEffect` - Selected preset.
/// - `Option<u8>` - Quick percentage, or keep the current entry.
fn select_effect(d: Desk, effect: movie::MovieEffect, strength: Option<u8>) {
    if d.busy.get_untracked() {
        d.message(WAIT_MSG);
        return;
    }
    let c: Cut = d.cut;
    c.effect.set_if_changed(effect);
    if let Some(percent) = strength {
        c.strength.set_if_changed(percent.to_string());
    }
    if !c.source.get_untracked().is_empty() {
        preview_at(d, FrameRequest::Effect);
    }
}

/// Use the default hard interior for a replacement region, even at identical bounds.
///
/// # Arguments
///
/// - `Cut` - Region fields on the current clip.
fn reset_mask_style(c: Cut) {
    c.outside.set_if_changed(false);
    c.feather.set_if_changed(0.to_string());
}

/// Choose the processed side independently of the motion path and feather width.
///
/// # Arguments
///
/// - `Desk` - Active clip editor.
///
/// # Returns
///
/// - `Vec<NodeId>` - Side controls and legal widths in post-crop pixels.
fn region_controls(d: Desk) -> Vec<NodeId> {
    let c: Cut = d.cut;
    let Ok(Some(area)) = movie::rectangle(c.mask.get().trim(), BAD_MASK) else {
        return Vec::new();
    };
    let side: NodeId = dynamic(move || {
        let selected: bool = c.outside.get();
        let choices: Vec<NodeId> = MASK_SIDES
            .into_iter()
            .map(|(name, outside): (&str, bool)| {
                button(name, selected == outside, move || {
                    if !d.busy.get_untracked() {
                        c.outside.set_if_changed(outside);
                        preview(d, View::Processed);
                    }
                })
            })
            .collect();
        vec![group(choices)]
    });
    let limit: u32 = area.feather_limit();
    if limit == 0 {
        return vec![side, label(THIN_MASK)];
    }
    let preset = move |radius: u32| {
        if !d.busy.get_untracked() {
            c.feather.set_if_changed(radius.to_string());
            preview(d, View::Processed);
        }
    };
    vec![
        side,
        title(&format!("向内羽化 · 0–{limit} px")),
        field(c.feather, FEATHER_FIELD),
        group(vec![
            button(HARD_EDGE, false, move || preset(0)),
            button(SOFT_EDGE, false, move || preset((limit / 3).max(1))),
            button(SHOW_FEATHER, true, move || preview(d, View::Processed)),
        ]),
    ]
}

/// Mount extra path controls only after a second position has been placed.
///
/// # Arguments
///
/// - `Desk` - Active clip editor.
///
/// # Returns
///
/// - `Vec<NodeId>` - Placement controls and the active mask summary.
fn mask_controls(d: Desk) -> Vec<NodeId> {
    let c: Cut = d.cut;
    let path: Option<movie::EffectMask> = c.motion.get();
    let moving: bool = path
        .as_ref()
        .is_some_and(|keys: &movie::EffectMask| keys.points.len() > 1);
    let mut placement: Vec<NodeId> = Vec::new();
    if !moving {
        placement.push(button(KEY_START, false, move || record_origin(d)));
    }
    placement.extend([
        button(
            if moving { KEY_PLACE } else { KEY_END },
            moving,
            move || pick_destination(d),
        ),
        button(KEY_CLEAR, false, move || {
            if !d.busy.get_untracked() && c.motion.get_untracked().is_some() {
                c.motion.set(None);
                preview(d, View::Processed);
            }
        }),
    ]);
    let mut nodes: Vec<NodeId> = vec![group(placement)];
    let Some(keys) = path else {
        nodes.push(label(if c.mask.get().trim().is_empty() {
            KEY_HINT
        } else {
            FIXED_MASK
        }));
        nodes.push(label(KEY_HELP));
        return nodes;
    };
    let start: movie::MaskPoint = keys.points[0];
    if !moving {
        nodes.push(label(&format!("起点 {:.3} s · 待设置终点", start.time)));
        nodes.push(label(KEY_HELP));
        return nodes;
    }
    let stop: movie::MaskPoint = keys.points[keys.points.len() - 1];
    nodes.push(label(&format!(
        "移动 {:.3} → {:.3} s",
        start.time, stop.time
    )));
    nodes.push(label(&format!(
        "左上角 {},{} → {},{}",
        start.x, start.y, stop.x, stop.y
    )));
    nodes.push(group(
        KEY_CURVES
            .into_iter()
            .map(|(name, curve): (&str, movie::MotionCurve)| {
                button(name, curve == keys.curve, move || {
                    if !d.busy.get_untracked()
                        && let Some(mut path) = c.motion.get_untracked()
                        && path.curve != curve
                    {
                        path.curve = curve;
                        c.motion.set(Some(path));
                        preview(d, View::Processed);
                    }
                })
            })
            .collect(),
    ));
    nodes.push(Context::current().reactive_text(
        label_style(12.0, Color::hex(0x98c8e0)),
        move || {
            let count: usize = keys.points.len();
            if let Ok(time) = checked_timing(c)
                && let Ok(index) = keys.locate(time.head)
            {
                let point: movie::MaskPoint = keys.points[index];
                format!("关键帧 {}/{count} · {},{}", index + 1, point.x, point.y)
            } else {
                format!("共 {count} 个关键帧")
            }
        },
    ));
    nodes.push(group(vec![
        button(KEY_PREV, false, move || adjacent_key(d, false)),
        button(KEY_NEXT, false, move || adjacent_key(d, true)),
        button(KEY_REMOVE, false, move || remove_key(d)),
    ]));
    nodes
}

/// Navigate by source time, ignoring keys outside the active trim.
///
/// # Arguments
///
/// - `Desk` - Active clip editor.
/// - `bool` - Whether to seek forwards.
fn adjacent_key(d: Desk, forward: bool) {
    let c: Cut = d.cut;
    let Some(keys) = c.motion.get_untracked() else {
        return;
    };
    seek_key(
        d,
        forward,
        keys.points.into_iter().map(|p: movie::MaskPoint| p.time),
    );
}

/// Resolve adjacent markers against the selected source frame range.
///
/// # Arguments
///
/// - `Desk` - Active editor.
/// - `bool` - Whether to seek forward.
/// - `I` - Ordered source seconds for the selected track.
fn seek_key<I>(d: Desk, forward: bool, mut times: I)
where
    I: DoubleEndedIterator<Item = f64>,
{
    let c: Cut = d.cut;
    let Ok(time) = checked_timing(c) else {
        d.message(TIME_RANGE);
        return;
    };
    let Some(fps) = measured(c).and_then(|probe: movie::Probe| probe.fps) else {
        d.message(NEED_RATE);
        return;
    };
    let frame: f64 = (time.head * fps).round();
    let point: Option<f64> = if forward {
        times.find(|t: &f64| (*t * fps).round() > frame)
    } else {
        times.rfind(|t: &f64| (*t * fps).round() < frame)
    };
    if let Some(key) = point
        && key >= time.start
        && time.end.is_none_or(|end: f64| key < end)
        && (key * fps).round() <= f64::from(u32::MAX)
    {
        navigate(d, Navigation::Frame((key * fps).round() as u32));
    } else {
        d.message(KEY_NONE);
    }
}

/// Remove only the key at the playhead; leave the static origin intact.
///
/// # Arguments
///
/// - `Desk` - Active clip editor.
fn remove_key(d: Desk) {
    let c: Cut = d.cut;
    if d.busy.get_untracked() {
        d.message(WAIT_MSG);
        return;
    }
    let Some(mut keys) = c.motion.get_untracked() else {
        return;
    };
    let Ok(time) = checked_timing(c) else {
        d.message(TIME_RANGE);
        return;
    };
    match keys.locate(time.head) {
        Err(_) => d.message(KEY_ABSENT),
        Ok(0) => d.message(KEY_ANCHOR),
        Ok(index) => {
            keys.points.remove(index);
            c.motion.set(Some(keys));
            preview(d, View::Processed);
        }
    }
}

/// Anchor the static rectangle to a previewed frame, not the trim start.
///
/// # Arguments
///
/// - `Desk` - Active clip editor.
fn record_origin(d: Desk) {
    let c: Cut = d.cut;
    if d.busy.get_untracked() {
        d.message(WAIT_MSG);
        return;
    }
    let mut mask: movie::EffectMask = match edited_mask(c) {
        Ok(Some(mask)) => mask,
        Ok(None) => return d.message(KEY_HINT),
        Err(error) => return d.message(&error),
    };
    let Ok(Timing { head, .. }) = checked_timing(c) else {
        d.message(KEY_PREVIEW);
        return;
    };
    if c.preview.get_untracked().is_none() || c.region.get_untracked().is_some() {
        d.message(KEY_PREVIEW);
        return;
    }
    mask.points = vec![movie::MaskPoint {
        time: head,
        x: mask.area.x,
        y: mask.area.y,
    }];
    mask.curve = movie::MotionCurve::Linear;
    c.motion.set(Some(mask));
    d.message(KEY_STORED);
}

/// Show a cropped placement proof only for an editable time and a valid key count.
///
/// # Arguments
///
/// - `Desk` - Active clip editor.
fn pick_destination(d: Desk) {
    let c: Cut = d.cut;
    let Some(keys) = c.motion.get_untracked() else {
        d.message(KEY_MISSING);
        return;
    };
    match checked_timing(c) {
        Ok(time) if time.head > keys.points[0].time => {
            if keys.points.len() >= movie::MAX_MASK_KEYS && keys.locate(time.head).is_err() {
                d.message(KEY_LIMIT);
            } else {
                preview(d, View::Destination);
            }
        }
        Ok(_) => d.message(KEY_LATER),
        Err(error) => d.message(&error),
    }
}

/// Map a screen center into an integer origin, keeping the complete mask in view.
///
/// # Arguments
///
/// - `f32` - Local pointer coordinate.
/// - `f32` - Displayed axis extent.
/// - `u32` - Source axis extent.
/// - `u32` - Mask axis extent.
///
/// # Returns
///
/// - `u32` - Origin after rounding and edge clamping.
fn mask_origin(pointer: f32, extent: f32, pixels: u32, size: u32) -> u32 {
    let center: f64 = f64::from(pointer) * f64::from(pixels) / f64::from(extent);
    (center - f64::from(size) * 0.5)
        .round()
        .clamp(0.0, f64::from(pixels.saturating_sub(size))) as u32
}

/// Compute the exact rectangle shared by the drag outline and the accepted point.
///
/// # Arguments
///
/// - `movie::PixelRect` - Original fixed mask dimensions.
/// - `(u32, u32)` - Post-crop source dimensions.
/// - `Rect` - Fitted frame on the canvas.
/// - `Point` - Requested center in screen coordinates.
///
/// # Returns
///
/// - `movie::PixelRect` - Translated mask in post-crop pixels.
fn placed_mask(
    area: movie::PixelRect,
    (w, h): (u32, u32),
    rect: Rect,
    center: Point,
) -> movie::PixelRect {
    movie::PixelRect {
        x: mask_origin(
            center.get_x() - rect.get_x(),
            rect.get_width(),
            w,
            area.width,
        ),
        y: mask_origin(
            center.get_y() - rect.get_y(),
            rect.get_height(),
            h,
            area.height,
        ),
        ..area
    }
}

/// Fit a proof without reusing photo geometry, brush gestures or overlays.
///
/// # Arguments
///
/// - `Cut` - Active clip.
/// - `Rect` - Available canvas bounds.
/// - `&mut DisplayList` - Render commands.
pub(crate) fn draw_frame(c: Cut, bounds: Rect, list: &mut DisplayList) {
    let Some(buffer) = c.preview.get_untracked() else {
        return;
    };
    let rect: Rect = frame_bounds(&buffer, bounds);
    list.push(DrawCommand::Image {
        rect,
        buffer,
        radius: CornerRadius::all(0.0),
        opacity: 1.0,
    });
    if let Some((mut a, mut b)) = c.drag.get_untracked() {
        if let Some((View::Destination, w, h)) = c.region.get_untracked()
            && let Some(keys) = c.motion.get_untracked()
        {
            let area: movie::PixelRect = placed_mask(keys.area, (w, h), rect, b);
            let scale_x: f32 = rect.get_width() / w as f32;
            let scale_y: f32 = rect.get_height() / h as f32;
            a = Point::new(
                rect.get_x() + area.x as f32 * scale_x,
                rect.get_y() + area.y as f32 * scale_y,
            );
            b = Point::new(
                a.get_x() + area.width as f32 * scale_x,
                a.get_y() + area.height as f32 * scale_y,
            );
        }
        let x: Point = Point::new(b.get_x(), a.get_y());
        let y: Point = Point::new(a.get_x(), b.get_y());
        for (from, to) in [(a, x), (x, b), (b, y), (y, a)] {
            stroke(list, from, to, Color::rgba(0, 0, 0, 200), 3.0);
            stroke(list, from, to, Color::hex(0x71eed6), 1.5);
        }
    }
}

/// Fit both the overlay and hit testing to the letterboxed preview.
///
/// # Arguments
///
/// - `&ImageBuffer` - Current proof.
/// - `Rect` - Canvas bounds.
///
/// # Returns
///
/// - `Rect` - Actual displayed frame.
fn frame_bounds(buffer: &ImageBuffer, bounds: Rect) -> Rect {
    let w: f32 = buffer.get_width() as f32;
    let h: f32 = buffer.get_height() as f32;
    let scale: f32 = (bounds.get_width() / w).min(bounds.get_height() / h);
    Rect::new(
        bounds.get_x() + (bounds.get_width() - w * scale) * 0.5,
        bounds.get_y() + (bounds.get_height() - h * scale) * 0.5,
        w * scale,
        h * scale,
    )
}

/// Cover every touched source pixel, keeping exact image edges half-open.
///
/// # Arguments
///
/// - `f32` - First screen coordinate.
/// - `f32` - Second screen coordinate.
/// - `f32` - Displayed frame origin.
/// - `f32` - Displayed frame extent.
/// - `u32` - Frame extent in source pixels.
///
/// # Returns
///
/// - `(u32, u32)` - First source pixel and number of covered pixels.
fn pixel_span(a: f32, b: f32, origin: f32, extent: f32, pixels: u32) -> (u32, u32) {
    if a == b || !a.is_finite() || !b.is_finite() {
        return (0, 0);
    }
    let scale: f64 = f64::from(pixels) / f64::from(extent);
    // Screen-space roundoff grows in source pixels when the preview is scaled down.
    let tolerance: f64 =
        (f64::from(f32::EPSILON) * f64::from(origin.abs() + extent) * scale * 2.0).min(0.125);
    let [lower, upper]: [f64; 2] = [a.min(b), a.max(b)].map(|coordinate: f32| {
        let value: f64 =
            ((f64::from(coordinate) - f64::from(origin)) * scale).clamp(0.0, f64::from(pixels));
        let nearest: f64 = value.round();
        if (value - nearest).abs() <= tolerance {
            nearest
        } else {
            value
        }
    });
    let first: u32 = lower.floor() as u32;
    let stop: u32 = upper.ceil() as u32;
    (first, stop.saturating_sub(first))
}

/// Map a bounded drag to pixel edges at full resolution, independent of preview scale.
///
/// # Arguments
///
/// - `Desk` - Window containing the clip.
/// - `Rect` - Canvas bounds.
/// - `&Event` - Retained canvas input.
pub(crate) fn gesture(d: Desk, bounds: Rect, event: &Event) {
    let c: Cut = d.cut;
    let Some((view, w, h)) = c.region.get_untracked() else {
        return;
    };
    let Some(buffer) = c.preview.get_untracked() else {
        return;
    };
    let rect: Rect = frame_bounds(&buffer, bounds);
    if d.busy.get_untracked() || rect.get_width() <= 0.0 || rect.get_height() <= 0.0 {
        c.drag.set(None);
        return;
    }
    let left: f32 = rect.get_x();
    let top: f32 = rect.get_y();
    let right: f32 = left + rect.get_width();
    let bottom: f32 = top + rect.get_height();
    match event.get_kind() {
        EventKind::PointerDown(p) => {
            let inside: bool =
                (left..=right).contains(&p.get_x()) && (top..=bottom).contains(&p.get_y());
            c.drag.set(inside.then_some((*p, *p)));
        }
        EventKind::PointerMove(p) | EventKind::PointerUp(p) => {
            let Some((a, _)) = c.drag.get_untracked() else {
                return;
            };
            let b: Point = Point::new(p.get_x().clamp(left, right), p.get_y().clamp(top, bottom));
            if matches!(event.get_kind(), EventKind::PointerMove(_)) {
                c.drag.set(Some((a, b)));
                return;
            }
            c.drag.set(None);
            if view == View::Destination {
                if let Some(mut keys) = c.motion.get_untracked()
                    && let Ok(time) = checked_timing(c)
                    && time.head > keys.points[0].time
                {
                    let area: movie::PixelRect = placed_mask(keys.area, (w, h), rect, b);
                    let point: movie::MaskPoint = movie::MaskPoint {
                        time: time.head,
                        x: area.x,
                        y: area.y,
                    };
                    match keys.locate(time.head) {
                        Ok(index) => keys.points[index] = point,
                        Err(index) if keys.points.len() < movie::MAX_MASK_KEYS => {
                            keys.points.insert(index, point)
                        }
                        Err(_) => {
                            d.message(KEY_LIMIT);
                            return;
                        }
                    }
                    c.motion.set(Some(keys));
                    preview(d, View::Processed);
                }
                return;
            }
            let (x, width): (u32, u32) =
                pixel_span(a.get_x(), b.get_x(), left, rect.get_width(), w);
            let (y, height): (u32, u32) =
                pixel_span(a.get_y(), b.get_y(), top, rect.get_height(), h);
            if width == 0 || height == 0 {
                return;
            }
            // A committed drag replaces the old mask even if its bounds are identical.
            c.motion.set(None);
            reset_mask_style(c);
            let value: String = movie::PixelRect {
                x,
                y,
                width,
                height,
            }
            .coordinates();
            if view == View::Crop {
                c.crop.set(value);
                c.mask.set(String::new());
            } else {
                c.mask.set(value);
            }
            preview(d, View::Processed);
        }
        EventKind::PointerCancel | EventKind::PointerLeave => {
            c.drag.set(None);
        }
        EventKind::KeyDown(KeyCode::Escape, _) => preview(d, View::Processed),
        _ => {}
    }
}

/// Request the first available video frame without relying on a one-second clip.
///
/// # Arguments
///
/// - `&str` - Selected local file path.
///
/// # Returns
///
/// - `Vec<String>` - Initial preview parameters.
fn first_frame(source: &str) -> Vec<String> {
    vec![
        movie::COMMAND.into(),
        String::new(),
        source.into(),
        0.to_string(),
        movie::TO_EOF.into(),
        movie::ORIGINAL.token.into(),
        movie::OMIT.into(),
        movie::OMIT.into(),
    ]
}

/// Enter a probed clip with the whole available time range selected.
///
/// # Arguments
///
/// - `Desk` - Active editing window.
/// - `String` - Local source path.
/// - `movie::Probe` - Measured source properties.
/// - `ImageBuffer` - First decoded frame.
fn activate(d: Desk, source: String, info: movie::Probe, image: ImageBuffer) {
    let c: Cut = d.cut;
    invalidate(c);
    c.motion.set(None);
    c.source.set(source.clone());
    c.project.set(String::new());
    full_range(c, info.duration);
    c.effect.set(movie::ORIGINAL);
    c.strength.set(movie::FULL_STRENGTH.to_string());
    c.levels.set(Vec::new());
    reset_mask_style(c);
    c.crop.set(String::new());
    c.mask.set(String::new());
    install_audio(c, movie::ORIGINAL_AUDIO);
    c.source_info.set(Some((source, info)));
    d.tab.set_if_changed(FILE_TAB);
    d.library.set_if_changed(PAGE);
    c.preview.set(Some(image));
    d.message(CLIP_READY);
}

/// Expose measured clip metadata only while its path still matches.
///
/// # Arguments
///
/// - `Cut` - Current media controls.
///
/// # Returns
///
/// - `Option<String>` - Source geometry, length, rate and audio presence.
pub(crate) fn source_summary(c: Cut) -> Option<String> {
    let info: movie::Probe = measured(c)?;
    let duration: String = info
        .duration
        .map_or_else(|| UNKNOWN.into(), |seconds: f64| format!("{seconds:.3} s"));
    let rate: String = info.fps.map_or_else(
        || UNKNOWN.into(),
        |fps: f64| {
            let value: f64 = (fps * 1000.0).round() / 1000.0;
            format!("{value} fps")
        },
    );
    let audio: &str = if info.has_audio { WITH_AUDIO } else { SILENT };
    Some(format!(
        "{} × {} · {duration} · {rate} · {audio}",
        info.width, info.height
    ))
}

/// Resolve a stored timestamp onto the same frame grid used by stepping and scrubbing.
///
/// # Arguments
///
/// - `&clip::Plan` - Restored timing and source settings.
/// - `movie::Probe` - Measured video clock and duration.
///
/// # Returns
///
/// - `Result<f32, String>` - Normalized playhead, or a range diagnostic.
fn project_position(plan: &clip::Plan, info: movie::Probe) -> Result<f32, String> {
    movie::validate_time(plan.head, plan.end.unwrap_or(plan.head), &info)?;
    plan.audio.validate(plan.start, plan.end, Some(&info))?;
    let Some(limit) = plan.end.or(info.duration) else {
        return Ok(0.0);
    };
    let Some(fps) = info.fps else {
        return Ok(
            ((plan.head - plan.start) / (limit - plan.start - 0.001).max(f64::EPSILON))
                .clamp(0.0, 1.0) as f32,
        );
    };
    let (first, steps): (f64, f64) = frame_span(plan.start, limit, fps, info.duration);
    let offset: f64 = first_index(plan.head, fps) - first;
    let position: f32 = (offset / steps.max(1.0)) as f32;
    if offset > steps || (f64::from(position) * steps).round() != offset {
        return Err(FRAME_RANGE.into());
    }
    Ok(position)
}

/// Install a decoded project without publishing a partially restored frame.
///
/// # Arguments
///
/// - `Desk` - Target editor.
/// - `String` - Editable project name.
/// - `clip::Plan` - Checked edit settings.
/// - `movie::Probe` - Matched source metadata.
/// - `f32` - Playhead position.
/// - `ImageBuffer` - Processed frame at the saved playhead.
fn restore(
    d: Desk,
    name: String,
    plan: clip::Plan,
    info: movie::Probe,
    position: f32,
    image: ImageBuffer,
) {
    let c: Cut = d.cut;
    let field: fn(String) -> String = |value: String| {
        if value == movie::OMIT {
            String::new()
        } else {
            value
        }
    };
    invalidate(c);
    ReactiveRuntime::batch(|| {
        c.source.set(plan.source.clone());
        c.source_info.set(Some((plan.source, info)));
        c.project.set(name);
        c.start.set(plan.start.to_string());
        c.end.set(
            plan.end
                .map_or_else(|| CLIP_END.into(), |t: f64| t.to_string()),
        );
        c.position.set(position);
        c.crop.set(field(plan.crop));
        c.mask.set(
            plan.mask
                .as_ref()
                .map_or_else(String::new, |m: &movie::EffectMask| m.area.coordinates()),
        );
        c.effect.set(plan.effect.get_preset());

        install_audio(c, plan.audio);
        d.tab.set_if_changed(FILE_TAB);
        d.library.set_if_changed(PAGE);
    });
    let absolute_head: Option<f64> = if plan.end.or(info.duration).is_none() {
        Some(info.fps.map_or(plan.head, |fps: f64| {
            frame_time(first_index(plan.head, fps), fps)
        }))
    } else {
        None
    };
    match plan.effect.intensity {
        movie::Intensity::Fixed(percent) => {
            c.strength.set(percent.to_string());
            c.levels.set(Vec::new());
        }
        movie::Intensity::Track(keys) => {
            c.strength.set(movie::FULL_STRENGTH.to_string());
            c.levels.set(keys);
        }
    }
    c.open_head.set(absolute_head);
    c.outside.set(
        plan.mask
            .as_ref()
            .is_some_and(movie::EffectMask::get_outside),
    );
    c.feather.set(
        plan.mask
            .as_ref()
            .map_or(0, |m: &movie::EffectMask| m.feather)
            .to_string(),
    );
    c.motion.set(
        plan.mask
            .filter(|m: &movie::EffectMask| !m.points.is_empty()),
    );
    c.preview.set(Some(image));
    d.message(PROJECT_READY);
}

/// Start on a local clip, using its first frame as the editable photo document.
///
/// # Arguments
///
/// - `u32` - Viewport width.
/// - `u32` - Viewport height.
/// - `bool` - Whether to render offscreen.
/// - `&Path` - Local clip.
///
/// # Returns
///
/// - `Result<Studio, String>` - Mounted editor or a diagnostic.
pub(crate) fn open_clip(
    width: u32,
    height: u32,
    headless: bool,
    path: &Path,
) -> Result<Studio, String> {
    if suffix(path) == clip::EXTENSION {
        let name: String = path
            .file_name()
            .and_then(OsStr::to_str)
            .ok_or(BAD_PATH)?
            .into();
        let plan: clip::Plan = clip::load(path)?;
        let (frame, info): (Rgba32FImage, movie::Probe) =
            decode_frame(clip::arguments(&plan, true))?;
        let position: f32 = project_position(&plan, info)?;
        let studio: Studio =
            Darkroom::session_with_document(width, height, headless, Document::new(frame)?)?;
        let d: Desk = studio.get_desk();
        let image: ImageBuffer = d.shot.try_get_untracked().ok_or(ABORT)?.buffer.clone();
        restore(d, name, plan, info, position, image);
        return Ok(studio);
    }
    let source: &str = path.to_str().ok_or(BAD_PATH)?;
    let (frame, info): (Rgba32FImage, movie::Probe) = decode_frame(first_frame(source))?;
    let studio: Studio =
        Darkroom::session_with_document(width, height, headless, Document::new(frame)?)?;
    let d: Desk = studio.get_desk();
    activate(
        d,
        source.into(),
        info,
        d.shot.try_get_untracked().ok_or(ABORT)?.buffer.clone(),
    );
    Ok(studio)
}

/// Use metadata only from the currently selected source.
///
/// # Arguments
///
/// - `Cut` - Active clip settings.
///
/// # Returns
///
/// - `Option<movie::Probe>` - Measurements for this path, if available.
fn measured(c: Cut) -> Option<movie::Probe> {
    let (path, info): (String, movie::Probe) = c.source_info.get()?;
    (path == c.source.get()).then_some(info)
}

/// Apply one playhead mark without touching photo or spatial-edit state.
///
/// # Arguments
///
/// - `Desk` - Current session.
/// - `Mark` - Requested boundary operation.
fn mark(d: Desk, operation: Mark) {
    if d.busy.get_untracked() {
        d.message(WAIT_MSG);
        return;
    }
    let c: Cut = d.cut;
    if c.source.get_untracked().is_empty() {
        d.message(CHOOSE_FIRST);
        return;
    }
    let Some(info) = measured(c) else {
        d.message(if operation == Mark::Full {
            NEED_DURATION
        } else {
            NEED_RATE
        });
        return;
    };
    let refresh = move || {
        if c.effect.get_untracked() == movie::TEMPORAL {
            preview_at(d, FrameRequest::Effect);
        } else {
            d.message(MARKED);
        }
    };
    if operation == Mark::Full {
        full_range(c, info.duration);
        refresh();
        return;
    }
    let Some(fps) = info.fps else {
        d.message(NEED_RATE);
        return;
    };
    let Timing { start, end, head } = match checked_timing(c) {
        Ok(value) => value,
        Err(error) => {
            d.message(&error);
            return;
        }
    };
    let next_end: f64 = (head + fps.recip())
        .min(end.unwrap_or(f64::INFINITY))
        .min(info.duration.unwrap_or(f64::INFINITY));
    if !next_end.is_finite() || next_end <= head || next_end <= start {
        d.message(FRAME_RANGE);
        return;
    }
    // Publish the boundary and its relative playhead position as one visible edit.
    ReactiveRuntime::batch(|| {
        if operation == Mark::In {
            c.start.set(head.to_string());
            c.position.set(0.0);
        } else {
            c.end.set(next_end.to_string());
            c.position.set(1.0);
        }
        c.open_head.set(None);
    });
    refresh();
}

/// Show the absolute zero-based playhead and the inclusive range of legal targets.
///
/// # Arguments
///
/// - `Cut` - Current clip controls.
///
/// # Returns
///
/// - `Option<String>` - Frame readout when timing and nominal rate are available.
fn frame_readout(c: Cut) -> Option<String> {
    let info: movie::Probe = measured(c)?;
    let fps: f64 = info.fps?;
    let Timing { start, end, head } = checked_timing(c).ok()?;
    let frame: f64 = (head * fps).round();
    let range: String = if let Some(limit) = end {
        let (first, steps): (f64, f64) = frame_span(start, limit, fps, info.duration);
        format!("{first:.0}–{:.0}", first + steps)
    } else {
        format!("{:.0}–{CLIP_END}", first_index(start, fps))
    };
    Some(format!("标称源帧 {frame:.0}    ·    可选 {range}"))
}

/// Seek by input frame number or step within the active interval.
///
/// # Arguments
///
/// - `Desk` - Window containing the clip.
/// - `Navigation` - Relative step or absolute source index.
fn navigate(d: Desk, movement: Navigation) {
    if d.busy.get_untracked() {
        d.message(WAIT_MSG);
        return;
    }
    let c: Cut = d.cut;
    let Some((fps, duration)) =
        measured(c).and_then(|info: movie::Probe| Some((info.fps?, info.duration)))
    else {
        d.message(if c.source.get_untracked().is_empty() {
            CHOOSE_FIRST
        } else {
            NEED_RATE
        });
        return;
    };
    let Timing { start, end, head } = match checked_timing(c) {
        Ok(value) => value,
        Err(error) => {
            d.message(&error);
            return;
        }
    };
    let (first, steps): (f64, f64) = end.map_or_else(
        || (first_index(start, fps), f64::INFINITY),
        |limit: f64| frame_span(start, limit, fps, duration),
    );
    let frame: f64 = match movement {
        Navigation::Step(delta) => {
            ((head * fps).round() + f64::from(delta)).clamp(first, first + steps)
        }
        Navigation::Frame(number) => f64::from(number),
    };
    if frame < first || frame > first + steps {
        d.message(OUTSIDE);
        return;
    }
    let position: Option<f32> = end.map(|_: f64| ((frame - first) / steps.max(1.0)) as f32);
    if position.is_some_and(|p: f32| first + (f64::from(p) * steps).round() != frame) {
        d.message(FRAME_RANGE);
        return;
    }
    preview_at(
        d,
        FrameRequest::Seek(FrameSeek {
            time: frame_time(frame, fps),
            position,
        }),
    );
}

/// Add a full-resolution processed frame to the current document in one undo step.
///
/// # Arguments
///
/// - `Desk` - Window whose photo receives the frame.
fn insert_frame(d: Desk) {
    let args: Vec<String> = match request(d.cut, true) {
        Ok(args) => args,
        Err(error) => {
            d.message(&error);
            return;
        }
    };
    let Some(shot) = d.shot.try_get_untracked() else {
        return;
    };
    let mode: ScreenMapping = d.screen_mapping();
    process(
        d,
        move || {
            let name: String = format!("视频帧 · {} s", args[3]);
            let (frame, _): (Rgba32FImage, movie::Probe) = decode_frame(args)?;
            let mut doc: Document = shot.doc.clone();
            if doc.active_image().dimensions() != frame.dimensions() {
                return Err(FRAME_SIZE.into());
            }
            doc.edit(Edit::Add(name, frame))?;
            Ok(compose_for(doc, mode))
        },
        move |next: Arc<Snapshot>| {
            d.accept(next, false);
            d.tab.set(2);
            d.message(FRAME_INSERTED);
        },
    );
}
