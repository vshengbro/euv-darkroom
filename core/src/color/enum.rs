use super::*;

/// Supported linear scene-referred RGB working and output color spaces.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, Hash, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkingColorSpace {
    /// Standard linear sRGB / Rec. 709 primaries (D65).
    #[default]
    LinearSrgb,
    /// Apple / DCI Display P3 wide-gamut primaries (D65).
    DisplayP3,
    /// Adobe RGB (1998) wide-gamut photography primaries (D65).
    AdobeRgb,
    /// Academy Color Encoding System AP1 linear working primaries.
    AcesCg,
    /// ITU-R BT.2020 ultra-wide broadcast/HDR primaries (D65).
    Rec2020,
}
