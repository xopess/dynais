use serde_json::{json, Value};
use std::collections::HashMap;
use std::ffi::{c_char, c_int, c_uint, c_ulong, c_void, CString};
use std::fs;
use std::io::Read;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use dynais_core::desktop::which_bin;

// --- Fast Pure-Rust System Metrics & Task Manager Engine ---

#[derive(Default)]
pub struct TaskManagerSampler {
    prev_proc: HashMap<u32, (u64, u64)>,
    prev_sock: HashMap<(u32, String), u64>,
    pid_meta: HashMap<u32, (String, String, String, String)>,
    prev_sys_ticks: u64,
    prev_time: Option<Instant>,
    prev_net_bytes: Option<u64>,
}

pub fn fmt_mem(kb: u64) -> String {
    if kb >= 1024 * 1024 {
        format!("{:.1} GB", (kb as f64) / (1024.0 * 1024.0))
    } else {
        format!("{} MB", ((kb as f64) / 1024.0).round().max(1.0) as u64)
    }
}

pub fn fmt_rate(bps: f64) -> String {
    if bps >= 1024.0 * 1024.0 {
        format!("{:.1} MB/s", bps / (1024.0 * 1024.0))
    } else if bps >= 1024.0 {
        format!("{:.0} KB/s", bps / 1024.0)
    } else if bps >= 10.0 {
        format!("{} B/s", bps as u64)
    } else {
        "0 B/s".to_string()
    }
}

pub fn read_sys_metrics(prev_cpu: &mut (u64, u64)) -> (i32, bool, i32, i32) {
    let mut bat_pct = 100i32;
    let mut bat_charging = false;
    if let Ok(rd) = fs::read_dir("/sys/class/power_supply") {
        for entry in rd.flatten() {
            let name = entry.file_name();
            let s = name.to_string_lossy();
            if s.starts_with("BAT") {
                let p = entry.path();
                if let Ok(cap) = fs::read_to_string(p.join("capacity")) {
                    if let Ok(v) = cap.trim().parse::<i32>() {
                        bat_pct = v.clamp(0, 100);
                    }
                }
                if let Ok(st) = fs::read_to_string(p.join("status")) {
                    bat_charging = st.trim().eq_ignore_ascii_case("charging");
                }
                break;
            }
        }
    }

    let mut ram_pct = 0i32;
    if let Ok(mem) = fs::read_to_string("/proc/meminfo") {
        let mut total = 0u64;
        let mut avail = 0u64;
        for line in mem.lines() {
            if let Some(rest) = line.strip_prefix("MemTotal:") {
                total = rest
                    .split_whitespace()
                    .next()
                    .and_then(|x| x.parse().ok())
                    .unwrap_or(0);
            } else if let Some(rest) = line.strip_prefix("MemAvailable:") {
                avail = rest
                    .split_whitespace()
                    .next()
                    .and_then(|x| x.parse().ok())
                    .unwrap_or(0);
            }
            if total > 0 && avail > 0 {
                break;
            }
        }
        if total > 0 {
            ram_pct = (((total.saturating_sub(avail) as f64) / (total as f64)) * 100.0).round() as i32;
        }
    }

    let mut cpu_pct = 0i32;
    if let Ok(stat_txt) = fs::read_to_string("/proc/stat") {
        if let Some(first_line) = stat_txt.lines().next() {
            let vals: Vec<u64> = first_line
                .split_whitespace()
                .skip(1)
                .filter_map(|x| x.parse().ok())
                .collect();
            if vals.len() >= 4 {
                let idle = vals[3] + vals.get(4).copied().unwrap_or(0);
                let total: u64 = vals.iter().sum();
                let (pt, pi) = *prev_cpu;
                if pt > 0 && total > pt {
                    let dt = (total - pt) as f64;
                    let di = (idle.saturating_sub(pi)) as f64;
                    cpu_pct = (((dt - di).max(0.0) / dt) * 100.0).round() as i32;
                }
                *prev_cpu = (total, idle);
            }
        }
    }

    (bat_pct, bat_charging, cpu_pct.clamp(0, 100), ram_pct.clamp(0, 100))
}

impl TaskManagerSampler {
    pub fn sample(&mut self, sort_key: &str, prev_net_str: &str) -> (Vec<Value>, String) {
        let now = Instant::now();
        let dt = self
            .prev_time
            .map(|t| now.duration_since(t).as_secs_f64().max(0.20))
            .unwrap_or(1.0);
        self.prev_time = Some(now);

        let mut net_total_str = prev_net_str.to_string();

        // 1. System CPU ticks
        let mut sys_ticks = 0u64;
        if let Ok(stat_txt) = fs::read_to_string("/proc/stat") {
            if let Some(first) = stat_txt.lines().next() {
                sys_ticks = first
                    .split_whitespace()
                    .skip(1)
                    .filter_map(|x| x.parse::<u64>().ok())
                    .sum();
            }
        }
        let dsys = if self.prev_sys_ticks > 0 {
            sys_ticks.saturating_sub(self.prev_sys_ticks).max(1)
        } else {
            1
        };

        // 2. System network throughput (/proc/net/dev)
        if let Ok(net_txt) = fs::read_to_string("/proc/net/dev") {
            let mut net_bytes = 0u64;
            for line in net_txt.lines().skip(2) {
                let Some((iface, rest)) = line.split_once(':') else {
                    continue;
                };
                if iface.trim() == "lo" {
                    continue;
                }
                let cols: Vec<&str> = rest.split_whitespace().collect();
                if cols.len() >= 9 {
                    let rx = cols[0].parse::<u64>().unwrap_or(0);
                    let tx = cols[8].parse::<u64>().unwrap_or(0);
                    net_bytes = net_bytes.saturating_add(rx.saturating_add(tx));
                }
            }
            if let Some(prev_nb) = self.prev_net_bytes {
                if net_bytes >= prev_nb {
                    net_total_str = fmt_rate(((net_bytes - prev_nb) as f64) / dt);
                }
            }
            self.prev_net_bytes = Some(net_bytes);
        }

        // 3. Per-PID TCP throughput via `ss -tinpH` (if iproute2 `ss` is available)
        let mut net_bps_by_pid: HashMap<u32, f64> = HashMap::new();
        let mut new_sock: HashMap<(u32, String), u64> = HashMap::new();
        if let Some(ss_bin) = which_bin("ss") {
            if let Ok(out) = Command::new(ss_bin)
                .env("LC_ALL", "C")
                .args(["-tinpH"])
                .stderr(Stdio::null())
                .output()
            {
                let ss_out = String::from_utf8_lossy(&out.stdout);
                let mut cur_pids_fds: Vec<(u32, String)> = Vec::new();
                for sline in ss_out.lines() {
                    if !sline.starts_with(' ') && !sline.starts_with('\t') {
                        cur_pids_fds.clear();
                        let mut search = sline;
                        while let Some(idx) = search.find("pid=") {
                            let after = &search[idx + 4..];
                            let pid_end = after.find(|c: char| !c.is_ascii_digit()).unwrap_or(after.len());
                            if let Ok(pid) = after[..pid_end].parse::<u32>() {
                                let rest = &after[pid_end..];
                                if let Some(fd_idx) = rest.find("fd=") {
                                    let after_fd = &rest[fd_idx + 3..];
                                    let fd_end = after_fd
                                        .find(|c: char| !c.is_ascii_digit())
                                        .unwrap_or(after_fd.len());
                                    if fd_end > 0 {
                                        cur_pids_fds.push((pid, after_fd[..fd_end].to_string()));
                                    }
                                }
                            }
                            search = &after[pid_end..];
                        }
                    } else if !cur_pids_fds.is_empty() {
                        let parse_metric = |tag: &str| -> Option<u64> {
                            let idx = sline.find(tag)?;
                            let after = &sline[idx + tag.len()..];
                            let end = after
                                .find(|c: char| !c.is_ascii_digit())
                                .unwrap_or(after.len());
                            after[..end].parse().ok()
                        };
                        let sent = parse_metric("bytes_sent:")
                            .or_else(|| parse_metric("bytes_acked:"))
                            .unwrap_or(0);
                        let recv = parse_metric("bytes_received:").unwrap_or(0);
                        let tot = sent.saturating_add(recv);
                        if tot > 0 {
                            for (pid_i, fd_s) in cur_pids_fds.drain(..) {
                                let key = (pid_i, fd_s);
                                new_sock.insert(key.clone(), tot);
                                if let Some(&prev_tot) = self.prev_sock.get(&key) {
                                    if tot >= prev_tot {
                                        *net_bps_by_pid.entry(pid_i).or_insert(0.0) +=
                                            ((tot - prev_tot) as f64) / dt;
                                    }
                                }
                            }
                        } else {
                            cur_pids_fds.clear();
                        }
                    }
                }
            }
        }
        self.prev_sock = new_sock;

        let my_uid = unsafe { libc::getuid() };
        let page_kb = unsafe { (libc::sysconf(libc::_SC_PAGESIZE).max(4096) as u64) / 1024 };

        struct ProcGroup {
            name: String,
            app_key: String,
            cmd: String,
            pids: Vec<u32>,
            cpu: f64,
            mem_kb: u64,
            disk_bps: f64,
            net_bps: f64,
        }

        let mut new_proc: HashMap<u32, (u64, u64)> = HashMap::with_capacity(256);
        let mut grouped: HashMap<String, ProcGroup> = HashMap::with_capacity(64);

        if let Ok(rd) = fs::read_dir("/proc") {
            for entry in rd.flatten() {
                let fname = entry.file_name();
                let Some(fname_str) = fname.to_str() else { continue };
                if !fname_str.bytes().all(|b| b.is_ascii_digit()) {
                    continue;
                }
                let Ok(pid) = fname_str.parse::<u32>() else { continue };

                let Ok(meta) = entry.metadata() else { continue };
                use std::os::unix::fs::MetadataExt;
                if meta.uid() != my_uid {
                    continue;
                }

                let proc_path = entry.path();
                let Ok(stat_txt) = fs::read_to_string(proc_path.join("stat")) else {
                    continue;
                };
                let (Some(lparen), Some(rparen)) = (stat_txt.find('('), stat_txt.rfind(')')) else {
                    continue;
                };
                if rparen <= lparen || rparen + 2 >= stat_txt.len() {
                    continue;
                }
                let comm = &stat_txt[lparen + 1..rparen];
                let fields: Vec<&str> = stat_txt[rparen + 2..].split_whitespace().collect();
                if fields.len() < 22 {
                    continue;
                }
                let utime = fields[11].parse::<u64>().unwrap_or(0);
                let stime = fields[12].parse::<u64>().unwrap_or(0);
                let rss_pages = fields[21].parse::<i64>().unwrap_or(0).max(0) as u64;
                let mem_kb = rss_pages.saturating_mul(page_kb);
                let cpu_ticks = utime.saturating_add(stime);

                let mut io_bytes = 0u64;
                if let Ok(io_txt) = fs::read_to_string(proc_path.join("io")) {
                    for line in io_txt.lines() {
                        if let Some(r) = line.strip_prefix("read_bytes:") {
                            io_bytes = io_bytes.saturating_add(r.trim().parse().unwrap_or(0));
                        } else if let Some(w) = line.strip_prefix("write_bytes:") {
                            io_bytes = io_bytes.saturating_add(w.trim().parse().unwrap_or(0));
                        }
                    }
                }

                new_proc.insert(pid, (cpu_ticks, io_bytes));
                let mut cpu_pct = 0.0;
                let mut disk_bps = 0.0;
                if let Some(&(prev_cpu_t, prev_io_b)) = self.prev_proc.get(&pid) {
                    if self.prev_sys_ticks > 0 && cpu_ticks >= prev_cpu_t {
                        cpu_pct = (((cpu_ticks - prev_cpu_t) as f64) / (dsys as f64)) * 100.0;
                    }
                    if io_bytes >= prev_io_b {
                        disk_bps = ((io_bytes - prev_io_b) as f64) / dt;
                    }
                }

                let (app_key, display_name, cmd_full) = if let Some((c_comm, ak, dn, cf)) =
                    self.pid_meta.get(&pid)
                {
                    if c_comm == comm {
                        (ak.clone(), dn.clone(), cf.clone())
                    } else {
                        self.resolve_proc_identity(pid, comm, &proc_path)
                    }
                } else {
                    self.resolve_proc_identity(pid, comm, &proc_path)
                };

                let net_bps = net_bps_by_pid.get(&pid).copied().unwrap_or(0.0);
                if let Some(g) = grouped.get_mut(&app_key) {
                    g.pids.push(pid);
                    g.cpu += cpu_pct;
                    g.mem_kb += mem_kb;
                    g.disk_bps += disk_bps;
                    g.net_bps += net_bps;
                } else {
                    grouped.insert(
                        app_key.clone(),
                        ProcGroup {
                            name: display_name,
                            app_key,
                            cmd: cmd_full,
                            pids: vec![pid],
                            cpu: cpu_pct,
                            mem_kb,
                            disk_bps,
                            net_bps,
                        },
                    );
                }
            }
        }

        self.prev_proc = new_proc;
        if self.pid_meta.len() > self.prev_proc.len() + 64 {
            self.pid_meta.retain(|k, _| self.prev_proc.contains_key(k));
        }
        self.prev_sys_ticks = sys_ticks;

        let mut items: Vec<ProcGroup> = grouped.into_values().collect();
        match sort_key {
            "mem" => items.sort_by(|a, b| {
                b.mem_kb
                    .cmp(&a.mem_kb)
                    .then_with(|| b.cpu.partial_cmp(&a.cpu).unwrap_or(std::cmp::Ordering::Equal))
            }),
            "disk" => items.sort_by(|a, b| {
                b.disk_bps
                    .partial_cmp(&a.disk_bps)
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then_with(|| b.cpu.partial_cmp(&a.cpu).unwrap_or(std::cmp::Ordering::Equal))
                    .then_with(|| b.mem_kb.cmp(&a.mem_kb))
            }),
            "net" => items.sort_by(|a, b| {
                b.net_bps
                    .partial_cmp(&a.net_bps)
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then_with(|| b.cpu.partial_cmp(&a.cpu).unwrap_or(std::cmp::Ordering::Equal))
                    .then_with(|| b.mem_kb.cmp(&a.mem_kb))
            }),
            _ => items.sort_by(|a, b| {
                b.cpu
                    .partial_cmp(&a.cpu)
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then_with(|| b.mem_kb.cmp(&a.mem_kb))
            }),
        }

        let mut rows = Vec::with_capacity(15);
        for it in items.into_iter().take(15) {
            let pids_csv = it
                .pids
                .iter()
                .map(|p| p.to_string())
                .collect::<Vec<_>>()
                .join(",");
            rows.push(json!({
                "name": it.name,
                "app_key": it.app_key,
                "cmd": it.cmd,
                "pidsCsv": pids_csv,
                "procCount": it.pids.len(),
                "iconUrl": "",
                "cpuText": format!("{:.1}%", it.cpu.min(999.9)),
                "memText": fmt_mem(it.mem_kb),
                "diskText": fmt_rate(it.disk_bps),
                "netText": fmt_rate(it.net_bps),
            }));
        }

        (rows, net_total_str)
    }

    fn resolve_proc_identity(
        &mut self,
        pid: u32,
        comm: &str,
        proc_path: &Path,
    ) -> (String, String, String) {
        let mut app_key = comm.to_lowercase();
        let mut display_name = comm.to_string();
        let mut cmd_full = comm.to_string();

        if let Ok(raw_bytes) = fs::read(proc_path.join("cmdline")) {
            let replaced: Vec<u8> = raw_bytes
                .into_iter()
                .map(|b| if b == 0 { b' ' } else { b })
                .collect();
            let raw_cmd = String::from_utf8_lossy(&replaced).trim().to_string();
            if !raw_cmd.is_empty() {
                cmd_full = raw_cmd.clone();
                let parts: Vec<&str> = raw_cmd.split_whitespace().collect();
                if let Some(first) = parts.first() {
                    let exe_name = Path::new(first)
                        .file_name()
                        .and_then(|s| s.to_str())
                        .unwrap_or("");
                    let exe_low = exe_name.to_lowercase();
                    if matches!(
                        exe_low.as_str(),
                        "python" | "python3" | "node" | "electron" | "java"
                    ) && parts.len() > 1
                    {
                        let arg_base = Path::new(parts[1])
                            .file_name()
                            .and_then(|s| s.to_str())
                            .unwrap_or("");
                        if !arg_base.is_empty() && !arg_base.starts_with('-') {
                            display_name = arg_base.to_string();
                            app_key = arg_base.to_lowercase();
                        }
                    } else if !exe_name.is_empty() {
                        display_name = exe_name.to_string();
                        app_key = exe_low;
                    }
                }
            }
        }

        for (grp_key, grp_label) in [
            ("chrome", "Google Chrome"),
            ("chromium", "Chromium"),
            ("firefox", "Firefox"),
            ("code", "VS Code"),
            ("discord", "Discord"),
            ("steam", "Steam"),
            ("spotify", "Spotify"),
            ("antigravity", "Antigravity"),
        ] {
            if app_key.contains(grp_key) {
                app_key = grp_key.to_string();
                display_name = grp_label.to_string();
                break;
            }
        }

        self.pid_meta.insert(
            pid,
            (
                comm.to_string(),
                app_key.clone(),
                display_name.clone(),
                cmd_full.clone(),
            ),
        );
        (app_key, display_name, cmd_full)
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
}

pub struct CursorProbe {
    child: Option<Child>,
    started: Instant,
}

impl CursorProbe {
    pub fn start(gamescope_pid: Option<u32>, include_position: bool) -> Option<Self> {
        let mut command = Command::new(std::env::current_exe().ok()?);
        command
            .arg(CURSOR_PROBE_ARG)
            .arg(gamescope_pid.map_or_else(String::new, |pid| pid.to_string()));
        if include_position {
            command.arg("position");
        }
        let child = command
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        Some(Self {
            child: Some(child),
            started: Instant::now(),
        })
    }

    // Xlib can block on connect, setup or a server reply. Only the helper talks to X11.
    pub fn poll(&mut self) -> Option<CursorSample> {
        let child = self.child.as_mut()?;
        match child.try_wait() {
            Ok(Some(status)) if status.success() => {
                let mut output = String::new();
                Some(
                    child.stdout.take()
                        .and_then(|mut pipe| pipe.read_to_string(&mut output).ok())
                        .and_then(|_| serde_json::from_str(&output).ok())
                        .unwrap_or_default(),
                )
            }
            Ok(None) if self.started.elapsed() < Duration::from_millis(240) => None,
            _ => Some(CursorSample::default()),
        }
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
        let symbol = libc::dlsym($library, concat!($name, "\0").as_ptr().cast());
        if symbol.is_null() {
            return None;
        }
        std::mem::transmute::<*mut c_void, $ty>(symbol)
    }};
}

impl X11Display {
    fn open(name: &str) -> Option<Self> {
        let name = CString::new(name).ok()?;
        unsafe {
            let library = libc::dlopen(c"libX11.so.6".as_ptr(), libc::RTLD_LAZY);
            if library.is_null() {
                return None;
            }
            let open = x11_symbol!(library, "XOpenDisplay", unsafe extern "C" fn(*const c_char) -> *mut c_void);
            let close = x11_symbol!(library, "XCloseDisplay", unsafe extern "C" fn(*mut c_void) -> c_int);
            let default_root = x11_symbol!(library, "XDefaultRootWindow", unsafe extern "C" fn(*mut c_void) -> c_ulong);
            let free = x11_symbol!(library, "XFree", unsafe extern "C" fn(*mut c_void) -> c_int);
            let display = open(name.as_ptr());
            if display.is_null() {
                libc::dlclose(library);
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
            self.fixes = libc::dlopen(c"libXfixes.so.3".as_ptr(), libc::RTLD_LAZY);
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
            })
        }
    }
}

impl Drop for X11Display {
    fn drop(&mut self) {
        unsafe {
            (self.close)(self.display);
            if !self.fixes.is_null() {
                libc::dlclose(self.fixes);
            }
            libc::dlclose(self.library);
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
        let child = Command::new("sleep").arg("30").spawn().unwrap();
        let mut probe = CursorProbe {
            child: Some(child),
            started: Instant::now() - Duration::from_secs(1),
        };
        let sample = probe.poll().unwrap();
        assert_eq!(sample.visible, None);
        assert!(sample.position.is_none());
    }
}
