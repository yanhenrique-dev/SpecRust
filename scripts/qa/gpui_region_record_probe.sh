#!/usr/bin/env bash
# E2E da gravação de região pelo overlay (estilo Spectacle) no app GPUI:
#  - KWin 6.8.80 virtual, 1 saída, DPR 1.5 (viewport lógico 320x200);
#  - modo gravação mostra a barra finalizadora com "Gravar" (sem ferramentas
#    de anotação) e o botão inicia a gravação;
#  - durante a gravação a janela principal fica oculta (captura da tela igual
#    ao fundo estático) e o FFmpeg gera WebM VP9 200x120;
#  - a segunda instância via D-Bus (ou atalho/bandeja) finaliza a gravação,
#    salva o arquivo e reabre a janela principal.
set -euo pipefail
if [ -z "${DBUS_SESSION_BUS_ADDRESS:-}" ]; then
    exec dbus-run-session -- "$0" "$@"
fi
repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$repo_root"
bin="${1:-$repo_root/target/debug/specrust-gpui}"
[ -x "$bin" ] || RUSTC_WRAPPER= cargo build --offline -q -p specrust-gpui --bin specrust-gpui
kwin_bin="${KWIN_WAYLAND_BIN:-}"
if [ -z "$kwin_bin" ]; then
    if [ -x /opt/kwin-master/bin/kwin_wayland ]; then
        kwin_bin=/opt/kwin-master/bin/kwin_wayland
    else
        kwin_bin="$(command -v kwin_wayland || true)"
    fi
fi
if [ -z "$kwin_bin" ] || [ ! -x "$kwin_bin" ]; then
    echo "gpui_region_record_probe=blocked(kwin_wayland ausente)"
    exit 0
fi
kwin_plugin_path="${KWIN_PLUGIN_PATH:-}"
if [ -z "$kwin_plugin_path" ] && [ -d /opt/kwin-master/lib/plugins ]; then
    kwin_plugin_path=/opt/kwin-master/lib/plugins
fi
for tool in wayland-scanner gcc pkg-config python3 ffmpeg ffprobe file timeout; do
    command -v "$tool" >/dev/null 2>&1 || {
        echo "gpui_region_record_probe=blocked(missing $tool)"
        exit 0
    }
done
work="$(mktemp -d "${TMPDIR:-/tmp}/gpui-region-rec.XXXXXX")"
run_dir="$work/run"
mkdir -p "$run_dir"
chmod 700 "$run_dir"
pids=()
kpid=""
cleanup() {
    for pid in "${pids[@]:-}"; do
        [ -n "${pid:-}" ] && pkill -P "$pid" 2>/dev/null || true
        [ -n "${pid:-}" ] && kill "$pid" 2>/dev/null || true
    done
    wait 2>/dev/null || true
    rm -rf "$work"
}
trap cleanup EXIT INT TERM
export XDG_RUNTIME_DIR="$run_dir" LC_ALL=C LANG=C
export XDG_CURRENT_DESKTOP=KDE KDE_SESSION_VERSION=6 XDG_SESSION_TYPE=wayland
export SPECRUST_MAIN_NO_KGLOBALACCEL=1
echo "GPUI region recording probe — $(date -u +%Y-%m-%dT%H:%M:%SZ)"
echo "binary=$(sha256sum "$bin" | awk '{print $1}') kwin=$("$kwin_bin" --version 2>/dev/null | head -1)"
wayland-scanner client-header scripts/helpers/fake-input.xml "$work/fake-input-client-protocol.h"
wayland-scanner private-code scripts/helpers/fake-input.xml "$work/fake-input-protocol.c"
gcc -O2 -I"$work" -o "$work/wl_fake_input" scripts/wl_fake_input.c \
    "$work/fake-input-protocol.c" $(pkg-config --cflags --libs wayland-client)
run_kwin() {
    if [ -n "$kwin_plugin_path" ]; then
        QT_PLUGIN_PATH="$kwin_plugin_path" "$kwin_bin" "$@"
    else
        "$kwin_bin" "$@"
    fi
}
start_kwin() {
    local home="$1" socket="$2"
    export HOME="$home"
    mkdir -p "$home/.config"
    export WAYLAND_DISPLAY="$socket"
    run_kwin --virtual --socket "$socket" --width 320 --height 200 \
        --scale 1.5 --output-count 1 --no-lockscreen \
        --no-global-shortcuts --no-kactivities > "$work/kwin.log" 2>&1 &
    kpid=$!
    pids+=("$kpid")
    for _ in $(seq 1 100); do
        [ -S "$run_dir/$socket" ] && break
        sleep 0.2
    done
    [ -S "$run_dir/$socket" ] || {
        echo "gpui_region_record_probe=failed(kwin socket)"; tail -20 "$work/kwin.log"; exit 1; }
    sleep 2
}
stop_kwin() {
    [ -n "$kpid" ] || return 0
    pkill -P "$kpid" 2>/dev/null || true
    kill "$kpid" 2>/dev/null || true
    wait "$kpid" 2>/dev/null || true
    rm -f "$run_dir/$WAYLAND_DISPLAY" "$run_dir/$WAYLAND_DISPLAY.lock"
    kpid=""
    sleep 0.5
}
home="$work/home"
start_kwin "$home" "wayland-region-rec"
stop_kwin
python3 - "$home/.config/kwinoutputconfig.json" <<'PY'
import json, sys
path = sys.argv[1]
data = json.load(open(path))
for section in data:
    if section["name"] == "outputs":
        for output in section["data"]:
            output["scale"] = 1.5
    if section["name"] == "setups":
        for setup in section["data"]:
            for output in setup["outputs"]:
                output["position"] = {"x": 0, "y": 0}
json.dump(data, open(path, "w"), indent=2)
PY
start_kwin "$home" "wayland-region-rec"
: > "$work/empty.rc"

SPECRUST_CONFIG="$work/empty.rc" timeout 25 "$bin" --new-instance --background -f \
    -o "$work/base.png" > "$work/base.log" 2>&1
file -b "$work/base.png" | grep -q "480 x 300"

log="$work/app.log"
SPECRUST_CONFIG="$work/empty.rc" SPECRUST_MAIN_PROBE_TIMEOUT_MS=25000 \
    timeout 30 "$bin" --record region -o "$work/rec.webm" > "$log" 2>&1 &
app_pid=$!
pids+=("$app_pid")
for _ in $(seq 1 100); do
    grep -q "SPECRUST_REGION_RENDERED" "$log" 2>/dev/null && break
    sleep 0.1
done
grep -q "SPECRUST_REGION_RENDERED" "$log" || {
    echo "gpui_region_record_probe=failed(overlay)"; cat "$log"; exit 1; }
sleep 0.6
drag_select() {
    "$work/wl_fake_input" motion 66.6667 33.3333 sleep 150 down 272 sleep 150 \
        motion 133.3333 73.3333 sleep 150 motion 200 113.3333 sleep 150 \
        up 272 sleep 400 >/dev/null 2>&1
}
drag_select
for attempt in 1 2 3; do
    for _ in $(seq 1 30); do
        grep -q "SPECRUST_REGION_TOOLBAR visible=true.*mode=record" "$log" 2>/dev/null && break
        sleep 0.1
    done
    grep -q "SPECRUST_REGION_TOOLBAR visible=true.*mode=record" "$log" 2>/dev/null && break
    if [ "$attempt" -lt 3 ]; then drag_select; fi
done
grep -q "SPECRUST_REGION_TOOLBAR visible=true.*viewport=320x200.*mode=record" "$log" || {
    echo "gpui_region_record_probe=failed(toolbar de gravação não apareceu)"; cat "$log"; exit 1; }
sleep 0.2
SPECRUST_CONFIG="$work/empty.rc" timeout 25 "$bin" --new-instance --background -f \
    -o "$work/overlay.png" > "$work/overlay.log" 2>&1
file -b "$work/overlay.png" | grep -q "480 x 300"
ffmpeg -hide_banner -loglevel error -i "$work/overlay.png" \
    -f rawvideo -pix_fmt rgba "$work/overlay.raw" -y
python3 - "$work/overlay.raw" <<'PY'
import sys
raw = open(sys.argv[1], "rb").read()
w, h = 480, 300
if len(raw) != w * h * 4:
    raise SystemExit("gpui_region_record_probe=failed(overlay raw size)")
red = 0
for y in range(168, 220):
    for x in range(w):
        i = (y * w + x) * 4
        r, g, b = raw[i], raw[i + 1], raw[i + 2]
        if r > 170 and g < 120 and b < 130:
            red += 1
print(f"region_record_overlay red_pixels={red}")
if red < 20:
    raise SystemExit("gpui_region_record_probe=failed(botão Gravar ausente no overlay)")
PY
# Clica no botão "Gravar" (barra finalizadora compacta).
"$work/wl_fake_input" motion 129.3 128.3 sleep 120 down 272 sleep 60 \
    up 272 sleep 500 >/dev/null 2>&1
for _ in $(seq 1 80); do
    grep -q "SPECRUST_RECORD_STARTED mode=region" "$log" 2>/dev/null && break
    sleep 0.1
done
grep -q "SPECRUST_REGION_FINALIZE action=record x=100.00 y=50.00 width=200.00 height=120.00" "$log"
grep -q "SPECRUST_RECORD_STARTED mode=region output=.*/rec.webm" "$log"
grep -q "SPECRUST_RECORD_ERROR" "$log" && {
    echo "gpui_region_record_probe=failed(erro ao iniciar)"; cat "$log"; exit 1; }
sleep 1.2
# Durante a gravação a janela principal deve estar oculta: a tela capturada
# por outra instância precisa ser igual ao fundo estático de referência.
SPECRUST_CONFIG="$work/empty.rc" timeout 25 "$bin" --new-instance --background -f \
    -o "$work/during.png" > "$work/during.log" 2>&1
file -b "$work/during.png" | grep -q "480 x 300"
ffmpeg -hide_banner -loglevel error -i "$work/base.png" \
    -f rawvideo -pix_fmt rgba "$work/base.raw" -y
ffmpeg -hide_banner -loglevel error -i "$work/during.png" \
    -f rawvideo -pix_fmt rgba "$work/during.raw" -y
python3 - "$work/base.raw" "$work/during.raw" <<'PY'
import sys
base = open(sys.argv[1], "rb").read()
during = open(sys.argv[2], "rb").read()
if len(base) != len(during):
    raise SystemExit("gpui_region_record_probe=failed(raw size)")
diff = 0
for i in range(0, len(base), 4):
    if max(abs(base[i + c] - during[i + c]) for c in range(4)) > 24:
        diff += 1
print(f"region_record_hidden_ui diff_pixels={diff}")
if diff > 500:
    raise SystemExit("gpui_region_record_probe=failed(janela do app visível durante gravação)")
PY
# Segunda instância (D-Bus) com gravação ativa finaliza a gravação.
SPECRUST_CONFIG="$work/empty.rc" timeout 10 "$bin" --record screen \
    > "$work/stop.log" 2>&1 || true
for _ in $(seq 1 80); do
    grep -qE "SPECRUST_RECORD_SAVED|SPECRUST_RECORD_FAILED" "$log" 2>/dev/null && break
    sleep 0.1
done
grep -q "SPECRUST_RECORD_SAVED path=.*/rec.webm" "$log" || {
    echo "gpui_region_record_probe=failed(finalizar gravação)"; cat "$log"; cat "$work/stop.log"; exit 1; }
[ ! -s "$work/rec.webm" ] && {
    echo "gpui_region_record_probe=failed(vídeo vazio)"; exit 1; }
ffprobe -v error -select_streams v:0 -show_entries stream=codec_name,width,height \
    -show_entries format=duration -of default=nw=1 "$work/rec.webm" > "$work/ffprobe.txt"
grep -q '^codec_name=vp9$' "$work/ffprobe.txt"
grep -q '^width=200$' "$work/ffprobe.txt"
grep -q '^height=120$' "$work/ffprobe.txt"
duration="$(awk -F= '$1=="duration"{print $2}' "$work/ffprobe.txt" | head -1)"
python3 - "$duration" <<'PY'
import sys
duration = float(sys.argv[1])
print(f"region_record_file codec=vp9 width=200 height=120 duration={duration:.2f}")
if not (0.8 <= duration <= 8.0):
    raise SystemExit("gpui_region_record_probe=failed(duração inesperada)")
PY
ffmpeg -hide_banner -loglevel error -i "$work/rec.webm" -frames:v 1 "$work/frame.png" -y
file -b "$work/frame.png" | grep -q "PNG image data, 200 x 120"
# Após parar, a janela principal deve reabrir (viewer/status).
sleep 0.5
SPECRUST_CONFIG="$work/empty.rc" timeout 25 "$bin" --new-instance --background -f \
    -o "$work/after.png" > "$work/after.log" 2>&1
file -b "$work/after.png" | grep -q "480 x 300"
ffmpeg -hide_banner -loglevel error -i "$work/after.png" \
    -f rawvideo -pix_fmt rgba "$work/after.raw" -y
python3 - "$work/base.raw" "$work/after.raw" <<'PY'
import sys
base = open(sys.argv[1], "rb").read()
after = open(sys.argv[2], "rb").read()
diff = 0
for i in range(0, len(base), 4):
    if max(abs(base[i + c] - after[i + c]) for c in range(4)) > 24:
        diff += 1
print(f"region_record_reopened diff_pixels={diff}")
if diff < 2000:
    raise SystemExit("gpui_region_record_probe=failed(janela principal não reabriu)")
PY
echo "region_record_overlay=ok mode=record button=Gravar"
echo "region_record_stop=ok reopened=true"
echo "gpui_region_record_probe=ok"
