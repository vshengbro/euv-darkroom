/// Edge dimension `N` of the baked sRGB-domain 3D pipeline lookup lattice.
pub(crate) const BAKED_LUT_N: usize = 33;
/// Precomputed `N * N` plane stride for the baked 3D lookup lattice.
pub(crate) const BAKED_LUT_N2: usize = BAKED_LUT_N * BAKED_LUT_N;
/// Highest valid lattice index (`N - 1`).
pub(crate) const BAKED_LUT_LAST: usize = BAKED_LUT_N - 1;
/// Highest valid lattice index as `f32`.
pub(crate) const BAKED_LUT_LAST_F: f32 = BAKED_LUT_LAST as f32;
/// Minimum pixel count required to amortize baking the 33^3 fused 3D LUT.
pub(crate) const BAKED_LUT_MIN_PIXELS: usize = 65_536;
