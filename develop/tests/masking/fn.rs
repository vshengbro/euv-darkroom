use super::*;

#[test]
fn radial_and_linear_gradient_masks_support_geometry_feather_invert_and_opacity() {
    let img: Rgba32FImage = solid(40, 40, [0.5, 0.5, 0.5], 1.0);
    let radial: LocalMask = LocalMask::RadialGradient {
        center_x: 0.5,
        center_y: 0.5,
        radius_x: 0.25,
        radius_y: 0.25,
        rotation_deg: 0.0,
        feather: 0.5,
        invert: false,
        opacity: 0.8,
    };
    let w_rad: Vec<f32> = radial.evaluate(&img);
    close(w_rad[20 * 40 + 20], 0.8, 1.0e-4);
    close(w_rad[0], 0.0, 1.0e-5);
    let radial_inv: LocalMask = radial.with_invert(true);
    let w_inv: Vec<f32> = radial_inv.evaluate(&img);
    close(w_inv[20 * 40 + 20], 0.0, 1.0e-4);
    close(w_inv[0], 0.8, 1.0e-4);
    let linear: LocalMask = LocalMask::LinearGradient {
        start_x: 0.0,
        start_y: 0.5,
        end_x: 1.0,
        end_y: 0.5,
        feather: 1.0,
        invert: false,
        opacity: 1.0,
    };
    let w_lin: Vec<f32> = linear.evaluate(&img);
    assert!(w_lin[20 * 40 + 1] > 0.95);
    assert!(w_lin[20 * 40 + 38] < 0.05);
    assert!(w_lin[20 * 40 + 19] > 0.45 && w_lin[20 * 40 + 19] < 0.55);
}

#[test]
fn brush_luminance_and_color_range_masks_evaluate_accurately() {
    let mut img: Rgba32FImage = Rgba32FImage::new(60, 30);
    for y in 0..30 {
        for x in 0..60 {
            let px: [f32; 4] = if x < 20 {
                [0.02, 0.02, 0.02, 1.0]
            } else if x < 40 {
                [0.85, 0.05, 0.05, 1.0]
            } else {
                [0.05, 0.85, 0.05, 1.0]
            };
            img.put_pixel(x, y, Rgba(px));
        }
    }
    let mut dab: BrushDab = BrushDab::default();
    dab.set_x(0.5)
        .set_y(0.5)
        .set_radius(0.25)
        .set_hardness(0.5)
        .set_flow(1.0);
    let brush: LocalMask = LocalMask::BrushMask {
        dabs: vec![dab],
        feather: 0.0,
        invert: false,
        opacity: 1.0,
    };
    let w_brush: Vec<f32> = brush.evaluate(&img);
    close(w_brush[15 * 60 + 30], 1.0, 1.0e-4);
    close(w_brush[0], 0.0, 1.0e-5);
    let luma_mask: LocalMask = LocalMask::LuminanceRange {
        min_luma: 0.5,
        max_luma: 1.0,
        feather: 0.1,
        invert: false,
        opacity: 1.0,
    };
    let w_luma: Vec<f32> = luma_mask.evaluate(&img);
    assert!(w_luma[15 * 60 + 5] < 0.05);
    assert!(w_luma[15 * 60 + 50] > 0.95);
    let color_mask: LocalMask = LocalMask::ColorRange {
        target_rgb: [0.85, 0.05, 0.05],
        tolerance: 0.25,
        feather: 0.1,
        invert: false,
        opacity: 1.0,
    };
    let w_col: Vec<f32> = color_mask.evaluate(&img);
    assert!(w_col[15 * 60 + 30] > 0.95);
    assert!(w_col[15 * 60 + 50] < 0.05);
    assert!(w_col[15 * 60 + 5] < 0.05);
}

#[test]
fn apply_local_adjustments_preserves_zero_weight_bits_and_stacks_deltas() {
    let mut img: Rgba32FImage = solid(24, 24, [0.25, 0.25, 0.25], 0.7);
    img.put_pixel(0, 0, Rgba([1.25, -0.0, 0.125, 0.7]));
    let mask: LocalMask = LocalMask::RadialGradient {
        center_x: 0.5,
        center_y: 0.5,
        radius_x: 0.25,
        radius_y: 0.25,
        rotation_deg: 0.0,
        feather: 0.0,
        invert: false,
        opacity: 1.0,
    };
    let mut adj: Adjustments = Adjustments::default();
    adj.set_exposure(1.0);
    let mut grade: ColorGrade = ColorGrade::default();
    let mut mixer: ChannelMixer = ChannelMixer::default();
    mixer.set_red([1.5, 0.0, 0.0]);
    grade.set_mixer(mixer);
    let mut layer: LocalAdjustment = LocalAdjustment::default();
    layer
        .set_mask(mask)
        .set_adjustments(adj)
        .set_color_grade(grade)
        .set_enabled(true);
    let mut disabled: LocalAdjustment = layer.clone();
    disabled.set_enabled(false);
    let out: Rgba32FImage = Develop::apply_local_adjustments(&img, &[layer, disabled]);
    assert_eq!(
        out.get_pixel(0, 0).0.map(f32::to_bits),
        img.get_pixel(0, 0).0.map(f32::to_bits)
    );
    let center: [f32; 4] = out.get_pixel(12, 12).0;
    close(center[0], 0.75, 1.0e-4);
    close(center[1], 0.5, 1.0e-4);
    close(center[2], 0.5, 1.0e-4);
    assert_eq!(center[3], 0.7);
}
