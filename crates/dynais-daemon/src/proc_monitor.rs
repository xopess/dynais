mod diag;
mod details;
use details::ProcessTree;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::ffi::{c_char, c_int, c_uint, c_ulong, c_void, CString};
use std::fs;
use std::io::{self, BufRead, Read, Write};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};
use std::sync::OnceLock;

use dynais_core::desktop::{shared_desktop_apps, which_bin, DesktopApp};

// --- Fast Pure-Rust System Metrics & Task Manager Engine ---

const PSS_REFRESH: Duration = Duration::from_secs(5);

#[derive(Default)]
pub struct TaskManagerSampler {
    session: Option<u64>,
    gpu:Option<(Instant,String)>,
    language:String,
    prev_cpu_ticks: Option<u64>,
    prev_proc: HashMap<u32, ProcessSample>,
    prev_tcp: Option<(Instant, HashMap<u64, TcpSocket>)>,
    owners: diag::Owners,
    prev_interfaces: Option<(Instant, HashMap<String, Traffic>)>,
    pid_meta: HashMap<u32, ProcessIdentity>,
}

#[derive(Clone, Copy, Default)]
struct Traffic {
    received: u64,
    sent: u64,
}

impl Traffic {
    fn bytes_since(self, earlier: Self) -> u64 {
        self.received
            .saturating_sub(earlier.received)
            .saturating_add(self.sent.saturating_sub(earlier.sent))
    }
}

struct TcpSocket {
    owners: Vec<u32>,
    traffic: Traffic,
}

#[derive(Clone, Copy)]
struct DiskCounters {
    traffic: Traffic,
    cancelled_writes: u64,
}

impl DiskCounters {
    fn bytes_since(self, earlier: Self) -> Option<u64> {
        let reads = self.traffic.received.checked_sub(earlier.traffic.received)?;
        let writes = self.traffic.sent.checked_sub(earlier.traffic.sent)?;
        let cancelled = self.cancelled_writes.saturating_sub(earlier.cancelled_writes);
        Some(reads.saturating_add(writes.saturating_sub(cancelled)))
    }
}

struct ProcessSample {
    start_ticks: u64,
    cpu_ticks: u64,
    disk: Option<(Instant, DiskCounters)>,
    rss_kib: u64,
    pss: Option<(Instant, u64)>,
}

struct ProcessIdentity {
    start_ticks: u64,
    comm: String,
    app_key: String,
    name: String,
    command: String,
}

#[derive(Default)]
struct TaskRate {
    sum: Option<f64>,
    partial: bool,
}

impl TaskRate {
    fn add(&mut self, value: Option<f64>) {
        if let Some(value) = value {
            *self.sum.get_or_insert(0.0) += value;
        } else {
            self.partial = true;
        }
    }

    fn text(&self, format: impl FnOnce(f64) -> String) -> String {
        match self.sum {
            Some(value) if self.partial => format!("≈{}", format(value)),
            Some(value) => format(value),
            None => "—".into(),
        }
    }

    fn sort_value(&self) -> f64 {
        self.sum.unwrap_or(-1.0)
    }
}

#[derive(Default)]
struct TaskGroup {
    name: String,
    command: String,
    pids: Vec<u32>,
    cpu: TaskRate,
    memory_kib: u64,
    memory_is_estimate: bool,
    disk: TaskRate,
    tcp_bps: Option<f64>,
}

fn fmt_mem(kib: u64) -> String {
    if kib >= 1024 * 1024 {
        format!("{:.1} GiB", kib as f64 / (1024.0 * 1024.0))
    } else if kib >= 1024 {
        format!("{:.0} MiB", kib as f64 / 1024.0)
    } else {
        format!("{kib} KiB")
    }
}

fn fmt_rate(bps: f64) -> String {
    if bps >= 1024.0 * 1024.0 {
        format!("{:.1} MiB/s", bps / (1024.0 * 1024.0))
    } else if bps >= 1024.0 {
        format!("{:.0} KiB/s", bps / 1024.0)
    } else if bps >= 1.0 {
        format!("{bps:.0} B/s")
    } else if bps > 0.0 {
        "<1 B/s".into()
    } else {
        "0 B/s".into()
    }
}

fn cpu_times(stat: &str) -> Option<(u64, u64)> {
    let mut fields = stat.lines().next()?.split_whitespace();
    if fields.next()? != "cpu" {
        return None;
    }
    let mut ticks = [0u64; 8];
    let mut count = 0;
    for (tick, field) in ticks.iter_mut().zip(fields) {
        *tick = field.parse().ok()?;
        count += 1;
    }
    // The guest and guest_nice fields have already been counted in user and nice.
    (count >= 4).then(|| (ticks.into_iter().sum(), ticks[3] + ticks[4]))
}

fn numeric_field(text: &str, label: &str) -> Option<u64> {
    text.lines().find_map(|line| {
        line.strip_prefix(label)?
            .split_whitespace()
            .next()?
            .parse()
            .ok()
    })
}

fn memory_pct(meminfo: &str) -> Option<i32> {
    let total = numeric_field(meminfo, "MemTotal:")?;
    let available = numeric_field(meminfo, "MemAvailable:")?;
    (total != 0).then(|| (total.saturating_sub(available) as f64 / total as f64 * 100.0).round() as i32)
}

pub fn read_battery_power_state() -> Option<(i32, bool)> {
    if !dynais_core::hardware::hardware().has_battery { return None; }
    battery_state(Path::new("/sys/class/power_supply")).or_else(|| {
        let mut plugged = false;
        let pct = unsafe { crate::ffi::qt_upower_display(&mut plugged) };
        (0..=100).contains(&pct).then_some((pct, plugged))
    })
}

fn battery_state(root: &Path) -> Option<(i32, bool)> {
    let mut plugged = false;
    let (mut energy, mut capacity, mut fractions, mut count) = (0.0, 0.0, 0.0, 0);
    let mut units = None;
    let mut compatible = true;
    for entry in fs::read_dir(root).ok()?.flatten() {
        let path = entry.path();
        let read = |key: &str| fs::read_to_string(path.join(key)).ok();
        let number = |key: &str| read(key)?.trim().parse::<u64>().ok().map(|n| n as f64);
        let kind = read("type").unwrap_or_default().trim().to_ascii_lowercase();
        if kind == "mains" || kind.starts_with("usb") {
            plugged |= number("online") == Some(1.0);
            continue;
        }
        if !dynais_core::hardware::system_battery(&path) { continue; }
        plugged |= read("status").is_some_and(|v|v.trim().eq_ignore_ascii_case("charging"));
        let pair = |now, full| Some((number(now)?, number(full).filter(|&n| n > 0.0)?));
        let (now, full, unit) = if let Some((n,f)) = pair("energy_now","energy_full") {
            (n, f, "Wh")
        } else if let Some((n,f)) = pair("charge_now","charge_full") {
            if let Some(v) = number("voltage_min_design").filter(|&v|v>0.0)
                .or_else(||number("voltage_now").filter(|&v|v>0.0)) {
                (n*v/1e6, f*v/1e6, "Wh")
            } else { (n, f, "Ah") }
        } else if let Some(pct) = number("capacity") {
            (pct, 100.0, "%")
        } else {continue};
        compatible &= *units.get_or_insert(unit) == unit;
        energy += now.min(full);
        capacity += full;
        fractions += (now/full).min(1.0);
        count += 1;
    }
    // Never add Ah to Wh, or give a percentage-only battery a fabricated weight.
    if count == 0 {return None;}
    let ratio = if compatible {energy/capacity} else {fractions/f64::from(count)};
    Some(((ratio*100.0).round() as i32,plugged))
}

#[test]
fn batteries_are_weighted_in_common_units() {
    let root = env_test_power_dir();
    fn env_test_power_dir() -> std::path::PathBuf {
        let root = std::env::temp_dir().join(format!("dynais-power-{}",std::process::id()));
        fs::create_dir(&root).unwrap();
        root
    }
    let pack = |name:&str, keys:&[(&str,&str)]| {
        let dir = root.join(name);
        fs::create_dir(&dir).unwrap();
        fs::write(dir.join("type"), "Battery").unwrap();
        for (k,v) in keys {fs::write(dir.join(k), v).unwrap();}
    };
    pack("BAT0",&[("energy_now","10000000"),("energy_full","20000000")]);
    pack("BAT1",&[("charge_now","6000000"),("charge_full","6000000"),("voltage_min_design","10000000"),("status","Charging")]);
    pack("BAT2",&[("capacity","0"),("present","0")]);
    pack("BAT3",&[("capacity","0"),("scope","Device")]);
    assert_eq!(battery_state(&root), Some((88,true)));
    fs::remove_file(root.join("BAT1/voltage_min_design")).unwrap();
    assert_eq!(battery_state(&root), Some((75,true)));
    fs::remove_dir_all(&root).unwrap();
}

pub fn read_sys_metrics(prev_cpu: &mut (u64, u64)) -> (i32, i32) {

    let ram_pct = fs::read_to_string("/proc/meminfo")
        .ok()
        .and_then(|text| memory_pct(&text))
        .unwrap_or(0);
    let mut cpu_pct = 0;
    if let Some((total, idle)) = fs::read_to_string("/proc/stat").ok().and_then(|text| cpu_times(&text)) {
        let (prev_total, prev_idle) = *prev_cpu;
        let elapsed = total.saturating_sub(prev_total);
        if prev_total != 0 && elapsed > 0 {
            let busy = elapsed.saturating_sub(idle.saturating_sub(prev_idle));
            cpu_pct = (busy as f64 / elapsed as f64 * 100.0).round() as i32;
        }
        *prev_cpu = (total, idle);
    }
    (cpu_pct, ram_pct)
}

fn interface_counters(text: &str) -> HashMap<String, Traffic> {
    text.lines()
        .filter_map(|line| {
            let (name, values) = line.split_once(':')?;
            let name = name.trim();
            if name == "lo" {
                return None;
            }
            let mut fields = values.split_whitespace();
            let received = fields.next()?.parse().ok()?;
            let sent = fields.nth(7)?.parse().ok()?;
            Some((name.to_owned(), Traffic { received, sent }))
        })
        .collect()
}

fn interface_delta(current: &HashMap<String, Traffic>, previous: &HashMap<String, Traffic>) -> u64 {
    // Joining interfaces by name avoids counting a new interface's lifetime traffic as one sample.
    current
        .iter()
        .filter_map(|(name, counters)| Some(counters.bytes_since(*previous.get(name)?)))
        .sum()
}

fn tcp_sockets(text: &str) -> HashMap<u64, TcpSocket> {
    text.lines()
        .filter_map(|line| {
            let owners = line.split_once("users:")?.1;
            let owners: Vec<u32> = owners
                .split_once(" sk:")?
                .0
                .match_indices(",pid=")
                .filter_map(|(i, tag)| owners[i + tag.len()..].split(',').next()?.parse().ok())
                .collect();
            if owners.is_empty() {
                return None;
            }
            let mut cookie = None;
            let mut traffic = Traffic::default();
            for field in line.split_whitespace() {
                if let Some(value) = field.strip_prefix("sk:") {
                    cookie = u64::from_str_radix(value, 16).ok().filter(|&value| value != 0);
                } else if let Some(value) = field.strip_prefix("bytes_received:") {
                    traffic.received = value.parse().unwrap_or(0);
                } else if let Some(value) = field.strip_prefix("bytes_acked:") {
                    traffic.sent = value.parse().unwrap_or(0);
                }
            }
            Some((cookie?, TcpSocket { owners, traffic }))
        })
        .collect()
}

// Seccomp, older tcp_info layouts or an interrupted kernel dump may prevent
// direct sampling. Never publish a partial dump or wait for ss indefinitely.
fn fallback_tcp_sockets() -> Option<(Instant, HashMap<u64, TcpSocket>)> {
    let output = crate::engine::timed_output(&which_bin("ss")?, &["-tinepOH"], Duration::from_millis(750)).ok()?;
    Some((Instant::now(), tcp_sockets(&String::from_utf8_lossy(&output))))
}

fn read_into(path: &Path, buffer: &mut String) -> std::io::Result<()> {
    buffer.clear();
    fs::File::open(path)?.read_to_string(buffer)?;
    Ok(())
}

fn process_stat(text: &str) -> Option<(&str, u64, u64, u64, u32)> {
    let (before, fields) = text.rsplit_once(')')?;
    let comm = before.split_once('(')?.1;
    let mut fields = fields.split_whitespace();
    if fields.next()? == "Z" {
        return None;
    }
    let parent:u32=fields.next()?.parse().ok()?;
    let utime: u64 = fields.nth(9)?.parse().ok()?; // /proc/PID/stat field 14
    let stime: u64 = fields.next()?.parse().ok()?; // 15
    let start = fields.nth(6)?.parse().ok()?; // 22
    let rss = fields.nth(1)?.parse::<i64>().ok()?.max(0) as u64; // 24
    Some((comm, start, utime.saturating_add(stime), rss,parent))
}

fn disk_counters(text: &str) -> Option<DiskCounters> {
    let received = numeric_field(text, "read_bytes:")?;
    let sent = numeric_field(text, "write_bytes:")?;
    let cancelled_writes = numeric_field(text, "cancelled_write_bytes:").unwrap_or(0);
    Some(DiskCounters { traffic: Traffic { received, sent }, cancelled_writes })
}

impl TaskManagerSampler {
    pub fn begin_session(&mut self, session: u64) {
        if self.session != Some(session) {
            *self = Self { session: Some(session), ..Self::default() };
        }
    }

    pub fn sample(&mut self, sort_key: &str,lang:&str,query:&str) -> (Vec<Value>, String,String) {
        let mut tree=ProcessTree::default();
        let query=query.trim().to_lowercase();
        let desktop_apps = shared_desktop_apps(lang);
        if self.language!=lang { self.pid_meta.clear();lang.clone_into(&mut self.language); }
        let my_uid = unsafe { libc::getuid() };
        let page_bytes = unsafe { libc::sysconf(libc::_SC_PAGESIZE) };
        let page_kib = (if page_bytes > 0 { page_bytes as u64 } else { 4096 }) / 1024;

        let current_interfaces = fs::read_to_string("/proc/net/dev")
            .ok()
            .map(|text| (Instant::now(), interface_counters(&text)));
        let net_total = match (&current_interfaces, &self.prev_interfaces) {
            (Some((now, current)), Some((then, previous))) if now > then => {
                fmt_rate(interface_delta(current, previous) as f64 / now.duration_since(*then).as_secs_f64())
            }
            _ => "—".into(),
        };
        self.prev_interfaces = current_interfaces;

        let mut new_proc = HashMap::with_capacity(self.prev_proc.len().max(256));
        let mut groups: HashMap<String, TaskGroup> = HashMap::with_capacity(64);
        let mut stat = String::new();
        let mut io = String::new();

        let cpu_ticks = fs::read_to_string("/proc/stat")
            .ok()
            .and_then(|text| cpu_times(&text).map(|(total, _)| total));
        let elapsed_ticks = cpu_ticks
            .zip(self.prev_cpu_ticks)
            .and_then(|(now, then)| now.checked_sub(then))
            .filter(|&ticks| ticks != 0);
        if let Ok(entries) = fs::read_dir("/proc") {
            use std::os::unix::fs::MetadataExt;
            for entry in entries.flatten() {
                let Ok(pid) = entry.file_name().to_string_lossy().parse::<u32>() else { continue };
                let Ok(metadata) = entry.metadata() else { continue };
                if metadata.uid() != my_uid {
                    continue;
                }
                let mut path = entry.path();
                path.push("stat");
                if read_into(&path, &mut stat).is_err() {
                    continue;
                }
                let Some((comm, start_ticks, cpu_ticks, rss_pages,parent)) = process_stat(&stat) else { continue };
                tree.add(pid,parent,comm);
                let previous = self.prev_proc.get(&pid).filter(|sample| sample.start_ticks == start_ticks);
                let cpu = previous
                    .zip(elapsed_ticks)
                    .and_then(|(previous, elapsed)| {
                        Some(cpu_ticks.checked_sub(previous.cpu_ticks)? as f64 / elapsed as f64 * 100.0)
                    });
                path.set_file_name("io");
                let disk = read_into(&path, &mut io)
                    .ok()
                    .and_then(|()| disk_counters(&io))
                    .map(|counters| (Instant::now(), counters));
                let disk_bps = previous.and_then(|sample| {
                    let (now, counters) = disk?;
                    let (then, old_counters) = sample.disk?;
                    let elapsed = now.duration_since(then).as_secs_f64();
                    let bytes = counters.bytes_since(old_counters)?;
                    (elapsed > 0.0).then(|| bytes as f64 / elapsed)
                });
                path.pop();
                let pss = previous.and_then(|sample| sample.pss);

                let identity = self.pid_meta.entry(pid).or_insert_with(|| {
                    proc_identity(&path, start_ticks, comm, &desktop_apps)
                });
                if identity.start_ticks != start_ticks || identity.comm != comm {
                    *identity = proc_identity(&path, start_ticks, comm, &desktop_apps);
                }
                let group = groups.entry(identity.app_key.clone()).or_insert_with(|| TaskGroup {
                    name: identity.name.clone(),
                    command: identity.command.clone(),
                    ..TaskGroup::default()
                });
                group.pids.push(pid);
                group.cpu.add(cpu);
                group.disk.add(disk_bps);
                new_proc.insert(pid, ProcessSample {
                    start_ticks,
                    cpu_ticks,
                    disk,
                    rss_kib: rss_pages.saturating_mul(page_kib),
                    pss,
                });
            }
        }
        self.prev_cpu_ticks = cpu_ticks;
        self.pid_meta.retain(|pid, _| new_proc.contains_key(pid));

        let current_tcp = self.owners
            .sample(&new_proc, self.prev_tcp.as_ref().map(|(_, sockets)| sockets))
            .or_else(fallback_tcp_sockets);
        if let (Some((now, current)), Some((then, previous))) = (&current_tcp, &self.prev_tcp) {
            let elapsed = now.duration_since(*then).as_secs_f64();
            if elapsed > 0.0 {
                for group in groups.values_mut() {
                    group.tcp_bps = Some(0.0);
                }
                for (cookie, socket) in current {
                    let Some(old) = previous.get(cookie) else { continue };
                    let bytes = socket.traffic.bytes_since(old.traffic);
                    if bytes == 0 {
                        continue;
                    }

                    let mut apps: Vec<&str> = socket.owners.iter()
                        .filter_map(|pid| self.pid_meta.get(pid).map(|identity| identity.app_key.as_str()))
                        .collect();
                    apps.sort_unstable();
                    apps.dedup();
                    if apps.is_empty() {
                        continue;
                    }
                    // A socket inherited by several PIDs in the same application is still one flow.
                    let share = bytes as f64 / elapsed / apps.len() as f64;
                    for app in apps {
                        if let Some(total) = groups.get_mut(app).and_then(|group| group.tcp_bps.as_mut()) {
                            *total += share;
                        }
                    }
                }
            }
        }
        self.prev_tcp = current_tcp;

        // Read page-table totals after the timed CPU, disk and TCP snapshots.
        let now = Instant::now();
        let mut memory = String::new();
        for group in groups.values_mut() {
            group.pids.sort_unstable();
            for pid in &group.pids {
                let sample = new_proc.get_mut(pid).unwrap();
                let rss_changed = self.prev_proc.get(pid).is_none_or(|old| old.rss_kib != sample.rss_kib);
                let refresh = if rss_changed { PSS_REFRESH } else { Duration::from_secs(60 + u64::from(*pid % 60)) };
                if sample.pss.is_none_or(|(last, _)| now.duration_since(last) >= refresh) {
                    let path = Path::new("/proc").join(pid.to_string()).join("smaps_rollup");
                    sample.pss = read_into(&path, &mut memory)
                        .ok()
                        .and_then(|()| numeric_field(&memory, "Pss:"))
                        .map(|pss| (now, pss));
                }
                if let Some((_, pss)) = sample.pss {
                    group.memory_kib += pss;
                } else {
                    group.memory_kib += sample.rss_kib;
                    group.memory_is_estimate = true;
                }
            }
        }
        self.prev_proc = new_proc;

        let mut items: Vec<_> = groups.into_iter().collect();
        items.sort_by(|(key_a, a), (key_b, b)| {
            let primary = match sort_key {
                "mem" => b.memory_kib.cmp(&a.memory_kib),
                "disk" => b.disk.sort_value().total_cmp(&a.disk.sort_value()),
                "net" => b.tcp_bps.unwrap_or(-1.0).total_cmp(&a.tcp_bps.unwrap_or(-1.0)),
                _ => std::cmp::Ordering::Equal,
            };
            primary
                .then_with(|| b.cpu.sort_value().total_cmp(&a.cpu.sort_value()))
                .then_with(|| b.memory_kib.cmp(&a.memory_kib))
                .then_with(|| key_a.cmp(key_b))
        });

        let rows = items.into_iter().filter(|(key,g)|query.is_empty() || key.to_lowercase().contains(&query) ||
            g.name.to_lowercase().contains(&query) || g.command.to_lowercase().contains(&query) ||
            tree.matches(&g.pids,&query)).take(15).map(|(app_key,mut group)| {
            group.pids.sort_unstable();
            let pid=group.pids[0];
            let executable=fs::read_link(format!("/proc/{pid}/exe")).ok()
                .filter(|p| p.is_absolute() && p.is_file() && fs::read_to_string(format!("/proc/{pid}/stat")).ok()
                    .and_then(|s|process_stat(&s).map(|v|v.1))==Some(self.prev_proc[&pid].start_ticks))
                .and_then(|p|p.into_os_string().into_string().ok()).unwrap_or_default();
            let pids_csv = group.pids.iter().map(u32::to_string).collect::<Vec<_>>().join(",");
            let mem_text = fmt_mem(group.memory_kib);
            json!({
                "name": group.name,
                "app_key": app_key,
                "cmd": group.command,
                "pidsCsv": pids_csv,
                "tree":tree.describe(&group.pids),"executable":executable,
                "procCount": group.pids.len(),
                "iconUrl": "",
                "cpuText": group.cpu.text(|value| format!("{:.1}%", value.min(100.0))),
                "memText": if group.memory_is_estimate { format!("≈{mem_text}") } else { mem_text },
                "diskText": group.disk.text(fmt_rate),
                "netText": group.tcp_bps.map(fmt_rate).unwrap_or_else(|| "—".into()),
            })
        }).collect();

        if self.gpu.as_ref().is_none_or(|(at,_)|at.elapsed()>=Duration::from_secs(3)){
            self.gpu=Some((Instant::now(),details::gpu()));
        }
        (rows, net_total,self.gpu.as_ref().unwrap().1.clone())
    }
}

fn executable_name(path: &Path) -> Option<&str> {
    let name = path.file_name()?.to_str()?;
    Some(name.strip_suffix(" (deleted)").unwrap_or(name))
}

fn desktop_name<'a>(apps: &'a [DesktopApp], executable: &str) -> Option<&'a str> {
    if let Some(app) = apps.iter().find(|app| app.id.eq_ignore_ascii_case(executable)) {
        return Some(&app.name);
    }
    let mut matches = apps.iter().filter(|app| {
        app.cmd
            .split_whitespace()
            .next()
            .and_then(|command| executable_name(Path::new(command.trim_matches('"'))))
            .is_some_and(|name| name.eq_ignore_ascii_case(executable))
    });
    let matched = matches.next()?;
    matches.next().is_none().then_some(matched.name.as_str())
}

fn proc_identity(path: &Path, start_ticks: u64, comm: &str, apps: &[DesktopApp]) -> ProcessIdentity {
    // Chromium-based apps can replace argv[0] with their entire command line.
    let executable = fs::read_link(path.join("exe")).ok();
    let program = executable.as_deref().and_then(executable_name).unwrap_or(comm);
    let mut app_key = program.to_lowercase();
    let mut name = comm.to_owned();
    let mut command = comm.to_owned();

    if let Ok(file) = fs::File::open(path.join("cmdline")) {
        use std::io::BufReader;
        let mut reader = BufReader::with_capacity(512, file.take(8192));
        let mut raw = Vec::new();
        let _ = reader.read_until(0, &mut raw);
        let _ = reader.read_until(0, &mut raw);
        command = String::from_utf8_lossy(&raw).trim_end_matches('\0').replace('\0', " ");
        if command.is_empty() {
            command = comm.to_owned();
        }
        if app_key.starts_with("python")
            || matches!(app_key.as_str(), "node" | "nodejs" | "electron" | "java" | "bash" | "sh")
        {
            let script = raw.split(|&byte| byte == 0).nth(1).and_then(|arg| {
                let arg = std::str::from_utf8(arg).ok()?;
                if arg.is_empty() || arg.starts_with('-') {
                    return None;
                }
                Path::new(arg).file_stem()?.to_str()
            });
            if let Some(script) = script {
                app_key = script.to_lowercase();
                if script.chars().count() <= 24 && !script.contains(" --") {
                    name = script.to_owned();
                }
            }
        }
    }

    let group = match app_key.as_str() {
        "chrome" | "google-chrome" | "google-chrome-stable" | "chrome_crashpad_handler" => {
            Some(("chrome", "Google Chrome"))
        }
        "chromium" | "chromium-browser" => Some(("chromium", "Chromium")),
        "firefox" | "firefox-bin" => Some(("firefox", "Firefox")),
        "code" | "code-oss" => Some(("code", "VS Code")),
        "discord" | "discordcanary" | "discordptb" => Some(("discord", "Discord")),
        "steam" | "steamwebhelper" => Some(("steam", "Steam")),
        "spotify" => Some(("spotify", "Spotify")),
        "antigravity" => Some(("antigravity", "Antigravity")),
        "dynais" => Some(("dynais", "DynaIS")),
        "kwin_wayland" | "kwin_x11" => Some(("kwin", "KWin")),
        "plasmashell" => Some(("plasmashell", "Plasma")),
        _ => None,
    };
    if let Some((group_key, label)) = group {
        app_key = group_key.to_owned();
        name = label.to_owned();
    } else if let Some(label) = desktop_name(apps, &app_key) {
        name = label.to_owned();
    }

    ProcessIdentity { start_ticks, comm: comm.to_owned(), app_key, name, command }
}

#[cfg(test)]
mod metric_tests {
    use super::*;

    #[test]
    fn task_identity_ignores_rewritten_command_line() {
        let path = std::env::temp_dir().join(format!("dynais-task-name-{}", std::process::id()));
        fs::create_dir_all(&path).unwrap();
        std::os::unix::fs::symlink("/opt/spotify/spotify", path.join("exe")).unwrap();
        fs::write(path.join("cmdline"), b"/opt/spotify/spotify --type=renderer --config=/tmp/1.3.8\0").unwrap();
        let task = proc_identity(&path, 100, "spotify", &[]);
        fs::remove_dir_all(&path).unwrap();

        assert_eq!(task.app_key, "spotify");
        assert_eq!(task.name, "Spotify");
    }

    #[test]
    fn system_cpu_does_not_double_count_guest_time() {
        let stat = "cpu 100 30 20 80 5 3 2 0 60 10\ncpu0 1 2 3 4 5";
        assert_eq!(cpu_times(stat), Some((240, 85)));
        assert_eq!(cpu_times("cpu 1 2 3 4"), Some((10, 4)));
        assert_eq!(cpu_times("cpu0 1 2 3 4"), None);
    }

    #[test]
    fn process_snapshot_reads_start_ticks_and_resident_pages() {
        let stat = "42 (worker) helper) S 0 0 0 0 0 0 0 0 0 0 340 12 0 0 0 0 0 0 555 1000000 19";
        assert_eq!(process_stat(stat), Some(("worker) helper", 555, 352, 19,0)));
    }

    #[test]
    fn disk_reads_survive_cancelled_buffered_writes() {
        let old = disk_counters("read_bytes: 100\nwrite_bytes: 1000\ncancelled_write_bytes: 30").unwrap();
        let current = disk_counters("read_bytes: 610\nwrite_bytes: 1900\ncancelled_write_bytes: 1080").unwrap();
        assert_eq!(current.bytes_since(old), Some(510));
        assert!(disk_counters("rchar: 700\nwchar: 200").is_none());
    }

    #[test]
    fn interface_deltas_ignore_loopback_and_historical_bytes_of_new_devices() {
        let previous = interface_counters("lo: 500 0 0 0 0 0 0 0 500\neth0: 600 0 0 0 0 0 0 0 900");
        let next = interface_counters("lo: 5000 0 0 0 0 0 0 0 5000\neth0: 660 0 0 0 0 0 0 0 1000\ntun0: 20000 0 0 0 0 0 0 0 11000");
        assert_eq!(interface_delta(&next, &previous), 160);
    }

    #[test]
    fn socket_cookie_and_acknowledged_payload_are_parsed_once() {
        let sockets = tcp_sockets(
            r#"ESTAB users:(("worker name",pid=123,fd=5),("worker name",pid=123,fd=7)) ino:987 sk:ab12 bytes_sent:200 bytes_acked:102 bytes_received:17"#,
        );
        assert_eq!(sockets.len(), 1);
        let socket = &sockets[&0xab12];
        assert_eq!(socket.owners, [123, 123]);
        assert_eq!(socket.traffic.sent, 102);
        assert_eq!(socket.traffic.received, 17);
    }
}

// --- Runtime-Loaded libX11 Pointer Querier (Works even on pure Wayland systems without libX11!) ---

pub const CURSOR_PROBE_ARG: &str = "--internal-cursor-probe";

#[derive(Clone, Copy, Debug, Default, serde::Deserialize, serde::Serialize)]
pub struct CursorSample {
    pub visible: Option<bool>,
    pub position: Option<X11PointerPosition>,
    pub gamescope_grabbed: Option<bool>,
    pub gamescope_display: Option<u32>,
    pub gamescope_owner: Option<u32>,
}

#[derive(Clone, Copy, Debug, serde::Deserialize, serde::Serialize)]
pub struct X11PointerPosition {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub buttons: u32,
    pub child_window: u64,
}

pub struct CursorProbe {
    child: Option<Child>,
    pending: Option<(Instant, Option<u32>, bool)>,
    reply: Vec<u8>,
}

impl CursorProbe {
    fn start() -> io::Result<Self> {
        let child = Command::new(std::env::current_exe()?)
            .args([CURSOR_PROBE_ARG, "--stream"])
            .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn()?;
        let probe = Self { child: Some(child), pending: None, reply: Vec::with_capacity(256) };
        let fd = probe.child.as_ref().unwrap().stdout.as_ref().unwrap().as_raw_fd();
        if unsafe { libc::fcntl(fd, libc::F_SETFL, libc::O_NONBLOCK) } < 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(probe)
    }

    pub fn sample(slot: &mut Option<Self>, pid: Option<u32>, position: bool, outside: bool) -> Option<CursorSample> {
        let probe = match slot {
            Some(probe) => probe,
            None => match Self::start() {
                Ok(probe) => slot.insert(probe),
                Err(_) => return Some(CursorSample::default()),
            },
        };
        match probe.exchange(pid, position, outside) {
            Ok(sample) => sample,
            Err(_) => {
                *slot = None;
                Some(CursorSample::default())
            }
        }
    }

    fn exchange(&mut self, pid: Option<u32>, position: bool, outside: bool) -> io::Result<Option<CursorSample>> {
        let child = self.child.as_mut().unwrap();
        let mut sample = None;
        if let Some((started, previous_pid, previous_position)) = self.pending {
            let mut bytes = [0; 512];
            match child.stdout.as_mut().unwrap().read(&mut bytes) {
                Ok(0) => return Err(io::ErrorKind::UnexpectedEof.into()),
                Ok(n) => self.reply.extend_from_slice(&bytes[..n]),
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => {}
                Err(e) => return Err(e),
            }
            if self.reply.last() != Some(&b'\n') {
                if started.elapsed() >= Duration::from_millis(240) || self.reply.len() > 1024 {
                    return Err(io::ErrorKind::TimedOut.into());
                }
                return Ok(None);
            }
            if pid == previous_pid && position == previous_position {
                sample = Some(serde_json::from_slice(&self.reply)?);
            }
            self.reply.clear();
        }
        let mut request = serde_json::to_vec(&(pid, position, outside))?;
        request.push(b'\n');
        child.stdin.as_mut().unwrap().write_all(&request)?;
        self.pending = Some((Instant::now(), pid, position));
        Ok(sample)
    }
}

// Xlib's fatal I/O handler or a stalled server can only terminate this child.
// The next parent request starts a fresh connection.
pub fn run_cursor_stream() {
    extern "C" { fn ualarm(usecs: libc::c_uint, interval: libc::c_uint) -> libc::c_uint; }
    let mut primary = None;
    let mut stdout = io::stdout().lock();
    for line in io::stdin().lock().lines().map_while(Result::ok) {
        let Ok((pid, position, outside)) = serde_json::from_str::<(Option<u32>, bool, bool)>(&line) else { break };
        unsafe { ualarm(240_000, 0); }
        let result = if outside {
            if primary.is_none() {
                primary = std::env::var("DISPLAY").ok().and_then(|name| X11Display::open(&name));
            }
            let pos = primary.as_ref().and_then(X11Display::pointer);
            if pos.is_none() { primary = None; }
            CursorSample { position: pos, ..CursorSample::default() }
        } else {
            sample_cursor(pid, position)
        };
        unsafe { ualarm(0, 0); }
        if serde_json::to_writer(&mut stdout, &result).is_err()
            || stdout.write_all(b"\n").and_then(|_| stdout.flush()).is_err() { break; }
    }
}

impl Drop for CursorProbe {
    fn drop(&mut self) {
        let Some(mut child) = self.child.take() else {
            return;
        };
        if !matches!(child.try_wait(), Ok(Some(_))) {
            let _ = child.kill();
            // Reap off the Qt thread even if the kernel hasn't delivered SIGKILL yet.
            std::thread::spawn(move || {
                let _ = child.wait();
            });
        }
    }
}

#[repr(C)]
struct XFixesCursorImage {
    x: libc::c_short,
    y: libc::c_short,
    width: libc::c_ushort,
    height: libc::c_ushort,
    xhot: libc::c_ushort,
    yhot: libc::c_ushort,
    cursor_serial: c_ulong,
    pixels: *const c_ulong,
}

struct X11Display {
    display: *mut c_void,
    root: c_ulong,
    library: *mut c_void,
    fixes: *mut c_void,
    close: unsafe extern "C" fn(*mut c_void) -> c_int,
    free: unsafe extern "C" fn(*mut c_void) -> c_int,
}

// The X11 libraries are optional on native Wayland installations.
macro_rules! x11_symbol {
    ($library:expr, $name:literal, $ty:ty) => {{
        static FUNCTION: OnceLock<Option<$ty>> = OnceLock::new();
        (*FUNCTION.get_or_init(|| {
            let address = libc::dlsym($library, concat!($name, "\0").as_ptr().cast());
            (!address.is_null()).then(|| std::mem::transmute::<*mut c_void, $ty>(address))
        }))?

    }};
}

impl X11Display {
    fn open(name: &str) -> Option<Self> {
        let name = CString::new(name).ok()?;
        unsafe {
            let library = {
                static X11: OnceLock<usize> = OnceLock::new();
                *X11.get_or_init(|| libc::dlopen(c"libX11.so.6".as_ptr(), libc::RTLD_LAZY) as usize) as *mut c_void
            };
            if library.is_null() {
                return None;
            }
            let open = x11_symbol!(library, "XOpenDisplay", unsafe extern "C" fn(*const c_char) -> *mut c_void);
            let close = x11_symbol!(library, "XCloseDisplay", unsafe extern "C" fn(*mut c_void) -> c_int);
            let default_root = x11_symbol!(library, "XDefaultRootWindow", unsafe extern "C" fn(*mut c_void) -> c_ulong);
            let free = x11_symbol!(library, "XFree", unsafe extern "C" fn(*mut c_void) -> c_int);
            let display = open(name.as_ptr());
            if display.is_null() {
                return None;
            }
            Some(Self {
                display,
                root: default_root(display),
                library,
                fixes: std::ptr::null_mut(),
                close,
                free,
            })
        }
    }

    fn cardinal(&self, name: &std::ffi::CStr) -> Option<u32> {
        type GetProperty = unsafe extern "C" fn(
            *mut c_void, c_ulong, c_ulong, libc::c_long, libc::c_long, c_int, c_ulong,
            *mut c_ulong, *mut c_int, *mut c_ulong, *mut c_ulong, *mut *mut c_void,
        ) -> c_int;
        const XA_CARDINAL: c_ulong = 6;
        unsafe {
            let intern = x11_symbol!(self.library, "XInternAtom", unsafe extern "C" fn(*mut c_void, *const c_char, c_int) -> c_ulong);
            let get = x11_symbol!(self.library, "XGetWindowProperty", GetProperty);
            let atom = intern(self.display, name.as_ptr(), 1);
            if atom == 0 {
                return None;
            }
            let (mut kind, mut format, mut count, mut remaining) = (0, 0, 0, 0);
            let mut value = std::ptr::null_mut();
            let status = get(self.display, self.root, atom, 0, 1, 0, XA_CARDINAL,
                &mut kind, &mut format, &mut count, &mut remaining, &mut value);
            if value.is_null() {
                return None;
            }
            let result = (status == 0 && kind == XA_CARDINAL && format == 32 && count == 1)
                .then(|| *value.cast::<c_ulong>() as u32);
            (self.free)(value);
            result
        }
    }

    fn cursor_visible(&mut self) -> Option<bool> {
        unsafe {
            self.fixes = {
                static XFIXES: OnceLock<usize> = OnceLock::new();
                *XFIXES.get_or_init(|| libc::dlopen(c"libXfixes.so.3".as_ptr(), libc::RTLD_LAZY) as usize) as *mut c_void
            };
            if self.fixes.is_null() {
                return None;
            }
            let query = x11_symbol!(self.fixes, "XFixesQueryExtension", unsafe extern "C" fn(*mut c_void, *mut c_int, *mut c_int) -> c_int);
            let get = x11_symbol!(self.fixes, "XFixesGetCursorImage", unsafe extern "C" fn(*mut c_void) -> *mut XFixesCursorImage);
            let (mut event, mut error) = (0, 0);
            if query(self.display, &mut event, &mut error) != 0 {
                let image = get(self.display);
                if image.is_null() {
                    None
                } else {
                    let count = usize::from((*image).width) * usize::from((*image).height);
                    let visible = !(*image).pixels.is_null()
                        && (0..count.min(1_048_576)).any(|i| (*(*image).pixels.add(i) >> 24) & 0xff != 0);
                    (self.free)(image.cast());
                    Some(visible)
                }
            } else {
                None
            }
        }
    }

    fn pointer(&self) -> Option<X11PointerPosition> {
        type QueryPointer = unsafe extern "C" fn(
            *mut c_void, c_ulong, *mut c_ulong, *mut c_ulong, *mut c_int, *mut c_int,
            *mut c_int, *mut c_int, *mut c_uint,
        ) -> c_int;
        unsafe {
            let query = x11_symbol!(self.library, "XQueryPointer", QueryPointer);
            let width = x11_symbol!(self.library, "XDisplayWidth", unsafe extern "C" fn(*mut c_void, c_int) -> c_int);
            let height = x11_symbol!(self.library, "XDisplayHeight", unsafe extern "C" fn(*mut c_void, c_int) -> c_int);
            let screen = x11_symbol!(self.library, "XDefaultScreen", unsafe extern "C" fn(*mut c_void) -> c_int);
            let (mut root, mut child, mut x, mut y, mut wx, mut wy, mut mask) = (0, 0, 0, 0, 0, 0, 0);
            let ok = query(self.display, self.root, &mut root, &mut child, &mut x, &mut y, &mut wx, &mut wy, &mut mask);
            let screen = screen(self.display);
            let width = width(self.display, screen);
            let height = height(self.display, screen);
            (ok != 0 && width > 0 && height > 0).then_some(X11PointerPosition {
                x,
                y,
                width,
                height,
                buttons: mask,
                #[cfg(target_pointer_width="64")]
                child_window: child,
                #[cfg(target_pointer_width="32")]
                child_window: u64::from(child),
            })
        }
    }
}

impl Drop for X11Display {
    fn drop(&mut self) {
        unsafe {
            (self.close)(self.display);
        }
    }
}

pub fn primary_x11_pointer() -> Option<X11PointerPosition> {
    X11Display::open(&std::env::var("DISPLAY").ok()?)?.pointer()
}

// wlroots creates the listening sockets in Gamescope before it starts Xwayland.
// A nonblocking connect and SO_PEERCRED identify that instance without sending an X11 request.
fn x11_socket_owner(path: &Path) -> Option<u32> {
    let bytes = path.as_os_str().as_bytes();
    unsafe {
        let mut addr: libc::sockaddr_un = std::mem::zeroed();
        if bytes.len() >= addr.sun_path.len() {
            return None;
        }
        addr.sun_family = libc::AF_UNIX as _;
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), addr.sun_path.as_mut_ptr().cast(), bytes.len());
        let fd = libc::socket(libc::AF_UNIX, libc::SOCK_STREAM | libc::SOCK_CLOEXEC | libc::SOCK_NONBLOCK, 0);
        if fd < 0 {
            return None;
        }
        let socket = OwnedFd::from_raw_fd(fd);
        let size = std::mem::offset_of!(libc::sockaddr_un, sun_path) + bytes.len() + 1;
        if libc::connect(socket.as_raw_fd(), (&addr as *const libc::sockaddr_un).cast(), size as libc::socklen_t) != 0 {
            return None;
        }
        let mut cred: libc::ucred = std::mem::zeroed();
        let mut size = std::mem::size_of::<libc::ucred>() as libc::socklen_t;
        if libc::getsockopt(socket.as_raw_fd(), libc::SOL_SOCKET, libc::SO_PEERCRED,
            (&mut cred as *mut libc::ucred).cast(), &mut size) != 0 || cred.uid != libc::geteuid() {
            return None;
        }
        u32::try_from(cred.pid).ok().filter(|pid| *pid != 0)
    }
}

fn gamescope_cursor_sample(pid: u32, include_position: bool) -> Option<CursorSample> {
    let mut displays = Vec::new();
    for entry in fs::read_dir("/tmp/.X11-unix").ok()?.flatten() {
        let name = entry.file_name();
        let Some(number) = name.to_str().and_then(|name| name.strip_prefix('X')).and_then(|name| name.parse::<u32>().ok()) else {
            continue;
        };
        let Some(owner) = x11_socket_owner(&entry.path()) else { continue };
        if (pid != 0 && owner == pid) || (pid == 0 && fs::read_to_string(format!("/proc/{owner}/comm"))
            .is_ok_and(|name| name.trim() == "gamescope" || name.starts_with("gamescope-"))) {
            displays.push((number, owner));
        }
    }
    displays.sort_unstable();
    let &(_, owner) = displays.first()?;
    if displays.iter().any(|(_, candidate)| *candidate != owner) {
        return None;
    }
    let grabbed = fs::read(format!("/proc/{owner}/cmdline")).is_ok_and(|command| {
        command.split(|byte| *byte == 0).take_while(|arg| *arg != b"--")
            .any(|arg| arg == b"--force-grab-cursor")
    });
    let multiple = displays.len() > 1;
    for (number, _) in displays {
        let Some(display) = X11Display::open(&format!(":{number}")) else { continue };
        if display.cardinal(c"GAMESCOPE_PID") != Some(owner)
            || (multiple && display.cardinal(c"GAMESCOPE_XWAYLAND_SERVER_ID") != Some(0)) {
            continue;
        }
        let visible = match display.cardinal(c"GAMESCOPE_CURSOR_VISIBLE_FEEDBACK") {
            Some(0) => Some(false),
            Some(1) => Some(true),
            _ => None,
        };
        // The host position is frozen during a grab. Gamescope still moves and
        // paints its own cursor in the nested Xwayland coordinate space.
        let position = if grabbed {
            (visible == Some(true)).then(|| display.pointer()).flatten()
        } else {
            include_position.then(primary_x11_pointer).flatten()
        };
        return Some(CursorSample {
            visible,
            position,
            gamescope_grabbed: Some(grabbed),
            gamescope_display: grabbed.then_some(number),
            gamescope_owner: grabbed.then_some(owner),
        });
    }
    None
}

pub fn sample_cursor(gamescope_pid: Option<u32>, include_position: bool) -> CursorSample {
    if let Some(pid) = gamescope_pid {
        return gamescope_cursor_sample(pid, include_position).unwrap_or_default();
    }
    let Some(mut display) = std::env::var("DISPLAY").ok().and_then(|name| X11Display::open(&name)) else {
        return CursorSample::default();
    };
    CursorSample {
        visible: display.cursor_visible(),
        position: include_position.then(|| display.pointer()).flatten(),
        ..CursorSample::default()
    }
}

#[cfg(test)]
mod cursor_tests {
    use super::*;

    #[test]
    fn an_unresponsive_probe_returns_an_unknown_cursor_state() {
        // An empty nonblocking pipe reproduces a pending X11 response.
        let mut child = Command::new("sleep").arg("30").stdout(Stdio::piped()).spawn().unwrap();
        let fd = child.stdout.as_mut().unwrap().as_raw_fd();
        unsafe { libc::fcntl(fd, libc::F_SETFL, libc::O_NONBLOCK); }
        let mut slot = Some(CursorProbe {
            child: Some(child), pending: Some((Instant::now() - Duration::from_secs(1), None, false)), reply: Vec::new(),
        });
        let sample = CursorProbe::sample(&mut slot, None, false, false).unwrap();
        assert!(slot.is_none());
        assert_eq!(sample.visible, None);
        assert!(sample.position.is_none());
    }
}
