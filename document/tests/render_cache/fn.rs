use super::*;

fn max_rgba_diff(a: &Rgba32FImage, b: &Rgba32FImage) -> f32 {
    assert_eq!(a.dimensions(), b.dimensions());
    let mut max_d: f32 = 0.0;
    for (&x, &y) in a.as_raw().iter().zip(b.as_raw().iter()) {
        max_d = max_d.max((x - y).abs());
    }
    max_d
}

fn build_styled_vector_text_doc(w: u32, h: u32) -> Document {
    let bg: Rgba32FImage = Rgba32FImage::from_fn(w, h, |x: u32, y: u32| {
        Rgba([
            x as f32 / w.max(1) as f32 * 0.5,
            y as f32 / h.max(1) as f32 * 0.5,
            0.25,
            1.0,
        ])
    });
    let mut doc: Document = Document::new(bg).unwrap();
    let cx: f32 = w as f32 * 0.45;
    let cy: f32 = h as f32 * 0.48;
    let rx: f32 = w as f32 * 0.22;
    let ry: f32 = h as f32 * 0.22;
    let shape: ShapeLayer = ShapeLayer::from_path(
        VectorPath::ellipse(cx, cy, rx, ry),
        Some([0.85, 0.3, 0.15, 1.0]),
        Some([1.0, 0.9, 0.7, 1.0]),
        4.0,
    );
    doc.edit(Edit::AddShapeLayer("Badge".into(), shape))
        .unwrap();
    let mut vm: VectorMask = VectorMask::from_path(VectorPath::rect(
        w as f32 * 0.15,
        h as f32 * 0.15,
        w as f32 * 0.7,
        h as f32 * 0.7,
    ));
    vm.set_feather(if w >= 1024 { 12.0 } else { 4.0 });
    doc.edit(Edit::SetVectorMask(Some(vm))).unwrap();
    let mut st: LayerStyle = LayerStyle::default();
    let sh_r: u32 = if w >= 1024 { 24 } else { 6 };
    let gl_r: u32 = if w >= 1024 { 16 } else { 4 };
    let bv_r: u32 = if w >= 1024 { 8 } else { 3 };
    st.set_drop_shadow(Some(DropShadowStyle::new(6, 6, sh_r, [0.0, 0.0, 0.0, 0.7])));
    st.set_outer_glow(Some(GlowStyle::new(gl_r, 1.2, [1.0, 0.85, 0.4, 0.55])));
    st.set_bevel_emboss(Some(BevelEmbossStyle::inner_bevel(
        1.5,
        bv_r,
        [1.0, 1.0, 1.0, 0.5],
        [0.0, 0.0, 0.0, 0.5],
    )));
    st.set_stroke(Some(StrokeStyle::new(
        3,
        [1.0, 1.0, 1.0, 0.9],
        StrokePosition::Outside,
    )));
    doc.edit(Edit::SetLayerStyle(Some(st))).unwrap();
    let txt: TextLayerData = TextLayerData::simple(
        "DARKROOM".into(),
        (w as f32 * 0.18, h as f32 * 0.18),
        if w >= 1024 { 96.0 } else { 20.0 },
        [0.95, 0.95, 1.0, 1.0],
    );
    doc.edit(Edit::AddTextLayer("Title".into(), txt)).unwrap();
    let mut txt_st: LayerStyle = LayerStyle::default();
    txt_st.set_drop_shadow(Some(DropShadowStyle::new(
        3,
        3,
        if w >= 1024 { 12 } else { 3 },
        [0.0, 0.0, 0.0, 0.8],
    )));
    doc.edit(Edit::SetLayerStyle(Some(txt_st))).unwrap();
    let top: Rgba32FImage = Rgba32FImage::from_pixel(w, h, Rgba([0.9, 0.65, 0.25, 0.35]));
    doc.edit(Edit::Add("Tint".into(), top)).unwrap();
    doc
}

#[test]
fn revision_cache_matches_uncached_bit_exact_across_edits_styles_and_regions() {
    let _guard: MutexGuard<'_, ()> = CACHE_TEST_LOCK.lock().unwrap();
    Document::clear_render_cache();
    let mut doc: Document = build_styled_vector_text_doc(96, 96);
    let cold_full: Rgba32FImage = doc.render();
    let warm_full: Rgba32FImage = doc.render();
    assert_eq!(max_rgba_diff(&cold_full, &warm_full), 0.0);
    let tile_warm: Rgba32FImage = doc.render_region(16, 20, 48, 44).unwrap();
    Document::clear_render_cache();
    let tile_cold: Rgba32FImage = doc.render_region(16, 20, 48, 44).unwrap();
    assert_eq!(max_rgba_diff(&tile_warm, &tile_cold), 0.0);
    let _: Rgba32FImage = doc.render();
    doc.edit(Edit::Opacity(0.55)).unwrap();
    let warm_op: Rgba32FImage = doc.render();
    Document::clear_render_cache();
    let cold_op: Rgba32FImage = doc.render();
    assert_eq!(max_rgba_diff(&warm_op, &cold_op), 0.0);
    doc.edit(Edit::Blend(Blend::Screen)).unwrap();
    let warm_blend: Rgba32FImage = doc.render();
    Document::clear_render_cache();
    let cold_blend: Rgba32FImage = doc.render();
    assert_eq!(max_rgba_diff(&warm_blend, &cold_blend), 0.0);
    doc.edit(Edit::Select(0)).unwrap();
    doc.edit(Edit::Fill([0.2, 0.5, 0.7, 1.0])).unwrap();
    let warm_bg_edit: Rgba32FImage = doc.render();
    let warm_bg_tile: Rgba32FImage = doc.render_region(12, 12, 64, 64).unwrap();
    Document::clear_render_cache();
    let cold_bg_edit: Rgba32FImage = doc.render();
    Document::clear_render_cache();
    let cold_bg_tile: Rgba32FImage = doc.render_region(12, 12, 64, 64).unwrap();
    assert_eq!(max_rgba_diff(&warm_bg_edit, &cold_bg_edit), 0.0);
    assert_eq!(max_rgba_diff(&warm_bg_tile, &cold_bg_tile), 0.0);
    doc.edit(Edit::Select(1)).unwrap();
    doc.edit(Edit::SetLayerStyleVisible(false)).unwrap();
    let style_off_warm: Rgba32FImage = doc.render();
    assert!(max_rgba_diff(&style_off_warm, &warm_bg_edit) > 0.01);
    Document::clear_render_cache();
    let style_off_cold: Rgba32FImage = doc.render();
    assert_eq!(max_rgba_diff(&style_off_warm, &style_off_cold), 0.0);
    doc.edit(Edit::SetLayerStyleVisible(true)).unwrap();
    let style_on_warm: Rgba32FImage = doc.render();
    assert_eq!(max_rgba_diff(&style_on_warm, &warm_bg_edit), 0.0);
    doc.edit(Edit::Select(2)).unwrap();
    let updated_txt: TextLayerData =
        TextLayerData::simple("UPDATED".into(), (12.0, 12.0), 18.0, [0.2, 1.0, 0.5, 1.0]);
    doc.edit(Edit::UpdateTextLayer(updated_txt)).unwrap();
    let txt_warm: Rgba32FImage = doc.render();
    Document::clear_render_cache();
    let txt_cold: Rgba32FImage = doc.render();
    assert_eq!(max_rgba_diff(&txt_warm, &txt_cold), 0.0);
}

#[test]
fn perf_benchmark_wave3_4k_revision_cache_cold_vs_warm() {
    let _guard: MutexGuard<'_, ()> = CACHE_TEST_LOCK.lock().unwrap();
    let (w, h): (u32, u32) = if cfg!(debug_assertions) {
        (192, 128)
    } else {
        (3840, 2160)
    };
    let mut doc: Document = build_styled_vector_text_doc(w, h);
    Document::clear_render_cache();
    let t0: Instant = Instant::now();
    let cold: Rgba32FImage = doc.render();
    let cold_ms: f64 = t0.elapsed().as_secs_f64() * 1000.0;
    let t1: Instant = Instant::now();
    let warm_repeat: Rgba32FImage = doc.render();
    let warm_repeat_ms: f64 = t1.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(
        cold.get_pixel(w / 2, h / 2),
        warm_repeat.get_pixel(w / 2, h / 2)
    );
    let tile_w: u32 = 256.min(w);
    let tile_h: u32 = 256.min(h);
    let tile_x: u32 = (w / 3).min(w - tile_w);
    let tile_y: u32 = (h / 3).min(h - tile_h);
    let t2: Instant = Instant::now();
    let warm_tile: Rgba32FImage = doc.render_region(tile_x, tile_y, tile_w, tile_h).unwrap();
    let warm_tile_ms: f64 = t2.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(
        warm_tile.get_pixel(tile_w / 2, tile_h / 2),
        cold.get_pixel(tile_x + tile_w / 2, tile_y + tile_h / 2)
    );
    doc.edit(Edit::Opacity(0.45)).unwrap();
    let t3: Instant = Instant::now();
    let warm_op: Rgba32FImage = doc.render();
    let warm_op_ms: f64 = t3.elapsed().as_secs_f64() * 1000.0;
    doc.edit(Edit::Blend(Blend::Screen)).unwrap();
    let t4: Instant = Instant::now();
    let warm_edit_tile: Rgba32FImage = doc.render_region(tile_x, tile_y, tile_w, tile_h).unwrap();
    let warm_edit_tile_ms: f64 = t4.elapsed().as_secs_f64() * 1000.0;
    assert!(
        warm_op
            .as_raw()
            .iter()
            .take(16)
            .all(|v: &f32| v.is_finite())
    );
    assert!(
        warm_edit_tile
            .as_raw()
            .iter()
            .take(16)
            .all(|v: &f32| v.is_finite())
    );
    let repeat_x: f64 = cold_ms / warm_repeat_ms.max(0.001);
    let tile_x_sp: f64 = cold_ms / warm_tile_ms.max(0.001);
    let op_x: f64 = cold_ms / warm_op_ms.max(0.001);
    let edit_tile_x: f64 = cold_ms / warm_edit_tile_ms.max(0.001);
    println!(
        "[ps-engine w3 cache {w}x{h}] cold={cold_ms:.2}ms warm_repeat={warm_repeat_ms:.2}ms ({repeat_x:.1}x) warm_tile256={warm_tile_ms:.3}ms ({tile_x_sp:.0}x) warm_top_opacity={warm_op_ms:.2}ms ({op_x:.1}x) warm_edit_tile256={warm_edit_tile_ms:.3}ms ({edit_tile_x:.0}x)"
    );
}
