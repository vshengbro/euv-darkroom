use super::*;

/// Creates a default ready-to-edit 1280x720 24fps cross-platform [`VideoSession`] with a base backdrop clip.
///
/// # Returns
/// `VideoSession` - Initialized multi-track session.
pub(crate) fn initial_session() -> VideoSession {
    let proj: TimelineProject =
        TimelineProject::new(VS_DEFAULT_PROJECT_NAME.to_owned(), 640, 360, 24.0);
    let mut vs: VideoSession = VideoSession::new(proj);
    let clip: VideoClip = VideoClip::with_kind(
        0,
        VS_CLIP_SOLID_NAME.to_owned(),
        ClipKind::SolidColor {
            rgba: [0.06, 0.10, 0.18, 1.0],
        },
        0.0,
        0.0,
        4.0,
    );
    let _: Result<u64, String> = vs.add_video_clip(1, clip);
    vs.mark_saved();
    vs
}

/// Converts a linear [`Rgba32FImage`] into an sRGB8 [`ImageBuffer`] for canvas display.
///
/// # Arguments
/// - `&Rgba32FImage` - Linear rendered video frame.
///
/// # Returns
/// `ImageBuffer` - Ready-to-draw RGBA8 buffer.
pub(crate) fn rgba32f_to_buffer(frame: &Rgba32FImage) -> ImageBuffer {
    let (w, h): (u32, u32) = frame.dimensions();
    let mut bytes: Vec<u8> = vec![0; (w as usize) * (h as usize) * 4];
    let (src_px, _): (&[[f32; 4]], &[f32]) = frame.as_raw().as_chunks::<4>();
    let (dst_px, _): (&mut [[u8; 4]], &mut [u8]) = bytes.as_chunks_mut::<4>();
    src_px.par_iter().zip(dst_px.par_iter_mut()).for_each(
        |(src, dst): (&[f32; 4], &mut [u8; 4])| {
            let [r, g, b]: [u8; 3] = Develop::display_rgb([src[0], src[1], src[2]]);
            dst[0] = r;
            dst[1] = g;
            dst[2] = b;
            dst[3] = (src[3].clamp(0.0, 1.0) * 255.0).round() as u8;
        },
    );
    ImageBuffer::new(w, h, bytes)
}

/// Synchronously renders the initial video frame when opening a `.dvid` session at startup.
///
/// # Arguments
///
/// - `Desk` - Active editor signals.
pub(crate) fn refresh_video_frame_sync(d: Desk) {
    let mut vs: VideoSession = d.extras.video.get_untracked();
    let t: f64 = vs.get_project().get_playhead_sec();
    match vs.render_frame_at(t) {
        Ok(frame) => {
            let buf: ImageBuffer = rgba32f_to_buffer(&frame);
            d.extras.video.set(vs);
            d.extras.video_frame.set(Some(buf));
        }
        Err(err) => d.message(&err),
    }
}

/// Renders the current playhead frame asynchronously off the UI thread and updates linked scopes.
///
/// # Arguments
///
/// - `Desk` - Active editor signals.
pub(crate) fn refresh_video_frame(d: Desk) {
    let mut vs: VideoSession = d.extras.video.get_untracked();
    let t: f64 = vs.get_project().get_playhead_sec();
    run_background_task(
        d.extras.video_frame_epoch,
        move || {
            let frame: Rgba32FImage = vs.render_frame_at(t)?;
            let buf: ImageBuffer = rgba32f_to_buffer(&frame);
            Ok(buf)
        },
        move |buf: ImageBuffer| {
            d.extras.video_frame.set(Some(buf));
            if d.extras.auto_scopes.get_untracked()
                && (d.extras.scopes_dock.get_untracked()
                    || d.extras.workspace.get_untracked() == WorkspaceMode::Scopes)
            {
                scopes_ui::refresh_video_scopes(d);
            }
        },
        move |err: String| d.message(&err),
    );
}

/// Advances playback smoothly while `d.extras.video_playing` remains enabled.
///
/// # Arguments
///
/// - `Desk` - Active editor signals.
fn schedule_playback_tick(d: Desk) {
    let _: u64 = Context::current().schedule_timeout(VS_PLAYBACK_TICK_MS, move || {
        if !d.extras.video_playing.get_untracked()
            || d.extras.workspace.get_untracked() != WorkspaceMode::VideoStudio
        {
            d.extras.video_playing.set_if_changed(false);
            return;
        }
        let mut vs: VideoSession = d.extras.video.get_untracked();
        let fps: f64 = vs.get_project().get_fps().max(1.0);
        let dur: f64 = vs.get_project().duration_sec().max(1.0 / fps);
        let next_t: f64 = vs.get_project().get_playhead_sec() + 1.0 / fps;
        let wrapped: f64 = if next_t >= dur { 0.0 } else { next_t };
        vs.get_mut_project().set_playhead_sec(wrapped);
        d.extras.video.set(vs);
        refresh_video_frame(d);
        schedule_playback_tick(d);
    });
}

/// Toggles real-time multi-track video playback.
///
/// # Arguments
/// - `Desk` - Active editor signals.
pub(crate) fn toggle_play(d: Desk) {
    let next: bool = !d.extras.video_playing.get_untracked();
    d.extras.video_playing.set(next);
    if next {
        schedule_playback_tick(d);
    }
}

/// Draws the rendered multi-track video frame on the main viewport with zoom and pan.
///
/// # Arguments
/// - `Desk` - Active editor signals.
/// - `Rect` - Canvas bounds.
/// - `&mut DisplayList` - Output display list.
pub(crate) fn draw_video_canvas(d: Desk, bounds: Rect, list: &mut DisplayList) {
    if bounds.get_width() < 4.0 || bounds.get_height() < 4.0 {
        return;
    }
    let Some(buf) = d.extras.video_frame.get_untracked() else {
        return;
    };
    let (w, h): (f32, f32) = (
        buf.get_width().max(1) as f32,
        buf.get_height().max(1) as f32,
    );
    let scale: f32 =
        (bounds.get_width() / w).min(bounds.get_height() / h) * d.extras.video_zoom.get_untracked();
    let (px, py): (f32, f32) = d.extras.video_pan.get_untracked();
    let rect: Rect = Rect::new(
        bounds.get_x() + (bounds.get_width() - scale * w) * 0.5 + px,
        bounds.get_y() + (bounds.get_height() - scale * h) * 0.5 + py,
        scale * w,
        scale * h,
    );
    list.push(DrawCommand::PushClip(bounds));
    list.push(DrawCommand::Image {
        rect,
        buffer: buf,
        radius: CornerRadius::all(0.0),
        opacity: 1.0,
    });
    list.push(DrawCommand::PopClip);
}

/// Handles zoom and pan gestures on the Video Studio viewport.
///
/// # Arguments
/// - `Desk` - Active editor signals.
/// - `&Event` - Pointer or scroll event.
pub(crate) fn handle_video_viewport_event(d: Desk, event: &Event) {
    if let EventKind::Scroll(delta) = event.get_kind() {
        let old: f32 = d.extras.video_zoom.get_untracked();
        let next: f32 = (old * (-delta.get_y() * 0.008).clamp(-0.4, 0.4).exp()).clamp(0.25, 8.0);
        d.extras.video_zoom.set(next);
    }
}

/// Renders the multi-track timeline canvas + transport controls beneath the video canvas.
///
/// # Arguments
/// - `Desk` - Active editor signals.
///
/// # Returns
/// `NodeId` - Transport + clickable multi-track timeline strip.
pub(crate) fn video_timeline_bar(d: Desk) -> NodeId {
    let time_label: NodeId =
        Context::current().reactive_text(label_style(12.0, accent_fg(theme())), move || {
            let vs: VideoSession = d.extras.video.get();
            let p: &TimelineProject = vs.get_project();
            format!(
                "{:.2}s / {:.2}s  ·  {}×{} @{:.0}fps",
                p.get_playhead_sec(),
                p.duration_sec(),
                p.get_width(),
                p.get_height(),
                p.get_fps()
            )
        });
    Context::current().bind_style(time_label, move || {
        label_style(12.0, accent_fg(live_theme()))
    });
    let play_btn: NodeId = dynamic(move || {
        let playing: bool = d.extras.video_playing.get();
        vec![button(
            if playing { VS_PAUSE } else { VS_PLAY },
            true,
            move || toggle_play(d),
        )]
    });
    let strip_bounds: Rc<Cell<Rect>> = Rc::new(Cell::new(Rect::default()));
    let paint_bounds: Rc<Cell<Rect>> = strip_bounds.clone();
    let painter = move |b: Rect, list: &mut DisplayList| {
        paint_bounds.set(b);
        if b.get_width() < 4.0 || b.get_height() < 4.0 {
            return;
        }
        list.push(DrawCommand::PushClip(b));
        let vs: VideoSession = d.extras.video.get_untracked();
        let proj: &TimelineProject = vs.get_project();
        let dur: f64 = proj.duration_sec().max(1.0);
        let tracks: &[VideoTrack] = proj.get_video_tracks();
        let atracks: &[AudioTrack] = proj.get_audio_tracks();
        let total_lanes: usize = (tracks.len() + atracks.len()).max(1);
        let row_h: f32 = (b.get_height() / total_lanes as f32).clamp(10.0, 26.0);
        let selected: u64 = d.extras.video_clip.get_untracked();
        for (ti, track) in tracks.iter().enumerate() {
            let y: f32 = b.get_y() + ti as f32 * row_h + 2.0;
            let track_col: Color = if track.get_adjustment_track() {
                Color::rgba(192, 128, 255, 190)
            } else {
                Color::rgba(66, 152, 224, 190)
            };
            for clip in track.get_clips() {
                let x0: f32 =
                    b.get_x() + (clip.get_timeline_start_sec() / dur) as f32 * b.get_width();
                let x1: f32 = b.get_x() + (clip.timeline_end_sec() / dur) as f32 * b.get_width();
                let col: Color = if clip.get_id() == selected {
                    Color::rgba(118, 221, 205, 240)
                } else {
                    track_col
                };
                list.push(DrawCommand::FillRoundedRect {
                    rect: Rect::new(x0, y, (x1 - x0).max(4.0), (row_h - 4.0).max(5.0)),
                    color: col,
                    radius: CornerRadius::all(3.0),
                    border: Border::default(),
                });
            }
        }
        for (ai, atrack) in atracks.iter().enumerate() {
            let y: f32 = b.get_y() + (tracks.len() + ai) as f32 * row_h + 2.0;
            let col: Color = if atrack.get_muted() {
                Color::rgba(120, 120, 128, 120)
            } else {
                Color::rgba(232, 168, 72, 195)
            };
            for aclip in atrack.get_clips() {
                let clip_dur: f64 =
                    (aclip.get_source_out_sec() - aclip.get_source_in_sec()).max(0.05);
                let x0: f32 =
                    b.get_x() + (aclip.get_timeline_start_sec() / dur) as f32 * b.get_width();
                let x1: f32 = b.get_x()
                    + ((aclip.get_timeline_start_sec() + clip_dur) / dur) as f32 * b.get_width();
                list.push(DrawCommand::FillRoundedRect {
                    rect: Rect::new(x0, y, (x1 - x0).max(4.0), (row_h - 4.0).max(5.0)),
                    color: col,
                    radius: CornerRadius::all(3.0),
                    border: Border::default(),
                });
            }
        }
        let ph_x: f32 = b.get_x() + (proj.get_playhead_sec() / dur) as f32 * b.get_width();
        stroke(
            list,
            Point::new(ph_x, b.get_y()),
            Point::new(ph_x, b.get_y() + b.get_height()),
            Color::hex(0xff6b6b),
            2.0,
        );
        list.push(DrawCommand::PopClip);
    };
    let strip_style: Style = style! {
        Width::Size(Length::Percent(100.0))
        Height::Size(Length::Number(56.0))
        Paint::Background(Color::hex(0x101319))
        Layout::Overflow(Overflow::Hidden)
    };
    let strip: NodeId = Context::current().canvas(strip_style, painter);
    let dragging: Rc<Cell<bool>> = Rc::new(Cell::new(false));
    let scrub_bounds_down: Rc<Cell<Rect>> = strip_bounds.clone();
    let drag_down: Rc<Cell<bool>> = dragging.clone();
    Context::current().on_pointer_down(strip, move |event: &Event| {
        if let EventKind::PointerDown(p) = event.get_kind() {
            drag_down.set(true);
            scrub_timeline_at(d, scrub_bounds_down.get(), p.get_x(), p.get_y(), true);
        }
    });
    let scrub_bounds_move: Rc<Cell<Rect>> = strip_bounds;
    let drag_move: Rc<Cell<bool>> = dragging.clone();
    Context::current().on_pointer_move(strip, move |event: &Event| {
        if drag_move.get()
            && let EventKind::PointerMove(p) = event.get_kind()
        {
            scrub_timeline_at(d, scrub_bounds_move.get(), p.get_x(), p.get_y(), false);
        }
    });
    let drag_up: Rc<Cell<bool>> = dragging.clone();
    Context::current().on_pointer_up(strip, move |_: &Event| {
        drag_up.set(false);
    });
    Context::current().on_pointer_cancel(strip, move |_: &Event| {
        dragging.set(false);
    });
    canvas::watch(strip, move || {
        let _: VideoSession = d.extras.video.get();
        let _: u64 = d.extras.video_clip.get();
    });
    let vzoom_label: NodeId = Context::current()
        .reactive_text(label_style(12.0, readout_fg(theme())), move || {
            format!("{:.0}%", d.extras.video_zoom.get() * 100.0)
        });
    Context::current().bind_style(vzoom_label, move || {
        label_style(12.0, readout_fg(live_theme()))
    });
    stack_panel(vec![
        row(vec![
            play_btn,
            button(VS_PREV, false, move || step_playhead(d, -1.0)),
            button(VS_NEXT, false, move || step_playhead(d, 1.0)),
            button(VS_SPLIT, false, move || split_selected_clip(d)),
            button(UNDO, false, move || video_undo_redo(d, true)),
            button(REDO, false, move || video_undo_redo(d, false)),
            spacer(),
            button(ZOOM_OUT, false, move || {
                let next: f32 = (d.extras.video_zoom.get_untracked() * 0.8).clamp(0.25, 8.0);
                d.extras.video_zoom.set(next);
            }),
            vzoom_label,
            button(ZOOM_IN, false, move || {
                let next: f32 = (d.extras.video_zoom.get_untracked() * 1.25).clamp(0.25, 8.0);
                d.extras.video_zoom.set(next);
            }),
            button(FIT, false, move || {
                d.extras.video_zoom.set(1.0);
                d.extras.video_pan.set((0.0, 0.0));
            }),
            time_label,
        ]),
        strip,
    ])
}

/// Seeks the timeline playhead from a pointer position and optionally selects a clicked clip.
///
/// # Arguments
/// - `Desk` - Active editor signals.
/// - `Rect` - Timeline strip bounding box.
/// - `f32` - Pointer X coordinate.
/// - `f32` - Pointer Y coordinate.
/// - `bool` - When true, selects the video clip hit at `(px, py)`.
fn scrub_timeline_at(d: Desk, b: Rect, px: f32, py: f32, select_clip: bool) {
    if b.get_width() <= 1.0 {
        return;
    }
    let frac: f64 = ((px - b.get_x()) / b.get_width()).clamp(0.0, 1.0) as f64;
    let mut vs: VideoSession = d.extras.video.get_untracked();
    let dur: f64 = vs.get_project().duration_sec().max(1.0);
    let target_t: f64 = frac * dur;
    if select_clip {
        let vtracks: &[VideoTrack] = vs.get_project().get_video_tracks();
        let total_lanes: usize = (vtracks.len() + vs.get_project().get_audio_tracks().len()).max(1);
        let row_h: f32 = (b.get_height() / total_lanes as f32).clamp(10.0, 26.0);
        let lane_idx: usize = ((py - b.get_y()).max(0.0) / row_h) as usize;
        if let Some(track) = vtracks.get(lane_idx)
            && let Some(hit) = track.get_clips().iter().find(|c: &&VideoClip| {
                target_t >= c.get_timeline_start_sec() && target_t <= c.timeline_end_sec()
            })
        {
            d.extras.video_clip.set(hit.get_id());
        }
    }
    vs.get_mut_project().set_playhead_sec(target_t);
    d.extras.video.set(vs);
    refresh_video_frame(d);
}

/// Steps the video playhead forward or backward by `frames` frames and refreshes preview.
///
/// # Arguments
/// - `Desk` - Active editor signals.
/// - `f64` - Signed frame offset.
pub(crate) fn step_playhead(d: Desk, frames: f64) {
    let mut vs: VideoSession = d.extras.video.get_untracked();
    let fps: f64 = vs.get_project().get_fps().max(1.0);
    let dur: f64 = vs.get_project().duration_sec().max(1.0 / fps);
    let next: f64 = (vs.get_project().get_playhead_sec() + frames / fps).clamp(0.0, dur);
    vs.get_mut_project().set_playhead_sec(next);
    d.extras.video.set(vs);
    refresh_video_frame(d);
}

/// Runs undo or redo on the multi-track [`VideoSession`].
///
/// # Arguments
/// - `Desk` - Active editor signals.
/// - `bool` - True for undo, false for redo.
pub(crate) fn video_undo_redo(d: Desk, is_undo: bool) {
    let mut vs: VideoSession = d.extras.video.get_untracked();
    let res: Result<String, String> = if is_undo { vs.undo() } else { vs.redo() };
    match res {
        Ok(_) => {
            d.extras.video.set(vs);
            refresh_video_frame(d);
            d.message(DONE);
        }
        Err(err) => d.message(&err),
    }
}

/// Splits the active clip at the current timeline playhead.
///
/// # Arguments
/// - `Desk` - Active editor signals.
pub(crate) fn split_selected_clip(d: Desk) {
    let clip_id: u64 = resolve_selected_clip(d);
    if clip_id == 0 {
        d.message(VS_STATUS_NO_CLIP);
        return;
    }
    let mut vs: VideoSession = d.extras.video.get_untracked();
    let t: f64 = vs.get_project().get_playhead_sec();
    match vs.split_clip_at(clip_id, t) {
        Ok((_, right_id)) => {
            d.extras.video_clip.set(right_id);
            d.extras.video.set(vs);
            refresh_video_frame(d);
            d.message(DONE);
        }
        Err(err) => d.message(&err),
    }
}

/// Returns the selected clip ID or falls back to the first available clip in the project.
///
/// # Arguments
/// - `Desk` - Active editor signals.
///
/// # Returns
/// `u64` - Valid clip ID or `0` if the timeline has no clips.
fn resolve_selected_clip(d: Desk) -> u64 {
    let cur: u64 = d.extras.video_clip.get_untracked();
    let vs: VideoSession = d.extras.video.get_untracked();
    if cur != 0 && vs.find_clip(cur).is_some() {
        return cur;
    }
    vs.get_project()
        .get_video_tracks()
        .iter()
        .flat_map(|t: &VideoTrack| t.get_clips().iter())
        .next()
        .map_or(0, |c: &VideoClip| c.get_id())
}

/// Mutates the currently selected video clip and refreshes the rendered canvas preview.
///
/// # Arguments
/// - `Desk` - Active editor signals.
/// - `F` - Mutation closure applied to `&mut VideoClip`.
fn mutate_selected_clip<F>(d: Desk, op: F)
where
    F: FnOnce(&mut VideoClip),
{
    let clip_id: u64 = resolve_selected_clip(d);
    if clip_id == 0 {
        d.message(VS_STATUS_NO_CLIP);
        return;
    }
    let mut vs: VideoSession = d.extras.video.get_untracked();
    match vs.mutate_clip(clip_id, op) {
        Ok(()) => {
            d.extras.video_clip.set(clip_id);
            d.extras.video.set(vs);
            refresh_video_frame(d);
            d.message(VS_STATUS_READY);
        }
        Err(err) => d.message(&err),
    }
}

/// Sends the rendered frame at the current playhead directly into the Photo Studio as a layer.
///
/// # Arguments
/// - `Desk` - Active editor signals.
fn send_frame_to_photo(d: Desk) {
    let mut vs: VideoSession = d.extras.video.get_untracked();
    let t: f64 = vs.get_project().get_playhead_sec();
    run_cancellable_job(
        d,
        VS_TO_PHOTO,
        move |_cancel: Arc<AtomicBool>| {
            let frame: Rgba32FImage = vs.render_frame_at(t)?;
            let doc: Document = Document::new(frame)?;
            Ok(compose(doc))
        },
        move |snap: Arc<Snapshot>| {
            d.accept(snap, true);
            d.extras.workspace.set(WorkspaceMode::Photo);
            d.message(VS_STATUS_SENT_PHOTO);
            show_toast(d, VS_STATUS_SENT_PHOTO, EuvTone::Success);
        },
    );
}

/// Exports the active multi-track video session asynchronously with live progress and cancel support.
///
/// # Arguments
///
/// - `Desk` - Active editor signals.
/// - `VideoCodec` - Target export codec.
/// - `&str` - Suggested extension.
fn trigger_video_export(d: Desk, codec: VideoCodec, ext: &str) {
    #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
    #[cfg(not(target_env = "ohos"))]
    {
        let suggested: String = format!("DarkroomVideo.{ext}");
        let target: Option<PathBuf> = FileDialog::new()
            .set_title(VS_SAVE_TITLE_OUT)
            .set_file_name(&suggested)
            .save_file();
        if let Some(path) = target {
            let mut vs: VideoSession = d.extras.video.get_untracked();
            let mut opts: VideoExportOptions = VideoExportOptions::default();
            opts.set_codec(codec);
            let path_str: String = path.to_string_lossy().to_string();
            run_cancellable_job(
                d,
                VS_EXPORT_MP4,
                move |_cancel: Arc<AtomicBool>| VideoIo::export_to_file(&mut vs, &path_str, &opts),
                move |count: usize| {
                    let msg: String = format!("{VS_EXPORT_DONE} ({count} frames)");
                    d.message(&msg);
                    show_toast(d, &msg, EuvTone::Success);
                },
            );
        }
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    #[cfg(any(not(target_os = "linux"), target_env = "ohos"))]
    {
        let _: (VideoCodec, &str) = (codec, ext);
        let mut vs: VideoSession = d.extras.video.get_untracked();
        let opts: VideoExportOptions = VideoExportOptions::default();
        run_cancellable_job(
            d,
            VS_EXPORT_PNG,
            move |_cancel: Arc<AtomicBool>| {
                VideoIo::render_png_sequence(&mut vs, &opts)
                    .map(|frames: Vec<Vec<u8>>| frames.len())
            },
            move |count: usize| {
                let msg: String = format!("{VS_EXPORT_DONE} ({count} PNG frames)");
                d.message(&msg);
                show_toast(d, &msg, EuvTone::Success);
            },
        );
    }
}

/// Saves the active `.dvid` timeline JSON project via native dialog.
///
/// # Arguments
/// - `Desk` - Active editor signals.
pub(crate) fn save_dvid_project(d: Desk) {
    #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
    #[cfg(not(target_env = "ohos"))]
    {
        let target: Option<PathBuf> = FileDialog::new()
            .set_title(VS_SAVE_TITLE_DVID)
            .set_file_name(format!("Darkroom.{VS_EXT_DVID}"))
            .add_filter(VS_EXT_DVID, &[VS_EXT_DVID])
            .save_file();
        if let Some(path) = target {
            let mut vs: VideoSession = d.extras.video.get_untracked();
            match vs
                .get_project()
                .to_json()
                .and_then(|txt: String| write_data(&path, txt.as_bytes()))
            {
                Ok(()) => {
                    vs.mark_saved();
                    d.extras.video.set(vs);
                    d.message(SAVED);
                }
                Err(err) => d.message(&err),
            }
        }
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    #[cfg(any(not(target_os = "linux"), target_env = "ohos"))]
    {
        let mut vs: VideoSession = d.extras.video.get_untracked();
        if vs.get_project().to_json().is_ok() {
            vs.mark_saved();
            d.extras.video.set(vs);
            d.message(SAVED);
        }
    }
}

/// Imports a real local video file (`mp4`/`mov`/`mkv`/`webm`) directly onto the multi-track timeline.
///
/// # Arguments
/// - `Desk` - Active editor signals.
fn import_video_file(d: Desk) {
    #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
    #[cfg(not(target_env = "ohos"))]
    {
        let picked: Option<PathBuf> = FileDialog::new()
            .set_title(VS_OPEN_VIDEO_TITLE)
            .add_filter(VS_VIDEO_CLIP_NAME, VS_VIDEO_EXTS)
            .pick_file();
        let Some(path) = picked else {
            return;
        };
        let path_str: String = path.to_string_lossy().to_string();
        let clip_name: String = path
            .file_name()
            .map(|n: &OsStr| n.to_string_lossy().to_string())
            .unwrap_or_else(|| VS_VIDEO_CLIP_NAME.to_owned());
        run_cancellable_job(
            d,
            VS_IMPORT_VIDEO,
            move |_cancel: Arc<AtomicBool>| {
                let probe: MediaProbe = VideoIo::probe_file(&path_str)?;
                Ok((probe, path_str, clip_name))
            },
            move |(probe, path_str, clip_name): (MediaProbe, String, String)| {
                let dur: f64 = probe.duration_sec().unwrap_or(5.0).max(0.5);
                let mut vs: VideoSession = d.extras.video.get_untracked();
                let only_default: bool = vs.get_project().get_video_tracks().len() == 1
                    && vs.get_project().get_video_tracks()[0].get_clips().len() == 1
                    && matches!(
                        vs.get_project().get_video_tracks()[0].get_clips()[0].get_kind(),
                        ClipKind::SolidColor { .. }
                    );
                if only_default {
                    let max_w: u32 = probe.get_width().clamp(16, 1280) & !1;
                    let scale: f64 = f64::from(max_w) / f64::from(probe.get_width().max(1));
                    let max_h: u32 =
                        ((f64::from(probe.get_height()) * scale).round() as u32).max(16) & !1;
                    let fps: f64 = probe.fps().unwrap_or(24.0).clamp(1.0, 120.0);
                    let proj: TimelineProject =
                        TimelineProject::new(clip_name.clone(), max_w, max_h, fps);
                    vs = VideoSession::new(proj);
                }
                let tid: u64 = vs
                    .get_project()
                    .get_video_tracks()
                    .last()
                    .map_or(1, |t: &VideoTrack| t.get_id());
                let start: f64 = if only_default {
                    0.0
                } else {
                    vs.get_project().get_playhead_sec()
                };
                let clip: VideoClip =
                    VideoClip::from_video(0, clip_name, path_str, start, 0.0, dur);
                match vs.add_video_clip(tid, clip) {
                    Ok(cid) => {
                        d.extras.video_clip.set(cid);
                        d.extras.video.set(vs);
                        refresh_video_frame(d);
                        d.message(VS_STATUS_READY);
                    }
                    Err(err) => d.message(&err),
                }
            },
        );
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    #[cfg(any(not(target_os = "linux"), target_env = "ohos"))]
    {
        d.message(VS_DESKTOP_ONLY);
    }
}

/// Imports a local audio file onto a dedicated mixer audio track.
///
/// # Arguments
/// - `Desk` - Active editor signals.
fn import_audio_file(d: Desk) {
    #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
    #[cfg(not(target_env = "ohos"))]
    {
        let picked: Option<PathBuf> = FileDialog::new()
            .set_title(VS_OPEN_AUDIO_TITLE)
            .add_filter(VS_AUDIO_CLIP_NAME, VS_AUDIO_EXTS)
            .pick_file();
        let Some(path) = picked else {
            return;
        };
        let path_str: String = path.to_string_lossy().to_string();
        let clip_name: String = path
            .file_name()
            .map(|n: &OsStr| n.to_string_lossy().to_string())
            .unwrap_or_else(|| VS_AUDIO_CLIP_NAME.to_owned());
        run_cancellable_job(
            d,
            VS_IMPORT_AUDIO,
            move |_cancel: Arc<AtomicBool>| {
                let dur: f64 = VideoIo::probe_file(&path_str)
                    .ok()
                    .and_then(|p: MediaProbe| p.duration_sec())
                    .unwrap_or(5.0)
                    .max(0.5);
                Ok((dur, path_str, clip_name))
            },
            move |(dur, path_str, clip_name): (f64, String, String)| {
                let mut vs: VideoSession = d.extras.video.get_untracked();
                let start: f64 = vs.get_project().get_playhead_sec();
                let clip: AudioClip = AudioClip::from_file(0, clip_name, path_str, start, 0.0, dur);
                match vs.add_audio_clip(0, clip) {
                    Ok(_) => {
                        d.extras.video.set(vs);
                        d.message(DONE);
                    }
                    Err(err) => d.message(&err),
                }
            },
        );
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    #[cfg(any(not(target_os = "linux"), target_env = "ohos"))]
    {
        d.message(VS_DESKTOP_ONLY);
    }
}

/// Opens a `.dvid` or legacy `.dcut` video project into Video Studio.
///
/// # Arguments
/// - `Desk` - Active editor signals.
fn open_dvid_project(d: Desk) {
    #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
    #[cfg(not(target_env = "ohos"))]
    {
        let picked: Option<PathBuf> = FileDialog::new()
            .set_title(VS_OPEN_DVID_TITLE)
            .add_filter(VS_EXT_DVID, VS_PROJ_EXTS)
            .pick_file();
        let Some(path) = picked else {
            return;
        };
        let text: String = match fs::read_to_string(&path) {
            Ok(t) => t,
            Err(err) => {
                d.message(&err.to_string());
                return;
            }
        };
        let proj_res: Result<TimelineProject, String> = if text.trim_start().starts_with('{') {
            TimelineProject::from_json(&text)
        } else {
            TimelineProject::from_legacy_dcut(&text)
        };
        match proj_res {
            Ok(proj) => {
                let first_clip: u64 = proj
                    .get_video_tracks()
                    .iter()
                    .flat_map(|t: &VideoTrack| t.get_clips().iter())
                    .next()
                    .map_or(0, |c: &VideoClip| c.get_id());
                let mut vs: VideoSession = VideoSession::new(proj);
                vs.mark_saved();
                d.extras.video_clip.set(first_clip);
                d.extras.video.set(vs);
                refresh_video_frame(d);
                d.message(VS_STATUS_READY);
            }
            Err(err) => d.message(&err),
        }
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    #[cfg(any(not(target_os = "linux"), target_env = "ohos"))]
    {
        d.message(VS_DESKTOP_ONLY);
    }
}

/// Renders the complete cross-platform Commercial Video Studio inspector panel.
///
/// # Arguments
/// - `Desk` - Active editor signals.
///
/// # Returns
/// `Vec<NodeId>` - Multi-track, clip, Video PS grading, ChromaKey/Mask, tracking and export controls.
pub(crate) fn video_inspector_panel(d: Desk) -> Vec<NodeId> {
    if d.extras.video_frame.get_untracked().is_none() {
        refresh_video_frame(d);
    }
    let exp: Signal<f32> = Signal::new(0.0);
    let con: Signal<f32> = Signal::new(0.0);
    let sat: Signal<f32> = Signal::new(0.0);
    let tdn: Signal<f32> = Signal::new(0.0);
    let blur: Signal<f32> = Signal::new(0.0);
    let glitch: Signal<f32> = Signal::new(0.0);
    let clip_scale: Signal<f32> = Signal::new(1.0);
    let clip_rot: Signal<f32> = Signal::new(0.0);
    let clip_op: Signal<f32> = Signal::new(1.0);
    let title_input: Signal<String> = Signal::new(VS_DEFAULT_TITLE.to_owned());
    let clip_list: NodeId = dynamic(move || {
        let vs: VideoSession = d.extras.video.get();
        let selected: u64 = d.extras.video_clip.get();
        let active_cid: u64 = if selected != 0 && vs.find_clip(selected).is_some() {
            selected
        } else {
            vs.get_project()
                .get_video_tracks()
                .iter()
                .flat_map(|t: &VideoTrack| t.get_clips().iter())
                .next()
                .map_or(0, |c: &VideoClip| c.get_id())
        };
        if let Some(clip) = vs.find_clip(active_cid) {
            let tr: ClipTransform = clip.get_transform();
            let grade: &VideoPsGrade = clip.get_grade();
            let adj: &Adjustments = grade.get_adjustments();
            let _: bool = clip_scale.set_if_changed(tr.get_scale_x());
            let _: bool = clip_rot.set_if_changed(tr.get_rotation_deg());
            let _: bool = clip_op.set_if_changed(clip.get_opacity());
            let _: bool = exp.set_if_changed(adj.get_exposure());
            let _: bool = con.set_if_changed(adj.get_contrast());
            let _: bool = sat.set_if_changed(adj.get_saturation());
            let _: bool = tdn.set_if_changed(grade.get_temporal_denoise());
            let _: bool = blur.set_if_changed(grade.get_blur_radius());
            let _: bool = glitch.set_if_changed(grade.get_glitch_amount());
        }
        let mut rows: Vec<NodeId> = Vec::new();
        for track in vs.get_project().get_video_tracks() {
            for clip in track.get_clips() {
                let cid: u64 = clip.get_id();
                let caption: String = format!(
                    "T{} · #{} {} ({:.1}s–{:.1}s)",
                    track.get_id(),
                    cid,
                    clip.get_name(),
                    clip.get_timeline_start_sec(),
                    clip.timeline_end_sec()
                );
                rows.push(button(&caption, cid == selected, move || {
                    d.extras.video_clip.set(cid);
                }));
            }
        }
        rows
    });
    vec![
        title(VS_TITLE),
        equal_row(vec![
            button(VS_BACK, false, move || {
                d.extras.video_playing.set(false);
                d.extras.workspace.set(WorkspaceMode::Photo);
            }),
            button(VS_TO_PHOTO, false, move || send_frame_to_photo(d)),
            button(VS_TO_SCOPES, false, move || {
                d.extras.workspace.set(WorkspaceMode::Scopes);
                scopes_ui::refresh_video_scopes(d);
            }),
        ]),
        title(VS_SECTION_TRACKS),
        equal_row(vec![
            button(VS_IMPORT_VIDEO, true, move || import_video_file(d)),
            button(VS_IMPORT_AUDIO, false, move || import_audio_file(d)),
            button(VS_OPEN_DVID, false, move || open_dvid_project(d)),
        ]),
        equal_row(vec![
            button(VS_ADD_VTRACK, false, move || {
                let mut vs: VideoSession = d.extras.video.get_untracked();
                let _: u64 = vs.add_video_track(VS_TRACK_V_NEW.to_owned(), false);
                d.extras.video.set(vs);
                d.message(DONE);
            }),
            button(VS_ADD_ATRACK, false, move || {
                let mut vs: VideoSession = d.extras.video.get_untracked();
                let _: u64 = vs.add_video_track(VS_TRACK_ADJ_NEW.to_owned(), true);
                d.extras.video.set(vs);
                d.message(DONE);
            }),
            button(VS_RIPPLE_DEL, false, move || {
                let cid: u64 = resolve_selected_clip(d);
                if cid == 0 {
                    d.message(VS_STATUS_NO_CLIP);
                    return;
                }
                let mut vs: VideoSession = d.extras.video.get_untracked();
                match vs.remove_clip(cid, true) {
                    Ok(()) => {
                        d.extras.video_clip.set(0);
                        d.extras.video.set(vs);
                        refresh_video_frame(d);
                        d.message(DONE);
                    }
                    Err(err) => d.message(&err),
                }
            }),
        ]),
        field(title_input, VS_TITLE_HINT),
        equal_row(vec![
            button(VS_ADD_SOLID, false, move || {
                let mut vs: VideoSession = d.extras.video.get_untracked();
                let tid: u64 = vs
                    .get_project()
                    .get_video_tracks()
                    .last()
                    .map_or(1, |t: &VideoTrack| t.get_id());
                let start: f64 = vs.get_project().get_playhead_sec();
                let clip: VideoClip = VideoClip::with_kind(
                    0,
                    VS_CLIP_SOLID_NAME.to_owned(),
                    ClipKind::SolidColor {
                        rgba: [0.18, 0.34, 0.62, 1.0],
                    },
                    start,
                    0.0,
                    2.5,
                );
                if let Ok(cid) = vs.add_video_clip(tid, clip) {
                    d.extras.video_clip.set(cid);
                    d.extras.video.set(vs);
                    refresh_video_frame(d);
                }
            }),
            button(VS_ADD_TEXT, false, move || {
                let mut vs: VideoSession = d.extras.video.get_untracked();
                let tid: u64 = vs
                    .get_project()
                    .get_video_tracks()
                    .last()
                    .map_or(1, |t: &VideoTrack| t.get_id());
                let start: f64 = vs.get_project().get_playhead_sec();
                let clip: VideoClip = VideoClip::text_clip(
                    0,
                    VS_CLIP_TEXT_NAME.to_owned(),
                    title_input.get_untracked(),
                    start,
                    3.0,
                );
                if let Ok(cid) = vs.add_video_clip(tid, clip) {
                    d.extras.video_clip.set(cid);
                    d.extras.video.set(vs);
                    refresh_video_frame(d);
                }
            }),
        ]),
        equal_row(vec![
            button(VS_ADD_PHOTO_CLIP, false, move || {
                let Some(snap) = d.shot.try_get_untracked() else {
                    return;
                };
                run_cancellable_job(
                    d,
                    VS_ADD_PHOTO_CLIP,
                    move |_cancel: Arc<AtomicBool>| Ok(snap.doc.render()),
                    move |frame: Rgba32FImage| {
                        let mut vs: VideoSession = d.extras.video.get_untracked();
                        vs.register_memory_source(VS_PHOTO_SRC_ID.to_owned(), vec![frame]);
                        let tid: u64 = vs
                            .get_project()
                            .get_video_tracks()
                            .last()
                            .map_or(1, |t: &VideoTrack| t.get_id());
                        let start: f64 = vs.get_project().get_playhead_sec();
                        let clip: VideoClip = VideoClip::with_kind(
                            0,
                            VS_CLIP_PHOTO_NAME.to_owned(),
                            ClipKind::MemoryFrames {
                                source_id: VS_PHOTO_SRC_ID.to_owned(),
                                fps: 24.0,
                            },
                            start,
                            0.0,
                            3.0,
                        );
                        if let Ok(cid) = vs.add_video_clip(tid, clip) {
                            d.extras.video_clip.set(cid);
                            d.extras.video.set(vs);
                            refresh_video_frame(d);
                        }
                    },
                );
            }),
            button(VS_ADD_GREEN, false, move || {
                let mut vs: VideoSession = d.extras.video.get_untracked();
                let tid: u64 = vs.add_video_track(VS_CLIP_GREEN_NAME.to_owned(), false);
                let clip: VideoClip = VideoClip::with_kind(
                    0,
                    VS_CLIP_GREEN_NAME.to_owned(),
                    ClipKind::SolidColor {
                        rgba: [0.05, 0.90, 0.08, 1.0],
                    },
                    0.0,
                    0.0,
                    4.0,
                );
                if let Ok(cid) = vs.add_video_clip(tid, clip) {
                    d.extras.video_clip.set(cid);
                    d.extras.video.set(vs);
                    refresh_video_frame(d);
                }
            }),
        ]),
        clip_list,
        title(VS_SECTION_CLIP),
        equal_row(vec![
            button(VS_ASPECT_169, false, move || {
                mutate_selected_clip(d, |c: &mut VideoClip| {
                    c.set_crop(AspectPreset::Widescreen16x9.fit_crop(640, 360));
                });
            }),
            button(VS_ASPECT_916, false, move || {
                mutate_selected_clip(d, |c: &mut VideoClip| {
                    c.set_crop(AspectPreset::Vertical9x16.fit_crop(640, 360));
                });
            }),
            button(VS_ASPECT_239, false, move || {
                mutate_selected_clip(d, |c: &mut VideoClip| {
                    c.set_crop(AspectPreset::Cinema239.fit_crop(640, 360));
                });
            }),
            button(VS_ASPECT_11, false, move || {
                mutate_selected_clip(d, |c: &mut VideoClip| {
                    c.set_crop(AspectPreset::Square1x1.fit_crop(640, 360));
                });
            }),
        ]),
        equal_row(vec![
            button(VS_SPEED_HALF, false, move || {
                mutate_selected_clip(d, |c: &mut VideoClip| {
                    c.set_speed(0.5);
                });
            }),
            button(VS_SPEED_NORM, false, move || {
                mutate_selected_clip(d, |c: &mut VideoClip| {
                    c.set_speed(1.0);
                });
            }),
            button(VS_SPEED_FAST, false, move || {
                mutate_selected_clip(d, |c: &mut VideoClip| {
                    c.set_speed(2.0);
                });
            }),
        ]),
        equal_row(vec![
            button(VS_REVERSE, false, move || {
                mutate_selected_clip(d, |c: &mut VideoClip| {
                    let next: bool = !c.get_reversed();
                    c.set_reversed(next);
                });
            }),
            button(VS_FREEZE, false, move || {
                let t: f64 = d
                    .extras
                    .video
                    .get_untracked()
                    .get_project()
                    .get_playhead_sec();
                mutate_selected_clip(d, move |c: &mut VideoClip| {
                    let next: Option<f64> = if c.freeze_frame_sec().is_some() {
                        None
                    } else {
                        Some(t)
                    };
                    c.set_freeze_frame_sec(next);
                });
            }),
        ]),
        equal_row(vec![
            button(VS_XFADE, false, move || {
                mutate_selected_clip(d, |c: &mut VideoClip| {
                    let mut tr: ClipTransition = ClipTransition::default();
                    tr.set_kind(TransitionKind::Crossfade).set_duration_sec(0.5);
                    c.set_transition_in(tr);
                });
            }),
            button(VS_WIPE, false, move || {
                mutate_selected_clip(d, |c: &mut VideoClip| {
                    let mut tr: ClipTransition = ClipTransition::default();
                    tr.set_kind(TransitionKind::WipeLeft).set_duration_sec(0.5);
                    c.set_transition_in(tr);
                });
            }),
            button(VS_ZOOM_TR, false, move || {
                mutate_selected_clip(d, |c: &mut VideoClip| {
                    let mut tr: ClipTransition = ClipTransition::default();
                    tr.set_kind(TransitionKind::ZoomIn).set_duration_sec(0.5);
                    c.set_transition_in(tr);
                });
            }),
        ]),
        control(VS_CLIP_SCALE, clip_scale, 0.1, 3.0),
        control(VS_CLIP_ROT, clip_rot, -180.0, 180.0),
        control(VS_CLIP_OPACITY, clip_op, 0.0, 1.0),
        button(VS_APPLY_XFORM, false, move || {
            let sc: f32 = clip_scale.get_untracked();
            let rot: f32 = clip_rot.get_untracked();
            let op: f32 = clip_op.get_untracked();
            mutate_selected_clip(d, move |c: &mut VideoClip| {
                let mut tr: ClipTransform = c.get_transform();
                tr.set_scale_x(sc).set_scale_y(sc).set_rotation_deg(rot);
                c.set_transform(tr).set_opacity(op);
            });
        }),
        equal_row(vec![
            button(VS_BLEND_NORM, false, move || {
                mutate_selected_clip(d, |c: &mut VideoClip| {
                    c.set_blend(BlendMode::Normal);
                });
            }),
            button(VS_BLEND_SCREEN, false, move || {
                mutate_selected_clip(d, |c: &mut VideoClip| {
                    c.set_blend(BlendMode::Screen);
                });
            }),
            button(VS_BLEND_MULT, false, move || {
                mutate_selected_clip(d, |c: &mut VideoClip| {
                    c.set_blend(BlendMode::Multiply);
                });
            }),
            button(VS_BLEND_OVER, false, move || {
                mutate_selected_clip(d, |c: &mut VideoClip| {
                    c.set_blend(BlendMode::Overlay);
                });
            }),
            button(VS_BLEND_ADD, false, move || {
                mutate_selected_clip(d, |c: &mut VideoClip| {
                    c.set_blend(BlendMode::LinearDodge);
                });
            }),
        ]),
        title(VS_SECTION_GRADE),
        control(VS_EXPOSURE, exp, -3.0, 3.0),
        control(VS_CONTRAST, con, -1.0, 1.0),
        control(VS_SAT, sat, -1.0, 1.0),
        control(VS_TEMP_DENOISE, tdn, 0.0, 1.0),
        control(VS_BLUR, blur, 0.0, 16.0),
        control(VS_GLITCH, glitch, 0.0, 1.0),
        equal_row(vec![
            button(VS_APPLY_GRADE, true, move || {
                let mut g: VideoPsGrade = VideoPsGrade::default();
                let mut adj: Adjustments = Adjustments::default();
                adj.set_exposure(exp.get_untracked())
                    .set_contrast(con.get_untracked())
                    .set_saturation(sat.get_untracked());
                g.set_adjustments(adj)
                    .set_temporal_denoise(tdn.get_untracked())
                    .set_blur_radius(blur.get_untracked())
                    .set_glitch_amount(glitch.get_untracked());
                mutate_selected_clip(d, move |c: &mut VideoClip| {
                    c.set_grade(g);
                });
            }),
            button(VS_FILMIC_ACES, false, move || {
                mutate_selected_clip(d, |c: &mut VideoClip| {
                    let mut cg: ColorGrade = ColorGrade::default();
                    cg.set_tone_map(ToneMapOperator::Aces);
                    c.get_mut_grade().set_color_grade(cg);
                });
            }),
        ]),
        equal_row(vec![
            button(VS_DENOISE_GUIDED, false, move || {
                mutate_selected_clip(d, |c: &mut VideoClip| {
                    let mut prof: DenoiseProfile = DenoiseProfile::default();
                    prof.set_method(DenoiseMethod::GuidedFilter)
                        .set_luma_strength(0.45)
                        .set_chroma_strength(0.55);
                    c.get_mut_grade().set_denoise(Some(prof));
                });
            }),
            button(VS_PIXELATE, false, move || {
                mutate_selected_clip(d, |c: &mut VideoClip| {
                    let cur: u32 = c.get_grade().get_pixelate_size();
                    c.get_mut_grade()
                        .set_pixelate_size(if cur > 1 { 0 } else { 12 });
                });
            }),
        ]),
        title(VS_SECTION_MASK),
        equal_row(vec![
            button(VS_CHROMA_KEY, false, move || {
                let mut vs: VideoSession = d.extras.video.get_untracked();
                let mid: u64 = vs.get_mut_project().allocate_id();
                d.extras.video.set(vs);
                mutate_selected_clip(d, move |c: &mut VideoClip| {
                    let mut mask: VideoMask = VideoMask::new(
                        mid,
                        MaskShape::ChromaKey {
                            key_rgb: [0.05, 0.90, 0.08],
                            tolerance: 0.28,
                            softness: 0.08,
                            spill_suppress: 0.75,
                        },
                        true,
                    );
                    mask.set_name(VS_MASK_CHROMA_NAME.to_owned());
                    c.get_mut_masks().push(mask);
                });
            }),
            button(VS_ELLIPSE_MASK, false, move || {
                let mut vs: VideoSession = d.extras.video.get_untracked();
                let mid: u64 = vs.get_mut_project().allocate_id();
                d.extras.video.set(vs);
                mutate_selected_clip(d, move |c: &mut VideoClip| {
                    let mut mask: VideoMask = VideoMask::new(
                        mid,
                        MaskShape::Ellipse {
                            cx: 0.5,
                            cy: 0.5,
                            rx: 0.38,
                            ry: 0.38,
                        },
                        true,
                    );
                    mask.set_name(VS_MASK_ELLIPSE_NAME.to_owned())
                        .set_feather_px(12.0);
                    c.get_mut_masks().push(mask);
                });
            }),
        ]),
        equal_row(vec![
            button(VS_RECT_MASK, false, move || {
                let mut vs: VideoSession = d.extras.video.get_untracked();
                let mid: u64 = vs.get_mut_project().allocate_id();
                d.extras.video.set(vs);
                mutate_selected_clip(d, move |c: &mut VideoClip| {
                    let mut mask: VideoMask = VideoMask::new(
                        mid,
                        MaskShape::Rectangle {
                            x: 0.15,
                            y: 0.15,
                            width: 0.7,
                            height: 0.7,
                            corner_radius: 0.04,
                        },
                        true,
                    );
                    mask.set_name(VS_MASK_RECT_NAME.to_owned())
                        .set_feather_px(8.0);
                    c.get_mut_masks().push(mask);
                });
            }),
            button(VS_LUMA_MASK, false, move || {
                let mut vs: VideoSession = d.extras.video.get_untracked();
                let mid: u64 = vs.get_mut_project().allocate_id();
                d.extras.video.set(vs);
                mutate_selected_clip(d, move |c: &mut VideoClip| {
                    let mut mask: VideoMask = VideoMask::new(
                        mid,
                        MaskShape::LuminosityKey {
                            min_luma: 0.25,
                            max_luma: 1.0,
                            softness: 0.08,
                        },
                        true,
                    );
                    mask.set_name(VS_MASK_LUMA_NAME.to_owned());
                    c.get_mut_masks().push(mask);
                });
            }),
        ]),
        equal_row(vec![
            button(VS_TRACK_NCC, false, move || {
                let cid: u64 = resolve_selected_clip(d);
                if cid == 0 {
                    d.message(VS_STATUS_NO_CLIP);
                    return;
                }
                let mut vs: VideoSession = d.extras.video.get_untracked();
                run_cancellable_job(
                    d,
                    VS_TRACK_NCC,
                    move |_cancel: Arc<AtomicBool>| {
                        let frames: Vec<Rgba32FImage> = (0..4)
                            .map(|i: u32| vs.render_frame_at(f64::from(i) * 0.25))
                            .collect::<Result<Vec<Rgba32FImage>, String>>()?;
                        let mut patch: TrackPatch = TrackPatch::default();
                        patch
                            .set_x(0.4)
                            .set_y(0.4)
                            .set_width(0.2)
                            .set_height(0.2)
                            .set_search_radius(10);
                        let pts: Vec<TrackPoint> =
                            VideoTracker::track_sequence(&frames, 4.0, 0.0, &patch)?;
                        let kf: Vec<MaskKeyframe> = VideoTracker::to_mask_keyframes(&pts);
                        Ok((kf, pts.len()))
                    },
                    move |(kf, count): (Vec<MaskKeyframe>, usize)| {
                        let mut latest: VideoSession = d.extras.video.get_untracked();
                        let _: Result<(), String> =
                            latest.mutate_clip(cid, move |c: &mut VideoClip| {
                                if let Some(mask) = c.get_mut_masks().first_mut() {
                                    mask.set_keyframes(kf);
                                }
                            });
                        d.extras.video.set(latest);
                        let msg: String = format!("平面跟踪完成 ({count} 关键帧)");
                        d.message(&msg);
                        show_toast(d, &msg, EuvTone::Success);
                    },
                );
            }),
            button(VS_CLEAR_MASKS, false, move || {
                mutate_selected_clip(d, |c: &mut VideoClip| {
                    c.get_mut_masks().clear();
                });
            }),
        ]),
        title(VS_SECTION_EXPORT),
        equal_row(vec![
            button(VS_SAVE_DVID, false, move || save_dvid_project(d)),
            button(VS_EXPORT_MP4, true, move || {
                trigger_video_export(d, VideoCodec::H264, VS_EXT_MP4);
            }),
        ]),
        equal_row(vec![
            button(VS_EXPORT_HEVC, false, move || {
                trigger_video_export(d, VideoCodec::H265, VS_EXT_MP4);
            }),
            button(VS_EXPORT_PRORES, false, move || {
                trigger_video_export(d, VideoCodec::ProRes, VS_EXT_MOV);
            }),
            button(VS_EXPORT_PNG, false, move || {
                trigger_video_export(d, VideoCodec::PngSequence, VS_EXT_PNG);
            }),
        ]),
    ]
}
