use super::*;

/// Default unrestricted local-filesystem sandbox with generous session and memory budgets.
impl Default for AgentSandboxConfig {
    /// Builds the default sandbox configuration (`allowed_roots = None`, `64` sessions, `2 GiB`).
    ///
    /// # Returns
    /// `Self` - Default sandbox configuration.
    fn default() -> Self {
        Self {
            allowed_roots: None,
            max_sessions: DEFAULT_MAX_SESSIONS,
            max_memory_bytes: DEFAULT_MAX_MEMORY_BYTES,
        }
    }
}

/// Inherent implementation of [`AgentSandboxConfig`].
impl AgentSandboxConfig {
    /// Constructs a sandbox configuration with explicit filesystem roots and resource limits.
    ///
    /// # Arguments
    /// - `Option<Vec<PathBuf>>` - Optional allowlist of permitted filesystem root directories.
    /// - `usize` - Maximum concurrent open sessions (clamped to at least 1).
    /// - `usize` - Maximum estimated pixel memory budget in bytes (clamped to at least 1).
    ///
    /// # Returns
    /// `Self` - Configured sandbox policy.
    pub fn new(
        allowed_roots: Option<Vec<PathBuf>>,
        max_sessions: usize,
        max_memory_bytes: usize,
    ) -> Self {
        Self {
            allowed_roots,
            max_sessions: max_sessions.max(1),
            max_memory_bytes: max_memory_bytes.max(1),
        }
    }

    /// Borrows the configured filesystem root allowlist if sandbox restriction is enabled.
    ///
    /// # Returns
    /// `Option<&[PathBuf]>` - Slice of allowed roots or `None` when unrestricted.
    pub fn allowed_roots(&self) -> Option<&[PathBuf]> {
        let Self { allowed_roots, .. } = self;
        allowed_roots.as_deref()
    }

    /// Validates a file path for reading against the configured sandbox allowlist.
    ///
    /// # Arguments
    /// - `&str` - Candidate local path to read.
    ///
    /// # Returns
    /// `Result<PathBuf, String>` - Validated path or sandbox violation error.
    pub fn validate_read_path(&self, raw: &str) -> Result<PathBuf, String> {
        validate_sandbox_path(self.allowed_roots(), raw, false)
    }

    /// Validates a file or directory path for writing against the configured sandbox allowlist.
    ///
    /// # Arguments
    /// - `&str` - Candidate local path to create or overwrite.
    ///
    /// # Returns
    /// `Result<PathBuf, String>` - Validated path or sandbox violation error.
    pub fn validate_write_path(&self, raw: &str) -> Result<PathBuf, String> {
        validate_sandbox_path(self.allowed_roots(), raw, true)
    }
}
