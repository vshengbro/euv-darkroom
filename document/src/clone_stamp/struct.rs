#[derive(Clone, Copy, Debug)]
pub(crate) struct CloneSegment {
    pub(crate) start: (u32, u32),
    pub(crate) end: (u32, u32),
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct CloneNode {
    pub(crate) min_x: f64,
    pub(crate) min_y: f64,
    pub(crate) max_x: f64,
    pub(crate) max_y: f64,
    pub(crate) start: usize,
    pub(crate) end: usize,
    pub(crate) left: usize,
    pub(crate) right: usize,
}

#[derive(Clone, Copy)]
pub(crate) struct CloneContext<'a> {
    pub(crate) raw: &'a [f32],
    pub(crate) selection: Option<&'a [f32]>,
    pub(crate) dims: (u32, u32),
    pub(crate) source: (u32, u32),
    pub(crate) start: (u32, u32),
    pub(crate) radius: f32,
    pub(crate) hardness: f32,
    pub(crate) opacity: f32,
    pub(crate) segments: &'a [CloneSegment],
    pub(crate) nodes: &'a [CloneNode],
}
