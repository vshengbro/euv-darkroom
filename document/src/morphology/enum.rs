#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum SelectionMorphology {
    Expand,
    Contract,
    Rim,
}
