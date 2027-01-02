use super::*;

/// Interactive 8-handle Crop drag state `(handle_idx, start_nx, start_ny, orig_box)`.
pub(crate) type CropDragState = Rc<Cell<Option<(u8, f32, f32, [f32; 4])>>>;
