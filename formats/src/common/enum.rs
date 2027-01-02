use super::*;

/// Output sample precision for configurable raster export.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub enum ExportBitDepth {
    /// 8-bit sRGB per channel.
    Bits8,
    /// 16-bit sRGB per channel.
    #[default]
    Bits16,
    /// 16-bit IEEE-754 half-precision linear floating point per channel (HDR EXR).
    Float16,
    /// 32-bit linear floating point per channel.
    Float32,
}

/// PNG zlib compression speed vs size trade-off.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub enum PngSpeed {
    /// Fastest lossless encoding (`CompressionType::Fast` + `FilterType::NoFilter`, `< 10ms` at 2K).
    Fast,
    /// Balanced lossless encoding (`CompressionType::Default` + `FilterType::Adaptive`).
    #[default]
    Default,
    /// Maximum lossless compression ratio (`CompressionType::Best` + `FilterType::Adaptive`).
    Best,
}

/// Lossless scanline compression codec used for OpenEXR export.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub enum ExrCompression {
    /// Uncompressed planar scanlines (`NO_COMPRESSION = 0`).
    None,
    /// Lossless single-scanline byte-separated delta and RLE (`RLE_COMPRESSION = 1`).
    Rle,
    /// Lossless 16-scanline byte-separated delta and zlib (`ZIP_COMPRESSION = 3`).
    #[default]
    Zip,
}

/// White balance mode used during RAW image development.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
pub enum RawWhiteBalance {
    /// Preserve the camera's As-Shot neutral white balance.
    #[default]
    AsShot,
    /// Automatic grey-world white balance estimated from midtone pixels.
    Auto,
    /// Standard daylight illuminant around 5500K.
    Daylight,
    /// Overcast daylight illuminant around 6500K.
    Cloudy,
    /// Incandescent tungsten illuminant around 3200K.
    Tungsten,
    /// Explicit correlated color temperature in Kelvin and green-magenta tint in `-1..=1`.
    Custom {
        /// Correlated color temperature in Kelvin, in `2000..=15000`.
        kelvin: f32,
        /// Green-magenta tint shift in `-1..=1`.
        tint: f32,
    },
}

/// Highlight clipping strategy applied during RAW development.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub enum RawHighlightMode {
    /// Preserve raw linear range without highlight synthesis.
    #[default]
    Clip,
    /// Softly desaturate partially clipped highlights into neutral luminance.
    Blend,
    /// Reconstruct clipped channel luminance from unclipped companion channels.
    Reconstruct,
    /// Smooth hue-preserving shoulder compression for extended highlight headroom.
    Compress,
}

/// Demosaicing algorithm selected for Bayer and X-Trans RAW sensor interpolation.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub enum DemosaicAlgorithm {
    /// Automatic high-quality default (Malvar-He-Cutler for pure DNG, PPG/Markesteijn for rawler).
    #[default]
    Auto,
    /// Patterned Pixel Grouping (fast, high-quality Bayer demosaicing).
    Ppg,
    /// Adaptive Homogeneity-Directed edge-preserving demosaicing.
    Ahd,
    /// Variable Number of Gradients demosaicing.
    Vng,
    /// Ratio Corrected Demosaicing minimizing edge overshoot.
    Rcd,
    /// Fast bilinear interpolation.
    Bilinear,
    /// Half-size 2x2 superpixel preview (4x+ faster RAW preview decoding).
    HalfSize,
}
