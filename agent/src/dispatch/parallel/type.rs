use super::*;

/// Return payload of one parallel per-session execution lane `(sid, updated_entry, aux_sessions, task_rows)`.
pub(crate) type ParallelLaneOutcome = (
    String,
    Option<SessionEntry>,
    BTreeMap<String, SessionEntry>,
    Vec<ParallelTaskRow>,
);
