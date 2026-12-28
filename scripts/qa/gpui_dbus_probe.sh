#!/usr/bin/env bash
# E2E D-Bus/instância única do app Rust puro + GPUI (headless):
#  - instância primária `--dbus` registra org.specrust.SpecRust e serve métodos;
#  - chamada D-Bus FullScreen dispara captura exibida no visualizador;
#  - segundo processo CLI encaminha argumentos via org.kde.KDBusService e sai,
#    enquanto a primária executa a captura com --background -o (arquivo salvo).
set -euo pipefail
if [ -z "${DBUS_SESSION_BUS_ADDRESS:-}" ]; then
    exec dbus-run-session -- "$0" "$@"
fi
repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$repo_root"
bin="${1:-$repo_root/target/debug/specrust-gpui}"
[ -x "$bin" ] || cargo build --offline -q -p specrust-gpui --bin specrust-gpui
for tool in gdbus timeout file python3; do
    command -v "$tool" >/dev/null 2>&1 || { echo "gpui_dbus_probe=blocked(missing $tool)"; exit 0; }
done
work="$(mktemp -d "${TMPDIR:-/tmp}/gpui-dbus.XXXXXX")"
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
: > "$work/empty.rc"
export LC_ALL=C LANG=C SPECRUST_CONFIG="$work/empty.rc"
export SPECRUST_CAPTURE_FAKE=1 SPECRUST_MAIN_NO_KGLOBALACCEL=1

echo "GPUI D-Bus probe — $(date -u +%Y-%m-%dT%H:%M:%SZ)"
echo "binary=$(sha256sum "$bin" | awk '{print $1}')"

primary_log="$work/primary.log"
GPUI_HEADLESS=1 SPECRUST_MAIN_PROBE_TIMEOUT_MS=10000 timeout 25 \
    "$bin" --dbus > "$primary_log" 2>&1 &
primary_pid=$!
pids+=("$primary_pid")
for _ in $(seq 1 100); do
    grep -q "SPECRUST_MAIN_READY primary=true unique=org.specrust.SpecRust" "$primary_log" && break
    sleep 0.1
done
grep -q "SPECRUST_MAIN_READY primary=true unique=org.specrust.SpecRust" "$primary_log" || {
    echo "gpui_dbus_probe=failed(primary não registrou D-Bus)"; tail -20 "$primary_log"; exit 1; }
echo "primary_registered=org.specrust.SpecRust"

# 1) Método D-Bus FullScreen => captura fake exibida no visualizador.
gdbus call --session --dest org.specrust.SpecRust --object-path / \
    --method org.specrust.SpecRust.FullScreen 0 >/dev/null
captured=0
for _ in $(seq 1 80); do
    if grep -q "SPECRUST_MAIN_CAPTURE_RESULT backend=fake ok=true width=320 height=200 .*viewer=true" "$primary_log"; then
        captured=1; break
    fi
    sleep 0.1
done
[ "$captured" = 1 ] || {
    echo "gpui_dbus_probe=failed(FullScreen via D-Bus)"; tail -30 "$primary_log"; exit 1; }
grep -q "SPECRUST_MAIN_IPC commands=1" "$primary_log"
echo "dbus_method_fullscreen=ok viewer=true"

# 2) Segunda instância CLI encaminha via KDBusService.CommandLine para a primária.
forwarded_log="$work/second.log"
timeout 10 "$bin" --background -f -o "$work/forward.png" > "$forwarded_log" 2>&1
rc=$?
[ "$rc" = 0 ] || { echo "gpui_dbus_probe=failed(segunda instância rc=$rc)"; cat "$forwarded_log"; exit 1; }
if grep -q "SPECRUST_MAIN_CAPTURE_RESULT" "$forwarded_log"; then
    echo "gpui_dbus_probe=failed(segunda instância capturou em vez de encaminhar)"; cat "$forwarded_log"; exit 1
fi
saved=0
for _ in $(seq 1 80); do
    if [ -s "$work/forward.png" ]; then saved=1; break; fi
    sleep 0.1
done
[ "$saved" = 1 ] || {
    echo "gpui_dbus_probe=failed(captura encaminhada não salvou)"; cat "$forwarded_log"; tail -30 "$primary_log"; exit 1; }
file -b "$work/forward.png" | grep -q "320 x 200"
count="$(grep -c "SPECRUST_MAIN_CAPTURE_RESULT backend=fake ok=true width=320 height=200 .*viewer=true" "$primary_log")"
[ "$count" -ge 2 ] || { echo "gpui_dbus_probe=failed(capturas primárias=$count)"; tail -30 "$primary_log"; exit 1; }
echo "single_instance_forward=ok saved=$(file -b "$work/forward.png") primary_captures=$count"

# 3) OpenWithoutScreenshot/StartAgent não derrubam a primária.
gdbus call --session --dest org.specrust.SpecRust --object-path / \
    --method org.specrust.SpecRust.OpenWithoutScreenshot >/dev/null
sleep 0.3
kill -0 "$primary_pid"
echo "dbus_open_without_screenshot=ok"

kill "$primary_pid" 2>/dev/null || true
wait "$primary_pid" 2>/dev/null || true
echo "gpui_dbus_probe=ok"
