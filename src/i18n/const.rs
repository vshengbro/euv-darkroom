use super::*;

pub(crate) const L_PHOTO: (&str, &str) = ("返回照片", "Photo");
pub(crate) const L_VIDEO: (&str, &str) = ("多轨视频", "Video");
pub(crate) const L_VIDEO_SHORT: (&str, &str) = ("视频", "Video");
pub(crate) const L_SCOPES: (&str, &str) = ("示波器", "Scopes");
pub(crate) const L_SCOPES_SHORT: (&str, &str) = ("示波", "Scopes");
pub(crate) const L_SCOPES_DOCK: (&str, &str) = ("示波坞", "Dock");
pub(crate) const L_AGENT: (&str, &str) = ("AI 助手", "Agent");
pub(crate) const L_AGENT_SHORT: (&str, &str) = ("AI", "AI");
pub(crate) const L_THEME_LIGHT: (&str, &str) = ("浅色", "Light");
pub(crate) const L_THEME_DARK: (&str, &str) = ("深色", "Dark");
pub(crate) const L_LANG_BTN: (&str, &str) = ("EN", "中");
pub(crate) const L_CMD_BTN: (&str, &str) = ("⌘K", "⌘K");
pub(crate) const L_OPEN: (&str, &str) = ("打开", "Open");
pub(crate) const L_ADD_LAYER: (&str, &str) = ("导入图层", "Add Layer");
pub(crate) const L_SAVE: (&str, &str) = ("存工程", "Save");
pub(crate) const L_UNDO: (&str, &str) = ("撤销", "Undo");
pub(crate) const L_REDO: (&str, &str) = ("重做", "Redo");
pub(crate) const L_EXPORT: (&str, &str) = ("导出", "Export");
pub(crate) const L_NEW_TAB: (&str, &str) = ("+新标签", "+Tab");
pub(crate) const L_TAB_PREFIX: (&str, &str) = ("画布", "Canvas");
pub(crate) const L_CANCEL_JOB: (&str, &str) = ("取消任务", "Cancel");
pub(crate) const L_CANCELED: (&str, &str) = ("已取消", "Canceled");
pub(crate) const L_WORKING: (&str, &str) = ("后台处理中…", "Processing…");
pub(crate) const L_TAB_DEVELOP: (&str, &str) = ("调色", "Tone");
pub(crate) const L_TAB_TOOLS: (&str, &str) = ("工具", "Tools");
pub(crate) const L_TAB_LAYERS: (&str, &str) = ("图层", "Layers");
pub(crate) const L_TAB_ASTRO: (&str, &str) = ("天文", "Astro");
pub(crate) const L_TAB_DETAIL: (&str, &str) = ("细节", "Detail");
pub(crate) const L_TAB_FILE: (&str, &str) = ("文件", "File");
pub(crate) const L_DOCK_SELECT: (&str, &str) = ("选", "Sel");
pub(crate) const L_DOCK_BRUSH: (&str, &str) = ("笔", "Brs");
pub(crate) const L_DOCK_HEAL: (&str, &str) = ("修", "Hel");
pub(crate) const L_DOCK_CLONE: (&str, &str) = ("印", "Cln");
pub(crate) const L_DOCK_GRAD: (&str, &str) = ("渐", "Grd");
pub(crate) const L_DOCK_CROP: (&str, &str) = ("裁", "Crp");
pub(crate) const L_DOCK_MOVE: (&str, &str) = ("移", "Mov");
pub(crate) const L_DOCK_DROPPER: (&str, &str) = ("吸", "Eye");
pub(crate) const L_DOCK_HAND: (&str, &str) = ("手", "Pan");
pub(crate) const L_DOCK_A11Y_SELECT: (&str, &str) = ("矩形选框工具", "Selection Tool");
pub(crate) const L_DOCK_A11Y_BRUSH: (&str, &str) = ("画笔工具", "Brush Tool");
pub(crate) const L_DOCK_A11Y_HEAL: (&str, &str) = ("污点修复工具", "Spot Heal Tool");
pub(crate) const L_DOCK_A11Y_CLONE: (&str, &str) = ("仿制图章工具", "Clone Stamp Tool");
pub(crate) const L_DOCK_A11Y_GRAD: (&str, &str) = ("渐变蒙版工具", "Gradient Tool");
pub(crate) const L_DOCK_A11Y_CROP: (&str, &str) = ("裁切工具", "Crop Tool");
pub(crate) const L_DOCK_A11Y_MOVE: (&str, &str) = ("移动变换工具", "Transform Tool");
pub(crate) const L_DOCK_A11Y_DROPPER: (&str, &str) = ("吸管取色工具", "Eyedropper Tool");
pub(crate) const L_DOCK_A11Y_HAND: (&str, &str) = ("抓手缩放工具", "Hand Zoom Tool");
pub(crate) const L_THEME_CHANGED: (&str, &str) = ("已切换工作室主题", "Studio theme updated");
pub(crate) const L_LANG_CHANGED: (&str, &str) =
    ("界面已切换为中文", "Language switched to English");
pub(crate) const L_TAB_CREATED: (&str, &str) = ("已新建文档标签页", "New document tab created");
pub(crate) const L_SCOPES_DOCK_ON: (&str, &str) = ("已开启实时示波坞", "Live scopes dock enabled");
pub(crate) const L_SCOPES_DOCK_OFF: (&str, &str) = ("已关闭实时示波坞", "Live scopes dock hidden");
pub(crate) const L_DRAWER_HIDE: (&str, &str) = ("收起", "Hide");
pub(crate) const L_DRAWER_SHOW: (&str, &str) = ("面板", "Panel");
pub(crate) const L_COMPARE: (&str, &str) = ("对比", "Before");
pub(crate) const L_SPLIT: (&str, &str) = ("分屏", "Split");
pub(crate) const L_SIDE: (&str, &str) = ("并排", "Side");
pub(crate) const L_STRETCH: (&str, &str) = ("屏显拉伸", "Stretch");
pub(crate) const L_LINEAR: (&str, &str) = ("关闭拉伸", "Linear");
pub(crate) const L_RULERS: (&str, &str) = ("标尺", "Rulers");
pub(crate) const L_GUIDE: (&str, &str) = ("网格", "Grid");
pub(crate) const L_NAV: (&str, &str) = ("导航", "Nav");
pub(crate) const L_FIT: (&str, &str) = ("适屏", "Fit");
pub(crate) const L_APPLY_CROP: (&str, &str) = ("应用裁切", "Apply Crop");
pub(crate) const L_CANCEL_CROP: (&str, &str) = ("取消裁切", "Cancel");
pub(crate) const L_SCOPES_HDR: (&str, &str) = ("专业广播级示波器  /  SCOPES", "BROADCAST SCOPES");
pub(crate) const L_SCOPES_REF: (&str, &str) = ("刷新示波器", "Refresh");
pub(crate) const L_SCOPES_STARS: (&str, &str) = ("星点 FWHM 诊断", "Star FWHM");
pub(crate) const L_SCOPES_EMPTY_MSG: (&str, &str) = (
    "点击「刷新示波器」计算波形、分量与矢量图",
    "Click Refresh to compute broadcast scopes",
);
pub(crate) const L_TELEMETRY_HDR: (&str, &str) = (
    "动态范围与百分位  /  TELEMETRY",
    "DYNAMIC RANGE & TELEMETRY",
);
pub(crate) const L_DOC_DIM: (&str, &str) = ("画幅 / 图层", "Size / Layers");
pub(crate) const L_DR_EV: (&str, &str) = ("动态范围", "Dynamic Range");
pub(crate) const L_CHROMA_HUE: (&str, &str) = ("平均彩度 / 主色相", "Chroma / Hue");
pub(crate) const L_HDR_CLIP: (&str, &str) = ("线性越界 (暗 / 亮)", "Linear Clip (Lo/Hi)");
pub(crate) const L_WAVEFORM_HDR: (&str, &str) = ("亮度波形  /  LUMA WAVEFORM", "LUMA WAVEFORM");
pub(crate) const L_PARADE_HDR: (&str, &str) = ("RGB 分量示波  /  RGB PARADE", "RGB PARADE");
pub(crate) const L_VECTOR_HDR: (&str, &str) = ("矢量示波 / VECTOR", "VECTORSCOPE");
pub(crate) const L_CIE_HDR: (&str, &str) = ("CIE 1931 / GAMUT", "CIE 1931 GAMUT");
pub(crate) const L_ZONES_HDR: (&str, &str) = (
    "亚当斯十一区曝光  /  ZONE SYSTEM (0–X)",
    "ZONE SYSTEM (0–X)",
);
pub(crate) const L_STAR_HDR: (&str, &str) = ("星场光学诊断  /  STAR FWHM & HFR", "STAR FWHM & HFR");
pub(crate) const L_PROBE_HDR: (&str, &str) =
    ("全色域探针  /  MULTI-SPACE PROBE", "MULTI-SPACE PROBE");
pub(crate) const L_DIAG_OFF: (&str, &str) = ("关", "Off");
pub(crate) const L_DIAG_IRE: (&str, &str) = ("伪色", "IRE");
pub(crate) const L_DIAG_ZEBRA: (&str, &str) = ("斑马", "Zebra");
pub(crate) const L_DIAG_PEAK: (&str, &str) = ("峰值", "Peak");
pub(crate) const L_DIAG_GAMUT: (&str, &str) = ("溢色", "Gamut");
pub(crate) const L_DOCK_HIST: (&str, &str) = ("RGB 直方图", "RGB Histogram");
pub(crate) const L_DOCK_WAVE: (&str, &str) = ("亮度波形", "Luma Waveform");
pub(crate) const L_DOCK_PARADE: (&str, &str) = ("RGB 分量", "RGB Parade");
pub(crate) const L_DOCK_VEC: (&str, &str) = ("矢量图", "Vectorscope");
pub(crate) const L_STAR_COUNT: (&str, &str) = ("检出星数", "Star Count");
pub(crate) const L_STAR_FWHM: (&str, &str) = ("中位 FWHM / HFR", "Median FWHM / HFR");
pub(crate) const L_STAR_ECC: (&str, &str) = ("偏心率 / 天空噪声", "Eccentricity / Sky Noise");
pub(crate) const L_SCOPES_READY: (&str, &str) = ("示波器已更新", "Scopes updated");
pub(crate) const L_DIAG_READY: (&str, &str) = ("诊断视图已更新", "Diagnostic overlay updated");
pub(crate) const L_STARS_DIAG_READY: (&str, &str) =
    ("星场光学诊断完成", "Star optical diagnostics ready");
pub(crate) const L_AUTO_WB: (&str, &str) = ("自动白平衡", "Auto WB");
pub(crate) const L_AUTO_TONE: (&str, &str) = ("自动色调", "Auto Tone");
pub(crate) const L_GRP_CREATE: (&str, &str) = ("建图层组", "New Group");
pub(crate) const L_GRP_UNGROUP: (&str, &str) = ("解散图层组", "Ungroup");
pub(crate) const L_STYLE_BEVEL: (&str, &str) = ("斜面浮雕", "Bevel");
pub(crate) const L_STYLE_COLOR: (&str, &str) = ("颜色叠加", "ColorFX");
pub(crate) const L_STYLE_SIZE: (&str, &str) = ("样式尺寸", "Style Size");
pub(crate) const L_STYLE_DEPTH: (&str, &str) = ("样式强度", "Style Depth");
pub(crate) const L_MASK_DENSITY: (&str, &str) = ("蒙版密度", "Mask Density");
pub(crate) const L_MASK_FEATHER: (&str, &str) = ("蒙版羽化", "Mask Feather");
pub(crate) const L_MASK_FX_APPLY: (&str, &str) = ("应用蒙版属性", "Apply Mask FX");
pub(crate) const L_MASK_LINK: (&str, &str) = ("链接蒙版", "Link Mask");
pub(crate) const L_BLEND_IF_RGB: (&str, &str) = ("RGB 颜色带", "RGB Blend-If");
pub(crate) const L_ADD_SHAPE: (&str, &str) = ("+矢量形状", "+Shape");
pub(crate) const L_ADD_TEXT: (&str, &str) = ("+矢量文字", "+Text");
pub(crate) const L_UPDATE_TEXT: (&str, &str) = ("更新文字", "Update Text");
pub(crate) const L_RASTER_TEXT: (&str, &str) = ("栅格化文字", "Raster Text");
pub(crate) const L_SMART_CONVERT: (&str, &str) = ("转智能对象", "Smart Obj");
pub(crate) const L_SMART_BLUR: (&str, &str) = ("+高斯模糊", "+Blur");
pub(crate) const L_SMART_USM: (&str, &str) = ("+USM", "+USM");
pub(crate) const L_SMART_HP: (&str, &str) = ("+高反差", "+HighPass");
pub(crate) const L_SMART_MOTION: (&str, &str) = ("+动感模糊", "+Motion");
pub(crate) const L_SMART_NOISE: (&str, &str) = ("+颗粒", "+Noise");
pub(crate) const L_SMART_RASTER: (&str, &str) = ("栅格化智能", "Rasterize");
pub(crate) const L_SELECT_SUBJECT: (&str, &str) = ("主体选择", "Select Subject");
pub(crate) const L_CONTENT_FILL: (&str, &str) = ("内容识别填", "Content Fill");
pub(crate) const L_QUICK_SELECT: (&str, &str) = ("快速选择", "Quick Select");
pub(crate) const L_PUPPET_WARP: (&str, &str) = ("操控变形", "Puppet Warp");
pub(crate) const L_DECONTAM: (&str, &str) = ("边缘去色", "Decontam");
pub(crate) const L_LOCAL_APPLY: (&str, &str) = ("应用局部调整", "Apply Local");
pub(crate) const L_CURVE_APPLY: (&str, &str) = ("应用参数曲线", "Apply Curve");
pub(crate) const L_CALIB_APPLY: (&str, &str) = ("应用相机校准", "Apply Calib");
pub(crate) const L_PRESENCE_APPLY: (&str, &str) = ("应用质感清晰", "Apply Presence");
pub(crate) const L_STARLESS: (&str, &str) = ("星点剥离", "Starless");
pub(crate) const L_RECOMPOSE: (&str, &str) = ("星点回合成", "Recompose");
pub(crate) const L_SCNR: (&str, &str) = ("SCNR 去绿", "SCNR Green");
pub(crate) const L_GHS: (&str, &str) = ("GHS 拉伸", "GHS");
pub(crate) const L_ARCSINH: (&str, &str) = ("Arcsinh 拉伸", "Arcsinh");
pub(crate) const L_AUTO_STF: (&str, &str) = ("Auto-STF", "Auto-STF");
pub(crate) const L_PCC: (&str, &str) = ("PCC 色彩校准", "PCC");
pub(crate) const L_TV_RL: (&str, &str) = ("Moffat TV-RL", "TV-RL");
pub(crate) const L_STAR_TILT: (&str, &str) = ("3×3 星场倾角", "3×3 Tilt");
pub(crate) const L_AGENT_SEARCH: (&str, &str) = ("搜目录", "Search");
pub(crate) const L_AGENT_DRY_RUN: (&str, &str) = ("试运行预览", "Dry-Run");
pub(crate) const L_AGENT_RUN_RECIPE: (&str, &str) = ("运行方案", "Run Recipe");
pub(crate) const L_AGENT_SAVE_CP: (&str, &str) = ("存检查点", "Save CP");
pub(crate) const L_AGENT_RESTORE_CP: (&str, &str) = ("恢复检查点", "Restore CP");
pub(crate) const L_AGENT_RUN_QA: (&str, &str) = ("QA 对比", "Run QA");
pub(crate) const L_VS_TAB_EDIT: (&str, &str) = ("剪辑", "Edit");
pub(crate) const L_VS_TAB_FX: (&str, &str) = ("特效", "FX");
pub(crate) const L_VS_TAB_AUDIO: (&str, &str) = ("音频", "Audio");
pub(crate) const L_VS_TAB_SUBS: (&str, &str) = ("字幕", "Subs");
pub(crate) const L_VS_ADD_KEY: (&str, &str) = ("+关键帧", "+Key");
pub(crate) const L_VS_DEL_KEY: (&str, &str) = ("删关键帧", "-Key");
pub(crate) const L_VS_ADD_MARKER: (&str, &str) = ("+标记", "+Marker");
pub(crate) const L_VS_DEL_MARKER: (&str, &str) = ("删标记", "-Marker");
pub(crate) const L_VS_PROXY: (&str, &str) = ("代理模式", "Proxy");
pub(crate) const L_VS_EXPORT_MODAL: (&str, &str) = ("高级导出", "Export Modal");
pub(crate) const L_VS_ADD_AUDIO_TR: (&str, &str) = ("+音轨", "+Audio");
pub(crate) const L_VS_APPLY_MIX: (&str, &str) = ("应用混音", "Apply Mix");
pub(crate) const L_VS_MEASURE_LUFS: (&str, &str) = ("测响度 LUFS", "Measure LUFS");
pub(crate) const L_VS_ADD_CUE: (&str, &str) = ("+字幕条", "+Cue");
pub(crate) const L_VS_IMPORT_SUB: (&str, &str) = ("导入字幕", "Import Sub");
pub(crate) const L_VS_EXPORT_SUB: (&str, &str) = ("导出字幕", "Export Sub");
pub(crate) const L_VS_TOGGLE_SUB: (&str, &str) = ("显隐字幕", "Show Subs");
pub(crate) const L_VS_STABILIZE: (&str, &str) = ("4-DOF 防抖", "4-DOF Stab");
pub(crate) const L_VS_CLEAR_FX: (&str, &str) = ("清空特效", "Clear FX");
#[cfg(not(target_arch = "wasm32"))]
pub(crate) const L_VS_DROP_LOADED: (&str, &str) = ("已拖入加载文件", "Dropped files loaded");
pub(crate) const L_GRADE_PREVIEW: (&str, &str) = (GRADE, "Preview");
pub(crate) const L_GRADE_RESTORE: (&str, &str) = (RESTORE, "Reset");
pub(crate) const L_GRADE_APPLY: (&str, &str) = (APPLY, "Apply");
pub(crate) const L_GRADE_CURVES: (&str, &str) = (OPEN_CURVES, "Curves");
pub(crate) const L_GRADE_HOT: (&str, &str) = (HOT_PREVIEW, "Hot Pixels");
pub(crate) const L_GRADE_HIGH_ISO: (&str, &str) = (HIGH_ISO, "High ISO");
pub(crate) const L_PRO_GRADE: (&str, &str) = (pro_panels::PRO_GRADE_BTN, "Pro Develop");
pub(crate) const L_LIGHT_HDR: (&str, &str) = (LIGHT, "LIGHT");
pub(crate) const L_CHROMA_HDR: (&str, &str) = (CHROMA, "COLOR");
pub(crate) const L_PRESENCE_HDR: (&str, &str) = (PRESENCE, "PRESENCE");
pub(crate) const L_TRACK_EN: [&str; 19] = [
    "Exposure",
    "Contrast",
    "Highlights",
    "Shadows",
    "Whites",
    "Blacks",
    "Temperature",
    "Tint",
    "Saturation",
    "Vibrance",
    "Clarity",
    "Dehaze",
    "Vignette",
    "Sharpen",
    "Denoise",
    "Astro Stretch",
    "Sky Gradient",
    "Chroma Noise",
    "Hot Pixels",
];
