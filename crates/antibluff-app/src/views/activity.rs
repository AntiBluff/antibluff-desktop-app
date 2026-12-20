//! Buckets scan history into a sparse timeline for the home-page chart.
//!
//! The history is the service's recent-jobs list (the last 50 jobs), so the
//! chart describes recent activity only. Inventory counts come from
//! [`super::ui::InventorySummary`], never from here.

use antibluff_ipc::ScanJobResponseDto;
use chrono::{DateTime, Datelike, Local, Timelike};

/// The home chart always shows a month. The other ranges keep their bucketing
/// so the chart can grow a range picker again without re-deriving them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)]
pub enum Period {
    Day,
    Week,
    Month,
    Year,
}

impl Period {
    /// The persisted key for the range.
    pub fn as_key(self) -> &'static str {
        match self {
            Period::Day => "day",
            Period::Week => "week",
            Period::Month => "month",
            Period::Year => "year",
        }
    }

    /// How many buckets the range divides into.
    fn len(self) -> usize {
        match self {
            Period::Day => 24,
            Period::Week => 7,
            Period::Month => 30,
            Period::Year => 12,
        }
    }
}

/// One bar of the home-page activity chart.
#[derive(Debug, Clone, Default)]
pub struct Bucket {
    /// Axis label (may be empty to thin out dense axes).
    pub label: String,
    /// Full label for hover details.
    pub full_label: String,
    /// Jobs that landed in this bucket.
    pub scans: usize,
    /// Jobs whose verdict was MALICIOUS_OR_CRITICAL: the same "Blocked" as the
    /// inventory chip.
    pub blocked: usize,
    /// Total findings across those jobs' reports.
    pub findings: usize,
    /// Whether `now` falls in this bucket.
    pub is_now: bool,
}

/// Drop minutes, seconds, and nanoseconds so two times in the same clock hour compare equal.
///
/// `with_second(0)` keeps the original nanoseconds. Leaving them in place makes
/// `num_hours()` come up one short whenever `now`'s fraction is smaller than the
/// scan's, so a bar hops into the neighboring hour on every redraw.
fn floor_clock_hour(t: DateTime<Local>) -> Option<DateTime<Local>> {
    t.with_minute(0)?.with_second(0)?.with_nanosecond(0)
}

/// Index of the bucket a timestamp falls into, relative to `now`.
/// Returns `None` if the timestamp is outside the window.
fn bucket_index(period: Period, now: DateTime<Local>, at: DateTime<Local>) -> Option<usize> {
    let n = period.len() as i64;
    let ago = match period {
        Period::Day => {
            // Align to local clock hours, not raw 60-minute windows.
            let now_h = floor_clock_hour(now)?;
            let at_h = floor_clock_hour(at)?;
            now_h
                .naive_local()
                .signed_duration_since(at_h.naive_local())
                .num_hours()
        }
        Period::Week | Period::Month => now
            .date_naive()
            .signed_duration_since(at.date_naive())
            .num_days(),
        Period::Year => {
            (now.year() as i64 - at.year() as i64) * 12 + (now.month() as i64 - at.month() as i64)
        }
    };
    if ago < 0 || ago >= n {
        None
    } else {
        Some((n - 1 - ago) as usize)
    }
}

/// Two-letter weekday label, e.g. `MO`.
fn weekday_short(d: chrono::Weekday) -> &'static str {
    match d {
        chrono::Weekday::Mon => "MO",
        chrono::Weekday::Tue => "TU",
        chrono::Weekday::Wed => "WE",
        chrono::Weekday::Thu => "TH",
        chrono::Weekday::Fri => "FR",
        chrono::Weekday::Sat => "SA",
        chrono::Weekday::Sun => "SU",
    }
}

/// The month's initial, for a year axis.
fn month_letter(m: u32) -> &'static str {
    ["J", "F", "M", "A", "M", "J", "J", "A", "S", "O", "N", "D"][(m as usize - 1) % 12]
}

/// The month's short name, for full labels.
fn month_name(m: u32) -> &'static str {
    [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ][(m as usize - 1) % 12]
}

/// Build the empty buckets for `period` ending at `now`, then fold scans in.
pub fn buckets(period: Period, scans: &[ScanJobResponseDto], now: DateTime<Local>) -> Vec<Bucket> {
    let n = period.len();
    let mut out: Vec<Bucket> = (0..n)
        .map(|i| {
            let ago = (n - 1 - i) as i64;
            let (label, full_label) = match period {
                Period::Day => {
                    let t = now - chrono::Duration::hours(ago);
                    let h = t.hour();
                    let label = if h.is_multiple_of(4) {
                        format!("{:02}", h)
                    } else {
                        String::new()
                    };
                    (label, format!("{:02}:00", h))
                }
                Period::Week => {
                    let d = now.date_naive() - chrono::Duration::days(ago);
                    (
                        weekday_short(d.weekday()).to_string(),
                        format!(
                            "{} {} {}",
                            weekday_short(d.weekday()),
                            d.day(),
                            month_name(d.month())
                        ),
                    )
                }
                Period::Month => {
                    let d = now.date_naive() - chrono::Duration::days(ago);
                    let label = if i % 5 == 0 || i == n - 1 {
                        format!("{}", d.day())
                    } else {
                        String::new()
                    };
                    (label, format!("{} {}", d.day(), month_name(d.month())))
                }
                Period::Year => {
                    let total = now.year() as i64 * 12 + (now.month() as i64 - 1) - ago;
                    let y = total.div_euclid(12);
                    let m = (total.rem_euclid(12) + 1) as u32;
                    (
                        month_letter(m).to_string(),
                        format!("{} {}", month_name(m), y),
                    )
                }
            };
            Bucket {
                label,
                full_label,
                is_now: i == n - 1,
                ..Default::default()
            }
        })
        .collect();

    for job in scans {
        let at: DateTime<Local> = job.created_at.with_timezone(&Local);
        if let Some(idx) = bucket_index(period, now, at) {
            let b = &mut out[idx];
            b.scans += 1;
            if job.overall_verdict.as_deref() == Some("MALICIOUS_OR_CRITICAL") {
                b.blocked += 1;
            }
            b.findings += job.reports.iter().map(|r| r.findings.len()).sum::<usize>();
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{TimeZone, Timelike};

    /// A local timestamp on 2026-11-06 at the given clock parts, nanoseconds
    /// included.
    fn at(h: u32, m: u32, s: u32, nano: u32) -> DateTime<Local> {
        Local
            .with_ymd_and_hms(2026, 11, 6, h, m, s)
            .unwrap()
            .with_nanosecond(nano)
            .unwrap()
    }

    #[test]
    fn day_bucket_stays_put_when_subseconds_change() {
        // 09:00 is one clock hour before 10:00, so it belongs in column 22 of 24.
        let scan = at(9, 0, 0, 500_000_000);
        let early_ns = at(10, 9, 30, 100);
        let late_ns = at(10, 9, 30, 800_000_000);
        assert_eq!(bucket_index(Period::Day, early_ns, scan), Some(22));
        assert_eq!(bucket_index(Period::Day, late_ns, scan), Some(22));
        // A scan in the current hour stays on the last column.
        assert_eq!(
            bucket_index(Period::Day, late_ns, at(10, 5, 1, 900_000_000)),
            Some(23)
        );
    }
}
