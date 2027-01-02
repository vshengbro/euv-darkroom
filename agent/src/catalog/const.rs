pub(crate) const TOOL_SYSTEM_CAPABILITIES: &str = "system.capabilities";
pub(crate) const TOOL_CATALOG_SEARCH: &str = "catalog.search";
pub(crate) const TOOL_CATALOG_EXPORT_OPENAPI: &str = "catalog.export_openapi";
pub(crate) const TOOL_PIPELINE_RUN: &str = "pipeline.run";
pub(crate) const TOOL_PIPELINE_BENCHMARK: &str = "pipeline.benchmark";
pub(crate) const TOOL_AGENT_PLAN_RECIPE: &str = "agent.plan_recipe";
pub(crate) const TOOL_BATCH_RUN: &str = "batch.run";
pub(crate) const TOOL_PRESET_SAVE: &str = "preset.save";
pub(crate) const TOOL_PRESET_LIST: &str = "preset.list";
pub(crate) const TOOL_PRESET_APPLY: &str = "preset.apply";
pub(crate) const TOOL_PRESET_DELETE: &str = "preset.delete";
pub(crate) const TOOL_MACRO_RECORD_START: &str = "macro.record_start";
pub(crate) const TOOL_MACRO_RECORD_STOP: &str = "macro.record_stop";
pub(crate) const TOOL_MACRO_LIST: &str = "macro.list";
pub(crate) const TOOL_MACRO_PLAY: &str = "macro.play";
pub(crate) const TOOL_MACRO_EXPORT_JSON: &str = "macro.export_json";
pub(crate) const TOOL_MACRO_IMPORT_JSON: &str = "macro.import_json";
pub(crate) const TOOL_UI_GET_STATE: &str = "ui.get_state";
pub(crate) const TOOL_UI_SET_VIEW: &str = "ui.set_view";
pub(crate) const TOOL_UI_FOCUS_PANEL: &str = "ui.focus_panel";
pub(crate) const TOOL_UI_SELECT_TOOL: &str = "ui.select_tool";
pub(crate) const TOOL_UI_SHOW_COMPARISON: &str = "ui.show_comparison";
pub(crate) const TOOL_CHECKPOINT_SAVE: &str = "checkpoint.save";
pub(crate) const TOOL_CHECKPOINT_LIST: &str = "checkpoint.list";
pub(crate) const TOOL_CHECKPOINT_RESTORE: &str = "checkpoint.restore";
pub(crate) const TOOL_CHECKPOINT_DELETE: &str = "checkpoint.delete";
pub(crate) const TOOL_SESSION_LIST: &str = "session.list";
pub(crate) const TOOL_SESSION_CREATE_PHOTO: &str = "session.create_photo";
pub(crate) const TOOL_SESSION_OPEN_FILE: &str = "session.open_file";
pub(crate) const TOOL_SESSION_SAVE_PROJECT: &str = "session.save_project";
pub(crate) const TOOL_SESSION_EXPORT_IMAGE: &str = "session.export_image";
pub(crate) const TOOL_SESSION_CLOSE: &str = "session.close";
pub(crate) const TOOL_SESSION_CLONE: &str = "session.clone";
pub(crate) const TOOL_SESSION_DIFF_SUMMARY: &str = "session.diff_summary";
pub(crate) const TOOL_SESSION_UNDO: &str = "session.undo";
pub(crate) const TOOL_SESSION_REDO: &str = "session.redo";
pub(crate) const TOOL_SESSION_HISTORY: &str = "session.history";
pub(crate) const TOOL_SESSION_TRANSFER_LAYER: &str = "session.transfer_layer";
pub(crate) const TOOL_SESSION_TRANSFER_CLIP: &str = "session.transfer_clip";
pub(crate) const TOOL_LAYER_LIST: &str = "layer.list";
pub(crate) const TOOL_LAYER_ADD: &str = "layer.add";
pub(crate) const TOOL_LAYER_DUPLICATE: &str = "layer.duplicate";
pub(crate) const TOOL_LAYER_REMOVE: &str = "layer.remove";
pub(crate) const TOOL_LAYER_SELECT: &str = "layer.select";
pub(crate) const TOOL_LAYER_REORDER: &str = "layer.reorder";
pub(crate) const TOOL_LAYER_SET_PROPS: &str = "layer.set_props";
pub(crate) const TOOL_LAYER_MERGE_DOWN: &str = "layer.merge_down";
pub(crate) const TOOL_LAYER_FLATTEN: &str = "layer.flatten";
pub(crate) const TOOL_LAYER_ADD_ADJUSTMENT: &str = "layer.add_adjustment";
pub(crate) const TOOL_LAYER_SET_STYLE: &str = "layer.set_style";
pub(crate) const TOOL_LAYER_MASK_ACTION: &str = "layer.mask_action";
pub(crate) const TOOL_LAYER_FREQ_SEP: &str = "layer.frequency_separation";
pub(crate) const TOOL_PAINT_STROKE: &str = "paint.stroke";
pub(crate) const TOOL_PAINT_HEAL_BRUSH: &str = "paint.heal_brush";
pub(crate) const TOOL_PAINT_SPOT_HEAL: &str = "paint.spot_heal";
pub(crate) const TOOL_PAINT_CLONE_STAMP: &str = "paint.clone_stamp";
pub(crate) const TOOL_PAINT_GRADIENT_FILL: &str = "paint.gradient_fill";
pub(crate) const TOOL_PAINT_FILL_SOLID: &str = "paint.fill_solid";
pub(crate) const TOOL_SELECTION_RECT: &str = "selection.rect";
pub(crate) const TOOL_SELECTION_ELLIPSE: &str = "selection.ellipse";
pub(crate) const TOOL_SELECTION_LASSO: &str = "selection.lasso";
pub(crate) const TOOL_SELECTION_MAGIC_WAND: &str = "selection.magic_wand";
pub(crate) const TOOL_SELECTION_COLOR_RANGE: &str = "selection.color_range";
pub(crate) const TOOL_SELECTION_LUMINOSITY: &str = "selection.luminosity";
pub(crate) const TOOL_SELECTION_GRADIENT: &str = "selection.gradient";
pub(crate) const TOOL_SELECTION_REFINE: &str = "selection.refine";
pub(crate) const TOOL_SELECTION_CHANNEL: &str = "selection.channel";
pub(crate) const TOOL_TRANSFORM_CROP: &str = "transform.crop";
pub(crate) const TOOL_TRANSFORM_RESIZE: &str = "transform.resize";
pub(crate) const TOOL_TRANSFORM_CANVAS_SIZE: &str = "transform.canvas_size";
pub(crate) const TOOL_TRANSFORM_ROTATE_FLIP: &str = "transform.rotate_flip";
pub(crate) const TOOL_TRANSFORM_FREE: &str = "transform.free";
pub(crate) const TOOL_TRANSFORM_PERSPECTIVE: &str = "transform.perspective";
pub(crate) const TOOL_TRANSFORM_LIQUIFY: &str = "transform.liquify";
pub(crate) const TOOL_DEVELOP_ADJUST: &str = "develop.adjust";
pub(crate) const TOOL_DEVELOP_COLOR_GRADE: &str = "develop.color_grade";
pub(crate) const TOOL_DEVELOP_CURVES: &str = "develop.curves";
pub(crate) const TOOL_DEVELOP_APPLY_LUT: &str = "develop.apply_lut";
pub(crate) const TOOL_DEVELOP_DENOISE: &str = "develop.denoise";
pub(crate) const TOOL_DEVELOP_SHARPEN: &str = "develop.sharpen";
pub(crate) const TOOL_DEVELOP_LENS_CORRECT: &str = "develop.lens_correct";
pub(crate) const TOOL_DEVELOP_EXTRACT_BG: &str = "develop.extract_background";
pub(crate) const TOOL_DEVELOP_HDR_MERGE: &str = "develop.hdr_merge";
pub(crate) const TOOL_DEVELOP_FOCUS_STACK: &str = "develop.focus_stack";
pub(crate) const TOOL_DEVELOP_RAW_OPEN: &str = "develop.raw_open";
pub(crate) const TOOL_ASTRO_STACK: &str = "astro.stack";
pub(crate) const TOOL_ASTRO_ANALYZE: &str = "astro.analyze";
pub(crate) const TOOL_ASTRO_ALIGN: &str = "astro.align";
pub(crate) const TOOL_ASTRO_DRIZZLE: &str = "astro.drizzle";
pub(crate) const TOOL_ASTRO_DECONVOLVE: &str = "astro.deconvolve_rl";
pub(crate) const TOOL_ASTRO_WAVELETS: &str = "astro.wavelets";
pub(crate) const TOOL_ASTRO_STAR_MASK: &str = "astro.star_mask";
pub(crate) const TOOL_ASTRO_MEASURE_STARS: &str = "astro.measure_stars";
pub(crate) const TOOL_ASTRO_STACK_COMET: &str = "astro.stack_comet";
pub(crate) const TOOL_ASTRO_DEROTATE_PLANET: &str = "astro.derotate_planet";
pub(crate) const TOOL_ASTRO_BUILD_MASTER: &str = "astro.build_master";
pub(crate) const TOOL_ASTRO_RGB_DISPERSION: &str = "astro.rgb_dispersion";
pub(crate) const TOOL_VIDEO_CREATE: &str = "video.create";
pub(crate) const TOOL_VIDEO_OPEN_PROJECT: &str = "video.open_project";
pub(crate) const TOOL_VIDEO_SAVE_PROJECT: &str = "video.save_project";
pub(crate) const TOOL_VIDEO_PROBE: &str = "video.probe";
pub(crate) const TOOL_VIDEO_ADD_TRACK: &str = "video.add_track";
pub(crate) const TOOL_VIDEO_ADD_CLIP: &str = "video.add_clip";
pub(crate) const TOOL_VIDEO_ADD_AUDIO_CLIP: &str = "video.add_audio_clip";
pub(crate) const TOOL_VIDEO_SET_AUDIO_TRACK: &str = "video.set_audio_track";
pub(crate) const TOOL_VIDEO_SPLIT_CLIP: &str = "video.split_clip";
pub(crate) const TOOL_VIDEO_TRIM_CLIP: &str = "video.trim_clip";
pub(crate) const TOOL_VIDEO_REMOVE_CLIP: &str = "video.remove_clip";
pub(crate) const TOOL_VIDEO_SET_CLIP_PROPS: &str = "video.set_clip_props";
pub(crate) const TOOL_VIDEO_SET_CLIP_GRADE: &str = "video.set_clip_grade";
pub(crate) const TOOL_VIDEO_ADD_MASK: &str = "video.add_mask";
pub(crate) const TOOL_VIDEO_TRACK_MOTION: &str = "video.track_motion";
pub(crate) const TOOL_VIDEO_RENDER_FRAME: &str = "video.render_frame";
pub(crate) const TOOL_VIDEO_EXPORT: &str = "video.export";
pub(crate) const TOOL_INSPECT_SUMMARY: &str = "inspect.summary";
pub(crate) const TOOL_INSPECT_SCOPES: &str = "inspect.scopes";
pub(crate) const TOOL_INSPECT_PROBE_COLOR: &str = "inspect.probe_color";
pub(crate) const TOOL_INSPECT_LIGHT_METER: &str = "inspect.light_meter";
pub(crate) const TOOL_INSPECT_COVERAGE: &str = "inspect.coverage";
pub(crate) const TOOL_INSPECT_METADATA: &str = "inspect.metadata";
pub(crate) const TOOL_INSPECT_PREVIEW_IMAGE: &str = "inspect.preview_image";
pub(crate) const TOOL_INSPECT_COMPARE_SNAPSHOTS: &str = "inspect.compare_snapshots";
pub(crate) const SCHEMA_EMPTY_OBJECT: &str =
    r#"{"type":"object","properties":{"session_id":{"type":"string"}}}"#;
pub(crate) const NESTED_SCHEMAS: &[(&str, &str)] = &[
    (
        "Rgba4",
        r#"{"type":"array","minItems":3,"maxItems":4,"items":{"type":"number"}}"#,
    ),
    (
        "Rgb3",
        r#"{"type":"array","minItems":3,"maxItems":3,"items":{"type":"number"}}"#,
    ),
    (
        "Point2",
        r#"{"type":"array","minItems":2,"maxItems":2,"items":{"type":"number"}}"#,
    ),
    (
        "PointList",
        r#"{"type":"array","minItems":1,"items":{"$ref_schema":"Point2"}}"#,
    ),
    (
        "BlendMode",
        r#"{"type":"string","enum":["normal","dissolve","darken","multiply","color_burn","linear_burn","darker_color","lighten","screen","color_dodge","linear_dodge","lighter_color","overlay","soft_light","hard_light","vivid_light","linear_light","pin_light","hard_mix","difference","exclusion","subtract","divide","hue","saturation","color","luminosity","pass_through"]}"#,
    ),
    (
        "PhotoBlend",
        r#"{"type":"string","enum":["normal","dissolve","darken","multiply","color_burn","linear_burn","darker_color","lighten","screen","color_dodge","linear_dodge","lighter_color","overlay","soft_light","hard_light","vivid_light","linear_light","pin_light","hard_mix","difference","exclusion","subtract","divide","hue","saturation","color","luminosity"]}"#,
    ),
    (
        "ResampleFilter",
        r#"{"type":"string","enum":["nearest","bilinear","bicubic","lanczos3"]}"#,
    ),
    (
        "WorkingColorSpace",
        r#"{"type":"string","enum":["linear_srgb","display_p3","adobe_rgb","aces_cg","rec2020"]}"#,
    ),
    (
        "SelectionOp",
        r#"{"type":"string","enum":["replace","add","intersect","subtract"]}"#,
    ),
    (
        "CanvasAnchor",
        r#"{"type":"string","enum":["center","top_left","top_center","top_right","middle_left","middle_right","bottom_left","bottom_center","bottom_right"]}"#,
    ),
    (
        "AspectString",
        r#"{"type":"string","enum":["free","16:9","9:16","2.39:1","4:3","1:1"]}"#,
    ),
    (
        "AspectPreset",
        r#"{"type":"string","enum":["Free","Widescreen16x9","Vertical9x16","Cinema239","Classic4x3","Square1x1"]}"#,
    ),
    (
        "Registration",
        r#"{"type":"string","enum":["Planet","Stars","Surface","None"]}"#,
    ),
    (
        "Combine",
        r#"{"type":"string","enum":["Mean","Sigma","Median","Maximum","Trail","Winsorized","KappaSigma","LinearFit","WeightedMean"]}"#,
    ),
    (
        "SkyNormalization",
        r#"{"type":"string","enum":["None","Additive","Multiplicative"]}"#,
    ),
    (
        "PipelineStep",
        r#"{"type":"object","required":["tool"],"properties":{"tool":{"type":"string","minLength":1},"args":{"type":"object","additionalProperties":true,"description":"Tool-specific argument object matching the target tool inputSchema."}}}"#,
    ),
    (
        "ExportOptions",
        r#"{"type":"object","properties":{"jpeg_quality":{"type":"integer","minimum":1,"maximum":100},"bit_depth":{"type":"string","enum":["Bits8","Bits16","Float32"]},"flatten_alpha":{"type":"boolean"},"matte_rgb":{"$ref_schema":"Rgb3"},"color_space":{"$ref_schema":"WorkingColorSpace"}}}"#,
    ),
    (
        "RawWhiteBalance",
        r#"{"oneOf":[{"type":"string","enum":["AsShot","Auto","Daylight","Cloudy","Tungsten"]},{"type":"object","required":["Custom"],"properties":{"Custom":{"type":"object","required":["kelvin","tint"],"properties":{"kelvin":{"type":"number","minimum":2000,"maximum":15000},"tint":{"type":"number","minimum":-1,"maximum":1}}}}}]}"#,
    ),
    (
        "RawDevelopOptions",
        r#"{"type":"object","properties":{"white_balance":{"$ref_schema":"RawWhiteBalance"},"exposure_ev":{"type":"number","minimum":-5,"maximum":5},"highlight_mode":{"type":"string","enum":["Clip","Blend","Reconstruct"]},"output_space":{"$ref_schema":"WorkingColorSpace"},"denoise_strength":{"type":"number","minimum":0,"maximum":1},"use_camera_orientation":{"type":"boolean"}}}"#,
    ),
    (
        "Adjustments",
        r#"{"type":"object","properties":{"exposure":{"type":"number","minimum":-10,"maximum":10},"contrast":{"type":"number","minimum":-5,"maximum":5},"highlights":{"type":"number","minimum":-5,"maximum":5},"shadows":{"type":"number","minimum":-5,"maximum":5},"whites":{"type":"number","minimum":-5,"maximum":5},"blacks":{"type":"number","minimum":-5,"maximum":5},"temperature":{"type":"number","minimum":-5,"maximum":5},"tint":{"type":"number","minimum":-5,"maximum":5},"saturation":{"type":"number","minimum":-5,"maximum":5},"vibrance":{"type":"number","minimum":-5,"maximum":5},"clarity":{"type":"number","minimum":-5,"maximum":5},"dehaze":{"type":"number","minimum":-5,"maximum":5},"vignette":{"type":"number","minimum":-5,"maximum":5},"sharpen":{"type":"number","minimum":0,"maximum":10},"denoise":{"type":"number","minimum":0,"maximum":1},"chroma_noise":{"type":"number","minimum":0,"maximum":1},"hot_pixel":{"type":"number","minimum":0,"maximum":1},"stretch":{"type":"number","minimum":0,"maximum":100},"gradient":{"type":"number","minimum":-5,"maximum":5}}}"#,
    ),
    (
        "HslMixer",
        r#"{"type":"object","properties":{"hue":{"type":"array","minItems":8,"maxItems":8,"items":{"type":"number","minimum":-60,"maximum":60}},"saturation":{"type":"array","minItems":8,"maxItems":8,"items":{"type":"number","minimum":-1,"maximum":1}},"luminance":{"type":"array","minItems":8,"maxItems":8,"items":{"type":"number","minimum":-1,"maximum":1}}}}"#,
    ),
    (
        "ColorWheel",
        r#"{"type":"object","properties":{"hue_deg":{"type":"number","minimum":0,"maximum":360},"saturation":{"type":"number","minimum":0,"maximum":1},"luminance":{"type":"number","minimum":-1,"maximum":1}}}"#,
    ),
    (
        "ColorWheels",
        r#"{"type":"object","properties":{"shadows":{"$ref_schema":"ColorWheel"},"midtones":{"$ref_schema":"ColorWheel"},"highlights":{"$ref_schema":"ColorWheel"},"balance":{"type":"number","minimum":-1,"maximum":1},"blending":{"type":"number","minimum":0,"maximum":1}}}"#,
    ),
    (
        "ChannelMixer",
        r#"{"type":"object","properties":{"red":{"$ref_schema":"Rgb3"},"green":{"$ref_schema":"Rgb3"},"blue":{"$ref_schema":"Rgb3"},"monochrome":{"type":"boolean"}}}"#,
    ),
    (
        "FilmGrain",
        r#"{"type":"object","properties":{"amount":{"type":"number","minimum":0,"maximum":1},"size":{"type":"number","minimum":0,"maximum":8},"roughness":{"type":"number","minimum":0,"maximum":1},"seed":{"type":"integer","minimum":0}}}"#,
    ),
    (
        "ColorGrade",
        r#"{"type":"object","properties":{"hsl":{"$ref_schema":"HslMixer"},"wheels":{"$ref_schema":"ColorWheels"},"mixer":{"$ref_schema":"ChannelMixer"},"tone_map":{"type":"string","enum":["none","aces","ag_x","filmic","reinhard"]},"grain":{"$ref_schema":"FilmGrain"}}}"#,
    ),
    (
        "DenoiseProfile",
        r#"{"type":"object","properties":{"method":{"type":"string","enum":["non_local_means","wavelet_bayes","guided_filter","gaussian_bilateral"]},"luma_strength":{"type":"number","minimum":0,"maximum":1},"chroma_strength":{"type":"number","minimum":0,"maximum":1},"detail_preserve":{"type":"number","minimum":0,"maximum":1},"radius":{"type":"integer","minimum":1,"maximum":16}}}"#,
    ),
    (
        "UnsharpMask",
        r#"{"type":"object","properties":{"amount":{"type":"number","minimum":0,"maximum":5},"radius":{"type":"integer","minimum":1,"maximum":32},"threshold":{"type":"number","minimum":0,"maximum":1}}}"#,
    ),
    (
        "LensCorrection",
        r#"{"type":"object","properties":{"k1":{"type":"number","minimum":-0.5,"maximum":0.5},"k2":{"type":"number","minimum":-0.5,"maximum":0.5},"ca_red":{"type":"number","minimum":-0.02,"maximum":0.02},"ca_blue":{"type":"number","minimum":-0.02,"maximum":0.02},"vignette_ev":{"type":"number","minimum":-4,"maximum":4},"vignette_midpoint":{"type":"number","minimum":0.1,"maximum":1},"angle_deg":{"type":"number","minimum":-45,"maximum":45},"perspective_v":{"type":"number","minimum":-0.5,"maximum":0.5},"perspective_h":{"type":"number","minimum":-0.5,"maximum":0.5}}}"#,
    ),
    (
        "DropShadowStyle",
        r#"{"type":"object","required":["offset_x","offset_y","blur_radius","color"],"properties":{"offset_x":{"type":"integer"},"offset_y":{"type":"integer"},"blur_radius":{"type":"integer","minimum":0,"maximum":128},"color":{"$ref_schema":"Rgba4"}}}"#,
    ),
    (
        "GlowStyle",
        r#"{"type":"object","required":["blur_radius","spread","color"],"properties":{"blur_radius":{"type":"integer","minimum":1,"maximum":128},"spread":{"type":"number","minimum":0,"maximum":4},"color":{"$ref_schema":"Rgba4"}}}"#,
    ),
    (
        "StrokeStyle",
        r#"{"type":"object","required":["width","color"],"properties":{"width":{"type":"integer","minimum":1,"maximum":64},"color":{"$ref_schema":"Rgba4"}}}"#,
    ),
    (
        "LayerStyleNullable",
        r#"{"oneOf":[{"type":"null"},{"type":"object","properties":{"drop_shadow":{"oneOf":[{"type":"null"},{"$ref_schema":"DropShadowStyle"}]},"outer_glow":{"oneOf":[{"type":"null"},{"$ref_schema":"GlowStyle"}]},"stroke":{"oneOf":[{"type":"null"},{"$ref_schema":"StrokeStyle"}]}}}]}"#,
    ),
    (
        "LayerAdjustmentNullable",
        r#"{"oneOf":[{"type":"null"},{"type":"object","required":["kind","exposure","offset","gamma"],"properties":{"kind":{"const":"exposure"},"exposure":{"type":"number","minimum":-10,"maximum":10},"offset":{"type":"number","minimum":-1,"maximum":1},"gamma":{"type":"number","minimum":0.1,"maximum":10}}},{"type":"object","required":["kind","brightness","contrast"],"properties":{"kind":{"const":"brightness_contrast"},"brightness":{"type":"number","minimum":-1,"maximum":1},"contrast":{"type":"number","minimum":-1,"maximum":1}}},{"type":"object","required":["kind","black","gamma","white","out_black","out_white"],"properties":{"kind":{"const":"levels"},"black":{"type":"number","minimum":0,"maximum":1},"gamma":{"type":"number","minimum":0.1,"maximum":10},"white":{"type":"number","minimum":0,"maximum":1},"out_black":{"type":"number","minimum":0,"maximum":1},"out_white":{"type":"number","minimum":0,"maximum":1}}},{"type":"object","required":["kind","hue","saturation","lightness"],"properties":{"kind":{"const":"hsl"},"hue":{"type":"number","minimum":-180,"maximum":180},"saturation":{"type":"number","minimum":-1,"maximum":1},"lightness":{"type":"number","minimum":-1,"maximum":1}}},{"type":"object","required":["kind","shadows","midtones","highlights"],"properties":{"kind":{"const":"color_balance"},"shadows":{"$ref_schema":"Rgb3"},"midtones":{"$ref_schema":"Rgb3"},"highlights":{"$ref_schema":"Rgb3"}}},{"type":"object","required":["kind","weights"],"properties":{"kind":{"const":"black_and_white"},"weights":{"type":"array","minItems":6,"maxItems":6,"items":{"type":"number","minimum":-2,"maximum":3}}}},{"type":"object","required":["kind","low","mid","high"],"properties":{"kind":{"const":"gradient_map"},"low":{"$ref_schema":"Rgb3"},"mid":{"$ref_schema":"Rgb3"},"high":{"$ref_schema":"Rgb3"}}},{"type":"object","required":["kind"],"properties":{"kind":{"const":"invert"}}},{"type":"object","required":["kind","level"],"properties":{"kind":{"const":"threshold"},"level":{"type":"number","minimum":0,"maximum":1}}},{"type":"object","required":["kind","levels"],"properties":{"kind":{"const":"posterize"},"levels":{"type":"integer","minimum":2,"maximum":255}}},{"type":"object","required":["kind","vibrance","saturation"],"properties":{"kind":{"const":"vibrance"},"vibrance":{"type":"number","minimum":-1,"maximum":1},"saturation":{"type":"number","minimum":-1,"maximum":1}}}]}"#,
    ),
    (
        "StackOptions",
        r#"{"type":"object","properties":{"registration":{"$ref_schema":"Registration"},"combine":{"$ref_schema":"Combine"},"keep":{"type":"number","minimum":0,"maximum":1},"local":{"type":"boolean"},"search_radius":{"type":"integer","minimum":0},"grid_size":{"type":"integer","minimum":1},"kappa_low":{"type":"number","minimum":0},"kappa_high":{"type":"number","minimum":0},"sky_norm":{"$ref_schema":"SkyNormalization"},"resample":{"$ref_schema":"ResampleFilter"}}}"#,
    ),
    (
        "DrizzleOptions",
        r#"{"type":"object","properties":{"scale":{"type":"integer","minimum":2,"maximum":3},"drop_fraction":{"type":"number","minimum":0.1,"maximum":1},"registration":{"$ref_schema":"Registration"},"sky_norm":{"$ref_schema":"SkyNormalization"}}}"#,
    ),
    (
        "DeconvolveOptions",
        r#"{"type":"object","properties":{"psf_sigma":{"type":"number","minimum":0.4,"maximum":6},"iterations":{"type":"integer","minimum":1,"maximum":50},"deringing":{"type":"number","minimum":0,"maximum":1},"luma_only":{"type":"boolean"}}}"#,
    ),
    (
        "CometOptions",
        r#"{"type":"object","properties":{"velocity_dx":{"type":"number"},"velocity_dy":{"type":"number"},"combine":{"$ref_schema":"Combine"},"registration":{"$ref_schema":"Registration"},"kappa":{"type":"number","minimum":0}}}"#,
    ),
    (
        "DerotationOptions",
        r#"{"type":"object","required":["timestamps_sec","rotation_period_sec"],"properties":{"timestamps_sec":{"type":"array","minItems":1,"items":{"type":"number"}},"rotation_period_sec":{"type":"number"},"axial_tilt_rad":{"type":"number"},"limb_softness":{"type":"number","minimum":0,"maximum":0.5},"combine":{"$ref_schema":"Combine"}}}"#,
    ),
    (
        "TextStyle",
        r#"{"type":"object","required":["text"],"properties":{"text":{"type":"string"},"font_size":{"type":"integer","minimum":1},"color":{"$ref_schema":"Rgba4"},"bg_color":{"$ref_schema":"Rgba4"},"pos_x":{"type":"number","minimum":0,"maximum":1},"pos_y":{"type":"number","minimum":0,"maximum":1},"stroke_px":{"type":"integer","minimum":0},"align":{"type":"string","enum":["Left","Center","Right"]}}}"#,
    ),
    (
        "ClipKind",
        r#"{"oneOf":[{"type":"object","required":["VideoFile"],"properties":{"VideoFile":{"type":"object","required":["path"],"properties":{"path":{"type":"string","minLength":1}}}}},{"type":"object","required":["ImageFile"],"properties":{"ImageFile":{"type":"object","required":["path"],"properties":{"path":{"type":"string","minLength":1}}}}},{"type":"object","required":["MemoryFrames"],"properties":{"MemoryFrames":{"type":"object","required":["source_id","fps"],"properties":{"source_id":{"type":"string","minLength":1},"fps":{"type":"number","minimum":0.1}}}}},{"type":"object","required":["SolidColor"],"properties":{"SolidColor":{"type":"object","required":["rgba"],"properties":{"rgba":{"$ref_schema":"Rgba4"}}}}},{"type":"object","required":["TextOverlay"],"properties":{"TextOverlay":{"$ref_schema":"TextStyle"}}}]}"#,
    ),
    (
        "ClipTransform",
        r#"{"type":"object","properties":{"tx":{"type":"number","minimum":-2,"maximum":2},"ty":{"type":"number","minimum":-2,"maximum":2},"scale_x":{"type":"number","minimum":0.01},"scale_y":{"type":"number","minimum":0.01},"rotation_deg":{"type":"number"}}}"#,
    ),
    (
        "CropRect",
        r#"{"type":"object","properties":{"x":{"type":"number","minimum":0,"maximum":1},"y":{"type":"number","minimum":0,"maximum":1},"width":{"type":"number","minimum":0,"maximum":1},"height":{"type":"number","minimum":0,"maximum":1},"aspect":{"$ref_schema":"AspectPreset"}}}"#,
    ),
    (
        "ClipTransition",
        r#"{"type":"object","properties":{"kind":{"type":"string","enum":["None","Crossfade","FadeBlack","FadeWhite","WipeLeft","WipeRight","WipeDown","WipeUp","SlideLeft","SlideRight","ZoomIn","ZoomOut"]},"duration_sec":{"type":"number","minimum":0}}}"#,
    ),
    (
        "VideoPsGrade",
        r#"{"type":"object","properties":{"adjustments":{"$ref_schema":"Adjustments"},"color_grade":{"$ref_schema":"ColorGrade"},"lut_cube":{"type":["string","null"]},"denoise":{"oneOf":[{"type":"null"},{"$ref_schema":"DenoiseProfile"}]},"temporal_denoise":{"type":"number","minimum":0,"maximum":1},"unsharp":{"oneOf":[{"type":"null"},{"$ref_schema":"UnsharpMask"}]},"lens":{"oneOf":[{"type":"null"},{"$ref_schema":"LensCorrection"}]},"blur_radius":{"type":"number","minimum":0},"pixelate_size":{"type":"integer","minimum":0},"glitch_amount":{"type":"number","minimum":0,"maximum":1}}}"#,
    ),
    (
        "MaskKeyframe",
        r#"{"type":"object","required":["time_sec"],"properties":{"time_sec":{"type":"number","minimum":0},"tx":{"type":"number"},"ty":{"type":"number"},"scale_x":{"type":"number"},"scale_y":{"type":"number"},"rotation_deg":{"type":"number"},"opacity":{"type":"number","minimum":0,"maximum":1},"interp":{"type":"string","enum":["Linear","Smooth","Hold"]}}}"#,
    ),
    (
        "MaskShape",
        r#"{"oneOf":[{"type":"object","required":["Rectangle"],"properties":{"Rectangle":{"type":"object","required":["x","y","width","height","corner_radius"],"properties":{"x":{"type":"number","minimum":0,"maximum":1},"y":{"type":"number","minimum":0,"maximum":1},"width":{"type":"number","minimum":0,"maximum":1},"height":{"type":"number","minimum":0,"maximum":1},"corner_radius":{"type":"number","minimum":0,"maximum":1}}}}},{"type":"object","required":["Ellipse"],"properties":{"Ellipse":{"type":"object","required":["cx","cy","rx","ry"],"properties":{"cx":{"type":"number","minimum":0,"maximum":1},"cy":{"type":"number","minimum":0,"maximum":1},"rx":{"type":"number","minimum":0,"maximum":1},"ry":{"type":"number","minimum":0,"maximum":1}}}}},{"type":"object","required":["Polygon"],"properties":{"Polygon":{"type":"object","required":["points"],"properties":{"points":{"$ref_schema":"PointList"}}}}},{"type":"object","required":["LuminosityKey"],"properties":{"LuminosityKey":{"type":"object","required":["min_luma","max_luma","softness"],"properties":{"min_luma":{"type":"number","minimum":0},"max_luma":{"type":"number","minimum":0},"softness":{"type":"number","minimum":0}}}}},{"type":"object","required":["ChromaKey"],"properties":{"ChromaKey":{"type":"object","required":["key_rgb","tolerance","softness","spill_suppress"],"properties":{"key_rgb":{"$ref_schema":"Rgb3"},"tolerance":{"type":"number","minimum":0,"maximum":2},"softness":{"type":"number","minimum":0,"maximum":2},"spill_suppress":{"type":"number","minimum":0,"maximum":1}}}}}]}"#,
    ),
    (
        "VideoMask",
        r#"{"type":"object","required":["name","shape","invert","feather_px","opacity","affect_alpha","keyframes"],"properties":{"id":{"type":"integer","minimum":0},"name":{"type":"string"},"shape":{"$ref_schema":"MaskShape"},"invert":{"type":"boolean"},"feather_px":{"type":"number","minimum":0},"opacity":{"type":"number","minimum":0,"maximum":1},"affect_alpha":{"type":"boolean"},"keyframes":{"type":"array","items":{"$ref_schema":"MaskKeyframe"}}}}"#,
    ),
    (
        "TrackPatch",
        r#"{"type":"object","required":["x","y","width","height"],"properties":{"x":{"type":"number","minimum":0,"maximum":1},"y":{"type":"number","minimum":0,"maximum":1},"width":{"type":"number","minimum":0,"maximum":1},"height":{"type":"number","minimum":0,"maximum":1},"search_radius":{"type":"integer","minimum":0,"maximum":256}}}"#,
    ),
    (
        "VideoExportOptions",
        r#"{"type":"object","properties":{"codec":{"type":"string","enum":["H264","H265","Vp9","ProRes","Gif","PngSequence"]},"width":{"type":"integer","minimum":0},"height":{"type":"integer","minimum":0},"fps":{"type":"number","minimum":0},"crf":{"type":"integer","minimum":0,"maximum":51},"audio_bitrate_kbps":{"type":"integer","minimum":0},"include_audio":{"type":"boolean"},"start_sec":{"type":["number","null"]},"end_sec":{"type":["number","null"]}}}"#,
    ),
    (
        "GradientStop",
        r#"{"type":"object","properties":{"pos":{"type":"number","minimum":0,"maximum":1},"rgba":{"$ref_schema":"Rgba4"},"color":{"$ref_schema":"Rgba4"}}}"#,
    ),
    (
        "MacroParameter",
        r#"{"type":"object","required":["name"],"properties":{"name":{"type":"string","minLength":1},"default":{"type":["string","number","boolean","null","array","object"],"additionalProperties":true},"description":{"type":"string"}}}"#,
    ),
    (
        "MacroQualityGuard",
        r#"{"type":"object","properties":{"if_psnr_lt":{"type":"number","minimum":0},"if_clipped_gt":{"type":"number","minimum":0,"maximum":1},"reference_session_id":{"type":"string","minLength":1},"reference_checkpoint":{"type":"string","minLength":1},"on_trigger":{"type":"string","enum":["run_step","stop","abort_rollback"]},"mode":{"type":"string","enum":["any","all"]}}}"#,
    ),
    (
        "MacroStep",
        r#"{"type":"object","required":["tool"],"properties":{"tool":{"type":"string","minLength":1},"args":{"type":"object","additionalProperties":true},"guard":{"$ref_schema":"MacroQualityGuard"}}}"#,
    ),
    (
        "AgentMacro",
        r#"{"type":"object","required":["name","steps"],"properties":{"version":{"type":"integer","minimum":1,"maximum":1},"name":{"type":"string","minLength":1},"description":{"type":"string"},"parameters":{"type":"array","items":{"$ref_schema":"MacroParameter"}},"steps":{"type":"array","minItems":1,"items":{"$ref_schema":"MacroStep"}},"guard":{"$ref_schema":"MacroQualityGuard"}}}"#,
    ),
];
pub(crate) const TOOL_SPECS: &[(&str, &str, &str, &str)] = &[
    (
        TOOL_SYSTEM_CAPABILITIES,
        "system",
        "List engine version, supported formats, 27 blend modes, 9 stack combiners, codecs, and tool catalog summary.",
        r#"{"type":"object","properties":{}}"#,
    ),
    (
        TOOL_CATALOG_SEARCH,
        "system",
        "Search and filter registered Darkroom AI Agent tools by category and keyword with optional full JSON Schema inclusion.",
        r#"{"type":"object","properties":{"category":{"type":"string"},"keyword":{"type":"string"},"include_schema":{"type":"boolean"},"limit":{"type":"integer","minimum":1,"maximum":500}}}"#,
    ),
    (
        TOOL_CATALOG_EXPORT_OPENAPI,
        "system",
        "Export a complete OpenAPI 3.1.0 JSON specification covering registered Darkroom AI Agent tools, nested schemas and MCP annotations.",
        r#"{"type":"object","properties":{"title":{"type":"string","minLength":1},"version":{"type":"string","minLength":1},"server_url":{"type":"string","minLength":1},"category":{"type":"string"},"include_mcp_annotations":{"type":"boolean"}}}"#,
    ),
    (
        TOOL_PIPELINE_RUN,
        "system",
        "Execute an atomic transactional array of {tool, args} steps on a session with rollback on failure and optional dry_run validation mode.",
        r#"{"type":"object","required":["steps"],"properties":{"session_id":{"type":"string"},"dry_run":{"type":"boolean"},"steps":{"type":"array","minItems":1,"items":{"$ref_schema":"PipelineStep"}}}}"#,
    ),
    (
        TOOL_PIPELINE_BENCHMARK,
        "system",
        "Benchmark a multi-step tool pipeline across one or more iterations, reporting per-step and total wall-clock milliseconds with optional state restoration.",
        r#"{"type":"object","required":["steps"],"properties":{"session_id":{"type":"string"},"steps":{"type":"array","minItems":1,"items":{"$ref_schema":"PipelineStep"}},"iterations":{"type":"integer","minimum":1,"maximum":100},"restore_after":{"type":"boolean"}}}"#,
    ),
    (
        TOOL_AGENT_PLAN_RECIPE,
        "planner",
        "Deterministically plan a validated, executable pipeline.run step array from structured commercial goals and live session telemetry.",
        r#"{"type":"object","required":["goal"],"properties":{"session_id":{"type":"string"},"goal":{"type":"string","enum":["portrait_retouch","portrait_studio","landscape_enhance","raw_landscape_hdr","astro_stretch","astro_narrowband","astro_planetary","product_cleanup","product_white_bg","color_grade_cinematic","low_light_denoise","hdr_tone_map","video_social_cut","video_cinema_grade","video_shorts_9x16","batch_web_export","print_soft_proof","focus_macro_stack","social_thumbnails"]},"intensity":{"type":"number","minimum":0,"maximum":2},"target_aspect":{"$ref_schema":"AspectString"},"export_path":{"type":"string"},"inputs":{"type":"array","minItems":1,"items":{"type":"string","minLength":1}},"output_dir":{"type":"string","minLength":1},"validate":{"type":"boolean"}}}"#,
    ),
    (
        TOOL_BATCH_RUN,
        "automation",
        "Apply a multi-step tool pipeline across local input file paths with optional Rayon concurrency and export each processed result into an output directory.",
        r#"{"type":"object","required":["inputs","output_dir","steps"],"properties":{"inputs":{"type":"array","minItems":1,"items":{"type":"string","minLength":1}},"output_dir":{"type":"string","minLength":1},"steps":{"type":"array","minItems":1,"items":{"$ref_schema":"PipelineStep"}},"export_format":{"type":"string","enum":["png","jpeg","jpg","tiff","webp","exr","fits","psd","psb"]},"export_options":{"$ref_schema":"ExportOptions"},"continue_on_error":{"type":"boolean"},"suffix":{"type":"string"},"concurrency":{"type":"integer","minimum":1,"maximum":32}}}"#,
    ),
    (
        TOOL_PRESET_SAVE,
        "automation",
        "Save a reusable named multi-step pipeline preset/macro into the agent library.",
        r#"{"type":"object","required":["name","steps"],"properties":{"name":{"type":"string","minLength":1},"description":{"type":"string"},"category":{"type":"string"},"steps":{"type":"array","minItems":1,"items":{"$ref_schema":"PipelineStep"}},"overwrite":{"type":"boolean"}}}"#,
    ),
    (
        TOOL_PRESET_LIST,
        "automation",
        "List saved reusable pipeline presets/macros with optional category filtering.",
        r#"{"type":"object","properties":{"category":{"type":"string"}}}"#,
    ),
    (
        TOOL_PRESET_APPLY,
        "automation",
        "Atomically execute a saved preset/macro against the target session with optional dry_run validation.",
        r#"{"type":"object","required":["name"],"properties":{"session_id":{"type":"string"},"name":{"type":"string","minLength":1},"dry_run":{"type":"boolean"}}}"#,
    ),
    (
        TOOL_PRESET_DELETE,
        "automation",
        "Delete a named preset/macro from the agent library.",
        r#"{"type":"object","required":["name"],"properties":{"name":{"type":"string","minLength":1}}}"#,
    ),
    (
        TOOL_MACRO_RECORD_START,
        "macro",
        "Start recording subsequent top-level agent actions into a named macro with optional session filter.",
        r#"{"type":"object","required":["name"],"properties":{"name":{"type":"string","minLength":1},"description":{"type":"string"},"session_id":{"type":"string"},"overwrite":{"type":"boolean"}}}"#,
    ),
    (
        TOOL_MACRO_RECORD_STOP,
        "macro",
        "Stop active macro recording, optionally saving the recorded action sequence and parameter declarations.",
        r#"{"type":"object","properties":{"save":{"type":"boolean"},"parameters":{"type":"array","items":{"$ref_schema":"MacroParameter"}},"guard":{"$ref_schema":"MacroQualityGuard"}}}"#,
    ),
    (
        TOOL_MACRO_LIST,
        "macro",
        "List all saved macros and active recording status.",
        r#"{"type":"object","properties":{"include_steps":{"type":"boolean"}}}"#,
    ),
    (
        TOOL_MACRO_PLAY,
        "macro",
        "Replay a saved macro with {{var}} template substitution, conditional PSNR/clipping quality guards, dry_run validation, or parallel multi-file batch replay.",
        r#"{"type":"object","required":["name"],"properties":{"session_id":{"type":"string"},"name":{"type":"string","minLength":1},"variables":{"type":"object","additionalProperties":true},"dry_run":{"type":"boolean"},"guard":{"$ref_schema":"MacroQualityGuard"},"inputs":{"type":"array","minItems":1,"items":{"type":"string","minLength":1}},"output_dir":{"type":"string","minLength":1},"export_format":{"type":"string","enum":["png","jpeg","jpg","tiff","webp","exr","fits","psd","psb"]},"export_options":{"$ref_schema":"ExportOptions"},"continue_on_error":{"type":"boolean"},"suffix":{"type":"string"},"concurrency":{"type":"integer","minimum":1,"maximum":32}}}"#,
    ),
    (
        TOOL_MACRO_EXPORT_JSON,
        "macro",
        "Export a saved macro definition as portable versioned JSON.",
        r#"{"type":"object","required":["name"],"properties":{"name":{"type":"string","minLength":1}}}"#,
    ),
    (
        TOOL_MACRO_IMPORT_JSON,
        "macro",
        "Import and validate a portable macro definition from a JSON string or structured object.",
        r#"{"type":"object","properties":{"macro_json":{"type":"string","minLength":2},"macro":{"$ref_schema":"AgentMacro"},"name_override":{"type":"string","minLength":1},"overwrite":{"type":"boolean"}}}"#,
    ),
    (
        TOOL_UI_GET_STATE,
        "ui",
        "Read the current Studio UI viewport, focused panel, active tool, comparison state and pending bridge events.",
        r#"{"type":"object","properties":{"drain_events":{"type":"boolean"}}}"#,
    ),
    (
        TOOL_UI_SET_VIEW,
        "ui",
        "Update Studio viewport zoom, pan coordinates, fit_mode and optional bound session ID via the UI bridge.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"zoom":{"type":"number","minimum":0.05,"maximum":64},"pan_x":{"type":"number"},"pan_y":{"type":"number"},"fit_mode":{"type":"string","enum":["fit","fill","actual_pixels","custom"]}}}"#,
    ),
    (
        TOOL_UI_FOCUS_PANEL,
        "ui",
        "Focus a Studio inspector or dock panel and toggle its expanded state via the UI bridge.",
        r#"{"type":"object","required":["panel"],"properties":{"panel":{"type":"string","enum":["develop","layers","scopes","astro","video","export","info","agent","timeline","navigator"]},"expanded":{"type":"boolean"}}}"#,
    ),
    (
        TOOL_UI_SELECT_TOOL,
        "ui",
        "Select an interactive Studio canvas tool and optional brush size/hardness via the UI bridge.",
        r#"{"type":"object","required":["tool"],"properties":{"tool":{"type":"string","enum":["select","move","crop","brush","eraser","healing","clone","lasso","magic_wand","eyedropper","zoom","hand","text","shape"]},"brush_size":{"type":"number","minimum":0.5,"maximum":1024},"brush_hardness":{"type":"number","minimum":0,"maximum":1}}}"#,
    ),
    (
        TOOL_UI_SHOW_COMPARISON,
        "ui",
        "Configure the Studio before/after visual comparison bar (off, split_wipe, side_by_side, toggle_before) via the UI bridge.",
        r#"{"type":"object","required":["mode"],"properties":{"mode":{"type":"string","enum":["off","split_wipe","side_by_side","toggle_before"]},"split_position":{"type":"number","minimum":0,"maximum":1},"reference_checkpoint":{"type":"string","minLength":1},"reference_session_id":{"type":"string","minLength":1}}}"#,
    ),
    (
        TOOL_CHECKPOINT_SAVE,
        "checkpoint",
        "Save a named branching snapshot checkpoint of a photo or video session.",
        r#"{"type":"object","required":["name"],"properties":{"session_id":{"type":"string"},"name":{"type":"string","minLength":1},"description":{"type":"string"},"overwrite":{"type":"boolean"}}}"#,
    ),
    (
        TOOL_CHECKPOINT_LIST,
        "checkpoint",
        "List all named checkpoints stored on a photo or video session.",
        SCHEMA_EMPTY_OBJECT,
    ),
    (
        TOOL_CHECKPOINT_RESTORE,
        "checkpoint",
        "Restore a photo or video session to a named checkpoint while preserving all branching checkpoints.",
        r#"{"type":"object","required":["name"],"properties":{"session_id":{"type":"string"},"name":{"type":"string","minLength":1}}}"#,
    ),
    (
        TOOL_CHECKPOINT_DELETE,
        "checkpoint",
        "Delete a named checkpoint from a photo or video session.",
        r#"{"type":"object","required":["name"],"properties":{"session_id":{"type":"string"},"name":{"type":"string","minLength":1}}}"#,
    ),
    (
        TOOL_SESSION_LIST,
        "session",
        "List all open photo and video sessions with type, dimensions, revision and dirty state.",
        r#"{"type":"object","properties":{}}"#,
    ),
    (
        TOOL_SESSION_CREATE_PHOTO,
        "session",
        "Create a new blank linear RGBA32F photo document session.",
        r#"{"type":"object","required":["width","height"],"properties":{"session_id":{"type":"string"},"width":{"type":"integer","minimum":1},"height":{"type":"integer","minimum":1},"fill_rgba":{"$ref_schema":"Rgba4"}}}"#,
    ),
    (
        TOOL_SESSION_OPEN_FILE,
        "session",
        "Open a photo, PSD/PSB, RAW/DNG, FITS, SER, or .darkroom project from disk into a photo session.",
        r#"{"type":"object","required":["path"],"properties":{"session_id":{"type":"string"},"path":{"type":"string","minLength":1},"psd_compat":{"type":"boolean"}}}"#,
    ),
    (
        TOOL_SESSION_SAVE_PROJECT,
        "session",
        "Save the photo session as a lossless .darkroom project (v3 or Zlib v4).",
        r#"{"type":"object","required":["path"],"properties":{"session_id":{"type":"string"},"path":{"type":"string","minLength":1},"v4":{"type":"boolean"}}}"#,
    ),
    (
        TOOL_SESSION_EXPORT_IMAGE,
        "session",
        "Export the rendered photo session to PNG/TIFF/JPEG/WebP/EXR/FITS/PSD/PSB with full ExportOptions.",
        r#"{"type":"object","required":["path"],"properties":{"session_id":{"type":"string"},"path":{"type":"string","minLength":1},"extension":{"type":"string","enum":["png","jpeg","jpg","tiff","tif","webp","exr","fits","fit","psd","psb"]},"options":{"$ref_schema":"ExportOptions"}}}"#,
    ),
    (
        TOOL_SESSION_CLOSE,
        "session",
        "Close and release an open photo or video session.",
        SCHEMA_EMPTY_OBJECT,
    ),
    (
        TOOL_SESSION_CLONE,
        "session",
        "Duplicate an open photo or video session into a new independent session ID for A/B branching under configured budgets.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"target_session_id":{"type":"string","minLength":1},"include_checkpoints":{"type":"boolean"},"activate":{"type":"boolean"}}}"#,
    ),
    (
        TOOL_SESSION_DIFF_SUMMARY,
        "inspect",
        "Compute a structural diff summary (layers, properties, pixels, tracks, clips, duration) between any two sessions or checkpoints.",
        r#"{"type":"object","properties":{"source_session_id":{"type":"string"},"source_checkpoint":{"type":"string","minLength":1},"target_session_id":{"type":"string"},"target_checkpoint":{"type":"string","minLength":1}}}"#,
    ),
    (
        TOOL_SESSION_UNDO,
        "session",
        "Undo the most recent edit on a photo or video session.",
        SCHEMA_EMPTY_OBJECT,
    ),
    (
        TOOL_SESSION_REDO,
        "session",
        "Redo the most recently undone edit on a photo or video session.",
        SCHEMA_EMPTY_OBJECT,
    ),
    (
        TOOL_SESSION_HISTORY,
        "session",
        "List named history entries or jump directly to a history index.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"seek_index":{"type":"integer","minimum":0}}}"#,
    ),
    (
        TOOL_SESSION_TRANSFER_LAYER,
        "session",
        "Copy a layer (with optional resampling and property/mask preservation) from one photo session into another.",
        r#"{"type":"object","required":["source_session_id"],"properties":{"source_session_id":{"type":"string","minLength":1},"target_session_id":{"type":"string","minLength":1},"layer_index":{"type":"integer","minimum":0},"name":{"type":"string"},"preserve_props":{"type":"boolean"},"resample":{"$ref_schema":"ResampleFilter"}}}"#,
    ),
    (
        TOOL_SESSION_TRANSFER_CLIP,
        "session",
        "Copy a video clip (including referenced memory frame sequences) from one video session into another.",
        r#"{"type":"object","required":["source_session_id","clip_id"],"properties":{"source_session_id":{"type":"string","minLength":1},"target_session_id":{"type":"string","minLength":1},"clip_id":{"type":"integer","minimum":1},"target_track_id":{"type":"integer","minimum":1},"start_sec":{"type":"number","minimum":0}}}"#,
    ),
    (
        TOOL_LAYER_LIST,
        "layer",
        "Inspect all layers with name, visibility, opacity, fill_opacity, blend mode, mask, locks, group, adjustment and style.",
        SCHEMA_EMPTY_OBJECT,
    ),
    (
        TOOL_LAYER_ADD,
        "layer",
        "Add a new solid-color or image-file layer to the photo session.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"name":{"type":"string"},"fill_rgba":{"$ref_schema":"Rgba4"},"path":{"type":"string","minLength":1}}}"#,
    ),
    (
        TOOL_LAYER_DUPLICATE,
        "layer",
        "Duplicate the active layer.",
        SCHEMA_EMPTY_OBJECT,
    ),
    (
        TOOL_LAYER_REMOVE,
        "layer",
        "Delete the active layer.",
        SCHEMA_EMPTY_OBJECT,
    ),
    (
        TOOL_LAYER_SELECT,
        "layer",
        "Select active layer by zero-based index.",
        r#"{"type":"object","required":["index"],"properties":{"session_id":{"type":"string"},"index":{"type":"integer","minimum":0}}}"#,
    ),
    (
        TOOL_LAYER_REORDER,
        "layer",
        "Move the active layer up or down in the layer stack.",
        r#"{"type":"object","required":["direction"],"properties":{"session_id":{"type":"string"},"direction":{"type":"string","enum":["up","down"]}}}"#,
    ),
    (
        TOOL_LAYER_SET_PROPS,
        "layer",
        "Update layer name, visibility, opacity, fill_opacity, 27 blend modes, clipping, lock_alpha, lock_pixels, blend_if or group_id.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"name":{"type":"string"},"visible":{"type":"boolean"},"opacity":{"type":"number","minimum":0,"maximum":1},"fill_opacity":{"type":"number","minimum":0,"maximum":1},"blend":{"$ref_schema":"PhotoBlend"},"clipped":{"type":"boolean"},"lock_alpha":{"type":"boolean"},"lock_pixels":{"type":"boolean"},"blend_if":{"oneOf":[{"type":"null"},{"$ref_schema":"Rgba4"}]},"group_id":{"type":["integer","null"],"minimum":0},"solo":{"type":"boolean"}}}"#,
    ),
    (
        TOOL_LAYER_MERGE_DOWN,
        "layer",
        "Merge the active layer into the layer directly beneath it.",
        SCHEMA_EMPTY_OBJECT,
    ),
    (
        TOOL_LAYER_FLATTEN,
        "layer",
        "Flatten all visible layers into one composite layer.",
        SCHEMA_EMPTY_OBJECT,
    ),
    (
        TOOL_LAYER_ADD_ADJUSTMENT,
        "layer",
        "Add a non-destructive adjustment layer or set/clear adjustment on the active layer (11 PS adjustment types).",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"name":{"type":"string"},"add_new":{"type":"boolean"},"adjustment":{"$ref_schema":"LayerAdjustmentNullable"}}}"#,
    ),
    (
        TOOL_LAYER_SET_STYLE,
        "layer",
        "Attach or clear non-destructive LayerStyle (drop_shadow, outer_glow, stroke) on the active layer.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"style":{"$ref_schema":"LayerStyleNullable"}}}"#,
    ),
    (
        TOOL_LAYER_MASK_ACTION,
        "layer",
        "Create, invert, toggle, load, apply, reveal selection, or remove the active layer mask.",
        r#"{"type":"object","required":["action"],"properties":{"session_id":{"type":"string"},"action":{"type":"string","enum":["add","toggle","invert","remove","apply","reveal_selection","load_mask","mask_selection","clear_selection"]}}}"#,
    ),
    (
        TOOL_LAYER_FREQ_SEP,
        "layer",
        "Split the active layer into a Low-Frequency color/tone layer and a Linear Light High-Frequency texture layer.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"radius":{"type":"integer","minimum":1,"maximum":64}}}"#,
    ),
    (
        TOOL_PAINT_STROKE,
        "paint",
        "Paint a stroke with any of 11 retouch/paint tools (brush, eraser, dodge, burn, smudge, blur, sharpen, sponge_sat, sponge_desat, mask, reveal) with radius, hardness and flow.",
        r#"{"type":"object","required":["points","tool"],"properties":{"session_id":{"type":"string"},"points":{"$ref_schema":"PointList"},"tool":{"type":"string","enum":["brush","eraser","dodge","burn","smudge","blur","sharpen","sponge_sat","sponge_desat","mask","reveal"]},"radius":{"type":"number","minimum":0.5},"hardness":{"type":"number","minimum":0,"maximum":1},"flow":{"type":"number","minimum":0,"maximum":1},"color":{"$ref_schema":"Rgba4"}}}"#,
    ),
    (
        TOOL_PAINT_HEAL_BRUSH,
        "paint",
        "Apply gradient-domain seamless Healing Brush from a source coordinate along destination points.",
        r#"{"type":"object","required":["source","points"],"properties":{"session_id":{"type":"string"},"source":{"$ref_schema":"Point2"},"points":{"$ref_schema":"PointList"},"radius":{"type":"number","minimum":0.5},"hardness":{"type":"number","minimum":0,"maximum":1},"strength":{"type":"number","minimum":0,"maximum":1},"sample_all":{"type":"boolean"}}}"#,
    ),
    (
        TOOL_PAINT_SPOT_HEAL,
        "paint",
        "Automatically spot-heal a blemish at (x, y) from surrounding clean texture.",
        r#"{"type":"object","required":["x","y"],"properties":{"session_id":{"type":"string"},"x":{"type":"integer","minimum":0},"y":{"type":"integer","minimum":0},"radius":{"type":"number","minimum":0.5},"hardness":{"type":"number","minimum":0,"maximum":1}}}"#,
    ),
    (
        TOOL_PAINT_CLONE_STAMP,
        "paint",
        "Clone stamp from source origin along a path (active layer or full composite).",
        r#"{"type":"object","required":["source","points"],"properties":{"session_id":{"type":"string"},"source":{"$ref_schema":"Point2"},"points":{"$ref_schema":"PointList"},"radius":{"type":"number","minimum":0.5},"hardness":{"type":"number","minimum":0,"maximum":1},"opacity":{"type":"number","minimum":0,"maximum":1},"sample_all":{"type":"boolean"}}}"#,
    ),
    (
        TOOL_PAINT_GRADIENT_FILL,
        "paint",
        "Render a multi-stop gradient fill (linear, radial, angular, reflected, diamond) with blend mode and opacity.",
        r#"{"type":"object","required":["start","end","stops"],"properties":{"session_id":{"type":"string"},"start":{"$ref_schema":"Point2"},"end":{"$ref_schema":"Point2"},"shape":{"type":"string","enum":["linear","radial","angular","reflected","diamond"]},"stops":{"type":"array","minItems":2,"items":{"$ref_schema":"GradientStop"}},"opacity":{"type":"number","minimum":0,"maximum":1},"blend":{"$ref_schema":"PhotoBlend"}}}"#,
    ),
    (
        TOOL_PAINT_FILL_SOLID,
        "paint",
        "Fill the active layer or selection with a solid linear RGBA color.",
        r#"{"type":"object","required":["rgba"],"properties":{"session_id":{"type":"string"},"rgba":{"$ref_schema":"Rgba4"}}}"#,
    ),
    (
        TOOL_SELECTION_RECT,
        "selection",
        "Create a rectangular selection.",
        r#"{"type":"object","required":["x","y","width","height"],"properties":{"session_id":{"type":"string"},"x":{"type":"integer","minimum":0},"y":{"type":"integer","minimum":0},"width":{"type":"integer","minimum":1},"height":{"type":"integer","minimum":1}}}"#,
    ),
    (
        TOOL_SELECTION_ELLIPSE,
        "selection",
        "Create an anti-aliased elliptical selection.",
        r#"{"type":"object","required":["x","y","width","height"],"properties":{"session_id":{"type":"string"},"x":{"type":"integer","minimum":0},"y":{"type":"integer","minimum":0},"width":{"type":"integer","minimum":1},"height":{"type":"integer","minimum":1}}}"#,
    ),
    (
        TOOL_SELECTION_LASSO,
        "selection",
        "Create a 4x4 supersampled freehand/polygonal lasso selection.",
        r#"{"type":"object","required":["points"],"properties":{"session_id":{"type":"string"},"points":{"$ref_schema":"PointList"},"op":{"$ref_schema":"SelectionOp"}}}"#,
    ),
    (
        TOOL_SELECTION_MAGIC_WAND,
        "selection",
        "Select pixels matching color at (x, y) with tolerance, contiguous and sample_all options.",
        r#"{"type":"object","required":["x","y"],"properties":{"session_id":{"type":"string"},"x":{"type":"integer","minimum":0},"y":{"type":"integer","minimum":0},"tolerance":{"type":"number","minimum":0,"maximum":1},"contiguous":{"type":"boolean"},"sample_all":{"type":"boolean"},"op":{"$ref_schema":"SelectionOp"}}}"#,
    ),
    (
        TOOL_SELECTION_COLOR_RANGE,
        "selection",
        "Select a linear color range sampled at (x, y) with tolerance and soft falloff.",
        r#"{"type":"object","required":["x","y"],"properties":{"session_id":{"type":"string"},"x":{"type":"integer","minimum":0},"y":{"type":"integer","minimum":0},"tolerance":{"type":"number","minimum":0,"maximum":1},"falloff":{"type":"number","minimum":0,"maximum":1},"contiguous":{"type":"boolean"},"op":{"$ref_schema":"SelectionOp"}}}"#,
    ),
    (
        TOOL_SELECTION_LUMINOSITY,
        "selection",
        "Select pixels within a linear luminance range with smooth feathering.",
        r#"{"type":"object","required":["low","high"],"properties":{"session_id":{"type":"string"},"low":{"type":"number","minimum":0},"high":{"type":"number","minimum":0},"feather":{"type":"number","minimum":0},"intersect":{"type":"boolean"}}}"#,
    ),
    (
        TOOL_SELECTION_GRADIENT,
        "selection",
        "Create a soft linear or radial gradient selection between two pixel points.",
        r#"{"type":"object","required":["start","end"],"properties":{"session_id":{"type":"string"},"start":{"$ref_schema":"Point2"},"end":{"$ref_schema":"Point2"},"shape":{"type":"string","enum":["linear","radial"]},"op":{"$ref_schema":"SelectionOp"}}}"#,
    ),
    (
        TOOL_SELECTION_REFINE,
        "selection",
        "Refine active selection: clear, invert, feather, expand, contract, rim, smooth, border, or edge_refine.",
        r#"{"type":"object","required":["action"],"properties":{"session_id":{"type":"string"},"action":{"type":"string","enum":["clear","invert","feather","expand","contract","rim","smooth","border","edge_refine"]},"radius":{"type":"number","minimum":0},"eps":{"type":"number","minimum":0}}}"#,
    ),
    (
        TOOL_SELECTION_CHANNEL,
        "selection",
        "Save, load, delete, or list named alpha selection channels.",
        r#"{"type":"object","required":["action"],"properties":{"session_id":{"type":"string"},"action":{"type":"string","enum":["list","save","load","delete"]},"name":{"type":"string"},"op":{"$ref_schema":"SelectionOp"}}}"#,
    ),
    (
        TOOL_TRANSFORM_CROP,
        "transform",
        "Crop the entire photo document to a pixel rectangle or trim transparent margins.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"x":{"type":"integer","minimum":0},"y":{"type":"integer","minimum":0},"width":{"type":"integer","minimum":1},"height":{"type":"integer","minimum":1},"trim_opaque":{"type":"boolean"}}}"#,
    ),
    (
        TOOL_TRANSFORM_RESIZE,
        "transform",
        "Resize image dimensions using Nearest, Bilinear, Bicubic or Lanczos3 resampling.",
        r#"{"type":"object","required":["width","height"],"properties":{"session_id":{"type":"string"},"width":{"type":"integer","minimum":1},"height":{"type":"integer","minimum":1},"filter":{"$ref_schema":"ResampleFilter"}}}"#,
    ),
    (
        TOOL_TRANSFORM_CANVAS_SIZE,
        "transform",
        "Change canvas dimensions with 9-point anchor alignment without scaling layer pixels.",
        r#"{"type":"object","required":["width","height"],"properties":{"session_id":{"type":"string"},"width":{"type":"integer","minimum":1},"height":{"type":"integer","minimum":1},"anchor":{"$ref_schema":"CanvasAnchor"},"fill_rgba":{"$ref_schema":"Rgba4"}}}"#,
    ),
    (
        TOOL_TRANSFORM_ROTATE_FLIP,
        "transform",
        "Rotate document 90 degrees clockwise, flip horizontally, flip vertically, or translate active layer.",
        r#"{"type":"object","required":["op"],"properties":{"session_id":{"type":"string"},"op":{"type":"string","enum":["rotate90","flip_x","flip_y","move"]},"dx":{"type":"integer"},"dy":{"type":"integer"}}}"#,
    ),
    (
        TOOL_TRANSFORM_FREE,
        "transform",
        "Apply centered Free Transform (translate, scale, rotate_deg, skew_deg, filter) to the active layer.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"tx":{"type":"number"},"ty":{"type":"number"},"scale_x":{"type":"number"},"scale_y":{"type":"number"},"rotate_deg":{"type":"number"},"skew_x":{"type":"number"},"skew_y":{"type":"number"},"filter":{"$ref_schema":"ResampleFilter"}}}"#,
    ),
    (
        TOOL_TRANSFORM_PERSPECTIVE,
        "transform",
        "Apply a 3x3 perspective homography warp to the active layer.",
        r#"{"type":"object","required":["matrix"],"properties":{"session_id":{"type":"string"},"matrix":{"type":"array","minItems":3,"maxItems":3,"items":{"type":"array","minItems":3,"maxItems":3,"items":{"type":"number"}}},"filter":{"$ref_schema":"ResampleFilter"}}}"#,
    ),
    (
        TOOL_TRANSFORM_LIQUIFY,
        "transform",
        "Apply a Photoshop Liquify stroke (push, bloat, pucker, twirl_cw, twirl_ccw) to the active layer.",
        r#"{"type":"object","required":["points","mode"],"properties":{"session_id":{"type":"string"},"points":{"$ref_schema":"PointList"},"radius":{"type":"number","minimum":1},"strength":{"type":"number","minimum":0,"maximum":2},"mode":{"type":"string","enum":["push","bloat","pucker","twirl_cw","twirl_ccw"]}}}"#,
    ),
    (
        TOOL_DEVELOP_ADJUST,
        "develop",
        "Apply linear-light Develop adjustments, auto levels, background gradient removal, star reduction or gray-card WB.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"adjustments":{"$ref_schema":"Adjustments"},"auto_levels":{"type":"boolean"},"remove_gradient":{"type":"boolean"},"reduce_stars":{"type":"number","minimum":0,"maximum":1},"star_threshold":{"type":"number","minimum":0,"maximum":1},"gray_card":{"type":"array","minItems":2,"maxItems":2,"items":{"type":"integer","minimum":0}}}}"#,
    ),
    (
        TOOL_DEVELOP_COLOR_GRADE,
        "develop",
        "Apply pro ColorGrade (8-band HSL mixer, 3-way color wheels, channel mixer, ACES/AgX/Filmic/Reinhard tone map, grain).",
        r#"{"type":"object","required":["grade"],"properties":{"session_id":{"type":"string"},"grade":{"$ref_schema":"ColorGrade"}}}"#,
    ),
    (
        TOOL_DEVELOP_CURVES,
        "develop",
        "Set non-destructive 4-channel (Master/R/G/B) 5-point tone curves on the active layer.",
        r#"{"type":"object","required":["curves"],"properties":{"session_id":{"type":"string"},"curves":{"type":"array","minItems":4,"maxItems":4,"items":{"type":"array","minItems":5,"maxItems":5,"items":{"type":"number","minimum":0,"maximum":1}}}}}"#,
    ),
    (
        TOOL_DEVELOP_APPLY_LUT,
        "develop",
        "Apply a 3D .cube LUT (inline text or file path) with configurable strength.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"cube_text":{"type":"string"},"path":{"type":"string","minLength":1},"strength":{"type":"number","minimum":0,"maximum":1}}}"#,
    ),
    (
        TOOL_DEVELOP_DENOISE,
        "develop",
        "Apply advanced denoising (non_local_means, wavelet_bayes, guided_filter, gaussian_bilateral) to the active layer.",
        r#"{"type":"object","required":["profile"],"properties":{"session_id":{"type":"string"},"profile":{"$ref_schema":"DenoiseProfile"}}}"#,
    ),
    (
        TOOL_DEVELOP_SHARPEN,
        "develop",
        "Sharpen the active layer via Unsharp Mask or High-Pass overlay sharpening.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"mode":{"type":"string","enum":["unsharp","high_pass"]},"radius":{"type":"number","minimum":0.5,"maximum":32},"amount":{"type":"number","minimum":0,"maximum":5},"threshold":{"type":"number","minimum":0,"maximum":1}}}"#,
    ),
    (
        TOOL_DEVELOP_LENS_CORRECT,
        "develop",
        "Apply optical LensCorrection (radial k1/k2 distortion, lateral CA, vignette, straighten, perspective keystone).",
        r#"{"type":"object","required":["lens"],"properties":{"session_id":{"type":"string"},"lens":{"$ref_schema":"LensCorrection"}}}"#,
    ),
    (
        TOOL_DEVELOP_EXTRACT_BG,
        "develop",
        "Extract and subtract a 2D polynomial sky/lighting background model (degree 1..=3).",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"degree":{"type":"integer","minimum":1,"maximum":3},"subtract":{"type":"boolean"}}}"#,
    ),
    (
        TOOL_DEVELOP_HDR_MERGE,
        "develop",
        "Merge all layers in the photo session into a single scene-linear HDR image using EV offsets or exposure fusion.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"ev_offsets":{"type":"array","items":{"type":"number"}},"fusion":{"type":"boolean"}}}"#,
    ),
    (
        TOOL_DEVELOP_FOCUS_STACK,
        "develop",
        "Focus-stack all layers in the photo session using local sharpness pyramids.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"radius":{"type":"integer","minimum":1}}}"#,
    ),
    (
        TOOL_DEVELOP_RAW_OPEN,
        "develop",
        "Open and develop a camera RAW or DNG file with explicit RawDevelopOptions (WB, exposure EV, highlights, color space, denoise).",
        r#"{"type":"object","required":["path"],"properties":{"session_id":{"type":"string"},"path":{"type":"string","minLength":1},"options":{"$ref_schema":"RawDevelopOptions"}}}"#,
    ),
    (
        TOOL_ASTRO_STACK,
        "astro",
        "Register and stack all document layers with full StackOptions (Planet/Stars/Surface/None, 9 combiners, SkyNorm, ResampleFilter).",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"options":{"$ref_schema":"StackOptions"},"use_selection":{"type":"boolean"}}}"#,
    ),
    (
        TOOL_ASTRO_ANALYZE,
        "astro",
        "Analyze document layers for sharpness quality, decisions and registration offsets without modifying pixels.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"options":{"$ref_schema":"StackOptions"}}}"#,
    ),
    (
        TOOL_ASTRO_ALIGN,
        "astro",
        "Align all layers in the document to the reference frame using Planet, Stars, or Surface registration.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"mode":{"type":"string","enum":["planet","stars","surface","none"]}}}"#,
    ),
    (
        TOOL_ASTRO_DRIZZLE,
        "astro",
        "Perform 2x or 3x subpixel Drizzle supersampling across all layers and create a new session or replace canvas.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"options":{"$ref_schema":"DrizzleOptions"},"output_session_id":{"type":"string"}}}"#,
    ),
    (
        TOOL_ASTRO_DECONVOLVE,
        "astro",
        "Apply Richardson-Lucy PSF deconvolution with optional deringing and OKLab luminance preservation.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"options":{"$ref_schema":"DeconvolveOptions"}}}"#,
    ),
    (
        TOOL_ASTRO_WAVELETS,
        "astro",
        "Apply 6-scale B3 wavelet sharpening/denoising (standard, luma, or OKLab hue-preserving).",
        r#"{"type":"object","required":["gains"],"properties":{"session_id":{"type":"string"},"mode":{"type":"string","enum":["rgb","luma","oklab"]},"gains":{"type":"array","minItems":6,"maxItems":6,"items":{"type":"number"}},"noise":{"type":"array","minItems":6,"maxItems":6,"items":{"type":"number","minimum":0}},"guard":{"type":"number","minimum":0},"denoise":{"type":"number","minimum":0}}}"#,
    ),
    (
        TOOL_ASTRO_STAR_MASK,
        "astro",
        "Detect compact stars and install a star protection selection mask.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"sigma":{"type":"number","minimum":0.5},"radius":{"type":"number","minimum":0.5},"feather":{"type":"number","minimum":0}}}"#,
    ),
    (
        TOOL_ASTRO_MEASURE_STARS,
        "astro",
        "Measure star centroids, FWHM, HFR, eccentricity, flux, SNR and sky noise.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"sigma":{"type":"number","minimum":0.5}}}"#,
    ),
    (
        TOOL_ASTRO_STACK_COMET,
        "astro",
        "Run dual-pass star-aligned + comet-aligned stacking across all layers.",
        r#"{"type":"object","required":["options"],"properties":{"session_id":{"type":"string"},"options":{"$ref_schema":"CometOptions"}}}"#,
    ),
    (
        TOOL_ASTRO_DEROTATE_PLANET,
        "astro",
        "Spherical planetary derotation across timestamped document layers.",
        r#"{"type":"object","required":["options"],"properties":{"session_id":{"type":"string"},"options":{"$ref_schema":"DerotationOptions"}}}"#,
    ),
    (
        TOOL_ASTRO_BUILD_MASTER,
        "astro",
        "Build a Master Bias, Master Dark, or unit-normalized Master Flat frame from document layers.",
        r#"{"type":"object","required":["kind"],"properties":{"session_id":{"type":"string"},"kind":{"type":"string","enum":["bias","dark","flat"]},"combine":{"type":"string","enum":["mean","sigma","median","maximum","trail","winsorized","kappa_sigma","linear_fit","weighted_mean"]}}}"#,
    ),
    (
        TOOL_ASTRO_RGB_DISPERSION,
        "astro",
        "Measure and optionally correct atmospheric RGB dispersion relative to green.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"apply":{"type":"boolean"},"offsets":{"type":"array","minItems":4,"maxItems":4,"items":{"type":"number"}}}}"#,
    ),
    (
        TOOL_VIDEO_CREATE,
        "video",
        "Create a new multi-track video editing timeline session.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"name":{"type":"string"},"width":{"type":"integer","minimum":1},"height":{"type":"integer","minimum":1},"fps":{"type":"number","minimum":1},"aspect":{"$ref_schema":"AspectString"}}}"#,
    ),
    (
        TOOL_VIDEO_OPEN_PROJECT,
        "video",
        "Open a .dvid JSON or legacy .dcut video project from disk or inline text.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"path":{"type":"string","minLength":1},"text":{"type":"string"}}}"#,
    ),
    (
        TOOL_VIDEO_SAVE_PROJECT,
        "video",
        "Save a video timeline session as a .dvid JSON project file.",
        r#"{"type":"object","required":["path"],"properties":{"session_id":{"type":"string"},"path":{"type":"string","minLength":1}}}"#,
    ),
    (
        TOOL_VIDEO_PROBE,
        "video",
        "Probe local video file dimensions, frame rate, duration and audio stream presence.",
        r#"{"type":"object","required":["path"],"properties":{"path":{"type":"string","minLength":1}}}"#,
    ),
    (
        TOOL_VIDEO_ADD_TRACK,
        "video",
        "Add a new video, adjustment, or audio track to the timeline.",
        r#"{"type":"object","required":["name"],"properties":{"session_id":{"type":"string"},"name":{"type":"string","minLength":1},"kind":{"type":"string","enum":["video","adjustment","audio"]}}}"#,
    ),
    (
        TOOL_VIDEO_ADD_CLIP,
        "video",
        "Add a video file, image overlay, solid color, or animated text title clip to a video track.",
        r#"{"type":"object","required":["kind","start_sec","duration_sec"],"properties":{"session_id":{"type":"string"},"track_id":{"type":"integer","minimum":1},"name":{"type":"string"},"kind":{"$ref_schema":"ClipKind"},"start_sec":{"type":"number","minimum":0},"source_in_sec":{"type":"number","minimum":0},"duration_sec":{"type":"number","minimum":0.001}}}"#,
    ),
    (
        TOOL_VIDEO_ADD_AUDIO_CLIP,
        "video",
        "Add an audio clip with gain, pan, and fade-in/fade-out onto a dedicated audio track for multi-track mixing.",
        r#"{"type":"object","required":["path","start_sec","duration_sec"],"properties":{"session_id":{"type":"string"},"track_id":{"type":"integer","minimum":0},"name":{"type":"string"},"path":{"type":"string","minLength":1},"start_sec":{"type":"number","minimum":0},"source_in_sec":{"type":"number","minimum":0},"duration_sec":{"type":"number","minimum":0.001},"gain":{"type":"number","minimum":0},"pan":{"type":"number","minimum":-1,"maximum":1},"fade_in_sec":{"type":"number","minimum":0},"fade_out_sec":{"type":"number","minimum":0},"muted":{"type":"boolean"}}}"#,
    ),
    (
        TOOL_VIDEO_SET_AUDIO_TRACK,
        "video",
        "Update audio track mixer settings (muted, solo, gain, pan).",
        r#"{"type":"object","required":["track_id"],"properties":{"session_id":{"type":"string"},"track_id":{"type":"integer","minimum":1},"muted":{"type":"boolean"},"solo":{"type":"boolean"},"gain":{"type":"number","minimum":0},"pan":{"type":"number","minimum":-1,"maximum":1}}}"#,
    ),
    (
        TOOL_VIDEO_SPLIT_CLIP,
        "video",
        "Split a video clip at a timeline timestamp into two contiguous clips.",
        r#"{"type":"object","required":["clip_id","split_sec"],"properties":{"session_id":{"type":"string"},"clip_id":{"type":"integer","minimum":1},"split_sec":{"type":"number","minimum":0}}}"#,
    ),
    (
        TOOL_VIDEO_TRIM_CLIP,
        "video",
        "Trim a clip's source in/out points and playback speed.",
        r#"{"type":"object","required":["clip_id","source_in_sec","source_out_sec"],"properties":{"session_id":{"type":"string"},"clip_id":{"type":"integer","minimum":1},"source_in_sec":{"type":"number","minimum":0},"source_out_sec":{"type":"number","minimum":0},"speed":{"type":"number","minimum":0.1,"maximum":16}}}"#,
    ),
    (
        TOOL_VIDEO_REMOVE_CLIP,
        "video",
        "Remove a clip from the timeline with optional ripple closing of gaps.",
        r#"{"type":"object","required":["clip_id"],"properties":{"session_id":{"type":"string"},"clip_id":{"type":"integer","minimum":1},"ripple":{"type":"boolean"}}}"#,
    ),
    (
        TOOL_VIDEO_SET_CLIP_PROPS,
        "video",
        "Update clip transform, crop, aspect preset, speed, reversed, freeze_frame, opacity, 27 blend modes, transitions or audio mix.",
        r#"{"type":"object","required":["clip_id"],"properties":{"session_id":{"type":"string"},"clip_id":{"type":"integer","minimum":1},"transform":{"$ref_schema":"ClipTransform"},"crop":{"$ref_schema":"CropRect"},"aspect":{"$ref_schema":"AspectString"},"speed":{"type":"number","minimum":0.1,"maximum":16},"opacity":{"type":"number","minimum":0,"maximum":1},"blend":{"$ref_schema":"BlendMode"},"reversed":{"type":"boolean"},"freeze_frame_sec":{"type":["number","null"]},"transition_in":{"$ref_schema":"ClipTransition"},"transition_out":{"$ref_schema":"ClipTransition"},"muted":{"type":"boolean"},"volume":{"type":"number","minimum":0},"fade_in_sec":{"type":"number","minimum":0},"fade_out_sec":{"type":"number","minimum":0}}}"#,
    ),
    (
        TOOL_VIDEO_SET_CLIP_GRADE,
        "video",
        "Attach full VideoPsGrade (19 Develop, 8-band HSL, 3-way wheels, 3D LUT, spatial & temporal denoise, USM, lens, blur, pixelate, glitch) to a clip.",
        r#"{"type":"object","required":["clip_id","grade"],"properties":{"session_id":{"type":"string"},"clip_id":{"type":"integer","minimum":1},"grade":{"$ref_schema":"VideoPsGrade"}}}"#,
    ),
    (
        TOOL_VIDEO_ADD_MASK,
        "video",
        "Attach a geometric, luminosity, or green/blue-screen ChromaKey mask with optional feathering, invert and animated keyframes to a clip.",
        r#"{"type":"object","required":["clip_id","mask"],"properties":{"session_id":{"type":"string"},"clip_id":{"type":"integer","minimum":1},"mask":{"$ref_schema":"VideoMask"}}}"#,
    ),
    (
        TOOL_VIDEO_TRACK_MOTION,
        "video",
        "Track a normalized patch across rendered clip frames with NCC and optionally attach keyframes to a mask.",
        r#"{"type":"object","required":["clip_id","patch"],"properties":{"session_id":{"type":"string"},"clip_id":{"type":"integer","minimum":1},"mask_id":{"type":"integer","minimum":1},"patch":{"$ref_schema":"TrackPatch"},"frame_count":{"type":"integer","minimum":2,"maximum":120}}}"#,
    ),
    (
        TOOL_VIDEO_RENDER_FRAME,
        "video",
        "Render a timeline frame at time_sec, optionally opening it as a photo session or returning full broadcast scopes.",
        r#"{"type":"object","required":["time_sec"],"properties":{"session_id":{"type":"string"},"time_sec":{"type":"number","minimum":0},"to_photo_session":{"type":"string"},"include_scopes":{"type":"boolean"}}}"#,
    ),
    (
        TOOL_VIDEO_EXPORT,
        "video",
        "Export the rendered multi-track video timeline to H.264, H.265, VP9, ProRes, GIF, or PNG sequence.",
        r#"{"type":"object","required":["output_path"],"properties":{"session_id":{"type":"string"},"output_path":{"type":"string","minLength":1},"options":{"$ref_schema":"VideoExportOptions"}}}"#,
    ),
    (
        TOOL_INSPECT_SUMMARY,
        "inspect",
        "Return full structural summary of the active photo document or video timeline session.",
        SCHEMA_EMPTY_OBJECT,
    ),
    (
        TOOL_INSPECT_SCOPES,
        "inspect",
        "Compute complete multi-dimensional scopes (RGB/Luma histograms, P01..P99, EV dynamic range, HDR excursions, 11-Zone system, waveform, RGB parade, vectorscope).",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"time_sec":{"type":"number","minimum":0},"scope_width":{"type":"integer","minimum":16,"maximum":512},"scope_height":{"type":"integer","minimum":16,"maximum":256},"vectorscope_size":{"type":"integer","minimum":16,"maximum":256}}}"#,
    ),
    (
        TOOL_INSPECT_PROBE_COLOR,
        "inspect",
        "Sample full multi-space color telemetry (Linear RGBA32F, sRGB8/16, Hex, HSL, HSV, Lab, OKLab, CMYK, Luma, EV) at (x, y).",
        r#"{"type":"object","required":["x","y"],"properties":{"session_id":{"type":"string"},"x":{"type":"integer","minimum":0},"y":{"type":"integer","minimum":0},"radius":{"type":"integer","minimum":0,"maximum":64},"time_sec":{"type":"number","minimum":0}}}"#,
    ),
    (
        TOOL_INSPECT_LIGHT_METER,
        "inspect",
        "Compute linear region metering stats (mean, min, max, stddev, pixel count) over the photo document or active selection.",
        SCHEMA_EMPTY_OBJECT,
    ),
    (
        TOOL_INSPECT_COVERAGE,
        "inspect",
        "Compute exact coverage geometry (effective area, positive bounds, weighted centroid) for selection, alpha and mask.",
        SCHEMA_EMPTY_OBJECT,
    ),
    (
        TOOL_INSPECT_METADATA,
        "inspect",
        "Inspect structured EXIF, RAW, FITS, SER, PSD or raster MediaMetadata from a file path.",
        r#"{"type":"object","required":["path"],"properties":{"path":{"type":"string","minLength":1}}}"#,
    ),
    (
        TOOL_INSPECT_PREVIEW_IMAGE,
        "inspect",
        "Render a downscaled PNG or JPEG base64 visual preview of a photo or video frame with optional broadcast scopes overlay.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"max_dim":{"type":"integer","minimum":16,"maximum":2048},"format":{"type":"string","enum":["png","jpeg"]},"jpeg_quality":{"type":"integer","minimum":1,"maximum":100},"time_sec":{"type":"number","minimum":0},"include_scopes_overlay":{"type":"boolean"}}}"#,
    ),
    (
        TOOL_INSPECT_COMPARE_SNAPSHOTS,
        "inspect",
        "Compute exact quantitative visual QA metrics (PSNR dB, SSIM, MSE, MAE, Max Delta, CIEDE2000 mean & P95) between any two sessions or checkpoints.",
        r#"{"type":"object","properties":{"source_session_id":{"type":"string"},"source_checkpoint":{"type":"string","minLength":1},"target_session_id":{"type":"string"},"target_checkpoint":{"type":"string","minLength":1},"time_sec":{"type":"number","minimum":0},"include_alpha":{"type":"boolean"}}}"#,
    ),
];
