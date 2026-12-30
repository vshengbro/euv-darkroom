use super::*;

/// Backing domain payload stored inside one active agent session.
#[derive(Clone, Debug)]
pub enum SessionPayload {
    /// Multi-layer linear-light photo editing document.
    Photo(Document),
    /// Multi-track non-linear video editing timeline session.
    Video(Box<VideoSession>),
}
