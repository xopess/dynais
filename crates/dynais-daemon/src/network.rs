use dynais_core::desktop::which_bin;
use serde_json::Value;
use std::{
    fs,
    io::Write,
    path::Path,
    process::{Command, Stdio},
};

#[derive(serde::Deserialize)]
struct Device {
    interface: String,
    wifi: bool,
    state: u32,
}

#[derive(serde::Deserialize)]
pub(crate) struct Snapshot {
    devices: Vec<Device>,
    pub radio: bool,
    pub ssid: String,
    pub strength: i32,
    pub hotspot: bool,
}

impl Snapshot {
    pub fn read() -> Option<Self> {
        let mut buf = [0u8; 16384];
        let n = unsafe { crate::ffi::qt_nm_snapshot(buf.as_mut_ptr().cast(), buf.len()) };
        serde_json::from_slice(buf.get(..n)?).ok()
    }

    pub fn adapters(&self) -> Adapters {
        let mut result = Adapters { managed: true, ..Adapters::default() };
        for dev in &self.devices {
            if dev.wifi {
                result.wifi = true;
            } else if dev.state != 10 && !dev.interface.contains('/')
                && !Path::new("/sys/devices/virtual/net").join(&dev.interface).exists()
                && (dev.state == 100 || result.ethernet.is_empty() || (!result.wired && dev.state == 30))
            {
                result.ethernet.clone_from(&dev.interface);
                result.wired = dev.state == 100;
            }
        }
        result.with_sysfs()
    }
}

#[derive(Default)]
pub struct Adapters {
    pub wifi: bool,
    pub ethernet: String,
    pub wired: bool,
    managed: bool,
}

impl Adapters {
    fn from_nm(status: &str) -> Self {
        let mut adapters = Self {
            managed: true,
            ..Default::default()
        };
        for line in status.lines() {
            let mut fields = line.rsplitn(3, ':');
            let (Some(state), Some(kind), Some(iface)) =
                (fields.next(), fields.next(), fields.next())
            else {
                continue;
            };
            match kind {
                "wifi" => adapters.wifi = true,
                "ethernet" if state != "unmanaged" => {
                    if Path::new("/sys/devices/virtual/net").join(iface).exists() {
                        continue;
                    }
                    let connected = state == "connected" || state == "connected (externally)";
                    if connected
                        || adapters.ethernet.is_empty()
                        || (!adapters.wired && state == "disconnected")
                    {
                        adapters.ethernet = iface.to_owned();
                        adapters.wired = connected;
                    }
                }
                _ => {}
            }
        }
        adapters
    }

    pub fn read() -> Self {
        let mut result = Self::default();
        if let Some(bin) = which_bin("nmcli") {
            if let Ok(out) = Command::new(bin)
                .env("LC_ALL", "C")
                .args(["-t", "-e", "no", "-f", "DEVICE,TYPE,STATE", "dev", "status"])
                .output()
            {
                if out.status.success() {
                    result = Self::from_nm(&String::from_utf8_lossy(&out.stdout));
                }
            }
        }
        result.with_sysfs()
    }

    fn with_sysfs(self) -> Self {
        let mut result = self;
        if let Ok(entries) = fs::read_dir("/sys/class/net") {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.join("wireless").exists() || p.join("phy80211").exists() {
                    result.wifi = true;
                } else if !result.managed
                    && p.join("device").exists()
                    && read_flag(&p.join("type"), "1")
                {
                    let up = read_flag(&p.join("operstate"), "up");
                    if up || result.ethernet.is_empty() {
                        result.ethernet = entry.file_name().to_string_lossy().into_owned();
                        result.wired = up;
                    }
                }
            }
        }
        result.wifi |= radio_state("wlan").is_some();
        result
    }
}

fn read_flag(path: &Path, value: &str) -> bool {
    fs::read_to_string(path).is_ok_and(|s| s.trim() == value)
}

pub fn radio_state(kind: &str) -> Option<bool> {
    let mut enabled = None;
    for entry in fs::read_dir("/sys/class/rfkill").ok()?.flatten() {
        let path = entry.path();
        if read_flag(&path.join("type"), kind) {
            let unblocked =
                read_flag(&path.join("soft"), "0") && !read_flag(&path.join("hard"), "1");
            enabled = Some(enabled.unwrap_or(false) || unblocked);
        }
    }
    enabled
}

pub fn set_wired(interface: &str, connected: bool) -> WifiResult {
    let adapters = Adapters::read();
    // The network may have changed since the user pressed Connect/Disconnect.
    if interface.is_empty() || adapters.ethernet != interface {
        return Err("wifi_service_error");
    }
    if adapters.wired == connected {
        return Ok(());
    }
    let mut cmd = if adapters.managed {
        let mut cmd = Command::new(which_bin("nmcli").ok_or("wifi_service_error")?);
        cmd.args(["--wait", "15", "device", if connected { "connect" } else { "disconnect" }, interface]);
        cmd
    } else if let (Some(pkexec), Some(ip)) = (
        crate::distro_update::trusted("pkexec"),
        crate::distro_update::trusted("ip"),
    ) {
        let mut cmd = Command::new(pkexec);
        cmd.arg(ip).args(["link", "set", "dev", interface, if connected { "up" } else { "down" }]);
        cmd
    } else {
        return Err("wifi_service_error");
    };
    nm_result(cmd.output())
}

type WifiResult = Result<(), &'static str>;

fn nm_result(output: std::io::Result<std::process::Output>) -> WifiResult {
    let out = output.map_err(|_| "wifi_service_error")?;
    if out.status.success() {
        return Ok(());
    }
    let reason = String::from_utf8_lossy(&out.stderr).to_ascii_lowercase();
    Err(
        if reason.contains("secret")
            || reason.contains("authenticat")
            || reason.contains("password")
        {
            "wifi_auth_error"
        } else if out.status.code() == Some(3) {
            "wifi_timeout"
        } else {
            "wifi_connect_error"
        },
    )
}

// Validate the credentials before creating an in-memory profile. Only a verified
// connection is saved. Passwords are sent to NetworkManager through a pipe.
pub fn connect(ssid: &str, security: &str, credentials: Option<&Value>) -> WifiResult {
    if !valid_ssid(ssid) {
        return Err("wifi_connect_error");
    }
    let bin = which_bin("nmcli").ok_or("wifi_service_error")?;
    let nm = || {
        let mut cmd = Command::new(&bin);
        cmd.env("LC_ALL", "C");
        cmd
    };
    let Some(form) = credentials else {
        if ssid.starts_with('-') {
            // Never let a user-supplied SSID become an nmcli option.
            let list = nm()
                .args([
                    "-t",
                    "-e",
                    "no",
                    "-f",
                    "BSSID,SSID",
                    "dev",
                    "wifi",
                    "list",
                    "--rescan",
                    "no",
                ])
                .output()
                .map_err(|_| "wifi_service_error")?;
            let text = String::from_utf8_lossy(&list.stdout);
            let bssid = text
                .lines()
                .find_map(|line| {
                    let id = line.get(..17)?;
                    (crate::engine::valid_mac(id) && line.get(17..)?.strip_prefix(':')? == ssid)
                        .then_some(id)
                })
                .ok_or("wifi_connect_error")?;
            return nm_result(
                nm().args(["--wait", "35", "dev", "wifi", "connect", bssid])
                    .output(),
            );
        }
        return nm_result(
            nm().args(["--wait", "35", "dev", "wifi", "connect", ssid])
                .output(),
        );
    };
    let field = |k: &str| form[k].as_str().unwrap_or("");
    let eap = field("method");
    let password = field("password");
    if password.contains(['\r', '\n', '\0']) {
        return Err("wifi_auth_error");
    }
    let uuid =
        fs::read_to_string("/proc/sys/kernel/random/uuid").map_err(|_| "wifi_service_error")?;
    let uuid = uuid.trim();
    if ssid.starts_with('-') {
        return Err("wifi_connect_error");
    }
    let mut add = nm();
    add.args([
        "connection",
        "add",
        "save",
        "no",
        "type",
        "wifi",
        "ifname",
        "*",
        "con-name",
        ssid,
        "ssid",
        ssid,
        "connection.uuid",
        uuid,
        "autoconnect",
        "no",
        "connection.auth-retries",
        "1",
    ]);
    if let Ok(user) = std::env::var("USER") {
        add.args(["connection.permissions", &format!("user:{user}")]);
    }
    let secret = match eap {
        "personal" => {
            if security.contains("802.1X") {
                return Err("wifi_eap_required");
            }
            let wep = security.contains("WEP");
            let sae = security.contains("WPA3") && !security.contains("WPA2");
            if password.is_empty()
                || (!wep
                    && !sae
                    && !(8..=63).contains(&password.len())
                    && !(password.len() == 64 && password.bytes().all(|c| c.is_ascii_hexdigit())))
            {
                return Err("wifi_auth_error");
            }
            add.args([
                "wifi-sec.key-mgmt",
                if wep {
                    "none"
                } else if sae {
                    "sae"
                } else {
                    "wpa-psk"
                },
            ]);
            if wep {
                "802-11-wireless-security.wep-key0"
            } else {
                "802-11-wireless-security.psk"
            }
        }
        "peap" | "ttls" | "tls" => {
            if field("identity").trim().is_empty() {
                return Err("wifi_identity_required");
            }
            add.args([
                "wifi-sec.key-mgmt",
                "wpa-eap",
                "802-1x.eap",
                eap,
                "802-1x.identity",
                field("identity"),
            ]);
            let ca = field("ca").trim();
            let domain = field("domain").trim();
            if !ca.is_empty() {
                if !Path::new(ca).is_file() {
                    return Err("wifi_cert_error");
                }
                add.args(["802-1x.ca-cert", ca]);
            } else {
                if domain.is_empty() {
                    return Err("wifi_trust_required");
                }
                add.args(["802-1x.system-ca-certs", "yes"]);
            }
            if !domain.is_empty() {
                add.args(["802-1x.domain-suffix-match", domain]);
            }
            if eap == "tls" {
                let (cert, key) = (field("cert").trim(), field("key").trim());
                if !Path::new(cert).is_file() || !Path::new(key).is_file() {
                    return Err("wifi_cert_error");
                }
                add.args(["802-1x.client-cert", cert, "802-1x.private-key", key]);
                "802-1x.private-key-password"
            } else {
                let inner = field("inner");
                if !matches!(inner, "mschapv2" | "gtc")
                    && !(eap == "ttls" && matches!(inner, "pap" | "chap" | "mschap"))
                {
                    return Err("wifi_connect_error");
                }
                if password.is_empty() {
                    return Err("wifi_auth_error");
                }
                let phase2 = if eap == "ttls" && inner == "gtc" {
                    "802-1x.phase2-autheap"
                } else {
                    "802-1x.phase2-auth"
                };
                add.args([phase2, inner]);
                "802-1x.password"
            }
        }
        _ => return Err("wifi_connect_error"),
    };
    nm_result(add.output())?;
    let activate = || -> WifiResult {
        let mut child = nm()
            .args([
                "--wait",
                "40",
                "connection",
                "up",
                "uuid",
                uuid,
                "passwd-file",
                "/dev/stdin",
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|_| "wifi_service_error")?;
        if let Some(mut input) = child.stdin.take() {
            if !password.is_empty() {
                let _ = writeln!(input, "{secret}:{password}");
            }
        }
        nm_result(child.wait_with_output())
    };
    let result = activate();
    if result.is_ok() {
        return nm_result(
            nm().args([
                "connection",
                "modify",
                "uuid",
                uuid,
                "connection.autoconnect",
                "yes",
            ])
            .output(),
        )
        .map_err(|_| "wifi_save_error");
    }
    let _ = nm().args(["connection", "delete", "uuid", uuid]).output();
    result
}

pub fn valid_ssid(s: &str) -> bool {
    !s.is_empty() && s.len() <= 32 && !s.contains(['\0', '\r', '\n'])
}

// Create a private in-memory AP. Only the activation pipe carries the secret.
pub fn hotspot(bin: &Path, ssid: &str, psk: &str) -> bool {
    if !valid_ssid(ssid) || psk.contains(['\0', '\r', '\n']) {
        return false;
    }
    let run = |args: &[&str]| {
        Command::new(bin)
            .args(args)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
    };
    if psk.is_empty() {
        if run(&["connection", "up", "id", "Hotspot"]) {
            return true;
        }
        // NetworkManager generates the PSK when none is supplied.
        return !ssid.starts_with('-') && run(&["device", "wifi", "hotspot", "ssid", ssid]);
    }
    if !(8..=63).contains(&psk.len()) {
        return false;
    }
    match unsafe {
        crate::ffi::qt_hotspot(
            ssid.as_ptr().cast(),
            ssid.len(),
            psk.as_ptr().cast(),
            psk.len(),
        )
    } {
        1 => return true,
        -1 if !ssid.starts_with('-') => {}
        _ => return false,
    }
    let Ok(id) = fs::read_to_string("/proc/sys/kernel/random/uuid") else {
        return false;
    };
    let id = id.trim();
    if !run(&[
        "connection",
        "add",
        "save",
        "no",
        "type",
        "wifi",
        "ifname",
        "*",
        "con-name",
        "Hotspot",
        "connection.uuid",
        id,
        "autoconnect",
        "no",
        "ssid",
        ssid,
        "802-11-wireless.mode",
        "ap",
        "ipv4.method",
        "shared",
        "wifi-sec.key-mgmt",
        "wpa-psk",
        "wifi-sec.psk-flags",
        "2",
    ]) {
        return false;
    }
    let ok = Command::new(bin)
        .args([
            "--wait",
            "35",
            "connection",
            "up",
            "uuid",
            id,
            "passwd-file",
            "/dev/stdin",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .is_ok_and(|mut child| {
            let wrote = child.stdin.take().is_some_and(|mut input| {
                writeln!(input, "802-11-wireless-security.psk:{psk}").is_ok()
            });
            child.wait().is_ok_and(|s| s.success()) && wrote
        });
    if !ok {
        run(&["connection", "delete", "uuid", id]);
    }
    ok
}

// Profile names may differ from SSIDs. Never pass display labels to "down".
pub fn disconnect(ssid: &str, ap: bool) -> bool {
    if !valid_ssid(ssid) {
        return false;
    }
    let Some(bin) = which_bin("nmcli") else {
        return false;
    };
    let nm = |args: &[&str]| -> Option<String> {
        let out = Command::new(&bin)
            .env("LC_ALL", "C")
            .args(args)
            .output()
            .ok()?;
        out.status.success().then(|| {
            String::from_utf8_lossy(&out.stdout)
                .trim_end_matches('\n')
                .to_owned()
        })
    };
    let Some(list) = nm(&[
        "-t",
        "-e",
        "no",
        "-f",
        "UUID,TYPE",
        "connection",
        "show",
        "--active",
    ]) else {
        return false;
    };
    for line in list.lines() {
        let Some((uuid, kind)) = line.split_once(':') else {
            continue;
        };
        if !matches!(kind, "wifi" | "802-11-wireless") || !valid_uuid(uuid) {
            continue;
        }
        if let Some(data) = nm(&[
            "-e",
            "no",
            "-g",
            "802-11-wireless.ssid,802-11-wireless.mode",
            "connection",
            "show",
            "uuid",
            uuid,
        ]) {
            if let Some((actual, mode)) = data.split_once('\n') {
                if ssid == actual && ap == (mode == "ap") {
                    return nm(&["connection", "down", "uuid", uuid]).is_some();
                }
            }
        }
    }
    false
}
fn valid_uuid(id: &str) -> bool {
    id.len() == 36
        && id.bytes().enumerate().all(|(i, b)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                b == b'-'
            } else {
                b.is_ascii_hexdigit()
            }
        })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn credentials_and_ids() {
        assert!(valid_uuid("ca978112-ca1b-4dca-8fc2-31b39a23dc4d"));
        assert!(!valid_uuid("--help"));
        assert!(!valid_ssid("wifi\nextra"));
        assert!(!hotspot(Path::new("/invalid"), "demo", "12345678\r"));
    }
    #[test]
    fn wired_state_survives_unavailable_ports_and_a_disabled_wifi_radio() {
        let adapters = Adapters::from_nm(
            "en0:ethernet:connected\nen1:ethernet:disconnected\nwlan0:wifi:unavailable",
        );
        assert!(adapters.wired && adapters.wifi);
        assert_eq!(adapters.ethernet, "en0");
        let adapters = Adapters::from_nm("en0:ethernet:disconnected\np2p0:wifi-p2p:disconnected");
        assert!(!adapters.wired && !adapters.wifi);
        assert_eq!(adapters.ethernet, "en0");
    }
}
