#!/usr/bin/env bash
# E2E da gravação de JANELA no app Rust puro + GPUI:
# KWin 6.8.80 virtual com zkde_screencast (stream_window por uuid via
# queryWindowInfo) + captura PipeWire + FFmpeg (VP9/Opus com áudio do sistema),
# usando uma janela weston-simple-shm como alvo.
set -euo pipefail
if [ -z "${DBUS_SESSION_BUS_ADDRESS:-}" ]; then
    exec dbus-run-session -- "$0" "$@"
fi
repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$repo_root"
probe="${1:-$repo_root/target/debug/examples/record_probe}"
[ -x "$probe" ] || cargo build --offline -q -p specrust-gpui --example record_probe
kwin_bin="${KWIN_WAYLAND_BIN:-}"
if [ -z "$kwin_bin" ]; then
    if [ -x /opt/kwin-master/bin/kwin_wayland ]; then
        kwin_bin=/opt/kwin-master/bin/kwin_wayland
    else
        kwin_bin="$(command -v kwin_wayland || true)"
    fi
fi
if [ -z "$kwin_bin" ] || [ ! -x "$kwin_bin" ]; then
    echo "gpui_window_record_probe=blocked(kwin_wayland ausente)"
    exit 0
fi
kwin_plugin_path="${KWIN_PLUGIN_PATH:-}"
if [ -z "$kwin_plugin_path" ] && [ -d /opt/kwin-master/lib/plugins ]; then
    kwin_plugin_path=/opt/kwin-master/lib/plugins
fi
for tool in pipewire pipewire-pulse wireplumber pactl ffmpeg ffprobe gdbus python3 file timeout wayland-scanner gcc pkg-config weston-simple-shm; do
    command -v "$tool" >/dev/null 2>&1 || { echo "gpui_window_record_probe=blocked(missing $tool)"; exit 0; }
done
work="$(mktemp -d "${TMPDIR:-/tmp}/gpui-winrec.XXXXXX")"
run_dir="$work/run"
mkdir -p "$run_dir" "$work/home/videos" "$work/home/.config" "$work/fakein"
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
export WAYLAND_DISPLAY=wayland-winrec XDG_SESSION_TYPE=wayland

echo "GPUI window recording probe — $(date -u +%Y-%m-%dT%H:%M:%SZ)"
echo "probe=$(sha256sum "$probe" | awk '{print $1}') kwin=$("$kwin_bin" --version 2>/dev/null | head -1)"
wayland-scanner client-header scripts/helpers/fake-input.xml "$work/fakein/fake-input-client-protocol.h"
wayland-scanner private-code scripts/helpers/fake-input.xml "$work/fakein/fake-input-protocol.c"
gcc -O2 -I"$work/fakein" -o "$work/wl_fake_click" scripts/wl_fake_click.c \
    "$work/fakein/fake-input-protocol.c" $(pkg-config --cflags --libs wayland-client)

pipewire > "$work/pipewire.log" 2>&1 & pids+=($!)
for _ in $(seq 1 40); do [ -S "$run_dir/pipewire-0" ] && break; sleep 0.2; done
[ -S "$run_dir/pipewire-0" ] || { echo "gpui_window_record_probe=failed(pipewire socket)"; exit 1; }
pipewire-pulse > "$work/pipewire-pulse.log" 2>&1 & pids+=($!)
wireplumber > "$work/wireplumber.log" 2>&1 & pids+=($!)
sleep 2
pactl load-module module-null-sink sink_name=specrust_sink sink_properties=device.description=SpecRustSink >/dev/null
sleep 0.5
pactl set-default-sink specrust_sink

run_kwin() {
    if [ -n "$kwin_plugin_path" ]; then
        QT_PLUGIN_PATH="$kwin_plugin_path" "$kwin_bin" "$@"
    else
        "$kwin_bin" "$@"
    fi
}
run_kwin --virtual --socket wayland-winrec --width 320 --height 200 \
    --scale 1.5 --output-count 2 --no-lockscreen --no-global-shortcuts \
    --no-kactivities > "$work/kwin.log" 2>&1 &
kpid=$!
pids+=("$kpid")
for _ in $(seq 1 80); do [ -S "$run_dir/wayland-winrec" ] && break; sleep 0.2; done
[ -S "$run_dir/wayland-winrec" ] || {
    echo "gpui_window_record_probe=failed(kwin socket)"; tail -20 "$work/kwin.log"; exit 1; }
sleep 2
s3_version="$(gdbus call --session --dest org.kde.KWin \
    --object-path /org/kde/KWin/ScreenShot3 \
    --method org.freedesktop.DBus.Properties.Get org.kde.KWin.ScreenShot3 Version 2>&1 || true)"
echo "screenshot3_dbus=$s3_version"
echo "$s3_version" | grep -q '<uint32 1>' || { echo "gpui_window_record_probe=failed(ScreenShot3)"; exit 1; }
weston-simple-shm > "$work/simple-shm.log" 2>&1 &
pids+=($!)
sleep 2
: > "$work/empty.rc"

# Tom de 440 Hz no sink padrão para validar áudio do sistema junto ao vídeo.
ffmpeg -hide_banner -loglevel error -re -f lavfi -i "sine=frequency=440:duration=4" \
    -filter_complex "aformat=channel_layouts=stereo" -f pulse default > "$work/tone.log" 2>&1 &
tone_pid=$!
pids+=("$tone_pid")
sleep 0.3
probe_log="$work/probe.log"
timeout 30 env SPECRUST_CONFIG="$work/empty.rc" \
    "$probe" --mode window --seconds 2.2 --output "$work/home/videos/window.webm" \
    --format webm --fps 10 --system-audio > "$probe_log" 2>&1 &
ppid=$!
pids+=("$ppid")
# O seletor interativo do KWin (queryWindowInfo) espera um clique na janela-alvo.
selected=0
for _ in $(seq 1 30); do
    if grep -q "RECORD_GPUI_EVENT started" "$probe_log" 2>/dev/null; then selected=1; break; fi
    if grep -q "RECORD_GPUI_RESULT" "$probe_log" 2>/dev/null; then break; fi
    "$work/wl_fake_click" 160 100 >/dev/null 2>&1 || true
    sleep 0.25
done
[ "$selected" = 1 ] || {
    echo "gpui_window_record_probe=failed(seleção de janela)"; cat "$probe_log"; exit 1; }
wait "$ppid"
cat "$probe_log"
grep -q "RECORD_GPUI_RESULT ok=true" "$probe_log"
video="$work/home/videos/window.webm"
[ -s "$video" ] || { echo "gpui_window_record_probe=failed(sem vídeo)"; exit 1; }
ffprobe -v error -show_entries stream=index,codec_type,codec_name,width,height,channels,sample_rate \
    -of default=nw=1 "$video" > "$work/ffprobe.txt"
cat "$work/ffprobe.txt"
grep -q '^codec_name=vp9$' "$work/ffprobe.txt"
grep -q '^codec_name=opus$' "$work/ffprobe.txt"
grep -q '^width=480$' "$work/ffprobe.txt"
grep -q '^height=300$' "$work/ffprobe.txt"
grep -q '^channels=2$' "$work/ffprobe.txt"
grep -q '^sample_rate=48000$' "$work/ffprobe.txt"
ffmpeg -hide_banner -loglevel error -i "$video" -vn -ac 1 -ar 48000 -f s16le "$work/audio.raw" -y
python3 - "$work/audio.raw" <<'PY'
import math, struct, sys
data = open(sys.argv[1], "rb").read()
n = len(data) // 2
samples = struct.unpack("<%dh" % n, data[: n * 2]) if n else ()
peak = max((abs(x) for x in samples), default=0)
rms = int(math.sqrt(sum(x * x for x in samples) / max(n, 1))) if samples else 0
print(f"window_audio_samples={n} peak={peak} rms={rms}")
if n < 1000 or peak < 1000 or rms < 100:
    print("gpui_window_record_probe=failed(audio silencioso)")
    sys.exit(1)
PY
echo "window_recording=ok video=window.webm VP9+Opus 480x300"
echo "gpui_window_record_probe=ok"
