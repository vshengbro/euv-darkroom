use super::*;

#[test]
fn clean_window_closes_without_prompt() -> Result<(), String> {
    let mut studio: Studio = Darkroom::session(1050, 780, true)?;
    let id: WindowId = studio.get_app().get_window_state().get_id();
    studio
        .get_mut_app()
        .dispatch_window_event(WindowEvent::CloseRequested(id));
    assert!(!studio.protect_close());
    assert!(!studio.get_app().get_running());
    Ok(())
}

#[test]
fn window_close_while_busy_and_after_edit_keeps_document_until_discard() -> Result<(), String> {
    let mut studio: Studio = Darkroom::session(1280, 840, true)?;
    let id: WindowId = studio.get_app().get_window_state().get_id();
    let report = |e: AutomationError| e.to_string();
    {
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        ui.step_frames(3).map_err(report)?;
        for text in ["工具", "画笔"] {
            ui.click(&UiSelector::ByText(text.into())).map_err(report)?;
            ui.step_frames(3).map_err(report)?;
        }
        ui.click_at(500.0, 400.0).map_err(report)?;
    }
    studio
        .get_mut_app()
        .dispatch_window_event(WindowEvent::CloseRequested(id));
    assert!(studio.protect_close());
    assert!(studio.get_app().get_running());
    {
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        for _ in 0..360 {
            ui.step().map_err(report)?;
            if ui.exists(&UiSelector::ByTextContains("|     完成".into())) {
                break;
            }
            sleep(Duration::from_millis(10));
        }
        assert!(ui.exists(&UiSelector::ByTextContains("|     完成".into())));
        ui.click(&UiSelector::ByText("打开".into()))
            .map_err(report)?;
        ui.step_frames(3).map_err(report)?;
        assert!(ui.exists(&UiSelector::ByText("放弃并打开".into())));
    }
    for action in ["取消", "放弃并关闭"] {
        assert!(studio.has_unsaved_changes());
        studio
            .get_mut_app()
            .dispatch_window_event(WindowEvent::CloseRequested(id));
        assert!(studio.protect_close());
        let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
        ui.step_frames(4).map_err(report)?;
        assert!(!ui.exists(&UiSelector::ByText("放弃并打开".into())));
        assert!(ui.exists(&UiSelector::ByText("放弃并关闭".into())));
        ui.click(&UiSelector::ByText(action.into()))
            .map_err(report)?;
        ui.step_frames(3).map_err(report)?;
        if action == "取消" {
            assert!(!ui.exists(&UiSelector::ByText("放弃并关闭".into())));
            assert!(studio.get_app().get_running());
            assert!(studio.has_unsaved_changes());
        }
    }
    assert!(!studio.get_app().get_running());
    assert!(!studio.protect_close());
    Ok(())
}

#[test]
fn terminate_with_pending_preview_restores_the_editor_and_the_same_image() -> Result<(), String> {
    let mut studio: Studio = Darkroom::session(1280, 840, true)?;
    let report = |e: AutomationError| e.to_string();
    let sample = |ui: &UiAutomator<'_>| -> Result<Vec<u8>, String> {
        let (width, _, frame): (u32, u32, Vec<u8>) =
            ui.capture_rgba_snapshot().ok_or("no preview")?;
        let offset: usize = ((400 * width + 500) * 4) as usize;
        Ok(frame[offset..offset + 4].to_vec())
    };
    let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
    ui.step_frames(3).map_err(report)?;
    let original: Vec<u8> = sample(&ui)?;
    for action in ["曲线", "提亮", "预览曲线"] {
        ui.click(&UiSelector::ByText(action.into()))
            .map_err(report)?;
        ui.step_frames(3).map_err(report)?;
    }
    for _ in 0..250 {
        ui.step().map_err(report)?;
        if ui.exists(&UiSelector::ByTextContains("曲线预览".into())) {
            break;
        }
        sleep(Duration::from_millis(12));
    }
    let preview: Vec<u8> = sample(&ui)?;
    assert_ne!(original, preview);
    assert!(studio.has_unsaved_changes());
    studio
        .get_mut_app()
        .dispatch_system_event(SystemEvent::Terminate);
    assert!(!studio.get_app().get_running());
    assert!(studio.protect_close());
    let mut resumed: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
    resumed.step_frames(3).map_err(report)?;
    assert!(resumed.exists(&UiSelector::ByText("放弃并关闭".into())));
    resumed
        .click(&UiSelector::ByText("取消".into()))
        .map_err(report)?;
    resumed.step_frames(3).map_err(report)?;
    assert_eq!(sample(&resumed)?, preview);
    resumed
        .click(&UiSelector::ByText("返回调色".into()))
        .map_err(report)?;
    resumed.step_frames(3).map_err(report)?;
    assert_eq!(sample(&resumed)?, original);
    assert!(!studio.has_unsaved_changes());
    Ok(())
}
