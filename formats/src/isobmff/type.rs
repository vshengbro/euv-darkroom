use super::*;

/// One parsed ISOBMFF box `(box_type, payload_slice, next_offset)`.
pub(crate) type IsoBox<'a> = ([u8; 4], &'a [u8], usize);

/// Item location extents `(construction_method, vec_of_(offset, length))`.
pub(crate) type ItemLocEntry = (u8, Vec<(u64, u64)>);

/// Parsed ISOBMFF summary plus optional extracted ICC, EXIF TIFF, and XMP payloads.
pub(crate) type IsobmffDetailed = (
    IsobmffInfo,
    Option<Vec<u8>>,
    Option<Vec<u8>>,
    Option<String>,
);
