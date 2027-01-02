//! darkroom-agent
//!
//! Full-coverage AI Agent tool engine, JSON Schema catalog and MCP JSON-RPC 2.0 server for Darkroom.

mod catalog;
mod dispatch;
mod engine;
mod protocol;
mod sandbox;
mod ui_bridge;
mod validation;

pub use {catalog::*, engine::*, protocol::*, sandbox::*, ui_bridge::*};

use darkroom_astro::{
    AdaptiveApOptions, AlignmentPoint, Astro, AutoStfOptions, BayerDrizzleOptions, Combine,
    CometEphemerisOptions, CometOptions, CosmeticOptions, DeconvolveOptions,
    DeconvolveRegularizedOptions, DerotationOptions, DrizzleOptions, FrameDecision, GhsOptions,
    LocalNormOptions, LuckyTelemetry, MasterKind, MosaicOptions, NarrowbandOptions,
    OblateDerotationOptions, Offset, PccOptions, Registration, ScnrChannel, ScnrMethod,
    StackOptions, StackResult, StarFieldReport, StarRecomposeMode, StarTiltReport, StarlessOptions,
};
use darkroom_core::{
    BlendMode, ColorMath, ColorSample, ResampleFilter, Resampler, WorkingColorSpace,
};
use darkroom_develop::{
    Adjustments, CameraCalibration, ColorGrade, CubeLut, DenoiseProfile, Develop, FilmStock,
    ImageScopes, LensCorrection, LocalAdjustment, PanoramaOptions, ParametricCurve,
    PostCropVignette, UnsharpMask,
};
use darkroom_document::{
    Artboard, Blend, BlendIfConfig, BrushPreset, CanvasAnchor, ColorScope, CoverageStats, Document,
    Edit, GradientFillShape, GradientShape, GridConfig, GroupMaskOp, GroupProps, Guide, Layer,
    LayerAdjustment, LayerComp, LayerGroup, LayerStyle, LightMeter, LightStats, LiquifyMode,
    MixerBrushConfig, PaintTool, RetouchBrush, SelectionOp, ShapeLayer, Slice, SmartFilter,
    SmartObject, TextLayerData, VectorMask, VectorPath,
};
use darkroom_formats::{
    AnimationFrame, BigTiffInfo, DngEncodeOptions, ExportBitDepth, ExportOptions, Formats,
    IccProfileInfo, IsobmffInfo, MediaMetadata, PsdBlend, PsdLayer, RawDevelopOptions,
    TiffCompression, XmpSidecar,
};
use darkroom_video::{
    AnimParam, AspectPreset, AudioClip, AudioEffects, AudioIo, AudioTrack, ClipKind, ClipTransform,
    ClipTransition, CropRect, KeyframeInterp, LoudnessReport, MaskKeyframe, MediaProbe, Motion4Dof,
    MultiCamAngle, RetimingMode, ScalarKeyframe, SceneCut, SpeedKeyframe, SpeedRamp, SplitLayout,
    StreamingDecoder, SubtitleFormat, SubtitleIo, TimelineMarker, TimelineProject, TrackPatch,
    TrackPoint, VideoClip, VideoEffect, VideoExportOptions, VideoIo, VideoMask, VideoPsGrade,
    VideoSession, VideoTrack, VideoTracker, WaveformPeaks,
};
use image::{
    ColorType, ImageEncoder, Rgba, Rgba32FImage,
    codecs::{
        jpeg::JpegEncoder,
        png::{CompressionType, FilterType, PngEncoder},
    },
};
use lombok_macros::Data;
#[cfg(not(target_arch = "wasm32"))]
use rayon::ThreadPoolBuilder;
use rayon::prelude::{
    IndexedParallelIterator, IntoParallelIterator, ParallelIterator, ParallelSliceMut,
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Map, Value, from_str, from_value, to_string, to_value};
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    f32::consts::{FRAC_PI_2, PI},
    ffi::OsStr,
    fmt::Debug,
    path::{Component, Path, PathBuf},
    str::from_utf8,
    sync::{Arc, Mutex, OnceLock},
};
#[cfg(not(target_arch = "wasm32"))]
use std::{
    env, fs,
    io::{BufRead, Error, Stdin, Stdout, Write, stdin, stdout},
    time::Instant,
};
