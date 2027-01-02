use super::*;

pub(crate) type FlattenedSubpath = (Vec<(f32, f32)>, PathBoolOp, [f32; 4]);
pub(crate) type StrokeSegBounds = ((f32, f32), (f32, f32), [f32; 4]);
pub(crate) type RowStrokeSeg = ((f32, f32), (f32, f32), f32, f32);
