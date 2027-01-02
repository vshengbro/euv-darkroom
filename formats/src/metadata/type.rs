pub(crate) type TiffGeometry = (u32, u32, u32);
pub(crate) type TiffMetadataParsed = (Vec<(String, String)>, Option<TiffGeometry>);
pub(crate) type GpsCoordinates = (Option<f64>, Option<f64>, Option<f64>);
