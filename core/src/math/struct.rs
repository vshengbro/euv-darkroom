use super::*;

/// Stateless namespace for shared image validation, order statistics, and deterministic hashing.
pub struct ImageMath;

/// Geometric statistics for one foreground connected component (`label >= 1`).
#[derive(Clone, Debug, Deserialize, Getter, PartialEq, Serialize)]
pub struct ConnectedComponent {
    /// Positive 1-based component identifier matching entries in the label map.
    #[get(type(copy))]
    pub(crate) label: u32,
    /// Number of foreground pixels belonging to this component.
    #[get(type(copy))]
    pub(crate) area: u64,
    /// Inclusive minimum X pixel coordinate of the bounding box.
    #[get(type(copy))]
    pub(crate) min_x: u32,
    /// Inclusive minimum Y pixel coordinate of the bounding box.
    #[get(type(copy))]
    pub(crate) min_y: u32,
    /// Exclusive maximum X pixel coordinate of the bounding box (`max_x > min_x`).
    #[get(type(copy))]
    pub(crate) max_x: u32,
    /// Exclusive maximum Y pixel coordinate of the bounding box (`max_y > min_y`).
    #[get(type(copy))]
    pub(crate) max_y: u32,
    /// Arithmetic X centroid across all pixels in the component.
    #[get(type(copy))]
    pub(crate) centroid_x: f32,
    /// Arithmetic Y centroid across all pixels in the component.
    #[get(type(copy))]
    pub(crate) centroid_y: f32,
}

/// Result of two-pass union-find connected-components labeling over a binary mask.
#[derive(Clone, Debug, Deserialize, Getter, PartialEq, Serialize)]
pub struct ConnectedComponentsResult {
    /// Row-major per-pixel label plane (`0` = background, `1..=components.len()` = component label).
    pub(crate) labels: Vec<u32>,
    /// Per-component metadata ordered by contiguous 1-based label (`components[label - 1]`).
    pub(crate) components: Vec<ConnectedComponent>,
}

/// Provisional component accumulator merged across union-find equivalence classes.
#[derive(Clone, Copy)]
pub(crate) struct ProvComponentStat {
    /// Pixel count accumulated for this provisional label.
    pub(crate) area: u64,
    /// Minimum X coordinate seen so far.
    pub(crate) min_x: u32,
    /// Minimum Y coordinate seen so far.
    pub(crate) min_y: u32,
    /// Exclusive maximum X coordinate seen so far.
    pub(crate) max_x: u32,
    /// Exclusive maximum Y coordinate seen so far.
    pub(crate) max_y: u32,
    /// Sum of X coordinates in `f64` precision.
    pub(crate) sum_x: f64,
    /// Sum of Y coordinates in `f64` precision.
    pub(crate) sum_y: f64,
}

/// Sub-bin summary tracking exact `(count, min_key, max_key)` for 22-bit radix quantile refinement.
#[derive(Clone, Copy)]
pub(crate) struct RadixSubBin {
    /// Number of finite samples landing in this 22-bit sub-bin.
    pub(crate) count: u64,
    /// Minimum ordered `u32` key seen in this sub-bin.
    pub(crate) min_key: u32,
    /// Maximum ordered `u32` key seen in this sub-bin.
    pub(crate) max_key: u32,
}

/// Dense 2D optical flow field storing per-pixel horizontal and vertical displacements `(dx, dy)`.
#[derive(Clone, Debug, Deserialize, Getter, PartialEq, Serialize)]
pub struct FlowField {
    /// Flow field width in pixels.
    #[get(type(copy))]
    pub(crate) width: usize,
    /// Flow field height in pixels.
    #[get(type(copy))]
    pub(crate) height: usize,
    /// Row-major horizontal displacement (`target(x + dx, y + dy) ~= reference(x, y)`).
    pub(crate) dx: Vec<f32>,
    /// Row-major vertical displacement (`target(x + dx, y + dy) ~= reference(x, y)`).
    pub(crate) dy: Vec<f32>,
}

/// One level of the 2x2 Galerkin aggregation multi-grid Poisson hierarchy padded with a 1-pixel zero sentinel border.
pub(crate) struct PoissonLevel {
    /// Active interior grid width (`stride = bw + 2`).
    pub(crate) bw: usize,
    /// Active interior grid height (`rows = bh + 2`).
    pub(crate) bh: usize,
    /// Total number of active cells on this level.
    pub(crate) active_count: usize,
    /// Linear index of the first active cell (used only to pin the coarsest level on pure-Neumann domains).
    pub(crate) first_active: usize,
    /// Per-cell active mask (`1` inside masked domain, `0` Dirichlet boundary or sentinel).
    pub(crate) active: Vec<u8>,
    /// Double-precision Galerkin diagonal `A_ii` (`empty` in `f32` fast-path mode).
    pub(crate) deg: Vec<f64>,
    /// Double-precision reciprocal diagonal `1 / A_ii` (`empty` in `f32` fast-path mode).
    pub(crate) inv_deg: Vec<f64>,
    /// Double-precision 4-neighbor Galerkin coupling weights `[w_l, w_r, w_u, w_d]` (`empty` on level 0 or `f32` mode).
    pub(crate) weights: Vec<[f64; 4]>,
    /// Single-precision Galerkin diagonal `A_ii` (`empty` in `f64` HDR mode).
    pub(crate) deg_f32: Vec<f32>,
    /// Single-precision reciprocal diagonal `1 / A_ii` (`empty` in `f64` HDR mode).
    pub(crate) inv_deg_f32: Vec<f32>,
    /// Single-precision 4-neighbor Galerkin coupling weights `[w_l, w_r, w_u, w_d]` (`empty` on level 0 or `f64` mode).
    pub(crate) weights_f32: Vec<[f32; 4]>,
    /// Per-row flag (`bh + 2`) set on level 0 when every cell `1..=bw` on the row is active with `deg == 4`.
    pub(crate) full_interior_row: Vec<bool>,
}
