//! Bounded local iCalendar interchange. Only VEVENTs, display alarms and
//! supported recurrence rules are interpreted. No external resources.
use super::*;
use std::{io::Write, os::unix::fs::OpenOptionsExt};
const LIMIT: u64 = 2 * 1024 * 1024;
const MAX_EVENTS: usize = 1000;

fn text(value: &str) -> String {
    let mut chars = value.chars();
    let mut out = String::new();
    while let Some(c) = chars.next() {
        match c {
            '\\' => match chars.next() {
                Some('n' | 'N') => out.push('\n'),
                Some(x) => out.push(x),
                None => out.push('\\'),
            },
            _ => out.push(c),
        }
    }
    out
}
fn escape(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace('\r', "")
        .replace('\n', "\\n")
        .replace(',', "\\,")
        .replace(';', "\\;")
}
fn line(out: &mut String, value: &str) {
    let mut used = 0;
    for ch in value.chars().filter(|c| !matches!(c, '\r' | '\n' | '\0')) {
        if used + ch.len_utf8() > 75 {
            out.push_str("\r\n ");
            used = 1;
        }
        out.push(ch);
        used += ch.len_utf8();
    }
    out.push_str("\r\n");
}
fn date_time(raw: &str, zone: Option<&str>) -> Option<(String, String)> {
    if !raw.is_ascii() {
        return None;
    }
    let bare = raw.strip_suffix('Z').unwrap_or(raw);
    if !matches!(bare.len(), 8 | 15) || !bare[..8].bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let date = format!("{}-{}-{}", &bare[..4], &bare[4..6], &bare[6..8]);
    parse_date(&date)?;
    if bare.len() == 8 {
        return Some((date, String::new()));
    }
    if &bare[8..9] != "T"
        || !bare[9..].bytes().all(|c| c.is_ascii_digit())
        || bare[9..11].parse::<u8>().ok()? > 23
        || bare[11..13].parse::<u8>().ok()? > 59
        || bare[13..].parse::<u8>().ok()? > 59
    {
        return None;
    }
    if let Some(zone) = if raw.ends_with('Z') {
        Some("UTC")
    } else {
        zone
    } {
        let mut result = [0u8; 16];
        let zone = CString::new(zone).ok()?;
        // SAFETY: ASCII date is 15 bytes, the result has exactly 16 bytes.
        if !unsafe { qt_calendar_local(bare.as_ptr(), zone.as_ptr(), result.as_mut_ptr()) } {
            return None;
        }
        let dt = std::str::from_utf8(&result).ok()?;
        return Some((dt.get(..10)?.into(), dt.get(11..)?.into()));
    }
    Some((date, format!("{}:{}", &bare[9..11], &bare[11..13])))
}
fn dt(date: &str, time: &str) -> String {
    let date = date.replace('-', "");
    if time.is_empty() {
        date
    } else {
        format!("{date}T{}00", time.replace(':', ""))
    }
}

fn parse_event(lines: &[&str]) -> Option<CalendarEvent> {
    let mut title = None;
    let mut when = None;
    let mut rule = None;
    let mut zone = None;
    let mut external = false;
    let mut schedule = dynais_core::calendar::Schedule::default();
    let mut alarm = false;
    let mut display = false;
    let mut trigger = None;
    let mut lead = -1;
    for l in lines {
        let (head, val) = l.split_once(':')?;
        let mut keys = head.split(';');
        let name = keys.next()?.to_ascii_uppercase();
        let tz = keys
            .find_map(|k| k.strip_prefix("TZID="))
            .map(|v| v.trim_matches('"'));
        if alarm {
            match name.as_str() {
                "ACTION" => display = val.eq_ignore_ascii_case("DISPLAY"),
                "TRIGGER" if !head.contains("RELATED=END") => {
                    let v = val.strip_prefix('-').unwrap_or(val);
                    let unit = match v.as_bytes().last()? {
                        b'S' => 1,
                        b'M' => 60,
                        b'H' => 3600,
                        b'D' => 86400,
                        _ => 0,
                    };
                    let value = v.strip_prefix("PT").or_else(|| v.strip_prefix('P'))?;
                    trigger = value
                        .get(..value.len().checked_sub(1)?)?
                        .parse::<i32>()
                        .ok()
                        .and_then(|x| x.checked_mul(unit))
                        .filter(|x| {
                            unit > 0
                                && (*x == 0 || val.starts_with('-'))
                                && (0..=86400).contains(x)
                                && x % 60 == 0
                        })
                        .map(|x| x / 60);
                }
                "END" if val == "VALARM" => {
                    if display {
                        lead = trigger.unwrap_or(-1);
                    }
                    alarm = false;
                }
                _ => {}
            }
            continue;
        }
        match name.as_str() {
            "BEGIN" if val == "VALARM" => {
                alarm = true;
                display = false;
                trigger = None;
            }
            "BEGIN" | "END" | "RECURRENCE-ID" | "RDATE" | "EXRULE" => return None,
            "STATUS" if val.eq_ignore_ascii_case("CANCELLED") => return None,
            "SUMMARY" => title = Some(text(val).trim().to_owned()),
            "UID" if !val.is_empty() && val.len() <= 512 => schedule.uid = Some(text(val)),
            "DTSTART" => {
                if when.is_some() {
                    return None;
                }
                when = Some(date_time(val, tz)?);
                zone = tz;
                external = tz.is_some() || val.ends_with('Z');
            }
            "RRULE" => {
                if rule.replace(val).is_some() {
                    return None;
                }
            }
            "EXDATE" => {
                for stamp in val.split(',') {
                    schedule.excluded.insert(date_time(stamp, tz)?.0);
                }
            }
            _ => {}
        }
    }
    let (date, time) = when?;
    let title = title.filter(|t| !t.is_empty() && t.chars().count() <= 512)?;
    if alarm {
        return None;
    }
    let mut count = None;
    if let Some(rule) = rule {
        // Converting the first start would silently shift subsequent dates
        // if the source and system zones have different DST transitions.
        if external {
            return None;
        }
        for part in rule.split(';') {
            let (key, v) = part.split_once('=')?;
            match key {
                "FREQ" => schedule.repeat = Frequency::parse(&v.to_ascii_lowercase())?,
                "INTERVAL" if v == "1" => (),
                "WKST" => (),
                "UNTIL" => schedule.until = Some(date_time(v, zone)?.0),
                "COUNT" => {
                    count = Some(v.parse::<usize>().ok().filter(|n| (1..=4096).contains(n))?)
                }
                _ => return None,
            }
        }
        if schedule.repeat == Frequency::Once || (count.is_some() && schedule.until.is_some()) {
            return None;
        }
    }
    if time.is_empty() {
        lead = -1;
    }
    let mut ev = CalendarEvent {
        id: 0,
        date,
        time,
        title,
        done: false,
        remind_before_min: lead,
        reminded: false,
        schedule,
    };
    if let Some(count) = count {
        let mut cursor = ev.date.clone();
        let exclusions = std::mem::take(&mut ev.schedule.excluded);
        for _ in 1..count {
            let after = dynais_core::calendar::following_day(&cursor)?;
            cursor = ev.next_date(&after)?;
        }
        ev.schedule.excluded = exclusions;
        ev.schedule.until = Some(cursor);
    }
    ev.next_date(&ev.date)?;
    Some(ev)
}
fn decode(raw: &str) -> Option<(Vec<CalendarEvent>, usize)> {
    if raw.len() > LIMIT as usize || raw.contains('\0') {
        return None;
    }
    let mut unfolded: Vec<String> = Vec::new();
    for l in raw.trim_start_matches('\u{feff}').lines() {
        if l.starts_with([' ', '\t']) {
            unfolded.last_mut()?.push_str(&l[1..]);
        } else if !l.is_empty() {
            unfolded.push(l.to_owned());
        }
        if unfolded.len() > 64000 || unfolded.last().is_some_and(|s| s.len() > 8192) {
            return None;
        }
    }
    if unfolded.first()? != "BEGIN:VCALENDAR" || unfolded.last()? != "END:VCALENDAR" {
        return None;
    }
    let mut rows = Vec::new();
    let mut event = None;
    let mut skipped = 0;
    for l in &unfolded {
        match l.as_str() {
            "BEGIN:VEVENT" if event.is_none() => event = Some(Vec::new()),
            "END:VEVENT" => {
                if rows.len() + skipped >= MAX_EVENTS {
                    return None;
                }
                let lines: Vec<&str> = event.take()?;
                if let Some(e) = parse_event(&lines) {
                    rows.push(e);
                } else {
                    skipped += 1;
                }
            }
            _ => {
                if let Some(chunk) = event.as_mut() {
                    chunk.push(l.as_str());
                }
            }
        }
    }
    if event.is_some() || rows.len() + skipped == 0 {
        return None;
    }
    Some((rows, skipped))
}
fn uid(ev: &CalendarEvent) -> String {
    ev.schedule.uid.clone().unwrap_or_else(|| {
        let digest =
            Sha256::digest(format!("{}\0{}\0{}\0{}", ev.id, ev.date, ev.time, ev.title).as_bytes());
        format!("{digest:x}@dynais.local")
    })
}
fn encode(events: &[CalendarEvent]) -> String {
    let mut out =
        String::from("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//DynaIS//Calendar//EN\r\n");
    let t = unsafe { libc::time(std::ptr::null_mut()) };
    let mut utc = unsafe { std::mem::zeroed::<libc::tm>() };
    unsafe { libc::gmtime_r(&t, &mut utc) };
    let stamp = format!(
        "DTSTAMP:{:04}{:02}{:02}T{:02}{:02}{:02}Z",
        utc.tm_year + 1900,
        utc.tm_mon + 1,
        utc.tm_mday,
        utc.tm_hour,
        utc.tm_min,
        utc.tm_sec
    );
    for ev in events {
        line(&mut out, "BEGIN:VEVENT");
        line(&mut out, &format!("UID:{}", escape(&uid(ev))));
        line(&mut out, &stamp);
        let kind = if ev.time.is_empty() {
            ";VALUE=DATE"
        } else {
            ""
        };
        line(
            &mut out,
            &format!("DTSTART{kind}:{}", dt(&ev.date, &ev.time)),
        );
        line(&mut out, &format!("SUMMARY:{}", escape(&ev.title)));
        if ev.schedule.repeat != Frequency::Once {
            let mut rule = format!(
                "RRULE:FREQ={}",
                ev.schedule.repeat.key().to_ascii_uppercase()
            );
            if let Some(end) = &ev.schedule.until {
                rule.push_str(&format!(";UNTIL={}", dt(end, &ev.time)));
            }
            line(&mut out, &rule);
            for ex in &ev.schedule.excluded {
                line(&mut out, &format!("EXDATE{kind}:{}", dt(ex, &ev.time)));
            }
        }
        if ev.remind_before_min >= 0 && !ev.time.is_empty() {
            out.push_str("BEGIN:VALARM\r\nACTION:DISPLAY\r\nDESCRIPTION:DynaIS\r\n");
            line(&mut out, &format!("TRIGGER:-PT{}M", ev.remind_before_min));
            line(&mut out, "END:VALARM");
        }
        line(&mut out, "END:VEVENT");
    }
    line(&mut out, "END:VCALENDAR");
    out
}
fn read(p: &Path) -> io::Result<(Vec<CalendarEvent>, usize)> {
    let file = fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_NOCTTY)
        .open(p)?;
    let meta = file.metadata()?;
    if !meta.is_file() || meta.len() > LIMIT {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let mut s = String::new();
    file.take(LIMIT + 1).read_to_string(&mut s)?;
    decode(&s).ok_or(io::ErrorKind::InvalidData.into())
}
fn export(p: &Path, events: &[CalendarEvent]) -> io::Result<()> {
    let mut f = tempfile::NamedTempFile::new_in(p.parent().ok_or(io::ErrorKind::InvalidInput)?)?;
    f.write_all(encode(events).as_bytes())?;
    f.as_file().sync_all()?;
    f.persist_noclobber(p).map_err(|e| e.error)?;
    Ok(())
}
#[derive(Default)]
pub(in crate::engine) struct Transfer {
    pub status: &'static str,
    pub pending: Vec<CalendarEvent>,
    pub count: usize,
    pub skipped: usize,
}
impl Transfer {
    pub(in crate::engine) fn view(&self) -> Value {
        json!({"status":self.status,"count":self.count,"skipped":self.skipped})
    }
}
fn unique(rows: &mut Vec<CalendarEvent>, current: &[CalendarEvent]) -> usize {
    let before = rows.len();
    let mut ids: HashSet<_> = current.iter().map(uid).collect();
    let signature = |e: &CalendarEvent| {
        (
            e.date.clone(),
            e.time.clone(),
            e.title.clone(),
            e.schedule.repeat,
            e.schedule.until.clone(),
            e.schedule.excluded.clone(),
        )
    };
    let mut seen: HashSet<_> = current.iter().map(signature).collect();
    rows.retain(|e| ids.insert(uid(e)) && seen.insert(signature(e)));
    before - rows.len()
}
impl DynaisEngine {
    pub(in crate::engine) fn calendar_file(self: &Arc<Self>, path: String, write: bool) {
        let path = PathBuf::from(path);
        if !path.is_absolute() {
            return;
        }
        let snapshot = {
            let mut st = self.state.state_guard();
            if st.mode != "control_center" || st.cal_file.status == "busy" {
                return;
            }
            st.cal_file = Transfer {
                status: "busy",
                ..Default::default()
            };
            write.then(|| st.cal_events.clone())
        };
        self.emit_groups(SIG_CALENDAR, 0);
        let engine = self.clone();
        WRITES.run(move || {
            let result = if let Some(events) = snapshot {
                match export(&path, &events) {
                    Ok(()) => Transfer {
                        status: "exported",
                        count: events.len(),
                        ..Default::default()
                    },
                    Err(e) => Transfer {
                        status: if e.kind() == io::ErrorKind::AlreadyExists {
                            "exists"
                        } else {
                            "error"
                        },
                        ..Default::default()
                    },
                }
            } else if let Ok((mut pending, mut skipped)) = read(&path) {
                let current = engine.state.state_guard().cal_events.clone();
                skipped += unique(&mut pending, &current);
                Transfer {
                    status: if pending.is_empty() {
                        "skipped"
                    } else {
                        "preview"
                    },
                    count: pending.len(),
                    skipped,
                    pending,
                }
            } else {
                Transfer {
                    status: "error",
                    ..Default::default()
                }
            };
            engine.state.state_guard().cal_file = result;
            engine.emit_groups(SIG_CALENDAR, 0);
        });
    }
    pub(in crate::engine) fn finish_import(&self, accept: bool) {
        let mut st = self.state.state_guard();
        if st.cal_file.status == "busy" {
            return;
        }
        let mut state = std::mem::take(&mut st.cal_file);
        if accept && state.status == "preview" && st.mode == "control_center" {
            state.skipped += unique(&mut state.pending, &st.cal_events);
            state.count = state.pending.len();
            if st.cal_seq > i64::from(i32::MAX) - state.count as i64 {
                state.status = "error";
                state.pending.clear();
            } else {
                for mut ev in state.pending.drain(..) {
                    st.cal_seq += 1;
                    ev.id = st.cal_seq;
                    st.cal_events.push(ev);
                }
                st.save_calendar();
                state.status = "imported";
            }
            st.cal_file = state;
        }
        drop(st);
        self.emit_groups(SIG_CALENDAR, 0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn round_trip_utf8_and_calendar_data() {
        let input="BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nDTSTART:20240229T102000\r\nSUMMARY:Türkçe\\, test\\; \r\n devam\r\nRRULE:FREQ=YEARLY;COUNT=3\r\nEXDATE:20280229T102000\r\nBEGIN:VALARM\r\nACTION:DISPLAY\r\nTRIGGER:-PT15M\r\nEND:VALARM\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        let (mut rows, n) = decode(input).unwrap();
        assert_eq!(n, 0);
        let e = &mut rows[0];
        assert_eq!(e.title, "Türkçe, test; devam");
        e.title.push_str(&"📅".repeat(64));
        assert_eq!(e.schedule.until.as_deref(), Some("2032-02-29"));
        let s = encode(&rows);
        assert!(s.lines().all(|l| l.len() <= 75));
        let (mut other, skipped) = decode(&s).unwrap();
        assert_eq!(skipped, 0);
        assert_eq!(other[0].title, rows[0].title);
        assert_eq!(other[0].remind_before_min, 15);
        assert!(!other[0].occurs("2028-02-29"));
        assert!(other[0].occurs("2032-02-29"));
        assert_eq!(unique(&mut other, &rows), 1);
    }
    #[test]
    fn malformed_rules_and_unsafe_files_are_rejected() {
        for bad in [
            "DTSTART:20260229",
            "DTSTART:20250229T1122",
            "DTSTART:20240101T240000",
            "DTSTART:20240101\nRRULE:FREQ=DAILY;INTERVAL=0",
            "DTSTART:20240101\nRRULE:FREQ=WEEKLY;COUNT=999999",
        ] {
            let s = format!(
                "BEGIN:VCALENDAR\nBEGIN:VEVENT\nSUMMARY:x\n{bad}\nEND:VEVENT\nEND:VCALENDAR"
            );
            assert_eq!(decode(&s).unwrap().1, 1);
        }
        let d = tempfile::tempdir().unwrap();
        let dest = d.path().join("calendar.ics");
        export(&dest, &[]).unwrap();
        assert_eq!(
            export(&dest, &[]).unwrap_err().kind(),
            io::ErrorKind::AlreadyExists
        );
        let link = d.path().join("alias");
        std::os::unix::fs::symlink(&dest, &link).unwrap();
        assert!(read(&link).is_err());
    }
}
