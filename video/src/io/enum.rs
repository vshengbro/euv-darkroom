use super::*;

/// Output codec selection for timeline video export.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub enum VideoCodec {
    /// Standard H.264 MP4 delivery.
    #[default]
    H264,
    /// High-efficiency H.265 / HEVC delivery.
    H265,
    /// Open WebM VP9 delivery.
    Vp9,
    /// 10-bit Apple ProRes 422 HQ mastering codec.
    ProRes,
    /// Animated GIF export.
    Gif,
    /// Lossless PNG image sequence.
    PngSequence,
}
