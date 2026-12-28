use super::*;

pub(crate) struct Snapshot {
    pub(crate) doc: Document,
    pub(crate) buffer: ImageBuffer,
    pub(crate) mapped: Option<ImageBuffer>,
    pub(crate) hist: [[u32; 256]; 3],
    pub(crate) description: String,
}

pub(crate) struct PendingJob {
    pub(crate) poll: Option<Box<dyn FnMut() -> bool>>,
    pub(crate) timer: Option<u64>,
    pub(crate) context: Option<Context>,
}

#[derive(Clone, Copy, Data)]
pub(crate) struct Desk {
    #[get(type(copy))]
    pub(crate) shot: Signal<Arc<Snapshot>>,
    #[get(type(copy))]
    pub(crate) before: Signal<ImageBuffer>,
    #[get(type(copy))]
    pub(crate) compare: Signal<bool>,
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
    pub(crate) gradient_op: Signal<SelectionOp>,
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
    pub(crate) params: [Signal<f32>; 17],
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
