use super::*;

/// Rendered video session and optional playhead preview returned by an agent request.
pub(crate) type AgentVideoUpdate = (VideoSession, Option<ImageBuffer>);

/// Extracted document, video, UI bridge, and macro recording updates after an engine step.
pub(crate) type AgentEngineUpdates = (
    Option<Arc<Snapshot>>,
    Option<AgentVideoUpdate>,
    Option<UiViewState>,
    bool,
);

/// Result tuple produced by a background AI agent request with optional live UI bridge update.
pub(crate) type AgentRunOutcome = (
    String,
    Option<Arc<Snapshot>>,
    Option<AgentVideoUpdate>,
    Option<UiViewState>,
    bool,
);
