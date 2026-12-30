mod agent;

use darkroom_agent::{
    AgentEngine, AgentRequest, AgentResponse, McpServer, ToolCatalog, ToolDefinition,
};
use serde_json::{Value, from_str, json};
use std::collections::BTreeSet;
use tempfile::tempdir;
