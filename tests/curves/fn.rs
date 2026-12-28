use super::*;

#[test]
fn curves_panel_drags_handles_and_commits_reversibly() -> Result<(), String> {
    let mut app: App = Darkroom::studio_app(1280, 840, true)?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(&mut app);
    let report = |e: AutomationError| e.to_string();
    ui.step_frames(3).map_err(report)?;
    ui.click(&UiSelector::ByText("调色".into()))
        .map_err(report)?;
    ui.step_frames(2).map_err(report)?;
    ui.click(&UiSelector::ByText("曲线".into()))
        .map_err(report)?;
    ui.step_frames(3).map_err(report)?;
    for caption in [
        "RGB",
        "红",
        "绿",
        "蓝",
        "S",
        "提亮",
        "重置通道",
        "全部重置",
        "预览曲线",
        "应用曲线",
        "返回调色",
    ] {
        assert!(
            ui.exists(&UiSelector::ByText(caption.into())),
            "missing {caption}"
        );
    }
    let sample = |ui: &UiAutomator<'_>| -> Result<Vec<u8>, String> {
        let (w, _, data): (u32, u32, Vec<u8>) = ui.capture_rgba_snapshot().ok_or("No pixels")?;
        let offset: usize = ((400 * w + 500) * 4) as usize;
        Ok(data[offset..offset + 4].to_vec())
    };
    let original: Vec<u8> = sample(&ui)?;
    let plot = ui
        .query(&UiSelector::ByA11yLabel("曲线编辑器".into()))
        .map_err(report)?
        .get_screen_bounds();
    let x: f32 = plot.get_x() + plot.get_width() * 0.5;
    let y: f32 = plot.get_y() + plot.get_height() * 0.5;
    ui.drag_points(x, y, x, y - (plot.get_height() - 20.0) * 0.25)
        .map_err(report)?;
    ui.step_frames(2).map_err(report)?;
    assert!(ui.exists(&UiSelector::ByTextContains("输出 0.75".into())));
    ui.click(&UiSelector::ByText("预览曲线".into()))
        .map_err(report)?;
    for _ in 0..250 {
        ui.step().map_err(report)?;
        if ui.exists(&UiSelector::ByTextContains("曲线预览".into())) {
            break;
        }
        sleep(Duration::from_millis(10));
    }
    assert!(ui.exists(&UiSelector::ByTextContains("曲线预览".into())));
    let preview: Vec<u8> = sample(&ui)?;
    assert_ne!(preview, original);
    ui.click(&UiSelector::ByText("应用曲线".into()))
        .map_err(report)?;
    for _ in 0..250 {
        ui.step().map_err(report)?;
        if ui.exists(&UiSelector::ByTextContains("完成".into())) {
            break;
        }
        sleep(Duration::from_millis(10));
    }
    assert!(ui.exists(&UiSelector::ByTextContains("完成".into())));
    assert_eq!(sample(&ui)?, preview);
    assert!(ui.exists(&UiSelector::ByTextContains("输出 0.75".into())));
    ui.click(&UiSelector::ByText("撤销".into()))
        .map_err(report)?;
    ui.step_frames(20).map_err(report)?;
    for _ in 0..250 {
        ui.step().map_err(report)?;
        if ui.exists(&UiSelector::ByTextContains("输出 0.50".into())) {
            break;
        }
        sleep(Duration::from_millis(10));
    }
    assert!(ui.exists(&UiSelector::ByTextContains("输出 0.50".into())));
    assert_eq!(sample(&ui)?, original);
    ui.click(&UiSelector::ByText("重做".into()))
        .map_err(report)?;
    for _ in 0..200 {
        ui.step().map_err(report)?;
        if ui.exists(&UiSelector::ByTextContains("输出 0.75".into())) {
            break;
        }
        sleep(Duration::from_millis(10));
    }
    assert_eq!(sample(&ui)?, preview);
    ui.click(&UiSelector::ByText("返回调色".into()))
        .map_err(report)?;
    ui.step_frames(3).map_err(report)?;
    assert!(ui.exists(&UiSelector::ByText("曝光融合".into())));
    Ok(())
}

#[test]
fn changing_tabs_discards_preview_not_the_saved_image() -> Result<(), String> {
    let mut app: App = Darkroom::studio_app(1280, 840, true)?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(&mut app);
    let report = |e: AutomationError| e.to_string();
    let sample = |ui: &UiAutomator<'_>| -> Result<Vec<u8>, String> {
        let (w, _, data): (u32, u32, Vec<u8>) = ui.capture_rgba_snapshot().ok_or("No pixels")?;
        let offset: usize = ((400 * w + 500) * 4) as usize;
        Ok(data[offset..offset + 4].to_vec())
    };
    ui.step_frames(3).map_err(report)?;
    let original: Vec<u8> = sample(&ui)?;
    for label in ["曲线", "红", "提亮", "预览曲线"] {
        ui.click(&UiSelector::ByText(label.into()))
            .map_err(report)?;
        ui.step_frames(3).map_err(report)?;
    }
    for _ in 0..200 {
        ui.step().map_err(report)?;
        if ui.exists(&UiSelector::ByTextContains("曲线预览".into())) {
            break;
        }
        sleep(Duration::from_millis(10));
    }
    let red: Vec<u8> = sample(&ui)?;
    assert_ne!(original[0], red[0]);
    assert_eq!(&original[1..], &red[1..]);
    ui.click(&UiSelector::ByText("重置通道".into()))
        .map_err(report)?;
    ui.step_frames(3).map_err(report)?;
    assert_eq!(sample(&ui)?, original);
    for label in ["提亮", "预览曲线"] {
        ui.click(&UiSelector::ByText(label.into()))
            .map_err(report)?;
        ui.step_frames(3).map_err(report)?;
    }
    for _ in 0..200 {
        ui.step().map_err(report)?;
        if sample(&ui)? == red {
            break;
        }
        sleep(Duration::from_millis(10));
    }
    assert_eq!(sample(&ui)?, red);
    ui.click(&UiSelector::ByText("图层".into()))
        .map_err(report)?;
    ui.step_frames(4).map_err(report)?;
    assert_eq!(sample(&ui)?, original);
    Ok(())
}
