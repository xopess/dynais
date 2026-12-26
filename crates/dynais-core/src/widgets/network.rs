use super::*;
use base64::{engine::general_purpose::STANDARD, Engine};
use std::{
    io,
    net::{SocketAddr, ToSocketAddrs},
    sync::{
        atomic::{AtomicUsize, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

// The OS resolver may outlive its caller. Only four unresolved lookups can
// exist, including abandoned ones. DNS workers never receive a credential.
static LOOKUPS: AtomicUsize = AtomicUsize::new(0);
fn resolve(host: &str, active: &AtomicBool) -> io::Result<Vec<SocketAddr>> {
    let name = host.to_owned();
    lookup(active, Duration::from_secs(2), move || {
        name.to_socket_addrs().map(Iterator::collect)
    })
}
fn lookup(
    active: &AtomicBool,
    timeout: Duration,
    query: impl FnOnce() -> io::Result<Vec<SocketAddr>> + Send + 'static,
) -> io::Result<Vec<SocketAddr>> {
    if !active.load(Ordering::Acquire)
        || LOOKUPS
            .try_update(Ordering::AcqRel, Ordering::Acquire, |n| {
                (n < 4).then_some(n + 1)
            })
            .is_err()
    {
        return Err(io::ErrorKind::Interrupted.into());
    }
    let (tx, rx) = mpsc::sync_channel(1);
    if thread::Builder::new()
        .name("widget-dns".into())
        .spawn(move || {
            let answer = query().and_then(security::widget_addresses);
            LOOKUPS.fetch_sub(1, Ordering::Release);
            let _ = tx.send(answer);
        })
        .is_err()
    {
        LOOKUPS.fetch_sub(1, Ordering::Release);
        return Err(io::ErrorKind::WouldBlock.into());
    }
    let addresses = rx
        .recv_timeout(timeout)
        .map_err(|_| io::ErrorKind::TimedOut)??;
    if !active.load(Ordering::Acquire) {
        return Err(io::ErrorKind::Interrupted.into());
    }
    Ok(addresses)
}

struct TimedReader<R> {
    stream: R,
    deadline: Instant,
}
impl<R: io::Read> io::Read for TimedReader<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if Instant::now() >= self.deadline {
            return Err(io::ErrorKind::TimedOut.into());
        }
        let n = self.stream.read(buf)?;
        if Instant::now() >= self.deadline {
            return Err(io::ErrorKind::TimedOut.into());
        }
        Ok(n)
    }
}

#[cfg(test)]
fn body(response: Result<ureq::Response, ureq::Error>, limit: usize) -> Result<Vec<u8>, u32> {
    body_until(response, limit, Instant::now() + Duration::from_secs(8))
}

fn body_until(
    response: Result<ureq::Response, ureq::Error>,
    limit: usize,
    deadline: Instant,
) -> Result<Vec<u8>, u32> {
    let r = match response {
        Ok(r) if r.status() == 200 => r,
        Err(ureq::Error::Status(429 | 503, r)) => {
            return Err(r
                .header("Retry-After")
                .and_then(|s| s.parse::<u32>().ok())
                .unwrap_or(60)
                .clamp(30, 86400))
        }
        _ => return Err(0),
    };
    let names = r.headers_names();
    if names.len() > 96
        || names
            .iter()
            .map(|k| k.len() + r.header(k).map_or(0, str::len))
            .sum::<usize>()
            > 32768
        || r.all("Content-Length").len() > 1
        || r.header("Content-Length")
            .is_some_and(|s| s.parse::<usize>().map_or(true, |n| n > limit))
        || r.all("Content-Encoding")
            .iter()
            .any(|s| !s.eq_ignore_ascii_case("identity"))
    {
        return Err(0);
    }
    security::read_limited(
        TimedReader {
            stream: r.into_reader(),
            deadline,
        },
        limit,
    )
    .map_err(|_| 0)
}

pub(super) fn get(
    url: &Url,
    secret: Option<&str>,
    limit: usize,
    active: Arc<AtomicBool>,
) -> Result<Vec<u8>, u32> {
    let deadline = Instant::now() + Duration::from_secs(8);
    let cancel = active.clone();
    let agent = ureq::AgentBuilder::new()
        .try_proxy_from_env(false)
        .redirects(0)
        .resolver(move |addr: &str| resolve(addr, &cancel))
        .build();
    let mut request = agent
        .request_url("GET", url)
        .timeout(deadline.saturating_duration_since(Instant::now()))
        .set("User-Agent", concat!("DynaIS/", env!("CARGO_PKG_VERSION")))
        .set("Accept", "application/json")
        .set("Accept-Encoding", "identity");
    if let Some(token) = secret {
        request = request.set("Authorization", &format!("Bearer {token}"));
    }
    if !active.load(Ordering::Acquire) {
        return Err(0);
    }
    let bytes = body_until(request.call(), limit, deadline)?;
    if !active.load(Ordering::Acquire) || Instant::now() >= deadline {
        return Err(0);
    }
    Ok(bytes)
}

const SOURCE: &str = "Expected a normal widget.json at a pinned GitHub commit";
fn sha(v: &Value) -> Result<&str, &'static str> {
    v.as_str().filter(|s| is_sha(s)).ok_or(SOURCE)
}
fn root_blob(v: &Value, tree: &str) -> Result<String, &'static str> {
    if v["truncated"] != false || v["sha"] != tree {
        return Err(SOURCE);
    }
    let mut entries = v["tree"]
        .as_array()
        .ok_or(SOURCE)?
        .iter()
        .filter(|e| e["path"] == "widget.json");
    let entry = entries.next().ok_or(SOURCE)?;
    if entries.next().is_some()
        || entry["type"] != "blob"
        || entry["mode"] != "100644"
        || !entry["size"]
            .as_u64()
            .is_some_and(|n| n > 0 && n <= MANIFEST_LIMIT as u64)
    {
        return Err(SOURCE);
    }
    Ok(sha(&entry["sha"])?.to_owned())
}

pub(super) fn github(repo: &str, reference: &str) -> Result<(String, Vec<u8>), &'static str> {
    if !security::is_valid_repo_slug(repo) {
        return Err(SOURCE);
    }
    let get_json = |path: &str, limit| -> Result<Value, &'static str> {
        // The only unpinned request lists one commit on the default branch.
        // Everything after discovery uses the immutable Git object IDs.
        let url = if path == "latest" {
            let mut url = endpoint(&format!("https://api.github.com/repos/{repo}/commits"))?;
            url.set_query(Some("per_page=1"));
            url
        } else {
            endpoint(&format!("https://api.github.com/repos/{repo}/git/{path}"))?
        };
        let bytes = get(&url, None, limit, Arc::new(AtomicBool::new(true)))
            .map_err(|_| "GitHub request failed")?;
        serde_json::from_slice(&bytes).map_err(|_| SOURCE)
    };
    resolve_manifest(reference, get_json)
}
fn resolve_manifest(
    reference: &str,
    get_json: impl Fn(&str, usize) -> Result<Value, &'static str>,
) -> Result<(String, Vec<u8>), &'static str> {
    let commit = if reference.is_empty() {
        let latest = get_json("latest", 128 * 1024)?;
        sha(&latest[0]["sha"])?.to_owned()
    } else if is_sha(reference) {
        reference.to_owned()
    } else {
        if reference.len() > 64
            || semver::Version::parse(reference.strip_prefix('v').unwrap_or(reference)).is_err()
        {
            return Err("Use a full commit SHA or a semantic version tag");
        }
        let tag = get_json(&format!("ref/tags/{reference}"), 32768)?;
        if tag["ref"] != format!("refs/tags/{reference}") {
            return Err(SOURCE);
        }
        let mut obj = tag["object"].clone();
        if obj["type"] == "tag" {
            let tag_sha = sha(&obj["sha"])?;
            let annotated = get_json(&format!("tags/{tag_sha}"), 65536)?;
            if annotated["sha"] != tag_sha {
                return Err(SOURCE);
            }
            obj = annotated["object"].clone();
        }
        if obj["type"] != "commit" {
            return Err(SOURCE);
        }
        sha(&obj["sha"])?.to_owned()
    };
    let info = get_json(&format!("commits/{commit}"), 128 * 1024)?;
    if info["sha"] != commit {
        return Err(SOURCE);
    }
    let tree = sha(&info["tree"]["sha"])?;
    let blob = root_blob(&get_json(&format!("trees/{tree}"), 512 * 1024)?, tree)?;
    let file = get_json(&format!("blobs/{blob}"), 65536)?;
    if file["sha"] != blob || file["encoding"] != "base64" {
        return Err(SOURCE);
    }
    let contents = file["content"].as_str().ok_or(SOURCE)?.replace('\n', "");
    let bytes = STANDARD.decode(contents).map_err(|_| SOURCE)?;
    if bytes.len() > MANIFEST_LIMIT || file["size"] != bytes.len() {
        return Err(SOURCE);
    }
    Ok((commit, bytes))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn annotated_tag_reads_only_the_pinned_tree_and_blob() {
        let tree = "a".repeat(40);
        let blob = "b".repeat(40);
        let commit = "c".repeat(40);
        let tag = "d".repeat(40);
        let raw = include_bytes!("../../../../examples/widget.json");
        let api = |path: &str, _limit| {
            Ok(if path == "latest" {
                json!([{"sha":commit}])
            } else if path == "ref/tags/v1.0.0" {
                json!({"ref":"refs/tags/v1.0.0","object":{"type":"tag","sha":tag}})
            } else if path == format!("tags/{tag}") {
                json!({"sha":tag,"object":{"type":"commit","sha":commit}})
            } else if path == format!("commits/{commit}") {
                json!({"sha":commit,"tree":{"sha":tree}})
            } else if path == format!("trees/{tree}") {
                json!({"sha":tree,"truncated":false,"tree":[{"type":"blob","mode":"100644","size":raw.len(),"path":"widget.json","sha":blob}]})
            } else if path == format!("blobs/{blob}") {
                json!({"sha":blob,"encoding":"base64","size":raw.len(),"content":STANDARD.encode(raw)})
            } else {
                panic!("unexpected GitHub operation")
            })
        };
        let (resolved, data) = resolve_manifest("v1.0.0", api).unwrap();
        assert_eq!(resolved, commit);
        assert_eq!(data, raw);
        assert_eq!(Review::parse(&data).unwrap().interval(), 0);
        assert_eq!(resolve_manifest("", api).unwrap(), (commit, data));
        for invalid in [json!([]), json!([{"sha":"HEAD"}]), json!({"sha":"123"})] {
            assert!(resolve_manifest("", |_, _| Ok(invalid.clone())).is_err());
        }
    }
    #[test]
    fn pinned_regular_root_blob_only() {
        let tree = "a".repeat(40);
        let blob = "b".repeat(40);
        let mut v = json!({"truncated":false,"sha":tree,"tree":[{"type":"blob","mode":"100644","size":42,"path":"widget.json","sha":blob}]});
        assert_eq!(root_blob(&v, &tree).unwrap(), blob);
        for mode in ["120000", "160000", "100755"] {
            v["tree"][0]["mode"] = json!(mode);
            assert!(root_blob(&v, &tree).is_err());
        }
        for reference in ["latest", "main", "vfoo", "123abcd", "../tag"] {
            assert!(github("owner/repo", reference).is_err());
        }
    }
    #[test]
    fn expired_response_is_not_consumed() {
        let r = ureq::Response::new(200, "OK", "small");
        assert!(body_until(r, 32, Instant::now()).is_err());
    }
    #[test]
    fn http_limits_and_backoff() {
        let response = |s: &str| s.parse::<ureq::Response>().unwrap();
        assert!(body(
            Ok(response(
                "HTTP/1.1 302 Found\r\nLocation: https://example.org/\r\n\r\n"
            )),
            32
        )
        .is_err());
        assert!(body(
            Ok(response(
                "HTTP/1.1 200 OK\r\nContent-Encoding: gzip\r\n\r\n{}"
            )),
            32
        )
        .is_err());
        let r = response("HTTP/1.1 429 Too Many Requests\r\nRetry-After: 900\r\n\r\n");
        assert_eq!(body(Err(ureq::Error::Status(429, r)), 16), Err(900));
        assert!(body(
            Ok(response(
                "HTTP/1.1 200 OK\r\nContent-Length: 131073\r\n\r\n{}"
            )),
            RESPONSE_LIMIT
        )
        .is_err());
        for len in [RESPONSE_LIMIT, RESPONSE_LIMIT + 1] {
            assert_eq!(
                body(
                    ureq::Response::new(200, "OK", &"a".repeat(len)),
                    RESPONSE_LIMIT
                )
                .is_ok(),
                len == RESPONSE_LIMIT
            );
        }
    }
    #[test]
    fn every_lookup_checks_the_current_result_and_obeys_cancellation() {
        let active = Arc::new(AtomicBool::new(true));
        let good = "8.8.8.8:443".parse().unwrap();
        let bad = "192.168.1.1:443".parse().unwrap();
        let wait = Duration::from_secs(2);
        assert_eq!(
            lookup(&active, wait, move || Ok(vec![good])).unwrap(),
            [good]
        );
        assert!(lookup(&active, wait, move || Ok(vec![good, bad])).is_err());
        let (release, blocked) = mpsc::channel::<()>();
        assert_eq!(
            lookup(&active, Duration::from_millis(30), move || {
                let _ = blocked.recv_timeout(wait);
                Ok(vec![good])
            })
            .unwrap_err()
            .kind(),
            io::ErrorKind::TimedOut
        );
        drop(release);
        let cancel = active.clone();
        assert_eq!(
            lookup(&active, wait, move || {
                cancel.store(false, Ordering::Release);
                Ok(vec![good])
            })
            .unwrap_err()
            .kind(),
            io::ErrorKind::Interrupted
        );
    }

    #[test]
    fn invalid_tls_peer_is_never_read_as_widget_data() {
        use std::io::Write;
        let tcp = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = tcp.local_addr().unwrap();
        // Pin only this test client to a local fake peer. Production never
        // permits a loopback address or a configurable transport.
        let client = ureq::AgentBuilder::new()
            .try_proxy_from_env(false)
            .resolver(move |_: &str| Ok(vec![addr]))
            .redirects(0)
            .build();
        let request = thread::spawn(move || {
            client
                .get("https://invalid.example.org/data")
                .timeout(Duration::from_secs(2))
                .call()
                .is_err()
        });
        tcp.set_nonblocking(true).unwrap();
        let start = Instant::now();
        loop {
            if let Ok((mut conn, _)) = tcp.accept() {
                let _ = conn.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\n{}");
                break;
            }
            assert!(start.elapsed() < Duration::from_secs(2));
            thread::sleep(Duration::from_millis(5));
        }
        assert!(request.join().unwrap());
    }

    #[test]
    fn all_addresses_must_be_global() {
        let good = "8.8.8.8:443".parse().unwrap();
        assert!(security::widget_addresses(vec![good]).is_ok());
        for bad in [
            "[::ffff:8.8.8.8]:443",
            "[::1]:443",
            "[fc00::1]:443",
            "[ff02::1]:443",
            "169.254.169.254:443",
            "100.64.0.1:443",
            "127.0.0.1:443",
            "0.0.0.0:443",
            "10.0.0.1:443",
            "8.8.8.8:80",
        ] {
            assert!(security::widget_addresses(vec![good, bad.parse().unwrap()]).is_err());
        }
        assert!(resolve("unused.invalid:443", &AtomicBool::new(false)).is_err());
    }
}
