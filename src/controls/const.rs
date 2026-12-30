use super::*;

pub(crate) const TOOLS: &str = "工具";
pub(crate) const LAYERS: &str = "图层";
pub(crate) const DETAIL: &str = "细节";
pub(crate) const FILE: &str = "文件";
pub(crate) const GRADE: &str = "试调";
pub(crate) const APPLY: &str = "应用";
pub(crate) const RESTORE: &str = "复原";
pub(crate) const AUTO: &str = "自动色阶";
pub(crate) const BG: &str = "去光害梯度";
pub(crate) const SHARP: &str = "六层小波  /  WAVELETS";
pub(crate) const THRESHOLD: &str = "噪声阈值";
pub(crate) const PRESET: &str = "行星预设";
pub(crate) const SHARPEN: &str = "小波锐化";
pub(crate) const REGISTER: &str = "配准序列";
pub(crate) const CALIBRATE: &str = "校准当前层";
pub(crate) const MASTERS: &str = "校准主帧  /  MASTERS";
pub(crate) const CLEAR: &str = "清空";
pub(crate) const ADD_LAYER: &str = "新建";
pub(crate) const CLONE: &str = "复制";
pub(crate) const DELETE_LAYER: &str = "删除";
pub(crate) const RAISE: &str = "上移";
pub(crate) const LOWER: &str = "下移";
pub(crate) const VISIBLE: &str = "显隐";
pub(crate) const FLATTEN: &str = "合并可见";
pub(crate) const OPACITY: &str = "不透明度";
pub(crate) const BLENDING: &str = "混合模式";
pub(crate) const MASK_BUTTON: &str = "选区转蒙版";
pub(crate) const INVERT_MASK: &str = "反相蒙版";
pub(crate) const NO_MASK: &str = "移除蒙版";
pub(crate) const RADIUS: &str = "半径 · px";
pub(crate) const TEXT_HINT: &str = "文字内容 / 图层名称";
pub(crate) const SELECT_LABEL: &str = "选区与几何  /  GEOMETRY";
pub(crate) const FILL: &str = "填充";
pub(crate) const DESELECT: &str = "取消选区";
pub(crate) const INVERSE: &str = "反选";
pub(crate) const FLIPX: &str = "水平翻转";
pub(crate) const FLIPY: &str = "垂直翻转";
pub(crate) const ROTATE: &str = "旋转 90°";
pub(crate) const RESIZE: &str = "缩放图像";
pub(crate) const NEW_DOC: &str = "新建画布";
pub(crate) const SIZE_TITLE: &str = "尺寸  /  PIXELS";
pub(crate) const WIDTH_LABEL: &str = "宽度";
pub(crate) const HEIGHT_LABEL: &str = "高度";
pub(crate) const EXPORT_LABEL: &str = "导出格式";
pub(crate) const OPEN_FILE: &str = "打开";
pub(crate) const NEW_INPUT: &str = "导入图层";
pub(crate) const SAVE_FILE: &str = "存工程";
pub(crate) const EXPORT_FILE: &str = "导出";
pub(crate) const UNDO: &str = "撤销";
pub(crate) const REDO: &str = "重做";
pub(crate) const ZOOM_OUT: &str = "−";
pub(crate) const ZOOM_IN: &str = "+";
pub(crate) const FIT: &str = "适屏";
pub(crate) const COMPARE: &str = "对比";
pub(crate) const FILE_MENU: &str = "文件与工程";
pub(crate) const NAME_BUTTON: &str = "重命名";
pub(crate) const PARAMS: &str = "线性 RGB · 应用于活动层";
pub(crate) const STAR_LABEL: &str = "请选择同尺寸序列，按可见层处理";
pub(crate) const TOOLS_HELP: &str = "拖动绘制或框选，单击放置文字";
pub(crate) const BRUSHES: &str = "平移 画笔 橡皮 减淡 加深 蒙版 矩选 椭选 裁切 移层 文字 吸管 矩形 椭圆 恢复笔 套索 魔棒 污点修 涂抹 模糊笔 锐化笔 液化";
pub(crate) const SURFACES: &str =
    "正常 正片叠底 滤色 叠加 变亮 变暗 差值 颜色减淡 颜色加深 柔光 强光 排除";
pub(crate) const EXPOSURE_KEY: &str = "exposure";
pub(crate) const EXPOSURE_LIMITS: (f32, f32) = (-5.0, 5.0);
pub(crate) const TEMPERATURE_KEY: &str = "temperature";
pub(crate) const TINT_KEY: &str = "tint";
pub(crate) const HIGH_ISO: &str = "高感降噪";
pub(crate) const HOT_PREVIEW: &str = "去彩点";
pub(crate) const HOT_KEY: &str = "hot_pixel";
pub(crate) const TRACKS: [Track; 19] = [
    (
        "曝光",
        EXPOSURE_KEY,
        EXPOSURE_LIMITS,
        Adjustments::set_exposure,
        None,
    ),
    (
        "对比度",
        "contrast",
        (-1.0, 1.0),
        Adjustments::set_contrast,
        None,
    ),
    (
        "高光",
        "highlights",
        (-1.0, 1.0),
        Adjustments::set_highlights,
        None,
    ),
    (
        "阴影",
        "shadows",
        (-1.0, 1.0),
        Adjustments::set_shadows,
        None,
    ),
    (
        "白色色阶",
        "whites",
        (-1.0, 1.0),
        Adjustments::set_whites,
        None,
    ),
    (
        "黑色色阶",
        "blacks",
        (-1.0, 1.0),
        Adjustments::set_blacks,
        None,
    ),
    (
        "色温",
        TEMPERATURE_KEY,
        (-1.0, 1.0),
        Adjustments::set_temperature,
        None,
    ),
    ("色调", TINT_KEY, (-1.0, 1.0), Adjustments::set_tint, None),
    (
        "饱和度",
        "saturation",
        (-1.0, 1.0),
        Adjustments::set_saturation,
        None,
    ),
    (
        "鲜艳度",
        "vibrance",
        (-1.0, 1.0),
        Adjustments::set_vibrance,
        None,
    ),
    (
        "清晰度",
        "clarity",
        (-1.0, 1.0),
        Adjustments::set_clarity,
        None,
    ),
    ("去雾", "dehaze", (0.0, 1.0), Adjustments::set_dehaze, None),
    (
        "暗角",
        "vignette",
        (0.0, 1.0),
        Adjustments::set_vignette,
        None,
    ),
    (
        "锐化",
        "sharpen",
        (0.0, 1.0),
        Adjustments::set_sharpen,
        None,
    ),
    (
        "降噪",
        "denoise",
        (0.0, 1.0),
        Adjustments::set_denoise,
        Some(0.20),
    ),
    (
        "星空拉伸",
        "stretch",
        (0.0, 1.0),
        Adjustments::set_stretch,
        None,
    ),
    (
        "天空渐变",
        "gradient",
        (0.0, 1.0),
        Adjustments::set_gradient,
        None,
    ),
    (
        "色彩降噪",
        "chroma_noise",
        (0.0, 1.0),
        Adjustments::set_chroma_noise,
        Some(0.65),
    ),
    (
        "彩点修复",
        HOT_KEY,
        (0.0, 1.0),
        Adjustments::set_hot_pixel,
        None,
    ),
];
pub(crate) const WAVES: &str = "一层·细节 二层 三层 四层 五层 六层·大尺度";
pub(crate) const INTEGRATORS: [(&str, &str, Combine); 5] = [
    ("均值", "mean", Combine::Mean),
    ("Sigma", "sigma", Combine::Sigma),
    ("中值", "median", Combine::Median),
    ("亮部", "max", Combine::Maximum),
    ("星轨", "trail", Combine::Trail),
];
pub(crate) const ALIGNMENTS: [(&str, &str, Registration); 4] = [
    (PLANET, "planet", Registration::Planet),
    (STARS, "stars", Registration::Stars),
    (SURFACE, "surface", Registration::Surface),
    (OFF, "none", Registration::None),
];
pub(crate) const SAVE_REPORT: &str = "导出 CSV";
pub(crate) const MANUAL_PICKS: &str = "手动选帧";
pub(crate) const APPLY_PICKS: &str = "按勾选重算";
pub(crate) const CANCEL_PICKS: &str = "取消选帧";
pub(crate) const EXCLUDED: &str = "手动排除";
pub(crate) const PICK_HINT: &str = "保留原配准 · 仅合成已选帧 · % 为相对清晰度";
pub(crate) const SHOW_COMPOSITE: &str = "看合成";
pub(crate) const STACK_REPORT: &str = "堆栈报告";
pub(crate) const STACK_SELECTION: &str = "选区评帧堆栈";
pub(crate) const STACK_SELECTION_HINT: &str = "只按选区挑帧，合成完整画面";
pub(crate) const STACK_FULL_SCOPE: &str = "评分范围：全图";
pub(crate) const STACK_SELECTION_SCOPE: &str = "评分范围：原图选区";
pub(crate) const ROWS_PER_PAGE: usize = 4;
pub(crate) const PREVIOUS_STACK: &str = "上一页";
pub(crate) const NEXT_STACK: &str = "下一页";
pub(crate) const KEPT: &str = "入选";
pub(crate) const DROPPED: &str = "落选";
pub(crate) const NO_DETAIL: &str = "空白剔除";
pub(crate) const REFERENCE: &str = "参考帧";
pub(crate) const QUALITY_NOTE: &str = "百分比为本组相对清晰度，不是成功率";
pub(crate) const OFFSET_NOTE: &str = "全局采样偏移 · 右为 +X，下为 +Y";
pub(crate) const SELECTION_SETTINGS: &str = "选帧与合成";
pub(crate) const TRAIL_HINT: &str = "星轨：建议关闭配准并保留全部帧";
pub(crate) const FLATS: &str = "暗帧 平场 偏置";
pub(crate) const FORMATS: [(&str, &str); 8] = [
    ("png", "PNG · 16 位 · 透明"),
    ("tif", "TIFF · 16 位 · 透明"),
    ("jpg", "JPEG · 8 位有损 · 不透明"),
    ("webp", "WebP · 8 位无损 · 透明"),
    ("exr", "EXR · 32 位浮点 · 线性"),
    ("fits", "FITS · 浮点 · 线性"),
    ("psd", "PSD · 32 位图层 · 曲线烘焙"),
    ("psb", "PSB · 32 位图层 · 曲线烘焙"),
];
pub(crate) const DOC_HINT: &str = "保留曲线和选区请存工程";
pub(crate) const LOCAL_ADJUST: &str = "应用到选区或当前层";
pub(crate) const LAYER_HINT: &str = "从上到下为前景至背景";
pub(crate) const CLIP: &str = "剪贴";
pub(crate) const CHROMA: &str = "颜色";
pub(crate) const PRESENCE: &str = "质感";
pub(crate) const CAL_NOTE: &str = "使用已选主帧 · 可单独加载";
pub(crate) const MERGE_DOWN: &str = "向下合并";
pub(crate) const FEATHER: &str = "羽化选区";
pub(crate) const FEATHER_PX: &str = "羽化半径 · px";
pub(crate) const GRADIENT_LINEAR: &str = "线性渐变";
pub(crate) const GRADIENT_RADIAL: &str = "径向渐变";
pub(crate) const GRADIENT_HINT: &str = "以当前颜色向透明过渡";
pub(crate) const EXPOSURE_FUSION: &str = "曝光融合";
pub(crate) const BRACKET_HINT: &str = "合并已对齐的可见包围曝光图层";
pub(crate) const REDUCE_STARS: &str = "缩星";
pub(crate) const REDUCTION: &str = "缩星强度";
pub(crate) const STAR_THRESHOLD: &str = "星点高通阈值";
pub(crate) const OPEN_CURVES: &str = "曲线";
pub(super) const CHANNEL_PANEL: &str = "图层选区";
pub(super) const CHANNEL_BACK: &str = "返回图层";
pub(super) const CHANNEL_ALPHA: &str = "载入透明度";
pub(super) const CHANNEL_MASK: &str = "载入蒙版";
pub(super) const CHANNEL_ALPHA_DONE: &str = "透明度选区";
pub(super) const CHANNEL_MASK_DONE: &str = "蒙版选区";
pub(super) const CHANNEL_MISSING: &str = "当前图层没有蒙版";
pub(super) const CHANNEL_ALPHA_HINT: &str = "透明度取自原像素，不受图层不透明度、剪贴或蒙版影响。";
pub(super) const CHANNEL_MASK_HINT: &str = "蒙版按白色区域选取。停用的蒙版也能载入，不会被启用。";
pub(crate) const MASK_TITLE: &str = "图层蒙版  /  MASK";
pub(crate) const MASK_WHITE: &str = "添加白蒙版";
pub(crate) const MASK_ON: &str = "启用蒙版";
pub(crate) const MASK_OFF: &str = "停用蒙版";
pub(crate) const MASK_APPLY: &str = "写入透明度";
pub(crate) const MASK_GUIDE: &str = "蒙版笔隐藏，恢复笔显现。白色区域可见。";
pub(crate) const MASK_REPLACE: &str = "用选区替换";
pub(crate) const MASK_HIDDEN: &str = "停用中 · 蒙版随图层变换";
pub(crate) const RGB_PANEL: &str = "RGB 对齐";
pub(crate) const RGB_MEASURE: &str = "自动测量";
pub(crate) const RGB_APPLY: &str = "应用对齐";
pub(crate) const RGB_TRY: &str = "预览对齐";
pub(crate) const RGB_CLEAR: &str = "归零";
pub(crate) const RGB_CANCEL: &str = "取消预览";
pub(crate) const RGB_LABELS: [&str; 4] = ["红 X", "红 Y", "蓝 X", "蓝 Y"];
pub(crate) const RGB_STEPS: [&str; 3] = ["0.05 px", "0.25 px", "1 px"];
pub(crate) const RGB_DELTA: [f32; 3] = [0.05, 0.25, 1.0];
pub(crate) const RGB_RED: [&str; 4] = ["红左", "红右", "红上", "红下"];
pub(crate) const RGB_BLUE: [&str; 4] = ["蓝左", "蓝右", "蓝上", "蓝下"];
pub(crate) const RGB_GUIDE: &str = "绿色固定 · 正值向右或向下 · 原图像素";
pub(crate) const RGB_HINT: &str = "测量取当前层全图，应用受选区限制";
pub(crate) const SER_PANEL: &str = "SER 选帧";
pub(crate) const SER_START: &str = "起始帧";
pub(crate) const SER_END: &str = "结束帧";
pub(crate) const SER_HELP: &str = "帧号从 1 开始 · 含结束帧";
pub(crate) const SER_ORDER: &str = "字节序标志 · 仅影响 9–16 位";
pub(crate) const SER_LEGACY: &str = "Siril 兼容";
pub(crate) const SER_STANDARD: &str = "SER 规范";
pub(crate) const SER_OPEN: &str = "打开选段";
pub(crate) const TRIM: &str = "裁去透明边";
pub(crate) const TRIM_NOTE: &str = "按当前层完整覆盖区裁切全部图层";
pub(crate) const TRIM_EMPTY: &str = "当前层没有完全不透明的区域";
pub(crate) const TRIM_FULL: &str = "当前层已完整覆盖画布";
pub(crate) const TRIM_DONE: &str = "已裁去透明边";
pub(crate) const SOLO: &str = "独显当前层";
pub(crate) const SHOW_OTHERS: &str = "仅显其他层";
pub(crate) const SOLO_DONE: &str = "已独显当前层";
pub(crate) const OTHERS_DONE: &str = "已显示其余图层";
pub(crate) const LUMA_PANEL: &str = "亮度选区";
pub(crate) const LUMA_BACK: &str = "返回工具";
pub(crate) const LUMA_TITLE: &str = "亮度范围  /  LUMINOSITY";
pub(crate) const LUMA_SOURCE: &str = "当前层原片 · 相对线性亮度 0–1";
pub(crate) const LUMA_PRESETS: [&str; 3] = ["阴影", "中间调", "高光"];
pub(crate) const LUMA_RANGES: [(f32, f32); 3] = [(0.0, 0.30), (0.30, 0.70), (0.70, 1.0)];
pub(crate) const LUMA_MIN: &str = "亮度下限";
pub(crate) const LUMA_MAX: &str = "亮度上限";
pub(crate) const LUMA_EDGE: &str = "范围外柔边";
pub(crate) const LUMA_CREATE: &str = "建立选区";
pub(crate) const LUMA_INTERSECT: &str = "与选区相交";
pub(crate) const LUMA_HELP: &str = "未选区域会压暗预览，不改变照片。";
pub(crate) const LUMA_TIP: &str = "可到图层面板将选区存成蒙版。";
pub(crate) const LUMA_CREATED: &str = "已建立亮度选区";
pub(crate) const LUMA_LIMITED: &str = "已取亮度交集";
pub(crate) const LUMA_EMPTY: &str = "当前选区为空，请调节范围或取消选区";
pub(crate) const LUMA_MISSING: &str = "请先建立选区再取交集";
pub(crate) const LUMA_ORDER: &str = "亮度下限不能高于上限";
pub(crate) const MASK_SHOW: &str = "显示选区";
pub(crate) const MASK_SHOW_REPLACE: &str = "替换并显示选区";
pub(crate) const MASK_TO_SELECTION: &str = "蒙版转选区";
pub(crate) const MASK_SHOWN: &str = "已用选区显示图层";
pub(crate) const MASK_LOADED: &str = "已载入图层蒙版";
pub(crate) const MASK_SELECTION_HINT: &str = "显示选区会清除选区；选区转蒙版则隐藏选区。";
pub(crate) const STELLAR_PANEL: &str = "星点选区";
pub(crate) const STELLAR_BACK: &str = "返回天文";
pub(crate) const STELLAR_TITLE: &str = "星点与背景  /  STARS";
pub(crate) const STELLAR_BASE: &str = "当前层原片 · 按局部对比和形状筛选";
pub(crate) const STELLAR_PICK: &str = "选中星点";
pub(crate) const STELLAR_SKY: &str = "保护星点";
pub(crate) const STELLAR_KEEP: &str = "与星点相交";
pub(crate) const STELLAR_MINUS: &str = "从选区减星";
pub(crate) const STELLAR_NOISE: &str = "检测阈值 σ";
pub(crate) const STELLAR_RADIUS: &str = "实心半径 px";
pub(crate) const STELLAR_EDGE: &str = "外侧柔边 px";
pub(crate) const STELLAR_HELP: &str = "保护星点会选中背景；暗显区域不参与调色。";
pub(crate) const STELLAR_GUIDE: &str = "调低阈值可纳入更多暗星，也更容易选到噪点。";
pub(crate) const STELLAR_SELECTED: &str = "已选星点";
pub(crate) const STELLAR_PROTECTED: &str = "已选背景";
pub(crate) const STELLAR_INTERSECTED: &str = "已取星点交集";
pub(crate) const STELLAR_EXCLUDED: &str = "已从选区减星";
pub(crate) const STELLAR_TOTAL: &str = "个全层候选";
pub(crate) const WAVE_LUMA: &str = "仅亮度";
pub(crate) const WAVE_RGB: &str = "RGB 分通道";
pub(crate) const WAVE_OKLAB: &str = "OKLab 保色";
pub(crate) const PRO_WORKSPACE_TITLE: &str = "商业工作台与外观  /  WORKSPACES";
pub(crate) const OPEN_VIDEO_STUDIO: &str = "多轨视频工作室";
pub(crate) const OPEN_SCOPES_WS: &str = "专业广播示波器";
pub(crate) const OPEN_AGENT_WS: &str = "AI 智能体控制";
pub(crate) const TOGGLE_THEME_BTN: &str = "切换浅/深色主题";
pub(crate) const PRO_COMBINERS_TITLE: &str = "高级抗噪合成与归一化";
pub(crate) const WAVE_GAINS: &str = "逐层增益";
pub(crate) const WAVE_NOISE: &str = "逐层降噪";
pub(crate) const WAVE_TRIAL: &str = "小波试调";
pub(crate) const WAVE_DISCARD: &str = "取消试调";
pub(crate) const WAVE_MOON: &str = "月面预设";
pub(crate) const WAVE_GUARD: &str = "抑制光晕";
pub(crate) const WAVE_HELP: &str = "只调整亮度 · 1.00 限制到邻域明暗范围";
pub(crate) const WAVE_SIGMA_HELP: &str = "按各层细节估算 σ · 0 表示不降噪";
pub(crate) const WAVE_FINE_HELP: &str = "从细到粗 · 0 不增强，−1 去掉该层细节";
pub(crate) const WAVE_SIGMA: [&str; 6] = [
    "第一层 σ",
    "第二层 σ",
    "第三层 σ",
    "第四层 σ",
    "第五层 σ",
    "第六层 σ",
];
pub(crate) const WAVE_PLANET_GAINS: [f32; 6] = [0.45, 0.65, 0.48, 0.22, 0.10, 0.0];
pub(crate) const WAVE_PLANET_NOISE: [f32; 6] = [0.45, 0.20, 0.08, 0.0, 0.0, 0.0];
pub(crate) const WAVE_LUNAR_GAINS: [f32; 6] = [0.24, 0.48, 0.36, 0.16, 0.05, 0.0];
pub(crate) const WAVE_LUNAR_NOISE: [f32; 6] = [0.30, 0.10, 0.0, 0.0, 0.0, 0.0];
pub(crate) const EDGE_PANEL: &str = "调整选区";
pub(crate) const EDGE_HINT: &str = "调整选区 · 圆形半径 1–32 px";
pub(crate) const EDGE_FIELD: &str = "边缘半径";
pub(crate) const EDGE_PRESETS: [(&str, u32); 4] =
    [("1 px", 1), ("2 px", 2), ("4 px", 4), ("8 px", 8)];
pub(crate) const EDGE_EXPAND: &str = "扩展";
pub(crate) const EDGE_CONTRACT: &str = "收缩";
pub(crate) const EDGE_RIM: &str = "内描边";
pub(crate) const EDGE_EXPANDED: &str = "已扩展选区";
pub(crate) const EDGE_CONTRACTED: &str = "已收缩选区";
pub(crate) const EDGE_OUTLINED: &str = "已选中内边缘";
pub(crate) const EDGE_INVALID: &str = "请输入 1–32 的整数";
pub(crate) const EDGE_MISSING: &str = "请先建立选区";
pub(crate) const EDGE_EMPTY: &str = "结果为空，已保留原选区";
pub(crate) const EDGE_HELP: &str = "内描边只选中边缘，不绘制颜色。";
pub(crate) const EDGE_TIP: &str = "扩展星点后反选，可保护星点周围的光晕。";
pub(crate) const STAMP_PANEL: &str = "仿制图章";
pub(crate) const STAMP_PICK: &str = "点按图像取样，再点按或拖动修补";
pub(crate) const STAMP_RESET: &str = "重新取样";
pub(crate) const STAMP_POINT: &str = "取样点";
pub(crate) const STAMP_READY: &str = "已取样 · 点按或拖动仿制";
pub(crate) const STAMP_DONE: &str = "已仿制 · 可继续涂抹或重新取样";
pub(crate) const STAMP_LIMIT: &str = "笔迹过长，已取消。请分段绘制";
pub(crate) const STAMP_HARDNESS: &str = "硬度";
pub(crate) const STAMP_HELP: &str = "仅作用于当前层。每笔从同一取样点开始。";
pub(crate) const RANGE_PANEL: &str = "色彩范围";
pub(super) const RANGE_PICK: &str = "请先点画布取色";
pub(super) const RANGE_VISIBLE: &str = "请改选可见像素";
pub(super) const RANGE_POINT: &str = "取色点";
pub(super) const RANGE_GLOBAL: &str = "全图同色";
pub(super) const RANGE_WAND: &str = "魔棒相连";
pub(super) const RANGE_ALL_DONE: &str = "同色选区";
pub(super) const RANGE_LOCAL_DONE: &str = "魔棒选区";
pub(super) const RANGE_TOLERANCE: &str = "容差";
pub(super) const RANGE_EDGE: &str = "柔边";
pub(super) const RANGE_EXACT: &str = "精确同色";
pub(super) const RANGE_DEFAULT: &str = "恢复默认";
pub(super) const RANGE_HELP: &str = "轻点画布取色，再选范围。魔棒只沿上下左右连接。";
pub(super) const RANGE_HINT: &str = "按合成图线性 RGB 比较，不受屏显拉伸影响。";
pub(super) const RANGE_WIDTHS: [f32; 2] = [0.06, 0.04];
pub(crate) const RAMP_PANEL: &str = "渐变选区";
pub(crate) const RAMP_SHAPES: [(&str, GradientShape); 2] = [
    ("线性", GradientShape::Linear),
    ("径向", GradientShape::Radial),
];
pub(crate) const SELECTION_OPS: [(&str, SelectionOp); 4] = [
    ("替换", SelectionOp::Replace),
    ("添加", SelectionOp::Add),
    ("相交", SelectionOp::Intersect),
    ("减去", SelectionOp::Subtract),
];
pub(crate) const RAMP_TOP: &str = "上方";
pub(crate) const RAMP_BOTTOM: &str = "下方";
pub(crate) const RAMP_CENTER: &str = "中心";
pub(crate) const RAMP_INVALID: &str = "请在画布上拖动，起点和终点不能重合";
pub(crate) const RAMP_HELP: &str = "在画布上拖动：从全选渐变到不选。";
pub(crate) const RAMP_PRESETS: &str = "上方、下方、中心会立即应用预设。";
pub(crate) const RAMP_NEW: &str = "已建立";
pub(crate) const RAMP_ADDED: &str = "已添加";
pub(crate) const RAMP_INTERSECTED: &str = "已相交";
pub(crate) const RAMP_SUBTRACTED: &str = "已减去";
pub(crate) const RAMP_LINEAR_DONE: &str = "线性选区";
pub(crate) const RAMP_RADIAL_DONE: &str = "径向选区";
pub(crate) const FILE_TAB: usize = 5;
pub(crate) const DATA_PAGE: usize = 1;
pub(crate) const DATA_PANEL: &str = "数据面板";
