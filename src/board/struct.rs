use super::*;

#[derive(Clone)]
pub(crate) struct Snapshot {
    pub(crate) doc: Document,
    pub(crate) buffer: ImageBuffer,
    pub(crate) mapped: Option<ImageBuffer>,
    pub(crate) hist: [[u32; 256]; 3],
    pub(crate) range: Option<LinearRange>,
    pub(crate) description: String,
    pub(crate) stack: Option<StackReport>,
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

/// Modular state group for commercial 2-in-1 Video, Scopes, Agent, Theme and Pro Panels.
#[derive(Clone, Copy, Data)]
pub(crate) struct StudioExtras {
    /// Active top-level workspace (`Photo`, `VideoStudio`, `Scopes`, `Agent`).
    #[get(type(copy))]
    pub(crate) workspace: Signal<WorkspaceMode>,
    /// Light theme toggle (false = Dark studio theme, true = Light theme).
    #[get(type(copy))]
    pub(crate) light_theme: Signal<bool>,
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
