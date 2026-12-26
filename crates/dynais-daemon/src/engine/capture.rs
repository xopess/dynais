//! PulseAudio fallback. Reuse the volume watcher's existing subscription.
//! Only source events schedule a bounded query when the native graph is down.
use super::*;

#[derive(Default)]
pub(super) struct Fallback {
    enabled: bool,
    available: bool,
    generation: u64,
    queued: bool,
    rows: Vec<Value>,
}
impl Fallback {
    pub(super) fn view(&self) -> Value {
        json!({"available": self.available, "rows": self.rows})
    }
}

fn recorders(outputs: &[Value], sources: &[Value]) -> Vec<Value> {
    let mut rows = vec![];
    for output in outputs {
        if output["corked"] == true || output["corked"] == "yes" {
            continue;
        }
        let Some(id) = output["source"].as_u64() else {
            continue;
        };
        let Some(src) = sources.iter().find(|s| s["index"] == id) else {
            continue;
        };
        let Some(name) = src["name"].as_str() else {
            continue;
        };
        if name.ends_with(".monitor")
            || src["properties"]["device.class"] == "monitor"
            || src["state"] != "RUNNING"
            || name.is_empty()
            || name.len() > 256
            || src["monitor_of_sink"]
                .as_u64()
                .is_some_and(|n| n != u32::MAX as u64)
        {
            continue;
        }
        let props = &output["properties"];
        let app = props["application.name"]
            .as_str()
            .or_else(|| props["application.process.binary"].as_str())
            .unwrap_or_default()
            .chars()
            .filter(|c| !c.is_control())
            .take(96)
            .collect::<String>();
        let row = json!({"token": format!("pulse:{id}:{name}"), "kind":"mic","app":app,"muted":src["mute"] == true});
        if !rows.contains(&row) {
            rows.push(row);
        }
        if rows.len() == 48 {
            break;
        }
    }
    rows
}

fn query(pactl: &Path) -> Option<Vec<Value>> {
    let list = |kind| -> Option<Vec<Value>> {
        let bytes = limited_output(
            pactl,
            &["-f", "json", "list", kind],
            Duration::from_millis(1500),
            1024 * 1024,
        )
        .ok()?;
        serde_json::from_slice(&bytes).ok()
    };
    let outputs = list("source-outputs")?;
    if outputs.is_empty() {
        return Some(vec![]);
    }
    Some(recorders(&outputs, &list("sources")?))
}

impl DynaisEngine {
    pub(crate) fn capture_action(self: &Arc<Self>, action: &str, token: &str) {
        let mut st = self.state.state_guard();
        let f = &mut st.capture;
        match action {
            "start" => f.enabled = true,
            "stop" | "disconnect" => {
                if action == "stop" {
                    f.enabled = false;
                }
                f.generation = f.generation.wrapping_add(1);
                if !f.available && f.rows.is_empty() {
                    return;
                }
                f.available = false;
                f.rows.clear();
                drop(st);
                self.emit_groups(SIG_CAPTURE, 0);
                return;
            }
            "refresh" if f.enabled => {}
            "mute"
                if f.enabled
                    && f.rows
                        .iter()
                        .any(|r| r["token"] == token && r["muted"] == false) => {}
            _ => return,
        }
        let mute = action == "mute";
        f.generation = f.generation.wrapping_add(1);
        if f.queued && !mute {
            return;
        }
        if !mute {
            f.queued = true;
        }
        let token = token.to_owned();
        let eng = Arc::clone(self);
        DESKTOP.run(move || {
            let generation = {
                let mut st = eng.state.state_guard();
                let f = &mut st.capture;
                if !mute {
                    f.queued = false;
                }
                if !f.enabled {
                    return;
                }
                f.generation
            };
            let rows = which_bin("pactl").and_then(|p| {
                let rows = query(&p)?;
                if mute
                    && rows
                        .iter()
                        .any(|r| r["token"] == token && r["muted"] == false)
                {
                    // The UI can only request mute=true for a freshly verified active source.
                    let index = token.split(':').nth(1)?.parse::<u32>().ok()?.to_string();
                    let _ = limited_output(
                        &p,
                        &["set-source-mute", &index, "1"],
                        Duration::from_millis(1500),
                        4096,
                    );
                    return query(&p);
                }
                Some(rows)
            });
            let mut st = eng.state.state_guard();
            let f = &mut st.capture;
            if generation != f.generation || !f.enabled {
                return;
            }
            f.available = rows.is_some();
            f.rows = rows.unwrap_or_default();
            drop(st);
            eng.emit_groups(SIG_CAPTURE, 0);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pulse_excludes_monitors_and_inactive_recorders() {
        let inputs = [
            json!({"source":1,"properties":{"application.name":"Call"}}),
            json!({"source":2}),
            json!({"source":1,"corked":true}),
            json!({"source":3}),
        ];
        let sources = [
            json!({"index":1,"state":"RUNNING","name":"input","mute":true}),
            json!({"index":2,"state":"RUNNING","name":"output.monitor"}),
            json!({"index":3,"state":"IDLE","name":"unused"}),
        ];
        let rows = recorders(&inputs, &sources);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0]["app"], "Call");
        assert_eq!(rows[0]["muted"], true);
    }
}
