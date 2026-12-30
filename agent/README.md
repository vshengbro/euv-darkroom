<div align="center">

<img src="../assets/icon.png" alt="Darkroom icon" height="120">

# darkroom-agent

**Self-describing 92-tool programmatic engine, transactional pipeline runner and MCP JSON-RPC 2.0 server for Darkroom.**

![Crates.io](https://img.shields.io/badge/crates.io-unpublished-525866?style=flat-square)
![Docs.rs](https://img.shields.io/badge/docs.rs-local_only-525866?style=flat-square)
![CI](https://img.shields.io/badge/CI-local_checks-525866?style=flat-square)
![Edition](https://img.shields.io/badge/edition-2024-14877b?style=flat-square)
![License](https://img.shields.io/badge/license-not_specified-525866?style=flat-square)

[Workspace Overview](../README.md) · [API Docs](../target/doc/darkroom_agent/index.html)

</div>

---

## Overview

`darkroom-agent` exposes 100% of Darkroom's internal photo, layer, frequency separation, retouch, edge-refined selection, transform, RAW/develop, denoising, astronomy stacking, multi-track video/audio editing, broadcast scopes and metadata capabilities through 92 JSON Schema-described tools, a stateful multi-session engine with atomic transactional `pipeline.run` rollback, and a complete MCP JSON-RPC 2.0 server (`initialize`, `ping`, `tools/list`, `tools/call`, `resources/list`, `resources/read`).

## Installation

```sh
cargo add darkroom-agent --path /path/to/euv-darkroom/agent
```

## Usage

```rust
use darkroom_agent::{AgentEngine, McpServer, ToolCatalog};

assert_eq!(ToolCatalog::all().len(), 92);
let mut engine = AgentEngine::new();
let reply = McpServer::handle_line(
    &mut engine,
    r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#,
);
assert!(reply.is_some());
```

## Verification

```sh
cargo fmt -p darkroom-agent -- --check
cargo clippy -p darkroom-agent --all-targets -- -D warnings
cargo test -p darkroom-agent
```

## License

See the [workspace license status](../README.md#license).

## Contact

See [workspace contact information](../README.md#contact).
