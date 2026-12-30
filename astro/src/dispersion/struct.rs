pub(crate) struct Candidate {
    pub(crate) x: usize,
    pub(crate) y: usize,
    pub(crate) value: f32,
}

pub(crate) struct GreenInfo {
    pub(crate) minimum: f32,
    pub(crate) maximum: f32,
    pub(crate) visible: usize,
    pub(crate) gradient_trace: f64,
    pub(crate) gradient_determinant: f64,
    pub(crate) curvature: f64,
}

pub(crate) struct GreenRowAccum {
    pub(crate) minimum: f32,
    pub(crate) maximum: f32,
    pub(crate) second_low: f32,
    pub(crate) second_high: f32,
    pub(crate) visible: usize,
    pub(crate) gradient_x_square: f64,
    pub(crate) gradient_y_square: f64,
    pub(crate) gradient_product: f64,
    pub(crate) curvature: f64,
}

pub(crate) struct Patch {
    pub(crate) x: usize,
    pub(crate) y: usize,
    pub(crate) samples: Vec<(usize, usize, f64, f32)>,
}
