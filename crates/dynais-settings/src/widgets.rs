//! A single settings worker owns the preview. QML receives a display-only
//! projection and a random confirmation ticket, never the secret or raw bytes.
use dynais_core::{
    activity,
    boundary::StateLock,
    config, ipc,
    widgets::{repository, Review, Store},
};
use serde_json::{json, Value};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Mutex,
};

struct Pending {
    repo: String,
    commit: String,
    review: Review,
    ticket: String,
    update: bool,
}
static PENDING: Mutex<Option<Pending>> = Mutex::new(None);
static LAST_STATE: Mutex<Option<Value>> = Mutex::new(None);
static BUSY: AtomicBool = AtomicBool::new(false);

struct BusyGuard;
impl Drop for BusyGuard {
    fn drop(&mut self) {
        BUSY.store(false, Ordering::Release);
    }
}

fn publish(value: Value) {
    *LAST_STATE.state_guard() = Some(value.clone());
    let data = json!({"widgetState":value}).to_string();
    unsafe { super::qt_settings_push_patch(data.as_ptr().cast(), data.len()) };
}
fn action(op: &str, a: String, b: String, digest: String) -> Result<Value, &'static str> {
    let store = Store::open()?;
    match op {
        "preview" => {
            let a = repository(&a)?.to_owned();
            let (commit, review) = Review::download(&a, &b)?;
            if !digest.is_empty() && digest.to_ascii_lowercase() != review.sha256 {
                return Err("digest");
            }
            let ticket = activity::token().ok_or("random")?;
            let update = store.load(&review.manifest.id).is_ok();
            let item = json!({"ticket":ticket,"repo":a,"commit":commit,"reference":b,
                "id":review.manifest.id,"version":review.manifest.version,"name":review.manifest.name,
                "icon":review.manifest.view.icon,"color":review.manifest.view.color,
                "domain":review.domain,"target":review.target(),"interval":review.interval(),
                "paths":review.paths(),"sha256":review.sha256,"bearer":review.bearer(),"update":update});
            *PENDING.state_guard() = Some(Pending {
                repo: a,
                commit,
                review,
                ticket,
                update,
            });
            return Ok(item);
        }
        "approve" => {
            let p = PENDING
                .state_guard()
                .take()
                .filter(|p| p.ticket == a)
                .ok_or("expired")?;
            let grant = p.review.grant();
            store.install(&p.repo, &p.commit, p.review, grant, p.update)?;
        }
        "enable" | "disable" => store.enable(&a, op == "enable")?,
        "remove" => store.remove(&a)?,
        "list" | "cancel" => return Ok(Value::Null),
        _ => return Err("invalid"),
    }
    if config::socket_path().exists() {
        ipc::request(&config::socket_path(), "WIDGETS_RELOAD").map_err(|_| "offline")?;
    }
    Ok(Value::Null)
}

pub fn run(op: String, a: String, b: String, digest: String) {
    if BUSY.swap(true, Ordering::AcqRel) {
        return;
    }
    let guard = BusyGuard;
    if a.len() > 160 || b.len() > 64 || digest.len() > 64 {
        publish(
            json!({"busy":false,"error":true,"detail":"limit","failedPreview":op=="preview",
            "limit":if a.len()>160 { 160 } else { 64 }}),
        );
        return;
    }
    let mut busy_state = LAST_STATE
        .state_guard()
        .clone()
        .unwrap_or_else(|| json!({}));
    if let Some(obj) = busy_state.as_object_mut() {
        obj.insert("busy".into(), json!(true));
    } else {
        busy_state = json!({"busy": true});
    }
    publish(busy_state);
    let worker = std::thread::Builder::new().name("widget-settings".into()).spawn(move || {
        let _guard = guard;
        let result = std::panic::catch_unwind(|| {
            if op != "approve" {
                PENDING.state_guard().take();
            }
            let result = action(&op, a, b, digest);
            let list = Store::open().and_then(|s| s.list());
            let detail = result.as_ref().err().or_else(|| list.as_ref().err()).copied();
            let error = detail.is_some();
            let items: Vec<_> = list
                .unwrap_or_default()
                .into_iter()
                .map(|w| {
                    json!({
                        "id":w.review.manifest.id,"version":w.review.manifest.version,"repo":w.repo,
                        "name":w.review.manifest.name,"icon":w.review.manifest.view.icon,"color":w.review.manifest.view.color,
                        "enabled":w.enabled,"target":w.review.target(),"needsSecret":w.needs_secret
                    })
                })
                .collect();
            let failed_preview = op == "preview" && error;
            json!({"busy":false,"error":error,"detail":detail,"failedPreview":failed_preview,"preview":result.ok(),"items":items})
        });
        publish(result.unwrap_or_else(|_| json!({"busy":false,"error":true,"detail":"worker"})));
    });
    if worker.is_err() {
        publish(json!({"busy":false,"error":true,"detail":"worker"}));
    }
}
