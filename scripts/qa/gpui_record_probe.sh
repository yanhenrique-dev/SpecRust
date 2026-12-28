#!/usr/bin/env bash
# E2E da gravação do app Rust puro + GPUI em KWin 6.8.80 virtual com
# ScreenShot3 real (2 saídas, DPR 1.5), PipeWire/PulseAudio virtual e FFmpeg:
# vídeo VP9/WebM + áudio do sistema (sink nulo, tom 440 Hz) e microfone
# (source pipe, tom 880 Hz), validados por ffprobe e RMS do áudio decodificado.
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
    echo "gpui_record_probe=blocked(kwin_wayland ausente)"
    exit 0
fi
kwin_plugin_path="${KWIN_PLUGIN_PATH:-}"
if [ -z "$kwin_plugin_path" ] && [ -d /opt/kwin-master/lib/plugins ]; then
    kwin_plugin_path=/opt/kwin-master/lib/plugins
fi
for tool in pipewire pipewire-pulse wireplumber pactl ffmpeg ffprobe gdbus python3 file timeout; do
    command -v "$tool" >/dev/null 2>&1 || { echo "gpui_record_probe=blocked(missing $tool)"; exit 0; }
done
work="$(mktemp -d "${TMPDIR:-/tmp}/gpui-rec.XXXXXX")"
run_dir="$work/run"
mkdir -p "$run_dir" "$work/home/videos" "$work/home/.config"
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
export WAYLAND_DISPLAY=wayland-rec XDG_SESSION_TYPE=wayland

echo "GPUI recording probe — $(date -u +%Y-%m-%dT%H:%M:%SZ)"
echo "probe=$(sha256sum "$probe" | awk '{print $1}') kwin=$("$kwin_bin" --version 2>/dev/null | head -1)"

pipewire > "$work/pipewire.log" 2>&1 & pids+=($!)
for _ in $(seq 1 40); do [ -S "$run_dir/pipewire-0" ] && break; sleep 0.2; done
[ -S "$run_dir/pipewire-0" ] || { echo "gpui_record_probe=failed(pipewire socket)"; exit 1; }
pipewire-pulse > "$work/pipewire-pulse.log" 2>&1 & pids+=($!)
wireplumber > "$work/wireplumber.log" 2>&1 & pids+=($!)
sleep 2
pactl load-module module-null-sink sink_name=specrust_sink sink_properties=device.description=SpecRustSink >/dev/null
mkfifo "$work/mic.fifo"
pactl load-module module-pipe-source source_name=specrust_mic file="$work/mic.fifo" \
    format=s16le rate=48000 channels=2 >/dev/null
cat > "$work/mic_writer.py" <<'PYW'
import math, struct, sys, time
f = open(sys.argv[1], "wb", buffering=0)
i = 0
while True:
    buf = bytearray()
    for _ in range(4800):
        v = int(12000 * math.sin(2 * math.pi * 880 * i / 48000))
        i += 1
        buf += struct.pack("<hh", v, v)
    f.write(buf)
    time.sleep(0.1)
PYW
python3 "$work/mic_writer.py" "$work/mic.fifo" > "$work/mic_writer.log" 2>&1 & pids+=($!)
sleep 0.8
pactl set-default-sink specrust_sink
pactl set-default-source specrust_mic
sleep 0.5
[ "$(pactl get-default-sink)" = "specrust_sink" ] || { echo "gpui_record_probe=failed(default sink)"; exit 1; }
[ "$(pactl get-default-source)" = "specrust_mic" ] || { echo "gpui_record_probe=failed(default source)"; exit 1; }
echo "audio_sink=$(pactl get-default-sink) audio_source=$(pactl get-default-source)"

run_kwin() {
    if [ -n "$kwin_plugin_path" ]; then
        QT_PLUGIN_PATH="$kwin_plugin_path" "$kwin_bin" "$@"
    else
        "$kwin_bin" "$@"
    fi
}
start_kwin() {
    run_kwin --virtual --socket wayland-rec --width 320 --height 200 \
        --scale 1.5 --output-count 2 --no-lockscreen --no-global-shortcuts \
        --no-kactivities > "$work/kwin.log" 2>&1 &
    kpid=$!
    pids+=("$kpid")
    for _ in $(seq 1 80); do [ -S "$run_dir/wayland-rec" ] && break; sleep 0.2; done
    [ -S "$run_dir/wayland-rec" ] || {
        echo "gpui_record_probe=failed(kwin socket)"; tail -20 "$work/kwin.log"; exit 1; }
    sleep 2
}
stop_kwin() {
    pkill -P "$kpid" 2>/dev/null || true
    kill "$kpid" 2>/dev/null || true
    wait "$kpid" 2>/dev/null || true
    rm -f "$run_dir/wayland-rec" "$run_dir/wayland-rec.lock"
    sleep 0.5
}
start_kwin
stop_kwin
[ -f "$HOME/.config/kwinoutputconfig.json" ] || { echo "gpui_record_probe=failed(kwinoutputconfig)"; exit 1; }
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
echo "$s3_version" | grep -q '<uint32 1>' || { echo "gpui_record_probe=failed(ScreenShot3)"; exit 1; }
: > "$work/empty.rc"

check_audio() {
    local raw="$1" label="$2" kind="$3"
    python3 - "$raw" "$label" "$kind" <<'PY'
import math, struct, sys
path, label, kind = sys.argv[1], sys.argv[2], sys.argv[3]
data = open(path, "rb").read()
n = len(data) // 2
samples = struct.unpack("<%dh" % n, data[: n * 2]) if n else ()
peak = max((abs(x) for x in samples), default=0)
rms = int(math.sqrt(sum(x * x for x in samples) / max(n, 1))) if samples else 0
print(f"{label}_audio_samples={n} peak={peak} rms={rms}")
min_rms = 5000 if kind == "mic" else 100
if n < 1000 or peak < 1000 or rms < min_rms:
    print(f"gpui_record_probe=failed({label} audio silencioso)")
    sys.exit(1)
PY
}

# 1) WebM VP9 + Opus com áudio do sistema (tom 440 Hz no sink nulo).
ffmpeg -hide_banner -loglevel error -re -f lavfi -i "sine=frequency=440:duration=2.5" \
    -filter_complex "aformat=channel_layouts=stereo" -f pulse default > "$work/tone.log" 2>&1 &
sleep 0.3
vc=$(timeout 40 env SPECRUST_CONFIG="$work/empty.rc" \
    "$probe" --seconds 2.2 --output "$work/home/videos/sys.webm" --format webm \
    --fps 8 --system-audio 2>&1)
echo "$vc"
echo "$vc" | grep -q "RECORD_GPUI_RESULT ok=true"
file -b "$work/home/videos/sys.webm" | grep -qi "webm\|matroska\|EBML" || file -b "$work/home/videos/sys.webm"
ffprobe -v error -show_entries stream=index,codec_type,codec_name,width,height,channels,sample_rate \
    -of default=nw=1 "$work/home/videos/sys.webm" > "$work/ffprobe-sys.txt"
cat "$work/ffprobe-sys.txt"
grep -q '^codec_name=vp9$' "$work/ffprobe-sys.txt"
grep -q '^codec_name=opus$' "$work/ffprobe-sys.txt"
grep -q '^channels=2$' "$work/ffprobe-sys.txt"
grep -q '^sample_rate=48000$' "$work/ffprobe-sys.txt"
ffmpeg -hide_banner -loglevel error -i "$work/home/videos/sys.webm" -vn -ac 1 -ar 48000 -f s16le "$work/sys.raw" -y
check_audio "$work/sys.raw" sys system
echo "system_audio_recording=ok video=sys.webm model=VP9+Opus"

# 2) WebM VP9 + Opus com microfone (tom 880 Hz no source pipe).
vc=$(timeout 40 env SPECRUST_CONFIG="$work/empty.rc" \
    "$probe" --seconds 2.0 --output "$work/home/videos/mic.webm" --format webm \
    --fps 8 --microphone 2>&1) || { echo "$vc"; echo "gpui_record_probe=failed(mic record)"; exit 1; }
echo "$vc"
echo "$vc" | grep -q "RECORD_GPUI_RESULT ok=true"
ffprobe -v error -show_entries stream=index,codec_type,codec_name,width,height,channels,sample_rate \
    -of default=nw=1 "$work/home/videos/mic.webm" > "$work/ffprobe-mic.txt"
cat "$work/ffprobe-mic.txt"
grep -q '^codec_name=vp9$' "$work/ffprobe-mic.txt"
grep -q '^codec_name=opus$' "$work/ffprobe-mic.txt"
ffmpeg -hide_banner -loglevel error -i "$work/home/videos/mic.webm" -vn -ac 1 -ar 48000 -f s16le "$work/mic.raw" -y
check_audio "$work/mic.raw" mic mic
echo "microphone_recording=ok video=mic.webm model=VP9+Opus"

# 3) Formato alternativo curto sem áudio: MP4 H264 e GIF.
vc=$(timeout 40 env SPECRUST_CONFIG="$work/empty.rc" \
    "$probe" --seconds 1.0 --output "$work/home/videos/clip.mp4" --format mp4 \
    --fps 8 2>&1) || { echo "$vc"; echo "gpui_record_probe=failed(mp4)"; exit 1; }
echo "$vc"
echo "$vc" | grep -q "RECORD_GPUI_RESULT ok=true"
ffprobe -v error -show_entries stream=codec_name,width,height -of default=nw=1 \
    "$work/home/videos/clip.mp4" > "$work/ffprobe-mp4.txt"
cat "$work/ffprobe-mp4.txt"
grep -q '^codec_name=h264$' "$work/ffprobe-mp4.txt"
vc=$(timeout 40 env SPECRUST_CONFIG="$work/empty.rc" \
    "$probe" --seconds 1.0 --output "$work/home/videos/clip.gif" --format gif \
    --fps 8 2>&1) || { echo "$vc"; echo "gpui_record_probe=failed(gif)"; exit 1; }
echo "$vc"
echo "$vc" | grep -q "RECORD_GPUI_RESULT ok=true"
file -b "$work/home/videos/clip.gif" | grep -q "GIF image data"
echo "formats_mp4_gif=ok"

# 4) Gravação de região (recorte 100,50 200x120 do workspace 960x300).
vc=$(timeout 40 env SPECRUST_CONFIG="$work/empty.rc" \
    "$probe" --seconds 1.0 --output "$work/home/videos/region.webm" --format webm \
    --fps 8 --region 100,50,200,120 2>&1) || { echo "$vc"; echo "gpui_record_probe=failed(region)"; exit 1; }
echo "$vc"
echo "$vc" | grep -q "RECORD_GPUI_RESULT ok=true"
ffprobe -v error -show_entries stream=codec_name,width,height -of default=nw=1 \
    "$work/home/videos/region.webm" > "$work/ffprobe-region.txt"
cat "$work/ffprobe-region.txt"
grep -q '^codec_name=vp9$' "$work/ffprobe-region.txt"
grep -q '^width=200$' "$work/ffprobe-region.txt"
grep -q '^height=120$' "$work/ffprobe-region.txt"
echo "region_recording=ok video=region.webm 200x120"
echo "gpui_record_probe=ok"
