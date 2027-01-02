use super::*;

/// Runs the blocking MCP JSON-RPC 2.0 server over standard input and output backed by [`ConcurrentAgentHub`].
///
/// # Returns
/// `Result<(), String>` - Clean EOF completion or I/O error.
pub(crate) fn run_mcp() -> Result<(), String> {
    let hub: Arc<ConcurrentAgentHub> = Arc::new(ConcurrentAgentHub::new());
    SharedMcpServer::serve_stdio(&hub)
}

/// Dispatches `euv-darkroom agent` CLI subcommands (`--schema`, `--call`, `--batch`, `--stdio`).
///
/// # Arguments
/// - `&[String]` - Arguments following the `agent` subcommand.
///
/// # Returns
/// `Result<(), String>` - Completion status or usage/I/O error.
pub(crate) fn run_agent(args: &[String]) -> Result<(), String> {
    match args {
        [flag] if flag == FLAG_SCHEMA => {
            println!("{}", ToolCatalog::schema_json());
            Ok(())
        }
        [flag, payload] if flag == FLAG_CALL => {
            let hub: ConcurrentAgentHub = ConcurrentAgentHub::new();
            let reply: String = hub.dispatch_json(payload);
            println!("{reply}");
            Ok(())
        }
        [flag, path] if flag == FLAG_BATCH => run_agent_batch(path),
        [flag] if flag == FLAG_STDIO => run_agent_stdio(),
        _ => Err(ERR_AGENT_USAGE.to_owned()),
    }
}

/// Executes a JSON file containing one `AgentRequest` or an array of sequential requests on [`ConcurrentAgentHub`].
///
/// # Arguments
/// - `&str` - Path to JSON batch file.
///
/// # Returns
/// `Result<(), String>` - Execution status or parse/I/O error.
fn run_agent_batch(path: &str) -> Result<(), String> {
    let text: String = fs::read_to_string(path).map_err(|e: io::Error| e.to_string())?;
    let parsed: Value = from_str(&text).map_err(|_| ERR_BATCH_JSON.to_owned())?;
    let hub: ConcurrentAgentHub = ConcurrentAgentHub::new();
    if let Some(items) = parsed.as_array() {
        let mut results: Vec<Value> = Vec::with_capacity(items.len());
        for item in items {
            let req_text: String = item.to_string();
            let reply_text: String = hub.dispatch_json(&req_text);
            let reply_val: Value = from_str(&reply_text).unwrap_or(Value::Null);
            results.push(reply_val);
        }
        let encoded: String = to_string_pretty(&results).map_err(|_| ERR_BATCH_JSON.to_owned())?;
        println!("{encoded}");
        return Ok(());
    }
    let reply: String = hub.dispatch_json(&text);
    println!("{reply}");
    Ok(())
}

/// Runs newline-delimited `AgentRequest` JSON execution over stdin/stdout backed by [`ConcurrentAgentHub`].
///
/// # Returns
/// `Result<(), String>` - Clean EOF exit or I/O error.
fn run_agent_stdio() -> Result<(), String> {
    let hub: ConcurrentAgentHub = ConcurrentAgentHub::new();
    let input: io::Stdin = io::stdin();
    let mut output: io::Stdout = io::stdout();
    for line_res in io::BufRead::lines(input.lock()) {
        let line: String = line_res.map_err(|e: io::Error| e.to_string())?;
        if line.trim().is_empty() {
            continue;
        }
        let reply: String = hub.dispatch_json(&line);
        io::Write::write_all(&mut output, reply.as_bytes())
            .map_err(|e: io::Error| e.to_string())?;
        io::Write::write_all(&mut output, NEWLINE_BYTES).map_err(|e: io::Error| e.to_string())?;
        io::Write::flush(&mut output).map_err(|e: io::Error| e.to_string())?;
    }
    Ok(())
}
