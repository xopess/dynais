use super::*;
use serde_json::{json, Value};
use std::{
    fs,
    os::unix::fs::{symlink, MetadataExt, PermissionsExt},
};

const REPO: &str = "publisher/widgets";
const COMMIT: &str = "abcdef0123456789abcdef0123456789abcdef01";

fn example() -> Value {
    json!({"schema":1,"id":"example","version":"1.0.0","name":"Example",
           "source":{"kind":"https","auth":"bearer","url":"https://api.example.org/path","refresh_seconds":30},
           "view":{"template":"progress","color":"#abcDEF","icon":"server","title":"$.name","progress":"$.list[0].value"}})
}
fn approved(value: Value) -> (Review, Approval) {
    let r = Review::parse(value.to_string().as_bytes()).unwrap();
    let grant = Approval {
        version: r.manifest.version.clone(),
        sha256: r.sha256.clone(),
        domain: r.domain.clone(),
        fields: r.paths(),
        bearer: true,
    };
    (r, grant)
}

#[test]
fn fixed_source_and_destination() {
    for (repo, commit) in [
        (REPO, "main"),
        ("../x", COMMIT),
        ("o/r/path", COMMIT),
        (REPO, &"z".repeat(40)),
    ] {
        assert!(Review::download(repo, commit).is_err());
    }
    for url in [
        "http://example.org/",
        "https://example.org:8443/",
        "https://api.local/",
        "https://api.localhost/",
        "https://api.example.org./",
        "https://user:pass@host.com/",
        "https://10.1.1.1/",
        "https://[::1]/",
        "https://[::ffff:127.0.0.1]/",
        "https://2130706433/",
        "https://127.1/",
        "file:///etc/passwd",
        "https://abc.com/#secret",
        "https://x.org\\@evil.com/",
        "https://a.org/\r\nx",
        "https://a.org/../path",
        "https://a.org/%xx#x",
    ] {
        assert!(endpoint(url).is_err(), "{url}");
    }
}

#[test]
fn closed_schema_and_limits() {
    for (key, value) in [
        ("schema", json!(2)),
        ("id", json!("../test")),
        ("version", json!("latest")),
        ("auth", json!("Basic")),
        ("refresh_seconds", json!(29)),
        ("refresh_seconds", json!(86401)),
        ("title", json!("a\u{202e}b")),
        ("exec", json!("sh")),
        ("qml", json!("foo")),
        ("js", json!("1+2")),
        ("headers", json!({})),
        ("fields", json!([])),
        (
            "fields",
            json!([{"path":"/name","label":"x","action":"run"}]),
        ),
        ("fields", json!([{"path":"/a/*","label":"x"}])),
        (
            "fields",
            json!([{"path":"/a","label":"x"},{"path":"/a","label":"y"}]),
        ),
    ] {
        let mut m = example();
        m[key] = value;
        assert!(Review::parse(m.to_string().as_bytes()).is_err(), "{key}");
    }
    assert!(Review::parse(&vec![b' '; MANIFEST_LIMIT + 1]).is_err());
}

#[test]
fn projection_is_scalar_bounded_and_excludes_secrets() {
    let (review, _) = approved(example());
    let data = br#"{"name":"<b>text</b>","list":[{"value":7}],"other":"secret"}"#;
    let card = review.project(data, Some("secret")).unwrap();
    assert_eq!(card.title, "<b>text</b>");
    assert_eq!(card.progress, Some(7.0));
    assert!(review.project(data, Some("text")).is_none());
    for name in [
        json!("bad\nvalue"),
        json!("x".repeat(161)),
        json!({}),
        json!([]),
        Value::Null,
    ] {
        let data = json!({"name":name,"list":[{"value":7}]});
        assert!(review.project(data.to_string().as_bytes(), None).is_none());
    }
    assert!(review.project(b"{}", None).is_none());
    assert!(review
        .project(&vec![b' '; RESPONSE_LIMIT + 1], None)
        .is_none());
}

#[test]
fn each_grant_is_required() {
    let d = tempfile::tempdir().unwrap();
    let store = Store::at(&d.path().join("widgets")).unwrap();
    for i in 0..5 {
        let (r, mut g) = approved(example());
        match i {
            0 => g.version = "2.0.0".into(),
            1 => g.sha256.clear(),
            2 => g.domain = "example.org".into(),
            3 => g.fields = "/name".into(),
            _ => g.bearer = false,
        }
        assert!(store.install(REPO, COMMIT, r, g, false).is_err());
    }
    assert!(store.list().unwrap().is_empty());
}

#[test]
fn token_and_version_lifecycle() {
    let d = tempfile::tempdir().unwrap();
    let dir = d.path().join("widgets");
    let store = Store::at(&dir).unwrap();
    let path = dir.join("example/install.json");
    let (r, g) = approved(example());
    store.install(REPO, COMMIT, r, g, false).unwrap();
    let item = store.load("example").unwrap();
    assert!(item.needs_secret);
    assert!(fetch_worker(item, Arc::new(AtomicBool::new(true))).is_err()); // missing token, no DNS
    assert_eq!(fs::metadata(&path).unwrap().mode() & 0o777, 0o600);
    assert!(store.secret("example", Some("x\r\nheader".into())).is_err());
    assert!(store.secret("example", Some("short".into())).is_err());
    fs::write(dir.join("example/secret.json"), b"invalid").unwrap();
    assert!(store.list().unwrap().iter().any(|w| w.review.manifest.id == "example" && w.needs_secret));
    store.secret("example", Some("test-token".into())).unwrap();
    assert!(!store.load("example").unwrap().needs_secret);
    assert_eq!(
        fs::metadata(dir.join("example/secret.json"))
            .unwrap()
            .mode()
            & 0o777,
        0o600
    );
    store.enable("example", false).unwrap();
    assert!(!store.load("example").unwrap().enabled);
    store.enable("example", true).unwrap();
    let (r, g) = approved(example());
    assert!(store.install(REPO, COMMIT, r, g, true).is_err());
    let mut m = example();
    m["version"] = json!("1.1.0");
    let (r, g) = approved(m.clone());
    assert!(store.install("another/repo", COMMIT, r, g, true).is_err());
    let (r, g) = approved(m);
    store.install(REPO, COMMIT, r, g, true).unwrap();
    assert!(store.load("example").unwrap().needs_secret);
    let raw = fs::read_to_string(&path).unwrap();
    assert!(!raw.contains("test-token"));
    fs::write(&path, raw.replace("api.example.org", "evil.example.org")).unwrap();
    assert!(store.load("example").is_err());
    store.remove("example").unwrap();
    assert_eq!(fs::read_dir(dir).unwrap().count(), 0);
}

#[test]
fn private_records_and_directory() {
    let d = tempfile::tempdir().unwrap();
    let dir = d.path().join("widgets");
    let store = Store::at(&dir).unwrap();
    let (r, g) = approved(example());
    store.install(REPO, COMMIT, r, g, false).unwrap();
    let path = dir.join("example/install.json");
    fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
    assert!(store.load("example").is_err());
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
    let other = d.path().join("other");
    fs::hard_link(&path, &other).unwrap();
    assert!(store.load("example").is_err());
    fs::remove_file(&path).unwrap();
    symlink(&other, &path).unwrap();
    assert!(store.load("example").is_err());
    store.remove("example").unwrap();
    assert!(other.is_file());
    assert!(store.remove("../other").is_err());
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o755)).unwrap();
    assert!(Store::at(&dir).is_err());
}

#[test]
fn path_syntax_duplicates_and_tagged_sources() {
    let ok = |m: &Value| Review::parse(m.to_string().as_bytes()).is_ok();
    assert!(ok(&example()));
    for path in [
        "$",
        "$..a",
        "$.a.b.c.d.e.f.g.h.i",
        "$.a[*]",
        "$.a[64]",
        "$.a[01]",
        "$.a[0] + 1",
        "$.script()",
        "file:///x",
        "$.a?.b",
    ] {
        let mut m = example();
        m["view"]["title"] = json!(path);
        assert!(!ok(&m));
    }
    for id in ["system", "sudo", "updater", "1abc", "A", "a.b", "../x"] {
        let mut m = example();
        m["id"] = json!(id);
        assert!(!ok(&m));
    }
    for n in [0, 29, 86401] {
        let mut m = example();
        m["source"]["refresh_seconds"] = json!(n);
        assert!(!ok(&m));
    }
    let mut m = example();
    m["source"] = json!({"kind":"ipc","feed":"test"});
    assert!(ok(&m));
    m["source"]["auth"] = json!("bearer");
    assert!(!ok(&m));
    let text = example().to_string();
    for duplicate in [
        text.replace("\"schema\":", "\"schema\":1,\"schema\":"),
        text.replace("\"icon\":", "\"icon\":\"server\",\"icon\":"),
        format!("{text}{{}}"),
    ] {
        assert!(Review::parse(duplicate.as_bytes()).is_err());
    }
    assert!(limited_json(&serde_json::to_vec(&vec![0; 9000]).unwrap()).is_none());
    assert!(limited_json(format!("{}0{}", "[".repeat(25), "]".repeat(25)).as_bytes()).is_none());
}

#[test]
fn interrupted_removal_and_other_records() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("widgets");
    let s = Store::at(&dir).unwrap();
    for name in ["example", "other"] {
        let mut m = example();
        m["id"] = json!(name);
        let (r, g) = approved(m);
        s.install(REPO, COMMIT, r, g, false).unwrap();
    }
    let bytes = fs::read(dir.join("other/install.json")).unwrap();
    fs::rename(dir.join("example"), dir.join(".remove-example")).unwrap();
    let store = Store::at(&dir).unwrap();
    assert_eq!(store.list().unwrap().len(), 1);
    assert!(!dir.join(".remove-example").exists());
    assert_eq!(fs::read(dir.join("other/install.json")).unwrap(), bytes);
}

#[test]
fn accepts_github_repository_only() {
    for input in ["alice/tool", "https://github.com/alice/tool/", "github.com/alice/tool.git"] {
        assert_eq!(repository(input), Ok("alice/tool"));
    }
    for input in ["", "a/..", "https://example.com/a/b", "https://github.com/a/b/tree/main", "a/b?x", "a/b#ref"] {
        assert!(repository(input).is_err());
    }
}
