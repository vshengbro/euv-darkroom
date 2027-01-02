use super::*;

/// One little-endian TIFF 6.0 IFD entry `(tag_id, field_type, count, payload_bytes)`.
pub(crate) type TiffIfdEntry = (u16, u16, u32, Vec<u8>);

/// Parsed classic TIFF tag map `tag_id -> (field_type, count, entry_byte_offset)`.
pub(crate) type TiffTagMap = BTreeMap<u16, (u16, u32, usize)>;

/// Encoded page strips ready to serialize `(width, height, rows_per_strip, strip_payloads)`.
pub(crate) type TiffEncodedPage = (u32, u32, u32, Vec<Vec<u8>>);
