#!/bin/sh
# Сборка релизного архива для GNU/Linux x86-64.
#   tools/package.sh [версия]     -> dist/map-not-territory-<версия>-x86_64-linux.tar.gz
set -eu
cd "$(dirname "$0")/.."
VER="${1:-$(grep -m1 '^version' Cargo.toml | cut -d'"' -f2)-alpha}"
NAME="map-not-territory-$VER"
OUT="dist/$NAME"
cargo build --release
rm -rf "$OUT"
mkdir -p "$OUT"
cp target/release/map-not-territory "$OUT/"
mkdir -p "$OUT/assets"
for d in fonts lightmaps models scenes shaders sounds textures; do
    cp -r "assets/$d" "$OUT/assets/"
done
cp README.md LICENSE "$OUT/"
cat > "$OUT/map-not-territory.desktop" <<DESK
[Desktop Entry]
Type=Application
Name=The Map Is Not The Territory
Comment=SocioCyberneering Inc. — сцена 1.1 (альфа)
Exec=sh -c 'cd "\$(dirname "%k")" && ./map-not-territory'
Terminal=false
Categories=Game;
DESK
tar -C dist -czf "dist/$NAME-x86_64-linux.tar.gz" "$NAME"
(cd dist && sha256sum "$NAME-x86_64-linux.tar.gz" > "$NAME-x86_64-linux.tar.gz.sha256")
ls -lh "dist/$NAME-x86_64-linux.tar.gz"
cat "dist/$NAME-x86_64-linux.tar.gz.sha256"
