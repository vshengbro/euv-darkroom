use super::*;

/// Read a native input without trusting its initial size or allocating past the decoder limit.
///
/// # Arguments
///
/// - `PathBuf` - Selected input.
///
/// # Returns
///
/// - `Result<(PathBuf, Vec<u8>), String>`: File path and source bytes.
pub(crate) fn read_source(path: PathBuf) -> Result<(PathBuf, Vec<u8>), String> {
    let file: File = File::open(&path).map_err(|e: io::Error| source_error(&path, e))?;
    let metadata: fs::Metadata = file
        .metadata()
        .map_err(|e: io::Error| source_error(&path, e))?;
    if !metadata.is_file() {
        return Err(NONREGULAR.into());
    }
    let limit: usize = if suffix(&path) == PROJECT {
        Document::MAX_PROJECT_BYTES
    } else {
        Formats::MAX_INPUT_BYTES
    };
    if metadata.len() > limit as u64 {
        return Err(FILE_LIMIT.into());
    }
    let data: Vec<u8> =
        read_bounded(&file, limit).map_err(|e: io::Error| source_error(&path, e))?;
    Ok((path, data))
}

/// Read until EOF while detecting growth and probing once more at the exact limit.
///
/// # Arguments
///
/// - `R` - Byte stream.
/// - `usize` - Maximum accepted byte count.
///
/// # Returns
///
/// - `io::Result<Vec<u8>>`: Complete bounded contents or a read or limit error.
fn read_bounded<R>(mut input: R, limit: usize) -> io::Result<Vec<u8>>
where
    R: Read,
{
    let mut data: Vec<u8> = Vec::new();
    let mut chunk: [u8; READ_CHUNK_BYTES] = [0; READ_CHUNK_BYTES];
    loop {
        if data.len() == limit {
            let mut extra: [u8; 1] = [0; 1];
            return match input.read(&mut extra) {
                Ok(0) => Ok(data),
                Ok(_) => Err(io::Error::new(io::ErrorKind::InvalidData, FILE_LIMIT)),
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) => Err(e),
            };
        }
        let count: usize = chunk.len().min(limit - data.len());
        let read: usize = match input.read(&mut chunk[..count]) {
            Ok(0) => return Ok(data),
            Ok(read) => read,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        };
        let length: usize = data.len() + read;
        if length > data.capacity() {
            let capacity: usize = data
                .capacity()
                .max(READ_CHUNK_BYTES)
                .saturating_mul(2)
                .min(limit);
            data.try_reserve_exact(capacity - data.len())
                .map_err(io::Error::other)?;
        }
        data.extend_from_slice(&chunk[..read]);
    }
}

/// Attach the selected path to a native I/O error.
///
/// # Arguments
///
/// - `&Path` - Selected input.
/// - `io::Error` - Native I/O failure.
///
/// # Returns
///
/// - `String`: Descriptive path and I/O error.
fn source_error(path: &Path, error: io::Error) -> String {
    format!("{}: {error}", path.display())
}
/// Seek directly to a validated frame window without reading discarded frames.
///
/// # Arguments
///
/// - `&Path` - SER recording.
/// - `SerSelection` - Frame interval and byte order convention.
///
/// # Returns
///
/// - `Result<Vec<Rgba32FImage>, String>`: Selected frames in capture order.
pub(crate) fn read_ser(path: &Path, selection: SerSelection) -> Result<Vec<Rgba32FImage>, String> {
    if suffix(path) != SER_SOURCE {
        return Err(SER_ONLY.into());
    }
    let error: &dyn Fn(io::Error) -> String = &|e: io::Error| source_error(path, e);
    if !fs::metadata(path).map_err(error)?.is_file() {
        return Err(NONREGULAR.into());
    }
    let mut file: File = File::open(path).map_err(error)?;
    let metadata: fs::Metadata = file.metadata().map_err(error)?;
    if !metadata.is_file() {
        return Err(NONREGULAR.into());
    }
    let mut header: [u8; SerWindow::HEADER_SIZE] = [0; SerWindow::HEADER_SIZE];
    file.read_exact(&mut header).map_err(error)?;
    let (first, last, siril): SerSelection = selection;
    let window: SerWindow = SerWindow::parse(&header, metadata.len(), first, last, siril)?;
    file.seek(SeekFrom::Start(window.get_offset()))
        .map_err(error)?;
    let length: usize = window.get_length();
    let mut data: Vec<u8> = Vec::new();
    data.try_reserve_exact(length).map_err(|_| FILE_LIMIT)?;
    data.resize(length, 0);
    file.read_exact(&mut data).map_err(error)?;
    let after: fs::Metadata = file.metadata().map_err(error)?;
    if after.len() != metadata.len() || after.modified().ok() != metadata.modified().ok() {
        return Err(SER_CHANGED.into());
    }
    window.decode(&data)
}
