use super::*;

/// Inherent implementation of [`AgentRequest`].
impl AgentRequest {
    /// Constructs a new agent request.
    ///
    /// # Arguments
    /// - `String` - Tool identifier.
    /// - `Option<String>` - Optional session ID.
    /// - `Value` - JSON argument object.
    ///
    /// # Returns
    /// `Self` - Constructed request.
    pub fn new(tool: String, session_id: Option<String>, args: Value) -> Self {
        Self {
            tool,
            session_id,
            args,
        }
    }

    /// Borrows the optional target session ID.
    ///
    /// # Returns
    /// `Option<&str>` - Target session ID when explicitly supplied.
    pub fn session_id(&self) -> Option<&str> {
        let Self { session_id, .. } = self;
        session_id.as_deref()
    }
}

/// Inherent implementation of [`AgentResponse`].
impl AgentResponse {
    /// Constructs a successful response envelope.
    ///
    /// # Arguments
    /// - `String` - Tool identifier.
    /// - `Option<String>` - Affected session ID.
    /// - `u64` - Post-operation revision.
    /// - `Value` - Structured JSON result.
    ///
    /// # Returns
    /// `Self` - Success response.
    pub fn success(tool: String, session_id: Option<String>, revision: u64, result: Value) -> Self {
        Self {
            ok: true,
            tool,
            session_id,
            revision,
            result,
            error: None,
        }
    }

    /// Constructs a failure response envelope.
    ///
    /// # Arguments
    /// - `String` - Tool identifier.
    /// - `Option<String>` - Target session ID.
    /// - `String` - Error description.
    ///
    /// # Returns
    /// `Self` - Error response.
    pub fn failure(tool: String, session_id: Option<String>, message: String) -> Self {
        Self {
            ok: false,
            tool,
            session_id,
            revision: 0,
            result: Value::Null,
            error: Some(message),
        }
    }

    /// Borrows the optional session ID.
    ///
    /// # Returns
    /// `Option<&str>` - Session identifier if present.
    pub fn session_id(&self) -> Option<&str> {
        let Self { session_id, .. } = self;
        session_id.as_deref()
    }

    /// Borrows the optional error message.
    ///
    /// # Returns
    /// `Option<&str>` - Failure description when `ok` is false.
    pub fn error(&self) -> Option<&str> {
        let Self { error, .. } = self;
        error.as_deref()
    }
}

/// Inherent implementation of [`McpServer`].
impl McpServer {
    /// Processes a single JSON-RPC 2.0 MCP message line against an [`AgentEngine`].
    ///
    /// # Arguments
    /// - `&mut AgentEngine` - Stateful engine hosting photo and video sessions.
    /// - `&str` - Incoming JSON-RPC line.
    ///
    /// # Returns
    /// `Option<String>` - Serialized JSON-RPC response line, or `None` for notifications.
    pub fn handle_line(engine: &mut AgentEngine, line: &str) -> Option<String> {
        let (_, reply): (Vec<String>, Option<String>) =
            handle_mcp_line_with_notifications(engine, line);
        reply
    }

    /// Processes a single JSON-RPC 2.0 MCP message line, returning emitted server notifications and reply.
    ///
    /// # Arguments
    /// - `&mut AgentEngine` - Stateful engine hosting photo and video sessions.
    /// - `&str` - Incoming JSON-RPC line.
    ///
    /// # Returns
    /// `(Vec<String>, Option<String>)` - Emitted progress/server notifications followed by optional reply.
    pub fn handle_line_with_notifications(
        engine: &mut AgentEngine,
        line: &str,
    ) -> (Vec<String>, Option<String>) {
        handle_mcp_line_with_notifications(engine, line)
    }

    /// Runs a blocking newline-delimited JSON-RPC 2.0 MCP server on stdin/stdout.
    ///
    /// # Arguments
    /// - `&mut AgentEngine` - Engine serving tool, prompt and resource requests.
    ///
    /// # Returns
    /// `Result<(), String>` - Clean EOF exit or I/O error.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn serve_stdio(engine: &mut AgentEngine) -> Result<(), String> {
        let input: Stdin = stdin();
        let mut output: Stdout = stdout();
        for line_res in input.lock().lines() {
            let line: String = line_res.map_err(|e: Error| e.to_string())?;
            if line.trim().is_empty() {
                continue;
            }
            let (notifs, reply_opt): (Vec<String>, Option<String>) =
                handle_mcp_line_with_notifications(engine, &line);
            for notif in notifs {
                writeln!(output, "{notif}").map_err(|e: Error| e.to_string())?;
            }
            if let Some(reply) = reply_opt {
                writeln!(output, "{reply}").map_err(|e: Error| e.to_string())?;
            }
            output.flush().map_err(|e: Error| e.to_string())?;
        }
        Ok(())
    }
}
