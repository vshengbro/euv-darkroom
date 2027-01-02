use super::*;

/// Reference-counted per-session read-write lock storing `None` once closed or temporarily moved out.
pub(crate) type SessionArc = Arc<RwLock<Option<SessionEntry>>>;

/// Registry mapping stable session IDs to independently locked [`SessionArc`] handles.
pub(crate) type SessionRegistryMap = BTreeMap<String, SessionArc>;

/// Indexed JSON-RPC 2.0 batch reply tuple `(batch_index, notifications, optional_reply)`.
pub(crate) type BatchItemReply = (usize, Vec<String>, Option<String>);

/// Parallel JSON-RPC 2.0 batch lane outcome `(session_id, updated_entry, item_replies)`.
pub(crate) type BatchSessionLaneResult = (String, Option<SessionEntry>, Vec<BatchItemReply>);

/// Background job worker completion payload `(response, pending_sessions, pending_removed, final_next_session_num)`.
pub(crate) type JobWorkOutput = (
    AgentResponse,
    Option<BTreeMap<String, SessionEntry>>,
    BTreeSet<String>,
    u64,
);

/// Extracted standalone [`AgentEngine`] job delta `(changed_sessions, removed_sessions, final_next_session_num)`.
pub(crate) type EngineJobDelta = (BTreeMap<String, SessionEntry>, BTreeSet<String>, u64);
