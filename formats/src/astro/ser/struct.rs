use super::*;

/// Validated one-based inclusive SER frame selection with a `u64` file offset.
///
/// Construct this type through [`SerWindow::parse`] so header, recording length,
/// selected resource limits, and payload geometry are checked together.
#[derive(Getter)]
pub struct SerWindow {
    /// Absolute offset in the recording.
    #[get(type(copy))]
    pub(crate) offset: u64,
    /// Byte count of the selected frame payload.
    #[get(type(copy))]
    pub(crate) length: usize,
    #[get(pub(crate))]
    pub(crate) spec: SerSpec,
}

#[derive(Getter)]
pub(crate) struct SerSpec {
    #[get(pub(crate), type(copy))]
    pub(crate) width: u32,
    #[get(pub(crate), type(copy))]
    pub(crate) height: u32,
    #[get(pub(crate), type(copy))]
    pub(crate) depth: u32,
    #[get(pub(crate), type(copy))]
    pub(crate) frame_count: u32,
    #[get(pub(crate), type(copy))]
    pub(crate) color: u32,
    #[get(pub(crate), type(copy))]
    pub(crate) little: bool,
    #[get(pub(crate), type(copy))]
    pub(crate) channels: usize,
    #[get(pub(crate), type(copy))]
    pub(crate) bytes_per_sample: usize,
    #[get(pub(crate), type(copy))]
    pub(crate) frame_size: usize,
}

pub(crate) struct SerHeaderInfo {
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) depth: u32,
    pub(crate) frame_count: u32,
    pub(crate) observer: String,
    pub(crate) instrument: String,
    pub(crate) telescope: String,
    pub(crate) timestamps_sec: Vec<f32>,
}
