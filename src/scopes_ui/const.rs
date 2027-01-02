pub(crate) const LABEL_PERCENTILES: &str = "P01 / P50 / P99";
pub(crate) const LABEL_SRGB8: &str = "sRGB 8-bit";
pub(crate) const LABEL_SRGB16: &str = "sRGB 16-bit";
pub(crate) const LABEL_HSL: &str = "HSL";
pub(crate) const LABEL_HSV: &str = "HSV";
pub(crate) const LABEL_LAB: &str = "CIE Lab";
pub(crate) const LABEL_OKLAB: &str = "OKLab";
pub(crate) const LABEL_CMYK: &str = "CMYK";
pub(crate) const LABEL_LUMA_EV: &str = "线性亮度 / EV";
pub(crate) const SCOPE_W: usize = 256;
pub(crate) const SCOPE_H: usize = 128;
pub(crate) const SCOPE_VEC: usize = 128;
pub(crate) const SCOPE_ZONES_W: usize = 256;
pub(crate) const SCOPE_ZONES_H: usize = 64;
pub(crate) const SCOPE_CIE_SIZE: usize = 160;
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
