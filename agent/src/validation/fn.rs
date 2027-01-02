use super::*;

/// Recursively expands internal `$ref_schema` markers into self-contained JSON Schema objects.
///
/// # Arguments
/// - `&Value` - Raw parsed JSON Schema node.
///
/// # Returns
/// `Value` - Expanded Draft-07 JSON Schema with zero unresolved references.
pub(crate) fn expand_schema_refs(node: &Value) -> Value {
    match node {
        Value::Object(map) => {
            if let Some(ref_name) = map.get(SCHEMA_KEY_REF).and_then(Value::as_str)
                && let Some(raw_nested) = catalog::lookup_nested_schema(ref_name)
                && let Ok(parsed) = from_str::<Value>(raw_nested)
            {
                let mut expanded: Value = expand_schema_refs(&parsed);
                if let Value::Object(ref mut out_map) = expanded {
                    for (k, v) in map {
                        if k != SCHEMA_KEY_REF {
                            out_map.insert(k.clone(), expand_schema_refs(v));
                        }
                    }
                }
                return expanded;
            }
            let mut out: Map<String, Value> = Map::with_capacity(map.len());
            for (k, v) in map {
                out.insert(k.clone(), expand_schema_refs(v));
            }
            Value::Object(out)
        }
        Value::Array(items) => Value::Array(items.iter().map(expand_schema_refs).collect()),
        other => other.clone(),
    }
}

/// Validates tool arguments against the catalog JSON Schema, returning pinpoint path errors.
///
/// # Arguments
/// - `&str` - Dotted tool name.
/// - `&Value` - Candidate argument JSON value.
///
/// # Returns
/// `Result<(), String>` - `Ok(())` when valid or when the tool is unknown (handled by router).
pub(crate) fn validate_tool_args(tool: &str, args: &Value) -> Result<(), String> {
    let Some(def) = ToolCatalog::find(tool) else {
        return Ok(());
    };
    validate_against_schema(def.get_input_schema(), args, "")
}

/// Recursively validates a JSON value against a Draft-07 schema node with pinpoint error paths.
///
/// # Arguments
/// - `&Value` - JSON Schema node.
/// - `&Value` - Candidate JSON value.
/// - `&str` - Current dotted/indexed field path.
///
/// # Returns
/// `Result<(), String>` - `Ok(())` on match or pinpoint error naming field path and expected type.
pub(crate) fn validate_against_schema(
    schema: &Value,
    value: &Value,
    path: &str,
) -> Result<(), String> {
    check_value_depth(value, path, 0)?;
    validate_against_schema_depth(schema, value, path, 0)
}

/// Rejects arbitrarily deeply nested JSON argument payloads before recursive validation.
///
/// # Arguments
/// - `&Value` - Candidate JSON value.
/// - `&str` - Current field path.
/// - `usize` - Current recursion depth.
///
/// # Returns
/// `Result<(), String>` - `Ok(())` when within `MAX_SCHEMA_DEPTH`.
fn check_value_depth(value: &Value, path: &str, depth: usize) -> Result<(), String> {
    if depth > MAX_SCHEMA_DEPTH {
        let loc: &str = display_path(path);
        return Err(format!(
            "{ERR_VALIDATION_PREFIX} '{loc}': {ERR_SCHEMA_DEPTH}"
        ));
    }
    match value {
        Value::Object(map) => {
            for (k, v) in map {
                let child_path: String = join_field_path(path, k);
                check_value_depth(v, &child_path, depth + 1)?;
            }
        }
        Value::Array(items) => {
            for (idx, item) in items.iter().enumerate() {
                let child_path: String = format!("{}[{idx}]", display_path(path));
                check_value_depth(item, &child_path, depth + 1)?;
            }
        }
        _ => {}
    }
    Ok(())
}

/// Recursively validates a JSON value against a Draft-07 schema node at a bounded nesting depth.
///
/// # Arguments
/// - `&Value` - JSON Schema node.
/// - `&Value` - Candidate JSON value.
/// - `&str` - Current dotted/indexed field path.
/// - `usize` - Current recursion depth.
///
/// # Returns
/// `Result<(), String>` - `Ok(())` on match or pinpoint error naming field path and expected type.
fn validate_against_schema_depth(
    schema: &Value,
    value: &Value,
    path: &str,
    depth: usize,
) -> Result<(), String> {
    if depth > MAX_SCHEMA_DEPTH {
        let loc: &str = display_path(path);
        return Err(format!(
            "{ERR_VALIDATION_PREFIX} '{loc}': {ERR_SCHEMA_DEPTH}"
        ));
    }
    let Some(obj) = schema.as_object() else {
        return Ok(());
    };
    if let Some(variants) = obj
        .get(SCHEMA_KEY_ONE_OF)
        .or_else(|| obj.get(SCHEMA_KEY_ANY_OF))
        .and_then(Value::as_array)
    {
        return validate_union_variants(variants, value, path, depth + 1);
    }
    if let Some(expected_const) = obj.get(SCHEMA_KEY_CONST)
        && value != expected_const
    {
        let loc: &str = display_path(path);
        return Err(format!(
            "{ERR_VALIDATION_PREFIX} '{loc}': {ERR_CONST_MISMATCH} {expected_const}, got {value}"
        ));
    }
    if let Some(type_spec) = obj.get(SCHEMA_KEY_TYPE) {
        validate_type(type_spec, value, path)?;
    }
    if let Some(allowed) = obj.get(SCHEMA_KEY_ENUM).and_then(Value::as_array)
        && !enum_matches(allowed, value)
    {
        let loc: &str = display_path(path);
        let choices: Vec<String> = allowed.iter().map(Value::to_string).collect();
        return Err(format!(
            "{ERR_VALIDATION_PREFIX} '{loc}': value {value} {ERR_NOT_IN_ENUM} [{}]",
            choices.join(", ")
        ));
    }
    if let Some(num) = value.as_f64() {
        if !num.is_finite() {
            let loc: &str = display_path(path);
            return Err(format!("{ERR_VALIDATION_PREFIX} '{loc}': {ERR_NON_FINITE}"));
        }
        if let Some(min_v) = obj.get(SCHEMA_KEY_MINIMUM).and_then(Value::as_f64)
            && num < min_v
        {
            let loc: &str = display_path(path);
            return Err(format!(
                "{ERR_VALIDATION_PREFIX} '{loc}': value {num} {ERR_BELOW_MIN} {min_v}"
            ));
        }
        if let Some(max_v) = obj.get(SCHEMA_KEY_MAXIMUM).and_then(Value::as_f64)
            && num > max_v
        {
            let loc: &str = display_path(path);
            return Err(format!(
                "{ERR_VALIDATION_PREFIX} '{loc}': value {num} {ERR_ABOVE_MAX} {max_v}"
            ));
        }
    }
    if let Some(s) = value.as_str()
        && let Some(min_len) = obj.get(SCHEMA_KEY_MIN_LENGTH).and_then(Value::as_u64)
        && (s.chars().count() as u64) < min_len
    {
        let loc: &str = display_path(path);
        return Err(format!(
            "{ERR_VALIDATION_PREFIX} '{loc}': {ERR_STRING_TOO_SHORT} {min_len}"
        ));
    }
    if let Some(arr) = value.as_array() {
        if let Some(min_items) = obj.get(SCHEMA_KEY_MIN_ITEMS).and_then(Value::as_u64)
            && (arr.len() as u64) < min_items
        {
            let loc: &str = display_path(path);
            return Err(format!(
                "{ERR_VALIDATION_PREFIX} '{loc}': {ERR_ARRAY_TOO_SHORT} {min_items}"
            ));
        }
        if let Some(max_items) = obj.get(SCHEMA_KEY_MAX_ITEMS).and_then(Value::as_u64)
            && (arr.len() as u64) > max_items
        {
            let loc: &str = display_path(path);
            return Err(format!(
                "{ERR_VALIDATION_PREFIX} '{loc}': {ERR_ARRAY_TOO_LONG} {max_items}"
            ));
        }
        if let Some(item_schema) = obj.get(SCHEMA_KEY_ITEMS) {
            for (idx, item) in arr.iter().enumerate() {
                let child_path: String = format!("{}[{idx}]", display_path(path));
                validate_against_schema_depth(item_schema, item, &child_path, depth + 1)?;
            }
        }
    }
    if let Some(val_obj) = value.as_object() {
        if let Some(req_list) = obj.get(SCHEMA_KEY_REQUIRED).and_then(Value::as_array) {
            for req in req_list {
                if let Some(req_key) = req.as_str()
                    && !val_obj.contains_key(req_key)
                {
                    let child_path: String = join_field_path(path, req_key);
                    return Err(format!(
                        "{ERR_VALIDATION_PREFIX} '{child_path}': {ERR_MISSING_REQUIRED} '{req_key}'"
                    ));
                }
            }
        }
        if let Some(props) = obj.get(SCHEMA_KEY_PROPERTIES).and_then(Value::as_object) {
            for (prop_key, prop_val) in val_obj {
                if let Some(prop_schema) = props.get(prop_key) {
                    let child_path: String = join_field_path(path, prop_key);
                    validate_against_schema_depth(prop_schema, prop_val, &child_path, depth + 1)?;
                }
            }
        }
    }
    Ok(())
}

/// Validates a value against a `oneOf` or `anyOf` variant list, preferring discriminated branch errors.
///
/// # Arguments
/// - `&[Value]` - Candidate variant schemas.
/// - `&Value` - Candidate JSON value.
/// - `&str` - Current field path.
/// - `usize` - Current recursion depth.
///
/// # Returns
/// `Result<(), String>` - `Ok(())` when any variant matches, else most specific branch error.
fn validate_union_variants(
    variants: &[Value],
    value: &Value,
    path: &str,
    depth: usize,
) -> Result<(), String> {
    for variant in variants {
        if validate_against_schema_depth(variant, value, path, depth).is_ok() {
            return Ok(());
        }
    }
    let mut best_error: Option<String> = None;
    for variant in variants {
        if is_discriminated_match(variant, value)
            && let Err(e) = validate_against_schema_depth(variant, value, path, depth)
        {
            return Err(e);
        }
        if best_error.is_none()
            && let Err(e) = validate_against_schema_depth(variant, value, path, depth)
        {
            best_error = Some(e);
        }
    }
    let loc: &str = display_path(path);
    match best_error {
        Some(detail) => Err(format!(
            "{ERR_VALIDATION_PREFIX} '{loc}': {ERR_NO_VARIANT_MATCH} ({detail})"
        )),
        None => Err(format!(
            "{ERR_VALIDATION_PREFIX} '{loc}': {ERR_NO_VARIANT_MATCH}"
        )),
    }
}

/// Checks whether a variant object shares a matching `kind` discriminator or externally-tagged key with `value`.
///
/// # Arguments
/// - `&Value` - Variant schema node.
/// - `&Value` - Candidate JSON value.
///
/// # Returns
/// `bool` - True when this variant is the intended branch for error pinpointing.
fn is_discriminated_match(variant: &Value, value: &Value) -> bool {
    let Some(val_obj) = value.as_object() else {
        return false;
    };
    let Some(props) = variant
        .get(SCHEMA_KEY_PROPERTIES)
        .and_then(Value::as_object)
    else {
        return false;
    };
    if let Some(kind_schema) = props.get(SCHEMA_KEY_KIND) {
        let Some(val_kind) = val_obj.get(SCHEMA_KEY_KIND) else {
            return false;
        };
        if kind_schema.get(SCHEMA_KEY_CONST) == Some(val_kind) {
            return true;
        }
        if let Some(allowed) = kind_schema.get(SCHEMA_KEY_ENUM).and_then(Value::as_array)
            && allowed.contains(val_kind)
        {
            return true;
        }
        return false;
    }
    if let Some(req) = variant.get(SCHEMA_KEY_REQUIRED).and_then(Value::as_array)
        && req.len() == 1
        && let Some(tag_key) = req[0].as_str()
        && val_obj.contains_key(tag_key)
    {
        return true;
    }
    false
}

/// Validates a JSON value's primitive or container type against a schema `type` specification.
///
/// # Arguments
/// - `&Value` - Either a string type name or array of allowed type names.
/// - `&Value` - Candidate JSON value.
/// - `&str` - Current field path.
///
/// # Returns
/// `Result<(), String>` - `Ok(())` on match or pinpoint type error.
fn validate_type(type_spec: &Value, value: &Value, path: &str) -> Result<(), String> {
    let allowed: Vec<&str> = match type_spec {
        Value::String(s) => vec![s.as_str()],
        Value::Array(arr) => arr.iter().filter_map(Value::as_str).collect(),
        _ => return Ok(()),
    };
    if allowed
        .iter()
        .any(|expected: &&str| matches_json_type(expected, value))
    {
        return Ok(());
    }
    let loc: &str = display_path(path);
    let actual: &str = json_type_name(value);
    Err(format!(
        "{ERR_VALIDATION_PREFIX} '{loc}': {ERR_EXPECTED_TYPE} {}, got {actual}",
        allowed.join(" | ")
    ))
}

/// Tests whether a JSON value satisfies a JSON Schema Draft-07 type keyword.
///
/// # Arguments
/// - `&str` - Schema type keyword.
/// - `&Value` - Candidate JSON value.
///
/// # Returns
/// `bool` - True when the value conforms to the requested type.
fn matches_json_type(expected: &str, value: &Value) -> bool {
    match expected {
        TYPE_OBJECT => value.is_object(),
        TYPE_ARRAY => value.is_array(),
        TYPE_STRING => value.is_string(),
        TYPE_BOOLEAN => value.is_boolean(),
        TYPE_NULL => value.is_null(),
        TYPE_NUMBER => value.is_number(),
        TYPE_INTEGER => {
            value.is_i64()
                || value.is_u64()
                || value
                    .as_f64()
                    .is_some_and(|n: f64| n.is_finite() && n.fract() == 0.0)
        }
        _ => true,
    }
}

/// Returns the JSON Schema type name of a runtime JSON value.
///
/// # Arguments
/// - `&Value` - Runtime value.
///
/// # Returns
/// `&'static str` - Schema type label.
fn json_type_name(value: &Value) -> &'static str {
    match value {
        Value::Null => TYPE_NULL,
        Value::Bool(_) => TYPE_BOOLEAN,
        Value::Number(n) => {
            if n.is_i64() || n.is_u64() {
                TYPE_INTEGER
            } else {
                TYPE_NUMBER
            }
        }
        Value::String(_) => TYPE_STRING,
        Value::Array(_) => TYPE_ARRAY,
        Value::Object(_) => TYPE_OBJECT,
    }
}

/// Checks enum membership with case-insensitive matching for lowercase keyword strings.
///
/// # Arguments
/// - `&[Value]` - Allowed enum values.
/// - `&Value` - Candidate value.
///
/// # Returns
/// `bool` - True when allowed.
fn enum_matches(allowed: &[Value], value: &Value) -> bool {
    if allowed.contains(value) {
        return true;
    }
    if let Some(s) = value.as_str() {
        return allowed.iter().any(|cand: &Value| {
            cand.as_str()
                .is_some_and(|c: &str| c.eq_ignore_ascii_case(s))
        });
    }
    false
}

/// Formats a non-empty path label, falling back to `$` for root.
///
/// # Arguments
/// - `&str` - Current path.
///
/// # Returns
/// `&str` - Display path.
fn display_path(path: &str) -> &str {
    if path.is_empty() { PATH_ROOT } else { path }
}

/// Joins a parent dotted path and child property name.
///
/// # Arguments
/// - `&str` - Parent path.
/// - `&str` - Child key.
///
/// # Returns
/// `String` - Joined dotted path.
fn join_field_path(parent: &str, child: &str) -> String {
    if parent.is_empty() {
        child.to_string()
    } else {
        format!("{parent}.{child}")
    }
}

/// Recursively merges user JSON fields onto a base default JSON object.
///
/// # Arguments
/// - `&mut Value` - Base default JSON value mutated in place.
/// - `&Value` - User patch value.
fn merge_json_value(base: &mut Value, patch: &Value) {
    match (base, patch) {
        (Value::Object(base_map), Value::Object(patch_map)) => {
            for (k, v) in patch_map {
                match base_map.get_mut(k) {
                    Some(existing) if existing.is_object() && v.is_object() => {
                        merge_json_value(existing, v);
                    }
                    _ => {
                        base_map.insert(k.clone(), v.clone());
                    }
                }
            }
        }
        (slot, other) => {
            *slot = other.clone();
        }
    }
}

/// Deserializes a `Default`-capable domain options struct while merging omitted fields from defaults.
///
/// # Arguments
/// - `&Value` - Partial or complete JSON object.
/// - `&str` - Field path for pinpoint error reporting.
///
/// # Returns
/// `Result<T, String>` - Deserialized domain struct or pinpoint error.
pub(crate) fn deserialize_with_defaults<T>(value: &Value, path: &str) -> Result<T, String>
where
    T: Default + DeserializeOwned + Serialize,
{
    let mut merged: Value = match to_value(T::default()) {
        Ok(v) => v,
        Err(err) => return Err(format!("{ERR_VALIDATION_PREFIX} '{path}': {err}")),
    };
    merge_json_value(&mut merged, value);
    match from_value(merged) {
        Ok(v) => Ok(v),
        Err(err) => Err(format!("{ERR_VALIDATION_PREFIX} '{path}': {err}")),
    }
}

/// Deserializes a domain struct or enum directly with pinpoint field path error reporting.
///
/// # Arguments
/// - `&Value` - Candidate JSON value.
/// - `&str` - Field path for pinpoint error reporting.
///
/// # Returns
/// `Result<T, String>` - Deserialized value or pinpoint error.
pub(crate) fn deserialize_at<T>(value: &Value, path: &str) -> Result<T, String>
where
    T: DeserializeOwned,
{
    match from_value(value.clone()) {
        Ok(v) => Ok(v),
        Err(err) => Err(format!("{ERR_VALIDATION_PREFIX} '{path}': {err}")),
    }
}
