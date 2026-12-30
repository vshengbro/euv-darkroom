/// Which side of the unit interval to select in linear RGB.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RangeSide {
    /// At least one component is negative.
    Below,
    /// At least one component is above one.
    Above,
}
