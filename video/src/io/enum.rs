use super::*;

/// Output codec selection for timeline video or audio-only export.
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
    /// Royalty-free AV1 delivery (`libsvtav1` / `libaom-av1`).
    Av1,
    /// Avid DNxHR editorial mezzanine mastering codec (`dnxhr_hq` / `dnxhr_hqx`).
    DnxHr,
    /// Animated GIF export.
    Gif,
    /// Lossless PNG image sequence.
    PngSequence,
    /// Audio-only uncompressed 16-bit PCM WAV master export.
    AudioWav,
    /// Audio-only AAC export.
    AudioAac,
    /// Audio-only lossless FLAC master export.
    AudioFlac,
}

/// Hardware video encoder acceleration preference with automatic software fallback.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub enum HwAccel {
    /// Pure software encoder (`libx264`, `libx265`, `libsvtav1`, `prores_ks`, etc.).
    #[default]
    Software,
    /// Automatically choose the best supported hardware encoder on this host or fall back safely to software.
    Auto,
    /// Apple VideoToolbox hardware encoder (`h264_videotoolbox`, `hevc_videotoolbox`, `prores_videotoolbox`).
    VideoToolbox,
    /// NVIDIA NVENC hardware encoder (`h264_nvenc`, `hevc_nvenc`, `av1_nvenc`).
    Nvenc,
    /// Linux VA-API hardware encoder (`h264_vaapi`, `hevc_vaapi`, `av1_vaapi`).
    Vaapi,
}

/// Export pixel bit depth and HDR transfer signaling mode.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub enum ExportBitDepth {
    /// Standard 8-bit SDR sRGB/Rec.709 (`rgba` pipe -> `yuv420p`).
    #[default]
    Bit8,
    /// High-precision 10-bit SDR (`rgb48le` pipe -> `yuv420p10le` / `yuv422p10le`).
    Bit10,
    /// 10-bit HDR10 PQ ST.2084 with BT.2020 signaling (`rgb48le` pipe -> `yuv420p10le`).
    Bit10Hdr,
}

/// Speed vs compression trade-off preset for software video encoders.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub enum EncodePreset {
    /// Encoder native default preset.
    #[default]
    Default,
    /// Fastest possible encode speed.
    Ultrafast,
    /// Very high speed with light compression.
    Superfast,
    /// Fast speed suitable for quick previews.
    Veryfast,
    /// Slightly faster than standard fast preset.
    Faster,
    /// Balanced fast encoding.
    Fast,
    /// Standard medium quality/speed balance.
    Medium,
    /// High compression efficiency.
    Slow,
    /// Very high compression efficiency.
    Slower,
    /// Maximum archival compression efficiency.
    Veryslow,
}

/// One-click commercial broadcast, cinema and social media delivery presets.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub enum DeliveryPreset {
    /// 3840x2160 4K 60fps 10-bit H.265/HEVC delivery tuned for YouTube UHD.
    YouTube4K,
    /// 1080x1920 9:16 vertical 30fps H.264 delivery tuned for Reels, Shorts and TikTok.
    VerticalReel9x16,
    /// 1920x1080 24fps 10-bit Apple ProRes 422 HQ cinema mastering mezzanine.
    CinemaProRes,
    /// 1920x1080 30fps fast-encode H.264 delivery tuned for responsive web playback.
    #[default]
    WebFast1080p,
}
