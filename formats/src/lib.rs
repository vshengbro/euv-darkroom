//! darkroom-formats
//!
//! Linear-light image and astronomy file I/O for Darkroom.

mod astro;
mod color;
mod common;
mod metadata;
mod preview;
mod psd;

pub use {
    astro::SerWindow,
    common::{
        ExportBitDepth, ExportOptions, Formats, RawDevelopOptions, RawHighlightMode,
        RawWhiteBalance,
    },
    metadata::MediaMetadata,
    psd::{PsdBlend, PsdLayer},
};

pub use darkroom_core::WorkingColorSpace;

pub(crate) use astro::*;
pub(crate) use color::*;
pub(crate) use common::*;
pub(crate) use darkroom_core::{BlendMode, ColorMath};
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
pub(crate) use lombok_macros::{Data, Getter, Setter};
pub(crate) use metadata::*;
pub(crate) use psd::*;
#[cfg(all(feature = "rawler", not(target_arch = "wasm32")))]
pub(crate) use rawler::{
    RawImage, RawImageData, RawlerError, decoders,
    imgop::{
        self,
        highlights::HighlightMode,
        render::{RenderOptions, RenderedImage},
    },
    rawsource,
};
pub(crate) use rayon::prelude::*;
pub(crate) use serde::{Deserialize, Serialize};
#[cfg(all(feature = "rawler", not(target_arch = "wasm32")))]
pub(crate) use std::{
    any::Any,
    panic::{AssertUnwindSafe, catch_unwind},
    sync::atomic::{AtomicBool, Ordering},
};
pub(crate) use {
    flate2::{Compression, read::ZlibDecoder, write::ZlibEncoder},
    std::{
        collections::BTreeMap,
        io::{self, Cursor, Read, Write},
        str,
    },
};
