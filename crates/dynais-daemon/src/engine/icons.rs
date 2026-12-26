use super::*;

type IconKey = (String, String, String);
type Colors = (String, String);
static ICON_CACHE_MAP: OnceLock<Mutex<HashMap<IconKey, String>>> = OnceLock::new();
static COLOR_CACHE_MAP: OnceLock<Mutex<HashMap<Colors, Colors>>> = OnceLock::new();

fn icon_cache_dir() -> PathBuf {
    cache_dir().join("icons")
}

pub(super) fn art_cache_dir() -> PathBuf {
    cache_dir().join("art")
}

pub(super) fn short_hash(s: &str) -> String {
    let mut h = Sha256::new();
    h.update(s.as_bytes());
    let d = h.finalize();
    let mut out = String::with_capacity(12);
    for b in &d[..6] {
        out.push_str(&format!("{:02x}", b));
    }
    out
}

pub fn resolve_icon_to_url(icon_name: &str, cmd: &str, name: &str) -> String {
    let map_mtx = ICON_CACHE_MAP.get_or_init(|| Mutex::new(HashMap::new()));
    let key = (icon_name.to_string(), cmd.to_string(), name.to_string());
    if let Ok(guard) = map_mtx.lock() {
        if let Some(cached) = guard.get(&key) {
            return cached.clone();
        }
    }

    let ic_dir = icon_cache_dir();
    let _ = fs::create_dir_all(&ic_dir);

    let mut candidates: Vec<String> = Vec::new();
    if !icon_name.is_empty() && icon_name.is_ascii() {
        candidates.push(icon_name.to_string());
    }
    let low_all = format!("{} {}", cmd, name).to_lowercase();
    for &(k, v) in CMD_ICON_FALLBACKS {
        if low_all.contains(k) && !candidates.iter().any(|x| x == v) {
            candidates.push(v.to_string());
        }
    }
    if let Some(first_tok) = cmd.split_whitespace().next() {
        if let Some(base) = Path::new(first_tok).file_name().and_then(|s| s.to_str()) {
            if !base.is_empty() && !candidates.iter().any(|x| x == base) {
                candidates.push(base.to_string());
            }
        }
    }
    candidates.push("application-x-executable".to_string());

    let mut resolved = String::new();
    for cand in &candidates {
        let p = Path::new(cand);
        if p.is_file() {
            resolved = format!("file://{}", p.display());
            break;
        }
        let hash = short_hash(cand);
        let safe_name = sanitize_cache_filename(cand, 40);
        let out_png = ic_dir.join(format!("{}_{}.png", safe_name, hash));
        if out_png.is_file() {
            resolved = format!("file://{}", out_png.display());
            break;
        }
        if let (Ok(c_cand), Ok(c_out)) = (
            CString::new(cand.as_str()),
            CString::new(out_png.to_string_lossy().as_bytes()),
        ) {
            let path = unsafe { qt_resolve_theme_icon(c_cand.as_ptr(), c_out.as_ptr()) };
            if !path.is_null() {
                // The native thread-local result is valid until this thread's next lookup.
                let path = unsafe { std::ffi::CStr::from_ptr(path) }.to_string_lossy();
                resolved = format!("file://{path}");
                break;
            }
        }
    }

    if let Ok(mut guard) = map_mtx.lock() {
        if guard.len() > 2048 {
            guard.clear();
        }
        guard.insert(key, resolved.clone());
    }
    resolved
}

pub fn extract_colors_cached(img_url: &str, fallback_hex: &str) -> (String, String) {
    let map_mtx = COLOR_CACHE_MAP.get_or_init(|| Mutex::new(HashMap::new()));
    let key = (img_url.to_string(), fallback_hex.to_string());
    if let Ok(guard) = map_mtx.lock() {
        if let Some(res) = guard.get(&key) {
            return res.clone();
        }
    }
    let decoded = img_url.strip_prefix("file://").and_then(|s|
        percent_encoding::percent_decode_str(s).decode_utf8().ok());
    let local_path = decoded.as_deref().unwrap_or(img_url);
    if local_path.is_empty() || !Path::new(local_path).is_file() {
        return (fallback_hex.to_string(), "#cba6f7".to_string());
    }
    let (Ok(c_path), Ok(c_fb)) = (CString::new(local_path), CString::new(fallback_hex)) else {
        return (fallback_hex.to_string(), "#cba6f7".to_string());
    };
    let mut b1 = [0 as c_char; 16];
    let mut b2 = [0 as c_char; 16];
    unsafe {
        qt_extract_colors_from_image(
            c_path.as_ptr(),
            c_fb.as_ptr(),
            b1.as_mut_ptr(),
            b1.len(),
            b2.as_mut_ptr(),
            b2.len(),
        );
    }
    let c1 = unsafe { std::ffi::CStr::from_ptr(b1.as_ptr()) }
        .to_string_lossy()
        .into_owned();
    let c2 = unsafe { std::ffi::CStr::from_ptr(b2.as_ptr()) }
        .to_string_lossy()
        .into_owned();
    let res = (
        if c1.is_empty() {
            fallback_hex.to_string()
        } else {
            c1
        },
        if c2.is_empty() {
            "#cba6f7".to_string()
        } else {
            c2
        },
    );
    if let Ok(mut guard) = map_mtx.lock() {
        if guard.len() > 128 {
            guard.clear();
        }
        guard.insert(key, res.clone());
    }
    res
}

pub(super) fn decode_inline_art(data: &[u8]) -> Option<Vec<u8>> {
    use base64::{engine::general_purpose::STANDARD, Engine as _};
    let (prefix, body) = std::str::from_utf8(data).ok()?.split_once(',')?;
    if !prefix.starts_with("data:image/") || data.len() > 5_592_500 {
        return None;
    }
    let bytes = if prefix.ends_with(";base64") {
        STANDARD.decode(body).ok()?
    } else {
        percent_encoding::percent_decode_str(body).collect()
    };
    (!bytes.is_empty() && bytes.len() <= 4 * 1024 * 1024).then_some(bytes)
}

pub(super) fn inline_art(key: &str) -> Option<Vec<u8>> {
    if key.len() != 64 || !key.bytes().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let ptr = key.as_ptr().cast();
    let n = unsafe { qt_mpris_cover(ptr, key.len(), std::ptr::null_mut(), 0) };
    if !(1..=5_592_500).contains(&n) {
        return None;
    }
    let mut data = vec![0u8; n];
    if unsafe { qt_mpris_cover(ptr, key.len(), data.as_mut_ptr().cast(), n) } != n {
        return None;
    }
    decode_inline_art(&data)
}

pub(super) fn trim_process_heap() {
    unsafe {
        qt_trim_qml_gc();
    }
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    unsafe {
        libc::malloc_trim(0);
    }
}
