use super::*;

fn map_w4_err(e: AutomationError) -> String {
    format!("{e:?}")
}

fn wait_w4_idle(ui: &mut UiAutomator<'_>) -> Result<(), String> {
    for _ in 0..320 {
        ui.step().map_err(map_w4_err)?;
        let busy_work: bool = ui.exists(&UiSelector::ByTextContains("处理中".into()));
        let busy_wait: bool = ui.exists(&UiSelector::ByTextContains("请等待".into()));
        let busy_prog: bool = ui.exists(&UiSelector::ByText("取消任务".into()));
        let busy_prog_en: bool = ui.exists(&UiSelector::ByText("Cancel".into()));
        if !busy_work && !busy_wait && !busy_prog && !busy_prog_en {
            ui.step_frames(4).map_err(map_w4_err)?;
            return Ok(());
        }
        sleep(Duration::from_millis(12));
    }
    Err("timed out waiting for studio background worker idle".into())
}

fn click_w4(ui: &mut UiAutomator<'_>, text: &str) -> Result<(), String> {
    let sel: UiSelector = UiSelector::ByText(text.into());
    ui.click(&sel).map_err(map_w4_err)?;
    ui.step_frames(4).map_err(map_w4_err)?;
    wait_w4_idle(ui)
}

fn scroll_click_w4(ui: &mut UiAutomator<'_>, text: &str) -> Result<(), String> {
    let sel: UiSelector = UiSelector::ByText(text.into());
    ui.scroll_to_node(&sel).map_err(map_w4_err)?;
    ui.step_frames(3).map_err(map_w4_err)?;
    ui.click(&sel).map_err(map_w4_err)?;
    ui.step_frames(4).map_err(map_w4_err)?;
    wait_w4_idle(ui)
}

fn wait_w4_text(ui: &mut UiAutomator<'_>, needle: &str) -> Result<(), String> {
    for _ in 0..320 {
        ui.step().map_err(map_w4_err)?;
        if ui.exists(&UiSelector::ByTextContains(needle.into())) {
            return Ok(());
        }
        sleep(Duration::from_millis(12));
    }
    Err(format!("timed out waiting for text containing '{needle}'"))
}

fn assert_zero_w4_anomalies(ui: &mut UiAutomator<'_>, label: &str) {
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

fn collect_w4_en_cjk_leaks(studio: &Studio) -> Vec<String> {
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
fn save_w4_png(ui: &UiAutomator<'_>, dir: &Path, name: &str) -> Result<(), String> {
    let (w, h, rgba): (u32, u32, Vec<u8>) = ui
        .capture_rgba_snapshot()
        .ok_or_else(|| format!("missing framebuffer for {name}"))?;
    let buf: ImageBuffer<Rgba<u8>, Vec<u8>> =
        ImageBuffer::from_raw(w, h, rgba).ok_or_else(|| format!("bad rgba size for {name}"))?;
    buf.save(dir.join(name))
        .map_err(|e: ImageError| e.to_string())
}

#[cfg(not(target_arch = "wasm32"))]
fn synthetic_w4_starfield(w: u32, h: u32) -> Rgba32FImage {
    let mut img: Rgba32FImage = Rgba32FImage::from_fn(w, h, |x: u32, y: u32| {
        let fx: f32 = x as f32 / w.max(1) as f32;
        let fy: f32 = y as f32 / h.max(1) as f32;
        Rgba([
            0.06 + 0.14 * fx,
            0.08 + 0.08 * fy,
            0.12 + 0.10 * (1.0 - fx),
            1.0,
        ])
    });
    for gy in 0..3_u32 {
        for gx in 0..3_u32 {
            let cx: f32 = (gx as f32 + 0.5) * (w as f32 / 3.0);
            let cy: f32 = (gy as f32 + 0.5) * (h as f32 / 3.0);
            let y0: u32 = (cy - 6.0).max(0.0) as u32;
            let y1: u32 = ((cy + 6.0) as u32).min(h.saturating_sub(1));
            let x0: u32 = (cx - 6.0).max(0.0) as u32;
            let x1: u32 = ((cx + 6.0) as u32).min(w.saturating_sub(1));
            for py in y0..=y1 {
                for px in x0..=x1 {
                    let dx: f32 = px as f32 - cx;
                    let dy: f32 = py as f32 - cy;
                    let v: f32 = 0.90 * (-(dx * dx + dy * dy) / 4.5).exp();
                    let p: &mut Rgba<f32> = img.get_pixel_mut(px, py);
                    p.0[0] += v;
                    p.0[1] += v * 0.94;
                    p.0[2] += v * 0.88;
                }
            }
        }
    }
    img
}

fn dispatch_json_ok(studio: &mut Studio, req: Value) -> Result<Value, String> {
    let raw: String = studio.dispatch_agent_json(&req.to_string());
    let val: Value = from_str::<Value>(&raw).map_err(|e| e.to_string())?;
    assert_eq!(
        val.get("ok").and_then(Value::as_bool),
        Some(true),
        "agent request failed: {raw}"
    );
    Ok(val)
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn r57_bidirectional_agent_ui_bridge_and_macros() -> Result<(), String> {
    let doc: Document = Document::new(synthetic_w4_starfield(192, 128))?;
    let mut studio: Studio = Darkroom::session_with_document(1440, 900, true, doc)?;
    let schema_raw: String = Studio::agent_schema();
    let schema_val: Value = from_str::<Value>(&schema_raw).map_err(|e| e.to_string())?;
    let tool_count: usize = schema_val
        .as_array()
        .map_or(0, |items: &Vec<Value>| items.len());
    assert!(
        tool_count >= 204,
        "expected >= 204 registered agent tools, got {tool_count}"
    );
    let initial: Value =
        dispatch_json_ok(&mut studio, json!({"tool": "ui.get_state", "args": {}}))?;
    assert_eq!(
        initial["result"]["state"]["active_panel"].as_str(),
        Some("develop")
    );
    let view_resp: Value = dispatch_json_ok(
        &mut studio,
        json!({
            "tool": "ui.set_view",
            "args": {
                "zoom": 2.25,
                "pan_x": 18.0,
                "pan_y": -12.0,
                "fit_mode": "custom"
            }
        }),
    )?;
    let z_after: f64 = view_resp["result"]["state"]["zoom"].as_f64().unwrap_or(0.0);
    assert!((z_after - 2.25).abs() < 0.01);
    let _: Value = dispatch_json_ok(
        &mut studio,
        json!({
            "tool": "ui.select_tool",
            "args": {
                "tool": "brush",
                "brush_size": 42.0,
                "brush_hardness": 0.85
            }
        }),
    )?;
    let _: Value = dispatch_json_ok(
        &mut studio,
        json!({
            "tool": "ui.show_comparison",
            "args": {
                "mode": "split_wipe",
                "split_position": 0.35
            }
        }),
    )?;
    let _: Value = dispatch_json_ok(
        &mut studio,
        json!({"tool": "ui.focus_panel", "args": {"panel": "video"}}),
    )?;
    {
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        ui.step_frames(6).map_err(map_w4_err)?;
        wait_w4_idle(&mut ui)?;
        assert!(
            ui.exists(&UiSelector::ByText("视频工作室".into()))
                || ui.exists(&UiSelector::ByTextContains("VIDEO STUDIO".into())),
            "ui.focus_panel(video) must switch live Studio workspace to VideoStudio"
        );
    }
    let _: Value = dispatch_json_ok(
        &mut studio,
        json!({"tool": "ui.focus_panel", "args": {"panel": "layers"}}),
    )?;
    {
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        ui.step_frames(6).map_err(map_w4_err)?;
        wait_w4_idle(&mut ui)?;
        click_w4(&mut ui, "EN")?;
        click_w4(&mut ui, "Light")?;
        click_w4(&mut ui, "Agent")?;
        assert!(
            ui.exists(&UiSelector::ByText("Test UI Bridge".into())),
            "Agent Console must expose Test UI Bridge button"
        );
        assert!(
            ui.exists(&UiSelector::ByText("Record".into()))
                && ui.exists(&UiSelector::ByText("Stop".into()))
                && ui.exists(&UiSelector::ByText("Replay".into())),
            "Agent Console must expose Record / Stop / Replay macro buttons"
        );
        assert!(
            ui.exists(&UiSelector::ByTextContains(tool_count.to_string())),
            "Agent Console must display live 204+ tool count"
        );
    }
    let synced_from_gui: Value =
        dispatch_json_ok(&mut studio, json!({"tool": "ui.get_state", "args": {}}))?;
    assert_eq!(
        synced_from_gui["result"]["state"]["active_panel"].as_str(),
        Some("agent")
    );
    assert_eq!(
        synced_from_gui["result"]["state"]["theme"].as_str(),
        Some("light")
    );
    assert_eq!(
        synced_from_gui["result"]["state"]["active_tool"].as_str(),
        Some("brush")
    );
    assert_eq!(
        synced_from_gui["result"]["state"]["comparison_mode"].as_str(),
        Some("split_wipe")
    );
    let _: Value = dispatch_json_ok(
        &mut studio,
        json!({
            "tool": "macro.record_start",
            "session_id": "live-photo",
            "args": {"name": "w4_test_macro", "overwrite": true}
        }),
    )?;
    let _: Value = dispatch_json_ok(
        &mut studio,
        json!({
            "tool": "develop.adjust",
            "session_id": "live-photo",
            "args": {"adjustments": {"exposure": 0.2, "contrast": 0.1}}
        }),
    )?;
    let stop_val: Value = dispatch_json_ok(
        &mut studio,
        json!({"tool": "macro.record_stop", "args": {"save": true}}),
    )?;
    assert_eq!(
        stop_val["result"]["step_count"].as_u64(),
        Some(1),
        "macro.record_stop must persist recorded step across calls"
    );
    let _: Value = dispatch_json_ok(
        &mut studio,
        json!({
            "tool": "macro.play",
            "session_id": "live-photo",
            "args": {"name": "w4_test_macro"}
        }),
    )?;
    {
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        click_w4(&mut ui, "Test UI Bridge")?;
        wait_w4_text(&mut ui, "Bridge")?;
        click_w4(&mut ui, "Record")?;
        click_w4(&mut ui, "AI Audit")?;
        click_w4(&mut ui, "Stop")?;
        click_w4(&mut ui, "Replay")?;
        assert_zero_w4_anomalies(&mut ui, "r57_agent_bridge_macros");
    }
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn w4_commercial_ui_surfaces_bilingual_and_screenshots() -> Result<(), String> {
    let doc: Document = Document::new(synthetic_w4_starfield(256, 160))?;
    let mut studio: Studio = Darkroom::session_with_document(1440, 900, true, doc)?;
    {
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        ui.step_frames(6).map_err(map_w4_err)?;
        click_w4(&mut ui, "EN")?;
        click_w4(&mut ui, "Pro Develop")?;
        for stock in [
            "Portra 400",
            "Velvia 50",
            "Kodachrome 64",
            "CineStill 800T",
            "Tri-X 400",
            "HP5 Plus",
        ] {
            assert!(
                ui.exists(&UiSelector::ByText(stock.into())),
                "missing FilmStock pill: {stock}"
            );
        }
        click_w4(&mut ui, "Portra 400")?;
        click_w4(&mut ui, "Orton Glow")?;
        click_w4(&mut ui, "Tilt-Shift")?;
        click_w4(&mut ui, "Export .cube")?;
        wait_w4_text(&mut ui, "LUT_3D_SIZE")?;
        assert_zero_w4_anomalies(&mut ui, "w4_tone_film_stocks_dark_en");
        #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
        #[cfg(not(target_env = "ohos"))]
        if let Some(shot_dir) = var_os("DARKROOM_W4_SCREENSHOT_DIR") {
            save_w4_png(
                &ui,
                Path::new(&shot_dir),
                "w4_tone_film_stocks_dark_en_1440x900.png",
            )?;
        }
    }
    let tone_leaks: Vec<String> = collect_w4_en_cjk_leaks(&studio);
    assert!(
        tone_leaks.is_empty(),
        "Pro Develop EN leaked CJK: {tone_leaks:?}"
    );
    {
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        click_w4(&mut ui, "Light")?;
        click_w4(&mut ui, "Layers")?;
        scroll_click_w4(&mut ui, "Save Comp")?;
        wait_w4_text(&mut ui, "Comp 1")?;
        scroll_click_w4(&mut ui, "Apply Comp")?;
        scroll_click_w4(&mut ui, "Color Range")?;
        scroll_click_w4(&mut ui, "Luma Mask")?;
        scroll_click_w4(&mut ui, "Focus Area")?;
        scroll_click_w4(&mut ui, "Liquify")?;
        assert_zero_w4_anomalies(&mut ui, "w4_layers_comps_light_en");
        #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
        #[cfg(not(target_env = "ohos"))]
        if let Some(shot_dir) = var_os("DARKROOM_W4_SCREENSHOT_DIR") {
            save_w4_png(
                &ui,
                Path::new(&shot_dir),
                "w4_layers_comps_light_en_1440x900.png",
            )?;
        }
    }
    let layers_leaks: Vec<String> = collect_w4_en_cjk_leaks(&studio);
    assert!(
        layers_leaks.is_empty(),
        "Layers Pro EN leaked CJK: {layers_leaks:?}"
    );
    {
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        click_w4(&mut ui, "Dark")?;
        click_w4(&mut ui, "Astro")?;
        scroll_click_w4(&mut ui, "Pro Astro / Drizzle")?;
        click_w4(&mut ui, "Auto DBE")?;
        click_w4(&mut ui, "SHO")?;
        click_w4(&mut ui, "HOO")?;
        click_w4(&mut ui, "Foraxx")?;
        click_w4(&mut ui, "HaRGB")?;
        click_w4(&mut ui, "Star Reduce")?;
        click_w4(&mut ui, "Core Repair")?;
        assert_zero_w4_anomalies(&mut ui, "w4_astro_dbe_narrowband_dark_en");
        #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
        #[cfg(not(target_env = "ohos"))]
        if let Some(shot_dir) = var_os("DARKROOM_W4_SCREENSHOT_DIR") {
            save_w4_png(
                &ui,
                Path::new(&shot_dir),
                "w4_astro_dbe_narrowband_dark_en_1440x900.png",
            )?;
        }
    }
    let astro_leaks: Vec<String> = collect_w4_en_cjk_leaks(&studio);
    assert!(
        astro_leaks.is_empty(),
        "Astro Pro EN leaked CJK: {astro_leaks:?}"
    );
    {
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        click_w4(&mut ui, "Video")?;
        scroll_click_w4(&mut ui, "LowerThird")?;
        scroll_click_w4(&mut ui, "EndCrawl")?;
        scroll_click_w4(&mut ui, "Export EDL")?;
        wait_w4_text(&mut ui, "TITLE:")?;
        scroll_click_w4(&mut ui, "FCPXML")?;
        wait_w4_text(&mut ui, "<fcpxml")?;
        scroll_click_w4(&mut ui, "Chapters")?;
        assert_zero_w4_anomalies(&mut ui, "w4_video_pro_edit_dark_en");
        #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
        #[cfg(not(target_env = "ohos"))]
        if let Some(shot_dir) = var_os("DARKROOM_W4_SCREENSHOT_DIR") {
            save_w4_png(
                &ui,
                Path::new(&shot_dir),
                "w4_video_pro_edit_dark_en_1440x900.png",
            )?;
        }
    }
    let video_edit_leaks: Vec<String> = collect_w4_en_cjk_leaks(&studio);
    assert!(
        video_edit_leaks.is_empty(),
        "Video Edit EN leaked CJK: {video_edit_leaks:?}"
    );
    {
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        click_w4(&mut ui, "Light")?;
        click_w4(&mut ui, "FX")?;
        click_w4(&mut ui, "ChromaKey")?;
        click_w4(&mut ui, "Shot Match")?;
        assert_zero_w4_anomalies(&mut ui, "w4_video_fx_light_en");
        #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
        #[cfg(not(target_env = "ohos"))]
        if let Some(shot_dir) = var_os("DARKROOM_W4_SCREENSHOT_DIR") {
            save_w4_png(
                &ui,
                Path::new(&shot_dir),
                "w4_video_fx_chromakey_light_en_1440x900.png",
            )?;
        }
        click_w4(&mut ui, "Audio")?;
        click_w4(&mut ui, "Normalize -14 LUFS")?;
        wait_w4_text(&mut ui, "dBTP")?;
        assert_zero_w4_anomalies(&mut ui, "w4_video_audio_light_en");
        #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
        #[cfg(not(target_env = "ohos"))]
        if let Some(shot_dir) = var_os("DARKROOM_W4_SCREENSHOT_DIR") {
            save_w4_png(
                &ui,
                Path::new(&shot_dir),
                "w4_video_fx_audio_light_en_1440x900.png",
            )?;
        }
    }
    let video_audio_leaks: Vec<String> = collect_w4_en_cjk_leaks(&studio);
    assert!(
        video_audio_leaks.is_empty(),
        "Video Audio/FX EN leaked CJK: {video_audio_leaks:?}"
    );
    {
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        click_w4(&mut ui, "Dark")?;
        click_w4(&mut ui, "Agent")?;
        click_w4(&mut ui, "Test UI Bridge")?;
        wait_w4_text(&mut ui, "Bridge")?;
        assert_zero_w4_anomalies(&mut ui, "w4_agent_bridge_dark_en");
        #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
        #[cfg(not(target_env = "ohos"))]
        if let Some(shot_dir) = var_os("DARKROOM_W4_SCREENSHOT_DIR") {
            save_w4_png(
                &ui,
                Path::new(&shot_dir),
                "w4_agent_bridge_macros_dark_en_1440x900.png",
            )?;
        }
    }
    let agent_leaks: Vec<String> = collect_w4_en_cjk_leaks(&studio);
    assert!(
        agent_leaks.is_empty(),
        "Agent Console EN leaked CJK: {agent_leaks:?}"
    );
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn r91_full_32_cell_anomaly_auditor_matrix() -> Result<(), String> {
    let viewports: [(u32, u32, &str); 4] = [
        (1440, 900, "desktop_1440x900"),
        (1280, 800, "laptop_1280x800"),
        (768, 1024, "tablet_768x1024"),
        (390, 844, "mobile_390x844"),
    ];
    let workspaces: [(&str, &str); 4] = [
        ("develop", "photo"),
        ("video", "video"),
        ("scopes", "scopes"),
        ("agent", "agent"),
    ];
    let mut cells_checked: usize = 0;
    for (w, h, vp_name) in viewports {
        for (light_theme, theme_name) in [(false, "dark"), (true, "light")] {
            let doc: Document = Document::new(synthetic_w4_starfield(192, 128))?;
            let mut studio: Studio = Darkroom::session_with_document(w, h, true, doc)?;
            {
                let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
                ui.step_frames(6).map_err(map_w4_err)?;
                if light_theme {
                    if ui.exists(&UiSelector::ByText("浅色".into())) {
                        click_w4(&mut ui, "浅色")?;
                    } else if ui.exists(&UiSelector::ByText("Light".into())) {
                        click_w4(&mut ui, "Light")?;
                    } else {
                        click_w4(&mut ui, "文件")?;
                        scroll_click_w4(&mut ui, "切换浅/深色主题")?;
                        click_w4(&mut ui, "调色")?;
                    }
                }
            }
            let expected_theme: &str = if light_theme { "light" } else { "dark" };
            for (panel_key, ws_name) in workspaces {
                let _: Value = dispatch_json_ok(
                    &mut studio,
                    json!({"tool": "ui.focus_panel", "args": {"panel": panel_key}}),
                )?;
                let st: Value =
                    dispatch_json_ok(&mut studio, json!({"tool": "ui.get_state", "args": {}}))?;
                assert_eq!(
                    st["result"]["state"]["theme"].as_str(),
                    Some(expected_theme),
                    "{vp_name}_{theme_name}_{ws_name} theme mismatch"
                );
                let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
                ui.step_frames(6).map_err(map_w4_err)?;
                wait_w4_idle(&mut ui)?;
                let cell_lbl: String = format!("{vp_name}_{theme_name}_{ws_name}");
                let switched: bool = match panel_key {
                    "video" => {
                        ui.exists(&UiSelector::ByTextContains("VIDEO STUDIO".into()))
                            || ui.exists(&UiSelector::ByText("视频工作室".into()))
                    }
                    "scopes" => {
                        ui.exists(&UiSelector::ByTextContains("SCOPES".into()))
                            || ui.exists(&UiSelector::ByTextContains("示波".into()))
                    }
                    "agent" => {
                        ui.exists(&UiSelector::ByTextContains("AGENT".into()))
                            || ui.exists(&UiSelector::ByTextContains("AI 智能体".into()))
                    }
                    _ => true,
                };
                assert!(switched, "{cell_lbl} did not switch to panel {panel_key}");
                assert_zero_w4_anomalies(&mut ui, &cell_lbl);
                #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
                #[cfg(not(target_env = "ohos"))]
                if light_theme
                    && panel_key == "develop"
                    && (w == 390 || w == 768)
                    && let Some(shot_dir) = var_os("DARKROOM_W4_SCREENSHOT_DIR")
                {
                    let fname: String = format!("w4_{vp_name}_light.png");
                    save_w4_png(&ui, Path::new(&shot_dir), &fname)?;
                }
                cells_checked += 1;
            }
        }
    }
    assert_eq!(cells_checked, 32);
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn r92_deterministic_e2e_record_replay_and_verify_protocol() -> Result<(), String> {
    let target: UiE2eTargetV1 =
        UiE2eTargetV1::new("euv-darkroom".into(), "headless".into(), 1440, 900, 1.0);
    let mut recorder: UiE2eRecorder = UiE2eRecorder::new("darkroom-w4-capstone", 1, target);
    recorder.record_click(UiE2eLocator::Text("EN".into()));
    recorder.record_wait_visible(UiE2eLocator::Text("Pro Develop".into()), 2000);
    recorder.record_click(UiE2eLocator::Text("Pro Develop".into()));
    recorder.record_wait_visible(UiE2eLocator::Text("Portra 400".into()), 2000);
    recorder.record_click(UiE2eLocator::Text("Portra 400".into()));
    recorder.record_click(UiE2eLocator::Text("Video".into()));
    recorder.record_wait_visible(UiE2eLocator::Text("LowerThird".into()), 2000);
    recorder.record_click(UiE2eLocator::Text("Photo".into()));
    recorder.record_wait_visible(UiE2eLocator::Text("Undo".into()), 2000);
    recorder.record_click(UiE2eLocator::Text("Undo".into()));
    let flow_json: String = recorder.export_json()?;
    let flow: UiE2eFlowV1 = UiE2eFlowV1::from_json(&flow_json)?;
    let replayer: UiE2eReplayer = UiE2eReplayer::for_build("euv-darkroom-w4");
    let mut verdicts: Vec<UiE2eVerdict> = Vec::new();
    let mut step_counts: Vec<usize> = Vec::new();
    for run_idx in 0..2_u32 {
        let doc: Document = Document::new(synthetic_w4_starfield(192, 128))?;
        let mut studio: Studio = Darkroom::session_with_document(1440, 900, true, doc)?;
        {
            let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
            ui.step_frames(6).map_err(map_w4_err)?;
        }
        let run_id: String = format!("w4-replay-{run_idx}");
        let res: UiE2eResultV1 = replayer.replay_once(studio.get_mut_app(), &flow, &run_id);
        assert_eq!(
            res.get_verdict(),
            UiE2eVerdict::Passed,
            "deterministic replay {run_id} failed: {:?}",
            res.get_steps()
        );
        verdicts.push(res.get_verdict());
        step_counts.push(res.get_steps().len());
        let _: Value = dispatch_json_ok(
            &mut studio,
            json!({"tool": "ui.set_view", "args": {"zoom": 1.5, "pan_x": 8.0, "pan_y": -4.0}}),
        )?;
        let _: Value = dispatch_json_ok(
            &mut studio,
            json!({"tool": "ui.focus_panel", "args": {"panel": "agent"}}),
        )?;
        let state_after: Value =
            dispatch_json_ok(&mut studio, json!({"tool": "ui.get_state", "args": {}}))?;
        assert_eq!(
            state_after["result"]["state"]["active_panel"].as_str(),
            Some("agent")
        );
        if run_idx == 1 {
            {
                let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
                ui.step_frames(6).map_err(map_w4_err)?;
                wait_w4_idle(&mut ui)?;
            }
            let report: VerifyProtocolReportV1 =
                VerifyProtocolReportV1::run_live(studio.get_mut_app(), VerifySuiteFilter::Ui, None);
            let validation_errors: Vec<String> =
                VerifyProtocolReportV1::validate_structure(&report, None);
            assert!(
                validation_errors.is_empty(),
                "VerifyProtocolReportV1 schema errors: {validation_errors:?}"
            );
            assert_eq!(
                report.get_verdict(),
                VerifyVerdict::Pass,
                "VerifyProtocolReportV1 failed: {:?}",
                report.get_failures()
            );
            let report_json: String = to_string_pretty(&report).map_err(|e| e.to_string())?;
            assert!(report_json.contains("euv-verify-protocol/v1"));
        }
    }
    assert_eq!(verdicts, vec![UiE2eVerdict::Passed, UiE2eVerdict::Passed]);
    assert_eq!(step_counts[0], step_counts[1]);
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn w4_bounce_260_checkpoints_selective_ui_bridge_and_surface_fixes() -> Result<(), String> {
    let doc: Document = Document::new(synthetic_w4_starfield(192, 128))?;
    let mut studio: Studio = Darkroom::session_with_document(1440, 900, true, doc)?;
    let before_sum: Value = dispatch_json_ok(
        &mut studio,
        json!({"tool": "inspect.probe_color", "session_id": "live-photo", "args": {"x": 16, "y": 16}}),
    )?;
    let before_luma: f64 = before_sum["result"]["sample"]["linear_rgba"][0]
        .as_f64()
        .unwrap_or(0.0);
    let cp_save: Value = dispatch_json_ok(
        &mut studio,
        json!({
            "tool": "checkpoint.save",
            "session_id": "live-photo",
            "args": {"name": "before_grade"}
        }),
    )?;
    assert_eq!(cp_save["result"]["checkpoint_count"].as_u64(), Some(1));
    let _: Value = dispatch_json_ok(
        &mut studio,
        json!({
            "tool": "develop.adjust",
            "session_id": "live-photo",
            "args": {"adjustments": {"exposure": 2.0}}
        }),
    )?;
    let graded_sum: Value = dispatch_json_ok(
        &mut studio,
        json!({"tool": "inspect.probe_color", "session_id": "live-photo", "args": {"x": 16, "y": 16}}),
    )?;
    let graded_luma: f64 = graded_sum["result"]["sample"]["linear_rgba"][0]
        .as_f64()
        .unwrap_or(0.0);
    assert!(
        graded_luma > before_luma + 0.05,
        "exposure +2.0 did not brighten document ({before_luma} -> {graded_luma})"
    );
    let cp_list: Value = dispatch_json_ok(
        &mut studio,
        json!({"tool": "checkpoint.list", "session_id": "live-photo", "args": {}}),
    )?;
    let cp_names: Vec<&str> = cp_list["result"]["checkpoints"]
        .as_array()
        .map(|arr: &Vec<Value>| {
            arr.iter()
                .filter_map(|v: &Value| v["name"].as_str())
                .collect()
        })
        .unwrap_or_default();
    assert!(
        cp_names.contains(&"before_grade"),
        "checkpoint.list wiped checkpoints across calls: {cp_list}"
    );
    let _: Value = dispatch_json_ok(
        &mut studio,
        json!({
            "tool": "checkpoint.restore",
            "session_id": "live-photo",
            "args": {"name": "before_grade"}
        }),
    )?;
    let restored_sum: Value = dispatch_json_ok(
        &mut studio,
        json!({"tool": "inspect.probe_color", "session_id": "live-photo", "args": {"x": 16, "y": 16}}),
    )?;
    let restored_luma: f64 = restored_sum["result"]["sample"]["linear_rgba"][0]
        .as_f64()
        .unwrap_or(0.0);
    assert!(
        (restored_luma - before_luma).abs() < 0.01,
        "checkpoint.restore did not restore live canvas ({before_luma} vs {restored_luma})"
    );
    {
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        ui.step_frames(6).map_err(map_w4_err)?;
        click_w4(&mut ui, "EN")?;
        click_w4(&mut ui, "Pro Develop")?;
        assert!(ui.exists(&UiSelector::ByText("Portra 400".into())));
    }
    let _: Value = dispatch_json_ok(
        &mut studio,
        json!({"tool": "ui.set_view", "args": {"zoom": 1.75}}),
    )?;
    {
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        ui.step_frames(4).map_err(map_w4_err)?;
        assert!(
            ui.exists(&UiSelector::ByText("Portra 400".into())),
            "ui.set_view kicked user out of Pro Develop sub-panel"
        );
    }
    let actual_px: Value = dispatch_json_ok(
        &mut studio,
        json!({"tool": "ui.set_view", "args": {"fit_mode": "actual_pixels"}}),
    )?;
    let actual_zoom: f64 = actual_px["result"]["state"]["zoom"].as_f64().unwrap_or(0.0);
    assert!(
        (actual_zoom - 1.0).abs() < 0.01,
        "ui.set_view(fit_mode=actual_pixels) left zoom at {actual_zoom} instead of 1.0"
    );
    let after_actual: Value =
        dispatch_json_ok(&mut studio, json!({"tool": "ui.get_state", "args": {}}))?;
    let synced_zoom: f64 = after_actual["result"]["state"]["zoom"]
        .as_f64()
        .unwrap_or(0.0);
    assert!(
        (synced_zoom - 1.0).abs() < 0.01,
        "live GUI zoom did not update to 1.0 on fit_mode=actual_pixels (got {synced_zoom})"
    );
    {
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        assert!(ui.exists(&UiSelector::ByText("+0.20".into())));
        let lbl_order: u32 = ui
            .query(&UiSelector::ByText("Texture".into()))
            .map_err(map_w4_err)?
            .get_paint_order();
        let mut target: Option<UiSelector> = None;
        for slider in ui.query_all(&UiSelector::ByRole("slider".into())) {
            if slider.get_paint_order() > lbl_order {
                target = Some(UiSelector::ByNodeIndex(slider.get_node_index()));
                break;
            }
        }
        let target: UiSelector = target.ok_or_else(|| "missing Texture slider".to_owned())?;
        let bounds: AiRect = ui.query(&target).map_err(map_w4_err)?.get_screen_bounds();
        ui.click_at(
            bounds.get_x() + bounds.get_width() - 2.0,
            bounds.get_y() + bounds.get_height() * 0.5,
        )
        .map_err(map_w4_err)?;
        ui.step_frames(4).map_err(map_w4_err)?;
        assert!(
            !ui.exists(&UiSelector::ByText("+0.20".into())),
            "clicking Texture slider should move it away from +0.20"
        );
        click_w4(&mut ui, "Portra 400")?;
        assert!(
            !ui.exists(&UiSelector::ByText("+0.20".into())),
            "clicking FilmStock pill tore down pro_grade_panel and reset Texture slider to +0.20"
        );
    }
    {
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        click_w4(&mut ui, "Layers")?;
        scroll_click_w4(&mut ui, "Save Comp")?;
        wait_w4_text(&mut ui, "Comp 1")?;
        scroll_click_w4(&mut ui, "Save Comp")?;
        wait_w4_text(&mut ui, "Comp 2")?;
        scroll_click_w4(&mut ui, "×")?;
        assert!(!ui.exists(&UiSelector::ByText("Comp 1".into())));
        assert!(ui.exists(&UiSelector::ByText("Comp 2".into())));
        scroll_click_w4(&mut ui, "Save Comp")?;
        wait_w4_text(&mut ui, "Comp 3")?;
        assert!(
            ui.exists(&UiSelector::ByText("Comp 2".into()))
                && ui.exists(&UiSelector::ByText("Comp 3".into())),
            "Save Comp after deleting Comp 1 collided with Comp 2 instead of creating Comp 3"
        );
    }
    {
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        click_w4(&mut ui, "Agent")?;
        click_w4(&mut ui, "Replay")?;
        assert!(
            !ui.exists(&UiSelector::ByTextContains("Macro replayed".into())),
            "Replay before recording falsely reported Macro replayed success"
        );
        assert!(
            ui.exists(&UiSelector::ByTextContains("macro not found".into())),
            "Replay before recording must surface actual error message"
        );
    }
    {
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        click_w4(&mut ui, "Video")?;
        click_w4(&mut ui, "Audio")?;
        click_w4(&mut ui, "Normalize -14 LUFS")?;
        wait_w4_text(&mut ui, "-14.0 LUFS")?;
        click_w4(&mut ui, "Measure LUFS")?;
        wait_w4_idle(&mut ui)?;
        assert!(
            ui.exists(&UiSelector::ByTextContains("-14.0 LUFS".into())),
            "Measure LUFS after Normalize -14 LUFS reverted instead of keeping normalized track gain"
        );
    }
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn w4_bounce_270_gui_edits_invalidate_agent_preview_and_scopes_cache() -> Result<(), String> {
    let doc: Document = Document::new(synthetic_w4_starfield(192, 128))?;
    let mut studio: Studio = Darkroom::session_with_document(1440, 900, true, doc)?;
    {
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        ui.step_frames(6).map_err(map_w4_err)?;
        click_w4(&mut ui, "EN")?;
    }
    let _: Value = dispatch_json_ok(
        &mut studio,
        json!({
            "tool": "checkpoint.save",
            "session_id": "live-photo",
            "args": {"name": "before_gui_trix"}
        }),
    )?;
    let prev1: Value = dispatch_json_ok(
        &mut studio,
        json!({
            "tool": "inspect.preview_image",
            "session_id": "live-photo",
            "args": {"max_dim": 64}
        }),
    )?;
    let b64_before: String = prev1["result"]["data_base64"]
        .as_str()
        .unwrap_or("")
        .to_owned();
    assert!(!b64_before.is_empty());
    let prev2: Value = dispatch_json_ok(
        &mut studio,
        json!({
            "tool": "inspect.preview_image",
            "session_id": "live-photo",
            "args": {"max_dim": 64}
        }),
    )?;
    assert_eq!(
        prev2["result"]["cache_hit"].as_bool(),
        Some(true),
        "consecutive preview without GUI edit should remain a cache hit"
    );
    let scopes_before: Value = dispatch_json_ok(
        &mut studio,
        json!({
            "tool": "inspect.scopes",
            "session_id": "live-photo",
            "args": {}
        }),
    )?;
    {
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        click_w4(&mut ui, "Pro Develop")?;
        click_w4(&mut ui, "Tri-X 400")?;
        wait_w4_idle(&mut ui)?;
    }
    let prev_after: Value = dispatch_json_ok(
        &mut studio,
        json!({
            "tool": "inspect.preview_image",
            "session_id": "live-photo",
            "args": {"max_dim": 64}
        }),
    )?;
    assert_eq!(
        prev_after["result"]["cache_hit"].as_bool(),
        Some(false),
        "GUI Tri-X 400 edit must invalidate inspect.preview_image cache"
    );
    let b64_after: String = prev_after["result"]["data_base64"]
        .as_str()
        .unwrap_or("")
        .to_owned();
    assert_ne!(
        b64_after, b64_before,
        "inspect.preview_image returned stale pre-edit pixels after GUI Tri-X 400 edit"
    );
    let prev_after_hit: Value = dispatch_json_ok(
        &mut studio,
        json!({
            "tool": "inspect.preview_image",
            "session_id": "live-photo",
            "args": {"max_dim": 64}
        }),
    )?;
    assert_eq!(
        prev_after_hit["result"]["cache_hit"].as_bool(),
        Some(true),
        "second preview after GUI edit without further edits should hit cache"
    );
    let scopes_after: Value = dispatch_json_ok(
        &mut studio,
        json!({
            "tool": "inspect.scopes",
            "session_id": "live-photo",
            "args": {}
        }),
    )?;
    assert_ne!(
        scopes_after["result"], scopes_before["result"],
        "inspect.scopes returned stale pre-edit scopes after GUI Tri-X 400 edit"
    );
    let cps: Value = dispatch_json_ok(
        &mut studio,
        json!({
            "tool": "checkpoint.list",
            "session_id": "live-photo",
            "args": {}
        }),
    )?;
    assert_eq!(
        cps["result"]["checkpoints"].as_array().map_or(0, Vec::len),
        1,
        "GUI edit cache invalidation must still preserve branching checkpoints"
    );
    let vprev1: Value = dispatch_json_ok(
        &mut studio,
        json!({
            "tool": "inspect.preview_image",
            "session_id": "live-video",
            "args": {"max_dim": 64}
        }),
    )?;
    let vb64_before: String = vprev1["result"]["data_base64"]
        .as_str()
        .unwrap_or("")
        .to_owned();
    assert!(!vb64_before.is_empty());
    let vprev2: Value = dispatch_json_ok(
        &mut studio,
        json!({
            "tool": "inspect.preview_image",
            "session_id": "live-video",
            "args": {"max_dim": 64}
        }),
    )?;
    assert_eq!(
        vprev2["result"]["cache_hit"].as_bool(),
        Some(true),
        "consecutive video preview without GUI edit should remain a cache hit"
    );
    {
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        click_w4(&mut ui, "Video")?;
        click_w4(&mut ui, "+Solid Clip")?;
        wait_w4_idle(&mut ui)?;
    }
    let vprev_after: Value = dispatch_json_ok(
        &mut studio,
        json!({
            "tool": "inspect.preview_image",
            "session_id": "live-video",
            "args": {"max_dim": 64}
        }),
    )?;
    assert_eq!(
        vprev_after["result"]["cache_hit"].as_bool(),
        Some(false),
        "GUI video edit must invalidate live-video preview cache"
    );
    Ok(())
}
