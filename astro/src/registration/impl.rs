use super::*;

/// Inherent helpers for [`Field`].
impl Field {
    /// Constructs a registration field with precomputed frame trigonometry.
    ///
    /// # Arguments
    ///
    /// - `Offset` - Global displacement and rotation.
    /// - `Vec<GridPoint>` - Local refinement grid nodes.
    /// - `usize` - Local grid side count.
    /// - `u32` - Source frame width.
    /// - `u32` - Source frame height.
    ///
    /// # Returns
    ///
    /// - `Self` - Precomputed field ready for per-pixel mapping.
    pub(crate) fn new(
        global: Offset,
        grid: Vec<GridPoint>,
        size: usize,
        width: u32,
        height: u32,
    ) -> Self {
        let has_rot: bool = global.rotation.abs() > EPSILON;
        let (sin_rot, cos_rot): (f32, f32) = if has_rot {
            global.rotation.sin_cos()
        } else {
            (0.0, 1.0)
        };
        let is_identity: bool = global == Offset::default() && grid.is_empty();
        Self {
            global,
            grid,
            size,
            sin_rot,
            cos_rot,
            has_rot,
            is_identity,
            half_w: width as f32 * 0.5,
            half_h: height as f32 * 0.5,
        }
    }
}

/// Inherent spatial-index helpers for [`StarGrid`].
impl StarGrid {
    /// Builds a flat CSR 2D spatial index over detected target stars.
    ///
    /// # Arguments
    ///
    /// - `&[Star]` - Target stars to index.
    ///
    /// # Returns
    ///
    /// - `Self` - Cache-compact spatial grid supporting O(1) radius queries.
    pub(crate) fn build(stars: &[Star]) -> Self {
        if stars.is_empty() {
            return Self {
                min_x: 0.0,
                min_y: 0.0,
                inv_cell: 1.0,
                cols: 1,
                rows: 1,
                starts: vec![0, 0],
                indices: Vec::new(),
            };
        }
        let mut min_x: f32 = f32::INFINITY;
        let mut min_y: f32 = f32::INFINITY;
        let mut max_x: f32 = f32::NEG_INFINITY;
        let mut max_y: f32 = f32::NEG_INFINITY;
        for star in stars {
            min_x = min_x.min(star.x);
            min_y = min_y.min(star.y);
            max_x = max_x.max(star.x);
            max_y = max_y.max(star.y);
        }
        let span: f32 = (max_x - min_x).max(max_y - min_y).max(1.0);
        let cell: f32 = (span / 32.0).max(MATCH_RADIUS * 2.0);
        let inv_cell: f32 = 1.0 / cell;
        let cols: usize = (((max_x - min_x) * inv_cell).floor() as usize + 1).clamp(1, 48);
        let rows: usize = (((max_y - min_y) * inv_cell).floor() as usize + 1).clamp(1, 48);
        let total_cells: usize = cols * rows;
        let mut counts: Vec<usize> = vec![0; total_cells];
        for star in stars {
            let cx: usize = (((star.x - min_x) * inv_cell).floor() as isize)
                .clamp(0, cols as isize - 1) as usize;
            let cy: usize = (((star.y - min_y) * inv_cell).floor() as isize)
                .clamp(0, rows as isize - 1) as usize;
            counts[cy * cols + cx] += 1;
        }
        let mut starts: Vec<usize> = vec![0; total_cells + 1];
        for i in 0..total_cells {
            starts[i + 1] = starts[i] + counts[i];
        }
        let mut cursor: Vec<usize> = starts[..total_cells].to_vec();
        let mut indices: Vec<usize> = vec![0; stars.len()];
        for (idx, star) in stars.iter().enumerate() {
            let cx: usize = (((star.x - min_x) * inv_cell).floor() as isize)
                .clamp(0, cols as isize - 1) as usize;
            let cy: usize = (((star.y - min_y) * inv_cell).floor() as isize)
                .clamp(0, rows as isize - 1) as usize;
            let cell_idx: usize = cy * cols + cx;
            indices[cursor[cell_idx]] = idx;
            cursor[cell_idx] += 1;
        }
        Self {
            min_x,
            min_y,
            inv_cell,
            cols,
            rows,
            starts,
            indices,
        }
    }

    /// Queries the nearest unused star within squared match radius.
    ///
    /// # Arguments
    ///
    /// - `&[Star]` - Indexed star slice.
    /// - `f32` - Query X coordinate.
    /// - `f32` - Query Y coordinate.
    /// - `&[u32]` - Stamp array marking already matched target stars.
    /// - `u32` - Active stamp token.
    ///
    /// # Returns
    ///
    /// - `Option<usize>` - Index of nearest unused star within `MATCH_RADIUS`.
    pub(crate) fn nearest_unused(
        &self,
        stars: &[Star],
        x: f32,
        y: f32,
        used_stamp: &[u32],
        stamp: u32,
    ) -> Option<usize> {
        let Self {
            min_x,
            min_y,
            inv_cell,
            cols,
            rows,
            starts,
            indices,
        }: &Self = self;
        let fx: isize = ((x - *min_x) * *inv_cell).floor() as isize;
        let fy: isize = ((y - *min_y) * *inv_cell).floor() as isize;
        if fx < -1 || fy < -1 || fx > *cols as isize || fy > *rows as isize {
            return None;
        }
        let x0: usize = (fx - 1).clamp(0, *cols as isize - 1) as usize;
        let x1: usize = (fx + 1).clamp(0, *cols as isize - 1) as usize;
        let y0: usize = (fy - 1).clamp(0, *rows as isize - 1) as usize;
        let y1: usize = (fy + 1).clamp(0, *rows as isize - 1) as usize;
        let mut best_d2: f32 = MATCH_RADIUS_SQ;
        let mut best_idx: usize = usize::MAX;
        for gy in y0..=y1 {
            let row_base: usize = gy * *cols;
            for gx in x0..=x1 {
                let c: usize = row_base + gx;
                for &idx in &indices[starts[c]..starts[c + 1]] {
                    if used_stamp[idx] == stamp {
                        continue;
                    }
                    let dx: f32 = stars[idx].x - x;
                    let dy: f32 = stars[idx].y - y;
                    let d2: f32 = dx * dx + dy * dy;
                    if d2 < best_d2 {
                        best_d2 = d2;
                        best_idx = idx;
                    }
                }
            }
        }
        if best_idx != usize::MAX {
            Some(best_idx)
        } else {
            None
        }
    }

    /// Queries the nearest star within match radius regardless of usage stamps.
    ///
    /// # Arguments
    ///
    /// - `&[Star]` - Indexed star slice.
    /// - `f32` - Query X coordinate.
    /// - `f32` - Query Y coordinate.
    ///
    /// # Returns
    ///
    /// - `Option<usize>` - Index of nearest star within `MATCH_RADIUS`.
    pub(crate) fn nearest(&self, stars: &[Star], x: f32, y: f32) -> Option<usize> {
        let Self {
            min_x,
            min_y,
            inv_cell,
            cols,
            rows,
            starts,
            indices,
        }: &Self = self;
        let fx: isize = ((x - *min_x) * *inv_cell).floor() as isize;
        let fy: isize = ((y - *min_y) * *inv_cell).floor() as isize;
        if fx < -1 || fy < -1 || fx > *cols as isize || fy > *rows as isize {
            return None;
        }
        let x0: usize = (fx - 1).clamp(0, *cols as isize - 1) as usize;
        let x1: usize = (fx + 1).clamp(0, *cols as isize - 1) as usize;
        let y0: usize = (fy - 1).clamp(0, *rows as isize - 1) as usize;
        let y1: usize = (fy + 1).clamp(0, *rows as isize - 1) as usize;
        let mut best_d2: f32 = MATCH_RADIUS_SQ;
        let mut best_idx: usize = usize::MAX;
        for gy in y0..=y1 {
            let row_base: usize = gy * *cols;
            for gx in x0..=x1 {
                let c: usize = row_base + gx;
                for &idx in &indices[starts[c]..starts[c + 1]] {
                    let dx: f32 = stars[idx].x - x;
                    let dy: f32 = stars[idx].y - y;
                    let d2: f32 = dx * dx + dy * dy;
                    if d2 <= best_d2 {
                        best_d2 = d2;
                        best_idx = idx;
                    }
                }
            }
        }
        if best_idx != usize::MAX {
            Some(best_idx)
        } else {
            None
        }
    }
}
