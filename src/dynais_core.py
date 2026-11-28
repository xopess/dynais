#!/usr/bin/env python3
"""
DynaIS Shared Core Module (v2.1.0)
- 40 SIL Open Font License (OFL) clock fonts + Original default font
- Settings & Shortcuts Backup / Restore engine with strict schema validation
- GitHub Releases Update Checker & Atomic Installer (preserving user settings)
- Security helpers: AST math evaluator (no eval()), SSRF guard, path-traversal sanitizer
"""

import ast
import datetime
import hashlib
import ipaddress
import json
import operator
import os
import re
import shutil
import socket
import subprocess
import tarfile
import tempfile
import urllib.parse
import urllib.request
from pathlib import Path

APP_VERSION = "2.1.0"
DEFAULT_GITHUB_REPO = "xopess/dynais"

SHARE_DIR = Path.home() / ".local" / "share" / "dynais"
FONTS_DIR = SHARE_DIR / "fonts"
BACKUPS_DIR = SHARE_DIR / "backups"
BIN_DIR = Path.home() / ".local" / "bin"
CONFIG_DIR = Path.home() / ".config" / "dynais"
CONFIG_TOML = CONFIG_DIR / "config.toml"
SHORTCUTS_JSON = CONFIG_DIR / "shortcuts.json"

# 40 verified license-free (SIL Open Font License 1.1) Google Fonts + "original" default
CLOCK_FONTS: list[tuple[str, str, str]] = [
    ("original", "", ""),
    ("inter", "Inter", "ofl/inter/Inter%5Bopsz%2Cwght%5D.ttf"),
    ("roboto", "Roboto", "ofl/roboto/Roboto%5Bwdth%2Cwght%5D.ttf"),
    ("poppins", "Poppins", "ofl/poppins/Poppins-SemiBold.ttf"),
    ("montserrat", "Montserrat", "ofl/montserrat/Montserrat%5Bwght%5D.ttf"),
    ("outfit", "Outfit", "ofl/outfit/Outfit%5Bwght%5D.ttf"),
    ("space_grotesk", "Space Grotesk", "ofl/spacegrotesk/SpaceGrotesk%5Bwght%5D.ttf"),
    ("plus_jakarta", "Plus Jakarta Sans", "ofl/plusjakartasans/PlusJakartaSans%5Bwght%5D.ttf"),
    ("sora", "Sora", "ofl/sora/Sora%5Bwght%5D.ttf"),
    ("urbanist", "Urbanist", "ofl/urbanist/Urbanist%5Bwght%5D.ttf"),
    ("manrope", "Manrope", "ofl/manrope/Manrope%5Bwght%5D.ttf"),
    ("dm_sans", "DM Sans", "ofl/dmsans/DMSans%5Bopsz%2Cwght%5D.ttf"),
    ("rubik", "Rubik", "ofl/rubik/Rubik%5Bwght%5D.ttf"),
    ("nunito", "Nunito", "ofl/nunito/Nunito%5Bwght%5D.ttf"),
    ("quicksand", "Quicksand", "ofl/quicksand/Quicksand%5Bwght%5D.ttf"),
    ("comfortaa", "Comfortaa", "ofl/comfortaa/Comfortaa%5Bwght%5D.ttf"),
    ("varela_round", "Varela Round", "ofl/varelaround/VarelaRound-Regular.ttf"),
    ("exo2", "Exo 2", "ofl/exo2/Exo2%5Bwght%5D.ttf"),
    ("orbitron", "Orbitron", "ofl/orbitron/Orbitron%5Bwght%5D.ttf"),
    ("oxanium", "Oxanium", "ofl/oxanium/Oxanium%5Bwght%5D.ttf"),
    ("chakra_petch", "Chakra Petch", "ofl/chakrapetch/ChakraPetch-SemiBold.ttf"),
    ("rajdhani", "Rajdhani", "ofl/rajdhani/Rajdhani-SemiBold.ttf"),
    ("teko", "Teko", "ofl/teko/Teko%5Bwght%5D.ttf"),
    ("audiowide", "Audiowide", "ofl/audiowide/Audiowide-Regular.ttf"),
    ("michroma", "Michroma", "ofl/michroma/Michroma-Regular.ttf"),
    ("syne", "Syne", "ofl/syne/Syne%5Bwght%5D.ttf"),
    ("righteous", "Righteous", "ofl/righteous/Righteous-Regular.ttf"),
    ("bebas_neue", "Bebas Neue", "ofl/bebasneue/BebasNeue-Regular.ttf"),
    ("anton", "Anton", "ofl/anton/Anton-Regular.ttf"),
    ("oswald", "Oswald", "ofl/oswald/Oswald%5Bwght%5D.ttf"),
    ("barlow", "Barlow", "ofl/barlow/Barlow-SemiBold.ttf"),
    ("kanit", "Kanit", "ofl/kanit/Kanit-SemiBold.ttf"),
    ("jetbrains_mono", "JetBrains Mono", "ofl/jetbrainsmono/JetBrainsMono%5Bwght%5D.ttf"),
    ("fira_code", "Fira Code", "ofl/firacode/FiraCode%5Bwght%5D.ttf"),
    ("space_mono", "Space Mono", "ofl/spacemono/SpaceMono-Bold.ttf"),
    ("ibm_plex_mono", "IBM Plex Mono", "ofl/ibmplexmono/IBMPlexMono-SemiBold.ttf"),
    ("share_tech_mono", "Share Tech Mono", "ofl/sharetechmono/ShareTechMono-Regular.ttf"),
    ("cinzel", "Cinzel", "ofl/cinzel/Cinzel%5Bwght%5D.ttf"),
    ("playfair", "Playfair Display", "ofl/playfairdisplay/PlayfairDisplay%5Bwght%5D.ttf"),
    ("lora", "Lora", "ofl/lora/Lora%5Bwght%5D.ttf"),
    ("zilla_slab", "Zilla Slab", "ofl/zillaslab/ZillaSlab-SemiBold.ttf"),
]

CLOCK_FONT_MAP: dict[str, tuple[str, str]] = {
    fid: (fam, rel_url) for fid, fam, rel_url in CLOCK_FONTS
}

REPO_SLUG_RE = re.compile(r"^[A-Za-z0-9_.-]{1,64}/[A-Za-z0-9_.-]{1,64}$")
HEX_COLOR_RE = re.compile(r"^#[0-9A-Fa-f]{6}$")
ALLOWED_GITHUB_HOSTS = {
    "api.github.com",
    "github.com",
    "objects.githubusercontent.com",
    "codeload.github.com",
    "raw.githubusercontent.com",
    "release-assets.githubusercontent.com",
}


# ---------------------------------------------------------------------------
# Security Helpers
# ---------------------------------------------------------------------------

def sanitize_cache_filename(raw: str, max_len: int = 40) -> str:
    """Sanitizes untrusted strings (e.g. MPRIS DesktopEntry / notification icon) for safe cache filenames."""
    base = Path(str(raw or "icon")).name
    clean = re.sub(r"[^A-Za-z0-9._-]", "_", base).strip("._")
    return (clean[:max_len] or "icon")


def safe_eval_math(expr: str) -> int | float | None:
    """Safely evaluates basic arithmetic expressions (+, -, *, /, %) via AST with zero eval() and DoS bounds."""
    if not expr or len(expr) > 80:
        return None
    if not re.match(r"^[0-9+\-*/().%\s]+$", expr) or "**" in expr or "//" in expr:
        return None
    if not any(op in expr for op in "+-*/%"):
        return None

    ops = {
        ast.Add: operator.add,
        ast.Sub: operator.sub,
        ast.Mult: operator.mul,
        ast.Div: operator.truediv,
        ast.Mod: operator.mod,
    }
    uops = {
        ast.UAdd: operator.pos,
        ast.USub: operator.neg,
    }

    def _eval_node(node, depth: int = 0):
        if depth > 24:
            raise ValueError("Expression too deep")
        if isinstance(node, ast.Expression):
            return _eval_node(node.body, depth + 1)
        if isinstance(node, ast.Constant) and isinstance(node.value, (int, float)) and not isinstance(node.value, bool):
            if abs(node.value) > 1e15:
                raise ValueError("Operand out of range")
            return node.value
        if isinstance(node, ast.UnaryOp) and type(node.op) in uops:
            return uops[type(node.op)](_eval_node(node.operand, depth + 1))
        if isinstance(node, ast.BinOp) and type(node.op) in ops:
            left = _eval_node(node.left, depth + 1)
            right = _eval_node(node.right, depth + 1)
            res = ops[type(node.op)](left, right)
            if abs(res) > 1e18:
                raise ValueError("Result out of range")
            return res
        raise ValueError("Unsupported syntax")

    try:
        tree = ast.parse(expr.strip(), mode="eval")
        val = _eval_node(tree)
        if isinstance(val, (int, float)) and not isinstance(val, bool):
            return val
    except Exception:
        return None
    return None


def is_safe_public_http_url(url: str) -> bool:
    """Blocks SSRF to loopback, private, link-local, or multicast addresses when fetching remote album art."""
    try:
        parsed = urllib.parse.urlparse(url)
        if parsed.scheme not in ("https", "http") or not parsed.hostname:
            return False
        host = parsed.hostname.strip().lower()
        if host in ("localhost", "localhost.localdomain") or host.endswith(".local"):
            return False
        infos = socket.getaddrinfo(host, None)
        if not infos:
            return False
        for info in infos:
            ip_str = info[4][0]
            ip_obj = ipaddress.ip_address(ip_str)
            if (
                ip_obj.is_private
                or ip_obj.is_loopback
                or ip_obj.is_link_local
                or ip_obj.is_multicast
                or ip_obj.is_reserved
                or ip_obj.is_unspecified
            ):
                return False
        return True
    except Exception:
        return False


def sanitize_toml_str(val: str, max_len: int = 128) -> str:
    """Prevents TOML newline/quote injection when writing string config fields."""
    clean = str(val or "").replace("\r", "").replace("\n", "").replace('"', "").replace("\\", "").strip()
    return clean[:max_len]


# ---------------------------------------------------------------------------
# Clock Font Resolver & Downloader (SIL Open Font License)
# ---------------------------------------------------------------------------

def get_clock_font_local_path(font_id: str) -> Path | None:
    fid = (font_id or "original").strip()
    if fid == "original" or fid not in CLOCK_FONT_MAP:
        return None
    return FONTS_DIR / f"{fid}.ttf"


def ensure_clock_font_cached(font_id: str, download_if_missing: bool = True) -> tuple[str, str]:
    """
    Returns (file_url_or_empty, family_name_or_empty) for the chosen clock font.
    Downloads the official OFL .ttf from github.com/google/fonts on demand if not cached yet.
    """
    fid = (font_id or "original").strip()
    if fid == "original" or fid not in CLOCK_FONT_MAP:
        return "", ""

    family, rel_path = CLOCK_FONT_MAP[fid]
    FONTS_DIR.mkdir(parents=True, exist_ok=True)
    ttf_path = FONTS_DIR / f"{fid}.ttf"

    if ttf_path.is_file() and ttf_path.stat().st_size > 1024:
        return f"file://{ttf_path}", family

    if not download_if_missing or not rel_path:
        return "", family

    url = f"https://raw.githubusercontent.com/google/fonts/main/{rel_path}"
    try:
        req = urllib.request.Request(url, headers={"User-Agent": f"DynaIS/{APP_VERSION}"})
        with urllib.request.urlopen(req, timeout=8.0) as resp:
            data = resp.read(5 * 1024 * 1024)  # Max 5 MB cap
        # Verify TrueType / OpenType magic header (\x00\x01\x00\x00 or OTTO)
        if len(data) > 1024 and data[:4] in (b"\x00\x01\x00\x00", b"OTTO", b"true"):
            fd, tmp_name = tempfile.mkstemp(prefix=f".{fid}_", suffix=".ttf", dir=str(FONTS_DIR))
            try:
                with os.fdopen(fd, "wb") as f:
                    f.write(data)
                os.chmod(tmp_name, 0o644)
                os.replace(tmp_name, ttf_path)
                return f"file://{ttf_path}", family
            except Exception:
                if os.path.exists(tmp_name):
                    os.unlink(tmp_name)
    except Exception:
        pass
    return "", family


# ---------------------------------------------------------------------------
# Settings & Shortcuts Backup / Restore System
# ---------------------------------------------------------------------------

INT_BOUNDS: dict[str, tuple[int, int]] = {
    "margin_top": (0, 100),
    "idle_width": (50, 300),
    "idle_height": (16, 64),
    "search_width": (120, 600),
    "scale_pct": (50, 200),
    "anim_duration_ms": (40, 1200),
    "media_collapse_ms": (500, 30000),
    "slider_timeout_ms": (400, 15000),
    "notification_timeout_ms": (500, 30000),
    "visualizer_bars": (4, 32),
    "font_size": (8, 24),
}

BOOL_KEYS = {
    "clock_24h",
    "show_shortcut_labels",
    "bt_hide_unnamed",
    "power_lock",
    "power_suspend",
    "power_logout",
    "power_reboot",
    "power_poweroff",
    "power_compact",
    "show_osd",
    "notif_click_activate",
    "hide_in_fullscreen",
    "show_cpu",
    "show_ram",
    "show_battery",
    "hover_expand",
    "reduce_motion",
}


def validate_and_sanitize_config(raw_cfg: dict, defaults: dict) -> dict:
    """Validates untrusted backup config dictionary against strict bounds & types."""
    clean = dict(defaults)
    if not isinstance(raw_cfg, dict):
        return clean

    for k, (lo, hi) in INT_BOUNDS.items():
        if k in raw_cfg:
            try:
                clean[k] = max(lo, min(hi, int(raw_cfg[k])))
            except (ValueError, TypeError):
                pass

    for k in BOOL_KEYS:
        if k in raw_cfg:
            clean[k] = bool(raw_cfg[k])

    if "bg_opacity" in raw_cfg:
        try:
            clean["bg_opacity"] = max(0.20, min(1.0, float(raw_cfg["bg_opacity"])))
        except (ValueError, TypeError):
            pass

    for ck in ("bg_color", "accent_color", "text_color"):
        val = str(raw_cfg.get(ck, "")).strip()
        if HEX_COLOR_RE.match(val):
            clean[ck] = val

    if raw_cfg.get("idle_mode") in ("pill", "hidden"):
        clean["idle_mode"] = raw_cfg["idle_mode"]

    if raw_cfg.get("media_effect") in ("prism", "ripple", "starfield", "pulse", "wave", "particles", "neon", "none"):
        clean["media_effect"] = raw_cfg["media_effect"]
    if raw_cfg.get("media_cc_click_mode") in ("double", "single"):
        clean["media_cc_click_mode"] = raw_cfg["media_cc_click_mode"]
    if raw_cfg.get("default_cc_tab") in ("controls", "calendar", "tasks", "apps", "notifications"):
        clean["default_cc_tab"] = raw_cfg["default_cc_tab"]

    if "clock_font" in raw_cfg and str(raw_cfg["clock_font"]) in CLOCK_FONT_MAP:
        clean["clock_font"] = str(raw_cfg["clock_font"])

    if "language" in raw_cfg:
        lang = sanitize_toml_str(str(raw_cfg["language"]), 12)
        if re.match(r"^[A-Za-z_]{2,8}$", lang):
            clean["language"] = lang

    if "github_repo" in raw_cfg:
        repo = sanitize_toml_str(str(raw_cfg["github_repo"]), 128)
        if repo == "" or REPO_SLUG_RE.match(repo):
            clean["github_repo"] = repo

    return clean


def validate_and_sanitize_shortcuts(raw_sc: list) -> list[dict]:
    if not isinstance(raw_sc, list):
        return []
    out = []
    for item in raw_sc[:24]:
        if not isinstance(item, dict):
            continue
        name = sanitize_toml_str(str(item.get("name", "Uygulama")), 40) or "Uygulama"
        icon = sanitize_toml_str(str(item.get("icon", "application-x-executable")), 80) or "application-x-executable"
        cmd = str(item.get("cmd", "")).replace("\r", "").replace("\n", "").strip()[:256]
        if cmd:
            out.append({"name": name, "icon": icon, "cmd": cmd})
    return out


def export_backup_to_file(dest_path: Path, cfg: dict, shortcuts: list[dict]) -> Path:
    dest_path = Path(dest_path)
    dest_path.parent.mkdir(parents=True, exist_ok=True)
    payload = {
        "app": "dynais",
        "format_version": 1,
        "app_version": APP_VERSION,
        "created_at": datetime.datetime.now(datetime.timezone.utc).isoformat(),
        "config": cfg,
        "shortcuts": shortcuts,
    }
    fd, tmp_name = tempfile.mkstemp(prefix=".dynais_bkp_", suffix=".json", dir=str(dest_path.parent))
    try:
        with os.fdopen(fd, "w", encoding="utf-8") as f:
            json.dump(payload, f, ensure_ascii=False, indent=2)
            f.write("\n")
        os.chmod(tmp_name, 0o600)
        os.replace(tmp_name, dest_path)
    except Exception:
        if os.path.exists(tmp_name):
            os.unlink(tmp_name)
        raise
    return dest_path


def import_backup_from_file(src_path: Path, default_cfg: dict) -> tuple[dict, list[dict]]:
    src_path = Path(src_path)
    if not src_path.is_file():
        raise FileNotFoundError(str(src_path))
    if src_path.stat().st_size > 1024 * 1024:
        raise ValueError("Backup file exceeds 1 MB limit")

    data = json.loads(src_path.read_text(encoding="utf-8"))
    if not isinstance(data, dict) or data.get("app") != "dynais":
        raise ValueError("Invalid DynaIS backup file format")

    clean_cfg = validate_and_sanitize_config(data.get("config", {}), default_cfg)
    clean_sc = validate_and_sanitize_shortcuts(data.get("shortcuts", []))
    return clean_cfg, clean_sc


def create_quick_backup(cfg: dict, shortcuts: list[dict], tag: str = "snapshot") -> Path:
    BACKUPS_DIR.mkdir(parents=True, exist_ok=True)
    os.chmod(BACKUPS_DIR, 0o700)
    safe_tag = re.sub(r"[^A-Za-z0-9_-]", "", tag)[:20] or "snapshot"
    ts = datetime.datetime.now().strftime("%Y%m%d_%H%M%S")
    dest = BACKUPS_DIR / f"dynais_{safe_tag}_{ts}.json"
    export_backup_to_file(dest, cfg, shortcuts)

    # Prune old automatic snapshots beyond 15 files
    all_bkps = sorted(BACKUPS_DIR.glob("dynais_*.json"), key=lambda p: p.stat().st_mtime, reverse=True)
    for old in all_bkps[15:]:
        try:
            old.unlink()
        except OSError:
            pass
    return dest


def get_latest_quick_backup_path() -> Path | None:
    if not BACKUPS_DIR.is_dir():
        return None
    all_bkps = sorted(BACKUPS_DIR.glob("dynais_*.json"), key=lambda p: p.stat().st_mtime, reverse=True)
    return all_bkps[0] if all_bkps else None


# ---------------------------------------------------------------------------
# GitHub Releases Update Checker & Atomic Installer
# ---------------------------------------------------------------------------

def parse_semver(ver_str: str) -> tuple[int, int, int]:
    clean = str(ver_str or "").strip().lstrip("vV")
    parts = re.findall(r"\d+", clean)
    nums = [int(x) for x in parts[:3]]
    while len(nums) < 3:
        nums.append(0)
    return (nums[0], nums[1], nums[2])


class _StrictGitHubRedirectHandler(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        parsed = urllib.parse.urlparse(newurl)
        host = (parsed.hostname or "").lower()
        if parsed.scheme != "https" or not (
            host in ALLOWED_GITHUB_HOSTS or host.endswith(".githubusercontent.com")
        ):
            raise urllib.error.URLError(f"Blocked redirect to untrusted host: {host}")
        return super().redirect_request(req, fp, code, msg, headers, newurl)


def _github_https_get(url: str, timeout: float = 10.0, max_bytes: int = 25 * 1024 * 1024) -> bytes:
    parsed = urllib.parse.urlparse(url)
    host = (parsed.hostname or "").lower()
    if parsed.scheme != "https" or not (
        host in ALLOWED_GITHUB_HOSTS or host.endswith(".githubusercontent.com")
    ):
        raise ValueError(f"Untrusted update URL host: {host}")

    opener = urllib.request.build_opener(_StrictGitHubRedirectHandler())
    req = urllib.request.Request(
        url,
        headers={
            "Accept": "application/vnd.github+json",
            "User-Agent": f"DynaIS-Updater/{APP_VERSION}",
        },
    )
    with opener.open(req, timeout=timeout) as resp:
        return resp.read(max_bytes)


def check_github_update(repo_slug: str, current_version: str = APP_VERSION) -> dict:
    """
    Queries https://api.github.com/repos/<owner>/<repo>/releases/latest.
    Returns dict: {
      "has_update": bool, "latest_version": str, "tag_name": str,
      "body": str, "assets": list[dict], "tarball_url": str
    }
    """
    slug = (repo_slug or DEFAULT_GITHUB_REPO).strip().strip("/")
    if slug.startswith("https://github.com/"):
        slug = slug[len("https://github.com/"):].strip("/")
    if slug.endswith(".git"):
        slug = slug[:-4]
    if not REPO_SLUG_RE.match(slug):
        raise ValueError("Invalid GitHub repository format (expected owner/repo)")

    api_url = f"https://api.github.com/repos/{slug}/releases/latest"
    raw = _github_https_get(api_url, timeout=8.0, max_bytes=2 * 1024 * 1024)
    rel = json.loads(raw.decode("utf-8"))

    tag_name = str(rel.get("tag_name", "")).strip()
    if not tag_name:
        raise ValueError("No release tag found on GitHub")

    has_upd = parse_semver(tag_name) > parse_semver(current_version)
    assets = []
    for a in rel.get("assets", []):
        if isinstance(a, dict) and a.get("name") and a.get("browser_download_url"):
            assets.append(
                {
                    "name": str(a["name"]),
                    "url": str(a["browser_download_url"]),
                    "size": int(a.get("size", 0)),
                }
            )

    return {
        "repo": slug,
        "has_update": has_upd,
        "current_version": current_version,
        "latest_version": tag_name.lstrip("vV"),
        "tag_name": tag_name,
        "body": str(rel.get("body", "")).strip(),
        "assets": assets,
        "tarball_url": str(rel.get("tarball_url", "")),
    }


def _safe_extract_tar(tar_bytes: bytes, dest_dir: Path) -> None:
    tmp_tar = dest_dir / "release.tar.gz"
    tmp_tar.write_bytes(tar_bytes)
    with tarfile.open(tmp_tar, "r:*") as tf:
        for member in tf.getmembers():
            if not member.isfile():
                continue  # Skip symlinks, hardlinks, FIFOs, devices
            member_path = (dest_dir / member.name).resolve()
            if not str(member_path).startswith(str(dest_dir.resolve()) + os.sep):
                raise ValueError("Blocked path traversal in release archive")
            if member.size > 15 * 1024 * 1024:
                raise ValueError("File inside release archive exceeds size limit")
            member_path.parent.mkdir(parents=True, exist_ok=True)
            src_f = tf.extractfile(member)
            if src_f is not None:
                member_path.write_bytes(src_f.read())
    tmp_tar.unlink(missing_ok=True)


def _atomic_install_file(src: Path, dest: Path, mode: int) -> None:
    dest.parent.mkdir(parents=True, exist_ok=True)
    fd, tmp_name = tempfile.mkstemp(prefix=f".{dest.name}_", dir=str(dest.parent))
    try:
        with os.fdopen(fd, "wb") as f:
            f.write(src.read_bytes())
        os.chmod(tmp_name, mode)
        os.replace(tmp_name, dest)
    except Exception:
        if os.path.exists(tmp_name):
            os.unlink(tmp_name)
        raise


def install_github_update(release_info: dict, current_cfg: dict, current_shortcuts: list[dict]) -> Path:
    """
    1. Automatically backs up user's config.toml and shortcuts.json
    2. Downloads & verifies SHA256 (if SHA256SUMS asset exists)
    3. Atomically installs binaries & shared modules without touching user config
    4. Restarts dynais.service
    Returns path to the automatic pre-update backup file.
    """
    backup_path = create_quick_backup(current_cfg, current_shortcuts, tag="pre_update")

    assets = {a["name"]: a["url"] for a in release_info.get("assets", [])}
    sha_map: dict[str, str] = {}
    for sum_name in ("SHA256SUMS", "sha256sums.txt"):
        if sum_name in assets:
            sum_txt = _github_https_get(assets[sum_name], timeout=8.0, max_bytes=65536).decode("utf-8", errors="ignore")
            for line in sum_txt.splitlines():
                parts = line.strip().split()
                if len(parts) >= 2 and re.match(r"^[0-9a-fA-F]{64}$", parts[0]):
                    fname = parts[1].lstrip("*./")
                    sha_map[fname] = parts[0].lower()
            break

    with tempfile.TemporaryDirectory(prefix="dynais_upd_") as tmp_s:
        stage_dir = Path(tmp_s)

        # Case A: Direct binary/script assets attached to release
        direct_targets = ("dynais", "dynais-settings", "dynais-ctl", "dynais_core.py", "dynais_i18n.py")
        found_direct = False
        for tname in direct_targets:
            if tname in assets:
                data = _github_https_get(assets[tname], timeout=15.0)
                if tname in sha_map:
                    actual = hashlib.sha256(data).hexdigest().lower()
                    if actual != sha_map[tname]:
                        raise ValueError(f"SHA256 mismatch for {tname}")
                (stage_dir / tname).write_bytes(data)
                found_direct = True

        # Case B: Release .tar.gz asset or GitHub source tarball
        if not found_direct:
            tar_url = ""
            tar_name = ""
            for aname, aurl in assets.items():
                if aname.endswith((".tar.gz", ".tgz")):
                    tar_name = aname
                    tar_url = aurl
                    break
            if not tar_url:
                tar_url = release_info.get("tarball_url", "")
            if not tar_url:
                raise ValueError("No installable assets found in GitHub release")

            tar_bytes = _github_https_get(tar_url, timeout=20.0)
            if tar_name and tar_name in sha_map:
                if hashlib.sha256(tar_bytes).hexdigest().lower() != sha_map[tar_name]:
                    raise ValueError(f"SHA256 mismatch for {tar_name}")
            _safe_extract_tar(tar_bytes, stage_dir)

        # Locate extracted files inside stage_dir
        installed_any = False
        for bin_name in ("dynais", "dynais-settings", "dynais-ctl"):
            matches = list(stage_dir.rglob(bin_name))
            for m in matches:
                if m.is_file():
                    _atomic_install_file(m, BIN_DIR / bin_name, 0o755)
                    installed_any = True
                    break

        for mod_name in ("dynais_core.py", "dynais_i18n.py"):
            matches = list(stage_dir.rglob(mod_name))
            for m in matches:
                if m.is_file():
                    _atomic_install_file(m, SHARE_DIR / mod_name, 0o644)
                    installed_any = True
                    break

        if not installed_any:
            raise ValueError("Release archive did not contain dynais binaries")

    # Restart background service cleanly (user's ~/.config/dynais/ remains untouched!)
    subprocess.run(
        ["systemctl", "--user", "restart", "dynais.service"],
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
    )
    return backup_path
