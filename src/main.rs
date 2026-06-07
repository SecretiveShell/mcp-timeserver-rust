use chrono::{Duration, Utc};
use chrono_tz::{TZ_VARIANTS, Tz};
use rmcp::{
    ErrorData as McpError, RoleServer, ServerHandler, ServiceExt, model::*,
    service::RequestContext, transport::stdio,
};
use serde_json::json;

const DATETIME_SCHEME: &str = "datetime://";
const NOW_SUFFIX: &str = "/now";
const NOW_OFFSET_SEPARATOR: &str = "/now/";

struct DateTimeResource<'a> {
    timezone_name: &'a str,
    offset: Option<Duration>,
    offset_text: Option<String>,
}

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
        let datetime_resource = datetime_resource_from_uri(&request.uri).ok_or_else(|| {
            McpError::resource_not_found("resource_not_found", Some(json!({ "uri": request.uri })))
        })?;

        let timezone = datetime_resource.timezone_name.parse::<Tz>().map_err(|_| {
            McpError::resource_not_found("resource_not_found", Some(json!({ "uri": request.uri })))
        })?;

        let utc_now = Utc::now() + datetime_resource.offset.unwrap_or_else(Duration::zero);
        let local_now = utc_now.with_timezone(&timezone);
        let mut contents = json!({
            "timezone": datetime_resource.timezone_name,
            "datetime": local_now.to_rfc3339(),
            "utc_datetime": utc_now.to_rfc3339(),
        });

        if let Some(offset_text) = datetime_resource.offset_text {
            contents["relative"] = json!(offset_text);
        }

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
                RawResourceTemplate::new(
                    "datetime://{timezone}/now/{relative}",
                    "Relative time by timezone",
                )
                .with_description(
                    "Resolve a relative local time for an IANA timezone, such as -1 hour.",
                )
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

fn datetime_resource_from_uri(uri: &str) -> Option<DateTimeResource<'_>> {
    let path = uri.strip_prefix(DATETIME_SCHEME)?;

    if let Some(timezone) = path.strip_suffix(NOW_SUFFIX) {
        return (!timezone.is_empty()).then_some(DateTimeResource {
            timezone_name: timezone,
            offset: None,
            offset_text: None,
        });
    }

    let (timezone, relative) = path.rsplit_once(NOW_OFFSET_SEPARATOR)?;
    if timezone.is_empty() || relative.is_empty() {
        return None;
    }

    let relative = percent_decode(relative)?;
    let offset = parse_relative_duration(&relative)?;

    Some(DateTimeResource {
        timezone_name: timezone,
        offset: Some(offset),
        offset_text: Some(relative),
    })
}

fn parse_relative_duration(relative: &str) -> Option<Duration> {
    let relative = relative.trim();
    let mut parts = relative.split_whitespace();
    let amount = parts.next()?;
    let unit = parts.next();

    if parts.next().is_some() {
        return None;
    }

    let (amount, unit) = match unit {
        Some(unit) => (amount.parse::<i64>().ok()?, unit),
        None => split_compact_relative(amount)?,
    };

    match unit.trim_end_matches('s').to_ascii_lowercase().as_str() {
        "second" | "sec" | "s" => Some(Duration::seconds(amount)),
        "minute" | "min" | "m" => Some(Duration::minutes(amount)),
        "hour" | "hr" | "h" => Some(Duration::hours(amount)),
        "day" | "d" => Some(Duration::days(amount)),
        "week" | "w" => Some(Duration::weeks(amount)),
        _ => None,
    }
}

fn split_compact_relative(relative: &str) -> Option<(i64, &str)> {
    let unit_start = relative.find(|character: char| character.is_ascii_alphabetic())?;
    let (amount, unit) = relative.split_at(unit_start);
    Some((amount.parse::<i64>().ok()?, unit))
}

fn percent_decode(value: &str) -> Option<String> {
    let bytes = value.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;

    while index < bytes.len() {
        if bytes[index] == b'%' {
            let hex = value.get(index + 1..index + 3)?;
            decoded.push(u8::from_str_radix(hex, 16).ok()?);
            index += 3;
        } else {
            decoded.push(bytes[index]);
            index += 1;
        }
    }

    String::from_utf8(decoded).ok()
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_now_resource() {
        let resource = datetime_resource_from_uri("datetime://Europe/London/now").unwrap();

        assert_eq!(resource.timezone_name, "Europe/London");
        assert_eq!(resource.offset, None);
    }

    #[test]
    fn parses_percent_encoded_relative_resource() {
        let resource =
            datetime_resource_from_uri("datetime://Europe/London/now/-1%20hour").unwrap();

        assert_eq!(resource.timezone_name, "Europe/London");
        assert_eq!(resource.offset, Some(Duration::hours(-1)));
        assert_eq!(resource.offset_text.as_deref(), Some("-1 hour"));
    }

    #[test]
    fn parses_compact_relative_duration() {
        assert_eq!(parse_relative_duration("+30m"), Some(Duration::minutes(30)));
        assert_eq!(parse_relative_duration("-2h"), Some(Duration::hours(-2)));
    }
}
