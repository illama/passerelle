#!/bin/sh
# Construit Passerelle pour Windows depuis Linux/WSL/macOS et produit
#   dist/org.illama.passerelle.streamDeckPlugin   (double-clic pour installer)
# Prérequis : rustup (cible x86_64-pc-windows-gnu), zig, cargo-zigbuild, python3 + Pillow,
# et Node.js (npx) pour valider et empaqueter avec l'outil officiel d'Elgato.
# Sous Windows : `cargo build --release` puis copier passerelle.exe dans le dossier .sdPlugin.
set -eu
cd "$(dirname "$0")"

TARGET=x86_64-pc-windows-gnu
PLUGIN=plugin/org.illama.passerelle.sdPlugin
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)

cargo test --quiet
cargo zigbuild --release --target $TARGET
python3 plugin/icones.py >/dev/null
cp target/$TARGET/release/passerelle.exe $PLUGIN/

# La version du manifeste suit celle de Cargo.toml.
python3 - "$VERSION" "$PLUGIN/manifest.json" <<'PY'
import json, sys
version, path = sys.argv[1], sys.argv[2]
m = json.load(open(path, encoding="utf-8"))
m["Version"] = version + ".0"
json.dump(m, open(path, "w", encoding="utf-8"), ensure_ascii=False, indent=2)
open(path, "a").write("\n")
PY

rm -rf dist && mkdir -p dist
if command -v npx >/dev/null 2>&1; then
    # Outil officiel d'Elgato : valide le manifeste puis crée le paquet.
    npx --yes @elgato/cli@1.10.5 pack "$PLUGIN" -o dist -f --no-update-check --no-file-list
else
    python3 - "$PLUGIN" "dist/org.illama.passerelle.streamDeckPlugin" <<'PY'
import sys, zipfile, pathlib
src, out = pathlib.Path(sys.argv[1]), sys.argv[2]
with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as z:
    for f in sorted(src.rglob("*")):
        if f.is_file():
            z.write(f, f"{src.name}/{f.relative_to(src).as_posix()}")
PY
fi
(cd dist && sha256sum * > SHA256SUMS.txt)
ls -l dist
