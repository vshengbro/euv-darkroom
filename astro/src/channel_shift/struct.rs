pub(crate) struct BilinearShift {
    pub(crate) x_offset: i32,
    pub(crate) y_offset: i32,
    pub(crate) x_fraction: f64,
    pub(crate) y_fraction: f64,
    pub(crate) weights: [f64; 4],
}
