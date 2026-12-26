use super::*;
#[derive(Default)]
pub(super) struct Health {
    rows: Vec<Value>,
    busy: bool,
    failed: bool,
}
impl Health {
    pub fn view(&self) -> Value {
        json!({"rows":self.rows,"busy":self.busy,"failed":self.failed})
    }
}
fn battery(dir: &Path) -> Option<Value> {
    let read = |key: &str| {
        fs::read_to_string(dir.join(key))
            .ok()
            .map(|s| s.trim().to_owned())
    };
    if !dynais_core::hardware::system_battery(dir) {
        return None;
    }
    let num = |key: &str| read(key)?.parse::<u64>().ok();
    let signed_num = |key: &str| read(key)?.parse::<i64>().ok().map(i64::unsigned_abs);
    let charging = read("status");
    let family = if num("energy_full").is_some() {
        "energy"
    } else {
        "charge"
    };
    let full = num(&format!("{family}_full"));
    let design = num(&format!("{family}_full_design"));
    let health = full
        .zip(design)
        .filter(|(v, d)| *d > 0 && *v > 0)
        .map(|(v, d)| v.saturating_mul(100) / d);
    let minutes = match charging.as_deref() {
        Some(status @ ("Charging" | "Discharging")) => {
            let up = status == "Charging";
            num(if up {
                "time_to_full_now"
            } else {
                "time_to_empty_now"
            })
            .filter(|n| *n > 0)
            .map(|s| s / 60)
            .or_else(|| {
                let now = num(&format!("{family}_now"))?;
                let rate = signed_num(if family == "energy" {
                    "power_now"
                } else {
                    "current_now"
                })?;
                let left = if up { full?.saturating_sub(now) } else { now };
                left.saturating_mul(60).checked_div(rate)
            })
        }
        _ => None,
    };
    let threshold = num("charge_control_end_threshold").filter(|n| *n <= 100);
    let writable = threshold.is_some()
        && fs::metadata(dir.join("charge_control_end_threshold"))
            .is_ok_and(|m| !m.permissions().readonly())
        && fs::OpenOptions::new()
            .write(true)
            .open(dir.join("charge_control_end_threshold"))
            .is_ok();
    Some(
        json!({"name":dir.file_name()?.to_str()?,"health":health,"minutes":minutes,"charging":charging.as_deref()==Some("Charging"),"status":charging.as_deref().unwrap_or(""),"limit":threshold,"writable":writable,"level":num("capacity")}),
    )
}
fn scan(root: &Path, change: Option<&str>) -> Health {
    use std::{io::Write, os::unix::fs::OpenOptionsExt};
    let mut result = Health {
        failed: change.is_some(),
        ..Health::default()
    };
    for entry in fs::read_dir(root).into_iter().flatten().flatten() {
        let dir = entry.path();
        let Some(mut row) = battery(&dir) else {
            continue;
        };
        if change.is_some_and(|name| row["name"] == name) && row["writable"] == true {
            let target = if row["limit"] == 80 { 100 } else { 80 };
            let updated = fs::OpenOptions::new()
                .write(true)
                .custom_flags(libc::O_NOFOLLOW)
                .open(dir.join("charge_control_end_threshold"))
                .and_then(|mut f| writeln!(f, "{target}"))
                .is_ok();
            if let Some(new) = battery(&dir) {
                row = new;
                result.failed = !updated || row["limit"] != target;
            }
        }
        result.rows.push(row);
    }
    result
}
impl DynaisEngine {
    pub(super) fn health(self: &Arc<Self>, op: &str, arg: &str) {
        let mut st = self.state.state_guard();
        let h = &mut st.tools.battery;
        if h.busy {
            return;
        }
        let change = match op {
            "refresh" => None,
            "limit"
                if h.rows
                    .iter()
                    .any(|r| r["name"] == arg && r["writable"] == true) =>
            {
                Some(arg.to_owned())
            }
            _ => return,
        };
        h.busy = true;
        drop(st);
        let eng = self.clone();
        DESKTOP.run(move || {
            let result = scan(Path::new("/sys/class/power_supply"), change.as_deref());
            eng.state.state_guard().tools.battery = result;
            eng.emit_groups(SIG_TOOLS, 0);
        });
    }
}
#[test]
fn health_and_minutes_use_matching_units() {
    let t = tempfile::tempdir().unwrap();
    for (key, v) in [
        ("type", "Battery"),
        ("status", "Discharging"),
        ("energy_full", "50000"),
        ("energy_full_design", "62500"),
        ("energy_now", "24000"),
        ("power_now", "8000"),
    ] {
        fs::write(t.path().join(key), v).unwrap();
    }
    let row = battery(t.path()).unwrap();
    assert_eq!(row["health"], 80);
    assert_eq!(row["minutes"], 180);
    assert_eq!(row["writable"], false);
    fs::write(t.path().join("power_now"), "0").unwrap();
    assert!(battery(t.path()).unwrap()["minutes"].is_null());
}

#[test]
fn charge_limit_only_changes_the_requested_battery() {
    let dir = tempfile::tempdir().unwrap();
    let cell = dir.path().join("BAT0");
    fs::create_dir(&cell).unwrap();
    fs::write(cell.join("type"), "Battery").unwrap();
    let path = cell.join("charge_control_end_threshold");
    fs::write(&path, "100").unwrap();
    assert!(scan(dir.path(), Some("../BAT0")).failed);
    assert!(!scan(dir.path(), Some("BAT0")).failed);
    assert_eq!(fs::read_to_string(&path).unwrap().trim(), "80");
    assert!(!scan(dir.path(), Some("BAT0")).failed);
    assert_eq!(fs::read_to_string(path).unwrap().trim(), "100");
}
