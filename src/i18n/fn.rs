use super::*;

/// Select the localized caption for `locale` from a bilingual `(zh, en)` pair.
///
/// # Arguments
///
/// - `StudioLocale` - Active studio language.
/// - `(&'static str, &'static str)` - Chinese and English label pair.
///
/// # Returns
///
/// - `&'static str`: Localized text.
pub(crate) fn tr(locale: StudioLocale, pair: (&'static str, &'static str)) -> &'static str {
    match locale {
        StudioLocale::Zh => pair.0,
        StudioLocale::En => pair.1,
    }
}

/// Read the active locale without reactive tracking and resolve a bilingual caption.
///
/// # Arguments
///
/// - `Desk` - Active editor signals.
/// - `(&'static str, &'static str)` - Chinese and English label pair.
///
/// # Returns
///
/// - `&'static str`: Localized text.
pub(crate) fn t_untracked(d: Desk, pair: (&'static str, &'static str)) -> &'static str {
    tr(d.extras.locale.get_untracked(), pair)
}
