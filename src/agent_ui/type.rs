use super::*;

/// Rendered video session and optional playhead preview returned by an agent request.
pub(crate) type AgentVideoUpdate = (VideoSession, Option<ImageBuffer>);

/// Snapshot of photo revision, video revision, and UI event sequence captured before dispatch.
pub(crate) type HydrateSnapshot = (u64, u64, u64);

/// Selective UI bridge update carrying the latest view state and `[view, panel, tool, comparison]` flags.
pub(crate) type UiBridgeDelta = (UiViewState, [bool; 4]);

/// Extracted document, video, UI bridge, and macro recording updates after an engine step.
pub(crate) type AgentEngineUpdates = (
    Option<Arc<Snapshot>>,
    Option<AgentVideoUpdate>,
    Option<UiBridgeDelta>,
    bool,
);

/// Result tuple produced by a background AI agent request with optional live UI bridge update.
pub(crate) type AgentRunOutcome = (
    String,
    Option<Arc<Snapshot>>,
    Option<AgentVideoUpdate>,
    Option<UiBridgeDelta>,
    bool,
);
