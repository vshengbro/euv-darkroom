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

/// Format a timeline position in seconds as SMPTE `HH:MM:SS:FF` timecode.
///
/// # Arguments
///
/// - `f64` - Time in seconds.
/// - `f64` - Project frame rate in frames per second.
///
/// # Returns
///
/// - `String`: Formatted `HH:MM:SS:FF` timecode string.
pub(crate) fn format_timecode(sec: f64, fps: f64) -> String {
    let safe_fps: f64 = fps.max(1.0);
    let total_frames: u64 = (sec.max(0.0) * safe_fps).round() as u64;
    let fps_int: u64 = safe_fps.round().max(1.0) as u64;
    let ff: u64 = total_frames % fps_int;
    let total_secs: u64 = total_frames / fps_int;
    let ss: u64 = total_secs % 60;
    let mm: u64 = (total_secs / 60) % 60;
    let hh: u64 = total_secs / 3600;
    format!("{hh:02}:{mm:02}:{ss:02}:{ff:02}")
}

/// Advances playback smoothly while `d.extras.video_playing` remains enabled using J/K/L shuttle rate.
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
            let _: bool = d.extras.video_shuttle.set_if_changed(0.0);
            return;
        }
        let mut vs: VideoSession = d.extras.video.get_untracked();
        let fps: f64 = vs.get_project().get_fps().max(1.0);
        let dur: f64 = vs.get_project().duration_sec().max(1.0 / fps);
        let shuttle: f64 = d.extras.video_shuttle.get_untracked();
        let rate: f64 = if shuttle == 0.0 { 1.0 } else { shuttle };
        let next_t: f64 = vs.get_project().get_playhead_sec() + rate / fps;
        let wrapped: f64 = if next_t >= dur {
            0.0
        } else if next_t < 0.0 {
            dur
        } else {
            next_t
        };
        vs.get_mut_project().set_playhead_sec(wrapped);
        d.extras.video.set(vs);
        refresh_video_frame(d);
        schedule_playback_tick(d);
    });
}

/// Control J/K/L multi-speed shuttle playback (`-2x`, `-1x`, `0x`, `1x`, `2x`).
///
/// # Arguments
///
/// - `Desk` - Active editor signals.
/// - `i32` - Direction (`-1` for J reverse, `0` for K pause, `+1` for L forward).
pub(crate) fn set_shuttle(d: Desk, dir: i32) {
    if dir == 0 {
        let _: bool = d.extras.video_shuttle.set(0.0);
        let _: bool = d.extras.video_playing.set(false);
        return;
    }
    let cur: f64 = d.extras.video_shuttle.get_untracked();
    let next: f64 = if dir > 0 {
        if cur <= 0.0 { 1.0 } else { 2.0 }
    } else if cur >= 0.0 {
        -1.0
    } else {
        -2.0
    };
    let was_playing: bool = d.extras.video_playing.get_untracked();
    let _: bool = d.extras.video_shuttle.set(next);
    let _: bool = d.extras.video_playing.set(true);
    if !was_playing {
        schedule_playback_tick(d);
    }
}

/// Toggles real-time multi-track video playback.
///
/// # Arguments
///
/// - `Desk` - Active editor signals.
pub(crate) fn toggle_play(d: Desk) {
    let next: bool = !d.extras.video_playing.get_untracked();
    let _: bool = d.extras.video_shuttle.set(if next { 1.0 } else { 0.0 });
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

/// Compute the visible `[start_sec, span_sec]` timeline window from zoom and scroll signals.
///
/// # Arguments
///
/// - `Desk` - Active editor signals.
/// - `f64` - Total project duration in seconds.
///
/// # Returns
///
/// - `(f64, f64)`: Start time and visible duration span in seconds.
fn timeline_window(d: Desk, total_dur: f64) -> (f64, f64) {
    let dur: f64 = total_dur.max(1.0);
    let zoom: f64 = f64::from(d.extras.timeline_zoom.get_untracked().clamp(0.5, 8.0));
    let span: f64 = (dur / zoom).max(0.25);
    let max_scroll: f64 = (dur - span).max(0.0);
    let start: f64 = d
        .extras
        .timeline_scroll
        .get_untracked()
        .clamp(0.0, max_scroll);
    (start, span)
}

/// Compute a non-overlapping start time on `tid` (appending after existing clips if `desired` overlaps).
///
/// # Arguments
///
/// - `&VideoSession` - Active multi-track video session.
/// - `u64` - Target video track ID.
/// - `f64` - Desired playhead insertion timestamp in seconds.
///
/// # Returns
///
/// - `f64`: Non-overlapping timeline insertion timestamp in seconds.
fn next_free_track_start(vs: &VideoSession, tid: u64, desired: f64) -> f64 {
    let Some(track) = vs
        .get_project()
        .get_video_tracks()
        .iter()
        .find(|t: &&VideoTrack| t.get_id() == tid)
    else {
        return desired.max(0.0);
    };
    let overlaps: bool = track.get_clips().iter().any(|c: &VideoClip| {
        desired + 0.05 > c.get_timeline_start_sec() && desired < c.timeline_end_sec() - 0.01
    });
    if !overlaps {
        return desired.max(0.0);
    }
    track
        .get_clips()
        .iter()
        .map(|c: &VideoClip| c.timeline_end_sec())
        .fold(0.0_f64, f64::max)
}

/// Mount a compact centered single-letter track header toggle button (`V`/`L`/`M`/`S`).
///
/// # Arguments
///
/// - `&str` - Single-letter caption.
/// - `bool` - Active highlight state.
/// - `F` - Click callback.
///
/// # Returns
///
/// - `NodeId`: Compact toggle button node.
fn track_flag_btn<F>(caption: &str, active: bool, cb: F) -> NodeId
where
    F: Fn() + 'static,
{
    let btn_style: Style = style! {
        Width::Size(Length::Number(22.0))
        Height::Size(Length::Number(18.0))
        Flex::JustifyContent(JustifyContent::Center)
        Flex::AlignItems(AlignItems::Center)
        Text::Align(TextAlign::Center)
        Space::Padding(Edges::all(0.0))
    };
    let base: EuvButton = EuvButton::new(caption.to_owned(), live_theme())
        .small()
        .style(btn_style)
        .on_click(move |_: &Event| cb());
    if active {
        base.mount()
    } else {
        base.secondary().mount()
    }
}

/// Build the left track header column (`V1`/`ADJ`/`A1` with theme-matched Visible/Lock/Mute/Solo).
///
/// # Arguments
///
/// - `Desk` - Active editor signals.
///
/// # Returns
///
/// - `NodeId`: Synchronized track header column node.
fn timeline_track_headers(d: Desk) -> NodeId {
    let col_style: Style = style! {
        Flex::Direction(FlexDirection::Column)
        Flex::AlignItems(AlignItems::Stretch)
        Flex::Shrink(FlexFactor::Number(0.0))
        Width::Size(Length::Number(96.0))
        Space::Gap(Length::Number(0.0))
    };
    let host: NodeId = view! { column{style:col_style} };
    Context::current().bind_children(host, move || {
        let _: StudioTheme = d.extras.studio_theme.get();
        let vs: VideoSession = d.extras.video.get();
        let proj: &TimelineProject = vs.get_project();
        let tok: ThemeTokens = live_theme();
        let is_light: bool = tok.get_mode() == ThemeMode::Light;
        let hdr_bg: Color = if is_light {
            Color::hex(0xe2e8f0)
        } else {
            Color::hex(0x161b24)
        };
        let tc_fg: Color = if is_light {
            Color::hex(0x334155)
        } else {
            Color::hex(0x94a3b8)
        };
        let v_badge_fg: Color = if is_light {
            Color::hex(0x0369a1)
        } else {
            Color::hex(0x7dd3fc)
        };
        let a_badge_fg: Color = if is_light {
            Color::hex(0xb45309)
        } else {
            Color::hex(0xfbbf24)
        };
        let ruler_hdr_style: Style = style! {
            Flex::Direction(FlexDirection::Row)
            Flex::AlignItems(AlignItems::Center)
            Height::Size(Length::Number(VS_RULER_H))
            Width::Size(Length::Percent(100.0))
            Space::Padding(Edges::symmetric(0.0, 6.0))
            Paint::Background(hdr_bg)
            Paint::Border(Border::new(1.0, tok.get_palette().get_border()))
        };
        let tc_text: NodeId =
            Context::current().text(VS_RULER_TITLE.to_owned(), label_style(10.0, tc_fg));
        Context::current().get_scene().with_write(
            |tree: &mut SceneTree| UiThemeState::mark_owned(tree, &[tc_text]),
            (),
        );
        let ruler_row: NodeId = view! { row{style:ruler_hdr_style {tc_text}} };
        Context::current().get_scene().with_write(
            |tree: &mut SceneTree| UiThemeState::mark_owned(tree, &[ruler_row]),
            (),
        );
        let mut rows: Vec<NodeId> = vec![ruler_row];
        for (ti, track) in proj.get_video_tracks().iter().enumerate() {
            let badge_txt: String = if track.get_adjustment_track() {
                VS_TRACK_ADJ_BADGE.to_owned()
            } else {
                format!("V{}", ti + 1)
            };
            let vis: bool = track.get_visible();
            let locked: bool = track.get_locked();
            let lane_bg: Color = if is_light {
                if ti.is_multiple_of(2) {
                    Color::hex(0xf1f5f9)
                } else {
                    Color::hex(0xf8fafc)
                }
            } else if ti.is_multiple_of(2) {
                Color::hex(0x131720)
            } else {
                Color::hex(0x10141c)
            };
            let row_style: Style = style! {
                Flex::Direction(FlexDirection::Row)
                Flex::AlignItems(AlignItems::Center)
                Height::Size(Length::Number(VS_LANE_H))
                Width::Size(Length::Percent(100.0))
                Space::Padding(Edges::symmetric(0.0, 4.0))
                Space::Gap(Length::Number(3.0))
                Paint::Background(lane_bg)
                Paint::Border(Border::new(1.0, tok.get_palette().get_border()))
            };
            let badge: NodeId = Context::current().text(badge_txt, label_style(11.0, v_badge_fg));
            let vis_btn: NodeId = track_flag_btn(VS_TRACK_VIS, vis, move || {
                let mut cur: VideoSession = d.extras.video.get_untracked();
                if let Some(vt) = cur.get_mut_project().get_mut_video_tracks().get_mut(ti) {
                    let next: bool = !vt.get_visible();
                    let _: &mut VideoTrack = vt.set_visible(next);
                    d.extras.video.set(cur);
                    refresh_video_frame(d);
                }
            });
            let lock_btn: NodeId = track_flag_btn(VS_TRACK_LOCK, locked, move || {
                let mut cur: VideoSession = d.extras.video.get_untracked();
                if let Some(vt) = cur.get_mut_project().get_mut_video_tracks().get_mut(ti) {
                    let next: bool = !vt.get_locked();
                    let _: &mut VideoTrack = vt.set_locked(next);
                    d.extras.video.set(cur);
                }
            });
            let sp: NodeId = spacer();
            let row_node: NodeId = view! { row{style:row_style {badge} {sp} {vis_btn} {lock_btn}} };
            Context::current().get_scene().with_write(
                |tree: &mut SceneTree| UiThemeState::mark_owned(tree, &[row_node, badge]),
                (),
            );
            rows.push(row_node);
        }
        for (ai, atrack) in proj.get_audio_tracks().iter().enumerate() {
            let badge_txt: String = format!("A{}", ai + 1);
            let muted: bool = atrack.get_muted();
            let solo: bool = atrack.get_solo();
            let audio_bg: Color = if is_light {
                Color::hex(0xfef3c7)
            } else {
                Color::hex(0x16141a)
            };
            let row_style: Style = style! {
                Flex::Direction(FlexDirection::Row)
                Flex::AlignItems(AlignItems::Center)
                Height::Size(Length::Number(VS_LANE_H))
                Width::Size(Length::Percent(100.0))
                Space::Padding(Edges::symmetric(0.0, 4.0))
                Space::Gap(Length::Number(3.0))
                Paint::Background(audio_bg)
                Paint::Border(Border::new(1.0, tok.get_palette().get_border()))
            };
            let badge: NodeId = Context::current().text(badge_txt, label_style(11.0, a_badge_fg));
            let mute_btn: NodeId = track_flag_btn(VS_TRACK_MUTE, muted, move || {
                let mut cur: VideoSession = d.extras.video.get_untracked();
                if let Some(at) = cur.get_mut_project().get_mut_audio_tracks().get_mut(ai) {
                    let next: bool = !at.get_muted();
                    let _: &mut AudioTrack = at.set_muted(next);
                    d.extras.video.set(cur);
                }
            });
            let solo_btn: NodeId = track_flag_btn(VS_TRACK_SOLO, solo, move || {
                let mut cur: VideoSession = d.extras.video.get_untracked();
                if let Some(at) = cur.get_mut_project().get_mut_audio_tracks().get_mut(ai) {
                    let next: bool = !at.get_solo();
                    let _: &mut AudioTrack = at.set_solo(next);
                    d.extras.video.set(cur);
                }
            });
            let sp: NodeId = spacer();
            let row_node: NodeId =
                view! { row{style:row_style {badge} {sp} {mute_btn} {solo_btn}} };
            Context::current().get_scene().with_write(
                |tree: &mut SceneTree| UiThemeState::mark_owned(tree, &[row_node, badge]),
                (),
            );
            rows.push(row_node);
        }
        rows
    });
    host
}

/// Renders the full visual multi-track timeline (Timecode Ruler, Track Headers, Clips, Transitions, Playhead).
///
/// # Arguments
///
/// - `Desk` - Active editor signals.
///
/// # Returns
///
/// - `NodeId`: Transport bar + interactive multi-track visual timeline strip.
pub(crate) fn video_timeline_bar(d: Desk) -> NodeId {
    let time_label: NodeId =
        Context::current().reactive_text(label_style(12.0, accent_fg(theme())), move || {
            let vs: VideoSession = d.extras.video.get();
            let shuttle: f64 = d.extras.video_shuttle.get();
            let p: &TimelineProject = vs.get_project();
            let fps: f64 = p.get_fps();
            let tc_now: String = format_timecode(p.get_playhead_sec(), fps);
            let tc_dur: String = format_timecode(p.duration_sec(), fps);
            if shuttle != 0.0 {
                format!(
                    "{tc_now} / {tc_dur}  ·  {shuttle:.0}×  ·  {}×{} @{fps:.0}fps",
                    p.get_width(),
                    p.get_height()
                )
            } else {
                format!(
                    "{tc_now} / {tc_dur}  ·  {}×{} @{fps:.0}fps",
                    p.get_width(),
                    p.get_height()
                )
            }
        });
    Context::current().bind_style(time_label, move || {
        label_style(12.0, accent_fg(live_theme()))
    });
    Context::current().get_scene().with_write(
        |tree: &mut SceneTree| UiThemeState::mark_owned(tree, &[time_label]),
        (),
    );
    let play_btn: NodeId = row(Vec::new());
    Context::current().bind_children(play_btn, move || {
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
        let fps: f64 = proj.get_fps().max(1.0);
        let dur: f64 = proj.duration_sec().max(1.0);
        let (win_start, win_span): (f64, f64) = timeline_window(d, dur);
        let ruler_rect: Rect = Rect::new(b.get_x(), b.get_y(), b.get_width(), VS_RULER_H);
        list.push(DrawCommand::FillRoundedRect {
            rect: ruler_rect,
            color: Color::hex(0x161b24),
            radius: CornerRadius::all(0.0),
            border: Border::new(1.0, Color::rgba(100, 116, 139, 90)),
        });
        let px_per_sec: f64 = f64::from(b.get_width()) / win_span;
        let tick_sec: f64 = if px_per_sec >= 180.0 {
            0.5
        } else if px_per_sec >= 72.0 {
            1.0
        } else if px_per_sec >= 30.0 {
            2.0
        } else {
            5.0
        };
        let mut tc_style: TextStyle = TextStyle::default();
        let _: &mut TextStyle = tc_style
            .set_font_size(9.5)
            .set_color(Color::hex(0x94a3b8))
            .set_line_height(1.15)
            .set_overflow(TextOverflow::Clip);
        let first_tick: f64 = (win_start / tick_sec).floor() * tick_sec;
        let mut tick_t: f64 = first_tick;
        let mut guard: usize = 0;
        while tick_t <= win_start + win_span + 0.001 && guard < 96 {
            guard += 1;
            let tx: f32 = b.get_x() + ((tick_t - win_start) / win_span) as f32 * b.get_width();
            if tx >= b.get_x() - 2.0 && tx <= b.get_x() + b.get_width() + 2.0 {
                stroke(
                    list,
                    Point::new(tx, b.get_y() + VS_RULER_H - 9.0),
                    Point::new(tx, b.get_y() + VS_RULER_H),
                    Color::rgba(148, 163, 184, 190),
                    1.0,
                );
                list.push(DrawCommand::TextRun {
                    rect: Rect::new(tx + 3.0, b.get_y() + 2.0, 66.0, 12.0),
                    text: format_timecode(tick_t.max(0.0), fps),
                    style: tc_style,
                });
            }
            let mid_x: f32 = b.get_x()
                + ((tick_t + tick_sec * 0.5 - win_start) / win_span) as f32 * b.get_width();
            if mid_x >= b.get_x() && mid_x <= b.get_x() + b.get_width() {
                stroke(
                    list,
                    Point::new(mid_x, b.get_y() + VS_RULER_H - 5.0),
                    Point::new(mid_x, b.get_y() + VS_RULER_H),
                    Color::rgba(100, 116, 139, 130),
                    1.0,
                );
            }
            tick_t += tick_sec;
        }
        let tracks: &[VideoTrack] = proj.get_video_tracks();
        let atracks: &[AudioTrack] = proj.get_audio_tracks();
        let selected: u64 = d.extras.video_clip.get_untracked();
        let mut clip_txt_style: TextStyle = TextStyle::default();
        let _: &mut TextStyle = clip_txt_style
            .set_font_size(10.0)
            .set_color(Color::hex(0xf8fafc))
            .set_line_height(1.2)
            .set_overflow(TextOverflow::Clip);
        for (ti, track) in tracks.iter().enumerate() {
            let lane_y: f32 = b.get_y() + VS_RULER_H + ti as f32 * VS_LANE_H;
            list.push(DrawCommand::FillRoundedRect {
                rect: Rect::new(b.get_x(), lane_y, b.get_width(), VS_LANE_H),
                color: if ti.is_multiple_of(2) {
                    Color::hex(0x11151d)
                } else {
                    Color::hex(0x0d1118)
                },
                radius: CornerRadius::all(0.0),
                border: Border::new(0.5, Color::rgba(51, 65, 85, 110)),
            });
            let dim_alpha: u8 = if track.get_visible() { 215 } else { 95 };
            let mut labels_pass: Vec<(Rect, f32, String)> = Vec::new();
            for clip in track.get_clips() {
                let x0: f32 = b.get_x()
                    + ((clip.get_timeline_start_sec() - win_start) / win_span) as f32
                        * b.get_width();
                let x1: f32 = b.get_x()
                    + ((clip.timeline_end_sec() - win_start) / win_span) as f32 * b.get_width();
                if x1 < b.get_x() || x0 > b.get_x() + b.get_width() {
                    continue;
                }
                let clip_w: f32 = (x1 - x0).max(6.0);
                let clip_r: Rect = Rect::new(x0, lane_y + 2.0, clip_w, VS_LANE_H - 4.0);
                let base_col: Color = if track.get_adjustment_track() {
                    Color::rgba(168, 85, 247, dim_alpha)
                } else {
                    match clip.get_kind() {
                        ClipKind::TextOverlay(_) => Color::rgba(16, 185, 129, dim_alpha),
                        ClipKind::SolidColor { .. } => Color::rgba(59, 130, 246, dim_alpha),
                        _ => Color::rgba(14, 165, 233, dim_alpha),
                    }
                };
                let border: Border = if clip.get_id() == selected {
                    Border::new(1.5, Color::hex(0x6ee7d8))
                } else {
                    Border::new(1.0, Color::rgba(15, 23, 42, 180))
                };
                list.push(DrawCommand::FillRoundedRect {
                    rect: clip_r,
                    color: base_col,
                    radius: CornerRadius::all(3.0),
                    border,
                });
                let mut text_offset: f32 = 5.0;
                let tr_in: ClipTransition = clip.get_transition_in();
                if tr_in.get_kind() != TransitionKind::None && tr_in.get_duration_sec() > 0.01 {
                    let tw: f32 = ((tr_in.get_duration_sec() / win_span) as f32 * b.get_width())
                        .clamp(8.0, clip_w * 0.45);
                    text_offset = tw + 6.0;
                    list.push(DrawCommand::FillRoundedRect {
                        rect: Rect::new(clip_r.get_x(), clip_r.get_y(), tw, clip_r.get_height()),
                        color: Color::rgba(250, 204, 21, 95),
                        radius: CornerRadius::all(2.0),
                        border: Border::default(),
                    });
                    stroke(
                        list,
                        Point::new(clip_r.get_x(), clip_r.get_y() + clip_r.get_height()),
                        Point::new(clip_r.get_x() + tw, clip_r.get_y()),
                        Color::hex(0xfef08a),
                        1.4,
                    );
                }
                let tr_out: ClipTransition = clip.get_transition_out();
                if tr_out.get_kind() != TransitionKind::None && tr_out.get_duration_sec() > 0.01 {
                    let tw: f32 = ((tr_out.get_duration_sec() / win_span) as f32 * b.get_width())
                        .clamp(8.0, clip_w * 0.45);
                    let rx: f32 = clip_r.get_x() + clip_w - tw;
                    list.push(DrawCommand::FillRoundedRect {
                        rect: Rect::new(rx, clip_r.get_y(), tw, clip_r.get_height()),
                        color: Color::rgba(250, 204, 21, 95),
                        radius: CornerRadius::all(2.0),
                        border: Border::default(),
                    });
                    stroke(
                        list,
                        Point::new(rx, clip_r.get_y()),
                        Point::new(rx + tw, clip_r.get_y() + clip_r.get_height()),
                        Color::hex(0xfef08a),
                        1.4,
                    );
                }
                if clip_w - text_offset >= 28.0 {
                    labels_pass.push((clip_r, text_offset, clip.get_name().clone()));
                }
            }
            for (clip_r, text_offset, name) in labels_pass {
                let avail_w: f32 = (clip_r.get_width() - text_offset - 4.0).max(8.0);
                list.push(DrawCommand::PushClip(clip_r));
                list.push(DrawCommand::TextRun {
                    rect: Rect::new(
                        clip_r.get_x() + text_offset,
                        clip_r.get_y() + 3.0,
                        avail_w,
                        14.0,
                    ),
                    text: name,
                    style: clip_txt_style,
                });
                list.push(DrawCommand::PopClip);
            }
        }
        for (ai, atrack) in atracks.iter().enumerate() {
            let lane_y: f32 = b.get_y() + VS_RULER_H + (tracks.len() + ai) as f32 * VS_LANE_H;
            list.push(DrawCommand::FillRoundedRect {
                rect: Rect::new(b.get_x(), lane_y, b.get_width(), VS_LANE_H),
                color: Color::hex(0x131117),
                radius: CornerRadius::all(0.0),
                border: Border::new(0.5, Color::rgba(71, 55, 45, 110)),
            });
            let col: Color = if atrack.get_muted() {
                Color::rgba(110, 110, 122, 115)
            } else {
                Color::rgba(217, 119, 6, 190)
            };
            for aclip in atrack.get_clips() {
                let clip_dur: f64 =
                    (aclip.get_source_out_sec() - aclip.get_source_in_sec()).max(0.05);
                let x0: f32 = b.get_x()
                    + ((aclip.get_timeline_start_sec() - win_start) / win_span) as f32
                        * b.get_width();
                let x1: f32 = b.get_x()
                    + ((aclip.get_timeline_start_sec() + clip_dur - win_start) / win_span) as f32
                        * b.get_width();
                let clip_w: f32 = (x1 - x0).max(6.0);
                let clip_r: Rect = Rect::new(x0, lane_y + 2.0, clip_w, VS_LANE_H - 4.0);
                list.push(DrawCommand::FillRoundedRect {
                    rect: clip_r,
                    color: col,
                    radius: CornerRadius::all(3.0),
                    border: Border::new(1.0, Color::rgba(120, 53, 15, 180)),
                });
                let mid_y: f32 = clip_r.get_y() + clip_r.get_height() * 0.5;
                let mut wx: f32 = clip_r.get_x() + 3.0;
                let mut bar_i: u32 = 0;
                while wx < clip_r.get_x() + clip_w - 3.0 && bar_i < 64 {
                    let amp: f32 = 2.0 + ((bar_i * 37 + 11) % 7) as f32;
                    stroke(
                        list,
                        Point::new(wx, mid_y - amp),
                        Point::new(wx, mid_y + amp),
                        Color::rgba(254, 243, 199, 170),
                        1.2,
                    );
                    wx += 4.0;
                    bar_i += 1;
                }
            }
        }
        let ph_x: f32 =
            b.get_x() + ((proj.get_playhead_sec() - win_start) / win_span) as f32 * b.get_width();
        if ph_x >= b.get_x() - 2.0 && ph_x <= b.get_x() + b.get_width() + 2.0 {
            list.push(DrawCommand::FillRoundedRect {
                rect: Rect::new(ph_x - 5.0, b.get_y() + 16.0, 10.0, 10.0),
                color: Color::hex(0xff5a5f),
                radius: CornerRadius::all(2.0),
                border: Border::new(1.0, Color::hex(0xfef2f2)),
            });
            stroke(
                list,
                Point::new(ph_x, b.get_y() + VS_RULER_H),
                Point::new(ph_x, b.get_y() + b.get_height()),
                Color::hex(0xff5a5f),
                2.0,
            );
        }
        list.push(DrawCommand::PopClip);
    };
    let strip_style: Style = style! {
        Flex::Grow(FlexFactor::One)
        Flex::Basis(Length::Number(0.0))
        Width::Min(Length::Number(0.0))
        Height::Min(Length::Number(VS_RULER_H + VS_LANE_H * 2.0))
        Paint::Background(Color::hex(0x0e1219))
        Layout::Overflow(Overflow::Hidden)
    };
    let strip: NodeId = Context::current().canvas(strip_style, painter);
    Context::current().bind_style(strip, move || {
        let vs: VideoSession = d.extras.video.get();
        let proj: &TimelineProject = vs.get_project();
        let lanes: usize = (proj.get_video_tracks().len() + proj.get_audio_tracks().len()).max(2);
        let h: f32 = VS_RULER_H + lanes as f32 * VS_LANE_H;
        style! {
            strip_style
            Height::Size(Length::Number(h))
        }
    });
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
        let _: f32 = d.extras.timeline_zoom.get();
        let _: f64 = d.extras.timeline_scroll.get();
    });
    let vzoom_label: NodeId = Context::current()
        .reactive_text(label_style(12.0, readout_fg(theme())), move || {
            format!("{:.0}%", d.extras.video_zoom.get() * 100.0)
        });
    Context::current().bind_style(vzoom_label, move || {
        label_style(12.0, readout_fg(live_theme()))
    });
    Context::current().get_scene().with_write(
        |tree: &mut SceneTree| UiThemeState::mark_owned(tree, &[vzoom_label]),
        (),
    );
    let headers: NodeId = timeline_track_headers(d);
    let timeline_body_style: Style = style! {
        Flex::Direction(FlexDirection::Row)
        Flex::AlignItems(AlignItems::Stretch)
        Width::Size(Length::Percent(100.0))
        Flex::Shrink(FlexFactor::Number(0.0))
        Space::Gap(Length::Number(4.0))
    };
    let timeline_body: NodeId = view! { row{style:timeline_body_style {headers} {strip}} };
    stack_panel(vec![
        row(vec![
            play_btn,
            button(VS_PREV, false, move || step_playhead(d, -1.0)),
            button(VS_NEXT, false, move || step_playhead(d, 1.0)),
            button(VS_SPLIT, false, move || split_selected_clip(d)),
            button(UNDO, false, move || video_undo_redo(d, true)),
            button(REDO, false, move || video_undo_redo(d, false)),
            button(VS_TZOOM_OUT, false, move || {
                let next: f32 = (d.extras.timeline_zoom.get_untracked() * 0.75).clamp(0.5, 8.0);
                let _: bool = d.extras.timeline_zoom.set(next);
            }),
            button(VS_TZOOM_IN, false, move || {
                let next: f32 = (d.extras.timeline_zoom.get_untracked() * 1.35).clamp(0.5, 8.0);
                let _: bool = d.extras.timeline_zoom.set(next);
            }),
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
        timeline_body,
    ])
}

/// Seeks the timeline playhead from a pointer position and optionally selects a clicked clip.
///
/// # Arguments
///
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
    let (win_start, win_span): (f64, f64) = timeline_window(d, dur);
    let target_t: f64 = (win_start + frac * win_span).clamp(0.0, dur);
    if select_clip && py >= b.get_y() + VS_RULER_H {
        let vtracks: &[VideoTrack] = vs.get_project().get_video_tracks();
        let lane_idx: usize = ((py - (b.get_y() + VS_RULER_H)).max(0.0) / VS_LANE_H) as usize;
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

/// Splits the active clip (or any clip spanning the playhead) at the current timeline playhead.
///
/// # Arguments
///
/// - `Desk` - Active editor signals.
pub(crate) fn split_selected_clip(d: Desk) {
    let mut vs: VideoSession = d.extras.video.get_untracked();
    let t: f64 = vs.get_project().get_playhead_sec();
    let cur: u64 = resolve_selected_clip(d);
    let clip_id: u64 = if cur != 0
        && vs.find_clip(cur).is_some_and(|c: &VideoClip| {
            t > c.get_timeline_start_sec() + 0.01 && t < c.timeline_end_sec() - 0.01
        }) {
        cur
    } else {
        vs.get_project()
            .get_video_tracks()
            .iter()
            .flat_map(|tr: &VideoTrack| tr.get_clips().iter())
            .find(|c: &&VideoClip| {
                t > c.get_timeline_start_sec() + 0.01 && t < c.timeline_end_sec() - 0.01
            })
            .map_or(cur, |c: &VideoClip| c.get_id())
    };
    if clip_id == 0 {
        d.message(VS_STATUS_NO_CLIP);
        return;
    }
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
        refresh_video_frame_sync(d);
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
        for (ti, track) in vs.get_project().get_video_tracks().iter().enumerate() {
            let track_tag: String = if track.get_adjustment_track() {
                VS_TRACK_ADJ_BADGE.to_owned()
            } else {
                format!("V{}", ti + 1)
            };
            for clip in track.get_clips() {
                let cid: u64 = clip.get_id();
                let caption: String = format!(
                    "{track_tag} · #{} {} ({:.1}s–{:.1}s)",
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
                let start: f64 =
                    next_free_track_start(&vs, tid, vs.get_project().get_playhead_sec());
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
                let start: f64 =
                    next_free_track_start(&vs, tid, vs.get_project().get_playhead_sec());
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
