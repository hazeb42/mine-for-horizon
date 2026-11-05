#!/usr/bin/env bash
# Valide le mod sur la source du jeu, sans rien compiler ni exécuter.
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/.." && pwd)
DATA=$HOME/.local/share/horizon-launcher
export PATH=$DATA/rust/1.99.1-x86_64-unknown-linux-gnu/bin:$PATH CARGO_HOME=$DATA/cargo
OUT=$(mktemp -d)
"$DATA/native/tools/e8cd0aa38cff/bin/horizon-mixins" plan \
    --workspace "$DATA/native/source/f319701e8c9ab657ff562250b3ba07b2d654e3bc" \
    --mods "$ROOT/bundle/mixins" --out "$OUT/plan.json"
rm -rf "$OUT"
echo "plan OK"
