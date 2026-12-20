//! Audit-time parsing, formatting, caret-aware stepping, and slot due-dates.

use chrono::{DateTime, NaiveDate, TimeZone, Timelike};

/// Which part of `09:00 AM` the caret is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimePart {
    Hour,
    Minute,
    Meridiem,
}

/// Render minutes after midnight as `HH:MM AM/PM`.
pub fn format_audit_time(minutes: u16) -> String {
    let minutes = minutes % (24 * 60);
    let hour24 = minutes / 60;
    let minute = minutes % 60;
    let (hour12, meridiem) = match hour24 {
        0 => (12, "AM"),
        1..=11 => (hour24, "AM"),
        12 => (12, "PM"),
        hour => (hour - 12, "PM"),
    };
    format!("{hour12:02}:{minute:02} {meridiem}")
}

/// Parse `H:MM` or `HH:MM`, with an optional `AM`/`PM`, into minutes after midnight; `None` for anything else.
pub fn parse_audit_time(text: &str) -> Option<u16> {
    let text = text.trim();
    let (clock, meridiem) = split_meridiem(text);
    let (hour, minute) = clock.split_once(':')?;
    // The minute must be two digits so "09:0" is not saved while the user is still typing.
    if !(1..=2).contains(&hour.len()) || minute.len() != 2 {
        return None;
    }
    let hour: u16 = hour.parse().ok()?;
    let minute: u16 = minute.parse().ok()?;
    if minute > 59 {
        return None;
    }
    let hour24 = match meridiem {
        None if hour <= 23 => hour,
        Some(false) if hour == 12 => 0,
        Some(false) if (1..12).contains(&hour) => hour,
        Some(true) if hour == 12 => 12,
        Some(true) if (1..12).contains(&hour) => hour + 12,
        _ => return None,
    };
    Some(hour24 * 60 + minute)
}

/// `AM`/`PM` with or without a space. Absent means a 24-hour clock.
fn split_meridiem(text: &str) -> (&str, Option<bool>) {
    let lower = text.to_ascii_lowercase();
    if let Some(clock) = lower.strip_suffix("am") {
        (text[..clock.len()].trim(), Some(false))
    } else if let Some(clock) = lower.strip_suffix("pm") {
        (text[..clock.len()].trim(), Some(true))
    } else {
        (text, None)
    }
}

/// The part the caret is editing. The colon stays with the hour.
pub fn time_part_at(text: &str, cursor: usize) -> TimePart {
    let cursor = cursor.min(text.len());
    let bytes = text.as_bytes();
    let on_meridiem = bytes[..cursor]
        .iter()
        .any(|byte| matches!(byte.to_ascii_lowercase(), b'a' | b'p'))
        || bytes
            .get(cursor)
            .is_some_and(|byte| matches!(byte.to_ascii_lowercase(), b'a' | b'p'));
    if on_meridiem {
        return TimePart::Meridiem;
    }
    match text.find(':') {
        Some(colon) if cursor > colon => TimePart::Minute,
        _ => TimePart::Hour,
    }
}

/// Byte range of that part in [`format_audit_time`]'s `HH:MM AM` text.
pub fn time_part_range(part: TimePart) -> std::ops::Range<usize> {
    match part {
        TimePart::Hour => 0..2,
        TimePart::Minute => 3..5,
        TimePart::Meridiem => 6..8,
    }
}

/// Move one hour, one minute, or flip AM/PM. The day wraps, so 11:59 PM steps to 12:00 AM.
pub fn step_audit_time(minutes: u16, part: TimePart, delta: i16) -> u16 {
    let minutes = i32::from(minutes % (24 * 60));
    let shifted = match part {
        TimePart::Hour => minutes + i32::from(delta) * 60,
        TimePart::Minute => minutes + i32::from(delta),
        TimePart::Meridiem => minutes + delta.signum() as i32 * 12 * 60,
    };
    shifted.rem_euclid(24 * 60) as u16
}

/// The calendar day of the latest audit slot that should already have run.
///
/// Before today's chosen minute, that slot is yesterday. A 23:00 audit started
/// at 01:00 the next morning is still yesterday's slot.
pub fn due_slot_date<Tz: TimeZone>(now: DateTime<Tz>, minutes: u16) -> NaiveDate {
    let local = now.naive_local();
    let today = local.date();
    let minute_of_day = local.time().hour() * 60 + local.time().minute();
    if u32::from(minutes) <= minute_of_day {
        today
    } else {
        today.pred_opt().unwrap_or(today)
    }
}

/// True when `last_day` is missing or earlier than the latest due slot.
pub fn audit_slot_due<Tz: TimeZone>(
    now: DateTime<Tz>,
    minutes: u16,
    last_day: Option<&str>,
) -> bool {
    let slot = due_slot_date(now, minutes).format("%Y-%m-%d").to_string();
    // A recorded day at or past the due slot means the audit already ran.
    !last_day.is_some_and(|day| day >= slot.as_str())
}

/// The audit runs only when enabled, the lock is free, and the slot is still due.
pub fn should_run_scheduled_audit(enabled: bool, lock_free: bool, due: bool) -> bool {
    enabled && lock_free && due
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::FixedOffset;

    /// A fixed-offset datetime on 2026-11-`day` at `hour`:`minute`.
    fn at(day: u32, hour: u32, minute: u32) -> DateTime<FixedOffset> {
        FixedOffset::east_opt(0)
            .unwrap()
            .with_ymd_and_hms(2026, 11, day, hour, minute, 0)
            .single()
            .unwrap()
    }

    #[test]
    fn audit_slot_follows_the_local_clock_and_a_missed_night() {
        let nine_am = 9 * 60;
        let eleven_pm = 23 * 60;
        assert!(
            !audit_slot_due(at(18, 8, 0), nine_am, Some("2026-11-17")),
            "before today's minute, yesterday's finished slot is not due again"
        );
        assert!(audit_slot_due(at(18, 10, 0), nine_am, Some("2026-11-17")));
        assert_eq!(
            due_slot_date(at(18, 10, 0), nine_am),
            NaiveDate::from_ymd_opt(2026, 11, 18).unwrap()
        );
        assert!(
            audit_slot_due(at(18, 1, 0), eleven_pm, Some("2026-11-16")),
            "a 23:00 slot missed overnight is still due at 01:00"
        );
        assert_eq!(
            due_slot_date(at(18, 1, 0), eleven_pm),
            NaiveDate::from_ymd_opt(2026, 11, 17).unwrap()
        );
        assert!(!audit_slot_due(at(18, 1, 0), eleven_pm, Some("2026-11-17")));
        assert!(!audit_slot_due(at(18, 10, 0), nine_am, Some("2026-11-18")));
    }

    #[test]
    fn a_held_lock_or_a_finished_slot_does_not_scan() {
        assert!(!should_run_scheduled_audit(true, false, true));
        assert!(!should_run_scheduled_audit(true, true, false));
        assert!(!should_run_scheduled_audit(false, true, true));
        assert!(should_run_scheduled_audit(true, true, true));
    }

    #[test]
    fn time_of_day_parses_and_formats() {
        assert_eq!(parse_audit_time("09:05"), Some(9 * 60 + 5));
        assert_eq!(parse_audit_time("9:00"), Some(9 * 60));
        assert_eq!(parse_audit_time("09:05 AM"), Some(9 * 60 + 5));
        assert_eq!(parse_audit_time("1:05 PM"), Some(13 * 60 + 5));
        assert_eq!(parse_audit_time("12:00 AM"), Some(0));
        assert_eq!(parse_audit_time("12:00 PM"), Some(12 * 60));
        assert_eq!(format_audit_time(9 * 60 + 5), "09:05 AM");
        assert_eq!(format_audit_time(0), "12:00 AM");
        assert_eq!(format_audit_time(12 * 60), "12:00 PM");
        assert_eq!(format_audit_time(13 * 60 + 5), "01:05 PM");
        assert!(parse_audit_time("24:00").is_none());
        assert!(parse_audit_time("9").is_none());
        assert!(parse_audit_time("09:0").is_none());
        assert!(parse_audit_time("09:00 A").is_none());
    }

    #[test]
    fn up_and_down_move_the_part_under_the_caret() {
        let text = "09:00 AM";
        assert_eq!(time_part_at(text, 0), TimePart::Hour);
        assert_eq!(time_part_at(text, 2), TimePart::Hour);
        assert_eq!(time_part_at(text, 4), TimePart::Minute);
        assert_eq!(time_part_at(text, 6), TimePart::Meridiem);
        assert_eq!(time_part_at("1:00 PM", 5), TimePart::Meridiem);

        assert_eq!(step_audit_time(9 * 60, TimePart::Hour, 1), 10 * 60);
        assert_eq!(step_audit_time(9 * 60, TimePart::Hour, -1), 8 * 60);
        assert_eq!(
            step_audit_time(11 * 60 + 30, TimePart::Hour, 1),
            12 * 60 + 30
        );
        assert_eq!(step_audit_time(23 * 60 + 30, TimePart::Hour, 1), 30);
        assert_eq!(step_audit_time(9 * 60 + 59, TimePart::Minute, 1), 10 * 60);
        assert_eq!(step_audit_time(0, TimePart::Minute, -1), 23 * 60 + 59);
        assert_eq!(step_audit_time(9 * 60, TimePart::Meridiem, 1), 21 * 60);
        assert_eq!(step_audit_time(21 * 60, TimePart::Meridiem, -1), 9 * 60);
        assert_eq!(time_part_range(TimePart::Hour), 0..2);
        assert_eq!(time_part_range(TimePart::Minute), 3..5);
        assert_eq!(time_part_range(TimePart::Meridiem), 6..8);
    }
}
