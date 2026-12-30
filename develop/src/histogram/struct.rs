use super::*;

/// Linear RGB excursions in the visible composite, before any display transform.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, Getter, PartialEq, Serialize)]
pub struct LinearRange {
    /// Visible finite pixels with positive selection coverage, counted once each.
    #[get(type(copy))]
    pub(crate) visible: u64,
    /// Number of pixels with a strictly negative component, in RGB order.
    #[get(type(copy))]
    pub(crate) below: [u64; 3],
    /// Number of pixels with a component strictly above one, in RGB order.
    #[get(type(copy))]
    pub(crate) above: [u64; 3],
    /// Number of distinct pixels below zero in any channel.
    #[get(type(copy))]
    pub(crate) shadows: u64,
    /// Number of distinct pixels above one in any channel.
    #[get(type(copy))]
    pub(crate) highlights: u64,
}
