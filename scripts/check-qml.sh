#!/usr/bin/env bash
set -euo pipefail

daemon="${1:-target/release/dynais}"
cachegen="${QT_QMLCACHEGEN:-$(pkg-config --variable=libexecdir Qt6Core)/qmlcachegen}"
if [[ ! -x "$cachegen" ]]; then cachegen=$(command -v qmlcachegen); fi
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
"$daemon" --dump-fallback-qml > "$tmp/fallback.qml"
cmp crates/dynais-daemon/qml/fallback.qml "$tmp/fallback.qml"
for crate in dynais-daemon dynais-settings; do
    files=(crates/"$crate"/qml/*.qml crates/shared-qml/*.qml)
    mkdir "$tmp/$crate"
    for file in "${files[@]}"; do
        name="${file##*/}"
        if [[ "$name" == fallback.qml ]]; then file="$tmp/fallback.qml"; fi
        "$cachegen" -o "$tmp/$crate/${name}c" "$file"
        test -s "$tmp/$crate/${name}c"
        echo "PASS  $crate/$name"
    done
done
