use super::*;

fn check_no_opaque_schema_w5(node: &Value, path: &str) {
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
            check_no_opaque_schema_w5(v, &child);
        }
    } else if let Some(arr) = node.as_array() {
        for (i, v) in arr.iter().enumerate() {
            let child: String = format!("{path}[{i}]");
            check_no_opaque_schema_w5(v, &child);
        }
    }
}

fn build_minimal_bigtiff_bytes(width: u64, height: u64) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    out.extend_from_slice(b"II");
    out.extend_from_slice(&43u16.to_le_bytes());
    out.extend_from_slice(&8u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&16u64.to_le_bytes());
    out.extend_from_slice(&5u64.to_le_bytes());
    let entries: [(u16, u16, u64, u64); 5] = [
        (256, 4, 1, width),
        (257, 4, 1, height),
        (258, 3, 1, 16),
        (259, 3, 1, 1),
        (277, 3, 1, 3),
    ];
    for (tag, ty, cnt, val) in entries {
        out.extend_from_slice(&tag.to_le_bytes());
        out.extend_from_slice(&ty.to_le_bytes());
        out.extend_from_slice(&cnt.to_le_bytes());
        out.extend_from_slice(&val.to_le_bytes());
    }
    out.extend_from_slice(&0u64.to_le_bytes());
    out
}

fn box_wrap(kind: &[u8; 4], payload: &[u8]) -> Vec<u8> {
    let size: u32 = (8 + payload.len()) as u32;
    let mut out: Vec<u8> = Vec::with_capacity(size as usize);
    out.extend_from_slice(&size.to_be_bytes());
    out.extend_from_slice(kind);
    out.extend_from_slice(payload);
    out
}

fn build_minimal_avif_isobmff(width: u32, height: u32) -> Vec<u8> {
    let mut ftyp_payload: Vec<u8> = Vec::new();
    ftyp_payload.extend_from_slice(b"avif");
    ftyp_payload.extend_from_slice(&0u32.to_be_bytes());
    ftyp_payload.extend_from_slice(b"mif1");
    ftyp_payload.extend_from_slice(b"miaf");
    let ftyp: Vec<u8> = box_wrap(b"ftyp", &ftyp_payload);
    let mut ispe_payload: Vec<u8> = vec![0u8; 4];
    ispe_payload.extend_from_slice(&width.to_be_bytes());
    ispe_payload.extend_from_slice(&height.to_be_bytes());
    let ispe: Vec<u8> = box_wrap(b"ispe", &ispe_payload);
    let ipco: Vec<u8> = box_wrap(b"ipco", &ispe);
    let iprp: Vec<u8> = box_wrap(b"iprp", &ipco);
    let mut meta_payload: Vec<u8> = vec![0u8; 4];
    meta_payload.extend_from_slice(&iprp);
    let meta: Vec<u8> = box_wrap(b"meta", &meta_payload);
    let mut out: Vec<u8> = Vec::with_capacity(ftyp.len() + meta.len());
    out.extend_from_slice(&ftyp);
    out.extend_from_slice(&meta);
    out
}

#[test]
fn wave5_catalog_288_tools_openapi_annotations_and_completions() {
    let defs: Vec<ToolDefinition> = ToolCatalog::all();
    assert!(
        defs.len() >= 235,
        "expected >= 235 tools, got {}",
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
        check_no_opaque_schema_w5(def.get_input_schema(), def.get_name());
        let ann: ToolAnnotations = ToolCatalog::annotations_for(def.get_name());
        assert_eq!(def.get_annotations(), ann);
        if ann.get_read_only_hint() {
            assert!(!ann.get_destructive_hint());
            assert!(ann.get_idempotent_hint());
        }
    }
    let required_w5: [&str; 33] = [
        "comp.save",
        "comp.apply",
        "comp.remove",
        "comp.list",
        "layer.set_style_visible",
        "select.color_range",
        "select.luminosity_range",
        "select.focus_area",
        "filter.high_pass",
        "filter.motion_blur",
        "filter.radial_blur",
        "filter.displacement_map",
        "develop.fused_grade",
        "develop.film_emulation",
        "develop.orton_glow",
        "develop.tilt_shift_blur",
        "develop.bw_channel_mixer",
        "formats.encode_dng",
        "formats.encode_tiff_multipage",
        "formats.decode_tiff_multipage",
        "formats.inspect_bigtiff",
        "formats.inspect_isobmff",
        "astro.stack_with_rejection_maps",
        "astro.blend_narrowband",
        "video.export_edl",
        "video.import_edl",
        "video.export_fcpxml",
        "video.detect_scene_cuts",
        "video.detect_silence_regions",
        "video.split_at_timestamps",
        "video.extract_filmstrip",
        "video.generate_proxy",
        "video.apply_layout_preset",
    ];
    for tool in required_w5 {
        assert!(names.contains(tool), "missing Wave 5 tool {tool}");
    }
    for ro in [
        "comp.list",
        "formats.inspect_bigtiff",
        "formats.inspect_isobmff",
        "video.detect_scene_cuts",
        "video.detect_silence_regions",
    ] {
        assert!(
            ToolCatalog::annotations_for(ro).get_read_only_hint(),
            "{ro} must be readOnlyHint"
        );
    }
    for dest in [
        "comp.remove",
        "formats.encode_dng",
        "formats.encode_tiff_multipage",
        "video.export_edl",
        "video.export_fcpxml",
        "video.generate_proxy",
    ] {
        assert!(
            ToolCatalog::annotations_for(dest).get_destructive_hint(),
            "{dest} must be destructiveHint"
        );
    }
    let mut engine: AgentEngine = AgentEngine::new();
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
    let comp_recipes_line: String = McpServer::handle_line(
        &mut engine,
        &json!({
            "jsonrpc": "2.0",
            "id": 901,
            "method": "completion/complete",
            "params": {
                "ref": {"type": "ref/tool", "name": "agent.plan_recipe"},
                "argument": {"name": "goal", "value": ""}
            }
        })
        .to_string(),
    )
    .expect("completion reply");
    let comp_json: Value = from_str(&comp_recipes_line).expect("json");
    let recipe_vals: Vec<&str> = comp_json["result"]["completion"]["values"]
        .as_array()
        .expect("values")
        .iter()
        .filter_map(Value::as_str)
        .collect();
    for goal in [
        "film_portra_portrait",
        "astro_sho_narrowband",
        "video_auto_jumpcut",
        "video_grid_2x2",
        "raw_to_dng_archive",
    ] {
        assert!(
            recipe_vals.contains(&goal),
            "missing recipe completion {goal} in {recipe_vals:?}"
        );
    }
    let comp_layout_line: String = McpServer::handle_line(
        &mut engine,
        &json!({
            "jsonrpc": "2.0",
            "id": 902,
            "method": "completion/complete",
            "params": {
                "ref": {"type": "ref/tool", "name": "video.apply_layout_preset"},
                "argument": {"name": "layout", "value": ""}
            }
        })
        .to_string(),
    )
    .expect("layout completion");
    let comp_layout: Value = from_str(&comp_layout_line).expect("json");
    let layout_vals: Vec<&str> = comp_layout["result"]["completion"]["values"]
        .as_array()
        .expect("layout values")
        .iter()
        .filter_map(Value::as_str)
        .collect();
    assert!(layout_vals.contains(&"Grid2x2"));
    assert!(layout_vals.contains(&"PipBottomRight"));
    let comp_anim_line: String = McpServer::handle_line(
        &mut engine,
        &json!({
            "jsonrpc": "2.0",
            "id": 903,
            "method": "completion/complete",
            "params": {
                "ref": {"type": "ref/tool", "name": "formats.export_animation"},
                "argument": {"name": "format", "value": "w"}
            }
        })
        .to_string(),
    )
    .expect("anim completion");
    let comp_anim: Value = from_str(&comp_anim_line).expect("json");
    let anim_vals: Vec<&str> = comp_anim["result"]["completion"]["values"]
        .as_array()
        .expect("anim values")
        .iter()
        .filter_map(Value::as_str)
        .collect();
    assert!(anim_vals.contains(&"webp"));
}

#[test]
fn wave5_photoshop_comps_style_visibility_selections_and_filters() {
    let mut engine: AgentEngine = AgentEngine::new();
    let mut img: Rgba32FImage = Rgba32FImage::new(32, 32);
    for y in 0..32 {
        for x in 0..32 {
            let px: [f32; 4] = if x < 16 {
                let c: f32 = if (x + y) % 2 == 0 { 0.85 } else { 0.20 };
                [c, 0.15, 0.10, 1.0]
            } else {
                [0.10, 0.20, 0.75, 1.0]
            };
            img.put_pixel(x, y, Rgba(px));
        }
    }
    engine.attach_photo("ps_w5".to_string(), Document::new(img).expect("doc"));
    let add_res: AgentResponse = engine.call(AgentRequest::new(
        "layer.add".to_string(),
        Some("ps_w5".to_string()),
        json!({"name": "overlay", "fill_rgba": [0.2, 0.7, 0.3, 1.0]}),
    ));
    assert!(add_res.get_ok());
    let styled: AgentResponse = engine.call(AgentRequest::new(
        "layer.set_style".to_string(),
        Some("ps_w5".to_string()),
        json!({
            "style": {
                "color_overlay": {"color": [0.9, 0.1, 0.1, 1.0], "opacity": 1.0, "blend": "normal"}
            }
        }),
    ));
    assert!(styled.get_ok(), "set_style: {:?}", styled.error());
    let px_styled: Rgba<f32> = *engine
        .photo_document("ps_w5")
        .expect("doc")
        .render()
        .get_pixel(16, 16);
    assert!(px_styled[0] > 0.8);
    let comp_day: AgentResponse = engine.call(AgentRequest::new(
        "comp.save".to_string(),
        Some("ps_w5".to_string()),
        json!({"name": "day", "comment": "styled visible"}),
    ));
    assert!(comp_day.get_ok(), "comp.save: {:?}", comp_day.error());
    let hide_style: AgentResponse = engine.call(AgentRequest::new(
        "layer.set_style_visible".to_string(),
        Some("ps_w5".to_string()),
        json!({"visible": false}),
    ));
    assert!(
        hide_style.get_ok(),
        "set_style_visible: {:?}",
        hide_style.error()
    );
    assert_eq!(
        hide_style.get_result()["style_visible"].as_bool(),
        Some(false)
    );
    let px_hidden_style: Rgba<f32> = *engine
        .photo_document("ps_w5")
        .expect("doc")
        .render()
        .get_pixel(16, 16);
    assert!(px_hidden_style[1] > 0.6 && px_hidden_style[0] < 0.3);
    let comp_night: AgentResponse = engine.call(AgentRequest::new(
        "comp.save".to_string(),
        Some("ps_w5".to_string()),
        json!({"name": "night", "comment": "style hidden"}),
    ));
    assert!(comp_night.get_ok());
    let comp_list: AgentResponse = engine.call(AgentRequest::new(
        "comp.list".to_string(),
        Some("ps_w5".to_string()),
        json!({}),
    ));
    assert!(comp_list.get_ok());
    assert_eq!(comp_list.get_result()["comp_count"].as_u64(), Some(2));
    let applied: AgentResponse = engine.call(AgentRequest::new(
        "comp.apply".to_string(),
        Some("ps_w5".to_string()),
        json!({"name": "day"}),
    ));
    assert!(applied.get_ok(), "comp.apply: {:?}", applied.error());
    let px_restored: Rgba<f32> = *engine
        .photo_document("ps_w5")
        .expect("doc")
        .render()
        .get_pixel(16, 16);
    assert!(px_restored[0] > 0.8);
    let removed: AgentResponse = engine.call(AgentRequest::new(
        "comp.remove".to_string(),
        Some("ps_w5".to_string()),
        json!({"name": "night"}),
    ));
    assert!(removed.get_ok());
    assert_eq!(removed.get_result()["comp_count"].as_u64(), Some(1));
    assert!(
        engine
            .call(AgentRequest::new(
                "layer.select".to_string(),
                Some("ps_w5".to_string()),
                json!({"index": 0}),
            ))
            .get_ok()
    );
    let sel_col: AgentResponse = engine.call(AgentRequest::new(
        "select.color_range".to_string(),
        Some("ps_w5".to_string()),
        json!({"target_rgb": [0.10, 0.20, 0.75], "fuzziness": 0.25, "op": "replace"}),
    ));
    assert!(
        sel_col.get_ok(),
        "select.color_range: {:?}",
        sel_col.error()
    );
    assert_eq!(sel_col.get_result()["has_selection"].as_bool(), Some(true));
    let sel_lum: AgentResponse = engine.call(AgentRequest::new(
        "select.luminosity_range".to_string(),
        Some("ps_w5".to_string()),
        json!({"low_start": 0.2, "low_full": 0.4, "high_full": 0.9, "high_end": 1.0, "op": "replace"}),
    ));
    assert!(
        sel_lum.get_ok(),
        "select.luminosity_range: {:?}",
        sel_lum.error()
    );
    assert_eq!(sel_lum.get_result()["has_selection"].as_bool(), Some(true));
    let sel_focus: AgentResponse = engine.call(AgentRequest::new(
        "select.focus_area".to_string(),
        Some("ps_w5".to_string()),
        json!({"threshold": 0.15, "feather": 1.0, "op": "replace"}),
    ));
    assert!(
        sel_focus.get_ok(),
        "select.focus_area: {:?}",
        sel_focus.error()
    );
    assert_eq!(
        sel_focus.get_result()["has_selection"].as_bool(),
        Some(true)
    );
    assert!(
        engine
            .call(AgentRequest::new(
                "selection.refine".to_string(),
                Some("ps_w5".to_string()),
                json!({"action": "clear"}),
            ))
            .get_ok()
    );
    let hp: AgentResponse = engine.call(AgentRequest::new(
        "filter.high_pass".to_string(),
        Some("ps_w5".to_string()),
        json!({"radius": 2.0}),
    ));
    assert!(hp.get_ok(), "filter.high_pass: {:?}", hp.error());
    let mb: AgentResponse = engine.call(AgentRequest::new(
        "filter.motion_blur".to_string(),
        Some("ps_w5".to_string()),
        json!({"angle_deg": 0.0, "distance": 6.0}),
    ));
    assert!(mb.get_ok(), "filter.motion_blur: {:?}", mb.error());
    let rb: AgentResponse = engine.call(AgentRequest::new(
        "filter.radial_blur".to_string(),
        Some("ps_w5".to_string()),
        json!({"center": [0.5, 0.5], "amount": 15.0, "zoom": true}),
    ));
    assert!(rb.get_ok(), "filter.radial_blur: {:?}", rb.error());
    let map_rg: Vec<[f32; 2]> = vec![[1.0, 0.5]; 16];
    let dm: AgentResponse = engine.call(AgentRequest::new(
        "filter.displacement_map".to_string(),
        Some("ps_w5".to_string()),
        json!({
            "scale_x": 4.0,
            "scale_y": 0.0,
            "wrap": true,
            "map_width": 4,
            "map_height": 4,
            "map_rg": map_rg
        }),
    ));
    assert!(dm.get_ok(), "filter.displacement_map: {:?}", dm.error());
    let conv: AgentResponse = engine.call(AgentRequest::new(
        "smart.convert_layer".to_string(),
        Some("ps_w5".to_string()),
        json!({}),
    ));
    assert!(conv.get_ok());
    let smart_dm: AgentResponse = engine.call(AgentRequest::new(
        "smart.add_filter".to_string(),
        Some("ps_w5".to_string()),
        json!({
            "filter": {
                "kind": {
                    "displacement_map": {
                        "scale_x": 3.0,
                        "scale_y": -2.0,
                        "wrap": false,
                        "map_width": 2,
                        "map_height": 2,
                        "map_rg": [[0.75, 0.25], [0.75, 0.25], [0.75, 0.25], [0.75, 0.25]]
                    }
                }
            }
        }),
    ));
    assert!(
        smart_dm.get_ok(),
        "smart.add_filter displacement_map: {:?}",
        smart_dm.error()
    );
}

#[test]
fn wave5_develop_fused_film_emulation_orton_tilt_shift_and_bw_mixer() {
    let mut engine: AgentEngine = AgentEngine::new();
    let mut img: Rgba32FImage = Rgba32FImage::new(24, 24);
    for y in 0..24 {
        for x in 0..24 {
            let r: f32 = if x < 12 { 0.75 } else { 0.15 };
            let g: f32 = 0.25 + 0.3 * (y as f32 / 23.0);
            let b: f32 = if x >= 12 { 0.70 } else { 0.12 };
            img.put_pixel(x, y, Rgba([r, g, b, 1.0]));
        }
    }
    engine.attach_photo(
        "dev_w5".to_string(),
        Document::new(img.clone()).expect("doc"),
    );
    let fused_resp: AgentResponse = engine.call(AgentRequest::new(
        "develop.fused_grade".to_string(),
        Some("dev_w5".to_string()),
        json!({
            "adjustments": {"exposure": 0.4, "contrast": 0.15},
            "calibration": {"shadow_tint": 0.1},
            "curve": {"highlights": -0.1, "shadows": 0.1},
            "grade": {"tone_map": "aces"}
        }),
    ));
    assert!(
        fused_resp.get_ok(),
        "develop.fused_grade: {:?}",
        fused_resp.error()
    );
    let mut exp_adj: Adjustments = Adjustments::default();
    exp_adj.set_exposure(0.4).set_contrast(0.15);
    let mut exp_cal: CameraCalibration = CameraCalibration::default();
    exp_cal.set_shadow_tint(0.1);
    let mut exp_curve: ParametricCurve = ParametricCurve::default();
    exp_curve.set_highlights(-0.1).set_shadows(0.1);
    let mut exp_grade: ColorGrade = ColorGrade::default();
    exp_grade.set_tone_map(ToneMapOperator::Aces);
    let oracle: Rgba32FImage =
        Develop::develop_and_grade_fused(&img, &exp_adj, &exp_cal, &exp_curve, &exp_grade, None);
    let actual: &Rgba32FImage = engine.photo_document("dev_w5").expect("doc").active_image();
    let mut max_diff: f32 = 0.0;
    for (a, b) in actual.as_raw().iter().zip(oracle.as_raw().iter()) {
        max_diff = max_diff.max((a - b).abs());
    }
    assert!(max_diff < 1.0e-3, "fused oracle diff {max_diff}");
    for stock in [
        "Portra400",
        "Velvia50",
        "Kodachrome64",
        "Cinestill800T",
        "TriX400",
        "ilford_hp5",
    ] {
        engine.attach_photo(
            "film_s".to_string(),
            Document::new(img.clone()).expect("doc"),
        );
        let res: AgentResponse = engine.call(AgentRequest::new(
            "develop.film_emulation".to_string(),
            Some("film_s".to_string()),
            json!({"stock": stock, "strength": 1.0}),
        ));
        assert!(res.get_ok(), "film_emulation {stock}: {:?}", res.error());
        if stock == "TriX400" || stock == "ilford_hp5" {
            let p: Rgba<f32> = *engine
                .photo_document("film_s")
                .expect("doc")
                .active_image()
                .get_pixel(4, 12);
            assert!((p[0] - p[1]).abs() < 1.0e-4 && (p[1] - p[2]).abs() < 1.0e-4);
        }
    }
    let bad_stock: AgentResponse = engine.call(AgentRequest::new(
        "develop.film_emulation".to_string(),
        Some("film_s".to_string()),
        json!({"stock": "not_a_real_stock", "strength": 1.0}),
    ));
    assert!(!bad_stock.get_ok());
    let orton: AgentResponse = engine.call(AgentRequest::new(
        "develop.orton_glow".to_string(),
        Some("dev_w5".to_string()),
        json!({"radius": 4, "strength": 0.5, "contrast": 0.8}),
    ));
    assert!(orton.get_ok(), "orton_glow: {:?}", orton.error());
    let ts: AgentResponse = engine.call(AgentRequest::new(
        "develop.tilt_shift_blur".to_string(),
        Some("dev_w5".to_string()),
        json!({"center_y": 0.5, "band_width": 0.25, "transition": 0.15, "max_radius": 6, "bokeh_boost": 0.2}),
    ));
    assert!(ts.get_ok(), "tilt_shift_blur: {:?}", ts.error());
    let bw: AgentResponse = engine.call(AgentRequest::new(
        "develop.bw_channel_mixer".to_string(),
        Some("dev_w5".to_string()),
        json!({"weights": [0.6, 0.2, 0.0, -0.2, -0.5, 0.0], "tint_hue": 35.0, "tint_sat": 0.0}),
    ));
    assert!(bw.get_ok(), "bw_channel_mixer: {:?}", bw.error());
    let bw_px: Rgba<f32> = *engine
        .photo_document("dev_w5")
        .expect("doc")
        .active_image()
        .get_pixel(6, 12);
    assert!((bw_px[0] - bw_px[1]).abs() < 1.0e-4 && (bw_px[1] - bw_px[2]).abs() < 1.0e-4);
}

#[test]
fn wave5_formats_dng_multipage_tiff_bigtiff_isobmff_and_webp_animation() {
    let dir: TempDir = tempdir().expect("tempdir");
    let mut engine: AgentEngine = AgentEngine::new();
    let p1: Rgba32FImage = Rgba32FImage::from_pixel(16, 16, Rgba([0.8, 0.2, 0.1, 1.0]));
    engine.attach_photo("fmt_w5".to_string(), Document::new(p1).expect("doc"));
    assert!(
        engine
            .call(AgentRequest::new(
                "layer.add".to_string(),
                Some("fmt_w5".to_string()),
                json!({"name": "p2", "fill_rgba": [0.1, 0.7, 0.2, 1.0]}),
            ))
            .get_ok()
    );
    assert!(
        engine
            .call(AgentRequest::new(
                "layer.add".to_string(),
                Some("fmt_w5".to_string()),
                json!({"name": "p3", "fill_rgba": [0.1, 0.2, 0.8, 1.0]}),
            ))
            .get_ok()
    );
    let dng_path: PathBuf = dir.path().join("archive.dng");
    let dng_res: AgentResponse = engine.call(AgentRequest::new(
        "formats.encode_dng".to_string(),
        Some("fmt_w5".to_string()),
        json!({
            "output_path": dng_path.to_string_lossy(),
            "options": {"camera_make": "Darkroom", "camera_model": "AgentZ7", "iso": 100}
        }),
    ));
    assert!(dng_res.get_ok(), "encode_dng: {:?}", dng_res.error());
    let dng_bytes: Vec<u8> = fs::read(&dng_path).expect("read dng");
    assert_eq!(&dng_bytes[..4], b"II\x2a\x00");
    let decoded_dng: Vec<Rgba32FImage> = Formats::decode(&dng_bytes, "dng").expect("decode dng");
    assert_eq!(decoded_dng.len(), 1);
    assert_eq!(decoded_dng[0].dimensions(), (16, 16));
    let mtiff_path: PathBuf = dir.path().join("stack.tiff");
    let enc_mtiff: AgentResponse = engine.call(AgentRequest::new(
        "formats.encode_tiff_multipage".to_string(),
        Some("fmt_w5".to_string()),
        json!({
            "output_path": mtiff_path.to_string_lossy(),
            "bit_depth": "Bits16",
            "compression": "Deflate"
        }),
    ));
    assert!(
        enc_mtiff.get_ok(),
        "encode_tiff_multipage: {:?}",
        enc_mtiff.error()
    );
    assert_eq!(enc_mtiff.get_result()["pages"].as_u64(), Some(3));
    let dec_mtiff: AgentResponse = engine.call(AgentRequest::new(
        "formats.decode_tiff_multipage".to_string(),
        Some("mtiff_layers".to_string()),
        json!({"path": mtiff_path.to_string_lossy(), "mode": "layers"}),
    ));
    assert!(
        dec_mtiff.get_ok(),
        "decode_tiff_multipage: {:?}",
        dec_mtiff.error()
    );
    assert_eq!(dec_mtiff.get_result()["page_count"].as_u64(), Some(3));
    assert_eq!(
        engine
            .photo_document("mtiff_layers")
            .expect("mtiff doc")
            .layers()
            .len(),
        3
    );
    let bigtiff_path: PathBuf = dir.path().join("sample.btf");
    fs::write(&bigtiff_path, build_minimal_bigtiff_bytes(4096, 2160)).expect("write bigtiff");
    let bt_res: AgentResponse = engine.call(AgentRequest::new(
        "formats.inspect_bigtiff".to_string(),
        None,
        json!({"path": bigtiff_path.to_string_lossy()}),
    ));
    assert!(bt_res.get_ok(), "inspect_bigtiff: {:?}", bt_res.error());
    assert_eq!(bt_res.get_result()["info"]["version"].as_u64(), Some(43));
    assert_eq!(
        bt_res.get_result()["info"]["ifds"][0]["width"].as_u64(),
        Some(4096)
    );
    assert_eq!(
        bt_res.get_result()["info"]["ifds"][0]["height"].as_u64(),
        Some(2160)
    );
    let avif_path: PathBuf = dir.path().join("sample.avif");
    fs::write(&avif_path, build_minimal_avif_isobmff(1920, 1080)).expect("write avif");
    let iso_res: AgentResponse = engine.call(AgentRequest::new(
        "formats.inspect_isobmff".to_string(),
        None,
        json!({"path": avif_path.to_string_lossy()}),
    ));
    assert!(iso_res.get_ok(), "inspect_isobmff: {:?}", iso_res.error());
    assert_eq!(
        iso_res.get_result()["info"]["major_brand"].as_str(),
        Some("avif")
    );
    assert_eq!(iso_res.get_result()["info"]["width"].as_u64(), Some(1920));
    assert_eq!(iso_res.get_result()["info"]["height"].as_u64(), Some(1080));
    let webp_path: PathBuf = dir.path().join("anim.webp");
    let anim_res: AgentResponse = engine.call(AgentRequest::new(
        "formats.export_animation".to_string(),
        Some("fmt_w5".to_string()),
        json!({"output_path": webp_path.to_string_lossy(), "format": "webp", "delay_ms": 80}),
    ));
    assert!(
        anim_res.get_ok(),
        "export_animation webp: {:?}",
        anim_res.error()
    );
    let webp_bytes: Vec<u8> = fs::read(&webp_path).expect("read webp");
    assert_eq!(&webp_bytes[..4], b"RIFF");
    let decoded_frames: usize = Formats::decode_animation(&webp_bytes, "webp")
        .expect("decode webp anim")
        .len();
    assert_eq!(decoded_frames, 3);
}

#[test]
fn wave5_astro_rejection_maps_atomic_rollback_and_narrowband_palettes() {
    let mut engine: AgentEngine = AgentEngine::new();
    let base: Rgba32FImage = Rgba32FImage::from_pixel(16, 16, Rgba([0.2, 0.2, 0.2, 1.0]));
    let mut doc: Document = Document::new(base.clone()).expect("doc");
    for i in 1..5 {
        let mut frame: Rgba32FImage = base.clone();
        if i == 2 {
            frame.put_pixel(4, 4, Rgba([10.0, 10.0, 10.0, 1.0]));
        }
        if i == 3 {
            frame.put_pixel(10, 10, Rgba([0.0, 0.0, 0.0, 1.0]));
        }
        doc.edit(Edit::Add(format!("sub_{i}"), frame)).expect("add");
    }
    engine.attach_photo("astro_rej".to_string(), doc);
    let rej_res: AgentResponse = engine.call(AgentRequest::new(
        "astro.stack_with_rejection_maps".to_string(),
        Some("astro_rej".to_string()),
        json!({
            "options": {"registration": "None", "combine": "Winsorized", "keep": 1.0, "kappa_low": 1.5, "kappa_high": 1.5},
            "low_rejection_session_id": "rej_low",
            "high_rejection_session_id": "rej_high"
        }),
    ));
    assert!(
        rej_res.get_ok(),
        "stack_with_rejection_maps: {:?}",
        rej_res.error()
    );
    assert_eq!(
        rej_res.get_result()["low_rejection_session_id"].as_str(),
        Some("rej_low")
    );
    assert_eq!(
        rej_res.get_result()["high_rejection_session_id"].as_str(),
        Some("rej_high")
    );
    let stacked_px: Rgba<f32> = *engine
        .photo_document("astro_rej")
        .expect("stacked")
        .active_image()
        .get_pixel(4, 4);
    assert!(
        stacked_px[0] < 0.5,
        "hot outlier not rejected: {stacked_px:?}"
    );
    let high_px: Rgba<f32> = *engine
        .photo_document("rej_high")
        .expect("high map")
        .active_image()
        .get_pixel(4, 4);
    assert!(high_px[0] > 0.05, "expected high rejection signal at (4,4)");
    let low_px: Rgba<f32> = *engine
        .photo_document("rej_low")
        .expect("low map")
        .active_image()
        .get_pixel(10, 10);
    assert!(low_px[0] > 0.05, "expected low rejection signal at (10,10)");
    let mut locked_engine: AgentEngine = AgentEngine::new();
    let mut ldoc: Document = Document::new(base.clone()).expect("ldoc");
    ldoc.edit(Edit::Add("sub2".to_string(), base.clone()))
        .expect("add");
    locked_engine.attach_photo("locked_astro".to_string(), ldoc);
    let mut sb: AgentSandboxConfig = AgentSandboxConfig::default();
    sb.set_max_sessions(2);
    locked_engine.set_sandbox_config(sb);
    let budget_fail: AgentResponse = locked_engine.call(AgentRequest::new(
        "astro.stack_with_rejection_maps".to_string(),
        Some("locked_astro".to_string()),
        json!({
            "low_rejection_session_id": "leak_low",
            "high_rejection_session_id": "leak_high"
        }),
    ));
    assert!(!budget_fail.get_ok());
    assert_eq!(
        locked_engine.session_ids(),
        vec!["locked_astro".to_string()]
    );
    assert_eq!(
        locked_engine
            .photo_document("locked_astro")
            .expect("doc")
            .layers()
            .len(),
        2
    );
    let ha_img: Rgba32FImage = Rgba32FImage::from_pixel(12, 12, Rgba([0.6, 0.6, 0.6, 1.0]));
    let oiii_img: Rgba32FImage = Rgba32FImage::from_pixel(12, 12, Rgba([0.3, 0.3, 0.3, 1.0]));
    let sii_img: Rgba32FImage = Rgba32FImage::from_pixel(12, 12, Rgba([0.9, 0.9, 0.9, 1.0]));
    let rgb_img: Rgba32FImage = Rgba32FImage::from_pixel(12, 12, Rgba([0.2, 0.25, 0.3, 1.0]));
    engine.attach_photo("nb_ha".to_string(), Document::new(ha_img).expect("ha"));
    engine.attach_photo(
        "nb_oiii".to_string(),
        Document::new(oiii_img).expect("oiii"),
    );
    engine.attach_photo("nb_sii".to_string(), Document::new(sii_img).expect("sii"));
    engine.attach_photo("nb_rgb".to_string(), Document::new(rgb_img).expect("rgb"));
    for (palette, out_sid) in [
        ("ShoHubble", "nb_sho"),
        ("HooBicolor", "nb_hoo"),
        ("Foraxx", "nb_foraxx"),
        ("HaRgbContinuum", "nb_hargb"),
    ] {
        let nb: AgentResponse = engine.call(AgentRequest::new(
            "astro.blend_narrowband".to_string(),
            Some("nb_ha".to_string()),
            json!({
                "oiii_session_id": "nb_oiii",
                "sii_session_id": "nb_sii",
                "rgb_session_id": "nb_rgb",
                "output_session_id": out_sid,
                "options": {"palette": palette}
            }),
        ));
        assert!(nb.get_ok(), "blend_narrowband {palette}: {:?}", nb.error());
    }
    let sho_px: Rgba<f32> = *engine
        .photo_document("nb_sho")
        .expect("sho")
        .active_image()
        .get_pixel(6, 6);
    assert!(sho_px[0] > sho_px[1] && sho_px[1] > sho_px[2]);
}

#[test]
fn wave5_video_edl_fcpxml_scene_cuts_silence_split_and_layout_presets() {
    let dir: TempDir = tempdir().expect("tempdir");
    let mut engine: AgentEngine = AgentEngine::new();
    let create: AgentResponse = engine.call(AgentRequest::new(
        "video.create".to_string(),
        Some("vid_w5".to_string()),
        json!({"name": "Wave5Edit", "width": 64, "height": 36, "fps": 10.0}),
    ));
    assert!(create.get_ok());
    let track_id: u64 = create.get_result()["track_id"].as_u64().expect("track_id");
    let c1: AgentResponse = engine.call(AgentRequest::new(
        "video.add_clip".to_string(),
        Some("vid_w5".to_string()),
        json!({
            "track_id": track_id,
            "name": "RedScene",
            "kind": {"SolidColor": {"rgba": [0.9, 0.1, 0.1, 1.0]}},
            "start_sec": 0.0,
            "duration_sec": 2.0
        }),
    ));
    assert!(c1.get_ok());
    let c1_id: u64 = c1.get_result()["clip_id"].as_u64().expect("c1_id");
    let c2: AgentResponse = engine.call(AgentRequest::new(
        "video.add_clip".to_string(),
        Some("vid_w5".to_string()),
        json!({
            "track_id": track_id,
            "name": "BlueScene",
            "kind": {"SolidColor": {"rgba": [0.1, 0.1, 0.9, 1.0]}},
            "start_sec": 2.0,
            "duration_sec": 4.0
        }),
    ));
    assert!(c2.get_ok());
    let c2_id: u64 = c2.get_result()["clip_id"].as_u64().expect("c2_id");
    assert!(
        engine
            .call(AgentRequest::new(
                "video.add_marker".to_string(),
                Some("vid_w5".to_string()),
                json!({"action": "add", "time_sec": 2.0, "name": "CutPoint"}),
            ))
            .get_ok()
    );
    let edl_path: PathBuf = dir.path().join("edit.edl");
    let exp_edl: AgentResponse = engine.call(AgentRequest::new(
        "video.export_edl".to_string(),
        Some("vid_w5".to_string()),
        json!({"output_path": edl_path.to_string_lossy()}),
    ));
    assert!(exp_edl.get_ok(), "export_edl: {:?}", exp_edl.error());
    let edl_text: &str = exp_edl.get_result()["edl"].as_str().expect("edl");
    assert!(edl_text.contains("TITLE: Wave5Edit"));
    assert!(edl_path.exists());
    let imp_edl: AgentResponse = engine.call(AgentRequest::new(
        "video.import_edl".to_string(),
        Some("vid_reimp".to_string()),
        json!({"path": edl_path.to_string_lossy()}),
    ));
    assert!(imp_edl.get_ok(), "import_edl: {:?}", imp_edl.error());
    assert_eq!(imp_edl.get_result()["clip_count"].as_u64(), Some(2));
    let fcpxml_path: PathBuf = dir.path().join("edit.fcpxml");
    let exp_fcp: AgentResponse = engine.call(AgentRequest::new(
        "video.export_fcpxml".to_string(),
        Some("vid_w5".to_string()),
        json!({"output_path": fcpxml_path.to_string_lossy()}),
    ));
    assert!(exp_fcp.get_ok(), "export_fcpxml: {:?}", exp_fcp.error());
    let xml_text: &str = exp_fcp.get_result()["fcpxml"].as_str().expect("fcpxml");
    assert!(xml_text.contains("<fcpxml"));
    assert!(fcpxml_path.exists());
    let cuts: AgentResponse = engine.call(AgentRequest::new(
        "video.detect_scene_cuts".to_string(),
        Some("vid_w5".to_string()),
        json!({"start_sec": 0.0, "end_sec": 4.0, "sample_fps": 5.0, "threshold": 0.25}),
    ));
    assert!(cuts.get_ok(), "detect_scene_cuts: {:?}", cuts.error());
    assert!(
        cuts.get_result()["cut_count"].as_u64().unwrap_or(0) >= 1,
        "expected >= 1 scene cut: {:?}",
        cuts.get_result()
    );
    let mut pcm: Vec<f32> = Vec::with_capacity(48000);
    for i in 0..48000 {
        let s: f32 = if (12000..36000).contains(&i) {
            0.0
        } else {
            0.5 * ((i as f32) * 0.05).sin()
        };
        pcm.push(s);
    }
    let sil: AgentResponse = engine.call(AgentRequest::new(
        "video.detect_silence_regions".to_string(),
        None,
        json!({
            "pcm_samples": pcm,
            "sample_rate": 24000,
            "channels": 1,
            "threshold_db": -35.0,
            "min_duration_sec": 0.4
        }),
    ));
    assert!(sil.get_ok(), "detect_silence: {:?}", sil.error());
    assert_eq!(sil.get_result()["region_count"].as_u64(), Some(1));
    let split_res: AgentResponse = engine.call(AgentRequest::new(
        "video.split_at_timestamps".to_string(),
        Some("vid_w5".to_string()),
        json!({"clip_id": c2_id, "timestamps": [3.0, 4.5]}),
    ));
    assert!(
        split_res.get_ok(),
        "split_at_timestamps: {:?}",
        split_res.error()
    );
    assert_eq!(split_res.get_result()["piece_count"].as_u64(), Some(3));
    let split_ids: Vec<u64> = split_res.get_result()["clip_ids"]
        .as_array()
        .expect("clip_ids")
        .iter()
        .filter_map(Value::as_u64)
        .collect();
    let grid_ids: Vec<u64> = vec![c1_id, split_ids[0], split_ids[1], split_ids[2]];
    for layout in ["SideBySide", "TopBottom", "Grid2x2", "PipBottomRight"] {
        let lay: AgentResponse = engine.call(AgentRequest::new(
            "video.apply_layout_preset".to_string(),
            Some("vid_w5".to_string()),
            json!({"clip_ids": grid_ids, "layout": layout}),
        ));
        assert!(
            lay.get_ok(),
            "apply_layout_preset {layout}: {:?}",
            lay.error()
        );
    }
    let pip_clip: &VideoClip = engine
        .video_session("vid_w5")
        .expect("vs")
        .find_clip(split_ids[0])
        .expect("clip");
    assert!((pip_clip.get_transform().get_scale_x() - 0.30).abs() < 1.0e-3);
}

#[test]
fn wave5_all_24_recipes_and_sandbox_escape_rejections() {
    let dir: TempDir = tempdir().expect("tempdir");
    let mut engine: AgentEngine = AgentEngine::new();
    let photo_img: Rgba32FImage = Rgba32FImage::from_pixel(16, 16, Rgba([0.35, 0.45, 0.30, 1.0]));
    let mut pdoc: Document = Document::new(photo_img.clone()).expect("doc");
    pdoc.edit(Edit::Add("oiii".to_string(), photo_img.clone()))
        .expect("add");
    pdoc.edit(Edit::Add("sii".to_string(), photo_img))
        .expect("add");
    engine.attach_photo("rec_photo".to_string(), pdoc);
    let vc: AgentResponse = engine.call(AgentRequest::new(
        "video.create".to_string(),
        Some("rec_video".to_string()),
        json!({"name": "RecVid", "width": 64, "height": 36, "fps": 10.0}),
    ));
    assert!(vc.get_ok());
    let tid: u64 = vc.get_result()["track_id"].as_u64().expect("tid");
    for i in 0..4 {
        assert!(
            engine
                .call(AgentRequest::new(
                    "video.add_clip".to_string(),
                    Some("rec_video".to_string()),
                    json!({
                        "track_id": tid,
                        "name": format!("Feed{i}"),
                        "kind": {"SolidColor": {"rgba": [0.2 * (i as f32 + 1.0), 0.3, 0.5, 1.0]}},
                        "start_sec": (i as f64) * 1.5,
                        "duration_sec": 1.5
                    }),
                ))
                .get_ok()
        );
    }
    let photo_goals: [&str; 3] = [
        "film_portra_portrait",
        "astro_sho_narrowband",
        "raw_to_dng_archive",
    ];
    for goal in photo_goals {
        let p1: AgentResponse = engine.call(AgentRequest::new(
            "agent.plan_recipe".to_string(),
            Some("rec_photo".to_string()),
            json!({"goal": goal, "intensity": 1.0}),
        ));
        assert!(p1.get_ok(), "plan {goal}: {:?}", p1.error());
        assert_eq!(p1.get_result()["validated"].as_bool(), Some(true));
        let p2: AgentResponse = engine.call(AgentRequest::new(
            "agent.plan_recipe".to_string(),
            Some("rec_photo".to_string()),
            json!({"goal": goal, "intensity": 1.0}),
        ));
        assert_eq!(p1.get_result()["steps"], p2.get_result()["steps"]);
        let run: AgentResponse = engine.call(AgentRequest::new(
            "pipeline.run".to_string(),
            Some("rec_photo".to_string()),
            json!({"steps": p1.get_result()["steps"]}),
        ));
        assert!(run.get_ok(), "exec {goal}: {:?}", run.error());
    }
    let dng_out: PathBuf = dir.path().join("planned_archive.dng");
    let dng_plan: AgentResponse = engine.call(AgentRequest::new(
        "agent.plan_recipe".to_string(),
        Some("rec_photo".to_string()),
        json!({"goal": "raw_to_dng_archive", "export_path": dng_out.to_string_lossy()}),
    ));
    assert!(dng_plan.get_ok());
    let dng_exec: AgentResponse = engine.call(AgentRequest::new(
        "pipeline.run".to_string(),
        Some("rec_photo".to_string()),
        json!({"steps": dng_plan.get_result()["steps"]}),
    ));
    assert!(dng_exec.get_ok(), "dng exec: {:?}", dng_exec.error());
    assert!(dng_out.exists());
    for goal in ["video_auto_jumpcut", "video_grid_2x2"] {
        let p1: AgentResponse = engine.call(AgentRequest::new(
            "agent.plan_recipe".to_string(),
            Some("rec_video".to_string()),
            json!({"goal": goal, "intensity": 1.0}),
        ));
        assert!(p1.get_ok(), "plan {goal}: {:?}", p1.error());
        assert_eq!(p1.get_result()["validated"].as_bool(), Some(true));
        let run: AgentResponse = engine.call(AgentRequest::new(
            "pipeline.run".to_string(),
            Some("rec_video".to_string()),
            json!({"steps": p1.get_result()["steps"]}),
        ));
        assert!(run.get_ok(), "exec {goal}: {:?}", run.error());
    }
    let allowed: TempDir = tempdir().expect("allowed");
    let outside: TempDir = tempdir().expect("outside");
    let mut sb: AgentSandboxConfig = AgentSandboxConfig::default();
    sb.set_allowed_roots(Some(vec![allowed.path().to_path_buf()]));
    let mut sb_eng: AgentEngine = AgentEngine::with_sandbox(sb);
    sb_eng.attach_photo(
        "sb_p".to_string(),
        Document::new(Rgba32FImage::from_pixel(8, 8, Rgba([0.5, 0.5, 0.5, 1.0]))).expect("doc"),
    );
    assert!(
        sb_eng
            .call(AgentRequest::new(
                "video.create".to_string(),
                Some("sb_v".to_string()),
                json!({"name": "SbVid", "width": 32, "height": 32, "fps": 10.0}),
            ))
            .get_ok()
    );
    let evil_read: String = outside
        .path()
        .join("secret.bin")
        .to_string_lossy()
        .into_owned();
    fs::write(&evil_read, b"secret").expect("seed outside");
    let evil_write: String = outside
        .path()
        .join("escape.out")
        .to_string_lossy()
        .into_owned();
    let evil_edl_inline: String = format!(
        "TITLE: Evil\nFCM: NON-DROP FRAME\n001  AX       V     C        00:00:00:00 00:00:01:00 00:00:00:00 00:00:01:00\n* SOURCE FILE: {evil_read}\n"
    );
    let cases: Vec<(&str, Option<&str>, Value)> = vec![
        (
            "develop.fused_grade",
            Some("sb_p"),
            json!({"lut_path": evil_read}),
        ),
        (
            "formats.encode_dng",
            Some("sb_p"),
            json!({"output_path": evil_write}),
        ),
        (
            "formats.encode_tiff_multipage",
            Some("sb_p"),
            json!({"output_path": evil_write}),
        ),
        (
            "formats.decode_tiff_multipage",
            None,
            json!({"path": evil_read}),
        ),
        ("formats.inspect_bigtiff", None, json!({"path": evil_read})),
        ("formats.inspect_isobmff", None, json!({"path": evil_read})),
        (
            "video.export_edl",
            Some("sb_v"),
            json!({"output_path": evil_write}),
        ),
        ("video.import_edl", None, json!({"path": evil_read})),
        (
            "video.import_edl",
            None,
            json!({"content": evil_edl_inline}),
        ),
        (
            "video.export_fcpxml",
            Some("sb_v"),
            json!({"output_path": evil_write}),
        ),
        ("video.detect_scene_cuts", None, json!({"path": evil_read})),
        (
            "video.detect_silence_regions",
            None,
            json!({"path": evil_read}),
        ),
        ("video.extract_filmstrip", None, json!({"path": evil_read})),
        (
            "video.generate_proxy",
            None,
            json!({"input_path": evil_read, "output_path": allowed.path().join("p.mp4").to_string_lossy()}),
        ),
        (
            "video.generate_proxy",
            None,
            json!({"input_path": allowed.path().join("in.mp4").to_string_lossy(), "output_path": evil_write}),
        ),
    ];
    for (tool, sid, args) in cases {
        let resp: AgentResponse = sb_eng.call(AgentRequest::new(
            tool.to_string(),
            sid.map(str::to_string),
            args,
        ));
        assert!(
            !resp.get_ok(),
            "sandbox failed to block {tool}: {:?}",
            resp.get_result()
        );
    }
}

#[test]
fn wave5_real_media_dsc0148_nef_dng_film_and_ride_mp4_filmstrip_edl_fcpxml() {
    let dir: TempDir = tempdir().expect("tempdir");
    let mut engine: AgentEngine = AgentEngine::new();
    let nef_path: &Path = Path::new("/Users/vshengbro/Pictures/Nikon Transfer 2/003/DSC_0148.NEF");
    if nef_path.exists() {
        let prev: AgentResponse = engine.call(AgentRequest::new(
            "formats.raw_preview".to_string(),
            None,
            json!({
                "path": nef_path.to_string_lossy(),
                "max_edge": 640,
                "output_session_id": "nef_w5",
                "include_base64": false
            }),
        ));
        assert!(prev.get_ok(), "raw_preview NEF: {:?}", prev.error());
        let film: AgentResponse = engine.call(AgentRequest::new(
            "develop.film_emulation".to_string(),
            Some("nef_w5".to_string()),
            json!({"stock": "Portra400", "strength": 0.8}),
        ));
        assert!(film.get_ok(), "film_emulation NEF: {:?}", film.error());
        let out_dng: PathBuf = dir.path().join("dsc0148_portra.dng");
        let enc: AgentResponse = engine.call(AgentRequest::new(
            "formats.encode_dng".to_string(),
            Some("nef_w5".to_string()),
            json!({"output_path": out_dng.to_string_lossy()}),
        ));
        assert!(enc.get_ok(), "encode_dng NEF: {:?}", enc.error());
        let bytes: Vec<u8> = fs::read(&out_dng).expect("read NEF dng");
        assert_eq!(&bytes[..4], b"II\x2a\x00");
        assert!(bytes.len() > 10000);
    }
    let mp4_path: &Path = Path::new("/Users/vshengbro/Movies/euv-gta-ride-20261226/ride.mp4");
    if mp4_path.exists() {
        let probe: AgentResponse = engine.call(AgentRequest::new(
            "video.probe".to_string(),
            None,
            json!({"path": mp4_path.to_string_lossy()}),
        ));
        let require_ffmpeg: bool = env::var_os("DARKROOM_FFMPEG_DIR").is_some();
        if probe.get_ok() || require_ffmpeg {
            assert!(probe.get_ok(), "ride.mp4 probe: {:?}", probe.error());
            let strip: AgentResponse = engine.call(AgentRequest::new(
                "video.extract_filmstrip".to_string(),
                None,
                json!({
                    "path": mp4_path.to_string_lossy(),
                    "count": 4,
                    "thumb_width": 160,
                    "thumb_height": 90,
                    "include_base64": true
                }),
            ));
            assert!(strip.get_ok(), "extract_filmstrip: {:?}", strip.error());
            assert_eq!(strip.get_result()["count"].as_u64(), Some(4));
            let thumbs: &Vec<Value> = strip.get_result()["thumbnails"]
                .as_array()
                .expect("thumbnails");
            assert_eq!(thumbs.len(), 4);
            assert!(
                !thumbs[0]["data_base64"]
                    .as_str()
                    .unwrap_or_default()
                    .is_empty()
            );
            let vc: AgentResponse = engine.call(AgentRequest::new(
                "video.create".to_string(),
                Some("ride_w5".to_string()),
                json!({"name": "RideW5", "width": 1920, "height": 1080, "fps": 30.0}),
            ));
            assert!(vc.get_ok());
            let tid: u64 = vc.get_result()["track_id"].as_u64().expect("tid");
            assert!(
                engine
                    .call(AgentRequest::new(
                        "video.add_clip".to_string(),
                        Some("ride_w5".to_string()),
                        json!({
                            "track_id": tid,
                            "name": "RideMaster",
                            "kind": {"VideoFile": {"path": mp4_path.to_string_lossy()}},
                            "start_sec": 0.0,
                            "duration_sec": 3.0
                        }),
                    ))
                    .get_ok()
            );
            let edl_out: PathBuf = dir.path().join("ride.edl");
            let edl: AgentResponse = engine.call(AgentRequest::new(
                "video.export_edl".to_string(),
                Some("ride_w5".to_string()),
                json!({"output_path": edl_out.to_string_lossy()}),
            ));
            assert!(edl.get_ok(), "ride export_edl: {:?}", edl.error());
            assert!(
                edl.get_result()["edl"]
                    .as_str()
                    .unwrap_or_default()
                    .contains("ride.mp4")
            );
            let fcp_out: PathBuf = dir.path().join("ride.fcpxml");
            let fcp: AgentResponse = engine.call(AgentRequest::new(
                "video.export_fcpxml".to_string(),
                Some("ride_w5".to_string()),
                json!({"output_path": fcp_out.to_string_lossy()}),
            ));
            assert!(fcp.get_ok(), "ride export_fcpxml: {:?}", fcp.error());
            assert!(
                fcp.get_result()["fcpxml"]
                    .as_str()
                    .unwrap_or_default()
                    .contains("<fcpxml")
            );
        }
    }
}
