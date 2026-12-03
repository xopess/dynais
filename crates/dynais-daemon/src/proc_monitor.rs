use serde_json::{json, Value};
use std::collections::HashMap;
use std::ffi::{c_char, c_int, c_uint, c_ulong, c_void, CString};
use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Instant;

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

type FnXOpenDisplay = unsafe extern "C" fn(*const c_char) -> *mut c_void;
type FnXCloseDisplay = unsafe extern "C" fn(*mut c_void) -> c_int;
type FnXDefaultRootWindow = unsafe extern "C" fn(*mut c_void) -> c_ulong;
type FnXDisplayDim = unsafe extern "C" fn(*mut c_void, c_int) -> c_int;
type FnXQueryPointer = unsafe extern "C" fn(
    *mut c_void,
    c_ulong,
    *mut c_ulong,
    *mut c_ulong,
    *mut c_int,
    *mut c_int,
    *mut c_int,
    *mut c_int,
    *mut c_uint,
) -> c_int;
type FnXFree = unsafe extern "C" fn(*mut c_void) -> c_int;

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
    atom: c_ulong,
    name: *const libc::c_char,
}
type FnXFixesGetCursorImage = unsafe extern "C" fn(*mut c_void) -> *mut XFixesCursorImage;

pub struct X11PointerQuerier {
    open_display: Option<FnXOpenDisplay>,
    close_display: Option<FnXCloseDisplay>,
    default_root: Option<FnXDefaultRootWindow>,
    disp_w: Option<FnXDisplayDim>,
    disp_h: Option<FnXDisplayDim>,
    query_ptr: Option<FnXQueryPointer>,
    xfree_fn: Option<FnXFree>,
    get_cursor_img: Option<FnXFixesGetCursorImage>,
}

impl X11PointerQuerier {
    fn primary_display_num() -> Option<u32> {
        let disp = std::env::var("DISPLAY").ok()?;
        let after_colon = disp.rsplit(':').next()?;
        let num_part = after_colon.split('.').next()?;
        num_part.parse::<u32>().ok()
    }

    fn gnome_setup_display_num() -> Option<u32> {
        let disp = std::env::var("GNOME_SETUP_DISPLAY").ok()?;
        if let Some(idx) = disp.rfind("/X") {
            return disp[idx + 2..].split('.').next()?.parse::<u32>().ok();
        }
        let after_colon = disp.rsplit(':').next()?;
        after_colon.split('.').next()?.parse::<u32>().ok()
    }

    /// Quick non-blocking AF_UNIX X11 handshake probe (<= 25ms) so stalled sockets like
    /// GNOME's Mutter setup display (`GNOME_SETUP_DISPLAY`) can NEVER hang `XOpenDisplay()`.
    fn is_x11_socket_responsive(num: u32) -> bool {
        use std::os::unix::net::UnixStream;
        let sock_path = format!("/tmp/.X11-unix/X{}", num);
        let Ok(stream) = UnixStream::connect(&sock_path) else {
            return false;
        };
        let _ = stream.set_nonblocking(true);
        // Minimal X11 SetupRequest (LSB 'l', proto 11.0, zero auth -> server replies >= 1 byte immediately)
        let setup_req: [u8; 12] = [b'l', 0, 11, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        let mut pfd = libc::pollfd {
            fd: std::os::unix::io::AsRawFd::as_raw_fd(&stream),
            events: libc::POLLOUT,
            revents: 0,
        };
        let w_rc = unsafe { libc::poll(&mut pfd, 1, 15) };
        if w_rc <= 0 {
            return false;
        }
        let sent = unsafe {
            libc::send(
                pfd.fd,
                setup_req.as_ptr() as *const c_void,
                setup_req.len(),
                libc::MSG_NOSIGNAL,
            )
        };
        if sent != setup_req.len() as isize {
            return false;
        }
        pfd.events = libc::POLLIN;
        pfd.revents = 0;
        let r_rc = unsafe { libc::poll(&mut pfd, 1, 25) };
        r_rc > 0 && (pfd.revents & libc::POLLIN) != 0
    }

    pub fn new() -> Self {
        unsafe {
            let name = CString::new("libX11.so.6").unwrap();
            let handle = libc::dlopen(name.as_ptr(), libc::RTLD_LAZY);
            if handle.is_null() {
                return Self {
                    open_display: None,
                    close_display: None,
                    default_root: None,
                    disp_w: None,
                    disp_h: None,
                    query_ptr: None,
                    xfree_fn: None,
                    get_cursor_img: None,
                };
            }
            let sym = |s: &str| -> *mut c_void {
                let cs = CString::new(s).unwrap();
                libc::dlsym(handle, cs.as_ptr())
            };
            let p_open = sym("XOpenDisplay");
            let p_close = sym("XCloseDisplay");
            let p_root = sym("XDefaultRootWindow");
            let p_w = sym("XDisplayWidth");
            let p_h = sym("XDisplayHeight");
            let p_q = sym("XQueryPointer");
            let p_free = sym("XFree");
            if p_open.is_null()
                || p_close.is_null()
                || p_root.is_null()
                || p_w.is_null()
                || p_h.is_null()
                || p_q.is_null()
            {
                return Self {
                    open_display: None,
                    close_display: None,
                    default_root: None,
                    disp_w: None,
                    disp_h: None,
                    query_ptr: None,
                    xfree_fn: None,
                    get_cursor_img: None,
                };
            }

            let mut p_cimg: *mut c_void = std::ptr::null_mut();
            let xf_name = CString::new("libXfixes.so.3").unwrap();
            let xf_handle = libc::dlopen(xf_name.as_ptr(), libc::RTLD_LAZY);
            if !xf_handle.is_null() {
                let cs = CString::new("XFixesGetCursorImage").unwrap();
                p_cimg = libc::dlsym(xf_handle, cs.as_ptr());
            }

            Self {
                open_display: Some(std::mem::transmute(p_open)),
                close_display: Some(std::mem::transmute(p_close)),
                default_root: Some(std::mem::transmute(p_root)),
                disp_w: Some(std::mem::transmute(p_w)),
                disp_h: Some(std::mem::transmute(p_h)),
                query_ptr: Some(std::mem::transmute(p_q)),
                xfree_fn: if p_free.is_null() {
                    None
                } else {
                    Some(std::mem::transmute(p_free))
                },
                get_cursor_img: if p_cimg.is_null() {
                    None
                } else {
                    Some(std::mem::transmute(p_cimg))
                },
            }
        }
    }

    /// Returns false if any active X11 / XWayland / Gamescope display has hidden or blanked the mouse cursor
    /// (e.g. CS2, Steam/Proton, SDL2/SDL3 relative mouse mode, MPV auto-hidden cursor).
    pub fn is_cursor_visible(&self) -> bool {
        let (Some(open_d), Some(close_d), Some(xfree), Some(get_img)) = (
            self.open_display,
            self.close_display,
            self.xfree_fn,
            self.get_cursor_img,
        ) else {
            return true;
        };

        let Ok(rd) = fs::read_dir("/tmp/.X11-unix") else {
            return true;
        };
        let primary_num = Self::primary_display_num();
        let gnome_setup_num = Self::gnome_setup_display_num();
        let mut nums: Vec<u32> = rd
            .flatten()
            .filter_map(|e| e.file_name().into_string().ok())
            .filter(|s| s.starts_with('X') && s.len() > 1)
            .filter_map(|s| s[1..].parse::<u32>().ok())
            .filter(|n| Some(*n) != gnome_setup_num)
            .collect();
        // Check higher display numbers (Gamescope :1/:2) first, then :0 (XWayland / X11)
        nums.sort_by(|a, b| b.cmp(a));

        for num in nums {
            if Some(num) != primary_num && !Self::is_x11_socket_responsive(num) {
                continue;
            }
            let dname = format!(":{}", num);
            let Ok(c_dname) = CString::new(dname.as_str()) else {
                continue;
            };
            unsafe {
                let d = open_d(c_dname.as_ptr());
                if d.is_null() {
                    continue;
                }
                let img = get_img(d);
                if img.is_null() {
                    close_d(d);
                    return false;
                }
                let w = (*img).width as usize;
                let h = (*img).height as usize;
                let px_ptr = (*img).pixels;
                let mut any_opaque = false;
                if w > 0 && h > 0 && !px_ptr.is_null() {
                    let count = (w * h).min(16384);
                    for i in 0..count {
                        let px = *px_ptr.add(i);
                        let alpha = (px >> 24) & 0xff;
                        if alpha > 16 {
                            any_opaque = true;
                            break;
                        }
                    }
                }
                xfree(img as *mut c_void);
                close_d(d);
                if !any_opaque {
                    return false;
                }
            }
        }
        true
    }

    pub fn query_all_displays(
        &self,
        min_display_num: u32,
    ) -> Vec<(String, i32, i32, i32, i32, u32)> {
        let mut res = Vec::new();
        let (Some(open_d), Some(close_d), Some(def_root), Some(dw), Some(dh), Some(qp)) = (
            self.open_display,
            self.close_display,
            self.default_root,
            self.disp_w,
            self.disp_h,
            self.query_ptr,
        ) else {
            return res;
        };

        let Ok(rd) = fs::read_dir("/tmp/.X11-unix") else {
            return res;
        };
        let primary_num = Self::primary_display_num();
        let gnome_setup_num = Self::gnome_setup_display_num();
        let mut socks: Vec<String> = rd
            .flatten()
            .filter_map(|e| e.file_name().into_string().ok())
            .filter(|s| s.starts_with('X'))
            .collect();
        socks.sort();

        for s in socks {
            let num_str = &s[1..];
            let Ok(num) = num_str.parse::<u32>() else {
                continue;
            };
            if num < min_display_num || Some(num) == gnome_setup_num {
                continue;
            }
            if min_display_num == 0 {
                if let Some(pnum) = primary_num {
                    if num != pnum {
                        continue;
                    }
                }
            }
            if Some(num) != primary_num && !Self::is_x11_socket_responsive(num) {
                continue;
            }
            let dname = format!(":{}", num);
            let Ok(c_dname) = CString::new(dname.as_str()) else {
                continue;
            };
            unsafe {
                let d = open_d(c_dname.as_ptr());
                if d.is_null() {
                    continue;
                }
                let root = def_root(d);
                let w = dw(d, 0);
                let h = dh(d, 0);
                let (mut r_ret, mut c_ret) = (0 as c_ulong, 0 as c_ulong);
                let (mut rx, mut ry, mut wx, mut wy) = (0i32, 0i32, 0i32, 0i32);
                let mut mask = 0u32;
                let ok = qp(
                    d, root, &mut r_ret, &mut c_ret, &mut rx, &mut ry, &mut wx, &mut wy, &mut mask,
                );
                close_d(d);
                if ok != 0 && w > 0 && h > 0 {
                    res.push((dname, rx, ry, w, h, mask));
                }
            }
        }
        res
    }
}
