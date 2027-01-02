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
