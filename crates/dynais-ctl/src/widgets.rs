use dynais_core::widgets::{repository, Approval, Review, Store, MANIFEST_LIMIT};
use std::io::IsTerminal;

pub const HELP: &str = "dynais-ctl widget inspect OWNER/REPO [COMMIT_OR_TAG] | check FILE
dynais-ctl widget install|update OWNER/REPO_OR_GITHUB_URL  (interactive)
dynais-ctl widget install|update OWNER/REPO_OR_GITHUB_URL COMMIT --version VERSION --sha256 DIGEST --allow-domain HOST --allow-fields '$.a,$.b' [--allow-bearer]
dynais-ctl widget feed ID FEED < data.json\ndynais-ctl widget list | enable ID | disable ID | remove ID | secret ID < token-file | clear-secret ID";

fn preview(review: &Review) {
    let m = &review.manifest;
    println!(
        "{}  {}  {}\n{}  {}  ({}s)\nAuth  {}",
        m.id,
        m.version,
        m.name,
        if review.interval() == 0 { "IPC" } else { "GET" },
        review.target(),
        review.interval(),
        if review.bearer() { "bearer" } else { "none" }
    );
    if review.bearer() {
        println!("The bearer token is sent to {}", review.domain);
    }
    println!("Fields  {}", review.paths());
    println!("SHA-256  {}", review.sha256);
}

fn approval(options: &[&str]) -> Result<Approval, &'static str> {
    let mut flags = std::collections::HashMap::new();
    let mut bearer = false;
    let mut iter = options.iter().copied();
    while let Some(flag) = iter.next() {
        match flag {
            "--allow-bearer" if !bearer => bearer = true,
            "--version" | "--sha256" | "--allow-domain" | "--allow-fields" => {
                let value = iter.next().filter(|v| !v.starts_with("--")).ok_or(HELP)?;
                if flags.insert(flag, value).is_some() {
                    return Err(HELP);
                }
            }
            _ => return Err(HELP),
        }
    }
    let version = flags.get("--version").ok_or(HELP)?;
    let sha256 = flags.get("--sha256").ok_or(HELP)?;
    let domain = flags.get("--allow-domain").ok_or(HELP)?;
    let fields = flags.get("--allow-fields").ok_or(HELP)?;
    Ok(Approval {
        version: version.to_string(),
        sha256: sha256.to_string(),
        domain: domain.to_string(),
        fields: fields.to_string(),
        bearer,
    })
}

pub fn run(args: &[&str]) -> Result<(), &'static str> {
    match args {
        ["help" | "-h" | "--help"] => {
            println!("{HELP}");
            return Ok(());
        }
        ["check", path] => {
            let file = std::fs::File::open(path).map_err(|_| "Cannot open manifest")?;
            let data = dynais_core::security::read_limited(file, MANIFEST_LIMIT)
                .map_err(|_| "Cannot read manifest")?;
            preview(&Review::parse(&data)?);
            return Ok(());
        }
        ["inspect", input] | ["inspect", input, _] => {
            let repo = repository(input)?;
            let (resolved, review) = Review::download(repo, args.get(2).copied().unwrap_or(""))?;
            println!("{repo}@{resolved}");
            preview(&review);
            println!(
                "\n--version {} --sha256 {} --allow-domain {} --allow-fields '{}'{}",
                review.manifest.version,
                review.sha256,
                review.domain,
                review.paths(),
                if review.bearer() {
                    " --allow-bearer"
                } else {
                    ""
                }
            );
            return Ok(());
        }
        ["list"] => {
            for item in Store::open()?.list()? {
                println!("{}@{}", item.repo, item.commit);
                preview(&item.review);
                if !item.enabled {
                    println!("Disabled");
                }
                if item.needs_secret {
                    println!("Bearer token required");
                }
            }
            return Ok(());
        }
        [op @ ("install" | "update"), input] => {
            let repo = repository(input)?;
            let stdin = std::io::stdin();
            if !stdin.is_terminal() || !std::io::stdout().is_terminal() {
                return Err("Interactive approval requires a terminal. For scripts use a pinned commit and explicit grants.");
            }
            let (resolved, review) = Review::download(repo, "")?;
            println!("{repo}@{resolved}");
            preview(&review);
            println!("Approve this {op} and the access shown above? [y/N]");
            let mut answer = String::new();
            stdin.read_line(&mut answer).map_err(|_| "No approval")?;
            if !matches!(answer.trim(), "y" | "Y" | "yes" | "YES") {
                return Err("Cancelled");
            }
            let grant = review.grant();
            Store::open()?.install(repo, &resolved, review, grant, *op == "update")?;
        }
        [op @ ("install" | "update"), repo, commit, options @ ..] => {
            // A tag is convenient for discovery, but can move after inspection.
            if commit.len() != 40 || !commit.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err("Use the full commit SHA returned by widget inspect");
            }
            let repo = repository(repo)?;
            let grant = approval(options)?;
            let (resolved, review) = Review::download(repo, commit)?;
            Store::open()?.install(repo, &resolved, review, grant, *op == "update")?;
        }
        ["enable" | "disable", id] => Store::open()?.enable(id, args[0] == "enable")?,
        ["feed", id, name] => {
            let data = dynais_core::security::read_limited(std::io::stdin().lock(), 3500)
                .map_err(|_| "Invalid feed")?;
            let text = std::str::from_utf8(&data)
                .map_err(|_| "Invalid feed")?
                .trim();
            if !dynais_core::ipc::field_ok(text)
                || super::send_cmd(&format!("WIDGET_FEED\t1\t{id}\t{name}\t{text}")).as_deref()
                    != Ok("OK")
            {
                return Err("Widget feed rejected");
            }
            return Ok(());
        }
        ["secret", id] => {
            let stdin = std::io::stdin();
            if stdin.is_terminal() {
                return Err("Read a bearer token from a private file or pipe on stdin");
            }
            let data = dynais_core::security::read_limited(stdin.lock(), 1026)
                .map_err(|_| "Cannot read bearer token")?;
            let token = std::str::from_utf8(&data)
                .map_err(|_| "Invalid bearer token")?
                .trim_end_matches(['\n', '\r']);
            Store::open()?.secret(id, Some(token.to_owned()))?;
        }
        ["clear-secret", id] => Store::open()?.secret(id, None)?,
        ["remove", id] => Store::open()?.remove(id)?,
        _ => return Err(HELP),
    }
    // The store is authoritative when the daemon is offline.
    if dynais_core::config::socket_path().exists()
        && super::send_cmd("WIDGETS_RELOAD").as_deref() != Ok("OK")
    {
        return Err("Saved locally. Could not notify the running daemon");
    }
    Ok(())
}

#[test]
fn grants_are_explicit() {
    assert_eq!(
        run(&["install", "owner/repo", "v1.0.0"]),
        Err("Use the full commit SHA returned by widget inspect")
    );
    assert!(run(&["install", "https://example.org/user/repo"]).is_err());
    assert!(approval(&[]).is_err());
    assert!(approval(&["--allow-bearer"]).is_err());
    let mut args = vec![
        "--version",
        "1.0.0",
        "--sha256",
        "digest",
        "--allow-domain",
        "example.org",
        "--allow-fields",
        "/a",
    ];
    assert!(!approval(&args).unwrap().bearer);
    args.push("--allow-bearer");
    assert!(approval(&args).unwrap().bearer);
    assert!(
        approval(&[
            "--allow-fields",
            "/a",
            "--allow-bearer",
            "--allow-domain",
            "example.org",
            "--sha256",
            "digest",
            "--version",
            "1.0.0",
        ])
        .unwrap()
        .bearer
    );
    assert!(approval(&[&args[..], &["--version", "2"]].concat()).is_err());
    assert!(approval(&[&args[..], &["--allow-bearer"]].concat()).is_err());
    args.push("--exec");
    assert!(approval(&args).is_err());
}
