use super::*;

/// Bidirectional thread-safe Studio GUI bridge implementing [`AgentUiBridge`].
#[derive(Clone, Debug, Getter, New)]
pub(crate) struct StudioUiBridge {
    /// Shared synchronized UI view state and transition event queue.
    pub(crate) inner: Arc<Mutex<InMemoryUiBridge>>,
}
