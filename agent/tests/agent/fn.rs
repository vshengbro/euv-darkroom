use super::*;

#[test]
fn catalog_lists_237_unique_tools_with_valid_json_schemas() {
    let defs: Vec<ToolDefinition> = ToolCatalog::all();
    assert_eq!(defs.len(), 237);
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
    assert_eq!(parsed.as_array().map(Vec::len), Some(237));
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
        Some(237)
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

#[test]
fn psd_export_does_not_double_apply_layer_mask() {
    let dir = tempdir().expect("tempdir");
    let psd_path: String = dir.path().join("masked.psd").to_string_lossy().to_string();
    let mut engine: AgentEngine = AgentEngine::new();
    assert!(
        engine
            .call(AgentRequest::new(
                "session.create_photo".to_string(),
                Some("m".to_string()),
                json!({"width": 16, "height": 16, "fill_rgba": [0.0, 0.0, 0.0, 1.0]}),
            ))
            .get_ok()
    );
    assert!(
        engine
            .call(AgentRequest::new(
                "layer.add".to_string(),
                Some("m".to_string()),
                json!({"name": "Red", "fill_rgba": [0.8, 0.1, 0.1, 1.0]}),
            ))
            .get_ok()
    );
    assert!(
        engine
            .call(AgentRequest::new(
                "selection.rect".to_string(),
                Some("m".to_string()),
                json!({"x": 0, "y": 0, "width": 8, "height": 16}),
            ))
            .get_ok()
    );
    assert!(
        engine
            .call(AgentRequest::new(
                "layer.mask_action".to_string(),
                Some("m".to_string()),
                json!({"action": "reveal_selection"}),
            ))
            .get_ok()
    );
    assert!(
        engine
            .call(AgentRequest::new(
                "session.export_image".to_string(),
                Some("m".to_string()),
                json!({"path": psd_path}),
            ))
            .get_ok()
    );
    assert!(
        engine
            .call(AgentRequest::new(
                "session.open_file".to_string(),
                Some("m2".to_string()),
                json!({"path": psd_path}),
            ))
            .get_ok()
    );
    assert!(
        engine
            .call(AgentRequest::new(
                "layer.mask_action".to_string(),
                Some("m2".to_string()),
                json!({"action": "toggle"}),
            ))
            .get_ok()
    );
    let probe: AgentResponse = engine.call(AgentRequest::new(
        "inspect.probe_color".to_string(),
        Some("m2".to_string()),
        json!({"x": 12, "y": 8}),
    ));
    assert!(probe.get_ok());
    let r: f64 = probe.get_result()["sample"]["linear_rgba"][0]
        .as_f64()
        .unwrap();
    assert!(r > 0.65);
}

#[test]
fn develop_extract_bg_division_reduce_stars_and_atomic_layer_set_props() {
    let mut engine: AgentEngine = AgentEngine::new();
    assert!(
        engine
            .call(AgentRequest::new(
                "session.create_photo".to_string(),
                Some("dev".to_string()),
                json!({"width": 32, "height": 32, "fill_rgba": [0.1, 0.1, 0.1, 1.0]}),
            ))
            .get_ok()
    );
    assert!(
        engine
            .call(AgentRequest::new(
                "paint.stroke".to_string(),
                Some("dev".to_string()),
                json!({"tool": "brush", "points": [[16.0, 16.0]], "radius": 1.0, "hardness": 1.0, "flow": 1.0, "color": [1.0, 1.0, 1.0, 1.0]}),
            ))
            .get_ok()
    );
    let before: AgentResponse = engine.call(AgentRequest::new(
        "inspect.probe_color".to_string(),
        Some("dev".to_string()),
        json!({"x": 16, "y": 16}),
    ));
    let before_r: f64 = before.get_result()["sample"]["linear_rgba"][0]
        .as_f64()
        .unwrap();
    let rs: AgentResponse = engine.call(AgentRequest::new(
        "develop.adjust".to_string(),
        Some("dev".to_string()),
        json!({"reduce_stars": 0.9, "star_threshold": 0.1}),
    ));
    assert!(rs.get_ok());
    let after: AgentResponse = engine.call(AgentRequest::new(
        "inspect.probe_color".to_string(),
        Some("dev".to_string()),
        json!({"x": 16, "y": 16}),
    ));
    let after_r: f64 = after.get_result()["sample"]["linear_rgba"][0]
        .as_f64()
        .unwrap();
    assert!(after_r < before_r * 0.8);

    assert!(
        engine
            .call(AgentRequest::new(
                "paint.gradient_fill".to_string(),
                Some("dev".to_string()),
                json!({
                    "start": [0.0, 0.0],
                    "end": [32.0, 0.0],
                    "shape": "linear",
                    "stops": [
                        {"pos": 0.0, "rgba": [0.2, 0.2, 0.2, 1.0]},
                        {"pos": 1.0, "rgba": [0.8, 0.8, 0.8, 1.0]}
                    ]
                }),
            ))
            .get_ok()
    );
    let bg_div: AgentResponse = engine.call(AgentRequest::new(
        "develop.extract_background".to_string(),
        Some("dev".to_string()),
        json!({"degree": 1, "subtract": false}),
    ));
    assert!(bg_div.get_ok());
    assert_eq!(bg_div.get_result()["subtract"].as_bool(), Some(false));
    let left_p: f64 = engine
        .call(AgentRequest::new(
            "inspect.probe_color".to_string(),
            Some("dev".to_string()),
            json!({"x": 2, "y": 16}),
        ))
        .get_result()["sample"]["linear_rgba"][0]
        .as_f64()
        .unwrap();
    let right_p: f64 = engine
        .call(AgentRequest::new(
            "inspect.probe_color".to_string(),
            Some("dev".to_string()),
            json!({"x": 29, "y": 16}),
        ))
        .get_result()["sample"]["linear_rgba"][0]
        .as_f64()
        .unwrap();
    assert!((left_p - right_p).abs() < 0.08);

    let orig_name: String = engine.photo_document("dev").unwrap().layers()[0]
        .get_name_ref()
        .clone();
    let bad_props: AgentResponse = engine.call(AgentRequest::new(
        "layer.set_props".to_string(),
        Some("dev".to_string()),
        json!({"name": "MustNotPersist", "blend": "invalid_mode_xyz"}),
    ));
    assert!(!bad_props.get_ok());
    assert_eq!(
        engine.photo_document("dev").unwrap().layers()[0].get_name_ref(),
        &orig_name
    );
}

#[test]
fn video_set_clip_props_speed_track_motion_clip_isolation_and_mcp_notifications() {
    let mut engine: AgentEngine = AgentEngine::new();
    let notif_cancel: Option<String> = McpServer::handle_line(
        &mut engine,
        r#"{"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":99}}"#,
    );
    assert!(notif_cancel.is_none());
    let notif_unknown: Option<String> = McpServer::handle_line(
        &mut engine,
        r#"{"jsonrpc":"2.0","method":"notifications/custom_event","params":{}}"#,
    );
    assert!(notif_unknown.is_none());

    let created: AgentResponse = engine.call(AgentRequest::new(
        "video.create".to_string(),
        Some("vspeed".to_string()),
        json!({"width": 64, "height": 64, "fps": 10.0}),
    ));
    assert!(created.get_ok());
    let tid: u64 = created.get_result()["track_id"].as_u64().unwrap();
    let added: AgentResponse = engine.call(AgentRequest::new(
        "video.add_clip".to_string(),
        Some("vspeed".to_string()),
        json!({
            "track_id": tid,
            "kind": {"SolidColor": {"rgba": [0.2, 0.3, 0.4, 1.0]}},
            "start_sec": 0.0,
            "duration_sec": 4.0
        }),
    ));
    let cid: u64 = added.get_result()["clip_id"].as_u64().unwrap();
    let spd: AgentResponse = engine.call(AgentRequest::new(
        "video.set_clip_props".to_string(),
        Some("vspeed".to_string()),
        json!({"clip_id": cid, "speed": 2.0}),
    ));
    assert!(spd.get_ok());
    let summary: AgentResponse = engine.call(AgentRequest::new(
        "inspect.summary".to_string(),
        Some("vspeed".to_string()),
        json!({}),
    ));
    assert!((summary.get_result()["duration_sec"].as_f64().unwrap() - 2.0).abs() < 1.0e-5);

    let mut vs: VideoSession =
        VideoSession::new(TimelineProject::new("TrackIso".to_string(), 64, 64, 10.0));
    let mut frames: Vec<Rgba32FImage> = Vec::new();
    for k in 0..5 {
        let shift: f32 = k as f32 * 3.0;
        let img: Rgba32FImage = Rgba32FImage::from_fn(64, 64, |x: u32, y: u32| {
            let dx: f32 = x as f32 - (20.0 + shift);
            let dy: f32 = y as f32 - 32.0;
            let v: f32 = 0.1 + 0.85 * (-(dx * dx + dy * dy) / 18.0).exp();
            Rgba([v, v, v, 1.0])
        });
        frames.push(img);
    }
    vs.register_memory_source("moving".to_string(), frames);
    vs.register_memory_source(
        "wide".to_string(),
        vec![Rgba32FImage::from_pixel(
            128,
            64,
            Rgba([0.5, 0.5, 0.5, 1.0]),
        )],
    );
    let t_base: u64 = vs.get_project().get_video_tracks()[0].get_id();
    let t_cover: u64 = vs.add_video_track("Cover".to_string(), false);
    let tracked_id: u64 = vs
        .add_video_clip(
            t_base,
            VideoClip::with_kind(
                0,
                "Target".to_string(),
                ClipKind::MemoryFrames {
                    source_id: "moving".to_string(),
                    fps: 10.0,
                },
                0.0,
                0.0,
                0.5,
            ),
        )
        .unwrap();
    let wide_id: u64 = vs
        .add_video_clip(
            t_base,
            VideoClip::with_kind(
                0,
                "Wide".to_string(),
                ClipKind::MemoryFrames {
                    source_id: "wide".to_string(),
                    fps: 10.0,
                },
                1.0,
                0.0,
                1.0,
            ),
        )
        .unwrap();
    vs.add_video_clip(
        t_cover,
        VideoClip::with_kind(
            0,
            "OpaqueCover".to_string(),
            ClipKind::SolidColor {
                rgba: [0.0, 0.0, 0.0, 1.0],
            },
            0.0,
            0.0,
            2.0,
        ),
    )
    .unwrap();
    engine.attach_video("viso".to_string(), vs);
    let r_aspect: AgentResponse = engine.call(AgentRequest::new(
        "video.set_clip_props".to_string(),
        Some("viso".to_string()),
        json!({"clip_id": wide_id, "aspect": "1:1"}),
    ));
    assert!(r_aspect.get_ok());
    let wide_crop_w: f32 = engine
        .video_session("viso")
        .unwrap()
        .find_clip(wide_id)
        .unwrap()
        .get_crop()
        .get_width();
    assert!((wide_crop_w - 0.5).abs() < 1.0e-4);
    let r_track: AgentResponse = engine.call(AgentRequest::new(
        "video.track_motion".to_string(),
        Some("viso".to_string()),
        json!({
            "clip_id": tracked_id,
            "frame_count": 5,
            "patch": {"x": 12.0 / 64.0, "y": 24.0 / 64.0, "width": 16.0 / 64.0, "height": 16.0 / 64.0, "search_radius": 8}
        }),
    ));
    assert!(r_track.get_ok());
    let pts: &Vec<Value> = r_track.get_result()["points"].as_array().unwrap();
    assert_eq!(pts.len(), 5);
    let last_dx_px: f64 = pts[4]["dx"].as_f64().unwrap() * 64.0;
    assert!((last_dx_px - 12.0).abs() < 1.0);
}
