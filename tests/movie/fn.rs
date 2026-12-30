use super::*;

#[test]
fn video_rejects_unknown_optional_flag() -> Result<(), String> {
    let dir: TempDir = tempdir().map_err(|e: Error| e.to_string())?;
    let output: String = dir.path().join("out.png").to_string_lossy().into_owned();
    let input: String = dir.path().join("in.mp4").to_string_lossy().into_owned();
    let error: String = Darkroom::batch(&[
        "video".into(),
        output,
        input,
        "0".into(),
        "1".into(),
        "none".into(),
        "-".into(),
        "-".into(),
        "unmute".into(),
    ])
    .expect_err("an unknown optional flag must be rejected");
    assert!(error.contains("mute"), "{error}");
    Ok(())
}

#[test]
fn video_rejects_unsupported_output_patterns() -> Result<(), String> {
    let dir: TempDir = tempdir().map_err(|e: Error| e.to_string())?;
    let input: String = dir.path().join("in.mp4").to_string_lossy().into_owned();
    for output in [
        dir.path().join("out.gif").to_string_lossy().into_owned(),
        dir.path()
            .join("frame%03d.png")
            .to_string_lossy()
            .into_owned(),
    ] {
        let error: String = Darkroom::batch(&[
            "video".into(),
            output.clone(),
            input.clone(),
            "0".into(),
            "1".into(),
            "none".into(),
            "-".into(),
            "-".into(),
        ])
        .expect_err("unsupported output modes must be rejected");
        assert!(error.contains("OUT"), "{output}: {error}");
        assert!(!Path::new(&output).exists());
    }
    Ok(())
}

#[test]
fn video_rejects_nonlocal_and_option_like_inputs() -> Result<(), String> {
    let dir: TempDir = tempdir().map_err(|e: Error| e.to_string())?;
    for input in [
        "https://example.invalid/clip.mp4",
        "file:///tmp/clip.mp4",
        "concat:/tmp/list.txt",
        "-protocol_whitelist",
    ] {
        let output: String = dir.path().join("out.png").to_string_lossy().into_owned();
        let error: String = Darkroom::batch(&[
            "video".into(),
            output,
            input.into(),
            "0".into(),
            "1".into(),
            "none".into(),
            "-".into(),
            "-".into(),
        ])
        .expect_err("nonlocal and option-like inputs must be rejected");
        assert!(error.contains("local regular file"), "{input}: {error}");
    }
    Ok(())
}

#[test]
fn video_rejects_malformed_crop_before_opening_input() -> Result<(), String> {
    let dir: TempDir = tempdir().map_err(|e: Error| e.to_string())?;
    let output: String = dir.path().join("out.png").to_string_lossy().into_owned();
    let input: String = dir.path().join("in.mp4").to_string_lossy().into_owned();
    let error: String = Darkroom::batch(&[
        "video".into(),
        output,
        input,
        "0".into(),
        "1".into(),
        "none".into(),
        "1,2,3".into(),
        "-".into(),
    ])
    .expect_err("a crop must contain four integers");
    assert!(error.contains("CROP"), "{error}");
    Ok(())
}

#[test]
fn video_rejects_unknown_effect_before_opening_input() -> Result<(), String> {
    let dir: TempDir = tempdir().map_err(|e: Error| e.to_string())?;
    let output: String = dir.path().join("out.png").to_string_lossy().into_owned();
    let input: String = dir.path().join("in.mp4").to_string_lossy().into_owned();
    let error: String = Darkroom::batch(&[
        "video".into(),
        output,
        input,
        "0".into(),
        "1".into(),
        "sepia".into(),
        "-".into(),
        "-".into(),
    ])
    .expect_err("an unknown effect must be rejected");
    assert!(error.contains("EFFECT"), "{error}");
    Ok(())
}

#[test]
fn video_rejects_end_not_greater_than_start() -> Result<(), String> {
    let dir: TempDir = tempdir().map_err(|e: Error| e.to_string())?;
    let output: String = dir.path().join("out.mp4").to_string_lossy().into_owned();
    let input: String = dir.path().join("in.mp4").to_string_lossy().into_owned();
    let error: String = Darkroom::batch(&[
        "video".into(),
        output.clone(),
        input,
        "1.0".into(),
        "1.0".into(),
        "none".into(),
        "-".into(),
        "-".into(),
    ])
    .expect_err("an empty time range must be rejected");
    assert!(error.contains("END must be greater than START"), "{error}");
    assert!(!Path::new(&output).exists());
    Ok(())
}
