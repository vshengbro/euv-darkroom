/// Active page under the tools tab.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum ToolPanel {
    #[default]
    Shelf,
    Luminosity,
    ColorRange,
    Gradient,
    Stamp,
    Refine,
}
