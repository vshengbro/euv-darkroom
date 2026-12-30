use super::*;

fn report_action(ui: &mut UiAutomator<'_>, name: &str) -> Result<(), String> {
    ui.scroll_to_node(&UiSelector::ByText(name.into()))
        .map_err(|e: AutomationError| e.to_string())?;
    ui.step_frames(3)
        .map_err(|e: AutomationError| e.to_string())?;
    click(ui, name)
}

#[test]
fn stack_report_manual_picks_across_pages_reuse_hidden_sources_and_undo_once() -> Result<(), String>
{
    for (w, h) in [(1280, 800), (390, 844), (320, 568), (740, 360)] {
        let mut layers: Vec<Layer> = Vec::new();
        for (i, value) in [0.125, 1.0, 0.25, 0.375, 0.5, 0.625]
            .into_iter()
            .enumerate()
        {
            let image = Rgba32FImage::from_pixel(32, 16, Rgba([value, value, value, 1.0]));
            layers.push(Layer::new(
                "same name".into(),
                i != 1,
                1.0,
                Blend::Normal,
                image,
            )?);
        }
        let mut studio: Studio =
            Darkroom::session_with_document(w, h, true, Document::from_layers(layers)?)?;
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        ui.step_frames(5)
            .map_err(|e: AutomationError| e.to_string())?;
        let center = |app: &UiAutomator<'_>| canvas_document_pixel(app, 32, 16, 16, 8);
        let before = center(&ui)?;
        click(&mut ui, "天文")?;
        for key in ["关闭", "质量堆栈"] {
            report_action(&mut ui, key)?;
        }
        wait_status(&mut ui, "已堆栈 3 / 5 帧")?;
        let auto = center(&ui)?;
        assert!(auto[0].abs_diff(188) <= 1, "{w}: {auto:?}");
        assert!(
            ui.exists(&UiSelector::ByText("手动选帧".into())),
            "{w}: missing manual frame picker"
        );
        click(&mut ui, "手动选帧")?;
        assert!(!ui.exists(&UiSelector::ByText("加入 #2".into())));
        assert!(!ui.exists(&UiSelector::ByText("移除 #2".into())));
        let notice: UiSelector = UiSelector::ByText("CSV 记录上次合成 · 入选 3 / 5 帧".into());
        assert!(!ui.exists(&notice));
        report_action(&mut ui, "加入 #1")?;
        assert!(ui.exists(&UiSelector::ByText("待合成 4 / 5 帧".into())));
        assert!(
            ui.exists(&notice),
            "{w}: export must say which selection is saved"
        );
        report_action(&mut ui, "移除 #1")?;
        assert!(
            !ui.exists(&notice),
            "{w}: reverted picks still look pending"
        );
        report_action(&mut ui, "加入 #1")?;
        report_action(&mut ui, "下一页")?;
        report_action(&mut ui, "移除 #6")?;
        assert!(ui.exists(&UiSelector::ByText("待合成 3 / 5 帧".into())));
        assert!(ui.exists(&notice), "{w}: same count, different frames");
        assert_eq!(center(&ui)?, auto);
        report_action(&mut ui, "按勾选重算")?;
        wait_status(&mut ui, "已按勾选合成 3 / 5 帧")?;
        let manual = center(&ui)?;
        assert!(manual[0].abs_diff(156) <= 1, "{w}: {manual:?}");
        assert!(ui.exists(&UiSelector::ByText(
            "入选 3 / 5    手动排除 2    空白 0".into()
        )));
        assert!(ui.exists(&UiSelector::ByText("手动排除 · 40.0%".into())));
        click(&mut ui, "下一页")?;
        assert!(ui.exists(&UiSelector::ByText("手动排除 · 100.0%".into())));
        click(&mut ui, "撤销")?;
        wait_status(&mut ui, "完成")?;
        assert_eq!(center(&ui)?, auto);
        assert!(!ui.exists(&UiSelector::ByText("堆栈报告".into())));
        click(&mut ui, "撤销")?;
        wait_status(&mut ui, "完成")?;
        assert_eq!(center(&ui)?, before);
    }
    Ok(())
}

#[test]
fn stack_report_manual_selected_detail_is_not_a_second_cut_or_a_crop() -> Result<(), String> {
    let mut studio: Studio =
        Darkroom::session_with_document(1280, 800, true, stack_selection_document(true)?)?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
    ui.step_frames(5)
        .map_err(|e: AutomationError| e.to_string())?;
    let samples = |ui: &UiAutomator<'_>| -> Result<[[u8; 4]; 2], String> {
        Ok([
            canvas_document_pixel(ui, 64, 64, 4, 4)?,
            canvas_document_pixel(ui, 64, 64, 32, 32)?,
        ])
    };
    let outside = samples(&ui)?;
    click(&mut ui, "天文")?;
    for action in ["关闭", "选区评帧堆栈"] {
        report_action(&mut ui, action)?;
    }
    wait_status(&mut ui, "已堆栈 1 / 2 帧")?;
    let inside = samples(&ui)?;
    assert_ne!(outside[0], inside[0]);
    assert_ne!(outside[1], inside[1]);
    click(&mut ui, "手动选帧")?;
    click(&mut ui, "按勾选重算")?;
    wait_status(&mut ui, "选帧未变，无需重算")?;
    click(&mut ui, "移除 #1")?;
    click(&mut ui, "按勾选重算")?;
    wait_status(&mut ui, "请至少勾选一帧")?;
    assert_eq!(samples(&ui)?, inside);
    click(&mut ui, "取消选帧")?;
    click(&mut ui, "手动选帧")?;
    assert!(ui.exists(&UiSelector::ByText("移除 #1".into())));
    click(&mut ui, "加入 #2")?;
    click(&mut ui, "按勾选重算")?;
    wait_status(&mut ui, "已按勾选合成 2 / 2 帧")?;
    assert!(ui.exists(&UiSelector::ByText("入选 · 0.0%".into())));
    let both = samples(&ui)?;
    for i in 0..2 {
        assert!(
            both[i][0] > outside[i][0].min(inside[i][0])
                && both[i][0] < outside[i][0].max(inside[i][0])
        );
    }
    click(&mut ui, "手动选帧")?;
    click(&mut ui, "移除 #1")?;
    click(&mut ui, "按勾选重算")?;
    wait_status(&mut ui, "已按勾选合成 1 / 2 帧")?;
    assert!(ui.exists(&UiSelector::ByText("手动排除 · 100.0%".into())));
    assert!(ui.exists(&UiSelector::ByText("评分范围：原图选区".into())));
    assert_eq!(samples(&ui)?, outside);
    for expected in [both, inside, outside] {
        click(&mut ui, "撤销")?;
        wait_status(&mut ui, "完成")?;
        assert_eq!(samples(&ui)?, expected);
    }
    Ok(())
}

#[test]
fn stack_report_manual_inspects_a_raw_frame_without_losing_the_reference_or_editing_it()
-> Result<(), String> {
    let mut frames: Vec<Layer> = Vec::new();
    for (offset, value) in [(0, 0.125), (0, 0.0), (16, 1.0), (0, 0.5), (0, 0.25)] {
        let image: Rgba32FImage = Rgba32FImage::from_fn(64, 64, |x: u32, y: u32| {
            let hit: bool = (x as i32 - 20 - offset).pow(2) + (y as i32 - 31).pow(2) < 64;
            let v: f32 = if hit { value } else { 0.0 };
            Rgba([v, v, v, 1.0])
        });
        frames.push(Layer::new(
            "source".into(),
            true,
            1.0,
            Blend::Normal,
            image,
        )?);
    }
    let mut studio: Studio =
        Darkroom::session_with_document(1280, 800, true, Document::from_layers(frames)?)?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
    ui.step_frames(5)
        .map_err(|e: AutomationError| e.to_string())?;
    let line = |ui: &UiAutomator<'_>| -> Result<[u8; 2], String> {
        Ok([
            canvas_document_pixel(ui, 64, 64, 20, 31)?[0],
            canvas_document_pixel(ui, 64, 64, 36, 31)?[0],
        ])
    };
    let before = line(&ui)?;
    click(&mut ui, "天文")?;
    report_action(&mut ui, "质量堆栈")?;
    wait_status(&mut ui, "已堆栈 2 / 5 帧")?;
    let auto = line(&ui)?;
    assert!(auto[0] > 220 && auto[1] < 5, "{auto:?}");
    click(&mut ui, "手动选帧")?;
    assert!(!ui.exists(&UiSelector::ByText("加入 #2".into())));
    assert!(ui.exists(&UiSelector::ByText("已选 · 100.0%".into())));
    click(&mut ui, "查看 #3")?;
    wait_status(&mut ui, "原帧 #3")?;
    assert_eq!(line(&ui)?, [0, 255]);
    click(&mut ui, "移除 #3")?;
    assert_eq!(line(&ui)?, [0, 255]);
    click(&mut ui, "看合成")?;
    assert_eq!(line(&ui)?, auto);
    click(&mut ui, "查看 #1")?;
    wait_status(&mut ui, "原帧 #1")?;
    assert_eq!(line(&ui)?, [99, 0]);
    click(&mut ui, "下一页")?;
    wait_status(&mut ui, "完成")?;
    assert_eq!(line(&ui)?, auto);
    click(&mut ui, "上一页")?;
    click(&mut ui, "查看 #3")?;
    wait_status(&mut ui, "原帧 #3")?;
    click(&mut ui, "取消选帧")?;
    assert_eq!(line(&ui)?, auto);
    click(&mut ui, "手动选帧")?;
    click(&mut ui, "移除 #4")?;
    click(&mut ui, "按勾选重算")?;
    wait_status(&mut ui, "已按勾选合成 1 / 5 帧")?;
    assert_eq!(line(&ui)?, [255, 0]);
    assert!(ui.exists(&UiSelector::ByText("参考帧 · 手动排除".into())));
    assert!(ui.exists(&UiSelector::ByText(
        "入选 1 / 5    手动排除 3    空白 1".into()
    )));
    click(&mut ui, "撤销")?;
    wait_status(&mut ui, "完成")?;
    assert_eq!(line(&ui)?, auto);
    click(&mut ui, "撤销")?;
    wait_status(&mut ui, "完成")?;
    assert_eq!(line(&ui)?, before);
    Ok(())
}

#[test]
fn stack_report_csv_is_reachable_on_every_page_including_narrow_windows() -> Result<(), String> {
    for (width, height) in [(1280, 800), (390, 844), (320, 568), (740, 360)] {
        let mut layers: Vec<Layer> = Vec::new();
        for n in 1..=6 {
            let v: f32 = n as f32 / 8.0;
            layers.push(Layer::new(
                format!("灯光 {n}"),
                n != 2,
                1.0,
                Blend::Normal,
                Rgba32FImage::from_pixel(32, 16, Rgba([v, v, v, 1.0])),
            )?);
        }
        let mut studio: Studio =
            Darkroom::session_with_document(width, height, true, Document::from_layers(layers)?)?;
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        let error = |e: AutomationError| e.to_string();
        ui.step_frames(5).map_err(error)?;
        click(&mut ui, "天文")?;
        let button: UiSelector = UiSelector::ByText("导出 CSV".into());
        assert!(!ui.exists(&button));
        report_action(&mut ui, "关闭")?;
        report_action(&mut ui, "质量堆栈")?;
        wait_status(&mut ui, "已堆栈 3 / 5 帧")?;
        for key in ["下一页", "手动选帧", "上一页", "取消选帧", "撤销"] {
            ui.step_frames(3).map_err(error)?;
            assert!(ui.exists(&button), "{width}: no CSV action before {key}");
            let rect = ui.query(&button).map_err(error)?.get_screen_bounds();
            assert!(
                rect.get_width() > 45.0
                    && rect.get_x() >= 0.0
                    && rect.get_x() + rect.get_width() <= width as f32
                    && rect.get_y() > 0.0
                    && rect.get_y() + rect.get_height() < height as f32 - 18.0,
                "{width}: {key} {rect:?}"
            );
            click(&mut ui, key)?;
        }
        wait_status(&mut ui, "完成")?;
        assert!(!ui.exists(&button));
    }
    Ok(())
}

#[test]
fn stack_report_shows_visible_inputs_in_order_then_clears_on_undo() -> Result<(), String> {
    for (width, height) in [(1280, 800), (320, 568), (740, 360)] {
        let mut frames: Vec<Layer> = Vec::new();
        for (name, dx, dy, level) in [
            ("Reference", 0, 0, 0.125_f32),
            ("Hidden", 0, 0, 1.0),
            ("Blank", 0, 0, 0.0),
            ("Best", 4, -3, 1.0),
            ("Second", 0, 0, 0.5),
            ("Fifth", 0, 0, 0.25),
        ] {
            let image: Rgba32FImage = Rgba32FImage::from_fn(64, 64, |x: u32, y: u32| {
                let hit: bool = (x as i32 - 30 - dx).pow(2) + (y as i32 - 31 - dy).pow(2) < 100;
                let v: f32 = if hit { level } else { 0.0 };
                Rgba([v, v, v, 1.0])
            });
            frames.push(Layer::new(
                name.into(),
                name != "Hidden",
                1.0,
                Blend::Normal,
                image,
            )?);
        }
        let mut studio: Studio =
            Darkroom::session_with_document(width, height, true, Document::from_layers(frames)?)?;
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        let report = |e: AutomationError| e.to_string();
        ui.step_frames(5).map_err(report)?;
        let before: [u8; 4] = canvas_document_pixel(&ui, 64, 64, 30, 31)?;
        click(&mut ui, "天文")?;
        assert!(!ui.exists(&UiSelector::ByText("堆栈报告".into())));
        ui.scroll_to_node(&UiSelector::ByText("质量堆栈".into()))
            .map_err(report)?;
        ui.step_frames(4).map_err(report)?;
        click(&mut ui, "质量堆栈")?;
        wait_status(&mut ui, "已堆栈 2 / 5 帧")?;
        ui.step_frames(4).map_err(report)?;
        for text in [
            "堆栈报告",
            "入选 2 / 5    落选 2    空白 1",
            "1 / 2",
            "#1  Reference",
            "参考帧 · 落选",
            "#3  Blank",
            "空白剔除",
            "#4  Best",
            "入选 · 100.0%",
            "X +4.00   Y -3.00 px",
            "#5  Second",
        ] {
            assert!(
                ui.exists(&UiSelector::ByText(text.into())),
                "{width}: {text}"
            );
        }
        for absent in ["Hidden", "#6  Fifth"] {
            assert!(!ui.exists(&UiSelector::ByTextContains(absent.into())));
        }
        let after: [u8; 4] = canvas_document_pixel(&ui, 64, 64, 30, 31)?;
        assert!(
            after[0] > before[0] + 50,
            "{width}: {after:?} vs {before:?}"
        );
        for key in ["返回天文", "上一页", "下一页"] {
            let rect = ui
                .query(&UiSelector::ByText(key.into()))
                .map_err(report)?
                .get_screen_bounds();
            assert!(
                rect.get_x() >= 0.0
                    && rect.get_y() > 0.0
                    && rect.get_x() + rect.get_width() <= width as f32
                    && rect.get_y() + rect.get_height() < height as f32 - 18.0,
                "{width} {key} {rect:?}"
            );
        }
        click(&mut ui, "下一页")?;
        assert!(ui.exists(&UiSelector::ByText("#6  Fifth".into())));
        assert!(ui.exists(&UiSelector::ByText("落选 · 25.0%".into())));
        assert!(!ui.exists(&UiSelector::ByText("#1  Reference".into())));
        click(&mut ui, "上一页")?;
        assert!(ui.exists(&UiSelector::ByText("#1  Reference".into())));
        click(&mut ui, "返回天文")?;
        click(&mut ui, "堆栈报告")?;
        assert!(ui.exists(&UiSelector::ByText("#4  Best".into())));
        click(&mut ui, "撤销")?;
        wait_status(&mut ui, "完成")?;
        assert_eq!(canvas_document_pixel(&ui, 64, 64, 30, 31)?, before);
        assert!(!ui.exists(&UiSelector::ByText("堆栈报告".into())));
        assert!(ui.exists(&UiSelector::ByText("质量堆栈".into())));
    }
    Ok(())
}

#[test]
fn stack_report_does_not_invent_registration_and_survives_a_failed_retry() -> Result<(), String> {
    let mut layers: Vec<Layer> = Vec::new();
    for (name, value) in [("Low", 0.125_f32), ("High", 0.5)] {
        let pixels: Rgba32FImage =
            Rgba32FImage::from_pixel(12, 8, Rgba([value, value, value, 1.0]));
        layers.push(Layer::new(name.into(), true, 1.0, Blend::Normal, pixels)?);
    }
    let mut studio: Studio =
        Darkroom::session_with_document(1280, 800, true, Document::from_layers(layers)?)?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
    ui.step_frames(4)
        .map_err(|e: AutomationError| e.to_string())?;
    for name in ["天文", "关闭", "质量堆栈"] {
        click(&mut ui, name)?;
    }
    wait_status(&mut ui, "已堆栈 1 / 2 帧")?;
    assert!(ui.exists(&UiSelector::ByText("Sigma  ·  配准：关闭".into())));
    assert!(ui.exists(&UiSelector::ByText("入选 1 / 2    落选 1    空白 0".into())));
    assert!(ui.exists(&UiSelector::ByText("落选 · 25.0%".into())));
    for text in ["下一页", "上一页", "参考帧", "全局采样偏移", "X +0.00"] {
        assert!(
            !ui.exists(&UiSelector::ByTextContains(text.into())),
            "unexpected {text}"
        );
    }
    click(&mut ui, "返回天文")?;
    click(&mut ui, "行星")?;
    click(&mut ui, "质量堆栈")?;
    wait_status(&mut ui, "请打开至少两帧")?;
    click(&mut ui, "堆栈报告")?;
    assert!(ui.exists(&UiSelector::ByText("Sigma  ·  配准：关闭".into())));
    assert!(ui.exists(&UiSelector::ByText("#2  High".into())));
    click(&mut ui, "返回天文")?;
    click(&mut ui, "SER 选帧")?;
    assert!(ui.exists(&UiSelector::ByText("打开选段".into())));
    click(&mut ui, "撤销")?;
    wait_status(&mut ui, "完成")?;
    assert!(!ui.exists(&UiSelector::ByText("堆栈报告".into())));
    assert!(ui.exists(&UiSelector::ByText("打开选段".into())));
    Ok(())
}

#[test]
fn stack_report_selection_entry_is_dynamic_without_moving_prior_controls() -> Result<(), String> {
    for (width, height) in [(1280, 800), (320, 568), (740, 360)] {
        let mut plain: Studio =
            Darkroom::session_with_document(width, height, true, stack_selection_document(false)?)?;
        let mut ui: UiAutomator<'_> = UiAutomator::new(plain.get_mut_app());
        ui.step_frames(4)
            .map_err(|e: AutomationError| e.to_string())?;
        click(&mut ui, "天文")?;
        assert!(!ui.exists(&UiSelector::ByText("选区评帧堆栈".into())));
        assert!(!ui.exists(&UiSelector::ByText("只按选区挑帧，合成完整画面".into())));
        let plain_stack: [f32; 4] = stack_control_bounds(&ui, "质量堆栈")?;
        let plain_masters: [f32; 4] = stack_control_bounds(&ui, "校准主帧  /  MASTERS")?;
        drop(plain);

        let mut selected: Studio =
            Darkroom::session_with_document(width, height, true, stack_selection_document(true)?)?;
        let mut ui: UiAutomator<'_> = UiAutomator::new(selected.get_mut_app());
        ui.step_frames(4)
            .map_err(|e: AutomationError| e.to_string())?;
        click(&mut ui, "天文")?;
        assert!(ui.exists(&UiSelector::ByText("选区评帧堆栈".into())));
        assert!(ui.exists(&UiSelector::ByText("只按选区挑帧，合成完整画面".into())));
        let selected_stack: [f32; 4] = stack_control_bounds(&ui, "质量堆栈")?;
        assert_eq!(selected_stack, plain_stack, "{width}: prior control moved");
        let selection: [f32; 4] = stack_control_bounds(&ui, "选区评帧堆栈")?;
        let selected_masters: [f32; 4] = stack_control_bounds(&ui, "校准主帧  /  MASTERS")?;
        assert!(
            plain_masters[1] <= plain_stack[1] + plain_stack[3] + 24.0,
            "{width}: empty selection entry reserved space"
        );
        assert!(selection[1] >= selected_stack[1] + selected_stack[3]);
        assert!(selected_masters[1] > selection[1] + selection[3]);
    }
    Ok(())
}

#[test]
fn stack_report_selection_scores_original_pixels_but_combines_the_full_frame() -> Result<(), String>
{
    for (width, height) in [(1280, 800), (320, 568), (740, 360)] {
        let mut studio: Studio =
            Darkroom::session_with_document(width, height, true, stack_selection_document(true)?)?;
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        let report = |e: AutomationError| e.to_string();
        ui.step_frames(4).map_err(report)?;
        let before_outside: [u8; 4] = canvas_document_pixel(&ui, 64, 64, 4, 4)?;
        let before_inside: [u8; 4] = canvas_document_pixel(&ui, 64, 64, 32, 32)?;
        click(&mut ui, "天文")?;
        ui.scroll_to_node(&UiSelector::ByText("关闭".into()))
            .map_err(report)?;
        ui.step_frames(3).map_err(report)?;
        click(&mut ui, "关闭")?;
        ui.scroll_to_node(&UiSelector::ByText("质量堆栈".into()))
            .map_err(report)?;
        click(&mut ui, "质量堆栈")?;
        wait_status(&mut ui, "已堆栈 1 / 2 帧")?;
        assert!(ui.exists(&UiSelector::ByText("评分范围：全图".into())));
        assert!(!ui.exists(&UiSelector::ByText("评分范围：原图选区".into())));
        assert!(ui.exists(&UiSelector::ByText("#2  Outside detail".into())));
        assert!(ui.exists(&UiSelector::ByText("#1  Inside detail".into())));
        assert!(ui.exists(&UiSelector::ByText("入选 · 100.0%".into())));
        assert!(ui.exists(&UiSelector::ByText("Sigma  ·  配准：关闭".into())));
        assert!(
            ui.exists(&UiSelector::ByText("落选 · 34.0%".into())),
            "{width}: expected 34.045776% from 992 double + 64 single vs 2913 double + 190 single edges, plus luminance"
        );
        let full_outside: [u8; 4] = canvas_document_pixel(&ui, 64, 64, 4, 4)?;
        let full_far: [u8; 4] = canvas_document_pixel(&ui, 64, 64, 60, 60)?;
        click(&mut ui, "返回天文")?;
        click(&mut ui, "撤销")?;
        wait_status(&mut ui, "完成")?;
        assert!(!ui.exists(&UiSelector::ByText("堆栈报告".into())));
        assert_eq!(canvas_document_pixel(&ui, 64, 64, 4, 4)?, before_outside);
        assert_eq!(canvas_document_pixel(&ui, 64, 64, 32, 32)?, before_inside);

        ui.scroll_to_node(&UiSelector::ByText("选区评帧堆栈".into()))
            .map_err(report)?;
        click(&mut ui, "选区评帧堆栈")?;
        wait_status(&mut ui, "已堆栈 1 / 2 帧")?;
        assert!(ui.exists(&UiSelector::ByText("评分范围：原图选区".into())));
        assert!(!ui.exists(&UiSelector::ByText("评分范围：全图".into())));
        assert!(ui.exists(&UiSelector::ByText("#1  Inside detail".into())));
        assert!(ui.exists(&UiSelector::ByText("#2  Outside detail".into())));
        assert!(ui.exists(&UiSelector::ByText("入选 · 100.0%".into())));
        assert!(ui.exists(&UiSelector::ByText("落选 · 0.0%".into())));
        let selected_outside: [u8; 4] = canvas_document_pixel(&ui, 64, 64, 4, 4)?;
        let selected_inside: [u8; 4] = canvas_document_pixel(&ui, 64, 64, 32, 32)?;
        let selected_far: [u8; 4] = canvas_document_pixel(&ui, 64, 64, 60, 60)?;
        assert_ne!(
            full_outside, selected_outside,
            "{width}: scoring scope ignored"
        );
        assert_ne!(
            before_outside, selected_outside,
            "{width}: outside selection unchanged"
        );
        assert_ne!(
            before_inside, selected_inside,
            "{width}: selected detail missing"
        );
        assert_ne!(
            full_far, selected_far,
            "{width}: far corner was not combined"
        );
        click(&mut ui, "返回天文")?;
        click(&mut ui, "撤销")?;
        wait_status(&mut ui, "完成")?;
        assert!(!ui.exists(&UiSelector::ByText("堆栈报告".into())));
        assert_eq!(canvas_document_pixel(&ui, 64, 64, 4, 4)?, before_outside);
        assert_eq!(canvas_document_pixel(&ui, 64, 64, 32, 32)?, before_inside);
        assert!(ui.exists(&UiSelector::ByText("选区评帧堆栈".into())));
    }
    Ok(())
}

#[test]
fn stack_report_selection_failure_asks_for_a_larger_region_without_committing() -> Result<(), String>
{
    let mut studio: Studio =
        Darkroom::session_with_document(1280, 800, true, flat_stack_document()?)?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
    ui.step_frames(4)
        .map_err(|e: AutomationError| e.to_string())?;
    let before_outside: [u8; 4] = canvas_document_pixel(&ui, 64, 64, 4, 4)?;
    let before_inside: [u8; 4] = canvas_document_pixel(&ui, 64, 64, 32, 32)?;
    click(&mut ui, "天文")?;
    click(&mut ui, "关闭")?;
    ui.scroll_to_node(&UiSelector::ByText("选区评帧堆栈".into()))
        .map_err(|e: AutomationError| e.to_string())?;
    click(&mut ui, "选区评帧堆栈")?;
    wait_status(&mut ui, "扩大选区")?;
    assert!(!ui.exists(&UiSelector::ByText("堆栈报告".into())));
    assert!(!ui.exists(&UiSelector::ByTextContains("已堆栈".into())));
    assert_eq!(canvas_document_pixel(&ui, 64, 64, 4, 4)?, before_outside);
    assert_eq!(canvas_document_pixel(&ui, 64, 64, 32, 32)?, before_inside);
    assert!(ui.exists(&UiSelector::ByText("选区评帧堆栈".into())));
    Ok(())
}

fn stack_selection_document(selected: bool) -> Result<Document, String> {
    let mut frames: Vec<Layer> = Vec::new();
    for (name, inside) in [("Inside detail", true), ("Outside detail", false)] {
        let image: Rgba32FImage = Rgba32FImage::from_fn(64, 64, |x: u32, y: u32| {
            let region: bool = (16..48).contains(&x) && (16..48).contains(&y);
            let texture: bool = if inside { region } else { !region };
            let value: f32 = if texture && (x + y).is_multiple_of(2) {
                1.0
            } else {
                0.0625
            };
            Rgba([value, value, value, 1.0])
        });
        frames.push(Layer::new(name.into(), true, 1.0, Blend::Normal, image)?);
    }
    let mut document: Document = Document::from_layers(frames)?;
    if selected {
        document.edit(Edit::Rect(16, 16, 32, 32))?;
    }
    Ok(document)
}

fn flat_stack_document() -> Result<Document, String> {
    let mut frames: Vec<Layer> = Vec::new();
    for (name, value) in [("Low", 0.25_f32), ("High", 0.5)] {
        frames.push(Layer::new(
            name.into(),
            true,
            1.0,
            Blend::Normal,
            Rgba32FImage::from_pixel(64, 64, Rgba([value, value, value, 1.0])),
        )?);
    }
    let mut document: Document = Document::from_layers(frames)?;
    document.edit(Edit::Rect(32, 32, 1, 1))?;
    Ok(document)
}

fn stack_control_bounds(ui: &UiAutomator<'_>, text: &str) -> Result<[f32; 4], String> {
    let rect = ui
        .query(&UiSelector::ByText(text.into()))
        .map_err(|e: AutomationError| e.to_string())?
        .get_screen_bounds();
    Ok([
        rect.get_x(),
        rect.get_y(),
        rect.get_width(),
        rect.get_height(),
    ])
}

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

fn hold_media() -> Vec<Sender<()>> {
    let pool: &ResourceIsolationPool = ResourceIsolationPool::global();
    let before: u64 = pool.submitted_count();
    let mut gates: Vec<Sender<()>> = Vec::new();
    assert!(pool.worker_count() > 0);
    for _ in 0..pool.worker_count() {
        let (gate, hold): (Sender<()>, Receiver<()>) = mpsc::channel();
        pool.submit(ResourcePriority::Media, move || {
            let _: Result<(), mpsc::RecvTimeoutError> = hold.recv_timeout(Duration::from_secs(30));
        });
        gates.push(gate);
    }
    assert_eq!(pool.submitted_count() - before, pool.worker_count() as u64);
    gates
}

fn wait_coverage_idle(studio: &mut Studio, request: &str) -> Result<(), String> {
    for _ in 0..500 {
        if !studio.has_unsaved_changes() {
            return Ok(());
        }
        sleep(Duration::from_millis(4));
        UiAutomator::new(studio.get_mut_app())
            .step()
            .map_err(|e: AutomationError| e.to_string())?;
    }
    Err(format!("coverage worker did not become idle: {request}"))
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

fn warning_toggle(ui: &mut UiAutomator<'_>, name: &str) -> Result<(), String> {
    ui.scroll_to_node(&UiSelector::ByText(name.into()))
        .map_err(|e: AutomationError| e.to_string())?;
    ui.step_frames(4)
        .map_err(|e: AutomationError| e.to_string())?;
    click(ui, name)
}

#[test]
fn data_panel_warning_marks_only_selected_excursions_without_changing_the_photo()
-> Result<(), String> {
    let source: Rgba32FImage = Rgba32FImage::from_fn(64, 32, |x: u32, y: u32| {
        Rgba(match (x / 16, y / 16) {
            (0, 0) => [-0.01, 0.25, 0.0, 1.0],
            (1, 0) => [0.0, 1.01, 0.25, 1.0],
            (2, 0) => [0.25, -0.4, 1.5, 0.5],
            (3, 0) => [1.0, 0.0, 0.25, 1.0],
            (0, 1) => [1.5, -1.0, 0.5, 1.0],
            (1, 1) => [1.5, -1.0, 0.5, 0.0],
            _ => [0.25, 0.25, 0.25, 1.0],
        })
    });
    let mut doc: Document = Document::new(source)?;
    doc.edit(Edit::Coverage(
        (0..2048)
            .map(|i: usize| match (i % 64 / 16, i / 1024) {
                (0, 1) => 0.0,
                (0, 0) => 0.01,
                _ => 1.0,
            })
            .collect(),
        false,
    ))?;
    for (width, height) in [(1280, 800), (390, 844), (320, 568), (740, 360)] {
        let mut studio: Studio = Darkroom::session_with_document(width, height, true, doc.clone())?;
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        ui.step_frames(4)
            .map_err(|e: AutomationError| e.to_string())?;
        for name in ["文件", "数据面板", "色阶"] {
            click(&mut ui, name)?;
        }
        let pixels = |app: &UiAutomator<'_>| -> Result<Vec<[u8; 4]>, String> {
            (0..8)
                .map(|i: u32| canvas_document_pixel(app, 4, 2, i % 4, i / 4))
                .collect()
        };
        let original: Vec<[u8; 4]> = pixels(&ui)?;
        assert!(
            ui.exists(&UiSelector::ByText("显示越界警示".into())),
            "{width}: no range warning control"
        );
        warning_toggle(&mut ui, "显示越界警示")?;
        wait_status(&mut ui, "隐藏越界警示")?;
        let marked: Vec<[u8; 4]> = pixels(&ui)?;
        let [blue, red, mixed]: [[u8; 4]; 3] = [marked[0], marked[1], marked[2]];
        assert!(
            blue[2] > 135 && blue[0] < 90 && blue[2] > blue[1],
            "{width} {blue:?}"
        );
        assert!(
            red[0] > 135 && red[1] < 160 && red[2] < 120,
            "{width} {red:?}"
        );
        assert!(
            mixed[0] > 125 && mixed[1] < 105 && mixed[2] > 145,
            "{width} {mixed:?}"
        );
        assert_eq!(&marked[3..], &original[3..]);
        click(&mut ui, "对比")?;
        assert_eq!(pixels(&ui)?, original);
        click(&mut ui, "对比")?;
        assert_eq!(pixels(&ui)?, marked);
        warning_toggle(&mut ui, "隐藏越界警示")?;
        assert_eq!(pixels(&ui)?, original);
        assert!(!studio.has_unsaved_changes());
    }
    Ok(())
}

#[test]
fn data_panel_warning_honors_the_last_toggle_before_the_worker_returns() -> Result<(), String> {
    let doc: Document = Document::new(Rgba32FImage::from_pixel(
        128,
        64,
        Rgba([-0.25, 0.125, 0.125, 1.0]),
    ))?;
    let mut studio: Studio = Darkroom::session_with_document(1280, 800, true, doc)?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
    let report = |e: AutomationError| e.to_string();
    ui.step_frames(4).map_err(report)?;
    for key in ["文件", "数据面板", "色阶"] {
        click(&mut ui, key)?;
    }
    let photo: Vec<u8> = canvas_signature(&ui)?;
    let [x, y, w, h]: [f32; 4] = stack_control_bounds(&ui, "显示越界警示")?;
    warning_toggle(&mut ui, "显示越界警示")?;
    wait_status(&mut ui, "隐藏越界警示")?;
    let marked: Vec<u8> = canvas_signature(&ui)?;
    assert_ne!(marked, photo);
    warning_toggle(&mut ui, "隐藏越界警示")?;
    for taps in [2, 3, 4] {
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        for tap in 0..taps {
            ui.click_at(x + w * 0.5, y + h * 0.5).map_err(report)?;
            if tap == 0 {
                assert!(ui.exists(&UiSelector::ByTextContains("处理中".into())));
                assert!(ui.exists(&UiSelector::ByText("取消越界警示".into())));
            }
        }
        for _ in 0..500 {
            if !studio.has_unsaved_changes() {
                break;
            }
            sleep(Duration::from_millis(4));
            UiAutomator::new(studio.get_mut_app())
                .step()
                .map_err(report)?;
        }
        assert!(
            !studio.has_unsaved_changes(),
            "{taps} taps left the editor busy"
        );
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        ui.step_frames(3).map_err(report)?;
        let visible: bool = taps % 2 == 1;
        assert_eq!(canvas_signature(&ui)? == marked, visible, "{taps} taps");
        if visible {
            warning_toggle(&mut ui, "隐藏越界警示")?;
        }
        assert!(ui.exists(&UiSelector::ByText("显示越界警示".into())));
        assert_eq!(canvas_signature(&ui)?, photo);
    }
    Ok(())
}

#[test]
fn data_panel_warning_hands_off_to_true_composite_sampling_and_clears_on_edit() -> Result<(), String>
{
    for (width, height) in [(1280, 800), (320, 568), (740, 360)] {
        let base: Rgba32FImage = Rgba32FImage::from_pixel(64, 32, Rgba([0.25, 0.25, 0.25, 1.0]));
        let top: Rgba32FImage = Rgba32FImage::from_fn(64, 32, |x: u32, _: u32| {
            Rgba(if (24..40).contains(&x) {
                [2.0, -0.75, 0.25, 1.0]
            } else {
                [1.25, 0.25, 0.25, 1.0]
            })
        });
        let doc: Document = Document::from_layers(vec![
            Layer::new("base".into(), true, 1.0, Blend::Normal, base)?,
            Layer::new("lights".into(), true, 0.5, Blend::Normal, top)?,
        ])?;
        let mut studio: Studio = Darkroom::session_with_document(width, height, true, doc)?;
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        let report = |e: AutomationError| e.to_string();
        ui.step_frames(4).map_err(report)?;
        for name in ["文件", "数据面板", "色阶"] {
            click(&mut ui, name)?;
        }
        let top_y: f32 = stack_control_bounds(&ui, "色阶")?[1];
        let original: [u8; 4] = canvas_document_pixel(&ui, 64, 32, 27, 12)?;
        let untouched: [u8; 4] = canvas_document_pixel(&ui, 64, 32, 49, 12)?;
        warning_toggle(&mut ui, "显示越界警示")?;
        wait_status(&mut ui, "隐藏越界警示")?;
        let marked: [u8; 4] = canvas_document_pixel(&ui, 64, 32, 27, 12)?;
        assert_ne!(marked, original);
        assert_eq!(canvas_document_pixel(&ui, 64, 32, 49, 12)?, untouched);
        let area = ui
            .query(&UiSelector::ByA11yLabel("影像画布".into()))
            .map_err(report)?
            .get_screen_bounds();
        ui.click_at(
            area.get_x() + area.get_width() * 0.5,
            area.get_y() + area.get_height() * 0.5,
        )
        .map_err(report)?;
        ui.step_frames(5).map_err(report)?;
        assert!(ui.exists(&UiSelector::ByText("1.1250  /  -0.2500  /  0.2500".into())));
        assert_eq!(canvas_document_pixel(&ui, 64, 32, 27, 12)?, original);
        let y: f32 = stack_control_bounds(&ui, "色阶")?[1];
        assert!(
            (y - top_y).abs() < 1.0,
            "{width}: data navigation moved from {top_y} to {y}"
        );
        click(&mut ui, "色阶")?;
        assert_eq!(canvas_document_pixel(&ui, 64, 32, 27, 12)?, marked);
        warning_toggle(&mut ui, "选取超白")?;
        wait_status(&mut ui, "已选取超白")?;
        assert!(ui.exists(&UiSelector::ByText("显示越界警示".into())));
        assert_eq!(canvas_document_pixel(&ui, 64, 32, 27, 12)?, original);
        assert_ne!(canvas_document_pixel(&ui, 64, 32, 49, 12)?, untouched);
        click(&mut ui, "撤销")?;
        wait_status(&mut ui, "完成")?;
        assert_eq!(canvas_document_pixel(&ui, 64, 32, 27, 12)?, original);
        assert_eq!(canvas_document_pixel(&ui, 64, 32, 49, 12)?, untouched);
    }
    Ok(())
}

#[test]
fn data_panel_warning_stripes_distinguish_dark_and_bright_without_hue() -> Result<(), String> {
    let doc: Document = Document::new(Rgba32FImage::from_fn(96, 48, |x: u32, _: u32| {
        Rgba(if x < 48 {
            [-1.0, 0.0, 0.0, 1.0]
        } else {
            [1.0, 1.0, 1.1, 1.0]
        })
    }))?;
    let mut studio: Studio = Darkroom::session_with_document(1280, 800, true, doc)?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
    ui.step_frames(4)
        .map_err(|e: AutomationError| e.to_string())?;
    for name in ["文件", "数据面板", "色阶", "显示越界警示"] {
        click(&mut ui, name)?;
    }
    wait_status(&mut ui, "隐藏越界警示")?;
    let swatch =
        |x: u32, y: u32| -> Result<[u8; 4], String> { canvas_document_pixel(&ui, 96, 48, x, y) };
    assert_eq!(swatch(14, 12)?, swatch(17, 15)?);
    assert_ne!(swatch(14, 12)?, swatch(17, 9)?);
    assert_eq!(swatch(62, 12)?, swatch(65, 9)?);
    assert_ne!(swatch(62, 12)?, swatch(65, 15)?);
    Ok(())
}

#[test]
fn data_panel_warning_pools_both_signs_before_downsampling_either_axis() -> Result<(), String> {
    for (w, h) in [(8192, 64), (64, 8192)] {
        let stripes: Rgba32FImage = Rgba32FImage::from_fn(w, h, |x: u32, y: u32| {
            let i: u32 = if w > h { x } else { y };
            Rgba(match (i / 2048, i % 2) {
                (0 | 2, 0) => [-0.125, 0.5, 0.25, 1.0],
                (1 | 2, 1) => [1.25, 0.5, 0.25, 1.0],
                _ => [0.5, 0.5, 0.25, 1.0],
            })
        });
        let mut studio: Studio =
            Darkroom::session_with_document(1280, 800, true, Document::new(stripes)?)?;
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        ui.step_frames(5)
            .map_err(|e: AutomationError| e.to_string())?;
        for name in ["文件", "数据面板", "色阶"] {
            click(&mut ui, name)?;
        }
        let swatch = |app: &UiAutomator<'_>, i: u32| -> Result<[u8; 4], String> {
            let (x, y): (u32, u32) = if w > h { (i, 32) } else { (32, i) };
            canvas_document_pixel(app, w, h, x, y)
        };
        let last: [u8; 4] = swatch(&ui, 7168)?;
        click(&mut ui, "显示越界警示")?;
        wait_status(&mut ui, "隐藏越界警示")?;
        let blue: [u8; 4] = swatch(&ui, 1024)?;
        let red: [u8; 4] = swatch(&ui, 3072)?;
        let both: [u8; 4] = swatch(&ui, 5120)?;
        assert!(blue[0] < 100 && blue[2] > 205, "{w} {blue:?}");
        assert!(red[0] > 205 && red[2] < 100, "{w} {red:?}");
        assert!(
            both[0] > 165 && both[1] < 110 && both[2] > 205,
            "{w} {both:?}"
        );
        assert_eq!(swatch(&ui, 7168)?, last);
    }
    Ok(())
}

#[test]
fn coverage_preview_canvas_shows_one_unmixed_plane_and_restores_the_photo() -> Result<(), String> {
    let background: Rgba32FImage = Rgba32FImage::from_pixel(128, 64, Rgba([0.125, 0.5, 0.25, 1.0]));
    let img: Rgba32FImage = Rgba32FImage::from_fn(128, 64, |x: u32, _: u32| {
        Rgba([1.25, 0.125, -1.0, [0.75, 0.0, 0.25, 1.0][(x / 32) as usize]])
    });
    let plane = |values: [f32; 4]| -> Vec<f32> {
        (0..128 * 64).map(|i: usize| values[i % 128 / 32]).collect()
    };
    let mut doc: Document = Document::from_layers(vec![
        Layer::new("photo".into(), true, 1.0, Blend::Normal, background)?,
        Layer::new("ink".into(), false, 0.25, Blend::Normal, img)?
            .with_mask(plane([0.25, 1.0, 0.5, 0.0]), false)?,
    ])?;
    if doc.active() != 1 {
        doc.edit(Edit::Select(1))?;
    }
    doc.edit(Edit::Coverage(plane([0.0, 0.5, 1.0, 0.75]), false))?;
    for (w, h) in [(320, 568), (390, 844), (740, 360), (1280, 800)] {
        let mut studio: Studio = Darkroom::session_with_document(w, h, true, doc.clone())?;
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        ui.step_frames(5)
            .map_err(|e: AutomationError| e.to_string())?;
        for key in ["文件", "数据面板", "覆盖分析"] {
            click(&mut ui, key)?;
        }
        wait_status(&mut ui, "覆盖分析完成")?;
        let pixels = |view: &UiAutomator<'_>| -> Result<Vec<[u8; 4]>, String> {
            [16, 48, 80, 112]
                .into_iter()
                .map(|x: u32| canvas_document_pixel(view, 128, 64, x, 32))
                .collect()
        };
        let original: Vec<[u8; 4]> = pixels(&ui)?;
        let [x, y, b, c]: [f32; 4] = stack_control_bounds(&ui, "灰度查看")?;
        assert!(
            x >= 0.0 && x + b <= w as f32 && y >= 0.0 && y + c <= h as f32 - 20.0,
            "{w} {x} {y} {b} {c}"
        );
        for (key, status, weights) in [
            ("灰度查看", "灰度 · 选区", [0, 128, 255, 191]),
            ("透明度", "灰度 · 透明度", [191, 0, 64, 255]),
            ("蒙版", "灰度 · 蒙版", [64, 255, 128, 0]),
        ] {
            click(&mut ui, key)?;
            wait_status(&mut ui, status)?;
            assert_eq!(
                pixels(&ui)?,
                weights.map(|v: u8| [v, v, v, 255]),
                "{w} {key}"
            );
        }
        click(&mut ui, "对比")?;
        assert_eq!(pixels(&ui)?, original);
        click(&mut ui, "对比")?;
        assert_eq!(pixels(&ui)?[0], [64, 64, 64, 255]);
        click(&mut ui, "返回照片")?;
        assert_eq!(pixels(&ui)?, original);
        click(&mut ui, "灰度查看")?;
        wait_status(&mut ui, "灰度 · 蒙版")?;
        click(&mut ui, "收起分析")?;
        assert_eq!(pixels(&ui)?, original);
        assert!(!studio.has_unsaved_changes());
    }
    Ok(())
}

#[test]
fn coverage_preview_and_photo_agree_on_alternating_rows_and_columns() -> Result<(), String> {
    for (w, h) in [(8192, 64), (64, 8192)] {
        let pixels: Rgba32FImage = Rgba32FImage::from_pixel(w, h, Rgba([1.0, 1.0, 1.0, 1.0]));
        let mut doc: Document = Document::new(pixels)?;
        let values: Vec<f32> = (0..w * h)
            .map(|i: u32| {
                let axis: u32 = if w > h { i % w } else { i / w };
                if (axis < 4096) == axis.is_multiple_of(2) {
                    1.0
                } else {
                    0.0
                }
            })
            .collect();
        doc.edit(Edit::Coverage(values, false))?;
        let mut studio: Studio = Darkroom::session_with_document(1280, 800, true, doc)?;
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        ui.step_frames(5)
            .map_err(|e: AutomationError| e.to_string())?;
        let sample = |view: &UiAutomator<'_>, i: u32| -> Result<[u8; 4], String> {
            let (x, y): (u32, u32) = if w > h { (i, 32) } else { (32, i) };
            canvas_document_pixel(view, w, h, x, y)
        };
        for i in [2048, 6144] {
            assert_eq!(
                sample(&ui, i)?,
                [193, 193, 193, 255],
                "photo {w} stripe phase {i}"
            );
        }
        for key in ["文件", "数据面板", "覆盖分析"] {
            click(&mut ui, key)?;
        }
        wait_status(&mut ui, "覆盖分析完成")?;
        click(&mut ui, "灰度查看")?;
        wait_status(&mut ui, "灰度 · 选区")?;
        for i in [2048, 6144] {
            assert_eq!(
                sample(&ui, i)?,
                [128, 128, 128, 255],
                "proof {w} stripe phase {i}"
            );
        }
    }
    Ok(())
}

#[test]
fn coverage_preview_switches_follow_the_last_tab_before_the_worker_returns() -> Result<(), String> {
    let image: Rgba32FImage = Rgba32FImage::from_pixel(128, 64, Rgba([0.2, 0.4, 0.7, 0.5]));
    let mut doc: Document = Document::from_layers(vec![
        Layer::new("sample".into(), true, 1.0, Blend::Normal, image)?
            .with_mask(vec![0.75; 8192], false)?,
    ])?;
    doc.edit(Edit::Coverage(vec![0.25; 8192], false))?;
    let mut studio: Studio = Darkroom::session_with_document(1280, 800, true, doc)?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
    let report = |e: AutomationError| e.to_string();
    ui.step_frames(5).map_err(report)?;
    for key in ["文件", "数据面板", "覆盖分析"] {
        click(&mut ui, key)?;
    }
    wait_status(&mut ui, "覆盖分析完成")?;
    let photo: Vec<u8> = canvas_signature(&ui)?;
    click(&mut ui, "灰度查看")?;
    wait_status(&mut ui, "灰度 · 选区")?;
    let pixel = |view: &UiAutomator<'_>| canvas_document_pixel(view, 128, 64, 64, 32);
    assert_eq!(pixel(&ui)?, [64, 64, 64, 255]);
    for (last, status, expected) in [("选区", "灰度 · 选区", 64), ("蒙版", "灰度 · 蒙版", 191)]
    {
        let gates: Vec<Sender<()>> = hold_media();
        {
            let mut pending: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
            pending
                .click(&UiSelector::ByText("透明度".into()))
                .map_err(report)?;
            assert!(pending.exists(&UiSelector::ByTextContains("处理中".into())));
        }
        assert!(studio.has_unsaved_changes(), "pending Alpha before {last}");
        {
            let mut pending: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
            pending
                .click(&UiSelector::ByText(last.into()))
                .map_err(report)?;
        }
        assert!(studio.has_unsaved_changes(), "{last} must wait for Alpha");
        drop(gates);
        wait_coverage_idle(&mut studio, last)?;
        let mut settled: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        settled.step_frames(3).map_err(report)?;
        assert_eq!(
            pixel(&settled)?,
            [expected, expected, expected, 255],
            "last choice: {last}"
        );
        assert!(
            settled.exists(&UiSelector::ByTextContains(status.into())),
            "{last}"
        );
        assert!(!studio.has_unsaved_changes(), "{last}");
    }
    let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
    click(&mut ui, "返回照片")?;
    assert_eq!(canvas_signature(&ui)?, photo);
    Ok(())
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[test]
fn coverage_preview_cancels_pending_alpha_and_requests_selection_in_one_turn() -> Result<(), String>
{
    let image: Rgba32FImage = Rgba32FImage::from_pixel(128, 64, Rgba([0.2, 0.4, 0.7, 0.5]));
    let mut doc: Document = Document::from_layers(vec![
        Layer::new("sample".into(), true, 1.0, Blend::Normal, image)?
            .with_mask(vec![0.75; 8192], false)?,
    ])?;
    doc.edit(Edit::Coverage(vec![0.25; 8192], false))?;
    let mut studio: Studio = Darkroom::session_with_document(1280, 800, true, doc)?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
    ui.step_frames(5)
        .map_err(|e: AutomationError| e.to_string())?;
    for key in ["文件", "数据面板", "覆盖分析"] {
        click(&mut ui, key)?;
    }
    wait_status(&mut ui, "覆盖分析完成")?;
    let photo: Vec<u8> = canvas_signature(&ui)?;
    click(&mut ui, "灰度查看")?;
    wait_status(&mut ui, "灰度 · 选区")?;
    let pixel = |view: &UiAutomator<'_>| canvas_document_pixel(view, 128, 64, 64, 32);
    assert_eq!(pixel(&ui)?, [64, 64, 64, 255]);
    let gates: Vec<Sender<()>> = hold_media();
    {
        let mut pending: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        pending
            .click(&UiSelector::ByText("透明度".into()))
            .map_err(|e: AutomationError| e.to_string())?;
        assert!(pending.exists(&UiSelector::ByTextContains("处理中".into())));
    }
    assert!(studio.has_unsaved_changes(), "Alpha worker must be pending");
    {
        let mut pending: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        pending
            .click(&UiSelector::ByText("返回照片".into()))
            .map_err(|e: AutomationError| e.to_string())?;
    }
    assert!(
        studio.has_unsaved_changes(),
        "canceling Alpha must not release its worker"
    );
    {
        let mut pending: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        pending
            .click(&UiSelector::ByText("灰度查看".into()))
            .map_err(|e: AutomationError| e.to_string())?;
        assert!(pending.exists(&UiSelector::ByTextContains("处理中".into())));
    }
    assert!(
        studio.has_unsaved_changes(),
        "selection must wait for the canceled Alpha callback"
    );
    drop(gates);
    wait_coverage_idle(&mut studio, "cancel Alpha → 选区")?;
    let mut settled: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
    settled
        .step_frames(3)
        .map_err(|e: AutomationError| e.to_string())?;
    assert!(
        settled.exists(&UiSelector::ByTextContains("灰度 · 选区".into())),
        "final selection status missing; done={} processing={}",
        settled.exists(&UiSelector::ByTextContains("完成".into())),
        settled.exists(&UiSelector::ByTextContains("处理中".into()))
    );
    assert_eq!(pixel(&settled)?, [64, 64, 64, 255]);
    assert!(settled.exists(&UiSelector::ByText("选区 · 全分辨率".into())));
    assert!(!studio.has_unsaved_changes());
    let mut controls: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
    click(&mut controls, "对比")?;
    assert_eq!(canvas_signature(&controls)?, photo);
    assert!(controls.exists(&UiSelector::ByTextContains("原图对比中 · 灰度暂停".into())));
    click(&mut controls, "对比")?;
    assert_eq!(pixel(&controls)?, [64, 64, 64, 255]);
    click(&mut controls, "返回照片")?;
    assert_eq!(canvas_signature(&controls)?, photo);
    assert!(controls.exists(&UiSelector::ByTextContains("完成".into())));
    assert!(!studio.has_unsaved_changes());
    Ok(())
}

fn coverage_preview_burst(first: &str, last: &str, expected: &str) -> Result<(), String> {
    let image: Rgba32FImage = Rgba32FImage::from_pixel(128, 64, Rgba([0.2, 0.4, 0.7, 0.5]));
    let mut doc: Document = Document::new(image)?;
    doc.edit(Edit::Coverage(vec![0.25; 8192], false))?;
    let mut studio: Studio = Darkroom::session_with_document(1280, 800, true, doc)?;
    let report = |e: AutomationError| e.to_string();
    let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
    ui.step_frames(5).map_err(report)?;
    for key in ["文件", "数据面板", "覆盖分析"] {
        click(&mut ui, key)?;
    }
    wait_status(&mut ui, "覆盖分析完成")?;
    let photo: Vec<u8> = canvas_signature(&ui)?;
    if first != "灰度查看" {
        click(&mut ui, "灰度查看")?;
        wait_status(&mut ui, "灰度 · 选区")?;
    }
    let gates: Vec<Sender<()>> = hold_media();
    ui.click(&UiSelector::ByText(first.into()))
        .map_err(report)?;
    assert!(ui.exists(&UiSelector::ByTextContains("处理中".into())));
    ui.click(&UiSelector::ByText(last.into())).map_err(report)?;
    assert!(
        studio.has_unsaved_changes(),
        "{first} → {last}: worker must remain pending"
    );
    drop(gates);
    wait_coverage_idle(&mut studio, &format!("{first} → {last}"))?;
    assert!(!studio.has_unsaved_changes(), "{first} → {last}");
    let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
    ui.step_frames(3).map_err(report)?;
    assert!(
        ui.exists(&UiSelector::ByTextContains(expected.into())),
        "{first} → {last}: {expected}"
    );
    if last == "透明度" {
        assert_eq!(
            canvas_document_pixel(&ui, 128, 64, 64, 32)?,
            [128, 128, 128, 255]
        );
        assert!(ui.exists(&UiSelector::ByText("原始 Alpha · 图层可见".into())));
    } else {
        assert_eq!(canvas_signature(&ui)?, photo);
    }
    Ok(())
}

#[test]
fn coverage_preview_first_request_can_switch_to_alpha() -> Result<(), String> {
    coverage_preview_burst("灰度查看", "透明度", "灰度 · 透明度")
}

#[test]
fn coverage_preview_repeated_request_keeps_its_target() -> Result<(), String> {
    coverage_preview_burst("透明度", "透明度", "灰度 · 透明度")
}

#[test]
fn coverage_preview_drops_pending_results_after_exit() -> Result<(), String> {
    for (exit, expected) in [
        ("返回照片", "灰度查看"),
        ("收起分析", "覆盖分析"),
        ("蒙版", "当前图层没有蒙版"),
        ("色阶", "色阶"),
    ] {
        coverage_preview_burst("透明度", exit, expected)?;
    }
    Ok(())
}

#[test]
fn coverage_preview_exits_on_absence_navigation_and_undo() -> Result<(), String> {
    let mut doc: Document = Document::new(Rgba32FImage::from_pixel(
        128,
        64,
        Rgba([0.5, 0.25, 0.125, 0.5]),
    ))?;
    doc.edit(Edit::Coverage(vec![0.0; 8192], false))?;
    let mut studio: Studio = Darkroom::session_with_document(1280, 800, true, doc)?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
    ui.step_frames(5)
        .map_err(|e: AutomationError| e.to_string())?;
    for key in ["文件", "数据面板", "覆盖分析"] {
        click(&mut ui, key)?;
    }
    wait_status(&mut ui, "覆盖分析完成")?;
    let photo: Vec<u8> = canvas_signature(&ui)?;
    for exit in ["蒙版", "色阶"] {
        click(&mut ui, "灰度查看")?;
        wait_status(&mut ui, "灰度 · 选区")?;
        assert_eq!(canvas_document_pixel(&ui, 128, 64, 64, 32)?, [0, 0, 0, 255]);
        click(&mut ui, exit)?;
        assert_eq!(canvas_signature(&ui)?, photo);
        if exit == "蒙版" {
            assert!(!ui.exists(&UiSelector::ByText("灰度查看".into())));
            assert!(ui.exists(&UiSelector::ByText("当前图层没有蒙版".into())));
            click(&mut ui, "选区")?;
        } else {
            click(&mut ui, "文档")?;
        }
        assert_eq!(canvas_signature(&ui)?, photo);
    }
    click(&mut ui, "灰度查看")?;
    wait_status(&mut ui, "灰度 · 选区")?;
    click(&mut ui, "撤销")?;
    wait_status(&mut ui, "完成")?;
    assert!(ui.exists(&UiSelector::ByText("覆盖分析".into())));
    assert!(!ui.exists(&UiSelector::ByText("返回照片".into())));
    assert_ne!(canvas_document_pixel(&ui, 128, 64, 64, 32)?, [0, 0, 0, 255]);
    click(&mut ui, "重做")?;
    wait_status(&mut ui, "完成")?;
    assert_eq!(canvas_signature(&ui)?, photo);
    Ok(())
}

#[test]
fn plane_metrics_panel_switches_channels_without_an_edit_at_four_sizes() -> Result<(), String> {
    let img: Rgba32FImage = Rgba32FImage::from_fn(4, 2, |x: u32, y: u32| {
        Rgba([0.125, 0.5, 0.25, if x == y { 1.0 } else { 0.0 }])
    });
    let layer: Layer = Layer::new("ink".into(), true, 0.5, Blend::Normal, img)?
        .with_mask(vec![0.0, 0.25, 0.5, 0.0, 0.0, 0.0, 0.25, 0.0], false)?;
    let mut doc: Document = Document::from_layers(vec![layer])?;
    doc.edit(Edit::Coverage(
        vec![0.0, 0.0, 0.5, 0.0, 0.0, 0.0, 0.0, 0.5],
        false,
    ))?;
    for (w, h) in [(320, 568), (390, 844), (740, 360), (1280, 800)] {
        let mut studio: Studio = Darkroom::session_with_document(w, h, true, doc.clone())?;
        {
            let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
            ui.step_frames(5)
                .map_err(|e: AutomationError| e.to_string())?;
            for text in ["文件", "数据面板"] {
                click(&mut ui, text)?;
            }
            let original: [u8; 4] = canvas_document_pixel(&ui, 4, 2, 1, 0)?;
            click(&mut ui, "覆盖分析")?;
            wait_status(&mut ui, "覆盖分析完成")?;
            for text in ["选区", "透明度", "蒙版", "导出 CSV", "收起分析"] {
                let [x, y, b, c]: [f32; 4] = stack_control_bounds(&ui, text)?;
                assert!(
                    x >= 0.0
                        && y >= 0.0
                        && b > 0.0
                        && c > 0.0
                        && x + b <= w as f32
                        && y + c <= h as f32 - 20.0,
                    "{w} {text}: {x} {y} {b} {c}"
                );
            }
            for (name, values) in [
                (
                    "选区",
                    [
                        "1.00 px",
                        "12.50%",
                        "2, 0  ·  2 × 2",
                        "2.50, 0.50",
                        "6 / 2 / 0",
                    ],
                ),
                (
                    "透明度",
                    [
                        "2.00 px",
                        "25.00%",
                        "0, 0  ·  2 × 2",
                        "0.50, 0.50",
                        "6 / 0 / 2",
                    ],
                ),
                (
                    "蒙版",
                    [
                        "1.00 px",
                        "12.50%",
                        "1, 0  ·  2 × 2",
                        "1.75, 0.25",
                        "5 / 3 / 0",
                    ],
                ),
            ] {
                click(&mut ui, name)?;
                for value in values {
                    assert!(
                        ui.exists(&UiSelector::ByText(value.into())),
                        "{w} {name} missing {value}"
                    );
                }
            }
            assert!(ui.exists(&UiSelector::ByTextContains("已停用".into())));
            click(&mut ui, "收起分析")?;
            assert!(ui.exists(&UiSelector::ByText("区域测光".into())));
            assert_eq!(canvas_document_pixel(&ui, 4, 2, 1, 0)?, original);
        }
        assert!(!studio.has_unsaved_changes());
    }
    Ok(())
}

#[test]
fn plane_metrics_reset_after_edit_and_undo_and_distinguish_an_empty_plane() -> Result<(), String> {
    let mut doc: Document =
        Document::new(Rgba32FImage::from_pixel(8, 4, Rgba([0.5, 0.0, 1.0, 1.0])))?;
    doc.edit(Edit::Coverage(vec![0.0; 32], false))?;
    let mut studio: Studio = Darkroom::session_with_document(390, 844, true, doc)?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
    ui.step_frames(5)
        .map_err(|e: AutomationError| e.to_string())?;
    for key in ["文件", "数据面板", "覆盖分析"] {
        click(&mut ui, key)?;
    }
    wait_status(&mut ui, "覆盖分析完成")?;
    assert!(ui.exists(&UiSelector::ByText("权重全为零，无外接框或重心".into())));
    assert!(ui.exists(&UiSelector::ByText("32 / 0 / 0".into())));
    assert!(!ui.exists(&UiSelector::ByText("加权重心".into())));
    click(&mut ui, "蒙版")?;
    assert!(ui.exists(&UiSelector::ByText("当前图层没有蒙版".into())));
    for key in ["色阶", "取消选区"] {
        click(&mut ui, key)?;
    }
    wait_status(&mut ui, "完成")?;
    click(&mut ui, "文档")?;
    assert!(!ui.exists(&UiSelector::ByText("导出 CSV".into())));
    click(&mut ui, "覆盖分析")?;
    wait_status(&mut ui, "覆盖分析完成")?;
    assert!(ui.exists(&UiSelector::ByText("32.00 px".into())));
    click(&mut ui, "选区")?;
    assert!(ui.exists(&UiSelector::ByText("没有选区".into())));
    click(&mut ui, "撤销")?;
    wait_status(&mut ui, "完成")?;
    assert!(!ui.exists(&UiSelector::ByText("导出 CSV".into())));
    click(&mut ui, "覆盖分析")?;
    wait_status(&mut ui, "覆盖分析完成")?;
    assert!(ui.exists(&UiSelector::ByText("32 / 0 / 0".into())));
    Ok(())
}

fn open_light_meter(ui: &mut UiAutomator<'_>) -> Result<(), String> {
    for name in ["文件", "数据面板", "区域测光"] {
        click(ui, name)?;
    }
    wait_status(ui, "测光完成")
}

#[test]
fn data_panel_exposure_trials_balance_middle_gray_and_protect_rgb_highlights() -> Result<(), String>
{
    let image: Rgba32FImage = Rgba32FImage::from_fn(64, 32, |x: u32, _: u32| {
        let y: f32 = if x < 4 { 0.5 } else { 0.22 / 15.0 };
        Rgba([y, y, y, 1.0])
    });
    for (width, height) in [(1280, 800), (390, 844), (320, 568), (740, 360)] {
        let mut studio: Studio =
            Darkroom::session_with_document(width, height, true, Document::new(image.clone())?)?;
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        let report = |e: AutomationError| e.to_string();
        ui.step_frames(4).map_err(report)?;
        let sample = |ui: &UiAutomator<'_>| canvas_document_pixel(ui, 64, 32, 32, 16);
        let original: [u8; 4] = sample(&ui)?;
        open_light_meter(&mut ui)?;
        assert!(ui.exists(&UiSelector::ByText("RGB 高光余量".into())));
        for (action, ev, y) in [
            ("中灰 +2.00 EV", "+2.00", 69),
            ("保高光 +1.00 EV", "+1.00", 48),
        ] {
            let target: UiSelector = UiSelector::ByText(action.into());
            ui.scroll_to_node(&target).map_err(report)?;
            ui.step_frames(3).map_err(report)?;
            let [x, top, w, h]: [f32; 4] = stack_control_bounds(&ui, action)?;
            assert!(
                x >= 0.0 && top >= 0.0 && x + w <= width as f32 && top + h <= height as f32 - 20.0
            );
            click(&mut ui, action)?;
            wait_status(&mut ui, "低分辨率试调")?;
            verify_slider_row(&ui, "曝光", ev)?;
            let trial: [u8; 4] = sample(&ui)?;
            assert!(trial[0].abs_diff(y) <= 1, "{action} at {width}: {trial:?}");
            assert_eq!(trial, [trial[0], trial[0], trial[0], 255]);
            assert!(studio.has_unsaved_changes());
            ui = UiAutomator::new(studio.get_mut_app());
            if ev == "+2.00" {
                click(&mut ui, "复原")?;
                assert_eq!(sample(&ui)?, original);
                assert!(!studio.has_unsaved_changes());
                ui = UiAutomator::new(studio.get_mut_app());
                for name in ["文件", "数据面板"] {
                    click(&mut ui, name)?;
                }
            } else {
                click(&mut ui, "应用")?;
                wait_status(&mut ui, "完成")?;
                assert_eq!(sample(&ui)?, trial);
                click(&mut ui, "撤销")?;
                wait_status(&mut ui, "完成")?;
                assert_eq!(sample(&ui)?, original);
            }
        }
    }
    Ok(())
}

#[test]
fn data_panel_exposure_uses_current_scope_and_preserves_unrelated_controls() -> Result<(), String> {
    let image: Rgba32FImage = Rgba32FImage::from_fn(64, 32, |x: u32, _: u32| match x {
        0..=31 => Rgba([0.09, 0.09, 0.09, 1.0]),
        32..=62 => Rgba([0.27, 0.27, 0.27, 1.0]),
        _ => Rgba([200.0, 0.0, 0.0, 0.0]),
    });
    let mut doc: Document = Document::new(image)?;
    doc.edit(Edit::Rect(0, 0, 32, 32))?;
    let mut studio: Studio = Darkroom::session_with_document(1280, 800, true, doc)?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
    ui.step_frames(4)
        .map_err(|e: AutomationError| e.to_string())?;
    let outside: [u8; 4] = canvas_document_pixel(&ui, 64, 32, 48, 16)?;
    click(&mut ui, "高感降噪")?;
    verify_slider_row(&ui, "降噪", "+0.20")?;
    click(&mut ui, "试调")?;
    wait_status(&mut ui, "低分辨率试调")?;
    open_light_meter(&mut ui)?;
    assert!(ui.exists(&UiSelector::ByText("中灰 +1.00 EV".into())));
    assert!(!ui.exists(&UiSelector::ByTextContains("保高光 ".into())));
    click(&mut ui, "全图读数")?;
    assert!(ui.exists(&UiSelector::ByText("中灰 +0.01 EV".into())));
    assert!(!ui.exists(&UiSelector::ByText("中灰 +1.00 EV".into())));
    click(&mut ui, "选区读数")?;
    click(&mut ui, "中灰 +1.00 EV")?;
    wait_status(&mut ui, "低分辨率试调")?;
    for (name, value) in [("曝光", "+1.00"), ("降噪", "+0.20"), ("色彩降噪", "+0.65")] {
        verify_slider_row(&ui, name, value)?;
    }
    assert_eq!(canvas_document_pixel(&ui, 64, 32, 48, 16)?, outside);
    click(&mut ui, "应用")?;
    wait_status(&mut ui, "完成")?;
    assert_eq!(canvas_document_pixel(&ui, 64, 32, 48, 16)?, outside);
    Ok(())
}

#[test]
fn data_panel_exposure_excludes_hidden_peaks_and_declines_unreachable_targets() -> Result<(), String>
{
    for (pixel, expected) in [
        ([0.0, 0.0, 0.0, 1.0], "平均亮度须为正"),
        ([0.001, 0.001, 0.001, 1.0], "超出曝光调节范围"),
        ([64.0, 64.0, 64.0, 1.0], "超出曝光调节范围"),
        ([0.0, 0.0, 2.0, 1.0], "保高光 -1.00 EV"),
    ] {
        let mut image: Rgba32FImage = Rgba32FImage::from_pixel(8, 8, Rgba(pixel));
        image.put_pixel(5, 5, Rgba([60.0, 60.0, 60.0, 0.0]));
        let mut studio: Studio =
            Darkroom::session_with_document(1280, 800, true, Document::new(image)?)?;
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        ui.step_frames(4)
            .map_err(|e: AutomationError| e.to_string())?;
        open_light_meter(&mut ui)?;
        assert!(
            ui.exists(&UiSelector::ByText(expected.into())),
            "{pixel:?}: {expected}"
        );
        if pixel[2] == 2.0 {
            click(&mut ui, expected)?;
            wait_status(&mut ui, "低分辨率试调")?;
            verify_slider_row(&ui, "曝光", "-1.00")?;
        } else {
            assert!(!ui.exists(&UiSelector::ByTextContains("中灰 ".into())));
            assert!(!ui.exists(&UiSelector::ByTextContains("保高光 ".into())));
            assert!(!studio.has_unsaved_changes());
        }
    }
    Ok(())
}

#[test]
fn data_panel_exposure_keeps_the_applied_peak_below_the_overrange_warning() -> Result<(), String> {
    let mut image: Rgba32FImage = Rgba32FImage::from_pixel(16, 16, Rgba([0.04, 0.04, 0.04, 1.0]));
    image.put_pixel(7, 3, Rgba([8.15, 0.08, 0.14, 1.0]));
    let mut studio: Studio =
        Darkroom::session_with_document(1280, 800, true, Document::new(image)?)?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
    ui.step_frames(4)
        .map_err(|e: AutomationError| e.to_string())?;
    open_light_meter(&mut ui)?;
    click(&mut ui, "保高光 -3.03 EV")?;
    wait_status(&mut ui, "低分辨率试调")?;
    click(&mut ui, "应用")?;
    wait_status(&mut ui, "完成")?;
    for name in ["文件", "数据面板", "色阶"] {
        click(&mut ui, name)?;
    }
    assert!(ui.exists(&UiSelector::ByText("R   0 / 0".into())));
    assert!(!ui.exists(&UiSelector::ByText("选取超白".into())));
    Ok(())
}

#[test]
fn data_panel_exposure_allows_metering_but_not_editing_an_invisible_layer() -> Result<(), String> {
    for hide in [Edit::Toggle, Edit::Opacity(0.0)] {
        let mut doc: Document = Document::new(Rgba32FImage::from_pixel(
            16,
            16,
            Rgba([0.09, 0.09, 0.09, 1.0]),
        ))?;
        doc.edit(Edit::Duplicate)?;
        doc.edit(hide)?;
        let mut studio: Studio = Darkroom::session_with_document(1280, 800, true, doc)?;
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        ui.step_frames(4)
            .map_err(|e: AutomationError| e.to_string())?;
        open_light_meter(&mut ui)?;
        assert!(ui.exists(&UiSelector::ByText("-1.00 EV".into())));
        assert!(ui.exists(&UiSelector::ByText("RGB 高光余量".into())));
        assert!(!ui.exists(&UiSelector::ByText("中灰 +1.00 EV".into())));
        assert!(ui.exists(&UiSelector::ByText("请选择可见图层再试调".into())));
        assert!(!studio.has_unsaved_changes());
    }
    Ok(())
}

#[test]
fn data_panel_meters_the_committed_photo_and_feathered_selection_at_all_sizes() -> Result<(), String>
{
    let base: Rgba32FImage = Rgba32FImage::from_fn(12, 6, |x: u32, _: u32| {
        let (v, a): (f32, f32) =
            [(0.0, 0.5), (0.54, 1.0), (0.18, 1.0), (4.0, 0.0)][(x / 3) as usize];
        Rgba([v, v, v, a])
    });
    let mut doc: Document = Document::new(base)?;
    doc.edit(Edit::Coverage(
        (0..72)
            .map(|i: usize| [0.5, 0.5, 0.0, 1.0][i % 12 / 3])
            .collect(),
        false,
    ))?;
    for (width, height) in [(1280, 800), (390, 844), (320, 568), (740, 360)] {
        let mut studio: Studio = Darkroom::session_with_document(width, height, true, doc.clone())?;
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        ui.step_frames(5)
            .map_err(|e: AutomationError| e.to_string())?;
        for text in ["文件", "数据面板"] {
            click(&mut ui, text)?;
        }
        let original: [u8; 4] = canvas_document_pixel(&ui, 4, 2, 1, 0)?;
        let check = |ui: &UiAutomator<'_>, action: &str| -> Result<(), String> {
            let [x, y, w, h]: [f32; 4] = stack_control_bounds(ui, action)?;
            assert!(
                x >= 0.0
                    && y >= 0.0
                    && w > 0.0
                    && h > 0.0
                    && x + w <= width as f32
                    && y + h <= height as f32 - 20.0,
                "{action} at {x} {y} {w} {h} on {width}"
            );
            Ok(())
        };
        check(&ui, "区域测光")?;
        click(&mut ui, "区域测光")?;
        wait_status(&mut ui, "测光完成")?;
        for value in [
            "选区 · 线性合成",
            "36 · 13.50 px",
            "0.3600",
            "+1.00 EV",
            "+0.32 EV",
            "Y   0.3600  /  0.2546",
            "B   0.0000  →  0.5400",
        ] {
            assert!(
                ui.exists(&UiSelector::ByText(value.into())),
                "{width} missing {value}"
            );
        }
        assert_eq!(canvas_document_pixel(&ui, 4, 2, 1, 0)?, original);
        for action in ["全图读数", "选区读数", "收起测光"] {
            check(&ui, action)?;
        }
        click(&mut ui, "全图读数")?;
        for value in ["全图 · 线性合成", "54 · 45.00 px", "0.2880", "+0.68 EV"] {
            assert!(
                ui.exists(&UiSelector::ByText(value.into())),
                "{width} missing {value}"
            );
        }
        click(&mut ui, "选区读数")?;
        assert!(ui.exists(&UiSelector::ByText("0.3600".into())));
        click(&mut ui, "收起测光")?;
        assert!(ui.exists(&UiSelector::ByText("区域测光".into())));
        assert_eq!(canvas_document_pixel(&ui, 4, 2, 1, 0)?, original);
    }
    Ok(())
}

#[test]
fn data_panel_meter_clears_after_edits_and_undo_and_handles_invisible_or_dark_regions()
-> Result<(), String> {
    let mut image: Rgba32FImage = Rgba32FImage::from_pixel(6, 2, Rgba([-0.25, -0.25, -0.25, 1.0]));
    image.put_pixel(1, 0, Rgba([900.0, 2.0, 3.0, 0.0]));
    let mut doc: Document = Document::new(image)?;
    doc.edit(Edit::Rect(1, 0, 1, 1))?;
    let mut studio: Studio = Darkroom::session_with_document(390, 844, true, doc)?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
    ui.step_frames(5)
        .map_err(|e: AutomationError| e.to_string())?;
    for name in ["文件", "数据面板", "区域测光"] {
        click(&mut ui, name)?;
    }
    wait_status(&mut ui, "测光完成")?;
    assert!(ui.exists(&UiSelector::ByText("范围内没有可测的可见像素".into())));
    assert!(!ui.exists(&UiSelector::ByText("相对 18% 灰".into())));
    click(&mut ui, "全图读数")?;
    for value in ["-0.2500", "—", "11 · 11.00 px", "G   -0.2500  /  0.0000"] {
        assert!(
            ui.exists(&UiSelector::ByText(value.into())),
            "missing {value}"
        );
    }
    for text in ["色阶", "取消选区"] {
        click(&mut ui, text)?;
    }
    wait_status(&mut ui, "完成")?;
    click(&mut ui, "文档")?;
    assert!(!ui.exists(&UiSelector::ByText("收起测光".into())));
    click(&mut ui, "区域测光")?;
    wait_status(&mut ui, "测光完成")?;
    assert!(!ui.exists(&UiSelector::ByText("选区读数".into())));
    assert!(ui.exists(&UiSelector::ByText("全图 · 线性合成".into())));
    click(&mut ui, "撤销")?;
    wait_status(&mut ui, "完成")?;
    assert!(!ui.exists(&UiSelector::ByText("收起测光".into())));
    click(&mut ui, "区域测光")?;
    wait_status(&mut ui, "测光完成")?;
    assert!(ui.exists(&UiSelector::ByText("选区 · 线性合成".into())));
    assert!(ui.exists(&UiSelector::ByText("范围内没有可测的可见像素".into())));
    Ok(())
}

#[test]
fn data_panel_separates_linear_excursions_from_srgb_endpoints_at_all_sizes() -> Result<(), String> {
    let mut image: Rgba32FImage = Rgba32FImage::from_pixel(4, 2, Rgba([1.0, 0.0, 0.25, 1.0]));
    image.put_pixel(0, 0, Rgba([2.0, -0.5, -0.25, 0.5]));
    image.put_pixel(2, 1, Rgba([1.5, 0.0, 3.0, 1.0]));
    image.put_pixel(2, 0, Rgba([4.0, -5.0, 2.0, 0.0]));
    for (width, height) in [(1280, 800), (390, 844), (320, 568), (740, 360)] {
        let mut studio: Studio =
            Darkroom::session_with_document(width, height, true, Document::new(image.clone())?)?;
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        let report = |e: AutomationError| e.to_string();
        ui.step_frames(4).map_err(report)?;
        for name in ["文件", "数据面板", "色阶"] {
            click(&mut ui, name)?;
        }
        for value in [
            "7 / 8",
            "全图 · 线性 RGB",
            "低于 0",
            "高于 1",
            "1 · 14.29%",
            "2 · 28.57%",
            "R   0 / 2",
            "G   1 / 0",
            "B   1 / 1",
            "R  255 · 255 · 255",
        ] {
            assert!(
                ui.exists(&UiSelector::ByText(value.into())),
                "{width} missing {value}"
            );
        }
        for name in ["选取负值", "选取超白"] {
            let target: UiSelector = UiSelector::ByText(name.into());
            ui.scroll_to_node(&target).map_err(report)?;
            ui.step_frames(4).map_err(report)?;
            let [x, y, w, h]: [f32; 4] = stack_control_bounds(&ui, name)?;
            assert!(
                w > 0.0
                    && h > 0.0
                    && x >= 0.0
                    && y >= 0.0
                    && x + w <= width as f32
                    && y + h <= height as f32 - 20.0,
                "{width} {name}: {x},{y},{w},{h}"
            );
        }
        assert!(!studio.has_unsaved_changes());
    }
    Ok(())
}

#[test]
fn data_panel_intersects_a_soft_selection_on_the_composite_and_undo_restores_it()
-> Result<(), String> {
    let base: Rgba32FImage = Rgba32FImage::from_pixel(12, 6, Rgba([0.25, 0.25, 0.25, 1.0]));
    let top: Rgba32FImage = Rgba32FImage::from_fn(12, 6, |x: u32, y: u32| match (x / 3, y / 3) {
        (0, 0) => Rgba([2.0, 0.25, 0.25, 1.0]),
        (2, 1) => Rgba([0.25, 0.25, 3.0, 1.0]),
        (1, 0) => Rgba([1.1, 0.25, 0.25, 1.0]),
        (3, 0) => Rgba([0.25, -1.25, 0.25, 1.0]),
        _ => Rgba([0.25, 0.25, 0.25, 1.0]),
    });
    let mut doc: Document = Document::from_layers(vec![
        Layer::new("base".into(), true, 1.0, Blend::Normal, base)?,
        Layer::new("lights".into(), true, 0.5, Blend::Normal, top)?,
    ])?;
    doc.edit(Edit::Coverage(
        (0..72)
            .map(|i: usize| [0.0, 1.0, 0.0, 0.75, 0.0, 0.0, 0.25, 1.0][(i / 36) * 4 + i % 12 / 3])
            .collect(),
        false,
    ))?;
    for (width, height) in [(1280, 800), (320, 568), (740, 360)] {
        let mut studio: Studio = Darkroom::session_with_document(width, height, true, doc.clone())?;
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        let report = |e: AutomationError| e.to_string();
        ui.step_frames(5).map_err(report)?;
        for name in ["文件", "数据面板", "色阶"] {
            click(&mut ui, name)?;
        }
        for value in [
            "72 / 72",
            "选区内 · 线性 RGB",
            "9 · 25.00%",
            "R   0 / 0",
            "G   9 / 0",
            "B   0 / 9",
            "与选区相交 · 保留羽化",
        ] {
            assert!(
                ui.exists(&UiSelector::ByText(value.into())),
                "{width} missing {value}"
            );
        }
        for (action, done, x, y, other_x, other_y) in [
            ("选取超白", "已选取超白", 2, 1, 3, 0),
            ("选取负值", "已选取负值", 3, 0, 2, 1),
        ] {
            let mut before: Vec<[u8; 4]> = Vec::new();
            for index in 0..8 {
                before.push(canvas_document_pixel(&ui, 4, 2, index % 4, index / 4)?);
            }
            let retained: [u8; 4] = canvas_document_pixel(&ui, 4, 2, x, y)?;
            let outside: [u8; 4] = canvas_document_pixel(&ui, 4, 2, 0, 0)?;
            let other: [u8; 4] = canvas_document_pixel(&ui, 4, 2, other_x, other_y)?;
            ui.scroll_to_node(&UiSelector::ByText(action.into()))
                .map_err(report)?;
            ui.step_frames(4).map_err(report)?;
            click(&mut ui, action)?;
            wait_status(&mut ui, done)?;
            assert!(ui.exists(&UiSelector::ByText("9 · 100.00%".into())));
            assert!(ui.exists(&UiSelector::ByText("72 / 72".into())));
            assert_eq!(canvas_document_pixel(&ui, 4, 2, x, y)?, retained);
            assert_eq!(canvas_document_pixel(&ui, 4, 2, 0, 0)?, outside);
            assert!(canvas_document_pixel(&ui, 4, 2, other_x, other_y)?[0] < other[0]);
            ui.scroll_to_node(&UiSelector::ByText(action.into()))
                .map_err(report)?;
            click(&mut ui, action)?;
            wait_status(&mut ui, "选区未变化")?;
            click(&mut ui, "撤销")?;
            wait_status(&mut ui, "完成")?;
            for index in 0..8 {
                assert_eq!(
                    canvas_document_pixel(&ui, 4, 2, index % 4, index / 4)?,
                    before[index as usize]
                );
            }
            assert!(ui.exists(&UiSelector::ByText("9 · 25.00%".into())));
        }
    }
    Ok(())
}

#[test]
fn data_panel_recovers_empty_scope_and_never_rounds_a_real_excursion_to_zero() -> Result<(), String>
{
    let mut image: Rgba32FImage = Rgba32FImage::from_pixel(256, 128, Rgba([1.0, 1.0, 0.0, 1.0]));
    image.put_pixel(254, 2, Rgba([1.0001, 1.0, 0.0, 1.0]));
    image.put_pixel(255, 127, Rgba([3.0, -1.0, 2.0, 0.0]));
    let mut doc: Document = Document::new(image)?;
    doc.edit(Edit::Rect(255, 127, 1, 1))?;
    for (width, height) in [(1280, 800), (320, 568), (740, 360)] {
        let mut studio: Studio = Darkroom::session_with_document(width, height, true, doc.clone())?;
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        let report = |e: AutomationError| e.to_string();
        ui.step_frames(4).map_err(report)?;
        for name in ["文件", "数据面板", "色阶"] {
            click(&mut ui, name)?;
        }
        assert!(ui.exists(&UiSelector::ByText("范围内没有可测的可见像素".into())));
        assert!(!ui.exists(&UiSelector::ByText("显示越界警示".into())));
        assert!(!ui.exists(&UiSelector::ByText("选取超白".into())));
        for (name, status) in [("取消选区", "完成"), ("选取超白", "已选取超白")] {
            ui.scroll_to_node(&UiSelector::ByText(name.into()))
                .map_err(report)?;
            ui.step_frames(4).map_err(report)?;
            click(&mut ui, name)?;
            wait_status(&mut ui, status)?;
            assert!(ui.exists(&UiSelector::ByText("32767 / 32768".into())));
            assert!(!ui.exists(&UiSelector::ByText("选取负值".into())));
            assert!(
                ui.exists(&UiSelector::ByText(
                    if name == "取消选区" {
                        "1 · <0.01%"
                    } else {
                        "1 · 100.00%"
                    }
                    .into()
                ))
            );
        }
        click(&mut ui, "撤销")?;
        wait_status(&mut ui, "完成")?;
        assert!(ui.exists(&UiSelector::ByText("全图 · 线性 RGB".into())));
        assert!(ui.exists(&UiSelector::ByText("1 · <0.01%".into())));
    }
    Ok(())
}

#[test]
fn data_panel_distinguishes_nearly_all_pixels_from_all_pixels() -> Result<(), String> {
    let mut image: Rgba32FImage = Rgba32FImage::from_pixel(128, 128, Rgba([1.5, -0.5, 0.0, 1.0]));
    image.put_pixel(127, 127, Rgba([1.0, -0.5, 0.0, 1.0]));
    let mut studio: Studio =
        Darkroom::session_with_document(1280, 800, true, Document::new(image)?)?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
    ui.step_frames(4)
        .map_err(|e: AutomationError| e.to_string())?;
    for name in ["文件", "数据面板", "色阶"] {
        click(&mut ui, name)?;
    }
    assert!(ui.exists(&UiSelector::ByText("16383 · >99.99%".into())));
    assert!(ui.exists(&UiSelector::ByText("16384 · 100.00%".into())));
    Ok(())
}

#[test]
fn data_panel_counts_only_visible_composite_pixels_and_keeps_highlights() -> Result<(), String> {
    let mut image: Rgba32FImage = Rgba32FImage::from_pixel(4, 2, Rgba([0.0, 0.0, 0.0, 0.0]));
    image.put_pixel(2, 0, Rgba([1.75, 0.5, 0.0, 1.0]));
    image.put_pixel(1, 1, Rgba([0.0, 0.5, 1.0, 0.25]));
    for (width, height) in [(1280, 800), (390, 844), (320, 568), (740, 360)] {
        let mut studio: Studio =
            Darkroom::session_with_document(width, height, true, Document::new(image.clone())?)?;
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        let report = |e: AutomationError| e.to_string();
        ui.step_frames(3).map_err(report)?;
        for name in ["文件", "数据面板", "色阶"] {
            let b = ui
                .query(&UiSelector::ByText(name.into()))
                .map_err(report)?
                .get_screen_bounds();
            assert!(
                b.get_width() > 0.0
                    && b.get_x() >= 0.0
                    && b.get_x() + b.get_width() <= width as f32
                    && b.get_y() + b.get_height() <= height as f32 - 20.0,
                "{width} {name} {b:?}"
            );
            click(&mut ui, name)?;
        }
        for name in [
            "2 / 8",
            "R  0 · 0 · 255",
            "G  188 · 188 · 188",
            "B  0 · 0 · 255",
        ] {
            assert!(
                ui.exists(&UiSelector::ByText(name.into())),
                "{width} {name}"
            );
        }
        assert!(!studio.has_unsaved_changes());
    }
    Ok(())
}

fn verify_slider_row(ui: &UiAutomator<'_>, control: &str, value: &str) -> Result<(), String> {
    let row = |text: &str| -> Result<f32, String> {
        let bounds = ui
            .query(&UiSelector::ByText(text.into()))
            .map_err(|e: AutomationError| e.to_string())?
            .get_screen_bounds();
        Ok(bounds.get_y() + bounds.get_height() * 0.5)
    };
    assert!(
        (row(control)? - row(value)?).abs() < 2.0,
        "{control} must show {value}"
    );
    Ok(())
}

fn sample_gray_card(ui: &mut UiAutomator<'_>) -> Result<(), String> {
    let report = |e: AutomationError| e.to_string();
    for action in ["文件", "数据面板", "取样"] {
        click(ui, action)?;
    }
    let rect = ui
        .query(&UiSelector::ByA11yLabel("影像画布".into()))
        .map_err(report)?
        .get_screen_bounds();
    ui.click_at(
        rect.get_x() + rect.get_width() * 0.5,
        rect.get_y() + rect.get_height() * 0.5,
    )
    .map_err(report)?;
    ui.step_frames(4).map_err(report)?;
    let button: UiSelector = UiSelector::ByText("灰卡白平衡".into());
    ui.scroll_to_node(&button).map_err(report)?;
    ui.step_frames(3).map_err(report)?;
    click(ui, "灰卡白平衡")
}

fn photo_pixels(ui: &UiAutomator<'_>) -> Result<Vec<u8>, String> {
    let (width, height, frame): (u32, u32, Vec<u8>) =
        ui.capture_rgba_snapshot().ok_or("no frame")?;
    let node = ui
        .query(&UiSelector::ByA11yLabel("影像画布".into()))
        .map_err(|e: AutomationError| e.to_string())?;
    let bounds = node.get_layout_constraints().get_physical_bounds();
    let left: u32 = bounds.get_x().ceil() as u32;
    let top: u32 = bounds.get_y().ceil() as u32;
    let right: u32 = (bounds.get_x() + bounds.get_width()).floor() as u32;
    let bottom: u32 = (bounds.get_y() + bounds.get_height()).floor() as u32;
    assert!(left < right && right <= width && top < bottom && bottom <= height);
    let mut output: Vec<u8> = Vec::new();
    for y in top..bottom {
        output.extend_from_slice(
            &frame[((y * width + left) * 4) as usize..((y * width + right) * 4) as usize],
        );
    }
    Ok(output)
}

#[test]
fn hot_pixel_preview_repairs_selected_specks_without_touching_high_iso_or_history()
-> Result<(), String> {
    for (width, height) in [(1280, 800), (390, 844), (320, 568), (740, 360)] {
        let mut image: Rgba32FImage =
            Rgba32FImage::from_pixel(19, 9, Rgba([0.0625, 0.0625, 0.0625, 1.0]));
        for x in [4, 14] {
            image.put_pixel(x, 4, Rgba([1.0, 0.0625, 0.0625, 1.0]));
        }
        image.put_pixel(8, 4, Rgba([1.0; 4]));
        let mut doc: Document = Document::new(image)?;
        doc.edit(Edit::Rect(0, 0, 10, 9))?;
        let mut studio: Studio = Darkroom::session_with_document(width, height, true, doc)?;
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        let report = |e: AutomationError| e.to_string();
        ui.step_frames(5).map_err(report)?;
        let before: Vec<u8> = photo_pixels(&ui)?;
        let red: [u8; 4] = canvas_document_pixel(&ui, 19, 9, 4, 4)?;
        assert!(red[0] > 220 && red[1] < 100);
        let outside: [u8; 4] = canvas_document_pixel(&ui, 19, 9, 14, 4)?;
        let star: [u8; 4] = canvas_document_pixel(&ui, 19, 9, 8, 4)?;
        click(&mut ui, "去彩点")?;
        wait_status(&mut ui, "原像素试调")?;
        verify_slider_row(&ui, "彩点修复", "+1.00")?;
        let clean: [u8; 4] = canvas_document_pixel(&ui, 19, 9, 4, 4)?;
        assert!(
            clean[0].abs_diff(clean[1]) <= 1 && clean[0] < 100,
            "{width}: {clean:?}"
        );
        assert_eq!(canvas_document_pixel(&ui, 19, 9, 14, 4)?, outside);
        assert_eq!(canvas_document_pixel(&ui, 19, 9, 8, 4)?, star);
        let trial: Vec<u8> = photo_pixels(&ui)?;
        assert_ne!(trial, before);
        click(&mut ui, "复原")?;
        ui.step_frames(4).map_err(report)?;
        assert_eq!(photo_pixels(&ui)?, before);
        click(&mut ui, "去彩点")?;
        wait_status(&mut ui, "原像素试调")?;
        click(&mut ui, "应用")?;
        wait_status(&mut ui, "完成")?;
        assert_eq!(photo_pixels(&ui)?, trial);
        click(&mut ui, "撤销")?;
        wait_status(&mut ui, "完成")?;
        assert_eq!(photo_pixels(&ui)?, before);
        click(&mut ui, "高感降噪")?;
        verify_slider_row(&ui, "降噪", "+0.20")?;
        verify_slider_row(&ui, "色彩降噪", "+0.65")?;
        assert!(!ui.exists(&UiSelector::ByText("+1.00".into())));
    }
    Ok(())
}

#[test]
fn gray_card_opens_neutral_preview_then_applies_and_undoes_once() -> Result<(), String> {
    for (width, height) in [(1280, 800), (320, 568), (740, 360)] {
        let image: Rgba32FImage =
            Rgba32FImage::from_pixel(13, 9, Rgba([0.171119, 0.18986842, 0.2593679, 1.0]));
        let mut studio: Studio =
            Darkroom::session_with_document(width, height, true, Document::new(image)?)?;
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        ui.step_frames(4)
            .map_err(|e: AutomationError| e.to_string())?;
        let before: [u8; 4] = canvas_document_pixel(&ui, 13, 9, 2, 3)?;
        assert!(before[2] > before[0] + 15, "{width}: {before:?}");
        click(&mut ui, "高感降噪")?;
        assert!(
            ui.exists(&UiSelector::ByText("+0.20".into())),
            "{width}: preset not active before sampling; {:?}",
            ui.query(&UiSelector::ByText("高感降噪".into()))
                .map_err(|e: AutomationError| e.to_string())?
                .get_screen_bounds()
        );
        sample_gray_card(&mut ui)?;
        wait_status(&mut ui, "低分辨率试调")?;
        for (control, value) in [
            ("色温", "+0.50"),
            ("色调", "-0.25"),
            ("降噪", "+0.20"),
            ("色彩降噪", "+0.65"),
        ] {
            verify_slider_row(&ui, control, value)?;
        }
        let trial: [u8; 4] = canvas_document_pixel(&ui, 13, 9, 2, 3)?;
        for channel in &trial[..3] {
            assert!(channel.abs_diff(124) <= 1, "{width}: {trial:?}");
        }
        assert!(
            studio.has_unsaved_changes(),
            "protect the live preview on close"
        );
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        click(&mut ui, "复原")?;
        assert_eq!(canvas_document_pixel(&ui, 13, 9, 2, 3)?, before);
        assert!(!studio.has_unsaved_changes());
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        for name in ["文件", "数据面板", "历史"] {
            click(&mut ui, name)?;
        }
        assert!(ui.exists(&UiSelector::ByText("当前 1 / 1".into())));
        click(&mut ui, "调色")?;
        click(&mut ui, "高感降噪")?;
        sample_gray_card(&mut ui)?;
        wait_status(&mut ui, "低分辨率试调")?;
        assert_eq!(canvas_document_pixel(&ui, 13, 9, 2, 3)?, trial);
        click(&mut ui, "应用")?;
        wait_status(&mut ui, "完成")?;
        assert_eq!(canvas_document_pixel(&ui, 13, 9, 2, 3)?, trial);
        assert!(studio.has_unsaved_changes());
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        click(&mut ui, "撤销")?;
        wait_status(&mut ui, "完成")?;
        assert_eq!(canvas_document_pixel(&ui, 13, 9, 2, 3)?, before);
        for name in ["文件", "数据面板", "历史"] {
            click(&mut ui, name)?;
        }
        assert!(ui.exists(&UiSelector::ByText("当前 1 / 2".into())));
    }
    Ok(())
}

#[test]
fn gray_card_preserves_exposure_and_saturation_in_the_result() -> Result<(), String> {
    let image: Rgba32FImage = Rgba32FImage::from_fn(13, 9, |x: u32, _y: u32| {
        if x < 4 {
            Rgba([0.9, 0.05, 0.01, 1.0])
        } else {
            Rgba([0.171119, 0.18986842, 0.2593679, 1.0])
        }
    });
    let mut studio: Studio =
        Darkroom::session_with_document(1280, 960, true, Document::new(image)?)?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
    let report = |e: AutomationError| e.to_string();
    ui.step_frames(4).map_err(report)?;
    let original: [u8; 4] = canvas_document_pixel(&ui, 13, 9, 1, 4)?;
    assert!(original[0] > original[1] && original[1] > original[2]);
    let original_card: [u8; 4] = canvas_document_pixel(&ui, 13, 9, 6, 4)?;
    for (name, minimum) in [("曝光", "-5.00"), ("饱和度", "-1.00")] {
        let label = ui.query(&UiSelector::ByText(name.into())).map_err(report)?;
        let mut target: Option<UiSelector> = None;
        for slider in ui.query_all(&UiSelector::ByRole("slider".into())) {
            if slider.get_paint_order() > label.get_paint_order() {
                target = Some(UiSelector::ByNodeIndex(slider.get_node_index()));
                break;
            }
        }
        let target: UiSelector = target.ok_or_else(|| format!("missing slider for {name}"))?;
        ui.scroll_to_node(&target).map_err(report)?;
        ui.step_frames(3).map_err(report)?;
        let bounds = ui.query(&target).map_err(report)?.get_screen_bounds();
        ui.click_at(
            bounds.get_x() + 1.0,
            bounds.get_y() + bounds.get_height() * 0.5,
        )
        .map_err(report)?;
        ui.step_frames(3).map_err(report)?;
        verify_slider_row(&ui, name, minimum)?;
    }
    sample_gray_card(&mut ui)?;
    wait_status(&mut ui, "低分辨率试调")?;
    for (control, value) in [
        ("曝光", "-5.00"),
        ("饱和度", "-1.00"),
        ("色温", "+0.50"),
        ("色调", "-0.25"),
    ] {
        verify_slider_row(&ui, control, value)?;
    }
    let card: [u8; 4] = canvas_document_pixel(&ui, 13, 9, 6, 4)?;
    assert_ne!(card, original_card);
    for channel in &card[..3] {
        assert!(channel.abs_diff(18) <= 1, "{card:?}");
    }
    let patch: [u8; 4] = canvas_document_pixel(&ui, 13, 9, 1, 4)?;
    assert!(patch[0] > 0);
    assert_eq!(patch, [patch[0], patch[0], patch[0], 255]);
    click(&mut ui, "应用")?;
    wait_status(&mut ui, "完成")?;
    assert_eq!(canvas_document_pixel(&ui, 13, 9, 1, 4)?, patch);
    assert_eq!(canvas_document_pixel(&ui, 13, 9, 6, 4)?, card);
    click(&mut ui, "撤销")?;
    wait_status(&mut ui, "完成")?;
    assert_eq!(canvas_document_pixel(&ui, 13, 9, 1, 4)?, original);
    assert_eq!(canvas_document_pixel(&ui, 13, 9, 6, 4)?, original_card);
    Ok(())
}

#[test]
fn gray_card_rejects_hidden_rgb_without_changing_controls_or_history() -> Result<(), String> {
    let image: Rgba32FImage = Rgba32FImage::from_pixel(9, 7, Rgba([0.2, 0.25, 0.3, 0.0]));
    let mut studio: Studio =
        Darkroom::session_with_document(390, 844, true, Document::new(image)?)?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
    ui.step_frames(4)
        .map_err(|e: AutomationError| e.to_string())?;
    click(&mut ui, "高感降噪")?;
    sample_gray_card(&mut ui)?;
    wait_status(&mut ui, "请改选明亮均匀的中性灰区域")?;
    assert!(ui.exists(&UiSelector::ByText("灰卡白平衡".into())));
    click(&mut ui, "调色")?;
    verify_slider_row(&ui, "色彩降噪", "+0.65")?;
    assert!(!studio.has_unsaved_changes());
    Ok(())
}

#[test]
fn pixel_probe_separates_visible_composite_from_the_unmodified_layer() -> Result<(), String> {
    for (width, height) in [(1280, 800), (320, 568), (740, 360)] {
        let base: Rgba32FImage = Rgba32FImage::from_pixel(5, 3, Rgba([0.0, 0.0, 1.0, 1.0]));
        let mut top: Rgba32FImage = Rgba32FImage::new(5, 3);
        top.put_pixel(2, 1, Rgba([2.0, 0.0, 0.0, 0.5]));
        let mut mask: Vec<f32> = vec![1.0; 15];
        mask[7] = 0.5;
        let mut doc: Document = Document::from_layers(vec![
            Layer::new("Base".into(), true, 1.0, Blend::Normal, base)?,
            Layer::new("Highlights".into(), true, 0.5, Blend::Normal, top)?
                .with_mask(mask, true)?,
        ])?;
        doc.edit(Edit::Rect(0, 0, 1, 1))?;
        let mut studio: Studio = Darkroom::session_with_document(width, height, true, doc)?;
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        let report = |e: AutomationError| e.to_string();
        ui.step_frames(4).map_err(report)?;
        for name in ["文件", "数据面板", "取样"] {
            click(&mut ui, name)?;
        }
        let bounds = ui
            .query(&UiSelector::ByA11yLabel("影像画布".into()))
            .map_err(report)?
            .get_screen_bounds();
        ui.click_at(
            bounds.get_x() + bounds.get_width() * 0.5,
            bounds.get_y() + bounds.get_height() * 0.5,
        )
        .map_err(report)?;
        ui.step_frames(4).map_err(report)?;
        for text in [
            "X 2   Y 1",
            "活动层原值 · 至多 5 × 5 · 仅试调",
            "2.0000  /  0.0000  /  0.0000",
            "可见合成",
            "0.2500  /  0.0000  /  0.8750",
            "#8900F0",
            "合成 Alpha",
            "1.0000",
        ] {
            let target: UiSelector = UiSelector::ByText(text.into());
            assert!(ui.exists(&target), "{width} missing {text}");
            ui.scroll_to_node(&target).map_err(report)?;
            ui.step_frames(3).map_err(report)?;
            let item = ui.query(&target).map_err(report)?.get_screen_bounds();
            assert!(
                item.get_x() >= 0.0
                    && item.get_y() >= 0.0
                    && item.get_width() > 0.0
                    && item.get_x() + item.get_width() <= width as f32 + 0.01
                    && item.get_y() + item.get_height() <= height as f32,
                "{width} {text}: {item:?}"
            );
        }
        assert!(!studio.has_unsaved_changes());
    }
    Ok(())
}

#[test]
fn pixel_probe_reports_unmapped_layer_coverage_without_painting() -> Result<(), String> {
    let mut image: Rgba32FImage = Rgba32FImage::from_pixel(5, 3, Rgba([0.0, 0.0, 0.0, 1.0]));
    image.put_pixel(2, 1, Rgba([2.25, 0.25, 0.0, 0.5]));
    let mut mask: Vec<f32> = vec![1.0; 15];
    mask[7] = 0.375;
    let layer: Layer =
        Layer::new("HDR".into(), true, 0.5, Blend::Normal, image)?.with_mask(mask, true)?;
    let mut doc: Document = Document::from_layers(vec![layer])?;
    doc.edit(Edit::Rect(2, 1, 1, 1))?;
    let mut studio: Studio = Darkroom::session_with_document(1280, 800, true, doc)?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
    let report = |e: AutomationError| e.to_string();
    ui.step_frames(3).map_err(report)?;
    for name in ["工具", "画笔", "文件", "数据面板", "取样"] {
        click(&mut ui, name)?;
    }
    let b = ui
        .query(&UiSelector::ByA11yLabel("影像画布".into()))
        .map_err(report)?
        .get_screen_bounds();
    let scale: f32 = (b.get_width() / 5.0).min(b.get_height() / 3.0);
    let x: f32 = b.get_x() + b.get_width() * 0.5;
    let y: f32 = b.get_y() + b.get_height() * 0.5;
    ui.click_at(x, y).map_err(report)?;
    ui.step_frames(3).map_err(report)?;
    for name in [
        "X 2   Y 1",
        "2.2500  /  0.2500  /  0.0000",
        "0.5000",
        "0.3750",
        "1.0000",
        "#FF8900",
    ] {
        assert!(ui.exists(&UiSelector::ByText(name.into())), "{name}");
    }
    ui.click_at(x - scale, y + scale).map_err(report)?;
    ui.step_frames(3).map_err(report)?;
    assert!(ui.exists(&UiSelector::ByText("X 1   Y 2".into())));
    assert!(ui.exists(&UiSelector::ByText("#000000".into())));
    assert!(!ui.exists(&UiSelector::ByText("#FF8900".into())));
    assert!(!studio.has_unsaved_changes());
    Ok(())
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[test]
fn video_workspace_shields_the_photo_and_has_reachable_transport() -> Result<(), String> {
    for (width, height) in [(1280, 800), (320, 568), (740, 360)] {
        let doc: Document =
            Document::new(Rgba32FImage::from_pixel(8, 4, Rgba([0.75, 0.2, 0.1, 1.0])))?;
        let mut studio: Studio = Darkroom::session_with_document(width, height, true, doc)?;
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        let report = |e: AutomationError| e.to_string();
        ui.step_frames(3).map_err(report)?;
        for name in ["工具", "画笔", "文件", "视频剪辑"] {
            click(&mut ui, name)?;
        }
        let mut edge: f32 = 0.0;
        for item in ["照片", "选视频", "试看片帧", "导出 MP4"] {
            let b = ui
                .query(&UiSelector::ByText(item.into()))
                .map_err(report)?
                .get_screen_bounds();
            assert!(
                b.get_x() >= edge
                    && b.get_width() > 0.0
                    && b.get_x() + b.get_width() <= width as f32
                    && b.get_y() + b.get_height() < height as f32 - 20.0,
                "{width} {item} {b:?}"
            );
            edge = b.get_x() + b.get_width();
        }
        for item in [
            "入点（秒）",
            "出点（秒）",
            "负片",
            "裁剪区域",
            "效果蒙版",
            "静音",
            "存为 PNG",
        ] {
            assert!(ui.exists(&UiSelector::ByText(item.into())), "{item}");
        }
        let b = ui
            .query(&UiSelector::ByA11yLabel("影像画布".into()))
            .map_err(report)?
            .get_screen_bounds();
        ui.click_at(
            b.get_x() + b.get_width() * 0.5,
            b.get_y() + b.get_height() * 0.5,
        )
        .map_err(report)?;
        click(&mut ui, "试看片帧")?;
        assert!(ui.exists(&UiSelector::ByTextContains("请先选择视频".into())));
        click(&mut ui, "照片")?;
        assert!(ui.exists(&UiSelector::ByText("曝光".into())));
        assert!(!studio.has_unsaved_changes());
    }
    Ok(())
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[test]
fn video_mark_actions_are_reachable_without_a_source() -> Result<(), String> {
    for (width, height) in [(1280, 800), (320, 568), (740, 360)] {
        let mut studio: Studio = Darkroom::session(width, height, true)?;
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        let report = |e: AutomationError| e.to_string();
        ui.step_frames(3).map_err(report)?;
        for name in ["工具", "画笔", "文件", "视频剪辑"] {
            click(&mut ui, name)?;
        }
        for name in ["设为入点", "设为出点", "完整时段"] {
            let target: UiSelector = UiSelector::ByText(name.into());
            ui.scroll_to_node(&target).map_err(report)?;
            ui.step_frames(3).map_err(report)?;
            let bounds = ui.query(&target).map_err(report)?.get_screen_bounds();
            assert!(
                bounds.get_x() >= 0.0
                    && bounds.get_width() > 0.0
                    && bounds.get_x() + bounds.get_width() <= width as f32
                    && bounds.get_y() + bounds.get_height() < height as f32 - 20.0,
                "{width} {name}: {bounds:?}"
            );
            click(&mut ui, name)?;
            assert!(ui.exists(&UiSelector::ByTextContains("请先选择视频".into())));
        }
        assert!(!studio.has_unsaved_changes());
    }
    Ok(())
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
fn click_video_action(ui: &mut UiAutomator<'_>, text: &str) -> Result<(), String> {
    let target: UiSelector = UiSelector::ByText(text.into());
    ui.scroll_to_node(&target)
        .map_err(|e: AutomationError| e.to_string())?;
    ui.step_frames(3)
        .map_err(|e: AutomationError| e.to_string())?;
    click(ui, text)
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
fn clip_fixture(name: &str, source: &str, options: &[&str]) -> Result<TempDir, String> {
    let dir: TempDir = tempdir().map_err(|e: Error| e.to_string())?;
    let binary: PathBuf = match var_os("DARKROOM_FFMPEG_DIR").map(PathBuf::from) {
        None => "ffmpeg".into(),
        Some(path) if path.is_absolute() => path.join("ffmpeg"),
        Some(_) => return Err("DARKROOM_FFMPEG_DIR must be an absolute path.".into()),
    };
    let status: ExitStatus = Command::new(binary)
        .args(["-nostdin", "-v", "error", "-f", "lavfi", "-i", source])
        .args(["-c:v", "libx264", "-pix_fmt", "yuv420p"])
        .args(options)
        .arg(dir.path().join(name))
        .status()
        .map_err(|e: Error| e.to_string())?;
    assert!(status.success(), "could not create {name}");
    Ok(dir)
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
fn video_fixture() -> Result<TempDir, String> {
    clip_fixture(
        "marks.mp4",
        "color=c=red:s=160x90:r=24:d=2",
        &["-vf", "drawbox=color=blue:t=fill:enable='eq(n,21)'"],
    )
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[test]
fn video_finalized_duration_keeps_the_inspected_frame_and_next_step() -> Result<(), String> {
    let pattern: &str = "color=c=red:s=160x90:r=24:d=2";
    let marker: &str = "drawbox=color=blue:t=fill:enable='eq(n,1)'";
    let dir: TempDir = clip_fixture("stream.mkv", pattern, &["-vf", marker, "-live", "1"])?;
    let done: TempDir = clip_fixture("stream.mkv", pattern, &["-vf", marker])?;
    let path: PathBuf = dir.path().join("stream.mkv");
    let mut studio: Studio = Darkroom::session_with_file(1280, 800, true, &path)?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
    ui.step_frames(6)
        .map_err(|e: AutomationError| e.to_string())?;
    let red: [u8; 4] = canvas_document_pixel(&ui, 160, 90, 80, 45)?;
    click_video_action(&mut ui, "下一帧")?;
    wait_status(&mut ui, "已读取当前帧")?;
    assert!(ui.exists(&UiSelector::ByTextContains("0.042 s    ·    至片尾".into())));
    let blue: [u8; 4] = canvas_document_pixel(&ui, 160, 90, 80, 45)?;
    assert!(red[0] > 230 && blue[0] < 25 && blue[2] > 230);
    fs::copy(done.path().join("stream.mkv"), &path).map_err(|e: Error| e.to_string())?;
    click_video_action(&mut ui, "试看片帧")?;
    wait_status(&mut ui, "已读取当前帧")?;
    assert_eq!(canvas_document_pixel(&ui, 160, 90, 80, 45)?, blue);
    assert!(
        ui.exists(&UiSelector::ByTextContains(
            "0.042 s    ·    时长 2.000 s".into()
        )),
        "finalization reset the playhead instead of retaining frame 1"
    );
    assert!(ui.exists(&UiSelector::ByTextContains(
        "标称源帧 1    ·    可选 0–47".into()
    )));
    click_video_action(&mut ui, "下一帧")?;
    wait_status(&mut ui, "已读取当前帧")?;
    assert_eq!(canvas_document_pixel(&ui, 160, 90, 80, 45)?, red);
    assert!(ui.exists(&UiSelector::ByTextContains(
        "0.083 s    ·    时长 2.000 s".into()
    )));
    Ok(())
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[test]
fn video_finalized_duration_tracks_a_jump_and_effect_while_the_file_grows() -> Result<(), String> {
    let marker: &str = "drawbox=color=blue:t=fill:enable='eq(n,36)'";
    let stream: &str = "color=c=red:s=160x90:r=24:d=2";
    let live: TempDir = clip_fixture("growing.mkv", stream, &["-vf", marker, "-live", "1"])?;
    let first: TempDir = clip_fixture("growing.mkv", stream, &["-vf", marker])?;
    let longer: TempDir = clip_fixture(
        "growing.mkv",
        "color=c=red:s=160x90:r=24:d=3",
        &["-vf", marker],
    )?;
    let source: PathBuf = live.path().join("growing.mkv");
    let mut studio: Studio = Darkroom::session_with_file(740, 360, true, &source)?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
    let report = |e: AutomationError| e.to_string();
    ui.step_frames(6).map_err(report)?;
    for (name, value) in [("入点（秒）", "0.5"), ("源帧号（从 0 起）", "36")] {
        let field: UiSelector = UiSelector::ByPlaceholder(name.into());
        ui.scroll_to_node(&field).map_err(report)?;
        ui.replace_text(&field, value).map_err(report)?;
    }
    assert!(ui.exists(&UiSelector::ByTextContains("0.500 s    ·    至片尾".into())));
    fs::copy(first.path().join("growing.mkv"), &source).map_err(|e: Error| e.to_string())?;
    click_video_action(&mut ui, "跳到指定帧")?;
    wait_status(&mut ui, "已读取当前帧")?;
    let blue: [u8; 4] = canvas_document_pixel(&ui, 160, 90, 80, 45)?;
    assert!(blue[0] < 25 && blue[2] > 230, "{blue:?}");
    assert!(ui.exists(&UiSelector::ByTextContains(
        "1.500 s    ·    时长 1.500 s".into()
    )));
    assert!(ui.exists(&UiSelector::ByTextContains(
        "标称源帧 36    ·    可选 12–47".into()
    )));
    fs::copy(longer.path().join("growing.mkv"), &source).map_err(|e: Error| e.to_string())?;
    click_video_action(&mut ui, "负片")?;
    wait_status(&mut ui, "已读取当前帧")?;
    let yellow: [u8; 4] = canvas_document_pixel(&ui, 160, 90, 80, 45)?;
    assert!(
        yellow[0] > 230 && yellow[1] > 230 && yellow[2] < 25,
        "{yellow:?}"
    );
    assert!(
        ui.exists(&UiSelector::ByTextContains(
            "1.500 s    ·    时长 2.500 s".into()
        )),
        "updated duration changed the frame under the effect"
    );
    assert!(ui.exists(&UiSelector::ByTextContains(
        "标称源帧 36    ·    可选 12–71".into()
    )));
    click_video_action(&mut ui, "保存剪辑")?;
    wait_status(&mut ui, "已保存剪辑工程")?;
    let mut restored: Studio =
        Darkroom::session_with_file(740, 360, true, &source.with_extension("dcut"))?;
    let mut replay: UiAutomator<'_> = UiAutomator::new(restored.get_mut_app());
    replay.step_frames(6).map_err(report)?;
    assert!(replay.exists(&UiSelector::ByInputValue("片尾".into())));
    assert!(replay.exists(&UiSelector::ByTextContains(
        "1.500 s    ·    时长 2.500 s".into()
    )));
    assert_eq!(canvas_document_pixel(&replay, 160, 90, 80, 45)?, yellow);
    Ok(())
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[test]
fn video_finalized_duration_uses_new_temporal_neighbors_only_for_an_open_end() -> Result<(), String>
{
    let source = |duration: &str| -> Result<TempDir, String> {
        clip_fixture(
            "pulses.mkv",
            r"nullsrc=s=160x90:r=10:d=2,format=gbrp,geq=r=60-10*gte(N\,10):g=43:b=44",
            &["-c:v", "ffv1", "-pix_fmt", "bgr0", "-t", duration],
        )
    };
    let longer: TempDir = source("2")?;
    for end in ["1", "片尾"] {
        let dir: TempDir = source("1")?;
        let path: PathBuf = dir.path().join("pulses.mkv");
        let mut studio: Studio = Darkroom::session_with_file(1280, 800, true, &path)?;
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        let report = |e: AutomationError| e.to_string();
        ui.step_frames(6).map_err(report)?;
        for (name, value) in [("出点（秒）", end), ("源帧号（从 0 起）", "9")] {
            let field: UiSelector = UiSelector::ByPlaceholder(name.into());
            ui.scroll_to_node(&field).map_err(report)?;
            ui.replace_text(&field, value).map_err(report)?;
        }
        click_video_action(&mut ui, "跳到指定帧")?;
        wait_status(&mut ui, "已读取当前帧")?;
        click_video_action(&mut ui, "时域降噪")?;
        wait_status(&mut ui, "已读取当前帧")?;
        let last: [u8; 4] = canvas_document_pixel(&ui, 160, 90, 100, 40)?;
        assert_eq!(last, [60, 43, 44, 255]);
        fs::copy(longer.path().join("pulses.mkv"), &path).map_err(|e: Error| e.to_string())?;
        click_video_action(&mut ui, "试看片帧")?;
        wait_status(&mut ui, "已读取当前帧")?;
        let (clock, expected): (&str, [u8; 4]) = if end == "片尾" {
            ("0.900 s    ·    时长 2.000 s", [56, 43, 44, 255])
        } else {
            ("0.900 s    ·    时长 1.000 s", last)
        };
        assert!(
            ui.exists(&UiSelector::ByTextContains(clock.into())),
            "{end}"
        );
        assert_eq!(
            canvas_document_pixel(&ui, 160, 90, 100, 40)?,
            expected,
            "{end}"
        );
    }
    Ok(())
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[test]
fn video_damaged_tail_is_not_a_clean_end_and_preserves_the_previous_frame() -> Result<(), String> {
    let dir: TempDir = clip_fixture(
        "tail.mkv",
        "testsrc2=s=160x90:r=24:d=2",
        &["-g", "1", "-cluster_time_limit", "250"],
    )?;
    let path: PathBuf = dir.path().join("tail.mkv");
    let mut studio: Studio = Darkroom::session_with_file(1280, 800, true, &path)?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
    let report = |e: AutomationError| e.to_string();
    ui.step_frames(6).map_err(report)?;
    click_video_action(&mut ui, "下一帧")?;
    wait_status(&mut ui, "已读取当前帧")?;
    let good: Vec<u8> = canvas_signature(&ui)?;
    let raw: Vec<u8> = fs::read(&path).map_err(|e: Error| e.to_string())?;
    fs::write(&path, &raw[..raw.len() / 2]).map_err(|e: Error| e.to_string())?;
    for kind in ["png", "mp4"] {
        let output: PathBuf = path.with_extension(kind);
        let error: String = Darkroom::batch(&[
            "video".into(),
            output.to_string_lossy().into_owned(),
            path.to_string_lossy().into_owned(),
            "1.9583333333333333".into(),
            "eof".into(),
            "none".into(),
            "-".into(),
            "-".into(),
        ])
        .expect_err("truncated tail published");
        assert!(!output.exists());
        assert!(
            error.contains("decode"),
            "{kind} incorrectly treated a damaged tail as EOF: {error}"
        );
    }
    let field: UiSelector = UiSelector::ByPlaceholder("源帧号（从 0 起）".into());
    ui.scroll_to_node(&field).map_err(report)?;
    ui.replace_text(&field, "47").map_err(report)?;
    click_video_action(&mut ui, "跳到指定帧")?;
    wait_status(&mut ui, "无法解码当前帧")?;
    assert!(!ui.exists(&UiSelector::ByText("已到片尾".into())));
    assert_eq!(canvas_signature(&ui)?, good);
    assert!(ui.exists(&UiSelector::ByTextContains(
        "标称源帧 1    ·    可选 0–47".into()
    )));
    fs::write(&path, &raw).map_err(|e: Error| e.to_string())?;
    click_video_action(&mut ui, "跳到指定帧")?;
    wait_status(&mut ui, "已读取当前帧")?;
    assert_ne!(canvas_signature(&ui)?, good);
    assert!(ui.exists(&UiSelector::ByTextContains(
        "标称源帧 47    ·    可选 0–47".into()
    )));
    Ok(())
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[test]
fn video_unknown_duration_steps_and_marks_only_decoded_frames() -> Result<(), String> {
    let dir: TempDir = clip_fixture(
        "steps.mkv",
        "color=c=red:s=160x90:r=24:d=2",
        &[
            "-vf",
            "drawbox=color=blue:t=fill:enable='eq(n,1)+eq(n,47)'",
            "-live",
            "1",
        ],
    )?;
    let mut studio: Studio =
        Darkroom::session_with_file(1280, 800, true, &dir.path().join("steps.mkv"))?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
    let report = |e: AutomationError| e.to_string();
    ui.step_frames(6).map_err(report)?;
    let first: [u8; 4] = canvas_document_pixel(&ui, 160, 90, 80, 45)?;
    assert!(first[0] > 230 && first[2] < 25, "{first:?}");
    click_video_action(&mut ui, "下一帧")?;
    wait_status(&mut ui, "已读取当前帧")?;
    assert!(ui.exists(&UiSelector::ByTextContains("0.042 s    ·    至片尾".into())));
    let blue: [u8; 4] = canvas_document_pixel(&ui, 160, 90, 80, 45)?;
    assert!(blue[2] > 230 && blue[0] < 25, "{blue:?}");
    click_video_action(&mut ui, "上一帧")?;
    wait_status(&mut ui, "已读取当前帧")?;
    assert_eq!(canvas_document_pixel(&ui, 160, 90, 80, 45)?, first);
    let start: UiSelector = UiSelector::ByPlaceholder("入点（秒）".into());
    ui.scroll_to_node(&start).map_err(report)?;
    ui.replace_text(&start, "0.020").map_err(report)?;
    click_video_action(&mut ui, "试看片帧")?;
    wait_status(&mut ui, "已读取当前帧")?;
    assert_eq!(canvas_document_pixel(&ui, 160, 90, 80, 45)?, blue);
    click_video_action(&mut ui, "设为入点")?;
    assert!(ui.exists(&UiSelector::ByInputValue("0.041666666666666664".into())));
    assert!(ui.exists(&UiSelector::ByInputValue("片尾".into())));
    click_video_action(&mut ui, "设为出点")?;
    assert!(ui.exists(&UiSelector::ByTextContains(
        "0.042 s    ·    时长 0.042 s".into()
    )));
    assert_eq!(canvas_document_pixel(&ui, 160, 90, 80, 45)?, blue);
    click_video_action(&mut ui, "完整时段")?;
    ui.scroll_to_node(&start).map_err(report)?;
    ui.replace_text(&start, "1.9").map_err(report)?;
    click_video_action(&mut ui, "下一帧")?;
    wait_status(&mut ui, "已读取当前帧")?;
    let last: UiSelector = UiSelector::ByTextContains("1.958 s    ·    至片尾".into());
    assert!(ui.exists(&last));
    assert_eq!(canvas_document_pixel(&ui, 160, 90, 80, 45)?, blue);
    click_video_action(&mut ui, "下一帧")?;
    wait_status(&mut ui, "已到片尾")?;
    assert!(ui.exists(&last));
    assert_eq!(canvas_document_pixel(&ui, 160, 90, 80, 45)?, blue);
    click_video_action(&mut ui, "设为出点")?;
    assert!(ui.exists(&UiSelector::ByInputValue("2".into())));
    assert!(!studio.has_unsaved_changes());
    Ok(())
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[test]
fn video_unknown_duration_defaults_to_eof_and_restores_the_whole_clip() -> Result<(), String> {
    let dir: TempDir = clip_fixture("live.mkv", "color=c=red:s=160x90:r=24:d=2", &["-live", "1"])?;
    let mut studio: Studio =
        Darkroom::session_with_file(1280, 800, true, &dir.path().join("live.mkv"))?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
    let report = |e: AutomationError| e.to_string();
    ui.step_frames(6).map_err(report)?;
    assert!(ui.exists(&UiSelector::ByTextContains("160 × 90 · — · 24 fps".into())));
    let full: UiSelector = UiSelector::ByTextContains("0.000 s    ·    至片尾".into());
    assert!(
        ui.exists(&full),
        "unknown length must not default to a one-second cut"
    );
    assert!(ui.exists(&UiSelector::ByInputValue("片尾".into())));
    click_video_action(&mut ui, "试看片帧")?;
    assert!(!ui.exists(&UiSelector::ByTextContains("finite nonnegative".into())));
    wait_status(&mut ui, "已读取当前帧")?;
    click_video_action(&mut ui, "设为入点")?;
    assert!(ui.exists(&UiSelector::ByInputValue("0".into())));
    let out: UiSelector = UiSelector::ByPlaceholder("出点（秒）".into());
    ui.scroll_to_node(&out).map_err(report)?;
    ui.replace_text(&out, "1").map_err(report)?;
    ui.step_frames(3).map_err(report)?;
    assert!(ui.exists(&UiSelector::ByTextContains("时长 1.000 s".into())));
    assert!(ui.exists(&UiSelector::ByText("预览位置".into())));
    ui.replace_text(&out, "NaN").map_err(report)?;
    click_video_action(&mut ui, "试看片帧")?;
    wait_status(&mut ui, "请设置 0 ≤ 入点 < 出点")?;
    click_video_action(&mut ui, "完整时段")?;
    assert!(ui.exists(&full));
    assert!(!ui.exists(&UiSelector::ByText("预览位置".into())));
    let start: UiSelector = UiSelector::ByPlaceholder("入点（秒）".into());
    ui.scroll_to_node(&start).map_err(report)?;
    ui.replace_text(&start, "1.5").map_err(report)?;
    click_video_action(&mut ui, "试看片帧")?;
    wait_status(&mut ui, "已读取当前帧")?;
    assert!(ui.exists(&UiSelector::ByTextContains("1.500 s    ·    至片尾".into())));
    click_video_action(&mut ui, "完整时段")?;
    assert!(ui.exists(&full));
    assert!(!studio.has_unsaved_changes());
    Ok(())
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[test]
fn video_marks_use_nominal_frames_and_preserve_other_edits() -> Result<(), String> {
    let dir: TempDir = video_fixture()?;
    let mut studio: Studio =
        Darkroom::session_with_file(1280, 800, true, &dir.path().join("marks.mp4"))?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
    let report = |e: AutomationError| e.to_string();
    ui.step_frames(6).map_err(report)?;
    let original: [u8; 4] = canvas_document_pixel(&ui, 160, 90, 80, 45)?;
    for name in ["设为入点", "设为出点", "完整时段"] {
        let target: UiSelector = UiSelector::ByText(name.into());
        ui.scroll_to_node(&target).map_err(report)?;
        click(&mut ui, name)?;
        assert!(ui.exists(&UiSelector::ByTextContains("已更新视频时段".into())));
    }
    click_video_action(&mut ui, "设为出点")?;
    assert!(ui.exists(&UiSelector::ByInputValue("0.041666666666666664".into())));
    click_video_action(&mut ui, "完整时段")?;
    click(&mut ui, "下一帧")?;
    click_video_action(&mut ui, "设为出点")?;
    assert!(ui.exists(&UiSelector::ByTextContains("请等待当前任务完成".into())));
    assert!(ui.exists(&UiSelector::ByInputValue("2".into())));
    wait_status(&mut ui, "0.042 s")?;
    wait_status(&mut ui, "已读取当前帧")?;
    ui.step_frames(3).map_err(report)?;
    let before_mark: [u8; 4] = canvas_document_pixel(&ui, 160, 90, 80, 45)?;
    assert!(before_mark[0] > 230 && before_mark[2] < 25);
    click(&mut ui, "设为出点")?;
    assert!(ui.exists(&UiSelector::ByInputValue("0.08333333333333333".into())));
    assert_eq!(canvas_document_pixel(&ui, 160, 90, 80, 45)?, before_mark);
    assert!(ui.exists(&UiSelector::ByTextContains(
        "0.042 s    ·    时长 0.083 s".into()
    )));
    click_video_action(&mut ui, "完整时段")?;
    click(&mut ui, "下一帧")?;
    wait_status(&mut ui, "0.042 s")?;
    wait_status(&mut ui, "已读取当前帧")?;
    click(&mut ui, "下一帧")?;
    wait_status(&mut ui, "0.083 s")?;
    wait_status(&mut ui, "已读取当前帧")?;
    click_video_action(&mut ui, "设为入点")?;
    assert!(ui.exists(&UiSelector::ByInputValue("0.08333333333333333".into())));
    assert!(ui.exists(&UiSelector::ByTextContains(
        "0.083 s    ·    时长 1.917 s".into()
    )));
    let crop: UiSelector = UiSelector::ByPlaceholder("左,上,宽,高（像素） · 空白为全图".into());
    ui.scroll_to_node(&crop).map_err(report)?;
    ui.replace_text(&crop, "1,2,3,4").map_err(report)?;
    click(&mut ui, "负片")?;
    click_video_action(&mut ui, "完整时段")?;
    assert!(ui.exists(&UiSelector::ByInputValue("0".into())));
    assert!(ui.exists(&UiSelector::ByInputValue("2".into())));
    assert!(ui.exists(&UiSelector::ByTextContains("0.000 s".into())));
    assert!(ui.exists(&UiSelector::ByInputValue("1,2,3,4".into())));
    click(&mut ui, "照片")?;
    assert_eq!(canvas_document_pixel(&ui, 160, 90, 80, 45)?, original);
    click(&mut ui, "文件")?;
    click(&mut ui, "视频剪辑")?;
    let path: UiSelector = UiSelector::ByPlaceholder("本地视频路径".into());
    ui.scroll_to_node(&path).map_err(report)?;
    ui.replace_text(&path, &dir.path().join("other.mp4").to_string_lossy())
        .map_err(report)?;
    click_video_action(&mut ui, "设为入点")?;
    assert!(ui.exists(&UiSelector::ByTextContains("读取素材帧率".into())));
    assert!(ui.exists(&UiSelector::ByInputValue("0".into())));
    assert!(ui.exists(&UiSelector::ByInputValue("2".into())));
    assert!(!studio.has_unsaved_changes());
    Ok(())
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[test]
fn video_manual_out_point_beyond_source_is_rejected() -> Result<(), String> {
    let dir: TempDir = video_fixture()?;
    let mut studio: Studio =
        Darkroom::session_with_file(1280, 800, true, &dir.path().join("marks.mp4"))?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
    let report = |e: AutomationError| e.to_string();
    ui.step_frames(6).map_err(report)?;
    let out: UiSelector = UiSelector::ByPlaceholder("出点（秒）".into());
    ui.scroll_to_node(&out).map_err(report)?;
    ui.replace_text(&out, "3").map_err(report)?;
    ui.step_frames(3).map_err(report)?;
    assert!(
        !ui.exists(&UiSelector::ByTextContains("时长 3.000 s".into())),
        "UI claimed an export range beyond the source duration"
    );
    click_video_action(&mut ui, "试看片帧")?;
    wait_status(&mut ui, "END")?;
    assert!(ui.exists(&UiSelector::ByTextContains("duration".into())));
    Ok(())
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
fn short_video_fixture() -> Result<TempDir, String> {
    clip_fixture("short.mp4", "color=c=green:s=160x90:r=24:d=0.25", &[])
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[test]
fn short_video_opens_with_its_measured_duration() -> Result<(), String> {
    let dir: TempDir = short_video_fixture()?;
    let mut studio: Studio =
        Darkroom::session_with_file(1280, 800, true, &dir.path().join("short.mp4"))?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
    let report = |e: AutomationError| e.to_string();
    ui.step_frames(6).map_err(report)?;
    assert!(ui.exists(&UiSelector::ByInputValue("0.25".into())));
    assert!(!ui.exists(&UiSelector::ByInputValue("1".into())));
    let original: [u8; 4] = canvas_document_pixel(&ui, 160, 90, 80, 45)?;
    click_video_action(&mut ui, "试看片帧")?;
    wait_status(&mut ui, "已读取当前帧")?;
    let pixel: [u8; 4] = canvas_document_pixel(&ui, 160, 90, 80, 45)?;
    assert_eq!(
        pixel, original,
        "short clip preview changed its first frame"
    );
    assert!(
        pixel[1] > pixel[0] && pixel[1] > pixel[2],
        "short clip frame: {pixel:?}"
    );
    Ok(())
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[test]
fn video_fractional_in_point_marks_only_the_visible_frame() -> Result<(), String> {
    let dir: TempDir = clip_fixture(
        "fractional.mp4",
        "color=c=red:s=160x90:r=24:d=2",
        &[
            "-vf",
            "drawbox=color=blue:t=fill:enable='eq(n,1)',drawbox=color=green:t=fill:enable='eq(n,2)'",
        ],
    )?;
    let path: PathBuf = dir.path().join("fractional.mp4");
    let mut studio: Studio = Darkroom::session_with_file(1280, 800, true, &path)?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
    let report = |e: AutomationError| e.to_string();
    ui.step_frames(5).map_err(report)?;
    let field: UiSelector = UiSelector::ByPlaceholder("入点（秒）".into());
    ui.replace_text(&field, "0.020").map_err(report)?;
    click_video_action(&mut ui, "试看片帧")?;
    wait_status(&mut ui, "已读取当前帧")?;
    let blue: [u8; 4] = canvas_document_pixel(&ui, 160, 90, 80, 45)?;
    assert!(blue[2] > 230 && blue[0] < 25, "{blue:?}");
    click_video_action(&mut ui, "设为出点")?;
    assert!(ui.exists(&UiSelector::ByInputValue("0.08333333333333333".into())));
    assert_eq!(canvas_document_pixel(&ui, 160, 90, 80, 45)?, blue);
    let target: PathBuf = dir.path().join("range.mp4");
    let output: String = Darkroom::batch(&[
        "video".into(),
        target.to_string_lossy().into_owned(),
        path.to_string_lossy().into_owned(),
        "0.020".into(),
        "0.08333333333333333".into(),
        "none".into(),
        "-".into(),
        "-".into(),
    ])?;
    assert!(output.contains(" 1 frame(s)"), "{output}");
    click_video_action(&mut ui, "设为入点")?;
    assert!(ui.exists(&UiSelector::ByInputValue("0.041666666666666664".into())));
    assert_eq!(canvas_document_pixel(&ui, 160, 90, 80, 45)?, blue);
    click_video_action(&mut ui, "试看片帧")?;
    wait_status(&mut ui, "已读取当前帧")?;
    assert_eq!(canvas_document_pixel(&ui, 160, 90, 80, 45)?, blue);
    assert!(!studio.has_unsaved_changes());
    Ok(())
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
fn rate_fixture(rate: &str) -> Result<TempDir, String> {
    let input: String = format!("color=c=red:s=160x90:r={rate}");
    clip_fixture(
        "rate.mp4",
        &input,
        &[
            "-vf",
            "drawbox=color=blue:t=fill:enable='eq(n,9000)',drawbox=color=green:t=fill:enable='eq(n,9001)'",
            "-frames:v",
            "9003",
            "-preset",
            "ultrafast",
        ],
    )
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[test]
fn video_fractional_rates_keep_the_original_frame_at_frame_nine_thousand() -> Result<(), String> {
    for (rate, timestamp, expected_rate) in [
        ("24000/1001", "375.375", "23.976 fps"),
        ("30000/1001", "300.3", "29.97 fps"),
        ("2398/100", "375.31276063386156", "23.98 fps"),
    ] {
        let dir: TempDir = rate_fixture(rate)?;
        let mut studio: Studio =
            Darkroom::session_with_file(1280, 800, true, &dir.path().join("rate.mp4"))?;
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        let report = |e: AutomationError| e.to_string();
        ui.step_frames(4).map_err(report)?;
        let field: UiSelector = UiSelector::ByPlaceholder("入点（秒）".into());
        ui.replace_text(&field, timestamp).map_err(report)?;
        click_video_action(&mut ui, "试看片帧")?;
        wait_status(&mut ui, "已读取当前帧")?;
        let frame: [u8; 4] = canvas_document_pixel(&ui, 160, 90, 80, 45)?;
        assert!(
            frame[2] > 230 && frame[0] < 25,
            "{rate}: frame 9000 {frame:?}"
        );
        assert!(
            ui.exists(&UiSelector::ByTextContains(expected_rate.into())),
            "{rate}: {expected_rate}"
        );
        click_video_action(&mut ui, "下一帧")?;
        wait_status(&mut ui, "已读取当前帧")?;
        let green: [u8; 4] = canvas_document_pixel(&ui, 160, 90, 80, 45)?;
        assert!(
            green[1] > 100 && green[0] < 25 && green[2] < 25,
            "{rate}: 9001 {green:?}"
        );
        click_video_action(&mut ui, "上一帧")?;
        wait_status(&mut ui, "已读取当前帧")?;
        assert_eq!(canvas_document_pixel(&ui, 160, 90, 80, 45)?, frame);
        for key in ["设为入点", "设为出点", "试看片帧"] {
            click_video_action(&mut ui, key)?;
        }
        wait_status(&mut ui, "已读取当前帧")?;
        assert_eq!(canvas_document_pixel(&ui, 160, 90, 80, 45)?, frame);
        assert!(!studio.has_unsaved_changes());
    }
    Ok(())
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[test]
fn video_jump_distinguishes_ntsc_and_decimal_rates_on_millisecond_clocks() -> Result<(), String> {
    for (rate, time) in [
        ("2997/50", 2950.0_f64 / 2997.0),
        ("60000/1001", 59059.0 / 60000.0),
    ] {
        let source: String = format!("color=c=black:s=96x64:r={rate}:d=2");
        let dir: TempDir = clip_fixture("rate.mkv", &source, &[])?;
        let input: PathBuf = dir.path().join("rate.mkv");
        let mut studio: Studio = Darkroom::session_with_file(1280, 800, true, &input)?;
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        let report: fn(AutomationError) -> String = |e: AutomationError| e.to_string();
        ui.step_frames(6).map_err(report)?;
        let field: UiSelector = UiSelector::ByPlaceholder("源帧号（从 0 起）".into());
        ui.scroll_to_node(&field).map_err(report)?;
        ui.replace_text(&field, "59").map_err(report)?;
        click_video_action(&mut ui, "跳到指定帧")?;
        wait_status(&mut ui, "已读取当前帧")?;
        let name: UiSelector = UiSelector::ByPlaceholder("剪辑工程名（.dcut）".into());
        ui.scroll_to_node(&name).map_err(report)?;
        ui.replace_text(&name, "jump").map_err(report)?;
        click_video_action(&mut ui, "保存剪辑")?;
        wait_status(&mut ui, "已保存剪辑工程")?;
        let saved: PathBuf = dir.path().join("jump.dcut");
        let data: String = fs::read_to_string(saved).map_err(|e: Error| e.to_string())?;
        assert_eq!(
            data.lines().nth(9),
            Some(time.to_string().as_str()),
            "{rate}"
        );
    }
    Ok(())
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[test]
fn video_jump_uses_absolute_source_frames_and_preserves_the_active_cut() -> Result<(), String> {
    let dir: TempDir = video_fixture()?;
    for (width, height) in [(1280, 800), (320, 568), (740, 360)] {
        let mut studio: Studio =
            Darkroom::session_with_file(width, height, true, &dir.path().join("marks.mp4"))?;
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        let report = |e: AutomationError| e.to_string();
        ui.step_frames(5).map_err(report)?;
        for (name, value) in [("入点（秒）", "0.5"), ("出点（秒）", "1.25")] {
            let boundary: UiSelector = UiSelector::ByPlaceholder(name.into());
            ui.scroll_to_node(&boundary).map_err(report)?;
            ui.replace_text(&boundary, value).map_err(report)?;
        }
        let field: UiSelector = UiSelector::ByPlaceholder("源帧号（从 0 起）".into());
        assert!(ui.exists(&field), "{width}: missing source-frame input");
        ui.scroll_to_node(&field).map_err(report)?;
        ui.step_frames(4).map_err(report)?;
        assert!(ui.exists(&UiSelector::ByText("标称源帧 12    ·    可选 12–29".into())));
        for item in [&field, &UiSelector::ByText("跳到指定帧".into())] {
            let bounds = ui.query(item).map_err(report)?.get_screen_bounds();
            assert!(
                bounds.get_width() > 52.0
                    && bounds.get_x() >= 0.0
                    && bounds.get_y() > 0.0
                    && bounds.get_x() + bounds.get_width() <= width as f32
                    && bounds.get_y() + bounds.get_height() < height as f32 - 18.0,
                "{width}: {bounds:?}"
            );
        }
        ui.replace_text(&field, "21").map_err(report)?;
        click(&mut ui, "跳到指定帧")?;
        wait_status(&mut ui, "已读取当前帧")?;
        let blue: [u8; 4] = canvas_document_pixel(&ui, 160, 90, 80, 45)?;
        assert!(blue[2] > 230 && blue[0] < 25, "{width} {blue:?}");
        assert!(ui.exists(&UiSelector::ByText("标称源帧 21    ·    可选 12–29".into())));
        assert!(ui.exists(&UiSelector::ByTextContains(
            "0.875 s    ·    时长 0.750 s".into()
        )));
        for (input, expected) in [
            ("30", "帧号不在当前时段"),
            ("11", "帧号不在当前时段"),
            ("3.5", "请输入非负整数帧号"),
            ("-1", "请输入非负整数帧号"),
        ] {
            ui.replace_text(&field, input).map_err(report)?;
            click(&mut ui, "跳到指定帧")?;
            wait_status(&mut ui, expected)?;
            assert_eq!(canvas_document_pixel(&ui, 160, 90, 80, 45)?, blue);
            assert!(ui.exists(&UiSelector::ByText("标称源帧 21    ·    可选 12–29".into())));
        }
        assert!(
            ui.exists(&UiSelector::ByInputValue("0.5".into()))
                && ui.exists(&UiSelector::ByInputValue("1.25".into()))
        );
        click_video_action(&mut ui, "下一帧")?;
        wait_status(&mut ui, "已读取当前帧")?;
        assert!(canvas_document_pixel(&ui, 160, 90, 80, 45)?[0] > 230);
        click_video_action(&mut ui, "上一帧")?;
        wait_status(&mut ui, "已读取当前帧")?;
        assert_eq!(canvas_document_pixel(&ui, 160, 90, 80, 45)?, blue);
        assert!(!studio.has_unsaved_changes());
    }
    Ok(())
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[test]
fn video_jump_keeps_the_last_preview_when_open_or_typed_ranges_run_past_eof() -> Result<(), String>
{
    let dir: TempDir = clip_fixture(
        "tail.mkv",
        "color=c=red:s=160x90:r=24:d=2",
        &[
            "-vf",
            "drawbox=color=blue:t=fill:enable='eq(n,47)'",
            "-live",
            "1",
        ],
    )?;
    let mut studio: Studio =
        Darkroom::session_with_file(1280, 800, true, &dir.path().join("tail.mkv"))?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
    let report = |e: AutomationError| e.to_string();
    ui.step_frames(5).map_err(report)?;
    let input: UiSelector = UiSelector::ByPlaceholder("源帧号（从 0 起）".into());
    for (limit, text) in [
        ("片尾", "标称源帧 47    ·    可选 0–片尾"),
        ("3", "标称源帧 47    ·    可选 0–71"),
    ] {
        let out: UiSelector = UiSelector::ByPlaceholder("出点（秒）".into());
        ui.scroll_to_node(&out).map_err(report)?;
        ui.replace_text(&out, limit).map_err(report)?;
        for (frame, message) in [("47", "已读取当前帧"), ("48", "已到片尾")] {
            ui.scroll_to_node(&input).map_err(report)?;
            ui.replace_text(&input, frame).map_err(report)?;
            click_video_action(&mut ui, "跳到指定帧")?;
            wait_status(&mut ui, message)?;
            let pixel: [u8; 4] = canvas_document_pixel(&ui, 160, 90, 80, 45)?;
            assert!(pixel[2] > 230 && pixel[0] < 25, "{frame} {pixel:?}");
            assert!(
                ui.exists(&UiSelector::ByText(text.into())),
                "{limit}: {text}"
            );
            assert!(ui.exists(&UiSelector::ByInputValue(limit.into())));
        }
        click_video_action(&mut ui, "下一帧")?;
        wait_status(&mut ui, "已到片尾")?;
        assert!(ui.exists(&UiSelector::ByText(text.into())));
        assert!(canvas_document_pixel(&ui, 160, 90, 80, 45)?[2] > 230);
    }
    click_video_action(&mut ui, "设为出点")?;
    assert!(ui.exists(&UiSelector::ByInputValue("2".into())));
    assert!(!studio.has_unsaved_changes());
    Ok(())
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[test]
fn video_jump_keeps_crop_and_mask_on_the_processed_frame() -> Result<(), String> {
    let dir: TempDir = video_fixture()?;
    let mut studio: Studio =
        Darkroom::session_with_file(1280, 800, true, &dir.path().join("marks.mp4"))?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
    let report = |e: AutomationError| e.to_string();
    ui.step_frames(6).map_err(report)?;
    click_video_action(&mut ui, "框选裁剪")?;
    wait_status(&mut ui, "在画面上拖动")?;
    video_region_drag(&mut ui, 160, 90, (20.0, 10.0), (100.0, 60.0))?;
    click_video_action(&mut ui, "框选蒙版")?;
    wait_status(&mut ui, "在画面上拖动")?;
    video_region_drag(&mut ui, 80, 50, (10.0, 10.0), (40.0, 40.0))?;
    click_video_action(&mut ui, "负片")?;
    let input: UiSelector = UiSelector::ByPlaceholder("源帧号（从 0 起）".into());
    ui.scroll_to_node(&input).map_err(report)?;
    ui.replace_text(&input, "21").map_err(report)?;
    click_video_action(&mut ui, "跳到指定帧")?;
    wait_status(&mut ui, "已读取当前帧")?;
    assert!(ui.exists(&UiSelector::ByInputValue("20,10,80,50".into())));
    assert!(ui.exists(&UiSelector::ByInputValue("10,10,30,30".into())));
    let inside: [u8; 4] = canvas_document_pixel(&ui, 80, 50, 23, 21)?;
    let outside: [u8; 4] = canvas_document_pixel(&ui, 80, 50, 62, 21)?;
    assert!(
        inside[0] > 230 && inside[1] > 230 && inside[2] < 25,
        "{inside:?}"
    );
    assert!(
        outside[0] < 25 && outside[1] < 25 && outside[2] > 230,
        "{outside:?}"
    );
    assert!(!studio.has_unsaved_changes());
    Ok(())
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[test]
fn video_feather_preserves_exterior_and_blends_only_the_inner_pixel_rings() -> Result<(), String> {
    let dir: TempDir = clip_fixture("rings.mp4", "color=c=red:s=160x90:r=24:d=1", &[])?;
    let input: PathBuf = dir.path().join("rings.mp4");
    let render = |name: &str, mask: &str| -> Result<DynamicImage, String> {
        let path: PathBuf = dir.path().join(name);
        Darkroom::batch(&[
            "video".into(),
            path.to_string_lossy().into_owned(),
            input.to_string_lossy().into_owned(),
            "0.25".into(),
            "0.75".into(),
            "negative".into(),
            "1,3,63,47".into(),
            mask.into(),
        ])?;
        open(path).map_err(|e: ImageError| e.to_string())
    };
    let hard = render("hard.png", "50,38,13,9")?.to_rgb8();
    assert_eq!(render("zero.png", "50,38,13,9~0")?.to_rgb8(), hard);
    let soft = render("soft.png", "50,38,13,9~4")?.to_rgb8();
    let moved = render("moved.png", "0,0,13,9~4@hold:0:0.25:50,38:0.5:1,1")?.to_rgb8();
    assert_eq!(moved, soft);
    assert_eq!(soft.dimensions(), (63, 47));
    assert_eq!(hard.dimensions(), soft.dimensions());
    for (x, y, pixel) in soft.enumerate_pixels() {
        if !(50..=62).contains(&x) || !(38..=46).contains(&y) {
            assert_eq!(pixel, hard.get_pixel(x, y));
            continue;
        }
        let ring: u32 = (x - 50).min(62 - x).min(y - 38).min(46 - y);
        let alpha: u8 = [32, 96, 159, 223, 255][ring as usize];
        assert!(
            pixel[1].abs_diff(alpha) <= 1,
            "{x},{y}: {pixel:?}, expected {alpha}"
        );
        if ring == 4 {
            assert_eq!(pixel, hard.get_pixel(x, y));
        }
    }
    Ok(())
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[test]
fn video_feather_keeps_path_and_saved_head_when_switching_between_soft_and_hard()
-> Result<(), String> {
    let dir: TempDir = clip_fixture("red.mp4", "color=c=red:s=160x90:r=24:d=2", &[])?;
    let project: PathBuf = dir.path().join("graded.dcut");
    Darkroom::batch(&[
        "video".into(),
        project.to_string_lossy().into_owned(),
        dir.path().join("red.mp4").to_string_lossy().into_owned(),
        "0.5".into(),
        "1.5".into(),
        "negative".into(),
        "8,6,128,72".into(),
        "0,0,41,25~8@hold:0:0.5:64,16:1:32,32".into(),
        "mute".into(),
    ])?;
    let record: String = fs::read_to_string(&project).map_err(|e: Error| e.to_string())?;
    let input: UiSelector = UiSelector::ByPlaceholder("羽化像素".into());
    let report = |e: AutomationError| e.to_string();
    for (w, h) in [(1280, 800), (390, 844), (320, 568), (740, 360)] {
        let mut studio: Studio = Darkroom::session_with_file(w, h, true, &project)?;
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        ui.step_frames(6).map_err(report)?;
        assert!(ui.exists(&input), "{w}: missing editable feather width");
        assert!(ui.exists(&UiSelector::ByInputValue("0,0,41,25".into())));
        assert!(ui.exists(&UiSelector::ByInputValue("8".into())));
        let green = |app: &UiAutomator<'_>| -> Result<u8, String> {
            Ok(canvas_document_pixel(app, 128, 72, 67, 28)?[1])
        };
        assert!(
            (78..=150).contains(&green(&ui)?),
            "{w}: initial feather {}",
            green(&ui)?
        );
        click_video_action(&mut ui, "硬边")?;
        wait_status(&mut ui, "已读取当前帧")?;
        assert!(green(&ui)? > 230);
        ui.scroll_to_node(&input).map_err(report)?;
        ui.replace_text(&input, "13").map_err(report)?;
        click_video_action(&mut ui, "预览羽化")?;
        wait_status(&mut ui, "羽化请输入 0–12 的整数")?;
        assert!(ui.exists(&UiSelector::ByText("关键帧 2/3 · 64,16".into())));
        ui.scroll_to_node(&input).map_err(report)?;
        ui.replace_text(&input, "12").map_err(report)?;
        click_video_action(&mut ui, "预览羽化")?;
        wait_status(&mut ui, "已读取当前帧")?;
        assert!(
            (48..=98).contains(&green(&ui)?),
            "{w}: changed feather {}",
            green(&ui)?
        );
        let name: UiSelector = UiSelector::ByPlaceholder("剪辑工程名（.dcut）".into());
        ui.scroll_to_node(&name).map_err(report)?;
        ui.replace_text(&name, &format!("soft-{w}"))
            .map_err(report)?;
        click_video_action(&mut ui, "保存剪辑")?;
        wait_status(&mut ui, "已保存剪辑工程")?;
        let saved: String = fs::read_to_string(dir.path().join(format!("soft-{w}.dcut")))
            .map_err(|e: Error| e.to_string())?;
        assert_eq!(saved, record.replace("~8@", "~12@"));
        click_video_action(&mut ui, "下一点")?;
        wait_status(&mut ui, "已读取当前帧")?;
        assert_eq!(green(&ui)?, 0);
        assert!(canvas_document_pixel(&ui, 128, 72, 52, 44)?[1] > 230);
        click_video_action(&mut ui, "还原区域")?;
        wait_status(&mut ui, "已读取当前帧")?;
        assert!(!ui.exists(&input));
        assert!(!studio.has_unsaved_changes());
    }
    Ok(())
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[test]
fn video_feather_rejects_malformed_widths_and_leaves_no_partial_file() -> Result<(), String> {
    let dir: TempDir = clip_fixture("bad.mp4", "color=c=red:s=160x90:r=24:d=1", &[])?;
    let source: PathBuf = dir.path().join("bad.mp4");
    for (name, mask) in [
        ("a.png", "1,1,4,8~2"),
        ("b.mp4", "1,1,1,8~1"),
        ("c.dcut", "1,1,8,5~3@0:0.5:9,4"),
        ("d.png", "1,1,9,9~2~1"),
        ("e.dcut", "1,1,9,9~1.5"),
        ("f.png", "1,1,9,9~4294967296"),
        ("g.png", "1,1,9,9~"),
        ("h.png", "1,1,9,9~+1"),
        ("i.mp4", "1,1,9,9~1,2"),
        ("j.png", "1,1,9,9@0:0.5:2,3~2"),
        ("k.dcut", "-~3"),
        ("l.dcut", "1,1,9,9~1[alpha]"),
        ("m.png", "1,1,9,9~1@0:0.5:153,82"),
    ] {
        let dest: PathBuf = dir.path().join(name);
        let result = Darkroom::batch(&[
            "video".into(),
            dest.to_string_lossy().into_owned(),
            source.to_string_lossy().into_owned(),
            "0".into(),
            "eof".into(),
            "negative".into(),
            "-".into(),
            mask.into(),
        ]);
        assert!(result.is_err_and(|s: String| s.contains("MASK")), "{mask}");
        assert!(!dest.exists(), "{mask}");
    }
    Ok(())
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[test]
fn video_feather_origin_reports_invalid_width_and_recovers_without_redrawing() -> Result<(), String>
{
    let dir: TempDir = clip_fixture("origin.mp4", "color=c=red:s=160x90:r=24:d=1", &[])?;
    let video: PathBuf = dir.path().join("origin.mp4");
    let report = |e: AutomationError| e.to_string();
    let field: UiSelector = UiSelector::ByPlaceholder("羽化像素".into());
    for (w, h, invalid) in [(1280, 800, "10"), (320, 568, "1.5"), (740, 360, "-1")] {
        let mut studio: Studio = Darkroom::session_with_file(w, h, true, &video)?;
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        ui.step_frames(5).map_err(report)?;
        click_video_action(&mut ui, "负片")?;
        click_video_action(&mut ui, "框选蒙版")?;
        wait_status(&mut ui, "在画面上拖动")?;
        video_region_drag(&mut ui, 160, 90, (10.0, 10.0), (40.0, 30.0))?;
        ui.scroll_to_node(&field).map_err(report)?;
        ui.replace_text(&field, invalid).map_err(report)?;
        click_video_action(&mut ui, "记录起点")?;
        assert!(
            ui.exists(&UiSelector::ByTextContains("羽化请输入 0–9 的整数".into())),
            "{w}: got missing-mask hint for {invalid}: {}",
            ui.exists(&UiSelector::ByTextContains("先框选蒙版".into()))
        );
        assert!(ui.exists(&UiSelector::ByText("静态蒙版".into())));
        assert!(ui.exists(&UiSelector::ByInputValue(invalid.into())));
        ui.scroll_to_node(&field).map_err(report)?;
        ui.replace_text(&field, "9").map_err(report)?;
        assert!(ui.exists(&UiSelector::ByInputValue("9".into())));
        click_video_action(&mut ui, "记录起点")?;
        assert!(ui.exists(&UiSelector::ByTextContains("请先试看片帧".into())));
        assert!(ui.exists(&UiSelector::ByText("静态蒙版".into())));
        click_video_action(&mut ui, "预览羽化")?;
        wait_status(&mut ui, "已读取当前帧")?;
        click_video_action(&mut ui, "记录起点")?;
        wait_status(&mut ui, "已记录蒙版起点")?;
        assert!(ui.exists(&UiSelector::ByTextContains("起点 0.000 s".into())));
        let bounds: UiSelector = UiSelector::ByInputValue("10,10,30,20".into());
        assert!(ui.exists(&bounds));
        ui.scroll_to_node(&bounds).map_err(report)?;
        ui.replace_text(&bounds, "10,10,0,20").map_err(report)?;
        click_video_action(&mut ui, "记录起点")?;
        assert!(ui.exists(&UiSelector::ByTextContains("蒙版请输入左,上,宽,高".into())));
        assert!(ui.exists(&UiSelector::ByText("静态蒙版".into())));
    }
    Ok(())
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[test]
fn video_feather_preset_survives_a_pending_key_and_redraw_drops_invalid_input() -> Result<(), String>
{
    let dir: TempDir = clip_fixture("edge.mp4", "color=c=red:s=160x90:r=24:d=1", &[])?;
    let video: PathBuf = dir.path().join("edge.mp4");
    let project: PathBuf = video.with_extension("dcut");
    let report = |e: AutomationError| e.to_string();
    let input: UiSelector = UiSelector::ByPlaceholder("羽化像素".into());
    {
        let mut studio: Studio = Darkroom::session_with_file(1280, 800, true, &video)?;
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        ui.step_frames(5).map_err(report)?;
        click_video_action(&mut ui, "负片")?;
        click_video_action(&mut ui, "框选蒙版")?;
        wait_status(&mut ui, "在画面上拖动")?;
        video_region_drag(&mut ui, 160, 90, (40.0, 30.0), (10.0, 10.0))?;
        click_video_action(&mut ui, "柔边")?;
        wait_status(&mut ui, "已读取当前帧")?;
        click_video_action(&mut ui, "记录起点")?;
        wait_status(&mut ui, "已记录蒙版起点")?;
        click_video_action(&mut ui, "保存剪辑")?;
        wait_status(&mut ui, "已保存剪辑工程")?;
    }
    let bytes: String = fs::read_to_string(&project).map_err(|e: Error| e.to_string())?;
    assert!(bytes.ends_with("10,10,30,20~3\nkeep\n0\n0\n"), "{bytes}");
    let mut studio: Studio = Darkroom::session_with_file(1280, 800, true, &project)?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
    ui.step_frames(5).map_err(report)?;
    assert!(ui.exists(&UiSelector::ByTextContains("起点 0.000 s".into())));
    assert!(ui.exists(&UiSelector::ByInputValue("3".into())));
    ui.scroll_to_node(&input).map_err(report)?;
    ui.replace_text(&input, "99").map_err(report)?;
    click_video_action(&mut ui, "框选蒙版")?;
    wait_status(&mut ui, "在画面上拖动")?;
    video_region_drag(&mut ui, 160, 90, (10.0, 10.0), (40.0, 30.0))?;
    assert!(ui.exists(&UiSelector::ByText("静态蒙版".into())));
    assert!(canvas_document_pixel(&ui, 160, 90, 10, 18)?[1] > 210);
    click_video_action(&mut ui, "框选蒙版")?;
    wait_status(&mut ui, "在画面上拖动")?;
    video_region_drag(&mut ui, 160, 90, (22.0, 13.0), (23.0, 30.0))?;
    assert!(ui.exists(&UiSelector::ByText("短边不足 3 像素 · 仅限硬边".into())));
    assert!(!ui.exists(&input));
    assert_eq!(
        fs::read_to_string(project).map_err(|e: Error| e.to_string())?,
        bytes
    );
    Ok(())
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
fn noise_fixture() -> Result<TempDir, String> {
    clip_fixture(
        "step.mkv",
        concat!(
            "nullsrc=s=160x90:r=12:d=1,format=gbrp,geq=",
            r"r=if(lt(X\,80)\,50\,200)+mod(X*73+Y*23\,21)-10:",
            r"g=if(lt(X\,80)\,190\,40)+mod(X*19+Y*29\,21)-10:",
            r"b=if(lt(X\,80)\,76\,226)+mod(X*47+Y*53\,21)-10"
        ),
        &["-c:v", "ffv1", "-pix_fmt", "bgr0"],
    )
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[test]
fn video_mix_interpolates_the_finished_mask_in_rgb_with_exact_endpoints() -> Result<(), String> {
    let dir: TempDir = noise_fixture()?;
    let input: PathBuf = dir.path().join("step.mkv");
    let render = |effect: &str, mask: &str| -> Result<Vec<u8>, String> {
        let path: PathBuf = dir.path().join(format!("{effect}.png"));
        Darkroom::batch(&[
            "video".into(),
            path.to_string_lossy().into_owned(),
            input.to_string_lossy().into_owned(),
            "0.25".into(),
            "0.75".into(),
            effect.into(),
            "3,5,131,81".into(),
            mask.into(),
        ])?;
        let image = open(path).map_err(|e: ImageError| e.to_string())?.to_rgb8();
        assert_eq!(image.dimensions(), (131, 81));
        Ok(image.into_raw())
    };
    let raw: Vec<u8> = render("none", "-")?;
    for (name, mask) in [
        ("mono", "-"),
        ("blur", "3,4,121,67~15"),
        ("negative", "outside:0,0,61,41~4@hold:0:0.25:70,40:0.5:0,0"),
        ("denoise-light", "75,0,1,81"),
        ("denoise", "outside:50,20,61,51~23"),
        ("denoise-strong", "25,33,106,48~18@0:0.75:0,0"),
    ] {
        let full: Vec<u8> = render(name, mask)?;
        assert_ne!(raw, full, "{name}");
        assert_eq!(raw, render(&format!("{name}@0"), mask)?);
        assert_eq!(full, render(&format!("{name}@100"), mask)?);
        let mixed: Vec<u8> = render(&format!("{name}@37"), mask)?;
        assert_ne!(mixed, raw, "{name}");
        assert_ne!(mixed, full, "{name}");
        for (i, &value) in mixed.iter().enumerate() {
            let sum: u16 = 63 * u16::from(raw[i]) + 37 * u16::from(full[i]);
            let error: u16 = (u16::from(value) * 100).abs_diff(sum);
            assert!(error <= 50, "{name} byte {i}: {value} vs {sum}/100");
        }
    }
    Ok(())
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[test]
fn video_mix_rejects_invalid_strengths_without_publishing_outputs() -> Result<(), String> {
    let dir: TempDir = noise_fixture()?;
    let source: PathBuf = dir.path().join("step.mkv");
    for token in [
        "none@50",
        "mono@",
        "mono@+1",
        "mono@-1",
        "mono@101",
        "mono@20.0",
        "blur@ 4",
        "blur@7 ",
        "blur@2@3",
        "negative@０",
        "denoise@25,negate",
        "denoise@1000",
        "denoise@0001",
    ] {
        for path in ["bad.png", "bad.mp4", "bad.dcut"] {
            let target: PathBuf = dir.path().join(path);
            let error: String = Darkroom::batch(&[
                "video".into(),
                target.to_string_lossy().into_owned(),
                source.to_string_lossy().into_owned(),
                "0.25".into(),
                "0.75".into(),
                token.into(),
                "-".into(),
                "-".into(),
            ])
            .expect_err("invalid strength must fail");
            assert!(error.contains("EFFECT"), "{token}: {error}");
            assert!(!target.exists(), "{token} created {path}");
        }
    }
    Ok(())
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[test]
fn video_mix_preserves_the_effect_at_zero_and_restores_a_custom_strength() -> Result<(), String> {
    let dir: TempDir = noise_fixture()?;
    let source: PathBuf = dir.path().join("step.mkv");
    let percent: UiSelector = UiSelector::ByPlaceholder("强度（0–100）".into());
    let name: UiSelector = UiSelector::ByPlaceholder("剪辑工程名（.dcut）".into());
    let report = |e: AutomationError| e.to_string();
    for (w, h) in [(1280, 800), (390, 844), (320, 568), (740, 360)] {
        let mut studio: Studio = Darkroom::session_with_file(w, h, true, &source)?;
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        ui.step_frames(5).map_err(report)?;
        let sample = |ui: &UiAutomator<'_>| canvas_document_pixel(ui, 160, 90, 35, 28);
        let initial: [u8; 4] = sample(&ui)?;
        click_video_action(&mut ui, "负片")?;
        wait_status(&mut ui, "已读取当前帧")?;
        let full: [u8; 4] = sample(&ui)?;
        assert!(full[0] > initial[0] + 80);
        assert!(ui.exists(&percent), "missing strength input at {w}");
        click_video_action(&mut ui, "0%")?;
        wait_status(&mut ui, "已读取当前帧")?;
        assert_eq!(initial, sample(&ui)?);
        assert!(ui.exists(&UiSelector::ByText("当前特效 · 负片".into())));
        click_video_action(&mut ui, "50%")?;
        wait_status(&mut ui, "已读取当前帧")?;
        let half: [u8; 4] = sample(&ui)?;
        assert!(
            half[..3].iter().all(|v: &u8| v.abs_diff(128) <= 1),
            "{half:?}"
        );
        click_video_action(&mut ui, "100%")?;
        wait_status(&mut ui, "已读取当前帧")?;
        assert_eq!(full, sample(&ui)?);
        ui.scroll_to_node(&percent).map_err(report)?;
        ui.replace_text(&percent, "37").map_err(report)?;
        click_video_action(&mut ui, "预览强度")?;
        wait_status(&mut ui, "已读取当前帧")?;
        let mixed: [u8; 4] = sample(&ui)?;
        assert!(initial[0] < mixed[0] && mixed[0] < half[0], "{mixed:?}");
        click_video_action(&mut ui, "原色")?;
        wait_status(&mut ui, "已读取当前帧")?;
        assert_eq!(initial, sample(&ui)?);
        click_video_action(&mut ui, "负片")?;
        wait_status(&mut ui, "已读取当前帧")?;
        assert_eq!(mixed, sample(&ui)?);
        let stem: String = format!("mix-{w}");
        ui.scroll_to_node(&name).map_err(report)?;
        ui.replace_text(&name, &stem).map_err(report)?;
        click_video_action(&mut ui, "保存剪辑")?;
        wait_status(&mut ui, "已保存剪辑工程")?;
        let project: PathBuf = dir.path().join(format!("{stem}.dcut"));
        let record: String = fs::read_to_string(&project).map_err(|e: Error| e.to_string())?;
        assert_eq!(record.lines().nth(5), Some("negative@37"));
        let mut opened: Studio = Darkroom::session_with_file(w, h, true, &project)?;
        let mut proof: UiAutomator<'_> = UiAutomator::new(opened.get_mut_app());
        proof.step_frames(5).map_err(report)?;
        assert_eq!(mixed, sample(&proof)?);
        assert!(proof.exists(&UiSelector::ByText("特效强度 · 37%".into())));
        assert!(!studio.has_unsaved_changes());
    }
    Ok(())
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[test]
fn video_mix_blocks_invalid_input_and_recovers_a_bypassed_motion_edit() -> Result<(), String> {
    let dir: TempDir = clip_fixture("key.mp4", "color=c=red:s=160x90:r=24:d=2", &[])?;
    let input: PathBuf = dir.path().join("base.dcut");
    let target: PathBuf = dir.path().join("paused.dcut");
    Darkroom::batch(&[
        "video".into(),
        input.to_string_lossy().into_owned(),
        dir.path().join("key.mp4").to_string_lossy().into_owned(),
        "0.5".into(),
        "1.5".into(),
        "negative@75".into(),
        "8,6,128,72".into(),
        "outside:0,0,41,25~8@hold:0:0.5:64,16:1:32,32".into(),
        "mute".into(),
    ])?;
    let record: String = fs::read_to_string(&input).map_err(|e: Error| e.to_string())?;
    let report = |e: AutomationError| e.to_string();
    let sample = |app: &UiAutomator<'_>, x: u32, y: u32| -> Result<u8, String> {
        Ok(canvas_document_pixel(app, 128, 72, x, y)?[1])
    };
    let mut studio: Studio = Darkroom::session_with_file(320, 568, true, &input)?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
    ui.step_frames(5).map_err(report)?;
    assert!(sample(&ui, 84, 28)? < 10 && sample(&ui, 8, 28)?.abs_diff(191) < 4);
    let name: UiSelector = UiSelector::ByPlaceholder("剪辑工程名（.dcut）".into());
    ui.scroll_to_node(&name).map_err(report)?;
    ui.replace_text(&name, "paused").map_err(report)?;
    let strength: UiSelector = UiSelector::ByPlaceholder("强度（0–100）".into());
    ui.scroll_to_node(&strength).map_err(report)?;
    ui.replace_text(&strength, "101").map_err(report)?;
    click_video_action(&mut ui, "保存剪辑")?;
    wait_status(&mut ui, "强度请输入 0–100 的整数")?;
    assert!(!target.exists());
    click_video_action(&mut ui, "0%")?;
    wait_status(&mut ui, "已读取当前帧")?;
    assert!(sample(&ui, 8, 28)? < 10);
    click_video_action(&mut ui, "保存剪辑")?;
    wait_status(&mut ui, "已保存剪辑工程")?;
    assert_eq!(
        fs::read_to_string(&target).map_err(|e: Error| e.to_string())?,
        record.replace("negative@75", "negative@0")
    );
    let mut restored: Studio = Darkroom::session_with_file(320, 568, true, &target)?;
    let mut app: UiAutomator<'_> = UiAutomator::new(restored.get_mut_app());
    app.step_frames(5).map_err(report)?;
    assert!(sample(&app, 8, 28)? < 10);
    click_video_action(&mut app, "100%")?;
    wait_status(&mut app, "已读取当前帧")?;
    assert!(sample(&app, 84, 28)? < 10 && sample(&app, 8, 28)? > 245);
    click_video_action(&mut app, "下一点")?;
    wait_status(&mut app, "已读取当前帧")?;
    assert!(sample(&app, 52, 44)? < 10 && sample(&app, 84, 28)? > 245);
    Ok(())
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
fn audio_fixture() -> Result<TempDir, String> {
    clip_fixture(
        "sound.mkv",
        "testsrc2=s=160x90:r=24:d=2[out0];sine=f=800:sample_rate=48000:d=2[out1]",
        &["-c:a", "pcm_s16le"],
    )
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[test]
fn video_audio_envelope_round_trips_and_preserves_legacy_defaults() -> Result<(), String> {
    let dir: TempDir = audio_fixture()?;
    let write = |name: &str, flag: &str| -> Result<Vec<u8>, String> {
        let path: PathBuf = dir.path().join(name);
        let mut args: Vec<String> = vec![
            "video".into(),
            path.to_string_lossy().into_owned(),
            dir.path().join("sound.mkv").to_string_lossy().into_owned(),
            "0.25".into(),
            "1.75".into(),
            "mono@0=0:1=100".into(),
            "-".into(),
            "0,0,21,17~4@0:1:60,50".into(),
        ];
        if !flag.is_empty() {
            args.push(flag.into());
        }
        Darkroom::batch(&args)?;
        fs::read(path).map_err(|e: Error| e.to_string())
    };
    let setting: &str = "audio:60:250:500";
    let plain: Vec<u8> = write("base.mp4", "")?;
    let faded: Vec<u8> = write("faded.mp4", setting)?;
    assert_ne!(plain, faded);
    assert_eq!(plain, write("default.mp4", "audio:100:0:0")?);
    let project: Vec<u8> = write("faded.dcut", setting)?;
    let text: String = String::from_utf8(project).or(Err("invalid project text"))?;
    assert_eq!(text.lines().nth(8), Some(setting));
    let output: PathBuf = dir.path().join("reopened.mp4");
    Darkroom::batch(&[
        "render".into(),
        output.to_string_lossy().into_owned(),
        dir.path().join("faded.dcut").to_string_lossy().into_owned(),
    ])?;
    assert_eq!(fs::read(output).map_err(|e: Error| e.to_string())?, faded);
    assert_eq!(
        write("normal.dcut", "")?,
        write("unity.dcut", "audio:100:0:0")?
    );
    assert_eq!(
        write("plain-mute.dcut", "mute")?,
        write("unity-mute.dcut", "mute:100:0:0")?
    );
    assert_eq!(
        write("plain-mute.mp4", "mute")?,
        write("muted.mp4", "mute:60:250:500")?
    );
    assert_eq!(write("plain.png", "")?, write("faded.png", setting)?);
    Ok(())
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[test]
fn video_audio_rejects_unusable_envelopes_before_publishing_a_file() -> Result<(), String> {
    let dir: TempDir = audio_fixture()?;
    let input: String = dir.path().join("sound.mkv").to_string_lossy().into_owned();
    let write = |file: &Path, source: &str, end: &str, setting: &str| -> Result<String, String> {
        Darkroom::batch(&[
            "video".into(),
            file.to_string_lossy().into_owned(),
            source.into(),
            "0.2".into(),
            end.into(),
            "none".into(),
            "-".into(),
            "-".into(),
            setting.into(),
        ])
    };
    let plain: PathBuf = dir.path().join("valid.dcut");
    write(&plain, &input, "0.3", "audio:200:25:75")?;
    let bytes: String = fs::read_to_string(&plain).map_err(|e: Error| e.to_string())?;
    let bad: PathBuf = dir.path().join("bad.dcut");
    let out: PathBuf = dir.path().join("out.mp4");
    for setting in [
        "audio:100:25:76",
        "mute:23:101:0",
        "audio:201:0:0",
        "audio:200:0:600001",
        "audio:0::0",
        "audio:100:0:0:1",
        "audio:0:2.5:1",
        "audio:100:0:+1",
        "audio:１００:0:0",
        "audio:50:0:-1",
        "audio:50:0:0 ",
        "audio:50:0:0,atrim=end=0.1",
        "mute:1:4294967297:20",
        "audio:100:0",
    ] {
        for path in [&out, &bad] {
            assert!(write(path, &input, "0.3", setting).is_err(), "{setting}");
            assert!(!path.exists());
        }
        fs::write(&bad, bytes.replace("audio:200:25:75", setting))
            .map_err(|e: Error| e.to_string())?;
        assert!(
            Darkroom::batch(&[
                "render".into(),
                out.to_string_lossy().into_owned(),
                bad.to_string_lossy().into_owned()
            ])
            .is_err()
        );
        assert!(!out.exists());
        fs::remove_file(&bad).map_err(|e: Error| e.to_string())?;
    }
    let silent: TempDir = video_fixture()?;
    let silent_path: String = silent
        .path()
        .join("marks.mp4")
        .to_string_lossy()
        .into_owned();
    for path in [&out, &bad] {
        assert!(write(path, &input, "eof", "audio:70:0:100").is_err());
        assert!(!path.exists());
        assert!(write(path, &input, "eof", "audio:70:1900:0").is_err());
        assert!(!path.exists());
    }
    for file in ["no-sound.dcut", "no-sound.mp4"] {
        let path: PathBuf = silent.path().join(file);
        assert!(write(&path, &silent_path, "1.0", "audio:50:100:150").is_err());
        assert!(!path.exists());
    }
    write(&out, &input, "eof", "audio:0:100:0")?;
    assert!(out.exists());
    Ok(())
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[test]
fn video_audio_controls_keep_volume_fades_and_playhead_in_all_layouts() -> Result<(), String> {
    let dir: TempDir = audio_fixture()?;
    let input: PathBuf = dir.path().join("sound.mkv");
    let report = |e: AutomationError| e.to_string();
    let type_in = |ui: &mut UiAutomator<'_>, name: &str, value: &str| -> Result<(), String> {
        let sel: UiSelector = UiSelector::ByPlaceholder(name.into());
        ui.scroll_to_node(&sel).map_err(report)?;
        ui.replace_text(&sel, value).map_err(report)?;
        ui.step_frames(3).map_err(report)?;
        Ok(())
    };
    let save = |ui: &mut UiAutomator<'_>, name: &str| -> Result<Vec<String>, String> {
        type_in(ui, "剪辑工程名（.dcut）", name)?;
        click_video_action(ui, "保存剪辑")?;
        wait_status(ui, "已保存剪辑工程")?;
        let data: String = fs::read_to_string(dir.path().join(format!("{name}.dcut")))
            .map_err(|e: Error| e.to_string())?;
        Ok(data.lines().map(str::to_owned).collect())
    };
    for (w, h) in [(1280, 800), (390, 844), (320, 568), (740, 360)] {
        let mut studio: Studio = Darkroom::session_with_file(w, h, true, &input)?;
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        ui.step_frames(5).map_err(report)?;
        type_in(&mut ui, "源帧号（从 0 起）", "21")?;
        click_video_action(&mut ui, "跳到指定帧")?;
        wait_status(&mut ui, "已读取当前帧")?;
        let pixel: [u8; 4] = canvas_document_pixel(&ui, 160, 90, 65, 31)?;
        for action in ["首尾 250 ms", "还原原声"] {
            ui.scroll_to_node(&UiSelector::ByText(action.into()))
                .map_err(report)?;
            ui.step_frames(3).map_err(report)?;
            let [x, y, width, height]: [f32; 4] = stack_control_bounds(&ui, action)?;
            assert!(
                x >= 0.0
                    && y >= 0.0
                    && width > 0.0
                    && height > 0.0
                    && x + width <= w as f32
                    && y + height <= h as f32 - 20.0,
                "{action} at {x},{y},{width},{height} on {w}×{h}"
            );
        }
        click_video_action(&mut ui, "首尾 250 ms")?;
        assert!(ui.exists(&UiSelector::ByText("100% · 淡入 250 / 淡出 250 ms".into())));
        type_in(&mut ui, "原声音量（%）", "201")?;
        let bad: String = format!("invalid-{w}");
        type_in(&mut ui, "剪辑工程名（.dcut）", &bad)?;
        click_video_action(&mut ui, "保存剪辑")?;
        wait_status(&mut ui, "整数：音量 0–200，淡化 0–600000")?;
        assert!(!dir.path().join(format!("{bad}.dcut")).exists());
        click_video_action(&mut ui, "试看片帧")?;
        wait_status(&mut ui, "已读取当前帧")?;
        assert_eq!(canvas_document_pixel(&ui, 160, 90, 65, 31)?, pixel);
        type_in(&mut ui, "原声音量（%）", "65")?;
        type_in(&mut ui, "淡入（毫秒）", "320")?;
        type_in(&mut ui, "淡出（毫秒）", "580")?;
        click_video_action(&mut ui, "静音")?;
        assert_eq!(canvas_document_pixel(&ui, 160, 90, 65, 31)?, pixel);
        let stem: String = format!("muted-{w}");
        let mut record: Vec<String> = save(&mut ui, &stem)?;
        assert_eq!(record[8], "mute:65:320:580");
        assert_eq!(record[9], "0.875");
        click_video_action(&mut ui, "还原原声")?;
        assert!(ui.exists(&UiSelector::ByText("100% · 淡入 0 / 淡出 0 ms".into())));
        click_video_action(&mut ui, "读取剪辑")?;
        wait_status(&mut ui, "已打开剪辑工程")?;
        assert!(ui.exists(&UiSelector::ByText("静音 · 导出时移除音轨".into())));
        click_video_action(&mut ui, "静音")?;
        assert!(ui.exists(&UiSelector::ByText("65% · 淡入 320 / 淡出 580 ms".into())));
        record[8] = "audio:65:320:580".into();
        assert_eq!(save(&mut ui, &format!("restored-{w}"))?, record);
        assert_eq!(canvas_document_pixel(&ui, 160, 90, 65, 31)?, pixel);
    }
    Ok(())
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[test]
fn video_mix_keeps_full_strength_projects_legacy_readable_and_rejects_bad_replays()
-> Result<(), String> {
    let dir: TempDir = noise_fixture()?;
    let save = |name: &str, preset: &str| -> Result<String, String> {
        let path: PathBuf = dir.path().join(name);
        Darkroom::batch(&[
            "video".into(),
            path.to_string_lossy().into_owned(),
            dir.path().join("step.mkv").to_string_lossy().into_owned(),
            "0.25".into(),
            "0.75".into(),
            preset.into(),
            "-".into(),
            "2,1,51,33~4".into(),
        ])?;
        fs::read_to_string(path).map_err(|e: Error| e.to_string())
    };
    let legacy: String = save("plain.dcut", "mono")?;
    let full: String = save("full.dcut", "mono@100")?;
    assert_eq!(legacy, full);
    let bad: PathBuf = dir.path().join("altered.dcut");
    fs::write(&bad, legacy.replace("\nmono\n", "\nmono@101\n"))
        .map_err(|e: Error| e.to_string())?;
    let output: PathBuf = dir.path().join("altered.png");
    let error: String = Darkroom::batch(&[
        "render".into(),
        output.to_string_lossy().into_owned(),
        bad.to_string_lossy().into_owned(),
    ])
    .expect_err("corrupt intensity must prevent replay");
    assert!(error.contains("EFFECT"));
    assert!(!output.exists());
    Ok(())
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[test]
fn video_strength_keys_interpolate_in_source_time_and_hold_at_both_ends() -> Result<(), String> {
    let dir: TempDir = clip_fixture("slope.mp4", "testsrc2=s=96x64:r=24:d=2", &[])?;
    let input: PathBuf = dir.path().join("slope.mp4");
    let render = |effect: &str, frame: u32, name: &str| -> Result<Vec<u8>, String> {
        let target: PathBuf = dir.path().join(format!("{name}-{frame}.png"));
        Darkroom::batch(&[
            "video".into(),
            target.to_string_lossy().into_owned(),
            input.to_string_lossy().into_owned(),
            (f64::from(frame) / 24.0).to_string(),
            ((f64::from(frame) + 1.0) / 24.0).to_string(),
            effect.into(),
            "1,3,87,59".into(),
            "outside:0,0,19,23~7@0:1.5:68,36".into(),
        ])?;
        let image = open(target)
            .map_err(|e: ImageError| e.to_string())?
            .to_rgb8();
        assert_eq!(image.dimensions(), (87, 59));
        Ok(image.into_raw())
    };
    for (frame, level) in [
        (3, 0_u16),
        (6, 0),
        (9, 25),
        (15, 75),
        (18, 100),
        (22, 100),
        (24, 100),
        (30, 65),
        (36, 30),
        (45, 30),
    ] {
        let original: Vec<u8> = render("none", frame, "raw")?;
        let full: Vec<u8> = render("negative", frame, "full")?;
        assert_ne!(original, full);
        let actual: Vec<u8> = render("negative@0.25=0:0.75=100:1=100:1.5=30", frame, "fade")?;
        for (i, &value) in actual.iter().enumerate() {
            let expected: u16 = (100 - level) * u16::from(original[i]) + level * u16::from(full[i]);
            let error: u16 = (100 * u16::from(value)).abs_diff(expected);
            let bound: u16 = if level == 0 || level == 100 || original[i] == full[i] {
                0
            } else {
                100
            };
            assert!(
                error <= bound,
                "frame {frame}, channel {i}: {value}, expected {expected}/100"
            );
        }
    }
    assert_eq!(
        render("mono@37", 12, "fixed")?,
        render("mono@0.25=37", 12, "anchor")?
    );
    Ok(())
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[test]
fn video_strength_keys_require_ordered_bounded_records_and_round_trip_sixteen_points()
-> Result<(), String> {
    let dir: TempDir = video_fixture()?;
    let source: PathBuf = dir.path().join("marks.mp4");
    let project: PathBuf = dir.path().join("path.dcut");
    let save = |effect: &str| {
        Darkroom::batch(&[
            "video".into(),
            project.to_string_lossy().into_owned(),
            source.to_string_lossy().into_owned(),
            "0.25".into(),
            "1.25".into(),
            effect.into(),
            "-".into(),
            "-".into(),
        ])
    };
    let points: String = (0..16)
        .map(|n: u8| format!("{}={}", f64::from(n) / 10.0, n * 6))
        .collect::<Vec<String>>()
        .join(":");
    for bad in [
        "none@0=10",
        "mono@0=100:0=20",
        "blur@1=100:0.5=50",
        "mono@0=10:",
        "negative@0=0:2",
        "mono@0=0:1=+15",
        "mono@0=0:1=101",
        "mono@0=0:1=1.5",
        "mono@nan=0",
        "mono@1e3=50",
        "mono@-0=30",
        "mono@0=2,negate",
        "mono@0==1",
        "mono@0=０",
        "mono@0=5::2=1",
        &format!("mono@{points}:1.6=96"),
    ] {
        assert!(
            save(bad).expect_err("invalid path").contains("EFFECT"),
            "{bad}"
        );
        assert!(!project.exists());
    }
    let effect: String = format!("mono@{points}");
    save(&effect)?;
    let record: String = fs::read_to_string(&project).map_err(|e: Error| e.to_string())?;
    assert_eq!(record.lines().nth(5), Some(effect.as_str()));
    let out: PathBuf = dir.path().join("path.png");
    let render = || {
        Darkroom::batch(&[
            "render".into(),
            out.to_string_lossy().into_owned(),
            project.to_string_lossy().into_owned(),
        ])
    };
    fs::write(&project, record.replace("1.5=90", "1.4=90")).map_err(|e: Error| e.to_string())?;
    assert!(
        render()
            .expect_err("duplicate key in edited record")
            .contains("EFFECT")
    );
    assert!(!out.exists());
    fs::write(&project, record).map_err(|e: Error| e.to_string())?;
    render()?;
    assert!(out.is_file());
    Ok(())
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[test]
fn video_strength_keys_can_be_inserted_replaced_reopened_and_flattened_in_all_layouts()
-> Result<(), String> {
    let dir: TempDir = clip_fixture("fade.mp4", "color=c=red:s=160x90:r=24:d=2", &[])?;
    let input: PathBuf = dir.path().join("fade.mp4");
    let name: UiSelector = UiSelector::ByPlaceholder("剪辑工程名（.dcut）".into());
    let draft: UiSelector = UiSelector::ByPlaceholder("新强度（0–100）".into());
    let report = |e: AutomationError| e.to_string();
    let action = |ui: &mut UiAutomator<'_>, text: &str| -> Result<(), String> {
        click_video_action(ui, text)?;
        wait_status(ui, "已读取当前帧")
    };
    let green = |ui: &UiAutomator<'_>| -> Result<u8, String> {
        Ok(canvas_document_pixel(ui, 160, 90, 60, 28)?[1])
    };
    let jump = |ui: &mut UiAutomator<'_>, number: &str| -> Result<(), String> {
        let frame: UiSelector = UiSelector::ByPlaceholder("源帧号（从 0 起）".into());
        ui.scroll_to_node(&frame).map_err(report)?;
        ui.replace_text(&frame, number).map_err(report)?;
        action(ui, "跳到指定帧")
    };
    for (w, h) in [(1280, 800), (390, 844), (320, 568), (740, 360)] {
        let mut studio: Studio = Darkroom::session_with_file(w, h, true, &input)?;
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        ui.step_frames(5).map_err(report)?;
        action(&mut ui, "负片")?;
        action(&mut ui, "0%")?;
        action(&mut ui, "记录强度")?;
        jump(&mut ui, "24")?;
        action(&mut ui, "100%")?;
        assert!(green(&ui)? > 248);
        jump(&mut ui, "12")?;
        assert!(green(&ui)?.abs_diff(128) <= 2);
        assert!(ui.exists(&UiSelector::ByText("当前强度 · 50% · 2 点".into())));
        ui.scroll_to_node(&draft).map_err(report)?;
        ui.replace_text(&draft, "101").map_err(report)?;
        click_video_action(&mut ui, "写入此帧")?;
        wait_status(&mut ui, "强度请输入 0–100 的整数")?;
        assert!(green(&ui)?.abs_diff(128) <= 2);
        ui.replace_text(&draft, "35").map_err(report)?;
        action(&mut ui, "写入此帧")?;
        assert!(green(&ui)?.abs_diff(89) <= 2);
        action(&mut ui, "50%")?;
        assert!(ui.exists(&UiSelector::ByText("当前强度 · 50% · 3 点".into())));
        action(&mut ui, "前一强度点")?;
        assert!(green(&ui)? < 8);
        action(&mut ui, "后一强度点")?;
        assert!(green(&ui)?.abs_diff(128) <= 2);
        action(&mut ui, "删除此点")?;
        jump(&mut ui, "6")?;
        assert!(green(&ui)?.abs_diff(64) <= 2);
        let stem: String = format!("keys-{w}");
        ui.scroll_to_node(&name).map_err(report)?;
        ui.replace_text(&name, &stem).map_err(report)?;
        click_video_action(&mut ui, "保存剪辑")?;
        wait_status(&mut ui, "已保存剪辑工程")?;
        let path: PathBuf = dir.path().join(format!("{stem}.dcut"));
        let record: String = fs::read_to_string(&path).map_err(|e: Error| e.to_string())?;
        assert_eq!(record.lines().nth(5), Some("negative@0=0:1=100"));
        assert_eq!(record.lines().nth(9), Some("0.25"));
        let mut restored: Studio = Darkroom::session_with_file(w, h, true, &path)?;
        let mut app: UiAutomator<'_> = UiAutomator::new(restored.get_mut_app());
        app.step_frames(5).map_err(report)?;
        assert!(green(&app)?.abs_diff(64) <= 2);
        action(&mut app, "固定当前强度")?;
        jump(&mut app, "24")?;
        assert!(green(&app)?.abs_diff(64) <= 2);
        assert!(app.exists(&UiSelector::ByText("特效强度 · 25%".into())));
        assert!(!app.exists(&draft));
    }
    Ok(())
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[test]
fn video_strength_keys_edit_the_reached_fractional_marker_without_moving_the_mask()
-> Result<(), String> {
    let dir: TempDir = clip_fixture("keys.mp4", "color=c=red:s=160x90:r=24:d=2", &[])?;
    let path: PathBuf = dir.path().join("base.dcut");
    let levels: &str = "negative@0=0:0.3=100:0.9=0";
    Darkroom::batch(&[
        "video".into(),
        path.to_string_lossy().into_owned(),
        dir.path().join("keys.mp4").to_string_lossy().into_owned(),
        "0".into(),
        "1.5".into(),
        levels.into(),
        "8,6,128,72".into(),
        "outside:0,0,41,25~8@hold:0:0.5:64,16:1:32,32".into(),
        "mute".into(),
    ])?;
    let report = |e: AutomationError| e.to_string();
    let mut studio: Studio = Darkroom::session_with_file(320, 568, true, &path)?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
    ui.step_frames(5).map_err(report)?;
    for step in ["后一强度点", "50%"] {
        click_video_action(&mut ui, step)?;
        wait_status(&mut ui, "已读取当前帧")?;
    }
    let name: UiSelector = UiSelector::ByPlaceholder("剪辑工程名（.dcut）".into());
    let save = |ui: &mut UiAutomator<'_>, stem: &str| -> Result<Vec<String>, String> {
        ui.scroll_to_node(&name).map_err(report)?;
        ui.replace_text(&name, stem).map_err(report)?;
        click_video_action(ui, "保存剪辑")?;
        wait_status(ui, "已保存剪辑工程")?;
        let record: String = fs::read_to_string(dir.path().join(format!("{stem}.dcut")))
            .map_err(|e: Error| e.to_string())?;
        Ok(record.lines().map(str::to_owned).collect())
    };
    let changed: Vec<String> = save(&mut ui, "updated")?;
    assert_eq!(changed[5], "negative@0=0:0.3=50:0.9=0");
    assert_eq!(changed[9], (7.0_f64 / 24.0).to_string());
    assert_eq!(
        changed[6..9],
        [
            "8,6,128,72",
            "outside:0,0,41,25~8@hold:0:0.5:64,16:1:32,32",
            "mute"
        ]
    );
    click_video_action(&mut ui, "删除此点")?;
    wait_status(&mut ui, "已读取当前帧")?;
    let removed: Vec<String> = save(&mut ui, "removed")?;
    assert_eq!(removed[5], "negative@0=0:0.9=0");
    assert_eq!(changed[6..], removed[6..]);
    Ok(())
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
fn temporal_fixture() -> Result<TempDir, String> {
    clip_fixture(
        "pulses.mkv",
        concat!(
            "nullsrc=s=160x90:r=10:d=2,format=gbrp,geq=",
            r"r=if(lt(N\,13)\,60\,210)+10*eq(N\,9):",
            r"g=if(lt(X\,70)\,194\,43)-10*eq(N\,9):",
            r"b=if(between(X\,N*6\,N*6+5)\,224\,44)+5*eq(N\,9)"
        ),
        &["-c:v", "ffv1", "-pix_fmt", "bgr0"],
    )
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[test]
fn video_temporal_denoise_uses_only_adjacent_frames_inside_the_cut() -> Result<(), String> {
    let dir: TempDir = temporal_fixture()?;
    let clip: PathBuf = dir.path().join("pulses.mkv");
    let still = |name: &str, start: &str, end: &str, effect: &str| -> Result<[u8; 3], String> {
        let output: PathBuf = dir.path().join(format!("{name}.png"));
        Darkroom::batch(&[
            "video".into(),
            output.to_string_lossy().into_owned(),
            clip.to_string_lossy().into_owned(),
            start.into(),
            end.into(),
            effect.into(),
            "-".into(),
            "-".into(),
        ])?;
        let image = open(output)
            .map_err(|e: ImageError| e.to_string())?
            .to_rgb8();
        assert_eq!(image.dimensions(), (160, 90));
        if name == "first" {
            assert_eq!(image.get_pixel(70, 40).0, [66, 37, 48]);
        }
        Ok(image.get_pixel(100, 40).0)
    };
    let fx: &str = "denoise-temporal";
    let pulse: [u8; 3] = [70, 33, 49];
    assert_eq!(still("original", "0.9", "1.6", "none")?, pulse);
    assert_eq!(still("single", "0.9", "1.0", fx)?, pulse);
    assert_eq!(still("first", "0.9", "1.6", fx)?, [66, 37, 47]);
    assert_eq!(still("zero", "0.9", "1.6", "denoise-temporal@0")?, pulse);
    assert_eq!(still("before", "0.7", "0.9", fx)?, [60, 43, 44]);
    assert_eq!(still("before-cut", "1.2", "1.8", fx)?, [60, 43, 44]);
    assert_eq!(still("after-cut", "1.3", "eof", fx)?, [210, 43, 44]);
    Ok(())
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[test]
fn video_temporal_project_at_playhead_matches_the_middle_of_its_trim() -> Result<(), String> {
    let dir: TempDir = temporal_fixture()?;
    let file: PathBuf = dir.path().join("pulses.mkv");
    let cut: PathBuf = dir.path().join("middle.dcut");
    let still: PathBuf = dir.path().join("proof.png");
    let mut args: Vec<String> = vec![
        "video".into(),
        cut.to_string_lossy().into_owned(),
        file.to_string_lossy().into_owned(),
        "0.2".into(),
        "1.6".into(),
        "denoise-temporal@0.5=0:0.9=100:1.2=20".into(),
        "3,1,151,79".into(),
        "outside:0,0,27,25~6@hold:0:0.9:24,25:1:120,0".into(),
    ];
    Darkroom::batch(&args)?;
    let text: String = fs::read_to_string(&cut).map_err(|e: Error| e.to_string())?;
    let mut record: Vec<&str> = text.lines().collect();
    assert_eq!(record[9], "0.2");
    record[9] = "0.9";
    fs::write(&cut, format!("{}\n", record.join("\n"))).map_err(|e: Error| e.to_string())?;
    Darkroom::batch(&[
        "render".into(),
        still.to_string_lossy().into_owned(),
        cut.to_string_lossy().into_owned(),
    ])?;
    let image = open(&still)
        .map_err(|e: ImageError| e.to_string())?
        .to_rgb8();
    assert_eq!(image.dimensions(), (151, 79));
    assert_eq!(image.get_pixel(97, 39).0, [62, 41, 45]);
    assert_eq!(image.get_pixel(34, 37).0, [70, 184, 49]);
    assert_eq!(image.get_pixel(52, 39).0, [62, 192, 229]);
    let proof: PathBuf = dir.path().join("direct.png");
    args[1] = proof.to_string_lossy().into_owned();
    args[3] = "0.9".into();
    args.push("from:0.2".into());
    Darkroom::batch(&args)?;
    assert_eq!(
        fs::read(&still).map_err(|e: Error| e.to_string())?,
        fs::read(&proof).map_err(|e: Error| e.to_string())?
    );
    for (name, start) in [
        ("bad.png", "from:0.901"),
        ("minus.png", "from:-1"),
        ("tail.png", "from:0,negate"),
        ("video.mp4", "from:0"),
        ("bad.dcut", "from:0.1"),
    ] {
        let path: PathBuf = dir.path().join(name);
        args[1] = path.to_string_lossy().into_owned();
        args[8] = start.into();
        assert!(Darkroom::batch(&args).is_err());
        assert!(!path.exists());
    }
    Ok(())
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[test]
fn video_temporal_sparse_seek_preserves_history_and_rejects_gaps() -> Result<(), String> {
    let dir: TempDir = clip_fixture(
        "sparse.mkv",
        "nullsrc=s=160x90:r=10:d=2,format=gbrp,geq=r=60+10*eq(N\\,9):g=43-10*eq(N\\,9):b=44+5*eq(N\\,9)",
        &[
            "-vf",
            "setpts=PTS+if(gte(N\\,9)\\,2.1/TB\\,0)",
            "-fps_mode",
            "passthrough",
            "-c:v",
            "ffv1",
            "-pix_fmt",
            "bgr0",
        ],
    )?;
    let seek = |out: &Path, at: &str, end: &str, start: &str| -> Result<String, String> {
        Darkroom::batch(&[
            "video".into(),
            out.to_string_lossy().into_owned(),
            dir.path().join("sparse.mkv").to_string_lossy().into_owned(),
            at.into(),
            end.into(),
            "denoise-temporal".into(),
            "-".into(),
            "-".into(),
            format!("from:{start}"),
        ])
    };
    for (name, at, start, expected) in [
        ("exact", "3", "0.2", [62, 41, 45]),
        ("before", "2.7", "0.2", [62, 41, 45]),
        ("trimmed", "3", "1.2", [66, 37, 47]),
    ] {
        let file: PathBuf = dir.path().join(format!("{name}.png"));
        seek(&file, at, "3.8", start)?;
        assert_eq!(
            open(&file)
                .map_err(|e: ImageError| e.to_string())?
                .to_rgb8()
                .get_pixel(42, 17)
                .0,
            expected
        );
    }
    let absent: PathBuf = dir.path().join("gap.png");
    assert!(seek(&absent, "1.5", "3", "0.2").is_err());
    assert!(!absent.exists());
    Ok(())
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[test]
fn video_temporal_preview_updates_at_the_same_head_when_the_trim_changes() -> Result<(), String> {
    let dir: TempDir = temporal_fixture()?;
    let source: PathBuf = dir.path().join("pulses.mkv");
    let report = |e: AutomationError| e.to_string();
    for (w, h) in [(1280, 800), (390, 844), (320, 568), (740, 360)] {
        let mut studio: Studio = Darkroom::session_with_file(w, h, true, &source)?;
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        ui.step_frames(5).map_err(report)?;
        let button: UiSelector = UiSelector::ByText("时域降噪".into());
        ui.scroll_to_node(&button).map_err(report)?;
        ui.step_frames(3).map_err(report)?;
        let [x, y, width, height]: [f32; 4] = stack_control_bounds(&ui, "时域降噪")?;
        assert!(
            x >= 0.0
                && y >= 0.0
                && width > 0.0
                && height > 0.0
                && x + width <= w as f32
                && y + height <= h as f32 - 20.0,
            "{x} {y} {width} {height} at {w} × {h}"
        );
        click(&mut ui, "时域降噪")?;
        let index: UiSelector = UiSelector::ByPlaceholder("源帧号（从 0 起）".into());
        ui.scroll_to_node(&index).map_err(report)?;
        ui.replace_text(&index, "9").map_err(report)?;
        click_video_action(&mut ui, "跳到指定帧")?;
        wait_status(&mut ui, "已读取当前帧")?;
        let sampled = |ui: &UiAutomator<'_>| -> Result<[u8; 4], String> {
            canvas_document_pixel(ui, 160, 90, 100, 40)
        };
        assert_eq!(sampled(&ui)?, [62, 41, 45, 255], "{w}: interior");
        let name: UiSelector = UiSelector::ByPlaceholder("剪辑工程名（.dcut）".into());
        ui.scroll_to_node(&name).map_err(report)?;
        let stem: String = format!("temporal-{w}");
        ui.replace_text(&name, &stem).map_err(report)?;
        click_video_action(&mut ui, "保存剪辑")?;
        wait_status(&mut ui, "已保存剪辑工程")?;
        let record: String = fs::read_to_string(dir.path().join(format!("{stem}.dcut")))
            .map_err(|e: Error| e.to_string())?;
        assert_eq!(record.lines().nth(5), Some("denoise-temporal"));
        assert_eq!(record.lines().nth(9), Some("0.9"));
        click_video_action(&mut ui, "设为入点")?;
        wait_status(&mut ui, "已读取当前帧")?;
        assert_eq!(sampled(&ui)?, [66, 37, 47, 255], "{w}: first");
        click_video_action(&mut ui, "设为出点")?;
        wait_status(&mut ui, "已读取当前帧")?;
        assert_eq!(sampled(&ui)?, [70, 33, 49, 255], "{w}: isolated");
        click_video_action(&mut ui, "读取剪辑")?;
        wait_status(&mut ui, "已打开剪辑工程")?;
        assert!(ui.exists(&UiSelector::ByText("当前特效 · 时域降噪".into())));
        assert_eq!(sampled(&ui)?, [62, 41, 45, 255], "{w}: restored");
    }
    Ok(())
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[test]
fn video_denoise_reduces_every_channel_without_bleeding_across_a_color_edge() -> Result<(), String>
{
    let dir: TempDir = noise_fixture()?;
    let mut previous: [u64; 3] = [u64::MAX; 3];
    for effect in ["none", "denoise-light", "denoise", "denoise-strong"] {
        let path: PathBuf = dir.path().join(format!("{effect}.png"));
        Darkroom::batch(&[
            "video".into(),
            path.to_string_lossy().into_owned(),
            dir.path().join("step.mkv").to_string_lossy().into_owned(),
            "0.25".into(),
            "0.75".into(),
            effect.into(),
            "-".into(),
            "-".into(),
        ])?;
        let frame = open(path).map_err(|e: ImageError| e.to_string())?.to_rgb8();
        assert_eq!(frame.dimensions(), (160, 90));
        let mut energy: [u64; 3] = [0; 3];
        for (x, y, pixel) in frame.enumerate_pixels() {
            let ideal: [u8; 3] = if x < 80 {
                [50, 190, 76]
            } else {
                [200, 40, 226]
            };
            for channel in 0..3 {
                let delta: u8 = pixel[channel].abs_diff(ideal[channel]);
                assert!(delta <= 11, "{effect}: {x},{y} crossed the edge {pixel:?}");
                energy[channel] += u64::from(delta).pow(2);
            }
        }
        for (error, before) in energy.into_iter().zip(previous) {
            if effect == "none" {
                assert!(error > 30 * 160 * 90, "fixture lost its grain");
            } else {
                assert!(
                    error * 5 < before * 4,
                    "{effect}: {energy:?} vs {previous:?}"
                );
            }
        }
        previous = energy;
    }
    Ok(())
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[test]
fn video_denoise_projects_keep_strength_and_use_identical_crop_edge_samples() -> Result<(), String>
{
    let dir: TempDir = noise_fixture()?;
    let clip: PathBuf = dir.path().join("step.mkv");
    let mask: &str = "outside:0,0,41,23~5@hold:0:0.25:46,21:0.5:82,47";
    for preset in ["denoise-light", "denoise", "denoise-strong"] {
        let edit = |extension: &str| -> Result<PathBuf, String> {
            let output: PathBuf = dir.path().join(format!("{preset}.{extension}"));
            Darkroom::batch(&[
                "video".into(),
                output.to_string_lossy().into_owned(),
                clip.to_string_lossy().into_owned(),
                "0.25".into(),
                "0.75".into(),
                preset.into(),
                "5,3,141,75".into(),
                mask.into(),
            ])?;
            Ok(output)
        };
        let project: PathBuf = edit("dcut")?;
        let record: String = fs::read_to_string(&project).map_err(|e: Error| e.to_string())?;
        assert_eq!(record.lines().nth(5), Some(preset));
        assert_eq!(record.lines().nth(7), Some(mask));
        let proof: PathBuf = dir.path().join(format!("{preset}-proof.png"));
        Darkroom::batch(&[
            "render".into(),
            proof.to_string_lossy().into_owned(),
            project.to_string_lossy().into_owned(),
        ])?;
        assert_eq!(
            fs::read(&proof).map_err(|e: Error| e.to_string())?,
            fs::read(edit("png")?).map_err(|e: Error| e.to_string())?
        );
    }
    Ok(())
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[test]
fn video_denoise_buttons_save_the_selected_strength_at_every_size() -> Result<(), String> {
    let dir: TempDir = noise_fixture()?;
    let source: PathBuf = dir.path().join("step.mkv");
    let name: UiSelector = UiSelector::ByPlaceholder("剪辑工程名（.dcut）".into());
    let report = |e: AutomationError| e.to_string();
    for (w, h) in [(1280, 800), (390, 844), (320, 568), (740, 360)] {
        let mut studio: Studio = Darkroom::session_with_file(w, h, true, &source)?;
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        ui.step_frames(5).map_err(report)?;
        for (title, preset) in [
            ("轻度降噪", "denoise-light"),
            ("标准降噪", "denoise"),
            ("强力降噪", "denoise-strong"),
            ("原色", "none"),
        ] {
            click_video_action(&mut ui, title)?;
            wait_status(&mut ui, "已读取当前帧")?;
            let selected: UiSelector = UiSelector::ByText(format!("当前特效 · {title}"));
            assert!(ui.exists(&selected), "{w}: {title}");
            let stem: String = format!("{preset}-{w}");
            ui.scroll_to_node(&name).map_err(report)?;
            ui.replace_text(&name, &stem).map_err(report)?;
            click_video_action(&mut ui, "保存剪辑")?;
            wait_status(&mut ui, "已保存剪辑工程")?;
            let project: PathBuf = dir.path().join(format!("{stem}.dcut"));
            let record: String = fs::read_to_string(&project).map_err(|e: Error| e.to_string())?;
            assert_eq!(record.lines().nth(5), Some(preset), "{w} {title}");
            let mut reopened: Studio = Darkroom::session_with_file(w, h, true, &project)?;
            let mut proof: UiAutomator<'_> = UiAutomator::new(reopened.get_mut_app());
            proof.step_frames(5).map_err(report)?;
            assert!(proof.exists(&selected));
            for x in [40, 109] {
                assert_eq!(
                    canvas_document_pixel(&ui, 160, 90, x, 28)?,
                    canvas_document_pixel(&proof, 160, 90, x, 28)?,
                    "{w} {title}: {x}"
                );
            }
        }
        assert!(!studio.has_unsaved_changes());
    }
    Ok(())
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[test]
fn video_denoise_burst_keeps_only_the_last_waiting_proof() -> Result<(), String> {
    let marker: &str = "DARKROOM_ISOLATED_PREVIEW_TEST";
    if var_os(marker).is_none() {
        let binary: PathBuf = current_exe().map_err(|e: Error| e.to_string())?;
        let output: Output = Command::new(binary)
            .env(marker, "1")
            .args([
                "video_denoise_burst_keeps_only_the_last_waiting_proof",
                "--test-threads=1",
            ])
            .output()
            .map_err(|e: Error| e.to_string())?;
        let transcript: String = String::from_utf8_lossy(&output.stdout).into_owned();
        assert!(
            output.status.success() && transcript.contains("1 passed"),
            "{transcript} {}",
            String::from_utf8_lossy(&output.stderr)
        );
        return Ok(());
    }
    let dir: TempDir = noise_fixture()?;
    let path: PathBuf = dir.path().join("step.mkv");
    let mut studio: Studio = Darkroom::session_with_file(390, 844, true, &path)?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
    ui.step_frames(5)
        .map_err(|e: AutomationError| e.to_string())?;
    let sample = |ui: &UiAutomator<'_>| -> Result<Vec<[u8; 4]>, String> {
        (30..46)
            .map(|x: u32| canvas_document_pixel(ui, 160, 90, x, 28))
            .collect()
    };
    click_video_action(&mut ui, "轻度降噪")?;
    wait_status(&mut ui, "已读取当前帧")?;
    let light: Vec<[u8; 4]> = sample(&ui)?;
    click_video_action(&mut ui, "强力降噪")?;
    wait_status(&mut ui, "已读取当前帧")?;
    assert_ne!(sample(&ui)?, light);
    let pool: &ResourceIsolationPool = ResourceIsolationPool::global();
    let mut gates: Vec<Sender<()>> = Vec::new();
    assert!(pool.worker_count() > 0);
    for _ in 0..pool.worker_count() {
        let (gate, hold): (Sender<()>, Receiver<()>) = mpsc::channel();
        pool.submit(ResourcePriority::Media, move || {
            let _ = hold.recv_timeout(Duration::from_secs(30));
        });
        gates.push(gate);
    }
    let before: u64 = pool.submitted_count();
    for title in ["标准降噪", "强力降噪", "轻度降噪"].repeat(4) {
        click_video_action(&mut ui, title)?;
        assert!(ui.exists(&UiSelector::ByText(format!("当前特效 · {title}"))));
    }
    let blocked: u64 = pool.submitted_count() - before;
    drop(gates);
    assert_eq!(blocked, 1, "obsolete proofs queued behind busy workers");
    wait_status(&mut ui, "已读取当前帧")?;
    assert_eq!(sample(&ui)?, light);
    assert_eq!(pool.submitted_count() - before, 2);
    assert!(!studio.has_unsaved_changes());
    Ok(())
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[test]
fn video_denoise_can_be_replaced_immediately_by_a_seek_or_another_strength() -> Result<(), String> {
    let dir: TempDir = video_fixture()?;
    let path: PathBuf = dir.path().join("marks.mp4");
    let mut studio: Studio = Darkroom::session_with_file(390, 844, true, &path)?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
    let report = |e: AutomationError| e.to_string();
    ui.step_frames(5).map_err(report)?;
    let input: UiSelector = UiSelector::ByPlaceholder("源帧号（从 0 起）".into());
    ui.scroll_to_node(&input).map_err(report)?;
    ui.replace_text(&input, "21").map_err(report)?;
    click_video_action(&mut ui, "强力降噪")?;
    click_video_action(&mut ui, "轻度降噪")?;
    assert!(ui.exists(&UiSelector::ByText("当前特效 · 轻度降噪".into())));
    click_video_action(&mut ui, "跳到指定帧")?;
    wait_status(&mut ui, "标称源帧 21")?;
    wait_status(&mut ui, "已读取当前帧")?;
    let pixel: [u8; 4] = canvas_document_pixel(&ui, 160, 90, 88, 42)?;
    assert!(pixel[0] < 20 && pixel[2] > 230, "late preview: {pixel:?}");
    assert!(!studio.has_unsaved_changes());
    Ok(())
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[test]
fn video_outside_inverts_only_the_mask_and_keeps_a_full_strength_core() -> Result<(), String> {
    let dir: TempDir = clip_fixture("corners.mp4", "testsrc2=s=160x90:r=24:d=1", &[])?;
    let source: PathBuf = dir.path().join("corners.mp4");
    let render = |effect: &str, mask: &str, name: &str| -> Result<DynamicImage, String> {
        let path: PathBuf = dir.path().join(format!("{effect}-{name}.png"));
        Darkroom::batch(&[
            "video".into(),
            path.to_string_lossy().into_owned(),
            source.to_string_lossy().into_owned(),
            "0.25".into(),
            "0.75".into(),
            effect.into(),
            "3,5,131,81".into(),
            mask.into(),
        ])?;
        open(path).map_err(|e: ImageError| e.to_string())
    };
    let original = render("none", "-", "base")?.to_rgb8();
    for effect in ["negative", "mono", "blur"] {
        let full = render(effect, "-", "base")?.to_rgb8();
        assert_ne!(full, original);
        let hard = render(effect, "outside:70,40,61,41", "edge")?.to_rgb8();
        let soft = render(
            effect,
            "outside:0,0,61,41~4@hold:0:0.25:70,40:0.5:0,0",
            "soft",
        )?
        .to_rgb8();
        assert_eq!(soft.dimensions(), (131, 81));
        assert_eq!(hard.dimensions(), soft.dimensions());
        for (x, y, pixel) in soft.enumerate_pixels() {
            let raw = original.get_pixel(x, y);
            let filtered = full.get_pixel(x, y);
            if x < 70 || y < 40 {
                assert_eq!(hard.get_pixel(x, y), filtered, "{effect} {x},{y} exterior");
                assert_eq!(pixel, filtered, "{effect} {x},{y} exterior");
                continue;
            }
            assert_eq!(hard.get_pixel(x, y), raw);
            let ring: u32 = (x - 70).min(130 - x).min(y - 40).min(80 - y);
            if ring >= 4 {
                assert_eq!(pixel, raw, "{effect} {x},{y} center");
                continue;
            }
            let weight: u32 = [32, 96, 159, 223][ring as usize];
            for channel in 0..3 {
                let expected: u32 = (weight * u32::from(raw[channel])
                    + (255 - weight) * u32::from(filtered[channel])
                    + 127)
                    / 255;
                assert!(
                    expected.abs_diff(u32::from(pixel[channel])) <= 1,
                    "{effect}: {x},{y}, channel {channel}"
                );
            }
        }
    }
    Ok(())
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[test]
fn video_outside_switch_reopens_the_same_mask_path_and_playhead_at_all_sizes() -> Result<(), String>
{
    let dir: TempDir = clip_fixture("train.mp4", "color=c=red:s=160x90:r=24:d=2", &[])?;
    let original: PathBuf = dir.path().join("inside.dcut");
    let mask: &str = "0,0,41,25~8@hold:0:0.5:64,16:1:32,32";
    Darkroom::batch(&[
        "video".into(),
        original.to_string_lossy().into_owned(),
        dir.path().join("train.mp4").to_string_lossy().into_owned(),
        "0.5".into(),
        "1.5".into(),
        "negative".into(),
        "8,6,128,72".into(),
        mask.into(),
        "mute".into(),
    ])?;
    let record: String = fs::read_to_string(&original).map_err(|e: Error| e.to_string())?;
    let expected: String = record.replace(mask, &format!("outside:{mask}"));
    let name: UiSelector = UiSelector::ByPlaceholder("剪辑工程名（.dcut）".into());
    let report = |e: AutomationError| e.to_string();
    let sample = |app: &UiAutomator<'_>, x: u32, y: u32| -> Result<u8, String> {
        Ok(canvas_document_pixel(app, 128, 72, x, y)?[1])
    };
    for (w, h) in [(1280, 800), (390, 844), (320, 568), (740, 360)] {
        let path: PathBuf = dir.path().join(format!("outside-{w}.dcut"));
        {
            let mut studio: Studio = Darkroom::session_with_file(w, h, true, &original)?;
            let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
            ui.step_frames(5).map_err(report)?;
            assert!(sample(&ui, 84, 28)? > 230 && sample(&ui, 8, 28)? < 10);
            let edge: u8 = sample(&ui, 67, 28)?;
            assert!((76..=154).contains(&edge));
            assert!(
                ui.exists(&UiSelector::ByText("框外生效".into())),
                "missing switch at {w}x{h}"
            );
            click_video_action(&mut ui, "框外生效")?;
            wait_status(&mut ui, "已读取当前帧")?;
            assert!(sample(&ui, 84, 28)? < 10 && sample(&ui, 8, 28)? > 230);
            assert!((255 - edge).abs_diff(sample(&ui, 67, 28)?) <= 3);
            assert!(ui.exists(&UiSelector::ByText("关键帧 2/3 · 64,16".into())));
            ui.scroll_to_node(&name).map_err(report)?;
            ui.replace_text(&name, &format!("outside-{w}"))
                .map_err(report)?;
            click_video_action(&mut ui, "保存剪辑")?;
            wait_status(&mut ui, "已保存剪辑工程")?;
            assert_eq!(
                fs::read_to_string(&path).map_err(|e: Error| e.to_string())?,
                expected
            );
            assert!(!studio.has_unsaved_changes());
        }
        let mut studio: Studio = Darkroom::session_with_file(w, h, true, &path)?;
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        ui.step_frames(5).map_err(report)?;
        assert!(sample(&ui, 84, 28)? < 10 && sample(&ui, 8, 28)? > 230);
        assert!(ui.exists(&UiSelector::ByInputValue("8".into())));
        click_video_action(&mut ui, "下一点")?;
        wait_status(&mut ui, "已读取当前帧")?;
        assert!(sample(&ui, 52, 44)? < 10 && sample(&ui, 84, 28)? > 230);
        click_video_action(&mut ui, "框内生效")?;
        wait_status(&mut ui, "已读取当前帧")?;
        assert!(sample(&ui, 52, 44)? > 230 && sample(&ui, 84, 28)? < 10);
        click_video_action(&mut ui, "上一点")?;
        wait_status(&mut ui, "已读取当前帧")?;
        assert!(sample(&ui, 84, 28)? > 230 && sample(&ui, 8, 28)? < 10);
    }
    assert_eq!(
        fs::read_to_string(original).map_err(|e: Error| e.to_string())?,
        record
    );
    Ok(())
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[test]
fn video_outside_single_column_and_replacement_reset_to_a_new_inside_edit() -> Result<(), String> {
    let dir: TempDir = clip_fixture("strip.mp4", "color=c=red:s=160x90:r=24:d=1", &[])?;
    let input: PathBuf = dir.path().join("strip.mp4");
    let mut studio: Studio = Darkroom::session_with_file(1280, 800, true, &input)?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
    ui.step_frames(6)
        .map_err(|e: AutomationError| e.to_string())?;
    let switch: UiSelector = UiSelector::ByText("框外生效".into());
    assert!(!ui.exists(&switch));
    click_video_action(&mut ui, "负片")?;
    for _ in 0..2 {
        click_video_action(&mut ui, "框选蒙版")?;
        wait_status(&mut ui, "在画面上拖动")?;
        video_region_drag(&mut ui, 160, 90, (43.0, 54.0), (42.0, 28.0))?;
        assert!(ui.exists(&switch));
        assert!(!ui.exists(&UiSelector::ByPlaceholder("羽化像素".into())));
        assert!(canvas_document_pixel(&ui, 160, 90, 83, 40)?[1] < 10);
        click_video_action(&mut ui, "框外生效")?;
        wait_status(&mut ui, "已读取当前帧")?;
        assert!(canvas_document_pixel(&ui, 160, 90, 83, 40)?[1] > 230);
        assert!(canvas_document_pixel(&ui, 160, 90, 42, 40)?[1] < 70);
    }
    click_video_action(&mut ui, "还原区域")?;
    wait_status(&mut ui, "已读取当前帧")?;
    assert!(!ui.exists(&switch));
    assert!(canvas_document_pixel(&ui, 160, 90, 42, 40)?[1] > 230);
    Ok(())
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[test]
fn video_motion_mask_uses_source_time_and_holds_both_endpoints() -> Result<(), String> {
    let dir: TempDir = clip_fixture("move.mp4", "color=c=red:s=160x90:r=24:d=2", &[])?;
    let input: PathBuf = dir.path().join("move.mp4");
    for (time, left, top) in [
        ("0", 5, 30),
        ("0.25", 5, 30),
        ("0.75", 35, 19),
        ("1.25", 64, 7),
        ("1.75", 64, 7),
    ] {
        let dest: PathBuf = dir.path().join(format!("{time}.png"));
        Darkroom::batch(&[
            "video".into(),
            dest.to_string_lossy().into_owned(),
            input.to_string_lossy().into_owned(),
            time.into(),
            "eof".into(),
            "negative".into(),
            "11,9,100,70".into(),
            "5,30,11,9@0.25:1.25:64,7".into(),
        ])?;
        let image: DynamicImage = open(&dest).map_err(|e: ImageError| e.to_string())?;
        assert_eq!((image.width(), image.height()), (100, 70));
        for (x, y, pixel) in image.to_rgb8().enumerate_pixels() {
            let inside: bool = (left..left + 11).contains(&x) && (top..top + 9).contains(&y);
            assert_eq!(pixel[1] > 200, inside, "{time}s at {x},{y}: {pixel:?}");
        }
    }
    Ok(())
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[test]
fn video_motion_keyframes_move_only_the_effect_and_clear_to_static() -> Result<(), String> {
    let dir: TempDir = clip_fixture("move.mp4", "color=c=red:s=160x90:r=24:d=2", &[])?;
    for (width, height) in [(1280, 800), (320, 568), (740, 360)] {
        let mut studio: Studio =
            Darkroom::session_with_file(width, height, true, &dir.path().join("move.mp4"))?;
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        let report = |e: AutomationError| e.to_string();
        ui.step_frames(6).map_err(report)?;
        click_video_action(&mut ui, "负片")?;
        click_video_action(&mut ui, "框选裁剪")?;
        wait_status(&mut ui, "在画面上拖动")?;
        video_region_drag(&mut ui, 160, 90, (20.0, 10.0), (120.0, 80.0))?;
        assert!(
            ui.exists(&UiSelector::ByInputValue("20,10,100,70".into())),
            "{width} crop"
        );
        click_video_action(&mut ui, "框选蒙版")?;
        wait_status(&mut ui, "在画面上拖动")?;
        video_region_drag(&mut ui, 100, 70, (8.0, 10.0), (24.0, 24.0))?;
        assert!(ui.exists(&UiSelector::ByInputValue("8,10,16,14".into())));
        assert!(
            ui.exists(&UiSelector::ByText("记录起点".into())),
            "{width}: missing mask keyframes"
        );
        click_video_action(&mut ui, "记录起点")?;
        wait_status(&mut ui, "已记录蒙版起点")?;
        click_video_action(&mut ui, "点选终点")?;
        wait_status(&mut ui, "请先移到起点之后")?;
        let input: UiSelector = UiSelector::ByPlaceholder("源帧号（从 0 起）".into());
        for (frame, cx, cy) in [("24", 16, 17), ("12", 46, 33), ("36", 76, 49)] {
            ui.scroll_to_node(&input).map_err(report)?;
            ui.replace_text(&input, frame).map_err(report)?;
            click_video_action(&mut ui, "跳到指定帧")?;
            wait_status(&mut ui, "已读取当前帧")?;
            let inside: [u8; 4] = canvas_document_pixel(&ui, 100, 70, cx, cy)?;
            assert!(
                inside[0] < 22 && inside[1] > 230 && inside[2] > 230,
                "{width} frame {frame}: {inside:?}"
            );
            if frame == "24" {
                click_video_action(&mut ui, "点选终点")?;
                wait_status(&mut ui, "点击画面设置蒙版中心")?;
                let (x, y): (f32, f32) = video_region_point(&ui, 100, 70, 76.1, 49.1)?;
                ui.click_at(x, y).map_err(report)?;
                wait_status(&mut ui, "已读取当前帧")?;
                assert!(canvas_document_pixel(&ui, 100, 70, 76, 49)?[1] > 230);
            }
            assert!(ui.exists(&UiSelector::ByText("移动 0.000 → 1.000 s".into())));
            assert!(ui.exists(&UiSelector::ByText("左上角 8,10 → 68,42".into())));
            assert!(canvas_document_pixel(&ui, 100, 70, 16, 17)?[0] > 230);
        }
        click_video_action(&mut ui, "清除移动")?;
        wait_status(&mut ui, "已读取当前帧")?;
        assert!(canvas_document_pixel(&ui, 100, 70, 16, 17)?[1] > 230);
        assert!(canvas_document_pixel(&ui, 100, 70, 76, 49)?[0] > 230);
        assert!(ui.exists(&UiSelector::ByInputValue("8,10,16,14".into())));
        assert!(ui.exists(&UiSelector::ByInputValue("20,10,100,70".into())));
        assert!(ui.exists(&UiSelector::ByText("静态蒙版".into())));
        assert!(!studio.has_unsaved_changes());
    }
    Ok(())
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[test]
fn video_motion_fractional_frame_marks_round_half_pixel_ties_toward_the_larger_coordinate()
-> Result<(), String> {
    let dir: TempDir = clip_fixture("move.mp4", "color=c=red:s=160x90:r=24:d=2", &[])?;
    let input: PathBuf = dir.path().join("move.mp4");
    for (n, x0, x1, want) in [
        (5, 0, 1, 1),
        (5, 0, 101, 51),
        (5, 101, 0, 51),
        (23, 6, 87, 47),
    ] {
        let dest: PathBuf = dir.path().join(format!("tie-{n}-{x0}-{x1}.png"));
        let from: f64 = f64::from(n) / 24.0;
        let stop: f64 = f64::from(n + 2) / 24.0;
        Darkroom::batch(&[
            "video".into(),
            dest.to_string_lossy().into_owned(),
            input.to_string_lossy().into_owned(),
            (f64::from(n + 1) / 24.0).to_string(),
            "eof".into(),
            "negative".into(),
            "-".into(),
            format!("{x0},7,1,1@{from}:{stop}:{x1},7"),
        ])?;
        let image: DynamicImage = open(&dest).map_err(|e: ImageError| e.to_string())?;
        let marked: Vec<(u32, u32)> = image
            .to_rgb8()
            .enumerate_pixels()
            .filter_map(|(x, y, pixel)| (pixel[1] > 200).then_some((x, y)))
            .collect();
        assert_eq!(marked, [(want, 7)], "{n}: {x0} to {x1}");
    }
    Ok(())
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[test]
fn video_motion_destination_shows_the_clamped_footprint_and_rejects_a_stale_crop()
-> Result<(), String> {
    let dir: TempDir = clip_fixture("key.mp4", "color=c=red:s=160x90:r=24:d=2", &[])?;
    let mut studio: Studio =
        Darkroom::session_with_file(1280, 800, true, &dir.path().join("key.mp4"))?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
    let report = |e: AutomationError| e.to_string();
    ui.step_frames(5).map_err(report)?;
    click_video_action(&mut ui, "记录起点")?;
    wait_status(&mut ui, "先框选蒙版")?;
    click_video_action(&mut ui, "负片")?;
    click_video_action(&mut ui, "框选蒙版")?;
    wait_status(&mut ui, "在画面上拖动")?;
    video_region_drag(&mut ui, 160, 90, (10.0, 5.0), (40.0, 23.0))?;
    click_video_action(&mut ui, "记录起点")?;
    wait_status(&mut ui, "已记录蒙版起点")?;
    click_video_action(&mut ui, "下一帧")?;
    wait_status(&mut ui, "已读取当前帧")?;
    click_video_action(&mut ui, "点选终点")?;
    wait_status(&mut ui, "点击画面设置蒙版中心")?;
    let (x, y): (f32, f32) = video_region_point(&ui, 160, 90, 158.0, 88.0)?;
    let window: WindowId = ui.app_ref().get_window_state().get_id();
    ui.app_mut().dispatch_window_event(WindowEvent::PointerDown(
        window,
        euv::PointerEvent::mouse(x, y),
    ));
    ui.step_frames(3).map_err(report)?;
    let (edge, center): (f32, f32) = video_region_point(&ui, 160, 90, 130.0, 81.0)?;
    let (width, _, pixels): (u32, u32, Vec<u8>) = ui.capture_rgba_snapshot().ok_or("no frame")?;
    let colored: bool = (edge as u32 - 2..=edge as u32 + 2).any(|col: u32| {
        let offset: usize = 4 * (center as usize * width as usize + col as usize);
        pixels[offset + 1] > 130 && pixels[offset + 2] > 120
    });
    assert!(colored, "mask outline should start at x=130 before release");
    ui.pointer_cancel(1).map_err(report)?;
    ui.step_frames(3).map_err(report)?;
    assert!(ui.exists(&UiSelector::ByTextContains("待设置终点".into())));
    ui.click_at(x, y).map_err(report)?;
    wait_status(&mut ui, "已读取当前帧")?;
    assert!(ui.exists(&UiSelector::ByText("左上角 10,5 → 130,72".into())));
    assert!(canvas_document_pixel(&ui, 160, 90, 131, 87)?[1] > 230);
    assert!(canvas_document_pixel(&ui, 160, 90, 128, 87)?[0] > 230);
    click_video_action(&mut ui, "设为入点")?;
    assert!(ui.exists(&UiSelector::ByText("左上角 10,5 → 130,72".into())));
    click_video_action(&mut ui, "框选裁剪")?;
    wait_status(&mut ui, "在画面上拖动")?;
    video_region_drag(&mut ui, 160, 90, (20.0, 10.0), (120.0, 80.0))?;
    assert!(!ui.exists(&UiSelector::ByTextContains("左上角 10,5".into())));
    click_video_action(&mut ui, "点选终点")?;
    wait_status(&mut ui, "请先记录蒙版起点")?;
    assert!(!studio.has_unsaved_changes());
    Ok(())
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[test]
fn video_motion_marks_land_on_exact_pixels_despite_millisecond_source_timestamps()
-> Result<(), String> {
    let dir: TempDir = clip_fixture("coarse.mkv", "color=c=red:s=960x120:r=24:d=1", &[])?;
    let input: PathBuf = dir.path().join("coarse.mkv");
    for (frame, wanted) in [10, 10, 210, 410, 610, 810, 810].into_iter().enumerate() {
        let path: PathBuf = dir.path().join(format!("{frame}.png"));
        Darkroom::batch(&[
            "video".into(),
            path.to_string_lossy().into_owned(),
            input.to_string_lossy().into_owned(),
            (frame as f64 / 24.0).to_string(),
            "eof".into(),
            "negative".into(),
            "-".into(),
            "10,10,24,10@0.041666666666666664:0.20833333333333334:810,10".into(),
        ])?;
        let image: DynamicImage = open(&path).map_err(|e: ImageError| e.to_string())?;
        let row: Vec<u32> = image
            .to_rgb8()
            .enumerate_pixels()
            .filter_map(|(x, y, pixel)| (y == 15 && pixel[1] > 200).then_some(x))
            .collect();
        assert_eq!(
            row,
            (wanted..wanted + 24).collect::<Vec<u32>>(),
            "frame {frame}"
        );
    }
    Ok(())
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[test]
fn video_motion_path_reverses_holds_and_uses_absolute_frame_times() -> Result<(), String> {
    let dir: TempDir = clip_fixture("path.mp4", "color=c=red:s=160x90:r=24:d=3", &[])?;
    let input: PathBuf = dir.path().join("path.mp4");
    for (time, left, top) in [
        ("0", 4, 6),
        ("0.5", 44, 26),
        ("0.75", 84, 46),
        ("1", 84, 46),
        ("1.25", 84, 46),
        ("1.5", 52, 50),
        ("1.75", 20, 54),
        ("2.5", 20, 54),
    ] {
        let out: PathBuf = dir.path().join(format!("{time}.png"));
        Darkroom::batch(&[
            "video".into(),
            out.to_string_lossy().into_owned(),
            input.to_string_lossy().into_owned(),
            time.into(),
            "eof".into(),
            "negative".into(),
            "13,7,101,71".into(),
            "4,6,17,13@0.25:0.75:84,46:1.25:84,46:1.75:20,54".into(),
        ])?;
        let image: DynamicImage = open(&out).map_err(|e: ImageError| e.to_string())?;
        assert_eq!((image.width(), image.height()), (101, 71));
        for (x, y, pixel) in image.to_rgb8().enumerate_pixels() {
            let inside: bool = (left..left + 17).contains(&x) && (top..top + 13).contains(&y);
            assert_eq!(pixel[1] > 200, inside, "{time}s at {x},{y}: {pixel:?}");
        }
    }
    Ok(())
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[test]
fn video_motion_path_curves_respect_each_leg_and_switch_on_the_exact_frame() -> Result<(), String> {
    let dir: TempDir = clip_fixture("curve.mkv", "color=c=red:s=160x90:r=24:d=2", &[])?;
    let input: PathBuf = dir.path().join("curve.mkv");
    for (mode, frame, expected) in [
        ("smooth", 6, 25),
        ("smooth", 18, 95),
        ("smooth", 24, 110),
        ("smooth", 27, 98),
        ("smooth", 36, 30),
        ("hold", 23, 10),
        ("hold", 24, 110),
        ("hold", 35, 110),
        ("hold", 36, 30),
    ] {
        let out: PathBuf = dir.path().join(format!("{mode}-{frame}.png"));
        Darkroom::batch(&[
            "video".into(),
            out.to_string_lossy().into_owned(),
            input.to_string_lossy().into_owned(),
            (f64::from(frame) / 24.0).to_string(),
            "eof".into(),
            "negative".into(),
            "-".into(),
            format!("10,20,1,1@{mode}:0:1:110,20:1.5:30,20"),
        ])?;
        let image: DynamicImage = open(&out).map_err(|e: ImageError| e.to_string())?;
        let marked: Vec<(u32, u32)> = image
            .to_rgb8()
            .enumerate_pixels()
            .filter_map(|(x, y, pixel)| (pixel[1] > 200).then_some((x, y)))
            .collect();
        assert_eq!(marked, [(expected, 20)], "{mode} {frame}");
    }
    Ok(())
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[test]
fn video_motion_path_checks_every_point_and_limits_the_filter_size() -> Result<(), String> {
    let dir: TempDir = clip_fixture("keys.mp4", "color=c=red:s=160x90:r=24:d=2", &[])?;
    let input: PathBuf = dir.path().join("keys.mp4");
    let dest: PathBuf = dir.path().join("limit.png");
    let render = |track: &str| {
        Darkroom::batch(&[
            "video".into(),
            dest.to_string_lossy().into_owned(),
            input.to_string_lossy().into_owned(),
            "0.5".into(),
            "eof".into(),
            "negative".into(),
            "1,1,100,70".into(),
            format!("0,0,8,8@{track}"),
        ])
    };
    let mut track: String = "smooth:0".into();
    for n in 1..=15 {
        track.push_str(&format!(":{}:{},{}", f64::from(n) / 16.0, n * 5, n * 3));
    }
    for invalid in [
        "0:1:2,3:1:8,9",
        "0:1:2,3:0.9:8,9",
        "0:1:93,2:2:2,3",
        "hold:0:1:2,3:2:4,63",
        "0:1:2,3:",
        "0:1:2,3:2:2,3[bad]",
        "hold:0:NaN:1,1",
        "cos:0:1:0,0",
        &format!("{track}:1:0,0"),
    ] {
        assert!(
            render(invalid).is_err_and(|error: String| error.contains("MASK")),
            "{invalid}"
        );
        assert!(!dest.exists());
    }
    render(&track)?;
    let image: DynamicImage = open(&dest).map_err(|e: ImageError| e.to_string())?;
    let marked: Vec<(u32, u32)> = image
        .to_rgb8()
        .enumerate_pixels()
        .filter_map(|(x, y, pixel)| (pixel[1] > 200).then_some((x, y)))
        .collect();
    assert_eq!(marked.len(), 64);
    assert_eq!(marked[0], (40, 24));
    assert_eq!(marked[63], (47, 31));
    Ok(())
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[test]
fn video_motion_path_editor_inserts_replaces_navigates_and_removes_turns() -> Result<(), String> {
    let dir: TempDir = clip_fixture("turn.mp4", "color=c=red:s=160x90:r=24:d=2", &[])?;
    for (width, height) in [(1280, 800), (320, 568), (740, 360)] {
        let mut studio: Studio =
            Darkroom::session_with_file(width, height, true, &dir.path().join("turn.mp4"))?;
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        let report = |e: AutomationError| e.to_string();
        ui.step_frames(5).map_err(report)?;
        click_video_action(&mut ui, "负片")?;
        click_video_action(&mut ui, "框选蒙版")?;
        wait_status(&mut ui, "在画面上拖动")?;
        video_region_drag(&mut ui, 160, 90, (8.0, 10.0), (24.0, 24.0))?;
        click_video_action(&mut ui, "记录起点")?;
        wait_status(&mut ui, "已记录蒙版起点")?;
        let frame: UiSelector = UiSelector::ByPlaceholder("源帧号（从 0 起）".into());
        for (number, action, x, y) in [
            ("24", "点选终点", 112, 17),
            ("12", "加点改位", 64, 53),
            ("12", "加点改位", 64, 65),
        ] {
            ui.scroll_to_node(&frame).map_err(report)?;
            ui.replace_text(&frame, number).map_err(report)?;
            click_video_action(&mut ui, "跳到指定帧")?;
            wait_status(&mut ui, "已读取当前帧")?;
            assert!(
                ui.exists(&UiSelector::ByText(action.into())),
                "{width}: missing {action}"
            );
            click_video_action(&mut ui, action)?;
            wait_status(&mut ui, "点击画面设置蒙版中心")?;
            let (u, v): (f32, f32) =
                video_region_point(&ui, 160, 90, x as f32 + 0.1, y as f32 + 0.1)?;
            ui.click_at(u, v).map_err(report)?;
            wait_status(&mut ui, "已读取当前帧")?;
            assert!(canvas_document_pixel(&ui, 160, 90, x, y)?[1] > 230);
        }
        assert!(ui.exists(&UiSelector::ByText("关键帧 2/3 · 56,58".into())));
        click_video_action(&mut ui, "下一点")?;
        wait_status(&mut ui, "已读取当前帧")?;
        assert!(canvas_document_pixel(&ui, 160, 90, 112, 17)?[1] > 230);
        assert!(ui.exists(&UiSelector::ByText("关键帧 3/3 · 104,10".into())));
        click_video_action(&mut ui, "上一点")?;
        wait_status(&mut ui, "已读取当前帧")?;
        assert!(canvas_document_pixel(&ui, 160, 90, 64, 65)?[1] > 230);
        ui.scroll_to_node(&frame).map_err(report)?;
        ui.replace_text(&frame, "3").map_err(report)?;
        click_video_action(&mut ui, "跳到指定帧")?;
        wait_status(&mut ui, "已读取当前帧")?;
        assert!(canvas_document_pixel(&ui, 160, 90, 33, 33)?[1] > 230);
        click_video_action(&mut ui, "删除此点")?;
        wait_status(&mut ui, "请先定位到关键帧")?;
        for (mode, x, y) in [("缓入缓出", 18, 20), ("阶跃", 13, 14), ("匀速", 33, 33)] {
            click_video_action(&mut ui, mode)?;
            wait_status(&mut ui, "已读取当前帧")?;
            assert!(
                canvas_document_pixel(&ui, 160, 90, x, y)?[1] > 230,
                "{width} {mode}"
            );
            let outside: u32 = if mode == "阶跃" { 26 } else { 11 };
            assert!(
                canvas_document_pixel(&ui, 160, 90, outside, 18)?[0] > 230,
                "{width} {mode}"
            );
        }
        click_video_action(&mut ui, "下一点")?;
        wait_status(&mut ui, "已读取当前帧")?;
        click_video_action(&mut ui, "删除此点")?;
        wait_status(&mut ui, "已读取当前帧")?;
        assert!(canvas_document_pixel(&ui, 160, 90, 64, 65)?[0] > 230);
        assert!(canvas_document_pixel(&ui, 160, 90, 64, 17)?[1] > 230);
        assert!(ui.exists(&UiSelector::ByText("共 2 个关键帧".into())));
        click_video_action(&mut ui, "上一点")?;
        wait_status(&mut ui, "已读取当前帧")?;
        click_video_action(&mut ui, "删除此点")?;
        wait_status(&mut ui, "起点由原蒙版确定")?;
        assert!(canvas_document_pixel(&ui, 160, 90, 16, 17)?[1] > 230);
        assert!(!studio.has_unsaved_changes());
    }
    Ok(())
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[test]
fn video_motion_path_keeps_anchors_outside_a_trim_and_guards_against_accidental_reset()
-> Result<(), String> {
    let dir: TempDir = clip_fixture(
        "moving.mkv",
        "color=c=red:s=160x90:r=24:d=2",
        &["-live", "1"],
    )?;
    let mut studio: Studio =
        Darkroom::session_with_file(1280, 800, true, &dir.path().join("moving.mkv"))?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
    let report = |e: AutomationError| e.to_string();
    ui.step_frames(6).map_err(report)?;
    click_video_action(&mut ui, "负片")?;
    click_video_action(&mut ui, "框选蒙版")?;
    wait_status(&mut ui, "在画面上拖动")?;
    video_region_drag(&mut ui, 160, 90, (10.0, 10.0), (30.0, 30.0))?;
    click_video_action(&mut ui, "记录起点")?;
    wait_status(&mut ui, "已记录蒙版起点")?;
    let frame: UiSelector = UiSelector::ByPlaceholder("源帧号（从 0 起）".into());
    for (number, action, x) in [("12", "点选终点", 100.0), ("24", "加点改位", 140.0)] {
        ui.scroll_to_node(&frame).map_err(report)?;
        ui.replace_text(&frame, number).map_err(report)?;
        click_video_action(&mut ui, "跳到指定帧")?;
        wait_status(&mut ui, "已读取当前帧")?;
        click_video_action(&mut ui, action)?;
        wait_status(&mut ui, "点击画面设置蒙版中心")?;
        let (u, v): (f32, f32) = video_region_point(&ui, 160, 90, x, 20.0)?;
        ui.click_at(u, v).map_err(report)?;
        wait_status(&mut ui, "已读取当前帧")?;
    }
    assert!(
        !ui.exists(&UiSelector::ByText("记录起点".into())),
        "a new origin would silently discard the path"
    );
    click_video_action(&mut ui, "上一点")?;
    wait_status(&mut ui, "已读取当前帧")?;
    assert!(canvas_document_pixel(&ui, 160, 90, 100, 20)?[1] > 230);
    for (field, value) in [("入点（秒）", "0.25"), ("出点（秒）", "1")] {
        let bound: UiSelector = UiSelector::ByPlaceholder(field.into());
        ui.scroll_to_node(&bound).map_err(report)?;
        ui.replace_text(&bound, value).map_err(report)?;
    }
    click_video_action(&mut ui, "试看片帧")?;
    wait_status(&mut ui, "已读取当前帧")?;
    assert!(canvas_document_pixel(&ui, 160, 90, 60, 20)?[1] > 230);
    click_video_action(&mut ui, "上一点")?;
    wait_status(&mut ui, "当前时段内没有更多关键帧")?;
    click_video_action(&mut ui, "下一点")?;
    wait_status(&mut ui, "已读取当前帧")?;
    assert!(ui.exists(&UiSelector::ByText("关键帧 2/3 · 90,10".into())));
    click_video_action(&mut ui, "下一点")?;
    wait_status(&mut ui, "当前时段内没有更多关键帧")?;
    assert!(canvas_document_pixel(&ui, 160, 90, 100, 20)?[1] > 230);
    click_video_action(&mut ui, "完整时段")?;
    click_video_action(&mut ui, "下一点")?;
    wait_status(&mut ui, "已读取当前帧")?;
    assert!(canvas_document_pixel(&ui, 160, 90, 100, 20)?[1] > 230);
    click_video_action(&mut ui, "下一点")?;
    wait_status(&mut ui, "已读取当前帧")?;
    assert!(canvas_document_pixel(&ui, 160, 90, 140, 20)?[1] > 230);
    assert!(!studio.has_unsaved_changes());
    Ok(())
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[test]
fn video_motion_path_hold_separates_adjacent_keys_on_the_source_clock() -> Result<(), String> {
    for (name, rate, frame, time) in [
        ("exact.mp4", "24", 24, 1.0_f64),
        ("ntsc.mp4", "24000/1001", 27, 1.126125),
        ("coarse.mkv", "24000/1001", 27, 1.126125),
        ("fast.mp4", "60000/1001", 60, 1.001),
        ("fast.mkv", "60000/1001", 60, 1.001),
        ("decimal.mkv", "2997/50", 59, 2950.0 / 2997.0),
    ] {
        let source: String = format!("color=c=black:s=96x64:r={rate}:d=2");
        let dir: TempDir = clip_fixture(name, &source, &[])?;
        let input: PathBuf = dir.path().join(name);
        let track: String = format!("0,0,1,1@hold:0:{time}:10,3:{}:20,7", time.next_up());
        let step: f64 = time / f64::from(frame);
        for (at, expected) in [
            (time - step, (0, 0)),
            (time, (10, 3)),
            (time + step, (20, 7)),
        ] {
            let out: PathBuf = dir.path().join(format!("{at}.png"));
            Darkroom::batch(&[
                "video".into(),
                out.to_string_lossy().into_owned(),
                input.to_string_lossy().into_owned(),
                at.to_string(),
                "eof".into(),
                "negative".into(),
                "-".into(),
                track.clone(),
            ])?;
            let image: DynamicImage = open(&out).map_err(|e: ImageError| e.to_string())?;
            let marked: Vec<(u32, u32)> = image
                .to_rgb8()
                .enumerate_pixels()
                .filter_map(|(x, y, pixel)| (pixel[0] > 200).then_some((x, y)))
                .collect();
            assert_eq!(marked, [expected], "{name} at {at}: {track}");
        }
    }
    Ok(())
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[test]
fn video_motion_path_roundtrips_sixteen_ntsc_keys_at_their_exact_frames() -> Result<(), String> {
    let dir: TempDir = clip_fixture("keys.mp4", "color=c=red:s=160x90:r=30000/1001:d=2", &[])?;
    let input: PathBuf = dir.path().join("keys.mp4");
    let project: PathBuf = dir.path().join("seed.dcut");
    let mut path: String = "0,0,8,8@hold:0".into();
    for n in 1..=15 {
        let time: f64 = f64::from(n * 3003) / 30000.0;
        path.push_str(&format!(":{time}:{},{}", n * 10, n * 5));
    }
    Darkroom::batch(&[
        "video".into(),
        project.to_string_lossy().into_owned(),
        input.to_string_lossy().into_owned(),
        "0".into(),
        "1.9".into(),
        "negative".into(),
        "-".into(),
        path.clone(),
    ])?;
    let mut studio: Studio = Darkroom::session_with_file(1280, 800, true, &project)?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
    let report: fn(AutomationError) -> String = |e: AutomationError| e.to_string();
    ui.step_frames(6).map_err(report)?;
    click_video_action(&mut ui, "下一点")?;
    wait_status(&mut ui, "已读取当前帧")?;
    assert!(canvas_document_pixel(&ui, 160, 90, 14, 9)?[1] > 230);
    assert!(ui.exists(&UiSelector::ByText("关键帧 2/16 · 10,5".into())));
    for (button, mode) in [("缓入缓出", "smooth"), ("阶跃", "hold")] {
        click_video_action(&mut ui, button)?;
        wait_status(&mut ui, "已读取当前帧")?;
        let name: UiSelector = UiSelector::ByPlaceholder("剪辑工程名（.dcut）".into());
        ui.scroll_to_node(&name).map_err(report)?;
        ui.replace_text(&name, mode).map_err(report)?;
        click_video_action(&mut ui, "保存剪辑")?;
        wait_status(&mut ui, "已保存剪辑工程")?;
        let saved: PathBuf = dir.path().join(format!("{mode}.dcut"));
        let data: String = fs::read_to_string(&saved).map_err(|e: Error| e.to_string())?;
        let expected: String = path.replace("hold", mode);
        assert_eq!(data.lines().nth(7), Some(expected.as_str()));
        assert_eq!(data.lines().nth(9), Some("0.1001"));
        let mut reopened: Studio = Darkroom::session_with_file(1280, 800, true, &saved)?;
        let mut restored: UiAutomator<'_> = UiAutomator::new(reopened.get_mut_app());
        restored.step_frames(6).map_err(report)?;
        assert!(restored.exists(&UiSelector::ByText("关键帧 2/16 · 10,5".into())));
        assert!(canvas_document_pixel(&restored, 160, 90, 14, 9)?[1] > 230);
    }
    Ok(())
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[test]
fn video_motion_path_hold_switches_on_ntsc_keys_without_switching_early() -> Result<(), String> {
    for name in ["hold.mp4", "hold.mkv"] {
        let dir: TempDir = clip_fixture(name, "color=c=red:s=160x90:r=24000/1001:d=2", &[])?;
        let input: PathBuf = dir.path().join(name);
        for (frame, key, left) in [
            (26, "1.126125", 8),
            (27, "1.126125", 64),
            (27, "1.1261250001", 8),
            (28, "1.126125", 64),
            (29, "1.126125", 112),
        ] {
            let out: PathBuf = dir.path().join(format!("{frame}-{key}.png"));
            let time: f64 = f64::from(frame * 1001) / 24000.0;
            Darkroom::batch(&[
                "video".into(),
                out.to_string_lossy().into_owned(),
                input.to_string_lossy().into_owned(),
                time.to_string(),
                "eof".into(),
                "negative".into(),
                "-".into(),
                format!("8,20,1,1@hold:1.001:{key}:64,20:1.2095416666666667:112,20"),
            ])?;
            let image: DynamicImage = open(&out).map_err(|e: ImageError| e.to_string())?;
            let marked: Vec<(u32, u32)> = image
                .to_rgb8()
                .enumerate_pixels()
                .filter_map(|(x, y, pixel)| (pixel[1] > 200).then_some((x, y)))
                .collect();
            assert_eq!(marked, [(left, 20)], "{name} frame {frame} at {key}");
        }
    }
    Ok(())
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[test]
fn video_project_moves_with_its_source_and_replays_the_same_edit() -> Result<(), String> {
    let dir: TempDir = clip_fixture("夜景 03.mp4", "color=c=red:s=160x90:r=24:d=2", &[])?;
    let root: &Path = dir.path();
    let source: PathBuf = root.join("夜景 03.mp4");
    let project: PathBuf = root.join("调色.dcut");
    let original: Vec<u8> = fs::read(&source).map_err(|e: Error| e.to_string())?;
    let args: Vec<String> = vec![
        "video".into(),
        project.to_string_lossy().into_owned(),
        source.to_string_lossy().into_owned(),
        "0.5".into(),
        "1.25".into(),
        "negative".into(),
        "8,6,128,72".into(),
        "0,0,16,12@smooth:0:1:100,20:1.25:40,60".into(),
        "mute".into(),
    ];
    Darkroom::batch(&args)?;
    let data: String = fs::read_to_string(&project).map_err(|e: Error| e.to_string())?;
    assert!(data.starts_with("DARKROOM-CUT 1\n夜景 03.mp4\n"));
    assert!(data.ends_with(
        "\n0.5\n1.25\nnegative\n8,6,128,72\n0,0,16,12@smooth:0:1:100,20:1.25:40,60\nmute\n0.5\n-\n"
    ));
    assert!(!data.contains(root.to_string_lossy().as_ref()));
    assert!(Darkroom::batch(&args).is_err());
    let folder: PathBuf = root.join("新目录");
    fs::create_dir(&folder).map_err(|e: Error| e.to_string())?;
    let moved: PathBuf = folder.join("调色.dcut");
    let video: PathBuf = folder.join("夜景 03.mp4");
    fs::rename(&project, &moved).map_err(|e: Error| e.to_string())?;
    let out: PathBuf = root.join("frame.png");
    let render: Vec<String> = vec![
        "render".into(),
        out.to_string_lossy().into_owned(),
        moved.to_string_lossy().into_owned(),
    ];
    assert!(Darkroom::batch(&render).is_err());
    assert!(!out.exists());
    fs::rename(&source, &video).map_err(|e: Error| e.to_string())?;
    Darkroom::batch(&render)?;
    let image: DynamicImage = open(&out).map_err(|e: ImageError| e.to_string())?;
    assert_eq!((image.width(), image.height()), (128, 72));
    for (x, y, pixel) in image.to_rgb8().enumerate_pixels() {
        assert_eq!(
            pixel[1] > 200,
            (50..66).contains(&x) && (10..22).contains(&y),
            "{x},{y}"
        );
    }
    assert_eq!(
        fs::read_to_string(&moved).map_err(|e: Error| e.to_string())?,
        data
    );
    assert_eq!(
        fs::read(&video).map_err(|e: Error| e.to_string())?,
        original
    );
    Ok(())
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[test]
fn video_project_rejects_invalid_records_and_changed_media_without_publishing() -> Result<(), String>
{
    let dir: TempDir = clip_fixture("scene.mp4", "color=c=red:s=160x90:r=24:d=2", &[])?;
    let source: PathBuf = dir.path().join("scene.mp4");
    let project: PathBuf = dir.path().join("take.dcut");
    let output: PathBuf = dir.path().join("test.png");
    let capture: Vec<String> = vec![
        "video".into(),
        project.to_string_lossy().into_owned(),
        source.to_string_lossy().into_owned(),
        "0.25".into(),
        "1.5".into(),
        "mono".into(),
        "-".into(),
        "8,7,16,14".into(),
    ];
    Darkroom::batch(&capture)?;
    let data: String = fs::read_to_string(&project).map_err(|e: Error| e.to_string())?;
    let render: Vec<String> = vec![
        "render".into(),
        output.to_string_lossy().into_owned(),
        project.to_string_lossy().into_owned(),
    ];
    for (index, invalid) in [
        data.replace("CUT 1", "CUT 2"),
        data.replace("scene.mp4", "../scene.mp4"),
        data.replace("scene.mp4", "project/../scene.mp4"),
        data.replace("scene.mp4", "C:\\scene.mp4"),
        data.replace("scene.mp4", "https://host/scene.mp4"),
        data.replace("keep", "loud"),
        data.replace("mono", "other"),
        data.replace("1.5", "2.9"),
        data.replace("keep\n0.25", "keep\n1.5"),
        data.replace("8,7,16,14", "8,7,16,14@0:1:156,78"),
        format!("{data}extra\n"),
        data.trim_end().to_string(),
        "x".repeat(16385),
    ]
    .into_iter()
    .enumerate()
    {
        fs::write(&project, invalid).map_err(|e: Error| e.to_string())?;
        assert!(Darkroom::batch(&render).is_err(), "accepted record {index}");
        assert!(!output.exists());
    }
    fs::write(&project, &data).map_err(|e: Error| e.to_string())?;
    let mut media: Vec<u8> = fs::read(&source).map_err(|e: Error| e.to_string())?;
    let last: usize = media.len() - 1;
    media[last] ^= 1;
    fs::write(&source, &media).map_err(|e: Error| e.to_string())?;
    assert!(Darkroom::batch(&render).is_err_and(|e: String| e.contains("原片缺失或已变化")));
    assert!(!output.exists());
    Ok(())
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[test]
fn video_project_opens_an_editable_path_at_the_saved_frame_in_all_layouts() -> Result<(), String> {
    let dir: TempDir = clip_fixture("shoot.mp4", "color=c=red:s=160x90:r=24:d=2", &[])?;
    let source: PathBuf = dir.path().join("shoot.mp4");
    let project: PathBuf = dir.path().join("origin.dcut");
    Darkroom::batch(&[
        "video".into(),
        project.to_string_lossy().into_owned(),
        source.to_string_lossy().into_owned(),
        "0.25".into(),
        "1.25".into(),
        "negative".into(),
        "8,6,128,72".into(),
        "0,0,16,12@smooth:0:0.5:80,24:1:40,60".into(),
        "mute".into(),
    ])?;
    for (width, height) in [(1280, 800), (320, 568), (740, 360)] {
        let mut studio: Studio = Darkroom::session_with_file(width, height, true, &project)?;
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        ui.step_frames(6)
            .map_err(|e: AutomationError| e.to_string())?;
        for value in ["0.25", "1.25", "8,6,128,72", "0,0,16,12", "origin.dcut"] {
            assert!(
                ui.exists(&UiSelector::ByInputValue(value.into())),
                "{width}: missing {value}"
            );
        }
        assert!(ui.exists(&UiSelector::ByText("标称源帧 6    ·    可选 6–29".into())));
        assert!(ui.exists(&UiSelector::ByText("共 3 个关键帧".into())));
        assert!(canvas_document_pixel(&ui, 128, 72, 48, 18)?[1] > 230);
        assert!(canvas_document_pixel(&ui, 128, 72, 8, 6)?[0] > 230);
        click_video_action(&mut ui, "下一点")?;
        wait_status(&mut ui, "已读取当前帧")?;
        assert!(ui.exists(&UiSelector::ByText("关键帧 2/3 · 80,24".into())));
        assert!(canvas_document_pixel(&ui, 128, 72, 88, 30)?[1] > 230);
        assert!(!studio.has_unsaved_changes());
    }
    Ok(())
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[test]
fn video_project_preserves_the_playhead_without_duration_or_frame_rate() -> Result<(), String> {
    let dir: TempDir = clip_fixture(
        "sparse.mkv",
        r"color=red:size=160x90:r=1:d=3,drawbox=color=blue:t=fill:enable=gte(n\,1),setpts=if(eq(N\,0)\,0\,if(eq(N\,1)\,2\,5))/TB",
        &[
            "-c:v",
            "ffv1",
            "-fps_mode",
            "vfr",
            "-live",
            "1",
            "-write_crc32",
            "0",
        ],
    )?;
    let source: PathBuf = dir.path().join("sparse.mkv");
    let mut bytes: Vec<u8> = fs::read(&source).map_err(|e: Error| e.to_string())?;
    let duration: [u8; 8] = [0x23, 0xe3, 0x83, 0x84, 0x3b, 0x9a, 0xca, 0];
    let offset: usize = bytes
        .windows(duration.len())
        .position(|chunk: &[u8]| chunk == duration)
        .ok_or("fixture lacks DefaultDuration")?;
    bytes[offset..offset + duration.len()].copy_from_slice(&[0xec, 0x86, 0, 0, 0, 0, 0, 0]);
    fs::write(&source, bytes).map_err(|e: Error| e.to_string())?;
    let project: PathBuf = dir.path().join("seed.dcut");
    Darkroom::batch(&[
        "video".into(),
        project.to_string_lossy().into_owned(),
        source.to_string_lossy().into_owned(),
        "0".into(),
        "eof".into(),
        "none".into(),
        "-".into(),
        "-".into(),
    ])?;
    let seed: String = fs::read_to_string(&project).map_err(|e: Error| e.to_string())?;
    let saved: String = seed.replace("keep\n0\n", "keep\n2\n");
    assert_ne!(saved, seed);
    fs::write(&project, &saved).map_err(|e: Error| e.to_string())?;
    let mut studio: Studio = Darkroom::session_with_file(1280, 800, true, &project)?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
    let report = |e: AutomationError| e.to_string();
    ui.step_frames(6).map_err(report)?;
    assert!(ui.exists(&UiSelector::ByTextContains("160 × 90 · — · —".into())));
    let at_two: UiSelector = UiSelector::ByTextContains("2.000 s    ·    至片尾".into());
    assert!(canvas_document_pixel(&ui, 160, 90, 80, 45)?[2] > 230);
    assert!(ui.exists(&at_two), "restored clock lost the 2 s playhead");
    click_video_action(&mut ui, "试看片帧")?;
    wait_status(&mut ui, "已读取当前帧")?;
    assert!(canvas_document_pixel(&ui, 160, 90, 80, 45)?[2] > 230);
    let field: UiSelector = UiSelector::ByPlaceholder("剪辑工程名（.dcut）".into());
    ui.scroll_to_node(&field).map_err(report)?;
    ui.replace_text(&field, "again").map_err(report)?;
    click_video_action(&mut ui, "保存剪辑")?;
    wait_status(&mut ui, "已保存剪辑工程")?;
    let copy: PathBuf = dir.path().join("again.dcut");
    assert_eq!(
        fs::read_to_string(copy).map_err(|e: Error| e.to_string())?,
        saved
    );
    click_video_action(&mut ui, "完整时段")?;
    click_video_action(&mut ui, "试看片帧")?;
    wait_status(&mut ui, "已读取当前帧")?;
    assert!(canvas_document_pixel(&ui, 160, 90, 80, 45)?[0] > 230);
    click_video_action(&mut ui, "读取剪辑")?;
    wait_status(&mut ui, "已打开剪辑工程")?;
    assert!(ui.exists(&at_two));
    assert!(canvas_document_pixel(&ui, 160, 90, 80, 45)?[2] > 230);
    Ok(())
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[test]
fn video_project_saves_and_restores_live_edits_without_losing_the_last_good_preview()
-> Result<(), String> {
    let dir: TempDir = clip_fixture("live.mkv", "color=c=red:s=160x90:r=24:d=2", &["-live", "1"])?;
    let source: PathBuf = dir.path().join("live.mkv");
    let seed: PathBuf = dir.path().join("seed.dcut");
    Darkroom::batch(&[
        "video".into(),
        seed.to_string_lossy().into_owned(),
        source.to_string_lossy().into_owned(),
        "0.25".into(),
        "eof".into(),
        "negative".into(),
        "8,6,128,72".into(),
        "0,0,16,12@smooth:0:0.5:80,24:1:40,60".into(),
        "mute".into(),
    ])?;
    let original: String = fs::read_to_string(&seed).map_err(|e: Error| e.to_string())?;
    let report = |e: AutomationError| e.to_string();
    for (width, height) in [(320, 568), (740, 360), (1280, 800)] {
        let mut studio: Studio = Darkroom::session_with_file(width, height, true, &seed)?;
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        ui.step_frames(6).map_err(report)?;
        let field: UiSelector = UiSelector::ByPlaceholder("剪辑工程名（.dcut）".into());
        let stem: String = format!("版本-{width}");
        let path: PathBuf = dir.path().join(format!("{stem}.dcut"));
        click_video_action(&mut ui, "下一点")?;
        wait_status(&mut ui, "已读取当前帧")?;
        click_video_action(&mut ui, "阶跃")?;
        wait_status(&mut ui, "已读取当前帧")?;
        ui.scroll_to_node(&field).map_err(report)?;
        ui.replace_text(&field, &stem).map_err(report)?;
        assert!(ui.exists(&UiSelector::ByText("保存剪辑".into())));
        click_video_action(&mut ui, "保存剪辑")?;
        wait_status(&mut ui, "已保存剪辑工程")?;
        let saved: String = fs::read_to_string(&path).map_err(|e: Error| e.to_string())?;
        assert_eq!(
            saved,
            original
                .replace("smooth:", "hold:")
                .replace("mute\n0.25", "mute\n0.5")
        );
        assert!(ui.exists(&UiSelector::ByInputValue(format!("{stem}.dcut"))));
        click_video_action(&mut ui, "清除移动")?;
        wait_status(&mut ui, "已读取当前帧")?;
        assert!(canvas_document_pixel(&ui, 128, 72, 8, 6)?[1] > 230);
        click_video_action(&mut ui, "保存剪辑")?;
        wait_status(&mut ui, "工程已存在，请换个名字")?;
        assert_eq!(
            fs::read_to_string(&path).map_err(|e: Error| e.to_string())?,
            saved
        );
        click_video_action(&mut ui, "完整时段")?;
        click_video_action(&mut ui, "还原区域")?;
        wait_status(&mut ui, "已读取当前帧")?;
        click_video_action(&mut ui, "读取剪辑")?;
        wait_status(&mut ui, "已打开剪辑工程")?;
        assert!(
            ui.exists(&UiSelector::ByText("关键帧 2/3 · 80,24".into())),
            "{width} motion lost"
        );
        assert!(ui.exists(&UiSelector::ByTextContains("标称源帧 12".into())));
        assert!(canvas_document_pixel(&ui, 128, 72, 88, 30)?[1] > 230);
        assert!(canvas_document_pixel(&ui, 128, 72, 8, 6)?[0] > 230);
        fs::write(&path, "DARKROOM-CUT 42\n").map_err(|e: Error| e.to_string())?;
        click_video_action(&mut ui, "读取剪辑")?;
        wait_status(&mut ui, "剪辑工程损坏或版本不支持")?;
        assert!(canvas_document_pixel(&ui, 128, 72, 88, 30)?[1] > 230);
        assert!(ui.exists(&UiSelector::ByText("关键帧 2/3 · 80,24".into())));
        click_video_action(&mut ui, "下一点")?;
        wait_status(&mut ui, "已读取当前帧")?;
        assert!(canvas_document_pixel(&ui, 128, 72, 48, 66)?[1] > 230);
        assert_eq!(
            fs::read_to_string(&seed).map_err(|e: Error| e.to_string())?,
            original
        );
        assert!(!studio.has_unsaved_changes());
    }
    Ok(())
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[test]
fn video_project_reopens_a_pending_anchor_and_keeps_playhead_separate_from_trim()
-> Result<(), String> {
    let dir: TempDir = clip_fixture("pending.mp4", "color=c=red:s=160x90:r=24:d=2", &[])?;
    let video: PathBuf = dir.path().join("pending.mp4");
    let project: PathBuf = video.with_extension("dcut");
    let report = |e: AutomationError| e.to_string();
    {
        let mut studio: Studio = Darkroom::session_with_file(1280, 800, true, &video)?;
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        ui.step_frames(5).map_err(report)?;
        click_video_action(&mut ui, "负片")?;
        click_video_action(&mut ui, "框选蒙版")?;
        wait_status(&mut ui, "在画面上拖动")?;
        video_region_drag(&mut ui, 160, 90, (10.0, 10.0), (30.0, 30.0))?;
        let frame: UiSelector = UiSelector::ByPlaceholder("源帧号（从 0 起）".into());
        for i in [6, 23] {
            ui.scroll_to_node(&frame).map_err(report)?;
            ui.replace_text(&frame, &i.to_string()).map_err(report)?;
            click_video_action(&mut ui, "跳到指定帧")?;
            wait_status(&mut ui, "已读取当前帧")?;
            if i == 6 {
                click_video_action(&mut ui, "记录起点")?;
                wait_status(&mut ui, "已记录蒙版起点")?;
            }
        }
        click_video_action(&mut ui, "保存剪辑")?;
        wait_status(&mut ui, "已保存剪辑工程 · pending.dcut")?;
        let data: String = fs::read_to_string(&project).map_err(|e: Error| e.to_string())?;
        assert!(
            data.ends_with("\n0\n2\nnegative\n-\n10,10,20,20\nkeep\n0.9583333333333334\n0.25\n"),
            "{data}"
        );
    }
    let mut studio: Studio = Darkroom::session_with_file(1280, 800, true, &project)?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
    ui.step_frames(5).map_err(report)?;
    assert!(ui.exists(&UiSelector::ByTextContains("标称源帧 23".into())));
    assert!(ui.exists(&UiSelector::ByTextContains("起点 0.250 s".into())));
    click_video_action(&mut ui, "点选终点")?;
    wait_status(&mut ui, "点击画面设置蒙版中心")?;
    let (u, v): (f32, f32) = video_region_point(&ui, 160, 90, 110.0, 40.0)?;
    ui.click_at(u, v).map_err(report)?;
    wait_status(&mut ui, "已读取当前帧")?;
    assert!(canvas_document_pixel(&ui, 160, 90, 110, 40)?[1] > 230);
    click_video_action(&mut ui, "上一点")?;
    wait_status(&mut ui, "已读取当前帧")?;
    assert!(ui.exists(&UiSelector::ByTextContains("标称源帧 6".into())));
    assert!(canvas_document_pixel(&ui, 160, 90, 20, 20)?[1] > 230);
    Ok(())
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[test]
fn video_project_uses_the_first_visible_source_frame_after_a_fractional_live_in_point()
-> Result<(), String> {
    let dir: TempDir = clip_fixture(
        "start.mkv",
        "color=c=red:s=160x90:r=24:d=2",
        &["-live", "1"],
    )?;
    let source: PathBuf = dir.path().join("start.mkv");
    let path: PathBuf = dir.path().join("start.dcut");
    Darkroom::batch(&[
        "video".into(),
        path.to_string_lossy().into_owned(),
        source.to_string_lossy().into_owned(),
        "0.020".into(),
        "eof".into(),
        "negative".into(),
        "-".into(),
        "0,0,16,12@0:0.25:120,60".into(),
    ])?;
    let mut studio: Studio = Darkroom::session_with_file(1280, 800, true, &path)?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
    ui.step_frames(5)
        .map_err(|e: AutomationError| e.to_string())?;
    assert!(canvas_document_pixel(&ui, 160, 90, 28, 16)?[1] > 230);
    assert!(ui.exists(&UiSelector::ByText("标称源帧 1    ·    可选 1–片尾".into())));
    click_video_action(&mut ui, "下一帧")?;
    wait_status(&mut ui, "已读取当前帧")?;
    assert!(canvas_document_pixel(&ui, 160, 90, 48, 26)?[1] > 230);
    assert!(ui.exists(&UiSelector::ByText("标称源帧 2    ·    可选 1–片尾".into())));
    Ok(())
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[test]
fn video_repeated_steps_and_both_marks_keep_the_same_visible_frame() -> Result<(), String> {
    let dir: TempDir = video_fixture()?;
    let mut studio: Studio =
        Darkroom::session_with_file(1280, 800, true, &dir.path().join("marks.mp4"))?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
    ui.step_frames(5)
        .map_err(|e: AutomationError| e.to_string())?;
    for _ in 0..21 {
        click_video_action(&mut ui, "下一帧")?;
        wait_status(&mut ui, "已读取当前帧")?;
    }
    let blue: [u8; 4] = canvas_document_pixel(&ui, 160, 90, 80, 45)?;
    assert!(blue[2] > 230 && blue[0] < 25, "frame 21: {blue:?}");
    click_video_action(&mut ui, "设为入点")?;
    assert!(ui.exists(&UiSelector::ByInputValue("0.875".into())));
    assert_eq!(canvas_document_pixel(&ui, 160, 90, 80, 45)?, blue);
    click_video_action(&mut ui, "设为出点")?;
    assert!(ui.exists(&UiSelector::ByTextContains(
        "0.875 s    ·    时长 0.042 s".into()
    )));
    assert_eq!(canvas_document_pixel(&ui, 160, 90, 80, 45)?, blue);
    click_video_action(&mut ui, "试看片帧")?;
    wait_status(&mut ui, "已读取当前帧")?;
    assert_eq!(canvas_document_pixel(&ui, 160, 90, 80, 45)?, blue);
    assert!(!studio.has_unsaved_changes());
    Ok(())
}

#[test]
fn compact_file_tab_exposes_two_complete_format_rows_without_scrolling() -> Result<(), String> {
    for (width, height) in [(320, 568), (390, 844)] {
        let doc: Document = Document::new(Rgba32FImage::new(13, 9))?;
        let mut studio: Studio = Darkroom::session_with_document(width, height, true, doc)?;
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        let report = |e: AutomationError| e.to_string();
        ui.step_frames(4).map_err(report)?;
        click(&mut ui, "文件")?;
        let mut previous: f32 = 0.0;
        for formats in [["png", "tif", "jpg", "webp"], ["exr", "fits", "psd", "psb"]] {
            let mut left: f32 = 0.0;
            let mut top: Option<f32> = None;
            for format in formats {
                let b = ui
                    .query(&UiSelector::ByText(format.into()))
                    .map_err(report)?
                    .get_screen_bounds();
                let y: f32 = *top.get_or_insert(b.get_y());
                assert!(
                    (b.get_y() - y).abs() < 1.0
                        && y > previous
                        && y + b.get_height() <= height as f32 - 32.0
                        && b.get_x() >= left
                        && b.get_x() + b.get_width() <= width as f32,
                    "{width} {format} {b:?}, expected row at {y} after x={left}"
                );
                left = b.get_x() + b.get_width();
            }
            previous = top.unwrap_or_default();
        }
        click(&mut ui, "psb")?;
        assert!(ui.exists(&UiSelector::ByText("PSB · 32 位图层 · 曲线烘焙".into())));
        assert!(!studio.has_unsaved_changes());
    }
    Ok(())
}

#[test]
fn export_picker_shows_the_selected_format_and_preservation_limits() -> Result<(), String> {
    for (width, height) in [(1280, 800), (320, 568), (740, 360)] {
        let doc: Document = Document::new(Rgba32FImage::new(13, 9))?;
        let mut studio: Studio = Darkroom::session_with_document(width, height, true, doc)?;
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        let report = |e: AutomationError| e.to_string();
        ui.step_frames(4).map_err(report)?;
        click(&mut ui, "文件")?;
        for (format, detail) in [
            ("webp", "WebP · 8 位无损 · 透明"),
            ("psd", "PSD · 32 位图层 · 曲线烘焙"),
            ("psb", "PSB · 32 位图层 · 曲线烘焙"),
            ("jpg", "JPEG · 8 位有损 · 不透明"),
            ("png", "PNG · 16 位 · 透明"),
        ] {
            let target: UiSelector = UiSelector::ByText(format.into());
            ui.scroll_to_node(&target).map_err(report)?;
            ui.step_frames(4).map_err(report)?;
            let b = ui.query(&target).map_err(report)?.get_screen_bounds();
            assert!(b.get_x() >= 0.0 && b.get_x() + b.get_width() <= width as f32);
            assert!(b.get_y() > 0.0 && b.get_y() + b.get_height() < height as f32 - 20.0);
            click(&mut ui, format)?;
            let action: UiSelector = UiSelector::ByText(format!("导出 {}", format.to_uppercase()));
            let bounds = ui.query(&action).map_err(report)?.get_screen_bounds();
            assert!(bounds.get_x() >= 0.0 && bounds.get_x() + bounds.get_width() <= width as f32);
            assert!(
                ui.exists(&UiSelector::ByText(detail.into())),
                "{width}: {detail}"
            );
        }
        assert!(!studio.has_unsaved_changes());
    }
    Ok(())
}

#[test]
fn animation_export_uses_a_separate_file_action() -> Result<(), String> {
    let mut studio: Studio =
        Darkroom::session_with_document(390, 844, true, Document::new(Rgba32FImage::new(4, 3))?)?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
    ui.step_frames(3)
        .map_err(|e: AutomationError| e.to_string())?;
    click(&mut ui, "文件")?;
    for text in ["导出帧动画", "5 fps", "10 fps", "20 fps"] {
        assert!(ui.exists(&UiSelector::ByText(text.into())), "{text}");
    }
    click(&mut ui, "20 fps")?;
    assert!(!studio.has_unsaved_changes());
    Ok(())
}

#[test]
fn high_iso_preset_updates_real_sliders_and_can_be_reset() -> Result<(), String> {
    let mut studio: Studio =
        Darkroom::session_with_document(390, 844, true, Document::new(Rgba32FImage::new(9, 4))?)?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
    ui.step_frames(3)
        .map_err(|e: AutomationError| e.to_string())?;
    click(&mut ui, "高感降噪")?;
    for label in ["色彩降噪", "+0.65", "+0.20"] {
        assert!(ui.exists(&UiSelector::ByText(label.into())), "{label}");
    }
    for (control, value) in [("降噪", "+0.20"), ("色彩降噪", "+0.65")] {
        verify_slider_row(&ui, control, value)?;
    }
    click(&mut ui, "复原")?;
    assert!(!ui.exists(&UiSelector::ByText("+0.65".into())));
    assert!(!studio.has_unsaved_changes());
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn photo_metadata_is_visible_on_open_and_cleared_on_replacement() -> Result<(), String> {
    let dir: TempDir = tempdir().map_err(|e: Error| e.to_string())?;
    let file: PathBuf = dir.path().join("camera.jpg");
    let base: Vec<u8> = Formats::encode(
        &Rgba32FImage::from_pixel(5, 3, Rgba([0.1, 0.2, 0.3, 1.0])),
        "jpg",
    )?;
    let mut bytes: Vec<u8> = base[..2].to_vec();
    bytes.extend_from_slice(
        b"\xff\xe1\0\x22Exif\0\0II*\0\x08\0\0\0\x01\0\x10\x01\x02\0\x03\0\0\0A7\0\0\0\0\0\0",
    );
    bytes.extend_from_slice(&base[2..]);
    fs::write(&file, &bytes).map_err(|e: Error| e.to_string())?;
    let mut studio: Studio = Darkroom::session_with_file(320, 568, true, &file)?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
    let report = |e: AutomationError| e.to_string();
    ui.step_frames(4).map_err(report)?;
    for name in ["文件", "数据面板", "拍摄"] {
        click(&mut ui, name)?;
    }
    assert!(ui.exists(&UiSelector::ByText("A7".into())));
    click(&mut ui, "文件与工程")?;
    for name in ["新建画布", "数据面板"] {
        let selector: UiSelector = UiSelector::ByText(name.into());
        ui.scroll_to_node(&selector).map_err(report)?;
        ui.step_frames(5).map_err(report)?;
        let bounds = ui.query(&selector).map_err(report)?.get_screen_bounds();
        assert!(
            bounds.get_y() >= 0.0 && bounds.get_y() + bounds.get_height() < 548.0,
            "{name} {bounds:?}"
        );
        click(&mut ui, name)?;
    }
    for _ in 0..60 {
        ui.step_frames(3).map_err(report)?;
        if ui.exists(&UiSelector::ByText("无可用拍摄信息".into())) {
            break;
        }
        sleep(Duration::from_millis(5));
    }
    assert!(ui.exists(&UiSelector::ByText("无可用拍摄信息".into())));
    assert!(!ui.exists(&UiSelector::ByText("A7".into())));
    assert_eq!(fs::read(&file).map_err(|e: Error| e.to_string())?, bytes);
    Ok(())
}

#[test]
fn astro_panel_distinguishes_clipped_maximum_from_light_trails() -> Result<(), String> {
    let mut studio: Studio =
        Darkroom::session_with_document(390, 844, true, Document::new(Rgba32FImage::new(9, 4))?)?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
    ui.step_frames(3)
        .map_err(|e: AutomationError| e.to_string())?;
    click(&mut ui, "天文")?;
    for label in ["亮部", "星轨", "星轨：建议关闭配准并保留全部帧"] {
        assert!(ui.exists(&UiSelector::ByText(label.into())), "{label}");
    }
    Ok(())
}

#[test]
fn history_panel_can_jump_across_edits_and_return_to_latest() -> Result<(), String> {
    let mut doc: Document = Document::new(Rgba32FImage::new(9, 5))?;
    doc.edit(Edit::Duplicate)?;
    doc.edit(Edit::Rename("mask test".into()))?;
    let mut studio: Studio = Darkroom::session_with_document(1280, 800, true, doc)?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
    ui.step_frames(3)
        .map_err(|e: AutomationError| e.to_string())?;
    for name in ["文件", "数据面板", "历史", "快照 01"] {
        click(&mut ui, name)?;
    }
    wait_status(&mut ui, "当前 1 / 3")?;
    click(&mut ui, "文档")?;
    assert!(ui.exists(&UiSelector::ByText("1 / 1".into())));
    click(&mut ui, "历史")?;
    click(&mut ui, "快照 03")?;
    wait_status(&mut ui, "当前 3 / 3")?;
    click(&mut ui, "文档")?;
    assert!(ui.exists(&UiSelector::ByText("mask test".into())));
    Ok(())
}

#[cfg(all(
    any(target_os = "macos", target_os = "linux", target_os = "windows"),
    not(target_env = "ohos")
))]
#[test]
fn unbound_video_actions_never_overwrite_the_open_photo() -> Result<(), String> {
    let mut studio: Studio =
        Darkroom::session_with_document(320, 568, true, Document::new(Rgba32FImage::new(4, 3))?)?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
    let report = |e: AutomationError| e.to_string();
    ui.step_frames(3).map_err(report)?;
    click(&mut ui, "文件")?;
    click(&mut ui, "视频剪辑")?;
    for name in [
        "上一帧",
        "下一帧",
        "添加为图层",
        "框选裁剪",
        "框选蒙版",
        "还原区域",
    ] {
        let selector: UiSelector = UiSelector::ByText(name.into());
        ui.scroll_to_node(&selector).map_err(report)?;
        ui.step_frames(5).map_err(report)?;
        let b = ui.query(&selector).map_err(report)?.get_screen_bounds();
        assert!(
            b.get_y() > 0.0
                && b.get_y() + b.get_height() < 548.0
                && b.get_x() >= 0.0
                && b.get_x() + b.get_width() <= 320.0,
            "{name}: {b:?}"
        );
        click(&mut ui, name)?;
        assert!(ui.exists(&UiSelector::ByTextContains("请先选择视频".into())));
    }
    click(&mut ui, "照片")?;
    assert!(!studio.has_unsaved_changes());
    Ok(())
}

#[test]
fn compact_inspector_reveals_navigation_after_leaving_a_scrolled_page() -> Result<(), String> {
    for (width, height) in [(320, 568), (740, 360)] {
        let doc: Document = Document::new(Rgba32FImage::new(4, 3))?;
        let mut studio: Studio = Darkroom::session_with_document(width, height, true, doc)?;
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        let report = |e: AutomationError| e.to_string();
        ui.step_frames(4).map_err(report)?;
        click(&mut ui, "文件")?;
        let target: UiSelector = UiSelector::ByText("数据面板".into());
        let top: f32 = ui
            .query(&target)
            .map_err(report)?
            .get_screen_bounds()
            .get_y();
        ui.scroll_to_node(&UiSelector::ByText("导出帧动画".into()))
            .map_err(report)?;
        ui.step_frames(5).map_err(report)?;
        assert!(
            ui.query(&target)
                .map_err(report)?
                .get_screen_bounds()
                .get_y()
                < top - 20.0
        );
        click(&mut ui, "图层")?;
        click(&mut ui, "文件")?;
        let restored: f32 = ui
            .query(&target)
            .map_err(report)?
            .get_screen_bounds()
            .get_y();
        assert!(
            (restored - top).abs() < 1.0,
            "{width} expected {top}, got {restored}"
        );
        click(&mut ui, "数据面板")?;
        assert!(ui.exists(&UiSelector::ByText("1 / 1".into())));
        assert!(!studio.has_unsaved_changes());
    }
    Ok(())
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
fn video_region_point(
    ui: &UiAutomator<'_>,
    width: u32,
    height: u32,
    x: f32,
    y: f32,
) -> Result<(f32, f32), String> {
    let bounds = ui
        .query(&UiSelector::ByA11yLabel("影像画布".into()))
        .map_err(|e: AutomationError| e.to_string())?
        .get_screen_bounds();
    let scale: f32 = (bounds.get_width().round() / width as f32)
        .min(bounds.get_height().round() / height as f32);
    let left: f32 = bounds.get_x() + (bounds.get_width().round() - width as f32 * scale) * 0.5;
    let top: f32 = bounds.get_y() + (bounds.get_height().round() - height as f32 * scale) * 0.5;
    Ok((left + x * scale, top + y * scale))
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
fn video_region_drag(
    ui: &mut UiAutomator<'_>,
    width: u32,
    height: u32,
    from: (f32, f32),
    to: (f32, f32),
) -> Result<(), String> {
    let (x1, y1): (f32, f32) = video_region_point(ui, width, height, from.0, from.1)?;
    let (x2, y2): (f32, f32) = video_region_point(ui, width, height, to.0, to.1)?;
    ui.drag_points(x1, y1, x2, y2)
        .map_err(|e: AutomationError| e.to_string())?;
    if from.0 == to.0 || from.1 == to.1 {
        ui.step_frames(3)
            .map_err(|e: AutomationError| e.to_string())?;
        assert!(ui.exists(&UiSelector::ByTextContains("在画面上拖动".into())));
        return Ok(());
    }
    wait_status(ui, "已读取当前帧")
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[test]
fn video_region_pixel_centres_use_inclusive_edges_in_both_directions() -> Result<(), String> {
    let dir: TempDir = video_fixture()?;
    for width in [1334, 1280] {
        for (label, from, to, expected) in [
            ("框选裁剪", (0.5, 0.5), (1.5, 1.5), "0,0,2,2"),
            ("框选裁剪", (1.5, 1.5), (0.5, 0.5), "0,0,2,2"),
            ("框选蒙版", (0.5, 0.5), (1.5, 1.5), "0,0,2,2"),
            ("框选蒙版", (1.5, 1.5), (0.5, 0.5), "0,0,2,2"),
        ] {
            let mut studio: Studio =
                Darkroom::session_with_file(width, 800, true, &dir.path().join("marks.mp4"))?;
            let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
            let report = |e: AutomationError| e.to_string();
            ui.step_frames(6).map_err(report)?;
            click_video_action(&mut ui, label)?;
            wait_status(&mut ui, "在画面上拖动")?;
            video_region_drag(&mut ui, 160, 90, from, to)?;
            assert!(
                ui.exists(&UiSelector::ByInputValue(expected.into())),
                "{width} {label} {from:?} to {to:?} did not select {expected}"
            );
        }
    }
    Ok(())
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[test]
fn video_region_real_drag_commits_one_pixel_but_taps_and_single_axes_do_not() -> Result<(), String>
{
    let dir: TempDir = video_fixture()?;
    for label in ["框选裁剪", "框选蒙版"] {
        let mut studio: Studio =
            Darkroom::session_with_file(1280, 800, true, &dir.path().join("marks.mp4"))?;
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        let report = |e: AutomationError| e.to_string();
        ui.step_frames(6).map_err(report)?;
        click_video_action(&mut ui, label)?;
        wait_status(&mut ui, "在画面上拖动")?;
        video_region_drag(&mut ui, 160, 90, (20.5, 10.5), (20.5, 10.5))?;
        video_region_drag(&mut ui, 160, 90, (20.1, 10.5), (20.9, 10.5))?;
        video_region_drag(&mut ui, 160, 90, (20.5, 10.1), (20.5, 10.9))?;
        assert!(ui.exists(&UiSelector::ByTextContains("在画面上拖动".into())));
        assert!(!ui.exists(&UiSelector::ByInputValue("20,10,1,1".into())));
        video_region_drag(&mut ui, 160, 90, (20.1, 10.1), (20.4, 10.4))?;
        assert!(ui.exists(&UiSelector::ByInputValue("20,10,1,1".into())));
    }
    Ok(())
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[test]
fn video_region_integer_coordinates_and_clipped_edges_remain_stable() -> Result<(), String> {
    let dir: TempDir = video_fixture()?;
    for label in ["框选裁剪", "框选蒙版"] {
        for (from, to, expected) in [
            ((20.0, 10.0), (100.0, 60.0), "20,10,80,50"),
            ((100.0, 60.0), (20.0, 10.0), "20,10,80,50"),
            ((3.0, 3.0), (1.0, 1.0), "1,1,2,2"),
            ((0.5, 0.5), (200.0, 100.0), "0,0,160,90"),
            ((159.5, 89.5), (0.5, 0.5), "0,0,160,90"),
        ] {
            let mut studio: Studio =
                Darkroom::session_with_file(1280, 800, true, &dir.path().join("marks.mp4"))?;
            let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
            let report = |e: AutomationError| e.to_string();
            ui.step_frames(6).map_err(report)?;
            click_video_action(&mut ui, label)?;
            wait_status(&mut ui, "在画面上拖动")?;
            video_region_drag(&mut ui, 160, 90, from, to)?;
            assert!(
                ui.exists(&UiSelector::ByInputValue(expected.into())),
                "{label} {from:?} to {to:?} did not preserve {expected}"
            );
        }
    }
    Ok(())
}

#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[test]
fn video_region_mask_uses_post_crop_space_and_reset_clears_both_regions() -> Result<(), String> {
    let dir: TempDir = video_fixture()?;
    let mut studio: Studio =
        Darkroom::session_with_file(1280, 800, true, &dir.path().join("marks.mp4"))?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
    let report = |e: AutomationError| e.to_string();
    ui.step_frames(6).map_err(report)?;
    click_video_action(&mut ui, "框选裁剪")?;
    wait_status(&mut ui, "在画面上拖动")?;
    video_region_drag(&mut ui, 160, 90, (20.0, 10.0), (100.0, 60.0))?;
    assert!(ui.exists(&UiSelector::ByInputValue("20,10,80,50".into())));
    click_video_action(&mut ui, "框选蒙版")?;
    wait_status(&mut ui, "在画面上拖动")?;
    video_region_drag(&mut ui, 80, 50, (0.5, 0.5), (1.5, 1.5))?;
    assert!(ui.exists(&UiSelector::ByInputValue("0,0,2,2".into())));
    assert!(ui.exists(&UiSelector::ByInputValue("20,10,80,50".into())));
    click_video_action(&mut ui, "框选蒙版")?;
    wait_status(&mut ui, "在画面上拖动")?;
    let (x, y): (f32, f32) = video_region_point(&ui, 80, 50, 10.1, 10.1)?;
    let (to_x, to_y): (f32, f32) = video_region_point(&ui, 80, 50, 20.4, 20.4)?;
    let window: WindowId = ui.app_ref().get_window_state().get_id();
    ui.app_mut().dispatch_window_event(WindowEvent::PointerDown(
        window,
        euv::PointerEvent::mouse(x, y),
    ));
    ui.app_mut().dispatch_window_event(WindowEvent::PointerMove(
        window,
        euv::PointerEvent::mouse(to_x, to_y),
    ));
    ui.pointer_cancel(1).map_err(report)?;
    ui.step_frames(3).map_err(report)?;
    assert!(ui.exists(&UiSelector::ByInputValue("0,0,2,2".into())));
    click_video_action(&mut ui, "还原区域")?;
    wait_status(&mut ui, "已读取当前帧")?;
    assert!(!ui.exists(&UiSelector::ByInputValue("20,10,80,50".into())));
    assert!(!ui.exists(&UiSelector::ByInputValue("0,0,2,2".into())));
    Ok(())
}
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
#[test]
fn video_region_downscaled_source_accepts_a_small_diagonal_at_the_last_pixels() -> Result<(), String>
{
    let dir: TempDir = clip_fixture("wide.mp4", "color=c=green:s=1920x1080:r=24:d=0.25", &[])?;
    let mut studio: Studio =
        Darkroom::session_with_file(1280, 800, true, &dir.path().join("wide.mp4"))?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
    ui.step_frames(6)
        .map_err(|e: AutomationError| e.to_string())?;
    click_video_action(&mut ui, "框选蒙版")?;
    wait_status(&mut ui, "在画面上拖动")?;
    video_region_drag(&mut ui, 1920, 1080, (1919.5, 1079.5), (1918.5, 1078.5))?;
    assert!(ui.exists(&UiSelector::ByInputValue("1918,1078,2,2".into())));
    click_video_action(&mut ui, "框选裁剪")?;
    wait_status(&mut ui, "在画面上拖动")?;
    video_region_drag(&mut ui, 1920, 1080, (1888.0, 1060.0), (1640.0, 1000.0))?;
    assert!(ui.exists(&UiSelector::ByInputValue("1640,1000,248,60".into())));
    assert!(!ui.exists(&UiSelector::ByInputValue("1918,1078,2,2".into())));
    assert!(!studio.has_unsaved_changes());
    Ok(())
}
