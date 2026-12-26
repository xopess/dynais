use dynais_core::boundary::{self,StateLock};
use std::{
    collections::BTreeMap, ffi::{c_char, CStr}, path::Path,
    sync::{mpsc, Arc, OnceLock}, thread, time::{Duration, Instant},
};
use serde::Serialize;
use serde_json::Value;
mod managed;
mod copy;
pub(crate) use managed::{Action, Job};
pub(crate) use copy::copy_from_shelf;

#[derive(Clone, Default, Debug, PartialEq, Serialize)]
pub struct Task {
    pub key: String,
    pub kind: String,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub manager: Option<String>,
    #[serde(skip)]
    pub restart_notice: bool,
    #[serde(skip_serializing_if = "str::is_empty")]
    pub control: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ticket: Option<u32>,
    pub destination: Option<String>,
    pub phase: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reported_title: Option<String>,
    pub done_bytes: Option<u64>,
    pub total_bytes: Option<u64>,
    pub done_items: Option<u64>,
    pub total_items: Option<u64>,
    pub rate: Option<f64>,
    pub eta: Option<u64>,
    pub percent: Option<f64>,
}

const DISPLAY_DELAY: Duration = Duration::from_millis(2500);
const RESULT_TIME: Duration = Duration::from_secs(3);
enum Event {
    Stop, Bus(Value), Processes(Vec<Task>), Preview,
    Publish(Box<Task>, Option<mpsc::SyncSender<Action>>),
    Control(String, u32, String),
}

pub(crate) fn control(key: String, ticket: u32, action: String) {
    if let Some(tx) = INPUT.get() {
        let _ = tx.try_send(Event::Control(key, ticket, action));
    }
}
static INPUT: OnceLock<mpsc::SyncSender<Event>> = OnceLock::new();
extern "C" {
    fn qt_progress_observe(kde: bool);
    fn qt_progress_stop();
}
static WORKERS: std::sync::Mutex<Vec<thread::JoinHandle<()>>> = std::sync::Mutex::new(Vec::new());
pub fn stop() {
    unsafe {
        qt_progress_stop();
    }
    if let Some(tx) = INPUT.get() {
        let _ = tx.send(Event::Stop);
    }
    let workers = std::mem::take(&mut *WORKERS.state_guard());
    for worker in workers {
        let _ = worker.join();
    }
    copy::stop();
}

pub fn start(engine: Arc<crate::engine::DynaisEngine>) {
    let (tx, rx) = mpsc::sync_channel(64);
    if INPUT.set(tx.clone()).is_err() { return; }
    let kde = engine.current_desktop.contains("kde") || engine.current_desktop.contains("plasma");
    WORKERS.state_guard().extend([
        thread::spawn(move || unsafe { qt_progress_observe(kde) }),
        thread::spawn(move || run(engine, rx)),
    ]);
    crate::progress_proc::start(move |tasks| {
        let _ = tx.try_send(Event::Processes(tasks));
    });
}

pub fn preview() {
    if let Some(tx) = INPUT.get() {
        let _ = tx.try_send(Event::Preview);
    }
}

#[no_mangle]
/// # Safety
/// Non-null pointers must be live for this call. Text arguments are NUL-terminated.
/// The context, if present, is borrowed from the matching boxed Arc in main.
pub unsafe extern "C" fn rust_progress_event(data: *const c_char) {
    boundary::callback(|| {
        if data.is_null() {
            return;
        }
        if let Some(tx) = INPUT.get() {
            if let Ok(event) = serde_json::from_slice(unsafe { CStr::from_ptr(data) }.to_bytes()) {
                let _ = tx.try_send(Event::Bus(event));
            }
        }
    });
}

struct Entry {
    task: Task,
    visible: Instant,
    expires: Option<Instant>,
    local_file: Option<std::path::PathBuf>,
    confirmed: bool,
    source_location: Location,
    job_verb: Option<String>,
    pk_restart: bool,
    pk_flags: u64,
    controller: Option<mpsc::SyncSender<Action>>,
}
impl Entry {
    fn new(key: String, kind: &str, phase: &str, now: Instant) -> Self {
        Self { task: Task {key, kind: kind.into(), phase: phase.into(), ..Task::default()},
            visible: now + DISPLAY_DELAY, expires: None, local_file: None, confirmed:false, source_location: Location::Unknown, job_verb: None, pk_restart: false, pk_flags: 0, controller: None }
    }
    fn finish(&mut self, phase: &str, now: Instant) {
        self.task.phase = phase.into();
        self.task.rate = None;
        self.task.eta = None;
        if phase == "completed" { self.task.percent = Some(100.); self.task.done_items = self.task.total_items; self.task.done_bytes = self.task.total_bytes; }
        self.expires = Some(if now < self.visible { now } else { now + RESULT_TIME });
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Location { Local, Remote, Trash, Unknown }

pub(super) fn location(value: &str) -> Location {
    if value.starts_with('/') || value.starts_with("file:///") {
        return Location::Local;
    }
    match value.split_once(':').map(|(scheme, _)| scheme) {
        Some("trash") => Location::Trash,
        Some("http" | "https" | "ftp" | "ftps" | "sftp" | "smb" | "fish" | "webdav" | "webdavs" | "dav" | "davs" | "nfs" | "mtp") => Location::Remote,
        _ => Location::Unknown,
    }
}

fn job_phase(verb: Option<&str>, source: Location, dest: Location) -> &'static str {
    let verb = verb.unwrap_or("").trim().trim_end_matches(['.', '…']).trim();
    match verb {
        "Deleting" | "Siliniyor" => "delete",
        "Trashing" | "Moving to Trash" | "Çöp Kutusuna Taşınıyor" => "trash",
        _ if dest == Location::Trash => "trash",
        "Moving" | "Taşınıyor" => "move",
        "Renaming" | "Yeniden Adlandırılıyor" => "rename",
        "Downloading" | "İndiriliyor" => "download",
        "Uploading" | "Karşıya yükleniyor" | "Karşıya Yükleniyor" => "upload",
        "" | "Transferring" | "Aktarılıyor" | "Copying" | "Kopyalanıyor" => match (source, dest) {
            (Location::Remote, Location::Local) => "download",
            (Location::Local, Location::Remote) => "upload",
            _ if matches!(verb, "Copying" | "Kopyalanıyor") => "copy",
            _ => "operation",
        },
        _ => "operation",
    }
}

type Entries = BTreeMap<String, Entry>;

fn run(engine: Arc<crate::engine::DynaisEngine>, rx: mpsc::Receiver<Event>) {
    let mut jobs = Entries::new();
    let mut processes = Vec::new();
    let mut published = Vec::new();
    let trace = std::env::var_os("DYNAIS_PROGRESS_TRACE").is_some();
    loop {
        let now = Instant::now();
        jobs.retain(|_, e| e.expires.is_none_or(|deadline| deadline > now));
        for e in jobs.values_mut().filter(|e| e.task.phase == "flushing") {
            match e.local_file.as_deref().and_then(crate::progress_proc::writeback_pending) {
                Some(false) => e.finish("completed", now),
                None => e.finish("ended", now),
                Some(true) => {}
            }
        }
        let mut tasks = processes.clone();
        tasks.extend(jobs.values().filter(|e| e.confirmed && e.visible <= now).map(|e| e.task.clone()));
        if tasks != published {
            if trace {
                for t in &tasks {
                    if !published.iter().any(|p: &Task| p.key == t.key && p.phase == t.phase) {
                        eprintln!("[dynais-progress] kind={} phase={}", t.kind, t.phase);
                    }
                }
            }
            engine.set_progress(tasks.clone());
            published = tasks;
        }
        let deadline = jobs.values().flat_map(|e| [
            (e.confirmed && e.visible > now).then_some(e.visible),
            e.expires,
            (e.task.phase == "flushing").then_some(now + Duration::from_secs(1))
        ]).flatten().min();
        let event = match deadline {
            Some(t) => match rx.recv_timeout(t.saturating_duration_since(Instant::now())) {
                Ok(e) => e, Err(mpsc::RecvTimeoutError::Timeout) => continue, Err(_) => break,
            },
            None => match rx.recv() { Ok(e) => e, Err(_) => break },
        };
        let now = Instant::now();
        match event {
            Event::Stop => break,
            Event::Processes(new) => processes = new,
            Event::Publish(task, controller) => managed::publish(&mut jobs, *task, controller, now),
            Event::Control(key, ticket, action) => {
                if let Some(entry) = jobs.get_mut(&key) {
                    managed::dispatch(entry, ticket, &action);
                }
            }
            Event::Bus(v) => bus_event(&mut jobs, &v, now),
            Event::Preview => {
                let key = "progress:preview";
                let mut e = Entry::new(key.into(), "transfer", "preview", now);
                e.visible = now;
                e.confirmed = true;
                e.task.name = engine
                    .state
                    .state_guard()
                    .tr
                    .get("progress_preview")
                    .cloned()
                    .unwrap_or_default();
                e.task.percent = Some(60.);
                e.expires = Some(now + Duration::from_secs(6));
                jobs.insert(key.into(), e);
            }
        }
    }
}

fn packagekit_item(task: &mut Task, id: &Value, phase: Option<&str>) {
    let Some(name) = id.as_str().and_then(|id| id.split(';').next()) else { return };
    let phase = phase.unwrap_or(&task.phase).to_owned();
    crate::progress_proc::show_package(task, &phase, name);
}

fn packagekit_row(task: &mut Task, row: &Value) {
    let phase = match row[0].as_u64().map(|info| info & 0xffff) {
        Some(10) => Some("download"),
        Some(11 | 12 | 19 | 20) => Some("install"),
        _ => None,
    };
    packagekit_item(task, &row[1], phase);
}

fn bus_event(jobs: &mut Entries, event: &Value, now: Instant) {
    let source = event["source"].as_str().unwrap_or("");
    let member = event["member"].as_str().unwrap_or("");
    let a = &event["args"];
    if member == "NameOwnerChanged" {
        if let Some(old) = a[1].as_str().filter(|s| !s.is_empty()) {
            let prefix = if source == "launcher" {
                if a[0] != old || a[2] != "" { return; }
                format!("launcher:{old}:")
            } else {
                format!("{source}:")
            };
            jobs.retain(|k, _| !k.starts_with(&prefix));
        }
        return;
    }
    let key = format!("{}:{}:{}", source, event["sender"].as_str().unwrap_or(""), event["path"].as_str().unwrap_or(""));
    match source {
        "pk" => {
            if member == "PropertiesChanged" {
                let p = &a[1];
                // PkRoleEnum: UpdatePackages and UpgradeSystem. Role 32 is RepoRemove.
                if p["Role"].as_u64().is_some_and(|r| !matches!(r, 22 | 33)) {
                    jobs.remove(&key);
                    return;
                }
                if p["Role"].is_u64() || p["TransactionFlags"].is_u64() {
                    let e = jobs.entry(key.clone()).or_insert_with(|| Entry::new(key.clone(), "update", "update", now));
                    if let Some(flags) = p["TransactionFlags"].as_u64() { e.pk_flags = flags; }
                    if p["Role"].is_u64() { e.task.manager = Some("PackageKit".into()); }
                    e.confirmed = e.task.manager.is_some() && e.pk_flags & (1 << 2) == 0;
                }
                if let Some(e) = jobs.get_mut(&key).filter(|e| e.expires.is_none()) {
                    let t = &mut e.task;
                    if let Some(n) = p["Status"].as_u64() {
                        t.phase = match n { 8 | 20..=24 => "download", 9 | 10 | 16 => "install", _ => "update" }.into();
                    }
                    if let Some(n) = p["Percentage"].as_u64() { t.percent = (n <= 100).then_some(n as f64); }
                    if let Some(n) = p["RemainingTime"].as_u64() { t.eta = (n > 0).then_some(n); }
                    if let Some(n) = p["Speed"].as_u64() { t.rate = (n > 0).then_some(n as f64); }
                    packagekit_item(t, &p["LastPackage"], None);
                }
            } else if let Some(e) = jobs.get_mut(&key).filter(|e| e.expires.is_none()) {
                match member {
                    "Package" => packagekit_row(&mut e.task, a),
                    "Packages" => {
                        if let Some(rows) = a[0].as_array() {
                            for row in rows { packagekit_row(&mut e.task, row); }
                        }
                    }
                    "ItemProgress" => {
                        let phase = match a[1].as_u64() {
                            Some(8) => Some("download"),
                            Some(9 | 10) => Some("install"),
                            _ => None,
                        };
                        packagekit_item(&mut e.task, &a[0], phase);
                    }
                    "RequireRestart" => {
                        // PkRestartEnum: system and security-system, excluding application/session restarts.
                        e.pk_restart |= matches!(a[0].as_u64(), Some(4 | 6));
                    }
                    "Finished" => {
                        let phase = match a[0].as_u64() {
                            Some(1) => "completed", Some(3 | 9) => "cancelled",
                            Some(2 | 6) => "failed", _ => "ended",
                        };
                        if e.confirmed && phase == "completed" && e.pk_restart && e.pk_flags & (1 << 3) == 0 {
                            e.task.restart_notice = true;
                            e.visible = now;
                        }
                        e.finish(phase, now);
                    }
                    "Destroy" => e.finish("ended", now),
                    _ => {}
                }
            }
        }
        "launcher" => {
            let key = format!("{key}:{}", a[0].as_str().unwrap_or_default());
            let p = &a[1];
            if p["progress-visible"] == false {
                if let Some(e) = jobs.get_mut(&key) { e.finish("ended",now); }
            } else if p["progress-visible"] == true || jobs.contains_key(&key) {
                let e = jobs.entry(key.clone()).or_insert_with(|| Entry::new(key,"transfer","operation",now));
                e.confirmed = true;
                if let Some(f) = p["progress"].as_f64() { e.task.percent = (0.0..=1.0).contains(&f).then_some(f*100.); }
            }
        }
        "job" => {
            if member == "terminate" {
                if let Some(e) = jobs.get_mut(&key) {
                    let phase = match a[0].as_u64() {
                        Some(1) => "cancelled", Some(0) => "completed", Some(_) => "failed",
                        None if !a[0].as_str().unwrap_or("").is_empty() => "failed",
                        None => "completed",
                    };
                    if phase == "completed" {
                        let pending = e.local_file.as_deref().and_then(crate::progress_proc::writeback_pending);
                        if !matches!(e.task.phase.as_str(), "delete" | "trash" | "rename") && pending == Some(true) && e.visible <= now && e.task.total_items == Some(1) {
                            e.task.phase = "flushing".into(); e.task.eta = None; e.task.rate = None; e.task.percent = None;
                        } else {
                            // A multi-file job or remote acknowledgement cannot prove local writeback.
                            e.finish(if matches!(e.task.phase.as_str(), "delete" | "trash" | "rename") || pending == Some(false) && e.task.total_items == Some(1) { "completed" } else { "ended" }, now);
                        }
                    } else { e.finish(phase,now); }
                }
                return;
            }
            let recognized = matches!(member,"update"|"setDestUrl"|"setTotalAmount"|"setProcessedAmount"|"setDescriptionField"|"setInfoMessage"|"setSpeed"|"setPercent");
            if !recognized { return; }
            let e = jobs.entry(key.clone()).or_insert_with(|| Entry::new(key,"transfer","operation",now));
            let t = &mut e.task;
            let fields = &a[0];
            if member == "update" {
                if let Some(title) = fields["title"].as_str().filter(|s| !s.is_empty()) {
                    t.reported_title = Some(title.into());
                    e.job_verb = Some(fields["jobVerb"].as_str().unwrap_or(title).into());
                }
                // KIO counts the current file as processed before its last byte.
                for (field, slot) in [("totalBytes",&mut t.total_bytes),("processedBytes",&mut t.done_bytes),("totalFiles",&mut t.total_items)] {
                    if let Some(n) = fields[field].as_u64() { *slot = Some(n); }
                }
                if let Some(dest) = fields["destUrl"].as_str().filter(|s| !s.is_empty())
                    .or_else(|| fields["descriptionValue2"].as_str().filter(|s| location(s) != Location::Unknown)) {
                    t.destination = Some(dest.into());
                }
                if let Some(s) = fields["descriptionValue1"].as_str().filter(|s| !s.is_empty()) { t.name = basename(s).into(); e.source_location = location(s); }
                if let Some(n) = fields["speed"].as_f64() { t.rate = (n > 0.).then_some(n); }
                if let Some(n) = fields["percent"].as_f64() { t.percent = (0.0..=100.).contains(&n).then_some(n); }
            } else {
                match member {
                    "setDestUrl" => t.destination = a[0].as_str().map(String::from),
                    "setInfoMessage" => {
                        if let Some(title) = a[0].as_str().filter(|s| !s.is_empty()) {
                            t.reported_title = Some(title.into());
                            e.job_verb = Some(title.into());
                        }
                    }
                    "setDescriptionField" if a[0] == 0 => {
                        let source = a[2].as_str().unwrap_or("");
                        e.source_location = location(source);
                        t.name = basename(source).into();
                    }
                    "setDescriptionField" if a[0] == 1 => t.destination = a[2].as_str().map(String::from),
                    "setSpeed" => t.rate = a[0].as_f64().filter(|r| *r > 0.),
                    "setPercent" => t.percent = a[0].as_f64().filter(|n| (0.0..=100.).contains(n)),
                    "setTotalAmount" | "setProcessedAmount" => {
                        let slot = match (member == "setTotalAmount", a[1].as_str()) {
                            (true,Some("bytes")) => &mut t.total_bytes,(false,Some("bytes")) => &mut t.done_bytes,
                            (true,Some("files")) => &mut t.total_items,_ => return,
                        };
                        *slot = a[0].as_u64();
                    }
                    _ => {}
                }
            }
            if e.expires.is_none() && t.phase != "flushing" {
                let dest = t.destination.as_deref().unwrap_or("");
                let phase = job_phase(e.job_verb.as_deref(), e.source_location, location(dest));
                if t.phase != phase { t.phase = phase.into(); }
                e.confirmed |= !dest.is_empty() || t.reported_title.is_some();
                let path = Path::new(dest.strip_prefix("file://").unwrap_or(dest));
                e.local_file = path.is_absolute().then(|| path.to_path_buf());
            }
            t.eta = t.rate.zip(t.total_bytes.zip(t.done_bytes)).map(|(r,(total,done))| (total.saturating_sub(done) as f64 / r).ceil() as u64);
        }
        _ => {}
    }
}
fn basename(s: &str) -> &str { s.trim_end_matches('/').rsplit('/').next().unwrap_or("") }

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn package_queries_do_not_create_updates_and_item_progress_is_not_global() {
        let mut jobs = Entries::new();
        let now = Instant::now();
        let event = |m: &str, a: Value| json!({"source":"pk","path":"/tx/1","sender":":1.2","member":m,"args":a});
        bus_event(&mut jobs, &event("PropertiesChanged",json!(["",{"Role":9},[]])),now);
        assert!(jobs.is_empty());
        bus_event(&mut jobs, &event("PropertiesChanged",json!(["",{"Role":22,"Percentage":101,"Status":8},[]])),now);
        bus_event(&mut jobs, &event("ItemProgress",json!(["kernel;1;x86_64;repo",1,90])),now);
        let entry = jobs.values().next().unwrap();
        assert_eq!(entry.task.percent,None);
        assert_eq!(entry.task.phase,"download");
        assert_eq!(entry.task.name,"kernel");
        assert!(entry.visible > now);
        bus_event(&mut jobs, &event("Finished",json!([3,100])),now + DISPLAY_DELAY);
        assert_eq!(jobs.values().next().unwrap().task.phase,"cancelled");
    }
    #[test]
    fn packagekit_system_upgrades_respect_restart_type_and_result() {
        for (restart, exit, flags, expected) in [
            (4, 1, 0, true), (6, 1, 0, true), (3, 1, 0, false), (4, 2, 0, false),
            (4, 3, 0, false), (4, 1, 4, false), (4, 1, 8, false),
        ] {
            let mut jobs = Entries::new();
            let now = Instant::now();
            let event = |m: &str, a: Value| json!({"source":"pk","path":"/tx","sender":":1.3","member":m,"args":a});
            bus_event(&mut jobs, &event("PropertiesChanged", json!(["",{"Role":32},[]])), now);
            assert!(jobs.is_empty());
            bus_event(&mut jobs, &event("PropertiesChanged", json!(["",{"TransactionFlags":flags},[]])), now);
            bus_event(&mut jobs, &event("PropertiesChanged", json!(["",{"Role":33},[]])), now);
            bus_event(&mut jobs, &event("Packages", json!([[[10,"mesa;1;x;repo",""],[10,"kernel;2;x;repo",""]]])), now);
            let entry = jobs.values().next().unwrap();
            assert_eq!(entry.task.name, "kernel, mesa");
            assert_eq!(entry.task.phase, "download");
            bus_event(&mut jobs, &event("RequireRestart", json!([restart,"kernel;2;x;repo"])), now);
            assert!(!jobs.values().next().unwrap().task.restart_notice);
            bus_event(&mut jobs, &event("Finished", json!([exit,100])), now);
            let entry = jobs.values().next().unwrap();
            assert_eq!(entry.task.restart_notice, expected);
            if expected { assert!(entry.visible <= now && entry.expires.unwrap() > now); }
        }
    }

    #[test]
    fn job_updates_keep_the_operation_across_incremental_reports() {
        for (title, source, dest, phase) in [
            ("Copying", "https://example.invalid/file", "/tmp/file", "download"),
            ("Kopyalanıyor", "/tmp/file", "sftp://example.invalid/file", "upload"),
            ("Copying", "/tmp/a", "/tmp/b", "copy"),
            ("Moving", "sftp://example.invalid/a", "/tmp/b", "move"),
            ("Moving", "/tmp/a", "trash:/a", "trash"),
            ("Siliniyor", "/tmp/a", "", "delete"),
            ("Renaming", "/tmp/a", "/tmp/b", "rename"),
            ("Arşiv açılıyor", "/tmp/a", "", "operation"),
        ] {
            let now = Instant::now();
            let mut jobs = Entries::new();
            let update = |fields| json!({"source":"job","sender":"s","path":"/job/1","member":"update","args":[fields]});
            for fields in [json!({"title":title}), json!({"descriptionValue1":source}),
                           json!({"destUrl":dest}), json!({"percent":52})] {
                bus_event(&mut jobs, &update(fields), now);
            }
            let job = jobs.values().next().unwrap();
            assert!(job.confirmed);
            assert_eq!(job.task.phase, phase);
            assert_eq!(job.task.reported_title.as_deref(), Some(title));
            assert_eq!(job.task.percent, Some(52.0));
        }
    }

    #[test]
    fn launcher_crash_removes_only_its_own_entries() {
        let mut jobs = Entries::new();
        for sender in [":1.2",":1.20"] {
            for uri in ["files","other"] {
                bus_event(&mut jobs,&json!({"source":"launcher","sender":sender,"member":"Update",
                    "args":[uri,{"progress-visible":true}]}),Instant::now());
            }
        }
        assert_eq!(jobs.len(),4);
        bus_event(&mut jobs,&json!({"source":"launcher","member":"NameOwnerChanged",
            "args":[":1.2",":1.2",""]}),Instant::now());
        assert_eq!(jobs.len(),2);
        assert!(jobs.keys().all(|k| k.starts_with("launcher::1.20:")));
    }

    #[test]
    fn launcher_percentage_alone_does_not_imply_a_copy() {
        let mut jobs = Entries::new();
        bus_event(&mut jobs, &json!({"source":"launcher", "member":"Update",
            "args":["application://files.desktop", {"progress-visible":true, "progress":0.42}]}), Instant::now());
        assert_eq!(jobs.values().next().unwrap().task.phase, "operation");
    }

    #[test]
    fn short_kde_job_does_not_flash() {
        let mut jobs = Entries::new();
        let now = Instant::now();
        let event = |m: &str, a: Value| json!({"source":"job","path":"/job/1","sender":":1.1","member":m,"args":a});
        bus_event(&mut jobs,&event("update",json!([{"destUrl":"/tmp/copy","totalBytes":200,"processedBytes":100,"speed":20}])),now);
        assert_eq!(jobs.values().next().unwrap().task.eta,Some(5));
        bus_event(&mut jobs,&event("terminate",json!([1,"",{}])),now);
        let entry=jobs.values().next().unwrap();
        assert!(entry.expires.unwrap() < entry.visible);
        assert_eq!(entry.task.phase,"cancelled");
    }
}
