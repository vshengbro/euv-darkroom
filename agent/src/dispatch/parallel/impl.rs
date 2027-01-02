use super::*;

/// Inherent optional-field accessors for [`ParsedParallelTask`].
impl ParsedParallelTask {
    /// Borrows the optional target session ID for this parallel task.
    ///
    /// # Returns
    /// `Option<&str>` - Target session identifier when present.
    pub(crate) fn session_id(&self) -> Option<&str> {
        let Self { session_id, .. } = self;
        session_id.as_deref()
    }

    /// Borrows the optional deterministic recipe goal name for this task.
    ///
    /// # Returns
    /// `Option<&str>` - Recipe goal identifier when mapped from a recipe.
    pub(crate) fn recipe(&self) -> Option<&str> {
        let Self { recipe, .. } = self;
        recipe.as_deref()
    }
}

/// Inherent optional-field accessors and JSON conversion for [`ParallelTaskRow`].
impl ParallelTaskRow {
    /// Borrows the optional affected session ID.
    ///
    /// # Returns
    /// `Option<&str>` - Affected session identifier when present.
    pub(crate) fn session_id(&self) -> Option<&str> {
        let Self { session_id, .. } = self;
        session_id.as_deref()
    }

    /// Borrows the optional failure message.
    ///
    /// # Returns
    /// `Option<&str>` - Error string when `ok` is false.
    pub(crate) fn error(&self) -> Option<&str> {
        let Self { error, .. } = self;
        error.as_deref()
    }

    /// Converts this task row into its wire JSON object representation.
    ///
    /// # Returns
    /// `Value` - Structured JSON object for `parallel.execute` / `parallel.map_sessions` `results`.
    pub(crate) fn to_json(&self) -> Value {
        let mut obj: Map<String, Value> = Map::new();
        obj.insert(KEY_INDEX_FIELD.to_string(), Value::from(self.get_index()));
        obj.insert(KP_ID.to_string(), Value::String(self.get_id().clone()));
        obj.insert(KEY_TOOL.to_string(), Value::String(self.get_tool().clone()));
        obj.insert(
            KEY_SESSION_ID.to_string(),
            self.session_id()
                .map_or(Value::Null, |s: &str| Value::String(s.to_string())),
        );
        obj.insert(KEY_STEP_OK.to_string(), Value::Bool(self.get_ok()));
        obj.insert(K_REVISION.to_string(), Value::from(self.get_revision()));
        obj.insert(HK_RESULT.to_string(), self.get_result().clone());
        obj.insert(
            K_ERROR.to_string(),
            self.error()
                .map_or(Value::Null, |s: &str| Value::String(s.to_string())),
        );
        obj.insert(
            KEY_ROLLED_BACK.to_string(),
            Value::Bool(self.get_rolled_back()),
        );
        obj.insert(K_ELAPSED_MS.to_string(), Value::from(self.get_elapsed_ms()));
        Value::Object(obj)
    }
}

/// Inherent optional-field accessors for [`DecodedWorkspaceFile`].
impl DecodedWorkspaceFile {
    /// Borrows the optional explicit session ID requested for this file.
    ///
    /// # Returns
    /// `Option<&str>` - Caller-requested session ID when supplied.
    pub(crate) fn requested_sid(&self) -> Option<&str> {
        let Self { requested_sid, .. } = self;
        requested_sid.as_deref()
    }

    /// Borrows the optional RAW decoding mode string.
    ///
    /// # Returns
    /// `Option<&str>` - `"demosaic"` or `"embedded_preview"` for RAW inputs.
    pub(crate) fn raw_mode(&self) -> Option<&str> {
        let Self { raw_mode, .. } = self;
        raw_mode.as_deref()
    }
}

/// Inherent optional-field accessor for [`EngineLaneCtx`].
impl EngineLaneCtx {
    /// Clones the optional cooperative job cancellation token.
    ///
    /// # Returns
    /// `Option<Arc<AtomicBool>>` - Parent cancellation flag when set.
    pub(crate) fn parent_cancel(&self) -> Option<Arc<AtomicBool>> {
        let Self { parent_cancel, .. } = self;
        parent_cancel.as_ref().map(Arc::clone)
    }
}
