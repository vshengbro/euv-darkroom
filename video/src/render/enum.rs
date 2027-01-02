use super::*;

/// Session borrow wrapper unifying exclusive `&mut VideoSession` and concurrent `&VideoSession` rendering paths.
pub(crate) enum RenderSessionAccess<'a> {
    /// Exclusive single-session access updating per-session non-locked caches directly.
    Exclusive(&'a mut VideoSession),
    /// Concurrent shared session access synchronizing LUT and source-frame lookups via interior mutability.
    Shared(&'a VideoSession),
}
