use chrono::Utc;
use chrono_tz::{TZ_VARIANTS, Tz};
use rmcp::{
    ErrorData as McpError, RoleServer, ServerHandler, ServiceExt, model::*,
    service::RequestContext, transport::stdio,
};
use serde_json::json;

const DATETIME_SCHEME: &str = "datetime://";
const NOW_SUFFIX: &str = "/now";

#[derive(Clone)]
struct TimeServer;

impl ServerHandler for TimeServer {
    fn get_info(&self) -> ServerInfo {
        ServerInfo::new(
            ServerCapabilities::builder()
                .enable_resources()
                .enable_tools()
                .build(),
        )
    }

    async fn list_resources(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListResourcesResult, McpError> {
        let resources = TZ_VARIANTS
            .iter()
            .map(|timezone| {
                let timezone = timezone.name();
                RawResource::new(format!("{DATETIME_SCHEME}{timezone}{NOW_SUFFIX}"), timezone)
                    .with_title(format!("Current time in {timezone}"))
                    .with_description(format!("The current local time for {timezone}."))
                    .with_mime_type("application/json")
                    .no_annotation()
            })
            .collect();

        Ok(ListResourcesResult {
            resources,
            next_cursor: None,
            meta: None,
        })
    }

    async fn read_resource(
        &self,
        request: ReadResourceRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<ReadResourceResult, McpError> {
        let timezone_name = timezone_from_uri(&request.uri).ok_or_else(|| {
            McpError::resource_not_found("resource_not_found", Some(json!({ "uri": request.uri })))
        })?;

        let timezone = timezone_name.parse::<Tz>().map_err(|_| {
            McpError::resource_not_found("resource_not_found", Some(json!({ "uri": request.uri })))
        })?;

        let utc_now = Utc::now();
        let local_now = utc_now.with_timezone(&timezone);
        let contents = json!({
            "timezone": timezone_name,
            "datetime": local_now.to_rfc3339(),
            "utc_datetime": utc_now.to_rfc3339(),
        });

        Ok(ReadResourceResult::new(vec![
            ResourceContents::text(contents.to_string(), &request.uri)
                .with_mime_type("application/json"),
        ]))
    }

    async fn list_resource_templates(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListResourceTemplatesResult, McpError> {
        Ok(ListResourceTemplatesResult {
            resource_templates: vec![
                RawResourceTemplate::new("datetime://{timezone}/now", "Current time by timezone")
                    .with_description("Resolve the current local time for an IANA timezone.")
                    .with_mime_type("application/json")
                    .no_annotation(),
            ],
            next_cursor: None,
            meta: None,
        })
    }

    async fn list_tools(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, McpError> {
        Ok(ListToolsResult {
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
        })
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<CallToolResult, McpError> {
        match request.name.as_ref() {
            "current_time" => Ok(CallToolResult::success(vec![Content::text(
                current_time_utc(),
            )])),
            _ => Err(McpError::method_not_found::<CallToolRequestMethod>()),
        }
    }
}

fn timezone_from_uri(uri: &str) -> Option<&str> {
    let timezone = uri
        .strip_prefix(DATETIME_SCHEME)?
        .strip_suffix(NOW_SUFFIX)?;

    (!timezone.is_empty()).then_some(timezone)
}

fn current_time_utc() -> String {
    Utc::now().to_rfc3339()
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let service = TimeServer.serve(stdio()).await?;
    service.waiting().await?;
    Ok(())
}
