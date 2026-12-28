use super::*;

#[test]
fn clone_stamp_oblique_hard_rim_does_not_drop_exact_lattice_points() -> Result<(), String> {
    let mut image: Rgba32FImage = Rgba32FImage::from_pixel(130, 130, Rgba([0.0, 0.0, 0.0, 1.0]));
    for y in 0..130 {
        for x in 0..130 {
            image.get_pixel_mut(x, y)[0] = x as f32;
        }
    }
    let mut doc: Document = Document::new(image)?;
    doc.edit(Edit::CloneStamp(
        (12, 0),
        vec![(0, 0), (90, 120)],
        5.0,
        1.0,
        1.0,
    ))?;
    for t in 1..=29 {
        let x: u32 = 3 * t + 4;
        let y: u32 = 4 * t - 3;
        assert_eq!(
            doc.active_image().get_pixel(x, y)[0],
            (x + 12) as f32,
            "rim at {x},{y}"
        );
        assert_eq!(doc.active_image().get_pixel(x + 1, y)[0], (x + 1) as f32);
    }
    Ok(())
}

#[test]
fn clone_stamp_skips_hidden_destinations_even_when_the_source_is_opaque() -> Result<(), String> {
    let mut image: Rgba32FImage = Rgba32FImage::from_pixel(7, 1, Rgba([-0.0, -5.0, 9.0, 0.0]));
    *image.get_pixel_mut(0, 0) = Rgba([9.5, 2.0, -0.5, 1.0]);
    *image.get_pixel_mut(1, 0) = Rgba([8.0, 3.0, -0.25, 1.0]);
    *image.get_pixel_mut(6, 0) = Rgba([0.0, 0.0, 0.0, 0.25]);
    let mut doc: Document = Document::new(image)?;
    let initial: Vec<u8> = doc.encode()?;
    assert!(
        doc.edit(Edit::CloneStamp((0, 0), vec![(3, 0)], 1.0, 1.0, 1.0))
            .is_err()
    );
    assert_eq!(initial, doc.encode()?);
    assert!(!doc.undo());
    doc.edit(Edit::CloneStamp((0, 0), vec![(5, 0)], 1.0, 1.0, 1.0))?;
    assert_eq!(
        doc.active_image().get_pixel(5, 0).0.map(f32::to_bits),
        [-0.0_f32, -5.0, 9.0, 0.0].map(f32::to_bits)
    );
    assert_eq!(
        doc.active_image().get_pixel(6, 0).0,
        [8.0, 3.0, -0.25, 0.25]
    );
    assert!(doc.undo());
    assert_eq!(initial, doc.encode()?);
    Ok(())
}

#[test]
fn clone_stamp_reads_original_raw_source_and_preserves_fractional_alpha() -> Result<(), String> {
    let image: Rgba32FImage = Rgba32FImage::from_raw(
        5,
        1,
        vec![
            1.0, 0.0, 0.0, 0.5, 0.0, 1.0, 0.0, 0.25, 0.0, 0.0, 1.0, 1.0, 0.2, 0.4, 0.6, 0.75, 0.7,
            0.8, 0.9, 0.5,
        ],
    )
    .unwrap();
    let mut doc: Document = Document::new(image)?;
    doc.edit(Edit::CloneStamp((0, 0), vec![(1, 0)], 2.0, 1.0, 1.0))?;
    assert_eq!(doc.active_image().get_pixel(0, 0).0, [1.0, 0.0, 0.0, 0.5]);
    assert_eq!(doc.active_image().get_pixel(1, 0).0, [0.5, 0.5, 0.0, 0.25]);
    assert_eq!(doc.active_image().get_pixel(2, 0).0, [0.0, 0.25, 0.75, 1.0]);
    assert_eq!(doc.active_image().get_pixel(3, 0).0, [0.0, 0.0, 1.0, 0.75]);
    assert_eq!(doc.active_image().get_pixel(4, 0).0, [0.7, 0.8, 0.9, 0.5]);
    Ok(())
}

#[test]
fn clone_stamp_uses_continuous_polyline_distance_and_maximum_coverage() -> Result<(), String> {
    let image: Rgba32FImage = Rgba32FImage::from_fn(9, 9, |x: u32, y: u32| {
        if x < 4 && y < 4 {
            Rgba([1.0, 0.0, 0.0, 1.0])
        } else {
            Rgba([0.0, 0.0, 0.0, 0.5])
        }
    });
    let mut doc: Document = Document::new(image)?;
    doc.edit(Edit::CloneStamp(
        (0, 0),
        vec![(4, 4), (6, 6), (4, 6), (6, 4)],
        2.0,
        0.0,
        1.0,
    ))?;
    assert_eq!(doc.active_image().get_pixel(5, 5).0, [1.0, 0.0, 0.0, 0.5]);
    let off_axis: f32 = {
        let t: f64 = (2.0 - 2.0_f64.sqrt() / 2.0) / 2.0;
        (t * t * (3.0 - 2.0 * t)) as f32
    };
    assert_eq!(
        doc.active_image().get_pixel(5, 4).0,
        [off_axis, 0.0, 0.0, 0.5]
    );
    assert_eq!(
        doc.active_image().get_pixel(4, 5).0,
        [off_axis, 0.0, 0.0, 0.5]
    );
    assert_eq!(doc.active_image().get_pixel(5, 7).0, [0.5, 0.0, 0.0, 0.5]);
    assert_eq!(doc.active_image().get_pixel(7, 4).0, [0.5, 0.0, 0.0, 0.5]);
    let diagonal: f32 = {
        let t: f64 = (2.0 - 2.0_f64.sqrt()) / 2.0;
        (t * t * (3.0 - 2.0 * t)) as f32
    };
    assert_eq!(
        doc.active_image().get_pixel(7, 7).0,
        [diagonal, 0.0, 0.0, 0.5]
    );
    assert_eq!(doc.active_image().get_pixel(7, 3).0, [0.0, 0.0, 0.0, 0.5]);
    Ok(())
}

#[test]
fn clone_stamp_uses_selection_and_raw_hdr_without_mutating_mask_or_curves() -> Result<(), String> {
    let image: Rgba32FImage = Rgba32FImage::from_fn(6, 3, |x: u32, _: u32| {
        Rgba(match x {
            0 => [4.0, -2.0, 8.0, 0.5],
            1 => [-3.0, 5.0, -7.0, 0.75],
            2 => [9.0, 9.0, 9.0, 0.0],
            3 => [1.0, 2.0, 3.0, 0.25],
            4 => [1.0, 2.0, 3.0, 0.5],
            _ => [1.0, 2.0, 3.0, 1.0],
        })
    });
    let mut doc: Document = Document::new(image)?;
    let mut mask: Vec<f32> = vec![1.0; 18];
    mask[6] = 0.0;
    mask[7] = 0.25;
    doc.edit(Edit::Coverage(mask, false))?;
    doc.edit(Edit::RevealSelection)?;
    let mut selection: Vec<f32> = vec![0.0; 18];
    selection[9] = 0.5;
    selection[10] = 0.25;
    doc.edit(Edit::Coverage(selection, false))?;
    let curves: [[f32; 5]; 4] = [
        [0.0, 0.2, 0.7, 0.9, 1.0],
        [0.0, 0.8, 0.6, 0.4, 1.0],
        [0.0, 0.1, 0.3, 0.5, 1.0],
        [0.0, 0.4, 0.2, 0.6, 1.0],
    ];
    doc.edit(Edit::Curves(curves))?;
    doc.edit(Edit::Opacity(0.25))?;
    doc.edit(Edit::Blend(Blend::Multiply))?;
    let before: Vec<u8> = doc.encode()?;
    doc.edit(Edit::CloneStamp((0, 1), vec![(3, 1)], 2.0, 1.0, 0.5))?;
    assert_eq!(
        doc.active_image().get_pixel(3, 1).0,
        [1.375, 1.5, 3.625, 0.25]
    );
    assert_eq!(
        doc.active_image().get_pixel(4, 1).0,
        [0.625, 2.28125, 2.0625, 0.5]
    );
    assert_eq!(doc.active_image().get_pixel(5, 1).0, [1.0, 2.0, 3.0, 1.0]);
    assert_eq!(
        doc.layers()[0].mask(),
        Some(
            &[
                1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 0.0, 0.25, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0,
                1.0, 1.0
            ][..]
        )
    );
    assert_eq!(
        doc.selection(),
        Some(
            &[
                0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.5, 0.25, 0.0, 0.0, 0.0, 0.0, 0.0,
                0.0, 0.0
            ][..]
        )
    );
    assert_eq!(doc.layers()[0].curves(), curves);
    assert_eq!(doc.layers()[0].get_opacity(), 0.25);
    assert_eq!(doc.layers()[0].get_blend(), Blend::Multiply);
    let after: Vec<u8> = doc.encode()?;
    assert!(doc.undo());
    assert_eq!(doc.encode()?, before);
    assert!(doc.redo());
    assert_eq!(doc.encode()?, after);
    let decoded: Document = Document::decode(&after)?;
    assert_eq!(decoded.active_image(), doc.active_image());
    assert_eq!(decoded.selection(), doc.selection());
    assert_eq!(decoded.layers()[0].mask(), doc.layers()[0].mask());
    assert_eq!(decoded.layers()[0].curves(), curves);
    Ok(())
}

#[test]
fn clone_stamp_invalid_and_no_op_edits_preserve_state_and_redo() -> Result<(), String> {
    let image: Rgba32FImage = Rgba32FImage::from_fn(4, 4, |x: u32, y: u32| {
        if x == 0 && y == 0 {
            Rgba([1.0, 0.0, 0.0, 1.0])
        } else {
            Rgba([0.0, 0.0, 0.0, 0.5])
        }
    });
    let mut doc: Document = Document::new(image)?;
    doc.edit(Edit::CloneStamp((0, 0), vec![(2, 2)], 1.0, 1.0, 1.0))?;
    assert!(doc.undo());
    let before: Vec<u8> = doc.encode()?;
    let pointer: *const f32 = doc.active_image().as_raw().as_ptr();
    let invalid: Vec<Edit> = vec![
        Edit::CloneStamp((4, 0), vec![(2, 2)], 1.0, 1.0, 1.0),
        Edit::CloneStamp((0, 0), Vec::new(), 1.0, 1.0, 1.0),
        Edit::CloneStamp((0, 0), vec![(2, 2); 65_537], 1.0, 1.0, 1.0),
        Edit::CloneStamp((0, 0), vec![(2, 2), (4, 2)], 1.0, 1.0, 1.0),
        Edit::CloneStamp((0, 0), vec![(0, 0)], 1.0, 1.0, 1.0),
        Edit::CloneStamp((0, 0), vec![(2, 2)], 0.5, 1.0, 1.0),
        Edit::CloneStamp((0, 0), vec![(2, 2)], 250.5, 1.0, 1.0),
        Edit::CloneStamp((0, 0), vec![(2, 2)], f32::NAN, 1.0, 1.0),
        Edit::CloneStamp((0, 0), vec![(2, 2)], f32::INFINITY, 1.0, 1.0),
        Edit::CloneStamp((0, 0), vec![(2, 2)], 1.0, -0.1, 1.0),
        Edit::CloneStamp((0, 0), vec![(2, 2)], 1.0, 1.1, 1.0),
        Edit::CloneStamp((0, 0), vec![(2, 2)], 1.0, f32::NAN, 1.0),
        Edit::CloneStamp((0, 0), vec![(2, 2)], 1.0, 1.0, 0.0),
        Edit::CloneStamp((0, 0), vec![(2, 2)], 1.0, 1.0, -0.1),
        Edit::CloneStamp((0, 0), vec![(2, 2)], 1.0, 1.0, 1.1),
        Edit::CloneStamp((0, 0), vec![(2, 2)], 1.0, 1.0, f32::NAN),
        Edit::CloneStamp((0, 0), vec![(2, 2)], 1.0, 1.0, f32::INFINITY),
    ];
    for edit in invalid {
        assert!(doc.edit(edit).is_err());
        assert_eq!(doc.encode()?, before);
        assert_eq!(doc.active_image().as_raw().as_ptr(), pointer);
        assert!(doc.redo());
        assert!(doc.undo());
    }
    for opacity in [0.0, -0.0] {
        let error: String = doc
            .edit(Edit::CloneStamp((0, 0), vec![(2, 2)], 1.0, 1.0, opacity))
            .unwrap_err();
        assert!(error.contains("opacity"));
        assert_eq!(doc.encode()?, before);
        assert!(doc.redo());
        assert!(doc.undo());
    }
    let mut same: Document =
        Document::new(Rgba32FImage::from_pixel(4, 4, Rgba([0.2, 0.3, 0.4, 0.5])))?;
    same.edit(Edit::Opacity(0.5))?;
    assert!(same.undo());
    let same_before: Vec<u8> = same.encode()?;
    assert!(
        same.edit(Edit::CloneStamp((0, 0), vec![(2, 2)], 2.0, 0.5, 1.0))
            .is_err()
    );
    assert_eq!(same.encode()?, same_before);
    assert!(same.redo());
    let mut transparent: Document =
        Document::new(Rgba32FImage::from_pixel(4, 4, Rgba([1.0, 0.0, 0.0, 0.0])))?;
    let transparent_before: Vec<u8> = transparent.encode()?;
    assert!(
        transparent
            .edit(Edit::CloneStamp((0, 0), vec![(2, 2)], 2.0, 1.0, 1.0))
            .is_err()
    );
    assert_eq!(transparent.encode()?, transparent_before);
    assert!(!transparent.undo());
    Ok(())
}

#[test]
fn clone_stamp_max_radius_includes_the_exact_rim_and_clips_at_canvas_edges() -> Result<(), String> {
    let image: Rgba32FImage = Rgba32FImage::from_fn(501, 1, |x: u32, _: u32| {
        if x <= 250 {
            Rgba([1.0, 0.25, -2.0, 1.0])
        } else {
            Rgba([0.0, 0.0, 0.0, 0.5])
        }
    });
    let mut doc: Document = Document::new(image)?;
    doc.edit(Edit::CloneStamp((0, 0), vec![(250, 0)], 250.0, 1.0, 1.0))?;
    assert_eq!(
        doc.active_image().get_pixel(250, 0).0,
        [1.0, 0.25, -2.0, 1.0]
    );
    assert_eq!(
        doc.active_image().get_pixel(500, 0).0,
        [1.0, 0.25, -2.0, 0.5]
    );
    assert_eq!(doc.active_image().get_pixel(0, 0).0, [1.0, 0.25, -2.0, 1.0]);
    Ok(())
}

#[test]
fn clone_stamp_long_thin_diagonal_uses_local_scanlines() -> Result<(), String> {
    let image: Rgba32FImage = Rgba32FImage::from_fn(1025, 1025, |x: u32, y: u32| {
        if y == x + 100 {
            Rgba([2.0, -1.0, 0.5, 1.0])
        } else {
            Rgba([0.0, 0.0, 0.0, 0.5])
        }
    });
    let mut doc: Document = Document::new(image)?;
    doc.edit(Edit::CloneStamp(
        (0, 100),
        vec![(100, 0), (1024, 924)],
        2.0,
        1.0,
        1.0,
    ))?;
    assert_eq!(
        doc.active_image().get_pixel(562, 462).0,
        [2.0, -1.0, 0.5, 0.5]
    );
    assert_eq!(
        doc.active_image().get_pixel(1024, 924).0,
        [2.0, -1.0, 0.5, 0.5]
    );
    assert_eq!(doc.active_image().get_pixel(0, 0).0, [0.0, 0.0, 0.0, 0.5]);
    Ok(())
}

#[test]
fn clone_stamp_pathological_vertical_span_is_rejected_without_mutation() -> Result<(), String> {
    let image: Rgba32FImage = Rgba32FImage::from_fn(1, 20_001, |_: u32, y: u32| {
        if y == 0 {
            Rgba([1.0, 0.0, 0.0, 1.0])
        } else {
            Rgba([0.0; 4])
        }
    });
    let mut doc: Document = Document::new(image)?;
    let path: Vec<(u32, u32)> = (0..2100)
        .map(|index: usize| (0, if index.is_multiple_of(2) { 1 } else { 20_000 }))
        .collect();
    let before: Vec<u8> = doc.encode()?;
    let pointer: *const f32 = doc.active_image().as_raw().as_ptr();
    let error: String = doc
        .edit(Edit::CloneStamp((0, 0), path, 250.0, 1.0, 1.0))
        .unwrap_err();
    assert!(error.contains("work limit"));
    assert_eq!(doc.encode()?, before);
    assert_eq!(doc.active_image().as_raw().as_ptr(), pointer);
    assert!(!doc.undo());
    Ok(())
}

#[test]
fn clone_stamp_matches_an_independent_full_canvas_reference() -> Result<(), String> {
    let image: Rgba32FImage = Rgba32FImage::from_fn(19, 17, |x: u32, y: u32| {
        let value: f32 = ((x * 37 + y * 53) % 29) as f32 - 14.0;
        let alpha: f32 = [0.0, 0.25, 0.5, 1.0][((x + y * 3) % 4) as usize];
        Rgba([value, -value * 0.5, value * 2.0, alpha])
    });
    let selection: Vec<f32> = (0..323)
        .map(|index: usize| [0.0, 0.25, 0.5, 1.0][index % 4])
        .collect();
    let path: Vec<(u32, u32)> = vec![(8, 8), (15, 9), (10, 14), (8, 8), (18, 3), (8, 8), (8, 8)];
    let source: (u32, u32) = (1, 1);
    let radius: f32 = 3.25;
    let hardness: f32 = 0.35;
    let opacity: f32 = 0.6;
    let expected: Rgba32FImage =
        reference_clone(&image, source, &path, radius, hardness, opacity, &selection);
    let mut doc: Document = Document::new(image)?;
    doc.edit(Edit::Coverage(selection, false))?;
    doc.edit(Edit::CloneStamp(source, path, radius, hardness, opacity))?;
    for y in 0..17 {
        for x in 0..19 {
            assert_eq!(
                doc.active_image().get_pixel(x, y).0,
                expected.get_pixel(x, y).0,
                "pixel {x},{y}"
            );
        }
    }
    Ok(())
}

fn reference_clone(
    image: &Rgba32FImage,
    source: (u32, u32),
    path: &[(u32, u32)],
    radius: f32,
    hardness: f32,
    opacity: f32,
    selection: &[f32],
) -> Rgba32FImage {
    let mut output: Rgba32FImage = image.clone();
    let dims: (u32, u32) = image.dimensions();
    let radius_f64: f64 = f64::from(radius);
    let inner: f64 = radius_f64 * f64::from(hardness);
    for y in 0..dims.1 {
        for x in 0..dims.0 {
            let mut distance: f64 = f64::INFINITY;
            for pair in path.windows(2) {
                distance = distance.min(reference_segment_distance(x, y, pair[0], pair[1]));
            }
            if path.len() == 1 {
                distance = (f64::from(x) - f64::from(path[0].0))
                    .hypot(f64::from(y) - f64::from(path[0].1));
            }
            let coverage: f64 = if distance <= inner {
                1.0
            } else if distance >= radius_f64 {
                0.0
            } else {
                let t: f64 = (radius_f64 - distance) / (radius_f64 - inner);
                t * t * (3.0 - 2.0 * t)
            };
            let sx: i64 = i64::from(source.0) + i64::from(x) - i64::from(path[0].0);
            let sy: i64 = i64::from(source.1) + i64::from(y) - i64::from(path[0].1);
            if sx < 0 || sy < 0 || sx >= i64::from(dims.0) || sy >= i64::from(dims.1) {
                continue;
            }
            let source_pixel: Rgba<f32> = *image.get_pixel(sx as u32, sy as u32);
            if source_pixel[3] <= 0.0 || image.get_pixel(x, y)[3] <= 0.0 {
                continue;
            }
            let index: usize = y as usize * dims.0 as usize + x as usize;
            let weight: f64 = f64::from(opacity)
                * f64::from(source_pixel[3])
                * f64::from(selection[index])
                * coverage;
            for channel in 0..3 {
                let destination: f64 = f64::from(image.get_pixel(x, y)[channel]);
                let sample: f64 = f64::from(source_pixel[channel]);
                output.get_pixel_mut(x, y)[channel] =
                    (destination * (1.0 - weight) + sample * weight) as f32;
            }
        }
    }
    output
}

fn reference_segment_distance(x: u32, y: u32, start: (u32, u32), end: (u32, u32)) -> f64 {
    let ax: f64 = f64::from(start.0);
    let ay: f64 = f64::from(start.1);
    let vx: f64 = f64::from(end.0) - ax;
    let vy: f64 = f64::from(end.1) - ay;
    let length_squared: f64 = vx * vx + vy * vy;
    let t: f64 = if length_squared == 0.0 {
        0.0
    } else {
        (((f64::from(x) - ax) * vx + (f64::from(y) - ay) * vy) / length_squared).clamp(0.0, 1.0)
    };
    (f64::from(x) - (ax + t * vx)).hypot(f64::from(y) - (ay + t * vy))
}
