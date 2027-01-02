mod agent;
mod wave1;
mod wave2;
mod wave3;
mod wave4;
mod wave5;
mod wave6;
mod wave7_parallel_hub;

use darkroom_agent::{
    AgentEngine, AgentRequest, AgentResponse, AgentSandboxConfig, AgentUiBridge,
    ConcurrentAgentHub, InMemoryUiBridge, McpServer, SharedMcpServer, ToolAnnotations, ToolCatalog,
    ToolDefinition, UiBridgeEvent, UiViewState,
};
use darkroom_astro::{CometOptions, DeconvolveOptions, DrizzleOptions, StackOptions};
use darkroom_core::ColorMath;
use darkroom_develop::{
    Adjustments, CameraCalibration, ColorGrade, DenoiseProfile, Develop, LensCorrection,
    ParametricCurve, ToneMapOperator,
};
use darkroom_document::{BlendIfConfig, Document, Edit, Layer, LayerAdjustment, LayerStyle};
use darkroom_formats::{ExportOptions, Formats, RawDevelopOptions};
use darkroom_video::{
    AudioClip, ClipKind, ClipTransform, ClipTransition, CropRect, TimelineProject, TrackPatch,
    VideoClip, VideoEffect, VideoExportOptions, VideoPsGrade, VideoSession,
};
use image::{DynamicImage, GenericImageView, Rgba, Rgba32FImage, load_from_memory};
use serde_json::{Map, Value, from_str, json, to_value};
#[cfg(unix)]
use std::os::unix::fs::symlink;
use std::{
    collections::BTreeSet,
    env,
    f32::consts::PI,
    fs::{self, DirEntry},
    path::{Path, PathBuf},
    sync::{
        Arc, Barrier, BarrierWaitResult,
        atomic::{AtomicUsize, Ordering},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};
use tempfile::{TempDir, tempdir};
