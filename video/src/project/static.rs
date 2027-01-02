use super::*;

/// Process-wide strictly monotonic identifier counter assigning unique multi-project IDs to [`VideoSession`] instances.
pub(crate) static NEXT_VIDEO_PROJECT_ID: AtomicU64 = AtomicU64::new(1);
