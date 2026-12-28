#!/usr/bin/env bash
# F8.6: probe ao vivo KWin→PipeWire em sessão KWin Wayland virtual (headless),
# sem SPECRUST_CAPTURE_FAKE/SPECRUST_RECORD_FAKE:
#  - captura real via org.kde.KWin.ScreenShot2 (backend=kwin, PNG 320x200);
#  - gravação real via zkde_screencast_unstable_v1 + KPipeWireRecord (WebM VP9),
#    com clique sintético em org_kde_kwin_fake_input para o queryWindowInfo.
set -euo pipefail
if [ -z "${DBUS_SESSION_BUS_ADDRESS:-}" ]; then
    exec dbus-run-session -- "$0" "$@"
fi
repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$repo_root"
bin="${1:-$repo_root/target/debug/specrust}"
kwin_bin="${KWIN_WAYLAND_BIN:-$(command -v kwin_wayland || true)}"
[ -n "$kwin_bin" ] || { echo "kwin_live_probe=blocked(missing kwin_wayland)"; exit 0; }
for tool in pipewire wireplumber wayland-scanner gcc pkg-config ffprobe gdbus file; do
    if ! command -v "$tool" >/dev/null 2>&1; then
        echo "kwin_live_probe=blocked(missing $tool)"
        exit 0
    fi
done
run_kwin() {
    if [ -n "${KWIN_PLUGIN_PATH:-}" ]; then
        QT_PLUGIN_PATH="$KWIN_PLUGIN_PATH" "$kwin_bin" "$@"
    else
        "$kwin_bin" "$@"
    fi
}
work="$(mktemp -d /tmp/opencode-kwin-live.XXXXXX 2>/dev/null || mktemp -d)"
run_dir="$work/run"
mkdir -p "$run_dir" "$work/home" "$work/videos" "$work/shots" "$work/fakein" "$work/share/knotifications6"
chmod 700 "$run_dir"
# notifyrc para o binário de target/debug (o instalado usa /usr/share/knotifications6).
cp packaging/desktop/specrust.notifyrc "$work/share/knotifications6/specrust.notifyrc"
wayland-scanner client-header scripts/helpers/fake-input.xml "$work/fakein/fake-input-client-protocol.h"
wayland-scanner private-code scripts/helpers/fake-input.xml "$work/fakein/fake-input-protocol.c"
gcc -O2 -I"$work/fakein" -o "$work/fakein/wl_fake_click" scripts/wl_fake_click.c \
    "$work/fakein/fake-input-protocol.c" $(pkg-config --cflags --libs wayland-client)
kpid=""; pwpid=""; wppid=""; spid=""; wid=""
cleanup() {
    for pid in "$spid" "$wid" "$kpid" "$wppid" "$pwpid"; do
        [ -n "$pid" ] && pkill -P "$pid" 2>/dev/null || true
        [ -n "$pid" ] && kill "$pid" 2>/dev/null || true
    done
    wait 2>/dev/null || true
    rm -rf "$work"
}
trap cleanup EXIT INT TERM
export XDG_RUNTIME_DIR="$run_dir" HOME="$work/home" LC_ALL=C LANG=C
export XDG_CURRENT_DESKTOP=KDE KDE_SESSION_VERSION=6
export WAYLAND_DISPLAY=wayland-test XDG_SESSION_TYPE=wayland
export QT_QPA_PLATFORM=wayland QT_FORCE_STDERR_LOGGING=1
export XDG_DATA_DIRS="$work/share:${XDG_DATA_DIRS:-/usr/share}"
: > "$work/empty.rc"
cat > "$work/c.rc" <<RC
[General]
autoSaveImage=true
[VideoSave]
videoSaveLocation=file://$work/videos
videoFilenameTemplate=KWinLive_<yyyy><MM><dd>_<HH><mm><ss>
[ImageSave]
imageSaveLocation=file://$work/shots
RC

echo "F8.6 KWin→PipeWire live probe — $(date -u +%Y-%m-%dT%H:%M:%SZ)"
echo "kwin=$("$kwin_bin" --version 2>/dev/null | head -1) kwin_bin=$kwin_bin"
echo "pipewire=$(pipewire --version 2>/dev/null | head -1) wireplumber=$(wireplumber --version 2>/dev/null | head -1)"
echo "binary=$(sha256sum "$bin" | awk '{print $1}')"

pipewire > "$work/pipewire.log" 2>&1 &
pwpid=$!
for _ in $(seq 1 30); do [ -S "$run_dir/pipewire-0" ] && break; sleep 0.2; done
[ -S "$run_dir/pipewire-0" ] || { echo "kwin_live_probe=failed(pipewire socket)"; exit 1; }
wireplumber > "$work/wireplumber.log" 2>&1 &
wppid=$!
sleep 1
run_kwin --virtual --socket wayland-test --no-lockscreen --no-global-shortcuts \
    --no-kactivities --width 320 --height 200 > "$work/kwin.log" 2>&1 &
kpid=$!
for _ in $(seq 1 40); do [ -S "$run_dir/wayland-test" ] && break; sleep 0.2; done
[ -S "$run_dir/wayland-test" ] || { echo "kwin_live_probe=failed(wayland socket)"; tail -10 "$work/kwin.log"; exit 1; }
sleep 1.5
echo "kwin_virtual=ok wayland_socket=$WAYLAND_DISPLAY output=320x200"

# 1) Captura real KWin ScreenShot2 (sem fake).
SPECRUST_CONFIG="$work/c.rc" SPECRUST_MAIN_NO_KGLOBALACCEL=1 \
    timeout 15 "$bin" --background -f -o "$work/shots/kwin-real.png" > "$work/screenshot.log" 2>&1
grep -E "SPECRUST_MAIN_PLATFORM|SPECRUST_MAIN_CAPTURE_RESULT|SPECRUST_MAIN_PROBE" "$work/screenshot.log" || true
grep -q "SPECRUST_MAIN_CAPTURE_RESULT backend=kwin ok=true width=320 height=200" "$work/screenshot.log"
echo "screenshot_export=$(file -b "$work/shots/kwin-real.png")"

# 1a) CAP-34: -f --scaled (AllScreensScaled -> CaptureScreen sem native-resolution).
SPECRUST_CONFIG="$work/c.rc" SPECRUST_MAIN_NO_KGLOBALACCEL=1 \
    timeout 15 "$bin" --background -f --scaled -o "$work/shots/kwin-scaled.png" > "$work/scaled.log" 2>&1
grep -E "SPECRUST_MAIN_CMD capture|SPECRUST_MAIN_CAPTURE_RESULT" "$work/scaled.log" || true
grep -q "SPECRUST_MAIN_CAPTURE_RESULT backend=kwin ok=true width=320 height=200" "$work/scaled.log"
echo "scaled_export=$(file -b "$work/shots/kwin-scaled.png")"

# 1b) Overlay de região real (pixels do KWin) com auto-aceite e recorte 120x80.
mkdir -p "$work/region-shots"
cat > "$work/region.rc" <<RC
[General]
autoSaveImage=true
[ImageSave]
imageSaveLocation=file://$work/region-shots
RC
SPECRUST_CONFIG="$work/region.rc" SPECRUST_MAIN_NO_KGLOBALACCEL=1 \
    SPECRUST_REGION_FAKE_RECT=10,20,120,80 SPECRUST_MAIN_PROBE_TIMEOUT_MS=8000 \
    timeout 15 "$bin" -r > "$work/region.log" 2>&1 || true
grep -E "SPECRUST_MAIN_CAPTURE_RESULT|SPECRUST_MAIN_REGION|CAPTURE_EVENT accepted" "$work/region.log" || true
region_shot="$(find "$work/region-shots" -name '*.png' | head -1 || true)"
if [ -z "$region_shot" ]; then
    echo "kwin_live_probe=failed(region overlay did not export)"
    tail -20 "$work/region.log" || true
    exit 1
fi
grep -q "backend=kwin ok=true width=320 height=200 .*region_overlay=true" "$work/region.log"
region_desc="$(file -b "$region_shot")"
echo "region_export=$(basename "$region_shot") $region_desc"
echo "$region_desc" | grep -q "120 x 80" || { echo "kwin_live_probe=failed(region crop size)"; exit 1; }

# 2) Gravação real KWin→PipeWire (Screen) com clique sintético de seleção.
SPECRUST_CONFIG="$work/empty.rc" SPECRUST_MAIN_NO_KGLOBALACCEL=1 \
    SPECRUST_MAIN_PROBE_TIMEOUT_MS=35000 \
    "$bin" --new-instance -l > "$work/window.log" 2>&1 &
wid=$!
for _ in $(seq 1 300); do
    grep -q "SPECRUST_MAIN_DIALOG frame=1" "$work/window.log" && break
    sleep 0.1
done
grep -q "SPECRUST_MAIN_DIALOG frame=1" "$work/window.log" || {
    echo "kwin_live_probe=failed(dialog not mapped)"; exit 1; }
sleep 0.3
SPECRUST_CONFIG="$work/c.rc" SPECRUST_MAIN_NO_KGLOBALACCEL=1 \
    SPECRUST_MAIN_PROBE_TIMEOUT_MS=30000 \
    "$bin" --dbus > "$work/specrust.log" 2>&1 &
spid=$!
for _ in $(seq 1 150); do
    grep -q "SPECRUST_MAIN_READY primary=true" "$work/specrust.log" && break
    sleep 0.1
done
gdbus call --session --dest org.specrust.SpecRust --object-path / \
    --method org.specrust.SpecRust.RecordScreen 0 >/dev/null 2>&1
for _ in $(seq 1 120); do
    grep -q "SPECRUST_MAIN_CMD start_recording" "$work/specrust.log" && break
    sleep 0.1
done
sleep 0.4
for _ in $(seq 1 5); do
    "$work/fakein/wl_fake_click" 160 100 2>&1 || true
    for _ in $(seq 1 30); do
        grep -q "RECORDING_EVENT recording started" "$work/specrust.log" && break 2
        sleep 0.2
    done
done
grep -q "RECORDING_EVENT recording started" "$work/specrust.log" || {
    echo "kwin_live_probe=failed(recording not started)"; tail -20 "$work/specrust.log"; exit 1; }
sleep 2.5
grep -E "SPECRUST_MAIN_CMD|SPECRUST_MAIN_KEEPALIVE" "$work/specrust.log" | head -6 || true
# Segunda ativação encerra a gravação (regra do AppActor).
timeout 5 "$bin" -l > "$work/finish.log" 2>&1 || true
saved=""
for _ in $(seq 1 80); do
    if grep -q "RECORDING_EVENT saved+exported" "$work/specrust.log"; then
        saved="$(grep "RECORDING_EVENT saved+exported" "$work/specrust.log" | tail -1)"
        break
    fi
    sleep 0.25
done
if [ -z "$saved" ]; then
    echo "kwin_live_probe=failed(recording not saved)"
    grep -E "SPECRUST_|RECORDING|error|Error" "$work/specrust.log" | tail -20 || true
    tail -10 "$work/kwin.log" || true
    exit 1
fi
echo "$saved"
video="$(find "$work/videos" -type f \( -name '*.webm' -o -name '*.mp4' -o -name '*.mkv' \) | head -1)"
[ -n "$video" ] || { echo "kwin_live_probe=failed(no video file)"; exit 1; }
echo "video_file=$(basename "$video") size=$(stat -c %s "$video")"
ffprobe -v error -show_entries format=format_name,duration,size \
    -show_entries stream=codec_name,width,height,nb_read_packets -count_packets \
    -of default=nw=1 "$video" | tee "$work/ffprobe.txt"
grep -q '^codec_name=vp9$' "$work/ffprobe.txt"
grep -q '^width=320$' "$work/ffprobe.txt"
grep -q '^height=200$' "$work/ffprobe.txt"
grep -E "SPECRUST_MAIN_PROBE|SPECRUST_MAIN_CMD" "$work/specrust.log" | tail -3 || true
echo "kwin_screencast_pipewire=ok"

# Finaliza o primário da gravação Screen antes dos cenários Region/Window.
kill "$spid" 2>/dev/null || true
wait "$spid" 2>/dev/null || true
spid=""

# 2b) REC-05/12: gravação real de Region via overlay em modo vídeo + stream_region.
mkdir -p "$work/videos-region"
cat > "$work/region-rec.rc" <<RC
[VideoSave]
videoSaveLocation=file://$work/videos-region
videoFilenameTemplate=KWinRegion_<yyyy><MM><dd>_<HH><mm><ss>
RC
SPECRUST_CONFIG="$work/region-rec.rc" SPECRUST_MAIN_NO_KGLOBALACCEL=1 \
    SPECRUST_REGION_FAKE_RECT=10,20,120,80 SPECRUST_MAIN_PROBE_TIMEOUT_MS=30000 \
    "$bin" --dbus > "$work/region-rec.log" 2>&1 &
spid=$!
for _ in $(seq 1 150); do
    grep -q "SPECRUST_MAIN_READY primary=true" "$work/region-rec.log" && break
    sleep 0.1
done
gdbus call --session --dest org.specrust.SpecRust --object-path / \
    --method org.specrust.SpecRust.RecordRegion 0 >/dev/null 2>&1
for _ in $(seq 1 100); do
    grep -q "CAPTURE_EVENT accepted video recording region" "$work/region-rec.log" && break
    sleep 0.2
done
for _ in $(seq 1 100); do
    grep -q "RECORDING_EVENT recording started" "$work/region-rec.log" && break
    sleep 0.2
done
sleep 2.2
timeout 5 "$bin" -l > "$work/finish-region-rec.log" 2>&1 || true
saved_region=""
for _ in $(seq 1 100); do
    if grep -q "RECORDING_EVENT saved+exported" "$work/region-rec.log"; then
        saved_region="$(grep "RECORDING_EVENT saved+exported" "$work/region-rec.log" | tail -1)"
        break
    fi
    sleep 0.25
done
if [ -z "$saved_region" ]; then
    echo "kwin_live_probe=failed(region recording not saved)"
    grep -E "SPECRUST_|RECORDING|CAPTURE_EVENT|error|Error" "$work/region-rec.log" | tail -30 || true
    exit 1
fi
grep -E "SPECRUST_MAIN_CMD start_recording|RECORDING_EVENT (region|minimize|saved)|CAPTURE_EVENT accepted video recording region" "$work/region-rec.log" || true
echo "region_recording_stream=$saved_region"
region_video="$(find "$work/videos-region" -type f \( -name '*.webm' -o -name '*.mp4' \) | head -1)"
[ -n "$region_video" ] || { echo "kwin_live_probe=failed(no region video)"; exit 1; }
echo "region_video_file=$(basename "$region_video") size=$(stat -c %s "$region_video")"
ffprobe -v error -show_entries stream=codec_name,width,height -of default=nw=1 "$region_video" | tee "$work/region-ffprobe.txt"
grep -q '^codec_name=vp9$' "$work/region-ffprobe.txt"
grep -q '^width=120$' "$work/region-ffprobe.txt"
grep -q '^height=80$' "$work/region-ffprobe.txt"
echo "kwin_screencast_region=ok"
kill "$spid" 2>/dev/null || true
wait "$spid" 2>/dev/null || true
spid=""

# 2c) REC-08/12: gravação real de Window via stream_window (queryWindowInfo + clique sintético).
mkdir -p "$work/videos-window"
cat > "$work/window-rec.rc" <<RC
[VideoSave]
videoSaveLocation=file://$work/videos-window
videoFilenameTemplate=KWinWindow_<yyyy><MM><dd>_<HH><mm><ss>
RC
SPECRUST_CONFIG="$work/empty.rc" SPECRUST_MAIN_NO_KGLOBALACCEL=1 \
    SPECRUST_MAIN_PROBE_TIMEOUT_MS=35000 \
    "$bin" --new-instance -l > "$work/window-target.log" 2>&1 &
wid=$!
for _ in $(seq 1 300); do
    grep -q "SPECRUST_MAIN_DIALOG frame=1" "$work/window-target.log" && break
    sleep 0.1
done
grep -q "SPECRUST_MAIN_DIALOG frame=1" "$work/window-target.log" || {
    echo "kwin_live_probe=failed(dialog not mapped)"; exit 1; }
sleep 0.3
SPECRUST_CONFIG="$work/window-rec.rc" SPECRUST_MAIN_NO_KGLOBALACCEL=1 \
    SPECRUST_MAIN_PROBE_TIMEOUT_MS=30000 \
    "$bin" --dbus > "$work/window-rec.log" 2>&1 &
spid=$!
for _ in $(seq 1 150); do
    grep -q "SPECRUST_MAIN_READY primary=true" "$work/window-rec.log" && break
    sleep 0.1
done
gdbus call --session --dest org.specrust.SpecRust --object-path / \
    --method org.specrust.SpecRust.RecordWindow 0 >/dev/null 2>&1
for _ in $(seq 1 120); do
    grep -q "SPECRUST_MAIN_CMD start_recording" "$work/window-rec.log" && break
    sleep 0.1
done
sleep 0.4
for _ in $(seq 1 5); do
    "$work/fakein/wl_fake_click" 160 100 2>&1 || true
    for _ in $(seq 1 30); do
        grep -q "RECORDING_EVENT recording started" "$work/window-rec.log" && break 2
        sleep 0.2
    done
done
grep -q "RECORDING_EVENT recording started" "$work/window-rec.log" || {
    echo "kwin_live_probe=failed(window recording not started)"; tail -20 "$work/window-rec.log"; exit 1; }
sleep 2.2
timeout 5 "$bin" -l > "$work/finish-window-rec.log" 2>&1 || true
saved_window=""
for _ in $(seq 1 100); do
    if grep -q "RECORDING_EVENT saved+exported" "$work/window-rec.log"; then
        saved_window="$(grep "RECORDING_EVENT saved+exported" "$work/window-rec.log" | tail -1)"
        break
    fi
    sleep 0.25
done
if [ -z "$saved_window" ]; then
    echo "kwin_live_probe=failed(window recording not saved)"
    grep -E "SPECRUST_|RECORDING|queryWindow|error|Error" "$work/window-rec.log" | tail -30 || true
    exit 1
fi
grep -E "SPECRUST_MAIN_CMD start_recording|RECORDING_EVENT (minimize|saved)" "$work/window-rec.log" || true
echo "window_recording_stream=$saved_window"
window_video="$(find "$work/videos-window" -type f \( -name '*.webm' -o -name '*.mp4' \) | head -1)"
[ -n "$window_video" ] || { echo "kwin_live_probe=failed(no window video)"; exit 1; }
echo "window_video_file=$(basename "$window_video") size=$(stat -c %s "$window_video")"
ffprobe -v error -show_entries stream=codec_name,width,height -of default=nw=1 "$window_video" | tee "$work/window-ffprobe.txt"
grep -q '^codec_name=vp9$' "$work/window-ffprobe.txt"
echo "kwin_screencast_window=ok"
echo "kwin_live_probe_done"
