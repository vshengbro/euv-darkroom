use super::*;

/// Inherent implementation of [`ToolCatalog`].
impl ToolCatalog {
    /// Returns every registered AI Agent tool with its JSON Schema definition.
    ///
    /// # Returns
    /// `Vec<ToolDefinition>` - Complete ordered catalog of available tools.
    pub fn all() -> Vec<ToolDefinition> {
        TOOL_SPECS
            .iter()
            .map(
                |&(name, category, description, schema_json): &(&str, &str, &str, &str)| {
                    let input_schema: Value =
                        from_str(schema_json).unwrap_or_else(|_| Value::Object(Map::new()));
                    ToolDefinition {
                        name: name.to_string(),
                        category: category.to_string(),
                        description: description.to_string(),
                        input_schema,
                    }
                },
            )
            .collect()
    }

    /// Serializes the full tool catalog to JSON for CLI `--schema` or WebAssembly introspection.
    ///
    /// # Returns
    /// `String` - Pretty JSON array of [`ToolDefinition`] records.
    pub fn schema_json() -> String {
        to_string(&Self::all()).unwrap_or_default()
    }
}
