# Signed DynaIS releases

Use Python 3.11+ and OpenSSL 3 on the signing machine. Keep the private key
offline, outside the repository, release directory and build environment.
Create it once, back it up securely and send only the public hex to the builder.

```sh
umask 077
openssl genpkey -algorithm Ed25519 -out /secure/dynais.pem
python3 scripts/sign-release.py --key /secure/dynais.pem --public-key
```

Set `DYNAIS_RELEASE_KEY` to those 64 public hexadecimal characters **at build time**.
Verify this value against the offline copy through an independent channel. A
keyless build can check for updates but refuses installation. An existing
unsigned client needs a trusted manual upgrade to the first pinned build.

```sh
export DYNAIS_RELEASE_KEY="$(cat /trusted/dynais-public.hex)"
cargo build --release --locked --workspace
```

Transfer the reviewed outputs for a single target to the offline signer. Use
the exact release tag and match the workspace version. Repeat in a clean
staging directory for each supported target. The signer accepts dynamic ELF
executables for x86_64 or aarch64 with gnu or musl.

```sh
target=x86_64-unknown-linux-gnu
python3 scripts/sign-release.py --key /secure/dynais.pem --target "$target" \
  --tag v4.0.1 --bin target/release --out release
openssl pkey -in /secure/dynais.pem -pubout -out /secure/dynais-public.pem
openssl pkeyutl -verify -pubin -inkey /secure/dynais-public.pem -rawin \
  -in "release/dynais-$target.json" -sigfile "release/dynais-$target.json.sig"
```

Publish exactly the three suffixed binaries, manifest and detached binary
signature for each target as assets of the matching stable xopess/dynais
GitHub release. Do not edit, reformat or recompress them. An unsigned release,
wrong target, size or digest stops installation. Source archives are excluded.
The installer operates on the user installation under `~/.local/bin`, switches
all three launch paths together, then checks a new daemon instance and version
over IPC. An unsuccessful check selects the previous version. Package-managed
installations should use their package manager. Key rotation needs a trusted
release signed with the previous key that pins the new key, or manual deployment.
