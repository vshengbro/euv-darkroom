/// Error reported when an image has zero width or height.
pub(crate) const ERROR_EMPTY_IMAGE: &str = "image dimensions must be positive";
/// Error reported when any RGBA channel contains NaN or infinity.
pub(crate) const ERROR_NON_FINITE_PIXEL: &str = "image pixels must be finite";
/// Error reported when an alpha sample falls outside `[0, 1]`.
pub(crate) const ERROR_ALPHA_RANGE: &str = "image alpha must lie in [0, 1]";
/// SplitMix64 golden-ratio increment.
pub(crate) const SPLITMIX_GAMMA: u64 = 0x9e37_79b9_7f4a_7c15;
/// SplitMix64 multiplier 1.
pub(crate) const SPLITMIX_M1: u64 = 0xbf58_476d_1ce4_e5b9;
/// SplitMix64 multiplier 2.
pub(crate) const SPLITMIX_M2: u64 = 0x94d0_49bb_1331_11eb;
/// Minimum pixel count before parallelizing image validation.
pub(crate) const VALIDATE_PAR_THRESHOLD: usize = 16_384;
/// Pixels validated per Rayon chunk.
pub(crate) const VALIDATE_PAR_CHUNK: usize = 16_384;
/// Error reported when a scalar plane buffer length does not match `width * height`.
pub(crate) const ERROR_PLANE_MISMATCH: &str = "plane length must equal width * height";
/// Minimum pixel count before parallelizing spatial plane primitives.
pub(crate) const MATH_PAR_THRESHOLD: usize = 16_384;
/// Square L1 cache tile edge for tiled plane transposes.
pub(crate) const TRANSPOSE_TILE: usize = 32;
/// Blur radius threshold below which exact separable Gaussian convolution replaces 3-pass box blur.
pub(crate) const BOX_BLUR_SMALL_RADIUS: f32 = 2.0;
/// Row height of each Rayon strip in fused separable plane convolution.
pub(crate) const CONV_STRIP_ROWS: usize = 32;
/// Column tile width keeping vertical accumulation L1-resident.
pub(crate) const CONV_TILE_W: usize = 64;
/// Maximum vertical kernel length using strip-fused intermediate buffers before 2-pass fallback.
pub(crate) const CONV_MAX_STRIP_KERNEL: usize = 129;
/// Error reported when inverse 2D FFT dimensions are not powers of two or mismatch spectrum length.
pub(crate) const ERROR_FFT_DIMS: &str =
    "FFT dimensions must be powers of two matching spectrum length";
/// Error reported when requested inverse FFT crop exceeds spectrum dimensions.
pub(crate) const ERROR_FFT_CROP: &str = "output dimensions must not exceed FFT spectrum dimensions";
/// Finite magnitude clamp preventing butterfly overflow on extreme `f32::MAX` FFT inputs.
pub(crate) const FFT_CLAMP_LIMIT: f32 = 1.0e18;
/// Finite magnitude clamp preventing squared overflow during `f64` box mean-variance accumulation.
pub(crate) const MEAN_VAR_CLAMP_LIMIT: f32 = 1.0e15;
/// Square L1 cache tile edge for tiled `f64` and complex `[f32; 2]` transposes.
pub(crate) const TRANSPOSE_TILE_WIDE: usize = 16;
/// Error reported when a 2D kernel buffer length does not match `k_w * k_h`.
pub(crate) const ERROR_KERNEL_MISMATCH: &str = "kernel length must equal k_w * k_h";
/// Error reported when histogram bin count is zero.
pub(crate) const ERROR_HISTOGRAM_BINS: &str = "histogram bin count must be positive";
/// Error reported when histogram `[min_val, max_val]` bounds are non-finite or non-increasing.
pub(crate) const ERROR_HISTOGRAM_RANGE: &str =
    "histogram range bounds must be finite with max_val > min_val";
/// Pad border cells on each side of the 3D bilateral grid.
pub(crate) const BILATERAL_GRID_PAD: usize = 2;
/// Maximum range slices in the 3D bilateral grid before widening the range bin step.
pub(crate) const BILATERAL_MAX_RANGE_BINS: usize = 64;
/// Maximum total cells in the 3D bilateral grid preventing OOM on extreme HDR or small sigmas.
pub(crate) const BILATERAL_MAX_GRID_CELLS: usize = 4_194_304;
/// Elements per Rayon chunk during thread-local histogram and radix quantile reduction.
pub(crate) const HIST_PAR_CHUNK: usize = 131_072;
/// Maximum bin count using per-thread histogram clones before sequential accumulation.
pub(crate) const HIST_MAX_PAR_BINS: usize = 65_536;
/// Plane size below which `quantile_plane_fast` uses exact sorting directly.
pub(crate) const QUANTILE_EXACT_THRESHOLD: usize = 32_768;
/// Number of 11-bit buckets in Pass 1 of the L1-resident IEEE-754 radix quantile histogram.
pub(crate) const QUANTILE_RADIX_BINS: usize = 2_048;
/// Number of 8-bit buckets per slot in Pass 2 of the L1-resident radix quantile histogram.
pub(crate) const QUANTILE_SUB_BINS: usize = 256;
/// Maximum unique top-level radix buckets refined in a single Pass 2 scan.
pub(crate) const QUANTILE_MAX_BATCH_SLOTS: usize = 16;
/// Error reported when a Laplacian pyramid level has invalid or mismatched dimensions.
pub(crate) const ERROR_PYRAMID_INVALID: &str =
    "pyramid levels must have positive dimensions matching 2x decimation";
/// Error reported when two images passed to a binary operation have mismatched or empty dimensions.
pub(crate) const ERROR_IMAGE_DIM_MISMATCH: &str =
    "images must be non-empty and have matching dimensions";
/// Error reported when an optical flow field does not match the target image dimensions.
pub(crate) const ERROR_FLOW_MISMATCH: &str =
    "flow field dimensions and buffers must match image dimensions";
/// Output row strip height keeping fused 5-tap Burt-Adelson pyramid passes L2-resident.
pub(crate) const PYR_STRIP_ROWS: usize = 32;
/// Half-width of the sliding 9x9 window used by `ssim_rgba`.
pub(crate) const SSIM_RADIUS: usize = 4;
/// Output row strip height keeping fused 5-moment SSIM accumulators L2-resident with balanced P/E scheduling.
pub(crate) const SSIM_STRIP_ROWS: usize = 48;
/// Wang et al. SSIM luminance stability constant `C1 = (0.01)^2`.
pub(crate) const SSIM_C1: f64 = 1.0e-4;
/// Wang et al. SSIM contrast stability constant `C2 = (0.03)^2`.
pub(crate) const SSIM_C2: f64 = 9.0e-4;
/// Luminance threshold triggering exact 9-row column recomputation on vertical ring exit to prevent HDR cancellation.
pub(crate) const SSIM_HDR_RECOMPUTE_LUMA: f64 = 1.0e3;
/// Squared-moment threshold triggering exact 9-column window recomputation on horizontal slider exit.
pub(crate) const SSIM_HDR_RECOMPUTE_SQ: f64 = 1.0e6;
/// Finite PSNR cap in dB returned for identical images (`MSE <= 1e-100`).
pub(crate) const PSNR_IDENTICAL_DB: f32 = 999.0;
/// Pixels per Rayon chunk for 4K planar/RGBA swizzles and premul/unpremul passes.
pub(crate) const SWIZZLE_PAR_CHUNK: usize = 65_536;
/// Error reported when a 3x3 projective homography matrix is singular or non-finite.
pub(crate) const ERROR_SINGULAR_HOMOGRAPHY: &str =
    "perspective homography matrix must be finite and invertible";
/// Error reported when lens distortion parameters are non-finite.
pub(crate) const ERROR_INVALID_LENS_PARAMS: &str = "lens distortion coefficients must be finite";
/// Error reported when a warp output dimension is zero.
pub(crate) const ERROR_ZERO_OUTPUT_DIM: &str = "output image dimensions must be positive";
/// Strip height for L2-resident parallel sorting-network 3x3 and 5x5 median filters.
pub(crate) const MEDIAN_STRIP_ROWS: usize = 32;
/// Maximum number of CLAHE tiles per axis.
pub(crate) const CLAHE_MAX_TILES: usize = 64;
/// Number of histogram bins used by tiled CLAHE.
pub(crate) const CLAHE_BINS: usize = 256;
/// Row strip height for parallel perspective and lens-distortion RGBA warps.
pub(crate) const WARP_STRIP_ROWS: usize = 16;
/// Horizontal tile width for L1-cache-blocked perspective and lens-distortion warps.
pub(crate) const WARP_TILE_COLS: usize = 64;
/// Maximum preconditioned conjugate-gradient iterations run by the multi-grid Poisson solver.
pub(crate) const POISSON_MAX_VCYCLES: usize = 48;
/// Pre/post Red-Black Gauss-Seidel smoothing sweeps per W-cycle level.
pub(crate) const POISSON_SMOOTH_ITERS: usize = 1;
/// Coarsest-grid symmetric Red-Black Gauss-Seidel sweeps (`half` forward + `half` reverse).
pub(crate) const POISSON_COARSE_ITERS: usize = 16;
/// Brandt-Braess coarse-grid over-relaxation factor (`< 2.0`, preserving strict SPD) for 2x2 Galerkin aggregation.
pub(crate) const POISSON_GALERKIN_SCALE: f64 = 1.6;
