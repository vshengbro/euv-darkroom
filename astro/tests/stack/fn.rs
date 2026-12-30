use super::*;

#[test]
fn stack_analysis_preserves_global_measurements_and_decisions_for_every_mode() -> Result<(), String>
{
    let disk = |level: f32, shift: i32| {
        Rgba32FImage::from_fn(67, 61, |x: u32, y: u32| {
            let inside: bool = (x as i32 - 28 - shift).pow(2) + (y as i32 - 29).pow(2) < 100;
            let c: f32 = if inside { level } else { 0.0 };
            Rgba([c, c, c, 1.0])
        })
    };
    let reference: Rgba32FImage = disk(0.5, 0);
    let blank: Rgba32FImage = disk(0.0, 0);
    let bright: Rgba32FImage = disk(2.0, 4);
    let frames: [&Rgba32FImage; 4] = [&reference, &blank, &bright, &bright];
    for mode in [
        Registration::None,
        Registration::Planet,
        Registration::Stars,
        Registration::Surface,
    ] {
        let mut options: StackOptions = StackOptions::default();
        options
            .set_registration(mode)
            .set_local(true)
            .set_keep(0.25)
            .set_combine(Combine::Sigma);
        let report: StackResult<()> = Astro::analyze_stack(&frames, &options)?;
        let rendered: StackResult = Astro::stack(&frames, &options)?;
        let skipped: FrameDecision = if mode == Registration::None {
            FrameDecision::BelowCut
        } else {
            FrameDecision::Blank
        };
        assert_eq!(
            report.get_decisions(),
            &[
                FrameDecision::BelowCut,
                skipped,
                FrameDecision::Used,
                FrameDecision::BelowCut
            ]
        );
        assert_eq!(report.get_quality(), &[0.25, 0.0, 1.0, 1.0]);
        assert_eq!((report.get_used(), report.get_rejected()), (1, 3));
        assert_eq!(report.get_decisions(), rendered.get_decisions());
        assert_eq!(report.get_offsets(), rendered.get_offsets());
        assert_eq!(report.get_quality(), rendered.get_quality());
        if mode == Registration::Planet {
            for offset in &report.get_offsets()[2..] {
                assert!((offset.get_dx() - 4.0).abs() < 1.0e-4);
                assert!(offset.get_dy().abs() < 1.0e-4);
            }
        }
    }
    Ok(())
}

#[test]
fn stack_analysis_rejects_invalid_sources_and_settings_before_export() {
    let a: Rgba32FImage = Rgba32FImage::from_pixel(8, 9, Rgba([0.8, 0.3, 0.1, 1.0]));
    let b: Rgba32FImage = Rgba32FImage::new(9, 8);
    let mut invalid: Rgba32FImage = a.clone();
    invalid.get_pixel_mut(7, 8).0[0] = f32::NAN;
    let mut options: StackOptions = StackOptions::default();
    let reject = |frames: &[&Rgba32FImage], config: &StackOptions, message: &str| {
        assert_eq!(Astro::analyze_stack(frames, config).unwrap_err(), message);
        assert_eq!(Astro::stack(frames, config).unwrap_err(), message);
    };
    reject(&[], &options, "at least one frame is required");
    reject(&[&a, &b], &options, "all frame dimensions must match");
    reject(&[&a, &invalid], &options, "frame pixels must be finite");
    options.set_registration(Registration::Planet);
    reject(&[&a, &a], &options, "reference frame is blank");
    options.set_grid_size(0);
    reject(&[&a, &a], &options, "grid_size must be in 1..=16");
    options.set_keep(f32::NAN);
    reject(
        &[&a, &a],
        &options,
        "keep must be a finite fraction in 0..=1",
    );
}

#[test]
fn periodic_detail_outranks_faint_edges_regardless_of_phase_or_orientation() -> Result<(), String> {
    let mut options: StackOptions = StackOptions::default();
    options.set_keep(0.5);
    for (width, height) in [(383, 341), (341, 383), (514, 639), (639, 514)] {
        let period: u32 = if width > 500 { 5 } else { 3 };
        let faint: Rgba32FImage = Rgba32FImage::from_fn(width, height, |x: u32, y: u32| {
            let v: f32 = if (x + y).is_multiple_of(2) { 0.03 } else { 0.0 };
            Rgba([v, v, v, 1.0])
        });
        for phase in 0..period {
            let clear: Rgba32FImage = Rgba32FImage::from_fn(width, height, |x: u32, y: u32| {
                let position: u32 = if width > height { x } else { y };
                let v: f32 = if position % period == phase { 1.0 } else { 0.0 };
                Rgba([v, v, v, 1.0])
            });
            let stack: StackResult = Astro::stack(&[&faint, &clear], &options)?;
            assert_eq!(
                stack.get_decisions(),
                &[FrameDecision::BelowCut, FrameDecision::Used],
                "{width}x{height}, phase {phase}: {:?}",
                stack.get_quality()
            );
            assert_eq!(stack.get_image().as_raw(), clear.as_raw());
            let ratio: f32 = stack.get_quality()[0];
            let reference: f32 = 0.03 * 2.0_f32.sqrt() / (2.0 / period as f32);
            assert!(
                (ratio / reference - 1.0).abs() < 0.04,
                "{width}x{height} phase {phase}: {ratio} vs {reference}"
            );
        }
    }
    Ok(())
}

#[test]
fn hidden_rgb_cannot_beat_visible_lines_between_fixed_grid_points() -> Result<(), String> {
    let mut options: StackOptions = StackOptions::default();
    options.set_keep(0.5);
    let hidden: Rgba32FImage = Rgba32FImage::from_pixel(360, 348, Rgba([1.0e22, 0.1, 0.3, 0.0]));
    let visible: Rgba32FImage = Rgba32FImage::from_fn(360, 348, |x: u32, _y: u32| {
        let v: f32 = if x % 3 == 2 { 1.0 } else { 0.0 };
        Rgba([v, v, v, 1.0])
    });
    let result: StackResult = Astro::stack(&[&hidden, &visible], &options)?;
    assert_eq!(result.get_quality(), &[0.0, 1.0]);
    assert_eq!(
        result.get_decisions(),
        &[FrameDecision::BelowCut, FrameDecision::Used]
    );
    assert_eq!(result.get_image(), &visible);
    Ok(())
}

#[test]
fn subject_quality_selects_the_sharper_patch_but_preserves_the_entire_frame() -> Result<(), String>
{
    let mut options: StackOptions = StackOptions::default();
    options.set_keep(0.5);
    let landscape: Rgba32FImage = Rgba32FImage::from_fn(37, 19, |x: u32, y: u32| {
        let v: f32 = if x < 30 && (x + y).is_multiple_of(2) {
            0.8
        } else {
            0.1
        };
        Rgba([v, v, v, 1.0])
    });
    let mut subject: Rgba32FImage = Rgba32FImage::from_pixel(37, 19, Rgba([0.24, 0.09, 0.3, 1.0]));
    subject.put_pixel(36, 7, Rgba([0.9, 0.8, 0.7, 1.0]));
    let mut selection: Vec<f32> = vec![0.0; 37 * 19];
    selection[7 * 37 + 35] = 1.0;
    selection[7 * 37 + 36] = 1.0;
    let frames: [&Rgba32FImage; 2] = [&landscape, &subject];
    let full: StackResult = Astro::stack(&frames, &options)?;
    assert_eq!(full.get_image(), &landscape);
    let local: StackResult = Astro::stack_in_selection(&frames, &options, &selection)?;
    assert_eq!(
        local.get_decisions(),
        &[FrameDecision::BelowCut, FrameDecision::Used]
    );
    assert_eq!(local.get_quality(), &[0.0, 1.0]);
    assert_eq!(local.get_image(), &subject);
    assert_eq!(
        local.get_image().get_pixel(7, 3),
        &Rgba([0.24, 0.09, 0.3, 1.0])
    );
    assert_eq!(local.get_offsets(), full.get_offsets());
    Ok(())
}

#[test]
fn subject_weights_do_not_introduce_mask_or_opacity_edges() -> Result<(), String> {
    let mut options: StackOptions = StackOptions::default();
    options.set_keep(0.25);
    for peak in [1.0_f32, 1.0e22, f32::MAX] {
        let plain: Rgba32FImage = Rgba32FImage::from_pixel(6, 3, Rgba([0.0, 0.0, 0.0, 1.0]));
        let mut left: Rgba32FImage = plain.clone();
        let mut right: Rgba32FImage = plain.clone();
        let mut hidden: Rgba32FImage = plain.clone();
        let mut uniform: Rgba32FImage =
            Rgba32FImage::from_pixel(6, 3, Rgba([peak, peak, peak, 1.0]));
        left.put_pixel(0, 0, Rgba([peak, peak, peak, 0.5]));
        right.put_pixel(5, 2, Rgba([peak, peak, peak, 1.0]));
        hidden.put_pixel(5, 2, Rgba([peak, peak, peak, 0.0]));
        hidden.put_pixel(2, 0, Rgba([peak, peak, peak, 1.0]));
        uniform.put_pixel(1, 0, Rgba([peak, peak, peak, 0.25]));
        let mut weights: [f32; 18] = [0.0; 18];
        weights[0] = 1.0;
        weights[1] = 0.25;
        weights[11] = 1.0;
        weights[17] = 1.0;
        let result: StackResult =
            Astro::stack_in_selection(&[&left, &right, &hidden, &uniform], &options, &weights)?;
        assert_eq!(result.get_quality(), &[0.125, 1.0, 0.0, 0.0]);
        assert_eq!(result.get_image(), &right);
    }
    Ok(())
}

#[test]
fn detail_in_a_discarded_registration_frame_cannot_validate_a_flat_subject() -> Result<(), String> {
    let mut options: StackOptions = StackOptions::default();
    options.set_registration(Registration::Planet).set_keep(0.5);
    let mut reference: Rgba32FImage = Rgba32FImage::from_pixel(16, 12, Rgba([0.1, 0.1, 0.1, 1.0]));
    reference.put_pixel(12, 8, Rgba([1.0; 4]));
    let mut blank: Rgba32FImage = Rgba32FImage::from_pixel(16, 12, Rgba([0.0, 0.0, 0.0, 1.0]));
    blank.put_pixel(1, 0, Rgba([1.0e-9, 1.0e-9, 1.0e-9, 1.0]));
    let mut mask: [f32; 192] = [0.0; 192];
    mask[..2].fill(1.0);
    let frames: [&Rgba32FImage; 2] = [&reference, &blank];
    assert_eq!(
        Astro::stack_in_selection(&frames, &options, &mask)
            .err()
            .as_deref(),
        Some("selection has no visible detail")
    );
    options.set_registration(Registration::None);
    let stack: StackResult = Astro::stack_in_selection(&frames, &options, &mask)?;
    assert_eq!(
        stack.get_decisions(),
        &[FrameDecision::BelowCut, FrameDecision::Used]
    );
    Ok(())
}

#[test]
fn invalid_or_featureless_subject_does_not_fall_back_to_the_whole_image() {
    let options: StackOptions = StackOptions::default();
    let mut image: Rgba32FImage = Rgba32FImage::from_pixel(4, 3, Rgba([0.1, 0.1, 0.1, 1.0]));
    image.put_pixel(0, 1, Rgba([0.9, 0.9, 0.9, 1.0]));
    let frames: [&Rgba32FImage; 2] = [&image, &image];
    for bad in [
        vec![],
        vec![1.0; 11],
        vec![0.0; 13],
        vec![f32::NAN; 12],
        vec![-0.1; 12],
        vec![1.01; 12],
        vec![f32::INFINITY; 12],
    ] {
        assert_eq!(
            Astro::stack_in_selection(&frames, &options, &bad)
                .err()
                .as_deref(),
            Some("invalid selection weights")
        );
    }
    for active in [&[][..], &[4][..], &[3, 4][..], &[7, 11][..]] {
        let mut mask: [f32; 12] = [0.0; 12];
        for &at in active {
            mask[at] = 1.0;
        }
        assert_eq!(
            Astro::stack_in_selection(&frames, &options, &mask)
                .err()
                .as_deref(),
            Some("selection has no visible detail")
        );
    }
    assert!(Astro::stack_in_selection(&[], &options, &[]).is_err());
}

#[test]
fn dense_quality_clamps_neighbors_at_each_row_and_at_the_last_pixel() -> Result<(), String> {
    let mut options: StackOptions = StackOptions::default();
    options.set_keep(0.5);
    for (w, h) in [(3, 5), (127, 129), (128, 128), (8192, 2), (2, 8192)] {
        let mut first: Rgba32FImage = Rgba32FImage::from_pixel(w, h, Rgba([9.0, -8.0, 1.0, 0.0]));
        let mut last: Rgba32FImage = first.clone();
        first.put_pixel(0, 0, Rgba([2.0, 2.0, 2.0, 0.5]));
        last.put_pixel(w - 1, h - 1, Rgba([1.0; 4]));
        let report: StackResult<()> = Astro::analyze_stack(&[&first, &last], &options)?;
        let ratio: f32 = ((2.0_f64.sqrt() + 0.002) / 2.002) as f32;
        assert_eq!(report.get_quality(), &[ratio, 1.0], "{w}x{h}");
        assert_eq!(
            report.get_decisions(),
            &[FrameDecision::BelowCut, FrameDecision::Used]
        );
    }
    Ok(())
}

#[test]
fn validation_checks_the_last_alpha_but_not_samples_past_the_raster() -> Result<(), String> {
    let options: StackOptions = StackOptions::default();
    let mut data: Vec<f32> = vec![1.0; 17 * 61 * 4];
    data.extend([f32::NAN; 4]);
    let mut image: Rgba32FImage = Rgba32FImage::from_raw(17, 61, data).ok_or("invalid fixture")?;
    assert_eq!(
        Astro::analyze_stack(&[&image], &options)?.get_quality(),
        &[1.0]
    );
    for invalid in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        image.get_pixel_mut(16, 60)[3] = invalid;
        assert_eq!(
            Astro::analyze_stack(&[&image], &options).unwrap_err(),
            "frame pixels must be finite"
        );
    }
    Ok(())
}

#[test]
fn hdr_quality_keeps_the_stronger_gradient_at_large_linear_scales() -> Result<(), String> {
    let mut settings: StackOptions = StackOptions::default();
    settings.set_keep(0.5);
    for peak in [1.0_f32, 1.0e22, f32::MAX] {
        let sharp: Rgba32FImage = Rgba32FImage::from_fn(11, 7, |x: u32, y: u32| {
            let v: f32 = if (x + y).is_multiple_of(2) { peak } else { 0.0 };
            Rgba([v, v, v, 1.0])
        });
        let dim: Rgba32FImage = Rgba32FImage::from_fn(11, 7, |x: u32, y: u32| {
            let v: f32 = sharp.get_pixel(x, y)[0] * 0.5;
            Rgba([v, v, v, 1.0])
        });
        let result: StackResult = Astro::stack(&[&dim, &sharp], &settings)?;
        assert_eq!(result.get_quality(), &[0.5, 1.0], "peak={peak}");
        assert_eq!(result.get_image(), &sharp);
    }
    Ok(())
}

#[test]
fn decisions_track_actual_selection_and_blank_rejection_in_input_order() -> Result<(), String> {
    let flat: Rgba32FImage = Rgba32FImage::from_pixel(32, 32, Rgba([0.9, 0.9, 0.9, 1.0]));
    let textured: Rgba32FImage = Rgba32FImage::from_fn(32, 32, |x: u32, y: u32| {
        let v: f32 = if (x + y).is_multiple_of(2) { 0.8 } else { 0.0 };
        Rgba([v, v, v, 1.0])
    });
    let mut settings: StackOptions = StackOptions::default();
    settings
        .set_registration(Registration::Planet)
        .set_local(false)
        .set_keep(0.5);
    let result: StackResult = Astro::stack(&[&textured, &flat, &textured], &settings)?;
    assert_eq!(
        result.get_decisions(),
        &[
            FrameDecision::Used,
            FrameDecision::Blank,
            FrameDecision::BelowCut
        ]
    );
    assert_eq!((result.get_used(), result.get_rejected()), (1, 2));
    assert_eq!(result.get_image(), &textured);
    settings.set_registration(Registration::None);
    let unregistered: StackResult = Astro::stack(&[&textured, &flat, &textured], &settings)?;
    assert_eq!(
        unregistered.get_decisions(),
        &[
            FrameDecision::Used,
            FrameDecision::BelowCut,
            FrameDecision::Used
        ]
    );
    assert_eq!(unregistered.get_image(), &textured);
    settings.set_keep(1.0);
    let full: StackResult = Astro::stack(&[&flat, &flat], &settings)?;
    assert_eq!(full.get_decisions(), &[FrameDecision::Used; 2]);
    assert_eq!(full.get_image(), &flat);
    Ok(())
}

#[test]
fn empty_and_mismatched_inputs_are_errors() {
    let empty: Vec<&Rgba32FImage> = vec![];
    assert!(Astro::stack(&empty, &StackOptions::default()).is_err());
    assert!(Astro::align(&empty, Registration::None).is_err());
    let small: Rgba32FImage = Rgba32FImage::new(8, 8);
    let other: Rgba32FImage = Rgba32FImage::new(9, 8);
    let frames: Vec<&Rgba32FImage> = vec![&small, &other];
    assert!(
        Astro::stack(&frames, &StackOptions::default())
            .unwrap_err()
            .contains("dimensions")
    );
    assert!(
        Astro::align(&frames, Registration::None)
            .unwrap_err()
            .contains("dimensions")
    );
}

#[test]
fn invalid_keep_and_blank_reference_are_errors() {
    let blank: Rgba32FImage = Rgba32FImage::from_pixel(32, 32, image::Rgba([0.0; 4]));
    let frames: Vec<&Rgba32FImage> = vec![&blank];
    let mut options: StackOptions = StackOptions::default();
    options.set_keep(1.1);
    assert!(
        Astro::stack(&frames, &options)
            .unwrap_err()
            .contains("keep")
    );
    assert!(
        Astro::align(&frames, Registration::Planet)
            .unwrap_err()
            .contains("blank")
    );
    assert!(
        Astro::align(&frames, Registration::Stars)
            .unwrap_err()
            .contains("blank")
    );
    assert!(
        Astro::align(&frames, Registration::Surface)
            .unwrap_err()
            .contains("blank")
    );
}

#[test]
fn none_registration_preserves_order_and_quality() {
    let first: Rgba32FImage = Rgba32FImage::from_pixel(16, 16, image::Rgba([0.1, 0.2, 0.3, 1.0]));
    let second: Rgba32FImage = Rgba32FImage::from_pixel(16, 16, image::Rgba([0.4, 0.5, 0.6, 1.0]));
    let frames: Vec<&Rgba32FImage> = vec![&first, &second];
    let aligned: Vec<Rgba32FImage> = Astro::align(&frames, Registration::None).unwrap();
    assert_eq!(aligned[0].get_pixel(3, 3).0, first.get_pixel(3, 3).0);
    assert_eq!(aligned[1].get_pixel(3, 3).0, second.get_pixel(3, 3).0);
    let result: StackResult = Astro::stack(&frames, &StackOptions::default()).unwrap();
    assert_eq!(result.get_used(), 2);
    assert_eq!(result.get_offsets().len(), 2);
    assert_eq!(result.get_quality().len(), 2);
    assert!(result.get_quality()[1] > result.get_quality()[0]);
}

#[test]
fn stacking_reduces_measured_noise() {
    let mut clean: Rgba32FImage = Rgba32FImage::new(64, 64);
    for y in 0..64 {
        for x in 0..64 {
            let value: f32 = 0.35 + 0.08 * (x as f32 * 0.21).sin() + 0.05 * (y as f32 * 0.17).cos();
            clean.put_pixel(x, y, image::Rgba([value, value, value, 1.0]));
        }
    }
    let mut images: Vec<Rgba32FImage> = Vec::new();
    for seed in 1_u32..=24 {
        let mut noisy: Rgba32FImage = Rgba32FImage::new(64, 64);
        for y in 0..64 {
            for x in 0..64 {
                let mut state: u32 = seed
                    .wrapping_mul(374_761_393)
                    .wrapping_add(y * 64 + x)
                    .wrapping_mul(668_265_263)
                    .wrapping_mul(1_289_745_871);
                state = (state ^ (state >> 13)).wrapping_mul(1_278_432_179);
                state = state ^ (state >> 16);
                let noise: f32 = (state as f32 / u32::MAX as f32 - 0.5) * 0.1;
                let value: f32 = clean.get_pixel(x, y).0[0] + noise;
                noisy.put_pixel(x, y, image::Rgba([value, value, value, 1.0]));
            }
        }
        images.push(noisy);
    }
    let frames: Vec<&Rgba32FImage> = images.iter().collect();
    let mut options: StackOptions = StackOptions::default();
    options.set_keep(1.0);
    let result: StackResult = Astro::stack(&frames, &options).unwrap();
    let single_error: f32 = images[0]
        .pixels()
        .zip(clean.pixels())
        .map(|(a, b): (&Rgba<f32>, &Rgba<f32>)| (a.0[0] - b.0[0]).abs())
        .sum::<f32>()
        / 4096.0;
    let stacked_error: f32 = result
        .get_image()
        .pixels()
        .zip(clean.pixels())
        .map(|(a, b): (&Rgba<f32>, &Rgba<f32>)| (a.0[0] - b.0[0]).abs())
        .sum::<f32>()
        / 4096.0;
    assert_eq!(result.get_used(), images.len());
    assert!(
        stacked_error < single_error * 0.35,
        "single {single_error}, stacked {stacked_error}"
    );
    let manual_image: Rgba32FImage = Rgba32FImage::from_fn(64, 64, |x: u32, y: u32| {
        let value: f32 = frames
            .iter()
            .map(|frame: &&Rgba32FImage| frame.get_pixel(x, y).0[0])
            .sum::<f32>()
            / frames.len() as f32;
        image::Rgba([value, value, value, 1.0])
    });
    let manual_error: f32 = manual_image
        .pixels()
        .zip(clean.pixels())
        .map(|(a, b): (&Rgba<f32>, &Rgba<f32>)| (a.0[0] - b.0[0]).abs())
        .sum::<f32>()
        / 4096.0;
    let mut maximum_difference: f32 = 0.0;
    let mut worst: (u32, u32, f32, f32) = (0, 0, 0.0, 0.0);
    for y in 0..64 {
        for x in 0..64 {
            let difference: f32 =
                (result.get_image().get_pixel(x, y).0[0] - manual_image.get_pixel(x, y).0[0]).abs();
            if difference > maximum_difference {
                maximum_difference = difference;
                worst = (
                    x,
                    y,
                    result.get_image().get_pixel(x, y).0[0],
                    manual_image.get_pixel(x, y).0[0],
                );
            }
        }
    }
    assert!(
        maximum_difference < 1.0e-5,
        "single {single_error}, stacked {stacked_error}, manual {manual_error}, maximum {maximum_difference}, worst {worst:?}, used {}",
        result.get_used()
    );
    assert!(
        manual_error < single_error * 0.35,
        "single {single_error}, manual {manual_error}"
    );
}
#[test]
fn pixel_centers_survive_identity_registration_and_every_combiner() {
    let mut star: Rgba32FImage = Rgba32FImage::from_pixel(19, 17, Rgba([-0.125, 0.0, 0.1, 1.0]));
    for (x, y) in [(0, 0), (9, 7), (18, 16), (0, 16), (18, 0)] {
        star.put_pixel(x, y, Rgba([3.5, 0.25, 0.75, 1.0]));
    }
    let frames: [&Rgba32FImage; 2] = [&star, &star];
    let aligned: Vec<Rgba32FImage> = Astro::align(&frames, Registration::None).unwrap();
    assert!(
        aligned.iter().all(|frame: &Rgba32FImage| frame == &star),
        "identity alignment blurred stars"
    );
    for mode in [
        Combine::Mean,
        Combine::Median,
        Combine::Sigma,
        Combine::Maximum,
    ] {
        let mut options: StackOptions = StackOptions::default();
        options.set_keep(1.0);
        options.set_combine(mode);
        let combined: Rgba32FImage = Astro::stack(&frames, &options).unwrap().into_image();
        assert_eq!(
            combined.get_pixel(9, 7),
            star.get_pixel(9, 7),
            "{mode:?} moved a star"
        );
        assert_eq!(combined.get_pixel(8, 6), star.get_pixel(8, 6));
        assert!(
            combined == star,
            "{mode:?} altered identical inputs near edges"
        );
    }
}
#[test]
fn keep_fraction_does_not_reinsert_blurry_reference_into_output() {
    let flat: Rgba32FImage = Rgba32FImage::from_pixel(32, 32, Rgba([0.01, 0.01, 0.01, 1.0]));
    let sharp: Rgba32FImage = Rgba32FImage::from_fn(32, 32, |x: u32, y: u32| {
        let v: f32 = ((x + y) % 2) as f32;
        Rgba([v, v, v, 1.0])
    });
    let mut options: StackOptions = StackOptions::default();
    options.set_keep(0.5);
    let result: StackResult = Astro::stack(&[&flat, &sharp], &options).unwrap();
    assert_eq!(result.get_used(), 1);
    assert_eq!(result.get_rejected(), 1);
    assert_eq!(
        result.get_decisions(),
        &[FrameDecision::BelowCut, FrameDecision::Used]
    );
    assert!(result.get_image() == &sharp);
    assert_eq!(result.get_offsets().len(), 2);
}

#[test]
fn picked_stack_aligns_checked_frames_to_unchecked_reference_without_keep_cut() -> Result<(), String>
{
    let mut reference: Rgba32FImage = Rgba32FImage::from_pixel(48, 40, Rgba([0.0, 0.0, 0.0, 1.0]));
    for y in 14..26 {
        for x in 18..30 {
            reference.put_pixel(x, y, Rgba([0.8, 0.8, 0.8, 1.0]));
        }
    }
    let shifted_two: Rgba32FImage = Rgba32FImage::from_fn(48, 40, |x: u32, y: u32| {
        let value: f32 = if x >= 2 {
            reference.get_pixel(x - 2, y)[0]
        } else {
            0.0
        };
        Rgba([value, value, value, 1.0])
    });
    let shifted_four: Rgba32FImage = Rgba32FImage::from_fn(48, 40, |x: u32, y: u32| {
        let value: f32 = if x >= 4 {
            reference.get_pixel(x - 4, y)[0]
        } else {
            0.0
        };
        Rgba([value, value, value, 1.0])
    });
    let frames: [&Rgba32FImage; 3] = [&reference, &shifted_two, &shifted_four];
    let weights: Vec<f32> = vec![1.0; 48 * 40];
    let picks: [bool; 3] = [false, true, true];
    let mut options: StackOptions = StackOptions::default();
    options
        .set_registration(Registration::Planet)
        .set_local(false)
        .set_keep(0.1);
    let result: StackResult = Astro::stack_picked(&frames, &options, Some(&weights), &picks)?;
    assert_eq!((result.get_used(), result.get_rejected()), (2, 1));
    assert_eq!(
        result.get_decisions(),
        &[
            FrameDecision::Excluded,
            FrameDecision::Used,
            FrameDecision::Used
        ]
    );
    assert_eq!(result.get_quality().len(), 3);
    assert_eq!(result.get_offsets().len(), 3);
    assert_eq!(result.get_offsets()[0], Offset::default());
    assert!((result.get_offsets()[1].get_dx() - 2.0).abs() < 1.0e-4);
    assert!((result.get_offsets()[2].get_dx() - 4.0).abs() < 1.0e-4);
    for y in 0..40 {
        for x in 4..44 {
            let actual: [f32; 4] = result.get_image().get_pixel(x, y).0;
            let expected: [f32; 4] = reference.get_pixel(x, y).0;
            assert!(
                actual
                    .iter()
                    .zip(expected.iter())
                    .all(|(left, right): (&f32, &f32)| (left - right).abs() < 1.0e-4),
                "pixel ({x}, {y}): {actual:?} != {expected:?}"
            );
        }
    }
    Ok(())
}

#[test]
fn picked_stack_validates_flags_and_allows_one_nonblank_pick() -> Result<(), String> {
    let reference: Rgba32FImage = Rgba32FImage::from_fn(32, 32, |x: u32, y: u32| {
        let value: f32 = if (x + y).is_multiple_of(2) { 0.8 } else { 0.0 };
        Rgba([value, value, value, 1.0])
    });
    let blank: Rgba32FImage = Rgba32FImage::from_pixel(32, 32, Rgba([0.0; 4]));
    let frames: [&Rgba32FImage; 2] = [&reference, &blank];
    let mut options: StackOptions = StackOptions::default();
    options
        .set_registration(Registration::Planet)
        .set_local(false)
        .set_keep(0.1);
    assert!(
        Astro::stack_picked(&frames, &options, None, &[true])
            .unwrap_err()
            .contains("picks length")
    );
    assert!(
        Astro::stack_picked(&frames, &options, None, &[false, false])
            .unwrap_err()
            .contains("at least one")
    );
    assert!(
        Astro::stack_picked(&frames, &options, None, &[false, true])
            .unwrap_err()
            .contains("picked frame is blank")
    );
    let single: StackResult = Astro::stack_picked(&frames, &options, None, &[true, false])?;
    assert_eq!((single.get_used(), single.get_rejected()), (1, 1));
    assert_eq!(
        single.get_decisions(),
        &[FrameDecision::Used, FrameDecision::Blank]
    );
    assert_eq!(single.get_image(), &reference);
    let reversed: [&Rgba32FImage; 2] = [&blank, &reference];
    assert!(
        Astro::stack_picked(&reversed, &options, None, &[false, true])
            .unwrap_err()
            .contains("reference frame is blank")
    );
    Ok(())
}
