use super::*;

impl BuildHasher for OwnerHashBuilder {
    type Hasher = OwnerHasher;

    /// Builds a fresh SplitMix64 hasher for `u64` owner identifiers.
    ///
    /// # Returns
    ///
    /// - `Self::Hasher` - Newly initialized [`OwnerHasher`].
    fn build_hasher(&self) -> Self::Hasher {
        OwnerHasher { state: 0 }
    }
}

impl Hasher for OwnerHasher {
    /// Finalizes the SplitMix64 avalanche mix and returns the 64-bit hash digest.
    ///
    /// # Returns
    ///
    /// - `u64` - Finalized 64-bit hash value.
    fn finish(&self) -> u64 {
        let mut x: u64 = self.get_state();
        x = (x ^ (x >> 30)).wrapping_mul(OWNER_MIX_MUL_A);
        x = (x ^ (x >> 27)).wrapping_mul(OWNER_MIX_MUL_B);
        x ^ (x >> 31)
    }

    /// Mixes an arbitrary byte slice into the running hash state.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Input byte slice to hash.
    fn write(&mut self, bytes: &[u8]) {
        let mut h: u64 = self.get_state();
        for &b in bytes {
            h = h.rotate_left(5) ^ u64::from(b);
            h = h.wrapping_mul(OWNER_MIX_MUL_B);
        }
        self.set_state(h);
    }

    /// Mixes a 64-bit unsigned integer directly into the running hash state.
    ///
    /// # Arguments
    ///
    /// - `u64` - Integer key component to absorb.
    fn write_u64(&mut self, value: u64) {
        self.set_state(self.get_state().wrapping_add(value));
    }
}

impl PaddedAtomicU64 {
    /// Creates a new cache-line padded atomic 64-bit unsigned counter initialized to `initial`.
    ///
    /// # Arguments
    ///
    /// - `u64` - Initial counter value.
    ///
    /// # Returns
    ///
    /// - `Self` - Initialized cache-line aligned counter.
    pub(crate) fn new(initial: u64) -> Self {
        Self {
            value: AtomicU64::new(initial),
        }
    }
}

impl PaddedAtomicUsize {
    /// Creates a new cache-line padded atomic pointer-sized counter initialized to `initial`.
    ///
    /// # Arguments
    ///
    /// - `usize` - Initial counter value.
    ///
    /// # Returns
    ///
    /// - `Self` - Initialized cache-line aligned counter.
    pub(crate) fn new(initial: usize) -> Self {
        Self {
            value: AtomicUsize::new(initial),
        }
    }
}

impl OwnerEntry {
    /// Creates a zero-byte owner tracking record.
    ///
    /// # Returns
    ///
    /// - `Self` - Initialized per-owner tracking record.
    pub(crate) fn new() -> Self {
        Self {
            bytes: PaddedAtomicU64::new(0),
        }
    }

    /// Publishes the owner's exact resident byte count using a single-writer release store.
    ///
    /// # Arguments
    ///
    /// - `u64` - Exact resident byte count currently stored in the owner's shard.
    pub(crate) fn store_bytes(&self, bytes: u64) {
        self.get_bytes()
            .get_value()
            .store(bytes, atomic::Ordering::Release);
    }
}

impl<K, V> CacheNode<K, V> {
    /// Creates an unlinked arena node for `(owner_id, key, value, bytes, clock)`.
    ///
    /// # Arguments
    ///
    /// - `u64` - Owning project or session identifier.
    /// - `Arc<K>` - Shared key handle.
    /// - `V` - Cached value payload.
    /// - `u64` - Accounted entry byte size.
    /// - `u64` - Initial coarse access timestamp.
    ///
    /// # Returns
    ///
    /// - `Self` - Detached cache node ready for list insertion.
    pub(crate) fn new(owner_id: u64, key: Arc<K>, value: V, bytes: u64, clock: u64) -> Self {
        Self {
            owner_id,
            key,
            value,
            bytes,
            clock,
            global_prev: LRU_NONE,
            global_next: LRU_NONE,
            owner_prev: LRU_NONE,
            owner_next: LRU_NONE,
        }
    }

    /// Consumes this node and returns its owned value payload.
    ///
    /// # Returns
    ///
    /// - `V` - Stored payload value.
    pub(crate) fn into_value(self) -> V {
        let Self { value, .. } = self;
        value
    }
}

impl<K> OwnerShardState<K> {
    /// Creates an empty per-owner state record inside its dedicated cache shard.
    ///
    /// # Arguments
    ///
    /// - `Arc<OwnerEntry>` - Shared atomic accounting record for this owner.
    ///
    /// # Returns
    ///
    /// - `Self` - Empty owner shard state.
    pub(crate) fn new(entry: Arc<OwnerEntry>) -> Self {
        Self {
            entries: HashMap::new(),
            head: LRU_NONE,
            tail: LRU_NONE,
            bytes: 0,
            entry,
        }
    }
    /// Unlinks `slot` from this owner's intrusive LRU list without any hash-map lookups.
    ///
    /// # Arguments
    ///
    /// - `&mut ShardSlotArena<K, V>` - Mutable shard node arena.
    /// - `usize` - Arena slot index to unlink.
    pub(crate) fn unlink_slot<V>(&mut self, slots: &mut ShardSlotArena<K, V>, slot: usize) {
        let (prev, next): (usize, usize) = match slots.get(slot) {
            Some(Some(node)) => (node.get_owner_prev(), node.get_owner_next()),
            _ => return,
        };
        if prev != LRU_NONE {
            if let Some(Some(prev_node)) = slots.get_mut(prev) {
                prev_node.set_owner_next(next);
            }
        } else {
            self.set_head(next);
        }
        if next != LRU_NONE {
            if let Some(Some(next_node)) = slots.get_mut(next) {
                next_node.set_owner_prev(prev);
            }
        } else {
            self.set_tail(prev);
        }
        if let Some(Some(node)) = slots.get_mut(slot) {
            node.set_owner_prev(LRU_NONE);
            node.set_owner_next(LRU_NONE);
        }
    }

    /// Inserts `slot` at this owner's MRU head without any hash-map lookups.
    ///
    /// # Arguments
    ///
    /// - `&mut ShardSlotArena<K, V>` - Mutable shard node arena.
    /// - `usize` - Arena slot index to insert at head.
    pub(crate) fn push_front_slot<V>(&mut self, slots: &mut ShardSlotArena<K, V>, slot: usize) {
        let old_head: usize = self.get_head();
        if let Some(Some(node)) = slots.get_mut(slot) {
            node.set_owner_prev(LRU_NONE);
            node.set_owner_next(old_head);
        }
        if old_head != LRU_NONE {
            if let Some(Some(head_node)) = slots.get_mut(old_head) {
                head_node.set_owner_prev(slot);
            }
        } else {
            self.set_tail(slot);
        }
        self.set_head(slot);
    }

    /// Promotes `slot` to this owner's MRU head in O(1) with zero hash-map lookups.
    ///
    /// # Arguments
    ///
    /// - `&mut ShardSlotArena<K, V>` - Mutable shard node arena.
    /// - `usize` - Arena slot index to promote.
    pub(crate) fn touch_slot_in_arena<V>(&mut self, slots: &mut ShardSlotArena<K, V>, slot: usize) {
        if self.get_head() != slot {
            self.unlink_slot(slots, slot);
            self.push_front_slot(slots, slot);
        }
    }
}

impl<K, V> CacheShard<K, V>
where
    K: Eq + Hash,
{
    /// Returns disjoint mutable references to the shard arena and per-owner table.
    ///
    /// # Returns
    ///
    /// - `(&mut ShardSlotArena<K, V>, &mut OwnerStateMap<K>)` - Disjoint arena and owner map references.
    pub(crate) fn get_mut_slots_and_owners(
        &mut self,
    ) -> (&mut ShardSlotArena<K, V>, &mut OwnerStateMap<K>) {
        (&mut self.slots, &mut self.owners)
    }

    /// Creates an empty shard arena with no resident entries.
    ///
    /// # Returns
    ///
    /// - `Self` - Empty cache shard.
    pub(crate) fn new() -> Self {
        Self {
            slots: Vec::new(),
            free_slots: Vec::new(),
            owners: HashMap::with_hasher(OwnerHashBuilder),
            global_head: LRU_NONE,
            global_tail: LRU_NONE,
            live_count: 0,
            insert_ticks: 0,
        }
    }

    /// Advances the shard-local insert counter and returns `true` when global clock should tick.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` every 32nd new insertion in this shard.
    pub(crate) fn next_insert_should_tick_clock(&mut self) -> bool {
        let next: u64 = self.get_insert_ticks().wrapping_add(1);
        self.set_insert_ticks(next);
        (next & 31) == 1
    }

    /// Returns the clock stored on the shard-wide LRU tail, or `EMPTY_TAIL_CLOCK` if empty.
    ///
    /// # Returns
    ///
    /// - `u64` - Oldest access clock in this shard.
    pub(crate) fn current_global_tail_clock(&self) -> u64 {
        let tail: usize = self.get_global_tail();
        if tail == LRU_NONE {
            return EMPTY_TAIL_CLOCK;
        }
        match self.get_slots().get(tail) {
            Some(Some(node)) => node.get_clock(),
            _ => EMPTY_TAIL_CLOCK,
        }
    }

    /// Unlinks `slot` from the shard-wide intrusive LRU doubly-linked list.
    ///
    /// # Arguments
    ///
    /// - `usize` - Arena slot index to unlink.
    pub(crate) fn unlink_global(&mut self, slot: usize) {
        let (prev, next): (usize, usize) = match self.get_slots().get(slot) {
            Some(Some(node)) => (node.get_global_prev(), node.get_global_next()),
            _ => return,
        };
        if prev != LRU_NONE {
            if let Some(Some(prev_node)) = self.get_mut_slots().get_mut(prev) {
                prev_node.set_global_next(next);
            }
        } else {
            self.set_global_head(next);
        }
        if next != LRU_NONE {
            if let Some(Some(next_node)) = self.get_mut_slots().get_mut(next) {
                next_node.set_global_prev(prev);
            }
        } else {
            self.set_global_tail(prev);
        }
        if let Some(Some(node)) = self.get_mut_slots().get_mut(slot) {
            node.set_global_prev(LRU_NONE);
            node.set_global_next(LRU_NONE);
        }
    }

    /// Inserts `slot` at the MRU head of the shard-wide intrusive LRU doubly-linked list.
    ///
    /// # Arguments
    ///
    /// - `usize` - Arena slot index to place at the MRU head.
    pub(crate) fn push_front_global(&mut self, slot: usize) {
        let old_head: usize = self.get_global_head();
        if let Some(Some(node)) = self.get_mut_slots().get_mut(slot) {
            node.set_global_prev(LRU_NONE);
            node.set_global_next(old_head);
        }
        if old_head != LRU_NONE {
            if let Some(Some(head_node)) = self.get_mut_slots().get_mut(old_head) {
                head_node.set_global_prev(slot);
            }
        } else {
            self.set_global_tail(slot);
        }
        self.set_global_head(slot);
    }

    /// Promotes `slot` to the MRU head of both lists using a single owner-map lookup.
    ///
    /// # Arguments
    ///
    /// - `u64` - Owning project identifier.
    /// - `usize` - Arena slot index to promote.
    /// - `u64` - Updated coarse access timestamp.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when the shard-wide LRU tail moved and needs republishing.
    pub(crate) fn touch_slot(&mut self, owner_id: u64, slot: usize, clock: u64) -> bool {
        let old_global_tail: usize = self.get_global_tail();
        if let Some(Some(node)) = self.get_mut_slots().get_mut(slot) {
            node.set_clock(clock);
        }
        if self.get_global_head() != slot {
            self.unlink_global(slot);
            self.push_front_global(slot);
        }
        let (slots, owners): (&mut ShardSlotArena<K, V>, &mut OwnerStateMap<K>) =
            self.get_mut_slots_and_owners();
        if let Some(owner_state) = owners.get_mut(&owner_id) {
            owner_state.touch_slot_in_arena(slots, slot);
        }
        self.get_global_tail() != old_global_tail || old_global_tail == slot
    }

    /// Looks up `(owner_id, key)`, promotes hits to both MRU heads in a single owner lookup, and returns `(value, tail_changed)`.
    ///
    /// # Arguments
    ///
    /// - `u64` - Owning project identifier.
    /// - `&K` - Cache lookup key.
    /// - `u64` - Coarse access timestamp for hits.
    ///
    /// # Returns
    ///
    /// - `Option<(V, bool)>` - Cloned value and whether `global_tail` changed, or `None` on miss.
    pub(crate) fn get_and_touch(&mut self, owner_id: u64, key: &K, clock: u64) -> Option<(V, bool)>
    where
        V: Clone,
    {
        let (slots, owners): (&mut ShardSlotArena<K, V>, &mut OwnerStateMap<K>) =
            self.get_mut_slots_and_owners();
        let owner_state: &mut OwnerShardState<K> = owners.get_mut(&owner_id)?;
        let slot: usize = *owner_state.get_entries().get(key)?;
        owner_state.touch_slot_in_arena(slots, slot);
        let value: V = match slots.get_mut(slot) {
            Some(Some(node)) => {
                node.set_clock(clock);
                node.get_value().clone()
            }
            _ => return None,
        };
        let old_global_tail: usize = self.get_global_tail();
        if self.get_global_head() != slot {
            self.unlink_global(slot);
            self.push_front_global(slot);
        }
        let tail_changed: bool =
            self.get_global_tail() != old_global_tail || old_global_tail == slot;
        Some((value, tail_changed))
    }

    /// Allocates an arena slot, inserts a new entry at both MRU heads, and publishes `owner_entry.bytes`.
    ///
    /// # Arguments
    ///
    /// - `u64` - Owning project identifier.
    /// - `K` - Lookup key.
    /// - `V` - Cached value payload.
    /// - `u64` - Accounted entry byte size.
    /// - `u64` - Coarse access timestamp.
    /// - `Option<Arc<OwnerEntry>>` - Owner record when creating a new `OwnerShardState`.
    pub(crate) fn insert_new_entry(
        &mut self,
        owner_id: u64,
        key: K,
        value: V,
        bytes: u64,
        clock: u64,
        owner_entry: Option<Arc<OwnerEntry>>,
    ) {
        let key_arc: Arc<K> = Arc::new(key);
        let node: CacheNode<K, V> =
            CacheNode::new(owner_id, Arc::clone(&key_arc), value, bytes, clock);
        let slot: usize = match self.get_mut_free_slots().pop() {
            Some(reused) => {
                if let Some(cell) = self.get_mut_slots().get_mut(reused) {
                    *cell = Some(node);
                }
                reused
            }
            None => {
                let next_idx: usize = self.get_slots().len();
                self.get_mut_slots().push(Some(node));
                next_idx
            }
        };
        let (slots, owners): (&mut ShardSlotArena<K, V>, &mut OwnerStateMap<K>) =
            self.get_mut_slots_and_owners();
        if let Some(owner_state) = owners.get_mut(&owner_id) {
            owner_state.get_mut_entries().insert(key_arc, slot);
            let updated_bytes: u64 = owner_state.get_bytes().saturating_add(bytes);
            owner_state.set_bytes(updated_bytes);
            owner_state.get_entry().store_bytes(updated_bytes);
            owner_state.push_front_slot(slots, slot);
        } else if let Some(entry) = owner_entry {
            let mut created: OwnerShardState<K> = OwnerShardState::new(entry);
            created.get_mut_entries().insert(key_arc, slot);
            created.set_bytes(bytes);
            created.get_entry().store_bytes(bytes);
            created.push_front_slot(slots, slot);
            owners.insert(owner_id, created);
        }
        self.push_front_global(slot);
        let next_count: usize = self.get_live_count().saturating_add(1);
        self.set_live_count(next_count);
    }

    /// Removes `slot` from all shard structures, updates `owner_entry.bytes`, and returns `(bytes, emptied_owner, value)`.
    ///
    /// # Arguments
    ///
    /// - `usize` - Arena slot index to remove.
    ///
    /// # Returns
    ///
    /// - `Option<(u64, Option<u64>, V)>` - Removed byte count, emptied owner ID if last entry, and payload.
    pub(crate) fn remove_slot(&mut self, slot: usize) -> Option<(u64, Option<u64>, V)> {
        let (owner_id, key_arc, bytes): (u64, Arc<K>, u64) = match self.get_slots().get(slot) {
            Some(Some(node)) => (
                node.get_owner_id(),
                Arc::clone(node.get_key()),
                node.get_bytes(),
            ),
            _ => return None,
        };
        self.unlink_global(slot);
        let mut owner_empty: bool = false;
        let removed_node: CacheNode<K, V> = {
            let (slots, owners): (&mut ShardSlotArena<K, V>, &mut OwnerStateMap<K>) =
                self.get_mut_slots_and_owners();
            if let Some(owner_state) = owners.get_mut(&owner_id) {
                owner_state.unlink_slot(slots, slot);
                owner_state.get_mut_entries().remove(&key_arc);
                let remaining_bytes: u64 = owner_state.get_bytes().saturating_sub(bytes);
                owner_state.set_bytes(remaining_bytes);
                owner_state.get_entry().store_bytes(remaining_bytes);
                owner_empty = owner_state.get_entries().is_empty();
            }
            if owner_empty {
                owners.remove(&owner_id);
            }
            slots.get_mut(slot)?.take()?
        };
        self.get_mut_free_slots().push(slot);
        let next_count: usize = self.get_live_count().saturating_sub(1);
        self.set_live_count(next_count);
        let emptied_owner: Option<u64> = if owner_empty { Some(owner_id) } else { None };
        Some((bytes, emptied_owner, removed_node.into_value()))
    }

    /// Evicts `owner_id`'s LRU entries inside this shard until adding `needed_bytes` fits `max_owner`.
    ///
    /// # Arguments
    ///
    /// - `u64` - Owning project identifier.
    /// - `u64` - Additional bytes required by the pending insert or growth.
    /// - `u64` - Effective per-owner byte ceiling.
    /// - `usize` - Optional slot index to never evict (`LRU_NONE` when inserting a new key).
    ///
    /// # Returns
    ///
    /// - `(u64, u64)` - Tuple `(evicted_bytes, eviction_count)` reclaimed from `owner_id`.
    pub(crate) fn evict_owner_until_fits(
        &mut self,
        owner_id: u64,
        needed_bytes: u64,
        max_owner: u64,
        protected_slot: usize,
    ) -> (u64, u64) {
        let mut evicted_bytes: u64 = 0;
        let mut eviction_count: u64 = 0;
        while let Some(owner_state) = self.get_owners().get(&owner_id) {
            let (cur_bytes, tail_slot): (u64, usize) =
                (owner_state.get_bytes(), owner_state.get_tail());
            let fits: bool = cur_bytes
                .checked_add(needed_bytes)
                .is_some_and(|sum: u64| sum <= max_owner);
            if fits || tail_slot == LRU_NONE || tail_slot == protected_slot {
                break;
            }
            if let Some((freed, _emptied, _val)) = self.remove_slot(tail_slot) {
                evicted_bytes = evicted_bytes.saturating_add(freed);
                eviction_count = eviction_count.saturating_add(1);
            } else {
                break;
            }
        }
        (evicted_bytes, eviction_count)
    }

    /// Removes all entries belonging to `owner_id` inside this shard in O(k) time.
    ///
    /// # Arguments
    ///
    /// - `u64` - Owning project identifier to purge.
    ///
    /// # Returns
    ///
    /// - `(usize, u64)` - Purged entry count and exact freed bytes.
    pub(crate) fn purge_owner(&mut self, owner_id: u64) -> (usize, u64) {
        let mut cursor: usize = match self.get_owners().get(&owner_id) {
            Some(owner_state) => owner_state.get_head(),
            None => return (0, 0),
        };
        let mut removed_count: usize = 0;
        let mut freed_bytes: u64 = 0;
        while cursor != LRU_NONE {
            let (next_owner, bytes): (usize, u64) = match self.get_slots().get(cursor) {
                Some(Some(node)) => (node.get_owner_next(), node.get_bytes()),
                _ => break,
            };
            self.unlink_global(cursor);
            if let Some(cell) = self.get_mut_slots().get_mut(cursor) {
                *cell = None;
            }
            self.get_mut_free_slots().push(cursor);
            removed_count = removed_count.saturating_add(1);
            freed_bytes = freed_bytes.saturating_add(bytes);
            cursor = next_owner;
        }
        let next_live: usize = self.get_live_count().saturating_sub(removed_count);
        self.set_live_count(next_live);
        if let Some(removed_owner) = self.get_mut_owners().remove(&owner_id) {
            removed_owner.get_entry().store_bytes(0);
        }
        (removed_count, freed_bytes)
    }

    /// Drains all entries from this shard, zeroes each owner's published bytes, and returns total freed bytes.
    ///
    /// # Returns
    ///
    /// - `u64` - Exact sum of freed bytes drained from this shard.
    pub(crate) fn clear_all(&mut self) -> u64 {
        let mut total_freed: u64 = 0;
        for (_, owner_state) in self.get_mut_owners().drain() {
            total_freed = total_freed.saturating_add(owner_state.get_bytes());
            owner_state.get_entry().store_bytes(0);
        }
        self.get_mut_slots().clear();
        self.get_mut_free_slots().clear();
        self.set_global_head(LRU_NONE);
        self.set_global_tail(LRU_NONE);
        self.set_live_count(0);
        total_freed
    }
}

impl<K, V> CacheShardSlot<K, V>
where
    K: Eq + Hash,
{
    /// Creates an empty cache-line aligned shard slot with zeroed telemetry.
    ///
    /// # Returns
    ///
    /// - `Self` - Initialized shard slot.
    pub(crate) fn new() -> Self {
        Self {
            state: Mutex::new(CacheShard::new()),
            hits: AtomicU64::new(0),
            misses: AtomicU64::new(0),
            evictions: AtomicU64::new(0),
            entry_count: AtomicUsize::new(0),
            global_tail_clock: AtomicU64::new(EMPTY_TAIL_CLOCK),
        }
    }

    /// Synchronizes lock-free `entry_count` and `global_tail_clock` from a locked shard.
    ///
    /// # Arguments
    ///
    /// - `&CacheShard<K, V>` - Locked shard state to publish.
    pub(crate) fn sync_published_meta(&self, shard: &CacheShard<K, V>) {
        self.get_entry_count()
            .store(shard.get_live_count(), atomic::Ordering::Release);
        self.get_global_tail_clock()
            .store(shard.current_global_tail_clock(), atomic::Ordering::Relaxed);
    }
}

impl<'a> GlobalByteLease<'a> {
    /// Creates an active panic-safe reservation lease over `global_used`.
    ///
    /// # Arguments
    ///
    /// - `&'a AtomicU64` - Cache global byte counter.
    /// - `u64` - Reserved byte count owned by this lease.
    ///
    /// # Returns
    ///
    /// - `Self` - Active RAII lease.
    pub(crate) fn new(global_used: &'a AtomicU64, reserved: u64) -> Self {
        Self {
            global_used,
            reserved,
        }
    }

    /// Disarms the lease once ownership of the reserved bytes transfers to a resident shard node.
    pub(crate) fn disarm(&mut self) {
        self.set_reserved(0);
    }
}

impl Drop for GlobalByteLease<'_> {
    /// Releases any still-reserved global bytes back to the cache when dropped without disarming.
    fn drop(&mut self) {
        let pending: u64 = self.get_reserved();
        if pending > 0 {
            let _global: u64 = atomic_sub_clamped(self.get_global_used(), pending);
            self.set_reserved(0);
        }
    }
}

impl CacheStats {
    /// Computes the observed cache hit ratio in `[0.0, 1.0]`, returning `0.0` with zero lookups.
    ///
    /// # Returns
    ///
    /// - `f64` - Ratio `hits / (hits + misses)` or `0.0` when no lookups occurred.
    #[must_use]
    pub fn hit_rate(&self) -> f64 {
        let total: u64 = self.get_hits().saturating_add(self.get_misses());
        if total == 0 {
            return 0.0;
        }
        (self.get_hits() as f64 / total as f64).clamp(0.0, 1.0)
    }
}

impl<K, V> Debug for ShardedOwnerCache<K, V>
where
    K: Eq + Hash,
{
    /// Formats a summary of cache limits, live usage, and shard count for debugging.
    ///
    /// # Arguments
    ///
    /// - `&mut Formatter<'_>` - Output formatter.
    ///
    /// # Returns
    ///
    /// - `fmt::Result` - Formatting status result.
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.debug_struct("ShardedOwnerCache")
            .field("max_total_bytes", &self.max_total_bytes)
            .field("max_owner_bytes", &self.max_owner_bytes)
            .field(
                "used_bytes",
                &self.used_bytes.value.load(atomic::Ordering::Relaxed),
            )
            .field("shard_count", &SHARD_COUNT)
            .finish()
    }
}

impl<K, V> ShardedOwnerCache<K, V>
where
    K: Eq + Hash,
{
    /// Creates a 16-way sharded bounded LRU cache with global and per-owner byte caps.
    ///
    /// # Arguments
    ///
    /// - `u64` - Global byte capacity ceiling across all owners.
    /// - `u64` - Per-owner byte quota ceiling (clamped to `max_total_bytes`).
    ///
    /// # Returns
    ///
    /// - `Self` - Empty 16-shard cache ready for concurrent access.
    #[must_use]
    pub fn new(max_total_bytes: u64, max_owner_bytes: u64) -> Self {
        let effective_owner_cap: u64 = max_owner_bytes.min(max_total_bytes);
        let shards: Box<[CacheShardSlot<K, V>; SHARD_COUNT]> =
            Box::new(array::from_fn(|_: usize| CacheShardSlot::new()));
        let owner_tables: [RwLock<HashMap<u64, Arc<OwnerEntry>, OwnerHashBuilder>>; SHARD_COUNT] =
            array::from_fn(|_: usize| RwLock::new(HashMap::with_hasher(OwnerHashBuilder)));
        Self {
            max_total_bytes,
            max_owner_bytes: effective_owner_cap,
            used_bytes: PaddedAtomicU64::new(0),
            clock: PaddedAtomicU64::new(0),
            shards,
            owner_tables,
        }
    }

    /// Returns the fixed shard stripe count (`16`).
    ///
    /// # Returns
    ///
    /// - `usize` - Number of independent lock stripes.
    #[must_use]
    pub fn shard_count(&self) -> usize {
        SHARD_COUNT
    }

    /// Returns the configured global byte ceiling across all owners.
    ///
    /// # Returns
    ///
    /// - `u64` - Maximum total bytes retained in the cache.
    #[must_use]
    pub fn max_total_bytes(&self) -> u64 {
        self.get_max_total_bytes()
    }

    /// Returns the effective fair per-owner byte quota ceiling.
    ///
    /// # Returns
    ///
    /// - `u64` - Maximum bytes retained for any single owner.
    #[must_use]
    pub fn max_owner_bytes(&self) -> u64 {
        self.get_max_owner_bytes()
    }

    /// Returns the lock-free sum of cache hits across all 16 shards.
    ///
    /// # Returns
    ///
    /// - `u64` - Cumulative cache hit count.
    #[must_use]
    pub fn hits(&self) -> u64 {
        self.get_shards()
            .iter()
            .map(|slot: &CacheShardSlot<K, V>| slot.get_hits().load(atomic::Ordering::Relaxed))
            .sum()
    }

    /// Returns the lock-free sum of cache misses across all 16 shards.
    ///
    /// # Returns
    ///
    /// - `u64` - Cumulative cache miss count.
    #[must_use]
    pub fn misses(&self) -> u64 {
        self.get_shards()
            .iter()
            .map(|slot: &CacheShardSlot<K, V>| slot.get_misses().load(atomic::Ordering::Relaxed))
            .sum()
    }

    /// Returns the lock-free sum of capacity and quota LRU evictions across all 16 shards.
    ///
    /// # Returns
    ///
    /// - `u64` - Cumulative LRU eviction count.
    #[must_use]
    pub fn evictions(&self) -> u64 {
        self.get_shards()
            .iter()
            .map(|slot: &CacheShardSlot<K, V>| slot.get_evictions().load(atomic::Ordering::Relaxed))
            .sum()
    }

    /// Returns the exact lock-free total bytes currently accounted across all shards.
    ///
    /// # Returns
    ///
    /// - `u64` - Current total byte usage.
    #[must_use]
    pub fn used_bytes(&self) -> u64 {
        self.get_used_bytes()
            .get_value()
            .load(atomic::Ordering::Acquire)
    }

    /// Returns the lock-free total number of live cached entries across all 16 shards.
    ///
    /// # Returns
    ///
    /// - `usize` - Total resident entry count.
    #[must_use]
    pub fn len(&self) -> usize {
        self.get_shards()
            .iter()
            .map(|slot: &CacheShardSlot<K, V>| {
                slot.get_entry_count().load(atomic::Ordering::Acquire)
            })
            .sum()
    }

    /// Returns `true` when the cache currently stores zero entries.
    ///
    /// # Returns
    ///
    /// - `bool` - Whether `self.len() == 0`.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Returns the exact byte footprint currently cached for `owner_id`.
    ///
    /// # Arguments
    ///
    /// - `u64` - Owning project or session identifier.
    ///
    /// # Returns
    ///
    /// - `u64` - Current cached bytes owned by `owner_id`.
    #[must_use]
    pub fn owner_bytes(&self, owner_id: u64) -> u64 {
        let stripe: usize = owner_shard_index(owner_id);
        let guard: RwLockReadGuard<'_, HashMap<u64, Arc<OwnerEntry>, OwnerHashBuilder>> =
            read_rwlock(&self.get_owner_tables()[stripe]);
        match guard.get(&owner_id) {
            Some(entry) => entry
                .get_bytes()
                .get_value()
                .load(atomic::Ordering::Acquire),
            None => 0,
        }
    }

    /// Returns the resident entry count belonging to `owner_id`.
    ///
    /// # Arguments
    ///
    /// - `u64` - Owning project or session identifier.
    ///
    /// # Returns
    ///
    /// - `usize` - Live entry count owned by `owner_id`.
    #[must_use]
    pub fn owner_entry_count(&self, owner_id: u64) -> usize {
        let shard_idx: usize = owner_shard_index(owner_id);
        let shard: MutexGuard<'_, CacheShard<K, V>> =
            lock_mutex(self.get_shards()[shard_idx].get_state());
        shard
            .get_owners()
            .get(&owner_id)
            .map_or(0, |owner_state: &OwnerShardState<K>| {
                owner_state.get_entries().len()
            })
    }

    /// Returns the number of distinct owners currently holding non-zero cached bytes.
    ///
    /// # Returns
    ///
    /// - `usize` - Active owner count with `owner_bytes > 0`.
    #[must_use]
    pub fn active_owner_count(&self) -> usize {
        let mut active: usize = 0;
        for table in self.get_owner_tables().iter() {
            let guard: RwLockReadGuard<'_, HashMap<u64, Arc<OwnerEntry>, OwnerHashBuilder>> =
                read_rwlock(table);
            for entry in guard.values() {
                if entry
                    .get_bytes()
                    .get_value()
                    .load(atomic::Ordering::Acquire)
                    > 0
                {
                    active = active.saturating_add(1);
                }
            }
        }
        active
    }

    /// Returns a point-in-time snapshot of all cache telemetry counters.
    ///
    /// # Returns
    ///
    /// - `CacheStats` - Aggregated hit, miss, eviction, byte, and entry counters.
    #[must_use]
    pub fn stats(&self) -> CacheStats {
        CacheStats {
            hits: self.hits(),
            misses: self.misses(),
            evictions: self.evictions(),
            used_bytes: self.used_bytes(),
            max_total_bytes: self.get_max_total_bytes(),
            max_owner_bytes: self.get_max_owner_bytes(),
            entry_count: self.len(),
            shard_count: SHARD_COUNT,
        }
    }

    /// Returns `true` if `(owner_id, key)` is currently cached without updating LRU order or stats.
    ///
    /// # Arguments
    ///
    /// - `u64` - Owning project or session identifier.
    /// - `&K` - Cache lookup key.
    ///
    /// # Returns
    ///
    /// - `bool` - Whether the entry is currently resident.
    #[must_use]
    pub fn contains_key(&self, owner_id: u64, key: &K) -> bool {
        let shard_idx: usize = owner_shard_index(owner_id);
        let shard: MutexGuard<'_, CacheShard<K, V>> =
            lock_mutex(self.get_shards()[shard_idx].get_state());
        shard
            .get_owners()
            .get(&owner_id)
            .is_some_and(|owner_state: &OwnerShardState<K>| {
                owner_state.get_entries().contains_key(key)
            })
    }

    /// Performs an O(1) sharded lookup with zero global atomic writes, promoting hits to MRU.
    ///
    /// # Arguments
    ///
    /// - `u64` - Owning project or session identifier.
    /// - `&K` - Cache lookup key.
    ///
    /// # Returns
    ///
    /// - `Option<V>` - Cloned cached value on hit, or `None` on miss.
    pub fn get(&self, owner_id: u64, key: &K) -> Option<V>
    where
        V: Clone,
    {
        let shard_idx: usize = owner_shard_index(owner_id);
        let shard_slot: &CacheShardSlot<K, V> = &self.get_shards()[shard_idx];
        let coarse_clock: u64 = self.get_clock().get_value().load(atomic::Ordering::Relaxed);
        let mut shard: MutexGuard<'_, CacheShard<K, V>> = lock_mutex(shard_slot.get_state());
        match shard.get_and_touch(owner_id, key, coarse_clock) {
            Some((value, tail_changed)) => {
                if tail_changed {
                    shard_slot
                        .get_global_tail_clock()
                        .store(shard.current_global_tail_clock(), atomic::Ordering::Relaxed);
                }
                single_writer_add(shard_slot.get_hits(), 1);
                Some(value)
            }
            None => {
                single_writer_add(shard_slot.get_misses(), 1);
                None
            }
        }
    }

    /// Inserts or updates `(owner_id, key)` with `bytes`, enforcing global and per-owner quotas.
    ///
    /// # Arguments
    ///
    /// - `u64` - Owning project or session identifier.
    /// - `K` - Cache lookup key.
    /// - `V` - Value payload to store.
    /// - `u64` - Accounted byte size of the entry.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` if cached, or `false` if rejected (e.g. `bytes > max_owner_bytes` or zero capacity).
    pub fn insert(&self, owner_id: u64, key: K, value: V, bytes: u64) -> bool {
        let max_total: u64 = self.get_max_total_bytes();
        let max_owner: u64 = self.get_max_owner_bytes();
        if max_total == 0 || max_owner == 0 || bytes > max_owner {
            let _stale: Option<V> = self.remove(owner_id, &key);
            return false;
        }
        let shard_idx: usize = owner_shard_index(owner_id);
        let shard_slot: &CacheShardSlot<K, V> = &self.get_shards()[shard_idx];
        {
            let mut shard: MutexGuard<'_, CacheShard<K, V>> = lock_mutex(shard_slot.get_state());
            let existing_slot: Option<usize> =
                shard
                    .get_owners()
                    .get(&owner_id)
                    .and_then(|owner_state: &OwnerShardState<K>| {
                        owner_state.get_entries().get(&key).copied()
                    });
            if let Some(slot) = existing_slot {
                let old_bytes: u64 = match shard.get_slots().get(slot) {
                    Some(Some(node)) => node.get_bytes(),
                    _ => 0,
                };
                let coarse_clock: u64 =
                    self.get_clock().get_value().load(atomic::Ordering::Relaxed);
                if bytes <= old_bytes {
                    let freed: u64 = old_bytes - bytes;
                    if let Some(Some(node)) = shard.get_mut_slots().get_mut(slot) {
                        node.set_value(value);
                        node.set_bytes(bytes);
                    }
                    if freed > 0 {
                        if let Some(owner_state) = shard.get_mut_owners().get_mut(&owner_id) {
                            let next_owner_bytes: u64 =
                                owner_state.get_bytes().saturating_sub(freed);
                            owner_state.set_bytes(next_owner_bytes);
                            owner_state.get_entry().store_bytes(next_owner_bytes);
                        }
                        let _global: u64 =
                            atomic_sub_clamped(self.get_used_bytes().get_value(), freed);
                    }
                    let tail_changed: bool = shard.touch_slot(owner_id, slot, coarse_clock);
                    if tail_changed {
                        shard_slot
                            .get_global_tail_clock()
                            .store(shard.current_global_tail_clock(), atomic::Ordering::Relaxed);
                    }
                    return true;
                }
                let delta: u64 = bytes - old_bytes;
                let _moved: bool = shard.touch_slot(owner_id, slot, coarse_clock);
                let (evicted_bytes, evict_count): (u64, u64) =
                    shard.evict_owner_until_fits(owner_id, delta, max_owner, slot);
                if evict_count > 0 {
                    single_writer_add(shard_slot.get_evictions(), evict_count);
                }
                if evicted_bytes >= delta {
                    let net_freed: u64 = evicted_bytes - delta;
                    if let Some(Some(node)) = shard.get_mut_slots().get_mut(slot) {
                        node.set_value(value);
                        node.set_bytes(bytes);
                    }
                    if let Some(owner_state) = shard.get_mut_owners().get_mut(&owner_id) {
                        let next_owner_bytes: u64 = owner_state.get_bytes().saturating_add(delta);
                        owner_state.set_bytes(next_owner_bytes);
                        owner_state.get_entry().store_bytes(next_owner_bytes);
                    }
                    if net_freed > 0 {
                        let _global: u64 =
                            atomic_sub_clamped(self.get_used_bytes().get_value(), net_freed);
                    }
                    shard_slot.sync_published_meta(&shard);
                    return true;
                }
                let net_needed: u64 = delta - evicted_bytes;
                if try_atomic_reserve(self.get_used_bytes().get_value(), net_needed, max_total)
                    .is_some()
                {
                    if let Some(Some(node)) = shard.get_mut_slots().get_mut(slot) {
                        node.set_value(value);
                        node.set_bytes(bytes);
                    }
                    if let Some(owner_state) = shard.get_mut_owners().get_mut(&owner_id) {
                        let next_owner_bytes: u64 = owner_state.get_bytes().saturating_add(delta);
                        owner_state.set_bytes(next_owner_bytes);
                        owner_state.get_entry().store_bytes(next_owner_bytes);
                    }
                    shard_slot.sync_published_meta(&shard);
                    return true;
                }
                let mut total_freed: u64 = evicted_bytes;
                if let Some((removed_bytes, _emptied, _old_val)) = shard.remove_slot(slot) {
                    total_freed = total_freed.saturating_add(removed_bytes);
                }
                if total_freed > 0 {
                    let _global: u64 =
                        atomic_sub_clamped(self.get_used_bytes().get_value(), total_freed);
                }
                shard_slot.sync_published_meta(&shard);
            } else {
                let (evicted_bytes, evict_count): (u64, u64) =
                    shard.evict_owner_until_fits(owner_id, bytes, max_owner, LRU_NONE);
                if evict_count > 0 {
                    single_writer_add(shard_slot.get_evictions(), evict_count);
                }
                let has_owner_state: bool = shard.get_owners().contains_key(&owner_id);
                if evicted_bytes >= bytes {
                    let net_freed: u64 = evicted_bytes - bytes;
                    let clock: u64 =
                        self.sample_insert_clock(shard.next_insert_should_tick_clock());
                    let new_owner_entry: Option<Arc<OwnerEntry>> = if has_owner_state {
                        None
                    } else {
                        Some(self.get_or_create_owner_entry(owner_id))
                    };
                    shard.insert_new_entry(owner_id, key, value, bytes, clock, new_owner_entry);
                    if net_freed > 0 {
                        let _global: u64 =
                            atomic_sub_clamped(self.get_used_bytes().get_value(), net_freed);
                    }
                    shard_slot.sync_published_meta(&shard);
                    return true;
                }
                let net_needed: u64 = bytes - evicted_bytes;
                if try_atomic_reserve(self.get_used_bytes().get_value(), net_needed, max_total)
                    .is_some()
                {
                    let clock: u64 =
                        self.sample_insert_clock(shard.next_insert_should_tick_clock());
                    let new_owner_entry: Option<Arc<OwnerEntry>> = if has_owner_state {
                        None
                    } else {
                        Some(self.get_or_create_owner_entry(owner_id))
                    };
                    shard.insert_new_entry(owner_id, key, value, bytes, clock, new_owner_entry);
                    shard_slot.sync_published_meta(&shard);
                    return true;
                }
                if evicted_bytes > 0 {
                    let _global: u64 =
                        atomic_sub_clamped(self.get_used_bytes().get_value(), evicted_bytes);
                }
                shard_slot.sync_published_meta(&shard);
            }
        }
        let mut stalled_attempts: usize = 0;
        while stalled_attempts < MAX_STALLED_EVICT_ATTEMPTS {
            if try_atomic_reserve(self.get_used_bytes().get_value(), bytes, max_total).is_some() {
                let mut lease: GlobalByteLease<'_> =
                    GlobalByteLease::new(self.get_used_bytes().get_value(), bytes);
                let clock: u64 = self.advance_clock();
                let mut shard: MutexGuard<'_, CacheShard<K, V>> =
                    lock_mutex(shard_slot.get_state());
                let mut freed_in_shard: u64 = 0;
                let concurrent_slot: Option<usize> = shard.get_owners().get(&owner_id).and_then(
                    |owner_state: &OwnerShardState<K>| owner_state.get_entries().get(&key).copied(),
                );
                if let Some(slot) = concurrent_slot
                    && let Some((removed_bytes, _emptied, _old_val)) = shard.remove_slot(slot)
                {
                    freed_in_shard = freed_in_shard.saturating_add(removed_bytes);
                }
                let (evicted_bytes, evict_count): (u64, u64) =
                    shard.evict_owner_until_fits(owner_id, bytes, max_owner, LRU_NONE);
                if evict_count > 0 {
                    single_writer_add(shard_slot.get_evictions(), evict_count);
                    freed_in_shard = freed_in_shard.saturating_add(evicted_bytes);
                }
                let new_owner_entry: Option<Arc<OwnerEntry>> =
                    if shard.get_owners().contains_key(&owner_id) {
                        None
                    } else {
                        Some(self.get_or_create_owner_entry(owner_id))
                    };
                shard.insert_new_entry(owner_id, key, value, bytes, clock, new_owner_entry);
                lease.disarm();
                if freed_in_shard > 0 {
                    let _global: u64 =
                        atomic_sub_clamped(self.get_used_bytes().get_value(), freed_in_shard);
                }
                shard_slot.sync_published_meta(&shard);
                return true;
            }
            let (evicted_entries, _freed): (usize, u64) =
                self.evict_global_fair_step(owner_id, bytes);
            if evicted_entries > 0 {
                stalled_attempts = 0;
            } else {
                stalled_attempts = stalled_attempts.saturating_add(1);
                thread::yield_now();
            }
        }
        self.try_reclaim_owner_entry(owner_id);
        false
    }

    /// Returns a cached entry on hit or computes it outside all locks before caching it.
    ///
    /// # Arguments
    ///
    /// - `u64` - Owning project or session identifier.
    /// - `K` - Cache lookup key.
    /// - `F` - Producer closure returning `(value, bytes)` invoked unlocked on cache miss.
    ///
    /// # Returns
    ///
    /// - `V` - Cached or freshly produced value payload.
    pub fn get_or_insert_with<F>(&self, owner_id: u64, key: K, producer: F) -> V
    where
        V: Clone,
        F: FnOnce() -> (V, u64),
    {
        if let Some(existing) = self.get(owner_id, &key) {
            return existing;
        }
        let (value, bytes): (V, u64) = producer();
        let _cached: bool = self.insert(owner_id, key, value.clone(), bytes);
        value
    }

    /// Removes a single entry `(owner_id, key)` and releases its accounted bytes.
    ///
    /// # Arguments
    ///
    /// - `u64` - Owning project or session identifier.
    /// - `&K` - Cache key to remove.
    ///
    /// # Returns
    ///
    /// - `Option<V>` - Removed value payload, or `None` if not present.
    pub fn remove(&self, owner_id: u64, key: &K) -> Option<V> {
        let shard_idx: usize = owner_shard_index(owner_id);
        let shard_slot: &CacheShardSlot<K, V> = &self.get_shards()[shard_idx];
        let removed: Option<(u64, Option<u64>, V)> = {
            let mut shard: MutexGuard<'_, CacheShard<K, V>> = lock_mutex(shard_slot.get_state());
            let slot: usize = shard.get_owners().get(&owner_id).and_then(
                |owner_state: &OwnerShardState<K>| owner_state.get_entries().get(key).copied(),
            )?;
            let result: Option<(u64, Option<u64>, V)> = shard.remove_slot(slot);
            shard_slot.sync_published_meta(&shard);
            result
        };
        let (bytes, emptied_owner, value): (u64, Option<u64>, V) = removed?;
        if bytes > 0 {
            let _global: u64 = atomic_sub_clamped(self.get_used_bytes().get_value(), bytes);
        }
        if let Some(oid) = emptied_owner {
            self.try_reclaim_owner_entry(oid);
        }
        Some(value)
    }

    /// Evicts all entries belonging to `owner_id` in O(k) time (for tab/project close).
    ///
    /// # Arguments
    ///
    /// - `u64` - Owning project or session identifier to purge.
    ///
    /// # Returns
    ///
    /// - `usize` - Number of cached entries purged for `owner_id`.
    pub fn evict_owner(&self, owner_id: u64) -> usize {
        let shard_idx: usize = owner_shard_index(owner_id);
        let shard_slot: &CacheShardSlot<K, V> = &self.get_shards()[shard_idx];
        let (removed_count, freed_bytes): (usize, u64) = {
            let mut shard: MutexGuard<'_, CacheShard<K, V>> = lock_mutex(shard_slot.get_state());
            let result: (usize, u64) = shard.purge_owner(owner_id);
            if result.0 > 0 {
                shard_slot.sync_published_meta(&shard);
            }
            result
        };
        if freed_bytes > 0 {
            let _global: u64 = atomic_sub_clamped(self.get_used_bytes().get_value(), freed_bytes);
        }
        self.try_reclaim_owner_entry(owner_id);
        removed_count
    }

    /// Removes all cached entries across all 16 shards with concurrency-safe exact byte accounting.
    pub fn clear(&self) {
        for shard_slot in self.get_shards().iter() {
            let freed_bytes: u64 = {
                let mut shard: MutexGuard<'_, CacheShard<K, V>> =
                    lock_mutex(shard_slot.get_state());
                let cleared: u64 = shard.clear_all();
                shard_slot.sync_published_meta(&shard);
                cleared
            };
            if freed_bytes > 0 {
                let _global: u64 =
                    atomic_sub_clamped(self.get_used_bytes().get_value(), freed_bytes);
            }
        }
        for table in self.get_owner_tables().iter() {
            let mut guard: RwLockWriteGuard<'_, HashMap<u64, Arc<OwnerEntry>, OwnerHashBuilder>> =
                write_rwlock(table);
            guard.retain(
                |_: &u64, entry: &mut Arc<OwnerEntry>| match Arc::get_mut(entry) {
                    Some(unique) => {
                        unique
                            .get_bytes()
                            .get_value()
                            .load(atomic::Ordering::Acquire)
                            > 0
                    }
                    None => true,
                },
            );
        }
    }

    /// Returns the coarse global access clock, advancing it only when `should_tick` is `true`.
    ///
    /// # Arguments
    ///
    /// - `bool` - Whether to atomically increment the global epoch on this insert.
    ///
    /// # Returns
    ///
    /// - `u64` - Coarse monotonic timestamp for cross-shard global LRU fallback.
    pub(crate) fn sample_insert_clock(&self, should_tick: bool) -> u64 {
        if should_tick {
            self.advance_clock()
        } else {
            self.get_clock().get_value().load(atomic::Ordering::Relaxed)
        }
    }

    /// Advances and returns the coarse global access clock on new-key insertion.
    ///
    /// # Returns
    ///
    /// - `u64` - Monotonically increasing access timestamp.
    pub(crate) fn advance_clock(&self) -> u64 {
        self.get_clock()
            .get_value()
            .fetch_add(1, atomic::Ordering::Relaxed)
            .saturating_add(1)
    }

    /// Looks up or creates the canonical [`OwnerEntry`] for `owner_id` without split-brain counters.
    ///
    /// # Arguments
    ///
    /// - `u64` - Owning project identifier.
    ///
    /// # Returns
    ///
    /// - `Arc<OwnerEntry>` - Canonical atomic accounting record for `owner_id`.
    pub(crate) fn get_or_create_owner_entry(&self, owner_id: u64) -> Arc<OwnerEntry> {
        let stripe: usize = owner_shard_index(owner_id);
        let table: &RwLock<HashMap<u64, Arc<OwnerEntry>, OwnerHashBuilder>> =
            &self.get_owner_tables()[stripe];
        {
            let read_guard: RwLockReadGuard<'_, HashMap<u64, Arc<OwnerEntry>, OwnerHashBuilder>> =
                read_rwlock(table);
            if let Some(entry) = read_guard.get(&owner_id) {
                return Arc::clone(entry);
            }
        }
        let mut write_guard: RwLockWriteGuard<'_, HashMap<u64, Arc<OwnerEntry>, OwnerHashBuilder>> =
            write_rwlock(table);
        Arc::clone(
            write_guard
                .entry(owner_id)
                .or_insert_with(|| Arc::new(OwnerEntry::new())),
        )
    }

    /// Reclaims an unused owner tracking record when zero bytes and no other references remain.
    ///
    /// # Arguments
    ///
    /// - `u64` - Owning project identifier to attempt reclaiming.
    pub(crate) fn try_reclaim_owner_entry(&self, owner_id: u64) {
        let stripe: usize = owner_shard_index(owner_id);
        let table: &RwLock<HashMap<u64, Arc<OwnerEntry>, OwnerHashBuilder>> =
            &self.get_owner_tables()[stripe];
        let mut write_guard: RwLockWriteGuard<'_, HashMap<u64, Arc<OwnerEntry>, OwnerHashBuilder>> =
            write_rwlock(table);
        let removable: bool = match write_guard.get_mut(&owner_id) {
            Some(entry_arc) => match Arc::get_mut(entry_arc) {
                Some(unique) => {
                    unique
                        .get_bytes()
                        .get_value()
                        .load(atomic::Ordering::Acquire)
                        == 0
                }
                None => false,
            },
            None => false,
        };
        if removable {
            write_guard.remove(&owner_id);
        }
    }

    /// Locks `victim_owner`'s shard and evicts LRU entries until at least `target_bytes` are freed.
    ///
    /// # Arguments
    ///
    /// - `u64` - Victim owner identifier.
    /// - `u64` - Minimum byte budget to reclaim from `victim_owner` in this lock acquisition.
    ///
    /// # Returns
    ///
    /// - `(usize, u64)` - Tuple `(evicted_entries, freed_bytes)`.
    pub(crate) fn evict_owner_tail_up_to(
        &self,
        victim_owner: u64,
        target_bytes: u64,
    ) -> (usize, u64) {
        let shard_idx: usize = owner_shard_index(victim_owner);
        let shard_slot: &CacheShardSlot<K, V> = &self.get_shards()[shard_idx];
        let goal: u64 = target_bytes.max(1);
        let (evicted_count, freed_bytes, victim_emptied): (usize, u64, bool) = {
            let mut shard: MutexGuard<'_, CacheShard<K, V>> = lock_mutex(shard_slot.get_state());
            let mut count: usize = 0;
            let mut freed: u64 = 0;
            let mut emptied: bool = false;
            while freed < goal {
                let tail_slot: usize = match shard.get_owners().get(&victim_owner) {
                    Some(owner_state) if owner_state.get_tail() != LRU_NONE => {
                        owner_state.get_tail()
                    }
                    _ => break,
                };
                match shard.remove_slot(tail_slot) {
                    Some((bytes, emptied_owner, _val)) => {
                        count = count.saturating_add(1);
                        freed = freed.saturating_add(bytes);
                        if emptied_owner.is_some() {
                            emptied = true;
                        }
                    }
                    None => break,
                }
            }
            if count > 0 {
                single_writer_add(shard_slot.get_evictions(), count as u64);
                shard_slot.sync_published_meta(&shard);
            }
            (count, freed, emptied)
        };
        if freed_bytes > 0 {
            let _global: u64 = atomic_sub_clamped(self.get_used_bytes().get_value(), freed_bytes);
        }
        if victim_emptied {
            self.try_reclaim_owner_entry(victim_owner);
        }
        (evicted_count, freed_bytes)
    }

    /// Evicts entries under global capacity pressure while preserving per-owner fair share.
    ///
    /// # Arguments
    ///
    /// - `u64` - Inserting owner identifier.
    /// - `u64` - Requested byte size for the pending entry.
    ///
    /// # Returns
    ///
    /// - `(usize, u64)` - Tuple `(evicted_entries, freed_bytes)` from this fairness step.
    pub(crate) fn evict_global_fair_step(
        &self,
        inserting_owner: u64,
        requested_bytes: u64,
    ) -> (usize, u64) {
        let mut active_owners: usize = 0;
        let mut inserting_bytes: u64 = 0;
        let mut heaviest: Option<(u64, u64)> = None;
        for table in self.get_owner_tables().iter() {
            let guard: RwLockReadGuard<'_, HashMap<u64, Arc<OwnerEntry>, OwnerHashBuilder>> =
                read_rwlock(table);
            for (&oid, entry) in guard.iter() {
                let ob: u64 = entry
                    .get_bytes()
                    .get_value()
                    .load(atomic::Ordering::Acquire);
                if oid == inserting_owner {
                    inserting_bytes = ob;
                }
                if ob > 0 {
                    active_owners = active_owners.saturating_add(1);
                    let replace: bool = match heaviest {
                        None => true,
                        Some((best_id, best_bytes)) => {
                            ob > best_bytes
                                || (ob == best_bytes
                                    && oid == inserting_owner
                                    && best_id != inserting_owner)
                        }
                    };
                    if replace {
                        heaviest = Some((oid, ob));
                    }
                }
            }
        }
        if inserting_bytes == 0 {
            active_owners = active_owners.saturating_add(1);
        }
        let max_total: u64 = self.get_max_total_bytes();
        let current_used: u64 = self.used_bytes();
        let deficit: u64 = current_used
            .saturating_add(requested_bytes)
            .saturating_sub(max_total)
            .max(1);
        let fair_share: u64 = max_total / (active_owners.max(1) as u64);
        if let Some((victim_id, victim_bytes)) = heaviest
            && victim_bytes > fair_share
        {
            let victim_excess: u64 = victim_bytes - fair_share;
            let target: u64 = deficit.min(victim_excess).max(1);
            let res: (usize, u64) = self.evict_owner_tail_up_to(victim_id, target);
            if res.0 > 0 {
                return res;
            }
        }
        if inserting_bytes > 0 && inserting_bytes.saturating_add(requested_bytes) > fair_share {
            let self_excess: u64 = inserting_bytes
                .saturating_add(requested_bytes)
                .saturating_sub(fair_share);
            let target: u64 = deficit.min(self_excess).max(1);
            let res: (usize, u64) = self.evict_owner_tail_up_to(inserting_owner, target);
            if res.0 > 0 {
                return res;
            }
        }
        self.evict_one_global_oldest()
    }

    /// Evicts the globally oldest entry across all 16 shards using lock-free tail clocks.
    ///
    /// # Returns
    ///
    /// - `(usize, u64)` - Tuple `(evicted_entries, freed_bytes)`.
    pub(crate) fn evict_one_global_oldest(&self) -> (usize, u64) {
        let mut best_shard: Option<usize> = None;
        let mut best_clock: u64 = EMPTY_TAIL_CLOCK;
        for (idx, shard_slot) in self.get_shards().iter().enumerate() {
            let clk: u64 = shard_slot
                .get_global_tail_clock()
                .load(atomic::Ordering::Relaxed);
            if clk < best_clock {
                best_clock = clk;
                best_shard = Some(idx);
            }
        }
        if let Some(target_shard) = best_shard {
            let res: (usize, u64) = self.evict_global_tail_in_shard(target_shard);
            if res.0 > 0 {
                return res;
            }
        }
        for shard_idx in 0..SHARD_COUNT {
            let res: (usize, u64) = self.evict_global_tail_in_shard(shard_idx);
            if res.0 > 0 {
                return res;
            }
        }
        (0, 0)
    }

    /// Locks a single shard `shard_idx` and evicts its shard-wide LRU tail if non-empty.
    ///
    /// # Arguments
    ///
    /// - `usize` - Target shard index in `0..SHARD_COUNT`.
    ///
    /// # Returns
    ///
    /// - `(usize, u64)` - Tuple `(evicted_entries, freed_bytes)`.
    pub(crate) fn evict_global_tail_in_shard(&self, shard_idx: usize) -> (usize, u64) {
        let shard_slot: &CacheShardSlot<K, V> = &self.get_shards()[shard_idx];
        let (count, freed_bytes, emptied_owners): (usize, u64, Vec<u64>) = {
            let mut shard: MutexGuard<'_, CacheShard<K, V>> = lock_mutex(shard_slot.get_state());
            let mut evicted: usize = 0;
            let mut freed: u64 = 0;
            let mut emptied: Vec<u64> = Vec::new();
            while freed == 0 {
                let tail_slot: usize = shard.get_global_tail();
                if tail_slot == LRU_NONE {
                    break;
                }
                match shard.remove_slot(tail_slot) {
                    Some((bytes, emptied_owner, _val)) => {
                        evicted = evicted.saturating_add(1);
                        freed = freed.saturating_add(bytes);
                        if let Some(oid) = emptied_owner {
                            emptied.push(oid);
                        }
                    }
                    None => break,
                }
            }
            if evicted > 0 {
                single_writer_add(shard_slot.get_evictions(), evicted as u64);
                shard_slot.sync_published_meta(&shard);
            }
            (evicted, freed, emptied)
        };
        if freed_bytes > 0 {
            let _global: u64 = atomic_sub_clamped(self.get_used_bytes().get_value(), freed_bytes);
        }
        for oid in emptied_owners {
            self.try_reclaim_owner_entry(oid);
        }
        (count, freed_bytes)
    }
}

impl MemoryBudget {
    /// Creates a lock-free atomic single-process RAM budget capped at `max_bytes`.
    ///
    /// # Arguments
    ///
    /// - `u64` - Global byte ceiling enforced across all projects and background tasks.
    ///
    /// # Returns
    ///
    /// - `Self` - Initialized memory budget guard.
    #[must_use]
    pub fn new(max_bytes: u64) -> Self {
        let owners: [RwLock<HashMap<u64, Arc<PaddedAtomicU64>, OwnerHashBuilder>>; SHARD_COUNT] =
            array::from_fn(|_: usize| RwLock::new(HashMap::with_hasher(OwnerHashBuilder)));
        Self {
            max_bytes,
            used_bytes: PaddedAtomicU64::new(0),
            peak_bytes: PaddedAtomicU64::new(0),
            reservations: PaddedAtomicU64::new(0),
            rejections: PaddedAtomicU64::new(0),
            owners,
        }
    }

    /// Returns the configured global byte ceiling.
    ///
    /// # Returns
    ///
    /// - `u64` - Global RAM cap in bytes.
    #[must_use]
    pub fn max_bytes(&self) -> u64 {
        self.get_max_bytes()
    }

    /// Returns the exact total currently reserved bytes across all owners.
    ///
    /// # Returns
    ///
    /// - `u64` - Currently reserved bytes.
    #[must_use]
    pub fn used_bytes(&self) -> u64 {
        self.get_used_bytes()
            .get_value()
            .load(atomic::Ordering::Acquire)
    }

    /// Returns the remaining headroom bytes available before reaching `max_bytes`.
    ///
    /// # Returns
    ///
    /// - `u64` - Saturating `max_bytes - used_bytes`.
    #[must_use]
    pub fn available_bytes(&self) -> u64 {
        self.get_max_bytes().saturating_sub(self.used_bytes())
    }

    /// Returns the highest simultaneous reserved byte count observed so far.
    ///
    /// # Returns
    ///
    /// - `u64` - Peak reserved byte high-water mark.
    #[must_use]
    pub fn peak_bytes(&self) -> u64 {
        self.get_peak_bytes()
            .get_value()
            .load(atomic::Ordering::Relaxed)
    }

    /// Returns normalized memory pressure in `[0.0, 1.0]` (`1.0` when `max_bytes == 0`).
    ///
    /// # Returns
    ///
    /// - `f64` - Ratio `used_bytes / max_bytes`, or `1.0` if zero headroom exists.
    #[must_use]
    pub fn pressure_ratio(&self) -> f64 {
        let cap: u64 = self.get_max_bytes();
        if cap == 0 {
            return 1.0;
        }
        (self.used_bytes() as f64 / cap as f64).clamp(0.0, 1.0)
    }

    /// Atomically attempts to reserve `bytes` for `owner_id` without exceeding `max_bytes`.
    ///
    /// # Arguments
    ///
    /// - `u64` - Owning project or task identifier.
    /// - `u64` - Requested byte count to reserve.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when reservation succeeded, or `false` when budget would be exceeded.
    pub fn try_reserve(&self, owner_id: u64, bytes: u64) -> bool {
        if bytes == 0 {
            self.get_reservations()
                .get_value()
                .fetch_add(1, atomic::Ordering::Relaxed);
            return true;
        }
        let next_total: u64 = match try_atomic_reserve(
            self.get_used_bytes().get_value(),
            bytes,
            self.get_max_bytes(),
        ) {
            Some(total) => total,
            None => {
                self.get_rejections()
                    .get_value()
                    .fetch_add(1, atomic::Ordering::Relaxed);
                return false;
            }
        };
        self.get_peak_bytes()
            .get_value()
            .fetch_max(next_total, atomic::Ordering::Relaxed);
        self.get_reservations()
            .get_value()
            .fetch_add(1, atomic::Ordering::Relaxed);
        let counter: Arc<PaddedAtomicU64> = self.get_or_create_owner_counter(owner_id);
        counter
            .get_value()
            .fetch_add(bytes, atomic::Ordering::AcqRel);
        true
    }

    /// Atomically reserves `bytes` for `owner_id` and returns a panic-safe RAII guard.
    ///
    /// # Arguments
    ///
    /// - `u64` - Owning project or task identifier.
    /// - `u64` - Requested byte count to reserve.
    ///
    /// # Returns
    ///
    /// - `Option<MemoryReservation<'_>>` - Guard releasing `bytes` on drop, or `None` if rejected.
    pub fn try_reserve_guard(&self, owner_id: u64, bytes: u64) -> Option<MemoryReservation<'_>> {
        if !self.try_reserve(owner_id, bytes) {
            return None;
        }
        Some(MemoryReservation::new(self, owner_id, bytes))
    }

    /// Releases up to `bytes` previously reserved by `owner_id`, clamped to `owner_id`'s usage.
    ///
    /// # Arguments
    ///
    /// - `u64` - Owning project or task identifier.
    /// - `u64` - Byte count to release.
    ///
    /// # Returns
    ///
    /// - `u64` - Actual byte count released without underflowing or affecting other owners.
    pub fn release(&self, owner_id: u64, bytes: u64) -> u64 {
        if bytes == 0 {
            return 0;
        }
        let counter: Arc<PaddedAtomicU64> = match self.find_owner_counter(owner_id) {
            Some(found) => found,
            None => return 0,
        };
        let released: u64 = atomic_sub_clamped(counter.get_value(), bytes);
        if released > 0 {
            let _global: u64 = atomic_sub_clamped(self.get_used_bytes().get_value(), released);
        }
        drop(counter);
        self.try_reclaim_owner_counter(owner_id);
        released
    }

    /// Releases all currently reserved bytes held by `owner_id` (e.g., on project close).
    ///
    /// # Arguments
    ///
    /// - `u64` - Owning project or task identifier.
    ///
    /// # Returns
    ///
    /// - `u64` - Exact byte count released for `owner_id`.
    pub fn release_owner(&self, owner_id: u64) -> u64 {
        let counter: Arc<PaddedAtomicU64> = match self.find_owner_counter(owner_id) {
            Some(found) => found,
            None => return 0,
        };
        let released: u64 = counter.get_value().swap(0, atomic::Ordering::AcqRel);
        if released > 0 {
            let _global: u64 = atomic_sub_clamped(self.get_used_bytes().get_value(), released);
        }
        drop(counter);
        self.try_reclaim_owner_counter(owner_id);
        released
    }

    /// Returns the exact bytes currently reserved by `owner_id`.
    ///
    /// # Arguments
    ///
    /// - `u64` - Owning project or task identifier.
    ///
    /// # Returns
    ///
    /// - `u64` - Reserved bytes attributed to `owner_id`.
    #[must_use]
    pub fn owner_usage(&self, owner_id: u64) -> u64 {
        let stripe: usize = owner_shard_index(owner_id);
        let guard: RwLockReadGuard<'_, HashMap<u64, Arc<PaddedAtomicU64>, OwnerHashBuilder>> =
            read_rwlock(&self.get_owners()[stripe]);
        match guard.get(&owner_id) {
            Some(counter) => counter.get_value().load(atomic::Ordering::Acquire),
            None => 0,
        }
    }

    /// Returns a point-in-time telemetry snapshot for this budget guard.
    ///
    /// # Returns
    ///
    /// - `MemoryBudgetStats` - Current usage, peak, pressure ratio, and owner counters.
    #[must_use]
    pub fn stats(&self) -> MemoryBudgetStats {
        let used: u64 = self.used_bytes();
        let cap: u64 = self.get_max_bytes();
        let ratio: f64 = if cap == 0 {
            1.0
        } else {
            (used as f64 / cap as f64).clamp(0.0, 1.0)
        };
        let mut active_owners: usize = 0;
        for table in self.get_owners().iter() {
            let guard: RwLockReadGuard<'_, HashMap<u64, Arc<PaddedAtomicU64>, OwnerHashBuilder>> =
                read_rwlock(table);
            for counter in guard.values() {
                if counter.get_value().load(atomic::Ordering::Acquire) > 0 {
                    active_owners = active_owners.saturating_add(1);
                }
            }
        }
        MemoryBudgetStats {
            used_bytes: used,
            max_bytes: cap,
            peak_bytes: self.peak_bytes(),
            pressure_ratio: ratio,
            reservations: self
                .get_reservations()
                .get_value()
                .load(atomic::Ordering::Relaxed),
            rejections: self
                .get_rejections()
                .get_value()
                .load(atomic::Ordering::Relaxed),
            active_owners,
        }
    }

    /// Finds an existing per-owner counter without allocating a new entry.
    ///
    /// # Arguments
    ///
    /// - `u64` - Owning project identifier.
    ///
    /// # Returns
    ///
    /// - `Option<Arc<PaddedAtomicU64>>` - Existing owner counter if registered.
    pub(crate) fn find_owner_counter(&self, owner_id: u64) -> Option<Arc<PaddedAtomicU64>> {
        let stripe: usize = owner_shard_index(owner_id);
        let guard: RwLockReadGuard<'_, HashMap<u64, Arc<PaddedAtomicU64>, OwnerHashBuilder>> =
            read_rwlock(&self.get_owners()[stripe]);
        guard.get(&owner_id).map(Arc::clone)
    }

    /// Looks up or creates the canonical per-owner atomic byte counter.
    ///
    /// # Arguments
    ///
    /// - `u64` - Owning project identifier.
    ///
    /// # Returns
    ///
    /// - `Arc<PaddedAtomicU64>` - Canonical counter handle for `owner_id`.
    pub(crate) fn get_or_create_owner_counter(&self, owner_id: u64) -> Arc<PaddedAtomicU64> {
        let stripe: usize = owner_shard_index(owner_id);
        let table: &RwLock<HashMap<u64, Arc<PaddedAtomicU64>, OwnerHashBuilder>> =
            &self.get_owners()[stripe];
        {
            let read_guard: RwLockReadGuard<
                '_,
                HashMap<u64, Arc<PaddedAtomicU64>, OwnerHashBuilder>,
            > = read_rwlock(table);
            if let Some(counter) = read_guard.get(&owner_id) {
                return Arc::clone(counter);
            }
        }
        let mut write_guard: RwLockWriteGuard<
            '_,
            HashMap<u64, Arc<PaddedAtomicU64>, OwnerHashBuilder>,
        > = write_rwlock(table);
        Arc::clone(
            write_guard
                .entry(owner_id)
                .or_insert_with(|| Arc::new(PaddedAtomicU64::new(0))),
        )
    }

    /// Reclaims an unused owner counter when zero bytes and no other references remain.
    ///
    /// # Arguments
    ///
    /// - `u64` - Owning project identifier.
    pub(crate) fn try_reclaim_owner_counter(&self, owner_id: u64) {
        let stripe: usize = owner_shard_index(owner_id);
        let table: &RwLock<HashMap<u64, Arc<PaddedAtomicU64>, OwnerHashBuilder>> =
            &self.get_owners()[stripe];
        let mut write_guard: RwLockWriteGuard<
            '_,
            HashMap<u64, Arc<PaddedAtomicU64>, OwnerHashBuilder>,
        > = write_rwlock(table);
        let removable: bool = match write_guard.get_mut(&owner_id) {
            Some(counter_arc) => match Arc::get_mut(counter_arc) {
                Some(unique) => unique.get_value().load(atomic::Ordering::Acquire) == 0,
                None => false,
            },
            None => false,
        };
        if removable {
            write_guard.remove(&owner_id);
        }
    }
}

impl<'a> MemoryReservation<'a> {
    /// Constructs a new RAII reservation guard over an already-granted byte reservation.
    ///
    /// # Arguments
    ///
    /// - `&'a MemoryBudget` - Parent memory budget.
    /// - `u64` - Owning project identifier.
    /// - `u64` - Reserved byte count.
    ///
    /// # Returns
    ///
    /// - `Self` - Active reservation guard.
    pub(crate) fn new(budget: &'a MemoryBudget, owner_id: u64, bytes: u64) -> Self {
        Self {
            budget,
            owner_id,
            bytes,
        }
    }

    /// Returns the owner identifier associated with this reservation.
    ///
    /// # Returns
    ///
    /// - `u64` - Owning project or task identifier.
    #[must_use]
    pub fn owner_id(&self) -> u64 {
        self.get_owner_id()
    }

    /// Returns the reserved byte count managed by this guard.
    ///
    /// # Returns
    ///
    /// - `u64` - Reserved bytes that will be released on drop.
    #[must_use]
    pub fn bytes(&self) -> u64 {
        self.get_bytes()
    }

    /// Disarms automatic release on drop and returns the reserved byte count to manage manually.
    ///
    /// # Returns
    ///
    /// - `u64` - Reserved byte count transferred to manual ownership.
    #[must_use]
    pub fn into_raw(mut self) -> u64 {
        let reserved: u64 = self.get_bytes();
        self.set_bytes(0);
        reserved
    }
}

impl Drop for MemoryReservation<'_> {
    /// Automatically returns any remaining reserved bytes to the parent [`MemoryBudget`].
    fn drop(&mut self) {
        let reserved: u64 = self.get_bytes();
        if reserved > 0 {
            let _released: u64 = self.get_budget().release(self.get_owner_id(), reserved);
            self.set_bytes(0);
        }
    }
}

impl ParallelScheduler {
    /// Creates a bounded parallel scheduler with clamped worker and concurrency limits (`>= 1`).
    ///
    /// # Arguments
    ///
    /// - `usize` - Maximum Rayon worker threads for this scheduler (`>= 1`).
    /// - `usize` - Maximum simultaneous top-level jobs permitted (`>= 1`).
    ///
    /// # Returns
    ///
    /// - `Self` - Ready-to-use bounded parallel execution coordinator.
    #[must_use]
    pub fn new(max_workers: usize, max_concurrent_jobs: usize) -> Self {
        let workers: usize = max_workers.max(1);
        let jobs: usize = max_concurrent_jobs.max(1);
        let scheduler_id: u64 = NEXT_SCHEDULER_ID.fetch_add(1, atomic::Ordering::Relaxed);
        Self {
            scheduler_id,
            max_workers: workers,
            max_concurrent_jobs: jobs,
            available_permits: Mutex::new(jobs),
            permit_ready: Condvar::new(),
            active_jobs: PaddedAtomicUsize::new(0),
            peak_active_jobs: PaddedAtomicUsize::new(0),
            completed_jobs: PaddedAtomicU64::new(0),
            rejected_jobs: PaddedAtomicU64::new(0),
            pool: build_thread_pool(workers, scheduler_id),
        }
    }

    /// Creates a scheduler sized automatically to host CPU parallelism (clamped to `1..=16`).
    ///
    /// # Returns
    ///
    /// - `Self` - Recommended single-process bounded parallel scheduler.
    #[must_use]
    pub fn recommended() -> Self {
        let detected: usize = thread::available_parallelism()
            .map(usize::from)
            .unwrap_or(1)
            .clamp(1, MAX_DEFAULT_WORKERS);
        Self::new(detected, detected)
    }

    /// Returns the bounded Rayon worker count configured on this scheduler.
    ///
    /// # Returns
    ///
    /// - `usize` - Worker count (`>= 1`).
    #[must_use]
    pub fn max_workers(&self) -> usize {
        self.get_max_workers()
    }

    /// Returns the maximum simultaneous top-level jobs permitted.
    ///
    /// # Returns
    ///
    /// - `usize` - Concurrency ceiling (`>= 1`).
    #[must_use]
    pub fn max_concurrent_jobs(&self) -> usize {
        self.get_max_concurrent_jobs()
    }

    /// Returns the current number of active top-level jobs running under this scheduler.
    ///
    /// # Returns
    ///
    /// - `usize` - Currently executing top-level job count.
    #[must_use]
    pub fn active_jobs(&self) -> usize {
        self.get_active_jobs()
            .get_value()
            .load(atomic::Ordering::Acquire)
    }

    /// Returns a point-in-time telemetry snapshot for this scheduler.
    ///
    /// # Returns
    ///
    /// - `SchedulerStats` - Worker cap, concurrency cap, active/peak jobs, and counters.
    #[must_use]
    pub fn stats(&self) -> SchedulerStats {
        SchedulerStats {
            max_workers: self.get_max_workers(),
            max_concurrent_jobs: self.get_max_concurrent_jobs(),
            active_jobs: self.active_jobs(),
            peak_active_jobs: self
                .get_peak_active_jobs()
                .get_value()
                .load(atomic::Ordering::Relaxed),
            completed_jobs: self
                .get_completed_jobs()
                .get_value()
                .load(atomic::Ordering::Relaxed),
            rejected_jobs: self
                .get_rejected_jobs()
                .get_value()
                .load(atomic::Ordering::Relaxed),
        }
    }

    /// Executes `job` within the bounded concurrency limit and pinned Rayon pool, handling re-entrancy safely.
    ///
    /// # Arguments
    ///
    /// - `F` - Closure executing the parallel or compute job.
    ///
    /// # Returns
    ///
    /// - `R` - Value returned by `job`.
    pub fn run_bounded<F, R>(&self, job: F) -> R
    where
        F: FnOnce() -> R + Send,
        R: Send,
    {
        if self.is_reentrant() {
            return job();
        }
        let _guard: SchedulerPermitGuard<'_> = self.acquire_permit_blocking();
        let output: R = match self.try_get_pool() {
            Some(pool) => self.install_with_inherited(pool, job),
            None => job(),
        };
        self.get_completed_jobs()
            .get_value()
            .fetch_add(1, atomic::Ordering::Relaxed);
        output
    }

    /// Attempts to run `job` without blocking, returning `None` if all concurrency permits are busy.
    ///
    /// # Arguments
    ///
    /// - `F` - Closure executing the job.
    ///
    /// # Returns
    ///
    /// - `Option<R>` - `Some(result)` if a permit was available or re-entrant, else `None`.
    pub fn try_run_bounded<F, R>(&self, job: F) -> Option<R>
    where
        F: FnOnce() -> R + Send,
        R: Send,
    {
        if self.is_reentrant() {
            return Some(job());
        }
        let _guard: SchedulerPermitGuard<'_> = self.try_acquire_permit()?;
        let output: R = match self.try_get_pool() {
            Some(pool) => self.install_with_inherited(pool, job),
            None => job(),
        };
        self.get_completed_jobs()
            .get_value()
            .fetch_add(1, atomic::Ordering::Relaxed);
        Some(output)
    }

    /// Maps owned `items` in parallel on the bounded pool while preserving exact element order.
    ///
    /// # Arguments
    ///
    /// - `Vec<T>` - Input elements to transform.
    /// - `F` - Pure transformation function applied to each element.
    ///
    /// # Returns
    ///
    /// - `Vec<R>` - Transformed outputs in the exact same order as `items`.
    pub fn map_bounded<T, R, F>(&self, items: Vec<T>, op: F) -> Vec<R>
    where
        T: Send,
        R: Send,
        F: Fn(T) -> R + Send + Sync,
    {
        let use_parallel: bool =
            items.len() > 1 && !cfg!(target_arch = "wasm32") && self.try_get_pool().is_some();
        let reentrant: bool = self.is_reentrant();
        let exclude: u64 = if reentrant {
            0
        } else {
            self.get_scheduler_id()
        };
        let inherited: Vec<u64> = snapshot_active_schedulers_excluding(exclude);
        self.run_bounded(move || {
            if use_parallel {
                if inherited.is_empty() {
                    items.into_par_iter().map(op).collect()
                } else {
                    items
                        .into_par_iter()
                        .map(|item: T| {
                            let _tls: InheritedSchedulersGuard =
                                InheritedSchedulersGuard::enter(&inherited);
                            op(item)
                        })
                        .collect()
                }
            } else {
                items.into_iter().map(op).collect()
            }
        })
    }

    /// Maps borrowed `items` in parallel on the bounded pool while preserving exact element order.
    ///
    /// # Arguments
    ///
    /// - `&[T]` - Borrowed input slice to transform.
    /// - `F` - Pure transformation function applied to each element reference.
    ///
    /// # Returns
    ///
    /// - `Vec<R>` - Transformed outputs in the exact same order as `items`.
    pub fn map_slice_bounded<T, R, F>(&self, items: &[T], op: F) -> Vec<R>
    where
        T: Sync,
        R: Send,
        F: Fn(&T) -> R + Send + Sync,
    {
        let use_parallel: bool =
            items.len() > 1 && !cfg!(target_arch = "wasm32") && self.try_get_pool().is_some();
        if self.is_reentrant() {
            if !use_parallel {
                return items.iter().map(op).collect();
            }
            let inherited: Vec<u64> = snapshot_active_schedulers_excluding(0);
            return if inherited.is_empty() {
                items.par_iter().map(op).collect()
            } else {
                items
                    .par_iter()
                    .map(|item: &T| {
                        let _tls: InheritedSchedulersGuard =
                            InheritedSchedulersGuard::enter(&inherited);
                        op(item)
                    })
                    .collect()
            };
        }
        let _guard: SchedulerPermitGuard<'_> = self.acquire_permit_blocking();
        let inherited: Vec<u64> = snapshot_active_schedulers_excluding(self.get_scheduler_id());
        let output: Vec<R> = match (use_parallel, self.try_get_pool()) {
            (true, Some(pool)) => {
                if inherited.is_empty() {
                    pool.install(|| items.par_iter().map(op).collect())
                } else {
                    pool.install(|| {
                        let _outer: InheritedSchedulersGuard =
                            InheritedSchedulersGuard::enter(&inherited);
                        items
                            .par_iter()
                            .map(|item: &T| {
                                let _tls: InheritedSchedulersGuard =
                                    InheritedSchedulersGuard::enter(&inherited);
                                op(item)
                            })
                            .collect()
                    })
                }
            }
            _ => items.iter().map(op).collect(),
        };
        self.get_completed_jobs()
            .get_value()
            .fetch_add(1, atomic::Ordering::Relaxed);
        output
    }

    /// Reserves `estimated_bytes` in `budget` for `owner_id`, executes `job` bounded, and releases on exit or unwind.
    ///
    /// # Arguments
    ///
    /// - `&MemoryBudget` - Process RAM budget guard.
    /// - `u64` - Owning project or task identifier.
    /// - `u64` - Estimated working-set bytes required for `job`.
    /// - `F` - Closure executing the bounded job.
    ///
    /// # Returns
    ///
    /// - `Option<R>` - `Some(result)` when budget permitted execution, else `None`.
    pub fn run_with_budget<F, R>(
        &self,
        budget: &MemoryBudget,
        owner_id: u64,
        estimated_bytes: u64,
        job: F,
    ) -> Option<R>
    where
        F: FnOnce() -> R + Send,
        R: Send,
    {
        let _reservation: MemoryReservation<'_> =
            budget.try_reserve_guard(owner_id, estimated_bytes)?;
        Some(self.run_bounded(job))
    }

    /// Runs `job` on `pool`, propagating any active outer scheduler IDs into the worker's TLS.
    ///
    /// # Arguments
    ///
    /// - `&ThreadPool` - Target bounded Rayon thread pool.
    /// - `F` - Closure executing inside `pool`.
    ///
    /// # Returns
    ///
    /// - `R` - Value returned by `job`.
    pub(crate) fn install_with_inherited<F, R>(&self, pool: &ThreadPool, job: F) -> R
    where
        F: FnOnce() -> R + Send,
        R: Send,
    {
        let inherited: Vec<u64> = snapshot_active_schedulers_excluding(self.get_scheduler_id());
        if inherited.is_empty() {
            pool.install(job)
        } else {
            pool.install(move || {
                let _tls: InheritedSchedulersGuard = InheritedSchedulersGuard::enter(&inherited);
                job()
            })
        }
    }

    /// Safely returns a reference to the optional internal Rayon thread pool without panicking.
    ///
    /// # Returns
    ///
    /// - `Option<&ThreadPool>` - Internal bounded thread pool if active.
    pub(crate) fn try_get_pool(&self) -> Option<&ThreadPool> {
        self.pool.as_ref()
    }

    /// Returns `true` when the calling thread is already inside a permitted job on this scheduler.
    ///
    /// # Returns
    ///
    /// - `bool` - Whether acquiring another permit would be re-entrant.
    pub(crate) fn is_reentrant(&self) -> bool {
        if is_scheduler_active_on_thread(self.get_scheduler_id()) {
            return true;
        }
        self.try_get_pool()
            .is_some_and(|pool: &ThreadPool| pool.current_thread_index().is_some())
    }

    /// Blocks until a concurrency permit is available and returns a panic-safe permit guard.
    ///
    /// # Returns
    ///
    /// - `SchedulerPermitGuard<'_>` - Active guard releasing the permit on drop.
    pub(crate) fn acquire_permit_blocking(&self) -> SchedulerPermitGuard<'_> {
        let mut available: MutexGuard<'_, usize> = lock_mutex(self.get_available_permits());
        while *available == 0 {
            available = match self.get_permit_ready().wait(available) {
                Ok(guard) => guard,
                Err(poisoned) => poisoned.into_inner(),
            };
        }
        *available -= 1;
        drop(available);
        self.record_permit_acquired();
        SchedulerPermitGuard::new(self, true)
    }

    /// Attempts to acquire a concurrency permit without blocking.
    ///
    /// # Returns
    ///
    /// - `Option<SchedulerPermitGuard<'_>>` - Guard on success, or `None` when saturated.
    pub(crate) fn try_acquire_permit(&self) -> Option<SchedulerPermitGuard<'_>> {
        let mut available: MutexGuard<'_, usize> = lock_mutex(self.get_available_permits());
        if *available == 0 {
            drop(available);
            self.get_rejected_jobs()
                .get_value()
                .fetch_add(1, atomic::Ordering::Relaxed);
            return None;
        }
        *available -= 1;
        drop(available);
        self.record_permit_acquired();
        Some(SchedulerPermitGuard::new(self, true))
    }

    /// Updates active/peak job counters and pushes this scheduler onto the thread-local stack.
    pub(crate) fn record_permit_acquired(&self) {
        let current_active: usize = self
            .get_active_jobs()
            .get_value()
            .fetch_add(1, atomic::Ordering::AcqRel)
            .saturating_add(1);
        self.get_peak_active_jobs()
            .get_value()
            .fetch_max(current_active, atomic::Ordering::Relaxed);
        push_active_scheduler(self.get_scheduler_id());
    }

    /// Releases a previously acquired concurrency permit and wakes one waiting caller.
    pub(crate) fn release_permit(&self) {
        pop_active_scheduler(self.get_scheduler_id());
        self.get_active_jobs()
            .get_value()
            .fetch_sub(1, atomic::Ordering::AcqRel);
        let mut available: MutexGuard<'_, usize> = lock_mutex(self.get_available_permits());
        *available = available
            .saturating_add(1)
            .min(self.get_max_concurrent_jobs());
        drop(available);
        self.get_permit_ready().notify_one();
    }
}

impl<'a> SchedulerPermitGuard<'a> {
    /// Constructs a new RAII scheduler permit guard.
    ///
    /// # Arguments
    ///
    /// - `&'a ParallelScheduler` - Owning scheduler instance.
    /// - `bool` - Whether this guard holds an acquired permit.
    ///
    /// # Returns
    ///
    /// - `Self` - Active permit guard.
    pub(crate) fn new(scheduler: &'a ParallelScheduler, owns_permit: bool) -> Self {
        Self {
            scheduler,
            owns_permit,
        }
    }
}

impl Drop for SchedulerPermitGuard<'_> {
    /// Releases the acquired concurrency permit and wakes waiting callers when dropped.
    fn drop(&mut self) {
        if self.get_owns_permit() {
            self.get_scheduler().release_permit();
        }
    }
}

impl InheritedSchedulersGuard {
    /// Propagates any missing outer scheduler IDs onto the current thread's TLS stack.
    ///
    /// # Arguments
    ///
    /// - `&[u64]` - Active outer scheduler IDs inherited from the caller thread.
    ///
    /// # Returns
    ///
    /// - `Self` - Panic-safe guard popping pushed IDs on drop.
    pub(crate) fn enter(ids: &[u64]) -> Self {
        Self {
            pushed_ids: push_missing_active_schedulers(ids),
        }
    }
}

impl Drop for InheritedSchedulersGuard {
    /// Pops all inherited outer scheduler IDs pushed by [`InheritedSchedulersGuard::enter`].
    fn drop(&mut self) {
        pop_active_schedulers(self.get_pushed_ids());
    }
}
