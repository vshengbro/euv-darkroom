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
    bytes[..14].copy_from_slice("LUCAM-RECORDER".as_bytes());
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

#[test]
fn stack_writes_an_independent_utf8_csv_report() -> Result<(), String> {
    let dir: TempDir = tempdir().map_err(|e: Error| e.to_string())?;
    let [first, second]: [String; 2] = stack_sources(&dir)?;
    let report: String = dir.path().join("report.csv").to_string_lossy().into_owned();
    Darkroom::batch(&[
        "stack".into(),
        report.clone(),
        "none".into(),
        "mean".into(),
        "1".into(),
        first,
        second,
    ])?;
    let bytes: Vec<u8> = fs::read(&report).map_err(|e: Error| e.to_string())?;
    assert!(bytes.starts_with(&[0xef, 0xbb, 0xbf]), "missing UTF-8 BOM");
    let text: String = String::from_utf8(bytes).map_err(|error| error.to_string())?;
    let rows: Vec<&str> = text.split_terminator("\r\n").collect();
    assert_eq!(rows.len(), 3);
    assert_eq!(
        rows[0],
        "\u{feff}layer,name,decision,quality_pct,reference,dx_px,dy_px,rotation_deg,registration,method,scope,selection,keep_fraction"
    );
    let first: &str = if cfg!(windows) {
        "1,\"first,quoted.fits\",used,"
    } else {
        "1,\"first,\"\"quoted\"\".fits\",used,"
    };
    for (line, prefix) in [(rows[1], first), (rows[2], "2,\"second.fits\",used,")] {
        let quality: &str = line
            .strip_prefix(prefix)
            .and_then(|s: &str| s.strip_suffix(",0,,,,none,mean,full,auto,1"))
            .ok_or("unexpected frame record")?;
        assert!((0.0..=100.0).contains(&quality.parse::<f64>().map_err(|e| e.to_string())?));
    }
    assert_eq!(
        fs::read_dir(dir.path())
            .map_err(|e: Error| e.to_string())?
            .count(),
        3,
        "CSV output must not create an image export"
    );
    Ok(())
}

#[test]
fn stack_without_csv_keeps_the_original_image_export_path() -> Result<(), String> {
    let dir: TempDir = tempdir().map_err(|e: Error| e.to_string())?;
    let [first, second]: [String; 2] = stack_sources(&dir)?;
    let output: String = dir.path().join("out.fits").to_string_lossy().into_owned();
    Darkroom::batch(&[
        "stack".into(),
        output.clone(),
        "none".into(),
        "mean".into(),
        "1".into(),
        first,
        second,
    ])?;
    let saved: Vec<Rgba32FImage> =
        Formats::decode(&fs::read(output).map_err(|e: Error| e.to_string())?, "fits")?;
    assert_eq!(saved.len(), 1);
    assert_eq!(saved[0].dimensions(), (8, 8));
    Ok(())
}

#[test]
fn stack_csv_refuses_to_overwrite_an_existing_report() -> Result<(), String> {
    let dir: TempDir = tempdir().map_err(|e: Error| e.to_string())?;
    let [first, second]: [String; 2] = stack_sources(&dir)?;
    let report: String = dir.path().join("report.csv").to_string_lossy().into_owned();
    fs::write(&report, b"keep").map_err(|e: Error| e.to_string())?;
    let error: String = Darkroom::batch(&[
        "stack".into(),
        report.clone(),
        "none".into(),
        "mean".into(),
        "1".into(),
        first,
        second,
    ])
    .expect_err("an existing CSV report must not be overwritten");
    assert!(error.contains("Output already exists"), "{error}");
    assert_eq!(fs::read(report).map_err(|e: Error| e.to_string())?, b"keep");
    Ok(())
}

#[test]
fn stack_csv_rejects_invalid_controls_without_creating_a_report() -> Result<(), String> {
    let dir: TempDir = tempdir().map_err(|e: Error| e.to_string())?;
    let [first, second]: [String; 2] = stack_sources(&dir)?;
    let report: String = dir.path().join("report.csv").to_string_lossy().into_owned();
    for (index, value) in [
        (2, "auto"),
        (3, "avg"),
        (4, "0"),
        (4, "NaN"),
        (6, "missing.fits"),
    ] {
        let mut args: [String; 7] = [
            "stack".into(),
            report.clone(),
            "none".into(),
            "mean".into(),
            "1".into(),
            first.clone(),
            second.clone(),
        ];
        args[index] = value.into();
        assert!(Darkroom::batch(&args).is_err(), "accepted {index}={value}");
        assert!(!dir.path().join("report.csv").exists());
    }
    assert!(
        Darkroom::batch(&[
            "stack".into(),
            report.clone(),
            "none".into(),
            "mean".into(),
            "1".into(),
            first,
        ])
        .is_err()
    );
    assert!(!dir.path().join("report.csv").exists());
    Ok(())
}

#[test]
fn convert_does_not_turn_an_arbitrary_output_into_a_stack_report() -> Result<(), String> {
    let dir: TempDir = tempdir().map_err(|e: Error| e.to_string())?;
    let [first, _]: [String; 2] = stack_sources(&dir)?;
    let report: String = dir.path().join("report.csv").to_string_lossy().into_owned();
    let error: String = Darkroom::batch(&["convert".into(), report.clone(), first])
        .expect_err("convert must not accept a CSV report destination");
    assert!(error.contains("unsupported encode extension"), "{error}");
    assert!(!dir.path().join("report.csv").exists());
    Ok(())
}

#[test]
fn ser_stack_csv_evaluates_a_full_window_without_creating_project_layers() -> Result<(), String> {
    let dir: TempDir = tempdir().map_err(|e: Error| e.to_string())?;
    let source: PathBuf = dir.path().join("星空.ser");
    let report: PathBuf = dir.path().join("星空.csv");
    let mut bytes: Vec<u8> = vec![0; 178];
    bytes[..14].copy_from_slice("LUCAM-RECORDER".as_bytes());
    for (index, value) in [4u32, 4, 8, 4100].into_iter().enumerate() {
        bytes[26 + index * 4..30 + index * 4].copy_from_slice(&value.to_le_bytes());
    }
    for _ in 0..4100 {
        bytes.extend_from_slice(&[
            0, 255, 0, 255, 255, 0, 255, 0, 0, 255, 0, 255, 255, 0, 255, 0,
        ]);
    }
    fs::write(&source, &bytes).map_err(|e: Error| e.to_string())?;
    let export = |last: &str| {
        Darkroom::batch(&[
            "ser-stack".into(),
            report.to_string_lossy().into_owned(),
            source.to_string_lossy().into_owned(),
            "4".into(),
            last.into(),
            "spec".into(),
            "none".into(),
            "sigma".into(),
            "0.125".into(),
        ])
    };
    assert!(export("4100").is_err());
    assert!(!report.exists());
    let message: String = export("4099")?;
    assert!(message.starts_with("selected 512/4096 "), "{message}");
    let text: String = fs::read_to_string(report).map_err(|e: Error| e.to_string())?;
    let rows: Vec<&str> = text.split_terminator("\r\n").skip(1).collect();
    assert_eq!(rows.len(), 4096);
    for (i, line) in rows.iter().enumerate() {
        let decision: &str = if i < 512 { "used" } else { "below_cut" };
        assert_eq!(
            *line,
            format!(
                "{},\"星空.ser · {}\",{decision},100.000000,0,,,,none,sigma,full,auto,0.125",
                i + 1,
                i + 4
            )
        );
    }
    assert_eq!(fs::read(source).map_err(|e: Error| e.to_string())?, bytes);
    Ok(())
}

#[test]
fn ser_stack_csv_preserves_original_frame_numbers() -> Result<(), String> {
    let dir: TempDir = tempdir().map_err(|e: Error| e.to_string())?;
    let source: String = dir
        .path()
        .join(if cfg!(windows) {
            "moon,raw.SER"
        } else {
            "moon,\"raw\".SER"
        })
        .to_string_lossy()
        .into_owned();
    let mut bytes: Vec<u8> = vec![0; 178];
    bytes[..14].copy_from_slice("LUCAM-RECORDER".as_bytes());
    for (index, value) in [8u32, 8, 16, 4].into_iter().enumerate() {
        bytes[26 + index * 4..30 + index * 4].copy_from_slice(&value.to_le_bytes());
    }
    for value in [255u16, 32, 96, 225] {
        for y in 0..8 {
            for x in 0..8 {
                bytes.extend_from_slice(&((value + x * 3 + y * 5) % 256).to_le_bytes());
            }
        }
    }
    fs::write(&source, &bytes).map_err(|e: Error| e.to_string())?;
    let report: String = dir.path().join("report.csv").to_string_lossy().into_owned();
    Darkroom::batch(&[
        "ser-stack".into(),
        report.clone(),
        source.clone(),
        "2".into(),
        "3".into(),
        "spec".into(),
        "none".into(),
        "mean".into(),
        "1".into(),
    ])?;
    let text: String = fs::read_to_string(&report).map_err(|e: Error| e.to_string())?;
    let rows: Vec<&str> = text.split_terminator("\r\n").skip(1).collect();
    assert_eq!(rows.len(), 2);
    let quoted: &str = if cfg!(windows) {
        "moon,raw.SER"
    } else {
        "moon,\"\"raw\"\".SER"
    };
    for (i, line) in rows.iter().enumerate() {
        let prefix: String = format!("{},\"{quoted} · {}\",used,", i + 1, i + 2);
        assert!(
            line.starts_with(&prefix) && line.ends_with(",0,,,,none,mean,full,auto,1"),
            "{line}"
        );
    }
    assert_eq!(
        fs::read_dir(dir.path())
            .map_err(|e: Error| e.to_string())?
            .count(),
        2,
        "CSV output must not create an image export"
    );
    assert_eq!(fs::read(source).map_err(|e: Error| e.to_string())?, bytes);
    Ok(())
}

fn stack_sources(dir: &TempDir) -> Result<[String; 2], String> {
    let first: String = dir
        .path()
        .join(if cfg!(windows) {
            "first,quoted.fits"
        } else {
            "first,\"quoted\".fits"
        })
        .to_string_lossy()
        .into_owned();
    let second: String = dir
        .path()
        .join("second.fits")
        .to_string_lossy()
        .into_owned();
    for (index, source) in [&first, &second].into_iter().enumerate() {
        let image: Rgba32FImage = Rgba32FImage::from_fn(8, 8, |x: u32, y: u32| {
            let value: f32 = ((x * 37 + y * 53 + index as u32 * 11) % 251) as f32 / 250.0;
            Rgba([value, value, value, 1.0])
        });
        fs::write(source, Formats::encode(&image, "fits")?).map_err(|e: Error| e.to_string())?;
    }
    Ok([first, second])
}
