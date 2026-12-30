pub(crate) const CMD_MCP: &str = "mcp";
pub(crate) const CMD_AGENT: &str = "agent";
pub(crate) const FLAG_SCHEMA: &str = "--schema";
pub(crate) const FLAG_CALL: &str = "--call";
pub(crate) const FLAG_BATCH: &str = "--batch";
pub(crate) const FLAG_STDIO: &str = "--stdio";
pub(crate) const ERR_AGENT_USAGE: &str = "Usage: euv-darkroom mcp | euv-darkroom agent [--schema | --call JSON | --batch FILE | --stdio]";
pub(crate) const ERR_BATCH_JSON: &str =
    "Batch file must contain an AgentRequest object or JSON array of AgentRequest objects.";
pub(crate) const NEWLINE_BYTES: &[u8] = b"\n";
