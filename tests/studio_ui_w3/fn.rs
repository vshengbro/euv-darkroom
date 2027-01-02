use super::*;

fn map_w3_err(e: AutomationError) -> String {
    format!("{e:?}")
}

fn wait_w3_idle(ui: &mut UiAutomator<'_>) -> Result<(), String> {
    for _ in 0..260 {
        ui.step().map_err(map_w3_err)?;
        let busy_work: bool = ui.exists(&UiSelector::ByTextContains("处理中".into()));
        let busy_wait: bool = ui.exists(&UiSelector::ByTextContains("请等待".into()));
        let busy_prog: bool = ui.exists(&UiSelector::ByText("取消任务".into()));
        let busy_prog_en: bool = ui.exists(&UiSelector::ByText("Cancel".into()));
        if !busy_work && !busy_wait && !busy_prog && !busy_prog_en {
            ui.step_frames(4).map_err(map_w3_err)?;
            return Ok(());
        }
        sleep(Duration::from_millis(12));
    }
    Err("timed out waiting for studio background worker idle".into())
}

fn click_w3(ui: &mut UiAutomator<'_>, text: &str) -> Result<(), String> {
    let sel: UiSelector = UiSelector::ByText(text.into());
    ui.click(&sel).map_err(map_w3_err)?;
    ui.step_frames(4).map_err(map_w3_err)?;
    wait_w3_idle(ui)
}

fn scroll_click_w3(ui: &mut UiAutomator<'_>, text: &str) -> Result<(), String> {
    let sel: UiSelector = UiSelector::ByText(text.into());
    ui.scroll_to_node(&sel).map_err(map_w3_err)?;
    ui.step_frames(3).map_err(map_w3_err)?;
    ui.click(&sel).map_err(map_w3_err)?;
    ui.step_frames(4).map_err(map_w3_err)?;
    wait_w3_idle(ui)
}

fn wait_w3_text(ui: &mut UiAutomator<'_>, needle: &str) -> Result<(), String> {
    for _ in 0..260 {
        ui.step().map_err(map_w3_err)?;
        if ui.exists(&UiSelector::ByTextContains(needle.into())) {
            return Ok(());
        }
        sleep(Duration::from_millis(12));
    }
    Err(format!("timed out waiting for text containing '{needle}'"))
}

fn assert_zero_w3_anomalies(ui: &mut UiAutomator<'_>, label: &str) {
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

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
fn save_w3_png(ui: &UiAutomator<'_>, dir: &Path, name: &str) -> Result<(), String> {
    let (w, h, rgba): (u32, u32, Vec<u8>) = ui
        .capture_rgba_snapshot()
        .ok_or_else(|| format!("missing framebuffer for {name}"))?;
    let buf: ImageBuffer<Rgba<u8>, Vec<u8>> =
        ImageBuffer::from_raw(w, h, rgba).ok_or_else(|| format!("bad rgba size for {name}"))?;
    buf.save(dir.join(name))
        .map_err(|e: ImageError| e.to_string())
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
fn wait_for_video_title_pixels(ui: &mut UiAutomator<'_>) -> Result<(), String> {
    for _ in 0..200 {
        ui.step().map_err(map_w3_err)?;
        if let Some((w, h, rgba)) = ui.capture_rgba_snapshot() {
            let mut bright: usize = 0;
            let x0: u32 = w / 10;
            let x1: u32 = (w * 6) / 10;
            let y0: u32 = (h * 45) / 100;
            let y1: u32 = (h * 72) / 100;
            for py in (y0..y1).step_by(2) {
                for px in (x0..x1).step_by(2) {
                    let idx: usize = ((py * w + px) * 4) as usize;
                    if idx + 2 < rgba.len()
                        && rgba[idx] > 205
                        && rgba[idx + 1] > 205
                        && rgba[idx + 2] > 205
                    {
                        bright += 1;
                    }
                }
            }
            if bright >= 180 {
                ui.step_frames(3).map_err(map_w3_err)?;
                return Ok(());
            }
        }
        sleep(Duration::from_millis(12));
    }
    Err("V2 title overlay pixels did not render in video viewport at t=1.0s".into())
}

#[cfg(not(target_arch = "wasm32"))]
fn synthetic_starfield(w: u32, h: u32) -> Rgba32FImage {
    let mut img: Rgba32FImage = Rgba32FImage::from_fn(w, h, |x: u32, y: u32| {
        let fx: f32 = x as f32 / w.max(1) as f32;
        let fy: f32 = y as f32 / h.max(1) as f32;
        Rgba([
            0.05 + 0.04 * fx,
            0.08 + 0.03 * fy,
            0.06 + 0.04 * (1.0 - fx),
            1.0,
        ])
    });
    for gy in 0..3_u32 {
        for gx in 0..3_u32 {
            for sub in 0..2_u32 {
                let cx: f32 = (gx as f32 + 0.35 + sub as f32 * 0.3) * (w as f32 / 3.0);
                let cy: f32 = (gy as f32 + 0.35 + sub as f32 * 0.25) * (h as f32 / 3.0);
                let sigma: f32 = 1.4 + (gx as f32) * 0.15;
                let y0: u32 = (cy - 6.0).max(0.0) as u32;
                let y1: u32 = ((cy + 6.0) as u32).min(h.saturating_sub(1));
                let x0: u32 = (cx - 6.0).max(0.0) as u32;
                let x1: u32 = ((cx + 6.0) as u32).min(w.saturating_sub(1));
                for py in y0..=y1 {
                    for px in x0..=x1 {
                        let dx: f32 = px as f32 - cx;
                        let dy: f32 = py as f32 - cy;
                        let v: f32 = 0.85 * (-(dx * dx + dy * dy) / (2.0 * sigma * sigma)).exp();
                        let p: &mut Rgba<f32> = img.get_pixel_mut(px, py);
                        p.0[0] += v;
                        p.0[1] += v * 0.95;
                        p.0[2] += v * 0.90;
                    }
                }
            }
        }
    }
    img
}

#[cfg(not(target_arch = "wasm32"))]
fn synthetic_subject_photo(w: u32, h: u32) -> Rgba32FImage {
    Rgba32FImage::from_fn(w, h, |x: u32, y: u32| {
        let nx: f32 = x as f32 / w.max(1) as f32 - 0.5;
        let ny: f32 = y as f32 / h.max(1) as f32 - 0.5;
        if nx * nx + ny * ny < 0.06 {
            Rgba([0.85, 0.35, 0.18, 1.0])
        } else {
            Rgba([0.12 + 0.08 * (x as f32 / w.max(1) as f32), 0.18, 0.32, 1.0])
        }
    })
}

#[cfg(not(target_arch = "wasm32"))]
fn run_r73_r74_layers_and_tools() -> Result<(), String> {
    let mut doc: Document = Document::new(synthetic_subject_photo(128, 96))?;
    doc.edit(Edit::Rect(28, 20, 64, 48))?;
    let mut studio: Studio = Darkroom::session_with_document(1440, 900, true, doc)?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
    ui.step_frames(6).map_err(map_w3_err)?;
    click_w3(&mut ui, "图层")?;
    scroll_click_w3(&mut ui, "建图层组")?;
    assert!(ui.exists(&UiSelector::ByTextContains("Groups: 1".into())));
    scroll_click_w3(&mut ui, "斜面浮雕")?;
    scroll_click_w3(&mut ui, "颜色叠加")?;
    scroll_click_w3(&mut ui, "RGB 颜色带")?;
    scroll_click_w3(&mut ui, "+矢量形状")?;
    scroll_click_w3(&mut ui, "+矢量文字")?;
    assert!(ui.exists(&UiSelector::ByText("更新文字".into())));
    scroll_click_w3(&mut ui, "转智能对象")?;
    scroll_click_w3(&mut ui, "+高斯模糊")?;
    scroll_click_w3(&mut ui, "+USM")?;
    assert!(ui.exists(&UiSelector::ByTextContains("● GaussianBlur".into())));
    assert!(ui.exists(&UiSelector::ByTextContains("● UnsharpMask".into())));
    assert_zero_w3_anomalies(&mut ui, "r73_layers_styles_smart");
    #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
    #[cfg(not(target_env = "ohos"))]
    if let Some(shot_dir) = var_os("DARKROOM_W3_SCREENSHOT_DIR") {
        save_w3_png(
            &ui,
            Path::new(&shot_dir),
            "w3_layers_styles_smart_1440x900.png",
        )?;
    }
    scroll_click_w3(&mut ui, "解散图层组")?;
    assert!(!ui.exists(&UiSelector::ByTextContains("Groups: 1".into())));
    click_w3(&mut ui, "工具")?;
    scroll_click_w3(&mut ui, "变形/通道/渐变")?;
    click_w3(&mut ui, "主体选择")?;
    click_w3(&mut ui, "快速选择")?;
    click_w3(&mut ui, "内容识别填")?;
    click_w3(&mut ui, "操控变形")?;
    assert_zero_w3_anomalies(&mut ui, "r74_pro_tools");
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
fn run_r75_r76_develop_and_astro() -> Result<(), String> {
    let mut studio: Studio = Darkroom::session_with_document(
        1440,
        900,
        true,
        Document::new(synthetic_starfield(160, 120))?,
    )?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
    ui.step_frames(6).map_err(map_w3_err)?;
    click_w3(&mut ui, "自动白平衡")?;
    click_w3(&mut ui, "自动色调")?;
    click_w3(&mut ui, "专业降噪/调色")?;
    click_w3(&mut ui, "应用局部调整")?;
    scroll_click_w3(&mut ui, "应用参数曲线")?;
    scroll_click_w3(&mut ui, "应用相机校准")?;
    assert_zero_w3_anomalies(&mut ui, "r75_pro_develop");
    click_w3(&mut ui, "天文")?;
    scroll_click_w3(&mut ui, "进阶深空/Drizzle")?;
    click_w3(&mut ui, "星点剥离")?;
    click_w3(&mut ui, "星点回合成")?;
    click_w3(&mut ui, "SCNR 去绿")?;
    click_w3(&mut ui, "GHS 拉伸")?;
    click_w3(&mut ui, "Arcsinh 拉伸")?;
    click_w3(&mut ui, "Auto-STF")?;
    click_w3(&mut ui, "PCC 色彩校准")?;
    click_w3(&mut ui, "Moffat TV-RL")?;
    click_w3(&mut ui, "3×3 星场倾角")?;
    wait_w3_text(&mut ui, "★)")?;
    wait_w3_idle(&mut ui)?;
    assert!(ui.exists(&UiSelector::ByTextContains("Tilt / Curvature".into())));
    assert!(ui.exists(&UiSelector::ByTextContains("HFR ΔX / ΔY".into())));
    assert_zero_w3_anomalies(&mut ui, "r76_pro_astro_tilt");
    #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
    #[cfg(not(target_env = "ohos"))]
    if let Some(shot_dir) = var_os("DARKROOM_W3_SCREENSHOT_DIR") {
        save_w3_png(&ui, Path::new(&shot_dir), "w3_astro_m4_tilt_1440x900.png")?;
    }
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
fn run_r79_r80_agent_console() -> Result<(), String> {
    let mut studio: Studio = Darkroom::session_with_document(
        1440,
        900,
        true,
        Document::new(synthetic_subject_photo(128, 96))?,
    )?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
    ui.step_frames(6).map_err(map_w3_err)?;
    click_w3(&mut ui, "AI 助手")?;
    assert!(ui.exists(&UiSelector::ByText("搜目录".into())));
    assert!(ui.exists(&UiSelector::ByText("试运行预览".into())));
    assert!(ui.exists(&UiSelector::ByText("存检查点".into())));
    click_w3(&mut ui, "存检查点")?;
    assert!(ui.exists(&UiSelector::ByTextContains("AI 检查点已保存".into())));
    click_w3(&mut ui, "运行方案")?;
    wait_w3_text(&mut ui, "\"steps\"")?;
    click_w3(&mut ui, "试运行预览")?;
    click_w3(&mut ui, "运行方案")?;
    assert!(ui.exists(&UiSelector::ByTextContains(
        "AI 指令已执行并同步至画布".into()
    )));
    click_w3(&mut ui, "QA 对比")?;
    wait_w3_text(&mut ui, "dB · SSIM")?;
    wait_w3_idle(&mut ui)?;
    assert!(ui.exists(&UiSelector::ByTextContains("PSNR".into())));
    assert!(ui.exists(&UiSelector::ByTextContains("SSIM".into())));
    assert!(ui.exists(&UiSelector::ByTextContains("ΔE2000 ".into())));
    assert_zero_w3_anomalies(&mut ui, "r79_r80_agent_console");
    #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
    #[cfg(not(target_env = "ohos"))]
    if let Some(shot_dir) = var_os("DARKROOM_W3_SCREENSHOT_DIR") {
        save_w3_png(
            &ui,
            Path::new(&shot_dir),
            "w3_agent_console_qa_1440x900.png",
        )?;
    }
    click_w3(&mut ui, "恢复检查点")?;
    assert!(ui.exists(&UiSelector::ByTextContains("AI 检查点已恢复".into())));
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
fn run_r83_r85_video_studio() -> Result<(), String> {
    let mut studio: Studio = Darkroom::session_with_document(
        1440,
        900,
        true,
        Document::new(synthetic_subject_photo(128, 96))?,
    )?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
    ui.step_frames(6).map_err(map_w3_err)?;
    click_w3(&mut ui, "多轨视频")?;
    click_w3(&mut ui, "+视频轨")?;
    click_w3(&mut ui, "+文字标题")?;
    click_w3(&mut ui, "叠化转场")?;
    click_w3(&mut ui, "光圈划像")?;
    scroll_click_w3(&mut ui, "+关键帧")?;
    assert!(ui.exists(&UiSelector::ByText("Keyframes: 1".into())));
    for _ in 0..12 {
        click_w3(&mut ui, "下帧")?;
    }
    scroll_click_w3(&mut ui, "+标记")?;
    scroll_click_w3(&mut ui, "代理模式")?;
    assert!(ui.exists(&UiSelector::ByTextContains("◆ Marker 1".into())));
    for _ in 0..12 {
        click_w3(&mut ui, "下帧")?;
    }
    #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
    #[cfg(not(target_env = "ohos"))]
    wait_for_video_title_pixels(&mut ui)?;
    assert_zero_w3_anomalies(&mut ui, "r83_video_edit_t1s");
    #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
    #[cfg(not(target_env = "ohos"))]
    if let Some(shot_dir) = var_os("DARKROOM_W3_SCREENSHOT_DIR") {
        save_w3_png(&ui, Path::new(&shot_dir), "w3_video_title_t1s_1440x900.png")?;
    }
    scroll_click_w3(&mut ui, "特效")?;
    click_w3(&mut ui, "高光辉光")?;
    click_w3(&mut ui, "胶片光晕")?;
    click_w3(&mut ui, "光学暗角")?;
    assert!(ui.exists(&UiSelector::ByTextContains("● 高光辉光".into())));
    assert_zero_w3_anomalies(&mut ui, "r83_video_fx");
    click_w3(&mut ui, "音频")?;
    click_w3(&mut ui, "+音轨")?;
    click_w3(&mut ui, "3段EQ")?;
    click_w3(&mut ui, "压缩器")?;
    click_w3(&mut ui, "侧链闪避")?;
    click_w3(&mut ui, "测响度 LUFS")?;
    wait_w3_text(&mut ui, "dBTP")?;
    wait_w3_idle(&mut ui)?;
    assert!(ui.exists(&UiSelector::ByTextContains("dBFS".into())));
    assert_zero_w3_anomalies(&mut ui, "r84_video_audio_lufs");
    #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
    #[cfg(not(target_env = "ohos"))]
    if let Some(shot_dir) = var_os("DARKROOM_W3_SCREENSHOT_DIR") {
        save_w3_png(
            &ui,
            Path::new(&shot_dir),
            "w3_video_audio_lufs_1440x900.png",
        )?;
    }
    click_w3(&mut ui, "字幕")?;
    click_w3(&mut ui, "+字幕条")?;
    click_w3(&mut ui, "导出字幕")?;
    wait_w3_text(&mut ui, "00:00:")?;
    assert_zero_w3_anomalies(&mut ui, "r84_video_subtitles");
    click_w3(&mut ui, "高级导出")?;
    for codec in ["H.264", "H.265", "ProRes", "AV1", "DNxHR"] {
        assert!(
            ui.exists(&UiSelector::ByText(codec.into())),
            "missing video export codec: {codec}"
        );
    }
    assert_zero_w3_anomalies(&mut ui, "r85_video_export_modal");
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
fn run_r86_r90_polish_close_guard_and_drop() -> Result<(), String> {
    let mut studio: Studio = Darkroom::session_with_document(
        1440,
        900,
        true,
        Document::new(synthetic_subject_photo(128, 96))?,
    )?;
    {
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        ui.step_frames(6).map_err(map_w3_err)?;
        click_w3(&mut ui, "EN")?;
        assert!(
            ui.exists(&UiSelector::ByTextContains(
                "Language switched to English".into()
            )),
            "status bar did not immediately refresh to EN"
        );
        assert!(
            ui.exists(&UiSelector::ByText("Canvas 1".into())),
            "default document tab did not localize to EN"
        );
        assert_zero_w3_anomalies(&mut ui, "r86_photo_dark_en");
        #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
        #[cfg(not(target_env = "ohos"))]
        if let Some(shot_dir) = var_os("DARKROOM_W3_SCREENSHOT_DIR") {
            save_w3_png(&ui, Path::new(&shot_dir), "w3_photo_dark_en_1440x900.png")?;
        }
        click_w3(&mut ui, "中")?;
        click_w3(&mut ui, "标尺")?;
        click_w3(&mut ui, "网格")?;
        click_w3(&mut ui, "导航")?;
        click_w3(&mut ui, "并排")?;
        assert_zero_w3_anomalies(&mut ui, "r86_side_by_side_parity");
        click_w3(&mut ui, "并排")?;
        click_w3(&mut ui, "文件")?;
        click_w3(&mut ui, "数据面板")?;
        click_w3(&mut ui, "取样")?;
        click_w3(&mut ui, "存 A 快照")?;
        assert!(
            ui.exists(&UiSelector::ByTextContains("SSIM".into())),
            "A/B readout missing SSIM"
        );
        assert_zero_w3_anomalies(&mut ui, "r86_ab_ssim");
    }
    let dir: TempDir = tempdir().map_err(|e: Error| e.to_string())?;
    let p1: PathBuf = dir.path().join("drop_a.png");
    let p2: PathBuf = dir.path().join("drop_b.png");
    let png_a: Vec<u8> = Formats::encode(&synthetic_subject_photo(64, 48), "png")?;
    let png_b: Vec<u8> = Formats::encode(&synthetic_starfield(64, 48), "png")?;
    fs::write(&p1, png_a).map_err(|e: Error| e.to_string())?;
    fs::write(&p2, png_b).map_err(|e: Error| e.to_string())?;
    let opened: usize = studio.open_dropped_paths(&[p1, p2])?;
    assert_eq!(opened, 2);
    assert!(studio.has_unsaved_changes());
    let id: WindowId = studio.get_app().get_window_state().get_id();
    studio
        .get_mut_app()
        .dispatch_window_event(WindowEvent::CloseRequested(id));
    assert!(studio.protect_close());
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn r73_r74_pro_layers_groups_styles_shapes_text_smart_objects_and_tools() -> Result<(), String> {
    run_r73_r74_layers_and_tools()
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn r75_r76_pro_develop_auto_wb_tone_local_curve_calib_and_astro_m4() -> Result<(), String> {
    run_r75_r76_develop_and_astro()
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn r79_r80_agent_console_search_19_recipes_dry_run_checkpoint_and_qa() -> Result<(), String> {
    run_r79_r80_agent_console()
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn r83_r85_video_studio_effects_transitions_keyframes_audio_lufs_subtitles_markers_export()
-> Result<(), String> {
    run_r83_r85_video_studio()
}

fn collect_en_cjk_leaks(studio: &Studio) -> Vec<String> {
    let cmds: &[DrawCommand] = studio
        .get_app()
        .get_renderer()
        .get_display_list()
        .get_commands();
    let mut leaks: Vec<String> = Vec::new();
    for cmd in cmds {
        if let DrawCommand::TextRun { text, .. } = cmd {
            let trimmed: &str = text.trim();
            if trimmed == "中" {
                continue;
            }
            if trimmed
                .chars()
                .any(|c: char| ('\u{4E00}'..='\u{9FFF}').contains(&c))
            {
                leaks.push(trimmed.to_owned());
            }
        }
    }
    leaks
}

#[cfg(not(target_arch = "wasm32"))]
fn run_w3_bounce_194_regression() -> Result<(), String> {
    let mut studio: Studio = Darkroom::session_with_document(
        1440,
        900,
        true,
        Document::new(synthetic_starfield(160, 120))?,
    )?;
    {
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        ui.step_frames(6).map_err(map_w3_err)?;
        click_w3(&mut ui, "EN")?;
        assert_zero_w3_anomalies(&mut ui, "bounce194_photo_dark_en");
    }
    let photo_leaks: Vec<String> = collect_en_cjk_leaks(&studio);
    assert!(
        photo_leaks.is_empty(),
        "Photo Dark EN leaked Chinese: {photo_leaks:?}"
    );
    {
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        click_w3(&mut ui, "Rulers")?;
        click_w3(&mut ui, "Astro")?;
        scroll_click_w3(&mut ui, "Pro Astro / Drizzle")?;
        click_w3(&mut ui, "3×3 Tilt")?;
        wait_w3_text(&mut ui, "★)")?;
        wait_w3_idle(&mut ui)?;
        assert_zero_w3_anomalies(&mut ui, "bounce194_astro_dark_en");
        #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
        #[cfg(not(target_env = "ohos"))]
        if let Some(shot_dir) = var_os("DARKROOM_W3_SCREENSHOT_DIR") {
            save_w3_png(
                &ui,
                Path::new(&shot_dir),
                "w3_astro_tilt_dark_en_1440x900.png",
            )?;
        }
    }
    let astro_leaks: Vec<String> = collect_en_cjk_leaks(&studio);
    assert!(
        astro_leaks.is_empty(),
        "Astro Pro Dark EN leaked Chinese: {astro_leaks:?}"
    );
    {
        let cmds: &[DrawCommand] = studio
            .get_app()
            .get_renderer()
            .get_display_list()
            .get_commands();
        let ruler_bg_bottom: f32 = cmds
            .iter()
            .filter_map(|c: &DrawCommand| match c {
                DrawCommand::FillRoundedRect { rect, .. }
                    if rect.get_width() >= 20.0
                        && rect.get_width() <= 28.0
                        && rect.get_height() > 400.0 =>
                {
                    Some(rect.get_y() + rect.get_height())
                }
                _ => None,
            })
            .fold(0.0_f32, f32::max);
        assert!(ruler_bg_bottom > 400.0, "left vertical ruler bar not found");
        for cmd in cmds {
            if let DrawCommand::TextRun { rect, text, .. } = cmd
                && rect.get_x() >= 50.0
                && rect.get_x() <= 80.0
                && rect.get_width() <= 25.0
                && text.chars().all(|c: char| c.is_ascii_digit())
            {
                assert!(
                    rect.get_y() + rect.get_height() <= ruler_bg_bottom + 0.5,
                    "vertical ruler label '{text}' clipped at bottom: y={} h={} bottom={}",
                    rect.get_y(),
                    rect.get_height(),
                    ruler_bg_bottom
                );
            }
        }
    }
    {
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        click_w3(&mut ui, "Rulers")?;
        click_w3(&mut ui, "Light")?;
        click_w3(&mut ui, "Layers")?;
        assert_zero_w3_anomalies(&mut ui, "bounce194_layers_light_en");
        #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
        #[cfg(not(target_env = "ohos"))]
        if let Some(shot_dir) = var_os("DARKROOM_W3_SCREENSHOT_DIR") {
            save_w3_png(&ui, Path::new(&shot_dir), "w3_layers_light_en_1440x900.png")?;
        }
    }
    let layers_leaks: Vec<String> = collect_en_cjk_leaks(&studio);
    assert!(
        layers_leaks.is_empty(),
        "Layers Light EN leaked Chinese: {layers_leaks:?}"
    );
    {
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        click_w3(&mut ui, "Agent")?;
        assert_zero_w3_anomalies(&mut ui, "bounce194_agent_light_en");
        #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
        #[cfg(not(target_env = "ohos"))]
        if let Some(shot_dir) = var_os("DARKROOM_W3_SCREENSHOT_DIR") {
            save_w3_png(&ui, Path::new(&shot_dir), "w3_agent_light_en_1440x900.png")?;
        }
    }
    let agent_leaks: Vec<String> = collect_en_cjk_leaks(&studio);
    assert!(
        agent_leaks.is_empty(),
        "Agent Light EN leaked Chinese: {agent_leaks:?}"
    );
    {
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        click_w3(&mut ui, "Video")?;
        assert!(ui.exists(&UiSelector::ByText("Export".into())));
        assert!(!ui.exists(&UiSelector::ByText("Export Modal".into())));
        click_w3(&mut ui, "Audio")?;
        click_w3(&mut ui, "+Audio")?;
        assert!(!ui.exists(&UiSelector::ByTextContains("A2 A2".into())));
        click_w3(&mut ui, "Measure LUFS")?;
        wait_w3_text(&mut ui, "dBTP")?;
        wait_w3_idle(&mut ui)?;
        assert_zero_w3_anomalies(&mut ui, "bounce194_video_audio_light_en");
        #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
        #[cfg(not(target_env = "ohos"))]
        if let Some(shot_dir) = var_os("DARKROOM_W3_SCREENSHOT_DIR") {
            save_w3_png(
                &ui,
                Path::new(&shot_dir),
                "w3_video_audio_light_en_1440x900.png",
            )?;
        }
    }
    let video_leaks: Vec<String> = collect_en_cjk_leaks(&studio);
    assert!(
        video_leaks.is_empty(),
        "Video Light EN leaked Chinese: {video_leaks:?}"
    );
    {
        let cmds: &[DrawCommand] = studio
            .get_app()
            .get_renderer()
            .get_display_list()
            .get_commands();
        let light_ruler_found: bool = cmds.iter().any(|c: &DrawCommand| match c {
            DrawCommand::FillRoundedRect { rect, color, .. } => {
                rect.get_y() > 650.0
                    && rect.get_width() > 400.0
                    && rect.get_height() >= 22.0
                    && rect.get_height() <= 30.0
                    && color.get_red() > 190
                    && color.get_green() > 190
                    && color.get_blue() > 190
            }
            _ => false,
        });
        assert!(
            light_ruler_found,
            "Video Studio timeline ruler/lanes stayed dark in Light theme"
        );
    }
    {
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        click_w3(&mut ui, "Dark")?;
    }
    {
        let cmds: &[DrawCommand] = studio
            .get_app()
            .get_renderer()
            .get_display_list()
            .get_commands();
        let bright_dark_tc: bool = cmds.iter().any(|c: &DrawCommand| match c {
            DrawCommand::TextRun { text, style, .. } => {
                text.starts_with("00:00:")
                    && style.get_color().get_red() >= 0xc0
                    && style.get_color().get_green() >= 0xc0
                    && style.get_color().get_blue() >= 0xc0
            }
            _ => false,
        });
        assert!(
            bright_dark_tc,
            "Dark theme timeline ruler timestamps remain dim (< #cbd5e1)"
        );
    }
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn r86_r90_locale_refresh_side_by_side_ssim_close_guard_drop_and_screenshots() -> Result<(), String>
{
    run_r86_r90_polish_close_guard_and_drop()
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn w3_bounce_194_en_zero_zh_light_timeline_and_ruler_bounds() -> Result<(), String> {
    run_w3_bounce_194_regression()
}
