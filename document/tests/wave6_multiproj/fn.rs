use super::*;

fn max_rgba_diff(a: &Rgba32FImage, b: &Rgba32FImage) -> f32 {
    assert_eq!(a.dimensions(), b.dimensions());
    a.as_raw()
        .iter()
        .zip(b.as_raw().iter())
        .map(|(x, y): (&f32, &f32)| (x - y).abs())
        .fold(0.0_f32, f32::max)
}

fn build_multi_layer_project(w: u32, h: u32, seed: u32) -> Document {
    let shift: f32 = (seed % 7) as f32 * 0.08;
    let base: Rgba32FImage = Rgba32FImage::from_fn(w, h, |x: u32, y: u32| {
        Rgba([
            (x as f32 / w.max(1) as f32 * 0.5 + shift).min(1.0),
            (y as f32 / h.max(1) as f32 * 0.5 + 0.1).min(1.0),
            0.25 + shift * 0.5,
            1.0,
        ])
    });
    let mut doc: Document = Document::new(base).unwrap();
    let shape: ShapeLayer = ShapeLayer::from_path(
        VectorPath::ellipse(
            w as f32 * 0.5,
            h as f32 * 0.5,
            w as f32 * 0.25,
            h as f32 * 0.2,
        ),
        Some([0.85, 0.2 + shift * 0.4, 0.15, 1.0]),
        Some([1.0, 0.9, 0.7, 1.0]),
        2.0,
    );
    doc.edit(Edit::AddShapeLayer("Badge".into(), shape))
        .unwrap();
    let mut style: LayerStyle = LayerStyle::with_drop_shadow(2, 2, 4, [0.0, 0.0, 0.0, 0.7]);
    style.set_stroke(Some(StrokeStyle::new(
        2,
        [1.0, 1.0, 1.0, 0.85],
        StrokePosition::Outside,
    )));
    doc.edit(Edit::SetLayerStyle(Some(style))).unwrap();
    let top: Rgba32FImage = Rgba32FImage::from_pixel(w, h, Rgba([0.9, 0.6, 0.2, 0.3]));
    doc.edit(Edit::Add("Tint".into(), top)).unwrap();
    doc
}

#[test]
fn sharded_cache_doc_id_isolation_eviction_and_exact_stats() {
    let _guard: MutexGuard<'_, ()> = CACHE_TEST_LOCK.lock().unwrap();
    let orig_budget: usize = Document::render_cache_budget_bytes();
    Document::set_render_cache_budget_bytes(1024 * 1024 * 1024);
    Document::clear_render_cache();
    let doc_a: Document = build_multi_layer_project(64, 48, 1);
    assert_ne!(doc_a.doc_id(), 0);
    let cold_a: Rgba32FImage = doc_a.render();
    let st_a1: RenderCacheStats = doc_a.render_cache_stats();
    assert_eq!(st_a1.get_doc_id(), doc_a.doc_id());
    assert!(st_a1.get_doc_bytes() > 0);
    assert!(st_a1.get_doc_entries() > 0);
    assert!(st_a1.get_doc_misses() > 0);
    assert!(st_a1.get_global_bytes() >= st_a1.get_doc_bytes());
    assert!(st_a1.get_active_documents() >= 1);
    let warm_a: Rgba32FImage = doc_a.render();
    assert_eq!(max_rgba_diff(&cold_a, &warm_a), 0.0);
    let st_a2: RenderCacheStats = doc_a.render_cache_stats();
    assert!(st_a2.get_doc_hits() > st_a1.get_doc_hits());
    assert_eq!(st_a2.get_doc_bytes(), st_a1.get_doc_bytes());
    let doc_b: Document = build_multi_layer_project(64, 48, 2);
    assert_ne!(doc_b.doc_id(), 0);
    assert_ne!(doc_a.doc_id(), doc_b.doc_id());
    let cold_b: Rgba32FImage = doc_b.render();
    let st_a3: RenderCacheStats = doc_a.render_cache_stats();
    let st_b1: RenderCacheStats = doc_b.render_cache_stats();
    assert!(st_b1.get_doc_bytes() > 0);
    assert_eq!(st_a3.get_doc_bytes(), st_a2.get_doc_bytes());
    assert!(st_b1.get_active_documents() >= 2);
    assert!(st_b1.get_global_bytes() >= st_a3.get_doc_bytes() + st_b1.get_doc_bytes());
    doc_a.evict_render_cache();
    let st_a_evicted: RenderCacheStats = doc_a.render_cache_stats();
    let st_b_after: RenderCacheStats = doc_b.render_cache_stats();
    assert_eq!(st_a_evicted.get_doc_bytes(), 0);
    assert_eq!(st_a_evicted.get_doc_entries(), 0);
    assert_eq!(st_b_after.get_doc_bytes(), st_b1.get_doc_bytes());
    assert_eq!(st_b_after.get_doc_entries(), st_b1.get_doc_entries());
    let warm_b: Rgba32FImage = doc_b.render();
    assert_eq!(max_rgba_diff(&cold_b, &warm_b), 0.0);
    let st_b_hit: RenderCacheStats = doc_b.render_cache_stats();
    assert!(st_b_hit.get_doc_hits() > st_b_after.get_doc_hits());
    assert_eq!(st_b_hit.get_doc_misses(), st_b_after.get_doc_misses());
    let doc_c: Document = build_multi_layer_project(48, 32, 9);
    let _: Rgba32FImage = doc_c.render();
    let doc_c_bytes: usize = doc_c.render_cache_stats().get_doc_bytes();
    assert!(doc_c_bytes > 0);
    let doc_c_clone: Document = doc_c.clone();
    drop(doc_c);
    assert_eq!(
        doc_c_clone.render_cache_stats().get_doc_bytes(),
        doc_c_bytes
    );
    drop(doc_c_clone);
    assert_eq!(
        doc_b.render_cache_stats().get_doc_bytes(),
        st_b1.get_doc_bytes()
    );
    Document::clear_render_cache();
    Document::set_render_cache_budget_bytes(orig_budget);
}

#[test]
fn fair_per_document_quota_prevents_cross_project_eviction_even_on_same_shard() {
    let _guard: MutexGuard<'_, ()> = CACHE_TEST_LOCK.lock().unwrap();
    let orig_budget: usize = Document::render_cache_budget_bytes();
    Document::set_render_cache_budget_bytes(1024 * 1024 * 1024);
    Document::clear_render_cache();
    let dim: u32 = 192;
    let doc_b: Document = Document::new(Rgba32FImage::from_pixel(
        dim,
        dim,
        Rgba([0.2, 0.4, 0.8, 1.0]),
    ))
    .unwrap();
    let target_shard: u64 = doc_b.doc_id() % 16;
    let mut doc_a: Document = Document::new(Rgba32FImage::from_pixel(
        dim,
        dim,
        Rgba([0.8, 0.3, 0.1, 1.0]),
    ))
    .unwrap();
    while doc_a.doc_id() % 16 != target_shard {
        doc_a = Document::new(Rgba32FImage::from_pixel(
            dim,
            dim,
            Rgba([0.8, 0.3, 0.1, 1.0]),
        ))
        .unwrap();
    }
    assert_ne!(doc_a.doc_id(), doc_b.doc_id());
    assert_eq!(doc_a.doc_id() % 16, doc_b.doc_id() % 16);
    let single_img_bytes: usize = (dim as usize) * (dim as usize) * 16;
    let budget: usize = single_img_bytes * 6;
    Document::set_render_cache_budget_bytes(budget);
    assert_eq!(Document::render_cache_budget_bytes(), budget);
    let expected_b: Rgba32FImage = doc_b.render();
    let b_before: RenderCacheStats = doc_b.render_cache_stats();
    assert_eq!(b_before.get_doc_bytes(), single_img_bytes);
    for step in 0..20_u32 {
        let v: f32 = (step as f32 + 1.0) / 25.0;
        doc_a.edit(Edit::Fill([v, 0.2, 0.5, 1.0])).unwrap();
        let _: Rgba32FImage = doc_a.render();
    }
    let a_after: RenderCacheStats = doc_a.render_cache_stats();
    let b_after: RenderCacheStats = doc_b.render_cache_stats();
    assert!(a_after.get_doc_bytes() <= budget);
    assert!(a_after.get_global_evictions() > 0);
    assert_eq!(b_after.get_doc_bytes(), single_img_bytes);
    let b_warm: Rgba32FImage = doc_b.render();
    assert_eq!(max_rgba_diff(&expected_b, &b_warm), 0.0);
    let b_hit: RenderCacheStats = doc_b.render_cache_stats();
    assert!(b_hit.get_doc_hits() > b_after.get_doc_hits());
    assert_eq!(b_hit.get_doc_misses(), b_after.get_doc_misses());
    Document::clear_render_cache();
    Document::set_render_cache_budget_bytes(orig_budget);
}

#[test]
fn fork_cow_shares_immutable_buffers_and_isolates_edits_and_caches() {
    let _guard: MutexGuard<'_, ()> = CACHE_TEST_LOCK.lock().unwrap();
    Document::clear_render_cache();
    let orig: Document = build_multi_layer_project(48, 48, 3);
    let orig_render: Rgba32FImage = orig.render();
    let orig_bytes_cached: usize = orig.render_cache_stats().get_doc_bytes();
    assert!(orig_bytes_cached > 0);
    let mut fork: Document = orig.fork_cow();
    assert_ne!(fork.doc_id(), orig.doc_id());
    assert_eq!(fork.memory_footprint_bytes(), orig.memory_footprint_bytes());
    assert_eq!(max_rgba_diff(&fork.render(), &orig_render), 0.0);
    assert!(fork.render_cache_stats().get_doc_bytes() > 0);
    fork.edit(Edit::Fill([0.05, 0.95, 0.1, 1.0])).unwrap();
    let fork_edited: Rgba32FImage = fork.render();
    assert!(max_rgba_diff(&fork_edited, &orig_render) > 0.1);
    assert_eq!(max_rgba_diff(&orig.render(), &orig_render), 0.0);
    fork.evict_render_cache();
    assert_eq!(fork.render_cache_stats().get_doc_bytes(), 0);
    assert_eq!(orig.render_cache_stats().get_doc_bytes(), orig_bytes_cached);
    Document::clear_render_cache();
}

#[test]
fn memory_footprint_bytes_deduplicates_shared_arcs_and_compact_history_to_budget() {
    let one_layer_bytes: usize = 64 * 64 * 16;
    let mut doc: Document =
        Document::new(Rgba32FImage::from_pixel(64, 64, Rgba([0.1, 0.2, 0.3, 1.0]))).unwrap();
    let base_fp: usize = doc.memory_footprint_bytes();
    assert!(base_fp >= one_layer_bytes);
    assert!(base_fp < one_layer_bytes + 16_384);
    doc.edit(Edit::Opacity(0.8)).unwrap();
    let meta_fp: usize = doc.memory_footprint_bytes();
    assert!(meta_fp < base_fp + 8_192);
    for i in 0..12_u32 {
        let v: f32 = (i as f32 + 1.0) / 20.0;
        doc.edit(Edit::Fill([v, 0.2, 0.4, 1.0])).unwrap();
    }
    let full_fp: usize = doc.memory_footprint_bytes();
    assert!(full_fp >= 13 * one_layer_bytes);
    doc.undo();
    doc.undo();
    let (cur_before, len_before): (usize, usize) = doc.history_position();
    assert!(cur_before > 0);
    assert!(cur_before + 1 < len_before);
    let live_before: Rgba32FImage = doc.render();
    let budget: usize = 4 * one_layer_bytes;
    let dropped: usize = doc.compact_history_to_budget(budget);
    assert!(dropped >= 8);
    assert!(doc.memory_footprint_bytes() <= budget);
    let (cur_after, len_after): (usize, usize) = doc.history_position();
    assert_eq!(cur_after + 1, len_after);
    assert!(cur_after > 0);
    assert_eq!(max_rgba_diff(&doc.render(), &live_before), 0.0);
    assert!(doc.undo());
    assert!(max_rgba_diff(&doc.render(), &live_before) > 0.01);
    assert!(doc.redo());
    assert_eq!(max_rgba_diff(&doc.render(), &live_before), 0.0);
    let dropped_min: usize = doc.compact_history_to_budget(0);
    assert!(dropped_min >= 1);
    assert_eq!(doc.history_position(), (0, 1));
    assert_eq!(max_rgba_diff(&doc.render(), &live_before), 0.0);
    let mut forked: Document = doc.fork_cow();
    forked.edit(Edit::Fill([0.7, 0.1, 0.9, 1.0])).unwrap();
    forked.edit(Edit::Fill([0.2, 0.8, 0.3, 1.0])).unwrap();
    assert_eq!(forked.history_position(), (2, 3));
    assert_eq!(doc.history_position(), (0, 1));
    let mut forked_b: Document = forked.fork_cow();
    assert_eq!(forked_b.compact_history_to_budget(0), 2);
    assert_eq!(forked_b.history_position(), (0, 1));
    assert_eq!(forked.history_position(), (2, 3));
}

#[test]
fn render_batch_parallel_and_render_region_batch_parallel_match_sequential_bit_exact() {
    let _guard: MutexGuard<'_, ()> = CACHE_TEST_LOCK.lock().unwrap();
    let docs: Vec<Document> = (0..8_u32)
        .map(|i: u32| build_multi_layer_project(64, 48, i))
        .collect();
    let refs: Vec<&Document> = docs.iter().collect();
    assert!(Document::render_batch_parallel(&[]).is_empty());
    assert!(Document::render_region_batch_parallel(&[]).is_empty());
    let seq_full: Vec<Rgba32FImage> = refs.iter().map(|d: &&Document| d.render()).collect();
    let par_full: Vec<Rgba32FImage> = Document::render_batch_parallel(&refs);
    assert_eq!(par_full.len(), seq_full.len());
    for (p, s) in par_full.iter().zip(seq_full.iter()) {
        assert_eq!(max_rgba_diff(p, s), 0.0);
    }
    let reqs: Vec<(&Document, u32, u32, u32, u32)> = vec![
        (&docs[0], 0, 0, 32, 24),
        (&docs[1], 16, 12, 32, 24),
        (&docs[2], 60, 40, 16, 16),
        (&docs[3], 8, 8, 48, 32),
        (&docs[7], 32, 24, 32, 24),
    ];
    let par_reg: Vec<Result<Rgba32FImage, String>> = Document::render_region_batch_parallel(&reqs);
    assert_eq!(par_reg.len(), reqs.len());
    assert!(par_reg[2].is_err());
    for i in [0_usize, 1, 3, 4] {
        let (doc, x, y, w, h): (&Document, u32, u32, u32, u32) = reqs[i];
        let seq: Rgba32FImage = doc.render_region(x, y, w, h).unwrap();
        let got: &Rgba32FImage = par_reg[i].as_ref().unwrap();
        assert_eq!(max_rgba_diff(got, &seq), 0.0);
    }
}

#[test]
fn concurrent_8_project_editing_rendering_and_eviction_stress_and_benchmark() {
    let _guard: MutexGuard<'_, ()> = CACHE_TEST_LOCK.lock().unwrap();
    Document::clear_render_cache();
    let (w, h): (u32, u32) = if cfg!(debug_assertions) {
        (64, 64)
    } else {
        (512, 512)
    };
    let docs: Vec<Document> = (0..8_u32)
        .map(|i: u32| build_multi_layer_project(w, h, i))
        .collect();
    let refs: Vec<&Document> = docs.iter().collect();
    Document::clear_render_cache();
    let t_seq: Instant = Instant::now();
    let seq_imgs: Vec<Rgba32FImage> = refs.iter().map(|d: &&Document| d.render()).collect();
    let seq_ms: f64 = t_seq.elapsed().as_secs_f64() * 1000.0;
    Document::clear_render_cache();
    let t_par: Instant = Instant::now();
    let par_imgs: Vec<Rgba32FImage> = Document::render_batch_parallel(&refs);
    let par_ms: f64 = t_par.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(par_imgs.len(), seq_imgs.len());
    for (p, s) in par_imgs.iter().zip(seq_imgs.iter()) {
        assert_eq!(max_rgba_diff(p, s), 0.0);
    }
    let t_stress: Instant = Instant::now();
    let mut stress_docs: Vec<Document> = docs.iter().map(Document::fork_cow).collect();
    thread::scope(|scope: &thread::Scope<'_, '_>| {
        for (idx, doc) in stress_docs.iter_mut().enumerate() {
            scope.spawn(move || {
                for step in 0..8_u32 {
                    let op: f32 = 0.2 + ((idx as u32 + step) % 7) as f32 * 0.1;
                    doc.edit(Edit::Opacity(op)).unwrap();
                    let full: Rgba32FImage = doc.render();
                    let tile: Rgba32FImage = doc.render_region(8, 8, 24, 24).unwrap();
                    assert!(full.as_raw().iter().take(16).all(|v: &f32| v.is_finite()));
                    for ty in 0..24 {
                        for tx in 0..24 {
                            assert_eq!(tile.get_pixel(tx, ty).0, full.get_pixel(8 + tx, 8 + ty).0);
                        }
                    }
                    let _: RenderCacheStats = doc.render_cache_stats();
                    let _: usize = doc.compact_history_to_budget(64 * 1024 * 1024);
                }
                doc.evict_render_cache();
            });
        }
    });
    let stress_ms: f64 = t_stress.elapsed().as_secs_f64() * 1000.0;
    for d in &docs {
        d.evict_render_cache();
        let st: RenderCacheStats = d.render_cache_stats();
        assert_eq!(st.get_doc_bytes(), 0);
        assert_eq!(st.get_doc_entries(), 0);
    }
    let speedup: f64 = seq_ms / par_ms.max(0.001);
    println!(
        "[ps-engine w6 multiproj {w}x{h} x8] seq={seq_ms:.2}ms par_batch={par_ms:.2}ms ({speedup:.2}x) 8-thread_stress={stress_ms:.2}ms"
    );
}

#[test]
fn all_document_edits_attribute_cache_to_doc_id_with_zero_shard0_leak() {
    let _guard: MutexGuard<'_, ()> = CACHE_TEST_LOCK.lock().unwrap();
    let orig_budget: usize = Document::render_cache_budget_bytes();
    Document::set_render_cache_budget_bytes(1024 * 1024 * 1024);
    Document::clear_render_cache();
    let mut doc: Document = build_multi_layer_project(48, 48, 5);
    let vm: VectorMask = VectorMask::from_path(VectorPath::rect(4.0, 4.0, 40.0, 40.0));
    doc.edit(Edit::SetVectorMask(Some(vm))).unwrap();
    doc.evict_render_cache();
    doc.edit(Edit::SelectSubject).unwrap();
    assert!(doc.render_cache_stats().get_doc_bytes() > 0);
    doc.evict_render_cache();
    doc.edit(Edit::MagicWand(
        (16, 16),
        0.25,
        true,
        true,
        SelectionOp::Replace,
    ))
    .unwrap();
    assert!(doc.render_cache_stats().get_doc_bytes() > 0);
    doc.evict_render_cache();
    doc.edit(Edit::SelectFocusArea(0.2, 0.2, SelectionOp::Replace))
        .unwrap();
    assert!(doc.render_cache_stats().get_doc_bytes() > 0);
    doc.evict_render_cache();
    doc.edit(Edit::SelectColorRange(
        [0.5, 0.3, 0.2],
        0.4,
        SelectionOp::Replace,
    ))
    .unwrap();
    assert!(doc.render_cache_stats().get_doc_bytes() > 0);
    doc.evict_render_cache();
    doc.edit(Edit::SelectLuminosityRange(
        0.1,
        0.2,
        0.8,
        0.9,
        SelectionOp::Replace,
    ))
    .unwrap();
    assert!(doc.render_cache_stats().get_doc_bytes() > 0);
    doc.evict_render_cache();
    doc.edit(Edit::QuickSelect(
        vec![(16.0, 16.0)],
        4.0,
        SelectionOp::Replace,
    ))
    .unwrap();
    assert!(doc.render_cache_stats().get_doc_bytes() > 0);
    doc.evict_render_cache();
    doc.edit(Edit::CloneStampAll((8, 8), vec![(20, 20)], 4.0, 0.5, 1.0))
        .unwrap();
    assert!(doc.render_cache_stats().get_doc_bytes() > 0);
    doc.evict_render_cache();
    doc.edit(Edit::HealBrush((8, 8), vec![(24, 24)], 4.0, 0.5, 1.0, true))
        .unwrap();
    assert!(doc.render_cache_stats().get_doc_bytes() > 0);
    let stamp_cfg: StampStrokeConfig =
        StampStrokeConfig::new((8.0, 8.0), 4.0, 0.5, 1.0, 0.5, true, true);
    doc.evict_render_cache();
    doc.edit(Edit::CloneStampStroke(vec![vec![(20.0, 20.0)]], stamp_cfg))
        .unwrap();
    assert!(doc.render_cache_stats().get_doc_bytes() > 0);
    doc.evict_render_cache();
    doc.edit(Edit::HealingBrushStroke(
        vec![vec![(22.0, 22.0)]],
        stamp_cfg,
    ))
    .unwrap();
    assert!(doc.render_cache_stats().get_doc_bytes() > 0);
    doc.evict_render_cache();
    doc.edit(Edit::EdgeDecontaminate(0.5)).unwrap();
    assert!(doc.render_cache_stats().get_doc_bytes() > 0);
    doc.edit(Edit::LayerSelection(
        SelectionSource::Alpha,
        SelectionOp::Replace,
    ))
    .unwrap();
    doc.edit(Edit::ConvertToSmartObject).unwrap();
    doc.edit(Edit::SaveLayerComp(
        "Init".into(),
        String::new(),
        true,
        true,
        true,
    ))
    .unwrap();
    doc.edit(Edit::Move(3, 2)).unwrap();
    doc.evict_render_cache();
    doc.edit(Edit::ApplyLayerComp("Init".into())).unwrap();
    assert!(doc.render_cache_stats().get_doc_bytes() > 0);
    doc.evict_render_cache();
    doc.edit(Edit::FreeTransform(
        (2.0, 1.0),
        (1.0, 1.0),
        5.0,
        (0.0, 0.0),
        ResampleFilter::Bilinear,
    ))
    .unwrap();
    assert!(doc.render_cache_stats().get_doc_bytes() > 0);
    doc.evict_render_cache();
    doc.edit(Edit::CanvasSize(
        56,
        56,
        CanvasAnchor::Center,
        [0.0, 0.0, 0.0, 1.0],
    ))
    .unwrap();
    assert!(doc.render_cache_stats().get_doc_bytes() > 0);
    doc.evict_render_cache();
    doc.edit(Edit::ResizeFiltered(48, 48, ResampleFilter::Bilinear))
        .unwrap();
    assert!(doc.render_cache_stats().get_doc_bytes() > 0);
    let wait_live: Instant = Instant::now();
    let mut live_st: RenderCacheStats = doc.render_cache_stats();
    while (live_st.get_global_bytes() != live_st.get_doc_bytes()
        || live_st.get_active_documents() > 1)
        && wait_live.elapsed().as_millis() < 1_000
    {
        thread::yield_now();
        live_st = doc.render_cache_stats();
    }
    assert_eq!(live_st.get_global_bytes(), live_st.get_doc_bytes());
    assert!(live_st.get_active_documents() <= 1);
    doc.evict_render_cache();
    drop(doc);
    let probe: Document =
        Document::new(Rgba32FImage::from_pixel(4, 4, Rgba([0.0, 0.0, 0.0, 1.0]))).unwrap();
    let wait_drop: Instant = Instant::now();
    let mut after: RenderCacheStats = probe.render_cache_stats();
    while (after.get_global_bytes() != 0
        || after.get_global_entries() != 0
        || after.get_active_documents() != 0)
        && wait_drop.elapsed().as_millis() < 1_000
    {
        thread::yield_now();
        after = probe.render_cache_stats();
    }
    assert_eq!(after.get_global_bytes(), 0);
    assert_eq!(after.get_global_entries(), 0);
    assert_eq!(after.get_active_documents(), 0);
    Document::set_render_cache_budget_bytes(orig_budget);
}

#[test]
fn set_render_cache_budget_zero_evicts_over_4500_cached_docs() {
    let _guard: MutexGuard<'_, ()> = CACHE_TEST_LOCK.lock().unwrap();
    let orig_budget: usize = Document::render_cache_budget_bytes();
    Document::set_render_cache_budget_bytes(1024 * 1024 * 1024);
    Document::clear_render_cache();
    let tiny: Rgba32FImage = Rgba32FImage::from_pixel(4, 4, Rgba([0.2, 0.4, 0.6, 1.0]));
    let mut docs: Vec<Document> = Vec::with_capacity(4_500);
    for _ in 0..4_500_usize {
        let d: Document = Document::new(tiny.clone()).unwrap();
        let _: Rgba32FImage = d.render();
        docs.push(d);
    }
    let before: RenderCacheStats = docs[0].render_cache_stats();
    assert!(before.get_global_entries() >= 4_500);
    assert!(before.get_active_documents() >= 4_500);
    assert!(before.get_global_bytes() >= 4_500 * 4 * 4 * 16);
    let small_cap: usize = 10 * 4 * 4 * 16;
    Document::set_render_cache_budget_bytes(small_cap);
    let mid: RenderCacheStats = docs[0].render_cache_stats();
    assert!(mid.get_global_bytes() <= small_cap);
    assert!(mid.get_global_entries() <= 10);
    assert!(mid.get_active_documents() <= 10);
    assert!(mid.get_global_evictions() >= 4_490);
    Document::set_render_cache_budget_bytes(0);
    let after: RenderCacheStats = docs[0].render_cache_stats();
    assert_eq!(after.get_global_bytes(), 0);
    assert_eq!(after.get_global_entries(), 0);
    assert_eq!(after.get_active_documents(), 0);
    assert!(after.get_global_evictions() >= 4_500);
    drop(docs);
    Document::set_render_cache_budget_bytes(orig_budget);
}
