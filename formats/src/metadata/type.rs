pub(crate) type TiffGeometry = (u32, u32, u32);
pub(crate) type TiffMetadataParsed = (Vec<(String, String)>, Option<TiffGeometry>);
