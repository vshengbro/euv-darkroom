/// Key string for Kodak Portra 400 emulation.
pub(crate) const STOCK_PORTRA_400: &str = "portra_400";
/// Key string for Fujichrome Velvia 50 emulation.
pub(crate) const STOCK_VELVIA_50: &str = "velvia_50";
/// Key string for Kodachrome 64 emulation.
pub(crate) const STOCK_KODACHROME_64: &str = "kodachrome_64";
/// Key string for CineStill 800T tungsten cinema film emulation.
pub(crate) const STOCK_CINESTILL_800T: &str = "cinestill_800t";
/// Key string for Kodak Tri-X 400 B&W emulation.
pub(crate) const STOCK_TRIX_400: &str = "trix_400";
/// Key string for Ilford HP5 Plus 400 B&W emulation.
pub(crate) const STOCK_ILFORD_HP5: &str = "ilford_hp5";
/// Calibrated 3x3 color matrix for warm portrait Portra 400 look.
pub(crate) const MAT_PORTRA_400: [[f32; 3]; 3] = [
    [1.04, 0.03, -0.04],
    [-0.01, 1.01, 0.01],
    [-0.02, 0.04, 0.96],
];
/// Calibrated 3x3 color matrix for punchy saturated Velvia 50 slide look.
pub(crate) const MAT_VELVIA_50: [[f32; 3]; 3] = [
    [1.16, -0.10, -0.06],
    [-0.06, 1.18, -0.10],
    [-0.04, -0.08, 1.16],
];
/// Calibrated 3x3 color matrix for classic archival Kodachrome 64 look.
pub(crate) const MAT_KODACHROME_64: [[f32; 3]; 3] = [
    [1.10, 0.02, -0.08],
    [-0.03, 1.03, -0.02],
    [-0.05, 0.01, 1.02],
];
/// Calibrated 3x3 tungsten matrix for CineStill 800T cool-teal shadow / warm highlight look.
pub(crate) const MAT_CINESTILL_800T: [[f32; 3]; 3] = [
    [0.98, 0.02, -0.05],
    [-0.02, 1.04, 0.03],
    [-0.04, 0.06, 1.08],
];
/// Specular highlight halation threshold (linear luminance) for CineStill 800T.
pub(crate) const HALATION_THRESHOLD: f32 = 0.65;
/// Red-orange emulsion halation RGB color emitted around strong CineStill 800T highlights.
pub(crate) const HALATION_COLOR: [f32; 3] = [1.0, 0.24, 0.05];
/// Deterministic grain seed base for analog film stock emulation.
pub(crate) const FILM_GRAIN_SEED: u64 = 0x4649_4c4d_5354_4f4b;
/// Maximum spatial blur radius for Orton glow and tilt-shift depth-of-field filters.
pub(crate) const MAX_OPTICAL_RADIUS: u32 = 64;
/// Minimum aperture blade count for polygonal optical lens blur bokeh.
pub(crate) const MIN_BOKEH_BLADES: u32 = 5;
/// Maximum aperture blade count for polygonal optical lens blur bokeh.
pub(crate) const MAX_BOKEH_BLADES: u32 = 12;
/// Maximum polygonal optical lens blur radius in pixels.
pub(crate) const MAX_BOKEH_RADIUS: u32 = 32;
/// Linear luminance threshold above which specular highlights bloom during lens blur.
pub(crate) const BOKEH_SPECULAR_THRESHOLD: f32 = 0.85;
/// Specular highlight bloom weight gain multiplier per linear unit above threshold.
pub(crate) const BOKEH_SPECULAR_GAIN: f32 = 3.0;
/// Upper cap on specular luminance excess to keep highlight weights strictly bounded.
pub(crate) const BOKEH_SPECULAR_MAX_EXCESS: f32 = 8.0;
/// Edge-preserving guided-filter regularization for high-frequency skin pore separation.
pub(crate) const FREQ_SEP_HF_EPS: f32 = 0.008;
/// Edge-preserving guided-filter regularization for low-frequency skin blotch smoothing.
pub(crate) const FREQ_SEP_LF_EPS: f32 = 0.009;
/// Maximum low-frequency guided-filter radius for portrait frequency separation.
pub(crate) const MAX_FREQ_SEP_RADIUS: u32 = 24;
/// Minimum uniform bokeh radius routed to the `O(N log N)` 2D FFT convolution fast path.
pub(crate) const BOKEH_FFT_MIN_RADIUS: u32 = 20;
/// Minimum spatial-to-FFT work ratio required before dispatching to `ImageMath::fft_convolve_2d`.
pub(crate) const BOKEH_FFT_COST_FACTOR: f64 = 1.50;
/// Maximum linear channel magnitude allowed on the `f32` FFT bokeh path before falling back to `f64` spatial gather.
pub(crate) const BOKEH_FFT_MAX_CHANNEL: f32 = 1.0e12;
/// Minimum OKLCh hue selectivity half-width in degrees for CaptureOne-style skin uniformity.
pub(crate) const SKIN_UNIFORM_MIN_TOL: f32 = 5.0;
/// Maximum OKLCh hue selectivity half-width in degrees for CaptureOne-style skin uniformity.
pub(crate) const SKIN_UNIFORM_MAX_TOL: f32 = 60.0;
/// Default OKLCh hue selectivity half-width in degrees when tolerance is non-finite.
pub(crate) const SKIN_UNIFORM_DEFAULT_TOL: f32 = 25.0;
/// Upper linear RGB ceiling above which extreme HDR pixels bypass skin-tone uniformity.
pub(crate) const SKIN_UNIFORM_HDR_LIMIT: f32 = 1.0e6;
