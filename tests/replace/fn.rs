use super::*;

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn rgb_panel_featureless_measurement_is_clean_and_leaves_manual_control_available()
-> Result<(), String> {
    let image: Rgba32FImage = Rgba32FImage::from_pixel(320, 240, Rgba([0.25, 0.6, 0.1, 1.0]));
    let mut studio: Studio =
        Darkroom::session_with_document(1280, 840, true, Document::new(image)?)?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
    ui.step_frames(3)
        .map_err(|e: AutomationError| e.to_string())?;
    click(&mut ui, "天文")?;
    click(&mut ui, "RGB 对齐")?;
    let before: Vec<u8> = canvas_signature(&ui)?.2;
    click(&mut ui, "自动测量")?;
    wait_status(&mut ui, "无法可靠测量")?;
    assert_eq!(canvas_signature(&ui)?.2, before);
    click(&mut ui, "应用对齐")?;
    wait_status(&mut ui, "偏移为零")?;
    click(&mut ui, "红左")?;
    assert!(ui.exists(&UiSelector::ByTextContains("-0.25".into())));
    assert!(!studio.has_unsaved_changes());
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn rgb_panel_nonzero_noop_does_not_mark_the_document_dirty() -> Result<(), String> {
    let image: Rgba32FImage = Rgba32FImage::from_pixel(320, 240, Rgba([0.25, 0.6, 0.1, 1.0]));
    let mut studio: Studio =
        Darkroom::session_with_document(1280, 840, true, Document::new(image)?)?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
    ui.step_frames(3)
        .map_err(|e: AutomationError| e.to_string())?;
    click(&mut ui, "天文")?;
    click(&mut ui, "RGB 对齐")?;
    let before: Vec<u8> = canvas_signature(&ui)?.2;
    click(&mut ui, "红右")?;
    click(&mut ui, "应用对齐")?;
    wait_status(&mut ui, "对齐未改变像素")?;
    assert_eq!(canvas_signature(&ui)?.2, before);
    assert!(!studio.has_unsaved_changes());
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn rgb_panel_nonzero_noop_with_zero_selection_keeps_history_clean() -> Result<(), String> {
    let mut doc: Document = Document::new(rgb_misaligned_scene())?;
    doc.edit(Edit::Coverage(vec![0.0; 320 * 240], false))?;
    let mut studio: Studio = Darkroom::session_with_document(1280, 840, true, doc)?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
    ui.step_frames(3)
        .map_err(|e: AutomationError| e.to_string())?;
    click(&mut ui, "天文")?;
    click(&mut ui, "RGB 对齐")?;
    let before: Vec<u8> = canvas_signature(&ui)?.2;
    click(&mut ui, "红右")?;
    click(&mut ui, "应用对齐")?;
    wait_status(&mut ui, "对齐未改变像素")?;
    assert_eq!(canvas_signature(&ui)?.2, before);
    assert!(!studio.has_unsaved_changes());
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn rgb_panel_nonzero_noop_preview_does_not_mark_the_document_dirty() -> Result<(), String> {
    let image: Rgba32FImage = Rgba32FImage::from_pixel(320, 240, Rgba([0.25, 0.6, 0.1, 1.0]));
    let mut studio: Studio =
        Darkroom::session_with_document(1280, 840, true, Document::new(image)?)?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
    ui.step_frames(3)
        .map_err(|e: AutomationError| e.to_string())?;
    click(&mut ui, "天文")?;
    click(&mut ui, "RGB 对齐")?;
    let before: Vec<u8> = canvas_signature(&ui)?.2;
    click(&mut ui, "红右")?;
    click(&mut ui, "预览对齐")?;
    wait_status(&mut ui, "对齐未改变像素")?;
    assert_eq!(canvas_signature(&ui)?.2, before);
    assert!(!studio.has_unsaved_changes());
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn rgb_panel_manual_step_changes_only_red_then_invalidates_the_trial() -> Result<(), String> {
    let mut studio: Studio =
        Darkroom::session_with_document(1280, 840, true, Document::new(rgb_misaligned_scene())?)?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
    ui.step_frames(3)
        .map_err(|e: AutomationError| e.to_string())?;
    click(&mut ui, "天文")?;
    click(&mut ui, "RGB 对齐")?;
    let before: Vec<u8> = canvas_signature(&ui)?.2;
    click(&mut ui, "红左")?;
    click(&mut ui, "预览对齐")?;
    wait_status(&mut ui, "对齐预览")?;
    let draft: Vec<u8> = canvas_signature(&ui)?.2;
    assert!(
        before
            .as_chunks::<4>()
            .0
            .iter()
            .zip(draft.as_chunks::<4>().0.iter())
            .any(|(a, b)| a[0] != b[0])
    );
    assert!(
        before
            .as_chunks::<4>()
            .0
            .iter()
            .zip(draft.as_chunks::<4>().0.iter())
            .all(|(a, b)| a[1..] == b[1..])
    );
    click(&mut ui, "蓝下")?;
    assert_eq!(canvas_signature(&ui)?.2, before);
    click(&mut ui, "预览对齐")?;
    wait_status(&mut ui, "对齐预览")?;
    click(&mut ui, "图层")?;
    assert_eq!(canvas_signature(&ui)?.2, before);
    click(&mut ui, "天文")?;
    click(&mut ui, "RGB 对齐")?;
    click(&mut ui, "应用对齐")?;
    wait_status(&mut ui, "偏移为零")?;
    assert!(!studio.has_unsaved_changes());
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
fn rgb_misaligned_scene() -> Rgba32FImage {
    Rgba32FImage::from_fn(320, 240, |x: u32, y: u32| {
        let value = |u: i32, v: i32| -> f32 {
            let mut sum: f32 = 0.005;
            for (cx, cy) in [
                (171, 120),
                (101, 151),
                (178, 89),
                (124, 114),
                (171, 117),
                (72, 52),
                (238, 174),
                (81, 207),
                (215, 75),
                (217, 189),
                (278, 142),
            ] {
                let dist: f32 = ((u - cx).pow(2) + (v - cy).pow(2)) as f32;
                sum += 0.53 * (-dist / 6.0).exp();
            }
            sum
        };
        let u: i32 = x as i32;
        let v: i32 = y as i32;
        Rgba([value(u - 3, v + 2), value(u, v), value(u + 2, v - 1), 1.0])
    })
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn rgb_panel_automatic_preview_is_reversible_and_matches_selected_commit() -> Result<(), String> {
    let mut doc: Document = Document::new(rgb_misaligned_scene())?;
    doc.edit(Edit::Rect(160, 0, 160, 240))?;
    let mut studio: Studio = Darkroom::session_with_document(1280, 840, true, doc)?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
    ui.step_frames(3)
        .map_err(|e: AutomationError| e.to_string())?;
    click(&mut ui, "天文")?;
    click(&mut ui, "RGB 对齐")?;
    let before: Vec<u8> = canvas_signature(&ui)?.2;
    let protected: [u8; 4] = canvas_pixel_at(&ui, 366.0, 401.0)?;
    click(&mut ui, "自动测量")?;
    wait_status(&mut ui, "对齐预览")?;
    let draft: Vec<u8> = canvas_signature(&ui)?.2;
    assert_ne!(draft, before);
    assert_eq!(canvas_pixel_at(&ui, 366.0, 401.0)?, protected);
    click(&mut ui, "取消预览")?;
    assert_eq!(canvas_signature(&ui)?.2, before);
    click(&mut ui, "预览对齐")?;
    wait_status(&mut ui, "对齐预览")?;
    assert_eq!(canvas_signature(&ui)?.2, draft);
    click(&mut ui, "应用对齐")?;
    wait_status(&mut ui, "已对齐红蓝通道")?;
    assert_eq!(canvas_signature(&ui)?.2, draft);
    assert_eq!(canvas_pixel_at(&ui, 366.0, 401.0)?, protected);
    click(&mut ui, "应用对齐")?;
    wait_status(&mut ui, "偏移为零")?;
    click(&mut ui, "撤销")?;
    wait_status(&mut ui, "|     完成")?;
    assert_eq!(canvas_signature(&ui)?.2, before);
    click(&mut ui, "重做")?;
    wait_status(&mut ui, "|     完成")?;
    assert_eq!(canvas_signature(&ui)?.2, draft);
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn rgb_panel_reduced_preview_matches_full_resolution_commit() -> Result<(), String> {
    let mut doc: Document = Document::new(rgb_large_misaligned_scene())?;
    doc.edit(Edit::GradientSelection(
        (0, 0),
        (0, 1439),
        GradientShape::Linear,
        SelectionOp::Replace,
    ))?;
    let mut studio: Studio = Darkroom::session_with_document(1280, 840, true, doc)?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
    ui.step_frames(3)
        .map_err(|e: AutomationError| e.to_string())?;
    click(&mut ui, "天文")?;
    click(&mut ui, "RGB 对齐")?;
    click(&mut ui, "自动测量")?;
    wait_status(&mut ui, "对齐预览")?;
    let draft: Vec<u8> = canvas_region_signature(&ui)?;
    click(&mut ui, "应用对齐")?;
    wait_status(&mut ui, "已对齐红蓝通道")?;
    assert!(
        canvas_region_signature(&ui)? == draft,
        "reduced RGB preview differs from full-resolution commit"
    );
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
fn rgb_large_misaligned_scene() -> Rgba32FImage {
    Rgba32FImage::from_fn(2560, 1440, |x: u32, y: u32| {
        let value = |u: f32, v: f32| -> f32 {
            let mut sum: f32 = 0.005;
            for (cx, cy) in [
                (1368.0, 960.0),
                (808.0, 1208.0),
                (1424.0, 712.0),
                (992.0, 912.0),
                (1368.0, 936.0),
                (576.0, 416.0),
                (1904.0, 1392.0),
                (648.0, 1656.0),
                (1720.0, 600.0),
                (1736.0, 1512.0),
                (2224.0, 1136.0),
            ] {
                let dist: f32 = (u - cx).powi(2) + (v - cy).powi(2);
                sum += 0.53 * (-dist / 6.0).exp();
            }
            sum
        };
        let u: f32 = x as f32;
        let v: f32 = y as f32;
        Rgba([
            value(u - 2.35, v + 1.4),
            value(u, v),
            value(u + 3.2, v - 4.45),
            1.0,
        ])
    })
}

#[test]
fn rgb_panel_can_reset_or_leave_without_changing_the_document() -> Result<(), String> {
    for (width, height) in [(320, 568), (390, 844), (1280, 840)] {
        let mut studio: Studio = Darkroom::session(width, height, true)?;
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        let report = |e: AutomationError| e.to_string();
        ui.step_frames(3).map_err(report)?;
        click(&mut ui, "天文")?;
        click(&mut ui, "RGB 对齐")?;
        for key in [
            "返回天文",
            "自动测量",
            "应用对齐",
            "归零",
            "红 X",
            "红 Y",
            "蓝 X",
            "蓝 Y",
        ] {
            let b = ui
                .query(&UiSelector::ByText(key.into()))
                .map_err(report)?
                .get_screen_bounds();
            assert!(
                b.get_x() >= 0.0
                    && b.get_x() + b.get_width() <= width as f32
                    && b.get_y() + b.get_height() <= height as f32 - 24.0,
                "{width} {key} {b:?}"
            );
        }
        click(&mut ui, "归零")?;
        click(&mut ui, "应用对齐")?;
        wait_status(&mut ui, "偏移为零")?;
        click(&mut ui, "返回天文")?;
        assert!(ui.exists(&UiSelector::ByText("质量堆栈".into())));
        assert!(!studio.has_unsaved_changes());
    }
    Ok(())
}

#[test]
fn clone_stamp_sampling_only_is_clean_and_reachable_on_compact_screens() -> Result<(), String> {
    for (w, h) in [(320, 568), (360, 740), (390, 844), (1280, 800)] {
        let mut studio: Studio = Darkroom::session(w, h, true)?;
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        let report = |e: AutomationError| e.to_string();
        ui.step_frames(3).map_err(report)?;
        click(&mut ui, "工具")?;
        let key = ui
            .query(&UiSelector::ByText("仿制图章".into()))
            .map_err(report)?
            .get_screen_bounds();
        assert!(
            key.get_x() >= 0.0
                && key.get_x() + key.get_width() <= w as f32
                && key.get_y() + key.get_height() <= h as f32 - 24.0,
            "{w} {key:?}"
        );
        click(&mut ui, "仿制图章")?;
        for name in ["返回工具", "重新取样", "半径 · px", "硬度", "不透明度"] {
            let b = ui
                .query(&UiSelector::ByText(name.into()))
                .map_err(report)?
                .get_screen_bounds();
            assert!(
                b.get_x() >= 0.0
                    && b.get_x() + b.get_width() <= w as f32
                    && b.get_y() + b.get_height() <= h as f32 - 24.0,
                "{w} {name} {b:?}"
            );
        }
        let area = ui
            .query(&UiSelector::ByA11yLabel("影像画布".into()))
            .map_err(report)?
            .get_screen_bounds();
        let cx: f32 = area.get_x() + area.get_width() * 0.5;
        let cy: f32 = area.get_y() + area.get_height() * 0.5;
        ui.click_at(cx, cy).map_err(report)?;
        wait_status(&mut ui, "已取样")?;
        assert!(ui.exists(&UiSelector::ByTextContains("取样点".into())));
        click(&mut ui, "重新取样")?;
        assert!(ui.exists(&UiSelector::ByTextContains("点按图像取样".into())));
        ui.click_at(cx, cy).map_err(report)?;
        wait_status(&mut ui, "已取样")?;
        click(&mut ui, "图层")?;
        click(&mut ui, "工具")?;
        click(&mut ui, "仿制图章")?;
        assert!(ui.exists(&UiSelector::ByTextContains("点按图像取样".into())));
        click(&mut ui, "返回工具")?;
        assert!(ui.exists(&UiSelector::ByText("画笔".into())));
        assert!(!studio.has_unsaved_changes());
    }
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn clone_stamp_drag_samples_one_ungraded_layer_and_undoes_in_one_step() -> Result<(), String> {
    let image: Rgba32FImage = Rgba32FImage::from_fn(320, 240, |x: u32, _: u32| {
        if x < 105 {
            Rgba([0.8, 0.1, 0.02, 1.0])
        } else {
            Rgba([0.01, 0.1, 0.75, 1.0])
        }
    });
    let mut doc: Document = Document::new(image)?;
    doc.edit(Edit::Rect(160, 0, 68, 240))?;
    let mut studio: Studio = Darkroom::session_with_document(1280, 840, true, doc)?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
    let report = |e: AutomationError| e.to_string();
    ui.step_frames(3).map_err(report)?;
    click(&mut ui, "工具")?;
    click(&mut ui, "仿制图章")?;
    let before: [u8; 4] = canvas_pixel_at(&ui, 543.0, 400.0)?;
    let safe: [u8; 4] = canvas_pixel_at(&ui, 680.0, 400.0)?;
    assert!(before[2] > before[0] + 100);
    ui.click_at(130.0, 400.0).map_err(report)?;
    wait_status(&mut ui, "已取样")?;
    assert_eq!(canvas_pixel_at(&ui, 543.0, 400.0)?, before);
    ui.drag_points(510.0, 400.0, 698.0, 400.0).map_err(report)?;
    wait_status(&mut ui, "已仿制")?;
    ui.step_frames(3).map_err(report)?;
    let after: [u8; 4] = canvas_pixel_at(&ui, 543.0, 400.0)?;
    assert!(after[0] > after[2] + 100, "{after:?}");
    assert_eq!(canvas_pixel_at(&ui, 680.0, 400.0)?, safe);
    assert!(ui.exists(&UiSelector::ByTextContains("取样点".into())));
    click(&mut ui, "撤销")?;
    wait_status(&mut ui, "|     完成")?;
    assert_eq!(canvas_pixel_at(&ui, 543.0, 400.0)?, before);
    click(&mut ui, "重做")?;
    wait_status(&mut ui, "|     完成")?;
    assert_eq!(canvas_pixel_at(&ui, 543.0, 400.0)?, after);
    assert_eq!(canvas_pixel_at(&ui, 680.0, 400.0)?, safe);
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
    for _ in 0..1000 {
        ui.step().map_err(|e: AutomationError| e.to_string())?;
        if ui.exists(&UiSelector::ByTextContains(text.into())) {
            return Ok(());
        }
        sleep(Duration::from_millis(12));
    }
    Err(format!("status missing: {text}"))
}

fn paint_document(ui: &mut UiAutomator<'_>) -> Result<(), String> {
    ui.step_frames(3)
        .map_err(|e: AutomationError| e.to_string())?;
    click(ui, "工具")?;
    click(ui, "画笔")?;
    let original: (u32, u32, Vec<u8>) = canvas_signature(ui)?;
    ui.click_at(500.0, 400.0)
        .map_err(|e: AutomationError| e.to_string())?;
    wait_status(ui, "|     完成")?;
    let painted: (u32, u32, Vec<u8>) = canvas_signature(ui)?;
    assert_ne!(original.2, painted.2, "paint didn't reach image");
    click(ui, "文件")?;
    Ok(())
}

fn canvas_signature(ui: &UiAutomator<'_>) -> Result<(u32, u32, Vec<u8>), String> {
    let (w, _, frame): (u32, u32, Vec<u8>) = ui.capture_rgba_snapshot().ok_or("no frame")?;
    let mut pixels: Vec<u8> = Vec::new();
    for y in 390..411 {
        let at: usize = ((y * w + 490) * 4) as usize;
        pixels.extend_from_slice(&frame[at..at + 84]);
    }
    for (width, height) in [(1440, 960), (320, 240)] {
        if ui.exists(&UiSelector::ByTextContains(format!("{width} × {height}"))) {
            return Ok((width, height, pixels));
        }
    }
    Err("unexpected image dimensions".into())
}

fn canvas_region_signature(ui: &UiAutomator<'_>) -> Result<Vec<u8>, String> {
    let node = ui
        .query(&UiSelector::ByA11yLabel("影像画布".into()))
        .map_err(|e: AutomationError| e.to_string())?;
    let bounds = node.get_layout_constraints().get_physical_bounds();
    let (frame_width, frame_height, frame): (u32, u32, Vec<u8>) =
        ui.capture_rgba_snapshot().ok_or("no frame")?;
    let left: u32 = (bounds.get_x().floor() as u32).min(frame_width.saturating_sub(1));
    let top: u32 = (bounds.get_y().floor() as u32).min(frame_height.saturating_sub(1));
    let right: u32 =
        ((bounds.get_x() + bounds.get_width()).ceil() as u32).clamp(left + 1, frame_width);
    let bottom: u32 =
        ((bounds.get_y() + bounds.get_height()).ceil() as u32).clamp(top + 1, frame_height);
    let mut pixels: Vec<u8> = Vec::new();
    for y in top..bottom {
        let start: usize = ((y * frame_width + left) * 4) as usize;
        let end: usize = ((y * frame_width + right) * 4) as usize;
        pixels.extend_from_slice(&frame[start..end]);
    }
    Ok(pixels)
}

fn canvas_pixel_at(ui: &UiAutomator<'_>, x: f32, y: f32) -> Result<[u8; 4], String> {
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
    let (frame_width, frame_height, frame): (u32, u32, Vec<u8>) =
        ui.capture_rgba_snapshot().ok_or("no frame")?;
    let pixel_x: u32 = (physical_x + (x - logical_x) * physical_width / logical_width)
        .floor()
        .clamp(0.0, (frame_width.saturating_sub(1)) as f32) as u32;
    let pixel_y: u32 = (physical_y + (y - logical_y) * physical_height / logical_height)
        .floor()
        .clamp(0.0, (frame_height.saturating_sub(1)) as f32) as u32;
    let offset: usize = ((pixel_y * frame_width + pixel_x) * 4) as usize;
    let mut pixel: [u8; 4] = [0; 4];
    pixel.copy_from_slice(&frame[offset..offset + 4]);
    Ok(pixel)
}

fn check_prompt(ui: &UiAutomator<'_>, active: Option<&str>) {
    for name in ["放弃并打开", "放弃并新建", "放弃并关闭"] {
        assert_eq!(
            ui.exists(&UiSelector::ByText(name.into())),
            active == Some(name),
            "{name}"
        );
    }
    assert_eq!(
        ui.exists(&UiSelector::ByText("取消".into())),
        active.is_some()
    );
}

fn set_dimension(ui: &mut UiAutomator<'_>, label: &str, value: &str) -> Result<(), String> {
    ui.replace_text(&UiSelector::ByPlaceholder(label.into()), value)
        .map_err(|e: AutomationError| e.to_string())?;
    ui.step_frames(3)
        .map_err(|e: AutomationError| e.to_string())?;
    assert!(ui.exists(&UiSelector::ByInputValue(value.into())));
    Ok(())
}

#[test]
fn dirty_open_requires_confirmation_and_cancel_preserves_canvas() -> Result<(), String> {
    let mut app: App = Darkroom::studio_app(1280, 840, true)?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(&mut app);
    paint_document(&mut ui)?;
    let before: (u32, u32, Vec<u8>) = canvas_signature(&ui)?;
    for _ in 0..2 {
        click(&mut ui, "打开")?;
        check_prompt(&ui, Some("放弃并打开"));
        click(&mut ui, "取消")?;
        check_prompt(&ui, None);
        assert!(canvas_signature(&ui)? == before, "cancel changed the photo");
    }
    Ok(())
}

#[test]
fn switching_replacement_actions_replaces_the_confirmation() -> Result<(), String> {
    let mut app: App = Darkroom::studio_app(1280, 840, true)?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(&mut app);
    paint_document(&mut ui)?;
    let before: (u32, u32, Vec<u8>) = canvas_signature(&ui)?;
    for (action, prompt) in [
        ("打开", "放弃并打开"),
        ("新建画布", "放弃并新建"),
        ("打开", "放弃并打开"),
    ] {
        click(&mut ui, action)?;
        check_prompt(&ui, Some(prompt));
        assert!(canvas_signature(&ui)? == before, "switch changed image");
    }
    click(&mut ui, "取消")?;
    Ok(())
}

#[test]
fn confirmed_new_clears_confirmation_and_replaces_the_canvas() -> Result<(), String> {
    let mut app: App = Darkroom::studio_app(1280, 840, true)?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(&mut app);
    paint_document(&mut ui)?;
    let before: (u32, u32, Vec<u8>) = canvas_signature(&ui)?;
    set_dimension(&mut ui, "宽度", "320")?;
    set_dimension(&mut ui, "高度", "240")?;
    click(&mut ui, "新建画布")?;
    check_prompt(&ui, Some("放弃并新建"));
    click(&mut ui, "放弃并新建")?;
    wait_status(&mut ui, "320 × 240")?;
    check_prompt(&ui, None);
    let after: (u32, u32, Vec<u8>) = canvas_signature(&ui)?;
    assert_eq!((before.0, before.1), (1440, 960));
    assert_eq!((after.0, after.1), (320, 240));
    assert_ne!(after.2, before.2);
    Ok(())
}

#[test]
fn invalid_dimensions_before_or_after_confirmation_never_authorize_open() -> Result<(), String> {
    let mut app: App = Darkroom::studio_app(1280, 840, true)?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(&mut app);
    paint_document(&mut ui)?;
    let before: (u32, u32, Vec<u8>) = canvas_signature(&ui)?;
    set_dimension(&mut ui, "宽度", "0")?;
    click(&mut ui, "新建画布")?;
    wait_status(&mut ui, "宽高需为正整数")?;
    check_prompt(&ui, None);
    set_dimension(&mut ui, "宽度", "320")?;
    click(&mut ui, "新建画布")?;
    check_prompt(&ui, Some("放弃并新建"));
    set_dimension(&mut ui, "高度", "70000")?;
    click(&mut ui, "放弃并新建")?;
    wait_status(&mut ui, "宽高需为正整数")?;
    check_prompt(&ui, None);
    assert!(canvas_signature(&ui)? == before);
    click(&mut ui, "打开")?;
    check_prompt(&ui, Some("放弃并打开"));
    Ok(())
}

#[test]
fn pressing_an_action_on_a_dirty_document_alone_does_not_replace_it() -> Result<(), String> {
    let mut app: App = Darkroom::studio_app(1280, 840, true)?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(&mut app);
    paint_document(&mut ui)?;
    let before: (u32, u32, Vec<u8>) = canvas_signature(&ui)?;
    click(&mut ui, "新建画布")?;
    check_prompt(&ui, Some("放弃并新建"));
    assert!(canvas_signature(&ui)? == before);
    set_dimension(&mut ui, "高度", "240")?;
    click(&mut ui, "放弃并新建")?;
    check_prompt(&ui, None);
    wait_status(&mut ui, "画布尺寸已变更")?;
    assert!(canvas_signature(&ui)? == before);
    Ok(())
}
#[test]
fn ser_range_has_distinct_consent_and_rejects_stale_choices() -> Result<(), String> {
    let mut app: App = Darkroom::studio_app(1280, 840, true)?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(&mut app);
    paint_document(&mut ui)?;
    let before: (u32, u32, Vec<u8>) = canvas_signature(&ui)?;
    click(&mut ui, "天文")?;
    click(&mut ui, "SER 选帧")?;
    set_dimension(&mut ui, "起始帧", "17")?;
    set_dimension(&mut ui, "结束帧", "12")?;
    click(&mut ui, "打开选段")?;
    wait_status(&mut ui, "请填写有效的起止帧")?;
    check_prompt(&ui, None);
    set_dimension(&mut ui, "结束帧", "21")?;
    click(&mut ui, "打开选段")?;
    assert!(ui.exists(&UiSelector::ByText("放弃并选帧".into())));
    click(&mut ui, "打开")?;
    check_prompt(&ui, Some("放弃并打开"));
    assert!(!ui.exists(&UiSelector::ByText("放弃并选帧".into())));
    click(&mut ui, "打开选段")?;
    set_dimension(&mut ui, "结束帧", "22")?;
    click(&mut ui, "放弃并选帧")?;
    wait_status(&mut ui, "选帧设置已变化")?;
    check_prompt(&ui, None);
    click(&mut ui, "打开选段")?;
    click(&mut ui, "取消")?;
    assert!(
        before == canvas_signature(&ui)?,
        "selection replaced the edited photo"
    );
    Ok(())
}
#[test]
fn astronomy_trim_keeps_opaque_photos_clean_and_undo_restores_masked_dimensions()
-> Result<(), String> {
    let mut app: App = Darkroom::studio_app(1280, 840, true)?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(&mut app);
    ui.step_frames(3)
        .map_err(|e: AutomationError| e.to_string())?;
    let initial: (u32, u32, Vec<u8>) = canvas_signature(&ui)?;
    click(&mut ui, "天文")?;
    click(&mut ui, "裁去透明边")?;
    wait_status(&mut ui, "当前层已完整覆盖画布")?;
    assert_eq!(canvas_signature(&ui)?, initial);
    click(&mut ui, "工具")?;
    click(&mut ui, "蒙版")?;
    ui.click_at(500.0, 400.0)
        .map_err(|e: AutomationError| e.to_string())?;
    wait_status(&mut ui, "|     完成")?;
    click(&mut ui, "天文")?;
    ui.step_frames(3)
        .map_err(|e: AutomationError| e.to_string())?;
    let masked: (u32, u32, Vec<u8>) = canvas_signature(&ui)?;
    assert_ne!(initial.2, masked.2);
    click(&mut ui, "裁去透明边")?;
    wait_status(&mut ui, "已裁去透明边")?;
    assert!(!ui.exists(&UiSelector::ByTextContains("1440 × 960".into())));
    click(&mut ui, "撤销")?;
    wait_status(&mut ui, "|     完成")?;
    ui.step_frames(3)
        .map_err(|e: AutomationError| e.to_string())?;
    assert!(
        canvas_signature(&ui)? == masked,
        "undo did not restore the masked preview"
    );
    Ok(())
}
#[test]
fn layer_panel_offers_isolation_and_an_explicit_way_to_show_the_input_frames() -> Result<(), String>
{
    let mut app: App = Darkroom::studio_app(1280, 840, true)?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(&mut app);
    ui.step_frames(3)
        .map_err(|e: AutomationError| e.to_string())?;
    click(&mut ui, "图层")?;
    assert!(!ui.exists(&UiSelector::ByText("仅显其他层".into())));
    click(&mut ui, "复制")?;
    wait_status(&mut ui, "|     完成")?;
    assert!(ui.exists(&UiSelector::ByText("仅显其他层".into())));
    click(&mut ui, "独显当前层")?;
    wait_status(&mut ui, "|     已独显当前层")?;
    assert!(ui.exists(&UiSelector::ByTextContains("○   01".into())));
    click(&mut ui, "仅显其他层")?;
    wait_status(&mut ui, "|     已显示其余图层")?;
    assert!(ui.exists(&UiSelector::ByTextContains("○   02".into())));
    Ok(())
}
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn high_count_session_previews_midtones_without_dirtying_the_source() -> Result<(), String> {
    let raw: Rgba32FImage = Rgba32FImage::from_fn(320, 240, |x: u32, _: u32| {
        let value: f32 = 1024.0 + x as f32;
        Rgba([value, value, value, 1.0])
    });
    let doc: Document = Document::new(raw)?;
    let original: Vec<u8> = doc.encode()?;
    let mut studio: Studio = Darkroom::session_with_document(1280, 840, true, doc.clone())?;
    {
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        ui.step_frames(3)
            .map_err(|e: AutomationError| e.to_string())?;
        let displayed: (u32, u32, Vec<u8>) = canvas_signature(&ui)?;
        assert!(
            displayed
                .2
                .as_chunks::<4>()
                .0
                .iter()
                .all(|p: &[u8; 4]| (90..235).contains(&p[0]))
        );
        click(&mut ui, "关闭拉伸")?;
        wait_status(&mut ui, "|     完成")?;
        assert!(
            canvas_signature(&ui)?
                .2
                .as_chunks::<4>()
                .0
                .iter()
                .all(|p: &[u8; 4]| p[0] == 255)
        );
        click(&mut ui, "屏显拉伸")?;
        wait_status(&mut ui, "屏显拉伸仅供预览")?;
        ui.step_frames(3)
            .map_err(|e: AutomationError| e.to_string())?;
        assert!(canvas_signature(&ui)? == displayed);
    }
    assert!(!studio.has_unsaved_changes());
    assert_eq!(doc.encode()?, original);
    Ok(())
}
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn disabled_count_stretch_survives_layer_operations_and_resets_on_replacement() -> Result<(), String>
{
    let raw: Rgba32FImage = Rgba32FImage::from_fn(320, 240, |_: u32, y: u32| {
        Rgba([2048.0 + y as f32, 4096.0 + y as f32, 3072.0 + y as f32, 1.0])
    });
    let mut studio: Studio = Darkroom::session_with_document(1280, 840, true, Document::new(raw)?)?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
    ui.step_frames(3)
        .map_err(|e: AutomationError| e.to_string())?;
    click(&mut ui, "关闭拉伸")?;
    wait_status(&mut ui, "|     完成")?;
    click(&mut ui, "图层")?;
    click(&mut ui, "复制")?;
    wait_status(&mut ui, "|     完成")?;
    assert!(ui.exists(&UiSelector::ByTextContains("2 层".into())));
    assert!(ui.exists(&UiSelector::ByText("屏显拉伸".into())));
    assert!(
        canvas_signature(&ui)?
            .2
            .as_chunks::<4>()
            .0
            .iter()
            .all(|p: &[u8; 4]| p[0] == 255)
    );
    click(&mut ui, "撤销")?;
    wait_status(&mut ui, "|     完成")?;
    assert!(ui.exists(&UiSelector::ByText("屏显拉伸".into())));
    click(&mut ui, "文件")?;
    click(&mut ui, "新建画布")?;
    click(&mut ui, "放弃并新建")?;
    wait_status(&mut ui, "|     完成")?;
    assert!(ui.exists(&UiSelector::ByText("屏显拉伸".into())));
    click(&mut ui, "工具")?;
    click(&mut ui, "画笔")?;
    ui.click_at(500.0, 400.0)
        .map_err(|e: AutomationError| e.to_string())?;
    wait_status(&mut ui, "|     完成")?;
    let red_swatch: UiSelector = UiSelector::ByA11yLabel("#EF4444".into());
    ui.scroll_to_node(&red_swatch)
        .map_err(|e: AutomationError| e.to_string())?;
    ui.click(&red_swatch)
        .map_err(|e: AutomationError| e.to_string())?;
    ui.step_frames(3)
        .map_err(|e: AutomationError| e.to_string())?;
    assert!(ui.exists(&UiSelector::ByText("#EF4444".into())));
    ui.click_at(660.0, 400.0)
        .map_err(|e: AutomationError| e.to_string())?;
    wait_status(&mut ui, "|     完成")?;
    click(&mut ui, "调色")?;
    maximum_exposure(&mut ui)?;
    click(&mut ui, "应用")?;
    wait_status(&mut ui, "|     完成")?;
    ui.step_frames(3)
        .map_err(|e: AutomationError| e.to_string())?;
    let orange: [u8; 4] = canvas_pixel_at(&ui, 500.0, 400.0)?;
    let red: [u8; 4] = canvas_pixel_at(&ui, 660.0, 400.0)?;
    assert!(
        orange[..3].iter().all(|channel: &u8| *channel > 200),
        "detected warm stroke was clipped: {orange:?}"
    );
    assert!(
        red[..3].iter().all(|channel: &u8| *channel < 50),
        "detected cool stroke was clipped: {red:?}"
    );
    assert_ne!(orange, red, "replacement did not restore detection");
    assert!(ui.exists(&UiSelector::ByText("关闭拉伸".into())));
    Ok(())
}
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn luminosity_panel_builds_editable_masks_from_linear_counts() -> Result<(), String> {
    let image: Rgba32FImage = Rgba32FImage::from_fn(320, 240, |x: u32, _: u32| {
        let y: f32 = 4096.0 + x as f32;
        Rgba([y, y, y, 1.0])
    });
    let mut studio: Studio =
        Darkroom::session_with_document(1280, 840, true, Document::new(image)?)?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
    ui.step_frames(3)
        .map_err(|e: AutomationError| e.to_string())?;
    click(&mut ui, "工具")?;
    let clear: Vec<u8> = canvas_signature(&ui)?.2;
    click(&mut ui, "亮度选区")?;
    click(&mut ui, "高光")?;
    click(&mut ui, "建立选区")?;
    wait_status(&mut ui, "已建立亮度选区")?;
    ui.step_frames(3)
        .map_err(|e: AutomationError| e.to_string())?;
    let bright: Vec<u8> = canvas_signature(&ui)?.2;
    assert!(bright[0] < clear[0]);
    click(&mut ui, "中间调")?;
    click(&mut ui, "与选区相交")?;
    wait_status(&mut ui, "已取亮度交集")?;
    click(&mut ui, "撤销")?;
    wait_status(&mut ui, "|     完成")?;
    ui.step_frames(3)
        .map_err(|e: AutomationError| e.to_string())?;
    assert_eq!(canvas_signature(&ui)?.2, bright);
    click(&mut ui, "图层")?;
    click(&mut ui, "显示选区")?;
    wait_status(&mut ui, "已用选区显示图层")?;
    assert!(ui.exists(&UiSelector::ByText("停用蒙版".into())));
    assert!(!ui.exists(&UiSelector::ByText("显示选区".into())));
    click(&mut ui, "停用蒙版")?;
    wait_status(&mut ui, "|     完成")?;
    ui.step_frames(3)
        .map_err(|e: AutomationError| e.to_string())?;
    assert_eq!(canvas_signature(&ui)?.2, clear);
    click(&mut ui, "蒙版转选区")?;
    wait_status(&mut ui, "已载入图层蒙版")?;
    ui.step_frames(3)
        .map_err(|e: AutomationError| e.to_string())?;
    assert!(ui.exists(&UiSelector::ByText("启用蒙版".into())));
    assert_eq!(canvas_signature(&ui)?.2, bright);
    Ok(())
}
#[test]
fn luminosity_panel_portrait_presets_and_rejected_intersection_are_clean() -> Result<(), String> {
    let mut studio: Studio = Darkroom::session(390, 844, true)?;
    {
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        ui.step_frames(3)
            .map_err(|e: AutomationError| e.to_string())?;
        for text in ["工具", "亮度选区", "阴影", "中间调", "高光", "与选区相交"] {
            click(&mut ui, text)?;
        }
        wait_status(&mut ui, "请先建立选区再取交集")?;
        click(&mut ui, "返回工具")?;
        assert!(ui.exists(&UiSelector::ByText("矩选".into())));
        click(&mut ui, "亮度选区")?;
        click(&mut ui, "图层")?;
        assert!(ui.exists(&UiSelector::ByText("添加白蒙版".into())));
        click(&mut ui, "工具")?;
        assert!(ui.exists(&UiSelector::ByText("亮度选区".into())));
    }
    assert!(!studio.has_unsaved_changes());
    Ok(())
}
#[cfg(not(target_arch = "wasm32"))]
fn maximum_exposure(ui: &mut UiAutomator<'_>) -> Result<(), String> {
    let (slider_x, slider_y, slider_width, slider_height): (f32, f32, f32, f32) = (
        ui.query(&UiSelector::ByRole("slider".into()))
            .map_err(|e: AutomationError| e.to_string())?
            .get_screen_bounds()
            .get_x(),
        ui.query(&UiSelector::ByRole("slider".into()))
            .map_err(|e: AutomationError| e.to_string())?
            .get_screen_bounds()
            .get_y(),
        ui.query(&UiSelector::ByRole("slider".into()))
            .map_err(|e: AutomationError| e.to_string())?
            .get_screen_bounds()
            .get_width(),
        ui.query(&UiSelector::ByRole("slider".into()))
            .map_err(|e: AutomationError| e.to_string())?
            .get_screen_bounds()
            .get_height(),
    );
    ui.click_at(
        slider_x + slider_width - 1.0,
        slider_y + slider_height * 0.5,
    )
    .map_err(|e: AutomationError| e.to_string())?;
    ui.step_frames(3)
        .map_err(|e: AutomationError| e.to_string())?;
    assert!(ui.exists(&UiSelector::ByText("+5.00".into())));
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn grade_reduced_draft_applies_exposure_before_curves_and_matches_commit() -> Result<(), String> {
    let mut doc: Document = Document::new(Rgba32FImage::from_pixel(
        1600,
        800,
        Rgba([0.03125, 0.03125, 0.03125, 1.0]),
    ))?;
    doc.edit(Edit::Add(
        "curved".into(),
        Rgba32FImage::from_pixel(1600, 800, Rgba([0.0078125, 0.0078125, 0.0078125, 1.0])),
    ))?;
    let mut curves: [[f32; 5]; 4] = [[0.0, 0.25, 0.5, 0.75, 1.0]; 4];
    curves[0] = [0.0, 0.5, 0.5, 0.8, 1.0];
    doc.edit(Edit::Curves(curves))?;
    doc.edit(Edit::Opacity(0.5))?;
    doc.edit(Edit::Rect(0, 0, 800, 800))?;
    let mut studio: Studio = Darkroom::session_with_document(1280, 840, true, doc)?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
    ui.step_frames(3)
        .map_err(|e: AutomationError| e.to_string())?;
    let left: [u8; 4] = canvas_pixel_at(&ui, 265.0, 400.0)?;
    let right: [u8; 4] = canvas_pixel_at(&ui, 650.0, 400.0)?;
    maximum_exposure(&mut ui)?;
    click(&mut ui, "试调")?;
    wait_status(&mut ui, "按「应用」写入当前层")?;
    ui.step_frames(3)
        .map_err(|e: AutomationError| e.to_string())?;
    let draft: [u8; 4] = canvas_pixel_at(&ui, 265.0, 400.0)?;
    assert!(draft[0] > left[0]);
    assert_eq!(canvas_pixel_at(&ui, 650.0, 400.0)?, right);
    click(&mut ui, "应用")?;
    wait_status(&mut ui, "|     完成")?;
    ui.step_frames(3)
        .map_err(|e: AutomationError| e.to_string())?;
    assert_eq!(draft, canvas_pixel_at(&ui, 265.0, 400.0)?);
    assert_eq!(canvas_pixel_at(&ui, 650.0, 400.0)?, right);
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn grade_draft_uses_selection_and_layer_composite_instead_of_raw_top_layer() -> Result<(), String> {
    let mut doc: Document = Document::new(Rgba32FImage::from_pixel(
        320,
        240,
        Rgba([0.15, 0.12, 0.03, 1.0]),
    ))?;
    doc.edit(Edit::Add(
        "top".into(),
        Rgba32FImage::from_pixel(320, 240, Rgba([0.1, 0.8, 0.5, 1.0])),
    ))?;
    doc.edit(Edit::Opacity(0.5))?;
    doc.edit(Edit::Rect(0, 0, 64, 240))?;
    let mut studio: Studio = Darkroom::session_with_document(1280, 840, true, doc)?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
    ui.step_frames(3)
        .map_err(|e: AutomationError| e.to_string())?;
    let original: Vec<u8> = canvas_signature(&ui)?.2;
    click(&mut ui, "试调")?;
    wait_status(&mut ui, "按「应用」写入当前层")?;
    ui.step_frames(3)
        .map_err(|e: AutomationError| e.to_string())?;
    let draft: Vec<u8> = canvas_signature(&ui)?.2;
    assert_eq!(&draft[..4], &original[..4]);
    click(&mut ui, "应用")?;
    wait_status(&mut ui, "|     完成")?;
    ui.step_frames(3)
        .map_err(|e: AutomationError| e.to_string())?;
    assert_eq!(canvas_signature(&ui)?.2, draft);
    Ok(())
}
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn grade_selected_alpha_keeps_registration_coverage_in_cli_exports() -> Result<(), String> {
    let folder: TempDir = tempdir().map_err(|e: Error| e.to_string())?;
    let from: String = folder
        .path()
        .join("from.darkroom")
        .to_string_lossy()
        .into_owned();
    let to: String = folder
        .path()
        .join("to.darkroom")
        .to_string_lossy()
        .into_owned();
    let img: Rgba32FImage = Rgba32FImage::from_fn(4, 2, |x: u32, _: u32| {
        Rgba([0.125, 0.125, 0.125, x as f32 * 0.25])
    });
    let mut doc: Document = Document::new(img)?;
    doc.edit(Edit::Rect(0, 0, 3, 2))?;
    fs::write(&from, doc.encode()?).map_err(|e: Error| e.to_string())?;
    Darkroom::batch(&["develop".into(), to.clone(), from, "exposure=1".into()])?;
    let out: Document = Document::decode(&fs::read(to).map_err(|e: Error| e.to_string())?)?;
    assert_eq!(out.selection(), doc.selection());
    for x in 0..4 {
        let before: [f32; 4] = doc.active_image().get_pixel(x, 0).0;
        let after: [f32; 4] = out.active_image().get_pixel(x, 0).0;
        assert_eq!(after[3], before[3]);
        if x == 0 || x == 3 {
            assert_eq!(before, after);
        } else {
            assert!((after[0] - 0.25).abs() < 1e-6);
        }
    }
    Ok(())
}
#[cfg(not(target_arch = "wasm32"))]
fn stellar_scene() -> Rgba32FImage {
    Rgba32FImage::from_fn(128, 96, |x: u32, y: u32| {
        let mut value: f32 = 512.0;
        for (cx, cy) in [(26.0, 31.0), (91.0, 69.0)] {
            let r2: f32 = (x as f32 - cx).powi(2) + (y as f32 - cy).powi(2);
            value += 4096.0 * (-r2 / 3.125).exp();
        }
        if (x, y) == (68, 54) {
            value = 65535.0;
        }
        let alpha: f32 = if x == 0 {
            0.0
        } else if x == 1 {
            0.25
        } else {
            1.0
        };
        Rgba([value, value, value, alpha])
    })
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn stellar_panel_selects_sources_then_protects_them_without_destructive_edits() -> Result<(), String>
{
    let mut studio: Studio =
        Darkroom::session_with_document(1280, 840, true, Document::new(stellar_scene())?)?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
    ui.step_frames(3)
        .map_err(|e: AutomationError| e.to_string())?;
    click(&mut ui, "天文")?;
    click(&mut ui, "星点选区")?;
    click(&mut ui, "选中星点")?;
    wait_status(&mut ui, "已选星点 · 2")?;
    click(&mut ui, "保护星点")?;
    wait_status(&mut ui, "已选背景 · 2")?;
    click(&mut ui, "图层")?;
    click(&mut ui, "显示选区")?;
    wait_status(&mut ui, "已用选区显示图层")?;
    assert!(ui.exists(&UiSelector::ByText("停用蒙版".into())));
    click(&mut ui, "撤销")?;
    wait_status(&mut ui, "|     完成")?;
    assert!(ui.exists(&UiSelector::ByText("显示选区".into())));
    assert!(studio.has_unsaved_changes());
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn stellar_panel_in_portrait_rejects_missing_selection_and_empty_sky_cleanly() -> Result<(), String>
{
    let sky: Rgba32FImage = Rgba32FImage::from_pixel(96, 96, Rgba([640.0, 640.0, 640.0, 1.0]));
    let mut studio: Studio = Darkroom::session_with_document(390, 844, true, Document::new(sky)?)?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
    ui.step_frames(3)
        .map_err(|e: AutomationError| e.to_string())?;
    for text in ["天文", "星点选区", "从选区减星"] {
        click(&mut ui, text)?;
    }
    wait_status(&mut ui, "请先建立选区")?;
    click(&mut ui, "保护星点")?;
    wait_status(&mut ui, "未检测到星点")?;
    click(&mut ui, "返回天文")?;
    assert!(ui.exists(&UiSelector::ByText("SER 选帧".into())));
    assert!(!studio.has_unsaved_changes());
    Ok(())
}
#[cfg(not(target_arch = "wasm32"))]
fn stellar_path(folder: &TempDir, name: &str) -> String {
    folder.path().join(name).to_string_lossy().into_owned()
}

#[cfg(not(target_arch = "wasm32"))]
fn stellar_run(folder: &TempDir, base: &str, mode: &str) -> Result<Document, String> {
    let target: String = stellar_path(folder, &format!("{mode}.darkroom"));
    let report: String = Darkroom::batch(&[
        "stars".into(),
        target.clone(),
        base.into(),
        "5".into(),
        "3".into(),
        "2".into(),
        mode.into(),
    ])?;
    assert!(report.contains("stars 2"), "{report}");
    Document::decode(&fs::read(target).map_err(|e: Error| e.to_string())?)
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn stellar_cli_subtracts_soft_coverage_and_protects_counts() -> Result<(), String> {
    let folder: TempDir = tempdir().map_err(|e: Error| e.to_string())?;
    let base: String = stellar_path(&folder, "raw.darkroom");
    let mut source: Document = Document::new(stellar_scene())?;
    source.edit(Edit::Rect(0, 0, 64, 96))?;
    let input: Vec<u8> = source.encode()?;
    fs::write(&base, &input).map_err(|e: Error| e.to_string())?;
    let positive: Document = stellar_run(&folder, &base, "select")?;
    let negative: Document = stellar_run(&folder, &base, "protect")?;
    let both: Document = stellar_run(&folder, &base, "intersect")?;
    let minus: Document = stellar_run(&folder, &base, "exclude")?;
    let revealed: Document = stellar_run(&folder, &base, "reveal")?;
    let stars: &[f32] = positive.selection().ok_or("missing stellar coverage")?;
    let sky: &[f32] = negative.selection().ok_or("missing sky coverage")?;
    let inside: &[f32] = both.selection().ok_or("missing intersection")?;
    let outside: &[f32] = minus.selection().ok_or("missing subtraction")?;
    assert_eq!(stars.len(), 128 * 96);
    assert_eq!(stars[31 * 128 + 26], 1.0);
    assert_eq!(stars[69 * 128 + 91], 1.0);
    assert!((stars[31 * 128 + 30] - 0.5).abs() < 0.001);
    assert_eq!(stars[54 * 128 + 68], 0.0);
    assert_eq!(sky[0], 0.0);
    assert_eq!(sky[1], 1.0);
    assert!(revealed.selection().is_none());
    assert_eq!(revealed.layers()[0].mask(), Some(stars));
    for i in 0..stars.len() {
        assert_eq!(sky[i], if i % 128 == 0 { 0.0 } else { 1.0 - stars[i] });
        assert_eq!(inside[i], if i % 128 < 64 { stars[i] } else { 0.0 });
        assert_eq!(outside[i], if i % 128 < 64 { sky[i] } else { 0.0 });
    }
    for doc in [&positive, &negative, &both, &minus, &revealed] {
        assert_eq!(doc.active_image(), source.active_image());
    }
    let changed: String = stellar_path(&folder, "changed.darkroom");
    Darkroom::batch(&[
        "develop".into(),
        changed.clone(),
        stellar_path(&folder, "protect.darkroom"),
        "exposure=1".into(),
    ])?;
    let bright: Document = Document::decode(&fs::read(changed).map_err(|e: Error| e.to_string())?)?;
    assert_eq!(
        bright.active_image().get_pixel(26, 31),
        source.active_image().get_pixel(26, 31)
    );
    assert_eq!(
        bright.active_image().get_pixel(1, 10).0,
        [1024.0, 1024.0, 1024.0, 0.25]
    );
    assert_eq!(fs::read(base).map_err(|e: Error| e.to_string())?, input);
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn stellar_cli_rejects_empty_detections_bad_ranges_and_unsafe_output() -> Result<(), String> {
    let root: TempDir = tempdir().map_err(|e: Error| e.to_string())?;
    let target: String = root
        .path()
        .join("mask.darkroom")
        .to_string_lossy()
        .into_owned();
    let base: String = root
        .path()
        .join("raw.darkroom")
        .to_string_lossy()
        .into_owned();
    let input: Vec<u8> = Document::new(stellar_scene())?.encode()?;
    fs::write(&base, &input).map_err(|e: Error| e.to_string())?;
    let request: [String; 7] = [
        "stars".into(),
        target.clone(),
        base.clone(),
        "5".into(),
        "3".into(),
        "2".into(),
        "select".into(),
    ];
    for (index, bad) in [
        (3, "NaN"),
        (3, "1"),
        (3, "12.1"),
        (4, "0"),
        (4, "13"),
        (5, "-1"),
        (5, "inf"),
        (6, "intersect"),
        (6, "exclude"),
        (6, "other"),
    ] {
        let mut items: [String; 7] = request.clone();
        items[index] = bad.into();
        assert!(Darkroom::batch(&items).is_err());
    }
    assert!(Darkroom::batch(&request[..6]).is_err());
    let mut overwrite: [String; 7] = request.clone();
    overwrite[1] = base.clone();
    assert!(Darkroom::batch(&overwrite).is_err());
    assert_eq!(fs::read(&base).map_err(|e: Error| e.to_string())?, input);
    overwrite[1] = root.path().join("flat.png").to_string_lossy().into_owned();
    assert!(Darkroom::batch(&overwrite).is_err());
    let flat: Document =
        Document::new(Rgba32FImage::from_pixel(64, 64, Rgba([0.0, 0.0, 0.0, 1.0])))?;
    fs::write(&base, flat.encode()?).map_err(|e: Error| e.to_string())?;
    assert!(
        Darkroom::batch(&request).is_err_and(|message: String| message.contains("未检测到星点"))
    );
    assert!(!root.path().join("mask.darkroom").exists());
    assert!(!root.path().join("flat.png").exists());
    Ok(())
}
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn wavelet_luma_cli_preserves_fractional_coverage_chroma_and_selection() -> Result<(), String> {
    let folder: TempDir = tempdir().map_err(|e: Error| e.to_string())?;
    let base: String = stellar_path(&folder, "input.darkroom");
    let target: String = stellar_path(&folder, "output.darkroom");
    let image: Rgba32FImage = Rgba32FImage::from_fn(9, 3, |x: u32, _: u32| {
        let y: f32 = if x == 4 { 8.0 } else { 4.0 };
        Rgba([y + 2.0, y, y - 1.0, if x == 0 { 0.0 } else { 0.5 }])
    });
    let mut doc: Document = Document::new(image)?;
    let mut weights: Vec<f32> = vec![0.0; 27];
    weights[13] = 0.5;
    doc.edit(Edit::Coverage(weights, false))?;
    let bytes: Vec<u8> = doc.encode()?;
    fs::write(&base, &bytes).map_err(|e: Error| e.to_string())?;
    let args: [String; 6] = [
        "wavelet-luma".into(),
        target.clone(),
        base.clone(),
        "1,0,0,0,0,0".into(),
        "0,0,0,0,0,0".into(),
        "0".into(),
    ];
    let report: String = Darkroom::batch(&args)?;
    assert!(report.contains("wavelet-luma"));
    let data: Vec<u8> = fs::read(&target).map_err(|e: Error| e.to_string())?;
    let edited: Document = Document::decode(&data)?;
    assert_eq!(edited.selection(), doc.selection());
    for (i, (a, b)) in doc
        .active_image()
        .pixels()
        .zip(edited.active_image().pixels())
        .enumerate()
    {
        assert_eq!(a[3].to_bits(), b[3].to_bits());
        if i == 13 {
            for channel in 0..3 {
                assert!((b[channel] - a[channel] - 1.25).abs() < 2e-5);
            }
        } else {
            assert_eq!(a, b);
        }
    }
    assert!(Darkroom::batch(&args).is_err());
    assert_eq!(fs::read(&target).map_err(|e: Error| e.to_string())?, data);
    assert_eq!(fs::read(&base).map_err(|e: Error| e.to_string())?, bytes);
    Ok(())
}
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn wavelet_luma_preview_respects_layers_and_undo_and_does_not_persist_after_exit()
-> Result<(), String> {
    let frame: Rgba32FImage = Rgba32FImage::from_fn(320, 240, |x: u32, y: u32| {
        let v: f32 = if (x + y / 3) % 9 < 4 { 0.23 } else { 0.56 };
        Rgba([v, v + 0.1, v - 0.05, 0.8])
    });
    let mut doc: Document = Document::new(Rgba32FImage::from_pixel(
        320,
        240,
        Rgba([0.08, 0.05, 0.15, 1.0]),
    ))?;
    doc.edit(Edit::Add("surface".into(), frame))?;
    doc.edit(Edit::Opacity(0.6))?;
    doc.edit(Edit::Coverage(vec![0.7; 320 * 240], false))?;
    doc.edit(Edit::RevealSelection)?;
    doc.edit(Edit::Coverage(vec![0.75; 320 * 240], false))?;
    let mut studio: Studio = Darkroom::session_with_document(1280, 840, true, doc)?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
    let report = |e: AutomationError| e.to_string();
    ui.step_frames(3).map_err(report)?;
    click(&mut ui, "细节")?;
    let original: Vec<u8> = canvas_signature(&ui)?.2;
    for text in [
        "仅亮度",
        "RGB 分通道",
        "抑制光晕",
        "逐层增益",
        "逐层降噪",
        "月面预设",
        "取消试调",
    ] {
        assert!(
            ui.exists(&UiSelector::ByText(text.into())),
            "missing {text}"
        );
    }
    click(&mut ui, "行星预设")?;
    click(&mut ui, "逐层降噪")?;
    assert!(ui.exists(&UiSelector::ByText("第六层 σ".into())));
    click(&mut ui, "小波试调")?;
    wait_status(&mut ui, "小波预览")?;
    ui.step_frames(3).map_err(report)?;
    let draft: Vec<u8> = canvas_signature(&ui)?.2;
    assert_ne!(original, draft);
    click(&mut ui, "月面预设")?;
    assert_eq!(canvas_signature(&ui)?.2, original);
    click(&mut ui, "行星预设")?;
    click(&mut ui, "小波试调")?;
    wait_status(&mut ui, "小波预览")?;
    click(&mut ui, "调色")?;
    assert_eq!(canvas_signature(&ui)?.2, original);
    click(&mut ui, "细节")?;
    click(&mut ui, "小波锐化")?;
    wait_status(&mut ui, "已应用小波")?;
    ui.step_frames(3).map_err(report)?;
    assert_eq!(canvas_signature(&ui)?.2, draft);
    click(&mut ui, "撤销")?;
    wait_status(&mut ui, "|     完成")?;
    ui.step_frames(3).map_err(report)?;
    assert_eq!(canvas_signature(&ui)?.2, original);
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
fn set_wave_slider(ui: &mut UiAutomator<'_>, index: usize, fraction: f32) -> Result<(), String> {
    let selector: UiSelector = UiSelector::ByRole("slider".into()).nth(index);
    ui.scroll_to_node(&selector)
        .map_err(|e: AutomationError| e.to_string())?;
    let bounds = ui
        .query(&selector)
        .map_err(|e: AutomationError| e.to_string())?
        .get_screen_bounds();
    ui.click_at(
        bounds.get_x() + 9.0 + (bounds.get_width() - 18.0) * fraction,
        bounds.get_y() + bounds.get_height() * 0.5,
    )
    .map_err(|e: AutomationError| e.to_string())?;
    ui.step_frames(3)
        .map_err(|e: AutomationError| e.to_string())?;
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
fn wavelet_slider_change_invalidates_draft_and_stale_result(
    noise: bool,
    slider_index: usize,
    first_fraction: f32,
    first_value: &str,
    second_fraction: f32,
    second_value: &str,
) -> Result<(), String> {
    let image: Rgba32FImage = Rgba32FImage::from_fn(1600, 900, |x: u32, y: u32| {
        let value: f32 = 0.22 + 0.17 * ((x / 13 + y / 9) % 4) as f32;
        Rgba([value, value * 0.8, value * 0.6, 1.0])
    });
    let mut studio: Studio =
        Darkroom::session_with_document(1280, 840, true, Document::new(image)?)?;
    {
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        ui.step_frames(3)
            .map_err(|e: AutomationError| e.to_string())?;
        let original: Vec<u8> = canvas_region_signature(&ui)?;
        click(&mut ui, "细节")?;
        click(&mut ui, "行星预设")?;
        if noise {
            click(&mut ui, "逐层降噪")?;
        }
        click(&mut ui, "小波试调")?;
        wait_status(&mut ui, "小波预览 · 缩略图估算")?;
        ui.step_frames(3)
            .map_err(|e: AutomationError| e.to_string())?;
        assert_ne!(canvas_region_signature(&ui)?, original);

        set_wave_slider(&mut ui, slider_index, first_fraction)?;
        assert!(ui.exists(&UiSelector::ByText(first_value.into())));
        assert_eq!(canvas_region_signature(&ui)?, original);
        assert!(!ui.exists(&UiSelector::ByTextContains("小波预览".into())));

        ui.click(&UiSelector::ByText("小波试调".into()))
            .map_err(|e: AutomationError| e.to_string())?;
        assert!(ui.exists(&UiSelector::ByTextContains("处理中".into())));
        set_wave_slider(&mut ui, slider_index, second_fraction)?;
        assert!(ui.exists(&UiSelector::ByText(second_value.into())));
        for _ in 0..250 {
            ui.step().map_err(|e: AutomationError| e.to_string())?;
            if !ui.exists(&UiSelector::ByTextContains("处理中".into())) {
                break;
            }
            sleep(Duration::from_millis(12));
        }
        ui.step_frames(3)
            .map_err(|e: AutomationError| e.to_string())?;
        assert!(!ui.exists(&UiSelector::ByTextContains("处理中".into())));
        assert!(!ui.exists(&UiSelector::ByTextContains("小波预览".into())));
        assert_eq!(canvas_region_signature(&ui)?, original);
    }
    assert!(!studio.has_unsaved_changes());
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn wavelet_luma_gain_slider_clears_draft_and_rejects_stale_worker() -> Result<(), String> {
    wavelet_slider_change_invalidates_draft_and_stale_result(false, 1, 1.0, "+5.00", 0.0, "-1.00")
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn wavelet_luma_noise_slider_clears_draft_and_rejects_stale_worker() -> Result<(), String> {
    wavelet_slider_change_invalidates_draft_and_stale_result(true, 1, 1.0, "+5.00", 0.0, "+0.00")
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn wavelet_luma_guard_slider_clears_draft_and_rejects_stale_worker() -> Result<(), String> {
    wavelet_slider_change_invalidates_draft_and_stale_result(false, 0, 0.0, "+0.00", 1.0, "+1.00")
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn wavelet_luma_large_proxy_preview_is_temporary_and_commit_matches_full_resolution()
-> Result<(), String> {
    let folder: TempDir = tempdir().map_err(|e: Error| e.to_string())?;
    let source: String = stellar_path(&folder, "large-source.darkroom");
    let expected_path: String = stellar_path(&folder, "large-expected.darkroom");
    let image: Rgba32FImage = Rgba32FImage::from_fn(1600, 900, |x: u32, y: u32| {
        let ridge: f32 = if (x / 7 + y / 11) % 5 < 2 {
            0.16
        } else {
            -0.11
        };
        let spot: f32 =
            0.42 * (-((x as f32 - 1120.0).powi(2) + (y as f32 - 530.0).powi(2)) / 1800.0).exp();
        let value: f32 = (0.34 + ridge + spot).clamp(0.0, 1.0);
        Rgba([value, value * 0.82 + 0.03, value * 0.61 + 0.02, 0.9])
    });
    let doc: Document = Document::new(image)?;
    let source_bytes: Vec<u8> = doc.encode()?;
    fs::write(&source, &source_bytes).map_err(|e: Error| e.to_string())?;
    let request: [String; 6] = [
        "wavelet-luma".into(),
        expected_path.clone(),
        source.clone(),
        "0.45,0.65,0.48,0.22,0.10,0".into(),
        "0.45,0.20,0.08,0,0,0".into(),
        "0.8".into(),
    ];
    Darkroom::batch(&request)?;
    let expected_bytes: Vec<u8> = fs::read(&expected_path).map_err(|e: Error| e.to_string())?;
    let expected: Document = Document::decode(&expected_bytes)?;
    assert_eq!(expected.active_image().dimensions(), (1600, 900));

    let mut studio: Studio = Darkroom::session_with_document(1280, 840, true, doc)?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
    ui.step_frames(3)
        .map_err(|e: AutomationError| e.to_string())?;
    let original: Vec<u8> = canvas_region_signature(&ui)?;
    let draft: Vec<u8> = {
        click(&mut ui, "细节")?;
        click(&mut ui, "行星预设")?;
        click(&mut ui, "小波试调")?;
        wait_status(&mut ui, "小波预览 · 缩略图估算")?;
        ui.step_frames(3)
            .map_err(|e: AutomationError| e.to_string())?;
        canvas_region_signature(&ui)?
    };
    assert_ne!(draft, original);
    assert!(studio.has_unsaved_changes());

    {
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        click(&mut ui, "取消试调")?;
        assert_eq!(canvas_region_signature(&ui)?, original);
    }
    assert!(!studio.has_unsaved_changes());
    assert_eq!(
        fs::read(&source).map_err(|e: Error| e.to_string())?,
        source_bytes
    );

    {
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        click(&mut ui, "小波试调")?;
        wait_status(&mut ui, "小波预览 · 缩略图估算")?;
        click(&mut ui, "小波锐化")?;
        wait_status(&mut ui, "已应用小波")?;
        ui.step_frames(3)
            .map_err(|e: AutomationError| e.to_string())?;
        assert!(ui.exists(&UiSelector::ByTextContains("1600 × 900".into())));
        let mut expected_studio: Studio =
            Darkroom::session_with_document(1280, 840, true, expected)?;
        let mut expected_ui: UiAutomator<'_> = UiAutomator::new(expected_studio.get_mut_app());
        expected_ui
            .step_frames(3)
            .map_err(|e: AutomationError| e.to_string())?;
        assert_eq!(
            canvas_region_signature(&ui)?,
            canvas_region_signature(&expected_ui)?
        );

        click(&mut ui, "撤销")?;
        wait_status(&mut ui, "|     完成")?;
        ui.step_frames(3)
            .map_err(|e: AutomationError| e.to_string())?;
        assert_eq!(canvas_region_signature(&ui)?, original);
    }
    assert_eq!(
        fs::read(&source).map_err(|e: Error| e.to_string())?,
        source_bytes
    );
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn wavelet_luma_portrait_can_cancel_and_switch_to_classic_rgb_without_editing() -> Result<(), String>
{
    let mut studio: Studio =
        Darkroom::session_with_document(390, 844, true, Document::new(stellar_scene())?)?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
    ui.step_frames(3)
        .map_err(|e: AutomationError| e.to_string())?;
    click(&mut ui, "细节")?;
    click(&mut ui, "月面预设")?;
    click(&mut ui, "小波试调")?;
    wait_status(&mut ui, "小波预览")?;
    click(&mut ui, "取消试调")?;
    click(&mut ui, "RGB 分通道")?;
    assert!(ui.exists(&UiSelector::ByText("噪声阈值".into())));
    assert!(!ui.exists(&UiSelector::ByText("逐层降噪".into())));
    click(&mut ui, "小波试调")?;
    wait_status(&mut ui, "小波预览")?;
    click(&mut ui, "仅亮度")?;
    assert!(!studio.has_unsaved_changes());
    Ok(())
}
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn wavelet_luma_rejects_invalid_bands_and_allows_exact_neutral_settings() -> Result<(), String> {
    let root: TempDir = tempdir().map_err(|e: Error| e.to_string())?;
    let from: String = stellar_path(&root, "raw.darkroom");
    let out: String = stellar_path(&root, "test.darkroom");
    let bytes: Vec<u8> = Document::new(stellar_scene())?.encode()?;
    fs::write(&from, &bytes).map_err(|e: Error| e.to_string())?;
    let request: [String; 6] = [
        "wavelet-luma".into(),
        out.clone(),
        from.clone(),
        "0,0,0,0,0,0".into(),
        "0,0,0,0,0,0".into(),
        "1".into(),
    ];
    for (index, value) in [
        (3, "1,1,1,1,1"),
        (3, "1,1,1,1,1,1,1"),
        (3, "-1.01,0,0,0,0,0"),
        (3, "0,0,0,0,0,5.01"),
        (4, "1,,0,1,2,3"),
        (4, "NaN,0,0,0,0,0"),
        (4, "0,0,-0.1,0,0,0"),
        (4, "0,0,5.1,0,0,0"),
        (5, "inf"),
        (5, "-0.01"),
        (5, "1.01"),
    ] {
        let mut bad: [String; 6] = request.clone();
        bad[index] = value.into();
        assert!(Darkroom::batch(&bad).is_err(), "{bad:?}");
        assert!(!root.path().join("test.darkroom").exists());
    }
    assert!(Darkroom::batch(&request[..5]).is_err());
    let mut extra: Vec<String> = request.to_vec();
    extra.push("0".into());
    assert!(Darkroom::batch(&extra).is_err());
    Darkroom::batch(&request)?;
    assert_eq!(fs::read(out).map_err(|e: Error| e.to_string())?, bytes);
    Ok(())
}
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn wavelet_luma_neutral_commit_is_clean_and_preview_is_not_cached_after_undo() -> Result<(), String>
{
    let mut studio: Studio =
        Darkroom::session_with_document(1280, 840, true, Document::new(stellar_scene())?)?;
    {
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        ui.step_frames(3)
            .map_err(|e: AutomationError| e.to_string())?;
        click(&mut ui, "细节")?;
        click(&mut ui, "复原")?;
        click(&mut ui, "小波锐化")?;
        wait_status(&mut ui, "请先设置增益")?;
        click(&mut ui, "行星预设")?;
        click(&mut ui, "小波试调")?;
        wait_status(&mut ui, "小波预览")?;
        click(&mut ui, "撤销")?;
        click(&mut ui, "撤销")?;
        wait_status(&mut ui, "没有可用的历史记录")?;
    }
    assert!(!studio.has_unsaved_changes());
    Ok(())
}
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn refine_selection_cli_preserves_soft_pixels_and_rejects_empty_or_invalid_jobs()
-> Result<(), String> {
    let dir: TempDir = tempdir().map_err(|e: Error| e.to_string())?;
    let src: String = stellar_path(&dir, "selection.darkroom");
    let dst: String = stellar_path(&dir, "result.darkroom");
    let missing: String = stellar_path(&dir, "blank.darkroom");
    let mut doc: Document =
        Document::new(Rgba32FImage::from_pixel(9, 9, Rgba([5.0, -2.0, 0.25, 0.5])))?;
    fs::write(&missing, doc.encode()?).map_err(|e: Error| e.to_string())?;
    let mut values: Vec<f32> = vec![0.0; 81];
    for y in 2..7 {
        values[y * 9 + 2..y * 9 + 7].fill(0.625);
    }
    doc.edit(Edit::Coverage(values, false))?;
    let base: Vec<u8> = doc.encode()?;
    fs::write(&src, &base).map_err(|e: Error| e.to_string())?;
    let mut request: [String; 5] = [
        "refine".into(),
        dst.clone(),
        src.clone(),
        "expand".into(),
        "2".into(),
    ];
    for (mode, radius, count) in [
        ("expand", "1", 45),
        ("expand", "2", 69),
        ("expand", "32", 81),
        ("contract", "2", 1),
        ("rim", "2", 24),
    ] {
        request[1] = stellar_path(&dir, &format!("{mode}-{radius}.darkroom"));
        request[3] = mode.into();
        request[4] = radius.into();
        let message: String = Darkroom::batch(&request)?;
        assert!(message.contains(mode), "{message}");
        let saved: Vec<u8> = fs::read(&request[1]).map_err(|e: Error| e.to_string())?;
        let after: Document = Document::decode(&saved)?;
        let weights: &[f32] = after.selection().ok_or("missing selection")?;
        assert_eq!(
            weights.iter().filter(|v: &&f32| **v == 0.625).count(),
            count
        );
        assert!(weights.iter().all(|v: &f32| *v == 0.625 || *v == 0.0));
        assert_eq!(after.active_image(), doc.active_image());
        assert!(Darkroom::batch(&request).is_err());
        assert_eq!(
            fs::read(&request[1]).map_err(|e: Error| e.to_string())?,
            saved
        );
    }
    request[1] = dst.clone();
    for (index, value) in [
        (1, "unsafe.png"),
        (2, "blank.darkroom"),
        (3, "unknown"),
        (4, "0"),
        (4, "-1"),
        (4, "33"),
        (4, "2.1"),
        (4, "4294967296"),
    ] {
        let mut bad: [String; 5] = request.clone();
        bad[index] = if index < 3 {
            stellar_path(&dir, value)
        } else {
            value.into()
        };
        assert!(Darkroom::batch(&bad).is_err());
        assert!(!dir.path().join("unsafe.png").exists());
    }
    assert!(Darkroom::batch(&request[..4]).is_err());
    let mut extra: Vec<String> = request.to_vec();
    extra.push("1".into());
    assert!(Darkroom::batch(&extra).is_err());
    request[3] = "contract".into();
    request[4] = "3".into();
    assert!(Darkroom::batch(&request).is_err());
    assert!(!dir.path().join("result.darkroom").exists());
    assert_eq!(fs::read(src).map_err(|e: Error| e.to_string())?, base);
    Ok(())
}
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn refine_selection_actions_are_undoable_and_leave_the_original_photo_intact() -> Result<(), String>
{
    let mut doc: Document = Document::new(Rgba32FImage::from_pixel(
        320,
        240,
        Rgba([0.4, 0.4, 0.4, 1.0]),
    ))?;
    let mut coverage: Vec<f32> = vec![0.0; 320 * 240];
    for row in coverage.as_chunks_mut::<320>().0 {
        for chunk in row.as_chunks_mut::<8>().0 {
            chunk[..4].fill(0.75);
        }
    }
    doc.edit(Edit::Coverage(coverage, false))?;
    let mut studio: Studio = Darkroom::session_with_document(1280, 840, true, doc)?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
    ui.step_frames(3)
        .map_err(|e: AutomationError| e.to_string())?;
    click(&mut ui, "工具")?;
    click(&mut ui, "调整选区")?;
    let original: Vec<u8> = canvas_signature(&ui)?.2;
    set_dimension(&mut ui, "边缘半径", "32")?;
    click(&mut ui, "收缩")?;
    wait_status(&mut ui, "已保留原选区")?;
    assert_eq!(canvas_signature(&ui)?.2, original);
    click(&mut ui, "1 px")?;
    for (name, status) in [
        ("扩展", "已扩展选区"),
        ("收缩", "已收缩选区"),
        ("内描边", "已选中内边缘"),
    ] {
        click(&mut ui, name)?;
        wait_status(&mut ui, status)?;
        ui.step_frames(3)
            .map_err(|e: AutomationError| e.to_string())?;
        let changed: Vec<u8> = canvas_signature(&ui)?.2;
        assert_ne!(changed, original);
        click(&mut ui, "撤销")?;
        wait_status(&mut ui, "|     完成")?;
        ui.step_frames(3)
            .map_err(|e: AutomationError| e.to_string())?;
        assert_eq!(canvas_signature(&ui)?.2, original);
        click(&mut ui, "重做")?;
        wait_status(&mut ui, "|     完成")?;
        ui.step_frames(3)
            .map_err(|e: AutomationError| e.to_string())?;
        assert_eq!(canvas_signature(&ui)?.2, changed);
        click(&mut ui, "撤销")?;
        wait_status(&mut ui, "|     完成")?;
    }
    click(&mut ui, "返回工具")?;
    assert!(ui.exists(&UiSelector::ByText("矩选".into())));
    Ok(())
}

#[test]
fn refine_selection_portrait_invalid_requests_stay_clean() -> Result<(), String> {
    let mut studio: Studio = Darkroom::session(390, 844, true)?;
    {
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        ui.step_frames(3)
            .map_err(|e: AutomationError| e.to_string())?;
        for name in ["工具", "调整选区", "扩展"] {
            click(&mut ui, name)?;
        }
        wait_status(&mut ui, "请先建立选区")?;
        set_dimension(&mut ui, "边缘半径", "2.5")?;
        click(&mut ui, "内描边")?;
        wait_status(&mut ui, "请输入 1–32 的整数")?;
        click(&mut ui, "图层")?;
        click(&mut ui, "工具")?;
        assert!(ui.exists(&UiSelector::ByText("调整选区".into())));
    }
    assert!(!studio.has_unsaved_changes());
    Ok(())
}
#[test]
fn refine_selection_is_reachable_above_the_footer_at_compact_sizes() -> Result<(), String> {
    for (width, height) in [(320, 568), (360, 740), (390, 844), (1280, 800)] {
        let mut studio: Studio = Darkroom::session(width, height, true)?;
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        ui.step_frames(3)
            .map_err(|e: AutomationError| e.to_string())?;
        click(&mut ui, "工具")?;
        for name in ["亮度选区", "调整选区", "扩展", "收缩", "内描边"] {
            let bounds = ui
                .query(&UiSelector::ByText(name.into()))
                .map_err(|e: AutomationError| e.to_string())?
                .get_screen_bounds();
            assert!(bounds.get_x() >= 0.0 && bounds.get_x() + bounds.get_width() <= width as f32);
            assert!(
                bounds.get_y() >= 0.0
                    && bounds.get_y() + bounds.get_height() <= height as f32 - 24.0,
                "{width} {name} {bounds:?}"
            );
            if name == "调整选区" {
                click(&mut ui, name)?;
            }
        }
    }
    Ok(())
}
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn plane_metrics_cli_reports_geometry_but_never_names_or_overwrites() -> Result<(), String> {
    let dir: TempDir = tempdir().map_err(|e: Error| e.to_string())?;
    let src: String = stellar_path(&dir, "input.darkroom");
    let dst: String = stellar_path(&dir, "coverage.csv");
    let pixels: Rgba32FImage = Rgba32FImage::from_fn(4, 2, |x: u32, y: u32| {
        Rgba([2.0, -0.125, 0.0, if x == y { 1.0 } else { 0.0 }])
    });
    let layer: Layer = Layer::new("=danger,\"raw\"".into(), false, 0.25, Blend::Normal, pixels)?
        .with_mask(vec![0.0; 8], false)?;
    let mut doc: Document = Document::from_layers(vec![layer])?;
    doc.edit(Edit::Coverage(
        vec![0.0, 0.0, 0.5, 0.0, 0.0, 0.0, 0.0, 0.5],
        false,
    ))?;
    let bytes: Vec<u8> = doc.encode()?;
    fs::write(&src, &bytes).map_err(|e: Error| e.to_string())?;
    let args: [String; 3] = ["coverage", &dst, &src].map(str::to_owned);
    assert!(Darkroom::batch(&args)?.contains("coverage"));
    let expected: &str = "channel,state,layer,width,height,zero,partial,full,positive,area_px,percent,x,y,span_w,span_h,center_x,center_y\r\nselection,present,1,4,2,6,2,0,2,1,12.5,2,0,2,2,2.5,0.5\r\nalpha,hidden,1,4,2,6,0,2,2,2,25,0,0,2,2,0.5,0.5\r\nmask,disabled,1,4,2,8,0,0,0,0,0,,,,,,\r\n";
    assert_eq!(
        fs::read_to_string(&dst).map_err(|e: Error| e.to_string())?,
        expected
    );
    assert!(Darkroom::batch(&args).is_err());
    assert_eq!(
        fs::read_to_string(&dst).map_err(|e: Error| e.to_string())?,
        expected
    );
    for ext in ["png", "darkroom", "csv"] {
        let out: String = stellar_path(&dir, &format!("bad.{ext}"));
        let mut fail: Vec<String> = vec!["coverage".into(), out.clone(), src.clone()];
        if ext == "csv" {
            fail.push(src.clone());
        }
        assert!(Darkroom::batch(&fail).is_err());
        assert!(!Path::new(&out).exists());
    }
    assert_eq!(fs::read(&src).map_err(|e: Error| e.to_string())?, bytes);
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn layer_selection_cli_keeps_raw_alpha_and_mask_distinct() -> Result<(), String> {
    let dir: TempDir = tempdir().map_err(|e: Error| e.to_string())?;
    let src: String = stellar_path(&dir, "subject.darkroom");
    let img: Rgba32FImage = Rgba32FImage::from_fn(2, 2, |x: u32, y: u32| {
        Rgba([1.5, -0.5, 0.25, [1.0, 0.5, 0.0, 0.25][(2 * y + x) as usize]])
    });
    let mut doc: Document = Document::from_layers(vec![
        Layer::new("ink".into(), false, 0.25, Blend::Normal, img)?
            .with_mask(vec![0.0, 1.0, 0.25, 0.5], false)?,
    ])?;
    doc.edit(Edit::Coverage(vec![0.5; 4], false))?;
    let bytes: Vec<u8> = doc.encode()?;
    fs::write(&src, &bytes).map_err(|e: Error| e.to_string())?;
    for (kind, op, want) in [
        ("alpha", "select", [1.0, 0.5, 0.0, 0.25]),
        ("mask", "select", [0.0, 1.0, 0.25, 0.5]),
        ("alpha", "add", [1.0, 0.5, 0.5, 0.5]),
        ("mask", "intersect", [0.0, 0.5, 0.125, 0.25]),
        ("alpha", "subtract", [0.0, 0.25, 0.5, 0.375]),
    ] {
        let dst: String = stellar_path(&dir, &format!("{kind}-{op}.darkroom"));
        let args: [String; 5] = ["layer-select", &dst, &src, kind, op].map(str::to_owned);
        let result: String = Darkroom::batch(&args)?;
        assert!(result.contains(kind) && result.contains(op));
        let saved: Vec<u8> = fs::read(&dst).map_err(|e: Error| e.to_string())?;
        assert_eq!(Document::decode(&saved)?.selection(), Some(&want[..]));
        assert_eq!(saved.len(), bytes.len());
        assert_eq!(saved[..bytes.len() - 16], bytes[..bytes.len() - 16]);
        assert!(Darkroom::batch(&args).is_err());
        assert_eq!(fs::read(&dst).map_err(|e: Error| e.to_string())?, saved);
    }
    for (kind, op, ext) in [
        ("alpha", "reveal", "darkroom"),
        ("mask", "replace", "darkroom"),
        ("red", "select", "darkroom"),
        ("alpha", "select", "png"),
    ] {
        let dst: String = stellar_path(&dir, &format!("invalid.{ext}"));
        let args: [String; 5] = ["layer-select", &dst, &src, kind, op].map(str::to_owned);
        assert!(Darkroom::batch(&args).is_err());
        assert!(!Path::new(&dst).exists());
    }
    assert_eq!(fs::read(&src).map_err(|e: Error| e.to_string())?, bytes);
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn color_selection_cli_handles_islands_soft_masks_and_invalid_jobs() -> Result<(), String> {
    let dir: TempDir = tempdir().map_err(|e: Error| e.to_string())?;
    let src: String = stellar_path(&dir, "palette.darkroom");
    let image: Rgba32FImage = Rgba32FImage::from_fn(5, 2, |x: u32, y: u32| {
        Rgba([
            if y == 0 {
                0.99
            } else {
                [0.0, 0.125, 0.75, 0.0, 0.0][x as usize]
            },
            0.1,
            0.25,
            1.0,
        ])
    });
    let mut doc: Document = Document::new(image)?;
    doc.edit(Edit::Coverage(vec![0.5; 10], false))?;
    let bytes: Vec<u8> = doc.encode()?;
    fs::write(&src, &bytes).map_err(|e: Error| e.to_string())?;
    for (scope, operation, expected) in [
        ("all", "select", [1.0, 0.5, 0.0, 1.0, 1.0]),
        ("connected", "reveal", [1.0, 0.5, 0.0, 0.0, 0.0]),
        ("connected", "add", [1.0, 0.5, 0.5, 0.5, 0.5]),
        ("all", "intersect", [0.5, 0.25, 0.0, 0.5, 0.5]),
        ("connected", "subtract", [0.0, 0.25, 0.5, 0.5, 0.5]),
    ] {
        let dst: String = stellar_path(&dir, &format!("{operation}.darkroom"));
        let args: [String; 9] = [
            "color-range",
            &dst,
            &src,
            scope,
            "0",
            "1",
            "0",
            "0.25",
            operation,
        ]
        .map(str::to_owned);
        assert!(Darkroom::batch(&args)?.contains(operation));
        let data: Vec<u8> = fs::read(&dst).map_err(|e: Error| e.to_string())?;
        let saved: Document = Document::decode(&data)?;
        assert_eq!(doc.active_image(), saved.active_image());
        if operation == "reveal" {
            assert!(saved.selection().is_none());
            assert!(saved.layers()[0].get_mask_enabled());
            assert_eq!(
                &saved.layers()[0].mask().ok_or("missing mask")?[5..],
                &expected
            );
        } else {
            assert_eq!(
                &saved.selection().ok_or("missing coverage")?[5..],
                &expected
            );
        }
        assert!(Darkroom::batch(&args).is_err());
        assert_eq!(data, fs::read(&dst).map_err(|e: Error| e.to_string())?);
    }
    let dst: String = stellar_path(&dir, "bad.darkroom");
    let png: String = stellar_path(&dir, "bad.png");
    for (k, bad) in [
        (1, png.as_str()),
        (3, "local"),
        (4, "+0"),
        (4, "5"),
        (5, "2"),
        (6, "NaN"),
        (6, "1.01"),
        (7, "-1"),
        (7, "inf"),
        (8, "merge"),
    ] {
        let mut args: [String; 9] = [
            "color-range",
            &dst,
            &src,
            "connected",
            "0",
            "1",
            "0",
            "0.25",
            "select",
        ]
        .map(str::to_owned);
        args[k] = bad.into();
        assert!(Darkroom::batch(&args).is_err(), "{bad}");
        assert!(!Path::new(&args[1]).exists());
    }
    assert_eq!(fs::read(&src).map_err(|e: Error| e.to_string())?, bytes);
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn gradient_selection_cli_combines_soft_weights_or_reveals_a_mask() -> Result<(), String> {
    let dir: TempDir = tempdir().map_err(|e: Error| e.to_string())?;
    let src: String = stellar_path(&dir, "original.darkroom");
    let mut doc: Document =
        Document::new(Rgba32FImage::from_pixel(5, 3, Rgba([8.0, -0.2, 2.0, 0.25])))?;
    doc.edit(Edit::Coverage(vec![0.25; 15], false))?;
    let bytes: Vec<u8> = doc.encode()?;
    fs::write(&src, &bytes).map_err(|e: Error| e.to_string())?;
    for (mode, expected) in [
        ("select", [1.0, 0.84375, 0.5, 0.15625, 0.0]),
        ("add", [1.0, 0.84375, 0.5, 0.25, 0.25]),
        ("intersect", [0.25, 0.2109375, 0.125, 0.0390625, 0.0]),
        ("subtract", [0.0, 0.0390625, 0.125, 0.2109375, 0.25]),
        ("reveal", [1.0, 0.84375, 0.5, 0.15625, 0.0]),
    ] {
        let dst: String = stellar_path(&dir, &format!("{mode}.darkroom"));
        let args: [String; 9] =
            ["gradient", &dst, &src, "linear", "0", "1", "4", "1", mode].map(str::to_owned);
        let report: String = Darkroom::batch(&args)?;
        assert!(report.contains(mode));
        let saved: Vec<u8> = fs::read(&dst).map_err(|e: Error| e.to_string())?;
        let result: Document = Document::decode(&saved)?;
        assert_eq!(result.active_image(), doc.active_image());
        if mode == "reveal" {
            assert!(result.selection().is_none());
            assert!(result.layers()[0].get_mask_enabled());
            assert_eq!(
                result.layers()[0].mask(),
                Some(expected.repeat(3).as_slice())
            );
        } else {
            assert_eq!(result.selection(), Some(expected.repeat(3).as_slice()));
            assert!(result.layers()[0].mask().is_none());
        }
        assert!(Darkroom::batch(&args).is_err());
        assert_eq!(fs::read(&dst).map_err(|e: Error| e.to_string())?, saved);
    }
    let radial: String = stellar_path(&dir, "radial.darkroom");
    Darkroom::batch(
        &[
            "gradient", &radial, &src, "radial", "2", "1", "4", "1", "select",
        ]
        .map(str::to_owned),
    )?;
    let result: Document = Document::decode(&fs::read(&radial).map_err(|e: Error| e.to_string())?)?;
    let coverage: &[f32] = result.selection().ok_or("radial selection missing")?;
    assert_eq!(&coverage[5..10], &[0.0, 0.5, 1.0, 0.5, 0.0]);
    assert_eq!(coverage[2], 0.5);
    assert_eq!(fs::read(src).map_err(|e: Error| e.to_string())?, bytes);
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn gradient_selection_cli_rejects_invalid_geometry_modes_and_outputs() -> Result<(), String> {
    let dir: TempDir = tempdir().map_err(|e: Error| e.to_string())?;
    let src: String = stellar_path(&dir, "clean.darkroom");
    let dst: String = stellar_path(&dir, "invalid.darkroom");
    let doc: Document = Document::new(Rgba32FImage::from_pixel(5, 3, Rgba([0.3; 4])))?;
    let bytes: Vec<u8> = doc.encode()?;
    fs::write(&src, &bytes).map_err(|e: Error| e.to_string())?;
    let base: [String; 9] = [
        "gradient", &dst, &src, "linear", "0", "1", "4", "1", "select",
    ]
    .map(str::to_owned);
    for (i, value) in [
        (3, "circle"),
        (4, "-1"),
        (5, "1.5"),
        (6, "5"),
        (6, "0"),
        (7, "3"),
        (4, "4294967296"),
        (8, "add"),
        (8, "intersect"),
        (8, "subtract"),
        (8, "fill"),
    ] {
        let mut args: [String; 9] = base.clone();
        args[i] = value.into();
        assert!(Darkroom::batch(&args).is_err(), "{args:?}");
        assert!(!dir.path().join("invalid.darkroom").exists());
    }
    let mut extra: Vec<String> = base.to_vec();
    extra.push("unexpected".into());
    assert!(Darkroom::batch(&extra).is_err());
    assert!(Darkroom::batch(&base[..8]).is_err());
    let mut raster: [String; 9] = base;
    raster[1] = stellar_path(&dir, "invalid.png");
    assert!(Darkroom::batch(&raster).is_err());
    assert!(!dir.path().join("invalid.png").exists());
    assert!(!dir.path().join("invalid.darkroom").exists());
    assert_eq!(fs::read(src).map_err(|e: Error| e.to_string())?, bytes);
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn layer_selection_panel_edits_without_consuming_a_disabled_mask() -> Result<(), String> {
    let image: Rgba32FImage = Rgba32FImage::from_fn(320, 240, |x: u32, _: u32| {
        Rgba([0.5, 0.5, 0.5, if x < 240 { 0.5 } else { 1.0 }])
    });
    let mask: Vec<f32> = (0..320 * 240)
        .map(|i: usize| if i % 320 < 160 { 0.25 } else { 0.75 })
        .collect();
    let doc: Document = Document::from_layers(vec![
        Layer::new("ink".into(), true, 1.0, Blend::Normal, image)?.with_mask(mask, false)?,
    ])?;
    let mut studio: Studio = Darkroom::session_with_document(1280, 800, true, doc)?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
    let report = |e: AutomationError| e.to_string();
    ui.step_frames(4).map_err(report)?;
    click(&mut ui, "图层")?;
    let unselected: Vec<u8> = canvas_signature(&ui)?.2;
    click(&mut ui, "图层选区")?;
    click(&mut ui, "载入透明度")?;
    wait_status(&mut ui, "已建立透明度选区")?;
    ui.step_frames(3).map_err(report)?;
    let alpha: Vec<u8> = canvas_signature(&ui)?.2;
    assert_ne!(unselected, alpha);
    click(&mut ui, "相交")?;
    click(&mut ui, "载入蒙版")?;
    wait_status(&mut ui, "已相交蒙版选区")?;
    ui.step_frames(3).map_err(report)?;
    let combined: Vec<u8> = canvas_signature(&ui)?.2;
    assert_ne!(combined, alpha);
    click(&mut ui, "撤销")?;
    wait_status(&mut ui, "|     完成")?;
    assert_eq!(canvas_signature(&ui)?.2, alpha);
    click(&mut ui, "撤销")?;
    wait_status(&mut ui, "|     完成")?;
    assert_eq!(canvas_signature(&ui)?.2, unselected);
    click(&mut ui, "重做")?;
    wait_status(&mut ui, "|     完成")?;
    assert_eq!(canvas_signature(&ui)?.2, alpha);
    click(&mut ui, "返回图层")?;
    assert!(ui.exists(&UiSelector::ByText("启用蒙版".into())));
    click(&mut ui, "图层选区")?;
    click(&mut ui, "载入蒙版")?;
    wait_status(&mut ui, "已建立蒙版选区")?;
    assert_ne!(canvas_signature(&ui)?.2, combined);
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn layer_selection_panel_is_reachable_and_failed_actions_stay_clean() -> Result<(), String> {
    for (w, h) in [(320, 568), (390, 844), (740, 360), (1280, 800)] {
        let mut studio: Studio = Darkroom::session(w, h, true)?;
        {
            let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
            let report = |e: AutomationError| e.to_string();
            ui.step_frames(4).map_err(report)?;
            click(&mut ui, "图层")?;
            let header = ui
                .query(&UiSelector::ByText("图层".into()))
                .map_err(report)?
                .get_screen_bounds();
            for name in [
                "图层选区",
                "返回图层",
                "载入透明度",
                "载入蒙版",
                "替换",
                "添加",
                "相交",
                "减去",
            ] {
                let bounds = ui
                    .query(&UiSelector::ByText(name.into()))
                    .map_err(report)?
                    .get_screen_bounds();
                assert!(
                    bounds.get_x() >= 0.0
                        && bounds.get_x() + bounds.get_width() <= w as f32
                        && bounds.get_y() >= header.get_y() + header.get_height()
                        && bounds.get_y() + bounds.get_height() <= h as f32 - 24.0,
                    "{w} {name} {bounds:?}"
                );
                if name == "图层选区" {
                    click(&mut ui, name)?;
                }
            }
            click(&mut ui, "载入蒙版")?;
            wait_status(&mut ui, "当前图层没有蒙版")?;
            click(&mut ui, "减去")?;
            click(&mut ui, "载入透明度")?;
            wait_status(&mut ui, "请先建立选区")?;
            click(&mut ui, "工具")?;
            click(&mut ui, "图层")?;
            assert!(ui.exists(&UiSelector::ByText("图层选区".into())));
        }
        assert!(!studio.has_unsaved_changes());
    }
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn color_selection_buttons_reach_the_canvas_and_keep_undo_exact() -> Result<(), String> {
    let image: Rgba32FImage = Rgba32FImage::from_fn(320, 240, |x: u32, _: u32| {
        if (100..140).contains(&x) {
            Rgba([0.92, 0.3, 0.6, 1.0])
        } else {
            Rgba([0.15, 0.3, 0.6, 1.0])
        }
    });
    let mut studio: Studio =
        Darkroom::session_with_document(1280, 840, true, Document::new(image)?)?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
    let report = |e: AutomationError| e.to_string();
    ui.step_frames(4).map_err(report)?;
    click(&mut ui, "工具")?;
    let clear: Vec<u8> = canvas_signature(&ui)?.2;
    click(&mut ui, "色彩范围")?;
    click(&mut ui, "魔棒相连")?;
    wait_status(&mut ui, "请先点画布取色")?;
    ui.click_at(200.0, 320.0).map_err(report)?;
    ui.step_frames(4).map_err(report)?;
    assert!(ui.exists(&UiSelector::ByTextContains("取色点".into())));
    assert_eq!(canvas_signature(&ui)?.2, clear);
    click(&mut ui, "相交")?;
    click(&mut ui, "全图同色")?;
    wait_status(&mut ui, "请先建立选区")?;
    click(&mut ui, "替换")?;
    click(&mut ui, "魔棒相连")?;
    wait_status(&mut ui, "已建立魔棒选区")?;
    ui.step_frames(3).map_err(report)?;
    let local: Vec<u8> = canvas_signature(&ui)?.2;
    assert!(local[0] < clear[0]);
    click(&mut ui, "添加")?;
    click(&mut ui, "全图同色")?;
    wait_status(&mut ui, "已添加同色选区")?;
    ui.step_frames(3).map_err(report)?;
    assert_eq!(canvas_signature(&ui)?.2, clear);
    click(&mut ui, "撤销")?;
    wait_status(&mut ui, "|     完成")?;
    assert_eq!(canvas_signature(&ui)?.2, local);
    click(&mut ui, "撤销")?;
    wait_status(&mut ui, "|     完成")?;
    assert_eq!(canvas_signature(&ui)?.2, clear);
    click(&mut ui, "重做")?;
    wait_status(&mut ui, "|     完成")?;
    assert_eq!(canvas_signature(&ui)?.2, local);
    click(&mut ui, "图层")?;
    click(&mut ui, "显示选区")?;
    wait_status(&mut ui, "已用选区显示图层")?;
    assert!(ui.exists(&UiSelector::ByText("停用蒙版".into())));
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn color_selection_compact_controls_are_reachable_and_transparency_is_not_a_seed()
-> Result<(), String> {
    for (w, h) in [(320, 568), (390, 844), (740, 360), (1280, 800)] {
        let img: Rgba32FImage = Rgba32FImage::from_pixel(320, 240, Rgba([0.5, 0.25, 0.0, 0.0]));
        let mut studio: Studio = Darkroom::session_with_document(w, h, true, Document::new(img)?)?;
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        let report = |e: AutomationError| e.to_string();
        ui.step_frames(4).map_err(report)?;
        click(&mut ui, "工具")?;
        for name in [
            "色彩范围",
            "返回工具",
            "全图同色",
            "魔棒相连",
            "替换",
            "添加",
            "相交",
            "减去",
            "容差",
            "柔边",
            "精确同色",
            "恢复默认",
        ] {
            let key: UiSelector = UiSelector::ByText(name.into());
            ui.scroll_to_node(&key).map_err(report)?;
            ui.step_frames(3).map_err(report)?;
            let b = ui.query(&key).map_err(report)?.get_screen_bounds();
            assert!(
                b.get_x() >= 0.0
                    && b.get_x() + b.get_width() <= w as f32
                    && b.get_y() >= 0.0
                    && b.get_y() + b.get_height() <= h as f32 - 24.0,
                "{w} {name}: {b:?}"
            );
            if matches!(name, "色彩范围" | "精确同色" | "恢复默认") {
                click(&mut ui, name)?;
            }
            if name == "色彩范围" {
                let upper = ui
                    .query(&UiSelector::ByText("工具".into()))
                    .map_err(report)?
                    .get_screen_bounds();
                let action = ui
                    .query(&UiSelector::ByText("魔棒相连".into()))
                    .map_err(report)?
                    .get_screen_bounds();
                assert!(
                    action.get_y() >= upper.get_y() + upper.get_height()
                        && action.get_y() + action.get_height() <= h as f32 - 24.0,
                    "{w}: clipped action after entering from scrolled shelf: {upper:?} {action:?}"
                );
            }
        }
        let key: UiSelector = UiSelector::ByText("全图同色".into());
        ui.scroll_to_node(&key).map_err(report)?;
        ui.step_frames(3).map_err(report)?;
        ui.click_at(
            if w < 780 { w as f32 / 2.0 } else { 450.0 },
            if h < 400 { 93.0 } else { 185.0 },
        )
        .map_err(report)?;
        ui.step_frames(3).map_err(report)?;
        click(&mut ui, "全图同色")?;
        wait_status(&mut ui, "请改选可见像素")?;
        click(&mut ui, "返回工具")?;
        assert!(ui.exists(&UiSelector::ByText("色彩范围".into())));
    }
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn gradient_selection_drags_linear_then_radial_with_exact_history() -> Result<(), String> {
    let doc: Document = Document::new(Rgba32FImage::from_pixel(
        320,
        240,
        Rgba([0.4, 0.4, 0.4, 1.0]),
    ))?;
    let mut studio: Studio = Darkroom::session_with_document(1280, 840, true, doc)?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
    let report = |e: AutomationError| e.to_string();
    ui.step_frames(3).map_err(report)?;
    click(&mut ui, "工具")?;
    click(&mut ui, "渐变选区")?;
    let base: Vec<u8> = canvas_signature(&ui)?.2;
    ui.drag_points(500.0, 200.0, 500.0, 600.0).map_err(report)?;
    wait_status(&mut ui, "已建立线性选区")?;
    ui.step_frames(3).map_err(report)?;
    let middle: Vec<u8> = canvas_signature(&ui)?.2;
    assert_ne!(base, middle);
    assert!(middle[0] > middle[middle.len() - 4]);
    click(&mut ui, "径向")?;
    click(&mut ui, "减去")?;
    ui.drag_points(500.0, 400.0, 700.0, 400.0).map_err(report)?;
    wait_status(&mut ui, "已减去径向选区")?;
    ui.step_frames(3).map_err(report)?;
    let excluded: Vec<u8> = canvas_signature(&ui)?.2;
    assert!(excluded[0] < middle[0]);
    click(&mut ui, "撤销")?;
    wait_status(&mut ui, "|     完成")?;
    assert_eq!(canvas_signature(&ui)?.2, middle);
    click(&mut ui, "重做")?;
    wait_status(&mut ui, "|     完成")?;
    assert_eq!(canvas_signature(&ui)?.2, excluded);
    click(&mut ui, "撤销")?;
    wait_status(&mut ui, "|     完成")?;
    click(&mut ui, "撤销")?;
    wait_status(&mut ui, "|     完成")?;
    assert_eq!(canvas_signature(&ui)?.2, base);
    click(&mut ui, "返回工具")?;
    assert!(ui.exists(&UiSelector::ByText("矩选".into())));
    Ok(())
}

#[test]
fn gradient_selection_fits_compact_screens_and_invalid_gestures_stay_clean() -> Result<(), String> {
    for (width, height) in [(320, 568), (360, 740), (390, 844), (1280, 800)] {
        let mut studio: Studio = Darkroom::session(width, height, true)?;
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        let report = |e: AutomationError| e.to_string();
        ui.step_frames(3).map_err(report)?;
        click(&mut ui, "工具")?;
        click(&mut ui, "渐变选区")?;
        for key in [
            "返回工具",
            "线性",
            "径向",
            "替换",
            "添加",
            "相交",
            "减去",
            "上方",
            "下方",
            "中心",
        ] {
            let b = ui
                .query(&UiSelector::ByText(key.into()))
                .map_err(report)?
                .get_screen_bounds();
            assert!(
                b.get_x() >= 0.0
                    && b.get_x() + b.get_width() <= width as f32
                    && b.get_y() + b.get_height() <= height as f32 - 24.0,
                "{width} {key} {b:?}"
            );
        }
        let b = ui
            .query(&UiSelector::ByA11yLabel("影像画布".into()))
            .map_err(report)?
            .get_screen_bounds();
        let x: f32 = b.get_x() + 0.5 * b.get_width();
        let y: f32 = b.get_y() + 0.5 * b.get_height();
        ui.click_at(x, y).map_err(report)?;
        wait_status(&mut ui, "请在画布上拖动")?;
        click(&mut ui, "相交")?;
        ui.drag_points(x, y - 30.0, x, y + 30.0).map_err(report)?;
        wait_status(&mut ui, "请先建立选区")?;
        click(&mut ui, "图层")?;
        click(&mut ui, "工具")?;
        assert!(ui.exists(&UiSelector::ByText("渐变选区".into())));
        assert!(!studio.has_unsaved_changes());
    }
    Ok(())
}

#[test]
fn gradient_selection_preset_in_portrait_can_be_saved_as_a_mask() -> Result<(), String> {
    let mut studio: Studio = Darkroom::session(390, 844, true)?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
    ui.step_frames(3)
        .map_err(|e: AutomationError| e.to_string())?;
    for key in ["工具", "渐变选区", "上方"] {
        click(&mut ui, key)?;
    }
    wait_status(&mut ui, "已建立线性选区")?;
    click(&mut ui, "中心")?;
    wait_status(&mut ui, "已建立径向选区")?;
    click(&mut ui, "图层")?;
    click(&mut ui, "显示选区")?;
    wait_status(&mut ui, "已用选区显示图层")?;
    assert!(ui.exists(&UiSelector::ByText("停用蒙版".into())));
    assert!(studio.has_unsaved_changes());
    Ok(())
}

#[test]
fn psd_output_format_is_reachable_on_compact_and_wide_screens() -> Result<(), String> {
    for (width, height) in [(320, 568), (390, 844), (1280, 840)] {
        let mut studio: Studio = Darkroom::session(width, height, true)?;
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        let report = |e: AutomationError| e.to_string();
        ui.step_frames(3).map_err(report)?;
        click(&mut ui, "文件")?;
        for format in ["psd", "psb"] {
            let bounds = ui
                .query(&UiSelector::ByText(format.into()))
                .map_err(report)?
                .get_screen_bounds();
            assert!(
                bounds.get_x() >= 0.0
                    && bounds.get_x() + bounds.get_width() <= width as f32
                    && bounds.get_y() + bounds.get_height() <= height as f32 - 24.0,
                "{width} {format} {bounds:?}"
            );
        }
        assert!(!studio.has_unsaved_changes());
    }
    Ok(())
}

#[test]
fn clipping_control_toggles_and_undoes_without_losing_the_layer_stack() -> Result<(), String> {
    let bottom: Rgba32FImage = Rgba32FImage::from_pixel(4, 3, Rgba([0.2, 0.3, 0.4, 1.0]));
    let top: Rgba32FImage = Rgba32FImage::from_pixel(4, 3, Rgba([0.8, 0.6, 0.4, 0.5]));
    let doc: Document = Document::from_layers(vec![
        Layer::new("base".into(), true, 1.0, Blend::Normal, bottom)?,
        Layer::new("clip".into(), true, 1.0, Blend::Normal, top)?,
    ])?;
    let mut studio: Studio = Darkroom::session_with_document(390, 844, true, doc)?;
    {
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        ui.step_frames(3)
            .map_err(|e: AutomationError| e.to_string())?;
        click(&mut ui, "图层")?;
        click(&mut ui, "剪贴")?;
        assert!(ui.exists(&UiSelector::ByText("剪贴".into())));
    }
    assert!(studio.has_unsaved_changes());
    let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
    click(&mut ui, "撤销")?;
    assert!(ui.exists(&UiSelector::ByText("剪贴".into())));
    assert!(studio.has_unsaved_changes());
    Ok(())
}
