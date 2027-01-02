use super::*;

/// Lifecycle state of an asynchronous background AI job submitted via `jobs.submit`.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum JobStatus {
    /// Accepted into the bounded job queue and waiting for a worker slot.
    Queued,
    /// Actively executing on a background worker thread.
    Running,
    /// Finished with a successful tool response.
    Completed,
    /// Finished with an error tool response.
    Failed,
    /// Cooperatively cancelled before completion with clean rollback.
    Cancelled,
}

/// Concurrency routing classification for dispatching one tool call on [`ConcurrentAgentHub`].
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum HubRouteKind {
    /// Tool does not access open session payloads (stateless or global metadata).
    Stateless,
    /// Tool only reads a single existing session and may run concurrently with other readers.
    SingleSessionReadOnly,
    /// Tool mutates a single existing session under its exclusive per-session write lock.
    SingleSessionMutate,
    /// Tool accesses two or more sessions and requires canonical lexicographical lock ordering.
    MultiSession,
    /// Tool opens, closes, lists, orchestrates, or manages hub-wide resources directly.
    HubNative,
}

/// Held per-session lock guard variant acquired in strict lexicographical session-ID order.
pub(crate) enum OrderedSessionGuard<'a> {
    /// Shared read lock on a source/reference session slot.
    Read(RwLockReadGuard<'a, Option<SessionEntry>>),
    /// Exclusive write lock on a mutated session slot.
    Write(RwLockWriteGuard<'a, Option<SessionEntry>>),
}
