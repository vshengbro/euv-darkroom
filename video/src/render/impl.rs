use super::*;

/// Inherent implementation of [`FrameCache`].
impl FrameCache {
    /// Creates an empty frame cache with the given capacity.
    ///
    /// # Arguments
    /// - `usize` - Maximum cached frame count (minimum 1).
    ///
    /// # Returns
    /// `Self` - Empty LRU frame cache.
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity: capacity.max(1),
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

    /// Empties all cached frames.
    pub fn clear(&mut self) {
        self.get_mut_entries().clear();
        self.get_mut_order().clear();
    }

    /// Looks up a cached frame and refreshes its LRU recency.
    ///
    /// # Arguments
    /// - `&str` - Source key.
    /// - `i64` - Discrete frame index.
    ///
    /// # Returns
    /// `Option<Arc<Rgba32FImage>>` - Shared handle to the cached frame if present.
    pub fn get(&mut self, source: &str, frame_idx: i64) -> Option<Arc<Rgba32FImage>> {
        let key: (String, i64) = (source.to_string(), frame_idx);
        let found: Option<Arc<Rgba32FImage>> = self.get_entries().get(&key).cloned();
        if found.is_some() {
            let order: &mut VecDeque<(String, i64)> = self.get_mut_order();
            if let Some(pos) = order.iter().position(|k: &(String, i64)| k == &key) {
                order.remove(pos);
            }
            order.push_back(key);
        }
        found
    }

    /// Inserts a decoded frame, evicting the least recently used entry if full.
    ///
    /// # Arguments
    /// - `String` - Source key.
    /// - `i64` - Discrete frame index.
    /// - `Arc<Rgba32FImage>` - Shared linear frame to store.
    pub fn insert(&mut self, source: String, frame_idx: i64, frame: Arc<Rgba32FImage>) {
        let cap: usize = self.get_capacity();
        let key: (String, i64) = (source, frame_idx);
        if self.get_entries().contains_key(&key) {
            self.get_mut_entries().insert(key.clone(), frame);
            let order: &mut VecDeque<(String, i64)> = self.get_mut_order();
            if let Some(pos) = order.iter().position(|k: &(String, i64)| k == &key) {
                order.remove(pos);
            }
            order.push_back(key);
            return;
        }
        while self.get_entries().len() >= cap {
            if let Some(oldest) = self.get_mut_order().pop_front() {
                self.get_mut_entries().remove(&oldest);
            } else {
                break;
            }
        }
        self.get_mut_order().push_back(key.clone());
        self.get_mut_entries().insert(key, frame);
    }
}
