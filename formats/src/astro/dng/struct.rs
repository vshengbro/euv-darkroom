use super::*;

/// Configuration and metadata tags for writing 16-bit Linear Adobe DNG 1.4 files.
#[derive(Clone, Data, Debug, Deserialize, PartialEq, Serialize)]
pub struct DngEncodeOptions {
    /// Camera manufacturer string written to TIFF `Make` (`0x010F`).
    #[serde(default)]
    pub(crate) camera_make: String,
    /// Camera model string written to TIFF `Model` (`0x0110`) and `UniqueCameraModel` (`0xC614`).
    #[serde(default)]
    pub(crate) camera_model: String,
    /// Authoring software string written to TIFF `Software` (`0x0131`).
    #[serde(default)]
    pub(crate) software: String,
    /// Lens model string written to EXIF `LensModel` (`0xA434`).
    #[serde(default)]
    pub(crate) lens_model: String,
    /// Capture timestamp written to TIFF `DateTime` (`0x0132`) and EXIF `DateTimeOriginal` (`0x9003`).
    #[serde(default)]
    pub(crate) datetime: String,
    /// EXIF orientation (`1..=8`, default `1`).
    #[get(type(copy))]
    #[serde(default)]
    pub(crate) orientation: u16,
    /// DNG `BaselineExposure` EV shift (`0xC62A`, default `0.0`).
    #[get(type(copy))]
    #[serde(default)]
    pub(crate) baseline_exposure: f32,
    /// DNG `AsShotNeutral` triplet (`0xC628`, default `[1.0, 1.0, 1.0]`).
    #[get(type(copy))]
    #[serde(default)]
    pub(crate) as_shot_neutral: [f32; 3],
    /// DNG `ColorMatrix1` mapping CIE XYZ D50 to camera linear RGB (`0xC621`).
    #[get(type(copy))]
    #[serde(default)]
    pub(crate) color_matrix_1: [[f32; 3]; 3],
    /// DNG `CalibrationIlluminant1` EXIF light source code (`0xC65A`, default `21` = D65).
    #[get(type(copy))]
    #[serde(default)]
    pub(crate) calibration_illuminant_1: u16,
    /// Optional EXIF ISO sensitivity (`0` omits the tag).
    #[get(type(copy))]
    #[serde(default)]
    pub(crate) iso: u32,
    /// Optional EXIF exposure time in seconds (`0.0` omits the tag).
    #[get(type(copy))]
    #[serde(default)]
    pub(crate) exposure_sec: f64,
    /// Optional EXIF aperture f-number (`0.0` omits the tag).
    #[get(type(copy))]
    #[serde(default)]
    pub(crate) f_number: f32,
    /// Optional EXIF focal length in millimeters (`0.0` omits the tag).
    #[get(type(copy))]
    #[serde(default)]
    pub(crate) focal_length_mm: f32,
    /// Optional UTF-8 Adobe XMP RDF/XML packet embedded in TIFF tag `0x02BC`.
    #[serde(default)]
    pub(crate) xmp_xml: String,
}
