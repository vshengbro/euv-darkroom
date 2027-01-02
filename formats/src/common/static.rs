use super::*;

pub(crate) static PNG_CRC32_TABLE: OnceLock<[u32; 256]> = OnceLock::new();
