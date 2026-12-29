#!/usr/bin/env bash
# E2E do seletor visual de região do app Rust puro + GPUI:
#  - KWin 6.8.80 virtual com 2 saídas (DPR 1.5): overlay layer-shell por
#    saída, arraste real via org_kde_kwin_fake_input na Virtual-1, Enter
#    confirma, recorte 200x120 em coords globais (580,50) e confere pixels
#    contra o crop da captura de referência;
#  - cancelamento com Esc (sem salvar arquivo);
#  - 1 saída em DPR fracionário 1.5 com fundo colorido estático: valida o
#    visual do overlay (máscara escurece fora, seleção preservada, borda azul)
#    via ScreenShot3 externo e confirma o crop.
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
    echo "gpui_region_probe=blocked(kwin_wayland ausente)"
    exit 0
fi
kwin_plugin_path="${KWIN_PLUGIN_PATH:-}"
if [ -z "$kwin_plugin_path" ] && [ -d /opt/kwin-master/lib/plugins ]; then
    kwin_plugin_path=/opt/kwin-master/lib/plugins
fi
for tool in gdbus file python3 ffmpeg ffprobe wayland-scanner gcc pkg-config timeout; do
    command -v "$tool" >/dev/null 2>&1 || { echo "gpui_region_probe=blocked(missing $tool)"; exit 0; }
done
work="$(mktemp -d "${TMPDIR:-/tmp}/gpui-region.XXXXXX")"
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
export XDG_CURRENT_DESKTOP=KDE KDE_SESSION_VERSION=6
export XDG_SESSION_TYPE=wayland
export SPECRUST_MAIN_NO_KGLOBALACCEL=1

echo "GPUI region selector probe — $(date -u +%Y-%m-%dT%H:%M:%SZ)"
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
    local home="$1" socket="$2" count="$3"
    export HOME="$home"
    mkdir -p "$home/.config"
    export WAYLAND_DISPLAY="$socket"
    run_kwin --virtual --socket "$socket" --width 320 --height 200 \
        --scale 1.5 --output-count "$count" --no-lockscreen \
        --no-global-shortcuts --no-kactivities > "$work/kwin-$count.log" 2>&1 &
    kpid=$!
    pids+=("$kpid")
    for _ in $(seq 1 100); do
        [ -S "$run_dir/$socket" ] && break
        sleep 0.2
    done
    [ -S "$run_dir/$socket" ] || {
        echo "gpui_region_probe=failed(kwin socket $socket)"; tail -20 "$work/kwin-$count.log"; exit 1; }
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
configure_outputs() {
    local count="$1"
    python3 - "$HOME/.config/kwinoutputconfig.json" "$count" <<'PY'
import json, sys
path, count = sys.argv[1], int(sys.argv[2])
data = json.load(open(path))
for section in data:
    if section["name"] == "outputs":
        for output in section["data"]:
            output["scale"] = 1.5
    if section["name"] == "setups":
        for setup in section["data"]:
            for output in setup["outputs"]:
                x = 0 if count < 2 or output.get("outputIndex", 0) == 0 else 320
                output["position"] = {"x": x, "y": 0}
json.dump(data, open(path, "w"), indent=2)
PY
}
wait_log_count() {
    local file="$1" pattern="$2" count="$3"
    for _ in $(seq 1 120); do
        [ "$(grep -c "$pattern" "$file" 2>/dev/null || true)" -ge "$count" ] && return 0
        sleep 0.1
    done
    return 1
}
wait_file() {
    local file="$1"
    for _ in $(seq 1 100); do
        [ -s "$file" ] && return 0
        sleep 0.1
    done
    return 1
}
: > "$work/empty.rc"
printf "[General]\nautoSaveImage=true\n" > "$work/auto.rc"

# ---------------------------------------------------------------------------
# A) 2 saídas (DPR 1.5): arraste na Virtual-1 + Enter; crop e cancelamento.
# ---------------------------------------------------------------------------
home_a="$work/home-a2"
start_kwin "$home_a" "wayland-region2" 2
stop_kwin
configure_outputs 2
start_kwin "$home_a" "wayland-region2" 2
base_app_log="$work/base-app2.log"
SPECRUST_CONFIG="$work/empty.rc" SPECRUST_MAIN_PROBE_TIMEOUT_MS=25000 \
    timeout 30 "$bin" --new-instance -l > "$base_app_log" 2>&1 &
base_app=$!
pids+=("$base_app")
sleep 2
SPECRUST_CONFIG="$work/empty.rc" timeout 25 "$bin" --new-instance --background -f \
    -o "$work/base2.png" > "$work/base2.log" 2>&1
grep -q "SPECRUST_MAIN_CAPTURE_RESULT backend=kwin ok=true width=960 height=300 scale=1.5" "$work/base2.log"
file -b "$work/base2.png" | grep -q "960 x 300"

region2_log="$work/region2.log"
SPECRUST_CONFIG="$work/auto.rc" SPECRUST_MAIN_PROBE_TIMEOUT_MS=20000 \
    timeout 25 "$bin" --new-instance -r -o "$work/region2.png" > "$region2_log" 2>&1 &
region2_pid=$!
pids+=("$region2_pid")
wait_log_count "$region2_log" "SPECRUST_REGION_RENDERED" 2 || {
    echo "gpui_region_probe=failed(overlays 2 saídas)"; cat "$region2_log"; exit 1; }
sleep 0.4
# Virtual-1 em coords lógicas: (320+100/1.5, 50/1.5) -> (320+300/1.5, 170/1.5).
"$work/wl_fake_input" motion 386.6667 33.3333 sleep 180 down 272 sleep 180 \
    motion 453.3333 73.3333 sleep 150 motion 520 113.3333 sleep 180 \
    up 272 sleep 500 key 0xff0d sleep 200 >/dev/null 2>&1
wait_file "$work/region2.png" || {
    echo "gpui_region_probe=failed(crop 2 saídas não salvo)"; cat "$region2_log"; exit 1; }
sleep 0.3
kill "$region2_pid" 2>/dev/null || true
wait "$region2_pid" 2>/dev/null || true
grep -q "SPECRUST_REGION_CONFIRMED x=580.00 y=50.00 width=200.00 height=120.00" "$region2_log"
grep -q "SPECRUST_MAIN_CAPTURE_RESULT backend=kwin ok=true width=200 height=120 scale=1.5" "$region2_log"
file -b "$work/region2.png" | grep -q "200 x 120"
ffmpeg -hide_banner -loglevel error -i "$work/base2.png" \
    -vf "crop=200:120:580:50" -f rawvideo -pix_fmt rgba "$work/base2-crop.raw" -y
ffmpeg -hide_banner -loglevel error -i "$work/region2.png" \
    -f rawvideo -pix_fmt rgba "$work/region2.raw" -y
cmp "$work/base2-crop.raw" "$work/region2.raw"
echo "region_2outputs=ok x=580 y=50 width=200 height=120 crop_match=true"

# Cancelamento com Esc na Virtual-0.
cancel_log="$work/cancel.log"
SPECRUST_CONFIG="$work/auto.rc" SPECRUST_MAIN_PROBE_TIMEOUT_MS=20000 \
    timeout 25 "$bin" --new-instance -r -o "$work/cancel.png" > "$cancel_log" 2>&1 &
cancel_pid=$!
pids+=("$cancel_pid")
wait_log_count "$cancel_log" "SPECRUST_REGION_RENDERED" 2 || {
    echo "gpui_region_probe=failed(overlay cancelamento)"; cat "$cancel_log"; exit 1; }
sleep 0.4
"$work/wl_fake_input" motion 66.6666 33.3333 sleep 150 down 272 sleep 120 \
    motion 133.3333 73.3333 sleep 120 motion 200 113.3333 sleep 150 \
    up 272 sleep 200 key 0xff1b sleep 200 >/dev/null 2>&1
for _ in $(seq 1 60); do
    grep -q "SPECRUST_REGION_CANCELLED" "$cancel_log" 2>/dev/null && break
    sleep 0.1
done
grep -q "SPECRUST_REGION_CANCELLED" "$cancel_log" || {
    echo "gpui_region_probe=failed(cancelamento Esc)"; cat "$cancel_log"; exit 1; }
[ ! -e "$work/cancel.png" ] || { echo "gpui_region_probe=failed(cancel salvou arquivo)"; exit 1; }
kill "$cancel_pid" 2>/dev/null || true
wait "$cancel_pid" 2>/dev/null || true
echo "region_cancel=ok key=escape file_saved=false"

# Fluxo D-Bus: janela principal -> RectangularRegion -> overlay -> Enter ->
# reabre a janela e salva no local padrão.
dbus_log="$work/dbus-region.log"
SPECRUST_CONFIG="$work/auto.rc" SPECRUST_MAIN_PROBE_TIMEOUT_MS=20000 \
    timeout 25 "$bin" -l > "$dbus_log" 2>&1 &
dbus_pid=$!
pids+=("$dbus_pid")
for _ in $(seq 1 100); do
    grep -q "SPECRUST_MAIN_READY primary=true" "$dbus_log" 2>/dev/null && break
    sleep 0.1
done
grep -q "SPECRUST_MAIN_READY primary=true" "$dbus_log"
sleep 1.5
gdbus call --session --dest org.specrust.SpecRust --object-path / \
    --method org.specrust.SpecRust.RectangularRegion 0 >/dev/null
wait_log_count "$dbus_log" "SPECRUST_REGION_RENDERED" 2 || {
    echo "gpui_region_probe=failed(D-Bus RectangularRegion overlay)"; cat "$dbus_log"; exit 1; }
sleep 0.4
"$work/wl_fake_input" motion 66.6666 33.3333 sleep 150 down 272 sleep 150 \
    motion 133.3333 73.3333 sleep 150 motion 200 113.3333 sleep 150 \
    up 272 sleep 400 key 0xff0d sleep 200 >/dev/null 2>&1
saved_dbus=""
for _ in $(seq 1 80); do
    saved_dbus="$(find "$home_a" -type f -name 'Screenshot_*.png' 2>/dev/null | head -1 || true)"
    [ -n "$saved_dbus" ] && break
    sleep 0.1
done
[ -n "$saved_dbus" ] || {
    echo "gpui_region_probe=failed(D-Bus captura não salvou)"; cat "$dbus_log"; exit 1; }
grep -q "SPECRUST_MAIN_CMD command=Capture" "$dbus_log"
grep -q "SPECRUST_REGION_CONFIRMED x=100.00 y=50.00 width=200.00 height=120.00" "$dbus_log"
grep -q "SPECRUST_MAIN_CAPTURE_RESULT backend=kwin ok=true width=200 height=120" "$dbus_log"
file -b "$saved_dbus" | grep -q "200 x 120"
kill "$dbus_pid" 2>/dev/null || true
wait "$dbus_pid" 2>/dev/null || true
echo "region_dbus_main_window=ok saved=$(basename "$saved_dbus")"

kill "$base_app" 2>/dev/null || true
wait "$base_app" 2>/dev/null || true
stop_kwin

# ---------------------------------------------------------------------------
# B) 1 saída em DPR fracionário 1.5: valida visual do overlay e crop.
# ---------------------------------------------------------------------------
home_b="$work/home-b1"
start_kwin "$home_b" "wayland-region1" 1
stop_kwin
configure_outputs 1
start_kwin "$home_b" "wayland-region1" 1
base_app1_log="$work/base-app1.log"
SPECRUST_CONFIG="$work/empty.rc" SPECRUST_MAIN_PROBE_TIMEOUT_MS=30000 \
    timeout 35 "$bin" --new-instance -l > "$base_app1_log" 2>&1 &
base_app1=$!
pids+=("$base_app1")
sleep 2
SPECRUST_CONFIG="$work/empty.rc" timeout 25 "$bin" --new-instance --background -f \
    -o "$work/base1.png" > "$work/base1.log" 2>&1
grep -q "SPECRUST_MAIN_CAPTURE_RESULT backend=kwin ok=true width=480 height=300 scale=1.5" "$work/base1.log"
file -b "$work/base1.png" | grep -q "480 x 300"

region1_log="$work/region1.log"
SPECRUST_CONFIG="$work/auto.rc" SPECRUST_ANNOTATION_TEXT="Spec" \
    SPECRUST_MAIN_PROBE_TIMEOUT_MS=30000 \
    timeout 35 "$bin" --new-instance -r -o "$work/region1.png" > "$region1_log" 2>&1 &
region1_pid=$!
pids+=("$region1_pid")
wait_log_count "$region1_log" "SPECRUST_REGION_RENDERED" 1 || {
    echo "gpui_region_probe=failed(overlay 1 saída)"; cat "$region1_log"; exit 1; }
sleep 0.4
# Arraste real (coords lógicas -> frame 480x300 em DPR 1.5), sem Enter.
"$work/wl_fake_input" motion 66.6667 33.3333 sleep 150 down 272 sleep 150 \
    motion 133.3333 73.3333 sleep 150 motion 200 113.3333 sleep 150 \
    up 272 sleep 400 >/dev/null 2>&1
wait_log_count "$region1_log" "SPECRUST_REGION_TOOLBAR visible=true" 1 || {
    echo "gpui_region_probe=failed(toolbar não apareceu após seleção)"; cat "$region1_log"; exit 1; }
grep -q "SPECRUST_REGION_TOOLBAR visible=true tools=11 viewport=320x200" "$region1_log"
grep -q "SPECRUST_REGION_TOOLBAR.*height: 120\.0" "$region1_log"
sleep 0.2
# Captura o overlay com a barra de edição visível (antes de anotar).
SPECRUST_CONFIG="$work/empty.rc" timeout 25 "$bin" --new-instance --background -f \
    -o "$work/overlay1.png" > "$work/overlay1.log" 2>&1
file -b "$work/overlay1.png" | grep -q "480 x 300"
# Ferramenta Texto (10ª ferramenta da barra compacta), cor Azul e largura 8.
"$work/wl_fake_input" motion 241.0 155.3333 sleep 120 down 272 sleep 60 \
    up 272 sleep 350 >/dev/null 2>&1
grep -q "SPECRUST_REGION_TOOL tool=region-tool-text" "$region1_log"
# Opções aparecem abaixo da barra: Azul (5º círculo) e + quatro vezes (4->8 px).
"$work/wl_fake_input" motion 242.5 180.3333 sleep 120 down 272 sleep 60 \
    up 272 sleep 250 >/dev/null 2>&1
grep -q "SPECRUST_REGION_STYLE color=Azul width=4.0" "$region1_log"
"$work/wl_fake_input" motion 149.5 180.3333 sleep 100 down 272 sleep 50 up 272 \
    sleep 150 motion 149.5 180.3333 sleep 100 down 272 sleep 50 up 272 \
    sleep 150 motion 149.5 180.3333 sleep 100 down 272 sleep 50 up 272 \
    sleep 150 motion 149.5 180.3333 sleep 100 down 272 sleep 50 up 272 \
    sleep 300 >/dev/null 2>&1
grep -q "SPECRUST_REGION_STYLE color=Azul width=8.0" "$region1_log"
# Clique dentro da seleção em frame (130,90) -> lógica (86.6667,60).
"$work/wl_fake_input" motion 86.6667 60.0 sleep 120 down 272 sleep 60 \
    up 272 sleep 450 >/dev/null 2>&1
grep -q "SPECRUST_REGION_ANNOTATION tool=text x=130.0 y=90.0 size=56 chars=4 revision=1" "$region1_log"
# Desfaz e refaz (revisão 3) pelos botões da barra.
"$work/wl_fake_input" motion 18.0 155.3333 sleep 120 down 272 sleep 60 \
    up 272 sleep 300 >/dev/null 2>&1
grep -q "SPECRUST_REGION_UNDO revision=2" "$region1_log"
"$work/wl_fake_input" motion 38.0 155.3333 sleep 120 down 272 sleep 60 \
    up 272 sleep 300 >/dev/null 2>&1
grep -q "SPECRUST_REGION_REDO revision=3" "$region1_log"
# Seta (5ª ferramenta) arrastando em frame (160,105)->(240,135).
"$work/wl_fake_input" motion 141.0 155.3333 sleep 120 down 272 sleep 60 \
    up 272 sleep 300 motion 106.6667 70.0 sleep 100 down 272 sleep 120 \
    motion 160.0 90.0 sleep 120 up 272 sleep 450 >/dev/null 2>&1
grep -q "SPECRUST_REGION_TOOL tool=region-tool-arrow" "$region1_log"
grep -q "SPECRUST_REGION_ANNOTATION tool=region-tool-arrow x0=160.0 y0=105.0 x1=240.0 y1=135.0 width=8.0 revision=4" "$region1_log"
# Mão livre (2ª ferramenta) em frame (120,140)->(150,120)->(180,145).
"$work/wl_fake_input" motion 81.0 155.3333 sleep 120 down 272 sleep 60 \
    up 272 sleep 300 motion 80.0 93.3333 sleep 100 down 272 sleep 120 \
    motion 100.0 80.0 sleep 120 motion 120.0 96.6667 sleep 120 \
    up 272 sleep 450 >/dev/null 2>&1
grep -q "SPECRUST_REGION_TOOL tool=region-tool-freehand" "$region1_log"
grep -q "SPECRUST_REGION_ANNOTATION tool=region-tool-freehand points=.* width=8.0 revision=5" "$region1_log"
# Salvar direto pela barra (sem Enter).
"$work/wl_fake_input" motion 216.3333 128.3333 sleep 120 down 272 sleep 60 \
    up 272 sleep 600 >/dev/null 2>&1
wait_file "$work/region1.png" || {
    echo "gpui_region_probe=failed(salvar toolbar não gerou arquivo)"; cat "$region1_log"; exit 1; }
sleep 0.3
kill "$region1_pid" 2>/dev/null || true
wait "$region1_pid" 2>/dev/null || true
grep -q "SPECRUST_REGION_FINALIZE action=save x=100.00 y=50.00 width=200.00 height=120.00" "$region1_log"
grep -q "SPECRUST_MAIN_CAPTURE_RESULT backend=kwin ok=true width=200 height=120 scale=1.5 .* viewer=true" "$region1_log"
file -b "$work/region1.png" | grep -q "200 x 120"
ffmpeg -hide_banner -loglevel error -i "$work/base1.png" \
    -f rawvideo -pix_fmt rgba "$work/base1.raw" -y
ffmpeg -hide_banner -loglevel error -i "$work/overlay1.png" \
    -f rawvideo -pix_fmt rgba "$work/overlay1.raw" -y
ffmpeg -hide_banner -loglevel error -i "$work/base1.png" \
    -vf "crop=200:120:100:50" -f rawvideo -pix_fmt rgba "$work/base1-crop.raw" -y
ffmpeg -hide_banner -loglevel error -i "$work/region1.png" \
    -f rawvideo -pix_fmt rgba "$work/region1.raw" -y
python3 - "$work/base1.raw" "$work/overlay1.raw" <<'PY'
import sys
base = open(sys.argv[1], "rb").read()
overlay = open(sys.argv[2], "rb").read()
width, height = 480, 300
if len(base) != width * height * 4 or len(overlay) != width * height * 4:
    raise SystemExit("gpui_region_probe=failed(raw size)")
def lum(buf, x, y):
    i = (y * width + x) * 4
    return 0.2126 * buf[i] + 0.7152 * buf[i + 1] + 0.0722 * buf[i + 2]
inside = []
outside = []
for y in range(0, height, 2):
    for x in range(0, width, 2):
        b = lum(base, x, y)
        if b < 20:
            continue
        s = lum(overlay, x, y)
        if 115 <= x <= 285 and 65 <= y <= 155:
            inside.append(s / b)
        # Fora da seleção, ignorando a faixa das barras flutuantes (y 168..262).
        if (x < 85 or x > 315 or y < 35 or y > 185) and (y < 168 or y > 262):
            outside.append(s / b)
if len(inside) < 100 or len(outside) < 100:
    raise SystemExit(f"gpui_region_probe=failed(amostras inside={len(inside)} outside={len(outside)})")
inside_avg = sum(inside) / len(inside)
outside_avg = sum(outside) / len(outside)
print(f"overlay_mask inside_ratio={inside_avg:.3f} outside_ratio={outside_avg:.3f}")
if not (0.90 <= inside_avg <= 1.10) or not (0.20 <= outside_avg <= 0.60):
    raise SystemExit("gpui_region_probe=failed(máscara do overlay)")
blue = 0
for y in range(45, 180):
    for x in range(90, 315):
        i = (y * width + x) * 4
        r, g, b = overlay[i], overlay[i + 1], overlay[i + 2]
        if b > 180 and b > r + 50 and g > r + 40:
            blue += 1
print(f"overlay_border_blue_pixels={blue}")
if blue < 500:
    raise SystemExit("gpui_region_probe=failed(borda azul ausente)")
toolbar_blue = 0
for y in range(160, height):
    for x in range(width):
        i = (y * width + x) * 4
        r, g, b = overlay[i], overlay[i + 1], overlay[i + 2]
        if b > 190 and b > r + 100 and g > 140:
            toolbar_blue += 1
print(f"overlay_toolbar_blue_pixels={toolbar_blue}")
if toolbar_blue < 300:
    raise SystemExit("gpui_region_probe=failed(barra de edição ausente no overlay)")
PY
python3 - "$work/base1-crop.raw" "$work/region1.raw" <<'PY'
import sys
base = open(sys.argv[1], "rb").read()
crop = open(sys.argv[2], "rb").read()
width, height = 200, 120
if len(base) != width * height * 4 or len(crop) != width * height * 4:
    raise SystemExit("gpui_region_probe=failed(crop raw size)")
diff = 0
blue_text = 0
for y in range(height):
    for x in range(width):
        i = (y * width + x) * 4
        if max(abs(base[i + c] - crop[i + c]) for c in range(4)) > 24:
            diff += 1
            r, g, b = crop[i], crop[i + 1], crop[i + 2]
            if b > 140 and b > r + 50 and b > g + 30:
                blue_text += 1
print(f"region_annotation diff_pixels={diff} blue_text_pixels={blue_text}")
if diff < 300 or blue_text < 100:
    raise SystemExit("gpui_region_probe=failed(anotação inline ausente no crop)")
if diff > 5000:
    raise SystemExit("gpui_region_probe=failed(anotação alterou área demais)")
PY
echo "region_toolbar=ok tool=text,arrow,freehand color=Azul width=8.0 revisions=5 undo=ok redo=ok finalize=save"
echo "overlay_visual=ok mask=dim selection=preserved border=blue toolbar=visible"
kill "$base_app1" 2>/dev/null || true
wait "$base_app1" 2>/dev/null || true
echo "gpui_region_probe=ok"
