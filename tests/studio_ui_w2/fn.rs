use super::*;

fn map_w2_err(err: AutomationError) -> String {
    err.to_string()
}

fn click_w2(ui: &mut UiAutomator<'_>, text: &str) -> Result<(), String> {
    ui.click(&UiSelector::ByText(text.into()))
        .map_err(map_w2_err)?;
    ui.step_frames(4).map_err(map_w2_err)?;
    Ok(())
}

fn wait_w2_text(ui: &mut UiAutomator<'_>, text: &str) -> Result<(), String> {
    for _ in 0..400 {
        ui.step().map_err(map_w2_err)?;
        if ui.exists(&UiSelector::ByTextContains(text.into())) {
            return Ok(());
        }
        sleep(Duration::from_millis(10));
    }
    Err(format!("missing text: {text}"))
}

fn send_w2_key(studio: &mut Studio, code: KeyCode, mods: Modifiers) {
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
fn r71_r72_interactive_canvas_actual_pixels_compare_quick_mask_rulers_and_crop()
-> Result<(), String> {
    let img: Rgba32FImage = Rgba32FImage::from_fn(240, 160, |x: u32, y: u32| {
        Rgba([x as f32 / 240.0, y as f32 / 160.0, 0.45, 1.0])
    });
    let mut doc: Document = Document::new(img)?;
    doc.edit(Edit::Rect(40, 30, 120, 80))?;
    let mut studio: Studio = Darkroom::session_with_document(1440, 900, true, doc)?;
    {
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        ui.step_frames(5).map_err(map_w2_err)?;
        click_w2(&mut ui, "1:1")?;
        assert!(!ui.exists(&UiSelector::ByText("100%".into())));
    }
    send_w2_key(
        &mut studio,
        KeyCode::Character('0'),
        Modifiers::new(false, false, false, true),
    );
    {
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        ui.step_frames(4).map_err(map_w2_err)?;
        assert!(ui.exists(&UiSelector::ByText("100%".into())));
        click_w2(&mut ui, "分屏")?;
        assert!(ui.exists(&UiSelector::ByTextContains("分屏对比".into())));
        click_w2(&mut ui, "并排")?;
        assert!(ui.exists(&UiSelector::ByTextContains("并排对比".into())));
        click_w2(&mut ui, "并排")?;
        click_w2(&mut ui, "标尺")?;
        assert!(ui.exists(&UiSelector::ByTextContains("标尺".into())));
        click_w2(&mut ui, "网格")?;
        assert!(ui.exists(&UiSelector::ByTextContains("三分线".into())));
        click_w2(&mut ui, "导航")?;
        click_w2(&mut ui, "裁")?;
        assert!(ui.exists(&UiSelector::ByText("应用裁切".into())));
    }
    send_w2_key(&mut studio, KeyCode::Character('q'), Modifiers::default());
    send_w2_key(&mut studio, KeyCode::Character(']'), Modifiers::default());
    {
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        ui.step_frames(4).map_err(map_w2_err)?;
        assert!(ui.exists(&UiSelector::ByTextContains("半径".into())));
    }
    Ok(())
}

#[test]
fn r77_r78_cie1931_gamut_diagnostics_multi_pin_telemetry_and_ab_snapshot() -> Result<(), String> {
    let img: Rgba32FImage = Rgba32FImage::from_fn(128, 96, |x: u32, y: u32| {
        Rgba([
            x as f32 / 128.0 * 1.1,
            y as f32 / 96.0,
            ((x + y) % 128) as f32 / 128.0,
            1.0,
        ])
    });
    let mut studio: Studio = Darkroom::session_with_document(1440, 900, true, Document::new(img)?)?;
    {
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        ui.step_frames(5).map_err(map_w2_err)?;
        click_w2(&mut ui, "示波器")?;
        wait_w2_text(&mut ui, "示波器已更新")?;
        assert!(ui.exists(&UiSelector::ByTextContains("CIE 1931".into())));
        for diag_btn in ["伪色", "斑马", "峰值", "溢色"] {
            click_w2(&mut ui, diag_btn)?;
            ui.step_frames(6).map_err(map_w2_err)?;
        }
        click_w2(&mut ui, "伪色")?;
        ui.step_frames(6).map_err(map_w2_err)?;
    }
    let scope_images: usize = studio
        .get_app()
        .get_renderer()
        .get_display_list()
        .get_commands()
        .iter()
        .filter(|c: &&DrawCommand| matches!(c, DrawCommand::Image { .. }))
        .count();
    assert!(
        scope_images >= 7,
        "expected canvas + diagnostic + 6 broadcast scope textures incl CIE 1931, found {scope_images}"
    );
    assert!(!studio.has_unsaved_changes());
    {
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        click_w2(&mut ui, "返回照片")?;
        click_w2(&mut ui, "文件")?;
        click_w2(&mut ui, "数据面板")?;
        click_w2(&mut ui, "取样")?;
        assert!(ui.exists(&UiSelector::ByText("添加探针".into())));
        click_w2(&mut ui, "添加探针")?;
        ui.click(&UiSelector::ByA11yLabel("影像画布".into()))
            .map_err(map_w2_err)?;
        ui.step_frames(4).map_err(map_w2_err)?;
        assert!(ui.exists(&UiSelector::ByTextContains("#1".into())));
        assert!(ui.exists(&UiSelector::ByTextContains("MB".into())));
        assert!(ui.exists(&UiSelector::ByText("存 A 快照".into())));
        click_w2(&mut ui, "存 A 快照")?;
        assert!(ui.exists(&UiSelector::ByText("A/B 对比".into())));
    }
    Ok(())
}

#[test]
fn r81_r82_visual_multitrack_timeline_ruler_headers_shuttle_and_razor() -> Result<(), String> {
    let img: Rgba32FImage = Rgba32FImage::from_pixel(64, 48, Rgba([0.2, 0.4, 0.6, 1.0]));
    let mut studio: Studio = Darkroom::session_with_document(1440, 900, true, Document::new(img)?)?;
    {
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        ui.step_frames(5).map_err(map_w2_err)?;
        click_w2(&mut ui, "多轨视频")?;
        click_w2(&mut ui, "+色块片段")?;
        ui.step_frames(4).map_err(map_w2_err)?;
        click_w2(&mut ui, "叠化转场")?;
        ui.step_frames(4).map_err(map_w2_err)?;
        assert!(ui.exists(&UiSelector::ByTextContains("00:00:00:00".into())));
        assert!(ui.exists(&UiSelector::ByText("V1".into())));
        assert!(ui.exists(&UiSelector::ByText("A1".into())));
        click_w2(&mut ui, "轨+")?;
        click_w2(&mut ui, "轨-")?;
    }
    send_w2_key(&mut studio, KeyCode::Character('.'), Modifiers::default());
    {
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        ui.step_frames(5).map_err(map_w2_err)?;
        assert!(ui.exists(&UiSelector::ByTextContains("00:00:00:01".into())));
    }
    send_w2_key(&mut studio, KeyCode::Character('l'), Modifiers::default());
    {
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        ui.step_frames(4).map_err(map_w2_err)?;
        assert!(ui.exists(&UiSelector::ByTextContains("1×".into())));
    }
    send_w2_key(&mut studio, KeyCode::Character('k'), Modifiers::default());
    {
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        ui.step_frames(4).map_err(map_w2_err)?;
        click_w2(&mut ui, "下帧")?;
        click_w2(&mut ui, "切分")?;
        ui.step_frames(5).map_err(map_w2_err)?;
        assert!(ui.exists(&UiSelector::ByTextContains("背景色块".into())));
    }
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
fn audit_w2_viewport(w: u32, h: u32) -> Result<(), String> {
    let img: Rgba32FImage = Rgba32FImage::from_fn(96, 64, |x: u32, y: u32| {
        Rgba([x as f32 / 96.0, y as f32 / 64.0, 0.35, 1.0])
    });
    let mut studio: Studio = Darkroom::session_with_document(w, h, true, Document::new(img)?)?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
    ui.step_frames(6).map_err(map_w2_err)?;
    let dark_rep: UiAnomalyReport = ui.audit_ui_anomalies_default();
    assert_eq!(
        dark_rep.get_error_count(),
        0,
        "{w}x{h} dark errors: {:?}",
        dark_rep.get_findings()
    );
    if w < 780 {
        assert!(ui.exists(&UiSelector::ByText("收起".into())));
        click_w2(&mut ui, "收起")?;
        assert!(ui.exists(&UiSelector::ByText("面板".into())));
        click_w2(&mut ui, "面板")?;
    }
    if ui.exists(&UiSelector::ByText("浅色".into())) {
        click_w2(&mut ui, "浅色")?;
        ui.step_frames(4).map_err(map_w2_err)?;
        let light_rep: UiAnomalyReport = ui.audit_ui_anomalies_default();
        assert_eq!(
            light_rep.get_error_count(),
            0,
            "{w}x{h} light errors: {:?}",
            light_rep.get_findings()
        );
    }
    Ok(())
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
fn save_w2_png(ui: &UiAutomator<'_>, base: &Path, name: &str) -> Result<(), String> {
    let (sw, sh, rgba): (u32, u32, Vec<u8>) =
        ui.capture_rgba_snapshot().ok_or("no w2 screenshot frame")?;
    let buf: ImageBuffer<Rgba<u8>, Vec<u8>> =
        ImageBuffer::from_raw(sw, sh, rgba).ok_or("invalid rgba dimensions")?;
    buf.save(base.join(name))
        .map_err(|e: ImageError| e.to_string())
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
fn capture_w2_desktop_shots(base: &Path) -> Result<(), String> {
    let mut demo: Studio = Darkroom::session(1440, 900, true)?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(demo.get_mut_app());
    ui.step_frames(6).map_err(map_w2_err)?;
    click_w2(&mut ui, "分屏")?;
    click_w2(&mut ui, "标尺")?;
    click_w2(&mut ui, "网格")?;
    click_w2(&mut ui, "导航")?;
    ui.step_frames(5).map_err(map_w2_err)?;
    save_w2_png(&ui, base, "w2_canvas_split_wipe_rulers_1440x900.png")?;
    click_w2(&mut ui, "分屏")?;
    click_w2(&mut ui, "标尺")?;
    click_w2(&mut ui, "导航")?;
    click_w2(&mut ui, "网格")?;
    click_w2(&mut ui, "网格")?;
    click_w2(&mut ui, "网格")?;
    click_w2(&mut ui, "示波器")?;
    wait_w2_text(&mut ui, "示波器已更新")?;
    click_w2(&mut ui, "伪色")?;
    wait_w2_text(&mut ui, "诊断视图已更新")?;
    ui.step_frames(6).map_err(map_w2_err)?;
    save_w2_png(&ui, base, "w2_scopes_cie1931_false_color_1440x900.png")?;
    click_w2(&mut ui, "伪色")?;
    click_w2(&mut ui, "多轨视频")?;
    click_w2(&mut ui, "+色块片段")?;
    click_w2(&mut ui, "+视频轨")?;
    click_w2(&mut ui, "+文字标题")?;
    click_w2(&mut ui, "叠化转场")?;
    for _ in 0..14 {
        click_w2(&mut ui, "下帧")?;
    }
    for _ in 0..30 {
        ui.step().map_err(map_w2_err)?;
        sleep(Duration::from_millis(12));
    }
    save_w2_png(&ui, base, "w2_video_multitrack_timeline_1440x900.png")?;
    Ok(())
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
fn capture_w2_device_shot(
    base: &Path,
    w: u32,
    h: u32,
    light: bool,
    name: &str,
) -> Result<(), String> {
    let mut session: Studio = Darkroom::session(w, h, true)?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(session.get_mut_app());
    ui.step_frames(6).map_err(map_w2_err)?;
    if light && ui.exists(&UiSelector::ByText("浅色".into())) {
        click_w2(&mut ui, "浅色")?;
        ui.step_frames(5).map_err(map_w2_err)?;
    }
    save_w2_png(&ui, base, name)
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn r87_r89_responsive_tablet_mobile_pwa_and_19_rule_visual_qa() -> Result<(), String> {
    let manifest_raw: String =
        fs::read_to_string("web/manifest.json").map_err(|e: Error| e.to_string())?;
    let manifest: Value = match from_str(&manifest_raw) {
        Ok(val) => val,
        Err(err) => return Err(err.to_string()),
    };
    assert_eq!(manifest["display"].as_str(), Some("standalone"));
    let html_raw: String =
        fs::read_to_string("web/index.html").map_err(|e: Error| e.to_string())?;
    assert!(html_raw.contains("manifest.json"));
    assert!(html_raw.contains("pointer_ex"));
    assert!(html_raw.contains("contextmenu"));
    assert!(html_raw.contains("paste"));
    assert!(html_raw.contains("darkroomDownload"));
    for (w, h) in [(1440, 900), (1280, 800), (768, 1024), (390, 844)] {
        audit_w2_viewport(w, h)?;
    }
    #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
    #[cfg(not(target_env = "ohos"))]
    if let Some(shot_dir) = var_os("DARKROOM_W2_SCREENSHOT_DIR") {
        let base: PathBuf = PathBuf::from(shot_dir);
        capture_w2_desktop_shots(&base)?;
        capture_w2_device_shot(&base, 768, 1024, true, "w2_tablet_768x1024_light.png")?;
        capture_w2_device_shot(&base, 390, 844, false, "w2_mobile_390x844_dark.png")?;
    }
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
fn audit_w2_video_multitrack(light: bool) -> Result<(), String> {
    let img: Rgba32FImage = Rgba32FImage::from_fn(96, 64, |x: u32, y: u32| {
        Rgba([x as f32 / 96.0, y as f32 / 64.0, 0.35, 1.0])
    });
    let mut studio: Studio = Darkroom::session_with_document(1440, 900, true, Document::new(img)?)?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
    ui.step_frames(6).map_err(map_w2_err)?;
    if light {
        click_w2(&mut ui, "浅色")?;
    }
    click_w2(&mut ui, "多轨视频")?;
    click_w2(&mut ui, "+色块片段")?;
    click_w2(&mut ui, "+视频轨")?;
    click_w2(&mut ui, "+文字标题")?;
    click_w2(&mut ui, "叠化转场")?;
    ui.step_frames(6).map_err(map_w2_err)?;
    let rep: UiAnomalyReport = ui.audit_ui_anomalies_default();
    assert_eq!(
        rep.get_error_count(),
        0,
        "video multitrack light={light} errors: {:?}",
        rep.get_findings()
    );
    #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
    #[cfg(not(target_env = "ohos"))]
    if light && let Some(shot_dir) = var_os("DARKROOM_W2_SCREENSHOT_DIR") {
        let base: PathBuf = PathBuf::from(shot_dir);
        save_w2_png(&ui, &base, "w2_video_multitrack_light_1440x900.png")?;
    }
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
fn audit_w2_crop_quickmask_and_en() -> Result<(), String> {
    let img: Rgba32FImage = Rgba32FImage::from_fn(128, 96, |x: u32, y: u32| {
        Rgba([x as f32 / 128.0, y as f32 / 96.0, 0.4, 1.0])
    });
    let mut doc: Document = Document::new(img)?;
    doc.edit(Edit::Rect(24, 18, 72, 54))?;
    let mut studio: Studio = Darkroom::session_with_document(1440, 900, true, doc)?;
    {
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        ui.step_frames(6).map_err(map_w2_err)?;
        click_w2(&mut ui, "裁")?;
        assert!(ui.exists(&UiSelector::ByText("应用裁切".into())));
        assert!(ui.exists(&UiSelector::ByText("选".into())));
        assert!(ui.exists(&UiSelector::ByText("笔".into())));
        assert!(ui.exists(&UiSelector::ByText("手".into())));
        assert!(ui.exists(&UiSelector::ByText("100%".into())));
        #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
        #[cfg(not(target_env = "ohos"))]
        if let Some(shot_dir) = var_os("DARKROOM_W2_SCREENSHOT_DIR") {
            let base: PathBuf = PathBuf::from(shot_dir);
            save_w2_png(&ui, &base, "w2_crop_box_1440x900.png")?;
        }
        click_w2(&mut ui, "取消裁切")?;
        click_w2(&mut ui, "分屏")?;
    }
    send_w2_key(&mut studio, KeyCode::Character('q'), Modifiers::default());
    {
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        ui.step_frames(5).map_err(map_w2_err)?;
        let qm_rep: UiAnomalyReport = ui.audit_ui_anomalies_default();
        assert_eq!(
            qm_rep.get_error_count(),
            0,
            "quick_mask + split_wipe errors: {:?}",
            qm_rep.get_findings()
        );
        click_w2(&mut ui, "分屏")?;
        click_w2(&mut ui, "浅色")?;
        click_w2(&mut ui, "EN")?;
        for en_lbl in ["Tone", "Split", "Side", "Rulers", "Grid", "Nav", "Fit"] {
            assert!(
                ui.exists(&UiSelector::ByText(en_lbl.into())),
                "missing EN canvas/tab label: {en_lbl}"
            );
        }
        click_w2(&mut ui, "Scopes")?;
        wait_w2_text(&mut ui, "Dynamic Range")?;
        for sc_lbl in ["Off", "IRE", "Zebra", "Peak", "Gamut"] {
            assert!(
                ui.exists(&UiSelector::ByText(sc_lbl.into())),
                "missing EN scope diag button: {sc_lbl}"
            );
        }
        click_w2(&mut ui, "Zebra")?;
        wait_w2_text(&mut ui, "Diagnostic overlay updated")?;
        ui.step_frames(6).map_err(map_w2_err)?;
        let en_rep: UiAnomalyReport = ui.audit_ui_anomalies_default();
        assert_eq!(
            en_rep.get_error_count(),
            0,
            "EN light scopes errors: {:?}",
            en_rep.get_findings()
        );
        #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
        #[cfg(not(target_env = "ohos"))]
        if let Some(shot_dir) = var_os("DARKROOM_W2_SCREENSHOT_DIR") {
            let base: PathBuf = PathBuf::from(shot_dir);
            save_w2_png(&ui, &base, "w2_scopes_light_en_1440x900.png")?;
        }
    }
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn w2_bounce_regression_zorder_crop_dock_en_and_themes() -> Result<(), String> {
    audit_w2_video_multitrack(false)?;
    audit_w2_video_multitrack(true)?;
    audit_w2_crop_quickmask_and_en()?;
    Ok(())
}
