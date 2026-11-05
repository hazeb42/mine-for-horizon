#!/usr/bin/env bash
# L'instance de test d'Ultimine : setup | build [profil] | play | stop.
# E2E_HOME est le dossier temporaire du jeu de test. Seule l'instance ultimine-test est modifiée dans
# ~/.local/share/horizon, et --trust-native-code ne sert que pour elle, sur autorisation du joueur.
set -euo pipefail

: "${E2E_HOME:?E2E_HOME doit pointer vers un dossier temporaire}"
L=${HORIZON_LAUNCHER:-$HOME/Téléchargements/horizon-launcher-linux-x86_64/horizon-launcher}
ROOT=$(cd "$(dirname "$0")/.." && pwd)
GAME=$HOME/.local/share/horizon
INSTANCE=ultimine-test
INSTANCE_DIR=$GAME/instances/$INSTANCE
BASE=nightly-2026-11-05-f319701
MODS="jei lookat minimap mousetricks recipes toggle_sprint zoom"
PACK=wisdom_horizon_lite_sans_brouillard-1.3.7.hshader

version_dir() {
    local version
    version=$(python3 -c "import json,os;print(json.load(open(os.path.expanduser('~/.local/share/horizon-launcher/instances.json')))['instances']['$INSTANCE']['version'])")
    echo "$HOME/.local/share/horizon-launcher/versions/$version"
}

case "${1:-}" in
setup)
    "$L" instance list | grep -q "($INSTANCE)" || "$L" instance create "$INSTANCE"
    "$L" instance version "$INSTANCE" "$BASE"
    mkdir -p "$INSTANCE_DIR/horizon-native-mods"
    : > "$INSTANCE_DIR/horizon-mods.txt"
    for mod in $MODS; do
        cp "$GAME/horizon-native-mods/$mod.hnmod" "$INSTANCE_DIR/horizon-native-mods/"
        echo "mod.$mod:true" >> "$INSTANCE_DIR/horizon-mods.txt"
    done
    echo "mod.ultimine:true" >> "$INSTANCE_DIR/horizon-mods.txt"
    ;;
build)
    python3 "$ROOT/tools/pack.py"
    cp "$ROOT/dist/ultimine.hnmod" "$INSTANCE_DIR/horizon-native-mods/"
    "$L" native-build --instance "$INSTANCE" --profile "${2:-dev}" --allow-version-mismatch --trust-native-code
    ;;
play)
    V=$(version_dir)
    mkdir -p "$E2E_HOME/shaderpacks"
    rm -f "$E2E_HOME/.shape"
    cp "$GAME/shaderpacks/$PACK" "$GAME/shaderpacks/$PACK.txt" "$E2E_HOME/shaderpacks/" 2>/dev/null || true
    [ -e "$E2E_HOME/horizon-graphics.txt" ] || cp "$GAME/horizon-graphics.txt" "$E2E_HOME/"
    # E2E_SHADER : l'id du pack à activer, vide pour aucun.
    sed -i "s/^pickedShaderPack:.*/pickedShaderPack:${E2E_SHADER:-}/" "$E2E_HOME/horizon-graphics.txt"
    HORIZON_HOME=$E2E_HOME HORIZON_NO_AUDIO=1 HORIZON_TELEMETRY_URL=off \
        HORIZON_API_DISCOVERY=http://127.0.0.1:9/ \
        "$V/horizon-ctl" --socket "$E2E_HOME/c.sock" launch --world arene --creative --wait \
        --offscreen --resources "$V/.local/horizon-client/26.3" --radius 6
    ;;
stop)
    V=$(version_dir)
    HORIZON_HOME=$E2E_HOME "$V/horizon-ctl" --socket "$E2E_HOME/c.sock" quit || true
    # Le chemin du binaire de cette version seulement : jamais le jeu du joueur, ni ce script.
    for _ in $(seq 1 60); do
        pgrep -f "^$V/horizon-client" > /dev/null || exit 0
        sleep 1
    done
    echo "le jeu de test ne s'est pas arrêté" >&2
    exit 1
    ;;
*)
    echo "usage : $0 setup | build [profil] | play | stop" >&2
    exit 2
    ;;
esac
