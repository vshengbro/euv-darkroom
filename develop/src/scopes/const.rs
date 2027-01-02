/// Minimum waveform/parade scope trace width.
pub(crate) const MIN_SCOPE_WIDTH: usize = 32;
/// Maximum waveform/parade scope trace width.
pub(crate) const MAX_SCOPE_WIDTH: usize = 512;
/// Minimum waveform/parade scope trace height.
pub(crate) const MIN_SCOPE_HEIGHT: usize = 16;
/// Maximum waveform/parade scope trace height.
pub(crate) const MAX_SCOPE_HEIGHT: usize = 256;
/// Minimum square vectorscope grid size.
pub(crate) const MIN_VECTOR_SIZE: usize = 32;
/// Maximum square vectorscope grid size.
pub(crate) const MAX_VECTOR_SIZE: usize = 256;
/// Seven standard luminance percentiles: P01, P05, P25, P50, P75, P95, P99.
pub(crate) const PERCENTILE_POINTS: [f64; 7] = [0.01, 0.05, 0.25, 0.50, 0.75, 0.95, 0.99];
/// Number of entries in the L1-resident linear-to-sRGB lookup table.
pub(crate) const SRGB_LUT_LEN: usize = 4096;
/// Number of entries in the L1-resident quantized chrominance magnitude table.
pub(crate) const CHROMA_LUT_LEN: usize = 4097;
/// Number of entries in the precomputed `ln_1p` density normalization table.
pub(crate) const LOG1P_LUT_LEN: usize = 4096;
/// Upper horizontal chromaticity bound for CIE 1931 xy gamut density plots.
pub(crate) const CIE_XY_MAX_X: f32 = 0.8;
/// Upper vertical chromaticity bound for CIE 1931 xy gamut density plots.
pub(crate) const CIE_XY_MAX_Y: f32 = 0.9;
/// Per-chunk pixel batch size fed into `ColorMath::cie_1931_xy_slice`.
pub(crate) const CIE_XY_CHUNK_LEN: usize = 16_384;
/// Peak linear channel ceiling above which RGB triplets are scale-normalized before CIE xy projection.
pub(crate) const CIE_XY_HDR_SCALE_LIMIT: f32 = 1.0e12;
