use super::*;

/// Default identity 4-DOF similarity motion.
impl Default for Motion4Dof {
    /// Creates an identity motion estimate with unit scale and zero translation or rotation.
    ///
    /// # Returns
    /// - `Self` - Identity [`Motion4Dof`].
    fn default() -> Self {
        Self {
            tx: 0.0,
            ty: 0.0,
            rotation_deg: 0.0,
            scale: 1.0,
            confidence: 0.0,
        }
    }
}

/// Inherent implementation of [`VideoTracker`].
impl VideoTracker {
    /// Tracks a normalized target region between two consecutive frames via illumination-invariant FFT phase correlation.
    ///
    /// # Arguments
    /// - `&Rgba32FImage` - Earlier reference frame.
    /// - `&Rgba32FImage` - Subsequent target frame of matching dimensions.
    /// - `&TrackPatch` - Normalized target region and pixel search radius.
    ///
    /// # Returns
    /// - `Result<TrackPoint, String>` - Subpixel normalized displacement `(dx, dy)` and correlation confidence.
    pub fn track_region(
        prev: &Rgba32FImage,
        curr: &Rgba32FImage,
        patch: &TrackPatch,
    ) -> Result<TrackPoint, String> {
        track_region_pair(prev, curr, patch)
    }

    /// Tracks a normalized target patch across a frame sequence using subpixel FFT phase correlation.
    ///
    /// # Arguments
    /// - `&[Rgba32FImage]` - Ordered frame sequence of matching dimensions.
    /// - `f64` - Sequence frame rate in fps.
    /// - `f64` - Timeline start time of frame 0 in seconds.
    /// - `&TrackPatch` - Initial target region on frame 0 and search radius.
    ///
    /// # Returns
    /// - `Result<Vec<TrackPoint>, String>` - Per-frame cumulative normalized offsets and confidences.
    pub fn track_sequence(
        frames: &[Rgba32FImage],
        fps: f64,
        start_sec: f64,
        patch: &TrackPatch,
    ) -> Result<Vec<TrackPoint>, String> {
        track_patch_sequence(frames, fps, start_sec, patch)
    }

    /// Converts tracked planar points directly into animated [`MaskKeyframe`]s.
    ///
    /// # Arguments
    /// - `&[TrackPoint]` - Measured motion trajectory.
    ///
    /// # Returns
    /// - `Vec<MaskKeyframe>` - Ready-to-attach linear mask keyframes.
    pub fn to_mask_keyframes(points: &[TrackPoint]) -> Vec<MaskKeyframe> {
        points
            .iter()
            .map(|pt: &TrackPoint| MaskKeyframe {
                time_sec: pt.get_time_sec(),
                tx: pt.get_dx(),
                ty: pt.get_dy(),
                scale_x: 1.0,
                scale_y: 1.0,
                rotation_deg: 0.0,
                opacity: 1.0,
                interp: KeyframeInterp::Linear,
            })
            .collect()
    }

    /// Estimates illumination-invariant 4-DOF similarity motion (translation, rotation and scale) between two frames via FFT phase correlation.
    ///
    /// # Arguments
    /// - `&Rgba32FImage` - Earlier reference frame.
    /// - `&Rgba32FImage` - Subsequent target frame.
    /// - `i32` - Inter-frame search radius in pixels.
    ///
    /// # Returns
    /// - `Motion4Dof` - Estimated similarity transform from `prev` to `curr`.
    pub fn estimate_4dof_motion(
        prev: &Rgba32FImage,
        curr: &Rgba32FImage,
        search_radius: i32,
    ) -> Motion4Dof {
        estimate_4dof_pair(prev, curr, search_radius)
    }

    /// Computes per-frame 4-DOF stabilization compensation transforms across a frame sequence via parallel FFT phase correlation.
    ///
    /// # Arguments
    /// - `&[Rgba32FImage]` - Input unstable video frames.
    /// - `usize` - Temporal smoothing window half-radius in frames.
    /// - `i32` - Inter-frame search radius in pixels.
    ///
    /// # Returns
    /// - `Result<Vec<Motion4Dof>, String>` - Per-frame compensation similarity transforms aligning each frame to the smoothed camera path.
    pub fn estimate_stabilization(
        frames: &[Rgba32FImage],
        smooth_radius: usize,
        search_radius: i32,
    ) -> Result<Vec<Motion4Dof>, String> {
        estimate_stabilization_trajectory(frames, smooth_radius, search_radius)
    }

    /// Stabilizes camera translation, rotation and scale shake across a frame sequence via FFT 4-DOF trajectory smoothing.
    ///
    /// # Arguments
    /// - `&[Rgba32FImage]` - Input unstable video frames.
    /// - `usize` - Temporal smoothing window half-radius in frames.
    /// - `i32` - Inter-frame search radius in pixels.
    ///
    /// # Returns
    /// - `Result<Vec<Rgba32FImage>, String>` - Stabilized frames with smooth 4-DOF camera motion.
    pub fn stabilize_sequence(
        frames: &[Rgba32FImage],
        smooth_radius: usize,
        search_radius: i32,
    ) -> Result<Vec<Rgba32FImage>, String> {
        stabilize_frames(frames, smooth_radius, search_radius)
    }

    /// Detects hard editorial scene cuts across a frame sequence using parallel color-histogram and spatial-grid signatures.
    ///
    /// # Arguments
    /// - `&[Rgba32FImage]` - Ordered frame sequence.
    /// - `f64` - Sequence frame rate in frames per second.
    /// - `f32` - Dissimilarity threshold in `0..=1` (typically `0.30..=0.45`).
    ///
    /// # Returns
    /// - `Vec<SceneCut>` - Detected scene cuts sorted by ascending frame index.
    pub fn detect_scene_cuts(frames: &[Rgba32FImage], fps: f64, threshold: f32) -> Vec<SceneCut> {
        detect_scene_cuts_impl(frames, fps, threshold)
    }
}
