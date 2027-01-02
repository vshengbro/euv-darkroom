use super::*;

/// Inherent implementation of [`ToolCatalog`].
impl ToolCatalog {
    /// Returns every registered AI Agent tool with its fully expanded JSON Schema definition.
    ///
    /// # Returns
    /// `Vec<ToolDefinition>` - Complete ordered catalog of available tools.
    pub fn all() -> Vec<ToolDefinition> {
        TOOL_SPECS
            .iter()
            .map(
                |&(name, category, description, schema_json): &(&str, &str, &str, &str)| {
                    ToolDefinition {
                        name: name.to_string(),
                        category: category.to_string(),
                        description: description.to_string(),
                        input_schema: build_tool_schema(schema_json),
                    }
                },
            )
            .collect()
    }

    /// Looks up one tool definition by its exact dotted identifier.
    ///
    /// # Arguments
    /// - `&str` - Dotted tool name (e.g. `"develop.adjust"`).
    ///
    /// # Returns
    /// `Option<ToolDefinition>` - Matching definition when registered.
    pub fn find(name: &str) -> Option<ToolDefinition> {
        TOOL_SPECS
            .iter()
            .find(|&&(spec_name, _, _, _): &&(&str, &str, &str, &str)| spec_name == name)
            .map(
                |&(spec_name, category, description, schema_json): &(&str, &str, &str, &str)| {
                    ToolDefinition {
                        name: spec_name.to_string(),
                        category: category.to_string(),
                        description: description.to_string(),
                        input_schema: build_tool_schema(schema_json),
                    }
                },
            )
    }

    /// Validates a JSON argument object against a tool's nested JSON Schema.
    ///
    /// # Arguments
    /// - `&str` - Dotted tool identifier.
    /// - `&Value` - Candidate tool arguments JSON value.
    ///
    /// # Returns
    /// `Result<(), String>` - `Ok(())` when valid or a pinpoint path/type validation error.
    pub fn validate_args(tool: &str, args: &Value) -> Result<(), String> {
        let Some(def) = Self::find(tool) else {
            return Err(format!("{ERR_UNKNOWN_TOOL}: {tool}"));
        };
        validation::validate_against_schema(def.get_input_schema(), args, "")
    }

    /// Serializes the full tool catalog to JSON for CLI `--schema` or WebAssembly introspection.
    ///
    /// # Returns
    /// `String` - JSON array of [`ToolDefinition`] records.
    pub fn schema_json() -> String {
        to_string(&Self::all()).unwrap_or_default()
    }
}
