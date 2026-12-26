use super::{
    expand_wayland_scaled_modes, fmt_hz, outputs_to_json, DisplayChange, ModeEntry, OutputEntry,
};
use crate::ffi::{qt_mutter_collect_json, qt_mutter_submit_layout};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::ffi::CString;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Mode {
    id: String,
    width: i32,
    height: i32,
    hz: f64,
    scales: Vec<f64>,
    is_vrr: bool,
    is_preferred: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Monitor {
    connector: String,
    cur_mode_id: String,
    modes: Vec<Mode>,
    colors: Vec<u32>,
    options: Value,
    leased: bool,
    identity: [String; 4],
}

impl Monitor {
    fn output(&self, mode: &Mode) -> Output {
        Output {
            name: self.connector.clone(),
            mode: mode.id.clone(),
            options: self.options.clone(),
        }
    }
    fn supports_hdr(&self) -> bool {
        self.colors.contains(&1) && self.options["color-mode"].is_u64()
    }
}

#[derive(Deserialize)]
struct Logical {
    x: i32,
    y: i32,
    scale: f64,
    transform: u32,
    primary: bool,
    connectors: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct State {
    serial: u32,
    layout_mode: u32,
    change_layout_mode: bool,
    can_mirror: bool,
    global_scale: bool,
    monitors: Vec<Monitor>,
    groups: Vec<Logical>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
struct Output {
    name: String,
    mode: String,
    options: Value,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
struct Group {
    x: i32,
    y: i32,
    scale: f64,
    transform: u32,
    primary: bool,
    outputs: Vec<Output>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
struct Layout {
    #[serde(skip_serializing_if = "Option::is_none")]
    layout_mode: Option<u32>,
    leases: Vec<[String; 4]>,
    groups: Vec<Group>,
}

impl Layout {
    // Mutter may enumerate cloned outputs and logical monitors in a different order.
    fn canonical(mut self) -> Self {
        for group in &mut self.groups {
            group.outputs.sort_by(|a, b| a.name.cmp(&b.name));
        }
        self.groups.sort_by_key(|g| (g.x, g.y));
        self.leases.sort();
        self
    }
}

impl State {
    fn read() -> Option<Self> {
        let mut bytes = vec![0; 512 * 1024];
        let len = unsafe { qt_mutter_collect_json(bytes.as_mut_ptr().cast(), bytes.len()) };
        serde_json::from_slice(bytes.get(..len)?).ok()
    }

    fn desktop_monitors(&self) -> impl Iterator<Item = &Monitor> {
        self.monitors
            .iter()
            .filter(|m| !m.leased && !m.modes.is_empty())
    }

    fn snapshot(&self) -> Option<Layout> {
        let mut groups = Vec::new();
        for logical in &self.groups {
            let mut outputs = Vec::new();
            for connector in &logical.connectors {
                let monitor = self.monitors.iter().find(|m| m.connector == *connector)?;
                let mode = monitor.modes.iter().find(|m| m.id == monitor.cur_mode_id)?;
                outputs.push(monitor.output(mode));
            }
            groups.push(Group {
                x: logical.x,
                y: logical.y,
                scale: logical.scale,
                transform: logical.transform,
                primary: logical.primary,
                outputs,
            });
        }
        Some(Layout {
            layout_mode: self.change_layout_mode.then_some(self.layout_mode),
            leases: self
                .monitors
                .iter()
                .filter(|m| m.leased)
                .map(|m| m.identity.clone())
                .collect(),
            groups,
        })
    }

    // Mutter clones connectors in one logical monitor. They need compatible pixel
    // sizes and scales, but their refresh rates and native mode IDs can differ.
    fn mirror_group(&self) -> Option<Group> {
        if !self.can_mirror {
            return None;
        }
        let logical = self.groups.iter().find(|g| g.primary)?;
        let source = self
            .desktop_monitors()
            .find(|m| Some(&m.connector) == logical.connectors.first())?;
        let mut modes: Vec<_> = source.modes.iter().collect();
        modes.sort_by_key(|m| {
            std::cmp::Reverse((
                m.id == source.cur_mode_id,
                i64::from(m.width) * i64::from(m.height),
                m.is_preferred,
            ))
        });
        for mode in modes {
            let mut scales = mode.scales.clone();
            scales.sort_by(|a, b| {
                (a - logical.scale)
                    .abs()
                    .total_cmp(&(b - logical.scale).abs())
            });
            for scale in scales {
                let mut outputs = vec![source.output(mode)];
                for other in self
                    .desktop_monitors()
                    .filter(|m| m.connector != source.connector)
                {
                    if let Some(best) = other
                        .modes
                        .iter()
                        .filter(|m| {
                            m.width == mode.width
                                && m.height == mode.height
                                && m.scales.iter().any(|s| (s - scale).abs() < 0.0001)
                        })
                        .max_by_key(|m| {
                            (
                                m.id == other.cur_mode_id,
                                m.is_preferred,
                                (m.hz * 100.0) as u32,
                            )
                        })
                    {
                        outputs.push(other.output(best));
                    }
                }
                if outputs.len() == self.desktop_monitors().count() {
                    return Some(Group {
                        x: 0,
                        y: 0,
                        scale,
                        transform: logical.transform,
                        primary: true,
                        outputs,
                    });
                }
            }
        }
        None
    }

    fn extend(&self, layout: &mut Layout) -> Option<()> {
        let mut right = 0;
        let primary_scale = layout.groups.iter().find(|g| g.primary)?.scale;
        let mut top = 0;
        for g in &mut layout.groups {
            g.outputs.truncate(1);
            let output = g.outputs.first()?;
            let monitor = self
                .desktop_monitors()
                .find(|m| m.connector == output.name)?;
            let mode = monitor.modes.iter().find(|m| m.id == output.mode)?;
            let pixels = if g.transform % 2 == 1 {
                mode.height
            } else {
                mode.width
            };
            let scale = if self.layout_mode == 1 { g.scale } else { 1.0 };
            let edge = g.x + (f64::from(pixels) / scale).round() as i32;
            if edge > right {
                right = edge;
                top = g.y;
            }
        }
        for m in self.desktop_monitors() {
            if layout
                .groups
                .iter()
                .any(|g| g.outputs[0].name == m.connector)
            {
                continue;
            }
            let mode = m
                .modes
                .iter()
                .find(|mode| mode.is_preferred)
                .or_else(|| m.modes.first())?;
            let scale = if self.global_scale {
                *mode
                    .scales
                    .iter()
                    .find(|s| (**s - primary_scale).abs() < 0.0001)?
            } else {
                *mode.scales.iter().min_by(|a, b| {
                    (**a - primary_scale)
                        .abs()
                        .total_cmp(&(**b - primary_scale).abs())
                })?
            };
            layout.groups.push(Group {
                x: right,
                y: top,
                scale,
                transform: 0,
                primary: false,
                outputs: vec![m.output(mode)],
            });
            right += if self.layout_mode == 1 {
                (f64::from(mode.width) / scale).round() as i32
            } else {
                mode.width
            };
        }
        Some(())
    }

    fn plan(&self, name: &str, action: &str) -> Option<(Change, Change)> {
        let monitor = self.desktop_monitors().find(|m| m.connector == name)?;
        let old = self.snapshot()?;
        let mut new = old.clone();
        match action {
            "vrr-on"|"vrr-off"=>{
                let g=new.groups.iter_mut().find(|g|g.outputs.len()==1 && g.outputs[0].name==name)?;
                let mode=monitor.modes.iter().find(|m|m.id==g.outputs[0].mode)?;
                let next=monitor.modes.iter().find(|m|m.width==mode.width && m.height==mode.height &&
                    (m.hz-mode.hz).abs()<0.1 && m.is_vrr==(action=="vrr-on") && m.scales.contains(&g.scale))?;
                g.outputs[0].mode=next.id.clone();
            }
            "primary" => {
                let target = new
                    .groups
                    .iter()
                    .position(|g| g.outputs.first().is_some_and(|o| o.name == name))?;
                for (i, g) in new.groups.iter_mut().enumerate() {
                    g.primary = i == target;
                }
            }
            "mirror" => new.groups = vec![self.mirror_group()?],
            "extend" => self.extend(&mut new)?,
            "hdr-on" | "hdr-off" if monitor.supports_hdr() => {
                let out = new
                    .groups
                    .iter_mut()
                    .flat_map(|g| &mut g.outputs)
                    .find(|o| o.name == name)?;
                let enable = action == "hdr-on";
                if (out.options["color-mode"] == 1) == enable {
                    return None;
                }
                out.options["color-mode"] = json!(u32::from(enable));
            }
            _ => return None,
        }
        if old == new {
            return None;
        }
        self.changes(old,new)
    }
    fn changes(&self,old:Layout,new:Layout)->Option<(Change,Change)>{
        let preview = new.clone().canonical();
        let ids: Vec<_> = self.monitors.iter().map(|m| m.identity.clone()).collect();
        Some((
            Change {
                layout: new,
                serial: Some(self.serial),
                expected_preview: None,
                identities: ids.clone(),
            },
            Change {
                layout: old,
                serial: None,
                expected_preview: Some(preview),
                identities: ids,
            },
        ))
    }

    fn menu(&self) -> Vec<Value> {
        let mut rows = Vec::new();
        let can_mirror = self.desktop_monitors().count() > 1 && self.mirror_group().is_some();
        for monitor in self.desktop_monitors() {
            let group = self
                .groups
                .iter()
                .find(|g| g.connectors.contains(&monitor.connector));
            let source = group.and_then(|g| g.connectors.first());
            let scale = group.map_or(1.0, |g| g.scale);
            let rotation = match group.map_or(0, |g| g.transform) {
                1 | 5 => "left",
                2 | 7 => "inverted",
                3 | 6 => "right",
                _ => "normal",
            };
            let modes: Vec<_> = monitor
                .modes
                .iter()
                .map(|m| {
                    let (hz, hz_label) = fmt_hz(m.hz);
                    ModeEntry {
                        id: m.id.clone(),
                        width: m.width,
                        height: m.height,
                        hz,
                        hz_label,
                        is_vrr: m.is_vrr,
                    }
                })
                .collect();
            let active = monitor
                .modes
                .iter()
                .find(|m| m.id == monitor.cur_mode_id)
                .unwrap_or(&monitor.modes[0]);
            let (modes, cur_res, cur_hz_num, cur_hz_label, cur_mode_id) =
                expand_wayland_scaled_modes(&modes, &monitor.cur_mode_id, scale, &active.scales);
            let entry = OutputEntry {
                backend: "mutter".into(),
                name: monitor.connector.clone(),
                cur_res,
                cur_hz_num,
                cur_hz_label,
                cur_mode_id,
                cur_rot: rotation.into(),
                modes,
            };
            let mut row = outputs_to_json(&[entry]).remove(0);
            row["enabled"] = json!(group.is_some());
            row["outputId"] = json!(monitor.connector);
            row["mirrorId"] = source
                .filter(|s| **s != monitor.connector)
                .map_or(json!(0), |s| json!(s));
            row["primary"] =
                json!(group.is_some_and(|g| g.primary) && source == Some(&monitor.connector));
            if let Some(g)=group {
                let scale=if self.layout_mode==1{g.scale}else{1.0};
                let (w,h)=if g.transform%2==1{(active.height,active.width)}else{(active.width,active.height)};
                row["position"]=json!({"x":g.x,"y":g.y});
                row["logicalWidth"]=json!((f64::from(w)/scale).round() as i32);
                row["logicalHeight"]=json!((f64::from(h)/scale).round() as i32);
                if g.connectors.len()==1 && monitor.modes.iter().any(|m|m.width==active.width && m.height==active.height &&
                    (m.hz-active.hz).abs()<0.1 && m.is_vrr!=active.is_vrr && m.scales.contains(&g.scale)){
                    row["variableRefresh"]=json!(active.is_vrr);
                }
            }
            row["canMirror"] = json!(can_mirror);
            row["mirrorUnsupported"] = json!(!self.can_mirror);
            if monitor.supports_hdr() {
                row["hdr"] = json!(monitor.options["color-mode"] == 1);
            }
            rows.push(row);
        }
        rows
    }
}

#[derive(Clone, Debug)]
pub struct Change {
    layout: Layout,
    serial: Option<u32>,
    expected_preview: Option<Layout>,
    identities: Vec<[String; 4]>,
}

impl Change {
    fn submit(&self, verify: bool) -> bool {
        let Some(state) = State::read() else {
            return false;
        };
        if self.serial.is_some_and(|s| s != state.serial)
            || self.identities.len() != state.monitors.len()
            || !state
                .monitors
                .iter()
                .all(|m| self.identities.contains(&m.identity))
        {
            return false;
        }
        if !verify {
            if let Some(preview) = &self.expected_preview {
                if state.snapshot().map(Layout::canonical).as_ref() != Some(preview) {
                    return false;
                }
            }
        }
        let Ok(data) = CString::new(json!(&self.layout).to_string()) else {
            return false;
        };
        unsafe { qt_mutter_submit_layout(state.serial, data.as_ptr(), verify) }
    }

    pub fn apply(&self) -> bool {
        self.submit(false)
    }
}

pub(super) fn query() -> Option<Vec<Value>> {
    let rows = State::read()?.menu();
    (!rows.is_empty()).then_some(rows)
}

pub(super) fn layout_plan(previous:&[super::profiles::Panel],target:&[super::profiles::Panel])->Option<(DisplayChange,DisplayChange)>{
    let state=State::read()?;
    if super::profiles::current(&state.menu())?!=previous{return None;}
    let old=state.snapshot()?;
    let mut new=old.clone();
    for g in &mut new.groups{
        let p=target.iter().find(|p|p.name==g.outputs[0].name)?;
        g.x=p.x.try_into().ok()?;g.y=p.y.try_into().ok()?;g.primary=p.primary;
    }
    let (new,old)=state.changes(old,new)?;
    Some((DisplayChange::Mutter(new),DisplayChange::Mutter(old)))
}

pub(super) fn plan(name: &str, action: &str) -> Option<(DisplayChange, DisplayChange)> {
    let (new, old) = State::read()?.plan(name, action)?;
    Some((DisplayChange::Mutter(new), DisplayChange::Mutter(old)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn monitor(name: &str, width: i32, hdr: bool) -> Value {
        json!({"connector":name,"curModeId":"native","modes":[
            {"id":"native","width":width,"height":1080,"hz":60,"scales":[1.0,2.0],"isVrr":false,"isPreferred":true},
            {"id":"common","width":1280,"height":720,"hz":60,"scales":[1.0],"isVrr":false,"isPreferred":false}],
            "colors":if hdr {vec![0,1,2]} else {vec![0,2]}, "options":{"color-mode":2,"rgb-range":1},
            "leased":false,"identity":[name,"vendor","model","serial"]})
    }

    fn setup() -> State {
        serde_json::from_value(json!({"serial":9,"layoutMode":1,"changeLayoutMode":true,"canMirror":true,
            "globalScale":false,"monitors":[monitor("panel",1920,false),monitor("hdmi",2560,true)],
            "groups":[{"x":0,"y":0,"scale":2.0,"transform":0,"primary":true,"connectors":["panel"]},
                      {"x":0,"y":540,"scale":1.0,"transform":1,"primary":false,"connectors":["hdmi"]}]})).unwrap()
    }

    #[test]
    fn variable_mode_uses_matching_timing_and_retains_transform(){
        let mut state=setup();
        assert!(state.plan("panel","vrr-on").is_none());
        state.monitors[0].modes.push(Mode{id:"variable".into(),width:1920,height:1080,hz:60.,scales:vec![2.],is_vrr:true,is_preferred:false});
        assert_eq!(state.menu()[0]["variableRefresh"],false);
        let (change,undo)=state.plan("panel","vrr-on").unwrap();
        assert_eq!(change.layout.groups[0].outputs[0].mode,"variable");
        assert_eq!(undo.layout,state.snapshot().unwrap());
        assert_eq!(state.menu()[1]["logicalWidth"],1080);
    }

    #[test]
    fn hdr_and_primary_preserve_layout_and_original_color_mode() {
        let state = setup();
        let original = state.snapshot().unwrap();
        let rows = state.menu();
        assert_eq!(rows[1]["hdr"], false);
        assert!(rows[0]["hdr"].is_null());
        assert!(state.plan("panel", "hdr-on").is_none());
        let (hdr, undo) = state.plan("hdmi", "hdr-on").unwrap();
        let mut expected = original.clone();
        expected.groups[1].outputs[0].options["color-mode"] = json!(1);
        assert_eq!(hdr.layout, expected);
        assert_eq!(undo.layout, original);
        let (primary, _) = state.plan("hdmi", "primary").unwrap();
        assert!(primary.layout.groups[1].primary);
        assert!(!primary.layout.groups[0].primary);
        assert_eq!(primary.layout.groups[1].y, 540);
    }

    #[test]
    fn clone_uses_a_shared_mode_and_scale_and_can_be_split() {
        let mut state = setup();
        let (clone, undo) = state.plan("panel", "mirror").unwrap();
        assert_eq!(undo.layout, state.snapshot().unwrap());
        let group = &clone.layout.groups[0];
        assert_eq!(clone.layout.groups.len(), 1);
        assert_eq!(group.scale, 1.0);
        assert!(group.outputs.iter().all(|o| o.mode == "common"));
        state.groups.truncate(1);
        state.groups[0].connectors.push("hdmi".into());
        state.groups[0].scale = 1.0;
        for m in &mut state.monitors {
            m.cur_mode_id = "common".into();
        }
        assert_eq!(state.menu()[1]["mirrorId"], "panel");
        let (split, _) = state.plan("hdmi", "extend").unwrap();
        assert_eq!(split.layout.groups.len(), 2);
        assert_eq!(split.layout.groups[1].x, 1280);
        state.monitors[1].modes.pop();
        assert!(!state.menu()[0]["canMirror"].as_bool().unwrap());
    }

    #[test]
    #[ignore = "requires a running Mutter session; uses ApplyMonitorsConfig VERIFY only"]
    fn verify_connected_displays() {
        // Cargo's test runner has no Qt application. Exercise the normal
        // bridge gate and make sure no assertion unwinds across the ABI.
        extern "C" {
            fn qt_display_test_session(check: extern "C" fn() -> bool) -> bool;
        }
        extern "C" fn check() -> bool {
            std::panic::catch_unwind(verify_layouts).is_ok()
        }
        assert!(unsafe { qt_display_test_session(check) });
    }

    fn verify_layouts() {
        let state = State::read().expect("Mutter GetCurrentState");
        assert!(!state.groups.is_empty());
        let current = Change {
            layout: state.snapshot().expect("active layout"),
            serial: Some(state.serial),
            expected_preview: None,
            identities: state.monitors.iter().map(|m| m.identity.clone()).collect(),
        };
        assert!(current.submit(true), "Mutter refused current layout");
        for row in state.menu() {
            let name = row["name"].as_str().unwrap();
            for action in ["primary", "mirror", "extend", "hdr-on", "hdr-off"] {
                if let Some((change, undo)) = state.plan(name, action) {
                    assert!(change.submit(true), "Mutter refused {name} {action}");
                    assert!(undo.submit(true), "Mutter refused the saved layout");
                    println!("Mutter verified {name} {action} and rollback");
                }
            }
        }
    }
}
