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
