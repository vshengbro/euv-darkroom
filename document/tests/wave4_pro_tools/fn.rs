use super::*;

fn max_img_diff(a: &Rgba32FImage, b: &Rgba32FImage) -> f32 {
    assert_eq!(a.dimensions(), b.dimensions());
    let mut max_d: f32 = 0.0;
    for (&x, &y) in a.as_raw().iter().zip(b.as_raw().iter()) {
        max_d = max_d.max((x - y).abs());
    }
    max_d
}

fn oracle_linear_to_oklab(rgb: [f32; 3]) -> [f64; 3] {
    let r: f64 = f64::from(rgb[0]);
    let g: f64 = f64::from(rgb[1]);
    let b: f64 = f64::from(rgb[2]);
    let l: f64 = (0.412_221_470_8 * r + 0.536_332_536_3 * g + 0.051_445_992_9 * b).cbrt();
    let m: f64 = (0.211_903_498_2 * r + 0.680_699_545_1 * g + 0.107_396_956_6 * b).cbrt();
    let s: f64 = (0.088_302_461_9 * r + 0.281_718_837_6 * g + 0.629_978_700_5 * b).cbrt();
    [
        0.210_454_255_3 * l + 0.793_617_785_0 * m - 0.004_072_046_8 * s,
        1.977_998_495_1 * l - 2.428_592_205_0 * m + 0.450_593_709_9 * s,
        0.025_904_037_1 * l + 0.782_771_766_2 * m - 0.808_675_766_0 * s,
    ]
}

fn oracle_oklab_midpoint(c0: [f32; 3], c1: [f32; 3]) -> [f32; 3] {
    let lab0: [f64; 3] = oracle_linear_to_oklab(c0);
    let lab1: [f64; 3] = oracle_linear_to_oklab(c1);
    let mid: [f64; 3] = [
        0.5 * (lab0[0] + lab1[0]),
        0.5 * (lab0[1] + lab1[1]),
        0.5 * (lab0[2] + lab1[2]),
    ];
    let l_: f64 = mid[0] + 0.396_337_777_4 * mid[1] + 0.215_803_757_3 * mid[2];
    let m_: f64 = mid[0] - 0.105_561_345_8 * mid[1] - 0.063_854_172_8 * mid[2];
    let s_: f64 = mid[0] - 0.089_484_177_5 * mid[1] - 1.291_485_548_0 * mid[2];
    let l: f64 = l_ * l_ * l_;
    let m: f64 = m_ * m_ * m_;
    let s: f64 = s_ * s_ * s_;
    [
        (4.076_741_662_1 * l - 3.307_711_591_3 * m + 0.230_969_929_2 * s) as f32,
        (-1.268_438_004_6 * l + 2.609_757_401_1 * m - 0.341_319_396_5 * s) as f32,
        (-0.004_196_086_3 * l - 0.703_418_614_7 * m + 1.707_614_701_0 * s) as f32,
    ]
}

#[test]
fn liquify_engine_identity_symmetry_reconstruct_selection_and_locks() {
    let w: u32 = 41;
    let h: u32 = 41;
    let base: Rgba32FImage = Rgba32FImage::from_fn(w, h, |x: u32, y: u32| {
        let dx: i32 = x as i32 - 20;
        let dy: i32 = y as i32 - 20;
        if dx * dx + dy * dy <= 25 {
            Rgba([0.95, 0.25, 0.15, 1.0])
        } else if dx.abs() <= 1 || dy.abs() <= 1 {
            Rgba([0.15, 0.85, 0.25, 1.0])
        } else {
            Rgba([0.1, 0.12, 0.18, 1.0])
        }
    });
    let mut id_doc: Document = Document::new(base.clone()).unwrap();
    let zero_stroke: LiquifyStroke = LiquifyStroke::new(
        vec![(12.0, 20.0), (28.0, 20.0)],
        LiquifyMode::ForwardWarp,
        10.0,
        0.5,
        0.0,
    );
    id_doc
        .edit(Edit::ApplyLiquify(
            vec![zero_stroke],
            ResampleFilter::Bicubic,
        ))
        .unwrap();
    assert_eq!(max_img_diff(id_doc.active_image(), &base), 0.0);
    let mut push_doc: Document = Document::new(base.clone()).unwrap();
    let warp_stroke: LiquifyStroke = LiquifyStroke::new(
        vec![(20.0, 20.0), (26.0, 20.0)],
        LiquifyMode::ForwardWarp,
        10.0,
        0.7,
        0.9,
    );
    push_doc
        .edit(Edit::ApplyLiquify(
            vec![warp_stroke.clone()],
            ResampleFilter::Bicubic,
        ))
        .unwrap();
    assert!(push_doc.active_image().get_pixel(26, 20).0[0] > 0.5);
    assert!(
        (push_doc.active_image().get_pixel(20, 26).0[0] - base.get_pixel(20, 26).0[0]).abs() < 0.25
    );
    let mut recon_doc: Document = Document::new(base.clone()).unwrap();
    let recon_stroke: LiquifyStroke = LiquifyStroke::new(
        vec![(20.0, 20.0), (26.0, 20.0)],
        LiquifyMode::Reconstruct,
        14.0,
        1.0,
        1.0,
    );
    recon_doc
        .edit(Edit::ApplyLiquify(
            vec![warp_stroke, recon_stroke],
            ResampleFilter::Bicubic,
        ))
        .unwrap();
    assert!(
        (recon_doc.active_image().get_pixel(22, 20).0[0] - base.get_pixel(22, 20).0[0]).abs()
            < 1.0e-5
    );
    assert!(
        max_img_diff(recon_doc.active_image(), &base)
            < max_img_diff(push_doc.active_image(), &base) * 0.25
    );
    let mut bloat_doc: Document = Document::new(base.clone()).unwrap();
    bloat_doc
        .edit(Edit::ApplyLiquify(
            vec![LiquifyStroke::new(
                vec![(20.0, 20.0)],
                LiquifyMode::Bloat,
                14.0,
                0.5,
                0.85,
            )],
            ResampleFilter::Bilinear,
        ))
        .unwrap();
    let mut pucker_doc: Document = Document::new(base.clone()).unwrap();
    pucker_doc
        .edit(Edit::ApplyLiquify(
            vec![LiquifyStroke::new(
                vec![(20.0, 20.0)],
                LiquifyMode::Pucker,
                14.0,
                0.5,
                0.85,
            )],
            ResampleFilter::Bilinear,
        ))
        .unwrap();
    let b_img: &Rgba32FImage = bloat_doc.active_image();
    let p_img: &Rgba32FImage = pucker_doc.active_image();
    assert!(b_img.get_pixel(26, 20).0[0] > base.get_pixel(26, 20).0[0] + 0.2);
    assert!(p_img.get_pixel(24, 20).0[0] < base.get_pixel(24, 20).0[0] - 0.2);
    for off in 1..15_u32 {
        for c in 0..4 {
            assert!(
                (b_img.get_pixel(20 - off, 20).0[c] - b_img.get_pixel(20 + off, 20).0[c]).abs()
                    < 1.0e-5
            );
            assert!(
                (b_img.get_pixel(20, 20 - off).0[c] - b_img.get_pixel(20, 20 + off).0[c]).abs()
                    < 1.0e-5
            );
            assert!(
                (p_img.get_pixel(20 - off, 20).0[c] - p_img.get_pixel(20 + off, 20).0[c]).abs()
                    < 1.0e-5
            );
        }
    }
    let mut cw_doc: Document = Document::new(base.clone()).unwrap();
    cw_doc
        .edit(Edit::ApplyLiquify(
            vec![LiquifyStroke::new(
                vec![(20.0, 20.0)],
                LiquifyMode::TwirlCw,
                15.0,
                0.4,
                0.8,
            )],
            ResampleFilter::Bicubic,
        ))
        .unwrap();
    let mut ccw_doc: Document = Document::new(base.clone()).unwrap();
    ccw_doc
        .edit(Edit::ApplyLiquify(
            vec![LiquifyStroke::new(
                vec![(20.0, 20.0)],
                LiquifyMode::TwirlCcw,
                15.0,
                0.4,
                0.8,
            )],
            ResampleFilter::Bicubic,
        ))
        .unwrap();
    for y in 6..35_u32 {
        for x in 6..35_u32 {
            let a: [f32; 4] = cw_doc.active_image().get_pixel(x, y).0;
            let b: [f32; 4] = ccw_doc.active_image().get_pixel(x, h - 1 - y).0;
            for c in 0..4 {
                assert!((a[c] - b[c]).abs() < 1.0e-4);
            }
        }
    }
    let mut sel_doc: Document = Document::new(base.clone()).unwrap();
    sel_doc.edit(Edit::Rect(0, 0, 20, 41)).unwrap();
    sel_doc
        .edit(Edit::ApplyLiquify(
            vec![LiquifyStroke::new(
                vec![(20.0, 20.0)],
                LiquifyMode::Bloat,
                14.0,
                0.5,
                0.8,
            )],
            ResampleFilter::Bicubic,
        ))
        .unwrap();
    for y in 0..h {
        for x in 20..w {
            assert_eq!(sel_doc.active_image().get_pixel(x, y), base.get_pixel(x, y));
        }
    }
    sel_doc.edit(Edit::SetLockPixels(true)).unwrap();
    assert!(
        sel_doc
            .edit(Edit::ApplyLiquify(
                vec![LiquifyStroke::new(
                    vec![(10.0, 10.0)],
                    LiquifyMode::Bloat,
                    5.0,
                    0.5,
                    0.5,
                )],
                ResampleFilter::Bilinear,
            ))
            .is_err()
    );
}

#[test]
fn frequency_separation_groups_low_and_high_with_exact_opaque_and_alpha_reconstruction() {
    let bg: Rgba32FImage = Rgba32FImage::from_pixel(32, 32, Rgba([0.1, 0.2, 0.5, 1.0]));
    let fg: Rgba32FImage = Rgba32FImage::from_fn(32, 32, |x: u32, y: u32| {
        let low: f32 = 0.25 + 0.4 * (x as f32 / 31.0);
        let detail: f32 = if (x + y).is_multiple_of(2) {
            0.12
        } else {
            -0.12
        };
        let alpha: f32 = if x < 4 && y < 4 {
            0.0
        } else if x < 16 {
            0.45
        } else {
            1.0
        };
        Rgba([low + detail, 0.4 + detail * 0.5, 0.35 - detail, alpha])
    });
    let mut doc: Document = Document::new(bg).unwrap();
    doc.edit(Edit::Add("Portrait".into(), fg)).unwrap();
    let before: Rgba32FImage = doc.render();
    doc.edit(Edit::FrequencySeparation(4)).unwrap();
    assert_eq!(doc.groups().len(), 1);
    assert_eq!(doc.groups()[0].get_name_ref(), "Frequency Separation");
    let gid: u32 = doc.groups()[0].get_id();
    assert_eq!(doc.layers().len(), 4);
    assert!(!doc.layers()[1].get_visible());
    assert_eq!(doc.layers()[2].get_name_ref(), "Low Frequency");
    assert_eq!(doc.layers()[2].get_blend(), Blend::Normal);
    assert_eq!(doc.layers()[2].get_group_id(), Some(gid));
    assert_eq!(doc.layers()[3].get_name_ref(), "High Frequency");
    assert_eq!(doc.layers()[3].get_blend(), Blend::LinearLight);
    assert_eq!(doc.layers()[3].get_group_id(), Some(gid));
    let after: Rgba32FImage = doc.render();
    let err: f32 = max_img_diff(&before, &after);
    assert!(err < 1.0e-4, "frequency separation max_err={err}");
    let encoded: Vec<u8> = doc.encode().unwrap();
    let reopened: Document = Document::decode(&encoded).unwrap();
    assert!(max_img_diff(&before, &reopened.render()) < 1.0e-4);
    assert!(doc.undo());
    assert_eq!(doc.groups().len(), 0);
    assert_eq!(doc.layers().len(), 2);
    assert!(doc.layers()[1].get_visible());
    assert_eq!(max_img_diff(&before, &doc.render()), 0.0);
    doc.edit(Edit::Toggle).unwrap();
    let hidden_before: Rgba32FImage = doc.render();
    doc.edit(Edit::FrequencySeparation(2)).unwrap();
    assert!(!doc.groups()[0].get_visible());
    assert_eq!(max_img_diff(&hidden_before, &doc.render()), 0.0);
}

#[test]
fn clone_stamp_and_healing_brush_strokes_alignment_spacing_poisson_and_locks() {
    let src_img: Rgba32FImage = Rgba32FImage::from_fn(64, 48, |x: u32, y: u32| {
        if x < 24 {
            let stripe: f32 = if (x + y).is_multiple_of(2) {
                0.08
            } else {
                -0.08
            };
            Rgba([0.25 + stripe, 0.20 + stripe, 0.30 + stripe, 1.0])
        } else {
            Rgba([0.75, 0.70, 0.65, 1.0])
        }
    });
    let mut non_aligned: Document = Document::new(src_img.clone()).unwrap();
    let cfg_non: StampStrokeConfig =
        StampStrokeConfig::new((10.0, 10.0), 4.0, 1.0, 1.0, 0.2, false, false);
    non_aligned
        .edit(Edit::CloneStampStroke(
            vec![vec![(36.0, 12.0)], vec![(52.0, 32.0)]],
            cfg_non,
        ))
        .unwrap();
    let p1: [f32; 4] = non_aligned.active_image().get_pixel(36, 12).0;
    let p2: [f32; 4] = non_aligned.active_image().get_pixel(52, 32).0;
    let s0: [f32; 4] = src_img.get_pixel(10, 10).0;
    for c in 0..3 {
        assert!((p1[c] - s0[c]).abs() < 1.0e-4);
        assert!((p2[c] - s0[c]).abs() < 1.0e-4);
    }
    let mut aligned_doc: Document = Document::new(src_img.clone()).unwrap();
    let cfg_aligned: StampStrokeConfig =
        StampStrokeConfig::new((10.0, 10.0), 4.0, 1.0, 1.0, 0.2, true, false);
    aligned_doc
        .edit(Edit::CloneStampStroke(
            vec![vec![(36.0, 12.0)], vec![(42.0, 12.0)]],
            cfg_aligned,
        ))
        .unwrap();
    let s_shifted: [f32; 4] = src_img.get_pixel(16, 10).0;
    let p_aligned: [f32; 4] = aligned_doc.active_image().get_pixel(42, 12).0;
    for c in 0..3 {
        assert!((p_aligned[c] - s_shifted[c]).abs() < 1.0e-4);
    }
    let mut spaced_doc: Document = Document::new(src_img.clone()).unwrap();
    let cfg_spaced: StampStrokeConfig =
        StampStrokeConfig::new((10.0, 10.0), 3.0, 1.0, 1.0, 1.8, false, false);
    spaced_doc
        .edit(Edit::CloneStampStroke(
            vec![vec![(30.0, 24.0), (54.0, 24.0)]],
            cfg_spaced,
        ))
        .unwrap();
    assert!((spaced_doc.active_image().get_pixel(30, 24).0[0] - s0[0]).abs() < 0.15);
    assert!((spaced_doc.active_image().get_pixel(35, 24).0[0] - 0.75).abs() < 1.0e-4);
    let mut heal_doc: Document = Document::new(src_img.clone()).unwrap();
    let cfg_heal: StampStrokeConfig =
        StampStrokeConfig::new((12.0, 24.0), 7.0, 0.85, 1.0, 0.25, true, false);
    heal_doc
        .edit(Edit::HealingBrushStroke(
            vec![vec![(44.0, 24.0), (50.0, 24.0)]],
            cfg_heal,
        ))
        .unwrap();
    let healed_img: &Rgba32FImage = heal_doc.active_image();
    let center_r: f32 = healed_img.get_pixel(47, 24).0[0];
    let neighbor_r: f32 = healed_img.get_pixel(48, 24).0[0];
    let rim_in: f32 = healed_img.get_pixel(38, 24).0[0];
    let rim_out: f32 = healed_img.get_pixel(36, 24).0[0];
    assert!((center_r - 0.75).abs() < 0.15, "center_r={center_r}");
    assert!((center_r - neighbor_r).abs() > 0.08, "texture lost");
    assert!((rim_in - rim_out).abs() < 0.12, "seam jump too large");
    heal_doc.edit(Edit::Rect(0, 0, 10, 10)).unwrap();
    let snap: Rgba32FImage = heal_doc.active_image().clone();
    heal_doc
        .edit(Edit::CloneStampStroke(vec![vec![(45.0, 24.0)]], cfg_non))
        .unwrap();
    assert_eq!(max_img_diff(heal_doc.active_image(), &snap), 0.0);
    heal_doc.edit(Edit::SetLockPixels(true)).unwrap();
    assert!(
        heal_doc
            .edit(Edit::HealingBrushStroke(vec![vec![(45.0, 24.0)]], cfg_heal,))
            .is_err()
    );
}

#[test]
fn gradient_fill_pro_oklab_linear_all_types_dither_and_layer_opaque_bounds() {
    let base: Rgba32FImage = Rgba32FImage::from_pixel(65, 33, Rgba([0.0; 4]));
    let stops: Vec<(f32, [f32; 4])> =
        vec![(0.0, [1.0, 0.0, 0.0, 1.0]), (1.0, [0.0, 1.0, 0.0, 1.0])];
    let mut lin_doc: Document = Document::new(base.clone()).unwrap();
    lin_doc
        .edit(Edit::GradientFillPro(
            GradientFillOptions::new(
                (0.5, 16.5),
                (64.5, 16.5),
                GradientType::Linear,
                stops.clone(),
                1.0,
                Blend::Normal,
            )
            .with_interpolation(GradientInterpolation::Linear)
            .with_dither(false),
        ))
        .unwrap();
    let mut ok_doc: Document = Document::new(base.clone()).unwrap();
    ok_doc
        .edit(Edit::GradientFillPro(
            GradientFillOptions::new(
                (0.5, 16.5),
                (64.5, 16.5),
                GradientType::Linear,
                stops.clone(),
                1.0,
                Blend::Normal,
            )
            .with_interpolation(GradientInterpolation::Oklab)
            .with_dither(false),
        ))
        .unwrap();
    let lin_mid: [f32; 4] = lin_doc.active_image().get_pixel(32, 16).0;
    let ok_mid: [f32; 4] = ok_doc.active_image().get_pixel(32, 16).0;
    let exp_ok: [f32; 3] = oracle_oklab_midpoint([1.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
    assert!((lin_mid[0] - 0.5).abs() < 1.0e-5 && (lin_mid[1] - 0.5).abs() < 1.0e-5);
    for c in 0..3 {
        assert!((ok_mid[c] - exp_ok[c]).abs() < 1.0e-4);
    }
    assert_eq!(
        ok_doc.active_image().get_pixel(0, 16).0,
        [1.0, 0.0, 0.0, 1.0]
    );
    assert_eq!(
        ok_doc.active_image().get_pixel(64, 16).0,
        [0.0, 1.0, 0.0, 1.0]
    );
    for kind in [
        GradientType::Radial,
        GradientType::Angle,
        GradientType::Reflected,
        GradientType::Diamond,
    ] {
        let mut g_doc: Document = Document::new(base.clone()).unwrap();
        g_doc
            .edit(Edit::GradientFillPro(
                GradientFillOptions::new(
                    (32.5, 16.5),
                    (52.5, 16.5),
                    kind,
                    stops.clone(),
                    1.0,
                    Blend::Normal,
                )
                .with_interpolation(GradientInterpolation::Oklab),
            ))
            .unwrap();
        assert!(
            g_doc
                .active_image()
                .as_raw()
                .iter()
                .all(|v: &f32| v.is_finite())
        );
        if kind == GradientType::Radial
            || kind == GradientType::Reflected
            || kind == GradientType::Diamond
        {
            assert!((g_doc.active_image().get_pixel(32, 16).0[0] - 1.0).abs() < 1.0e-4);
            assert!((g_doc.active_image().get_pixel(52, 16).0[1] - 1.0).abs() < 1.0e-4);
        }
    }
    let shallow: Vec<(f32, [f32; 4])> = vec![
        (0.0, [0.20, 0.20, 0.20, 1.0]),
        (1.0, [0.22, 0.22, 0.22, 1.0]),
    ];
    let mut plain_d: Document = Document::new(base.clone()).unwrap();
    plain_d
        .edit(Edit::GradientFillPro(GradientFillOptions::new(
            (0.5, 16.5),
            (64.5, 16.5),
            GradientType::Linear,
            shallow.clone(),
            1.0,
            Blend::Normal,
        )))
        .unwrap();
    let mut dither_d: Document = Document::new(base.clone()).unwrap();
    dither_d
        .edit(Edit::GradientFillPro(
            GradientFillOptions::new(
                (0.5, 16.5),
                (64.5, 16.5),
                GradientType::Linear,
                shallow,
                1.0,
                Blend::Normal,
            )
            .with_dither(true),
        ))
        .unwrap();
    let mut sum_diff: f64 = 0.0;
    let mut max_amp: f32 = 0.0;
    for (p, d) in plain_d
        .active_image()
        .as_raw()
        .as_chunks::<4>()
        .0
        .iter()
        .zip(dither_d.active_image().as_raw().as_chunks::<4>().0.iter())
    {
        let diff: f32 = d[0] - p[0];
        sum_diff += f64::from(diff);
        max_amp = max_amp.max(diff.abs());
    }
    let mean_diff: f64 = sum_diff / (65.0 * 33.0);
    assert!(mean_diff.abs() < 1.0e-3, "dither bias={mean_diff}");
    assert!(
        max_amp > 1.0e-4 && max_amp <= 1.0 / 255.0 + 1.0e-5,
        "max_amp={max_amp}"
    );
    let mut bbox_img: Rgba32FImage = Rgba32FImage::from_pixel(40, 30, Rgba([0.0; 4]));
    for y in 7..18 {
        for x in 13..32 {
            bbox_img.put_pixel(x, y, Rgba([0.5, 0.4, 0.3, 0.25]));
        }
    }
    let mut bdoc: Document =
        Document::new(Rgba32FImage::from_pixel(40, 30, Rgba([0.0; 4]))).unwrap();
    bdoc.edit(Edit::Add("Patch".into(), bbox_img)).unwrap();
    assert_eq!(bdoc.layer_opaque_bounds(0).unwrap(), None);
    assert_eq!(bdoc.layer_opaque_bounds(1).unwrap(), Some((13, 7, 19, 11)));
    assert!(bdoc.layer_opaque_bounds(2).is_err());
    bdoc.edit(Edit::Rect(15, 9, 6, 4)).unwrap();
    bdoc.edit(Edit::RevealSelection).unwrap();
    assert_eq!(bdoc.layer_opaque_bounds(1).unwrap(), Some((15, 9, 6, 4)));
    bdoc.edit(Edit::SetMaskDensity(0.5)).unwrap();
    assert_eq!(bdoc.layer_opaque_bounds(1).unwrap(), Some((13, 7, 19, 11)));
    bdoc.edit(Edit::SetMaskDensity(1.0)).unwrap();
    bdoc.edit(Edit::ToggleMask).unwrap();
    assert_eq!(bdoc.layer_opaque_bounds(1).unwrap(), Some((13, 7, 19, 11)));
    let mut single_px: Rgba32FImage = Rgba32FImage::from_pixel(40, 30, Rgba([0.0; 4]));
    single_px.put_pixel(39, 29, Rgba([1.0, 1.0, 1.0, 1.0e-4]));
    bdoc.edit(Edit::Add("Corner".into(), single_px)).unwrap();
    assert_eq!(bdoc.layer_opaque_bounds(2).unwrap(), Some((39, 29, 1, 1)));
}

#[test]
fn wave4_exhaustive_edge_dims_and_extreme_hdr_fuzz() {
    let shapes: [(u32, u32); 4] = [(1, 1), (1, 32), (32, 1), (16, 16)];
    for (w, h) in shapes {
        let hdr: Rgba32FImage = Rgba32FImage::from_fn(w, h, |x: u32, y: u32| {
            if (x + y).is_multiple_of(2) {
                Rgba([3.0e38, -3.0e38, 1.0e6, 1.0])
            } else {
                Rgba([-2.0e38, 3.0e38, 0.5, 0.5])
            }
        });
        let mut doc: Document = Document::new(hdr).unwrap();
        let cx: f32 = (w - 1) as f32 * 0.5;
        let cy: f32 = (h - 1) as f32 * 0.5;
        for mode in [
            LiquifyMode::ForwardWarp,
            LiquifyMode::Bloat,
            LiquifyMode::Pucker,
            LiquifyMode::TwirlCw,
            LiquifyMode::TwirlCcw,
            LiquifyMode::Reconstruct,
        ] {
            doc.edit(Edit::ApplyLiquify(
                vec![LiquifyStroke::new(
                    vec![(cx, cy), (cx + 1.0, cy + 1.0)],
                    mode,
                    4.0,
                    0.5,
                    0.8,
                )],
                ResampleFilter::Bicubic,
            ))
            .unwrap();
            assert!(doc.render().as_raw().iter().all(|v: &f32| v.is_finite()));
        }
        let cfg: StampStrokeConfig =
            StampStrokeConfig::new((0.0, 0.0), 3.0, 0.5, 0.8, 0.4, false, false);
        doc.edit(Edit::CloneStampStroke(vec![vec![(cx, cy)]], cfg))
            .unwrap();
        assert!(doc.render().as_raw().iter().all(|v: &f32| v.is_finite()));
        doc.edit(Edit::HealingBrushStroke(vec![vec![(cx, cy)]], cfg))
            .unwrap();
        assert!(doc.render().as_raw().iter().all(|v: &f32| v.is_finite()));
        doc.edit(Edit::GradientFillPro(
            GradientFillOptions::new(
                (0.0, 0.0),
                (w as f32, h as f32),
                GradientType::Diamond,
                vec![
                    (0.0, [3.0e38, 0.0, 1.0e6, 1.0]),
                    (1.0, [0.0, 3.0e38, 0.5, 1.0]),
                ],
                0.75,
                Blend::Screen,
            )
            .with_interpolation(GradientInterpolation::Oklab)
            .with_dither(true),
        ))
        .unwrap();
        assert!(doc.render().as_raw().iter().all(|v: &f32| v.is_finite()));
        doc.edit(Edit::FrequencySeparation(2)).unwrap();
        assert!(doc.render().as_raw().iter().all(|v: &f32| v.is_finite()));
        assert!(doc.layer_opaque_bounds(0).unwrap().is_some());
    }
    let mut bad_doc: Document =
        Document::new(Rgba32FImage::from_pixel(8, 8, Rgba([0.5; 4]))).unwrap();
    assert!(
        bad_doc
            .edit(Edit::ApplyLiquify(
                vec![LiquifyStroke::new(
                    vec![(f32::NAN, 1.0)],
                    LiquifyMode::ForwardWarp,
                    4.0,
                    0.5,
                    0.5,
                )],
                ResampleFilter::Bicubic,
            ))
            .is_err()
    );
    assert!(
        bad_doc
            .edit(Edit::CloneStampStroke(
                vec![vec![(2.0, 2.0)]],
                StampStrokeConfig::new((f32::INFINITY, 0.0), 3.0, 0.5, 1.0, 0.2, true, false),
            ))
            .is_err()
    );
    assert!(
        bad_doc
            .edit(Edit::GradientFillPro(
                GradientFillOptions::new(
                    (1.0, 1.0),
                    (1.0, 1.0),
                    GradientType::Linear,
                    vec![(0.0, [0.0; 4]), (1.0, [1.0; 4])],
                    1.0,
                    Blend::Normal,
                )
                .with_interpolation(GradientInterpolation::Oklab),
            ))
            .is_err()
    );
    bad_doc
        .edit(Edit::ApplyLiquify(
            vec![LiquifyStroke::new(
                vec![(0.0, 0.0), (1.0e9, 0.0)],
                LiquifyMode::ForwardWarp,
                4.0,
                0.5,
                0.8,
            )],
            ResampleFilter::Bicubic,
        ))
        .unwrap();
    bad_doc
        .edit(Edit::CloneStampStroke(
            vec![vec![(0.0, 0.0), (1.0e9, 0.0)]],
            StampStrokeConfig::new((2.0, 2.0), 2.0, 0.5, 0.8, 0.1, true, false),
        ))
        .unwrap();
    bad_doc
        .edit(Edit::HealingBrushStroke(
            vec![vec![(0.0, 0.0), (1.0e9, 0.0)]],
            StampStrokeConfig::new((2.0, 2.0), 2.0, 0.5, 0.8, 0.1, true, false),
        ))
        .unwrap();
    assert!(
        bad_doc
            .render()
            .as_raw()
            .iter()
            .all(|v: &f32| v.is_finite())
    );
}

#[test]
fn perf_benchmark_wave4_liquify_freq_sep_healing_and_opaque_bounds() {
    let (w, h): (u32, u32) = if cfg!(debug_assertions) {
        (128, 128)
    } else {
        (2048, 2048)
    };
    let img: Rgba32FImage = Rgba32FImage::from_fn(w, h, |x: u32, y: u32| {
        let f: f32 = ((x ^ y) & 15) as f32 / 15.0;
        Rgba([0.2 + 0.5 * f, 0.3 + 0.3 * f, 0.4, 1.0])
    });
    let mut liq_doc: Document = Document::new(img).unwrap();
    let stroke: LiquifyStroke = LiquifyStroke::new(
        vec![
            (w as f32 * 0.45, h as f32 * 0.5),
            (w as f32 * 0.55, h as f32 * 0.5),
        ],
        LiquifyMode::ForwardWarp,
        if cfg!(debug_assertions) { 16.0 } else { 64.0 },
        0.6,
        0.85,
    );
    liq_doc
        .edit(Edit::ApplyLiquify(
            vec![stroke.clone()],
            ResampleFilter::Bicubic,
        ))
        .unwrap();
    let t0: Instant = Instant::now();
    liq_doc
        .edit(Edit::ApplyLiquify(vec![stroke], ResampleFilter::Bicubic))
        .unwrap();
    let liq_ms: f64 = t0.elapsed().as_secs_f64() * 1000.0;
    let t1: Instant = Instant::now();
    let bbox: Option<(u32, u32, u32, u32)> = liq_doc.layer_opaque_bounds(0).unwrap();
    let bbox_ms: f64 = t1.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(bbox, Some((0, 0, w, h)));
    let (fw, fh): (u32, u32) = if cfg!(debug_assertions) {
        (64, 64)
    } else {
        (1024, 1024)
    };
    let mut doc_1k: Document =
        Document::new(Rgba32FImage::from_pixel(fw, fh, Rgba([0.4, 0.5, 0.6, 1.0]))).unwrap();
    let stroke_1k: LiquifyStroke = LiquifyStroke::new(
        vec![
            (fw as f32 * 0.4, fh as f32 * 0.5),
            (fw as f32 * 0.6, fh as f32 * 0.5),
        ],
        LiquifyMode::ForwardWarp,
        if cfg!(debug_assertions) { 12.0 } else { 48.0 },
        0.6,
        0.85,
    );
    doc_1k
        .edit(Edit::ApplyLiquify(
            vec![stroke_1k.clone()],
            ResampleFilter::Bicubic,
        ))
        .unwrap();
    let t_liq1k: Instant = Instant::now();
    doc_1k
        .edit(Edit::ApplyLiquify(vec![stroke_1k], ResampleFilter::Bicubic))
        .unwrap();
    let liq_1k_ms: f64 = t_liq1k.elapsed().as_secs_f64() * 1000.0;
    let mut fs_doc: Document =
        Document::new(Rgba32FImage::from_pixel(fw, fh, Rgba([0.4, 0.5, 0.6, 1.0]))).unwrap();
    let t2: Instant = Instant::now();
    fs_doc.edit(Edit::FrequencySeparation(8)).unwrap();
    let fs_ms: f64 = t2.elapsed().as_secs_f64() * 1000.0;
    let t3: Instant = Instant::now();
    fs_doc
        .edit(Edit::HealingBrushStroke(
            vec![vec![(32.0, 32.0), (56.0, 32.0)]],
            StampStrokeConfig::new((16.0, 16.0), 12.0, 0.8, 1.0, 0.25, true, false),
        ))
        .unwrap();
    let heal_ms: f64 = t3.elapsed().as_secs_f64() * 1000.0;
    println!(
        "[ps-engine w4 bench] liquify_1k({fw}x{fh})={liq_1k_ms:.2}ms liquify_2k({w}x{h})={liq_ms:.2}ms opaque_bounds({w}x{h})={bbox_ms:.3}ms freq_sep({fw}x{fh},r8)={fs_ms:.2}ms heal_stroke={heal_ms:.2}ms"
    );
}

#[test]
fn clone_and_heal_strokes_on_transparent_layer_preserve_straight_alpha_without_dark_fringe() {
    let bg_color: [f32; 4] = [1.0, 0.2, 0.1, 1.0];
    let bg: Rgba32FImage = Rgba32FImage::from_pixel(48, 48, Rgba(bg_color));
    let blank: Rgba32FImage = Rgba32FImage::from_pixel(48, 48, Rgba([0.0; 4]));
    let hidden_rgb: Rgba32FImage = Rgba32FImage::from_pixel(48, 48, Rgba([0.0, 0.0, 1.0, 0.0]));
    let cases: [(f32, f32, bool); 4] = [
        (1.0, 0.5, false),
        (0.0, 1.0, false),
        (1.0, 0.5, true),
        (0.0, 1.0, true),
    ];
    for (hardness, opacity, is_heal) in cases {
        for retouch_seed in [&blank, &hidden_rgb] {
            let mut doc: Document = Document::new(bg.clone()).unwrap();
            doc.edit(Edit::Add("Retouch".into(), retouch_seed.clone()))
                .unwrap();
            let cfg: StampStrokeConfig =
                StampStrokeConfig::new((12.0, 24.0), 8.0, hardness, opacity, 0.2, true, true);
            let edit: Edit = if is_heal {
                Edit::HealingBrushStroke(vec![vec![(28.0, 24.0), (34.0, 24.0)]], cfg)
            } else {
                Edit::CloneStampStroke(vec![vec![(28.0, 24.0), (34.0, 24.0)]], cfg)
            };
            doc.edit(edit).unwrap();
            let retouch_px: [f32; 4] = doc.active_image().get_pixel(28, 24).0;
            assert!(retouch_px[3] > 0.45, "retouch alpha missing");
            for c in 0..3 {
                assert!(
                    (retouch_px[c] - bg_color[c]).abs() < 1.0e-4,
                    "straight RGB darkened: got={} expected={}",
                    retouch_px[c],
                    bg_color[c]
                );
            }
            let rendered: Rgba32FImage = doc.render();
            let max_err: f32 = max_img_diff(&rendered, &bg);
            assert!(max_err < 1.0e-4, "composite dark fringe max_err={max_err}");
        }
    }
    let semi_dst_color: [f32; 4] = [0.0, 0.8, 0.4, 0.5];
    let mut semi_doc: Document = Document::new(bg.clone()).unwrap();
    semi_doc
        .edit(Edit::Add(
            "Semi".into(),
            Rgba32FImage::from_pixel(48, 48, Rgba(semi_dst_color)),
        ))
        .unwrap();
    semi_doc
        .edit(Edit::CloneStampStroke(
            vec![vec![(28.0, 24.0)]],
            StampStrokeConfig::new((12.0, 24.0), 6.0, 1.0, 0.5, 0.25, true, true),
        ))
        .unwrap();
    let expected_src: [f32; 4] = [0.5, 0.5, 0.25, 1.0];
    let sa: f32 = 0.5;
    let da_inv: f32 = 0.5 * (1.0 - sa);
    let out_a: f32 = sa + da_inv;
    let semi_px: [f32; 4] = semi_doc.active_image().get_pixel(28, 24).0;
    assert!((semi_px[3] - out_a).abs() < 1.0e-4);
    for c in 0..3 {
        let exp_c: f32 = (expected_src[c] * sa + semi_dst_color[c] * da_inv) / out_a;
        assert!(
            (semi_px[c] - exp_c).abs() < 1.0e-4,
            "source-over mismatch c={c}: got={} exp={exp_c}",
            semi_px[c]
        );
    }
    let mut lock_doc: Document = Document::new(bg).unwrap();
    lock_doc
        .edit(Edit::Add("Locked".into(), blank.clone()))
        .unwrap();
    lock_doc.edit(Edit::SetLockAlpha(true)).unwrap();
    lock_doc
        .edit(Edit::CloneStampStroke(
            vec![vec![(28.0, 24.0)]],
            StampStrokeConfig::new((12.0, 24.0), 6.0, 1.0, 0.5, 0.25, true, true),
        ))
        .unwrap();
    assert_eq!(lock_doc.active_image().get_pixel(28, 24).0, [0.0; 4]);
    let split_bg: Rgba32FImage = Rgba32FImage::from_fn(48, 48, |x: u32, _y: u32| {
        if x < 24 {
            Rgba([0.2, 0.2, 0.2, 1.0])
        } else {
            Rgba([0.8, 0.8, 0.8, 1.0])
        }
    });
    let mut heal_doc: Document = Document::new(split_bg.clone()).unwrap();
    heal_doc.edit(Edit::Add("Retouch".into(), blank)).unwrap();
    heal_doc
        .edit(Edit::HealingBrushStroke(
            vec![vec![(36.0, 24.0)]],
            StampStrokeConfig::new((12.0, 24.0), 6.0, 0.5, 0.8, 0.25, true, true),
        ))
        .unwrap();
    let healed_px: [f32; 4] = heal_doc.active_image().get_pixel(36, 24).0;
    assert!(healed_px[3] > 0.75);
    for ch in healed_px.iter().take(3) {
        assert!((*ch - 0.8).abs() < 1.0e-3);
    }
    assert!(max_img_diff(&heal_doc.render(), &split_bg) < 1.0e-3);
}

#[test]
fn liquify_bicubic_unpremultiplies_by_unclamped_alpha_without_edge_halo() {
    let solid: [f32; 4] = [0.8, 0.4, 0.2, 1.0];
    let img: Rgba32FImage = Rgba32FImage::from_fn(48, 48, |x: u32, y: u32| {
        if (12..36).contains(&x) && (12..36).contains(&y) {
            Rgba(solid)
        } else {
            Rgba([0.0; 4])
        }
    });
    for filter in [
        ResampleFilter::Bilinear,
        ResampleFilter::Bicubic,
        ResampleFilter::Lanczos3,
    ] {
        let mut doc: Document = Document::new(img.clone()).unwrap();
        doc.edit(Edit::ApplyLiquify(
            vec![LiquifyStroke::new(
                vec![(24.0, 24.0), (30.0, 24.0)],
                LiquifyMode::ForwardWarp,
                14.0,
                0.7,
                0.85,
            )],
            filter,
        ))
        .unwrap();
        let mut max_rgb_dev: f32 = 0.0;
        for px in doc.active_image().pixels() {
            assert!((0.0..=1.0).contains(&px.0[3]));
            if px.0[3] > 1.0e-3 {
                for c in 0..3 {
                    max_rgb_dev = max_rgb_dev.max((px.0[c] - solid[c]).abs());
                }
            }
        }
        assert!(
            max_rgb_dev < 1.0e-4,
            "edge halo filter={filter:?} max_rgb_dev={max_rgb_dev}"
        );
    }
}
