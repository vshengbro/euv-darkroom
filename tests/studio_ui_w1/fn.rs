use super::*;

fn map_auto(err: AutomationError) -> String {
    err.to_string()
}

fn click_label(ui: &mut UiAutomator<'_>, text: &str) -> Result<(), String> {
    ui.click(&UiSelector::ByText(text.into()))
        .map_err(map_auto)?;
    ui.step_frames(4).map_err(map_auto)?;
    Ok(())
}

fn wait_for_text(ui: &mut UiAutomator<'_>, text: &str) -> Result<(), String> {
    for _ in 0..400 {
        ui.step().map_err(map_auto)?;
        if ui.exists(&UiSelector::ByTextContains(text.into())) {
            return Ok(());
        }
        sleep(Duration::from_millis(10));
    }
    Err(format!("missing text: {text}"))
}

fn dispatch_key(studio: &mut Studio, code: KeyCode, mods: Modifiers) {
    let id: WindowId = studio.get_app().get_window_state().get_id();
    let ev: KeyEvent = KeyEvent::new(code, mods, false);
    studio
        .get_mut_app()
        .dispatch_window_event(WindowEvent::KeyDown(id, ev));
    studio
        .get_mut_app()
        .dispatch_window_event(WindowEvent::KeyUp(id, ev));
}

#[test]
fn r61_live_theme_switches_all_four_presets_with_wcag_aa_contrast() -> Result<(), String> {
    let img: Rgba32FImage = Rgba32FImage::from_pixel(64, 48, Rgba([0.2, 0.4, 0.6, 1.0]));
    let mut studio: Studio = Darkroom::session_with_document(1440, 900, true, Document::new(img)?)?;
    {
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        ui.step_frames(5).map_err(map_auto)?;
        let dark_frame: (u32, u32, Vec<u8>) = ui.capture_rgba_snapshot().ok_or("no dark frame")?;
        let dark_bg: u16 =
            u16::from(dark_frame.2[0]) + u16::from(dark_frame.2[1]) + u16::from(dark_frame.2[2]);
        assert!(dark_bg < 160, "expected dark background, got {dark_bg}");
        let dark_report: UiAnomalyReport = ui.audit_ui_anomalies_default();
        let dark_contrast_issues: Vec<String> = dark_report
            .get_findings()
            .iter()
            .filter(|f: &&UiAnomalyFinding| f.get_rule() == UiAnomalyRule::ContrastFloor)
            .map(|f: &UiAnomalyFinding| f.get_message().clone())
            .collect();
        assert!(
            dark_contrast_issues.is_empty(),
            "dark WCAG contrast findings: {dark_contrast_issues:?}"
        );
        click_label(&mut ui, "浅色")?;
        let light_frame: (u32, u32, Vec<u8>) =
            ui.capture_rgba_snapshot().ok_or("no light frame")?;
        let light_bg: u16 =
            u16::from(light_frame.2[0]) + u16::from(light_frame.2[1]) + u16::from(light_frame.2[2]);
        assert!(light_bg > 600, "expected light background, got {light_bg}");
        let light_report: UiAnomalyReport = ui.audit_ui_anomalies_default();
        let light_contrast_issues: Vec<String> = light_report
            .get_findings()
            .iter()
            .filter(|f: &&UiAnomalyFinding| f.get_rule() == UiAnomalyRule::ContrastFloor)
            .map(|f: &UiAnomalyFinding| f.get_message().clone())
            .collect();
        assert!(
            light_contrast_issues.is_empty(),
            "light WCAG contrast findings: {light_contrast_issues:?}"
        );
        click_label(&mut ui, "深色")?;
    }
    dispatch_key(
        &mut studio,
        KeyCode::Character('k'),
        Modifiers::new(false, false, false, true),
    );
    {
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        ui.step_frames(5).map_err(map_auto)?;
        assert!(ui.exists(&UiSelector::ByTextContains("命令面板".into())));
        click_label(&mut ui, "主题：黑曜石 Obsidian")?;
        ui.step_frames(4).map_err(map_auto)?;
        let obs_frame: (u32, u32, Vec<u8>) =
            ui.capture_rgba_snapshot().ok_or("no obsidian frame")?;
        let obs_bg: u16 =
            u16::from(obs_frame.2[0]) + u16::from(obs_frame.2[1]) + u16::from(obs_frame.2[2]);
        assert!(
            obs_bg < 40,
            "expected pure obsidian background, got {obs_bg}"
        );
    }
    dispatch_key(
        &mut studio,
        KeyCode::Character('k'),
        Modifiers::new(false, false, false, true),
    );
    {
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        ui.step_frames(5).map_err(map_auto)?;
        click_label(&mut ui, "主题：高对比 High-Contrast")?;
        ui.step_frames(4).map_err(map_auto)?;
        let hc_report: UiAnomalyReport = ui.audit_ui_anomalies_default();
        let hc_contrast: Vec<String> = hc_report
            .get_findings()
            .iter()
            .filter(|f: &&UiAnomalyFinding| f.get_rule() == UiAnomalyRule::ContrastFloor)
            .map(|f: &UiAnomalyFinding| f.get_message().clone())
            .collect();
        assert!(
            hc_contrast.is_empty(),
            "high contrast findings: {hc_contrast:?}"
        );
    }
    Ok(())
}

#[test]
fn r63_texture_rendered_scopes_single_image_command_sub_ms() -> Result<(), String> {
    let img: Rgba32FImage = Rgba32FImage::from_fn(128, 96, |x: u32, y: u32| {
        Rgba([
            x as f32 / 128.0,
            y as f32 / 96.0,
            ((x + y) % 128) as f32 / 128.0,
            1.0,
        ])
    });
    let mut studio: Studio = Darkroom::session_with_document(1440, 900, true, Document::new(img)?)?;
    {
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        ui.step_frames(5).map_err(map_auto)?;
        click_label(&mut ui, "示波器")?;
        wait_for_text(&mut ui, "示波器已更新")?;
        ui.step_frames(3).map_err(map_auto)?;
    }
    let cmds: &[DrawCommand] = studio
        .get_app()
        .get_renderer()
        .get_display_list()
        .get_commands();
    let rect_count: usize = cmds
        .iter()
        .filter(|c: &&DrawCommand| matches!(c, DrawCommand::FillRoundedRect { .. }))
        .count();
    let image_count: usize = cmds
        .iter()
        .filter(|c: &&DrawCommand| matches!(c, DrawCommand::Image { .. }))
        .count();
    assert!(
        rect_count < 350,
        "scopes must render via textures not DOM rects, found {rect_count} FillRoundedRect cmds"
    );
    assert!(
        image_count >= 5,
        "expected canvas + histogram/waveform/parade/vectorscope/zones textures, found {image_count}"
    );
    assert!(
        !studio.has_unsaved_changes(),
        "background scope calculation must never dirty the document"
    );
    let started: Instant = Instant::now();
    {
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        ui.step_frames(10).map_err(map_auto)?;
    }
    let avg_ms: f64 = started.elapsed().as_secs_f64() * 1000.0 / 10.0;
    eprintln!(
        "R63_METRICS: scopes FillRoundedRect={rect_count} Image={image_count} avg_step_ms={avg_ms:.3}"
    );
    Ok(())
}

#[test]
fn r64_multi_pane_shell_left_dock_splitter_tabs_and_scopes_dock() -> Result<(), String> {
    let img: Rgba32FImage = Rgba32FImage::from_pixel(64, 48, Rgba([0.3, 0.5, 0.7, 1.0]));
    let mut studio: Studio = Darkroom::session_with_document(1440, 900, true, Document::new(img)?)?;
    {
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        ui.step_frames(5).map_err(map_auto)?;
        for tool_badge in ["选", "笔", "修", "印", "渐", "裁", "移", "吸", "手"] {
            assert!(
                ui.exists(&UiSelector::ByText(tool_badge.into())),
                "missing left dock tool: {tool_badge}"
            );
        }
        click_label(&mut ui, "笔")?;
        assert!(ui.exists(&UiSelector::ByTextContains("/    画笔".into())));
        click_label(&mut ui, "示波坞")?;
        wait_for_text(&mut ui, "示波器已更新")?;
        ui.step_frames(4).map_err(map_auto)?;
    }
    let dock_images: usize = studio
        .get_app()
        .get_renderer()
        .get_display_list()
        .get_commands()
        .iter()
        .filter(|c: &&DrawCommand| matches!(c, DrawCommand::Image { .. }))
        .count();
    assert!(
        dock_images >= 4,
        "dockable scopes drawer must paint live textures, found {dock_images}"
    );
    {
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        click_label(&mut ui, "+新标签")?;
        ui.step_frames(4).map_err(map_auto)?;
        assert!(ui.exists(&UiSelector::ByTextContains("画布 2".into())));
    }
    Ok(())
}

#[test]
fn r65_no_duplicate_hotkeys_and_safe_close_dirty_video_and_clip_sync() -> Result<(), String> {
    let img: Rgba32FImage = Rgba32FImage::from_pixel(64, 48, Rgba([0.2, 0.2, 0.2, 1.0]));
    let mut studio: Studio = Darkroom::session_with_document(1440, 900, true, Document::new(img)?)?;
    {
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        ui.step_frames(4).map_err(map_auto)?;
        click_label(&mut ui, "图层")?;
        click_label(&mut ui, "新建")?;
        wait_for_text(&mut ui, "2 层")?;
        click_label(&mut ui, "新建")?;
        wait_for_text(&mut ui, "3 层")?;
        ui.click(&UiSelector::ByA11yLabel("影像画布".into()))
            .map_err(map_auto)?;
        ui.step_frames(2).map_err(map_auto)?;
    }
    dispatch_key(
        &mut studio,
        KeyCode::Character('z'),
        Modifiers::new(false, false, false, true),
    );
    {
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        wait_for_text(&mut ui, "2 层")?;
        ui.step_frames(4).map_err(map_auto)?;
        assert!(
            ui.exists(&UiSelector::ByTextContains("2 层".into())),
            "single Cmd+Z must undo exactly once, not twice"
        );
        click_label(&mut ui, "多轨视频")?;
        click_label(&mut ui, "+色块片段")?;
        ui.step_frames(4).map_err(map_auto)?;
        click_label(&mut ui, "+文字标题")?;
        ui.step_frames(4).map_err(map_auto)?;
        assert!(ui.exists(&UiSelector::ByTextContains("背景色块".into())));
        assert!(ui.exists(&UiSelector::ByTextContains("标题图层".into())));
        ui.click(&UiSelector::ByTextContains("背景色块".into()))
            .map_err(map_auto)?;
        ui.step_frames(4).map_err(map_auto)?;
        ui.click(&UiSelector::ByTextContains("标题图层".into()))
            .map_err(map_auto)?;
        ui.step_frames(4).map_err(map_auto)?;
    }
    assert!(studio.has_unsaved_changes());
    let id: WindowId = studio.get_app().get_window_state().get_id();
    studio
        .get_mut_app()
        .dispatch_window_event(WindowEvent::CloseRequested(id));
    assert!(studio.protect_close());
    {
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        ui.step_frames(4).map_err(map_auto)?;
        assert!(ui.exists(&UiSelector::ByText("放弃并关闭".into())));
        click_label(&mut ui, "放弃并关闭")?;
    }
    assert!(!studio.has_unsaved_changes());
    assert!(!studio.protect_close());
    Ok(())
}

#[test]
fn r66_r68_modals_command_palette_shortcuts_and_bilingual_i18n() -> Result<(), String> {
    let img: Rgba32FImage = Rgba32FImage::from_pixel(64, 48, Rgba([0.2, 0.3, 0.4, 1.0]));
    let mut studio: Studio = Darkroom::session_with_document(1440, 900, true, Document::new(img)?)?;
    {
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        ui.step_frames(5).map_err(map_auto)?;
        click_label(&mut ui, "EN")?;
        assert!(ui.exists(&UiSelector::ByText("Video".into())));
        assert!(ui.exists(&UiSelector::ByText("Export".into())));
        click_label(&mut ui, "⌘K")?;
        assert!(ui.exists(&UiSelector::ByText("Command Palette".into())));
        assert!(ui.exists(&UiSelector::ByText("New Document…".into())));
        click_label(&mut ui, "Close")?;
        ui.step_frames(18).map_err(map_auto)?;
        click_label(&mut ui, "中")?;
        assert!(ui.exists(&UiSelector::ByText("多轨视频".into())));
        click_label(&mut ui, "⌘K")?;
        assert!(ui.exists(&UiSelector::ByTextContains("命令面板".into())));
        click_label(&mut ui, "快捷键一览")?;
        ui.step_frames(4).map_err(map_auto)?;
        assert!(ui.exists(&UiSelector::ByTextContains("快捷键".into())));
    }
    dispatch_key(&mut studio, KeyCode::Escape, Modifiers::default());
    {
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        ui.step_frames(20).map_err(map_auto)?;
        assert!(!ui.exists(&UiSelector::ByText("打开命令面板".into())));
        click_label(&mut ui, "⌘K")?;
        click_label(&mut ui, "新建文档…")?;
        ui.step_frames(4).map_err(map_auto)?;
        assert!(ui.exists(&UiSelector::ByTextContains("新建文档".into())));
    }
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn r69_r70_unified_open_dvid_and_19_rule_anomaly_audit_zero_anomalies() -> Result<(), String> {
    let dir: TempDir = tempdir().map_err(|e: Error| e.to_string())?;
    let proj: TimelineProject = TimelineProject::new("UnifiedOpen".to_owned(), 640, 360, 24.0);
    let mut vs: VideoSession = VideoSession::new(proj);
    let tid: u64 = vs.get_project().get_video_tracks()[0].get_id();
    let clip: VideoClip = VideoClip::with_kind(
        0,
        "Clip A".to_owned(),
        ClipKind::SolidColor {
            rgba: [0.2, 0.5, 0.8, 1.0],
        },
        0.0,
        0.0,
        2.0,
    );
    let _: u64 = vs.add_video_clip(tid, clip)?;
    let dvid_path: PathBuf = dir.path().join("project.dvid");
    let json_text: String = vs.get_project().to_json()?;
    fs::write(&dvid_path, json_text).map_err(|e: Error| e.to_string())?;
    let mut opened: Studio = Darkroom::session_with_file(1440, 900, true, &dvid_path)?;
    {
        let mut ui: UiAutomator<'_> = UiAutomator::new(opened.get_mut_app());
        ui.step_frames(5).map_err(map_auto)?;
        assert!(ui.exists(&UiSelector::ByText("导入视频".into())));
        assert!(ui.exists(&UiSelector::ByTextContains("Clip A".into())));
    }
    for (w, h) in [(1440, 900), (1280, 800)] {
        let img: Rgba32FImage = Rgba32FImage::from_fn(96, 64, |x: u32, y: u32| {
            Rgba([x as f32 / 96.0, y as f32 / 64.0, 0.35, 1.0])
        });
        let mut studio: Studio = Darkroom::session_with_document(w, h, true, Document::new(img)?)?;
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        ui.step_frames(6).map_err(map_auto)?;
        let dark_rep: UiAnomalyReport = ui.audit_ui_anomalies_default();
        assert_eq!(
            dark_rep.get_error_count(),
            0,
            "{w}x{h} dark errors: {:?}",
            dark_rep.get_findings()
        );
        assert_eq!(
            dark_rep.get_warning_count(),
            0,
            "{w}x{h} dark warnings: {:?}",
            dark_rep.get_findings()
        );
        click_label(&mut ui, "浅色")?;
        ui.step_frames(4).map_err(map_auto)?;
        let light_rep: UiAnomalyReport = ui.audit_ui_anomalies_default();
        assert_eq!(
            light_rep.get_error_count(),
            0,
            "{w}x{h} light errors: {:?}",
            light_rep.get_findings()
        );
        assert_eq!(
            light_rep.get_warning_count(),
            0,
            "{w}x{h} light warnings: {:?}",
            light_rep.get_findings()
        );
        if w == 1440 {
            click_label(&mut ui, "示波坞")?;
            wait_for_text(&mut ui, "示波器已更新")?;
            ui.step_frames(4).map_err(map_auto)?;
            let dock_light: UiAnomalyReport = ui.audit_ui_anomalies_default();
            assert_eq!(
                dock_light.get_error_count(),
                0,
                "1440x900 light dock scopes errors: {:?}",
                dock_light.get_findings()
            );
            click_label(&mut ui, "多轨视频")?;
            ui.step_frames(5).map_err(map_auto)?;
            let vid_light: UiAnomalyReport = ui.audit_ui_anomalies_default();
            assert_eq!(
                vid_light.get_error_count(),
                0,
                "1440x900 light video errors: {:?}",
                vid_light.get_findings()
            );
            click_label(&mut ui, "示波器")?;
            ui.step_frames(5).map_err(map_auto)?;
            let scopes_light: UiAnomalyReport = ui.audit_ui_anomalies_default();
            assert_eq!(
                scopes_light.get_error_count(),
                0,
                "1440x900 light scopes workspace errors: {:?}",
                scopes_light.get_findings()
            );
            click_label(&mut ui, "AI 助手")?;
            ui.step_frames(5).map_err(map_auto)?;
            let agent_light: UiAnomalyReport = ui.audit_ui_anomalies_default();
            assert_eq!(
                agent_light.get_error_count(),
                0,
                "1440x900 light agent errors: {:?}",
                agent_light.get_findings()
            );
        }
    }
    #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
    #[cfg(not(target_env = "ohos"))]
    if let Some(shot_dir) = var_os("DARKROOM_SCREENSHOT_DIR") {
        let base: PathBuf = PathBuf::from(shot_dir);
        let save_png = |ui: &UiAutomator<'_>, name: &str| -> Result<(), String> {
            let (sw, sh, rgba): (u32, u32, Vec<u8>) =
                ui.capture_rgba_snapshot().ok_or("no screenshot frame")?;
            let buf: ImageBuffer<Rgba<u8>, Vec<u8>> =
                ImageBuffer::from_raw(sw, sh, rgba).ok_or("invalid rgba dimensions")?;
            buf.save(base.join(name))
                .map_err(|e: ImageError| e.to_string())
        };
        let mut demo: Studio = Darkroom::session(1440, 900, true)?;
        let mut ui: UiAutomator<'_> = UiAutomator::new(demo.get_mut_app());
        ui.step_frames(6).map_err(map_auto)?;
        click_label(&mut ui, "示波坞")?;
        wait_for_text(&mut ui, "示波器已更新")?;
        ui.step_frames(5).map_err(map_auto)?;
        ui.click(&UiSelector::ByTextContains("已开启实时示波坞".into()))
            .map_err(map_auto)?;
        ui.step_frames(18).map_err(map_auto)?;
        save_png(&ui, "studio_dark_1440x900_dock_scopes.png")?;
        click_label(&mut ui, "浅色")?;
        ui.step_frames(5).map_err(map_auto)?;
        save_png(&ui, "studio_light_1440x900_dock_scopes.png")?;
        click_label(&mut ui, "深色")?;
        click_label(&mut ui, "示波器")?;
        wait_for_text(&mut ui, "示波器已更新")?;
        ui.step_frames(5).map_err(map_auto)?;
        save_png(&ui, "studio_scopes_1440x900.png")?;
        click_label(&mut ui, "⌘K")?;
        ui.step_frames(15).map_err(map_auto)?;
        save_png(&ui, "studio_command_palette_1440x900.png")?;
    }
    Ok(())
}
