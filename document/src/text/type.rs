pub(crate) type StrokeSegment = ((f32, f32), (f32, f32));
pub(crate) type GlyphEntry = (u32, &'static [StrokeSegment]);
pub(crate) type BoundedSegment = ((f32, f32), (f32, f32), [f32; 4]);
pub(crate) type RowSegment = ((f32, f32), (f32, f32), f32, f32);
