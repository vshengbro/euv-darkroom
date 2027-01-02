use super::*;

fn decode_b64_wave3(input: &str) -> Vec<u8> {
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

#[test]
fn wave3_macro_recorder_templates_guards_json_and_batch_replay() {
    let mut engine: AgentEngine = AgentEngine::new();
    assert!(
        engine
            .call(AgentRequest::new(
                "session.create_photo".to_string(),
                Some("rec_p".to_string()),
                json!({"width": 32, "height": 32, "fill_rgba": [0.25, 0.25, 0.25, 1.0]}),
            ))
            .get_ok()
    );
    let r_start: AgentResponse = engine.call(AgentRequest::new(
        "macro.record_start".to_string(),
        None,
        json!({"name": "studio_grade", "description": "Recorded grade", "session_id": "rec_p"}),
    ));
    assert!(
        r_start.get_ok(),
        "record_start failed: {:?}",
        r_start.error()
    );
    assert!(
        engine
            .call(AgentRequest::new(
                "develop.adjust".to_string(),
                Some("rec_p".to_string()),
                json!({"adjustments": {"exposure": 0.5}}),
            ))
            .get_ok()
    );
    assert!(
        engine
            .call(AgentRequest::new(
                "develop.sharpen".to_string(),
                Some("rec_p".to_string()),
                json!({"mode": "unsharp", "amount": 0.4, "radius": 1.0}),
            ))
            .get_ok()
    );
    let r_mid_list: AgentResponse =
        engine.call(AgentRequest::new("macro.list".to_string(), None, json!({})));
    assert!(r_mid_list.get_ok());
    assert_eq!(
        r_mid_list.get_result()["recording"]["name"].as_str(),
        Some("studio_grade")
    );
    assert_eq!(
        r_mid_list.get_result()["recording"]["step_count"].as_u64(),
        Some(2)
    );
    let r_stop: AgentResponse = engine.call(AgentRequest::new(
        "macro.record_stop".to_string(),
        None,
        json!({"save": true}),
    ));
    assert!(r_stop.get_ok(), "record_stop failed: {:?}", r_stop.error());
    assert_eq!(r_stop.get_result()["step_count"].as_u64(), Some(2));
    assert_eq!(r_stop.get_result()["saved"].as_bool(), Some(true));
    let r_exp: AgentResponse = engine.call(AgentRequest::new(
        "macro.export_json".to_string(),
        None,
        json!({"name": "studio_grade"}),
    ));
    assert!(r_exp.get_ok());
    let exported_str: String = r_exp.get_result()["macro_json"]
        .as_str()
        .expect("macro_json")
        .to_string();
    let mut engine2: AgentEngine = AgentEngine::new();
    let r_imp: AgentResponse = engine2.call(AgentRequest::new(
        "macro.import_json".to_string(),
        None,
        json!({"macro_json": exported_str}),
    ));
    assert!(r_imp.get_ok(), "import_json failed: {:?}", r_imp.error());
    assert_eq!(r_imp.get_result()["step_count"].as_u64(), Some(2));
    let templated_macro: Value = json!({
        "version": 1,
        "name": "tpl_guarded",
        "description": "Templated exposure with clip recovery guard",
        "parameters": [
            {"name": "exp", "default": 0.5, "description": "Initial exposure"},
            {"name": "recover", "default": -3.5, "description": "Highlight recovery"}
        ],
        "steps": [
            {
                "tool": "develop.adjust",
                "args": {"adjustments": {"exposure": "{{exp}}"}}
            },
            {
                "tool": "develop.adjust",
                "args": {"adjustments": {"exposure": "{{recover}}"}},
                "guard": {"if_clipped_gt": 0.25, "on_trigger": "run_step"}
            }
        ]
    });
    let r_imp_tpl: AgentResponse = engine2.call(AgentRequest::new(
        "macro.import_json".to_string(),
        None,
        json!({"macro": templated_macro, "overwrite": true}),
    ));
    assert!(
        r_imp_tpl.get_ok(),
        "import templated macro failed: {:?}",
        r_imp_tpl.error()
    );
    assert!(
        engine2
            .call(AgentRequest::new(
                "session.create_photo".to_string(),
                Some("mild_p".to_string()),
                json!({"width": 32, "height": 32, "fill_rgba": [0.25, 0.25, 0.25, 1.0]}),
            ))
            .get_ok()
    );
    let r_play_mild: AgentResponse = engine2.call(AgentRequest::new(
        "macro.play".to_string(),
        Some("mild_p".to_string()),
        json!({"name": "tpl_guarded", "variables": {"exp": 0.5}}),
    ));
    assert!(
        r_play_mild.get_ok(),
        "play mild failed: {:?}",
        r_play_mild.error()
    );
    assert_eq!(r_play_mild.get_result()["executed_steps"].as_u64(), Some(1));
    assert_eq!(r_play_mild.get_result()["skipped_steps"].as_u64(), Some(1));
    let mild_px: Rgba<f32> = *engine2
        .photo_document("mild_p")
        .expect("mild doc")
        .active_image()
        .get_pixel(16, 16);
    assert!(mild_px[0] > 0.30 && mild_px[0] < 0.50);
    assert!(
        engine2
            .call(AgentRequest::new(
                "session.create_photo".to_string(),
                Some("clip_p".to_string()),
                json!({"width": 32, "height": 32, "fill_rgba": [0.5, 0.5, 0.5, 1.0]}),
            ))
            .get_ok()
    );
    let r_play_clip: AgentResponse = engine2.call(AgentRequest::new(
        "macro.play".to_string(),
        Some("clip_p".to_string()),
        json!({"name": "tpl_guarded", "variables": {"exp": 4.0, "recover": -3.5}}),
    ));
    assert!(
        r_play_clip.get_ok(),
        "play clip failed: {:?}",
        r_play_clip.error()
    );
    assert_eq!(r_play_clip.get_result()["executed_steps"].as_u64(), Some(2));
    assert_eq!(r_play_clip.get_result()["skipped_steps"].as_u64(), Some(0));
    let psnr_abort_macro: Value = json!({
        "version": 1,
        "name": "psnr_gate",
        "description": "Abort if PSNR drops too far",
        "parameters": [],
        "steps": [
            {
                "tool": "develop.adjust",
                "args": {"adjustments": {"exposure": "{{big_shift}}"}}
            }
        ],
        "guard": {"if_psnr_lt": 25.0, "on_trigger": "abort_rollback"}
    });
    assert!(
        engine2
            .call(AgentRequest::new(
                "macro.import_json".to_string(),
                None,
                json!({"macro": psnr_abort_macro, "overwrite": true}),
            ))
            .get_ok()
    );
    let r_missing_var: AgentResponse = engine2.call(AgentRequest::new(
        "macro.play".to_string(),
        Some("mild_p".to_string()),
        json!({"name": "psnr_gate"}),
    ));
    assert!(!r_missing_var.get_ok());
    assert!(r_missing_var.error().unwrap_or("").contains("big_shift"));
    let rev_before: u64 = engine2
        .call(AgentRequest::new(
            "inspect.summary".to_string(),
            Some("mild_p".to_string()),
            json!({}),
        ))
        .get_revision();
    let r_abort: AgentResponse = engine2.call(AgentRequest::new(
        "macro.play".to_string(),
        Some("mild_p".to_string()),
        json!({"name": "psnr_gate", "variables": {"big_shift": 3.0}}),
    ));
    assert!(!r_abort.get_ok());
    assert_eq!(r_abort.get_result()["rolled_back"].as_bool(), Some(true));
    let rev_after: u64 = engine2
        .call(AgentRequest::new(
            "inspect.summary".to_string(),
            Some("mild_p".to_string()),
            json!({}),
        ))
        .get_revision();
    assert_eq!(rev_before, rev_after);
    let dir: TempDir = tempdir().expect("macro batch dir");
    let in1: PathBuf = dir.path().join("m1.png");
    let in2: PathBuf = dir.path().join("m2.png");
    let out_dir: PathBuf = dir.path().join("out");
    for (p, r) in [(&in1, 0.2_f32), (&in2, 0.35_f32)] {
        let mut tmp: AgentEngine = AgentEngine::new();
        assert!(
            tmp.call(AgentRequest::new(
                "session.create_photo".to_string(),
                Some("gen".to_string()),
                json!({"width": 24, "height": 24, "fill_rgba": [r, 0.3, 0.4, 1.0]}),
            ))
            .get_ok()
        );
        assert!(
            tmp.call(AgentRequest::new(
                "session.export_image".to_string(),
                Some("gen".to_string()),
                json!({"path": p.to_string_lossy().to_string(), "extension": "png"}),
            ))
            .get_ok()
        );
    }
    let r_mbatch: AgentResponse = engine2.call(AgentRequest::new(
        "macro.play".to_string(),
        None,
        json!({
            "name": "tpl_guarded",
            "variables": {"exp": 0.4},
            "inputs": [in1.to_string_lossy().to_string(), in2.to_string_lossy().to_string()],
            "output_dir": out_dir.to_string_lossy().to_string(),
            "concurrency": 2
        }),
    ));
    assert!(
        r_mbatch.get_ok(),
        "macro batch replay failed: {:?}",
        r_mbatch.error()
    );
    assert_eq!(r_mbatch.get_result()["succeeded"].as_u64(), Some(2));
    assert!(out_dir.join("m1.png").is_file());
    assert!(out_dir.join("m2.png").is_file());
}

#[test]
fn wave3_parallel_batch_run_telemetry_progress_and_real_nefs() {
    let dir: TempDir = tempdir().expect("batch dir");
    let mut input_paths: Vec<String> = Vec::new();
    for idx in 0..4_usize {
        let p: PathBuf = dir.path().join(format!("img_{idx}.png"));
        let mut raw: Vec<f32> = vec![0.0_f32; 256 * 256 * 4];
        for y in 0..256_usize {
            for x in 0..256_usize {
                let off: usize = (y * 256 + x) * 4;
                raw[off] = ((x as f32) / 255.0) * (0.4 + 0.1 * (idx as f32));
                raw[off + 1] = (y as f32) / 255.0;
                raw[off + 2] = 0.25 + 0.05 * (idx as f32);
                raw[off + 3] = 1.0;
            }
        }
        let img: Rgba32FImage = Rgba32FImage::from_raw(256, 256, raw).expect("batch img");
        let mut maker: AgentEngine = AgentEngine::new();
        maker.attach_photo("g".to_string(), Document::new(img).expect("doc"));
        assert!(
            maker
                .call(AgentRequest::new(
                    "session.export_image".to_string(),
                    Some("g".to_string()),
                    json!({"path": p.to_string_lossy().to_string(), "extension": "png"}),
                ))
                .get_ok()
        );
        input_paths.push(p.to_string_lossy().to_string());
    }
    let out_seq: PathBuf = dir.path().join("seq_out");
    let out_par: PathBuf = dir.path().join("par_out");
    let steps: Value = json!([
        {"tool": "develop.adjust", "args": {"adjustments": {"exposure": 0.3, "contrast": 0.15}}},
        {"tool": "develop.denoise", "args": {"profile": {"method": "guided_filter", "luma_strength": 0.35}}},
        {"tool": "develop.sharpen", "args": {"mode": "unsharp", "amount": 0.5, "radius": 1.2}}
    ]);
    let mut engine: AgentEngine = AgentEngine::with_sandbox(AgentSandboxConfig::new(
        Some(vec![dir.path().to_path_buf()]),
        32,
        2 * 1024 * 1024 * 1024,
    ));
    let r_seq: AgentResponse = engine.call(AgentRequest::new(
        "batch.run".to_string(),
        None,
        json!({
            "inputs": input_paths,
            "output_dir": out_seq.to_string_lossy().to_string(),
            "steps": steps,
            "concurrency": 1,
            "suffix": "_proc"
        }),
    ));
    assert!(r_seq.get_ok(), "seq batch failed: {:?}", r_seq.error());
    assert_eq!(r_seq.get_result()["concurrency"].as_u64(), Some(1));
    let mcp_par_req: String = json!({
        "jsonrpc": "2.0",
        "id": 77,
        "method": "tools/call",
        "params": {
            "name": "batch.run",
            "arguments": {
                "inputs": input_paths,
                "output_dir": out_par.to_string_lossy().to_string(),
                "steps": steps,
                "concurrency": 4,
                "suffix": "_proc"
            },
            "_meta": {"progressToken": "batch-w3"}
        }
    })
    .to_string();
    let (notifs, reply_opt): (Vec<String>, Option<String>) =
        McpServer::handle_line_with_notifications(&mut engine, &mcp_par_req);
    let reply_str: String = reply_opt.expect("mcp batch reply");
    let reply_json: Value = from_str(&reply_str).expect("reply json");
    assert_eq!(reply_json["result"]["isError"].as_bool(), Some(false));
    let text_payload: &str = reply_json["result"]["content"][0]["text"]
        .as_str()
        .expect("agent resp text");
    let agent_resp: Value = from_str(text_payload).expect("agent resp json");
    let par_res: &Value = &agent_resp["result"];
    assert_eq!(par_res["total"].as_u64(), Some(4));
    assert_eq!(par_res["succeeded"].as_u64(), Some(4));
    assert_eq!(par_res["concurrency"].as_u64(), Some(4));
    assert!(par_res["total_elapsed_ms"].as_f64().unwrap_or(-1.0) >= 0.0);
    assert!(par_res["sum_item_ms"].as_f64().unwrap_or(-1.0) >= 0.0);
    assert!(par_res["parallel_speedup"].as_f64().unwrap_or(0.0) > 0.0);
    let par_items: &Vec<Value> = par_res["items"].as_array().expect("par items");
    assert_eq!(par_items.len(), 4);
    for (idx, item) in par_items.iter().enumerate() {
        assert_eq!(item["input"].as_str(), Some(input_paths[idx].as_str()));
        assert_eq!(item["ok"].as_bool(), Some(true));
        assert!(item["elapsed_ms"].as_f64().unwrap_or(-1.0) >= 0.0);
        let p_seq: PathBuf = out_seq.join(format!("img_{idx}_proc.png"));
        let p_par: PathBuf = out_par.join(format!("img_{idx}_proc.png"));
        let img_seq: DynamicImage =
            load_from_memory(&fs::read(&p_seq).expect("read seq")).expect("decode seq");
        let img_par: DynamicImage =
            load_from_memory(&fs::read(&p_par).expect("read par")).expect("decode par");
        assert_eq!(img_seq.to_rgba8(), img_par.to_rgba8());
    }
    assert_eq!(notifs.len(), 4);
    for (idx, line) in notifs.iter().enumerate() {
        let n: Value = from_str(line).expect("progress json");
        assert_eq!(n["method"].as_str(), Some("notifications/progress"));
        assert_eq!(n["params"]["progressToken"].as_str(), Some("batch-w3"));
        assert_eq!(n["params"]["progress"].as_u64(), Some((idx + 1) as u64));
        assert_eq!(n["params"]["total"].as_u64(), Some(4));
    }
    let r_escape: AgentResponse = engine.call(AgentRequest::new(
        "batch.run".to_string(),
        None,
        json!({
            "inputs": ["/etc/hosts"],
            "output_dir": out_par.to_string_lossy().to_string(),
            "steps": steps,
            "concurrency": 2
        }),
    ));
    assert!(!r_escape.get_ok());
    println!(
        "[bench:agent-batch-4x256] seq={:.2}ms par4={:.2}ms speedup={:.2}x",
        r_seq.get_result()["total_elapsed_ms"]
            .as_f64()
            .unwrap_or(0.0),
        par_res["total_elapsed_ms"].as_f64().unwrap_or(0.0),
        par_res["parallel_speedup"].as_f64().unwrap_or(1.0)
    );
    #[cfg(feature = "raw")]
    {
        let nef_a: &Path = Path::new("/Users/vshengbro/Pictures/Nikon Transfer 2/003/DSC_0148.NEF");
        let nef_b: &Path = Path::new("/Users/vshengbro/Pictures/Nikon Transfer 2/003/DSC_0146.NEF");
        if nef_a.is_file() && nef_b.is_file() {
            let nef_out: PathBuf = dir.path().join("nef_batch_out");
            let mut nef_engine: AgentEngine = AgentEngine::new();
            let t_nef: Instant = Instant::now();
            let r_nef: AgentResponse = nef_engine.call(AgentRequest::new(
                "batch.run".to_string(),
                None,
                json!({
                    "inputs": [
                        nef_a.to_string_lossy().to_string(),
                        nef_b.to_string_lossy().to_string()
                    ],
                    "output_dir": nef_out.to_string_lossy().to_string(),
                    "steps": [
                        {"tool": "transform.resize", "args": {"width": 512, "height": 341, "filter": "bilinear"}},
                        {"tool": "develop.adjust", "args": {"adjustments": {"exposure": 0.2}}}
                    ],
                    "export_format": "png",
                    "concurrency": 2
                }),
            ));
            let nef_ms: f64 = t_nef.elapsed().as_secs_f64() * 1000.0;
            assert!(r_nef.get_ok(), "real NEF batch failed: {:?}", r_nef.error());
            assert_eq!(r_nef.get_result()["succeeded"].as_u64(), Some(2));
            let out_a: PathBuf = nef_out.join("DSC_0148.png");
            let out_b: PathBuf = nef_out.join("DSC_0146.png");
            assert!(out_a.is_file() && out_b.is_file());
            let dec_a: DynamicImage =
                load_from_memory(&fs::read(&out_a).expect("read out_a")).expect("decode out_a");
            let dec_b: DynamicImage =
                load_from_memory(&fs::read(&out_b).expect("read out_b")).expect("decode out_b");
            assert_eq!(dec_a.dimensions(), (512, 341));
            assert_eq!(dec_b.dimensions(), (512, 341));
            println!(
                "[bench:agent-batch-nef] 2x45MP_NEF_c2={nef_ms:.1}ms speedup={:.2}x",
                r_nef.get_result()["parallel_speedup"]
                    .as_f64()
                    .unwrap_or(1.0)
            );
        }
    }
}

#[test]
fn wave3_mcp_2025_completions_tool_annotations_and_openapi_3_1() {
    let mut engine: AgentEngine = AgentEngine::new();
    let init_reply: String = McpServer::handle_line(
        &mut engine,
        &json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {}}).to_string(),
    )
    .expect("init reply");
    let init_json: Value = from_str(&init_reply).expect("init json");
    assert!(init_json["result"]["capabilities"]["completions"].is_object());
    let list_reply: String = McpServer::handle_line(
        &mut engine,
        &json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list", "params": {}}).to_string(),
    )
    .expect("tools list");
    let list_json: Value = from_str(&list_reply).expect("list json");
    let tools: &Vec<Value> = list_json["result"]["tools"]
        .as_array()
        .expect("tools array");
    assert_eq!(tools.len(), 237);
    for t in tools {
        let ann: &Value = &t["annotations"];
        assert!(
            ann["readOnlyHint"].is_boolean()
                && ann["destructiveHint"].is_boolean()
                && ann["idempotentHint"].is_boolean()
                && ann["openWorldHint"].is_boolean(),
            "missing annotations on tool {:?}",
            t["name"]
        );
    }
    let find_tool = |name: &str| -> &Value {
        tools
            .iter()
            .find(|t: &&Value| t["name"].as_str() == Some(name))
            .unwrap_or_else(|| panic!("missing tool {name}"))
    };
    assert_eq!(
        find_tool("inspect.scopes")["annotations"]["readOnlyHint"].as_bool(),
        Some(true)
    );
    assert_eq!(
        find_tool("inspect.scopes")["annotations"]["destructiveHint"].as_bool(),
        Some(false)
    );
    assert_eq!(
        find_tool("session.close")["annotations"]["destructiveHint"].as_bool(),
        Some(true)
    );
    assert_eq!(
        find_tool("session.export_image")["annotations"]["openWorldHint"].as_bool(),
        Some(true)
    );
    assert_eq!(
        find_tool("ui.set_view")["annotations"]["idempotentHint"].as_bool(),
        Some(true)
    );
    assert_eq!(
        find_tool("ui.get_state")["annotations"]["readOnlyHint"].as_bool(),
        Some(true)
    );
    assert!(
        engine
            .call(AgentRequest::new(
                "session.create_photo".to_string(),
                Some("photo_alpha".to_string()),
                json!({"width": 16, "height": 16}),
            ))
            .get_ok()
    );
    assert!(
        engine
            .call(AgentRequest::new(
                "preset.save".to_string(),
                None,
                json!({
                    "name": "cinematic_warm",
                    "steps": [{"tool": "develop.adjust", "args": {"adjustments": {"exposure": 0.1}}}]
                }),
            ))
            .get_ok()
    );
    let comp_recipe: Value = from_str(
        &McpServer::handle_line(
            &mut engine,
            &json!({
                "jsonrpc": "2.0",
                "id": 3,
                "method": "completion/complete",
                "params": {
                    "ref": {"type": "ref/tool", "name": "agent.plan_recipe"},
                    "argument": {"name": "goal", "value": "astro"}
                }
            })
            .to_string(),
        )
        .expect("comp recipe"),
    )
    .expect("comp recipe json");
    let recipe_vals: &Vec<Value> = comp_recipe["result"]["completion"]["values"]
        .as_array()
        .expect("recipe completion values");
    assert!(
        recipe_vals
            .iter()
            .any(|v: &Value| v.as_str() == Some("astro_narrowband"))
    );
    assert!(
        recipe_vals
            .iter()
            .any(|v: &Value| v.as_str() == Some("astro_planetary"))
    );
    let comp_session: Value = from_str(
        &McpServer::handle_line(
            &mut engine,
            &json!({
                "jsonrpc": "2.0",
                "id": 4,
                "method": "completion/complete",
                "params": {
                    "ref": {"type": "ref/resource", "uri": "darkroom://session/{id}/preview.png"},
                    "argument": {"name": "id", "value": "photo_"}
                }
            })
            .to_string(),
        )
        .expect("comp session"),
    )
    .expect("comp session json");
    assert_eq!(
        comp_session["result"]["completion"]["values"][0].as_str(),
        Some("photo_alpha")
    );
    let comp_preset: Value = from_str(
        &McpServer::handle_line(
            &mut engine,
            &json!({
                "jsonrpc": "2.0",
                "id": 5,
                "method": "completion/complete",
                "params": {
                    "ref": {"type": "ref/tool", "name": "preset.apply"},
                    "argument": {"name": "name", "value": "cine"}
                }
            })
            .to_string(),
        )
        .expect("comp preset"),
    )
    .expect("comp preset json");
    assert_eq!(
        comp_preset["result"]["completion"]["values"][0].as_str(),
        Some("cinematic_warm")
    );
    let comp_enum: Value = from_str(
        &McpServer::handle_line(
            &mut engine,
            &json!({
                "jsonrpc": "2.0",
                "id": 6,
                "method": "completion/complete",
                "params": {
                    "ref": {"type": "ref/tool", "name": "ui.focus_panel"},
                    "argument": {"name": "panel", "value": "sc"}
                }
            })
            .to_string(),
        )
        .expect("comp enum"),
    )
    .expect("comp enum json");
    assert_eq!(
        comp_enum["result"]["completion"]["values"][0].as_str(),
        Some("scopes")
    );
    let comp_tool: Value = from_str(
        &McpServer::handle_line(
            &mut engine,
            &json!({
                "jsonrpc": "2.0",
                "id": 7,
                "method": "completion/complete",
                "params": {
                    "ref": {"type": "ref/tool", "name": "pipeline.run"},
                    "argument": {"name": "tool", "value": "macro."}
                }
            })
            .to_string(),
        )
        .expect("comp tool"),
    )
    .expect("comp tool json");
    let macro_vals: &Vec<Value> = comp_tool["result"]["completion"]["values"]
        .as_array()
        .expect("macro tool completions");
    assert_eq!(macro_vals.len(), 6);
    let r_oa: AgentResponse = engine.call(AgentRequest::new(
        "catalog.export_openapi".to_string(),
        None,
        json!({"title": "Darkroom Studio API", "version": "3.0.0"}),
    ));
    assert!(r_oa.get_ok(), "export_openapi failed: {:?}", r_oa.error());
    let spec: &Value = r_oa.get_result();
    assert_eq!(spec["openapi"].as_str(), Some("3.1.0"));
    assert_eq!(spec["info"]["title"].as_str(), Some("Darkroom Studio API"));
    let paths: &Map<String, Value> = spec["paths"].as_object().expect("openapi paths");
    assert_eq!(paths.len(), 237);
    assert!(
        paths["/tools/macro.play"]["post"]["requestBody"]["content"]["application/json"]["schema"]
            .is_object()
    );
    assert!(
        paths["/tools/inspect.scopes"]["post"]["x-mcp-annotations"]["readOnlyHint"].as_bool()
            == Some(true)
    );
    assert!(spec["components"]["schemas"]["AgentRequest"].is_object());
}

#[test]
fn wave3_bidirectional_studio_ui_bridge_tools_and_events() {
    let mut engine: AgentEngine = AgentEngine::new();
    let r_view: AgentResponse = engine.call(AgentRequest::new(
        "ui.set_view".to_string(),
        None,
        json!({"zoom": 2.5, "pan_x": 120.0, "pan_y": -45.0, "fit_mode": "custom"}),
    ));
    assert!(r_view.get_ok(), "ui.set_view failed: {:?}", r_view.error());
    assert_eq!(r_view.get_result()["state"]["zoom"].as_f64(), Some(2.5));
    let r_panel: AgentResponse = engine.call(AgentRequest::new(
        "ui.focus_panel".to_string(),
        None,
        json!({"panel": "scopes", "expanded": true}),
    ));
    assert!(
        r_panel.get_ok(),
        "ui.focus_panel failed: {:?}",
        r_panel.error()
    );
    assert_eq!(
        r_panel.get_result()["state"]["active_panel"].as_str(),
        Some("scopes")
    );
    let r_tool: AgentResponse = engine.call(AgentRequest::new(
        "ui.select_tool".to_string(),
        None,
        json!({"tool": "brush", "brush_size": 32.0, "brush_hardness": 0.75}),
    ));
    assert!(
        r_tool.get_ok(),
        "ui.select_tool failed: {:?}",
        r_tool.error()
    );
    assert_eq!(
        r_tool.get_result()["state"]["active_tool"].as_str(),
        Some("brush")
    );
    let r_cmp: AgentResponse = engine.call(AgentRequest::new(
        "ui.show_comparison".to_string(),
        None,
        json!({"mode": "split_wipe", "split_position": 0.65, "reference_checkpoint": "orig"}),
    ));
    assert!(
        r_cmp.get_ok(),
        "ui.show_comparison failed: {:?}",
        r_cmp.error()
    );
    assert_eq!(
        r_cmp.get_result()["state"]["comparison_mode"].as_str(),
        Some("split_wipe")
    );
    let r_state: AgentResponse = engine.call(AgentRequest::new(
        "ui.get_state".to_string(),
        None,
        json!({"drain_events": true}),
    ));
    assert!(r_state.get_ok());
    assert_eq!(r_state.get_result()["state"]["zoom"].as_f64(), Some(2.5));
    assert_eq!(
        r_state.get_result()["state"]["active_panel"].as_str(),
        Some("scopes")
    );
    assert_eq!(
        r_state.get_result()["state"]["active_tool"].as_str(),
        Some("brush")
    );
    assert_eq!(
        r_state.get_result()["state"]["comparison_split"].as_f64(),
        Some(0.65)
    );
    let events: &Vec<Value> = r_state.get_result()["events"]
        .as_array()
        .expect("ui events");
    assert_eq!(events.len(), 4);
    assert_eq!(events[0]["event_type"].as_str(), Some("view_changed"));
    assert_eq!(events[1]["event_type"].as_str(), Some("panel_focused"));
    assert_eq!(events[2]["event_type"].as_str(), Some("tool_selected"));
    assert_eq!(events[3]["event_type"].as_str(), Some("comparison_changed"));
    let r_state2: AgentResponse = engine.call(AgentRequest::new(
        "ui.get_state".to_string(),
        None,
        json!({}),
    ));
    assert_eq!(
        r_state2.get_result()["pending_event_count"].as_u64(),
        Some(0)
    );
    let r_bad_zoom: AgentResponse = engine.call(AgentRequest::new(
        "ui.set_view".to_string(),
        None,
        json!({"zoom": 999.0}),
    ));
    assert!(!r_bad_zoom.get_ok());
    let r_rollback: AgentResponse = engine.call(AgentRequest::new(
        "pipeline.run".to_string(),
        None,
        json!({
            "steps": [
                {"tool": "ui.focus_panel", "args": {"panel": "astro"}},
                {"tool": "session.close", "args": {"session_id": "nonexistent_session_xyz"}}
            ]
        }),
    ));
    assert!(!r_rollback.get_ok());
    let r_after_rb: AgentResponse = engine.call(AgentRequest::new(
        "ui.get_state".to_string(),
        None,
        json!({}),
    ));
    assert_eq!(
        r_after_rb.get_result()["state"]["active_panel"].as_str(),
        Some("scopes")
    );
    let custom_bridge: InMemoryUiBridge = InMemoryUiBridge::new();
    engine.set_ui_bridge(Box::new(custom_bridge));
    let mut ext_state: UiViewState = engine.ui_bridge_state();
    ext_state.set_theme("light".to_string());
    ext_state.set_zoom(4.0);
    engine.sync_external_ui_state(ext_state);
    assert_eq!(engine.ui_bridge_state().get_theme(), "light");
    assert_eq!(engine.ui_bridge_state().get_zoom(), 4.0);
    let drained_ext: Vec<UiBridgeEvent> = engine.drain_ui_events();
    assert_eq!(drained_ext.len(), 1);
    assert_eq!(drained_ext[0].get_event_type(), "state_synced");
    let ann_scopes: ToolAnnotations = ToolCatalog::annotations_for("inspect.scopes");
    assert!(ann_scopes.get_read_only_hint());
    assert!(!ann_scopes.get_destructive_hint());
    let custom_dyn: Box<dyn AgentUiBridge> = Box::new(InMemoryUiBridge::new());
    engine.set_ui_bridge(custom_dyn);
    assert_eq!(engine.ui_bridge_state().get_active_panel(), "develop");
}

#[test]
fn wave3_preview_lru_cache_1000x_repeat_speed_and_invalidation() {
    let (w, h): (u32, u32) = (3840, 2160);
    let mut raw: Vec<f32> = vec![0.0_f32; (w as usize) * (h as usize) * 4];
    for y in 0..(h as usize) {
        let vf: f32 = (y as f32) / (h as f32);
        let row: usize = y * (w as usize) * 4;
        for x in 0..(w as usize) {
            let uf: f32 = (x as f32) / (w as f32);
            let i: usize = row + x * 4;
            raw[i] = 0.1 + 0.6 * uf;
            raw[i + 1] = 0.15 + 0.5 * vf;
            raw[i + 2] = 0.2 + 0.3 * (1.0 - uf);
            raw[i + 3] = 1.0;
        }
    }
    let img: Rgba32FImage = Rgba32FImage::from_raw(w, h, raw).expect("4k img");
    let mut engine: AgentEngine = AgentEngine::new();
    engine.attach_photo("k4_cache".to_string(), Document::new(img).expect("4k doc"));
    let t_cold: Instant = Instant::now();
    let r_cold: AgentResponse = engine.call(AgentRequest::new(
        "inspect.preview_image".to_string(),
        Some("k4_cache".to_string()),
        json!({"max_dim": 512, "format": "png"}),
    ));
    let cold_ms: f64 = t_cold.elapsed().as_secs_f64() * 1000.0;
    assert!(r_cold.get_ok());
    assert_eq!(r_cold.get_result()["cache_hit"].as_bool(), Some(false));
    let cold_b64: String = r_cold.get_result()["data_base64"]
        .as_str()
        .expect("cold b64")
        .to_string();
    let cold_png: DynamicImage =
        load_from_memory(&decode_b64_wave3(&cold_b64)).expect("decode cold png");
    assert_eq!(cold_png.dimensions(), (512, 288));
    let t_hot: Instant = Instant::now();
    let mut last_hot_b64: String = String::new();
    for _ in 0..20_usize {
        let r_hot: AgentResponse = engine.call(AgentRequest::new(
            "inspect.preview_image".to_string(),
            Some("k4_cache".to_string()),
            json!({"max_dim": 512, "format": "png"}),
        ));
        assert!(r_hot.get_ok());
        assert_eq!(r_hot.get_result()["cache_hit"].as_bool(), Some(true));
        last_hot_b64 = r_hot.get_result()["data_base64"]
            .as_str()
            .expect("hot b64")
            .to_string();
    }
    let hot_avg_ms: f64 = (t_hot.elapsed().as_secs_f64() * 1000.0) / 20.0;
    assert_eq!(cold_b64, last_hot_b64);
    assert!(
        hot_avg_ms < cold_ms,
        "expected cached preview ({hot_avg_ms:.4}ms) faster than cold ({cold_ms:.2}ms)"
    );
    let r_jpg_cold: AgentResponse = engine.call(AgentRequest::new(
        "inspect.preview_image".to_string(),
        Some("k4_cache".to_string()),
        json!({"max_dim": 512, "format": "jpeg", "jpeg_quality": 85}),
    ));
    assert!(r_jpg_cold.get_ok());
    assert_eq!(r_jpg_cold.get_result()["cache_hit"].as_bool(), Some(false));
    let r_jpg_hot: AgentResponse = engine.call(AgentRequest::new(
        "inspect.preview_image".to_string(),
        Some("k4_cache".to_string()),
        json!({"max_dim": 512, "format": "jpeg", "jpeg_quality": 85}),
    ));
    assert!(r_jpg_hot.get_ok());
    assert_eq!(r_jpg_hot.get_result()["cache_hit"].as_bool(), Some(true));
    assert_eq!(
        r_jpg_cold.get_result()["data_base64"].as_str(),
        r_jpg_hot.get_result()["data_base64"].as_str()
    );
    let mut small_eng: AgentEngine = AgentEngine::new();
    assert!(
        small_eng
            .call(AgentRequest::new(
                "session.create_photo".to_string(),
                Some("inv_p".to_string()),
                json!({"width": 48, "height": 48, "fill_rgba": [0.2, 0.2, 0.2, 1.0]}),
            ))
            .get_ok()
    );
    let r_pre: AgentResponse = small_eng.call(AgentRequest::new(
        "inspect.preview_image".to_string(),
        Some("inv_p".to_string()),
        json!({"max_dim": 48, "format": "png"}),
    ));
    assert_eq!(r_pre.get_result()["cache_hit"].as_bool(), Some(false));
    let pre_b64: String = r_pre.get_result()["data_base64"]
        .as_str()
        .expect("pre b64")
        .to_string();
    assert!(
        small_eng
            .call(AgentRequest::new(
                "develop.adjust".to_string(),
                Some("inv_p".to_string()),
                json!({"adjustments": {"exposure": 1.5}}),
            ))
            .get_ok()
    );
    let r_post: AgentResponse = small_eng.call(AgentRequest::new(
        "inspect.preview_image".to_string(),
        Some("inv_p".to_string()),
        json!({"max_dim": 48, "format": "png"}),
    ));
    assert_eq!(r_post.get_result()["cache_hit"].as_bool(), Some(false));
    let post_b64: String = r_post.get_result()["data_base64"]
        .as_str()
        .expect("post b64")
        .to_string();
    assert_ne!(pre_b64, post_b64);
    assert!(
        small_eng
            .call(AgentRequest::new(
                "session.undo".to_string(),
                Some("inv_p".to_string()),
                json!({}),
            ))
            .get_ok()
    );
    let r_undone: AgentResponse = small_eng.call(AgentRequest::new(
        "inspect.preview_image".to_string(),
        Some("inv_p".to_string()),
        json!({"max_dim": 48, "format": "png"}),
    ));
    assert_eq!(r_undone.get_result()["cache_hit"].as_bool(), Some(false));
    assert_eq!(
        r_undone.get_result()["data_base64"].as_str(),
        Some(pre_b64.as_str())
    );
    for dim in 16..=85_u32 {
        let r_lru: AgentResponse = small_eng.call(AgentRequest::new(
            "inspect.preview_image".to_string(),
            Some("inv_p".to_string()),
            json!({"max_dim": dim, "format": "png"}),
        ));
        assert!(r_lru.get_ok());
    }
    let r_evicted: AgentResponse = small_eng.call(AgentRequest::new(
        "inspect.preview_image".to_string(),
        Some("inv_p".to_string()),
        json!({"max_dim": 16, "format": "png"}),
    ));
    assert_eq!(r_evicted.get_result()["cache_hit"].as_bool(), Some(false));
    let (_, _, _, arc1, hit1): (u32, u32, String, Arc<String>, bool) = engine
        .preview_base64_arc(Some("k4_cache"), 512, "png", 85, false, None)
        .expect("arc1");
    let (_, _, _, arc2, hit2): (u32, u32, String, Arc<String>, bool) = engine
        .preview_base64_arc(Some("k4_cache"), 512, "png", 85, false, None)
        .expect("arc2");
    assert!(hit1 && hit2);
    assert!(Arc::ptr_eq(&arc1, &arc2));
    let mut streamed: String = String::new();
    let (stream_len, stream_hit): (usize, bool) = engine
        .stream_preview_base64_chunks(Some("k4_cache"), 512, "png", 2048, |chunk: &str| {
            streamed.push_str(chunk);
        })
        .expect("stream chunks");
    assert!(stream_hit);
    assert_eq!(stream_len, arc1.len());
    assert_eq!(streamed, *arc1);
    let preview_uri: String = ["darkroom:", "", "session", "k4_cache", "preview.png"].join("/");
    let scopes_uri: String = ["darkroom:", "", "session", "k4_cache", "scopes.png"].join("/");
    for uri in [preview_uri, scopes_uri] {
        let req_str: String = json!({
            "jsonrpc": "2.0",
            "id": 500,
            "method": "resources/read",
            "params": {"uri": uri}
        })
        .to_string();
        let rep1: String = McpServer::handle_line(&mut engine, &req_str).expect("res1");
        let rep2: String = McpServer::handle_line(&mut engine, &req_str).expect("res2");
        assert_eq!(rep1, rep2);
    }
    println!(
        "[bench:agent-preview-cache] 4k_cold={cold_ms:.2}ms 4k_hot_avg={hot_avg_ms:.4}ms speedup={:.1}x",
        cold_ms / hot_avg_ms.max(0.0001)
    );
}

#[test]
fn wave3_bounce_duplicate_stems_completion_enums_and_transactional_restore() {
    let dir: TempDir = tempdir().expect("dup stem dir");
    let card_a: PathBuf = dir.path().join("card_a");
    let card_b: PathBuf = dir.path().join("card_b");
    let card_c: PathBuf = dir.path().join("card_c");
    fs::create_dir_all(&card_a).expect("mkdir a");
    fs::create_dir_all(&card_b).expect("mkdir b");
    fs::create_dir_all(&card_c).expect("mkdir c");
    let p_a: PathBuf = card_a.join("shot.png");
    let p_b: PathBuf = card_b.join("shot.png");
    let p_c: PathBuf = card_c.join("SHOT.png");
    let colors: [(&PathBuf, [f32; 4]); 3] = [
        (&p_a, [0.8, 0.1, 0.1, 1.0]),
        (&p_b, [0.1, 0.8, 0.1, 1.0]),
        (&p_c, [0.1, 0.1, 0.8, 1.0]),
    ];
    for (path, rgba) in colors {
        let mut maker: AgentEngine = AgentEngine::new();
        assert!(
            maker
                .call(AgentRequest::new(
                    "session.create_photo".to_string(),
                    Some("g".to_string()),
                    json!({"width": 16, "height": 16, "fill_rgba": rgba}),
                ))
                .get_ok()
        );
        assert!(
            maker
                .call(AgentRequest::new(
                    "session.export_image".to_string(),
                    Some("g".to_string()),
                    json!({"path": path.to_string_lossy().to_string(), "extension": "png"}),
                ))
                .get_ok()
        );
    }
    let out_batch: PathBuf = dir.path().join("batch_dup_out");
    let out_macro: PathBuf = dir.path().join("macro_dup_out");
    let mut engine: AgentEngine = AgentEngine::new();
    let inputs_json: Value = json!([
        p_a.to_string_lossy().to_string(),
        p_b.to_string_lossy().to_string(),
        p_c.to_string_lossy().to_string()
    ]);
    let r_batch: AgentResponse = engine.call(AgentRequest::new(
        "batch.run".to_string(),
        None,
        json!({
            "inputs": inputs_json,
            "output_dir": out_batch.to_string_lossy().to_string(),
            "steps": [{"tool": "develop.adjust", "args": {"adjustments": {"exposure": 0.0}}}],
            "concurrency": 3
        }),
    ));
    assert!(r_batch.get_ok(), "dup batch failed: {:?}", r_batch.error());
    let batch_items: &Vec<Value> = r_batch.get_result()["items"]
        .as_array()
        .expect("batch items");
    let mut seen_batch_paths: BTreeSet<String> = BTreeSet::new();
    for item in batch_items {
        let out_p: &str = item["output"].as_str().expect("out path");
        assert!(Path::new(out_p).is_file(), "missing output {out_p}");
        assert!(
            seen_batch_paths.insert(out_p.to_ascii_lowercase()),
            "duplicate output path collision: {out_p}"
        );
    }
    assert_eq!(seen_batch_paths.len(), 3);
    let px0: Rgba<u8> =
        load_from_memory(&fs::read(batch_items[0]["output"].as_str().expect("o0")).expect("r0"))
            .expect("d0")
            .to_rgba8()
            .get_pixel(8, 8)
            .to_owned();
    let px1: Rgba<u8> =
        load_from_memory(&fs::read(batch_items[1]["output"].as_str().expect("o1")).expect("r1"))
            .expect("d1")
            .to_rgba8()
            .get_pixel(8, 8)
            .to_owned();
    let px2: Rgba<u8> =
        load_from_memory(&fs::read(batch_items[2]["output"].as_str().expect("o2")).expect("r2"))
            .expect("d2")
            .to_rgba8()
            .get_pixel(8, 8)
            .to_owned();
    assert!(px0[0] > px0[1] && px0[0] > px0[2]);
    assert!(px1[1] > px1[0] && px1[1] > px1[2]);
    assert!(px2[2] > px2[0] && px2[2] > px2[1]);
    assert!(
        engine
            .call(AgentRequest::new(
                "macro.import_json".to_string(),
                None,
                json!({
                    "macro": {
                        "version": 1,
                        "name": "noop_m",
                        "steps": [{"tool": "develop.adjust", "args": {"adjustments": {"exposure": 0.0}}}]
                    }
                }),
            ))
            .get_ok()
    );
    let r_mb: AgentResponse = engine.call(AgentRequest::new(
        "macro.play".to_string(),
        None,
        json!({
            "name": "noop_m",
            "inputs": inputs_json,
            "output_dir": out_macro.to_string_lossy().to_string(),
            "concurrency": 3
        }),
    ));
    assert!(r_mb.get_ok(), "dup macro batch failed: {:?}", r_mb.error());
    let mb_items: &Vec<Value> = r_mb.get_result()["items"].as_array().expect("mb items");
    let mut seen_mb_paths: BTreeSet<String> = BTreeSet::new();
    for item in mb_items {
        let out_p: &str = item["output"].as_str().expect("mb out");
        assert!(Path::new(out_p).is_file(), "missing macro output {out_p}");
        assert!(
            seen_mb_paths.insert(out_p.to_ascii_lowercase()),
            "duplicate macro batch output path collision: {out_p}"
        );
    }
    assert_eq!(seen_mb_paths.len(), 3);
    let comp_ui_tool: Value = from_str(
        &McpServer::handle_line(
            &mut engine,
            &json!({
                "jsonrpc": "2.0",
                "id": 901,
                "method": "completion/complete",
                "params": {
                    "ref": {"type": "ref/tool", "name": "ui.select_tool"},
                    "argument": {"name": "tool", "value": ""}
                }
            })
            .to_string(),
        )
        .expect("ui tool comp"),
    )
    .expect("ui tool comp json");
    let ui_vals: &Vec<Value> = comp_ui_tool["result"]["completion"]["values"]
        .as_array()
        .expect("ui tool vals");
    assert_eq!(
        comp_ui_tool["result"]["completion"]["total"].as_u64(),
        Some(14)
    );
    assert_eq!(
        comp_ui_tool["result"]["completion"]["hasMore"].as_bool(),
        Some(false)
    );
    assert!(ui_vals.iter().any(|v: &Value| v.as_str() == Some("zoom")));
    assert!(
        !ui_vals
            .iter()
            .any(|v: &Value| v.as_str().is_some_and(|s: &str| s.contains('.')))
    );
    let comp_paint_tool: Value = from_str(
        &McpServer::handle_line(
            &mut engine,
            &json!({
                "jsonrpc": "2.0",
                "id": 902,
                "method": "completion/complete",
                "params": {
                    "ref": {"type": "ref/tool", "name": "paint.stroke"},
                    "argument": {"name": "tool", "value": ""}
                }
            })
            .to_string(),
        )
        .expect("paint tool comp"),
    )
    .expect("paint tool comp json");
    let paint_vals: &Vec<Value> = comp_paint_tool["result"]["completion"]["values"]
        .as_array()
        .expect("paint vals");
    assert_eq!(
        comp_paint_tool["result"]["completion"]["total"].as_u64(),
        Some(11)
    );
    assert!(
        !paint_vals
            .iter()
            .any(|v: &Value| v.as_str().is_some_and(|s: &str| s.contains('.')))
    );
    let mut tx_engine: AgentEngine = AgentEngine::new();
    assert!(
        tx_engine
            .call(AgentRequest::new(
                "session.create_photo".to_string(),
                Some("tx_p".to_string()),
                json!({"width": 16, "height": 16, "fill_rgba": [0.3, 0.3, 0.3, 1.0]}),
            ))
            .get_ok()
    );
    let r_bench: AgentResponse = tx_engine.call(AgentRequest::new(
        "pipeline.benchmark".to_string(),
        Some("tx_p".to_string()),
        json!({
            "iterations": 2,
            "restore_after": true,
            "steps": [
                {"tool": "ui.set_view", "args": {"zoom": 8.0}},
                {
                    "tool": "macro.import_json",
                    "args": {
                        "overwrite": true,
                        "macro": {
                            "version": 1,
                            "name": "leaked_bench_macro",
                            "steps": [{"tool": "develop.adjust", "args": {"adjustments": {"exposure": 0.1}}}]
                        }
                    }
                }
            ]
        }),
    ));
    assert!(r_bench.get_ok(), "bench failed: {:?}", r_bench.error());
    assert_eq!(tx_engine.ui_bridge_state().get_zoom(), 1.0);
    let bench_macros: AgentResponse =
        tx_engine.call(AgentRequest::new("macro.list".to_string(), None, json!({})));
    assert_eq!(bench_macros.get_result()["count"].as_u64(), Some(0));
    assert!(
        tx_engine
            .call(AgentRequest::new(
                "macro.import_json".to_string(),
                None,
                json!({
                    "macro": {
                        "version": 1,
                        "name": "leaky_rollback_macro",
                        "steps": [
                            {
                                "tool": "preset.save",
                                "args": {
                                    "name": "leaked_preset",
                                    "steps": [{"tool": "develop.adjust", "args": {"adjustments": {"exposure": 0.1}}}]
                                }
                            },
                            {
                                "tool": "macro.import_json",
                                "args": {
                                    "macro": {
                                        "version": 1,
                                        "name": "leaked_inner_macro",
                                        "steps": [{"tool": "develop.adjust", "args": {"adjustments": {"exposure": 0.1}}}]
                                    }
                                }
                            },
                            {"tool": "ui.set_view", "args": {"zoom": 6.0}},
                            {"tool": "develop.adjust", "args": {"adjustments": {"exposure": 3.5}}}
                        ],
                        "guard": {"if_psnr_lt": 30.0, "on_trigger": "abort_rollback"}
                    }
                }),
            ))
            .get_ok()
    );
    let r_rb: AgentResponse = tx_engine.call(AgentRequest::new(
        "macro.play".to_string(),
        Some("tx_p".to_string()),
        json!({"name": "leaky_rollback_macro"}),
    ));
    assert!(!r_rb.get_ok());
    assert_eq!(r_rb.get_result()["rolled_back"].as_bool(), Some(true));
    assert_eq!(tx_engine.ui_bridge_state().get_zoom(), 1.0);
    let presets_after: AgentResponse = tx_engine.call(AgentRequest::new(
        "preset.list".to_string(),
        None,
        json!({}),
    ));
    assert_eq!(
        presets_after.get_result()["presets"]
            .as_array()
            .map(Vec::len),
        Some(0)
    );
    let macros_after: AgentResponse =
        tx_engine.call(AgentRequest::new("macro.list".to_string(), None, json!({})));
    assert_eq!(macros_after.get_result()["count"].as_u64(), Some(1));
}
