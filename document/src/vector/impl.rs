use super::*;

/// Inherent constructors and validation for [`BezierNode`].
impl BezierNode {
    /// Creates a sharp corner anchor whose incoming and outgoing handles coincide with the anchor.
    ///
    /// # Arguments
    ///
    /// - `f32` - Horizontal pixel coordinate.
    /// - `f32` - Vertical pixel coordinate.
    ///
    /// # Returns
    ///
    /// - `Self` - Corner Bezier node.
    pub fn corner(x: f32, y: f32) -> Self {
        Self::new((x, y), (x, y), (x, y))
    }

    /// Creates a symmetric smooth anchor from its position and outgoing control handle.
    ///
    /// # Arguments
    ///
    /// - `(f32, f32)` - Anchor position `(x, y)`.
    /// - `(f32, f32)` - Outgoing control handle `(ox, oy)`.
    ///
    /// # Returns
    ///
    /// - `Self` - Smooth Bezier node with mirrored incoming handle.
    pub fn smooth(anchor: (f32, f32), out_handle: (f32, f32)) -> Self {
        let in_handle: (f32, f32) = (2.0 * anchor.0 - out_handle.0, 2.0 * anchor.1 - out_handle.1);
        Self::new(anchor, in_handle, out_handle)
    }

    /// Validates that anchor and both control handles contain finite coordinates.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when all coordinates are finite.
    pub fn is_finite(&self) -> bool {
        let a: (f32, f32) = self.get_anchor();
        let i: (f32, f32) = self.get_in_handle();
        let o: (f32, f32) = self.get_out_handle();
        a.0.is_finite()
            && a.1.is_finite()
            && i.0.is_finite()
            && i.1.is_finite()
            && o.0.is_finite()
            && o.1.is_finite()
    }
}

/// Inherent builders, flattening, and rasterization for [`VectorPath`].
impl VectorPath {
    /// Returns the borrowed slice of cubic Bezier nodes.
    ///
    /// # Returns
    ///
    /// - `&[BezierNode]` - Path nodes in order.
    pub fn get_nodes(&self) -> &[BezierNode] {
        &self.nodes
    }

    /// Creates a closed rectangular vector path.
    ///
    /// # Arguments
    ///
    /// - `f32` - Left edge coordinate.
    /// - `f32` - Top edge coordinate.
    /// - `f32` - Rectangle width.
    /// - `f32` - Rectangle height.
    ///
    /// # Returns
    ///
    /// - `Self` - Closed four-node rectangular path.
    pub fn rect(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self::new(
            vec![
                BezierNode::corner(x, y),
                BezierNode::corner(x + w, y),
                BezierNode::corner(x + w, y + h),
                BezierNode::corner(x, y + h),
            ],
            true,
        )
    }

    /// Creates a closed cubic Bezier ellipse using the standard kappa approximation.
    ///
    /// # Arguments
    ///
    /// - `f32` - Center horizontal coordinate.
    /// - `f32` - Center vertical coordinate.
    /// - `f32` - Horizontal radius.
    /// - `f32` - Vertical radius.
    ///
    /// # Returns
    ///
    /// - `Self` - Closed four-node elliptical Bezier path.
    pub fn ellipse(cx: f32, cy: f32, rx: f32, ry: f32) -> Self {
        let kx: f32 = rx * BEZIER_CIRCLE_KAPPA;
        let ky: f32 = ry * BEZIER_CIRCLE_KAPPA;
        Self::new(
            vec![
                BezierNode::new((cx, cy - ry), (cx - kx, cy - ry), (cx + kx, cy - ry)),
                BezierNode::new((cx + rx, cy), (cx + rx, cy - ky), (cx + rx, cy + ky)),
                BezierNode::new((cx, cy + ry), (cx + kx, cy + ry), (cx - kx, cy + ry)),
                BezierNode::new((cx - rx, cy), (cx - rx, cy + ky), (cx - rx, cy - ky)),
            ],
            true,
        )
    }

    /// Creates a polygonal path from corner vertices.
    ///
    /// # Arguments
    ///
    /// - `&[(f32, f32)]` - Ordered vertex list.
    /// - `bool` - Whether to close the polygon.
    ///
    /// # Returns
    ///
    /// - `Self` - Vector path with corner anchors.
    pub fn polygon(vertices: &[(f32, f32)], closed: bool) -> Self {
        let nodes: Vec<BezierNode> = vertices
            .iter()
            .map(|&(x, y): &(f32, f32)| BezierNode::corner(x, y))
            .collect();
        Self::new(nodes, closed)
    }

    /// Validates node count bounds and coordinate finiteness.
    ///
    /// # Returns
    ///
    /// - `Result<(), String>` - `Ok(())` when valid or a validation error.
    pub fn validate(&self) -> Result<(), String> {
        let nodes: &[BezierNode] = self.get_nodes();
        let len_invalid: bool = nodes.len() < 2 || nodes.len() > MAX_VECTOR_NODES;
        let all_finite: bool = nodes.iter().all(|n: &BezierNode| n.is_finite());
        if len_invalid || !all_finite {
            return Err(ERROR_VECTOR_PATH_INVALID.to_owned());
        }
        Ok(())
    }

    /// Adaptively flattens all cubic Bezier segments into a polyline within chord tolerance.
    ///
    /// # Arguments
    ///
    /// - `f32` - Maximum allowed chord deviation in pixels.
    ///
    /// # Returns
    ///
    /// - `Vec<(f32, f32)>` - Flattened polyline vertices.
    pub fn flatten(&self, tolerance: f32) -> Vec<(f32, f32)> {
        flatten_vector_path(self, tolerance)
    }

    /// Computes the axis-aligned bounding box `[min_x, min_y, max_x, max_y]` of the flattened path.
    ///
    /// # Returns
    ///
    /// - `Option<[f32; 4]>` - Bounding box or `None` when empty.
    pub fn bounds(&self) -> Option<[f32; 4]> {
        let pts: Vec<(f32, f32)> = self.flatten(BEZIER_FLATTEN_TOL);
        if pts.is_empty() {
            return None;
        }
        let mut min_x: f32 = f32::MAX;
        let mut min_y: f32 = f32::MAX;
        let mut max_x: f32 = f32::MIN;
        let mut max_y: f32 = f32::MIN;
        for &(x, y) in &pts {
            min_x = min_x.min(x);
            min_y = min_y.min(y);
            max_x = max_x.max(x);
            max_y = max_y.max(y);
        }
        Some([min_x, min_y, max_x, max_y])
    }

    /// Rasterizes this closed path into a 4x4 supersampled linear coverage plane in `0..=1`.
    ///
    /// # Arguments
    ///
    /// - `(u32, u32)` - Target canvas `(width, height)`.
    /// - `bool` - Use even-odd fill rule when `true`, non-zero winding when `false`.
    ///
    /// # Returns
    ///
    /// - `Vec<f32>` - Row-major coverage plane of length `width * height`.
    pub fn rasterize_mask(&self, dims: (u32, u32), even_odd: bool) -> Vec<f32> {
        rasterize_compound_mask(&[(self.clone(), PathBoolOp::Union)], dims, even_odd)
    }
}

/// Inherent builders, validation, and rasterization for [`ShapeLayer`].
impl ShapeLayer {
    /// Returns the borrowed slice of `(subpath, boolean_op)` entries.
    ///
    /// # Returns
    ///
    /// - `&[(VectorPath, PathBoolOp)]` - Ordered subpaths and boolean operations.
    pub fn get_paths(&self) -> &[(VectorPath, PathBoolOp)] {
        &self.paths
    }

    /// Builds a single-path shape layer with optional fill and stroke.
    ///
    /// # Arguments
    ///
    /// - `VectorPath` - Primary vector path.
    /// - `Option<[f32; 4]>` - Optional linear RGBA fill color.
    /// - `Option<[f32; 4]>` - Optional linear RGBA stroke color.
    /// - `f32` - Stroke thickness in pixels.
    ///
    /// # Returns
    ///
    /// - `Self` - Configured shape layer.
    pub fn from_path(
        path: VectorPath,
        fill_color: Option<[f32; 4]>,
        stroke_color: Option<[f32; 4]>,
        stroke_width: f32,
    ) -> Self {
        Self::new(
            vec![(path, PathBoolOp::Union)],
            fill_color,
            stroke_color,
            stroke_width,
            false,
        )
    }

    /// Validates subpaths, fill/stroke colors, and stroke width bounds.
    ///
    /// # Returns
    ///
    /// - `Result<(), String>` - `Ok(())` when valid or a validation error.
    pub fn validate(&self) -> Result<(), String> {
        let paths: &[(VectorPath, PathBoolOp)] = self.get_paths();
        if paths.is_empty() || paths.len() > MAX_VECTOR_SUBPATHS {
            return Err(ERROR_SHAPE_LAYER_INVALID.to_owned());
        }
        for (path, _) in paths {
            path.validate()?;
        }
        if let Some(fill) = self.get_fill_color() {
            validate_color(fill)?;
        }
        if let Some(stroke) = self.get_stroke_color() {
            validate_color(stroke)?;
        }
        let sw: f32 = self.get_stroke_width();
        if !sw.is_finite() || !(0.0..=MAX_SHAPE_STROKE_WIDTH).contains(&sw) {
            return Err(ERROR_SHAPE_LAYER_INVALID.to_owned());
        }
        Ok(())
    }

    /// Rasterizes this shape layer's fill and stroke into a linear RGBA32F canvas image.
    ///
    /// # Arguments
    ///
    /// - `(u32, u32)` - Target document `(width, height)`.
    ///
    /// # Returns
    ///
    /// - `Rgba32FImage` - Supersampled anti-aliased shape image.
    pub fn rasterize(&self, dims: (u32, u32)) -> Rgba32FImage {
        self.rasterize_for_doc(SHARED_ANON_DOC_ID, dims)
    }

    /// Rasterizes this shape layer using the sharded render cache partition for `doc_id`.
    ///
    /// # Arguments
    ///
    /// - `u64` - Owning document identifier.
    /// - `(u32, u32)` - Target document `(width, height)`.
    ///
    /// # Returns
    ///
    /// - `Rgba32FImage` - Supersampled anti-aliased shape image.
    pub(crate) fn rasterize_for_doc(&self, doc_id: u64, dims: (u32, u32)) -> Rgba32FImage {
        cached_shape_raster(doc_id, self, dims)
    }
}

/// Default configuration for [`VectorMask`].
impl Default for VectorMask {
    /// Returns an empty enabled vector mask with zero feather and full density.
    ///
    /// # Returns
    ///
    /// - `Self` - Default vector mask instance.
    fn default() -> Self {
        Self::new(Vec::new(), true, false, 0.0, 1.0, false)
    }
}

/// Inherent builders, validation, and rasterization for [`VectorMask`].
impl VectorMask {
    /// Returns the borrowed slice of `(subpath, boolean_op)` entries.
    ///
    /// # Returns
    ///
    /// - `&[(VectorPath, PathBoolOp)]` - Ordered subpaths and boolean operations.
    pub fn get_paths(&self) -> &[(VectorPath, PathBoolOp)] {
        &self.paths
    }

    /// Creates an enabled, non-inverted vector mask from a single closed path.
    ///
    /// # Arguments
    ///
    /// - `VectorPath` - Mask silhouette path.
    ///
    /// # Returns
    ///
    /// - `Self` - Vector mask ready to attach to a layer.
    pub fn from_path(path: VectorPath) -> Self {
        Self::new(
            vec![(path, PathBoolOp::Union)],
            true,
            false,
            0.0,
            1.0,
            false,
        )
    }

    /// Validates subpaths, feather radius, and density bounds.
    ///
    /// # Returns
    ///
    /// - `Result<(), String>` - `Ok(())` when valid or a validation error.
    pub fn validate(&self) -> Result<(), String> {
        let paths: &[(VectorPath, PathBoolOp)] = self.get_paths();
        if paths.is_empty() || paths.len() > MAX_VECTOR_SUBPATHS {
            return Err(ERROR_VECTOR_MASK_INVALID.to_owned());
        }
        for (path, _) in paths {
            path.validate()?;
        }
        let feather: f32 = self.get_feather();
        let density: f32 = self.get_density();
        if !feather.is_finite()
            || !(0.0..=MAX_VECTOR_MASK_FEATHER).contains(&feather)
            || !density.is_finite()
            || !(0.0..=1.0).contains(&density)
        {
            return Err(ERROR_VECTOR_MASK_INVALID.to_owned());
        }
        Ok(())
    }

    /// Rasterizes this vector mask over `(width, height)`, applying inversion, feather, and density.
    ///
    /// # Arguments
    ///
    /// - `(u32, u32)` - Target `(width, height)`.
    ///
    /// # Returns
    ///
    /// - `Vec<f32>` - Row-major linear coverage mask in `0..=1`.
    pub fn rasterize(&self, dims: (u32, u32)) -> Vec<f32> {
        rasterize_vector_mask(self, dims)
    }
}
