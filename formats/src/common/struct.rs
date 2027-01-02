use super::*;

/// Linear-light image and astronomy file I/O.
pub struct Formats;

/// Configurable options for professional image export.
#[derive(Clone, Data, Debug, Deserialize, PartialEq, Serialize)]
pub struct ExportOptions {
    /// JPEG encoder quality in `1..=100`.
    #[get(type(copy))]
    pub(crate) jpeg_quality: u8,
    /// WebP encoder quality in `1..=100` (`100` is exact lossless VP8L).
    #[get(type(copy))]
    #[serde(default = "default_webp_quality")]
    pub(crate) webp_quality: u8,
    /// Target bit depth for formats supporting multiple precisions (PNG, TIFF, EXR, FITS, PSD).
    #[get(type(copy))]
    pub(crate) bit_depth: ExportBitDepth,
    /// PNG lossless compression speed preset (`Fast`, `Default`, or `Best`).
    #[get(type(copy))]
    #[serde(default)]
    pub(crate) png_speed: PngSpeed,
    /// Lossless compression method used for OpenEXR export (`None`, `Rle`, or `Zip`).
    #[get(type(copy))]
    #[serde(default)]
    pub(crate) exr_compression: ExrCompression,
    /// Whether to flatten transparent pixels over `matte_rgb` when exporting RGB-only formats.
    #[get(type(copy))]
    pub(crate) flatten_alpha: bool,
    /// Linear sRGB matte background color used when flattening transparency.
    #[get(type(copy))]
    pub(crate) matte_rgb: [f32; 3],
    /// Output color space primaries converted from working Linear sRGB before encoding.
    #[get(type(copy))]
    pub(crate) color_space: WorkingColorSpace,
    /// Optional Adobe XMP RDF/XML packet embedded into PNG `iTXt` or JPEG `APP1` when non-empty.
    #[serde(default)]
    pub(crate) xmp_xml: String,
}

/// Configurable parameters for RAW and DNG camera development.
#[derive(Clone, Copy, Data, Debug, Deserialize, PartialEq, Serialize)]
pub struct RawDevelopOptions {
    /// White balance mode or custom Kelvin/tint.
    #[get(type(copy))]
    pub(crate) white_balance: RawWhiteBalance,
    /// Exposure compensation in photographic stops (`-5..=5`).
    #[get(type(copy))]
    pub(crate) exposure_ev: f32,
    /// Highlight recovery policy for partially clipped channels.
    #[get(type(copy))]
    pub(crate) highlight_mode: RawHighlightMode,
    /// Output linear working color space.
    #[get(type(copy))]
    pub(crate) output_space: WorkingColorSpace,
    /// Optional mild spatial noise pre-filter strength in `0..=1`.
    #[get(type(copy))]
    pub(crate) denoise_strength: f32,
    /// Whether to apply camera EXIF orientation during development.
    #[get(type(copy))]
    pub(crate) use_camera_orientation: bool,
    /// Selected CFA demosaicing algorithm override.
    #[get(type(copy))]
    #[serde(default)]
    pub(crate) demosaic: DemosaicAlgorithm,
    /// Whether to decode at half resolution (2x2 superpixel preview for 4x+ faster RAW load).
    #[get(type(copy))]
    #[serde(default)]
    pub(crate) half_size: bool,
    /// Whether to run a Bayer same-color 4-neighbor hot/dead pixel impulse filter before demosaic.
    #[get(type(copy))]
    #[serde(default)]
    pub(crate) hot_pixel_suppression: bool,
}

/// One timed frame of a multi-frame animation (Animated GIF or APNG).
#[derive(Clone, Data, Debug, PartialEq)]
pub struct AnimationFrame {
    /// Linear straight-alpha RGBA32F pixel buffer for this frame.
    pub(crate) image: Rgba32FImage,
    /// Display duration for this frame in milliseconds.
    #[get(type(copy))]
    pub(crate) delay_ms: u32,
}
