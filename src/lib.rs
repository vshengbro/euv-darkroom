//! euv-darkroom
//!
//! A native, linear-light photography studio for planetary and landscape work.
#[cfg(not(target_arch = "wasm32"))]
mod agent_cli;
mod agent_ui;
#[cfg(not(target_arch = "wasm32"))]
mod batch;
mod board;
#[cfg(target_arch = "wasm32")]
mod browser;
mod canvas;
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
mod clip;
mod controls;
mod curves;
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
mod cut;
mod files;
mod filmstrip;
mod i18n;
mod information;
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
mod movie;
mod pro_panels;
mod scopes_ui;
mod shell;
#[cfg(not(target_arch = "wasm32"))]
mod source;
mod studio_modals;
mod video_studio;
mod widgets;

#[cfg(target_arch = "wasm32")]
pub use browser::WebStudio;
pub use shell::{Darkroom, Studio};

#[cfg(not(target_arch = "wasm32"))]
use source::*;

#[cfg(any(target_os = "macos", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
use std::os::unix::fs::PermissionsExt;
use {
    board::*,
    canvas::*,
    controls::*,
    darkroom_agent::{
        AgentEngine, AgentRequest, AgentResponse, AgentUiBridge, ConcurrentAgentHub,
        InMemoryUiBridge, SessionEntry, SessionPayload, SharedMcpServer, ToolCatalog,
        ToolDefinition, UiBridgeEvent, UiViewState,
    },
    darkroom_astro::{
        Astro, AutoStfOptions, Combine, CometOptions, DbeOptions, DeconvolveOptions,
        DeconvolveRegularizedOptions, DrizzleOptions, FrameDecision, GhsOptions, MasterKind,
        NarrowbandOptions, NarrowbandPalette, Offset, PccOptions, Registration, RlRegularization,
        ScnrChannel, ScnrMethod, SkyNormalization, StackOptions, StackResult, StarFieldReport,
        StarRecomposeMode, StarReduceOptions, StarRepairOptions, StarTiltReport, StarlessOptions,
        TiltZoneMetric,
    },
    darkroom_core::{BlendMode, ColorSample, ResampleFilter},
    darkroom_develop::{
        Adjustments, CameraCalibration, ColorGrade, ColorWheel, ColorWheels, DenoiseMethod,
        DenoiseProfile, Develop, FilmGrain, FilmStock, ImageScopes, LensCorrection, LinearRange,
        LocalAdjustment, LocalMask, ParametricCurve, RangeSide, ToneMapOperator, UnsharpMask,
    },
    darkroom_document::{
        BevelEmbossStyle, Blend, BlendIfChannel, BlendIfConfig, CanvasAnchor, ColorOverlayStyle,
        ColorScope, CoverageChannel, CoverageStats, Document, DropShadowStyle, Edit, GlowStyle,
        GradientFillShape, GradientShape, Layer, LayerAdjustment, LayerComp, LayerGroup,
        LayerStyle, LightMeter, LightStats, LiquifyMode, LiquifyStroke, PaintTool, PathBoolOp,
        RetouchBrush, SelectionOp, SelectionSource, ShapeLayer, SmartFilter, SmartFilterKind,
        StrokePosition, StrokeStyle, TextLayerData, VectorPath,
    },
    darkroom_formats::{Formats, PsdBlend, PsdLayer, SerWindow},
    darkroom_video::{
        AnimParam, AspectPreset, AudioEffects, AudioIo, AudioTrack, ClipKind, ClipTransform,
        ClipTransition, CompressorSettings, EncodePreset, EqBand, ExportBitDepth, HwAccel,
        KeyframeInterp, KeyframeTrack, LimiterSettings, LoudnessReport, MaskKeyframe, MaskShape,
        NoiseGateSettings, ScalarKeyframe, SidechainDucking, StreamingDecoderPool, SubtitleCue,
        SubtitleFormat, SubtitleTrack, TimelineMarker, TimelineProject, TitlePreset, TrackPatch,
        TrackPoint, TransitionKind, VideoClip, VideoCodec, VideoEffect, VideoExportOptions,
        VideoIo, VideoMask, VideoPsGrade, VideoSession, VideoTrack, VideoTracker,
        VideoWorkspaceCache, WorkspaceCacheStats,
    },
    euv::*,
    euv_ui::*,
    files::*,
    i18n::StudioLocale,
    image::{
        Delay, Frame, ImageError, Rgba, Rgba32FImage, RgbaImage,
        codecs::gif::{GifEncoder, Repeat},
    },
    lombok_macros::{Data, Getter, New},
    rayon::prelude::{
        IndexedParallelIterator, IntoParallelRefIterator, IntoParallelRefMutIterator,
        ParallelIterator, ParallelSliceMut,
    },
    scopes_ui::ScopeTextures,
    serde_json::{Map, Value, from_str},
    shell::*,
    std::{
        array::from_fn,
        cell::Cell,
        collections::{BTreeMap, BTreeSet},
        f32::consts::TAU,
        fmt::{self, Write},
        iter::Zip,
        mem::take,
        num::ParseIntError,
        path::{Path, PathBuf},
        rc::Rc,
        sync::{
            Arc, Mutex, MutexGuard, Weak,
            atomic::{AtomicBool, Ordering},
            mpsc::{self, Receiver, SyncSender, TryRecvError},
        },
        vec::IntoIter,
    },
    widgets::*,
};
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
use {
    darkroom_video::{AudioClip, MediaProbe},
    tempfile::{Builder, TempDir, tempdir},
};
#[cfg(target_arch = "wasm32")]
use {
    js_sys::{Array, Float32Array, Function, Promise, Uint8Array},
    std::string::FromUtf8Error,
    wasm_bindgen::{JsCast, prelude::*},
    wasm_bindgen_futures::{JsFuture, spawn_local},
    web_sys::{
        self, Blob, Element, EventTarget, File, FileList, HtmlAnchorElement, HtmlInputElement, Url,
        Window, window,
    },
};
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
use {
    rfd::FileDialog,
    std::{env::var_os, ffi::OsStr, num::ParseFloatError, path::absolute, process, str::Lines},
};
#[cfg(target_arch = "wasm32")]
type WebDocument = web_sys::Document;
#[cfg(target_arch = "wasm32")]
type WebEvent = web_sys::Event;
#[cfg(not(target_arch = "wasm32"))]
use {
    rayon::current_num_threads,
    serde_json::to_string_pretty,
    std::{
        cell::RefCell,
        fs::{self, File},
        hint::black_box,
        io::{self, Read, Seek, SeekFrom},
        slice::from_ref,
        str::Split,
        time::Instant,
    },
    tempfile::{NamedTempFile, PersistError},
};
