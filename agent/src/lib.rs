//! darkroom-agent
//!
//! Full-coverage AI Agent tool engine, JSON Schema catalog and MCP JSON-RPC 2.0 server for Darkroom.

mod catalog;
mod dispatch;
mod engine;
mod protocol;
mod sandbox;
mod validation;

pub use {catalog::*, engine::*, protocol::*, sandbox::*};

use darkroom_astro::{
    Astro, Combine, CometOptions, DeconvolveOptions, DerotationOptions, DrizzleOptions,
    FrameDecision, MasterKind, Offset, Registration, StackOptions, StackResult, StarFieldReport,
};
use darkroom_core::{BlendMode, ColorMath, ColorSample, ResampleFilter, Resampler};
use darkroom_develop::{
    Adjustments, ColorGrade, CubeLut, DenoiseProfile, Develop, ImageScopes, LensCorrection,
    UnsharpMask,
};
use darkroom_document::{
    Blend, CanvasAnchor, ColorScope, CoverageStats, Document, Edit, GradientFillShape,
    GradientShape, Layer, LayerAdjustment, LayerStyle, LightMeter, LightStats, LiquifyMode,
    PaintTool, RetouchBrush, SelectionOp,
};
use darkroom_formats::{
    ExportOptions, Formats, MediaMetadata, PsdBlend, PsdLayer, RawDevelopOptions,
};
use darkroom_video::{
    AspectPreset, AudioClip, AudioTrack, ClipKind, ClipTransform, ClipTransition, CropRect,
    MaskKeyframe, MediaProbe, TimelineProject, TrackPatch, TrackPoint, VideoClip,
    VideoExportOptions, VideoIo, VideoMask, VideoPsGrade, VideoSession, VideoTrack, VideoTracker,
};
use image::{
    ColorType, ImageEncoder, Rgba, Rgba32FImage,
    codecs::{
        jpeg::JpegEncoder,
        png::{CompressionType, FilterType, PngEncoder},
    },
};
use lombok_macros::Data;
use rayon::prelude::{
    IndexedParallelIterator, IntoParallelIterator, ParallelIterator, ParallelSliceMut,
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Map, Value, from_str, from_value, to_string, to_value};
use std::{
    collections::{BTreeMap, BTreeSet},
    f32::consts::{FRAC_PI_2, PI},
    ffi::OsStr,
    path::{Component, Path, PathBuf},
    sync::{Arc, OnceLock},
};
#[cfg(not(target_arch = "wasm32"))]
use std::{
    env, fs,
    io::{BufRead, Error, Stdin, Stdout, Write, stdin, stdout},
    time::Instant,
};
