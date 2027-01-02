use super::*;

/// Rendered video session and optional playhead preview returned by an agent request.
pub(crate) type AgentVideoUpdate = (VideoSession, Option<ImageBuffer>);

/// Mutated per-tab session update `(tab_id, kind, photo_snap, video_update)` from `AgentEngine`.
pub(crate) type TabMutation = (
    u64,
    ProjectKind,
    Option<Arc<Snapshot>>,
    Option<AgentVideoUpdate>,
);

/// Snapshot of live revisions, UI event sequence, and per-tab `proj-{id}` revisions captured before dispatch.
pub(crate) type HydrateSnapshot = (u64, u64, u64, BTreeMap<u64, (ProjectKind, u64)>);

/// Selective UI bridge update carrying the latest view state and `[view, panel, tool, comparison]` flags.
pub(crate) type UiBridgeDelta = (UiViewState, [bool; 4]);

/// Extracted document, video, UI bridge, macro recording, and per-tab updates after an engine step.
pub(crate) type AgentEngineUpdates = (
    Option<Arc<Snapshot>>,
    Option<AgentVideoUpdate>,
    Option<UiBridgeDelta>,
    bool,
    Vec<TabMutation>,
);

/// Result tuple produced by a background AI agent request with optional live UI bridge and tab updates.
pub(crate) type AgentRunOutcome = (
    String,
    Option<Arc<Snapshot>>,
    Option<AgentVideoUpdate>,
    Option<UiBridgeDelta>,
    bool,
    Vec<TabMutation>,
);

/// Detached per-tab work input for parallel multi-tab AI execution across CPU cores.
pub(crate) type ParallelTabWorkItem = (u64, String, ProjectKind, Document, Option<VideoSession>);

/// Per-tab execution output returned from one worker task inside parallel multi-tab AI execution.
pub(crate) type ParallelTabWorkOut = (ParallelTabEntry, TabMutation);

/// Combined report and per-tab mutations returned by `run_parallel_all_tabs_ai`.
pub(crate) type ParallelBatchOutcome = (ParallelRunReport, Vec<TabMutation>);
