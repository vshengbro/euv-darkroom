pub(crate) const SER_ERROR_HEADER: &str = "invalid SER header";
pub(crate) const SER_ERROR_SIZE: &str = "invalid SER frame size";
pub(crate) const SER_ERROR_TRUNCATED: &str = "truncated SER frame data";
pub(crate) const SER_ERROR_COLOR: &str = "unsupported SER color ID";
pub(crate) const SER_ERROR_DEPTH: &str = "unsupported SER pixel depth";
pub(crate) const SER_ERROR_ENDIAN: &str = "invalid SER endianness flag";
pub(crate) const SER_COLOR_MONO: u32 = 0;
pub(crate) const SER_COLOR_RGB: u32 = 100;
pub(crate) const SER_COLOR_BGR: u32 = 101;
pub(crate) const BAYER_TILES: [[usize; 4]; 4] =
    [[0, 1, 1, 2], [1, 0, 2, 1], [1, 2, 0, 1], [2, 1, 1, 0]];
