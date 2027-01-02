use super::*;

/// Inherent implementation of [`FrameCache`].
impl FrameCache {
    /// Creates an empty frame cache with the given capacity and default 256 MiB memory budget.
    ///
    /// # Arguments
    /// - `usize` - Maximum cached frame count (minimum 1).
    ///
    /// # Returns
    /// `Self` - Empty LRU frame cache.
    pub fn new(capacity: usize) -> Self {
        Self::with_budget(capacity, DEFAULT_CACHE_MAX_BYTES)
    }

    /// Creates an empty frame cache bounded by both frame count and resident byte budget.
    ///
    /// # Arguments
    /// - `usize` - Maximum cached frame count (minimum 1).
    /// - `usize` - Maximum resident pixel memory budget in bytes.
    ///
    /// # Returns
    /// `Self` - Empty bounded LRU frame cache.
    pub fn with_budget(capacity: usize, max_bytes: usize) -> Self {
        Self {
            capacity: capacity.max(1),
            max_bytes: max_bytes.max(1),
            used_bytes: 0,
            order: VecDeque::new(),
            entries: BTreeMap::new(),
        }
    }

    /// Returns the number of frames currently held in the cache.
    ///
    /// # Returns
    /// `usize` - Cached frame count.
    pub fn len(&self) -> usize {
        self.get_entries().len()
    }

    /// Reports whether the cache holds zero frames.
    ///
    /// # Returns
    /// `bool` - True when empty.
    pub fn is_empty(&self) -> bool {
        self.get_entries().is_empty()
    }

    /// Empties all cached frames and resets resident memory tracking.
    pub fn clear(&mut self) {
        self.get_mut_entries().clear();
        self.get_mut_order().clear();
        self.set_used_bytes(0);
    }

    /// Looks up a cached frame by source, frame index and target dimensions, refreshing LRU recency.
    ///
    /// # Arguments
    /// - `&str` - Source key.
    /// - `i64` - Discrete frame index.
    /// - `u32` - Expected cached width in pixels (`0` for native still image cache).
    /// - `u32` - Expected cached height in pixels (`0` for native still image cache).
    ///
    /// # Returns
    /// `Option<Arc<Rgba32FImage>>` - Shared handle to the cached frame if present.
    pub fn get(
        &mut self,
        source: &str,
        frame_idx: i64,
        width: u32,
        height: u32,
    ) -> Option<Arc<Rgba32FImage>> {
        let key: (String, i64, u32, u32) = (source.to_string(), frame_idx, width, height);
        let found: Option<Arc<Rgba32FImage>> = self.get_entries().get(&key).cloned();
        if found.is_some() {
            let order: &mut VecDeque<(String, i64, u32, u32)> = self.get_mut_order();
            if let Some(pos) = order
                .iter()
                .position(|k: &(String, i64, u32, u32)| k == &key)
            {
                order.remove(pos);
            }
            order.push_back(key);
        }
        found
    }

    /// Inserts a decoded frame keyed by its pixel dimensions, evicting LRU entries to honor capacity and byte budget.
    ///
    /// # Arguments
    /// - `String` - Source key.
    /// - `i64` - Discrete frame index.
    /// - `Arc<Rgba32FImage>` - Shared linear frame to store.
    pub fn insert(&mut self, source: String, frame_idx: i64, frame: Arc<Rgba32FImage>) {
        let (w, h): (u32, u32) = frame.dimensions();
        self.insert_with_dims(source, frame_idx, w, h, frame);
    }

    /// Inserts a decoded frame under an explicit dimension key while enforcing count and byte budgets.
    ///
    /// # Arguments
    /// - `String` - Source key.
    /// - `i64` - Discrete frame index.
    /// - `u32` - Key width (`0` for native still images).
    /// - `u32` - Key height (`0` for native still images).
    /// - `Arc<Rgba32FImage>` - Shared linear frame to store.
    pub(crate) fn insert_with_dims(
        &mut self,
        source: String,
        frame_idx: i64,
        width: u32,
        height: u32,
        frame: Arc<Rgba32FImage>,
    ) {
        let cap: usize = self.get_capacity().max(1);
        let budget: usize = self.get_max_bytes().max(1);
        let frame_bytes: usize = frame.as_raw().len() * size_of::<f32>();
        let key: (String, i64, u32, u32) = (source, frame_idx, width, height);
        if let Some(old) = self.get_mut_entries().remove(&key) {
            let old_bytes: usize = old.as_raw().len() * size_of::<f32>();
            let next_used: usize = self.get_used_bytes().saturating_sub(old_bytes);
            self.set_used_bytes(next_used);
            let order: &mut VecDeque<(String, i64, u32, u32)> = self.get_mut_order();
            if let Some(pos) = order
                .iter()
                .position(|k: &(String, i64, u32, u32)| k == &key)
            {
                order.remove(pos);
            }
        }
        while !self.get_entries().is_empty()
            && (self.get_entries().len() >= cap
                || self.get_used_bytes().saturating_add(frame_bytes) > budget)
        {
            if let Some(oldest) = self.get_mut_order().pop_front() {
                if let Some(evicted) = self.get_mut_entries().remove(&oldest) {
                    let ev_bytes: usize = evicted.as_raw().len() * size_of::<f32>();
                    let next_used: usize = self.get_used_bytes().saturating_sub(ev_bytes);
                    self.set_used_bytes(next_used);
                }
            } else {
                break;
            }
        }
        let next_used: usize = self.get_used_bytes().saturating_add(frame_bytes);
        self.set_used_bytes(next_used);
        self.get_mut_order().push_back(key.clone());
        self.get_mut_entries().insert(key, frame);
    }
}
