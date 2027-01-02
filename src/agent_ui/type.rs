use super::*;

/// Rendered video session and optional playhead preview returned by an agent request.
pub(crate) type AgentVideoUpdate = (VideoSession, Option<ImageBuffer>);

/// Result tuple produced by a background AI agent request.
pub(crate) type AgentRunOutcome = (String, Option<Arc<Snapshot>>, Option<AgentVideoUpdate>);
