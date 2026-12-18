use std::{
    collections::BTreeMap, ffi::{c_char, CStr}, path::Path,
    sync::{mpsc, Arc, OnceLock}, thread, time::{Duration, Instant},
};
use serde::Serialize;
use serde_json::Value;

#[derive(Clone, Default, Debug, PartialEq, Serialize)]
pub struct Task {
    pub key: String,
    pub kind: String,
    pub name: String,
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
enum Event { Bus(Value), Processes(Vec<Task>), Preview }
static INPUT: OnceLock<mpsc::Sender<Event>> = OnceLock::new();
extern "C" { fn qt_progress_observe(kde: bool); }

pub fn start(engine: Arc<crate::engine::DynaisEngine>) {
    let (tx, rx) = mpsc::channel();
    if INPUT.set(tx.clone()).is_err() { return; }
    let kde = engine.current_desktop.contains("kde") || engine.current_desktop.contains("plasma");
    thread::spawn(move || unsafe { qt_progress_observe(kde) });
    thread::spawn(move || run(engine, rx));
    crate::progress_proc::start(move |tasks| { let _ = tx.send(Event::Processes(tasks)); });
}

pub fn preview() {
    if let Some(tx) = INPUT.get() { let _ = tx.send(Event::Preview); }
}

#[no_mangle]
pub unsafe extern "C" fn rust_progress_event(data: *const c_char) {
    if data.is_null() { return; }
    if let Some(tx) = INPUT.get() {
        if let Ok(event) = serde_json::from_slice(CStr::from_ptr(data).to_bytes()) {
            let _ = tx.send(Event::Bus(event));
        }
    }
}

struct Entry {
    task: Task,
    visible: Instant,
    expires: Option<Instant>,
    local_file: Option<std::path::PathBuf>,
    confirmed: bool,
    source_location: Location,
    job_verb: Option<String>,
}
impl Entry {
    fn new(key: String, kind: &str, phase: &str, now: Instant) -> Self {
        Self { task: Task {key, kind: kind.into(), phase: phase.into(), ..Task::default()},
            visible: now + DISPLAY_DELAY, expires: None, local_file: None, confirmed:false, source_location: Location::Unknown, job_verb: None }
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
            Event::Processes(new) => processes = new,
            Event::Bus(v) => bus_event(&mut jobs, &v, now),
            Event::Preview => {
                let key = "progress:preview";
                let mut e = Entry::new(key.into(), "transfer", "preview", now);
                e.visible = now;
                e.confirmed = true;
                e.task.name = engine.state.lock().unwrap().tr.get("progress_preview").cloned().unwrap_or_default();
                e.task.percent = Some(60.);
                e.expires = Some(now + Duration::from_secs(6));
                jobs.insert(key.into(), e);
            }
        }
    }
}

fn bus_event(jobs: &mut Entries, event: &Value, now: Instant) {
    let source = event["source"].as_str().unwrap_or("");
    let member = event["member"].as_str().unwrap_or("");
    let a = &event["args"];
    if member == "NameOwnerChanged" {
        if a[1].as_str().is_some_and(|s| !s.is_empty()) {
            jobs.retain(|k, _| !k.starts_with(&format!("{source}:")));
        }
        return;
    }
    let key = format!("{}:{}:{}", source, event["sender"].as_str().unwrap_or(""), event["path"].as_str().unwrap_or(""));
    match source {
        "pk" => {
            if member == "PropertiesChanged" {
                let p = &a[1];
                if p["Role"].as_u64().is_some_and(|r| !matches!(r, 22 | 32)) { jobs.remove(&key); return; }
                if matches!(p["Role"].as_u64(), Some(22 | 32)) {
                    jobs.entry(key.clone()).or_insert_with(|| Entry::new(key.clone(),"update","update",now)).confirmed = true;
                }
                if let Some(e) = jobs.get_mut(&key) {
                    let t = &mut e.task;
                    if let Some(n) = p["Status"].as_u64() {
                        t.phase = match n { 8 | 20..=24 => "download", 9 | 10 | 16 => "install", _ => "update" }.into();
                    }
                    if let Some(n) = p["Percentage"].as_u64() { t.percent = (n <= 100).then_some(n as f64); }
                    if let Some(n) = p["RemainingTime"].as_u64() { t.eta = (n > 0).then_some(n); }
                    if let Some(n) = p["Speed"].as_u64() { t.rate = (n > 0).then_some(n as f64); }
                    if let Some(pkg) = p["LastPackage"].as_str() { t.name = pkg.split(';').next().unwrap_or("").into(); }
                }
            } else if let Some(e) = jobs.get_mut(&key) {
                match member {
                    "Package" | "ItemProgress" => {
                        let index = usize::from(member == "Package");
                        if let Some(pkg) = a[index].as_str() { e.task.name = pkg.split(';').next().unwrap_or("").into(); }
                    }
                    "Finished" => e.finish(match a[0].as_u64() { Some(1) => "completed", Some(3 | 8) => "cancelled", Some(2) => "failed", _ => "ended" }, now),
                    "Destroy" if e.expires.is_none() => e.finish("ended",now),
                    _ => {}
                }
            }
        }
        "launcher" => {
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
