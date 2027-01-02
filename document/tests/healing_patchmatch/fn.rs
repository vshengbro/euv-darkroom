use super::*;

#[test]
fn poisson_heal_brush_eliminates_gradient_seam_on_sloped_background() {
    let img: Rgba32FImage = Rgba32FImage::from_fn(64, 64, |x: u32, y: u32| {
        if x < 28 {
            let tex: f32 = if (x + y).is_multiple_of(2) {
                0.04
            } else {
                -0.04
            };
            Rgba([0.25 + tex, 0.25 + tex, 0.25 + tex, 1.0])
        } else {
            let r: f32 = 0.15 + 0.65 * ((x - 28) as f32 / 36.0);
            let g: f32 = 0.20 + 0.40 * (y as f32 / 64.0);
            let dx: f32 = x as f32 - 46.0;
            let dy: f32 = y as f32 - 32.0;
            if dx * dx + dy * dy <= 16.0 {
                Rgba([1.0, 0.0, 0.0, 1.0])
            } else {
                Rgba([r, g, 0.30, 1.0])
            }
        }
    });
    let mut doc: Document = Document::new(img).unwrap();
    doc.edit(Edit::HealBrush(
        (14, 32),
        vec![(46, 32)],
        10.0,
        0.9,
        1.0,
        false,
    ))
    .unwrap();
    let healed: &Rgba32FImage = doc.active_image();
    let center: [f32; 4] = healed.get_pixel(46, 32).0;
    let expected_center_r: f32 = 0.15 + 0.65 * (18.0 / 36.0);
    let expected_center_g: f32 = 0.20 + 0.40 * (32.0 / 64.0);
    assert!(
        (center[0] - expected_center_r).abs() < 0.09,
        "center r={} expected={expected_center_r}",
        center[0]
    );
    assert!(
        (center[1] - expected_center_g).abs() < 0.09,
        "center g={} expected={expected_center_g}",
        center[1]
    );
    let left_in: f32 = healed.get_pixel(38, 32).0[0];
    let right_in: f32 = healed.get_pixel(54, 32).0[0];
    assert!(
        right_in - left_in > 0.20,
        "poisson gradient slope lost: left={left_in} right={right_in}"
    );
    let tex_delta: f32 = (healed.get_pixel(46, 32).0[0] - healed.get_pixel(47, 32).0[0]).abs();
    assert!(tex_delta > 0.03, "source texture lost: delta={tex_delta}");
}

#[test]
fn spot_heal_multi_ring_matches_correct_side_of_high_contrast_edge() {
    let img: Rgba32FImage = Rgba32FImage::from_fn(48, 48, |x: u32, y: u32| {
        let dx: f32 = x as f32 - 19.0;
        let dy: f32 = y as f32 - 24.0;
        if dx * dx + dy * dy <= 4.0 {
            Rgba([0.0, 1.0, 0.0, 1.0])
        } else if x < 24 {
            Rgba([0.12, 0.15, 0.18, 1.0])
        } else {
            Rgba([0.92, 0.90, 0.85, 1.0])
        }
    });
    let mut doc: Document = Document::new(img).unwrap();
    doc.edit(Edit::SpotHeal((19, 24), 3.0, 0.7)).unwrap();
    let px: [f32; 4] = doc.active_image().get_pixel(19, 24).0;
    assert!(px[0] < 0.25 && px[1] < 0.25 && px[2] < 0.25, "px={px:?}");
}

#[test]
fn content_aware_fill_patchmatch_reconstructs_textured_hole_and_handles_errors() {
    let truth: Rgba32FImage = Rgba32FImage::from_fn(64, 64, |x: u32, y: u32| {
        let stripe: f32 = if (x / 4).is_multiple_of(2) { 0.7 } else { 0.2 };
        let g: f32 = 0.25 + 0.35 * (y as f32 / 64.0);
        Rgba([stripe, g, 0.35, 1.0])
    });
    let mut damaged: Rgba32FImage = truth.clone();
    for y in 24..40 {
        for x in 24..40 {
            damaged.put_pixel(x, y, Rgba([1.0, 0.0, 1.0, 1.0]));
        }
    }
    let mut doc: Document = Document::new(damaged.clone()).unwrap();
    assert!(doc.edit(Edit::ContentAwareFill).is_err());
    doc.edit(Edit::Rect(0, 0, 64, 64)).unwrap();
    assert!(doc.edit(Edit::ContentAwareFill).is_err());
    doc.edit(Edit::Rect(24, 24, 16, 16)).unwrap();
    doc.edit(Edit::SetLockPixels(true)).unwrap();
    assert!(doc.edit(Edit::ContentAwareFill).is_err());
    doc.edit(Edit::SetLockPixels(false)).unwrap();
    doc.edit(Edit::ContentAwareFill).unwrap();
    let filled: Rgba32FImage = doc.active_image().clone();
    for y in 0..64 {
        for x in 0..64 {
            if !(24..40).contains(&x) || !(24..40).contains(&y) {
                assert_eq!(filled.get_pixel(x, y).0, damaged.get_pixel(x, y).0);
            }
        }
    }
    let mut mae: f64 = 0.0;
    let mut count: f64 = 0.0;
    for y in 24..40 {
        for x in 24..40 {
            let p: [f32; 4] = filled.get_pixel(x, y).0;
            let t: [f32; 4] = truth.get_pixel(x, y).0;
            for c in 0..3 {
                assert!(p[c].is_finite());
                mae += f64::from((p[c] - t[c]).abs());
            }
            count += 3.0;
        }
    }
    let mean_err: f64 = mae / count;
    assert!(mean_err < 0.14, "patchmatch fill mean_err={mean_err}");
    assert!(doc.undo());
    assert_eq!(doc.active_image().as_raw(), damaged.as_raw());
    assert!(doc.redo());
    assert_eq!(doc.active_image().as_raw(), filled.as_raw());
}

#[test]
fn content_aware_fill_poisson_eliminates_bright_ring_boundary_seam() {
    let img: Rgba32FImage = Rgba32FImage::from_fn(80, 80, |x: u32, y: u32| {
        let in_hole: bool = (30..50).contains(&x) && (30..50).contains(&y);
        let in_ring: bool = !in_hole && (27..53).contains(&x) && (27..53).contains(&y);
        let v: f32 = if in_ring { 0.85 } else { 0.15 };
        Rgba([v, v, v, 1.0])
    });
    let mut doc: Document = Document::new(img).unwrap();
    doc.edit(Edit::Rect(30, 30, 20, 20)).unwrap();
    doc.edit(Edit::ContentAwareFill).unwrap();
    let filled: &Rgba32FImage = doc.active_image();
    for (ox, oy, ix, iy) in [
        (29, 40, 30, 40),
        (50, 40, 49, 40),
        (40, 29, 40, 30),
        (40, 50, 40, 49),
    ] {
        let outside: f32 = filled.get_pixel(ox, oy).0[0];
        let inside: f32 = filled.get_pixel(ix, iy).0[0];
        assert!(
            (outside - inside).abs() < 0.08,
            "seam cliff between ({ox},{oy})={outside} and ({ix},{iy})={inside}"
        );
    }
}
