use super::*;

#[test]
fn all_27_blend_modes_roundtrip_keys_and_produce_finite_hdr_outputs() {
    assert_eq!(BlendMode::all().len(), 27);
    let samples: [[f32; 3]; 5] = [
        [0.0, 0.0, 0.0],
        [0.5, 0.25, 0.75],
        [1.0, 1.0, 1.0],
        [-0.5, 2.5, 8.0],
        [3.0, -1.0, 0.0],
    ];
    for &mode in BlendMode::all() {
        assert_eq!(BlendMode::from_key(mode.key()), Some(mode));
        for &d in &samples {
            for &s in &samples {
                let out: [f32; 3] = mode.blend_rgb(d, s);
                assert!(
                    out.iter().all(|v: &f32| v.is_finite()),
                    "mode {:?} produced non-finite {:?} for d={:?} s={:?}",
                    mode,
                    out,
                    d,
                    s
                );
            }
        }
    }
}

#[test]
fn soft_light_color_dodge_and_screen_handle_hdr_without_nan_or_sign_flip() {
    let sl: [f32; 3] = BlendMode::SoftLight.blend_rgb([-0.25, 0.5, 2.0], [0.8, 0.75, 0.9]);
    assert!(sl.iter().all(|v: &f32| v.is_finite()));
    let cd: [f32; 3] = BlendMode::ColorDodge.blend_rgb([0.5, 2.0, 0.0], [1.0, 2.0, 1.0]);
    assert!(cd[0] >= 0.99 && cd[0].is_finite());
    assert!(cd[1] >= 2.0 && cd[1].is_finite());
    assert_eq!(cd[2], 0.0);
    let sc: [f32; 3] = BlendMode::Screen.blend_rgb([2.0, 0.5, 0.0], [2.0, 0.5, 1.0]);
    assert!(sc[0] >= 2.0);
    assert!((sc[1] - 0.75).abs() < 1.0e-5);
    assert!((sc[2] - 1.0).abs() < 1.0e-5);
}

#[test]
fn hsl_component_modes_preserve_expected_luma_and_chroma() {
    let backdrop: [f32; 3] = [0.2, 0.6, 0.3];
    let source: [f32; 3] = [0.8, 0.2, 0.1];
    let lum: [f32; 3] = BlendMode::Luminosity.blend_rgb(backdrop, source);
    let src_pdf_l: f32 = 0.3 * source[0] + 0.59 * source[1] + 0.11 * source[2];
    let out_pdf_l: f32 = 0.3 * lum[0] + 0.59 * lum[1] + 0.11 * lum[2];
    assert!((src_pdf_l - out_pdf_l).abs() < 1.0e-3);
    let color: [f32; 3] = BlendMode::Color.blend_rgb(backdrop, source);
    let dst_pdf_l: f32 = 0.3 * backdrop[0] + 0.59 * backdrop[1] + 0.11 * backdrop[2];
    let col_pdf_l: f32 = 0.3 * color[0] + 0.59 * color[1] + 0.11 * color[2];
    assert!((dst_pdf_l - col_pdf_l).abs() < 1.0e-3);
}

#[test]
fn pass_through_and_hdr_overlay_hard_light_color_dodge_stay_unclipped_and_bounded() {
    assert_eq!(BlendMode::all().len(), 27);
    assert_eq!(BlendMode::all_group_modes().len(), 28);
    assert_eq!(BlendMode::PassThrough.key(), "pass_through");
    assert_eq!(
        BlendMode::from_key("pass_through"),
        Some(BlendMode::PassThrough)
    );
    let dodge: [f32; 3] =
        BlendMode::ColorDodge.blend_rgb([1.0e6, 0.5, 0.0], [1.0 - 2.0e-6, 0.999_998, 0.5]);
    assert!(dodge[0] <= 65_536.0 && dodge[0].is_finite());
    assert!(dodge[1] <= 65_536.0 && dodge[1].is_finite());
    let ov: [f32; 3] = BlendMode::Overlay.blend_rgb([2.0, 2.5, 0.25], [0.5, 1.5, 0.5]);
    assert!((ov[0] - 2.0).abs() < 1.0e-4);
    assert!((ov[1] - 3.0).abs() < 1.0e-4);
    assert!((ov[2] - 0.25).abs() < 1.0e-4);
    let hl: [f32; 3] = BlendMode::HardLight.blend_rgb([0.5, 1.5, 0.5], [2.0, 2.5, 0.25]);
    assert!((hl[0] - 2.0).abs() < 1.0e-4);
    assert!((hl[1] - 3.0).abs() < 1.0e-4);
    assert!((hl[2] - 0.25).abs() < 1.0e-4);
}

#[test]
fn composite_row_matches_composite_pixel_bit_accurately_across_all_modes() {
    let base_dst: [[f32; 4]; 12] = [
        [0.0, 0.0, 0.0, 0.0],
        [0.2, 0.6, 0.3, 1.0],
        [0.8, 0.1, 0.9, 0.5],
        [-0.25, 2.4, 0.75, 0.85],
        [1.0, 1.0, 1.0, 1.0],
        [0.0, 0.5, 1.2, 0.25],
        [0.45, 0.45, 0.45, 0.0],
        [3.5, -0.4, 0.12, 1.0],
        [0.11, 0.22, 0.33, 0.77],
        [0.99, 0.01, 0.5, 0.95],
        [0.0, 0.0, 0.0, 1.0],
        [0.65, 0.35, 0.15, 0.4],
    ];
    let src: [[f32; 4]; 12] = [
        [0.5, 0.5, 0.5, 0.0],
        [0.8, 0.2, 0.1, 1.0],
        [0.3, 0.7, 0.4, 0.6],
        [2.0, -0.3, 0.5, 0.9],
        [0.0, 0.0, 0.0, 0.0],
        [1.0, 0.5, 0.0, 1.0],
        [0.25, 0.75, 0.5, 0.35],
        [0.999_999, 0.0, 1.5, 0.8],
        [0.5, 0.5, 0.5, 0.5],
        [0.2, 0.8, 0.4, 1.0],
        [0.6, 0.4, 0.2, 0.15],
        [0.1, 0.9, 0.7, 0.0],
    ];
    let mask: [f32; 12] = [
        0.0, 1.0, 0.5, 0.25, 1.0, 0.0, 0.75, 0.9, 1.0, 0.33, 0.66, 0.8,
    ];
    for &mode in BlendMode::all_group_modes() {
        for opacity in [0.0_f32, 0.37, 1.0] {
            for y in [0u32, 7u32] {
                let mut row_no_mask: Vec<[f32; 4]> = base_dst.to_vec();
                mode.composite_row(&mut row_no_mask, &src, None, opacity, y);
                for x in 0..base_dst.len() {
                    let eff_a: f32 = src[x][3].clamp(0.0, 1.0) * opacity.clamp(0.0, 1.0);
                    let expected: [f32; 4] = mode.composite_pixel(
                        base_dst[x],
                        [src[x][0], src[x][1], src[x][2], eff_a],
                        x as u32,
                        y,
                    );
                    for c in 0..4 {
                        assert_eq!(
                            row_no_mask[x][c].to_bits(),
                            expected[c].to_bits(),
                            "no-mask mismatch mode={:?} op={} x={} y={} c={}: got={} exp={}",
                            mode,
                            opacity,
                            x,
                            y,
                            c,
                            row_no_mask[x][c],
                            expected[c]
                        );
                    }
                }
                let mut row_masked: Vec<[f32; 4]> = base_dst.to_vec();
                mode.composite_row(&mut row_masked, &src, Some(&mask), opacity, y);
                for x in 0..base_dst.len() {
                    let eff_a: f32 = src[x][3].clamp(0.0, 1.0)
                        * opacity.clamp(0.0, 1.0)
                        * mask[x].clamp(0.0, 1.0);
                    let expected: [f32; 4] = mode.composite_pixel(
                        base_dst[x],
                        [src[x][0], src[x][1], src[x][2], eff_a],
                        x as u32,
                        y,
                    );
                    for c in 0..4 {
                        assert_eq!(
                            row_masked[x][c].to_bits(),
                            expected[c].to_bits(),
                            "masked mismatch mode={:?} op={} x={} y={} c={}: got={} exp={}",
                            mode,
                            opacity,
                            x,
                            y,
                            c,
                            row_masked[x][c],
                            expected[c]
                        );
                    }
                }
            }
        }
    }
    let mut short_dst: [[f32; 4]; 3] = [base_dst[0], base_dst[1], base_dst[2]];
    BlendMode::Multiply.composite_row(&mut short_dst, &src, Some(&mask[..2]), 0.5, 0);
    assert_eq!(short_dst[2], base_dst[2]);
}

#[test]
fn composite_row_ignores_nan_opacity_and_nan_mask_without_poisoning_dst() {
    let orig_dst: [[f32; 4]; 6] = [
        [0.2, 0.4, 0.6, 1.0],
        [0.8, 0.3, 0.1, 0.75],
        [0.5, 0.5, 0.5, 0.5],
        [1.5, 0.25, 0.9, 1.0],
        [0.1, 0.2, 0.3, 0.8],
        [0.9, 0.8, 0.7, 1.0],
    ];
    let src: [[f32; 4]; 6] = [
        [0.9, 0.1, 0.2, 1.0],
        [0.3, 0.7, 0.4, 0.8],
        [0.6, 0.2, 0.8, f32::NAN],
        [0.4, 0.9, 0.1, 1.0],
        [0.2, 0.5, 0.7, f32::NAN],
        [0.8, 0.6, 0.4, 0.9],
    ];
    let nan_mask: [f32; 6] = [f32::NAN, 0.5, 1.0, f32::NEG_INFINITY, 1.0, f32::NAN];
    for mode in [
        BlendMode::Normal,
        BlendMode::Overlay,
        BlendMode::Multiply,
        BlendMode::DarkerColor,
        BlendMode::Dissolve,
        BlendMode::Luminosity,
    ] {
        for bad_opacity in [f32::NAN, f32::NEG_INFINITY, f32::INFINITY, -0.5, 0.0] {
            let mut dst: [[f32; 4]; 6] = orig_dst;
            mode.composite_row(&mut dst, &src, None, bad_opacity, 3);
            for i in 0..6 {
                for c in 0..4 {
                    assert_eq!(
                        dst[i][c].to_bits(),
                        orig_dst[i][c].to_bits(),
                        "bad opacity {bad_opacity} poisoned {:?} px {i}[{c}]",
                        mode
                    );
                }
            }
        }
        let mut dst_masked: [[f32; 4]; 6] = orig_dst;
        mode.composite_row(&mut dst_masked, &src, Some(&nan_mask), 0.8, 5);
        for protected in [0usize, 2, 3, 4, 5] {
            for c in 0..4 {
                assert_eq!(
                    dst_masked[protected][c].to_bits(),
                    orig_dst[protected][c].to_bits(),
                    "nan mask/alpha poisoned {:?} px {protected}[{c}]",
                    mode
                );
            }
        }
        assert!(dst_masked[1].iter().all(|v: &f32| v.is_finite()));
    }
}

#[test]
fn blend_row_perf_benchmark_vs_scalar_composite_pixel() {
    let width: usize = 3840;
    let rows: usize = if cfg!(debug_assertions) { 4 } else { 256 };
    let base_dst: Vec<[f32; 4]> = (0..width)
        .map(|x: usize| {
            let t: f32 = x as f32 / width as f32;
            [t, 1.0 - t, 0.5 * t, 0.85]
        })
        .collect();
    let src: Vec<[f32; 4]> = (0..width)
        .map(|x: usize| {
            let t: f32 = ((x * 13) % width) as f32 / width as f32;
            [0.2 + 0.8 * t, 0.6, 1.0 - 0.5 * t, 0.75]
        })
        .collect();
    let mode: BlendMode = BlendMode::Overlay;
    let mut dst_scalar: Vec<[f32; 4]> = base_dst.clone();
    let mut dst_row: Vec<[f32; 4]> = base_dst.clone();
    mode.composite_row(&mut dst_row, &src, None, 0.8, 0);
    let t0: Instant = Instant::now();
    for y in 0..rows {
        dst_scalar.copy_from_slice(&base_dst);
        for x in 0..width {
            let s: [f32; 4] = [src[x][0], src[x][1], src[x][2], src[x][3] * 0.8];
            dst_scalar[x] = black_box(mode).composite_pixel(dst_scalar[x], s, x as u32, y as u32);
        }
        black_box(&dst_scalar);
    }
    let scalar_ns: f64 = t0.elapsed().as_nanos().max(1) as f64;
    let t1: Instant = Instant::now();
    for y in 0..rows {
        dst_row.copy_from_slice(&base_dst);
        black_box(mode).composite_row(&mut dst_row, black_box(&src), None, 0.8, y as u32);
        black_box(&dst_row);
    }
    let row_ns: f64 = t1.elapsed().as_nanos().max(1) as f64;
    let speedup: f64 = scalar_ns / row_ns;
    println!(
        "[bench:blend] {}x{} Overlay: scalar {:.2}ms -> row {:.2}ms ({:.1}x)",
        width,
        rows,
        scalar_ns / 1.0e6,
        row_ns / 1.0e6,
        speedup,
    );
    for x in 0..width {
        for c in 0..4 {
            assert_eq!(dst_row[x][c].to_bits(), dst_scalar[x][c].to_bits());
        }
    }
}
