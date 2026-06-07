use chrono::Utc;

pub fn current_time_utc() -> String {
    Utc::now().to_rfc3339()
}
