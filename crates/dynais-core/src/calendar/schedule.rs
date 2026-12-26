use super::*;
use std::collections::BTreeSet;

type Day = (i32, u32, u32);

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "lowercase")]
pub enum Frequency {
    #[default]
    Once,
    Daily,
    Weekly,
    Monthly,
    Yearly,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct Schedule {
    pub repeat: Frequency,
    pub until: Option<String>,
    pub uid: Option<String>,
    pub excluded: BTreeSet<String>,
    pub completed: BTreeSet<String>,
    // Delivery and snooze refer to a concrete occurrence, never the series.
    delivered: Option<(String, i64)>,
    snooze: Option<(String, i64)>,
}
impl Schedule {
    pub(super) fn is_empty(&self) -> bool {
        self == &Self::default()
    }
}

pub fn local_date(epoch: i64) -> Option<String> {
    #[allow(clippy::useless_conversion)] // time_t can be 32-bit
    let t: libc::time_t = epoch.try_into().ok()?;
    let mut tm = unsafe { std::mem::zeroed::<libc::tm>() };
    if unsafe { libc::localtime_r(&t, &mut tm) }.is_null() {
        return None;
    }
    Some(format!(
        "{:04}-{:02}-{:02}",
        tm.tm_year + 1900,
        tm.tm_mon + 1,
        tm.tm_mday
    ))
}

fn stamp((y, m, d): Day) -> String {
    format!("{y:04}-{m:02}-{d:02}")
}
fn tomorrow((y, m, d): Day) -> Day {
    if d < days_in_month(y, m) {
        (y, m, d + 1)
    } else if m < 12 {
        (y, m + 1, 1)
    } else {
        (y + 1, 1, 1)
    }
}

pub fn following_day(date: &str) -> Option<String> {
    let day = tomorrow(parse_date(date)?);
    (day.0 <= 9999).then(|| stamp(day))
}

impl Frequency {
    pub fn key(self) -> &'static str {
        match self {
            Self::Once => "once",
            Self::Daily => "daily",
            Self::Weekly => "weekly",
            Self::Monthly => "monthly",
            Self::Yearly => "yearly",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        [
            Self::Once,
            Self::Daily,
            Self::Weekly,
            Self::Monthly,
            Self::Yearly,
        ]
        .into_iter()
        .find(|f| f.key() == s)
    }
    // Jump to a candidate month or year. Invalid days such as 31 April
    // are skipped, never moved to the last day or into the next month.
    fn on_or_after(self, start: Day, from: Day) -> Option<Day> {
        if start >= from {
            return Some(start);
        }
        let (mut y, mut m, d) = from;
        match self {
            Self::Once => None,
            Self::Daily => Some(from),
            Self::Weekly => {
                let delta =
                    (weekday_mon0(start.0, start.1, start.2) + 7 - weekday_mon0(y, m, d)) % 7;
                let mut t = from;
                for _ in 0..delta {
                    t = tomorrow(t);
                }
                (t.0 <= 9999).then_some(t)
            }
            Self::Monthly | Self::Yearly => {
                if self == Self::Yearly {
                    m = start.1;
                }
                while y <= 9999 {
                    let day = (y, m, start.2);
                    if day >= from && start.2 <= days_in_month(y, m) {
                        return Some(day);
                    }
                    if self == Self::Yearly {
                        y += 1;
                    } else if m == 12 {
                        m = 1;
                        y += 1;
                    } else {
                        m += 1;
                    }
                }
                None
            }
        }
    }
}

impl CalendarEvent {
    pub(super) fn matches_day(&self, start: Day, day: Day, key: &str) -> bool {
        if day < start
            || self.schedule.until.as_deref().is_some_and(|end| key > end)
            || self.schedule.excluded.contains(key)
        {
            return false;
        }
        match self.schedule.repeat {
            Frequency::Once => day == start,
            Frequency::Daily => true,
            Frequency::Weekly => {
                weekday_mon0(start.0, start.1, start.2) == weekday_mon0(day.0, day.1, day.2)
            }
            Frequency::Monthly => day.2 == start.2,
            Frequency::Yearly => day.1 == start.1 && day.2 == start.2,
        }
    }

    pub fn occurs(&self, key: &str) -> bool {
        let (Some(start), Some(day)) = (parse_date(&self.date), parse_date(key)) else {
            return false;
        };
        self.matches_day(start, day, key)
    }
    pub fn done_on(&self, key: &str) -> bool {
        if self.schedule.repeat == Frequency::Once {
            self.done
        } else {
            self.schedule.completed.contains(key)
        }
    }
    pub fn toggle(&mut self, key: &str) {
        if !self.occurs(key) {
            return;
        }
        if self.schedule.repeat == Frequency::Once {
            self.done = !self.done;
        } else if !self.schedule.completed.remove(key) {
            self.schedule.completed.insert(key.into());
        }
        if self.done_on(key) {
            self.cancel_snooze(key);
        }
    }
    fn cancel_snooze(&mut self, key: &str) {
        if self
            .schedule
            .snooze
            .as_ref()
            .is_some_and(|(date, _)| date == key)
        {
            self.schedule.snooze = None;
        }
    }
    pub fn exclude(&mut self, key: &str) {
        if self.schedule.repeat != Frequency::Once && self.occurs(key) {
            self.schedule.excluded.insert(key.into());
            self.schedule.completed.remove(key);
            self.cancel_snooze(key);
        }
    }
    pub fn next_date(&self, from: &str) -> Option<String> {
        let start = parse_date(&self.date)?;
        let mut day = parse_date(from)?;
        loop {
            let candidate = self.schedule.repeat.on_or_after(start, day)?;
            let key = stamp(candidate);
            if self
                .schedule
                .until
                .as_ref()
                .is_some_and(|until| key > *until)
            {
                return None;
            }
            if !self.schedule.excluded.contains(&key) {
                return Some(key);
            }
            day = tomorrow(candidate);
            if day.0 > 9999 {
                return None;
            }
        }
    }

    pub fn next_reminder(&self, now: i64) -> Option<(String, i64)> {
        if self.remind_before_min < 0 || self.time.is_empty() {
            return None;
        }
        if let Some((key, at)) = &self.schedule.snooze {
            if *at >= now.saturating_sub(300) && self.occurs(key) && !self.done_on(key) {
                return Some((key.clone(), *at));
            }
        }
        if self.schedule.repeat == Frequency::Once && (self.reminded || self.done) {
            return None;
        }
        if self.time.len() != 5 || format_cal_time_input(&self.time) != self.time {
            return None;
        }
        let mut from = local_date(now.saturating_sub(300))?;
        if let Some((key, _)) = &self.schedule.delivered {
            if *key >= from {
                from = stamp(tomorrow(parse_date(key)?));
            }
        }
        let lead = i64::from(self.remind_before_min.min(1440)) * 60;
        // The extra candidates allow for a skipped local time during DST.
        for _ in 0..self.schedule.completed.len() + 5 {
            let key = self.next_date(&from)?;
            if !self.done_on(&key) {
                if let Some(ts) = event_timestamp_local(&key, &self.time) {
                    if ts >= now.saturating_sub(300) {
                        return Some((key, ts - lead));
                    }
                }
            }
            from = stamp(tomorrow(parse_date(&key)?));
        }
        None
    }
    pub fn mark_delivered(&mut self, date: &str, now: i64) {
        self.schedule.snooze = None;
        self.schedule.delivered = Some((date.into(), now));
        self.reminded = self.schedule.repeat == Frequency::Once;
    }
    pub fn snooze(&mut self, key: &str, issued: i64, now: i64) -> bool {
        if self
            .schedule
            .delivered
            .as_ref()
            .is_none_or(|(date, stamp)| date != key || *stamp != issued)
            || self.schedule.snooze.is_some()
            || !self.occurs(key)
            || self.done_on(key)
            || !(0..=3600).contains(&now.saturating_sub(issued))
        {
            return false;
        }
        self.schedule.snooze = Some((key.into(), now.saturating_add(600)));
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn event(date: &str, repeat: Frequency) -> CalendarEvent {
        let mut e: CalendarEvent=serde_json::from_value(serde_json::json!({"id":1,"date":date,"time":"00:02","title":"test","done":false,"remind_before_min":15})).unwrap();
        e.schedule.repeat = repeat;
        e
    }
    #[test]
    fn old_rows_and_recurrence_boundaries() {
        let mut e = event("2024-01-31", Frequency::Once);
        assert!(!e.occurs("2024-02-01"));
        assert!(serde_json::to_value(&e).unwrap().get("schedule").is_none());
        e.schedule.repeat = Frequency::Monthly;
        assert_eq!(e.next_date("2024-02-01").unwrap(), "2024-03-31");
        e.schedule.repeat = Frequency::Weekly;
        assert!(e.occurs("2024-02-07"));
        assert!(!e.occurs("2024-01-24"));
        let e = event("2024-02-29", Frequency::Yearly);
        assert_eq!(e.next_date("2025-01-01").unwrap(), "2028-02-29");
        assert_eq!(e.next_date("9999-03-01"), None);
    }
    #[test]
    fn edits_only_affect_one_day_and_grid_matches() {
        let mut e = event("2024-12-31", Frequency::Daily);
        e.toggle("2025-01-01");
        e.exclude("2025-01-02");
        let e: CalendarEvent = serde_json::from_slice(&serde_json::to_vec(&e).unwrap()).unwrap();
        assert!(e.done_on("2025-01-01"));
        assert!(!e.done_on("2025-01-03"));
        assert_eq!(e.next_date("2025-01-02").unwrap(), "2025-01-03");
        for cell in build_cal_days(2025, 1, "2025-01-01", std::slice::from_ref(&e)) {
            assert_eq!(
                cell["eventCount"],
                u8::from(e.occurs(cell["dateStr"].as_str().unwrap()))
            );
        }
    }
    #[test]
    fn midnight_snooze_survives_reload_and_is_single_use() {
        let mut e = event("2026-12-26", Frequency::Daily);
        let start = event_timestamp_local(&e.date, &e.time).unwrap();
        let now = start - 900;
        let (key, at) = e.next_reminder(now).unwrap();
        assert_eq!(at, now);
        e.mark_delivered(&key, now);
        assert!(e.snooze(&key, now, now + 1));
        assert!(!e.snooze(&key, now, now + 2));
        let mut e: CalendarEvent =
            serde_json::from_slice(&serde_json::to_vec(&e).unwrap()).unwrap();
        assert_eq!(e.next_reminder(now + 2).unwrap().1, now + 601);
        e.mark_delivered(&key, now + 601);
        assert!(!e.snooze(&key, now, now + 602));
        assert_eq!(e.next_reminder(start).unwrap().0, "2026-12-27");
    }
}
