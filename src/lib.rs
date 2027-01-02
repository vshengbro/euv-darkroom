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
use {
    serde_json::{Value, from_str, to_string_pretty},
    source::*,
};

#[cfg(any(target_os = "macos", target_os = "linux"))]
#[cfg(not(target_env = "ohos"))]
use std::os::unix::fs::PermissionsExt;
use {
    board::*,
    canvas::*,
    controls::*,
    darkroom_agent::{AgentEngine, McpServer, SessionEntry, ToolCatalog},
    darkroom_astro::{
        Astro, Combine, CometOptions, DeconvolveOptions, DrizzleOptions, FrameDecision, MasterKind,
        Offset, Registration, SkyNormalization, StackOptions, StackResult, StarFieldReport,
    },
    darkroom_core::{BlendMode, ColorSample, ResampleFilter},
    darkroom_develop::{
        Adjustments, ColorGrade, ColorWheel, ColorWheels, DenoiseMethod, DenoiseProfile, Develop,
        FilmGrain, ImageScopes, LensCorrection, LinearRange, RangeSide, ToneMapOperator,
        UnsharpMask,
    },
    darkroom_document::{
        Blend, CanvasAnchor, ColorScope, CoverageChannel, CoverageStats, Document, Edit,
        GradientFillShape, GradientShape, Layer, LayerAdjustment, LayerStyle, LightMeter,
        LightStats, LiquifyMode, PaintTool, RetouchBrush, SelectionOp, SelectionSource,
    },
    darkroom_formats::{Formats, PsdBlend, PsdLayer, SerWindow},
    darkroom_video::{
        AspectPreset, AudioTrack, ClipKind, ClipTransform, ClipTransition, MaskKeyframe, MaskShape,
        TimelineProject, TrackPatch, TrackPoint, TransitionKind, VideoClip, VideoCodec,
        VideoExportOptions, VideoIo, VideoMask, VideoPsGrade, VideoSession, VideoTrack,
        VideoTracker,
    },
    euv::*,
    euv_ui::*,
    files::*,
    i18n::StudioLocale,
    image::{
        Delay, Frame, ImageError, Rgba, Rgba32FImage, RgbaImage,
        codecs::gif::{GifEncoder, Repeat},
    },
    lombok_macros::{Data, Getter},
    rayon::prelude::{
        IndexedParallelIterator, IntoParallelRefIterator, IntoParallelRefMutIterator,
        ParallelIterator, ParallelSliceMut,
    },
    scopes_ui::ScopeTextures,
    shell::*,
    std::{
        array::from_fn,
        cell::Cell,
        f32::consts::TAU,
        fmt::{self, Write},
        iter::Zip,
        mem::take,
        num::ParseIntError,
        path::{Path, PathBuf},
        rc::Rc,
        sync::{
            Arc,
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
