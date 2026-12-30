use super::*;

#[test]
fn catalog_lists_92_unique_tools_with_valid_json_schemas() {
    let defs: Vec<ToolDefinition> = ToolCatalog::all();
    assert_eq!(defs.len(), 92);
    let mut names: BTreeSet<String> = BTreeSet::new();
    for def in &defs {
        assert!(!def.get_name().is_empty());
        assert!(!def.get_description().is_empty());
        assert_eq!(
            def.get_input_schema().get("type").and_then(Value::as_str),
            Some("object")
        );
        assert!(names.insert(def.get_name().clone()));
    }
    let schema_str: String = ToolCatalog::schema_json();
    let parsed: Value = from_str(&schema_str).expect("schema_json must be valid JSON");
    assert_eq!(parsed.as_array().map(Vec::len), Some(92));
}

#[test]
fn every_catalog_tool_is_wired_in_dispatcher() {
    let mut engine: AgentEngine = AgentEngine::new();
    for def in ToolCatalog::all() {
        let resp: AgentResponse =
            engine.call(AgentRequest::new(def.get_name().clone(), None, json!({})));
        if let Some(err) = resp.error() {
            assert!(
                !err.starts_with("unknown agent tool name"),
                "unwired tool: {}",
                def.get_name()
            );
        }
    }
}

#[test]
fn mcp_jsonrpc_handshake_tools_and_resources_lifecycle() {
    let mut engine: AgentEngine = AgentEngine::new();
    let init_line: String = McpServer::handle_line(
        &mut engine,
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#,
    )
    .expect("initialize replies");
    let init_json: Value = from_str(&init_line).expect("valid json");
    assert_eq!(
        init_json["result"]["serverInfo"]["name"].as_str(),
        Some("euv-darkroom")
    );
    let notif: Option<String> = McpServer::handle_line(
        &mut engine,
        r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
    );
    assert!(notif.is_none());
    let list_line: String = McpServer::handle_line(
        &mut engine,
        r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#,
    )
    .expect("tools/list replies");
    let list_json: Value = from_str(&list_line).expect("valid json");
    assert_eq!(
        list_json["result"]["tools"].as_array().map(Vec::len),
        Some(92)
    );
    let call_line: String = McpServer::handle_line(
        &mut engine,
        r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"session.create_photo","arguments":{"session_id":"p1","width":24,"height":16,"fill_rgba":[0.2,0.4,0.6,1.0]}}}"#,
    )
    .expect("tools/call replies");
    let call_json: Value = from_str(&call_line).expect("valid json");
    assert_eq!(call_json["result"]["isError"].as_bool(), Some(false));
    let expected_uri: String = ["darkroom:", "", "session", "p1"].join("/");
    let res_list: String = McpServer::handle_line(
        &mut engine,
        r#"{"jsonrpc":"2.0","id":4,"method":"resources/list"}"#,
    )
    .expect("resources/list replies");
    let res_json: Value = from_str(&res_list).expect("valid json");
    assert_eq!(
        res_json["result"]["resources"][0]["uri"].as_str(),
        Some(expected_uri.as_str())
    );
    let read_req: String = json!({
        "jsonrpc": "2.0",
        "id": 5,
        "method": "resources/read",
        "params": {"uri": expected_uri}
    })
    .to_string();
    let read_line: String =
        McpServer::handle_line(&mut engine, &read_req).expect("resources/read replies");
    let read_json: Value = from_str(&read_line).expect("valid json");
    let summary_text: &str = read_json["result"]["contents"][0]["text"]
        .as_str()
        .expect("summary text");
    let summary: Value = from_str(summary_text).expect("summary json");
    assert_eq!(summary["width"].as_u64(), Some(24));
    assert_eq!(summary["height"].as_u64(), Some(16));
}

#[test]
fn photo_ps_develop_scopes_and_export_via_agent_calls() {
    let dir = tempdir().expect("tempdir");
    let out_png: String = dir.path().join("graded.png").to_string_lossy().to_string();
    let out_proj: String = dir
        .path()
        .join("project.darkroom")
        .to_string_lossy()
        .to_string();
    let mut engine: AgentEngine = AgentEngine::new();
    let r1: AgentResponse = engine.call(AgentRequest::new(
        "session.create_photo".to_string(),
        Some("art".to_string()),
        json!({"width": 32, "height": 24, "fill_rgba": [0.15, 0.25, 0.35, 1.0]}),
    ));
    assert!(r1.get_ok());
    let r_layer: AgentResponse = engine.call(AgentRequest::new(
        "layer.add".to_string(),
        Some("art".to_string()),
        json!({"name": "Highlight", "fill_rgba": [0.5, 0.4, 0.3, 1.0]}),
    ));
    assert!(r_layer.get_ok());
    let r_props: AgentResponse = engine.call(AgentRequest::new(
        "layer.set_props".to_string(),
        Some("art".to_string()),
        json!({"blend": "vivid_light", "opacity": 0.75, "fill_opacity": 0.8, "lock_alpha": true}),
    ));
    assert!(r_props.get_ok());
    let r_adj: AgentResponse = engine.call(AgentRequest::new(
        "layer.add_adjustment".to_string(),
        Some("art".to_string()),
        json!({
            "name": "Exposure Lift",
            "add_new": true,
            "adjustment": {"kind": "exposure", "exposure": 0.5, "offset": 0.0, "gamma": 1.0}
        }),
    ));
    assert!(r_adj.get_ok());
    let r_lasso: AgentResponse = engine.call(AgentRequest::new(
        "selection.lasso".to_string(),
        Some("art".to_string()),
        json!({"points": [[4.0, 4.0], [28.0, 4.0], [28.0, 20.0], [4.0, 20.0]]}),
    ));
    assert!(r_lasso.get_ok());
    let r_edge: AgentResponse = engine.call(AgentRequest::new(
        "selection.refine".to_string(),
        Some("art".to_string()),
        json!({"action": "edge_refine", "radius": 2, "eps": 0.01}),
    ));
    assert!(r_edge.get_ok());
    let r_freq: AgentResponse = engine.call(AgentRequest::new(
        "layer.frequency_separation".to_string(),
        Some("art".to_string()),
        json!({"radius": 2}),
    ));
    assert!(r_freq.get_ok());
    let r_chan: AgentResponse = engine.call(AgentRequest::new(
        "selection.channel".to_string(),
        Some("art".to_string()),
        json!({"action": "save", "name": "MaskA"}),
    ));
    assert!(r_chan.get_ok());
    let r_denoise: AgentResponse = engine.call(AgentRequest::new(
        "develop.denoise".to_string(),
        Some("art".to_string()),
        json!({"profile": {"method": "guided_filter", "luma_strength": 0.4, "chroma_strength": 0.3, "radius": 2, "detail_preserve": 0.5}}),
    ));
    assert!(r_denoise.get_ok());
    let r_probe: AgentResponse = engine.call(AgentRequest::new(
        "inspect.probe_color".to_string(),
        Some("art".to_string()),
        json!({"x": 16, "y": 12, "radius": 1}),
    ));
    assert!(r_probe.get_ok());
    assert!(r_probe.get_result()["sample"]["hex"].as_str().is_some());
    assert!(r_probe.get_result()["sample"]["oklab"].is_array());
    let r_scopes: AgentResponse = engine.call(AgentRequest::new(
        "inspect.scopes".to_string(),
        Some("art".to_string()),
        json!({"scope_width": 32, "scope_height": 16, "vectorscope_size": 16}),
    ));
    assert!(r_scopes.get_ok());
    assert_eq!(
        r_scopes.get_result()["zones"].as_array().map(Vec::len),
        Some(11)
    );
    let r_cov: AgentResponse = engine.call(AgentRequest::new(
        "inspect.coverage".to_string(),
        Some("art".to_string()),
        json!({}),
    ));
    assert!(r_cov.get_ok());
    assert!(
        r_cov.get_result()["selection"]["positive"]
            .as_u64()
            .unwrap_or(0)
            > 0
    );
    let r_save: AgentResponse = engine.call(AgentRequest::new(
        "session.save_project".to_string(),
        Some("art".to_string()),
        json!({"path": out_proj, "v4": true}),
    ));
    assert!(r_save.get_ok());
    let r_export: AgentResponse = engine.call(AgentRequest::new(
        "session.export_image".to_string(),
        Some("art".to_string()),
        json!({"path": out_png}),
    ));
    assert!(r_export.get_ok());
    let r_meta: AgentResponse = engine.call(AgentRequest::new(
        "inspect.metadata".to_string(),
        None,
        json!({"path": out_png}),
    ));
    assert!(r_meta.get_ok());
    assert_eq!(r_meta.get_result()["metadata"]["width"].as_u64(), Some(32));
}

#[test]
fn astro_stack_and_star_metrics_via_agent_calls() {
    let mut engine: AgentEngine = AgentEngine::new();
    let r_new: AgentResponse = engine.call(AgentRequest::new(
        "session.create_photo".to_string(),
        Some("sky".to_string()),
        json!({"width": 32, "height": 32, "fill_rgba": [0.05, 0.05, 0.06, 1.0]}),
    ));
    assert!(r_new.get_ok());
    let r_dot: AgentResponse = engine.call(AgentRequest::new(
        "paint.stroke".to_string(),
        Some("sky".to_string()),
        json!({"tool": "brush", "points": [[16.0, 16.0]], "radius": 2.0, "hardness": 0.4, "flow": 1.0, "color": [1.0, 1.0, 1.0, 1.0]}),
    ));
    assert!(r_dot.get_ok());
    let r_dup1: AgentResponse = engine.call(AgentRequest::new(
        "layer.duplicate".to_string(),
        Some("sky".to_string()),
        json!({}),
    ));
    assert!(r_dup1.get_ok());
    let r_dup2: AgentResponse = engine.call(AgentRequest::new(
        "layer.duplicate".to_string(),
        Some("sky".to_string()),
        json!({}),
    ));
    assert!(r_dup2.get_ok());
    let r_an: AgentResponse = engine.call(AgentRequest::new(
        "astro.analyze".to_string(),
        Some("sky".to_string()),
        json!({}),
    ));
    assert!(r_an.get_ok());
    assert_eq!(r_an.get_result()["used"].as_u64(), Some(3));
    let r_stack: AgentResponse = engine.call(AgentRequest::new(
        "astro.stack".to_string(),
        Some("sky".to_string()),
        json!({"options": {"registration": "None", "combine": "Winsorized", "keep": 1.0, "local": false, "search_radius": 4, "grid_size": 2, "kappa_low": 2.5, "kappa_high": 2.5, "sky_norm": "None", "resample": "bilinear"}}),
    ));
    assert!(r_stack.get_ok());
    assert_eq!(r_stack.get_result()["used"].as_u64(), Some(3));
    let r_stars: AgentResponse = engine.call(AgentRequest::new(
        "astro.measure_stars".to_string(),
        Some("sky".to_string()),
        json!({"sigma": 3.0}),
    ));
    assert!(r_stars.get_ok());
    assert!(r_stars.get_result()["count"].as_u64().unwrap_or(0) >= 1);
    let r_wav: AgentResponse = engine.call(AgentRequest::new(
        "astro.wavelets".to_string(),
        Some("sky".to_string()),
        json!({"mode": "oklab", "gains": [0.2, 0.1, 0.0, 0.0, 0.0, 0.0]}),
    ));
    assert!(r_wav.get_ok());
}

#[test]
fn video_multitrack_chromakey_grade_and_scopes_via_agent_calls() {
    let mut engine: AgentEngine = AgentEngine::new();
    let r_v: AgentResponse = engine.call(AgentRequest::new(
        "video.create".to_string(),
        Some("vid".to_string()),
        json!({"name": "Commercial Cut", "width": 48, "height": 32, "fps": 24.0, "aspect": "16:9"}),
    ));
    assert!(r_v.get_ok());
    let track1: u64 = r_v.get_result()["track_id"].as_u64().expect("track_id");
    let r_bg: AgentResponse = engine.call(AgentRequest::new(
        "video.add_clip".to_string(),
        Some("vid".to_string()),
        json!({
            "track_id": track1,
            "name": "Blue Backdrop",
            "kind": {"SolidColor": {"rgba": [0.1, 0.2, 0.9, 1.0]}},
            "start_sec": 0.0,
            "duration_sec": 2.0
        }),
    ));
    assert!(r_bg.get_ok());
    let bg_id: u64 = r_bg.get_result()["clip_id"].as_u64().expect("bg_id");
    let r_t2: AgentResponse = engine.call(AgentRequest::new(
        "video.add_track".to_string(),
        Some("vid".to_string()),
        json!({"name": "Green Screen Overlay", "kind": "video"}),
    ));
    assert!(r_t2.get_ok());
    let track2: u64 = r_t2.get_result()["track_id"].as_u64().expect("track2");
    let r_fg: AgentResponse = engine.call(AgentRequest::new(
        "video.add_clip".to_string(),
        Some("vid".to_string()),
        json!({
            "track_id": track2,
            "name": "Green Screen",
            "kind": {"SolidColor": {"rgba": [0.05, 0.95, 0.05, 1.0]}},
            "start_sec": 0.0,
            "duration_sec": 2.0
        }),
    ));
    assert!(r_fg.get_ok());
    let fg_id: u64 = r_fg.get_result()["clip_id"].as_u64().expect("fg_id");
    let r_mask: AgentResponse = engine.call(AgentRequest::new(
        "video.add_mask".to_string(),
        Some("vid".to_string()),
        json!({
            "clip_id": fg_id,
            "mask": {
                "id": 0,
                "name": "Chroma Key",
                "invert": false,
                "feather_px": 1.0,
                "opacity": 1.0,
                "affect_alpha": true,
                "shape": {"ChromaKey": {"key_rgb": [0.05, 0.95, 0.05], "tolerance": 0.25, "softness": 0.05, "spill_suppress": 0.8}},
                "keyframes": []
            }
        }),
    ));
    assert!(r_mask.get_ok());
    let r_split: AgentResponse = engine.call(AgentRequest::new(
        "video.split_clip".to_string(),
        Some("vid".to_string()),
        json!({"clip_id": bg_id, "split_sec": 1.0}),
    ));
    assert!(r_split.get_ok());
    let r_at: AgentResponse = engine.call(AgentRequest::new(
        "video.add_track".to_string(),
        Some("vid".to_string()),
        json!({"name": "Music", "kind": "audio"}),
    ));
    assert!(r_at.get_ok());
    let at_id: u64 = r_at.get_result()["track_id"].as_u64().expect("at_id");
    let r_ac: AgentResponse = engine.call(AgentRequest::new(
        "video.add_audio_clip".to_string(),
        Some("vid".to_string()),
        json!({"track_id": at_id, "name": "BGM", "path": "/tmp/bgm.mp3", "start_sec": 0.0, "duration_sec": 2.0, "gain": 0.8}),
    ));
    assert!(r_ac.get_ok());
    let r_amix: AgentResponse = engine.call(AgentRequest::new(
        "video.set_audio_track".to_string(),
        Some("vid".to_string()),
        json!({"track_id": at_id, "gain": 0.9, "muted": false, "solo": false}),
    ));
    assert!(r_amix.get_ok());
    let r_frame: AgentResponse = engine.call(AgentRequest::new(
        "video.render_frame".to_string(),
        Some("vid".to_string()),
        json!({"time_sec": 0.5, "to_photo_session": "frame_still", "include_scopes": true}),
    ));
    assert!(r_frame.get_ok());
    assert_eq!(r_frame.get_result()["frame_width"].as_u64(), Some(48));
    let r_probe: AgentResponse = engine.call(AgentRequest::new(
        "inspect.probe_color".to_string(),
        Some("frame_still".to_string()),
        json!({"x": 24, "y": 16}),
    ));
    assert!(r_probe.get_ok());
    let lin: &Vec<Value> = r_probe.get_result()["sample"]["linear_rgba"]
        .as_array()
        .expect("linear_rgba");
    let b: f64 = lin[2].as_f64().expect("b");
    let g: f64 = lin[1].as_f64().expect("g");
    assert!(b > 0.7 && g < 0.4);
}

#[test]
fn pipeline_run_commits_all_steps_and_rolls_back_atomically_on_failure() {
    let mut engine: AgentEngine = AgentEngine::new();
    let r_ok: AgentResponse = engine.call(AgentRequest::new(
        "pipeline.run".to_string(),
        None,
        json!({
            "steps": [
                {"tool": "session.create_photo", "args": {"session_id": "tx", "width": 16, "height": 16, "fill_rgba": [0.2, 0.2, 0.2, 1.0]}},
                {"tool": "layer.add", "args": {"name": "Layer 2", "fill_rgba": [0.8, 0.1, 0.1, 1.0]}},
                {"tool": "layer.set_props", "args": {"blend": "screen", "opacity": 0.5}}
            ]
        }),
    ));
    assert!(r_ok.get_ok());
    assert_eq!(r_ok.get_result()["completed"].as_u64(), Some(3));
    assert_eq!(engine.photo_document("tx").expect("doc").layers().len(), 2);
    let r_fail: AgentResponse = engine.call(AgentRequest::new(
        "pipeline.run".to_string(),
        Some("tx".to_string()),
        json!({
            "steps": [
                {"tool": "layer.add", "args": {"name": "Temp Layer", "fill_rgba": [0.1, 0.9, 0.1, 1.0]}},
                {"tool": "layer.set_props", "args": {"blend": "nonexistent_blend_mode"}}
            ]
        }),
    ));
    assert!(!r_fail.get_ok());
    assert_eq!(r_fail.get_result()["failed_step"].as_u64(), Some(1));
    assert_eq!(r_fail.get_result()["rolled_back"].as_bool(), Some(true));
    assert_eq!(engine.photo_document("tx").expect("doc").layers().len(), 2);
}
