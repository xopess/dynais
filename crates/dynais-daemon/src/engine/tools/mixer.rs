use super::*;
#[derive(Default)]
pub(super) struct Mixer {
    rows: Vec<Value>,
    busy: bool,
    pending: Option<(String, String)>,
    failed: bool,
}
impl Mixer {
    pub fn view(&self) -> Value {
        json!({"rows":self.rows,"busy":self.busy,"failed":self.failed})
    }
}
fn streams(data: &[u8]) -> Option<Vec<Value>> {
    let inputs: Vec<Value> = serde_json::from_slice(data).ok()?;
    group(&inputs, false)
}
fn native_streams(data: &[u8]) -> Option<Vec<Value>> {
    let nodes: Vec<Value> = serde_json::from_slice(data).ok()?;
    let mut inputs = Vec::new();
    for node in nodes {
        let props = &node["info"]["props"];
        if node["type"] != "PipeWire:Interface:Node"
            || props["media.class"] != "Stream/Output/Audio"
            || props["object.serial"].is_null()
        {
            continue;
        }
        let controls = &node["info"]["params"]["Props"][0];
        let volume = controls["channelVolumes"]
            .as_array()
            .and_then(|a| a.iter().filter_map(Value::as_f64).reduce(f64::max))
            .or_else(|| controls["volume"].as_f64());
        let Some(volume) = volume else {
            continue;
        };
        let raw = (volume.clamp(0., 1.).cbrt() * 65536.).round() as u32;
        inputs.push(json!({"index":node["id"],"mute":controls["mute"],"volume":{"peak":{"value":raw}},"properties":props}));
    }
    group(&inputs, true)
}
fn group(inputs: &[Value], native: bool) -> Option<Vec<Value>> {
    let mut apps = BTreeMap::new();
    for input in inputs.iter().take(256) {
        let props = &input["properties"];
        let Some(idx) = input["index"].as_u64().filter(|n| *n < u32::MAX as u64) else {
            continue;
        };
        let Some(name) = props["application.name"]
            .as_str()
            .or_else(|| props["application.process.binary"].as_str())
        else {
            continue;
        };
        let Some(volume) = input["volume"]
            .as_object()
            .and_then(|v| v.values().filter_map(|ch| ch["value"].as_u64()).max())
        else {
            continue;
        };
        let Some(muted) = input["mute"].as_bool() else {
            continue;
        };
        let key = format!(
            "{name}\0{}",
            props["application.process.binary"].as_str().unwrap_or("")
        );
        let token = format!("{:x}", Sha256::digest(key.as_bytes()));
        let app=apps.entry(key).or_insert_with(||json!({"native":native,"name":name.chars().filter(|c|!c.is_control()).take(80).collect::<String>(),"token":token,"streams":[],"volume":0,"muted":true}));
        app["streams"].as_array_mut()?.push(json!([
            idx,
            props["object.serial"],
            props["application.process.id"]
        ]));
        app["volume"] = json!(app["volume"]
            .as_u64()?
            .max((volume.min(65536) * 100 + 32768) / 65536));
        app["muted"] = json!(app["muted"] == true && muted);
    }
    Some(apps.into_values().take(64).collect())
}
fn read(bin: &Path) -> Option<Vec<Value>> {
    streams(
        &limited_output(
            bin,
            &["--format=json", "list", "sink-inputs"],
            Duration::from_secs(2),
            2_097_152,
        )
        .ok()?,
    )
}
fn sample(request: Option<(Value, String, i32)>) -> Option<Vec<Value>> {
    let pulse = which_bin("pactl").and_then(|bin| read(&bin).map(|apps| (bin, apps)));
    let native = request.as_ref().map_or_else(
        || pulse.as_ref().is_none_or(|(_, apps)| apps.is_empty()),
        |(r, _, _)| r["native"] == true,
    );
    let pw = || {
        native_streams(
            &limited_output(
                &which_bin("pw-dump")?,
                &[],
                Duration::from_secs(2),
                8_388_608,
            )
            .ok()?,
        )
    };
    let (bin, rows) = if native {
        if let (Some(bin), Some(rows)) = (which_bin("wpctl"), pw()) {
            (bin, rows)
        } else if request.is_none() {
            return Some(pulse?.1);
        } else {
            return None;
        }
    } else {
        pulse?
    };
    let Some((row, op, value)) = request else {
        return Some(rows);
    };
    let Some(current) = rows.iter().find(|r| r["token"] == row["token"]) else {
        return Some(rows);
    };
    let (cmd, param) = match op.as_str() {
        "level" if (0..=100).contains(&value) => ("set-sink-input-volume", format!("{value}%")),
        "mute" if (0..=1).contains(&value) => ("set-sink-input-mute", value.to_string()),
        _ => return None,
    };
    let cmd = if native {
        if op == "level" {
            "set-volume"
        } else {
            "set-mute"
        }
    } else {
        cmd
    };
    let deadline = Instant::now() + Duration::from_secs(3);
    for id in current["streams"].as_array()? {
        limited_output(
            &bin,
            &[cmd, &id[0].as_u64()?.to_string(), &param],
            deadline.checked_duration_since(Instant::now())?,
            4096,
        )
        .ok()?;
    }
    if native {
        pw()
    } else {
        read(&bin)
    }
}
impl DynaisEngine {
    pub(crate) fn mixer_event(self: &Arc<Self>) {
        self.mix("refresh", "");
    }
    pub(super) fn mix(self: &Arc<Self>, op: &str, arg: &str) {
        let mut st = self.state.state_guard();
        if st.mode != "control_center" || st.cc_sub_menu != "mixer" {
            return;
        }
        let mix = &mut st.tools.mixer;
        if mix.busy {
            if op != "refresh" || mix.pending.is_none() {
                mix.pending = Some((op.to_owned(), arg.to_owned()));
            }
            return;
        }
        let req = if op == "refresh" {
            None
        } else {
            let Some((token, n)) = arg.split_once(':') else {
                return;
            };
            let Some(row) = mix.rows.iter().find(|r| r["token"] == token) else {
                return;
            };
            let Ok(n) = n.parse() else {
                return;
            };
            Some((row.clone(), op.to_owned(), n))
        };
        mix.busy = true;
        drop(st);
        self.emit_groups(SIG_TOOLS, 0);
        let eng = self.clone();
        DESKTOP.run(move || {
            let result = sample(req);
            let mut st = eng.state.state_guard();
            let mix = &mut st.tools.mixer;
            mix.busy = false;
            mix.failed = result.is_none();
            mix.rows = result.unwrap_or_default();
            let pending = mix.pending.take();
            drop(st);
            eng.emit_groups(SIG_TOOLS, 0);
            if let Some((next_op, next_arg)) = pending {
                eng.mix(&next_op, &next_arg);
            }
        });
    }
}
#[test]
fn native_graph_only_shows_output_audio_nodes() {
    let item = json!({"type":"PipeWire:Interface:Node","id":16,"info":{"props":{"media.class":"Stream/Output/Audio","application.name":"A","object.serial":45},"params":{"Props":[{"mute":true,"channelVolumes":[0.125]}]}}});
    let mut capture = item.clone();
    capture["info"]["props"]["media.class"] = json!("Stream/Input/Audio");
    let apps = native_streams(&serde_json::to_vec(&[item, capture]).unwrap()).unwrap();
    assert_eq!(apps.len(), 1);
    assert_eq!(apps[0]["volume"], 50);
    assert_eq!(apps[0]["streams"].as_array().unwrap().len(), 1);
}
#[test]
fn one_app_controls_only_its_streams() {
    let row = json!({"index":1,"mute":true,"volume":{"left":{"value":32768}},"properties":{"application.name":"Browser"}});
    let mut second = row.clone();
    second["index"] = json!(3);
    second["mute"] = json!(false);
    let apps = streams(&serde_json::to_vec(&[row, second]).unwrap()).unwrap();
    assert_eq!(apps.len(), 1);
    assert_eq!(apps[0]["volume"], 50);
    assert_eq!(apps[0]["muted"], false);
    assert_eq!(apps[0]["streams"][1][0], 3);
}
