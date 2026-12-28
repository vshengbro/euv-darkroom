//! darkroom-formats
//!
//! Linear-light image and astronomy file I/O for Darkroom.

mod astro;
mod color;
mod common;
mod preview;
mod psd;

pub use {
    astro::SerWindow,
    common::Formats,
    psd::{PsdBlend, PsdLayer},
};

pub(crate) use astro::*;
pub(crate) use color::*;
pub(crate) use common::*;
#[cfg(all(feature = "rawler", not(target_arch = "wasm32")))]
pub(crate) use image::ImageBuffer;
pub(crate) use image::{
    AnimationDecoder, ColorType, DynamicImage, ExtendedColorType, Frame, Frames, ImageDecoder,
    ImageEncoder, ImageError, ImageFormat, ImageReader, Rgba, Rgba32FImage, RgbaImage,
    codecs::{
        gif::GifDecoder, jpeg::JpegEncoder, openexr::OpenExrEncoder, png::PngEncoder,
        tiff::TiffEncoder, webp::WebPEncoder,
    },
    imageops,
    metadata::Orientation,
};
pub(crate) use lombok_macros::{Getter, Setter};
#[cfg(all(feature = "rawler", not(target_arch = "wasm32")))]
pub(crate) use rawler::{RawImage, RawlerError, decoders, imgop, rawsource};
pub(crate) use rayon::prelude::*;
pub(crate) use {
    flate2::{Compression, read::ZlibDecoder, write::ZlibEncoder},
    std::{
        collections::BTreeMap,
        io::{self, Cursor, Read, Write},
        str,
    },
};

/// Decode a RAW source through the optional native decoder.
///
/// # Arguments
/// - `&rawsource::RawSource` - Opened native RAW source.
/// - `&decoders::RawDecodeParams` - Decoder configuration.
///
/// # Returns
/// - `Result<RawImage, RawlerError>` - Decoded native frame or decoder error.
#[cfg(all(feature = "rawler", not(target_arch = "wasm32")))]
pub(crate) fn decode_raw_source(
    source: &rawsource::RawSource,
    params: &decoders::RawDecodeParams,
) -> Result<RawImage, RawlerError> {
    rawler::decode(source, params)
}

/// Run a fallible RAW operation while converting panic payloads to errors.
///
/// # Arguments
/// - `F` - RAW operation to execute.
/// - `&str` - Message used when the payload has no readable text.
///
/// # Returns
/// - `Result<T, String>` - Operation result or readable panic text.
#[cfg(all(feature = "rawler", not(target_arch = "wasm32")))]
pub(crate) fn raw_catch<T, F>(operation: F, fallback: &str) -> Result<T, String>
where
    F: FnOnce() -> T,
{
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(operation)).map_err(
        |payload: Box<dyn std::any::Any + Send>| {
            payload
                .downcast_ref::<String>()
                .cloned()
                .or_else(|| {
                    payload
                        .downcast_ref::<&str>()
                        .map(|value: &&str| (*value).to_string())
                })
                .unwrap_or_else(|| fallback.to_string())
        },
    )
}

/// Convert an image-library error into the crate's string error type.
///
/// # Arguments
/// - `ImageError` - Error returned by the image codec.
///
/// # Returns
/// `String` - Descriptive error message.
pub(crate) fn map_image_error(error: ImageError) -> String {
    error.to_string()
}
