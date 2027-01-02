pub(crate) const DEFAULT_MAX_SESSIONS: usize = 64;
pub(crate) const DEFAULT_MAX_MEMORY_BYTES: usize = 2 * 1024 * 1024 * 1024;
pub(crate) const BYTES_PER_RGBA32F_PIXEL: usize = 16;
pub(crate) const BYTES_PER_F32_MASK_PIXEL: usize = 4;
pub(crate) const ERR_SANDBOX_EMPTY_PATH: &str = "sandbox violation: empty file path";
pub(crate) const ERR_SANDBOX_NUL_BYTE: &str = "sandbox violation: path contains NUL byte";
pub(crate) const ERR_SANDBOX_TRAVERSAL: &str =
    "sandbox violation: parent directory traversal ('..') is forbidden";
pub(crate) const ERR_SANDBOX_OUTSIDE_ROOTS: &str =
    "sandbox violation: path resolves outside configured allowed_roots";
pub(crate) const ERR_SANDBOX_NO_ROOTS: &str =
    "sandbox violation: allowed_roots is empty, all filesystem access denied";
pub(crate) const ERR_BUDGET_SESSIONS: &str = "resource budget exceeded: max_sessions limit reached";
pub(crate) const ERR_BUDGET_MEMORY: &str =
    "resource budget exceeded: max_memory_bytes limit exceeded";
