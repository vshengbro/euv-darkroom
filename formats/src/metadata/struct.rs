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
    /// Software tag from EXIF.
    #[serde(default)]
    pub(crate) software: String,
    /// Artist/photographer tag from EXIF.
    #[serde(default)]
    pub(crate) artist: String,
    /// Copyright notice from EXIF.
    #[serde(default)]
    pub(crate) copyright: String,
    /// Exposure compensation bias from EXIF (for example `-0.67 EV`).
    #[serde(default)]
    pub(crate) exposure_bias: String,
    /// Metering mode description from EXIF.
    #[serde(default)]
    pub(crate) metering_mode: String,
    /// Flash firing state from EXIF.
    #[serde(default)]
    pub(crate) flash: String,
    /// 35mm-equivalent focal length from EXIF.
    #[serde(default)]
    pub(crate) focal_length_35mm: String,
    /// White balance mode from EXIF (`Auto` or `Manual`).
    #[serde(default)]
    pub(crate) white_balance_mode: String,
    /// EXIF orientation value (`1..=8`, or `0` if absent).
    #[get(type(copy))]
    #[serde(default)]
    pub(crate) orientation: u16,
    /// Declared EXIF color space tag (`sRGB` or `Uncalibrated`).
    #[serde(default)]
    pub(crate) color_space_tag: String,
    /// Signed decimal GPS latitude in degrees (positive North, negative South).
    #[get(skip)]
    #[serde(default)]
    pub(crate) gps_latitude: Option<f64>,
    /// Signed decimal GPS longitude in degrees (positive East, negative West).
    #[get(skip)]
    #[serde(default)]
    pub(crate) gps_longitude: Option<f64>,
    /// Signed GPS altitude in meters relative to sea level.
    #[get(skip)]
    #[serde(default)]
    pub(crate) gps_altitude_m: Option<f64>,
    /// IPTC IIM Object Name / Title.
    #[serde(default)]
    pub(crate) iptc_title: String,
    /// IPTC IIM Caption / Abstract.
    #[serde(default)]
    pub(crate) iptc_caption: String,
    /// IPTC IIM By-line / Creator.
    #[serde(default)]
    pub(crate) iptc_creator: String,
    /// IPTC IIM Copyright Notice.
    #[serde(default)]
    pub(crate) iptc_copyright: String,
    /// IPTC IIM Keywords list.
    #[serde(default)]
    pub(crate) iptc_keywords: Vec<String>,
    /// IPTC IIM formatted location (`City, Country`).
    #[serde(default)]
    pub(crate) iptc_location: String,
}

/// Adobe XMP sidecar metadata and Camera Raw develop settings (`.xmp`).
#[derive(Clone, Data, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct XmpSidecar {
    /// Star rating in `0..=5` (`xmp:Rating`).
    #[get(type(copy))]
    pub(crate) rating: u8,
    /// Color label name (`xmp:Label`).
    pub(crate) label: String,
    /// Author / photographer (`dc:creator`).
    pub(crate) creator: String,
    /// Rights / copyright statement (`dc:rights`).
    pub(crate) copyright: String,
    /// Asset title (`dc:title`).
    pub(crate) title: String,
    /// Asset description / caption (`dc:description`).
    pub(crate) description: String,
    /// Hierarchical or flat keyword tags (`dc:subject`).
    pub(crate) keywords: Vec<String>,
    /// Creation timestamp (`xmp:CreateDate`).
    pub(crate) create_date: String,
    /// Authoring software (`xmp:CreatorTool`).
    pub(crate) software: String,
    /// Camera Raw exposure shift in stops (`crs:Exposure2012`).
    #[get(type(copy))]
    pub(crate) exposure_ev: f32,
    /// Camera Raw color temperature in Kelvin (`crs:Temperature`).
    #[get(type(copy))]
    pub(crate) temperature: u32,
    /// Camera Raw green-magenta tint (`crs:Tint`).
    #[get(type(copy))]
    pub(crate) tint: i32,
    /// Camera Raw contrast adjustment (`crs:Contrast2012`).
    #[get(type(copy))]
    pub(crate) contrast: i32,
    /// Camera Raw highlights adjustment (`crs:Highlights2012`).
    #[get(type(copy))]
    pub(crate) highlights: i32,
    /// Camera Raw shadows adjustment (`crs:Shadows2012`).
    #[get(type(copy))]
    pub(crate) shadows: i32,
    /// Camera Raw whites adjustment (`crs:Whites2012`).
    #[get(type(copy))]
    pub(crate) whites: i32,
    /// Camera Raw blacks adjustment (`crs:Blacks2012`).
    #[get(type(copy))]
    pub(crate) blacks: i32,
    /// Camera Raw clarity adjustment (`crs:Clarity2012`).
    #[get(type(copy))]
    pub(crate) clarity: i32,
    /// Camera Raw vibrance adjustment (`crs:Vibrance`).
    #[get(type(copy))]
    pub(crate) vibrance: i32,
    /// Camera Raw saturation adjustment (`crs:Saturation`).
    #[get(type(copy))]
    pub(crate) saturation: i32,
    /// Preserved additional namespaced XMP attributes (`ns:Key -> Value`).
    pub(crate) custom_tags: BTreeMap<String, String>,
}

#[derive(Getter)]
pub(crate) struct TiffReader<'a> {
    #[get(pub(crate))]
    pub(crate) bytes: &'a [u8],
    #[get(pub(crate), type(copy))]
    pub(crate) little: bool,
}
