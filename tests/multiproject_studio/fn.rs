use super::*;

fn map_w5_err(e: AutomationError) -> String {
    format!("{e:?}")
}

fn wait_w5_idle(ui: &mut UiAutomator<'_>) -> Result<(), String> {
    for _ in 0..320 {
        ui.step().map_err(map_w5_err)?;
        let busy_work: bool = ui.exists(&UiSelector::ByTextContains("处理中".into()));
        let busy_wait: bool = ui.exists(&UiSelector::ByTextContains("请等待".into()));
        let busy_prog: bool = ui.exists(&UiSelector::ByText("取消任务".into()));
        let busy_prog_en: bool = ui.exists(&UiSelector::ByText("Cancel".into()));
        if !busy_work && !busy_wait && !busy_prog && !busy_prog_en {
            ui.step_frames(4).map_err(map_w5_err)?;
            return Ok(());
        }
        sleep(Duration::from_millis(12));
    }
    Err("timed out waiting for multi-project studio idle".into())
}

fn click_w5(ui: &mut UiAutomator<'_>, text: &str) -> Result<(), String> {
    let sel: UiSelector = UiSelector::ByText(text.into());
    ui.click(&sel).map_err(map_w5_err)?;
    ui.step_frames(4).map_err(map_w5_err)?;
    wait_w5_idle(ui)
}

fn click_w5_nowait(ui: &mut UiAutomator<'_>, text: &str) -> Result<(), String> {
    let sel: UiSelector = UiSelector::ByText(text.into());
    ui.click(&sel).map_err(map_w5_err)?;
    ui.step_frames(2).map_err(map_w5_err)?;
    Ok(())
}

fn assert_zero_w5_anomalies(ui: &mut UiAutomator<'_>, label: &str) {
    for _ in 0..40 {
        if !ui.app_ref().get_scene().has_active_transitions() {
            break;
        }
        sleep(Duration::from_millis(16));
        let _: Result<FrameStats, AutomationError> = ui.step();
    }
    let rep: UiAnomalyReport = ui.audit_ui_anomalies_default();
    assert_eq!(
        rep.get_error_count(),
        0,
        "{label} anomaly errors: {:?}",
        rep.get_findings()
    );
    assert_eq!(
        rep.get_warning_count(),
        0,
        "{label} anomaly warnings: {:?}",
        rep.get_findings()
    );
}

fn collect_w5_en_cjk_leaks(studio: &Studio) -> Vec<String> {
    let cmds: &[DrawCommand] = studio
        .get_app()
        .get_renderer()
        .get_display_list()
        .get_commands();
    let mut leaks: Vec<String> = Vec::new();
    for cmd in cmds {
        if let DrawCommand::TextRun { text, .. } = cmd {
            if text == "中" {
                continue;
            }
            if text
                .chars()
                .any(|c: char| ('\u{4E00}'..='\u{9FFF}').contains(&c))
            {
                leaks.push(text.clone());
            }
        }
    }
    leaks.sort();
    leaks.dedup();
    leaks
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
fn save_w5_png(ui: &UiAutomator<'_>, dir: &Path, name: &str) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|e: Error| e.to_string())?;
    let (w, h, rgba): (u32, u32, Vec<u8>) = ui
        .capture_rgba_snapshot()
        .ok_or_else(|| format!("missing framebuffer for {name}"))?;
    let img: ImageBuffer<Rgba<u8>, Vec<u8>> =
        ImageBuffer::from_raw(w, h, rgba).ok_or_else(|| format!("bad rgba size for {name}"))?;
    img.save(dir.join(name))
        .map_err(|e: ImageError| e.to_string())
}

#[cfg(not(target_arch = "wasm32"))]
fn synthetic_w5_warm_gradient(w: u32, h: u32) -> Rgba32FImage {
    let mut img: Rgba32FImage = Rgba32FImage::new(w, h);
    for y in 0..h {
        for x in 0..w {
            let u: f32 = x as f32 / w.max(1) as f32;
            let v: f32 = y as f32 / h.max(1) as f32;
            let r: f32 = 0.65 + 0.25 * u;
            let g: f32 = 0.34 + 0.20 * (1.0 - v);
            let b: f32 = 0.14 + 0.10 * v;
            img.put_pixel(x, y, Rgba([r, g, b, 1.0]));
        }
    }
    img
}

#[cfg(not(target_arch = "wasm32"))]
fn dispatch_w5_ok(studio: &mut Studio, req: Value) -> Result<Value, String> {
    let raw: String = studio.dispatch_agent_json(&req.to_string());
    let parsed: Value = from_str::<Value>(&raw)
        .ok()
        .ok_or_else(|| format!("invalid json: {raw}"))?;
    if parsed["ok"].as_bool() != Some(true) {
        return Err(format!("agent call failed: {raw}"));
    }
    Ok(parsed)
}

#[cfg(not(target_arch = "wasm32"))]
fn probe_rgb(studio: &mut Studio, sid: &str, x: u32, y: u32) -> Result<[f64; 3], String> {
    let res: Value = dispatch_w5_ok(
        studio,
        json!({"tool": "inspect.probe_color", "session_id": sid, "args": {"x": x, "y": y}}),
    )?;
    let arr: &Vec<Value> = res["result"]["sample"]["linear_rgba"]
        .as_array()
        .ok_or_else(|| format!("missing linear_rgba in {res}"))?;
    Ok([
        arr.first().and_then(Value::as_f64).unwrap_or(0.0),
        arr.get(1).and_then(Value::as_f64).unwrap_or(0.0),
        arr.get(2).and_then(Value::as_f64).unwrap_or(0.0),
    ])
}

#[cfg(not(target_arch = "wasm32"))]
fn layer_count(studio: &mut Studio, sid: &str) -> Result<usize, String> {
    let res: Value = dispatch_w5_ok(
        studio,
        json!({"tool": "layer.list", "session_id": sid, "args": {}}),
    )?;
    Ok(res["result"]["layers"].as_array().map_or(0, Vec::len))
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn w5_six_mixed_photo_video_tabs_instant_switch_isolation_and_ram_telemetry() -> Result<(), String>
{
    let doc: Document = Document::new(synthetic_w5_warm_gradient(256, 192))?;
    let mut studio: Studio = Darkroom::session_with_document(1440, 900, true, doc)?;
    {
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        ui.step_frames(6).map_err(map_w5_err)?;
        click_w5(&mut ui, "EN")?;
        click_w5(&mut ui, "+Photo")?;
        click_w5(&mut ui, "+Video")?;
        click_w5(&mut ui, "Fork")?;
        click_w5(&mut ui, "+Photo")?;
        click_w5(&mut ui, "Fork")?;
        assert!(
            ui.exists(&UiSelector::ByTextContains("6 Projects ·".into())),
            "RAM pill must display 6 Projects"
        );
        assert!(ui.exists(&UiSelector::ByText("Canvas 1".into())));
        assert!(ui.exists(&UiSelector::ByText("Canvas 2".into())));
        assert!(ui.exists(&UiSelector::ByText("[V] Video 3".into())));
        assert!(ui.exists(&UiSelector::ByText("[V] Fork 4".into())));
        assert!(ui.exists(&UiSelector::ByText("Canvas 5".into())));
        assert!(ui.exists(&UiSelector::ByText("Fork 6".into())));
        assert_zero_w5_anomalies(&mut ui, "w5_6tabs_dark_en");
        if let Some(shot_dir) = var_os("DARKROOM_W5_SCREENSHOT_DIR") {
            save_w5_png(
                &ui,
                Path::new(&shot_dir),
                "w5_mixed_6tabs_dark_en_1440x900.png",
            )?;
        }
        click_w5(&mut ui, "Canvas 1")?;
        click_w5(&mut ui, "Rulers")?;
        click_w5(&mut ui, "Zoom +").ok();
        let t0: Instant = Instant::now();
        ui.click(&UiSelector::ByText("[V] Video 3".into()))
            .map_err(map_w5_err)?;
        ui.step().map_err(map_w5_err)?;
        ui.click(&UiSelector::ByText("Canvas 2".into()))
            .map_err(map_w5_err)?;
        ui.step().map_err(map_w5_err)?;
        ui.click(&UiSelector::ByText("Canvas 1".into()))
            .map_err(map_w5_err)?;
        ui.step().map_err(map_w5_err)?;
        let switch_total_ms: f64 = t0.elapsed().as_secs_f64() * 1000.0;
        assert!(
            switch_total_ms < 250.0,
            "3 mixed Photo/Video tab switches took too long: {switch_total_ms:.2}ms"
        );
        click_w5(&mut ui, "Light")?;
        assert_zero_w5_anomalies(&mut ui, "w5_6tabs_light_en");
    }
    let leaks: Vec<String> = collect_w5_en_cjk_leaks(&studio);
    assert!(leaks.is_empty(), "EN 6-tab bar leaked CJK: {leaks:?}");
    {
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        click_w5(&mut ui, "中")?;
        assert!(
            ui.exists(&UiSelector::ByTextContains("6 项目 ·".into())),
            "ZH RAM pill must localize to 6 项目"
        );
        assert_zero_w5_anomalies(&mut ui, "w5_6tabs_light_zh");
        let close_btns: Vec<AiLayoutNode> = ui.query_all(&UiSelector::ByText("×".into()));
        assert_eq!(close_btns.len(), 6, "expected 6 tab close buttons");
        let last_close: &AiLayoutNode = close_btns
            .last()
            .ok_or_else(|| "missing tab close button".to_owned())?;
        ui.click(&UiSelector::ByNodeIndex(last_close.get_node_index()))
            .map_err(map_w5_err)?;
        ui.step_frames(4).map_err(map_w5_err)?;
        assert!(
            ui.exists(&UiSelector::ByTextContains("5 项目 ·".into())),
            "closing 6th tab must decrement count to 5 项目"
        );
    }
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn w5_dual_project_split_view_focus_click_sync_grade_and_copy_layer_to_b() -> Result<(), String> {
    let doc: Document = Document::new(synthetic_w5_warm_gradient(256, 192))?;
    let mut studio: Studio = Darkroom::session_with_document(1440, 900, true, doc)?;
    {
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        ui.step_frames(6).map_err(map_w5_err)?;
        click_w5(&mut ui, "EN")?;
        click_w5(&mut ui, "+Photo")?;
        click_w5(&mut ui, "+Video")?;
        click_w5(&mut ui, "Canvas 1")?;
        click_w5(&mut ui, "Dual Project")?;
        assert!(
            ui.exists(&UiSelector::ByTextContains(
                "Dual A: Canvas 1  |  B: Canvas 2".into()
            )),
            "Dual-Project bar must display A=Canvas 1 | B=Canvas 2"
        );
        assert_zero_w5_anomalies(&mut ui, "w5_dual_photo_photo_dark_en");
        if let Some(shot_dir) = var_os("DARKROOM_W5_SCREENSHOT_DIR") {
            save_w5_png(
                &ui,
                Path::new(&shot_dir),
                "w5_dual_project_dark_en_1440x900.png",
            )?;
        }
    }
    let cmds: &[DrawCommand] = studio
        .get_app()
        .get_renderer()
        .get_display_list()
        .get_commands();
    let mut has_badge_a: bool = false;
    let mut has_badge_b: bool = false;
    let mut canvas_imgs: usize = 0;
    for cmd in cmds {
        match cmd {
            DrawCommand::TextRun { text, .. } => {
                if text.contains("A · Canvas 1 [Photo]") {
                    has_badge_a = true;
                }
                if text.contains("B · Canvas 2 [Photo]") {
                    has_badge_b = true;
                }
            }
            DrawCommand::Image { .. } => {
                canvas_imgs += 1;
            }
            _ => {}
        }
    }
    assert!(
        has_badge_a && has_badge_b && canvas_imgs >= 2,
        "Dual-Project Split View did not draw both A and B panes (a={has_badge_a}, b={has_badge_b}, imgs={canvas_imgs})"
    );
    let b_before_rgb: [f64; 3] = probe_rgb(&mut studio, "proj-2", 64, 64)?;
    let b_layers_before: usize = layer_count(&mut studio, "proj-2")?;
    {
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        click_w5(&mut ui, "Sync Grade")?;
    }
    let b_after_grade_rgb: [f64; 3] = probe_rgb(&mut studio, "proj-2", 64, 64)?;
    assert!(
        b_after_grade_rgb[0] > b_before_rgb[0] + 0.10,
        "Sync Grade did not transfer warm Project A look to Project B ({b_before_rgb:?} -> {b_after_grade_rgb:?})"
    );
    {
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        click_w5(&mut ui, "Copy Layer -> B")?;
    }
    let b_layers_after: usize = layer_count(&mut studio, "proj-2")?;
    assert_eq!(
        b_layers_after,
        b_layers_before + 1,
        "Copy Layer -> B must add a new layer directly to Project B"
    );
    {
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        click_w5(&mut ui, "Next B")?;
        assert!(
            ui.exists(&UiSelector::ByTextContains("B: Video 3".into())),
            "Next B must cycle secondary pane to Video 3"
        );
        click_w5(&mut ui, "Light")?;
        assert_zero_w5_anomalies(&mut ui, "w5_dual_photo_video_light_en");
        if let Some(shot_dir) = var_os("DARKROOM_W5_SCREENSHOT_DIR") {
            save_w5_png(
                &ui,
                Path::new(&shot_dir),
                "w5_dual_project_light_en_1440x900.png",
            )?;
        }
        let canvas_node: AiLayoutNode = ui
            .query(&UiSelector::ByA11yLabel("影像画布".into()))
            .map_err(map_w5_err)?;
        let cb: AiRect = canvas_node.get_screen_bounds();
        ui.click_at(
            cb.get_x() + cb.get_width() * 0.75,
            cb.get_y() + cb.get_height() * 0.5,
        )
        .map_err(map_w5_err)?;
        ui.step_frames(6).map_err(map_w5_err)?;
        assert!(
            ui.exists(&UiSelector::ByTextContains(
                "Dual A: Video 3  |  B: Canvas 1".into()
            )),
            "clicking Right Pane B must focus Video 3 and swap A <-> B"
        );
    }
    let leaks: Vec<String> = collect_w5_en_cjk_leaks(&studio);
    assert!(leaks.is_empty(), "EN Dual-Project leaked CJK: {leaks:?}");
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn w5_per_project_isolated_async_job_allows_concurrent_tab_b_editing() -> Result<(), String> {
    let doc: Document = Document::new(synthetic_w5_warm_gradient(768, 512))?;
    let mut studio: Studio = Darkroom::session_with_document(1440, 900, true, doc)?;
    {
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        ui.step_frames(6).map_err(map_w5_err)?;
        click_w5(&mut ui, "EN")?;
        click_w5(&mut ui, "+Photo")?;
        click_w5(&mut ui, "Canvas 1")?;
    }
    let tab_a_before: [f64; 3] = probe_rgb(&mut studio, "proj-1", 384, 256)?;
    let tab_b_before: [f64; 3] = probe_rgb(&mut studio, "proj-2", 64, 64)?;
    {
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        click_w5(&mut ui, "Pro Develop")?;
        click_w5_nowait(&mut ui, "Orton Glow")?;
        click_w5_nowait(&mut ui, "Canvas 2")?;
        click_w5(&mut ui, "Layers")?;
        click_w5(&mut ui, "New")?;
        wait_w5_idle(&mut ui)?;
        assert_zero_w5_anomalies(&mut ui, "w5_isolated_job_done");
    }
    let tab_a_after: [f64; 3] = probe_rgb(&mut studio, "proj-1", 384, 256)?;
    let tab_b_after: [f64; 3] = probe_rgb(&mut studio, "proj-2", 64, 64)?;
    let tab_b_layers: usize = layer_count(&mut studio, "proj-2")?;
    assert_eq!(
        tab_b_layers, 2,
        "editing Tab B while Tab A ran Orton Glow must commit smoothly on Tab B"
    );
    let delta_a: f64 = (tab_a_after[0] - tab_a_before[0]).abs()
        + (tab_a_after[1] - tab_a_before[1]).abs()
        + (tab_a_after[2] - tab_a_before[2]).abs();
    let delta_b: f64 = (tab_b_after[0] - tab_b_before[0]).abs()
        + (tab_b_after[1] - tab_b_before[1]).abs()
        + (tab_b_after[2] - tab_b_before[2]).abs();
    assert!(
        delta_a > 0.002,
        "Tab A Orton Glow background result did not land in Tab A ({tab_a_before:?} -> {tab_a_after:?})"
    );
    assert!(
        delta_b < 0.001,
        "Tab A Orton Glow clobbered Tab B pixels ({tab_b_before:?} -> {tab_b_after:?})"
    );
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn w5_multiproject_agent_hydration_and_parallel_all_tabs_ai_execution() -> Result<(), String> {
    let doc: Document = Document::new(synthetic_w5_warm_gradient(192, 128))?;
    let mut studio: Studio = Darkroom::session_with_document(1440, 900, true, doc)?;
    {
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        ui.step_frames(6).map_err(map_w5_err)?;
        click_w5(&mut ui, "EN")?;
        click_w5(&mut ui, "+Photo")?;
        click_w5(&mut ui, "+Video")?;
        click_w5(&mut ui, "Canvas 1")?;
        click_w5(&mut ui, "Fork")?;
    }
    let sessions: Value = dispatch_w5_ok(&mut studio, json!({"tool": "session.list", "args": {}}))?;
    let sid_list: Vec<&str> = sessions["result"]["sessions"]
        .as_array()
        .map(|arr: &Vec<Value>| {
            arr.iter()
                .filter_map(|v: &Value| v["session_id"].as_str())
                .collect()
        })
        .unwrap_or_default();
    for expected in [
        "proj-1",
        "proj-2",
        "proj-3",
        "proj-4",
        "live-photo",
        "live-video",
    ] {
        assert!(
            sid_list.contains(&expected),
            "missing hydrated session {expected} in {sid_list:?}"
        );
    }
    let p1_before: [f64; 3] = probe_rgb(&mut studio, "proj-1", 64, 64)?;
    let p2_before: [f64; 3] = probe_rgb(&mut studio, "proj-2", 64, 64)?;
    let p4_before: [f64; 3] = probe_rgb(&mut studio, "proj-4", 64, 64)?;
    let prev1: Value = dispatch_w5_ok(
        &mut studio,
        json!({"tool": "inspect.preview_image", "session_id": "proj-1", "args": {"max_dim": 64}}),
    )?;
    let b64_p1_before: String = prev1["result"]["data_base64"]
        .as_str()
        .unwrap_or("")
        .to_owned();
    let prev1_hit: Value = dispatch_w5_ok(
        &mut studio,
        json!({"tool": "inspect.preview_image", "session_id": "proj-1", "args": {"max_dim": 64}}),
    )?;
    assert_eq!(prev1_hit["result"]["cache_hit"].as_bool(), Some(true));
    let _: Value = dispatch_w5_ok(
        &mut studio,
        json!({
            "tool": "develop.adjust",
            "session_id": "proj-2",
            "args": {"adjustments": {"exposure": 1.0}}
        }),
    )?;
    let p2_direct: [f64; 3] = probe_rgb(&mut studio, "proj-2", 64, 64)?;
    assert!(
        p2_direct[0] > p2_before[0] + 0.04,
        "direct agent edit on non-active proj-2 did not persist ({p2_before:?} -> {p2_direct:?})"
    );
    {
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        click_w5(&mut ui, "Agent")?;
        click_w5(&mut ui, "Run AI Across All Tabs (Parallel)")?;
        assert!(
            ui.exists(&UiSelector::ByTextContains("4/4 ·".into())),
            "Parallel Multi-Tab AI must display 4/4 completion telemetry"
        );
        assert!(ui.exists(&UiSelector::ByTextContains("proj-1".into())));
        assert!(ui.exists(&UiSelector::ByTextContains("proj-2".into())));
        assert!(ui.exists(&UiSelector::ByTextContains("proj-3".into())));
        assert!(ui.exists(&UiSelector::ByTextContains("proj-4".into())));
        assert_zero_w5_anomalies(&mut ui, "w5_parallel_ai_dark_en");
        if let Some(shot_dir) = var_os("DARKROOM_W5_SCREENSHOT_DIR") {
            save_w5_png(
                &ui,
                Path::new(&shot_dir),
                "w5_parallel_multitab_ai_dark_en_1440x900.png",
            )?;
        }
    }
    let p1_after: [f64; 3] = probe_rgb(&mut studio, "proj-1", 64, 64)?;
    let p2_after: [f64; 3] = probe_rgb(&mut studio, "proj-2", 64, 64)?;
    let p4_after: [f64; 3] = probe_rgb(&mut studio, "proj-4", 64, 64)?;
    assert!(
        p1_after[0] > p1_before[0] + 0.05,
        "Parallel AI did not brighten proj-1 ({p1_before:?} -> {p1_after:?})"
    );
    assert!(
        p2_after[0] > p2_direct[0] + 0.02,
        "Parallel AI did not brighten proj-2 ({p2_direct:?} -> {p2_after:?})"
    );
    assert!(
        p4_after[0] > p4_before[0] + 0.05,
        "Parallel AI did not brighten proj-4 ({p4_before:?} -> {p4_after:?})"
    );
    let prev1_after: Value = dispatch_w5_ok(
        &mut studio,
        json!({"tool": "inspect.preview_image", "session_id": "proj-1", "args": {"max_dim": 64}}),
    )?;
    assert_eq!(
        prev1_after["result"]["cache_hit"].as_bool(),
        Some(false),
        "Parallel AI update must invalidate proj-1 preview cache"
    );
    assert_ne!(
        prev1_after["result"]["data_base64"].as_str().unwrap_or(""),
        b64_p1_before,
        "proj-1 preview image after Parallel AI must differ from pre-edit cache"
    );
    let leaks: Vec<String> = collect_w5_en_cjk_leaks(&studio);
    assert!(
        leaks.is_empty(),
        "EN Parallel Multi-Tab AI Console leaked CJK: {leaks:?}"
    );
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn w5_bounce_302_live_photo_and_proj_active_bidirectional_sync_and_cache() -> Result<(), String> {
    let doc: Document = Document::new(synthetic_w5_warm_gradient(128, 96))?;
    let mut studio: Studio = Darkroom::session_with_document(1440, 900, true, doc)?;
    let p1_init: [f64; 3] = probe_rgb(&mut studio, "proj-1", 64, 48)?;
    let lp_init: [f64; 3] = probe_rgb(&mut studio, "live-photo", 64, 48)?;
    assert!((p1_init[0] - lp_init[0]).abs() < 1.0e-4);
    let lp_prev1: Value = dispatch_w5_ok(
        &mut studio,
        json!({"tool": "inspect.preview_image", "session_id": "live-photo", "args": {"max_dim": 64}}),
    )?;
    let lp_b64_init: String = lp_prev1["result"]["data_base64"]
        .as_str()
        .unwrap_or("")
        .to_owned();
    let lp_prev_hit: Value = dispatch_w5_ok(
        &mut studio,
        json!({"tool": "inspect.preview_image", "session_id": "live-photo", "args": {"max_dim": 64}}),
    )?;
    assert_eq!(lp_prev_hit["result"]["cache_hit"].as_bool(), Some(true));
    let p1_prev1: Value = dispatch_w5_ok(
        &mut studio,
        json!({"tool": "inspect.preview_image", "session_id": "proj-1", "args": {"max_dim": 64}}),
    )?;
    let p1_b64_init: String = p1_prev1["result"]["data_base64"]
        .as_str()
        .unwrap_or("")
        .to_owned();
    let p1_prev_hit: Value = dispatch_w5_ok(
        &mut studio,
        json!({"tool": "inspect.preview_image", "session_id": "proj-1", "args": {"max_dim": 64}}),
    )?;
    assert_eq!(p1_prev_hit["result"]["cache_hit"].as_bool(), Some(true));
    let _: Value = dispatch_w5_ok(
        &mut studio,
        json!({
            "tool": "develop.adjust",
            "session_id": "proj-1",
            "args": {"adjustments": {"exposure": 1.5}}
        }),
    )?;
    let p1_bright: [f64; 3] = probe_rgb(&mut studio, "proj-1", 64, 48)?;
    let lp_bright: [f64; 3] = probe_rgb(&mut studio, "live-photo", 64, 48)?;
    assert!(
        (lp_bright[0] - p1_bright[0]).abs() < 1.0e-3 && lp_bright[0] > lp_init[0] + 0.1,
        "editing proj-1 left live-photo desynced (proj-1={p1_bright:?}, live-photo={lp_bright:?})"
    );
    let lp_prev_after: Value = dispatch_w5_ok(
        &mut studio,
        json!({"tool": "inspect.preview_image", "session_id": "live-photo", "args": {"max_dim": 64}}),
    )?;
    assert_eq!(
        lp_prev_after["result"]["cache_hit"].as_bool(),
        Some(false),
        "editing proj-1 must invalidate live-photo preview cache"
    );
    assert_ne!(
        lp_prev_after["result"]["data_base64"]
            .as_str()
            .unwrap_or(""),
        lp_b64_init,
        "live-photo preview remained stale after proj-1 edit"
    );
    let _: Value = dispatch_w5_ok(
        &mut studio,
        json!({"tool": "inspect.preview_image", "session_id": "proj-1", "args": {"max_dim": 64}}),
    )?;
    let _: Value = dispatch_w5_ok(
        &mut studio,
        json!({
            "tool": "develop.adjust",
            "session_id": "live-photo",
            "args": {"adjustments": {"exposure": -1.5}}
        }),
    )?;
    let lp_dark: [f64; 3] = probe_rgb(&mut studio, "live-photo", 64, 48)?;
    let p1_dark: [f64; 3] = probe_rgb(&mut studio, "proj-1", 64, 48)?;
    assert!(
        (p1_dark[0] - lp_dark[0]).abs() < 1.0e-3 && p1_dark[0] < p1_bright[0] - 0.1,
        "editing live-photo left proj-1 desynced (live-photo={lp_dark:?}, proj-1={p1_dark:?})"
    );
    let p1_prev_after: Value = dispatch_w5_ok(
        &mut studio,
        json!({"tool": "inspect.preview_image", "session_id": "proj-1", "args": {"max_dim": 64}}),
    )?;
    assert_eq!(
        p1_prev_after["result"]["cache_hit"].as_bool(),
        Some(false),
        "editing live-photo must invalidate proj-1 preview cache"
    );
    assert!(
        !p1_b64_init.is_empty()
            && !p1_prev_after["result"]["data_base64"]
                .as_str()
                .unwrap_or("")
                .is_empty()
    );
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn w5_bounce_302_dual_project_guarded_outside_photo_and_video_workspaces() -> Result<(), String> {
    let doc: Document = Document::new(synthetic_w5_warm_gradient(192, 128))?;
    let mut studio: Studio = Darkroom::session_with_document(1440, 900, true, doc)?;
    {
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        ui.step_frames(6).map_err(map_w5_err)?;
        click_w5(&mut ui, "EN")?;
        click_w5(&mut ui, "+Photo")?;
        click_w5(&mut ui, "Canvas 1")?;
        click_w5(&mut ui, "Dual Project")?;
        click_w5(&mut ui, "Agent")?;
    }
    let has_dual_in_agent: bool = studio
        .get_app()
        .get_renderer()
        .get_display_list()
        .get_commands()
        .iter()
        .any(|cmd: &DrawCommand| {
            matches!(
                cmd,
                DrawCommand::TextRun { text, .. }
                    if text.contains("A · ") || text.contains("B · ")
            )
        });
    assert!(
        !has_dual_in_agent,
        "Dual-Project split badges leaked into Agent workspace canvas"
    );
    {
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        let canvas_node: AiLayoutNode = ui
            .query(&UiSelector::ByA11yLabel("影像画布".into()))
            .map_err(map_w5_err)?;
        let cb: AiRect = canvas_node.get_screen_bounds();
        ui.click_at(
            cb.get_x() + cb.get_width() * 0.75,
            cb.get_y() + cb.get_height() * 0.5,
        )
        .map_err(map_w5_err)?;
        ui.step_frames(4).map_err(map_w5_err)?;
        click_w5(&mut ui, "Scopes")?;
        let has_dual_in_scopes: bool = ui
            .app_ref()
            .get_renderer()
            .get_display_list()
            .get_commands()
            .iter()
            .any(|cmd: &DrawCommand| {
                matches!(
                    cmd,
                    DrawCommand::TextRun { text, .. }
                        if text.contains("A · ") || text.contains("B · ")
                )
            });
        assert!(
            !has_dual_in_scopes,
            "Dual-Project split badges leaked into Scopes workspace"
        );
        click_w5(&mut ui, "Photo")?;
        assert!(
            ui.exists(&UiSelector::ByTextContains(
                "Dual A: Canvas 1  |  B: Canvas 2".into()
            )),
            "right-half click in Agent workspace wrongly switched active tab away from Canvas 1"
        );
    }
    let resumed_dual: bool = studio
        .get_app()
        .get_renderer()
        .get_display_list()
        .get_commands()
        .iter()
        .any(|cmd: &DrawCommand| {
            matches!(cmd, DrawCommand::TextRun { text, .. } if text.contains("A · Canvas 1"))
        });
    assert!(
        resumed_dual,
        "Dual-Project split view did not resume when returning to Photo workspace"
    );
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn w5_bounce_302_zh_closed_tab_label_and_parallel_ai_cancel() -> Result<(), String> {
    let doc: Document = Document::new(synthetic_w5_warm_gradient(768, 512))?;
    let mut studio: Studio = Darkroom::session_with_document(1440, 900, true, doc)?;
    {
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        ui.step_frames(6).map_err(map_w5_err)?;
        click_w5(&mut ui, "+新标签")?;
        click_w5(&mut ui, "+新标签")?;
        let close_btns: Vec<AiLayoutNode> = ui.query_all(&UiSelector::ByText("×".into()));
        assert_eq!(close_btns.len(), 3);
        let first_close: &AiLayoutNode = close_btns
            .first()
            .ok_or_else(|| "missing first tab close button".to_owned())?;
        ui.click(&UiSelector::ByNodeIndex(first_close.get_node_index()))
            .map_err(map_w5_err)?;
        ui.step_frames(4).map_err(map_w5_err)?;
        click_w5(&mut ui, "AI 助手")?;
        assert!(
            !ui.exists(&UiSelector::ByTextContains("proj-1..proj-2".into())),
            "ZH hydrated session label falsely claimed closed proj-1..proj-2 after closing Tab 1"
        );
        assert!(
            ui.exists(&UiSelector::ByTextContains("已同步 2 个项目会话".into())),
            "ZH hydrated session label must show accurate count of 2 open sessions"
        );
    }
    let sessions: Value = dispatch_w5_ok(&mut studio, json!({"tool": "session.list", "args": {}}))?;
    let sids: Vec<&str> = sessions["result"]["sessions"]
        .as_array()
        .map(|arr: &Vec<Value>| {
            arr.iter()
                .filter_map(|v: &Value| v["session_id"].as_str())
                .collect()
        })
        .unwrap_or_default();
    assert!(!sids.contains(&"proj-1"));
    assert!(sids.contains(&"proj-2") && sids.contains(&"proj-3"));
    {
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        click_w5(&mut ui, "返回照片")?;
        click_w5(&mut ui, "分支")?;
        click_w5(&mut ui, "分支")?;
        click_w5(&mut ui, "AI 助手")?;
        ui.click(&UiSelector::ByText("并行AI全项目".into()))
            .map_err(map_w5_err)?;
        ui.step().map_err(map_w5_err)?;
        if ui.exists(&UiSelector::ByText("取消任务".into())) {
            ui.click(&UiSelector::ByText("取消任务".into()))
                .map_err(map_w5_err)?;
            wait_w5_idle(&mut ui)?;
            assert!(
                !ui.exists(&UiSelector::ByTextContains("4/4 ·".into())),
                "canceled parallel AI run should not publish completed 4/4 report"
            );
        } else {
            wait_w5_idle(&mut ui)?;
        }
    }
    Ok(())
}
