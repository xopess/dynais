use super::*;
use std::{
    fs::{self, File, OpenOptions},
    io,
    os::{
        fd::AsRawFd,
        unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt},
    },
    path::{Path as FsPath, PathBuf},
};
const PRIVATE: &str = "Unsafe widget file or directory permissions";
const MISSING: &str = "Invalid or missing widget";
const BUSY: &str = "Cannot update widget storage";

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Record {
    repo: String,
    commit: String,
    raw: String,
    approval: Approval,
    enabled: bool,
    generation: String,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Secret {
    generation: String,
    token: String,
}
fn token_ok(token: &str) -> bool {
    (8..=1024).contains(&token.len())
        && token
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"-._~+/=".contains(&c))
}
fn directory(p: &FsPath) -> Result<File, &'static str> {
    let f = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW)
        .open(p)
        .map_err(|_| PRIVATE)?;
    let m = f.metadata().map_err(|_| PRIVATE)?;
    if m.uid() != unsafe { libc::geteuid() } || m.mode() & 0o7777 != 0o700 {
        return Err(PRIVATE);
    }
    Ok(f)
}
// Anchor lookups to the directory descriptor, including rename and fsync.
fn root(f: &File) -> PathBuf {
    PathBuf::from(format!("/proc/self/fd/{}", f.as_raw_fd()))
}
fn read<T: serde::de::DeserializeOwned>(dir: &File, name: &str) -> Result<T, &'static str> {
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(root(dir).join(name))
        .map_err(|_| MISSING)?;
    let m = file.metadata().map_err(|_| PRIVATE)?;
    if !m.is_file()
        || m.uid() != unsafe { libc::geteuid() }
        || m.nlink() != 1
        || m.mode() & 0o7777 != 0o600
    {
        return Err(PRIVATE);
    }
    let bytes = security::read_limited(file, 80 * 1024).map_err(|_| MISSING)?;
    serde_json::from_slice(&bytes).map_err(|_| MISSING)
}
fn save(dir: &File, name: &str, value: &impl Serialize) -> Result<(), &'static str> {
    let mut temp = tempfile::NamedTempFile::new_in(root(dir)).map_err(|_| BUSY)?;
    temp.as_file()
        .set_permissions(fs::Permissions::from_mode(0o600))
        .map_err(|_| BUSY)?;
    serde_json::to_writer(&mut temp, value).map_err(|_| BUSY)?;
    temp.as_file().sync_all().map_err(|_| BUSY)?;
    temp.persist(root(dir).join(name)).map_err(|_| BUSY)?;
    dir.sync_all().map_err(|_| BUSY)
}
fn unlink_secret(dir: &File) -> Result<(), &'static str> {
    match fs::remove_file(root(dir).join("secret.json")) {
        Ok(()) => dir.sync_all().map_err(|_| BUSY),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        _ => Err(BUSY),
    }
}

pub struct Installed {
    pub review: Review,
    pub repo: String,
    pub commit: String,
    pub needs_secret: bool,
    pub enabled: bool,
    pub(super) secret: Option<String>,
    revision: [u8; 32],
}
impl Installed {
    pub fn revision(&self) -> [u8; 32] {
        self.revision
    }
}

pub struct Store(File);
impl Store {
    pub fn open() -> Result<Self, &'static str> {
        Self::at(&crate::config::share_dir().join("widgets"))
    }
    pub(super) fn at(path: &FsPath) -> Result<Self, &'static str> {
        if !path.is_absolute() {
            return Err(PRIVATE);
        }
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(path)
            .map_err(|_| BUSY)?;
        let store = Self(directory(path)?);
        if let Ok(_lock) = store.lock() {
            for e in fs::read_dir(root(&store.0)).map_err(|_| BUSY)?.flatten() {
                if e.file_name()
                    .to_str()
                    .and_then(|s| s.strip_prefix(".remove-"))
                    .is_some_and(widget_id)
                {
                    fs::remove_dir_all(e.path()).map_err(|_| BUSY)?;
                }
            }
        }
        Ok(store)
    }
    fn lock(&self) -> Result<File, &'static str> {
        let f = File::open(root(&self.0)).map_err(|_| BUSY)?;
        if unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
            return Err(BUSY);
        }
        Ok(f)
    }
    fn path(&self, id: &str) -> Result<PathBuf, &'static str> {
        if !widget_id(id) {
            return Err(MISSING);
        }
        Ok(root(&self.0).join(id))
    }
    fn record(&self, id: &str) -> Result<(File, Record, Review), &'static str> {
        let dir = directory(&self.path(id)?)?;
        let record: Record = read(&dir, "install.json")?;
        let review = Review::parse(record.raw.as_bytes())?;
        if !security::is_valid_repo_slug(&record.repo)
            || !is_sha(&record.commit)
            || !crate::activity::valid_id(&record.generation)
            || review.manifest.id != id
            || review.grant() != record.approval
        {
            return Err(MISSING);
        }
        Ok((dir, record, review))
    }
    pub fn load(&self, id: &str) -> Result<Installed, &'static str> {
        let (dir, record, review) = self.record(id)?;
        let secret = if review.bearer() && root(&dir).join("secret.json").symlink_metadata().is_ok()
        {
            read::<Secret>(&dir, "secret.json").ok()
                .filter(|s| s.generation == record.generation && token_ok(&s.token))
                .map(|s| s.token)
        } else {
            None
        };
        let mut h = Sha256::new();
        h.update(serde_json::to_vec(&record).map_err(|_| MISSING)?);
        if let Some(s) = &secret {
            h.update(s);
        }
        Ok(Installed {
            repo: record.repo,
            commit: record.commit,
            enabled: record.enabled,
            needs_secret: review.bearer() && secret.is_none(),
            review,
            secret,
            revision: h.finalize().into(),
        })
    }
    pub fn list(&self) -> Result<Vec<Installed>, &'static str> {
        let mut items = Vec::new();
        for entry in fs::read_dir(root(&self.0)).map_err(|_| MISSING)?.flatten() {
            if let Some(widget) = entry.file_name().to_str().and_then(|id| self.load(id).ok()) {
                items.push(widget);
                if items.len() == MAX_WIDGETS {
                    break;
                }
            }
        }
        items.sort_by(|a, b| a.review.manifest.id.cmp(&b.review.manifest.id));
        Ok(items)
    }
    pub fn install(
        &self,
        repo: &str,
        commit: &str,
        review: Review,
        approval: Approval,
        update: bool,
    ) -> Result<(), &'static str> {
        let _lock = self.lock()?;
        let review = Review::parse(review.raw.as_bytes())?;
        if review.grant() != approval || !security::is_valid_repo_slug(repo) || !is_sha(commit) {
            return Err("Source, version, digest, domain, paths or authentication not approved");
        }
        let id = &review.manifest.id;
        let path = self.path(id)?;
        let enabled = if update {
            let (_, current, old) = self.record(id)?;
            let version = |s: &str| semver::Version::parse(s).map_err(|_| INVALID);
            if current.repo != repo
                || !version(&review.manifest.version)?
                    .cmp_precedence(&version(&old.manifest.version)?)
                    .is_gt()
            {
                return Err("Update requires the same repository and a newer version");
            }
            current.enabled
        } else {
            if self.list()?.len() >= MAX_WIDGETS || path.symlink_metadata().is_ok() {
                return Err("Duplicate widget or limit reached");
            }
            true
        };
        let record = Record {
            repo: repo.into(),
            commit: commit.into(),
            raw: review.raw,
            approval,
            enabled,
            generation: crate::activity::token().ok_or(BUSY)?,
        };
        if update {
            let dir = directory(&path)?;
            save(&dir, "install.json", &record)?;
            // No prior credential can match a new generation, even after a crash.
            unlink_secret(&dir)?;
        } else {
            let staged = tempfile::Builder::new()
                .prefix(".install-")
                .permissions(fs::Permissions::from_mode(0o700))
                .tempdir_in(root(&self.0))
                .map_err(|_| BUSY)?;
            let dir = directory(staged.path())?;
            save(&dir, "install.json", &record)?;
            fs::rename(staged.path(), path).map_err(|_| BUSY)?;
        }
        self.0.sync_all().map_err(|_| BUSY)
    }
    pub fn enable(&self, id: &str, on: bool) -> Result<(), &'static str> {
        let _lock = self.lock()?;
        let (dir, mut record, _) = self.record(id)?;
        record.enabled = on;
        save(&dir, "install.json", &record)
    }
    pub fn secret(&self, id: &str, token: Option<String>) -> Result<(), &'static str> {
        let _lock = self.lock()?;
        let (dir, r, _) = self.record(id)?;
        if !r.approval.bearer {
            return Err("Bearer permission required");
        }
        let Some(token) = token else {
            return unlink_secret(&dir);
        };
        if !token_ok(&token) {
            return Err("Invalid bearer token");
        }
        save(
            &dir,
            "secret.json",
            &Secret {
                generation: r.generation,
                token,
            },
        )
    }
    pub fn remove(&self, id: &str) -> Result<(), &'static str> {
        let _lock = self.lock()?;
        let path = self.path(id)?;
        let removed = root(&self.0).join(format!(".remove-{id}"));
        // The rename revokes access atomically. A crash leaves only an
        // ineligible tombstone which is collected before the next load.
        fs::rename(path, &removed).map_err(|_| MISSING)?;
        self.0.sync_all().map_err(|_| BUSY)?;
        fs::remove_dir_all(removed).map_err(|_| BUSY)?;
        self.0.sync_all().map_err(|_| BUSY)
    }
}
