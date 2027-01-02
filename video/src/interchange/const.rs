/// Error returned when an EDL document contains no valid CMX 3600 edit events.
pub(crate) const ERR_EDL_FORMAT: &str = "invalid or empty CMX 3600 EDL";
/// CMX 3600 header prefix for sequence title.
pub(crate) const EDL_PREFIX_TITLE: &str = "TITLE:";
/// CMX 3600 frame count mode line for non-drop-frame timecode.
pub(crate) const EDL_FCM_NDF: &str = "FCM: NON-DROP FRAME";
/// CMX 3600 comment prefix for clip display name.
pub(crate) const EDL_PREFIX_CLIP_NAME: &str = "* FROM CLIP NAME:";
/// CMX 3600 comment prefix for media source file path.
pub(crate) const EDL_PREFIX_SOURCE_FILE: &str = "* SOURCE FILE:";
/// CMX 3600 comment prefix storing exact sequence frame rate.
pub(crate) const EDL_PREFIX_FPS: &str = "* VIDEO FPS:";
/// CMX 3600 comment prefix storing timeline marker locators.
pub(crate) const EDL_PREFIX_LOC: &str = "* LOC:";
/// Default CMX 3600 reel identifier for file-backed clips.
pub(crate) const EDL_DEFAULT_REEL: &str = "AX";
/// CMX 3600 black/generator reel identifier.
pub(crate) const EDL_BLACK_REEL: &str = "BL";
/// Default CMX 3600 marker locator color label.
pub(crate) const EDL_LOC_COLOR_CYAN: &str = "CYAN";
/// Default marker label when an EDL locator omits text.
pub(crate) const EDL_DEFAULT_MARKER_NAME: &str = "Marker";
/// XML 1.0 UTF-8 declaration header for FCPXML export.
pub(crate) const FCPXML_HEADER: &str =
    "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE fcpxml>\n<fcpxml version=\"1.9\">\n";
/// Closing tag for an FCPXML document.
pub(crate) const FCPXML_FOOTER: &str = "</fcpxml>\n";
/// XML escaped ampersand entity.
pub(crate) const XML_ENT_AMP: &str = "&amp;";
/// XML escaped less-than entity.
pub(crate) const XML_ENT_LT: &str = "&lt;";
/// XML escaped greater-than entity.
pub(crate) const XML_ENT_GT: &str = "&gt;";
/// XML escaped double-quote entity.
pub(crate) const XML_ENT_QUOT: &str = "&quot;";
/// XML escaped single-quote entity.
pub(crate) const XML_ENT_APOS: &str = "&apos;";
/// Default FCPXML event container name.
pub(crate) const FCPXML_EVENT_NAME: &str = "Timeline";
/// Default FCPXML transition name for cross-dissolves.
pub(crate) const FCPXML_TRANS_DISSOLVE: &str = "Cross Dissolve";
/// Default FCPXML transition name for wipes and pushes.
pub(crate) const FCPXML_TRANS_WIPE: &str = "Wipe";
/// Default FCPXML zero-second rational duration string.
pub(crate) const FCPXML_ZERO_SEC: &str = "0s";
/// Default FCPXML point marker duration fallback in seconds.
pub(crate) const FCPXML_POINT_MARKER_DUR: f64 = 1.0 / 30.0;
/// CMX 3600 padded cut transition column token.
pub(crate) const EDL_TRANS_CUT: &str = "C       ";
/// Opening `<resources>` XML tag line.
pub(crate) const FCPXML_RESOURCES_OPEN: &str = "    <resources>\n";
/// Closing `</resources>` XML tag line.
pub(crate) const FCPXML_RESOURCES_CLOSE: &str = "    </resources>\n";
/// Opening `<library>` XML tag line.
pub(crate) const FCPXML_LIBRARY_OPEN: &str = "    <library>\n";
/// Opening `<spine>` XML tag line.
pub(crate) const FCPXML_SPINE_OPEN: &str = "                    <spine>\n";
/// Closing tags for `<spine>`, `<sequence>`, `<project>`, `<event>` and `<library>`.
pub(crate) const FCPXML_BODY_CLOSE: &str = "                    </spine>\n                </sequence>\n            </project>\n        </event>\n    </library>\n";
/// FFmpeg metadata file header for chapter export.
pub(crate) const FFMETADATA_HEADER: &str = ";FFMETADATA1\n";
/// FFmpeg metadata chapter section marker.
pub(crate) const FFMETADATA_CHAPTER: &str = "[CHAPTER]\nTIMEBASE=1/1000\n";
/// Maximum chapter timestamp in seconds (`99:59:59`) clamped before millisecond conversion.
pub(crate) const MAX_CHAPTER_TIME_SEC: f64 = 359_999.0;
