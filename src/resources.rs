use chrono::Utc;
use chrono_tz::{TZ_VARIANTS, Tz};
use rmcp::{ErrorData as McpError, model::*};
use serde_json::json;

use crate::relative_time::parse_relative_duration;

const DATETIME_SCHEME: &str = "datetime://";
const TIMEZONES_URI: &str = "datetime://timezones";
const NOW_SUFFIX: &str = "/now";
const NOW_OFFSET_SEPARATOR: &str = "/now/";

struct DateTimeResource<'a> {
    timezone_name: &'a str,
    offset: Option<chrono::Duration>,
    offset_text: Option<String>,
}

pub fn list_resources() -> ListResourcesResult {
    let mut resources = vec![
        RawResource::new(TIMEZONES_URI, "timezones")
            .with_title("IANA timezones")
            .with_description("List all supported IANA timezone names.")
            .with_mime_type("application/json")
            .no_annotation(),
    ];

    resources.extend(TZ_VARIANTS.iter().map(|timezone| {
        let timezone = timezone.name();
        RawResource::new(format!("{DATETIME_SCHEME}{timezone}{NOW_SUFFIX}"), timezone)
            .with_title(format!("Current time in {timezone}"))
            .with_description(format!("The current local time for {timezone}."))
            .with_mime_type("application/json")
            .no_annotation()
    }));

    ListResourcesResult {
        resources,
        next_cursor: None,
        meta: None,
    }
}

pub fn read_resource(request: ReadResourceRequestParams) -> Result<ReadResourceResult, McpError> {
    if request.uri == TIMEZONES_URI {
        return Ok(ReadResourceResult::new(vec![
            ResourceContents::text(timezones_json().to_string(), &request.uri)
                .with_mime_type("application/json"),
        ]));
    }

    let datetime_resource = datetime_resource_from_uri(&request.uri).ok_or_else(|| {
        McpError::resource_not_found("resource_not_found", Some(json!({ "uri": request.uri })))
    })?;

    let timezone = datetime_resource.timezone_name.parse::<Tz>().map_err(|_| {
        McpError::resource_not_found("resource_not_found", Some(json!({ "uri": request.uri })))
    })?;

    let utc_now = Utc::now()
        + datetime_resource
            .offset
            .unwrap_or_else(chrono::Duration::zero);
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

pub fn list_resource_templates() -> ListResourceTemplatesResult {
    ListResourceTemplatesResult {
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

fn timezones_json() -> serde_json::Value {
    let timezones = TZ_VARIANTS
        .iter()
        .map(|timezone| timezone.name())
        .collect::<Vec<_>>();

    json!({
        "count": timezones.len(),
        "timezones": timezones,
    })
}

#[cfg(test)]
mod tests {
    use chrono::Duration;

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
    fn lists_timezones_resource() {
        let contents = timezones_json();
        let timezones = contents["timezones"].as_array().unwrap();

        assert!(timezones.iter().any(|timezone| timezone == "Europe/London"));
    }
}
