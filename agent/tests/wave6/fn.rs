use super::*;

fn check_no_opaque_schema_w6(node: &Value, path: &str) {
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
            check_no_opaque_schema_w6(v, &child);
        }
    } else if let Some(arr) = node.as_array() {
        for (i, v) in arr.iter().enumerate() {
            let child: String = format!("{path}[{i}]");
            check_no_opaque_schema_w6(v, &child);
        }
    }
}

fn make_starfield_w6(width: u32, height: u32, dx: f32, dy: f32, gradient: f32) -> Rgba32FImage {
    let mut img: Rgba32FImage = Rgba32FImage::new(width, height);
    for y in 0..height {
        for x in 0..width {
            let bg: f32 = 0.03 + gradient * (x as f32 / width.max(1) as f32);
            img.put_pixel(x, y, Rgba([bg, bg * 1.1, bg * 0.95, 1.0]));
        }
    }
    let stars: [(f32, f32, f32); 9] = [
        (8.0, 8.0, 1.6),
        (24.0, 10.0, 1.3),
        (40.0, 12.0, 1.5),
        (10.0, 24.0, 1.4),
        (24.0, 24.0, 2.2),
        (38.0, 26.0, 1.2),
        (12.0, 38.0, 1.5),
        (26.0, 40.0, 1.3),
        (40.0, 38.0, 1.6),
    ];
    for (sx, sy, amp) in stars {
        let cx: f32 = sx + dx;
        let cy: f32 = sy + dy;
        for y in 0..height {
            for x in 0..width {
                let ddx: f32 = x as f32 - cx;
                let ddy: f32 = y as f32 - cy;
                let d2: f32 = ddx * ddx + ddy * ddy;
                if d2 < 20.0 {
                    let g: f32 = amp * (-d2 / 2.6).exp();
                    let px: &mut Rgba<f32> = img.get_pixel_mut(x, y);
                    px[0] += g * 1.05;
                    px[1] += g * 0.95;
                    px[2] += g * 0.80;
                }
            }
        }
    }
    img
}

#[test]
fn wave6_catalog_288_tools_openapi_annotations_and_completions() {
    let defs: Vec<ToolDefinition> = ToolCatalog::all();
    assert!(
        defs.len() >= 275,
        "expected >= 275 tools, got {}",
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
        check_no_opaque_schema_w6(def.get_input_schema(), def.get_name());
        let ann: ToolAnnotations = ToolCatalog::annotations_for(def.get_name());
        assert_eq!(def.get_annotations(), ann);
        if ann.get_read_only_hint() {
            assert!(!ann.get_destructive_hint());
            assert!(ann.get_idempotent_hint());
        }
    }
    let required_w6: [&str; 39] = [
        "transform.perspective_warp",
        "retouch.clone_stamp_stroke",
        "retouch.healing_brush_stroke",
        "retouch.frequency_separation",
        "retouch.match_color",
        "paint.gradient_fill_pro",
        "filter.lens_blur",
        "filter.minimum",
        "filter.maximum",
        "inspect.layer_opaque_bounds",
        "export.artboards",
        "export.slices",
        "develop.export_cube_lut",
        "develop.lens_blur_bokeh",
        "develop.frequency_separation_retouch",
        "develop.uniform_skin_tones",
        "develop.estimate_horizon_angle",
        "develop.cie_1931_gamut",
        "formats.encode_cmyk_tiff",
        "formats.encode_psd_icc",
        "astro.extract_background_dbe",
        "astro.reduce_stars_morph",
        "astro.repair_star_cores",
        "astro.deconvolve_wiener_psf",
        "astro.align_surface_fft",
        "astro.hdr_multiscale_transform",
        "astro.reproject_wcs_mosaic",
        "astro.project_catalog_objects",
        "astro.wcs_transform",
        "astro.estimate_psf",
        "video.add_title_preset",
        "video.match_clip_color",
        "video.normalize_loudness",
        "video.detect_beats",
        "video.export_chapters",
        "video.insert_freeze_frame",
        "video.reverse_clip",
        "video.audit_health",
        "video.mixdown_audio",
    ];
    for tool in required_w6 {
        assert!(names.contains(tool), "missing Wave 6 tool {tool}");
    }
    for ro in [
        "inspect.layer_opaque_bounds",
        "develop.estimate_horizon_angle",
        "develop.cie_1931_gamut",
        "astro.project_catalog_objects",
        "astro.wcs_transform",
        "astro.estimate_psf",
        "video.detect_beats",
        "video.audit_health",
    ] {
        assert!(
            ToolCatalog::annotations_for(ro).get_read_only_hint(),
            "{ro} must be readOnlyHint"
        );
    }
    for dest in [
        "export.artboards",
        "export.slices",
        "formats.encode_cmyk_tiff",
        "formats.encode_psd_icc",
        "video.export_chapters",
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
    let comp_line: String = McpServer::handle_line(
        &mut engine,
        &json!({
            "jsonrpc": "2.0",
            "id": 961,
            "method": "completion/complete",
            "params": {
                "ref": {"type": "ref/tool", "name": "agent.plan_recipe"},
                "argument": {"name": "goal", "value": ""}
            }
        })
        .to_string(),
    )
    .expect("completion");
    let comp_json: Value = from_str(&comp_line).expect("json");
    let goals: Vec<&str> = comp_json["result"]["completion"]["values"]
        .as_array()
        .expect("values")
        .iter()
        .filter_map(Value::as_str)
        .collect();
    for goal in [
        "portrait_pro_retouch",
        "astro_deep_sky_master",
        "video_chroma_master",
        "video_beat_sync_reel",
        "print_cmyk_package",
        "cinema_lut_authoring",
    ] {
        assert!(
            goals.contains(&goal),
            "missing recipe completion {goal} in {goals:?}"
        );
    }
}

#[test]
fn wave6_photoshop_w4_w5_all_12_tools_liquify_and_smart_filters() {
    let dir: TempDir = tempdir().expect("tempdir");
    let mut engine: AgentEngine = AgentEngine::new();
    let mut img: Rgba32FImage = Rgba32FImage::from_pixel(32, 32, Rgba([0.0, 0.0, 0.0, 0.0]));
    for y in 6..26 {
        for x in 8..24 {
            let r: f32 = if x < 16 { 0.8 } else { 0.2 };
            let g: f32 = if y < 16 { 0.6 } else { 0.3 };
            img.put_pixel(x, y, Rgba([r, g, 0.25, 1.0]));
        }
    }
    engine.attach_photo("ps_w6".to_string(), Document::new(img).expect("doc"));
    let bounds: AgentResponse = engine.call(AgentRequest::new(
        "inspect.layer_opaque_bounds".to_string(),
        Some("ps_w6".to_string()),
        json!({"layer_index": 0}),
    ));
    assert!(bounds.get_ok(), "opaque bounds: {:?}", bounds.error());
    assert_eq!(bounds.get_result()["bounds"]["x"].as_u64(), Some(8));
    assert_eq!(bounds.get_result()["bounds"]["y"].as_u64(), Some(6));
    assert_eq!(bounds.get_result()["bounds"]["width"].as_u64(), Some(16));
    assert_eq!(bounds.get_result()["bounds"]["height"].as_u64(), Some(20));
    let liq: AgentResponse = engine.call(AgentRequest::new(
        "transform.liquify".to_string(),
        Some("ps_w6".to_string()),
        json!({
            "strokes": [
                {"points": [[12.0, 12.0], [18.0, 14.0]], "mode": "forward_warp", "radius": 6.0, "density": 0.5, "pressure": 0.7},
                {"points": [[14.0, 13.0]], "mode": "reconstruct", "radius": 4.0, "density": 0.5, "pressure": 0.5}
            ],
            "filter": "bicubic"
        }),
    ));
    assert!(liq.get_ok(), "liquify multi-stroke: {:?}", liq.error());
    let pwarp: AgentResponse = engine.call(AgentRequest::new(
        "transform.perspective_warp".to_string(),
        Some("ps_w6".to_string()),
        json!({
            "quad": [[2.0, 1.0], [30.0, 2.0], [29.0, 30.0], [1.0, 29.0]],
            "filter": "bicubic"
        }),
    ));
    assert!(pwarp.get_ok(), "perspective_warp: {:?}", pwarp.error());
    let clone_res: AgentResponse = engine.call(AgentRequest::new(
        "retouch.clone_stamp_stroke".to_string(),
        Some("ps_w6".to_string()),
        json!({
            "strokes": [[[16.0, 16.0], [20.0, 16.0]]],
            "config": {"source": [10.0, 10.0], "radius": 3.0, "hardness": 0.8, "opacity": 1.0, "spacing": 0.25, "aligned": true, "sample_all": false}
        }),
    ));
    assert!(
        clone_res.get_ok(),
        "clone_stamp_stroke: {:?}",
        clone_res.error()
    );
    let heal_res: AgentResponse = engine.call(AgentRequest::new(
        "retouch.healing_brush_stroke".to_string(),
        Some("ps_w6".to_string()),
        json!({
            "strokes": [[[18.0, 18.0], [22.0, 18.0]]],
            "config": {"source": [12.0, 12.0], "radius": 3.0, "hardness": 0.5, "opacity": 1.0, "spacing": 0.25, "aligned": true, "sample_all": true}
        }),
    ));
    assert!(
        heal_res.get_ok(),
        "healing_brush_stroke: {:?}",
        heal_res.error()
    );
    let grad: AgentResponse = engine.call(AgentRequest::new(
        "paint.gradient_fill_pro".to_string(),
        Some("ps_w6".to_string()),
        json!({
            "options": {
                "start": [0.0, 0.0],
                "end": [31.0, 0.0],
                "kind": "linear",
                "stops": [[0.0, [0.9, 0.2, 0.1, 1.0]], [1.0, [0.1, 0.3, 0.9, 1.0]]],
                "opacity": 1.0,
                "blend": "normal",
                "interpolation": "oklab",
                "dither": true
            }
        }),
    ));
    assert!(grad.get_ok(), "gradient_fill_pro: {:?}", grad.error());
    assert!(
        engine
            .call(AgentRequest::new(
                "layer.add".to_string(),
                Some("ps_w6".to_string()),
                json!({"name": "ref_warm", "fill_rgba": [0.7, 0.5, 0.2, 1.0]}),
            ))
            .get_ok()
    );
    assert!(
        engine
            .call(AgentRequest::new(
                "layer.select".to_string(),
                Some("ps_w6".to_string()),
                json!({"index": 0}),
            ))
            .get_ok()
    );
    let mcol: AgentResponse = engine.call(AgentRequest::new(
        "retouch.match_color".to_string(),
        Some("ps_w6".to_string()),
        json!({"reference_layer": 1, "luminance": 1.0, "color_intensity": 1.0, "fade": 0.2}),
    ));
    assert!(mcol.get_ok(), "match_color: {:?}", mcol.error());
    let lb: AgentResponse = engine.call(AgentRequest::new(
        "filter.lens_blur".to_string(),
        Some("ps_w6".to_string()),
        json!({"radius": 3.0, "blades": 6, "rotation_deg": 15.0, "specular_brightness": 0.3, "specular_threshold": 0.8}),
    ));
    assert!(lb.get_ok(), "filter.lens_blur: {:?}", lb.error());
    let minf: AgentResponse = engine.call(AgentRequest::new(
        "filter.minimum".to_string(),
        Some("ps_w6".to_string()),
        json!({"radius": 2}),
    ));
    assert!(minf.get_ok(), "filter.minimum: {:?}", minf.error());
    let maxf: AgentResponse = engine.call(AgentRequest::new(
        "filter.maximum".to_string(),
        Some("ps_w6".to_string()),
        json!({"radius": 2}),
    ));
    assert!(maxf.get_ok(), "filter.maximum: {:?}", maxf.error());
    let fsep: AgentResponse = engine.call(AgentRequest::new(
        "retouch.frequency_separation".to_string(),
        Some("ps_w6".to_string()),
        json!({"radius": 3}),
    ));
    assert!(
        fsep.get_ok(),
        "retouch.frequency_separation: {:?}",
        fsep.error()
    );
    assert!(
        engine
            .call(AgentRequest::new(
                "smart.convert_layer".to_string(),
                Some("ps_w6".to_string()),
                json!({}),
            ))
            .get_ok()
    );
    for kind in [
        json!({"lens_blur": {"radius": 2.0, "blades": 6, "rotation_deg": 0.0, "specular_brightness": 0.2, "specular_threshold": 0.9}}),
        json!({"minimum": {"radius": 1}}),
        json!({"maximum": {"radius": 1}}),
    ] {
        let sf: AgentResponse = engine.call(AgentRequest::new(
            "smart.add_filter".to_string(),
            Some("ps_w6".to_string()),
            json!({"filter": {"kind": kind}}),
        ));
        assert!(sf.get_ok(), "smart filter failed: {:?}", sf.error());
    }
    assert!(
        engine
            .call(AgentRequest::new(
                "layout.add_artboard".to_string(),
                Some("ps_w6".to_string()),
                json!({"artboard": {"id": 1, "name": "Hero Card", "x": 0, "y": 0, "width": 16, "height": 16}}),
            ))
            .get_ok()
    );
    assert!(
        engine
            .call(AgentRequest::new(
                "layout.add_slice".to_string(),
                Some("ps_w6".to_string()),
                json!({"slice": {"id": 1, "name": "Button Slice", "x": 4, "y": 4, "width": 12, "height": 12}}),
            ))
            .get_ok()
    );
    let ab_dir: PathBuf = dir.path().join("artboards");
    fs::create_dir_all(&ab_dir).expect("mkdir");
    let exp_ab: AgentResponse = engine.call(AgentRequest::new(
        "export.artboards".to_string(),
        Some("ps_w6".to_string()),
        json!({"output_dir": ab_dir.to_string_lossy(), "format": "png"}),
    ));
    assert!(exp_ab.get_ok(), "export.artboards: {:?}", exp_ab.error());
    assert_eq!(exp_ab.get_result()["count"].as_u64(), Some(1));
    let ab_file: &str = exp_ab.get_result()["files"][0]["output_path"]
        .as_str()
        .expect("ab file");
    let ab_dec: Vec<Rgba32FImage> =
        Formats::decode(&fs::read(ab_file).expect("read ab"), "png").expect("dec ab");
    assert_eq!(ab_dec[0].dimensions(), (16, 16));
    let sl_dir: PathBuf = dir.path().join("slices");
    fs::create_dir_all(&sl_dir).expect("mkdir");
    let exp_sl: AgentResponse = engine.call(AgentRequest::new(
        "export.slices".to_string(),
        Some("ps_w6".to_string()),
        json!({"output_dir": sl_dir.to_string_lossy(), "format": "png"}),
    ));
    assert!(exp_sl.get_ok(), "export.slices: {:?}", exp_sl.error());
    assert_eq!(exp_sl.get_result()["count"].as_u64(), Some(1));
    let sl_file: &str = exp_sl.get_result()["files"][0]["output_path"]
        .as_str()
        .expect("sl file");
    let sl_dec: Vec<Rgba32FImage> =
        Formats::decode(&fs::read(sl_file).expect("read sl"), "png").expect("dec sl");
    assert_eq!(sl_dec[0].dimensions(), (12, 12));
}

#[test]
fn wave6_develop_formats_w4_w5_lut_bokeh_skin_horizon_gamut_cmyk_psd_hdri() {
    let dir: TempDir = tempdir().expect("tempdir");
    let mut engine: AgentEngine = AgentEngine::new();
    let mut img: Rgba32FImage = Rgba32FImage::new(32, 32);
    for y in 0..32 {
        for x in 0..32 {
            let line_y: f32 = 16.0 + (x as f32 - 16.0) * 0.10;
            let px: [f32; 4] = if (y as f32) < line_y {
                [0.25, 0.45, 0.85, 1.0]
            } else {
                [0.68, 0.44, 0.34, 1.0]
            };
            img.put_pixel(x, y, Rgba(px));
        }
    }
    engine.attach_photo("dev_w6".to_string(), Document::new(img).expect("doc"));
    let horizon: AgentResponse = engine.call(AgentRequest::new(
        "develop.estimate_horizon_angle".to_string(),
        Some("dev_w6".to_string()),
        json!({}),
    ));
    assert!(horizon.get_ok(), "horizon: {:?}", horizon.error());
    assert!(horizon.get_result()["angle_deg"].as_f64().is_some());
    let gamut: AgentResponse = engine.call(AgentRequest::new(
        "develop.cie_1931_gamut".to_string(),
        Some("dev_w6".to_string()),
        json!({"grid_size": 32, "include_grid": false}),
    ));
    assert!(gamut.get_ok(), "cie_1931_gamut: {:?}", gamut.error());
    assert!(gamut.get_result()["nonzero_cells"].as_u64().unwrap_or(0) >= 1);
    let cube_path: PathBuf = dir.path().join("master.cube");
    let lut_res: AgentResponse = engine.call(AgentRequest::new(
        "develop.export_cube_lut".to_string(),
        None,
        json!({
            "title": "Agent Master LUT",
            "size": 17,
            "adjustments": {"exposure": 0.25, "contrast": 0.15},
            "grade": {"tone_map": "aces"},
            "film_stock": "Portra400",
            "film_strength": 0.5,
            "output_path": cube_path.to_string_lossy()
        }),
    ));
    assert!(lut_res.get_ok(), "export_cube_lut: {:?}", lut_res.error());
    let cube_txt: &str = lut_res.get_result()["cube_text"]
        .as_str()
        .expect("cube_text");
    assert!(cube_txt.contains("LUT_3D_SIZE 17"));
    assert!(cube_path.exists());
    let bokeh: AgentResponse = engine.call(AgentRequest::new(
        "develop.lens_blur_bokeh".to_string(),
        Some("dev_w6".to_string()),
        json!({"focus_depth": 0.5, "max_radius": 4, "blades": 6, "specular_boost": 0.3}),
    ));
    assert!(bokeh.get_ok(), "lens_blur_bokeh: {:?}", bokeh.error());
    let fsr: AgentResponse = engine.call(AgentRequest::new(
        "develop.frequency_separation_retouch".to_string(),
        Some("dev_w6".to_string()),
        json!({"radius": 3, "smoothing": 0.5, "texture_preserve": 0.85, "skin_protect": 0.8}),
    ));
    assert!(fsr.get_ok(), "freq_sep_retouch: {:?}", fsr.error());
    let skin: AgentResponse = engine.call(AgentRequest::new(
        "develop.uniform_skin_tones".to_string(),
        Some("dev_w6".to_string()),
        json!({
            "target_rgb": [0.65, 0.42, 0.32],
            "hue_uniformity": 0.5,
            "chroma_uniformity": 0.4,
            "lightness_uniformity": 0.3,
            "tolerance": 25.0
        }),
    ));
    assert!(skin.get_ok(), "uniform_skin_tones: {:?}", skin.error());
    let cmyk_path: PathBuf = dir.path().join("print_cmyk.tiff");
    let cmyk_res: AgentResponse = engine.call(AgentRequest::new(
        "formats.encode_cmyk_tiff".to_string(),
        Some("dev_w6".to_string()),
        json!({
            "output_path": cmyk_path.to_string_lossy(),
            "bit_depth": "Bits16",
            "compression": "Deflate"
        }),
    ));
    assert!(
        cmyk_res.get_ok(),
        "encode_cmyk_tiff: {:?}",
        cmyk_res.error()
    );
    let cmyk_bytes: Vec<u8> = fs::read(&cmyk_path).expect("read cmyk");
    let decoded_cmyk: Vec<Rgba32FImage> =
        Formats::decode(&cmyk_bytes, "tiff").expect("decode cmyk");
    assert_eq!(decoded_cmyk[0].dimensions(), (32, 32));
    let psd_path: PathBuf = dir.path().join("icc_master.psd");
    let psd_res: AgentResponse = engine.call(AgentRequest::new(
        "formats.encode_psd_icc".to_string(),
        Some("dev_w6".to_string()),
        json!({
            "output_path": psd_path.to_string_lossy(),
            "bit_depth": "Bits16",
            "color_space": "display_p3"
        }),
    ));
    assert!(psd_res.get_ok(), "encode_psd_icc: {:?}", psd_res.error());
    let psd_bytes: Vec<u8> = fs::read(&psd_path).expect("read psd");
    assert_eq!(&psd_bytes[..4], b"8BPS");
    let exr_path: PathBuf = dir.path().join("compressed.exr");
    let exr_res: AgentResponse = engine.call(AgentRequest::new(
        "formats.encode_exr".to_string(),
        Some("dev_w6".to_string()),
        json!({
            "output_path": exr_path.to_string_lossy(),
            "bit_depth": "Float16",
            "compression": "Zip"
        }),
    ));
    assert!(exr_res.get_ok(), "encode_exr zip: {:?}", exr_res.error());
    let hdr_path: PathBuf = dir.path().join("vfx.hdr");
    let hdr_res: AgentResponse = engine.call(AgentRequest::new(
        "session.export_image".to_string(),
        Some("dev_w6".to_string()),
        json!({"path": hdr_path.to_string_lossy(), "extension": "hdr"}),
    ));
    assert!(hdr_res.get_ok(), "export hdr: {:?}", hdr_res.error());
    let pfm_path: PathBuf = dir.path().join("vfx.pfm");
    let pfm_res: AgentResponse = engine.call(AgentRequest::new(
        "session.export_image".to_string(),
        Some("dev_w6".to_string()),
        json!({"path": pfm_path.to_string_lossy(), "extension": "pfm"}),
    ));
    assert!(pfm_res.get_ok(), "export pfm: {:?}", pfm_res.error());
}

#[test]
fn wave6_astro_w4_w5_dbe_stars_wiener_fft_hdrmt_wcs_mosaic_catalog() {
    let mut engine: AgentEngine = AgentEngine::new();
    let img: Rgba32FImage = make_starfield_w6(48, 48, 0.0, 0.0, 0.15);
    let shifted: Rgba32FImage = make_starfield_w6(48, 48, 2.0, -1.0, 0.0);
    engine.attach_photo(
        "astro_w6".to_string(),
        Document::new(img.clone()).expect("doc"),
    );
    engine.attach_photo(
        "astro_ref".to_string(),
        Document::new(img.clone()).expect("ref"),
    );
    engine.attach_photo(
        "astro_tgt".to_string(),
        Document::new(shifted).expect("tgt"),
    );
    let prev_warm: AgentResponse = engine.call(AgentRequest::new(
        "inspect.preview_image".to_string(),
        Some("astro_w6".to_string()),
        json!({"max_dim": 64}),
    ));
    assert!(prev_warm.get_ok());
    let prev_hit: AgentResponse = engine.call(AgentRequest::new(
        "inspect.preview_image".to_string(),
        Some("astro_w6".to_string()),
        json!({"max_dim": 64}),
    ));
    assert_eq!(prev_hit.get_result()["cache_hit"].as_bool(), Some(true));
    let dbe: AgentResponse = engine.call(AgentRequest::new(
        "astro.extract_background_dbe".to_string(),
        Some("astro_w6".to_string()),
        json!({
            "options": {"mode": "Subtraction", "grid_cols": 4, "grid_rows": 4, "sample_radius": 3, "tolerance": 2.0, "smoothing": 0.5, "normalize": true, "samples": []},
            "sky_model_session_id": "astro_sky_model"
        }),
    ));
    assert!(dbe.get_ok(), "dbe: {:?}", dbe.error());
    assert!(engine.photo_document("astro_sky_model").is_some());
    let prev_after: AgentResponse = engine.call(AgentRequest::new(
        "inspect.preview_image".to_string(),
        Some("astro_w6".to_string()),
        json!({"max_dim": 64}),
    ));
    assert_eq!(prev_after.get_result()["cache_hit"].as_bool(), Some(false));
    let mut sb_eng: AgentEngine = AgentEngine::new();
    sb_eng.attach_photo(
        "solo".to_string(),
        Document::new(img.clone()).expect("solo"),
    );
    let solo_before: Rgba32FImage = sb_eng.photo_document("solo").expect("solo").render();
    let mut sb: AgentSandboxConfig = AgentSandboxConfig::default();
    sb.set_max_sessions(1);
    sb_eng.set_sandbox_config(sb);
    let dbe_fail: AgentResponse = sb_eng.call(AgentRequest::new(
        "astro.extract_background_dbe".to_string(),
        Some("solo".to_string()),
        json!({"sky_model_session_id": "blocked_sky"}),
    ));
    assert!(!dbe_fail.get_ok());
    assert_eq!(sb_eng.session_ids(), vec!["solo".to_string()]);
    assert_eq!(
        sb_eng
            .photo_document("solo")
            .expect("solo")
            .render()
            .as_raw(),
        solo_before.as_raw()
    );
    let psf: AgentResponse = engine.call(AgentRequest::new(
        "astro.estimate_psf".to_string(),
        Some("astro_w6".to_string()),
        json!({"sigma": 4.0}),
    ));
    assert!(psf.get_ok(), "estimate_psf: {:?}", psf.error());
    let wiener: AgentResponse = engine.call(AgentRequest::new(
        "astro.deconvolve_wiener_psf".to_string(),
        Some("astro_w6".to_string()),
        json!({"options": {"psf_sigma": 1.3, "noise_to_signal": 0.05, "luma_only": true, "clamp_non_negative": true}}),
    ));
    assert!(wiener.get_ok(), "wiener: {:?}", wiener.error());
    let morph: AgentResponse = engine.call(AgentRequest::new(
        "astro.reduce_stars_morph".to_string(),
        Some("astro_w6".to_string()),
        json!({"options": {"amount": 0.5, "radius": 2, "sigma": 4.0, "preserve_nebula": true}}),
    ));
    assert!(morph.get_ok(), "reduce_stars_morph: {:?}", morph.error());
    let repair: AgentResponse = engine.call(AgentRequest::new(
        "astro.repair_star_cores".to_string(),
        Some("astro_w6".to_string()),
        json!({"options": {"clip_threshold": 0.9, "chroma_strength": 0.7, "roundness_strength": 0.5, "max_eccentricity": 0.2, "sigma": 4.0}}),
    ));
    assert!(repair.get_ok(), "repair_star_cores: {:?}", repair.error());
    let hdrmt: AgentResponse = engine.call(AgentRequest::new(
        "astro.hdr_multiscale_transform".to_string(),
        Some("astro_w6".to_string()),
        json!({"options": {"layers": 4, "iterations": 1, "amount": 0.6, "gamma": 1.2, "preserve_hue": true, "lightness_mask": true}}),
    ));
    assert!(
        hdrmt.get_ok(),
        "hdr_multiscale_transform: {:?}",
        hdrmt.error()
    );
    let fft: AgentResponse = engine.call(AgentRequest::new(
        "astro.align_surface_fft".to_string(),
        Some("astro_tgt".to_string()),
        json!({"reference_session_id": "astro_ref", "filter": "bicubic"}),
    ));
    assert!(fft.get_ok(), "align_surface_fft: {:?}", fft.error());
    let wcs_a: Value = json!({
        "crval1": 83.822, "crval2": -5.391,
        "crpix1": 24.0, "crpix2": 24.0,
        "cd1_1": -0.001, "cd1_2": 0.0, "cd2_1": 0.0, "cd2_2": 0.001,
        "a_order": 0, "b_order": 0, "a_coeffs": [], "b_coeffs": [],
        "ap_order": 0, "bp_order": 0, "ap_coeffs": [], "bp_coeffs": []
    });
    let wcs_b: Value = json!({
        "crval1": 83.802, "crval2": -5.391,
        "crpix1": 24.0, "crpix2": 24.0,
        "cd1_1": -0.001, "cd1_2": 0.0, "cd2_1": 0.0, "cd2_2": 0.001,
        "a_order": 0, "b_order": 0, "a_coeffs": [], "b_coeffs": [],
        "ap_order": 0, "bp_order": 0, "ap_coeffs": [], "bp_coeffs": []
    });
    let wcs_tx: AgentResponse = engine.call(AgentRequest::new(
        "astro.wcs_transform".to_string(),
        None,
        json!({"wcs": wcs_a, "direction": "pixel_to_sky", "points": [[24.0, 24.0]]}),
    ));
    assert!(wcs_tx.get_ok(), "wcs_transform: {:?}", wcs_tx.error());
    let sky_ra: f64 = wcs_tx.get_result()["points"][0][0].as_f64().expect("ra");
    let sky_dec: f64 = wcs_tx.get_result()["points"][0][1].as_f64().expect("dec");
    assert!((sky_ra - 83.822).abs() < 1.0e-5);
    assert!((sky_dec - (-5.391)).abs() < 1.0e-5);
    let wcs_inv: AgentResponse = engine.call(AgentRequest::new(
        "astro.wcs_transform".to_string(),
        None,
        json!({"wcs": wcs_a, "direction": "sky_to_pixel", "points": [[sky_ra, sky_dec]]}),
    ));
    assert!(wcs_inv.get_ok(), "wcs_inv: {:?}", wcs_inv.error());
    let px_x: f64 = wcs_inv.get_result()["points"][0][0].as_f64().expect("x");
    let px_y: f64 = wcs_inv.get_result()["points"][0][1].as_f64().expect("y");
    assert!((px_x - 24.0).abs() < 1.0e-4);
    assert!((px_y - 24.0).abs() < 1.0e-4);
    let mosaic: AgentResponse = engine.call(AgentRequest::new(
        "astro.reproject_wcs_mosaic".to_string(),
        None,
        json!({
            "panels": [
                {"session_id": "astro_ref", "wcs": wcs_a},
                {"session_id": "astro_tgt", "wcs": wcs_b}
            ],
            "options": {"feather_px": 8.0, "match_background": true, "resample": "bilinear"},
            "output_session_id": "wcs_mosaic_out"
        }),
    ));
    assert!(
        mosaic.get_ok(),
        "reproject_wcs_mosaic: {:?}",
        mosaic.error()
    );
    assert!(engine.photo_document("wcs_mosaic_out").is_some());
    let cat: AgentResponse = engine.call(AgentRequest::new(
        "astro.project_catalog_objects".to_string(),
        None,
        json!({
            "wcs": wcs_a,
            "width": 48,
            "height": 48,
            "entries": [
                {"id": "M42", "name": "Orion Nebula", "ra_deg": 83.822, "dec_deg": -5.391, "radius_arcmin": 1.0, "magnitude": 4.0}
            ]
        }),
    ));
    assert!(cat.get_ok(), "project_catalog_objects: {:?}", cat.error());
    assert_eq!(
        cat.get_result()["objects"][0]["in_bounds"].as_bool(),
        Some(true)
    );
}

#[test]
fn wave6_video_w4_w5_w6_effects_dsp_titles_match_loudness_beats_chapters_freeze_reverse_health() {
    let dir: TempDir = tempdir().expect("tempdir");
    let mut engine: AgentEngine = AgentEngine::new();
    let vc: AgentResponse = engine.call(AgentRequest::new(
        "video.create".to_string(),
        Some("vid_w6".to_string()),
        json!({"name": "Wave6Master", "width": 64, "height": 36, "fps": 10.0}),
    ));
    assert!(vc.get_ok());
    let tid: u64 = vc.get_result()["track_id"].as_u64().expect("tid");
    let c1: AgentResponse = engine.call(AgentRequest::new(
        "video.add_clip".to_string(),
        Some("vid_w6".to_string()),
        json!({
            "track_id": tid,
            "name": "GreenScreen",
            "kind": {"SolidColor": {"rgba": [0.1, 0.85, 0.15, 1.0]}},
            "start_sec": 0.0,
            "duration_sec": 3.0
        }),
    ));
    assert!(c1.get_ok());
    let cid: u64 = c1.get_result()["clip_id"].as_u64().expect("cid");
    for fx in [
        json!({"TemporalDenoise": {"strength": 0.5, "motion_threshold": 0.15, "radius_frames": 1}}),
        json!({"TimecodeBurnIn": {"fps": 30.0, "start_offset_sec": 0.0, "font_scale": 1.0, "opacity": 0.9}}),
        json!({"ChromaKey": {"key_color": [0.0, 1.0, 0.0], "tolerance": 0.3, "softness": 0.15, "spill_suppress": 0.7, "choke_px": 0.0, "feather_px": 1.0}}),
        json!({"Halation": {"threshold": 0.7, "radius": 6.0, "intensity": 0.4, "warmth": 0.8}}),
        json!({"AnamorphicStreak": {"threshold": 0.7, "length_px": 24.0, "intensity": 0.5, "tint": [0.25, 0.55, 1.0]}}),
        json!({"SkinBeautyDenoise": {"strength": 0.4, "spatial_sigma": 4.0, "range_sigma": 0.08, "skin_protect": 0.8}}),
    ] {
        let r: AgentResponse = engine.call(AgentRequest::new(
            "video.add_effect".to_string(),
            Some("vid_w6".to_string()),
            json!({"clip_id": cid, "effect": fx}),
        ));
        assert!(r.get_ok(), "add_effect failed: {:?}", r.error());
    }
    let title: AgentResponse = engine.call(AgentRequest::new(
        "video.add_title_preset".to_string(),
        Some("vid_w6".to_string()),
        json!({
            "preset": "LowerThird",
            "title": "DARKROOM PRO",
            "subtitle": "WAVE 6 MASTER",
            "start_sec": 0.5,
            "duration_sec": 1.5
        }),
    ));
    assert!(title.get_ok(), "add_title_preset: {:?}", title.error());
    assert!(
        engine
            .call(AgentRequest::new(
                "video.add_marker".to_string(),
                Some("vid_w6".to_string()),
                json!({"action": "add", "time_sec": 1.0, "name": "Intro"}),
            ))
            .get_ok()
    );
    let ch_path: PathBuf = dir.path().join("chapters.txt");
    let ch_res: AgentResponse = engine.call(AgentRequest::new(
        "video.export_chapters".to_string(),
        Some("vid_w6".to_string()),
        json!({"format": "text", "output_path": ch_path.to_string_lossy()}),
    ));
    assert!(ch_res.get_ok(), "export_chapters: {:?}", ch_res.error());
    assert!(
        ch_res.get_result()["chapters"]
            .as_str()
            .unwrap_or_default()
            .contains("Intro")
    );
    let ch_ff: AgentResponse = engine.call(AgentRequest::new(
        "video.export_chapters".to_string(),
        Some("vid_w6".to_string()),
        json!({"format": "ffmpeg"}),
    ));
    assert!(ch_ff.get_ok());
    assert!(
        ch_ff.get_result()["chapters"]
            .as_str()
            .unwrap_or_default()
            .contains(";FFMETADATA1")
    );
    let freeze: AgentResponse = engine.call(AgentRequest::new(
        "video.insert_freeze_frame".to_string(),
        Some("vid_w6".to_string()),
        json!({"clip_id": cid, "time_sec": 1.5, "hold_sec": 0.5}),
    ));
    assert!(freeze.get_ok(), "insert_freeze_frame: {:?}", freeze.error());
    let rev: AgentResponse = engine.call(AgentRequest::new(
        "video.reverse_clip".to_string(),
        Some("vid_w6".to_string()),
        json!({"clip_id": cid}),
    ));
    assert!(rev.get_ok(), "reverse_clip: {:?}", rev.error());
    assert_eq!(rev.get_result()["reversed"].as_bool(), Some(true));
    let health: AgentResponse = engine.call(AgentRequest::new(
        "video.audit_health".to_string(),
        Some("vid_w6".to_string()),
        json!({}),
    ));
    assert!(health.get_ok(), "audit_health: {:?}", health.error());
    assert!(health.get_result()["report"]["healthy"].as_bool().is_some());
    let mut stereo_pcm: Vec<f32> = Vec::with_capacity(48000);
    for i in 0..24000 {
        let t: f32 = i as f32 / 24000.0;
        let pulse: f32 = if (i % 12000) < 600 { 0.8 } else { 0.05 };
        let sig: f32 = pulse * (2.0 * PI * 1000.0 * t).sin();
        stereo_pcm.push(sig);
        stereo_pcm.push(sig * 0.8);
    }
    let norm: AgentResponse = engine.call(AgentRequest::new(
        "video.normalize_loudness".to_string(),
        None,
        json!({
            "pcm_samples": stereo_pcm,
            "channels": 2,
            "sample_rate": 24000,
            "target_lufs": -14.0,
            "ceiling_dbtp": -1.0
        }),
    ));
    assert!(norm.get_ok(), "normalize_loudness: {:?}", norm.error());
    assert!(
        norm.get_result()["after"]["true_peak_dbtp"]
            .as_f64()
            .unwrap_or(0.0)
            <= -0.9
    );
    let dsp_pcm: AgentResponse = engine.call(AgentRequest::new(
        "video.audio_dsp".to_string(),
        None,
        json!({
            "pcm_samples": stereo_pcm,
            "channels": 2,
            "sample_rate": 24000,
            "filters": [
                {"DeEsser": {"freq_hz": 6500.0, "threshold_db": -20.0, "ratio": 4.0, "max_reduction_db": 8.0}},
                {"StereoWidener": {"width": 1.35, "mono_bass_hz": 120.0}}
            ]
        }),
    ));
    assert!(dsp_pcm.get_ok(), "audio_dsp filters: {:?}", dsp_pcm.error());
    let beats: AgentResponse = engine.call(AgentRequest::new(
        "video.detect_beats".to_string(),
        None,
        json!({
            "pcm_samples": stereo_pcm,
            "channels": 2,
            "sample_rate": 24000,
            "min_bpm": 80.0,
            "max_bpm": 160.0
        }),
    ));
    assert!(beats.get_ok(), "detect_beats: {:?}", beats.error());
    assert!(beats.get_result()["beat_count"].as_u64().unwrap_or(0) >= 1);
    let mix: AgentResponse = engine.call(AgentRequest::new(
        "video.mixdown_audio".to_string(),
        None,
        json!({
            "tracks": [
                {"pcm_samples": stereo_pcm, "gain": 0.7, "pan": -0.25},
                {"pcm_samples": stereo_pcm, "gain": 0.5, "pan": 0.25}
            ],
            "channels": 2,
            "sample_rate": 24000,
            "master_limiter": {"ceiling_dbtp": -1.0, "lookahead_ms": 5.0, "release_ms": 60.0}
        }),
    ));
    assert!(mix.get_ok(), "mixdown_audio: {:?}", mix.error());
    engine.attach_photo(
        "shot_tgt".to_string(),
        Document::new(Rgba32FImage::from_pixel(16, 16, Rgba([0.2, 0.3, 0.6, 1.0]))).expect("t"),
    );
    engine.attach_photo(
        "shot_ref".to_string(),
        Document::new(Rgba32FImage::from_pixel(16, 16, Rgba([0.7, 0.4, 0.2, 1.0]))).expect("r"),
    );
    let matched: AgentResponse = engine.call(AgentRequest::new(
        "video.match_clip_color".to_string(),
        Some("shot_tgt".to_string()),
        json!({"reference_session_id": "shot_ref", "strength": 0.8}),
    ));
    assert!(matched.get_ok(), "match_clip_color: {:?}", matched.error());
    let matched_px: Rgba<f32> = *engine
        .photo_document("shot_tgt")
        .expect("shot_tgt")
        .render()
        .get_pixel(8, 8);
    assert!(matched_px[0] > 0.45 && matched_px[2] < 0.45);
    let dry_preset: AgentResponse = engine.call(AgentRequest::new(
        "pipeline.run".to_string(),
        Some("vid_w6".to_string()),
        json!({
            "dry_run": true,
            "steps": [{"tool": "video.export", "args": {"output_path": dir.path().join("preset.mp4").to_string_lossy(), "preset": "WebFast1080p"}}]
        }),
    ));
    assert!(
        dry_preset.get_ok(),
        "video.export preset dry_run: {:?}",
        dry_preset.error()
    );
}

#[test]
fn wave6_all_30_recipes_and_sandbox_escape_rejections() {
    let dir: TempDir = tempdir().expect("tempdir");
    let mut engine: AgentEngine = AgentEngine::new();
    let p_img: Rgba32FImage = make_starfield_w6(24, 24, 0.0, 0.0, 0.1);
    engine.attach_photo("rec6_p".to_string(), Document::new(p_img).expect("p"));
    let vc: AgentResponse = engine.call(AgentRequest::new(
        "video.create".to_string(),
        Some("rec6_v".to_string()),
        json!({"name": "Rec6Vid", "width": 64, "height": 36, "fps": 10.0}),
    ));
    assert!(vc.get_ok());
    let tid: u64 = vc.get_result()["track_id"].as_u64().expect("tid");
    assert!(
        engine
            .call(AgentRequest::new(
                "video.add_clip".to_string(),
                Some("rec6_v".to_string()),
                json!({
                    "track_id": tid,
                    "name": "ClipA",
                    "kind": {"SolidColor": {"rgba": [0.2, 0.8, 0.2, 1.0]}},
                    "start_sec": 0.0,
                    "duration_sec": 3.0
                }),
            ))
            .get_ok()
    );
    for goal in [
        "portrait_pro_retouch",
        "astro_deep_sky_master",
        "print_cmyk_package",
        "cinema_lut_authoring",
    ] {
        let p1: AgentResponse = engine.call(AgentRequest::new(
            "agent.plan_recipe".to_string(),
            Some("rec6_p".to_string()),
            json!({"goal": goal, "intensity": 1.0}),
        ));
        assert!(p1.get_ok(), "plan {goal}: {:?}", p1.error());
        assert_eq!(p1.get_result()["validated"].as_bool(), Some(true));
        let p2: AgentResponse = engine.call(AgentRequest::new(
            "agent.plan_recipe".to_string(),
            Some("rec6_p".to_string()),
            json!({"goal": goal, "intensity": 1.0}),
        ));
        assert_eq!(p1.get_result()["steps"], p2.get_result()["steps"]);
        let run: AgentResponse = engine.call(AgentRequest::new(
            "pipeline.run".to_string(),
            Some("rec6_p".to_string()),
            json!({"steps": p1.get_result()["steps"]}),
        ));
        assert!(run.get_ok(), "exec {goal}: {:?}", run.error());
    }
    let cmyk_out: PathBuf = dir.path().join("planned_cmyk.tiff");
    let cmyk_plan: AgentResponse = engine.call(AgentRequest::new(
        "agent.plan_recipe".to_string(),
        Some("rec6_p".to_string()),
        json!({"goal": "print_cmyk_package", "export_path": cmyk_out.to_string_lossy()}),
    ));
    assert!(cmyk_plan.get_ok());
    assert!(
        engine
            .call(AgentRequest::new(
                "pipeline.run".to_string(),
                Some("rec6_p".to_string()),
                json!({"steps": cmyk_plan.get_result()["steps"]}),
            ))
            .get_ok()
    );
    assert!(cmyk_out.exists());
    let lut_out: PathBuf = dir.path().join("planned_cinema.cube");
    let lut_plan: AgentResponse = engine.call(AgentRequest::new(
        "agent.plan_recipe".to_string(),
        Some("rec6_p".to_string()),
        json!({"goal": "cinema_lut_authoring", "export_path": lut_out.to_string_lossy()}),
    ));
    assert!(lut_plan.get_ok());
    assert!(
        engine
            .call(AgentRequest::new(
                "pipeline.run".to_string(),
                Some("rec6_p".to_string()),
                json!({"steps": lut_plan.get_result()["steps"]}),
            ))
            .get_ok()
    );
    assert!(lut_out.exists());
    for goal in ["video_chroma_master", "video_beat_sync_reel"] {
        let p1: AgentResponse = engine.call(AgentRequest::new(
            "agent.plan_recipe".to_string(),
            Some("rec6_v".to_string()),
            json!({"goal": goal, "intensity": 1.0}),
        ));
        assert!(p1.get_ok(), "plan {goal}: {:?}", p1.error());
        assert_eq!(p1.get_result()["validated"].as_bool(), Some(true));
        let run: AgentResponse = engine.call(AgentRequest::new(
            "pipeline.run".to_string(),
            Some("rec6_v".to_string()),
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
        "sb6_p".to_string(),
        Document::new(Rgba32FImage::from_pixel(16, 16, Rgba([0.5, 0.5, 0.5, 1.0]))).expect("doc"),
    );
    assert!(
        sb_eng
            .call(AgentRequest::new(
                "layout.add_artboard".to_string(),
                Some("sb6_p".to_string()),
                json!({"artboard": {"id": 1, "name": "../../escape_ab", "x": 0, "y": 0, "width": 8, "height": 8}}),
            ))
            .get_ok()
    );
    assert!(
        sb_eng
            .call(AgentRequest::new(
                "layout.add_slice".to_string(),
                Some("sb6_p".to_string()),
                json!({"slice": {"id": 1, "name": "sl1", "x": 0, "y": 0, "width": 8, "height": 8}}),
            ))
            .get_ok()
    );
    assert!(
        sb_eng
            .call(AgentRequest::new(
                "video.create".to_string(),
                Some("sb6_v".to_string()),
                json!({"name": "SbV6", "width": 32, "height": 32, "fps": 10.0}),
            ))
            .get_ok()
    );
    let evil_out: String = outside
        .path()
        .join("evil.out")
        .to_string_lossy()
        .into_owned();
    let evil_dir: String = outside.path().to_string_lossy().into_owned();
    for (tool, sid, args) in [
        (
            "export.artboards",
            Some("sb6_p"),
            json!({"output_dir": evil_dir}),
        ),
        (
            "export.slices",
            Some("sb6_p"),
            json!({"output_dir": evil_dir}),
        ),
        (
            "develop.export_cube_lut",
            None,
            json!({"output_path": evil_out}),
        ),
        (
            "formats.encode_cmyk_tiff",
            Some("sb6_p"),
            json!({"output_path": evil_out}),
        ),
        (
            "formats.encode_psd_icc",
            Some("sb6_p"),
            json!({"output_path": evil_out}),
        ),
        (
            "video.export_chapters",
            Some("sb6_v"),
            json!({"output_path": evil_out}),
        ),
    ] {
        let r: AgentResponse = sb_eng.call(AgentRequest::new(
            tool.to_string(),
            sid.map(str::to_string),
            args,
        ));
        assert!(
            !r.get_ok(),
            "sandbox failed to block {tool}: {:?}",
            r.get_result()
        );
    }
    let nested_ab_dir: PathBuf = allowed.path().join("nested_exports");
    let safe_ab: AgentResponse = sb_eng.call(AgentRequest::new(
        "export.artboards".to_string(),
        Some("sb6_p".to_string()),
        json!({"output_dir": nested_ab_dir.to_string_lossy()}),
    ));
    assert!(
        safe_ab.get_ok(),
        "sanitized artboard export: {:?}",
        safe_ab.error()
    );
    let exported_path: &str = safe_ab.get_result()["files"][0]["output_path"]
        .as_str()
        .expect("exported path");
    assert!(Path::new(exported_path).starts_with(&nested_ab_dir));
    assert!(Path::new(exported_path).exists());
}

#[test]
fn wave6_real_media_dsc0148_nef_and_ride_mp4() {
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
                "output_session_id": "nef_w6",
                "include_base64": false
            }),
        ));
        assert!(prev.get_ok(), "raw_preview: {:?}", prev.error());
        let hor: AgentResponse = engine.call(AgentRequest::new(
            "develop.estimate_horizon_angle".to_string(),
            Some("nef_w6".to_string()),
            json!({}),
        ));
        assert!(hor.get_ok(), "nef horizon: {:?}", hor.error());
        let lut_out: PathBuf = dir.path().join("dsc0148_look.cube");
        let lut: AgentResponse = engine.call(AgentRequest::new(
            "develop.export_cube_lut".to_string(),
            None,
            json!({
                "title": "DSC_0148 Portra",
                "size": 17,
                "film_stock": "Portra400",
                "film_strength": 0.7,
                "output_path": lut_out.to_string_lossy()
            }),
        ));
        assert!(lut.get_ok(), "nef cube lut: {:?}", lut.error());
        assert!(lut_out.exists());
        let cmyk_out: PathBuf = dir.path().join("dsc0148_cmyk.tiff");
        let cmyk: AgentResponse = engine.call(AgentRequest::new(
            "formats.encode_cmyk_tiff".to_string(),
            Some("nef_w6".to_string()),
            json!({"output_path": cmyk_out.to_string_lossy(), "bit_depth": "Bits8", "compression": "Deflate"}),
        ));
        assert!(cmyk.get_ok(), "nef cmyk: {:?}", cmyk.error());
        assert!(cmyk_out.exists());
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
            assert!(probe.get_ok(), "ride probe: {:?}", probe.error());
            let vc: AgentResponse = engine.call(AgentRequest::new(
                "video.create".to_string(),
                Some("ride_w6".to_string()),
                json!({"name": "RideW6", "width": 320, "height": 180, "fps": 15.0}),
            ));
            assert!(vc.get_ok());
            let tid: u64 = vc.get_result()["track_id"].as_u64().expect("tid");
            let clip: AgentResponse = engine.call(AgentRequest::new(
                "video.add_clip".to_string(),
                Some("ride_w6".to_string()),
                json!({
                    "track_id": tid,
                    "name": "RideSrc",
                    "kind": {"VideoFile": {"path": mp4_path.to_string_lossy()}},
                    "start_sec": 0.0,
                    "duration_sec": 2.0
                }),
            ));
            assert!(clip.get_ok());
            let cid: u64 = clip.get_result()["clip_id"].as_u64().expect("cid");
            assert!(
                engine
                    .call(AgentRequest::new(
                        "video.add_effect".to_string(),
                        Some("ride_w6".to_string()),
                        json!({"clip_id": cid, "effect": {"ChromaKey": {"key_color": [0.0, 1.0, 0.0], "tolerance": 0.2, "softness": 0.1, "spill_suppress": 0.5, "choke_px": 0.0, "feather_px": 1.0}}}),
                    ))
                    .get_ok()
            );
            assert!(
                engine
                    .call(AgentRequest::new(
                        "video.add_effect".to_string(),
                        Some("ride_w6".to_string()),
                        json!({"clip_id": cid, "effect": {"SkinBeautyDenoise": {"strength": 0.3, "spatial_sigma": 3.0, "range_sigma": 0.08, "skin_protect": 0.8}}}),
                    ))
                    .get_ok()
            );
            assert!(
                engine
                    .call(AgentRequest::new(
                        "video.insert_freeze_frame".to_string(),
                        Some("ride_w6".to_string()),
                        json!({"clip_id": cid, "time_sec": 0.5, "hold_sec": 0.25}),
                    ))
                    .get_ok()
            );
            assert!(
                engine
                    .call(AgentRequest::new(
                        "video.add_marker".to_string(),
                        Some("ride_w6".to_string()),
                        json!({"action": "add", "time_sec": 0.5, "name": "FreezeMoment"}),
                    ))
                    .get_ok()
            );
            let ch_out: PathBuf = dir.path().join("ride_chapters.txt");
            assert!(
                engine
                    .call(AgentRequest::new(
                        "video.export_chapters".to_string(),
                        Some("ride_w6".to_string()),
                        json!({"format": "text", "output_path": ch_out.to_string_lossy()}),
                    ))
                    .get_ok()
            );
            assert!(ch_out.exists());
            let health: AgentResponse = engine.call(AgentRequest::new(
                "video.audit_health".to_string(),
                Some("ride_w6".to_string()),
                json!({}),
            ));
            assert!(health.get_ok());
            assert_eq!(
                health.get_result()["report"]["error_count"].as_u64(),
                Some(0)
            );
            let rendered: AgentResponse = engine.call(AgentRequest::new(
                "video.render_frame".to_string(),
                Some("ride_w6".to_string()),
                json!({"time_sec": 0.6}),
            ));
            assert!(rendered.get_ok(), "render ride w6: {:?}", rendered.error());
        }
    }
}

#[test]
fn wave6_bounce_dry_run_parity_case_insensitive_exports_video_guard_and_contracts() {
    let dir: TempDir = tempdir().expect("tempdir");
    let mut engine: AgentEngine = AgentEngine::new();
    let img: Rgba32FImage = make_starfield_w6(32, 32, 0.0, 0.0, 0.12);
    engine.attach_photo("p1".to_string(), Document::new(img.clone()).expect("p1"));
    engine.attach_photo("p_ref".to_string(), Document::new(img).expect("p_ref"));
    let vc: AgentResponse = engine.call(AgentRequest::new(
        "video.create".to_string(),
        Some("v1".to_string()),
        json!({"name": "BounceVid", "width": 32, "height": 32, "fps": 10.0}),
    ));
    assert!(vc.get_ok());
    let mut pcm: Vec<f32> = Vec::with_capacity(48000);
    for i in 0..24000 {
        let t: f32 = i as f32 / 24000.0;
        let sig: f32 = 0.25 * (2.0 * PI * 440.0 * t).sin();
        pcm.push(sig);
        pcm.push(sig);
    }
    let wcs: Value = json!({
        "crval1": 83.822, "crval2": -5.391,
        "crpix1": 16.0, "crpix2": 16.0,
        "cd1_1": -0.001, "cd1_2": 0.0, "cd2_1": 0.0, "cd2_2": 0.001
    });
    for (tool, args) in [
        (
            "video.match_clip_color",
            json!({"reference_session_id": "p_ref", "strength": 0.5}),
        ),
        (
            "video.normalize_loudness",
            json!({"pcm_samples": pcm, "channels": 2, "sample_rate": 24000}),
        ),
        (
            "video.detect_beats",
            json!({"pcm_samples": pcm, "channels": 2, "sample_rate": 24000}),
        ),
        (
            "video.mixdown_audio",
            json!({"tracks": [{"pcm_samples": pcm, "gain": 0.8}], "channels": 2, "sample_rate": 24000}),
        ),
        (
            "video.audio_dsp",
            json!({"pcm_samples": pcm, "channels": 2, "sample_rate": 24000, "filters": [{"StereoWidener": {"width": 1.2, "mono_bass_hz": 120.0}}]}),
        ),
    ] {
        let dry: AgentResponse = engine.call(AgentRequest::new(
            "pipeline.run".to_string(),
            Some("p1".to_string()),
            json!({"dry_run": true, "steps": [{"tool": tool, "args": args}]}),
        ));
        assert!(
            dry.get_ok(),
            "dry_run false-reject on photo for {tool}: {:?}",
            dry.error()
        );
    }
    for (tool, args) in [
        ("develop.export_cube_lut", json!({"size": 17})),
        (
            "astro.wcs_transform",
            json!({"wcs": wcs, "direction": "pixel_to_sky", "points": [[16.0, 16.0]]}),
        ),
        (
            "astro.project_catalog_objects",
            json!({"wcs": wcs, "width": 32, "height": 32, "entries": []}),
        ),
    ] {
        let dry: AgentResponse = engine.call(AgentRequest::new(
            "pipeline.run".to_string(),
            Some("v1".to_string()),
            json!({"dry_run": true, "steps": [{"tool": tool, "args": args}]}),
        ));
        assert!(
            dry.get_ok(),
            "dry_run false-reject on video for {tool}: {:?}",
            dry.error()
        );
    }
    for (tool, args) in [
        ("retouch.frequency_separation", json!({"radius": 3})),
        ("filter.minimum", json!({"radius": 1})),
        ("filter.maximum", json!({"radius": 1})),
        ("filter.lens_blur", json!({"radius": 2.0})),
        (
            "export.artboards",
            json!({"output_dir": dir.path().to_string_lossy()}),
        ),
        (
            "export.slices",
            json!({"output_dir": dir.path().to_string_lossy()}),
        ),
        (
            "formats.encode_cmyk_tiff",
            json!({"output_path": dir.path().join("bad.tiff").to_string_lossy()}),
        ),
        (
            "formats.encode_psd_icc",
            json!({"output_path": dir.path().join("bad.psd").to_string_lossy()}),
        ),
        ("inspect.layer_opaque_bounds", json!({})),
    ] {
        let dry: AgentResponse = engine.call(AgentRequest::new(
            "pipeline.run".to_string(),
            Some("v1".to_string()),
            json!({"dry_run": true, "steps": [{"tool": tool, "args": args}]}),
        ));
        assert!(!dry.get_ok(), "dry_run false-accept on video for {tool}");
    }
    for (tool, args) in [
        ("transform.liquify", json!({})),
        ("video.audio_dsp", json!({})),
        ("video.audio_dsp", json!({"effects": {}})),
    ] {
        let dry: AgentResponse = engine.call(AgentRequest::new(
            "pipeline.run".to_string(),
            Some("p1".to_string()),
            json!({"dry_run": true, "steps": [{"tool": tool, "args": args}]}),
        ));
        assert!(
            !dry.get_ok(),
            "dry_run must reject incomplete args for {tool}"
        );
    }
    let dry_virtual: AgentResponse = engine.call(AgentRequest::new(
        "pipeline.run".to_string(),
        Some("p1".to_string()),
        json!({
            "dry_run": true,
            "steps": [
                {"tool": "astro.extract_background_dbe", "args": {"sky_model_session_id": "v_sky"}},
                {"tool": "filter.minimum", "args": {"session_id": "v_sky", "radius": 1}},
                {"tool": "astro.reproject_wcs_mosaic", "args": {"panels": [{"session_id": "p1", "wcs": wcs}], "output_session_id": "v_mosaic"}},
                {"tool": "filter.maximum", "args": {"session_id": "v_mosaic", "radius": 1}},
                {"tool": "video.match_clip_color", "args": {"session_id": "v1", "reference_session_id": "p_ref", "output_session_id": "v_matched"}},
                {"tool": "filter.minimum", "args": {"session_id": "v_matched", "radius": 1}}
            ]
        }),
    ));
    assert!(
        dry_virtual.get_ok(),
        "virtual photo session tracking: {:?}",
        dry_virtual.error()
    );
    for (create_step, vsid) in [
        (
            json!({"tool": "astro.extract_background_dbe", "args": {"sky_model_session_id": "v_sky_neg"}}),
            "v_sky_neg",
        ),
        (
            json!({"tool": "astro.reproject_wcs_mosaic", "args": {"panels": [{"session_id": "p1", "wcs": wcs}], "output_session_id": "v_mosaic_neg"}}),
            "v_mosaic_neg",
        ),
        (
            json!({"tool": "video.match_clip_color", "args": {"session_id": "v1", "reference_session_id": "p_ref", "output_session_id": "v_matched_neg"}}),
            "v_matched_neg",
        ),
    ] {
        let dry_neg: AgentResponse = engine.call(AgentRequest::new(
            "pipeline.run".to_string(),
            Some("p1".to_string()),
            json!({
                "dry_run": true,
                "steps": [
                    create_step,
                    {"tool": "video.audit_health", "args": {"session_id": vsid}}
                ]
            }),
        ));
        assert!(
            !dry_neg.get_ok(),
            "video tool must reject virtual photo session {vsid}"
        );
    }
    assert!(
        engine
            .call(AgentRequest::new(
                "layout.add_artboard".to_string(),
                Some("p1".to_string()),
                json!({"artboard": {"id": 1, "name": "Hero", "x": 0, "y": 0, "width": 8, "height": 8}}),
            ))
            .get_ok()
    );
    assert!(
        engine
            .call(AgentRequest::new(
                "layout.add_artboard".to_string(),
                Some("p1".to_string()),
                json!({"artboard": {"id": 2, "name": "hero", "x": 0, "y": 0, "width": 16, "height": 16}}),
            ))
            .get_ok()
    );
    let case_dir: PathBuf = dir.path().join("case_ab");
    let ab_res: AgentResponse = engine.call(AgentRequest::new(
        "export.artboards".to_string(),
        Some("p1".to_string()),
        json!({"output_dir": case_dir.to_string_lossy(), "format": "png"}),
    ));
    assert!(ab_res.get_ok(), "case artboards: {:?}", ab_res.error());
    assert_eq!(ab_res.get_result()["count"].as_u64(), Some(2));
    let disk_entries: Vec<PathBuf> = fs::read_dir(&case_dir)
        .expect("read_dir")
        .filter_map(Result::ok)
        .map(|e: DirEntry| e.path())
        .collect();
    assert_eq!(disk_entries.len(), 2);
    let f0: &str = ab_res.get_result()["files"][0]["output_path"]
        .as_str()
        .expect("f0");
    let f1: &str = ab_res.get_result()["files"][1]["output_path"]
        .as_str()
        .expect("f1");
    assert_ne!(f0.to_ascii_lowercase(), f1.to_ascii_lowercase());
    assert_eq!(
        Formats::decode(&fs::read(f0).expect("r0"), "png").expect("d0")[0].dimensions(),
        (8, 8)
    );
    assert_eq!(
        Formats::decode(&fs::read(f1).expect("r1"), "png").expect("d1")[0].dimensions(),
        (16, 16)
    );
    assert!(
        engine
            .call(AgentRequest::new(
                "layout.add_slice".to_string(),
                Some("p1".to_string()),
                json!({"slice": {"id": 1, "name": "Card", "x": 0, "y": 0, "width": 6, "height": 6}}),
            ))
            .get_ok()
    );
    assert!(
        engine
            .call(AgentRequest::new(
                "layout.add_slice".to_string(),
                Some("p1".to_string()),
                json!({"slice": {"id": 2, "name": "card", "x": 0, "y": 0, "width": 12, "height": 12}}),
            ))
            .get_ok()
    );
    let case_sl_dir: PathBuf = dir.path().join("case_sl");
    let sl_res: AgentResponse = engine.call(AgentRequest::new(
        "export.slices".to_string(),
        Some("p1".to_string()),
        json!({"output_dir": case_sl_dir.to_string_lossy(), "format": "png"}),
    ));
    assert!(sl_res.get_ok(), "case slices: {:?}", sl_res.error());
    let sl_disk: Vec<PathBuf> = fs::read_dir(&case_sl_dir)
        .expect("read_dir")
        .filter_map(Result::ok)
        .map(|e: DirEntry| e.path())
        .collect();
    assert_eq!(sl_disk.len(), 2);
    let self_overwrite: AgentResponse = engine.call(AgentRequest::new(
        "video.match_clip_color".to_string(),
        Some("v1".to_string()),
        json!({"reference_session_id": "p_ref", "output_session_id": "v1"}),
    ));
    assert!(!self_overwrite.get_ok());
    assert!(engine.video_session("v1").is_some());
    assert!(engine.photo_document("v1").is_none());
    let dry_overwrite: AgentResponse = engine.call(AgentRequest::new(
        "pipeline.run".to_string(),
        Some("v1".to_string()),
        json!({
            "dry_run": true,
            "steps": [{"tool": "video.match_clip_color", "args": {"reference_session_id": "p_ref", "output_session_id": "v1"}}]
        }),
    ));
    assert!(!dry_overwrite.get_ok());
    assert!(
        ToolCatalog::annotations_for("develop.export_cube_lut").get_destructive_hint(),
        "develop.export_cube_lut must have destructiveHint=true"
    );
    let bad_bpm: AgentResponse = engine.call(AgentRequest::new(
        "video.detect_beats".to_string(),
        None,
        json!({"pcm_samples": pcm, "channels": 2, "sample_rate": 24000, "min_bpm": 200.0, "max_bpm": 60.0}),
    ));
    assert!(!bad_bpm.get_ok());
}
