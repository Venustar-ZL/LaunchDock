use chrono::{DateTime, Datelike, Duration, Local, TimeZone, Timelike};

use crate::core::models::{
    CalendarIntervalEntry, EditableJobConfig, KeepAliveSetting, ScheduleSummary,
};

pub fn describe_schedule(config: &EditableJobConfig, now: DateTime<Local>) -> ScheduleSummary {
    let mut zh_parts: Vec<String> = Vec::new();
    let mut en_parts: Vec<String> = Vec::new();
    let mut triggers: Vec<String> = Vec::new();

    if config.run_at_load {
        zh_parts.push("登录/加载时运行".to_string());
        en_parts.push("Run at login/load".to_string());
        triggers.push("RunAtLoad".to_string());
    }

    match &config.keep_alive {
        KeepAliveSetting::Always => {
            zh_parts.push("进程保活（退出后自动重启）".to_string());
            en_parts.push("Keep alive (auto-restart)".to_string());
            triggers.push("KeepAlive".to_string());
        }
        KeepAliveSetting::Conditional { summary } => {
            zh_parts.push(format!("条件保活 ({summary})"));
            en_parts.push(format!("Conditional keep-alive ({summary})"));
            triggers.push("KeepAlive".to_string());
        }
        KeepAliveSetting::Unset | KeepAliveSetting::Never => {}
    }

    if let Some(secs) = config.start_interval {
        let (zh, en) = format_interval(secs);
        zh_parts.push(zh);
        en_parts.push(en);
        triggers.push("StartInterval".to_string());
    }

    if !config.start_calendar_intervals.is_empty() {
        let cal_zh: Vec<String> = config
            .start_calendar_intervals
            .iter()
            .map(format_calendar_zh)
            .collect();
        let cal_en: Vec<String> = config
            .start_calendar_intervals
            .iter()
            .map(format_calendar_en)
            .collect();
        zh_parts.push(cal_zh.join("；"));
        en_parts.push(cal_en.join("; "));
        triggers.push("StartCalendarInterval".to_string());
    }

    if !config.watch_paths.is_empty() {
        let count = config.watch_paths.len();
        zh_parts.push(format!("监听 {count} 个路径变更"));
        en_parts.push(format!(
            "Watch {count} path{}",
            if count == 1 { "" } else { "s" }
        ));
        triggers.push("WatchPaths".to_string());
    }

    let (next_run_iso, next_run_display_zh, next_run_display_en) =
        if !config.start_calendar_intervals.is_empty() {
            if let Some(next_dt) = compute_next_calendar_run(&config.start_calendar_intervals, now)
            {
                let iso = next_dt.to_rfc3339();
                let (rel_zh, rel_en) = format_relative(next_dt - now);
                let abs = next_dt.format("%Y-%m-%d %H:%M").to_string();
                (
                    Some(iso),
                    Some(format!("{abs}（{rel_zh}）")),
                    Some(format!("{abs} ({rel_en})")),
                )
            } else {
                (None, None, None)
            }
        } else {
            (None, None, None)
        };

    let zh = if zh_parts.is_empty() {
        "按需触发（无自动定时计划）".to_string()
    } else {
        zh_parts.join(" · ")
    };
    let en = if en_parts.is_empty() {
        "On-demand only (no automatic schedule)".to_string()
    } else {
        en_parts.join(" · ")
    };

    ScheduleSummary {
        zh,
        en,
        next_run_iso,
        next_run_display_zh,
        next_run_display_en,
        triggers,
    }
}

pub fn format_interval(secs: u64) -> (String, String) {
    if secs == 0 {
        return ("间隔 0 秒".to_string(), "Every 0s".to_string());
    }
    if secs % 86400 == 0 {
        let days = secs / 86400;
        if days == 1 {
            return ("每天一次".to_string(), "Every day".to_string());
        }
        return (format!("每 {days} 天"), format!("Every {days} days"));
    }
    if secs % 3600 == 0 {
        let hours = secs / 3600;
        if hours == 1 {
            return ("每小时".to_string(), "Every hour".to_string());
        }
        return (format!("每 {hours} 小时"), format!("Every {hours} hours"));
    }
    if secs % 60 == 0 {
        let mins = secs / 60;
        if mins == 1 {
            return ("每分钟".to_string(), "Every minute".to_string());
        }
        return (format!("每 {mins} 分钟"), format!("Every {mins} minutes"));
    }
    (format!("每 {secs} 秒"), format!("Every {secs} seconds"))
}

fn weekday_zh(w: i32) -> &'static str {
    match w {
        0 | 7 => "周日",
        1 => "周一",
        2 => "周二",
        3 => "周三",
        4 => "周四",
        5 => "周五",
        6 => "周六",
        _ => "未知星期",
    }
}

fn weekday_en(w: i32) -> &'static str {
    match w {
        0 | 7 => "Sundays",
        1 => "Mondays",
        2 => "Tuesdays",
        3 => "Wednesdays",
        4 => "Thursdays",
        5 => "Fridays",
        6 => "Saturdays",
        _ => "Unknown weekday",
    }
}

fn format_time_zh(hour: Option<i32>, minute: Option<i32>) -> String {
    match (hour, minute) {
        (Some(h), Some(m)) => format!("{h:02}:{m:02}"),
        (Some(h), None) => format!("{h:02}:00–{h:02}:59 每分钟"),
        (None, Some(m)) => format!("每小时第 {m:02} 分"),
        (None, None) => "每分钟".to_string(),
    }
}

fn format_time_en(hour: Option<i32>, minute: Option<i32>) -> String {
    match (hour, minute) {
        (Some(h), Some(m)) => format!("at {h:02}:{m:02}"),
        (Some(h), None) => format!("every minute during {h:02}:00"),
        (None, Some(m)) => format!("hourly at :{m:02}"),
        (None, None) => "every minute".to_string(),
    }
}

fn format_calendar_zh(entry: &CalendarIntervalEntry) -> String {
    let time = format_time_zh(entry.hour, entry.minute);
    match (entry.month, entry.day, entry.weekday) {
        (Some(mo), Some(d), Some(w)) => {
            format!("每年 {mo} 月 {d} 日或{} {time}", weekday_zh(w))
        }
        (Some(mo), Some(d), None) => format!("每年 {mo} 月 {d} 日 {time}"),
        (Some(mo), None, Some(w)) => format!("每年 {mo} 月每{} {time}", weekday_zh(w)),
        (Some(mo), None, None) => format!("每年 {mo} 月每天 {time}"),
        (None, Some(d), Some(w)) => format!("每月 {d} 日或每{} {time}", weekday_zh(w)),
        (None, Some(d), None) => format!("每月 {d} 日 {time}"),
        (None, None, Some(w)) => format!("每{} {time}", weekday_zh(w)),
        (None, None, None) => {
            if entry.hour.is_some() {
                format!("每天 {time}")
            } else {
                time
            }
        }
    }
}

fn format_calendar_en(entry: &CalendarIntervalEntry) -> String {
    let time = format_time_en(entry.hour, entry.minute);
    match (entry.month, entry.day, entry.weekday) {
        (Some(mo), Some(d), Some(w)) => {
            format!("Month {mo} day {d} or {} {time}", weekday_en(w))
        }
        (Some(mo), Some(d), None) => format!("Month {mo} day {d} {time}"),
        (Some(mo), None, Some(w)) => format!("Month {mo} {} {time}", weekday_en(w)),
        (Some(mo), None, None) => format!("Daily in month {mo} {time}"),
        (None, Some(d), Some(w)) => format!("Day {d} or {} {time}", weekday_en(w)),
        (None, Some(d), None) => format!("Monthly on day {d} {time}"),
        (None, None, Some(w)) => format!("{} {time}", weekday_en(w)),
        (None, None, None) => {
            if entry.hour.is_some() {
                format!("Daily {time}")
            } else {
                time
            }
        }
    }
}

/// Computes the earliest upcoming run time strictly after `now` across all calendar entries.
/// Respects launchd semantics:
/// - Weekday 0 and 7 both mean Sunday.
/// - When both Day and Weekday are specified, launchd matches the UNION (Day OR Weekday).
pub fn compute_next_calendar_run(
    entries: &[CalendarIntervalEntry],
    now: DateTime<Local>,
) -> Option<DateTime<Local>> {
    entries
        .iter()
        .filter_map(|e| next_for_single_entry(e, now))
        .min()
}

fn matches_calendar_date(entry: &CalendarIntervalEntry, year: i32, month: u32, day: u32) -> bool {
    if let Some(m) = entry.month {
        if m != month as i32 {
            return false;
        }
    }
    let Some(naive_date) = chrono::NaiveDate::from_ymd_opt(year, month, day) else {
        return false;
    };
    let launchd_weekday = naive_date.weekday().num_days_from_sunday() as i32; // 0 = Sun .. 6 = Sat

    let day_ok = entry.day.map(|d| d == day as i32);
    let weekday_ok = entry
        .weekday
        .map(|w| (if w == 7 { 0 } else { w }) == launchd_weekday);

    match (day_ok, weekday_ok) {
        (Some(d), Some(w)) => d || w, // launchd union semantics
        (Some(d), None) => d,
        (None, Some(w)) => w,
        (None, None) => true,
    }
}

fn next_for_single_entry(
    entry: &CalendarIntervalEntry,
    now: DateTime<Local>,
) -> Option<DateTime<Local>> {
    // Validate bounds so malformed plists never spin
    if let Some(m) = entry.month {
        if !(1..=12).contains(&m) {
            return None;
        }
    }
    if let Some(d) = entry.day {
        if !(1..=31).contains(&d) {
            return None;
        }
    }
    if let Some(w) = entry.weekday {
        if !(0..=7).contains(&w) {
            return None;
        }
    }
    if let Some(h) = entry.hour {
        if !(0..=23).contains(&h) {
            return None;
        }
    }
    if let Some(min) = entry.minute {
        if !(0..=59).contains(&min) {
            return None;
        }
    }

    // Start searching from the next whole minute after `now`
    let start_dt = (now + Duration::minutes(1))
        .with_second(0)
        .and_then(|d| d.with_nanosecond(0))?;
    let start_date = start_dt.date_naive();

    // Search up to 366 days ahead, day-by-day (at most 366 iterations, microseconds!)
    for day_offset in 0..=366 {
        let date = start_date + Duration::days(day_offset);
        if !matches_calendar_date(entry, date.year(), date.month(), date.day()) {
            continue;
        }

        let min_hour = if day_offset == 0 {
            start_dt.hour() as i32
        } else {
            0
        };
        let min_minute_for_first_hour = if day_offset == 0 {
            start_dt.minute() as i32
        } else {
            0
        };

        let hours: Box<dyn Iterator<Item = i32>> = match entry.hour {
            Some(h) if h >= min_hour => Box::new(std::iter::once(h)),
            Some(_) => continue,
            None => Box::new(min_hour..=23),
        };

        for h in hours {
            let min_minute = if day_offset == 0 && h == min_hour {
                min_minute_for_first_hour
            } else {
                0
            };
            let minute = match entry.minute {
                Some(m) if m >= min_minute => m,
                Some(_) => continue,
                None => min_minute,
            };

            let naive = date.and_hms_opt(h as u32, minute as u32, 0)?;
            if let Some(local_dt) = Local.from_local_datetime(&naive).earliest() {
                if local_dt > now {
                    return Some(local_dt);
                }
            }
        }
    }

    None
}

fn format_relative(delta: Duration) -> (String, String) {
    let secs = delta.num_seconds().max(0);
    let mins = secs / 60;
    let hours = mins / 60;
    let days = hours / 24;

    if days >= 1 {
        let rem_h = hours % 24;
        if rem_h > 0 {
            (
                format!("{days} 天 {rem_h} 小时后"),
                format!("in {days}d {rem_h}h"),
            )
        } else {
            (format!("{days} 天后"), format!("in {days}d"))
        }
    } else if hours >= 1 {
        let rem_m = mins % 60;
        if rem_m > 0 {
            (
                format!("{hours} 小时 {rem_m} 分钟后"),
                format!("in {hours}h {rem_m}m"),
            )
        } else {
            (format!("{hours} 小时后"), format!("in {hours}h"))
        }
    } else if mins >= 1 {
        (format!("{mins} 分钟后"), format!("in {mins}m"))
    } else {
        ("不足 1 分钟".to_string(), "in <1m".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    #[test]
    fn formats_common_intervals() {
        assert_eq!(format_interval(60), ("每分钟".into(), "Every minute".into()));
        assert_eq!(format_interval(3600), ("每小时".into(), "Every hour".into()));
        assert_eq!(format_interval(86400), ("每天一次".into(), "Every day".into()));
        assert_eq!(
            format_interval(300),
            ("每 5 分钟".into(), "Every 5 minutes".into())
        );
    }

    #[test]
    fn computes_monday_morning_calendar_next_run() {
        // 2026-12-20 is a Sunday
        let naive = NaiveDate::from_ymd_opt(2026, 12, 20)
            .unwrap()
            .and_hms_opt(17, 50, 0)
            .unwrap();
        let now = Local.from_local_datetime(&naive).earliest().unwrap();

        let entry = CalendarIntervalEntry {
            weekday: Some(1), // Monday
            hour: Some(9),
            minute: Some(30),
            ..Default::default()
        };
        let next = compute_next_calendar_run(&[entry], now).expect("next run");
        assert_eq!(next.format("%Y-%m-%d %H:%M").to_string(), "2026-12-21 09:30");
    }

    #[test]
    fn respects_weekday_7_as_sunday_and_union_with_day() {
        let naive = NaiveDate::from_ymd_opt(2026, 12, 18) // Friday
            .unwrap()
            .and_hms_opt(10, 0, 0)
            .unwrap();
        let now = Local.from_local_datetime(&naive).earliest().unwrap();

        let entry = CalendarIntervalEntry {
            day: Some(25),
            weekday: Some(7), // Sunday (2026-12-20 comes before Dec 25)
            hour: Some(8),
            minute: Some(0),
            ..Default::default()
        };
        let next = compute_next_calendar_run(&[entry], now).expect("next run");
        assert_eq!(next.format("%Y-%m-%d %H:%M").to_string(), "2026-12-20 08:00");
    }
}
