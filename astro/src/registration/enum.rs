use super::*;

pub(crate) enum RefModel {
    None,
    Planet(Option<(f32, f32)>),
    Stars(Vec<Star>, Vec<StarTriangle>),
    Surface(Vec<f32>),
}
