use super::*;

#[test]
fn luma_select_uses_relative_active_layer_luminance_and_preserves_the_project() -> Result<(), String>
{
    let dir: TempDir = tempdir().map_err(|e: Error| e.to_string())?;
    let source: String = dir
        .path()
        .join("source.darkroom")
        .to_string_lossy()
        .into_owned();
    let output: String = dir
        .path()
        .join("selected.darkroom")
        .to_string_lossy()
        .into_owned();
    let active: String = dir
        .path()
        .join("active.fits")
        .to_string_lossy()
        .into_owned();
    let background: String = dir
        .path()
        .join("background.fits")
        .to_string_lossy()
        .into_owned();
    let image: Rgba32FImage = Rgba32FImage::from_fn(5, 1, |x: u32, _: u32| {
        let value: f32 = (x + 1) as f32 * 100.0;
        Rgba([value, value, value, 1.0])
    });
    let under: Rgba32FImage = Rgba32FImage::from_pixel(5, 1, Rgba([1000.0, 0.0, 0.0, 1.0]));
    fs::write(&active, Formats::encode(&image, "fits")?).map_err(|e: Error| e.to_string())?;
    fs::write(&background, Formats::encode(&under, "fits")?).map_err(|e: Error| e.to_string())?;
    Darkroom::batch(&["layers".into(), source.clone(), background, active])?;
    let original: Vec<u8> = fs::read(&source).map_err(|e: Error| e.to_string())?;
    Darkroom::batch(&[
        "luma".into(),
        output.clone(),
        source.clone(),
        "0.5".into(),
        "1".into(),
        "0.5".into(),
        "select".into(),
    ])?;
    let selected: Document =
        Document::decode(&fs::read(output).map_err(|e: Error| e.to_string())?)?;
    let coverage: &[f32] = selected.selection().ok_or("selection was not created")?;
    assert_eq!(coverage.len(), 5);
    for (actual, expected) in coverage.iter().zip([0.0, 0.5, 1.0, 1.0, 1.0]) {
        assert!((actual - expected).abs() < 1e-6, "{actual} != {expected}");
    }
    assert_eq!(selected.layers().len(), 2);
    assert_eq!(selected.active(), 1);
    assert_eq!(selected.active_image(), &image);
    assert_eq!(selected.images()[0], &under);
    assert!(selected.layers()[0].mask().is_none());
    assert_eq!(
        fs::read(source).map_err(|e: Error| e.to_string())?,
        original
    );
    Ok(())
}

#[test]
fn luma_intersect_multiplies_the_existing_selection() -> Result<(), String> {
    let dir: TempDir = tempdir().map_err(|e: Error| e.to_string())?;
    let source: String = dir
        .path()
        .join("source.fits")
        .to_string_lossy()
        .into_owned();
    let selected: String = dir
        .path()
        .join("selected.darkroom")
        .to_string_lossy()
        .into_owned();
    let output: String = dir
        .path()
        .join("intersected.darkroom")
        .to_string_lossy()
        .into_owned();
    let image: Rgba32FImage = Rgba32FImage::from_fn(5, 1, |x: u32, _: u32| {
        let value: f32 = (x + 1) as f32 * 100.0;
        Rgba([value, value, value, 1.0])
    });
    let original: Vec<u8> = Formats::encode(&image, "fits")?;
    fs::write(&source, &original).map_err(|e: Error| e.to_string())?;
    Darkroom::batch(&[
        "luma".into(),
        selected.clone(),
        source.clone(),
        "0.5".into(),
        "1".into(),
        "0.5".into(),
        "select".into(),
    ])?;
    let selected_bytes: Vec<u8> = fs::read(&selected).map_err(|e: Error| e.to_string())?;
    Darkroom::batch(&[
        "luma".into(),
        output.clone(),
        selected.clone(),
        "0".into(),
        "0.5".into(),
        "0.5".into(),
        "intersect".into(),
    ])?;
    let doc: Document = Document::decode(&fs::read(output).map_err(|e: Error| e.to_string())?)?;
    let coverage: &[f32] = doc.selection().ok_or("selection was not preserved")?;
    assert_eq!(coverage.len(), 5);
    for (actual, expected) in coverage.iter().zip([0.0, 0.5, 1.0, 0.5, 0.0]) {
        assert!((actual - expected).abs() < 1e-6, "{actual} != {expected}");
    }
    assert!(doc.layers()[0].mask().is_none());
    assert_eq!(
        fs::read(selected).map_err(|e: Error| e.to_string())?,
        selected_bytes
    );
    assert_eq!(
        fs::read(source).map_err(|e: Error| e.to_string())?,
        original
    );
    Ok(())
}

#[test]
fn luma_reveal_replaces_the_active_mask_and_clears_the_selection() -> Result<(), String> {
    let dir: TempDir = tempdir().map_err(|e: Error| e.to_string())?;
    let source: String = dir
        .path()
        .join("source.darkroom")
        .to_string_lossy()
        .into_owned();
    let active: String = dir
        .path()
        .join("active.fits")
        .to_string_lossy()
        .into_owned();
    let background: String = dir
        .path()
        .join("background.fits")
        .to_string_lossy()
        .into_owned();
    let first: String = dir
        .path()
        .join("first.darkroom")
        .to_string_lossy()
        .into_owned();
    let selected: String = dir
        .path()
        .join("selected.darkroom")
        .to_string_lossy()
        .into_owned();
    let output: String = dir
        .path()
        .join("revealed.darkroom")
        .to_string_lossy()
        .into_owned();
    let image: Rgba32FImage = Rgba32FImage::from_fn(5, 1, |x: u32, _: u32| {
        let value: f32 = (x + 1) as f32 * 100.0;
        Rgba([value, value, value, 1.0])
    });
    let under: Rgba32FImage = Rgba32FImage::from_pixel(5, 1, Rgba([1000.0, 0.0, 0.0, 0.0]));
    fs::write(&active, Formats::encode(&image, "fits")?).map_err(|e: Error| e.to_string())?;
    fs::write(&background, Formats::encode(&under, "fits")?).map_err(|e: Error| e.to_string())?;
    Darkroom::batch(&["layers".into(), source.clone(), background, active])?;
    let original: Vec<u8> = fs::read(&source).map_err(|e: Error| e.to_string())?;
    Darkroom::batch(&[
        "luma".into(),
        first.clone(),
        source,
        "0".into(),
        "0.5".into(),
        "0.5".into(),
        "reveal".into(),
    ])?;
    let first_bytes: Vec<u8> = fs::read(&first).map_err(|e: Error| e.to_string())?;
    Darkroom::batch(&[
        "luma".into(),
        selected.clone(),
        first.clone(),
        "0".into(),
        "0.5".into(),
        "0.5".into(),
        "select".into(),
    ])?;
    Darkroom::batch(&[
        "luma".into(),
        output.clone(),
        selected,
        "0.5".into(),
        "1".into(),
        "0.5".into(),
        "reveal".into(),
    ])?;
    let doc: Document = Document::decode(&fs::read(output).map_err(|e: Error| e.to_string())?)?;
    let mask: &[f32] = doc.layers()[doc.active()]
        .mask()
        .ok_or("active mask was not created")?;
    for (actual, expected) in mask.iter().zip([0.0, 0.5, 1.0, 1.0, 1.0]) {
        assert!((actual - expected).abs() < 1e-6, "{actual} != {expected}");
    }
    assert!(doc.selection().is_none());
    assert_eq!(doc.layers().len(), 2);
    assert_eq!(doc.active(), 1);
    assert!(doc.layers()[0].mask().is_none());
    assert_eq!(doc.render().get_pixel(0, 0)[3], 0.0);
    assert_eq!(doc.render().get_pixel(1, 0)[3], 0.5);
    let previous: Document = Document::decode(&first_bytes)?;
    assert!(previous.selection().is_none());
    assert_eq!(previous.layers()[1].mask().ok_or("mask was lost")?[0], 1.0);
    assert_eq!(
        fs::read(first).map_err(|e: Error| e.to_string())?,
        first_bytes
    );
    assert_eq!(
        fs::read(dir.path().join("source.darkroom")).map_err(|e: Error| e.to_string())?,
        original
    );
    Ok(())
}

#[test]
fn luma_rejects_invalid_arguments_and_existing_outputs_without_writing() -> Result<(), String> {
    let dir: TempDir = tempdir().map_err(|e: Error| e.to_string())?;
    let source: String = dir
        .path()
        .join("source.fits")
        .to_string_lossy()
        .into_owned();
    let image: Rgba32FImage = Rgba32FImage::from_pixel(5, 1, Rgba([100.0, 200.0, 300.0, 1.0]));
    let original: Vec<u8> = Formats::encode(&image, "fits")?;
    fs::write(&source, &original).map_err(|e: Error| e.to_string())?;
    let valid: [String; 7] = [
        "luma".into(),
        dir.path()
            .join("valid.darkroom")
            .to_string_lossy()
            .into_owned(),
        source.clone(),
        "0.5".into(),
        "1".into(),
        "0.5".into(),
        "select".into(),
    ];
    let mut cases: Vec<Vec<String>> = vec![
        vec![
            "luma".into(),
            dir.path().join("wrong.png").to_string_lossy().into_owned(),
            source.clone(),
            "0".into(),
            "1".into(),
            "0".into(),
            "select".into(),
        ],
        vec![
            "luma".into(),
            dir.path()
                .join("mode.darkroom")
                .to_string_lossy()
                .into_owned(),
            source.clone(),
            "0".into(),
            "1".into(),
            "0".into(),
            "unknown".into(),
        ],
        [valid[..4].to_vec(), vec!["0".into(), "select".into()]].concat(),
        [valid[..6].to_vec(), vec!["select".into(), "extra".into()]].concat(),
        vec![
            "luma".into(),
            dir.path()
                .join("missing-selection.darkroom")
                .to_string_lossy()
                .into_owned(),
            source.clone(),
            "0".into(),
            "1".into(),
            "0".into(),
            "intersect".into(),
        ],
    ];
    for (index, (low, high, transition)) in [
        ("NaN", "1", "0"),
        ("0", "inf", "0"),
        ("-0.1", "1", "0"),
        ("0", "1.1", "0"),
        ("0.8", "0.2", "0"),
        ("0", "1", "1.1"),
    ]
    .iter()
    .enumerate()
    {
        let mut args: Vec<String> = valid.clone().to_vec();
        args[1] = dir
            .path()
            .join(format!("invalid-{index}.darkroom"))
            .to_string_lossy()
            .into_owned();
        args[3] = (*low).into();
        args[4] = (*high).into();
        args[5] = (*transition).into();
        cases.push(args);
    }
    for args in cases {
        assert!(Darkroom::batch(&args).is_err(), "accepted {args:?}");
    }
    assert!(!dir.path().join("valid.darkroom").exists());
    assert!(!dir.path().join("wrong.png").exists());
    assert!(!dir.path().join("missing-selection.darkroom").exists());
    for index in 0..6 {
        assert!(
            !dir.path()
                .join(format!("invalid-{index}.darkroom"))
                .exists()
        );
    }
    let existing: String = dir
        .path()
        .join("existing.darkroom")
        .to_string_lossy()
        .into_owned();
    let sentinel: &[u8] = b"previous user output";
    fs::write(&existing, sentinel).map_err(|e: Error| e.to_string())?;
    let mut args: [String; 7] = valid;
    args[1] = existing.clone();
    let error: String = Darkroom::batch(&args).expect_err("existing output was replaced");
    assert!(error.contains("already exists"), "{error}");
    assert_eq!(
        fs::read(existing).map_err(|e: Error| e.to_string())?,
        sentinel
    );
    assert_eq!(
        fs::read(source).map_err(|e: Error| e.to_string())?,
        original
    );
    let usage: String = Darkroom::batch(&["unknown".into()]).expect_err("unknown command passed");
    for text in [
        "luma OUT.darkroom IN LOW HIGH TRANSITION select|intersect|reveal",
        "0..1",
        "active-layer luminance",
        "soft outer transition",
        "select replaces the selection",
        "intersect multiplies an existing selection",
        "reveal replaces the active mask and clears the selection",
    ] {
        assert!(usage.contains(text), "missing help: {text}");
    }
    Ok(())
}

#[test]
fn stamp_point_brush_exports_real_fits_hdr_and_alpha() -> Result<(), String> {
    let dir: TempDir = tempdir().map_err(|e: Error| e.to_string())?;
    let source: String = dir
        .path()
        .join("source.fits")
        .to_string_lossy()
        .into_owned();
    let output: String = dir
        .path()
        .join("stamped.fits")
        .to_string_lossy()
        .into_owned();
    let mut image: Rgba32FImage = Rgba32FImage::from_pixel(7, 5, Rgba([0.0, 0.0, 0.0, 1.0]));
    for y in 0..3 {
        for x in 0..3 {
            *image.get_pixel_mut(x, y) = Rgba([8.0, 4.0, 2.0, 0.5]);
        }
    }
    for (x, y) in [(5, 3), (6, 3), (4, 2)] {
        *image.get_pixel_mut(x, y) = Rgba([0.1, 0.2, 0.3, 0.75]);
    }
    let original: Vec<u8> = Formats::encode(&image, "fits")?;
    let fixture: Vec<Rgba32FImage> = Formats::decode(&original, "fits")?;
    assert_eq!(fixture[0].get_pixel(1, 1).0, [8.0, 4.0, 2.0, 0.5]);
    assert_eq!(fixture[0].get_pixel(5, 3).0, [0.1, 0.2, 0.3, 0.75]);
    fs::write(&source, &original).map_err(|e: Error| e.to_string())?;
    Darkroom::batch(&[
        "stamp".into(),
        output.clone(),
        source.clone(),
        "1".into(),
        "1".into(),
        "2".into(),
        "0.5".into(),
        "0.5".into(),
        "5".into(),
        "3".into(),
    ])?;
    let frames: Vec<Rgba32FImage> = Formats::decode(
        &fs::read(&output).map_err(|e: Error| e.to_string())?,
        "fits",
    )?;
    assert_eq!(frames.len(), 1);
    let stamped: &Rgba32FImage = &frames[0];
    assert_eq!(stamped.dimensions(), (7, 5));
    let source_pixel: [f32; 4] = [8.0, 4.0, 2.0, 0.5];
    let destination: [f32; 4] = [0.1, 0.2, 0.3, 0.75];
    let full: f32 = 0.5 * 0.5;
    for (x, y) in [(5, 3), (6, 3)] {
        for channel in 0..3 {
            let expected: f32 =
                destination[channel] + (source_pixel[channel] - destination[channel]) * full;
            assert!(
                (stamped.get_pixel(x, y)[channel] - expected).abs() < 1e-6,
                "pixel ({x}, {y}) channel {channel}: {} != {expected}",
                stamped.get_pixel(x, y)[channel]
            );
        }
        assert_eq!(stamped.get_pixel(x, y)[3], destination[3]);
    }
    assert_eq!(stamped.get_pixel(5, 1), image.get_pixel(5, 1));
    let distance: f32 = 2.0_f32.sqrt();
    let t: f32 = distance - 1.0;
    let coverage: f32 = 1.0 - t * t * (3.0 - 2.0 * t);
    let partial: f32 = coverage * full;
    for channel in 0..3 {
        let expected: f32 =
            destination[channel] + (source_pixel[channel] - destination[channel]) * partial;
        assert!(
            (stamped.get_pixel(4, 2)[channel] - expected).abs() < 1e-6,
            "diagonal channel {channel}: {} != {expected}",
            stamped.get_pixel(4, 2)[channel]
        );
    }
    assert_eq!(stamped.get_pixel(4, 2)[3], destination[3]);
    assert_eq!(stamped.get_pixel(1, 1), image.get_pixel(1, 1));
    for y in 0..5 {
        for x in 0..7 {
            assert_eq!(stamped.get_pixel(x, y)[3], image.get_pixel(x, y)[3]);
        }
    }
    assert_eq!(
        fs::read(source).map_err(|e: Error| e.to_string())?,
        original
    );
    Ok(())
}

#[test]
fn stamp_segment_preserves_layers_selection_and_original_hdr_samples() -> Result<(), String> {
    let dir: TempDir = tempdir().map_err(|e: Error| e.to_string())?;
    let active_path: String = workflow_path(&dir, "active.fits");
    let under_path: String = workflow_path(&dir, "under.fits");
    let project: String = workflow_path(&dir, "layered.darkroom");
    let selected_path: String = workflow_path(&dir, "selected.darkroom");
    let output: String = workflow_path(&dir, "stamped.darkroom");
    let mut active: Rgba32FImage = Rgba32FImage::from_fn(13, 9, |x: u32, _: u32| {
        let value: f32 = (x + 1) as f32;
        Rgba([value, value, value, 0.5])
    });
    *active.get_pixel_mut(7, 4) = Rgba([16.0, 8.0, 4.0, 0.5]);
    *active.get_pixel_mut(10, 2) = Rgba([11.0, 11.0, 11.0, 0.0]);
    let under: Rgba32FImage = Rgba32FImage::from_pixel(13, 9, Rgba([32.0, 16.0, 8.0, 1.0]));
    fs::write(&active_path, Formats::encode(&active, "fits")?).map_err(|e: Error| e.to_string())?;
    fs::write(&under_path, Formats::encode(&under, "fits")?).map_err(|e: Error| e.to_string())?;
    Darkroom::batch(&["layers".into(), project.clone(), under_path, active_path])?;
    let project_bytes: Vec<u8> = fs::read(&project).map_err(|e: Error| e.to_string())?;
    Darkroom::batch(&[
        "gradient".into(),
        selected_path.clone(),
        project,
        "linear".into(),
        "0".into(),
        "4".into(),
        "12".into(),
        "4".into(),
        "select".into(),
    ])?;
    let selected_bytes: Vec<u8> = fs::read(&selected_path).map_err(|e: Error| e.to_string())?;
    let selected: Document = Document::decode(&selected_bytes)?;
    let coverage: &[f32] = selected.selection().ok_or("selection was not created")?;
    for x in [7, 8, 9, 10, 11] {
        let value: f32 = coverage[(4 * 13 + x) as usize];
        assert!(value > 0.0 && value < 1.0, "selection at {x}: {value}");
    }
    Darkroom::batch(&[
        "stamp".into(),
        output.clone(),
        selected_path.clone(),
        "7".into(),
        "4".into(),
        "3".into(),
        "1".into(),
        "0.5".into(),
        "8".into(),
        "4".into(),
        "11".into(),
        "4".into(),
    ])?;
    let stamped: Document =
        Document::decode(&fs::read(&output).map_err(|e: Error| e.to_string())?)?;
    assert_eq!(stamped.layers().len(), 2);
    assert_eq!(stamped.active(), 1);
    assert_eq!(stamped.images()[0], &under);
    assert_eq!(stamped.selection(), selected.selection());
    let cases: [(u32, u32, f32); 5] = [
        (8, 4, 1.0),
        (9, 4, 1.0),
        (10, 4, 1.0),
        (11, 4, 1.0),
        (8, 1, 1.0),
    ];
    for (x, y, brush) in cases {
        let destination: &Rgba<f32> = selected.active_image().get_pixel(x, y);
        let source: &Rgba<f32> = selected.active_image().get_pixel(x - 1, y);
        let selected_weight: f32 = coverage[(y * 13 + x) as usize];
        let weight: f32 = 0.5 * source.0[3] * selected_weight * brush;
        for channel in 0..3 {
            let expected: f32 =
                destination.0[channel] * (1.0 - weight) + source.0[channel] * weight;
            assert!(
                (stamped.active_image().get_pixel(x, y)[channel] - expected).abs() < 1e-6,
                "pixel ({x}, {y}) channel {channel}: {} != {expected}",
                stamped.active_image().get_pixel(x, y)[channel]
            );
        }
        assert_eq!(stamped.active_image().get_pixel(x, y)[3], destination.0[3]);
    }
    assert_ne!(
        stamped.active_image().get_pixel(7, 4),
        selected.active_image().get_pixel(7, 4)
    );
    assert_eq!(
        stamped.active_image().get_pixel(8, 0),
        selected.active_image().get_pixel(8, 0)
    );
    assert_eq!(
        stamped.active_image().get_pixel(10, 2),
        selected.active_image().get_pixel(10, 2)
    );
    assert_eq!(
        fs::read(selected_path).map_err(|e: Error| e.to_string())?,
        selected_bytes
    );
    assert_eq!(
        fs::read(workflow_path(&dir, "layered.darkroom")).map_err(|e: Error| e.to_string())?,
        project_bytes
    );
    Ok(())
}

#[test]
fn rgb_align_manual_preserves_layers_selection_hdr_alpha_and_neighbors() -> Result<(), String> {
    let dir: TempDir = tempdir().map_err(|e: Error| e.to_string())?;
    let active_path: String = workflow_path(&dir, "active.fits");
    let under_path: String = workflow_path(&dir, "under.fits");
    let project: String = workflow_path(&dir, "layered.darkroom");
    let selected_path: String = workflow_path(&dir, "selected.darkroom");
    let output: String = workflow_path(&dir, "aligned.darkroom");
    let mut active: Rgba32FImage = Rgba32FImage::from_pixel(9, 7, Rgba([0.25, 0.5, 0.75, 0.5]));
    *active.get_pixel_mut(3, 2) = Rgba([1000.0, 20.0, -0.5, 0.25]);
    *active.get_pixel_mut(6, 5) = Rgba([8.0, 4.0, 2.0, 0.0]);
    let under: Rgba32FImage = Rgba32FImage::from_fn(9, 7, |x: u32, y: u32| {
        Rgba([x as f32 + 32.0, y as f32 + 16.0, 8.0, 1.0])
    });
    fs::write(&active_path, Formats::encode(&active, "fits")?).map_err(|e: Error| e.to_string())?;
    fs::write(&under_path, Formats::encode(&under, "fits")?).map_err(|e: Error| e.to_string())?;
    Darkroom::batch(&["layers".into(), project.clone(), under_path, active_path])?;
    let project_bytes: Vec<u8> = fs::read(&project).map_err(|e: Error| e.to_string())?;
    Darkroom::batch(&[
        "gradient".into(),
        selected_path.clone(),
        project,
        "linear".into(),
        "0".into(),
        "3".into(),
        "8".into(),
        "3".into(),
        "select".into(),
    ])?;
    let selected_bytes: Vec<u8> = fs::read(&selected_path).map_err(|e: Error| e.to_string())?;
    let selected: Document = Document::decode(&selected_bytes)?;
    let report: String = Darkroom::batch(&[
        "rgb-align".into(),
        output.clone(),
        selected_path.clone(),
        "1".into(),
        "0".into(),
        "0".into(),
        "-1".into(),
    ])?;
    assert!(report.contains("RX 1 RY 0 BX 0 BY -1"), "{report}");
    let aligned: Document =
        Document::decode(&fs::read(&output).map_err(|e: Error| e.to_string())?)?;
    assert_eq!(aligned.layers().len(), 2);
    assert_eq!(aligned.active(), 1);
    assert_eq!(aligned.images()[0], &under);
    let coverage: &[f32] = selected.selection().ok_or("selection was not preserved")?;
    assert_eq!(aligned.selection(), Some(coverage));
    let expected_pixel = |x: u32, y: u32, shifted: [f32; 4]| -> [f32; 4] {
        let before: [f32; 4] = selected.active_image().get_pixel(x, y).0;
        let mask: f32 = coverage[(y * 9 + x) as usize];
        let mut expected: [f32; 4] = before;
        for channel in 0..3 {
            expected[channel] = (f64::from(before[channel])
                + (f64::from(shifted[channel]) - f64::from(before[channel])) * f64::from(mask))
                as f32;
        }
        expected
    };
    for y in 0..7 {
        for x in 0..9 {
            assert_eq!(
                aligned.active_image().get_pixel(x, y)[1],
                selected.active_image().get_pixel(x, y)[1]
            );
            assert_eq!(
                aligned.active_image().get_pixel(x, y)[3],
                selected.active_image().get_pixel(x, y)[3]
            );
        }
    }
    assert_eq!(
        aligned.active_image().get_pixel(4, 2).0,
        expected_pixel(4, 2, [1000.0, 0.5, 0.75, 0.5])
    );
    assert_eq!(
        aligned.active_image().get_pixel(3, 1).0,
        expected_pixel(3, 1, [0.25, 0.5, -0.5, 0.5])
    );
    assert_eq!(
        aligned.active_image().get_pixel(3, 2).0,
        expected_pixel(3, 2, [0.25, 20.0, 0.75, 0.25])
    );
    assert_eq!(
        aligned.active_image().get_pixel(2, 2),
        selected.active_image().get_pixel(2, 2)
    );
    assert_eq!(
        aligned.active_image().get_pixel(4, 1),
        selected.active_image().get_pixel(4, 1)
    );
    assert_eq!(
        fs::read(selected_path).map_err(|e: Error| e.to_string())?,
        selected_bytes
    );
    assert_eq!(
        fs::read(workflow_path(&dir, "layered.darkroom")).map_err(|e: Error| e.to_string())?,
        project_bytes
    );
    Ok(())
}

#[test]
fn rgb_align_auto_rejects_flat_input_without_writing() -> Result<(), String> {
    let dir: TempDir = tempdir().map_err(|e: Error| e.to_string())?;
    let source: String = workflow_path(&dir, "flat.fits");
    let output: String = workflow_path(&dir, "aligned.darkroom");
    let image: Rgba32FImage = Rgba32FImage::from_pixel(64, 64, Rgba([10.0, 20.0, 30.0, 1.0]));
    let original: Vec<u8> = Formats::encode(&image, "fits")?;
    fs::write(&source, &original).map_err(|e: Error| e.to_string())?;
    let error: String = Darkroom::batch(&[
        "rgb-align".into(),
        output.clone(),
        source.clone(),
        "auto".into(),
    ])
    .expect_err("flat input was auto-aligned");
    assert!(!error.starts_with("Darkroom  /"), "{error}");
    assert!(error.contains("flat"), "{error}");
    assert!(!Path::new(&output).exists());
    assert_eq!(
        fs::read(source).map_err(|e: Error| e.to_string())?,
        original
    );
    Ok(())
}

#[test]
fn rgb_align_manual_zero_offsets_are_a_noop() -> Result<(), String> {
    let dir: TempDir = tempdir().map_err(|e: Error| e.to_string())?;
    let source: String = workflow_path(&dir, "source.fits");
    let output: String = workflow_path(&dir, "unchanged.darkroom");
    let image: Rgba32FImage = Rgba32FImage::from_fn(5, 4, |x: u32, y: u32| {
        Rgba([x as f32 + 0.5, y as f32 + 1000.0, -0.25, 0.125])
    });
    let original: Vec<u8> = Formats::encode(&image, "fits")?;
    fs::write(&source, &original).map_err(|e: Error| e.to_string())?;
    let mut args: [String; 7] = rgb_align_command(output.clone(), source.clone());
    args[3] = "0".into();
    args[4] = "0".into();
    args[5] = "0".into();
    args[6] = "0".into();
    let report: String = Darkroom::batch(&args)?;
    assert!(report.contains("RX 0 RY 0 BX 0 BY 0"), "{report}");
    let doc: Document = Document::decode(&fs::read(output).map_err(|e: Error| e.to_string())?)?;
    assert_eq!(doc.active_image(), &image);
    assert_eq!(doc.layers().len(), 1);
    assert!(doc.selection().is_none());
    assert_eq!(
        fs::read(source).map_err(|e: Error| e.to_string())?,
        original
    );
    Ok(())
}

#[test]
fn rgb_align_manual_accepts_inclusive_bounds_and_exports_fits() -> Result<(), String> {
    let dir: TempDir = tempdir().map_err(|e: Error| e.to_string())?;
    let source: String = workflow_path(&dir, "source.fits");
    let output: String = workflow_path(&dir, "aligned.fits");
    let image: Rgba32FImage = Rgba32FImage::from_fn(17, 17, |x: u32, y: u32| {
        Rgba([x as f32 + 1.0, y as f32 + 2.0, (x + y) as f32, 0.75])
    });
    let original: Vec<u8> = Formats::encode(&image, "fits")?;
    fs::write(&source, &original).map_err(|e: Error| e.to_string())?;
    let mut args: [String; 7] = rgb_align_command(output.clone(), source.clone());
    args[3] = "16".into();
    args[4] = "-16".into();
    args[5] = "-16".into();
    args[6] = "16".into();
    let report: String = Darkroom::batch(&args)?;
    assert!(report.contains("RX 16 RY -16 BX -16 BY 16"), "{report}");
    let frames: Vec<Rgba32FImage> =
        Formats::decode(&fs::read(output).map_err(|e: Error| e.to_string())?, "fits")?;
    assert_eq!(frames.len(), 1);
    assert_eq!(frames[0].dimensions(), (17, 17));
    for y in 0..17 {
        for x in 0..17 {
            assert_eq!(frames[0].get_pixel(x, y)[1], image.get_pixel(x, y)[1]);
            assert_eq!(frames[0].get_pixel(x, y)[3], image.get_pixel(x, y)[3]);
        }
    }
    assert_eq!(
        fs::read(source).map_err(|e: Error| e.to_string())?,
        original
    );
    Ok(())
}

#[test]
fn rgb_align_rejects_invalid_arguments_and_existing_outputs_without_clobbering()
-> Result<(), String> {
    let dir: TempDir = tempdir().map_err(|e: Error| e.to_string())?;
    let source: String = workflow_path(&dir, "source.fits");
    let image: Rgba32FImage = Rgba32FImage::from_fn(5, 5, |x: u32, y: u32| {
        Rgba([x as f32 + 1.0, y as f32 + 2.0, (x + y) as f32, 0.75])
    });
    let original: Vec<u8> = Formats::encode(&image, "fits")?;
    fs::write(&source, &original).map_err(|e: Error| e.to_string())?;
    let valid: [String; 7] =
        rgb_align_command(workflow_path(&dir, "valid.darkroom"), source.clone());
    let mut cases: Vec<Vec<String>> = vec![
        valid[..2].to_vec(),
        valid[..3].to_vec(),
        valid[..6].to_vec(),
        [valid.to_vec(), vec!["extra".into()]].concat(),
        vec![
            "rgb-align".into(),
            workflow_path(&dir, "auto-extra.darkroom"),
            source.clone(),
            "auto".into(),
            "0".into(),
        ],
        vec![
            "rgb-align".into(),
            workflow_path(&dir, "wrong-auto.darkroom"),
            source.clone(),
            "AUTO".into(),
        ],
        vec![
            "rgb-alignx".into(),
            workflow_path(&dir, "near-match.darkroom"),
            source.clone(),
            "0".into(),
            "0".into(),
            "0".into(),
            "0".into(),
        ],
    ];
    for (index, value) in ["NaN", "inf", "-inf", "16.1", "-16.1", "invalid"]
        .iter()
        .enumerate()
    {
        for slot in 3..7 {
            let mut args: Vec<String> = valid.to_vec();
            args[1] = workflow_path(&dir, &format!("offset-{index}-{slot}.darkroom"));
            args[slot] = (*value).into();
            cases.push(args);
        }
    }
    for (index, mut args) in cases.into_iter().enumerate() {
        args[1] = workflow_path(&dir, &format!("invalid-{index}.darkroom"));
        assert!(Darkroom::batch(&args).is_err(), "accepted {args:?}");
        assert!(fs::metadata(&args[1]).is_err(), "wrote {args:?}");
    }
    assert!(!dir.path().join("valid.darkroom").exists());
    let unsupported: String = workflow_path(&dir, "unsupported.bogus");
    let mut unsupported_args: [String; 7] = rgb_align_command(unsupported.clone(), source.clone());
    unsupported_args[3] = "0".into();
    unsupported_args[4] = "0".into();
    unsupported_args[5] = "0".into();
    unsupported_args[6] = "0".into();
    assert!(Darkroom::batch(&unsupported_args).is_err());
    assert!(!Path::new(&unsupported).exists());
    let existing: String = workflow_path(&dir, "existing.darkroom");
    let sentinel: &[u8] = b"previous user output";
    fs::write(&existing, sentinel).map_err(|e: Error| e.to_string())?;
    let error: String = Darkroom::batch(&rgb_align_command(existing.clone(), source.clone()))
        .expect_err("existing output was replaced");
    assert!(error.contains("already exists"), "{error}");
    assert_eq!(
        fs::read(existing).map_err(|e: Error| e.to_string())?,
        sentinel
    );
    assert_eq!(
        fs::read(source).map_err(|e: Error| e.to_string())?,
        original
    );
    let usage: String = Darkroom::batch(&["unknown".into()]).expect_err("unknown command passed");
    for text in [
        "euv-darkroom rgb-align OUT IN auto",
        "euv-darkroom rgb-align OUT IN RX RY BX BY",
        "Offsets are finite -16..16 px",
        "red/blue right/down; green is the reference",
        "OUT.darkroom preserves layers and selection",
    ] {
        assert!(usage.contains(text), "missing help: {text}");
    }
    Ok(())
}

fn workflow_path(dir: &TempDir, name: &str) -> String {
    dir.path().join(name).to_string_lossy().into_owned()
}

fn rgb_align_command(output: String, source: String) -> [String; 7] {
    [
        "rgb-align".into(),
        output,
        source,
        "1".into(),
        "0".into(),
        "0".into(),
        "-1".into(),
    ]
}

fn stamp_command(output: String, source: String) -> [String; 10] {
    [
        "stamp".into(),
        output,
        source,
        "1".into(),
        "1".into(),
        "2".into(),
        "0.5".into(),
        "0.5".into(),
        "4".into(),
        "4".into(),
    ]
}

#[test]
fn stamp_rejects_invalid_ranges_arity_and_targets_without_clobbering() -> Result<(), String> {
    let dir: TempDir = tempdir().map_err(|e: Error| e.to_string())?;
    let source: String = workflow_path(&dir, "source.fits");
    let image: Rgba32FImage = Rgba32FImage::from_fn(5, 5, |x: u32, y: u32| {
        if (x, y) == (1, 1) {
            Rgba([8.0, 4.0, 2.0, 0.5])
        } else {
            Rgba([0.1, 0.2, 0.3, 0.75])
        }
    });
    let original: Vec<u8> = Formats::encode(&image, "fits")?;
    fs::write(&source, &original).map_err(|e: Error| e.to_string())?;
    let valid: [String; 10] = stamp_command(workflow_path(&dir, "valid.fits"), source.clone());
    let mut cases: Vec<Vec<String>> = Vec::new();
    let mut missing: Vec<String> = valid.to_vec();
    missing.truncate(8);
    cases.push(missing);
    let mut odd: Vec<String> = valid.to_vec();
    odd.push("4".into());
    cases.push(odd);
    let mut extra: Vec<String> = valid.to_vec();
    extra.push("extra".into());
    cases.push(extra);
    let mut too_many: Vec<String> = valid.to_vec();
    for _ in 0..65_536 {
        too_many.push("4".into());
        too_many.push("4".into());
    }
    cases.push(too_many);
    for (index, value) in ["-1", "+1", "1.0", "0x1", "4294967296", ""]
        .iter()
        .enumerate()
    {
        let mut args: Vec<String> = valid.to_vec();
        args[1] = workflow_path(&dir, &format!("source-coordinate-{index}.fits"));
        args[3] = (*value).into();
        cases.push(args);
    }
    for (index, value) in ["-1", "+1", "1.0", "0x1", "4294967296"].iter().enumerate() {
        let mut args: Vec<String> = valid.to_vec();
        args[1] = workflow_path(&dir, &format!("path-coordinate-{index}.fits"));
        args[8] = (*value).into();
        cases.push(args);
    }
    for (index, value) in ["0", "0.999", "250.001", "NaN", "inf", "-inf"]
        .iter()
        .enumerate()
    {
        let mut args: Vec<String> = valid.to_vec();
        args[1] = workflow_path(&dir, &format!("radius-{index}.fits"));
        args[5] = (*value).into();
        cases.push(args);
    }
    for (index, value) in ["-0.1", "1.1", "NaN", "inf"].iter().enumerate() {
        let mut args: Vec<String> = valid.to_vec();
        args[1] = workflow_path(&dir, &format!("hardness-{index}.fits"));
        args[6] = (*value).into();
        cases.push(args);
    }
    for (index, value) in ["0", "-0.1", "1.1", "NaN", "inf"].iter().enumerate() {
        let mut args: Vec<String> = valid.to_vec();
        args[1] = workflow_path(&dir, &format!("opacity-{index}.fits"));
        args[7] = (*value).into();
        cases.push(args);
    }
    for (index, mut args) in cases.into_iter().enumerate() {
        args[1] = workflow_path(&dir, &format!("invalid-{index}.fits"));
        assert!(Darkroom::batch(&args).is_err(), "accepted {args:?}");
        assert!(fs::metadata(&args[1]).is_err(), "wrote {args:?}");
    }
    for extension in ["bogus", ""] {
        let output: String = if extension.is_empty() {
            workflow_path(&dir, "unsupported")
        } else {
            workflow_path(&dir, &format!("unsupported.{extension}"))
        };
        let args: [String; 10] = stamp_command(output.clone(), source.clone());
        assert!(
            Darkroom::batch(&args).is_err(),
            "accepted target {extension:?}"
        );
        assert!(fs::metadata(output).is_err());
    }
    assert!(fs::metadata(workflow_path(&dir, "valid.fits")).is_err());
    let existing: String = workflow_path(&dir, "existing.fits");
    let sentinel: &[u8] = b"previous user output";
    fs::write(&existing, sentinel).map_err(|e: Error| e.to_string())?;
    let error: String = Darkroom::batch(&stamp_command(existing.clone(), source.clone()))
        .expect_err("existing output was replaced");
    assert!(error.contains("already exists"), "{error}");
    assert_eq!(
        fs::read(existing).map_err(|e: Error| e.to_string())?,
        sentinel
    );
    assert_eq!(
        fs::read(source).map_err(|e: Error| e.to_string())?,
        original
    );
    let usage: String = Darkroom::batch(&["unknown".into()]).expect_err("unknown command passed");
    for text in [
        "euv-darkroom stamp OUT IN SX SY RADIUS HARDNESS OPACITY X0 Y0 [X1 Y1 ...]",
        "OUT.darkroom preserves layers",
        "unsigned decimal raw-image pixel coordinates",
        "RADIUS 1..250, HARDNESS 0..1, OPACITY >0..1",
        "1..65536 vertex pairs",
        "Existing outputs are never overwritten",
    ] {
        assert!(usage.contains(text), "missing help: {text}");
    }
    Ok(())
}

#[test]
fn stamp_rejects_transparent_out_of_bounds_and_unchanged_noops() -> Result<(), String> {
    let dir: TempDir = tempdir().map_err(|e: Error| e.to_string())?;
    let source: String = workflow_path(&dir, "source.fits");
    let image: Rgba32FImage = Rgba32FImage::from_fn(5, 5, |x: u32, y: u32| {
        if (x, y) == (1, 1) {
            Rgba([8.0, 4.0, 2.0, 0.5])
        } else {
            Rgba([0.1, 0.2, 0.3, 0.75])
        }
    });
    fs::write(&source, Formats::encode(&image, "fits")?).map_err(|e: Error| e.to_string())?;
    let transparent_source: String = workflow_path(&dir, "transparent-source.fits");
    let mut transparent: Rgba32FImage = image.clone();
    for y in 0..4 {
        for x in 0..4 {
            let mut pixel: Rgba<f32> = *transparent.get_pixel(x, y);
            pixel.0[3] = 0.0;
            *transparent.get_pixel_mut(x, y) = pixel;
        }
    }
    fs::write(&transparent_source, Formats::encode(&transparent, "fits")?)
        .map_err(|e: Error| e.to_string())?;
    let transparent_destination: String = workflow_path(&dir, "transparent-destination.fits");
    let mut transparent: Rgba32FImage = Rgba32FImage::from_pixel(5, 5, Rgba([0.1, 0.2, 0.3, 0.0]));
    *transparent.get_pixel_mut(1, 1) = Rgba([8.0, 4.0, 2.0, 0.5]);
    fs::write(
        &transparent_destination,
        Formats::encode(&transparent, "fits")?,
    )
    .map_err(|e: Error| e.to_string())?;
    let unchanged: String = workflow_path(&dir, "unchanged.fits");
    fs::write(
        &unchanged,
        Formats::encode(
            &Rgba32FImage::from_pixel(5, 5, Rgba([0.1, 0.2, 0.3, 0.75])),
            "fits",
        )?,
    )
    .map_err(|e: Error| e.to_string())?;
    let noops: [(String, String, String, String); 5] = [
        (
            workflow_path(&dir, "noop-source.fits"),
            transparent_source,
            "1".into(),
            "1".into(),
        ),
        (
            workflow_path(&dir, "noop-source-bounds.fits"),
            source.clone(),
            "99".into(),
            "1".into(),
        ),
        (
            workflow_path(&dir, "noop-path-bounds.fits"),
            source.clone(),
            "1".into(),
            "1".into(),
        ),
        (
            workflow_path(&dir, "noop-rgb.fits"),
            unchanged,
            "1".into(),
            "1".into(),
        ),
        (
            workflow_path(&dir, "noop-destination.fits"),
            transparent_destination,
            "1".into(),
            "1".into(),
        ),
    ];
    for (index, (output, input, sx, sy)) in noops.into_iter().enumerate() {
        let mut args: [String; 10] = stamp_command(output.clone(), input);
        args[3] = sx;
        args[4] = sy;
        if index == 2 {
            args[8] = "99".into();
            args[9] = "99".into();
        }
        assert!(Darkroom::batch(&args).is_err(), "accepted no-op {args:?}");
        assert!(fs::metadata(&output).is_err(), "wrote no-op {args:?}");
    }
    Ok(())
}

#[test]
fn calibrating_stacking_and_exporting_preserves_sources() -> Result<(), String> {
    let dir: TempDir = tempdir().map_err(|e: Error| e.to_string())?;
    let path = |name: &str| dir.path().join(name).to_string_lossy().into_owned();
    let mut frames: Vec<String> = Vec::new();
    for i in 0..4 {
        let image: Rgba32FImage = Rgba32FImage::from_fn(128, 96, move |x: u32, y: u32| {
            let b: f32 = if (x as i32 - 57 - i).pow(2) + (y as i32 - 42).pow(2) < 361 {
                0.64
            } else {
                0.02
            };
            Rgba([b, b * 0.8, b * 0.6, 1.0])
        });
        let name: String = path(&format!("light{i}.fits"));
        fs::write(&name, Formats::encode(&image, "fits")?).map_err(|e: Error| e.to_string())?;
        frames.push(name);
    }
    let project: String = path("session.darkroom");
    let png: String = path("result.png");
    let report: String = Darkroom::batch(
        &[
            vec![
                "stack".into(),
                project.clone(),
                "planet".into(),
                "mean".into(),
                "1.0".into(),
            ],
            frames.clone(),
        ]
        .concat(),
    )?;
    assert!(report.contains("4/4"));
    Darkroom::batch(&[
        "wavelets".into(),
        png.clone(),
        project,
        "0.4,0.3,0.2,0,0,0".into(),
        "0.001".into(),
    ])?;
    let image: DynamicImage = open(&png).map_err(|e: ImageError| e.to_string())?;
    assert_eq!(image.color(), ColorType::Rgba16);
    assert_eq!(image.width(), 128);
    assert!(image.to_rgba16().get_pixel(64, 48)[0] > 35000);
    let original: Vec<u8> = fs::read(&frames[0]).map_err(|e: Error| e.to_string())?;
    assert!(Darkroom::batch(&["convert".into(), frames[0].clone(), frames[0].clone()]).is_err());
    assert_eq!(
        fs::read(&frames[0]).map_err(|e: Error| e.to_string())?,
        original
    );
    Ok(())
}
#[test]
fn levels_recovers_contrast_from_unscaled_ccd_data() -> Result<(), String> {
    let dir: TempDir = tempdir().map_err(|e: Error| e.to_string())?;
    let source: String = dir
        .path()
        .join("camera.fits")
        .to_string_lossy()
        .into_owned();
    let output: String = dir.path().join("view.png").to_string_lossy().into_owned();
    let data: Rgba32FImage = Rgba32FImage::from_fn(128, 64, |x: u32, _: u32| {
        let adu: f32 = 500.0 + x as f32;
        Rgba([adu, adu, adu, 1.0])
    });
    let bytes: Vec<u8> = Formats::encode(&data, "fits")?;
    fs::write(&source, &bytes).map_err(|e: Error| e.to_string())?;
    Darkroom::batch(&["levels".into(), output.clone(), source.clone()])?;
    let levels: ImageBuffer<Rgba<u16>, Vec<u16>> = open(&output)
        .map_err(|e: ImageError| e.to_string())?
        .to_rgba16();
    assert_eq!(levels.get_pixel(0, 5)[0], 0);
    assert_eq!(levels.get_pixel(127, 5)[0], 65535);
    assert_eq!(fs::read(source).map_err(|e: Error| e.to_string())?, bytes);
    Ok(())
}

#[test]
fn batch_dispatch_matches_only_the_exact_first_argument() -> Result<(), String> {
    let dir: TempDir = tempdir().map_err(|e: Error| e.to_string())?;
    let source: String = dir
        .path()
        .join("levels.fits")
        .to_string_lossy()
        .into_owned();
    let output: String = dir.path().join("stack.fits").to_string_lossy().into_owned();
    let input: Rgba32FImage = Rgba32FImage::from_pixel(3, 2, Rgba([8.0, 0.5, 0.25, 1.0]));
    let bytes: Vec<u8> = Formats::encode(&input, "fits")?;
    fs::write(&source, &bytes).map_err(|e: Error| e.to_string())?;
    for op in [
        "conver",
        "Convert",
        "convert-extra",
        "xconvert",
        "levels1",
        "stacked",
    ] {
        let rejected: Result<String, String> =
            Darkroom::batch(&[op.into(), output.clone(), source.clone()]);
        assert!(rejected.is_err(), "accepted unknown command: {op}");
        assert!(!dir.path().join("stack.fits").exists());
    }
    let report: String = Darkroom::batch(&["convert".into(), output.clone(), source.clone()])?;
    assert_eq!(report.split_whitespace().next(), Some("convert"));
    let saved: Vec<u8> = fs::read(output).map_err(|e: Error| e.to_string())?;
    assert_eq!(Formats::decode(&saved, "fits")?, vec![input]);
    assert_eq!(fs::read(source).map_err(|e: Error| e.to_string())?, bytes);
    Ok(())
}

#[test]
fn stack_csv_protects_untrusted_names_and_never_fabricates_offset_measurements()
-> Result<(), String> {
    let dir: TempDir = tempdir().map_err(|e: Error| e.to_string())?;
    let source: PathBuf = dir.path().join("月面.darkroom");
    let output: PathBuf = dir.path().join("月面.CSV");
    let mut layers: Vec<Layer> = Vec::new();
    for (name, v, shift) in [
        ("hidden", 1.0, 0),
        (" \u{feff}=SUM(1,2)", 0.25, 0),
        ("失焦", 0.0, 0),
        ("月,\"面\"\n1", 1.0, 4),
        ("\t+1", 0.5, 0),
        ("＠序列", 0.125, 0),
    ] {
        let image: Rgba32FImage = Rgba32FImage::from_fn(64, 64, |x: u32, y: u32| {
            let value: f32 = if (x as i32 - 30 - shift).pow(2) + (y as i32 - 31).pow(2) < 100 {
                v
            } else {
                0.0
            };
            Rgba([value, value, value, 1.0])
        });
        layers.push(Layer::new(
            name.into(),
            name != "hidden",
            1.0,
            Blend::Normal,
            image,
        )?);
    }
    let original: Vec<u8> = Document::from_layers(layers)?.encode()?;
    fs::write(&source, &original).map_err(|e: Error| e.to_string())?;
    Darkroom::batch(&[
        "stack".into(),
        output.to_string_lossy().into_owned(),
        "planet".into(),
        "sigma".into(),
        "0.5".into(),
        source.to_string_lossy().into_owned(),
    ])?;
    let text: String = fs::read_to_string(output).map_err(|e: Error| e.to_string())?;
    let entries: Vec<&str> = text.split_terminator("\r\n").skip(1).collect();
    assert_eq!(entries.len(), 5);
    assert_eq!(
        entries[0],
        "2,\"' \u{feff}=SUM(1,2)\",below_cut,25.000000,1,,,,planet,sigma,full,auto,0.5"
    );
    assert_eq!(
        entries[1],
        "3,\"失焦\",blank,,0,,,,planet,sigma,full,auto,0.5"
    );
    assert_eq!(
        entries[2],
        "4,\"月,\"\"面\"\"\n1\",used,100.000000,0,4.000000,0.000000,0.000000,planet,sigma,full,auto,0.5"
    );
    assert!(entries[3].starts_with("5,\"'\t+1\",used,50.000000,"));
    assert!(entries[4].starts_with("6,\"'＠序列\",below_cut,12.500000,"));
    assert_eq!(
        fs::read(source).map_err(|e: Error| e.to_string())?,
        original
    );
    Ok(())
}

#[test]
fn batch_refuses_a_separate_existing_output_without_changing_either_file() -> Result<(), String> {
    let dir: TempDir = tempdir().map_err(|e: Error| e.to_string())?;
    let source: String = dir
        .path()
        .join("original.fits")
        .to_string_lossy()
        .into_owned();
    let output: String = dir
        .path()
        .join("finished.png")
        .to_string_lossy()
        .into_owned();
    let input: Rgba32FImage = Rgba32FImage::from_pixel(3, 2, Rgba([0.2, 0.4, 0.8, 1.0]));
    let bytes: Vec<u8> = Formats::encode(&input, "fits")?;
    let original: &[u8] = b"previous user output";
    fs::write(&source, &bytes).map_err(|e: Error| e.to_string())?;
    fs::write(&output, original).map_err(|e: Error| e.to_string())?;
    let error: String = Darkroom::batch(&["convert".into(), output.clone(), source.clone()])
        .expect_err("existing destination was replaced");
    assert!(error.contains("already exists"), "{error}");
    assert_eq!(
        fs::read(&output).map_err(|e: Error| e.to_string())?,
        original
    );
    assert_eq!(fs::read(&source).map_err(|e: Error| e.to_string())?, bytes);
    assert_eq!(
        fs::read_dir(dir.path())
            .map_err(|e: Error| e.to_string())?
            .count(),
        2
    );
    Ok(())
}
#[test]
fn stack_project_preserves_alpha_instead_of_showing_the_unregistered_source() -> Result<(), String>
{
    let dir: TempDir = tempdir().map_err(|e: Error| e.to_string())?;
    let path = |s: &str| dir.path().join(s).to_string_lossy().into_owned();
    let project: String = path("stack.darkroom");
    let source: String = path("source.fits");
    let next: String = path("next.fits");
    for (file, value) in [
        (&source, [2.0, -0.5, 0.0, 1.0]),
        (&next, [0.0, 1.0, 0.125, 0.25]),
    ] {
        let image: Rgba32FImage = Rgba32FImage::from_pixel(16, 16, Rgba(value));
        fs::write(file, Formats::encode(&image, "fits")?).map_err(|e: Error| e.to_string())?;
    }
    let mut args: [String; 7] = [
        "stack".into(),
        project.clone(),
        "none".into(),
        "mean".into(),
        "1".into(),
        source,
        next,
    ];
    Darkroom::batch(&args)?;
    let doc: Document = Document::decode(&fs::read(&project).map_err(|e: Error| e.to_string())?)?;
    assert_eq!(doc.layers().len(), 3);
    assert_eq!(doc.active(), 2);
    assert_eq!(doc.render().get_pixel(4, 7)[3], 0.625);
    assert_eq!(doc.images().len(), 1);
    assert_eq!(&doc.render(), doc.active_image());
    args[1] = path("direct.fits");
    Darkroom::batch(&args)?;
    let reopened: String = path("reopened.fits");
    Darkroom::batch(&["convert".into(), reopened.clone(), project])?;
    assert_eq!(
        fs::read(&args[1]).map_err(|e: Error| e.to_string())?,
        fs::read(reopened).map_err(|e: Error| e.to_string())?
    );
    Ok(())
}
#[test]
fn trim_command_preserves_hdr_and_never_publishes_an_empty_crop() -> Result<(), String> {
    let dir: TempDir = tempdir().map_err(|e: Error| e.to_string())?;
    let path = |s: &str| dir.path().join(s).to_string_lossy().into_owned();
    let input: String = path("untrimmed.darkroom");
    let output: String = path("cropped.darkroom");
    let image: Rgba32FImage = Rgba32FImage::from_fn(8, 6, |x: u32, y: u32| {
        let valid: bool = (2..7).contains(&x) && (1..5).contains(&y) || y == 3;
        Rgba([x as f32, y as f32, -0.5, if valid { 1.0 } else { 0.75 }])
    });
    let data: Vec<u8> = Document::new(image)?.encode()?;
    fs::write(&input, &data).map_err(|e: Error| e.to_string())?;
    let cmd: [String; 3] = ["trim".into(), output.clone(), input.clone()];
    Darkroom::batch(&cmd)?;
    let cropped: Vec<u8> = fs::read(&output).map_err(|e: Error| e.to_string())?;
    let doc: Document = Document::decode(&cropped)?;
    assert_eq!(doc.active_image().dimensions(), (5, 4));
    assert_eq!(doc.active_image().get_pixel(0, 0).0, [2.0, 1.0, -0.5, 1.0]);
    assert_eq!(doc.active_image().get_pixel(4, 3).0, [6.0, 4.0, -0.5, 1.0]);
    assert!(Darkroom::batch(&cmd).is_err());
    assert_eq!(fs::read(output).map_err(|e: Error| e.to_string())?, cropped);
    assert_eq!(fs::read(input).map_err(|e: Error| e.to_string())?, data);
    let empty: String = path("empty.darkroom");
    fs::write(&empty, Document::new(Rgba32FImage::new(8, 6))?.encode()?)
        .map_err(|e: Error| e.to_string())?;
    assert!(Darkroom::batch(&["trim".into(), path("missing.png"), empty]).is_err());
    assert!(!dir.path().join("missing.png").exists());
    Ok(())
}
fn canvas_center_pixel(ui: &UiAutomator<'_>) -> Result<[u8; 4], String> {
    let selector: UiSelector = UiSelector::ByA11yLabel("影像画布".into());
    let (x, y, width, height): (f32, f32, f32, f32) = (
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
    let pixel_x: u32 = (x + width * 0.5)
        .floor()
        .clamp(0.0, (frame_width.saturating_sub(1)) as f32) as u32;
    let pixel_y: u32 = (y + height * 0.5)
        .floor()
        .clamp(0.0, (frame_height.saturating_sub(1)) as f32) as u32;
    let offset: usize = ((pixel_y * frame_width + pixel_x) * 4) as usize;
    let mut pixel: [u8; 4] = [0; 4];
    pixel.copy_from_slice(&frame[offset..offset + 4]);
    Ok(pixel)
}

#[test]
fn headless_open_loads_one_project_and_one_image_and_rejects_missing_or_extra_files()
-> Result<(), String> {
    let dir: TempDir = tempdir().map_err(|e: Error| e.to_string())?;
    let project: String = dir
        .path()
        .join("astro.darkroom")
        .to_string_lossy()
        .into_owned();
    let image_path: String = dir
        .path()
        .join("single.fits")
        .to_string_lossy()
        .into_owned();
    let mut args: Vec<String> = vec![
        "--headless".into(),
        "--software".into(),
        "--open".into(),
        project.clone(),
    ];
    assert!(Darkroom::launch(args.clone()).is_err());
    let raw: Rgba32FImage = Rgba32FImage::from_pixel(12, 12, Rgba([1234.0, 1300.0, 4000.0, 1.0]));
    let data: Vec<u8> = Document::new(raw)?.encode()?;
    fs::write(&project, &data).map_err(|e: Error| e.to_string())?;
    Darkroom::launch(args.clone())?;
    assert_eq!(fs::read(&project).map_err(|e: Error| e.to_string())?, data);
    let image: Rgba32FImage = Rgba32FImage::from_pixel(37, 19, Rgba([0.25, 0.5, 0.75, 1.0]));
    let image_data: Vec<u8> = Formats::encode(&image, "fits")?;
    fs::write(&image_path, &image_data).map_err(|e: Error| e.to_string())?;
    args[3] = image_path.clone();
    Darkroom::launch(args.clone())?;
    assert_eq!(
        fs::read(&image_path).map_err(|e: Error| e.to_string())?,
        image_data
    );
    args.push(project.clone());
    assert!(Darkroom::launch(args).is_err());
    assert!(Darkroom::launch(vec!["--open".into()]).is_err());
    let mut studio: Studio =
        Darkroom::session_with_document(1380, 888, true, Document::new(image)?)?;
    let mut ui: UiAutomator<'_> = UiAutomator::new(studio.get_mut_app());
    ui.step_frames(3)
        .map_err(|e: AutomationError| e.to_string())?;
    assert!(ui.exists(&UiSelector::ByTextContains("37 × 19".into())));
    assert_eq!(canvas_center_pixel(&ui)?, [137, 188, 225, 255]);
    Ok(())
}

#[test]
fn psd_convert_preserves_layers_curves_masks_and_clipping() -> Result<(), String> {
    let dir: TempDir = tempdir().map_err(|e: Error| e.to_string())?;
    let source: String = dir
        .path()
        .join("source.darkroom")
        .to_string_lossy()
        .into_owned();
    let psd: String = dir.path().join("export.psd").to_string_lossy().into_owned();
    let reopened: String = dir
        .path()
        .join("reopened.darkroom")
        .to_string_lossy()
        .into_owned();
    let bottom: Rgba32FImage =
        Rgba32FImage::from_raw(2, 1, vec![0.1, 0.2, 0.3, 1.0, 0.4, 0.5, 0.6, 0.5])
            .ok_or("bottom fixture")?;
    let top: Rgba32FImage =
        Rgba32FImage::from_raw(2, 1, vec![0.2, 0.4, 0.6, 0.5, 0.1, 0.2, 0.3, 0.25])
            .ok_or("top fixture")?;
    let mut doc: Document = Document::from_layers(vec![
        Layer::new("背景".into(), true, 0.8, Blend::Normal, bottom)?,
        Layer::new("星空 · HDR".into(), false, 0.35, Blend::Screen, top)?,
    ])?;
    doc.edit(Edit::Curves([[0.25; 5]; 4]))?;
    doc.edit(Edit::Coverage(vec![0.5, 0.25], false))?;
    doc.edit(Edit::RevealSelection)?;
    doc.edit(Edit::ToggleClipping)?;
    let source_bytes: Vec<u8> = doc.encode()?;
    fs::write(&source, &source_bytes).map_err(|e: Error| e.to_string())?;
    Darkroom::batch(&["convert".into(), psd.clone(), source.clone()])?;
    let exported: Vec<PsdLayer> =
        Formats::decode_psd(&fs::read(&psd).map_err(|e: Error| e.to_string())?)?;
    assert_eq!(exported.len(), 2);
    assert_eq!(exported[0].get_name_ref(), "背景");
    assert_eq!(exported[0].get_opacity(), 0.8);
    assert_eq!(exported[0].get_blend(), PsdBlend::Normal);
    assert_eq!(exported[0].get_image().as_raw()[0], 0.1);
    assert_eq!(exported[1].get_name_ref(), "星空 · HDR");
    assert!(!exported[1].get_visible());
    assert_eq!(exported[1].get_opacity(), 89.0 / 255.0);
    assert_eq!(exported[1].get_blend(), PsdBlend::Screen);
    assert_eq!(
        exported[1].get_image().as_raw(),
        &[0.25, 0.25, 0.25, 0.5, 0.25, 0.25, 0.25, 0.25]
    );
    let exported_mask: &[f32] = exported[1].mask().ok_or("exported mask")?;
    assert_eq!(exported_mask, &[0.5, 0.25]);
    assert!(exported[1].get_mask_enabled());
    assert!(exported[1].get_clipped());
    Darkroom::batch(&["convert".into(), reopened.clone(), psd.clone()])?;
    let imported: Document =
        Document::decode(&fs::read(&reopened).map_err(|e: Error| e.to_string())?)?;
    assert_eq!(imported.layers().len(), 2);
    assert_eq!(imported.active(), 1);
    assert_eq!(imported.layers()[0].get_name_ref(), "背景");
    assert_eq!(imported.layers()[0].get_opacity(), 0.8);
    assert_eq!(imported.layers()[0].get_blend(), Blend::Normal);
    assert_eq!(imported.layers()[1].get_name_ref(), "星空 · HDR");
    assert!(!imported.layers()[1].get_visible());
    assert_eq!(imported.layers()[1].get_opacity(), 89.0 / 255.0);
    assert_eq!(imported.layers()[1].get_blend(), Blend::Screen);
    assert_eq!(
        imported.layers()[1].curves(),
        [[0.0, 0.25, 0.5, 0.75, 1.0]; 4]
    );
    let imported_mask: &[f32] = imported.layers()[1].mask().ok_or("imported mask")?;
    assert_eq!(imported_mask, &[0.5, 0.25]);
    assert!(imported.layers()[1].get_mask_enabled());
    assert!(imported.layers()[1].get_clipped());
    assert_eq!(imported.active_image(), exported[1].get_image());
    assert_eq!(
        fs::read(&source).map_err(|e: Error| e.to_string())?,
        source_bytes
    );
    assert!(Darkroom::batch(&["convert".into(), psd.clone(), source.clone()]).is_err());
    assert_eq!(
        fs::read(&source).map_err(|e: Error| e.to_string())?,
        source_bytes
    );
    Ok(())
}

#[test]
fn psb_convert_preserves_masks_clipping_and_layer_pixels() -> Result<(), String> {
    let dir: TempDir = tempdir().map_err(|e: Error| e.to_string())?;
    let source: String = dir
        .path()
        .join("source.darkroom")
        .to_string_lossy()
        .into_owned();
    let psb: String = dir.path().join("export.psb").to_string_lossy().into_owned();
    let reopened: String = dir
        .path()
        .join("reopened.darkroom")
        .to_string_lossy()
        .into_owned();
    let bottom: Rgba32FImage = Rgba32FImage::from_pixel(3, 2, Rgba([0.1, 0.2, 0.3, 1.0]));
    let top: Rgba32FImage = Rgba32FImage::from_pixel(3, 2, Rgba([1.5, -0.5, 2.0, 0.75]));
    let mut doc: Document = Document::from_layers(vec![
        Layer::new("base".into(), true, 1.0, Blend::Normal, bottom)?,
        Layer::new("clipped HDR".into(), true, 0.6, Blend::Screen, top)?,
    ])?;
    doc.edit(Edit::Coverage(
        vec![1.0, 0.5, 0.25, 0.0, 0.75, 0.125],
        false,
    ))?;
    doc.edit(Edit::RevealSelection)?;
    doc.edit(Edit::ToggleClipping)?;
    let source_bytes: Vec<u8> = doc.encode()?;
    fs::write(&source, &source_bytes).map_err(|e: Error| e.to_string())?;
    Darkroom::batch(&["convert".into(), psb.clone(), source.clone()])?;
    let psb_bytes: Vec<u8> = fs::read(&psb).map_err(|e: Error| e.to_string())?;
    assert_eq!(&psb_bytes[4..6], &2_u16.to_be_bytes());
    let exported: Vec<PsdLayer> = Formats::decode_psd(&psb_bytes)?;
    assert_eq!(exported.len(), 2);
    assert!(exported[1].get_clipped());
    assert_eq!(
        exported[1].mask(),
        Some([1.0, 0.5, 0.25, 0.0, 0.75, 0.125].as_slice())
    );
    assert_eq!(exported[1].get_image().as_raw()[0], 1.5);
    assert_eq!(exported[1].get_image().as_raw()[1], -0.5);
    assert_eq!(exported[1].get_image().as_raw()[2], 2.0);
    Darkroom::batch(&["convert".into(), reopened.clone(), psb.clone()])?;
    let imported: Document =
        Document::decode(&fs::read(&reopened).map_err(|e: Error| e.to_string())?)?;
    assert!(imported.layers()[1].get_clipped());
    assert_eq!(imported.layers()[1].mask(), exported[1].mask());
    assert_eq!(imported.active_image(), exported[1].get_image());
    assert_eq!(
        fs::read(&source).map_err(|e: Error| e.to_string())?,
        source_bytes
    );
    Ok(())
}

#[test]
fn animate_preserves_frame_order_and_applies_visibility_and_mask() -> Result<(), String> {
    let dir: TempDir = tempdir().map_err(|e: Error| e.to_string())?;
    let src: String = dir
        .path()
        .join("frames.darkroom")
        .to_string_lossy()
        .into_owned();
    let out: String = dir.path().join("clip.gif").to_string_lossy().into_owned();
    let solid = |color: [f32; 4]| Rgba32FImage::from_pixel(3, 2, Rgba(color));
    let doc: Document = Document::from_layers(vec![
        Layer::new(
            "red".into(),
            true,
            1.0,
            Blend::Normal,
            solid([1.0, 0.0, 0.0, 1.0]),
        )?,
        Layer::new(
            "green".into(),
            false,
            1.0,
            Blend::Normal,
            solid([0.0, 1.0, 0.0, 1.0]),
        )?,
        Layer::new(
            "blue".into(),
            true,
            0.5,
            Blend::Normal,
            solid([0.0, 0.0, 1.0, 1.0]),
        )?
        .with_mask(vec![1.0, 1.0, 0.5, 1.0, 1.0, 0.0], true)?,
    ])?;
    let original: Vec<u8> = doc.encode()?;
    fs::write(&src, &original).map_err(|e: Error| e.to_string())?;
    let run = |interval: &str| {
        Darkroom::batch(&["animate".into(), out.clone(), src.clone(), interval.into()])
    };
    for bad in ["0", "19", "21", "999999"] {
        assert!(run(bad).is_err());
        assert!(!Path::new(&out).exists());
    }
    run("120")?;
    let bytes: Vec<u8> = fs::read(&out).map_err(|e: Error| e.to_string())?;
    let frames: Vec<Rgba32FImage> = Formats::decode(&bytes, "gif")?;
    assert_eq!(frames.len(), 2);
    assert_eq!(frames[0].dimensions(), (3, 2));
    assert!(frames[0].get_pixel(2, 1)[0] > 0.99);
    assert!((frames[1].get_pixel(0, 0)[2] - 0.5).abs() < 0.01);
    assert!((frames[1].get_pixel(2, 0)[2] - 0.25).abs() < 0.01);
    assert_eq!(frames[1].get_pixel(2, 1).0, [0.0, 0.0, 0.0, 1.0]);
    assert_eq!(
        bytes
            .windows(8)
            .filter(|w: &&[u8]| w[..3] == [0x21, 0xf9, 4] && w[4..6] == [12, 0])
            .count(),
        2
    );
    assert!(run("120").is_err());
    assert_eq!(fs::read(&src).map_err(|e: Error| e.to_string())?, original);
    Ok(())
}

#[test]
fn grade_bounds_reject_negative_vignetting_instead_of_ignoring_it() -> Result<(), String> {
    let dir: TempDir = tempdir().map_err(|e: Error| e.to_string())?;
    let out: String = dir.path().join("bad.png").to_string_lossy().into_owned();
    let input: String = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("assets/nocturne.jpg")
        .to_string_lossy()
        .into_owned();
    assert!(
        Darkroom::batch(&["develop".into(), out.clone(), input, "vignette=-0.5".into()]).is_err()
    );
    assert!(!Path::new(&out).exists());
    Ok(())
}

#[test]
fn hot_pixel_develop_respects_fractional_selection_and_rejects_invalid_strength()
-> Result<(), String> {
    let dir: TempDir = tempdir().map_err(|e: Error| e.to_string())?;
    let path = |name: &str| dir.path().join(name).to_string_lossy().into_owned();
    let input: String = path("source.darkroom");
    let output: String = path("repair.darkroom");
    let mut image: Rgba32FImage = Rgba32FImage::from_pixel(13, 5, Rgba([0.125, 0.25, 0.125, 1.0]));
    for x in [2, 6, 10] {
        image.put_pixel(x, 2, Rgba([0.125, 0.25, 2.125, 0.75]));
    }
    let mut doc: Document = Document::new(image)?;
    doc.edit(Edit::GradientSelection(
        (10, 2),
        (2, 2),
        GradientShape::Linear,
        SelectionOp::Replace,
    ))?;
    let weights: &[f32] = doc.selection().ok_or("missing gradient")?;
    assert_eq!([weights[28], weights[32], weights[36]], [0.0, 0.5, 1.0]);
    let original: Vec<u8> = doc.encode()?;
    fs::write(&input, &original).map_err(|e: Error| e.to_string())?;
    let run = |amount: &str| {
        Darkroom::batch(&[
            "develop".into(),
            output.clone(),
            input.clone(),
            format!("hot_pixel={amount}"),
        ])
    };
    for invalid in ["-0.01", "1.01", "NaN", "inf"] {
        assert!(run(invalid).is_err());
        assert!(!Path::new(&output).exists());
    }
    run("0.5")?;
    let saved: Document = Document::decode(&fs::read(&output).map_err(|e: Error| e.to_string())?)?;
    assert_eq!(saved.selection(), doc.selection());
    for (x, blue) in [(2, 2.125), (6, 1.625), (10, 1.125)] {
        assert_eq!(
            saved.active_image().get_pixel(x, 2).0,
            [0.125, 0.25, blue, 0.75]
        );
    }
    assert_eq!(fs::read(input).map_err(|e: Error| e.to_string())?, original);
    Ok(())
}

#[test]
fn chroma_channel_respects_soft_edits_and_preserves_unselected_hdr_pixels() -> Result<(), String> {
    let dir: TempDir = tempdir().map_err(|e: Error| e.to_string())?;
    let src: String = dir
        .path()
        .join("scene.darkroom")
        .to_string_lossy()
        .into_owned();
    let out: String = dir
        .path()
        .join("soft.darkroom")
        .to_string_lossy()
        .into_owned();
    let mut frame: Rgba32FImage = Rgba32FImage::from_pixel(9, 5, Rgba([0.20, 0.20, 0.20, 1.0]));
    frame.put_pixel(0, 1, Rgba([1.75, 0.4, 0.5, 0.3]));
    frame.put_pixel(5, 2, Rgba([0.23, 0.19, 0.21, 0.75]));
    let mut doc: Document = Document::new(frame.clone())?;
    doc.edit(Edit::Rect(4, 0, 5, 5))?;
    fs::write(&src, doc.encode()?).map_err(|e: Error| e.to_string())?;
    let grade = |value: &str| {
        Darkroom::batch(&[
            "develop".into(),
            out.clone(),
            src.clone(),
            format!("chroma_noise={value}"),
        ])
    };
    for value in ["-0.1", "1.1", "NaN"] {
        assert!(grade(value).is_err());
        assert!(!Path::new(&out).exists());
    }
    grade("1")?;
    let next: Document = Document::decode(&fs::read(&out).map_err(|e: Error| e.to_string())?)?;
    assert_eq!(doc.selection(), next.selection());
    let sample: [f32; 4] = next.active_image().get_pixel(5, 2).0;
    assert!((sample[0] - sample[1]).abs() < 0.03999, "{sample:?}");
    assert_eq!(sample[3], 0.75);
    for y in 0..5 {
        for x in 0..4 {
            assert_eq!(next.active_image().get_pixel(x, y), frame.get_pixel(x, y));
        }
    }
    Ok(())
}

#[test]
fn trail_keeps_a_single_moving_star_while_robust_max_rejects_it() -> Result<(), String> {
    let dir: TempDir = tempdir().map_err(|e: Error| e.to_string())?;
    let path = |name: &str| dir.path().join(name).to_string_lossy().into_owned();
    let mut sources: Vec<String> = Vec::new();
    for x in 2..6 {
        let file: String = path(&format!("star-{x}.fits"));
        let mut image: Rgba32FImage =
            Rgba32FImage::from_pixel(12, 8, Rgba([0.25, 0.125, 0.0, 1.0]));
        image.put_pixel(x, 1, Rgba([2.0, 1.0, 0.75, 1.0]));
        image.put_pixel(8, 5, Rgba([8.0, 1.0, 0.75, 0.0]));
        fs::write(&file, Formats::encode(&image, "fits")?).map_err(|e: Error| e.to_string())?;
        sources.push(file);
    }
    for (method, expected) in [("max", 0.25), ("trail", 2.0)] {
        let out: String = path(&format!("{method}.darkroom"));
        let mut args: Vec<String> = vec![
            "stack".into(),
            out.clone(),
            "none".into(),
            method.into(),
            "1".into(),
        ];
        args.extend(sources.clone());
        Darkroom::batch(&args)?;
        let doc: Document = Document::decode(&fs::read(&out).map_err(|e: Error| e.to_string())?)?;
        for x in 2..6 {
            assert_eq!(doc.active_image().get_pixel(x, 1)[0], expected);
            assert_eq!(doc.active_image().get_pixel(1, x)[0], 0.25);
        }
        assert_eq!(doc.active_image().get_pixel(8, 5).0, [0.0; 4]);
    }
    Ok(())
}
