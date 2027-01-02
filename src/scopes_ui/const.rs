pub(crate) const SCOPES_TITLE: &str = "专业广播级示波器  /  SCOPES";
pub(crate) const SCOPES_REFRESH: &str = "刷新示波器";
pub(crate) const SCOPES_BACK: &str = "返回照片";
pub(crate) const SCOPES_MEASURE_STARS: &str = "星点 FWHM 诊断";
pub(crate) const WAVEFORM_TITLE: &str = "亮度波形  /  LUMA WAVEFORM";
pub(crate) const PARADE_TITLE: &str = "RGB 分量示波  /  RGB PARADE";
pub(crate) const VECTORSCOPE_TITLE: &str = "矢量示波 / VECTOR";
pub(crate) const ZONES_TITLE: &str = "亚当斯十一区曝光  /  ZONE SYSTEM (0–X)";
pub(crate) const TELEMETRY_TITLE: &str = "动态范围与百分位  /  TELEMETRY";
pub(crate) const STAR_DIAG_TITLE: &str = "星场光学诊断  /  STAR FWHM & HFR";
pub(crate) const PROBE_MULTI_TITLE: &str = "全色域探针  /  MULTI-SPACE PROBE";
pub(crate) const SCOPES_EMPTY: &str = "点击「刷新示波器」计算波形、分量与矢量图";
pub(crate) const SCOPES_READY: &str = "示波器已更新";
pub(crate) const STARS_DIAG_READY: &str = "星场光学诊断完成";
pub(crate) const LABEL_DR_EV: &str = "动态范围";
pub(crate) const LABEL_PERCENTILES: &str = "P01 / P50 / P99";
pub(crate) const LABEL_CHROMA_HUE: &str = "平均彩度 / 主色相";
pub(crate) const LABEL_HDR_CLIP: &str = "线性越界 (暗 / 亮)";
pub(crate) const LABEL_DOC_DIM: &str = "画幅 / 图层";
pub(crate) const LABEL_SRGB8: &str = "sRGB 8-bit";
pub(crate) const LABEL_SRGB16: &str = "sRGB 16-bit";
pub(crate) const LABEL_HSL: &str = "HSL";
pub(crate) const LABEL_HSV: &str = "HSV";
pub(crate) const LABEL_LAB: &str = "CIE Lab";
pub(crate) const LABEL_OKLAB: &str = "OKLab";
pub(crate) const LABEL_CMYK: &str = "CMYK";
pub(crate) const LABEL_LUMA_EV: &str = "线性亮度 / EV";
pub(crate) const LABEL_STAR_COUNT: &str = "检出星数";
pub(crate) const LABEL_STAR_FWHM: &str = "中位 FWHM / HFR";
pub(crate) const LABEL_STAR_ECC: &str = "偏心率 / 天空噪声";
pub(crate) const SCOPE_W: usize = 256;
pub(crate) const SCOPE_H: usize = 128;
pub(crate) const SCOPE_VEC: usize = 128;
pub(crate) const SCOPE_ZONES_W: usize = 256;
pub(crate) const SCOPE_ZONES_H: usize = 64;
pub(crate) const DOCK_HIST_LABEL: &str = "RGB 直方图";
pub(crate) const DOCK_WAVE_LABEL: &str = "亮度波形";
pub(crate) const DOCK_PARADE_LABEL: &str = "RGB 分量";
pub(crate) const DOCK_VEC_LABEL: &str = "矢量图";
pub(crate) const SCOPE_CIE_SIZE: usize = 160;
pub(crate) const CIE_TITLE: &str = "CIE 1931 / GAMUT";
pub(crate) const DIAG_OFF_BTN: &str = "关";
pub(crate) const DIAG_FALSE_COLOR_BTN: &str = "伪色";
pub(crate) const DIAG_ZEBRA_BTN: &str = "斑马";
pub(crate) const DIAG_PEAKING_BTN: &str = "峰值";
pub(crate) const DIAG_GAMUT_BTN: &str = "溢色";
pub(crate) const DIAG_READY_MSG: &str = "诊断视图已更新";
pub(crate) const CIE_LOCUS_XY: [(f32, f32); 25] = [
    (0.1741, 0.0050),
    (0.1733, 0.0048),
    (0.1714, 0.0051),
    (0.1669, 0.0073),
    (0.1566, 0.0177),
    (0.1440, 0.0297),
    (0.1241, 0.0578),
    (0.0913, 0.1327),
    (0.0454, 0.2950),
    (0.0082, 0.5384),
    (0.0139, 0.7502),
    (0.0743, 0.8338),
    (0.1547, 0.8059),
    (0.2296, 0.7543),
    (0.3016, 0.6923),
    (0.3731, 0.6245),
    (0.4441, 0.5547),
    (0.5125, 0.4866),
    (0.5752, 0.4242),
    (0.6270, 0.3725),
    (0.6658, 0.3340),
    (0.6915, 0.3083),
    (0.7079, 0.2920),
    (0.7219, 0.2781),
    (0.7347, 0.2653),
];
