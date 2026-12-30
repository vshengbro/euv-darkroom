/// Minimum supported 3D LUT cube grid edge size.
pub(crate) const MIN_LUT_SIZE: usize = 2;
/// Maximum supported 3D LUT cube grid edge size (up to 65x65x65 cinema LUTs).
pub(crate) const MAX_LUT_SIZE: usize = 65;
/// Keyword introducing the 3D LUT grid size in Adobe `.cube` files.
pub(crate) const CUBE_KEY_SIZE: &str = "LUT_3D_SIZE";
/// Keyword introducing the input domain minimum in `.cube` files.
pub(crate) const CUBE_KEY_MIN: &str = "DOMAIN_MIN";
/// Keyword introducing the input domain maximum in `.cube` files.
pub(crate) const CUBE_KEY_MAX: &str = "DOMAIN_MAX";
/// Keyword introducing the human title in `.cube` files.
pub(crate) const CUBE_KEY_TITLE: &str = "TITLE";
/// Error reported when a `.cube` file has invalid syntax or mismatched entry count.
pub(crate) const ERROR_INVALID_CUBE: &str = "invalid .cube 3D LUT file";
