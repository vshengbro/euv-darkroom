pub(crate) const LIVE_PHOTO_SID: &str = "live-photo";
pub(crate) const LIVE_VIDEO_SID: &str = "live-video";
pub(crate) const PROJ_SID_PREFIX: &str = "proj-";
pub(crate) const CP_REF_SID: &str = "cp-ref";
pub(crate) const AGENT_MULTI_AI_HDR: (&str, &str) = (
    "多项目并行 AI  /  PARALLEL MULTI-TAB AI",
    "PARALLEL MULTI-TAB AI",
);
pub(crate) const AGENT_MULTI_AI_RUN: (&str, &str) =
    ("并行AI全项目", "Run AI Across All Tabs (Parallel)");
pub(crate) const AGENT_MULTI_AI_DONE: (&str, &str) =
    ("多项目并行 AI 执行完成", "Parallel Multi-Tab AI complete");
pub(crate) const AGENT_MULTI_PRESET_AUTO: &str = "auto_tone";
pub(crate) const AGENT_MULTI_PRESET_CINEMA: &str = "cinema_look";
pub(crate) const AGENT_MULTI_PRESET_AUDIT: &str = "qa_audit";
pub(crate) const AGENT_MULTI_PRESETS: [(&str, &str, &str); 3] = [
    (AGENT_MULTI_PRESET_AUTO, "自动增强", "Auto Tone"),
    (AGENT_MULTI_PRESET_CINEMA, "电影调色", "Cinema Grade"),
    (AGENT_MULTI_PRESET_AUDIT, "全项目巡检", "QA Audit"),
];
pub(crate) const AGENT_TOOL_DEVELOP_ADJ: &str = "develop.adjust";
pub(crate) const AGENT_TOOL_VIDEO_GRADE: &str = "video.set_clip_grade";
pub(crate) const AGENT_TOOL_SCOPES: &str = "inspect.scopes";
pub(crate) const AGENT_TOOL_SESSION_LIST: &str = "session.list";
pub(crate) const AGENT_TOOL_SESSION_CLOSE: &str = "session.close";
pub(crate) const AGENT_TOOL_CHECKPOINT_SAVE: &str = "checkpoint.save";
pub(crate) const AGENT_TOOL_CHECKPOINT_LIST: &str = "checkpoint.list";
pub(crate) const AGENT_TOOL_CHECKPOINT_RESTORE: &str = "checkpoint.restore";
pub(crate) const AGENT_TOOL_MACRO_LIST: &str = "macro.list";
pub(crate) const AGENT_TOOL_MACRO_EXPORT: &str = "macro.export_json";
pub(crate) const AGENT_TOOL_MACRO_IMPORT: &str = "macro.import_json";
pub(crate) const AGENT_TOOL_PRESET_LIST: &str = "preset.list";
pub(crate) const AGENT_TOOL_PRESET_SAVE: &str = "preset.save";
pub(crate) const AGENT_TOOL_PARALLEL_EXEC: &str = "parallel.execute";
pub(crate) const AGENT_TOOL_JOBS_SUBMIT: &str = "jobs.submit";
pub(crate) const AGENT_TOOL_JOBS_AWAIT: &str = "jobs.await";
pub(crate) const AGENT_TOOL_JOBS_CANCEL: &str = "jobs.cancel";
pub(crate) const AGENT_KEY_ADJUSTMENTS: &str = "adjustments";
pub(crate) const AGENT_KEY_EXPOSURE: &str = "exposure";
pub(crate) const AGENT_KEY_CONTRAST: &str = "contrast";
pub(crate) const AGENT_KEY_TEMPERATURE: &str = "temperature";
pub(crate) const AGENT_KEY_SATURATION: &str = "saturation";
pub(crate) const AGENT_KEY_VIBRANCE: &str = "vibrance";
pub(crate) const AGENT_KEY_CLIP_ID: &str = "clip_id";
pub(crate) const AGENT_KEY_GRADE: &str = "grade";
pub(crate) const AGENT_KEY_PROPERTIES: &str = "properties";
pub(crate) const AGENT_KEY_ENUM: &str = "enum";
pub(crate) const AGENT_KEY_SESSIONS: &str = "sessions";
pub(crate) const AGENT_KEY_REVISION: &str = "revision";
pub(crate) const AGENT_KEY_CHECKPOINTS: &str = "checkpoints";
pub(crate) const AGENT_KEY_DESCRIPTION: &str = "description";
pub(crate) const AGENT_KEY_RECORDING: &str = "recording";
pub(crate) const AGENT_KEY_MACROS: &str = "macros";
pub(crate) const AGENT_KEY_PRESETS: &str = "presets";
pub(crate) const AGENT_KEY_CATEGORY: &str = "category";
pub(crate) const AGENT_KEY_JSON: &str = "json";
pub(crate) const AGENT_KEY_TASKS: &str = "tasks";
pub(crate) const AGENT_KEY_ID: &str = "id";
pub(crate) const AGENT_KEY_CONCURRENCY: &str = "concurrency";
pub(crate) const AGENT_KEY_ATOMIC_SESSION: &str = "atomic_per_session";
pub(crate) const AGENT_KEY_LABEL: &str = "label";
pub(crate) const AGENT_KEY_JOB_ID: &str = "job_id";
pub(crate) const AGENT_KEY_TIMEOUT_MS: &str = "timeout_ms";
pub(crate) const AGENT_KEY_COMPLETED: &str = "completed";
pub(crate) const AGENT_KEY_WALL_MS: &str = "wall_ms";
pub(crate) const AGENT_KEY_SUM_TASK_MS: &str = "sum_task_ms";
pub(crate) const AGENT_KEY_SPEEDUP: &str = "parallel_speedup";
pub(crate) const AGENT_KEY_RESULTS: &str = "results";
pub(crate) const AGENT_KEY_ELAPSED_MS: &str = "elapsed_ms";
pub(crate) const AGENT_SUMMARY_AUDITED: &str = "audited";
pub(crate) const AGENT_SUMMARY_ERR: &str = "error";
pub(crate) const AGENT_KIND_PHOTO: &str = "Photo";
pub(crate) const AGENT_KIND_VIDEO: &str = "Video";
pub(crate) const AGENT_TITLE: (&str, &str) = (
    "AI 智能体控制中心  /  AGENT & MCP",
    "AI AGENT & MCP CONSOLE",
);
pub(crate) const AGENT_BACK: (&str, &str) = ("返回照片", "← Photo");
pub(crate) const AGENT_RUN: (&str, &str) = ("执行 AI 指令", "Run JSON");
pub(crate) const AGENT_SHOW_SCHEMA: (&str, &str) = ("查看工具目录 Schema", "Inspect Tool Schema");
pub(crate) const AGENT_INPUT_HINT: (&str, &str) =
    ("输入 AgentRequest JSON 指令", "Enter AgentRequest JSON…");
pub(crate) const AGENT_SEARCH_HINT: (&str, &str) = (
    "搜索工具 (denoise / astro / video / ui)…",
    "Search tools (denoise / astro / video / ui)…",
);
pub(crate) const AGENT_QA_HDR: (&str, &str) = (
    "检查点与视觉质检  /  CHECKPOINT & QA",
    "CHECKPOINT & VISUAL QA",
);
pub(crate) const AGENT_BRIDGE_HDR: (&str, &str) = (
    "实时双向 UI 桥接  /  LIVE UI BRIDGE",
    "LIVE BIDIRECTIONAL UI BRIDGE",
);
pub(crate) const AGENT_BRIDGE_TEST: (&str, &str) = ("测试 UI 桥接", "Test UI Bridge");
pub(crate) const AGENT_BRIDGE_SYNC: (&str, &str) = ("同步视图状态", "Sync State");
pub(crate) const AGENT_MACROS_HDR: (&str, &str) =
    ("自动化宏录制  /  ACTION MACROS", "ACTION MACROS");
pub(crate) const AGENT_MACRO_REC: (&str, &str) = ("录制", "Record");
pub(crate) const AGENT_MACRO_STOP: (&str, &str) = ("停止", "Stop");
pub(crate) const AGENT_MACRO_PLAY: (&str, &str) = ("回放", "Replay");
pub(crate) const AGENT_MACRO_DEFAULT_NAME: &str = "StudioMacro";
pub(crate) const AGENT_MACRO_REC_ON: (&str, &str) = (
    "宏录制进行中 · 执行指令将自动记录",
    "REC · Recording actions",
);
pub(crate) const AGENT_MACRO_SAVED: (&str, &str) = ("宏已保存", "Macro saved");
pub(crate) const AGENT_MACRO_REPLAYED: (&str, &str) = ("宏回放完成", "Macro replayed");
pub(crate) const AGENT_BRIDGE_SYNCED: (&str, &str) =
    ("UI 桥接状态已双向同步", "UI Bridge synced bidirectionally");
pub(crate) const AGENT_CATALOG_HDR: (&str, &str) = (
    "可检索工具目录  /  CATALOG SEARCH",
    "SEARCHABLE TOOL CATALOG",
);
pub(crate) const AGENT_CATS: [&str; 6] = ["图层", "修图", "调色", "天文", "视频", "示波"];
pub(crate) const AGENT_CATS_EN: [&str; 6] = ["Layer", "Edit", "Tone", "Astro", "Video", "Scope"];
pub(crate) const AGENT_PRESET_AUDIT: (&str, &str) = ("AI 全维体检", "AI Audit");
pub(crate) const AGENT_PRESET_CINEMA: (&str, &str) = ("AI 电影调色", "AI Cinema");
pub(crate) const AGENT_PRESET_ASTRO: (&str, &str) = ("AI 深空锐化", "AI Astro");
pub(crate) const AGENT_PRESET_VIDEO: (&str, &str) = ("AI 绿幕合成", "AI Chroma");
pub(crate) const AGENT_DEFAULT_REQ: &str =
    r#"{"tool":"inspect.summary","session_id":"live-photo","args":{}}"#;
pub(crate) const AGENT_JSON_AUDIT: &str = r#"{"tool":"pipeline.run","session_id":"live-photo","args":{"steps":[{"tool":"inspect.summary","args":{}},{"tool":"inspect.light_meter","args":{}},{"tool":"inspect.scopes","args":{"scope_width":64,"scope_height":32,"vectorscope_size":32}}]}}"#;
pub(crate) const AGENT_JSON_CINEMA: &str = r#"{"tool":"pipeline.run","session_id":"live-photo","args":{"steps":[{"tool":"develop.adjust","args":{"adjustments":{"exposure":0.25,"contrast":0.15,"highlights":-0.2,"shadows":0.25,"whites":0.0,"blacks":-0.05,"temperature":0.12,"tint":0.0,"saturation":0.08,"vibrance":0.15,"clarity":0.1,"dehaze":0.08,"vignette":0.12,"sharpen":0.15,"denoise":0.0,"stretch":0.0,"gradient":0.0,"chroma_noise":0.0,"hot_pixel":0.0}}},{"tool":"develop.sharpen","args":{"mode":"unsharp","radius":2,"amount":0.6,"threshold":0.01}}]}}"#;
pub(crate) const AGENT_JSON_ASTRO: &str = r#"{"tool":"pipeline.run","session_id":"live-photo","args":{"steps":[{"tool":"develop.denoise","args":{"profile":{"method":"wavelet_bayes","luma_strength":0.35,"chroma_strength":0.5,"detail_preserve":0.6,"radius":2}}},{"tool":"astro.wavelets","args":{"mode":"oklab","gains":[0.3,0.4,0.2,0.0,0.0,0.0],"guard":0.8}}]}}"#;
pub(crate) const AGENT_JSON_VIDEO: &str = r#"{"tool":"pipeline.run","session_id":"live-video","args":{"steps":[{"tool":"video.add_clip","args":{"name":"Blue Sky","kind":{"SolidColor":{"rgba":[0.08,0.22,0.85,1.0]}},"start_sec":0.0,"duration_sec":3.0}},{"tool":"video.add_track","args":{"name":"Title Overlay","kind":"video"}},{"tool":"video.render_frame","args":{"time_sec":0.5,"include_scopes":true}}]}}"#;
pub(crate) const AGENT_JSON_BRIDGE_TEST: &str = r#"{"tool":"pipeline.run","session_id":"live-photo","args":{"steps":[{"tool":"ui.set_view","args":{"zoom":1.5,"pan_x":10.0,"pan_y":-6.0,"fit_mode":"custom"}},{"tool":"ui.select_tool","args":{"tool":"brush","brush_size":32.0,"brush_hardness":0.75}},{"tool":"ui.show_comparison","args":{"mode":"split_wipe","split_position":0.5}},{"tool":"ui.get_state","args":{}}]}}"#;
pub(crate) const AGENT_EXECUTED: (&str, &str) = (
    "AI 指令已执行并同步至画布",
    "AI command executed and synced",
);
pub(crate) const AGENT_DRY_DONE: (&str, &str) =
    ("AI 方案试运行预览已生成", "AI recipe dry-run plan ready");
pub(crate) const AGENT_CP_SAVED: (&str, &str) = ("AI 检查点已保存", "Agent checkpoint saved");
pub(crate) const AGENT_CP_RESTORED: (&str, &str) = ("AI 检查点已恢复", "Agent checkpoint restored");
pub(crate) const AGENT_CP_EMPTY: (&str, &str) = ("请先保存检查点", "Save a checkpoint first");
pub(crate) const AGENT_QA_DONE: (&str, &str) = (
    "视觉质检 PSNR/SSIM/ΔE2000 已更新",
    "Visual QA metrics updated",
);
pub(crate) const CAT_KEYS: [&str; 6] = ["layer", "paint", "develop", "astro", "video", "inspect"];
pub(crate) const CAT_SESSION: &str = "session";
pub(crate) const AGENT_TOOL_SEARCH: &str = "catalog.search";
pub(crate) const AGENT_TOOL_PLAN: &str = "agent.plan_recipe";
pub(crate) const AGENT_TOOL_PIPE: &str = "pipeline.run";
pub(crate) const AGENT_TOOL_COMPARE: &str = "inspect.compare_snapshots";
pub(crate) const AGENT_TOOL_MACRO_START: &str = "macro.record_start";
pub(crate) const AGENT_TOOL_MACRO_STOP: &str = "macro.record_stop";
pub(crate) const AGENT_TOOL_MACRO_PLAY: &str = "macro.play";
pub(crate) const AGENT_TOOL_UI_GET: &str = "ui.get_state";
pub(crate) const AGENT_KEY_RESULT: &str = "result";
pub(crate) const AGENT_KEY_STEPS: &str = "steps";
pub(crate) const AGENT_KEY_PSNR: &str = "psnr_db";
pub(crate) const AGENT_KEY_PSNR_INF: &str = "psnr_infinite";
pub(crate) const AGENT_KEY_SSIM: &str = "ssim";
pub(crate) const AGENT_KEY_DE2000: &str = "ciede2000_mean";
pub(crate) const AGENT_KEY_TOOL: &str = "tool";
pub(crate) const AGENT_KEY_SID: &str = "session_id";
pub(crate) const AGENT_KEY_ARGS: &str = "args";
pub(crate) const AGENT_KEY_GOAL: &str = "goal";
pub(crate) const AGENT_KEY_VALIDATE: &str = "validate";
pub(crate) const AGENT_KEY_KEYWORD: &str = "keyword";
pub(crate) const AGENT_KEY_LIMIT: &str = "limit";
pub(crate) const AGENT_KEY_SRC_SID: &str = "source_session_id";
pub(crate) const AGENT_KEY_DST_SID: &str = "target_session_id";
pub(crate) const AGENT_KEY_NAME: &str = "name";
pub(crate) const AGENT_KEY_OVERWRITE: &str = "overwrite";
pub(crate) const AGENT_KEY_SAVE: &str = "save";
pub(crate) const AGENT_KEY_OK: &str = "ok";
pub(crate) const AGENT_KEY_ERROR: &str = "error";
pub(crate) const UI_EVT_VIEW: &str = "view_changed";
pub(crate) const UI_EVT_PANEL: &str = "panel_focused";
pub(crate) const UI_EVT_TOOL: &str = "tool_selected";
pub(crate) const UI_EVT_CMP: &str = "comparison_changed";
pub(crate) const UI_FIT_FIT: &str = "fit";
pub(crate) const UI_FIT_FILL: &str = "fill";
pub(crate) const UI_FIT_ACTUAL: &str = "actual_pixels";
pub(crate) const AGENT_VIDEO_PREFIX: &str = "video_";
pub(crate) const AGENT_ERR_PARSE: &str = "invalid agent json response";
pub(crate) const UI_PANEL_DEVELOP: &str = "develop";
pub(crate) const UI_PANEL_LAYERS: &str = "layers";
pub(crate) const UI_PANEL_SCOPES: &str = "scopes";
pub(crate) const UI_PANEL_ASTRO: &str = "astro";
pub(crate) const UI_PANEL_VIDEO: &str = "video";
pub(crate) const UI_PANEL_EXPORT: &str = "export";
pub(crate) const UI_PANEL_INFO: &str = "info";
pub(crate) const UI_PANEL_AGENT: &str = "agent";
pub(crate) const UI_PANEL_TIMELINE: &str = "timeline";
pub(crate) const UI_PANEL_NAVIGATOR: &str = "navigator";
pub(crate) const UI_TOOL_HAND: &str = "hand";
pub(crate) const UI_TOOL_ZOOM: &str = "zoom";
pub(crate) const UI_TOOL_BRUSH: &str = "brush";
pub(crate) const UI_TOOL_ERASER: &str = "eraser";
pub(crate) const UI_TOOL_SELECT: &str = "select";
pub(crate) const UI_TOOL_CROP: &str = "crop";
pub(crate) const UI_TOOL_MOVE: &str = "move";
pub(crate) const UI_TOOL_TEXT: &str = "text";
pub(crate) const UI_TOOL_EYEDROPPER: &str = "eyedropper";
pub(crate) const UI_TOOL_SHAPE: &str = "shape";
pub(crate) const UI_TOOL_CLONE: &str = "clone";
pub(crate) const UI_TOOL_LASSO: &str = "lasso";
pub(crate) const UI_TOOL_MAGIC_WAND: &str = "magic_wand";
pub(crate) const UI_TOOL_HEALING: &str = "healing";
pub(crate) const UI_CMP_OFF: &str = "off";
pub(crate) const UI_CMP_SPLIT: &str = "split_wipe";
pub(crate) const UI_CMP_SIDE: &str = "side_by_side";
pub(crate) const UI_CMP_BEFORE: &str = "toggle_before";
pub(crate) const UI_THEME_DARK: &str = "dark";
pub(crate) const UI_THEME_LIGHT: &str = "light";
pub(crate) const AGENT_RECIPE_LABELS: [(&str, &str, &str); 30] = [
    ("portrait_retouch", "人像精修", "Portrait Retouch"),
    ("portrait_studio", "影棚高低频人像", "Studio Portrait"),
    ("landscape_enhance", "风光质感增强", "Landscape Enhance"),
    ("raw_landscape_hdr", "RAW 风光 HDR", "RAW Landscape HDR"),
    ("astro_stretch", "深空线性拉伸", "Astro Stretch"),
    ("astro_narrowband", "窄带星云处理", "Astro Narrowband"),
    ("astro_planetary", "行星色散反卷积", "Astro Planetary"),
    ("product_cleanup", "商品净白精修", "Product Cleanup"),
    ("product_white_bg", "电商纯白背景", "Product White BG"),
    (
        "color_grade_cinematic",
        "电影感 ACES 调色",
        "Cinematic Grade",
    ),
    ("low_light_denoise", "暗光高感降噪", "Low-Light Denoise"),
    ("hdr_tone_map", "AgX HDR 色调映射", "HDR Tone Map"),
    ("video_social_cut", "社交视频快剪", "Video Social Cut"),
    ("video_cinema_grade", "视频电影调色", "Video Cinema Grade"),
    ("video_shorts_9x16", "竖屏 9:16 短视频", "Video Shorts 9:16"),
    ("batch_web_export", "Web 批量优化", "Batch Web Export"),
    ("print_soft_proof", "印刷软打样", "Print Soft Proof"),
    ("focus_macro_stack", "微距景深堆栈", "Focus Macro Stack"),
    ("social_thumbnails", "封面缩略图增强", "Social Thumbnails"),
    (
        "film_portra_portrait",
        "Portra 胶片人像",
        "Film Portra Portrait",
    ),
    (
        "astro_sho_narrowband",
        "哈勃 SHO 窄带星云",
        "Astro SHO Narrowband",
    ),
    (
        "video_auto_jumpcut",
        "视频智能静音跳剪",
        "Video Auto Jump-Cut",
    ),
    ("video_grid_2x2", "四宫格 2x2 分屏", "Video 2x2 Grid"),
    (
        "raw_to_dng_archive",
        "RAW 转无损 DNG 归档",
        "RAW to DNG Archive",
    ),
    (
        "portrait_pro_retouch",
        "商业级人像精修",
        "Portrait Pro Retouch",
    ),
    (
        "astro_deep_sky_master",
        "深空星云大师流水线",
        "Astro Deep-Sky Master",
    ),
    (
        "video_chroma_master",
        "影视级绿幕抠像合成",
        "Video Chroma Master",
    ),
    (
        "video_beat_sync_reel",
        "音乐节拍卡点混剪",
        "Video Beat-Sync Reel",
    ),
    (
        "print_cmyk_package",
        "CMYK 印刷交付包",
        "Print CMYK Package",
    ),
    (
        "cinema_lut_authoring",
        "电影 3D LUT 制作",
        "Cinema LUT Authoring",
    ),
];
