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
pub(crate) const L_UNDO: (&str, &str) = (UNDO, "Undo");
pub(crate) const L_REDO: (&str, &str) = (REDO, "Redo");
pub(crate) const L_EXPORT: (&str, &str) = ("导出", "Export");
pub(crate) const L_NEW_TAB: (&str, &str) = ("+新标签", "+Photo");
pub(crate) const L_NEW_VIDEO_TAB: (&str, &str) = ("+视频项目", "+Video");
pub(crate) const L_FORK_TAB: (&str, &str) = ("分支", "Fork");
pub(crate) const L_TAB_PREFIX: (&str, &str) = ("画布", "Canvas");
pub(crate) const L_VIDEO_TAB_PREFIX: (&str, &str) = ("视频", "Video");
pub(crate) const L_FORK_PREFIX: (&str, &str) = ("分支", "Fork");
pub(crate) const L_DUAL_PROJECT: (&str, &str) = ("双项目", "Dual Project");
pub(crate) const L_DUAL_NEXT_B: (&str, &str) = ("切换B", "Next B");
pub(crate) const L_DUAL_FOCUS_B: (&str, &str) = ("聚焦B", "Focus B");
pub(crate) const L_SYNC_GRADE: (&str, &str) = ("同步调色", "Sync Grade");
pub(crate) const L_COPY_LAYER_B: (&str, &str) = ("传层到B", "Copy Layer -> B");
pub(crate) const L_TAB_VIDEO_CREATED: (&str, &str) =
    ("已新建多轨视频项目标签页", "New video project tab created");
pub(crate) const L_TAB_FORKED: (&str, &str) =
    ("已创建项目分支标签页", "Forked project into new tab");
pub(crate) const L_DUAL_NEED_TWO: (&str, &str) = (
    "请先打开至少 2 个项目标签页",
    "Open at least 2 project tabs for Dual View",
);
pub(crate) const L_DUAL_ON: (&str, &str) = (
    "已开启双项目同步分屏视图",
    "Dual-Project split view enabled",
);
pub(crate) const L_DUAL_OFF: (&str, &str) = ("已退出双项目视图", "Dual-Project split view closed");
pub(crate) const L_GRADE_SYNCED: (&str, &str) = (
    "已将项目 A 调色同步至项目 B",
    "Synced Project A color grade to Project B",
);
pub(crate) const L_LAYER_COPIED_B: (&str, &str) = (
    "已将当前图层/画面复制到项目 B",
    "Copied active layer/frame to Project B",
);
pub(crate) const L_TAB_JOB_BUSY: (&str, &str) = (
    "当前项目后台任务运行中，可切换编辑其他项目",
    "Project job running; switch tabs freely",
);
pub(crate) const L_TAB_JOB_DONE: (&str, &str) =
    ("后台项目任务已完成", "Background project job complete");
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
pub(crate) const L_FIT: (&str, &str) = (FIT, "Fit");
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
pub(crate) const L_VS_EXPORT_MODAL: (&str, &str) = ("高级导出", "Export");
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
pub(crate) const L_STATUS_EN_MAP: [(&str, &str); 29] = [
    (DONE, "Done"),
    (READY, "Ready"),
    (WORK, "Working..."),
    (BEFORE_MSG, "Showing original"),
    (DISPLAY_ONLY, "Display stretch preview"),
    (video_studio::VS_STATUS_READY, "Video frame rendered"),
    (video_studio::VS_STATUS_SENT_PHOTO, "Frame sent to Photo"),
    (video_studio::VS_STATUS_NO_CLIP, "Select a video clip first"),
    (COMPARE_SPLIT_MSG, "Split compare · drag divider"),
    (COMPARE_SIDE_MSG, "Side-by-side · Original / Edited"),
    (RULERS_ON_MSG, "Pixel rulers enabled"),
    (RULERS_OFF_MSG, "Pixel rulers hidden"),
    (GUIDE_THIRDS_MSG, "Guides · Rule of Thirds"),
    (GUIDE_GOLDEN_MSG, "Guides · Golden Ratio"),
    (GUIDE_PIXEL_MSG, "Guides · Pixel Grid"),
    (GUIDE_OFF_MSG, "Guides hidden"),
    (NAV_ON_MSG, "Navigator enabled"),
    (NAV_OFF_MSG, "Navigator hidden"),
    (QUICK_MASK_ON_MSG, "Quick Mask (Rubylith) enabled"),
    (QUICK_MASK_OFF_MSG, "Quick Mask hidden"),
    (SPACE_PAN_ON_MSG, "Hand pan mode (Space)"),
    (SPACE_PAN_OFF_MSG, "Tool mode restored"),
    (ACTUAL_PIXELS_MSG, "1:1 Actual Pixels"),
    (pro_panels::PRO_CUBE_DONE.0, pro_panels::PRO_CUBE_DONE.1),
    (video_studio::VS_EDL_DONE.0, video_studio::VS_EDL_DONE.1),
    (
        video_studio::VS_FCPXML_DONE.0,
        video_studio::VS_FCPXML_DONE.1,
    ),
    (
        video_studio::VS_CHAPTERS_DONE.0,
        video_studio::VS_CHAPTERS_DONE.1,
    ),
    (
        video_studio::VS_SHOT_MATCH_DONE.0,
        video_studio::VS_SHOT_MATCH_DONE.1,
    ),
    (
        video_studio::VS_NORM_LUFS_DONE.0,
        video_studio::VS_NORM_LUFS_DONE.1,
    ),
];
pub(crate) const L_VS_TITLE_PAIR: (&str, &str) = (video_studio::VS_TITLE, "VIDEO STUDIO");
pub(crate) const L_VS_BACK_PAIR: (&str, &str) = (video_studio::VS_BACK, "← Photo");
pub(crate) const L_VS_TO_PHOTO_PAIR: (&str, &str) = (video_studio::VS_TO_PHOTO, "To Photo");
pub(crate) const L_VS_TO_SCOPES_PAIR: (&str, &str) = (video_studio::VS_TO_SCOPES, "Scopes");
pub(crate) const L_VS_PLAY_PAIR: (&str, &str) = (video_studio::VS_PLAY, "Play");
pub(crate) const L_VS_PAUSE_PAIR: (&str, &str) = (video_studio::VS_PAUSE, "Pause");
pub(crate) const L_VS_PREV_PAIR: (&str, &str) = (video_studio::VS_PREV, "Prev");
pub(crate) const L_VS_NEXT_PAIR: (&str, &str) = (video_studio::VS_NEXT, "Next");
pub(crate) const L_VS_SPLIT_PAIR: (&str, &str) = (video_studio::VS_SPLIT, "Split");
pub(crate) const L_VS_TZOOM_OUT_PAIR: (&str, &str) = (video_studio::VS_TZOOM_OUT, "T-");
pub(crate) const L_VS_TZOOM_IN_PAIR: (&str, &str) = (video_studio::VS_TZOOM_IN, "T+");
pub(crate) const L_VS_DSP_EQ_PAIR: (&str, &str) = (video_studio::VS_DSP_EQ, "3-Band EQ");
pub(crate) const L_VS_DSP_COMP_PAIR: (&str, &str) = (video_studio::VS_DSP_COMP, "Comp");
pub(crate) const L_VS_DSP_LIM_PAIR: (&str, &str) = (video_studio::VS_DSP_LIM, "Limiter");
pub(crate) const L_VS_DSP_GATE_PAIR: (&str, &str) = (video_studio::VS_DSP_GATE, "Gate");
pub(crate) const L_VS_DSP_DUCK_PAIR: (&str, &str) = (video_studio::VS_DSP_DUCK, "Ducking");
pub(crate) const L_VS_CLIP_SOLID_EN: &str = "Backdrop";
pub(crate) const L_VS_CLIP_TEXT_EN: &str = "Title";
pub(crate) const L_VS_CLIP_PHOTO_EN: &str = "Photo Clip";
pub(crate) const L_VS_CLIP_GREEN_EN: &str = "Green Screen";
pub(crate) const L_PRO_ASTRO_BTN: (&str, &str) = (pro_panels::PRO_ASTRO_BTN, "Pro Astro / Drizzle");
pub(crate) const L_PRO_BACK: (&str, &str) = (pro_panels::PRO_BACK, "Back");
pub(crate) const L_PRO_STAR_DIAG: (&str, &str) = (pro_panels::PRO_STAR_DIAG, "Star FWHM/HFR");
pub(crate) const L_PRO_ASTRO_TITLE: (&str, &str) =
    (pro_panels::PRO_ASTRO_TITLE, "DRIZZLE & DECONVOLUTION");
pub(crate) const L_PRO_DRIZZLE_2X: (&str, &str) = (pro_panels::PRO_DRIZZLE_2X, "2× Drizzle");
pub(crate) const L_PRO_DRIZZLE_3X: (&str, &str) = (pro_panels::PRO_DRIZZLE_3X, "3× Drizzle");
pub(crate) const L_PRO_RL_SIGMA: (&str, &str) = (pro_panels::PRO_RL_SIGMA, "PSF Sigma");
pub(crate) const L_PRO_RL_ITERS: (&str, &str) = (pro_panels::PRO_RL_ITERS, "Iterations");
pub(crate) const L_PRO_RL_APPLY: (&str, &str) = (pro_panels::PRO_RL_APPLY, "RL Deconvolve");
pub(crate) const L_PRO_COMET_DX: (&str, &str) = (pro_panels::PRO_COMET_DX, "Comet dX");
pub(crate) const L_PRO_COMET_DY: (&str, &str) = (pro_panels::PRO_COMET_DY, "Comet dY");
pub(crate) const L_PRO_COMET_STACK: (&str, &str) = (pro_panels::PRO_COMET_STACK, "Comet Stack");
pub(crate) const L_PRO_MASTER_BIAS: (&str, &str) = (pro_panels::PRO_MASTER_BIAS, "Master Bias");
pub(crate) const L_PRO_MASTER_DARK: (&str, &str) = (pro_panels::PRO_MASTER_DARK, "Master Dark");
pub(crate) const L_PRO_MASTER_FLAT: (&str, &str) = (pro_panels::PRO_MASTER_FLAT, "Master Flat");
pub(crate) const L_LYR_CHANNEL: (&str, &str) = (CHANNEL_PANEL, "Channels");
pub(crate) const L_LYR_ADD: (&str, &str) = (ADD_LAYER, "New");
pub(crate) const L_LYR_CLONE: (&str, &str) = (CLONE, "Clone");
pub(crate) const L_LYR_DEL: (&str, &str) = (DELETE_LAYER, "Delete");
pub(crate) const L_LYR_UP: (&str, &str) = (RAISE, "Up");
pub(crate) const L_LYR_DOWN: (&str, &str) = (LOWER, "Down");
pub(crate) const L_LYR_VIS: (&str, &str) = (VISIBLE, "Toggle");
pub(crate) const L_LYR_CLIP: (&str, &str) = (CLIP, "Clip");
pub(crate) const L_LYR_SOLO: (&str, &str) = (SOLO, "Solo");
pub(crate) const L_LYR_OTHERS: (&str, &str) = (SHOW_OTHERS, "Show Others");
pub(crate) const L_LYR_MASK_TITLE: (&str, &str) = (MASK_TITLE, "LAYER MASK");
pub(crate) const L_LYR_MASK_WHITE: (&str, &str) = (MASK_WHITE, "Add White Mask");
pub(crate) const L_LYR_MASK_ON: (&str, &str) = (MASK_ON, "Enable Mask");
pub(crate) const L_LYR_MASK_OFF: (&str, &str) = (MASK_OFF, "Disable Mask");
pub(crate) const L_LYR_MASK_INV: (&str, &str) = (INVERT_MASK, "Invert Mask");
pub(crate) const L_LYR_MASK_DEL: (&str, &str) = (NO_MASK, "Remove Mask");
pub(crate) const L_LYR_MASK_REP: (&str, &str) = (MASK_REPLACE, "Replace Mask");
pub(crate) const L_LYR_MASK_APPLY: (&str, &str) = (MASK_APPLY, "Apply Mask");
pub(crate) const L_LYR_MASK_TO_SEL: (&str, &str) = (MASK_TO_SELECTION, "Mask to Sel");
pub(crate) const L_LYR_MASK_SHOW: (&str, &str) = (MASK_SHOW, "Reveal Sel");
pub(crate) const L_LYR_MASK_SHOW_REP: (&str, &str) = (MASK_SHOW_REPLACE, "Replace & Reveal");
pub(crate) const L_LYR_MASK_BTN: (&str, &str) = (MASK_BUTTON, "Sel to Mask");
pub(crate) const L_LYR_MASK_GUIDE: (&str, &str) =
    (MASK_GUIDE, "Mask hides, reveal shows. White is visible.");
pub(crate) const L_LYR_MASK_HIDDEN: (&str, &str) =
    (MASK_HIDDEN, "Disabled · mask transforms with layer");
pub(crate) const L_LYR_MASK_SEL_HINT: (&str, &str) = (
    MASK_SELECTION_HINT,
    "Reveal clears selection; Sel to Mask hides selection.",
);
pub(crate) const L_LYR_OPACITY: (&str, &str) = (OPACITY, "Opacity");
pub(crate) const L_LYR_BLENDING: (&str, &str) = (BLENDING, "BLEND MODE");
pub(crate) const L_LYR_MERGE: (&str, &str) = (MERGE_DOWN, "Merge Down");
pub(crate) const L_LYR_FLATTEN: (&str, &str) = (FLATTEN, "Flatten");
pub(crate) const L_LYR_TEXT_HINT: (&str, &str) = (TEXT_HINT, "Text / Layer Name");
pub(crate) const L_LYR_RENAME: (&str, &str) = (NAME_BUTTON, "Rename");
pub(crate) const L_LYR_HINT: (&str, &str) = (LAYER_HINT, "Top to bottom: foreground to background");
pub(crate) const L_SURFACES_EN: [&str; 12] = [
    "Normal",
    "Multiply",
    "Screen",
    "Overlay",
    "Lighten",
    "Darken",
    "Difference",
    "Color Dodge",
    "Color Burn",
    "Soft Light",
    "Hard Light",
    "Exclusion",
];
pub(crate) const L_PRO_MORE_BLENDS: (&str, &str) =
    (pro_panels::PRO_MORE_BLENDS_BTN, "All 27 Blends");
pub(crate) const L_PRO_FREQ_SEP: (&str, &str) = (pro_panels::PRO_FREQ_SEP_BTN, "Freq Sep (4px)");
pub(crate) const L_PRO_FILL_OP: (&str, &str) = (pro_panels::PRO_FILL_OP_LABEL, "Fill Opacity");
pub(crate) const L_PRO_FILL_APPLY: (&str, &str) = (pro_panels::PRO_FILL_OP_APPLY, "Apply Fill");
pub(crate) const L_PRO_LOCK_A: (&str, &str) = (pro_panels::PRO_LOCK_ALPHA, "Lock Alpha");
pub(crate) const L_PRO_LOCK_P: (&str, &str) = (pro_panels::PRO_LOCK_PIXELS, "Lock Pixels");
pub(crate) const L_PRO_BIF_DARK: (&str, &str) = (pro_panels::PRO_BLEND_IF_DARK, "BlendIf:Dark");
pub(crate) const L_PRO_BIF_LIGHT: (&str, &str) = (pro_panels::PRO_BLEND_IF_LIGHT, "BlendIf:Light");
pub(crate) const L_PRO_BIF_CLEAR: (&str, &str) = (pro_panels::PRO_BLEND_IF_CLEAR, "Clear BlendIf");
pub(crate) const L_PRO_ADJ_HDR: (&str, &str) =
    (pro_panels::PRO_ADJ_TITLE, "ADJUSTMENT LAYERS & FX");
pub(crate) const L_PRO_ADJ_EXP: (&str, &str) = (pro_panels::PRO_ADJ_EXP, "+Exposure");
pub(crate) const L_PRO_ADJ_HSL: (&str, &str) = (pro_panels::PRO_ADJ_HSL, "+HSL");
pub(crate) const L_PRO_ADJ_BW: (&str, &str) = (pro_panels::PRO_ADJ_BW, "+B&W");
pub(crate) const L_PRO_ADJ_VIB: (&str, &str) = (pro_panels::PRO_ADJ_VIB, "+Vibrance");
pub(crate) const L_PRO_ADJ_LEVELS: (&str, &str) = (pro_panels::PRO_ADJ_LEVELS, "+Levels");
pub(crate) const L_PRO_ADJ_BAL: (&str, &str) = (pro_panels::PRO_ADJ_BAL, "+Color Bal");
pub(crate) const L_PRO_ADJ_BC: (&str, &str) = (pro_panels::PRO_ADJ_BC, "+Bright/Con");
pub(crate) const L_PRO_ADJ_GMAP: (&str, &str) = (pro_panels::PRO_ADJ_GMAP, "+Grad Map");
pub(crate) const L_PRO_ADJ_THRESH: (&str, &str) = (pro_panels::PRO_ADJ_THRESH, "+Threshold");
pub(crate) const L_PRO_ADJ_INV: (&str, &str) = (pro_panels::PRO_ADJ_INV, "+Invert");
pub(crate) const L_PRO_ADJ_POST: (&str, &str) = (pro_panels::PRO_ADJ_POST, "+Posterize");
pub(crate) const L_PRO_ST_SHADOW: (&str, &str) = (pro_panels::PRO_STYLE_SHADOW, "Shadow");
pub(crate) const L_PRO_ST_GLOW: (&str, &str) = (pro_panels::PRO_STYLE_GLOW, "Glow");
pub(crate) const L_PRO_ST_STROKE: (&str, &str) = (pro_panels::PRO_STYLE_STROKE, "Stroke");
pub(crate) const L_PRO_ST_CLEAR: (&str, &str) = (pro_panels::PRO_STYLE_CLEAR, "Clear FX");
pub(crate) const L_EXT_BLENDS_EN: [&str; 15] = [
    "Dissolve",
    "Linear Burn",
    "Darker Color",
    "Linear Dodge",
    "Lighter Color",
    "Vivid Light",
    "Linear Light",
    "Pin Light",
    "Hard Mix",
    "Subtract",
    "Divide",
    "Hue",
    "Saturation",
    "Color",
    "Luminosity",
];
