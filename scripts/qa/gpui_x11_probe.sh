#!/usr/bin/env bash
# E2E do app Rust puro + GPUI no backend XCB: Xorg dummy com 2 monitores RandR
# (LEFT/RIGHT 400x600), DPR fracionário 1.5 via SPECRUST_SCALE_FACTOR,
# captura de workspace 800x600 e visualizador GPUI headless.
set -euo pipefail
repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$repo_root"
bin="${1:-$repo_root/target/debug/specrust-gpui}"
[ -x "$bin" ] || cargo build --offline -q -p specrust-gpui --bin specrust-gpui
for tool in Xorg xrandr file timeout; do
    command -v "$tool" >/dev/null 2>&1 || { echo "gpui_x11_probe=blocked(missing $tool)"; exit 0; }
done
work="$(mktemp -d "${TMPDIR:-/tmp}/gpui-x11.XXXXXX")"
trap 'kill "$xpid" 2>/dev/null || true; wait "$xpid" 2>/dev/null || true; rm -rf "$work"' EXIT
: > "$work/empty.rc"
xdisplay=""
for n in $(seq 90 99); do
    if [ ! -e "/tmp/.X11-unix/X$n" ]; then xdisplay=":$n"; break; fi
done
[ -n "$xdisplay" ] || { echo "gpui_x11_probe=failed(sem display X livre)"; exit 1; }
cat > "$work/xorg.conf" <<'CONF'
Section "ServerFlags"
    Option "AutoAddDevices" "false"
    Option "AutoEnableDevices" "false"
EndSection
Section "Device"
    Identifier "dummy"
    Driver "dummy"
    VideoRam 256000
EndSection
Section "Monitor"
    Identifier "Monitor0"
    HorizSync 28.0-80.0
    VertRefresh 48.0-75.0
EndSection
Section "Screen"
    Identifier "Screen0"
    Device "dummy"
    Monitor "Monitor0"
    DefaultDepth 24
    SubSection "Display"
        Depth 24
        Modes "800x600"
        Virtual 800 600
    EndSubSection
EndSection
CONF
Xorg "$xdisplay" -config "$work/xorg.conf" -logfile "$work/xorg.log" -noreset -nolisten tcp -ac \
    > "$work/xorg.out" 2>&1 &
xpid=$!
for _ in $(seq 1 100); do
    [ -S "/tmp/.X11-unix/X${xdisplay#:}" ] && break
    sleep 0.1
done
[ -S "/tmp/.X11-unix/X${xdisplay#:}" ] || {
    echo "gpui_x11_probe=failed(Xorg)"; tail -20 "$work/xorg.log"; exit 1; }
export DISPLAY="$xdisplay" XDG_SESSION_TYPE=x11
unset WAYLAND_DISPLAY XDG_RUNTIME_DIR
xout="$(DISPLAY="$xdisplay" xrandr --query 2>/dev/null | awk '/ connected/{print $1; exit}')"
xout="${xout:-DUMMY0}"
DISPLAY="$xdisplay" xrandr --setmonitor LEFT 400/106x600/159+0+0 "$xout" >/dev/null 2>&1 || true
DISPLAY="$xdisplay" xrandr --setmonitor RIGHT 400/106x600/159+400+0 none >/dev/null 2>&1 || true
xmon="$(DISPLAY="$xdisplay" xrandr --listmonitors 2>/dev/null)"
echo "$xmon" | grep -E "Monitors:|LEFT|RIGHT" || true
echo "$xmon" | grep -q "Monitors: 2" || { echo "gpui_x11_probe=failed(X11 monitores)"; exit 1; }
SPECRUST_IMAGE_PLATFORM=ImagePlatformXcb SPECRUST_SCALE_FACTOR=1.5 \
    SPECRUST_CONFIG="$work/empty.rc" timeout 20 "$bin" --background -f \
    -o "$work/x11.png" > "$work/x11.log" 2>&1
cat "$work/x11.log"
grep -q "SPECRUST_MAIN_CAPTURE_RESULT backend=xcb ok=true width=800 height=600 scale=1.5 logical=0,0" "$work/x11.log"
file -b "$work/x11.png" | grep -q "800 x 600"
echo "x11_workspace_scale15=$(file -b "$work/x11.png")"
GPUI_HEADLESS=1 SPECRUST_CONFIG="$work/empty.rc" SPECRUST_MAIN_PROBE_TIMEOUT_MS=500 \
    timeout 15 "$bin" --new-instance -E "$work/x11.png" > "$work/viewer.log" 2>&1
echo "x11_viewer=ok"
echo "gpui_x11_probe=ok"
