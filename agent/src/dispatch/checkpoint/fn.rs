use super::*;

/// Dispatches named branching checkpoint tools across photo and video sessions.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `&str` - Tool identifier.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Tool arguments.
///
/// # Returns
/// `Option<DispatchOutcome>` - Dispatched result when handled.
pub(crate) fn dispatch_checkpoint(
    engine: &mut AgentEngine,
    tool: &str,
    sid: Option<&str>,
    args: &Value,
) -> Option<DispatchOutcome> {
    match tool {
        TOOL_CHECKPOINT_SAVE => Some(checkpoint_save(engine, sid, args)),
        TOOL_CHECKPOINT_LIST => Some(checkpoint_list(engine, sid)),
        TOOL_CHECKPOINT_RESTORE => Some(checkpoint_restore(engine, sid, args)),
        TOOL_CHECKPOINT_DELETE => Some(checkpoint_delete(engine, sid, args)),
        _ => None,
    }
}

/// Saves a named branching snapshot checkpoint of the active photo or video session.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`name`, optional `description`, `overwrite`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Checkpoint metadata and count.
fn checkpoint_save(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let name: String = req_str(args, K_NAME)?.to_string();
    let description: String = opt_str(args, K_DESCRIPTION).unwrap_or("").to_string();
    let overwrite: bool = opt_bool(args, K_OVERWRITE, true);
    let target_sid: String = engine.resolve_session_id(sid)?;
    let (extra_bytes, exists): (usize, bool) = {
        let entry: &SessionEntry = engine
            .get_sessions()
            .get(&target_sid)
            .ok_or_else(|| ERR_NO_SESSION.to_string())?;
        let new_bytes: usize = sandbox::estimate_payload_bytes(entry.get_payload());
        let old_bytes: usize = entry
            .get_checkpoints()
            .get(&name)
            .map_or(0, |cp: &SessionCheckpoint| {
                sandbox::estimate_payload_bytes(cp.get_payload())
            });
        (
            new_bytes.saturating_sub(old_bytes),
            entry.get_checkpoints().contains_key(&name),
        )
    };
    if exists && !overwrite {
        return Err(format!("{ERR_CHECKPOINT_EXISTS}: {name}"));
    }
    engine.check_memory_budget(extra_bytes)?;
    let entry: &mut SessionEntry = engine
        .get_mut_sessions()
        .get_mut(&target_sid)
        .ok_or_else(|| ERR_NO_SESSION.to_string())?;
    let rev: u64 = entry.get_revision();
    let payload_clone: SessionPayload = entry.get_payload().clone();
    let kind_label: &str = match &payload_clone {
        SessionPayload::Photo(_) => K_PHOTO,
        SessionPayload::Video(_) => K_VIDEO,
    };
    let cp: SessionCheckpoint = SessionCheckpoint {
        name: name.clone(),
        description,
        revision: rev,
        payload: payload_clone,
    };
    entry.get_mut_checkpoints().insert(name.clone(), cp);
    let count: usize = entry.get_checkpoints().len();
    let mut out: Map<String, Value> = Map::new();
    out.insert(K_NAME.to_string(), Value::String(name));
    out.insert(K_REVISION.to_string(), Value::from(rev));
    out.insert(K_KIND.to_string(), Value::String(kind_label.to_string()));
    out.insert(K_CHECKPOINT_COUNT.to_string(), Value::from(count));
    Ok((Some(target_sid), rev, Value::Object(out)))
}

/// Lists all named checkpoints stored on the target photo or video session.
///
/// # Arguments
/// - `&AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Ordered checkpoint metadata array.
fn checkpoint_list(
    engine: &AgentEngine,
    sid: Option<&str>,
) -> Result<(Option<String>, u64, Value), String> {
    let target_sid: String = engine.resolve_session_id(sid)?;
    let entry: &SessionEntry = engine
        .get_sessions()
        .get(&target_sid)
        .ok_or_else(|| ERR_NO_SESSION.to_string())?;
    let rev: u64 = entry.get_revision();
    let list: Vec<Value> = entry
        .get_checkpoints()
        .values()
        .map(|cp: &SessionCheckpoint| {
            let kind_label: &str = match cp.get_payload() {
                SessionPayload::Photo(_) => K_PHOTO,
                SessionPayload::Video(_) => K_VIDEO,
            };
            let mut m: Map<String, Value> = Map::new();
            m.insert(K_NAME.to_string(), Value::String(cp.get_name().clone()));
            m.insert(
                K_DESCRIPTION.to_string(),
                Value::String(cp.get_description().clone()),
            );
            m.insert(K_REVISION.to_string(), Value::from(cp.get_revision()));
            m.insert(K_KIND.to_string(), Value::String(kind_label.to_string()));
            Value::Object(m)
        })
        .collect();
    let mut out: Map<String, Value> = Map::new();
    out.insert(K_CHECKPOINTS.to_string(), Value::Array(list));
    Ok((Some(target_sid), rev, Value::Object(out)))
}

/// Restores a photo or video session payload from a named checkpoint while preserving all checkpoints.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`name`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Restored revision details.
fn checkpoint_restore(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let name: String = req_str(args, K_NAME)?.to_string();
    let target_sid: String = engine.resolve_session_id(sid)?;
    let entry: &mut SessionEntry = engine
        .get_mut_sessions()
        .get_mut(&target_sid)
        .ok_or_else(|| ERR_NO_SESSION.to_string())?;
    let cp: SessionCheckpoint = entry
        .get_checkpoints()
        .get(&name)
        .cloned()
        .ok_or_else(|| format!("{ERR_CHECKPOINT_NOT_FOUND}: {name}"))?;
    let restored_from: u64 = cp.get_revision();
    entry.set_payload(cp.payload);
    let new_rev: u64 = entry.bump_revision();
    engine.evict_scopes_for_session(&target_sid);
    let mut out: Map<String, Value> = Map::new();
    out.insert(K_NAME.to_string(), Value::String(name));
    out.insert(K_RESTORED_FROM_REV.to_string(), Value::from(restored_from));
    out.insert(K_REVISION.to_string(), Value::from(new_rev));
    Ok((Some(target_sid), new_rev, Value::Object(out)))
}

/// Deletes a named checkpoint from the target photo or video session.
///
/// # Arguments
/// - `&mut AgentEngine` - Engine state.
/// - `Option<&str>` - Optional session ID.
/// - `&Value` - Arguments (`name`).
///
/// # Returns
/// `Result<(Option<String>, u64, Value), String>` - Deletion confirmation and remaining count.
fn checkpoint_delete(
    engine: &mut AgentEngine,
    sid: Option<&str>,
    args: &Value,
) -> Result<(Option<String>, u64, Value), String> {
    let name: String = req_str(args, K_NAME)?.to_string();
    let target_sid: String = engine.resolve_session_id(sid)?;
    let entry: &mut SessionEntry = engine
        .get_mut_sessions()
        .get_mut(&target_sid)
        .ok_or_else(|| ERR_NO_SESSION.to_string())?;
    let removed: Option<SessionCheckpoint> = entry.get_mut_checkpoints().remove(&name);
    if removed.is_none() {
        return Err(format!("{ERR_CHECKPOINT_NOT_FOUND}: {name}"));
    }
    let rev: u64 = entry.get_revision();
    let remaining: usize = entry.get_checkpoints().len();
    let mut out: Map<String, Value> = Map::new();
    out.insert(K_NAME.to_string(), Value::String(name));
    out.insert(K_DELETED.to_string(), Value::Bool(true));
    out.insert(K_REMAINING.to_string(), Value::from(remaining));
    Ok((Some(target_sid), rev, Value::Object(out)))
}
