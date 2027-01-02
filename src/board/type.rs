use super::*;

/// Selection, raw active-layer alpha, and stored layer mask in report order.
pub(crate) type CoveragePlanes = [Option<CoverageStats>; 3];

/// Stable display label and machine-readable command token from a single registry.
pub(crate) type StackLabel = (&'static str, &'static str);

/// O(1) structural identity tuple for detecting [`VideoSession`] mutations without frame renders.
pub(crate) type VideoFingerprint = (u64, u64, TimelineProject);

pub(crate) type RgbTrial = Option<([f32; 4], Option<ImageBuffer>)>;

pub(crate) type Channel<T> = (SyncSender<Result<T, String>>, Receiver<Result<T, String>>);

#[cfg(not(target_arch = "wasm32"))]
/// One-shot background channel and UI completion callbacks.
pub(crate) type BgTaskSlot<T, C, E> = Option<(Receiver<Result<T, String>>, C, E)>;

#[cfg(not(target_arch = "wasm32"))]
/// Shared mutable state for a non-blocking background task poll loop.
pub(crate) type BgTaskState<T, C, E> = Rc<RefCell<BgTaskSlot<T, C, E>>>;

#[cfg(not(target_arch = "wasm32"))]
/// One-shot per-project worker channel and completion handler.
pub(crate) type TabJobSlot<T, C> = Option<(Receiver<Result<T, String>>, C)>;

#[cfg(not(target_arch = "wasm32"))]
/// Shared mutable poll slot for an isolated per-project async background job.
pub(crate) type TabJobState<T, C> = Rc<RefCell<TabJobSlot<T, C>>>;
