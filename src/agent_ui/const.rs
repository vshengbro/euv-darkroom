pub(crate) const LIVE_PHOTO_SID: &str = "live-photo";
pub(crate) const LIVE_VIDEO_SID: &str = "live-video";
pub(crate) const AGENT_TITLE: &str = "AI 智能体控制中心  /  AGENT & MCP";
pub(crate) const AGENT_BACK: &str = "返回照片";
pub(crate) const AGENT_RUN: &str = "执行 AI 指令";
pub(crate) const AGENT_SHOW_SCHEMA: &str = "查看 92 工具 Schema";
pub(crate) const AGENT_HINT: &str = "支持 MCP JSON-RPC 2.0 (euv-darkroom mcp) 与实时画布同步调用";
pub(crate) const AGENT_INPUT_HINT: &str = "输入 AgentRequest JSON 指令";
pub(crate) const AGENT_CATS: [&str; 6] = [
    "图层/会话",
    "修图/选区",
    "调色/RAW",
    "天文堆栈",
    "多轨视频",
    "示波器",
];
pub(crate) const AGENT_PRESET_AUDIT: &str = "AI 全维体检";
pub(crate) const AGENT_PRESET_CINEMA: &str = "AI 电影调色";
pub(crate) const AGENT_PRESET_ASTRO: &str = "AI 深空锐化";
pub(crate) const AGENT_PRESET_VIDEO: &str = "AI 绿幕合成";
pub(crate) const AGENT_DEFAULT_REQ: &str =
    r#"{"tool":"inspect.summary","session_id":"live-photo","args":{}}"#;
pub(crate) const AGENT_JSON_AUDIT: &str = r#"{"tool":"pipeline.run","session_id":"live-photo","args":{"steps":[{"tool":"inspect.summary","args":{}},{"tool":"inspect.light_meter","args":{}},{"tool":"inspect.scopes","args":{"scope_width":64,"scope_height":32,"vectorscope_size":32}}]}}"#;
pub(crate) const AGENT_JSON_CINEMA: &str = r#"{"tool":"pipeline.run","session_id":"live-photo","args":{"steps":[{"tool":"develop.adjust","args":{"adjustments":{"exposure":0.25,"contrast":0.15,"highlights":-0.2,"shadows":0.25,"whites":0.0,"blacks":-0.05,"temperature":0.12,"tint":0.0,"saturation":0.08,"vibrance":0.15,"clarity":0.1,"dehaze":0.08,"vignette":0.12,"sharpen":0.15,"denoise":0.0,"stretch":0.0,"gradient":0.0,"chroma_noise":0.0,"hot_pixel":0.0}}},{"tool":"develop.sharpen","args":{"mode":"unsharp","radius":2,"amount":0.6,"threshold":0.01}}]}}"#;
pub(crate) const AGENT_JSON_ASTRO: &str = r#"{"tool":"pipeline.run","session_id":"live-photo","args":{"steps":[{"tool":"develop.denoise","args":{"profile":{"method":"wavelet_bayes","luma_strength":0.35,"chroma_strength":0.5,"detail_preserve":0.6,"radius":2}}},{"tool":"astro.wavelets","args":{"mode":"oklab","gains":[0.3,0.4,0.2,0.0,0.0,0.0],"guard":0.8}}]}}"#;
pub(crate) const AGENT_JSON_VIDEO: &str = r#"{"tool":"pipeline.run","session_id":"live-video","args":{"steps":[{"tool":"video.add_clip","args":{"name":"Blue Sky","kind":{"SolidColor":{"rgba":[0.08,0.22,0.85,1.0]}},"start_sec":0.0,"duration_sec":3.0}},{"tool":"video.add_track","args":{"name":"Title Overlay","kind":"video"}},{"tool":"video.render_frame","args":{"time_sec":0.5,"include_scopes":true}}]}}"#;
pub(crate) const AGENT_EXECUTED: &str = "AI 指令已执行并同步至画布";
pub(crate) const CAT_KEYS: [&str; 6] = ["layer", "paint", "develop", "astro", "video", "inspect"];
pub(crate) const CAT_SESSION: &str = "session";
