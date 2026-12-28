use super::*;

/// Cursor over the bytes of an encoded project.
#[derive(Data, Debug)]
pub(crate) struct Reader<'a> {
    /// Remaining project bytes.
    #[get(pub(crate))]
    #[get_mut(skip)]
    #[set(skip)]
    pub(crate) bytes: &'a [u8],
    /// Offset of the next unread byte.
    #[get(pub(crate), type(copy))]
    #[get_mut(skip)]
    #[set(pub(crate))]
    pub(crate) offset: usize,
}
