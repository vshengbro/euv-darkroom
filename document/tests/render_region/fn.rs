use super::*;

#[test]
fn render_region_matches_full_render_across_complex_stack_and_rejects_invalid_bounds() {
    let base: Rgba32FImage = Rgba32FImage::from_fn(40, 32, |x: u32, y: u32| {
        Rgba([
            (x as f32 + 1.0) / 40.0,
            (y as f32 + 1.0) / 32.0,
            ((x * 3 + y * 5) % 29) as f32 / 29.0,
            1.0,
        ])
    });
    let mid: Rgba32FImage = Rgba32FImage::from_fn(40, 32, |x: u32, y: u32| {
        if (8..30).contains(&x) && (6..24).contains(&y) {
            Rgba([0.8, 0.3, 0.1, 0.85])
        } else {
            Rgba([0.0, 0.0, 0.0, 0.0])
        }
    });
    let top: Rgba32FImage = Rgba32FImage::from_fn(40, 32, |x: u32, y: u32| {
        Rgba([
            0.2,
            0.7,
            0.9,
            if (x + y).is_multiple_of(3) { 0.7 } else { 0.3 },
        ])
    });
    let mut doc: Document = Document::new(base).unwrap();
    doc.edit(Edit::Add("Mid".into(), mid)).unwrap();
    doc.edit(Edit::Blend(Blend::Multiply)).unwrap();
    doc.edit(Edit::Opacity(0.8)).unwrap();
    doc.edit(Edit::SetLayerStyle(Some(LayerStyle::with_drop_shadow(
        3,
        2,
        4,
        [0.0, 0.0, 0.0, 0.6],
    ))))
    .unwrap();
    doc.edit(Edit::Add("Top".into(), top)).unwrap();
    doc.edit(Edit::ToggleClipping).unwrap();
    doc.edit(Edit::Blend(Blend::Screen)).unwrap();
    doc.edit(Edit::AddAdjustment(
        "Exp".into(),
        LayerAdjustment::Exposure {
            exposure: 0.4,
            offset: 0.02,
            gamma: 1.1,
        },
    ))
    .unwrap();
    assert!(doc.render_region(0, 0, 0, 10).is_err());
    assert!(doc.render_region(0, 0, 10, 0).is_err());
    assert!(doc.render_region(35, 0, 10, 10).is_err());
    assert!(doc.render_region(0, 30, 10, 5).is_err());
    let full: Rgba32FImage = doc.render();
    for (rx, ry, rw, rh) in [
        (0, 0, 1, 1),
        (5, 3, 19, 13),
        (20, 15, 20, 17),
        (0, 0, 40, 32),
    ] {
        let region: Rgba32FImage = doc.render_region(rx, ry, rw, rh).unwrap();
        assert_eq!(region.dimensions(), (rw, rh));
        for py in 0..rh {
            for px in 0..rw {
                let a: [f32; 4] = region.get_pixel(px, py).0;
                let b: [f32; 4] = full.get_pixel(rx + px, ry + py).0;
                for c in 0..4 {
                    assert!(
                        (a[c] - b[c]).abs() < 1.0e-3,
                        "mismatch at ({}, {}) ch {c}: region={} full={}",
                        rx + px,
                        ry + py,
                        a[c],
                        b[c]
                    );
                }
            }
        }
    }
}

#[test]
fn render_region_matches_full_render_with_feathered_mask_and_offset_style_and_clipping() {
    let base: Rgba32FImage = Rgba32FImage::from_pixel(256, 256, Rgba([0.8, 0.8, 0.8, 1.0]));
    let top: Rgba32FImage = Rgba32FImage::from_pixel(256, 256, Rgba([0.2, 0.4, 0.9, 1.0]));
    let mut doc: Document = Document::new(base.clone()).unwrap();
    doc.edit(Edit::Add("MaskedStyled".into(), top.clone()))
        .unwrap();
    doc.edit(Edit::Rect(0, 0, 80, 256)).unwrap();
    doc.edit(Edit::RevealSelection).unwrap();
    doc.edit(Edit::SetMaskFeather(40.0)).unwrap();
    doc.edit(Edit::SetLayerStyle(Some(LayerStyle::with_drop_shadow(
        40,
        0,
        8,
        [0.0, 0.0, 0.0, 0.8],
    ))))
    .unwrap();
    let full: Rgba32FImage = doc.render();
    let reg: Rgba32FImage = doc.render_region(165, 100, 32, 32).unwrap();
    let mut max_diff: f32 = 0.0;
    for y in 0..32 {
        for x in 0..32 {
            let a: [f32; 4] = reg.get_pixel(x, y).0;
            let b: [f32; 4] = full.get_pixel(165 + x, 100 + y).0;
            for c in 0..4 {
                max_diff = max_diff.max((a[c] - b[c]).abs());
            }
        }
    }
    assert!(max_diff < 1.0e-3, "feathered+style max_diff={max_diff}");
    let mut clip_doc: Document = Document::new(base).unwrap();
    clip_doc
        .edit(Edit::Add("Base".into(), top.clone()))
        .unwrap();
    clip_doc.edit(Edit::Rect(0, 0, 80, 256)).unwrap();
    clip_doc.edit(Edit::RevealSelection).unwrap();
    clip_doc.edit(Edit::SetMaskFeather(30.0)).unwrap();
    clip_doc.edit(Edit::Add("Clipped".into(), top)).unwrap();
    clip_doc.edit(Edit::ToggleClipping).unwrap();
    clip_doc
        .edit(Edit::SetLayerStyle(Some(LayerStyle::with_drop_shadow(
            35,
            0,
            6,
            [0.0, 0.0, 0.0, 0.8],
        ))))
        .unwrap();
    let clip_full: Rgba32FImage = clip_doc.render();
    let clip_reg: Rgba32FImage = clip_doc.render_region(140, 100, 32, 32).unwrap();
    let mut clip_diff: f32 = 0.0;
    for y in 0..32 {
        for x in 0..32 {
            let a: [f32; 4] = clip_reg.get_pixel(x, y).0;
            let b: [f32; 4] = clip_full.get_pixel(140 + x, 100 + y).0;
            for c in 0..4 {
                clip_diff = clip_diff.max((a[c] - b[c]).abs());
            }
        }
    }
    assert!(
        clip_diff < 1.0e-3,
        "clipped feather+style max_diff={clip_diff}"
    );
}

#[test]
fn perf_benchmark_render_region_o1_styles_and_poisson_heal() {
    let (w4k, h4k): (u32, u32) = if cfg!(debug_assertions) {
        (512, 288)
    } else {
        (3840, 2160)
    };
    let base: Rgba32FImage = Rgba32FImage::from_pixel(w4k, h4k, Rgba([0.3, 0.4, 0.5, 1.0]));
    let l2: Rgba32FImage = Rgba32FImage::from_pixel(w4k, h4k, Rgba([0.7, 0.2, 0.1, 0.5]));
    let l3: Rgba32FImage = Rgba32FImage::from_pixel(w4k, h4k, Rgba([0.1, 0.8, 0.3, 0.4]));
    let l4: Rgba32FImage = Rgba32FImage::from_pixel(w4k, h4k, Rgba([0.2, 0.3, 0.9, 0.3]));
    let doc4k: Document = Document::from_layers(vec![
        Layer::new("L1".into(), true, 1.0, Blend::Normal, base).unwrap(),
        Layer::new("L2".into(), true, 0.8, Blend::Normal, l2).unwrap(),
        Layer::new("L3".into(), true, 0.6, Blend::Normal, l3).unwrap(),
        Layer::new("L4".into(), true, 0.5, Blend::Normal, l4).unwrap(),
    ])
    .unwrap();
    let full4k: Rgba32FImage = doc4k.render();
    let tile256: Rgba32FImage = doc4k.render_region(128, 16, 256, 256).unwrap();
    assert_eq!(tile256.get_pixel(10, 10), full4k.get_pixel(138, 26));
    let runs: usize = if cfg!(debug_assertions) { 1 } else { 5 };
    let mut full4k_samples: Vec<f64> = Vec::with_capacity(runs);
    let mut tile256_samples: Vec<f64> = Vec::with_capacity(runs);
    for _ in 0..runs {
        let t0: Instant = Instant::now();
        let _: Rgba32FImage = doc4k.render();
        full4k_samples.push(t0.elapsed().as_secs_f64() * 1000.0);
        let t1: Instant = Instant::now();
        let _: Rgba32FImage = doc4k.render_region(128, 16, 256, 256).unwrap();
        tile256_samples.push(t1.elapsed().as_secs_f64() * 1000.0);
    }
    full4k_samples.sort_by(|a: &f64, b: &f64| a.total_cmp(b));
    tile256_samples.sort_by(|a: &f64, b: &f64| a.total_cmp(b));
    let full4k_ms: f64 = full4k_samples[runs / 2];
    let tile256_ms: f64 = tile256_samples[runs / 2];
    let (w2k, h2k): (u32, u32) = if cfg!(debug_assertions) {
        (256, 144)
    } else {
        (1920, 1080)
    };
    let styled_base: Rgba32FImage = Rgba32FImage::from_fn(w2k, h2k, |x: u32, y: u32| {
        if x > w2k / 4 && x < w2k * 3 / 4 && y > h2k / 4 && y < h2k * 3 / 4 {
            Rgba([0.4, 0.5, 0.6, 1.0])
        } else {
            Rgba([0.0, 0.0, 0.0, 0.0])
        }
    });
    let mut doc_style: Document = Document::new(styled_base).unwrap();
    doc_style.edit(Edit::Rect(0, 0, w2k / 2, h2k)).unwrap();
    doc_style.edit(Edit::RevealSelection).unwrap();
    doc_style
        .edit(Edit::SetLayerStyle(Some(LayerStyle::with_drop_shadow(
            6,
            6,
            16,
            [0.0, 0.0, 0.0, 0.7],
        ))))
        .unwrap();
    doc_style
        .edit(Edit::AddAdjustment(
            "Exp".into(),
            LayerAdjustment::Exposure {
                exposure: 0.5,
                offset: 0.0,
                gamma: 1.0,
            },
        ))
        .unwrap();
    let _: Rgba32FImage = doc_style.render();
    let mut r16_samples: Vec<f64> = Vec::with_capacity(runs);
    for _ in 0..runs {
        let ts0: Instant = Instant::now();
        let _: Rgba32FImage = doc_style.render();
        r16_samples.push(ts0.elapsed().as_secs_f64() * 1000.0);
    }
    r16_samples.sort_by(|a: &f64, b: &f64| a.total_cmp(b));
    let style_r16_ms: f64 = r16_samples[runs / 2];
    doc_style.edit(Edit::Select(0)).unwrap();
    doc_style
        .edit(Edit::SetLayerStyle(Some(LayerStyle::with_drop_shadow(
            6,
            6,
            64,
            [0.0, 0.0, 0.0, 0.7],
        ))))
        .unwrap();
    let _: Rgba32FImage = doc_style.render();
    let mut r64_samples: Vec<f64> = Vec::with_capacity(runs);
    for _ in 0..runs {
        let ts1: Instant = Instant::now();
        let _: Rgba32FImage = doc_style.render();
        r64_samples.push(ts1.elapsed().as_secs_f64() * 1000.0);
    }
    r64_samples.sort_by(|a: &f64, b: &f64| a.total_cmp(b));
    let style_r64_ms: f64 = r64_samples[runs / 2];
    let mut doc_sel: Document = Document::new(Rgba32FImage::from_pixel(
        w2k,
        h2k,
        Rgba([0.3, 0.4, 0.5, 1.0]),
    ))
    .unwrap();
    doc_sel
        .edit(Edit::Rect(w2k / 4, h2k / 4, w2k / 2, h2k / 2))
        .unwrap();
    let te0: Instant = Instant::now();
    doc_sel.edit(Edit::EdgeRefineSelection(8, 0.01)).unwrap();
    let edge_refine_ms: f64 = te0.elapsed().as_secs_f64() * 1000.0;
    let tf0: Instant = Instant::now();
    doc_sel.edit(Edit::Feather(12.0)).unwrap();
    let feather_ms: f64 = tf0.elapsed().as_secs_f64() * 1000.0;
    let heal_img: Rgba32FImage = Rgba32FImage::from_fn(128, 128, |x: u32, y: u32| {
        Rgba([x as f32 / 128.0, y as f32 / 128.0, 0.4, 1.0])
    });
    let mut doc_heal: Document = Document::new(heal_img).unwrap();
    let th0: Instant = Instant::now();
    doc_heal
        .edit(Edit::HealBrush(
            (32, 64),
            vec![(88, 64)],
            20.0,
            0.8,
            1.0,
            false,
        ))
        .unwrap();
    let heal_ms: f64 = th0.elapsed().as_secs_f64() * 1000.0;
    doc_heal.edit(Edit::Rect(48, 48, 24, 24)).unwrap();
    let tc0: Instant = Instant::now();
    doc_heal.edit(Edit::ContentAwareFill).unwrap();
    let caf_ms: f64 = tc0.elapsed().as_secs_f64() * 1000.0;
    println!(
        "[ps-engine perf] 4K_4L={full4k_ms:.2}ms region256={tile256_ms:.3}ms speedup={:.1}x | 2K_style_r16={style_r16_ms:.2}ms 2K_style_r64={style_r64_ms:.2}ms | 2K_edge_r8={edge_refine_ms:.2}ms 2K_feather12={feather_ms:.2}ms | poisson_heal_r20={heal_ms:.2}ms patchmatch_caf_24x24={caf_ms:.2}ms",
        full4k_ms / tile256_ms.max(1.0e-4)
    );
    if !cfg!(debug_assertions) {
        assert!(full4k_ms > tile256_ms);
        assert!(tile256_ms < 25.0);
        assert!(style_r64_ms < style_r16_ms * 5.0 + 25.0);
    }
}
