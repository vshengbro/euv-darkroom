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
    let mut p: RgbaImage = Formats::preview(rendered, 4096);
    doc.shade_selection(&mut p);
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
    compose_result(doc, mode, None)
}

/// Bind optional frame diagnostics to exactly the snapshot produced by the worker.
///
/// # Arguments
///
/// - `Document` - Committed document.
/// - `ScreenMapping` - Display mapping to apply.
/// - `Option<StackReport>` - Measurements from the same edit, if it was a stack.
///
/// # Returns
///
/// - `Arc<Snapshot>` - Preview and session-only measurements.
pub(crate) fn compose_result(
    doc: Document,
    mode: ScreenMapping,
    stack: Option<StackReport>,
) -> Arc<Snapshot> {
    let rendered: Rgba32FImage = doc.render();
    compose_pixels(doc, mode, stack, rendered)
}

/// Pre-rasterize Marching Ants contour and Rubylith Quick Mask textures for an active selection.
///
/// # Arguments
///
/// - `&Document` - Committed document holding an optional selection alpha plane.
/// - `u32` - Preview texture width.
/// - `u32` - Preview texture height.
///
/// # Returns
///
/// - `(Option<ImageBuffer>, Option<ImageBuffer>)`: Marching ants and Rubylith RGBA8 overlays.
fn selection_overlays(
    doc: &Document,
    pw: u32,
    ph: u32,
) -> (Option<ImageBuffer>, Option<ImageBuffer>) {
    let Some(sel) = doc.selection() else {
        return (None, None);
    };
    let (dw, dh): (u32, u32) = doc.active_image().dimensions();
    if dw == 0 || dh == 0 || pw == 0 || ph == 0 {
        return (None, None);
    }
    let rw: u32 = pw.min(1024);
    let rh: u32 = ph.min(1024);
    let mut ants: Vec<u8> = vec![0u8; (rw * rh * 4) as usize];
    let mut ruby: Vec<u8> = vec![0u8; (rw * rh * 4) as usize];
    let sample_sel: &dyn Fn(u32, u32) -> f32 = &|x: u32, y: u32| -> f32 {
        let sx: usize = ((x as u64 * dw as u64) / rw as u64).min(dw as u64 - 1) as usize;
        let sy: usize = ((y as u64 * dh as u64) / rh as u64).min(dh as u64 - 1) as usize;
        sel.get(sy * dw as usize + sx).copied().unwrap_or(0.0)
    };
    for y in 0..rh {
        for x in 0..rw {
            let v: f32 = sample_sel(x, y);
            let idx: usize = ((y * rw + x) * 4) as usize;
            let unmasked: f32 = (1.0 - v).clamp(0.0, 1.0);
            if unmasked > 0.01 {
                ruby[idx] = 224;
                ruby[idx + 1] = 28;
                ruby[idx + 2] = 44;
                ruby[idx + 3] = (unmasked * 136.0) as u8;
            }
            let inside: bool = v >= 0.5;
            let edge: bool = (x > 0 && (sample_sel(x - 1, y) >= 0.5) != inside)
                || (x + 1 < rw && (sample_sel(x + 1, y) >= 0.5) != inside)
                || (y > 0 && (sample_sel(x, y - 1) >= 0.5) != inside)
                || (y + 1 < rh && (sample_sel(x, y + 1) >= 0.5) != inside)
                || (inside && (x == 0 || y == 0 || x + 1 == rw || y + 1 == rh));
            if edge {
                let dash: bool = ((x + y) / 4).is_multiple_of(2);
                let tone: u8 = if dash { 250 } else { 18 };
                ants[idx] = tone;
                ants[idx + 1] = tone;
                ants[idx + 2] = tone;
                ants[idx + 3] = 240;
            }
        }
    }
    (
        Some(ImageBuffer::new(rw, rh, ants)),
        Some(ImageBuffer::new(rw, rh, ruby)),
    )
}

/// Build the preview and measurements from one untouched composite. A selection
/// changes the overlay, but never the source samples used for measurement.
///
/// # Arguments
///
/// - `Document` - Committed layers and selection.
/// - `ScreenMapping` - Display-only transform.
/// - `Option<StackReport>` - Optional integration report.
/// - `Rgba32FImage` - Linear composite of these layers.
///
/// # Returns
///
/// - `Arc<Snapshot>` - Matched display and linear statistics.
pub(crate) fn compose_pixels(
    doc: Document,
    mode: ScreenMapping,
    stack: Option<StackReport>,
    mut rendered: Rgba32FImage,
) -> Arc<Snapshot> {
    #[cfg(not(target_arch = "wasm32"))]
    let started: Instant = Instant::now();
    let (w, h): (u32, u32) = rendered.dimensions();
    let (hist, range): ([[u32; 256]; 3], Option<LinearRange>) =
        match Develop::visible_levels(&rendered, doc.selection()) {
            Ok((bins, data)) => (bins, Some(data)),
            Err(_) => (Develop::visible_histogram(&rendered), None),
        };
    let hist_texture: ImageBuffer = scopes_ui::rasterize_histogram_texture(&hist);
    let buffer: ImageBuffer = canvas_picture(&doc, &rendered);
    let (ants_texture, rubylith_texture): (Option<ImageBuffer>, Option<ImageBuffer>) =
        selection_overlays(&doc, buffer.get_width(), buffer.get_height());
    let mapped: Option<ImageBuffer> =
        map_screen(&mut rendered, mode).then(|| canvas_picture(&doc, &rendered));
    let description: String = format!(
        "{w} × {h}    /    {} 层    /    RGB 32f",
        doc.layers().len()
    );
    #[cfg(not(target_arch = "wasm32"))]
    let render_ms: f32 = started.elapsed().as_secs_f32() * 1000.0;
    #[cfg(target_arch = "wasm32")]
    let render_ms: f32 = 0.0;
    Arc::new(Snapshot {
        doc,
        buffer,
        mapped,
        hist,
        hist_texture,
        ants_texture,
        rubylith_texture,
        render_ms,
        range,
        description,
        stack,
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
    let cancel: Arc<AtomicBool> = Arc::new(AtomicBool::new(false));
    let cancel_check: Arc<AtomicBool> = cancel.clone();
    if submit_media(desk, work, move |result: Result<T, String>| {
        desk.busy.set(false);
        desk.extras.job_progress.set(None);
        desk.extras.job_cancel.set(None);
        if cancel_check.load(Ordering::Relaxed) {
            return;
        }
        match result {
            Ok(value) => {
                desk.message(DONE);
                success(value);
            }
            Err(error) => desk.message(&error),
        }
    }) {
        desk.extras.job_cancel.set(Some(cancel));
        desk.extras.job_progress.set(Some((
            i18n::t_untracked(desk, i18n::L_WORKING).to_owned(),
            0.45,
        )));
        desk.reserve_editor();
    }
}

/// Submit a heavy cancellable task with live progress display on native workers or chunked WASM scheduling.
///
/// # Arguments
///
/// - `Desk` - Active editor signals.
/// - `&str` - Progress banner caption.
/// - `F` - Background computation receiving a cooperative cancel flag.
/// - `C` - UI completion callback invoked only when not canceled.
pub(crate) fn run_cancellable_job<T, F, C>(desk: Desk, label: &str, work: F, success: C)
where
    T: Send + 'static,
    F: FnOnce(Arc<AtomicBool>) -> Result<T, String> + Send + 'static,
    C: FnOnce(T) + 'static,
{
    let cancel: Arc<AtomicBool> = Arc::new(AtomicBool::new(false));
    let work_cancel: Arc<AtomicBool> = cancel.clone();
    let done_cancel: Arc<AtomicBool> = cancel.clone();
    let caption: String = label.to_owned();
    if submit_media(
        desk,
        move || work(work_cancel),
        move |result: Result<T, String>| {
            desk.busy.set(false);
            desk.extras.job_progress.set(None);
            desk.extras.job_cancel.set(None);
            if done_cancel.load(Ordering::Relaxed) {
                desk.message(i18n::t_untracked(desk, i18n::L_CANCELED));
                return;
            }
            match result {
                Ok(value) => {
                    desk.message(DONE);
                    success(value);
                }
                Err(error) => desk.message(&error),
            }
        },
    ) {
        desk.extras.job_cancel.set(Some(cancel));
        desk.extras.job_progress.set(Some((caption, 0.35)));
        desk.reserve_editor();
    }
}

/// Cancel the active cancellable worker job, releasing the editor slot immediately.
///
/// # Arguments
///
/// - `Desk` - Active editor signals.
pub(crate) fn cancel_active_job(desk: Desk) {
    if let Some(flag) = desk.extras.job_cancel.get_untracked() {
        flag.store(true, Ordering::Relaxed);
    }
    let ctx: Option<Context> = desk
        .pending_job
        .with_ref(|job: &PendingJob| job.context.clone());
    desk.pending_job.update(|job: &mut PendingJob| {
        if let (Some(timer), Some(c)) = (job.timer.take(), ctx.as_ref()) {
            c.cancel_timeout(timer);
        }
        job.poll = None;
        job.next_proof = None;
        true
    });
    desk.extras.job_cancel.set(None);
    desk.extras.job_progress.set(None);
    desk.busy.set(false);
    let canceled_txt: &str = i18n::t_untracked(desk, i18n::L_CANCELED);
    desk.message(canceled_txt);
    show_toast(desk, canceled_txt, EuvTone::Warning);
}

/// Schedule a non-blocking background computation with epoch superseding without locking `desk.busy`.
///
/// # Arguments
///
/// - `Signal<u64>` - Generation counter used to discard superseded completions.
/// - `F` - Background calculation closure.
/// - `C` - UI completion handler for the latest generation.
/// - `E` - Error handler.
pub(crate) fn run_background_task<T, F, C, E>(epoch_sig: Signal<u64>, work: F, apply: C, on_err: E)
where
    T: Send + 'static,
    F: FnOnce() -> Result<T, String> + Send + 'static,
    C: FnOnce(T) + 'static,
    E: FnOnce(String) + 'static,
{
    let generation: u64 = epoch_sig.get_untracked().wrapping_add(1);
    let _: bool = epoch_sig.set(generation);
    let ctx: Context = Context::current();
    #[cfg(target_arch = "wasm32")]
    {
        let _: u64 = ctx.schedule_timeout(0, move || {
            if epoch_sig.get_untracked() != generation {
                return;
            }
            match work() {
                Ok(value) => apply(value),
                Err(err) => on_err(err),
            }
        });
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let (sender, receiver): Channel<T> = mpsc::sync_channel(1);
        ResourceIsolationPool::global().submit(ResourcePriority::Media, move || {
            drop(sender.send(work()));
        });
        let state: BgTaskState<T, C, E> = Rc::new(RefCell::new(Some((receiver, apply, on_err))));
        poll_background_task(ctx, epoch_sig, generation, state);
    }
}

#[cfg(not(target_arch = "wasm32"))]
/// Poll a non-blocking background task channel without holding any `RefCell` borrow across callbacks.
///
/// # Arguments
///
/// - `Context` - Scheduling context.
/// - `Signal<u64>` - Generation counter for superseding stale completions.
/// - `u64` - Expected generation token.
/// - `BgTaskState<T, C, E>` - Shared task state.
fn poll_background_task<T, C, E>(
    ctx: Context,
    epoch_sig: Signal<u64>,
    generation: u64,
    state: BgTaskState<T, C, E>,
) where
    T: Send + 'static,
    C: FnOnce(T) + 'static,
    E: FnOnce(String) + 'static,
{
    let next_ctx: Context = ctx.clone();
    let _: u64 = ctx.schedule_timeout(12, move || {
        if epoch_sig.get_untracked() != generation {
            if let Ok(mut guard) = state.try_borrow_mut() {
                *guard = None;
            }
            return;
        }
        let outcome: Option<Result<T, String>> = match state.try_borrow() {
            Ok(guard) => match guard.as_ref() {
                Some((rx, _, _)) => match rx.try_recv() {
                    Ok(res) => Some(res),
                    Err(TryRecvError::Disconnected) => Some(Err(ABORT.into())),
                    Err(TryRecvError::Empty) => None,
                },
                None => return,
            },
            Err(_) => return,
        };
        if let Some(res) = outcome {
            let taken: BgTaskSlot<T, C, E> = match state.try_borrow_mut() {
                Ok(mut guard) => guard.take(),
                Err(_) => None,
            };
            if let Some((_, apply, on_err)) = taken {
                match res {
                    Ok(val) => apply(val),
                    Err(err) => on_err(err),
                }
            }
        } else {
            poll_background_task(next_ctx, epoch_sig, generation, state);
        }
    });
}

/// An explicit edit, seek, save or export supersedes both the active proof's
/// receiver and its deferred successor. Never replace a reserved job.
///
/// # Arguments
///
/// - `Desk` - Editor signals.
/// - `F` - Isolated media calculation.
/// - `C` - Completion handler for the current request, including errors.
///
/// # Returns
///
/// - `bool` - Whether the request acquired the pending response slot.
pub(crate) fn submit_media<T, F, C>(desk: Desk, work: F, complete: C) -> bool
where
    T: Send + 'static,
    F: FnOnce() -> Result<T, String> + Send + 'static,
    C: FnOnce(Result<T, String>) + 'static,
{
    if desk.busy.get_untracked() {
        desk.message(WAIT_MSG);
        return false;
    }
    let ctx: Context = Context::current();
    let (sender, receiver): Channel<T> = mpsc::sync_channel(1);
    ResourceIsolationPool::global().submit(ResourcePriority::Media, move || {
        drop(sender.send(work()));
    });
    let mut complete: Option<C> = Some(complete);
    let poll = move || -> bool {
        let result: Result<T, String> = match receiver.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Disconnected) => Err(ABORT.into()),
            Err(TryRecvError::Empty) => return true,
        };
        if let Some(complete) = complete.take() {
            complete(result);
        }
        false
    };
    desk.pending_job.update(|job: &mut PendingJob| {
        job.poll = Some(Box::new(poll));
        job.next_proof = None;
        job.context = Some(ctx.clone());
        true
    });
    schedule_job(ctx, desk);
    true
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
