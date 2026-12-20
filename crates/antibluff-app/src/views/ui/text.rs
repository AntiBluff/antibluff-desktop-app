//! Pure text helpers: count formatting, plurals, casing, relative times, and path shortening.

use chrono::{DateTime, Local, Utc};
use gpui_kit::SharedString;

/// Upper-cased copy for labels, chips, titles, and buttons. GPUI has no text
/// transform, so the atoms that set type in caps call this on their text.
pub fn caps(text: impl Into<SharedString>) -> SharedString {
    let text: SharedString = text.into();
    if text.chars().any(char::is_lowercase) {
        text.to_uppercase().into()
    } else {
        text
    }
}

/// `14989` → `14,989`.
pub fn fmt_count(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

/// `"1 item"` / `"3 items"`.
pub fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{} {}", fmt_count(n), if n == 1 { one } else { many })
}

/// Sentence-case an id: lower-case it all, then capitalize the first letter
/// (`HIGH` → `High`).
pub fn title_case(s: &str) -> String {
    let lower = s.to_ascii_lowercase();
    let mut chars = lower.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

/// Collapse a long filesystem path from the start (`…/site-packages/foo`).
pub fn shorten_path(path: &str, keep: usize) -> String {
    let parts: Vec<&str> = path.split('/').filter(|p| !p.is_empty()).collect();
    if parts.len() <= keep {
        return path.to_string();
    }
    format!("…/{}", parts[parts.len() - keep..].join("/"))
}

/// Human-readable relative elapsed time (`Just now`, `5m ago`, `3h ago`,
/// `Yesterday`, `4d ago`, `2w ago`, `3mo ago`, `1y ago`).
#[must_use]
pub fn fmt_relative_time(at: DateTime<Utc>, now: DateTime<Utc>) -> String {
    let secs = (now - at).num_seconds();
    if secs < 60 {
        return "Just now".to_string();
    }
    let mins = secs / 60;
    if mins < 60 {
        return format!("{mins}m ago");
    }
    let hours = mins / 60;
    if hours < 24 {
        return format!("{hours}h ago");
    }
    let days = hours / 24;
    if days == 1 {
        return "Yesterday".to_string();
    }
    if days < 7 {
        return format!("{days}d ago");
    }
    if days < 30 {
        let weeks = days / 7;
        return format!("{weeks}w ago");
    }
    if days < 365 {
        let months = days / 30;
        return format!("{months}mo ago");
    }
    let years = days / 365;
    format!("{years}y ago")
}

/// Exact local date and time for tooltips, e.g. `8 Dec 2026, 20:15`.
#[must_use]
pub fn fmt_local_timestamp(at: DateTime<Utc>) -> String {
    at.with_timezone(&Local)
        .format("%-d %b %Y, %H:%M")
        .to_string()
}

#[cfg(test)]
mod tests {
    use chrono::{Duration, TimeZone, Utc};

    use super::fmt_relative_time;

    #[test]
    fn relative_time_formats_human_readable_buckets() {
        let now = Utc.with_ymd_and_hms(2026, 12, 8, 12, 0, 0).unwrap();
        assert_eq!(
            fmt_relative_time(now + Duration::seconds(10), now),
            "Just now"
        );
        assert_eq!(
            fmt_relative_time(now - Duration::seconds(45), now),
            "Just now"
        );
        assert_eq!(fmt_relative_time(now - Duration::minutes(1), now), "1m ago");
        assert_eq!(
            fmt_relative_time(now - Duration::minutes(42), now),
            "42m ago"
        );
        assert_eq!(fmt_relative_time(now - Duration::hours(1), now), "1h ago");
        assert_eq!(fmt_relative_time(now - Duration::hours(23), now), "23h ago");
        assert_eq!(fmt_relative_time(now - Duration::days(1), now), "Yesterday");
        assert_eq!(fmt_relative_time(now - Duration::days(5), now), "5d ago");
        assert_eq!(fmt_relative_time(now - Duration::days(14), now), "2w ago");
        assert_eq!(fmt_relative_time(now - Duration::days(65), now), "2mo ago");
        assert_eq!(fmt_relative_time(now - Duration::days(400), now), "1y ago");
    }
}
