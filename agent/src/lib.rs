//! darkroom-agent
//!
//! Full-coverage AI Agent tool engine, JSON Schema catalog and MCP JSON-RPC 2.0 server for Darkroom.

mod catalog;
mod dispatch;
mod engine;
mod protocol;

pub use {catalog::*, engine::*, protocol::*};

use darkroom_astro::{
    Astro, Combine, CometOptions, DeconvolveOptions, DerotationOptions, DrizzleOptions,
    FrameDecision, MasterKind, Offset, Registration, StackOptions, StackResult, StarFieldReport,
};
use darkroom_core::{BlendMode, ColorSample, ResampleFilter};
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
use image::{Rgba, Rgba32FImage};
use lombok_macros::Data;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, from_str, from_value, to_string, to_value};
use std::{collections::BTreeMap, sync::Arc};
#[cfg(not(target_arch = "wasm32"))]
use std::{
    fs,
    io::{BufRead, Error, Stdin, Stdout, Write, stdin, stdout},
};
