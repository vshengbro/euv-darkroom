use super::*;

/// Bounded LRU cache storing decoded linear RGBA32F frames for responsive scrubbing and playback.
#[derive(Clone, Data, Debug)]
pub struct FrameCache {
    /// Maximum number of cached frames retained in memory.
    #[get(type(copy))]
    pub(crate) capacity: usize,
    /// Maximum resident pixel buffer budget in bytes.
    #[get(type(copy))]
    pub(crate) max_bytes: usize,
    /// Current resident pixel buffer footprint in bytes.
    #[get(type(copy))]
    pub(crate) used_bytes: usize,
    /// Access order queue with most recently used keys at the back.
    pub(crate) order: VecDeque<(String, i64, u32, u32)>,
    /// Stored linear frames keyed by `(source_key, frame_index, width, height)` with O(1) clone sharing.
    pub(crate) entries: BTreeMap<(String, i64, u32, u32), Arc<Rgba32FImage>>,
}
