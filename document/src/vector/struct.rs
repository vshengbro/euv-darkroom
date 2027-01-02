use super::*;

/// Single cubic Bezier path anchor with incoming and outgoing control handles.
#[derive(Clone, Copy, Data, Debug, Deserialize, New, PartialEq, Serialize)]
pub struct BezierNode {
    /// Anchor position `(x, y)` in document pixel coordinates.
    #[get(type(copy))]
    pub(crate) anchor: (f32, f32),
    /// Incoming cubic control handle `(x, y)` approaching this anchor.
    #[get(type(copy))]
    pub(crate) in_handle: (f32, f32),
    /// Outgoing cubic control handle `(x, y)` leaving this anchor.
    #[get(type(copy))]
    pub(crate) out_handle: (f32, f32),
}

/// Ordered sequence of cubic Bezier nodes forming an open or closed subpath.
#[derive(Clone, Data, Debug, Default, Deserialize, New, PartialEq, Serialize)]
pub struct VectorPath {
    /// Ordered cubic Bezier control anchors.
    #[get(skip)]
    pub(crate) nodes: Vec<BezierNode>,
    /// Whether the final anchor connects back to the first anchor.
    #[get(type(copy))]
    pub(crate) closed: bool,
}

/// Non-destructive vector shape definition with boolean subpaths, fill, and stroke.
#[derive(Clone, Data, Debug, Default, Deserialize, New, PartialEq, Serialize)]
pub struct ShapeLayer {
    /// Ordered `(subpath, boolean_op)` entries evaluated sequentially.
    #[get(skip)]
    pub(crate) paths: Vec<(VectorPath, PathBoolOp)>,
    /// Optional linear RGBA fill color.
    #[get(type(copy))]
    pub(crate) fill_color: Option<[f32; 4]>,
    /// Optional linear RGBA stroke color.
    #[get(type(copy))]
    pub(crate) stroke_color: Option<[f32; 4]>,
    /// Stroke thickness in pixels (`0..=256`).
    #[get(type(copy))]
    pub(crate) stroke_width: f32,
    /// When `true`, uses the even-odd parity fill rule instead of non-zero winding.
    #[get(type(copy))]
    pub(crate) even_odd: bool,
}

/// Non-destructive resolution-independent vector mask attached to a layer.
#[derive(Clone, Data, Debug, Deserialize, New, PartialEq, Serialize)]
pub struct VectorMask {
    /// Ordered `(subpath, boolean_op)` entries defining the mask silhouette.
    #[get(skip)]
    pub(crate) paths: Vec<(VectorPath, PathBoolOp)>,
    /// Bypass flag preserving the stored vector mask when disabled.
    #[get(type(copy))]
    pub(crate) enabled: bool,
    /// Whether the rasterized silhouette is inverted (`1 - coverage`).
    #[get(type(copy))]
    pub(crate) inverted: bool,
    /// Non-destructive feather radius in pixels (`0..=512`).
    #[get(type(copy))]
    pub(crate) feather: f32,
    /// Non-destructive density scaling in `0..=1`.
    #[get(type(copy))]
    pub(crate) density: f32,
    /// When `true`, uses the even-odd parity fill rule instead of non-zero winding.
    #[get(type(copy))]
    pub(crate) even_odd: bool,
}
