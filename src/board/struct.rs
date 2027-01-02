use super::*;

#[derive(Clone)]
pub(crate) struct Snapshot {
    pub(crate) doc: Document,
    pub(crate) buffer: ImageBuffer,
    pub(crate) mapped: Option<ImageBuffer>,
    pub(crate) hist: [[u32; 256]; 3],
    pub(crate) hist_texture: ImageBuffer,
    pub(crate) ants_texture: Option<ImageBuffer>,
    pub(crate) rubylith_texture: Option<ImageBuffer>,
    pub(crate) render_ms: f32,
    pub(crate) range: Option<LinearRange>,
    pub(crate) description: String,
    pub(crate) stack: Option<StackReport>,
}

/// Saved state for one open multi-project studio tab (Photo or Video).
#[derive(Clone)]
pub(crate) struct DocumentTab {
    /// Stable monotonic project identifier used by tab jobs and agent sessions (`proj-{id}`).
    pub(crate) id: u64,
    /// Media domain owned by this tab (`Photo` or `Video`).
    pub(crate) kind: ProjectKind,
    /// Display title for this project tab.
    pub(crate) title: String,
    /// Photo document, history stack, and cached display textures (`Arc` O(1) switch).
    pub(crate) snapshot: Arc<Snapshot>,
    /// Independent multi-track video session for Video tabs (`Arc` preserves stable cache identity).
    pub(crate) video: Option<Arc<VideoSession>>,
    /// Cached rendered video playhead frame for instant `< 2ms` video tab switches.
    pub(crate) video_frame: Option<ImageBuffer>,
    /// Initial baseline texture for Before/After comparison.
    pub(crate) before: ImageBuffer,
    /// Optional auto-stretch display texture.
    pub(crate) stretch: Option<ImageBuffer>,
    /// Capture EXIF/FITS camera metadata.
    pub(crate) camera: CameraInfo,
    /// Whether this tab has uncommitted edits.
    pub(crate) dirty: bool,
    /// Saved viewport zoom multiplier for this tab.
    pub(crate) zoom: f32,
    /// Saved viewport pan offset for this tab.
    pub(crate) pan: (f32, f32),
    /// Per-tab pixel coordinate ruler toggle.
    pub(crate) show_rulers: bool,
    /// Per-tab composition guide mode.
    pub(crate) guide_mode: CanvasGuideMode,
    /// Per-tab active interactive canvas tool index.
    pub(crate) active_tool: usize,
    /// Estimated single-process RAM footprint in bytes for this tab.
    pub(crate) ram_bytes: u64,
    /// Latest measured render duration in milliseconds.
    pub(crate) render_ms: f32,
}

/// Isolated background worker job metadata scoped to one project tab.
#[derive(Clone)]
pub(crate) struct ProjectJobState {
    /// Stable project tab ID owning this background job.
    pub(crate) tab_id: u64,
    /// Localized status label shown in the progress indicator.
    pub(crate) label: String,
    /// Progress fraction (`0.0..=1.0`).
    pub(crate) progress: f32,
    /// Cooperative cancel token independent of sibling project tabs.
    pub(crate) cancel: Arc<AtomicBool>,
}

/// Completion telemetry for a single project tab executed inside a parallel AI batch.
#[derive(Clone, Debug)]
pub(crate) struct ParallelTabEntry {
    /// Stable project tab identifier (`proj-{tab_id}`).
    pub(crate) tab_id: u64,
    /// Project display title at run time.
    pub(crate) title: String,
    /// Project media domain.
    pub(crate) kind: ProjectKind,
    /// Whether the AI tool/recipe succeeded on this tab.
    pub(crate) ok: bool,
    /// Individual task duration in milliseconds.
    pub(crate) elapsed_ms: f64,
    /// Concise per-project outcome summary.
    pub(crate) summary: String,
}

/// Aggregated multi-project parallel AI execution summary with wall-clock speedup metrics.
#[derive(Clone, Debug)]
pub(crate) struct ParallelRunReport {
    /// Name of the executed multi-tab AI preset.
    pub(crate) preset_label: String,
    /// Count of tabs that succeeded.
    pub(crate) completed: usize,
    /// Total count of open tabs executed.
    pub(crate) total: usize,
    /// End-to-end wall-clock execution duration in milliseconds.
    pub(crate) wall_ms: f64,
    /// Sum of individual tab task durations in milliseconds.
    pub(crate) sum_task_ms: f64,
    /// Measured parallel speedup (`sum_task_ms / wall_ms`).
    pub(crate) speedup: f64,
    /// Ordered per-project completion rows.
    pub(crate) entries: Vec<ParallelTabEntry>,
}

#[derive(Clone, Data)]
pub(crate) struct StackReport {
    pub(crate) frames: Vec<StackFrame>,
    pub(crate) method: StackLabel,
    pub(crate) registration: StackLabel,
    #[get(type(copy))]
    pub(crate) scope: StackScope,
    pub(crate) options: StackOptions,
    #[get(type(copy))]
    pub(crate) manual: bool,
    #[get(type(copy))]
    pub(crate) used: usize,
    #[get(type(copy))]
    pub(crate) blank: usize,
}

#[derive(Clone)]
pub(crate) struct StackFrame {
    pub(crate) layer: usize,
    pub(crate) name: String,
    pub(crate) decision: FrameDecision,
    pub(crate) quality: f32,
    pub(crate) offset: Offset,
}

pub(crate) struct PendingJob {
    pub(crate) poll: Option<Box<dyn FnMut() -> bool>>,
    /// Only a speculative proof can have a successor waiting for its worker.
    pub(crate) next_proof: Option<Box<dyn FnOnce()>>,
    pub(crate) timer: Option<u64>,
    pub(crate) context: Option<Context>,
}

/// Modular state group for commercial 2-in-1 Video, Scopes, Agent, Theme, Modals and Pro Panels.
#[derive(Clone, Copy, Data)]
pub(crate) struct StudioExtras {
    /// Active top-level workspace (`Photo`, `VideoStudio`, `Scopes`, `Agent`).
    #[get(type(copy))]
    pub(crate) workspace: Signal<WorkspaceMode>,
    /// Light theme toggle (false = Dark/Obsidian/HighContrast, true = Light theme).
    #[get(type(copy))]
    pub(crate) light_theme: Signal<bool>,
    /// Active studio theme preset (`Dark`, `Light`, `Obsidian`, `HighContrast`).
    #[get(type(copy))]
    pub(crate) studio_theme: Signal<StudioTheme>,
    /// Active bilingual interface language (`Zh` or `En`).
    #[get(type(copy))]
    pub(crate) locale: Signal<StudioLocale>,
    /// Shared 16-way sharded multi-project LRU frame cache (256 MiB global / 128 MiB per-project).
    #[get(type(copy))]
    pub(crate) video_cache: Signal<Arc<VideoWorkspaceCache>>,
    /// Shared bounded streaming decoder pool reused across all open Video project tabs.
    #[get(type(copy))]
    pub(crate) video_pool: Signal<Arc<StreamingDecoderPool>>,
    /// Cross-platform multi-track video editing session.
    #[get(type(copy))]
    pub(crate) video: Signal<VideoSession>,
    /// Cached rendered video playhead frame for non-blanking viewport display.
    #[get(type(copy))]
    pub(crate) video_frame: Signal<Option<ImageBuffer>>,
    /// Active video playback state.
    #[get(type(copy))]
    pub(crate) video_playing: Signal<bool>,
    /// Currently selected clip ID in the multi-track timeline.
    #[get(type(copy))]
    pub(crate) video_clip: Signal<u64>,
    /// Video viewport zoom multiplier.
    #[get(type(copy))]
    pub(crate) video_zoom: Signal<f32>,
    /// Video viewport pan offset.
    #[get(type(copy))]
    pub(crate) video_pan: Signal<(f32, f32)>,
    /// Editable JSON request text in the AI Agent Console.
    #[get(type(copy))]
    pub(crate) agent_input: Signal<String>,
    /// Last formatted JSON response shown in the AI Agent Console.
    #[get(type(copy))]
    pub(crate) agent_output: Signal<String>,
    /// Selected tool category tab in the AI Agent Console.
    #[get(type(copy))]
    pub(crate) agent_category: Signal<usize>,
    /// Pro Develop / Denoise / Optics sub-panel toggle.
    #[get(type(copy))]
    pub(crate) pro_grade: Signal<bool>,
    /// Pro Channels / Transform / Gradient sub-panel toggle.
    #[get(type(copy))]
    pub(crate) pro_tools: Signal<bool>,
    /// Pro Astro Drizzle / Deconvolution / Comet sub-panel toggle.
    #[get(type(copy))]
    pub(crate) pro_astro: Signal<bool>,
    /// Toggle showing all 27 Photoshop blend modes in Layers panel.
    #[get(type(copy))]
    pub(crate) more_blends: Signal<bool>,
    /// Latest computed visual broadcast scopes.
    #[get(type(copy))]
    pub(crate) scopes: Signal<Option<Arc<ImageScopes>>>,
    /// Pre-rasterized GPU textures for all five broadcast scopes.
    #[get(type(copy))]
    pub(crate) scope_textures: Signal<Option<Arc<ScopeTextures>>>,
    /// Latest measured star field FWHM/HFR diagnostics.
    #[get(type(copy))]
    pub(crate) stars_report: Signal<Option<Arc<StarFieldReport>>>,
    /// Sky normalization mode for astro stacking (`0=None`, `1=Additive`, `2=Multiplicative`).
    #[get(type(copy))]
    pub(crate) sky_norm: Signal<usize>,
    /// Warping resampling kernel (`0=Bilinear`, `1=Bicubic`, `2=Lanczos3`).
    #[get(type(copy))]
    pub(crate) resample: Signal<usize>,
    /// Active interactive Liquify mode (`0=Push, 1=Bloat, 2=Pucker, 3=TwirlCw, 4=TwirlCcw`).
    #[get(type(copy))]
    pub(crate) liquify_mode: Signal<usize>,
    /// Whether the bottom dockable broadcast scopes drawer is visible.
    #[get(type(copy))]
    pub(crate) scopes_dock: Signal<bool>,
    /// Whether the left compact tool dock is visible on desktop viewports.
    #[get(type(copy))]
    pub(crate) tool_dock: Signal<bool>,
    /// Whether scopes auto-refresh when photo or video frames update.
    #[get(type(copy))]
    pub(crate) auto_scopes: Signal<bool>,
    /// Horizontal splitter ratio percentage for the workspace primary pane (`55.0..=82.0`).
    #[get(type(copy))]
    pub(crate) split_ratio: Signal<f32>,
    /// Open multi-document tabs.
    #[get(type(copy))]
    pub(crate) tabs: Signal<Vec<DocumentTab>>,
    /// Index of the active document tab.
    #[get(type(copy))]
    pub(crate) active_tab: Signal<usize>,
    /// Monotonic counter for naming newly created document tabs.
    #[get(type(copy))]
    pub(crate) next_tab_id: Signal<u64>,
    /// Open flag for the `Cmd/Ctrl+K` Command Palette modal.
    #[get(type(copy))]
    pub(crate) cmd_open: Signal<bool>,
    /// Open flag for the Keyboard Shortcuts modal.
    #[get(type(copy))]
    pub(crate) shortcuts_open: Signal<bool>,
    /// Open flag for the New Document modal.
    #[get(type(copy))]
    pub(crate) new_doc_open: Signal<bool>,
    /// Open flag for the Resize Image modal.
    #[get(type(copy))]
    pub(crate) resize_open: Signal<bool>,
    /// Open flag for the Canvas Size modal.
    #[get(type(copy))]
    pub(crate) canvas_size_open: Signal<bool>,
    /// Open flag for the Advanced Export modal.
    #[get(type(copy))]
    pub(crate) export_open: Signal<bool>,
    /// Open flag for the Preferences modal.
    #[get(type(copy))]
    pub(crate) prefs_open: Signal<bool>,
    /// Visibility signal for the floating `EuvToast` banner.
    #[get(type(copy))]
    pub(crate) toast_open: Signal<bool>,
    /// Message displayed inside `EuvToast`.
    #[get(type(copy))]
    pub(crate) toast_msg: Signal<String>,
    /// Semantic tone for `EuvToast`.
    #[get(type(copy))]
    pub(crate) toast_tone: Signal<EuvTone>,
    /// Monotonic counter cancelling stale toast auto-dismiss timers.
    #[get(type(copy))]
    pub(crate) toast_epoch: Signal<u64>,
    /// Active background task label and progress fraction (`0.0..=1.0`).
    #[get(type(copy))]
    pub(crate) job_progress: Signal<Option<(String, f32)>>,
    /// Cooperative cancellation flag for the active cancellable worker job.
    #[get(type(copy))]
    pub(crate) job_cancel: Signal<Option<Arc<AtomicBool>>>,
    /// Generation counter for non-blocking background scope computations.
    #[get(type(copy))]
    pub(crate) scopes_epoch: Signal<u64>,
    /// Generation counter for non-blocking background video frame renders.
    #[get(type(copy))]
    pub(crate) video_frame_epoch: Signal<u64>,
    /// External reset key shared by `EuvErrorBoundary` panel wrappers.
    #[get(type(copy))]
    pub(crate) boundary_reset: Signal<u64>,
    /// Controlled open flag for the inspector `EuvContextMenu`.
    #[get(type(copy))]
    pub(crate) ctx_menu_open: Signal<bool>,
    /// Controlled selected item index for the inspector `EuvContextMenu`.
    #[get(type(copy))]
    pub(crate) ctx_menu_sel: Signal<Option<usize>>,
    /// Mounted focusable studio root node for restoring keyboard shortcut focus.
    #[get(type(copy))]
    pub(crate) shell_root: Signal<Option<NodeId>>,
    /// Active Before/After comparison mode (`Off`, `Original`, `SplitWipe`, `SideBySide`).
    #[get(type(copy))]
    pub(crate) compare_mode: Signal<CompareMode>,
    /// Normalized horizontal divider position (`0.05..=0.95`) for Split-Wipe comparison.
    #[get(type(copy))]
    pub(crate) split_wipe_x: Signal<f32>,
    /// Active viewport diagnostic mode (`FalseColorIre`, `Zebra`, `FocusPeaking`, `GamutWarning`).
    #[get(type(copy))]
    pub(crate) diag_overlay: Signal<DiagnosticOverlay>,
    /// Pre-rasterized GPU texture for the active viewport diagnostic overlay.
    #[get(type(copy))]
    pub(crate) diag_texture: Signal<Option<ImageBuffer>>,
    /// Generation counter for non-blocking background diagnostic overlay rasterization.
    #[get(type(copy))]
    pub(crate) diag_epoch: Signal<u64>,
    /// Active canvas composition guide mode (`Off`, `RuleOfThirds`, `GoldenRatio`, `PixelGrid`).
    #[get(type(copy))]
    pub(crate) guide_mode: Signal<CanvasGuideMode>,
    /// Toggle for top/left pixel coordinate rulers around the photo canvas.
    #[get(type(copy))]
    pub(crate) show_rulers: Signal<bool>,
    /// Rubylith (`Q`) Quick Mask tint toggle over unselected canvas pixels.
    #[get(type(copy))]
    pub(crate) quick_mask: Signal<bool>,
    /// Toggle for the floating Navigator mini-preview overlay.
    #[get(type(copy))]
    pub(crate) show_navigator: Signal<bool>,
    /// Latest pointer hover coordinates in canvas-local logical space.
    #[get(type(copy))]
    pub(crate) hover_pos: Signal<Option<(f32, f32)>>,
    /// Temporary Space-bar Hand/Pan override active in Photo workspace.
    #[get(type(copy))]
    pub(crate) space_pan: Signal<bool>,
    /// Normalized interactive 8-handle Crop rectangle `[x0, y0, x1, y1]` in `0.0..=1.0`.
    #[get(type(copy))]
    pub(crate) crop_box: Signal<Option<[f32; 4]>>,
    /// Multi-pin `#1..#4` persistent image-space color sampler coordinates.
    #[get(type(copy))]
    pub(crate) color_pins: Signal<Vec<(u32, u32)>>,
    /// Toggle enabling canvas click placement of `#1..#4` color sampler pins.
    #[get(type(copy))]
    pub(crate) pin_mode: Signal<bool>,
    /// Optional stored A-reference snapshot for A/B delta and split comparison.
    #[get(type(copy))]
    pub(crate) ab_snapshot: Signal<Option<Arc<Snapshot>>>,
    /// Toggle comparing against stored `ab_snapshot` rather than initial `before`.
    #[get(type(copy))]
    pub(crate) ab_compare: Signal<bool>,
    /// Latest measured document render + compose duration in milliseconds.
    #[get(type(copy))]
    pub(crate) last_render_ms: Signal<f32>,
    /// Collapsible inspector drawer visibility on compact/mobile viewports (`w < 780`).
    #[get(type(copy))]
    pub(crate) mobile_drawer: Signal<bool>,
    /// Horizontal timeline zoom multiplier (`0.5..=8.0`) in Video Studio.
    #[get(type(copy))]
    pub(crate) timeline_zoom: Signal<f32>,
    /// Horizontal timeline scroll offset in seconds in Video Studio.
    #[get(type(copy))]
    pub(crate) timeline_scroll: Signal<f64>,
    /// Active J/K/L shuttle playback rate (`-2.0`, `-1.0`, `0.0`, `1.0`, `2.0`).
    #[get(type(copy))]
    pub(crate) video_shuttle: Signal<f64>,
    /// Latest measured 3x3 astro optical sensor tilt and field curvature report.
    #[get(type(copy))]
    pub(crate) tilt_report: Signal<Option<Arc<StarTiltReport>>>,
    /// Searchable query filter for the AI Agent `catalog.search` browser.
    #[get(type(copy))]
    pub(crate) agent_search: Signal<String>,
    /// Selected index into the live commercial AI Agent Pro Recipes.
    #[get(type(copy))]
    pub(crate) agent_recipe: Signal<usize>,
    /// Dry-run preview flag for AI Agent Pro Recipes (`true` = plan without mutating).
    #[get(type(copy))]
    pub(crate) agent_dry_run: Signal<bool>,
    /// Named photo document checkpoint saved in the AI Agent Console.
    #[get(type(copy))]
    pub(crate) agent_checkpoint: Signal<Option<Arc<Document>>>,
    /// Latest formatted visual QA badge (`PSNR / SSIM / ΔE2000`) from `inspect.compare_snapshots`.
    #[get(type(copy))]
    pub(crate) agent_qa_badge: Signal<Option<String>>,
    /// Active Video Studio inspector sub-tab (`0=Edit, 1=FX, 2=Audio, 3=Subtitles`).
    #[get(type(copy))]
    pub(crate) video_panel_tab: Signal<usize>,
    /// Open flag for the multi-codec Video Studio Export `EuvModal`.
    #[get(type(copy))]
    pub(crate) video_export_open: Signal<bool>,
    /// Latest measured EBU R128 broadcast loudness report in Video Studio Audio Mixer.
    #[get(type(copy))]
    pub(crate) video_lufs: Signal<Option<LoudnessReport>>,
    /// Draft subtitle cue text in the Video Studio Subtitle Editor.
    #[get(type(copy))]
    pub(crate) sub_text: Signal<String>,
    /// Last exported SRT/VTT/ASS subtitle text preview in the Subtitle Editor.
    #[get(type(copy))]
    pub(crate) sub_preview: Signal<String>,
    /// Active subtitle format selector (`0=SRT, 1=VTT, 2=ASS`).
    #[get(type(copy))]
    pub(crate) sub_format: Signal<usize>,
    /// Shared thread-safe UI state bridge backing bidirectional `AgentUiBridge` calls.
    #[get(type(copy))]
    pub(crate) ui_bridge: Signal<Arc<Mutex<InMemoryUiBridge>>>,
    /// Persistent concurrent [`ConcurrentAgentHub`] powering parallel multi-project tools and MCP.
    #[get(type(copy))]
    pub(crate) agent_hub: Signal<Arc<ConcurrentAgentHub>>,
    /// Last synced session revision per hub session ID so async `jobs.*` updates always reach Studio.
    #[get(type(copy))]
    pub(crate) hub_synced_revs: Signal<BTreeMap<String, u64>>,
    /// Live bidirectional UI bridge status badge displayed inside the Agent Console.
    #[get(type(copy))]
    pub(crate) ui_bridge_badge: Signal<Option<String>>,
    /// Active macro recording state mirrored from the persistent [`ConcurrentAgentHub`].
    #[get(type(copy))]
    pub(crate) macro_recording: Signal<bool>,
    /// Active macro name used by the Agent Console Record / Stop / Replay toolbar.
    #[get(type(copy))]
    pub(crate) macro_name: Signal<String>,
    /// Selected analog [`FilmStock`] preset for live look preview and `.cube` 3D LUT baking.
    #[get(type(copy))]
    pub(crate) film_stock: Signal<Option<FilmStock>>,
    /// Preview snippet of the most recently baked `.cube` 3D LUT text.
    #[get(type(copy))]
    pub(crate) cube_lut_preview: Signal<String>,
    /// Preview snippet of the most recently exported Video EDL / FCPXML / Chapters text.
    #[get(type(copy))]
    pub(crate) video_interchange_preview: Signal<String>,
    /// Weak identity of the last photo [`Snapshot`] hydrated into [`ConcurrentAgentHub`] for cache invalidation.
    #[get(type(copy))]
    pub(crate) hydrated_photo_snap: Signal<Option<Weak<Snapshot>>>,
    /// Structural fingerprint of the last live [`VideoSession`] hydrated into [`ConcurrentAgentHub`].
    #[get(type(copy))]
    pub(crate) hydrated_video_fp: Signal<Option<VideoFingerprint>>,
    /// Whether Dual-Project Simultaneous Split View (`A | B`) is active in the canvas.
    #[get(type(copy))]
    pub(crate) dual_project: Signal<bool>,
    /// Optional tab index displayed in the right pane (`B`) of Dual-Project Split View.
    #[get(type(copy))]
    pub(crate) dual_secondary_tab: Signal<Option<usize>>,
    /// Per-project isolated background jobs keyed by stable `DocumentTab::id`.
    #[get(type(copy))]
    pub(crate) project_jobs: Signal<BTreeMap<u64, ProjectJobState>>,
    /// Per-tab weak [`Snapshot`] cache-invalidation anchors keyed by `DocumentTab::id`.
    #[get(type(copy))]
    pub(crate) hydrated_tab_snaps: Signal<BTreeMap<u64, Weak<Snapshot>>>,
    /// Per-tab [`VideoFingerprint`] cache-invalidation anchors keyed by `DocumentTab::id`.
    #[get(type(copy))]
    pub(crate) hydrated_tab_video_fps: Signal<BTreeMap<u64, VideoFingerprint>>,
    /// Selected preset index for the Parallel Multi-Tab AI batch runner (`0..=2`).
    #[get(type(copy))]
    pub(crate) multi_ai_preset: Signal<usize>,
    /// Latest live completion and speedup report from Parallel Multi-Tab AI execution.
    #[get(type(copy))]
    pub(crate) multi_ai_report: Signal<Option<ParallelRunReport>>,
}

#[derive(Clone, Copy, Data)]
pub(crate) struct Desk {
    /// Modular commercial studio workspace, video, scopes, agent and pro-panel signals.
    #[get(type(copy))]
    pub(crate) extras: StudioExtras,
    #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
    #[cfg(not(target_env = "ohos"))]
    #[get(type(copy))]
    pub(crate) cut: cut::Cut,
    #[get(type(copy))]
    pub(crate) shot: Signal<Arc<Snapshot>>,
    #[get(type(copy))]
    pub(crate) stack_page: Signal<Option<usize>>,
    #[get(type(copy))]
    pub(crate) stack_picks: Signal<Option<Vec<bool>>>,
    #[get(type(copy))]
    pub(crate) stack_view: Signal<Option<(usize, ImageBuffer)>>,
    #[get(type(copy))]
    pub(crate) before: Signal<ImageBuffer>,
    #[get(type(copy))]
    pub(crate) compare: Signal<bool>,
    #[get(type(copy))]
    pub(crate) warning: Signal<RangeWarning>,
    /// Only the current display proof, never the document or an export source.
    #[get(type(copy))]
    pub(crate) gray: Signal<Option<ImageBuffer>>,
    /// Latest coverage proof request while its single worker slot is occupied.
    #[get(type(copy))]
    pub(crate) gray_request: Signal<GrayRequest>,
    /// Document analysis and visible channel, discarded on every publication.
    #[get(type(copy))]
    pub(crate) reading: Signal<Option<Reading>>,
    #[get(type(copy))]
    pub(crate) stretch: Signal<Option<ImageBuffer>>,
    #[get(type(copy))]
    pub(crate) automatic: Signal<bool>,
    #[get(type(copy))]
    pub(crate) draft: Signal<Option<ImageBuffer>>,
    #[get(type(copy))]
    pub(crate) curve_panel: Signal<bool>,
    #[get(type(copy))]
    pub(crate) rgb_panel: Signal<bool>,
    #[get(type(copy))]
    pub(crate) rgb_offsets: Signal<[f32; 4]>,
    #[get(type(copy))]
    pub(crate) preview_epoch: Signal<u64>,
    #[get(type(copy))]
    pub(crate) busy: Signal<bool>,
    #[get(type(copy))]
    pub(crate) pending_job: Signal<PendingJob>,
    #[get(type(copy))]
    pub(crate) status: Signal<String>,
    #[get(type(copy))]
    pub(crate) tab: Signal<usize>,
    #[get(type(copy))]
    pub(crate) library: Signal<usize>,
    #[get(type(copy))]
    pub(crate) metric_tab: Signal<usize>,
    #[get(type(copy))]
    pub(crate) camera: Signal<CameraInfo>,
    #[get(type(copy))]
    pub(crate) probe: Signal<Option<(u32, u32)>>,
    #[get(type(copy))]
    pub(crate) tool: Signal<usize>,
    #[get(type(copy))]
    pub(crate) tool_panel: Signal<ToolPanel>,
    #[get(type(copy))]
    pub(crate) stamp_origin: Signal<Option<(u32, u32)>>,
    #[get(type(copy))]
    pub(crate) stamp_hardness: Signal<f32>,
    #[get(type(copy))]
    pub(crate) gradient_shape: Signal<GradientShape>,
    #[get(type(copy))]
    pub(crate) selection_op: Signal<SelectionOp>,
    #[get(type(copy))]
    pub(crate) zoom: Signal<f32>,
    #[get(type(copy))]
    pub(crate) pan: Signal<(f32, f32)>,
    #[get(type(copy))]
    pub(crate) color: Signal<Color>,
    #[get(type(copy))]
    pub(crate) radius: Signal<f32>,
    #[get(type(copy))]
    pub(crate) amount: Signal<f32>,
    #[get(type(copy))]
    pub(crate) params: [Signal<f32>; TRACKS.len()],
    #[get(type(copy))]
    pub(crate) gains: [Signal<f32>; 6],
    #[get(type(copy))]
    pub(crate) threshold: Signal<f32>,
    #[get(type(copy))]
    pub(crate) wave_mode: Signal<usize>,
    #[get(type(copy))]
    pub(crate) wave_noise: [Signal<f32>; 6],
    #[get(type(copy))]
    pub(crate) wave_guard: Signal<f32>,
    #[get(type(copy))]
    pub(crate) keep: Signal<f32>,
    #[get(type(copy))]
    pub(crate) ser_start: Signal<String>,
    #[get(type(copy))]
    pub(crate) ser_end: Signal<String>,
    #[get(type(copy))]
    pub(crate) ser_order: Signal<usize>,
    #[get(type(copy))]
    pub(crate) reg: Signal<usize>,
    #[get(type(copy))]
    pub(crate) combine: Signal<usize>,
    #[get(type(copy))]
    pub(crate) local: Signal<bool>,
    #[get(type(copy))]
    pub(crate) label: Signal<String>,
    #[get(type(copy))]
    pub(crate) width: Signal<String>,
    #[get(type(copy))]
    pub(crate) height: Signal<String>,
    #[get(type(copy))]
    pub(crate) output: Signal<usize>,
    #[get(type(copy))]
    pub(crate) trail: Signal<Vec<(f32, f32)>>,
    #[get(type(copy))]
    pub(crate) masters: [Signal<Option<Arc<Rgba32FImage>>>; 3],
    #[get(type(copy))]
    pub(crate) dirty: Signal<bool>,
    #[get(type(copy))]
    pub(crate) replace_guard: Signal<Option<Pending>>,
}
