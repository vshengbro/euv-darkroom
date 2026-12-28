use super::*;

/// Entry points for the retained editor and its offline image pipeline.
pub struct Darkroom;

/// A mounted editor with the lifetime of its close and work guards.
#[derive(Data)]
pub struct Studio {
    /// Native or offscreen runtime.
    #[set(skip)]
    pub(crate) app: App,
    /// Mounted editing signals.
    #[get(pub(crate), type(copy))]
    #[get_mut(skip)]
    #[set(skip)]
    pub(crate) desk: Desk,
}
