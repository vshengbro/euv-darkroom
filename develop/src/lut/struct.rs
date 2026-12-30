use super::*;

/// Parsed Adobe/DaVinci `.cube` 3D lookup table with tetrahedral interpolation.
#[derive(Clone, Debug, Deserialize, Getter, PartialEq, Serialize)]
pub struct CubeLut {
    /// Optional human title parsed from the `TITLE` header.
    pub(crate) title: String,
    /// Edge dimension `N` of the `N x N x N` 3D lattice.
    #[get(type(copy))]
    pub(crate) size: usize,
    /// Lower input domain bound `[R, G, B]`.
    #[get(type(copy))]
    pub(crate) domain_min: [f32; 3],
    /// Upper input domain bound `[R, G, B]`.
    #[get(type(copy))]
    pub(crate) domain_max: [f32; 3],
    /// Lattice RGB entries ordered with red fastest, then green, then blue.
    pub(crate) table: Vec<[f32; 3]>,
}
