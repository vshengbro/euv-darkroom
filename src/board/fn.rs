use super::*;

/// Measure or apply a common channel translation on an undoable, selection-aware layer.
///
/// # Arguments
///
/// - `&mut Document` - Document whose active image supplies both color and reference.
/// - `Option<[f32; 4]>` - Corrective red X/Y and blue X/Y, or automatic detection.
///
/// # Returns
///
/// - `Result<([f32; 4], bool), String>` - Applied translations, whether pixels changed, or an error.
pub(crate) fn align_channels(
    doc: &mut Document,
    request: Option<[f32; 4]>,
) -> Result<([f32; 4], bool), String> {
    let offsets: [f32; 4] = match request {
        Some(values) => values,
        None => Astro::measure_rgb(doc.active_image())?,
    };
    if offsets == [0.0; 4] {
        return Ok((offsets, false));
    }
    let before: *const f32 = doc.active_image().as_raw().as_ptr();
    let image: Rgba32FImage = Astro::shift_rgb(doc.active_image(), offsets)?;
    doc.edit(Edit::Filter(image))?;
    Ok((offsets, doc.active_image().as_raw().as_ptr() != before))
}

/// Decode the embedded landscape for the first launch.
///
/// # Returns
///
/// - `Result<Document, String>`: Initial document.
pub(crate) fn sample() -> Result<Document, String> {
    let source: &[u8] = include_bytes!("../../assets/nocturne.jpg");
    let frame: Rgba32FImage = Formats::decode(source, DEMO_EXT)?.pop().ok_or(ABORT)?;
    Document::new(frame)
}

/// Render layers, selection feedback and histogram into one immutable snapshot.
///
/// # Arguments
///
/// - `Document` - Committed document.
///
/// # Returns
///
/// - `Arc<Snapshot>`: Display snapshot.
pub(crate) fn compose(doc: Document) -> Arc<Snapshot> {
    compose_for(doc, ScreenMapping::Detect)
}

/// Apply selection feedback after converting a display buffer to sRGB.
///
/// # Arguments
///
/// - `&Document` - Selection in original document coordinates.
/// - `&Rgba32FImage` - Linear or display-adjusted composite.
///
/// # Returns
///
/// - `ImageBuffer` - Bounded canvas image.
pub(crate) fn canvas_picture(doc: &Document, rendered: &Rgba32FImage) -> ImageBuffer {
    let (w, h): (u32, u32) = rendered.dimensions();
    let mut p: RgbaImage = Formats::preview(rendered, 4096);
    if let Some(selection) = doc.selection() {
        let (pw, ph): (u32, u32) = p.dimensions();
        for (x, y, rgba) in p.enumerate_pixels_mut() {
            let index: usize = (y as u64 * h as u64 / ph as u64 * w as u64
                + x as u64 * w as u64 / pw as u64) as usize;
            let fade: f32 = 0.52 + selection[index] * 0.48;
            for v in &mut rgba.0[..3] {
                *v = (*v as f32 * fade) as u8;
            }
        }
    }
    ImageBuffer::new(p.width(), p.height(), p.into_raw())
}

/// Apply a screen mapping to a disposable render, never to document storage.
///
/// # Arguments
///
/// - `&mut Rgba32FImage` - Owned render scratch space.
/// - `ScreenMapping` - Current session preference.
///
/// # Returns
///
/// - `bool` - Whether to show a mapped image instead of the linear view.
pub(crate) fn map_screen(rendered: &mut Rgba32FImage, mode: ScreenMapping) -> bool {
    match mode {
        ScreenMapping::Linear => false,
        ScreenMapping::Detect => Develop::stretch_display(rendered, true),
        ScreenMapping::Stretch => Develop::stretch_display(rendered, false),
    }
}

/// Reuse the linear composite for the optional display preview after measuring it.
///
/// # Arguments
///
/// - `Document` - Committed state.
/// - `ScreenMapping` - Display setting, independent of undo history.
///
/// # Returns
///
/// - `Arc<Snapshot>` - The linear histogram, preview buffers and original document.
pub(crate) fn compose_for(doc: Document, mode: ScreenMapping) -> Arc<Snapshot> {
    let mut rendered: Rgba32FImage = doc.render();
    let (w, h): (u32, u32) = rendered.dimensions();
    let hist: [[u32; 256]; 3] = Develop::histogram(&rendered);
    let buffer: ImageBuffer = canvas_picture(&doc, &rendered);
    let mapped: Option<ImageBuffer> =
        map_screen(&mut rendered, mode).then(|| canvas_picture(&doc, &rendered));
    let description: String = format!(
        "{w} × {h}    /    {} 层    /    RGB 32f",
        doc.layers().len()
    );
    Arc::new(Snapshot {
        doc,
        buffer,
        mapped,
        hist,
        description,
    })
}

/// Validate requested canvas dimensions before allocation.
///
/// # Arguments
///
/// - `&str` - Width input.
/// - `&str` - Height input.
///
/// # Returns
///
/// - `Result<(u32, u32), String>`: Pixel width and height.
pub(crate) fn dimensions(width: &str, height: &str) -> Result<(u32, u32), String> {
    let w: u32 = width.trim().parse().map_err(|_: ParseIntError| BAD_DIMS)?;
    let h: u32 = height.trim().parse().map_err(|_: ParseIntError| BAD_DIMS)?;
    if !(1..=65536).contains(&w)
        || !(1..=65536).contains(&h)
        || u64::from(w) * u64::from(h) > 64_000_000
    {
        return Err(BAD_DIMS.into());
    }
    Ok((w, h))
}

/// Submit a media job and reserve the editor until its completion.
///
/// # Arguments
///
/// - `Desk` - Editor signals.
/// - `F` - Worker calculation.
/// - `C` - UI completion handler.
pub(crate) fn process<T, F, C>(desk: Desk, work: F, success: C)
where
    T: Send + 'static,
    F: FnOnce() -> Result<T, String> + Send + 'static,
    C: FnOnce(T) + 'static,
{
    if desk.busy.get_untracked() {
        desk.message(WAIT_MSG);
        return;
    }
    let _: bool = desk.replace_guard.set_if_changed(None);
    desk.busy.set(true);
    desk.message(WORK);
    let (sender, receiver): Channel<T> = mpsc::sync_channel(1);
    ResourceIsolationPool::global().submit(ResourcePriority::Media, move || {
        drop(sender.send(work()));
    });
    collect_job(Context::current(), desk, receiver, success);
}

/// Drain a worker result without blocking the event loop.
///
/// # Arguments
///
/// - `Context` - Scheduling context.
/// - `Desk` - Editor signals.
/// - `Receiver<Result<T, String>>` - Pending response.
/// - `C` - UI completion handler.
fn collect_job<T, C>(ctx: Context, desk: Desk, receiver: Receiver<Result<T, String>>, success: C)
where
    T: 'static,
    C: FnOnce(T) + 'static,
{
    let mut success: Option<C> = Some(success);
    let poll = move || -> bool {
        match receiver.try_recv() {
            Ok(Ok(value)) => {
                desk.busy.set(false);
                desk.message(DONE);
                if let Some(success) = success.take() {
                    success(value);
                }
                false
            }
            Ok(Err(error)) => {
                desk.busy.set(false);
                desk.message(&error);
                false
            }
            Err(TryRecvError::Disconnected) => {
                desk.busy.set(false);
                desk.message(ABORT);
                false
            }
            Err(TryRecvError::Empty) => true,
        }
    };
    desk.pending_job.update(|job: &mut PendingJob| {
        job.poll = Some(Box::new(poll));
        job.context = Some(ctx.clone());
        true
    });
    schedule_job(ctx, desk);
}
/// Schedule one poll while retaining its receiver across host timeout cancellation.
///
/// # Arguments
///
/// - `Context` - Scheduling context.
/// - `Desk` - Editor signals owning the pending job.
pub(crate) fn schedule_job(ctx: Context, desk: Desk) {
    let has_poll: bool = desk
        .pending_job
        .with_ref(|job: &PendingJob| job.poll.is_some());
    if !has_poll {
        return;
    }
    desk.pending_job.update(|job: &mut PendingJob| {
        if let Some(timer) = job.timer.take() {
            ctx.cancel_timeout(timer);
        }
        true
    });
    let next: Context = ctx.clone();
    let timer: u64 = ctx.schedule_timeout(15, move || {
        desk.pending_job.update(|job: &mut PendingJob| {
            job.timer = None;
            true
        });
        let mut poll: Option<Box<dyn FnMut() -> bool>> = None;
        desk.pending_job.update(|job: &mut PendingJob| {
            poll = job.poll.take();
            true
        });
        let Some(mut poll) = poll else {
            return;
        };
        if poll() {
            desk.pending_job.update(|job: &mut PendingJob| {
                job.poll = Some(poll);
                true
            });
            schedule_job(next, desk);
        }
    });
    desk.pending_job.update(|job: &mut PendingJob| {
        job.timer = Some(timer);
        true
    });
}
/// Build an editable point-source selection from an active linear layer.
///
/// # Arguments
///
/// - `&mut Document` - Working document whose layers remain untouched.
/// - `[f32; 3]` - Detection threshold, solid radius, and external feather width.
/// - `StarScope` - Select sources or sky, optionally restricted to an existing selection.
///
/// # Returns
///
/// - `Result<usize, String>` - Number of candidates across the full layer, or a validation error.
pub(crate) fn stellar_selection(
    doc: &mut Document,
    settings: [f32; 3],
    mode: StarScope,
) -> Result<usize, String> {
    let restrict: bool = matches!(mode, StarScope::Intersect | StarScope::Exclude);
    let previous: Option<&[f32]> = doc.selection();
    if restrict && previous.is_none() {
        return Err(STELLAR_NEEDS_SELECTION.into());
    }
    let [sigma, radius, feather]: [f32; 3] = settings;
    let image: &Rgba32FImage = doc.active_image();
    let (mut plane, detected): (Vec<f32>, usize) = Astro::star_mask(image, sigma, radius, feather)?;
    if detected == 0 {
        return Err(NO_STELLAR_PEAKS.into());
    }
    if matches!(mode, StarScope::Protect | StarScope::Exclude) {
        for (weight, color) in plane.iter_mut().zip(image.pixels()) {
            *weight = if color[3] > 0.0 { 1.0 - *weight } else { 0.0 };
        }
    }
    let supported: bool = if let Some(current) = previous.filter(|_| restrict) {
        plane
            .iter()
            .zip(current)
            .any(|(a, b): (&f32, &f32)| *a * *b > 0.0)
    } else {
        plane.iter().any(|v: &f32| *v > 0.0)
    };
    if !supported {
        return Err(STELLAR_EMPTY.into());
    }
    doc.edit(Edit::Coverage(plane, restrict))?;
    Ok(detected)
}
