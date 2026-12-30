use super::*;

/// Standardized outcome returned by every domain tool dispatcher: `(session_id, revision, json)`.
pub(crate) type DispatchOutcome = Result<(Option<String>, u64, Value), String>;
