use super::*;

fn decode_base64_oracle(input: &str) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::with_capacity(input.len() * 3 / 4);
    let mut buf: u32 = 0;
    let mut bits: u32 = 0;
    for byte in input.bytes() {
        let val: u32 = match byte {
            b'A'..=b'Z' => u32::from(byte - b'A'),
            b'a'..=b'z' => u32::from(byte - b'a') + 26,
            b'0'..=b'9' => u32::from(byte - b'0') + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' | b'\n' | b'\r' | b' ' | b'\t' => continue,
            other => panic!("unexpected base64 byte: {other}"),
        };
        buf = (buf << 6) | val;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((buf >> bits) & 0xFF) as u8);
        }
    }
    out
}

fn check_no_opaque_object(tool: &str, path: &str, schema: &Value) {
    let is_open_dynamic: bool =
        schema.get("additionalProperties").and_then(Value::as_bool) == Some(true);
    let is_obj_type: bool = match schema.get("type") {
        Some(Value::String(s)) => s == "object",
        Some(Value::Array(arr)) => arr.iter().any(|v: &Value| v.as_str() == Some("object")),
        _ => false,
    };
    if is_obj_type && !is_open_dynamic {
        let has_structure: bool = schema.get("properties").is_some()
            || schema.get("oneOf").is_some()
            || schema.get("anyOf").is_some();
        assert!(
            has_structure,
            "opaque object schema without properties/oneOf at {tool}:{path}: {schema}"
        );
    }
    if let Some(props) = schema.get("properties").and_then(Value::as_object) {
        for (k, v) in props {
            let next: String = if path.is_empty() {
                k.clone()
            } else {
                format!("{path}.{k}")
            };
            check_no_opaque_object(tool, &next, v);
        }
    }
    if let Some(items) = schema.get("items") {
        let next: String = format!("{path}[]");
        check_no_opaque_object(tool, &next, items);
    }
    for key in ["oneOf", "anyOf"] {
        if let Some(variants) = schema.get(key).and_then(Value::as_array) {
            for (i, v) in variants.iter().enumerate() {
                let next: String = format!("{path}<{key}[{i}]>");
                check_no_opaque_object(tool, &next, v);
            }
        }
    }
}

#[test]
fn r52_nested_json_schemas_and_pinpoint_validation() {
    let defs: Vec<ToolDefinition> = ToolCatalog::all();
    assert!(
        defs.len() >= 106,
        "expected >=106 tools, got {}",
        defs.len()
    );
    for def in &defs {
        let schema: &Value = def.get_input_schema();
        if let Some(props) = schema.get("properties").and_then(Value::as_object) {
            for (key, prop_schema) in props {
                check_no_opaque_object(def.get_name(), key, prop_schema);
            }
        }
    }
    let find_schema = |name: &str| -> Value {
        defs.iter()
            .find(|d: &&ToolDefinition| d.get_name() == name)
            .unwrap_or_else(|| panic!("missing tool {name}"))
            .get_input_schema()
            .clone()
    };
    let dev_adj: Value = find_schema("develop.adjust");
    assert!(dev_adj["properties"]["adjustments"]["properties"]["exposure"]["minimum"].is_number());
    let dev_grade: Value = find_schema("develop.color_grade");
    assert!(
        dev_grade["properties"]["grade"]["properties"]["wheels"]["properties"]["shadows"]
            ["properties"]["hue_deg"]
            .is_object()
    );
    let tone_enums: &Vec<Value> =
        dev_grade["properties"]["grade"]["properties"]["tone_map"]["enum"]
            .as_array()
            .expect("tone_map enum");
    assert!(
        tone_enums
            .iter()
            .any(|v: &Value| v.as_str() == Some("aces"))
    );
    assert!(
        tone_enums
            .iter()
            .any(|v: &Value| v.as_str() == Some("ag_x"))
    );
    let export_schema: Value = find_schema("session.export_image");
    assert_eq!(
        export_schema["properties"]["options"]["properties"]["jpeg_quality"]["maximum"].as_u64(),
        Some(100)
    );
    let mask_schema: Value = find_schema("video.add_mask");
    assert_eq!(
        mask_schema["properties"]["mask"]["properties"]["shape"]["oneOf"]
            .as_array()
            .map(Vec::len),
        Some(5)
    );
    let mut engine: AgentEngine = AgentEngine::new();
    let r_new: AgentResponse = engine.call(AgentRequest::new(
        "session.create_photo".to_string(),
        Some("val".to_string()),
        json!({"width": 16, "height": 16, "fill_rgba": [0.2, 0.3, 0.4, 1.0]}),
    ));
    assert!(r_new.get_ok());
    let r_bad_type: AgentResponse = engine.call(AgentRequest::new(
        "develop.adjust".to_string(),
        Some("val".to_string()),
        json!({"adjustments": {"exposure": "too_bright"}}),
    ));
    assert!(!r_bad_type.get_ok());
    let err_type: &str = r_bad_type.error().expect("pinpoint type error");
    assert!(
        err_type.contains("adjustments.exposure") && err_type.contains("number"),
        "unexpected error: {err_type}"
    );
    let r_bad_bound: AgentResponse = engine.call(AgentRequest::new(
        "session.export_image".to_string(),
        Some("val".to_string()),
        json!({"path": "/tmp/never_written.png", "options": {"jpeg_quality": 150}}),
    ));
    assert!(!r_bad_bound.get_ok());
    let err_bound: &str = r_bad_bound.error().expect("pinpoint bound error");
    assert!(
        err_bound.contains("options.jpeg_quality") && err_bound.contains("100"),
        "unexpected error: {err_bound}"
    );
    let r_bad_enum: AgentResponse = engine.call(AgentRequest::new(
        "develop.color_grade".to_string(),
        Some("val".to_string()),
        json!({"grade": {"tone_map": "bogus_curve"}}),
    ));
    assert!(!r_bad_enum.get_ok());
    let err_enum: &str = r_bad_enum.error().expect("pinpoint enum error");
    assert!(
        err_enum.contains("grade.tone_map"),
        "unexpected error: {err_enum}"
    );
    let r_partial_ok: AgentResponse = engine.call(AgentRequest::new(
        "develop.adjust".to_string(),
        Some("val".to_string()),
        json!({"adjustments": {"exposure": 0.5}}),
    ));
    assert!(
        r_partial_ok.get_ok(),
        "partial Adjustments with defaults should succeed: {:?}",
        r_partial_ok.error()
    );
}

#[test]
fn r53_multimodal_preview_image_and_mcp_blob_resources() {
    let mut engine: AgentEngine = AgentEngine::new();
    let img: Rgba32FImage = Rgba32FImage::from_fn(64, 32, |x: u32, _y: u32| {
        if x < 32 {
            Rgba([0.8, 0.1, 0.1, 1.0])
        } else {
            Rgba([0.1, 0.2, 0.9, 1.0])
        }
    });
    let r_new: AgentResponse = engine.call(AgentRequest::new(
        "session.create_photo".to_string(),
        Some("vis".to_string()),
        json!({"width": 64, "height": 32, "fill_rgba": [0.8, 0.1, 0.1, 1.0]}),
    ));
    assert!(r_new.get_ok());
    let mut doc: Document = engine.take_photo("vis").expect("photo");
    let _: Result<(), String> = doc.edit(Edit::Replace(img));
    engine.attach_photo("vis".to_string(), doc);
    let r_png: AgentResponse = engine.call(AgentRequest::new(
        "inspect.preview_image".to_string(),
        Some("vis".to_string()),
        json!({"max_dim": 32, "format": "png", "include_scopes_overlay": false}),
    ));
    assert!(r_png.get_ok(), "preview failed: {:?}", r_png.error());
    assert_eq!(r_png.get_result()["width"].as_u64(), Some(32));
    assert_eq!(r_png.get_result()["height"].as_u64(), Some(16));
    assert_eq!(r_png.get_result()["mime_type"].as_str(), Some("image/png"));
    let png_b64: &str = r_png.get_result()["data_base64"].as_str().expect("b64");
    let png_bytes: Vec<u8> = decode_base64_oracle(png_b64);
    assert_eq!(&png_bytes[..8], &[137, 80, 78, 71, 13, 10, 26, 10]);
    let decoded_png: DynamicImage = load_from_memory(&png_bytes).expect("valid png");
    assert_eq!(decoded_png.dimensions(), (32, 16));
    let r_jpg: AgentResponse = engine.call(AgentRequest::new(
        "inspect.preview_image".to_string(),
        Some("vis".to_string()),
        json!({"max_dim": 32, "format": "jpeg"}),
    ));
    assert!(r_jpg.get_ok());
    assert_eq!(r_jpg.get_result()["mime_type"].as_str(), Some("image/jpeg"));
    let jpg_bytes: Vec<u8> =
        decode_base64_oracle(r_jpg.get_result()["data_base64"].as_str().expect("jpg b64"));
    assert_eq!(&jpg_bytes[..2], &[0xFF, 0xD8]);
    let r_ov: AgentResponse = engine.call(AgentRequest::new(
        "inspect.preview_image".to_string(),
        Some("vis".to_string()),
        json!({"max_dim": 64, "format": "png", "include_scopes_overlay": true}),
    ));
    assert!(r_ov.get_ok());
    let ov_bytes: Vec<u8> =
        decode_base64_oracle(r_ov.get_result()["data_base64"].as_str().expect("ov b64"));
    let ov_img: DynamicImage = load_from_memory(&ov_bytes).expect("valid overlay png");
    assert!(ov_img.dimensions().0 >= 64);
    let mcp_call: String = McpServer::handle_line(
        &mut engine,
        r#"{"jsonrpc":"2.0","id":10,"method":"tools/call","params":{"name":"inspect.preview_image","arguments":{"session_id":"vis","max_dim":32,"format":"png"}}}"#,
    )
    .expect("mcp reply");
    let mcp_json: Value = from_str(&mcp_call).expect("json");
    let blocks: &Vec<Value> = mcp_json["result"]["content"].as_array().expect("content");
    assert_eq!(blocks.len(), 2);
    assert_eq!(blocks[0]["type"].as_str(), Some("text"));
    assert_eq!(blocks[1]["type"].as_str(), Some("image"));
    assert_eq!(blocks[1]["mimeType"].as_str(), Some("image/png"));
    let mcp_png: Vec<u8> = decode_base64_oracle(blocks[1]["data"].as_str().expect("image data"));
    assert_eq!(&mcp_png[..8], &[137, 80, 78, 71, 13, 10, 26, 10]);
    let preview_uri: String = ["darkroom:", "", "session", "vis", "preview.png"].join("/");
    let scopes_uri: String = ["darkroom:", "", "session", "vis", "scopes.png"].join("/");
    let res_list: Value = from_str(
        &McpServer::handle_line(
            &mut engine,
            r#"{"jsonrpc":"2.0","id":11,"method":"resources/list"}"#,
        )
        .expect("list"),
    )
    .expect("json");
    let uris: Vec<&str> = res_list["result"]["resources"]
        .as_array()
        .expect("resources")
        .iter()
        .filter_map(|r: &Value| r["uri"].as_str())
        .collect();
    assert!(uris.contains(&preview_uri.as_str()));
    assert!(uris.contains(&scopes_uri.as_str()));
    let tpl_list: Value = from_str(
        &McpServer::handle_line(
            &mut engine,
            r#"{"jsonrpc":"2.0","id":12,"method":"resources/templates/list"}"#,
        )
        .expect("templates"),
    )
    .expect("json");
    assert_eq!(
        tpl_list["result"]["resourceTemplates"]
            .as_array()
            .map(Vec::len),
        Some(3)
    );
    let read_preview: Value = from_str(
        &McpServer::handle_line(
            &mut engine,
            &json!({"jsonrpc": "2.0", "id": 13, "method": "resources/read", "params": {"uri": preview_uri}}).to_string(),
        )
        .expect("read preview"),
    )
    .expect("json");
    let blob_p: Vec<u8> = decode_base64_oracle(
        read_preview["result"]["contents"][0]["blob"]
            .as_str()
            .expect("blob"),
    );
    assert_eq!(&blob_p[..8], &[137, 80, 78, 71, 13, 10, 26, 10]);
    let read_scopes: Value = from_str(
        &McpServer::handle_line(
            &mut engine,
            &json!({"jsonrpc": "2.0", "id": 14, "method": "resources/read", "params": {"uri": scopes_uri}}).to_string(),
        )
        .expect("read scopes"),
    )
    .expect("json");
    let blob_s: Vec<u8> = decode_base64_oracle(
        read_scopes["result"]["contents"][0]["blob"]
            .as_str()
            .expect("blob"),
    );
    let scopes_img: DynamicImage = load_from_memory(&blob_s).expect("valid scopes png");
    assert!(scopes_img.dimensions().0 >= 256 && scopes_img.dimensions().1 >= 128);
}

#[test]
fn r54_mcp_2025_prompts_logging_cancellation_and_progress() {
    let mut engine: AgentEngine = AgentEngine::new();
    let init: Value = from_str(
        &McpServer::handle_line(
            &mut engine,
            r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#,
        )
        .expect("init"),
    )
    .expect("json");
    assert_eq!(
        init["result"]["protocolVersion"].as_str(),
        Some("2025-03-26")
    );
    assert!(init["result"]["capabilities"]["prompts"].is_object());
    assert!(init["result"]["capabilities"]["logging"].is_object());
    let prompts: Value = from_str(
        &McpServer::handle_line(
            &mut engine,
            r#"{"jsonrpc":"2.0","id":2,"method":"prompts/list"}"#,
        )
        .expect("prompts/list"),
    )
    .expect("json");
    let prompt_names: Vec<&str> = prompts["result"]["prompts"]
        .as_array()
        .expect("prompts array")
        .iter()
        .filter_map(|p: &Value| p["name"].as_str())
        .collect();
    for expected in [
        "raw_portrait_retouch",
        "astro_deep_sky_stack",
        "video_color_grade_cut",
        "ecommerce_product_cleanup",
        "hdr_landscape_merge",
    ] {
        assert!(
            prompt_names.contains(&expected),
            "missing prompt {expected}"
        );
    }
    let got_prompt: Value = from_str(
        &McpServer::handle_line(
            &mut engine,
            r#"{"jsonrpc":"2.0","id":3,"method":"prompts/get","params":{"name":"raw_portrait_retouch","arguments":{"path":"/photos/portrait.dng"}}}"#,
        )
        .expect("prompts/get"),
    )
    .expect("json");
    let prompt_text: &str = got_prompt["result"]["messages"][0]["content"]["text"]
        .as_str()
        .expect("prompt message text");
    assert!(prompt_text.contains("/photos/portrait.dng"));
    assert!(prompt_text.contains("develop.raw_open"));
    let log_ok: Value = from_str(
        &McpServer::handle_line(
            &mut engine,
            r#"{"jsonrpc":"2.0","id":4,"method":"logging/setLevel","params":{"level":"debug"}}"#,
        )
        .expect("logging/setLevel"),
    )
    .expect("json");
    assert!(log_ok["error"].is_null());
    let log_bad: Value = from_str(
        &McpServer::handle_line(
            &mut engine,
            r#"{"jsonrpc":"2.0","id":5,"method":"logging/setLevel","params":{"level":"verbose_invalid"}}"#,
        )
        .expect("bad level"),
    )
    .expect("json");
    assert_eq!(log_bad["error"]["code"].as_i64(), Some(-32602));
    let cancel_notif: Option<String> = McpServer::handle_line(
        &mut engine,
        r#"{"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":999,"reason":"user abort"}}"#,
    );
    assert!(cancel_notif.is_none());
    let cancelled_call: Value = from_str(
        &McpServer::handle_line(
            &mut engine,
            r#"{"jsonrpc":"2.0","id":999,"method":"tools/call","params":{"name":"system.capabilities","arguments":{}}}"#,
        )
        .expect("cancelled reply"),
    )
    .expect("json");
    assert!(cancelled_call["error"].is_object());
    let (notifs, reply_opt): (Vec<String>, Option<String>) =
        McpServer::handle_line_with_notifications(
            &mut engine,
            &json!({
                "jsonrpc": "2.0",
                "id": 6,
                "method": "tools/call",
                "params": {
                    "name": "pipeline.run",
                    "_meta": {"progressToken": "prog-1"},
                    "arguments": {
                        "steps": [
                            {"tool": "session.create_photo", "args": {"session_id": "p_prog", "width": 16, "height": 16, "fill_rgba": [0.2, 0.2, 0.2, 1.0]}},
                            {"tool": "layer.add", "args": {"name": "Top", "fill_rgba": [0.4, 0.4, 0.4, 1.0]}}
                        ]
                    }
                }
            })
            .to_string(),
        );
    assert!(reply_opt.is_some());
    assert_eq!(notifs.len(), 2);
    let n1: Value = from_str(&notifs[0]).expect("n1");
    let n2: Value = from_str(&notifs[1]).expect("n2");
    assert_eq!(n1["method"].as_str(), Some("notifications/progress"));
    assert_eq!(n1["params"]["progressToken"].as_str(), Some("prog-1"));
    assert_eq!(n1["params"]["progress"].as_u64(), Some(1));
    assert_eq!(n1["params"]["total"].as_u64(), Some(2));
    assert_eq!(n2["params"]["progress"].as_u64(), Some(2));
}

#[test]
fn r55_batch_run_presets_and_cross_session_transfers() {
    let dir: TempDir = tempdir().expect("tempdir");
    let in_dir: PathBuf = dir.path().join("in");
    let out_dir: PathBuf = dir.path().join("out");
    fs::create_dir_all(&in_dir).expect("mkdir");
    let mut engine: AgentEngine = AgentEngine::new();
    let p_a: String = in_dir.join("a.png").to_string_lossy().to_string();
    let p_b: String = in_dir.join("b.png").to_string_lossy().to_string();
    assert!(
        engine
            .call(AgentRequest::new(
                "session.create_photo".to_string(),
                Some("seed_a".to_string()),
                json!({"width": 16, "height": 16, "fill_rgba": [0.1, 0.1, 0.1, 1.0]}),
            ))
            .get_ok()
    );
    assert!(
        engine
            .call(AgentRequest::new(
                "session.export_image".to_string(),
                Some("seed_a".to_string()),
                json!({"path": p_a}),
            ))
            .get_ok()
    );
    assert!(
        engine
            .call(AgentRequest::new(
                "session.export_image".to_string(),
                Some("seed_a".to_string()),
                json!({"path": p_b}),
            ))
            .get_ok()
    );
    let r_save_p: AgentResponse = engine.call(AgentRequest::new(
        "preset.save".to_string(),
        None,
        json!({
            "name": "brighten_2x",
            "description": "Lift exposure by +1 stop",
            "category": "tone",
            "steps": [
                {"tool": "develop.adjust", "args": {"adjustments": {"exposure": 1.0}}}
            ]
        }),
    ));
    assert!(
        r_save_p.get_ok(),
        "preset.save failed: {:?}",
        r_save_p.error()
    );
    let r_list_p: AgentResponse = engine.call(AgentRequest::new(
        "preset.list".to_string(),
        None,
        json!({}),
    ));
    assert_eq!(
        r_list_p.get_result()["presets"].as_array().map(Vec::len),
        Some(1)
    );
    let r_apply_p: AgentResponse = engine.call(AgentRequest::new(
        "preset.apply".to_string(),
        Some("seed_a".to_string()),
        json!({"name": "brighten_2x"}),
    ));
    assert!(r_apply_p.get_ok());
    let after_luma: f64 = engine
        .call(AgentRequest::new(
            "inspect.probe_color".to_string(),
            Some("seed_a".to_string()),
            json!({"x": 8, "y": 8}),
        ))
        .get_result()["sample"]["linear_rgba"][0]
        .as_f64()
        .expect("luma");
    assert!(after_luma > 0.18);
    let r_del_p: AgentResponse = engine.call(AgentRequest::new(
        "preset.delete".to_string(),
        None,
        json!({"name": "brighten_2x"}),
    ));
    assert!(r_del_p.get_ok());
    let r_batch: AgentResponse = engine.call(AgentRequest::new(
        "batch.run".to_string(),
        None,
        json!({
            "inputs": [p_a, p_b],
            "output_dir": out_dir.to_string_lossy().to_string(),
            "suffix": "_proc",
            "export_format": "png",
            "steps": [
                {"tool": "develop.adjust", "args": {"adjustments": {"exposure": 1.0}}}
            ]
        }),
    ));
    assert!(r_batch.get_ok(), "batch.run failed: {:?}", r_batch.error());
    assert_eq!(r_batch.get_result()["succeeded"].as_u64(), Some(2));
    let out_a: PathBuf = out_dir.join("a_proc.png");
    let out_b: PathBuf = out_dir.join("b_proc.png");
    assert!(Path::new(&out_a).exists());
    assert!(Path::new(&out_b).exists());
    assert!(
        engine
            .call(AgentRequest::new(
                "session.create_photo".to_string(),
                Some("dst_p".to_string()),
                json!({"width": 8, "height": 8, "fill_rgba": [0.0, 0.0, 0.0, 1.0]}),
            ))
            .get_ok()
    );
    let r_xlayer: AgentResponse = engine.call(AgentRequest::new(
        "session.transfer_layer".to_string(),
        None,
        json!({
            "source_session_id": "seed_a",
            "target_session_id": "dst_p",
            "layer_index": 0,
            "name": "Transferred"
        }),
    ));
    assert!(
        r_xlayer.get_ok(),
        "transfer_layer failed: {:?}",
        r_xlayer.error()
    );
    assert_eq!(
        engine
            .photo_document("dst_p")
            .expect("dst_p")
            .layers()
            .len(),
        2
    );
    let mut vs_src: VideoSession =
        VideoSession::new(TimelineProject::new("SrcVid".to_string(), 32, 32, 10.0));
    vs_src.register_memory_source(
        "red_seq".to_string(),
        vec![Rgba32FImage::from_pixel(32, 32, Rgba([0.9, 0.1, 0.1, 1.0]))],
    );
    let t_src: u64 = vs_src.get_project().get_video_tracks()[0].get_id();
    let src_clip_id: u64 = vs_src
        .add_video_clip(
            t_src,
            VideoClip::with_kind(
                0,
                "RedClip".to_string(),
                ClipKind::MemoryFrames {
                    source_id: "red_seq".to_string(),
                    fps: 10.0,
                },
                0.0,
                0.0,
                1.0,
            ),
        )
        .expect("add clip");
    engine.attach_video("v_src".to_string(), vs_src);
    assert!(
        engine
            .call(AgentRequest::new(
                "video.create".to_string(),
                Some("v_dst".to_string()),
                json!({"width": 32, "height": 32, "fps": 10.0}),
            ))
            .get_ok()
    );
    let r_xclip: AgentResponse = engine.call(AgentRequest::new(
        "session.transfer_clip".to_string(),
        None,
        json!({
            "source_session_id": "v_src",
            "target_session_id": "v_dst",
            "clip_id": src_clip_id,
            "start_sec": 0.0
        }),
    ));
    assert!(
        r_xclip.get_ok(),
        "transfer_clip failed: {:?}",
        r_xclip.error()
    );
    let r_probe_v: AgentResponse = engine.call(AgentRequest::new(
        "inspect.probe_color".to_string(),
        Some("v_dst".to_string()),
        json!({"x": 16, "y": 16, "time_sec": 0.1}),
    ));
    assert!(r_probe_v.get_ok());
    assert!(
        r_probe_v.get_result()["sample"]["linear_rgba"][0]
            .as_f64()
            .expect("red")
            > 0.8
    );
}

#[test]
fn r56_branching_checkpoints_and_quantitative_visual_qa_oracles() {
    let mut engine: AgentEngine = AgentEngine::new();
    let lin_a: f32 = ColorMath::srgb_to_linear(0.4);
    let lin_b: f32 = ColorMath::srgb_to_linear(0.6);
    assert!(
        engine
            .call(AgentRequest::new(
                "session.create_photo".to_string(),
                Some("qa".to_string()),
                json!({"width": 16, "height": 16, "fill_rgba": [lin_a, lin_a, lin_a, 1.0]}),
            ))
            .get_ok()
    );
    let r_cp1: AgentResponse = engine.call(AgentRequest::new(
        "checkpoint.save".to_string(),
        Some("qa".to_string()),
        json!({"name": "base", "description": "initial"}),
    ));
    assert!(r_cp1.get_ok());
    assert!(
        engine
            .call(AgentRequest::new(
                "paint.fill_solid".to_string(),
                Some("qa".to_string()),
                json!({"rgba": [lin_b, lin_b, lin_b, 1.0]}),
            ))
            .get_ok()
    );
    assert!(
        engine
            .call(AgentRequest::new(
                "checkpoint.save".to_string(),
                Some("qa".to_string()),
                json!({"name": "bright"}),
            ))
            .get_ok()
    );
    let r_cmp_same: AgentResponse = engine.call(AgentRequest::new(
        "inspect.compare_snapshots".to_string(),
        None,
        json!({
            "source_session_id": "qa",
            "source_checkpoint": "base",
            "target_session_id": "qa",
            "target_checkpoint": "base"
        }),
    ));
    assert!(
        r_cmp_same.get_ok(),
        "compare failed: {:?}",
        r_cmp_same.error()
    );
    assert_eq!(
        r_cmp_same.get_result()["psnr_infinite"].as_bool(),
        Some(true)
    );
    assert!((r_cmp_same.get_result()["ssim"].as_f64().expect("ssim") - 1.0).abs() < 1.0e-6);
    assert!(r_cmp_same.get_result()["mae"].as_f64().expect("mae").abs() < 1.0e-6);
    assert!(
        r_cmp_same.get_result()["ciede2000_mean"]
            .as_f64()
            .expect("de")
            .abs()
            < 1.0e-6
    );
    let r_cmp_diff: AgentResponse = engine.call(AgentRequest::new(
        "inspect.compare_snapshots".to_string(),
        None,
        json!({
            "source_session_id": "qa",
            "source_checkpoint": "base",
            "target_session_id": "qa",
            "target_checkpoint": "bright"
        }),
    ));
    assert!(r_cmp_diff.get_ok());
    let expected_mae: f64 = 0.2;
    let expected_psnr: f64 = 10.0 * (1.0_f64 / 0.04).log10();
    let c1: f64 = 0.0001;
    let expected_ssim: f64 = (2.0 * 0.4 * 0.6 + c1) / (0.16 + 0.36 + c1);
    let expected_de: f64 = f64::from(ColorMath::delta_e_2000(
        ColorMath::linear_to_lab([lin_a, lin_a, lin_a]),
        ColorMath::linear_to_lab([lin_b, lin_b, lin_b]),
    ));
    let res: &Value = r_cmp_diff.get_result();
    assert!((res["mae"].as_f64().expect("mae") - expected_mae).abs() < 1.0e-3);
    assert!((res["max_delta"].as_f64().expect("max_delta") - expected_mae).abs() < 1.0e-3);
    assert!((res["psnr_db"].as_f64().expect("psnr") - expected_psnr).abs() < 1.0e-2);
    assert!((res["ssim"].as_f64().expect("ssim") - expected_ssim).abs() < 1.0e-3);
    assert!((res["ciede2000_mean"].as_f64().expect("de_mean") - expected_de).abs() < 1.0e-2);
    assert!((res["ciede2000_p95"].as_f64().expect("de_p95") - expected_de).abs() < 1.0e-2);
    let r_restore: AgentResponse = engine.call(AgentRequest::new(
        "checkpoint.restore".to_string(),
        Some("qa".to_string()),
        json!({"name": "base"}),
    ));
    assert!(r_restore.get_ok());
    let restored_r: f64 = engine
        .call(AgentRequest::new(
            "inspect.probe_color".to_string(),
            Some("qa".to_string()),
            json!({"x": 4, "y": 4}),
        ))
        .get_result()["sample"]["linear_rgba"][0]
        .as_f64()
        .expect("r");
    assert!((restored_r - f64::from(lin_a)).abs() < 1.0e-4);
    let r_list: AgentResponse = engine.call(AgentRequest::new(
        "checkpoint.list".to_string(),
        Some("qa".to_string()),
        json!({}),
    ));
    assert_eq!(
        r_list.get_result()["checkpoints"].as_array().map(Vec::len),
        Some(2)
    );
    assert!(
        engine
            .call(AgentRequest::new(
                "checkpoint.delete".to_string(),
                Some("qa".to_string()),
                json!({"name": "bright"}),
            ))
            .get_ok()
    );
}

#[test]
fn r58_recipe_planner_and_pipeline_dry_run() {
    let mut engine: AgentEngine = AgentEngine::new();
    assert!(
        engine
            .call(AgentRequest::new(
                "session.create_photo".to_string(),
                Some("dark_img".to_string()),
                json!({"width": 32, "height": 24, "fill_rgba": [0.05, 0.05, 0.06, 1.0]}),
            ))
            .get_ok()
    );
    let r_dry_ok: AgentResponse = engine.call(AgentRequest::new(
        "pipeline.run".to_string(),
        Some("dark_img".to_string()),
        json!({
            "dry_run": true,
            "steps": [
                {"tool": "layer.add", "args": {"name": "ShouldNotApply", "fill_rgba": [0.5, 0.5, 0.5, 1.0]}},
                {"tool": "develop.adjust", "args": {"adjustments": {"exposure": 0.5}}}
            ]
        }),
    ));
    assert!(r_dry_ok.get_ok(), "dry_run failed: {:?}", r_dry_ok.error());
    assert_eq!(r_dry_ok.get_result()["dry_run"].as_bool(), Some(true));
    assert_eq!(r_dry_ok.get_result()["valid"].as_bool(), Some(true));
    assert_eq!(
        engine
            .photo_document("dark_img")
            .expect("doc")
            .layers()
            .len(),
        1
    );
    let r_dry_bad: AgentResponse = engine.call(AgentRequest::new(
        "pipeline.run".to_string(),
        Some("dark_img".to_string()),
        json!({
            "dry_run": true,
            "steps": [
                {"tool": "layer.add", "args": {"name": "OkStep"}},
                {"tool": "develop.adjust", "args": {"adjustments": {"exposure": "not_a_number"}}}
            ]
        }),
    ));
    assert!(!r_dry_bad.get_ok());
    assert_eq!(r_dry_bad.get_result()["failed_step"].as_u64(), Some(1));
    assert_eq!(
        engine
            .photo_document("dark_img")
            .expect("doc")
            .layers()
            .len(),
        1
    );
    let plan1: AgentResponse = engine.call(AgentRequest::new(
        "agent.plan_recipe".to_string(),
        Some("dark_img".to_string()),
        json!({"goal": "portrait_retouch", "intensity": 1.0}),
    ));
    assert!(plan1.get_ok(), "plan_recipe failed: {:?}", plan1.error());
    let plan2: AgentResponse = engine.call(AgentRequest::new(
        "agent.plan_recipe".to_string(),
        Some("dark_img".to_string()),
        json!({"goal": "portrait_retouch", "intensity": 1.0}),
    ));
    assert_eq!(plan1.get_result()["steps"], plan2.get_result()["steps"]);
    assert_eq!(plan1.get_result()["validated"].as_bool(), Some(true));
    let exec: AgentResponse = engine.call(AgentRequest::new(
        "pipeline.run".to_string(),
        Some("dark_img".to_string()),
        json!({"steps": plan1.get_result()["steps"]}),
    ));
    assert!(
        exec.get_ok(),
        "planned recipe exec failed: {:?}",
        exec.error()
    );
    let after_r: f64 = engine
        .call(AgentRequest::new(
            "inspect.probe_color".to_string(),
            Some("dark_img".to_string()),
            json!({"x": 16, "y": 12}),
        ))
        .get_result()["sample"]["linear_rgba"][0]
        .as_f64()
        .expect("r");
    assert!(after_r > 0.05);
}

#[test]
fn r59_sandbox_path_traversal_and_resource_budgets() {
    let dir: TempDir = tempdir().expect("tempdir");
    let allowed: PathBuf = dir.path().join("allowed");
    let outside: PathBuf = dir.path().join("outside");
    fs::create_dir_all(&allowed).expect("mkdir allowed");
    fs::create_dir_all(&outside).expect("mkdir outside");
    let outside_png: PathBuf = outside.join("secret.png");
    let mut seed: AgentEngine = AgentEngine::new();
    assert!(
        seed.call(AgentRequest::new(
            "session.create_photo".to_string(),
            Some("s".to_string()),
            json!({"width": 8, "height": 8, "fill_rgba": [0.5, 0.5, 0.5, 1.0]}),
        ))
        .get_ok()
    );
    assert!(
        seed.call(AgentRequest::new(
            "session.export_image".to_string(),
            Some("s".to_string()),
            json!({"path": outside_png.to_string_lossy().to_string()}),
        ))
        .get_ok()
    );
    let cfg: AgentSandboxConfig = AgentSandboxConfig::new(Some(vec![allowed.clone()]), 2, 65_536);
    let mut engine: AgentEngine = AgentEngine::with_sandbox(cfg);
    let traversal: String = format!("{}/../outside/secret.png", allowed.to_string_lossy());
    let r_trav: AgentResponse = engine.call(AgentRequest::new(
        "session.open_file".to_string(),
        None,
        json!({"path": traversal}),
    ));
    assert!(!r_trav.get_ok());
    assert!(
        r_trav
            .error()
            .unwrap_or("")
            .to_ascii_lowercase()
            .contains("sandbox")
    );
    let r_out_meta: AgentResponse = engine.call(AgentRequest::new(
        "inspect.metadata".to_string(),
        None,
        json!({"path": outside_png.to_string_lossy().to_string()}),
    ));
    assert!(!r_out_meta.get_ok());
    let r_s1: AgentResponse = engine.call(AgentRequest::new(
        "session.create_photo".to_string(),
        Some("s1".to_string()),
        json!({"width": 16, "height": 16, "fill_rgba": [0.2, 0.2, 0.2, 1.0]}),
    ));
    assert!(r_s1.get_ok());
    let inside_png: String = allowed.join("ok.png").to_string_lossy().to_string();
    let r_ok_write: AgentResponse = engine.call(AgentRequest::new(
        "session.export_image".to_string(),
        Some("s1".to_string()),
        json!({"path": inside_png}),
    ));
    assert!(
        r_ok_write.get_ok(),
        "inside sandbox write should succeed: {:?}",
        r_ok_write.error()
    );
    let r_out_write: AgentResponse = engine.call(AgentRequest::new(
        "session.export_image".to_string(),
        Some("s1".to_string()),
        json!({"path": outside.join("escape.png").to_string_lossy().to_string()}),
    ));
    assert!(!r_out_write.get_ok());
    let r_too_big: AgentResponse = engine.call(AgentRequest::new(
        "session.create_photo".to_string(),
        Some("huge".to_string()),
        json!({"width": 256, "height": 256}),
    ));
    assert!(!r_too_big.get_ok());
    assert!(
        r_too_big
            .error()
            .unwrap_or("")
            .to_ascii_lowercase()
            .contains("memory")
    );
    let r_s2: AgentResponse = engine.call(AgentRequest::new(
        "session.create_photo".to_string(),
        Some("s2".to_string()),
        json!({"width": 16, "height": 16}),
    ));
    assert!(r_s2.get_ok());
    let r_s3: AgentResponse = engine.call(AgentRequest::new(
        "session.create_photo".to_string(),
        Some("s3".to_string()),
        json!({"width": 16, "height": 16}),
    ));
    assert!(!r_s3.get_ok());
    assert!(
        r_s3.error()
            .unwrap_or("")
            .to_ascii_lowercase()
            .contains("session")
    );
    assert!(
        engine
            .call(AgentRequest::new(
                "session.close".to_string(),
                Some("s2".to_string()),
                json!({}),
            ))
            .get_ok()
    );
    assert!(
        engine
            .call(AgentRequest::new(
                "session.create_photo".to_string(),
                Some("s3".to_string()),
                json!({"width": 16, "height": 16}),
            ))
            .get_ok()
    );
    let r_resize_oom: AgentResponse = engine.call(AgentRequest::new(
        "transform.resize".to_string(),
        Some("s3".to_string()),
        json!({"width": 256, "height": 256}),
    ));
    assert!(!r_resize_oom.get_ok());
    let r_batch_out: AgentResponse = engine.call(AgentRequest::new(
        "batch.run".to_string(),
        None,
        json!({
            "inputs": [outside_png.to_string_lossy().to_string()],
            "output_dir": allowed.join("batch_out").to_string_lossy().to_string(),
            "steps": [{"tool": "develop.adjust", "args": {"auto_levels": true}}]
        }),
    ));
    assert!(!r_batch_out.get_ok());
    #[cfg(unix)]
    {
        let link_path: PathBuf = allowed.join("escape_link.png");
        symlink(&outside_png, &link_path).expect("symlink");
        let r_sym: AgentResponse = engine.call(AgentRequest::new(
            "session.open_file".to_string(),
            None,
            json!({"path": link_path.to_string_lossy().to_string()}),
        ));
        assert!(!r_sym.get_ok());
    }
    let locked_cfg: AgentSandboxConfig = AgentSandboxConfig::new(Some(Vec::new()), 4, 1_000_000);
    let mut locked: AgentEngine = AgentEngine::with_sandbox(locked_cfg);
    let r_denied: AgentResponse = locked.call(AgentRequest::new(
        "inspect.metadata".to_string(),
        None,
        json!({"path": inside_png}),
    ));
    assert!(!r_denied.get_ok());
}

#[test]
fn r52_domain_structs_and_discriminated_variants_match_schemas() {
    let pairs: Vec<(&str, Value)> = vec![
        (
            "session.export_image",
            json!({"path": "/tmp/x.png", "options": to_value(ExportOptions::default()).unwrap()}),
        ),
        (
            "develop.raw_open",
            json!({"path": "/tmp/x.dng", "options": to_value(RawDevelopOptions::default()).unwrap()}),
        ),
        (
            "develop.adjust",
            json!({"adjustments": to_value(Adjustments::default()).unwrap()}),
        ),
        (
            "develop.color_grade",
            json!({"grade": to_value(ColorGrade::default()).unwrap()}),
        ),
        (
            "develop.denoise",
            json!({"profile": to_value(DenoiseProfile::default()).unwrap()}),
        ),
        (
            "develop.lens_correct",
            json!({"lens": to_value(LensCorrection::default()).unwrap()}),
        ),
        (
            "astro.stack",
            json!({"options": to_value(StackOptions::default()).unwrap()}),
        ),
        (
            "astro.drizzle",
            json!({"options": to_value(DrizzleOptions::default()).unwrap()}),
        ),
        (
            "astro.deconvolve_rl",
            json!({"options": to_value(DeconvolveOptions::default()).unwrap()}),
        ),
        (
            "astro.stack_comet",
            json!({"options": to_value(CometOptions::default()).unwrap()}),
        ),
        (
            "video.set_clip_props",
            json!({
                "clip_id": 1,
                "transform": to_value(ClipTransform::default()).unwrap(),
                "crop": to_value(CropRect::default()).unwrap(),
                "transition_in": to_value(ClipTransition::default()).unwrap()
            }),
        ),
        (
            "video.set_clip_grade",
            json!({"clip_id": 1, "grade": to_value(VideoPsGrade::default()).unwrap()}),
        ),
        (
            "video.track_motion",
            json!({"clip_id": 1, "patch": to_value(TrackPatch::default()).unwrap()}),
        ),
        (
            "video.export",
            json!({"output_path": "/tmp/out.mp4", "options": to_value(VideoExportOptions::default()).unwrap()}),
        ),
        (
            "layer.set_style",
            json!({"style": to_value(LayerStyle::default()).unwrap()}),
        ),
        (
            "layer.add_adjustment",
            json!({"adjustment": to_value(LayerAdjustment::Invert).unwrap()}),
        ),
        (
            "layer.add_adjustment",
            json!({"adjustment": to_value(LayerAdjustment::Vibrance { vibrance: 0.2, saturation: 0.1 }).unwrap()}),
        ),
    ];
    for (tool, args) in pairs {
        let res: Result<(), String> = ToolCatalog::validate_args(tool, &args);
        assert!(res.is_ok(), "schema mismatch for {tool}: {res:?}");
    }
    let bad_adj: Result<(), String> = ToolCatalog::validate_args(
        "layer.add_adjustment",
        &json!({"adjustment": {"kind": "exposure", "exposure": "wrong", "offset": 0.0, "gamma": 1.0}}),
    );
    let bad_adj_msg: String = bad_adj.expect_err("must fail");
    assert!(bad_adj_msg.contains("adjustment.exposure"));
    let bad_wb: Result<(), String> = ToolCatalog::validate_args(
        "develop.raw_open",
        &json!({"path": "/tmp/a.dng", "options": {"white_balance": {"Custom": {"kelvin": 500, "tint": 0.0}}}}),
    );
    assert!(bad_wb.is_err());
}

#[test]
fn r53_r54_r56_r58_video_preview_all_prompts_video_checkpoints_p95_and_dry_run_domain() {
    let mut engine: AgentEngine = AgentEngine::new();
    for (name, extra_args) in [
        ("raw_portrait_retouch", json!({"path": "/tmp/p.dng"})),
        ("astro_deep_sky_stack", json!({"session_id": "sky"})),
        (
            "video_color_grade_cut",
            json!({"look": "vibrant", "aspect": "9:16"}),
        ),
        ("ecommerce_product_cleanup", json!({"path": "/tmp/sku.png"})),
        ("hdr_landscape_merge", json!({"tone_map": "ag_x"})),
    ] {
        let reply: Value = from_str(
            &McpServer::handle_line(
                &mut engine,
                &json!({"jsonrpc": "2.0", "id": 50, "method": "prompts/get", "params": {"name": name, "arguments": extra_args}}).to_string(),
            )
            .expect("prompt reply"),
        )
        .expect("json");
        assert!(
            reply["result"]["messages"][0]["content"]["text"]
                .as_str()
                .is_some_and(|t: &str| !t.is_empty()),
            "empty prompt for {name}"
        );
    }
    let bad_prompt: Value = from_str(
        &McpServer::handle_line(
            &mut engine,
            r#"{"jsonrpc":"2.0","id":51,"method":"prompts/get","params":{"name":"raw_portrait_retouch","arguments":{}}}"#,
        )
        .expect("missing arg reply"),
    )
    .expect("json");
    assert_eq!(bad_prompt["error"]["code"].as_i64(), Some(-32602));
    assert!(
        engine
            .call(AgentRequest::new(
                "video.create".to_string(),
                Some("vqa".to_string()),
                json!({"width": 48, "height": 32, "fps": 10.0}),
            ))
            .get_ok()
    );
    let r_c1: AgentResponse = engine.call(AgentRequest::new(
        "video.add_clip".to_string(),
        Some("vqa".to_string()),
        json!({
            "kind": {"SolidColor": {"rgba": [0.1, 0.7, 0.2, 1.0]}},
            "start_sec": 0.0,
            "duration_sec": 1.0
        }),
    ));
    assert!(r_c1.get_ok());
    assert!(
        engine
            .call(AgentRequest::new(
                "checkpoint.save".to_string(),
                Some("vqa".to_string()),
                json!({"name": "v_base"}),
            ))
            .get_ok()
    );
    assert!(
        engine
            .call(AgentRequest::new(
                "video.add_clip".to_string(),
                Some("vqa".to_string()),
                json!({
                    "kind": {"SolidColor": {"rgba": [0.9, 0.1, 0.1, 1.0]}},
                    "start_sec": 1.0,
                    "duration_sec": 2.0
                }),
            ))
            .get_ok()
    );
    let v_prev: AgentResponse = engine.call(AgentRequest::new(
        "inspect.preview_image".to_string(),
        Some("vqa".to_string()),
        json!({"time_sec": 0.2, "max_dim": 24, "format": "png"}),
    ));
    assert!(v_prev.get_ok());
    assert_eq!(v_prev.get_result()["width"].as_u64(), Some(24));
    let v_plan: AgentResponse = engine.call(AgentRequest::new(
        "agent.plan_recipe".to_string(),
        Some("vqa".to_string()),
        json!({"goal": "video_social_cut", "target_aspect": "9:16"}),
    ));
    assert!(v_plan.get_ok());
    let v_exec: AgentResponse = engine.call(AgentRequest::new(
        "pipeline.run".to_string(),
        Some("vqa".to_string()),
        json!({"steps": v_plan.get_result()["steps"]}),
    ));
    assert!(v_exec.get_ok());
    let dry_mismatch: AgentResponse = engine.call(AgentRequest::new(
        "pipeline.run".to_string(),
        Some("vqa".to_string()),
        json!({
            "dry_run": true,
            "steps": [{"tool": "layer.add", "args": {"name": "WrongDomain"}}]
        }),
    ));
    assert!(!dry_mismatch.get_ok());
    assert!(
        engine
            .call(AgentRequest::new(
                "checkpoint.restore".to_string(),
                Some("vqa".to_string()),
                json!({"name": "v_base"}),
            ))
            .get_ok()
    );
    let summary_after: AgentResponse = engine.call(AgentRequest::new(
        "inspect.summary".to_string(),
        Some("vqa".to_string()),
        json!({}),
    ));
    assert!(
        (summary_after.get_result()["duration_sec"]
            .as_f64()
            .expect("dur")
            - 1.0)
            .abs()
            < 1.0e-5
    );
    let base_img: Rgba32FImage = Rgba32FImage::from_pixel(20, 10, Rgba([0.2, 0.2, 0.2, 1.0]));
    let mut outlier_img: Rgba32FImage = base_img.clone();
    for x in 0..2_u32 {
        for y in 0..10_u32 {
            outlier_img.put_pixel(x, y, Rgba([0.95, 0.05, 0.05, 1.0]));
        }
    }
    engine.attach_photo("p_a".to_string(), Document::new(base_img).expect("doc a"));
    engine.attach_photo(
        "p_b".to_string(),
        Document::new(outlier_img).expect("doc b"),
    );
    let r_p95: AgentResponse = engine.call(AgentRequest::new(
        "inspect.compare_snapshots".to_string(),
        None,
        json!({"source_session_id": "p_a", "target_session_id": "p_b"}),
    ));
    assert!(r_p95.get_ok());
    let de_mean: f64 = r_p95.get_result()["ciede2000_mean"].as_f64().expect("mean");
    let de_p95: f64 = r_p95.get_result()["ciede2000_p95"].as_f64().expect("p95");
    assert!(de_p95 > de_mean && de_p95 > 10.0);
}

#[cfg(unix)]
#[test]
fn r59_dangling_symlink_write_escape_is_blocked() {
    let dir: TempDir = tempdir().expect("tempdir");
    let allowed: PathBuf = dir.path().join("allowed");
    let outside: PathBuf = dir.path().join("outside");
    fs::create_dir_all(&allowed).expect("mkdir allowed");
    fs::create_dir_all(&outside).expect("mkdir outside");
    let pwned_abs: PathBuf = outside.join("pwned.png");
    let dangling_abs: PathBuf = allowed.join("dangling.png");
    symlink(&pwned_abs, &dangling_abs).expect("symlink abs");
    let pwned_rel: PathBuf = outside.join("rel_pwned.darkroom");
    let dangling_rel: PathBuf = allowed.join("rel_dangling.darkroom");
    symlink("../outside/rel_pwned.darkroom", &dangling_rel).expect("symlink rel");
    let dir_link: PathBuf = allowed.join("sub_escape");
    symlink(&outside, &dir_link).expect("symlink dir");
    let nested_escape: PathBuf = dir_link.join("nested_new").join("escape.png");
    let cfg: AgentSandboxConfig =
        AgentSandboxConfig::new(Some(vec![allowed.clone()]), 8, 4_000_000);
    let mut engine: AgentEngine = AgentEngine::with_sandbox(cfg);
    assert!(
        engine
            .call(AgentRequest::new(
                "session.create_photo".to_string(),
                Some("sec".to_string()),
                json!({"width": 8, "height": 8, "fill_rgba": [0.5, 0.2, 0.1, 1.0]}),
            ))
            .get_ok()
    );
    let r_abs: AgentResponse = engine.call(AgentRequest::new(
        "session.export_image".to_string(),
        Some("sec".to_string()),
        json!({"path": dangling_abs.to_string_lossy().to_string()}),
    ));
    assert!(!r_abs.get_ok(), "dangling abs symlink write must fail");
    assert!(!pwned_abs.exists(), "outside target must not be created");
    let r_rel: AgentResponse = engine.call(AgentRequest::new(
        "session.save_project".to_string(),
        Some("sec".to_string()),
        json!({"path": dangling_rel.to_string_lossy().to_string()}),
    ));
    assert!(!r_rel.get_ok(), "dangling rel symlink write must fail");
    assert!(
        !pwned_rel.exists(),
        "outside rel target must not be created"
    );
    let r_dir: AgentResponse = engine.call(AgentRequest::new(
        "session.export_image".to_string(),
        Some("sec".to_string()),
        json!({"path": nested_escape.to_string_lossy().to_string()}),
    ));
    assert!(!r_dir.get_ok(), "symlinked parent dir write must fail");
    assert!(!outside.join("nested_new").exists());
}

#[test]
fn r59_video_open_project_embedded_external_paths_and_dry_run_parity() {
    let dir: TempDir = tempdir().expect("tempdir");
    let allowed: PathBuf = dir.path().join("allowed");
    let outside: PathBuf = dir.path().join("outside");
    fs::create_dir_all(&allowed).expect("mkdir allowed");
    fs::create_dir_all(&outside).expect("mkdir outside");
    let outside_img: PathBuf = outside.join("secret.png");
    let outside_vid: PathBuf = outside.join("secret.mp4");
    let outside_aud: PathBuf = outside.join("secret.wav");
    let mut seed: AgentEngine = AgentEngine::new();
    assert!(
        seed.call(AgentRequest::new(
            "session.create_photo".to_string(),
            Some("seed".to_string()),
            json!({"width": 8, "height": 8, "fill_rgba": [0.9, 0.1, 0.1, 1.0]}),
        ))
        .get_ok()
    );
    assert!(
        seed.call(AgentRequest::new(
            "session.export_image".to_string(),
            Some("seed".to_string()),
            json!({"path": outside_img.to_string_lossy().to_string()}),
        ))
        .get_ok()
    );
    fs::write(&outside_vid, b"dummy").expect("write dummy vid");
    fs::write(&outside_aud, b"dummy").expect("write dummy aud");
    let cfg: AgentSandboxConfig =
        AgentSandboxConfig::new(Some(vec![allowed.clone()]), 8, 128_000_000);
    let mut engine: AgentEngine = AgentEngine::with_sandbox(cfg);
    let dcut_text: String = format!(
        "source={}\nstart=0.0\nend=1.0\n",
        outside_vid.to_string_lossy()
    );
    let r_dcut: AgentResponse = engine.call(AgentRequest::new(
        "video.open_project".to_string(),
        Some("v_dcut".to_string()),
        json!({"text": dcut_text}),
    ));
    assert!(!r_dcut.get_ok(), "inline dcut with outside path must fail");
    assert!(
        r_dcut
            .error()
            .unwrap_or("")
            .to_ascii_lowercase()
            .contains("sandbox"),
        "expected sandbox error for dcut, got: {:?}",
        r_dcut.error()
    );
    assert!(engine.video_session("v_dcut").is_none());
    let mut proj_img: TimelineProject = TimelineProject::new("LeakImg".to_string(), 16, 16, 10.0);
    let mut vs_img: VideoSession = VideoSession::new(proj_img);
    let t0: u64 = vs_img.get_project().get_video_tracks()[0].get_id();
    let _: u64 = vs_img
        .add_video_clip(
            t0,
            VideoClip::with_kind(
                0,
                "Img".to_string(),
                ClipKind::ImageFile {
                    path: outside_img.to_string_lossy().to_string(),
                },
                0.0,
                0.0,
                1.0,
            ),
        )
        .expect("add img clip");
    proj_img = vs_img.get_project().clone();
    let dvid_img_text: String = proj_img.to_json().expect("dvid json");
    let r_dvid_img: AgentResponse = engine.call(AgentRequest::new(
        "video.open_project".to_string(),
        Some("v_img".to_string()),
        json!({"text": dvid_img_text}),
    ));
    assert!(
        !r_dvid_img.get_ok(),
        "inline dvid with outside ImageFile must fail"
    );
    assert!(
        r_dvid_img
            .error()
            .unwrap_or("")
            .to_ascii_lowercase()
            .contains("sandbox")
    );
    assert!(engine.video_session("v_img").is_none());
    let mut vs_aud: VideoSession =
        VideoSession::new(TimelineProject::new("LeakAud".to_string(), 16, 16, 10.0));
    let at: u64 = vs_aud.add_audio_track("A1".to_string());
    let _: u64 = vs_aud
        .add_audio_clip(
            at,
            AudioClip::from_file(
                0,
                "BGM".to_string(),
                outside_aud.to_string_lossy().to_string(),
                0.0,
                0.0,
                1.0,
            ),
        )
        .expect("add aud");
    let dvid_aud_text: String = vs_aud.get_project().to_json().expect("dvid aud json");
    let r_dvid_aud: AgentResponse = engine.call(AgentRequest::new(
        "video.open_project".to_string(),
        Some("v_aud".to_string()),
        json!({"text": dvid_aud_text}),
    ));
    assert!(
        !r_dvid_aud.get_ok(),
        "inline dvid with outside AudioClip must fail"
    );
    assert!(
        r_dvid_aud
            .error()
            .unwrap_or("")
            .to_ascii_lowercase()
            .contains("sandbox")
    );
    let r_dry_vid: AgentResponse = engine.call(AgentRequest::new(
        "pipeline.run".to_string(),
        None,
        json!({
            "dry_run": true,
            "steps": [
                {"tool": "video.create", "args": {"session_id": "v_dry", "width": 16, "height": 16, "fps": 10.0}},
                {
                    "tool": "video.add_clip",
                    "args": {
                        "kind": {"VideoFile": {"path": outside_vid.to_string_lossy().to_string()}},
                        "start_sec": 0.0,
                        "duration_sec": 1.0
                    }
                }
            ]
        }),
    ));
    assert!(
        !r_dry_vid.get_ok(),
        "dry_run must reject outside kind.VideoFile.path"
    );
    assert!(
        r_dry_vid
            .error()
            .unwrap_or("")
            .to_ascii_lowercase()
            .contains("sandbox")
    );
    assert_eq!(r_dry_vid.get_result()["failed_step"].as_u64(), Some(1));
    let r_dry_img: AgentResponse = engine.call(AgentRequest::new(
        "pipeline.run".to_string(),
        None,
        json!({
            "dry_run": true,
            "steps": [
                {"tool": "video.create", "args": {"session_id": "v_dry2", "width": 16, "height": 16, "fps": 10.0}},
                {
                    "tool": "video.add_clip",
                    "args": {
                        "kind": {"ImageFile": {"path": outside_img.to_string_lossy().to_string()}},
                        "start_sec": 0.0,
                        "duration_sec": 1.0
                    }
                }
            ]
        }),
    ));
    assert!(
        !r_dry_img.get_ok(),
        "dry_run must reject outside kind.ImageFile.path"
    );
    assert!(
        r_dry_img
            .error()
            .unwrap_or("")
            .to_ascii_lowercase()
            .contains("sandbox")
    );
    let r_dry_proj: AgentResponse = engine.call(AgentRequest::new(
        "pipeline.run".to_string(),
        None,
        json!({
            "dry_run": true,
            "steps": [
                {"tool": "video.open_project", "args": {"text": dcut_text}}
            ]
        }),
    ));
    assert!(
        !r_dry_proj.get_ok(),
        "dry_run must reject inline video.open_project with outside path"
    );
    assert!(
        r_dry_proj
            .error()
            .unwrap_or("")
            .to_ascii_lowercase()
            .contains("sandbox")
    );
}
