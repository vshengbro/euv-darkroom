use super::*;

/// Full transactional state snapshot used by `macro.play` to roll back sessions, presets, macros and UI state.
#[derive(Clone, Data, Debug)]
pub(crate) struct MacroBackup {
    /// Saved map of open photo and video sessions.
    pub(crate) sessions: BTreeMap<String, SessionEntry>,
    /// Saved active session ID.
    #[get(skip)]
    pub(crate) active: Option<String>,
    /// Saved monotonic session allocation counter.
    #[get(type(copy))]
    pub(crate) next_num: u64,
    /// Saved pipeline presets map.
    pub(crate) presets: BTreeMap<String, AgentPreset>,
    /// Saved portable macros map.
    pub(crate) macros: BTreeMap<String, AgentMacro>,
    /// Saved Studio UI bridge view state.
    pub(crate) ui_state: UiViewState,
}
