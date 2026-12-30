use super::*;

/// Structured multi-dimensional metadata extracted from photo, RAW, FITS, SER or PSD files.
#[derive(Clone, Data, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct MediaMetadata {
    /// Detected file format name.
    pub(crate) format: String,
    /// Image width in pixels when determinable from headers.
    #[get(type(copy))]
    pub(crate) width: u32,
    /// Image height in pixels when determinable from headers.
    #[get(type(copy))]
    pub(crate) height: u32,
    /// Bit depth per channel when declared in headers.
    #[get(type(copy))]
    pub(crate) bit_depth: u32,
    /// Number of frames or layers when declared.
    #[get(type(copy))]
    pub(crate) frame_count: u32,
    /// Camera make and model from EXIF.
    pub(crate) camera: String,
    /// Lens model from EXIF.
    pub(crate) lens: String,
    /// ISO sensitivity from EXIF.
    pub(crate) iso: String,
    /// Exposure time from EXIF or FITS.
    pub(crate) exposure: String,
    /// Lens aperture f-number from EXIF.
    pub(crate) aperture: String,
    /// Lens focal length from EXIF.
    pub(crate) focal_length: String,
    /// Capture timestamp from EXIF or FITS.
    pub(crate) datetime: String,
    /// Observer string from SER header.
    pub(crate) ser_observer: String,
    /// Instrument string from SER header.
    pub(crate) ser_instrument: String,
    /// Telescope string from SER header.
    pub(crate) ser_telescope: String,
    /// Per-frame relative capture timestamps in seconds from SER trailer.
    pub(crate) ser_timestamps_sec: Vec<f32>,
    /// Key-value FITS and WCS header cards.
    pub(crate) fits_headers: BTreeMap<String, String>,
    /// Additional display label-value metadata rows.
    pub(crate) extra: Vec<(String, String)>,
}

#[derive(Getter)]
pub(crate) struct TiffReader<'a> {
    #[get(pub(crate))]
    pub(crate) bytes: &'a [u8],
    #[get(pub(crate), type(copy))]
    pub(crate) little: bool,
}
