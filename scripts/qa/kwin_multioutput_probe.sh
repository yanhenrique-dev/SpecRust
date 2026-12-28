#!/usr/bin/env bash
# F9.7 QA: KWin Wayland virtual headless com 2 saídas (Virtual-0/Virtual-1,
# 320x200 cada) validando composição multi-monitor real (AllScreens 640x200,
# subGeometryList das 2 telas, AllScreensScaled) e overlay de região nas 2 telas.
set -euo pipefail
if [ -z "${DBUS_SESSION_BUS_ADDRESS:-}" ]; then
    exec dbus-run-session -- "$0" "$@"
fi
repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$repo_root"
bin="${1:-$repo_root/target/debug/specrust}"
kwin_bin="${KWIN_WAYLAND_BIN:-$(command -v kwin_wayland || true)}"
[ -n "$kwin_bin" ] || { echo "kwin_multioutput_probe=blocked(missing kwin_wayland)"; exit 0; }
for tool in dbus-run-session timeout gdbus file xprop; do
    command -v "$tool" >/dev/null 2>&1 || { echo "kwin_multioutput_probe=blocked(missing $tool)"; exit 0; }
done
run_kwin() {
    if [ -n "${KWIN_PLUGIN_PATH:-}" ]; then
        QT_PLUGIN_PATH="$KWIN_PLUGIN_PATH" "$kwin_bin" "$@"
    else
        "$kwin_bin" "$@"
    fi
}
work="$(mktemp -d /tmp/opencode-kwin-multi.XXXXXX 2>/dev/null || mktemp -d)"
run_dir="$work/run"
mkdir -p "$run_dir" "$work/home" "$work/shots"
chmod 700 "$run_dir"
kpid=""
cleanup() {
    [ -n "$kpid" ] && pkill -P "$kpid" 2>/dev/null || true
    [ -n "$kpid" ] && kill "$kpid" 2>/dev/null || true
    wait 2>/dev/null || true
    rm -rf "$work"
}
trap cleanup EXIT INT TERM
export XDG_RUNTIME_DIR="$run_dir" HOME="$work/home" LC_ALL=C LANG=C
export XDG_CURRENT_DESKTOP=KDE KDE_SESSION_VERSION=6
export WAYLAND_DISPLAY=wayland-multi XDG_SESSION_TYPE=wayland
export QT_QPA_PLATFORM=wayland QT_FORCE_STDERR_LOGGING=1
: > "$work/empty.rc"
cat > "$work/c.rc" <<RC
[General]
autoSaveImage=true
[ImageSave]
imageSaveLocation=file://$work/shots
RC

echo "F9.7 KWin multi-output probe — $(date -u +%Y-%m-%dT%H:%M:%SZ)"
echo "kwin=$("$kwin_bin" --version 2>/dev/null | head -1) kwin_bin=$kwin_bin"
echo "binary=$(sha256sum "$bin" | awk '{print $1}')"
run_kwin --virtual --socket wayland-multi --output-count 2 --width 320 --height 200 \
    --no-lockscreen --no-global-shortcuts --no-kactivities > "$work/kwin.log" 2>&1 &
kpid=$!
for _ in $(seq 1 50); do [ -S "$run_dir/wayland-multi" ] && break; sleep 0.2; done
[ -S "$run_dir/wayland-multi" ] || { echo "kwin_multioutput_probe=failed(wayland socket)"; tail -10 "$work/kwin.log"; exit 1; }
sleep 1.5
echo "kwin_virtual=ok outputs=2 wayland_socket=$WAYLAND_DISPLAY"

echo "-- AllScreens (2 outputs, composição + subGeometryList)"
SPECRUST_CONFIG="$work/empty.rc" SPECRUST_MAIN_NO_KGLOBALACCEL=1 \
    timeout 20 "$bin" --background -f -o "$work/shots/multi-full.png" > "$work/full.log" 2>&1
grep -E "SPECRUST_MAIN_PLATFORM|SPECRUST_MAIN_CMD capture|SPECRUST_MAIN_CAPTURE_RESULT" "$work/full.log" || true
grep -q "screens=2 screen_names=Virtual-0,Virtual-1 grab_bits=111 shutter_bits=1 qml_grab_bits=111" "$work/full.log"
grep -q "SPECRUST_MAIN_CAPTURE_RESULT backend=kwin ok=true width=640 height=200 scale=1 logical=0,0 sub_geometries=0,0,320,200,1;320,0,320,200,1" "$work/full.log"
echo "multi_full=$(file -b "$work/shots/multi-full.png")"
echo "$(file -b "$work/shots/multi-full.png")" | grep -q "640 x 200"

echo "-- AllScreensScaled (-f --scaled)"
SPECRUST_CONFIG="$work/empty.rc" SPECRUST_MAIN_NO_KGLOBALACCEL=1 \
    timeout 20 "$bin" --background -f --scaled -o "$work/shots/multi-scaled.png" > "$work/scaled.log" 2>&1
grep -E "SPECRUST_MAIN_CMD capture|SPECRUST_MAIN_CAPTURE_RESULT" "$work/scaled.log" || true
grep -q "SPECRUST_MAIN_CMD capture grab_mode=AllScreensScaled" "$work/scaled.log"
grep -q "SPECRUST_MAIN_CAPTURE_RESULT backend=kwin ok=true width=640 height=200 scale=1 logical=0,0 sub_geometries=0,0,320,200,1;320,0,320,200,1" "$work/scaled.log"
echo "multi_scaled=$(file -b "$work/shots/multi-scaled.png")"

echo "-- Region overlay em 2 telas (OVL-01/32) + crop 120x80"
SPECRUST_CONFIG="$work/c.rc" SPECRUST_MAIN_NO_KGLOBALACCEL=1 \
    SPECRUST_REGION_FAKE_RECT=10,20,120,80 SPECRUST_MAIN_PROBE_TIMEOUT_MS=8000 \
    timeout 20 "$bin" --new-instance -r > "$work/region.log" 2>&1 || region_exit=$?
region_exit="${region_exit:-0}"
echo "multi_region_exit=$region_exit"
grep -E "SPECRUST_MAIN_REGION overlay shown|SPECRUST_MAIN_CAPTURE_RESULT|CAPTURE_EVENT accepted|SPECRUST_MAIN_PROBE result" "$work/region.log" || true
[ "$region_exit" -eq 0 ] || { echo "kwin_multioutput_probe=failed(region exit $region_exit)"; tail -20 "$work/region.log"; exit 1; }
grep -q "SPECRUST_MAIN_REGION overlay shown 640 x 200 scale= 1 sub_geometries= 0,0,320,200,1;320,0,320,200,1 .*overlays= 2 screens= 2 image_rect= QRectF(0,0 640x200)" "$work/region.log"
grep -q "CAPTURE_EVENT accepted rect=10,20 120x80 cropped=true" "$work/region.log"
region_shot="$(find "$work/shots" -name 'Screenshot_*.png' | head -1 || true)"
[ -n "$region_shot" ] || { echo "kwin_multioutput_probe=failed(no region export)"; exit 1; }
echo "multi_region_export=$(basename "$region_shot") $(file -b "$region_shot")"
echo "$(file -b "$region_shot")" | grep -q "120 x 80"

echo "kwin_multioutput_probe=ok"
