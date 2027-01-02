//! darkroom-formats
//!
//! Linear-light image and astronomy file I/O for Darkroom.

mod astro;
mod color;
mod common;
mod hdri;
mod isobmff;
mod metadata;
mod preview;
mod psd;
mod tiff;

pub use {
    astro::{DngEncodeOptions, SerWindow},
    color::IccProfileInfo,
    common::{
        AnimationFrame, DemosaicAlgorithm, ExportBitDepth, ExportOptions, ExrCompression, Formats,
        PngSpeed, RawDevelopOptions, RawHighlightMode, RawWhiteBalance,
    },
    isobmff::IsobmffInfo,
    metadata::{MediaMetadata, XmpSidecar},
    psd::{PsdBlend, PsdLayer, PsdSectionDivider},
    tiff::{BigTiffIfdInfo, BigTiffInfo, TiffCompression},
};

pub use darkroom_core::WorkingColorSpace;

pub(crate) use astro::*;
pub(crate) use color::*;
pub(crate) use common::*;
pub(crate) use darkroom_core::{BlendMode, ColorMath};
pub(crate) use hdri::*;
#[cfg(all(feature = "rawler", not(target_arch = "wasm32")))]
pub(crate) use image::ImageBuffer;
pub(crate) use image::{
    AnimationDecoder, ColorType, Delay, DynamicImage, ExtendedColorType, Frame, Frames,
    GenericImageView, ImageDecoder, ImageEncoder, ImageError, ImageFormat, ImageReader, Rgba,
    Rgba32FImage, RgbaImage,
    codecs::{
        gif::{GifDecoder, GifEncoder, Repeat},
        jpeg::JpegEncoder,
        png::{ApngDecoder, CompressionType, FilterType, PngDecoder, PngEncoder},
        webp::WebPEncoder,
    },
    imageops,
    metadata::Orientation,
};
pub(crate) use isobmff::*;
pub(crate) use lombok_macros::{Data, Getter, Setter};
pub(crate) use metadata::*;
pub(crate) use psd::*;
#[cfg(all(feature = "rawler", not(target_arch = "wasm32")))]
pub(crate) use rawler::{
    RawImage, RawImageData, RawlerError,
    camera_profile::CalibrationSlot,
    cfa::CFALayout,
    decoders,
    dng::opcodes::OpcodeStage,
    imgop::{
        self, Dim2, Point, Rect,
        color::{OutputSpace, camera_to_output, d65_white_balance},
        highlights::HighlightMode,
        render::{BayerDemosaic, DemosaicQuality, RenderOptions, RenderedImage, XTransDemosaic},
    },
    rawimage::{CFAConfig, RawPhotometricInterpretation},
    rawsource,
};
pub(crate) use rayon::prelude::*;
pub(crate) use serde::{Deserialize, Serialize};
#[cfg(all(feature = "rawler", not(target_arch = "wasm32")))]
pub(crate) use std::{
    any::Any,
    panic::{AssertUnwindSafe, catch_unwind},
};
pub(crate) use tiff::*;
pub(crate) use {
    flate2::{Compress, Compression, FlushCompress, Status, read::ZlibDecoder, write::ZlibEncoder},
    std::{
        borrow::Cow,
        collections::{BTreeMap, BTreeSet},
        io::{self, Cursor, Read, Write},
        slice::from_ref,
        str,
        sync::{
            OnceLock,
            atomic::{AtomicBool, Ordering},
        },
    },
};
