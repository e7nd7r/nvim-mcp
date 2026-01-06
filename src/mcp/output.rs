//! Output helpers for clean, readable responses.
//!
//! Extracts JSON from nvim results and formats it nicely.

use rmcp::model::Content;

/// Extract JSON string from nvim Lua result and return pretty-printed.
pub fn nvim_result_to_content(value: rmpv::Value) -> Vec<Content> {
    let text = match &value {
        rmpv::Value::String(s) => {
            if let Some(json_str) = s.as_str() {
                // Try to pretty-print JSON
                if let Ok(json) = serde_json::from_str::<serde_json::Value>(json_str) {
                    serde_json::to_string_pretty(&json).unwrap_or_else(|_| json_str.to_string())
                } else {
                    json_str.to_string()
                }
            } else {
                format!("{:?}", value)
            }
        }
        _ => format!("{:?}", value),
    };

    vec![Content::text(text)]
}
