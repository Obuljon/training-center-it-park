//! LLM bergan argumentlarni o'qish va tekshirish, vosita sxemasini qurish.

use chrono::NaiveDate;
use serde_json::{Value, json};
use uuid::Uuid;

pub(in super::super) fn object(properties: Value, required: &[&str]) -> Value {
    json!({ "type": "object", "properties": properties, "required": required })
}

pub(in super::super) fn text_field(description: &str) -> Value {
    json!({ "type": "string", "description": description })
}

pub(in super::super) fn uuid_arg(args: &Value, key: &str) -> Result<Uuid, String> {
    args[key].as_str().and_then(|s| s.trim().parse().ok()).ok_or_else(|| format!("{key} must be a valid uuid"))
}

/// Berilmagan bo'lsa `None`, berilgan bo'lsa to'g'ri uuid bo'lishi shart
pub(in super::super) fn optional_uuid(args: &Value, key: &str) -> Result<Option<Uuid>, String> {
    args.get(key).filter(|v| !v.is_null()).map(|_| uuid_arg(args, key)).transpose()
}

pub(in super::super) fn str_arg(args: &Value, key: &str) -> Option<String> {
    args[key].as_str().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

pub(in super::super) fn uuids_arg(args: &Value, key: &str, max: usize) -> Result<Vec<Uuid>, String> {
    let arr = args[key].as_array().ok_or_else(|| format!("{key} must be an array of uuids"))?;
    if arr.is_empty() || arr.len() > max {
        return Err(format!("{key} must have 1..{max} items"));
    }
    arr.iter()
        .map(|v| v.as_str().and_then(|s| s.trim().parse().ok()).ok_or_else(|| format!("{key} must contain valid uuids")))
        .collect()
}

pub(in super::super) fn date_arg(args: &Value, key: &str) -> Result<Option<NaiveDate>, String> {
    match str_arg(args, key) {
        Some(d) => d.parse::<NaiveDate>().map(Some).map_err(|_| format!("{key} must be YYYY-MM-DD")),
        None => Ok(None),
    }
}
