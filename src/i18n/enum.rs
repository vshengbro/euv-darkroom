/// Active studio user-interface language.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum StudioLocale {
    /// Simplified Chinese interface (default).
    #[default]
    Zh,
    /// English interface.
    En,
}
