use super::*;

/// Normalize a file extension without its separator.
///
/// # Arguments
///
/// - `&Path` - Input or destination path.
///
/// # Returns
///
/// - `String`: Lowercase extension.
pub(crate) fn suffix(path: &Path) -> String {
    path.extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase()
}

/// Keep document state for projects, raster layers for PSD/PSB, and composite for image exports.
///
/// # Arguments
///
/// - `&Document` - Document snapshot.
/// - `&str` - Output format.
///
/// # Returns
///
/// - `Result<Vec<u8>, String>`: Encoded project or image bytes.
pub(crate) fn serialize(doc: &Document, extension: &str) -> Result<Vec<u8>, String> {
    if extension == PROJECT {
        doc.encode()
    } else if extension == PSD || extension == PSB {
        let layers: Vec<PsdLayer> = psd_layers(doc)?;
        if extension == PSB {
            Formats::encode_psb(&layers)
        } else {
            Formats::encode_psd(&layers)
        }
    } else {
        Formats::encode(&doc.render(), extension)
    }
}

/// Convert document layers to PSD layers with curves baked and masks kept independent.
///
/// # Arguments
/// - `&Document` - Source document.
///
/// # Returns
/// `Result<Vec<PsdLayer>, String>` - Bottom-to-top PSD layers or a validation error.
fn psd_layers(doc: &Document) -> Result<Vec<PsdLayer>, String> {
    doc.layers()
        .iter()
        .map(|layer: &Layer| {
            let mut converted: PsdLayer = PsdLayer::new(
                layer.get_name_ref().clone(),
                layer.get_visible(),
                layer.get_opacity(),
                psd_blend(layer.get_blend()),
                layer.graded_image(),
            )?
            .with_clipped(layer.get_clipped());
            if let Some(mask) = layer.mask() {
                converted = converted.with_mask(mask.to_vec(), layer.get_mask_enabled())?;
            }
            Ok(converted)
        })
        .collect()
}

/// Translate a document blend mode into its PSD representation across all 27 modes.
///
/// # Arguments
/// - `Blend` - Document compositing mode.
///
/// # Returns
/// `PsdBlend` - Equivalent PSD blend mode.
fn psd_blend(blend: Blend) -> PsdBlend {
    PsdBlend::from_core(blend.to_core_mode())
}

/// Translate a PSD blend mode into its document representation across all 27 modes.
///
/// # Arguments
/// - `PsdBlend` - PSD compositing mode.
///
/// # Returns
/// `Blend` - Equivalent document blend mode.
fn document_blend(blend: PsdBlend) -> Blend {
    Blend::from_core_mode(blend.to_core())
}

/// Build a document from PSD layers without flattening their metadata.
///
/// # Arguments
/// - `Vec<PsdLayer>` - Bottom-to-top PSD layers.
///
/// # Returns
/// `Result<Document, String>` - Imported document or validation error.
fn psd_document(layers: Vec<PsdLayer>) -> Result<Document, String> {
    let layers: Vec<Layer> = layers
        .into_iter()
        .map(|layer: PsdLayer| {
            let mut converted: Layer = Layer::new(
                layer.get_name_ref().clone(),
                layer.get_visible(),
                layer.get_opacity(),
                document_blend(layer.get_blend()),
                layer.get_image().clone(),
            )?
            .with_clipped(layer.get_clipped());
            if let Some(mask) = layer.mask() {
                converted = converted.with_mask(mask.to_vec(), layer.get_mask_enabled())?;
            }
            Ok(converted)
        })
        .collect::<Result<Vec<Layer>, String>>()?;
    Document::from_layers(layers)
}

/// Import one project or PSD/PSB, or add equally sized raster frames as layers.
///
/// # Arguments
///
/// - `I` - Named input byte streams.
/// - `Option<Document>` - Optional document to extend.
///
/// # Returns
///
/// - `Result<Document, String>`: Loaded document or validation failure.
pub(crate) fn import_frames<I>(files: I, mut existing: Option<Document>) -> Result<Document, String>
where
    I: IntoIterator<Item = Result<(PathBuf, Vec<u8>), String>>,
{
    let mut added: Vec<(String, Rgba32FImage)> = Vec::new();
    let mut project: bool = false;
    let mut psd_file: bool = false;
    let mut total: u64 = 0;
    for file in files {
        let (path, data): (PathBuf, Vec<u8>) = file?;
        let extension: String = suffix(&path);
        if project || psd_file {
            return Err(if psd_file { PSD_ONLY } else { SINGLE }.into());
        }
        if extension == PROJECT {
            if existing.is_some() || !added.is_empty() {
                return Err(SINGLE.into());
            }
            existing = Some(Document::decode(&data)?);
            project = true;
            continue;
        }
        if extension == PSD || extension == PSB {
            if existing.is_some() || !added.is_empty() {
                return Err(PSD_ONLY.into());
            }
            let layers: Vec<PsdLayer> = Formats::decode_psd(&data)
                .map_err(|error: String| format!("{} · {error}", path.display()))?;
            existing = Some(psd_document(layers)?);
            psd_file = true;
            continue;
        }
        let name: String = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let frames: Vec<Rgba32FImage> =
            Formats::decode(&data, &extension).map_err(|e: String| format!("{name} · {e}"))?;
        let count: usize = frames.len();
        for (i, frame) in frames.into_iter().enumerate() {
            total = total.saturating_add(frame.as_raw().len() as u64 * 4);
            if total
                > if cfg!(target_arch = "wasm32") {
                    384 << 20
                } else {
                    4u64 << 30
                }
            {
                return Err(FILE_LIMIT.into());
            }
            let title: String = if count > 1 {
                format!("{name} · {}", i + 1)
            } else {
                name.clone()
            };
            if existing.is_none() {
                let mut doc: Document = Document::new(frame)?;
                doc.edit(Edit::Rename(title))?;
                existing = Some(doc);
            } else {
                added.push((title, frame));
            }
        }
    }
    let mut doc: Document = existing.ok_or(NO_FILES)?;
    if !added.is_empty() {
        doc.edit(Edit::AddMany(added))?;
    }
    Ok(doc)
}

#[cfg(not(target_arch = "wasm32"))]
/// Synchronize a temporary file before replacing the chosen destination.
///
/// # Arguments
///
/// - `&Path` - User-selected destination.
/// - `&[u8]` - Complete encoded output.
///
/// # Returns
///
/// - `Result<(), String>`: Write status.
pub(crate) fn write_data(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let parent: &Path = path.parent().ok_or(SYNC_ERROR)?;
    let mut tmp: NamedTempFile =
        NamedTempFile::new_in(parent).map_err(|e: io::Error| e.to_string())?;
    io::Write::write_all(&mut tmp, bytes).map_err(|e: io::Error| e.to_string())?;
    tmp.as_file()
        .sync_all()
        .map_err(|e: io::Error| e.to_string())?;
    tmp.persist(path).map_err(|e: PersistError| e.to_string())?;
    Ok(())
}

/// Extract capture information from the same bytes as a single-file import.
///
/// # Arguments
///
/// - `I` - Files in import order, consumed once without cloning the encoded frames.
/// - `Option<Document>` - Existing document for an append operation.
///
/// # Returns
///
/// - `Result<(Document, CameraInfo), String>` - A document and its original capture metadata, never a mixture of multiple sources.
pub(crate) fn import_photos<I>(
    files: I,
    existing: Option<Document>,
) -> Result<(Document, CameraInfo), String>
where
    I: Iterator<Item = Result<(PathBuf, Vec<u8>), String>>,
{
    let mut single: bool = existing.is_none();
    let mut camera: CameraInfo = Vec::new();
    let doc: Document = import_frames(
        files.inspect(|source: &Result<(PathBuf, Vec<u8>), String>| {
            if single && let Ok((_, bytes)) = source {
                camera = Formats::camera_info(bytes);
            } else {
                camera.clear();
            }
            single = false;
        }),
        existing,
    )?;
    Ok((doc, camera))
}

/// Route chosen files to a master frame slot or a document transaction.
///
/// # Arguments
///
/// - `Desk` - Editor signals.
/// - `usize` - Open, append or calibration slot.
/// - `I` - Selected file streams.
fn load_files<I>(d: Desk, mode: usize, mut files: I)
where
    I: Iterator<Item = Result<(PathBuf, Vec<u8>), String>> + Send + 'static,
{
    if mode >= 2 {
        process(
            d,
            move || {
                let (p, b): (PathBuf, Vec<u8>) = files.next().ok_or(NO_FILES)??;
                if files.next().is_some() {
                    return Err(SINGLE.into());
                }
                let mut images: Vec<Rgba32FImage> = Formats::decode(&b, &suffix(&p))?;
                if images.len() != 1 {
                    return Err(SINGLE.into());
                }
                images.pop().map(Arc::new).ok_or(NO_FILES.to_string())
            },
            move |master: Arc<Rgba32FImage>| {
                d.masters[mode - 2].set(Some(master));
                d.message(CONFIRM);
            },
        );
    } else {
        let Some(snap) = d.shot.try_get_untracked() else {
            return;
        };
        let existing: Option<Document> = (mode == 1).then(|| snap.doc.clone());
        let display: ScreenMapping = if mode == 1 {
            d.screen_mapping()
        } else {
            ScreenMapping::Detect
        };
        process(
            d,
            move || {
                let (doc, camera): (Document, CameraInfo) = import_photos(files, existing)?;
                Ok((compose_for(doc, display), camera))
            },
            move |(snap, camera): (Arc<Snapshot>, CameraInfo)| {
                d.accept(snap, mode == 0);
                if mode == 0 {
                    d.camera.set_if_changed(camera);
                }
            },
        );
    }
}

/// Request inputs after checking for edits that would be lost.
///
/// # Arguments
///
/// - `Desk` - Editor signals.
/// - `usize` - Open, append or calibration slot.
pub(crate) fn open_dialog(d: Desk, mode: usize) {
    if d.busy.get_untracked() {
        d.message(WAIT_MSG);
        return;
    }
    let _: bool = d.replace_guard.set_if_changed(None);
    if mode == 0 && needs_consent(d, Pending::Open) {
        return;
    }
    pick_files(d, mode, None);
}

/// Start a single picker session after the required confirmation has been consumed.
///
/// # Arguments
///
/// - `Desk` - Mounted editor.
/// - `usize` - Replace, append or calibration slot.
/// - `Option<SerSelection>` - Optional partial recording request.
fn pick_files(d: Desk, mode: usize, selection: Option<SerSelection>) {
    #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
    #[cfg(not(target_env = "ohos"))]
    let paths: Vec<PathBuf> = if selection.is_some() {
        FileDialog::new()
            .set_title(SER_PANEL)
            .add_filter(SER_PANEL, &[SER_SOURCE])
            .pick_file()
            .into_iter()
            .collect()
    } else {
        FileDialog::new()
            .set_title(PICK)
            .pick_files()
            .unwrap_or_default()
    };
    #[cfg(not(target_arch = "wasm32"))]
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    #[cfg(any(not(target_os = "linux"), target_env = "ohos"))]
    let paths: Vec<PathBuf> = native_picker(None);
    #[cfg(not(target_arch = "wasm32"))]
    if !paths.is_empty() {
        if let Some(range) = selection {
            if let [path] = paths.as_slice() {
                let input: PathBuf = path.clone();
                process(
                    d,
                    move || {
                        let frames: Vec<Rgba32FImage> = read_ser(&input, range)?;
                        ser_document(&input, range.0, frames).map(compose)
                    },
                    move |snap: Arc<Snapshot>| d.accept(snap, true),
                );
            } else {
                d.message(SER_ONLY);
            }
        } else {
            load_files(d, mode, paths.into_iter().map(read_source));
        }
    }
    #[cfg(target_arch = "wasm32")]
    if let Err(error) = web_picker(d, mode, selection) {
        d.message(&error);
    }
}

/// Produce a machine-readable report without user-supplied layer names or paths.
///
/// # Arguments
///
/// - `&Document` - Committed source of layer state and dimensions.
/// - `CoveragePlanes` - Measurements made from that same document.
///
/// # Returns
///
/// - `Vec<u8>` - Three CSV rows. Missing channels and undefined geometry use blank fields.
pub(crate) fn coverage_csv(doc: &Document, planes: CoveragePlanes) -> Vec<u8> {
    let (width, height): (u32, u32) = doc.active_image().dimensions();
    let total: u64 = u64::from(width) * u64::from(height);
    let layer: usize = doc.active() + 1;
    let active: &Layer = &doc.layers()[doc.active()];
    let flags: [bool; 3] = [true, active.get_visible(), active.get_mask_enabled()];
    let mut output: String = String::from(COVERAGE_HEADER);
    for (i, plane) in planes.into_iter().enumerate() {
        let key: &str = PLANE_KEYS[i];
        let state: &str = if plane.is_some() {
            PLANE_STATES[i][usize::from(flags[i])]
        } else {
            PLANE_STATES[0][0]
        };
        let _: fmt::Result = write!(output, "{key},{state},{layer},{width},{height}");
        if let Some(stats) = plane {
            let positive: u64 = stats.get_positive();
            let full: u64 = stats.get_full();
            let area: f64 = stats.get_area();
            let _: fmt::Result = write!(
                output,
                ",{},{},{full},{positive},{area},{}",
                total - positive,
                positive - full,
                100.0 * area / total as f64
            );
            if let (Some([x, y, w, h]), Some([cx, cy])) = (stats.get_bounds(), stats.get_center()) {
                let _: fmt::Result = write!(output, ",{x},{y},{w},{h},{cx},{cy}");
            } else {
                output.push_str(",,,,,,");
            }
        } else {
            output.push_str(",,,,,,,,,,,,");
        }
        output.push_str("\r\n");
    }
    output.into_bytes()
}

/// Save a committed document as a project, layered PSD/PSB or raster export through the host.
///
/// # Arguments
///
/// - `Desk` - Editor signals.
/// - `&'static str` - Requested file extension.
pub(crate) fn save_as(d: Desk, extension: &'static str) {
    save_media(d, extension, 0);
}

/// Capture an export transaction before opening the system dialog.
///
/// # Arguments
///
/// - `Desk` - Mounted editor.
/// - `&'static str` - Requested extension.
/// - `u32` - Milliseconds per animation frame; zero for static formats.
pub(crate) fn save_media(d: Desk, extension: &'static str, interval: u32) {
    export_media(d, extension, interval, None);
}

/// Save the current analysis only while it belongs to the published document.
///
/// # Arguments
///
/// - `Desk` - Mounted editor.
pub(crate) fn save_coverage(d: Desk) {
    if let Some(Some(Reading::Coverage(planes, _))) = d.reading.try_get_untracked() {
        export_media(d, STACK_CSV_EXT, 0, Some(planes));
    }
}

/// Share the host dialog, preview guard and download path for all exports.
///
/// # Arguments
///
/// - `Desk` - Mounted editor.
/// - `&'static str` - Required file suffix.
/// - `u32` - Animation frame interval in milliseconds.
/// - `Option<CoveragePlanes>` - Frozen channel readings for a coverage CSV.
fn export_media(d: Desk, extension: &'static str, interval: u32, planes: Option<CoveragePlanes>) {
    let _: bool = d.replace_guard.set_if_changed(None);
    if d.busy.get_untracked() {
        d.message(WAIT_MSG);
        return;
    }
    if d.draft.get_untracked().is_some() {
        d.message(PREVIEW_ONLY);
        return;
    }
    let report: bool = extension == STACK_CSV_EXT && planes.is_none();
    let suggested: String = if planes.is_some() {
        COVERAGE_NAME.into()
    } else if report {
        STACK_CSV_NAME.into()
    } else {
        format!("Darkroom.{extension}")
    };
    let Some(snap) = d.shot.try_get_untracked() else {
        return;
    };
    #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
    #[cfg(not(target_env = "ohos"))]
    let target: Option<PathBuf> = FileDialog::new()
        .set_title(SAVE_TITLE)
        .set_file_name(&suggested)
        .add_filter(extension, &[extension])
        .save_file();
    #[cfg(not(target_arch = "wasm32"))]
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    #[cfg(any(not(target_os = "linux"), target_env = "ohos"))]
    let target: Option<PathBuf> = native_picker(Some(&suggested)).pop();
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(path) = target {
        if suffix(&path) != extension {
            d.message(EXTENSION_ERROR);
            return;
        }
        process(
            d,
            move || {
                if let Some(stats) = planes {
                    return batch::write_new(&path, &coverage_csv(&snap.doc, stats));
                }
                if report {
                    return batch::write_new(
                        &path,
                        &snap.stack.as_ref().ok_or(REPORT_MISSING)?.csv(),
                    );
                }
                let data: Vec<u8> = if extension == filmstrip::GIF {
                    filmstrip::encode(&snap.doc, interval)?
                } else {
                    serialize(&snap.doc, extension)?
                };
                write_data(&path, &data)
            },
            move |(): ()| {
                if extension == PROJECT {
                    d.dirty.set(false);
                }
                d.message(if report { REPORT_SAVED } else { SAVED });
            },
        );
    }
    #[cfg(target_arch = "wasm32")]
    if extension == filmstrip::GIF {
        let ctx: Context = Context::current();
        d.busy.set(true);
        d.message(WORK);
        spawn_local(async move {
            let result: Result<Uint8Array, String> =
                filmstrip::web_animation(&snap.doc, interval).await;
            Context::with(ctx, move || {
                d.busy.set(false);
                match result.and_then(|data: Uint8Array| web_save(&suggested, &data)) {
                    Ok(()) => d.message(SAVED),
                    Err(error) => d.message(&error),
                }
            });
            Context::notify_frame_needed();
        });
        return;
    }
    #[cfg(target_arch = "wasm32")]
    let bytes: Result<Vec<u8>, String> = if let Some(stats) = planes {
        Ok(coverage_csv(&snap.doc, stats))
    } else if report {
        snap.stack
            .as_ref()
            .map(StackReport::csv)
            .ok_or_else(|| REPORT_MISSING.into())
    } else {
        serialize(&snap.doc, extension)
    };
    #[cfg(target_arch = "wasm32")]
    match bytes.and_then(|data: Vec<u8>| web_save(&suggested, &Uint8Array::from(data.as_slice()))) {
        Ok(()) => {
            if extension == PROJECT {
                d.dirty.set(false);
            }
            d.message(if report { REPORT_DOWNLOAD } else { SAVED });
        }
        Err(error) => d.message(&error),
    }
}

#[cfg(not(target_arch = "wasm32"))]
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
#[cfg(any(not(target_os = "linux"), target_env = "ohos"))]
/// Present the platform file picker outside the desktop and browser paths.
///
/// # Arguments
///
/// - `Option<&str>` - Suggested name for saving, absent when opening.
///
/// # Returns
///
/// - `Vec<PathBuf>`: Chosen paths or an empty list on cancellation.
fn native_picker(name: Option<&str>) -> Vec<PathBuf> {
    let opts: FileDialogOptions = if let Some(title) = name {
        let mut opts: FileDialogOptions =
            FileDialogOptions::new(FileDialogMode::SaveFile, SAVE_TITLE.to_owned());
        opts.set_default_name(title.to_owned());
        opts
    } else {
        FileDialogOptions::new(FileDialogMode::OpenFiles, PICK.to_owned())
    };
    let result: FileDialogResult =
        PlatformServiceHub::new(Context::current_platform()).present_file_dialog(&opts);
    result.get_paths().iter().map(PathBuf::from).collect()
}

#[cfg(target_arch = "wasm32")]
/// Create a typed browser element for local file access.
///
/// # Arguments
///
/// - `&str` - Element tag.
///
/// # Returns
///
/// - `Result<T, String>`: Typed DOM element or browser error.
fn element<T>(tag: &str) -> Result<T, String>
where
    T: JsCast,
{
    window()
        .and_then(|win: Window| win.document())
        .and_then(|doc: WebDocument| doc.create_element(tag).ok())
        .and_then(|e: Element| e.dyn_into().ok())
        .ok_or_else(|| WEB_ERROR.to_owned())
}

#[cfg(target_arch = "wasm32")]
/// Connect the browser file selection event to the import pipeline.
///
/// # Arguments
///
/// - `Desk` - Editor signals.
/// - `usize` - Open, append or calibration slot.
/// - `Option<SerSelection>` - Optional recording interval.
///
/// # Returns
///
/// - `Result<(), String>`: Picker initialization status.
fn web_picker(d: Desk, mode: usize, selection: Option<SerSelection>) -> Result<(), String> {
    let input: HtmlInputElement = element(WEB_OPEN)?;
    input.set_type(WEB_FILE);
    input.set_multiple(mode < 2 && selection.is_none());
    if selection.is_some() {
        input.set_accept(SER_ACCEPT);
    }
    input.set_hidden(true);
    input
        .owner_document()
        .and_then(|doc: WebDocument| doc.body())
        .ok_or(WEB_ERROR)?
        .append_child(&input)
        .map_err(|_: JsValue| WEB_ERROR)?;
    let ctx: Context = Context::current();
    let initial: Option<Arc<Snapshot>> = d.shot.try_get_untracked();
    let epoch: u64 = d.preview_epoch.get_untracked();
    let callback: JsValue = Closure::once_into_js(move |event: WebEvent| {
        let Some(picker) = event
            .current_target()
            .and_then(|t: EventTarget| t.dyn_into::<HtmlInputElement>().ok())
        else {
            return;
        };
        picker.set_onchange(None);
        picker.set_oncancel(None);
        picker.remove();
        if event.type_() == WEB_CANCEL {
            return;
        }
        if let Some(range) = selection
            && current_ser(d).ok() != Some(range)
        {
            d.message(RETRY_SER);
            return;
        }
        if mode == 0
            && (d.preview_epoch.get_untracked() != epoch
                || !initial
                    .as_ref()
                    .zip(d.shot.try_get_untracked())
                    .is_some_and(|(a, b): (&Arc<Snapshot>, Arc<Snapshot>)| Arc::ptr_eq(a, &b)))
        {
            d.message(PROTECT);
            return;
        }
        let Some(files) = picker.files() else {
            return;
        };
        if files.length() == 0 || d.busy.get_untracked() {
            return;
        }
        d.busy.set(true);
        d.message(WORK);
        spawn_local(async move {
            if let Some(range) = selection {
                let result: Result<(PathBuf, SerWindow, Vec<u8>), String> =
                    web_ser(files, range).await;
                Context::with(ctx, move || {
                    d.busy.set(false);
                    match result {
                        Ok((path, window, payload)) => process(
                            d,
                            move || {
                                let frames: Vec<Rgba32FImage> = window.decode(&payload)?;
                                ser_document(&path, range.0, frames).map(compose)
                            },
                            move |snap: Arc<Snapshot>| d.accept(snap, true),
                        ),
                        Err(e) => d.message(&e),
                    }
                });
                Context::notify_frame_needed();
                return;
            }
            let result: Result<Vec<(PathBuf, Vec<u8>)>, String> = web_read(files).await;
            Context::with(ctx, move || {
                d.busy.set(false);
                match result {
                    Ok(files) => load_files(d, mode, files.into_iter().map(Ok)),
                    Err(e) => d.message(&e),
                }
            });
            Context::notify_frame_needed();
        });
    });
    input.set_onchange(Some(callback.unchecked_ref()));
    input.set_oncancel(Some(callback.unchecked_ref()));
    input.click();
    Ok(())
}

#[cfg(target_arch = "wasm32")]
/// Copy selected browser files into bounded local buffers.
///
/// # Arguments
///
/// - `FileList` - Browser selection.
///
/// # Returns
///
/// - `Result<Vec<(PathBuf, Vec<u8>)>, String>`: Named byte buffers.
async fn web_read(files: FileList) -> Result<Vec<(PathBuf, Vec<u8>)>, String> {
    let mut result: Vec<(PathBuf, Vec<u8>)> = Vec::new();
    let mut size: f64 = 0.0;
    for index in 0..files.length() {
        let file: File = files.item(index).ok_or(WEB_ERROR)?;
        size += file.size();
        if size > 256.0 * 1024.0 * 1024.0 {
            return Err(FILE_LIMIT.into());
        }
        let raw: JsValue = JsFuture::from(file.array_buffer())
            .await
            .map_err(|_: JsValue| WEB_ERROR)?;
        result.push((PathBuf::from(file.name()), Uint8Array::new(&raw).to_vec()));
    }
    Ok(result)
}

#[cfg(target_arch = "wasm32")]
/// Trigger a local download and release its temporary object URL.
///
/// # Arguments
///
/// - `&str` - Suggested file name.
/// - `&Uint8Array` - Encoded image or project.
///
/// # Returns
///
/// - `Result<(), String>`: Download request status.
fn web_save(name: &str, data: &Uint8Array) -> Result<(), String> {
    let link: HtmlAnchorElement = element(WEB_A)?;
    let parts: Array = Array::new();
    parts.push(data);
    let blob: Blob = Blob::new_with_u8_array_sequence(&parts).map_err(|_: JsValue| WEB_ERROR)?;
    let url: String = Url::create_object_url_with_blob(&blob).map_err(|_: JsValue| WEB_ERROR)?;
    link.set_href(&url);
    link.set_download(name);
    link.click();
    Context::current().schedule_timeout(1200, move || {
        let _: Result<(), JsValue> = Url::revoke_object_url(&url);
    });
    Ok(())
}

/// Only present an action; a prompt never grants permission by itself.
///
/// # Arguments
///
/// - `Desk` - Window owning the document.
/// - `Pending` - Replacement needing explicit consent.
///
/// # Returns
///
/// - `bool` - Whether to postpone the requested action.
fn needs_consent(d: Desk, action: Pending) -> bool {
    if d.dirty.get_untracked() || d.draft.get_untracked().is_some() {
        d.replace_guard.set(Some(action));
        d.message(PROTECT);
        return true;
    }
    false
}

/// Validate a new canvas before asking to discard any edits.
///
/// # Arguments
///
/// - `Desk` - Mounted editor.
pub(crate) fn new_canvas(d: Desk) {
    let _: bool = d.replace_guard.set_if_changed(None);
    if d.busy.get_untracked() {
        d.message(WAIT_MSG);
        return;
    }
    match dimensions(&d.width.get_untracked(), &d.height.get_untracked()) {
        Ok((w, h)) => {
            let action: Pending = Pending::Create(w, h);
            if !needs_consent(d, action) {
                create_blank(d, w, h);
            }
        }
        Err(msg) => d.message(&msg),
    }
}

/// Replace the document only after a blank canvas has been built successfully.
///
/// # Arguments
///
/// - `Desk` - Mounted editor.
/// - `u32` - Validated width.
/// - `u32` - Validated height.
fn create_blank(d: Desk, w: u32, h: u32) {
    process(
        d,
        move || Document::new(Rgba32FImage::new(w, h)).map(compose),
        move |snap: Arc<Snapshot>| d.accept(snap, true),
    );
}

/// Reject stale callbacks and consume consent before dispatching fallible work.
///
/// # Arguments
///
/// - `Desk` - Mounted editor.
/// - `Pending` - Action named on the clicked button.
fn confirm_discard(d: Desk, action: Pending) {
    if d.replace_guard.get_untracked() != Some(action) {
        return;
    }
    let _: bool = d.replace_guard.set_if_changed(None);
    if d.busy.get_untracked() {
        d.message(WAIT_MSG);
        return;
    }
    match action {
        Pending::Open => pick_files(d, 0, None),
        Pending::Ser(first, last, siril) => {
            let expected: SerSelection = (first, last, siril);
            if current_ser(d).ok() == Some(expected) {
                pick_files(d, 0, Some(expected));
            } else {
                d.message(RETRY_SER);
            }
        }
        Pending::Create(w, h) => {
            match dimensions(&d.width.get_untracked(), &d.height.get_untracked()) {
                Ok(size) if size == (w, h) => create_blank(d, w, h),
                Ok(_) => d.message(RETRY_CREATE),
                Err(msg) => d.message(&msg),
            }
        }
        Pending::Close => {
            d.clear_draft();
            d.dirty.set(false);
            let _: bool = d.extras.tabs.update(|tabs: &mut Vec<DocumentTab>| {
                for tab in tabs.iter_mut() {
                    tab.dirty = false;
                }
                true
            });
            let mut vs: VideoSession = d.extras.video.get_untracked();
            if vs.is_dirty() {
                vs.mark_saved();
                let _: bool = d.extras.video.set(vs);
            }
            Context::current().request_exit();
        }
        Pending::CloseTab(idx) => {
            d.close_doc_tab(idx, true);
        }
    }
}

/// Render a single-use, action-specific warning without moving the top toolbar.
///
/// # Arguments
///
/// - `Desk` - Editor with a pending request.
/// - `Pending` - Action to name in the destructive button.
///
/// # Returns
///
/// - `NodeId` - Confirmation controls.
pub(crate) fn confirm_bar(d: Desk, action: Pending) -> NodeId {
    let name: &str = match action {
        Pending::Open => DROP_OPEN,
        Pending::Ser(_, _, _) => DROP_SER,
        Pending::Create(_, _) => DROP_NEW,
        Pending::Close | Pending::CloseTab(_) => DROP_CLOSE,
    };
    row(vec![
        title(UNSAVED),
        spacer(),
        button(KEEP_EDITING, true, move || {
            let _: bool = d.replace_guard.set_if_changed(None);
            d.message(KEEP_EDITING);
        }),
        button(name, false, move || confirm_discard(d, action)),
    ])
}
/// Parse inclusive frame numbers for a single recording.
///
/// # Arguments
///
/// - `&str` - One-based start.
/// - `&str` - One-based end.
/// - `bool` - Use the Siril byte order convention.
///
/// # Returns
///
/// - `Result<SerSelection, String>`: Validated range and convention.
pub(crate) fn ser_selection(first: &str, last: &str, siril: bool) -> Result<SerSelection, String> {
    let frame: fn(&str) -> Result<u32, &'static str> = |value: &str| {
        value
            .trim()
            .parse::<u32>()
            .map_err(|_: ParseIntError| SER_RANGE_ERROR)
    };
    let start: u32 = frame(first)?;
    let end: u32 = frame(last)?;
    if start == 0 || start > end {
        return Err(SER_RANGE_ERROR.into());
    }
    Ok((start, end, siril))
}

/// Generate source labels for both editable layers and recording-only reports.
///
/// # Arguments
///
/// - `&Path` - Recording file.
/// - `u32` - First absolute one-based frame number.
///
/// # Returns
///
/// - `impl Iterator<Item = String>` - Labels in capture order, bounded by the frame number type.
pub(crate) fn ser_names(path: &Path, first: u32) -> impl Iterator<Item = String> {
    let name: String = path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    (first..=u32::MAX).map(move |index: u32| format!("{name} · {index}"))
}

/// Preserve frame numbers from the original sequence in layer names.
///
/// # Arguments
///
/// - `&Path` - Recording path.
/// - `u32` - First selected frame.
/// - `Vec<Rgba32FImage>` - Frames decoded in capture order.
///
/// # Returns
///
/// - `Result<Document, String>`: One layer per selected frame.
pub(crate) fn ser_document(
    path: &Path,
    first: u32,
    frames: Vec<Rgba32FImage>,
) -> Result<Document, String> {
    let mut sources: Zip<_, IntoIter<Rgba32FImage>> = ser_names(path, first).zip(frames);
    let (label, image): (String, Rgba32FImage) = sources.next().ok_or(NO_FILES)?;
    let mut doc: Document = Document::new(image)?;
    doc.edit(Edit::Rename(label))?;
    let rest: Vec<(String, Rgba32FImage)> = sources.collect();
    if !rest.is_empty() {
        doc.edit(Edit::AddMany(rest))?;
    }
    Ok(doc)
}
/// Read the range fields without subscribing the toolbar to edits.
///
/// # Arguments
///
/// - `Desk` - Editor signals.
///
/// # Returns
///
/// - `Result<SerSelection, String>`: Current validated request.
fn current_ser(d: Desk) -> Result<SerSelection, String> {
    ser_selection(
        &d.ser_start.get_untracked(),
        &d.ser_end.get_untracked(),
        d.ser_order.get_untracked() == 0,
    )
}

/// Require new consent for each change of range or sample convention.
///
/// # Arguments
///
/// - `Desk` - Editor signals.
pub(crate) fn open_ser(d: Desk) {
    if d.busy.get_untracked() {
        d.message(WAIT_MSG);
        return;
    }
    let _: bool = d.replace_guard.set_if_changed(None);
    match current_ser(d) {
        Ok((first, last, siril)) => {
            if !needs_consent(d, Pending::Ser(first, last, siril)) {
                pick_files(d, 0, Some((first, last, siril)));
            }
        }
        Err(e) => d.message(&e),
    }
}
#[cfg(target_arch = "wasm32")]
/// Read the validated byte span from a browser file without copying its other frames.
///
/// # Arguments
///
/// - `&Blob` - Recording handle.
/// - `u64` - Start byte.
/// - `usize` - Required byte count.
///
/// # Returns
///
/// - `Result<Vec<u8>, String>`: Exact bytes or an error for a short slice.
async fn web_slice(file: &Blob, offset: u64, length: usize) -> Result<Vec<u8>, String> {
    let end: u64 = offset.checked_add(length as u64).ok_or(FILE_LIMIT)?;
    let slice: Blob = file
        .slice_with_f64_and_f64(offset as f64, end as f64)
        .map_err(|_: JsValue| WEB_ERROR)?;
    if slice.size() != length as f64 {
        return Err(SER_CHANGED.into());
    }
    let buffer: JsValue = JsFuture::from(slice.array_buffer())
        .await
        .map_err(|_: JsValue| WEB_ERROR)?;
    let bytes: Uint8Array = Uint8Array::new(&buffer);
    if bytes.length() as usize != length {
        return Err(SER_CHANGED.into());
    }
    Ok(bytes.to_vec())
}

#[cfg(target_arch = "wasm32")]
/// Resolve frame offsets before requesting any browser payload bytes.
///
/// # Arguments
///
/// - `FileList` - Selected recording.
/// - `SerSelection` - One-based bounds and sample convention.
///
/// # Returns
///
/// - `Result<(PathBuf, SerWindow, Vec<u8>), String>`: Recording name, decoding plan and payload.
async fn web_ser(
    files: FileList,
    selection: SerSelection,
) -> Result<(PathBuf, SerWindow, Vec<u8>), String> {
    let file: File = files.item(0).ok_or(SER_ONLY)?;
    let path: PathBuf = PathBuf::from(file.name());
    if files.length() != 1 || suffix(&path) != SER_SOURCE {
        return Err(SER_ONLY.into());
    }
    let size: f64 = file.size();
    if !(0.0..=9_007_199_254_740_991.0).contains(&size) || size.fract() != 0.0 {
        return Err(FILE_LIMIT.into());
    }
    let header: Vec<u8> = web_slice(&file, 0, SerWindow::HEADER_SIZE).await?;
    let (first, last, siril): SerSelection = selection;
    let plan: SerWindow = SerWindow::parse(&header, size as u64, first, last, siril)?;
    let payload: Vec<u8> = web_slice(&file, plan.get_offset(), plan.get_length()).await?;
    Ok((path, plan, payload))
}
