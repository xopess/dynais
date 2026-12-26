use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::env;
use std::ffi::CString;
use std::process::{Command, Stdio};

use dynais_core::desktop::which_bin;

mod mutter;
pub mod profiles;
use crate::ffi::qt_mutter_apply;

fn cmd_c(bin: &std::path::Path) -> Command {
    let mut c = Command::new(bin);
    c.env("LC_ALL", "C");
    c
}

#[derive(Clone, Debug)]
struct ModeEntry {
    id: String,
    width: i32,
    height: i32,
    hz: f64,
    hz_label: String,
    is_vrr: bool,
}

#[derive(Clone, Debug)]
struct OutputEntry {
    backend: String,
    name: String,
    cur_res: String,
    cur_hz_num: f64,
    cur_hz_label: String,
    cur_mode_id: String,
    cur_rot: String, // "normal" | "left" | "right" | "inverted"
    modes: Vec<ModeEntry>,
}

fn fmt_hz(raw_hz: f64) -> (f64, String) {
    let hz = if raw_hz > 1000.0 { raw_hz / 1000.0 } else { raw_hz };
    let rounded = hz.round() as i32;
    (hz, format!("{} Hz", rounded.max(1)))
}

fn filter_unsafe_low_modes(modes: &mut Vec<ModeEntry>) {
    let has_modern = modes.iter().any(|m| m.width >= 1024 && m.height >= 720);
    if has_modern {
        modes.retain(|m| m.width >= 800 && m.height >= 600);
    }
}

fn parse_mode_and_scale(mode_id: &str) -> (&str, Option<f64>) {
    if let Some((base, sc_s)) = mode_id.split_once("|scale=") {
        let sc = sc_s.trim().parse::<f64>().ok().filter(|&v| (0.5..=4.0).contains(&v));
        (base, sc)
    } else {
        (mode_id, None)
    }
}

fn expand_wayland_scaled_modes(
    raw_modes: &[ModeEntry],
    cur_hw_id: &str,
    cur_scale: f64,
    allowed_scales: &[f64],
) -> (Vec<ModeEntry>, String, f64, String, String) {
    let mut base_modes = raw_modes.to_vec();
    filter_unsafe_low_modes(&mut base_modes);

    // Count distinct hardware resolutions
    let mut unique_hw_res: Vec<(i32, i32)> = Vec::new();
    for m in &base_modes {
        if !unique_hw_res.contains(&(m.width, m.height)) {
            unique_hw_res.push((m.width, m.height));
        }
    }
    unique_hw_res.sort_by_key(|&(w, h)| std::cmp::Reverse(w as i64 * h as i64));

    let mut out_modes = Vec::new();
    let mut cur_res = String::new();
    let mut cur_hz_num = 60.0;
    let mut cur_hz_lbl = "60 Hz".to_string();
    let mut cur_full_id = String::new();

    // Ensure current scale is included in scales list
    let mut scales: Vec<f64> = Vec::new();
    for &s in allowed_scales {
        if (0.5..=4.0).contains(&s) && !scales.iter().any(|&x| (x - s).abs() < 0.02) {
            scales.push(s);
        }
    }
    if (0.5..=4.0).contains(&cur_scale) && !scales.iter().any(|&x| (x - cur_scale).abs() < 0.02) {
        scales.push(cur_scale);
    }
    if scales.is_empty() {
        scales.push(1.0);
    }
    scales.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));

    let Some(&(nat_w, nat_h)) = unique_hw_res.first() else {
        return (out_modes, cur_res, cur_hz_num, cur_hz_lbl, cur_full_id);
    };

    // 1. Add all real hardware modes at scale 1.0 (or cur_scale if multi-res monitor is scaled)
    for m in &base_modes {
        let is_nat = m.width == nat_w && m.height == nat_h;
        if is_nat && unique_hw_res.len() <= 2 && scales.len() > 1 {
            // Native panel resolution will be expanded across all scales below!
            continue;
        }
        let eff_scale = if (cur_scale - 1.0).abs() > 0.02 && !cur_hw_id.is_empty() && m.id == cur_hw_id {
            cur_scale
        } else {
            1.0
        };
        let ew = ((m.width as f64) / eff_scale).round() as i32;
        let eh = ((m.height as f64) / eff_scale).round() as i32;
        let full_id = format!("{}|scale={}", m.id, eff_scale);
        if !cur_hw_id.is_empty() && m.id == cur_hw_id {
            cur_res = format!("{}x{}", ew, eh);
            cur_hz_num = m.hz;
            cur_hz_lbl = m.hz_label.clone();
            cur_full_id = full_id.clone();
        }
        out_modes.push(ModeEntry {
            id: full_id,
            width: ew,
            height: eh,
            hz: m.hz,
            hz_label: m.hz_label.clone(),
            is_vrr: m.is_vrr,
        });
    }

    // 2. For single-resolution Wayland panels (like eDP-1 1920x1200), synthesize safe compositor-scaled resolutions!
    if unique_hw_res.len() <= 2 && scales.len() > 1 {
        let nat_modes: Vec<&ModeEntry> = base_modes
            .iter()
            .filter(|m| m.width == nat_w && m.height == nat_h)
            .collect();
        for &sc in &scales {
            let ew = ((nat_w as f64) / sc).round() as i32;
            let eh = ((nat_h as f64) / sc).round() as i32;
            if ew < 800 || eh < 540 {
                continue;
            }
            let is_cur_scale = (sc - cur_scale).abs() < 0.03;
            for nm in &nat_modes {
                let full_id = format!("{}|scale={}", nm.id, sc);
                if is_cur_scale && !cur_hw_id.is_empty() && nm.id == cur_hw_id {
                    cur_res = format!("{}x{}", ew, eh);
                    cur_hz_num = nm.hz;
                    cur_hz_lbl = nm.hz_label.clone();
                    cur_full_id = full_id.clone();
                }
                out_modes.push(ModeEntry {
                    id: full_id,
                    width: ew,
                    height: eh,
                    hz: nm.hz,
                    hz_label: nm.hz_label.clone(),
                    is_vrr: nm.is_vrr,
                });
            }
        }
    }

    if cur_res.is_empty() {
        if let Some(first) = out_modes.first() {
            cur_res = format!("{}x{}", first.width, first.height);
            cur_hz_num = first.hz;
            cur_hz_lbl = first.hz_label.clone();
            cur_full_id = first.id.clone();
        }
    }

    (out_modes, cur_res, cur_hz_num, cur_hz_lbl, cur_full_id)
}

fn outputs_to_json(outputs: &[OutputEntry]) -> Vec<Value> {
    let mut arr = Vec::new();
    for out in outputs {
        let mut by_res: BTreeMap<(i32, i32), Vec<&ModeEntry>> = BTreeMap::new();
        for m in &out.modes {
            if m.width > 0 && m.height > 0 {
                by_res.entry((m.width, m.height)).or_default().push(m);
            }
        }
        let mut res_keys: Vec<(i32, i32)> = by_res.keys().copied().collect();
        res_keys.sort_by(|a, b| {
            (b.0 as i64 * b.1 as i64)
                .cmp(&(a.0 as i64 * a.1 as i64))
                .then_with(|| b.0.cmp(&a.0))
        });

        let mut resolutions = Vec::new();
        for (w, h) in res_keys {
            let res_str = format!("{}x{}", w, h);
            let mut mlist = by_res.remove(&(w, h)).unwrap_or_default();
            // Sort descending by Hz, preferring non-VRR standard modes before VRR duplicates
            mlist.sort_by(|a, b| {
                b.hz.partial_cmp(&a.hz)
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then_with(|| a.is_vrr.cmp(&b.is_vrr))
            });
            let mut rates = Vec::new();
            let mut seen_lbl: Vec<String> = Vec::new();
            for m in mlist {
                if !seen_lbl.contains(&m.hz_label) {
                    seen_lbl.push(m.hz_label.clone());
                    // If the current active mode happens to be the VRR variant of this Hz, preserve cur_mode_id
                    let mode_id_to_use = if res_str == out.cur_res
                        && m.hz_label == out.cur_hz_label
                        && !out.cur_mode_id.is_empty()
                    {
                        out.cur_mode_id.clone()
                    } else {
                        m.id.clone()
                    };
                    rates.push(json!({
                        "label": m.hz_label,
                        "hz": (m.hz * 100.0).round() / 100.0,
                        "modeId": mode_id_to_use,
                    }));
                }
            }
            resolutions.push(json!({
                "res": res_str,
                "rates": rates,
            }));
        }

        arr.push(json!({
            "backend": out.backend,
            "name": out.name,
            "curRes": out.cur_res,
            "curHz": out.cur_hz_label,
            "curHzNum": (out.cur_hz_num * 100.0).round() / 100.0,
            "curModeId": out.cur_mode_id,
            "curRot": out.cur_rot,
            "resolutions": resolutions,
        }));
    }
    arr
}

fn query_kscreen_doctor() -> Option<Vec<Value>> {
    let bin = which_bin("kscreen-doctor")?;
    let out = cmd_c(&bin)
        .arg("-j")
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let root: Value = serde_json::from_slice(&out.stdout).ok()?;
    kscreen_outputs(root.get("outputs")?.as_array()?)
}

fn kscreen_outputs(outs: &[Value]) -> Option<Vec<Value>> {
    let mut res = Vec::new();
    for o in outs {
        let connected = o.get("connected").and_then(|v| v.as_bool()).unwrap_or(false);
        let enabled = o.get("enabled").and_then(|v| v.as_bool()).unwrap_or(true);
        if !connected {
            continue;
        }
        let name = o.get("name").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
        if name.is_empty() {
            continue;
        }
        let cur_hw_id = o
            .get("currentModeId")
            .and_then(|v| v.as_str().map(String::from).or_else(|| v.as_i64().map(|n| n.to_string())))
            .unwrap_or_default();
        let cur_scale = o.get("scale").and_then(|v| v.as_f64()).unwrap_or(1.0);
        let rot_num = o.get("rotation").and_then(|v| v.as_i64()).unwrap_or(1);
        let cur_rot = match rot_num {
            2 => "left",
            4 => "inverted",
            8 => "right",
            _ => "normal",
        }
        .to_string();

        let mut raw_modes = Vec::new();
        if let Some(marr) = o.get("modes").and_then(|v| v.as_array()) {
            for m in marr {
                let id = m
                    .get("id")
                    .and_then(|v| v.as_str().map(String::from).or_else(|| v.as_i64().map(|n| n.to_string())))
                    .unwrap_or_default();
                let sz = m.get("size");
                let w = sz.and_then(|s| s.get("width")).and_then(|v| v.as_i64()).unwrap_or(0) as i32;
                let h = sz.and_then(|s| s.get("height")).and_then(|v| v.as_i64()).unwrap_or(0) as i32;
                let raw_hz = m.get("refreshRate").and_then(|v| v.as_f64()).unwrap_or(60.0);
                if w <= 0 || h <= 0 {
                    continue;
                }
                let (hz, hz_label) = fmt_hz(raw_hz);
                raw_modes.push(ModeEntry {
                    id,
                    width: w,
                    height: h,
                    hz,
                    hz_label,
                    is_vrr: false,
                });
            }
        }
        if raw_modes.is_empty() {
            continue;
        }
        let kde_scales = [1.0, 1.1, 1.25, 1.333333, 1.5, 1.75, 2.0];
        let (modes, cur_res, cur_hz_num, cur_hz_label, cur_mode_id) =
            expand_wayland_scaled_modes(&raw_modes, &cur_hw_id, cur_scale, &kde_scales);

        if !modes.is_empty() {
            let active_mode = raw_modes.iter().find(|m| m.id == cur_hw_id)
                .or_else(|| raw_modes.iter().find(|m| Some(m.id.as_str()) == o["preferredModes"][0].as_str()))
                .unwrap_or(&raw_modes[0]);
            let panel_width = if matches!(rot_num, 2 | 8 | 32 | 128) { active_mode.height } else { active_mode.width };
            let entry = OutputEntry {
                backend: "kscreen".to_string(),
                name,
                cur_res,
                cur_hz_num,
                cur_hz_label,
                cur_mode_id,
                cur_rot,
                modes,
            };
            let mut obj = outputs_to_json(std::slice::from_ref(&entry)).remove(0);
            obj["enabled"] = json!(enabled);
            obj["primary"] = json!(o["priority"] == 1);
            obj["priority"] = o["priority"].clone();
            obj["outputId"] = o["id"].clone();
            obj["mirrorId"] = o["replicationSource"].clone();
            obj["position"] = o["pos"].clone();
            obj["logicalWidth"] = json!((f64::from(panel_width) / cur_scale.max(0.1)).round() as i64);
            let panel_height=if matches!(rot_num,2|8|32|128){active_mode.width}else{active_mode.height};
            obj["logicalHeight"]=json!((f64::from(panel_height)/cur_scale.max(0.1)).round() as i64);
            if o["capabilities"].as_u64().is_none_or(|flags|flags & 2 != 0){
                if let Some(n)=o["vrrPolicy"].as_u64().filter(|n|*n<=2){
                    obj["vrr"]=json!(n);
                }
            }
            // KScreen serializes hdr (including false) only on HDR-capable outputs.
            obj["hdr"] = o["hdr"].clone();
            res.push(obj);
        }
    }
    if res.is_empty() { None } else { Some(res) }
}

fn hypr_spec(outputs: &[Value], name: &str, size: &str, hz: f64, scale: Option<f64>, turn: i64) -> Option<String> {
    if name.is_empty() || name.contains([',', ';', '\n', '\r']) || !hz.is_finite() ||
        !size.split_once('x').is_some_and(|(w,h)| [w,h].iter().all(|n| n.parse::<u32>().is_ok_and(|v| v > 0))) {
        return None;
    }
    let output = outputs.iter().find(|o| o["name"].as_str() == Some(name))?;
    let (x,y) = (output["x"].as_i64()?,output["y"].as_i64()?);
    let scale = scale.or_else(|| output["scale"].as_f64()).filter(|n| (0.5..=4.0).contains(n))?;
    let transform = (output["transform"].as_i64().unwrap_or_default() & 4) | (turn & 3);
    Some(format!("{name},{size}@{hz:.2},{x}x{y},{scale},transform,{transform}"))
}

#[test]
fn hypr_keeps_position_flip_and_fractional_scale() {
    let live = [json!({"name":"DP-2","x":-2560,"y":128,"scale":1.333333,"transform":5})];
    assert_eq!(hypr_spec(&live,"DP-2","2560x1440",60.0,None,3).as_deref(),
               Some("DP-2,2560x1440@60.00,-2560x128,1.333333,transform,7"));
    assert!(hypr_spec(&live,"unplugged","1280x720",60.0,Some(1.0),0).is_none());
    assert_eq!(parse_mode_and_scale("mode|scale=1.333333").1,Some(1.333333));
}

fn query_hyprland() -> Option<Vec<OutputEntry>> {
    env::var_os("HYPRLAND_INSTANCE_SIGNATURE")?;
    let bin = which_bin("hyprctl")?;
    let out = cmd_c(&bin)
        .args(["-j", "monitors"])
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let arr: Vec<Value> = serde_json::from_slice(&out.stdout).ok()?;
    let mut res = Vec::new();
    for o in arr {
        let name = o.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string();
        if name.is_empty() {
            continue;
        }
        let cw = o.get("width").and_then(|v| v.as_i64()).unwrap_or(1920) as i32;
        let ch = o.get("height").and_then(|v| v.as_i64()).unwrap_or(1080) as i32;
        let chz = o.get("refreshRate").and_then(|v| v.as_f64()).unwrap_or(60.0);
        let cur_scale = o.get("scale").and_then(|v| v.as_f64()).unwrap_or(1.0);
        let (cur_hz_f, cur_hz_lbl_init) = fmt_hz(chz);
        let cur_hw_id = format!("{}x{}@{:.2}", cw, ch, cur_hz_f);
        let tr = o.get("transform").and_then(|v| v.as_i64()).unwrap_or(0);
        let cur_rot = match tr & 3 {
            1 => "left",
            2 => "inverted",
            3 => "right",
            _ => "normal",
        }
        .to_string();

        let mut raw_modes = Vec::new();
        if let Some(av) = o.get("availableModes").and_then(|v| v.as_array()) {
            for ms in av.iter().filter_map(|v| v.as_str()) {
                if let Some((wh, hz_part)) = ms.split_once('@') {
                    if let Some((ws, hs)) = wh.split_once('x') {
                        if let (Ok(w), Ok(h)) = (ws.trim().parse::<i32>(), hs.trim().parse::<i32>()) {
                            let hzf = hz_part
                                .trim_end_matches("Hz")
                                .trim()
                                .parse::<f64>()
                                .unwrap_or(60.0);
                            let (hz, hz_label) = fmt_hz(hzf);
                            raw_modes.push(ModeEntry {
                                id: format!("{}x{}@{:.2}", w, h, hz),
                                width: w,
                                height: h,
                                hz,
                                hz_label,
                                is_vrr: false,
                            });
                        }
                    }
                }
            }
        }
        if raw_modes.is_empty() {
            raw_modes.push(ModeEntry {
                id: cur_hw_id.clone(),
                width: cw,
                height: ch,
                hz: cur_hz_f,
                hz_label: cur_hz_lbl_init,
                is_vrr: false,
            });
        }
        let scales = [1.0, 1.25, 1.333333, 1.5, 2.0];
        let (modes, cur_res, cur_hz_num, cur_hz_label, cur_mode_id) =
            expand_wayland_scaled_modes(&raw_modes, &cur_hw_id, cur_scale, &scales);
        if !modes.is_empty() {
            res.push(OutputEntry {
                backend: "hyprland".to_string(),
                name,
                cur_res,
                cur_hz_num,
                cur_hz_label,
                cur_mode_id,
                cur_rot,
                modes,
            });
        }
    }
    if res.is_empty() { None } else { Some(res) }
}

fn query_wlr_randr() -> Option<Vec<OutputEntry>> {
    let bin = which_bin("wlr-randr")?;
    let out = cmd_c(&bin)
        .arg("--json")
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let arr: Vec<Value> = serde_json::from_slice(&out.stdout).ok()?;
    let mut res = Vec::new();
    for o in arr {
        if !o.get("enabled").and_then(|v| v.as_bool()).unwrap_or(true) {
            continue;
        }
        let name = o.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string();
        if name.is_empty() {
            continue;
        }
        let cur_scale = o.get("scale").and_then(|v| v.as_f64()).unwrap_or(1.0);
        let tr_s = o.get("transform").and_then(|v| v.as_str()).unwrap_or("normal");
        let cur_rot = match tr_s {
            "90" => "left",
            "180" => "inverted",
            "270" => "right",
            _ => "normal",
        }
        .to_string();
        let mut raw_modes = Vec::new();
        let mut cur_hw_id = String::new();
        if let Some(marr) = o.get("modes").and_then(|v| v.as_array()) {
            for m in marr {
                let w = m.get("width").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
                let h = m.get("height").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
                let raw_hz = m.get("refresh").and_then(|v| v.as_f64()).unwrap_or(60.0);
                let is_cur = m.get("current").and_then(|v| v.as_bool()).unwrap_or(false);
                if w <= 0 || h <= 0 {
                    continue;
                }
                let (hz, hz_label) = fmt_hz(raw_hz);
                let id = format!("{}x{}@{:.3}", w, h, hz);
                if is_cur {
                    cur_hw_id = id.clone();
                }
                raw_modes.push(ModeEntry {
                    id,
                    width: w,
                    height: h,
                    hz,
                    hz_label,
                    is_vrr: false,
                });
            }
        }
        if !raw_modes.is_empty() {
            let scales = [1.0, 1.25, 1.5, 2.0];
            let (modes, cur_res, cur_hz_num, cur_hz_label, cur_mode_id) =
                expand_wayland_scaled_modes(&raw_modes, &cur_hw_id, cur_scale, &scales);
            if !modes.is_empty() {
                res.push(OutputEntry {
                    backend: "wlr-randr".to_string(),
                    name,
                    cur_res,
                    cur_hz_num,
                    cur_hz_label,
                    cur_mode_id,
                    cur_rot,
                    modes,
                });
            }
        }
    }
    if res.is_empty() { None } else { Some(res) }
}

fn query_xrandr() -> Option<Vec<OutputEntry>> {
    // Do NOT use xrandr on Wayland sessions (XWayland xrandr is read-only and fakes 60Hz!)
    if env::var("XDG_SESSION_TYPE")
        .unwrap_or_default()
        .eq_ignore_ascii_case("wayland")
    {
        return None;
    }
    let bin = which_bin("xrandr")?;
    let out = cmd_c(&bin)
        .arg("--query")
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let txt = String::from_utf8_lossy(&out.stdout);
    let mut res = Vec::new();
    let mut cur_out: Option<OutputEntry> = None;

    for line in txt.lines() {
        if !line.starts_with(' ') && !line.starts_with('\t') {
            if let Some(mut fin) = cur_out.take() {
                filter_unsafe_low_modes(&mut fin.modes);
                if !fin.modes.is_empty() {
                    res.push(fin);
                }
            }
            if line.contains(" connected") {
                let name = line.split_whitespace().next().unwrap_or("").to_string();
                let before_paren = line.split('(').next().unwrap_or("");
                let cur_rot = if before_paren.contains(" left") {
                    "left"
                } else if before_paren.contains(" right") {
                    "right"
                } else if before_paren.contains(" inverted") {
                    "inverted"
                } else {
                    "normal"
                }
                .to_string();
                cur_out = Some(OutputEntry {
                    backend: "xrandr".to_string(),
                    name,
                    cur_res: String::new(),
                    cur_hz_num: 60.0,
                    cur_hz_label: String::new(),
                    cur_mode_id: String::new(),
                    cur_rot,
                    modes: Vec::new(),
                });
            }
        } else if let Some(ref mut o) = cur_out {
            let cols: Vec<&str> = line.split_whitespace().collect();
            if cols.len() >= 2 {
                if let Some((ws, hs)) = cols[0].split_once('x') {
                    if let (Ok(w), Ok(h)) = (ws.parse::<i32>(), hs.parse::<i32>()) {
                        for rate_tok in &cols[1..] {
                            let is_cur = rate_tok.contains('*');
                            let clean: String = rate_tok
                                .chars()
                                .filter(|c| c.is_ascii_digit() || *c == '.')
                                .collect();
                            if let Ok(hzf) = clean.parse::<f64>() {
                                let (hz, hz_label) = fmt_hz(hzf);
                                let id = format!("{}x{}@{:.2}", w, h, hz);
                                if is_cur {
                                    o.cur_res = format!("{}x{}", w, h);
                                    o.cur_hz_num = hz;
                                    o.cur_hz_label = hz_label.clone();
                                    o.cur_mode_id = id.clone();
                                }
                                o.modes.push(ModeEntry {
                                    id,
                                    width: w,
                                    height: h,
                                    hz,
                                    hz_label,
                                    is_vrr: false,
                                });
                            }
                        }
                    }
                }
            }
        }
    }
    if let Some(mut fin) = cur_out.take() {
        filter_unsafe_low_modes(&mut fin.modes);
        if !fin.modes.is_empty() {
            res.push(fin);
        }
    }
    if res.is_empty() { None } else { Some(res) }
}

pub fn collect_displays_json() -> Vec<Value> {
    let session = env::var("XDG_SESSION_TYPE").unwrap_or_default().to_lowercase();
    let de = env::var("XDG_CURRENT_DESKTOP").unwrap_or_default().to_lowercase();

    // 1. GNOME / Ubuntu / Budgie / Cinnamon (Mutter / Muffin DisplayConfig D-Bus — Wayland & X11!)
    if de.contains("gnome") || de.contains("ubuntu") || de.contains("budgie") {
        if let Some(outs) = mutter::query() {
            return outs;
        }
    }

    // 2. KDE Plasma (Wayland & X11)
    if de.contains("kde") || de.contains("plasma") {
        if let Some(outs) = query_kscreen_doctor() {
            return outs;
        }
    }

    // 3. Hyprland / Sway / wlroots Wayland
    if session == "wayland" {
        if let Some(outs) = query_hyprland() {
            return outputs_to_json(&outs);
        }
        if let Some(outs) = query_wlr_randr() {
            return outputs_to_json(&outs);
        }
        if let Some(outs) = mutter::query() {
            return outs;
        }
        if let Some(outs) = query_kscreen_doctor() {
            return outs;
        }
    }

    // 4. Universal X11 desktops (XFCE, MATE, i3, Awesome, Openbox, Cinnamon X11, etc.)
    if let Some(outs) = query_xrandr() {
        return outputs_to_json(&outs);
    }
    if let Some(outs) = mutter::query() {
        return outs;
    }
    if let Some(outs) = query_kscreen_doctor() {
        return outs;
    }
    Vec::new()
}

pub fn apply_display_config(
    backend: &str,
    output_name: &str,
    res_wh: &str,
    hz: f64,
    mode_id: &str,
    rotation: &str,
) -> bool {
    let out = output_name.trim();
    if out.is_empty() {
        return false;
    }
    let rot = match rotation {
        "left" | "right" | "inverted" => rotation,
        _ => "normal",
    };
    let (hw_mode_id, scale_opt) = parse_mode_and_scale(mode_id);

    match backend {
        "mutter" => {
            let transform_u: u32 = match rot {
                "left" => 1,
                "inverted" => 2,
                "right" => 3,
                _ => 0,
            };
            let sc = scale_opt.unwrap_or(1.0);
            if let (Ok(c_out), Ok(c_mid)) = (CString::new(out), CString::new(hw_mode_id)) {
                return unsafe { qt_mutter_apply(c_out.as_ptr(), c_mid.as_ptr(), sc, transform_u) };
            }
            false
        }
        "kscreen" => {
            if let Some(bin) = which_bin("kscreen-doctor") {
                let mut args = Vec::new();
                if !hw_mode_id.is_empty() {
                    args.push(format!("output.{}.mode.{}", out, hw_mode_id));
                }
                if let Some(sc) = scale_opt {
                    args.push(format!("output.{}.scale.{}", out, sc));
                }
                args.push(format!("output.{}.rotation.{}", out, rot));
                return cmd_c(&bin)
                    .args(&args)
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status()
                    .map(|s| s.success())
                    .unwrap_or(false);
            }
            false
        }
        "hyprland" => {
            if let Some(bin) = which_bin("hyprctl") {
                let tr = match rot {
                    "left" => 1,
                    "inverted" => 2,
                    "right" => 3,
                    _ => 0,
                };
                let hw_wh = hw_mode_id
                    .split_once('@')
                    .map(|(wh, _)| wh)
                    .filter(|s| !s.is_empty())
                    .unwrap_or(res_wh);
                // Read at apply time, including when reverting a timed-out change.
                let Ok(live) = cmd_c(&bin).args(["-j", "monitors"]).output() else { return false };
                if !live.status.success() { return false; }
                let Ok(outputs) = serde_json::from_slice::<Vec<Value>>(&live.stdout) else { return false };
                let Some(spec) = hypr_spec(&outputs, out, hw_wh, hz, scale_opt, tr) else { return false };
                return cmd_c(&bin)
                    .args(["keyword", "monitor", &spec])
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status()
                    .map(|s| s.success())
                    .unwrap_or(false);
            }
            false
        }
        "wlr-randr" => {
            if let Some(bin) = which_bin("wlr-randr") {
                let tr = match rot {
                    "left" => "90",
                    "inverted" => "180",
                    "right" => "270",
                    _ => "normal",
                };
                let mode_arg = if !hw_mode_id.is_empty() {
                    hw_mode_id.to_string()
                } else {
                    format!("{}@{:.2}Hz", res_wh, hz)
                };
                let sc_str = scale_opt.unwrap_or(1.0).to_string();
                return cmd_c(&bin)
                    .args([
                        "--output", out, "--mode", &mode_arg, "--scale", &sc_str, "--transform", tr,
                    ])
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status()
                    .map(|s| s.success())
                    .unwrap_or(false);
            }
            false
        }
        _ => {
            if let Some(bin) = which_bin("xrandr") {
                let mut args = vec!["--output".to_string(), out.to_string()];
                if !res_wh.is_empty() {
                    args.push("--mode".to_string());
                    args.push(res_wh.to_string());
                }
                if hz > 1.0 {
                    args.push("--rate".to_string());
                    args.push(format!("{:.2}", hz));
                }
                args.push("--rotate".to_string());
                args.push(rot.to_string());
                return cmd_c(&bin)
                    .args(&args)
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status()
                    .map(|s| s.success())
                    .unwrap_or(false);
            }
            false
        }
    }
}

#[derive(Clone, Debug)]
pub enum DisplayChange {
    Mode { backend: String, name: String, resolution: String, hz: f64, mode_id: String, rotation: String },
    KScreen(Vec<String>),
    Mutter(mutter::Change),
}

impl DisplayChange {
    pub fn apply(&self) -> bool {
        match self {
            Self::Mode { backend, name, resolution, hz, mode_id, rotation } =>
                apply_display_config(backend, name, resolution, *hz, mode_id, rotation),
            Self::Mutter(change) => change.apply(),
            Self::KScreen(args) => which_bin("kscreen-doctor").is_some_and(|bin|
                cmd_c(&bin).args(args).status().is_ok_and(|status| status.success())),
        }
    }
}

// Build both halves from the same configuration; the compositor receives one atomic command.
pub fn output_change(outputs: &[Value], name: &str, action: &str) -> Option<(DisplayChange, DisplayChange)> {
    let target = outputs.iter().find(|o| o["name"] == name)?;
    if let Some(pos)=action.strip_prefix("move:"){
        let plan=profiles::moved(outputs,name,pos)?;
        return profiles::plan(outputs,&plan);
    }
    if target["backend"] == "mutter" { return mutter::plan(name, action); }
    if target["backend"] != "kscreen" { return None; }
    let mut apply = Vec::new();
    let mut undo = Vec::new();
    match action {
        "vrr-on" | "vrr-off" | "vrr-auto" if target["enabled"]==true=>{
            let old=target["vrr"].as_u64()? as usize;
            let desired=match action {"vrr-on"=>1,"vrr-auto"=>2,_=>0};
            if old==desired{return None;}
            apply.push(profiles::vrr(name,desired)?);
            undo.push(profiles::vrr(name,old)?);
        }
        "hdr-on" | "hdr-off" => {
            let old = target["hdr"].as_bool()?;
            let on = action == "hdr-on";
            if !target["enabled"].as_bool()? || old == on { return None; }
            let hdr = |on| format!("output.{name}.hdr.{}", if on { "enable" } else { "disable" });
            apply.push(hdr(on));
            undo.push(hdr(old));
        }
        "primary" if outputs.len() > 1 && target["enabled"] == true && target["primary"] != true && target["mirrorId"] == 0 => {
            let priority = target["priority"].as_u64()?;
            let previous_primary = outputs.iter().find(|o| o["primary"] == true)?["name"].as_str()?;
            apply.push(format!("output.{name}.priority.1"));
            undo.push(if priority > 0 {
                format!("output.{name}.priority.{priority}")
            } else {
                format!("output.{previous_primary}.priority.1")
            });
        }
        "extend" | "mirror" if outputs.len() > 1 => {
            let source = outputs.iter().find(|o| o["primary"] == true && o["enabled"] == true)?;
            let source_id = source["outputId"].as_i64()?;
            let source_name = source["name"].as_str()?;
            let mut right = outputs.iter().filter(|o| o["enabled"] == true && o["mirrorId"] == 0)
                .filter_map(|o| Some(o["position"]["x"].as_i64()? + o["logicalWidth"].as_i64()?)).max()?;
            let top = source["position"]["y"].as_i64()?;
            for out in outputs {
                if out["outputId"] == source_id { continue; }
                let prefix = format!("output.{}.", out["name"].as_str()?);
                let active = out["enabled"].as_bool()?;
                let old_source = out["mirrorId"].as_i64()?;
                if !active {
                    apply.push(format!("{prefix}enable"));
                    undo.push(format!("{prefix}disable"));
                }
                let desired = if action == "mirror" { source_id } else { 0 };
                if old_source != desired {
                    let previous = if old_source == 0 { "none" } else {
                        outputs.iter().find(|o| o["outputId"] == old_source)?["name"].as_str()?
                    };
                    let new_source = if desired == 0 { "none" } else { source_name };
                    apply.push(format!("{prefix}mirror.{new_source}"));
                    undo.push(format!("{prefix}mirror.{previous}"));
                }
                if action == "extend" && (!active || old_source != 0) {
                    apply.push(format!("{prefix}position.{right},{top}"));
                    right += out["logicalWidth"].as_i64()?;
                }
                if active && (old_source != desired) {
                    let x = out["position"]["x"].as_i64()?;
                    let y = out["position"]["y"].as_i64()?;
                    undo.push(format!("{prefix}position.{x},{y}"));
                }
            }
        }
        _ => return None,
    }
    if apply.is_empty() { return None; }
    Some((DisplayChange::KScreen(apply), DisplayChange::KScreen(undo)))
}

#[cfg(test)]
mod output_option_tests {
    use super::*;

    fn connector(id: i32, name: &str) -> Value {
        json!({"name":name,"id":id,"connected":true,"enabled":true,"priority":id,
            "pos":{"x":(id-1)*960,"y":0},"replicationSource":0,"currentModeId":"1","scale":2,
            "modes":[{"id":"1","size":{"width":1920,"height":1080},"refreshRate":60}]})
    }

    fn commands(change: DisplayChange) -> Vec<String> {
        match change {
            DisplayChange::KScreen(args) => args,
            _ => panic!("expected a KScreen output option"),
        }
    }

    #[test]
    fn monitor_drag_vrr_and_layout_restore(){
        let mut left=connector(1,"panel");
        left["vrrPolicy"]=json!(2);
        left["capabilities"]=json!(2);
        let rows=kscreen_outputs(&[left,connector(2,"ext")]).unwrap();
        assert_eq!(rows[0]["logicalHeight"],540);
        let (apply,undo)=output_change(&rows,"panel","vrr-on").unwrap();
        assert_eq!(commands(apply),["output.panel.vrrpolicy.always"]);
        assert_eq!(commands(undo),["output.panel.vrrpolicy.automatic"]);
        assert!(output_change(&rows,"ext","vrr-on").is_none());
        assert!(output_change(&rows,"ext","move:30,0").is_none());
        assert!(output_change(&rows,"ext","move:1300,0").is_none());
        let (apply,undo)=output_change(&rows,"ext","move:0,-540").unwrap();
        assert_eq!(commands(apply),["output.panel.position.0,540","output.ext.position.0,0"]);
        assert_eq!(commands(undo),["output.panel.position.0,0","output.ext.position.960,0"]);
        let current=profiles::current(&rows).unwrap();
        assert!(profiles::plan(&rows[..1],&current).is_none());
    }

    #[test]
    fn hdr_requires_a_reported_capability_and_restores_its_original_value() {
        let mut hdmi = connector(1, "HDMI-1");
        hdmi["hdr"] = json!(false);
        let panel = connector(2, "eDP-1");
        let outputs = kscreen_outputs(&[hdmi, panel]).unwrap();
        assert!(output_change(&outputs, "eDP-1", "hdr-on").is_none());
        let (apply, undo) = output_change(&outputs, "HDMI-1", "hdr-on").unwrap();
        assert_eq!(commands(apply), ["output.HDMI-1.hdr.enable"]);
        assert_eq!(commands(undo), ["output.HDMI-1.hdr.disable"]);
        assert!(output_change(&outputs[..1], "HDMI-1", "mirror").is_none());
    }

    #[test]
    fn extension_enables_a_connected_output_and_uses_logical_coordinates() {
        let main = connector(1, "eDP-1");
        let mut external = connector(2, "HDMI-1");
        external["enabled"] = json!(false);
        let outputs = kscreen_outputs(&[main, external]).unwrap();
        let (apply, undo) = output_change(&outputs, "eDP-1", "extend").unwrap();
        assert_eq!(commands(apply), ["output.HDMI-1.enable", "output.HDMI-1.position.960,0"]);
        assert_eq!(commands(undo), ["output.HDMI-1.disable"]);
    }
}
