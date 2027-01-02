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
pub(crate) const TOOL_LAYER_CREATE_GROUP: &str = "layer.create_group";
pub(crate) const TOOL_LAYER_UNGROUP: &str = "layer.ungroup";
pub(crate) const TOOL_LAYER_SET_GROUP_PROPS: &str = "layer.set_group_props";
pub(crate) const TOOL_LAYER_SET_BLEND_IF: &str = "layer.set_blend_if";
pub(crate) const TOOL_MASK_SET_PROPERTIES: &str = "mask.set_properties";
pub(crate) const TOOL_VECTOR_ADD_SHAPE: &str = "vector.add_shape";
pub(crate) const TOOL_VECTOR_SET_MASK: &str = "vector.set_mask";
pub(crate) const TOOL_VECTOR_STROKE_PATH: &str = "vector.stroke_path";
pub(crate) const TOOL_VECTOR_PATH_TO_SELECTION: &str = "vector.path_to_selection";
pub(crate) const TOOL_TEXT_ADD_LAYER: &str = "text.add_layer";
pub(crate) const TOOL_TEXT_UPDATE_LAYER: &str = "text.update_layer";
pub(crate) const TOOL_TEXT_RASTERIZE_LAYER: &str = "text.rasterize_layer";
pub(crate) const TOOL_SMART_CONVERT_LAYER: &str = "smart.convert_layer";
pub(crate) const TOOL_SMART_ADD_FILTER: &str = "smart.add_filter";
pub(crate) const TOOL_SMART_UPDATE_FILTER: &str = "smart.update_filter";
pub(crate) const TOOL_SMART_REMOVE_FILTER: &str = "smart.remove_filter";
pub(crate) const TOOL_SMART_RASTERIZE_LAYER: &str = "smart.rasterize_layer";
pub(crate) const TOOL_PAINT_BRUSH_PRESET_STROKE: &str = "paint.brush_preset_stroke";
pub(crate) const TOOL_PAINT_FLOOD_FILL: &str = "paint.flood_fill";
pub(crate) const TOOL_PAINT_MIXER_BRUSH: &str = "paint.mixer_brush";
pub(crate) const TOOL_PAINT_PATTERN_STAMP: &str = "paint.pattern_stamp";
pub(crate) const TOOL_RETOUCH_CONTENT_AWARE_FILL: &str = "retouch.content_aware_fill";
pub(crate) const TOOL_SELECT_QUICK: &str = "select.quick";
pub(crate) const TOOL_SELECT_SUBJECT: &str = "select.subject";
pub(crate) const TOOL_SELECT_EDGE_DECONTAMINATE: &str = "select.edge_decontaminate";
pub(crate) const TOOL_TRANSFORM_MESH_WARP: &str = "transform.mesh_warp";
pub(crate) const TOOL_TRANSFORM_PUPPET_WARP: &str = "transform.puppet_warp";
pub(crate) const TOOL_LAYOUT_SET_GUIDES: &str = "layout.set_guides";
pub(crate) const TOOL_LAYOUT_ADD_ARTBOARD: &str = "layout.add_artboard";
pub(crate) const TOOL_LAYOUT_ADD_SLICE: &str = "layout.add_slice";
pub(crate) const TOOL_DEVELOP_LOCAL_ADJUSTMENTS: &str = "develop.local_adjustments";
pub(crate) const TOOL_DEVELOP_CAMERA_CALIBRATION: &str = "develop.camera_calibration";
pub(crate) const TOOL_DEVELOP_TONE_CURVE: &str = "develop.tone_curve";
pub(crate) const TOOL_DEVELOP_AUTO_WB: &str = "develop.auto_wb";
pub(crate) const TOOL_DEVELOP_AUTO_TONE: &str = "develop.auto_tone";
pub(crate) const TOOL_DEVELOP_EXPOSURE_FUSION: &str = "develop.exposure_fusion";
pub(crate) const TOOL_DEVELOP_STITCH_PANORAMA: &str = "develop.stitch_panorama";
pub(crate) const TOOL_DEVELOP_DIAGNOSTIC_OVERLAY: &str = "develop.diagnostic_overlay";
pub(crate) const TOOL_DEVELOP_APPLY_LUT_FILE: &str = "develop.apply_lut_file";
pub(crate) const TOOL_DEVELOP_POST_CROP_VIGNETTE: &str = "develop.post_crop_vignette";
pub(crate) const TOOL_FORMATS_RAW_PREVIEW: &str = "formats.raw_preview";
pub(crate) const TOOL_FORMATS_INSPECT_ICC: &str = "formats.inspect_icc";
pub(crate) const TOOL_FORMATS_INSPECT_XMP: &str = "formats.inspect_xmp";
pub(crate) const TOOL_FORMATS_EXPORT_PDF: &str = "formats.export_pdf";
pub(crate) const TOOL_FORMATS_EXPORT_SVG: &str = "formats.export_svg";
pub(crate) const TOOL_FORMATS_EXPORT_ANIMATION: &str = "formats.export_animation";
pub(crate) const TOOL_FORMATS_ENCODE_EXR: &str = "formats.encode_exr";
pub(crate) const TOOL_ASTRO_STARLESS: &str = "astro.starless";
pub(crate) const TOOL_ASTRO_RECOMPOSE_STARS: &str = "astro.recompose_stars";
pub(crate) const TOOL_ASTRO_SCNR: &str = "astro.scnr";
pub(crate) const TOOL_ASTRO_STRETCH_GHS: &str = "astro.stretch_ghs";
pub(crate) const TOOL_ASTRO_STRETCH_ARCSINH: &str = "astro.stretch_arcsinh";
pub(crate) const TOOL_ASTRO_STRETCH_MTF: &str = "astro.stretch_mtf";
pub(crate) const TOOL_ASTRO_AUTO_STF: &str = "astro.auto_stf";
pub(crate) const TOOL_ASTRO_PCC_COLOR_CALIBRATE: &str = "astro.pcc_color_calibrate";
pub(crate) const TOOL_ASTRO_COSMETIC_CORRECT: &str = "astro.cosmetic_correct";
pub(crate) const TOOL_ASTRO_LOCAL_NORMALIZE: &str = "astro.local_normalize";
pub(crate) const TOOL_ASTRO_MOSAIC_STITCH: &str = "astro.mosaic_stitch";
pub(crate) const TOOL_ASTRO_DECONVOLVE_PSF: &str = "astro.deconvolve_psf";
pub(crate) const TOOL_ASTRO_DRIZZLE_BAYER: &str = "astro.drizzle_bayer";
pub(crate) const TOOL_ASTRO_LUCKY_TELEMETRY: &str = "astro.lucky_telemetry";
pub(crate) const TOOL_ASTRO_COMET_STACK: &str = "astro.comet_stack";
pub(crate) const TOOL_ASTRO_PLANETARY_DEROTATE: &str = "astro.planetary_derotate";
pub(crate) const TOOL_ASTRO_STAR_TILT_DIAGNOSTICS: &str = "astro.star_tilt_diagnostics";
pub(crate) const TOOL_ASTRO_ADAPTIVE_AP_STACK: &str = "astro.adaptive_ap_stack";
pub(crate) const TOOL_VIDEO_SET_KEYFRAME: &str = "video.set_keyframe";
pub(crate) const TOOL_VIDEO_SET_SPEED_RAMP: &str = "video.set_speed_ramp";
pub(crate) const TOOL_VIDEO_AUDIO_DSP: &str = "video.audio_dsp";
pub(crate) const TOOL_VIDEO_MEASURE_LOUDNESS_LUFS: &str = "video.measure_loudness_lufs";
pub(crate) const TOOL_VIDEO_AUDIO_WAVEFORM: &str = "video.audio_waveform";
pub(crate) const TOOL_VIDEO_IMPORT_SUBTITLES: &str = "video.import_subtitles";
pub(crate) const TOOL_VIDEO_EXPORT_SUBTITLES: &str = "video.export_subtitles";
pub(crate) const TOOL_VIDEO_ADD_EFFECT: &str = "video.add_effect";
pub(crate) const TOOL_VIDEO_SET_TRANSITION: &str = "video.set_transition";
pub(crate) const TOOL_VIDEO_CREATE_COMPOUND_CLIP: &str = "video.create_compound_clip";
pub(crate) const TOOL_VIDEO_ADD_MARKER: &str = "video.add_marker";
pub(crate) const TOOL_VIDEO_SET_PROXY: &str = "video.set_proxy";
pub(crate) const TOOL_VIDEO_MULTICAM_SWITCH: &str = "video.multicam_switch";
pub(crate) const TOOL_VIDEO_SLIP_TRIM: &str = "video.slip_trim";
pub(crate) const TOOL_VIDEO_SLIDE_TRIM: &str = "video.slide_trim";
pub(crate) const TOOL_VIDEO_ROLL_TRIM: &str = "video.roll_trim";
pub(crate) const TOOL_VIDEO_RIPPLE_INSERT: &str = "video.ripple_insert";
pub(crate) const TOOL_COMP_SAVE: &str = "comp.save";
pub(crate) const TOOL_COMP_APPLY: &str = "comp.apply";
pub(crate) const TOOL_COMP_REMOVE: &str = "comp.remove";
pub(crate) const TOOL_COMP_LIST: &str = "comp.list";
pub(crate) const TOOL_LAYER_SET_STYLE_VISIBLE: &str = "layer.set_style_visible";
pub(crate) const TOOL_SELECT_COLOR_RANGE: &str = "select.color_range";
pub(crate) const TOOL_SELECT_LUMINOSITY_RANGE: &str = "select.luminosity_range";
pub(crate) const TOOL_SELECT_FOCUS_AREA: &str = "select.focus_area";
pub(crate) const TOOL_FILTER_HIGH_PASS: &str = "filter.high_pass";
pub(crate) const TOOL_FILTER_MOTION_BLUR: &str = "filter.motion_blur";
pub(crate) const TOOL_FILTER_RADIAL_BLUR: &str = "filter.radial_blur";
pub(crate) const TOOL_FILTER_DISPLACEMENT_MAP: &str = "filter.displacement_map";
pub(crate) const TOOL_DEVELOP_FUSED_GRADE: &str = "develop.fused_grade";
pub(crate) const TOOL_DEVELOP_FILM_EMULATION: &str = "develop.film_emulation";
pub(crate) const TOOL_DEVELOP_ORTON_GLOW: &str = "develop.orton_glow";
pub(crate) const TOOL_DEVELOP_TILT_SHIFT_BLUR: &str = "develop.tilt_shift_blur";
pub(crate) const TOOL_DEVELOP_BW_CHANNEL_MIXER: &str = "develop.bw_channel_mixer";
pub(crate) const TOOL_FORMATS_ENCODE_DNG: &str = "formats.encode_dng";
pub(crate) const TOOL_FORMATS_ENCODE_TIFF_MULTIPAGE: &str = "formats.encode_tiff_multipage";
pub(crate) const TOOL_FORMATS_DECODE_TIFF_MULTIPAGE: &str = "formats.decode_tiff_multipage";
pub(crate) const TOOL_FORMATS_INSPECT_BIGTIFF: &str = "formats.inspect_bigtiff";
pub(crate) const TOOL_FORMATS_INSPECT_ISOBMFF: &str = "formats.inspect_isobmff";
pub(crate) const TOOL_ASTRO_STACK_WITH_REJECTION_MAPS: &str = "astro.stack_with_rejection_maps";
pub(crate) const TOOL_ASTRO_BLEND_NARROWBAND: &str = "astro.blend_narrowband";
pub(crate) const TOOL_VIDEO_EXPORT_EDL: &str = "video.export_edl";
pub(crate) const TOOL_VIDEO_IMPORT_EDL: &str = "video.import_edl";
pub(crate) const TOOL_VIDEO_EXPORT_FCPXML: &str = "video.export_fcpxml";
pub(crate) const TOOL_VIDEO_DETECT_SCENE_CUTS: &str = "video.detect_scene_cuts";
pub(crate) const TOOL_VIDEO_DETECT_SILENCE_REGIONS: &str = "video.detect_silence_regions";
pub(crate) const TOOL_VIDEO_SPLIT_AT_TIMESTAMPS: &str = "video.split_at_timestamps";
pub(crate) const TOOL_VIDEO_EXTRACT_FILMSTRIP: &str = "video.extract_filmstrip";
pub(crate) const TOOL_VIDEO_GENERATE_PROXY: &str = "video.generate_proxy";
pub(crate) const TOOL_VIDEO_APPLY_LAYOUT_PRESET: &str = "video.apply_layout_preset";
pub(crate) const TOOL_TRANSFORM_PERSPECTIVE_WARP: &str = "transform.perspective_warp";
pub(crate) const TOOL_RETOUCH_CLONE_STAMP_STROKE: &str = "retouch.clone_stamp_stroke";
pub(crate) const TOOL_RETOUCH_HEALING_BRUSH_STROKE: &str = "retouch.healing_brush_stroke";
pub(crate) const TOOL_RETOUCH_FREQUENCY_SEPARATION: &str = "retouch.frequency_separation";
pub(crate) const TOOL_RETOUCH_MATCH_COLOR: &str = "retouch.match_color";
pub(crate) const TOOL_PAINT_GRADIENT_FILL_PRO: &str = "paint.gradient_fill_pro";
pub(crate) const TOOL_FILTER_LENS_BLUR: &str = "filter.lens_blur";
pub(crate) const TOOL_FILTER_MINIMUM: &str = "filter.minimum";
pub(crate) const TOOL_FILTER_MAXIMUM: &str = "filter.maximum";
pub(crate) const TOOL_INSPECT_LAYER_OPAQUE_BOUNDS: &str = "inspect.layer_opaque_bounds";
pub(crate) const TOOL_EXPORT_ARTBOARDS: &str = "export.artboards";
pub(crate) const TOOL_EXPORT_SLICES: &str = "export.slices";
pub(crate) const TOOL_DEVELOP_EXPORT_CUBE_LUT: &str = "develop.export_cube_lut";
pub(crate) const TOOL_DEVELOP_LENS_BLUR_BOKEH: &str = "develop.lens_blur_bokeh";
pub(crate) const TOOL_DEVELOP_FREQUENCY_SEPARATION_RETOUCH: &str =
    "develop.frequency_separation_retouch";
pub(crate) const TOOL_DEVELOP_UNIFORM_SKIN_TONES: &str = "develop.uniform_skin_tones";
pub(crate) const TOOL_DEVELOP_ESTIMATE_HORIZON_ANGLE: &str = "develop.estimate_horizon_angle";
pub(crate) const TOOL_DEVELOP_CIE_1931_GAMUT: &str = "develop.cie_1931_gamut";
pub(crate) const TOOL_FORMATS_ENCODE_CMYK_TIFF: &str = "formats.encode_cmyk_tiff";
pub(crate) const TOOL_FORMATS_ENCODE_PSD_ICC: &str = "formats.encode_psd_icc";
pub(crate) const TOOL_ASTRO_EXTRACT_BACKGROUND_DBE: &str = "astro.extract_background_dbe";
pub(crate) const TOOL_ASTRO_REDUCE_STARS_MORPH: &str = "astro.reduce_stars_morph";
pub(crate) const TOOL_ASTRO_REPAIR_STAR_CORES: &str = "astro.repair_star_cores";
pub(crate) const TOOL_ASTRO_DECONVOLVE_WIENER_PSF: &str = "astro.deconvolve_wiener_psf";
pub(crate) const TOOL_ASTRO_ALIGN_SURFACE_FFT: &str = "astro.align_surface_fft";
pub(crate) const TOOL_ASTRO_HDR_MULTISCALE_TRANSFORM: &str = "astro.hdr_multiscale_transform";
pub(crate) const TOOL_ASTRO_REPROJECT_WCS_MOSAIC: &str = "astro.reproject_wcs_mosaic";
pub(crate) const TOOL_ASTRO_PROJECT_CATALOG_OBJECTS: &str = "astro.project_catalog_objects";
pub(crate) const TOOL_ASTRO_WCS_TRANSFORM: &str = "astro.wcs_transform";
pub(crate) const TOOL_ASTRO_ESTIMATE_PSF: &str = "astro.estimate_psf";
pub(crate) const TOOL_VIDEO_ADD_TITLE_PRESET: &str = "video.add_title_preset";
pub(crate) const TOOL_VIDEO_MATCH_CLIP_COLOR: &str = "video.match_clip_color";
pub(crate) const TOOL_VIDEO_NORMALIZE_LOUDNESS: &str = "video.normalize_loudness";
pub(crate) const TOOL_VIDEO_DETECT_BEATS: &str = "video.detect_beats";
pub(crate) const TOOL_VIDEO_EXPORT_CHAPTERS: &str = "video.export_chapters";
pub(crate) const TOOL_VIDEO_INSERT_FREEZE_FRAME: &str = "video.insert_freeze_frame";
pub(crate) const TOOL_VIDEO_REVERSE_CLIP: &str = "video.reverse_clip";
pub(crate) const TOOL_VIDEO_AUDIT_HEALTH: &str = "video.audit_health";
pub(crate) const TOOL_VIDEO_MIXDOWN_AUDIO: &str = "video.mixdown_audio";
pub(crate) const TOOL_PARALLEL_EXECUTE: &str = "parallel.execute";
pub(crate) const TOOL_PARALLEL_MAP_SESSIONS: &str = "parallel.map_sessions";
pub(crate) const TOOL_WORKSPACE_OPEN_MANY: &str = "workspace.open_many";
pub(crate) const TOOL_WORKSPACE_LIST_PROJECTS: &str = "workspace.list_projects";
pub(crate) const TOOL_WORKSPACE_MEMORY_STATS: &str = "workspace.memory_stats";
pub(crate) const TOOL_WORKSPACE_TRANSFER_LAYER: &str = "workspace.transfer_layer";
pub(crate) const TOOL_WORKSPACE_TRANSFER_GRADE: &str = "workspace.transfer_grade";
pub(crate) const TOOL_JOBS_SUBMIT: &str = "jobs.submit";
pub(crate) const TOOL_JOBS_STATUS: &str = "jobs.status";
pub(crate) const TOOL_JOBS_AWAIT: &str = "jobs.await";
pub(crate) const TOOL_JOBS_CANCEL: &str = "jobs.cancel";
pub(crate) const TOOL_JOBS_LIST: &str = "jobs.list";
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
        r#"{"type":"object","properties":{"jpeg_quality":{"type":"integer","minimum":1,"maximum":100},"webp_quality":{"type":"integer","minimum":1,"maximum":100},"bit_depth":{"type":"string","enum":["Bits8","Bits16","Float16","Float32"]},"png_speed":{"type":"string","enum":["Fast","Default","Best"]},"flatten_alpha":{"type":"boolean"},"matte_rgb":{"$ref_schema":"Rgb3"},"color_space":{"$ref_schema":"WorkingColorSpace"},"xmp_xml":{"type":"string"},"exr_compression":{"$ref_schema":"ExrCompression"}}}"#,
    ),
    (
        "RawWhiteBalance",
        r#"{"oneOf":[{"type":"string","enum":["AsShot","Auto","Daylight","Cloudy","Tungsten"]},{"type":"object","required":["Custom"],"properties":{"Custom":{"type":"object","required":["kelvin","tint"],"properties":{"kelvin":{"type":"number","minimum":2000,"maximum":15000},"tint":{"type":"number","minimum":-1,"maximum":1}}}}}]}"#,
    ),
    (
        "RawDevelopOptions",
        r#"{"type":"object","properties":{"white_balance":{"$ref_schema":"RawWhiteBalance"},"exposure_ev":{"type":"number","minimum":-5,"maximum":5},"highlight_mode":{"type":"string","enum":["Clip","Blend","Reconstruct","Compress"]},"output_space":{"$ref_schema":"WorkingColorSpace"},"denoise_strength":{"type":"number","minimum":0,"maximum":1},"use_camera_orientation":{"type":"boolean"},"demosaic":{"type":"string","enum":["Auto","Ppg","Ahd","Vng","Rcd","Bilinear","HalfSize"]},"half_size":{"type":"boolean"},"hot_pixel_suppression":{"type":"boolean"}}}"#,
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
        r#"{"type":"object","required":["width","color"],"properties":{"width":{"type":"integer","minimum":1,"maximum":64},"color":{"$ref_schema":"Rgba4"},"position":{"type":"string","enum":["inside","center","outside"]}}}"#,
    ),
    (
        "GlobalLight",
        r#"{"type":"object","properties":{"angle_deg":{"type":"number","minimum":-360,"maximum":360},"altitude_deg":{"type":"number","minimum":0,"maximum":90}}}"#,
    ),
    (
        "InnerShadowStyle",
        r#"{"type":"object","properties":{"offset_x":{"type":"integer"},"offset_y":{"type":"integer"},"blur_radius":{"type":"integer","minimum":0,"maximum":128},"choke":{"type":"number","minimum":0,"maximum":1},"color":{"$ref_schema":"Rgba4"},"blend":{"$ref_schema":"PhotoBlend"},"use_global_light":{"type":"boolean"},"distance":{"type":"number","minimum":0,"maximum":256}}}"#,
    ),
    (
        "InnerGlowStyle",
        r#"{"type":"object","required":["blur_radius","choke","color","blend","source_center"],"properties":{"blur_radius":{"type":"integer","minimum":1,"maximum":128},"choke":{"type":"number","minimum":0,"maximum":1},"color":{"$ref_schema":"Rgba4"},"blend":{"$ref_schema":"PhotoBlend"},"source_center":{"type":"boolean"}}}"#,
    ),
    (
        "BevelEmbossStyle",
        r#"{"type":"object","properties":{"depth":{"type":"number","minimum":0,"maximum":10},"size":{"type":"integer","minimum":1,"maximum":128},"soften":{"type":"integer","minimum":0,"maximum":64},"angle_deg":{"type":"number","minimum":-360,"maximum":360},"altitude_deg":{"type":"number","minimum":0,"maximum":90},"use_global_light":{"type":"boolean"},"highlight_color":{"$ref_schema":"Rgba4"},"shadow_color":{"$ref_schema":"Rgba4"},"highlight_blend":{"$ref_schema":"PhotoBlend"},"shadow_blend":{"$ref_schema":"PhotoBlend"},"inner":{"type":"boolean"}}}"#,
    ),
    (
        "SatinStyle",
        r#"{"type":"object","required":["offset_x","offset_y","blur_radius","color","blend","invert"],"properties":{"offset_x":{"type":"integer"},"offset_y":{"type":"integer"},"blur_radius":{"type":"integer","minimum":0,"maximum":128},"color":{"$ref_schema":"Rgba4"},"blend":{"$ref_schema":"PhotoBlend"},"invert":{"type":"boolean"}}}"#,
    ),
    (
        "ColorOverlayStyle",
        r#"{"type":"object","required":["color","blend"],"properties":{"color":{"$ref_schema":"Rgba4"},"blend":{"$ref_schema":"PhotoBlend"}}}"#,
    ),
    (
        "GradientFillShape",
        r#"{"type":"string","enum":["linear","radial","angle","reflected","diamond"]}"#,
    ),
    (
        "GradientOverlayStyle",
        r#"{"type":"object","required":["start","end","shape","stops","opacity","blend"],"properties":{"start":{"$ref_schema":"Point2"},"end":{"$ref_schema":"Point2"},"shape":{"$ref_schema":"GradientFillShape"},"stops":{"type":"array","minItems":2,"items":{"type":"array","minItems":2,"maxItems":2}},"opacity":{"type":"number","minimum":0,"maximum":1},"blend":{"$ref_schema":"PhotoBlend"}}}"#,
    ),
    (
        "PatternOverlayStyle",
        r#"{"type":"object","required":["width","height","pixels","scale","offset","opacity","blend"],"properties":{"width":{"type":"integer","minimum":1,"maximum":2048},"height":{"type":"integer","minimum":1,"maximum":2048},"pixels":{"type":"array","minItems":1,"items":{"$ref_schema":"Rgba4"}},"scale":{"type":"number","minimum":0.05,"maximum":64},"offset":{"$ref_schema":"Point2"},"opacity":{"type":"number","minimum":0,"maximum":1},"blend":{"$ref_schema":"PhotoBlend"}}}"#,
    ),
    (
        "LayerStyleNullable",
        r#"{"oneOf":[{"type":"null"},{"type":"object","properties":{"global_light":{"$ref_schema":"GlobalLight"},"drop_shadow":{"oneOf":[{"type":"null"},{"$ref_schema":"DropShadowStyle"}]},"outer_glow":{"oneOf":[{"type":"null"},{"$ref_schema":"GlowStyle"}]},"stroke":{"oneOf":[{"type":"null"},{"$ref_schema":"StrokeStyle"}]},"inner_shadow":{"oneOf":[{"type":"null"},{"$ref_schema":"InnerShadowStyle"}]},"inner_glow":{"oneOf":[{"type":"null"},{"$ref_schema":"InnerGlowStyle"}]},"bevel_emboss":{"oneOf":[{"type":"null"},{"$ref_schema":"BevelEmbossStyle"}]},"satin":{"oneOf":[{"type":"null"},{"$ref_schema":"SatinStyle"}]},"color_overlay":{"oneOf":[{"type":"null"},{"$ref_schema":"ColorOverlayStyle"}]},"gradient_overlay":{"oneOf":[{"type":"null"},{"$ref_schema":"GradientOverlayStyle"}]},"pattern_overlay":{"oneOf":[{"type":"null"},{"$ref_schema":"PatternOverlayStyle"}]}}}]}"#,
    ),
    (
        "LayerAdjustmentNullable",
        r#"{"oneOf":[{"type":"null"},{"type":"object","required":["kind","exposure","offset","gamma"],"properties":{"kind":{"const":"exposure"},"exposure":{"type":"number","minimum":-10,"maximum":10},"offset":{"type":"number","minimum":-1,"maximum":1},"gamma":{"type":"number","minimum":0.1,"maximum":10}}},{"type":"object","required":["kind","brightness","contrast"],"properties":{"kind":{"const":"brightness_contrast"},"brightness":{"type":"number","minimum":-1,"maximum":1},"contrast":{"type":"number","minimum":-1,"maximum":1}}},{"type":"object","required":["kind","black","gamma","white","out_black","out_white"],"properties":{"kind":{"const":"levels"},"black":{"type":"number","minimum":0,"maximum":1},"gamma":{"type":"number","minimum":0.1,"maximum":10},"white":{"type":"number","minimum":0,"maximum":1},"out_black":{"type":"number","minimum":0,"maximum":1},"out_white":{"type":"number","minimum":0,"maximum":1}}},{"type":"object","required":["kind","master","red","green","blue"],"properties":{"kind":{"const":"levels_channels"},"master":{"type":"array","minItems":5,"maxItems":5,"items":{"type":"number"}},"red":{"type":"array","minItems":5,"maxItems":5,"items":{"type":"number"}},"green":{"type":"array","minItems":5,"maxItems":5,"items":{"type":"number"}},"blue":{"type":"array","minItems":5,"maxItems":5,"items":{"type":"number"}}}},{"type":"object","required":["kind","hue","saturation","lightness"],"properties":{"kind":{"const":"hsl"},"hue":{"type":"number","minimum":-180,"maximum":180},"saturation":{"type":"number","minimum":-1,"maximum":1},"lightness":{"type":"number","minimum":-1,"maximum":1}}},{"type":"object","required":["kind","master","bands","colorize"],"properties":{"kind":{"const":"hsl_channels"},"master":{"$ref_schema":"Rgb3"},"bands":{"type":"array","minItems":6,"maxItems":6,"items":{"$ref_schema":"Rgb3"}},"colorize":{"type":"boolean"}}},{"type":"object","required":["kind","shadows","midtones","highlights"],"properties":{"kind":{"const":"color_balance"},"shadows":{"$ref_schema":"Rgb3"},"midtones":{"$ref_schema":"Rgb3"},"highlights":{"$ref_schema":"Rgb3"}}},{"type":"object","required":["kind","shadows","midtones","highlights","preserve_luminosity"],"properties":{"kind":{"const":"color_balance_ex"},"shadows":{"$ref_schema":"Rgb3"},"midtones":{"$ref_schema":"Rgb3"},"highlights":{"$ref_schema":"Rgb3"},"preserve_luminosity":{"type":"boolean"}}},{"type":"object","required":["kind","weights"],"properties":{"kind":{"const":"black_and_white"},"weights":{"type":"array","minItems":6,"maxItems":6,"items":{"type":"number","minimum":-2,"maximum":3}}}},{"type":"object","required":["kind","low","mid","high"],"properties":{"kind":{"const":"gradient_map"},"low":{"$ref_schema":"Rgb3"},"mid":{"$ref_schema":"Rgb3"},"high":{"$ref_schema":"Rgb3"}}},{"type":"object","required":["kind","stops"],"properties":{"kind":{"const":"gradient_map_stops"},"stops":{"type":"array","minItems":2,"items":{"type":"array","minItems":2,"maxItems":2}}}},{"type":"object","required":["kind"],"properties":{"kind":{"const":"invert"}}},{"type":"object","required":["kind","level"],"properties":{"kind":{"const":"threshold"},"level":{"type":"number","minimum":0,"maximum":1}}},{"type":"object","required":["kind","levels"],"properties":{"kind":{"const":"posterize"},"levels":{"type":"integer","minimum":2,"maximum":255}}},{"type":"object","required":["kind","vibrance","saturation"],"properties":{"kind":{"const":"vibrance"},"vibrance":{"type":"number","minimum":-1,"maximum":1},"saturation":{"type":"number","minimum":-1,"maximum":1}}},{"type":"object","required":["kind","master","red","green","blue"],"properties":{"kind":{"const":"curves"},"master":{"type":"array","items":{"$ref_schema":"Point2"}},"red":{"type":"array","items":{"$ref_schema":"Point2"}},"green":{"type":"array","items":{"$ref_schema":"Point2"}},"blue":{"type":"array","items":{"$ref_schema":"Point2"}}}},{"type":"object","required":["kind","red","green","blue","monochrome"],"properties":{"kind":{"const":"channel_mixer"},"red":{"$ref_schema":"Rgba4"},"green":{"$ref_schema":"Rgba4"},"blue":{"$ref_schema":"Rgba4"},"monochrome":{"type":"boolean"}}},{"type":"object","required":["kind","method_absolute","adjustments"],"properties":{"kind":{"const":"selective_color"},"method_absolute":{"type":"boolean"},"adjustments":{"type":"array","minItems":9,"maxItems":9,"items":{"$ref_schema":"Rgba4"}}}},{"type":"object","required":["kind","color","density","preserve_luminosity"],"properties":{"kind":{"const":"photo_filter"},"color":{"$ref_schema":"Rgb3"},"density":{"type":"number","minimum":0,"maximum":1},"preserve_luminosity":{"type":"boolean"}}},{"type":"object","required":["kind","title","size","is_3d","domain_min","domain_max","data"],"properties":{"kind":{"const":"color_lookup"},"title":{"type":"string"},"size":{"type":"integer","minimum":2,"maximum":65},"is_3d":{"type":"boolean"},"domain_min":{"$ref_schema":"Rgb3"},"domain_max":{"$ref_schema":"Rgb3"},"data":{"type":"array","minItems":2,"items":{"$ref_schema":"Rgb3"}}}},{"type":"object","required":["kind","color"],"properties":{"kind":{"const":"solid_color_fill"},"color":{"$ref_schema":"Rgba4"}}},{"type":"object","required":["kind","start","end","shape","stops"],"properties":{"kind":{"const":"gradient_fill_layer"},"start":{"$ref_schema":"Point2"},"end":{"$ref_schema":"Point2"},"shape":{"$ref_schema":"GradientFillShape"},"stops":{"type":"array","minItems":2,"items":{"type":"array","minItems":2,"maxItems":2}}}},{"type":"object","required":["kind","width","height","pixels","scale","offset"],"properties":{"kind":{"const":"pattern_fill_layer"},"width":{"type":"integer","minimum":1,"maximum":2048},"height":{"type":"integer","minimum":1,"maximum":2048},"pixels":{"type":"array","minItems":1,"items":{"$ref_schema":"Rgba4"}},"scale":{"type":"number","minimum":0.05,"maximum":64},"offset":{"$ref_schema":"Point2"}}}]}"#,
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
        "TransitionKind",
        r#"{"type":"string","enum":["None","Crossfade","Dissolve","FadeBlack","FadeWhite","DipBlack","DipWhite","WipeLeft","WipeRight","WipeDown","WipeUp","FeatheredWipe","IrisCircle","ClockWipe","LumaMatte","SlideLeft","SlideRight","PushLeft","PushRight","PushUp","PushDown","WhipPan","ZoomIn","ZoomOut"]}"#,
    ),
    (
        "ClipTransition",
        r#"{"type":"object","properties":{"kind":{"$ref_schema":"TransitionKind"},"duration_sec":{"type":"number","minimum":0}}}"#,
    ),
    (
        "KeyframeInterp",
        r#"{"oneOf":[{"type":"string","enum":["Linear","Smooth","Hold"]},{"type":"object","required":["Bezier"],"properties":{"Bezier":{"type":"object","required":["out_x","out_y","in_x","in_y"],"properties":{"out_x":{"type":"number","minimum":0,"maximum":1},"out_y":{"type":"number"},"in_x":{"type":"number","minimum":0,"maximum":1},"in_y":{"type":"number"}}}}}]}"#,
    ),
    (
        "VideoPsGrade",
        r#"{"type":"object","properties":{"adjustments":{"$ref_schema":"Adjustments"},"color_grade":{"$ref_schema":"ColorGrade"},"lut_cube":{"type":["string","null"]},"denoise":{"oneOf":[{"type":"null"},{"$ref_schema":"DenoiseProfile"}]},"temporal_denoise":{"type":"number","minimum":0,"maximum":1},"unsharp":{"oneOf":[{"type":"null"},{"$ref_schema":"UnsharpMask"}]},"lens":{"oneOf":[{"type":"null"},{"$ref_schema":"LensCorrection"}]},"blur_radius":{"type":"number","minimum":0},"pixelate_size":{"type":"integer","minimum":0},"glitch_amount":{"type":"number","minimum":0,"maximum":1}}}"#,
    ),
    (
        "MaskKeyframe",
        r#"{"type":"object","required":["time_sec"],"properties":{"time_sec":{"type":"number","minimum":0},"tx":{"type":"number"},"ty":{"type":"number"},"scale_x":{"type":"number"},"scale_y":{"type":"number"},"rotation_deg":{"type":"number"},"opacity":{"type":"number","minimum":0,"maximum":1},"interp":{"$ref_schema":"KeyframeInterp"}}}"#,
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
        r#"{"type":"object","properties":{"codec":{"type":"string","enum":["H264","H265","Vp9","ProRes","Av1","DnxHr","Gif","PngSequence","AudioWav","AudioAac","AudioFlac"]},"width":{"type":"integer","minimum":0},"height":{"type":"integer","minimum":0},"fps":{"type":"number","minimum":0},"crf":{"type":"integer","minimum":0,"maximum":51},"audio_bitrate_kbps":{"type":"integer","minimum":0},"include_audio":{"type":"boolean"},"start_sec":{"type":["number","null"]},"end_sec":{"type":["number","null"]},"bit_depth":{"type":"string","enum":["Bit8","Bit10","Bit10Hdr"]},"hw_accel":{"type":"string","enum":["Software","Auto","VideoToolbox","Nvenc","Vaapi"]},"video_bitrate_kbps":{"type":["integer","null"],"minimum":1},"preset":{"type":"string","enum":["Default","Ultrafast","Superfast","Veryfast","Faster","Fast","Medium","Slow","Slower","Veryslow"]}}}"#,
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
    (
        "BlendIfChannel",
        r#"{"type":"object","properties":{"this_layer":{"$ref_schema":"Rgba4"},"underlying_layer":{"$ref_schema":"Rgba4"}}}"#,
    ),
    (
        "BlendIfConfig",
        r#"{"type":"object","properties":{"gray":{"$ref_schema":"BlendIfChannel"},"red":{"$ref_schema":"BlendIfChannel"},"green":{"$ref_schema":"BlendIfChannel"},"blue":{"$ref_schema":"BlendIfChannel"}}}"#,
    ),
    (
        "BezierNode",
        r#"{"type":"object","required":["anchor","in_handle","out_handle"],"properties":{"anchor":{"$ref_schema":"Point2"},"in_handle":{"$ref_schema":"Point2"},"out_handle":{"$ref_schema":"Point2"}}}"#,
    ),
    (
        "VectorPath",
        r#"{"type":"object","required":["nodes","closed"],"properties":{"nodes":{"type":"array","minItems":2,"items":{"$ref_schema":"BezierNode"}},"closed":{"type":"boolean"}}}"#,
    ),
    (
        "VectorPrimitive",
        r#"{"oneOf":[{"type":"object","required":["kind","x","y","width","height"],"properties":{"kind":{"const":"rect"},"x":{"type":"number"},"y":{"type":"number"},"width":{"type":"number","minimum":0.01},"height":{"type":"number","minimum":0.01}}},{"type":"object","required":["kind","cx","cy","rx","ry"],"properties":{"kind":{"const":"ellipse"},"cx":{"type":"number"},"cy":{"type":"number"},"rx":{"type":"number","minimum":0.01},"ry":{"type":"number","minimum":0.01}}},{"type":"object","required":["kind","vertices"],"properties":{"kind":{"const":"polygon"},"vertices":{"type":"array","minItems":2,"items":{"$ref_schema":"Point2"}},"closed":{"type":"boolean"}}}]}"#,
    ),
    (
        "ShapeLayer",
        r#"{"type":"object","properties":{"paths":{"type":"array","items":{"type":"array","minItems":2,"maxItems":2}},"fill_color":{"oneOf":[{"type":"null"},{"$ref_schema":"Rgba4"}]},"stroke_color":{"oneOf":[{"type":"null"},{"$ref_schema":"Rgba4"}]},"stroke_width":{"type":"number","minimum":0,"maximum":256},"even_odd":{"type":"boolean"}}}"#,
    ),
    (
        "VectorMask",
        r#"{"type":"object","properties":{"paths":{"type":"array","items":{"type":"array","minItems":2,"maxItems":2}},"enabled":{"type":"boolean"},"inverted":{"type":"boolean"},"feather":{"type":"number","minimum":0,"maximum":512},"density":{"type":"number","minimum":0,"maximum":1},"even_odd":{"type":"boolean"}}}"#,
    ),
    (
        "TextLayerData",
        r#"{"type":"object","required":["text"],"properties":{"text":{"type":"string"},"origin":{"$ref_schema":"Point2"},"font_size":{"type":"number","minimum":4,"maximum":512},"tracking":{"type":"number","minimum":-128,"maximum":256},"leading":{"type":"number","minimum":0.5,"maximum":4},"align":{"type":"string","enum":["left","center","right"]},"wrap_width":{"type":["number","null"],"minimum":1},"fill_color":{"$ref_schema":"Rgba4"},"stroke_color":{"oneOf":[{"type":"null"},{"$ref_schema":"Rgba4"}]},"stroke_width":{"type":"number","minimum":0,"maximum":64}}}"#,
    ),
    (
        "SmartFilterKind",
        r#"{"oneOf":[{"type":"object","required":["gaussian_blur"],"properties":{"gaussian_blur":{"type":"object","required":["radius"],"properties":{"radius":{"type":"number","minimum":0,"maximum":256}}}}},{"type":"object","required":["unsharp_mask"],"properties":{"unsharp_mask":{"type":"object","required":["amount","radius","threshold"],"properties":{"amount":{"type":"number","minimum":0,"maximum":5},"radius":{"type":"number","minimum":0.1,"maximum":256},"threshold":{"type":"number","minimum":0,"maximum":1}}}}},{"type":"object","required":["high_pass"],"properties":{"high_pass":{"type":"object","required":["radius"],"properties":{"radius":{"type":"number","minimum":0.1,"maximum":256}}}}},{"type":"object","required":["motion_blur"],"properties":{"motion_blur":{"type":"object","required":["angle_deg","distance"],"properties":{"angle_deg":{"type":"number","minimum":-360,"maximum":360},"distance":{"type":"number","minimum":0,"maximum":256}}}}},{"type":"object","required":["radial_blur"],"properties":{"radial_blur":{"type":"object","required":["center","amount","zoom"],"properties":{"center":{"$ref_schema":"Point2"},"amount":{"type":"number","minimum":0,"maximum":100},"zoom":{"type":"boolean"}}}}},{"type":"object","required":["add_noise"],"properties":{"add_noise":{"type":"object","required":["amount","gaussian","monochromatic","seed"],"properties":{"amount":{"type":"number","minimum":0,"maximum":2},"gaussian":{"type":"boolean"},"monochromatic":{"type":"boolean"},"seed":{"type":"integer","minimum":0}}}}},{"type":"object","required":["median"],"properties":{"median":{"type":"object","required":["radius"],"properties":{"radius":{"type":"integer","minimum":1,"maximum":16}}}}},{"type":"object","required":["emboss"],"properties":{"emboss":{"type":"object","required":["angle_deg","height","amount"],"properties":{"angle_deg":{"type":"number","minimum":-360,"maximum":360},"height":{"type":"integer","minimum":1,"maximum":32},"amount":{"type":"number","minimum":0,"maximum":10}}}}},{"type":"object","required":["displacement_map"],"properties":{"displacement_map":{"type":"object","required":["scale_x","scale_y","wrap","map_width","map_height","map_rg"],"properties":{"scale_x":{"type":"number","minimum":-512,"maximum":512},"scale_y":{"type":"number","minimum":-512,"maximum":512},"wrap":{"type":"boolean"},"map_width":{"type":"integer","minimum":1,"maximum":4096},"map_height":{"type":"integer","minimum":1,"maximum":4096},"map_rg":{"type":"array","minItems":1,"items":{"$ref_schema":"Point2"}}}}}},{"type":"object","required":["lens_blur"],"properties":{"lens_blur":{"type":"object","required":["radius","blades","rotation_deg","specular_brightness","specular_threshold"],"properties":{"radius":{"type":"number","minimum":0,"maximum":32},"blades":{"type":"integer","minimum":0,"maximum":12},"rotation_deg":{"type":"number","minimum":-360,"maximum":360},"specular_brightness":{"type":"number","minimum":0,"maximum":1},"specular_threshold":{"type":"number","minimum":0,"maximum":10}}}}},{"type":"object","required":["minimum"],"properties":{"minimum":{"type":"object","required":["radius"],"properties":{"radius":{"type":"integer","minimum":0,"maximum":64}}}}},{"type":"object","required":["maximum"],"properties":{"maximum":{"type":"object","required":["radius"],"properties":{"radius":{"type":"integer","minimum":0,"maximum":64}}}}}]}"#,
    ),
    (
        "SmartFilter",
        r#"{"type":"object","required":["kind"],"properties":{"kind":{"$ref_schema":"SmartFilterKind"},"blend":{"$ref_schema":"PhotoBlend"},"opacity":{"type":"number","minimum":0,"maximum":1},"enabled":{"type":"boolean"}}}"#,
    ),
    (
        "BrushPreset",
        r#"{"type":"object","properties":{"radius":{"type":"number","minimum":0.5,"maximum":256},"hardness":{"type":"number","minimum":0,"maximum":1},"roundness":{"type":"number","minimum":0.05,"maximum":1},"angle_deg":{"type":"number","minimum":-360,"maximum":360},"spacing":{"type":"number","minimum":0.05,"maximum":5},"scatter":{"type":"number","minimum":0,"maximum":5},"size_jitter":{"type":"number","minimum":0,"maximum":1},"opacity_jitter":{"type":"number","minimum":0,"maximum":1},"flow_jitter":{"type":"number","minimum":0,"maximum":1},"opacity":{"type":"number","minimum":0,"maximum":1},"flow":{"type":"number","minimum":0,"maximum":1},"blend":{"$ref_schema":"PhotoBlend"},"tonal_range":{"type":"string","enum":["shadows","midtones","highlights"]},"seed":{"type":"integer","minimum":0}}}"#,
    ),
    (
        "MixerBrushConfig",
        r#"{"type":"object","properties":{"preset":{"$ref_schema":"BrushPreset"},"wetness":{"type":"number","minimum":0,"maximum":1},"load":{"type":"number","minimum":0,"maximum":1},"mix":{"type":"number","minimum":0,"maximum":1},"pickup_color":{"$ref_schema":"Rgba4"}}}"#,
    ),
    (
        "Guide",
        r#"{"type":"object","required":["orientation","position"],"properties":{"orientation":{"type":"string","enum":["horizontal","vertical"]},"position":{"type":"number"},"color":{"$ref_schema":"Rgba4"}}}"#,
    ),
    (
        "GridConfig",
        r#"{"type":"object","properties":{"enabled":{"type":"boolean"},"spacing":{"type":"number","minimum":1,"maximum":4096},"subdivisions":{"type":"integer","minimum":1,"maximum":64},"color":{"$ref_schema":"Rgba4"}}}"#,
    ),
    (
        "Artboard",
        r#"{"type":"object","required":["id","name","x","y","width","height"],"properties":{"id":{"type":"integer","minimum":1},"name":{"type":"string","minLength":1},"x":{"type":"integer"},"y":{"type":"integer"},"width":{"type":"integer","minimum":1},"height":{"type":"integer","minimum":1},"background":{"oneOf":[{"type":"null"},{"$ref_schema":"Rgba4"}]}}}"#,
    ),
    (
        "Slice",
        r#"{"type":"object","required":["id","name","x","y","width","height"],"properties":{"id":{"type":"integer","minimum":1},"name":{"type":"string","minLength":1},"x":{"type":"integer","minimum":0},"y":{"type":"integer","minimum":0},"width":{"type":"integer","minimum":1},"height":{"type":"integer","minimum":1},"url":{"type":"string"}}}"#,
    ),
    (
        "BrushDab",
        r#"{"type":"object","properties":{"x":{"type":"number"},"y":{"type":"number"},"radius":{"type":"number","minimum":0.001},"hardness":{"type":"number","minimum":0,"maximum":1},"flow":{"type":"number","minimum":0,"maximum":1}}}"#,
    ),
    (
        "LocalMask",
        r#"{"oneOf":[{"type":"object","required":["radial_gradient"],"properties":{"radial_gradient":{"type":"object","required":["center_x","center_y","radius_x","radius_y","rotation_deg","feather","invert","opacity"],"properties":{"center_x":{"type":"number"},"center_y":{"type":"number"},"radius_x":{"type":"number","minimum":0.0001},"radius_y":{"type":"number","minimum":0.0001},"rotation_deg":{"type":"number"},"feather":{"type":"number","minimum":0,"maximum":1},"invert":{"type":"boolean"},"opacity":{"type":"number","minimum":0,"maximum":1}}}}},{"type":"object","required":["linear_gradient"],"properties":{"linear_gradient":{"type":"object","required":["start_x","start_y","end_x","end_y","feather","invert","opacity"],"properties":{"start_x":{"type":"number"},"start_y":{"type":"number"},"end_x":{"type":"number"},"end_y":{"type":"number"},"feather":{"type":"number","minimum":0,"maximum":1},"invert":{"type":"boolean"},"opacity":{"type":"number","minimum":0,"maximum":1}}}}},{"type":"object","required":["brush_mask"],"properties":{"brush_mask":{"type":"object","required":["dabs","feather","invert","opacity"],"properties":{"dabs":{"type":"array","items":{"$ref_schema":"BrushDab"}},"feather":{"type":"number","minimum":0,"maximum":1},"invert":{"type":"boolean"},"opacity":{"type":"number","minimum":0,"maximum":1}}}}},{"type":"object","required":["luminance_range"],"properties":{"luminance_range":{"type":"object","required":["min_luma","max_luma","feather","invert","opacity"],"properties":{"min_luma":{"type":"number","minimum":0,"maximum":1},"max_luma":{"type":"number","minimum":0,"maximum":1},"feather":{"type":"number","minimum":0,"maximum":1},"invert":{"type":"boolean"},"opacity":{"type":"number","minimum":0,"maximum":1}}}}},{"type":"object","required":["color_range"],"properties":{"color_range":{"type":"object","required":["target_rgb","tolerance","feather","invert","opacity"],"properties":{"target_rgb":{"$ref_schema":"Rgb3"},"tolerance":{"type":"number","minimum":0,"maximum":1},"feather":{"type":"number","minimum":0,"maximum":1},"invert":{"type":"boolean"},"opacity":{"type":"number","minimum":0,"maximum":1}}}}}]}"#,
    ),
    (
        "LocalAdjustment",
        r#"{"type":"object","properties":{"mask":{"$ref_schema":"LocalMask"},"adjustments":{"$ref_schema":"Adjustments"},"color_grade":{"$ref_schema":"ColorGrade"},"enabled":{"type":"boolean"}}}"#,
    ),
    (
        "CameraCalibration",
        r#"{"type":"object","properties":{"shadow_tint":{"type":"number","minimum":-1,"maximum":1},"red_hue":{"type":"number","minimum":-1,"maximum":1},"red_saturation":{"type":"number","minimum":-1,"maximum":1},"green_hue":{"type":"number","minimum":-1,"maximum":1},"green_saturation":{"type":"number","minimum":-1,"maximum":1},"blue_hue":{"type":"number","minimum":-1,"maximum":1},"blue_saturation":{"type":"number","minimum":-1,"maximum":1}}}"#,
    ),
    (
        "PointCurve",
        r#"{"type":"object","properties":{"points":{"type":"array","minItems":2,"items":{"$ref_schema":"Point2"}}}}"#,
    ),
    (
        "ParametricCurve",
        r#"{"type":"object","properties":{"highlights":{"type":"number","minimum":-1,"maximum":1},"lights":{"type":"number","minimum":-1,"maximum":1},"darks":{"type":"number","minimum":-1,"maximum":1},"shadows":{"type":"number","minimum":-1,"maximum":1},"shadow_split":{"type":"number","minimum":0.05,"maximum":0.45},"midtone_split":{"type":"number","minimum":0.25,"maximum":0.75},"highlight_split":{"type":"number","minimum":0.55,"maximum":0.95},"rgb_curve":{"$ref_schema":"PointCurve"},"red_curve":{"$ref_schema":"PointCurve"},"green_curve":{"$ref_schema":"PointCurve"},"blue_curve":{"$ref_schema":"PointCurve"}}}"#,
    ),
    (
        "PanoramaOptions",
        r#"{"type":"object","properties":{"projection":{"type":"string","enum":["planar","cylindrical","spherical"]},"blend_mode":{"type":"string","enum":["multi_band","feather"]},"focal_length_px":{"type":"number"},"blend_bands":{"type":"integer","minimum":1,"maximum":7},"ransac_threshold_px":{"type":"number","minimum":0.5,"maximum":16},"exposure_compensate":{"type":"boolean"}}}"#,
    ),
    (
        "PostCropVignette",
        r#"{"type":"object","properties":{"amount":{"type":"number","minimum":-1,"maximum":1},"midpoint":{"type":"number","minimum":0,"maximum":1},"roundness":{"type":"number","minimum":-1,"maximum":1},"feather":{"type":"number","minimum":0,"maximum":1},"highlights":{"type":"number","minimum":0,"maximum":1}}}"#,
    ),
    (
        "StarlessOptions",
        r#"{"type":"object","properties":{"sigma":{"type":"number","minimum":2,"maximum":12},"scales":{"type":"integer","minimum":2,"maximum":6},"dilation":{"type":"integer","minimum":1,"maximum":8},"inpaint_iters":{"type":"integer","minimum":2,"maximum":32}}}"#,
    ),
    (
        "GhsOptions",
        r#"{"type":"object","properties":{"stretch_factor":{"type":"number","minimum":0,"maximum":20},"local_intensity":{"type":"number","minimum":-5,"maximum":15},"symmetry_point":{"type":"number","minimum":0,"maximum":1},"highlight_protect":{"type":"number","minimum":0,"maximum":1},"shadow_protect":{"type":"number","minimum":0,"maximum":1},"color_stretch":{"type":"boolean"}}}"#,
    ),
    (
        "AutoStfOptions",
        r#"{"type":"object","properties":{"target_background":{"type":"number","minimum":0.01,"maximum":0.5},"shadows_clip":{"type":"number","minimum":-10,"maximum":0},"linked":{"type":"boolean"}}}"#,
    ),
    (
        "PccOptions",
        r#"{"type":"object","properties":{"white_reference_kelvin":{"type":"number","minimum":2500,"maximum":15000},"star_sigma":{"type":"number","minimum":2,"maximum":12},"saturation_limit":{"type":"number","minimum":0.05},"outlier_sigma":{"type":"number","minimum":1,"maximum":5},"neutralize_background":{"type":"boolean"}}}"#,
    ),
    (
        "CosmeticOptions",
        r#"{"type":"object","properties":{"hot_sigma":{"type":"number","minimum":0,"maximum":20},"cold_sigma":{"type":"number","minimum":0,"maximum":20},"defect_map":{"oneOf":[{"type":"null"},{"type":"array","items":{"type":"boolean"}}]},"bad_columns":{"type":"array","items":{"type":"integer","minimum":0}},"bad_rows":{"type":"array","items":{"type":"integer","minimum":0}}}}"#,
    ),
    (
        "LocalNormOptions",
        r#"{"type":"object","properties":{"scale_px":{"type":"integer","minimum":16,"maximum":512},"reject_sigma":{"type":"number","minimum":1.5,"maximum":6},"match_scale":{"type":"boolean"},"min_scale":{"type":"number","minimum":0.1,"maximum":1},"max_scale":{"type":"number","minimum":1,"maximum":10}}}"#,
    ),
    (
        "MosaicOptions",
        r#"{"type":"object","properties":{"feather_px":{"type":"number","minimum":4,"maximum":512},"match_background":{"type":"boolean"},"min_star_matches":{"type":"integer","minimum":3,"maximum":64},"resample":{"$ref_schema":"ResampleFilter"}}}"#,
    ),
    (
        "MoffatPsf",
        r#"{"type":"object","required":["alpha","beta","fwhm","axis_ratio","position_angle","stars_used","kernel_size","kernel"],"properties":{"alpha":{"type":"number"},"beta":{"type":"number"},"fwhm":{"type":"number"},"axis_ratio":{"type":"number","minimum":0.2,"maximum":1},"position_angle":{"type":"number"},"stars_used":{"type":"integer","minimum":0},"kernel_size":{"type":"integer","minimum":1},"kernel":{"type":"array","minItems":1,"items":{"type":"number"}}}}"#,
    ),
    (
        "DeconvolveRegularizedOptions",
        r#"{"type":"object","properties":{"psf":{"oneOf":[{"type":"null"},{"$ref_schema":"MoffatPsf"}]},"psf_sigma":{"type":"number","minimum":0.4,"maximum":6},"iterations":{"type":"integer","minimum":1,"maximum":50},"regularization_weight":{"type":"number","minimum":0,"maximum":1},"regularization":{"type":"string","enum":["TotalVariation","Wavelet"]},"deringing_dark":{"type":"number","minimum":0,"maximum":1},"deringing_bright":{"type":"number","minimum":0,"maximum":1},"luma_only":{"type":"boolean"}}}"#,
    ),
    (
        "BayerDrizzleOptions",
        r#"{"type":"object","properties":{"scale":{"type":"integer","minimum":1,"maximum":3},"drop_fraction":{"type":"number","minimum":0.1,"maximum":1},"pattern":{"type":"string","enum":["Rggb","Bggr","Grbg","Gbrg"]},"registration":{"$ref_schema":"Registration"},"sky_norm":{"$ref_schema":"SkyNormalization"}}}"#,
    ),
    (
        "AdaptiveApOptions",
        r#"{"type":"object","properties":{"min_ap_size":{"type":"integer","minimum":8,"maximum":256},"max_ap_size":{"type":"integer","minimum":8,"maximum":256},"min_contrast":{"type":"number","minimum":0,"maximum":1},"max_points":{"type":"integer","minimum":1,"maximum":1024},"search_radius":{"type":"integer","minimum":1,"maximum":64},"keep":{"type":"number","minimum":0,"maximum":1},"combine":{"$ref_schema":"Combine"}}}"#,
    ),
    (
        "CometEphemerisOptions",
        r#"{"type":"object","required":["timestamps_sec"],"properties":{"timestamps_sec":{"type":"array","minItems":1,"items":{"type":"number"}},"rate_dx_per_sec":{"type":"number"},"rate_dy_per_sec":{"type":"number"},"epoch_sec":{"type":["number","null"]},"registration":{"$ref_schema":"Registration"},"combine":{"$ref_schema":"Combine"},"kappa":{"type":"number","minimum":0.5,"maximum":10},"starless":{"$ref_schema":"StarlessOptions"},"recompose_mode":{"type":"string","enum":["Screen","LinearAdd","Unscreen"]}}}"#,
    ),
    (
        "OblateDerotationOptions",
        r#"{"type":"object","required":["timestamps_sec","rotation_period_sec"],"properties":{"timestamps_sec":{"type":"array","minItems":1,"items":{"type":"number"}},"target_epoch_sec":{"type":["number","null"]},"rotation_period_sec":{"type":"number"},"axial_tilt_rad":{"type":"number"},"sub_earth_lat_rad":{"type":"number"},"flattening":{"type":"number","minimum":0,"maximum":0.3},"limb_softness":{"type":"number","minimum":0,"maximum":0.5},"combine":{"$ref_schema":"Combine"}}}"#,
    ),
    (
        "AnimParam",
        r#"{"type":"string","enum":["Opacity","Tx","Ty","ScaleX","ScaleY","RotationDeg","CropX","CropY","CropWidth","CropHeight","Volume","Exposure","Saturation","BlurRadius","Pan"]}"#,
    ),
    (
        "SpeedKeyframe",
        r#"{"type":"object","required":["time_sec","speed"],"properties":{"time_sec":{"type":"number","minimum":0},"speed":{"type":"number","minimum":0.05,"maximum":16}}}"#,
    ),
    (
        "EqBand",
        r#"{"type":"object","properties":{"freq_hz":{"type":"number","minimum":20,"maximum":20000},"gain_db":{"type":"number","minimum":-24,"maximum":24},"q":{"type":"number","minimum":0.1,"maximum":12}}}"#,
    ),
    (
        "CompressorSettings",
        r#"{"type":"object","properties":{"enabled":{"type":"boolean"},"threshold_db":{"type":"number","minimum":-60,"maximum":0},"ratio":{"type":"number","minimum":1,"maximum":20},"attack_ms":{"type":"number","minimum":0.01,"maximum":2000},"release_ms":{"type":"number","minimum":0.01,"maximum":9000},"makeup_db":{"type":"number","minimum":0,"maximum":36}}}"#,
    ),
    (
        "LimiterSettings",
        r#"{"type":"object","properties":{"enabled":{"type":"boolean"},"limit_db":{"type":"number","minimum":-24,"maximum":0},"attack_ms":{"type":"number","minimum":0.1,"maximum":80},"release_ms":{"type":"number","minimum":1,"maximum":8000}}}"#,
    ),
    (
        "NoiseGateSettings",
        r#"{"type":"object","properties":{"enabled":{"type":"boolean"},"threshold_db":{"type":"number","minimum":-80,"maximum":0},"ratio":{"type":"number","minimum":1,"maximum":20},"attack_ms":{"type":"number","minimum":0.01,"maximum":2000},"release_ms":{"type":"number","minimum":0.01,"maximum":9000}}}"#,
    ),
    (
        "SidechainDucking",
        r#"{"type":"object","properties":{"enabled":{"type":"boolean"},"key_track_id":{"type":"integer","minimum":0},"threshold_db":{"type":"number","minimum":-60,"maximum":0},"ratio":{"type":"number","minimum":1,"maximum":20},"attack_ms":{"type":"number","minimum":0.01,"maximum":2000},"release_ms":{"type":"number","minimum":0.01,"maximum":9000}}}"#,
    ),
    (
        "AudioEffects",
        r#"{"type":"object","properties":{"eq_low":{"$ref_schema":"EqBand"},"eq_mid":{"$ref_schema":"EqBand"},"eq_high":{"$ref_schema":"EqBand"},"compressor":{"$ref_schema":"CompressorSettings"},"limiter":{"$ref_schema":"LimiterSettings"},"noise_gate":{"$ref_schema":"NoiseGateSettings"},"sidechain":{"$ref_schema":"SidechainDucking"}}}"#,
    ),
    (
        "FilmStock",
        r#"{"type":"string","enum":["portra_400","velvia_50","kodachrome_64","cinestill_800t","trix_400","ilford_hp5","Portra400","Velvia50","Kodachrome64","Cinestill800T","TriX400","IlfordHp5","portra400","velvia50","kodachrome64","cinestill800_t","tri_x400"]}"#,
    ),
    (
        "DngEncodeOptions",
        r#"{"type":"object","properties":{"camera_make":{"type":"string"},"camera_model":{"type":"string"},"software":{"type":"string"},"lens_model":{"type":"string"},"datetime":{"type":"string"},"orientation":{"type":"integer","minimum":1,"maximum":8},"baseline_exposure":{"type":"number","minimum":-10,"maximum":10},"as_shot_neutral":{"$ref_schema":"Rgb3"},"color_matrix_1":{"type":"array","minItems":3,"maxItems":3,"items":{"$ref_schema":"Rgb3"}},"calibration_illuminant_1":{"type":"integer","minimum":0,"maximum":255},"iso":{"type":"integer","minimum":0},"exposure_sec":{"type":"number","minimum":0},"f_number":{"type":"number","minimum":0},"focal_length_mm":{"type":"number","minimum":0},"xmp_xml":{"type":"string"}}}"#,
    ),
    (
        "TiffCompression",
        r#"{"type":"string","enum":["Uncompressed","PackBits","Deflate"]}"#,
    ),
    (
        "NarrowbandPalette",
        r#"{"type":"string","enum":["ShoHubble","HooBicolor","Foraxx","HaRgbContinuum"]}"#,
    ),
    (
        "NarrowbandOptions",
        r#"{"type":"object","properties":{"palette":{"$ref_schema":"NarrowbandPalette"},"ha_weight":{"type":"number","minimum":0,"maximum":5},"oiii_weight":{"type":"number","minimum":0,"maximum":5},"sii_weight":{"type":"number","minimum":0,"maximum":5},"continuum_scale":{"type":"number","minimum":0,"maximum":2},"scnr_amount":{"type":"number","minimum":0,"maximum":1},"preserve_star_color":{"type":"boolean"}}}"#,
    ),
    (
        "SplitLayout",
        r#"{"type":"string","enum":["SideBySide","TopBottom","Grid2x2","PipBottomRight"]}"#,
    ),
    (
        "VideoEffectSpec",
        r#"{"oneOf":[{"type":"object","required":["GaussianBlur"],"properties":{"GaussianBlur":{"type":"object","required":["radius"],"properties":{"radius":{"type":"number","minimum":0,"maximum":128}}}}},{"type":"object","required":["MotionBlur"],"properties":{"MotionBlur":{"type":"object","required":["angle_deg","distance_px","samples"],"properties":{"angle_deg":{"type":"number"},"distance_px":{"type":"number","minimum":0},"samples":{"type":"integer","minimum":2,"maximum":64}}}}},{"type":"object","required":["RadialBlur"],"properties":{"RadialBlur":{"type":"object","required":["center_x","center_y","strength","spin","samples"],"properties":{"center_x":{"type":"number","minimum":0,"maximum":1},"center_y":{"type":"number","minimum":0,"maximum":1},"strength":{"type":"number"},"spin":{"type":"boolean"},"samples":{"type":"integer","minimum":2,"maximum":64}}}}},{"type":"object","required":["Bloom"],"properties":{"Bloom":{"type":"object","required":["threshold","radius","intensity"],"properties":{"threshold":{"type":"number","minimum":0},"radius":{"type":"number","minimum":0},"intensity":{"type":"number","minimum":0}}}}},{"type":"object","required":["Halation"],"properties":{"Halation":{"type":"object","required":["threshold","radius","intensity","warmth"],"properties":{"threshold":{"type":"number","minimum":0},"radius":{"type":"number","minimum":0},"intensity":{"type":"number","minimum":0},"warmth":{"type":"number","minimum":0,"maximum":1}}}}},{"type":"object","required":["Vignette"],"properties":{"Vignette":{"type":"object","required":["amount","midpoint","feather","roundness"],"properties":{"amount":{"type":"number","minimum":-1,"maximum":1},"midpoint":{"type":"number","minimum":0,"maximum":1},"feather":{"type":"number","minimum":0,"maximum":1},"roundness":{"type":"number","minimum":0,"maximum":1}}}}},{"type":"object","required":["ChromaticAberration"],"properties":{"ChromaticAberration":{"type":"object","required":["strength","radial"],"properties":{"strength":{"type":"number","minimum":-0.5,"maximum":0.5},"radial":{"type":"boolean"}}}}},{"type":"object","required":["LensDistortion"],"properties":{"LensDistortion":{"type":"object","required":["k1","k2","zoom"],"properties":{"k1":{"type":"number"},"k2":{"type":"number"},"zoom":{"type":"number","minimum":0.1,"maximum":10}}}}},{"type":"object","required":["DropShadow"],"properties":{"DropShadow":{"type":"object","required":["offset_x","offset_y","blur_radius","color"],"properties":{"offset_x":{"type":"number"},"offset_y":{"type":"number"},"blur_radius":{"type":"number","minimum":0},"color":{"$ref_schema":"Rgba4"}}}}},{"type":"object","required":["CornerPin"],"properties":{"CornerPin":{"type":"object","required":["top_left","top_right","bottom_right","bottom_left"],"properties":{"top_left":{"$ref_schema":"Point2"},"top_right":{"$ref_schema":"Point2"},"bottom_right":{"$ref_schema":"Point2"},"bottom_left":{"$ref_schema":"Point2"}}}}},{"type":"object","required":["TemporalDenoise"],"properties":{"TemporalDenoise":{"type":"object","required":["strength","motion_threshold","radius_frames"],"properties":{"strength":{"type":"number","minimum":0,"maximum":1},"motion_threshold":{"type":"number","minimum":0,"maximum":2},"radius_frames":{"type":"integer","minimum":1,"maximum":4}}}}},{"type":"object","required":["TimecodeBurnIn"],"properties":{"TimecodeBurnIn":{"type":"object","required":["fps","start_offset_sec","font_scale","opacity"],"properties":{"fps":{"type":"number","minimum":1,"maximum":240},"start_offset_sec":{"type":"number"},"font_scale":{"type":"number","minimum":0.5,"maximum":3},"opacity":{"type":"number","minimum":0,"maximum":1}}}}},{"type":"object","required":["ChromaKey"],"properties":{"ChromaKey":{"type":"object","required":["key_color","tolerance","softness","spill_suppress","choke_px","feather_px"],"properties":{"key_color":{"$ref_schema":"Rgb3"},"tolerance":{"type":"number","minimum":0,"maximum":1},"softness":{"type":"number","minimum":0,"maximum":1},"spill_suppress":{"type":"number","minimum":0,"maximum":1},"choke_px":{"type":"number","minimum":-8,"maximum":8},"feather_px":{"type":"number","minimum":0,"maximum":16}}}}},{"type":"object","required":["AnamorphicStreak"],"properties":{"AnamorphicStreak":{"type":"object","required":["threshold","length_px","intensity","tint"],"properties":{"threshold":{"type":"number","minimum":0},"length_px":{"type":"number","minimum":1,"maximum":512},"intensity":{"type":"number","minimum":0,"maximum":10},"tint":{"$ref_schema":"Rgb3"}}}}},{"type":"object","required":["SkinBeautyDenoise"],"properties":{"SkinBeautyDenoise":{"type":"object","required":["strength","spatial_sigma","range_sigma","skin_protect"],"properties":{"strength":{"type":"number","minimum":0,"maximum":1},"spatial_sigma":{"type":"number","minimum":1,"maximum":32},"range_sigma":{"type":"number","minimum":0.01,"maximum":0.5},"skin_protect":{"type":"number","minimum":0,"maximum":1}}}}},{"type":"object","required":["Pixelate"],"properties":{"Pixelate":{"type":"object","required":["size"],"properties":{"size":{"type":"integer","minimum":0,"maximum":256}}}}},{"type":"object","required":["Glitch"],"properties":{"Glitch":{"type":"object","required":["amount"],"properties":{"amount":{"type":"number","minimum":0,"maximum":1}}}}},{"type":"object","required":["Stabilizer"],"properties":{"Stabilizer":{"type":"object","properties":{"smooth_radius":{"type":"integer","minimum":1,"maximum":32},"search_radius":{"type":"integer","minimum":1,"maximum":64},"frame_count":{"type":"integer","minimum":2,"maximum":120},"apply":{"type":"boolean"}}}}}]}"#,
    ),
    (
        "MultiCamAngle",
        r#"{"type":"object","required":["name","kind"],"properties":{"name":{"type":"string","minLength":1},"kind":{"$ref_schema":"ClipKind"},"sync_offset_sec":{"type":"number"}}}"#,
    ),
    (
        "ExrCompression",
        r#"{"type":"string","enum":["None","Rle","Zip"]}"#,
    ),
    (
        "LiquifyMode",
        r#"{"type":"string","enum":["push","forward_warp","reconstruct","bloat","pucker","twirl_cw","twirl_ccw"]}"#,
    ),
    (
        "LiquifyStroke",
        r#"{"type":"object","required":["points","mode","radius"],"properties":{"points":{"$ref_schema":"PointList"},"mode":{"$ref_schema":"LiquifyMode"},"radius":{"type":"number","minimum":0.5,"maximum":512},"density":{"type":"number","minimum":0,"maximum":1},"pressure":{"type":"number","minimum":0,"maximum":1}}}"#,
    ),
    (
        "StampStrokeConfig",
        r#"{"type":"object","required":["source","radius"],"properties":{"source":{"$ref_schema":"Point2"},"radius":{"type":"number","minimum":0.5,"maximum":512},"hardness":{"type":"number","minimum":0,"maximum":1},"opacity":{"type":"number","minimum":0,"maximum":1},"spacing":{"type":"number","minimum":0.05,"maximum":2},"aligned":{"type":"boolean"},"sample_all":{"type":"boolean"}}}"#,
    ),
    (
        "GradientInterpolation",
        r#"{"type":"string","enum":["linear","oklab"]}"#,
    ),
    (
        "GradientFillOptions",
        r#"{"type":"object","required":["start","end","stops"],"properties":{"start":{"$ref_schema":"Point2"},"end":{"$ref_schema":"Point2"},"kind":{"$ref_schema":"GradientFillShape"},"stops":{"type":"array","minItems":2,"items":{"type":"array","minItems":2,"maxItems":2}},"opacity":{"type":"number","minimum":0,"maximum":1},"blend":{"$ref_schema":"PhotoBlend"},"interpolation":{"$ref_schema":"GradientInterpolation"},"dither":{"type":"boolean"}}}"#,
    ),
    (
        "DbeSamplePoint",
        r#"{"type":"object","required":["x","y"],"properties":{"x":{"type":"number"},"y":{"type":"number"},"weight":{"type":"number","minimum":0.01,"maximum":10}}}"#,
    ),
    (
        "DbeOptions",
        r#"{"type":"object","properties":{"mode":{"type":"string","enum":["Subtraction","Division"]},"grid_cols":{"type":"integer","minimum":2,"maximum":32},"grid_rows":{"type":"integer","minimum":2,"maximum":32},"sample_radius":{"type":"integer","minimum":2,"maximum":64},"tolerance":{"type":"number","minimum":0.5,"maximum":10},"smoothing":{"type":"number","minimum":0,"maximum":10},"normalize":{"type":"boolean"},"samples":{"type":"array","items":{"$ref_schema":"DbeSamplePoint"}}}}"#,
    ),
    (
        "StarReduceOptions",
        r#"{"type":"object","properties":{"amount":{"type":"number","minimum":0,"maximum":1},"radius":{"type":"integer","minimum":1,"maximum":6},"sigma":{"type":"number","minimum":2,"maximum":12},"preserve_nebula":{"type":"boolean"}}}"#,
    ),
    (
        "StarRepairOptions",
        r#"{"type":"object","properties":{"clip_threshold":{"type":"number","minimum":0.5},"chroma_strength":{"type":"number","minimum":0,"maximum":1},"roundness_strength":{"type":"number","minimum":0,"maximum":1},"max_eccentricity":{"type":"number","minimum":0,"maximum":0.95},"sigma":{"type":"number","minimum":2,"maximum":12}}}"#,
    ),
    (
        "WienerDeconvolveOptions",
        r#"{"type":"object","properties":{"psf":{"oneOf":[{"type":"null"},{"$ref_schema":"MoffatPsf"}]},"psf_sigma":{"type":"number","minimum":0.4,"maximum":12},"noise_to_signal":{"type":"number","minimum":0,"maximum":10},"luma_only":{"type":"boolean"},"clamp_non_negative":{"type":"boolean"}}}"#,
    ),
    (
        "HdrMtOptions",
        r#"{"type":"object","properties":{"layers":{"type":"integer","minimum":2,"maximum":8},"iterations":{"type":"integer","minimum":1,"maximum":5},"amount":{"type":"number","minimum":0,"maximum":1},"gamma":{"type":"number","minimum":0.2,"maximum":4},"preserve_hue":{"type":"boolean"},"lightness_mask":{"type":"boolean"}}}"#,
    ),
    (
        "SipTerm",
        r#"{"type":"array","minItems":3,"maxItems":3,"items":{"type":"number"}}"#,
    ),
    (
        "WcsSolution",
        r#"{"type":"object","properties":{"crval1":{"type":"number"},"crval2":{"type":"number","minimum":-90,"maximum":90},"crpix1":{"type":"number"},"crpix2":{"type":"number"},"cd1_1":{"type":"number"},"cd1_2":{"type":"number"},"cd2_1":{"type":"number"},"cd2_2":{"type":"number"},"a_order":{"type":"integer","minimum":0,"maximum":9},"b_order":{"type":"integer","minimum":0,"maximum":9},"a_coeffs":{"type":"array","items":{"$ref_schema":"SipTerm"}},"b_coeffs":{"type":"array","items":{"$ref_schema":"SipTerm"}},"ap_order":{"type":"integer","minimum":0,"maximum":9},"bp_order":{"type":"integer","minimum":0,"maximum":9},"ap_coeffs":{"type":"array","items":{"$ref_schema":"SipTerm"}},"bp_coeffs":{"type":"array","items":{"$ref_schema":"SipTerm"}}}}"#,
    ),
    (
        "WcsMosaicPanel",
        r#"{"type":"object","required":["session_id","wcs"],"properties":{"session_id":{"type":"string","minLength":1},"wcs":{"$ref_schema":"WcsSolution"}}}"#,
    ),
    (
        "WcsMosaicOptions",
        r#"{"type":"object","properties":{"output_wcs":{"oneOf":[{"type":"null"},{"$ref_schema":"WcsSolution"}]},"output_width":{"type":"integer","minimum":0},"output_height":{"type":"integer","minimum":0},"feather_px":{"type":"number","minimum":4,"maximum":512},"match_background":{"type":"boolean"},"resample":{"$ref_schema":"ResampleFilter"}}}"#,
    ),
    (
        "SkyCatalogEntry",
        r#"{"type":"object","required":["id","name","ra_deg","dec_deg"],"properties":{"id":{"type":"string","minLength":1},"name":{"type":"string"},"ra_deg":{"type":"number"},"dec_deg":{"type":"number","minimum":-90,"maximum":90},"radius_arcmin":{"type":"number","minimum":0},"magnitude":{"type":"number"}}}"#,
    ),
    (
        "AudioFilter",
        r#"{"oneOf":[{"type":"object","required":["DeEsser"],"properties":{"DeEsser":{"type":"object","required":["freq_hz","threshold_db","ratio","max_reduction_db"],"properties":{"freq_hz":{"type":"number","minimum":2000,"maximum":12000},"threshold_db":{"type":"number","minimum":-60,"maximum":0},"ratio":{"type":"number","minimum":1,"maximum":20},"max_reduction_db":{"type":"number","minimum":0,"maximum":24}}}}},{"type":"object","required":["StereoWidener"],"properties":{"StereoWidener":{"type":"object","required":["width","mono_bass_hz"],"properties":{"width":{"type":"number","minimum":0,"maximum":2},"mono_bass_hz":{"type":"number","minimum":0,"maximum":500}}}}}]}"#,
    ),
    (
        "AudioLimiter",
        r#"{"type":"object","properties":{"ceiling_dbtp":{"type":"number","minimum":-24,"maximum":0},"lookahead_ms":{"type":"number","minimum":0.5,"maximum":50},"release_ms":{"type":"number","minimum":5,"maximum":2000}}}"#,
    ),
    (
        "AudioMixTrack",
        r#"{"type":"object","required":["pcm_samples"],"properties":{"pcm_samples":{"type":"array","minItems":1,"items":{"type":"number"}},"gain":{"type":"number","minimum":0,"maximum":16},"pan":{"type":"number","minimum":-1,"maximum":1}}}"#,
    ),
    (
        "DeliveryPreset",
        r#"{"type":"string","enum":["YouTube4K","VerticalReel9x16","CinemaProRes","WebFast1080p"]}"#,
    ),
    (
        "TitlePreset",
        r#"{"type":"string","enum":["LowerThird","CenteredCard","EndCrawl"]}"#,
    ),
    (
        "ParallelTask",
        r#"{"type":"object","required":["tool"],"properties":{"id":{"type":"string","minLength":1},"tool":{"type":"string","minLength":1},"session_id":{"type":"string","minLength":1},"args":{"type":"object","additionalProperties":true}}}"#,
    ),
    (
        "WorkspaceOpenFileSpec",
        r#"{"type":"object","required":["path"],"properties":{"path":{"type":"string","minLength":1},"session_id":{"type":"string","minLength":1},"kind":{"type":"string","enum":["auto","photo","video"]},"psd_compat":{"type":"boolean"},"raw_options":{"$ref_schema":"RawDevelopOptions"},"raw_preview_fallback":{"type":"boolean"},"fps":{"type":"number","minimum":1,"maximum":240},"duration_sec":{"type":"number","minimum":0.01}}}"#,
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
        r#"{"type":"object","required":["goal"],"properties":{"session_id":{"type":"string"},"goal":{"type":"string","enum":["portrait_retouch","portrait_studio","landscape_enhance","raw_landscape_hdr","astro_stretch","astro_narrowband","astro_planetary","product_cleanup","product_white_bg","color_grade_cinematic","low_light_denoise","hdr_tone_map","video_social_cut","video_cinema_grade","video_shorts_9x16","batch_web_export","print_soft_proof","focus_macro_stack","social_thumbnails","film_portra_portrait","astro_sho_narrowband","video_auto_jumpcut","video_grid_2x2","raw_to_dng_archive","portrait_pro_retouch","astro_deep_sky_master","video_chroma_master","video_beat_sync_reel","print_cmyk_package","cinema_lut_authoring"]},"intensity":{"type":"number","minimum":0,"maximum":2},"target_aspect":{"$ref_schema":"AspectString"},"export_path":{"type":"string"},"inputs":{"type":"array","minItems":1,"items":{"type":"string","minLength":1}},"output_dir":{"type":"string","minLength":1},"validate":{"type":"boolean"}}}"#,
    ),
    (
        TOOL_BATCH_RUN,
        "automation",
        "Apply a multi-step tool pipeline across local input file paths with optional Rayon concurrency and export each processed result into an output directory.",
        r#"{"type":"object","required":["inputs","output_dir","steps"],"properties":{"inputs":{"type":"array","minItems":1,"items":{"type":"string","minLength":1}},"output_dir":{"type":"string","minLength":1},"steps":{"type":"array","minItems":1,"items":{"$ref_schema":"PipelineStep"}},"export_format":{"type":"string","enum":["png","jpeg","jpg","tiff","webp","exr","fits","hdr","pfm","psd","psb"]},"export_options":{"$ref_schema":"ExportOptions"},"continue_on_error":{"type":"boolean"},"suffix":{"type":"string"},"concurrency":{"type":"integer","minimum":1,"maximum":32}}}"#,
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
        r#"{"type":"object","required":["name"],"properties":{"session_id":{"type":"string"},"name":{"type":"string","minLength":1},"variables":{"type":"object","additionalProperties":true},"dry_run":{"type":"boolean"},"guard":{"$ref_schema":"MacroQualityGuard"},"inputs":{"type":"array","minItems":1,"items":{"type":"string","minLength":1}},"output_dir":{"type":"string","minLength":1},"export_format":{"type":"string","enum":["png","jpeg","jpg","tiff","webp","exr","fits","hdr","pfm","psd","psb"]},"export_options":{"$ref_schema":"ExportOptions"},"continue_on_error":{"type":"boolean"},"suffix":{"type":"string"},"concurrency":{"type":"integer","minimum":1,"maximum":32}}}"#,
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
        "Export the rendered photo session to PNG/TIFF/JPEG/WebP/EXR/FITS/HDR/PFM/PSD/PSB with full ExportOptions.",
        r#"{"type":"object","required":["path"],"properties":{"session_id":{"type":"string"},"path":{"type":"string","minLength":1},"extension":{"type":"string","enum":["png","jpeg","jpg","tiff","tif","webp","exr","fits","fit","hdr","pfm","psd","psb"]},"options":{"$ref_schema":"ExportOptions"}}}"#,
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
        "Add a non-destructive adjustment or fill layer or set/clear adjustment on the active layer (23 commercial PS adjustment & fill types, plus optional inline cube_text).",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"name":{"type":"string"},"add_new":{"type":"boolean"},"cube_text":{"type":"string","minLength":4},"adjustment":{"$ref_schema":"LayerAdjustmentNullable"}}}"#,
    ),
    (
        TOOL_LAYER_SET_STYLE,
        "layer",
        "Attach or clear full non-destructive LayerStyle (global_light, drop_shadow, outer_glow, stroke, inner_shadow, inner_glow, bevel_emboss, satin, color/gradient/pattern overlays) on the active layer.",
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
        "Apply single or multi-stroke Photoshop Liquify displacement (push, forward_warp, reconstruct, bloat, pucker, twirl_cw, twirl_ccw) to the active layer.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"points":{"$ref_schema":"PointList"},"radius":{"type":"number","minimum":0.5,"maximum":512},"strength":{"type":"number","minimum":0,"maximum":2},"mode":{"$ref_schema":"LiquifyMode"},"strokes":{"type":"array","minItems":1,"items":{"$ref_schema":"LiquifyStroke"}},"filter":{"$ref_schema":"ResampleFilter"}},"anyOf":[{"required":["strokes"]},{"required":["points","mode"]}]}"#,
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
        "Merge all layers in the photo session into a single scene-linear HDR image using EV offsets, optional deghosting, or exposure fusion.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"ev_offsets":{"type":"array","items":{"type":"number"}},"fusion":{"type":"boolean"},"deghost_strength":{"type":"number","minimum":0,"maximum":1}}}"#,
    ),
    (
        TOOL_DEVELOP_FOCUS_STACK,
        "develop",
        "Focus-stack all layers in the photo session using local sharpness pyramids with optional sub-pixel alignment.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"radius":{"type":"integer","minimum":1},"align":{"type":"boolean"}}}"#,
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
        "Export the rendered multi-track video timeline to H.264, H.265, VP9, ProRes, GIF, or PNG sequence with optional commercial DeliveryPreset.",
        r#"{"type":"object","required":["output_path"],"properties":{"session_id":{"type":"string"},"output_path":{"type":"string","minLength":1},"preset":{"$ref_schema":"DeliveryPreset"},"options":{"$ref_schema":"VideoExportOptions"}}}"#,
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
    (
        TOOL_LAYER_CREATE_GROUP,
        "layer",
        "Create a hierarchical LayerGroup containing specified layer indices with optional parent group.",
        r#"{"type":"object","required":["name"],"properties":{"session_id":{"type":"string"},"name":{"type":"string","minLength":1},"layer_indices":{"type":"array","items":{"type":"integer","minimum":0}},"parent_group_id":{"type":["integer","null"],"minimum":1}}}"#,
    ),
    (
        TOOL_LAYER_UNGROUP,
        "layer",
        "Dissolve a hierarchical LayerGroup and reparent its child layers and subgroups to its parent.",
        r#"{"type":"object","required":["group_id"],"properties":{"session_id":{"type":"string"},"group_id":{"type":"integer","minimum":1}}}"#,
    ),
    (
        TOOL_LAYER_SET_GROUP_PROPS,
        "layer",
        "Update LayerGroup properties (name, parent_group_id, visible, opacity, blend, clipped, toggle_expanded, mask_action).",
        r#"{"type":"object","required":["group_id"],"properties":{"session_id":{"type":"string"},"group_id":{"type":"integer","minimum":1},"name":{"type":"string","minLength":1},"parent_group_id":{"type":["integer","null"],"minimum":1},"visible":{"type":"boolean"},"opacity":{"type":"number","minimum":0,"maximum":1},"blend":{"$ref_schema":"BlendMode"},"clipped":{"type":"boolean"},"toggle_expanded":{"type":"boolean"},"mask_action":{"type":"string","enum":["reveal_all","hide_all","reveal_selection","hide_selection","toggle","invert","remove"]}}}"#,
    ),
    (
        TOOL_LAYER_SET_BLEND_IF,
        "layer",
        "Set or clear full Photoshop source + underlying Gray/R/G/B Blend-If configuration on the active layer.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"config":{"oneOf":[{"type":"null"},{"$ref_schema":"BlendIfConfig"}]},"gray_this_layer":{"oneOf":[{"type":"null"},{"$ref_schema":"Rgba4"}]}}}"#,
    ),
    (
        TOOL_MASK_SET_PROPERTIES,
        "layer",
        "Set non-destructive mask density (0..=1), feather radius (0..=512) and mask-linked flag on the active layer.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"density":{"type":"number","minimum":0,"maximum":1},"feather":{"type":"number","minimum":0,"maximum":512},"linked":{"type":"boolean"}}}"#,
    ),
    (
        TOOL_VECTOR_ADD_SHAPE,
        "vector",
        "Append a non-destructive cubic Bezier vector shape layer from an explicit ShapeLayer or ergonomic rect/ellipse/polygon primitive.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"name":{"type":"string","minLength":1},"shape":{"$ref_schema":"ShapeLayer"},"primitive":{"$ref_schema":"VectorPrimitive"},"fill_color":{"oneOf":[{"type":"null"},{"$ref_schema":"Rgba4"}]},"stroke_color":{"oneOf":[{"type":"null"},{"$ref_schema":"Rgba4"}]},"stroke_width":{"type":"number","minimum":0,"maximum":256},"even_odd":{"type":"boolean"}}}"#,
    ),
    (
        TOOL_VECTOR_SET_MASK,
        "vector",
        "Set or clear a resolution-independent vector mask on the active layer using a VectorMask object or primitive path.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"mask":{"oneOf":[{"type":"null"},{"$ref_schema":"VectorMask"}]},"primitive":{"$ref_schema":"VectorPrimitive"},"enabled":{"type":"boolean"},"inverted":{"type":"boolean"},"feather":{"type":"number","minimum":0,"maximum":512},"density":{"type":"number","minimum":0,"maximum":1},"even_odd":{"type":"boolean"}}}"#,
    ),
    (
        TOOL_VECTOR_STROKE_PATH,
        "vector",
        "Stroke a cubic Bezier VectorPath or primitive outline onto the active layer.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"path":{"$ref_schema":"VectorPath"},"primitive":{"$ref_schema":"VectorPrimitive"},"width":{"type":"number","minimum":0.1,"maximum":256},"color":{"$ref_schema":"Rgba4"}}}"#,
    ),
    (
        TOOL_VECTOR_PATH_TO_SELECTION,
        "vector",
        "Convert a closed cubic Bezier VectorPath or primitive shape into an anti-aliased soft selection.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"path":{"$ref_schema":"VectorPath"},"primitive":{"$ref_schema":"VectorPrimitive"},"op":{"$ref_schema":"SelectionOp"}}}"#,
    ),
    (
        TOOL_TEXT_ADD_LAYER,
        "text",
        "Append a non-destructive editable typography text layer with alignment, wrapping, tracking, leading and outline stroke.",
        r#"{"type":"object","required":["text"],"properties":{"session_id":{"type":"string"},"name":{"type":"string","minLength":1},"text":{"$ref_schema":"TextLayerData"}}}"#,
    ),
    (
        TOOL_TEXT_UPDATE_LAYER,
        "text",
        "Re-render the active editable text layer with updated typography, copy, alignment or fill/stroke colors.",
        r#"{"type":"object","required":["text"],"properties":{"session_id":{"type":"string"},"text":{"$ref_schema":"TextLayerData"}}}"#,
    ),
    (
        TOOL_TEXT_RASTERIZE_LAYER,
        "text",
        "Permanently rasterize the active editable text layer into standard pixels.",
        SCHEMA_EMPTY_OBJECT,
    ),
    (
        TOOL_SMART_CONVERT_LAYER,
        "smart",
        "Convert the active layer into a non-destructive Smart Object preserving immutable source pixels.",
        SCHEMA_EMPTY_OBJECT,
    ),
    (
        TOOL_SMART_ADD_FILTER,
        "smart",
        "Append a re-editable non-destructive Smart Filter (GaussianBlur, UnsharpMask, HighPass, MotionBlur, RadialBlur, AddNoise, Median, Emboss) to the active Smart Object.",
        r#"{"type":"object","required":["filter"],"properties":{"session_id":{"type":"string"},"filter":{"$ref_schema":"SmartFilter"}}}"#,
    ),
    (
        TOOL_SMART_UPDATE_FILTER,
        "smart",
        "Update an existing Smart Filter at zero-based index on the active Smart Object layer.",
        r#"{"type":"object","required":["index","filter"],"properties":{"session_id":{"type":"string"},"index":{"type":"integer","minimum":0},"filter":{"$ref_schema":"SmartFilter"}}}"#,
    ),
    (
        TOOL_SMART_REMOVE_FILTER,
        "smart",
        "Remove a Smart Filter at zero-based index from the active Smart Object layer.",
        r#"{"type":"object","required":["index"],"properties":{"session_id":{"type":"string"},"index":{"type":"integer","minimum":0}}}"#,
    ),
    (
        TOOL_SMART_RASTERIZE_LAYER,
        "smart",
        "Permanently bake the active Smart Object and its Smart Filter stack into a standard raster layer.",
        SCHEMA_EMPTY_OBJECT,
    ),
    (
        TOOL_PAINT_BRUSH_PRESET_STROKE,
        "paint",
        "Paint a stroke along points using a commercial BrushPreset (roundness, angle, spacing, scatter, dynamics jitter, tonal range) and RetouchBrush mode.",
        r#"{"type":"object","required":["points"],"properties":{"session_id":{"type":"string"},"points":{"$ref_schema":"PointList"},"color":{"$ref_schema":"Rgba4"},"tool":{"type":"string","enum":["brush","eraser","dodge","burn","blur","sharpen","smudge","sponge_saturate","sponge_desaturate","mask","reveal"]},"preset":{"$ref_schema":"BrushPreset"}}}"#,
    ),
    (
        TOOL_PAINT_FLOOD_FILL,
        "paint",
        "Flood-fill matching pixels from seed (x, y) within tolerance with contiguous/global mode, opacity and 27 blend modes.",
        r#"{"type":"object","required":["x","y","color"],"properties":{"session_id":{"type":"string"},"x":{"type":"integer","minimum":0},"y":{"type":"integer","minimum":0},"color":{"$ref_schema":"Rgba4"},"tolerance":{"type":"number","minimum":0,"maximum":1},"contiguous":{"type":"boolean"},"opacity":{"type":"number","minimum":0,"maximum":1},"blend":{"$ref_schema":"PhotoBlend"}}}"#,
    ),
    (
        TOOL_PAINT_MIXER_BRUSH,
        "paint",
        "Paint with a wet paint-reservoir Mixer Brush picking up and blending canvas pigments along a path.",
        r#"{"type":"object","required":["points"],"properties":{"session_id":{"type":"string"},"points":{"$ref_schema":"PointList"},"config":{"$ref_schema":"MixerBrushConfig"}}}"#,
    ),
    (
        TOOL_PAINT_PATTERN_STAMP,
        "paint",
        "Stamp a repeating linear RGBA tile pattern through a BrushPreset stroke along points.",
        r#"{"type":"object","required":["points","width","height","pixels"],"properties":{"session_id":{"type":"string"},"points":{"$ref_schema":"PointList"},"preset":{"$ref_schema":"BrushPreset"},"width":{"type":"integer","minimum":1,"maximum":2048},"height":{"type":"integer","minimum":1,"maximum":2048},"pixels":{"type":"array","minItems":1,"items":{"$ref_schema":"Rgba4"}},"scale":{"type":"number","minimum":0.05,"maximum":64},"offset":{"$ref_schema":"Point2"}}}"#,
    ),
    (
        TOOL_RETOUCH_CONTENT_AWARE_FILL,
        "paint",
        "Synthesize and Poisson-blend replacement texture inside the current selection via PatchMatch Content-Aware Fill.",
        SCHEMA_EMPTY_OBJECT,
    ),
    (
        TOOL_SELECT_QUICK,
        "selection",
        "Run stroke-seeded OKLab edge-aware Quick Selection region growing.",
        r#"{"type":"object","required":["points"],"properties":{"session_id":{"type":"string"},"points":{"$ref_schema":"PointList"},"radius":{"type":"number","minimum":0.5,"maximum":256},"op":{"$ref_schema":"SelectionOp"}}}"#,
    ),
    (
        TOOL_SELECT_SUBJECT,
        "selection",
        "Automatically segment and select the foreground subject via border-prior saliency and GrabCut/GMM.",
        SCHEMA_EMPTY_OBJECT,
    ),
    (
        TOOL_SELECT_EDGE_DECONTAMINATE,
        "selection",
        "Remove background color fringe along semi-transparent or masked edges on the active layer.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"amount":{"type":"number","minimum":0,"maximum":1}}}"#,
    ),
    (
        TOOL_TRANSFORM_MESH_WARP,
        "transform",
        "Warp the active layer via a bicubic Catmull-Rom control point grid.",
        r#"{"type":"object","required":["cols","rows","control_points"],"properties":{"session_id":{"type":"string"},"cols":{"type":"integer","minimum":2,"maximum":16},"rows":{"type":"integer","minimum":2,"maximum":16},"control_points":{"type":"array","minItems":4,"items":{"$ref_schema":"Point2"}},"filter":{"$ref_schema":"ResampleFilter"}}}"#,
    ),
    (
        TOOL_TRANSFORM_PUPPET_WARP,
        "transform",
        "Deform the active layer via Rigid Moving Least Squares control pins.",
        r#"{"type":"object","required":["pins"],"properties":{"session_id":{"type":"string"},"pins":{"type":"array","minItems":1,"items":{"type":"array","minItems":2,"maxItems":2,"items":{"$ref_schema":"Point2"}}},"stiffness":{"type":"number","minimum":0.1,"maximum":10},"filter":{"$ref_schema":"ResampleFilter"}}}"#,
    ),
    (
        TOOL_LAYOUT_SET_GUIDES,
        "layout",
        "Configure document alignment guides (clear/remove/add) and optional non-printing grid overlay.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"clear":{"type":"boolean"},"remove_index":{"type":"integer","minimum":0},"guides":{"type":"array","items":{"$ref_schema":"Guide"}},"grid":{"$ref_schema":"GridConfig"}}}"#,
    ),
    (
        TOOL_LAYOUT_ADD_ARTBOARD,
        "layout",
        "Add or remove a named artboard frame on the document canvas.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"artboard":{"$ref_schema":"Artboard"},"remove_id":{"type":"integer","minimum":1}}}"#,
    ),
    (
        TOOL_LAYOUT_ADD_SLICE,
        "layout",
        "Add or remove an export slice rectangle on the document canvas.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"slice":{"$ref_schema":"Slice"},"remove_id":{"type":"integer","minimum":1}}}"#,
    ),
    (
        TOOL_DEVELOP_LOCAL_ADJUSTMENTS,
        "develop",
        "Apply non-destructive local adjustment masks (Radial, Linear, Brush, LuminanceRange, ColorRange) with Develop and ColorGrade deltas.",
        r#"{"type":"object","required":["layers"],"properties":{"session_id":{"type":"string"},"layers":{"type":"array","minItems":1,"items":{"$ref_schema":"LocalAdjustment"}}}}"#,
    ),
    (
        TOOL_DEVELOP_CAMERA_CALIBRATION,
        "develop",
        "Apply Adobe-style Camera Calibration (shadow tint and RGB primary hue/saturation matrices) to the active layer.",
        r#"{"type":"object","required":["calibration"],"properties":{"session_id":{"type":"string"},"calibration":{"$ref_schema":"CameraCalibration"}}}"#,
    ),
    (
        TOOL_DEVELOP_TONE_CURVE,
        "develop",
        "Apply a Lightroom-style 4-region ParametricCurve combined with master RGB and per-channel cubic Hermite PointCurves.",
        r#"{"type":"object","required":["curve"],"properties":{"session_id":{"type":"string"},"curve":{"$ref_schema":"ParametricCurve"}}}"#,
    ),
    (
        TOOL_DEVELOP_AUTO_WB,
        "develop",
        "Estimate automatic neutral white balance [temperature, tint] and optionally apply it to the active layer.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"apply":{"type":"boolean"}}}"#,
    ),
    (
        TOOL_DEVELOP_AUTO_TONE,
        "develop",
        "Estimate optimal automatic tone Adjustments from image luminance telemetry and optionally apply them.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"apply":{"type":"boolean"}}}"#,
    ),
    (
        TOOL_DEVELOP_EXPOSURE_FUSION,
        "develop",
        "Merge bracketed document layers via Mertens exposure fusion into a natural dynamic-range composite.",
        SCHEMA_EMPTY_OBJECT,
    ),
    (
        TOOL_DEVELOP_STITCH_PANORAMA,
        "develop",
        "Stitch overlapping document layers into a Planar, Cylindrical, or Spherical panorama with multi-band or feather blending.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"options":{"$ref_schema":"PanoramaOptions"},"output_session_id":{"type":"string","minLength":1}}}"#,
    ),
    (
        TOOL_DEVELOP_DIAGNOSTIC_OVERLAY,
        "develop",
        "Render pro display diagnostics (false_color_ire, zebra, focus_peaking, gamut_warning, soft_proof) into the session or a new output session.",
        r#"{"type":"object","required":["mode"],"properties":{"session_id":{"type":"string"},"mode":{"type":"string","enum":["false_color_ire","zebra","focus_peaking","gamut_warning","soft_proof"]},"threshold_ire":{"type":"number","minimum":0,"maximum":110},"threshold":{"type":"number","minimum":0,"maximum":1},"overlay_rgb":{"$ref_schema":"Rgb3"},"source_space":{"$ref_schema":"WorkingColorSpace"},"target_space":{"$ref_schema":"WorkingColorSpace"},"black_point_lift":{"type":"number","minimum":0,"maximum":0.5},"output_session_id":{"type":"string","minLength":1}}}"#,
    ),
    (
        TOOL_DEVELOP_APPLY_LUT_FILE,
        "develop",
        "Apply a .cube, .3dl, or HaldCLUT image LUT from a sandboxed file path (or inline text) to the active layer.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"path":{"type":"string","minLength":1},"text":{"type":"string","minLength":4},"format":{"type":"string","enum":["auto","cube","3dl","hald"]},"strength":{"type":"number","minimum":0,"maximum":1}}}"#,
    ),
    (
        TOOL_DEVELOP_POST_CROP_VIGNETTE,
        "develop",
        "Apply a creative PostCropVignette with roundness, midpoint, feather and highlight recovery protection.",
        r#"{"type":"object","required":["vignette"],"properties":{"session_id":{"type":"string"},"vignette":{"$ref_schema":"PostCropVignette"}}}"#,
    ),
    (
        TOOL_FORMATS_RAW_PREVIEW,
        "formats",
        "Extract and decode an embedded RAW preview thumbnail (ultra-fast without full demosaic), returning base64 PNG or opening a new photo session.",
        r#"{"type":"object","required":["path"],"properties":{"path":{"type":"string","minLength":1},"max_edge":{"type":"integer","minimum":16,"maximum":4096},"output_session_id":{"type":"string","minLength":1},"include_base64":{"type":"boolean"}}}"#,
    ),
    (
        TOOL_FORMATS_INSPECT_ICC,
        "formats",
        "Extract and parse an ICC v2/v4 color profile (description, color space, PCS, white point, primaries, TRC gamma) from an image or .icc file.",
        r#"{"type":"object","required":["path"],"properties":{"path":{"type":"string","minLength":1}}}"#,
    ),
    (
        TOOL_FORMATS_INSPECT_XMP,
        "formats",
        "Extract and parse Adobe XMP metadata and Camera Raw settings from a standalone .xmp sidecar or embedded image packet.",
        r#"{"type":"object","required":["path"],"properties":{"path":{"type":"string","minLength":1}}}"#,
    ),
    (
        TOOL_FORMATS_EXPORT_PDF,
        "formats",
        "Export the rendered photo session as a standalone print-ready PDF document.",
        r#"{"type":"object","required":["output_path"],"properties":{"session_id":{"type":"string"},"output_path":{"type":"string","minLength":1}}}"#,
    ),
    (
        TOOL_FORMATS_EXPORT_SVG,
        "formats",
        "Export the rendered photo session wrapped in a clean standalone SVG container.",
        r#"{"type":"object","required":["output_path"],"properties":{"session_id":{"type":"string"},"output_path":{"type":"string","minLength":1}}}"#,
    ),
    (
        TOOL_FORMATS_EXPORT_ANIMATION,
        "formats",
        "Encode ordered photo document layers as an Animated GIF, APNG, or Animated WebP file.",
        r#"{"type":"object","required":["output_path"],"properties":{"session_id":{"type":"string"},"output_path":{"type":"string","minLength":1},"format":{"type":"string","enum":["gif","apng","webp"]},"delay_ms":{"type":"integer","minimum":10,"maximum":60000},"delays_ms":{"type":"array","minItems":1,"items":{"type":"integer","minimum":10,"maximum":60000}},"loop_count":{"type":"integer","minimum":0}}}"#,
    ),
    (
        TOOL_FORMATS_ENCODE_EXR,
        "formats",
        "Encode the scene-linear HDR photo composite as a 16-bit half-float (Float16) or 32-bit float (Float32) OpenEXR file with None, Rle, or Zip compression.",
        r#"{"type":"object","required":["output_path"],"properties":{"session_id":{"type":"string"},"output_path":{"type":"string","minLength":1},"bit_depth":{"type":"string","enum":["Float16","Float32"]},"compression":{"$ref_schema":"ExrCompression"},"color_space":{"$ref_schema":"WorkingColorSpace"}}}"#,
    ),
    (
        TOOL_ASTRO_STARLESS,
        "astro",
        "Separate stars from nebulosity via multi-scale wavelets and harmonic inpainting, saving the extracted stars layer or session.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"options":{"$ref_schema":"StarlessOptions"},"stars_session_id":{"type":"string","minLength":1},"add_stars_layer":{"type":"boolean"}}}"#,
    ),
    (
        TOOL_ASTRO_RECOMPOSE_STARS,
        "astro",
        "Recompose a starless image with a separate stars image using Screen, LinearAdd, or Unscreen HDR-safe blending.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"stars_session_id":{"type":"string","minLength":1},"stars_layer_index":{"type":"integer","minimum":0},"mode":{"type":"string","enum":["Screen","LinearAdd","Unscreen"]},"strength":{"type":"number","minimum":0,"maximum":4}}}"#,
    ),
    (
        TOOL_ASTRO_SCNR,
        "astro",
        "Suppress unwanted green/red/blue astrophotography color cast using Subtractive Chromatic Noise Reduction (SCNR).",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"channel":{"type":"string","enum":["Red","Green","Blue"]},"method":{"type":"string","enum":["AverageNeutral","MaximumNeutral","MinimumNeutral"]},"amount":{"type":"number","minimum":0,"maximum":1}}}"#,
    ),
    (
        TOOL_ASTRO_STRETCH_GHS,
        "astro",
        "Apply Generalized Hyperbolic Stretch (GHS) non-linear astrophotography tone mapping with highlight/shadow protection.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"options":{"$ref_schema":"GhsOptions"}}}"#,
    ),
    (
        TOOL_ASTRO_STRETCH_ARCSINH,
        "astro",
        "Apply color-preserving inverse hyperbolic sine (Arcsinh) astrophotography stretch.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"stretch_factor":{"type":"number","minimum":0.1,"maximum":1000},"black_point":{"type":"number","minimum":0,"maximum":1}}}"#,
    ),
    (
        TOOL_ASTRO_STRETCH_MTF,
        "astro",
        "Apply PixInsight-style Midtones Transfer Function (MTF) shadows/midtones/highlights stretch.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"shadows":{"type":"number","minimum":0,"maximum":1},"midtones":{"type":"number","minimum":0.0001,"maximum":0.9999},"highlights":{"type":"number","minimum":0,"maximum":1}}}"#,
    ),
    (
        TOOL_ASTRO_AUTO_STF,
        "astro",
        "Apply automatic MAD-based Screen Transfer Function (STF) stretch with optional sky background neutralization.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"options":{"$ref_schema":"AutoStfOptions"},"neutralize_background":{"type":"boolean"},"neutralize_upper_limit":{"type":"number","minimum":0.01,"maximum":1}}}"#,
    ),
    (
        TOOL_ASTRO_PCC_COLOR_CALIBRATE,
        "astro",
        "Run Photometric Color Calibration (PCC) fitting white-balance gains to detected unsaturated field stars.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"options":{"$ref_schema":"PccOptions"}}}"#,
    ),
    (
        TOOL_ASTRO_COSMETIC_CORRECT,
        "astro",
        "Repair hot/cold pixels, custom defect maps, and defective sensor columns or rows.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"options":{"$ref_schema":"CosmeticOptions"}}}"#,
    ),
    (
        TOOL_ASTRO_LOCAL_NORMALIZE,
        "astro",
        "Normalize local 2D sky gradients and multiplicative transmission scale against a reference layer or session.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"reference_session_id":{"type":"string","minLength":1},"reference_layer_index":{"type":"integer","minimum":0},"options":{"$ref_schema":"LocalNormOptions"}}}"#,
    ),
    (
        TOOL_ASTRO_MOSAIC_STITCH,
        "astro",
        "Register and feather-blend multi-panel astrophotography mosaic frames into a new seamless photo session.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"options":{"$ref_schema":"MosaicOptions"},"output_session_id":{"type":"string","minLength":1}}}"#,
    ),
    (
        TOOL_ASTRO_DECONVOLVE_PSF,
        "astro",
        "Estimate empirical elliptical Moffat PSF from field stars and apply TotalVariation or Wavelet regularized Richardson-Lucy deconvolution.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"estimate_psf":{"type":"boolean"},"psf_detect_sigma":{"type":"number","minimum":1,"maximum":12},"options":{"$ref_schema":"DeconvolveRegularizedOptions"}}}"#,
    ),
    (
        TOOL_ASTRO_DRIZZLE_BAYER,
        "astro",
        "Run native Bayer CFA Drizzle supersampling without prior demosaicing into a new photo session.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"options":{"$ref_schema":"BayerDrizzleOptions"},"output_session_id":{"type":"string","minLength":1}}}"#,
    ),
    (
        TOOL_ASTRO_LUCKY_TELEMETRY,
        "astro",
        "Analyze lucky-imaging seeing sharpness curves across all document layers and return recommended retention fraction.",
        SCHEMA_EMPTY_OBJECT,
    ),
    (
        TOOL_ASTRO_COMET_STACK,
        "astro",
        "Execute timestamped starless-pass ephemeris comet stacking eliminating star trails while preserving sharp stars.",
        r#"{"type":"object","required":["options"],"properties":{"session_id":{"type":"string"},"options":{"$ref_schema":"CometEphemerisOptions"}}}"#,
    ),
    (
        TOOL_ASTRO_PLANETARY_DEROTATE,
        "astro",
        "Execute WinJUPOS-style oblate spheroid mid-epoch planetary derotation with sub-Earth latitude geometry.",
        r#"{"type":"object","required":["options"],"properties":{"session_id":{"type":"string"},"options":{"$ref_schema":"OblateDerotationOptions"}}}"#,
    ),
    (
        TOOL_ASTRO_STAR_TILT_DIAGNOSTICS,
        "astro",
        "Inspect 3x3 optical sensor tilt and field curvature (FWHM, HFR, eccentricity across 9 zones).",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"sigma":{"type":"number","minimum":1,"maximum":12}}}"#,
    ),
    (
        TOOL_ASTRO_ADAPTIVE_AP_STACK,
        "astro",
        "Run AutoStakkert-style adaptive multi-scale Alignment Point placement and local planetary/lunar stacking.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"options":{"$ref_schema":"AdaptiveApOptions"},"analyze_only":{"type":"boolean"}}}"#,
    ),
    (
        TOOL_VIDEO_SET_KEYFRAME,
        "video",
        "Set or remove an animated scalar keyframe (Hold, Linear, Smooth, Cubic Bezier) on a video or audio clip parameter.",
        r#"{"type":"object","required":["clip_id","param","time_sec"],"properties":{"session_id":{"type":"string"},"clip_id":{"type":"integer","minimum":1},"audio_clip":{"type":"boolean"},"param":{"$ref_schema":"AnimParam"},"time_sec":{"type":"number","minimum":0},"value":{"type":"number"},"interp":{"$ref_schema":"KeyframeInterp"},"remove":{"type":"boolean"}}}"#,
    ),
    (
        TOOL_VIDEO_SET_SPEED_RAMP,
        "video",
        "Configure variable piecewise-linear SpeedRamp keyframes and temporal RetimingMode (Nearest, FrameBlend, OpticalFlow) on a video clip.",
        r#"{"type":"object","required":["clip_id"],"properties":{"session_id":{"type":"string"},"clip_id":{"type":"integer","minimum":1},"keyframes":{"type":"array","items":{"$ref_schema":"SpeedKeyframe"}},"retiming":{"type":"string","enum":["Nearest","FrameBlend","OpticalFlow"]},"clear":{"type":"boolean"}}}"#,
    ),
    (
        TOOL_VIDEO_AUDIO_DSP,
        "video",
        "Configure non-destructive audio DSP rack (3-band EQ, compressor, limiter, gate, sidechain) on an audio track/clip, or run in-place DeEsser / StereoWidener AudioFilter DSP on interleaved PCM.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"track_id":{"type":"integer","minimum":1},"audio_clip_id":{"type":"integer","minimum":1},"effects":{"$ref_schema":"AudioEffects"},"filters":{"type":"array","minItems":1,"items":{"$ref_schema":"AudioFilter"}},"pcm_samples":{"type":"array","minItems":1,"items":{"type":"number"}},"channels":{"type":"integer","minimum":1,"maximum":16},"sample_rate":{"type":"integer","minimum":8000,"maximum":384000},"include_pcm":{"type":"boolean"}},"anyOf":[{"required":["effects","track_id"]},{"required":["effects","audio_clip_id"]},{"required":["pcm_samples","filters"]}]}"#,
    ),
    (
        TOOL_VIDEO_MEASURE_LOUDNESS_LUFS,
        "video",
        "Measure EBU R128 / ITU-R BS.1770-4 integrated LUFS, short-term, momentary, LRA, RMS, sample peak and 4x True-Peak from a media file or PCM samples.",
        r#"{"type":"object","properties":{"path":{"type":"string","minLength":1},"pcm_samples":{"type":"array","minItems":1,"items":{"type":"number"}},"channels":{"type":"integer","minimum":1,"maximum":16},"sample_rate":{"type":"integer","minimum":8000,"maximum":384000}}}"#,
    ),
    (
        TOOL_VIDEO_AUDIO_WAVEFORM,
        "video",
        "Extract multi-resolution audio waveform peak envelopes (min/max/RMS buckets or pyramid) from a media file or PCM samples.",
        r#"{"type":"object","properties":{"path":{"type":"string","minLength":1},"pcm_samples":{"type":"array","minItems":1,"items":{"type":"number"}},"channels":{"type":"integer","minimum":1,"maximum":16},"sample_rate":{"type":"integer","minimum":8000,"maximum":384000},"bucket_count":{"type":"integer","minimum":1,"maximum":16384},"bucket_counts":{"type":"array","minItems":1,"items":{"type":"integer","minimum":1,"maximum":16384}}}}"#,
    ),
    (
        TOOL_VIDEO_IMPORT_SUBTITLES,
        "video",
        "Import SRT, WebVTT, or ASS/SSA subtitles from inline content or a sandboxed file onto a new timeline subtitle track.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"name":{"type":"string","minLength":1},"content":{"type":"string"},"path":{"type":"string","minLength":1},"format":{"type":"string","enum":["Auto","Srt","Vtt","Ass"]}}}"#,
    ),
    (
        TOOL_VIDEO_EXPORT_SUBTITLES,
        "video",
        "Serialize a timeline subtitle track to SRT, WebVTT, or ASS format and optionally write it to a sandboxed path.",
        r#"{"type":"object","required":["track_id","format"],"properties":{"session_id":{"type":"string"},"track_id":{"type":"integer","minimum":1},"format":{"type":"string","enum":["Srt","Vtt","Ass"]},"output_path":{"type":"string","minLength":1}}}"#,
    ),
    (
        TOOL_VIDEO_ADD_EFFECT,
        "video",
        "Attach any of 15 linear RGBA32F video effects (GaussianBlur, MotionBlur, RadialBlur, Bloom, Halation, Vignette, ChromaticAberration, LensDistortion, DropShadow, CornerPin, TemporalDenoise, TimecodeBurnIn, ChromaKey, AnamorphicStreak, SkinBeautyDenoise, Pixelate, Glitch) or 4-DOF Stabilizer to a clip.",
        r#"{"type":"object","required":["clip_id"],"properties":{"session_id":{"type":"string"},"clip_id":{"type":"integer","minimum":1},"effect":{"$ref_schema":"VideoEffectSpec"},"clear":{"type":"boolean"}}}"#,
    ),
    (
        TOOL_VIDEO_SET_TRANSITION,
        "video",
        "Set head/tail clip transitions across all 24 built-in styles including true A-to-B Dissolve, DipBlack, DipWhite, FeatheredWipe, IrisCircle, ClockWipe, LumaMatte, Push and WhipPan.",
        r#"{"type":"object","required":["clip_id"],"properties":{"session_id":{"type":"string"},"clip_id":{"type":"integer","minimum":1},"transition_in":{"$ref_schema":"ClipTransition"},"transition_out":{"$ref_schema":"ClipTransition"}}}"#,
    ),
    (
        TOOL_VIDEO_CREATE_COMPOUND_CLIP,
        "video",
        "Encapsulate selected timeline clips into a reusable nested TimelineProject compound clip on a video track.",
        r#"{"type":"object","required":["name","clip_ids"],"properties":{"session_id":{"type":"string"},"track_id":{"type":"integer","minimum":1},"name":{"type":"string","minLength":1},"clip_ids":{"type":"array","minItems":1,"items":{"type":"integer","minimum":1}},"start_sec":{"type":"number","minimum":0}}}"#,
    ),
    (
        TOOL_VIDEO_ADD_MARKER,
        "video",
        "Add, update, remove, or list editorial timeline markers and chapter spans.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"action":{"type":"string","enum":["add","update","remove","list"]},"marker_id":{"type":"integer","minimum":1},"time_sec":{"type":"number","minimum":0},"duration_sec":{"type":"number","minimum":0},"name":{"type":"string"},"comment":{"type":"string"},"color":{"$ref_schema":"Rgba4"}}}"#,
    ),
    (
        TOOL_VIDEO_SET_PROXY,
        "video",
        "Attach or clear a low-resolution proxy media path on a video clip and optionally toggle project-wide proxy playback.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"clip_id":{"type":"integer","minimum":1},"proxy_path":{"type":["string","null"]},"use_proxies":{"type":"boolean"}}}"#,
    ),
    (
        TOOL_VIDEO_MULTICAM_SWITCH,
        "video",
        "Create a synchronized MultiCam clip from camera angles and/or schedule non-destructive angle switches at timeline_sec.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"track_id":{"type":"integer","minimum":1},"clip_id":{"type":"integer","minimum":1},"name":{"type":"string","minLength":1},"start_sec":{"type":"number","minimum":0},"duration_sec":{"type":"number","minimum":0.001},"angles":{"type":"array","minItems":2,"items":{"$ref_schema":"MultiCamAngle"}},"active_angle":{"type":"integer","minimum":0},"timeline_sec":{"type":"number","minimum":0},"angle_index":{"type":"integer","minimum":0}}}"#,
    ),
    (
        TOOL_VIDEO_SLIP_TRIM,
        "video",
        "Slip a clip's source in/out window by delta_source_sec without moving its timeline position or duration.",
        r#"{"type":"object","required":["clip_id","delta_source_sec"],"properties":{"session_id":{"type":"string"},"clip_id":{"type":"integer","minimum":1},"delta_source_sec":{"type":"number"}}}"#,
    ),
    (
        TOOL_VIDEO_SLIDE_TRIM,
        "video",
        "Slide a clip along its track by delta_timeline_sec while symmetrically adjusting adjacent neighbor clips.",
        r#"{"type":"object","required":["clip_id","delta_timeline_sec"],"properties":{"session_id":{"type":"string"},"clip_id":{"type":"integer","minimum":1},"delta_timeline_sec":{"type":"number"}}}"#,
    ),
    (
        TOOL_VIDEO_ROLL_TRIM,
        "video",
        "Roll the edit cut point between two adjacent clips (left_clip_id, right_clip_id) by delta_sec.",
        r#"{"type":"object","required":["left_clip_id","right_clip_id","delta_sec"],"properties":{"session_id":{"type":"string"},"left_clip_id":{"type":"integer","minimum":1},"right_clip_id":{"type":"integer","minimum":1},"delta_sec":{"type":"number"}}}"#,
    ),
    (
        TOOL_VIDEO_RIPPLE_INSERT,
        "video",
        "Ripple-insert a new video clip onto a track, automatically shifting downstream clips forward to preserve timing.",
        r#"{"type":"object","required":["kind","start_sec","duration_sec"],"properties":{"session_id":{"type":"string"},"track_id":{"type":"integer","minimum":1},"name":{"type":"string"},"kind":{"$ref_schema":"ClipKind"},"start_sec":{"type":"number","minimum":0},"source_in_sec":{"type":"number","minimum":0},"duration_sec":{"type":"number","minimum":0.001}}}"#,
    ),
    (
        TOOL_COMP_SAVE,
        "layer",
        "Capture current layer visibility, position, and appearance states into a named Photoshop Layer Comp.",
        r#"{"type":"object","required":["name"],"properties":{"session_id":{"type":"string"},"name":{"type":"string","minLength":1},"comment":{"type":"string"},"capture_visibility":{"type":"boolean"},"capture_position":{"type":"boolean"},"capture_appearance":{"type":"boolean"}}}"#,
    ),
    (
        TOOL_COMP_APPLY,
        "layer",
        "Restore captured layer visibility, position, and appearance states from a saved named Layer Comp.",
        r#"{"type":"object","required":["name"],"properties":{"session_id":{"type":"string"},"name":{"type":"string","minLength":1}}}"#,
    ),
    (
        TOOL_COMP_REMOVE,
        "layer",
        "Delete a named Layer Comp from the photo document.",
        r#"{"type":"object","required":["name"],"properties":{"session_id":{"type":"string"},"name":{"type":"string","minLength":1}}}"#,
    ),
    (
        TOOL_COMP_LIST,
        "layer",
        "List all saved Layer Comps in the photo document along with capture flags and entry counts.",
        SCHEMA_EMPTY_OBJECT,
    ),
    (
        TOOL_LAYER_SET_STYLE_VISIBLE,
        "layer",
        "Toggle non-destructive visibility of the active layer's LayerStyle effects without removing them.",
        r#"{"type":"object","required":["visible"],"properties":{"session_id":{"type":"string"},"visible":{"type":"boolean"}}}"#,
    ),
    (
        TOOL_SELECT_COLOR_RANGE,
        "selection",
        "Select pixels by perceptual OKLab color proximity to target_rgb with smooth fuzziness falloff.",
        r#"{"type":"object","required":["target_rgb"],"properties":{"session_id":{"type":"string"},"target_rgb":{"$ref_schema":"Rgb3"},"fuzziness":{"type":"number","minimum":0,"maximum":1},"op":{"$ref_schema":"SelectionOp"}}}"#,
    ),
    (
        TOOL_SELECT_LUMINOSITY_RANGE,
        "selection",
        "Build a smooth trapezoidal shadow/midtone/highlight luminosity selection mask.",
        r#"{"type":"object","required":["low_start","low_full","high_full","high_end"],"properties":{"session_id":{"type":"string"},"low_start":{"type":"number","minimum":0,"maximum":1},"low_full":{"type":"number","minimum":0,"maximum":1},"high_full":{"type":"number","minimum":0,"maximum":1},"high_end":{"type":"number","minimum":0,"maximum":1},"op":{"$ref_schema":"SelectionOp"}}}"#,
    ),
    (
        TOOL_SELECT_FOCUS_AREA,
        "selection",
        "Select sharp in-focus image regions using multi-scale Laplacian and gradient focus energy.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"threshold":{"type":"number","minimum":0,"maximum":1},"feather":{"type":"number","minimum":0,"maximum":64},"op":{"$ref_schema":"SelectionOp"}}}"#,
    ),
    (
        TOOL_FILTER_HIGH_PASS,
        "layer",
        "Apply frequency-separation High Pass detail isolation centered at 0.5 to the active layer.",
        r#"{"type":"object","required":["radius"],"properties":{"session_id":{"type":"string"},"radius":{"type":"number","minimum":0.1,"maximum":256}}}"#,
    ),
    (
        TOOL_FILTER_MOTION_BLUR,
        "layer",
        "Apply oriented directional linear Motion Blur to the active layer.",
        r#"{"type":"object","required":["angle_deg","distance"],"properties":{"session_id":{"type":"string"},"angle_deg":{"type":"number","minimum":-360,"maximum":360},"distance":{"type":"number","minimum":0,"maximum":256}}}"#,
    ),
    (
        TOOL_FILTER_RADIAL_BLUR,
        "layer",
        "Apply spin or zoom Radial Blur around normalized center (cx, cy) on the active layer.",
        r#"{"type":"object","required":["amount"],"properties":{"session_id":{"type":"string"},"center":{"$ref_schema":"Point2"},"amount":{"type":"number","minimum":0,"maximum":100},"zoom":{"type":"boolean"}}}"#,
    ),
    (
        TOOL_FILTER_DISPLACEMENT_MAP,
        "layer",
        "Apply a 2-channel UV Displacement Map warp driven by inline map_rg pixels or another photo session.",
        r#"{"type":"object","required":["scale_x","scale_y"],"properties":{"session_id":{"type":"string"},"scale_x":{"type":"number","minimum":-512,"maximum":512},"scale_y":{"type":"number","minimum":-512,"maximum":512},"wrap":{"type":"boolean"},"map_session_id":{"type":"string","minLength":1},"map_width":{"type":"integer","minimum":1,"maximum":4096},"map_height":{"type":"integer","minimum":1,"maximum":4096},"map_rg":{"type":"array","minItems":1,"items":{"$ref_schema":"Point2"}}}}"#,
    ),
    (
        TOOL_DEVELOP_FUSED_GRADE,
        "develop",
        "Execute single-pass fused 4K development combining Adjustments, CameraCalibration, ParametricCurve, ColorGrade, and optional 1D/3D LUT.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"adjustments":{"$ref_schema":"Adjustments"},"calibration":{"$ref_schema":"CameraCalibration"},"curve":{"$ref_schema":"ParametricCurve"},"grade":{"$ref_schema":"ColorGrade"},"lut_cube":{"type":"string"},"lut_path":{"type":"string","minLength":1},"lut_strength":{"type":"number","minimum":0,"maximum":1}}}"#,
    ),
    (
        TOOL_DEVELOP_FILM_EMULATION,
        "develop",
        "Apply calibrated analog film stock emulation (Portra400, Velvia50, Kodachrome64, Cinestill800T with halation, TriX400, IlfordHp5).",
        r#"{"type":"object","required":["stock"],"properties":{"session_id":{"type":"string"},"stock":{"$ref_schema":"FilmStock"},"strength":{"type":"number","minimum":0,"maximum":1}}}"#,
    ),
    (
        TOOL_DEVELOP_ORTON_GLOW,
        "develop",
        "Apply dreamy Michael Orton highlight bloom with configurable blur radius, blend strength, and glow contrast.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"radius":{"type":"integer","minimum":1,"maximum":64},"strength":{"type":"number","minimum":0,"maximum":1},"contrast":{"type":"number","minimum":0,"maximum":2}}}"#,
    ),
    (
        TOOL_DEVELOP_TILT_SHIFT_BLUR,
        "develop",
        "Apply linear tilt-shift variable depth-of-field miniature blur with optional specular bokeh lift.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"center_y":{"type":"number","minimum":0,"maximum":1},"band_width":{"type":"number","minimum":0,"maximum":1},"transition":{"type":"number","minimum":0.01,"maximum":1},"max_radius":{"type":"integer","minimum":0,"maximum":64},"bokeh_boost":{"type":"number","minimum":0,"maximum":1}}}"#,
    ),
    (
        TOOL_DEVELOP_BW_CHANNEL_MIXER,
        "develop",
        "Convert the active layer to monochrome using a 6-hue [R,Y,G,C,B,M] luminance filter mixer and optional split-tone tint.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"weights":{"type":"array","minItems":6,"maxItems":6,"items":{"type":"number","minimum":-1,"maximum":1}},"tint_hue":{"type":"number","minimum":0,"maximum":360},"tint_sat":{"type":"number","minimum":0,"maximum":1}}}"#,
    ),
    (
        TOOL_FORMATS_ENCODE_DNG,
        "formats",
        "Encode the scene-linear photo composite as a spec-compliant 16-bit Linear Adobe DNG 1.4 archival file.",
        r#"{"type":"object","required":["output_path"],"properties":{"session_id":{"type":"string"},"output_path":{"type":"string","minLength":1},"options":{"$ref_schema":"DngEncodeOptions"},"inherit_source_metadata":{"type":"boolean"}}}"#,
    ),
    (
        TOOL_FORMATS_ENCODE_TIFF_MULTIPAGE,
        "formats",
        "Encode document layers or multiple photo sessions into a parallel multi-page TIFF 6.0 file.",
        r#"{"type":"object","required":["output_path"],"properties":{"session_id":{"type":"string"},"output_path":{"type":"string","minLength":1},"source_session_ids":{"type":"array","minItems":1,"items":{"type":"string","minLength":1}},"bit_depth":{"type":"string","enum":["Bits8","Bits16","Float32"]},"compression":{"$ref_schema":"TiffCompression"}}}"#,
    ),
    (
        TOOL_FORMATS_DECODE_TIFF_MULTIPAGE,
        "formats",
        "Decode all pages of a multi-page TIFF file into layers of one photo session or separate per-page sessions.",
        r#"{"type":"object","required":["path"],"properties":{"session_id":{"type":"string"},"path":{"type":"string","minLength":1},"mode":{"type":"string","enum":["layers","sessions"]}}}"#,
    ),
    (
        TOOL_FORMATS_INSPECT_BIGTIFF,
        "formats",
        "Inspect a BigTIFF (version 43) 64-bit header and IFD directory chain with zero pixel allocation.",
        r#"{"type":"object","required":["path"],"properties":{"path":{"type":"string","minLength":1}}}"#,
    ),
    (
        TOOL_FORMATS_INSPECT_ISOBMFF,
        "formats",
        "Inspect AVIF, HEIC, or HEIF ISOBMFF container boxes (ftyp, ispe, pixi, colr, irot, ICC, Exif, XMP) without decoding bitstreams.",
        r#"{"type":"object","required":["path"],"properties":{"path":{"type":"string","minLength":1}}}"#,
    ),
    (
        TOOL_ASTRO_STACK_WITH_REJECTION_MAPS,
        "astro",
        "Register and stack all document layers while atomically returning stacked output plus low and high pixel rejection fraction map sessions.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"options":{"$ref_schema":"StackOptions"},"output_session_id":{"type":"string","minLength":1},"low_rejection_session_id":{"type":"string","minLength":1},"high_rejection_session_id":{"type":"string","minLength":1}}}"#,
    ),
    (
        TOOL_ASTRO_BLEND_NARROWBAND,
        "astro",
        "Combine narrowband Ha, OIII, SII, and optional broadband RGB channels using ShoHubble, HooBicolor, Foraxx, or HaRgbContinuum palettes.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"ha_session_id":{"type":"string","minLength":1},"oiii_session_id":{"type":"string","minLength":1},"sii_session_id":{"type":"string","minLength":1},"rgb_session_id":{"type":"string","minLength":1},"oiii_layer_index":{"type":"integer","minimum":0},"sii_layer_index":{"type":"integer","minimum":0},"rgb_layer_index":{"type":"integer","minimum":0},"options":{"$ref_schema":"NarrowbandOptions"},"output_session_id":{"type":"string","minLength":1}}}"#,
    ),
    (
        TOOL_VIDEO_EXPORT_EDL,
        "video",
        "Export the video timeline as a standard CMX 3600 EDL document and optionally write it to a sandboxed file.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"output_path":{"type":"string","minLength":1}}}"#,
    ),
    (
        TOOL_VIDEO_IMPORT_EDL,
        "video",
        "Import a CMX 3600 EDL from inline content or a sandboxed file path into a new multi-track video session.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"content":{"type":"string"},"path":{"type":"string","minLength":1}}}"#,
    ),
    (
        TOOL_VIDEO_EXPORT_FCPXML,
        "video",
        "Export the video timeline as Final Cut Pro FCPXML 1.10 and optionally write it to a sandboxed file.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"output_path":{"type":"string","minLength":1}}}"#,
    ),
    (
        TOOL_VIDEO_DETECT_SCENE_CUTS,
        "video",
        "Detect hard editorial scene cuts across an open video timeline or sandboxed video file using histogram and spatial-grid signatures.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"path":{"type":"string","minLength":1},"start_sec":{"type":"number","minimum":0},"end_sec":{"type":"number","minimum":0.01},"sample_fps":{"type":"number","minimum":0.2,"maximum":60},"max_frames":{"type":"integer","minimum":2,"maximum":600},"threshold":{"type":"number","minimum":0.01,"maximum":1}}}"#,
    ),
    (
        TOOL_VIDEO_DETECT_SILENCE_REGIONS,
        "video",
        "Detect contiguous audio silence spans (start_sec, end_sec) for automated jump-cut editing from PCM samples or a sandboxed media file.",
        r#"{"type":"object","properties":{"path":{"type":"string","minLength":1},"pcm_samples":{"type":"array","minItems":1,"items":{"type":"number"}},"sample_rate":{"type":"integer","minimum":1,"maximum":384000},"channels":{"type":"integer","minimum":1,"maximum":16},"threshold_db":{"type":"number","minimum":-140,"maximum":0},"min_duration_sec":{"type":"number","minimum":0},"bucket_count":{"type":"integer","minimum":16,"maximum":16384}}}"#,
    ),
    (
        TOOL_VIDEO_SPLIT_AT_TIMESTAMPS,
        "video",
        "Split a video clip atomically across an array of timeline cut timestamps in one undoable step.",
        r#"{"type":"object","required":["clip_id","timestamps"],"properties":{"session_id":{"type":"string"},"clip_id":{"type":"integer","minimum":1},"timestamps":{"type":"array","minItems":1,"items":{"type":"number","minimum":0}}}}"#,
    ),
    (
        TOOL_VIDEO_EXTRACT_FILMSTRIP,
        "video",
        "Extract evenly distributed timeline filmstrip thumbnails from a sandboxed video file in a single fast FFmpeg pipe pass.",
        r#"{"type":"object","required":["path"],"properties":{"path":{"type":"string","minLength":1},"count":{"type":"integer","minimum":1,"maximum":256},"thumb_width":{"type":"integer","minimum":16,"maximum":1920},"thumb_height":{"type":"integer","minimum":16,"maximum":1080},"include_base64":{"type":"boolean"},"format":{"type":"string","enum":["png","jpeg"]},"output_dir":{"type":"string","minLength":1}}}"#,
    ),
    (
        TOOL_VIDEO_GENERATE_PROXY,
        "video",
        "Generate an ultrafast downscaled H.264 editing proxy video file preserving aspect ratio and optionally attach it to a timeline clip.",
        r#"{"type":"object","required":["input_path","output_path"],"properties":{"session_id":{"type":"string"},"input_path":{"type":"string","minLength":1},"output_path":{"type":"string","minLength":1},"max_width":{"type":"integer","minimum":64,"maximum":1920},"attach_clip_id":{"type":"integer","minimum":1}}}"#,
    ),
    (
        TOOL_VIDEO_APPLY_LAYOUT_PRESET,
        "video",
        "Apply a commercial split-screen or Picture-in-Picture layout preset (SideBySide, TopBottom, Grid2x2, PipBottomRight) atomically across clips.",
        r#"{"type":"object","required":["clip_ids","layout"],"properties":{"session_id":{"type":"string"},"clip_ids":{"type":"array","minItems":1,"items":{"type":"integer","minimum":1}},"layout":{"$ref_schema":"SplitLayout"}}}"#,
    ),
    (
        TOOL_TRANSFORM_PERSPECTIVE_WARP,
        "transform",
        "Warp the active layer onto a 4-corner destination quadrilateral using an exact DLT projective homography.",
        r#"{"type":"object","required":["quad"],"properties":{"session_id":{"type":"string"},"quad":{"type":"array","minItems":4,"maxItems":4,"items":{"$ref_schema":"Point2"}},"filter":{"$ref_schema":"ResampleFilter"}}}"#,
    ),
    (
        TOOL_RETOUCH_CLONE_STAMP_STROKE,
        "paint",
        "Apply multi-dab aligned or non-aligned Photoshop Clone Stamp strokes onto the active layer.",
        r#"{"type":"object","required":["strokes","config"],"properties":{"session_id":{"type":"string"},"strokes":{"type":"array","minItems":1,"items":{"$ref_schema":"PointList"}},"config":{"$ref_schema":"StampStrokeConfig"}}}"#,
    ),
    (
        TOOL_RETOUCH_HEALING_BRUSH_STROKE,
        "paint",
        "Apply multi-dab gradient-domain seamless Photoshop Healing Brush strokes onto the active layer.",
        r#"{"type":"object","required":["strokes","config"],"properties":{"session_id":{"type":"string"},"strokes":{"type":"array","minItems":1,"items":{"$ref_schema":"PointList"}},"config":{"$ref_schema":"StampStrokeConfig"}}}"#,
    ),
    (
        TOOL_RETOUCH_FREQUENCY_SEPARATION,
        "layer",
        "Split the active layer into lossless Low-Frequency color/tone and High-Frequency Linear Light texture layers for portrait retouching.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"radius":{"type":"integer","minimum":1,"maximum":64}}}"#,
    ),
    (
        TOOL_RETOUCH_MATCH_COLOR,
        "layer",
        "Transfer global OKLab lightness and chromatic distribution from a reference layer onto the active layer with luminance, intensity, and fade controls.",
        r#"{"type":"object","required":["reference_layer"],"properties":{"session_id":{"type":"string"},"reference_layer":{"type":"integer","minimum":0},"luminance":{"type":"number","minimum":0,"maximum":2},"color_intensity":{"type":"number","minimum":0,"maximum":2},"fade":{"type":"number","minimum":0,"maximum":1}}}"#,
    ),
    (
        TOOL_PAINT_GRADIENT_FILL_PRO,
        "paint",
        "Render a pro multi-stop gradient fill with Linear or OKLab perceptual interpolation and optional triangular anti-banding dithering.",
        r#"{"type":"object","required":["options"],"properties":{"session_id":{"type":"string"},"options":{"$ref_schema":"GradientFillOptions"}}}"#,
    ),
    (
        TOOL_FILTER_LENS_BLUR,
        "layer",
        "Apply physically inspired polygonal aperture bokeh Lens Blur with specular bloom to the active layer.",
        r#"{"type":"object","required":["radius"],"properties":{"session_id":{"type":"string"},"radius":{"type":"number","minimum":0,"maximum":32},"blades":{"type":"integer","minimum":0,"maximum":12},"rotation_deg":{"type":"number","minimum":-360,"maximum":360},"specular_brightness":{"type":"number","minimum":0,"maximum":1},"specular_threshold":{"type":"number","minimum":0,"maximum":10}}}"#,
    ),
    (
        TOOL_FILTER_MINIMUM,
        "layer",
        "Apply fast O(1) Van Herk rectangular morphological Minimum (erosion) filter to the active layer.",
        r#"{"type":"object","required":["radius"],"properties":{"session_id":{"type":"string"},"radius":{"type":"integer","minimum":0,"maximum":64}}}"#,
    ),
    (
        TOOL_FILTER_MAXIMUM,
        "layer",
        "Apply fast O(1) Van Herk rectangular morphological Maximum (dilation) filter to the active layer.",
        r#"{"type":"object","required":["radius"],"properties":{"session_id":{"type":"string"},"radius":{"type":"integer","minimum":0,"maximum":64}}}"#,
    ),
    (
        TOOL_INSPECT_LAYER_OPAQUE_BOUNDS,
        "inspect",
        "Compute the tight bounding rectangle (x, y, width, height) of non-transparent pixels on a document layer.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"layer_index":{"type":"integer","minimum":0}}}"#,
    ),
    (
        TOOL_EXPORT_ARTBOARDS,
        "formats",
        "Render and export every named artboard in the photo document into sanitized image files under a sandboxed output directory.",
        r#"{"type":"object","required":["output_dir"],"properties":{"session_id":{"type":"string"},"output_dir":{"type":"string","minLength":1},"format":{"type":"string","enum":["png","jpeg","jpg","tiff","webp","exr","fits","hdr","pfm"]},"options":{"$ref_schema":"ExportOptions"}}}"#,
    ),
    (
        TOOL_EXPORT_SLICES,
        "formats",
        "Crop and export every named web/UI slice in the photo document into sanitized image files under a sandboxed output directory.",
        r#"{"type":"object","required":["output_dir"],"properties":{"session_id":{"type":"string"},"output_dir":{"type":"string","minLength":1},"format":{"type":"string","enum":["png","jpeg","jpg","tiff","webp","exr","fits","hdr","pfm"]},"options":{"$ref_schema":"ExportOptions"}}}"#,
    ),
    (
        TOOL_DEVELOP_EXPORT_CUBE_LUT,
        "develop",
        "Bake a full Develop Adjustments, CameraCalibration, ParametricCurve, ColorGrade, and optional FilmStock look into a standard Adobe 3D .cube LUT.",
        r#"{"type":"object","properties":{"title":{"type":"string","minLength":1},"size":{"type":"integer","minimum":2,"maximum":65},"adjustments":{"$ref_schema":"Adjustments"},"calibration":{"$ref_schema":"CameraCalibration"},"curve":{"$ref_schema":"ParametricCurve"},"grade":{"$ref_schema":"ColorGrade"},"film_stock":{"$ref_schema":"FilmStock"},"film_strength":{"type":"number","minimum":0,"maximum":1},"output_path":{"type":"string","minLength":1}}}"#,
    ),
    (
        TOOL_DEVELOP_LENS_BLUR_BOKEH,
        "develop",
        "Apply depth-guided polygonal bokeh lens blur with specular highlight lift to the active layer.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"depth_map":{"type":"array","minItems":1,"items":{"type":"number","minimum":0,"maximum":1}},"depth_session_id":{"type":"string","minLength":1},"focus_depth":{"type":"number","minimum":0,"maximum":1},"max_radius":{"type":"integer","minimum":0,"maximum":64},"blades":{"type":"integer","minimum":0,"maximum":12},"specular_boost":{"type":"number","minimum":0,"maximum":2}}}"#,
    ),
    (
        TOOL_DEVELOP_FREQUENCY_SEPARATION_RETOUCH,
        "develop",
        "Run edge-preserving single-pass frequency separation portrait retouching with skin protection and pore texture preservation.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"radius":{"type":"integer","minimum":1,"maximum":64},"smoothing":{"type":"number","minimum":0,"maximum":1},"texture_preserve":{"type":"number","minimum":0,"maximum":1},"skin_protect":{"type":"number","minimum":0,"maximum":1}}}"#,
    ),
    (
        TOOL_DEVELOP_UNIFORM_SKIN_TONES,
        "develop",
        "Harmonize portrait skin hue, chroma, and lightness in OKLab toward a target skin RGB within perceptual tolerance.",
        r#"{"type":"object","required":["target_rgb"],"properties":{"session_id":{"type":"string"},"target_rgb":{"$ref_schema":"Rgb3"},"hue_uniformity":{"type":"number","minimum":0,"maximum":1},"chroma_uniformity":{"type":"number","minimum":0,"maximum":1},"lightness_uniformity":{"type":"number","minimum":0,"maximum":1},"tolerance":{"type":"number","minimum":1,"maximum":100}}}"#,
    ),
    (
        TOOL_DEVELOP_ESTIMATE_HORIZON_ANGLE,
        "develop",
        "Estimate horizon tilt angle in degrees using gradient orientation analysis without mutating the photo document.",
        SCHEMA_EMPTY_OBJECT,
    ),
    (
        TOOL_DEVELOP_CIE_1931_GAMUT,
        "develop",
        "Compute the normalized 2D CIE 1931 xy chromaticity gamut density grid for broadcast and print gamut inspection.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"grid_size":{"type":"integer","minimum":8,"maximum":256},"include_grid":{"type":"boolean"}}}"#,
    ),
    (
        TOOL_FORMATS_ENCODE_CMYK_TIFF,
        "formats",
        "Encode the rendered photo composite as a prepress 8-bit or 16-bit CMYK TIFF with optional Deflate or PackBits compression.",
        r#"{"type":"object","required":["output_path"],"properties":{"session_id":{"type":"string"},"output_path":{"type":"string","minLength":1},"bit_depth":{"type":"string","enum":["Bits8","Bits16"]},"compression":{"$ref_schema":"TiffCompression"}}}"#,
    ),
    (
        TOOL_FORMATS_ENCODE_PSD_ICC,
        "formats",
        "Encode all photo document layers into an 8-bit or 16-bit Adobe PSD file with an embedded working-space ICC profile.",
        r#"{"type":"object","required":["output_path"],"properties":{"session_id":{"type":"string"},"output_path":{"type":"string","minLength":1},"bit_depth":{"type":"string","enum":["Bits8","Bits16"]},"color_space":{"$ref_schema":"WorkingColorSpace"}}}"#,
    ),
    (
        TOOL_ASTRO_EXTRACT_BACKGROUND_DBE,
        "astro",
        "Run PixInsight-style Dynamic Background Extraction (DBE) thin-plate spline sky modeling, updating the image and optionally attaching the sky model session.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"options":{"$ref_schema":"DbeOptions"},"sky_model_session_id":{"type":"string","minLength":1}}}"#,
    ),
    (
        TOOL_ASTRO_REDUCE_STARS_MORPH,
        "astro",
        "Reduce compact star diameters via nebula-preserving circular morphological erosion.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"options":{"$ref_schema":"StarReduceOptions"}}}"#,
    ),
    (
        TOOL_ASTRO_REPAIR_STAR_CORES,
        "astro",
        "Restore clipped star core chromaticity from surrounding halos and circularize elongated field stars.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"options":{"$ref_schema":"StarRepairOptions"}}}"#,
    ),
    (
        TOOL_ASTRO_DECONVOLVE_WIENER_PSF,
        "astro",
        "Apply frequency-domain FFT Wiener PSF deconvolution with optional automatic Moffat PSF estimation.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"estimate_psf":{"type":"boolean"},"psf_detect_sigma":{"type":"number","minimum":1,"maximum":12},"options":{"$ref_schema":"WienerDeconvolveOptions"}}}"#,
    ),
    (
        TOOL_ASTRO_ALIGN_SURFACE_FFT,
        "astro",
        "Align the active layer to a reference session using subpixel FFT phase correlation surface registration.",
        r#"{"type":"object","required":["reference_session_id"],"properties":{"session_id":{"type":"string"},"reference_session_id":{"type":"string","minLength":1},"filter":{"$ref_schema":"ResampleFilter"}}}"#,
    ),
    (
        TOOL_ASTRO_HDR_MULTISCALE_TRANSFORM,
        "astro",
        "Compress bright galaxy and nebula cores using multi-scale a-trous B3 wavelet HDR Multiscale Transform.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"options":{"$ref_schema":"HdrMtOptions"}}}"#,
    ),
    (
        TOOL_ASTRO_REPROJECT_WCS_MOSAIC,
        "astro",
        "Reproject and feather-blend multiple astrometrically plate-solved WCS TAN+SIP sessions into a seamless sky mosaic session.",
        r#"{"type":"object","required":["panels"],"properties":{"panels":{"type":"array","minItems":1,"items":{"$ref_schema":"WcsMosaicPanel"}},"options":{"$ref_schema":"WcsMosaicOptions"},"output_session_id":{"type":"string","minLength":1}}}"#,
    ),
    (
        TOOL_ASTRO_PROJECT_CATALOG_OBJECTS,
        "astro",
        "Project celestial catalog entries (Messier/NGC/IC/stars) through a FITS WCS TAN+SIP plate solution into image pixel annotations.",
        r#"{"type":"object","required":["wcs","width","height","entries"],"properties":{"wcs":{"$ref_schema":"WcsSolution"},"width":{"type":"integer","minimum":1},"height":{"type":"integer","minimum":1},"entries":{"type":"array","items":{"$ref_schema":"SkyCatalogEntry"}}}}"#,
    ),
    (
        TOOL_ASTRO_WCS_TRANSFORM,
        "astro",
        "Transform pixel coordinates to J2000 (RA, Dec) sky coordinates or vice versa through a FITS WCS TAN+SIP plate solution.",
        r#"{"type":"object","required":["wcs","direction","points"],"properties":{"wcs":{"$ref_schema":"WcsSolution"},"direction":{"type":"string","enum":["pixel_to_sky","sky_to_pixel"]},"points":{"$ref_schema":"PointList"}}}"#,
    ),
    (
        TOOL_ASTRO_ESTIMATE_PSF,
        "astro",
        "Estimate the empirical elliptical Moffat Point Spread Function (alpha, beta, FWHM, axis_ratio, kernel) from unsaturated field stars.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"sigma":{"type":"number","minimum":1,"maximum":12},"include_kernel":{"type":"boolean"}}}"#,
    ),
    (
        TOOL_VIDEO_ADD_TITLE_PRESET,
        "video",
        "Insert a choreographed commercial motion-graphics title preset (LowerThird, CenteredCard, EndCrawl) onto a video track.",
        r#"{"type":"object","required":["preset","title","start_sec","duration_sec"],"properties":{"session_id":{"type":"string"},"track_id":{"type":"integer","minimum":1},"preset":{"$ref_schema":"TitlePreset"},"title":{"type":"string","minLength":1},"subtitle":{"type":"string"},"start_sec":{"type":"number","minimum":0},"duration_sec":{"type":"number","minimum":0.1}}}"#,
    ),
    (
        TOOL_VIDEO_MATCH_CLIP_COLOR,
        "video",
        "Match OKLab shot color distribution of a photo session or rendered timeline frame against a reference shot session.",
        r#"{"type":"object","required":["reference_session_id"],"properties":{"session_id":{"type":"string"},"reference_session_id":{"type":"string","minLength":1},"strength":{"type":"number","minimum":0,"maximum":1},"time_sec":{"type":"number","minimum":0},"reference_time_sec":{"type":"number","minimum":0},"output_session_id":{"type":"string","minLength":1}}}"#,
    ),
    (
        TOOL_VIDEO_NORMALIZE_LOUDNESS,
        "video",
        "Normalize interleaved PCM audio to a target EBU R128 integrated LUFS loudness with lookahead True-Peak ceiling enforcement.",
        r#"{"type":"object","required":["pcm_samples"],"properties":{"pcm_samples":{"type":"array","minItems":1,"items":{"type":"number"}},"channels":{"type":"integer","minimum":1,"maximum":16},"sample_rate":{"type":"integer","minimum":8000,"maximum":384000},"target_lufs":{"type":"number","minimum":-60,"maximum":0},"ceiling_dbtp":{"type":"number","minimum":-24,"maximum":0},"include_pcm":{"type":"boolean"}}}"#,
    ),
    (
        TOOL_VIDEO_DETECT_BEATS,
        "video",
        "Detect musical beat timestamps and estimated BPM from interleaved PCM audio using spectral onset autocorrelation.",
        r#"{"type":"object","required":["pcm_samples"],"properties":{"pcm_samples":{"type":"array","minItems":1,"items":{"type":"number"}},"channels":{"type":"integer","minimum":1,"maximum":16},"sample_rate":{"type":"integer","minimum":8000,"maximum":384000},"min_bpm":{"type":"number","minimum":30,"maximum":240},"max_bpm":{"type":"number","minimum":40,"maximum":300}}}"#,
    ),
    (
        TOOL_VIDEO_EXPORT_CHAPTERS,
        "video",
        "Export timeline markers as YouTube/podcast text chapters or FFmpeg FFMETADATA1 chapter metadata with optional sandboxed file output.",
        r#"{"type":"object","properties":{"session_id":{"type":"string"},"format":{"type":"string","enum":["text","ffmpeg"]},"output_path":{"type":"string","minLength":1}}}"#,
    ),
    (
        TOOL_VIDEO_INSERT_FREEZE_FRAME,
        "video",
        "Split a video clip at time_sec and insert a held freeze-frame clip for hold_sec seconds.",
        r#"{"type":"object","required":["clip_id","time_sec","hold_sec"],"properties":{"session_id":{"type":"string"},"clip_id":{"type":"integer","minimum":1},"time_sec":{"type":"number","minimum":0},"hold_sec":{"type":"number","minimum":0.01}}}"#,
    ),
    (
        TOOL_VIDEO_REVERSE_CLIP,
        "video",
        "Toggle reverse playback direction on a video clip in one undoable edit.",
        r#"{"type":"object","required":["clip_id"],"properties":{"session_id":{"type":"string"},"clip_id":{"type":"integer","minimum":1}}}"#,
    ),
    (
        TOOL_VIDEO_AUDIT_HEALTH,
        "video",
        "Run a non-destructive pre-export timeline health audit checking missing media, empty tracks, overlaps, invalid ranges, and marker bounds.",
        SCHEMA_EMPTY_OBJECT,
    ),
    (
        TOOL_VIDEO_MIXDOWN_AUDIO,
        "video",
        "Sum multiple gain/pan-adjusted interleaved PCM tracks with an optional broadcast lookahead True-Peak master limiter.",
        r#"{"type":"object","required":["tracks"],"properties":{"tracks":{"type":"array","minItems":1,"items":{"$ref_schema":"AudioMixTrack"}},"channels":{"type":"integer","minimum":1,"maximum":16},"sample_rate":{"type":"integer","minimum":8000,"maximum":384000},"master_limiter":{"$ref_schema":"AudioLimiter"},"include_pcm":{"type":"boolean"}}}"#,
    ),
    (
        TOOL_PARALLEL_EXECUTE,
        "parallel",
        "Execute an array of tool tasks concurrently across disjoint open photo and video sessions with bounded Rayon concurrency, within-session ordering, and optional per-session atomic rollback.",
        r#"{"type":"object","required":["tasks"],"properties":{"tasks":{"type":"array","minItems":1,"items":{"$ref_schema":"ParallelTask"}},"concurrency":{"type":"integer","minimum":1,"maximum":32},"fail_fast":{"type":"boolean"},"atomic_per_session":{"type":"boolean"}}}"#,
    ),
    (
        TOOL_PARALLEL_MAP_SESSIONS,
        "parallel",
        "Fan out one tool call, saved macro, or deterministic recipe across explicit session_ids or '*' matching open sessions concurrently in one call.",
        r#"{"type":"object","anyOf":[{"required":["tool"]},{"required":["macro_name"]},{"required":["recipe"]}],"properties":{"session_ids":{"oneOf":[{"type":"string","enum":["*"]},{"type":"array","minItems":1,"items":{"type":"string","minLength":1}}]},"domain":{"type":"string","enum":["all","photo","video"]},"tool":{"type":"string","minLength":1},"args":{"type":"object","additionalProperties":true},"macro_name":{"type":"string","minLength":1},"variables":{"type":"object","additionalProperties":true},"recipe":{"type":"string","minLength":1},"intensity":{"type":"number","minimum":0,"maximum":2},"concurrency":{"type":"integer","minimum":1,"maximum":32},"fail_fast":{"type":"boolean"},"atomic_per_session":{"type":"boolean"}}}"#,
    ),
    (
        TOOL_WORKSPACE_OPEN_MANY,
        "workspace",
        "Open multiple photo, RAW, PSD, FITS, .darkroom, .dvid/.dcut, or video media files in parallel into named workspace sessions with upfront sandbox validation and atomic budget checks.",
        r#"{"type":"object","required":["files"],"properties":{"files":{"type":"array","minItems":1,"items":{"$ref_schema":"WorkspaceOpenFileSpec"}},"concurrency":{"type":"integer","minimum":1,"maximum":32},"continue_on_error":{"type":"boolean"}}}"#,
    ),
    (
        TOOL_WORKSPACE_LIST_PROJECTS,
        "workspace",
        "List every open photo and video project in the workspace with dimensions, kind, revision, estimated RAM bytes, checkpoints, source path, and active background jobs.",
        r#"{"type":"object","properties":{"kind":{"type":"string","enum":["all","photo","video"]}}}"#,
    ),
    (
        TOOL_WORKSPACE_MEMORY_STATS,
        "workspace",
        "Report single-process workspace RAM usage across open projects, checkpoints, preview cache, scopes cache, sandbox budget pressure ratio, and per-project breakdown.",
        SCHEMA_EMPTY_OBJECT,
    ),
    (
        TOOL_WORKSPACE_TRANSFER_LAYER,
        "workspace",
        "Transfer a layer with pixels, opacity, blend mode, mask (with density/feather/resampling), layer style, Blend-If config, curves, and adjustment between two open photo projects with zero disk I/O.",
        r#"{"type":"object","required":["source_session_id"],"properties":{"source_session_id":{"type":"string","minLength":1},"target_session_id":{"type":"string","minLength":1},"session_id":{"type":"string","minLength":1},"layer_index":{"type":"integer","minimum":0},"name":{"type":"string","minLength":1},"resample":{"$ref_schema":"ResampleFilter"},"preserve_props":{"type":"boolean"},"preserve_mask":{"type":"boolean"}}}"#,
    ),
    (
        TOOL_WORKSPACE_TRANSFER_GRADE,
        "workspace",
        "Transfer color grading between two open projects by copying VideoPsGrade and optional effects between video clips or running OKLab perceptual shot color matching across photo and video sessions.",
        r#"{"type":"object","required":["source_session_id"],"properties":{"source_session_id":{"type":"string","minLength":1},"target_session_id":{"type":"string","minLength":1},"session_id":{"type":"string","minLength":1},"mode":{"type":"string","enum":["auto","clip_grade","oklab_match"]},"source_clip_id":{"type":"integer","minimum":1},"target_clip_id":{"type":"integer","minimum":1},"copy_effects":{"type":"boolean"},"strength":{"type":"number","minimum":0,"maximum":1},"source_time_sec":{"type":"number","minimum":0},"target_time_sec":{"type":"number","minimum":0}}}"#,
    ),
    (
        TOOL_JOBS_SUBMIT,
        "jobs",
        "Submit a tool, pipeline.run, batch.run, or parallel.execute workload to the bounded async background AI job queue and return job_id immediately without blocking other open projects.",
        r#"{"type":"object","required":["tool"],"properties":{"tool":{"type":"string","minLength":1},"session_id":{"type":"string","minLength":1},"args":{"type":"object","additionalProperties":true},"label":{"type":"string","minLength":1}}}"#,
    ),
    (
        TOOL_JOBS_STATUS,
        "jobs",
        "Inspect current status, progress, elapsed time, and response payload of a tracked background AI job.",
        r#"{"type":"object","required":["job_id"],"properties":{"job_id":{"type":"string","minLength":1},"include_result":{"type":"boolean"}}}"#,
    ),
    (
        TOOL_JOBS_AWAIT,
        "jobs",
        "Wait efficiently on a condition variable until a background AI job finishes or timeout_ms elapses, returning final status and response.",
        r#"{"type":"object","required":["job_id"],"properties":{"job_id":{"type":"string","minLength":1},"timeout_ms":{"type":"integer","minimum":0,"maximum":600000}}}"#,
    ),
    (
        TOOL_JOBS_CANCEL,
        "jobs",
        "Request cooperative atomic cancellation of a queued or running background AI job with clean pipeline rollback.",
        r#"{"type":"object","required":["job_id"],"properties":{"job_id":{"type":"string","minLength":1}}}"#,
    ),
    (
        TOOL_JOBS_LIST,
        "jobs",
        "List tracked background AI jobs with optional status filter and result limit.",
        r#"{"type":"object","properties":{"status":{"type":"string","enum":["all","active","queued","running","completed","failed","cancelled"]},"limit":{"type":"integer","minimum":1,"maximum":200}}}"#,
    ),
];
