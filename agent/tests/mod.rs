mod agent;

use darkroom_agent::{
    AgentEngine, AgentRequest, AgentResponse, McpServer, ToolCatalog, ToolDefinition,
};
use darkroom_video::{ClipKind, TimelineProject, VideoClip, VideoSession};
use image::{Rgba, Rgba32FImage};
use serde_json::{Value, from_str, json};
use std::collections::BTreeSet;
use tempfile::tempdir;
