use dynais_core::desktop::which_bin;
use serde_json::Value;
use std::{
    fs,
    io::Write,
    path::Path,
    process::{Command, Stdio},
};

#[derive(Default)]
pub struct Adapters {
    pub wifi: bool,
    pub ethernet: String,
    pub wired: bool,
    managed: bool,
}

impl Adapters {
    fn from_nm(status: &str) -> Self {
        let mut adapters = Self { managed: true, ..Default::default() };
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

pub fn toggle_wired() {
    let adapters = Adapters::read();
    if adapters.ethernet.is_empty() {
        return;
    }
    let mut cmd = if adapters.managed {
        let Some(bin) = which_bin("nmcli") else { return };
        let mut cmd = Command::new(bin);
        cmd.args([
            "--wait",
            "15",
            "device",
            if adapters.wired { "disconnect" } else { "connect" },
            &adapters.ethernet,
        ]);
        cmd
    } else if let (Some(pkexec), Some(ip)) = (which_bin("pkexec"), which_bin("ip")) {
        let mut cmd = Command::new(pkexec);
        cmd.arg(ip).args([
            "link",
            "set",
            "dev",
            &adapters.ethernet,
            if adapters.wired { "down" } else { "up" },
        ]);
        cmd
    } else {
        return;
    };
    let _ = cmd.output();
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
    let bin = which_bin("nmcli").ok_or("wifi_service_error")?;
    let nm = || {
        let mut cmd = Command::new(&bin);
        cmd.env("LC_ALL", "C");
        cmd
    };
    let Some(form) = credentials else {
        return nm_result(nm().args(["--wait", "35", "dev", "wifi", "connect", ssid]).output());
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
            .args(["--wait", "40", "connection", "up", "uuid", uuid, "passwd-file", "/dev/stdin"])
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
            nm().args(["connection", "modify", "uuid", uuid, "connection.autoconnect", "yes"])
                .output(),
        )
        .map_err(|_| "wifi_save_error");
    }
    let _ = nm().args(["connection", "delete", "uuid", uuid]).output();
    result
}

#[cfg(test)]
mod tests {
    use super::*;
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
