use super::*;

/// Validates a path string against optional sandbox roots, rejecting `..` traversal and symlink escapes.
///
/// # Arguments
/// - `Option<&[PathBuf]>` - Configured allowed roots, or `None` when unrestricted.
/// - `&str` - Raw path string.
/// - `bool` - True when validating a write target that may not exist yet.
///
/// # Returns
/// `Result<PathBuf, String>` - Resolved safe path or descriptive sandbox violation.
pub(crate) fn validate_sandbox_path(
    allowed_roots: Option<&[PathBuf]>,
    raw: &str,
    for_write: bool,
) -> Result<PathBuf, String> {
    if raw.is_empty() {
        return Err(ERR_SANDBOX_EMPTY_PATH.to_string());
    }
    if raw.contains('\0') {
        return Err(ERR_SANDBOX_NUL_BYTE.to_string());
    }
    let path: &Path = Path::new(raw);
    let Some(roots) = allowed_roots else {
        return Ok(path.to_path_buf());
    };
    if roots.is_empty() {
        return Err(ERR_SANDBOX_NO_ROOTS.to_string());
    }
    for comp in path.components() {
        if matches!(comp, Component::ParentDir) {
            return Err(format!("{ERR_SANDBOX_TRAVERSAL}: {raw}"));
        }
    }
    let resolved: PathBuf = resolve_path_for_sandbox(path, for_write)?;
    for root in roots {
        let canon_root: PathBuf = canonicalize_root(root);
        if resolved.starts_with(&canon_root) {
            return Ok(resolved);
        }
    }
    Err(format!("{ERR_SANDBOX_OUTSIDE_ROOTS}: {raw}"))
}

/// Resolves a candidate path into canonical form for sandbox prefix comparison.
///
/// # Arguments
/// - `&Path` - Candidate path already verified free of `..` components.
/// - `bool` - True when the final path component may not yet exist on disk.
///
/// # Returns
/// `Result<PathBuf, String>` - Canonicalized target path.
fn resolve_path_for_sandbox(path: &Path, for_write: bool) -> Result<PathBuf, String> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        if !for_write {
            return fs::canonicalize(path)
                .map_err(|_| format!("{ERR_SANDBOX_OUTSIDE_ROOTS}: {}", path.display()));
        }
        if path.exists() {
            return fs::canonicalize(path)
                .map_err(|_| format!("{ERR_SANDBOX_OUTSIDE_ROOTS}: {}", path.display()));
        }
        let mut tail: Vec<PathBuf> = Vec::new();
        let mut cursor: &Path = path;
        while !cursor.exists() {
            let Some(name) = cursor.file_name() else {
                return Err(format!("{ERR_SANDBOX_OUTSIDE_ROOTS}: {}", path.display()));
            };
            tail.push(PathBuf::from(name));
            let Some(parent) = cursor.parent() else {
                return Err(format!("{ERR_SANDBOX_OUTSIDE_ROOTS}: {}", path.display()));
            };
            if parent.as_os_str().is_empty() {
                cursor = Path::new(".");
                break;
            }
            cursor = parent;
        }
        let mut base: PathBuf = fs::canonicalize(cursor)
            .map_err(|_| format!("{ERR_SANDBOX_OUTSIDE_ROOTS}: {}", path.display()))?;
        for seg in tail.into_iter().rev() {
            base.push(seg);
        }
        Ok(base)
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _: bool = for_write;
        Ok(path.to_path_buf())
    }
}

/// Canonicalizes a configured sandbox root when possible, falling back to the raw root path.
///
/// # Arguments
/// - `&Path` - Configured sandbox root directory.
///
/// # Returns
/// `PathBuf` - Canonical root path.
fn canonicalize_root(root: &Path) -> PathBuf {
    #[cfg(not(target_arch = "wasm32"))]
    {
        fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf())
    }
    #[cfg(target_arch = "wasm32")]
    {
        root.to_path_buf()
    }
}

/// Estimates pixel buffer byte footprint for one `width x height` linear RGBA32F image.
///
/// # Arguments
/// - `u32` - Image width in pixels.
/// - `u32` - Image height in pixels.
///
/// # Returns
/// `usize` - Estimated memory footprint in bytes (saturating).
pub(crate) fn estimate_image_bytes(width: u32, height: u32) -> usize {
    (width as usize)
        .saturating_mul(height as usize)
        .saturating_mul(BYTES_PER_RGBA32F_PIXEL)
}

/// Estimates pixel buffer memory footprint for a photo [`Document`].
///
/// # Arguments
/// - `&Document` - Photo document to measure.
///
/// # Returns
/// `usize` - Estimated bytes across all layers, masks and selection coverage.
pub(crate) fn estimate_document_bytes(doc: &Document) -> usize {
    let mut total: usize = 0;
    for layer in doc.layers() {
        let (w, h): (u32, u32) = layer.source_image().dimensions();
        total = total.saturating_add(estimate_image_bytes(w, h));
        if layer.mask().is_some() {
            let mask_bytes: usize = (w as usize)
                .saturating_mul(h as usize)
                .saturating_mul(BYTES_PER_F32_MASK_PIXEL);
            total = total.saturating_add(mask_bytes);
        }
    }
    if let Some(sel) = doc.selection() {
        total = total.saturating_add(sel.len().saturating_mul(BYTES_PER_F32_MASK_PIXEL));
    }
    total
}

/// Estimates pixel buffer memory footprint for a [`VideoSession`].
///
/// # Arguments
/// - `&VideoSession` - Video session to measure.
///
/// # Returns
/// `usize` - Estimated bytes across registered memory frame sources and working canvas.
pub(crate) fn estimate_video_bytes(vs: &VideoSession) -> usize {
    let mut total: usize =
        estimate_image_bytes(vs.get_project().get_width(), vs.get_project().get_height());
    for frames in vs.get_memory_sources().values() {
        for frame in frames.iter() {
            let (w, h): (u32, u32) = frame.dimensions();
            total = total.saturating_add(estimate_image_bytes(w, h));
        }
    }
    total
}

/// Estimates pixel buffer memory footprint for one [`SessionPayload`].
///
/// # Arguments
/// - `&SessionPayload` - Photo or video payload.
///
/// # Returns
/// `usize` - Estimated bytes.
pub(crate) fn estimate_payload_bytes(payload: &SessionPayload) -> usize {
    match payload {
        SessionPayload::Photo(doc) => estimate_document_bytes(doc),
        SessionPayload::Video(vs) => estimate_video_bytes(vs),
    }
}
