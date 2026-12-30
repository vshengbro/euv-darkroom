use super::*;

pub(crate) struct GridPoint {
    pub(crate) x: f32,
    pub(crate) y: f32,
    pub(crate) dx: f32,
    pub(crate) dy: f32,
    pub(crate) confidence: f32,
}

pub(crate) struct Field {
    pub(crate) global: Offset,
    pub(crate) grid: Vec<GridPoint>,
    pub(crate) size: usize,
}

#[derive(Clone, Copy)]
pub(crate) struct FrameAdjust {
    pub(crate) slope: [f32; 3],
    pub(crate) offset: [f32; 3],
}

#[derive(Clone, Copy)]
pub(crate) struct Patch<'a> {
    pub(crate) reference: &'a [f32],
    pub(crate) target: &'a [f32],
    pub(crate) width: u32,
    pub(crate) height: u32,
}

#[derive(Clone, Copy)]
pub(crate) struct Star {
    pub(crate) x: f32,
    pub(crate) y: f32,
    pub(crate) brightness: f32,
}
