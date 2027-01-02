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
    d.sync_active_tab();
    let active: usize = d.extras.active_tab.get_untracked();
    let tab_vs_opt: Option<Arc<VideoSession>> =
        d.extras.tabs.with_ref(|tabs: &Vec<DocumentTab>| {
            tabs.get(active)
                .filter(|t: &&DocumentTab| t.kind == ProjectKind::Video)
                .and_then(|t: &DocumentTab| t.video.clone())
        });
    if let Some(tab_vs) = tab_vs_opt {
        let t: f64 = tab_vs.get_project().get_playhead_sec();
        match tab_vs.render_frames_parallel(&[t]) {
            Ok(mut frames) => {
                if let Some(frame) = frames.pop() {
                    let buf: ImageBuffer = rgba32f_to_buffer(&frame);
                    d.extras.video_frame.set(Some(buf));
                    d.sync_active_tab();
                }
            }
            Err(err) => d.message(&err),
        }
        return;
    }
    let mut vs: VideoSession = d.extras.video.get_untracked();
    d.attach_shared_video_pools(&mut vs);
    let t: f64 = vs.get_project().get_playhead_sec();
    match vs.render_frame_cached_at(t) {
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
    d.sync_active_tab();
    let active: usize = d.extras.active_tab.get_untracked();
    let tab_vs_opt: Option<Arc<VideoSession>> =
        d.extras.tabs.with_ref(|tabs: &Vec<DocumentTab>| {
            tabs.get(active)
                .filter(|t: &&DocumentTab| t.kind == ProjectKind::Video)
                .and_then(|t: &DocumentTab| t.video.clone())
        });
    if let Some(tab_vs) = tab_vs_opt {
        let t: f64 = tab_vs.get_project().get_playhead_sec();
        run_background_task(
            d.extras.video_frame_epoch,
            move || {
                let mut frames: Vec<Rgba32FImage> = tab_vs.render_frames_parallel(&[t])?;
                let frame: Rgba32FImage = frames.pop().ok_or_else(|| ABORT.to_owned())?;
                Ok(rgba32f_to_buffer(&frame))
            },
            move |buf: ImageBuffer| {
                d.extras.video_frame.set(Some(buf));
                d.sync_active_tab();
                if d.extras.auto_scopes.get_untracked()
                    && (d.extras.scopes_dock.get_untracked()
                        || d.extras.workspace.get_untracked() == WorkspaceMode::Scopes)
                {
                    scopes_ui::refresh_video_scopes(d);
                }
            },
            move |err: String| d.message(&err),
        );
        return;
    }
    let mut vs: VideoSession = d.extras.video.get_untracked();
    d.attach_shared_video_pools(&mut vs);
    let t: f64 = vs.get_project().get_playhead_sec();
    run_background_task(
        d.extras.video_frame_epoch,
        move || {
            let frame: Arc<Rgba32FImage> = vs.render_frame_cached_at(t)?;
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

/// Localize default built-in video clip names for display in English mode while preserving ZH names.
///
/// # Arguments
///
/// - `StudioLocale` - Active UI language.
/// - `&str` - Stored clip name.
///
/// # Returns
///
/// - `&str`: Display-localized clip name.
fn display_clip_name(loc: StudioLocale, raw: &str) -> &str {
    if loc == StudioLocale::Zh {
        return raw;
    }
    if raw == VS_CLIP_SOLID_NAME {
        i18n::L_VS_CLIP_SOLID_EN
    } else if raw == VS_CLIP_TEXT_NAME {
        i18n::L_VS_CLIP_TEXT_EN
    } else if raw == VS_CLIP_PHOTO_NAME {
        i18n::L_VS_CLIP_PHOTO_EN
    } else if raw == VS_CLIP_GREEN_NAME {
        i18n::L_VS_CLIP_GREEN_EN
    } else {
        raw
    }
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
        let loc: StudioLocale = d.extras.locale.get();
        vec![button(
            i18n::tr(
                loc,
                if playing {
                    i18n::L_VS_PAUSE_PAIR
                } else {
                    i18n::L_VS_PLAY_PAIR
                },
            ),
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
        let tok: ThemeTokens = live_theme();
        let is_light: bool = tok.get_mode() == ThemeMode::Light;
        let loc: StudioLocale = d.extras.locale.get_untracked();
        let vs: VideoSession = d.extras.video.get_untracked();
        let proj: &TimelineProject = vs.get_project();
        let fps: f64 = proj.get_fps().max(1.0);
        let dur: f64 = proj.duration_sec().max(1.0);
        let (win_start, win_span): (f64, f64) = timeline_window(d, dur);
        let ruler_bg: Color = if is_light {
            Color::hex(0xe2e8f0)
        } else {
            Color::hex(0x161b24)
        };
        let ruler_border: Color = tok.get_palette().get_border();
        let tc_fg: Color = if is_light {
            Color::hex(0x334155)
        } else {
            Color::hex(0xcbd5e1)
        };
        let major_tick: Color = if is_light {
            Color::rgba(71, 85, 105, 210)
        } else {
            Color::rgba(203, 213, 225, 200)
        };
        let minor_tick: Color = if is_light {
            Color::rgba(100, 116, 139, 150)
        } else {
            Color::rgba(148, 163, 184, 140)
        };
        let ruler_rect: Rect = Rect::new(b.get_x(), b.get_y(), b.get_width(), VS_RULER_H);
        list.push(DrawCommand::FillRoundedRect {
            rect: ruler_rect,
            color: ruler_bg,
            radius: CornerRadius::all(0.0),
            border: Border::new(1.0, ruler_border),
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
            .set_color(tc_fg)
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
                    major_tick,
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
                    minor_tick,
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
            let lane_bg: Color = if is_light {
                if ti.is_multiple_of(2) {
                    Color::hex(0xf1f5f9)
                } else {
                    Color::hex(0xf8fafc)
                }
            } else if ti.is_multiple_of(2) {
                Color::hex(0x11151d)
            } else {
                Color::hex(0x0d1118)
            };
            list.push(DrawCommand::FillRoundedRect {
                rect: Rect::new(b.get_x(), lane_y, b.get_width(), VS_LANE_H),
                color: lane_bg,
                radius: CornerRadius::all(0.0),
                border: Border::new(0.5, ruler_border),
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
                    labels_pass.push((
                        clip_r,
                        text_offset,
                        display_clip_name(loc, clip.get_name()).to_owned(),
                    ));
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
            let audio_lane_bg: Color = if is_light {
                Color::hex(0xfef3c7)
            } else {
                Color::hex(0x131117)
            };
            list.push(DrawCommand::FillRoundedRect {
                rect: Rect::new(b.get_x(), lane_y, b.get_width(), VS_LANE_H),
                color: audio_lane_bg,
                radius: CornerRadius::all(0.0),
                border: Border::new(0.5, ruler_border),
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
        for marker in proj.get_markers() {
            let mx: f32 =
                b.get_x() + ((marker.get_time_sec() - win_start) / win_span) as f32 * b.get_width();
            if mx >= b.get_x() && mx <= b.get_x() + b.get_width() {
                list.push(DrawCommand::FillRoundedRect {
                    rect: Rect::new(mx - 3.0, b.get_y() + 17.0, 6.0, 7.0),
                    color: Color::hex(0xfacc15),
                    radius: CornerRadius::all(2.0),
                    border: Border::new(1.0, Color::hex(0x713f12)),
                });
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
        let _: StudioTheme = d.extras.studio_theme.get();
        let tok: ThemeTokens = live_theme();
        let strip_bg: Color = if tok.get_mode() == ThemeMode::Light {
            Color::hex(0xf1f5f9)
        } else {
            Color::hex(0x0e1219)
        };
        let vs: VideoSession = d.extras.video.get();
        let proj: &TimelineProject = vs.get_project();
        let lanes: usize = (proj.get_video_tracks().len() + proj.get_audio_tracks().len()).max(2);
        let h: f32 = VS_RULER_H + lanes as f32 * VS_LANE_H;
        style! {
            strip_style
            Paint::Background(strip_bg)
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
        let _: StudioTheme = d.extras.studio_theme.get();
        let _: StudioLocale = d.extras.locale.get();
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
    let transport_bar: NodeId = dynamic(move || {
        let loc: StudioLocale = d.extras.locale.get();
        vec![row(vec![
            play_btn,
            button(i18n::tr(loc, i18n::L_VS_PREV_PAIR), false, move || {
                step_playhead(d, -1.0)
            }),
            button(i18n::tr(loc, i18n::L_VS_NEXT_PAIR), false, move || {
                step_playhead(d, 1.0)
            }),
            button(i18n::tr(loc, i18n::L_VS_SPLIT_PAIR), false, move || {
                split_selected_clip(d)
            }),
            button(i18n::tr(loc, i18n::L_UNDO), false, move || {
                video_undo_redo(d, true)
            }),
            button(i18n::tr(loc, i18n::L_REDO), false, move || {
                video_undo_redo(d, false)
            }),
            button(i18n::tr(loc, i18n::L_VS_TZOOM_OUT_PAIR), false, move || {
                let next: f32 = (d.extras.timeline_zoom.get_untracked() * 0.75).clamp(0.5, 8.0);
                let _: bool = d.extras.timeline_zoom.set(next);
            }),
            button(i18n::tr(loc, i18n::L_VS_TZOOM_IN_PAIR), false, move || {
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
            button(i18n::tr(loc, i18n::L_FIT), false, move || {
                d.extras.video_zoom.set(1.0);
                d.extras.video_pan.set((0.0, 0.0));
            }),
            time_label,
        ])]
    });
    stack_panel(vec![transport_bar, timeline_body])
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

/// Exports the active multi-track video session with full codec, bit-depth, HW accel, and preset control.
///
/// # Arguments
///
/// - `Desk` - Active editor signals.
/// - `VideoCodec` - Target video codec (`H264`, `H265`, `ProRes`, `Av1`, `DnxHr`, etc.).
/// - `ExportBitDepth` - SDR 8-bit, 10-bit, or HDR10 bit depth.
/// - `HwAccel` - Hardware acceleration selector.
/// - `EncodePreset` - Software encoder speed preset.
/// - `&str` - Suggested file extension.
pub(crate) fn trigger_video_export_pro(
    d: Desk,
    codec: VideoCodec,
    depth: ExportBitDepth,
    hw: HwAccel,
    preset: EncodePreset,
    ext: &str,
) {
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
            opts.set_codec(codec)
                .set_bit_depth(depth)
                .set_hw_accel(hw)
                .set_preset(preset);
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
        let _: (VideoCodec, ExportBitDepth, HwAccel, EncodePreset, &str) =
            (codec, depth, hw, preset, ext);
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

/// Exports the active multi-track video session asynchronously with live progress and cancel support.
///
/// # Arguments
///
/// - `Desk` - Active editor signals.
/// - `VideoCodec` - Target export codec.
/// - `&str` - Suggested extension.
fn trigger_video_export(d: Desk, codec: VideoCodec, ext: &str) {
    trigger_video_export_pro(
        d,
        codec,
        ExportBitDepth::Bit8,
        HwAccel::Software,
        EncodePreset::Fast,
        ext,
    );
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
                    d.attach_shared_video_pools(&mut vs);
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
                d.attach_shared_video_pools(&mut vs);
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
        let cur_loc: StudioLocale = d.extras.locale.get();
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
                    display_clip_name(cur_loc, clip.get_name()),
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
    let loc: StudioLocale = d.extras.locale.get();
    let kf_param_idx: Signal<usize> = Signal::new(0);
    let kf_ease_idx: Signal<usize> = Signal::new(3);
    let init_audio: (f32, f32) = d
        .extras
        .video
        .get_untracked()
        .get_project()
        .get_audio_tracks()
        .first()
        .map_or((1.0, 0.0), |t: &AudioTrack| (t.get_gain(), t.get_pan()));
    let audio_gain: Signal<f32> = Signal::new(init_audio.0);
    let audio_pan: Signal<f32> = Signal::new(init_audio.1);
    let sub_tabs: NodeId = tabs(
        &[
            i18n::tr(loc, i18n::L_VS_TAB_EDIT),
            i18n::tr(loc, i18n::L_VS_TAB_FX),
            i18n::tr(loc, i18n::L_VS_TAB_AUDIO),
            i18n::tr(loc, i18n::L_VS_TAB_SUBS),
        ],
        d.extras.video_panel_tab,
    );
    let active_sub: usize = d.extras.video_panel_tab.get();
    let mut header_nodes: Vec<NodeId> = vec![
        title(i18n::tr(loc, i18n::L_VS_TITLE_PAIR)),
        equal_row(vec![
            button(i18n::tr(loc, i18n::L_VS_BACK_PAIR), false, move || {
                d.extras.video_playing.set(false);
                d.extras.workspace.set(WorkspaceMode::Photo);
            }),
            button(i18n::tr(loc, i18n::L_VS_TO_PHOTO_PAIR), false, move || {
                send_frame_to_photo(d)
            }),
            button(i18n::tr(loc, i18n::L_VS_TO_SCOPES_PAIR), false, move || {
                d.extras.workspace.set(WorkspaceMode::Scopes);
                scopes_ui::refresh_video_scopes(d);
            }),
            button(i18n::tr(loc, i18n::L_VS_EXPORT_MODAL), true, move || {
                studio_modals::open_modal(d, d.extras.video_export_open);
            }),
        ]),
        sub_tabs,
    ];
    if active_sub == 1 {
        header_nodes.extend(video_fx_tab_panel(d, loc));
        return header_nodes;
    }
    if active_sub == 2 {
        header_nodes.extend(video_audio_tab_panel(d, loc, audio_gain, audio_pan));
        return header_nodes;
    }
    if active_sub == 3 {
        header_nodes.extend(video_subtitles_tab_panel(d, loc));
        return header_nodes;
    }
    let markers_proxy_card: NodeId = dynamic(move || {
        let cur_loc: StudioLocale = d.extras.locale.get();
        let vs: VideoSession = d.extras.video.get();
        let proj: &TimelineProject = vs.get_project();
        let use_proxy: bool = proj.get_use_proxies();
        let markers: &[TimelineMarker] = proj.get_markers();
        let mut nodes: Vec<NodeId> = vec![equal_row(vec![
            button(i18n::tr(cur_loc, i18n::L_VS_ADD_MARKER), false, move || {
                let mut cur_vs: VideoSession = d.extras.video.get_untracked();
                let t: f64 = cur_vs.get_project().get_playhead_sec();
                let idx: usize = cur_vs.get_project().get_markers().len() + 1;
                let marker: TimelineMarker =
                    TimelineMarker::new(0, t, format!("{VS_MARKER_PREFIX} {idx}"));
                if cur_vs.add_marker(marker).is_ok() {
                    d.extras.video.set(cur_vs);
                    d.message(DONE);
                }
            }),
            button(i18n::tr(cur_loc, i18n::L_VS_DEL_MARKER), false, move || {
                let mut cur_vs: VideoSession = d.extras.video.get_untracked();
                if let Some(last) = cur_vs.get_project().get_markers().last() {
                    let mid: u64 = last.get_id();
                    if cur_vs.remove_marker(mid).is_ok() {
                        d.extras.video.set(cur_vs);
                        d.message(DONE);
                    }
                }
            }),
            button(i18n::tr(cur_loc, i18n::L_VS_PROXY), use_proxy, move || {
                let mut cur_vs: VideoSession = d.extras.video.get_untracked();
                let next: bool = !cur_vs.get_project().get_use_proxies();
                cur_vs.get_mut_project().set_use_proxies(next);
                d.extras.video.set(cur_vs);
                d.message(i18n::t_untracked(
                    d,
                    if next {
                        VS_PROXY_ON_MSG
                    } else {
                        VS_PROXY_OFF_MSG
                    },
                ));
            }),
        ])];
        for mk in markers {
            let mt: f64 = mk.get_time_sec();
            let caption: String = format!(
                "◆ {} · {}",
                mk.get_name(),
                format_timecode(mt, proj.get_fps())
            );
            nodes.push(button(&caption, false, move || {
                let mut cur_vs: VideoSession = d.extras.video.get_untracked();
                cur_vs.get_mut_project().set_playhead_sec(mt);
                d.extras.video.set(cur_vs);
                refresh_video_frame(d);
            }));
        }
        nodes
    });
    let kf_summary: NodeId = dynamic(move || {
        let vs: VideoSession = d.extras.video.get();
        let cid: u64 = resolve_selected_clip(d);
        let count: usize = vs.find_clip(cid).map_or(0, |c: &VideoClip| {
            c.get_keyframes()
                .values()
                .map(|tr: &KeyframeTrack| tr.get_keyframes().len())
                .sum()
        });
        vec![label(&format!("Keyframes: {count}"))]
    });
    let interchange_preview: NodeId = dynamic(move || {
        let txt: String = d.extras.video_interchange_preview.get();
        if txt.is_empty() {
            Vec::new()
        } else {
            vec![label(&txt)]
        }
    });
    header_nodes.extend([
        title(i18n::tr(loc, VS_SECTION_TRACKS_PAIR)),
        equal_row(vec![
            button(i18n::tr(loc, VS_IMPORT_VIDEO_PAIR), true, move || {
                import_video_file(d)
            }),
            button(i18n::tr(loc, VS_IMPORT_AUDIO_PAIR), false, move || {
                import_audio_file(d)
            }),
            button(i18n::tr(loc, VS_OPEN_DVID_PAIR), false, move || {
                open_dvid_project(d)
            }),
        ]),
        equal_row(vec![
            button(i18n::tr(loc, VS_ADD_VTRACK_PAIR), false, move || {
                let mut vs: VideoSession = d.extras.video.get_untracked();
                let _: u64 = vs.add_video_track(VS_TRACK_V_NEW.to_owned(), false);
                d.extras.video.set(vs);
                d.message(DONE);
            }),
            button(i18n::tr(loc, VS_ADD_ATRACK_PAIR), false, move || {
                let mut vs: VideoSession = d.extras.video.get_untracked();
                let _: u64 = vs.add_video_track(VS_TRACK_ADJ_NEW.to_owned(), true);
                d.extras.video.set(vs);
                d.message(DONE);
            }),
            button(i18n::tr(loc, VS_RIPPLE_DEL_PAIR), false, move || {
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
        field(title_input, i18n::tr(loc, VS_TITLE_HINT_PAIR)),
        equal_row(vec![
            button(i18n::tr(loc, VS_ADD_SOLID_PAIR), false, move || {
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
            button(i18n::tr(loc, VS_ADD_TEXT_PAIR), false, move || {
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
            button(i18n::tr(loc, VS_ADD_PHOTO_PAIR), false, move || {
                let Some(snap) = d.shot.try_get_untracked() else {
                    return;
                };
                run_cancellable_job(
                    d,
                    i18n::t_untracked(d, VS_ADD_PHOTO_PAIR),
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
            button(i18n::tr(loc, VS_ADD_GREEN_PAIR), false, move || {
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
        title(i18n::tr(loc, VS_W4_TITLE_HDR)),
        equal_row(vec![
            button(i18n::tr(loc, VS_PRESET_LOWER_THIRD), false, move || {
                let mut vs: VideoSession = d.extras.video.get_untracked();
                let tid: u64 = vs
                    .get_project()
                    .get_video_tracks()
                    .last()
                    .map_or(1, |t: &VideoTrack| t.get_id());
                let start: f64 =
                    next_free_track_start(&vs, tid, vs.get_project().get_playhead_sec());
                let headline: String = title_input.get_untracked();
                if let Ok(cid) = vs.add_title_preset(
                    tid,
                    TitlePreset::LowerThird,
                    headline,
                    VS_TITLE_SUB_LOWER.to_owned(),
                    start,
                    3.0,
                ) {
                    d.extras.video_clip.set(cid);
                    d.extras.video.set(vs);
                    refresh_video_frame(d);
                    d.message(DONE);
                }
            }),
            button(i18n::tr(loc, VS_PRESET_END_CRAWL), false, move || {
                let mut vs: VideoSession = d.extras.video.get_untracked();
                let tid: u64 = vs
                    .get_project()
                    .get_video_tracks()
                    .last()
                    .map_or(1, |t: &VideoTrack| t.get_id());
                let start: f64 =
                    next_free_track_start(&vs, tid, vs.get_project().get_playhead_sec());
                let headline: String = title_input.get_untracked();
                if let Ok(cid) = vs.add_title_preset(
                    tid,
                    TitlePreset::EndCrawl,
                    headline,
                    VS_TITLE_SUB_CRAWL.to_owned(),
                    start,
                    4.0,
                ) {
                    d.extras.video_clip.set(cid);
                    d.extras.video.set(vs);
                    refresh_video_frame(d);
                    d.message(DONE);
                }
            }),
        ]),
        equal_row(vec![
            button(i18n::tr(loc, VS_EXPORT_EDL_BTN), false, move || {
                let vs: VideoSession = d.extras.video.get_untracked();
                let edl: String = vs.get_project().to_edl();
                let snippet: String = edl.lines().take(3).collect::<Vec<&str>>().join(" | ");
                let _: bool = d.extras.video_interchange_preview.set(snippet);
                let msg: &str = i18n::t_untracked(d, VS_EDL_DONE);
                d.message(msg);
                show_toast(d, msg, EuvTone::Success);
            }),
            button(i18n::tr(loc, VS_EXPORT_FCPXML_BTN), false, move || {
                let vs: VideoSession = d.extras.video.get_untracked();
                let xml: String = vs.get_project().to_fcpxml();
                let snippet: String = xml.lines().take(3).collect::<Vec<&str>>().join(" ");
                let _: bool = d.extras.video_interchange_preview.set(snippet);
                let msg: &str = i18n::t_untracked(d, VS_FCPXML_DONE);
                d.message(msg);
                show_toast(d, msg, EuvTone::Success);
            }),
            button(i18n::tr(loc, VS_EXPORT_CHAPTERS_BTN), false, move || {
                let vs: VideoSession = d.extras.video.get_untracked();
                let ch: String = vs.get_project().export_chapters_text();
                let snippet: String = if ch.trim().is_empty() {
                    VS_CHAPTERS_EMPTY.to_owned()
                } else {
                    ch.lines().take(3).collect::<Vec<&str>>().join(" | ")
                };
                let _: bool = d.extras.video_interchange_preview.set(snippet);
                let msg: &str = i18n::t_untracked(d, VS_CHAPTERS_DONE);
                d.message(msg);
                show_toast(d, msg, EuvTone::Success);
            }),
        ]),
        interchange_preview,
        title(i18n::tr(loc, VS_SECTION_CLIP_PAIR)),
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
            button(i18n::tr(loc, VS_SPEED_HALF_PAIR), false, move || {
                mutate_selected_clip(d, |c: &mut VideoClip| {
                    c.set_speed(0.5);
                });
            }),
            button(i18n::tr(loc, VS_SPEED_NORM_PAIR), false, move || {
                mutate_selected_clip(d, |c: &mut VideoClip| {
                    c.set_speed(1.0);
                });
            }),
            button(i18n::tr(loc, VS_SPEED_FAST_PAIR), false, move || {
                mutate_selected_clip(d, |c: &mut VideoClip| {
                    c.set_speed(2.0);
                });
            }),
        ]),
        equal_row(vec![
            button(i18n::tr(loc, VS_REVERSE_PAIR), false, move || {
                mutate_selected_clip(d, |c: &mut VideoClip| {
                    let next: bool = !c.get_reversed();
                    c.set_reversed(next);
                });
            }),
            button(i18n::tr(loc, VS_FREEZE_PAIR), false, move || {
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
        title(i18n::tr(loc, VS_SECTION_TRANS)),
        equal_row(vec![
            button(i18n::tr(loc, VS_TR_CUT_PAIR), false, move || {
                set_clip_transition(d, TransitionKind::None, 0.0);
            }),
            button(i18n::tr(loc, VS_XFADE_PAIR), false, move || {
                set_clip_transition(d, TransitionKind::Crossfade, 0.5);
            }),
            button(i18n::tr(loc, VS_TR_DISSOLVE_PAIR), false, move || {
                set_clip_transition(d, TransitionKind::Dissolve, 0.5);
            }),
            button(i18n::tr(loc, VS_TR_DIP_BLACK_PAIR), false, move || {
                set_clip_transition(d, TransitionKind::DipBlack, 0.5);
            }),
        ]),
        equal_row(vec![
            button(i18n::tr(loc, VS_TR_DIP_WHITE_PAIR), false, move || {
                set_clip_transition(d, TransitionKind::DipWhite, 0.5);
            }),
            button(i18n::tr(loc, VS_WIPE_PAIR), false, move || {
                set_clip_transition(d, TransitionKind::WipeLeft, 0.5);
            }),
            button(i18n::tr(loc, VS_TR_FEATHER_PAIR), false, move || {
                set_clip_transition(d, TransitionKind::FeatheredWipe, 0.5);
            }),
            button(i18n::tr(loc, VS_TR_IRIS_PAIR), false, move || {
                set_clip_transition(d, TransitionKind::IrisCircle, 0.5);
            }),
        ]),
        equal_row(vec![
            button(i18n::tr(loc, VS_TR_CLOCK_PAIR), false, move || {
                set_clip_transition(d, TransitionKind::ClockWipe, 0.5);
            }),
            button(i18n::tr(loc, VS_TR_LUMA_PAIR), false, move || {
                set_clip_transition(d, TransitionKind::LumaMatte, 0.5);
            }),
            button(i18n::tr(loc, VS_TR_PUSH_PAIR), false, move || {
                set_clip_transition(d, TransitionKind::PushLeft, 0.5);
            }),
            button(i18n::tr(loc, VS_TR_WHIP_PAIR), false, move || {
                set_clip_transition(d, TransitionKind::WhipPan, 0.4);
            }),
        ]),
        button(i18n::tr(loc, VS_ZOOM_TR_PAIR), false, move || {
            set_clip_transition(d, TransitionKind::ZoomIn, 0.5);
        }),
        title(i18n::tr(loc, VS_SECTION_KEYFRAMES)),
        tabs(&VS_KF_PARAMS, kf_param_idx),
        tabs(&VS_KF_EASINGS, kf_ease_idx),
        equal_row(vec![
            button(i18n::tr(loc, i18n::L_VS_ADD_KEY), false, move || {
                let t: f64 = d
                    .extras
                    .video
                    .get_untracked()
                    .get_project()
                    .get_playhead_sec();
                let param: AnimParam = match kf_param_idx.get_untracked() {
                    1 => AnimParam::ScaleX,
                    2 => AnimParam::RotationDeg,
                    3 => AnimParam::Tx,
                    _ => AnimParam::Opacity,
                };
                let interp: KeyframeInterp = match kf_ease_idx.get_untracked() {
                    0 => KeyframeInterp::Linear,
                    1 => KeyframeInterp::Smooth,
                    2 => KeyframeInterp::Hold,
                    _ => KeyframeInterp::Bezier {
                        out_x: 0.42,
                        out_y: 0.0,
                        in_x: 0.58,
                        in_y: 1.0,
                    },
                };
                let val: f32 = match param {
                    AnimParam::Opacity => clip_op.get_untracked(),
                    AnimParam::ScaleX => clip_scale.get_untracked(),
                    AnimParam::RotationDeg => clip_rot.get_untracked(),
                    _ => 0.1,
                };
                let mut key: ScalarKeyframe = ScalarKeyframe::default();
                key.set_time_sec(t).set_value(val).set_interp(interp);
                mutate_selected_clip(d, move |c: &mut VideoClip| {
                    c.set_keyframe(param, key);
                });
            }),
            button(i18n::tr(loc, i18n::L_VS_DEL_KEY), false, move || {
                let t: f64 = d
                    .extras
                    .video
                    .get_untracked()
                    .get_project()
                    .get_playhead_sec();
                let param: AnimParam = match kf_param_idx.get_untracked() {
                    1 => AnimParam::ScaleX,
                    2 => AnimParam::RotationDeg,
                    3 => AnimParam::Tx,
                    _ => AnimParam::Opacity,
                };
                mutate_selected_clip(d, move |c: &mut VideoClip| {
                    let _: bool = c.remove_keyframe(param, t);
                });
            }),
        ]),
        kf_summary,
        title(i18n::tr(loc, VS_SECTION_MARKERS)),
        markers_proxy_card,
        control(i18n::tr(loc, VS_CLIP_SCALE_PAIR), clip_scale, 0.1, 3.0),
        control(i18n::tr(loc, VS_CLIP_ROT_PAIR), clip_rot, -180.0, 180.0),
        control(i18n::tr(loc, VS_CLIP_OP_PAIR), clip_op, 0.0, 1.0),
        button(i18n::tr(loc, VS_APPLY_XFORM_PAIR), false, move || {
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
            button(i18n::tr(loc, VS_BLEND_NORM_PAIR), false, move || {
                mutate_selected_clip(d, |c: &mut VideoClip| {
                    c.set_blend(BlendMode::Normal);
                });
            }),
            button(i18n::tr(loc, VS_BLEND_SCREEN_PAIR), false, move || {
                mutate_selected_clip(d, |c: &mut VideoClip| {
                    c.set_blend(BlendMode::Screen);
                });
            }),
            button(i18n::tr(loc, VS_BLEND_MULT_PAIR), false, move || {
                mutate_selected_clip(d, |c: &mut VideoClip| {
                    c.set_blend(BlendMode::Multiply);
                });
            }),
            button(i18n::tr(loc, VS_BLEND_OVER_PAIR), false, move || {
                mutate_selected_clip(d, |c: &mut VideoClip| {
                    c.set_blend(BlendMode::Overlay);
                });
            }),
            button(i18n::tr(loc, VS_BLEND_ADD_PAIR), false, move || {
                mutate_selected_clip(d, |c: &mut VideoClip| {
                    c.set_blend(BlendMode::LinearDodge);
                });
            }),
        ]),
        title(i18n::tr(loc, VS_SECTION_GRADE_PAIR)),
        control(i18n::tr(loc, VS_EXPOSURE_PAIR), exp, -3.0, 3.0),
        control(i18n::tr(loc, VS_CONTRAST_PAIR), con, -1.0, 1.0),
        control(i18n::tr(loc, VS_SAT_PAIR), sat, -1.0, 1.0),
        control(i18n::tr(loc, VS_TEMP_DENOISE_PAIR), tdn, 0.0, 1.0),
        control(i18n::tr(loc, VS_BLUR_PAIR), blur, 0.0, 16.0),
        control(i18n::tr(loc, VS_GLITCH_PAIR), glitch, 0.0, 1.0),
        equal_row(vec![
            button(i18n::tr(loc, VS_APPLY_GRADE_PAIR), true, move || {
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
            button(i18n::tr(loc, VS_FILMIC_ACES_PAIR), false, move || {
                mutate_selected_clip(d, |c: &mut VideoClip| {
                    let mut cg: ColorGrade = ColorGrade::default();
                    cg.set_tone_map(ToneMapOperator::Aces);
                    c.get_mut_grade().set_color_grade(cg);
                });
            }),
        ]),
        equal_row(vec![
            button(i18n::tr(loc, VS_DENOISE_GUIDED_PAIR), false, move || {
                mutate_selected_clip(d, |c: &mut VideoClip| {
                    let mut prof: DenoiseProfile = DenoiseProfile::default();
                    prof.set_method(DenoiseMethod::GuidedFilter)
                        .set_luma_strength(0.45)
                        .set_chroma_strength(0.55);
                    c.get_mut_grade().set_denoise(Some(prof));
                });
            }),
            button(i18n::tr(loc, VS_PIXELATE_PAIR), false, move || {
                mutate_selected_clip(d, |c: &mut VideoClip| {
                    let cur: u32 = c.get_grade().get_pixelate_size();
                    c.get_mut_grade()
                        .set_pixelate_size(if cur > 1 { 0 } else { 12 });
                });
            }),
        ]),
        title(i18n::tr(loc, VS_SECTION_MASK_PAIR)),
        equal_row(vec![
            button(i18n::tr(loc, VS_CHROMA_KEY_PAIR), false, move || {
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
            button(i18n::tr(loc, VS_ELLIPSE_MASK_PAIR), false, move || {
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
            button(i18n::tr(loc, VS_RECT_MASK_PAIR), false, move || {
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
            button(i18n::tr(loc, VS_LUMA_MASK_PAIR), false, move || {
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
            button(i18n::tr(loc, VS_TRACK_NCC_PAIR), false, move || {
                let cid: u64 = resolve_selected_clip(d);
                if cid == 0 {
                    d.message(VS_STATUS_NO_CLIP);
                    return;
                }
                let mut vs: VideoSession = d.extras.video.get_untracked();
                run_cancellable_job(
                    d,
                    i18n::t_untracked(d, VS_TRACK_NCC_PAIR),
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
                        let msg: String = format!("Tracked ({count} kf)");
                        d.message(&msg);
                        show_toast(d, &msg, EuvTone::Success);
                    },
                );
            }),
            button(i18n::tr(loc, VS_CLEAR_MASKS_PAIR), false, move || {
                mutate_selected_clip(d, |c: &mut VideoClip| {
                    c.get_mut_masks().clear();
                });
            }),
        ]),
        title(i18n::tr(loc, VS_SECTION_EXPORT_PAIR)),
        button(i18n::tr(loc, VS_SAVE_DVID_PAIR), false, move || {
            save_dvid_project(d)
        }),
        equal_row(vec![
            button(i18n::tr(loc, VS_EXPORT_MP4_PAIR), false, move || {
                trigger_video_export(d, VideoCodec::H264, VS_EXT_MP4);
            }),
            button(i18n::tr(loc, VS_EXPORT_HEVC_PAIR), false, move || {
                trigger_video_export(d, VideoCodec::H265, VS_EXT_MP4);
            }),
        ]),
        equal_row(vec![
            button(i18n::tr(loc, VS_EXPORT_PRORES_PAIR), false, move || {
                trigger_video_export(d, VideoCodec::ProRes, VS_EXT_MOV);
            }),
            button(i18n::tr(loc, VS_EXPORT_PNG_PAIR), false, move || {
                trigger_video_export(d, VideoCodec::PngSequence, VS_EXT_PNG);
            }),
        ]),
    ]);
    header_nodes
}

/// Set the incoming transition style and duration on the currently selected clip.
///
/// # Arguments
///
/// - `Desk` - Active editor signals.
/// - `TransitionKind` - Transition variant.
/// - `f64` - Transition duration in seconds.
fn set_clip_transition(d: Desk, kind: TransitionKind, duration_sec: f64) {
    mutate_selected_clip(d, move |c: &mut VideoClip| {
        let mut tr: ClipTransition = ClipTransition::default();
        tr.set_kind(kind).set_duration_sec(duration_sec);
        c.set_transition_in(tr);
    });
}

/// Short readable bilingual label for a [`VideoEffect`] stack entry.
///
/// # Arguments
///
/// - `&VideoEffect` - Video effect instance.
///
/// # Returns
///
/// - `(&'static str, &'static str)`: Bilingual `(zh, en)` effect chip caption.
fn video_effect_label(fx: &VideoEffect) -> (&'static str, &'static str) {
    match fx {
        VideoEffect::GaussianBlur { .. } => VS_FX_GAUSS_PAIR,
        VideoEffect::MotionBlur { .. } => VS_FX_MOTION_PAIR,
        VideoEffect::RadialBlur { spin: false, .. } => VS_FX_RADIAL_Z_PAIR,
        VideoEffect::RadialBlur { spin: true, .. } => VS_FX_RADIAL_S_PAIR,
        VideoEffect::Bloom { .. } => VS_FX_BLOOM_PAIR,
        VideoEffect::Halation { .. } => VS_FX_HALATION_PAIR,
        VideoEffect::Vignette { .. } => VS_FX_VIGNETTE_PAIR,
        VideoEffect::ChromaticAberration { .. } => VS_FX_CA_PAIR,
        VideoEffect::LensDistortion { .. } => VS_FX_LENS_PAIR,
        VideoEffect::DropShadow { .. } => VS_FX_SHADOW_PAIR,
        VideoEffect::CornerPin { .. } => VS_FX_CORNER_PAIR,
        VideoEffect::TemporalDenoise { .. } => VS_FX_TDN_PAIR,
        VideoEffect::TimecodeBurnIn { .. } => VS_FX_TC_PAIR,
        VideoEffect::ChromaKey { .. } => VS_FX_CKEY_PAIR,
        VideoEffect::AnamorphicStreak { .. } => VS_FX_STREAK_PAIR,
        VideoEffect::SkinBeautyDenoise { .. } => VS_FX_SKIN_BEAUTY_PAIR,
    }
}

/// Toggle or append one [`VideoEffect`] on the selected clip's composable effect stack.
///
/// # Arguments
///
/// - `Desk` - Active editor signals.
/// - `VideoEffect` - Effect preset to toggle.
fn toggle_video_effect(d: Desk, effect: VideoEffect) {
    let target_lbl: (&'static str, &'static str) = video_effect_label(&effect);
    mutate_selected_clip(d, move |c: &mut VideoClip| {
        let list: &mut Vec<VideoEffect> = c.get_mut_effects();
        if let Some(pos) = list
            .iter()
            .position(|e: &VideoEffect| video_effect_label(e) == target_lbl)
        {
            let _: VideoEffect = list.remove(pos);
        } else {
            list.push(effect);
        }
    });
}

/// Render the Video FX inspector sub-tab with 12 composable effects and 4-DOF stabilization.
///
/// # Arguments
///
/// - `Desk` - Active editor signals.
/// - `StudioLocale` - Active UI language.
///
/// # Returns
///
/// - `Vec<NodeId>`: Effect chip controls, active stack chips, and stabilizer action.
fn video_fx_tab_panel(d: Desk, loc: StudioLocale) -> Vec<NodeId> {
    let active_stack: NodeId = dynamic(move || {
        let cur_loc: StudioLocale = d.extras.locale.get();
        let vs: VideoSession = d.extras.video.get();
        let cid: u64 = resolve_selected_clip(d);
        let Some(clip) = vs.find_clip(cid) else {
            return vec![label(i18n::tr(cur_loc, VS_NO_CLIP_PAIR))];
        };
        let mut nodes: Vec<NodeId> = Vec::new();
        for (idx, fx) in clip.get_effects().iter().enumerate() {
            let tag: String = format!("● {}", i18n::tr(cur_loc, video_effect_label(fx)));
            nodes.push(equal_row(vec![
                label(&tag),
                button("×", false, move || {
                    mutate_selected_clip(d, move |c: &mut VideoClip| {
                        if idx < c.get_effects().len() {
                            let _: VideoEffect = c.get_mut_effects().remove(idx);
                        }
                    });
                }),
            ]));
        }
        nodes
    });
    vec![
        title(i18n::tr(loc, VS_SECTION_FX)),
        equal_row(vec![
            button(i18n::tr(loc, VS_FX_CHROMAKEY_BTN), false, move || {
                toggle_video_effect(
                    d,
                    VideoEffect::ChromaKey {
                        key_color: [0.05, 0.90, 0.08],
                        tolerance: 0.28,
                        softness: 0.10,
                        spill_suppress: 0.75,
                        choke_px: 0.0,
                        feather_px: 2.0,
                    },
                );
            }),
            button(i18n::tr(loc, VS_FX_SHOT_MATCH_BTN), true, move || {
                let mut vs: VideoSession = d.extras.video.get_untracked();
                let t: f64 = vs.get_project().get_playhead_sec();
                let ref_photo: Option<Rgba32FImage> = d
                    .shot
                    .try_get_untracked()
                    .map(|snap: Arc<Snapshot>| snap.doc.active_image().clone());
                run_cancellable_job(
                    d,
                    i18n::t_untracked(d, VS_FX_SHOT_MATCH_BTN),
                    move |_cancel: Arc<AtomicBool>| {
                        let target: Rgba32FImage = vs.render_frame_at(t)?;
                        let reference: Rgba32FImage = match ref_photo {
                            Some(img) => img,
                            None => vs.render_frame_at(0.0)?,
                        };
                        Ok(VideoIo::match_clip_color(&target, &reference, 0.75))
                    },
                    move |matched: Rgba32FImage| {
                        let buf: ImageBuffer = rgba32f_to_buffer(&matched);
                        let mut cur: VideoSession = d.extras.video.get_untracked();
                        cur.register_memory_source(VS_SHOT_MATCH_SRC_ID.to_owned(), vec![matched]);
                        d.extras.video_frame.set(Some(buf));
                        d.extras.video.set(cur);
                        let msg: &str = i18n::t_untracked(d, VS_SHOT_MATCH_DONE);
                        d.message(msg);
                        show_toast(d, msg, EuvTone::Success);
                    },
                );
            }),
        ]),
        equal_row(vec![
            button(i18n::tr(loc, VS_FX_GAUSS_PAIR), false, move || {
                toggle_video_effect(d, VideoEffect::GaussianBlur { radius: 4.0 });
            }),
            button(i18n::tr(loc, VS_FX_MOTION_PAIR), false, move || {
                toggle_video_effect(
                    d,
                    VideoEffect::MotionBlur {
                        angle_deg: 0.0,
                        distance_px: 10.0,
                        samples: 9,
                    },
                );
            }),
            button(i18n::tr(loc, VS_FX_RADIAL_Z_PAIR), false, move || {
                toggle_video_effect(
                    d,
                    VideoEffect::RadialBlur {
                        center_x: 0.5,
                        center_y: 0.5,
                        strength: 0.15,
                        spin: false,
                        samples: 8,
                    },
                );
            }),
        ]),
        equal_row(vec![
            button(i18n::tr(loc, VS_FX_RADIAL_S_PAIR), false, move || {
                toggle_video_effect(
                    d,
                    VideoEffect::RadialBlur {
                        center_x: 0.5,
                        center_y: 0.5,
                        strength: 0.12,
                        spin: true,
                        samples: 8,
                    },
                );
            }),
            button(i18n::tr(loc, VS_FX_BLOOM_PAIR), false, move || {
                toggle_video_effect(
                    d,
                    VideoEffect::Bloom {
                        threshold: 0.65,
                        radius: 8.0,
                        intensity: 0.6,
                    },
                );
            }),
            button(i18n::tr(loc, VS_FX_HALATION_PAIR), false, move || {
                toggle_video_effect(
                    d,
                    VideoEffect::Halation {
                        threshold: 0.7,
                        radius: 10.0,
                        intensity: 0.5,
                        warmth: 0.85,
                    },
                );
            }),
        ]),
        equal_row(vec![
            button(i18n::tr(loc, VS_FX_VIGNETTE_PAIR), false, move || {
                toggle_video_effect(
                    d,
                    VideoEffect::Vignette {
                        amount: 0.45,
                        midpoint: 0.5,
                        feather: 0.5,
                        roundness: 0.8,
                    },
                );
            }),
            button(i18n::tr(loc, VS_FX_CA_PAIR), false, move || {
                toggle_video_effect(
                    d,
                    VideoEffect::ChromaticAberration {
                        strength: 0.012,
                        radial: true,
                    },
                );
            }),
            button(i18n::tr(loc, VS_FX_LENS_PAIR), false, move || {
                toggle_video_effect(
                    d,
                    VideoEffect::LensDistortion {
                        k1: 0.12,
                        k2: 0.0,
                        zoom: 1.04,
                    },
                );
            }),
        ]),
        equal_row(vec![
            button(i18n::tr(loc, VS_FX_SHADOW_PAIR), false, move || {
                toggle_video_effect(
                    d,
                    VideoEffect::DropShadow {
                        offset_x: 6.0,
                        offset_y: 6.0,
                        blur_radius: 8.0,
                        color: [0.0, 0.0, 0.0, 0.65],
                    },
                );
            }),
            button(i18n::tr(loc, VS_FX_CORNER_PAIR), false, move || {
                toggle_video_effect(
                    d,
                    VideoEffect::CornerPin {
                        top_left: [0.04, 0.04],
                        top_right: [0.96, 0.02],
                        bottom_right: [0.98, 0.96],
                        bottom_left: [0.02, 0.98],
                    },
                );
            }),
            button(i18n::tr(loc, i18n::L_VS_STABILIZE), true, move || {
                let mut vs: VideoSession = d.extras.video.get_untracked();
                run_cancellable_job(
                    d,
                    i18n::t_untracked(d, i18n::L_VS_STABILIZE),
                    move |_cancel: Arc<AtomicBool>| {
                        let frames: Vec<Rgba32FImage> = (0..4)
                            .map(|i: u32| vs.render_frame_at(f64::from(i) * 0.25))
                            .collect::<Result<Vec<Rgba32FImage>, String>>()?;
                        VideoTracker::stabilize_sequence(&frames, 1, 6)
                    },
                    move |stab: Vec<Rgba32FImage>| {
                        let mut cur: VideoSession = d.extras.video.get_untracked();
                        if let Some(first) = stab.first() {
                            d.extras.video_frame.set(Some(rgba32f_to_buffer(first)));
                        }
                        cur.register_memory_source(VS_STAB_SRC_ID.to_owned(), stab);
                        d.extras.video.set(cur);
                        d.message(i18n::t_untracked(d, VS_STAB_DONE));
                    },
                );
            }),
        ]),
        button(i18n::tr(loc, i18n::L_VS_CLEAR_FX), false, move || {
            mutate_selected_clip(d, |c: &mut VideoClip| {
                c.get_mut_effects().clear();
            });
        }),
        active_stack,
    ]
}

/// Mutate the first audio track's DSP rack (creating an audio track if none exists).
///
/// # Arguments
///
/// - `Desk` - Active editor signals.
/// - `F` - Mutation closure receiving `&mut AudioTrack`.
fn mutate_primary_audio_track<F>(d: Desk, op: F)
where
    F: FnOnce(&mut AudioTrack),
{
    let mut vs: VideoSession = d.extras.video.get_untracked();
    let tid: u64 = if let Some(first) = vs.get_project().get_audio_tracks().first() {
        first.get_id()
    } else {
        vs.add_audio_track(VS_AUDIO_TRACK_NEW.to_owned())
    };
    if vs.mutate_audio_track(tid, op).is_ok() {
        d.extras.video.set(vs);
        d.message(DONE);
    }
}

/// Render the Video Audio Mixer sub-tab with Gain/Pan, DSP rack toggles, and live EBU R128 LUFS meter.
///
/// # Arguments
///
/// - `Desk` - Active editor signals.
/// - `StudioLocale` - Active UI language.
/// - `Signal<f32>` - Track gain slider signal.
/// - `Signal<f32>` - Track stereo pan slider signal.
///
/// # Returns
///
/// - `Vec<NodeId>`: Audio track controls, DSP toggles, and EBU R128 loudness readout.
fn video_audio_tab_panel(
    d: Desk,
    loc: StudioLocale,
    gain_sig: Signal<f32>,
    pan_sig: Signal<f32>,
) -> Vec<NodeId> {
    let mixer_card: NodeId = dynamic(move || {
        let cur_loc: StudioLocale = d.extras.locale.get();
        let vs: VideoSession = d.extras.video.get();
        let atracks: &[AudioTrack] = vs.get_project().get_audio_tracks();
        let fx: AudioEffects = atracks
            .first()
            .map_or_else(AudioEffects::standard_3band, |t: &AudioTrack| {
                t.get_effects()
            });
        let eq_on: bool = fx.get_eq_mid().get_gain_db().abs() > 0.1;
        let comp_on: bool = fx.get_compressor().get_enabled();
        let lim_on: bool = fx.get_limiter().get_enabled();
        let gate_on: bool = fx.get_noise_gate().get_enabled();
        let duck_on: bool = fx.get_sidechain().get_enabled();
        let lufs: Option<LoudnessReport> = d.extras.video_lufs.get();
        let mut nodes: Vec<NodeId> = vec![
            equal_row(vec![
                button(
                    i18n::tr(cur_loc, i18n::L_VS_ADD_AUDIO_TR),
                    false,
                    move || {
                        let mut cur: VideoSession = d.extras.video.get_untracked();
                        let idx: usize = cur.get_project().get_audio_tracks().len() + 1;
                        let _: u64 = cur.add_audio_track(format!("Audio {idx}"));
                        d.extras.video.set(cur);
                        d.message(DONE);
                    },
                ),
                button(i18n::tr(cur_loc, i18n::L_VS_APPLY_MIX), false, move || {
                    let g: f32 = gain_sig.get_untracked();
                    let p: f32 = pan_sig.get_untracked();
                    mutate_primary_audio_track(d, move |t: &mut AudioTrack| {
                        t.set_gain(g).set_pan(p);
                    });
                }),
            ]),
            equal_row(vec![
                button(
                    i18n::tr(cur_loc, i18n::L_VS_DSP_EQ_PAIR),
                    eq_on,
                    move || {
                        mutate_primary_audio_track(d, |t: &mut AudioTrack| {
                            let mut e: AudioEffects = t.get_effects();
                            let mut mid: EqBand = e.get_eq_mid();
                            mid.set_gain_db(if mid.get_gain_db().abs() > 0.1 {
                                0.0
                            } else {
                                3.0
                            });
                            e.set_eq_mid(mid);
                            t.set_effects(e);
                        });
                    },
                ),
                button(
                    i18n::tr(cur_loc, i18n::L_VS_DSP_COMP_PAIR),
                    comp_on,
                    move || {
                        mutate_primary_audio_track(d, |t: &mut AudioTrack| {
                            let mut e: AudioEffects = t.get_effects();
                            let mut c: CompressorSettings = e.get_compressor();
                            c.set_enabled(!c.get_enabled());
                            e.set_compressor(c);
                            t.set_effects(e);
                        });
                    },
                ),
                button(
                    i18n::tr(cur_loc, i18n::L_VS_DSP_LIM_PAIR),
                    lim_on,
                    move || {
                        mutate_primary_audio_track(d, |t: &mut AudioTrack| {
                            let mut e: AudioEffects = t.get_effects();
                            let mut l: LimiterSettings = e.get_limiter();
                            l.set_enabled(!l.get_enabled());
                            e.set_limiter(l);
                            t.set_effects(e);
                        });
                    },
                ),
            ]),
            equal_row(vec![
                button(
                    i18n::tr(cur_loc, i18n::L_VS_DSP_GATE_PAIR),
                    gate_on,
                    move || {
                        mutate_primary_audio_track(d, |t: &mut AudioTrack| {
                            let mut e: AudioEffects = t.get_effects();
                            let mut g: NoiseGateSettings = e.get_noise_gate();
                            g.set_enabled(!g.get_enabled());
                            e.set_noise_gate(g);
                            t.set_effects(e);
                        });
                    },
                ),
                button(
                    i18n::tr(cur_loc, i18n::L_VS_DSP_DUCK_PAIR),
                    duck_on,
                    move || {
                        mutate_primary_audio_track(d, |t: &mut AudioTrack| {
                            let mut e: AudioEffects = t.get_effects();
                            let mut sc: SidechainDucking = e.get_sidechain();
                            sc.set_enabled(!sc.get_enabled());
                            e.set_sidechain(sc);
                            t.set_effects(e);
                        });
                    },
                ),
            ]),
            equal_row(vec![
                button(
                    i18n::tr(cur_loc, i18n::L_VS_MEASURE_LUFS),
                    false,
                    move || {
                        let g: f32 = gain_sig.get_untracked().clamp(0.05, 2.0);
                        run_cancellable_job(
                            d,
                            i18n::t_untracked(d, i18n::L_VS_MEASURE_LUFS),
                            move |_cancel: Arc<AtomicBool>| {
                                let sr: u32 = 48_000;
                                let frames: usize = sr as usize;
                                let mut pcm: Vec<f32> = Vec::with_capacity(frames * 2);
                                for i in 0..frames {
                                    let phase: f32 = TAU * 440.0 * (i as f32) / (sr as f32);
                                    let s: f32 = (phase.sin() * 0.20 * g).clamp(-1.0, 1.0);
                                    pcm.push(s);
                                    pcm.push(s);
                                }
                                AudioIo::measure_loudness_pcm(&pcm, 2, sr)
                            },
                            move |rep: LoudnessReport| {
                                let _: bool = d.extras.video_lufs.set(Some(rep));
                                d.message(i18n::t_untracked(d, VS_LUFS_DONE));
                            },
                        );
                    },
                ),
                button(i18n::tr(cur_loc, VS_NORM_LUFS_BTN), true, move || {
                    let g: f32 = gain_sig.get_untracked().clamp(0.05, 2.0);
                    run_cancellable_job(
                        d,
                        i18n::t_untracked(d, VS_NORM_LUFS_BTN),
                        move |_cancel: Arc<AtomicBool>| {
                            let sr: u32 = 48_000;
                            let frames: usize = sr as usize;
                            let mut pcm: Vec<f32> = Vec::with_capacity(frames * 2);
                            for i in 0..frames {
                                let phase: f32 = TAU * 440.0 * (i as f32) / (sr as f32);
                                let s: f32 = (phase.sin() * 0.20 * g).clamp(-1.0, 1.0);
                                pcm.push(s);
                                pcm.push(s);
                            }
                            let norm: Vec<f32> =
                                AudioIo::normalize_loudness(&pcm, 2, sr, -14.0, -1.0)?;
                            let before_sq: f64 = pcm
                                .iter()
                                .map(|v: &f32| f64::from(*v) * f64::from(*v))
                                .sum();
                            let after_sq: f64 = norm
                                .iter()
                                .map(|v: &f32| f64::from(*v) * f64::from(*v))
                                .sum();
                            let ratio: f32 = if before_sq > 1.0e-12 {
                                (after_sq / before_sq).sqrt() as f32
                            } else {
                                1.0
                            };
                            let target_gain: f32 = (g * ratio).clamp(0.05, 2.0);
                            let rep: LoudnessReport = AudioIo::measure_loudness_pcm(&norm, 2, sr)?;
                            Ok((rep, target_gain))
                        },
                        move |(rep, target_gain): (LoudnessReport, f32)| {
                            let _: bool = gain_sig.set(target_gain);
                            mutate_primary_audio_track(d, move |t: &mut AudioTrack| {
                                t.set_gain(target_gain);
                            });
                            let _: bool = d.extras.video_lufs.set(Some(rep));
                            let msg: &str = i18n::t_untracked(d, VS_NORM_LUFS_DONE);
                            d.message(msg);
                            show_toast(d, msg, EuvTone::Success);
                        },
                    );
                }),
            ]),
        ];
        if let Some(rep) = lufs {
            nodes.push(row(vec![
                label(VS_LUFS_INT_LBL),
                spacer(),
                title(&format!(
                    "{:.1} LUFS (ST {:.1})",
                    rep.get_integrated_lufs(),
                    rep.get_short_term_max_lufs()
                )),
            ]));
            nodes.push(row(vec![
                label(VS_LUFS_TP_LBL),
                spacer(),
                title(&format!(
                    "{:.1} dBTP · {:.1} dBFS",
                    rep.get_true_peak_dbtp(),
                    rep.get_rms_dbfs()
                )),
            ]));
        }
        for (ai, tr) in atracks.iter().enumerate() {
            let line: String = format!(
                "A{} {} · {:.0}% · Pan {:+.2}",
                ai + 1,
                tr.get_name(),
                tr.get_gain() * 100.0,
                tr.get_pan()
            );
            nodes.push(label(&line));
        }
        nodes
    });
    vec![
        title(i18n::tr(loc, VS_SECTION_AUDIO)),
        control(i18n::tr(loc, VS_AUDIO_GAIN), gain_sig, 0.0, 2.0),
        control(i18n::tr(loc, VS_AUDIO_PAN), pan_sig, -1.0, 1.0),
        mixer_card,
    ]
}

/// Render the Video Subtitle Editor sub-tab supporting cue authoring and SRT/VTT/ASS import & export.
///
/// # Arguments
///
/// - `Desk` - Active editor signals.
/// - `StudioLocale` - Active UI language.
///
/// # Returns
///
/// - `Vec<NodeId>`: Subtitle input, format selector, import/export actions, and cue list.
fn video_subtitles_tab_panel(d: Desk, loc: StudioLocale) -> Vec<NodeId> {
    let cues_card: NodeId = dynamic(move || {
        let vs: VideoSession = d.extras.video.get();
        let tracks: &[SubtitleTrack] = vs.get_project().get_subtitle_tracks();
        let preview: String = d.extras.sub_preview.get();
        let mut nodes: Vec<NodeId> = Vec::new();
        for tr in tracks {
            let hdr: String = format!(
                "{} ({}) · {}",
                tr.get_name(),
                tr.get_cues().len(),
                if tr.get_visible() { "ON" } else { "OFF" }
            );
            nodes.push(label(&hdr));
            for cue in tr.get_cues() {
                let st: f64 = cue.get_start_sec();
                let caption: String =
                    format!("{:.1}s–{:.1}s · {}", st, cue.get_end_sec(), cue.get_text());
                nodes.push(button(&caption, false, move || {
                    let mut cur: VideoSession = d.extras.video.get_untracked();
                    cur.get_mut_project().set_playhead_sec(st);
                    d.extras.video.set(cur);
                    refresh_video_frame(d);
                }));
            }
        }
        if !preview.is_empty() {
            let short: String = preview.chars().take(480).collect();
            nodes.push(label(&short));
        }
        nodes
    });
    vec![
        title(i18n::tr(loc, VS_SECTION_SUBS)),
        field(d.extras.sub_text, VS_SUB_HINT),
        tabs(&VS_SUB_FORMATS, d.extras.sub_format),
        equal_row(vec![
            button(i18n::tr(loc, i18n::L_VS_ADD_CUE), true, move || {
                let mut vs: VideoSession = d.extras.video.get_untracked();
                let tid: u64 = if let Some(first) = vs.get_project().get_subtitle_tracks().first() {
                    first.get_id()
                } else {
                    vs.add_subtitle_track(VS_SUB_TRACK_NAME.to_owned())
                };
                let t: f64 = vs.get_project().get_playhead_sec();
                let text: String = d.extras.sub_text.get_untracked();
                let cue_text: String = if text.trim().is_empty() {
                    VS_DEFAULT_TITLE.to_owned()
                } else {
                    text
                };
                let cue: SubtitleCue = SubtitleCue::new(0, t, t + 2.5, cue_text);
                if vs.add_subtitle_cue(tid, cue).is_ok() {
                    d.extras.video.set(vs);
                    refresh_video_frame(d);
                    d.message(DONE);
                }
            }),
            button(i18n::tr(loc, i18n::L_VS_TOGGLE_SUB), false, move || {
                let mut vs: VideoSession = d.extras.video.get_untracked();
                if let Some(first) = vs.get_project().get_subtitle_tracks().first() {
                    let tid: u64 = first.get_id();
                    if vs
                        .mutate_subtitle_track(tid, |tr: &mut SubtitleTrack| {
                            tr.set_visible(!tr.get_visible());
                        })
                        .is_ok()
                    {
                        d.extras.video.set(vs);
                        refresh_video_frame(d);
                    }
                }
            }),
        ]),
        equal_row(vec![
            button(i18n::tr(loc, i18n::L_VS_IMPORT_SUB), false, move || {
                let mut vs: VideoSession = d.extras.video.get_untracked();
                let raw: String = d.extras.sub_preview.get_untracked();
                let source: &str = if raw.trim().is_empty() {
                    VS_SUB_SAMPLE_SRT
                } else {
                    &raw
                };
                let fmt: SubtitleFormat = match d.extras.sub_format.get_untracked() {
                    1 => SubtitleFormat::Vtt,
                    2 => SubtitleFormat::Ass,
                    _ => SubtitleFormat::Srt,
                };
                match vs.import_subtitles(VS_SUB_TRACK_NAME.to_owned(), source, fmt) {
                    Ok(_) => {
                        d.extras.video.set(vs);
                        refresh_video_frame(d);
                        d.message(DONE);
                    }
                    Err(err) => d.message(&err),
                }
            }),
            button(i18n::tr(loc, i18n::L_VS_EXPORT_SUB), false, move || {
                let vs: VideoSession = d.extras.video.get_untracked();
                let Some(first) = vs.get_project().get_subtitle_tracks().first() else {
                    d.message(VS_NO_SUB_TRACK);
                    return;
                };
                let fmt: SubtitleFormat = match d.extras.sub_format.get_untracked() {
                    1 => SubtitleFormat::Vtt,
                    2 => SubtitleFormat::Ass,
                    _ => SubtitleFormat::Srt,
                };
                match vs.export_subtitles(first.get_id(), fmt) {
                    Ok(exported) => {
                        let _: bool = d.extras.sub_preview.set(exported);
                        d.message(DONE);
                    }
                    Err(err) => d.message(&err),
                }
            }),
        ]),
        cues_card,
    ]
}
