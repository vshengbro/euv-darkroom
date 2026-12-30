use super::*;

/// Inherent implementation of [`VideoTracker`].
impl VideoTracker {
    /// Tracks a normalized target patch across a frame sequence using subpixel NCC.
    ///
    /// # Arguments
    /// - `&[Rgba32FImage]` - Ordered frame sequence of matching dimensions.
    /// - `f64` - Sequence frame rate in fps.
    /// - `f64` - Timeline start time of frame 0 in seconds.
    /// - `&TrackPatch` - Initial target region on frame 0 and search radius.
    ///
    /// # Returns
    /// `Result<Vec<TrackPoint>, String>` - Per-frame cumulative normalized offsets and confidences.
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
    /// `Vec<MaskKeyframe>` - Ready-to-attach linear mask keyframes.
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

    /// Stabilizes camera shake across a frame sequence via trajectory smoothing.
    ///
    /// # Arguments
    /// - `&[Rgba32FImage]` - Input unstable video frames.
    /// - `usize` - Temporal smoothing window half-radius in frames.
    /// - `i32` - Inter-frame NCC search radius in pixels.
    ///
    /// # Returns
    /// `Result<Vec<Rgba32FImage>, String>` - Stabilized frames with smooth motion.
    pub fn stabilize_sequence(
        frames: &[Rgba32FImage],
        smooth_radius: usize,
        search_radius: i32,
    ) -> Result<Vec<Rgba32FImage>, String> {
        stabilize_frames(frames, smooth_radius, search_radius)
    }
}
