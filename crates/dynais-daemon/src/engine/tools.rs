use super::*;
pub(super) fn effect(freq: f32) {
    DESKTOP.run(move || {
        let mut samples = [0u8; 3360];
        for (i, out) in samples.as_chunks_mut::<2>().0.iter_mut().enumerate() {
            let t = i as f32 / 24000.;
            let amp = (t * 400.).min(1.) * (1. - t / 0.07).powi(3);
            let sample = 3000. * amp * (std::f32::consts::TAU * freq * t).sin();
            out.copy_from_slice(&(sample as i16).to_le_bytes());
        }
        unsafe {
            qt_timer_chime(samples.as_ptr(), samples.len(), 24000, 1);
        }
    });
}
mod battery;
mod mixer;
mod notes;
mod weather;
fn read_private<T: serde::de::DeserializeOwned + Default>(path: &Path, max: usize) -> Option<T> {
    use std::os::unix::fs::OpenOptionsExt;
    match fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)
    {
        Ok(f) if f.metadata().ok()?.is_file() => {
            serde_json::from_slice(&security::read_limited(f, max).ok()?).ok()
        }
        Err(err) if err.kind() == io::ErrorKind::NotFound => Some(T::default()),
        _ => None,
    }
}
fn write_private(path: &Path, val: &impl Serialize) -> bool {
    serde_json::to_vec(val)
        .is_ok_and(|data| dynais_core::config::replace_config_file(path, &data).is_ok())
}

#[derive(Default)]
pub(super) struct Tools {
    mixer: mixer::Mixer,
    notes: notes::Notes,
    battery: battery::Health,
    weather: weather::Weather,
    prefs: Preferences,
    sleep: Option<(String, String, i64)>,
    focus: Option<Profile>,
    weather_failed: bool,
    sounds_failed: bool,
    sleep_failed: bool,
}

const PINNABLE_TOOLS: &[&str] = &[
    "tools", "weather", "note", "mixer", "shot", "picker", "qr", "focus", "sleep", "battery", "sounds",
];

fn default_true() -> bool {
    true
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
struct Preferences {
    #[serde(default = "default_true")]
    weather_in_island: bool,
    mic: bool,
    notice: bool,
    location: Option<weather::Point>,
    city: Option<String>,
    locations: Vec<weather::SavedLocation>,
    active_location: usize,
    provider: String,
    pinned: Vec<String>,
}
impl Default for Preferences {
    fn default() -> Self {
        Self {
            weather_in_island: true,
            mic: false,
            notice: false,
            location: None,
            city: None,
            locations: Vec::new(),
            active_location: 0,
            provider: String::new(),
            pinned: Vec::new(),
        }
    }
}

impl Preferences {
    fn normalize_locations(&mut self) {
        if self.locations.is_empty() {
            if let Some(pt) = self.location {
                self.locations.push(weather::SavedLocation {
                    point: pt,
                    city: self.city.clone(),
                });
            }
        }
        self.locations.truncate(weather::MAX_LOCATIONS);
        if self.locations.is_empty() {
            self.active_location = 0;
            self.location = None;
            self.city = None;
        } else {
            self.active_location = self.active_location.min(self.locations.len() - 1);
            let cur = &self.locations[self.active_location];
            self.location = Some(cur.point);
            self.city = cur.city.clone();
        }
    }
}

#[test]
fn weather_visibility_survives_old_and_new_preferences() {
    assert!(Preferences::default().weather_in_island);
    let mut prefs: Preferences = serde_json::from_str(r#"{"pinned":["weather"]}"#).unwrap();
    assert!(prefs.weather_in_island);
    prefs.weather_in_island = false;
    let loaded: Preferences = serde_json::from_slice(&serde_json::to_vec(&prefs).unwrap()).unwrap();
    assert!(!loaded.weather_in_island);
    assert_eq!(loaded.pinned, ["weather"]);
    assert_eq!(weather::Weather::default().view(loaded.weather_in_island)["showInIsland"], false);
}

impl Tools {
    pub(super) fn load() -> Self {
        let mut prefs: Preferences =
            read_private(&config_dir().join("tools.json"), 16384).unwrap_or_default();
        prefs.provider = weather::normalize_provider(&prefs.provider);
        prefs.normalize_locations();
        prefs.pinned.retain(|k| PINNABLE_TOOLS.contains(&k.as_str()));
        prefs.pinned.truncate(5);
        Self {
            weather: weather::Weather::load(prefs.locations.clone(), prefs.active_location, &prefs.provider),
            prefs,
            ..Self::default()
        }
    }
    pub(super) fn mic(&self) -> bool {
        self.prefs.mic
    }
    pub(super) fn notice(&self) -> bool {
        self.prefs.notice
    }

    pub(super) fn clear_errors(&mut self) {
        self.weather_failed = false;
        self.sounds_failed = false;
        self.sleep_failed = false;
    }

    pub(super) fn view(&self) -> Value {
        let hw = dynais_core::hardware::hardware();
        let pinned: Vec<_> = self.prefs.pinned.iter().filter(|id| hw.supports(id)).collect();
        json!({"hasBattery":hw.has_battery,"hasPowerProfiles":hw.has_power_profiles,"mic":self.prefs.mic,"notice":self.prefs.notice,"pinned":pinned,"mixer":self.mixer.view(),"battery":self.battery.view(),"weather":self.weather.view(self.prefs.weather_in_island),
          "sleep":self.sleep.as_ref().map(|x|x.2),"sleepPlayer":self.sleep.as_ref().map(|x|&x.0),
          "focus":self.focus.as_ref().map(|p|p.name),
          "failed":self.weather_failed || self.sounds_failed || self.sleep_failed,
          "weatherFailed":self.weather_failed,"soundsFailed":self.sounds_failed,"sleepFailed":self.sleep_failed})
    }
    pub(super) fn notes(&self) -> Value {
        self.notes.view()
    }
}

#[derive(Clone)]
struct Profile {
    name: &'static str,
    quiet: bool,
    power: String,
    brightness: i32,
    night: bool,
    volume: i32,
    muted: bool,
    until: Option<Instant>,
}
impl Profile {
    fn preset(key: &str) -> Option<Self> {
        let (name, power, brightness, volume, night) = match key {
            "game" => ("game", "performance", 85, 65, false),
            "meeting" => ("meeting", "balanced", 70, 50, false),
            "study" => ("study", "balanced", 55, 25, false),
            "night" => ("night", "power-saver", 20, 10, true),
            _ => return None,
        };
        Some(Self {
            name,
            power: power.into(),
            brightness,
            volume,
            night,
            quiet: true,
            muted: false,
            until: None,
        })
    }
}
impl DynaisEngine {
    pub(super) fn tool_action(self: &Arc<Self>, op: &str, arg: &str) {
        let menu = {
            let st = self.state.state_guard();
            if st.mode != "control_center" || arg.len() > 32768 {
                return;
            }
            st.cc_sub_menu.clone()
        };
        if op == "pin" {
            self.toggle_pin_tool(arg);
            return;
        }
        match menu.as_str() {
            "mixer" => self.mix(op, arg),
            "note" => self.note(op, arg),
            "battery" => self.health(op, arg),
            "weather" if op == "search" => self.weather_search(arg),
            "weather" if op == "refresh" => {
                self.state.state_guard().tools.weather.force_refresh();
                crate::update_schedule::changed();
            }
            "weather" | "sounds" => self.preferences(&menu, op, arg),
            "focus" if op == "profile" => self.focus_profile(arg),
            "sleep" if op == "handoff" => self.handoff(arg),
            "sleep" if op == "sleep" => self.sleep_timer(arg),
            _ => {}
        }
    }

    fn toggle_pin_tool(self: &Arc<Self>, key: &str) {
        if !PINNABLE_TOOLS.contains(&key) || !dynais_core::hardware::hardware().supports(key) {
            return;
        }
        let eng = self.clone();
        let key = key.to_owned();
        WRITES.run(move || {
            let mut prefs = eng.state.state_guard().tools.prefs.clone();
            if let Some(pos) = prefs.pinned.iter().position(|k| k == &key) {
                prefs.pinned.remove(pos);
            } else if prefs.pinned.len() < 5 {
                prefs.pinned.push(key);
            } else {
                return;
            }
            if write_private(&config_dir().join("tools.json"), &prefs) {
                eng.state.state_guard().tools.prefs = prefs;
                eng.emit_groups(SIG_TOOLS, 0);
            }
        });
    }

    fn preferences(self: &Arc<Self>, menu: &str, op: &str, arg: &str) {
        let eng = self.clone();
        let (menu, op, arg) = (menu.to_owned(), op.to_owned(), arg.to_owned());
        WRITES.run(move || {
            let mut prefs = eng.state.state_guard().tools.prefs.clone();
            match (menu.as_str(), op.as_str()) {
                ("sounds", "mic") => prefs.mic = !prefs.mic,
                ("sounds", "notice") => prefs.notice = !prefs.notice,
                ("weather", "showInIsland") => prefs.weather_in_island = !prefs.weather_in_island,
                ("weather", "off") => {
                    prefs.locations.clear();
                    prefs.active_location = 0;
                    prefs.location = None;
                    prefs.city = None;
                }
                ("weather", "select") => {
                    let Ok(idx) = arg.parse::<usize>() else {
                        return;
                    };
                    prefs.normalize_locations();
                    if idx >= prefs.locations.len() || prefs.active_location == idx {
                        return;
                    }
                    prefs.active_location = idx;
                    prefs.normalize_locations();
                }
                ("weather", "remove") => {
                    let Ok(idx) = arg.parse::<usize>() else {
                        return;
                    };
                    prefs.normalize_locations();
                    if idx >= prefs.locations.len() {
                        return;
                    }
                    prefs.locations.remove(idx);
                    if prefs.active_location >= prefs.locations.len() && !prefs.locations.is_empty() {
                        prefs.active_location = prefs.locations.len() - 1;
                    }
                    prefs.normalize_locations();
                }
                ("weather", "provider") => {
                    let next = weather::normalize_provider(&arg);
                    if prefs.provider == next {
                        return;
                    }
                    prefs.provider = next;
                }
                ("weather", "enable") => {
                    let (coords, city_label) = match arg.split_once('|') {
                        Some((c, label)) => (
                            c,
                            Some(label.trim())
                                .filter(|s| !s.is_empty() && s.chars().count() <= 80)
                                .map(str::to_owned),
                        ),
                        None => (arg.as_str(), None),
                    };
                    let Some(point) = weather::point(coords) else {
                        return;
                    };
                    prefs.normalize_locations();
                    if let Some(pos) = prefs.locations.iter().position(|l| l.point == point) {
                        if city_label.is_some() {
                            prefs.locations[pos].city = city_label;
                        }
                        prefs.active_location = pos;
                    } else {
                        if prefs.locations.len() >= weather::MAX_LOCATIONS {
                            prefs.locations.remove(0);
                        }
                        prefs.locations.push(weather::SavedLocation {
                            point,
                            city: city_label,
                        });
                        prefs.active_location = prefs.locations.len() - 1;
                    }
                    prefs.normalize_locations();
                }
                _ => return,
            }
            let ok = write_private(&config_dir().join("tools.json"), &prefs);
            let mut st = eng.state.state_guard();
            if menu == "weather" {
                st.tools.weather_failed = !ok;
            } else {
                st.tools.sounds_failed = !ok;
            }
            if ok {
                let provider_changed = prefs.provider != st.tools.prefs.provider;
                let locs_changed = prefs.locations != st.tools.prefs.locations
                    || prefs.active_location != st.tools.prefs.active_location;
                if provider_changed || locs_changed {
                    if provider_changed || prefs.locations.is_empty() {
                        let _ = fs::remove_file(cache_dir().join("weather.json"));
                        crate::cards::forecast(String::new());
                    }
                    st.tools.weather.sync_locations(
                        prefs.locations.clone(),
                        prefs.active_location,
                        &prefs.provider,
                        provider_changed,
                    );
                }
                st.tools.prefs = prefs;
            }
            drop(st);
            eng.emit_groups(SIG_TOOLS, 0);
            if op != "showInIsland" {
                crate::update_schedule::changed();
            }
        });
    }

    fn focus_profile(self: &Arc<Self>, key: &str) {
        let mut st = self.state.state_guard();
        let target = if key == "restore" {
            let Some(p) = st.tools.focus.take() else {
                return;
            };
            p
        } else {
            let Some(mut p) = Profile::preset(key) else {
                return;
            };
            p.muted = st.vol_muted;
            if st.tools.focus.is_none() {
                st.tools.focus = Some(Profile {
                    name: p.name,
                    quiet: st.dnd_on,
                    power: st.power_profile.clone(),
                    brightness: st.bri_pct,
                    night: st.nightlight_on,
                    volume: st.vol_pct,
                    muted: st.vol_muted,
                    until: st.dnd_until,
                });
            }
            if let Some(prev) = &mut st.tools.focus {
                prev.name = p.name;
            }
            p
        };
        let change_light = st.nightlight_on != target.night;
        let change_mute = target.muted != st.vol_muted;
        st.dnd_until = target.until;
        st.dnd_remaining_min = target.until.map_or(0, |at| {
            at.saturating_duration_since(Instant::now())
                .as_secs()
                .div_ceil(60) as i32
        });
        drop(st);
        self.set_dnd_enabled(
            target.quiet && target.until.is_none_or(|until| until > Instant::now()),
        );
        if dynais_core::hardware::hardware().has_power_profiles { self.set_power_profile(&target.power); }
        self.set_system_brightness(target.brightness);
        self.set_system_volume(target.volume);
        if change_mute {
            self.toggle_mute();
        }
        if change_light {
            self.toggle_nightlight();
        }
        self.emit_groups(SIG_TOOLS, 0);
    }

    fn handoff(self: &Arc<Self>, target: &str) {
        let mut st = self.state.state_guard();
        let Some(next) = st.all_players.iter().find(|p| p.service == target) else {
            return;
        };
        if !next.owner.starts_with(':') {
            return;
        }
        let dest = next.owner.clone();
        let old = st
            .all_players
            .iter()
            .find(|p| p.service == st.active_service && p.playing && p.service != target)
            .map(|p| p.owner.clone())
            .unwrap_or_default();
        if !old.is_empty() && !old.starts_with(':') {
            return;
        }
        st.tools.sleep_failed = false;
        drop(st);
        let eng = self.clone();
        let target = target.to_string();
        DESKTOP.run(move || {
            let ok = match (CString::new(old), CString::new(dest)) {
                (Ok(src), Ok(dst)) => unsafe { qt_handoff(src.as_ptr(), dst.as_ptr()) },
                _ => false,
            };
            eng.state.state_guard().tools.sleep_failed = !ok;
            if ok {
                eng.select_task(&target);
            }
            eng.emit_groups(SIG_TOOLS, 0);
            arm_qt_timer(TIMER_MPRIS_QUICK, 240, true);
        });
    }
    fn sleep_timer(&self, arg: &str) {
        let Ok(minutes) = arg.parse::<i32>() else {
            return;
        };
        if !(0..=720).contains(&minutes) {
            return;
        }
        let mut st = self.state.state_guard();
        if minutes == 0 {
            st.tools.sleep = None;
            stop_qt_timer(TIMER_MEDIA_SLEEP);
        } else {
            let Some(p) = st
                .all_players
                .iter()
                .find(|p| p.service == st.active_service && p.owner.starts_with(':'))
            else {
                return;
            };
            st.tools.sleep = Some((
                p.service.clone(),
                p.owner.clone(),
                notification_now() + i64::from(minutes) * 60,
            ));
            arm_qt_timer(TIMER_MEDIA_SLEEP, minutes * 60000, true);
        }
        drop(st);
        self.emit_groups(SIG_TOOLS, 0);
    }
    pub(super) fn sleep_due(&self) {
        let mut st = self.state.state_guard();
        let Some((name, owner, _)) = st.tools.sleep.take() else {
            return;
        };
        let live = st
            .all_players
            .iter()
            .any(|p| p.service == name && p.owner == owner && p.playing);
        drop(st);
        if live {
            if let Ok(dest) = CString::new(owner) {
                unsafe { qt_send_mpris_method(dest.as_ptr(), c"Pause".as_ptr()) };
            }
            arm_qt_timer(TIMER_MPRIS_QUICK, 240, true);
        }
        self.emit_groups(SIG_TOOLS, 0);
    }
}
