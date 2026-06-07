use rmcp::{ErrorData as McpError, model::*};
use serde_json::json;

use crate::time::current_time_utc;

pub fn list_tools() -> ListToolsResult {
    ListToolsResult {
        tools: vec![Tool::new(
            "current_time",
            "Return the current time in UTC",
            json!({
                "type": "object",
                "properties": {},
                "additionalProperties": false,
            })
            .as_object()
            .expect("tool schema must be a JSON object")
            .clone(),
        )],
        next_cursor: None,
        meta: None,
    }
}

pub fn call_tool(request: CallToolRequestParams) -> Result<CallToolResult, McpError> {
    match request.name.as_ref() {
        "current_time" => Ok(CallToolResult::success(vec![Content::text(
            current_time_utc(),
        )])),
        _ => Err(McpError::method_not_found::<CallToolRequestMethod>()),
    }
}
