/// Default style name assigned to parsed subtitle cues.
pub(crate) const DEFAULT_SUBTITLE_STYLE: &str = "Default";
/// Default name assigned to newly created subtitle tracks.
pub(crate) const DEFAULT_SUBTITLE_TRACK_NAME: &str = "Subtitles 1";
/// WebVTT header magic prefix.
pub(crate) const VTT_HEADER: &str = "WEBVTT";
/// WebVTT comment block prefix.
pub(crate) const VTT_NOTE_PREFIX: &str = "NOTE";
/// WebVTT style block prefix.
pub(crate) const VTT_STYLE_PREFIX: &str = "STYLE";
/// Subtitle cue timing range separator token.
pub(crate) const SUBTITLE_ARROW: &str = "-->";
/// ASS script header marker.
pub(crate) const ASS_SECTION_SCRIPT: &str = "[Script Info]";
/// ASS events section header marker.
pub(crate) const ASS_SECTION_EVENTS: &str = "[Events]";
/// ASS dialogue event line prefix.
pub(crate) const ASS_PREFIX_DIALOGUE: &str = "Dialogue:";
/// ASS format line prefix.
pub(crate) const ASS_PREFIX_FORMAT: &str = "Format:";
/// ASS standard serialized header prelude.
pub(crate) const ASS_SERIALIZE_HEADER: &str = "[Script Info]\nScriptType: v4.00+\nPlayResX: 1920\nPlayResY: 1080\n\n[V4+ Styles]\nFormat: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding\nStyle: Default,Arial,48,&H00FFFFFF,&H000000FF,&H00000000,&H80000000,0,0,0,0,100,100,0,0,1,2,1,2,20,20,40,1\n\n[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\n";
/// ASS newline escape sequence (uppercase).
pub(crate) const ASS_NEWLINE_UPPER: &str = "\\N";
/// ASS newline escape sequence (lowercase).
pub(crate) const ASS_NEWLINE_LOWER: &str = "\\n";
/// ASS format column name for start time.
pub(crate) const ASS_COL_START: &str = "start";
/// ASS format column name for end time.
pub(crate) const ASS_COL_END: &str = "end";
/// ASS format column name for style name.
pub(crate) const ASS_COL_STYLE: &str = "style";
/// ASS format column name for dialogue text.
pub(crate) const ASS_COL_TEXT: &str = "text";
/// Error returned when subtitle parsing fails or yields invalid timing.
pub(crate) const ERR_SUBTITLE_PARSE: &str = "failed to parse subtitle cues";
/// Error returned when a referenced subtitle track does not exist.
pub(crate) const ERR_SUBTITLE_TRACK_NOT_FOUND: &str = "subtitle track not found";
