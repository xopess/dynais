//! Read Linux capabilities once, before starting either Qt event loop.
//! External display brightness is discovered separately by the daemon.
use crate::desktop::which_bin;
use std::{fs, path::Path, process::Command, sync::OnceLock};

#[derive(Clone, Copy, Debug, Default, serde::Serialize)]
pub struct Hardware {
    pub has_battery: bool,
    pub has_backlight: bool,
    pub has_power_profiles: bool,
    pub is_laptop: bool,
}

fn attribute(path: &Path, name: &str) -> Option<String> {
    fs::read_to_string(path.join(name))
        .ok()
        .map(|s| s.trim().to_owned())
}

pub fn system_battery(path: &Path) -> bool {
    attribute(path, "type").as_deref() == Some("Battery")
        && attribute(path, "scope").as_deref() != Some("Device")
        && attribute(path, "present").as_deref() != Some("0")
}

fn power_profiles_service() -> bool {
    let Some(bus) = which_bin("dbus-send") else {
        return false;
    };
    [
        "org.freedesktop.UPower.PowerProfiles",
        "net.hadess.PowerProfiles",
    ]
    .iter()
    .any(|name| {
        Command::new(&bus)
            .args([
                "--system",
                "--print-reply",
                "--reply-timeout=250",
                "--dest=org.freedesktop.DBus",
                "/org/freedesktop/DBus",
                "org.freedesktop.DBus.NameHasOwner",
                &format!("string:{name}"),
            ])
            .output()
            .is_ok_and(|out| out.status.success() && out.stdout.ends_with(b"boolean true\n"))
    })
}

pub fn hardware() -> &'static Hardware {
    static MACHINE: OnceLock<Hardware> = OnceLock::new();
    MACHINE.get_or_init(|| {
        Hardware::detect(Path::new("/sys"), || {
            which_bin("powerprofilesctl").is_some() || power_profiles_service()
        })
    })
}

impl Hardware {
    fn detect(sys: &Path, profiles: impl FnOnce() -> bool) -> Self {
        let has_battery = fs::read_dir(sys.join("class/power_supply"))
            .is_ok_and(|entries| entries.flatten().any(|e| system_battery(&e.path())));
        let has_backlight = fs::read_dir(sys.join("class/backlight"))
            .is_ok_and(|entries| entries.flatten().any(|e| e.path().is_dir()));
        let is_laptop = has_battery
            || has_backlight
            || matches!(
                attribute(sys, "class/dmi/id/chassis_type").as_deref(),
                Some("8" | "9" | "10" | "11" | "14" | "30" | "31" | "32")
            );
        Self {
            has_battery,
            has_backlight,
            is_laptop,
            has_power_profiles: sys.join("firmware/acpi/platform_profile").is_file() || profiles(),
        }
    }

    pub fn supports(&self, id: &str) -> bool {
        match id {
            "battery" => self.has_battery,
            "powerprofile" => self.has_power_profiles,
            "brightness" => self.has_backlight,
            _ => true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn desktop_ignores_accessories_empty_bays_and_ac() {
        let tmp = tempfile::tempdir().unwrap();
        let sys = tmp.path();
        for (name, ty, scope, present) in [
            ("mouse", "Battery", "Device", "1"),
            ("BAT0", "Battery", "System", "0"),
            ("AC", "Mains", "System", "1"),
        ] {
            let dir = sys.join("class/power_supply").join(name);
            fs::create_dir_all(&dir).unwrap();
            for (attr, value) in [("type", ty), ("scope", scope), ("present", present)] {
                fs::write(dir.join(attr), format!("{value}\n")).unwrap();
            }
        }
        let hw = Hardware::detect(sys, || false);
        assert!(!hw.is_laptop && !hw.has_backlight && !hw.has_battery);
        assert!(!hw.supports("battery") && !hw.supports("powerprofile"));
        assert!(hw.supports("volume") && hw.supports("timer"));
        assert!(Hardware::detect(sys, || true).has_power_profiles);
    }

    #[test]
    fn mobile_capabilities_are_independent() {
        let tmp = tempfile::tempdir().unwrap();
        let sys = tmp.path();
        fs::create_dir_all(sys.join("class/dmi/id")).unwrap();
        fs::write(sys.join("class/dmi/id/chassis_type"), "31\n").unwrap();
        let tablet = Hardware::detect(sys, || false);
        assert!(tablet.is_laptop && !tablet.has_backlight && !tablet.has_battery);
        fs::write(sys.join("class/dmi/id/chassis_type"), "3").unwrap();
        fs::create_dir_all(sys.join("class/backlight/panel")).unwrap();
        let panel = Hardware::detect(sys, || false);
        assert!(panel.is_laptop && panel.has_backlight && !panel.has_battery);
        fs::create_dir_all(sys.join("class/power_supply/BAT1")).unwrap();
        fs::write(sys.join("class/power_supply/BAT1/type"), "Battery\n").unwrap();
        fs::create_dir_all(sys.join("firmware/acpi")).unwrap();
        fs::write(sys.join("firmware/acpi/platform_profile"), "balanced").unwrap();
        let laptop = Hardware::detect(sys, || false);
        assert!(laptop.has_battery && laptop.has_backlight && laptop.has_power_profiles);
        fs::remove_dir(sys.join("class/backlight/panel")).unwrap();
        let battery = Hardware::detect(sys, || false);
        assert!(battery.is_laptop && battery.has_battery && !battery.has_backlight);
    }
}
