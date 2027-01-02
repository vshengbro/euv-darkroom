use super::*;

/// Header metadata for one BigTIFF (`version = 43`) image file directory without allocating pixels.
#[derive(Clone, Data, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct BigTiffIfdInfo {
    /// 64-bit byte offset of this IFD within the file.
    #[get(type(copy))]
    pub(crate) offset: u64,
    /// Declared image width in pixels (`ImageWidth`).
    #[get(type(copy))]
    pub(crate) width: u64,
    /// Declared image height in pixels (`ImageLength`).
    #[get(type(copy))]
    pub(crate) height: u64,
    /// Declared bits per sample (`BitsPerSample`).
    #[get(type(copy))]
    pub(crate) bits_per_sample: u16,
    /// Declared samples per pixel (`SamplesPerPixel`).
    #[get(type(copy))]
    pub(crate) samples_per_pixel: u16,
    /// TIFF compression tag value (`1`, `8`, `32773`, etc.).
    #[get(type(copy))]
    pub(crate) compression: u16,
    /// TIFF photometric interpretation (`1` = grayscale, `2` = RGB, etc.).
    #[get(type(copy))]
    pub(crate) photometric: u16,
    /// TIFF sample format (`1` = uint, `2` = int, `3` = IEEE float).
    #[get(type(copy))]
    pub(crate) sample_format: u16,
    /// Number of declared strips or tiles (`StripOffsets` or `TileOffsets` count).
    #[get(type(copy))]
    pub(crate) strip_or_tile_count: u64,
    /// Total number of directory entries in this BigTIFF IFD.
    #[get(type(copy))]
    pub(crate) entry_count: u64,
}

/// Zero-copy streaming inspection result for a BigTIFF (`version = 43`) container.
#[derive(Clone, Data, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct BigTiffInfo {
    /// True when byte order is little-endian (`II`), false for big-endian (`MM`).
    #[get(type(copy))]
    pub(crate) little_endian: bool,
    /// TIFF format version (`43` for BigTIFF).
    #[get(type(copy))]
    pub(crate) version: u16,
    /// Byte size of file offsets (`8` for standard BigTIFF).
    #[get(type(copy))]
    pub(crate) offset_byte_size: u16,
    /// 64-bit byte offset of the first IFD.
    #[get(type(copy))]
    pub(crate) first_ifd_offset: u64,
    /// Ordered list of inspected IFD summaries along the BigTIFF directory chain.
    pub(crate) ifds: Vec<BigTiffIfdInfo>,
}
