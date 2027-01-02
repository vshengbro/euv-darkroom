use super::*;

/// Parsed Adobe/DaVinci `.cube` (1D/3D), Autodesk `.3dl`, or HaldCLUT lookup table with optional HDR 1D shaper.
#[derive(Clone, Debug, Deserialize, Getter, PartialEq, Serialize)]
pub struct CubeLut {
    /// Optional human title parsed from the LUT header.
    pub(crate) title: String,
    /// Edge dimension `N` of the `N x N x N` 3D lattice, or table length `N` for 1D LUTs.
    #[get(type(copy))]
    pub(crate) size: usize,
    /// Whether this lookup table stores a 1D per-channel curve (`true`) or 3D lattice (`false`).
    #[serde(default)]
    #[get(type(copy))]
    pub(crate) is_1d: bool,
    /// Lower input domain bound `[R, G, B]`.
    #[get(type(copy))]
    pub(crate) domain_min: [f32; 3],
    /// Upper input domain bound `[R, G, B]`.
    #[get(type(copy))]
    pub(crate) domain_max: [f32; 3],
    /// Lookup entries (`N` for 1D; `N^3` ordered red fastest, green, blue slowest for 3D).
    pub(crate) table: Vec<[f32; 3]>,
    /// Optional 1D input shaper curve mapping normalized `[domain_min, domain_max]` into `[0, 1]^3`.
    #[serde(default)]
    pub(crate) shaper_1d: Vec<[f32; 3]>,
}
