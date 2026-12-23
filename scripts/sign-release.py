#!/usr/bin/env python3
"""Sign a DynaIS target with an offline Ed25519 key. Requires OpenSSL 3."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import shutil
import subprocess
import tempfile

p = argparse.ArgumentParser(description=__doc__)
p.add_argument("--key", required=True, type=Path)
p.add_argument("--public-key", action="store_true", help="print the compile-time public key and exit")
p.add_argument("--tag")
p.add_argument("--target")
p.add_argument("--bin", type=Path, default=Path("target/release"))
p.add_argument("--out", type=Path, default=Path("release"))
a = p.parse_args()
der = subprocess.check_output(["openssl", "pkey", "-in", a.key, "-pubout", "-outform", "DER"])
if len(der) != 44 or der[:12] != bytes.fromhex("302a300506032b6570032100"):
    p.error("expected an Ed25519 signing key")
if a.public_key:
    print(der[-32:].hex())
    raise SystemExit
if not re.fullmatch(r"v?(?:0|[1-9]\d*)(?:\.(?:0|[1-9]\d*)){2}", a.tag or ""):
    p.error("use the exact stable release tag, e.g. v4.0.1")
if not re.fullmatch(r"(x86_64|aarch64)-unknown-linux-(gnu|musl)", a.target or ""):
    p.error("unsupported target")
a.out.mkdir(parents=True, exist_ok=True)
if a.key.resolve().is_relative_to(a.out.resolve()):
    p.error("keep private keys outside the release directory")
with tempfile.TemporaryDirectory(dir=a.out) as temp:
    stage = Path(temp)
    entries = []
    for name in ("dynais", "dynais-settings", "dynais-ctl"):
        out = stage / f"{name}-{a.target}"
        shutil.copyfile(a.bin / name, out)
        if not 0 < out.stat().st_size <= 45 * 1024 * 1024:
            p.error(f"invalid size of {name}")
        with out.open("rb") as f:
            header = f.read(4096)
            machine = 62 if a.target.startswith("x86_64") else 183
            loader = b"ld-musl-" if a.target.endswith("musl") else b"ld-linux-"
            if (not header.startswith(b"\x7fELF\x02\x01") or
                    int.from_bytes(header[18:20], "little") != machine or loader not in header):
                p.error(f"ELF target mismatch for {name}")
            f.seek(0)
            digest = hashlib.file_digest(f, "sha256").hexdigest()
        entries.append(dict(name=name, size=out.stat().st_size, sha256=digest))
    manifest = stage / f"dynais-{a.target}.json"
    manifest.write_bytes(json.dumps(dict(repo="xopess/dynais", version=a.tag,
        target=a.target, files=entries), sort_keys=True, separators=(",", ":")).encode())
    sig = manifest.with_suffix(".json.sig")
    subprocess.run(["openssl", "pkeyutl", "-sign", "-rawin", "-inkey", a.key,
                    "-in", manifest, "-out", sig], check=True)
    for file in stage.iterdir():
        file.replace(a.out / file.name)
        print(a.out / file.name)
