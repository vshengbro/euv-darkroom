use super::*;

/// Stateless planar motion tracking and video stabilization service.
pub struct VideoTracker;

/// Normalized initial target region for planar patch tracking.
#[derive(Clone, Copy, Data, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct TrackPatch {
    /// Left origin in normalized `0..=1` coordinates.
    #[get(type(copy))]
    pub(crate) x: f32,
    /// Top origin in normalized `0..=1` coordinates.
    #[get(type(copy))]
    pub(crate) y: f32,
    /// Patch width in normalized `0..=1` coordinates.
    #[get(type(copy))]
    pub(crate) width: f32,
    /// Patch height in normalized `0..=1` coordinates.
    #[get(type(copy))]
    pub(crate) height: f32,
    /// Maximum inter-frame search radius in pixels.
    #[get(type(copy))]
    pub(crate) search_radius: i32,
}

/// Measured tracked motion offset at one frame timestamp.
#[derive(Clone, Copy, Data, Debug, Deserialize, PartialEq, Serialize)]
pub struct TrackPoint {
    /// Timeline timestamp in seconds.
    #[get(type(copy))]
    pub(crate) time_sec: f64,
    /// Cumulative horizontal shift in normalized canvas width units.
    #[get(type(copy))]
    pub(crate) dx: f32,
    /// Cumulative vertical shift in normalized canvas height units.
    #[get(type(copy))]
    pub(crate) dy: f32,
    /// Normalized cross-correlation match confidence in `-1..=1`.
    #[get(type(copy))]
    pub(crate) confidence: f32,
}
