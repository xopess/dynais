use super::*;

pub fn get_system_volume() -> (i32, bool) {
    if let Some(wpctl) = which_bin("wpctl") {
        if let Ok(out) = cmd_c(wpctl)
            .args(["get-volume", "@DEFAULT_AUDIO_SINK@"])
            .stderr(Stdio::null())
            .output()
        {
            let txt = String::from_utf8_lossy(&out.stdout);
            let muted = txt.contains("[MUTED]");
            for tok in txt.split_whitespace() {
                if tok
                    .bytes()
                    .next()
                    .map(|b| b.is_ascii_digit())
                    .unwrap_or(false)
                {
                    if let Ok(f) = tok.parse::<f64>() {
                        return (((f * 100.0).round() as i32).clamp(0, 100), muted);
                    }
                }
            }
        }
    }
    if let Some(pactl) = which_bin("pactl") {
        if let (Ok(v_out), Ok(m_out)) = (
            cmd_c(&pactl)
                .args(["get-sink-volume", "@DEFAULT_SINK@"])
                .stderr(Stdio::null())
                .output(),
            cmd_c(&pactl)
                .args(["get-sink-mute", "@DEFAULT_SINK@"])
                .stderr(Stdio::null())
                .output(),
        ) {
            let v_txt = String::from_utf8_lossy(&v_out.stdout);
            let m_txt = String::from_utf8_lossy(&m_out.stdout);
            let muted = m_txt.to_lowercase().contains("yes");
            for tok in v_txt.split(|c: char| !c.is_ascii_digit() && c != '%') {
                if let Some(num) = tok.strip_suffix('%') {
                    if let Ok(pct) = num.parse::<i32>() {
                        return (pct.clamp(0, 100), muted);
                    }
                }
            }
        }
    }
    if let Some(amixer) = which_bin("amixer") {
        if let Ok(out) = cmd_c(amixer)
            .args(["get", "Master"])
            .stderr(Stdio::null())
            .output()
        {
            let txt = String::from_utf8_lossy(&out.stdout);
            let muted = txt.contains("[off]");
            if let Some(lb) = txt.find('[') {
                let rest = &txt[lb + 1..];
                if let Some(p_idx) = rest.find("%]") {
                    if let Ok(pct) = rest[..p_idx].parse::<i32>() {
                        return (pct.clamp(0, 100), muted);
                    }
                }
            }
        }
    }
    (75, false)
}

pub fn get_system_mic_volume() -> (i32, bool) {
    if let Some(wpctl) = which_bin("wpctl") {
        if let Ok(out) = cmd_c(wpctl)
            .args(["get-volume", "@DEFAULT_AUDIO_SOURCE@"])
            .stderr(Stdio::null())
            .output()
        {
            let txt = String::from_utf8_lossy(&out.stdout);
            let muted = txt.contains("[MUTED]");
            for tok in txt.split_whitespace() {
                if tok
                    .bytes()
                    .next()
                    .map(|b| b.is_ascii_digit())
                    .unwrap_or(false)
                {
                    if let Ok(f) = tok.parse::<f64>() {
                        return (((f * 100.0).round() as i32).clamp(0, 100), muted);
                    }
                }
            }
        }
    }
    if let Some(pactl) = which_bin("pactl") {
        if let (Ok(v_out), Ok(m_out)) = (
            cmd_c(&pactl)
                .args(["get-source-volume", "@DEFAULT_SOURCE@"])
                .stderr(Stdio::null())
                .output(),
            cmd_c(&pactl)
                .args(["get-source-mute", "@DEFAULT_SOURCE@"])
                .stderr(Stdio::null())
                .output(),
        ) {
            let v_txt = String::from_utf8_lossy(&v_out.stdout);
            let m_txt = String::from_utf8_lossy(&m_out.stdout);
            let muted = m_txt.to_lowercase().contains("yes");
            for tok in v_txt.split(|c: char| !c.is_ascii_digit() && c != '%') {
                if let Some(num) = tok.strip_suffix('%') {
                    if let Ok(pct) = num.parse::<i32>() {
                        return (pct.clamp(0, 100), muted);
                    }
                }
            }
        }
    }
    (75, false)
}

pub fn parse_pactl_devices_json(raw: &str, default_name: &str, is_input: bool) -> Vec<Value> {
    let Ok(arr) = serde_json::from_str::<Vec<Value>>(raw) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for item in arr {
        let Some(obj) = item.as_object() else {
            continue;
        };
        let name = obj
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim();
        if name.is_empty() {
            continue;
        }
        if is_input && name.ends_with(".monitor") {
            continue;
        }
        let desc = obj
            .get("description")
            .and_then(|v| v.as_str())
            .unwrap_or(name)
            .trim();
        let muted = obj.get("mute").and_then(|v| v.as_bool()).unwrap_or(false);
        let mut vol_pct = 100i32;
        if let Some(vol_map) = obj.get("volume").and_then(|v| v.as_object()) {
            for (_ch, cv) in vol_map {
                if let Some(vp) = cv.get("value_percent").and_then(|v| v.as_str()) {
                    if let Ok(p) = vp.trim_end_matches('%').trim().parse::<i32>() {
                        vol_pct = p.clamp(0, 150);
                        break;
                    }
                }
            }
        }
        let active = !default_name.is_empty() && name == default_name;
        out.push(json!({
            "name": name,
            "desc": desc,
            "active": active,
            "volPct": vol_pct,
            "muted": muted,
        }));
    }
    out.sort_by(|a, b| {
        let aa = a.get("active").and_then(|v| v.as_bool()).unwrap_or(false);
        let ba = b.get("active").and_then(|v| v.as_bool()).unwrap_or(false);
        ba.cmp(&aa).then_with(|| {
            let ad = a.get("desc").and_then(|v| v.as_str()).unwrap_or("");
            let bd = b.get("desc").and_then(|v| v.as_str()).unwrap_or("");
            ad.cmp(bd)
        })
    });
    out
}

pub fn parse_pactl_devices_text(raw: &str, default_name: &str, is_input: bool) -> Vec<Value> {
    let mut out = Vec::new();
    let mut cur_name = String::new();
    let mut cur_desc = String::new();
    let mut cur_muted = false;
    let mut cur_vol = 100i32;

    let flush =
        |out: &mut Vec<Value>, name: &mut String, desc: &mut String, muted: bool, vol: i32| {
            let nm = name.trim();
            if !nm.is_empty() && !(is_input && nm.ends_with(".monitor")) {
                let d = if desc.trim().is_empty() {
                    nm
                } else {
                    desc.trim()
                };
                out.push(json!({
                    "name": nm,
                    "desc": d,
                    "active": !default_name.is_empty() && nm == default_name,
                    "volPct": vol,
                    "muted": muted,
                }));
            }
            name.clear();
            desc.clear();
        };

    for line in raw.lines() {
        let tr = line.trim();
        if tr.starts_with("Sink #") || tr.starts_with("Source #") {
            flush(&mut out, &mut cur_name, &mut cur_desc, cur_muted, cur_vol);
            cur_muted = false;
            cur_vol = 100;
        } else if let Some(rest) = tr.strip_prefix("Name:") {
            cur_name = rest.trim().to_string();
        } else if let Some(rest) = tr.strip_prefix("Description:") {
            cur_desc = rest.trim().to_string();
        } else if let Some(rest) = tr.strip_prefix("Mute:") {
            cur_muted = rest.trim().eq_ignore_ascii_case("yes");
        } else if tr.starts_with("Volume:") {
            for tok in tr.split(|c: char| !c.is_ascii_digit() && c != '%') {
                if let Some(num) = tok.strip_suffix('%') {
                    if let Ok(p) = num.parse::<i32>() {
                        cur_vol = p.clamp(0, 150);
                        break;
                    }
                }
            }
        }
    }
    flush(&mut out, &mut cur_name, &mut cur_desc, cur_muted, cur_vol);
    out.sort_by(|a, b| {
        let aa = a.get("active").and_then(|v| v.as_bool()).unwrap_or(false);
        let ba = b.get("active").and_then(|v| v.as_bool()).unwrap_or(false);
        ba.cmp(&aa)
    });
    out
}

pub fn collect_audio_devices() -> (Vec<Value>, Vec<Value>, i32, bool) {
    let (mic_pct, mic_muted) = get_system_mic_volume();
    let Some(pactl) = which_bin("pactl") else {
        return (Vec::new(), Vec::new(), mic_pct, mic_muted);
    };
    let def_sink = cmd_c(&pactl)
        .args(["get-default-sink"])
        .stderr(Stdio::null())
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default();
    let def_source = cmd_c(&pactl)
        .args(["get-default-source"])
        .stderr(Stdio::null())
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default();

    let outputs = cmd_c(&pactl)
        .args(["-f", "json", "list", "sinks"])
        .stderr(Stdio::null())
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| parse_pactl_devices_json(&String::from_utf8_lossy(&o.stdout), &def_sink, false))
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| {
            cmd_c(&pactl)
                .args(["list", "sinks"])
                .stderr(Stdio::null())
                .output()
                .ok()
                .map(|o| {
                    parse_pactl_devices_text(&String::from_utf8_lossy(&o.stdout), &def_sink, false)
                })
                .unwrap_or_default()
        });

    let inputs = cmd_c(&pactl)
        .args(["-f", "json", "list", "sources"])
        .stderr(Stdio::null())
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| parse_pactl_devices_json(&String::from_utf8_lossy(&o.stdout), &def_source, true))
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| {
            cmd_c(&pactl)
                .args(["list", "sources"])
                .stderr(Stdio::null())
                .output()
                .ok()
                .map(|o| {
                    parse_pactl_devices_text(&String::from_utf8_lossy(&o.stdout), &def_source, true)
                })
                .unwrap_or_default()
        });

    (outputs, inputs, mic_pct, mic_muted)
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum ExternalBrightness {
    Plasma,
    Ddc,
}

// A connected monitor or an installed ddcutil alone doesn't imply VCP 10.
fn ddc_luminance(output: &str) -> Option<(i32, i32)> {
    output.lines().find_map(|line| {
        let fields: Vec<_> = line.split_whitespace().collect();
        let ["VCP", "10", "C", current, maximum] = fields.as_slice() else { return None };
        let (cur, max) = (current.parse::<i32>().ok()?, maximum.parse::<i32>().ok()?);
        if max <= 0 || !(0..=max).contains(&cur) { return None; }
        Some(((cur as f64 * 100.0 / max as f64).round() as i32, max))
    })
}

#[test]
fn ddc_requires_a_real_luminance_control() {
    assert_eq!(ddc_luminance("VCP 10 C 50 200"), Some((25, 200)));
    for invalid in ["VCP 10 C 0 0", "VCP 10 C 101 100", "VCP 12 C 70 100", "VCP 10 ERR"] {
        assert!(ddc_luminance(invalid).is_none());
    }
}

pub fn read_sysfs_backlight() -> Option<(i32, i32)> {
    let rd = fs::read_dir("/sys/class/backlight").ok()?;
    for entry in rd.flatten() {
        let p = entry.path();
        let cur: i32 = fs::read_to_string(p.join("brightness"))
            .ok()?
            .trim()
            .parse()
            .ok()?;
        let max_b: i32 = fs::read_to_string(p.join("max_brightness"))
            .ok()?
            .trim()
            .parse()
            .ok()?;
        if max_b > 0 {
            let pct = (((cur as f64) / (max_b as f64)) * 100.0).round() as i32;
            return Some((pct.clamp(5, 100), max_b));
        }
    }
    None
}

#[derive(PartialEq, Eq, Clone, Copy)]
enum ControlWrite {
    Volume,
    Brightness,
    Microphone,
    Toggle,
}

type WriteJob = (ControlWrite, Box<dyn FnOnce() + Send>);

#[derive(Default)]
struct ControlWrites {
    running: bool,
    jobs: std::collections::VecDeque<WriteJob>,
}

// A burst owns one worker. Keep discrete mute operations in order and replace
// adjacent slider writes with the last requested value.
fn queue_control_write(kind: ControlWrite, write: impl FnOnce() + Send + 'static) {
    static QUEUE: OnceLock<Mutex<ControlWrites>> = OnceLock::new();
    let queue = QUEUE.get_or_init(Mutex::default);
    let mut state = queue.state_guard();
    if kind != ControlWrite::Toggle && state.jobs.back().is_some_and(|job| job.0 == kind) {
        state.jobs.pop_back();
    }
    state.jobs.push_back((kind, Box::new(write)));
    if state.running {
        return;
    }
    state.running = true;
    drop(state);
    thread::spawn(move || loop {
        let job = {
            let mut state = queue.state_guard();
            match state.jobs.pop_front() {
                Some(job) => job,
                None => {
                    state.running = false;
                    return;
                }
            }
        };
        (job.1)();
        thread::sleep(Duration::from_millis(30));
    });
}

pub fn query_power_profile() -> String {
    match unsafe { qt_power_profile() } {
        1 => return "power-saver".into(),
        2 => return "balanced".into(),
        3 => return "performance".into(),
        _ => {}
    }
    if let Some(pctl) = which_bin("powerprofilesctl") {
        if let Ok(out) = cmd_c(pctl).arg("get").stderr(Stdio::null()).output() {
            let s = String::from_utf8_lossy(&out.stdout).trim().to_lowercase();
            if matches!(s.as_str(), "power-saver" | "balanced" | "performance") {
                return s;
            }
        }
    }
    if let Some(tuned) = which_bin("tuned-adm") {
        if let Ok(out) = cmd_c(tuned).arg("active").stderr(Stdio::null()).output() {
            let s = String::from_utf8_lossy(&out.stdout).to_lowercase();
            if s.contains("powersave") || s.contains("battery") {
                return "power-saver".to_string();
            }
            if s.contains("performance") || s.contains("latency") || s.contains("throughput") {
                return "performance".to_string();
            }
        }
    }
    if let Ok(acpi) = fs::read_to_string("/sys/firmware/acpi/platform_profile") {
        let tr = acpi.trim().to_lowercase();
        if tr.contains("low-power") || tr.contains("quiet") || tr == "power-saver" {
            return "power-saver".to_string();
        }
        if tr.contains("performance") {
            return "performance".to_string();
        }
    }
    if let Ok(epp) =
        fs::read_to_string("/sys/devices/system/cpu/cpu0/cpufreq/energy_performance_preference")
    {
        let tr = epp.trim().to_lowercase();
        if tr == "power" {
            return "power-saver".to_string();
        }
        if tr == "performance" {
            return "performance".to_string();
        }
    }
    "balanced".to_string()
}

pub fn apply_power_profile(profile: &str) {
    if let Some(pctl) = which_bin("powerprofilesctl") {
        if cmd_c(pctl)
            .args(["set", profile])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
        {
            return;
        }
    }
    if let Some(tuned) = which_bin("tuned-adm") {
        let tp = match profile {
            "power-saver" => "powersave",
            "performance" => "throughput-performance",
            _ => "balanced",
        };
        let _ = cmd_c(tuned)
            .args(["profile", tp])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
}

impl DynaisEngine {
    // --- System Hardware Controls & Power Actions ---
    pub(super) fn power_action(&self, action: &str) {
        stop_qt_timer(TIMER_CC_LEAVE);
        self.on_collapse_timeout();
        match action {
            "lock" | "suspend" | "poweroff" | "reboot" => {
                let action = action.to_owned();
                thread::spawn(move || crate::desktop_actions::power(&action));
            }
            "logout" => {
                let de = self.current_desktop.clone();
                thread::spawn(move || crate::desktop_actions::logout(&de));
            }
            _ => {}
        }
    }

    pub(super) fn set_system_volume(&self, pct: i32) {
        let p = pct.clamp(0, 100);
        {
            let mut st = self.state.state_guard();
            st.vol_pct = p;
            st.ignoring_vol_watch = true;
        }
        self.emit_groups(SIG_SYSTEM, 0);
        arm_qt_timer(TIMER_IGNORE_VOL, 400, true);

        queue_control_write(ControlWrite::Volume, move || {
            if let Some(wpctl) = which_bin("wpctl") {
                let _ = Command::new(wpctl)
                    .args(["set-volume", "@DEFAULT_AUDIO_SINK@", &format!("{}%", p)])
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status();
            } else if let Some(pactl) = which_bin("pactl") {
                let _ = Command::new(pactl)
                    .args(["set-sink-volume", "@DEFAULT_SINK@", &format!("{}%", p)])
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status();
            } else if let Some(amixer) = which_bin("amixer") {
                let _ = Command::new(amixer)
                    .args(["set", "Master", &format!("{}%", p)])
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status();
            }
        });
    }

    pub(super) fn toggle_mute(&self) {
        {
            let mut st = self.state.state_guard();
            st.ignoring_vol_watch = true;
            st.vol_muted = !st.vol_muted;
        }
        self.emit_groups(SIG_SYSTEM, 0);
        arm_qt_timer(TIMER_IGNORE_VOL, 400, true);

        queue_control_write(ControlWrite::Toggle, move || {
            if let Some(wpctl) = which_bin("wpctl") {
                let _ = Command::new(wpctl)
                    .args(["set-mute", "@DEFAULT_AUDIO_SINK@", "toggle"])
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status();
            } else if let Some(pactl) = which_bin("pactl") {
                let _ = Command::new(pactl)
                    .args(["set-sink-mute", "@DEFAULT_SINK@", "toggle"])
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status();
            } else if let Some(amixer) = which_bin("amixer") {
                let _ = Command::new(amixer)
                    .args(["set", "Master", "toggle"])
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status();
            }
        });
    }

    pub(super) fn set_system_brightness(&self, pct: i32) {
        let p = pct.clamp(5, 100);
        let (raw_val, external) = {
            let mut st = self.state.state_guard();
            if !st.controls_hardware().has_backlight { return; }
            st.bri_pct = p;
            st.ignoring_bri_watch = true;
            ((((p as f64) / 100.0) * (st.bri_max as f64)).round() as i32, st.external_brightness)
        };
        self.emit_groups(SIG_SYSTEM, 0);
        arm_qt_timer(TIMER_IGNORE_BRI, 400, true);

        let desktop = self.current_desktop.clone();
        queue_control_write(ControlWrite::Brightness, move || {
            if external == Some(ExternalBrightness::Ddc) {
                if let Some(tool) = which_bin("ddcutil") {
                    let _ = limited_output(&tool, &["setvcp", "10", &raw_val.to_string()], Duration::from_secs(2), 2048);
                }
                return;
            }
            if (external == Some(ExternalBrightness::Plasma) || desktop.contains("kde") || desktop.contains("plasma"))
                && unsafe { qt_set_brightness(true, raw_val) }
            {
                return;
            }
            if (desktop.contains("gnome")
                || desktop.contains("ubuntu")
                || desktop.contains("budgie"))
                && unsafe { qt_set_brightness(false, p) }
            {
                return;
            }
            if let Some(bctl) = which_bin("brightnessctl") {
                let _ = Command::new(bctl)
                    .args(["set", &format!("{}%", p)])
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status();
            } else if let Some(light) = which_bin("light") {
                let _ = Command::new(light)
                    .args(["-S", &p.to_string()])
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status();
            }
        });
    }

    pub(super) fn set_osd_slider_value(&self, pct: i32) {
        let (kind, timeout_ms, use_popup, need_unmute) = {
            let mut st = self.state.state_guard();
            let icon = st.slider_icon.clone();
            let timeout = st.cfg.slider_timeout_ms.max(600);
            let popup = st.osd_popup_active;
            if icon == "brightness" {
                let p = pct.clamp(5, 100);
                st.slider_pct = p;
                st.slider_text = format!("{}%", p);
                ("brightness", timeout, popup, false)
            } else if matches!(icon.as_str(), "volume" | "volume-low" | "mute") {
                let p = pct.clamp(0, 100);
                let unmute = st.vol_muted && p > 0;
                if unmute {
                    st.vol_muted = false;
                }
                st.slider_pct = p;
                st.slider_text = format!("{}%", p);
                st.slider_icon = if p == 0 {
                    "mute".into()
                } else if p < 40 {
                    "volume-low".into()
                } else {
                    "volume".into()
                };
                ("volume", timeout, popup, unmute)
            } else {
                ("", 0, false, false)
            }
        };

        if kind.is_empty() {
            return;
        }
        if use_popup {
            arm_qt_timer(TIMER_OSD_HIDE, timeout_ms, true);
        } else {
            arm_qt_timer(TIMER_COLLAPSE, timeout_ms, true);
        }
        self.emit_groups(SIG_STATE, 0);

        if kind == "brightness" {
            self.set_system_brightness(pct.clamp(5, 100));
        } else if kind == "volume" {
            if need_unmute {
                queue_control_write(ControlWrite::Toggle, move || {
                    if let Some(wpctl) = which_bin("wpctl") {
                        let _ = Command::new(wpctl)
                            .args(["set-mute", "@DEFAULT_AUDIO_SINK@", "0"])
                            .stdout(Stdio::null())
                            .stderr(Stdio::null())
                            .status();
                    } else if let Some(pactl) = which_bin("pactl") {
                        let _ = Command::new(pactl)
                            .args(["set-sink-mute", "@DEFAULT_SINK@", "0"])
                            .stdout(Stdio::null())
                            .stderr(Stdio::null())
                            .status();
                    }
                });
            }
            self.set_system_volume(pct.clamp(0, 100));
        }
    }
}

impl DynaisEngine {
    pub(super) fn toggle_dark_theme(&self) {
        let dark = {
            let mut st = self.state.state_guard();
            st.dark_theme = !st.dark_theme;
            st.dark_theme
        };
        self.emit_groups(SIG_SYSTEM, 0);
        if let Some(p_bin) = which_bin("plasma-apply-colorscheme") {
            let _ = Command::new(p_bin)
                .arg(if dark { "BreezeDark" } else { "BreezeLight" })
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn_background();
        } else if let Some(gs) = which_bin("gsettings") {
            let _ = Command::new(gs)
                .args([
                    "set",
                    "org.gnome.desktop.interface",
                    "color-scheme",
                    if dark { "prefer-dark" } else { "default" },
                ])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn_background();
        }
    }
}

impl DynaisEngine {
    pub(super) fn toggle_nightlight(self: &Arc<Self>) {
        let (on, generation) = {
            let mut st = self.state.state_guard();
            st.nightlight_on = !st.nightlight_on;
            st.nightlight_generation = st.nightlight_generation.wrapping_add(1);
            (st.nightlight_on, st.nightlight_generation)
        };
        self.emit_groups(SIG_SYSTEM, 0);
        let de = self.current_desktop.clone();
        let eng = self.clone();
        thread::spawn(move || {
            if (de.contains("kde") || de.contains("plasma"))
                && (which_bin("kwriteconfig6").is_some() || which_bin("kwriteconfig5").is_some())
            {
                static WRITE: Mutex<()> = Mutex::new(());
                let _write = WRITE.state_guard();
                if eng.state.state_guard().nightlight_generation != generation {
                    return;
                }
                if !crate::desktop_actions::set_night_light(on) {
                    let actual = crate::desktop_actions::read_night_light().unwrap_or(!on);
                    let mut st = eng.state.state_guard();
                    if st.nightlight_generation == generation {
                        st.nightlight_on = actual;
                        drop(st);
                        eng.emit_groups(SIG_SYSTEM, 0);
                    }
                }
                return;
            }
            if de.contains("gnome")
                || de.contains("cosmic")
                || de.contains("budgie")
                || de.contains("unity")
            {
                if let Some(gs) = which_bin("gsettings") {
                    let _ = Command::new(gs)
                        .args([
                            "set",
                            "org.gnome.settings-daemon.plugins.color",
                            "night-light-enabled",
                            if on { "true" } else { "false" },
                        ])
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .status();
                    return;
                }
            }
            if de.contains("cinnamon") {
                if let Some(gs) = which_bin("gsettings") {
                    let _ = Command::new(gs)
                        .args([
                            "set",
                            "org.cinnamon.settings-daemon.plugins.color",
                            "night-light-enabled",
                            if on { "true" } else { "false" },
                        ])
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .status();
                    return;
                }
            }
            if let Some(wls) = which_bin("wlsunset") {
                if on {
                    let _ = Command::new(wls)
                        .args(["-t", "4000", "-T", "4001"])
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .spawn_background();
                } else {
                    let _ = Command::new("pkill").args(["-x", "wlsunset"]).status();
                }
            } else if let Some(gstep) = which_bin("gammastep") {
                let _ = Command::new(gstep)
                    .args(if on { &["-O", "4000"][..] } else { &["-x"][..] })
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status();
            } else if let Some(rshift) = which_bin("redshift") {
                let _ = Command::new(rshift)
                    .args(if on { &["-O", "4000"][..] } else { &["-x"][..] })
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status();
            } else if let Some(hs) = which_bin("hyprsunset") {
                if on {
                    let _ = Command::new(hs)
                        .args(["-t", "4000"])
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .spawn_background();
                } else {
                    let _ = Command::new("pkill").args(["-x", "hyprsunset"]).status();
                }
            }
        });
    }

    pub(super) fn toggle_airplane(&self) {
        let on = {
            let mut st = self.state.state_guard();
            st.airplane_on = !st.airplane_on;
            st.wifi_on = st.adapters.wifi && !st.airplane_on;
            st.bt_on = st.bt_present && !st.airplane_on;
            st.airplane_on
        };
        self.emit_groups(SIG_SYSTEM, 0);
        thread::spawn(move || {
            if on {
                if let Some(nmcli) = which_bin("nmcli") {
                    let _ = Command::new(nmcli).args(["radio", "all", "off"]).status();
                }
                if let Some(rfkill) = which_bin("rfkill") {
                    let _ = Command::new(rfkill).args(["block", "all"]).status();
                }
            } else {
                if let Some(rfkill) = which_bin("rfkill") {
                    let _ = Command::new(rfkill).args(["unblock", "all"]).status();
                }
                if let Some(nmcli) = which_bin("nmcli") {
                    let _ = Command::new(nmcli).args(["radio", "all", "on"]).status();
                }
            }
        });
    }

    pub(super) fn toggle_dnd(self: &Arc<Self>) {
        let target = {
            let mut st = self.state.state_guard();
            st.dnd_until = None;
            st.dnd_remaining_min = 0;
            !st.dnd_on
        };
        self.set_dnd_enabled(target);
    }

    pub(super) fn set_dnd_timer(self: &Arc<Self>, minutes: i32) {
        {
            let mut st = self.state.state_guard();
            if minutes > 0 {
                st.dnd_until = Some(Instant::now() + Duration::from_secs(minutes as u64 * 60));
                st.dnd_remaining_min = minutes;
            } else {
                st.dnd_until = None;
                st.dnd_remaining_min = 0;
            }
        }
        self.set_dnd_enabled(true);
    }

    pub(super) fn set_dnd_glow_effect(self: &Arc<Self>, effect: &str) {
        let valid = matches!(
            effect,
            "breathe_inner"
                | "breathe_edge"
                | "orbit"
                | "wave_inner"
                | "shimmer_inner"
                | "shimmer_edge"
                | "none"
        );
        if !valid {
            return;
        }
        let preview = {
            let mut st = self.state.state_guard();
            st.cfg.dnd_glow_effect = effect.to_string();
            persist(&st.cfg, |cfg| {
                let _ = save_config(cfg);
            });
            if effect != "none" {
                st.dnd_glow_color1 = st.cfg.active_palette()[1].to_owned();
                st.dnd_glow_color2 = "#f38ba8".to_string();
                true
            } else {
                false
            }
        };
        if preview {
            self.emit_groups(SIG_CONFIG | SIG_STATE | SIG_DND_GLOW, 0);
        } else {
            self.emit_groups(SIG_CONFIG, 0);
        }
    }

    pub(super) fn preview_dnd_glow(&self) {
        {
            let mut st = self.state.state_guard();
            st.dnd_glow_color1 = st.cfg.active_palette()[1].to_owned();
            st.dnd_glow_color2 = "#f38ba8".to_string();
        }
        self.emit_groups(SIG_STATE | SIG_DND_GLOW, 0);
    }

    pub(super) fn set_dnd_enabled(self: &Arc<Self>, on: bool) {
        {
            let mut st = self.state.state_guard();
            st.dnd_on = on;
            if !on {
                st.dnd_until = None;
                st.dnd_remaining_min = 0;
            }
            crate::session::dnd(on);
        }
        self.emit_groups(SIG_SYSTEM, 0);
    }

    pub fn refresh_audio_devices(self: &Arc<Self>) {
        {
            let mut st = self.state.state_guard();
            st.audio_scanning = true;
        }
        self.emit_groups(SIG_AUDIO_DEVICES, 0);
        let eng = Arc::clone(self);
        thread::spawn(move || {
            let (outputs, inputs, mic_pct, mic_muted) = collect_audio_devices();
            let (vol_pct, vol_muted) = get_system_volume();
            {
                let mut st = eng.state.state_guard();
                st.audio_outputs = if st.mode == "control_center" {
                    outputs
                } else {
                    Vec::new()
                };
                st.audio_inputs = if st.mode == "control_center" {
                    inputs
                } else {
                    Vec::new()
                };
                st.mic_pct = mic_pct;
                st.mic_muted = mic_muted;
                st.vol_pct = vol_pct;
                st.vol_muted = vol_muted;
                st.audio_scanning = false;
            }
            eng.emit_groups(SIG_AUDIO_DEVICES | SIG_SYSTEM, 0);
        });
    }

    pub(super) fn set_default_audio_output(self: &Arc<Self>, name: &str) {
        let sink = name.trim().to_string();
        if sink.is_empty() {
            return;
        }
        let eng = Arc::clone(self);
        thread::spawn(move || {
            if let Some(pactl) = which_bin("pactl") {
                let _ = cmd_c(&pactl)
                    .args(["set-default-sink", &sink])
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status();
                // Move all active playback streams to the newly selected output
                if let Ok(out) = cmd_c(&pactl)
                    .args(["list", "short", "sink-inputs"])
                    .stderr(Stdio::null())
                    .output()
                {
                    let txt = String::from_utf8_lossy(&out.stdout);
                    for line in txt.lines() {
                        if let Some(id) = line.split_whitespace().next() {
                            if id.chars().all(|c| c.is_ascii_digit()) {
                                let _ = cmd_c(&pactl)
                                    .args(["move-sink-input", id, &sink])
                                    .stdout(Stdio::null())
                                    .stderr(Stdio::null())
                                    .status();
                            }
                        }
                    }
                }
            }
            eng.refresh_audio_devices();
        });
    }

    pub(super) fn set_default_audio_input(self: &Arc<Self>, name: &str) {
        let source = name.trim().to_string();
        if source.is_empty() {
            return;
        }
        let eng = Arc::clone(self);
        thread::spawn(move || {
            if let Some(pactl) = which_bin("pactl") {
                let _ = cmd_c(&pactl)
                    .args(["set-default-source", &source])
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status();
                // Move all active recording streams to the newly selected input
                if let Ok(out) = cmd_c(&pactl)
                    .args(["list", "short", "source-outputs"])
                    .stderr(Stdio::null())
                    .output()
                {
                    let txt = String::from_utf8_lossy(&out.stdout);
                    for line in txt.lines() {
                        if let Some(id) = line.split_whitespace().next() {
                            if id.chars().all(|c| c.is_ascii_digit()) {
                                let _ = cmd_c(&pactl)
                                    .args(["move-source-output", id, &source])
                                    .stdout(Stdio::null())
                                    .stderr(Stdio::null())
                                    .status();
                            }
                        }
                    }
                }
            }
            eng.refresh_audio_devices();
        });
    }

    pub(super) fn set_mic_volume(&self, pct: i32) {
        let p = pct.clamp(0, 100);
        {
            let mut st = self.state.state_guard();
            st.mic_pct = p;
            if p > 0 {
                st.mic_muted = false;
            }
        }
        self.emit_groups(SIG_AUDIO_DEVICES, 0);
        queue_control_write(ControlWrite::Microphone, move || {
            if let Some(wpctl) = which_bin("wpctl") {
                let _ = cmd_c(&wpctl)
                    .args(["set-mute", "@DEFAULT_AUDIO_SOURCE@", "0"])
                    .status();
                let _ = cmd_c(&wpctl)
                    .args(["set-volume", "@DEFAULT_AUDIO_SOURCE@", &format!("{}%", p)])
                    .status();
            } else if let Some(pactl) = which_bin("pactl") {
                let _ = cmd_c(&pactl)
                    .args(["set-source-mute", "@DEFAULT_SOURCE@", "0"])
                    .status();
                let _ = cmd_c(&pactl)
                    .args(["set-source-volume", "@DEFAULT_SOURCE@", &format!("{}%", p)])
                    .status();
            }
        });
    }

    pub(super) fn toggle_mic_mute(&self) {
        let (muted,play) = {
            let mut st = self.state.state_guard();
            st.mic_muted = !st.mic_muted;
            (st.mic_muted,st.tools.mic() && !st.dnd_on && !st.vol_muted)
        };
        self.emit_groups(SIG_AUDIO_DEVICES, 0);
        queue_control_write(ControlWrite::Toggle, move || {
            let result=if let Some(wpctl) = which_bin("wpctl") {
                cmd_c(&wpctl)
                    .args([
                        "set-mute",
                        "@DEFAULT_AUDIO_SOURCE@",
                        if muted { "1" } else { "0" },
                    ])
                    .status()
            } else if let Some(pactl) = which_bin("pactl") {
                cmd_c(&pactl)
                    .args([
                        "set-source-mute",
                        "@DEFAULT_SOURCE@",
                        if muted { "1" } else { "0" },
                    ])
                    .status()
            }else{return;};
            if play && result.is_ok_and(|s|s.success()){tools::effect(if muted{410.}else{720.});}
        });
    }

    pub fn refresh_system_controls(self: &Arc<Self>) {
        // A hidden island has no use for desktop actions or shortcut icons.
        // Avoid catalog construction entirely until first use.
        let entries = {
            let st = self.state.state_guard();
            (st.mode == "control_center" && !st.shortcuts_ready)
                .then(|| (st.shortcuts_raw.clone(), st.cfg.language.clone()))
        };
        if let Some((entries, lang)) = entries {
            let eng = self.clone();
            DESKTOP.run(move || {
                let values = DynaisState::shortcut_values(&entries, &lang);
                let mut st = eng.state.state_guard();
                if !st.shortcuts_ready && st.shortcuts_raw == entries && st.cfg.language == lang {
                    st.shortcuts_ready = true;
                    st.shortcuts_val = values;
                    drop(st);
                    eng.emit_groups(SIG_SHORTCUTS, 0);
                }
            });
        }
        let wired_revision = {
            let mut st = self.state.state_guard();
            if st.sys_refresh_busy {
                return;
            }
            st.sys_refresh_busy = true;
            st.wired_revision
        };
        let eng = Arc::clone(self);
        thread::spawn(move || {
            let (vol, muted) = get_system_volume();

            let mut cur_b = 0i32;
            let mut max_b = 0i32;
            let internal = dynais_core::hardware::hardware().has_backlight;
            let mut external = None;
            let mut bri_opt = None;
            if unsafe { qt_kde_get_brightness(&mut cur_b, &mut max_b) } && max_b > 0 && (0..=max_b).contains(&cur_b) {
                let pct = (((cur_b as f64) / (max_b as f64)) * 100.0).round() as i32;
                bri_opt = Some((pct.clamp(5, 100), max_b));
                if !internal { external = Some(ExternalBrightness::Plasma); }
            } else if !internal {
                if let Some(tool) = which_bin("ddcutil") {
                    bri_opt = limited_output(&tool, &["getvcp", "10", "--terse"], Duration::from_millis(1500), 2048)
                        .ok().and_then(|out| ddc_luminance(&String::from_utf8_lossy(&out)));
                    if bri_opt.is_some() { external = Some(ExternalBrightness::Ddc); }
                }
            } else if let Some((pct, mx)) = read_sysfs_backlight() {
                bri_opt = Some((pct, mx));
            } else if let Some(bctl) = which_bin("brightnessctl") {
                if let (Ok(g_out), Ok(m_out)) = (
                    Command::new(&bctl).arg("g").stderr(Stdio::null()).output(),
                    Command::new(&bctl).arg("m").stderr(Stdio::null()).output(),
                ) {
                    if let (Ok(c), Ok(m)) = (
                        String::from_utf8_lossy(&g_out.stdout).trim().parse::<i32>(),
                        String::from_utf8_lossy(&m_out.stdout).trim().parse::<i32>(),
                    ) {
                        if m > 0 {
                            bri_opt = Some(((((c as f64) / (m as f64)) * 100.0).round() as i32, m));
                        }
                    }
                }
            }

            let snapshot = crate::network::Snapshot::read();
            let adapters = snapshot
                .as_ref()
                .map(|s| s.adapters())
                .unwrap_or_else(crate::network::Adapters::read);
            let (wifi_on, wifi_ssid, wifi_sig) = snapshot
                .as_ref()
                .map(|s| (s.radio, s.ssid.clone(), s.strength))
                .unwrap_or_else(query_wifi_status);
            let bt_radio = crate::network::radio_state("bluetooth");
            let bt_present = bt_radio.is_some()
                || fs::read_dir("/sys/class/bluetooth").is_ok_and(|mut entries| {
                    entries.any(|e| {
                        e.is_ok_and(|e| e.file_name().to_string_lossy().starts_with("hci"))
                    })
                });
            let bt_on = bt_present && bt_radio.unwrap_or(true);
            let wifi_on = wifi_on && adapters.wifi;
            let (bt_cnt, bt_name, bt_bat) = if bt_on {
                let devs = Self::collect_bluez_devices();
                summarize_bt_connected(&devs)
            } else {
                (0, String::new(), -1)
            };

            let mut hotspot_on = snapshot.as_ref().is_some_and(|s| s.hotspot);
            if let Some(nmcli) = snapshot.is_none().then(|| which_bin("nmcli")).flatten() {
                if let Ok(out) = cmd_c(nmcli)
                    .args(["-t", "-f", "NAME", "connection", "show", "--active"])
                    .stderr(Stdio::null())
                    .output()
                {
                    hotspot_on = String::from_utf8_lossy(&out.stdout)
                        .lines()
                        .any(|l| l.trim().eq_ignore_ascii_case("hotspot"));
                }
            }

            let pwr_prof = if dynais_core::hardware::hardware().has_power_profiles {
                query_power_profile()
            } else {
                "balanced".into()
            };
            let battery = crate::proc_monitor::read_battery_power_state().unwrap_or((100, false));

            let mut mask = SIG_SYSTEM;
            {
                let mut st = eng.state.state_guard();
                if st.external_brightness != external {
                    st.external_brightness = external;
                    mask |= SIG_CC_LAYOUT;
                }
                st.vol_pct = vol;
                st.vol_muted = muted;
                if let Some((bp, bm)) = bri_opt {
                    st.bri_pct = bp;
                    st.bri_max = bm;
                }
                st.airplane_on = (adapters.wifi || bt_present) && !wifi_on && !bt_on;
                // Slow desktop queries can outlive a newer Connect/Disconnect.
                if !st.wired_busy && st.wired_revision == wired_revision {
                    st.adapters = adapters;
                } else {
                    st.adapters.wifi = adapters.wifi;
                }
                st.bt_present = bt_present;
                st.wifi_on = wifi_on;
                st.wifi_ssid = wifi_ssid;
                st.wifi_signal_pct = wifi_sig;
                st.bt_on = bt_on;
                st.bt_connected_count = bt_cnt;
                st.bt_connected_name = bt_name;
                st.bt_battery_pct = bt_bat;
                st.hotspot_on = hotspot_on;
                st.power_profile = pwr_prof;
                (st.bat_pct, st.bat_charging) = battery;
                st.sys_refresh_busy = false;
            }
            eng.emit_groups(mask, 0);
        });
    }

    pub(super) fn check_timed_toggles(self: &Arc<Self>) {
        let now = Instant::now();
        let (disable_dnd, disable_caf, changed) = {
            let mut st = self.state.state_guard();
            let mut dnd_off = false;
            let mut caf_off = false;
            let mut dirty = false;

            if st.dnd_on {
                if let Some(end) = st.dnd_until {
                    if now >= end {
                        st.dnd_until = None;
                        st.dnd_remaining_min = 0;
                        dnd_off = true;
                        dirty = true;
                    } else {
                        let rem = ((end - now).as_secs().div_ceil(60)).max(1) as i32;
                        if rem != st.dnd_remaining_min {
                            st.dnd_remaining_min = rem;
                            dirty = true;
                        }
                    }
                }
            }
            if st.caffeine_on {
                if let Some(end) = st.caffeine_until {
                    if now >= end {
                        st.caffeine_until = None;
                        st.caffeine_remaining_min = 0;
                        caf_off = true;
                        dirty = true;
                    } else {
                        let rem = ((end - now).as_secs().div_ceil(60)).max(1) as i32;
                        if rem != st.caffeine_remaining_min {
                            st.caffeine_remaining_min = rem;
                            dirty = true;
                        }
                    }
                }
            }
            (dnd_off, caf_off, dirty)
        };
        if disable_dnd {
            self.set_dnd_enabled(false);
        }
        if disable_caf {
            self.set_caffeine_enabled(false);
        }
        if changed && !disable_dnd && !disable_caf {
            self.emit_groups(SIG_SYSTEM, 0);
        }
    }

    pub(super) fn toggle_caffeine(self: &Arc<Self>) {
        let target = {
            let mut st = self.state.state_guard();
            st.caffeine_until = None;
            st.caffeine_remaining_min = 0;
            !st.caffeine_on
        };
        self.set_caffeine_enabled(target);
    }

    pub(super) fn set_caffeine_timer(self: &Arc<Self>, minutes: i32) {
        {
            let mut st = self.state.state_guard();
            if minutes > 0 {
                st.caffeine_until = Some(Instant::now() + Duration::from_secs(minutes as u64 * 60));
                st.caffeine_remaining_min = minutes;
            } else {
                st.caffeine_until = None;
                st.caffeine_remaining_min = 0;
            }
        }
        self.set_caffeine_enabled(true);
    }

    fn set_caffeine_enabled(self: &Arc<Self>, on: bool) {
        {
            let mut st = self.state.state_guard();
            st.caffeine_on = on;
            if !on {
                st.caffeine_until = None;
                st.caffeine_remaining_min = 0;
            }
            crate::session::awake(on);
        }
        self.emit_groups(SIG_SYSTEM, 0);
    }

    pub(super) fn cycle_power_profile(self: &Arc<Self>) {
        let next = {
            let st = self.state.state_guard();
            match st.power_profile.as_str() {
                "power-saver" => "balanced",
                "balanced" => "performance",
                "performance" => "power-saver",
                _ => "balanced",
            }
        };
        self.set_power_profile(next);
    }

    pub(super) fn set_power_profile(self: &Arc<Self>, profile: &str) {
        if !matches!(profile, "power-saver" | "balanced" | "performance") {
            return;
        }
        let target = profile.to_string();
        {
            let mut st = self.state.state_guard();
            st.power_profile = target.clone();
        }
        self.emit_groups(SIG_SYSTEM, 0);
        let eng = Arc::clone(self);
        thread::spawn(move || {
            apply_power_profile(&target);
            let actual = query_power_profile();
            let changed = {
                let mut st = eng.state.state_guard();
                if st.power_profile != actual {
                    st.power_profile = actual;
                    true
                } else {
                    false
                }
            };
            if changed {
                eng.emit_groups(SIG_SYSTEM, 0);
            }
        });
    }
}
