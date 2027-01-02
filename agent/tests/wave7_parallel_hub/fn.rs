use super::*;

fn check_no_opaque_schema_w7(node: &Value, path: &str) {
    if let Some(obj) = node.as_object() {
        let is_plain_obj: bool = obj.get("type").and_then(Value::as_str) == Some("object");
        let has_props: bool = obj.contains_key("properties");
        let has_add: bool = obj.contains_key("additionalProperties");
        let has_union: bool = obj.contains_key("oneOf") || obj.contains_key("anyOf");
        if is_plain_obj && !has_props && !has_add && !has_union {
            panic!("opaque object schema at {path}: {node}");
        }
        assert!(
            !obj.contains_key("$ref_schema"),
            "unresolved $ref_schema at {path}"
        );
        for (k, v) in obj {
            let child: String = format!("{path}.{k}");
            check_no_opaque_schema_w7(v, &child);
        }
    } else if let Some(arr) = node.as_array() {
        for (i, v) in arr.iter().enumerate() {
            let child: String = format!("{path}[{i}]");
            check_no_opaque_schema_w7(v, &child);
        }
    }
}

fn make_gradient_pattern_w7(width: u32, height: u32, seed: u32) -> Rgba32FImage {
    let mut img: Rgba32FImage = Rgba32FImage::new(width, height);
    let seed_f: f32 = (seed as f32) * 0.07;
    let w_inv: f32 = 1.0 / width.max(1) as f32;
    let h_inv: f32 = 1.0 / height.max(1) as f32;
    for y in 0..height {
        let v: f32 = y as f32 * h_inv;
        for x in 0..width {
            let u: f32 = x as f32 * w_inv;
            let r: f32 = (0.15 + 0.55 * u + 0.1 * (seed_f + v * PI).sin().abs()).clamp(0.0, 1.0);
            let g: f32 =
                (0.12 + 0.50 * v + 0.08 * (seed_f * 1.7 + u * PI).cos().abs()).clamp(0.0, 1.0);
            let b: f32 = (0.18 + 0.40 * (1.0 - u) + 0.05 * seed_f).clamp(0.0, 1.0);
            img.put_pixel(x, y, Rgba([r, g, b, 1.0]));
        }
    }
    img
}

fn assert_images_bit_exact(actual: &Rgba32FImage, expected: &Rgba32FImage, label: &str) {
    assert_eq!(
        actual.dimensions(),
        expected.dimensions(),
        "dimension mismatch for {label}"
    );
    let a_raw: &[f32] = actual.as_raw();
    let e_raw: &[f32] = expected.as_raw();
    assert_eq!(a_raw.len(), e_raw.len(), "buffer len mismatch for {label}");
    for (idx, (&av, &ev)) in a_raw.iter().zip(e_raw.iter()).enumerate() {
        assert_eq!(
            av.to_bits(),
            ev.to_bits(),
            "pixel sample {idx} mismatch for {label}: actual={av} expected={ev}"
        );
    }
}

fn make_memory_video_session_w7(width: u32, height: u32, color: [f32; 4]) -> VideoSession {
    let proj: TimelineProject = TimelineProject::new("w7_clip".to_string(), width, height, 30.0);
    let mut vs: VideoSession = VideoSession::new(proj);
    let frame: Rgba32FImage = Rgba32FImage::from_pixel(width, height, Rgba(color));
    vs.register_memory_source("src_mem".to_string(), vec![frame.clone(), frame]);
    let track_id: u64 = vs.get_project().get_video_tracks()[0].get_id();
    let clip: VideoClip = VideoClip::with_kind(
        0,
        "mem_clip".to_string(),
        ClipKind::MemoryFrames {
            source_id: "src_mem".to_string(),
            fps: 30.0,
        },
        0.0,
        0.0,
        2.0,
    );
    let _: u64 = vs.add_video_clip(track_id, clip).expect("add clip");
    vs
}

#[test]
fn wave7_catalog_288_tools_openapi_annotations_completions_and_dry_run() {
    let defs: Vec<ToolDefinition> = ToolCatalog::all();
    assert!(
        defs.len() >= 288,
        "expected >= 288 tools, got {}",
        defs.len()
    );
    assert_eq!(defs.len(), 288);
    let mut names: BTreeSet<String> = BTreeSet::new();
    for def in &defs {
        assert!(
            names.insert(def.get_name().clone()),
            "duplicate tool {}",
            def.get_name()
        );
        check_no_opaque_schema_w7(def.get_input_schema(), def.get_name());
        let ann: ToolAnnotations = ToolCatalog::annotations_for(def.get_name());
        assert_eq!(def.get_annotations(), ann);
        if ann.get_read_only_hint() {
            assert!(!ann.get_destructive_hint());
            assert!(ann.get_idempotent_hint());
        }
    }
    let required_w7: [&str; 12] = [
        "parallel.execute",
        "parallel.map_sessions",
        "workspace.open_many",
        "workspace.list_projects",
        "workspace.memory_stats",
        "workspace.transfer_layer",
        "workspace.transfer_grade",
        "jobs.submit",
        "jobs.status",
        "jobs.await",
        "jobs.cancel",
        "jobs.list",
    ];
    for tool in required_w7 {
        assert!(names.contains(tool), "missing Wave 7 tool {tool}");
    }
    for ro in [
        "workspace.list_projects",
        "workspace.memory_stats",
        "jobs.status",
        "jobs.list",
    ] {
        assert!(
            ToolCatalog::annotations_for(ro).get_read_only_hint(),
            "{ro} must be readOnlyHint"
        );
    }
    for dest in [
        "parallel.execute",
        "parallel.map_sessions",
        "jobs.submit",
        "jobs.cancel",
    ] {
        assert!(
            ToolCatalog::annotations_for(dest).get_destructive_hint(),
            "{dest} must be destructiveHint"
        );
    }
    for ow in [
        "parallel.execute",
        "parallel.map_sessions",
        "workspace.open_many",
        "jobs.submit",
    ] {
        assert!(
            ToolCatalog::annotations_for(ow).get_open_world_hint(),
            "{ow} must be openWorldHint"
        );
    }
    let dir: TempDir = tempdir().expect("tempdir");
    let sandbox: AgentSandboxConfig =
        AgentSandboxConfig::new(Some(vec![dir.path().to_path_buf()]), 32, 512 * 1024 * 1024);
    let mut engine: AgentEngine = AgentEngine::with_sandbox(sandbox);
    let openapi: AgentResponse = engine.call(AgentRequest::new(
        "catalog.export_openapi".to_string(),
        None,
        json!({}),
    ));
    assert!(openapi.get_ok());
    let paths: &Map<String, Value> = openapi.get_result()["paths"]
        .as_object()
        .expect("openapi paths");
    assert_eq!(paths.len(), 288);
    let dry_bad_map: AgentResponse = engine.call(AgentRequest::new(
        "pipeline.run".to_string(),
        None,
        json!({
            "dry_run": true,
            "steps": [
                {"tool": "parallel.map_sessions", "args": {"session_ids": "*"}}
            ]
        }),
    ));
    assert!(
        !dry_bad_map.get_ok(),
        "parallel.map_sessions without tool/macro_name/recipe must fail dry_run"
    );
    let dry_bad_sandbox: AgentResponse = engine.call(AgentRequest::new(
        "pipeline.run".to_string(),
        None,
        json!({
            "dry_run": true,
            "steps": [
                {"tool": "workspace.open_many", "args": {"files": [{"path": "/etc/passwd"}]}}
            ]
        }),
    ));
    assert!(
        !dry_bad_sandbox.get_ok(),
        "workspace.open_many outside sandbox root must fail dry_run"
    );
    let dry_bad_nested_job: AgentResponse = engine.call(AgentRequest::new(
        "pipeline.run".to_string(),
        None,
        json!({
            "dry_run": true,
            "steps": [
                {"tool": "jobs.submit", "args": {"tool": "jobs.submit", "args": {"tool": "session.list"}}}
            ]
        }),
    ));
    assert!(
        !dry_bad_nested_job.get_ok(),
        "recursive jobs.submit must fail dry_run"
    );
    let good_file: PathBuf = dir.path().join("ok.png");
    let dry_valid: AgentResponse = engine.call(AgentRequest::new(
        "pipeline.run".to_string(),
        None,
        json!({
            "dry_run": true,
            "steps": [
                {"tool": "session.create_photo", "args": {"session_id": "p_dry", "width": 16, "height": 16}},
                {"tool": "parallel.execute", "args": {"tasks": [{"tool": "develop.adjust", "session_id": "p_dry", "args": {"adjustments": {"exposure": 0.2}}}]}},
                {"tool": "workspace.list_projects", "args": {}},
                {"tool": "workspace.memory_stats", "args": {}},
                {"tool": "jobs.list", "args": {}},
                {"tool": "session.export_image", "args": {"session_id": "p_dry", "path": good_file.to_string_lossy()}}
            ]
        }),
    ));
    assert!(
        dry_valid.get_ok(),
        "valid Wave 7 dry_run pipeline failed: {:?}",
        dry_valid.error()
    );
}

#[test]
fn wave7_parallel_execute_and_map_sessions_8_projects_speedup_and_bit_exact_parity() {
    let hub: ConcurrentAgentHub = ConcurrentAgentHub::new();
    let mut seq_engine: AgentEngine = AgentEngine::new();
    let count: usize = 8;
    for i in 0..count {
        let sid: String = format!("proj_{i}");
        let img: Rgba32FImage = make_gradient_pattern_w7(192, 192, i as u32 + 1);
        hub.attach_photo(sid.clone(), Document::new(img.clone()).expect("hub doc"));
        seq_engine.attach_photo(sid, Document::new(img).expect("seq doc"));
    }
    let mut tasks: Vec<Value> = Vec::new();
    for i in 0..count {
        let sid: String = format!("proj_{i}");
        let exp: f64 = 0.15 + (i as f64) * 0.05;
        tasks.push(json!({
            "id": format!("grade_{i}"),
            "tool": "develop.adjust",
            "session_id": sid,
            "args": {"adjustments": {"exposure": exp, "contrast": 0.12, "vibrance": 0.15}}
        }));
        tasks.push(json!({
            "id": format!("denoise_{i}"),
            "tool": "develop.denoise",
            "session_id": sid,
            "args": {"profile": {"method": "guided_filter", "luma_strength": 0.4, "chroma_strength": 0.3, "radius": 4}}
        }));
    }
    let seq_start: Instant = Instant::now();
    for task in &tasks {
        let tool: String = task["tool"].as_str().expect("tool").to_string();
        let sid: Option<String> = task["session_id"].as_str().map(str::to_string);
        let args: Value = task["args"].clone();
        let resp: AgentResponse = seq_engine.call(AgentRequest::new(tool, sid, args));
        assert!(resp.get_ok(), "seq task failed: {:?}", resp.error());
    }
    let seq_ms: f64 = seq_start.elapsed().as_secs_f64() * 1000.0;
    let par_resp: AgentResponse = hub.call(AgentRequest::new(
        "parallel.execute".to_string(),
        None,
        json!({
            "tasks": tasks,
            "concurrency": 8,
            "atomic_per_session": true
        }),
    ));
    assert!(
        par_resp.get_ok(),
        "parallel.execute failed: {:?}",
        par_resp.error()
    );
    let par_res: &Value = par_resp.get_result();
    assert_eq!(par_res["total"].as_u64(), Some(16));
    assert_eq!(par_res["succeeded"].as_u64(), Some(16));
    assert_eq!(par_res["failed"].as_u64(), Some(0));
    let max_par: u64 = par_res["max_parallel_sessions"].as_u64().unwrap_or(0);
    let speedup: f64 = par_res["parallel_speedup"].as_f64().unwrap_or(0.0);
    assert!(
        max_par >= 2,
        "expected >= 2 sessions executing concurrently, got {max_par} (seq_ms={seq_ms:.2})"
    );
    assert!(
        speedup > 1.0,
        "expected parallel_speedup > 1.0, got {speedup:.3}"
    );
    let results_arr: &Vec<Value> = par_res["results"].as_array().expect("results");
    assert_eq!(results_arr.len(), 16);
    for (idx, item) in results_arr.iter().enumerate() {
        assert_eq!(item["index"].as_u64(), Some(idx as u64));
        assert_eq!(item["ok"].as_bool(), Some(true));
    }
    for i in 0..count {
        let sid: String = format!("proj_{i}");
        let hub_img: Rgba32FImage = hub
            .with_photo_document(&sid, |d: &Document| d.render())
            .expect("hub render");
        let seq_img: Rgba32FImage = seq_engine.photo_document(&sid).expect("seq doc").render();
        assert_images_bit_exact(&hub_img, &seq_img, &sid);
    }
    let before_fail_img: Rgba32FImage = hub
        .with_photo_document("proj_3", |d: &Document| d.render())
        .expect("proj_3 before");
    let before_ok_img: Rgba32FImage = hub
        .with_photo_document("proj_0", |d: &Document| d.render())
        .expect("proj_0 before");
    let atomic_resp: AgentResponse = hub.call(AgentRequest::new(
        "parallel.execute".to_string(),
        None,
        json!({
            "concurrency": 4,
            "atomic_per_session": true,
            "fail_fast": false,
            "tasks": [
                {"id": "ok_p0", "tool": "develop.adjust", "session_id": "proj_0", "args": {"adjustments": {"exposure": 0.25}}},
                {"id": "p3_step1", "tool": "develop.adjust", "session_id": "proj_3", "args": {"adjustments": {"exposure": 1.2}}},
                {"id": "p3_step2_fail", "tool": "layer.select", "session_id": "proj_3", "args": {"index": 999}}
            ]
        }),
    ));
    assert!(atomic_resp.get_ok());
    assert_eq!(atomic_resp.get_result()["succeeded"].as_u64(), Some(2));
    assert_eq!(atomic_resp.get_result()["failed"].as_u64(), Some(1));
    assert_eq!(
        atomic_resp.get_result()["results"][2]["rolled_back"].as_bool(),
        Some(true)
    );
    let after_fail_img: Rgba32FImage = hub
        .with_photo_document("proj_3", |d: &Document| d.render())
        .expect("proj_3 after");
    assert_images_bit_exact(&after_fail_img, &before_fail_img, "proj_3 rollback");
    let after_ok_img: Rgba32FImage = hub
        .with_photo_document("proj_0", |d: &Document| d.render())
        .expect("proj_0 after");
    assert_ne!(
        after_ok_img.as_raw(),
        before_ok_img.as_raw(),
        "proj_0 must keep committed edit when proj_3 rolls back"
    );
    let map_resp: AgentResponse = hub.call(AgentRequest::new(
        "parallel.map_sessions".to_string(),
        None,
        json!({
            "session_ids": "*",
            "domain": "photo",
            "tool": "develop.adjust",
            "args": {"adjustments": {"saturation": 0.08}},
            "concurrency": 8
        }),
    ));
    assert!(
        map_resp.get_ok(),
        "parallel.map_sessions tool failed: {:?}",
        map_resp.error()
    );
    assert_eq!(map_resp.get_result()["succeeded"].as_u64(), Some(8));
    assert_eq!(map_resp.get_result()["failed"].as_u64(), Some(0));
    let map_recipe: AgentResponse = hub.call(AgentRequest::new(
        "parallel.map_sessions".to_string(),
        None,
        json!({
            "session_ids": ["proj_1", "proj_2", "proj_4"],
            "recipe": "landscape_enhance",
            "intensity": 0.5,
            "concurrency": 3
        }),
    ));
    assert!(
        map_recipe.get_ok(),
        "parallel.map_sessions recipe failed: {:?}",
        map_recipe.error()
    );
    assert_eq!(map_recipe.get_result()["succeeded"].as_u64(), Some(3));
    let eng_par: AgentResponse = seq_engine.call(AgentRequest::new(
        "parallel.map_sessions".to_string(),
        None,
        json!({
            "session_ids": ["proj_0", "proj_1", "proj_2", "proj_3"],
            "tool": "develop.adjust",
            "args": {"adjustments": {"vibrance": 0.1}},
            "concurrency": 4
        }),
    ));
    assert!(
        eng_par.get_ok(),
        "engine parallel.map_sessions failed: {:?}",
        eng_par.error()
    );
    assert_eq!(eng_par.get_result()["succeeded"].as_u64(), Some(4));
}

#[test]
fn wave7_concurrent_agent_hub_8_thread_stress_shared_reads_and_deadlock_free_transfers() {
    let hub: Arc<ConcurrentAgentHub> = Arc::new(ConcurrentAgentHub::new());
    let mut expected_engine: AgentEngine = AgentEngine::new();
    for i in 0..8 {
        let sid: String = format!("s_{i}");
        let img: Rgba32FImage = make_gradient_pattern_w7(64, 64, i as u32 + 10);
        hub.attach_photo(sid.clone(), Document::new(img.clone()).expect("hub doc"));
        expected_engine.attach_photo(sid, Document::new(img).expect("exp doc"));
    }
    let start_barrier: Arc<Barrier> = Arc::new(Barrier::new(8));
    let mut handles: Vec<JoinHandle<()>> = Vec::with_capacity(8);
    for i in 0..8 {
        let hub_c: Arc<ConcurrentAgentHub> = Arc::clone(&hub);
        let bar_c: Arc<Barrier> = Arc::clone(&start_barrier);
        let handle: JoinHandle<()> = thread::spawn(move || {
            let sid: String = format!("s_{i}");
            let exp: f64 = 0.1 * (i as f64 + 1.0);
            let _: BarrierWaitResult = bar_c.wait();
            let req_line: String = json!({
                "jsonrpc": "2.0",
                "id": i + 1,
                "method": "tools/call",
                "params": {
                    "name": "develop.adjust",
                    "arguments": {
                        "session_id": sid,
                        "adjustments": {"exposure": exp, "contrast": 0.15}
                    }
                }
            })
            .to_string();
            let reply_str: String =
                SharedMcpServer::handle_line(&hub_c, &req_line).expect("mcp reply");
            let reply: Value = from_str(&reply_str).expect("reply json");
            assert_eq!(reply["result"]["isError"].as_bool(), Some(false));
        });
        handles.push(handle);
    }
    for h in handles {
        h.join().expect("disjoint thread join");
    }
    for i in 0..8 {
        let sid: String = format!("s_{i}");
        let exp: f64 = 0.1 * (i as f64 + 1.0);
        let r: AgentResponse = expected_engine.call(AgentRequest::new(
            "develop.adjust".to_string(),
            Some(sid.clone()),
            json!({"adjustments": {"exposure": exp, "contrast": 0.15}}),
        ));
        assert!(r.get_ok());
        let actual: Rgba32FImage = hub
            .with_photo_document(&sid, |d: &Document| d.render())
            .expect("hub render");
        let expected: Rgba32FImage = expected_engine.photo_document(&sid).expect("exp").render();
        assert_images_bit_exact(&actual, &expected, &sid);
    }
    let read_barrier: Arc<Barrier> = Arc::new(Barrier::new(8));
    let mut read_handles: Vec<JoinHandle<Value>> = Vec::with_capacity(8);
    for i in 0..8 {
        let hub_c: Arc<ConcurrentAgentHub> = Arc::clone(&hub);
        let bar_c: Arc<Barrier> = Arc::clone(&read_barrier);
        let h: JoinHandle<Value> = thread::spawn(move || {
            let _: BarrierWaitResult = bar_c.wait();
            let r: AgentResponse = hub_c.call(AgentRequest::new(
                "inspect.scopes".to_string(),
                Some("s_0".to_string()),
                json!({}),
            ));
            assert!(r.get_ok(), "reader {i} failed: {:?}", r.error());
            r.get_result().clone()
        });
        read_handles.push(h);
    }
    let first_scopes: Value = read_handles.remove(0).join().expect("reader 0");
    for h in read_handles {
        let other: Value = h.join().expect("reader join");
        assert_eq!(other, first_scopes, "concurrent readers must agree");
    }
    let xfer_barrier: Arc<Barrier> = Arc::new(Barrier::new(4));
    let completed_xfers: Arc<AtomicUsize> = Arc::new(AtomicUsize::new(0));
    let mut xfer_handles: Vec<JoinHandle<()>> = Vec::with_capacity(4);
    for t in 0..4 {
        let hub_c: Arc<ConcurrentAgentHub> = Arc::clone(&hub);
        let bar_c: Arc<Barrier> = Arc::clone(&xfer_barrier);
        let done_c: Arc<AtomicUsize> = Arc::clone(&completed_xfers);
        let h: JoinHandle<()> = thread::spawn(move || {
            let (src, dst): (&str, &str) = if t % 2 == 0 {
                ("s_0", "s_1")
            } else {
                ("s_1", "s_0")
            };
            let _: BarrierWaitResult = bar_c.wait();
            for iter in 0..12 {
                let r: AgentResponse = hub_c.call(AgentRequest::new(
                    "workspace.transfer_layer".to_string(),
                    None,
                    json!({
                        "source_session_id": src,
                        "target_session_id": dst,
                        "layer_index": 0,
                        "name": format!("xfer_t{t}_{iter}")
                    }),
                ));
                assert!(r.get_ok(), "opposing transfer failed: {:?}", r.error());
                let _: usize = done_c.fetch_add(1, Ordering::SeqCst);
            }
        });
        xfer_handles.push(h);
    }
    for h in xfer_handles {
        h.join().expect("opposing transfer join without deadlock");
    }
    assert_eq!(completed_xfers.load(Ordering::SeqCst), 48);
    let s0_layers: usize = hub
        .with_photo_document("s_0", |d: &Document| d.layers().len())
        .expect("s_0");
    let s1_layers: usize = hub
        .with_photo_document("s_1", |d: &Document| d.layers().len())
        .expect("s_1");
    assert_eq!(s0_layers, 1 + 24);
    assert_eq!(s1_layers, 1 + 24);
    let tight_hub: Arc<ConcurrentAgentHub> = Arc::new(ConcurrentAgentHub::with_sandbox(
        AgentSandboxConfig::new(None, 3, 64 * 1024 * 1024),
    ));
    let storm_bar: Arc<Barrier> = Arc::new(Barrier::new(8));
    let ok_creates: Arc<AtomicUsize> = Arc::new(AtomicUsize::new(0));
    let mut create_handles: Vec<JoinHandle<()>> = Vec::with_capacity(8);
    for i in 0..8 {
        let th: Arc<ConcurrentAgentHub> = Arc::clone(&tight_hub);
        let sb: Arc<Barrier> = Arc::clone(&storm_bar);
        let oc: Arc<AtomicUsize> = Arc::clone(&ok_creates);
        let h: JoinHandle<()> = thread::spawn(move || {
            let _: BarrierWaitResult = sb.wait();
            let r: AgentResponse = th.call(AgentRequest::new(
                "session.create_photo".to_string(),
                Some(format!("cap_{i}")),
                json!({"width": 16, "height": 16}),
            ));
            if r.get_ok() {
                let _: usize = oc.fetch_add(1, Ordering::SeqCst);
            }
        });
        create_handles.push(h);
    }
    for h in create_handles {
        h.join().expect("budget storm join");
    }
    assert_eq!(
        tight_hub.session_ids().len(),
        3,
        "concurrent create_photo storm must never exceed max_sessions=3"
    );
    assert_eq!(ok_creates.load(Ordering::SeqCst), 3);
}

#[test]
fn wave7_workspace_open_many_list_projects_memory_stats_and_transfers() {
    let dir: TempDir = tempdir().expect("tempdir");
    let img_a: Rgba32FImage = make_gradient_pattern_w7(32, 24, 1);
    let img_b: Rgba32FImage = make_gradient_pattern_w7(48, 36, 2);
    let path_a: PathBuf = dir.path().join("photo_a.png");
    let path_b: PathBuf = dir.path().join("photo_b.png");
    let path_v: PathBuf = dir.path().join("proj_v.dvid");
    let png_a: Vec<u8> =
        Formats::encode_with_options(&img_a, "png", &ExportOptions::default()).expect("encode a");
    let png_b: Vec<u8> =
        Formats::encode_with_options(&img_b, "png", &ExportOptions::default()).expect("encode b");
    fs::write(&path_a, png_a).expect("write a");
    fs::write(&path_b, png_b).expect("write b");
    let vid_proj: TimelineProject = TimelineProject::new("clip_proj".to_string(), 320, 180, 24.0);
    let vid_json: String = vid_proj.to_json().expect("dvid json");
    fs::write(&path_v, vid_json).expect("write dvid");
    let sandbox: AgentSandboxConfig =
        AgentSandboxConfig::new(Some(vec![dir.path().to_path_buf()]), 16, 256 * 1024 * 1024);
    let hub: ConcurrentAgentHub = ConcurrentAgentHub::with_sandbox(sandbox);
    let esc_resp: AgentResponse = hub.call(AgentRequest::new(
        "workspace.open_many".to_string(),
        None,
        json!({
            "files": [
                {"path": path_a.to_string_lossy(), "session_id": "ok_a"},
                {"path": "/etc/passwd", "session_id": "bad_esc"}
            ]
        }),
    ));
    assert!(
        !esc_resp.get_ok(),
        "sandbox escape must reject workspace.open_many"
    );
    assert!(hub.session_ids().is_empty());
    let open_resp: AgentResponse = hub.call(AgentRequest::new(
        "workspace.open_many".to_string(),
        None,
        json!({
            "concurrency": 3,
            "files": [
                {"path": path_a.to_string_lossy(), "session_id": "p_a"},
                {"path": path_b.to_string_lossy(), "session_id": "p_b"},
                {"path": path_v.to_string_lossy(), "session_id": "v_c"}
            ]
        }),
    ));
    assert!(
        open_resp.get_ok(),
        "workspace.open_many failed: {:?}",
        open_resp.error()
    );
    assert_eq!(open_resp.get_result()["succeeded"].as_u64(), Some(3));
    assert_eq!(open_resp.get_result()["failed"].as_u64(), Some(0));
    let cp: AgentResponse = hub.call(AgentRequest::new(
        "checkpoint.save".to_string(),
        Some("p_a".to_string()),
        json!({"name": "base_a"}),
    ));
    assert!(cp.get_ok());
    let list_resp: AgentResponse = hub.call(AgentRequest::new(
        "workspace.list_projects".to_string(),
        None,
        json!({}),
    ));
    assert!(list_resp.get_ok());
    assert_eq!(list_resp.get_result()["count"].as_u64(), Some(3));
    assert_eq!(list_resp.get_result()["photo_count"].as_u64(), Some(2));
    assert_eq!(list_resp.get_result()["video_count"].as_u64(), Some(1));
    let projects: &Vec<Value> = list_resp.get_result()["projects"]
        .as_array()
        .expect("projects");
    let pa_row: &Value = projects
        .iter()
        .find(|p: &&Value| p["session_id"].as_str() == Some("p_a"))
        .expect("p_a row");
    assert_eq!(pa_row["width"].as_u64(), Some(32));
    assert_eq!(pa_row["height"].as_u64(), Some(24));
    assert_eq!(pa_row["checkpoint_count"].as_u64(), Some(1));
    assert!(pa_row["estimated_bytes"].as_u64().unwrap_or(0) > 0);
    let prev_resp: AgentResponse = hub.call(AgentRequest::new(
        "inspect.preview_image".to_string(),
        Some("p_a".to_string()),
        json!({"max_dim": 64, "format": "png"}),
    ));
    assert!(prev_resp.get_ok());
    let mem_resp: AgentResponse = hub.call(AgentRequest::new(
        "workspace.memory_stats".to_string(),
        None,
        json!({}),
    ));
    assert!(mem_resp.get_ok());
    assert_eq!(mem_resp.get_result()["session_count"].as_u64(), Some(3));
    assert!(mem_resp.get_result()["session_bytes"].as_u64().unwrap_or(0) > 0);
    assert!(
        mem_resp.get_result()["checkpoint_bytes"]
            .as_u64()
            .unwrap_or(0)
            > 0
    );
    assert!(
        mem_resp.get_result()["preview_cache_bytes"]
            .as_u64()
            .unwrap_or(0)
            > 0
    );
    assert!(
        mem_resp.get_result()["preview_cache_entries"]
            .as_u64()
            .unwrap_or(0)
            >= 1
    );
    assert!(
        mem_resp.get_result()["pressure_ratio"]
            .as_f64()
            .unwrap_or(1.0)
            < 1.0
    );
    let blend_if: BlendIfConfig = BlendIfConfig::from_gray_this_layer([0.1, 0.2, 0.8, 0.9]);
    let bif_resp: AgentResponse = hub.call(AgentRequest::new(
        "layer.set_blend_if".to_string(),
        Some("p_a".to_string()),
        json!({"config": to_value(blend_if).expect("bif")}),
    ));
    assert!(bif_resp.get_ok(), "blend_if: {:?}", bif_resp.error());
    let sel_resp: AgentResponse = hub.call(AgentRequest::new(
        "selection.rect".to_string(),
        Some("p_a".to_string()),
        json!({"x": 4, "y": 4, "width": 16, "height": 12}),
    ));
    assert!(sel_resp.get_ok());
    let m_resp: AgentResponse = hub.call(AgentRequest::new(
        "layer.mask_action".to_string(),
        Some("p_a".to_string()),
        json!({"action": "reveal_selection"}),
    ));
    assert!(m_resp.get_ok());
    let mp_resp: AgentResponse = hub.call(AgentRequest::new(
        "mask.set_properties".to_string(),
        Some("p_a".to_string()),
        json!({"density": 0.75, "feather": 2.0, "linked": false}),
    ));
    assert!(mp_resp.get_ok());
    let xfer_resp: AgentResponse = hub.call(AgentRequest::new(
        "workspace.transfer_layer".to_string(),
        None,
        json!({
            "source_session_id": "p_a",
            "target_session_id": "p_b",
            "layer_index": 0,
            "name": "ported_from_a",
            "preserve_props": true,
            "preserve_mask": true
        }),
    ));
    assert!(
        xfer_resp.get_ok(),
        "workspace.transfer_layer failed: {:?}",
        xfer_resp.error()
    );
    assert_eq!(xfer_resp.get_result()["resampled"].as_bool(), Some(true));
    assert_eq!(xfer_resp.get_result()["width"].as_u64(), Some(48));
    assert_eq!(xfer_resp.get_result()["height"].as_u64(), Some(36));
    let (has_mask, has_bif, density): (bool, bool, f32) = hub
        .with_photo_document("p_b", |d: &Document| {
            let layer: &Layer = &d.layers()[d.layers().len() - 1];
            (
                layer.mask().is_some(),
                layer.get_blend_if_config().is_some(),
                layer.get_mask_density(),
            )
        })
        .expect("p_b");
    assert!(has_mask, "resampled mask must be preserved on transfer");
    assert!(has_bif, "blend_if must be preserved on transfer");
    assert!((density - 0.75).abs() < 1e-4);
    let warm_photo: Rgba32FImage = Rgba32FImage::from_pixel(24, 24, Rgba([0.85, 0.55, 0.25, 1.0]));
    let cool_photo: Rgba32FImage = Rgba32FImage::from_pixel(24, 24, Rgba([0.25, 0.45, 0.80, 1.0]));
    hub.attach_photo(
        "grade_src".to_string(),
        Document::new(warm_photo).expect("w"),
    );
    hub.attach_photo(
        "grade_dst".to_string(),
        Document::new(cool_photo).expect("c"),
    );
    let g_photo: AgentResponse = hub.call(AgentRequest::new(
        "workspace.transfer_grade".to_string(),
        None,
        json!({
            "source_session_id": "grade_src",
            "target_session_id": "grade_dst",
            "mode": "oklab_match",
            "strength": 1.0
        }),
    ));
    assert!(
        g_photo.get_ok(),
        "photo transfer_grade failed: {:?}",
        g_photo.error()
    );
    let matched_px: [f32; 4] = hub
        .with_photo_document("grade_dst", |d: &Document| d.render().get_pixel(12, 12).0)
        .expect("matched");
    assert!(
        matched_px[0] > matched_px[2],
        "cool photo matched to warm photo should shift red > blue, got {matched_px:?}"
    );
    let mut v1: VideoSession = make_memory_video_session_w7(64, 36, [0.4, 0.5, 0.6, 1.0]);
    let v2: VideoSession = make_memory_video_session_w7(64, 36, [0.4, 0.5, 0.6, 1.0]);
    let c1_id: u64 = v1.get_project().get_video_tracks()[0].get_clips()[0].get_id();
    let c2_id: u64 = v2.get_project().get_video_tracks()[0].get_clips()[0].get_id();
    let mut grade: VideoPsGrade = VideoPsGrade::default();
    let _: &mut Adjustments = grade.get_mut_adjustments().set_exposure(0.65);
    let _: &mut Adjustments = grade.get_mut_adjustments().set_contrast(0.30);
    v1.mutate_clip(c1_id, |c: &mut VideoClip| {
        let _: &mut VideoClip = c.set_grade(grade.clone());
        c.get_mut_effects()
            .push(VideoEffect::GaussianBlur { radius: 4.0 });
    })
    .expect("set v1 grade");
    hub.attach_video("vid_src".to_string(), v1);
    hub.attach_video("vid_dst".to_string(), v2);
    let g_vid: AgentResponse = hub.call(AgentRequest::new(
        "workspace.transfer_grade".to_string(),
        None,
        json!({
            "source_session_id": "vid_src",
            "target_session_id": "vid_dst",
            "source_clip_id": c1_id,
            "target_clip_id": c2_id,
            "copy_effects": true
        }),
    ));
    assert!(
        g_vid.get_ok(),
        "video transfer_grade failed: {:?}",
        g_vid.error()
    );
    let (dst_exp, dst_eff_len): (f32, usize) = hub
        .with_video_session("vid_dst", |vs: &VideoSession| {
            let clip: &VideoClip = vs.find_clip(c2_id).expect("c2");
            (
                clip.get_grade().get_adjustments().get_exposure(),
                clip.get_effects().len(),
            )
        })
        .expect("vid_dst");
    assert!((dst_exp - 0.65).abs() < 1e-4);
    assert_eq!(dst_eff_len, 1);
    let g_p2v: AgentResponse = hub.call(AgentRequest::new(
        "workspace.transfer_grade".to_string(),
        None,
        json!({
            "source_session_id": "grade_src",
            "target_session_id": "vid_dst",
            "mode": "oklab_match",
            "strength": 0.5
        }),
    ));
    assert!(
        g_p2v.get_ok(),
        "photo->video transfer_grade failed: {:?}",
        g_p2v.error()
    );
    let hub_arc: Arc<ConcurrentAgentHub> = Arc::new(hub);
    let res_list: String = SharedMcpServer::handle_line(
        &hub_arc,
        &json!({"jsonrpc": "2.0", "id": 701, "method": "resources/list", "params": {}}).to_string(),
    )
    .expect("resources/list");
    let res_list_v: Value = from_str(&res_list).expect("json");
    assert!(
        res_list_v["result"]["resources"]
            .as_array()
            .map(Vec::len)
            .unwrap_or(0)
            >= 9
    );
    let res_prev: String = SharedMcpServer::handle_line(
        &hub_arc,
        &json!({
            "jsonrpc": "2.0",
            "id": 702,
            "method": "resources/read",
            "params": {"uri": "darkroom://session/p_a/preview.png"}
        })
        .to_string(),
    )
    .expect("preview resource");
    let res_prev_v: Value = from_str(&res_prev).expect("json");
    assert!(
        !res_prev_v["result"]["contents"][0]["blob"]
            .as_str()
            .unwrap_or("")
            .is_empty()
    );
    let res_scopes: String = SharedMcpServer::handle_line(
        &hub_arc,
        &json!({
            "jsonrpc": "2.0",
            "id": 703,
            "method": "resources/read",
            "params": {"uri": "darkroom://session/p_a/scopes.png"}
        })
        .to_string(),
    )
    .expect("scopes resource");
    let res_scopes_v: Value = from_str(&res_scopes).expect("json");
    assert!(
        !res_scopes_v["result"]["contents"][0]["blob"]
            .as_str()
            .unwrap_or("")
            .is_empty()
    );
    let missing_vid: AgentResponse = hub_arc.call(AgentRequest::new(
        "workspace.open_many".to_string(),
        None,
        json!({
            "files": [{"path": dir.path().join("does_not_exist.mp4").to_string_lossy(), "kind": "video"}]
        }),
    ));
    assert!(
        !missing_vid.get_ok(),
        "nonexistent video file must fail workspace.open_many"
    );
    let tiny_mem_hub: ConcurrentAgentHub =
        ConcurrentAgentHub::with_sandbox(AgentSandboxConfig::new(None, 8, 4096));
    tiny_mem_hub.attach_photo(
        "m_a".to_string(),
        Document::new(Rgba32FImage::new(16, 16)).expect("ma"),
    );
    tiny_mem_hub.attach_photo(
        "m_b".to_string(),
        Document::new(Rgba32FImage::new(16, 16)).expect("mb"),
    );
    let over_mem: AgentResponse = tiny_mem_hub.call(AgentRequest::new(
        "workspace.transfer_layer".to_string(),
        None,
        json!({"source_session_id": "m_a", "target_session_id": "m_b"}),
    ));
    assert!(
        !over_mem.get_ok(),
        "workspace.transfer_layer must enforce max_memory_bytes on ConcurrentAgentHub"
    );
}

#[test]
fn wave7_async_jobs_non_blocking_concurrent_edit_await_timeout_and_cancel() {
    let hub: ConcurrentAgentHub = ConcurrentAgentHub::new();
    let img_a: Rgba32FImage = make_gradient_pattern_w7(160, 160, 3);
    let img_b: Rgba32FImage = make_gradient_pattern_w7(64, 64, 7);
    hub.attach_photo(
        "proj_a".to_string(),
        Document::new(img_a.clone()).expect("a"),
    );
    hub.attach_photo("proj_b".to_string(), Document::new(img_b).expect("b"));
    let heavy_steps: Vec<Value> = (0..6)
        .map(|k: usize| {
            json!({
                "tool": "develop.denoise",
                "args": {
                    "profile": {
                        "method": "guided_filter",
                        "luma_strength": 0.25 + (k as f64) * 0.02,
                        "chroma_strength": 0.2,
                        "radius": 4
                    }
                }
            })
        })
        .collect();
    let sub_resp: AgentResponse = hub.call(AgentRequest::new(
        "jobs.submit".to_string(),
        Some("proj_a".to_string()),
        json!({
            "tool": "pipeline.run",
            "session_id": "proj_a",
            "label": "heavy_denoise_a",
            "args": {"steps": heavy_steps}
        }),
    ));
    assert!(
        sub_resp.get_ok(),
        "jobs.submit failed: {:?}",
        sub_resp.error()
    );
    let job_id: String = sub_resp.get_result()["job_id"]
        .as_str()
        .expect("job_id")
        .to_string();
    let edit_b_start: Instant = Instant::now();
    let edit_b: AgentResponse = hub.call(AgentRequest::new(
        "develop.adjust".to_string(),
        Some("proj_b".to_string()),
        json!({"adjustments": {"exposure": 0.45}}),
    ));
    let edit_b_ms: f64 = edit_b_start.elapsed().as_secs_f64() * 1000.0;
    assert!(
        edit_b.get_ok(),
        "concurrent edit on proj_b failed: {:?}",
        edit_b.error()
    );
    assert_eq!(edit_b.get_revision(), 1);
    let scopes_b: AgentResponse = hub.call(AgentRequest::new(
        "inspect.scopes".to_string(),
        Some("proj_b".to_string()),
        json!({}),
    ));
    assert!(
        scopes_b.get_ok(),
        "scopes_b failed (edit_b_ms={edit_b_ms:.2})"
    );
    let list_jobs: AgentResponse = hub.call(AgentRequest::new(
        "jobs.list".to_string(),
        None,
        json!({"status": "all"}),
    ));
    assert!(list_jobs.get_ok());
    assert!(list_jobs.get_result()["count"].as_u64().unwrap_or(0) >= 1);
    let await_resp: AgentResponse = hub.call(AgentRequest::new(
        "jobs.await".to_string(),
        None,
        json!({"job_id": job_id, "timeout_ms": 30000}),
    ));
    assert!(
        await_resp.get_ok(),
        "jobs.await failed: {:?}",
        await_resp.error()
    );
    assert_eq!(
        await_resp.get_result()["status"].as_str(),
        Some("completed")
    );
    assert_eq!(await_resp.get_result()["timed_out"].as_bool(), Some(false));
    assert_eq!(await_resp.get_result()["ok"].as_bool(), Some(true));
    let status_resp: AgentResponse = hub.call(AgentRequest::new(
        "jobs.status".to_string(),
        None,
        json!({"job_id": job_id}),
    ));
    assert!(status_resp.get_ok());
    assert_eq!(
        status_resp.get_result()["status"].as_str(),
        Some("completed")
    );
    let rev_a: u64 = hub
        .call(AgentRequest::new(
            "inspect.summary".to_string(),
            Some("proj_a".to_string()),
            json!({}),
        ))
        .get_revision();
    assert!(
        rev_a >= 6,
        "proj_a must have committed 6 pipeline steps, got rev={rev_a}"
    );
    let rev_b: u64 = hub
        .call(AgentRequest::new(
            "inspect.summary".to_string(),
            Some("proj_b".to_string()),
            json!({}),
        ))
        .get_revision();
    assert_eq!(rev_b, 1, "proj_b concurrent edit must remain intact");
    let cancel_steps: Vec<Value> = (0..40)
        .map(|_| {
            json!({
                "tool": "develop.denoise",
                "args": {
                    "profile": {
                        "method": "non_local_means",
                        "luma_strength": 0.4,
                        "chroma_strength": 0.3,
                        "radius": 5
                    }
                }
            })
        })
        .collect();
    let cancel_before_a: Rgba32FImage = hub
        .with_photo_document("proj_a", |d: &Document| d.render())
        .expect("proj_a before cancel");
    let sub_cancel: AgentResponse = hub.call(AgentRequest::new(
        "jobs.submit".to_string(),
        Some("proj_a".to_string()),
        json!({
            "tool": "pipeline.run",
            "session_id": "proj_a",
            "args": {"steps": cancel_steps}
        }),
    ));
    assert!(sub_cancel.get_ok());
    let cancel_job_id: String = sub_cancel.get_result()["job_id"]
        .as_str()
        .expect("cancel job_id")
        .to_string();
    let short_wait: AgentResponse = hub.call(AgentRequest::new(
        "jobs.await".to_string(),
        None,
        json!({"job_id": cancel_job_id, "timeout_ms": 0}),
    ));
    assert!(short_wait.get_ok());
    let cancel_resp: AgentResponse = hub.call(AgentRequest::new(
        "jobs.cancel".to_string(),
        None,
        json!({"job_id": cancel_job_id}),
    ));
    assert!(cancel_resp.get_ok());
    let await_cancelled: AgentResponse = hub.call(AgentRequest::new(
        "jobs.await".to_string(),
        None,
        json!({"job_id": cancel_job_id, "timeout_ms": 30000}),
    ));
    assert!(await_cancelled.get_ok());
    let final_st: &str = await_cancelled.get_result()["status"]
        .as_str()
        .unwrap_or("");
    assert!(
        final_st == "cancelled" || final_st == "completed",
        "unexpected post-cancel status: {final_st}"
    );
    if final_st == "cancelled" {
        let cancel_after_a: Rgba32FImage = hub
            .with_photo_document("proj_a", |d: &Document| d.render())
            .expect("proj_a after cancel");
        assert_images_bit_exact(&cancel_after_a, &cancel_before_a, "cancelled rollback");
    }
    let mut engine: AgentEngine = AgentEngine::new();
    engine.attach_photo("eng_a".to_string(), Document::new(img_a).expect("ea"));
    engine.attach_photo(
        "eng_b".to_string(),
        Document::new(make_gradient_pattern_w7(32, 32, 9)).expect("eb"),
    );
    let eng_sub: AgentResponse = engine.call(AgentRequest::new(
        "jobs.submit".to_string(),
        Some("eng_a".to_string()),
        json!({
            "tool": "develop.adjust",
            "session_id": "eng_a",
            "args": {"adjustments": {"exposure": 0.3}}
        }),
    ));
    assert!(
        eng_sub.get_ok(),
        "engine jobs.submit: {:?}",
        eng_sub.error()
    );
    let eng_jid: String = eng_sub.get_result()["job_id"]
        .as_str()
        .expect("eng jid")
        .to_string();
    let eng_edit_b: AgentResponse = engine.call(AgentRequest::new(
        "develop.adjust".to_string(),
        Some("eng_b".to_string()),
        json!({"adjustments": {"contrast": 0.25}}),
    ));
    assert!(eng_edit_b.get_ok());
    let eng_await: AgentResponse = engine.call(AgentRequest::new(
        "jobs.await".to_string(),
        None,
        json!({"job_id": eng_jid, "timeout_ms": 15000}),
    ));
    assert!(eng_await.get_ok());
    assert_eq!(eng_await.get_result()["status"].as_str(), Some("completed"));
    assert_eq!(
        engine
            .call(AgentRequest::new(
                "inspect.summary".to_string(),
                Some("eng_a".to_string()),
                json!({}),
            ))
            .get_revision(),
        1
    );
    assert_eq!(
        engine
            .call(AgentRequest::new(
                "inspect.summary".to_string(),
                Some("eng_b".to_string()),
                json!({}),
            ))
            .get_revision(),
        1
    );
    let _: Duration = Duration::from_millis(1);
}

#[test]
fn wave7_parallel_jsonrpc_batch_dispatch_ordering_and_notifications() {
    let hub: Arc<ConcurrentAgentHub> = Arc::new(ConcurrentAgentHub::new());
    let mut engine: AgentEngine = AgentEngine::new();
    for sid in ["b1", "b2", "b3"] {
        let img: Rgba32FImage = make_gradient_pattern_w7(48, 48, 5);
        hub.attach_photo(sid.to_string(), Document::new(img.clone()).expect("h"));
        engine.attach_photo(sid.to_string(), Document::new(img).expect("e"));
    }
    let empty_hub: String = SharedMcpServer::handle_line(&hub, "[]").expect("empty batch error");
    let empty_hub_v: Value = from_str(&empty_hub).expect("json");
    assert_eq!(empty_hub_v["error"]["code"].as_i64(), Some(-32600));
    let empty_eng: String = McpServer::handle_line(&mut engine, "[]").expect("empty eng");
    let empty_eng_v: Value = from_str(&empty_eng).expect("json");
    assert_eq!(empty_eng_v["error"]["code"].as_i64(), Some(-32600));
    let all_notif: String = json!([
        {"jsonrpc": "2.0", "method": "notifications/initialized"},
        {"jsonrpc": "2.0", "method": "notifications/cancelled", "params": {"requestId": "ghost"}}
    ])
    .to_string();
    assert!(SharedMcpServer::handle_line(&hub, &all_notif).is_none());
    assert!(McpServer::handle_line(&mut engine, &all_notif).is_none());
    let batch_req: String = json!([
        {
            "jsonrpc": "2.0",
            "id": 10,
            "method": "tools/call",
            "params": {"name": "develop.adjust", "arguments": {"session_id": "b1", "adjustments": {"exposure": 0.2}}}
        },
        {"jsonrpc": "2.0", "method": "notifications/initialized"},
        {
            "jsonrpc": "2.0",
            "id": 20,
            "method": "tools/call",
            "params": {"name": "develop.adjust", "arguments": {"session_id": "b2", "adjustments": {"exposure": 0.4}}}
        },
        {
            "jsonrpc": "2.0",
            "id": 30,
            "method": "tools/call",
            "params": {"name": "develop.adjust", "arguments": {"session_id": "b1", "adjustments": {"contrast": 0.2}}}
        },
        {
            "jsonrpc": "2.0",
            "id": 40,
            "method": "tools/call",
            "params": {"name": "inspect.scopes", "arguments": {"session_id": "b3"}}
        },
        123
    ])
    .to_string();
    let hub_out_str: String =
        SharedMcpServer::handle_line(&hub, &batch_req).expect("hub batch reply");
    let eng_out_str: String =
        McpServer::handle_line(&mut engine, &batch_req).expect("eng batch reply");
    let hub_arr: Vec<Value> = from_str(&hub_out_str).expect("hub array");
    let eng_arr: Vec<Value> = from_str(&eng_out_str).expect("eng array");
    assert_eq!(
        hub_arr.len(),
        5,
        "notification must be omitted from batch response"
    );
    assert_eq!(eng_arr.len(), 5);
    assert_eq!(hub_arr[0]["id"].as_i64(), Some(10));
    assert_eq!(hub_arr[1]["id"].as_i64(), Some(20));
    assert_eq!(hub_arr[2]["id"].as_i64(), Some(30));
    assert_eq!(hub_arr[3]["id"].as_i64(), Some(40));
    assert_eq!(hub_arr[4]["error"]["code"].as_i64(), Some(-32600));
    for i in 0..4 {
        assert_eq!(hub_arr[i]["id"], eng_arr[i]["id"]);
        assert_eq!(hub_arr[i]["result"]["isError"].as_bool(), Some(false));
        assert_eq!(eng_arr[i]["result"]["isError"].as_bool(), Some(false));
    }
    for sid in ["b1", "b2", "b3"] {
        let h_img: Rgba32FImage = hub
            .with_photo_document(sid, |d: &Document| d.render())
            .expect("hub");
        let e_img: Rgba32FImage = engine.photo_document(sid).expect("eng").render();
        assert_images_bit_exact(&h_img, &e_img, sid);
    }
    let ordered_multi_batch: String = json!([
        {
            "jsonrpc": "2.0",
            "id": 101,
            "method": "tools/call",
            "params": {"name": "develop.adjust", "arguments": {"session_id": "b1", "adjustments": {"exposure": 0.5}}}
        },
        {
            "jsonrpc": "2.0",
            "id": 102,
            "method": "tools/call",
            "params": {"name": "session.transfer_layer", "arguments": {"source_session_id": "b1", "target_session_id": "b2", "layer_index": 0, "name": "from_b1_post_adj"}}
        }
    ])
    .to_string();
    let multi_h: String = SharedMcpServer::handle_line(&hub, &ordered_multi_batch).expect("mh");
    let multi_e: String = McpServer::handle_line(&mut engine, &ordered_multi_batch).expect("me");
    let multi_hv: Vec<Value> = from_str(&multi_h).expect("mhv");
    let multi_ev: Vec<Value> = from_str(&multi_e).expect("mev");
    assert_eq!(multi_hv.len(), 2);
    assert_eq!(multi_ev.len(), 2);
    let h_b2: Rgba32FImage = hub
        .with_photo_document("b2", |d: &Document| d.render())
        .expect("hb2");
    let e_b2: Rgba32FImage = engine.photo_document("b2").expect("eb2").render();
    assert_images_bit_exact(&h_b2, &e_b2, "b2 ordered multi-session batch");
}

#[test]
fn wave7_real_multi_media_parallel_dsc0148_dsc0146_and_ride_mp4() {
    let nef1: &Path = Path::new("/Users/vshengbro/Pictures/Nikon Transfer 2/003/DSC_0148.NEF");
    let nef2: &Path = Path::new("/Users/vshengbro/Pictures/Nikon Transfer 2/003/DSC_0146.NEF");
    let mp4: &Path = Path::new("/Users/vshengbro/Movies/euv-gta-ride-20261226/ride.mp4");
    if !nef1.exists() || !nef2.exists() || !mp4.exists() {
        return;
    }
    let nef1_len_before: u64 = fs::metadata(nef1).expect("nef1 meta").len();
    let nef2_len_before: u64 = fs::metadata(nef2).expect("nef2 meta").len();
    let mp4_len_before: u64 = fs::metadata(mp4).expect("mp4 meta").len();
    let sandbox: AgentSandboxConfig = AgentSandboxConfig::new(None, 32, 4 * 1024 * 1024 * 1024);
    let hub: Arc<ConcurrentAgentHub> = Arc::new(ConcurrentAgentHub::with_sandbox(sandbox));
    let open_resp: AgentResponse = hub.call(AgentRequest::new(
        "workspace.open_many".to_string(),
        None,
        json!({
            "concurrency": 3,
            "files": [
                {
                    "path": nef1.to_string_lossy(),
                    "session_id": "nikon_148",
                    "raw_options": {"half_size": true},
                    "raw_preview_fallback": true
                },
                {
                    "path": nef2.to_string_lossy(),
                    "session_id": "nikon_146",
                    "raw_options": {"half_size": true},
                    "raw_preview_fallback": true
                },
                {
                    "path": mp4.to_string_lossy(),
                    "session_id": "ride_vid",
                    "kind": "video"
                }
            ]
        }),
    ));
    assert!(
        open_resp.get_ok(),
        "real multi-media workspace.open_many failed: {:?}",
        open_resp.error()
    );
    assert_eq!(open_resp.get_result()["succeeded"].as_u64(), Some(3));
    let par_resp: AgentResponse = hub.call(AgentRequest::new(
        "parallel.execute".to_string(),
        None,
        json!({
            "concurrency": 3,
            "tasks": [
                {
                    "id": "grade_148",
                    "tool": "develop.adjust",
                    "session_id": "nikon_148",
                    "args": {"adjustments": {"exposure": 0.2, "contrast": 0.1}}
                },
                {
                    "id": "scopes_148",
                    "tool": "inspect.scopes",
                    "session_id": "nikon_148",
                    "args": {}
                },
                {
                    "id": "grade_146",
                    "tool": "develop.adjust",
                    "session_id": "nikon_146",
                    "args": {"adjustments": {"exposure": -0.1, "vibrance": 0.15}}
                },
                {
                    "id": "scopes_146",
                    "tool": "inspect.scopes",
                    "session_id": "nikon_146",
                    "args": {}
                },
                {
                    "id": "audit_ride",
                    "tool": "video.audit_health",
                    "session_id": "ride_vid",
                    "args": {}
                },
                {
                    "id": "summary_ride",
                    "tool": "inspect.summary",
                    "session_id": "ride_vid",
                    "args": {}
                }
            ]
        }),
    ));
    assert!(
        par_resp.get_ok(),
        "real multi-media parallel.execute failed: {:?}",
        par_resp.error()
    );
    assert_eq!(par_resp.get_result()["succeeded"].as_u64(), Some(6));
    assert_eq!(par_resp.get_result()["failed"].as_u64(), Some(0));
    let list_resp: AgentResponse = hub.call(AgentRequest::new(
        "workspace.list_projects".to_string(),
        None,
        json!({}),
    ));
    assert!(list_resp.get_ok());
    assert_eq!(list_resp.get_result()["count"].as_u64(), Some(3));
    assert_eq!(list_resp.get_result()["photo_count"].as_u64(), Some(2));
    assert_eq!(list_resp.get_result()["video_count"].as_u64(), Some(1));
    let mem_resp: AgentResponse = hub.call(AgentRequest::new(
        "workspace.memory_stats".to_string(),
        None,
        json!({}),
    ));
    assert!(mem_resp.get_ok());
    assert!(mem_resp.get_result()["total_bytes"].as_u64().unwrap_or(0) > 1_000_000);
    if env::var("DARKROOM_FFMPEG_DIR").is_ok() {
        let frame_resp: AgentResponse = hub.call(AgentRequest::new(
            "video.render_frame".to_string(),
            Some("ride_vid".to_string()),
            json!({"time_sec": 1.0}),
        ));
        assert!(
            frame_resp.get_ok(),
            "ride.mp4 render_frame failed: {:?}",
            frame_resp.error()
        );
    }
    assert_eq!(fs::metadata(nef1).expect("nef1").len(), nef1_len_before);
    assert_eq!(fs::metadata(nef2).expect("nef2").len(), nef2_len_before);
    assert_eq!(fs::metadata(mp4).expect("mp4").len(), mp4_len_before);
}

#[test]
fn wave7_bounce_295_multi_session_close_preset_sync_and_clone_id_counter() {
    let hub: ConcurrentAgentHub = ConcurrentAgentHub::new();
    hub.attach_photo(
        "victim".to_string(),
        Document::new(make_gradient_pattern_w7(32, 32, 1)).expect("victim"),
    );
    let close_pipe: AgentResponse = hub.call(AgentRequest::new(
        "pipeline.run".to_string(),
        None,
        json!({
            "steps": [
                {"tool": "filter.high_pass", "args": {"session_id": "victim", "radius": 2.0}},
                {"tool": "session.close", "args": {"session_id": "victim"}}
            ]
        }),
    ));
    assert!(
        close_pipe.get_ok(),
        "pipeline close failed: {:?}",
        close_pipe.error()
    );
    assert!(
        !hub.session_ids().contains(&"victim".to_string()),
        "closed session must be removed from hub.sessions, got {:?}",
        hub.session_ids()
    );
    let listed: AgentResponse = hub.call(AgentRequest::new(
        "workspace.list_projects".to_string(),
        None,
        json!({}),
    ));
    assert!(listed.get_ok());
    let projects: &Vec<Value> = listed.get_result()["projects"]
        .as_array()
        .expect("projects");
    for p in projects {
        assert_ne!(
            p["session_id"].as_str(),
            Some("__hub_placeholder__"),
            "placeholder zombie leaked into workspace.list_projects"
        );
    }
    assert_eq!(projects.len(), 0);
    let preset_pipe: AgentResponse = hub.call(AgentRequest::new(
        "pipeline.run".to_string(),
        None,
        json!({
            "steps": [
                {
                    "tool": "preset.save",
                    "args": {
                        "name": "my_pipe_preset",
                        "description": "saved inside pipeline",
                        "steps": [
                            {"tool": "develop.adjust", "args": {"adjustments": {"exposure": 0.15}}}
                        ]
                    }
                }
            ]
        }),
    ));
    assert!(
        preset_pipe.get_ok(),
        "pipeline preset.save failed: {:?}",
        preset_pipe.error()
    );
    let plist: AgentResponse = hub.call(AgentRequest::new(
        "preset.list".to_string(),
        None,
        json!({}),
    ));
    assert!(plist.get_ok());
    let preset_names: Vec<&str> = plist.get_result()["presets"]
        .as_array()
        .expect("presets")
        .iter()
        .filter_map(|p: &Value| p["name"].as_str())
        .collect();
    assert!(
        preset_names.contains(&"my_pipe_preset"),
        "preset saved inside pipeline.run must persist in hub preset.list, got {preset_names:?}"
    );
    let id_hub: ConcurrentAgentHub = ConcurrentAgentHub::new();
    let c1: AgentResponse = id_hub.call(AgentRequest::new(
        "session.create_photo".to_string(),
        None,
        json!({"width": 16, "height": 16}),
    ));
    assert!(c1.get_ok());
    let s1: String = c1.session_id().expect("s1").to_string();
    let c2: AgentResponse = id_hub.call(AgentRequest::new(
        "session.clone".to_string(),
        Some(s1.clone()),
        json!({}),
    ));
    assert!(c2.get_ok(), "clone failed: {:?}", c2.error());
    let s2: String = c2.session_id().expect("s2").to_string();
    assert_ne!(s1, s2);
    let c3: AgentResponse = id_hub.call(AgentRequest::new(
        "session.create_photo".to_string(),
        None,
        json!({"width": 16, "height": 16}),
    ));
    assert!(c3.get_ok());
    let s3: String = c3.session_id().expect("s3").to_string();
    assert_ne!(
        s3, s2,
        "create_photo after clone must not collide with cloned session id"
    );
    assert_eq!(
        id_hub.session_ids().len(),
        3,
        "expected 3 distinct open sessions, got {:?}",
        id_hub.session_ids()
    );
}

#[test]
fn wave7_bounce_295_shared_mcp_batch_read_after_write_consistency() {
    let hub: Arc<ConcurrentAgentHub> = Arc::new(ConcurrentAgentHub::new());
    hub.attach_photo(
        "p1".to_string(),
        Document::new(make_gradient_pattern_w7(64, 64, 4)).expect("p1"),
    );
    for iter in 1..=20_u64 {
        let batch: String = json!([
            {
                "jsonrpc": "2.0",
                "id": 1,
                "method": "tools/call",
                "params": {
                    "name": "filter.high_pass",
                    "arguments": {"session_id": "p1", "radius": 2.0}
                }
            },
            {
                "jsonrpc": "2.0",
                "id": 2,
                "method": "tools/call",
                "params": {
                    "name": "inspect.summary",
                    "arguments": {"session_id": "p1"}
                }
            },
            {
                "jsonrpc": "2.0",
                "id": 3,
                "method": "resources/read",
                "params": {"uri": "darkroom://session/p1"}
            }
        ])
        .to_string();
        let reply_str: String = SharedMcpServer::handle_line(&hub, &batch).expect("batch reply");
        let arr: Vec<Value> = from_str(&reply_str).expect("batch json");
        assert_eq!(arr.len(), 3);
        let summary_text: &str = arr[1]["result"]["content"][0]["text"]
            .as_str()
            .expect("summary text");
        let summary_env: Value = from_str(summary_text).expect("summary env");
        let summary_rev: u64 = summary_env["revision"].as_u64().unwrap_or(0);
        assert_eq!(
            summary_rev, iter,
            "stale inspect.summary read in batch iter {iter}: got rev={summary_rev}"
        );
        let res_text: &str = arr[2]["result"]["contents"][0]["text"]
            .as_str()
            .expect("res text");
        let res_json: Value = from_str(res_text).expect("res json");
        let res_rev: u64 = res_json["revision"].as_u64().unwrap_or(0);
        assert_eq!(
            res_rev, iter,
            "stale resources/read in batch iter {iter}: got rev={res_rev}"
        );
    }
}

#[test]
fn wave7_bounce_295_hub_astro_blend_narrowband_and_recompose_stars() {
    let hub: ConcurrentAgentHub = ConcurrentAgentHub::new();
    let ha_img: Rgba32FImage = Rgba32FImage::from_pixel(24, 24, Rgba([0.6, 0.6, 0.6, 1.0]));
    let oiii_img: Rgba32FImage = Rgba32FImage::from_pixel(24, 24, Rgba([0.4, 0.4, 0.4, 1.0]));
    let sii_img: Rgba32FImage = Rgba32FImage::from_pixel(24, 24, Rgba([0.8, 0.8, 0.8, 1.0]));
    hub.attach_photo("ha".to_string(), Document::new(ha_img).expect("ha"));
    hub.attach_photo("oiii".to_string(), Document::new(oiii_img).expect("oiii"));
    hub.attach_photo("sii".to_string(), Document::new(sii_img).expect("sii"));
    let nb_resp: AgentResponse = hub.call(AgentRequest::new(
        "astro.blend_narrowband".to_string(),
        None,
        json!({
            "ha_session_id": "ha",
            "oiii_session_id": "oiii",
            "sii_session_id": "sii",
            "palette": "ShoHubble",
            "output_session_id": "sho_out"
        }),
    ));
    assert!(
        nb_resp.get_ok(),
        "hub astro.blend_narrowband failed: {:?}",
        nb_resp.error()
    );
    let sho_px: [f32; 4] = hub
        .with_photo_document("sho_out", |d: &Document| d.render().get_pixel(12, 12).0)
        .expect("sho_out must exist");
    assert!(
        sho_px[0] > 0.1 && sho_px[1] > 0.1 && sho_px[2] > 0.1,
        "unexpected SHO blended pixel: {sho_px:?}"
    );
    let neb_img: Rgba32FImage = Rgba32FImage::from_pixel(24, 24, Rgba([0.2, 0.1, 0.15, 1.0]));
    let stars_img: Rgba32FImage = Rgba32FImage::from_pixel(24, 24, Rgba([0.5, 0.5, 0.5, 1.0]));
    hub.attach_photo("nebula".to_string(), Document::new(neb_img).expect("neb"));
    hub.attach_photo(
        "stars".to_string(),
        Document::new(stars_img).expect("stars"),
    );
    let rec_resp: AgentResponse = hub.call(AgentRequest::new(
        "astro.recompose_stars".to_string(),
        Some("nebula".to_string()),
        json!({
            "stars_session_id": "stars",
            "mode": "Screen",
            "strength": 1.0
        }),
    ));
    assert!(
        rec_resp.get_ok(),
        "hub astro.recompose_stars failed: {:?}",
        rec_resp.error()
    );
    let rec_px: [f32; 4] = hub
        .with_photo_document("nebula", |d: &Document| d.render().get_pixel(12, 12).0)
        .expect("nebula");
    assert!(
        rec_px[0] > 0.5 && rec_px[1] > 0.5,
        "recomposed stars pixel must be brighter than nebula alone: {rec_px:?}"
    );
}

#[test]
fn wave7_bounce_295_parallel_execute_atomic_trailing_rows_and_cross_lane_order() {
    let hub: ConcurrentAgentHub = ConcurrentAgentHub::new();
    let mut engine: AgentEngine = AgentEngine::new();
    for sid in ["p1", "p2"] {
        let img: Rgba32FImage = make_gradient_pattern_w7(32, 32, 2);
        hub.attach_photo(sid.to_string(), Document::new(img.clone()).expect("h"));
        engine.attach_photo(sid.to_string(), Document::new(img).expect("e"));
    }
    let payload: Value = json!({
        "concurrency": 4,
        "atomic_per_session": true,
        "fail_fast": false,
        "tasks": [
            {"id": "t0", "tool": "filter.high_pass", "session_id": "p1", "args": {"radius": 999999.0}},
            {"id": "t1", "tool": "filter.high_pass", "session_id": "p1", "args": {"radius": 2.0}},
            {"id": "t2", "tool": "filter.high_pass", "session_id": "p2", "args": {"radius": 2.0}}
        ]
    });
    let h_resp: AgentResponse = hub.call(AgentRequest::new(
        "parallel.execute".to_string(),
        None,
        payload.clone(),
    ));
    let e_resp: AgentResponse = engine.call(AgentRequest::new(
        "parallel.execute".to_string(),
        None,
        payload,
    ));
    for (label, resp) in [("hub", h_resp), ("engine", e_resp)] {
        assert!(
            resp.get_ok(),
            "{label} parallel.execute failed: {:?}",
            resp.error()
        );
        let res: &Value = resp.get_result();
        assert_eq!(res["total"].as_u64(), Some(3), "{label} total must be 3");
        let rows: &Vec<Value> = res["results"].as_array().expect("rows");
        assert_eq!(rows.len(), 3, "{label} results must keep all 3 tasks");
        assert_eq!(rows[0]["id"].as_str(), Some("t0"));
        assert_eq!(rows[0]["ok"].as_bool(), Some(false));
        assert_eq!(rows[0]["rolled_back"].as_bool(), Some(true));
        assert_eq!(rows[1]["id"].as_str(), Some("t1"));
        assert_eq!(rows[1]["ok"].as_bool(), Some(false));
        assert_eq!(rows[1]["rolled_back"].as_bool(), Some(true));
        assert_eq!(rows[2]["id"].as_str(), Some("t2"));
        assert_eq!(rows[2]["ok"].as_bool(), Some(true));
        assert_eq!(rows[2]["rolled_back"].as_bool(), Some(false));
    }
    for iter in 0..10 {
        let sid: String = format!("p_ord_{iter}");
        hub.attach_photo(
            sid.clone(),
            Document::new(make_gradient_pattern_w7(32, 32, iter as u32 + 1)).expect("ord"),
        );
        let ord_resp: AgentResponse = hub.call(AgentRequest::new(
            "parallel.execute".to_string(),
            None,
            json!({
                "concurrency": 4,
                "tasks": [
                    {"id": "hp", "tool": "filter.high_pass", "session_id": sid, "args": {"radius": 2.0}},
                    {"id": "close", "tool": "session.close", "session_id": sid, "args": {}}
                ]
            }),
        ));
        assert!(ord_resp.get_ok());
        assert_eq!(ord_resp.get_result()["succeeded"].as_u64(), Some(2));
        assert_eq!(ord_resp.get_result()["failed"].as_u64(), Some(0));
        assert!(!hub.session_ids().contains(&sid));
    }
}

#[test]
fn wave7_bounce_295_dry_run_workspace_transfers_and_engine_jobs_list_projects() {
    let mut engine: AgentEngine = AgentEngine::new();
    engine.attach_photo(
        "p1".to_string(),
        Document::new(make_gradient_pattern_w7(24, 24, 1)).expect("p1"),
    );
    engine.attach_photo(
        "p2".to_string(),
        Document::new(make_gradient_pattern_w7(24, 24, 2)).expect("p2"),
    );
    engine.attach_video(
        "v1".to_string(),
        make_memory_video_session_w7(32, 24, [0.3, 0.4, 0.5, 1.0]),
    );
    let bad_layer_domain: AgentResponse = engine.call(AgentRequest::new(
        "pipeline.run".to_string(),
        None,
        json!({
            "dry_run": true,
            "steps": [
                {"tool": "workspace.transfer_layer", "args": {"source_session_id": "p1", "target_session_id": "v1"}}
            ]
        }),
    ));
    assert!(
        !bad_layer_domain.get_ok(),
        "dry_run must reject workspace.transfer_layer(p1 -> v1)"
    );
    let bad_layer_ghost: AgentResponse = engine.call(AgentRequest::new(
        "pipeline.run".to_string(),
        None,
        json!({
            "dry_run": true,
            "steps": [
                {"tool": "workspace.transfer_layer", "args": {"source_session_id": "ghost", "target_session_id": "p1"}}
            ]
        }),
    ));
    assert!(
        !bad_layer_ghost.get_ok(),
        "dry_run must reject workspace.transfer_layer(ghost -> p1)"
    );
    let bad_clip_grade: AgentResponse = engine.call(AgentRequest::new(
        "pipeline.run".to_string(),
        None,
        json!({
            "dry_run": true,
            "steps": [
                {"tool": "workspace.transfer_grade", "args": {"source_session_id": "p1", "target_session_id": "v1", "mode": "clip_grade"}}
            ]
        }),
    ));
    assert!(
        !bad_clip_grade.get_ok(),
        "dry_run must reject workspace.transfer_grade(p1 -> v1, mode=clip_grade)"
    );
    let ok_transfers: AgentResponse = engine.call(AgentRequest::new(
        "pipeline.run".to_string(),
        None,
        json!({
            "dry_run": true,
            "steps": [
                {"tool": "workspace.transfer_layer", "args": {"source_session_id": "p1", "target_session_id": "p2"}},
                {"tool": "workspace.transfer_grade", "args": {"source_session_id": "p1", "target_session_id": "v1", "mode": "oklab_match"}}
            ]
        }),
    ));
    assert!(
        ok_transfers.get_ok(),
        "valid transfer dry_run must pass: {:?}",
        ok_transfers.error()
    );
    let mut single_eng: AgentEngine = AgentEngine::new();
    single_eng.attach_photo(
        "p1".to_string(),
        Document::new(make_gradient_pattern_w7(16, 16, 3)).expect("p1"),
    );
    let sub: AgentResponse = single_eng.call(AgentRequest::new(
        "jobs.submit".to_string(),
        None,
        json!({"tool": "workspace.list_projects", "args": {}}),
    ));
    assert!(sub.get_ok(), "jobs.submit failed: {:?}", sub.error());
    let jid: String = sub.get_result()["job_id"]
        .as_str()
        .expect("jid")
        .to_string();
    let awaited: AgentResponse = single_eng.call(AgentRequest::new(
        "jobs.await".to_string(),
        None,
        json!({"job_id": jid, "timeout_ms": 15000}),
    ));
    assert!(awaited.get_ok());
    assert_eq!(awaited.get_result()["status"].as_str(), Some("completed"));
    assert_eq!(
        awaited.get_result()["result"]["count"].as_u64(),
        Some(1),
        "standalone AgentEngine jobs.submit(workspace.list_projects) must see all open sessions"
    );
}

#[test]
fn wave7_bounce_307_concurrent_readers_never_observe_placeholder_on_pipeline_close() {
    let hub: Arc<ConcurrentAgentHub> = Arc::new(ConcurrentAgentHub::new());
    for iter in 0..40_usize {
        let sid: String = format!("closable_{iter}");
        hub.attach_photo(
            sid.clone(),
            Document::new(make_gradient_pattern_w7(32, 32, iter as u32 + 1)).expect("closable"),
        );
        let barrier: Arc<Barrier> = Arc::new(Barrier::new(4));
        let mut handles: Vec<thread::JoinHandle<()>> = Vec::with_capacity(4);
        for _ in 0..3 {
            let h: Arc<ConcurrentAgentHub> = Arc::clone(&hub);
            let b: Arc<Barrier> = Arc::clone(&barrier);
            let s: String = sid.clone();
            handles.push(thread::spawn(move || {
                b.wait();
                for _ in 0..25 {
                    let resp: AgentResponse = h.call(AgentRequest::new(
                        "inspect.summary".to_string(),
                        Some(s.clone()),
                        json!({}),
                    ));
                    if resp.get_ok() {
                        let res: &Value = resp.get_result();
                        assert_eq!(
                            res["kind"].as_str(),
                            Some("photo"),
                            "concurrent reader observed non-photo placeholder zombie: {res}"
                        );
                        assert_eq!(res["width"].as_u64(), Some(32));
                        assert_eq!(res["height"].as_u64(), Some(32));
                        assert_ne!(resp.session_id(), Some("__hub_placeholder__"));
                    }
                    let listed: AgentResponse = h.call(AgentRequest::new(
                        "workspace.list_projects".to_string(),
                        None,
                        json!({}),
                    ));
                    assert!(listed.get_ok());
                    if let Some(arr) = listed.get_result()["projects"].as_array() {
                        for p in arr {
                            assert_ne!(
                                p["session_id"].as_str(),
                                Some("__hub_placeholder__"),
                                "list_projects leaked placeholder zombie: {p}"
                            );
                            if p["session_id"].as_str() == Some(s.as_str()) {
                                assert_eq!(
                                    p["kind"].as_str(),
                                    Some("photo"),
                                    "list_projects leaked video placeholder for {s}: {p}"
                                );
                            }
                        }
                    }
                }
            }));
        }
        let h_w: Arc<ConcurrentAgentHub> = Arc::clone(&hub);
        let b_w: Arc<Barrier> = Arc::clone(&barrier);
        let s_w: String = sid.clone();
        handles.push(thread::spawn(move || {
            b_w.wait();
            let close_resp: AgentResponse = h_w.call(AgentRequest::new(
                "pipeline.run".to_string(),
                None,
                json!({
                    "steps": [
                        {"tool": "filter.high_pass", "args": {"session_id": s_w, "radius": 2.0}},
                        {"tool": "session.close", "args": {"session_id": s_w}}
                    ]
                }),
            ));
            assert!(
                close_resp.get_ok(),
                "pipeline close failed: {:?}",
                close_resp.error()
            );
        }));
        for handle in handles {
            handle.join().expect("thread panicked");
        }
        assert!(
            !hub.session_ids().contains(&sid),
            "closed session {sid} remained in hub"
        );
    }
}

#[test]
fn wave7_bounce_307_concurrent_disjoint_pipeline_auto_ids_never_collide() {
    let hub: Arc<ConcurrentAgentHub> = Arc::new(ConcurrentAgentHub::new());
    for i in 0..8_usize {
        let sid: String = format!("src_{i}");
        hub.attach_photo(
            sid,
            Document::new(make_gradient_pattern_w7(24, 24, i as u32 + 1)).expect("src"),
        );
    }
    let barrier: Arc<Barrier> = Arc::new(Barrier::new(8));
    let mut handles: Vec<thread::JoinHandle<String>> = Vec::with_capacity(8);
    for i in 0..8_usize {
        let h: Arc<ConcurrentAgentHub> = Arc::clone(&hub);
        let b: Arc<Barrier> = Arc::clone(&barrier);
        let src_sid: String = format!("src_{i}");
        handles.push(thread::spawn(move || {
            b.wait();
            let resp: AgentResponse = h.call(AgentRequest::new(
                "pipeline.run".to_string(),
                None,
                json!({
                    "steps": [
                        {"tool": "filter.high_pass", "args": {"session_id": src_sid, "radius": 2.0}},
                        {"tool": "session.clone", "args": {"session_id": src_sid}}
                    ]
                }),
            ));
            assert!(
                resp.get_ok(),
                "concurrent pipeline clone failed for {src_sid}: {:?}",
                resp.error()
            );
            resp.session_id().expect("cloned session_id").to_string()
        }));
    }
    let mut returned_ids: Vec<String> = Vec::with_capacity(8);
    for handle in handles {
        returned_ids.push(handle.join().expect("worker"));
    }
    let unique_ids: BTreeSet<String> = returned_ids.iter().cloned().collect();
    assert_eq!(
        unique_ids.len(),
        8,
        "concurrent pipeline.run auto-IDs collided: returned={returned_ids:?}"
    );
    assert_eq!(
        hub.session_ids().len(),
        16,
        "expected 8 sources + 8 unique clones, got {:?}",
        hub.session_ids()
    );
    for cid in &unique_ids {
        assert!(
            hub.with_photo_document(cid, |d: &Document| d.active_image().dimensions())
                == Some((24, 24)),
            "cloned session {cid} missing or corrupted"
        );
    }
}

#[test]
fn wave7_bounce_307_parallel_execute_sequential_tasks_atomic_rollback() {
    let hub: ConcurrentAgentHub = ConcurrentAgentHub::new();
    let mut engine: AgentEngine = AgentEngine::new();
    let orig_img: Rgba32FImage = make_gradient_pattern_w7(32, 32, 5);
    hub.attach_photo(
        "p1".to_string(),
        Document::new(orig_img.clone()).expect("h"),
    );
    engine.attach_photo("p1".to_string(), Document::new(orig_img).expect("e"));
    let hub_before: Rgba32FImage = hub
        .with_photo_document("p1", |d: &Document| d.render())
        .expect("hub before");
    let eng_before: Rgba32FImage = engine.photo_document("p1").expect("eng before").render();
    let payload: Value = json!({
        "concurrency": 4,
        "atomic_per_session": true,
        "fail_fast": false,
        "tasks": [
            {"id": "t0", "tool": "workspace.list_projects", "args": {}},
            {"id": "t1", "tool": "develop.adjust", "session_id": "p1", "args": {"adjustments": {"exposure": 2.0}}},
            {"id": "t2", "tool": "filter.high_pass", "session_id": "p1", "args": {"radius": 999999.0}},
            {"id": "t3", "tool": "develop.adjust", "session_id": "p1", "args": {"adjustments": {"exposure": 0.5}}}
        ]
    });
    let h_resp: AgentResponse = hub.call(AgentRequest::new(
        "parallel.execute".to_string(),
        None,
        payload.clone(),
    ));
    let e_resp: AgentResponse = engine.call(AgentRequest::new(
        "parallel.execute".to_string(),
        None,
        payload,
    ));
    for (label, resp) in [("hub", h_resp), ("engine", e_resp)] {
        assert!(
            resp.get_ok(),
            "{label} parallel.execute failed: {:?}",
            resp.error()
        );
        let res: &Value = resp.get_result();
        assert_eq!(res["total"].as_u64(), Some(4), "{label} total must be 4");
        let rows: &Vec<Value> = res["results"].as_array().expect("rows");
        assert_eq!(rows.len(), 4, "{label} results must have 4 rows");
        assert_eq!(rows[0]["id"].as_str(), Some("t0"));
        assert_eq!(rows[0]["ok"].as_bool(), Some(true));
        assert_eq!(rows[0]["rolled_back"].as_bool(), Some(false));
        assert_eq!(rows[1]["id"].as_str(), Some("t1"));
        assert_eq!(
            rows[1]["rolled_back"].as_bool(),
            Some(true),
            "{label} t1 must be rolled_back"
        );
        assert_eq!(rows[2]["id"].as_str(), Some("t2"));
        assert_eq!(rows[2]["ok"].as_bool(), Some(false));
        assert_eq!(
            rows[2]["rolled_back"].as_bool(),
            Some(true),
            "{label} t2 must be rolled_back"
        );
        assert_eq!(rows[3]["id"].as_str(), Some("t3"));
        assert_eq!(rows[3]["ok"].as_bool(), Some(false));
        assert_eq!(
            rows[3]["rolled_back"].as_bool(),
            Some(true),
            "{label} t3 must be rolled_back"
        );
    }
    let hub_rev_after: u64 = hub
        .call(AgentRequest::new(
            "inspect.summary".to_string(),
            Some("p1".to_string()),
            json!({}),
        ))
        .get_revision();
    let eng_rev_after: u64 = engine
        .call(AgentRequest::new(
            "inspect.summary".to_string(),
            Some("p1".to_string()),
            json!({}),
        ))
        .get_revision();
    assert_eq!(hub_rev_after, 0, "hub p1 revision must be rolled back to 0");
    assert_eq!(
        eng_rev_after, 0,
        "engine p1 revision must be rolled back to 0"
    );
    let hub_after: Rgba32FImage = hub
        .with_photo_document("p1", |d: &Document| d.render())
        .expect("hub after");
    let eng_after: Rgba32FImage = engine.photo_document("p1").expect("eng after").render();
    assert_images_bit_exact(&hub_after, &hub_before, "hub sequential atomic rollback");
    assert_images_bit_exact(&eng_after, &eng_before, "engine sequential atomic rollback");
}
