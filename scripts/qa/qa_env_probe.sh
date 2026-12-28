#!/usr/bin/env bash
# QA virtual de desktop (Wayland + X11) com:
#  - Wayland/KWin 6.8.80+ (ScreenShot3 real) com 2 saídas Virtual-0/Virtual-1,
#    DPR fracionário 1.5 por saída e overlay de região multi-tela;
#  - Áudio real via PipeWire: sink virtual (system audio) e source virtual
#    (microfone), gravando WebM VP9+Opus e validando o sinal de áudio;
#  - X11/Xorg dummy com 2 monitores RandR (LEFT/RIGHT), DPR fracionário 1.5
#    via QT_SCALE_FACTOR, captura e overlay de região multi-monitor.
# Requer o ambiente preparado por scripts/qa/qa_env_setup.sh (ou KWin com
# ScreenShot3 em KWIN_WAYLAND_BIN/KWIN_PLUGIN_PATH).
set -euo pipefail
if [ -z "${DBUS_SESSION_BUS_ADDRESS:-}" ]; then
    exec dbus-run-session -- "$0" "$@"
fi
repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$repo_root"
bin="${1:-$repo_root/target/debug/specrust}"
[ -x "$bin" ] || { echo "qa_env_probe=failed(binary ausente: $bin)"; exit 1; }
kwin_bin="${KWIN_WAYLAND_BIN:-}"
if [ -z "$kwin_bin" ]; then
    if [ -x /opt/kwin-master/bin/kwin_wayland ]; then
        kwin_bin=/opt/kwin-master/bin/kwin_wayland
    else
        kwin_bin="$(command -v kwin_wayland || true)"
    fi
fi
[ -n "$kwin_bin" ] && [ -x "$kwin_bin" ] || { echo "qa_env_probe=blocked(kwin_wayland ausente; rode scripts/qa/qa_env_setup.sh)"; exit 1; }
kwin_plugin_path="${KWIN_PLUGIN_PATH:-}"
if [ -z "$kwin_plugin_path" ] && [ -d /opt/kwin-master/lib/plugins ]; then
    kwin_plugin_path=/opt/kwin-master/lib/plugins
fi
for tool in pipewire pipewire-pulse wireplumber pactl python3 ffmpeg ffprobe gdbus wayland-scanner gcc pkg-config file timeout xrandr Xorg xwd; do
    command -v "$tool" >/dev/null 2>&1 || { echo "qa_env_probe=blocked(missing $tool)"; exit 1; }
done

mkdir -p "$repo_root/target/tmp"
orig_home="${HOME:-/root}"
orig_cargo_home="${CARGO_HOME:-$orig_home/.cargo}"
orig_rustup_home="${RUSTUP_HOME:-$orig_home/.rustup}"
work="$(mktemp -d "$repo_root/target/tmp/qa-env.XXXXXX")"
run_dir="$work/run"
mkdir -p "$run_dir" "$work/home/shots" "$work/home/videos-sys" "$work/home/videos-mic" \
    "$work/home/share/knotifications6" "$work/fakein"
chmod 700 "$run_dir"
cp packaging/desktop/specrust.notifyrc "$work/home/share/knotifications6/specrust.notifyrc"
wayland-scanner client-header scripts/helpers/fake-input.xml "$work/fakein/fake-input-client-protocol.h"
wayland-scanner private-code scripts/helpers/fake-input.xml "$work/fakein/fake-input-protocol.c"
gcc -O2 -I"$work/fakein" -o "$work/fakein/wl_fake_click" scripts/wl_fake_click.c \
    "$work/fakein/fake-input-protocol.c" $(pkg-config --cflags --libs wayland-client)

pids=()
cleanup() {
    for pid in "${pids[@]:-}"; do
        [ -n "${pid:-}" ] && kill "$pid" 2>/dev/null || true
    done
    wait 2>/dev/null || true
    if [ "${QA_KEEP_WORK:-0}" = "1" ]; then
        echo "qa_env_work=$work"
    else
        rm -rf "$work"
    fi
}
trap cleanup EXIT INT TERM
export XDG_RUNTIME_DIR="$run_dir" HOME="$work/home" LC_ALL=C LANG=C
export XDG_DATA_DIRS="$work/home/share:${XDG_DATA_DIRS:-/usr/share}"
export XDG_CURRENT_DESKTOP=KDE KDE_SESSION_VERSION=6
: > "$work/empty.rc"
cat > "$work/region.rc" <<RC
[General]
autoSaveImage=true
[ImageSave]
imageSaveLocation=file://$work/home/shots
RC
cat > "$work/rec-sys.rc" <<RC
[General]
autoSaveImage=true
[GuiConfig]
videoRecordSystemAudio=true
videoRecordMicrophone=false
[VideoSave]
videoSaveLocation=file://$work/home/videos-sys
videoFilenameTemplate=QASys_<yyyy><MM><dd>_<HH><mm><ss>
RC
cat > "$work/rec-mic.rc" <<RC
[General]
autoSaveImage=true
[GuiConfig]
videoRecordSystemAudio=false
videoRecordMicrophone=true
[VideoSave]
videoSaveLocation=file://$work/home/videos-mic
videoFilenameTemplate=QAMic_<yyyy><MM><dd>_<HH><mm><ss>
RC

echo "QA env probe — $(date -u +%Y-%m-%dT%H:%M:%SZ)"
echo "binary=$(sha256sum "$bin" | awk '{print $1}') kwin=$( "$kwin_bin" --version 2>/dev/null | head -1) kwin_bin=$kwin_bin"
echo "pipewire=$(pipewire --version 2>/dev/null | head -1) xorg=$(Xorg -version 2>&1 | grep -m1 'X.Org X Server' || true)"

# Aviso: KWin master precisa do diretório de plugins da instalação /opt.
kwin_env=()
if [ -n "$kwin_plugin_path" ]; then
    kwin_env=(env "QT_PLUGIN_PATH=$kwin_plugin_path")
fi

echo
echo "## 1) Áudio real PipeWire: sink virtual (system audio) + source virtual (microfone)"
pipewire > "$work/pipewire.log" 2>&1 & pids+=($!)
for _ in $(seq 1 40); do [ -S "$run_dir/pipewire-0" ] && break; sleep 0.2; done
[ -S "$run_dir/pipewire-0" ] || { echo "qa_env_probe=failed(pipewire socket)"; exit 1; }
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
default_sink="$(pactl get-default-sink 2>/dev/null || true)"
default_source="$(pactl get-default-source 2>/dev/null || true)"
echo "pipewire_default_sink=$default_sink pipewire_default_source=$default_source"
[ "$default_sink" = "specrust_sink" ] && [ "$default_source" = "specrust_mic" ] || {
    echo "qa_env_probe=failed(default audio devices)"; exit 1; }
pactl list short sinks | grep -q 'specrust_sink'
pactl list short sources | grep -q 'specrust_mic'
echo "virtual_sink=specrust_sink virtual_source=specrust_mic tone_mic=880Hz tone_system=440Hz"

echo
echo "## 2) Wayland KWin ScreenShot3 real + 2 saídas + DPR fracionário 1.5"
export WAYLAND_DISPLAY=wayland-qa XDG_SESSION_TYPE=wayland QT_QPA_PLATFORM=wayland QT_FORCE_STDERR_LOGGING=1
export SPECRUST_MAIN_NO_KGLOBALACCEL=1
start_kwin() {
    "${kwin_env[@]}" "$kwin_bin" --virtual --socket wayland-qa --width 320 --height 200 \
        --scale 1.5 --output-count 2 --no-lockscreen --no-global-shortcuts \
        --no-kactivities > "$work/kwin.log" 2>&1 &
    kpid=$!
    pids+=("$kpid")
    for _ in $(seq 1 60); do [ -S "$run_dir/wayland-qa" ] && break; sleep 0.2; done
    [ -S "$run_dir/wayland-qa" ] || { echo "qa_env_probe=failed(kwin socket)"; tail -20 "$work/kwin.log"; exit 1; }
    sleep 2
}
stop_kwin() {
    kill "$kpid" 2>/dev/null || true
    wait "$kpid" 2>/dev/null || true
    rm -f "$run_dir/wayland-qa" "$run_dir/wayland-qa.lock"
    sleep 0.5
}
start_kwin
stop_kwin
[ -f "$HOME/.config/kwinoutputconfig.json" ] || { echo "qa_env_probe=failed(kwinoutputconfig)"; exit 1; }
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
if command -v wayland-info >/dev/null 2>&1; then
    wayland-info 2>/dev/null | grep -E "name: 'Virtual|logical_x|logical_width" | head -8 | tee "$work/wayland-info.txt"
    grep -q "logical_width: 320" "$work/wayland-info.txt"
    grep -q "logical_width: 480" "$work/wayland-info.txt" && { echo "qa_env_probe=failed(logical width 480 com scale 1.5)"; exit 1; }
fi
s3_version="$(gdbus call --session --dest org.kde.KWin --object-path /org/kde/KWin/ScreenShot3 \
    --method org.freedesktop.DBus.Properties.Get org.kde.KWin.ScreenShot3 Version 2>&1 || true)"
echo "screenshot3_dbus=$s3_version"
echo "$s3_version" | grep -q '<uint32 1>' || { echo "qa_env_probe=failed(ScreenShot3 ausente)"; exit 1; }
echo "kwin_screenshot3=ok outputs=2 scale=1.5 logical=320x200 each"

# Backend crate ao vivo (ScreenShot3): Workspace/Area/ActiveScreen.
CARGO_HOME="$orig_cargo_home" RUSTUP_HOME="$orig_rustup_home" \
    cargo build --locked -q -p specrust-capture-kwin --example kwin_capture_probe
probe_out="$(timeout 25 target/debug/examples/kwin_capture_probe 2>&1)"
echo "$probe_out" | grep -E "^(backend|area|active_screen)" || true
echo "$probe_out" | grep -q "backend=kwin-screenshot3 version=ScreenShot3"
echo "$probe_out" | grep -q "area=64x64 width=96 height=96 stride=384 format=4 scale=1.5"
echo "$probe_out" | grep -q 'active_screen width=480 height=300 stride=1920 format=4 scale=1.5 screen=Some("Virtual-0")'

# Captura fullscreen composta (960x300 = 2 * 480x300 nativos, DPR 1.5).
SPECRUST_CONFIG="$work/empty.rc" timeout 25 "$bin" --background -f -o "$work/home/shots/ws.png" > "$work/ws.log" 2>&1
grep -E "SPECRUST_MAIN_PLATFORM|SPECRUST_MAIN_CAPTURE_RESULT" "$work/ws.log" || true
grep -q "platform=ImagePlatformKWin .*kwin_backend=ScreenShot3 screens=2 screen_names=Virtual-0,Virtual-1" "$work/ws.log"
grep -q "SPECRUST_MAIN_CAPTURE_RESULT backend=kwin ok=true width=960 height=300 scale=1.5 logical=0,0 sub_geometries=0,0,320,200,1.5;320,0,320,200,1.5" "$work/ws.log"
file -b "$work/home/shots/ws.png" | grep -q "960 x 300"
echo "wayland_workspace_scale15=$(file -b "$work/home/shots/ws.png")"

# Tela atual (Virtual-0) em DPR fracionário.
SPECRUST_CONFIG="$work/empty.rc" timeout 25 "$bin" --background -m -o "$work/home/shots/current.png" > "$work/cur.log" 2>&1
grep -E "SPECRUST_MAIN_CAPTURE_RESULT" "$work/cur.log" || true
grep -q "SPECRUST_MAIN_CAPTURE_RESULT backend=kwin ok=true width=480 height=300 scale=1.5 logical=0,0 .*screen=Virtual-0" "$work/cur.log"
file -b "$work/home/shots/current.png" | grep -q "480 x 300"
echo "wayland_current_screen=$(file -b "$work/home/shots/current.png")"

# AllScreensScaled (--scaled): canvas lógico 640x200, DPR 1.
SPECRUST_CONFIG="$work/empty.rc" timeout 25 "$bin" --background -f --scaled -o "$work/home/shots/scaled.png" > "$work/scaled.log" 2>&1
grep -E "SPECRUST_MAIN_CMD|SPECRUST_MAIN_CAPTURE_RESULT" "$work/scaled.log" || true
grep -q "SPECRUST_MAIN_CMD capture grab_mode=AllScreensScaled" "$work/scaled.log"
grep -q "SPECRUST_MAIN_CAPTURE_RESULT backend=kwin ok=true width=640 height=200 scale=1 logical=0,0 sub_geometries=0,0,320,200,1;320,0,320,200,1" "$work/scaled.log"
file -b "$work/home/shots/scaled.png" | grep -q "640 x 200"
echo "wayland_scaled=$(file -b "$work/home/shots/scaled.png")"

# Overlay de região em 2 telas com DPR fracionário: 120x80 lógicos -> 180x120 px.
rm -f "$work/home/shots"/Screenshot_*.png
SPECRUST_CONFIG="$work/region.rc" SPECRUST_REGION_FAKE_RECT=10,20,120,80 \
    SPECRUST_MAIN_PROBE_TIMEOUT_MS=8000 timeout 25 "$bin" --new-instance -r > "$work/region.log" 2>&1 || {
    echo "qa_env_probe=failed(wayland region exit)"; tail -25 "$work/region.log"; exit 1; }
grep -E "SPECRUST_MAIN_REGION|CAPTURE_EVENT accepted|SPECRUST_MAIN_CAPTURE_RESULT" "$work/region.log" || true
grep -q "SPECRUST_MAIN_REGION overlay shown 960 x 300 scale= 1.5 sub_geometries= 0,0,320,200,1.5;320,0,320,200,1.5 .*overlays= 2 screens= 2 image_rect= QRectF(0,0 640x200)" "$work/region.log"
grep -q "CAPTURE_EVENT accepted rect=10,20 120x80 cropped=true" "$work/region.log"
region_png="$(find "$work/home/shots" -name 'Screenshot_*.png' | head -1 || true)"
[ -n "$region_png" ] || { echo "qa_env_probe=failed(wayland region sem PNG)"; exit 1; }
file -b "$region_png" | grep -q "180 x 120"
echo "wayland_region_overlay=$(basename "$region_png") $(file -b "$region_png")"

# Gravação real (Screen) com system audio via PipeWire, em 2 saídas DPR 1.5.
record_wayland() {
    local cfg="$1" videos_dir="$2" tone="$3" label="$4"
    rm -f "$videos_dir"/*.webm 2>/dev/null || true
    SPECRUST_CONFIG="$work/empty.rc" SPECRUST_MAIN_PROBE_TIMEOUT_MS=30000 \
        "$bin" --new-instance -l > "$work/win-$label.log" 2>&1 & local wid=$!
    pids+=("$wid")
    for _ in $(seq 1 300); do
        grep -q "SPECRUST_MAIN_DIALOG frame=1" "$work/win-$label.log" && break
        sleep 0.1
    done
    grep -q "SPECRUST_MAIN_DIALOG frame=1" "$work/win-$label.log" || {
        echo "qa_env_probe=failed($label dialog not mapped)"; exit 1; }
    sleep 0.3
    SPECRUST_CONFIG="$cfg" SPECRUST_MAIN_PROBE_TIMEOUT_MS=30000 \
        "$bin" --dbus > "$work/rec-$label.log" 2>&1 & local spid=$!
    pids+=("$spid")
    for _ in $(seq 1 150); do
        grep -q "SPECRUST_MAIN_READY primary=true" "$work/rec-$label.log" && break
        sleep 0.1
    done
    gdbus call --session --dest org.specrust.SpecRust --object-path / \
        --method org.specrust.SpecRust.RecordScreen 0 >/dev/null 2>&1
    for _ in $(seq 1 120); do
        grep -q "SPECRUST_MAIN_CMD start_recording" "$work/rec-$label.log" && break
        sleep 0.1
    done
    # O clique sintético confirma o seletor interativo do KWin
    # (queryWindowInfo); repete até a gravação entrar de fato em Recording
    # (sob carga o seletor pode demorar a aparecer).
    sleep 0.4
    for _ in $(seq 1 5); do
        "$work/fakein/wl_fake_click" 160 100 >/dev/null 2>&1 || true
        for _ in $(seq 1 30); do
            grep -q "RECORDING_EVENT recording started" "$work/rec-$label.log" && break 2
            sleep 0.2
        done
    done
    grep -q "RECORDING_EVENT recording started" "$work/rec-$label.log" || {
        echo "qa_env_probe=failed($label recording not started)"; tail -20 "$work/rec-$label.log"; exit 1; }
    if [ "$tone" = "system" ]; then
        ffmpeg -hide_banner -loglevel error -re -f lavfi -i "sine=frequency=440:duration=3" \
            -filter_complex "aformat=channel_layouts=stereo" -f pulse default > "$work/tone.log" 2>&1
        sleep 0.4
    else
        sleep 2.2
    fi
    timeout 6 "$bin" -l > "$work/finish-$label.log" 2>&1 || true
    local saved=0
    for _ in $(seq 1 120); do
        if grep -q "RECORDING_EVENT saved+exported" "$work/rec-$label.log"; then saved=1; break; fi
        sleep 0.25
    done
    [ "$saved" = 1 ] || { echo "qa_env_probe=failed($label não salvou)"; tail -30 "$work/rec-$label.log"; exit 1; }
    grep -E "SPECRUST_MAIN_CMD start_recording|RECORDING_EVENT saved" "$work/rec-$label.log" | grep -v "minimize" | tail -3 || true
    kill "$wid" "$spid" 2>/dev/null || true
    wait "$wid" "$spid" 2>/dev/null || true
    local video
    video="$(find "$videos_dir" -type f -name '*.webm' | head -1 || true)"
    [ -n "$video" ] || { echo "qa_env_probe=failed($label sem vídeo)"; exit 1; }
    ffprobe -v error -show_entries stream=index,codec_type,codec_name,width,height,channels,sample_rate \
        -of default=nw=1 "$video" > "$work/ffprobe-$label.txt"
    cat "$work/ffprobe-$label.txt"
    grep -q '^codec_name=vp9$' "$work/ffprobe-$label.txt"
    grep -q '^codec_name=opus$' "$work/ffprobe-$label.txt"
    grep -q '^channels=2$' "$work/ffprobe-$label.txt"
    grep -q '^sample_rate=48000$' "$work/ffprobe-$label.txt"
    ffmpeg -hide_banner -loglevel error -i "$video" -vn -ac 1 -ar 48000 -f s16le "$work/audio-$label.raw" -y
    python3 - "$work/audio-$label.raw" "$label" "$tone" <<'PY'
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
    print(f"qa_env_probe=failed({label} audio silencioso)")
    sys.exit(1)
PY
    echo "wayland_recording_${label}=ok video=$(basename "$video") $(file -b "$video" | cut -d, -f1)"
}
record_wayland "$work/rec-sys.rc" "$work/home/videos-sys" system sys
echo "qa_env_audio_system=ok"
record_wayland "$work/rec-mic.rc" "$work/home/videos-mic" mic mic
echo "qa_env_audio_microphone=ok"

# Libera KWin/áudio antes do X11.
stop_kwin
for pid in "${pids[@]}"; do kill "$pid" 2>/dev/null || true; done
wait 2>/dev/null || true
pids=()

echo
echo "## 3) X11 Xorg dummy 2 monitores RandR + DPR fracionário 1.5"
xdisplay=""
for n in $(seq 90 99); do
    if [ ! -e "/tmp/.X11-unix/X$n" ]; then xdisplay=":$n"; break; fi
done
[ -n "$xdisplay" ] || { echo "qa_env_probe=failed(sem display X livre)"; exit 1; }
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
    > "$work/xorg.stdout" 2>&1 & xpid=$!
pids+=("$xpid")
for _ in $(seq 1 100); do [ -S "/tmp/.X11-unix/X${xdisplay#:}" ] && break; sleep 0.1; done
[ -S "/tmp/.X11-unix/X${xdisplay#:}" ] || { echo "qa_env_probe=failed(Xorg)"; tail -20 "$work/xorg.log"; exit 1; }
xout="$(DISPLAY="$xdisplay" xrandr --query 2>/dev/null | awk '/ connected/{print $1; exit}')"
[ -n "$xout" ] || xout="DUMMY0"
DISPLAY="$xdisplay" xrandr --setmonitor LEFT 400/106x600/159+0+0 "$xout" >/dev/null 2>&1 || true
DISPLAY="$xdisplay" xrandr --setmonitor RIGHT 400/106x600/159+400+0 none >/dev/null 2>&1 || true
xmon="$(DISPLAY="$xdisplay" xrandr --listmonitors 2>/dev/null)"
echo "$xmon" | grep -E "Monitors:|LEFT|RIGHT" || true
echo "$xmon" | grep -q "Monitors: 2" || { echo "qa_env_probe=failed(X11 monitores)"; exit 1; }
unset WAYLAND_DISPLAY XDG_SESSION_TYPE
export DISPLAY="$xdisplay" XDG_SESSION_TYPE=x11 QT_QPA_PLATFORM=xcb QT_SCALE_FACTOR=1.5
export SPECRUST_IMAGE_PLATFORM=ImagePlatformXcb SPECRUST_MAIN_NO_KGLOBALACCEL=1
SPECRUST_CONFIG="$work/empty.rc" timeout 25 "$bin" --background -f -o "$work/home/shots/x11-full.png" > "$work/x11-full.log" 2>&1
grep -E "SPECRUST_MAIN_PLATFORM|SPECRUST_MAIN_CAPTURE_RESULT" "$work/x11-full.log" || true
grep -q "platform=ImagePlatformXcb wayland=false x11=true .*screens=2 screen_names=LEFT,RIGHT" "$work/x11-full.log"
grep -q "SPECRUST_MAIN_CAPTURE_RESULT backend=xcb ok=true width=800 height=600 scale=1.5" "$work/x11-full.log"
file -b "$work/home/shots/x11-full.png" | grep -q "800 x 600"
echo "x11_workspace_scale15=$(file -b "$work/home/shots/x11-full.png")"
rm -f "$work/home/shots"/Screenshot_*.png
SPECRUST_CONFIG="$work/region.rc" SPECRUST_REGION_FAKE_RECT=10,20,120,80 \
    SPECRUST_MAIN_PROBE_TIMEOUT_MS=8000 timeout 25 "$bin" --new-instance -r > "$work/x11-region.log" 2>&1 || {
    echo "qa_env_probe=failed(x11 region exit)"; tail -25 "$work/x11-region.log"; exit 1; }
grep -E "SPECRUST_MAIN_REGION|CAPTURE_EVENT accepted|SPECRUST_MAIN_CAPTURE_RESULT" "$work/x11-region.log" || true
grep -q "SPECRUST_MAIN_REGION overlay shown 800 x 600 scale= 1.5 .*overlays= 2 screens= 2 image_rect= QRectF(0,0 533.333x400)" "$work/x11-region.log"
grep -q "CAPTURE_EVENT accepted rect=10,20 120x80 cropped=true" "$work/x11-region.log"
x11_png="$(find "$work/home/shots" -name 'Screenshot_*.png' | head -1 || true)"
[ -n "$x11_png" ] || { echo "qa_env_probe=failed(x11 region sem PNG)"; exit 1; }
file -b "$x11_png" | grep -q "180 x 120"
echo "x11_region_overlay=$(basename "$x11_png") $(file -b "$x11_png")"
echo "qa_env_x11=ok"

echo
echo "qa_env_probe=ok"
