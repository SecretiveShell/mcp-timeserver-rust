use chrono::Duration;

pub fn parse_relative_duration(relative: &str) -> Option<Duration> {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_compact_relative_duration() {
        assert_eq!(parse_relative_duration("+30m"), Some(Duration::minutes(30)));
        assert_eq!(parse_relative_duration("-2h"), Some(Duration::hours(-2)));
    }
}
