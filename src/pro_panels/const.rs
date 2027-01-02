use super::*;

pub(crate) const PRO_GRADE_BTN: &str = "专业降噪/调色";
pub(crate) const PRO_TOOLS_BTN: &str = "变形/通道/渐变";
pub(crate) const PRO_ASTRO_BTN: &str = "进阶深空/Drizzle";
pub(crate) const PRO_BACK: &str = "返回主面板";
pub(crate) const PRO_DENOISE_TITLE: &str = "商业多算法降噪  /  DENOISE";
pub(crate) const PRO_DENOISE_MODES: [&str; 4] = ["NLM 均值", "小波贝叶斯", "导向滤波", "双边滤波"];
pub(crate) const PRO_DENOISE_LUMA: &str = "亮度降噪强度";
pub(crate) const PRO_DENOISE_CHROMA: &str = "彩度降噪强度";
pub(crate) const PRO_DENOISE_DETAIL: &str = "细节保留";
pub(crate) const PRO_DENOISE_APPLY: &str = "应用专业降噪";
pub(crate) const PRO_SHARP_TITLE: &str = "专业锐化与电影色调  /  SHARP & GRADE";
pub(crate) const PRO_USM_BTN: &str = "USM 锐化";
pub(crate) const PRO_HP_BTN: &str = "高反差锐化";
pub(crate) const PRO_TONE_ACES: &str = "ACES 电影";
pub(crate) const PRO_TONE_AGX: &str = "AgX 柔光";
pub(crate) const PRO_TONE_FILMIC: &str = "Filmic 胶片";
pub(crate) const PRO_TONE_REINHARD: &str = "Reinhard";
pub(crate) const PRO_SPLIT_TONE_BTN: &str = "三向电影分色";
pub(crate) const PRO_GRAIN_BTN: &str = "添加胶片颗粒";
pub(crate) const PRO_OPTICS_TITLE: &str = "镜头校正与计算摄影  /  OPTICS";
pub(crate) const PRO_DISTORTION: &str = "畸变 k1";
pub(crate) const PRO_VIGNETTE_FIX: &str = "暗角补偿";
pub(crate) const PRO_STRAIGHTEN: &str = "水平校正°";
pub(crate) const PRO_LENS_APPLY: &str = "应用镜头校正";
pub(crate) const PRO_ABE_BTN: &str = "二阶多项式去背景";
pub(crate) const PRO_FOCUS_STACK: &str = "景深合成";
pub(crate) const PRO_HDR_MERGE: &str = "HDR 多曝光合成";
pub(crate) const PRO_CHAN_TITLE: &str = "选区通道与修边  /  CHANNELS";
pub(crate) const PRO_CHAN_HINT: &str = "通道名称";
pub(crate) const PRO_CHAN_SAVE: &str = "保存通道";
pub(crate) const PRO_CHAN_LOAD: &str = "载入通道";
pub(crate) const PRO_CHAN_DEL: &str = "删除通道";
pub(crate) const PRO_SEL_SMOOTH: &str = "平滑选区";
pub(crate) const PRO_SEL_BORDER: &str = "边界选区";
pub(crate) const PRO_SEL_EDGE: &str = "智能边缘";
pub(crate) const PRO_LIQUIFY_TITLE: &str = "液化工具模式  /  LIQUIFY";
pub(crate) const PRO_LIQUIFY_MODES: [&str; 5] = ["推挤", "膨胀", "褶皱", "顺旋", "逆旋"];
pub(crate) const PRO_GRAD_TITLE: &str = "多色标渐变填充  /  GRADIENT FILL";
pub(crate) const PRO_GRAD_LINEAR: &str = "线性多色";
pub(crate) const PRO_GRAD_RADIAL: &str = "径向多色";
pub(crate) const PRO_GRAD_ANGLE: &str = "角度渐变";
pub(crate) const PRO_GRAD_DIAMOND: &str = "菱形渐变";
pub(crate) const PRO_XFORM_TITLE: &str = "自由变换与画布尺寸  /  TRANSFORM";
pub(crate) const PRO_SCALE: &str = "缩放比例";
pub(crate) const PRO_ROT_DEG: &str = "旋转角度°";
pub(crate) const PRO_FREE_XFORM: &str = "应用自由变换";
pub(crate) const PRO_CANVAS_EXPAND: &str = "画布四周扩边 10%";
pub(crate) const PRO_RESIZE_LANCZOS: &str = "Lanczos3 缩放";
pub(crate) const PRO_ASTRO_TITLE: &str = "深空超采样与反卷积  /  PRO ASTRO";
pub(crate) const PRO_DRIZZLE_2X: &str = "2× Drizzle 超采样";
pub(crate) const PRO_DRIZZLE_3X: &str = "3× Drizzle 超采样";
pub(crate) const PRO_RL_SIGMA: &str = "PSF 半径 σ";
pub(crate) const PRO_RL_ITERS: &str = "迭代次数";
pub(crate) const PRO_RL_APPLY: &str = "RL 反卷积锐化";
pub(crate) const PRO_STAR_DIAG: &str = "测量星点 FWHM/HFR";
pub(crate) const PRO_COMET_DX: &str = "彗星每帧 dX";
pub(crate) const PRO_COMET_DY: &str = "彗星每帧 dY";
pub(crate) const PRO_COMET_STACK: &str = "彗星双通道堆栈";
pub(crate) const PRO_MASTER_BIAS: &str = "构建主偏置";
pub(crate) const PRO_MASTER_DARK: &str = "构建主暗场";
pub(crate) const PRO_MASTER_FLAT: &str = "构建主平场";
pub(crate) const PRO_DEFAULT_CHAN: &str = "Alpha 1";
pub(crate) const PRO_STACK_LABEL: &str = "ProStack";
pub(crate) const PRO_MORE_BLENDS_BTN: &str = "全部 27 混合模式";
pub(crate) const PRO_ADJ_TITLE: &str = "非破坏调整图层与样式  /  FX";
pub(crate) const PRO_ADJ_EXP: &str = "+曝光层";
pub(crate) const PRO_ADJ_HSL: &str = "+HSL层";
pub(crate) const PRO_ADJ_BW: &str = "+黑白层";
pub(crate) const PRO_ADJ_VIB: &str = "+鲜艳度";
pub(crate) const PRO_ADJ_INV: &str = "+反相层";
pub(crate) const PRO_ADJ_POST: &str = "+色调分离";
pub(crate) const PRO_ADJ_LEVELS: &str = "+色阶层";
pub(crate) const PRO_ADJ_BAL: &str = "+色彩平衡";
pub(crate) const PRO_ADJ_BC: &str = "+亮度对比";
pub(crate) const PRO_ADJ_GMAP: &str = "+渐变映射";
pub(crate) const PRO_ADJ_THRESH: &str = "+阈值层";
pub(crate) const PRO_FREQ_SEP_BTN: &str = "高低频分离 (4px)";
pub(crate) const PRO_FILL_OP_LABEL: &str = "填充不透明度";
pub(crate) const PRO_FILL_OP_APPLY: &str = "应用填充";
pub(crate) const PRO_BLEND_IF_DARK: &str = "颜色带:透暗";
pub(crate) const PRO_BLEND_IF_LIGHT: &str = "颜色带:透亮";
pub(crate) const PRO_BLEND_IF_CLEAR: &str = "清除颜色带";
pub(crate) const PRO_STYLE_SHADOW: &str = "投影样式";
pub(crate) const PRO_STYLE_GLOW: &str = "外发光";
pub(crate) const PRO_STYLE_STROKE: &str = "描边样式";
pub(crate) const PRO_STYLE_CLEAR: &str = "清除样式";
pub(crate) const PRO_LOCK_ALPHA: &str = "锁透明";
pub(crate) const PRO_LOCK_PIXELS: &str = "锁像素";
pub(crate) const PRO_EXT_BLENDS: [(&str, Blend); 15] = [
    ("溶解", Blend::Dissolve),
    ("线性加深", Blend::LinearBurn),
    ("深色", Blend::DarkerColor),
    ("线性减淡", Blend::LinearDodge),
    ("浅色", Blend::LighterColor),
    ("亮光", Blend::VividLight),
    ("线性光", Blend::LinearLight),
    ("点光", Blend::PinLight),
    ("实色混合", Blend::HardMix),
    ("减去", Blend::Subtract),
    ("划分", Blend::Divide),
    ("色相", Blend::Hue),
    ("饱和度", Blend::Saturation),
    ("颜色", Blend::Color),
    ("明度", Blend::Luminosity),
];
pub(crate) const PRO_SKY_NORMS: [&str; 3] = ["归一化:关", "加法归一化", "乘法归一化"];
pub(crate) const PRO_RESAMPLERS: [&str; 3] = ["Bilinear", "Bicubic", "Lanczos3"];
pub(crate) const PRO_EXTRA_COMBINERS: [(&str, Combine); 4] = [
    ("Winsorized", Combine::Winsorized),
    ("Kappa-Sigma", Combine::KappaSigma),
    ("线性拟合", Combine::LinearFit),
    ("加权均值", Combine::WeightedMean),
];
pub(crate) const PRO_GROUP_TITLE: (&str, &str) = (
    "图层组与矢量/智能对象  /  PRO LAYERS",
    "GROUPS, VECTOR & SMART",
);
pub(crate) const PRO_DEFAULT_GROUP: &str = "Group 1";
pub(crate) const PRO_DEFAULT_SHAPE: &str = "Vector Shape";
pub(crate) const PRO_DEFAULT_TEXT_LAYER: &str = "Text Layer";
pub(crate) const PRO_DEFAULT_TEXT_COPY: &str = "DARKROOM";
pub(crate) const PRO_STARLESS_NAME: &str = "Starless";
pub(crate) const PRO_STARS_NAME: &str = "Stars";
pub(crate) const PRO_RECOMPOSED_NAME: &str = "Recomposed";
pub(crate) const PRO_AI_TOOLS_TITLE: (&str, &str) = (
    "智能选区与变形  /  AI SELECT & WARP",
    "AI SELECT & PUPPET WARP",
);
pub(crate) const PRO_WARP_SHIFT: (&str, &str) = ("变形位移 px", "Warp Shift px");
pub(crate) const PRO_PRESENCE_TITLE: (&str, &str) = (
    "质感、清晰度与去雾  /  PRESENCE",
    "TEXTURE, CLARITY & DEHAZE",
);
pub(crate) const PRO_TEXTURE_LBL: (&str, &str) = ("质感 Texture", "Texture");
pub(crate) const PRO_CLARITY_LBL: (&str, &str) = ("清晰度 Clarity", "Clarity");
pub(crate) const PRO_DEHAZE_LBL: (&str, &str) = ("去雾 Dehaze", "Dehaze");
pub(crate) const PRO_LOCAL_TITLE: (&str, &str) =
    ("局部蒙版调整  /  LOCAL ADJUSTMENTS", "LOCAL ADJUSTMENTS");
pub(crate) const PRO_LOCAL_MODES: [&str; 4] = ["径向", "线性", "亮度", "色域"];
pub(crate) const PRO_LOCAL_EXP: (&str, &str) = ("局部曝光 EV", "Local Exposure");
pub(crate) const PRO_LOCAL_SAT: (&str, &str) = ("局部饱和度", "Local Saturation");
pub(crate) const PRO_LOCAL_FEATHER: (&str, &str) = ("蒙版羽化", "Mask Feather");
pub(crate) const PRO_LOCAL_INVERT: (&str, &str) = ("反选蒙版", "Invert Mask");
pub(crate) const PRO_CURVE_TITLE: (&str, &str) =
    ("四段参数色调曲线  /  TONE CURVE", "PARAMETRIC TONE CURVE");
pub(crate) const PRO_CURVE_HI: (&str, &str) = ("高光区", "Highlights");
pub(crate) const PRO_CURVE_LT: (&str, &str) = ("亮调区", "Lights");
pub(crate) const PRO_CURVE_DK: (&str, &str) = ("暗调区", "Darks");
pub(crate) const PRO_CURVE_SH: (&str, &str) = ("阴影区", "Shadows");
pub(crate) const PRO_CALIB_TITLE: (&str, &str) =
    ("相机原色校准  /  CAMERA CALIBRATION", "CAMERA CALIBRATION");
pub(crate) const PRO_CALIB_TINT: (&str, &str) = ("阴影色调", "Shadow Tint");
pub(crate) const PRO_CALIB_RED: (&str, &str) = ("红原色相", "Red Primary Hue");
pub(crate) const PRO_CALIB_GREEN: (&str, &str) = ("绿原色相", "Green Primary Hue");
pub(crate) const PRO_CALIB_BLUE: (&str, &str) = ("蓝原色相", "Blue Primary Hue");
pub(crate) const PRO_ASTRO_M4_TITLE: (&str, &str) = (
    "星点剥离、拉伸与色校  /  ASTRO M4",
    "STARLESS, STRETCH & PCC",
);
pub(crate) const PRO_SCNR_AMT: (&str, &str) = ("SCNR 强度", "SCNR Amount");
pub(crate) const PRO_GHS_D: (&str, &str) = ("GHS 拉伸系数 D", "GHS Stretch D");
pub(crate) const PRO_TILT_TITLE: (&str, &str) =
    ("3×3 传感器倾角与像场弯曲", "3×3 SENSOR TILT & CURVATURE");
pub(crate) const PRO_TILT_READY: (&str, &str) =
    ("3×3 星场倾角分析完成", "3×3 star tilt report ready");
pub(crate) const PRO_NO_GROUP_ERR: &str = "当前文档暂无图层组";
pub(crate) const PRO_SMART_FILTER_HDR: (&str, &str) =
    ("智能滤镜堆栈  /  SMART FILTERS", "SMART FILTERS");
pub(crate) const PRO_SF_GAUSS: &str = "GaussianBlur";
pub(crate) const PRO_SF_USM: &str = "UnsharpMask";
pub(crate) const PRO_SF_HP: &str = "HighPass";
pub(crate) const PRO_SF_MOTION: &str = "MotionBlur";
pub(crate) const PRO_SF_RADIAL: &str = "RadialBlur";
pub(crate) const PRO_SF_NOISE: &str = "AddNoise";
pub(crate) const PRO_SF_MEDIAN: &str = "Median";
pub(crate) const PRO_SF_EMBOSS: &str = "Emboss";
pub(crate) const PRO_SF_DISPLACE: &str = "DisplacementMap";
pub(crate) const PRO_SF_LENS_BLUR: (&str, &str) = ("镜头模糊", "LensBlur");
pub(crate) const PRO_SF_MINIMUM: (&str, &str) = ("最小值", "Minimum");
pub(crate) const PRO_SF_MAXIMUM: (&str, &str) = ("最大值", "Maximum");
pub(crate) const PRO_TILT_CURV_LBL: &str = "Tilt / Curvature";
pub(crate) const PRO_TILT_HFR_LBL: &str = "HFR ΔX / ΔY";
pub(crate) const PRO_FILM_TITLE: (&str, &str) = (
    "胶片模拟与创意光学  /  FILM & CREATIVE",
    "FILM STOCKS & CREATIVE",
);
pub(crate) const PRO_FILM_PORTRA: &str = "Portra 400";
pub(crate) const PRO_FILM_VELVIA: &str = "Velvia 50";
pub(crate) const PRO_FILM_KODA: &str = "Kodachrome 64";
pub(crate) const PRO_FILM_CINESTILL: &str = "CineStill 800T";
pub(crate) const PRO_FILM_TRIX: &str = "Tri-X 400";
pub(crate) const PRO_FILM_HP5: &str = "HP5 Plus";
pub(crate) const PRO_ORTON_BTN: (&str, &str) = ("奥顿柔光", "Orton Glow");
pub(crate) const PRO_TILTSHIFT_BTN: (&str, &str) = ("移轴虚化", "Tilt-Shift");
pub(crate) const PRO_CUBE_BTN: (&str, &str) = ("导出 .cube LUT", "Export .cube");
pub(crate) const PRO_CUBE_TITLE: &str = "Darkroom Look";
pub(crate) const PRO_CUBE_SIZE_PREFIX: &str = "LUT_3D_SIZE";
pub(crate) const PRO_CUBE_SIZE_FALLBACK: &str = "LUT_3D_SIZE 17";
pub(crate) const PRO_CUBE_DONE: (&str, &str) =
    ("3D .cube LUT 烘焙导出完成", "3D .cube LUT baked & ready");
pub(crate) const PRO_LOCAL_MODES_EN: [&str; 4] = ["Radial", "Linear", "Luma", "Color"];
pub(crate) const PRO_DENOISE_MODES_EN: [&str; 4] = ["NLM", "Wavelet", "Guided", "Bilateral"];
pub(crate) const PRO_DENOISE_TITLE_PAIR: (&str, &str) = (PRO_DENOISE_TITLE, "MULTI-METHOD DENOISE");
pub(crate) const PRO_DENOISE_LUMA_PAIR: (&str, &str) = (PRO_DENOISE_LUMA, "Luma Denoise");
pub(crate) const PRO_DENOISE_CHROMA_PAIR: (&str, &str) = (PRO_DENOISE_CHROMA, "Chroma Denoise");
pub(crate) const PRO_DENOISE_DETAIL_PAIR: (&str, &str) = (PRO_DENOISE_DETAIL, "Detail Preserve");
pub(crate) const PRO_DENOISE_APPLY_PAIR: (&str, &str) = (PRO_DENOISE_APPLY, "Apply Denoise");
pub(crate) const PRO_SHARP_TITLE_PAIR: (&str, &str) = (PRO_SHARP_TITLE, "SHARPEN & FILMIC GRADE");
pub(crate) const PRO_USM_PAIR: (&str, &str) = (PRO_USM_BTN, "USM Sharpen");
pub(crate) const PRO_HP_PAIR: (&str, &str) = (PRO_HP_BTN, "High Pass");
pub(crate) const PRO_ACES_PAIR: (&str, &str) = (PRO_TONE_ACES, "ACES");
pub(crate) const PRO_AGX_PAIR: (&str, &str) = (PRO_TONE_AGX, "AgX");
pub(crate) const PRO_FILMIC_PAIR: (&str, &str) = (PRO_TONE_FILMIC, "Filmic");
pub(crate) const PRO_SPLIT_PAIR: (&str, &str) = (PRO_SPLIT_TONE_BTN, "Split Tone");
pub(crate) const PRO_GRAIN_PAIR: (&str, &str) = (PRO_GRAIN_BTN, "Film Grain");
pub(crate) const PRO_OPTICS_TITLE_PAIR: (&str, &str) = (PRO_OPTICS_TITLE, "LENS OPTICS & STACK");
pub(crate) const PRO_DISTORTION_PAIR: (&str, &str) = (PRO_DISTORTION, "Distortion k1");
pub(crate) const PRO_VIGNETTE_PAIR: (&str, &str) = (PRO_VIGNETTE_FIX, "Vignette Fix");
pub(crate) const PRO_STRAIGHTEN_PAIR: (&str, &str) = (PRO_STRAIGHTEN, "Straighten°");
pub(crate) const PRO_LENS_APPLY_PAIR: (&str, &str) = (PRO_LENS_APPLY, "Apply Lens Fix");
pub(crate) const PRO_ABE_PAIR: (&str, &str) = (PRO_ABE_BTN, "Poly Background ABE");
pub(crate) const PRO_FOCUS_PAIR: (&str, &str) = (PRO_FOCUS_STACK, "Focus Stack");
pub(crate) const PRO_HDR_PAIR: (&str, &str) = (PRO_HDR_MERGE, "HDR Merge");
pub(crate) const PRO_COMPS_TITLE: (&str, &str) = (
    "图层复合与智能选区  /  COMPS & SELECT",
    "LAYER COMPS & SMART SELECT",
);
pub(crate) const PRO_COMP_SAVE: (&str, &str) = ("保存复合", "Save Comp");
pub(crate) const PRO_COMP_PREFIX: &str = "Comp ";
pub(crate) const PRO_COMP_APPLY: (&str, &str) = ("应用复合", "Apply Comp");
pub(crate) const PRO_COMP_EMPTY: (&str, &str) = ("暂无已保存图层复合", "Save a Layer Comp first");
pub(crate) const PRO_SEL_COLOR_RANGE: (&str, &str) = ("色彩范围", "Color Range");
pub(crate) const PRO_SEL_LUMA_MASK: (&str, &str) = ("亮度选区", "Luma Mask");
pub(crate) const PRO_SEL_FOCUS_AREA: (&str, &str) = ("焦点区域", "Focus Area");
pub(crate) const PRO_LIQUIFY_QUICK: (&str, &str) = ("液化预设", "Liquify");
pub(crate) const PRO_ASTRO_W4_TITLE: (&str, &str) = (
    "动态去背景与窄带调色  /  DBE & NARROWBAND",
    "DBE, NARROWBAND & STARS",
);
pub(crate) const PRO_AUTO_DBE_BTN: (&str, &str) = ("自动 DBE", "Auto DBE");
pub(crate) const PRO_STAR_REDUCE_BTN: (&str, &str) = ("星点缩星", "Star Reduce");
pub(crate) const PRO_CORE_REPAIR_BTN: (&str, &str) = ("星核修复", "Core Repair");
pub(crate) const PRO_NB_SHO: &str = "SHO";
pub(crate) const PRO_NB_HOO: &str = "HOO";
pub(crate) const PRO_NB_FORAXX: &str = "Foraxx";
pub(crate) const PRO_NB_HARGB: &str = "HaRGB";
pub(crate) const PRO_LIQUIFY_MODES_EN: [&str; 5] =
    ["Push", "Bloat", "Pucker", "TwirlCW", "TwirlCCW"];
pub(crate) const PRO_CHAN_TITLE_PAIR: (&str, &str) = (PRO_CHAN_TITLE, "CHANNELS & EDGE REFINE");
pub(crate) const PRO_CHAN_HINT_PAIR: (&str, &str) = (PRO_CHAN_HINT, "Channel Name");
pub(crate) const PRO_CHAN_SAVE_PAIR: (&str, &str) = (PRO_CHAN_SAVE, "Save Ch");
pub(crate) const PRO_CHAN_LOAD_PAIR: (&str, &str) = (PRO_CHAN_LOAD, "Load Ch");
pub(crate) const PRO_CHAN_DEL_PAIR: (&str, &str) = (PRO_CHAN_DEL, "Del Ch");
pub(crate) const PRO_SEL_SMOOTH_PAIR: (&str, &str) = (PRO_SEL_SMOOTH, "Smooth");
pub(crate) const PRO_SEL_BORDER_PAIR: (&str, &str) = (PRO_SEL_BORDER, "Border");
pub(crate) const PRO_SEL_EDGE_PAIR: (&str, &str) = (PRO_SEL_EDGE, "Refine Edge");
pub(crate) const PRO_LIQUIFY_TITLE_PAIR: (&str, &str) = (PRO_LIQUIFY_TITLE, "LIQUIFY MODE");
pub(crate) const PRO_GRAD_TITLE_PAIR: (&str, &str) = (PRO_GRAD_TITLE, "MULTI-STOP GRADIENT");
pub(crate) const PRO_GRAD_LINEAR_PAIR: (&str, &str) = (PRO_GRAD_LINEAR, "Linear");
pub(crate) const PRO_GRAD_RADIAL_PAIR: (&str, &str) = (PRO_GRAD_RADIAL, "Radial");
pub(crate) const PRO_GRAD_ANGLE_PAIR: (&str, &str) = (PRO_GRAD_ANGLE, "Angle");
pub(crate) const PRO_GRAD_DIAMOND_PAIR: (&str, &str) = (PRO_GRAD_DIAMOND, "Diamond");
pub(crate) const PRO_XFORM_TITLE_PAIR: (&str, &str) = (PRO_XFORM_TITLE, "FREE TRANSFORM & CANVAS");
pub(crate) const PRO_SCALE_PAIR: (&str, &str) = (PRO_SCALE, "Scale");
pub(crate) const PRO_ROT_PAIR: (&str, &str) = (PRO_ROT_DEG, "Rotation°");
pub(crate) const PRO_FREE_XFORM_PAIR: (&str, &str) = (PRO_FREE_XFORM, "Apply Transform");
pub(crate) const PRO_CANVAS_EXPAND_PAIR: (&str, &str) = (PRO_CANVAS_EXPAND, "Expand +10%");
pub(crate) const PRO_RESIZE_LANCZOS_PAIR: (&str, &str) = (PRO_RESIZE_LANCZOS, "Lanczos3 Resize");
