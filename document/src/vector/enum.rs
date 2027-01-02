use super::*;

/// Boolean combination mode between consecutive vector subpaths.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PathBoolOp {
    /// Add subpath interior into the combined silhouette.
    #[default]
    Union,
    /// Carve subpath interior out of the accumulated silhouette.
    Subtract,
    /// Retain only pixels inside both the accumulated silhouette and this subpath.
    Intersect,
    /// Exclusive-OR (symmetric difference) between accumulated silhouette and this subpath.
    Exclude,
}
