use super::*;

#[test]
fn batch_rejects_sparse_image_one_byte_over_decoder_limit() -> Result<(), String> {
    let dir: TempDir = tempdir().map_err(|e: Error| e.to_string())?;
    let source: String = sparse_file(&dir, "oversized.fits", 512 * 1024 * 1024 + 1)?;
    let error: String = batch_error(&dir, &source);
    assert!(error.contains(FILE_LIMIT_MESSAGE), "{error}");
    Ok(())
}

#[test]
fn batch_rejects_sparse_document_one_byte_over_project_limit() -> Result<(), String> {
    let dir: TempDir = tempdir().map_err(|e: Error| e.to_string())?;
    let source: String = sparse_file(&dir, "oversized.darkroom", 1024 * 1024 * 1024 + 1)?;
    let error: String = batch_error(&dir, &source);
    assert!(error.contains(FILE_LIMIT_MESSAGE), "{error}");
    Ok(())
}

#[test]
#[cfg(unix)]
fn batch_rejects_directory_input_without_reading_it() -> Result<(), String> {
    let dir: TempDir = tempdir().map_err(|e: Error| e.to_string())?;
    let source: String = dir.path().to_string_lossy().into_owned();
    let error: String = batch_error(&dir, &source);
    assert!(error.contains("输入不是普通文件"), "{error}");
    Ok(())
}

#[test]
fn batch_reads_a_regular_image_through_the_bounded_reader() -> Result<(), String> {
    let dir: TempDir = tempdir().map_err(|e: Error| e.to_string())?;
    let source: String = dir.path().join("frame.fits").to_string_lossy().into_owned();
    let output: String = dir.path().join("out.png").to_string_lossy().into_owned();
    let image: Rgba32FImage = Rgba32FImage::from_pixel(2, 2, Rgba([0.5, 0.25, 0.125, 1.0]));
    fs::write(&source, Formats::encode(&image, "fits")?).map_err(|e: Error| e.to_string())?;
    Darkroom::batch(&["levels".into(), output, source])?;
    Ok(())
}

#[test]
fn batch_reads_a_regular_document_through_the_project_limit() -> Result<(), String> {
    let dir: TempDir = tempdir().map_err(|e: Error| e.to_string())?;
    let source: String = dir
        .path()
        .join("bad.darkroom")
        .to_string_lossy()
        .into_owned();
    fs::write(&source, b"not a project").map_err(|e: Error| e.to_string())?;
    let error: String = batch_error(&dir, &source);
    assert!(error.contains("invalid project magic"), "{error}");
    Ok(())
}

fn sparse_file(dir: &TempDir, name: &str, length: u64) -> Result<String, String> {
    let path: String = dir.path().join(name).to_string_lossy().into_owned();
    let file: fs::File = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&path)
        .map_err(|e: Error| e.to_string())?;
    file.set_len(length).map_err(|e: Error| e.to_string())?;
    drop(file);
    Ok(path)
}

fn batch_error(dir: &TempDir, source: &str) -> String {
    let output: String = dir.path().join("out.png").to_string_lossy().into_owned();
    Darkroom::batch(&["levels".into(), output, source.to_owned()])
        .expect_err("invalid input must return an error")
}

const FILE_LIMIT_MESSAGE: &str = "输入超过内存安全限制";
#[test]
fn ser_window_reads_only_requested_slices_above_four_gib() -> Result<(), String> {
    let dir: TempDir = tempdir().map_err(|e: Error| e.to_string())?;
    let path = |s: &str| dir.path().join(s).to_string_lossy().into_owned();
    let source: String = path("moon.SER");
    let output: String = path("section.darkroom");
    let mut header: [u8; 178] = [0; 178];
    header[..14].copy_from_slice(b"LUCAM-RECORDER");
    let count: u32 = 8_388_610;
    for (i, value) in [16u32, 16, 16, count].into_iter().enumerate() {
        header[26 + i * 4..30 + i * 4].copy_from_slice(&value.to_le_bytes());
    }
    let mut capture: fs::File = fs::File::create(&source).map_err(|e: Error| e.to_string())?;
    capture
        .write_all(&header)
        .map_err(|e: Error| e.to_string())?;
    capture
        .seek(SeekFrom::Start(178 + (1u64 << 32)))
        .map_err(|e: Error| e.to_string())?;
    for word in [0x1234u16, 0x8765] {
        capture
            .write_all(&word.to_le_bytes().repeat(256))
            .map_err(|e: Error| e.to_string())?;
    }
    drop(capture);
    let args: [String; 6] = [
        "ser".into(),
        output.clone(),
        source.clone(),
        (count - 1).to_string(),
        count.to_string(),
        "siril".into(),
    ];
    Darkroom::batch(&args)?;
    let doc: Document = Document::decode(&fs::read(output).map_err(|e: Error| e.to_string())?)?;
    assert_eq!(doc.images().len(), 2);
    for (i, word) in [0x1234u16, 0x8765].into_iter().enumerate() {
        assert_eq!(
            doc.layers()[i].get_name_ref(),
            &format!("moon.SER · {}", u64::from(count) - 1 + i as u64)
        );
        assert!((doc.images()[i].get_pixel(7, 9)[0] - f32::from(word) / 65535.0).abs() < 1.0e-7);
    }
    assert_eq!(
        fs::metadata(&source)
            .map_err(|e: Error| e.to_string())?
            .len(),
        178 + (1u64 << 32) + 1024
    );
    Ok(())
}
#[test]
fn ser_stack_uses_only_selected_frames_and_refuses_ambiguous_ranges() -> Result<(), String> {
    let dir: TempDir = tempdir().map_err(|e: Error| e.to_string())?;
    let path = |s: &str| dir.path().join(s).to_string_lossy().into_owned();
    let source: String = path("light.ser");
    let mut bytes: Vec<u8> = vec![0; 178];
    bytes[..14].copy_from_slice(b"LUCAM-RECORDER");
    for (i, value) in [32u32, 24, 8, 4].into_iter().enumerate() {
        bytes[26 + i * 4..30 + i * 4].copy_from_slice(&value.to_le_bytes());
    }
    for v in [255u8, 32, 96, 225] {
        bytes.extend_from_slice(&[v; 768]);
    }
    fs::write(&source, &bytes).map_err(|e: Error| e.to_string())?;
    let output: String = path("result.fits");
    let args: [String; 9] = [
        "ser-stack".into(),
        output.clone(),
        source.clone(),
        "2".into(),
        "3".into(),
        "spec".into(),
        "none".into(),
        "mean".into(),
        "1".into(),
    ];
    let report: String = Darkroom::batch(&args)?;
    assert!(report.contains("2/2"));
    let saved: Vec<u8> = fs::read(&output).map_err(|e: Error| e.to_string())?;
    let image: Vec<Rgba32FImage> = Formats::decode(&saved, "fits")?;
    assert!(
        image[0]
            .pixels()
            .all(|p: &Rgba<f32>| (p[0] - 64.0 / 255.0).abs() < 1.0e-6)
    );
    assert!(Darkroom::batch(&args).is_err());
    assert_eq!(fs::read(output).map_err(|e: Error| e.to_string())?, saved);
    let target: String = path("bad.fits");
    for (index, value) in [
        (3, "0"),
        (3, "4"),
        (4, "5"),
        (4, "2"),
        (5, "auto"),
        (6, "star"),
        (7, "avg"),
        (8, "NaN"),
    ] {
        let mut invalid: [String; 9] = args.clone();
        invalid[1] = target.clone();
        invalid[index] = value.into();
        assert!(
            Darkroom::batch(&invalid).is_err(),
            "accepted {index}={value}"
        );
    }
    assert!(
        Darkroom::batch(&[
            "ser".into(),
            target,
            source.clone(),
            "2".into(),
            "3".into(),
            "spec".into()
        ])
        .is_err()
    );
    assert!(!dir.path().join("bad.fits").exists());
    assert_eq!(fs::read(source).map_err(|e: Error| e.to_string())?, bytes);
    Ok(())
}
