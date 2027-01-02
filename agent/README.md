<div align="center">

<img src="../assets/icon.png" alt="Darkroom icon" height="120">

# darkroom-agent

**Self-describing 288-tool parallel MCP 2025-03-26 engine, ConcurrentAgentHub, SharedMcpServer, 30 Pro Recipes, Macros, async jobs and live bidirectional `AgentUiBridge`.**

![Crates.io](https://img.shields.io/badge/crates.io-unpublished-525866?style=flat-square)
![Docs.rs](https://img.shields.io/badge/docs.rs-local_only-525866?style=flat-square)
![CI](https://img.shields.io/badge/CI-local_checks-525866?style=flat-square)
![Edition](https://img.shields.io/badge/edition-2024-14877b?style=flat-square)
![License](https://img.shields.io/badge/license-not_specified-525866?style=flat-square)

[Workspace Overview](../README.md) · [API Docs](../target/doc/darkroom_agent/index.html)

</div>

---

## Overview

`darkroom-agent` exposes Darkroom's photo, layer, retouch, transform, RAW/develop, denoising, astrophotography, multi-track video/audio/subtitle, broadcast scopes, and format/metadata engines through **288 JSON Schema-typed MCP 2025-03-26 tools** (`ToolCatalog` with Draft-07 nested schemas, `ToolAnnotations`, `completion/complete`, and OpenAPI 3.1.0 export), **30 deterministic Pro Recipes** (`agent.plan_recipe`), record/replay **Macros**, named branching **Checkpoints**, atomic transactional `pipeline.run` with `dry_run` pre-flight validation and automatic rollback, parallel multi-project AI execution via per-session `RwLock` **`ConcurrentAgentHub`** and multi-client **`SharedMcpServer`** (supporting parallel JSON-RPC 2.0 Batch execution with RAW/WAR dependency consistency), multi-project orchestration tools (`parallel.execute`, `parallel.map_sessions`, `workspace.{open_many, list_projects, memory_stats, transfer_layer, transfer_grade}`), background async job management (`jobs.{submit, status, await, cancel, list}` with `JobStatus`), sandboxed workspace path enforcement (`AgentSandboxConfig`), and a UI-agnostic bidirectional **`AgentUiBridge`** trait connecting live desktop and WebAssembly (`window.darkroomAgent`) Studio views directly to MCP tool calls (`ui.get_state`, `ui.set_view`, `ui.focus_panel`, `ui.select_tool`, `ui.show_comparison`).

## Installation

From another project, point Cargo at this local checkout:

```sh
cargo add darkroom-agent --path /path/to/euv-darkroom/agent
```

## Usage

```rust
use darkroom_agent::{ConcurrentAgentHub, SharedMcpServer, ToolCatalog};
use std::sync::Arc;

let tools = ToolCatalog::all();
assert_eq!(tools.len(), 288);

let hub = Arc::new(ConcurrentAgentHub::new());
let reply = SharedMcpServer::handle_line(
    &hub,
    r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#,
);
assert!(reply.is_some());
```

## Verification

From the workspace root:

```sh
cargo fmt -p darkroom-agent -- --check
cargo clippy -p darkroom-agent --all-targets --all-features -- -D warnings
cargo test -p darkroom-agent --all-features
RUSTDOCFLAGS="-D warnings" cargo doc -p darkroom-agent --no-deps
```

## License

See the [workspace license status](../README.md#license).

## Contact

See [workspace contact information](../README.md#contact).
