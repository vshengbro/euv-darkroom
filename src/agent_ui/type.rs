use super::*;

/// Rendered video session and optional playhead preview returned by an agent request.
pub(crate) type AgentVideoUpdate = (VideoSession, Option<ImageBuffer>);

/// Mutated per-tab session update `(tab_id, kind, photo_snap, video_update)` from [`ConcurrentAgentHub`].
pub(crate) type TabMutation = (
    u64,
    ProjectKind,
    Option<Arc<Snapshot>>,
    Option<AgentVideoUpdate>,
);

/// O(1) structural identity tuple for detecting photo [`Document`] mutations without pixel copies.
pub(crate) type PhotoFingerprint = (
    u64,
    usize,
    usize,
    usize,
    (usize, usize),
    Option<usize>,
    usize,
    usize,
    usize,
);

/// O(1) structural identity tuple for detecting [`VideoSession`] mutations without frame renders.
pub(crate) type VideoFingerprint = (u64, u64, TimelineProject);

/// Pre-dispatch state recorded for one open project tab (`kind`, `synced_rev`, optional fingerprints).
pub(crate) type TabHydrateEntry = (
    ProjectKind,
    u64,
    Option<PhotoFingerprint>,
    Option<VideoFingerprint>,
);

/// Snapshot of live revisions, UI event sequence, fingerprints, and per-tab state before dispatch.
pub(crate) type HydrateSnapshot = (
    u64,
    u64,
    u64,
    Option<PhotoFingerprint>,
    Option<VideoFingerprint>,
    BTreeMap<u64, TabHydrateEntry>,
);

/// Selective UI bridge update carrying the latest view state and `[view, panel, tool, comparison]` flags.
pub(crate) type UiBridgeDelta = (UiViewState, [bool; 4]);

/// Extracted document, video, UI bridge, macro recording, per-tab updates, and synced revision updates.
pub(crate) type AgentHubUpdates = (
    Option<Arc<Snapshot>>,
    Option<AgentVideoUpdate>,
    Option<UiBridgeDelta>,
    bool,
    Vec<TabMutation>,
    BTreeMap<String, u64>,
);

/// Result tuple produced by a background AI agent request with optional live UI bridge and tab updates.
pub(crate) type AgentRunOutcome = (
    String,
    Option<Arc<Snapshot>>,
    Option<AgentVideoUpdate>,
    Option<UiBridgeDelta>,
    bool,
    Vec<TabMutation>,
    BTreeMap<String, u64>,
);

/// Per-tab metadata paired with one `parallel.execute` task dispatched on [`ConcurrentAgentHub`].
pub(crate) type ParallelTabMeta = (u64, String, ProjectKind, bool);

/// Combined report, per-tab mutations, and synced revision map returned by `run_parallel_all_tabs_ai`.
pub(crate) type ParallelBatchOutcome = (ParallelRunReport, Vec<TabMutation>, BTreeMap<String, u64>);

/// Saved checkpoint tuple `(name, description, payload)` extracted during checkpoint-preserving hub sync.
pub(crate) type SavedCheckpointTuple = (String, String, SessionPayload);
