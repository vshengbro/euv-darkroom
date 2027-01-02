pub(crate) const MODAL_CMD_TITLE: (&str, &str) =
    ("命令面板  /  COMMAND PALETTE", "Command Palette");
pub(crate) const MODAL_CMD_PLACEHOLDER: (&str, &str) =
    ("输入命令或搜索工作区动作…", "Type a command or search…");
pub(crate) const MODAL_SHORTCUTS_TITLE: (&str, &str) =
    ("快捷键一览  /  KEYBOARD SHORTCUTS", "Keyboard Shortcuts");
pub(crate) const MODAL_NEW_DOC_TITLE: (&str, &str) = ("新建文档  /  NEW DOCUMENT", "New Document");
pub(crate) const MODAL_RESIZE_TITLE: (&str, &str) = ("图像尺寸  /  RESIZE IMAGE", "Resize Image");
pub(crate) const MODAL_CANVAS_TITLE: (&str, &str) = ("画布大小  /  CANVAS SIZE", "Canvas Size");
pub(crate) const MODAL_EXPORT_TITLE: (&str, &str) =
    ("高级导出  /  ADVANCED EXPORT", "Advanced Export");
pub(crate) const MODAL_PREFS_TITLE: (&str, &str) =
    ("偏好设置  /  PREFERENCES", "Studio Preferences");
pub(crate) const MODAL_CLOSE: (&str, &str) = ("关闭", "Close");
pub(crate) const MODAL_APPLY: (&str, &str) = ("确定应用", "Apply");
pub(crate) const MODAL_CREATE: (&str, &str) = ("创建画布", "Create");
pub(crate) const MODAL_EXPORT_NOW: (&str, &str) = ("立即导出", "Export Now");
pub(crate) const PRESET_FHD: &str = "1920×1080";
pub(crate) const PRESET_UHD: &str = "3840×2160";
pub(crate) const PRESET_SQ: &str = "2048×2048";
pub(crate) const PRESET_PORTRAIT: &str = "1080×1350";
pub(crate) const DIM_1920: &str = "1920";
pub(crate) const DIM_1080: &str = "1080";
pub(crate) const DIM_3840: &str = "3840";
pub(crate) const DIM_2160: &str = "2160";
pub(crate) const DIM_2048: &str = "2048";
pub(crate) const DIM_1350: &str = "1350";
pub(crate) const BG_OPTIONS: [&str; 4] = ["透明", "纯黑", "中灰", "纯白"];
pub(crate) const ANCHOR_OPTIONS: [&str; 3] = ["居中", "左上", "右下"];
pub(crate) const RESAMPLE_OPTIONS: [&str; 3] = ["Bilinear", "Bicubic", "Lanczos3"];
pub(crate) const THEME_DARK_LBL: &str = "暗黑 Dark";
pub(crate) const THEME_LIGHT_LBL: &str = "浅色 Light";
pub(crate) const THEME_OBSIDIAN_LBL: &str = "黑曜石 Obsidian";
pub(crate) const THEME_HC_LBL: &str = "高对比 High-Contrast";
pub(crate) const PREFS_THEME_TITLE: (&str, &str) = ("界面主题  /  THEME", "Theme Preset");
pub(crate) const PREFS_LANG_TITLE: (&str, &str) = ("界面语言  /  LANGUAGE", "Interface Language");
pub(crate) const PREFS_SHELL_TITLE: (&str, &str) = ("工作区面板  /  WORKSPACE", "Workspace Panels");
pub(crate) const PREFS_LANG_ZH: &str = "简体中文";
pub(crate) const PREFS_LANG_EN: &str = "English";
pub(crate) const PREFS_SCOPES_DOCK: (&str, &str) = ("底部实时示波坞", "Dockable Scopes Drawer");
pub(crate) const PREFS_TOOL_DOCK: (&str, &str) = ("左侧工具坞", "Left Tool Dock");
pub(crate) const PREFS_AUTO_SCOPES: (&str, &str) =
    ("画布变更自动刷新示波器", "Auto-refresh Scopes");
pub(crate) const CTX_TRIGGER: (&str, &str) =
    ("画布快捷菜单  /  CONTEXT ACTIONS", "Canvas Context Menu");
pub(crate) const CTX_ITEMS: [(&str, &str); 7] = [
    ("适应画布 (⌘0)", "Fit Canvas (⌘0)"),
    ("原图对比 (\\)", "Compare Before/After (\\)"),
    ("自动色阶", "Auto Levels"),
    ("图像尺寸…", "Resize Image…"),
    ("画布大小…", "Canvas Size…"),
    ("切换实时示波坞 (⇧S)", "Toggle Scopes Dock (⇧S)"),
    ("命令面板… (⌘K)", "Command Palette… (⌘K)"),
];
pub(crate) const CMD_ITEMS: [(&str, &str); 18] = [
    ("新建文档…", "New Document…"),
    ("图像尺寸…", "Resize Image…"),
    ("画布大小…", "Canvas Size…"),
    ("高级导出…", "Advanced Export…"),
    ("偏好设置…", "Preferences…"),
    ("快捷键一览", "Keyboard Shortcuts"),
    ("主题：暗黑 Dark", "Theme: Dark"),
    ("主题：浅色 Light", "Theme: Light"),
    ("主题：黑曜石 Obsidian", "Theme: Obsidian"),
    ("主题：高对比 High-Contrast", "Theme: High-Contrast"),
    ("切换中/英语言", "Toggle Chinese / English"),
    ("切换实时示波坞", "Toggle Dockable Scopes"),
    ("切换到多轨视频工作站", "Switch to Video Studio"),
    ("切换到广播示波器", "Switch to Broadcast Scopes"),
    ("切换到 AI 助手", "Switch to AI Agent Console"),
    ("新建文档标签页", "New Document Tab"),
    ("适应画布视野", "Fit View to Canvas"),
    ("原图对比开关", "Toggle Before/After Compare"),
];
pub(crate) const SHORTCUT_ROWS: [(&str, &str, &str); 12] = [
    ("⌘K", "打开命令面板", "Command Palette"),
    ("⌘Z", "撤销上一步", "Undo"),
    ("⌘⇧Z", "重做", "Redo"),
    ("⌘N", "新建文档", "New Document"),
    ("⌘O", "打开照片/工程", "Open File"),
    ("⌘S", "保存工程", "Save Project"),
    ("⌘E", "导出图像", "Export Image"),
    ("⌘0", "适应屏幕", "Fit View"),
    ("\\", "原图前后对比", "Compare Before/After"),
    ("⇧S", "开关实时示波坞", "Toggle Scopes Dock"),
    ("Space", "视频播放 / 暂停", "Video Play / Pause"),
    ("?", "快捷键一览", "Keyboard Shortcuts"),
];
pub(crate) const MODAL_W_HINT: &str = "宽度 px";
pub(crate) const MODAL_H_HINT: &str = "高度 px";
pub(crate) const MODAL_FILL_TITLE: (&str, &str) = ("背景填充", "Background Fill");
pub(crate) const MODAL_ANCHOR_TITLE: (&str, &str) = ("扩展锚点", "Canvas Anchor");
pub(crate) const MODAL_RESAMPLE_TITLE: (&str, &str) = ("重采样算法", "Resample Kernel");
pub(crate) const MODAL_PRESETS_TITLE: (&str, &str) = ("常用画幅预设", "Presets");
pub(crate) const MODAL_APPLIED: (&str, &str) = ("已提交操作", "Operation applied");
pub(crate) const MODAL_VEXPORT_TITLE: (&str, &str) = (
    "多编码视频导出  /  VIDEO EXPORT",
    "Video Multi-Codec Export",
);
pub(crate) const VEXPORT_CODEC_HDR: (&str, &str) = ("视频编码器", "Video Codec");
pub(crate) const VEXPORT_DEPTH_HDR: (&str, &str) = ("色深与 HDR", "Bit Depth & HDR");
pub(crate) const VEXPORT_HW_HDR: (&str, &str) = ("硬件加速", "Hardware Accel");
pub(crate) const VEXPORT_PRESET_HDR: (&str, &str) = ("编码速度预设", "Encode Preset");
pub(crate) const VEXPORT_CODECS: [&str; 5] = ["H.264", "H.265", "ProRes", "AV1", "DNxHR"];
pub(crate) const VEXPORT_DEPTHS: [&str; 3] = ["8-bit SDR", "10-bit SDR", "10-bit HDR10"];
pub(crate) const VEXPORT_HWS: [&str; 3] = ["Software", "Auto", "VideoToolbox"];
pub(crate) const VEXPORT_PRESETS: [&str; 4] = ["Ultrafast", "Fast", "Medium", "Slow"];
