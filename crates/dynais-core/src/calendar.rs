use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

use crate::config::config_dir;

fn default_remind_before() -> i32 {
    -1
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CalendarEvent {
    pub id: i64,
    pub date: String,
    pub time: String,
    pub title: String,
    pub done: bool,
    #[serde(default = "default_remind_before")]
    pub remind_before_min: i32,
    #[serde(default)]
    pub reminded: bool,
    #[serde(default, skip_serializing_if = "Schedule::is_empty")]
    pub schedule: Schedule,
}

mod schedule;
pub use schedule::{Frequency, Schedule, local_date, following_day};

mod names;

pub fn parse_date(date: &str) -> Option<(i32, u32, u32)> {
    let mut parts = date.trim().split('-');
    let y = parts.next()?.parse().ok()?;
    let m = parts.next()?.parse().ok()?;
    let d = parts.next()?.parse().ok()?;
    (parts.next().is_none()
        && (1..=9999).contains(&y)
        && (1..=12).contains(&m)
        && (1..=days_in_month(y, m)).contains(&d))
    .then_some((y, m, d))
}

pub fn event_timestamp_local(date: &str, time: &str) -> Option<i64> {
    let (y, m, d) = parse_date(date)?;
    let mut tp = time.trim().split(':');
    let hh: i32 = tp.next()?.parse().ok()?;
    let mm: i32 = tp.next()?.parse().ok()?;
    if tp.next().is_some() || !(0..=23).contains(&hh) || !(0..=59).contains(&mm) {
        return None;
    }
    unsafe {
        let mut tm: libc::tm = std::mem::zeroed();
        tm.tm_year = y - 1900;
        tm.tm_mon = m as i32 - 1;
        tm.tm_mday = d as i32;
        tm.tm_hour = hh;
        tm.tm_min = mm;
        tm.tm_sec = 0;
        tm.tm_isdst = -1;
        let ts = libc::mktime(&mut tm);
        if ts == -1 || tm.tm_year != y-1900 || tm.tm_mon != m as i32-1
            || tm.tm_mday != d as i32 || tm.tm_hour != hh || tm.tm_min != mm {
            None
        } else {
            Some(ts as i64)
        }
    }
}

pub fn is_reminder_due(ev: &CalendarEvent, now_epoch: i64) -> bool {
    ev.next_reminder(now_epoch).is_some_and(|(_, at)| at <= now_epoch)

}

/// Returns `(year, month 1..=12, day 1..=31, hour 0..=23, min 0..=59, sec 0..=60, weekday_mon0 0..=6)`
pub fn local_now_parts() -> (i32, u32, u32, u32, u32, u32, u32) {
    unsafe {
        let mut t: libc::time_t = 0;
        libc::time(&mut t);
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&t, &mut tm);
        let year = tm.tm_year + 1900;
        let month = (tm.tm_mon + 1).clamp(1, 12) as u32;
        let day = tm.tm_mday.clamp(1, 31) as u32;
        let hour = tm.tm_hour.clamp(0, 23) as u32;
        let min = tm.tm_min.clamp(0, 59) as u32;
        let sec = tm.tm_sec.clamp(0, 60) as u32;
        // tm_wday: Sunday = 0 .. Saturday = 6 -> Monday = 0 .. Sunday = 6
        let wday_mon0 = ((tm.tm_wday + 6) % 7) as u32;
        (year, month, day, hour, min, sec, wday_mon0)
    }
}

pub fn today_ymd_string() -> String {
    let (y, m, d, _, _, _, _) = local_now_parts();
    format!("{:04}-{:02}-{:02}", y, m, d)
}

pub fn now_hm_string() -> String {
    let (_, _, _, h, m, _, _) = local_now_parts();
    format!("{:02}:{:02}", h, m)
}

pub fn is_leap_year(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0)
}

pub fn days_in_month(year: i32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_leap_year(year) {
                29
            } else {
                28
            }
        }
        _ => 30,
    }
}

/// Sakamoto / Howard Hinnant civil weekday: returns Monday = 0 .. Sunday = 6
pub fn weekday_mon0(year: i32, month: u32, day: u32) -> u32 {
    let t = [0i32, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let mut y = year;
    if month < 3 {
        y -= 1;
    }
    let sun0 = (y + y / 4 - y / 100 + y / 400 + t[(month as usize - 1) % 12] + day as i32)
        .rem_euclid(7) as u32;
    (sun0 + 6) % 7
}

pub fn month_names(lang: &str) -> [&'static str; 12] {
    names::get(lang).months
}
pub fn weekday_headers(lang: &str) -> Vec<&'static str> {
    names::get(lang).short.to_vec()
}

pub fn build_today_date_str(lang: &str) -> String {
    let (_, m, d, _, _, _, wday) = local_now_parts();
    let names = names::get(lang);
    let day = names.days[wday as usize];
    let month = names.months[m as usize - 1];
    match lang {
        "en" => format!("{day}, {month} {d}"),
        "zh_CN" | "zh_TW" | "ja" => format!("{month}{d}日 {day}"),
        "ko" => format!("{month} {d}일 {day}"),
        "ar" | "fa" | "ur" => format!("{day}، {d} {month}"),
        _ => format!("{d} {month} {day}"),
    }
}

pub fn build_cal_month_title(year: i32, month: u32, lang: &str) -> String {
    let title = month_names(lang)[month.clamp(1, 12) as usize - 1];
    match lang {
        "zh_CN" | "zh_TW" | "ja" => format!("{year}年{title}"),
        "ko" => format!("{year}년 {title}"),
        _ => format!("{title} {year}"),
    }
}

pub fn build_cal_selected_date_text(date: &str, lang: &str) -> String {
    let Some((y, m, d)) = parse_date(date) else {
        return String::new();
    };
    let label = build_cal_month_title(y, m, lang);
    match lang {
        "zh_CN" | "zh_TW" | "ja" => format!("{label}{d}日"),
        "ko" => format!("{label} {d}일"),
        _ => format!("{d} {label}"),
    }
}

pub fn build_cal_days(
    year: i32,
    month: u32,
    selected_date: &str,
    events: &[CalendarEvent],
) -> Vec<serde_json::Value> {
    let today = today_ymd_string();
    let starts: Vec<_> = events.iter().filter_map(|ev| Some((ev, parse_date(&ev.date)?))).collect();
    let first_wd = weekday_mon0(year, month, 1) as i32;
    let (prev_y, prev_m) = if month == 1 {
        (year - 1, 12)
    } else {
        (year, month - 1)
    };
    let (next_y, next_m) = if month == 12 {
        (year + 1, 1)
    } else {
        (year, month + 1)
    };
    let prev_days = days_in_month(prev_y, prev_m) as i32;
    let cur_days = days_in_month(year, month) as i32;

    let mut cells = Vec::with_capacity(42);
    for idx in 0..42i32 {
        let offset = idx - first_wd;
        let (cy, cm, cd, in_month) = if offset < 0 {
            (prev_y, prev_m, (prev_days + offset + 1) as u32, false)
        } else if offset < cur_days {
            (year, month, (offset + 1) as u32, true)
        } else {
            (next_y, next_m, (offset - cur_days + 1) as u32, false)
        };
        let ds = format!("{:04}-{:02}-{:02}", cy, cm, cd);
        let ev_cnt = starts.iter().filter(|(ev, start)| ev.matches_day(*start, (cy,cm,cd), &ds)).count();
        cells.push(serde_json::json!({
            "dateStr": ds,
            "dayNum": cd,
            "inMonth": in_month,
            "isToday": ds == today,
            "isSelected": ds == selected_date,
            "eventCount": ev_cnt,
        }));
    }
    cells
}

pub fn format_cal_time_input(raw: &str) -> String {
    let digits: Vec<u8> = raw.trim().bytes().filter(|b| b.is_ascii_digit()).collect();
    match digits.len() {
        0 => String::new(),
        1 | 2 => {
            let hh = std::str::from_utf8(&digits)
                .ok()
                .and_then(|s| s.parse::<u32>().ok())
                .unwrap_or(0)
                .min(23);
            format!("{:02}:00", hh)
        }
        3 => {
            let d0 = (digits[0] - b'0') as u32;
            let d1 = (digits[1] - b'0') as u32;
            let d2 = (digits[2] - b'0') as u32;
            let mut hh = d0 * 10 + d1;
            let mut mm = d2 * 10;
            if hh > 23 {
                hh = d0;
                mm = d1 * 10 + d2;
            }
            format!("{:02}:{:02}", hh.min(23), mm.min(59))
        }
        _ => {
            let hh = ((digits[0] - b'0') as u32 * 10 + (digits[1] - b'0') as u32).min(23);
            let mm = ((digits[2] - b'0') as u32 * 10 + (digits[3] - b'0') as u32).min(59);
            format!("{:02}:{:02}", hh, mm)
        }
    }
}

pub fn cal_events_path() -> PathBuf {
    config_dir().join("calendar_events.json")
}

pub fn load_cal_events() -> Vec<CalendarEvent> {
    let Ok(txt) = fs::read_to_string(cal_events_path()) else {
        return Vec::new();
    };
    let mut events = serde_json::from_str::<Vec<CalendarEvent>>(&txt).unwrap_or_default();
    events.retain(|event| parse_date(&event.date).is_some());
    events
}

pub fn save_cal_events(events: &[CalendarEvent]) {
    let dir = config_dir();
    let _ = fs::create_dir_all(&dir);
    if let Ok(txt) = serde_json::to_string_pretty(events) {
        let _ = crate::config::replace_config_file(&cal_events_path(), txt.as_bytes());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reminder_triggers_at_lead_time_and_respects_done_and_reminded() {
        let ev = CalendarEvent {
            id: 1,
            date: "2026-12-20".into(),
            time: "14:30".into(),
            title: "Meeting".into(),
            done: false,
            remind_before_min: 15,
            reminded: false,
            schedule: Default::default(),
        };
        let ev_ts = event_timestamp_local(&ev.date, &ev.time).unwrap();
        assert!(!is_reminder_due(&ev, ev_ts - 16 * 60));
        assert!(is_reminder_due(&ev, ev_ts - 15 * 60));
        assert!(is_reminder_due(&ev, ev_ts));
        assert!(!is_reminder_due(&ev, ev_ts + 600));

        let mut done_ev = ev.clone();
        done_ev.done = true;
        assert!(!is_reminder_due(&done_ev, ev_ts - 15 * 60));

        let mut rem_ev = ev.clone();
        rem_ev.reminded = true;
        assert!(!is_reminder_due(&rem_ev, ev_ts - 15 * 60));

        let mut off_ev = ev;
        off_ev.remind_before_min = -1;
        assert!(!is_reminder_due(&off_ev, ev_ts));
    }
}

#[test]
fn gregorian_dates_and_locales() {
    for date in [
        "2026-02-31",
        "2026-02-29",
        "1900-02-29",
        "2000-04-31",
        "2026-00-12",
        "2026-12-01-11",
        "0-01-01",
    ] {
        assert_eq!(event_timestamp_local(date, "12:00"), None);
        assert!(build_cal_selected_date_text(date, "de").is_empty());
    }
    assert!(event_timestamp_local("2000-02-29", "12:00").is_some());
    assert!(event_timestamp_local("2024-02-29", "24:00").is_none());
    for &(lang, _) in crate::i18n::LANGUAGES {
        let n = names::get(lang);
        assert!(n
            .months
            .iter()
            .chain(&n.days)
            .chain(&n.short)
            .all(|x| !x.is_empty()));
        if lang != "en" {
            assert_ne!(n.days, names::get("en").days, "{lang}");
        }
    }
    assert_eq!(
        build_cal_selected_date_text("2026-12-23", "ja"),
        "2026年12月23日"
    );
}
