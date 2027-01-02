#[derive(Clone, Copy)]
pub(crate) struct Rigid2D {
    pub(crate) cos: f64,
    pub(crate) sin: f64,
    pub(crate) tx: f64,
    pub(crate) ty: f64,
}

#[derive(Clone, Copy)]
pub(crate) struct GradientPlane {
    pub(crate) slope_x: [f32; 3],
    pub(crate) slope_y: [f32; 3],
    pub(crate) offset: [f32; 3],
}

#[derive(Clone, Copy)]
pub(crate) struct PanelLink {
    pub(crate) from: usize,
    pub(crate) to: usize,
    pub(crate) transform: Rigid2D,
    pub(crate) inliers: usize,
}
