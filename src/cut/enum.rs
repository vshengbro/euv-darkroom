use super::*;

/// One explicit edit to the strength track at the current source time.
#[derive(Clone, Copy)]
pub(super) enum LevelEdit {
    /// Insert or replace a point.
    Set(u8),
    /// Drop only the point at the playhead.
    Delete,
    /// Replace the track with its rounded current value.
    Freeze,
}

/// Only a speculative effect proof may be superseded by the next command.
#[derive(Clone, Copy)]
pub(super) enum FrameRequest {
    /// Automatically show the selected effect without reserving the editor.
    Effect,
    /// Explicitly inspect a frame or prepare the canvas for a gesture.
    Inspect(View),
    /// Advance the playhead only after a successful decode.
    Seek(FrameSeek),
}

/// A preview shows either the finished pixels or the input to a spatial edit.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum View {
    /// Apply all settings.
    Processed,
    /// Select a rectangle on the original, oriented image.
    Crop,
    /// Select a rectangle within the crop, before applying its effect.
    Mask,
    /// Place a fixed-size mask by its center in the post-crop frame.
    Destination,
}

/// Frame navigation is absolute in the source, never relative to the in point.
#[derive(Clone, Copy)]
pub(super) enum Navigation {
    /// Move by one frame within the current trim.
    Step(i32),
    /// Jump to a zero-based nominal frame without changing the trim.
    Frame(u32),
}

/// A clip boundary operation anchored to the current playhead.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Mark {
    /// Start the selection at the current nominal frame.
    In,
    /// Include the current nominal frame in the selection.
    Out,
    /// Select the entire file even if the duration is unknown.
    Full,
}
