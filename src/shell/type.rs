use super::*;

/// Bilingual label pair `(zh, en)` used by compact dock controls.
pub(crate) type DockLabel = (&'static str, &'static str);

/// Single entry describing one button in the compact Left Tool Dock.
pub(crate) type DockToolEntry = (DockLabel, DockLabel, bool, usize, ToolPanel);

/// Compact metadata tuple rendered for each tab in the multi-project tab strip.
pub(crate) type TabStripItem = (usize, u64, ProjectKind, String, bool, u64);
