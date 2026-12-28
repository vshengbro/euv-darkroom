use super::*;

#[test]
fn desktop_studio_switches_to_astro_pipeline() -> Result<(), String> {
    let mut app: App = Darkroom::studio_app(1366, 850, true)?;
    let mut driver: UiAutomator<'_> = UiAutomator::new(&mut app);
    driver
        .step_frames(3)
        .map_err(|e: AutomationError| e.to_string())?;
    assert!(driver.exists(&UiSelector::ByText("曝光".into())));
    driver
        .click(&UiSelector::ByText("天文".into()))
        .map_err(|e: AutomationError| e.to_string())?;
    driver
        .step_frames(3)
        .map_err(|e: AutomationError| e.to_string())?;
    assert!(driver.exists(&UiSelector::ByText("质量堆栈".into())));
    Ok(())
}
#[test]
fn brush_and_history_change_the_real_preview() -> Result<(), String> {
    let mut app: App = Darkroom::studio_app(1280, 840, true)?;
    let mut driver: UiAutomator<'_> = UiAutomator::new(&mut app);
    let report = |e: AutomationError| e.to_string();
    driver.step_frames(3).map_err(report)?;
    driver
        .click(&UiSelector::ByText("工具".into()))
        .map_err(report)?;
    driver.step_frames(3).map_err(report)?;
    driver
        .click(&UiSelector::ByText("画笔".into()))
        .map_err(report)?;
    driver.step_frames(3).map_err(report)?;
    let center = |driver: &UiAutomator<'_>| -> Result<Vec<u8>, String> {
        let (w, _, data): (u32, u32, Vec<u8>) =
            driver.capture_rgba_snapshot().ok_or("No rendered pixels")?;
        let pos: usize = ((400 * w + 500) * 4) as usize;
        Ok(data[pos..pos + 4].to_vec())
    };
    let base: Vec<u8> = center(&driver)?;
    driver.click_at(500.0, 400.0).map_err(report)?;
    for _ in 0..250 {
        driver.step().map_err(report)?;
        if center(&driver)? != base {
            break;
        }
        sleep(Duration::from_millis(12));
    }
    assert_ne!(center(&driver)?, base);
    driver
        .click(&UiSelector::ByText("撤销".into()))
        .map_err(report)?;
    for _ in 0..250 {
        driver.step().map_err(report)?;
        if center(&driver)? == base {
            break;
        }
        sleep(Duration::from_millis(12));
    }
    assert_eq!(center(&driver)?, base);
    Ok(())
}
#[test]
fn studio_exposes_layer_and_landscape_controls() -> Result<(), String> {
    let mut app: App = Darkroom::studio_app(1366, 850, true)?;
    let mut driver: UiAutomator<'_> = UiAutomator::new(&mut app);
    let report = |e: AutomationError| e.to_string();
    driver.step_frames(3).map_err(report)?;
    for (tab, items) in [
        ("图层", &["向下合并", "柔光", "排除"][..]),
        ("工具", &["线性渐变", "径向渐变", "羽化选区"][..]),
        ("天文", &["缩星"][..]),
        ("调色", &["曝光融合"][..]),
    ] {
        driver
            .click(&UiSelector::ByText(tab.into()))
            .map_err(report)?;
        driver.step_frames(3).map_err(report)?;
        for item in items {
            assert!(
                driver.exists(&UiSelector::ByText((*item).into())),
                "missing control {item}"
            );
        }
    }
    Ok(())
}
#[test]
fn inspector_offers_non_destructive_display_stretch() -> Result<(), String> {
    let mut app: App = Darkroom::studio_app(1280, 840, true)?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(&mut app);
    let report = |e: AutomationError| e.to_string();
    ui.step_frames(3).map_err(report)?;
    ui.click(&UiSelector::ByText("屏显拉伸".into()))
        .map_err(report)?;
    for _ in 0..200 {
        ui.step().map_err(report)?;
        if ui.exists(&UiSelector::ByText("关闭拉伸".into())) {
            break;
        }
        sleep(Duration::from_millis(10));
    }
    ui.click(&UiSelector::ByText("关闭拉伸".into()))
        .map_err(report)?;
    ui.step_frames(3).map_err(report)?;
    assert!(ui.exists(&UiSelector::ByText("屏显拉伸".into())));
    Ok(())
}
#[test]
fn zoom_and_comparison_controls_remain_on_screen() -> Result<(), String> {
    for (width, height) in [(1280, 800), (390, 844), (360, 800), (320, 568)] {
        let mut app: App = Darkroom::studio_app(width, height, true)?;
        let mut ui: UiAutomator<'_> = UiAutomator::new(&mut app);
        let report = |e: AutomationError| e.to_string();
        ui.step_frames(3).map_err(report)?;
        let mut edge: f32 = 0.0;
        for caption in ["对比", "屏显拉伸", "−", "100%", "+", "适屏"] {
            let bounds = ui
                .query(&UiSelector::ByText(caption.into()))
                .map_err(report)?
                .get_screen_bounds();
            let right: f32 = bounds.get_x() + bounds.get_width();
            assert!(
                bounds.get_x() >= edge && bounds.get_width() > 0.0 && right <= width as f32,
                "{width}px: {caption} was clipped or overlapped at {bounds:?}"
            );
            edge = right;
        }
        ui.click(&UiSelector::ByText("+".into())).map_err(report)?;
        ui.step_frames(2).map_err(report)?;
        assert!(ui.exists(&UiSelector::ByText("125%".into())));
        ui.click(&UiSelector::ByText("适屏".into()))
            .map_err(report)?;
        ui.step_frames(2).map_err(report)?;
        assert!(ui.exists(&UiSelector::ByText("100%".into())));
    }
    Ok(())
}

#[test]
fn painting_a_layer_mask_can_be_disabled_and_removed_in_the_editor() -> Result<(), String> {
    let mut app: App = Darkroom::studio_app(1280, 840, true)?;
    let mut driver: UiAutomator<'_> = UiAutomator::new(&mut app);
    let report = |e: AutomationError| e.to_string();
    driver.step_frames(3).map_err(report)?;
    let sample = |driver: &UiAutomator<'_>| -> Result<Vec<u8>, String> {
        let (w, _, data): (u32, u32, Vec<u8>) =
            driver.capture_rgba_snapshot().ok_or("No pixels")?;
        let index: usize = ((400 * w + 500) * 4) as usize;
        Ok(data[index..index + 4].to_vec())
    };
    let original: Vec<u8> = sample(&driver)?;
    for button in ["工具", "蒙版"] {
        driver
            .click(&UiSelector::ByText(button.into()))
            .map_err(report)?;
        driver.step_frames(3).map_err(report)?;
    }
    driver.click_at(500.0, 400.0).map_err(report)?;
    for _ in 0..250 {
        driver.step().map_err(report)?;
        if sample(&driver)? != original {
            break;
        }
        sleep(Duration::from_millis(12));
    }
    assert_ne!(sample(&driver)?, original);
    driver
        .click(&UiSelector::ByText("图层".into()))
        .map_err(report)?;
    driver.step_frames(3).map_err(report)?;
    for (action, restored) in [("停用蒙版", true), ("启用蒙版", false), ("移除蒙版", true)]
    {
        driver
            .click(&UiSelector::ByText(action.into()))
            .map_err(report)?;
        for _ in 0..250 {
            driver.step().map_err(report)?;
            if (sample(&driver)? == original) == restored {
                break;
            }
            sleep(Duration::from_millis(12));
        }
        assert_eq!(sample(&driver)? == original, restored, "{action}");
    }
    Ok(())
}
#[test]
fn ser_controls_fit_responsive_inspector() -> Result<(), String> {
    for (width, height) in [(1280, 800), (390, 844), (320, 568)] {
        let mut app: App = Darkroom::studio_app(width, height, true)?;
        let mut ui: UiAutomator<'_> = UiAutomator::new(&mut app);
        let report = |e: AutomationError| e.to_string();
        ui.step_frames(3).map_err(report)?;
        for tab in ["天文", "SER 选帧"] {
            ui.click(&UiSelector::ByText(tab.into())).map_err(report)?;
            ui.step_frames(3).map_err(report)?;
        }
        for name in [
            "天文",
            "SER 选帧",
            "起始帧",
            "结束帧",
            "Siril 兼容",
            "SER 规范",
            "打开选段",
        ] {
            let bounds = ui
                .query(&UiSelector::ByText(name.into()))
                .map_err(report)?
                .get_screen_bounds();
            assert!(
                bounds.get_x() >= 0.0
                    && bounds.get_width() > 0.0
                    && bounds.get_x() + bounds.get_width() <= width as f32,
                "{name}: {bounds:?}"
            );
            if width >= 780 {
                assert!(
                    bounds.get_y() + bounds.get_height() <= height as f32,
                    "{name}: {bounds:?}"
                );
            }
        }
    }
    Ok(())
}

fn click(ui: &mut UiAutomator<'_>, text: &str) -> Result<(), String> {
    ui.click(&UiSelector::ByText(text.into()))
        .map_err(|e: AutomationError| e.to_string())?;
    ui.step_frames(3)
        .map_err(|e: AutomationError| e.to_string())?;
    Ok(())
}

fn wait_status(ui: &mut UiAutomator<'_>, text: &str) -> Result<(), String> {
    for _ in 0..500 {
        ui.step().map_err(|e: AutomationError| e.to_string())?;
        if ui.exists(&UiSelector::ByTextContains(text.into())) {
            return Ok(());
        }
        sleep(Duration::from_millis(12));
    }
    Err(format!("status missing: {text}"))
}

fn wait_grade_job(ui: &mut UiAutomator<'_>) -> Result<(), String> {
    for _ in 0..500 {
        ui.step().map_err(|e: AutomationError| e.to_string())?;
        if ui.exists(&UiSelector::ByTextContains("完成".into()))
            || ui.exists(&UiSelector::ByTextContains("低分辨率试调".into()))
        {
            return Ok(());
        }
        sleep(Duration::from_millis(12));
    }
    Err("grade worker did not finish".into())
}

fn set_exposure(ui: &mut UiAutomator<'_>, fraction: f32) -> Result<(), String> {
    let selector: UiSelector = UiSelector::ByRole("slider".into());
    let (x, y, width, height): (f32, f32, f32, f32) = (
        ui.query(&selector)
            .map_err(|e: AutomationError| e.to_string())?
            .get_screen_bounds()
            .get_x(),
        ui.query(&selector)
            .map_err(|e: AutomationError| e.to_string())?
            .get_screen_bounds()
            .get_y(),
        ui.query(&selector)
            .map_err(|e: AutomationError| e.to_string())?
            .get_screen_bounds()
            .get_width(),
        ui.query(&selector)
            .map_err(|e: AutomationError| e.to_string())?
            .get_screen_bounds()
            .get_height(),
    );
    ui.click_at(x + 1.0 + (width - 2.0) * fraction, y + height * 0.5)
        .map_err(|e: AutomationError| e.to_string())?;
    ui.step_frames(3)
        .map_err(|e: AutomationError| e.to_string())?;
    Ok(())
}

fn canvas_document_pixel(
    ui: &UiAutomator<'_>,
    width: u32,
    height: u32,
    x: u32,
    y: u32,
) -> Result<[u8; 4], String> {
    let selector: UiSelector = UiSelector::ByA11yLabel("影像画布".into());
    let (logical_x, logical_y, logical_width, logical_height): (f32, f32, f32, f32) = (
        ui.query(&selector)
            .map_err(|e: AutomationError| e.to_string())?
            .get_screen_bounds()
            .get_x(),
        ui.query(&selector)
            .map_err(|e: AutomationError| e.to_string())?
            .get_screen_bounds()
            .get_y(),
        ui.query(&selector)
            .map_err(|e: AutomationError| e.to_string())?
            .get_screen_bounds()
            .get_width(),
        ui.query(&selector)
            .map_err(|e: AutomationError| e.to_string())?
            .get_screen_bounds()
            .get_height(),
    );
    let (physical_x, physical_y, physical_width, physical_height): (f32, f32, f32, f32) = (
        ui.query(&selector)
            .map_err(|e: AutomationError| e.to_string())?
            .get_layout_constraints()
            .get_physical_bounds()
            .get_x(),
        ui.query(&selector)
            .map_err(|e: AutomationError| e.to_string())?
            .get_layout_constraints()
            .get_physical_bounds()
            .get_y(),
        ui.query(&selector)
            .map_err(|e: AutomationError| e.to_string())?
            .get_layout_constraints()
            .get_physical_bounds()
            .get_width(),
        ui.query(&selector)
            .map_err(|e: AutomationError| e.to_string())?
            .get_layout_constraints()
            .get_physical_bounds()
            .get_height(),
    );
    let scale: f32 = (logical_width / width as f32).min(logical_height / height as f32);
    let stage_x: f32 = logical_x + (logical_width - scale * width as f32) * 0.5;
    let stage_y: f32 = logical_y + (logical_height - scale * height as f32) * 0.5;
    let sample_x: f32 = stage_x + (x as f32 + 0.5) * scale;
    let sample_y: f32 = stage_y + (y as f32 + 0.5) * scale;
    let (frame_width, frame_height, frame): (u32, u32, Vec<u8>) =
        ui.capture_rgba_snapshot().ok_or("no frame")?;
    let pixel_x: u32 = (physical_x + (sample_x - logical_x) * physical_width / logical_width)
        .floor()
        .clamp(0.0, frame_width.saturating_sub(1) as f32) as u32;
    let pixel_y: u32 = (physical_y + (sample_y - logical_y) * physical_height / logical_height)
        .floor()
        .clamp(0.0, frame_height.saturating_sub(1) as f32) as u32;
    let offset: usize = ((pixel_y * frame_width + pixel_x) * 4) as usize;
    let mut pixel: [u8; 4] = [0; 4];
    pixel.copy_from_slice(&frame[offset..offset + 4]);
    Ok(pixel)
}

fn canvas_signature(ui: &UiAutomator<'_>) -> Result<Vec<u8>, String> {
    let (width, _, frame): (u32, u32, Vec<u8>) = ui.capture_rgba_snapshot().ok_or("no frame")?;
    let mut pixels: Vec<u8> = Vec::new();
    for y in 390..411 {
        let offset: usize = ((y * width + 300) * 4) as usize;
        pixels.extend_from_slice(&frame[offset..offset + 350 * 4]);
    }
    Ok(pixels)
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn grade_exposure_change_invalidates_pending_preview() -> Result<(), String> {
    let document: Document = Document::new(Rgba32FImage::from_pixel(
        1920,
        1080,
        Rgba([0.15, 0.12, 0.03, 1.0]),
    ))?;
    let mut studio: Studio = Darkroom::session_with_document(1280, 840, true, document)?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
    ui.step_frames(3)
        .map_err(|e: AutomationError| e.to_string())?;
    let original: [u8; 4] = canvas_document_pixel(&ui, 1920, 1080, 960, 540)?;
    set_exposure(&mut ui, 1.0)?;
    assert!(ui.exists(&UiSelector::ByText("+5.00".into())));
    ui.click(&UiSelector::ByText("试调".into()))
        .map_err(|e: AutomationError| e.to_string())?;
    assert!(ui.exists(&UiSelector::ByTextContains("处理中".into())));
    set_exposure(&mut ui, 0.0)?;
    assert!(ui.exists(&UiSelector::ByText("-5.00".into())));
    wait_grade_job(&mut ui)?;
    ui.step_frames(2)
        .map_err(|e: AutomationError| e.to_string())?;
    assert_eq!(canvas_document_pixel(&ui, 1920, 1080, 960, 540)?, original);
    assert!(!ui.exists(&UiSelector::ByTextContains("低分辨率试调".into())));
    click(&mut ui, "试调")?;
    wait_status(&mut ui, "低分辨率试调")?;
    ui.step_frames(2)
        .map_err(|e: AutomationError| e.to_string())?;
    assert_ne!(canvas_document_pixel(&ui, 1920, 1080, 960, 540)?, original);
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn grade_exposure_change_invalidates_visible_preview() -> Result<(), String> {
    let document: Document = Document::new(Rgba32FImage::from_pixel(
        320,
        240,
        Rgba([0.15, 0.12, 0.03, 1.0]),
    ))?;
    let mut studio: Studio = Darkroom::session_with_document(1280, 840, true, document)?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
    ui.step_frames(3)
        .map_err(|e: AutomationError| e.to_string())?;
    let original: [u8; 4] = canvas_document_pixel(&ui, 320, 240, 160, 120)?;
    set_exposure(&mut ui, 1.0)?;
    click(&mut ui, "试调")?;
    wait_status(&mut ui, "低分辨率试调")?;
    ui.step_frames(2)
        .map_err(|e: AutomationError| e.to_string())?;
    let stale: [u8; 4] = canvas_document_pixel(&ui, 320, 240, 160, 120)?;
    assert_ne!(stale, original);
    set_exposure(&mut ui, 0.0)?;
    assert!(ui.exists(&UiSelector::ByText("-5.00".into())));
    ui.step_frames(2)
        .map_err(|e: AutomationError| e.to_string())?;
    assert_eq!(canvas_document_pixel(&ui, 320, 240, 160, 120)?, original);
    assert!(!ui.exists(&UiSelector::ByTextContains("低分辨率试调".into())));
    click(&mut ui, "试调")?;
    wait_status(&mut ui, "低分辨率试调")?;
    ui.step_frames(2)
        .map_err(|e: AutomationError| e.to_string())?;
    let fresh: [u8; 4] = canvas_document_pixel(&ui, 320, 240, 160, 120)?;
    assert_ne!(fresh, original);
    assert_ne!(fresh, stale);
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn grade_preview_is_discarded_when_leaving_and_returning_to_develop() -> Result<(), String> {
    let document: Document = Document::new(Rgba32FImage::from_pixel(
        320,
        240,
        Rgba([0.15, 0.12, 0.03, 1.0]),
    ))?;
    let mut studio: Studio = Darkroom::session_with_document(1280, 840, true, document)?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
    ui.step_frames(3)
        .map_err(|e: AutomationError| e.to_string())?;
    let original: [u8; 4] = canvas_document_pixel(&ui, 320, 240, 160, 120)?;
    set_exposure(&mut ui, 1.0)?;
    click(&mut ui, "试调")?;
    wait_status(&mut ui, "低分辨率试调")?;
    ui.step_frames(2)
        .map_err(|e: AutomationError| e.to_string())?;
    assert_ne!(canvas_document_pixel(&ui, 320, 240, 160, 120)?, original);
    click(&mut ui, "工具")?;
    assert_eq!(canvas_document_pixel(&ui, 320, 240, 160, 120)?, original);
    click(&mut ui, "调色")?;
    assert!(ui.exists(&UiSelector::ByText("+5.00".into())));
    assert_eq!(canvas_document_pixel(&ui, 320, 240, 160, 120)?, original);
    click(&mut ui, "试调")?;
    wait_status(&mut ui, "低分辨率试调")?;
    ui.step_frames(2)
        .map_err(|e: AutomationError| e.to_string())?;
    assert_ne!(canvas_document_pixel(&ui, 320, 240, 160, 120)?, original);
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn grade_exposure_preserves_unselected_pixels_and_applies_in_one_undo_step() -> Result<(), String> {
    let mut document: Document = Document::new(Rgba32FImage::from_pixel(
        320,
        240,
        Rgba([0.15, 0.12, 0.03, 1.0]),
    ))?;
    document.edit(Edit::Add(
        "top".into(),
        Rgba32FImage::from_pixel(320, 240, Rgba([0.1, 0.8, 0.5, 1.0])),
    ))?;
    document.edit(Edit::Opacity(0.5))?;
    document.edit(Edit::Rect(0, 0, 160, 240))?;
    let mut studio: Studio = Darkroom::session_with_document(1280, 840, true, document)?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
    ui.step_frames(3)
        .map_err(|e: AutomationError| e.to_string())?;
    let original_inside: [u8; 4] = canvas_document_pixel(&ui, 320, 240, 80, 120)?;
    let original_outside: [u8; 4] = canvas_document_pixel(&ui, 320, 240, 240, 120)?;
    let original: Vec<u8> = canvas_signature(&ui)?;
    set_exposure(&mut ui, 1.0)?;
    assert!(ui.exists(&UiSelector::ByText("+5.00".into())));
    click(&mut ui, "试调")?;
    wait_status(&mut ui, "低分辨率试调")?;
    ui.step_frames(2)
        .map_err(|e: AutomationError| e.to_string())?;
    let draft_inside: [u8; 4] = canvas_document_pixel(&ui, 320, 240, 80, 120)?;
    let draft_outside: [u8; 4] = canvas_document_pixel(&ui, 320, 240, 240, 120)?;
    let draft: Vec<u8> = canvas_signature(&ui)?;
    assert_ne!(draft_inside, original_inside);
    assert_eq!(draft_outside, original_outside);
    click(&mut ui, "应用")?;
    wait_status(&mut ui, "完成")?;
    ui.step_frames(2)
        .map_err(|e: AutomationError| e.to_string())?;
    assert_eq!(canvas_signature(&ui)?, draft);
    click(&mut ui, "撤销")?;
    wait_status(&mut ui, "完成")?;
    ui.step_frames(2)
        .map_err(|e: AutomationError| e.to_string())?;
    assert_eq!(canvas_signature(&ui)?, original);
    click(&mut ui, "重做")?;
    wait_status(&mut ui, "完成")?;
    ui.step_frames(2)
        .map_err(|e: AutomationError| e.to_string())?;
    assert_eq!(canvas_signature(&ui)?, draft);
    Ok(())
}
