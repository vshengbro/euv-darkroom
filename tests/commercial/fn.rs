use super::*;

#[test]
fn live_studio_agent_and_mcp_bridge_drive_gui_photo_and_video() -> Result<(), String> {
    let schema_str: String = Studio::agent_schema();
    let schema: Value = match from_str(&schema_str) {
        Ok(val) => val,
        Err(err) => return Err(err.to_string()),
    };
    assert!(
        schema
            .as_array()
            .is_some_and(|items: &Vec<Value>| items.len() >= 92)
    );
    let mut studio: Studio = Darkroom::session_with_document(
        1280,
        800,
        true,
        Document::new(Rgba32FImage::from_pixel(32, 24, Rgba([0.2, 0.3, 0.4, 1.0])))?,
    )?;
    assert!(!studio.has_unsaved_changes());
    let req: String = json!({
        "tool": "pipeline.run",
        "session_id": "live-photo",
        "args": {
            "steps": [
                {"tool": "layer.add", "args": {"name": "AI Glow", "fill_rgba": [0.8, 0.5, 0.2, 1.0]}},
                {"tool": "layer.set_props", "args": {"blend": "vivid_light", "opacity": 0.6}},
                {"tool": "inspect.scopes", "args": {"scope_width": 32, "scope_height": 16, "vectorscope_size": 16}}
            ]
        }
    })
    .to_string();
    let reply_str: String = studio.dispatch_agent_json(&req);
    let reply: Value = match from_str(&reply_str) {
        Ok(val) => val,
        Err(err) => return Err(err.to_string()),
    };
    assert_eq!(reply["ok"].as_bool(), Some(true));
    assert_eq!(reply["result"]["completed"].as_u64(), Some(3));
    assert!(studio.has_unsaved_changes());
    let mcp_req: String = json!({
        "jsonrpc": "2.0",
        "id": 9,
        "method": "tools/call",
        "params": {
            "name": "video.add_clip",
            "arguments": {
                "session_id": "live-video",
                "name": "Agent Title",
                "kind": {"SolidColor": {"rgba": [0.1, 0.8, 0.2, 1.0]}},
                "start_sec": 0.0,
                "duration_sec": 2.0
            }
        }
    })
    .to_string();
    let mcp_reply: String = studio
        .dispatch_mcp_line(&mcp_req)
        .ok_or_else(|| "expected MCP reply".to_owned())?;
    let mcp_val: Value = match from_str(&mcp_reply) {
        Ok(val) => val,
        Err(err) => return Err(err.to_string()),
    };
    assert_eq!(mcp_val["result"]["isError"].as_bool(), Some(false));
    Ok(())
}

#[test]
fn commercial_workspaces_video_scopes_agent_and_theme_work_across_viewports() -> Result<(), String>
{
    for (w, h) in [(1440, 900), (1024, 768), (768, 1024), (390, 844)] {
        let img: Rgba32FImage = Rgba32FImage::from_pixel(24, 16, Rgba([0.15, 0.35, 0.65, 1.0]));
        let mut studio: Studio = Darkroom::session_with_document(w, h, true, Document::new(img)?)?;
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        let map_err: fn(AutomationError) -> String = |e: AutomationError| e.to_string();
        ui.step_frames(5).map_err(map_err)?;
        if w >= 1040 {
            ui.click(&UiSelector::ByText("多轨视频".into()))
                .map_err(map_err)?;
        } else {
            ui.click(&UiSelector::ByText("视频".into()))
                .map_err(map_err)?;
        }
        ui.step_frames(5).map_err(map_err)?;
        assert!(ui.exists(&UiSelector::ByText("导入视频".into())));
        assert!(ui.exists(&UiSelector::ByText("+视频轨".into())));
        ui.click(&UiSelector::ByText("+色块片段".into()))
            .map_err(map_err)?;
        ui.step_frames(4).map_err(map_err)?;
        assert!(studio.has_unsaved_changes());
        let mut ui2: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        ui2.click(&UiSelector::ByText("返回照片".into()))
            .map_err(map_err)?;
        ui2.step_frames(4).map_err(map_err)?;
        if w >= 760 {
            let scopes_btn: &str = if w >= 1040 { "示波器" } else { "示波" };
            let agent_btn: &str = if w >= 1040 { "AI 助手" } else { "AI" };
            ui2.click(&UiSelector::ByText(scopes_btn.into()))
                .map_err(map_err)?;
            ui2.step_frames(6).map_err(map_err)?;
            assert!(ui2.exists(&UiSelector::ByText("刷新示波器".into())));
            ui2.click(&UiSelector::ByText(agent_btn.into()))
                .map_err(map_err)?;
            ui2.step_frames(4).map_err(map_err)?;
            assert!(ui2.exists(&UiSelector::ByText("执行 AI 指令".into())));
            ui2.click(&UiSelector::ByText("AI 全维体检".into()))
                .map_err(map_err)?;
            ui2.step_frames(4).map_err(map_err)?;
            ui2.click(&UiSelector::ByText("浅色".into()))
                .map_err(map_err)?;
            ui2.step_frames(3).map_err(map_err)?;
            assert!(ui2.exists(&UiSelector::ByText("深色".into())));
        }
    }
    Ok(())
}

#[test]
fn pro_panels_blends_denoise_and_adjustments_mount_cleanly() -> Result<(), String> {
    let img: Rgba32FImage = Rgba32FImage::from_pixel(24, 16, Rgba([0.25, 0.45, 0.55, 1.0]));
    let mut studio: Studio = Darkroom::session_with_document(1280, 800, true, Document::new(img)?)?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
    let map_err: fn(AutomationError) -> String = |e: AutomationError| e.to_string();
    ui.step_frames(5).map_err(map_err)?;
    ui.click(&UiSelector::ByText("图层".into()))
        .map_err(map_err)?;
    ui.step_frames(4).map_err(map_err)?;
    ui.scroll_to_node(&UiSelector::ByText("全部 27 混合模式".into()))
        .map_err(map_err)?;
    ui.step_frames(3).map_err(map_err)?;
    ui.click(&UiSelector::ByText("全部 27 混合模式".into()))
        .map_err(map_err)?;
    ui.step_frames(4).map_err(map_err)?;
    assert!(ui.exists(&UiSelector::ByText("实色混合".into())));
    assert!(ui.exists(&UiSelector::ByText("高低频分离 (4px)".into())));
    assert!(ui.exists(&UiSelector::ByText("+曝光层".into())));
    assert!(ui.exists(&UiSelector::ByText("+色阶层".into())));
    ui.click(&UiSelector::ByText("调色".into()))
        .map_err(map_err)?;
    ui.step_frames(4).map_err(map_err)?;
    ui.scroll_to_node(&UiSelector::ByText("专业降噪/调色".into()))
        .map_err(map_err)?;
    ui.step_frames(3).map_err(map_err)?;
    ui.click(&UiSelector::ByText("专业降噪/调色".into()))
        .map_err(map_err)?;
    ui.step_frames(4).map_err(map_err)?;
    assert!(ui.exists(&UiSelector::ByText("应用专业降噪".into())));
    Ok(())
}
