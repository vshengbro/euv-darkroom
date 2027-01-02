use super::*;

/// Reference-counted per-session read-write lock enabling concurrent access across disjoint projects.
pub(crate) type SessionArc = Arc<RwLock<SessionEntry>>;

/// Registry mapping stable session IDs to independently locked [`SessionArc`] handles.
pub(crate) type SessionRegistryMap = BTreeMap<String, SessionArc>;

/// Indexed JSON-RPC 2.0 batch reply tuple `(batch_index, notifications, optional_reply)`.
pub(crate) type BatchItemReply = (usize, Vec<String>, Option<String>);

/// Parallel JSON-RPC 2.0 batch lane outcome `(session_id, updated_entry, item_replies)`.
pub(crate) type BatchSessionLaneResult = (String, Option<SessionEntry>, Vec<BatchItemReply>);
