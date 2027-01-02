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

/// Revision-and-timestamp-keyed memory-bounded LRU cache of rendered timeline frames for sub-millisecond scrubbing.
#[derive(Clone, Data, Debug)]
pub struct VideoFrameCache {
    /// Maximum number of rendered frames retained in memory.
    #[get(type(copy))]
    pub(crate) capacity: usize,
    /// Maximum resident pixel buffer budget in bytes.
    #[get(type(copy))]
    pub(crate) max_bytes: usize,
    /// Current resident pixel buffer footprint in bytes.
    #[get(type(copy))]
    pub(crate) used_bytes: usize,
    /// Active timeline revision tag currently cached (mismatched revisions auto-invalidate).
    #[get(type(copy))]
    pub(crate) cached_revision: u64,
    /// Cumulative cache hit counter for telemetry and benchmarking.
    #[get(type(copy))]
    pub(crate) hits: u64,
    /// Cumulative cache miss counter for telemetry and benchmarking.
    #[get(type(copy))]
    pub(crate) misses: u64,
    /// LRU access queue holding `(revision, time_us, width, height)` with MRU at the back.
    pub(crate) order: VecDeque<(u64, i64, u32, u32)>,
    /// Shared rendered linear RGBA32F frames keyed by `(revision, time_us, width, height)`.
    pub(crate) entries: BTreeMap<(u64, i64, u32, u32), Arc<Rgba32FImage>>,
}
