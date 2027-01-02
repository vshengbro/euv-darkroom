use super::*;

/// Compression mode for multi-page and single-page TIFF export.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub enum TiffCompression {
    /// Store raw uncompressed pixel strips.
    Uncompressed,
    /// Compress strips with TIFF PackBits run-length encoding (`32773`).
    PackBits,
    /// Compress strips with Adobe Deflate zlib (`8`) and horizontal differencing predictor.
    #[default]
    Deflate,
}
