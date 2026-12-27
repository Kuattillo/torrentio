#!/usr/bin/env bash
# Empaqueta el ejecutable de Windows ya compilado en un ZIP portable.
set -euo pipefail
cd "$(dirname "$0")/.."

TARGET=target/x86_64-pc-windows-gnu/release
EXE=$TARGET/torrentio.exe
NAME=Torrentio-win64
DIST=dist/$NAME

[[ -f "$EXE" ]] || { echo "Falta $EXE (compila primero con --target x86_64-pc-windows-gnu)"; exit 1; }

rm -rf "$DIST" && mkdir -p "$DIST"
cp "$EXE" "$DIST/Torrentio.exe"
cp README.md LICENSE "$DIST/"
mkdir -p "$DIST/installer"
cp installer/install.ps1 installer/torrentio.iss "$DIST/installer/"
# Marca de modo portable: la configuración queda junto al ejecutable.
: > "$DIST/portable.txt"

cd dist
rm -f "$NAME.zip"
python3 - "$NAME" <<'PY'
import sys, zipfile, os
name = sys.argv[1]
with zipfile.ZipFile(f"{name}.zip", "w", zipfile.ZIP_DEFLATED, compresslevel=9) as z:
    for root, _, files in os.walk(name):
        for f in sorted(files):
            p = os.path.join(root, f)
            z.write(p, os.path.relpath(p, "."))
PY
sha256sum "$NAME.zip" > "$NAME.zip.sha256"
cd ..
# Copia para el instalador de Inno Setup
mkdir -p dist/Torrentio-win64
echo "Listo: dist/$NAME.zip  ($(du -h "dist/$NAME.zip" | cut -f1))"
cat "dist/$NAME.zip.sha256"
