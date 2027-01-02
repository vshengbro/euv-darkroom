#[cfg(not(target_arch = "wasm32"))]
use super::*;

/// Cache key identifying one computed broadcast scopes result by session, revision, dimensions and timestamp bits.
pub(crate) type ScopesCacheKey = (String, u64, usize, usize, usize, u64);

/// Platform-appropriate monotonic timer token for `pipeline.benchmark`.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) type BenchTimer = Instant;

/// Zero-sized fallback timer token on `wasm32` where `std::time::Instant` is unavailable.
#[cfg(target_arch = "wasm32")]
pub(crate) type BenchTimer = ();
