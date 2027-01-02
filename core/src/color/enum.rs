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

/// Supported display, HDR broadcast, and cinema camera transfer functions.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, Hash, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TransferFunction {
    /// Clamped display sRGB transfer curve in `[0, 1]`.
    #[default]
    Srgb,
    /// Sign-preserving extended scRGB / IEC 61966-2-1 HDR sRGB curve.
    SrgbExtended,
    /// SMPTE ST 2084 Perceptual Quantizer (`1.0` linear = 10,000 nits).
    PqSt2084,
    /// ITU-R BT.2100 Hybrid Log-Gamma transfer curve.
    Hlg,
    /// Adobe RGB (1998) pure 2.19921875 gamma transfer curve.
    AdobeRgb22,
    /// ITU-R BT.709 broadcast camera OETF/EOTF curve.
    Rec709,
    /// Academy ACEScct quasi-logarithmic grading transfer curve.
    AcesCct,
    /// Sony S-Log3 cinema camera transfer curve.
    SonySLog3,
    /// ARRI LogC3 (EI 800) cinema camera transfer curve.
    ArriLogC3,
    /// ARRI LogC4 cinema camera transfer curve.
    ArriLogC4,
}
