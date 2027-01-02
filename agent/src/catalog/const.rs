pub(crate) const TOOL_SYSTEM_CAPABILITIES: &str = "system.capabilities";
pub(crate) const TOOL_PIPELINE_RUN: &str = "pipeline.run";
pub(crate) const TOOL_SESSION_LIST: &str = "session.list";
pub(crate) const TOOL_SESSION_CREATE_PHOTO: &str = "session.create_photo";
pub(crate) const TOOL_SESSION_OPEN_FILE: &str = "session.open_file";
pub(crate) const TOOL_SESSION_SAVE_PROJECT: &str = "session.save_project";
pub(crate) const TOOL_SESSION_EXPORT_IMAGE: &str = "session.export_image";
pub(crate) const TOOL_SESSION_CLOSE: &str = "session.close";
pub(crate) const TOOL_SESSION_UNDO: &str = "session.undo";
pub(crate) const TOOL_SESSION_REDO: &str = "session.redo";
pub(crate) const TOOL_SESSION_HISTORY: &str = "session.history";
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
pub(crate) const SCHEMA_EMPTY_OBJECT: &str =
    r#"{"type":"object","properties":{"session_id":{"type":"string"}}}"#;
pub(crate) const TOOL_SPECS: &[(&str, &str, &str, &str)] = &[
    (
        TOOL_SYSTEM_CAPABILITIES,
        "system",
        "List engine version, supported formats, 27 blend modes, 9 stack combiners, codecs, and tool catalog summary.",
        r#"{"type":"object","properties":{}}"#,
    ),
    (
        TOOL_PIPELINE_RUN,
        "system",
        "Execute an atomic transactional array of {tool, args} steps on a session with automatic rollback on failure.",
        r#"{"type":"object","required":["steps"],"properties":{"session_id":{"type":"string"},"steps":{"type":"array","items":{"type":"object","required":["tool"],"properties":{"tool":{"type":"string"},"args":{"type":"object"}}}}}}"#,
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
        r#"{"type":"object","required":["width","height"],"properties":{"session_id":{"type":"string"},"width":{"type":"integer","minimum":1},"height":{"type":"integer","minimum":1},"fill_rgba":{"type":"array","items":{"type":"number"}}}}"#,
    ),
    (
        TOOL_SESSION_OPEN_FILE,
        "session",
        "Open a photo, PSD/PSB, RAW/DNG, FITS, SER, or .darkroom project from disk into a photo session.",
        r#"{"type":"object","required":["path"],"properties":{"session_id":{"type":"string"},"path":{"type":"string"},"psd_compat":{"type":"boolean"}}}"#,
    ),
    (
        TOOL_SESSION_SAVE_PROJECT,
        "session",
        "Save the photo session as a lossless .darkroom project (v3 or Zlib v4).",
        r#"{"type":"object","required":["path"],"properties":{"session_id":{"type":"string"},"path":{"type":"string"},"v4":{"type":"boolean"}}}"#,
    ),
    (
        TOOL_SESSION_EXPORT_IMAGE,
        "session",
        "Export the rendered photo session to PNG/TIFF/JPEG/WebP/EXR/FITS/PSD/PSB with full ExportOptions.",
        r#"{"type":"object","required":["path"],"properties":{"session_id":{"type":"string"},"path":{"type":"string"},"extension":{"type":"string"},"options":{"type":"object"}}}"#,
    ),
    (
        TOOL_SESSION_CLOSE,
        "session",
        "Close and release an open photo or video session.",
        SCHEMA_EMPTY_OBJECT,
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
        TOOL_LAYER_LIST,
        "layer",
        "Inspect all layers with name, visibility, opacity, fill_opacity, blend mode, mask, locks, group, adjustment and style.",
        SCHEMA_EMPTY_OBJECT,
    ),
    (
        TOOL_LAYER_ADD,
        "layer",
        "Add a new solid-color or image-file layer to the photo session.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"name":{"type":"string"},"fill_rgba":{"type":"array","items":{"type":"number"}},"path":{"type":"string"}}}"#,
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
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"name":{"type":"string"},"visible":{"type":"boolean"},"opacity":{"type":"number"},"fill_opacity":{"type":"number"},"blend":{"type":"string"},"clipped":{"type":"boolean"},"lock_alpha":{"type":"boolean"},"lock_pixels":{"type":"boolean"},"blend_if":{"type":["array","null"]},"group_id":{"type":["integer","null"]},"solo":{"type":"boolean"}}}"#,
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
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"name":{"type":"string"},"add_new":{"type":"boolean"},"adjustment":{"type":["object","null"]}}}"#,
    ),
    (
        TOOL_LAYER_SET_STYLE,
        "layer",
        "Attach or clear non-destructive LayerStyle (drop_shadow, outer_glow, stroke) on the active layer.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"style":{"type":["object","null"]}}}"#,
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
        r#"{"type":"object","required":["points","tool"],"properties":{"session_id":{"type":"string"},"points":{"type":"array"},"tool":{"type":"string"},"radius":{"type":"number"},"hardness":{"type":"number"},"flow":{"type":"number"},"color":{"type":"array"}}}"#,
    ),
    (
        TOOL_PAINT_HEAL_BRUSH,
        "paint",
        "Apply gradient-domain seamless Healing Brush from a source coordinate along destination points.",
        r#"{"type":"object","required":["source","points"],"properties":{"session_id":{"type":"string"},"source":{"type":"array"},"points":{"type":"array"},"radius":{"type":"number"},"hardness":{"type":"number"},"strength":{"type":"number"},"sample_all":{"type":"boolean"}}}"#,
    ),
    (
        TOOL_PAINT_SPOT_HEAL,
        "paint",
        "Automatically spot-heal a blemish at (x, y) from surrounding clean texture.",
        r#"{"type":"object","required":["x","y"],"properties":{"session_id":{"type":"string"},"x":{"type":"integer"},"y":{"type":"integer"},"radius":{"type":"number"},"hardness":{"type":"number"}}}"#,
    ),
    (
        TOOL_PAINT_CLONE_STAMP,
        "paint",
        "Clone stamp from source origin along a path (active layer or full composite).",
        r#"{"type":"object","required":["source","points"],"properties":{"session_id":{"type":"string"},"source":{"type":"array"},"points":{"type":"array"},"radius":{"type":"number"},"hardness":{"type":"number"},"opacity":{"type":"number"},"sample_all":{"type":"boolean"}}}"#,
    ),
    (
        TOOL_PAINT_GRADIENT_FILL,
        "paint",
        "Render a multi-stop gradient fill (linear, radial, angular, reflected, diamond) with blend mode and opacity.",
        r#"{"type":"object","required":["start","end","stops"],"properties":{"session_id":{"type":"string"},"start":{"type":"array"},"end":{"type":"array"},"shape":{"type":"string"},"stops":{"type":"array"},"opacity":{"type":"number"},"blend":{"type":"string"}}}"#,
    ),
    (
        TOOL_PAINT_FILL_SOLID,
        "paint",
        "Fill the active layer or selection with a solid linear RGBA color.",
        r#"{"type":"object","required":["rgba"],"properties":{"session_id":{"type":"string"},"rgba":{"type":"array"}}}"#,
    ),
    (
        TOOL_SELECTION_RECT,
        "selection",
        "Create a rectangular selection.",
        r#"{"type":"object","required":["x","y","width","height"],"properties":{"session_id":{"type":"string"},"x":{"type":"integer"},"y":{"type":"integer"},"width":{"type":"integer"},"height":{"type":"integer"}}}"#,
    ),
    (
        TOOL_SELECTION_ELLIPSE,
        "selection",
        "Create an anti-aliased elliptical selection.",
        r#"{"type":"object","required":["x","y","width","height"],"properties":{"session_id":{"type":"string"},"x":{"type":"integer"},"y":{"type":"integer"},"width":{"type":"integer"},"height":{"type":"integer"}}}"#,
    ),
    (
        TOOL_SELECTION_LASSO,
        "selection",
        "Create a 4x4 supersampled freehand/polygonal lasso selection.",
        r#"{"type":"object","required":["points"],"properties":{"session_id":{"type":"string"},"points":{"type":"array"},"op":{"type":"string"}}}"#,
    ),
    (
        TOOL_SELECTION_MAGIC_WAND,
        "selection",
        "Select pixels matching color at (x, y) with tolerance, contiguous and sample_all options.",
        r#"{"type":"object","required":["x","y"],"properties":{"session_id":{"type":"string"},"x":{"type":"integer"},"y":{"type":"integer"},"tolerance":{"type":"number"},"contiguous":{"type":"boolean"},"sample_all":{"type":"boolean"},"op":{"type":"string"}}}"#,
    ),
    (
        TOOL_SELECTION_COLOR_RANGE,
        "selection",
        "Select a linear color range sampled at (x, y) with tolerance and soft falloff.",
        r#"{"type":"object","required":["x","y"],"properties":{"session_id":{"type":"string"},"x":{"type":"integer"},"y":{"type":"integer"},"tolerance":{"type":"number"},"falloff":{"type":"number"},"contiguous":{"type":"boolean"},"op":{"type":"string"}}}"#,
    ),
    (
        TOOL_SELECTION_LUMINOSITY,
        "selection",
        "Select pixels within a linear luminance range with smooth feathering.",
        r#"{"type":"object","required":["low","high"],"properties":{"session_id":{"type":"string"},"low":{"type":"number"},"high":{"type":"number"},"feather":{"type":"number"},"intersect":{"type":"boolean"}}}"#,
    ),
    (
        TOOL_SELECTION_GRADIENT,
        "selection",
        "Create a soft linear or radial gradient selection between two pixel points.",
        r#"{"type":"object","required":["start","end"],"properties":{"session_id":{"type":"string"},"start":{"type":"array"},"end":{"type":"array"},"shape":{"type":"string"},"op":{"type":"string"}}}"#,
    ),
    (
        TOOL_SELECTION_REFINE,
        "selection",
        "Refine active selection: clear, invert, feather, expand, contract, rim, smooth, border, or edge_refine.",
        r#"{"type":"object","required":["action"],"properties":{"session_id":{"type":"string"},"action":{"type":"string","enum":["clear","invert","feather","expand","contract","rim","smooth","border","edge_refine"]},"radius":{"type":"number"},"eps":{"type":"number"}}}"#,
    ),
    (
        TOOL_SELECTION_CHANNEL,
        "selection",
        "Save, load, delete, or list named alpha selection channels.",
        r#"{"type":"object","required":["action"],"properties":{"session_id":{"type":"string"},"action":{"type":"string","enum":["list","save","load","delete"]},"name":{"type":"string"},"op":{"type":"string"}}}"#,
    ),
    (
        TOOL_TRANSFORM_CROP,
        "transform",
        "Crop the entire photo document to a pixel rectangle or trim transparent margins.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"x":{"type":"integer"},"y":{"type":"integer"},"width":{"type":"integer"},"height":{"type":"integer"},"trim_opaque":{"type":"boolean"}}}"#,
    ),
    (
        TOOL_TRANSFORM_RESIZE,
        "transform",
        "Resize image dimensions using Nearest, Bilinear, Bicubic or Lanczos3 resampling.",
        r#"{"type":"object","required":["width","height"],"properties":{"session_id":{"type":"string"},"width":{"type":"integer"},"height":{"type":"integer"},"filter":{"type":"string"}}}"#,
    ),
    (
        TOOL_TRANSFORM_CANVAS_SIZE,
        "transform",
        "Change canvas dimensions with 9-point anchor alignment without scaling layer pixels.",
        r#"{"type":"object","required":["width","height"],"properties":{"session_id":{"type":"string"},"width":{"type":"integer"},"height":{"type":"integer"},"anchor":{"type":"string"},"fill_rgba":{"type":"array"}}}"#,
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
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"tx":{"type":"number"},"ty":{"type":"number"},"scale_x":{"type":"number"},"scale_y":{"type":"number"},"rotate_deg":{"type":"number"},"skew_x":{"type":"number"},"skew_y":{"type":"number"},"filter":{"type":"string"}}}"#,
    ),
    (
        TOOL_TRANSFORM_PERSPECTIVE,
        "transform",
        "Apply a 3x3 perspective homography warp to the active layer.",
        r#"{"type":"object","required":["matrix"],"properties":{"session_id":{"type":"string"},"matrix":{"type":"array"},"filter":{"type":"string"}}}"#,
    ),
    (
        TOOL_TRANSFORM_LIQUIFY,
        "transform",
        "Apply a Photoshop Liquify stroke (push, bloat, pucker, twirl_cw, twirl_ccw) to the active layer.",
        r#"{"type":"object","required":["points","mode"],"properties":{"session_id":{"type":"string"},"points":{"type":"array"},"radius":{"type":"number"},"strength":{"type":"number"},"mode":{"type":"string"}}}"#,
    ),
    (
        TOOL_DEVELOP_ADJUST,
        "develop",
        "Apply linear-light Develop adjustments, auto levels, background gradient removal, star reduction or gray-card WB.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"adjustments":{"type":"object"},"auto_levels":{"type":"boolean"},"remove_gradient":{"type":"boolean"},"reduce_stars":{"type":"number"},"star_threshold":{"type":"number"},"gray_card":{"type":"array"}}}"#,
    ),
    (
        TOOL_DEVELOP_COLOR_GRADE,
        "develop",
        "Apply pro ColorGrade (8-band HSL mixer, 3-way color wheels, channel mixer, ACES/AgX/Filmic/Reinhard tone map, grain).",
        r#"{"type":"object","required":["grade"],"properties":{"session_id":{"type":"string"},"grade":{"type":"object"}}}"#,
    ),
    (
        TOOL_DEVELOP_CURVES,
        "develop",
        "Set non-destructive 4-channel (Master/R/G/B) 5-point tone curves on the active layer.",
        r#"{"type":"object","required":["curves"],"properties":{"session_id":{"type":"string"},"curves":{"type":"array"}}}"#,
    ),
    (
        TOOL_DEVELOP_APPLY_LUT,
        "develop",
        "Apply a 3D .cube LUT (inline text or file path) with configurable strength.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"cube_text":{"type":"string"},"path":{"type":"string"},"strength":{"type":"number"}}}"#,
    ),
    (
        TOOL_DEVELOP_DENOISE,
        "develop",
        "Apply advanced denoising (non_local_means, wavelet_bayes, guided_filter, gaussian_bilateral) to the active layer.",
        r#"{"type":"object","required":["profile"],"properties":{"session_id":{"type":"string"},"profile":{"type":"object"}}}"#,
    ),
    (
        TOOL_DEVELOP_SHARPEN,
        "develop",
        "Sharpen the active layer via Unsharp Mask or High-Pass overlay sharpening.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"mode":{"type":"string","enum":["unsharp","high_pass"]},"radius":{"type":"number"},"amount":{"type":"number"},"threshold":{"type":"number"}}}"#,
    ),
    (
        TOOL_DEVELOP_LENS_CORRECT,
        "develop",
        "Apply optical LensCorrection (radial k1/k2 distortion, lateral CA, vignette, straighten, perspective keystone).",
        r#"{"type":"object","required":["lens"],"properties":{"session_id":{"type":"string"},"lens":{"type":"object"}}}"#,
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
        r#"{"type":"object","required":["path"],"properties":{"session_id":{"type":"string"},"path":{"type":"string"},"options":{"type":"object"}}}"#,
    ),
    (
        TOOL_ASTRO_STACK,
        "astro",
        "Register and stack all document layers with full StackOptions (Planet/Stars/Surface/None, 9 combiners, SkyNorm, ResampleFilter).",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"options":{"type":"object"},"use_selection":{"type":"boolean"}}}"#,
    ),
    (
        TOOL_ASTRO_ANALYZE,
        "astro",
        "Analyze document layers for sharpness quality, decisions and registration offsets without modifying pixels.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"options":{"type":"object"}}}"#,
    ),
    (
        TOOL_ASTRO_ALIGN,
        "astro",
        "Align all layers in the document to the reference frame using Planet, Stars, or Surface registration.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"mode":{"type":"string"}}}"#,
    ),
    (
        TOOL_ASTRO_DRIZZLE,
        "astro",
        "Perform 2x or 3x subpixel Drizzle supersampling across all layers and create a new session or replace canvas.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"options":{"type":"object"},"output_session_id":{"type":"string"}}}"#,
    ),
    (
        TOOL_ASTRO_DECONVOLVE,
        "astro",
        "Apply Richardson-Lucy PSF deconvolution with optional deringing and OKLab luminance preservation.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"options":{"type":"object"}}}"#,
    ),
    (
        TOOL_ASTRO_WAVELETS,
        "astro",
        "Apply 6-scale B3 wavelet sharpening/denoising (standard, luma, or OKLab hue-preserving).",
        r#"{"type":"object","required":["gains"],"properties":{"session_id":{"type":"string"},"mode":{"type":"string","enum":["rgb","luma","oklab"]},"gains":{"type":"array"},"noise":{"type":"array"},"guard":{"type":"number"},"denoise":{"type":"number"}}}"#,
    ),
    (
        TOOL_ASTRO_STAR_MASK,
        "astro",
        "Detect compact stars and install a star protection selection mask.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"sigma":{"type":"number"},"radius":{"type":"number"},"feather":{"type":"number"}}}"#,
    ),
    (
        TOOL_ASTRO_MEASURE_STARS,
        "astro",
        "Measure star centroids, FWHM, HFR, eccentricity, flux, SNR and sky noise.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"sigma":{"type":"number"}}}"#,
    ),
    (
        TOOL_ASTRO_STACK_COMET,
        "astro",
        "Run dual-pass star-aligned + comet-aligned stacking across all layers.",
        r#"{"type":"object","required":["options"],"properties":{"session_id":{"type":"string"},"options":{"type":"object"}}}"#,
    ),
    (
        TOOL_ASTRO_DEROTATE_PLANET,
        "astro",
        "Spherical planetary derotation across timestamped document layers.",
        r#"{"type":"object","required":["options"],"properties":{"session_id":{"type":"string"},"options":{"type":"object"}}}"#,
    ),
    (
        TOOL_ASTRO_BUILD_MASTER,
        "astro",
        "Build a Master Bias, Master Dark, or unit-normalized Master Flat frame from document layers.",
        r#"{"type":"object","required":["kind"],"properties":{"session_id":{"type":"string"},"kind":{"type":"string","enum":["bias","dark","flat"]},"combine":{"type":"string"}}}"#,
    ),
    (
        TOOL_ASTRO_RGB_DISPERSION,
        "astro",
        "Measure and optionally correct atmospheric RGB dispersion relative to green.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"apply":{"type":"boolean"},"offsets":{"type":"array"}}}"#,
    ),
    (
        TOOL_VIDEO_CREATE,
        "video",
        "Create a new multi-track video editing timeline session.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"name":{"type":"string"},"width":{"type":"integer"},"height":{"type":"integer"},"fps":{"type":"number"},"aspect":{"type":"string"}}}"#,
    ),
    (
        TOOL_VIDEO_OPEN_PROJECT,
        "video",
        "Open a .dvid JSON or legacy .dcut video project from disk or inline text.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"path":{"type":"string"},"text":{"type":"string"}}}"#,
    ),
    (
        TOOL_VIDEO_SAVE_PROJECT,
        "video",
        "Save a video timeline session as a .dvid JSON project file.",
        r#"{"type":"object","required":["path"],"properties":{"session_id":{"type":"string"},"path":{"type":"string"}}}"#,
    ),
    (
        TOOL_VIDEO_PROBE,
        "video",
        "Probe local video file dimensions, frame rate, duration and audio stream presence.",
        r#"{"type":"object","required":["path"],"properties":{"path":{"type":"string"}}}"#,
    ),
    (
        TOOL_VIDEO_ADD_TRACK,
        "video",
        "Add a new video, adjustment, or audio track to the timeline.",
        r#"{"type":"object","required":["name"],"properties":{"session_id":{"type":"string"},"name":{"type":"string"},"kind":{"type":"string","enum":["video","adjustment","audio"]}}}"#,
    ),
    (
        TOOL_VIDEO_ADD_CLIP,
        "video",
        "Add a video file, image overlay, solid color, or animated text title clip to a video track.",
        r#"{"type":"object","required":["kind","start_sec","duration_sec"],"properties":{"session_id":{"type":"string"},"track_id":{"type":"integer"},"name":{"type":"string"},"kind":{"type":"object"},"start_sec":{"type":"number"},"source_in_sec":{"type":"number"},"duration_sec":{"type":"number"}}}"#,
    ),
    (
        TOOL_VIDEO_ADD_AUDIO_CLIP,
        "video",
        "Add an audio clip with gain, pan, and fade-in/fade-out onto a dedicated audio track for multi-track mixing.",
        r#"{"type":"object","required":["path","start_sec","duration_sec"],"properties":{"session_id":{"type":"string"},"track_id":{"type":"integer"},"name":{"type":"string"},"path":{"type":"string"},"start_sec":{"type":"number"},"source_in_sec":{"type":"number"},"duration_sec":{"type":"number"},"gain":{"type":"number"},"pan":{"type":"number"},"fade_in_sec":{"type":"number"},"fade_out_sec":{"type":"number"},"muted":{"type":"boolean"}}}"#,
    ),
    (
        TOOL_VIDEO_SET_AUDIO_TRACK,
        "video",
        "Update audio track mixer settings (muted, solo, gain, pan).",
        r#"{"type":"object","required":["track_id"],"properties":{"session_id":{"type":"string"},"track_id":{"type":"integer"},"muted":{"type":"boolean"},"solo":{"type":"boolean"},"gain":{"type":"number"},"pan":{"type":"number"}}}"#,
    ),
    (
        TOOL_VIDEO_SPLIT_CLIP,
        "video",
        "Split a video clip at a timeline timestamp into two contiguous clips.",
        r#"{"type":"object","required":["clip_id","split_sec"],"properties":{"session_id":{"type":"string"},"clip_id":{"type":"integer"},"split_sec":{"type":"number"}}}"#,
    ),
    (
        TOOL_VIDEO_TRIM_CLIP,
        "video",
        "Trim a clip's source in/out points and playback speed.",
        r#"{"type":"object","required":["clip_id","source_in_sec","source_out_sec"],"properties":{"session_id":{"type":"string"},"clip_id":{"type":"integer"},"source_in_sec":{"type":"number"},"source_out_sec":{"type":"number"},"speed":{"type":"number"}}}"#,
    ),
    (
        TOOL_VIDEO_REMOVE_CLIP,
        "video",
        "Remove a clip from the timeline with optional ripple closing of gaps.",
        r#"{"type":"object","required":["clip_id"],"properties":{"session_id":{"type":"string"},"clip_id":{"type":"integer"},"ripple":{"type":"boolean"}}}"#,
    ),
    (
        TOOL_VIDEO_SET_CLIP_PROPS,
        "video",
        "Update clip transform, crop, aspect preset, speed, reversed, freeze_frame, opacity, 27 blend modes, transitions or audio mix.",
        r#"{"type":"object","required":["clip_id"],"properties":{"session_id":{"type":"string"},"clip_id":{"type":"integer"},"transform":{"type":"object"},"crop":{"type":"object"},"aspect":{"type":"string"},"speed":{"type":"number"},"opacity":{"type":"number"},"blend":{"type":"string"},"reversed":{"type":"boolean"},"freeze_frame_sec":{"type":["number","null"]},"transition_in":{"type":"object"},"transition_out":{"type":"object"},"muted":{"type":"boolean"},"volume":{"type":"number"},"fade_in_sec":{"type":"number"},"fade_out_sec":{"type":"number"}}}"#,
    ),
    (
        TOOL_VIDEO_SET_CLIP_GRADE,
        "video",
        "Attach full VideoPsGrade (19 Develop, 8-band HSL, 3-way wheels, 3D LUT, spatial & temporal denoise, USM, lens, blur, pixelate, glitch) to a clip.",
        r#"{"type":"object","required":["clip_id","grade"],"properties":{"session_id":{"type":"string"},"clip_id":{"type":"integer"},"grade":{"type":"object"}}}"#,
    ),
    (
        TOOL_VIDEO_ADD_MASK,
        "video",
        "Attach a geometric, luminosity, or green/blue-screen ChromaKey mask with optional feathering, invert and animated keyframes to a clip.",
        r#"{"type":"object","required":["clip_id","mask"],"properties":{"session_id":{"type":"string"},"clip_id":{"type":"integer"},"mask":{"type":"object"}}}"#,
    ),
    (
        TOOL_VIDEO_TRACK_MOTION,
        "video",
        "Track a normalized patch across rendered clip frames with NCC and optionally attach keyframes to a mask.",
        r#"{"type":"object","required":["clip_id","patch"],"properties":{"session_id":{"type":"string"},"clip_id":{"type":"integer"},"mask_id":{"type":"integer"},"patch":{"type":"object"},"frame_count":{"type":"integer"}}}"#,
    ),
    (
        TOOL_VIDEO_RENDER_FRAME,
        "video",
        "Render a timeline frame at time_sec, optionally opening it as a photo session or returning full broadcast scopes.",
        r#"{"type":"object","required":["time_sec"],"properties":{"session_id":{"type":"string"},"time_sec":{"type":"number"},"to_photo_session":{"type":"string"},"include_scopes":{"type":"boolean"}}}"#,
    ),
    (
        TOOL_VIDEO_EXPORT,
        "video",
        "Export the rendered multi-track video timeline to H.264, H.265, VP9, ProRes, GIF, or PNG sequence.",
        r#"{"type":"object","required":["output_path"],"properties":{"session_id":{"type":"string"},"output_path":{"type":"string"},"options":{"type":"object"}}}"#,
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
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"time_sec":{"type":"number"},"scope_width":{"type":"integer"},"scope_height":{"type":"integer"},"vectorscope_size":{"type":"integer"}}}"#,
    ),
    (
        TOOL_INSPECT_PROBE_COLOR,
        "inspect",
        "Sample full multi-space color telemetry (Linear RGBA32F, sRGB8/16, Hex, HSL, HSV, Lab, OKLab, CMYK, Luma, EV) at (x, y).",
        r#"{"type":"object","required":["x","y"],"properties":{"session_id":{"type":"string"},"x":{"type":"integer"},"y":{"type":"integer"},"radius":{"type":"integer"},"time_sec":{"type":"number"}}}"#,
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
        r#"{"type":"object","required":["path"],"properties":{"path":{"type":"string"}}}"#,
    ),
];
