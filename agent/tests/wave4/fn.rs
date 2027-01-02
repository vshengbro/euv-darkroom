use super::*;

fn make_star_field_doc(width: u32, height: u32, shift_x: f32, shift_y: f32) -> Rgba32FImage {
    let mut img: Rgba32FImage =
        Rgba32FImage::from_pixel(width, height, Rgba([0.02, 0.04, 0.02, 1.0]));
    let stars: [(f32, f32, f32); 12] = [
        (10.0, 10.0, 0.9),
        (24.0, 12.0, 0.85),
        (48.0, 14.0, 0.95),
        (14.0, 28.0, 0.8),
        (32.0, 32.0, 1.0),
        (52.0, 30.0, 0.88),
        (12.0, 50.0, 0.82),
        (30.0, 52.0, 0.92),
        (50.0, 50.0, 0.86),
        (20.0, 40.0, 0.78),
        (42.0, 22.0, 0.84),
        (38.0, 44.0, 0.9),
    ];
    for (sx, sy, amp) in stars {
        let cx: f32 = sx + shift_x;
        let cy: f32 = sy + shift_y;
        for y in 0..height {
            for x in 0..width {
                let dx: f32 = (x as f32) - cx;
                let dy: f32 = (y as f32) - cy;
                let d2: f32 = dx * dx + dy * dy;
                if d2 < 16.0 {
                    let g: f32 = amp * (-d2 / 2.2).exp();
                    let px: &mut Rgba<f32> = img.get_pixel_mut(x, y);
                    px[0] = (px[0] + g * 0.95).min(1.5);
                    px[1] = (px[1] + g).min(1.5);
                    px[2] = (px[2] + g * 0.9).min(1.5);
                }
            }
        }
    }
    img
}

fn check_no_opaque_object_schema(node: &Value, path: &str) {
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
            check_no_opaque_object_schema(v, &child);
        }
    } else if let Some(arr) = node.as_array() {
        for (i, v) in arr.iter().enumerate() {
            let child: String = format!("{path}[{i}]");
            check_no_opaque_object_schema(v, &child);
        }
    }
}

#[test]
fn wave4_catalog_204_tools_openapi_annotations_and_completions() {
    let defs: Vec<ToolDefinition> = ToolCatalog::all();
    assert!(
        defs.len() >= 180,
        "expected >= 180 tools, got {}",
        defs.len()
    );
    assert_eq!(defs.len(), 276);
    let mut names: BTreeSet<String> = BTreeSet::new();
    for def in &defs {
        assert!(
            names.insert(def.get_name().clone()),
            "duplicate tool {}",
            def.get_name()
        );
        check_no_opaque_object_schema(def.get_input_schema(), def.get_name());
        let ann: ToolAnnotations = ToolCatalog::annotations_for(def.get_name());
        assert_eq!(def.get_annotations(), ann);
        if ann.get_read_only_hint() {
            assert!(!ann.get_destructive_hint());
            assert!(ann.get_idempotent_hint());
        }
    }
    let required_w4: [&str; 64] = [
        "layer.create_group",
        "layer.ungroup",
        "layer.set_group_props",
        "layer.set_blend_if",
        "mask.set_properties",
        "vector.add_shape",
        "vector.set_mask",
        "vector.stroke_path",
        "vector.path_to_selection",
        "text.add_layer",
        "text.update_layer",
        "text.rasterize_layer",
        "smart.convert_layer",
        "smart.add_filter",
        "smart.update_filter",
        "smart.remove_filter",
        "smart.rasterize_layer",
        "paint.brush_preset_stroke",
        "paint.flood_fill",
        "paint.mixer_brush",
        "paint.pattern_stamp",
        "retouch.content_aware_fill",
        "select.quick",
        "select.subject",
        "select.edge_decontaminate",
        "transform.mesh_warp",
        "transform.puppet_warp",
        "layout.set_guides",
        "layout.add_artboard",
        "layout.add_slice",
        "develop.local_adjustments",
        "develop.camera_calibration",
        "develop.tone_curve",
        "develop.auto_wb",
        "develop.auto_tone",
        "develop.exposure_fusion",
        "develop.stitch_panorama",
        "develop.diagnostic_overlay",
        "develop.apply_lut_file",
        "develop.post_crop_vignette",
        "formats.raw_preview",
        "formats.inspect_icc",
        "formats.inspect_xmp",
        "formats.export_pdf",
        "formats.export_svg",
        "formats.export_animation",
        "formats.encode_exr",
        "astro.starless",
        "astro.recompose_stars",
        "astro.scnr",
        "astro.stretch_ghs",
        "astro.stretch_arcsinh",
        "astro.stretch_mtf",
        "astro.auto_stf",
        "astro.pcc_color_calibrate",
        "astro.cosmetic_correct",
        "astro.local_normalize",
        "astro.mosaic_stitch",
        "astro.deconvolve_psf",
        "astro.drizzle_bayer",
        "astro.lucky_telemetry",
        "astro.comet_stack",
        "astro.planetary_derotate",
        "astro.star_tilt_diagnostics",
    ];
    for t in required_w4 {
        assert!(names.contains(t), "missing Wave 4 tool: {t}");
    }
    let required_video_w4: [&str; 18] = [
        "astro.adaptive_ap_stack",
        "video.set_keyframe",
        "video.set_speed_ramp",
        "video.audio_dsp",
        "video.measure_loudness_lufs",
        "video.audio_waveform",
        "video.import_subtitles",
        "video.export_subtitles",
        "video.add_effect",
        "video.set_transition",
        "video.create_compound_clip",
        "video.add_marker",
        "video.set_proxy",
        "video.multicam_switch",
        "video.slip_trim",
        "video.slide_trim",
        "video.roll_trim",
        "video.ripple_insert",
    ];
    for t in required_video_w4 {
        assert!(names.contains(t), "missing Wave 4 tool: {t}");
    }
    let mut engine: AgentEngine = AgentEngine::new();
    let oa_resp: AgentResponse = engine.call(AgentRequest::new(
        "catalog.export_openapi".to_string(),
        None,
        json!({ "include_mcp_annotations": true }),
    ));
    assert!(oa_resp.get_ok(), "{:?}", oa_resp.error());
    assert_eq!(oa_resp.get_result()["openapi"].as_str(), Some("3.1.0"));
    let paths: &Map<String, Value> = oa_resp.get_result()["paths"].as_object().unwrap();
    assert_eq!(paths.len(), defs.len());
    let mut op_ids: BTreeSet<String> = BTreeSet::new();
    for (p, item) in paths {
        let post: &Map<String, Value> = item["post"].as_object().unwrap();
        let oid: String = post["operationId"].as_str().unwrap().to_string();
        assert!(op_ids.insert(oid), "duplicate operationId on {p}");
        assert!(
            post.get("x-mcp-annotations").is_some(),
            "missing ann on {p}"
        );
    }
    let comp_req: String = json!({
        "jsonrpc": "2.0",
        "id": 101,
        "method": "completion/complete",
        "params": {
            "ref": { "type": "ref/tool", "name": "develop.diagnostic_overlay" },
            "argument": { "name": "mode", "value": "" }
        }
    })
    .to_string();
    let comp_res: Value =
        from_str(&McpServer::handle_line(&mut engine, &comp_req).unwrap()).unwrap();
    let values: Vec<&str> = comp_res["result"]["completion"]["values"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(Value::as_str)
        .collect();
    assert!(values.contains(&"false_color_ire"));
    assert!(values.contains(&"zebra"));
    assert!(values.contains(&"focus_peaking"));
    assert!(values.contains(&"gamut_warning"));
    assert!(values.contains(&"soft_proof"));
}

#[test]
fn wave4_document_photoshop_engine_all_30_tools() {
    let mut engine: AgentEngine = AgentEngine::new();
    let mut base_img: Rgba32FImage = Rgba32FImage::from_pixel(32, 32, Rgba([0.2, 0.3, 0.4, 1.0]));
    for y in 8..24 {
        for x in 8..24 {
            base_img.put_pixel(x, y, Rgba([0.9, 0.15, 0.1, 1.0]));
        }
    }
    let doc: Document = Document::new(base_img).unwrap();
    let sid: String = "doc-w4".to_string();
    engine.attach_photo(sid.clone(), doc);
    let r_add: AgentResponse = engine.call(AgentRequest::new(
        "layer.add".to_string(),
        Some(sid.clone()),
        json!({ "name": "Upper", "fill_rgba": [0.1, 0.8, 0.2, 1.0] }),
    ));
    assert!(r_add.get_ok(), "{:?}", r_add.error());
    let r_grp: AgentResponse = engine.call(AgentRequest::new(
        "layer.create_group".to_string(),
        Some(sid.clone()),
        json!({ "name": "FolderA", "layer_indices": [1] }),
    ));
    assert!(r_grp.get_ok(), "{:?}", r_grp.error());
    let gid: u64 = r_grp.get_result()["group_id"].as_u64().unwrap();
    let r_gprops: AgentResponse = engine.call(AgentRequest::new(
        "layer.set_group_props".to_string(),
        Some(sid.clone()),
        json!({
            "group_id": gid,
            "name": "RenamedFolder",
            "opacity": 0.8,
            "blend": "normal",
            "toggle_expanded": true,
            "mask_action": "reveal_all"
        }),
    ));
    assert!(r_gprops.get_ok(), "{:?}", r_gprops.error());
    let r_ungrp: AgentResponse = engine.call(AgentRequest::new(
        "layer.ungroup".to_string(),
        Some(sid.clone()),
        json!({ "group_id": gid }),
    ));
    assert!(r_ungrp.get_ok(), "{:?}", r_ungrp.error());
    let r_bif: AgentResponse = engine.call(AgentRequest::new(
        "layer.set_blend_if".to_string(),
        Some(sid.clone()),
        json!({
            "config": {
                "gray": { "this_layer": [0.1, 0.2, 0.8, 0.9], "underlying_layer": [0.0, 0.0, 1.0, 1.0] }
            }
        }),
    ));
    assert!(r_bif.get_ok(), "{:?}", r_bif.error());
    let r_style: AgentResponse = engine.call(AgentRequest::new(
        "layer.set_style".to_string(),
        Some(sid.clone()),
        json!({
            "style": {
                "global_light": { "angle_deg": 120.0, "altitude_deg": 35.0 },
                "inner_shadow": {
                    "offset_x": 2, "offset_y": 2, "blur_radius": 3, "choke": 0.2,
                    "color": [0.0, 0.0, 0.0, 0.5], "blend": "multiply", "use_global_light": true, "distance": 3.0
                },
                "color_overlay": { "color": [0.2, 0.4, 0.8, 0.25], "blend": "normal" },
                "stroke": { "width": 2, "color": [1.0, 1.0, 1.0, 1.0], "position": "inside" }
            }
        }),
    ));
    assert!(r_style.get_ok(), "{:?}", r_style.error());
    let r_adj: AgentResponse = engine.call(AgentRequest::new(
        "layer.add_adjustment".to_string(),
        Some(sid.clone()),
        json!({
            "name": "PhotoFilterAdj",
            "add_new": true,
            "adjustment": { "kind": "photo_filter", "color": [1.0, 0.7, 0.4], "density": 0.35, "preserve_luminosity": true }
        }),
    ));
    assert!(r_adj.get_ok(), "{:?}", r_adj.error());
    let r_fill_adj: AgentResponse = engine.call(AgentRequest::new(
        "layer.add_adjustment".to_string(),
        Some(sid.clone()),
        json!({
            "name": "SolidFill",
            "add_new": true,
            "adjustment": { "kind": "solid_color_fill", "color": [0.2, 0.3, 0.5, 0.4] }
        }),
    ));
    assert!(r_fill_adj.get_ok(), "{:?}", r_fill_adj.error());
    let r_mk: AgentResponse = engine.call(AgentRequest::new(
        "layer.mask_action".to_string(),
        Some(sid.clone()),
        json!({ "action": "add" }),
    ));
    assert!(r_mk.get_ok(), "{:?}", r_mk.error());
    let r_mprops: AgentResponse = engine.call(AgentRequest::new(
        "mask.set_properties".to_string(),
        Some(sid.clone()),
        json!({ "density": 0.75, "feather": 2.5, "linked": false }),
    ));
    assert!(r_mprops.get_ok(), "{:?}", r_mprops.error());
    let r_shape: AgentResponse = engine.call(AgentRequest::new(
        "vector.add_shape".to_string(),
        Some(sid.clone()),
        json!({
            "name": "RectShape",
            "primitive": { "kind": "rect", "x": 4.0, "y": 4.0, "width": 16.0, "height": 12.0 },
            "fill_color": [0.9, 0.8, 0.1, 1.0],
            "stroke_color": [0.1, 0.1, 0.1, 1.0],
            "stroke_width": 1.5
        }),
    ));
    assert!(r_shape.get_ok(), "{:?}", r_shape.error());
    let r_vmask: AgentResponse = engine.call(AgentRequest::new(
        "vector.set_mask".to_string(),
        Some(sid.clone()),
        json!({
            "primitive": { "kind": "ellipse", "cx": 16.0, "cy": 16.0, "rx": 10.0, "ry": 8.0 },
            "feather": 1.0,
            "density": 0.9
        }),
    ));
    assert!(r_vmask.get_ok(), "{:?}", r_vmask.error());
    let r_vstroke: AgentResponse = engine.call(AgentRequest::new(
        "vector.stroke_path".to_string(),
        Some(sid.clone()),
        json!({
            "primitive": { "kind": "polygon", "vertices": [[2.0, 2.0], [20.0, 4.0], [18.0, 20.0]], "closed": true },
            "width": 2.0,
            "color": [1.0, 0.2, 0.2, 1.0]
        }),
    ));
    assert!(r_vstroke.get_ok(), "{:?}", r_vstroke.error());
    let r_vsel: AgentResponse = engine.call(AgentRequest::new(
        "vector.path_to_selection".to_string(),
        Some(sid.clone()),
        json!({
            "primitive": { "kind": "rect", "x": 6.0, "y": 6.0, "width": 12.0, "height": 12.0 },
            "op": "replace"
        }),
    ));
    assert!(r_vsel.get_ok(), "{:?}", r_vsel.error());
    let r_txt: AgentResponse = engine.call(AgentRequest::new(
        "text.add_layer".to_string(),
        Some(sid.clone()),
        json!({
            "name": "Headline",
            "text": { "text": "PRO", "origin": [2.0, 4.0], "font_size": 12.0, "fill_color": [1.0, 1.0, 1.0, 1.0] }
        }),
    ));
    assert!(r_txt.get_ok(), "{:?}", r_txt.error());
    let r_txt_upd: AgentResponse = engine.call(AgentRequest::new(
        "text.update_layer".to_string(),
        Some(sid.clone()),
        json!({
            "text": { "text": "OK", "origin": [3.0, 5.0], "font_size": 14.0, "align": "center", "fill_color": [1.0, 0.9, 0.2, 1.0] }
        }),
    ));
    assert!(r_txt_upd.get_ok(), "{:?}", r_txt_upd.error());
    let r_txt_rast: AgentResponse = engine.call(AgentRequest::new(
        "text.rasterize_layer".to_string(),
        Some(sid.clone()),
        json!({}),
    ));
    assert!(r_txt_rast.get_ok(), "{:?}", r_txt_rast.error());
    let r_so: AgentResponse = engine.call(AgentRequest::new(
        "smart.convert_layer".to_string(),
        Some(sid.clone()),
        json!({}),
    ));
    assert!(r_so.get_ok(), "{:?}", r_so.error());
    let r_sf_add: AgentResponse = engine.call(AgentRequest::new(
        "smart.add_filter".to_string(),
        Some(sid.clone()),
        json!({
            "filter": { "kind": { "gaussian_blur": { "radius": 2.0 } }, "blend": "normal", "opacity": 0.9, "enabled": true }
        }),
    ));
    assert!(r_sf_add.get_ok(), "{:?}", r_sf_add.error());
    let r_sf_upd: AgentResponse = engine.call(AgentRequest::new(
        "smart.update_filter".to_string(),
        Some(sid.clone()),
        json!({
            "index": 0,
            "filter": { "kind": { "high_pass": { "radius": 3.0 } }, "blend": "overlay", "opacity": 0.7, "enabled": true }
        }),
    ));
    assert!(r_sf_upd.get_ok(), "{:?}", r_sf_upd.error());
    let r_sf_rm: AgentResponse = engine.call(AgentRequest::new(
        "smart.remove_filter".to_string(),
        Some(sid.clone()),
        json!({ "index": 0 }),
    ));
    assert!(r_sf_rm.get_ok(), "{:?}", r_sf_rm.error());
    let r_so_rast: AgentResponse = engine.call(AgentRequest::new(
        "smart.rasterize_layer".to_string(),
        Some(sid.clone()),
        json!({}),
    ));
    assert!(r_so_rast.get_ok(), "{:?}", r_so_rast.error());
    let r_sel0: AgentResponse = engine.call(AgentRequest::new(
        "layer.select".to_string(),
        Some(sid.clone()),
        json!({ "index": 0 }),
    ));
    assert!(r_sel0.get_ok(), "{:?}", r_sel0.error());
    let r_desel: AgentResponse = engine.call(AgentRequest::new(
        "selection.refine".to_string(),
        Some(sid.clone()),
        json!({ "action": "clear" }),
    ));
    assert!(r_desel.get_ok(), "{:?}", r_desel.error());
    let r_bp: AgentResponse = engine.call(AgentRequest::new(
        "paint.brush_preset_stroke".to_string(),
        Some(sid.clone()),
        json!({
            "points": [[2.0, 2.0], [10.0, 10.0]],
            "color": [0.9, 0.2, 0.1, 1.0],
            "tool": "brush",
            "preset": { "radius": 2.5, "hardness": 0.8, "opacity": 0.9, "flow": 0.8 }
        }),
    ));
    assert!(r_bp.get_ok(), "{:?}", r_bp.error());
    let r_ff: AgentResponse = engine.call(AgentRequest::new(
        "paint.flood_fill".to_string(),
        Some(sid.clone()),
        json!({ "x": 1, "y": 1, "color": [0.1, 0.2, 0.8, 1.0], "tolerance": 0.15, "contiguous": true, "opacity": 1.0, "blend": "normal" }),
    ));
    assert!(r_ff.get_ok(), "{:?}", r_ff.error());
    let r_mix: AgentResponse = engine.call(AgentRequest::new(
        "paint.mixer_brush".to_string(),
        Some(sid.clone()),
        json!({
            "points": [[8.0, 8.0], [16.0, 16.0]],
            "config": { "wetness": 0.6, "load": 0.5, "mix": 0.5, "pickup_color": [0.8, 0.4, 0.2, 1.0] }
        }),
    ));
    assert!(r_mix.get_ok(), "{:?}", r_mix.error());
    let r_pat: AgentResponse = engine.call(AgentRequest::new(
        "paint.pattern_stamp".to_string(),
        Some(sid.clone()),
        json!({
            "points": [[4.0, 24.0], [12.0, 24.0]],
            "width": 2,
            "height": 2,
            "pixels": [[1.0, 0.0, 0.0, 1.0], [0.0, 1.0, 0.0, 1.0], [0.0, 0.0, 1.0, 1.0], [1.0, 1.0, 0.0, 1.0]],
            "scale": 1.0,
            "offset": [0.0, 0.0]
        }),
    ));
    assert!(r_pat.get_ok(), "{:?}", r_pat.error());
    let r_rect: AgentResponse = engine.call(AgentRequest::new(
        "selection.rect".to_string(),
        Some(sid.clone()),
        json!({ "x": 12, "y": 12, "width": 6, "height": 6 }),
    ));
    assert!(r_rect.get_ok(), "{:?}", r_rect.error());
    let r_caf: AgentResponse = engine.call(AgentRequest::new(
        "retouch.content_aware_fill".to_string(),
        Some(sid.clone()),
        json!({}),
    ));
    assert!(r_caf.get_ok(), "{:?}", r_caf.error());
    let r_qs: AgentResponse = engine.call(AgentRequest::new(
        "select.quick".to_string(),
        Some(sid.clone()),
        json!({ "points": [[16.0, 16.0], [18.0, 16.0]], "radius": 3.0, "op": "replace" }),
    ));
    assert!(r_qs.get_ok(), "{:?}", r_qs.error());
    let r_subj: AgentResponse = engine.call(AgentRequest::new(
        "select.subject".to_string(),
        Some(sid.clone()),
        json!({}),
    ));
    assert!(r_subj.get_ok(), "{:?}", r_subj.error());
    let r_decon: AgentResponse = engine.call(AgentRequest::new(
        "select.edge_decontaminate".to_string(),
        Some(sid.clone()),
        json!({ "amount": 0.5 }),
    ));
    assert!(r_decon.get_ok(), "{:?}", r_decon.error());
    let r_mesh: AgentResponse = engine.call(AgentRequest::new(
        "transform.mesh_warp".to_string(),
        Some(sid.clone()),
        json!({
            "cols": 2,
            "rows": 2,
            "control_points": [[0.0, 0.0], [31.0, 1.0], [1.0, 31.0], [31.0, 31.0]],
            "filter": "bilinear"
        }),
    ));
    assert!(r_mesh.get_ok(), "{:?}", r_mesh.error());
    let r_puppet: AgentResponse = engine.call(AgentRequest::new(
        "transform.puppet_warp".to_string(),
        Some(sid.clone()),
        json!({
            "pins": [[[4.0, 4.0], [4.0, 4.0]], [[24.0, 24.0], [26.0, 22.0]]],
            "stiffness": 1.0,
            "filter": "bilinear"
        }),
    ));
    assert!(r_puppet.get_ok(), "{:?}", r_puppet.error());
    let r_guides: AgentResponse = engine.call(AgentRequest::new(
        "layout.set_guides".to_string(),
        Some(sid.clone()),
        json!({
            "clear": true,
            "guides": [
                { "orientation": "vertical", "position": 16.0, "color": [0.0, 0.9, 1.0, 1.0] }
            ],
            "grid": { "enabled": true, "spacing": 8.0, "subdivisions": 2, "color": [0.5, 0.5, 0.5, 0.5] }
        }),
    ));
    assert!(r_guides.get_ok(), "{:?}", r_guides.error());
    assert_eq!(r_guides.get_result()["guide_count"].as_u64(), Some(1));
    let r_ab: AgentResponse = engine.call(AgentRequest::new(
        "layout.add_artboard".to_string(),
        Some(sid.clone()),
        json!({
            "artboard": { "id": 1, "name": "Hero", "x": 0, "y": 0, "width": 32, "height": 32, "background": [0.1, 0.1, 0.1, 1.0] }
        }),
    ));
    assert!(r_ab.get_ok(), "{:?}", r_ab.error());
    assert_eq!(r_ab.get_result()["artboard_count"].as_u64(), Some(1));
    let r_sl: AgentResponse = engine.call(AgentRequest::new(
        "layout.add_slice".to_string(),
        Some(sid.clone()),
        json!({
            "slice": { "id": 1, "name": "Banner", "x": 0, "y": 0, "width": 16, "height": 16, "url": "https://example.com" }
        }),
    ));
    assert!(r_sl.get_ok(), "{:?}", r_sl.error());
    assert_eq!(r_sl.get_result()["slice_count"].as_u64(), Some(1));
}

#[test]
fn wave4_develop_and_formats_tools_and_sandbox() {
    let dir: TempDir = tempdir().unwrap();
    let mut sandbox_cfg: AgentSandboxConfig = AgentSandboxConfig::default();
    sandbox_cfg.set_allowed_roots(Some(vec![dir.path().to_path_buf()]));
    let mut engine: AgentEngine = AgentEngine::with_sandbox(sandbox_cfg);
    let mut img: Rgba32FImage = Rgba32FImage::new(32, 24);
    for y in 0..24 {
        for x in 0..32 {
            let r: f32 = 0.15 + 0.55 * (x as f32 / 31.0);
            let g: f32 = 0.12 + 0.4 * (y as f32 / 23.0);
            let b: f32 = 0.25;
            img.put_pixel(x, y, Rgba([r, g, b, 1.0]));
        }
    }
    let sid: String = "dev-w4".to_string();
    engine.attach_photo(sid.clone(), Document::new(img.clone()).unwrap());
    let r_loc: AgentResponse = engine.call(AgentRequest::new(
        "develop.local_adjustments".to_string(),
        Some(sid.clone()),
        json!({
            "layers": [{
                "mask": {
                    "radial_gradient": {
                        "center_x": 0.5, "center_y": 0.5, "radius_x": 0.3, "radius_y": 0.3,
                        "rotation_deg": 0.0, "feather": 0.5, "invert": false, "opacity": 1.0
                    }
                },
                "adjustments": { "exposure": 0.5 },
                "enabled": true
            }]
        }),
    ));
    assert!(r_loc.get_ok(), "{:?}", r_loc.error());
    let r_cal: AgentResponse = engine.call(AgentRequest::new(
        "develop.camera_calibration".to_string(),
        Some(sid.clone()),
        json!({ "calibration": { "shadow_tint": 0.1, "red_hue": 0.2, "blue_saturation": 0.15 } }),
    ));
    assert!(r_cal.get_ok(), "{:?}", r_cal.error());
    let r_tc: AgentResponse = engine.call(AgentRequest::new(
        "develop.tone_curve".to_string(),
        Some(sid.clone()),
        json!({ "curve": { "highlights": 0.1, "shadows": -0.1, "rgb_curve": { "points": [[0.0, 0.0], [0.5, 0.55], [1.0, 1.0]] } } }),
    ));
    assert!(r_tc.get_ok(), "{:?}", r_tc.error());
    let r_awb: AgentResponse = engine.call(AgentRequest::new(
        "develop.auto_wb".to_string(),
        Some(sid.clone()),
        json!({ "apply": true }),
    ));
    assert!(r_awb.get_ok(), "{:?}", r_awb.error());
    assert!(r_awb.get_result()["temperature"].is_number());
    let r_at: AgentResponse = engine.call(AgentRequest::new(
        "develop.auto_tone".to_string(),
        Some(sid.clone()),
        json!({ "apply": true }),
    ));
    assert!(r_at.get_ok(), "{:?}", r_at.error());
    assert!(r_at.get_result()["adjustments"].is_object());
    let r_vig: AgentResponse = engine.call(AgentRequest::new(
        "develop.post_crop_vignette".to_string(),
        Some(sid.clone()),
        json!({ "vignette": { "amount": -0.35, "midpoint": 0.5, "roundness": 0.0, "feather": 0.5, "highlights": 0.2 } }),
    ));
    assert!(r_vig.get_ok(), "{:?}", r_vig.error());
    for mode in [
        "false_color_ire",
        "zebra",
        "focus_peaking",
        "gamut_warning",
        "soft_proof",
    ] {
        let out_sid: String = format!("diag-{mode}");
        let r_diag: AgentResponse = engine.call(AgentRequest::new(
            "develop.diagnostic_overlay".to_string(),
            Some(sid.clone()),
            json!({
                "mode": mode,
                "threshold_ire": 90.0,
                "threshold": 0.15,
                "source_space": "linear_srgb",
                "target_space": "display_p3",
                "output_session_id": out_sid
            }),
        ));
        assert!(r_diag.get_ok(), "mode={mode}: {:?}", r_diag.error());
    }
    let lut_3dl_path: PathBuf = dir.path().join("warm.3dl");
    fs::write(
        &lut_3dl_path,
        "0 1023\n0 0 0\n0 0 1023\n0 1023 0\n0 1023 1023\n1023 0 0\n1023 0 1023\n1023 1023 0\n1023 1023 1023\n",
    )
    .unwrap();
    let r_lut: AgentResponse = engine.call(AgentRequest::new(
        "develop.apply_lut_file".to_string(),
        Some(sid.clone()),
        json!({ "path": lut_3dl_path.to_str().unwrap(), "strength": 0.5 }),
    ));
    assert!(r_lut.get_ok(), "{:?}", r_lut.error());
    let r_add2: AgentResponse = engine.call(AgentRequest::new(
        "layer.add".to_string(),
        Some(sid.clone()),
        json!({ "name": "Frame2", "fill_rgba": [0.4, 0.45, 0.5, 1.0] }),
    ));
    assert!(r_add2.get_ok(), "{:?}", r_add2.error());
    let r_ef: AgentResponse = engine.call(AgentRequest::new(
        "develop.exposure_fusion".to_string(),
        Some(sid.clone()),
        json!({}),
    ));
    assert!(r_ef.get_ok(), "{:?}", r_ef.error());
    let mut fs_doc: Document = Document::new(img.clone()).unwrap();
    fs_doc
        .edit(Edit::Add("FocusB".to_string(), img.clone()))
        .unwrap();
    engine.attach_photo("fs-w4".to_string(), fs_doc);
    let r_fs: AgentResponse = engine.call(AgentRequest::new(
        "develop.focus_stack".to_string(),
        Some("fs-w4".to_string()),
        json!({ "radius": 2, "align": true }),
    ));
    assert!(r_fs.get_ok(), "{:?}", r_fs.error());
    let mut hdr_doc: Document = Document::new(img.clone()).unwrap();
    hdr_doc
        .edit(Edit::Add("Ev0".to_string(), img.clone()))
        .unwrap();
    hdr_doc
        .edit(Edit::Add("EvPlus".to_string(), img.clone()))
        .unwrap();
    engine.attach_photo("hdr-w4".to_string(), hdr_doc);
    let r_hdr: AgentResponse = engine.call(AgentRequest::new(
        "develop.hdr_merge".to_string(),
        Some("hdr-w4".to_string()),
        json!({ "ev_offsets": [-1.0, 0.0, 1.0], "deghost_strength": 0.5 }),
    ));
    assert!(r_hdr.get_ok(), "{:?}", r_hdr.error());
    let mut pano_scene: Rgba32FImage = Rgba32FImage::new(120, 64);
    for y in 0..64 {
        for x in 0..120 {
            let fx: f32 = x as f32;
            let fy: f32 = y as f32;
            let bg: f32 = 0.08 + 0.04 * (fx * 0.03).sin() + 0.04 * (fy * 0.05).cos();
            pano_scene.put_pixel(x, y, Rgba([bg, bg * 0.9, bg * 1.1, 1.0]));
        }
    }
    let boxes: [(u32, u32, u32, u32, [f32; 4]); 14] = [
        (10, 8, 9, 7, [0.95, 0.2, 0.1, 1.0]),
        (26, 18, 8, 10, [0.1, 0.9, 0.2, 1.0]),
        (18, 42, 11, 8, [0.2, 0.3, 0.95, 1.0]),
        (42, 10, 10, 9, [0.95, 0.85, 0.1, 1.0]),
        (50, 32, 9, 11, [0.9, 0.15, 0.85, 1.0]),
        (38, 48, 12, 8, [0.1, 0.9, 0.85, 1.0]),
        (64, 14, 8, 9, [0.98, 0.5, 0.1, 1.0]),
        (70, 38, 10, 8, [0.4, 0.95, 0.25, 1.0]),
        (58, 50, 9, 7, [0.95, 0.95, 0.95, 1.0]),
        (82, 10, 11, 9, [0.85, 0.2, 0.45, 1.0]),
        (88, 28, 8, 12, [0.25, 0.6, 0.95, 1.0]),
        (78, 46, 10, 9, [0.9, 0.75, 0.3, 1.0]),
        (102, 16, 9, 10, [0.3, 0.9, 0.6, 1.0]),
        (100, 40, 10, 8, [0.95, 0.35, 0.75, 1.0]),
    ];
    for (bx, by, bw, bh, col) in boxes {
        for dy in 0..bh {
            for dx in 0..bw {
                pano_scene.put_pixel(bx + dx, by + dy, Rgba(col));
            }
        }
    }
    let mut pano_a: Rgba32FImage = Rgba32FImage::new(88, 64);
    let mut pano_b: Rgba32FImage = Rgba32FImage::new(88, 64);
    for y in 0..64 {
        for x in 0..88 {
            pano_a.put_pixel(x, y, *pano_scene.get_pixel(x, y));
            pano_b.put_pixel(x, y, *pano_scene.get_pixel(x + 20, y));
        }
    }
    let mut pano_doc: Document = Document::new(pano_a).unwrap();
    pano_doc.edit(Edit::Add("P2".to_string(), pano_b)).unwrap();
    let pano_sid: String = "pano-src".to_string();
    engine.attach_photo(pano_sid.clone(), pano_doc);
    let r_pano: AgentResponse = engine.call(AgentRequest::new(
        "develop.stitch_panorama".to_string(),
        Some(pano_sid),
        json!({
            "options": { "projection": "planar", "blend_mode": "feather", "blend_bands": 3 },
            "output_session_id": "pano-out"
        }),
    ));
    assert!(r_pano.get_ok(), "{:?}", r_pano.error());
    assert!(r_pano.get_result()["width"].as_u64().unwrap() > 88);
    let png_path: PathBuf = dir.path().join("with_meta.png");
    let r_exp: AgentResponse = engine.call(AgentRequest::new(
        "session.export_image".to_string(),
        Some(sid.clone()),
        json!({
            "path": png_path.to_str().unwrap(),
            "extension": "png",
            "options": {
                "bit_depth": "Bits8",
                "color_space": "display_p3",
                "png_speed": "Fast",
                "xmp_xml": "<x:xmpmeta xmlns:x=\"adobe:ns:meta/\"><rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\"><rdf:Description xmlns:xmp=\"http://ns.adobe.com/xap/1.0/\" xmp:Rating=\"5\"/></rdf:RDF></x:xmpmeta>"
            }
        }),
    ));
    assert!(r_exp.get_ok(), "{:?}", r_exp.error());
    let r_icc: AgentResponse = engine.call(AgentRequest::new(
        "formats.inspect_icc".to_string(),
        None,
        json!({ "path": png_path.to_str().unwrap() }),
    ));
    assert!(r_icc.get_ok(), "{:?}", r_icc.error());
    assert_eq!(
        r_icc.get_result()["icc"]["color_space"].as_str(),
        Some("RGB")
    );
    let r_xmp: AgentResponse = engine.call(AgentRequest::new(
        "formats.inspect_xmp".to_string(),
        None,
        json!({ "path": png_path.to_str().unwrap() }),
    ));
    assert!(r_xmp.get_ok(), "{:?}", r_xmp.error());
    assert_eq!(r_xmp.get_result()["sidecar"]["rating"].as_u64(), Some(5));
    let pdf_path: PathBuf = dir.path().join("out.pdf");
    let r_pdf: AgentResponse = engine.call(AgentRequest::new(
        "formats.export_pdf".to_string(),
        Some(sid.clone()),
        json!({ "output_path": pdf_path.to_str().unwrap() }),
    ));
    assert!(r_pdf.get_ok(), "{:?}", r_pdf.error());
    assert!(fs::read(&pdf_path).unwrap().starts_with(b"%PDF-"));
    let svg_path: PathBuf = dir.path().join("out.svg");
    let r_svg: AgentResponse = engine.call(AgentRequest::new(
        "formats.export_svg".to_string(),
        Some(sid.clone()),
        json!({ "output_path": svg_path.to_str().unwrap() }),
    ));
    assert!(r_svg.get_ok(), "{:?}", r_svg.error());
    assert!(fs::read_to_string(&svg_path).unwrap().contains("<svg"));
    let gif_path: PathBuf = dir.path().join("out.gif");
    let r_anim: AgentResponse = engine.call(AgentRequest::new(
        "formats.export_animation".to_string(),
        Some(sid.clone()),
        json!({ "output_path": gif_path.to_str().unwrap(), "format": "gif", "delay_ms": 80, "loop_count": 0 }),
    ));
    assert!(r_anim.get_ok(), "{:?}", r_anim.error());
    assert!(fs::read(&gif_path).unwrap().starts_with(b"GIF8"));
    let exr_path: PathBuf = dir.path().join("out.exr");
    let r_exr: AgentResponse = engine.call(AgentRequest::new(
        "formats.encode_exr".to_string(),
        Some(sid.clone()),
        json!({ "output_path": exr_path.to_str().unwrap(), "bit_depth": "Float16" }),
    ));
    assert!(r_exr.get_ok(), "{:?}", r_exr.error());
    assert_eq!(
        &fs::read(&exr_path).unwrap()[..4],
        &[0x76, 0x2f, 0x31, 0x01]
    );
    let blocked: AgentResponse = engine.call(AgentRequest::new(
        "formats.inspect_icc".to_string(),
        None,
        json!({ "path": "/etc/hosts" }),
    ));
    assert!(!blocked.get_ok());
    for (tool, args) in [
        ("formats.raw_preview", json!({ "path": "/etc/hosts" })),
        ("formats.inspect_xmp", json!({ "path": "/etc/hosts" })),
        (
            "formats.export_pdf",
            json!({ "session_id": sid, "output_path": "/tmp/outside_w4.pdf" }),
        ),
        (
            "formats.export_svg",
            json!({ "session_id": sid, "output_path": "/tmp/outside_w4.svg" }),
        ),
        (
            "formats.export_animation",
            json!({ "session_id": sid, "output_path": "/tmp/outside_w4.gif" }),
        ),
        (
            "formats.encode_exr",
            json!({ "session_id": sid, "output_path": "/tmp/outside_w4.exr" }),
        ),
        (
            "develop.apply_lut_file",
            json!({ "session_id": sid, "path": "/etc/hosts" }),
        ),
        (
            "video.measure_loudness_lufs",
            json!({ "path": "/etc/hosts" }),
        ),
        ("video.audio_waveform", json!({ "path": "/etc/hosts" })),
    ] {
        let resp: AgentResponse = engine.call(AgentRequest::new(tool.to_string(), None, args));
        assert!(!resp.get_ok(), "sandbox failed to block {tool}");
    }
}

#[test]
fn wave4_astro_all_18_tools() {
    let mut engine: AgentEngine = AgentEngine::new();
    let f0: Rgba32FImage = make_star_field_doc(64, 64, 0.0, 0.0);
    let f1: Rgba32FImage = make_star_field_doc(64, 64, 0.5, -0.5);
    let mut doc: Document = Document::new(f0.clone()).unwrap();
    doc.edit(Edit::Add("Sub1".to_string(), f1)).unwrap();
    let sid: String = "astro-w4".to_string();
    engine.attach_photo(sid.clone(), doc);
    let r_tilt: AgentResponse = engine.call(AgentRequest::new(
        "astro.star_tilt_diagnostics".to_string(),
        Some(sid.clone()),
        json!({ "sigma": 3.0 }),
    ));
    assert!(r_tilt.get_ok(), "{:?}", r_tilt.error());
    assert!(r_tilt.get_result()["zones"].as_array().unwrap().len() == 9);
    let r_lucky: AgentResponse = engine.call(AgentRequest::new(
        "astro.lucky_telemetry".to_string(),
        Some(sid.clone()),
        json!({}),
    ));
    assert!(r_lucky.get_ok(), "{:?}", r_lucky.error());
    assert_eq!(r_lucky.get_result()["frame_count"].as_u64(), Some(2));
    let r_starless: AgentResponse = engine.call(AgentRequest::new(
        "astro.starless".to_string(),
        Some(sid.clone()),
        json!({ "options": { "sigma": 3.5, "scales": 3, "dilation": 2, "inpaint_iters": 4 }, "stars_session_id": "astro-stars" }),
    ));
    assert!(r_starless.get_ok(), "{:?}", r_starless.error());
    let r_recomp: AgentResponse = engine.call(AgentRequest::new(
        "astro.recompose_stars".to_string(),
        Some(sid.clone()),
        json!({ "stars_session_id": "astro-stars", "mode": "Screen", "strength": 1.0 }),
    ));
    assert!(r_recomp.get_ok(), "{:?}", r_recomp.error());
    let r_pcc: AgentResponse = engine.call(AgentRequest::new(
        "astro.pcc_color_calibrate".to_string(),
        Some(sid.clone()),
        json!({ "options": { "white_reference_kelvin": 5800.0, "star_sigma": 3.0 } }),
    ));
    assert!(r_pcc.get_ok(), "{:?}", r_pcc.error());
    let r_scnr: AgentResponse = engine.call(AgentRequest::new(
        "astro.scnr".to_string(),
        Some(sid.clone()),
        json!({ "channel": "Green", "method": "AverageNeutral", "amount": 0.8 }),
    ));
    assert!(r_scnr.get_ok(), "{:?}", r_scnr.error());
    let r_ghs: AgentResponse = engine.call(AgentRequest::new(
        "astro.stretch_ghs".to_string(),
        Some(sid.clone()),
        json!({ "options": { "stretch_factor": 2.0, "local_intensity": 1.5, "symmetry_point": 0.05 } }),
    ));
    assert!(r_ghs.get_ok(), "{:?}", r_ghs.error());
    let r_arc: AgentResponse = engine.call(AgentRequest::new(
        "astro.stretch_arcsinh".to_string(),
        Some(sid.clone()),
        json!({ "stretch_factor": 5.0, "black_point": 0.01 }),
    ));
    assert!(r_arc.get_ok(), "{:?}", r_arc.error());
    let r_mtf: AgentResponse = engine.call(AgentRequest::new(
        "astro.stretch_mtf".to_string(),
        Some(sid.clone()),
        json!({ "shadows": 0.01, "midtones": 0.35, "highlights": 0.99 }),
    ));
    assert!(r_mtf.get_ok(), "{:?}", r_mtf.error());
    let r_stf: AgentResponse = engine.call(AgentRequest::new(
        "astro.auto_stf".to_string(),
        Some(sid.clone()),
        json!({ "options": { "target_background": 0.25, "shadows_clip": -2.8, "linked": true } }),
    ));
    assert!(r_stf.get_ok(), "{:?}", r_stf.error());
    let r_cos: AgentResponse = engine.call(AgentRequest::new(
        "astro.cosmetic_correct".to_string(),
        Some(sid.clone()),
        json!({ "options": { "hot_sigma": 5.0, "cold_sigma": 5.0, "bad_columns": [2], "bad_rows": [3] } }),
    ));
    assert!(r_cos.get_ok(), "{:?}", r_cos.error());
    let r_ln: AgentResponse = engine.call(AgentRequest::new(
        "astro.local_normalize".to_string(),
        Some(sid.clone()),
        json!({ "reference_layer_index": 0, "options": { "scale_px": 16, "reject_sigma": 3.0, "match_scale": true } }),
    ));
    assert!(r_ln.get_ok(), "{:?}", r_ln.error());
    let r_deconv: AgentResponse = engine.call(AgentRequest::new(
        "astro.deconvolve_psf".to_string(),
        Some(sid.clone()),
        json!({ "estimate_psf": true, "options": { "psf_sigma": 1.2, "iterations": 3, "regularization": "TotalVariation" } }),
    ));
    assert!(r_deconv.get_ok(), "{:?}", r_deconv.error());
    let mut stack_doc: Document = Document::new(f0.clone()).unwrap();
    stack_doc
        .edit(Edit::Add(
            "SubB".to_string(),
            make_star_field_doc(64, 64, 1.0, 0.0),
        ))
        .unwrap();
    let stack_sid: String = "astro-stack".to_string();
    engine.attach_photo(stack_sid.clone(), stack_doc);
    let r_mosaic: AgentResponse = engine.call(AgentRequest::new(
        "astro.mosaic_stitch".to_string(),
        Some(stack_sid.clone()),
        json!({ "options": { "feather_px": 8.0, "min_star_matches": 3 }, "output_session_id": "astro-mosaic" }),
    ));
    assert!(r_mosaic.get_ok(), "{:?}", r_mosaic.error());
    let r_bayer: AgentResponse = engine.call(AgentRequest::new(
        "astro.drizzle_bayer".to_string(),
        Some(stack_sid.clone()),
        json!({ "options": { "scale": 2, "drop_fraction": 0.7, "pattern": "Rggb", "registration": "None" }, "output_session_id": "astro-bayer" }),
    ));
    assert!(r_bayer.get_ok(), "{:?}", r_bayer.error());
    let r_comet: AgentResponse = engine.call(AgentRequest::new(
        "astro.comet_stack".to_string(),
        Some(stack_sid.clone()),
        json!({ "options": { "timestamps_sec": [0.0, 60.0], "rate_dx_per_sec": 0.02, "rate_dy_per_sec": 0.01, "registration": "None" } }),
    ));
    assert!(r_comet.get_ok(), "{:?}", r_comet.error());
    let mut planet_a: Rgba32FImage = Rgba32FImage::from_pixel(48, 48, Rgba([0.0, 0.0, 0.0, 1.0]));
    for y in 12..36 {
        for x in 12..36 {
            let dx: f32 = (x as f32) - 24.0;
            let dy: f32 = (y as f32) - 24.0;
            if dx * dx + dy * dy <= 100.0 {
                planet_a.put_pixel(x, y, Rgba([0.8, 0.6, 0.4, 1.0]));
            }
        }
    }
    let mut p_doc: Document = Document::new(planet_a.clone()).unwrap();
    p_doc.edit(Edit::Add("P2".to_string(), planet_a)).unwrap();
    let p_sid: String = "astro-planet".to_string();
    engine.attach_photo(p_sid.clone(), p_doc);
    let r_derot: AgentResponse = engine.call(AgentRequest::new(
        "astro.planetary_derotate".to_string(),
        Some(p_sid.clone()),
        json!({ "options": { "timestamps_sec": [0.0, 120.0], "rotation_period_sec": 35730.0, "flattening": 0.06487 } }),
    ));
    assert!(r_derot.get_ok(), "{:?}", r_derot.error());
    let r_ap: AgentResponse = engine.call(AgentRequest::new(
        "astro.adaptive_ap_stack".to_string(),
        Some(p_sid),
        json!({ "options": { "min_ap_size": 8, "max_ap_size": 16, "min_contrast": 0.01, "max_points": 16 } }),
    ));
    assert!(r_ap.get_ok(), "{:?}", r_ap.error());
}

#[test]
fn wave4_video_nle_all_17_tools_and_rollback() {
    let mut engine: AgentEngine = AgentEngine::new();
    let r_create: AgentResponse = engine.call(AgentRequest::new(
        "video.create".to_string(),
        Some("vid-w4".to_string()),
        json!({ "name": "W4 NLE", "width": 64, "height": 48, "fps": 24.0 }),
    ));
    assert!(r_create.get_ok(), "{:?}", r_create.error());
    let track_id: u64 = r_create.get_result()["track_id"].as_u64().unwrap();
    let r_c1: AgentResponse = engine.call(AgentRequest::new(
        "video.add_clip".to_string(),
        Some("vid-w4".to_string()),
        json!({
            "track_id": track_id,
            "name": "ClipA",
            "kind": { "SolidColor": { "rgba": [0.8, 0.2, 0.2, 1.0] } },
            "start_sec": 0.0,
            "source_in_sec": 1.0,
            "duration_sec": 3.0
        }),
    ));
    assert!(r_c1.get_ok(), "{:?}", r_c1.error());
    let clip1: u64 = r_c1.get_result()["clip_id"].as_u64().unwrap();
    let r_c2: AgentResponse = engine.call(AgentRequest::new(
        "video.add_clip".to_string(),
        Some("vid-w4".to_string()),
        json!({
            "track_id": track_id,
            "name": "ClipB",
            "kind": { "SolidColor": { "rgba": [0.2, 0.2, 0.8, 1.0] } },
            "start_sec": 3.0,
            "source_in_sec": 1.0,
            "duration_sec": 3.0
        }),
    ));
    assert!(r_c2.get_ok(), "{:?}", r_c2.error());
    let clip2: u64 = r_c2.get_result()["clip_id"].as_u64().unwrap();
    let r_kf: AgentResponse = engine.call(AgentRequest::new(
        "video.set_keyframe".to_string(),
        Some("vid-w4".to_string()),
        json!({
            "clip_id": clip1,
            "param": "Opacity",
            "time_sec": 0.5,
            "value": 0.65,
            "interp": { "Bezier": { "out_x": 0.25, "out_y": 0.1, "in_x": 0.75, "in_y": 0.9 } }
        }),
    ));
    assert!(r_kf.get_ok(), "{:?}", r_kf.error());
    let r_sr: AgentResponse = engine.call(AgentRequest::new(
        "video.set_speed_ramp".to_string(),
        Some("vid-w4".to_string()),
        json!({
            "clip_id": clip1,
            "retiming": "OpticalFlow",
            "keyframes": [{ "time_sec": 0.0, "speed": 1.0 }, { "time_sec": 1.0, "speed": 2.0 }]
        }),
    ));
    assert!(r_sr.get_ok(), "{:?}", r_sr.error());
    let r_atrack: AgentResponse = engine.call(AgentRequest::new(
        "video.add_track".to_string(),
        Some("vid-w4".to_string()),
        json!({ "name": "Voice", "kind": "audio" }),
    ));
    assert!(r_atrack.get_ok(), "{:?}", r_atrack.error());
    let atrack_id: u64 = r_atrack.get_result()["track_id"].as_u64().unwrap();
    let r_dsp: AgentResponse = engine.call(AgentRequest::new(
        "video.audio_dsp".to_string(),
        Some("vid-w4".to_string()),
        json!({
            "track_id": atrack_id,
            "effects": {
                "eq_low": { "freq_hz": 120.0, "gain_db": 3.0, "q": 1.0 },
                "compressor": { "enabled": true, "threshold_db": -18.0, "ratio": 4.0, "attack_ms": 10.0, "release_ms": 100.0, "makeup_db": 2.0 }
            }
        }),
    ));
    assert!(r_dsp.get_ok(), "{:?}", r_dsp.error());
    assert!(
        !r_dsp.get_result()["ffmpeg_filters"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    let pcm: Vec<f32> = (0..4800)
        .map(|i: usize| ((i as f32) * 0.05).sin() * 0.25)
        .collect();
    let r_lufs: AgentResponse = engine.call(AgentRequest::new(
        "video.measure_loudness_lufs".to_string(),
        None,
        json!({ "pcm_samples": pcm, "channels": 1, "sample_rate": 48000 }),
    ));
    assert!(r_lufs.get_ok(), "{:?}", r_lufs.error());
    assert!(r_lufs.get_result()["report"]["integrated_lufs"].is_number());
    let r_wf: AgentResponse = engine.call(AgentRequest::new(
        "video.audio_waveform".to_string(),
        None,
        json!({ "pcm_samples": pcm, "channels": 1, "sample_rate": 48000, "bucket_count": 32 }),
    ));
    assert!(r_wf.get_ok(), "{:?}", r_wf.error());
    assert_eq!(
        r_wf.get_result()["peaks"]["max_peaks"]
            .as_array()
            .unwrap()
            .len(),
        32
    );
    let srt_text: &str = "1\n00:00:00,000 --> 00:00:02,500\nHello Darkroom\n";
    let r_sub_in: AgentResponse = engine.call(AgentRequest::new(
        "video.import_subtitles".to_string(),
        Some("vid-w4".to_string()),
        json!({ "name": "EN", "content": srt_text, "format": "Srt" }),
    ));
    assert!(r_sub_in.get_ok(), "{:?}", r_sub_in.error());
    let sub_track_id: u64 = r_sub_in.get_result()["track_id"].as_u64().unwrap();
    let r_sub_out: AgentResponse = engine.call(AgentRequest::new(
        "video.export_subtitles".to_string(),
        Some("vid-w4".to_string()),
        json!({ "track_id": sub_track_id, "format": "Vtt" }),
    ));
    assert!(r_sub_out.get_ok(), "{:?}", r_sub_out.error());
    assert!(
        r_sub_out.get_result()["content"]
            .as_str()
            .unwrap()
            .contains("WEBVTT")
    );
    let r_fx1: AgentResponse = engine.call(AgentRequest::new(
        "video.add_effect".to_string(),
        Some("vid-w4".to_string()),
        json!({ "clip_id": clip1, "effect": { "Bloom": { "threshold": 0.5, "radius": 4.0, "intensity": 0.4 } } }),
    ));
    assert!(r_fx1.get_ok(), "{:?}", r_fx1.error());
    let r_fx2: AgentResponse = engine.call(AgentRequest::new(
        "video.add_effect".to_string(),
        Some("vid-w4".to_string()),
        json!({ "clip_id": clip1, "effect": { "Stabilizer": { "smooth_radius": 1, "search_radius": 4, "frame_count": 4, "apply": true } } }),
    ));
    assert!(r_fx2.get_ok(), "{:?}", r_fx2.error());
    assert_eq!(r_fx2.get_result()["stabilized_frames"].as_u64(), Some(4));
    let r_tr: AgentResponse = engine.call(AgentRequest::new(
        "video.set_transition".to_string(),
        Some("vid-w4".to_string()),
        json!({
            "clip_id": clip2,
            "transition_in": { "kind": "WhipPan", "duration_sec": 0.5 },
            "transition_out": { "kind": "IrisCircle", "duration_sec": 0.5 }
        }),
    ));
    assert!(r_tr.get_ok(), "{:?}", r_tr.error());
    let r_mk: AgentResponse = engine.call(AgentRequest::new(
        "video.add_marker".to_string(),
        Some("vid-w4".to_string()),
        json!({ "time_sec": 1.25, "duration_sec": 0.5, "name": "Beat1", "comment": "Drop", "color": [1.0, 0.4, 0.1, 1.0] }),
    ));
    assert!(r_mk.get_ok(), "{:?}", r_mk.error());
    let r_px: AgentResponse = engine.call(AgentRequest::new(
        "video.set_proxy".to_string(),
        Some("vid-w4".to_string()),
        json!({ "clip_id": clip2, "proxy_path": null, "use_proxies": true }),
    ));
    assert!(r_px.get_ok(), "{:?}", r_px.error());
    let r_slip: AgentResponse = engine.call(AgentRequest::new(
        "video.slip_trim".to_string(),
        Some("vid-w4".to_string()),
        json!({ "clip_id": clip2, "delta_source_sec": 0.25 }),
    ));
    assert!(r_slip.get_ok(), "{:?}", r_slip.error());
    let r_roll: AgentResponse = engine.call(AgentRequest::new(
        "video.roll_trim".to_string(),
        Some("vid-w4".to_string()),
        json!({ "left_clip_id": clip1, "right_clip_id": clip2, "delta_sec": 0.2 }),
    ));
    assert!(r_roll.get_ok(), "{:?}", r_roll.error());
    let r_slide: AgentResponse = engine.call(AgentRequest::new(
        "video.slide_trim".to_string(),
        Some("vid-w4".to_string()),
        json!({ "clip_id": clip2, "delta_timeline_sec": 0.1 }),
    ));
    assert!(r_slide.get_ok(), "{:?}", r_slide.error());
    let r_ripp: AgentResponse = engine.call(AgentRequest::new(
        "video.ripple_insert".to_string(),
        Some("vid-w4".to_string()),
        json!({
            "track_id": track_id,
            "name": "InsertClip",
            "kind": { "SolidColor": { "rgba": [0.1, 0.9, 0.4, 1.0] } },
            "start_sec": 1.0,
            "duration_sec": 1.0
        }),
    ));
    assert!(r_ripp.get_ok(), "{:?}", r_ripp.error());
    let r_mc_new: AgentResponse = engine.call(AgentRequest::new(
        "video.multicam_switch".to_string(),
        Some("vid-w4".to_string()),
        json!({
            "track_id": track_id,
            "name": "MultiCam1",
            "start_sec": 10.0,
            "duration_sec": 4.0,
            "angles": [
                { "name": "CamA", "kind": { "SolidColor": { "rgba": [1.0, 0.0, 0.0, 1.0] } }, "sync_offset_sec": 0.0 },
                { "name": "CamB", "kind": { "SolidColor": { "rgba": [0.0, 1.0, 0.0, 1.0] } }, "sync_offset_sec": 0.0 }
            ],
            "timeline_sec": 11.5,
            "angle_index": 1
        }),
    ));
    assert!(r_mc_new.get_ok(), "{:?}", r_mc_new.error());
    let r_comp: AgentResponse = engine.call(AgentRequest::new(
        "video.create_compound_clip".to_string(),
        Some("vid-w4".to_string()),
        json!({ "track_id": track_id, "name": "NestedComp", "clip_ids": [clip1], "start_sec": 16.0 }),
    ));
    assert!(r_comp.get_ok(), "{:?}", r_comp.error());
    let r_rf: AgentResponse = engine.call(AgentRequest::new(
        "video.render_frame".to_string(),
        Some("vid-w4".to_string()),
        json!({ "time_sec": 0.5 }),
    ));
    assert!(r_rf.get_ok(), "{:?}", r_rf.error());
    let pre_prev: AgentResponse = engine.call(AgentRequest::new(
        "inspect.preview_image".to_string(),
        Some("vid-w4".to_string()),
        json!({ "max_dim": 64, "time_sec": 0.5 }),
    ));
    assert!(pre_prev.get_ok());
    let fail_pipe: AgentResponse = engine.call(AgentRequest::new(
        "pipeline.run".to_string(),
        Some("vid-w4".to_string()),
        json!({
            "steps": [
                { "tool": "video.add_marker", "args": { "time_sec": 2.0, "name": "TempMarker" } },
                { "tool": "video.slip_trim", "args": { "clip_id": 999999, "delta_source_sec": 1.0 } }
            ]
        }),
    ));
    assert!(!fail_pipe.get_ok());
}

#[test]
fn wave4_real_media_dsc0148_nef_and_ride_mp4() {
    let dir: TempDir = tempdir().unwrap();
    let nef_path: &str = "/Users/vshengbro/Pictures/Nikon Transfer 2/003/DSC_0148.NEF";
    if Path::new(nef_path).is_file() {
        let mut engine: AgentEngine = AgentEngine::new();
        let r_prev: AgentResponse = engine.call(AgentRequest::new(
            "formats.raw_preview".to_string(),
            None,
            json!({ "path": nef_path, "max_edge": 256, "output_session_id": "nef-thumb" }),
        ));
        assert!(r_prev.get_ok(), "{:?}", r_prev.error());
        assert!(r_prev.get_result()["width"].as_u64().unwrap() > 0);
        let r_wb: AgentResponse = engine.call(AgentRequest::new(
            "develop.auto_wb".to_string(),
            Some("nef-thumb".to_string()),
            json!({ "apply": true }),
        ));
        assert!(r_wb.get_ok(), "{:?}", r_wb.error());
        let r_at: AgentResponse = engine.call(AgentRequest::new(
            "develop.auto_tone".to_string(),
            Some("nef-thumb".to_string()),
            json!({ "apply": true }),
        ));
        assert!(r_at.get_ok(), "{:?}", r_at.error());
        let exr_out: PathBuf = dir.path().join("dsc0148_thumb.exr");
        let r_exr: AgentResponse = engine.call(AgentRequest::new(
            "formats.encode_exr".to_string(),
            Some("nef-thumb".to_string()),
            json!({ "output_path": exr_out.to_str().unwrap(), "bit_depth": "Float16" }),
        ));
        assert!(r_exr.get_ok(), "{:?}", r_exr.error());
        assert!(fs::metadata(&exr_out).unwrap().len() > 128);
        #[cfg(feature = "raw")]
        {
            let r_raw: AgentResponse = engine.call(AgentRequest::new(
                "develop.raw_open".to_string(),
                Some("nef-half".to_string()),
                json!({ "path": nef_path, "options": { "half_size": true } }),
            ));
            assert!(r_raw.get_ok(), "{:?}", r_raw.error());
            assert!(r_raw.get_result()["width"].as_u64().unwrap() >= 2000);
        }
    }
    let mp4_path: &str = "/Users/vshengbro/Movies/euv-gta-ride-20261226/ride.mp4";
    if Path::new(mp4_path).is_file() {
        let mut engine: AgentEngine = AgentEngine::new();
        let r_probe: AgentResponse = engine.call(AgentRequest::new(
            "video.probe".to_string(),
            None,
            json!({ "path": mp4_path }),
        ));
        if !r_probe.get_ok() {
            assert!(
                env::var_os("DARKROOM_FFMPEG_DIR").is_none(),
                "video.probe failed with DARKROOM_FFMPEG_DIR set: {:?}",
                r_probe.error()
            );
            return;
        }
        let has_audio: bool = r_probe.get_result()["has_audio"].as_bool().unwrap_or(false);
        if has_audio {
            let r_lufs: AgentResponse = engine.call(AgentRequest::new(
                "video.measure_loudness_lufs".to_string(),
                None,
                json!({ "path": mp4_path }),
            ));
            assert!(r_lufs.get_ok(), "{:?}", r_lufs.error());
            let r_wf: AgentResponse = engine.call(AgentRequest::new(
                "video.audio_waveform".to_string(),
                None,
                json!({ "path": mp4_path, "bucket_count": 32 }),
            ));
            assert!(r_wf.get_ok(), "{:?}", r_wf.error());
        }
        let r_vc: AgentResponse = engine.call(AgentRequest::new(
            "video.create".to_string(),
            Some("ride-w4".to_string()),
            json!({ "name": "RideW4", "width": 320, "height": 180, "fps": 24.0 }),
        ));
        assert!(r_vc.get_ok(), "{:?}", r_vc.error());
        let tid: u64 = r_vc.get_result()["track_id"].as_u64().unwrap();
        let r_ac: AgentResponse = engine.call(AgentRequest::new(
            "video.add_clip".to_string(),
            Some("ride-w4".to_string()),
            json!({
                "track_id": tid,
                "name": "RideClip",
                "kind": { "VideoFile": { "path": mp4_path } },
                "start_sec": 0.0,
                "duration_sec": 2.0
            }),
        ));
        assert!(r_ac.get_ok(), "{:?}", r_ac.error());
        let cid: u64 = r_ac.get_result()["clip_id"].as_u64().unwrap();
        let r_fx: AgentResponse = engine.call(AgentRequest::new(
            "video.add_effect".to_string(),
            Some("ride-w4".to_string()),
            json!({ "clip_id": cid, "effect": { "Vignette": { "amount": 0.35, "midpoint": 0.5, "feather": 0.5, "roundness": 0.8 } } }),
        ));
        assert!(r_fx.get_ok(), "{:?}", r_fx.error());
        let r_tr: AgentResponse = engine.call(AgentRequest::new(
            "video.set_transition".to_string(),
            Some("ride-w4".to_string()),
            json!({ "clip_id": cid, "transition_in": { "kind": "Dissolve", "duration_sec": 0.25 } }),
        ));
        assert!(r_tr.get_ok(), "{:?}", r_tr.error());
        let r_sub: AgentResponse = engine.call(AgentRequest::new(
            "video.import_subtitles".to_string(),
            Some("ride-w4".to_string()),
            json!({ "name": "Titles", "content": "1\n00:00:00,000 --> 00:00:02,000\nRIDE E2E\n", "format": "Srt" }),
        ));
        assert!(r_sub.get_ok(), "{:?}", r_sub.error());
        let r_prev: AgentResponse = engine.call(AgentRequest::new(
            "inspect.preview_image".to_string(),
            Some("ride-w4".to_string()),
            json!({ "max_dim": 160, "time_sec": 0.5 }),
        ));
        assert!(r_prev.get_ok(), "{:?}", r_prev.error());
        assert!(r_prev.get_result()["data_base64"].as_str().unwrap().len() > 64);
    }
}

#[test]
fn wave4_single_layer_identity_oracles_and_all_video_effects_transitions() {
    let mut engine: AgentEngine = AgentEngine::new();
    let mut base: Rgba32FImage = Rgba32FImage::from_pixel(24, 24, Rgba([0.8, 0.5, 0.2, 1.0]));
    for y in 0..12 {
        for x in 0..24 {
            base.put_pixel(x, y, Rgba([0.1, 0.1, 0.1, 1.0]));
        }
    }
    engine.attach_photo("id-base".to_string(), Document::new(base.clone()).unwrap());
    engine.attach_photo("id-vmask".to_string(), Document::new(base.clone()).unwrap());
    assert!(
        engine
            .call(AgentRequest::new(
                "vector.set_mask".to_string(),
                Some("id-vmask".to_string()),
                json!({ "primitive": { "kind": "rect", "x": 4.0, "y": 4.0, "width": 8.0, "height": 8.0 } }),
            ))
            .get_ok()
    );
    let cmp_vmask: AgentResponse = engine.call(AgentRequest::new(
        "inspect.compare_snapshots".to_string(),
        None,
        json!({ "source_session_id": "id-base", "target_session_id": "id-vmask", "include_alpha": true }),
    ));
    assert!(cmp_vmask.get_ok(), "{:?}", cmp_vmask.error());
    assert_eq!(
        cmp_vmask.get_result()["is_identical"].as_bool(),
        Some(false)
    );
    engine.attach_photo("id-bif".to_string(), Document::new(base.clone()).unwrap());
    assert!(
        engine
            .call(AgentRequest::new(
                "layer.set_blend_if".to_string(),
                Some("id-bif".to_string()),
                json!({ "gray_this_layer": [0.4, 0.5, 1.0, 1.0] }),
            ))
            .get_ok()
    );
    let cmp_bif: AgentResponse = engine.call(AgentRequest::new(
        "inspect.compare_snapshots".to_string(),
        None,
        json!({ "source_session_id": "id-base", "target_session_id": "id-bif", "include_alpha": true }),
    ));
    assert!(cmp_bif.get_ok(), "{:?}", cmp_bif.error());
    assert_eq!(cmp_bif.get_result()["is_identical"].as_bool(), Some(false));
    engine.attach_photo("id-grp".to_string(), Document::new(base).unwrap());
    let g_res: AgentResponse = engine.call(AgentRequest::new(
        "layer.create_group".to_string(),
        Some("id-grp".to_string()),
        json!({ "name": "DimGroup", "layer_indices": [0] }),
    ));
    assert!(g_res.get_ok(), "{:?}", g_res.error());
    let gid: u64 = g_res.get_result()["group_id"].as_u64().unwrap();
    assert!(
        engine
            .call(AgentRequest::new(
                "layer.set_group_props".to_string(),
                Some("id-grp".to_string()),
                json!({ "group_id": gid, "opacity": 0.4, "blend": "normal" }),
            ))
            .get_ok()
    );
    let cmp_grp: AgentResponse = engine.call(AgentRequest::new(
        "inspect.compare_snapshots".to_string(),
        None,
        json!({ "source_session_id": "id-base", "target_session_id": "id-grp", "include_alpha": true }),
    ));
    assert!(cmp_grp.get_ok(), "{:?}", cmp_grp.error());
    assert_eq!(cmp_grp.get_result()["is_identical"].as_bool(), Some(false));
    let p_warm: AgentResponse = engine.call(AgentRequest::new(
        "inspect.preview_image".to_string(),
        Some("id-grp".to_string()),
        json!({ "max_dim": 24 }),
    ));
    assert!(p_warm.get_ok());
    assert_eq!(p_warm.get_result()["cache_hit"].as_bool(), Some(false));
    let p_hit: AgentResponse = engine.call(AgentRequest::new(
        "inspect.preview_image".to_string(),
        Some("id-grp".to_string()),
        json!({ "max_dim": 24 }),
    ));
    assert_eq!(p_hit.get_result()["cache_hit"].as_bool(), Some(true));
    assert!(
        engine
            .call(AgentRequest::new(
                "develop.post_crop_vignette".to_string(),
                Some("id-grp".to_string()),
                json!({ "vignette": { "amount": -0.5 } }),
            ))
            .get_ok()
    );
    let p_after: AgentResponse = engine.call(AgentRequest::new(
        "inspect.preview_image".to_string(),
        Some("id-grp".to_string()),
        json!({ "max_dim": 24 }),
    ));
    assert_eq!(p_after.get_result()["cache_hit"].as_bool(), Some(false));
    let v_create: AgentResponse = engine.call(AgentRequest::new(
        "video.create".to_string(),
        Some("vid-fx12".to_string()),
        json!({ "width": 32, "height": 24, "fps": 24.0 }),
    ));
    assert!(v_create.get_ok());
    let tid: u64 = v_create.get_result()["track_id"].as_u64().unwrap();
    let v_clip: AgentResponse = engine.call(AgentRequest::new(
        "video.add_clip".to_string(),
        Some("vid-fx12".to_string()),
        json!({
            "track_id": tid,
            "name": "FXClip",
            "kind": { "SolidColor": { "rgba": [0.6, 0.4, 0.2, 1.0] } },
            "start_sec": 0.0,
            "duration_sec": 2.0
        }),
    ));
    assert!(v_clip.get_ok());
    let cid: u64 = v_clip.get_result()["clip_id"].as_u64().unwrap();
    let all_12_effects: [Value; 12] = [
        json!({ "GaussianBlur": { "radius": 2.0 } }),
        json!({ "MotionBlur": { "angle_deg": 15.0, "distance_px": 4.0, "samples": 4 } }),
        json!({ "RadialBlur": { "center_x": 0.5, "center_y": 0.5, "strength": 0.1, "spin": false, "samples": 4 } }),
        json!({ "Bloom": { "threshold": 0.5, "radius": 4.0, "intensity": 0.3 } }),
        json!({ "Halation": { "threshold": 0.6, "radius": 4.0, "intensity": 0.25, "warmth": 0.7 } }),
        json!({ "Vignette": { "amount": 0.3, "midpoint": 0.5, "feather": 0.4, "roundness": 0.8 } }),
        json!({ "ChromaticAberration": { "strength": 0.02, "radial": true } }),
        json!({ "LensDistortion": { "k1": 0.05, "k2": 0.01, "zoom": 1.0 } }),
        json!({ "DropShadow": { "offset_x": 2.0, "offset_y": 2.0, "blur_radius": 2.0, "color": [0.0, 0.0, 0.0, 0.5] } }),
        json!({ "CornerPin": { "top_left": [0.0, 0.0], "top_right": [1.0, 0.0], "bottom_right": [1.0, 1.0], "bottom_left": [0.0, 1.0] } }),
        json!({ "Pixelate": { "size": 4 } }),
        json!({ "Glitch": { "amount": 0.2 } }),
    ];
    for fx in all_12_effects {
        let r: AgentResponse = engine.call(AgentRequest::new(
            "video.add_effect".to_string(),
            Some("vid-fx12".to_string()),
            json!({ "clip_id": cid, "effect": fx }),
        ));
        assert!(r.get_ok(), "effect failed: {:?}", r.error());
    }
    let all_12_transitions: [&str; 12] = [
        "Dissolve",
        "DipBlack",
        "DipWhite",
        "FeatheredWipe",
        "IrisCircle",
        "ClockWipe",
        "LumaMatte",
        "PushLeft",
        "PushRight",
        "PushUp",
        "PushDown",
        "WhipPan",
    ];
    for tr in all_12_transitions {
        let r: AgentResponse = engine.call(AgentRequest::new(
            "video.set_transition".to_string(),
            Some("vid-fx12".to_string()),
            json!({ "clip_id": cid, "transition_in": { "kind": tr, "duration_sec": 0.4 } }),
        ));
        assert!(r.get_ok(), "transition {tr} failed: {:?}", r.error());
    }
    let rf: AgentResponse = engine.call(AgentRequest::new(
        "video.render_frame".to_string(),
        Some("vid-fx12".to_string()),
        json!({ "time_sec": 0.5 }),
    ));
    assert!(rf.get_ok(), "{:?}", rf.error());
    assert!(
        engine
            .call(AgentRequest::new(
                "video.trim_clip".to_string(),
                Some("vid-fx12".to_string()),
                json!({ "clip_id": cid, "source_in_sec": 0.0, "source_out_sec": 4.0, "speed": 2.0 }),
            ))
            .get_ok()
    );
    let dur_before: f64 = engine
        .call(AgentRequest::new(
            "inspect.summary".to_string(),
            Some("vid-fx12".to_string()),
            json!({}),
        ))
        .get_result()["duration_sec"]
        .as_f64()
        .unwrap();
    let r_stab: AgentResponse = engine.call(AgentRequest::new(
        "video.add_effect".to_string(),
        Some("vid-fx12".to_string()),
        json!({ "clip_id": cid, "effect": { "Stabilizer": { "smooth_radius": 1, "search_radius": 4, "frame_count": 4, "apply": true } } }),
    ));
    assert!(r_stab.get_ok(), "{:?}", r_stab.error());
    let dur_after: f64 = engine
        .call(AgentRequest::new(
            "inspect.summary".to_string(),
            Some("vid-fx12".to_string()),
            json!({}),
        ))
        .get_result()["duration_sec"]
        .as_f64()
        .unwrap();
    assert!((dur_before - dur_after).abs() < 1.0e-6);
    let lock_img: Rgba32FImage = make_star_field_doc(32, 32, 0.0, 0.0);
    engine.attach_photo("lock-star".to_string(), Document::new(lock_img).unwrap());
    assert!(
        engine
            .call(AgentRequest::new(
                "layer.set_props".to_string(),
                Some("lock-star".to_string()),
                json!({ "lock_pixels": true }),
            ))
            .get_ok()
    );
    let r_locked_sl: AgentResponse = engine.call(AgentRequest::new(
        "astro.starless".to_string(),
        Some("lock-star".to_string()),
        json!({ "stars_session_id": "leaked-stars-must-not-exist" }),
    ));
    assert!(!r_locked_sl.get_ok());
    assert!(
        engine
            .photo_document("leaked-stars-must-not-exist")
            .is_none()
    );
    let dir: TempDir = tempdir().unwrap();
    let mut sb_cfg: AgentSandboxConfig = AgentSandboxConfig::default();
    sb_cfg.set_allowed_roots(Some(vec![dir.path().to_path_buf()]));
    let mut sb_eng: AgentEngine = AgentEngine::with_sandbox(sb_cfg);
    assert!(
        sb_eng
            .call(AgentRequest::new(
                "video.create".to_string(),
                Some("sb-vid".to_string()),
                json!({ "width": 32, "height": 24, "fps": 24.0 }),
            ))
            .get_ok()
    );
    assert!(
        !sb_eng
            .call(AgentRequest::new(
                "video.multicam_switch".to_string(),
                Some("sb-vid".to_string()),
                json!({
                    "name": "BadMC",
                    "start_sec": 0.0,
                    "duration_sec": 2.0,
                    "angles": [
                        { "name": "A", "kind": { "VideoFile": { "path": "/etc/hosts" } } },
                        { "name": "B", "kind": { "SolidColor": { "rgba": [0.1, 0.1, 0.1, 1.0] } } }
                    ]
                }),
            ))
            .get_ok()
    );
    assert!(
        !sb_eng
            .call(AgentRequest::new(
                "video.set_proxy".to_string(),
                Some("sb-vid".to_string()),
                json!({ "clip_id": 1, "proxy_path": "/etc/hosts" }),
            ))
            .get_ok()
    );
}
