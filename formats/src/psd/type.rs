use super::*;

pub(crate) type ClippedPixel<'a> = ((usize, (&'a mut [f32], &'a [f32])), &'a mut f32);
pub(crate) type DecodedChannelSlot<'a> = (Option<usize>, Option<Cow<'a, [u8]>>);
pub(crate) type FusedPlaneRow<'a> = (
    (((&'a mut [u8], &'a mut [u8]), &'a mut [u8]), &'a mut [u8]),
    &'a [[f32; 4]],
);
pub(crate) type PsdEncodedLayer = (Vec<u8>, Vec<Vec<u8>>);
