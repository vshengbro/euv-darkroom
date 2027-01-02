/// One little-endian TIFF/DNG IFD tag `(tag_id, field_type, count, raw_payload_bytes)`.
pub(crate) type DngIfdEntry = (u16, u16, u32, Vec<u8>);
