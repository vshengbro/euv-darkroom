use super::*;

/// Structured container metadata parsed from AVIF, HEIC, or HEIF ISOBMFF boxes.
#[derive(Clone, Data, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct IsobmffInfo {
    /// Major brand from the `ftyp` box (for example `"avif"`, `"heic"`, `"mif1"`).
    pub(crate) major_brand: String,
    /// Compatible brands listed in the `ftyp` box.
    pub(crate) compatible_brands: Vec<String>,
    /// Primary image spatial width from `ispe` in pixels.
    #[get(type(copy))]
    pub(crate) width: u32,
    /// Primary image spatial height from `ispe` in pixels.
    #[get(type(copy))]
    pub(crate) height: u32,
    /// Bits per channel declared by `pixi` (for example `[10, 10, 10]`).
    pub(crate) bits_per_channel: Vec<u8>,
    /// Counter-clockwise rotation angle from `irot` (`0`, `90`, `180`, or `270`).
    #[get(type(copy))]
    pub(crate) rotation_ccw_deg: u16,
    /// Color information type from `colr` (`"nclx"`, `"rICC"`, `"prof"`, or empty).
    pub(crate) color_type: String,
    /// CICP color primaries code when `color_type == "nclx"`.
    #[get(type(copy))]
    pub(crate) color_primaries: u16,
    /// CICP transfer characteristics code when `color_type == "nclx"`.
    #[get(type(copy))]
    pub(crate) transfer_characteristics: u16,
    /// CICP matrix coefficients code when `color_type == "nclx"`.
    #[get(type(copy))]
    pub(crate) matrix_coefficients: u16,
    /// Full-range flag when `color_type == "nclx"`.
    #[get(type(copy))]
    pub(crate) full_range: bool,
    /// True when an embedded `rICC` or `prof` ICC color profile is present.
    #[get(type(copy))]
    pub(crate) has_icc_profile: bool,
    /// Byte length of the embedded ICC profile when present.
    #[get(type(copy))]
    pub(crate) icc_profile_bytes: usize,
    /// True when an `Exif` metadata item was resolved from `iinf` + `iloc`.
    #[get(type(copy))]
    pub(crate) has_exif: bool,
    /// Camera make/model parsed from the embedded `Exif` item when present.
    pub(crate) exif_camera: String,
    /// EXIF orientation tag parsed from the embedded `Exif` item (`0` if absent).
    #[get(type(copy))]
    pub(crate) exif_orientation: u16,
    /// True when an embedded Adobe XMP `mime` item was resolved.
    #[get(type(copy))]
    pub(crate) has_xmp: bool,
}
