use super::*;

/// Selection, raw active-layer alpha, and stored layer mask in report order.
pub(crate) type CoveragePlanes = [Option<CoverageStats>; 3];

/// Stable display label and machine-readable command token from a single registry.
pub(crate) type StackLabel = (&'static str, &'static str);

pub(crate) type RgbTrial = Option<([f32; 4], Option<ImageBuffer>)>;

pub(crate) type Channel<T> = (SyncSender<Result<T, String>>, Receiver<Result<T, String>>);
