#!/usr/bin/env bash
# E2E do app Rust puro + GPUI em KWin Wayland virtual com ScreenShot3 real:
# 2 saídas (Virtual-0/Virtual-1), DPR fracionário 1.5, captura de workspace
# composta (960x300), tela atual (480x300), AllScreensScaled (640x200) e
# abertura da imagem capturada no visualizador GPUI headless.
set -euo pipefail
if [ -z "${DBUS_SESSION_BUS_ADDRESS:-}" ]; then
    exec dbus-run-session -- "$0" "$@"
fi
repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$repo_root"
bin="${1:-$repo_root/target/debug/specrust-gpui}"
[ -x "$bin" ] || cargo build --offline -q -p specrust-gpui --bin specrust-gpui
kwin_bin="${KWIN_WAYLAND_BIN:-}"
if [ -z "$kwin_bin" ]; then
    if [ -x /opt/kwin-master/bin/kwin_wayland ]; then
        kwin_bin=/opt/kwin-master/bin/kwin_wayland
    else
        kwin_bin="$(command -v kwin_wayland || true)"
    fi
fi
if [ -z "$kwin_bin" ] || [ ! -x "$kwin_bin" ]; then
    echo "gpui_kwin_probe=blocked(kwin_wayland ausente)"
    exit 0
fi
kwin_plugin_path="${KWIN_PLUGIN_PATH:-}"
if [ -z "$kwin_plugin_path" ] && [ -d /opt/kwin-master/lib/plugins ]; then
    kwin_plugin_path=/opt/kwin-master/lib/plugins
fi
for tool in gdbus file timeout python3; do
    command -v "$tool" >/dev/null 2>&1 || { echo "gpui_kwin_probe=blocked(missing $tool)"; exit 0; }
done
work="$(mktemp -d "${TMPDIR:-/tmp}/gpui-kwin.XXXXXX")"
run_dir="$work/run"
mkdir -p "$run_dir" "$work/home/shots" "$work/home/.config"
chmod 700 "$run_dir"
pids=()
cleanup() {
    for pid in "${pids[@]:-}"; do
        [ -n "${pid:-}" ] && pkill -P "$pid" 2>/dev/null || true
        [ -n "${pid:-}" ] && kill "$pid" 2>/dev/null || true
    done
    wait 2>/dev/null || true
    rm -rf "$work"
}
trap cleanup EXIT INT TERM
export XDG_RUNTIME_DIR="$run_dir" HOME="$work/home" LC_ALL=C LANG=C
export XDG_CURRENT_DESKTOP=KDE KDE_SESSION_VERSION=6
export WAYLAND_DISPLAY=wayland-gpui XDG_SESSION_TYPE=wayland
export SPECRUST_MAIN_NO_KGLOBALACCEL=1
: > "$work/empty.rc"
run_kwin() {
    if [ -n "$kwin_plugin_path" ]; then
        QT_PLUGIN_PATH="$kwin_plugin_path" "$kwin_bin" "$@"
    else
        "$kwin_bin" "$@"
    fi
}
start_kwin() {
    run_kwin --virtual --socket wayland-gpui --width 320 --height 200 \
        --scale 1.5 --output-count 2 --no-lockscreen --no-global-shortcuts \
        --no-kactivities > "$work/kwin.log" 2>&1 &
    kpid=$!
    pids+=("$kpid")
    for _ in $(seq 1 80); do
        [ -S "$run_dir/wayland-gpui" ] && break
        sleep 0.2
    done
    [ -S "$run_dir/wayland-gpui" ] || {
        echo "gpui_kwin_probe=failed(kwin socket)"; tail -20 "$work/kwin.log"; exit 1; }
    sleep 2
}
stop_kwin() {
    pkill -P "$kpid" 2>/dev/null || true
    kill "$kpid" 2>/dev/null || true
    wait "$kpid" 2>/dev/null || true
    rm -f "$run_dir/wayland-gpui" "$run_dir/wayland-gpui.lock"
    sleep 0.5
}
echo "GPUI KWin ScreenShot3 probe — $(date -u +%Y-%m-%dT%H:%M:%SZ)"
echo "binary=$(sha256sum "$bin" | awk '{print $1}')"
start_kwin
stop_kwin
[ -f "$HOME/.config/kwinoutputconfig.json" ] || {
    echo "gpui_kwin_probe=failed(kwinoutputconfig)"; exit 1; }
python3 - "$HOME/.config/kwinoutputconfig.json" <<'PY'
import json, sys
p = sys.argv[1]
d = json.load(open(p))
for sec in d:
    if sec["name"] == "outputs":
        for o in sec["data"]:
            o["scale"] = 1.5
    if sec["name"] == "setups":
        for setup in sec["data"]:
            for o in setup["outputs"]:
                o["position"] = {"x": 0 if o.get("outputIndex") == 0 else 320, "y": 0}
json.dump(d, open(p, "w"), indent=2)
PY
start_kwin
s3_version="$(gdbus call --session --dest org.kde.KWin \
    --object-path /org/kde/KWin/ScreenShot3 \
    --method org.freedesktop.DBus.Properties.Get org.kde.KWin.ScreenShot3 Version 2>&1 || true)"
echo "screenshot3_dbus=$s3_version"
echo "$s3_version" | grep -q '<uint32 1>' || {
    echo "gpui_kwin_probe=failed(ScreenShot3 ausente)"; exit 1; }

# Workspace composta: 2 saídas 480x300 nativas (320x200 lógicas @1.5) = 960x300.
SPECRUST_CONFIG="$work/empty.rc" timeout 25 "$bin" --background -f \
    -o "$work/home/shots/ws.png" > "$work/ws.log" 2>&1
cat "$work/ws.log"
grep -q "SPECRUST_MAIN_CAPTURE_RESULT backend=kwin ok=true width=960 height=300 scale=1.5 logical=0,0 sub_geometries=0,0,320,200,1.5;320,0,320,200,1.5" "$work/ws.log"
file -b "$work/home/shots/ws.png" | grep -q "960 x 300"
echo "workspace=$(file -b "$work/home/shots/ws.png")"

# Tela atual (Virtual-0) em DPR fracionário 1.5.
SPECRUST_CONFIG="$work/empty.rc" timeout 25 "$bin" --background -m \
    -o "$work/home/shots/current.png" > "$work/current.log" 2>&1
cat "$work/current.log"
grep -q "SPECRUST_MAIN_CAPTURE_RESULT backend=kwin ok=true width=480 height=300 scale=1.5 logical=0,0 .*screen=Virtual-0" "$work/current.log"
file -b "$work/home/shots/current.png" | grep -q "480 x 300"
echo "current=$(file -b "$work/home/shots/current.png")"

# AllScreensScaled: canvas lógico 640x200, DPR 1.
SPECRUST_CONFIG="$work/empty.rc" timeout 25 "$bin" --background -f --scaled \
    -o "$work/home/shots/scaled.png" > "$work/scaled.log" 2>&1
cat "$work/scaled.log"
grep -q "SPECRUST_MAIN_CAPTURE_RESULT backend=kwin ok=true width=640 height=200 scale=1 logical=0,0 sub_geometries=0,0,320,200,1;320,0,320,200,1" "$work/scaled.log"
file -b "$work/home/shots/scaled.png" | grep -q "640 x 200"
echo "scaled=$(file -b "$work/home/shots/scaled.png")"

# Visualizador GPUI headless abrindo a captura real do ScreenShot3.
GPUI_HEADLESS=1 SPECRUST_CONFIG="$work/empty.rc" \
    SPECRUST_MAIN_PROBE_TIMEOUT_MS=500 timeout 15 \
    "$bin" --new-instance -E "$work/home/shots/ws.png" > "$work/viewer.log" 2>&1
echo "viewer_log=$(wc -c < "$work/viewer.log") bytes (sem panic)"
echo "gpui_kwin_probe=ok"
