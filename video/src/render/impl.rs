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

/// Inherent implementation of [`VideoFrameCache`].
impl VideoFrameCache {
    /// Creates an empty rendered timeline frame cache with `capacity` entries and default 256 MiB budget.
    ///
    /// # Arguments
    /// - `usize` - Maximum cached rendered frame count (`>= 1`).
    ///
    /// # Returns
    /// - `Self` - Empty revision-keyed LRU frame cache.
    pub fn new(capacity: usize) -> Self {
        Self::with_budget(capacity, DEFAULT_CACHE_MAX_BYTES)
    }

    /// Creates an empty rendered timeline frame cache bounded by both entry count and resident byte budget.
    ///
    /// # Arguments
    /// - `usize` - Maximum cached rendered frame count (`>= 1`).
    /// - `usize` - Maximum resident pixel buffer footprint in bytes (`>= 1`).
    ///
    /// # Returns
    /// - `Self` - Empty bounded LRU frame cache.
    pub fn with_budget(capacity: usize, max_bytes: usize) -> Self {
        Self {
            capacity: capacity.max(1),
            max_bytes: max_bytes.max(1),
            used_bytes: 0,
            cached_revision: 0,
            hits: 0,
            misses: 0,
            order: VecDeque::new(),
            entries: BTreeMap::new(),
        }
    }

    /// Returns the number of rendered frames currently stored in the cache.
    ///
    /// # Returns
    /// - `usize` - Resident frame count.
    pub fn len(&self) -> usize {
        self.get_entries().len()
    }

    /// Reports whether the cache holds zero rendered frames.
    ///
    /// # Returns
    /// - `bool` - True when empty.
    pub fn is_empty(&self) -> bool {
        self.get_entries().is_empty()
    }

    /// Clears all cached rendered frames and resets resident memory tracking and telemetry counters.
    pub fn clear(&mut self) {
        self.get_mut_entries().clear();
        self.get_mut_order().clear();
        self.set_used_bytes(0);
        self.set_hits(0);
        self.set_misses(0);
    }

    /// Drops all cached rendered frames due to timeline mutation while preserving hit/miss telemetry.
    pub fn invalidate(&mut self) {
        self.get_mut_entries().clear();
        self.get_mut_order().clear();
        self.set_used_bytes(0);
    }

    /// Looks up a rendered timeline frame for `(revision, time_sec, width, height)`, auto-invalidating on revision change.
    ///
    /// # Arguments
    /// - `u64` - Active timeline revision key.
    /// - `f64` - Timeline timestamp in seconds.
    /// - `u32` - Expected frame width in pixels.
    /// - `u32` - Expected frame height in pixels.
    ///
    /// # Returns
    /// - `Option<Arc<Rgba32FImage>>` - O(1) shared handle to the cached rendered frame on hit.
    pub fn get(
        &mut self,
        revision: u64,
        time_sec: f64,
        width: u32,
        height: u32,
    ) -> Option<Arc<Rgba32FImage>> {
        let valid_t: bool = time_sec.is_finite() && (0.0..=1.0e11).contains(&time_sec);
        if !valid_t {
            let next_misses: u64 = self.get_misses().saturating_add(1);
            self.set_misses(next_misses);
            return None;
        }
        if revision != self.get_cached_revision() {
            self.invalidate();
            self.set_cached_revision(revision);
            let next_misses: u64 = self.get_misses().saturating_add(1);
            self.set_misses(next_misses);
            return None;
        }
        let time_us: i64 = (time_sec * RENDER_CACHE_US_SCALE).round() as i64;
        let key: (u64, i64, u32, u32) = (revision, time_us, width, height);
        let found: Option<Arc<Rgba32FImage>> = self.get_entries().get(&key).cloned();
        if found.is_some() {
            let order: &mut VecDeque<(u64, i64, u32, u32)> = self.get_mut_order();
            if order.back() != Some(&key) {
                if let Some(pos) = order.iter().position(|k: &(u64, i64, u32, u32)| k == &key) {
                    order.remove(pos);
                }
                order.push_back(key);
            }
            let next_hits: u64 = self.get_hits().saturating_add(1);
            self.set_hits(next_hits);
        } else {
            let next_misses: u64 = self.get_misses().saturating_add(1);
            self.set_misses(next_misses);
        }
        found
    }

    /// Inserts a rendered frame keyed by `(revision, time_sec, width, height)`, evicting LRU entries to honor capacity and byte budget.
    ///
    /// # Arguments
    /// - `u64` - Timeline revision key associated with `frame`.
    /// - `f64` - Timeline timestamp in seconds.
    /// - `Arc<Rgba32FImage>` - Rendered linear RGBA32F frame to store.
    pub fn insert(&mut self, revision: u64, time_sec: f64, frame: Arc<Rgba32FImage>) {
        let valid_t: bool = time_sec.is_finite() && (0.0..=1.0e11).contains(&time_sec);
        if !valid_t {
            return;
        }
        if revision != self.get_cached_revision() {
            self.invalidate();
            self.set_cached_revision(revision);
        }
        let cap: usize = self.get_capacity().max(1);
        let budget: usize = self.get_max_bytes().max(1);
        let frame_bytes: usize = frame.as_raw().len() * size_of::<f32>();
        if frame_bytes > budget {
            return;
        }
        let (width, height): (u32, u32) = frame.dimensions();
        let time_us: i64 = (time_sec * RENDER_CACHE_US_SCALE).round() as i64;
        let key: (u64, i64, u32, u32) = (revision, time_us, width, height);
        if let Some(old) = self.get_mut_entries().remove(&key) {
            let old_bytes: usize = old.as_raw().len() * size_of::<f32>();
            let next_used: usize = self.get_used_bytes().saturating_sub(old_bytes);
            self.set_used_bytes(next_used);
            let order: &mut VecDeque<(u64, i64, u32, u32)> = self.get_mut_order();
            if let Some(pos) = order.iter().position(|k: &(u64, i64, u32, u32)| k == &key) {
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
        self.get_mut_order().push_back(key);
        self.get_mut_entries().insert(key, frame);
    }
}

/// Inherent implementation of [`RenderSessionAccess`].
impl<'a> RenderSessionAccess<'a> {
    /// Borrows the underlying [`VideoSession`] immutably.
    ///
    /// # Returns
    /// - `&VideoSession` - Shared session reference.
    pub(crate) fn session(&self) -> &VideoSession {
        match self {
            Self::Exclusive(s) => s,
            Self::Shared(s) => s,
        }
    }

    /// Looks up a cached decoded source frame for `(source, frame_idx, width, height)`.
    ///
    /// # Arguments
    /// - `&str` - Source media path or key.
    /// - `i64` - Discrete source frame index.
    /// - `u32` - Expected cached width (`0` for native still images).
    /// - `u32` - Expected cached height (`0` for native still images).
    ///
    /// # Returns
    /// - `Option<Arc<Rgba32FImage>>` - Shared cached frame on hit.
    pub(crate) fn get_source_frame(
        &mut self,
        source: &str,
        frame_idx: i64,
        width: u32,
        height: u32,
    ) -> Option<Arc<Rgba32FImage>> {
        match self {
            Self::Exclusive(s) => s
                .get_mut_frame_cache()
                .get(source, frame_idx, width, height),
            Self::Shared(s) => {
                let mut guard: MutexGuard<'_, FrameCache> = s
                    .get_concurrent_frame_cache()
                    .lock()
                    .unwrap_or_else(|e: PoisonError<MutexGuard<'_, FrameCache>>| e.into_inner());
                guard.get(source, frame_idx, width, height)
            }
        }
    }

    /// Stores a decoded source frame under its image dimensions.
    ///
    /// # Arguments
    /// - `String` - Source key.
    /// - `i64` - Discrete source frame index.
    /// - `Arc<Rgba32FImage>` - Shared decoded linear frame.
    pub(crate) fn insert_source_frame(
        &mut self,
        source: String,
        frame_idx: i64,
        frame: Arc<Rgba32FImage>,
    ) {
        match self {
            Self::Exclusive(s) => s.get_mut_frame_cache().insert(source, frame_idx, frame),
            Self::Shared(s) => {
                let mut guard: MutexGuard<'_, FrameCache> = s
                    .get_concurrent_frame_cache()
                    .lock()
                    .unwrap_or_else(|e: PoisonError<MutexGuard<'_, FrameCache>>| e.into_inner());
                guard.insert(source, frame_idx, frame);
            }
        }
    }

    /// Stores a decoded source frame under explicit dimension keys.
    ///
    /// # Arguments
    /// - `String` - Source key.
    /// - `i64` - Discrete source frame index.
    /// - `u32` - Key width (`0` for native still images).
    /// - `u32` - Key height (`0` for native still images).
    /// - `Arc<Rgba32FImage>` - Shared decoded linear frame.
    pub(crate) fn insert_source_frame_with_dims(
        &mut self,
        source: String,
        frame_idx: i64,
        width: u32,
        height: u32,
        frame: Arc<Rgba32FImage>,
    ) {
        match self {
            Self::Exclusive(s) => s
                .get_mut_frame_cache()
                .insert_with_dims(source, frame_idx, width, height, frame),
            Self::Shared(s) => {
                let mut guard: MutexGuard<'_, FrameCache> = s
                    .get_concurrent_frame_cache()
                    .lock()
                    .unwrap_or_else(|e: PoisonError<MutexGuard<'_, FrameCache>>| e.into_inner());
                guard.insert_with_dims(source, frame_idx, width, height, frame);
            }
        }
    }

    /// Resolves and caches a parsed 3D `.cube` LUT on either the exclusive or concurrent session LUT cache.
    ///
    /// # Arguments
    /// - `Option<&str>` - Optional inline `.cube` text.
    ///
    /// # Returns
    /// - `Option<Arc<CubeLut>>` - Parsed shared 3D LUT when valid.
    pub(crate) fn resolve_lut(&mut self, cube_text: Option<&str>) -> Option<Arc<CubeLut>> {
        let text: &str = cube_text?;
        match self {
            Self::Exclusive(s) => {
                if let Some(cached) = s.get_lut_cache().get(text) {
                    return Some(Arc::clone(cached));
                }
                let parsed: Arc<CubeLut> = Arc::new(CubeLut::parse_cube(text).ok()?);
                let cache: &mut BTreeMap<String, Arc<CubeLut>> = s.get_mut_lut_cache();
                if cache.len() >= MAX_LUT_CACHE_ENTRIES
                    && let Some(first_key) = cache.keys().next().cloned()
                {
                    cache.remove(&first_key);
                }
                cache.insert(text.to_string(), Arc::clone(&parsed));
                Some(parsed)
            }
            Self::Shared(s) => {
                if let Some(cached) = s.get_lut_cache().get(text) {
                    return Some(Arc::clone(cached));
                }
                {
                    let guard: MutexGuard<'_, BTreeMap<String, Arc<CubeLut>>> =
                        s.get_concurrent_lut_cache().lock().unwrap_or_else(
                            |e: PoisonError<MutexGuard<'_, BTreeMap<String, Arc<CubeLut>>>>| {
                                e.into_inner()
                            },
                        );
                    if let Some(cached) = guard.get(text) {
                        return Some(Arc::clone(cached));
                    }
                }
                let parsed: Arc<CubeLut> = Arc::new(CubeLut::parse_cube(text).ok()?);
                let mut guard: MutexGuard<'_, BTreeMap<String, Arc<CubeLut>>> =
                    s.get_concurrent_lut_cache().lock().unwrap_or_else(
                        |e: PoisonError<MutexGuard<'_, BTreeMap<String, Arc<CubeLut>>>>| {
                            e.into_inner()
                        },
                    );
                if guard.len() >= MAX_LUT_CACHE_ENTRIES
                    && let Some(first_key) = guard.keys().next().cloned()
                {
                    guard.remove(&first_key);
                }
                guard.insert(text.to_string(), Arc::clone(&parsed));
                Some(parsed)
            }
        }
    }
}
