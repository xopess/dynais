use super::*;

pub fn is_unnamed_bt_device(name: &str, mac: &str) -> bool {
    let clean = name.trim();
    if clean.is_empty()
        || matches!(
            clean.to_ascii_lowercase().as_str(),
            "unknown" | "unnamed" | "n/a"
        )
    {
        return true;
    }
    let clean_up = clean.to_ascii_uppercase();
    let mac_up = mac.to_ascii_uppercase();
    if clean_up == mac_up || clean_up == mac_up.replace(':', "-") {
        return true;
    }
    // XX:XX:XX:XX:XX:XX or XX-XX-XX-XX-XX-XX
    if clean.len() == 17 {
        let bytes = clean.as_bytes();
        let sep = bytes[2];
        if (sep == b':' || sep == b'-')
            && (0..6).all(|i| {
                let o = i * 3;
                bytes[o].is_ascii_hexdigit()
                    && bytes[o + 1].is_ascii_hexdigit()
                    && (i == 5 || bytes[o + 2] == sep)
            })
        {
            return true;
        }
    }
    false
}

pub fn query_wifi_status() -> (bool, String, i32) {
    let mut wifi_on = true;
    let mut ssid = String::new();
    let mut signal = 0i32;
    let mut nm_reported_networks = false;
    let mut radio_known = false;

    if let Some(nmcli) = which_bin("nmcli") {
        if let Ok(out) = cmd_c(&nmcli)
            .args(["radio", "wifi"])
            .stderr(Stdio::null())
            .output()
        {
            let s = String::from_utf8_lossy(&out.stdout);
            let tr = s.trim();
            if out.status.success() && matches!(tr, "enabled" | "disabled") {
                radio_known = true;
                wifi_on = tr == "enabled";
            }
        }
        if wifi_on {
            if let Ok(out) = cmd_c(&nmcli)
                .args(["-t", "-f", "ACTIVE,SSID,SIGNAL", "dev", "wifi"])
                .stderr(Stdio::null())
                .output()
            {
                nm_reported_networks = out.status.success();
                for ln in String::from_utf8_lossy(&out.stdout).lines() {
                    let line = ln.trim();
                    if let Some(rest) = line.strip_prefix("yes:") {
                        if let Some((raw_ssid, sig_str)) = rest.rsplit_once(':') {
                            let clean_ssid = raw_ssid.replace("\\:", ":").trim().to_string();
                            if !clean_ssid.is_empty() {
                                ssid = clean_ssid;
                                signal = sig_str.trim().parse::<i32>().unwrap_or(70).clamp(0, 100);
                                break;
                            }
                        }
                    }
                }
            }
        }
    }
    if !radio_known {
        wifi_on = crate::network::radio_state("wlan").unwrap_or(true);
    }

    if wifi_on && ssid.is_empty() && !nm_reported_networks {
        if let Some(iwgetid) = which_bin("iwgetid") {
            if let Ok(out) = cmd_c(iwgetid).arg("-r").stderr(Stdio::null()).output() {
                let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if !s.is_empty() {
                    ssid = s;
                }
            }
        } else if let Some(iw) = which_bin("iw") {
            if let Ok(out) = cmd_c(iw).arg("dev").stderr(Stdio::null()).output() {
                for ln in String::from_utf8_lossy(&out.stdout).lines() {
                    if let Some(rest) = ln.trim().strip_prefix("ssid ") {
                        let s = rest.trim().to_string();
                        if !s.is_empty() {
                            ssid = s;
                            break;
                        }
                    }
                }
            }
        }
        if !ssid.is_empty() && signal == 0 {
            if let Ok(wireless) = fs::read_to_string("/proc/net/wireless") {
                for ln in wireless.lines().skip(2) {
                    let toks: Vec<&str> = ln.split_whitespace().collect();
                    if toks.len() >= 3 {
                        let qual_str = toks[2].trim_end_matches('.');
                        if let Ok(q) = qual_str.parse::<f64>() {
                            signal = ((q * 100.0 / 70.0).round() as i32).clamp(1, 100);
                            break;
                        }
                    }
                }
            }
            if signal == 0 {
                signal = 75;
            }
        }
    }

    if !wifi_on {
        ssid.clear();
        signal = 0;
    }
    (wifi_on, ssid, signal)
}

pub fn query_upower_bt_battery(mac: &str) -> i32 {
    if valid_mac(mac) {
        if let Ok(addr) = CString::new(mac) {
            let pct = unsafe { qt_upower_battery(addr.as_ptr()) };
            if (0..=100).contains(&pct) {
                return pct;
            }
        }
    }
    let Some(upower) = which_bin("upower") else {
        return -1;
    };
    let Ok(out) = cmd_c(upower).arg("-d").stderr(Stdio::null()).output() else {
        return -1;
    };
    let mac_low = mac.trim().to_lowercase();
    let mac_underscore = mac_low.replace(':', "_");
    let mac_dash = mac_low.replace(':', "-");

    let txt = String::from_utf8_lossy(&out.stdout);
    let mut fallback_bt_pct = -1i32;
    for block in txt.split("\nDevice:") {
        let b_low = block.to_lowercase();
        let mut pct_opt = None;
        for ln in block.lines() {
            if let Some(rest) = ln.trim().strip_prefix("percentage:") {
                if let Ok(p) = rest.trim().trim_end_matches('%').trim().parse::<f64>() {
                    let pi = (p.round() as i32).clamp(0, 100);
                    pct_opt = Some(pi);
                    break;
                }
            }
        }
        let Some(pct) = pct_opt else { continue };
        if !mac_low.is_empty()
            && (b_low.contains(&mac_low)
                || b_low.contains(&mac_underscore)
                || b_low.contains(&mac_dash))
        {
            return pct;
        }
        if fallback_bt_pct < 0
            && !b_low.contains("line_power")
            && !b_low.contains("battery_bat")
            && (b_low.contains("bluez")
                || b_low.contains("headset")
                || b_low.contains("headphones")
                || b_low.contains("mouse")
                || b_low.contains("keyboard")
                || b_low.contains("gamepad"))
        {
            fallback_bt_pct = pct;
        }
    }
    fallback_bt_pct
}

pub fn summarize_bt_connected(devs: &[Value]) -> (i32, String, i32) {
    let mut count = 0i32;
    let mut first_name = String::new();
    let mut first_mac = String::new();
    let mut battery = -1i32;
    for d in devs {
        if d.get("connected")
            .and_then(|v| v.as_bool())
            .unwrap_or(false)
        {
            count += 1;
            if first_name.is_empty() {
                first_name = d
                    .get("name")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .trim()
                    .to_string();
                first_mac = d
                    .get("mac")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .trim()
                    .to_string();
            }
            if battery < 0 {
                let b = d.get("battery").and_then(|v| v.as_i64()).unwrap_or(-1) as i32;
                if (0..=100).contains(&b) {
                    battery = b;
                }
            }
        }
    }
    if count > 0 && battery < 0 {
        battery = query_upower_bt_battery(&first_mac);
    }
    (count, first_name, battery)
}

impl DynaisEngine {
    // --- Wi-Fi & Bluetooth Submenus ---
    pub(super) fn scan_wifi(self: &Arc<Self>, force_rescan: bool) {
        {
            let mut st = self.state.state_guard();
            if !st.adapters.wifi || st.wifi_scanning {
                return;
            }
            st.wifi_scanning = true;
        }
        self.emit_groups(SIG_WIFI_LIST, 0);

        let eng = Arc::clone(self);
        thread::spawn(move || {
            let mut nets: Vec<Value> = Vec::new();
            if let Some(nmcli) = which_bin("nmcli") {
                let mut saved_names = HashSet::new();
                if let Ok(s_out) = cmd_c(&nmcli)
                    .args(["-t", "-e", "no", "-f", "NAME,TYPE", "connection", "show"])
                    .stderr(Stdio::null())
                    .output()
                {
                    for ln in String::from_utf8_lossy(&s_out.stdout).lines() {
                        if let Some(name) = ln.strip_suffix(":802-11-wireless") {
                            saved_names.insert(name.to_string());
                        }
                    }
                }
                let rescan_arg = if force_rescan { "yes" } else { "no" };
                if let Ok(out) = cmd_c(&nmcli)
                    .args([
                        "-t",
                        "-e",
                        "no",
                        "-f",
                        "IN-USE,SSID,SIGNAL,SECURITY",
                        "device",
                        "wifi",
                        "list",
                        "--rescan",
                        rescan_arg,
                    ])
                    .stderr(Stdio::null())
                    .output()
                {
                    let mut by_ssid: HashMap<String, (bool, i32, bool, bool, String)> =
                        HashMap::new();
                    for ln in String::from_utf8_lossy(&out.stdout).lines() {
                        if ln.trim().is_empty() {
                            continue;
                        }
                        let Some((active, rest)) = ln.split_once(':') else {
                            continue;
                        };
                        let mut fields = rest.rsplitn(3, ':');
                        let (Some(sec), Some(sig), Some(ssid)) =
                            (fields.next(), fields.next(), fields.next())
                        else {
                            continue;
                        };
                        let ssid = ssid.to_owned();
                        if ssid.is_empty() {
                            continue;
                        }
                        let in_use = active == "*";
                        let sig = sig.parse::<i32>().unwrap_or(50);
                        let sec = sec.trim().to_string();
                        let secured = !sec.is_empty() && sec != "--" && sec != "OWE";
                        let is_saved = saved_names.contains(&ssid);
                        let sec_lbl = if secured { sec } else { "Açık".to_string() };
                        let replace = match by_ssid.get(&ssid) {
                            None => true,
                            Some(prev) => in_use || (!prev.0 && sig > prev.1),
                        };
                        if replace {
                            by_ssid.insert(ssid, (in_use, sig, secured, is_saved, sec_lbl));
                        }
                    }
                    let mut items: Vec<(String, bool, i32, bool, bool, String)> = by_ssid
                        .into_iter()
                        .map(|(k, v)| (k, v.0, v.1, v.2, v.3, v.4))
                        .collect();
                    items.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| b.2.cmp(&a.2)));
                    for (ssid, conn, sig, secured, saved, sec_lbl) in items.into_iter().take(12) {
                        nets.push(json!({
                            "ssid": ssid,
                            "signal": sig,
                            "connected": conn,
                            "secured": secured,
                            "saved": saved,
                            "security": sec_lbl,
                        }));
                    }
                }
            }
            {
                let mut conn_ssid = String::new();
                let mut conn_sig = 0i32;
                for n in &nets {
                    if n.get("connected")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false)
                    {
                        conn_ssid = n
                            .get("ssid")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_string();
                        conn_sig = n.get("signal").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
                        break;
                    }
                }
                let mut st = eng.state.state_guard();
                st.wifi_scanning = false;
                if st.wifi_on {
                    st.wifi_ssid = conn_ssid;
                    st.wifi_signal_pct = conn_sig;
                } else {
                    st.wifi_ssid.clear();
                    st.wifi_signal_pct = 0;
                }
                st.wifi_networks = if st.mode == "control_center" {
                    nets
                } else {
                    Vec::new()
                };
            }
            eng.emit_groups(SIG_WIFI_LIST | SIG_SYSTEM | SIG_STATE, 0);
        });
    }

    pub(super) fn click_wifi_network(
        self: &Arc<Self>,
        ssid: &str,
        connected: bool,
        needs_password: bool,
    ) {
        if !crate::network::valid_ssid(ssid) || self.state.state_guard().wifi_connecting {
            return;
        }
        if connected {
            let ssid_s = ssid.to_string();
            let eng = Arc::clone(self);
            thread::spawn(move || {
                crate::network::disconnect(&ssid_s, false);
                eng.scan_wifi(false);
            });
        } else if needs_password {
            {
                let mut st = self.state.state_guard();
                st.wifi_error = "";
                if st.wifi_password_ssid == ssid {
                    st.wifi_password_ssid.clear();
                } else {
                    st.wifi_password_ssid = ssid.to_string();
                }
            }
            self.emit_groups(SIG_WIFI_LIST | SIG_STATE, 0);
        } else {
            self.connect_wifi(ssid, None);
        }
    }

    pub(super) fn connect_wifi(self: &Arc<Self>, ssid: &str, form: Option<Value>) {
        let security = {
            let mut st = self.state.state_guard();
            if st.wifi_connecting || ssid.is_empty() {
                return;
            }
            let Some(network) = st.wifi_networks.iter().find(|n| n["ssid"] == ssid) else {
                return;
            };
            let security = network["security"].as_str().unwrap_or("").to_owned();
            st.wifi_connecting = true;
            st.wifi_error = "";
            security
        };
        self.emit_groups(SIG_WIFI_LIST, 0);
        let eng = Arc::clone(self);
        let ssid = ssid.to_owned();
        thread::spawn(move || {
            let result = crate::network::connect(&ssid, &security, form.as_ref());
            {
                let mut st = eng.state.state_guard();
                st.wifi_connecting = false;
                if st.cc_sub_menu == "wifi" {
                    if let Err(key) = result {
                        st.wifi_error = key;
                        if key == "wifi_save_error" {
                            st.wifi_password_ssid.clear();
                        } else if st
                            .wifi_networks
                            .iter()
                            .any(|n| n["ssid"] == ssid && n["secured"] == true)
                        {
                            st.wifi_password_ssid = ssid;
                        }
                    } else {
                        st.wifi_password_ssid.clear();
                    }
                }
            }
            eng.emit_groups(SIG_WIFI_LIST | SIG_STATE, 0);
            eng.scan_wifi(false);
        });
    }

    fn bt_device_icon_kind(bluez_icon: &str, name: &str) -> &'static str {
        let ic = bluez_icon.trim().to_ascii_lowercase();
        let nm = name.trim().to_ascii_lowercase();

        // Check name for TV first since many smart TVs report "audio-card" or "video-display" or empty icon.
        if ic == "video-display"
            || ic == "video-television"
            || nm.contains(" tv")
            || nm.ends_with("tv")
            || nm.contains("smarttv")
            || nm.contains("bravia")
            || nm.contains("webos")
            || nm.contains("tizen")
            || nm.contains("oled")
            || nm.contains("qled")
            || nm.contains("fire tv")
            || nm.contains("apple tv")
            || nm.contains("mi box")
            || nm.contains("chromecast")
            || nm.contains("televizyon")
        {
            return "bt-tv";
        }

        match ic.as_str() {
            "phone" | "smartphone" => return "bt-phone",
            "audio-headset" | "audio-headphones" => return "bt-headphones",
            "audio-card" | "audio-speakers" | "multimedia-player" => {
                if nm.contains("buds")
                    || nm.contains("airpod")
                    || nm.contains("headphone")
                    || nm.contains("headset")
                    || nm.contains("earbud")
                {
                    return "bt-headphones";
                }
                return "bt-speaker";
            }
            "input-gaming" => return "bt-gamepad",
            "input-keyboard" => return "bt-keyboard",
            "input-mouse" | "input-tablet" => return "bt-mouse",
            "computer" => return "bt-computer",
            "camera-photo" | "camera-video" => return "bt-camera",
            "printer" => return "bt-printer",
            _ => {}
        }

        if nm.contains("buds")
            || nm.contains("airpod")
            || nm.contains("headphone")
            || nm.contains("headset")
            || nm.contains("earbud")
            || nm.contains("earphone")
            || nm.contains("freebuds")
            || nm.contains("wh-1000")
            || nm.contains("wf-1000")
            || nm.contains("kulaklık")
            || nm.contains("kulaklik")
        {
            return "bt-headphones";
        }
        if nm.contains("soundcore")
            || nm.contains("speaker")
            || nm.contains("soundbar")
            || nm.contains("jbl")
            || nm.contains("motion+")
            || nm.contains("marshall")
            || nm.contains("hoparlör")
            || nm.contains("hoparlor")
        {
            return "bt-speaker";
        }
        if nm.contains("controller")
            || nm.contains("dualsense")
            || nm.contains("dualshock")
            || nm.contains("gamepad")
            || nm.contains("xbox")
            || nm.contains("joy-con")
            || nm.contains("pro controller")
            || nm.contains("8bitdo")
            || nm.contains("oyun kolu")
        {
            return "bt-gamepad";
        }
        if nm.contains("keyboard") || nm.contains("keychron") || nm.contains("klavye") {
            return "bt-keyboard";
        }
        if nm.contains("mouse")
            || nm.contains("mx master")
            || nm.contains("mx anywhere")
            || nm.contains("superlight")
            || nm.contains("fare")
        {
            return "bt-mouse";
        }
        if nm.contains("watch")
            || nm.contains("band")
            || nm.contains("garmin")
            || nm.contains("fitbit")
            || nm.contains("saat")
        {
            return "bt-watch";
        }
        if nm.contains("iphone")
            || nm.contains("galaxy")
            || nm.contains("pixel")
            || nm.contains("redmi")
            || nm.contains("xiaomi")
            || nm.contains("poco")
            || nm.contains("oneplus")
            || nm.contains("huawei")
            || nm.contains("phone")
            || nm.contains("telefon")
        {
            return "bt-phone";
        }
        if nm.contains("macbook")
            || nm.contains("laptop")
            || nm.contains("thinkpad")
            || nm.contains("desktop")
            || nm.contains("bilgisayar")
        {
            return "bt-computer";
        }

        "bluetooth"
    }

    fn bt_icon_fallback_name(icon: &str, mac: &str) -> Option<String> {
        let label = match icon.trim().to_ascii_lowercase().as_str() {
            "audio-headset" | "audio-headphones" => "Bluetooth Kulaklık",
            "audio-card" | "audio-speakers" | "multimedia-player" => "Bluetooth Ses Cihazı",
            "input-gaming" => "Bluetooth Oyun Kolu",
            "input-keyboard" => "Bluetooth Klavye",
            "input-mouse" | "input-tablet" => "Bluetooth Fare",
            "phone" => "Bluetooth Telefon",
            "computer" => "Bluetooth Bilgisayar",
            "video-display" => "Bluetooth Ekran",
            "camera-photo" | "camera-video" => "Bluetooth Kamera",
            "printer" => "Bluetooth Yazıcı",
            _ => return None,
        };
        let suffix: String = mac
            .trim()
            .chars()
            .rev()
            .take(5)
            .collect::<String>()
            .chars()
            .rev()
            .collect();
        if suffix.is_empty() {
            Some(label.to_string())
        } else {
            Some(format!("{label} ({suffix})"))
        }
    }

    pub(super) fn collect_bluez_devices() -> Vec<Value> {
        let mut by_mac: HashMap<String, Value> = HashMap::new();
        let mut buf = vec![0u8; 262144];
        let n = unsafe { qt_bluez_collect_json(buf.as_mut_ptr() as *mut c_char, buf.len()) };
        let snapshot = buf
            .get(..n)
            .and_then(|json| serde_json::from_slice::<Vec<Value>>(json).ok());
        if let Some(arr) = snapshot {
            for item in arr {
                let mac = item
                    .get("mac")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .trim()
                    .to_string();
                if mac.is_empty() {
                    continue;
                }
                let raw_name = item
                    .get("name")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .trim();
                let alias = item
                    .get("alias")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .trim();
                let icon = item
                    .get("icon")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .trim();
                let connected = item
                    .get("connected")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                let paired = item
                    .get("paired")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                let trusted = item
                    .get("trusted")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                let rssi = item.get("rssi").and_then(|v| v.as_i64()).unwrap_or(-100) as i32;
                let battery = item.get("battery").and_then(|v| v.as_i64()).unwrap_or(-1) as i32;

                let (name, unnamed) = if !alias.is_empty() && !is_unnamed_bt_device(alias, &mac) {
                    (alias.to_string(), false)
                } else if !raw_name.is_empty() && !is_unnamed_bt_device(raw_name, &mac) {
                    (raw_name.to_string(), false)
                } else if let Some(friendly) = Self::bt_icon_fallback_name(icon, &mac) {
                    (friendly, false)
                } else if !alias.is_empty() {
                    (alias.to_string(), is_unnamed_bt_device(alias, &mac))
                } else if !raw_name.is_empty() {
                    (raw_name.to_string(), is_unnamed_bt_device(raw_name, &mac))
                } else {
                    (mac.clone(), true)
                };

                let icon_kind = Self::bt_device_icon_kind(icon, &name);

                by_mac.insert(
                    mac.clone(),
                    json!({
                        "mac": mac,
                        "name": name,
                        "iconKind": icon_kind,
                        "connected": connected,
                        "paired": paired || trusted,
                        "rssi": rssi,
                        "battery": battery,
                        "unnamed": unnamed,
                    }),
                );
            }
        } else if let Some(btctl) = which_bin("bluetoothctl") {
            // Without a running BlueZ service bluetoothctl can wait indefinitely.
            // Query the full list first and skip filters if no devices are known.
            let query = |args: &[&str]| timed_output(&btctl, args, Duration::from_millis(1000));
            let Ok(out) = query(&["devices"]) else {
                return Vec::new();
            };
            if out.is_empty() {
                return Vec::new();
            }
            let macs = |filter: &str| -> HashSet<String> {
                let bytes = query(&["devices", filter]).unwrap_or_default();
                String::from_utf8_lossy(&bytes)
                    .lines()
                    .filter_map(|line| {
                        line.trim()
                            .strip_prefix("Device ")?
                            .split_whitespace()
                            .next()
                    })
                    .map(str::to_owned)
                    .collect()
            };
            let conn_macs = macs("Connected");
            let paired_macs = macs("Paired");
            for ln in String::from_utf8_lossy(&out).lines() {
                if let Some(rest) = ln.trim().strip_prefix("Device ") {
                    let (m, nm_raw) = match rest.split_once(' ') {
                        Some((mac, name)) => (mac.trim().to_string(), name.trim().to_string()),
                        None => (rest.trim().to_string(), rest.trim().to_string()),
                    };
                    if m.is_empty() {
                        continue;
                    }
                    let nm = if nm_raw.is_empty() { m.clone() } else { nm_raw };
                    let unnamed = is_unnamed_bt_device(&nm, &m);
                    let conn = conn_macs.contains(&m);
                    let paired = paired_macs.contains(&m);
                    let icon_kind = Self::bt_device_icon_kind("", &nm);
                    by_mac.insert(
                        m.clone(),
                        json!({
                            "mac": m,
                            "name": nm,
                            "iconKind": icon_kind,
                            "connected": conn,
                            "paired": paired,
                            "rssi": -100,
                            "battery": -1,
                            "unnamed": unnamed,
                        }),
                    );
                }
            }
        }

        let mut devs: Vec<Value> = by_mac.into_values().collect();
        devs.sort_by(|a, b| {
            let ac = a
                .get("connected")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let bc = b
                .get("connected")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let au = a.get("unnamed").and_then(|v| v.as_bool()).unwrap_or(false);
            let bu = b.get("unnamed").and_then(|v| v.as_bool()).unwrap_or(false);
            let ap = a.get("paired").and_then(|v| v.as_bool()).unwrap_or(false);
            let bp = b.get("paired").and_then(|v| v.as_bool()).unwrap_or(false);
            let ar = a.get("rssi").and_then(|v| v.as_i64()).unwrap_or(-100);
            let br = b.get("rssi").and_then(|v| v.as_i64()).unwrap_or(-100);
            let an = a
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_lowercase();
            let bn = b
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_lowercase();
            bc.cmp(&ac)
                .then_with(|| bp.cmp(&ap))
                .then_with(|| au.cmp(&bu))
                .then_with(|| br.cmp(&ar))
                .then_with(|| an.cmp(&bn))
        });
        devs.truncate(80);
        devs
    }

    pub(super) fn scan_bluetooth(self: &Arc<Self>, force_rescan: bool) {
        let bt_on = {
            let mut st = self.state.state_guard();
            if st.bt_scanning {
                return;
            }
            st.bt_scanning = true;
            st.bt_on
        };
        self.emit_groups(SIG_BT_LIST, 0);

        let eng = Arc::clone(self);
        thread::spawn(move || {
            let initial = Self::collect_bluez_devices();
            if !initial.is_empty() {
                eng.state.state_guard().bt_devices_raw = initial;
                eng.emit_groups(SIG_BT_LIST, 0);
            }
            if force_rescan && bt_on {
                let started = unsafe { qt_bluez_set_discovery(true) };
                if started {
                    // 9 x 750ms (~6.75s) gives both Classic BT EIR and BLE scan-response
                    // packets enough time to resolve remote device names.
                    for _ in 0..9 {
                        thread::sleep(Duration::from_millis(750));
                        let mid = Self::collect_bluez_devices();
                        if !mid.is_empty() {
                            eng.state.state_guard().bt_devices_raw = mid;
                            eng.emit_groups(SIG_BT_LIST, 0);
                        }
                    }
                    unsafe {
                        qt_bluez_set_discovery(false);
                    }
                } else if let Some(btctl) = which_bin("bluetoothctl") {
                    let _ = Command::new(btctl)
                        .args(["--timeout", "6", "scan", "on"])
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .status();
                }
            }
            let devs = Self::collect_bluez_devices();
            let (bt_cnt, bt_name, bt_bat) = summarize_bt_connected(&devs);
            {
                let mut st = eng.state.state_guard();
                st.bt_scanning = false;
                if st.bt_on {
                    st.bt_connected_count = bt_cnt;
                    st.bt_connected_name = bt_name;
                    st.bt_battery_pct = bt_bat;
                } else {
                    st.bt_connected_count = 0;
                    st.bt_connected_name.clear();
                    st.bt_battery_pct = -1;
                }
                st.bt_devices_raw = devs;
            }
            eng.emit_groups(SIG_BT_LIST | SIG_SYSTEM | SIG_STATE, 0);
        });
    }

    pub(super) fn toggle_bt_device(self: &Arc<Self>, mac: &str, connected: bool) {
        if !valid_mac(mac) {
            return;
        }
        self.state.state_guard().bt_scanning = true;
        self.emit_groups(SIG_BT_LIST, 0);
        let mac_s = mac.to_string();
        let eng = Arc::clone(self);
        thread::spawn(move || {
            if let Some(btctl) = which_bin("bluetoothctl") {
                let act = if connected { "disconnect" } else { "connect" };
                let _ = Command::new(btctl)
                    .args([act, &mac_s])
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status();
            }
            eng.state.state_guard().bt_scanning = false;
            eng.scan_bluetooth(false);
        });
    }
}

impl DynaisEngine {
    pub(super) fn toggle_wifi(self: &Arc<Self>) {
        self.set_wifi_radio(None);
    }

    pub(super) fn set_wifi_radio(self: &Arc<Self>, target: Option<bool>) {
        let (on, sub) = {
            let mut st = self.state.state_guard();
            st.wifi_on = target.unwrap_or(!st.wifi_on);
            if !st.wifi_on {
                st.wifi_ssid.clear();
                st.wifi_signal_pct = 0;
            }
            (st.wifi_on, st.cc_sub_menu.clone())
        };
        self.emit_groups(SIG_SYSTEM, 0);
        if let Some(nmcli) = which_bin("nmcli") {
            let _ = Command::new(nmcli)
                .args(["radio", "wifi", if on { "on" } else { "off" }])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn_background();
        } else if let Some(rfkill) = which_bin("rfkill") {
            let _ = Command::new(rfkill)
                .args([if on { "unblock" } else { "block" }, "wifi"])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn_background();
        }
        if on {
            let eng = Arc::clone(self);
            thread::spawn(move || {
                thread::sleep(Duration::from_millis(1800));
                if sub == "wifi" {
                    eng.scan_wifi(false);
                } else {
                    eng.refresh_system_controls();
                }
            });
        }
    }

    pub(super) fn toggle_bluetooth(self: &Arc<Self>) {
        self.set_bluetooth_radio(None);
    }

    pub(super) fn set_bluetooth_radio(self: &Arc<Self>, target: Option<bool>) {
        let (on, sub) = {
            let mut st = self.state.state_guard();
            if !st.bt_present {
                return;
            }
            st.bt_on = target.unwrap_or(!st.bt_on);
            if !st.bt_on {
                st.bt_connected_count = 0;
                st.bt_connected_name.clear();
                st.bt_battery_pct = -1;
            }
            (st.bt_on, st.cc_sub_menu.clone())
        };
        self.emit_groups(SIG_SYSTEM, 0);
        if let Some(rfkill) = which_bin("rfkill") {
            let _ = Command::new(rfkill)
                .args([if on { "unblock" } else { "block" }, "bluetooth"])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn_background();
        } else if let Some(btctl) = which_bin("bluetoothctl") {
            let _ = Command::new(btctl)
                .args(["power", if on { "on" } else { "off" }])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn_background();
        }
        if on {
            let eng = Arc::clone(self);
            thread::spawn(move || {
                thread::sleep(Duration::from_millis(1200));
                if sub == "bluetooth" {
                    eng.scan_bluetooth(true);
                } else {
                    eng.refresh_system_controls();
                }
            });
        }
    }
}

impl DynaisEngine {
    pub(super) fn toggle_hotspot(self: &Arc<Self>) {
        let on = {
            let st = self.state.state_guard();
            !st.hotspot_on
        };
        if on {
            let ssid = self.state.state_guard().hotspot_ssid.clone();
            self.start_hotspot_with_config(&ssid, "");
        } else {
            self.stop_hotspot();
        }
    }

    pub(super) fn refresh_hotspot_config(self: &Arc<Self>) {
        let eng = Arc::clone(self);
        thread::spawn(move || {
            let Some(nmcli) = which_bin("nmcli") else {
                return;
            };
            let mut active = false;
            if let Ok(out) = cmd_c(&nmcli)
                .args(["-t", "-f", "NAME,TYPE", "connection", "show", "--active"])
                .stderr(Stdio::null())
                .output()
            {
                active = String::from_utf8_lossy(&out.stdout)
                    .lines()
                    .any(|l| l.starts_with("Hotspot:"));
            }
            let mut ssid = String::new();
            if let Ok(out) = cmd_c(&nmcli)
                .args([
                    "-g",
                    "802-11-wireless.ssid",
                    "connection",
                    "show",
                    "Hotspot",
                ])
                .stderr(Stdio::null())
                .output()
            {
                if out.status.success() {
                    let lines: Vec<String> = String::from_utf8_lossy(&out.stdout)
                        .lines()
                        .map(|l| l.trim().to_string())
                        .collect();
                    if let Some(s) = lines.first() {
                        if !s.is_empty() {
                            ssid = s.clone();
                        }
                    }
                }
            }
            {
                let mut st = eng.state.state_guard();
                st.hotspot_on = active;
                if !ssid.is_empty() {
                    st.hotspot_ssid = ssid;
                } else if st.hotspot_ssid.trim().is_empty() {
                    st.hotspot_ssid = "DynaIS-Hotspot".to_string();
                }
            }
            eng.emit_groups(SIG_SYSTEM, 0);
        });
    }

    pub(super) fn start_hotspot_with_config(self: &Arc<Self>, raw_ssid: &str, raw_password: &str) {
        let clean_ssid = {
            let t = raw_ssid.trim();
            if t.is_empty() {
                "DynaIS-Hotspot".to_string()
            } else {
                t.to_string()
            }
        };
        let clean_pass = raw_password.to_string();
        if !crate::network::valid_ssid(&clean_ssid)
            || clean_pass.contains(['\r', '\n', '\0'])
            || (!clean_pass.is_empty() && !(8..=63).contains(&clean_pass.len()))
        {
            {
                let mut st = self.state.state_guard();
                st.hotspot_ssid = clean_ssid;
                st.hotspot_error = "hotspot_pass_short";
            }
            self.emit_groups(SIG_SYSTEM, 0);
            return;
        }
        {
            let mut st = self.state.state_guard();
            st.hotspot_ssid = clean_ssid.clone();
            st.hotspot_error = "";
            st.hotspot_busy = true;
        }
        self.emit_groups(SIG_SYSTEM, 0);
        let eng = Arc::clone(self);
        thread::spawn(move || {
            let Some(nmcli) = which_bin("nmcli") else {
                {
                    let mut st = eng.state.state_guard();
                    st.hotspot_busy = false;
                    st.hotspot_on = false;
                    st.hotspot_error = "hotspot_err_no_nmcli";
                }
                eng.emit_groups(SIG_SYSTEM, 0);
                return;
            };
            let ok = crate::network::hotspot(&nmcli, &clean_ssid, &clean_pass);
            {
                let mut st = eng.state.state_guard();
                st.hotspot_busy = false;
                st.hotspot_on = ok;
                st.hotspot_error = if ok { "" } else { "hotspot_err_failed" };
            }
            eng.emit_groups(SIG_SYSTEM, 0);
        });
    }

    pub(super) fn stop_hotspot(self: &Arc<Self>) {
        {
            let mut st = self.state.state_guard();
            st.hotspot_busy = true;
            st.hotspot_error = "";
        }
        self.emit_groups(SIG_SYSTEM, 0);
        let eng = Arc::clone(self);
        thread::spawn(move || {
            let ssid = eng.state.state_guard().hotspot_ssid.clone();
            let stopped = crate::network::disconnect(&ssid, true);
            {
                let mut st = eng.state.state_guard();
                if stopped {
                    st.hotspot_on = false;
                } else {
                    st.hotspot_error = "hotspot_err_failed";
                }
                st.hotspot_busy = false;
            }
            eng.emit_groups(SIG_SYSTEM, 0);
        });
    }
}

pub(crate) fn valid_mac(s: &str) -> bool {
    s.len() == 17
        && s.as_bytes().iter().enumerate().all(|(i, b)| {
            if i % 3 == 2 {
                *b == b':'
            } else {
                b.is_ascii_hexdigit()
            }
        })
}
