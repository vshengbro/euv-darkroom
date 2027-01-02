use super::*;

/// Looks up a named reusable nested JSON Schema fragment for inline catalog expansion.
///
/// # Arguments
/// - `&str` - Schema reference identifier.
///
/// # Returns
/// `Option<&'static str>` - Raw JSON Schema text when found.
pub(crate) fn lookup_nested_schema(name: &str) -> Option<&'static str> {
    NESTED_SCHEMAS
        .iter()
        .find(|&&(k, _): &&(&str, &str)| k == name)
        .map(|&(_, v): &(&str, &str)| v)
}

/// Parses and expands a tool's Draft-07 JSON Schema with all nested domain schemas inlined.
///
/// # Arguments
/// - `&str` - Raw JSON Schema string from `TOOL_SPECS`.
///
/// # Returns
/// `Value` - Complete self-contained JSON Schema object.
pub(crate) fn build_tool_schema(raw: &str) -> Value {
    let parsed: Value = from_str(raw).unwrap_or_else(|_| Value::Object(Map::new()));
    validation::expand_schema_refs(&parsed)
}
