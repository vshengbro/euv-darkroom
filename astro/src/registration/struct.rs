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
    pub(crate) sin_rot: f32,
    pub(crate) cos_rot: f32,
    pub(crate) has_rot: bool,
    pub(crate) is_identity: bool,
    pub(crate) half_w: f32,
    pub(crate) half_h: f32,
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

#[derive(Clone, Copy)]
pub(crate) struct StarTriangle {
    pub(crate) i0: usize,
    pub(crate) i1: usize,
    pub(crate) i2: usize,
    pub(crate) d_max: f32,
    pub(crate) r1: f32,
    pub(crate) r2: f32,
    pub(crate) winding: bool,
}

pub(crate) struct StarGrid {
    pub(crate) min_x: f32,
    pub(crate) min_y: f32,
    pub(crate) inv_cell: f32,
    pub(crate) cols: usize,
    pub(crate) rows: usize,
    pub(crate) starts: Vec<usize>,
    pub(crate) indices: Vec<usize>,
}

#[derive(Clone, Copy)]
pub(crate) struct StarPair {
    pub(crate) dist: f32,
    pub(crate) ratio: f32,
    pub(crate) a: usize,
    pub(crate) dx: f32,
    pub(crate) dy: f32,
}

pub(crate) struct StackRef<'a> {
    pub(crate) frame: &'a Rgba32FImage,
    pub(crate) plane: &'a [[f32; 4]],
    pub(crate) field: Field,
    pub(crate) adjust: FrameAdjust,
    pub(crate) weight: f64,
}

pub(crate) struct TileWorkspace {
    pub(crate) tile_samples: Vec<[f32; 4]>,
    pub(crate) samples: Vec<[f32; 4]>,
    pub(crate) weights: Vec<f64>,
    pub(crate) values: Vec<f64>,
}
