/// Minimum supported 3D or 1D LUT lattice size.
pub(crate) const MIN_LUT_SIZE: usize = 2;
/// Maximum supported 3D LUT cube grid edge size (up to 65x65x65 cinema LUTs).
pub(crate) const MAX_LUT_SIZE: usize = 65;
/// Maximum supported 1D LUT table length.
pub(crate) const MAX_LUT_1D_SIZE: usize = 65_536;
/// Minimum HaldCLUT level (`L = 2` -> `8x8` image, `4x4x4` cube).
pub(crate) const MIN_HALD_LEVEL: usize = 2;
/// Maximum HaldCLUT level (`L = 8` -> `512x512` image, `64x64x64` cube).
pub(crate) const MAX_HALD_LEVEL: usize = 8;
/// Keyword introducing the 3D LUT grid size in Adobe `.cube` files.
pub(crate) const CUBE_KEY_SIZE: &str = "LUT_3D_SIZE";
/// Keyword introducing the 1D LUT length in Adobe `.cube` files.
pub(crate) const CUBE_KEY_1D_SIZE: &str = "LUT_1D_SIZE";
/// Keyword introducing the input domain minimum in `.cube` files.
pub(crate) const CUBE_KEY_MIN: &str = "DOMAIN_MIN";
/// Keyword introducing the input domain maximum in `.cube` files.
pub(crate) const CUBE_KEY_MAX: &str = "DOMAIN_MAX";
/// Keyword introducing the human title in `.cube` files.
pub(crate) const CUBE_KEY_TITLE: &str = "TITLE";
/// Keyword introducing optional mesh bit-depth header in Autodesk `.3dl` files.
pub(crate) const DL3_KEY_MESH: &str = "mesh";
/// Number of segments in the L1-resident linear/sRGB LUT tables.
pub(crate) const SRGB_LUT_SEGMENTS: usize = 4096;
/// Error reported when a `.cube` file has invalid syntax or mismatched entry count.
pub(crate) const ERROR_INVALID_CUBE: &str = "invalid .cube LUT file";
/// Error reported when a `.3dl` file has invalid syntax or mismatched entry count.
pub(crate) const ERROR_INVALID_3DL: &str = "invalid .3dl LUT file";
/// Error reported when a HaldCLUT image has invalid dimensions or non-finite pixels.
pub(crate) const ERROR_INVALID_HALD: &str = "invalid HaldCLUT image dimensions or level";
/// Error reported when a 1D shaper table has invalid length or non-finite entries.
pub(crate) const ERROR_INVALID_SHAPER: &str = "invalid 1D LUT shaper table";
/// Minimum pixel count required to amortize pre-linearizing and 16-byte-aligning a 3D LUT table.
pub(crate) const FAST_LUT_PACK_MIN_PIXELS: usize = 16_384;
/// Minimum 3D LUT lattice size eligible for pre-linearized aligned table interpolation.
pub(crate) const FAST_LUT_PRELIN_MIN_SIZE: usize = 33;
/// Compile-time specialized 33^3 3D LUT edge dimension.
pub(crate) const FAST_LUT_N33: usize = 33;
/// Compile-time specialized 33^2 plane stride.
pub(crate) const FAST_LUT_N33_SQ: usize = FAST_LUT_N33 * FAST_LUT_N33;
/// Total entry count of a 33^3 3D LUT (`35,937`).
pub(crate) const FAST_LUT_N33_LEN: usize = FAST_LUT_N33 * FAST_LUT_N33_SQ;
/// Highest valid lattice index for a 33^3 LUT (`32`).
pub(crate) const FAST_LUT_N33_LAST: usize = FAST_LUT_N33 - 1;
/// Highest valid lattice index for a 33^3 LUT as `f32` (`32.0`).
pub(crate) const FAST_LUT_N33_LAST_F: f32 = FAST_LUT_N33_LAST as f32;
