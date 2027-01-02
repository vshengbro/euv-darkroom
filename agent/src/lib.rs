//! darkroom-agent
//!
//! Full-coverage AI Agent tool engine, JSON Schema catalog and MCP JSON-RPC 2.0 server for Darkroom.

mod catalog;
mod dispatch;
mod engine;
mod hub;
mod protocol;
mod sandbox;
mod ui_bridge;
mod validation;

pub use {catalog::*, engine::*, hub::*, protocol::*, sandbox::*, ui_bridge::*};

use darkroom_astro::{
    AdaptiveApOptions, AlignmentPoint, AnnotatedObject, Astro, AutoStfOptions, BayerDrizzleOptions,
    Combine, CometEphemerisOptions, CometOptions, CosmeticOptions, DbeOptions, DeconvolveOptions,
    DeconvolveRegularizedOptions, DerotationOptions, DrizzleOptions, FrameDecision, GhsOptions,
    HdrMtOptions, LocalNormOptions, LuckyTelemetry, MasterKind, MoffatPsf, MosaicOptions,
    NarrowbandOptions, OblateDerotationOptions, Offset, PccOptions, Registration, ScnrChannel,
    ScnrMethod, SkyCatalogEntry, StackOptions, StackResult, StarFieldReport, StarRecomposeMode,
    StarReduceOptions, StarRepairOptions, StarTiltReport, StarlessOptions, WcsMosaicOptions,
    WcsSolution, WienerDeconvolveOptions,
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
    Edit, GradientFillOptions, GradientFillShape, GradientShape, GridConfig, GroupMaskOp,
    GroupProps, Guide, Layer, LayerAdjustment, LayerComp, LayerGroup, LayerStyle, LightMeter,
    LightStats, LiquifyMode, LiquifyStroke, MixerBrushConfig, PaintTool, RetouchBrush, SelectionOp,
    ShapeLayer, Slice, SmartFilter, SmartObject, StampStrokeConfig, TextLayerData, VectorMask,
    VectorPath,
};
use darkroom_formats::{
    AnimationFrame, BigTiffInfo, DngEncodeOptions, ExportBitDepth, ExportOptions, ExrCompression,
    Formats, IccProfileInfo, IsobmffInfo, MediaMetadata, PsdBlend, PsdLayer, RawDevelopOptions,
    TiffCompression, XmpSidecar,
};
use darkroom_video::{
    AnimParam, AspectPreset, AudioClip, AudioEffects, AudioFilter, AudioIo, AudioLimiter,
    AudioTrack, ClipKind, ClipTransform, ClipTransition, CropRect, DeliveryPreset, KeyframeInterp,
    LoudnessReport, MaskKeyframe, MediaProbe, Motion4Dof, MultiCamAngle, ProjectHealthReport,
    RetimingMode, ScalarKeyframe, SceneCut, SpeedKeyframe, SpeedRamp, SplitLayout,
    StreamingDecoder, SubtitleFormat, SubtitleIo, TimelineMarker, TimelineProject, TitlePreset,
    TrackPatch, TrackPoint, VideoClip, VideoEffect, VideoExportOptions, VideoIo, VideoMask,
    VideoPsGrade, VideoSession, VideoTrack, VideoTracker, WaveformPeaks,
};
use image::{
    ColorType, ImageEncoder, Rgba, Rgba32FImage,
    codecs::{
        jpeg::JpegEncoder,
        png::{CompressionType, FilterType, PngEncoder},
    },
};
use lombok_macros::{Data, Getter};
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
    mem::{replace, take},
    path::{Component, Path, PathBuf},
    str::from_utf8,
    sync::{
        Arc, Condvar, Mutex, MutexGuard, OnceLock, RwLock, RwLockReadGuard, RwLockWriteGuard,
        atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering},
    },
};
#[cfg(not(target_arch = "wasm32"))]
use std::{
    env, fs,
    io::{BufRead, Error, Stdin, Stdout, Write, stdin, stdout},
    sync::WaitTimeoutResult,
    thread,
    time::{Duration, Instant},
};
