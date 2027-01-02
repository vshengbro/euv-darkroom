use super::*;

/// Handles one incoming MCP JSON-RPC 2.0 request or notification line.
///
/// # Arguments
/// - `&mut AgentEngine` - Active stateful agent engine.
/// - `&str` - Raw JSON-RPC line.
///
/// # Returns
/// `Option<String>` - Serialized JSON-RPC response, or `None` for notifications.
pub(crate) fn handle_mcp_line(engine: &mut AgentEngine, line: &str) -> Option<String> {
    let parsed: Value = match from_str(line) {
        Ok(v) => v,
        Err(_) => {
            return Some(rpc_error(Value::Null, ERR_RPC_PARSE_CODE, ERR_JSON_PARSE));
        }
    };
    let id: Option<Value> = parsed.get("id").cloned();
    let method: &str = parsed.get(KEY_METHOD).and_then(Value::as_str).unwrap_or("");
    let params: Value = parsed.get(KEY_PARAMS).cloned().unwrap_or(Value::Null);
    if id.is_none() || method == METHOD_INITIALIZED {
        return None;
    }
    let req_id: Value = id.unwrap_or(Value::Null);
    let reply: String = match method {
        METHOD_INITIALIZE => {
            let result: Value = build_initialize_result();
            rpc_ok(req_id, result)
        }
        METHOD_PING => rpc_ok(req_id, Value::Object(Map::new())),
        METHOD_TOOLS_LIST => {
            let tools: Vec<Value> = ToolCatalog::all()
                .into_iter()
                .map(|def: ToolDefinition| {
                    let mut obj: Map<String, Value> = Map::new();
                    obj.insert(KEY_NAME.to_string(), Value::String(def.get_name().clone()));
                    obj.insert(
                        KEY_DESCRIPTION.to_string(),
                        Value::String(def.get_description().clone()),
                    );
                    obj.insert(KEY_INPUT_SCHEMA.to_string(), def.get_input_schema().clone());
                    Value::Object(obj)
                })
                .collect();
            let mut res: Map<String, Value> = Map::new();
            res.insert(KEY_TOOLS.to_string(), Value::Array(tools));
            rpc_ok(req_id, Value::Object(res))
        }
        METHOD_TOOLS_CALL => {
            let name: String = match params.get(KEY_NAME).and_then(Value::as_str) {
                Some(n) => n.to_string(),
                None => {
                    return Some(rpc_error(
                        req_id,
                        ERR_RPC_PARAMS_CODE,
                        ERR_MISSING_TOOL_NAME,
                    ));
                }
            };
            let args: Value = params
                .get(KEY_ARGUMENTS)
                .cloned()
                .unwrap_or_else(|| Value::Object(Map::new()));
            let session_id: Option<String> = args
                .get(KEY_SESSION_ID)
                .and_then(Value::as_str)
                .map(str::to_string);
            let resp: AgentResponse = engine.call(AgentRequest::new(name, session_id, args));
            let text: String = to_string(&resp).unwrap_or_default();
            let mut item: Map<String, Value> = Map::new();
            item.insert(KEY_TYPE.to_string(), Value::String(KEY_TEXT.to_string()));
            item.insert(KEY_TEXT.to_string(), Value::String(text));
            let mut res: Map<String, Value> = Map::new();
            res.insert(
                KEY_CONTENT.to_string(),
                Value::Array(vec![Value::Object(item)]),
            );
            res.insert(KEY_IS_ERROR.to_string(), Value::Bool(!resp.get_ok()));
            rpc_ok(req_id, Value::Object(res))
        }
        METHOD_RESOURCES_LIST => {
            let resources: Vec<Value> = engine
                .session_ids()
                .into_iter()
                .map(|sid: String| {
                    let uri: String = format!("{RESOURCE_URI_PREFIX}{sid}");
                    let mut obj: Map<String, Value> = Map::new();
                    obj.insert("uri".to_string(), Value::String(uri));
                    obj.insert(KEY_NAME.to_string(), Value::String(sid));
                    obj.insert(
                        KEY_MIME_TYPE.to_string(),
                        Value::String(MIME_APPLICATION_JSON.to_string()),
                    );
                    Value::Object(obj)
                })
                .collect();
            let mut res: Map<String, Value> = Map::new();
            res.insert(KEY_RESOURCES.to_string(), Value::Array(resources));
            rpc_ok(req_id, Value::Object(res))
        }
        METHOD_RESOURCES_READ => {
            let uri: &str = params.get("uri").and_then(Value::as_str).unwrap_or("");
            let Some(sid) = uri.strip_prefix(RESOURCE_URI_PREFIX) else {
                return Some(rpc_error(req_id, ERR_RPC_PARAMS_CODE, ERR_UNKNOWN_RESOURCE));
            };
            let resp: AgentResponse = engine.call(AgentRequest::new(
                TOOL_INSPECT_SUMMARY.to_string(),
                Some(sid.to_string()),
                Value::Object(Map::new()),
            ));
            if !resp.get_ok() {
                return Some(rpc_error(
                    req_id,
                    ERR_RPC_PARAMS_CODE,
                    resp.error().unwrap_or(ERR_UNKNOWN_RESOURCE),
                ));
            }
            let text: String = to_string(resp.get_result()).unwrap_or_default();
            let mut item: Map<String, Value> = Map::new();
            item.insert("uri".to_string(), Value::String(uri.to_string()));
            item.insert(
                KEY_MIME_TYPE.to_string(),
                Value::String(MIME_APPLICATION_JSON.to_string()),
            );
            item.insert(KEY_TEXT.to_string(), Value::String(text));
            let mut res: Map<String, Value> = Map::new();
            res.insert(
                KEY_CONTENTS.to_string(),
                Value::Array(vec![Value::Object(item)]),
            );
            rpc_ok(req_id, Value::Object(res))
        }
        _ => rpc_error(req_id, ERR_RPC_METHOD_CODE, ERR_METHOD_UNKNOWN),
    };
    Some(reply)
}

/// Builds the MCP `initialize` result JSON object.
///
/// # Returns
/// `Value` - MCP protocol version, capabilities and serverInfo object.
fn build_initialize_result() -> Value {
    let mut caps: Map<String, Value> = Map::new();
    caps.insert(KEY_TOOLS.to_string(), Value::Object(Map::new()));
    caps.insert(KEY_RESOURCES.to_string(), Value::Object(Map::new()));
    let mut info: Map<String, Value> = Map::new();
    info.insert(
        KEY_NAME.to_string(),
        Value::String(MCP_SERVER_NAME.to_string()),
    );
    info.insert(
        KEY_VERSION.to_string(),
        Value::String(MCP_SERVER_VERSION.to_string()),
    );
    let mut out: Map<String, Value> = Map::new();
    out.insert(
        KEY_PROTOCOL_VERSION.to_string(),
        Value::String(MCP_PROTOCOL_VERSION.to_string()),
    );
    out.insert(KEY_CAPABILITIES.to_string(), Value::Object(caps));
    out.insert(KEY_SERVER_INFO.to_string(), Value::Object(info));
    Value::Object(out)
}

/// Formats a successful JSON-RPC 2.0 response string.
///
/// # Arguments
/// - `Value` - Request ID.
/// - `Value` - Result object.
///
/// # Returns
/// `String` - Compact JSON string.
fn rpc_ok(id: Value, result: Value) -> String {
    let mut obj: Map<String, Value> = Map::new();
    obj.insert(
        KEY_JSONRPC.to_string(),
        Value::String(JSONRPC_VERSION.to_string()),
    );
    obj.insert("id".to_string(), id);
    obj.insert(KEY_RESULT.to_string(), result);
    to_string(&Value::Object(obj)).unwrap_or_default()
}

/// Formats a JSON-RPC 2.0 error response string.
///
/// # Arguments
/// - `Value` - Request ID.
/// - `i32` - JSON-RPC error code.
/// - `&str` - Error message.
///
/// # Returns
/// `String` - Compact JSON string.
fn rpc_error(id: Value, code: i32, message: &str) -> String {
    let mut err: Map<String, Value> = Map::new();
    err.insert(KEY_CODE.to_string(), Value::from(code));
    err.insert(KEY_MESSAGE.to_string(), Value::String(message.to_string()));
    let mut obj: Map<String, Value> = Map::new();
    obj.insert(
        KEY_JSONRPC.to_string(),
        Value::String(JSONRPC_VERSION.to_string()),
    );
    obj.insert("id".to_string(), id);
    obj.insert(KEY_ERROR.to_string(), Value::Object(err));
    to_string(&Value::Object(obj)).unwrap_or_default()
}
